//! The photograph mission, flown over the real valley through the same controls as a person has.

use guns_app::mission::Stage;
use guns_app::scripted::{Player, Skill, fly};
use guns_app::{App, Glass, Page};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

/// Somebody who has had the first flight.
const SEEN: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

fn ground() -> Arc<Ground> {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    GROUND
        .get_or_init(|| {
            let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
            Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
        })
        .clone()
}

#[test]
fn every_kind_of_player_finishes_on_every_device_and_better_ones_do_better() {
    for device in [Device::Keyboard, Device::Pad, Device::Remote, Device::Touch] {
        let mut scores = Vec::new();
        for skill in Skill::ALL {
            let mut app = App::new(Box::new(ground()), SEEN, false);
            if device == Device::Touch {
                hold(&mut app, PHONES[1]);
            }
            let mut lowest = f64::MAX;
            let mut caught = 0;
            let done = fly(&mut app, &mut Player::new(device, skill), 6.0, |a| {
                lowest = lowest.min(a.frame().player.agl);
                caught += usize::from(a.frame().gcas.flying && a.page() == Page::Flying);
            });
            let r = app.record().unwrap().clone();
            println!("{device:?} {skill:?}: {:.0} {:?} medal {} crashes {} lowest {lowest:.0} nearest {:.0} caught {:.1} s", r.score, r.photos.iter().map(|p| p.round()).collect::<Vec<_>>(), r.medal, r.crashes, r.nearest, caught as f64 / 60.0);
            for p in &app.run().unwrap().photographs().unwrap().photos {
                println!("     {:5.1} {:4.0} m top {:.2} fill {:.2} whole {:.1} | {} {:?}", p.score, p.sight.away, p.sight.top, p.sight.fill, p.sight.whole, p.caption.text, p.facts);
            }
            assert!(done, "{device:?} {skill:?} never finished");
            assert!(r.crashes == 0 && caught == 0, "{device:?} {skill:?}: a pass that is flown out of in time is nobody else's business");
            scores.push(r.score);
        }
        assert!(scores.windows(2).all(|w| w[1] >= w[0] - 4.0), "{device:?} {scores:?}");
    }
}

/// Across and down in points, and what the notch and the home bar take: left, top, right, bottom.
type Phone = (f32, f32, [f32; 4]);
const PHONES: [Phone; 5] = [
    (390.0, 844.0, [0.0, 47.0, 0.0, 34.0]),
    (844.0, 390.0, [47.0, 0.0, 47.0, 21.0]),
    (375.0, 667.0, [0.0; 4]),
    (667.0, 375.0, [0.0; 4]),
    (320.0, 568.0, [0.0, 20.0, 0.0, 0.0]),
];

fn hold(app: &mut App, (wide, tall, edges): Phone) {
    app.set_shape((wide as u32, tall as u32));
    app.set_glass(Some(Glass { tall, edges }));
}

/// Somebody at the keyboard.
struct Hands {
    app: App,
    time: f64,
}

impl Hands {
    fn new(saved: &[u8]) -> Hands {
        Hands { app: App::new(Box::new(ground()), saved, false), time: 1.0 }
    }
    fn frames(&mut self, n: u32, keys: u32) {
        for i in 0..n {
            self.time += 1.0 / 60.0;
            let pressed = if i == 0 { keys } else { 0 };
            self.app.advance(self.time, &DeviceInput { device: Device::Keyboard as u32, keys, keys_pressed: pressed, ..Default::default() });
        }
    }
    fn tap(&mut self, key: u32) {
        self.frames(2, key);
        self.frames(35, 0);
    }
    /// Fly straight on until there is something to look at.
    fn until_viewing(&mut self) {
        for _ in 0..60 * 100 {
            if self.app.page() == Page::Viewing {
                return;
            }
            self.frames(1, 0);
        }
        panic!("nothing to look at");
    }
}

#[test]
fn it_opens_in_the_mission_and_waits_for_somebody() {
    let mut app = App::new(Box::new(ground()), SEEN, false);
    (0..60 * 20).for_each(|i| _ = app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput::default()));
    assert_eq!((app.page(), app.run().unwrap().age), (Page::Flying, 0.0));
    let begin = app.run().unwrap().mission.start.at;
    app.advance(30.0, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    let pos = app.frame().player.pos;
    assert!((pos.x - begin[0]).abs() < 60.0 && (pos.z - begin[1]).abs() < 60.0, "the first touch begins it afresh");
}

