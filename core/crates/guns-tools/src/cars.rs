//! `guns cars OUT [WIDTHxHEIGHT] [mac|tv] WHAT...`: what somebody who has never played sees in Free Drive.
//! `first-keys`, `first-pad`, `first-remote`, `first-phone`: the first forty seconds of a new player, a picture every two seconds.
//! `strip-DEVICE`: the strip of cars open. `pause-DEVICE`, `pause2-DEVICE`: the pause page with one driver and with two.
//! `split`: two pads, each with a strip of its own. Each makes its pictures and one sheet of all of them.

use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::{App, Assets, Go};
use guns_app::wheels::cars;
use guns_core::{Device, DeviceInput, Held, button, key};

const DEVICES: [(&str, Device); 4] = [("keys", Device::Keyboard), ("pad", Device::Pad), ("remote", Device::Remote), ("phone", Device::Touch)];

fn device(word: &str) -> Option<Device> {
    DEVICES.iter().find(|(name, _)| word == *name).map(|(_, device)| *device)
}

fn in_(t: f64, from: f64, to: f64) -> bool {
    (from..to).contains(&t)
}

/// A press that lasts one picture, some time in the fortieth of a second after `at`.
fn at(t: f64, at: f64) -> bool {
    in_(t, at, at + 1.0 / 40.0)
}

/// What somebody new holds at `t`: nothing for two seconds, then go, brake, steer, and at twenty-six seconds the car.
fn held(device: Device, t: f64) -> DeviceInput {
    let (go, brake, turn) = (in_(t, 2.0, 9.5) || in_(t, 15.0, 25.0), in_(t, 9.5, 11.0), if in_(t, 11.5, 13.0) { -1.0 } else if in_(t, 13.0, 14.5) { 1.0 } else { 0.0 });
    let (car, back, map) = (at(t, 26.0) || at(t, 26.6), at(t, 27.2), at(t, 33.0));
    let (view, horn) = (at(t, 37.0), at(t, 38.5));
    let mut input = DeviceInput { device: device as u32, pads: 2, ..Default::default() };
    match device {
        Device::Keyboard => {
            input.keys = (key::UP * u32::from(go)) | (key::DOWN * u32::from(brake)) | (key::A * u32::from(turn < 0.0)) | (key::D * u32::from(turn > 0.0))
                | (key::H * u32::from(horn));
            input.keys_pressed = (key::X * u32::from(car)) | (key::Z * u32::from(back)) | (key::TAB * u32::from(map)) | (key::C * u32::from(view));
        }
        Device::Pad => {
            input.triggers = [f32::from(u8::from(brake)) * 0.8, f32::from(u8::from(go)) * 0.8];
            input.left = [turn as f32, 0.0];
            input.buttons = button::X * u32::from(horn);
            input.pressed = (button::Y * u32::from(car)) | (button::LEFT * u32::from(back)) | (button::UP * u32::from(map)) | (button::R3 * u32::from(view));
        }
        Device::Remote => {
            // Click by click it goes faster; Play is the brake; the ring steers.
            input.buttons = button::PLAY_PAUSE * u32::from(brake);
            // Its ring's names are already the player's own, as the game's own scripted players have it.
            input.touching = guns_app::remote::TURNED;
            input.pressed = (button::CLICK * u32::from(at(t, 2.0) || at(t, 2.4) || at(t, 2.8) || at(t, 3.2) || at(t, 15.2) || at(t, 15.6)))
                | (button::LEFT * u32::from(car)) | (button::RIGHT * u32::from(back)) | (button::RIGHT * u32::from(map));
            if turn != 0.0 {
                (input.touching, input.touch) = (1, [turn as f32 * 0.7, 0.0]);
                input.left = [turn as f32 * 0.7, 0.0];
            }
        }
        _ => {
            input.triggers = [f32::from(u8::from(brake)) * 0.8, f32::from(u8::from(go)) * 0.8];
            input.left = [turn as f32, 0.0];
            input.touching = u32::from(go || turn != 0.0);
            // A thumb's taps are found where the caps and the strip were drawn: see `thumb`.
            input.pressed = button::A * u32::from(car || map || back);
        }
    }
    input
}

/// A thumb coming down in the middle of a box of the picture, 1080 high.
fn on(box_: [f32; 4], size: (u32, u32)) -> DeviceInput {
    let wide = 1080.0 * size.0 as f32 / size.1.max(1) as f32;
    let [x, y] = [0.5 * (box_[0] + box_[2]), 0.5 * (box_[1] + box_[3])];
    DeviceInput { device: Device::Touch as u32, pads: 2, pressed: button::A, touch: [2.0 * x / wide - 1.0, 1.0 - 2.0 * y / 1080.0], ..Default::default() }
}

