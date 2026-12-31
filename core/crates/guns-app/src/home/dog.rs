//! The player's friendly Alaskan dog at home: greets at the door, follows warmly around the house
//! and porch, sits when you stop, naps on the living-room rug, and wags happily when petted.

use crate::home::sites::{Placement, flat_dist};
use crate::wheels::under::Solid;
use guns_core::math::{PI, atan2, lag, sin, smoothstep, wrap_pi};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};
use guns_render::models::living::homestead::HOUSE_FLOOR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DogMood {
    Napping,
    Sitting,
    Following,
    Greeting,
    HappyHop,
}

#[derive(Clone, Copy, Debug)]
pub struct Dog {
    /// Local position inside/around the house frame.
    pub local: V3,
    pub vel: V3,
    /// Local heading (radians, 0 = +Z front door).
    pub heading: f64,
    pub stride: f64,
    pub gait: f64,
    pub wag_phase: f64,
    pub wag_speed: f64,
    pub mood: DogMood,
    /// Seconds remaining of excited petted joy.
    pub pet_joy: f64,
    pub pets_total: u32,
    pub idle_time: f64,
}

/// Cozy spot on the living room rug where the dog naps.
const RUG_SPOT: V3 = v3(1.85, 0.0, -0.55);

impl Default for Dog {
    fn default() -> Dog {
        Dog {
            local: RUG_SPOT,
            vel: V3::ZERO,
            heading: 0.25,
            stride: 0.0,
            gait: 0.0,
            wag_phase: 0.0,
            wag_speed: 3.5,
            mood: DogMood::Sitting,
            pet_joy: 0.0,
            pets_total: 0,
            idle_time: 0.0,
        }
    }
}

impl Dog {
    /// Pet the dog! Triggers a happy tail-wag burst and joyful hop.
    pub fn pet(&mut self) {
        self.pet_joy = 2.4;
        self.pets_total = self.pets_total.saturating_add(1);
        self.mood = DogMood::HappyHop;
        self.idle_time = 0.0;
    }

    pub fn world_pos(&self, place: &Placement) -> V3 {
        place.world(v3(self.local.x, f64::from(HOUSE_FLOOR), self.local.z))
    }