#[test]
fn a_photograph_leads_on_to_the_next_pass_or_the_same_one_in_under_a_second() {
    let mut p = Hands::new(SEEN);
    p.frames(5, 0);
    p.until_viewing();
    assert_eq!(p.app.run().unwrap().photographs().unwrap().photos.len(), 1);
    assert!(!p.app.run().unwrap().photographs().unwrap().photo(Stage::Print).unwrap().caption.text.is_empty());
    p.frames(60 * 4, 0);
    assert_eq!(p.app.run().unwrap().stage, Stage::Print);
    assert!(p.app.exposing((1920, 1080)).is_some());
    // "Again" is the second button, and R says the same.
    p.tap(key::RIGHT);
    p.tap(key::ENTER);
    assert_eq!((p.app.page(), p.app.run().unwrap().photographs().unwrap().pass, p.app.run().unwrap().photographs().unwrap().photos.len()), (Page::Flying, 0, 0));
    p.until_viewing();
    p.frames(60 * 4, 0);
    p.tap(key::ENTER);
    assert_eq!((p.app.page(), p.app.run().unwrap().photographs().unwrap().pass), (Page::Flying, 1));
    // The way out.
    p.tap(key::ESCAPE);
    assert_eq!(p.app.page(), Page::Paused);
    p.tap(key::ESCAPE);
    assert_eq!(p.app.page(), Page::Flying);
}

#[test]
fn what_was_done_is_there_next_time_and_the_album_opens() {
    let mut app = App::new(Box::new(ground()), SEEN, false);
    assert!(fly(&mut app, &mut Player::new(Device::Pad, Skill::Expert), 6.0, |_| {}));
    let saved = app.unsaved().expect("something to keep");
    assert!(saved.len() < 60_000, "{} bytes, and it is written whole every time", saved.len());
    let mut p = Hands::new(saved.as_bytes());
    // A machine flies two of its passes exactly alike, and one print of those is enough.
    assert!(p.app.career.album.len() >= 2);
    assert!(p.app.career.best("topside", 0).unwrap() > 70.0 && p.app.career.best("topside", 1).is_none());
    p.frames(5, 0);
    p.tap(key::ESCAPE);
    // The ring and the middle alone: the album is in settings, behind IN THIS GAME.
    for step in p.app.way("album") {
        p.tap(if step.is_choose() { key::ENTER } else { step.key() });
    }
    assert_eq!(p.app.page(), Page::Album);
    let first = p.app.exposing((1280, 720)).expect("a photograph");
    p.tap(key::RIGHT);
    assert_ne!(p.app.exposing((1280, 720)).unwrap().snap, first.snap);
    p.tap(key::ESCAPE);
    assert_eq!(p.app.page(), Page::Paused);
}

#[test]
fn the_same_hands_give_the_same_photographs() {
    let once = || {
        let mut app = App::new(Box::new(ground()), SEEN, false);
        fly(&mut app, &mut Player::new(Device::Remote, Skill::Regular), 6.0, |_| {});
        app.run().unwrap().photographs().unwrap().photos.iter().map(|p| p.snap).collect::<Vec<_>>()
    };
    assert_eq!(once(), once());
}

/// She keeps only the fair ones. Anybody else may keep what they like.
#[test]
fn a_photograph_that_was_saved_is_in_the_album_however_bad() {
    let mut app = App::new(Box::new(ground()), SEEN, false);
    app.offer_saving();
    let mut time = 1.0;
    let mut step = |app: &mut App, keys: u32, touched: u32| {
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys: keys | touched, keys_pressed: keys, ..Default::default() });
    };
    // Straight past her, high up.
    for i in 0..60 * 120 {
        step(&mut app, 0, if i < 240 { key::DOWN } else { 0 });
        if app.run().unwrap().stage == Stage::Print {
            break;
        }
    }
    assert_eq!(app.run().unwrap().stage, Stage::Print);
    assert!(app.run().unwrap().photographs().and_then(|p| p.photo(Stage::Print)).unwrap().score < 40.0 && app.career.album.is_empty());
    (0..60).for_each(|_| step(&mut app, 0, 0));
    for k in [key::RIGHT, key::RIGHT, key::ENTER] {
        step(&mut app, k, 0);
        step(&mut app, 0, 0);
    }
    assert!(app.take_save());
    assert_eq!(App::new(Box::new(ground()), app.unsaved().unwrap().as_bytes(), false).career.album.len(), 1);
}

/// Every word and number of every page stays inside every window.
#[test]
fn every_page_fits_every_window() {
    let sizes = [(1024, 642), (1920, 1080), (3840, 2160), (2560, 1664), (900, 560), (1280, 960)];
    for device in [Device::Keyboard, Device::Pad, Device::Remote] {
        let mut app = App::new(Box::new(ground()), SEEN, false);
        app.offer_saving();
        let mut count = 0;
        let mut check = |app: &App| {
            count += 1;
            // Every page changes slowly enough for a look now and then.
            if count % 23 != 0 {
                return;
            }
            for (w, h) in sizes {
                let [left, top, right, bottom] = app.overlay((w, h)).bounds();
                let run = app.run().unwrap();
                assert!(left >= -0.5 && top >= -0.5 && right <= w as f32 + 0.5 && bottom <= h as f32 + 0.5, "{w}x{h} {device:?} {:?} {:?} {left} {top} {right} {bottom}", run.stage, run.speech.showing());
            }
        };
        assert!(fly(&mut app, &mut Player::new(device, Skill::First), 6.0, &mut check));
        (0..60).for_each(|i| {
            app.advance(1_000.0 + f64::from(i) / 60.0, &DeviceInput { device: device as u32, pads: 1, ..Default::default() });
            check(&app);
        });
    }
}

