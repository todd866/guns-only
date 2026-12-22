//! The old fields and the dirt lanes between them, on the map that draws them. The same sums as
//! parcels.wgsl, so that a lorry keeps to the ruts one can see.

use crate::chance::{chance, hash};
use guns_core::math::sin;

/// Metres between fields, roughly.
pub const PARCEL: f64 = 430.0;

pub type Cell = [i32; 2];

/// A field between its borders. Counted in parcels, before the borders are bent; [`place`] bends them.
#[derive(Clone, Copy)]
pub struct Field {
    pub cell: Cell,
    pub corners: [[f64; 2]; ROOM],
    /// The field across the border that runs from each corner to the next.
    pub across: [Cell; ROOM],
    pub sides: usize,
}

/// A field has eight neighbours, so it can have no more corners than this while it is being cut out.
const ROOM: usize = 16;

fn middle(cell: Cell) -> [f64; 2] {
    let jitter = |seed| 0.25 + 0.5 * chance(hash(cell[0], cell[1], seed));
    [cell[0] as f64 + jitter(401), cell[1] as f64 + jitter(402)]
}

/// Whether a border has a lane along it.
pub fn has_lane(a: Cell, b: Cell) -> bool {
    hash(a[0] + b[0], a[1] + b[1], 403) & 0xff < 95
}

/// A number that belongs to a field.
pub fn number(cell: Cell) -> u32 {
    hash(cell[0], cell[1], 404)
}

/// East and north, metres, of a spot counted in parcels.
pub fn place(q: [f64; 2]) -> [f64; 2] {
    let goal = q.map(|v| v * PARCEL);
    let mut p = goal;
    for _ in 0..12 {
        let bend = |b: f64, long: f64, short: f64| 26.0 * sin(b / long) + 9.0 * sin(b / short + 1.3);
        p = [goal[0] - bend(p[1], 231.0, 71.0), goal[1] - bend(p[0], 197.0, 83.0)];
    }
    p
}

impl Field {
    pub fn new(cell: Cell) -> Field {
        let own = middle(cell);
        let mut f = Field { cell, corners: [[0.0; 2]; ROOM], across: [cell; ROOM], sides: 4 };
        for (k, (x, y)) in [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)].into_iter().enumerate() {
            f.corners[k] = [own[0] + x, own[1] + y];
        }
        for k in (0..9).filter(|k| *k != 4) {
            let other = [cell[0] + k % 3 - 1, cell[1] + k / 3 - 1];
            f.cut(own, middle(other), other);
        }
        f
    }

    /// Keep the part nearer to `own` than to `there`.
    fn cut(&mut self, own: [f64; 2], there: [f64; 2], other: Cell) {
        let way = [there[0] - own[0], there[1] - own[1]];
        let half = [(there[0] + own[0]) * 0.5, (there[1] + own[1]) * 0.5];
        let beyond = |p: [f64; 2]| (p[0] - half[0]) * way[0] + (p[1] - half[1]) * way[1];
        let before = *self;
        self.sides = 0;
        for k in 0..before.sides {
            let (a, b) = (before.corners[k], before.corners[(k + 1) % before.sides]);
            let (da, db) = (beyond(a), beyond(b));
            let meet = || {
                let t = da / (da - db);
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            };
            if da <= 0.0 {
                self.push(a, before.across[k]);
                if db > 0.0 {
                    self.push(meet(), other);
                }
            } else if db <= 0.0 {
                self.push(meet(), before.across[k]);
            }
        }
    }

    fn push(&mut self, corner: [f64; 2], across: Cell) {
        if self.sides < ROOM {
            self.corners[self.sides] = corner;
            self.across[self.sides] = across;
            self.sides += 1;
        }
    }

    /// The border shared with another field: which side it is.
    fn border(&self, other: Cell) -> Option<usize> {
        (0..self.sides).find(|k| self.across[*k] == other)
    }

    pub fn corners(&self) -> &[[f64; 2]] {
        &self.corners[..self.sides]
    }
}

/// The most borders followed from one lane in each direction.
const FAR_ENOUGH: usize = 16;

/// A border as seen by someone walking along it with one field on the left and one on the right.
#[derive(Clone, Copy, PartialEq)]
struct Step {
    left: Cell,
    right: Cell,
}

impl Step {
    /// The same border whichever way it is walked, as something that can be put in order.
    fn name(self) -> [Cell; 2] {
        if self.left < self.right { [self.left, self.right] } else { [self.right, self.left] }
    }

