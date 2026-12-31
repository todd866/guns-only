//! The apps' own demo and a landing, flown without a display and faster or slower than life.

use crate::offscreen::Stage;
use guns_app::flight::Begin;
use guns_app::mission::rejoin::Part;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Assets, Go, Traveller};
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::math::{G0, atan2, cos, wrap_pi};
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, DeviceInput, V3, button};
use guns_render::Quality;

/// Seconds into the demo, and what is on the screen then.
const PICTURES: [(f64, &str); 7] = [
    (1.0, "1-cockpit"),
    (6.0, "2-turning"),
    (10.5, "3-chase"),
    (15.0, "4-corrected"),
    (18.0, "5-paused"),
    (22.0, "6-remote"),
    (26.0, "7-remote-turn"),
];

/// Exposure, clouds and eyesight carry over from one frame to the next, so a picture needs a few before it.
const LEAD: f64 = 12.0 / 60.0;

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

struct Print;
impl log::Log for Print {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("guns")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            println!("{}", r.args());
        }
    }
    fn flush(&self) {}
}

/// The game's files, loaded, and somewhere to draw. `args` are a folder to write, a size and the detail.
pub fn begin<'a>(args: &'a [String], demo: bool, saved: &[u8]) -> (Stage, App, (u32, u32), &'a str) {
    log::set_logger(&Print).expect("the only logger");
    log::set_max_level(log::LevelFilter::Info);
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let quality = match args.get(2).map(String::as_str) {
        Some("1") => Quality::MAC,
        Some("phone") => Quality::PHONE,
        // A reference for comparing the same pose with and without scene enlargement.
        Some("native") => Quality { scale:1.0, ..Quality::TV },
        _ => Quality::TV,
    };
    let mut stage = Stage::open(size, quality);
    let started = std::time::Instant::now();
    let assets = Assets::read_for(FILES.as_ref(), saved).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    println!("loaded in {:.1} s on {}", started.elapsed().as_secs_f64(), stage.device_name());
    let mut app = App::new(Box::new(ground), saved, demo);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    app.set_machine(&stage.device_name());
    (stage, app, size, folder)
}

pub fn keep(stage: &mut Stage, app: &App, size: (u32, u32), file: String) {
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&file);
    let jet = &app.frame().player;
    println!("{file}: {:.0} kt, {:.0} m, {:.1} G, alpha {:.1}", to_kt(jet.cas), jet.pos.y, jet.g, to_deg(jet.alpha));
}

pub fn fly(args: &[String], projector: bool) {
    let (mut stage, mut app, size, folder) = begin(args, true, b"");
    let mut left = PICTURES.iter().take(if projector { 2 } else { PICTURES.len() }).peekable();
    for i in 0.. {
        let t = i as f64 / 60.0;
        app.advance(t, &DeviceInput::default());
        let Some((at, name)) = left.peek() else { break };
        stage.show_life(&mut app);
        let mut scene = app.scene();
        if projector { scene.seat = guns_render::Seat::Hud; }
        if t < *at && t >= *at - LEAD {
            stage.draw(&scene);
        } else if t >= *at {
            if projector {
                artwork(&scene, &app.overlay(size), size, &format!("{folder}/{name}.hud"));
                stage.panel_sheet(scene.frame,&format!("{folder}/{name}"));
                stage.picture(&scene).save(&format!("{folder}/{name}-outside.png"));
            } else {
                keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            }
            left.next();
        }
    }
}

/// The world behind the glass is a separate plate. Keep the camera in aircraft
/// axes and the projector in pixels so the flight deck and curves stay editable.
fn artwork(scene: &guns_render::Scene<'_>, overlay: &guns_render::Overlay, size: (u32,u32), file: &str) {
    use std::fmt::Write;
    let jet = &scene.frame.player;
    let cam = scene.camera;
    let mut out = format!("{} {} {}\n",size.0,size.1,cam.fov_y);
    for v in [cam.eye - jet.pos,cam.att.right(),cam.att.up(),cam.att.forward()] {
        let p = jet.att.unrotate(v);
        writeln!(out,"{} {} {}",p.x,p.y,p.z).unwrap();
    }
    assert!(overlay.projected_lines().next().is_some(), "no instruments for {file}");
    for ([x,y,u,v],width,light) in overlay.projected_lines() {
        writeln!(out,"{x} {y} {u} {v} {width} {light}").unwrap();
    }
    std::fs::write(file,out).expect("write the projector lines");
}

/// Keep a world plate without advancing the replay or changing the pilot's eye.
fn pilot_plate(stage: &mut Stage, app: &App, size: (u32,u32), folder: &str, name: &str) {
    let mut scene = app.scene();
    assert_eq!(scene.seat,guns_render::Seat::Cockpit);
    artwork(&scene,&app.overlay(size),size,&format!("{folder}/{name}.hud"));
    stage.panel_sheet(scene.frame,&format!("{folder}/{name}"));
    scene.seat = guns_render::Seat::Hud;
    for _ in 0..8 { stage.draw(&scene); }
    stage.picture(&scene).save(&format!("{folder}/{name}-outside.png"));
}

/// `guns go DIRECTORY WHAT [WIDTHxHEIGHT] [detail] [WHEN]`: from the valley to something there is to fly in the
/// north, the way the apps go, by the words of `Go::read` and `When::ALL`. Then a picture from the cockpit and
/// one from outside, on arrival and as it flies on by itself, off the ground if it stands on it.
pub fn go(args: &[String]) {
    let word = |i: usize, usual: &str| args.get(i).cloned().unwrap_or_else(|| usual.into());
    let what = word(1, "alaska-knik");
    let when = word(4, "september");
    let args = [word(0, ""), word(2, "1280x720"), word(3, "1")];
    let (mut stage, mut app, size, folder) = begin(&args, false, format!("begun yes\nmet speed height ring compass power ground load runway ladder\nwhen {when}").as_bytes());
    let mut traveller = Traveller::new(FILES.as_ref());
    let destination = Go::read(&what).expect("something to fly");
    app.fly_to(destination, &DeviceInput::default());
    if let Some(craft) = app.wants() {
        let files = guns_app::CraftAssets::read(craft, FILES.as_ref()).and_then(guns_app::CraftAssets::prepared).unwrap();
        stage.bring(&mut app, &files);
    }
    let set_off = std::time::Instant::now();
    let mut time = 0.0;
    let mut longest = 0.0f64;
    while app.bound_for().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput::default());
        let began = std::time::Instant::now();
        stage.travel(&mut traveller, &mut app);
        longest = longest.max(began.elapsed().as_secs_f64());
    }
    println!("there after {:.1} s, {:.0} ms of it with nothing moving", set_off.elapsed().as_secs_f64(), longest * 1e3);
    if let Some(life) = app.life() {
        println!("about: {} on the roads, {} flocks, {} people", life.traffic().count(), life.flocks().count(), life.folk().count());
    }
    for (i, seconds) in [4.0, 16.0, 40.0].into_iter().enumerate() {
        for view in ["cockpit", "chase"] {
            for frame in 0..(seconds * 30.0) as u32 {
                time += 1.0 / 60.0;
                let input = match app.frame().approach.leg {
                    _ if what == "canyon-storm" && time < 27.0 => slide(-1.0),
                    Leg::LineUp if i > 0 => DeviceInput { pressed: button::CLICK, buttons: button::CLICK, ..slide(0.0) },
                    Leg::Rotate => slide(-0.5),
                    _ if app.frame().approach.flare => slide(-0.7),
                    _ => slide(0.0),
                };
                app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
                if frame + 14 > (seconds * 30.0) as u32 {
                    stage.show_life(&mut app);
                    stage.draw(&app.scene());
                }
            }
            keep(&mut stage, &app, size, format!("{folder}/{what}-{when}-{}-{view}.png", i + 1));
            app.advance(time, &other_view());
        }
    }
}

