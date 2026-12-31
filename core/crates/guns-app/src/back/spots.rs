//! The apron at Elmendorf where it all happens, and who else is parked on it. The three goes are data.

use super::body::{BEHIND, Body, Thing};
use crate::land::Land;
use guns_core::math::{exp, sin, sin_cos};
use guns_core::units::deg;
use guns_core::{JetFrame, JetId, JetKind, Quat, Side, V3, v3};
use guns_render::land::Visitor;

/// The middle of the apron, east and north, from the public map; and the way a parked aircraft faces there, with a
/// hangar behind its tail.
const APRON: [f64; 2] = [-35_256.0, -5_983.0];
pub(crate) const FACES: f64 = 171.7;

/// Where the main wheels should stop. All places are in metres: ahead of the mark as the aircraft faces, and to the
/// pilot's right.
#[derive(Clone, Copy, Debug)]
pub struct Go {
    pub name: &'static str,
    /// From the middle of the apron.
    mark: [f64; 2],
    /// Where it begins, and how much its nose is off to the right, degrees.
    from: [f64; 2],
    off: f64,
    pub cart: bool,
}

pub const GOES: [Go; 3] = [
    Go { name: "SPOT TWO", mark: [-28.0, -70.0], from: [50.0, 5.0], off: 0.0, cart: false },
    Go { name: "SPOT FOUR", mark: [-28.0, 45.0], from: [62.0, 9.0], off: -4.0, cart: false },
    Go { name: "SPOT TWO AGAIN", mark: [-28.0, -70.0], from: [64.0, 6.0], off: 2.0, cart: true },
];

/// Others on the apron: what, and where from its middle. One of ours, and three small ones that are in the way.
const PARKED: [(JetKind, [f64; 2]); 4] = [
    (JetKind::OpenAirlifter, [-28.0, 114.0]),
    (JetKind::F15EX, [-33.0, 2.6]),
    (JetKind::F15EX, [-33.0, -15.5]),
    (JetKind::F15EX, [-33.0, -111.9]),
];
/// The light cart, from the mark: out to one side, where the outer engine on the left has to pass. Whoever looks straight
/// back sees it slide out of the picture.
const CART: [f64; 2] = [6.0, -22.5];
/// Three cones across the line behind the mark. With the wheels on it the end of the ramp is this far short of them, metres,
/// and whoever stands there can only just see their tops.
pub const SHORT: f64 = 3.6;
const CONES: [[f64; 2]; 3] = [[-15.9 - SHORT, -1.7], [-15.9 - SHORT, 0.0], [-15.9 - SHORT, 1.7]];

pub(crate) fn on_the_apron([ahead, right]: [f64; 2]) -> [f64; 2] {
    let (s, c) = sin_cos(deg(FACES));
    [APRON[0] + s * ahead + c * right, APRON[1] + c * ahead - s * right]
}

impl Go {
    fn place(&self, [ahead, right]: [f64; 2]) -> [f64; 2] {
        on_the_apron([self.mark[0] + ahead, self.mark[1] + right])
    }
    pub fn begin(&self) -> Body {
        Body::new(self.place(self.from), deg(FACES + self.off))
    }
    /// The main wheels have left the paving.
    pub fn on_grass(&self, body: &Body) -> bool {
        let [ahead, right] = self.off(body).0;
        (self.mark[0] + ahead).abs() > 72.0 || (self.mark[1] + right).abs() > 156.0
    }
    /// Where the main wheels are from the mark, ahead and right, metres, and how far the nose is off, radians.
    pub fn off(&self, body: &Body) -> ([f64; 2], f64) {
        let (s, c) = sin_cos(deg(FACES));
        let mark = self.place([0.0; 2]);
        let d = [body.at[0] - mark[0], body.at[1] - mark[1]];
        ([d[0] * s + d[1] * c, d[0] * c - d[1] * s], body.heading - deg(FACES))
    }
    /// The painted line and the bar across it where the main wheels stop, and where the tail will be.
    pub fn paint(&self) -> [[[f64; 2]; 2]; 2] {
        [[[60.0, 0.0], [-BEHIND, 0.0]], [[0.0, -5.0], [0.0, 5.0]]].map(|line| line.map(|p| self.place(p)))
    }

    pub fn things(&self) -> Vec<Thing> {
        let mut all: Vec<Thing> = PARKED.iter().map(|(kind, at)| {
            let line = |a: [f64; 2], b: [f64; 2], thick: f64| ([a, b].map(|p| on_the_apron([at[0] + p[0], at[1] + p[1]])), thick);
            match kind {
                JetKind::F15EX => Thing { name: "the parked jet", lines: vec![line([9.0, 0.0], [-8.6, 0.0], 0.6), line([-0.5, -6.3], [-0.5, 6.3], 0.5), line([-3.6, -6.3], [-3.6, 6.3], 0.5), line([-8.0, -4.0], [-8.0, 4.0], 0.6)] },
                _ => Thing { name: "the other C-17", lines: vec![line([25.0, 0.0], [-26.0, 0.0], 3.0), line([4.0, 0.0], [-5.0, -25.4], 0.5), line([4.0, 0.0], [-5.0, 25.4], 0.5), line([-26.0, -9.6], [-26.0, 9.6], 0.5)] },
            }
        }).collect();
        if self.cart {
            all.push(Thing { name: "the light cart", lines: vec![([self.place(CART); 2], 0.9)] });
        }
        all
    }

    /// The aircraft that stand about, for the picture.
    /// One that has just been touched, by name and so many seconds ago, rocks on its wheels.
    pub fn others(&self, land: &dyn Land, touched: Option<(&str, f64)>) -> Vec<JetFrame> {
        let right = self.mark[1];
        PARKED.iter().enumerate().map(|(i, (kind, at))| {
            let [x, z] = on_the_apron(*at);
            let high = if *kind == JetKind::F15EX { crate::runway::standing(0.0) } else { super::body::STANDS };
            // The one beside the wing that is nearest.
            let mine = touched.filter(|(name, _)| (*name == "the parked jet") == (*kind == JetKind::F15EX) && *name != "the light cart" && (at[1] - right).abs() < 80.0);
            let lean = mine.map_or(0.0, |(_, t)| deg(3.0) * exp(-1.3 * t) * sin(4.4 * t));
            let mut jet = JetFrame { id: JetId(70 + i as u32), side: Side::Friend, kind: *kind, pos: v3(x, land.height(x, z) + high, z), att: Quat::from_heading_pitch_bank(deg(FACES), 0.0, lean), on_ground: true, running: 0.0, ..Default::default() };
            jet.surfaces.gear = 1.0;
            jet
        }).collect()
    }

    /// The cones, and the cart, whose mast is not what it was once it has been hit.
    pub fn visitors(&self, hit: bool) -> Vec<Visitor> {
        let cart = Visitor { name: if hit { "light cart leaning" } else { "light cart" }, at: self.place(CART), heading: deg(FACES + 40.0), room: 4.0 };
        let cones = CONES.map(|at| Visitor { name: "cone", at: self.place(at), heading: 0.0, room: 1.0 });
        cones.into_iter().chain(self.cart.then_some(cart)).collect()
    }
}

/// Ground under a place.
pub fn ground(land: &dyn Land, [x, z]: [f64; 2]) -> V3 {
    v3(x, land.height(x, z), z)
}
