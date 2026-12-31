//! The hangar as a place to fight in: its walls, floor and roof; the jet that stands in it; what was put in for the game,
//! as boxes that are hit and seen alike; where somebody comes back; and the marks the computer walks between, with the ways
//! between them. All of it is invented, and nothing outside the hangar is used.

use crate::quad::room::{Block, JET, Room, jet};
use guns_core::math::atan2;
use guns_core::{Quat, V3, v3};
use guns_render::hall::Part;

/// How much room a person takes, and how high their eyes are, metres.
pub const ROUND: f64 = 0.30;
pub const EYES: f64 = 1.62;
/// Where the two stairs are, left to right: clear of the bench along the left wall.
const STAIRS: [f64; 2] = [-12.0, 11.8];
/// Three balls stand for a body: at these heights above the feet.
pub(super) const BALLS: [f64; 3] = [0.4, 1.0, 1.45];
/// Where the middle of the head is, how wide it is to a shot, and where the body ends.
pub const HEAD: f64 = 1.64;
pub const HEAD_ROUND: f64 = 0.19;
pub const BODY_ROUND: f64 = 0.30;
pub const BODY_TOP: f64 = 1.44;
/// How far apart two marks may be for a straight way to be laid between them.
const REACH: f64 = 4.6;

/// The highest step that is climbed: see [`super::rules::Rule::Step`].
pub fn step() -> f64 {
    super::rules::Rule::Step.value()
}

pub struct Arena {
    pub room: Room,
    /// What was put in, as it is seen.
    pub parts: Vec<Part>,
    /// Where somebody comes back: their feet, and which way they look.
    pub stands: Vec<(V3, f64)>,
    /// The marks the computer walks between.
    pub marks: Vec<V3>,
    /// From each mark, the marks that can be walked to from it in a straight line. Down from the gantry is one way only.
    pub ways: Vec<Vec<usize>>,
}

type Boxes = (Vec<Block>, Vec<Part>);

fn put(into: &mut Boxes, mid: V3, half: V3, tint: [f32; 3]) {
    into.0.push(Block { mid, att: Quat::IDENTITY, half });
    into.1.push(Part::new(mid, half, tint));
}

/// A crate this tall, its middle on the floor.
fn crate_at(into: &mut Boxes, x: f64, z: f64, tall: f64, tint: [f32; 3]) {
    put(into, v3(x, 0.5 * tall, z), v3(0.7, 0.5 * tall, 0.7), tint);
}

/// A crate to stand on, and the two lower ones before it that are the way up. `towards` is 1 ahead and -1 back.
fn crates(into: &mut Boxes, x: f64, z: f64, towards: f64, tint: [f32; 3]) {
    crate_at(into, x, z, 1.35, tint);
    crate_at(into, x, z + towards * 1.3, 0.9, [0.36, 0.27, 0.13]);
    put(into, v3(x, 0.225, z + towards * 2.1), v3(0.7, 0.225, 0.3), [0.36, 0.27, 0.13]);
}

impl Arena {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Arena {
        let mut boxes: Boxes = (Vec::new(), Vec::new());
        const OLIVE: [f32; 3] = [0.22, 0.25, 0.10];
        const BLUE: [f32; 3] = [0.08, 0.15, 0.33];
        const RUST: [f32; 3] = [0.40, 0.12, 0.05];
        const STEEL: [f32; 3] = [0.27, 0.29, 0.31];
        const PANEL: [f32; 3] = [0.16, 0.21, 0.29];

        // A gantry along the back wall, a stair up to it at each end, and panels along its edge with gaps to drop through.
        put(&mut boxes, v3(0.0, 3.125, -14.75), v3(13.9, 0.075, 1.15), STEEL);
        for (a, b) in [(-11.0, -10.2), (-8.8, -4.6), (-3.2, 1.0), (2.4, 6.6), (8.0, 10.8)] {
            put(&mut boxes, v3(0.5 * (a + b), 3.725, -13.66), v3(0.5 * (b - a), 0.525, 0.06), PANEL);
        }
        // Each goes all the way to the wall, so that nobody drops in behind it and cannot get out.
        for x in STAIRS {
            let (a, b) = if x < 0.0 { (-13.9, x + 0.8) } else { (x - 0.8, 13.9) };
            for i in 1..=9 {
                let top = 3.2 - 0.32 * f64::from(i);
                put(&mut boxes, v3(0.5 * (a + b), 0.5 * top, -14.0 + 0.8 * f64::from(i)), v3(0.5 * (b - a), 0.5 * top, 0.4), STEEL);
            }
        }

