//! People who have never flown, played by rules: one who does as asked, clumsily; one who saws at the stick;
//! one who freezes; one who presses everything; one who never reads; and one who flies already. Each on every
//! device, over the real land, through the whole app. What this cannot show is in spec/teaching.md.

use guns_app::flight::Begin;
use guns_app::teach::{Item, Move, Skill};
use guns_app::{App, Glass, Go, Page, Plain};
use guns_core::frame::{Leg, StartStep};
use guns_core::units::{to_deg, to_ft, to_kt};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Arc<Ground>> = LazyLock::new(|| {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/world/world.gwp"
    ))
    .unwrap();
    Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
});
const DEVICES: [Device; 4] = [Device::Keyboard, Device::Pad, Device::Touch, Device::Remote];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Who {
    /// Follows the drawing, late and too hard, and lets go in between.
    Willing,
    /// Swings from side to side.
    Sawing,
    /// Touches it once, and never again.
    Frozen,
    /// Hits everything, all the time.
    Masher,
    /// Flies about as they like and looks at nothing.
    Deaf,
    /// Does it all at once.
    Quick,
}

/// A phone, for those who hold one.
fn on(device: Device, mut app: App) -> App {
    if device == Device::Touch {
        app.set_shape((844, 390));
        app.set_glass(Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
    }
    app
}

struct Player {
    app: App,
    who: Who,
    device: Device,
    time: f64,
    /// What has been drawn, and not yet taken in.
    seen: std::collections::VecDeque<Option<Move>>,
    pressed: u32,
    thumb: [f32; 2],
    dice: u32,
    left: Vec<(Skill, f64)>,
    lowest: f64,
}

impl Player {
    fn new(who: Who, device: Device) -> Player {
        let app = App::new(Box::new(LAND.clone()), b"", false);
        let app = on(device, app);
        Player {
            app,
            who,
            device,
            time: 5.0,
            seen: Default::default(),
            pressed: 0,
            thumb: [0.0; 2],
            dice: 7,
            left: Vec::new(),
            lowest: 1e9,
        }
    }

    fn roll(&mut self) -> u32 {
        self.dice = self
            .dice
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.dice >> 16
    }

    /// The movement they want to make, on whatever they hold.
    fn hands(&mut self, wish: Option<Move>) -> DeviceInput {
        let mut i = DeviceInput {
            device: self.device as u32,
            pads: 1,
            ..Default::default()
        };
        let click = |on: bool, bit: u32, was: &mut u32| {
            let pressed = if on && *was & bit == 0 { bit } else { 0 };
            *was = if on { *was | bit } else { *was & !bit };
            pressed
        };
        match (self.device, wish) {
            (Device::Keyboard, Some(Move::Fly([x, y]))) => {
                // A key is all or nothing, so a little is a tap.
                let taps = |v: f32| if self.app.landing_lesson() && f64::from(v.abs()) < (self.time * 2.0).fract() { 0.0 } else { v };
                let y = taps(y);
                let least = if self.app.landing_lesson() { 0.05 } else { 0.3 };
                for (on, k) in [
                    (x > least, key::RIGHT),
                    (x < -least, key::LEFT),
                    (y > least, key::DOWN),
                    (y < -least, key::UP),
                ] {
                    i.keys |= if on { k } else { 0 };
                }
            }
            (Device::Keyboard, Some(Move::Power(p))) => i.keys = if p > 0.0 { key::W } else { key::S },
            (Device::Keyboard, Some(Move::Wheels)) => (i.keys, i.keys_pressed) = (key::G, key::G),
            (Device::Pad, Some(Move::Wheels)) => (i.buttons, i.pressed) = (button::DOWN, button::DOWN),
            (Device::Touch, Some(Move::Wheels)) => (i.buttons, i.pressed, i.touch) = (button::A, button::A, [0.0, -0.8]),
            (Device::Remote, Some(Move::Wheels)) => (i.buttons, i.pressed) = (button::CLICK, button::CLICK),
            (Device::Keyboard, Some(Move::Look(_))) => i.keys = key::L,
            (Device::Pad, Some(Move::Fly([x, y]))) => i.left = [x, -y],
            // On glass, down is back.
            (Device::Touch, Some(Move::Fly([x, y]))) => (i.left, i.touching) = ([x, -y], 1),
            (Device::Pad | Device::Touch, Some(Move::Power(p))) => i.triggers[if p > 0.0 { 1 } else { 0 }] = 1.0,
            (Device::Pad | Device::Touch, Some(Move::Look(_))) => i.right = [1.0, 0.0],
            (Device::Remote, Some(Move::Fly([x, y]))) if self.app.landing_lesson() => {
                // Put down, slid to where it should be, and kept there.
                i.touching = 1;
                self.thumb = [self.thumb[0] + (0.6 * x - self.thumb[0]) * 0.2, self.thumb[1] + (0.6 * y - self.thumb[1]) * 0.2];
                i.touch = self.thumb;
            }
            (Device::Remote, Some(Move::Fly([x, y]))) => {
                // A stroke across the pad, then lift and begin again.
                i.touching = 1;
                self.thumb = [self.thumb[0] + 0.012 * x, self.thumb[1] + 0.012 * y];
                if self.thumb.iter().any(|t| t.abs() > 0.8) {
                    (self.thumb, i.touching) = ([0.0; 2], 0);
                }
                i.touch = self.thumb;
            }
            (Device::Remote, Some(Move::Power(p))) => {
                self.thumb = [0.0; 2];
                let on = (self.time * 1.0).fract() < 0.1;
                i.pressed = click(on, if p > 0.0 { button::UP } else { button::DOWN }, &mut self.pressed);
                i.buttons = self.pressed;
            }
            _ => self.thumb = [0.0; 2],
        }
        i
    }

    fn decide(&mut self) -> DeviceInput {
        let caption = self.app.caption();
        match self.who {
            Who::Frozen => self.hands(if self.time < 6.0 {
                Some(Move::Fly([0.4, 0.0]))
            } else {
                None
            }),
            Who::Quick => self.hands(caption.control.filter(|_| !caption.showing)),
            Who::Willing => {
                // Half a second late with everything, and all the way over with it.
                self.seen.push_back(caption.control.filter(|_| !caption.showing));
                let plan = if self.seen.len() > 28 { self.seen.pop_front().flatten() } else { None };
                self.hands(plan.map(|m| {
                    if let (Move::Fly([x, y]), Device::Keyboard | Device::Remote) = (m, self.device) {
                        Move::Fly([
                            x.signum() * f32::from(u8::from(x != 0.0)),
                            y.signum() * f32::from(u8::from(y != 0.0)),
                        ])
                    } else {
                        m
                    }
                }))
            }
            Who::Sawing => {
                let way = if (self.time * 1.6).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                };
                match caption.control {
                    Some(m @ (Move::Power(_) | Move::Look(_))) => self.hands(Some(m)),
                    Some(Move::Fly([x, y])) if self.app.caption().line.is_none() => {
                        self.hands(Some(Move::Fly([x, y])))
                    }
                    _ => self.hands(Some(Move::Fly([way, 0.3 * way]))),
                }
            }
            Who::Deaf => {
                let way = [
                    guns_core::math::sin(self.time * 0.31) as f32,
                    guns_core::math::sin(self.time * 0.17) as f32 * 0.6,
                ];
                self.hands(Some(Move::Fly(way)))
            }
            Who::Masher => {
                let dice = self.roll();
                let mut i = self.hands(if dice.is_multiple_of(3) {
                    None
                } else {
                    Some(Move::Fly([
                        if dice % 5 < 2 { 1.0 } else { -1.0 },
                        if dice % 7 < 3 { 1.0 } else { -1.0 },
                    ]))
                });
                if self.device == Device::Keyboard {
                    // Everything but Escape, which would stop the test, and P, which says that they fly already.
                    let any = (1 << (dice % 20)) & !key::P;
                    (i.keys_pressed, i.keys) = (any, i.keys | any);
                } else {
                    let mut bit = (1 << (dice % 16)) & !(button::MENU | button::Y | button::PLAY_PAUSE);
                    if self.device == Device::Touch {
                        // There is nothing to press but the menu.
                        bit = 0;
                    }
                    (i.pressed, i.buttons) = (bit, i.buttons | bit);
                }
                i
            }
        }
    }

    fn picture(&mut self) {
        let input = self.decide();
        let before = self.app.lesson();
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &input);
        assert_eq!(self.app.page(), Page::Flying);
        if std::env::var("LAST").is_ok_and(|w| w.parse::<f64>().is_ok_and(|w| self.time - 5.0 > w)) && self.who == Who::Deaf && self.device == Device::Touch && (self.time * 5.0).fract() < 1.0 / 12.0 {
            let j = &self.app.frame().player;
            println!("   {:.1} bank {:.0} climb {:.1} lever {:.2} {:.0} kt {:.1} g agl {:.0} aoa {:.0} gcas {} {:?} input {:?}", self.time - 5.0, to_deg(j.att.heading_pitch_bank().2), to_deg(j.vel.elevation()), j.throttle, to_kt(j.cas), j.g, j.agl, to_deg(j.alpha), self.app.frame().gcas.flying, self.app.caption().showing, input.left);
        }
        let jet = &self.app.frame().player;
        self.lowest = self.lowest.min(jet.agl);
        assert!(
            jet.alive,
            "{:?} on {:?} hit the ground after {:.0} s",
            self.who,
            self.device,
            self.time - 5.0
        );
        if std::env::var("TRACE").is_ok_and(|w| before.is_some_and(|b| b.name() == w)) && (self.time * 2.0).fract() < 1.0 / 30.0 {
            let j = &self.app.frame().player;
            println!("   {:.1} bank {:.0} climb {:.1} heading {:.0} lever {:.2} {:.0} kt {:.1} g agl {:.0} {:?}", self.time - 5.0, to_deg(j.att.heading_pitch_bank().2), to_deg(j.vel.elevation()), to_deg(j.vel.heading()), j.throttle, to_kt(j.cas), j.g, to_ft(j.agl), self.app.caption().control);
        }
        if let Some(skill) = before.filter(|s| self.app.lesson() != Some(*s)) {
            self.left.push((skill, self.time - 5.0));
        }
    }

    /// Fly until the first flight is over. Returns how long it took.
    fn fly(&mut self) -> f64 {
        while self.app.first_flight() {
            self.picture();
            assert!(
                self.time < 5.0 + 60.0 * 15.0,
                "{:?} on {:?} is stuck at {:?}: {:?}",
                self.who,
                self.device,
                self.app.lesson(),
                self.left
            );
        }
        self.time - 5.0
    }
}

