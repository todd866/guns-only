//! The signs, as shapes that a hand goes through. What each looks like is from the Air Force's pamphlet of cockpit signals,
//! which is open to the public (docs/game/facts.md). They are held up near the top of the canopy, where they can be seen.
//!
//! Somebody on the right is shown the right hand, and somebody on the left the left one.

use guns_core::frame::Signs;
use guns_core::math::{lerp, sin, smoothstep, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Up to nine. Six and more lie on their side, and nought is a fist.
    Digit(u8),
    /// Tap the side of the helmet: something is wrong with my radio.
    Radio,
    /// The palm over the ear, forward and back: I can't hear.
    Deaf,
    /// The palm in front of the face, up and down: I can't talk.
    Dumb,
    /// Drinking, with the thumb: how much fuel?
    Fuel,
    /// A mouth that bites.
    SpeedBrake,
    /// A fist with its thumb down, moved down.
    Gear,
    /// The same, pumped fast at the top of the canopy: I must land at once.
    LandNow,
    /// A flat hand that bends down at the wrist.
    Flaps,
    /// An open hand that pushes.
    Away,
    /// Pointing ahead, again and again.
    Lead,
    /// A fist held at the top of the canopy: something is broken. Fingers follow.
    Broken,
    /// Pointing at the runway, and an open hand.
    Cleared,
}

impl Sign {
    pub const ALL: [Sign; 13] = [
        Sign::Digit(3), Sign::Radio, Sign::Deaf, Sign::Dumb, Sign::Fuel, Sign::SpeedBrake, Sign::Gear, Sign::LandNow, Sign::Flaps, Sign::Away, Sign::Lead, Sign::Broken, Sign::Cleared,
    ];
}

/// Fingers: straight, and shut.
const FIST: [f32; 5] = [0.45, 1.0, 1.0, 1.0, 1.0];
const FLAT: [f32; 5] = [0.1, 0.04, 0.02, 0.03, 0.05];
/// The thumb folded over the fist, beside the hand, and straight out.
const FOLDED: [f32; 2] = [-0.55, -0.75];
const BESIDE: [f32; 2] = [0.35, 0.25];
const OUT: [f32; 2] = [1.45, 0.05];

/// A hand as it would be shown to somebody on the right: ahead is x, up is y, and towards him is z.
#[derive(Clone, Copy)]
struct Shape {
    at: [f32; 3],
    fingers: [f32; 3],
    palm: [f32; 3],
    curl: [f32; 5],
    thumb: [f32; 2],
    fan: f32,
    /// How far he turns to look at the other one, as a share.
    turns: f32,
}

/// Where a hand is held up: beside the face and in front of it.
const UP: [f32; 3] = [0.235, -0.04, 0.17];

/// So many fingers of an open hand, the thumb last, as people count.
fn counted(n: u8) -> ([f32; 5], [f32; 2]) {
    let mut curl = FIST;
    (1..=usize::from(n.min(4))).for_each(|k| curl[k] = 0.0);
    if n == 5 {
        curl[0] = 0.0;
    }
    (curl, if n == 5 { [1.0, 0.1] } else { FOLDED })
}

/// What a hand is doing at one moment, whatever it turns out to mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// So many fingers, upright or on their side.
    Fingers(u8, bool),
    /// A fist with its thumb down, from the top of the canopy, 0, to as low as it goes, 1.
    Thumb(f64),
    /// A flat hand, and how far it is bent down at the wrist, 0..1.
    Flat(f64),
    /// The same as a mouth: 0 shut .. 1 open.
    Mouth(f64),
    /// Fingertips at the ear: 0 on it .. 1 away from it.
    Tap(f64),
    /// The palm over the ear, or in front of the face, to and fro, -1..1.
    Ear(f64),
    Face(f64),
    /// The thumb to the mask, 0..1 as far up as a bottle goes.
    Drink(f64),
    /// An open hand held out, 0..1.
    Push(f64),
    /// Pointing ahead, 0..1.
    Point(f64),
    /// A fist at the top of the canopy.
    Fist,
    /// Pointing at the runway, 0, and then an open hand, 1.
    Go(f64),
}

impl Sign {
    /// What the hand does `t` seconds into it, made as the book has it.
    pub fn at(self, t: f64) -> Held {
        let beat = |hz: f64| sin(t * hz * TAU);
        match self {
            Sign::Digit(n) if n > 5 => Held::Fingers(n - 5, true),
            Sign::Digit(n) => Held::Fingers(n, false),
            Sign::Radio => Held::Tap(0.5 + 0.5 * beat(2.2)),
            Sign::Deaf => Held::Ear(beat(1.3)),
            Sign::Dumb => Held::Face(beat(1.3)),
            Sign::Fuel => Held::Drink(0.5 + 0.5 * beat(0.8)),
            Sign::SpeedBrake => Held::Mouth(0.5 + 0.5 * beat(1.4)),
            Sign::Gear => Held::Thumb(smoothstep((t * 0.8).fract(), 0.15, 0.75)),
            Sign::LandNow => Held::Thumb(0.2 + 0.2 * beat(3.2)),
            Sign::Flaps => Held::Flat(0.5 - 0.5 * beat(0.8)),
            Sign::Away => Held::Push(0.5 + 0.5 * beat(1.1)),
            Sign::Lead => Held::Point(0.5 + 0.5 * beat(1.6)),
            Sign::Broken => Held::Fist,
            Sign::Cleared => Held::Go(smoothstep(t, 1.3, 1.6)),
        }
    }
}