/// `guns controls FOLDER [WIDTHxHEIGHT]`: real 1080p captures of the corner controller picture in dogfight
/// on an ordinary pad (with afterburner lit and padlocked), on an 8BitDo/positional pad, on the Apple TV remote,
/// and beside the pause menu.
pub fn controls(args: &[String]) {
    use guns_core::{Held, UNSURE};
    let (mut stage, mut app, size, folder) = begin(args, false, b"begun yes\nview chase\nmet speed height ring compass power ground load runway ladder\n");
    let mut traveller = Traveller::new(FILES.as_ref());
    app.fly_to(Go::Dogfight, &DeviceInput::default());
    let mut time = 0.0;
    while app.bound_for().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput::default());
        stage.travel(&mut traveller, &mut app);
    }
    let ordinary = |input: DeviceInput| Held { id: 1, model: 10, input: DeviceInput { device: Device::Pad as u32, pads: 1, ..input } };
    let eight_bit_do = |input: DeviceInput| Held { id: 2, model: 77 | UNSURE, input: DeviceInput { device: Device::Pad as u32, pads: 1, ..input } };
    let remote = |input: DeviceInput| Held { id: 3, model: 5, input: DeviceInput { device: Device::Remote as u32, pads: 1, ..input } };

    // 1. Ordinary pad in dogfight: push RT up into afterburner and tap A for padlock.
    for i in 0..190 {
        time += 1.0 / 60.0;
        let rt = if i == 90 { 0.0 } else { 1.0 };
        let a = if i == 175 { button::A } else { 0 };
        app.advance_all(time, &[ordinary(DeviceInput { triggers: [0.0, rt], buttons: a, pressed: a, ..Default::default() })]);
        if i > 175 {
            stage.show_life(&mut app);
            stage.draw(&app.scene());
        }
    }
    keep(&mut stage, &app, size, format!("{folder}/1-pad-dogfight.png"));

    // 2. Switch to Apple TV remote (after 0.6 s idle): sideways remote + "FULL POWER, BY ITSELF".
    for _ in 0..42 {
        time += 1.0 / 60.0;
        app.advance_all(time, &[ordinary(DeviceInput::default()), remote(DeviceInput::default())]);
    }
    time += 1.0 / 60.0;
    app.advance_all(time, &[ordinary(DeviceInput::default()), remote(DeviceInput { buttons: button::CLICK, pressed: button::CLICK, ..Default::default() })]);
    for _ in 0..14 {
        time += 1.0 / 60.0;
        app.advance_all(time, &[ordinary(DeviceInput::default()), remote(DeviceInput::default())]);
        stage.show_life(&mut app);
        stage.draw(&app.scene());
    }
    keep(&mut stage, &app, size, format!("{folder}/2-remote-dogfight.png"));

    // 3. Switch to 8BitDo / positional pad (UNSURE model): filled physical face buttons + symmetrical sticks.
    for _ in 0..42 {
        time += 1.0 / 60.0;
        app.advance_all(time, &[eight_bit_do(DeviceInput::default()), remote(DeviceInput::default())]);
    }
    time += 1.0 / 60.0;
    app.advance_all(time, &[eight_bit_do(DeviceInput { buttons: button::A, pressed: button::A, ..Default::default() }), remote(DeviceInput::default())]);
    for _ in 0..14 {
        time += 1.0 / 60.0;
        app.advance_all(time, &[eight_bit_do(DeviceInput::default()), remote(DeviceInput::default())]);
        stage.show_life(&mut app);
        stage.draw(&app.scene());
    }
    keep(&mut stage, &app, size, format!("{folder}/3-8bitdo-dogfight.png"));

    // 4. Pause menu with the controller picture visible beside it.
    time += 1.0 / 60.0;
    app.advance_all(time, &[eight_bit_do(DeviceInput { buttons: button::MENU, pressed: button::MENU, ..Default::default() })]);
    stage.draw(&app.scene());
    keep(&mut stage, &app, size, format!("{folder}/4-paused-8bitdo.png"));
}

/// `guns dogfight FOLDER [WIDTHxHEIGHT] [detail] [remote|keys|pad|touch|touch-full] [low] [cockpit] [lock]`.
/// Fly the opening fight through the chosen controls. Keep the first
/// solution, first hit, outcome and next pass separately. Use low to
/// repeat the pass from the free flight altitude in the valley. With
/// touch-full the pilot also advances the lever a second into the flight.
/// Add lock to track through the pass. Add clip=25 for six seconds of
/// consecutive pictures at 30 Hz starting 25 seconds into this replay.
pub fn dogfight(args: &[String]) {
    use guns_app::dogfight::Phase;
    // Keep the same hands, pass and camera for comparisons at different projector settings.
    let light = args.iter().find_map(|a| a.strip_prefix("hud=")).map_or_else(
        || guns_app::Settings::default().hud,
        |n| n.parse::<u8>().ok().filter(|v| (1..=10).contains(v)).expect("hud=1 to hud=10"),
    );
    let mut saved = format!("begun yes\nmet speed height ring compass power ground load runway ladder\nhud {light}\n");
    let strip = args.iter().any(|a| a == "strip");
    let plates = args.iter().skip(4).any(|a| a == "plates");
    let clip = args.iter().skip(4).find_map(|a| a.strip_prefix("clip=")).map(|sec| {
        sec.parse::<u32>().ok().filter(|s| *s <= 114).expect("clip=0 to clip=114") * 60
    });
    for option in args.iter().skip(4) {
        match option.as_str() {
            "cockpit" | "plates" => saved.push_str("fight-cockpit on\n"),
            "scales" => saved.push_str("scales on\n"),
            _ => {}
        }
    }
    let (mut stage, mut app, size, folder) = begin(args, false, saved.as_bytes());
    let device = match args.get(3).map(String::as_str) {
        None | Some("remote") => Device::Remote,
        Some("keys") => Device::Keyboard,
        Some("pad") => Device::Pad,
        Some("touch" | "touch-full") => Device::Touch,
        Some(other) => panic!("expected remote, keys, pad, touch or touch-full, got {other}"),
    };
    crate::phone(&mut app, device, size);
    let mut traveller = Traveller::new(FILES.as_ref());
    match args.get(4).map(String::as_str) {
        None | Some("cockpit" | "scales" | "plates" | "lock") => app.fly_to(Go::Dogfight, &DeviceInput::default()),
        Some(a) if a.starts_with("hud=") || a.starts_with("clip=") => app.fly_to(Go::Dogfight, &DeviceInput::default()),
        Some("low") => app.fight_low(),
        Some(other) => panic!("expected low, cockpit, plates, scales, lock or hud=1 to hud=10, got {other}"),
    }
    let mut time = 0.0;
    while app.bound_for().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput::default());
        stage.travel(&mut traveller, &mut app);
    }
    let mut pilot = Player::new(device, Skill::First);
    let from = time;
    let mut taken = [false; 8];
    let full = args.get(3).is_some_and(|s| s == "touch-full");
    let lock = args.iter().skip(4).any(|a| a == "lock");
    // Look out to the right while the keyboard pilot flies the opening
    // break. The normal look input springs back on release.
    let scan = device == Device::Keyboard && args.iter().skip(4).any(|a| a == "scan");
    let mut frame: u32 = 0;
    while time - from < 120.0 && !taken[6] {
        time += 1.0 / 60.0;
        frame += 1;
        if full && frame == 60 { app.slide(Some(1.0)); }
        if full && frame == 61 { app.slide(None); }
        let mut input = pilot.input(&app, 1.0 / 60.0);
        if strip {
            input.keys = match frame {
                1..=60 | 301..=360 => guns_core::key::RIGHT,
                61..=200 | 361..=540 => guns_core::key::DOWN,
                201..=300 => guns_core::key::LEFT,
                _ => 0,
            };
        }
        if scan && (90..155).contains(&frame) { input.keys |= guns_core::key::L; }
        if lock && frame == 30 {
            match device {
                Device::Keyboard => input.keys_pressed |= guns_core::key::T,
                Device::Touch => input.triggers[0] = 1.0,
                Device::Pad => input.pressed |= button::A,
                Device::Remote => input.pressed |= button::PLAY_PAUSE,
                Device::None => unreachable!(),
            }
        }
        app.advance(time, &input);
        if strip {
            if frame == 1 || frame.is_multiple_of(54) && frame < 594 || frame == 600 {
                stage.show_life(&mut app);
                stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/strip-{frame:03}.png"));
            }
            if frame == 600 { break; }
            continue;
        }
        if scan && [60,105,135,154,165,180,210].contains(&frame) {
            let scene = app.scene();
            let jet = scene.frame.player;
            let angle = scene.camera.att.forward().angle_to(jet.att.forward()).to_degrees();
            let width = scene.camera.fov_y.to_degrees();
            println!("picture {frame}, {angle:.1} deg off nose, {width:.1} deg vertical, {:.1} G", jet.g);
        }
        if let Some(start) = clip && frame > start && frame <= start+360 && frame.is_multiple_of(2) {
            stage.show_life(&mut app);
            let index = (frame-start)/2;
            stage.picture_under(&app.scene(),&app.overlay(size)).save(&format!("{folder}/clip-{index:03}.png"));
        }
        let (t, f) = (time - from, app.dogfight());
        let (phase, shots, hits) = (f.phase, f.guns.shots, f.guns.hits);
        let closing = lock && !taken[7] && phase == Phase::Fight && f.aim.is_some_and(|a| {
            a.in_range() && (0.035..0.075).contains(&a.off)
        });
        let now = [
            t > 1.5, f.phase == Phase::Fight, t > 12.0, f.aim.is_some_and(|a| a.ready()),
            f.guns.hits > 0, f.phase == Phase::Won, f.won > 0 && taken[5] && f.phase == Phase::Fight, closing,
        ];
        let names = ["1-coming", "2-pass", "3-turn", "4-sight", "5-hit", "6-down", "7-next", "3-closing"];
        for (i, name) in names.into_iter().enumerate() {
            if now[i] && !taken[i] {
                taken[i] = true;
                // Settle the renderer without flying past a brief firing opportunity.
                for _ in 0..14 {
                    stage.show_life(&mut app);
                    stage.draw(&app.scene());
                }
                keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
                if lock {
                    println!("{name} locked {}, {} projected strokes",app.padlocked(),app.overlay(size).projected_lines().count());
                }
                if plates && matches!(name,"1-coming" | "4-sight") {
                    pilot_plate(&mut stage,&app,size,folder,name);
                }
                println!("{name} at {t:.1} s, {shots} rounds, {hits} hits");
            }
        }
        if phase == Phase::Lost { break; }
    }
    let f = app.dogfight();
    println!("{device:?} {:?} after {:.1} s, {} rounds, {} hits, {} won", f.phase, time-from, f.guns.shots, f.guns.hits, f.won);
}

