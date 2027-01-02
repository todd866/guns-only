//! Choosing a car while driving: the order they come in, the strip along the bottom with a small picture of each, the two caps
//! that are always in the top right corner, and putting another car down where this one stands. The presses themselves are read in
//! `mod.rs`. Everything drawn here is drawn from each car's own measures, once, and kept.

use super::under::{Near, Solid};
use super::{Which, car_solid};
use crate::sheet::{self, GOLD};
use crate::hud::{QUIET, WHITE};
use crate::land::Land;
use guns_core::math::{sin_cos, sq};
use guns_core::{Device, DeviceInput, Quat, V3, button, key, v3};
use guns_flight::car::Car;
use guns_render::overlay::{Align, HEIGHT, Overlay};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Seconds the strip stays after the last press.
pub const STAYS: f64 = 2.5;

/// The road vehicles. The full strip adds the winter machines.
pub const ORDER: [Which; 11] = [
    Which::Truck,
    Which::Tourer,
    Which::Rally,
    Which::Buggy,
    Which::Coupe,
    Which::Kart,
    Which::Arc,
    Which::Flux,
    Which::Jade,
    Which::Odyssey,
    Which::Tug,
];

pub const RING:[Which;12]={
    let mut ring=[Which::Snowmobile;12];
    let mut i=0;
    while i<ORDER.len() { ring[i]=ORDER[i]; i+=1; }
    ring
};

/// One way through the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    On,
    Back,
}

/// Where a car is in the order.
fn place(which: Which) -> usize {
    RING.iter().position(|w| *w == which).unwrap_or(0)
}

/// The next car on, or the one before: the strip goes round.
pub fn step(which: Which, way: Way) -> Which {
    RING[(place(which) + RING.len() + match way { Way::On => 1, Way::Back => RING.len() - 1 }) % RING.len()]
}

/// The car this many places from `which`: negative numbers go back.
pub fn away(which: Which, by: isize) -> Which {
    let n = RING.len() as isize;
    RING[(place(which) as isize + by.rem_euclid(n)) as usize % n as usize]
}

/// What a car is good at, in one word.
pub fn good(which: Which) -> &'static str {
    match which {
        Which::Arc | Which::Jade | Which::Coupe => "FAST",
        Which::Rally | Which::Buggy => "DIRT",
        Which::Snowmobile | Which::Plough | Which::FireEngine | Which::Tourer | Which::Truck | Which::Flux => "SNOW",
        Which::Kart | Which::Odyssey | Which::Tug => "SMALL",
    }
}

/// Its name on the strip: one short word a child knows.
pub fn name(which: Which) -> &'static str {
    match which {
        Which::Plough => "PLOUGH",
        Which::FireEngine => "FIRE ENGINE",
        Which::Snowmobile => crate::words::SLED,
        Which::Truck => "PICKUP",
        Which::Kart => "KART",
        Which::Buggy => "BUGGY",
        Which::Jade => "JADE",
        Which::Coupe => "V8",
        Which::Rally => "RALLY",
        Which::Flux => "FLUX",
        Which::Arc => "ARC",
        Which::Tourer => "TOURER",
        Which::Odyssey => "RC CAR",
        Which::Tug => "TUG",
    }
}

/// What the car's one button is, and whether it goes on or back. The cross, Z and the ring's right side are read only while
/// the strip shows. A thumb on glass has the caps and the strip themselves, in `Wheels::glass_car`.
pub fn asked(device: Device, input: &DeviceInput, shown: bool) -> Option<Way> {
    match device {
        Device::Pad if input.pressed & button::Y != 0 || shown && input.pressed & button::RIGHT != 0 => Some(Way::On),
        Device::Pad if shown && input.pressed & button::LEFT != 0 => Some(Way::Back),
        Device::Keyboard if input.keys_pressed & key::X != 0 => Some(Way::On),
        Device::Keyboard if shown && input.keys_pressed & key::Z != 0 => Some(Way::Back),
        Device::Remote if input.pressed & button::LEFT != 0 => Some(Way::On),
        Device::Remote if shown && input.pressed & button::RIGHT != 0 => Some(Way::Back),
        _ => None,
    }
}

/// What is on the cap that changes the car, and on the one that opens the map: its name, and whether an arrow is drawn for it.
pub fn caps(device: Device) -> [(&'static str, bool); 2] {
    match device {
        Device::Pad => [("Y", false), ("UP", true)],
        Device::Keyboard => [("X", false), ("TAB", false)],
        Device::Remote => [("LEFT", true), ("RIGHT", true)],
        _ => [("CAR", false), ("MAP", false)],
    }
}

/// Whether the strip of cars is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strip {
    /// Seconds left before it goes away. Nought when it is away.
    pub left: f64,
    pub plough: bool,
    pub engine: bool,
}

impl Strip {
    fn list(&self, which: Which) -> Vec<Which> {
        let mut ring = ORDER.to_vec();
        if self.plough || which == Which::Plough {
            ring.push(Which::Plough);
        }
        if self.engine || which == Which::FireEngine {
            ring.push(Which::FireEngine);
        }
        ring.push(Which::Snowmobile);
        ring
    }

    pub fn offset(&self, which: Which, by: isize) -> Which {
        if !self.plough && !self.engine && !matches!(which, Which::Plough | Which::FireEngine) {
            return away(which, by);
        }
        let ring = self.list(which);
        let i = ring.iter().position(|&w| w == which).unwrap_or(0);
        ring[(i as isize + by).rem_euclid(ring.len() as isize) as usize]
    }

    pub fn next(&self, which: Which, way: Way) -> Which {
        if !self.plough && !self.engine && !matches!(which, Which::Plough | Which::FireEngine) {
            return step(which, way);
        }
        self.offset(which, if way == Way::On { 1 } else { -1 })
    }

    pub fn shown(&self) -> bool {
        self.left > 0.0
    }

    pub fn wind(&mut self, dt: f64) {
        self.left = (self.left - dt).max(0.0);
    }
}

