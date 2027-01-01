//! Other people's aircraft, made from sums like everything else that lives on the land. They are background: seen from a
//! hundred metres and more, so each is right in outline and plain in the rest. Plain in paint as well: nobody's name or
//! colours are on them.
//!
//! The middle of each is on the ground between its main wheels, and it looks along z.

use super::Block;
use super::shape::{Ink, Joint, Solid, Stuff, ink, own};

const WHITE: Ink = ink([0.62, 0.62, 0.61], Stuff::Paint);
const BELLY: Ink = ink([0.36, 0.37, 0.38], Stuff::Paint);
const METAL: Ink = ink([0.40, 0.41, 0.42], Stuff::Paint);
const PANE: Ink = ink([0.018, 0.022, 0.026], Stuff::Glass);
const DARK: Ink = ink([0.022, 0.022, 0.023], Stuff::Dull);
const TINT: Ink = own(1.0, Stuff::Paint);

/// Near, far, and the boxes for its shadow.
pub(super) type Made = (Solid, Solid, [Block; 2]);

/// The edges of a wing where it leaves the body and at its tip: out to the side, up, the front, and the back.
type Chord = [f32; 4];

/// A wing, or a tailplane, on both sides: a skin above and one below, `thick` apart at the root.
fn wing(s: &mut Solid, root: Chord, tip: Chord, thick: f32, above: &Ink, below: &Ink) {
    for hand in [-1.0f32, 1.0] {
        let at = |c: Chord, z: usize, up: f32| [c[0] * hand, c[1] + up, c[z]];
        let t = thick * 0.5;
        let bent = |c: Chord| c[3] + (c[2] - c[3]) * 0.62;
        let mid = |c: Chord, up: f32| [c[0] * hand, c[1] + up, bent(c)];
        let inside = [root[0] * hand, root[1], 0.5 * (root[2] + root[3])];
        let below_it = [inside[0], inside[1] - 40.0, inside[2]];
        let above_it = [inside[0], inside[1] + 40.0, inside[2]];
        // Thickest a third of the way back.
        s.face(&[at(root, 2, 0.0), at(tip, 2, 0.0), mid(tip, t * 0.4), mid(root, t)], below_it, above);
        s.face(&[mid(root, t), mid(tip, t * 0.4), at(tip, 3, 0.0), at(root, 3, 0.0)], below_it, above);
        s.face(&[at(root, 2, 0.0), at(tip, 2, 0.0), mid(tip, -t * 0.4), mid(root, -t)], above_it, below);
        s.face(&[mid(root, -t), mid(tip, -t * 0.4), at(tip, 3, 0.0), at(root, 3, 0.0)], above_it, below);
    }
}

/// An upright fin: the foot and the top, each as height, front and back.
fn fin(s: &mut Solid, foot: [f32; 3], top: [f32; 3], thick: f32, paint: &Ink) {
    for hand in [-1.0f32, 1.0] {
        let x = hand * thick * 0.5;
        s.face(&[[x, foot[0], foot[1]], [x * 0.5, top[0], top[1]], [x * 0.5, top[0], top[2]], [x, foot[0], foot[2]]], [-hand * 9.0, foot[0], foot[1]], paint);
    }
}

fn engine(s: &mut Solid, at: [f32; 3], long: f32, wide: f32, sides: u32) {
    let [x, y, z] = at;
    s.shift = [x, 0.0, 0.0];
    s.tube(&[[z - long * 0.62, y, wide * 0.34, wide * 0.34], [z - long * 0.20, y, wide * 0.84, wide * 0.84], [z + long * 0.22, y, wide, wide], [z + long * 0.40, y, wide * 0.88, wide * 0.88], [z + long * 0.36, y, wide * 0.1, wide * 0.1]], sides, |along, _| if along > 0.9 { DARK } else if along < 0.1 { METAL } else { WHITE });
    s.shift = [0.0; 3];
}