/// A take-off, and then the overhead break to a landing, both by remote: a picture of every leg from the
/// cockpit and from behind.
pub fn landing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"");
    let mut time = 0.0;
    let mut frames = |app: &mut App, n: u32, input: DeviceInput| {
        for _ in 0..n {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: if input.device == 0 { Device::Remote as u32 } else { input.device }, ..input });
        }
    };
    frames(&mut app, 5, DeviceInput::default());
    let (mut leg, mut since) = (Leg::None, 0);
    let mut taken = 0;
    for (flight, go) in [("1-take-off", Go::TakeOff), ("2-overhead", Go::Land)] {
        app.fly_to(go, &DeviceInput::default());
        for _ in 0..240 * 60 {
            let a = app.frame().approach;
            let now = if a.flare { Leg::RollOut } else { a.leg };
            (leg, since) = if now == leg { (leg, since + 1) } else { (now, 0) };
            let input = match a.leg {
                Leg::LineUp if since == 90 => DeviceInput { pressed: button::CLICK, buttons: button::CLICK, ..slide(0.0) },
                _ if a.flare => slide(-0.7),
                _ => slide(0.0),
            };
            frames(&mut app, 1, input);
            // Some way into the leg, when it looks like itself.
            let look_at = match a.leg {
                Leg::None => u32::MAX,
                Leg::RollOut if a.grade.is_some() => since,
                Leg::Initial | Leg::Downwind | Leg::Base => 500,
                Leg::Final if a.flare => 30,
                Leg::Final => 700,
                Leg::Break => 240,
                Leg::Away => 150,
                _ => 60,
            };
            if since == look_at {
                taken += 1;
                for view in ["chase", "cockpit"] {
                    for _ in 0..(LEAD * 60.0) as u32 {
                        frames(&mut app, 1, input);
                        stage.draw(&app.scene());
                    }
                    let what = if a.flare { "Flare".into() } else { format!("{:?}", a.leg) };
                    keep(&mut stage, &app, size, format!("{folder}/{flight}-{taken:02}-{what}-{view}.png"));
                    if view == "cockpit" && args.iter().any(|arg| arg=="plates") && a.leg == Leg::Final {
                        let scene = app.scene();
                        stage.panel_sheet(scene.frame,&format!("{folder}/{what}"));
                        if !a.flare {
                            // Freeze the pilot and vary only the landing errors. The
                            // mirrored pair must move both needles across neutral.
                            let mut sample = scene.frame.clone();
                            sample.approach.active = true;
                            sample.approach.flare = false;
                            sample.approach.distance = 1200.0;
                            sample.approach.heading = sample.player.att.forward().heading();
                            for (tag,side) in [("right-high",1.0),("left-low",-1.0)] {
                                sample.approach.lateral = 45.0*side;
                                sample.approach.vertical = 30.0*side;
                                stage.panel_sheet(&sample,&format!("{folder}/check-{tag}"));
                            }
                            for (angle,fpm) in [(10,-500),(12,0),(14,500),(18,1000),(-8,-7000),(36,7000)] {
                                let mut tapes = sample.clone();
                                tapes.player.alpha = guns_core::units::deg(f64::from(angle));
                                tapes.player.dials.gauge = 0.6+0.02*(angle-12) as f32;
                                tapes.player.vel.y = f64::from(fpm)*guns_core::units::FT/60.0;
                                stage.panel_sheet(&tapes,&format!("{folder}/tapes-{angle}"));
                            }
                            // Turn the nose right while leaving the runway fixed.
                            let turn = guns_core::Quat::from_heading_pitch_bank(std::f64::consts::FRAC_PI_2,0.0,0.0);
                            sample.player.att = turn * sample.player.att;
                            stage.panel_sheet(&sample,&format!("{folder}/check-quarter-turn"));
                            // Vary the two needles independently across the long
                            // approach arc, the compressed arc and a drum carry.
                            for (knots,feet,mach) in [(60,980,0.1),(100,1000,0.5),(150,1100,0.6),
                                (200,1250,0.7),(300,9950,0.8),(400,10000,0.9),(600,11800,1.4),
                                (850,12500,2.2),(900,12750,2.3)] {
                                sample.player.cas = f64::from(knots)*guns_core::units::KT;
                                sample.player.pos.y = f64::from(feet)*guns_core::units::FT;
                                sample.player.mach = mach;
                                stage.panel_sheet(&sample,&format!("{folder}/dial-{knots}"));
                            }
                        }
                    }
                    frames(&mut app, 1, other_view());
                }
            }
            if a.grade.is_some() || flight.starts_with('1') && a.leg == Leg::None && app.frame().player.pos.y > 700.0 {
                break;
            }
        }
    }
}