const UNDER: [f32; 4] = [0.0, 0.02, 0.03, 0.6];
/// The shadow a car throws on the ground, which lies in front of it as well as behind.
const SHADOW: [f32; 4] = [0.0, 0.02, 0.03, 0.45];

/// A cap with a word beside it. Gives how wide both are.
pub fn cap_and_word(o: &mut Overlay, [x, y]: [f32; 2], k: f32, on: &str, cross: bool, word: &str, ink: [f32; 4]) -> f32 {
    let wide = sheet::cap(o, [x, y], k, on, cross);
    if word.is_empty() {
        return wide;
    }
    // The word is set like every word, in sentence case: only the cap keeps its capitals.
    o.text(word, [x + wide + 9.0 * k, y + 29.5 * k], Align::Left, 24.0 * k, ink);
    wide + 9.0 * k + Overlay::text_width(word, 24.0 * k)
}

/// How wide a cap and its word are together.
fn span(k: f32, on: &str, word: &str) -> f32 {
    sheet::cap_width(on, k) + 9.0 * k + Overlay::text_width(word, 24.0 * k)
}

/// Which cap goes back on this device.
pub fn back_cap(device: Device) -> (&'static str, bool) {
    match device {
        Device::Keyboard => ("Z", false),
        Device::Pad => ("LEFT", true),
        Device::Remote => ("RIGHT", true),
        _ => ("", false),
    }
}

/// The two small caps in the top right corner of a picture: the car and the map, the car on the left. They are always there
/// while driving, and nothing else is. Each is as wide as the other, so that they read as a pair. Stacked, each has its word
/// under it instead of beside it, for a narrow place. Gives the box of each.
pub fn corner_boxes([right, top]: [f32; 2], k: f32, device: Device, stacked: bool) -> [[f32; 4]; 2] {
    let [car, map] = caps(device);
    let (half, tall) = if stacked {
        (sheet::cap_width(car.0, k).max(sheet::cap_width(map.0, k)) + 20.0 * k, 84.0 * k)
    } else if device == Device::Touch {
        // On glass each word is the button: a thumb has no key to be shown.
        (Overlay::text_width("CAR", 24.0 * k) + 56.0 * k, 54.0 * k)
    } else {
        (span(k, car.0, "CAR").max(span(k, map.0, "MAP")) + 20.0 * k, 54.0 * k)
    };
    [[right - 2.0 * half, top, right - half, top + tall], [right - half, top, right, top + tall]]
}

pub fn corner(o: &mut Overlay, at: [f32; 2], k: f32, device: Device, stacked: bool) -> [[f32; 4]; 2] {
    let [car, map] = caps(device);
    let [[x, y, _, _], [mx, _, _, _]] = corner_boxes(at, k, device, stacked);
    let wide = at[0] - x;
    sheet::card(o, [x, y], [wide, if stacked { 84.0 * k } else { 54.0 * k }]);
    if stacked {
        let half = wide * 0.5;
        for (left, (on, cross), word, ink) in [(x, car, "CAR", GOLD), (mx, map, "MAP", WHITE)] {
            let key = sheet::cap_width(on, k);
            sheet::cap(o, [left + (half - key) * 0.5, y + 6.0 * k], k, on, cross);
            o.text(word, [left + half * 0.5, y + 78.0 * k], Align::Middle, 22.0 * k, ink);
        }
    } else if device == Device::Touch {
        for (left, word, ink) in [(x, "CAR", GOLD), (mx, "MAP", WHITE)] {
            o.text(word, [left + wide * 0.25, y + 36.0 * k], Align::Middle, 24.0 * k, ink);
        }
    } else {
        cap_and_word(o, [x + 10.0 * k, y + 7.0 * k], k, car.0, car.1, "CAR", GOLD);
        cap_and_word(o, [mx + 10.0 * k, y + 7.0 * k], k, map.0, map.1, "MAP", WHITE);
    }
    o.line([mx, y + 10.0 * k], [mx, y + (if stacked { 74.0 } else { 44.0 }) * k], 1.5 * k, QUIET);
    corner_boxes(at, k, device, stacked)
}

/// How large the corner is on glass, where a finger needs a place the size of a point forty-four wide.
pub fn glass_k(unit: f32) -> f32 {
    44.0 * unit / 54.0
}

/// One line of a picture that was drawn once and is kept: from, to, how thick, and its colour.
type Line = ([f32; 2], [f32; 2], f32, [f32; 4]);

/// Each car's picture, small and large.
type Kept = HashMap<(u8, bool), Rc<[Line]>>;

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::new());
}

/// Draw the pictures of every car now, small and large, so that the first press finds them made.
pub fn keep_all() {
    for which in RING {
        for large in [false, true] {
            drop(picture(which, large));
        }
    }
}

/// The picture of a car, seen from its right front and a little above, standing on y = 0 under its middle. Drawn the first
/// time it is asked for and kept after that.
pub fn picture(which: Which, large: bool) -> Rc<[Line]> {
    KEPT.with(|kept| kept.borrow_mut().entry((which as u8, large)).or_insert_with(|| draw_car(which, large)).clone())
}

/// Put a kept picture, `k` times its size, with its middle over `at` and nothing of it lower than that.
pub fn put(o: &mut Overlay, lines: &[Line], at: [f32; 2], k: f32) {
    let low = lines.iter().fold(0.0f32, |low, (a, b, _, _)| low.max(a[1]).max(b[1]));
    let on = |p: &[f32; 2]| [p[0] * k + at[0], (p[1] - low) * k + at[1]];
    for (a, b, wide, ink) in lines {
        o.line(on(a), on(b), wide * k, *ink);
    }
}

// How long a picture is across: a small one, and the one in hand. A longer car is a longer picture, but never less than
// three fifths of the longest, so that the kart and the radio car can still be told apart.
pub fn length(which: Which, large: bool) -> f32 {
    let m = which.make();
    (if large { 206.0 } else { 168.0 }) * ((m.nose + m.tail) / 5.76).clamp(0.6, 1.0) as f32
}

