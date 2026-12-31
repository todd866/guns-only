//! A spruce, bough by bough. The scenery file's own is a cloud of flat shards, good enough far off and painted cardboard
//! from the road. This takes its place close to, for about as many triangles: its trunk is kept, a dark middle stands round
//! that, and boughs go up it in a spiral, each a roof with a rib along the top and its two sides hanging. scenery.wgsl
//! cuts the twigs out of them, and lays the snow along the ribs.

use super::bake::{chance, hash};
use super::kit::{Corner, Kit};

/// Red identifies the whole bough. Green measures distance from the rib and blue
/// measures distance along it. Keep in step with scenery.wgsl.
pub(super) const BOUGH: i8 = 11;
/// And the dark of the crown behind them, which no snow or sun reaches.
const CORE: i8 = 12;
/// Where the ribs of a bough's roof stand along it and how wide it is there.
const STATIONS: [(f32, f32); 3] = [(0.0, 0.26), (0.42, 1.0), (1.0, 0.14)];

/// How a crown is put together.
pub(super) struct Crown {
    /// The long ones below, and the short ones above them.
    long: u32,
    short: u32,
    /// How high up the crown the short ones begin.
    change: f32,
    /// How steeply the lowest rise, how much more the topmost do, and how far each bends down again.
    rise: [f32; 2],
    bend: f32,
    /// Half the width of a long and of a short one for its length, and how far its sides hang for that.
    half: [f32; 2],
    sag: f32,
    /// The lines along a long one, from side to side, and whether the short ones are worth a bend.
    across: &'static [f32],
    bent: bool,
    /// How wide the dark middle is for the crown, and how much of the height it reaches.
    middle: [f32; 2],
}

pub(super) const TV: Crown = Crown { long: 52, short: 100, change: 0.36, rise: [-0.34, 1.02], bend: 0.30, half: [0.38, 0.50], sag: 0.66,
    across: &[-1.0, 0.0, 1.0], bent: false, middle: [0.31, 0.84] };
/// Seen from a car at the kerb on a large screen: rounded boughs that hide the trunk under their load.
pub(super) const MAC: Crown = Crown { long: 42, short: 106, change: 0.39, rise: [-0.25, 0.79], bend: 0.37, half: [0.50, 0.69], sag: 0.73,
    across: &[-1.0, -0.5, 0.0, 0.5, 1.0], bent: true, middle: [0.25, 0.84] };

/// From a hundred metres, for every machine: fewer boughs and wider ones, which nobody can count from there.
pub(super) const FAR: Crown = Crown { long: 14, short: 38, change: 0.30, rise: [-0.34, 0.80], bend: 0.36, half: [0.62, 0.92], sag: 0.50,
    across: &[-1.0, 0.0, 1.0], bent: false, middle: [0.58, 0.97] };

impl Kit {
    /// In the place of a model that fills this much room.
    pub(super) fn conifer(&mut self, near: (u32, u32), low: [f32; 3], high: [f32; 3], foot: f32, crown: &Crown) -> (u32, u32) {
        let first = self.indices.len() as u32;
        let old = near.0 as usize..(near.0 + near.1) as usize;
        for i in old.step_by(3) {
            let face: [u32; 3] = core::array::from_fn(|k| self.indices[i + k]);
            if self.corners[face[0] as usize].normal[3] != 0 { self.indices.extend(face); }
        }
        let tall = high[1];
        // The shards stick out a long way; the crown they were meant for does not.
        let wide = ((high[0] - low[0]) + (high[2] - low[2])) * 0.25 * 0.92;
        let salt = (tall * 10.0) as i32;
        // Widest a little above the ground, and a long thin top.
        let spread = |t: f32| wide * (1.0 - t).powf(0.74) * (0.80 + 1.6 * t).min(1.0);
        self.middle(foot, tall * crown.middle[1], |t| crown.middle[0] * spread(t));
        for i in 0..crown.long + crown.short {
            let pick = |n: u32| chance(hash(i as i32, salt, 80 + n));
            let long = i < crown.long;
            // Closer together toward the top, where they are shorter.
            let t = if long { crown.change * (i as f32 + pick(0)) / crown.long as f32 }
                else { 1.0 - (1.0 - crown.change) * (1.0 - ((i - crown.long) as f32 + pick(0)) / (crown.short as f32 + 1.0)).powf(1.35) };
            let stations = if long || crown.bent { &STATIONS[..] } else { &STATIONS[1..] };
            let (s, c) = (i as f32 * 2.399_963 + 0.7 * (pick(1) - 0.5)).sin_cos();
            // Taper the last whorls into an upright leader. A fixed minimum
            // branch length leaves a flat brush at the top of every spruce.
            let tip = ((t - 0.84) / 0.16).clamp(0.0, 1.0);
            let length = spread(t).max((0.026 - 0.018 * tip) * tall) * (0.80 + 0.36 * pick(2));
            // The young ones at the top reach up, and the old ones below hang under what they carry.
            let rise = crown.rise[0] + crown.rise[1] * t * t + 0.56 * tip * tip + 0.16 * (pick(3) - 0.5);
            let bends = rise - crown.bend * (1.0 - tip);
            let half = crown.half[usize::from(!long)] * length * (1.0 - 0.48 * tip) * (0.88 + 0.3 * pick(4));
            let root = foot + (tall * 0.985 - foot) * t;
            let across = if long { crown.across } else { TV.across };
            let base = self.corners.len() as u32;
            // An odd stride permutes the byte without repeating for 256 boughs.
            // Flat shader inputs must agree on both sides of every bend.
            let branch = (i as u8).wrapping_mul(157).wrapping_add(salt as u8);
            for &(ribs, width) in stations {
                // A short one starts at the trunk, as wide as it gets.
                let along = if !long && !crown.bent && ribs < 1.0 { 0.12 } else { ribs };
                let up = root + length * (rise * along.min(0.42) + bends * (along - 0.42).max(0.0));
                let (rib, w) = ([s * length * along, up, c * length * along], half * width);
                for &side in across {
                    // No two alike at the edge. The lowest rest on the ground.
                    let edge = side * if crown.bent { 0.82 + 0.18 * pick(if side < 0.0 { 6 } else { 7 }) } else { 1.0 };
                    let at = [rib[0] + c * w * edge, (rib[1] - crown.sag * w * edge * edge).max(0.0), rib[2] - s * w * edge];
                    // Out from the trunk as well as up, so that the whole tree is round in the light.
                    let n = [s * 0.55 + c * 0.75 * side, 0.85, c * 0.55 - s * 0.75 * side];
                    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
                    self.corners.push(Corner {
                        at,
                        normal: [(n[0] / l * 127.0) as i8, (n[1] / l * 127.0) as i8, (n[2] / l * 127.0) as i8, BOUGH],
                        color: [branch, byte(side.abs()), byte(along), byte((0.34 + 0.62 * along) * (0.72 + 0.28 * t))],
                    });
                }
            }
            let lines = across.len() as u32;
            for k in 0..stations.len() as u32 - 1 {
                for a in (0..lines - 1).map(|j| base + k * lines + j) {
                    self.indices.extend([a, a + 1, a + 1 + lines, a, a + 1 + lines, a + lines]);
                }
            }
        }
        (first, self.indices.len() as u32 - first)
    }