    /// Both ends in the order they are passed.
    fn ends(self) -> Option<[[f64; 2]; 2]> {
        // Corners go round a field with it on the left, so walk its side as it stands.
        let f = Field::new(self.left);
        let k = f.border(self.right)?;
        Some([f.corners[k], f.corners[(k + 1) % f.sides]])
    }

    /// The lane that goes on where this one ends. Where three meet, two of them are one lane and the
    /// third stops, and all of them agree which.
    fn next(self) -> Option<Step> {
        let f = Field::new(self.left);
        let k = f.border(self.right)?;
        let ahead = f.across[(k + 1) % f.sides];
        let (left, right) = (Step { left: self.left, right: ahead }, Step { left: ahead, right: self.right });
        match (has_lane(self.left, ahead), has_lane(ahead, self.right)) {
            (false, false) => None,
            (true, false) => Some(left),
            (false, true) => Some(right),
            (true, true) => {
                let mut names = [self.name(), left.name(), right.name()];
                names.sort();
                let h = hash(self.left[0] + self.right[0] + ahead[0], self.left[1] + self.right[1] + ahead[1], 511);
                let stops = names[h as usize % 3];
                if stops == self.name() {
                    None
                } else if stops == left.name() {
                    Some(right)
                } else {
                    Some(left)
                }
            }
        }
    }
}

/// The whole lane that the border between two fields is part of, as a line on the map, if there is a
/// lane and this border is the one that names it. So every lane is found once.
pub fn lane(a: Cell, b: Cell) -> Option<Vec<[f64; 2]>> {
    if !has_lane(a, b) {
        return None;
    }
    let first = Step { left: a, right: b };
    first.ends()?;
    let follow = |from: Step| {
        let mut all = Vec::new();
        let mut now = from;
        while let Some(next) = now.next().filter(|n| all.len() < FAR_ENOUGH && n.name() != from.name()) {
            all.push(next);
            now = next;
        }
        all
    };
    let mut back = follow(Step { left: b, right: a });
    let ahead = follow(first);
    if back.iter().chain(&ahead).any(|s| s.name() < first.name()) {
        return None;
    }
    // A ring has been walked twice, once each way.
    if back.first().zip(ahead.last()).is_some_and(|(b, a)| b.name() == a.name()) {
        back.clear();
    }
    let turned = back.iter().rev().map(|s| Step { left: s.right, right: s.left });
    let mut line: Vec<[f64; 2]> = Vec::new();
    let mut end = None;
    for step in turned.chain([first]).chain(ahead) {
        let Some([from, to]) = step.ends() else { continue };
        // Borders bend, so take them a little at a time.
        for k in 0..12 {
            let t = k as f64 / 12.0;
            line.push(place([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]));
        }
        end = Some(place(to));
    }
    line.extend(end);
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_agree_on_their_border() {
        for k in 0..400 {
            let f = Field::new([k % 20 - 10, k / 20 - 7]);
            assert!(f.sides >= 3);
            for (side, other) in f.across[..f.sides].iter().enumerate() {
                assert_ne!(*other, f.cell, "a field without an end");
                let g = Field::new(*other);
                let back = g.border(f.cell).expect("the border is shared");
                let (a, b) = (f.corners[side], g.corners[(back + 1) % g.sides]);
                assert!((a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-9, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn every_lane_is_found_once_and_is_worth_driving() {
        let mut lanes = Vec::new();
        for (x, y) in (0..40 * 40).map(|k| (k % 40, k / 40)) {
            let f = Field::new([x, y]);
            for other in &f.across[..f.sides] {
                if f.cell < *other {
                    lanes.extend(lane(f.cell, *other));
                }
            }
        }
        let mut lengths: Vec<f64> = lanes.iter().map(|l| crate::route::length(l)).collect();
        lengths.sort_by(f64::total_cmp);
        println!("{} lanes, middle {:.0} m, ninth tenth {:.0} m, longest {:.0} m", lengths.len(), lengths[lengths.len() / 2], lengths[lengths.len() * 9 / 10], lengths[lengths.len() - 1]);
        assert!(lengths.iter().filter(|l| **l > 700.0).count() > 80);
        // No jumps along the way.
        assert!(lanes.iter().flat_map(|l| l.windows(2)).all(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()) < 90.0));
    }
}
