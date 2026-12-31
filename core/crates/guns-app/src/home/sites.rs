//! Real Anchorage / Sand Lake neighbourhood places for the house, the tackle shop, and the wooden
//! fishing dock, plus exact local-to-world transforms and collision boxes matching `homestead.rs`.

use crate::wheels::under::Solid;
use guns_core::math::{cos, sin, sin_cos, sq};
use guns_core::units::deg;
use guns_core::{Quat, V3, v3};
use guns_render::models::living::homestead::{
    self, DOCK_DECK_Y, DOCK_END_Z, DOCK_HALF_X, DOCK_START_Z, HOUSE_FLOOR, HOUSE_FURNITURE, HOUSE_HALF_X,
    HOUSE_BACK_Z, HOUSE_FRONT_Z, HOUSE_WALLS, SHOP_BACK_Z, SHOP_FIXTURES, SHOP_FLOOR, SHOP_FRONT_Z,
    SHOP_HALF_X, SHOP_WALLS,
};

/// A placed structure or dock on the Alaska map.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub name: &'static str,
    /// Origin on the map (east, north), metres from the middle of `ALASKA`.
    pub at: [f64; 2],
    /// Compass heading of local +Z (front door / dock outward), degrees.
    pub heading_deg: f64,
    /// Nearby road-side parking spot for the pickup truck (east, north) and heading, degrees.
    pub park: [f64; 2],
    pub park_heading_deg: f64,
}

/// Verified flat, dry, OSM-building-free lot on the Sand Lake neighbourhood street (~205 m east of the tackle shop).
pub const HOUSE_SITE: Site = Site {
    name: "HOME",
    at: [-43_430.5, -18_945.8],
    heading_deg: 180.0,
    park: [-43_424.5, -18_958.2],
    park_heading_deg: 270.0,
};

/// Verified flat, dry, OSM-building-free lot along the same street between the house and the lake.
pub const SHOP_SITE: Site = Site {
    name: "TACKLE SHOP",
    at: [-43_635.8, -18_938.0],
    heading_deg: 180.0,
    park: [-43_635.8, -18_951.5],
    park_heading_deg: 270.0,
};

/// Verified south shore of the Sand Lake basin with ~480 m of open water due north (`0 deg`).
pub const DOCK_SITE: Site = Site {
    name: "LAKE DOCK",
    at: [-43_844.8, -18_928.0],
    heading_deg: 0.0,
    park: [-43_844.8, -18_935.0],
    park_heading_deg: 0.0,
};

/// A rigid 3D frame on the terrain surface (yaw-only, matching `homestead.rs` models).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub origin: V3,
    pub heading: f64,
    pub att: Quat,
}

impl Placement {
    pub fn new(at: [f64; 2], ground_y: f64, heading_deg: f64) -> Placement {
        let heading = deg(heading_deg);
        Placement {
            origin: v3(at[0], ground_y, at[1]),
            heading,
            att: Quat::from_heading_pitch_bank(heading, 0.0, 0.0),
        }
    }

    /// Local (+X right, +Y up, +Z front) to world coordinates.
    pub fn world(&self, local: V3) -> V3 {
        let (s, c) = sin_cos(self.heading);
        // Left-handed: forward = (sin h, 0, cos h), right = (cos h, 0, -sin h).
        v3(
            self.origin.x + local.x * c + local.z * s,
            self.origin.y + local.y,
            self.origin.z - local.x * s + local.z * c,
        )
    }

    /// World coordinates to local (+X right, +Y up, +Z front).
    pub fn local(&self, world: V3) -> V3 {
        let dx = world.x - self.origin.x;
        let dz = world.z - self.origin.z;
        let (s, c) = sin_cos(self.heading);
        v3(dx * c - dz * s, world.y - self.origin.y, dx * s + dz * c)
    }

    /// Convert a `homestead::Box` into a collision [`Solid`] in world space.
    pub fn solid_box(&self, b: homestead::Box) -> Solid {
        let mid_local = v3(
            0.5 * f64::from(b[0][0] + b[1][0]),
            0.0,
            0.5 * f64::from(b[0][2] + b[1][2]),
        );
        let w = self.world(mid_local);
        Solid {
            at: [w.x, w.z],
            heading: self.heading,
            half: [
                0.5 * f64::from(b[1][0] - b[0][0]).abs(),
                0.5 * f64::from(b[1][2] - b[0][2]).abs(),
            ],
            top: self.origin.y + f64::from(b[1][1]),
            vel: V3::ZERO,
            who: 0,
        }
    }

    /// Whether a world position is inside the house's interior footprint.
    pub fn inside_house(&self, world: V3) -> bool {
        let p = self.local(world);
        p.x.abs() < f64::from(HOUSE_HALF_X) + 0.15
            && p.z > f64::from(HOUSE_BACK_Z) - 0.15
            && p.z < f64::from(HOUSE_FRONT_Z) + 0.15
    }

    /// Whether a world position is on the house porch or floor slab.
    pub fn on_house_pad(&self, world: V3) -> bool {
        let p = self.local(world);
        let in_house = p.x.abs() < f64::from(HOUSE_HALF_X) + 0.25
            && p.z > f64::from(HOUSE_BACK_Z) - 0.25
            && p.z < f64::from(HOUSE_FRONT_Z) + 0.25;
        let on_porch = p.x.abs() < 2.75 && p.z >= f64::from(HOUSE_FRONT_Z) && p.z < f64::from(HOUSE_FRONT_Z) + 2.65;
        in_house || on_porch
    }