/// Everything there is to see of flying beside somebody, with a stick and a throttle that somebody works as the
/// marks say: `guns wing FOLDER [WxH] [detail] [pad|touch]`. Catching up, following, beside him, close, in a turn, under
/// him, past him, too near, blind and answered.
pub fn wing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"begun yes\njoined 9");
    let device = if args.get(3).is_some_and(|d| d == "touch") { Device::Touch } else { Device::Pad };
    crate::phone(&mut app, device, size);
    let mut time = 0.0;
    let mut fly = |app: &mut App, how: Hand, pressed: u32| {
        time += 1.0 / 60.0;
        let mut input = how.input(app, device);
        (input.device, input.pressed, input.buttons, input.pads) = (device as u32, pressed, pressed, 1);
        app.advance(time, &input);
    };
    for _ in 0..5 {
        fly(&mut app, Hand::Off, 0);
    }
    app.start(Begin::Join);
    let mut shoot = |app: &mut App, fly: &mut dyn FnMut(&mut App, Hand, u32), how: Hand, name: &str| {
        for view in ["chase", "cockpit"] {
            for _ in 0..(LEAD * 60.0) as u32 {
                fly(app, how, 0);
                stage.draw(&app.scene());
            }
            keep(&mut stage, app, size, format!("{folder}/{name}-{view}.png"));
            // On glass a second finger changes the view, and here it is the same button.
            fly(app, how, if device == Device::Touch { button::PLAY_PAUSE } else { button::R3 });
        }
    };
    let until = |app: &mut App, fly: &mut dyn FnMut(&mut App, Hand, u32), how: Hand, what: &str, is: &dyn Fn(&App) -> bool| {
        for _ in 0..240 * 60 {
            if is(app) {
                return;
            }
            fly(app, how, 0);
        }
        println!("never {what}: {:?}", app.frame().wing);
    };
    for (name, distance) in [("01-far", 1_350.0), ("02-nearer", 700.0), ("03-near", 260.0)] {
        until(&mut app, &mut fly, Hand::On, name, &|a| a.frame().wing.distance < distance);
        shoot(&mut app, &mut fly, Hand::On, name);
    }
    let in_place = |a: &App| a.frame().wing.settled > 3.0;
    until(&mut app, &mut fly, Hand::On, "following", &in_place);
    shoot(&mut app, &mut fly, Hand::On, "04-following");
    for name in ["05-beside", "06-close"] {
        app.closer();
        for _ in 0..60 {
            fly(&mut app, Hand::On, 0);
        }
        until(&mut app, &mut fly, Hand::On, name, &in_place);
        shoot(&mut app, &mut fly, Hand::On, name);
    }
    app.lead_turns(-25.0);
    for _ in 0..12 * 60 {
        fly(&mut app, Hand::On, 0);
    }
    shoot(&mut app, &mut fly, Hand::On, "07-turning");
    app.lead_turns(0.0);
    for _ in 0..12 * 60 {
        fly(&mut app, Hand::On, 0);
    }
    app.closer();
    for step in 1..=3u8 {
        until(&mut app, &mut fly, Hand::On, "crossing", &|a| a.frame().wing.crossing == step);
        for _ in 0..150 {
            fly(&mut app, Hand::On, 0);
        }
        shoot(&mut app, &mut fly, Hand::On, &format!("08-under-{step}"));
    }
    until(&mut app, &mut fly, Hand::On, "across", &|a| a.frame().wing.crossing == 0);
    until(&mut app, &mut fly, Hand::Fast, "past him", &|a| a.frame().wing.phase == WingPhase::Overshot);
    shoot(&mut app, &mut fly, Hand::On, "09-past");
    until(&mut app, &mut fly, Hand::On, "back", &in_place);
    until(&mut app, &mut fly, Hand::AtHim, "too near", &|a| a.frame().wing.avoiding);
    shoot(&mut app, &mut fly, Hand::On, "10-too-near");
    until(&mut app, &mut fly, Hand::Away, "blind", &|a| a.frame().wing.blind.is_some());
    shoot(&mut app, &mut fly, Hand::Off, "11-blind");
    until(&mut app, &mut fly, Hand::Off, "answered", &|a| a.frame().wing.blind.is_some_and(|t| t > 6.0));
    shoot(&mut app, &mut fly, Hand::On, "12-visual");
}

/// A rejoin in a turn, by a scripted player: `guns rejoin FOLDER [WxH] [detail] [pad|touch|remote] [go] [first|expert]`. On
/// the way in, too fast, going past, coming back, beside him, and the page at the end.
pub fn rejoin(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"begun yes\nview chase");
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let device = match word(3) {
        "touch" => Device::Touch,
        "remote" => Device::Remote,
        _ => Device::Pad,
    };
    crate::phone(&mut app, device, size);
    app.fly_to(Go::Follow, &DeviceInput::default());
    let go: u32 = word(4).parse().unwrap_or(0);
    for _ in 0..go {
        app.another_go();
    }
    let mut player = Player::new(device, if word(5) == "expert" { Skill::Expert } else { Skill::First });
    let (mut time, mut taken, mut waits) = (1.0, Vec::new(), 0);
    while time < 260.0 {
        time += 1.0 / 60.0;
        let input = player.input(&app, 1.0 / 60.0);
        app.advance(time, &input);
        let Some(run) = app.run() else { break };
        let r = run.rejoin().expect("a rejoin");
        let name = match r.part {
            _ if run.stage == guns_app::mission::Stage::Done => "7-end",
            Part::Coming if r.past.is_some() => "",
            Part::Coming if r.now > 4.0 && app.frame().wing.distance > 500.0 => "1-coming",
            Part::Coming if app.frame().wing.distance < 240.0 => "2-nearly",
            Part::Past if r.past.is_none() => "3-too-fast",
            Part::Past => "4-past",
            Part::Back => "5-back",
            Part::Beside => "6-beside",
            _ => "",
        };
        // Some way into each part, when it looks like itself.
        waits = if name.is_empty() || taken.contains(&name) { 0 } else { waits + 1 };
        if waits > 96 - (LEAD * 60.0) as u32 {
            stage.draw(&app.scene());
        }
        if waits >= 96 {
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            taken.push(name);
            if name == "7-end" {
                break;
            }
        }
    }
}

/// Hands on a stick and a throttle.
#[derive(Clone, Copy)]
enum Hand {
    Off,
    /// To the circle, with the power the display asks for.
    On,
    /// The same with all the power there is.
    Fast,
    AtHim,
    Away,
}

impl Hand {
    fn input(self, app: &App, device: Device) -> DeviceInput {
        let f = app.frame();
        let (jet, w) = (&f.player, &f.wing);
        let lead = w.lead.and_then(|id| f.jet(id));
        let to = match self {
            Hand::Off => return DeviceInput::default(),
            Hand::On | Hand::Fast => w.cue,
            Hand::AtHim => lead.map_or(w.cue, |l| l.pos + l.vel * 0.3 - jet.pos),
            Hand::Away => V3::from_heading(lead.map_or(0.0, |l| l.vel.heading()) + 2.4, 0.0),
        };
        let close = w.distance < 120.0;
        let aside = wrap_pi(to.heading() - jet.vel.heading());
        let (_, _, now) = jet.att.heading_pitch_bank();
        let his = lead.filter(|_| w.distance < 600.0).map_or(0.0, |l| l.att.heading_pitch_bank().2);
        let bank = (his + atan2(jet.tas * if close { 0.65 } else { 0.5 } * aside, G0)).clamp(-1.0, 1.0);
        let roll = 0.55 * wrap_pi(bank - now) - 0.1 * jet.rates.x;
        let g = (1.0 + jet.tas / G0 * 0.5 * (to.elevation() - jet.vel.elevation())) / cos(now).max(0.4);
        let pitch = if g > 1.0 { (g - 1.0) / 7.0 } else { (g - 1.0) / 2.0 };
        // The stick is softened in the middle: go round that, and past the part where it does nothing.
        let dead = if device == Device::Pad { 0.14 } else { 0.0 };
        let stick = |x: f64| if x.abs() < 0.003 { 0.0 } else { (dead + (1.0 - dead) * (x.abs() / 0.68).min(1.0)).copysign(x) as f32 };
        let power = if matches!(self, Hand::Fast | Hand::AtHim | Hand::Away) { 0.4 } else { w.power };
        let push = if power.abs() > 0.03 { (3.0 * power).clamp(-1.0, 1.0) as f32 } else { 0.0 };
        DeviceInput { left: [stick(roll), -stick(pitch)], triggers: [(-push).max(0.0), push.max(0.0)], touching: 1, ..Default::default() }
    }
}

