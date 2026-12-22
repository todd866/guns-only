//! `guns learn FOLDER [WIDTHxHEIGHT] [keyboard|pad|remote|touch] [text large] ...`: somebody who does as the drawing
//! says flies the first flight, and a picture is kept of every line and every new thing on the display. Whatever
//! follows the device is given to the game as if it had been saved. `menu` in place of a device draws only the menus.

use crate::offscreen::Stage;
use guns_app::teach::Move;
use guns_app::{App, Assets};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::Quality;

const LEAD: u32 = 5;

fn hands(device: Device, wish: Option<Move>, frame: u32, thumb: &mut [f32; 2]) -> DeviceInput {
    let mut i = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    match (device, wish) {
        (Device::Keyboard, Some(Move::Fly([x, y]))) => {
            for (on, k) in [(x > 0.3, key::RIGHT), (x < -0.3, key::LEFT), (y > 0.3, key::DOWN), (y < -0.3, key::UP)] {
                i.keys |= if on { k } else { 0 };
            }
        }
        (Device::Keyboard, Some(Move::Power(_))) => i.keys = key::W,
        (Device::Keyboard, Some(Move::Look(_))) => i.keys = key::L,
        (Device::Remote, Some(Move::Fly([x, y]))) => {
            *thumb = [thumb[0] + 0.012 * x, thumb[1] + 0.012 * y];
            i.touching = 1;
            if thumb.iter().any(|t| t.abs() > 0.8) {
                (*thumb, i.touching) = ([0.0; 2], 0);
            }
            i.touch = *thumb;
        }
        (Device::Remote, Some(Move::Power(_))) if frame.is_multiple_of(60) => (i.pressed, i.buttons) = (button::UP, button::UP),
        (Device::Touch, Some(Move::Fly([x, y]))) => (i.left, i.touching) = ([x, y], 1),
        (_, Some(Move::Fly([x, y]))) => i.left = [x, -y],
        (_, Some(Move::Power(_))) => i.triggers[1] = 1.0,
        (_, Some(Move::Look(_))) => i.right = [1.0, 0.0],
        _ => {}
    }
    i
}

pub fn run(args: &[String]) {
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let device = match args.get(2).map(String::as_str) {
        Some("pad") => Device::Pad,
        Some("remote") => Device::Remote,
        Some("touch") => Device::Touch,
        _ => Device::Keyboard,
    };
    let saved = args.get(3..).unwrap_or(&[]).chunks(2).map(|c| c.join(" ")).collect::<Vec<_>>().join("\n");
    let mut stage = Stage::open(size, Quality { scale: 0.6, ..Quality::TV });
    let assets = Assets::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref()).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    if args.get(2).is_some_and(|a| a == "menu") {
        return menus(&mut stage, folder, size, b"");
    }
    let mut app = App::new(Box::new(ground), saved.as_bytes(), false);
    crate::phone(&mut app, device, size);
    stage.clouds(&app.scene().weather);
    let mut thumb = [0.0; 2];
    let mut said = None;
    // Frames until a picture, and its name.
    let mut due: Option<(u32, String)> = None;
    let mut count = 0;
    for i in 0.. {
        let caption = app.caption();
        // Half a second to see it, as anybody would need.
        let wish = caption.control.filter(|_| !caption.showing && due.is_none());
        let input = if i < 60 { DeviceInput::default() } else { hands(device, wish, i, &mut thumb) };
        app.advance(f64::from(i) / 60.0, &input);
        let now = app.caption();
        if now.line != said && due.is_none() {
            said.clone_from(&now.line);
            if let Some(line) = &now.line {
                count += 1;
                let what = app.lesson().map_or("between", |s| s.name());
                println!("{:6.1} s  {what:8} {}: {}", f64::from(i) / 60.0, line.who, line.text);
                due = Some((70, format!("{count:02}-{what}")));
            }
        }
        if let Some((left, name)) = &mut due {
            *left -= 1;
            if *left == 0 {
                stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/{name}.png"));
                due = None;
            } else if *left <= LEAD {
                stage.draw(&app.scene());
            }
        }
        if !app.first_flight() && due.is_none() && now.line.is_none() || i > 60 * 600 {
            break;
        }
    }
}

/// The menu of the first flight, and the page of help, text and buttons.
fn menus(stage: &mut Stage, folder: &str, size: (u32, u32), saved: &[u8]) {
    let mut app = App::new(Box::new(guns_app::Plain), saved, false);
    let mut t = 0.0;
    let mut press = |app: &mut App, keys: u32| {
        for i in 0..5 {
            t += 1.0 / 60.0;
            let keys = if i == 0 { keys } else { 0 };
            app.advance(t, &DeviceInput { device: Device::Keyboard as u32, keys, keys_pressed: keys, ..Default::default() });
        }
    };
    press(&mut app, 0);
    press(&mut app, key::ESCAPE);
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/90-menu.png"));
    [key::DOWN, key::DOWN, key::ENTER, key::DOWN, key::DOWN].into_iter().for_each(|k| press(&mut app, k));
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/91-help.png"));
}