    /// Whether a world position is inside the tackle shop's interior footprint.
    pub fn inside_shop(&self, world: V3) -> bool {
        let p = self.local(world);
        p.x.abs() < f64::from(SHOP_HALF_X) + 0.15
            && p.z > f64::from(SHOP_BACK_Z) - 0.15
            && p.z < f64::from(SHOP_FRONT_Z) + 0.15
    }

    /// Whether a world position is on the tackle shop floor or front porch.
    pub fn on_shop_pad(&self, world: V3) -> bool {
        let p = self.local(world);
        let in_shop = p.x.abs() < f64::from(SHOP_HALF_X) + 0.25
            && p.z > f64::from(SHOP_BACK_Z) - 0.25
            && p.z < f64::from(SHOP_FRONT_Z) + 0.25;
        let on_porch = p.x.abs() < f64::from(SHOP_HALF_X) + 0.1
            && p.z >= f64::from(SHOP_FRONT_Z)
            && p.z < f64::from(SHOP_FRONT_Z) + 2.05;
        in_shop || on_porch
    }

    /// Whether a world position is on the wooden fishing dock (so the player can walk smoothly out over water!).
    pub fn on_dock(&self, world: V3) -> bool {
        let p = self.local(world);
        p.x.abs() < f64::from(DOCK_HALF_X) - 0.15
            && p.z >= f64::from(DOCK_START_Z)
            && p.z <= f64::from(DOCK_END_Z) - 0.2
    }

    /// Floor height over the dock deck (including the shore approach ramp).
    pub fn dock_floor_y(&self, world: V3) -> Option<f64> {
        if !self.on_dock(world) {
            return None;
        }
        let p = self.local(world);
        let ramp = ((p.z - f64::from(DOCK_START_Z)) / 1.5).clamp(0.0, 1.0);
        Some(self.origin.y + f64::from(DOCK_DECK_Y) * ramp)
    }

    /// Floor height over the house floor or porch steps.
    pub fn house_floor_y(&self, world: V3) -> Option<f64> {
        if !self.on_house_pad(world) {
            return None;
        }
        let p = self.local(world);
        if p.z > f64::from(HOUSE_FRONT_Z) + 2.1 {
            Some(self.origin.y + f64::from(HOUSE_FLOOR) * 0.52)
        } else {
            Some(self.origin.y + f64::from(HOUSE_FLOOR))
        }
    }

    /// Floor height over the tackle shop floor or porch.
    pub fn shop_floor_y(&self, world: V3) -> Option<f64> {
        if !self.on_shop_pad(world) {
            return None;
        }
        Some(self.origin.y + f64::from(SHOP_FLOOR))
    }
}

/// Static solid walls and furniture for the house (excluding lintels above doorways and openable doors).
pub fn house_static_solids(place: &Placement) -> Vec<Solid> {
    let mut out = Vec::with_capacity(14);
    for (idx, b) in HOUSE_WALLS.iter().enumerate() {
        // Skip doorway lintels (indices 5 and 8) so a person walks right under them!
        if idx == 5 || idx == 8 {
            continue;
        }
        out.push(place.solid_box(*b));
    }
    for b in &HOUSE_FURNITURE {
        out.push(place.solid_box(*b));
    }
    out
}

/// Static solid walls and counters for the tackle shop (excluding doorway lintel).
pub fn shop_static_solids(place: &Placement) -> Vec<Solid> {
    let mut out = Vec::with_capacity(9);
    for (idx, b) in SHOP_WALLS.iter().enumerate() {
        if idx == 5 {
            continue;
        }
        out.push(place.solid_box(*b));
    }
    for b in &SHOP_FIXTURES {
        out.push(place.solid_box(*b));
    }
    out
}

/// Invisible guard rails along the sides and far end of the fishing dock so nobody walks off into deep water.
pub fn dock_guard_solids(place: &Placement) -> Vec<Solid> {
    let (hx, z0, z1, dy) = (DOCK_HALF_X, DOCK_START_Z + 1.0, DOCK_END_Z, DOCK_DECK_Y);
    vec![
        place.solid_box([[-hx - 0.35, 0.0, z0], [-hx + 0.08, dy + 1.6, z1 + 0.3]]),
        place.solid_box([[hx - 0.08, 0.0, z0], [hx + 0.35, dy + 1.6, z1 + 0.3]]),
        place.solid_box([[-hx - 0.35, 0.0, z1 - 0.08], [hx + 0.35, dy + 1.6, z1 + 0.35]]),
    ]
}

/// Flat Euclidean distance in XZ between two world positions.
pub fn flat_dist(a: V3, b: V3) -> f64 {
    (sq(a.x - b.x) + sq(a.z - b.z)).sqrt()
}

/// Flat Euclidean distance between two `[east, north]` coordinates.
pub fn flat_dist_2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

/// Horizontal unit vector for a compass heading (radians, 0 = +Z north, PI/2 = +X east).
pub fn dir_xz(heading: f64) -> V3 {
    v3(sin(heading), 0.0, cos(heading))
}
