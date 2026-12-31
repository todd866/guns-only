//! Everything in the house does some small thing: lights, taps, doors, drawers, a television,
//! and wall mount plaques for fish caught at the lake.

use crate::home::fish::CaughtFish;
use crate::home::sites::Placement;
use crate::wheels::under::Solid;
use guns_core::math::{PI, cos, lag, sin};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Puff, Shape};
use guns_render::models::living::homestead::{
    FRONT_DOOR_HALF, HOUSE_BACK_Z, HOUSE_FLOOR, HOUSE_FRONT_Z, ROOM_DOOR_Z0, ROOM_WALL_X,
};

pub const LIGHTS: usize = 3;
pub const TAPS: usize = 2;
pub const DOORS: usize = 2;
pub const DRAWERS: usize = 3;
pub const PLAQUES: usize = 6;
/// Off, plus 4 friendly silent visual channels (Sunrise, Fish Tank, Hearth, Aurora).
pub const TV_CHANNELS: u8 = 5;

/// One interactive household fixture that the player can walk up to and trigger with one button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixture {
    Light(usize),
    Tap(usize),
    Door(usize),
    Drawer(usize),
    Tv,
    Plaque(usize),
}

/// Live deterministic state of everything inside the player's house.
#[derive(Clone, Debug)]
pub struct House {
    /// 0 = Living room ceiling, 1 = Kitchen lamp, 2 = Porch light.
    pub lights_on: [bool; LIGHTS],
    pub light_level: [f64; LIGHTS],
    /// 0 = Kitchen sink tap, 1 = Utility tap beside the counter.
    pub taps_on: [bool; TAPS],
    pub tap_flow: [f64; TAPS],
    pub tap_basin: [f64; TAPS],
    /// 0 = Front door, 1 = Bedroom door.
    pub doors_open: [bool; DOORS],
    pub door_angle: [f64; DOORS],
    /// 0 = Kitchen utensil drawer, 1 = Living room side drawer, 2 = Bedroom chest drawer.
    pub drawers_open: [bool; DRAWERS],
    pub drawer_pull: [f64; DRAWERS],
    /// 0 = Off, 1..=4 = active visual channels.
    pub tv_channel: u8,
    pub tv_glow: f64,
    /// Six trophy wall mount slots along the back living-room wall.
    pub mounts: [Option<CaughtFish>; PLAQUES],
    pub time: f64,
}

impl Default for House {
    fn default() -> House {
        House {
            // Start welcoming with the living-room light and porch light on, front door ready to swing open.
            lights_on: [true, false, true],
            light_level: [1.0, 0.0, 1.0],
            taps_on: [false; TAPS],
            tap_flow: [0.0; TAPS],
            tap_basin: [0.0; TAPS],
            doors_open: [false; DOORS],
            door_angle: [0.0; DOORS],
            drawers_open: [false; DRAWERS],
            drawer_pull: [0.0; DRAWERS],
            tv_channel: 0,
            tv_glow: 0.0,
            mounts: [None; PLAQUES],
            time: 0.0,
        }
    }
}

/// Local coordinates of each fixture inside the house (`+X` right, `+Y` up, `+Z` front).
pub fn light_pos(i: usize) -> V3 {
    match i {
        0 => v3(1.55, 2.66, -0.25),               // Living room hanging ceiling lamp
        1 => v3(3.30, 2.66, -3.10),               // Kitchen ceiling lamp
        _ => v3(1.05, 2.35, f64::from(HOUSE_FRONT_Z) + 0.36), // Front porch lantern
    }
}

/// Local coordinates of each light switch (wall spot where the player stands to flip it).
pub fn switch_pos(i: usize) -> V3 {
    match i {
        0 => v3(1.15, 1.25, f64::from(HOUSE_FRONT_Z) - 0.15), // Just inside front door
        1 => v3(2.15, 1.25, -2.75),                           // Beside kitchen counter
        _ => v3(1.10, 1.25, f64::from(HOUSE_FRONT_Z) + 0.45), // On front porch beside door
    }
}

pub fn tap_pos(i: usize) -> V3 {
    let fl = f64::from(HOUSE_FLOOR);
    match i {
        0 => v3(3.15, fl + 0.90, -3.30), // Main kitchen sink
        _ => v3(4.18, fl + 0.90, -3.30), // Side utility wash basin
    }
}

