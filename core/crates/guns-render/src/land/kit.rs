//! The models that stand on the land. The file is written by assets/scenery/pack.py.

use super::LandError;
use super::bake::{chance, hash};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Corner {
    pub at: [f32; 3],
    /// And in the fourth place what it is made of; 0 is leaves.
    pub normal: [i8; 4],
    /// Square root of linear light, then openness to the sky.
    pub color: [u8; 4],
}

/// Near, far, and for trees a third version of a few triangles for when they are very far.
pub const VERSIONS: usize = 3;

#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    /// First index and count for each version.
    pub spans: [(u32, u32); VERSIONS],
    /// Lowest and highest corner.
    pub low: [f32; 3],
    pub high: [f32; 3],
}

impl Item {
    pub fn height(&self) -> f32 {
        self.high[1]
    }

    /// Half the width it covers on the ground.
    pub fn spread(&self) -> f32 {
        ((self.high[0] - self.low[0]) + (self.high[2] - self.low[2])) * 0.25
    }

    /// Radius of a ball round the origin that holds it all.
    pub fn reach(&self) -> f32 {
        let far = |k: usize| self.low[k].abs().max(self.high[k].abs());
        (far(0).powi(2) + far(1).powi(2) + far(2).powi(2)).sqrt()
    }
}

pub struct Kit {
    pub items: Vec<Item>,
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
}

const ENTRY: usize = 48;

impl Kit {
    /// `rich` gives far trees sprays of leaves too.
    pub fn read(bytes: &[u8], rich: bool) -> Result<Kit, LandError> {
        let bad = || LandError("the scenery file is damaged or from another version".into());
        let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(bad);
        if bytes.get(..8) != Some(b"GWSCENE1") {
            return Err(bad());
        }
        let (count, corners, indices) = (word(8)? as usize, word(12)? as usize, word(16)? as usize);
        let first_corner = 24 + count * ENTRY;
        let first_index = first_corner + corners * size_of::<Corner>();
        let block = |from: usize, to: usize| bytes.get(from..to).ok_or_else(bad);
        let corners: Vec<Corner> = bytemuck::pod_collect_to_vec(block(first_corner, first_index)?);
        let indices: Vec<u32> = bytemuck::pod_collect_to_vec(block(first_index, first_index + 4 * indices)?);
        if indices.iter().any(|i| *i as usize >= corners.len()) {
            return Err(bad());
        }
        let mut kit = Kit { items: Vec::new(), corners, indices };
        for i in 0..count {
            let at = 24 + i * ENTRY;
            let name = String::from_utf8_lossy(block(at, at + 32)?).trim_end_matches('\0').to_string();
            let (near, far) = ((word(at + 32)?, word(at + 36)?), (word(at + 40)?, word(at + 44)?));
            kit.add(name, near, far, rich).ok_or_else(bad)?;
        }
        super::company::add(&mut kit);
        Ok(kit)
    }

    pub fn find(&self, name: &str) -> Result<usize, LandError> {
        self.items.iter().position(|i| i.name == name).ok_or_else(|| LandError(format!("the scenery file has no {name}")))
    }

