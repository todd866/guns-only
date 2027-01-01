//! People who have never flown, played by rules: one who does as asked, clumsily; one who saws at the stick;
//! one who freezes; one who presses everything; one who never reads; and one who flies already. Each on every
//! device, over the real land, through the whole app. What this cannot show is in spec/teaching.md.

use guns_app::flight::Begin;
use guns_app::teach::play::{Deed, Seat};
use guns_app::teach::{Item, Move};
use guns_app::{App, Glass, Go, Page, Plain, Terrain, Told};
use guns_core::frame::{Leg, StartStep};
use guns_core::units::{to_deg, to_ft, to_kt};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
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
    dice: u32,
    left: Vec<(Deed, f64)>,
    lowest: f64,
    saved: String,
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
            dice: 7,
            left: Vec::new(),
            lowest: 1e9,
            saved: String::new(),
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
            (Device::Pad | Device::Remote, Some(Move::Fly([x, y]))) => i.left = [x, -y],
            // On glass, down is back.
            (Device::Touch, Some(Move::Fly([x, y]))) => (i.left, i.touching) = ([x, -y], 1),
            (Device::Pad | Device::Touch, Some(Move::Power(p))) => i.triggers[if p > 0.0 { 1 } else { 0 }] = 1.0,
            (Device::Pad | Device::Touch, Some(Move::Look(_))) => i.right = [1.0, 0.0],
            (Device::Remote, Some(Move::Power(p))) => {
                // The middle is tapped. Play/Pause is held for the brake, and tapped for a few knots.
                let on = p < 0.0 && !self.app.landing_lesson() || self.time.fract() < 0.1;
                self.pressed &= if p > 0.0 { button::CLICK } else { button::PLAY_PAUSE };
                i.pressed = click(on, if p > 0.0 { button::CLICK } else { button::PLAY_PAUSE }, &mut self.pressed);
                i.buttons = self.pressed;
            }
            _ => self.pressed = 0,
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
                    // Everything but Escape and H, which would stop the flight, and P, which says that they fly already.
                    let any = (1 << (dice % 20)) & !(key::P | key::H);
                    (i.keys_pressed, i.keys) = (any, i.keys | any);
                } else {
                    let mut bit = (1 << (dice % 16)) & !(button::MENU | button::Y | button::PLAY_PAUSE | button::OPTIONS);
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
        // With a front door it is over in the very picture that asks what comes next.
        assert!(self.app.page() == Page::Flying || self.app.page() == Page::Front && !self.app.first_flight());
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
        if std::env::var("TRACE").is_ok_and(|w| before.is_some_and(|b| w.contains(&format!("{b:?}").to_lowercase()))) && (self.time * 2.0).fract() < 1.0 / 30.0 {
            let j = &self.app.frame().player;
            println!("   {:.1} far {:.0} halo {:?} bank {:.0} climb {:.1} heading {:.0} lever {:.2} {:.0} kt {:.1} g agl {:.0} {:?}", self.time - 5.0, self.app.frame().others.first().map_or(0.0, |o| (o.pos - j.pos).length()), self.app.frame().others.first().map(|o| [o.pos.y - j.pos.y, to_deg(o.vel.elevation()), to_deg(o.att.heading_pitch_bank().2), to_deg(o.vel.heading()), to_kt(o.cas)].map(|v| v as i32)), to_deg(j.att.heading_pitch_bank().2), to_deg(j.vel.elevation()), to_deg(j.vel.heading()), j.throttle, to_kt(j.cas), j.g, to_ft(j.agl), self.app.caption().control);
        }
        if self.app.lesson() != before && self.app.lesson().is_some_and(|d| matches!(d, Deed::Round | Deed::Low | Deed::Over)) {
            let (j, halo) = (&self.app.frame().player, &self.app.frame().others[0]);
            let to = halo.pos - j.pos;
            println!("      {:?} {:?} {:?} at {:.0}: Halo {:.0} m off, {:.0} degrees from the nose", self.who, self.device, self.app.lesson(), self.time - 5.0, to.length(), to_deg(to.angle_to(j.vel)));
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
                "{} {t:.0}",
                format!("{s:?}").to_lowercase()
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

/// Everybody who does what is drawn has done all of it in well under three minutes, and most of it while still laughing.
#[test]
fn whoever_does_as_the_drawing_says_is_through_the_first_mission_soon() {
    for (who, most) in [(Who::Quick, 110.0), (Who::Willing, 150.0)] {
        for (p, took) in all(who) {
            assert!(took < most, "{who:?} {:?} {took}", p.device);
            // The four things that hands do come first and take no time.
            let hands = p.left.iter().filter(|(d, _)| matches!(d, Deed::Roll | Deed::Pull | Deed::Faster | Deed::Brake)).map(|(_, t)| *t).fold(0.0, f64::max);
            assert!(hands < 30.0, "{who:?} {:?} {hands}", p.device);
            assert!(p.app.known().begun && p.app.known().sat_in(Seat::Jet) && p.app.known().met(Item::Compass));
        }
    }
}

/// Whoever does something else is left to it. The jet stays theirs, nothing is said again and again, and what is still to
/// be tried waits in the corner until they feel like it.
#[test]
fn whoever_flies_about_is_left_alone_and_can_go_on_whenever_they_like() {
    for who in [Who::Sawing, Who::Masher, Who::Deaf, Who::Frozen] {
        for device in DEVICES {
            let mut p = Player::new(who, device);
            let (mut waited, mut said, mut last) = (0.0, 0, None);
            while p.time < 5.0 + 150.0 && p.app.first_flight() {
                p.picture();
                assert!(!p.app.caption().showing, "nobody else has the jet");
                waited += if p.app.tries().is_some_and(|t| t.waits()) { 1.0 / 60.0 } else { 0.0 };
                let line = p.app.caption().line;
                said += u32::from(line.is_some() && line != last);
                last = line;
            }
            let done = p.app.tries().map_or(7, |t| t.marks().iter().filter(|m| **m).count());
            println!("{who:?} on {device:?}: {done} done in {:.0} s, {waited:.0} s of it waiting, {said} lines", p.time - 5.0);
            assert!(said <= 5, "{said}");
            assert!(waited > 40.0 || !p.app.first_flight(), "{waited}");
            // And then they feel like it.
            p.who = Who::Quick;
            let from = p.time;
            while p.app.first_flight() {
                p.picture();
                assert!(p.time - from < 180.0, "{who:?} {device:?} {:?} {:?}", p.app.lesson(), p.app.caption());
            }
        }
    }
}

/// What has been done already is ticked, whatever was being asked for.
#[test]
fn anything_done_before_it_is_asked_for_is_ticked() {
    let mut p = Player::new(Who::Quick, Device::Keyboard);
    let hold = |p: &mut Player, keys: u32, seconds: f64| {
        for _ in 0..(seconds * 60.0) as u32 {
            p.time += 1.0 / 60.0;
            p.app.advance(p.time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        }
    };
    hold(&mut p, 0, 0.5);
    assert_eq!(p.app.lesson(), Some(Deed::Roll));
    hold(&mut p, key::DOWN, 2.0);
    hold(&mut p, key::W, 2.0);
    assert_eq!(p.app.lesson(), Some(Deed::Roll), "it is still the first that has not been done");
    hold(&mut p, key::LEFT, 0.8);
    assert_eq!(p.app.lesson(), Some(Deed::Brake), "pull and power are ticked");
}

/// One press brings the controls up over a flight that has stopped, and any press puts them away.
#[test]
fn the_controls_are_one_press_away() {
    for (device, keys, buttons, touch) in [(Device::Keyboard, key::TAB, 0, [0.0; 2]), (Device::Pad, 0, button::OPTIONS, [0.0; 2]), (Device::Touch, 0, button::A, [-0.80, 0.27])] {
        let mut p = Player::new(Who::Frozen, device);
        let still = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
        let press = DeviceInput { keys, keys_pressed: keys, buttons, pressed: buttons, touch, ..still };
        let step = |p: &mut Player, i: &DeviceInput| {
            p.time += 1.0 / 60.0;
            p.app.advance(p.time, i);
        };
        (0..30).for_each(|_| step(&mut p, &still));
        step(&mut p, &press);
        assert_eq!(p.app.page(), Page::Paused, "{device:?}");
        let at = p.app.frame().player.pos;
        (0..60).for_each(|_| step(&mut p, &still));
        assert_eq!(p.app.frame().player.pos, at, "it waits");
        step(&mut p, &press);
        assert_eq!(p.app.page(), Page::Flying, "{device:?}");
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
    assert!(p.app.first_flight() && p.app.lesson() == Some(Deed::Roll) && p.app.frame().player.agl > 300.0);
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
    // Whoever flies already leaves the lesson by the ring and the middle: the line is in settings now, behind IN THIS GAME.
    let way = p.app.way("skip");
    assert!(way.len() > 2 && way[0] == guns_app::Way::Down, "{way:?}");
    for step in way {
        press(&mut p, if step.is_choose() { button::A } else { step.button() });
    }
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

/// Beside the runway the ground falls away below it. Somebody who strays there still has his power: it went to idle, as if the jet
/// were nearly down, and these were lost.
#[test]
fn nobody_is_lost_over_the_low_ground_beside_the_runway() {
    for device in [Device::Keyboard, Device::Touch] {
        for lesson in [3, 4] {
            for start in [20.0, 45.0, 60.0, 85.0, 100.0] {
                let mut p = been(Who::Deaf, device);
                p.app = on(device, App::new(Box::new(LAND.clone()), format!("begun yes\nlandings {lesson}").as_bytes(), false));
                p.time = start;
                land(&mut p);
            }
        }
    }
}

#[test]
fn whoever_flies_already_says_so_in_one_press() {
    for (device, pressed, keys, touch) in [
        (Device::Keyboard, 0, key::P, [0.0; 2]),
        (Device::Pad, button::Y, 0, [0.0; 2]),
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
    // A remote has no button to spare: Play/Pause is the brake, which the first flight asks for. The way out of the lesson is
    // the ring and the middle: into settings, where the line is now.
    let mut p = Player::new(Who::Frozen, Device::Remote);
    let press = |b: u32| DeviceInput { device: Device::Remote as u32, pressed: b, buttons: b, ..Default::default() };
    let mut i = 0;
    let go = |p: &mut Player, b: u32, i: &mut usize| {
        assert!(p.app.first_flight());
        p.app.advance(5.0 + 0.4 * *i as f64, &press(b));
        p.app.advance(5.1 + 0.4 * *i as f64, &press(0));
        *i += 1;
    };
    go(&mut p, 0, &mut i);
    go(&mut p, button::PLAY_PAUSE, &mut i);
    go(&mut p, 0, &mut i);
    go(&mut p, button::MENU, &mut i);
    for step in p.app.way("skip") {
        go(&mut p, if step.is_choose() { button::CLICK } else { step.button() }, &mut i);
    }
    assert!(!p.app.first_flight() && p.app.page() == Page::Flying);
}

/// The keys that are lit on the drawing.
fn as_drawn(app: &App) -> u32 {
    match app.caption().control {
        Some(Move::Fly([x, y])) => {
            [(x > 0.3, key::RIGHT), (x < -0.3, key::LEFT), (y > 0.3, key::DOWN), (y < -0.3, key::UP)].iter().filter(|k| k.0).fold(0, |all, k| all | k.1)
        }
        Some(Move::Power(p)) => if p > 0.0 { key::W } else { key::S },
        Some(Move::Look(_)) => key::L,
        _ => 0,
    }
}

/// A slow picture after a quick one is ordinary on a busy machine. It once had everything asked for twice.
#[test]
fn uneven_pictures_ask_for_each_thing_once() {
    let mut app = App::new(Box::new(Plain), b"", false);
    let (mut time, mut asked) = (0.0, Vec::new());
    for i in 0..12_000 {
        time += if i % 2 == 0 { 0.004 } else { 0.05 };
        let keys = as_drawn(&app);
        app.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        if !app.first_flight() {
            break;
        }
        asked.extend(app.lesson().filter(|now| asked.last() != Some(now)));
    }
    assert!(!app.first_flight() && asked.len() >= 5, "{asked:?} at {time:.0} s, {:.0} m up", app.frame().player.agl);
    assert!((1..asked.len()).all(|i| !asked[..i].contains(&asked[i])), "{asked:?}");
}

/// On the web page a draft of the land comes under the first flight, and then all of it. Whenever they come the
/// lesson goes on from where it was, and is flown to its end.
#[test]
fn land_may_come_at_any_moment_of_the_first_flight() {
    for draft in [2.0, 8.0, 15.0, 25.0, 40.0, 55.0] {
        // By the time of the gorge there is at least a draft of it.
        let first: Box<dyn guns_app::Land> = if draft > 30.0 { Box::new(LAND.clone()) } else { Box::new(Plain) };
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
fn behind_somebody(app: &App, device: Device, i: u32) -> DeviceInput {
    let mut out = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let f = app.frame();
    let starting = !matches!(f.start.step, StartStep::None | StartStep::Running);
    let leg = f.approach.leg;
    // The display says what to hold for a take-off.
    let away = leg == Leg::LineUp && f.wing.since.is_some_and(|s| s > 16.0) || leg == Leg::Roll;
    let wish = match app.caption().control {
        _ if away => Some(Move::Power(1.0)),
        _ if leg == Leg::Rotate => Some(Move::Fly([0.0, 1.0])),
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
            _ => out.pressed = if i.is_multiple_of(90) { button::CLICK } else { 0 },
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
        Some(Move::Fly([x, y])) if matches!(device, Device::Pad | Device::Remote) => out.left = [x, -y],
        // On the ground up the glass is go. In the air it is a stick, and down is back.
        Some(Move::Fly([x, y])) if device == Device::Touch => (out.left, out.touching) = ([x, if f.player.on_ground && leg != Leg::Rotate { y } else { -y }], 1),
        Some(Move::Power(p)) if device == Device::Remote => {
            out.buttons = if p < 0.0 { button::PLAY_PAUSE } else if i % 30 < 6 { button::CLICK } else { 0 };
            out.pressed = if i.is_multiple_of(30) { out.buttons } else { 0 };
        }
        Some(Move::Power(p)) => out.triggers[usize::from(p > 0.0)] = 1.0,
        _ => {}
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
        let (mut said, mut last, mut there) = (Vec::new(), String::new(), None);
        for i in 0..60 * 150 {
            app.advance(1.0 + f64::from(i) / 60.0, &behind_somebody(&app, device, i));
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
        let (mut said, mut last, mut kept) = (Vec::new(), String::new(), String::new());
        for i in 0..60 * 600 {
            app.advance(1.0 + f64::from(i) / 60.0, &behind_somebody(&app, device, i));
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

/// Alaska, which comes when it is asked for.
static NORTH: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

impl Player {
    /// The country he is bound for comes, as the shell brings it, and time goes by with nothing touched.
    fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            if self.app.bound_for().is_some() {
                self.app.land_arrives(Box::new(NORTH.clone()));
            }
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &DeviceInput { device: self.device as u32, pads: 1, ..Default::default() });
        }
    }
    fn names(&self) -> Vec<String> {
        self.app.told().into_iter().map(|t| t.name).collect()
    }
    /// One press on whatever is lit, or a tap on it.
    fn press(&mut self) {
        let mut i = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        match self.device {
            Device::Keyboard => (i.keys, i.keys_pressed) = (key::ENTER, key::ENTER),
            Device::Pad => (i.buttons, i.pressed) = (button::A, button::A),
            Device::Remote => (i.buttons, i.pressed) = (button::CLICK, button::CLICK),
            _ => {
                let told = self.app.told();
                let lit = told.iter().find(|t| t.lit).expect("one is lit").name.clone();
                (i.pressed, i.touch) = (button::A, Told::middle(&told, &lit, self.app.wide()));
            }
        }
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &i);
        self.wait(3);
    }
    fn down(&mut self) {
        let mut i = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if self.device == Device::Keyboard { (i.keys, i.keys_pressed) = (key::DOWN, key::DOWN) } else { (i.buttons, i.pressed) = (button::DOWN, button::DOWN) }
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &i);
        self.wait(3);
    }
    /// A press on the way to a line, whichever device: down the page, or into the page behind it.
    fn step(&mut self, step: guns_app::Way) {
        if step.is_choose() { self.press(); } else { self.down(); }
    }
    /// The game is shut, and opened again over the land that was kept.
    fn comes_back(&mut self) {
        let saved = self.app.unsaved().expect("something is kept");
        let north = saved.contains("over alaska");
        let land: Box<dyn guns_app::Land> = if north { Box::new(NORTH.clone()) } else { Box::new(LAND.clone()) };
        self.app = on(self.device, App::new(land, saved.as_bytes(), false));
        self.app.open_front();
        self.saved = saved;
        self.wait(5);
    }
    fn line(&self) -> String {
        self.app.told().first().map_or(String::new(), |t| t.says.clone())
    }
}

/// Somebody new, from the first time the game is opened: the first flight, then what comes after it. The dogfight is one press from
/// every door; the day begins from the second line. Monday, the game shut in the middle of it and opened again, and Tuesday. From
/// the game being open to flying is never more than one press.
#[test]
fn from_the_first_launch_to_the_second_day() {
    /// A tap on a line of the door, for a finger.
    fn tap(p: &mut Player, device: Device, line: &str) {
        let told = p.app.told();
        let _ = &told;
        for touch in p.app.taps(line) {
            p.time += 1.0 / 60.0;
            p.app.advance(p.time, &DeviceInput { device: device as u32, pressed: button::A, touch, ..Default::default() });
        }
    }
    for device in DEVICES {
        let mut p = Player::new(Who::Willing, device);
        p.app.open_front();
        assert_eq!(p.app.page(), Page::Flying);
        assert!(p.app.dogfight().phase.is_on());
        p.wait(60);
        assert_eq!(p.app.dogfight().time, 0.0);
        p.app.pause();
        // The ring and the middle alone find the main menu.
        let way = p.app.way("end");
        for step in &way[..way.len() - 1] {
            assert!(!step.is_choose() || p.app.page() == Page::Paused, "a page of settings opens on the way");
            p.step(*step);
        }
        p.press();
        p.wait(5);
        // This first-flight return has no row for two on foot.
        let lines = ["dogfight", "drive", "rally", "else", "settings"];
        assert_eq!((p.app.page(), p.line().as_str(), p.names()),
            (Page::Front, "GUNS ONLY", lines.map(String::from).into()), "{device:?}");
        // One press, and it is a dogfight.
        p.press();
        assert!(p.app.page() == Page::Flying && p.app.run().is_none() && p.app.dogfight().phase.is_on(), "one press, and it is a dogfight: {device:?}");
        p.wait(60 * 10);
        // The next visit starts in the air again.
        p.comes_back();
        assert_eq!(p.app.page(), Page::Flying);
        assert!(p.app.dogfight().phase.is_on());
        p.app.pause();
        // The ring and the middle alone find the main menu.
        let way = p.app.way("end");
        for step in &way[..way.len() - 1] {
            assert!(!step.is_choose() || p.app.page() == Page::Paused, "a page of settings opens on the way");
            p.step(*step);
        }
        p.press();
        assert_eq!((p.app.page(), p.line().as_str()), (Page::Front, "GUNS ONLY"), "{device:?}");
        // The second line drives straight away.
        if device == Device::Touch {
            tap(&mut p, device, "drive");
        } else {
            p.down();
            p.press();
        }
        assert!(p.app.page() == Page::Flying, "{device:?}");
        p.wait(60 * 2);
        // Pause and return to the front door.
        p.app.pause();
        // The ring and the middle alone find the main menu.
        let way = p.app.way("end");
        for step in &way[..way.len() - 1] {
            assert!(!step.is_choose() || p.app.page() == Page::Paused, "a page of settings opens on the way");
            p.step(*step);
        }
        p.press();
        assert_eq!((p.app.page(), p.line().as_str()), (Page::Front, "GUNS ONLY"), "{device:?}");
    }
}

#[test]
fn releasing_shift_first_still_holds_the_nose_until_t_is_released() {
    let mut p = been(Who::Quick, Device::Keyboard);
    p.app.learn_to_land();
    while !p.app.on_the_radio().1 {
        let hands = p.decide();
        p.time += 1.0 / 60.0;
        p.app.advance(p.time, &hands);
        assert!(p.time < 200.0);
    }
    let mut app = p.app;
    let mut time = p.time;
    let mut fly = |app: &mut App, frames, keys, pressed| {
        for i in 0..frames {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput {
                device: Device::Keyboard as u32, keys, keys_pressed: if i == 0 { pressed } else { 0 }, ..Default::default()
            });
        }
    };
    fly(&mut app, 1, key::SHIFT | key::T, key::T);
    fly(&mut app, 10, 0, 0);
    assert!(app.padlocked());
    fly(&mut app, 3, key::SHIFT | key::T, key::T);
    fly(&mut app, 35, key::T, 0);
    assert!(!app.padlocked());
    fly(&mut app, 1, 0, 0);
    assert!(app.padlocked());
    assert!(app.on_the_radio().1, "the lock chord must not answer the tower");
    fly(&mut app, 1, key::T, key::T);
    assert!(app.padlocked(), "plain T must stay on the radio");
}