// The eye is round to the right and in front, a little above. These are fixed, so nothing here works out a sine.
const CA: f64 = 0.882_948;
const SA: f64 = 0.469_472;
const CE: f64 = 0.961_262;
const SE: f64 = 0.275_637;
const PAINT: [f32; 3] = [0.016, 0.104, 0.178];

/// Where a point of the car, in metres, falls in the picture. The picture's y grows downwards.
fn seen([x, y, z]: [f64; 3], px: f64) -> [f32; 2] {
    [((x * CA - z * SA) * px) as f32, -((y * CE - (x * SA + z * CA) * SE) * px) as f32]
}

/// How near the eye a point is.
fn near([x, y, z]: [f64; 3]) -> f64 {
    x * SA * CE + y * SE + z * CA * CE
}

/// A flat face of the picture.
struct Face {
    pts: Vec<[f32; 2]>,
    ink: [f32; 4],
    near: f64,
}

impl Face {
    fn flat(profile: &[[f64; 2]], z: f64, ink: [f32; 4], px: f64) -> Face {
        let near = profile.iter().map(|&p| near([p[0], p[1], z])).sum::<f64>() / profile.len() as f64;
        Face { pts: profile.iter().map(|&p| seen([p[0], p[1], z], px)).collect(), ink, near }
    }
}

/// The edges of a shape, the last to the first as well.
fn edges<T: Copy>(pts: &[T]) -> impl Iterator<Item = [T; 2]> {
    pts.windows(2).map(|w| [w[0], w[1]]).chain(std::iter::once([pts[pts.len() - 1], pts[0]]))
}

/// Fill a face with lines laid side by side, and draw its edge, so that faces meet without a seam.
fn fill(out: &mut Vec<Line>, face: &Face) {
    const ROW: f32 = 1.5;
    let (mut top, mut bottom) = (f32::MAX, f32::MIN);
    for p in &face.pts {
        (top, bottom) = (top.min(p[1]), bottom.max(p[1]));
    }
    let mut y = top + ROW * 0.5;
    while y < bottom {
        let mut crosses: Vec<f32> = Vec::new();
        for pair in edges(&face.pts) {
            if (pair[0][1] > y) != (pair[1][1] > y) {
                crosses.push(pair[0][0] + (y - pair[0][1]) / (pair[1][1] - pair[0][1]) * (pair[1][0] - pair[0][0]));
            }
        }
        crosses.sort_by(f32::total_cmp);
        for pair in crosses.chunks(2) {
            if let [a, b] = pair && *b - *a >= 0.6 {
                out.push(([a + ROW * 0.5, y], [b - ROW * 0.5, y], ROW, face.ink));
            }
        }
        y += ROW;
    }
    // The shadow has no edge of its own.
    if face.ink != SHADOW {
        for pair in edges(&face.pts) {
            out.push((pair[0], pair[1], 1.2, UNDER));
        }
    }
}

/// A shape with the same outline all the way across the car: its side in metres, from `across[0]` to `across[1]` of the way
/// across, and its paint in linear light.
fn prism(out: &mut Vec<Face>, side: &[[f64; 2]], across: [f64; 2], paint: [f32; 3], px: f64) {
    for pair in edges(side) {
        let d = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
        let n = [d[1], -d[0]];
        // Only the sides that face the eye: the bonnet, the roof and the right flank.
        if n[0] * SA * CE + n[1] * SE <= 0.001 {
            continue;
        }
        let lit = match (n[1] > 0.0, n[0] > 0.0) {
            (true, _) => 1.3,
            (false, true) => 0.85,
            (false, false) => 0.62,
        };
        let pts = [[pair[0][0], pair[0][1], across[0]], [pair[1][0], pair[1][1], across[0]], [pair[1][0], pair[1][1], across[1]], [pair[0][0], pair[0][1], across[1]]].map(|p| seen(p, px));
        out.push(Face { pts: pts.to_vec(), ink: [paint[0] * lit, paint[1] * lit, paint[2] * lit, 1.0], near: 0.5 * (near([pair[0][0], pair[0][1], across[0]]) + near([pair[1][0], pair[1][1], across[1]])) });
    }
    // The right flank, flat, with the shape's whole outline.
    out.push(Face::flat(side, across[1], [paint[0] * 0.85, paint[1] * 0.85, paint[2] * 0.85, 1.0], px));
}

fn octagon(x: f64, y: f64, r: f64) -> Vec<[f64; 2]> {
    const C: f64 = 0.541_196;
    (0..8).map(|i| match i {
        0 => [x, y + r],
        1 => [x + r * C, y + r * C],
        2 => [x + r, y],
        3 => [x + r * C, y - r * C],
        4 => [x, y - r],
        5 => [x - r * C, y - r * C],
        6 => [x - r, y],
        _ => [x - r * C, y + r * C],
    }).collect()
}

const TYRE: [f32; 3] = [0.022, 0.022, 0.026];
const HUB: [f32; 3] = [0.50, 0.52, 0.54];
const GLASS: [f32; 4] = [0.05, 0.10, 0.15, 1.0];
const LAMP: [f32; 4] = [0.95, 0.90, 0.60, 1.0];
const TAIL: [f32; 4] = [0.62, 0.03, 0.02, 1.0];
const TUBE: [f32; 3] = [0.06, 0.06, 0.07];
const SEAT: [f32; 3] = [0.10, 0.025, 0.02];

/// Four wheels, each with its hub. `front` is how far the front axle is ahead and its radius; the back the same behind.
fn wheels(out: &mut Vec<Face>, [(front, rf), (back, rb)]: [(f64, f64); 2], track: f64, px: f64) {
    for (along, radius) in [(front, rf), (back, rb)] {
        for side in [-1.0, 1.0] {
            let (z0, z1) = (side * track * 0.5 - 0.14, side * track * 0.5 + 0.14);
            prism(out, &octagon(along, radius, radius), [z0, z1], TYRE, px);
            let (a, b) = if side > 0.0 { (z1 - 0.03, z1 + 0.004) } else { (z0 - 0.004, z0 + 0.03) };
            prism(out, &octagon(along, radius, radius * 0.55), [a, b], HUB, px);
        }
    }
}

