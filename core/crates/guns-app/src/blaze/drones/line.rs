//! The line of up to six water-bag drones: they follow the leader like geese, each 5 m behind
//! the last, each along the same path without flying through one another, each carrying a 20-litre
//! cloth bag (`Stream::Bag`). One press lets them drop one after another over the same spot or
//! along a burning front, then each peels off in a graceful banked arc back to the truck roof,
//! refills in 4 seconds, and swings back into the tail of the line without being asked.

use std::collections::VecDeque;

use crate::blaze::Blaze;
use crate::land::Land;
use guns_core::math::{atan2, sin};
use guns_core::{DT, Quat, V3, v3};
use guns_flight::quad::{Ask, Quad, Spec};
use guns_render::guns_life::fire::Stream;
use guns_render::guns_life::{Body, Shape};

use super::{Bird, BirdState, TRAIL_STEP, fly_toward, return_home_ask, safe_altitude};

/// Spacing between consecutive bag drones in the goose line, metres.
pub const LINE_GAP: f64 = 5.0;
/// Water carried in each cloth bag, litres.
pub const BAG_LITRES: f64 = 20.0;
/// Time to refill one bag on the roof manifold, seconds.
pub const REFILL_SECONDS: f64 = 4.0;
/// Mass when full (kg) vs after releasing its bag (kg).
const MASS_FULL: f64 = 14.0;
const MASS_EMPTY: f64 = 8.6;
/// Minimum pairwise separation kept between bag drones so they never fly through one another, metres.
const SEPARATION: f64 = 2.6;

/// What one bag carrier is doing right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BagJob {
    /// Parked on the roof rack waiting to launch.
    Rack,
    /// Waiting its staggered turn to lift off the roof (seconds left).
    Stagger(f64),
    /// Following the leader's trail like geese, 5 m behind the bird ahead.
    Follow,
    /// Gliding over `target` (with outward normal `face`) to release its 20-litre water bag.
    DropRun { target: V3, face: V3, along: V3 },
    /// Sweeping back to the truck roof in a wide banked arc above the incoming line.
    ReturnArc { side: f64, apex: V3, past_apex: bool },
    /// Hovering/resting on the roof manifold refilling its bag (0..4 s).
    Refill { elapsed: f64 },
    /// Sweeping smoothly back out to rejoin the tail of the line without being asked.
    RejoinArc { apex: V3, past_apex: bool },
    /// Recalled back to the truck roof until launched again.
    Recalled,
}

#[derive(Clone, Debug)]
pub struct BagBird {
    pub bird: Bird,
    pub index: usize,
    pub job: BagJob,
    /// Fullness of the cloth water bag, 1.0 = bulging full (20 L), 0.0 = flat empty.
    pub bag_fill: f64,
    /// Smoothly damped sway angle of the hanging bag in roll/pitch, radians.
    sway: [f64; 2],
}

impl BagBird {
    pub fn on_roof(roof: V3, heading: f64, slot: V3, index: usize) -> BagBird {
        BagBird {
            bird: Bird::on_roof(roof, heading, slot),
            index,
            job: BagJob::Rack,
            bag_fill: 1.0,
            sway: [0.0; 2],
        }
    }

    pub fn is_full(&self) -> bool {
        self.bag_fill >= 0.85
    }

    /// Begin staggered take-off from the roof to join the goose line.
    pub fn begin_following(&mut self, roof: V3, heading: f64, order: usize) {
        if self.bird.state == BirdState::Sulking {
            return;
        }
        if matches!(self.job, BagJob::Rack | BagJob::Recalled) {
            if order == 0 {
                self.bird.lift_off(roof, heading, &Spec::fire_mass(MASS_FULL));
                self.job = BagJob::Follow;
            } else {
                self.job = BagJob::Stagger(order as f64 * 0.55);
            }
        }
    }

    /// Send this bag drone back to the roof rack and keep it there.
    pub fn recall(&mut self) {
        self.job = BagJob::Recalled;
        self.bird.send_home(false);
    }

    fn spec(&self) -> Spec {
        Spec::fire_mass(MASS_EMPTY + (MASS_FULL - MASS_EMPTY) * self.bag_fill)
    }

    /// Emit airframe, rotors, lamp ring, AND the bulging full or limp empty cloth bag beneath the belly.
    pub fn push_bodies(&self, out: &mut Vec<Body>, blend: f64, tint: [f32; 3], time: f64) {
        self.bird.push_bodies(out, blend, tint, time);
        let q = self.bird.shown(blend);
        // The bag hangs slightly behind the drone's pitch/roll like real slung weight.
        let bag_att = q.att * Quat::from_heading_pitch_bank(0.0, self.sway[0], self.sway[1]);
        let shape = if self.bag_fill >= 0.5 { Shape::FireDroneBag } else { Shape::FireDroneBagEmpty };
        // During refill (0..4 s), smoothly swell the bag as water fills it so it looks alive.
        let swell = if self.bag_fill >= 0.5 { (0.82 + 0.18 * self.bag_fill) as f32 } else { 1.0 };
        out.push(Body {
            shape,
            at: q.pos,
            turn: bag_att,
            scale: swell,
            tint: [1.0, 1.0, 1.0],
            pose: [0.0; 4],
            vel: q.vel,
        });
    }
}