/// What tells one airliner from another.
struct Liner {
    /// Of the body: how long, half as wide and half as high as it is, and how high its middle rides.
    long: f32,
    wide: f32,
    high: f32,
    rides: f32,
    /// Half the span, the chord at the root and at the tip, and how far back the tip is.
    half_span: f32,
    chords: [f32; 2],
    swept: f32,
    /// How far out the engines hang, how long and how wide they are.
    engines: &'static [f32],
    engine: [f32; 2],
    /// Height of the top of the fin.
    tall: f32,
    hump: bool,
}

fn liner(l: &Liner, near: bool) -> Solid {
    let mut s = Solid::default();
    let (sides, few) = if near { (12, 8) } else { (7, 5) };
    let (tail, nose) = (-0.49 * l.long, 0.51 * l.long);
    let (y, w, h) = (l.rides, l.wide, l.high);
    let skin = |_: f32, up: f32| if up < -0.55 { BELLY } else { WHITE };
    s.tube(&[[tail, y + 0.75 * h, 0.10 * w, 0.14 * h], [tail + 0.16 * l.long, y + 0.33 * h, 0.62 * w, 0.68 * h], [tail + 0.30 * l.long, y, w, h], [nose - 0.13 * l.long, y, w, h], [nose - 0.055 * l.long, y - 0.06 * h, 0.80 * w, 0.82 * h], [nose - 0.012 * l.long, y - 0.20 * h, 0.36 * w, 0.40 * h], [nose, y - 0.24 * h, 0.06 * w, 0.08 * h]], sides, skin);
    if l.hump {
        s.tube(&[[0.06 * l.long, y + 0.72 * h, 0.30 * w, 0.28 * h], [0.16 * l.long, y + 0.88 * h, 0.70 * w, 0.58 * h], [nose - 0.15 * l.long, y + 0.88 * h, 0.72 * w, 0.60 * h], [nose - 0.085 * l.long, y + 0.62 * h, 0.52 * w, 0.52 * h], [nose - 0.055 * l.long, y + 0.45 * h, 0.2 * w, 0.2 * h]], sides, |_, _| WHITE);
    }
    // The panes at the front, dark from miles away.
    let (pane, up) = if l.hump { (nose - 0.082 * l.long, y + 1.02 * h) } else { (nose - 0.040 * l.long, y + 0.44 * h) };
    s.block([-0.44 * w, up - 0.10 * h, pane - 0.02 * l.long], [0.44 * w, up + 0.09 * h, pane + 0.004 * l.long], &PANE);
    let dihedral = 0.10 * l.half_span;
    let root_front = 0.115 * l.long;
    let low = y - 0.55 * h;
    wing(&mut s, [0.6 * w, low, root_front, root_front - l.chords[0]], [l.half_span, low + dihedral, root_front - l.swept, root_front - l.swept - l.chords[1]], 0.13 * l.chords[0], &METAL, &METAL.open(0.7));
    // Upturned ends.
    for hand in [-1.0f32, 1.0] {
        let x = l.half_span * hand;
        s.sheet(&[[x, low + dihedral, root_front - l.swept], [x * 1.02, low + dihedral + 0.055 * l.half_span, root_front - l.swept - 0.8 * l.chords[1]], [x * 1.02, low + dihedral + 0.055 * l.half_span, root_front - l.swept - 1.1 * l.chords[1]], [x, low + dihedral, root_front - l.swept - l.chords[1]]], &WHITE);
        for out in l.engines {
            let share = (out - 0.6 * w) / (l.half_span - 0.6 * w);
            let front = root_front - l.swept * share;
            engine(&mut s, [out * hand, low + dihedral * share - 0.95 * l.engine[1], front + 0.18 * l.engine[0]], l.engine[0], l.engine[1], few);
        }
    }
    let chord = 0.62 * l.chords[0];
    wing(&mut s, [0.3 * w, y + 0.45 * h, tail + 0.145 * l.long, tail + 0.145 * l.long - 0.62 * chord], [0.36 * l.half_span, y + 0.75 * h, tail + 0.05 * l.long, tail + 0.05 * l.long - 0.26 * chord], 0.3, &METAL, &METAL.open(0.8));
    fin(&mut s, [y + 0.55 * h, tail + 0.215 * l.long, tail + 0.03 * l.long], [l.tall, tail + 0.055 * l.long, tail - 0.012 * l.long], 0.5, &TINT);
    if near {
        // A line of windows is a line of dark from here.
        if !l.hump {
            for hand in [-1.0f32, 1.0] {
                s.face(&[[hand * 1.004 * w, y + 0.16 * h, tail + 0.30 * l.long], [hand * 1.004 * w, y + 0.16 * h, nose - 0.14 * l.long], [hand * 0.99 * w, y + 0.24 * h, nose - 0.14 * l.long], [hand * 0.99 * w, y + 0.24 * h, tail + 0.30 * l.long]], [0.0, y, 0.0], &PANE.open(0.8));
            }
        }
        let r = 0.30 * (l.rides - l.high);
        for (x, z) in [(1.05 * w, -0.4), (-1.05 * w, -0.4), (0.0, nose - 0.12 * l.long)] {
            s.moves(Joint::Folds { into: [0.5 * x, y - 0.5 * h, z] });
            s.limb([x, r, z], [x, y - 0.8 * h, z], [0.16, 0.22], &METAL);
            s.block([x - 1.2 * r, 0.0, z - 1.3 * r], [x + 1.2 * r, 2.0 * r, z + 1.3 * r], &DARK);
        }
        s.moves(Joint::Fixed);
    }
    s
}

