//! Hover practice on a controller or on keys: the real aircraft, and nothing done for the player that the instructor does not
//! say he is doing. One control at a time, with the instructor on the rest; then all four, with the stabilisation on; then on a
//! controller, with it off. It can be crashed, and a crash begins the same lesson again.

use super::hover::{FACING, HALF, PLACE};
use super::voice::Voice;
use super::Outcome;
use crate::helo::HeloFlight;
use crate::land::Land;
use guns_core::math::wrap_pi;
use guns_core::units::{FT, deg, to_deg};
use guns_core::{DT, Device, V3, v3};
use guns_flight::helo::{self, Aim, Hand, Help, Holding, Sight, STANDS};

/// How high to hover: ten feet.
pub const HIGH: f64 = 10.0 * FT;
/// The lessons, in order.
pub const LEVER: usize = 0;
pub const PEDALS: usize = 1;
pub const CYCLIC: usize = 2;
pub const ALL: usize = 3;
/// With the stabilisation off, on a controller: keys keep it on and leave this out.
pub const BARE: usize = 4;
/// After them, land whenever.
pub const DOWN: usize = 5;

/// Seconds that hold to what a lesson asks before it is passed.
const HELD: f64 = 2.0;
/// And at the height the lever lesson asks for.
const STEADY: f64 = 4.0;
/// The nose is turned this far each way in the lesson on the pedals, and held within this much.
const TURN: f64 = 30.0;
const NEAR: f64 = 8.0;
/// Seconds over the square that pass the two lessons with everything.
const WANTED: [f64; 2] = [45.0, 30.0];
/// Nobody is kept at a lesson for longer than this.
const LONG: f64 = 150.0;
/// The instructor takes the aircraft back in the cyclic lesson if it drifts this far off the path or leans this far over.
const SOONER: [f64; 2] = [6.0, 20.0];

/// What has to be managed in a lesson.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    Nothing,
    /// Up to ten feet, and kept there.
    Height,
    /// The nose this far round from where it began, radians.
    Nose(f64),
    /// Over a place, and stopped.
    Over(V3),
}

pub struct Practice {
    /// Which lesson: see the constants above.
    pub lesson: usize,
    pub voice: Voice,
    pub outcome: Option<Outcome>,
    /// Seconds over the square in the lessons with everything.
    pub inside: f64,
    /// In the lessons that go and come back: coming back.
    back: bool,
    wanted: Wanted,
    /// Seconds it has held to that, seconds in the lesson, and what has been said once.
    held: f64,
    pub t: f64,
    said: u32,
    hand: Option<Hand>,
    /// The instructor has the aircraft, and for how long.
    mine: Option<f64>,
    /// How far it is from the middle of the square, ahead and right.
    pub off: [f64; 2],
    crashes: u32,
    counted: bool,
    /// It is flown on keys, which keep the stabilisation on.
    pub keys: bool,
}

/// The square's middle, ten feet up.
fn middle(ground: f64) -> V3 {
    v3(PLACE[0], ground + STANDS + HIGH, PLACE[1])
}

impl Practice {
    pub fn new(lesson: usize) -> Practice {
        let mut out = Practice {
            lesson,
            voice: Voice::default(),
            outcome: None,
            inside: 0.0,
            back: false,
            wanted: Wanted::Nothing,
            held: 0.0,
            t: 0.0,
            said: 0,
            hand: None,
            mine: None,
            off: [0.0; 2],
            crashes: 0,
            counted: false,
            keys: false,
        };
        out.begin(lesson.min(DOWN));
        out
    }

    /// The same, on keys, which keep the stabilisation on and so leave out the last lesson.
    pub fn on_keys(lesson: usize, keys: bool) -> Practice {
        Practice { keys, ..Practice::new(lesson) }
    }

    fn once(&mut self, bit: u32, moment: &str) {
        if self.said & (1 << bit) == 0 {
            self.said |= 1 << bit;
            self.voice.say(moment, &[]);
        }
    }

    /// A lesson begins wherever the aircraft is, and the instructor says what he has.
    fn begin(&mut self, lesson: usize) {
        (self.lesson, self.t, self.held, self.back, self.wanted, self.said, self.mine, self.hand) = (lesson, 0.0, 0.0, false, Wanted::Nothing, 0, None, None);
        if lesson != DOWN {
            self.inside = 0.0;
        }
        self.voice.say(["practice.lever", "practice.pedals", "practice.cyclic", "practice.all", "practice.off", "practice.passed"][lesson], &[]);
    }

    /// The controls the player has.
    pub fn holding(&self) -> Holding {
        if self.mine.is_some() {
            return Holding::NONE;
        }
        match self.lesson {
            LEVER => Holding { lever: true, ..Holding::NONE },
            PEDALS if self.wanted == Wanted::Nothing => Holding::NONE,
            PEDALS => Holding { pedals: true, ..Holding::NONE },
            CYCLIC if self.wanted == Wanted::Nothing => Holding::NONE,
            CYCLIC => Holding { cyclic: true, ..Holding::NONE },
            _ => Holding::ALL,
        }
    }