fn shape(held: Held) -> Shape {
    let f = |x: f64| x as f32;
    let up = Shape { at: UP, fingers: [0.0, 1.0, 0.0], palm: [0.0, 0.0, 1.0], curl: FLAT, thumb: BESIDE, fan: 0.0, turns: 1.0 };
    match held {
        Held::Fingers(n, side) => {
            let (curl, thumb) = counted(n);
            if side {
                // The back of the hand is to him, so the thumb is uppermost.
                Shape { at: [0.17, 0.05, 0.19], fingers: [1.0, 0.0, 0.0], palm: [0.0, 0.0, -1.0], curl, thumb, fan: 0.16, ..up }
            } else {
                Shape { curl, thumb, fan: 0.16, ..up }
            }
        }
        Held::Thumb(down) => Shape { at: [0.17, 0.13 - 0.20 * f(down), 0.19], fingers: [1.0, 0.0, 0.0], curl: [0.0, 1.0, 1.0, 1.0, 1.0], thumb: OUT, ..up },
        Held::Flat(dip) => Shape { at: [0.14, 0.07, 0.19], fingers: [1.0, 0.1 - 1.5 * f(dip), 0.0], palm: [-1.2 * f(dip), -1.0, 0.25], ..up },
        Held::Mouth(open) => {
            // Four fingers are the upper jaw and the thumb is the lower one.
            let jaw = 0.42 - 0.48 * f(open);
            Shape { at: [0.12, 0.03 + 0.03 * f(open), 0.19], fingers: [1.0, 0.05 + 0.25 * f(open), 0.0], palm: [0.25 * f(open), -0.85, 0.5], curl: [0.1, jaw, jaw, jaw, jaw], thumb: [0.30 + 0.85 * f(open), 1.50], ..up }
        }
        // He looks ahead for these two, so that his ear is towards the other one.
        Held::Tap(off) => Shape { at: [0.02, -0.16, 0.19 + 0.10 * f(off)], fingers: [-0.55, 0.85, -0.30], palm: [0.0, -0.3, -1.0], curl: [0.4, 0.12, 0.15, 0.85, 0.95], turns: 0.25, ..up },
        Held::Ear(x) => Shape { at: [-0.07 + 0.07 * f(x), -0.17, 0.225], fingers: [-0.1, 1.0, -0.05], palm: [0.0, 0.0, -1.0], turns: 0.25, ..up },
        Held::Face(y) => Shape { at: [0.03, -0.17 + 0.08 * f(y), 0.34], palm: [0.0, 0.0, -1.0], ..up },
        Held::Drink(tip) => {
            // The thumb is the neck of the bottle, and goes to the mask.
            Shape { at: [0.23 - 0.02 * f(tip), -0.17 + 0.09 * f(tip), 0.21], fingers: [0.15 - 0.75 * f(tip), 1.0, 0.0], palm: [0.0, 0.0, -1.0], curl: [0.0, 1.0, 1.0, 1.0, 1.0], thumb: OUT, ..up }
        }
        Held::Push(out) => Shape { at: [0.235, -0.04, 0.09 + 0.12 * f(out)], fan: 0.10, thumb: [0.8, 0.1], ..up },
        Held::Point(out) => Shape { at: [0.05 + 0.18 * f(out), 0.05, 0.17], fingers: [1.0, 0.1, 0.0], palm: [0.0, -0.5, -1.0], curl: [0.75, 0.0, 1.0, 1.0, 1.0], thumb: FOLDED, ..up },
        Held::Fist => Shape { at: [0.235, 0.10, 0.17], curl: FIST, thumb: FOLDED, ..up },
        Held::Go(opens) => {
            let open = Shape { fan: 0.12, thumb: [1.0, 0.1], ..up };
            mix(&Shape { at: [0.15, -0.02, 0.17], fingers: [1.0, -0.45, 0.0], ..shape(Held::Point(0.5)) }, &open, f(opens))
        }
    }
}

fn mix(a: &Shape, b: &Shape, t: f32) -> Shape {
    let m = |x: f32, y: f32| lerp(x.into(), y.into(), t.into()) as f32;
    let three = |x: [f32; 3], y: [f32; 3]| std::array::from_fn(|i| m(x[i], y[i]));
    Shape {
        at: three(a.at, b.at),
        fingers: three(a.fingers, b.fingers),
        palm: three(a.palm, b.palm),
        curl: std::array::from_fn(|i| m(a.curl[i], b.curl[i])),
        thumb: std::array::from_fn(|i| m(a.thumb[i], b.thumb[i])),
        fan: m(a.fan, b.fan),
        turns: m(a.turns, b.turns),
    }
}

/// How the signer looks. `up` is how far the hand has come up from his lap, 0..1; `to` is where the other one is, right and up
/// from ahead, radians; and `nod` how far his head is down, 0..1.
pub fn signer(held: Held, up: f64, to: [f64; 2], nod: f64) -> Signs {
    let right = to[0] > 0.0;
    let s = shape(held);
    let up = up.clamp(0.0, 1.0) as f32;
    // On his left it is all the other way round.
    let side = |[ahead, up, out]: [f32; 3]| [if right { out } else { -out }, up, ahead];
    let mut wrist = side(s.at);
    wrist[1] -= 0.42 * (1.0 - up);
    let turns = lerp(1.0, s.turns.into(), up.into());
    Signs { apart: false, hand: (up > 0.02).then_some(u8::from(right)), wrist, fingers: side(s.fingers), palm: side(s.palm), curl: s.curl, thumb: s.thumb, fan: s.fan, look: [(to[0] * turns) as f32, (to[1] - 0.45 * nod) as f32] }
}
