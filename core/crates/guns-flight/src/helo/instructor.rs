//! An instructor's hand on whichever controls the player does not have, and the hand of anybody else who is said to be
//! flying. It moves the same sticks a pilot does, no faster than an arm does, and what it does is all there is: the aircraft
//! is flown by its own law. It knows where it has to be and which way the nose has to point, and finds the rest as a pilot
//! does, by seeing what is needed and keeping hold of it.

use super::{Helo, Sticks};
use guns_core::math::{G0, approach, atan, lag, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, V3};

/// Which controls somebody has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holding {
    pub cyclic: bool,
    pub lever: bool,
    pub pedals: bool,
}

impl Holding {
    pub const ALL: Holding = Holding { cyclic: true, lever: true, pedals: true };
    pub const NONE: Holding = Holding { cyclic: false, lever: false, pedals: false };

    /// The other controls.
    pub fn rest(self) -> Holding {
        Holding { cyclic: !self.cyclic, lever: !self.lever, pedals: !self.pedals }
    }
    pub fn any(self) -> bool {
        self.cyclic || self.lever || self.pedals
    }
}

/// Where the aircraft has to be: over a place, going as fast as that place goes, with the nose one way, and at a height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// Level with the aircraft.
    pub place: V3,
    /// How the place moves over the ground.
    pub velocity: V3,
    pub heading: f64,
    /// Or on the ground, with the lever right down.
    pub down: bool,
}

/// How fast an arm moves each control: lever, cyclic fore and aft, cyclic across, pedals, a share of its travel a second.
const ARM: [f64; 4] = [0.35, 2.5, 2.5, 2.0];

/// How hard a hand is on the controls. It looks at the place and asks for a speed toward it, leans for that speed, and holds
/// the lean it has asked for. The lean it holds itself is what has turned out to be needed, and is kept hold of at `keep`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// A metre a second to gain for every so many metres to go, and the most at a time.
    pub place: f64,
    pub fastest: f64,
    /// The lean asked for each metre a second still to be gained, m/s2, and the most.
    pub lean: f64,
    pub most: f64,
    /// How hard the cyclic answers the lean that is missing and the turning, fore and aft and across; the pedals, the nose off
    /// its heading and the turning; the lever, the climb missing.
    pub fore: f64,
    pub pitching: f64,
    pub side: f64,
    pub rolling: f64,
    pub turn: f64,
    pub turning: f64,
    pub climb: f64,
    /// Lever, cyclic fore and aft, cyclic across, pedals.
    pub keep: [f64; 4],
}

impl Default for Feel {
    fn default() -> Feel {
        Feel { place: 0.65, fastest: 8.0, lean: 2.2, most: 2.5, fore: 3.0, pitching: 0.7, side: 1.3, rolling: 0.1, turn: 1.5, turning: 1.2, climb: 0.045, keep: [0.02, 0.35, 0.22, 0.2] }
    }
}

impl Feel {
    /// An instructor's hand, which sees everything as it happens.
    pub const INSTRUCTOR: Feel = Feel { place: 0.65, fastest: 8.0, lean: 2.2, most: 2.5, fore: 3.0, pitching: 0.7, side: 1.3, rolling: 0.1, turn: 1.5, turning: 1.2, climb: 0.045, keep: [0.02, 0.35, 0.22, 0.2] };
    /// The same hand with a long way to go: it closes at twenty-four metres a second and leans as hard as a passenger likes.
    pub const GOING: Feel = Feel { fastest: 24.0, most: 4.0, ..Feel::INSTRUCTOR };
}

/// At the hover the mast's lean leaves the nose up, and the tail rotor's push leaves the left wheel low, radians.
const NOSE: f64 = 4.0;
const BANK: f64 = -2.5;

/// What there is to see of the aircraft. A hand works from this, so that it can be given it a quarter of a second late.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub pos: V3,
    pub vel: V3,
    /// Radians, and radians a second.
    pub heading: f64,
    pub pitch: f64,
    pub bank: f64,
    pub rates: V3,
    pub on_ground: bool,
    pub servos: Sticks,
}

impl Sight {
    pub fn of(helo: &Helo) -> Sight {
        let (heading, pitch, bank) = helo.att.heading_pitch_bank();
        Sight { pos: helo.pos, vel: helo.vel, heading, pitch, bank, rates: helo.rates, on_ground: helo.on_ground(), servos: helo.servos }
    }
}