/// Door hinge origin (local), base heading (radians), and swing direction (+1 or -1).
pub fn door_spec(i: usize) -> (V3, f64, f64) {
    let fl = f64::from(HOUSE_FLOOR);
    match i {
        // Front door: hinged on left jamb (-FRONT_DOOR_HALF), swings inward into house (-Z)
        0 => (v3(-f64::from(FRONT_DOOR_HALF), fl, f64::from(HOUSE_FRONT_Z) + 0.08), 0.0, 1.0),
        // Bedroom door: hinged at ROOM_DOOR_Z0 along ROOM_WALL_X, swings into bedroom (-X)
        _ => (v3(f64::from(ROOM_WALL_X), fl, f64::from(ROOM_DOOR_Z0)), -0.5 * PI, 1.0),
    }
}

pub fn drawer_pos(i: usize) -> (V3, f64) {
    let fl = f64::from(HOUSE_FLOOR);
    match i {
        0 => (v3(2.40, fl + 0.56, -2.92), 0.0),          // Kitchen utensil drawer (slides +Z)
        1 => (v3(4.12, fl + 0.24, 1.05), -0.5 * PI),     // TV console drawer (slides -X into room)
        _ => (v3(-3.65, fl + 0.52, -3.08), 0.0),         // Bedroom chest drawer (slides +Z)
    }
}

pub fn tv_pos() -> V3 {
    v3(4.32, f64::from(HOUSE_FLOOR), 1.05)
}

pub fn plaque_pos(i: usize) -> V3 {
    let col = (i % 3) as f64;
    let row = (i / 3) as f64;
    v3(-0.68 + col * 0.98, 2.22 - row * 0.54, f64::from(HOUSE_BACK_Z) + 0.08)
}

impl House {
    /// One exact 1/120 s simulation tick.
    pub fn step(&mut self) {
        self.time += DT;
        for i in 0..LIGHTS {
            let target = if self.lights_on[i] { 1.0 } else { 0.0 };
            self.light_level[i] += (target - self.light_level[i]) * lag(DT, 0.14);
        }
        for i in 0..TAPS {
            let target = if self.taps_on[i] { 1.0 } else { 0.0 };
            self.tap_flow[i] += (target - self.tap_flow[i]) * lag(DT, 0.12);
            if self.taps_on[i] {
                self.tap_basin[i] = (self.tap_basin[i] + 0.18 * DT).min(1.0);
            } else {
                self.tap_basin[i] = (self.tap_basin[i] - 0.12 * DT).max(0.0);
            }
        }
        for i in 0..DOORS {
            let target = if self.doors_open[i] { 0.48 * PI } else { 0.0 };
            self.door_angle[i] += (target - self.door_angle[i]) * lag(DT, 0.18);
        }
        for i in 0..DRAWERS {
            let target = if self.drawers_open[i] { 0.36 } else { 0.0 };
            self.drawer_pull[i] += (target - self.drawer_pull[i]) * lag(DT, 0.14);
        }
        let tv_target = if self.tv_channel > 0 { 1.0 } else { 0.0 };
        self.tv_glow += (tv_target - self.tv_glow) * lag(DT, 0.15);
    }

    pub fn toggle_light(&mut self, i: usize) {
        if i < LIGHTS {
            self.lights_on[i] = !self.lights_on[i];
        }
    }

    pub fn toggle_tap(&mut self, i: usize) {
        if i < TAPS {
            self.taps_on[i] = !self.taps_on[i];
        }
    }

    pub fn toggle_door(&mut self, i: usize) {
        if i < DOORS {
            self.doors_open[i] = !self.doors_open[i];
        }
    }

    pub fn toggle_drawer(&mut self, i: usize) {
        if i < DRAWERS {
            self.drawers_open[i] = !self.drawers_open[i];
        }
    }

    pub fn cycle_tv(&mut self) {
        self.tv_channel = (self.tv_channel + 1) % TV_CHANNELS;
    }

    /// Mount a fish on plaque `i`, returning any fish that was already hanging there.
    pub fn mount_fish(&mut self, i: usize, fish: CaughtFish) -> Option<CaughtFish> {
        if i >= PLAQUES {
            return Some(fish);
        }
        self.mounts[i].replace(fish)
    }

    /// First empty plaque index, if any.
    pub fn first_empty_plaque(&self) -> Option<usize> {
        self.mounts.iter().position(|m| m.is_none())
    }

    pub fn mounted_count(&self) -> usize {
        self.mounts.iter().filter(|m| m.is_some()).count()
    }

