//! `guns learn FOLDER [WIDTHxHEIGHT] [keyboard|pad|remote|touch] [text large] ...`: somebody who does as the drawing
//! says flies the first flight, and a picture is kept of every line and every new thing on the display. Whatever
//! follows the device is given to the game as if it had been saved. `menu` in place of a device draws only the menus, and
//! `menu remote` those of somebody with a remote.

use crate::offscreen::Stage;
use guns_app::teach::Move;
use guns_app::{App, Assets, Craft, CraftAssets, Go};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::Quality;

const LEAD: u32 = 5;

fn hands(device: Device, wish: Option<Move>, frame: u32) -> DeviceInput {
    let mut i = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    match (device, wish) {
        (Device::Keyboard, Some(Move::Fly([x, y]))) => {
            for (on, k) in [(x > 0.3, key::RIGHT), (x < -0.3, key::LEFT), (y > 0.3, key::DOWN), (y < -0.3, key::UP)] {
                i.keys |= if on { k } else { 0 };
            }
        }
        (Device::Keyboard, Some(Move::Power(p))) => i.keys = if p > 0.0 { key::W } else { key::S },
        (Device::Keyboard, Some(Move::Turn(_))) => i.keys = key::D,
        (Device::Keyboard, Some(Move::Look(_))) => i.keys = key::L,
        (Device::Remote, Some(Move::Power(p))) => {
            i.buttons = if p < 0.0 { button::PLAY_PAUSE } else if frame % 60 < 6 { button::CLICK } else { 0 };
            i.pressed = if frame.is_multiple_of(60) { i.buttons } else { 0 };
        }
        (Device::Touch, Some(Move::Fly([x, y]))) => (i.left, i.touching) = ([x, -y], 1),
        (_, Some(Move::Fly([x, y]))) => i.left = [x, -y],
        (_, Some(Move::Power(p))) => i.triggers[usize::from(p > 0.0)] = 1.0,
        (_, Some(Move::Look(_) | Move::Turn(_))) => i.right = [1.0, 0.0],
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
    // Another seat than the jet's: the same few things to try, in that.
    let seat = args.get(3).and_then(|a| match a.as_str() {
        "helicopter" => Some((Craft::Heron, Go::Hover)),
        "trainer" => Some((Craft::Swift, Go::SchoolAbout)),
        _ => None,
    });
    let saved = args.get(if seat.is_some() { 4 } else { 3 }..).unwrap_or(&[]).chunks(2).map(|c| c.join(" ")).collect::<Vec<_>>().join("\n");
    let mut stage = Stage::open(size, Quality { scale: 0.6, ..Quality::TV });
    let assets = Assets::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref()).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    if args.get(2).is_some_and(|a| a == "menu") {
        return menus(&mut stage, folder, size, args.get(3).is_some_and(|a| a == "remote"));
    }
    let saved = if seat.is_some() { format!("begun yes\nview chase\n{saved}") } else { saved };
    let mut app = App::new(Box::new(ground), saved.as_bytes(), false);
    crate::phone(&mut app, device, size);
    if let Some((craft, go)) = seat {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        let files = CraftAssets::read(craft, folder.as_ref()).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
        app.fly_to(go, &DeviceInput::default());
        app.wants();
        stage.bring(&mut app, &files);
    }
    stage.clouds(&app.scene().weather);
    // What there was to try and what was being said when the last picture was kept, and frames until the next.
    let (mut was, mut due, mut count) = ((None, None, false), None, 0);
    let mut held = None;
    let mut show = |stage: &mut Stage, app: &App, t: f64, what: &str| {
        count += 1;
        let jet = &app.frame().player;
        println!("{t:6.1} s  {count:02}-{what:14} {:.0} kt, {:.0} ft up, {:.1} G  {}", jet.cas / 0.514_444, jet.agl / 0.3048, jet.g, app.caption().line.map(|l| format!("{}: {}", l.who, l.text)).unwrap_or_default());
        stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/{count:02}-{what}.png"));
    };
    for i in 0..60 * 150 {
        let t = f64::from(i) / 60.0;
        let caption = app.caption();
        // As quick as anybody who sees it: a third of a second after it is asked.
        let wish = caption.control.filter(|_| due.as_ref().is_none_or(|(_, w): &(u32, String)| w.ends_with("ticked")));
        let wish = wish.or(held.filter(|_| due.is_some()));
        held = wish;
        let input = if i < 40 { DeviceInput { device: device as u32, pads: 1, ..Default::default() } } else { hands(device, wish, i) };
        app.advance(t, &input);
        let play = app.tries();
        let now = (play.and_then(|p| p.now()), play.and_then(|p| p.ticked()).map(|(d, _)| d), app.first_flight());
        if now != was && due.is_none() {
            let what = match now {
                (_, Some(done), _) => format!("{done:?}-ticked"),
                (Some(asked), ..) => format!("{asked:?}"),
                _ => "after".into(),
            };
            due = Some((if now.1.is_some() { 6 } else { 20 }, what));
            was = now;
        }
        if let Some((left, what)) = &mut due {
            *left -= 1;
            if *left <= LEAD {
                stage.draw(&app.scene());
            }
            if *left == 0 {
                show(&mut stage, &app, t, &what.to_lowercase());
                due = None;
            }
        }
        let trying = app.first_flight() || seat.is_some() && app.tries().is_some();
        if !trying && i > 60 * 4 && due.is_none() {
            break;
        }
    }
}

/// The menu of the first flight, and the page of help, text and buttons.
fn menus(stage: &mut Stage, folder: &str, size: (u32, u32), remote: bool) {
    let mut app = App::new(Box::new(guns_app::Plain), b"", false);
    let mut t = 0.0;
    let mut press = |app: &mut App, keys: u32| {
        for i in 0..5 {
            t += 1.0 / 60.0;
            let keys = if i == 0 { keys } else { 0 };
            let keyboard = DeviceInput { device: Device::Keyboard as u32, keys, keys_pressed: keys, ..Default::default() };
            let b = match keys { key::ESCAPE => button::MENU, key::DOWN => button::DOWN, key::UP => button::UP, key::ENTER => button::CLICK, _ => 0 };
            app.advance(t, &if remote { DeviceInput { device: Device::Remote as u32, buttons: b, pressed: b, ..Default::default() } } else { keyboard });
        }
    };
    press(&mut app, 0);
    press(&mut app, key::ESCAPE);
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/90-menu.png"));
    [key::DOWN, key::DOWN, key::ENTER, key::DOWN, key::DOWN].into_iter().for_each(|k| press(&mut app, k));
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/91-help.png"));
    // Up again to what everything does.
    [key::UP, key::UP, key::ENTER].into_iter().for_each(|k| press(&mut app, k));
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/92-controls.png"));
}
