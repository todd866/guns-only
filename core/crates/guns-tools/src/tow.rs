//! `guns tow FOLDER WIDTHxHEIGHT EVERY [good|cart] [one|two] [FROM] [seat]`: tows a jet as a scripted driver, and keeps a picture
//! every so many seconds from the second FROM on. `cart` runs a wing into the light cart.

use crate::offscreen::Stage;
use guns_app::tow::{Stage as Part, spots};
use guns_app::wheels::guest::Guest;
use guns_app::{App, Go};
use guns_core::{Device, DeviceInput, Held, button};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let number = |i: usize| args.get(i).and_then(|n| n.parse::<f64>().ok());
    let (every, from) = (number(2).unwrap_or(10.0), number(5).unwrap_or(0.5));
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes\nover alaska-knik", false);
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Tow, &none);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    let careful = word(3) != "cart";
    let mut guest = Guest::new(Device::Pad, if careful { spots::beyond() } else { spots::into_the_cart() }, 1.9);
    let two = word(4) == "two";
    let (mut kept, mut next, mut there, mut over) = (0, from, 0.0, 0.0);
    let mut turn = word(6) == "seat";
    for i in 1..60 * 230 {
        let time = i as f64 / 60.0;
        let t = app.towing().expect("a jet");
        let mut one = none;
        let mut other = none;
        match t.stage {
            Part::Towing => {
                one = guest.input(&t.wheels);
                one.triggers[1] = one.triggers[1].min(0.24);
                if t.stop.is_some() && !t.is_still() {
                    one.triggers = [0.6, 0.0];
                }
                if two && i == 6 {
                    other.pressed = button::B;
                }
                // Whichever wing has less room.
                other.left[0] = if t.rooms[0].0 < t.rooms[1].0 { -1.0 } else { 1.0 };
            }
            Part::There => {
                there += 1.0 / 60.0;
                one.pressed = if (there * 60.0) as i32 == 150 { button::A } else if (there * 60.0) as i32 == 330 { button::X } else { 0 };
            }
            Part::Over => {
                over += 1.0 / 60.0;
                if over > 3.0 {
                    break;
                }
            }
        }
        if std::mem::take(&mut turn) {
            one.pressed |= button::R3;
        }
        let held: Vec<Held> = [one, other].iter().take(1 + usize::from(two)).enumerate().map(|(i, input)| Held { id: i as u32 + 1, model: 7, input: *input }).collect();
        app.advance_all(time, &held);
        stage.cut(&mut app);
        if time >= next {
            next = time + every;
            kept += 1;
            stage.show_life(&mut app);
            stage.draw(&app.scene());
            let path = format!("{dir}/tow-{kept:02}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let t = app.towing().expect("a jet");
            println!("{path} {time:.0} s {:?} {:.1?} m/s {:.1} {:?}", t.stage, t.rooms.map(|r| r.0.min(99.0)), t.jet.speed, t.voice.log.last());
        }
    }
}
