//! A day from door to door, on the real ground, played by script; and out of every step of it, both ways.
//! `cargo test -p guns-app --test day -- --nocapture` tells how long each step took.

use guns_app::foot::check;
use guns_app::foot::guest::Guest;
use guns_app::inbox::{TRIAL, mail::pack};
use guns_app::{App, Floor, Go, Land, Page, Plain, Terrain};
use guns_core::{Device, DeviceInput, button};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

struct Player {
    app: App,
    time: f64,
    guest: Guest,
}

impl Player {
    fn new(saved: &str) -> Player {
        Player::of(Box::new(LAND.clone()), saved)
    }
    fn of(land: Box<dyn Land>, saved: &str) -> Player {
        let mut app = App::new(land, format!("begun yes\nview chase\n{saved}").as_bytes(), false);
        app.set_shape((1_920, 1_080));
        // Days with a chore, and one without steps.
        app.give_mail(TRIAL);
        let mut p = Player { app, time: 0.0, guest: Guest::new(Device::Pad) };
        p.wait(4);
        p
    }
    fn frame(&mut self, input: DeviceInput) {
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &DeviceInput { device: Device::Pad as u32, pads: 1, ..input });
    }
    fn wait(&mut self, frames: usize) {
        (0..frames).for_each(|_| self.frame(DeviceInput::default()));
    }
    fn press(&mut self, b: u32) {
        self.frame(DeviceInput { buttons: b, pressed: b, ..Default::default() });
        self.wait(20);
    }
    fn line(&mut self, name: &str) {
        // With the ring and the middle alone, through settings where the line is now.
        for step in self.app.way(name) {
            self.press(if step.is_choose() { button::A } else { step.button() });
        }
    }
    /// Out of the mail, however deep in it he is.
    fn out(&mut self) {
        while reads(&self.app) {
            self.press(button::B);
        }
    }
    fn menu(&mut self) -> Vec<String> {
        self.press(button::MENU);
        self.app.told().into_iter().map(|t| t.name).collect()
    }
    fn begin(saved: &str) -> Player {
        let mut p = Player::new(saved);
        // The day is in settings now, behind IN THIS GAME, and the ring and the middle reach it.
        p.press(button::MENU);
        assert!(p.app.way("day").len() > 1);
        p.line("day");
        p
    }
    /// Does whatever there is to do until something is so. Returns the seconds it took.
    fn until(&mut self, what: &str, most: f64, is: impl Fn(&App) -> bool) -> f64 {
        let from = self.time;
        while !is(&self.app) {
            assert!(self.time - from < most, "{what}: {:?}", self.app.on_foot().map(|f| (f.leg, f.drives, f.here(), f.left(), f.goal().name.clone(), f.point())));
            let input = self.app.on_foot().map_or(DeviceInput::default(), |f| self.guest.input(f, &*LAND, None));
            self.frame(input);
        }
        println!("{what}: {:.0} s", self.time - from);
        self.wait(20);
        self.time - from
    }
    fn saved(&mut self) -> String {
        self.app.unsaved().expect("something to save")
    }
}

const NORTH: &str = "over alaska-knik\n";
fn reads(app: &App) -> bool {
    app.told().iter().any(|t| t.name == "search")
}
fn goes_to(app: &App, name: &str) -> bool {
    app.on_foot().is_some_and(|f| f.goal().name == name)
}

/// Every step can be done from where the last one ended, on the real roads and round the real buildings.
#[test]
fn there_is_a_way_from_each_step_to_the_next() {
    let pack = pack(TRIAL).unwrap();
    for day in &pack.days {
        let others = guns_app::props::check::standing(&pack.props, day.number, &*LAND);
        let (wrong, long) = check::day(day.number, &day.steps, &*LAND, None, &others);
        println!("day {}: {long:.0?} m", day.number);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(long.len(), if day.steps.is_empty() { 0 } else { 4 });
    }
    // The checker finds what cannot be walked or driven.
    let far = guns_app::foot::day::read("walk own-jet; fly").unwrap();
    assert!(check::day(1, &far, &*LAND, None, &[]).0.join("; ").contains("no way on foot"));
    let back = guns_app::foot::day::read("walk door; drive home; fly").unwrap();
    assert!(!check::day(1, &back, &*LAND, None, &[]).0.is_empty());
}

