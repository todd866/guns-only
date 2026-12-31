//! `guns quad FOLDER WIDTHxHEIGHT [pad|keyboard|remote|phone] [behind|eye] [FROM TO EVERY]` flies the small drone round its
//! hangar by script and keeps pictures: as each part begins and between them, or every so many seconds.

use crate::offscreen::Stage;
use guns_app::quad::guest::Guest;
use guns_app::{App, Glass, Go, Terrain};
use guns_core::{Device, DeviceInput};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let number = |i: usize| args.get(i).and_then(|n| n.parse::<f64>().ok());
    let device = match word(2) { "keyboard" => Device::Keyboard, "remote" => Device::Remote, "phone" => Device::Touch, _ => Device::Pad };
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files");
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let land: Terrain = stage.load_all(&files).expect("files that load");
    let view = if word(3) == "eye" { "cockpit" } else { "chase" };
    let mut app = App::new(Box::new(land), format!("begun yes\nover alaska-knik\nview {view}").as_bytes(), false);
    app.set_shape(size);
    if device == Device::Touch {
        app.set_glass(Some(Glass { tall: size.1 as f32, edges: if size.0 > size.1 { [47.0, 0.0, 47.0, 21.0] } else { [0.0, 47.0, 0.0, 34.0] } }));
    }
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Drone, &none);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    let mut guest = Guest::new(device);
    let (from, to, every) = (number(4).unwrap_or(0.5), number(5).unwrap_or(90.0), number(6).unwrap_or(2.5));
    let (mut next, mut over) = (from, 0.0);
    for i in 1..60 * 120 {
        let time = f64::from(i) / 60.0;
        let Some(p) = app.drone() else { break };
        // A moment to read what it says before he goes.
        let input = if time < 1.5 { none } else { guest.input(p) };
        over += if p.own.is_over() { 1.0 / 60.0 } else { 0.0 };
        app.advance(time, &input);
        stage.cut(&mut app);
        if time >= next {
            next += every;
            for _ in 0..3 {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            let path = format!("{dir}/{time:05.1}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let p = app.drone().unwrap();
            println!("{path} part {} at {:?}", p.own.run.next, p.room.own(p.own.quad.pos).to_f32());
        }
        if time > to || over > every {
            break;
        }
    }
}