    /// Overall indoor illumination tint (warm bright when lamps are on, cool dim twilight when off).
    pub fn room_tint(&self) -> [f32; 3] {
        let glow = (0.62 * self.light_level[0] + 0.38 * self.light_level[1] + 0.14 * self.tv_glow).clamp(0.0, 1.0) as f32;
        [0.24 + 0.76 * glow, 0.26 + 0.69 * glow, 0.30 + 0.56 * glow]
    }

    /// Current TV screen color for the active channel (gentle animated tint when ON, dark glass when OFF).
    pub fn tv_screen_tint(&self) -> [f32; 3] {
        if self.tv_glow < 0.02 {
            return [0.02, 0.025, 0.03];
        }
        let pulse = (0.88 + 0.12 * sin(self.time * 2.4)) as f32;
        let g = self.tv_glow as f32 * pulse;
        let base = match self.tv_channel {
            1 => [0.95, 0.62, 0.24], // Warm Alaskan mountain sunrise
            2 => [0.16, 0.66, 0.90], // Blue underwater fish channel
            3 => [0.95, 0.36, 0.10], // Cozy fireplace hearth
            4 => [0.22, 0.88, 0.54], // Northern lights aurora
            _ => [0.02, 0.025, 0.03],
        };
        [base[0] * g, base[1] * g, base[2] * g]
    }

    /// Dynamic door collision solids: closed doors block movement, open doors let you walk straight through!
    pub fn door_solids(&self, place: &Placement) -> Vec<Solid> {
        let mut out = Vec::new();
        for (i, &angle) in self.door_angle.iter().enumerate() {
            if angle < 0.55 {
                let (hinge, base_h, _) = door_spec(i);
                let mid = hinge + v3(0.60 * cos(base_h), 0.0, -0.60 * sin(base_h));
                let w = place.world(mid);
                out.push(Solid {
                    at: [w.x, w.z],
                    heading: place.heading + base_h,
                    half: [0.60, 0.10],
                    top: place.origin.y + 2.4,
                    vel: V3::ZERO,
                    who: 0,
                });
            }
        }
        out
    }

    /// All 3D bodies of the house and its interactive fixtures.
    pub fn bodies(&self, place: &Placement) -> Vec<Body> {
        let mut out = Vec::with_capacity(28);
        let body = |shape, at: V3, turn: Quat, scale: f32, tint: [f32; 3]| Body {
            shape,
            at,
            turn,
            scale,
            tint,
            pose: [0.0; 4],
            vel: V3::ZERO,
        };
        let room_tint = self.room_tint();

        // Outer shell + inner rooms (tinted smoothly by room lights!)
        out.push(body(Shape::HouseOuter, place.origin, place.att, 1.0, [1.0, 1.0, 1.0]));
        out.push(body(Shape::HouseInside, place.origin, place.att, 1.0, room_tint));

        // Cozy sofa facing the TV (+X direction inside living room)
        let sofa_turn = place.att * Quat::from_heading_pitch_bank(0.5 * PI, 0.0, 0.0);
        let sofa_tint = [0.22 * room_tint[0], 0.44 * room_tint[1], 0.36 * room_tint[2]];
        out.push(body(Shape::HouseSofa, place.world(v3(1.48, f64::from(HOUSE_FLOOR), 1.15)), sofa_turn, 1.0, sofa_tint));

        // Television against right wall facing the sofa (-X direction)
        let tv_turn = place.att * Quat::from_heading_pitch_bank(-0.5 * PI, 0.0, 0.0);
        out.push(body(Shape::HouseTv, place.world(tv_pos()), tv_turn, 1.0, self.tv_screen_tint()));

        // Three toggleable lamps
        for (i, &level) in self.light_level.iter().enumerate() {
            let lv = level as f32;
            let tint = [0.10 + 0.90 * lv, 0.10 + 0.80 * lv, 0.10 + 0.56 * lv];
            let scale = if i == 2 { 0.65 } else { 1.0 };
            out.push(body(Shape::HouseLamp, place.world(light_pos(i)), place.att, scale, tint));
        }

        // Two sinks + running water streams when taps are turned on
        for i in 0..TAPS {
            let pos = tap_pos(i);
            out.push(body(Shape::HouseSink, place.world(pos), place.att, 1.0, [1.0, 1.0, 1.0]));
            if self.tap_flow[i] > 0.03 {
                let flow = self.tap_flow[i] as f32;
                let stream_h = 0.24 * flow;
                let shimmer = (0.85 + 0.15 * sin(self.time * 18.0 + i as f64)) as f32;
                let jet_pos = place.world(pos + v3(0.0, 0.25 - f64::from(stream_h), -0.04));
                out.push(body(Shape::WaterJet, jet_pos, place.att, stream_h.max(0.04), [0.45 * shimmer, 0.78 * shimmer, 1.0 * shimmer]));
            }
        }

        // Two swinging hinged doors
        for (i, &angle) in self.door_angle.iter().enumerate() {
            let (hinge, base_h, swing_dir) = door_spec(i);
            let turn = place.att * Quat::from_heading_pitch_bank(base_h + swing_dir * angle, 0.0, 0.0);
            let tint = if i == 0 { [0.58, 0.18, 0.12] } else { [0.48 * room_tint[0], 0.34 * room_tint[1], 0.20 * room_tint[2]] };
            out.push(body(Shape::HouseDoor, place.world(hinge), turn, 1.0, tint));
        }

        // Three sliding drawers
        for (i, &pull) in self.drawer_pull.iter().enumerate() {
            let (base, yaw) = drawer_pos(i);
            let out_dir = v3(sin(yaw), 0.0, cos(yaw));
            let pos = base + out_dir * pull;
            let turn = place.att * Quat::from_heading_pitch_bank(yaw, 0.0, 0.0);
            let tint = [0.54 * room_tint[0], 0.36 * room_tint[1], 0.20 * room_tint[2]];
            out.push(body(Shape::HouseDrawer, place.world(pos), turn, 1.0, tint));
        }

        // Six wooden trophy plaques + any mounted fish hanging proudly on the living-room wall!
        for (i, mount) in self.mounts.iter().enumerate() {
            let pos = plaque_pos(i);
            out.push(body(Shape::HousePlaque, place.world(pos), place.att, 1.0, [1.0, 1.0, 1.0]));
            if let Some(fish) = mount {
                // Turn fish sideways along the plaque (+X) so its full profile shows clearly!
                let fish_turn = place.att * Quat::from_heading_pitch_bank(0.5 * PI, 0.0, 0.0);
                let fish_pos = place.world(pos + v3(0.0, 0.0, 0.10));
                out.push(body(Shape::Fish, fish_pos, fish_turn, fish.model_scale() * 1.15, fish.species.info().tint));
            }
        }

        out
    }