/// Where a motor car's windscreen leaves the bonnet and reaches the roof, and where its roof and its cabin end.
struct Form {
    belt: f64,
    bonnet: f64,
    roof: f64,
    screen: f64,
    roof_front: f64,
    roof_back: f64,
    cabin_back: f64,
}

/// A motor car with a bonnet, a cabin and a roof.
fn saloon(out: &mut Vec<Face>, which: Which, f: Form, paint: [f32; 3], px: f64) {
    let m = which.make();
    let (low, half) = (0.62 * m.radius, 0.5 * m.wide);
    let side = [[-m.tail, low], [m.nose, low], [m.nose, f.bonnet], [f.screen, f.bonnet], [f.roof_front, f.roof], [f.roof_back, f.roof], [f.cabin_back, f.belt], [-m.tail, f.belt]];
    wheels(out, [(m.front, m.radius), (-m.back, m.radius)], m.track, px);
    prism(out, &side, [-half, half], paint, px);
    out.push(Face::flat(&[[f.screen - 0.07, f.bonnet + 0.04], [f.roof_front - 0.03, f.roof - 0.10], [f.roof_back + 0.07, f.roof - 0.10], [f.cabin_back + 0.05, f.belt + 0.04]], half + 0.006, GLASS, px));
    out.push(Face::flat(&[[m.nose - 0.16, f.bonnet - 0.17], [m.nose, f.bonnet - 0.17], [m.nose, f.bonnet - 0.05], [m.nose - 0.16, f.bonnet - 0.05]], half + 0.006, LAMP, px));
    out.push(Face::flat(&[[-m.tail, f.belt - 0.20], [-m.tail + 0.14, f.belt - 0.20], [-m.tail + 0.14, f.belt - 0.06], [-m.tail, f.belt - 0.06]], half + 0.006, TAIL, px));
}

/// The pickup: a bed, a cab and a bonnet, each its own shape on the real truck.
fn pickup(out: &mut Vec<Face>, which: Which, px: f64) {
    let m = which.make();
    let (low, belt, bonnet, roof) = (0.62 * m.radius, 1.28, 1.38, 1.92);
    let half = 0.5 * m.wide;
    wheels(out, [(m.front, m.radius), (-m.back, m.radius)], m.track, px);
    prism(out, &[[-m.tail, low], [-0.50, low], [-0.50, belt], [-m.tail, belt]], [-half, half], PAINT, px);
    prism(out, &[[-0.52, low], [m.nose, low], [m.nose, bonnet], [1.30, bonnet], [-0.52, bonnet]], [-half, half], PAINT, px);
    prism(out, &[[-0.50, bonnet - 0.02], [1.28, bonnet - 0.02], [0.86, roof], [-0.42, roof], [-0.50, roof - 0.18]], [-half + 0.03, half - 0.03], PAINT, px);
    out.push(Face::flat(&[[1.14, bonnet + 0.06], [0.80, roof - 0.10], [-0.34, roof - 0.10], [-0.40, bonnet + 0.06]], half + 0.006, GLASS, px));
    out.push(Face::flat(&[[m.nose - 0.18, bonnet - 0.20], [m.nose, bonnet - 0.20], [m.nose, bonnet - 0.06], [m.nose - 0.18, bonnet - 0.06]], half + 0.006, LAMP, px));
    out.push(Face::flat(&[[-m.tail, belt - 0.22], [-m.tail + 0.14, belt - 0.22], [-m.tail + 0.14, belt - 0.06], [-m.tail, belt - 0.06]], half + 0.006, TAIL, px));
}

/// The buggy with its cage of tubes, and the radio car, which is the same at a fortieth of the weight.
fn cage(out: &mut Vec<Face>, which: Which, paint: [f32; 3], px: f64, roof: f64) {
    let m = which.make();
    let (low, belt, half, tube) = (0.55 * m.radius, 2.2 * m.radius, 0.5 * m.wide, 0.14 * m.radius);
    wheels(out, [(m.front, m.radius), (-m.back, m.radius)], m.track, px);
    prism(out, &[[-m.tail, low], [m.nose, low], [m.nose, belt], [0.3 * m.nose, belt], [-m.tail, belt]], [-half * 0.86, half * 0.86], paint, px);
    // Two hoops and the two rails that join them.
    for x in [m.front * 0.25, -m.back * 0.7] {
        let hoop = [[x - tube, belt - 0.02], [x - tube, roof - tube * 2.0], [x - tube * 0.4, roof], [x + tube * 0.4, roof], [x + tube, roof - tube * 2.0], [x + tube, belt - 0.02]];
        for z in [half * 0.8, -half * 0.8] {
            prism(out, &hoop, [z - tube, z + tube], TUBE, px);
        }
    }
    let top = roof - tube * 2.0;
    for z in [half * 0.8, -half * 0.8] {
        prism(out, &[[m.front * 0.25 + tube, top - tube], [-m.back * 0.7 - tube, top - tube], [-m.back * 0.7 - tube, top + tube], [m.front * 0.25 + tube, top + tube]], [z - tube, z + tube], TUBE, px);
    }
    // The seat, seen through the cage.
    prism(out, &[[-m.back * 0.45, belt], [m.front * 0.05, belt], [m.front * 0.05, belt + 1.1 * m.radius], [-m.back * 0.25, belt + 1.1 * m.radius], [-m.back * 0.45, roof - 3.0 * m.radius]], [-half * 0.4, half * 0.4], SEAT, px);
}