/// From cold on the ramp out to the runway behind a leader, by remote, with a picture of each part.
pub fn ramp(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"");
    app.start(Begin::Ramp);
    let (mut time, mut taken) = (0.0, Vec::new());
    for i in 0..340 * 60 {
        let f = app.frame();
        let (step, t) = (f.start.step, f.taxi);
        let click = matches!(step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && i % 90 == 89;
        // Once it has started it is told to go now and then, whether it stands or not.
        let click = click || t.on && step == StartStep::Running && i % 300 == 0;
        let thumb = slide(0.0);
        let input = if click { DeviceInput { pressed: button::CLICK, buttons: button::CLICK, ..thumb } } else { thumb };
        let name = match step {
            StartStep::Cold => "1-cold",
            StartStep::Dark => "2-dark",
            StartStep::Counting if f.start.count == 5 => "3-counting",
            StartStep::Turning if f.start.turning > 0.8 => "4-waking",
            StartStep::Running if t.on && t.left < 830.0 => "5-out",
            _ => "",
        };
        let name = match name {
            "5-out" if t.left < 60.0 => "8-onto-the-runway",
            "5-out" if t.left < 230.0 => "7-near-the-end",
            "5-out" if t.left < 520.0 => "6-along",
            _ if !t.on && f.approach.leg == Leg::LineUp && f.wing.since.is_some_and(|s| s > 6.0) => "9-he-goes",
            other => other,
        };
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        if !name.is_empty() && !taken.contains(&name) {
            taken.push(name);
            for _ in 0..(LEAD * 60.0) as u32 {
                time += 1.0 / 60.0;
                app.advance(time, &DeviceInput { device: Device::Remote as u32, ..thumb });
                stage.draw(&app.scene());
            }
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            // Every other one from the cockpit.
            time += 1.0 / 60.0;
            app.advance(time, &other_view());
        }
        if taken.contains(&"9-he-goes") {
            break;
        }
    }
}

/// Ninety aircraft waiting in layers, all turning the same way, seen by somebody among them.
pub fn crowd(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"");
    app.start(Begin::Join);
    app.fill_the_sky(90);
    let mut time = 0.0;
    for i in 0..15 * 60 {
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, ..slide(0.0) });
        if i >= 15 * 60 - 12 {
            stage.draw(&app.scene());
        }
    }
    keep(&mut stage, &app, size, format!("{folder}/crowd.png"));
}

/// A thumb on the ring, away from the player or toward him.
fn slide(y: f32) -> DeviceInput {
    DeviceInput { left: [0.0, y], ..Default::default() }
}
/// A remote has no button for it.
fn other_view() -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pressed: button::R3, buttons: button::R3, ..Default::default() }
}

/// Freeze the same eye in the dogfight and exercise the actual resize and
/// exposure transitions. No HUD overlay here: these are the model's screens.
fn deck_check(stage: &mut Stage, app: &App, size: (u32,u32), folder: &str) {
    use guns_render::{Overlay,Scene};
    let clear = Overlay::new(size);
    let scene = app.scene();
    assert_eq!(scene.seat,guns_render::Seat::Cockpit);
    // Hold the eye still through an actual gear cycle. At both door
    // openings the legs are still at their previous stops.
    let mut gear = guns_flight::Gear::default();
    for (name,down,seconds) in [("up",false,0.0),("select-down",true,0.25),
        ("locked",true,8.0),("select-up",false,0.25),("stowed",false,8.0)] {
        gear.down = down;
        for _ in 0..(seconds/guns_core::DT) as usize { gear.step(true); }
        let mut sample = scene.frame.clone();
        sample.player.surfaces.gear = gear.leg as f32;
        sample.player.surfaces.gear_indication = Some(gear.indication());
        let gear_scene = Scene { frame:&sample, ..scene };
        let picture = stage.picture_by(|r,out| {
            r.cut();
            for _ in 0..6 { r.draw(&gear_scene,out); }
        },&clear);
        picture.save(&format!("{folder}/gear-{name}.png"));
    }
    let mut asleep = scene.frame.clone();
    asleep.pilot.awake = 0.0;
    let black = Scene { frame:&asleep, ..scene };
    let mut narrowing = scene.frame.clone();
    narrowing.pilot.tunnel = 0.70;
    narrowing.pilot.grey = 0.68;
    let grey = Scene { frame:&narrowing, ..scene };
    let light = |pixels: &[u8]| pixels.as_chunks::<4>().0.iter().map(|p| u64::from(p[1])).sum::<u64>();
    let mut reference = None;
    for percent in [100,50,75,60] {
        let pose = stage.picture_by(|r,out| {
            r.rescale(percent as f32/100.0);
            r.cut();
            for _ in 0..6 { r.draw(&scene,out); }
        },&clear);
        pose.save(&format!("{folder}/panel-{percent}.png"));
        if size == (1600,900) {
            // The keys occupy these pixels in this frozen 16:9 shot. Check
            // their actual edges, not the contrast of the surrounding land.
            let edges: Vec<i16> = pose.rgba.as_chunks::<6400>().0.iter().skip(288).take(120).flat_map(|row| {
                row[670*4..930*4].as_chunks::<4>().0.windows(2).map(|p| i16::from(p[1][1])-i16::from(p[0][1]))
            }).collect();
            let base = reference.get_or_insert_with(|| edges.clone());
            let error: u64 = edges.iter().zip(base.iter()).map(|(a,b)| u64::from(a.abs_diff(*b))).sum();
            let mean = error as f64/edges.len() as f64;
            println!("deck {percent}%: mean error in keypad edges {mean:.3}");
            assert!(mean<2.0,"key edges lost at {percent}%");
        }
        let faded = stage.picture(&grey);
        let off = stage.picture(&black);
        let normal = light(&pose.rgba);
        let dim = light(&faded.rgba);
        let dark = light(&off.rgba);
        assert!(normal > dim && dim > dark,"{percent}%: {normal} {dim} {dark}");
        // A display curve may have a black pedestal. Compare with the
        // outside view through the same film at the same exposure.
        let open = stage.picture(&Scene { seat:guns_render::Seat::Hud, ..black });
        let difference = off.rgba.iter().zip(&open.rgba).map(|(&a,&b)| a.abs_diff(b)).max().unwrap();
        assert!(difference<=2,"a lit cockpit remained in blackout at {percent}%: {difference}");
        if percent == 50 {
            faded.save(&format!("{folder}/grey.png"));
            off.save(&format!("{folder}/black.png"));
        }
        println!("deck {percent}%: awake {normal}, tunnel {dim}, blackout {dark}, maximum residual {difference}");
    }
    stage.split(2);
    let split = stage.panes_under(&[scene,black],&clear);
    split.save(&format!("{folder}/split.png"));
    let (w,h) = (size.0 as usize,size.1 as usize);
    let mut halves = [0_u64;2];
    for (i,p) in split.rgba.as_chunks::<4>().0.iter().enumerate() {
        let second = if w>=h { i%w>=w/2 } else { i/w>=h/2 };
        halves[usize::from(second)] += u64::from(p[1]);
    }
    assert!(halves[0]>halves[1]*2,"split views leaked into each other: {halves:?}");
    stage.split(1);
    let back = stage.panes_under(&[scene],&clear);
    back.save(&format!("{folder}/returned.png"));
    assert!(light(&back.rgba)>halves[0],"the full panel failed to return");
}

/// Independently unproject the lit strokes, including the actual zoom
/// and head pose. The long arm must end toward level at both crossings.
fn check_pole(cam: guns_render::Camera, nose: V3, size: (u32,u32), hud: &guns_render::Overlay) {
    let (w,h) = (f64::from(size.0),f64::from(size.1));
    let focal = 0.5*h/guns_core::math::tan(cam.fov_y*0.5);
    let ray = |x: f32,y: f32| cam.att.rotate(guns_core::v3(f64::from(x)-w*0.5,h*0.5-f64::from(y),focal)).unit();
    let vertical = guns_core::v3(0.0,nose.y.signum(),0.0);
    let mut arm = false;
    let mut chords = 0;
    for ([x,y,u,v],_,light) in hud.projected_lines() {
        if light <= 0.0 { continue; }
        let (a,b) = (ray(x,y),ray(u,v));
        let on_rim = |d: V3| (d.angle_to(vertical)-0.0157).abs()<0.00001;
        if !on_rim(a) { continue; }
        if on_rim(b) { chords+=1; }
        if (b.angle_to(vertical)-0.0314).abs()<0.00002 && b.dot(guns_core::v3(nose.x,0.0,nose.z))>0.0 { arm=true; }
    }
    assert!(arm,"missing horizon arm at {nose:?}");
    if nose.y<0.0 { assert_eq!(chords,32+12,"incomplete nadir symbol"); }
}