    /// Subtle splash mist puffs when a kitchen tap is running.
    pub fn puffs(&self, place: &Placement) -> Vec<Puff> {
        let mut out = Vec::new();
        for i in 0..TAPS {
            if self.tap_flow[i] > 0.1 {
                let p = place.world(tap_pos(i) + v3(0.0, 0.06, -0.04));
                out.push(Puff {
                    at: p,
                    radius: 0.10 * self.tap_flow[i] as f32,
                    thick: 0.35 * self.tap_flow[i] as f32,
                    color: [0.75, 0.88, 0.98],
                    above: 0.02,
                    seed: (i as f32) * 0.37,
                    age: (self.time % 2.0) as f32,
                    lies: 0.0,
                });
            }
        }
        out
    }

    /// Nearby interactive fixture within reach of `local_player` (and its world position).
    pub fn nearest_fixture(&self, place: &Placement, player_world: V3) -> Option<(Fixture, V3, f64)> {
        let mut best: Option<(Fixture, V3, f64)> = None;
        let mut consider = |f: Fixture, local: V3, reach: f64| {
            let w = place.world(local);
            let d = (w - player_world).flat().length();
            if d < reach && best.is_none_or(|b| d < b.2) {
                best = Some((f, w, d));
            }
        };
        for i in 0..LIGHTS {
            consider(Fixture::Light(i), switch_pos(i), 1.45);
        }
        for i in 0..TAPS {
            consider(Fixture::Tap(i), tap_pos(i) + v3(0.0, 0.0, 0.55), 1.35);
        }
        for i in 0..DOORS {
            let (hinge, base_h, _) = door_spec(i);
            let mid = hinge + v3(0.55 * cos(base_h), 0.0, -0.55 * sin(base_h));
            consider(Fixture::Door(i), mid, 1.65);
        }
        for i in 0..DRAWERS {
            let (base, yaw) = drawer_pos(i);
            let front = base + v3(sin(yaw), 0.0, cos(yaw)) * 0.45;
            consider(Fixture::Drawer(i), front, 1.35);
        }
        consider(Fixture::Tv, tv_pos() + v3(-0.75, 0.0, 0.0), 1.65);
        for i in 0..PLAQUES {
            consider(Fixture::Plaque(i), plaque_pos(i) + v3(0.0, 0.0, 0.65), 1.35);
        }
        best
    }
}