fn story(p: &Player, took: f64) -> String {
    let steps: Vec<_> = p
        .left
        .iter()
        .map(|(s, t)| {
            format!(
                "{} {t:.0}{}",
                s.name(),
                if p.app.known().times(*s) > 0 { "" } else { "-" }
            )
        })
        .collect();
    format!(
        "{:?} on {:?}: {:.0} min {:02.0} s, lowest {:.0} ft; {}",
        p.who,
        p.device,
        (took / 60.0).floor(),
        took % 60.0,
        to_ft(p.lowest),
        steps.join(", ")
    )
}

fn all(who: Who) -> Vec<(Player, f64)> {
    DEVICES
        .iter()
        .map(|d| {
            let mut p = Player::new(who, *d);
            let took = p.fly();
            println!("{}", story(&p, took));
            (p, took)
        })
        .collect()
}

#[test]
fn somebody_willing_learns_to_fly_in_about_five_minutes() {
    for (p, took) in all(Who::Willing) {
        for skill in [
            if p.device == Device::Remote { Skill::Lean } else { Skill::Turn },
            Skill::Climb,
            Skill::Height,
            Skill::Power,
            Skill::Low,
        ] {
            assert!(
                p.app.known().times(skill) > 0,
                "{:?} never did {skill:?}",
                p.device
            );
        }
        assert!((150.0..420.0).contains(&took), "{took}");
        assert!(p.app.known().met(Item::Height) && p.app.known().met(Item::Compass));
    }
}