fn shadow(l: &Liner) -> [Block; 2] {
    [[l.wide, l.high, 0.5 * l.long, l.rides, 0.0, 1.0], [0.92 * l.half_span, 0.4, 0.30 * l.chords[0], l.rides - 0.4 * l.high, -0.02 * l.long, 0.9]]
}

fn a_liner(l: &Liner) -> Made {
    (liner(l, true), liner(l, false), shadow(l))
}

pub(super) fn jumbo() -> Made {
    a_liner(&Liner { long: 70.7, wide: 3.25, high: 3.7, rides: 5.5, half_span: 32.2, chords: [14.5, 4.0], swept: 23.5, engines: &[11.7, 20.8], engine: [6.0, 1.45], tall: 19.4, hump: true })
}
pub(super) fn widebody() -> Made {
    a_liner(&Liner { long: 63.7, wide: 3.1, high: 3.1, rides: 5.0, half_span: 30.5, chords: [12.5, 3.0], swept: 18.5, engines: &[9.8], engine: [7.3, 1.95], tall: 18.5, hump: false })
}
pub(super) fn airliner() -> Made {
    a_liner(&Liner { long: 39.5, wide: 1.9, high: 2.0, rides: 3.3, half_span: 17.6, chords: [7.4, 1.7], swept: 8.8, engines: &[4.9], engine: [4.4, 1.05], tall: 12.5, hump: false })
}

fn propeller(s: &mut Solid, hub: [f32; 3], reach: f32, blades: u32) {
    s.moves(Joint::Propeller { hub });
    for k in 0..blades {
        let (a, b) = (core::f32::consts::PI * k as f32 / blades as f32).sin_cos();
        let at = |r: f32, w: f32| [hub[0] + b * r - a * w, hub[1] + a * r + b * w, hub[2]];
        s.sheet(&[at(-reach, -0.09), at(reach, -0.09), at(reach, 0.09), at(-reach, 0.09)], &DARK);
    }
    s.moves(Joint::Fixed);
}