/// A thumb's tap at `t`: the cap of the car, the car before in the strip, or the cap of the map. Nothing at other times.
fn thumb(app: &App, t: f64, size: (u32, u32)) -> Option<DeviceInput> {
    let w = app.driving()?;
    let (car, back, map) = (at(t, 26.0) || at(t, 26.6), at(t, 27.2), at(t, 33.0));
    if car {
        return Some(on(w.car_cap(), size));
    }
    if back {
        // A phone asks once, with the first tap low on its glass, how it is to be steered: the second tap is the one.
        return w.strip().map(|strip| {
            let [x, y] = cars::spot(&strip, -1);
            on([x - 30.0, y - 60.0, x + 30.0, y + 10.0], size)
        });
    }
    if map {
        let cap = w.car_cap();
        return Some(on([cap[2], cap[1], cap[2] + cap[2] - cap[0], cap[3]], size));
    }
    None
}

/// One picture, as a shell hands it to the game.
fn picture(app: &mut App, time: &mut f64, input: DeviceInput) {
    *time += 1.0 / 60.0;
    app.advance_all(*time, &[Held { id: 1, model: 1, input }]);
}

/// Presses that stop the game at `at`, and go on again at `again`.
fn paused(input: &mut DeviceInput, t: f64, moment: f64) {
    let press = at(t, moment);
    match Device::from_u32(input.device) {
        Device::Keyboard => {
            input.keys |= key::ESCAPE * u32::from(press);
            input.keys_pressed |= key::ESCAPE * u32::from(press);
        }
        Device::Pad | Device::Remote => {
            input.pressed |= button::MENU * u32::from(press);
            input.buttons |= button::MENU * u32::from(press);
        }
        _ => {
            input.pressed |= button::A * u32::from(press);
            input.touch = [-0.92, 0.86];
        }
    }
}

fn edges(now: &mut DeviceInput, last: &DeviceInput) {
    if now.device == Device::Keyboard as u32 {
        now.keys_pressed |= now.keys & !last.keys;
        now.keys |= now.keys_pressed;
    } else {
        now.pressed |= now.buttons & !last.buttons;
        now.buttons |= now.pressed;
    }
}

/// A new player in Free Drive, holding `device`, on a phone when `small` says so.
fn begin(app: &mut App, device: Device, small: bool) -> DeviceInput {
    let first = DeviceInput { device: device as u32, pads: 2, ..Default::default() };
    app.advance(0.0, &first);
    app.fly_to(Go::Drive, &first);
    let _ = small;
    first
}

/// Keep a picture and a half-size copy for the sheet.
fn keep(stage: &mut Stage, app: &mut App, dir: &str, name: &str, sheet: &mut Vec<Picture>) {
    let picture = stage.picture_of(app);
    picture.save(&format!("{dir}/{name}.png"));
    sheet.push(half(&picture));
}

fn half(p: &Picture) -> Picture {
    let (w, h) = (p.size.0 / 2, p.size.1 / 2);
    let mut out = Picture::blank((w, h));
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let at = |dx: u32, dy: u32| u32::from(p.rgba[(((2 * y + dy) * p.size.0 + 2 * x + dx) * 4 + c) as usize]);
                out.rgba[((y * w + x) * 4 + c) as usize] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
    }
    out
}