        // Crates: about the doors, in each side passage, and behind the jet. Each tall one has two lower ones as the way up.
        crates(&mut boxes, -5.6, 11.2, -1.0, BLUE);
        crates(&mut boxes, 5.6, 11.2, -1.0, RUST);
        put(&mut boxes, v3(-2.6, 0.225, 12.6), v3(0.6, 0.225, 0.6), OLIVE);
        put(&mut boxes, v3(2.6, 0.225, 12.6), v3(0.6, 0.225, 0.6), OLIVE);
        crates(&mut boxes, -9.0, 3.2, 1.0, RUST);
        put(&mut boxes, v3(-13.5, 0.9, 5.5), v3(0.5, 0.9, 1.5), PANEL);
        crates(&mut boxes, 9.0, 1.0, -1.0, BLUE);
        put(&mut boxes, v3(12.6, 0.225, 7.5), v3(0.7, 0.225, 0.7), OLIVE);
        put(&mut boxes, v3(11.3, 0.45, 8.3), v3(0.45, 0.45, 0.45), RUST);
        put(&mut boxes, v3(-3.2, 0.45, -10.2), v3(0.9, 0.45, 0.6), BLUE);
        put(&mut boxes, v3(-3.2, 0.225, -11.2), v3(0.9, 0.225, 0.4), BLUE);
        crate_at(&mut boxes, 3.4, -10.0, 1.35, OLIVE);
        put(&mut boxes, v3(3.4, 0.225, -8.75), v3(0.7, 0.225, 0.3), OLIVE);

        // The jet, so that what is hit is what is seen.
        const SKIN: [f32; 3] = [0.40, 0.41, 0.42];
        const DARK: [f32; 3] = [0.075, 0.080, 0.085];
        for (k, b) in jet().into_iter().enumerate() {
            let tint = match k {
                3 => [0.045, 0.06, 0.085],
                4 | 5 | 10 | 15 => DARK,
                _ => SKIN,
            };
            boxes.1.push(Part { mid: JET + b.mid, att: b.att, half: b.half, tint, edged: false });
        }

        // The doors stand open to the daylight, and nobody goes out: two of the game's own boxes close them.
        let shut = [
            Block { mid: v3(0.0, 3.2, 14.1), att: Quat::IDENTITY, half: v3(0.85, 3.2, 0.2) },
            Block { mid: v3(14.1, 1.5, -5.4), att: Quat::IDENTITY, half: v3(0.2, 1.5, 1.6) },
        ];
        let mut room = Room::new(V3::ZERO, 0.0);
        room.stand_among(boxes.0.iter().copied().chain(shut));

        let mut arena = Arena { room, parts: boxes.1, stands: Vec::new(), marks: Vec::new(), ways: Vec::new() };
        // On the floor that is there.
        let on = |p: V3| v3(p.x, arena.floor(p.x, p.z, p.y + step()), p.z);
        arena.stands = [
            v3(-11.9, 0.0, 12.6),
            v3(11.9, 0.0, 12.6),
            v3(-11.6, 0.0, -3.0),
            v3(11.9, 0.0, 6.5),
            v3(-4.2, 0.0, -12.3),
            v3(4.2, 0.0, -12.3),
            v3(-11.0, 3.2, -14.7),
            v3(11.4, 3.2, -14.7),
            v3(0.0, 3.2, -14.7),
            v3(-4.2, 0.0, -2.0),
            v3(4.2, 0.0, -2.0),
            v3(-3.0, 0.0, 11.2),
            v3(3.0, 0.0, 11.2),
            v3(12.95, 0.0, -3.4),
        ]
        .map(on)
        .into_iter()
        .map(|feet| {
            // Facing the middle of the floor.
            let to = v3(0.0, feet.y, 0.0) - feet;
            (feet, atan2(to.x, to.z))
        })
        .collect();
        arena.lay_marks();
        arena
    }

    /// The floor under a place: the highest top of anything upright that is there and not above `below`. 0 where nothing is.
    pub fn floor(&self, x: f64, z: f64, below: f64) -> f64 {
        let mut top = 0.0f64;
        for b in &self.room.blocks {
            if b.att.up().y < 0.9 {
                continue;
            }
            let q = b.att.unrotate(v3(x, b.mid.y, z) - b.mid);
            if q.x.abs() <= b.half.x + 1e-6 && q.z.abs() <= b.half.z + 1e-6 && b.mid.y + b.half.y <= below + 1e-9 {
                top = top.max(b.mid.y + b.half.y);
            }
        }
        top
    }

    /// Whether somebody standing with their feet at `feet` is into anything they could not step onto.
    pub fn free(&self, feet: V3) -> bool {
        !self.room.blocks.iter().filter(|b| b.mid.y + b.half.y > feet.y + step()).any(|b| BALLS.iter().any(|h| b.touch(feet + V3::UP * *h, ROUND).is_some()))
    }