/// Two propellers under a high wing, and the tailplane on top of the fin.
pub(super) fn commuter() -> Made {
    let make = |near: bool| {
        let mut s = Solid::default();
        let sides = if near { 12 } else { 6 };
        s.tube(&[[-11.6, 3.2, 0.2, 0.25], [-7.0, 2.6, 1.0, 1.05], [-3.5, 2.25, 1.35, 1.35], [7.5, 2.25, 1.35, 1.35], [9.6, 2.1, 1.0, 0.95], [10.8, 1.85, 0.1, 0.12]], sides, |_, up| if up < -0.5 { TINT } else { WHITE });
        s.block([-0.75, 2.55, 8.7], [0.75, 3.02, 9.35], &PANE);
        wing(&mut s, [0.0, 3.75, 1.9, -0.8], [13.7, 3.95, 1.4, 0.1], 0.42, &WHITE, &METAL.open(0.7));
        for hand in [-1.0f32, 1.0] {
            s.shift = [3.95 * hand, 0.0, 0.0];
            s.tube(&[[-2.6, 3.4, 0.2, 0.2], [-0.6, 3.25, 0.48, 0.62], [2.6, 3.3, 0.42, 0.52], [3.6, 3.3, 0.15, 0.15]], if near { 8 } else { 5 }, |_, _| WHITE);
            if near {
                s.moves(Joint::Folds { into: [0.0, 3.3, -0.2] });
                s.limb([0.0, 0.5, 0.0], [0.0, 2.9, -0.2], [0.10, 0.12], &METAL);
                s.block([-0.35, 0.0, -0.45], [0.35, 0.9, 0.45], &DARK);
                s.moves(Joint::Fixed);
            }
            propeller(&mut s, [0.0, 3.3, 3.5], 1.98, 2);
            s.shift = [0.0; 3];
        }
        fin(&mut s, [3.2, -6.8, -11.4], [7.5, -10.0, -12.4], 0.35, &TINT);
        wing(&mut s, [0.0, 7.4, -10.2, -12.3], [4.0, 7.45, -10.7, -12.2], 0.2, &WHITE, &METAL.open(0.8));
        if near {
            s.moves(Joint::Folds { into: [0.0, 1.6, 7.9] });
            s.block([-0.25, 0.0, 7.6], [0.25, 0.65, 8.2], &DARK);
            s.moves(Joint::Fixed);
        }
        s
    };
    (make(true), make(false), [[1.35, 1.35, 10.5, 2.25, 0.0, 1.0], [12.8, 0.15, 1.1, 3.8, 0.5, 0.9]])
}

/// What a small high-winged aeroplane is made of. The Cub's sizes are from its maker's manual: 35.3 feet across, 22.5
/// long and 6.7 high.
struct Bush {
    half_span: f32,
    chord: f32,
    /// How high the wing is, and how far in front of the main wheels its front edge is.
    wing: [f32; 2],
    /// Back and front of the body, and half its width.
    ends: [f32; 2],
    wide: f32,
    /// The main wheels, and whether the third is at the tail.
    wheel: f32,
    tail_wheel: bool,
    fin: f32,
}

