//! A person with no help at all: sees things a fifth of a second late, moves the sticks no faster than an
//! arm does, and shakes a little.

use crate::*;
use guns_core::math::{G0, atan, wrap_pi};
use guns_core::units::deg;
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Sight {
    pos: V3,
    vel: V3,
    att: (f64, f64, f64),
    rates: V3,
}

pub struct Person {
    seen: VecDeque<Sight>,
    sticks: Sticks,
    trim: [f64; 4],
    random: Rng,
    wobble: [f64; 4],
}

/// Where to be, and how fast to be going, there and downward.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub place: V3,
    pub velocity: V3,
    pub heading: f64,
    /// Get the lever down: it is on the ground.
    pub down: bool,
}

const LATE: usize = 24;

impl Person {
    pub fn new(helo: &Helo) -> Person {
        let s = helo.servos;
        // The first guess is what every pilot knows: a bit of left pedal, stick a little left of the middle.
        Person { seen: VecDeque::new(), sticks: s, trim: [s.collective, -0.05, -0.15, -0.6], random: Rng::stream(11, "hand", 0), wobble: [0.0; 4] }
    }

    pub fn fly(&mut self, helo: &Helo, aim: &Aim) -> Sticks {
        self.seen.push_back(Sight { pos: helo.pos, vel: helo.vel, att: helo.att.heading_pitch_bank(), rates: helo.rates });
        if self.seen.len() > LATE {
            self.seen.pop_front();
        }
        let now = self.seen[0];
        let (heading, pitch, bank) = now.att;
        let nose = V3::from_heading(heading, 0.0);
        let side = V3::UP.cross(nose);
        // Look at the place, ask for a speed toward it, lean for the speed.
        let toward = (aim.velocity + ((aim.place - now.pos).flat() * 0.30).clamp_length(8.0) - now.vel).flat();
        let lean = (toward * 0.50).clamp_length(1.6);
        let want_pitch = deg(4.0) - atan(lean.dot(nose) / G0);
        let want_bank = deg(-2.5) + atan(lean.dot(side) / G0);
        let climb = aim.velocity.y + (0.5 * (aim.place.y - now.pos.y)).clamp(-1.6, 2.5);
        let error = [climb - now.vel.y, want_pitch - pitch, want_bank - bank, wrap_pi(aim.heading - heading)];
        let ease = [0.02, 0.35, 0.22, 0.12];
        if !helo.on_ground() {
            for i in 0..4 {
                self.trim[i] = (self.trim[i] + ease[i] * error[i].clamp(-1.0, 1.0) * DT).clamp(-1.0, 1.0);
            }
        }
        for w in &mut self.wobble {
            *w += (self.random.signed() * 0.05 - *w) * 0.05;
        }
        let r = now.rates;
        let want = [
            self.trim[0] + 0.045 * error[0],
            self.trim[1] + 1.5 * error[1] - 1.25 * r.y,
            self.trim[2] + 0.55 * error[2] - 0.22 * r.x,
            self.trim[3] + 0.9 * error[3] - 0.9 * r.z,
        ];
        let s = &mut self.sticks;
        for (i, stick) in [&mut s.collective, &mut s.pitch, &mut s.roll, &mut s.yaw].into_iter().enumerate() {
            let to = want[i] + self.wobble[i];
            *stick = guns_core::math::approach(*stick, to, [0.35, 2.5, 2.5, 2.0][i] * DT).clamp(if i == 0 { 0.0 } else { -1.0 }, 1.0);
        }
        if aim.down && helo.on_ground() {
            self.trim[0] = (self.trim[0] - 0.45 * DT).max(0.0);
            s.collective = self.trim[0];
            s.pitch *= 1.0 - DT;
        }
        // Put it through the hands with help switched off, as a player's sticks would go.
        *s
    }

    pub fn step(&mut self, helo: &mut Helo, hands: &mut Hands, aim: &Aim, wind: V3, below: &dyn Below) {
        let s = self.fly(helo, aim);
        let ask = Ask { help: Help::None, lever: s.collective, pitch: s.pitch, roll: s.roll, yaw: s.yaw, ..Default::default() };
        let sticks = hands.sticks(&ask, helo, below);
        helo.step(&sticks, |_| wind, below, None);
    }
}

#[test]
fn a_person_can_hover_it_with_no_help() {
    let mut helo = Helo::new(start(16_638.0, 12.0, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut person = Person::new(&helo);
    let mut hands = Hands::default();
    let mut gusts = Gusts::new(v3(3.0, 0.0, 2.0), 1.0);
    let aim = Aim { place: v3(0.0, 12.0, 0.0), velocity: V3::ZERO, heading: 0.0, down: false };
    let (mut far, mut lean) = (0.0f64, 0.0f64);
    for i in 0..ticks(80.0) {
        person.step(&mut helo, &mut hands, &aim, gusts.blow(), &plain);
        trace(&helo, i as f64 * DT);
        assert!(helo.broken.is_none(), "{:?} at {:.0} s", helo.broken, i as f64 * DT);
        if i > ticks(25.0) {
            far = far.max((helo.pos - aim.place).length());
            lean = lean.max(helo.att.heading_pitch_bank().2.abs());
        }
    }
    println!("by hand: within {far:.1} m");
    assert!(far < 5.0 && lean < deg(12.0), "wandered {far:.1} m");
}

#[test]
fn left_alone_with_no_help_it_does_not_stay() {
    let mut helo = Helo::new(start(16_638.0, 60.0, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    (0..ticks(15.0)).for_each(|_| {
        let s = hands.sticks(&Ask::default(), &helo, &plain);
        helo.step(&s, |_| V3::ZERO, &plain, None);
    });
    let held = helo.servos;
    let mut lean = 0.0f64;
    for _ in 0..ticks(12.0) {
        helo.step(&held, |_| v3(0.4, 0.0, 0.0), &plain, None);
        let (_, p, b) = helo.att.heading_pitch_bank();
        lean = lean.max(p.abs()).max(b.abs());
    }
    assert!(lean > deg(8.0), "a real one falls away within seconds; this leaned {:.1} degrees", lean / deg(1.0));
}