/// A kart: an open floor, a nose cone and a seat back. Nothing over the driver but his helmet.
fn kart(out: &mut Vec<Face>, which: Which, px: f64) {
    let m = which.make();
    let (r, half) = (m.radius, 0.5 * m.wide);
    const ORANGE: [f32; 3] = [0.94, 0.19, 0.019];
    wheels(out, [(m.front, 0.72 * r), (-m.back, r)], m.track, px);
    prism(out, &[[-m.tail, 0.5 * r], [m.nose - 0.5 * r, 0.5 * r], [m.nose - 0.5 * r, 1.15 * r], [-m.tail, 1.6 * r]], [-half * 0.62, half * 0.62], ORANGE, px);
    prism(out, &[[m.nose - 0.75 * r, 0.55 * r], [m.nose, 0.6 * r], [m.nose, 0.95 * r], [m.nose - 0.75 * r, 1.15 * r]], [-half * 0.62, half * 0.62], ORANGE, px);
    prism(out, &[[-m.tail + 0.2 * r, 1.5 * r], [-m.tail + 1.3 * r, 1.5 * r], [-m.tail + 1.1 * r, 3.6 * r], [-m.tail + 0.1 * r, 3.6 * r]], [-half * 0.5, half * 0.5], SEAT, px);
    out.push(Face::flat(&octagon(-m.tail + 1.9 * r, 3.2 * r, 0.85 * r), half * 0.3, [0.92, 0.92, 0.90, 1.0], px));
}

/// The airport tug: a low deck with a seat at the back and a wheel to steer by.
fn tug(out: &mut Vec<Face>, which: Which, px: f64) {
    let m = which.make();
    let half = 0.5 * m.wide;
    const YELLOW: [f32; 3] = [0.72, 0.50, 0.02];
    wheels(out, [(m.front, m.radius), (-m.back, m.radius)], m.track, px);
    prism(out, &[[-m.tail, 0.55 * m.radius], [m.nose, 0.55 * m.radius], [m.nose, 0.62], [-m.tail, 0.62]], [-half, half], YELLOW, px);
    prism(out, &[[-m.tail + 0.1, 0.62], [-m.tail + 1.0, 0.62], [-m.tail + 0.8, 1.15], [-m.tail + 0.2, 1.15]], [-half * 0.5, half * 0.5], SEAT, px);
    out.push(Face::flat(&[[-0.1, 0.62], [0.1, 0.62], [0.22, 1.15], [0.14, 1.15]], half * 0.2, [0.30, 0.31, 0.33, 1.0], px));
    out.push(Face::flat(&octagon(0.18, 1.2, 0.26), half * 0.2, [0.03, 0.03, 0.03, 1.0], px));
}

/// The picture of one car, `length` across.
fn draw_car(which: Which, large: bool) -> Rc<[Line]> {
    let m = which.make();
    let px = f64::from(length(which, large)) / (m.nose + m.tail + SA * m.wide + 0.12);
    let mut faces = Vec::new();
    let form = |belt, bonnet, roof, screen, roof_front, roof_back, cabin_back| Form { belt, bonnet, roof, screen, roof_front, roof_back, cabin_back };
    match which {
        Which::Snowmobile => {
            prism(&mut faces,&[[-1.45,0.],[0.2,0.],[0.4,0.38],[-1.5,0.36]],[-0.24,0.24],TYRE,px);
            prism(&mut faces,&[[-1.4,0.36],[1.18,0.34],[1.,0.87],[0.36,1.12],[-0.2,0.69],[-1.4,0.48]],
                [-0.38,0.38],[0.91,0.2,0.01],px);
            for x in [-0.46,0.46] {
                prism(&mut faces,&[[0.25,0.],[1.4,0.],[1.64,0.22],[1.36,0.09],[0.25,0.09]],[x-0.09,x+0.09],TYRE,px);
                prism(&mut faces,&[[0.8,0.05],[0.95,0.05],[0.76,0.55],[0.66,0.55]],[x-0.03,x+0.03],HUB,px);
            }
        }
        Which::Plough => {
            let yellow=[0.99,0.64,0.03];
            wheels(&mut faces,[(m.front,m.radius),(-m.back,m.radius)],m.track,px);
            prism(&mut faces,&[[-3.,0.72],[2.65,0.72],[2.65,1.3],[-3.,1.3]],[-1.,1.],PAINT,px);
            prism(&mut faces,&[[-2.8,1.2],[0.2,1.2],[0.2,2.4],[-3.,2.4]],[-1.2,1.2],yellow,px);
            prism(&mut faces,&[[0.4,1.1],[2.54,1.1],[2.3,2.9],[0.4,2.9]],[-1.2,1.2],yellow,px);
            faces.push(Face::flat(&[[0.7,1.9],[2.26,1.9],[2.1,2.7],[0.7,2.7]],1.21,GLASS,px));
            prism(&mut faces,&[[3.4,1.4],[3.3,0.48],[3.9,0.27],[3.65,1.4]],[-1.65,1.65],yellow,px);
        }
        Which::FireEngine => {
            let lime = super::fire_engine::LIME_YELLOW;
            let chrome = [0.76, 0.79, 0.82];
            let shutter = [0.42, 0.45, 0.48];
            let red = [0.80, 0.04, 0.03];
            // Three axles: front + tandem rear
            for along in [m.front, -1.35, -2.70] {
                for side in [-1.0, 1.0] {
                    let (z0, z1) = (side * m.track * 0.5 - 0.16, side * m.track * 0.5 + 0.16);
                    prism(&mut faces, &octagon(along, m.radius, m.radius), [z0, z1], TYRE, px);
                    let (a, b) = if side > 0.0 { (z1 - 0.03, z1 + 0.005) } else { (z0 - 0.005, z0 + 0.03) };
                    prism(&mut faces, &octagon(along, m.radius, m.radius * 0.55), [a, b], HUB, px);
                }
            }
            // Apparatus body + crew cab
            prism(&mut faces, &[[-4.55, 0.72], [1.22, 0.72], [1.22, 2.86], [-4.55, 2.86]], [-1.24, 1.24], lime, px);
            prism(&mut faces, &[[1.28, 1.08], [3.52, 1.08], [3.36, 2.98], [1.28, 2.98]], [-1.24, 1.24], lime, px);
            // Chrome front bumper & rear tailboard
            prism(&mut faces, &[[3.44, 0.56], [3.74, 0.56], [3.74, 0.94], [3.44, 0.94]], [-1.26, 1.26], chrome, px);
            prism(&mut faces, &[[-4.94, 0.56], [-4.50, 0.56], [-4.50, 0.72], [-4.94, 0.72]], [-1.26, 1.26], chrome, px);
            // Roller shutter lockers, cab glass, ladder, roof beacons & cannon
            faces.push(Face::flat(&[[1.46, 1.96], [3.44, 1.96], [3.32, 2.80], [1.46, 2.80]], 1.25, GLASS, px));
            faces.push(Face::flat(&[[-3.26, 1.32], [-0.82, 1.32], [-0.82, 2.52], [-3.26, 2.52]], 1.25, [shutter[0], shutter[1], shutter[2], 1.0], px));
            faces.push(Face::flat(&[[-4.42, 0.78], [-3.52, 0.78], [-3.52, 2.52], [-4.42, 2.52]], 1.25, [shutter[0], shutter[1], shutter[2], 1.0], px));
            prism(&mut faces, &[[-4.45, 2.26], [0.95, 2.26], [0.95, 2.66], [-4.45, 2.66]], [1.26, 1.34], chrome, px);
            prism(&mut faces, &[[2.92, 3.00], [3.18, 3.00], [3.18, 3.24], [2.92, 3.24]], [-0.95, 0.95], red, px);
            prism(&mut faces, &[[0.44, 2.92], [1.48, 3.44], [1.42, 3.58], [0.44, 3.30]], [-0.08, 0.08], chrome, px);
        }
        Which::Truck => pickup(&mut faces, which, px),
        Which::Kart => kart(&mut faces, which, px),
        Which::Buggy => cage(&mut faces, which, [0.62, 0.36, 0.015], px, 1.86),
        Which::Jade => saloon(&mut faces, which, form(1.15, 1.05, 1.72, 1.05, 0.55, -2.1, -2.2), [0.012, 0.156, 0.103], px),
        Which::Coupe => saloon(&mut faces, which, form(0.98, 0.95, 1.32, 0.75, 0.15, -0.9, -1.9), [0.41, 0.013, 0.024], px),
        Which::Rally => saloon(&mut faces, which, form(1.02, 0.95, 1.42, 0.85, 0.35, -1.75, -1.9), [0.81, 0.795, 0.72], px),
        Which::Flux => cage(&mut faces, which, [0.81, 0.87, 0.19], px, 1.62),
        Which::Arc => saloon(&mut faces, which, form(1.10, 1.02, 1.66, 1.00, 0.45, -2.0, -2.15), [0.32, 0.67, 0.74], px),
        Which::Tourer => saloon(&mut faces, which, form(1.05, 0.98, 1.58, 0.95, 0.45, -1.95, -2.1), [0.06, 0.22, 0.21], px),
        Which::Odyssey => cage(&mut faces, which, [0.81, 0.87, 0.19], px, 2.3 * m.radius),
        Which::Tug => tug(&mut faces, which, px),
    }
    // The ground it stands on, so that it reads on snow and on dark ground alike.
    let ground = [[-m.tail - 0.1, 0.0, -0.5 * m.wide], [m.nose + 0.1, 0.0, -0.5 * m.wide], [m.nose + 0.1, 0.0, 0.5 * m.wide], [-m.tail - 0.1, 0.0, 0.5 * m.wide]].map(|p| seen(p, px));
    faces.push(Face { pts: ground.to_vec(), ink: SHADOW, near: -100.0 });
    faces.sort_by(|a, b| a.near.total_cmp(&b.near));
    let mut out = Vec::new();
    for face in &faces {
        fill(&mut out, face);
    }
    out.into()
}