    /// Name a model whose triangles are already here.
    pub fn file(&mut self, name: &str, span: (u32, u32)) {
        let used = &self.indices[span.0 as usize..(span.0 + span.1) as usize];
        let (low, high) = used.iter().map(|i| self.corners[*i as usize].at).fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), at| {
            (core::array::from_fn(|k| low[k].min(at[k])), core::array::from_fn(|k| high[k].max(at[k])))
        });
        self.items.push(Item { name: name.into(), spans: [span; VERSIONS], low, high });
    }

    fn add(&mut self, name: String, near: (u32, u32), far: (u32, u32), rich: bool) -> Option<()> {
        self.indices.get(far.0 as usize..far.0 as usize + far.1 as usize)?;
        let used = self.indices.get(near.0 as usize..near.0 as usize + near.1 as usize)?;
        let bounds = |leaves_only: bool| {
            used.iter().map(|i| &self.corners[*i as usize]).filter(|c| !leaves_only || c.normal[3] == 0).fold(
                ([f32::MAX; 3], [f32::MIN; 3]),
                |(low, high), c| (core::array::from_fn(|k| low[k].min(c.at[k])), core::array::from_fn(|k| high[k].max(c.at[k]))),
            )
        };
        let (low, high) = bounds(false);
        let (crown_low, crown_high) = bounds(true);
        let is_tree = crown_low[0] <= crown_high[0] && !name.starts_with("house") && !name.starts_with("farm");
        let pointed = name.starts_with("spruce");
        let spans = if is_tree {
            // The simpler models are smooth, and a smooth crown looks like clay. Loose sprays of
            // leaves give them the broken outline of the full one.
            let farthest = self.simple_crown(crown_low, crown_high, pointed);
            let size = (crown_high[0] - crown_low[0]) * if pointed { 0.13 } else { 0.10 };
            [near, self.with_sprays(far, 64, size), if rich { self.with_sprays(farthest, 16, size * 1.7) } else { farthest }]
        } else {
            [near, far, far]
        };
        self.items.push(Item { name, spans, low, high });
        Some(())
    }

    /// A copy of a model with triangles of leaves standing out of its crown.
    fn with_sprays(&mut self, (first, count): (u32, u32), sprays: u32, size: f32) -> (u32, u32) {
        let start = self.indices.len() as u32;
        self.indices.extend_from_within(first as usize..(first + count) as usize);
        let corner = |kit: &Kit, face: u32, k: u32| kit.corners[kit.indices[(first + face * 3 + k) as usize] as usize];
        let leafy: Vec<(u32, f32)> = (0..count / 3)
            .filter(|f| corner(self, *f, 0).normal[3] == 0)
            .scan(0.0, |sum, f| {
                let [a, b, c] = [0, 1, 2].map(|k| corner(self, f, k).at);
                let (u, v): ([f32; 3], [f32; 3]) = (core::array::from_fn(|k| b[k] - a[k]), core::array::from_fn(|k| c[k] - a[k]));
                let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                *sum += (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                Some((f, *sum))
            })
            .collect();
        let Some(all) = leafy.last().map(|l| l.1) else { return (first, count) };
        for i in 0..sprays {
            let pick = |seed| chance(hash(i as i32, count as i32, 60 + seed));
            // Spread evenly over the surface: a share of the whole area picks the face.
            let want = (i as f32 + pick(0)) / sprays as f32 * all;
            let face = leafy[leafy.partition_point(|l| l.1 < want).min(leafy.len() - 1)].0;
            let [a, b, c] = [0, 1, 2].map(|k| corner(self, face, k));
            let (mut u, mut v) = (pick(1), pick(2));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let blend = |f: &dyn Fn(&Corner) -> f32| f(&a) * (1.0 - u - v) + f(&b) * u + f(&c) * v;
            let at: [f32; 3] = core::array::from_fn(|k| blend(&|c| c.at[k]));
            let n: [f32; 3] = core::array::from_fn(|k| blend(&|c| c.normal[k] as f32 / 127.0));
            // Two directions across the surface, turned by chance.
            let level = (n[0] * n[0] + n[2] * n[2]).sqrt().max(0.05);
            let (e, w) = ([n[2] / level, 0.0, -n[0] / level], [-n[0] * n[1] / level, level, -n[2] * n[1] / level]);
            let turn = pick(3) * core::f32::consts::TAU;
            let base = self.corners.len() as u32;
            let light = 0.40 + 0.22 * pick(4);
            for k in 0..3 {
                let (s, c) = (turn + k as f32 * 2.094).sin_cos();
                let long = size * (0.7 + 0.8 * pick(5 + k));
                // One point lifts off the crown, the others tuck in.
                let out = if k == 0 { 0.55 } else { -0.10 } * size;
                let place = core::array::from_fn(|j| at[j] + (e[j] * s + w[j] * c) * long + n[j] * out);
                let byte = |x: f32| (x * 255.0) as u8;
                let open = (a.color[3] as f32 / 255.0 * if k == 0 { 1.0 } else { 0.7 }).min(1.0);
                self.corners.push(Corner { at: place, normal: a.normal, color: [byte(light), byte(light), byte(light), byte(open)] });
                self.indices.push(base + k);
            }
        }
        (start, self.indices.len() as u32 - start)
    }

    /// A crown of twenty triangles, or for a conifer a cone, that fills the same space as the real one.
    fn simple_crown(&mut self, low: [f32; 3], high: [f32; 3], pointed: bool) -> (u32, u32) {
        let first = self.indices.len() as u32;
        let base = self.corners.len() as u32;
        let middle: [f32; 3] = core::array::from_fn(|k| (low[k] + high[k]) * 0.5);
        let half: [f32; 3] = core::array::from_fn(|k| (high[k] - low[k]) * 0.5);
        let mut corner = |at: [f32; 3], n: [f32; 3]| {
            let up = (at[1] - low[1]) / (high[1] - low[1]);
            let light = 0.42 + 0.14 * chance(hash(at[0].to_bits() as i32, at[2].to_bits() as i32, 3));
            let byte = |x: f32| (x * 255.0) as u8;
            let normal = n.map(|x| (x * 127.0) as i8);
            let open = (0.35 + 0.75 * up).min(1.0);
            self.corners.push(Corner { at, normal: [normal[0], normal[1], normal[2], 0], color: [byte(light), byte(light), byte(light), byte(open)] });
        };
        if pointed {
            const SIDES: u32 = 7;
            for k in 0..SIDES {
                let (s, c) = (k as f32 * core::f32::consts::TAU / SIDES as f32).sin_cos();
                let out = 0.72 + 0.2 * (k % 2) as f32;
                corner([middle[0] + s * half[0] * out, low[1], middle[2] + c * half[2] * out], [s * 0.9, 0.43, c * 0.9]);
            }
            corner([middle[0], high[1], middle[2]], [0.0, 1.0, 0.0]);
            self.indices.extend((0..SIDES).flat_map(|k| [k, (k + 1) % SIDES, SIDES].map(|i| base + i)));
        } else {
            // Twelve points of a ball, pushed in and out a little.
            let g = core::f32::consts::GOLDEN_RATIO;
            for (i, (a, b)) in [(-1.0, g), (1.0, g), (-1.0, -g), (1.0, -g)].into_iter().enumerate() {
                for (turn, p) in [[a, b, 0.0], [0.0, a, b], [b, 0.0, a]].into_iter().enumerate() {
                    let n = p.map(|x| x / (1.0 + g * g).sqrt());
                    let lump = 0.90 + 0.22 * chance(hash(i as i32, turn as i32, 7));
                    corner(core::array::from_fn(|k| middle[k] + n[k] * half[k] * lump), n);
                }
            }
            const FACES: [[u32; 3]; 20] = [
                [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
                [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
            ];
            // The table counts the points by which rectangle they are on; ours go round by point.
            let ours = |i: u32| (i % 4) * 3 + i / 4;
            self.indices.extend(FACES.iter().flatten().map(|i| base + ours(*i)));
        }
        (first, self.indices.len() as u32 - first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit(rich: bool) -> Kit {
        Kit::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap(), rich).unwrap()
    }

    #[test]
    fn everything_stands_on_the_ground_at_its_own_size() {
        let kit = kit(true);
        let oak = &kit.items[kit.find("oak_a").unwrap()];
        assert!(oak.spans[2] != oak.spans[1] && (oak.height() - 18.5).abs() < 0.6, "{}", oak.height());
        let tower = &kit.items[kit.find("control_tower").unwrap()];
        assert!(tower.spans[2] == tower.spans[1] && tower.height() > 25.0 && tower.low[1].abs() < 0.5);
        assert!(kit.find("castle").is_err());
        assert!(Kit::read(b"GWSCENE1", true).is_err());
    }

    #[test]
    fn a_simple_crown_fills_the_place_of_the_real_one() {
        for (rich, corners) in [(true, 21..=120), (false, 21..=60)] {
            let kit = kit(rich);
            for tree in kit.items.iter().filter(|i| i.spans[2] != i.spans[1]) {
                let (first, count) = tree.spans[2];
                // Light aircraft have a simple model too, and no leaves.
                let near = tree.spans[0];
                let leafy = kit.indices[near.0 as usize..(near.0 + near.1) as usize].iter().any(|i| kit.corners[*i as usize].normal[3] == 0);
                assert!(leafy == !(tree.name.starts_with("plane ") || tree.name.starts_with("float ")), "{}", tree.name);
                assert!(!leafy || corners.contains(&count));
                let top = kit.indices[first as usize..(first + count) as usize].iter().map(|i| kit.corners[*i as usize].at[1]).fold(f32::MIN, f32::max);
                assert!((top / tree.height() - 1.0).abs() < 0.2, "{}: {top} against {}", tree.name, tree.height());
            }
        }
    }
}