pub fn run(args: &[String]) {
    let dir = &args[0];
    std::fs::create_dir_all(dir).expect("picture directory");
    let size = args.get(1).map_or((1280, 720), |s| crate::size(Some(s)));
    let quality = if args.get(2).is_some_and(|s| s == "mac") { guns_render::Quality::MAC } else { guns_render::Quality::TV };
    let mut stage = Stage::open(size, quality);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let saved = crate::player::known("begun yes\nover alaska-drive\n");
    let saved = saved.as_bytes();
    let land = stage.load_all(&Assets::read_for(&folder, saved).expect("the game's files")).expect("land");
    stage.load_pickup(&folder);
    let phone = size.1 < 500;
    for what in args.iter().skip(3) {
        let (kind, name) = what.split_once('-').unwrap_or((what.as_str(), "pad"));
        let mut app = App::new(Box::new(land.clone()), saved, false);
        app.set_shape(size);
        if matches!(kind, "first" | "strip" | "pause") && phone && device(name) == Some(Device::Touch) {
            app.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [47.0, 0.0, 47.0, 21.0] }));
        }
        let mut sheet = Vec::new();
        match kind {
            "first" => {
                let device = device(name).expect("keys, pad, remote or phone");
                let first = begin(&mut app, device, phone);
                let mut last = first;
                let mut t0 = 0.0;
                for tick in 1..=60 * 40 {
                    let t = f64::from(tick) / 60.0;
                    let mut input = if device == Device::Touch { thumb(&app, t, size).unwrap_or_else(|| held(device, t)) } else { held(device, t) };
                    edges(&mut input, &last);
                    last = input;
                    picture(&mut app, &mut t0, input);
                    let t = t0;
                    if tick % 120 == 0 {
                        stage.clouds(&app.scene().weather);
                        keep(&mut stage, &mut app, dir, &format!("{what}-{t:02.0}"), &mut sheet);
                    }
                }
            }
            "strip" | "pause" | "pause2" => {
                let device = device(name).unwrap_or(Device::Pad);
                let first = begin(&mut app, device, phone);
                let two = kind == "pause2";
                let stop = if kind == "strip" { 26.3 } else { 12.0 };
                let mut last = first;
                let mut time = 0.0;
                // Back stops the drive: a moment after any other press of it.
                let gap = if kind == "strip" { 0.0 } else { 0.4 };
                for tick in 1..=(60.0 * (stop + gap + 1.5)) as u32 {
                    let t = f64::from(tick) / 60.0;
                    let mut input = if device == Device::Touch { thumb(&app, t, size).unwrap_or_else(|| held(device, t)) } else { held(device, t) };
                    if two && tick == 30 {
                        let join = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() };
                        time += 1.0 / 60.0;
                        app.advance_all(time, &[Held { id: 1, model: 1, input }, Held { id: 2, model: 2, input: join }]);
                        last = input;
                        continue;
                    }
                    if kind != "strip" {
                        paused(&mut input, t, stop + gap);
                    }
                    edges(&mut input, &last);
                    last = input;
                    let other = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
                    time += 1.0 / 60.0;
                    if two {
                        app.advance_all(time, &[Held { id: 1, model: 1, input }, Held { id: 2, model: 2, input: other }]);
                    } else {
                        app.advance_all(time, &[Held { id: 1, model: 1, input }]);
                    }
                    let snap = if kind == "strip" { tick == (60.0 * (stop + 0.6)) as u32 } else { tick == (60.0 * (stop + gap)) as u32 + 12 };
                    if snap {
                        stage.clouds(&app.scene().weather);
                        keep(&mut stage, &mut app, dir, what, &mut sheet);
                        break;
                    }
                }
            }
            "split" => {
                begin(&mut app, Device::Pad, phone);
                // The first pad drives alone for a moment; then a second joins with A.
                for n in 1..=45 {
                    app.advance_all(f64::from(n) / 60.0, &[Held { id: 1, model: 1, input: held(Device::Pad, 0.0) }]);
                }
                let guest = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() };
                let mut last = held(Device::Pad, 0.0);
                for tick in 1..=60 * 29 {
                    let t = f64::from(45 + tick) / 60.0;
                    let mut mine = held(Device::Pad, t);
                    edges(&mut mine, &last);
                    last = mine;
                    let mut theirs = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: (button::A * u32::from(tick == 2)), triggers: [0.0, f32::from(u8::from(in_(t, 3.0, 29.0))) * 0.7], ..Default::default() };
                    if at(t, 26.0) {
                        theirs.pressed = button::Y;
                        theirs.buttons |= button::Y;
                    }
                    let (a, b) = (Held { id: 1, model: 1, input: mine }, Held { id: 2, model: 2, input: theirs });
                    app.advance_all(t, &[a, if tick == 1 { Held { input: guest, ..b } } else { b }]);
                    if [60 * 4, 60 * 26 + 20, 60 * 27 + 20].contains(&tick) {
                        stage.clouds(&app.scene().weather);
                        keep(&mut stage, &mut app, dir, &format!("split-{t:02.1}"), &mut sheet);
                    }
                }
            }
            _ => panic!("first-DEVICE, strip-DEVICE, pause-DEVICE, pause2-DEVICE or split"),
        }
        if !sheet.is_empty() {
            Picture::grid(&sheet, 5).save(&format!("{dir}/{what}-sheet.png"));
        }
        println!("{what}: {} pictures", sheet.len());
    }
}