/// How the strip is laid out in a band: the box it fills, the middle of the one in hand, how many cars it shows, and the width
/// of each car's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub box_: [f32; 4],
    pub mid: f32,
    pub count: usize,
    pub cell: f32,
    pub k: f32,
}

/// How tall the strip is, and how wide the place of one car, before `k`.
pub const TALL: f32 = 160.0;
const CELL: f32 = 214.0;

/// Where the strip goes in a band, left, top, right and bottom. Between the map and the speed (`dials` in from each side) it
/// lies along the foot, under the car. On glass it lies along the top, in the sky: the foot of a phone belongs to the thumbs,
/// the radio and the door. Five cars, or three in a narrow band, each large enough to know from a couch.
pub fn layout([left, top, right, bottom]: [f32; 4], dials: f32, glass: bool, device: Device) -> Layout {
    // A phone's points are worth nearly three of these units.
    let k = if glass { 1.15 } else if bottom - top < HEIGHT - 1.0 { 0.74 } else { 1.0 };
    let ends = if device == Device::Touch { 0.0 } else { sheet::cap_width(caps(device)[0].0, 1.0).max(sheet::cap_width(back_cap(device).0, 1.0)) + 22.0 };
    let need = |count: usize| count as f32 * CELL + 2.0 * ends + 12.0;
    let (x0, x1, y0) = if glass {
        // Clear of MENU in the top left corner and of CAR and MAP in the top right, or under them where they leave no room.
        let (x0, x1) = (left + 420.0, right - 700.0);
        if x1 - x0 >= need(3) * k { (x0, x1, top + 16.0) } else { (left + 40.0, right - 40.0, top + 150.0) }
    } else {
        (left + dials, right - dials, bottom - 8.0 - TALL * k)
    };
    let count = if x1 - x0 >= 0.9 * need(5) * k { 5 } else { 3 };
    let k = k.min((x1 - x0) / need(count));
    let (wide, mid) = (need(count) * k, 0.5 * (x0 + x1));
    let y0 = if glass { y0 } else { bottom - 8.0 - TALL * k };
    Layout { box_: [mid - 0.5 * wide, y0, mid + 0.5 * wide, y0 + TALL * k], mid, count, cell: CELL * k, k }
}

/// Where in the strip a car `away` places from the one in hand stands: its middle, and the lowest that any of it comes.
pub fn spot(strip: &Layout, away: isize) -> [f32; 2] {
    [strip.mid + away as f32 * strip.cell, strip.box_[3] - 46.0 * strip.k]
}

