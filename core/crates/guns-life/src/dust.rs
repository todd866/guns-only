//! Dust behind wheels. Each puff belongs to the moment it was raised, so it stands where it was left
//! and only the wind moves it. Most fade in a few seconds, and fewer and fewer are left to grow wide
//! and hang, so that a plume half a mile long costs no more than a hundred puffs.

use crate::chance::{many, wander};
use crate::country::Country;
use crate::picture::{PUFFS, Puff, Sight};
use crate::route::{Route, Surface};
use guns_core::V3;
use guns_core::math::{exp, pow, smoothstep};

/// Seconds between one puff and the next.
const EVERY: f64 = 0.085;
/// How long a puff lasts: every other one briefly, half of the rest longer, and so on.
const LIVES: [f64; 5] = [3.0, 7.0, 15.0, 31.0, 60.0];

/// What follows from the age of a puff alone, looked up because working it out is slow.
pub struct Ageing {
    rows: Vec<[f64; 4]>,
}

const ROWS_A_SECOND: f64 = 16.0;

impl Default for Ageing {
    fn default() -> Ageing {
        let row = |k: usize| {
            let age = k as f64 / ROWS_A_SECOND;
            // How it has grown, how far it was dragged along, how long the wind has had it, how thin it is.
            [pow(age, 0.62), 0.35 * (1.0 - exp(-age / 0.7)), age - 2.5 * (1.0 - exp(-age / 2.5)), exp(-age / 30.0) / (1.0 + age / 15.0)]
        };
        Ageing { rows: (0..=(LIVES[LIVES.len() - 1] * ROWS_A_SECOND) as usize + 1).map(row).collect() }
    }
}