    /// Whether the aircraft's stabilisation is on: it is for every lesson but the last, and on keys always.
    pub fn steadied(&self) -> bool {
        self.lesson != BARE
    }

    /// What the instructor has, for the glass.
    pub fn instructor(&self) -> Option<&'static str> {
        if self.mine.is_some() {
            return Some("I HAVE IT");
        }
        Some(match self.lesson {
            LEVER => "I HAVE THE CYCLIC AND THE PEDALS",
            PEDALS => "I HAVE THE CYCLIC AND THE LEVER",
            CYCLIC => "I HAVE THE LEVER AND THE PEDALS",
            _ => return None,
        })
    }

    /// The one thing to do next, in the words of whatever is in the player's hands.
    pub fn asks(&self, device: Device) -> Option<(&'static str, bool)> {
        let per = |pad: &'static str, keys: &'static str, thumb: &'static str| match device {
            Device::Pad => pad,
            Device::Remote | Device::Touch => thumb,
            _ => keys,
        };
        Some(match self.lesson {
            LEVER => (per("RIGHT STICK UP, A LITTLE AT A TIME", "HOLD W, A LITTLE AT A TIME", "THE LESSON WANTS A CONTROLLER OR KEYS"), true),
            PEDALS if self.wanted == Wanted::Nothing => (per("GOING UP TO TEN FEET", "GOING UP TO TEN FEET", ""), false),
            PEDALS if !self.back => (per("RIGHT STICK LEFT: TURN LEFT THIRTY DEGREES", "HOLD A: TURN LEFT THIRTY DEGREES", ""), false),
            PEDALS => (per("RIGHT STICK RIGHT: THIRTY DEGREES THE OTHER WAY", "HOLD D: THIRTY DEGREES THE OTHER WAY", ""), false),
            CYCLIC if self.wanted == Wanted::Nothing => (per("GOING UP TO TEN FEET", "GOING UP TO TEN FEET", ""), false),
            CYCLIC if !self.back => (per("LEFT STICK RIGHT: ONE SQUARE OVER, AND STOP", "RIGHT ARROW: ONE SQUARE OVER, AND STOP", ""), false),
            CYCLIC => (per("LEFT STICK LEFT: BACK OVER THE SQUARE, AND STOP", "LEFT ARROW: BACK OVER THE SQUARE, AND STOP", ""), false),
            ALL | BARE if self.wanted == Wanted::Nothing => (per("RAISE IT, AND HOLD IT OVER THE SQUARE", "HOLD W TO RAISE IT, AND HOLD IT OVER THE SQUARE", ""), true),
            _ => return None,
        })
    }

    /// Seconds that have to be spent over the square in this lesson.
    pub fn wanted(&self) -> Option<f64> {
        match self.lesson {
            ALL => Some(WANTED[0]),
            BARE => Some(WANTED[1]),
            _ => None,
        }
    }

    fn passed(&mut self) {
        let next = match self.lesson {
            ALL if self.keys => DOWN,
            ALL => BARE,
            BARE | DOWN => DOWN,
            lesson => lesson + 1,
        };
        self.begin(next);
    }

    /// One tick. `player` is where the player has the controls that are theirs.
    pub fn step(&mut self, player: &helo::Ask, flight: &mut HeloFlight, land: &dyn Land) {
        self.t += DT;
        let place = middle(land.height(PLACE[0], PLACE[1]));
        let theirs = self.holding();
        // What the instructor holds is worked out from the aircraft, and is where the controls are: past the trim, if there is one.
        let mark = flight.trim();
        let sight = Sight::of(&flight.helo);
        let hand = self.hand.get_or_insert_with(|| Hand::at(&sight));
        let aim = Aim { place, velocity: V3::ZERO, heading: deg(FACING), down: false };
        let theirs_at = [player.lever, player.pitch + mark[0], player.roll + mark[1], player.yaw + mark[2]];
        let held = hand.sticks(&sight, &aim, theirs.rest(), theirs_at);
        let ask = helo::Ask {
            help: if self.steadied() { Help::Steady } else { Help::None },
            lever: held.collective,
            pitch: held.pitch - mark[0],
            roll: held.roll - mark[1],
            yaw: held.yaw - mark[2],
            brakes: if theirs.lever { player.brakes } else { 0.0 },
            trim: player.trim && theirs == Holding::ALL,
            ..Default::default()
        };
        let grounded = flight.helo.on_ground();
        flight.step(&crate::helo::Ask::Sticks(ask, -1.0), land);
        self.voice.step(DT);
        let h = &flight.helo;
        let (heading, pitch, bank) = h.att.heading_pitch_bank();
        let facing = V3::from_heading(deg(FACING), 0.0);
        let right = V3::UP.cross(facing);
        self.off = [(h.pos - place).flat().dot(facing), (h.pos - place).flat().dot(right)];
        let over = if self.lesson == CYCLIC {
            // Distance from the path between the two squares, going out and coming back.
            let span = (square(place, right) - place).flat();
            let len2 = span.x * span.x + span.z * span.z;
            let s = if len2 > 1e-6 { ((h.pos - place).flat().dot(span) / len2).clamp(0.0, 1.0) } else { 0.0 };
            (h.pos - (place + span * s)).flat().length()
        } else {
            (h.pos - place).flat().length()
        };
        let feet = h.height / FT;
        if h.broken.is_some() {
            if !self.counted {
                self.crashes += 1;
                self.counted = true;
            }
            return;
        }
        // In the cyclic-only lesson, too far off the path or leaned too far over: the instructor takes it until it is back over
        // the square and still. Once the player has all four controls ("Your aircraft") nobody pulls them back.
        let [far, lean] = SOONER;
        if self.mine.is_none() && self.lesson == CYCLIC && (over > far || to_deg(pitch.abs().max(bank.abs())) > lean) {
            self.mine = Some(0.0);
            self.held = 0.0;
            self.hand = None;
            self.voice.say("practice.mine", &[]);
        }
        if let Some(still) = &mut self.mine {
            *still += DT;
            if *still > 1.0 && (h.pos - place).flat().length() < 1.5 && h.vel.flat().length() < 0.5 && (h.pos.y - place.y).abs() < 1.0 {
                self.mine = None;
                self.voice.say("practice.yours", &[]);
                if self.lesson == CYCLIC {
                    self.wanted = Wanted::Over(if self.back { place } else { square(place, right) });
                }
            }
            return;
        }
        let airborne = !grounded && (5.0..25.0).contains(&feet);
        match self.lesson {
            LEVER => {
                if feet > 25.0 {
                    self.once(2, "practice.high");
                } else if feet < 15.0 {
                    self.said &= !(1 << 2);
                }
                if grounded {
                    if self.t > 3.0 {
                        self.once(3, "practice.again");
                    }
                    if self.t > 30.0 {
                        self.once(4, "practice.lever.hint");
                    }
                } else {
                    self.said &= !(1 << 3);
                    self.held = if (7.0..13.0).contains(&feet) { self.held + DT } else { 0.0 };
                    if self.held >= STEADY {
                        self.voice.say("practice.lever.done", &[]);
                        self.passed();
                    }
                }
            }
            PEDALS => {
                if self.wanted == Wanted::Nothing && airborne {
                    self.wanted = Wanted::Nose(-deg(TURN));
                    self.voice.say("practice.pedals.left", &[]);
                }
                if let Wanted::Nose(round) = self.wanted {
                    self.held = if wrap_pi(heading - deg(FACING) - round).abs() < deg(NEAR) { self.held + DT } else { 0.0 };
                    if self.held >= HELD {
                        if self.back {
                            return self.passed();
                        }
                        (self.back, self.wanted, self.held) = (true, Wanted::Nose(deg(TURN)), 0.0);
                        self.voice.say("practice.pedals.right", &[]);
                    }
                }
            }
            CYCLIC => {
                if self.wanted == Wanted::Nothing && airborne {
                    self.wanted = Wanted::Over(square(place, right));
                    self.voice.say("practice.cyclic.right", &[]);
                }
                if h.vel.flat().length() > 3.0 {
                    self.once(5, "practice.cyclic.gentle");
                }
                if let Wanted::Over(there) = self.wanted {
                    self.held = if (h.pos - there).flat().length() < 2.0 && h.vel.flat().length() < 0.6 { self.held + DT } else { 0.0 };
                    if self.held >= HELD {
                        if self.back {
                            return self.passed();
                        }
                        (self.back, self.wanted, self.held) = (true, Wanted::Over(place), 0.0);
                        self.voice.say("practice.cyclic.back", &[]);
                    }
                }
            }
            ALL | BARE => {
                self.wanted = Wanted::Height;
                if !grounded && self.off[0].abs() < HALF && self.off[1].abs() < HALF {
                    self.inside += DT;
                }
                if self.inside >= WANTED[usize::from(self.lesson == BARE)] {
                    return self.passed();
                }
                if self.t > LONG {
                    self.voice.say("practice.enough", &[]);
                    self.begin(DOWN);
                }
            }
            _ => {
                if h.standing() && h.servos.collective < 0.1 {
                    self.outcome = Some(Outcome { inside: self.inside, tries: self.crashes + 1, minutes: 0.0 });
                }
            }
        }
    }
}

/// A square's width from the middle, to the right.
fn square(place: V3, right: V3) -> V3 {
    V3 { y: place.y, ..place + right * 2.0 * HALF }
}