/// A repeatable cockpit, padlock and release sequence through the real input and rendering paths.
pub fn raptor(args: &[String]) {
    let mut saved = String::from("begun yes\nflying stick\nview cockpit\nmet speed height ring compass power ground load runway ladder\n");
    let viper = args.iter().any(|a| a == "viper");
    let eagle = args.iter().any(|a| a == "eagle");
    if viper || eagle { saved.push_str("over alaska-knik\n"); }
    let sweep = args.iter().skip(3).any(|a| a == "sweep");
    let check = args.iter().skip(3).any(|a| a == "check-deck");
    let panel = args.iter().skip(3).any(|a| a == "plates");
    let instruments = args.iter().skip(3).any(|a| a == "instruments");
    let cockpit = instruments || sweep || check || panel || args.iter().skip(3).any(|a| a == "cockpit");
    if cockpit { saved.push_str("fight-cockpit on\n"); }
    if args.iter().skip(3).any(|a| a == "scales") { saved.push_str("scales on\n"); }
    let (mut stage, mut app, size, folder) = begin(args, false, saved.as_bytes());
    app.set_shape(size);
    let phone = args.get(3).is_some_and(|arg| arg == "phone");
    if phone {
        app.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [59.0, 0.0, 59.0, 21.0] }));
    }
    let mut traveller = Traveller::new(FILES.as_ref());
    app.fly_to(if eagle { Go::Eagle } else if viper { Go::Viper } else { Go::Dogfight }, &DeviceInput::default());
    let mut time = 0.0;
    while app.bound_for().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        time += 1.0/60.0;
        app.advance(time,&DeviceInput::default());
        stage.travel(&mut traveller, &mut app);
    }
    if (viper || eagle) && args.iter().any(|a| a == "circuit") {
        // Replay the one-thumb circuit solely to photograph each leg.
        for i in 0..(135*60) {
            time += 1.0/60.0;
            app.advance(time,&DeviceInput { device:Device::Remote as u32,..Default::default() });
            let name = match i {
                600 => "initial", 3180 => "break", 4320 => "downwind",
                5760 => "base", 7680 => "final", _ => continue,
            };
            stage.show_life(&mut app);
            for _ in 0..5 { stage.draw(&app.scene()); }
            keep(&mut stage,&app,size,format!("{folder}/{name}.png"));
        }
        return;
    }
    for i in 0..=520 {
        if i == 105 { app.head_pose(0.0, 0.0, false); }
        if (106..=140).contains(&i) { app.head_pose(0.0, -0.212, false); }
        if instruments && (141..=192).contains(&i) { app.head_pose(0.0, -0.29, false); }
        if i == (if instruments { 193 } else { 141 }) { app.head_pose(0.0, 0.0, true); }
        let key = match i { 205 | 390 => guns_core::key::T, 490 => guns_core::key::C, _ => 0 };
        time += 1.0/60.0;
        let controls = if phone {
            DeviceInput {
                device: Device::Touch as u32,
                triggers: [if key == guns_core::key::T { 1.0 } else { 0.0 }, 0.0],
                left: [if (264..292).contains(&i) { 0.85 } else { 0.0 }, if (215..360).contains(&i) { -1.0 } else { 0.0 }],
                ..Default::default()
            }
        } else {
            DeviceInput { device: Device::Keyboard as u32, keys: key, keys_pressed: key, ..Default::default() }
        };
        app.advance(time, &controls);
        let number;
        let name = if instruments {
            match i {
                85 => "forward", 140 => "panel", 192 => "dials", 204 => "back", _ => continue,
            }
        } else if sweep {
            if !matches!(i, 204 | 205 | 208 | 212 | 218 | 238 | 255 | 350 | 389 | 390 | 396 | 403 | 413 | 426 | 440) {
                continue;
            }
            println!("Frame {i} vertical field {:.2} degrees", app.scene().camera.fov_y.to_degrees());
            number = format!("{i:03}");
            number.as_str()
        } else {
            match i {
                85 => "forward", 140 => "look-down", 238 => "merge", 255 => "crossing",
                298 => "shoulder", 350 => "padlock", 480 => "released", 520 => "chase", _ => continue,
            }
        };
        if phone && i == 520 { continue; }
        assert_eq!(app.padlocked(), (205..390).contains(&i));
        let seat = if i == 520 { guns_render::Seat::Outside }
            else if sweep && (390..=403).contains(&i) { guns_render::Seat::Hud }
            else if cockpit && !app.padlocked() { guns_render::Seat::Cockpit }
            else { guns_render::Seat::Hud };
        assert_eq!(app.scene().seat,seat,"{name}");
        stage.show_life(&mut app);
        for _ in 0..5 { stage.draw(&app.scene()); }
        if check && i == 140 {
            deck_check(&mut stage,&app,size,folder);
            return;
        }
        keep(&mut stage,&app,size,format!("{folder}/{name}.png"));
        if instruments && i == 204 { return; }
        if panel && i == 140 {
            pilot_plate(&mut stage,&app,size,folder,name);
            return;
        }
    }

    if sweep { return; }

    // Free flight always has a physical glass regardless of the combat preference.
    if app.scene().seat == guns_render::Seat::Outside {
        time += 1.0/60.0;
        let c = guns_core::key::C;
        app.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys: c, keys_pressed: c, ..Default::default() });
    }
    app.knock_it_off();
    app.start(Begin::Air);
    if args.iter().skip(3).any(|a| a == "loop") {
        // Pull all the way round, keeping the pilot view live. Sample on
        // either side of each pole so the cue must change sides as well.
        let pos = app.frame().player.pos;
        app.fly_from(guns_core::v3(pos.x,4800.0,pos.z),0.0,510.0);
        let mut next = [(84.0,"up"),(90.0,"zenith"),(95.0,"over"),
            (264.0,"down"),(270.0,"nadir"),(275.0,"under")].into_iter().peekable();
        for _ in 0..2400 {
            time += 1.0/60.0;
            let input = DeviceInput { device: Device::Pad as u32, pads: 1, ..slide(-1.0) };
            app.advance(time,&input);
            let nose = app.frame().player.att.forward();
            let angle = to_deg(atan2(nose.y,nose.z));
            let angle = if angle < -45.0 { angle+360.0 } else { angle };
            let Some(&(at,name)) = next.peek() else { return };
            if angle < at { continue; }
            assert!((angle-at).abs()<2.0,"loop jumped to {angle} before {name}");
            assert_eq!(app.scene().seat,guns_render::Seat::Cockpit);
            stage.show_life(&mut app);
            for _ in 0..8 { stage.draw(&app.scene()); }
            keep(&mut stage,&app,size,format!("{folder}/{name}.png"));
            artwork(&app.scene(),&app.overlay(size),size,&format!("{folder}/{name}.hud"));
            println!("{name} at {angle:.2} nose {nose:?}");
            check_pole(app.scene().camera,nose,size,&app.overlay(size));
            next.next();
        }
        panic!("loop stopped before {:?}",next.peek());
    }
    if args.iter().skip(3).any(|a| a == "attitude") {
        // Start well above the valley. Fly through the limits of the glass
        // with actual control inputs and keep the two changes of pitch sign.
        let pos = app.frame().player.pos;
        app.fly_from(guns_core::v3(pos.x,6500.0,pos.z),0.0,385.0);
        let mut next = [(-7.0,"descending"),(-29.0,"dive"),(-14.0,"pull"),(3.0,"level"),(28.0,"climb")].into_iter().peekable();
        let mut recover = false;
        for _ in 0..1800 {
            let input = DeviceInput { device: Device::Pad as u32, pads: 1, ..slide(if recover { -0.9 } else { 0.95 }) };
            time += 1.0/60.0;
            app.advance(time,&input);
            let pitch = to_deg(app.frame().player.vel.elevation());
            let Some(&(at,name)) = next.peek() else { return };
            if (recover && pitch < at) || (!recover && pitch > at) { continue; }
            if name == "dive" { recover = true; }
            assert_eq!(app.scene().seat,guns_render::Seat::Cockpit);
            stage.show_life(&mut app);
            for _ in 0..8 { stage.draw(&app.scene()); }
            keep(&mut stage,&app,size,format!("{folder}/{name}.png"));
            if matches!(name, "dive" | "climb") {
                pilot_plate(&mut stage,&app,size,folder,name);
            } else {
                artwork(&app.scene(),&app.overlay(size),size,&format!("{folder}/{name}.hud"));
            }
            next.next();
        }
        panic!("pitch replay stopped before {:?}",next.peek());
    }
    let device = if phone { Device::Touch } else { Device::Keyboard };
    let controls = DeviceInput { device: device as u32, ..Default::default() };
    for i in 0..=150 {
        if i == 100 { app.head_pose(0.0, 0.0, false); }
        if i > 100 { app.head_pose(0.0, -0.212, false); }
        time += 1.0/60.0;
        let gun = if !phone && (88..=94).contains(&i) { guns_core::key::SPACE } else { 0 };
        app.advance(time, &DeviceInput { keys: gun, keys_pressed: if i == 88 { gun } else { 0 }, ..controls });
        let name = match i {
            85 => "glass",
            94 if !phone => {
                assert!(app.frame().player.firing);
                "practice"
            }
            150 => "instruments",
            _ => continue,
        };
        assert_eq!(app.scene().seat, guns_render::Seat::Cockpit);
        stage.show_life(&mut app);
        for _ in 0..5 { stage.draw(&app.scene()); }
        keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
    }
}