    /// Whether a shot or a look gets from one place to another with nothing in the way.
    pub fn clear(&self, from: V3, to: V3) -> bool {
        self.room.clear(from, to) >= 1.0
    }

    /// How far along the way from one place to another something solid is, 0..1; 1 where there is nothing.
    pub fn solid_before(&self, from: V3, to: V3) -> f64 {
        self.room.clear(from, to)
    }

    /// Whether somebody at `a` walks in a straight line to `b`: every step of the way has floor under it no higher than a
    /// step, and nothing in the way of their body.
    pub fn walks(&self, a: V3, b: V3) -> bool {
        let steps = ((b - a).flat().length() / 0.2).ceil().max(1.0) as usize;
        let mut y = a.y;
        for i in 1..=steps {
            let p = a.lerp(b, i as f64 / steps as f64);
            y = self.floor(p.x, p.z, y + step());
            if !self.free(v3(p.x, y, p.z)) {
                return false;
            }
        }
        (y - b.y).abs() < 0.05
    }

    /// A mark on the floor every three metres each way where there is room to stand, the two stairs, and the gantry; and the
    /// ways between them.
    fn lay_marks(&mut self) {
        let mut marks: Vec<V3> = Vec::new();
        let add = |x: f64, z: f64, marks: &mut Vec<V3>| {
            let y = self.floor(x, z, step());
            if self.free(v3(x, y, z)) {
                marks.push(v3(x, y, z));
            }
        };
        for x in [-12.0, -9.0, -6.0, -3.0, 0.0, 3.0, 6.0, 9.0, 12.0] {
            for z in [-12.0, -9.0, -6.0, -3.0, 0.0, 3.0, 6.0, 9.0, 12.0] {
                add(x, z, &mut marks);
            }
        }
        for x in [-11.5, -9.5, -6.7, -3.9, -1.1, 1.7, 4.5, 7.3, 9.4] {
            marks.push(v3(x, 3.2, -14.4));
        }
        for x in STAIRS {
            marks.push(v3(x, self.floor(x, -4.6, step()), -4.6));
            marks.push(v3(x, 3.2, -14.2));
        }
        for (k, _) in self.stands.iter().enumerate() {
            add(self.stands[k].0.x, self.stands[k].0.z, &mut marks);
        }
        let ways = (0..marks.len())
            .map(|a| {
                (0..marks.len())
                    .filter(|&b| a != b && ((marks[a] - marks[b]).flat().length() <= REACH || stair(a, b, &marks)))
                    .filter(|&b| self.walks(marks[a], marks[b]))
                    .collect()
            })
            .collect();
        (self.marks, self.ways) = (marks, ways);
    }

    /// The nearest mark that somebody at a place can walk straight to, or the nearest of all where there is none.
    pub fn mark_near(&self, p: V3) -> usize {
        let mut all: Vec<usize> = (0..self.marks.len()).collect();
        all.sort_by(|&a, &b| (self.marks[a] - p).length_sq().total_cmp(&(self.marks[b] - p).length_sq()));
        all.iter().copied().find(|&k| self.walks(p, self.marks[k])).or(all.first().copied()).unwrap_or(0)
    }

    /// The marks to walk by from one to another, the first step first: the shortest way there is. Nothing when they are the
    /// same or no way leads from one to the other.
    pub fn way(&self, from: usize, to: usize) -> Vec<usize> {
        let n = self.marks.len();
        if from == to || n == 0 {
            return Vec::new();
        }
        let mut best = vec![f64::INFINITY; n];
        let mut came = vec![None; n];
        let mut done = vec![false; n];
        best[from] = 0.0;
        while let Some(at) = (0..n).filter(|&k| !done[k]).min_by(|&a, &b| best[a].total_cmp(&best[b])).filter(|&k| best[k].is_finite()) {
            if at == to {
                break;
            }
            done[at] = true;
            for &next in &self.ways[at] {
                let far = best[at] + (self.marks[next] - self.marks[at]).length();
                if far < best[next] {
                    (best[next], came[next]) = (far, Some(at));
                }
            }
        }
        if came[to].is_none() {
            return Vec::new();
        }
        let mut path = vec![to];
        while let Some(before) = came[path[path.len() - 1]] {
            if before == from {
                break;
            }
            path.push(before);
        }
        path.reverse();
        path
    }

