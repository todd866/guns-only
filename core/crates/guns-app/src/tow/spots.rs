//! The apron, who stands on it, and the yellow line. The same apron as in back/spots.rs, on another day.

use super::body::Thing;
use crate::back::spots::on_the_apron;
use crate::back::spots::FACES;
use crate::land::Land;
use guns_core::math::sq;
use guns_core::units::deg;
use guns_core::{JetFrame, JetId, JetKind, Quat, Side, V3, v3};
use guns_render::land::Visitor;

/// Ahead of the middle of the apron and to the right of it, and which way it faces against the apron, degrees.
type Spot = ([f64; 2], f64);

/// Where the jet stands at first: between its main wheels.
pub const FROM: Spot = ([12.0, 58.0], 180.0);
/// Where its nose wheel should stop, on the bar of the line.
pub const MARK: Spot = ([22.0, -36.0], 0.0);
/// The corners of the line that its nose wheel goes along, and how far round they are.
const LINE: [[f64; 2]; 4] = [[6.0, 58.0], [-40.0, 58.0], [-40.0, -36.0], MARK.0];
const ROUND: f64 = 13.0;

const PARKED: [(JetKind, Spot); 5] = [
    (JetKind::F15EX, ([15.9, -58.6], 0.0)),
    (JetKind::F15EX, ([15.9, -13.4], 0.0)),
    (JetKind::F15EX, ([15.9, 10.0], 0.0)),
    (JetKind::F15EX, ([13.0, 82.5], 180.0)),
    (JetKind::OpenAirlifter, ([16.0, -112.0], 0.0)),
];
/// A light cart that was not there yesterday, by the inside of the second corner, and a fire engine that is always there.
const CART: [f64; 2] = [-27.5, -21.5];
const ENGINE: Spot = ([-61.0, 12.0], 90.0);

pub fn heading(of: &Spot) -> f64 {
    deg(FACES + of.1)
}
pub fn place(of: &Spot) -> [f64; 2] {
    on_the_apron(of.0)
}

/// The line, a point every metre.
pub fn line() -> Vec<[f64; 2]> {
    let mut points = vec![LINE[0]];
    for k in 1..LINE.len() - 1 {
        let (a, b, c) = (LINE[k - 1], LINE[k], LINE[k + 1]);
        let toward = |p: [f64; 2]| { let d = [p[0] - b[0], p[1] - b[1]]; let long = (d[0] * d[0] + d[1] * d[1]).sqrt(); [b[0] + d[0] / long * ROUND, b[1] + d[1] / long * ROUND] };
        let (from, to) = (toward(a), toward(c));
        points.extend((0..=16).map(|i| {
            let t = f64::from(i) / 16.0;
            let mix = |p: [f64; 2], q: [f64; 2]| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
            mix(mix(from, b), mix(b, to))
        }));
    }
    points.push(LINE[3]);
    let mut out = vec![on_the_apron(points[0])];
    for pair in points.windows(2) {
        let long = (sq(pair[1][0] - pair[0][0]) + sq(pair[1][1] - pair[0][1])).sqrt();
        let parts = long.ceil().max(1.0) as usize;
        out.extend((1..=parts).map(|k| { let t = k as f64 / parts as f64; on_the_apron([pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * t]) }));
    }
    out
}

/// The way of a tug that leaves the nose wheel on its mark: the line, and as far beyond it as the bar is long.
pub fn beyond() -> Vec<[f64; 2]> {
    let mut all = line();
    all.push(on_the_apron([MARK.0[0] + 6.6, MARK.0[1]]));
    all
}

/// For whoever wants to see what happens: past the light cart with a wing in it.
pub fn into_the_cart() -> Vec<[f64; 2]> {
    [[6.0, 58.0], [-22.0, 57.0], [-32.5, 44.0], [-32.5, -60.0]].map(on_the_apron).to_vec()
}

pub fn things() -> Vec<Thing> {
    let mut all: Vec<Thing> = PARKED.iter().map(|(kind, spot)| {
        let turn = spot.1.to_radians();
        let (s, c) = turn.sin_cos();
        let line = |a: [f64; 2], b: [f64; 2], thick: f64| ([a, b].map(|[ahead, right]| on_the_apron([spot.0[0] + c * ahead - s * right, spot.0[1] + s * ahead + c * right])), thick);
        match kind {
            JetKind::F15EX => Thing { name: "the parked jet", lines: vec![line([10.2, 0.0], [-8.4, 0.0], 0.6), line([1.5, -2.4], [-2.3, -6.6], 0.3), line([1.5, 2.4], [-2.3, 6.6], 0.3), line([-2.3, -6.6], [-3.9, -6.6], 0.2), line([-2.3, 6.6], [-3.9, 6.6], 0.2), line([-8.0, -4.2], [-8.0, 4.2], 0.4)] },
            _ => Thing { name: "the C-17", lines: vec![line([25.0, 0.0], [-26.0, 0.0], 3.0), line([4.0, 0.0], [-5.0, -25.4], 0.5), line([4.0, 0.0], [-5.0, 25.4], 0.5), line([-26.0, -9.6], [-26.0, 9.6], 0.5)] },
        }
    }).collect();
    all.push(Thing { name: "the light cart", lines: vec![([on_the_apron(CART); 2], 0.9)] });
    let ([a, r], _) = ENGINE;
    all.push(Thing { name: "the fire engine", lines: vec![([on_the_apron([a, r - 5.0]), on_the_apron([a, r + 5.0])], 1.5)] });
    all
}

pub fn others(land: &dyn Land) -> Vec<JetFrame> {
    PARKED.iter().enumerate().map(|(i, (kind, spot))| {
        let [x, z] = place(spot);
        let high = if *kind == JetKind::F15EX { crate::runway::standing(0.0) } else { crate::back::body::STANDS };
        let mut jet = JetFrame { id: JetId(80 + i as u32), side: Side::Friend, kind: *kind, pos: v3(x, land.height(x, z) + high, z), att: Quat::from_heading_pitch_bank(heading(spot), 0.0, 0.0), on_ground: true, running: 0.0, ..Default::default() };
        jet.surfaces.gear = 1.0;
        jet
    }).collect()
}

pub fn visitors(hit: bool) -> Vec<Visitor> {
    vec![
        Visitor { name: if hit { "light cart leaning" } else { "light cart" }, at: on_the_apron(CART), heading: deg(FACES + 130.0), room: 4.0 },
        Visitor { name: "fire engine", at: place(&ENGINE), heading: heading(&ENGINE), room: 7.0 },
    ]
}

/// The bar across the end of the line.
pub fn bar() -> [V3; 2] {
    [-2.0, 2.0].map(|r| { let [x, z] = on_the_apron([MARK.0[0], MARK.0[1] + r]); v3(x, 0.0, z) })
}