/// Assign a drop wave to every full bag drone currently following in the line.
/// If `along_front` is false, all of them drop over the same spot one after another;
/// if true, each drops 2.4 m further along the front line.
pub fn assign_drop(line: &mut [BagBird; 6], base_spot: V3, dir: V3, along_front: bool) {
    let mut seq = 0usize;
    for bag in line.iter_mut() {
        if bag.job == BagJob::Follow && bag.is_full() && bag.bird.state == BirdState::Airborne {
            let offset = if along_front { (seq as f64 - 2.0) * 2.4 } else { 0.0 };
            bag.job = BagJob::DropRun { target: base_spot + dir * offset, face: V3::UP, along: dir };
            seq += 1;
        }
    }
}

/// Assign a drop wave cycling cleanly over the hottest spots directly below the leader.
pub fn assign_drop_spots(line: &mut [BagBird; 6], spots: &[(V3, V3)], dir: V3) {
    let mut seq = 0usize;
    for bag in line.iter_mut() {
        if bag.job == BagJob::Follow && bag.is_full() && bag.bird.state == BirdState::Airborne {
            let (target, face) = spots[seq % spots.len()];
            bag.job = BagJob::DropRun { target, face, along: dir };
            seq += 1;
        }
    }
}

/// Sample the point `dist` metres back along the leader's breadcrumb trail.
fn trail_point(trail: &VecDeque<V3>, leader: &Quad, dist: f64) -> V3 {
    let want = (dist / TRAIL_STEP).round() as usize;
    if let Some(&p) = trail.get(want) {
        p
    } else if let Some(&last) = trail.back() {
        let back = V3::from_heading(leader.heading(), 0.0) * -1.0;
        let left = (dist - trail.len() as f64 * TRAIL_STEP).max(0.0);
        last + back * left
    } else {
        let back = V3::from_heading(leader.heading(), 0.0) * -1.0;
        leader.pos + back * dist
    }
}

