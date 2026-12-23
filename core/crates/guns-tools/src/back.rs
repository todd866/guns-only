//! `guns back FOLDER [WIDTHxHEIGHT] [drives|ramp|both] [pad|keyboard|remote|touch] [EVERY] [BAD]`: backs a C-17 up as a
//! scripted player, with the controls of that device, and keeps a picture every so many seconds.

use crate::offscreen::Stage;
use guns_app::back::{self, Crew, Look, spots::GOES};
use guns_app::{App, Go};
use guns_core::{Device, DeviceInput, button, key};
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
    // Turns the wheel the way the picture says.
    let bad = args.get(5).is_some();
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
    stage.clouds(&app.scene().weather);
    let mut guest = back::guest::Guest::new(crew, device, bad);
    let (mut next, mut kept, mut said) = (0.4, 0, 0);
    let mut over = 0.0;
    for i in 1..60 * 400 {
        let time = i as f64 / 60.0;
        let b = app.backing().expect("the C-17");
        let mut input = guest.input(b);
        if b.stage != back::Stage::Backing {
            over += 1.0 / 60.0;
            if b.stage == back::Stage::Choosing && over > 0.3 {
                let down = (0..Crew::ALL.len()).position(|k| Crew::ALL[k] == crew) > Some(b.lit);
                let (press, keys) = if down { (button::DOWN, key::DOWN) } else { (button::A, key::ENTER) };
                input = if device == Device::Keyboard { DeviceInput { keys_pressed: keys, keys, ..none } } else { DeviceInput { pressed: press, buttons: press, ..none } };
                if over > 0.6 {
                    over = 0.0;
                } else {
                    input = none;
                }
            } else if over > 3.0 {
                if b.stage == back::Stage::Done {
                    break;
                }
                over = 0.0;
                app.back_on();
            }
        } else {
            over = 0.0;
        }
        app.advance(time, &input);
        stage.cut(&mut app);
        if time > next - 0.14 {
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