/// Which car a thumb came down on in the strip: how many places it is from the one in hand, or nothing if it is off the strip.
pub fn picked(strip: &Layout, [x, y]: [f32; 2]) -> Option<isize> {
    let [x0, y0, x1, y1] = strip.box_;
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return None;
    }
    let half = (strip.count / 2) as isize;
    Some((((x - strip.mid) / strip.cell).round() as isize).clamp(-half, half))
}

/// The strip of cars, with the one in hand in the middle and larger, its name and what it is good at. `device` is whose strip
/// it is, for the caps at its two ends. Gives where everything is, for a thumb on glass.
pub fn draw_strip(o: &mut Overlay, band: [f32; 4], dials: f32, glass: bool, device: Device, which: Which, cars: &Strip) -> Layout {
    let strip = layout(band, dials, glass, device);
    let k = strip.k;
    let [x0, y0, x1, y1] = strip.box_;
    sheet::card(o, [x0, y0], [x1 - x0, y1 - y0]);
    // The one in hand stands in a lit place, so that the eye falls on it first: a wash of gold.
    o.panel([strip.mid - 0.5 * strip.cell, y0 + 6.0 * k], [strip.cell, y1 - y0 - 12.0 * k], 10.0 * k, [GOLD[0], GOLD[1], GOLD[2], 0.22]);
    let half = (strip.count / 2) as isize;
    for n in -half..=half {
        put(o, &picture(cars.offset(which, n), n == 0), spot(&strip, n), k);
    }
    let (size, gap, y) = (26.0 * k, 16.0 * k, y1 - 16.0 * k);
    let (name, good) = (name(which), good(which));
    let left = strip.mid - 0.5 * (Overlay::as_written_width(name, size) + gap + Overlay::as_written_width(good, size));
    o.text(name, [left, y], Align::Left, size, WHITE);
    o.text(good, [left + Overlay::text_width(name, size) + gap, y], Align::Left, size, GOLD);
    // The caps that go back and on, at the two ends.
    if device != Device::Touch {
        let (on, cross) = caps(device)[0];
        let back = back_cap(device);
        let y = 0.5 * (y0 + y1) - 20.0 * k;
        sheet::cap(o, [x0 + 10.0 * k, y], k, back.0, back.1);
        sheet::cap(o, [x1 - 10.0 * k - sheet::cap_width(on, k), y], k, on, cross);
    }
    strip
}

/// How far a car may be moved along its way, and across, to find room.
const ALONG: [f64; 13] = [0.0, 0.4, -0.4, 0.9, -0.9, 1.5, -1.5, 2.5, -2.5, 5.0, -5.0, 9.0, -9.0];
const ACROSS: [f64; 5] = [0.0, 0.3, -0.3, 0.6, -0.6];

/// How deep one box is inside another, metres: nought when they are clear of each other.
pub fn inside(a: &Solid, b: &Solid) -> f64 {
    let axes = |s: &Solid| {
        let (sn, cs) = sin_cos(s.heading);
        [[sn, cs], [cs, -sn]]
    };
    let span = |s: &Solid, [ux, uz]: [f64; 2]| {
        let (sn, cs) = sin_cos(s.heading);
        let reach = (ux * sn + uz * cs).abs() * s.half[1] + (ux * cs - uz * sn).abs() * s.half[0];
        let mid = ux * s.at[0] + uz * s.at[1];
        (mid - reach, mid + reach)
    };
    let overlaps = |axis: [f64; 2]| {
        let (a0, a1) = span(a, axis);
        let (b0, b1) = span(b, axis);
        a1.min(b1) - a0.max(b0)
    };
    [axes(a), axes(b)].into_iter().flatten().map(overlaps).fold(f64::INFINITY, f64::min)
}

/// Whether two boxes on the ground share any ground.
pub fn touching(a: &Solid, b: &Solid) -> bool {
    inside(a, b) > 0.02
}