#[test]
fn a_quick_player_is_not_held_up() {
    for (_, took) in all(Who::Quick) {
        assert!(took < 330.0, "{took}");
    }
}

#[test]
fn nobody_is_stuck_or_lost_whatever_they_do() {
    for who in [Who::Sawing, Who::Frozen, Who::Masher, Who::Deaf] {
        for (_, took) in all(who) {
            assert!(took < 720.0, "{who:?} {took}");
        }
    }
}

/// Somebody who plays with everything, all through the first flight, and lets go. A stick that is let go keeps the
/// bank and the path, and whatever that leads to is never the ground.
#[test]
fn letting_go_never_ends_in_the_ground() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut p = Player::new(Who::Deaf, device);
        for round in 0..12 {
            for _ in 0..60 * (5 + round) {
                if p.app.first_flight() {
                    p.picture();
                }
            }
            for _ in 0..60 * 25 {
                p.time += 1.0 / 60.0;
                p.app.advance(p.time, &DeviceInput { device: device as u32, ..Default::default() });
                assert!(p.app.frame().player.alive, "{device:?}, round {round}");
            }
            if !p.app.first_flight() {
                break;
            }
        }
    }
}

/// With easy flying the jet always comes back to level.
#[test]
fn with_easy_flying_letting_go_levels_it() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut p = Player::new(Who::Deaf, device);
        p.app = on(device, App::new(Box::new(LAND.clone()), b"flying easy\nview chase", false));
        for round in 0..12 {
            (0..60 * (5 + round)).for_each(|_| p.picture());
            // The jet may take a turn at showing something meanwhile. Then it is not at rest.
            let mut rested = 0;
            for _ in 0..60 * 9 {
                rested = if p.app.caption().showing || p.app.frame().gcas.flying { 0 } else { rested + 1 };
                p.time += 1.0 / 60.0;
                p.app.advance(
                    p.time,
                    &DeviceInput {
                        device: device as u32,
                        ..Default::default()
                    },
                );
            }
            if !p.app.first_flight() {
                break;
            }
            let jet = &p.app.frame().player;
            let (_, _, bank) = jet.att.heading_pitch_bank();
            if rested > 60 * 6 {
                assert!(
                    to_deg(bank).abs() < 12.0 && to_deg(jet.vel.elevation()).abs() < 14.0,
                    "{device:?} bank {:.0} climb {:.0} {:?} {:.0} ft, {:.0} above, round {round}",
                    to_deg(bank),
                    to_deg(jet.vel.elevation()),
                    p.app.lesson(),
                    to_ft(jet.pos.y),
                    to_ft(jet.agl)
                );
            }
            assert!(
                (200.0..660.0).contains(&to_kt(jet.cas)),
                "{}",
                to_kt(jet.cas)
            );
        }
    }
}

