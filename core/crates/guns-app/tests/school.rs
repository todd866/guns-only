//! Flight school: a manoeuvre flown for an instructor, and what she writes about it.

use guns_app::{App, Craft};
use guns_app::mission::Stage;
use guns_app::mission::figure::{Item, Mark, broken};
use guns_app::scripted::{Player, Skill, fly};
use guns_core::{Device, DeviceInput, JetKind, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

const SEEN: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

fn app(more: &str) -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), &[SEEN, more.as_bytes()].concat(), false);
    assert!(app.begin_mission("loop"));
    // Her aircraft has files of its own, which are asked for once.
    assert_eq!((app.wants(), app.wants()), (Some(Craft::Swift), None));
    app.arrives(Craft::Swift, true);
    assert_eq!(app.frame().player.kind, JetKind::Swift);
    app
}

fn wrongly(wrong: &'static str) -> Player {
    let mut player = Player::new(Device::Pad, Skill::Expert);
    player.wrong = wrong;
    player
}

fn flown(app: &mut App, player: &mut Player) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    let mut n = 0;
    let over = fly(app, player, 5.0, |a| {
        let r = a.run().unwrap();
        n += 1;
        if n % 60 == 0 && std::env::var("TRACE").is_ok() {
            let (j, d) = (&a.frame().player, r.ride().unwrap());
            println!("   {:5.1} {:?} {:4.0} kt {:4.1} g {:5.0} m up {:4.0} turned {:4.0} lean {:3.0} throttle {:.2}", a.frame().time, d.part, j.cas / 0.5144, j.g, j.pos.y, j.vel.elevation().to_degrees(), d.flown.turned.to_degrees(), d.flown.lean.to_degrees(), j.throttle);
        }
        if let Some((line, _)) = r.speech.showing()
            && said.last().is_none_or(|s| !s.ends_with(line.text))
        {
            said.push(format!("{:5.1} {}", a.frame().time, line.text));
        }
    });
    let ride = app.run().unwrap().ride().unwrap();
    for m in &ride.marks {
        println!("      {:12} {:?} flown {:6.1} {}", m.item.name(), m.rule, m.flown, m.is_broken());
    }
    println!("      {:?} over {over}\n      {}", ride.remark.map(|l| l.text), said.join("\n      "));
    assert!(over, "it does not end");
    said
}

#[test]
fn a_loop_can_be_flown_with_anything() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch, Device::Remote] {
        for skill in Skill::ALL {
            println!("{device:?} {skill:?}");
            let mut app = app("");
            flown(&mut app, &mut Player::new(device, skill));
            let ride = app.run().unwrap().ride().unwrap();
            assert_eq!(ride.go, 1, "she never had to take it");
            assert!(broken(&ride.marks).is_none() && ride.remark.is_none(), "{device:?} {skill:?} {:?}", ride.marks);
            let flown = |item: Item| of(&ride.marks, item);
            assert!(flown(Item::Floor) > 1_600.0 && flown(Item::Wings).abs() < 8.0);
            if skill != Skill::First {
                assert!((4.2..5.4).contains(&flown(Item::Pull)), "{:.1}", flown(Item::Pull));
            }
        }
    }
}

/// The numbers on the sheet are what was flown.
#[test]
fn what_was_done_wrong_shows_on_the_sheet() {
    let sheet = |wrong| {
        println!("{wrong}");
        let mut app = app("");
        flown(&mut app, &mut wrongly(wrong));
        app.run().unwrap().ride().unwrap().marks.clone()
    };
    let right = sheet("");
    let mut book = app("");
    book.advance(1.0, &DeviceInput::default());
    let ride = book.run().unwrap().ride().unwrap();
    println!("by the book: {:?}", ride.model.marks(&ride.figure));
    assert!(of(&sheet("weak"), Item::Pull) < 4.2 && of(&sheet("hard"), Item::Pull) > 5.2);
    assert!(of(&sheet("slow"), Item::Entry) < 492.0);
    assert!(of(&sheet("leaning"), Item::Wings).abs() > 3.0 * of(&right, Item::Wings).abs().max(1.0));
}

fn of(marks: &[Mark], item: Item) -> f64 {
    marks.iter().find(|m| m.item == item).unwrap().flown
}

#[test]
fn she_takes_it_and_gives_it_back_and_it_is_flown_again() {
    let mut app = app("");
    let mut player = wrongly("stops");
    let mut said = Vec::new();
    let mut time = 1.0;
    for _ in 0..60 * 240 {
        if app.run().unwrap().ride().unwrap().go == 1 {
            player.wrong = "";
        }
        time += 1.0 / 60.0;
        let input = player.input(&app, 1.0 / 60.0);
        app.advance(time, &input);
        if let Some((line, _)) = app.run().unwrap().speech.showing()
            && said.last() != Some(&line.text)
        {
            said.push(line.text);
        }
        if app.run().unwrap().stage == Stage::Done {
            break;
        }
    }
    println!("{said:#?}");
    let (mine, yours) = (said.iter().position(|s| *s == "I have the aircraft.").unwrap(), said.iter().position(|s| *s == "You have the aircraft.").unwrap());
    // Said back each time.
    assert!(yours == mine + 1 && said.iter().rposition(|s| *s == "I have the aircraft.").unwrap() > said.iter().rposition(|s| *s == "You have the aircraft.").unwrap());
    let run = app.run().unwrap();
    assert_eq!((run.stage, run.ride().unwrap().go), (Stage::Done, 2));
    assert!(!run.ride().unwrap().marks.is_empty() && app.record().unwrap().crashes == 0);
}

/// Hands off, or hard over: nobody hits the ground and nobody is told that he failed.
#[test]
fn nothing_that_can_be_done_ends_badly() {
    for keys in [0, key::DOWN, key::UP, key::RIGHT, key::DOWN | key::LEFT, key::W | key::UP] {
        let mut app = app("");
        for i in 0..60 * 150 {
            app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        }
        let r = app.record().unwrap();
        println!("{keys}: {r:?} go {}", app.run().unwrap().ride().unwrap().go);
        assert_eq!(r.crashes, 0);
    }
}