/// On the way to work he goes by something that is not the same the next day.
#[test]
fn the_town_changes_on_the_way() {
    let pack = pack(TRIAL).unwrap();
    let near = |day: u32| -> Vec<String> {
        let mut seen = Vec::new();
        for k in 0..pack.days[0].steps.len() {
            let Ok(Some(e)) = guns_app::foot::day::errand(1, &pack.days[0].steps, k) else { continue };
            let mut from = e.from.at;
            for (_, to) in &e.legs {
                let way = guns_app::wheels::guest::by_road(&LAND.built().unwrap().roads, from, to.at);
                let by = |p: &guns_app::props::Prop| way.iter().any(|w| (w[0] - p.at[0]).abs().max((w[1] - p.at[1]).abs()) < 40.0);
                seen.extend(pack.props.iter().filter(|p| (p.days[0]..=p.days[1]).contains(&day) && by(p)).map(|p| p.id.clone()));
                from = to.at;
            }
        }
        seen.sort();
        seen.dedup();
        seen
    };
    println!("day 1: {:?}, day 2: {:?}", near(1), near(2));
    assert!(!near(1).is_empty() && near(1) != near(2));
}

/// From home to home, with nothing left out but most of the flight.
#[test]
fn a_whole_day() {
    let mut p = Player::begin(NORTH);
    assert!(p.app.on_foot().unwrap().drives);
    p.until("home to the gate", 400.0, |a| goes_to(a, "desk"));
    p.until("through it to the office", 200.0, |a| goes_to(a, "door"));
    assert!(!p.app.on_foot().unwrap().drives);
    assert!(p.saved().contains("sample 1 step 1"));
    p.until("to the door", 60.0, reads);
    p.out();
    assert!(goes_to(&p.app, "own-jet"));
    p.until("to the jet, and there is a chore", 120.0, reads);
    p.press(button::A);
    assert!(p.app.on_foot().is_none() && p.app.page() == Page::Flying);
    p.wait(60 * 70);
    // It is offered, and he can go on as he is.
    // The day's lines are in settings now, behind IN THIS GAME.
    p.menu();
    let menu = p.app.menu_kept();
    assert!(menu.contains(&"day".to_string()) && menu.contains(&"endday".to_string()) && !menu.contains(&"flight".to_string()), "{menu:?}");
    p.line("day");
    let foot = p.app.on_foot().expect("on the ground again");
    assert!(foot.drives && foot.goal().name == "home");
    p.until("home again", 500.0, |a| a.on_foot().is_none());
    // The next day has no steps, so it is at the mail.
    let saved = p.saved();
    assert!(reads(&p.app) && saved.contains("sample 2\n") && saved.contains("flew:1 ended:1"), "{saved}");
}

/// What was begun goes on where it was left, on another visit.
#[test]
fn it_goes_on_another_time() {
    for (step, goal, drives) in [(0, "gate-road", true), (1, "door", false), (2, "own-jet", false), (4, "home", true)] {
        let p = Player::new(&format!("over alaska-day\nsample 1 step {step}\n"));
        let foot = p.app.on_foot().unwrap_or_else(|| panic!("step {step}"));
        assert_eq!((foot.goal().name.as_str(), foot.drives), (goal, drives));
        if step == 2 {
            assert!((foot.truck.car.pos - foot.here()).length() > 15.0, "the truck is where he left it");
        }
    }
    // Something else in between, and then on with it.
    let mut p = Player::new(&format!("{NORTH}sample 1 step 2\n"));
    assert!(p.app.on_foot().is_none());
    p.press(button::MENU);
    assert!(p.app.way("day").len() > 1);
    p.line("day");
    assert!(goes_to(&p.app, "own-jet"));
}

