//! What there is to fly into: boxes, at any angle. The hangar's come from its model, and the jet's are measured from its own.

use crate::course::{self, Gate};
use guns_core::{Quat, V3, v3};
use guns_render::models::living::hangar;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub mid: V3,
    pub att: Quat,
    pub half: V3,
}

impl Block {
    fn of([low, high]: hangar::Box) -> Block {
        let [low, high] = [low, high].map(|p| { let [x, y, z] = p.map(f64::from); v3(x, y, z) });
        Block { mid: (low + high) * 0.5, att: Quat::IDENTITY, half: (high - low) * 0.5 }
    }
    fn moved(self, by: V3, turn: Quat) -> Block {
        Block { mid: by + turn.rotate(self.mid), att: turn * self.att, half: self.half }
    }

    /// The way out for a ball that is into it, and how deep it is.
    pub fn touch(&self, p: V3, round: f64) -> Option<(V3, f64)> {
        let q = self.att.unrotate(p - self.mid);
        let h = self.half;
        if q.x.abs() > h.x + round || q.y.abs() > h.y + round || q.z.abs() > h.z + round {
            return None;
        }
        let near = v3(q.x.clamp(-h.x, h.x), q.y.clamp(-h.y, h.y), q.z.clamp(-h.z, h.z));
        let off = q - near;
        let far = off.length();
        if far > 1e-9 {
            return (far < round).then(|| (self.att.rotate(off * (1.0 / far)), round - far));
        }
        // Its middle is inside: out by the nearest side.
        let room = [h.x - q.x.abs(), h.y - q.y.abs(), h.z - q.z.abs()];
        let (out, deep) = if room[0] <= room[1] && room[0] <= room[2] {
            (V3::RIGHT * q.x.signum(), room[0])
        } else if room[1] <= room[2] {
            (V3::UP * q.y.signum(), room[1])
        } else {
            (V3::FORWARD * q.z.signum(), room[2])
        };
        Some((self.att.rotate(out), deep + round))
    }

    /// How much of the way from one place to another there is before it, 0..1, or nothing if it is not in the way.
    pub fn before(&self, from: V3, to: V3) -> Option<f64> {
        let (a, d) = (self.att.unrotate(from - self.mid), self.att.unrotate(to - from));
        let (mut enter, mut leave) = (0.0f64, 1.0f64);
        for (a, d, h) in [(a.x, d.x, self.half.x), (a.y, d.y, self.half.y), (a.z, d.z, self.half.z)] {
            if d.abs() < 1e-9 {
                if a.abs() > h {
                    return None;
                }
                continue;
            }
            let (s, t) = ((-h - a) / d, (h - a) / d);
            (enter, leave) = (enter.max(s.min(t)), leave.min(s.max(t)));
        }
        (enter <= leave).then_some(enter)
    }
}

/// The parts of the parked jet, from its middle: right, up and ahead. What is on one side is on the other too.
pub(crate) fn jet() -> Vec<Block> {
    const MIDDLE: [hangar::Box; 6] = [
        [[-1.3, -1.0, -5.7], [1.3, 0.55, 6.4]],
        [[-2.4, -1.0, -1.5], [2.4, 0.22, 4.8]],
        [[-0.55, -0.62, 6.4], [0.55, 0.42, 10.8]],
        [[-0.50, 0.40, 5.1], [0.50, 1.08, 8.3]],
        [[-1.1, -0.60, -5.95], [1.1, 0.55, -5.7]],
        [[-0.17, -1.95, 5.1], [0.17, -0.6, 6.1]],
    ];
    const SIDE: [hangar::Box; 5] = [
        [[1.3, -0.12, -4.5], [3.0, 0.20, 2.6]],
        [[3.0, -0.12, -4.4], [5.0, 0.16, 0.7]],
        [[5.0, -0.10, -4.2], [6.75, 0.10, -1.4]],
        [[1.9, 0.0, -7.5], [4.4, 0.18, -4.5]],
        [[1.55, -1.95, -1.35], [2.35, -0.9, -0.4]],
    ];
    let mut all: Vec<Block> = MIDDLE.map(Block::of).into();
    for b in SIDE.map(Block::of) {
        all.push(b);
        all.push(Block { mid: v3(-b.mid.x, b.mid.y, b.mid.z), ..b });
    }
    // The fins lean out.
    for side in [-1.0, 1.0] {
        let lean = Quat::from_axis_angle(V3::FORWARD, -side * 0.48);
        all.push(Block { mid: v3(2.25 * side, 1.75, -4.35), att: lean, half: v3(0.07, 1.50, 1.55) });
    }
    all
}

/// Everything round one hangar, in the world.
pub struct Room {
    pub at: V3,
    pub att: Quat,
    pub blocks: Vec<Block>,
    /// How many of them belong here for good.
    built: usize,
    /// What is gone through, one for each part. The last is landed on.
    pub gates: Vec<Gate>,
}