/// Advance all six water-bag drones by one tick. Returns how many bags were dropped on this tick.
#[allow(clippy::too_many_arguments)]
pub fn step_line(
    line: &mut [BagBird; 6],
    trail: &VecDeque<V3>,
    leader: &Quad,
    flying: bool,
    roof: V3,
    roof_heading: f64,
    blaze: &mut Blaze,
    land: &dyn Land,
    time: f64,
) -> u32 {
    let mut dropped = 0u32;
    let fire_at = blaze.middle();

    // Snapshot current positions for gentle pairwise 3D separation so geese never pass through each other.
    let positions: [V3; 6] = std::array::from_fn(|i| line[i].bird.quad.pos);
    let airborne: [bool; 6] = std::array::from_fn(|i| line[i].bird.state == BirdState::Airborne);

    // Order the following birds cleanly along the trail: slots 1..=6 -> 5 m, 10 m, 15 m, ... behind the leader.
    let mut follow_rank = [0usize; 6];
    let mut next_rank = 1usize;
    for (i, bag) in line.iter().enumerate() {
        if matches!(bag.job, BagJob::Follow | BagJob::DropRun { .. }) && bag.bird.state == BirdState::Airborne {
            follow_rank[i] = next_rank;
            next_rank += 1;
        }
    }

    for (i, bag) in line.iter_mut().enumerate() {
        // Handle staggered take-off from the roof rack.
        if let BagJob::Stagger(left) = bag.job {
            if !flying {
                bag.job = BagJob::Rack;
            } else if left <= DT {
                let spec = bag.spec();
                bag.bird.lift_off(roof, roof_heading, &spec);
                bag.job = BagJob::Follow;
            } else {
                bag.job = BagJob::Stagger(left - DT);
            }
        }

        // If a bag bird overheated or ran low on battery while in flight, let it return and sulk/recharge,
        // then automatically rejoin if we're still flying!
        if bag.bird.state == BirdState::Parked && flying && matches!(bag.job, BagJob::ReturnArc { .. } | BagJob::DropRun { .. } | BagJob::Follow) {
            if bag.bag_fill < 0.99 {
                bag.job = BagJob::Refill { elapsed: 0.0 };
            } else {
                let spec = bag.spec();
                bag.bird.lift_off(roof, roof_heading, &spec);
                bag.job = BagJob::Follow;
            }
        }

        let home = bag.bird.home(roof, roof_heading);
        let side_sign = if i % 2 == 0 { 1.0 } else { -1.0 };

        // Compute pairwise separation nudge in world space.
        let mut sep = V3::ZERO;
        if airborne[i] {
            for j in 0..6 {
                if i == j || !airborne[j] {
                    continue;
                }
                let diff = positions[i] - positions[j];
                let d = diff.length();
                if d > 1e-4 && d < SEPARATION {
                    sep += diff * ((SEPARATION - d) / (d * SEPARATION)) * 3.5;
                }
            }
        }

        let ask = match bag.job {
            BagJob::Rack | BagJob::Stagger(_) => Ask::Off,
            BagJob::Recalled => {
                if bag.bird.state == BirdState::Parked {
                    bag.job = BagJob::Rack;
                    Ask::Off
                } else {
                    return_home_ask(&bag.bird.quad, home, roof_heading, Some(fire_at), bag.bird.heat_retreat)
                }
            }
            BagJob::Follow => {
                if bag.bird.state == BirdState::Returning {
                    return_home_ask(&bag.bird.quad, home, roof_heading, Some(fire_at), bag.bird.heat_retreat)
                } else {
                    let rank = follow_rank[i].max(1);
                    let dist_back = rank as f64 * LINE_GAP;
                    let base = trail_point(trail, leader, dist_back);
                    // Subtle goose echelon stagger (alternating 0.65 m left/right + gentle breathing wave).
                    let fwd = V3::from_heading(leader.heading(), 0.0);
                    let right = v3(fwd.z, 0.0, -fwd.x);
                    let stagger = right * (side_sign * 0.65) + V3::UP * (0.28 * sin(time * 1.4 + i as f64 * 1.1));
                    let mut goal = base + stagger + sep;
                    goal.y = goal.y.max(safe_altitude(goal.x, goal.z, land, blaze));
                    let to = goal - bag.bird.quad.pos;
                    let face = if to.flat().length() > 1.8 { atan2(to.x, to.z) } else { leader.heading() };
                    fly_toward(&bag.bird.quad, goal, face, 0.92)
                }
            }
            BagJob::DropRun { target, face, along } => {
                if bag.bird.state == BirdState::Returning {
                    return_home_ask(&bag.bird.quad, home, roof_heading, Some(fire_at), bag.bird.heat_retreat)
                } else {
                    let is_wall = face.y < 0.4 && face.flat().length() > 0.5;
                    let wall_out = face.flat().unit_or(V3::FORWARD);
                    let (aim_pos, release_vel, drop_alt) = if is_wall {
                        // Stand just outside the burning wall and aim the water bag directly from actual release position into the wall face.
                        let stand = target + wall_out * 2.2;
                        let alt = (target.y + 2.2).max(land.height(stand.x, stand.z) + 3.4);
                        let drop_pos = bag.bird.quad.pos - V3::UP * 0.45;
                        let drop_h = (drop_pos.y - target.y).max(0.8);
                        let t_hit = ((2.0 * drop_h) / guns_core::math::G0).sqrt().clamp(0.30, 0.90);
                        let into = (target - wall_out * 0.45 - drop_pos).flat();
                        let v_toss = (into * (1.0 / t_hit)).clamp_length(10.0) + V3::UP * 0.3 - blaze.fire.air.wind.flat() * 0.35;
                        (v3(stand.x, alt, stand.z), v_toss, alt)
                    } else {
                        let alt = safe_altitude(target.x, target.z, land, blaze) + 0.4;
                        let drop_pos = bag.bird.quad.pos - V3::UP * 0.45;
                        let fall_h = (drop_pos.y - target.y).max(1.5);
                        let fall_t = ((2.0 * fall_h) / guns_core::math::G0).sqrt().clamp(0.35, 1.5);
                        let v_drop = ((target - drop_pos).flat() * (0.85 / fall_t)).clamp_length(6.0) - V3::UP * 2.0 - blaze.fire.air.wind.flat() * 0.3;
                        let pos = v3(target.x - blaze.fire.air.wind.x * 0.22 * fall_t, alt, target.z - blaze.fire.air.wind.z * 0.22 * fall_t);
                        (pos, v_drop, alt)
                    };
                    let goal = aim_pos + sep * 0.25;
                    let ready_pos = (aim_pos - bag.bird.quad.pos).flat().length() < 1.9
                        && (aim_pos.y - bag.bird.quad.pos.y).abs() < 2.2;
                    if ready_pos && bag.is_full() {
                        // Release the 20-litre water bag cleanly!
                        let drop_pos = bag.bird.quad.pos - V3::UP * 0.45;
                        blaze.spray.drop(drop_pos, release_vel, BAG_LITRES, Stream::Bag, (i as u8).min(7));
                        bag.bag_fill = 0.0;
                        dropped += 1;
                        // Peel off in a wide, sweeping banked return arc above the incoming line!
                        let to_home = (home - bag.bird.quad.pos).flat();
                        let back_dir = to_home.unit_or(along * -1.0);
                        let perp = v3(back_dir.z, 0.0, -back_dir.x);
                        let mid = bag.bird.quad.pos.lerp(home, 0.48);
                        let swing = (9.0 + i as f64 * 1.3).min(16.0);
                        let apex = v3(mid.x + perp.x * side_sign * swing, drop_alt + 3.2, mid.z + perp.z * side_sign * swing);
                        bag.job = BagJob::ReturnArc { side: side_sign, apex, past_apex: false };
                    }
                    let look = if is_wall { atan2(target.x - bag.bird.quad.pos.x, target.z - bag.bird.quad.pos.z) } else { atan2(goal.x - bag.bird.quad.pos.x, goal.z - bag.bird.quad.pos.z) };
                    fly_toward(&bag.bird.quad, goal, look, 0.88)
                }
            }
            BagJob::ReturnArc { side, apex, past_apex } => {
                let target = if !past_apex {
                    if (apex - bag.bird.quad.pos).flat().length() < 5.5 {
                        bag.job = BagJob::ReturnArc { side, apex, past_apex: true };
                    }
                    apex + sep * 0.4
                } else {
                    let hover_home = home + V3::UP * 1.4;
                    if (hover_home - bag.bird.quad.pos).flat().length() < 3.0 {
                        bag.job = BagJob::Refill { elapsed: 0.0 };
                    }
                    hover_home
                };
                let face = atan2(target.x - bag.bird.quad.pos.x, target.z - bag.bird.quad.pos.z);
                fly_toward(&bag.bird.quad, target, face, 0.95)
            }
            BagJob::Refill { elapsed } => {
                let hover_home = home + V3::UP * 0.8;
                let next = elapsed + DT;
                bag.job = BagJob::Refill { elapsed: next };
                bag.bag_fill = (next / REFILL_SECONDS).clamp(0.0, 1.0);
                // Fresh battery swap during the 4-second roof stop!
                bag.bird.charge = (bag.bird.charge + DT / REFILL_SECONDS).min(1.0);
                if next >= REFILL_SECONDS {
                    bag.bag_fill = 1.0;
                    bag.bird.charge = 1.0;
                    if flying {
                        let tail_dist = (i as f64 + 1.0) * LINE_GAP;
                        let join = trail_point(trail, leader, tail_dist);
                        let to_join = (join - home).flat();
                        let dir = to_join.unit_or(V3::from_heading(roof_heading, 0.0));
                        let perp = v3(dir.z, 0.0, -dir.x);
                        let mid = home.lerp(join, 0.5);
                        let apex = v3(mid.x - perp.x * side_sign * 7.5, join.y.max(home.y + 4.5), mid.z - perp.z * side_sign * 7.5);
                        if bag.bird.state == BirdState::Parked {
                            let spec = bag.spec();
                            bag.bird.lift_off(roof, roof_heading, &spec);
                        }
                        bag.job = BagJob::RejoinArc { apex, past_apex: false };
                    } else {
                        bag.job = BagJob::Recalled;
                        bag.bird.send_home(false);
                    }
                }
                if bag.bird.state == BirdState::Parked {
                    Ask::Off
                } else {
                    fly_toward(&bag.bird.quad, hover_home, roof_heading, 0.45)
                }
            }
            BagJob::RejoinArc { apex, past_apex } => {
                if past_apex || (apex - bag.bird.quad.pos).flat().length() < 6.0 {
                    bag.job = BagJob::Follow;
                }
                let target = apex + sep * 0.4;
                let face = atan2(target.x - bag.bird.quad.pos.x, target.z - bag.bird.quad.pos.z);
                fly_toward(&bag.bird.quad, target, face, 0.95)
            }
        };

        let spec = bag.spec();
        bag.bird.step_physics(&spec, ask, roof, roof_heading, blaze, land, V3::ZERO, time, 5.0 + i as f64 * 1.3);

        // Gently sway the hanging cloth bag opposite horizontal acceleration so it feels slung.
        let local_vel = bag.bird.quad.att.unrotate(bag.bird.quad.vel);
        let target_pitch = (-local_vel.z * 0.025).clamp(-0.22, 0.22);
        let target_roll = (local_vel.x * 0.025).clamp(-0.22, 0.22);
        bag.sway[0] += (target_pitch - bag.sway[0]) * (4.0 * DT);
        bag.sway[1] += (target_roll - bag.sway[1]) * (4.0 * DT);
    }

    dropped
}