    /// Whether two marks can be reached one from the other by two ways that share no step of the way: so that nobody
    /// holds the only way in.
    pub fn two_ways(&self, from: usize, to: usize) -> bool {
        let first = self.way(from, to);
        if first.is_empty() {
            return false;
        }
        let n = self.marks.len();
        let mut best = vec![f64::INFINITY; n];
        let mut seen = vec![false; n];
        best[from] = 0.0;
        loop {
            let Some(at) = (0..n).filter(|&k| !seen[k]).min_by(|&a, &b| best[a].total_cmp(&best[b])).filter(|&k| best[k].is_finite()) else {
                return false;
            };
            if at == to {
                return true;
            }
            seen[at] = true;
            for &next in &self.ways[at] {
                // The way that was found first is closed, step by step.
                if first.windows(2).any(|w| w[0] == at && w[1] == next) {
                    continue;
                }
                best[next] = best[next].min(best[at] + (self.marks[next] - self.marks[at]).length());
            }
        }
    }
}

/// Whether two marks are the foot of a stair and the top of it, so that one long way is laid along it.
fn stair(a: usize, b: usize, marks: &[V3]) -> bool {
    let (p, q) = (marks[a], marks[b]);
    p.x == q.x && STAIRS.contains(&p.x) && (p.y - q.y).abs() > 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    static ARENA: std::sync::LazyLock<Arena> = std::sync::LazyLock::new(Arena::new);

    #[test]
    fn nobody_comes_back_into_anything() {
        for (feet, _) in &ARENA.stands {
            assert!(ARENA.free(*feet) && (ARENA.floor(feet.x, feet.z, feet.y + step()) - feet.y).abs() < 1e-9, "{feet:?}");
        }
        for at in &ARENA.marks {
            assert!(ARENA.free(*at) && (ARENA.floor(at.x, at.z, at.y + step()) - at.y).abs() < 1e-9, "{at:?}");
        }
    }

    /// Wherever on the floor there is room to stand, on the way to it from anywhere above too, there is a way out.
    #[test]
    fn nobody_is_shut_in() {
        for i in -46..=46 {
            for j in -46..=46 {
                let (x, z) = (0.3 * f64::from(i), 0.3 * f64::from(j));
                let p = v3(x, ARENA.floor(x, z, step()), z);
                if ARENA.free(p) {
                    assert!(ARENA.walks(p, ARENA.marks[ARENA.mark_near(p)]), "{p:?}");
                }
            }
        }
    }

    #[test]
    fn there_is_a_way_from_everywhere_to_everywhere_and_two_to_most() {
        let n = ARENA.marks.len();
        assert!(n > 60, "{n} marks");
        let (mut one, mut two) = (0, 0);
        for a in 0..n {
            for b in 0..n {
                if a != b {
                    assert!(!ARENA.way(a, b).is_empty(), "no way from {a} to {b}");
                    one += 1;
                    two += ARENA.two_ways(a, b) as u32;
                }
            }
        }
        println!("{n} marks, {} ways, {two} of {one} pairs have two", ARENA.ways.iter().map(Vec::len).sum::<usize>());
        assert!(2 * two > one, "{two} of {one}");
    }

    #[test]
    fn the_floor_goes_up_by_a_step_at_a_time_and_the_jet_is_under_head_height() {
        // The stairs are nine steps of a third of a metre, each of which anybody climbs.
        for x in STAIRS {
            let mut y = 0.0;
            for i in (1..=9).rev() {
                let top = ARENA.floor(x, -14.0 + 0.8 * f64::from(i) - 0.2, y + step());
                assert!((top - y - 0.32).abs() < 1e-9 && top - y <= step(), "{x} {i}: {y} to {top}");
                y = top;
            }
            assert!((ARENA.floor(x, -14.2, y + step()) - 3.2).abs() < 1e-9, "the gantry is the last step");
        }
        // A crate of 0.45 is a step; of 0.9 is not.
        assert!(ARENA.floor(-5.6, 9.15, step()) > 0.4 && ARENA.floor(-5.6, 9.9, step()) < 0.1);
        // Under either wing a person stands.
        assert!(ARENA.free(v3(-4.2, 0.0, -2.0)) && ARENA.free(v3(4.2, 0.0, 0.0)) && !ARENA.free(v3(0.0, 0.0, 0.0)));
        // The doors are shut to feet.
        assert!(!ARENA.free(v3(0.0, 0.0, 13.8)) && !ARENA.free(v3(13.7, 0.0, -5.4)));
        // Nothing in the way under a wing; the wing itself in the way above it.
        assert!(ARENA.clear(v3(-4.2, EYES, -5.0), v3(-4.2, EYES, 0.0)) && !ARENA.clear(v3(-4.2, 2.0, -7.0), v3(-4.2, 2.0, 0.0)));
    }
}