impl Ageing {
    fn at(&self, age: f64) -> [f64; 4] {
        let place = age * ROWS_A_SECOND;
        let k = (place as usize).min(self.rows.len() - 2);
        let t = place - k as f64;
        core::array::from_fn(|i| self.rows[k][i] + (self.rows[k + 1][i] - self.rows[k][i]) * t)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plume<'a> {
    pub route: &'a Route,
    /// The time on the route's own clock.
    pub time: f64,
    pub seed: u32,
    /// Metres from the front of the vehicle to where it raises dust.
    pub behind: f64,
    /// 1 for a pickup.
    pub strength: f64,
    pub color: [f32; 3],
}

pub fn color(surface: Surface) -> [f32; 3] {
    match surface {
        Surface::Gravel => [0.64, 0.60, 0.53],
        _ => [0.63, 0.515, 0.37],
    }
}

/// How many of the shortest-lived kinds are left out, so far off that they would not be seen.
fn coarseness(away: f64) -> u32 {
    (away > 900.0) as u32 + (away > 1_800.0) as u32 + (away > 3_600.0) as u32
}

/// At most how many puffs a plume this far away takes.
pub fn cost(away: f64) -> usize {
    let first = coarseness(away);
    (first..LIVES.len() as u32)
        .map(|k| {
            let last = k as usize == LIVES.len() - 1;
            (LIVES[k as usize] / (EVERY * f64::from(1u32 << k) * if last { 1.0 } else { 2.0 })).ceil() as usize + 1
        })
        .sum()
}

/// Add the puffs of one plume, the farthest first as nearly as a line can be.
pub fn raise(plume: &Plume<'_>, sight: &Sight, wind: V3, land: &dyn Country, ageing: &Ageing, out: &mut Vec<Puff>) {
    let eye = sight.eye;
    let head = plume.route.at_time(plume.time);
    let away = (head.at - eye).length();
    let coarse = coarseness(away);
    let step = 1i64 << coarse;
    let start = out.len();
    let mut back = plume.route.back_from(plume.time);
    // Counted on the vehicle's own clock.
    let newest = ((plume.time / EVERY).floor() as i64).div_euclid(step) * step;
    let oldest = LIVES[LIVES.len() - 1];
    let mut n = newest;
    loop {
        let raised = n as f64 * EVERY;
        let age = plume.time - raised;
        // On a road that is left at its end, nobody was on it before they joined.
        let joined = !plume.route.through || age <= plume.time.rem_euclid(plume.route.period());
        if age > oldest || !joined || out.len() == PUFFS {
            break;
        }
        let spot = back.at(raised);
        let kind = (n.trailing_zeros() as usize).min(LIVES.len() - 1);
        let life = LIVES[kind];
        if age < life {
            let speed = spot.vel.length();
            // Eight numbers at once. A step of 1/255 is fine enough for dust.
            let bits = many(n as u64 ^ (plume.seed as u64) << 32);
            let pick = |what: u32| (bits >> (8 * what) & 0xff) as f64 * (1.0 / 255.0);
            // Dry patches and damp ones, and more from fast wheels.
            let patchy = 0.78 + 0.22 * wander(spot.along / 43.0, plume.seed ^ 5) + 0.12 * wander(spot.along / 13.0, plume.seed ^ 6);
            let raised_by = plume.strength * spot.dust * smoothstep(speed, 1.0, 15.0) * patchy;
            let way = spot.vel * (1.0 / speed.max(1e-3));
            // No two billows are the same size, and some of the large ones stand well clear of the rest.
            let bold = pick(1) * pick(1);
            let [grown, dragged, blown, thin] = ageing.at(age);
            let radius = (0.60 + 1.45 * grown * (0.78 + 0.62 * bold)) * (0.7 + 0.3 * plume.strength) * (1.0 + 0.10 * coarse as f64);
            // It is dragged along at first, and the wind takes it over slowly.
            let dragged = speed * (dragged + (pick(0) - 0.5) * EVERY * f64::from(1u32 << kind));
            let side = V3 { x: way.z, y: 0.0, z: -way.x } * ((pick(2) - 0.5) * (0.8 + 1.5 * grown));
            let mut at = spot.at - way * plume.behind + way * dragged.min(plume.behind + speed * age) + side + wind * (blown * (0.75 + 0.5 * pick(3)));
            if !sight.holds(at, radius * 2.0 + 12.0) {
                n -= step;
                continue;
            }
            let ground = if blown > 1.0 { land.height(at.x, at.z).max(spot.at.y - 30.0) } else { spot.at.y };
            let above = 0.25 + radius * (0.30 + 0.45 * pick(4) * (1.0 + bold)) + 0.08 * age * pick(5);
            at.y = ground + above;
            let ends = smoothstep(age, 0.0, 0.10) * (1.0 - smoothstep(age, life * 0.5, life));
            let thick = 0.66 * raised_by.min(1.3) * thin * ends;
            if thick > 0.004 {
                out.push(Puff { at, radius: radius as f32, thick: thick.min(0.92) as f32, color: plume.color, above: above as f32, seed: pick(6) as f32, age: age as f32, lies: way.heading() as f32 });
            }
        }
        n -= step;
    }
    // Written newest first. Turn them over when the vehicle is nearer than its trail.
    let tail = out[start..].last().map_or(0.0, |p| (p.at - eye).length_sq());
    if tail > away * away {
        out[start..].reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;
    use crate::route::Manner;

    #[test]
    fn a_puff_stays_where_it_was_raised_and_a_plume_costs_what_it_says() {
        let route = Route::there_and_back(&[[0.0, 0.0], [1500.0, 0.0]], &Manner::road(Surface::Dirt, 18.0), &Prairie);
        let plume = |time| Plume { route: &route, time, seed: 3, behind: 2.0, strength: 1.0, color: [0.5; 3] };
        let ageing = Ageing::default();
        // Looking everywhere at once.
        let down = |eye: V3| Sight::all_round(eye);
        for (eye, far) in [(V3::ZERO, 300.0), (V3 { x: 0.0, y: 2500.0, z: 0.0 }, 2500.0)] {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            raise(&plume(60.0), &down(eye), V3::ZERO, &Prairie, &ageing, &mut a);
            raise(&plume(60.0 + 1.0 / 60.0), &down(eye), V3::ZERO, &Prairie, &ageing, &mut b);
            assert!(a.len() > 20 && a.len() <= cost(far), "{} of {}", a.len(), cost(far));
            // Each is found again close by in the next picture.
            for p in a.iter().filter(|p| p.age > 1.0 && p.thick > 0.05) {
                let same = b.iter().find(|q| q.seed == p.seed && q.lies == p.lies && (q.age - p.age - 1.0 / 60.0).abs() < 1e-3).expect("it is still there");
                assert!((same.at - p.at).length() < 0.12 && (same.thick - p.thick).abs() < 0.02);
            }
        }
    }
}