/// On the web page the roads come after the day has begun. It begins again where it was, and goes by them.
#[test]
fn the_roads_come_later() {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let bare = Terrain::new(Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap()), None);
    let mut app = App::new(Box::new(bare), b"begun yes\nover alaska-day\nsample 1 step 0\n", false);
    let mut time = 0.0;
    let mut wait = |app: &mut App, n: usize| (0..n).for_each(|_| { time += 1.0 / 60.0; app.advance(time, &DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 0.5], ..Default::default() }) ; });
    wait(&mut app, 200);
    let straight = app.on_foot().expect("he has set out").left();
    app.land_arrives(Box::new(LAND.clone()));
    wait(&mut app, 2);
    let foot = app.on_foot().expect("and still is");
    assert!(foot.left() > straight + 300.0 && foot.truck.gone < 1.0, "{straight:.0} m, then {:.0} m", foot.left());
}

/// On the web page the day can begin before there is land to fly over. Whoever goes straight to the flight then is flying it as soon
/// as there is, and is not left at the wheel.
#[test]
fn the_flight_begins_when_its_land_comes() {
    let floor = Floor::read(vec![0; Floor::SIDE * Floor::SIDE], LAND.map()).unwrap();
    let mut p = Player::of(Box::new(floor), "over alaska-day\nsample 1 step 0\n");
    assert!(p.app.on_foot().is_some());
    p.menu();
    p.line("flight");
    p.press(button::A);
    p.wait(60);
    assert!(p.app.run().is_none() && p.app.page() == Page::Flying, "there is nothing to fly over yet");
    p.app.land_arrives(Box::new(LAND.clone()));
    p.wait(2);
    assert!(p.app.on_foot().is_none(), "he is still at the wheel");
    assert_eq!(p.app.run().map(|r| r.mission.id), Some("low"));
    assert_eq!(p.app.page(), Page::Flying);
}

/// From every step there are two ways out: two presses to the flight, and one to the end of the day.
#[test]
fn every_step_can_be_left_both_ways() {
    for step in [0, 1, 2, 4] {
        let begin = || Player::new(&format!("over alaska-day\nsample 1 step {step}\n"));
        // Held for as long as it takes, and then the chore.
        let mut p = begin();
        for i in 0..90 {
            p.frame(DeviceInput { buttons: button::A, pressed: if i == 0 { button::A } else { 0 }, ..Default::default() });
        }
        p.wait(20);
        assert!(reads(&p.app), "step {step}");
        p.press(button::A);
        assert!(p.app.on_foot().is_none() && p.saved().contains("over alaska-low"), "step {step}");
        // The same by the menu.
        let mut p = begin();
        p.menu();
        p.line("flight");
        assert!(reads(&p.app));
        // He may think better of it.
        p.out();
        assert!(p.app.on_foot().is_some() && p.app.page() == Page::Flying);
        p.menu();
        p.line("endday");
        assert!(reads(&p.app) && p.saved().contains("sample 2\n"), "step {step}");
    }
}

/// A day without steps is as it was, and so is whoever never begins one.
#[test]
fn nobody_has_to() {
    let mut p = Player::new(&format!("{NORTH}sample 2\n"));
    assert!(!p.menu().contains(&"day".to_string()));
    let mut p = Player::new(NORTH);
    p.menu();
    p.line("mail");
    p.press(button::A);
    p.press(button::A);
    assert!(p.app.on_foot().is_none() && p.app.page() == Page::Flying);
    p.app.fly_to(Go::KnikArm, &DeviceInput::default());
    // The day is a line of settings now, behind IN THIS GAME; the end of it is not there while its flight is still to come.
    p.menu();
    let kept = p.app.menu_kept();
    assert!(kept.contains(&"day".to_string()) && !kept.contains(&"endday".to_string()), "{kept:?}");
    // Over the other country it waits for this one.
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.advance(0.0, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    app.fly_to(Go::Day, &DeviceInput::default());
    assert!(app.on_foot().is_none() && app.unsaved().is_some_and(|s| s.contains("over alaska-day")));
}