    /// One deterministic 1/120 s simulation tick.
    pub fn step(&mut self, place: &Placement, player_world: V3, front_door_open: bool, solids: &[Solid]) {
        let p_local = place.local(player_world);
        let player_near_home = p_local.x.abs() < 12.0 && p_local.z > -6.0 && p_local.z < 12.0;
        let player_inside = place.inside_house(player_world);
        let to_player = v3(p_local.x - self.local.x, 0.0, p_local.z - self.local.z);
        let dist_player = to_player.flat().length();

        self.pet_joy = (self.pet_joy - DT).max(0.0);

        // Choose a friendly target inside the house (or out onto the porch if the front door is open).
        let target = if !player_near_home {
            self.idle_time += DT;
            RUG_SPOT
        } else if player_inside || front_door_open {
            // Stop gently ~1.35 m from the player, never crowding them.
            let clamped_x = p_local.x.clamp(-3.9, 3.6);
            let max_z = if front_door_open { 5.2 } else { 3.2 };
            let clamped_z = p_local.z.clamp(-2.5, max_z);
            v3(clamped_x, 0.0, clamped_z)
        } else {
            // Wait eagerly right inside the front window/doorway!
            v3(0.25, 0.0, 2.75)
        };

        let to_target = v3(target.x - self.local.x, 0.0, target.z - self.local.z);
        let dist_target = to_target.flat().length();
        let stop_radius = if player_near_home && (player_inside || front_door_open) { 1.35 } else { 0.30 };

        if self.pet_joy > 0.0 {
            self.mood = DogMood::HappyHop;
            self.vel *= 1.0 - lag(DT, 0.10);
        } else if dist_target > stop_radius + 0.18 {
            self.mood = if dist_player > 4.5 && player_near_home { DogMood::Greeting } else { DogMood::Following };
            self.idle_time = 0.0;
            let top_speed = if self.mood == DogMood::Greeting { 2.8 } else { 1.9 };
            let want = to_target.unit_or(V3::ZERO) * top_speed;
            self.vel = self.vel + (want - self.vel) * lag(DT, 0.16);
        } else {
            self.vel *= 1.0 - lag(DT, 0.12);
            if self.vel.flat().length() < 0.04 {
                self.vel = V3::ZERO;
            }
            if !player_near_home && dist_target < 0.55 && self.idle_time > 4.0 {
                self.mood = DogMood::Napping;
            } else {
                self.mood = DogMood::Sitting;
            }
        }

        // Move in world space, collide gently against house walls/furniture, then convert back to local.
        let mut next_world = self.world_pos(place) + place.att.rotate(self.vel * DT);
        for _ in 0..2 {
            for s in solids {
                let wide = Solid { half: s.half.map(|h| h + 0.28), ..*s };
                if let Some((deep, out)) = wide.holds(next_world) {
                    next_world += out * deep;
                }
            }
        }
        let next_local = place.local(next_world);
        let moved = ((next_local.x - self.local.x) * (next_local.x - self.local.x)
            + (next_local.z - self.local.z) * (next_local.z - self.local.z))
            .sqrt();
        self.local = v3(next_local.x.clamp(-4.2, 4.1), 0.0, next_local.z.clamp(-3.3, 5.4));

        // Turn smoothly toward motion, or toward the player when sitting/happy!
        let speed = self.vel.flat().length();
        let want_heading = if speed > 0.15 {
            atan2(self.vel.x, self.vel.z)
        } else if player_near_home && dist_player > 0.1 {
            atan2(to_player.x, to_player.z)
        } else {
            self.heading
        };
        let dh = wrap_pi(want_heading - self.heading);
        self.heading = wrap_pi(self.heading + dh * lag(DT, 0.14));

        // Gait and stride animation
        let target_gait = smoothstep(speed, 0.05, 0.7) * (0.34 + 0.12 * speed).min(0.68);
        self.gait += (target_gait - self.gait) * lag(DT, 0.10);
        if moved > 1e-5 {
            self.stride += moved * PI / 0.42;
        }

        // Tail wag speed: slow sleep sigh -> friendly wag -> joyful excited wag!
        let target_wag = match self.mood {
            DogMood::Napping => 1.2,
            DogMood::Sitting => if dist_player < 3.0 { 7.5 } else { 3.5 },
            DogMood::Following => 8.5,
            DogMood::Greeting => 12.0,
            DogMood::HappyHop => 18.0,
        };
        self.wag_speed += (target_wag - self.wag_speed) * lag(DT, 0.20);
        self.wag_phase += self.wag_speed * DT;
    }

    /// 3D bodies for the dog and its separately wagging fluffy tail!
    pub fn bodies(&self, place: &Placement) -> [Body; 2] {
        let hop = if self.pet_joy > 0.0 {
            0.14 * sin(self.pet_joy * 10.0).abs() * (self.pet_joy / 2.4).min(1.0)
        } else {
            0.0
        };
        let nap_drop = if self.mood == DogMood::Napping { -0.18 } else { 0.0 };
        let base_world = self.world_pos(place) + V3::UP * (hop + nap_drop).max(-0.18);
        let turn = place.att * Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0);
        // Golden warm Alaskan retriever/husky coat
        let coat = [0.68, 0.44, 0.18];
        let head_nod = if self.pet_joy > 0.0 {
            -0.28 + 0.12 * sin(self.pet_joy * 9.0)
        } else if self.mood == DogMood::Napping {
            0.35
        } else {
            -0.10
        };
        let dog_body = Body {
            shape: Shape::Dog,
            at: base_world,
            turn,
            scale: 1.0,
            tint: coat,
            pose: [self.stride as f32, self.gait as f32, head_nod as f32, 0.0],
            vel: place.att.rotate(self.vel),
        };
        // Tail pivoted at dog's rump (-0.36 Z, +0.47 Y in dog local space), wagging side-to-side!
        let wag_amp = if self.mood == DogMood::Napping { 0.08 } else if self.pet_joy > 0.0 { 0.72 } else { 0.42 };
        let wag = wag_amp * sin(self.wag_phase);
        let tail_at = base_world + turn.rotate(v3(0.0, 0.47, -0.35));
        let tail_turn = turn * Quat::from_heading_pitch_bank(wag, 0.0, 0.35 * wag);
        let tail_body = Body {
            shape: Shape::DogTail,
            at: tail_at,
            turn: tail_turn,
            scale: 1.0,
            tint: coat,
            pose: [0.0; 4],
            vel: place.att.rotate(self.vel),
        };
        [dog_body, tail_body]
    }

    pub fn in_pet_reach(&self, place: &Placement, player_world: V3) -> bool {
        flat_dist(self.world_pos(place), player_world) < 1.85
    }
}