/// And on a phone clear of the notch as well, whichever way it is held, all the way to the medals and the album.
#[test]
fn every_page_fits_every_phone() {
    for phone in PHONES {
        let (wide, tall, edges) = phone;
        let mut app = App::new(Box::new(ground()), SEEN, false);
        app.offer_saving();
        hold(&mut app, phone);
        let size = (3 * wide as u32, 3 * tall as u32);
        let check = |app: &App| {
            let b = app.overlay(size).bounds().map(|v| v / 3.0);
            let run = app.run().unwrap();
            // Darkness and the frame of a film cover the whole picture.
            let inside = if run.stage == Stage::Film { [0.0; 4] } else { edges };
            let fits = b[0] >= inside[0] - 0.5 && b[1] >= inside[1] - 0.5 && b[2] <= wide - inside[2] + 0.5 && b[3] <= tall - inside[3] + 0.5;
            assert!(fits, "{wide}x{tall} {:?} {:?} {:?} {b:?}", app.page(), run.stage, run.speech.showing());
        };
        let mut count = 0;
        assert!(fly(&mut app, &mut Player::new(Device::Touch, Skill::Regular), 6.0, |app| {
            count += 1;
            if count % 23 == 0 {
                check(app);
            }
        }));
        let mut time = 1_000.0;
        let mut press = |app: &mut App, touch: Option<[f32; 2]>| {
            for i in 0..60 {
                time += 1.0 / 60.0;
                let tap = if touch.is_some() && i == 0 { button::A } else { 0 };
                app.advance(time, &DeviceInput { device: Device::Touch as u32, touch: touch.unwrap_or_default(), buttons: tap, pressed: tap, ..Default::default() });
                check(app);
            }
        };
        press(&mut app, None);
        // Between the buttons is nothing, and the last of them is the album.
        press(&mut app, Some([0.0, 0.9]));
        assert_eq!(app.page(), Page::Viewing);
        let last = (0..9).filter_map(|i| app.pressed_at(i)).next_back().unwrap();
        press(&mut app, Some(last));
        assert_eq!(app.page(), Page::Album);
        press(&mut app, Some([0.8, 0.0]));
        assert_eq!(app.page(), Page::Album);
        press(&mut app, Some([0.0, 0.0]));
        assert_eq!(app.page(), Page::Viewing);
    }
}

/// Every light can be flown well, each is offered when the one before has earned a medal, and what they
/// should ask for their medals.
#[test]
fn every_light_is_worth_coming_back_for() {
    use guns_app::mission::list;
    for m in list::lights(&list::MISSIONS[0]) {
        for device in [Device::Keyboard, Device::Pad, Device::Remote] {
            let mut scores = Vec::new();
            for skill in Skill::ALL {
                let mut app = App::new(Box::new(ground()), SEEN, false);
                assert!(app.begin_mission(m.id));
                assert!(fly(&mut app, &mut Player::new(device, skill), 6.0, |_| {}));
                let r = app.record().unwrap();
                scores.push(r.score);
                println!("{} {device:?} {skill:?}: {:.0} {:?} medal {} crashes {}", m.id, r.score, r.photos.iter().map(|p| p.round()).collect::<Vec<_>>(), r.medal, r.crashes);
                for p in &app.run().unwrap().photographs().unwrap().photos {
                    println!("     {:4.0} m top {:.2} lit {} behind {:.2} | {} {:?}", p.sight.away, p.sight.top, p.sight.sunlit, p.sight.sun_behind, p.caption.text, p.facts);
                }
            }
            assert!(scores[3] > 80.0, "{} {device:?} {scores:?}", m.id);
        }
    }
}

#[test]
fn a_medal_opens_the_next_light_and_it_is_there_next_time() {
    let mut app = App::new(Box::new(ground()), SEEN, false);
    let dawn = guns_app::mission::list::find("topside-dawn").unwrap();
    assert!(!app.career.is_open(dawn));
    assert!(app.career.light_line().contains("BRONZE BRINGS DAWN MIST"));
    app.career.turn_light();
    assert_eq!(app.career.light, "topside");
    assert!(fly(&mut app, &mut Player::new(Device::Pad, Skill::Expert), 6.0, |_| {}));
    assert!(app.career.is_open(dawn));
    // The second button under the results.
    let mut p = Hands { app, time: 5_000.0 };
    p.frames(60, 0);
    p.tap(key::RIGHT);
    p.tap(key::ENTER);
    assert_eq!(p.app.run().unwrap().mission.id, "topside-dawn");
    let saved = p.app.unsaved().expect("something to keep");
    let again = App::new(Box::new(ground()), saved.as_bytes(), false);
    assert!(again.career.is_open(dawn) && again.career.light == "topside-dawn");
}