#[test]
fn left_alone_it_shows_the_first_lesson_for_ever() {
    let mut p = Player::new(Who::Frozen, Device::None);
    p.time = 10.0;
    for _ in 0..60 * 240 {
        p.picture();
    }
    assert!(p.app.first_flight() && p.app.lesson().is_some());
}

#[test]
fn it_can_be_left_out_and_is_not_offered_twice() {
    let mut p = Player::new(Who::Frozen, Device::Pad);
    let pad = |b: u32| DeviceInput {
        device: Device::Pad as u32,
        pressed: b,
        buttons: b,
        ..Default::default()
    };
    let press = |p: &mut Player, b: u32| {
        for i in 0..20 {
            p.time += 1.0 / 60.0;
            p.app.advance(p.time, &pad(if i == 0 { b } else { 0 }));
        }
    };
    press(&mut p, 0);
    press(&mut p, button::MENU);
    press(&mut p, button::DOWN);
    press(&mut p, button::A);
    assert!(!p.app.first_flight() && p.app.page() == Page::Flying);
    assert!(
        p.app.known().met(Item::Speed),
        "nobody is left with an empty display"
    );
    let saved = p.app.unsaved().expect("worth remembering");
    assert!(!App::new(Box::new(LAND.clone()), saved.as_bytes(), false).first_flight());
}

/// One landing by somebody who does this about it. Returns whether the next thing was handed over.
fn land(p: &mut Player) -> bool {
    let lesson = p.app.known().landings;
    p.app.learn_to_land();
    p.time += 1.0 / 60.0;
    let (began, mut parts) = (p.time, Vec::new());
    loop {
        let input = p.decide();
        p.time += 1.0 / 60.0;
        p.app.advance(p.time, &input);
        let frame = p.app.frame();
        assert!(frame.player.alive, "{:?} on {:?}, lesson {lesson}: lost it on {:?} {:?}", p.who, p.device, frame.approach, parts);
        let leg = format!("{:?}", frame.approach.leg);
        if std::env::var("LAND").is_ok() && ((p.time * 1.0).fract() < 1.0 / 60.0) && p.who == Who::Quick {
            let j = &frame.player;
            println!("   {leg} {:.0} bank {:.0} climb {:.1} {:.0} kt lever {:.2} {:.1} g lateral {:.0} vertical {:.0} distance {:.0} {:?} {:?}", p.time - began, to_deg(j.att.heading_pitch_bank().2), to_deg(j.vel.elevation()), to_kt(j.cas), j.throttle, j.g, frame.approach.lateral, frame.approach.vertical, frame.approach.distance, p.app.caption().line.map(|l| l.text), p.app.caption().control);
        }
        if parts.last() != Some(&leg) {
            parts.push(leg);
        }
        if let Some(grade) = frame.approach.grade {
            println!("{:?} on {:?}, lesson {lesson}: {grade} after {:.0} s, next {}", p.who, p.device, p.time - began, p.app.known().landings);
            assert!(grade >= 40, "{grade}");
            return p.app.known().landings > lesson;
        }
        assert!(p.time - began < 700.0, "{:?} on {:?}, lesson {lesson}: {parts:?}", p.who, p.device);
    }
}