/// Repeatable cockpit checks with the actual phone safe area or keyboard.
/// Append burst after phone or keys for a short burst by night and in the turn.
/// Add scales or metric to check the airspeed trend on either scale.
/// Use terrain for the steep dive against the last roller. Add lock to
/// look back or tunnel for the beginner who blacks out during the dive.
/// Use load to follow the warning, blackout and return of the controls.
pub fn first_break(args: &[String]) {
    let option = |word| args.iter().skip(4).any(|s| s == word);
    let mut saved = String::from("begun yes\nview cockpit\n");
    if option("terrain") || option("load") { saved.push_str("over alaska-knik\nflying easy\nblackout on\n"); }
    if option("scales") { saved.push_str("scales on\n"); }
    if option("metric") { saved.push_str("units metric\n"); }
    let (mut stage, mut app, size, folder) = begin(args, false, saved.as_bytes());
    let phone = args.get(3).is_some_and(|s| s == "phone");
    if phone {
        let (tall, edges) = if size.1 > size.0 {
            (852.0, [0.0, 59.0, 0.0, 34.0])
        } else {
            (393.0, [59.0, 0.0, 59.0, 21.0])
        };
        app.set_glass(Some(guns_app::Glass { tall, edges }));
    }
    if option("terrain") || option("load") {
        app.set_shape(size);
        // The same approach and input timing as the steep dive regression.
        let mut time = 1_000.0;
        app.fly_from(guns_core::v3(-5_000.0, 3_600.0, 22_000.0), 0.0, 370.0);
        let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        for _ in 0..60 {
            time += 1.0 / 60.0;
            app.advance(time, &pad);
        }
        app.fight_seeded(8, 0);
        let load = option("load");
        let tunnel = load || option("tunnel");
        let mut pilot = Player::new(Device::Pad, Skill::First).another(0);
        let lock_at = if load { 2 } else if tunnel { 45 } else { 10 };
        let mut state = 0;
        for i in 0..=90*60 {
            // A deliberate push leaves the terrain visible. The beginner
            // instead follows the roller through a sustained high G turn.
            let mut input = if tunnel {
                pilot.input(&app, 1.0 / 60.0)
            } else {
                DeviceInput { left: [0.0, if i < 9*60 { 1.0 } else { 0.0 }], ..pad }
            };
            if option("lock") && i == lock_at*60 {
                input.buttons |= button::A;
                input.pressed |= button::A;
            }
            time += 1.0 / 60.0;
            app.advance(time, &input);
            let frame = app.frame();
            let name = if load {
                match state {
                    0 if app.dogfight().unload(frame) => "unload",
                    1 if frame.pilot.blackout_left > 0.0 => "out",
                    2 if frame.pilot.blackout_left == 0.0 => "back",
                    _ => continue,
                }
            } else {
                match state {
                    0 if frame.gcas.time_to_go.is_some() => "warning",
                    1 if frame.gcas.flying => "recovery",
                    2 if !frame.gcas.flying && frame.gcas.time_to_go.is_none() => "clear",
                    _ => continue,
                }
            };
            for _ in 0..10 {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            state += 1;
            if state == 3 { return; }
        }
        panic!("terrain replay stopped at stage {state}");
    }
    app.fly_to(Go::Dogfight, &DeviceInput::default());
    let mut conditions = *app.conditions();
    let burst = option("burst");
    for i in 0..=150 {
        let pulling = (60..120).contains(&i);
        let fire = burst && ((32..=48).contains(&i) || (80..=100).contains(&i));
        let mut keys = if pulling && !phone { guns_core::key::DOWN } else { 0 };
        if fire && !phone { keys |= guns_core::key::SPACE; }
        let input = DeviceInput {
            device: if phone { Device::Touch } else { Device::Keyboard } as u32,
            keys,
            triggers: [0.0, if fire && phone { 1.0 } else { 0.0 }],
            left: if pulling && phone { [0.0, -1.0] } else { [0.0; 2] },
            ..Default::default()
        };
        app.advance(1000.0 + f64::from(i) / 60.0, &input);
        if i == 30 {
            conditions.sun = V3::from_heading(0.7, -0.09);
            app.set_conditions(conditions);
        }
        if i == 50 { app.turn_day(); }
        if matches!(i, 24 | 48 | 100 | 150) {
            if fire {
                assert!(app.frame().player.firing && app.frame().rounds.iter().any(|r| r.tracer));
            }
            for _ in 0..6 {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            keep(&mut stage, &app, size, format!("{folder}/break-{i}.png"));
        }
    }
}

/// Measure the aircraft and a tracer separately against the same patch of land
/// and sky. Hold time and pose fixed. No overlays or strobe flashes.
pub fn contact(args: &[String]) {
    use crate::picture::Picture;
    use guns_app::mission::rejoin::LEADER;
    use guns_core::{Quat, units::deg};

    let cockpit = args.iter().skip(3).any(|a| a=="cockpit");
    let saved = if cockpit { "begun yes\nview cockpit\nfight-cockpit on\n" } else { "begun yes\nview cockpit\n" };
    let (mut stage, mut app, size, folder) = begin(args, false, saved.as_bytes());
    app.set_shape(size);
    if args.get(3).is_some_and(|s| s == "pass") {
        return opening_contact(&mut stage, &mut app, size, folder, cockpit);
    }
    // Stay in the original valley. The high menu entry puts even the
    // furthest downhill sample in clear air, so it cannot test occlusion.
    app.fight_low();
    for i in 0..60 { app.advance(1.0+i as f64/60.0, &DeviceInput::default()); }
    let mut scene = app.scene();
    let mut empty = scene.frame.clone();
    let mut other = *empty.jet(LEADER).expect("opponent in the opening pass");
    empty.others.retain(|j| j.id != LEADER);
    scene.frame = &empty;
    scene.time = 0.0;
    let centre = (size.0 as f64*0.5, size.1 as f64*0.5);
    let mut shots = Vec::new();
    let mut lights = Vec::new();
    let mut hidden = false;
    for elevation in [12.0, -18.0] {
        let dir = V3::from_heading(scene.frame.player.att.forward().heading(), deg(elevation));
        scene.camera.att = Quat::look(dir, V3::UP);
        for _ in 0..12 { stage.draw(&scene); }
        let background = stage.picture(&scene).close_up(centre, (40,40), 1);
        for distance in [350.0, 650.0, 1200.0, 2000.0] {
            other.att = Quat::look(-dir, V3::UP) * Quat::from_heading_pitch_bank(deg(38.0), 0.0, deg(55.0));
            let mut frame = empty.clone();
            let mut peaks = Vec::new();
            for step in 0..8 {
                let pixel = 2.0 * distance * (0.5*scene.camera.fov_y).tan() / size.1 as f64;
                other.pos = scene.camera.eye + dir * distance + scene.camera.att.right() * (pixel*step as f64/8.0);
                frame.others.push(other);
                let image = stage.picture(&guns_render::Scene { frame: &frame, ..scene }).close_up(centre, (40,40), 1);
                frame.others.pop();
                let luma = |t: &[u8;4]| (3.0*t[0] as f64 + 6.0*t[1] as f64 + t[2] as f64)/10.0;
                let pairs = image.rgba.as_chunks::<4>().0.iter().zip(background.rgba.as_chunks::<4>().0);
                peaks.push(pairs.map(|(a,b)| (luma(a)-luma(b)).abs()).fold(0.0, f64::max));
                if step == 0 { shots.push(image.close_up((20.0,20.0), (40,40), 6)); }
            }
            let p = other.pos;
            let agl = p.y - stage.land().ground().expect("loaded ground").height(p.x, p.z);
            println!("{elevation:3.0} deg {distance:4.0} m ({agl:.0} m AGL) peak luma difference {peaks:.1?}");
            // The far downhill sample is under the terrain. It should differ
            // only by dither. A visible contact must survive every subpixel step.
            if agl < -20.0 {
                assert!(peaks.iter().all(|&d| d <= 2.0), "aircraft visible through terrain");
            } else if agl > 100.0 && distance <= 1200.0 && size.1 >= 390 {
                assert!(peaks.iter().all(|&d| d > 10.0), "aircraft lost against the background");
            }
            // Without a HUD this must still leave a luminous streak above
            // terrain, and no mark through a hill. Also check a nearly
            // end-on round, whose projected path can be less than one pixel.
            let pos = scene.camera.eye + dir * distance;
            for axis in [scene.camera.att.right(), dir] {
                let vel = empty.player.vel + axis * 1000.0;
                frame.rounds = vec![guns_core::frame::RoundFrame { pos, vel, age: 0.5, tracer: true, ..Default::default() }];
                let image = stage.picture(&guns_render::Scene { frame: &frame, ..scene }).close_up(centre,(40,40),1);
                let red = image.rgba.as_chunks::<4>().0.iter().zip(background.rgba.as_chunks::<4>().0)
                    .map(|(a,b)| a[0].saturating_sub(b[0])).max().unwrap();
                println!("  tracer at {distance:.0} m, red gain {red}");
                lights.push(image.close_up((20.0,20.0), (40,40), 6));
                if agl < -20.0 {
                    hidden = true;
                    assert!(red <= 2, "tracer visible through terrain");
                } else if agl > 100.0 && distance <= 1200.0 && size.1 >= 390 {
                    assert!(red > 10, "tracer lost against the background");
                }
            }
        }
    }
    Picture::grid(&shots, 4).save(&format!("{folder}/contact.png"));
    Picture::grid(&lights, 4).save(&format!("{folder}/tracers.png"));
    assert!(hidden, "no sample behind terrain");
}

/// Fly the first pass from the menu. Remove only the other aircraft for
/// the comparison, retaining the same overlay, clouds, exposure and view.
fn opening_contact(stage: &mut Stage, app: &mut App, size: (u32, u32), folder: &str, cockpit: bool) {
    use crate::picture::Picture;
    use guns_app::mission::rejoin::LEADER;

    let device = if size.0 as f64 / size.1 as f64 > 2.0 { Device::Touch } else { Device::Keyboard };
    crate::phone(app, device, size);
    let input = DeviceInput { device: device as u32, ..Default::default() };
    app.fly_to(Go::Dogfight, &input);
    let mut shots = Vec::new();
    // The fighter crosses the physical left HUD post at 1200 m and
    // leaves the narrow forward field before 650 m.
    let samples = if cockpit { [1750.0, 1600.0, 1400.0, 1200.0, 1000.0, 900.0] }
        else { [1750.0, 1600.0, 1400.0, 1200.0, 900.0, 650.0] };
    let mut ranges = samples.into_iter().peekable();
    let mut lost = Vec::new();
    for i in 0..=300 {
        app.advance(1000.0 + f64::from(i) / 60.0, &input);
        let Some(&next) = ranges.peek() else { break };
        let Some(to) = app.dogfight().seen() else { continue };
        let range = (to - app.frame().player.pos).length();
        if range > next { continue; }
        ranges.next();
        stage.show_life(app);
        let mut scene = app.scene();
        scene.time = 0.0;
        let (w, h) = (size.0 as f64, size.1 as f64);
        assert_eq!(scene.frame.others.iter().find(|j| j.id == LEADER).unwrap().side, guns_core::Side::Bandit);
        assert_eq!(scene.seat, if cockpit { guns_render::Seat::Cockpit } else { guns_render::Seat::Hud });
        let (x, y) = scene.camera.project(w / h, to).expect("ahead");
        assert!(x.abs() < 1.0 && y.abs() < 1.0);
        let at = ((1.0 + x)*w*0.5, (1.0 - y)*h*0.5);
        let mut empty = scene.frame.clone();
        empty.others.retain(|j| j.id != LEADER);
        let hud = app.overlay(size);
        for _ in 0..12 { stage.draw(&scene); }
        let background = stage.picture_under(&guns_render::Scene { frame: &empty, ..scene }, &hud);
        let image = stage.picture_under(&scene, &hud);
        let background = background.close_up(at, (56,56), 1);
        let sample = image.close_up(at, (56,56), 1);
        let (mut dark, mut light) = (0.0_f64, 0.0_f64);
        let (mut shadow, mut bright) = (0, 0);
        let luma = |t: &[u8;4]| (3.0*t[0] as f64 + 6.0*t[1] as f64 + t[2] as f64)/10.0;
        // Only count the patch at the contact. A distant cloud can keep
        // resolving while the test camera is held still.
        let radius = (15.0*h/(2.0*range*(0.5*scene.camera.fov_y).tan())).clamp(4.0, 27.0);
        let pixels = sample.rgba.as_chunks::<4>().0.iter().zip(background.rgba.as_chunks::<4>().0);
        for (n, (a,b)) in pixels.enumerate() {
            let offset = |i: usize| i as f64 + 0.5 - 28.0;
            if offset(n%56).hypot(offset(n/56)) > radius { continue; }
            let difference = luma(b) - luma(a);
            dark = dark.max(difference);
            light = light.max(-difference);
            if difference >= 16.0 { shadow += 1; }
            if difference <= -16.0 { bright += 1; }
        }
        println!("pass {range:.0} m at {at:.1?} dark {dark:.1} on {shadow} light {light:.1} on {bright}");
        // A flash of light by itself is not an aircraft silhouette.
        if size.1 >= 390 && !(cockpit && next == 1200.0) && (dark < 32.0 || shadow < 4) {
            lost.push(range);
        }
        if next == 1750.0 || next == 1200.0 || next == samples[5] { image.save(&format!("{folder}/pass-{next}.png")); }
        shots.push(sample.close_up((28.0,28.0), (56,56), 5));
    }
    assert_eq!(shots.len(), 6);
    Picture::grid(&shots, 2).save(&format!("{folder}/opening.png"));
    assert!(lost.is_empty(), "lost the fighter at {lost:?} metres");
}