fn bush(b: &Bush, near: bool) -> Solid {
    let mut s = Solid::default();
    let [back, front] = b.ends;
    let [up, ahead] = b.wing;
    // Sitting on its tail the body slopes, but it is drawn as it flies.
    let sides = if near { 8 } else { 5 };
    let (w, deep) = (b.wide, 0.5 * (up - 0.62));
    let mid = up - deep;
    let trailing = ahead - b.chord;
    s.tube(&[[back, mid + 0.18, 0.05, 0.12], [trailing - 0.7, mid - 0.05, 0.62 * w, 0.75 * deep], [trailing + 0.2, mid, w, deep], [ahead - 0.1, mid, w, deep], [ahead + 0.35, mid - 0.20, 0.95 * w, 0.66 * deep], [front - 0.12, mid - 0.22, 0.62 * w, 0.46 * deep], [front, mid - 0.22, 0.2 * w, 0.2 * deep]], sides, |_, _| TINT);
    wing(&mut s, [0.0, up, ahead, trailing], [b.half_span, up + 0.12, ahead - 0.03, trailing + 0.08], 0.17, &TINT, &TINT.open(0.75));
    for hand in [-1.0f32, 1.0] {
        s.face(&[[hand * w * 1.03, mid + 0.12, trailing + 0.35], [hand * w * 1.03, mid + 0.12, ahead + 0.15], [hand * w * 0.98, up - 0.05, ahead - 0.15], [hand * w * 0.98, up - 0.05, trailing + 0.35]], [0.0, mid, trailing], &PANE);
        s.limb([hand * w, 0.62, 0.45 * ahead], [hand * 0.55 * b.half_span, up + 0.02, ahead - 0.35 * b.chord], [0.035, 0.03], &TINT);
        // Legs and wheels.
        s.limb([hand * 0.9 * w, 0.66, 0.1], [hand * 0.95, b.wheel, 0.0], [0.045, 0.045], &TINT);
        let r = b.wheel;
        s.block([hand * 0.98 - 0.4 * r.min(0.3), 0.0, -r], [hand * 0.98 + 0.4 * r.min(0.3), 2.0 * r, r], &DARK);
    }
    s.face(&[[-0.8 * w, mid + 0.25 * deep, ahead + 0.36], [0.8 * w, mid + 0.25 * deep, ahead + 0.36], [0.8 * w, up - 0.02, ahead - 0.05], [-0.8 * w, up - 0.02, ahead - 0.05]], [0.0, mid - 1.0, trailing], &PANE);
    wing(&mut s, [0.0, mid + 0.22, back + 0.95, back - 0.02], [0.30 * b.half_span, mid + 0.24, back + 0.72, back + 0.02], 0.06, &TINT, &TINT.open(0.8));
    fin(&mut s, [mid + 0.15, back + 1.1, back - 0.05], [b.fin, back + 0.35, back - 0.22], 0.08, &TINT);
    if near {
        let z = if b.tail_wheel { back + 0.3 } else { front - 0.75 };
        s.limb([0.0, 0.16, z], [0.0, mid - 0.5 * deep, z], [0.03, 0.03], &METAL);
        s.block([-0.07, 0.0, z - 0.17], [0.07, 0.34, z + 0.17], &DARK);
    }
    propeller(&mut s, [0.0, mid - 0.22, front + 0.03], 0.95, 1);
    s
}

fn a_bush(b: &Bush) -> Made {
    let deep = 0.5 * (b.wing[0] - 0.62);
    (bush(b, true), bush(b, false), [[b.wide, deep, 0.42 * (b.ends[1] - b.ends[0]), b.wing[0] - deep, 0.5 * (b.ends[0] + b.ends[1]), 0.9], [b.half_span, 0.07, 0.5 * b.chord, b.wing[0], b.wing[1] - 0.5 * b.chord, 0.95]])
}

/// Four seats and a nose wheel: 36 feet across and 27 long.
pub(super) fn lightplane() -> Made {
    a_bush(&Bush { half_span: 5.5, chord: 1.5, wing: [2.25, 0.95], ends: [-5.3, 2.75], wide: 0.54, wheel: 0.24, tail_wheel: false, fin: 2.72 })
}
/// Two seats, one behind the other, and the biggest tyres that will go on.
pub(super) fn cub() -> Made {
    a_bush(&Bush { half_span: 5.38, chord: 1.6, wing: [2.05, 0.75], ends: [-4.9, 1.95], wide: 0.36, wheel: 0.40, tail_wheel: true, fin: 1.95 })
}

pub(super) fn glider() -> Made {
    let make = |near: bool| {
        // It sits on its belly, with one wheel in it.
        let mut s = Solid::at([0.0, -0.22, 0.0]);
        s.tube(&[[-4.4, 1.15, 0.06, 0.08], [-1.0, 0.95, 0.16, 0.18], [0.5, 0.80, 0.32, 0.45], [2.0, 0.72, 0.30, 0.40], [2.9, 0.62, 0.05, 0.06]], if near { 8 } else { 5 }, |_, _| TINT);
        s.tube(&[[0.6, 1.05, 0.20, 0.10], [1.3, 1.06, 0.24, 0.18], [2.2, 0.92, 0.10, 0.08]], 6, |_, _| PANE);
        wing(&mut s, [0.0, 1.18, 0.75, -0.15], [7.5, 1.55, 0.35, 0.0], 0.12, &TINT, &TINT.open(0.75));
        fin(&mut s, [1.1, -3.5, -4.6], [2.3, -4.1, -4.75], 0.08, &TINT);
        wing(&mut s, [0.0, 2.25, -4.0, -4.6], [1.25, 2.27, -4.2, -4.6], 0.05, &TINT, &TINT.open(0.8));
        s
    };
    (make(true), make(false), [[0.3, 0.4, 3.4, 0.8, -0.6, 0.8], [7.4, 0.05, 0.35, 1.3, 0.3, 0.8]])
}

