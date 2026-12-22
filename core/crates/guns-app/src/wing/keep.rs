//! Nobody is ever hit. The friend gives way: early and gracefully when the player is about to run into him,
//! and at the very last by simply not being where the player is. The player's own jet is never touched, and
//! nor are the laws it flies by.

use super::friend::{Friend, Spot};
use guns_core::math::smoothstep;
use guns_core::{DT, V3};

/// Half the size of an aircraft with a hand's width to spare: across, above and along.
const HALF: V3 = V3 { x: 6.88, y: 2.4, z: 9.55 };

/// What two of them need to miss each other, along each of his axes, however the player is turned.
fn room(axes: &[V3; 3], me: &Spot) -> V3 {
    let [right, up, ahead] = me.wings();
    let mine = |a: V3| a.dot(right).abs() * HALF.x + a.dot(up).abs() * HALF.y + a.dot(ahead).abs() * HALF.z;
    HALF + V3 { x: mine(axes[0]), y: mine(axes[1]), z: mine(axes[2]) }
}
/// Seconds ahead that a friend looks out.
const AHEAD: f64 = 3.5;
/// Hardest he moves out of the way, m/s2.
const DODGE: f64 = 16.0;

/// How to get out of the way: an acceleration, or nothing when there is no need.
pub fn dodge(him: &Spot, me: &Spot) -> V3 {
    let (from, drift) = (him.pos - me.pos, him.vel - me.vel);
    if from.length_sq() > 400.0 * 400.0 {
        return V3::ZERO;
    }
    // When they will be nearest, and how near.
    let when = (-from.dot(drift) / drift.length_sq().max(0.25)).clamp(0.0, AHEAD);
    let miss = from + drift * when;
    let axes = him.wings();
    let ([right, up, ahead], room) = (axes, room(&axes, me));
    // As shares of a room somewhat larger than the one that must not be entered. A wing man where he belongs
    // is just outside it.
    let share =
        V3 { x: miss.dot(right) / (room.x * 1.25), y: miss.dot(up) / (room.y * 1.9), z: miss.dot(ahead) / (room.z * 1.3) };
    // Nobody dodges a wing man who drifts a little. One who arrives at a run is another matter.
    let need = (1.0 - smoothstep(share.length(), 0.68, 0.90)) * smoothstep(drift.length(), 4.0, 12.0);
    if need <= 0.0 {
        return V3::ZERO;
    }
    // Away from where the player will pass, and up, which is where he can still be seen and nothing else is.
    let away = right * if miss.dot(right) >= 0.0 { 1.0 } else { -1.0 };
    let soon = 1.0 - 0.7 * when / AHEAD;
    (away * 0.8 + V3::UP * 0.7) * (DODGE * need * soon)
}

/// If the player is inside the room a friend needs, move the friend out by the nearest way. It takes as
/// long as it can without letting them touch.
pub fn clear(f: &mut Friend, me: &Spot) {
    let him = f.spot();
    let from = him.pos - me.pos;
    if from.length_sq() > 30.0 * 30.0 {
        return;
    }
    let axes = him.wings();
    let need = room(&axes, me);
    let (at, room) = ([from.dot(axes[0]), from.dot(axes[1]), from.dot(axes[2])], [need.x, need.y, need.z]);
    let inside: [f64; 3] = core::array::from_fn(|i| room[i] - at[i].abs());
    if inside.iter().any(|i| *i <= 0.0) {
        return;
    }
    // The way out that needs the least moving, and never down onto the player's canopy.
    // Forward does too, or a wing man who creeps up from behind would chase him across the sky.
    let cost = |i: usize| inside[i] * [1.0, if at[1] < 0.0 { 3.0 } else { 1.0 }, 2.5][i];
    let way = (0..3).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(1);
    let out = axes[way] * if at[way] >= 0.0 { inside[way] } else { -inside[way] };
    // He leaves with the speed that keeps him out, so that the next tick need not push again.
    let direction = out.unit_or(V3::UP);
    let toward = (him.vel - me.vel).dot(direction).min(0.0);
    f.shift(out, direction * (0.5 - toward).min(12.0 * DT.recip()));
}