fn been(who: Who, device: Device) -> Player {
    let mut p = Player::new(who, device);
    p.app = on(device, App::new(Box::new(LAND.clone()), b"begun yes\nview chase", false));
    p
}

#[test]
fn each_good_landing_hands_over_one_thing_more_until_it_is_all_theirs() {
    for device in DEVICES {
        let mut p = been(Who::Quick, device);
        for lesson in 0..5 {
            assert!(land(&mut p), "{device:?}, lesson {lesson}");
        }
        assert_eq!(p.app.known().landings, 5);
    }
}

#[test]
fn whoever_does_nothing_is_landed_and_learns_the_same_again() {
    for who in [Who::Frozen, Who::Deaf, Who::Sawing] {
        for device in DEVICES {
            for lesson in 0..5 {
                let mut p = been(who, device);
                p.app = on(device, App::new(Box::new(LAND.clone()), format!("begun yes\nlandings {lesson}").as_bytes(), false));
                p.time = 20.0;
                let more = land(&mut p);
                assert!(who != Who::Frozen || !more, "nothing was done");
            }
        }
    }
}

#[test]
fn whoever_flies_already_says_so_in_one_press() {
    for (device, pressed, keys, touch) in [
        (Device::Keyboard, 0, key::P, [0.0; 2]),
        (Device::Pad, button::Y, 0, [0.0; 2]),
        (Device::Remote, button::PLAY_PAUSE, 0, [0.0; 2]),
        (Device::Touch, button::A, 0, [0.1, 0.69]),
    ] {
        let mut p = Player::new(Who::Frozen, device);
        let still = DeviceInput { device: device as u32, ..Default::default() };
        p.app.advance(5.0, &still);
        p.app.advance(5.02, &DeviceInput { pressed, buttons: pressed, keys, keys_pressed: keys, touch, ..still });
        assert!(!p.app.first_flight() && p.app.known().pilot && p.app.page() == Page::Flying, "{device:?}");
        assert!(p.app.known().met(Item::Ladder));
        let saved = p.app.unsaved().expect("worth remembering");
        assert!(saved.contains("pilot yes") && saved.contains("help off"));
    }
}

/// The keys that are lit on the drawing.
fn as_drawn(app: &App) -> u32 {
    match app.caption().control {
        Some(Move::Fly([x, y])) => {
            [(x > 0.3, key::RIGHT), (x < -0.3, key::LEFT), (y > 0.3, key::DOWN), (y < -0.3, key::UP)].iter().filter(|k| k.0).fold(0, |all, k| all | k.1)
        }
        Some(Move::Power(_)) => key::W,
        Some(Move::Look(_)) => key::L,
        _ => 0,
    }
}

/// A slow picture after a quick one is ordinary on a busy machine. It once had everything asked for twice.
#[test]
fn uneven_pictures_ask_for_each_thing_once() {
    let mut app = App::new(Box::new(Plain), b"", false);
    let (mut time, mut last, mut said) = (0.0, String::new(), Vec::new());
    for i in 0..12_000 {
        time += if i % 2 == 0 { 0.004 } else { 0.05 };
        let keys = as_drawn(&app);
        app.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        let now = app.caption().line.map(|l| l.text).unwrap_or_default();
        if now != last && !now.is_empty() {
            said.push(now.clone());
        }
        last = now;
        if app.lesson() == Some(Skill::Point) {
            break;
        }
    }
    assert_eq!(app.lesson(), Some(Skill::Point), "{said:?}");
    let mut once = said.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), said.len(), "{said:?}");
}