impl Sight {
    /// The same, `seconds` on, if nothing changes: where its own way of going takes it. Whoever sees late knows that the
    /// aircraft has gone on since, and allows for it.
    pub fn ahead(self, seconds: f64) -> Sight {
        Sight { pos: self.pos + self.vel * seconds, pitch: self.pitch + self.rates.y * seconds, bank: self.bank + self.rates.x * seconds, heading: self.heading + self.rates.z * seconds, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// What has turned out to be needed: lever, cyclic fore and aft and across, pedals.
    found: [f64; 4],
    /// Where the controls were left.
    sticks: Sticks,
    feel: Feel,
}

impl Hand {
    /// From wherever the controls are, with what every pilot knows to begin with: a bit of left pedal, the stick a little left.
    pub fn at(aircraft: &Sight) -> Hand {
        Hand::with(aircraft, Feel::default())
    }

    /// The same, with a hand of another weight.
    pub fn with(aircraft: &Sight, feel: Feel) -> Hand {
        let s = aircraft.servos;
        let known = [s.collective, -0.05, -0.15, -0.6];
        Hand { found: std::array::from_fn(|i| if aircraft.on_ground { known[i] } else { [s.collective, s.pitch, s.roll, s.yaw][i] }), sticks: s, feel }
    }

    /// Where each control should go, -1..1 and the lever 0..1, as this hand would have it, and keeping hold of what has been
    /// needed. For controls that go where they are told at their own pace, such as keys: nothing here waits for an arm.
    pub fn wants(&mut self, aircraft: &Sight, aim: &Aim, holding: Holding) -> [f64; 4] {
        self.work(aircraft, aim, holding)
    }

    /// The controls as this hand would have them. `theirs` are where the player has the controls they are holding, in the same
    /// order as [`ARM`]. No faster than an arm moves, from where the controls are.
    pub fn sticks(&mut self, aircraft: &Sight, aim: &Aim, holding: Holding, theirs: [f64; 4]) -> Sticks {
        let want = self.work(aircraft, aim, holding);
        for (i, mine) in [holding.lever, holding.cyclic, holding.cyclic, holding.pedals].into_iter().enumerate() {
            self.sticks = match i {
                0 => Sticks { collective: approach(self.sticks.collective, want[0], ARM[0] * DT).clamp(0.0, 1.0), ..self.sticks },
                1 => Sticks { pitch: approach(self.sticks.pitch, want[1].clamp(-1.0, 1.0), ARM[1] * DT), ..self.sticks },
                2 => Sticks { roll: approach(self.sticks.roll, want[2].clamp(-1.0, 1.0), ARM[2] * DT), ..self.sticks },
                _ => Sticks { yaw: approach(self.sticks.yaw, want[3].clamp(-1.0, 1.0), ARM[3] * DT), ..self.sticks },
            };
            // Whoever else has it has it.
            if !mine {
                self.sticks = match i {
                    0 => Sticks { collective: theirs[0], ..self.sticks },
                    1 => Sticks { pitch: theirs[1], ..self.sticks },
                    2 => Sticks { roll: theirs[2], ..self.sticks },
                    _ => Sticks { yaw: theirs[3], ..self.sticks },
                };
            }
        }
        self.sticks.brakes = 0.0;
        self.sticks
    }

    /// Look at the place, ask for a speed toward it, lean for the speed, and keep hold of what has been needed.
    fn work(&mut self, aircraft: &Sight, aim: &Aim, holding: Holding) -> [f64; 4] {
        let heading = aircraft.heading;
        let nose = V3::from_heading(heading, 0.0);
        let side = V3::UP.cross(nose);
        let (f, r) = (self.feel, aircraft.rates);
        // Look at the place, ask for a speed toward it, and lean for the speed.
        let gone = (aim.place - aircraft.pos).flat();
        let toward = (gone * f.place).clamp_length(f.fastest) + (aim.velocity - aircraft.vel).flat();
        let lean = (toward * f.lean).clamp_length(f.most);
        let (pitch, bank) = (aircraft.pitch, aircraft.bank);
        let miss = [
            (0.5 * (aim.place.y - aircraft.pos.y)).clamp(-1.6, 2.5) - aircraft.vel.y,
            deg(NOSE) - atan(lean.dot(nose) / G0) - pitch,
            deg(BANK) + atan(lean.dot(side) / G0) - bank,
            wrap_pi(aim.heading - heading),
        ];
        let mut want = [
            self.found[0] + f.climb * miss[0],
            self.found[1] + f.fore * miss[1] - f.pitching * r.y,
            self.found[2] + f.side * miss[2] - f.rolling * r.x,
            self.found[3] + f.turn * miss[3] - f.turning * r.z,
        ];
        let has = [holding.lever, holding.cyclic, holding.cyclic, holding.pedals];
        if aircraft.on_ground {
            // On the wheels the ground decides the attitude, and leaning on the stick there is how helicopters are rolled over.
            for (found, want) in self.found[1..].iter_mut().zip(&mut want[1..]) {
                *found *= 1.0 - lag(DT, 1.5);
                *want = *found;
            }
            if aim.down {
                self.found[0] = (self.found[0] - 0.45 * DT).max(0.0);
                want[0] = self.found[0];
            } else if has[0] {
                // Lifting off from the ground when the instructor has the lever: bring collective up smoothly.
                self.found[0] = (self.found[0] + 0.25 * miss[0].clamp(-1.0, 1.0) * DT).clamp(0.0, 1.0);
                want[0] = (self.found[0] + f.climb * miss[0]).clamp(0.0, 1.0);
            }
        } else {
            // Keep hold of what is needed, so that less and less is left to correct: only for the controls in this hand.
            for i in 0..4 {
                if has[i] {
                    self.found[i] = (self.found[i] + self.feel.keep[i] * miss[i].clamp(-1.0, 1.0) * DT).clamp(if i == 0 { 0.0 } else { -1.0 }, 1.0);
                }
            }
        }
        want
    }

    /// With a hand of another weight from now on: quicker and firmer when there is a long way to go.
    pub fn reweight(&mut self, feel: Feel) {
        self.feel = feel;
    }

    /// What has turned out to be needed, in the order of [`ARM`]: where the controls would be with nothing to correct.
    pub fn needed(&self) -> [f64; 4] {
        self.found
    }
}