/// Where the jet stands in it, and where the chest that one flies from is, on the floor.
pub const JET: V3 = v3(0.0, 1.95, -1.0);
pub const CHEST: V3 = v3(4.4, 0.0, 19.0);
/// And whoever lends the thing.
pub const LENDER: V3 = v3(6.3, 0.0, 19.9);

impl Room {
    /// `at` is the middle of its floor.
    pub fn new(at: V3, heading: f64) -> Room {
        let att = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        let mut all: Vec<Block> = hangar::WALLS.into_iter().chain(hangar::beams()).chain(hangar::THINGS).map(Block::of).collect();
        all.extend(jet().into_iter().map(|b| b.moved(JET, Quat::IDENTITY)));
        all.push(Block::of(hangar::TOOLBOX).moved(CHEST, Quat::IDENTITY));
        all.push(Block { mid: LENDER + V3::UP * 0.9, att: Quat::IDENTITY, half: v3(0.3, 0.9, 0.25) });
        all.push(Block::of([[-hangar::HALF, -1.0, hangar::BACK], [hangar::HALF, hangar::SLAB, hangar::FRONT]]));
        // The ground, a long way each way.
        all.push(Block { mid: V3::UP * -5.0, att: Quat::IDENTITY, half: v3(4_000.0, 5.0, 4_000.0) });
        let gates = course::find("hangar").map_or(Vec::new(), |p| p.gates.iter().map(|g| g.stands(at, heading, 0.0)).collect());
        Room { at, att, gates, built: all.len(), blocks: all.into_iter().map(|b| b.moved(at, att)).collect() }
    }
    /// And these stand about outside it today.
    pub fn stand_among(&mut self, others: impl Iterator<Item = Block>) {
        self.blocks.truncate(self.built);
        self.blocks.extend(others);
    }

    /// From its own right, up and ahead to the world, and back.
    pub fn out(&self, p: V3) -> V3 {
        self.at + self.att.rotate(p)
    }
    pub fn own(&self, p: V3) -> V3 {
        self.att.unrotate(p - self.at)
    }

    /// How far there is nothing between two places, 0..1. For an eye that follows, and for a picture sent by radio.
    pub fn clear(&self, from: V3, to: V3) -> f64 {
        self.blocks.iter().filter_map(|b| b.before(from, to)).fold(1.0, f64::min)
    }
    /// How far below a place there is something, metres.
    pub fn under(&self, p: V3) -> f64 {
        const DEEP: f64 = 60.0;
        self.clear(p, p - V3::UP * DEEP) * DEEP
    }
    /// Whether a place is under its roof.
    pub fn indoors(&self, p: V3) -> bool {
        let q = self.own(p);
        q.x.abs() < f64::from(hangar::HALF) && q.y < f64::from(hangar::HIGH) && (f64::from(hangar::BACK)..f64::from(hangar::FRONT)).contains(&q.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_is_put_out_by_the_nearest_side() {
        let b = Block { mid: V3::ZERO, att: Quat::from_heading_pitch_bank(0.5, 0.2, 0.1), half: v3(1.0, 2.0, 3.0) };
        for (p, out) in [(v3(1.05, 0.0, 0.0), V3::RIGHT), (v3(0.0, -2.05, 1.0), -V3::UP), (v3(0.9, 0.0, 0.0), V3::RIGHT)] {
            let (way, deep) = b.touch(b.att.rotate(p), 0.1).unwrap();
            assert!((b.att.unrotate(way) - out).length() < 1e-6 && deep > 0.0, "{p:?} {way:?}");
            assert!(b.touch(b.att.rotate(p) + way * (deep + 1e-6), 0.1).is_none());
        }
        assert!(b.touch(v3(9.0, 0.0, 0.0), 0.1).is_none());
        assert!((b.before(b.att.rotate(v3(-3.0, 0.0, 0.0)), b.att.rotate(v3(1.0, 0.0, 0.0))).unwrap() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn it_can_be_seen_through_where_it_is_open() {
        let r = Room::new(v3(100.0, 64.0, -30.0), 0.0);
        let see = |a: V3, b: V3| r.clear(r.out(a), r.out(b));
        assert_eq!(see(v3(0.0, 3.5, 20.0), v3(0.0, 3.5, 12.0)), 1.0, "between the doors");
        assert!(see(v3(3.0, 3.0, 20.0), v3(3.0, 3.0, 12.0)) < 1.0);
        assert_eq!(see(v3(12.0, 1.5, -5.4), v3(18.0, 1.5, -5.4)), 1.0, "by the side door");
        assert!((r.under(r.out(CHEST + V3::UP * 2.0)) - 1.0).abs() < 1e-6);
        assert!(r.indoors(r.out(v3(0.0, 2.0, 0.0))) && !r.indoors(r.out(CHEST)));
    }
}