/// On the web page a draft of the land comes under the first flight, and then all of it. Whenever they come the
/// lesson goes on from where it was, and is flown to its end.
#[test]
fn land_may_come_at_any_moment_of_the_first_flight() {
    for draft in [2.0, 20.0, 50.0, 80.0, 110.0, 150.0] {
        // By the time of the gorge there is at least a draft of it.
        let first: Box<dyn guns_app::Land> = if draft > 90.0 { Box::new(LAND.clone()) } else { Box::new(Plain) };
        let mut app = App::new(first, b"", false);
        let (mut time, mut came) = (0.0, 0);
        while app.first_flight() && time < 600.0 {
            time += 1.0 / 30.0;
            if came < 2 && time > [draft, draft + 8.0][came] {
                came += 1;
                let before = (app.lesson(), app.frame().player.pos);
                app.land_arrives(Box::new(LAND.clone()));
                assert_eq!(app.lesson(), before.0, "at {time:.0}");
                assert!((app.frame().player.pos - before.1).flat().length() < 1.0, "at {time:.0} it is somewhere else");
            }
            let keys = as_drawn(&app);
            app.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
            // Ground avoidance takes the jet seven metres from the land, which somebody down a gorge may need.
            assert!(app.frame().player.alive && app.frame().player.agl > 4.0, "at {time:.0}, with land at {draft:.0}");
        }
        assert!(!app.first_flight(), "with land at {draft:.0}: {:?}", app.caption());
    }
}

/// What somebody does who follows the drawing with these hands, and starts and takes off when it is time.
fn behind_somebody(app: &App, device: Device, thumb: &mut [f32; 2], i: u32) -> DeviceInput {
    let mut out = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let f = app.frame();
    let starting = !matches!(f.start.step, StartStep::None | StartStep::Running);
    let leg = f.approach.leg;
    // The display says what to hold for a take-off.
    let away = leg == Leg::LineUp && f.wing.since.is_some_and(|s| s > 16.0) || leg == Leg::Roll;
    let wish = match app.caption().control {
        _ if away => Some(Move::Power(1.0)),
        // On the remote's pad a stick is pulled back to lift off.
        _ if leg == Leg::Rotate => Some(Move::Fly([0.0, if device == Device::Remote { -1.0 } else { 1.0 }])),
        wish => wish,
    };
    if starting && i.is_multiple_of(30) {
        match device {
            Device::Keyboard => out.keys_pressed = key::ENTER,
            Device::Touch => out.triggers[1] = 1.0,
            _ => out.pressed = button::A | button::CLICK,
        }
        return out;
    }
    if app.frame().taxi.on && wish.is_none() && !starting && app.frame().player.vel.length() < 8.0 && app.frame().taxi.gap.is_none_or(|g| g > 45.0) {
        // Keep it rolling.
        match device {
            Device::Keyboard => out.keys = key::W,
            Device::Pad => out.triggers[1] = 0.6,
            Device::Touch => (out.left, out.touching) = ([0.0, 0.6], 1),
            _ => {
                *thumb = [0.0, (thumb[1] + 0.05).min(0.7)];
                (out.touch, out.touching) = (*thumb, 1);
            }
        }
        return out;
    }
    if device == Device::Keyboard {
        out.keys = as_drawn(app);
        if let Some(Move::Power(p)) = wish {
            out.keys = if p > 0.0 { key::W } else { key::S };
        } else if leg == Leg::Rotate {
            out.keys = key::DOWN;
        }
        if leg == Leg::Away && f.player.vel.y > 2.0 && f.player.agl > 40.0 && f.player.surfaces.gear == 1.0 && i.is_multiple_of(60) {
            out.keys_pressed = key::G;
        }
        return out;
    }
    match wish {
        Some(Move::Fly([x, y])) if device == Device::Pad => out.left = [x, -y],
        // On the ground up the glass is go. In the air it is a stick, and down is back.
        Some(Move::Fly([x, y])) if device == Device::Touch => (out.left, out.touching) = ([x, if f.player.on_ground && leg != Leg::Rotate { y } else { -y }], 1),
        Some(Move::Fly([x, y])) => {
            *thumb = [(thumb[0] + 0.02 * x).clamp(-0.9, 0.9), (thumb[1] + 0.02 * y).clamp(-0.9, 0.9)];
            (out.touch, out.touching) = (*thumb, 1);
        }
        Some(Move::Power(p)) if device == Device::Remote => out.pressed = if i.is_multiple_of(30) { if p > 0.0 { button::UP } else { button::DOWN } } else { 0 },
        Some(Move::Power(p)) => out.triggers[usize::from(p > 0.0)] = 1.0,
        _ => *thumb = [0.0; 2],
    }
    if device == Device::Pad && leg == Leg::Away && f.player.vel.y > 2.0 && f.player.agl > 40.0 && f.player.surfaces.gear == 1.0 && i.is_multiple_of(60) {
        out.pressed = button::DOWN;
    }
    out
}