/// Four seats under a rotor with two blades, on skids.
pub(super) fn rotorcraft() -> Made {
    let make = |near: bool| {
        let mut s = Solid::default();
        let sides = if near { 10 } else { 6 };
        s.tube(&[[-1.9, 1.75, 0.16, 0.20], [-1.0, 1.35, 0.55, 0.62], [0.2, 1.18, 0.68, 0.72], [1.3, 1.10, 0.60, 0.62], [2.0, 0.98, 0.15, 0.18]], sides, |along, up| if along > 0.42 && up > -0.2 { PANE } else { TINT });
        s.tube(&[[-6.6, 1.95, 0.06, 0.06], [-1.6, 1.80, 0.14, 0.15]], 5, |_, _| TINT);
        s.limb([0.0, 1.7, -0.3], [0.0, 3.05, -0.2], [0.17, 0.07], &TINT);
        fin(&mut s, [1.35, -6.1, -6.7], [2.7, -6.5, -7.0], 0.06, &TINT);
        for hand in [-1.0f32, 1.0] {
            s.limb([hand * 0.95, 0.06, -1.6], [hand * 0.95, 0.06, 1.6], [0.045, 0.045], &DARK);
            for z in [-0.7, 0.8] {
                s.limb([hand * 0.95, 0.08, z], [hand * 0.42, 0.75, z], [0.035, 0.035], &DARK);
            }
        }
        s.moves(Joint::Rotor { hub: [0.0, 3.1, -0.2] });
        s.sheet(&[[-5.0, 3.05, -0.33], [5.0, 3.05, -0.33], [5.0, 3.10, -0.07], [-5.0, 3.10, -0.07]], &DARK);
        s.moves(Joint::Fixed);
        s
    };
    (make(true), make(false), [[0.68, 0.7, 1.7, 1.2, 0.1, 1.0], [0.12, 0.12, 2.6, 1.85, -4.0, 0.9]])
}