    /// The dark of the crown, that no light comes through. It ends below the top, where the boughs are too short to hide it.
    fn middle(&mut self, foot: f32, top: f32, spread: impl Fn(f32) -> f32) {
        const SIDES: u32 = 7;
        let base = self.corners.len() as u32;
        for k in 0..SIDES {
            let (s, c) = (k as f32 * core::f32::consts::TAU / SIDES as f32).sin_cos();
            let out = spread(0.0);
            self.corners.push(Corner { at: [s * out, foot, c * out], normal: [(s * 120.0) as i8, 20, (c * 120.0) as i8, CORE], color: [62, 62, 62, 50] });
        }
        self.corners.push(Corner { at: [0.0, top, 0.0], normal: [0, 60, 0, CORE], color: [80, 80, 80, 120] });
        self.indices.extend((0..SIDES).flat_map(|k| [k, (k + 1) % SIDES, SIDES].map(|i| base + i)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bough_has_one_distinct_pattern_from_trunk_to_tip() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap();
        for (rich, near) in [(false, &TV), (true, &MAC)] {
            let kit = Kit::read(&file, rich).unwrap();
            let mut tested = 0;
            for tree in kit.items.iter().filter(|i| i.name.starts_with("spruce")) {
                for (&(first, count), crown) in tree.spans.iter().zip([near, &FAR]) {
                    let mut ids = std::collections::BTreeSet::new();
                    for face in kit.indices[first as usize..(first + count) as usize].as_chunks::<3>().0.iter() {
                        let start = kit.corners[face[0] as usize];
                        if start.normal[3] != BOUGH { continue; }
                        assert!(face.iter().all(|&v| kit.corners[v as usize].color[0] == start.color[0]));
                        ids.insert(start.color[0]);
                    }
                    assert_eq!(ids.len(), (crown.long + crown.short) as usize, "{}", tree.name);
                    tested += 1;
                }
            }
            assert!(tested > 0);
        }
    }

    #[test]
    fn a_spruce_keeps_its_size_and_its_count() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap();
        // Television: no more than the shards did. Mac: for the few nearest.
        for (rich, most, boughs) in [(false, 900, TV.long * 8 + TV.short * 4), (true, 1_600, MAC.long * 16 + MAC.short * 8)] {
            let kit = Kit::read(&file, rich).unwrap();
            for tree in kit.items.iter().filter(|i| i.name.starts_with("spruce")) {
                let (first, count) = tree.spans[0];
                let corners: Vec<_> = kit.indices[first as usize..(first + count) as usize].iter().map(|i| kit.corners[*i as usize]).collect();
                assert!(count / 3 <= most, "{}: {} triangles", tree.name, count / 3);
                assert_eq!(corners.iter().filter(|c| c.normal[3] == BOUGH).count(), boughs as usize * 3, "{}", tree.name);
                let top = corners.iter().map(|c| c.at[1]).fold(f32::MIN, f32::max);
                let out = corners.iter().map(|c| c.at[0].hypot(c.at[2])).fold(0.0, f32::max);
                assert!((top / tree.height() - 1.0).abs() < 0.04, "{}: {top} against {}", tree.name, tree.height());
                assert!((0.7..1.35).contains(&(out / tree.spread())), "{}: {out} against {}", tree.name, tree.spread());
                assert!(corners.iter().filter(|c| c.normal[3] == BOUGH).all(|c| c.at[1] >= 0.0), "{}", tree.name);
            }
        }
    }
}