const HAD_THE_FIRST: &[u8] = b"begun yes";

#[test]
fn a_beginner_catches_somebody_up_and_is_told_how() {
    for device in DEVICES {
        let mut app = on(device, App::new(Box::new(LAND.clone()), HAD_THE_FIRST, false));
        app.start(Begin::Join);
        let (mut said, mut last, mut thumb, mut there) = (Vec::new(), String::new(), [0.0; 2], None);
        for i in 0..60 * 150 {
            app.advance(1.0 + f64::from(i) / 60.0, &behind_somebody(&app, device, &mut thumb, i));
            let now = app.caption().line.map(|l| l.text).unwrap_or_default();
            if now != last && !now.is_empty() {
                said.push(format!("{:.0} {now}", f64::from(i) / 60.0));
            }
            last = now;
            assert!(app.frame().player.alive, "{device:?} {said:?}");
            if there.is_none() && app.unsaved().is_some_and(|s| s.contains("joined 1")) {
                there = Some(i / 60);
            }
        }
        println!("{device:?} there after {there:?} s: {said:?}");
        assert!(there.is_some_and(|t| t < 120), "{device:?} {said:?}");
        assert!(said.len() < 12, "{device:?} says too much: {said:?}");
    }
}

#[test]
fn a_beginner_goes_from_the_ramp_to_his_side() {
    for device in DEVICES {
        let mut app = on(device, App::new(Box::new(LAND.clone()), HAD_THE_FIRST, false));
        app.fly_to(Go::Ramp, &DeviceInput::default());
        let (mut said, mut last, mut thumb, mut kept) = (Vec::new(), String::new(), [0.0; 2], String::new());
        for i in 0..60 * 600 {
            app.advance(1.0 + f64::from(i) / 60.0, &behind_somebody(&app, device, &mut thumb, i));
            let now = app.caption().line.map(|l| l.text).unwrap_or_default();
            if now != last && !now.is_empty() {
                said.push(format!("{:.0} {now}", f64::from(i) / 60.0));
            }
            last = now;
            kept = app.unsaved().unwrap_or(kept);
            if kept.contains("joined 1") {
                break;
            }
        }
        let f = app.frame();
        println!("{device:?}: {said:?}");
        assert!(kept.contains("taxied 1") && kept.contains("joined 1"), "{device:?} {:?} {:?} {said:?}", f.approach.leg, f.wing);
    }
}

/// Whoever says it is answered, and whoever says nothing is spoken for. Nobody is cleared with the wheels up.
#[test]
fn the_tower_clears_them_to_land_once_the_wheels_are_down() {
    for talks in [true, false] {
        let mut p = been(Who::Quick, Device::Keyboard);
        p.app.learn_to_land();
        let (mut said, mut own) = (Vec::<String>::new(), 0);
        while p.app.frame().approach.grade.is_none() {
            let mut input = p.decide();
            let (line, turn) = p.app.on_the_radio();
            if let Some(line) = line.map(|l| format!("{}: {}", l.who, l.text))
                && said.last() != Some(&line)
            {
                println!("{:5.0} {:?} {line}", p.time, p.app.frame().approach.leg);
                assert!(!line.ends_with("cleared to land.") || p.app.frame().player.surfaces.gear > 0.99);
                said.push(line);
            }
            if turn && talks {
                (input.keys_pressed, own) = (input.keys_pressed | key::T, own + 1);
            }
            p.time += 1.0 / 60.0;
            p.app.advance(p.time, &input);
            assert!(p.time < 400.0 && p.app.frame().player.alive);
        }
        assert!(said.iter().any(|l| l.starts_with("TOWER: Lodger One Two, runway three four, wind") && l.ends_with("cleared to land.")), "{said:?}");
        assert_eq!(said.last().unwrap(), "YOU: Runway three four, cleared to land, Lodger One Two.");
        assert!(!talks || own >= 2, "{own}");
    }
}