/// Another car where this one stands, at the same angle to the ground and never under it. The same spot if nothing is in the
/// way, else the nearest spot along its way and beside it that is clear of `about` and of whatever stands round about there.
/// Failing all of them, on the nearest road; and failing that, the nearest spot of all, measured by how far it is into what
/// stands there. Its speed is left to the caller.
pub fn set_down(from: &Car, to: Which, land: &dyn Land, about: &[Solid], taken: &[[f64; 2]]) -> Car {
    let make = to.make();
    let heading = from.att.forward().heading();
    let (s, c) = sin_cos(heading);
    // Keep the lie of the old car on a slope, but not a lean, a roll or a car on its roof.
    // A short sled can pitch freely over a bump. Set the longer vehicle
    // on the local plane instead of carrying that pitch to its far axle.
    let up = if std::ptr::eq(from.make,Which::Snowmobile.make()) {
        let mut near=Near::default();
        near.look(from.pos,land);
        near.footing([from.pos.x,from.pos.z],from.floor().y,land,None).normal
    } else {from.att.up()};
    let att = if up.y > 0.9 { Quat::look(v3(s, 0.0, c), up.unit()) } else { Quat::from_heading_pitch_bank(heading, 0.0, 0.0) };
    let floor = from.floor().y;
    // Where each wheel touches the ground as the car stands on its springs, seen from the middle of the new car, and its
    // underside a hand over that.
    let feet: [V3; 4] = std::array::from_fn(|i| att.rotate(make.mount(i)) - V3::UP * make.hangs());
    let belly = att.rotate(v3(0.0, 0.25 - make.high, 0.0));
    let clear_of = |solid: &Solid, low: f64| low < solid.top - 0.05 && (solid.who != 2 || !taken.iter().any(|t| sq(t[0] - solid.at[0]) + sq(t[1] - solid.at[1]) < 1.0));
    let mut tries: Vec<([f64; 2], f64)> = ALONG.into_iter().flat_map(|a| ACROSS.into_iter().map(move |b| [a, b]))
        .map(|[along, across]| ([s * along + c * across, c * along - s * across], along * along + across * across)).collect();
    if let Some((on, _, _)) = super::highway::snap_to_road([from.pos.x, from.pos.z], heading, land) {
        tries.push(([on[0] - from.pos.x, on[1] - from.pos.z], f64::MAX));
    }
    tries.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut best: Option<(f64, Car)> = None;
    for ([dx, dz], _) in tries {
        let at = [from.pos.x + dx, from.pos.z + dz];
        let mut near = Near::default();
        near.look(v3(at[0], 0.0, at[1]), land);
        let ground = |p: V3| near.footing([at[0] + p.x, at[1] + p.z], floor, land, None).height;
        // Every wheel on or over its own ground, and the underside over the middle: the highest of them all. It stands there
        // as it will stand, so that it does not drop and bounce.
        let low = feet.iter().map(|p| ground(*p) - p.y).fold(ground(belly) - belly.y, f64::max) - make.high;
        let mut car = Car::new(make, at, heading, low);
        (car.att, car.pos) = (att, v3(at[0], low + make.high, at[1]));
        // The wheel stays where the hand has it: a car that begins from the middle takes its time to turn again.
        let steer = from.steer.clamp(-make.most_turn, make.most_turn);
        car.steer = steer;
        // And each wheel is where it touches on this slope, for the picture before the springs have been asked.
        for (wheel,foot) in car.wheels.iter_mut().zip(feet) {
            wheel.turned = steer;
            wheel.at = car.pos + foot;
        }
        let box_ = car_solid(&car);
        let into = near.rails_at(low).chain(&near.solids).chain(about).filter(|solid| clear_of(solid, low)).map(|solid| inside(&box_, solid)).fold(0.0, f64::max);
        if into <= 0.02 {
            return car;
        }
        if best.as_ref().is_none_or(|(was, _)| into < *was) {
            best = Some((into, car));
        }
    }
    // Nowhere clear: the nearest road, as before, and failing that the spot with the least in the way.
    super::highway::snap_to_road([from.pos.x, from.pos.z], heading, land).map_or_else(
        || best.map_or_else(|| Car::new(make, [from.pos.x, from.pos.z], heading, floor), |(_, car)| car),
        |(at, heading, y)| Car::new(make, at, heading, y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_goes_round_from_the_pickup_and_the_snowmobile_is_last() {
        assert_eq!(ORDER[ORDER.len() - 1], Which::Tug);
        assert_eq!(step(Which::Tug, Way::On), Which::Snowmobile);
        assert_eq!(step(Which::Snowmobile, Way::On), Which::Truck);
        for which in RING {
            assert_eq!(step(which, Way::On), which.next());
            assert_eq!(step(step(which, Way::On), Way::Back), which);
            assert_eq!(away(which, RING.len() as isize), which);
            assert!(RING.iter().filter(|w| **w == which).count() == 1);
            assert!(matches!(good(which), "FAST" | "SNOW" | "DIRT" | "SMALL"));
        }
    }

    #[test]
    fn every_picture_is_made_once_and_stands_on_its_line() {
        for which in RING {
            for large in [false, true] {
                let lines = picture(which, large);
                assert!(lines.len() > 100, "{which:?}");
                // The ground line is under the middle of the car; what is nearer the eye falls a little below it.
                assert!(lines.iter().all(|(a, b, _, ink)| ink == &SHADOW || a[1] <= 0.16 * length(which, large) && b[1] <= 0.16 * length(which, large)), "{which:?} hangs under the ground");
                assert!(lines.iter().all(|(a, b, _, _)| a[0].abs() <= length(which, large) && b[0].abs() <= length(which, large)), "{which:?} is longer than it says");
                assert!(Rc::ptr_eq(&lines, &picture(which, large)), "drawn again");
            }
        }
    }

    #[test]
    fn the_strip_shows_an_odd_number_with_the_car_in_hand_in_the_middle() {
        for wide in [640.0, 1280.0, 1920.0, 2340.0] {
            for device in [Device::Keyboard, Device::Pad, Device::Touch] {
                let strip = layout([0.0, 0.0, wide, HEIGHT], if wide < 1000.0 { 40.0 } else { 200.0 }, wide > 2000.0, device);
                assert!(strip.k > 0.7, "{wide} {device:?}: too small to know a car by: {}", strip.k);
                assert!(strip.count % 2 == 1 && (3..=RING.len()).contains(&strip.count), "{wide} {device:?}");
                assert!(strip.box_[0] >= 0.0 && strip.box_[2] <= wide && strip.box_[3] <= HEIGHT, "{wide} {device:?}");
                for n in [0isize, 1, -1] {
                    assert_eq!(picked(&strip, spot(&strip, n)), Some(n), "{wide} {device:?} {n}");
                }
            }
        }
    }

    #[test]
    fn two_boxes_share_ground_only_when_one_is_inside_the_other_on_every_axis() {
        let a = Solid { at: [0.0, 0.0], heading: 0.0, half: [1.0, 2.5], top: 1.8, vel: V3::ZERO, who: 0 };
        // End to end along its long side: five metres from middle to middle is touching, and a little more is not.
        assert!(inside(&a, &Solid { at: [0.0, 4.9], ..a }) > 0.09);
        assert!(!touching(&a, &Solid { at: [0.0, 5.1], ..a }));
        // Side by side.
        assert!(touching(&a, &Solid { at: [1.9, 0.0], ..a }));
        assert!(!touching(&a, &Solid { at: [2.1, 0.0], ..a }));
        // Crossed like a plus: no corner of either is inside the other.
        let (s, c) = (2f64.sqrt() * 0.5, 2f64.sqrt() * 0.5);
        let cross = Solid { at: [0.0, 0.0], heading: guns_core::math::atan2(s, c), half: [1.0, 4.0], ..a };
        assert!(a.corners().into_iter().all(|p| cross.holds(p).is_none()) && cross.corners().into_iter().all(|p| a.holds(p).is_none()));
        assert!(touching(&a, &cross));
        assert!(!touching(&a, &Solid { at: [5.0, 5.0], ..cross }));
    }
}
