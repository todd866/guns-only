//! People who have never flown, played by rules: one who does as asked, clumsily; one who saws at the stick;
//! one who freezes; one who presses everything; one who never reads; and one who flies already. Each on every
//! device, over the real land, through the whole app. What this cannot show is in spec/teaching.md.

use guns_app::teach::{Item, Move, Skill};
use guns_app::{App, Page};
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

struct Player {
    app: App,
    who: Who,
    device: Device,
    time: f64,
    /// What they decided last, and when.
    plan: Option<Move>,
    decided: f64,
    pressed: u32,
    thumb: [f32; 2],
    dice: u32,
    left: Vec<(Skill, f64)>,
    lowest: f64,
}

impl Player {
    fn new(who: Who, device: Device) -> Player {
        let app = App::new(Box::new(LAND.clone()), b"", false);
        Player {
            app,
            who,
            device,
            time: 5.0,
            plan: None,
            decided: 0.0,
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
                for (on, k) in [
                    (x > 0.3, key::RIGHT),
                    (x < -0.3, key::LEFT),
                    (y > 0.3, key::DOWN),
                    (y < -0.3, key::UP),
                ] {
                    i.keys |= if on { k } else { 0 };
                }
            }
            (Device::Keyboard, Some(Move::Power(_))) => i.keys = key::W,
            (Device::Keyboard, Some(Move::Look(_))) => i.keys = key::L,
            (Device::Pad, Some(Move::Fly([x, y]))) => i.left = [x, -y],
            // On glass, up is up.
            (Device::Touch, Some(Move::Fly([x, y]))) => (i.left, i.touching) = ([x, y], 1),
            (Device::Pad | Device::Touch, Some(Move::Power(_))) => i.triggers[1] = 1.0,
            (Device::Pad | Device::Touch, Some(Move::Look(_))) => i.right = [1.0, 0.0],
            (Device::Remote, Some(Move::Fly([x, y]))) => {
                // A stroke across the pad, then lift and begin again.
                i.touching = 1;
                self.thumb = [self.thumb[0] + 0.012 * x, self.thumb[1] + 0.012 * y];
                if self.thumb.iter().any(|t| t.abs() > 0.8) {
                    (self.thumb, i.touching) = ([0.0; 2], 0);
                }
                i.touch = self.thumb;
            }
            (Device::Remote, Some(Move::Power(_))) => {
                let on = (self.time * 1.0).fract() < 0.1;
                i.pressed = click(on, button::UP, &mut self.pressed);
                i.buttons = self.pressed;
            }
            _ => self.thumb = [0.0; 2],
        }
        i
    }

    fn decide(&mut self) -> DeviceInput {
        let caption = self.app.caption();
        let since = self.time - self.decided;
        match self.who {
            Who::Frozen => self.hands(if self.time < 6.0 {
                Some(Move::Fly([0.4, 0.0]))
            } else {
                None
            }),
            Who::Quick => self.hands(caption.control.filter(|_| !caption.showing)),
            Who::Willing => {
                // Half a second to see it, a second and a half of too much, a second to look what happened.
                if since > 3.0 {
                    self.plan = caption.control.filter(|_| !caption.showing);
                    self.decided = self.time;
                }
                let plan = self.plan.filter(|_| (0.5..2.0).contains(&since));
                self.hands(plan.map(|m| {
                    if let Move::Fly([x, y]) = m {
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
                    // Everything but Escape, which would stop the test.
                    (i.keys_pressed, i.keys) = (1 << (dice % 20), i.keys | 1 << (dice % 20));
                } else {
                    let bit = (1 << (dice % 16)) & !(button::MENU);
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
        let jet = &self.app.frame().player;
        self.lowest = self.lowest.min(jet.agl);
        assert!(
            jet.alive,
            "{:?} on {:?} hit the ground after {:.0} s",
            self.who,
            self.device,
            self.time - 5.0
        );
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
            Skill::Lean,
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
            assert!(took < 600.0, "{who:?} {took}");
        }
    }
}

/// Somebody who plays with everything, all through the first flight: the jet always comes back to them.
#[test]
fn letting_go_is_always_safe() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut p = Player::new(Who::Deaf, device);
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
                    "{device:?} bank {:.0} climb {:.0}",
                    to_deg(bank),
                    to_deg(jet.vel.elevation())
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
