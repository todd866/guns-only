//! `guns back FOLDER [WIDTHxHEIGHT] [drives|ramp|both] [pad|keyboard|remote|touch] [EVERY]
//! [good|wrong|silent|useless] [GO] [FROM]`, from the second FROM of go number GO, the first being 0: backs a C-17 up as a
//! scripted player, with the controls of that device, and keeps a picture every so many seconds.

use crate::offscreen::Stage;
use guns_app::back::guest::{Guest, Manner};
use guns_app::back::{self, Crew, Look, spots::GOES};
use guns_app::{App, Go};
use guns_core::{Device, DeviceInput, Held, button, key};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    let size = crate::size(args.get(1));
    let which = |i: usize| args.get(i).map_or("", String::as_str);
    let crew = match which(2) {
        "ramp" => Crew::OnTheRamp,
        "both" => Crew::Both,
        _ => Crew::Drives,
    };
    let device = match which(3) {
        "keyboard" => Device::Keyboard,
        "remote" => Device::Remote,
        "touch" => Device::Touch,
        _ => Device::Pad,
    };
    let every: f64 = args.get(4).and_then(|n| n.parse().ok()).unwrap_or(4.0);
    let manner = match which(5) {
        "wrong" => Manner::WrongWay,
        "silent" => Manner::Silent,
        "useless" => Manner::Useless,
        _ => Manner::Good,
    };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes\nover alaska-knik", false);
    crate::phone(&mut app, device, size);
    app.set_shape(size);
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Back, &none);
    // Straight to one go, and pictures only from some second of it.
    let only: Option<usize> = args.get(6).and_then(|n| n.parse().ok());
    if let Some(go) = only {
        let mut b = back::Back::new();
        b.devices[0] = device;
        b.meet([true, crew == Crew::Both && device != Device::Keyboard, false, false], [true, crew == Crew::Both && device != Device::Keyboard, false, false]);
        b.start(crew, 0);
        b.begin(go);
        app.back_up(b);
    }
    let from: f64 = args.get(7).and_then(|n| n.parse().ok()).unwrap_or(0.4);
    stage.clouds(&app.scene().weather);
    let two = crew == Crew::Both && device != Device::Keyboard;
    let mut guests: Vec<Guest> = (0..1 + usize::from(two)).map(|i| Guest::new(i, device, if i == 0 { manner } else { Manner::Good })).collect();
    let (mut next, mut kept, mut said) = (from, 0, 0);
    let mut over = 0.0;
    let mut was = (back::Stage::Choosing, false, false, false);
    for i in 1..60 * 400 {
        let time = i as f64 / 60.0;
        let b = app.backing().expect("the C-17");
        let mut inputs: Vec<DeviceInput> = guests.iter_mut().map(|g| g.input(b)).collect();
        if two && i == 6 && only.is_none() {
            inputs[1].pressed = button::A;
        }
        let mut input = inputs[0];
        if b.stage != back::Stage::Backing {
            over += 1.0 / 60.0;
            if b.stage == back::Stage::Choosing && over > 0.3 {
                let down = !two && (0..Crew::ALL.len()).position(|k| Crew::ALL[k] == crew) > Some(b.lit);
                let (press, keys) = if down { (button::DOWN, key::DOWN) } else { (button::A, key::ENTER) };
                input = if device == Device::Keyboard { DeviceInput { keys_pressed: keys, keys, ..none } } else { DeviceInput { pressed: press, buttons: press, ..none } };
                if over > 0.6 {
                    over = 0.0;
                } else {
                    input = none;
                }
            } else if over > 3.0 {
                if b.stage == back::Stage::Done || only.is_some() {
                    break;
                }
                over = 0.0;
                app.back_on();
            }
        } else {
            over = 0.0;
        }
        inputs[0] = input;
        let held: Vec<Held> = inputs.iter().enumerate().map(|(i, input)| Held { id: i as u32 + 1, model: 7, input: *input }).collect();
        app.advance_all(time, &held);
        stage.cut(&mut app);
        let b = app.backing().expect("the C-17");
        // Something worth a picture has just happened.
        let now = (b.stage, b.nobody, b.bump.is_some(), b.look != Look::Back);
        if now != was && time < next && time > from {
            next = if now.3 && !was.3 { time + 1.2 } else { time + 0.6 };
        }
        was = now;
        if time > next - if kept == 0 { 0.3 } else { 0.08 } {
            stage.show_life(&mut app);
            stage.draw(&app.scene());
        }
        if time >= next {
            next = time + every;
            kept += 1;
            let path = format!("{dir}/back-{kept:02}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let b = app.backing().expect("the C-17");
            let log = &b.voice.log;
            println!("{path} at {time:.0} s, {}, looks {}: {}", GOES[b.go].name, if b.look == Look::Back { "back" } else { "at a wing" }, log[said.min(log.len())..].join(" / "));
            said = log.len();
        }
    }
}