/// Parked outside Free Drive. No flight textures or cockpit need travel to the browser.
pub(super) fn tandem() -> Made {
    let make = |near: bool| {
        let mut s = Solid::default();
        let n = if near { 10 } else { 5 };
        s.tube(&[[-9.2,1.67,0.12,0.14],[-6.5,1.7,0.23,0.28],[-3.4,1.88,0.4,0.46],[-1.,1.76,0.87,1.04],
            [0.7,1.64,0.76,0.95],[2.5,1.47,0.64,0.73],[4.4,1.36,0.52,0.46],[5.2,1.35,0.25,0.25]],n,|_,_| TINT);
        s.tube(&[[0.6,2.25,0.5,0.36],[1.,2.36,0.52,0.61],[1.94,2.36,0.52,0.61],
            [2.57,2.,0.52,0.54],[3.48,2.,0.5,0.5],[4.35,1.55,0.4,0.18]],6,|_,_| PANE);
        wing(&mut s,[0.65,1.55,0.3,-1.23],[2.78,1.48,-0.06,-0.95],0.13,&TINT,&TINT);
        wing(&mut s,[0.,1.85,-7.83,-8.77],[1.72,1.85,-7.83,-8.77],0.09,&TINT,&TINT);
        fin(&mut s,[1.6,-7.55,-9.04],[3.83,-8.51,-9.25],0.1,&TINT);
        s.limb([0.,2.4,0.37],[0.,4.18,0.37],[0.14,0.14],&METAL);
        s.tube(&[[-0.31,4.16,0.12,0.09],[0.37,4.16,0.7,0.26],[1.,4.16,0.12,0.09]],if near { 6 } else { 5 },|_,_| TINT);
        s.block([-7.31,3.44,0.11],[7.31,3.49,0.64],&DARK);
        s.block([-0.26,3.44,-6.94],[0.26,3.49,7.68],&DARK);
        s.wheels(&[1.48],0.32,1.35,0.21,n);
        s.wheels(&[-7.33],0.19,0.05,0.1,6);
        s.limb([0.,0.46,-7.13],[0.,1.56,-7.09],[0.08,0.10],&TINT);
        s.limb([0.,0.19,-7.33],[0.,0.5,-7.13],[0.09,0.05],&TINT);
        for k in [-1.,1.] {
            s.limb([k*1.35,0.32,1.48],[k*0.68,1.4,1.1],[0.055,0.09],&TINT);
            s.limb([k*1.03,2.18,-2.62],[k*1.03,2.18,0.68],[0.34,0.47],&TINT);
            s.limb([k*0.62,1.3,3.7],[k*0.67,1.4,-1.7],[0.2,0.34],&TINT);
            if near {
                for (z,y) in [(1.0,2.94),(1.94,2.94),(2.57,2.54),(3.48,2.5)] {
                    s.limb([k*0.42,y,z],[k*0.59,1.57,z],[0.028,0.031],&TINT);
                }
                s.limb([k*0.42,2.95,1.94],[k*0.42,2.55,2.57],[0.03,0.03],&TINT);
                for x in [1.43,2.24] {
                    s.block([k*x-0.09,1.07,-1.0],[k*x+0.09,1.5,-0.05],&DARK);
                }
            }
        }
        s.limb([-0.42,2.14,-8.7],[-0.42,4.94,-8.7],[0.1,0.1],&DARK);
        s.limb([-0.42,2.74,-9.84],[-0.42,4.34,-7.56],[0.1,0.1],&DARK);
        s.limb([0.,3.54,-8.7],[-0.42,3.54,-8.7],[0.12,0.1],&TINT);
        s.limb([0.,1.0,2.8],[0.,0.44,2.8],[0.22,0.16],&TINT);
        s.limb([0.,0.44,2.8],[0.,0.44,4.89],[0.06,0.05],&DARK);
        s
    };
    (make(true),make(false),[[0.85,1.2,3.6,1.65,0.65,1.0],[0.25,0.22,3.1,2.12,-6.,0.9]])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As big as the real ones, and cheap: a hundred of them may stand on one airfield.
    #[test]
    fn they_are_the_right_size_and_cost_little() {
        // Across, long and high, metres.
        for (name, (near, far, _), size, most) in [
            ("jumbo", jumbo(), [64.4, 70.7, 19.4], [700, 420]),
            ("widebody", widebody(), [60.9, 64.0, 18.5], [700, 420]),
            ("airliner", airliner(), [35.8, 39.5, 12.5], [700, 420]),
            ("commuter", commuter(), [27.4, 23.0, 7.5], [700, 260]),
            ("lightplane", lightplane(), [11.0, 8.3, 2.7], [420, 330]),
            ("cub", cub(), [10.8, 6.9, 2.2], [420, 330]),
            ("glider", glider(), [15.0, 7.6, 2.3], [300, 220]),
            ("rotorcraft", rotorcraft(), [10.0, 9.0, 3.1], [420, 300]),
        ] {
            let span = |k: usize| {
                let of = near.corners.iter().map(|c| c.at[k]);
                of.clone().fold(f32::MIN, f32::max) - of.fold(f32::MAX, f32::min)
            };
            let found = [span(0), span(2), span(1)];
            let count = [near.indices.len() / 3, far.indices.len() / 3];
            println!("{name}: {found:.1?} m, {count:?} triangles");
            assert!((0..3).all(|k| (found[k] - size[k]).abs() < 0.08 * size[k] + 0.2), "{name}: {found:?}");
            assert!(count[0] <= most[0] && count[1] <= most[1], "{name}: {count:?}");
            let lowest = near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
            assert!((-0.1..0.2).contains(&lowest), "{name}: {lowest}");
        }
    }
}
