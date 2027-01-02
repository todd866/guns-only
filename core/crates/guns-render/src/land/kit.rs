//! The models that stand on the land. The file is written by assets/scenery/pack.py.

use super::LandError;
use super::bake::{chance, hash};
use super::broadleaf;
use super::conifer;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Corner {
    pub at: [f32; 3],
    /// And in the fourth place what it is made of; 0 is leaves, and a bough of a conifer is in conifer.rs.
    pub normal: [i8; 4],
    /// Square root of linear light, then openness to the sky.
    pub color: [u8; 4],
}

/// Near, far, and for trees a third version of a few triangles for when they are very far.
pub const VERSIONS: usize = 3;

// Solid leaf with instance tint, see scenery.wgsl.
const YUCCA: i8 = 14;
const FROND: i8 = 15;
const PALM_BARK: i8 = 16;

// See REDWOOD in scenery.wgsl. For bark, green stores a turn round the stem.
const REDWOOD: i8 = 13;

#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    /// First index and count for each version.
    pub spans: [(u32, u32); VERSIONS],
    /// How many of the last version's indices, from its first, do for a tree of some fifteen pixels: a crown without sprays.
    pub plain: u32,
    /// Lowest and highest corner.
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// Uses alpha-cutout boughs or impostors through every distance tier.
    pub cutout: bool,
}

impl Item {
    /// Other models for a distance than those it was filed with.
    pub fn set(&mut self, spans: [(u32, u32); VERSIONS]) {
        self.spans = spans;
        self.plain = spans[VERSIONS - 1].1;
    }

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

/// Baked conifer and broadleaf twig/impostor atlases carried in the optional `TREESHT1` trailer of `scenery.gws`.
pub struct TreeSheets {
    pub color: guns_models::textures::Picture,
    pub detail: guns_models::textures::Picture,
    pub snow: guns_models::textures::Picture,
    pub leaf_color: guns_models::textures::Picture,
    pub leaf_detail: guns_models::textures::Picture,
    pub leaf_winter: guns_models::textures::Picture,
}

impl TreeSheets {
    fn solid(w: u32, h: u32, px: [u8; 4]) -> guns_models::textures::Picture {
        guns_models::textures::Picture { width: w, height: h, texels: vec![px; (w * h) as usize] }
    }

    pub(super) fn fallback() -> TreeSheets {
        TreeSheets {
            color: Self::solid(16, 16, [72, 110, 74, 255]),
            detail: Self::solid(16, 16, [128, 128, 180, 128]),
            snow: Self::solid(16, 16, [0, 128, 128, 0]),
            leaf_color: Self::solid(16, 16, [180, 0, 128, 255]),
            leaf_detail: Self::solid(16, 16, [128, 128, 190, 180]),
            leaf_winter: Self::solid(16, 16, [80, 120, 60, 128]),
        }
    }

    fn read_trailer(tail: &[u8]) -> Result<TreeSheets, LandError> {
        if tail.len() < 12 || &tail[..8] != b"TREESHT1" {
            return Ok(Self::fallback());
        }
        let bad = |msg: &str| LandError(format!("tree sheets: {msg}"));
        let word = |at: usize| {
            tail.get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| bad("truncated trailer"))
        };
        let count = word(8)? as usize;
        let mut pos = 12usize;
        let (mut color, mut detail, mut snow) = (None, None, None);
        let (mut leaf_color, mut leaf_detail, mut leaf_winter) = (None, None, None);
        for _ in 0..count {
            let name_bytes = tail.get(pos..pos + 16).ok_or_else(|| bad("truncated sheet header"))?;
            let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_string();
            let len = word(pos + 16)? as usize;
            pos += 20;
            let blob = tail.get(pos..pos + len).ok_or_else(|| bad("truncated sheet bytes"))?;
            pos += len;
            let pic = guns_models::textures::Picture::read(blob).map_err(|e| bad(&e.to_string()))?;
            match name.as_str() {
                "tree_color" => color = Some(pic),
                "tree_detail" => detail = Some(pic),
                "tree_snow" => snow = Some(pic),
                "leaf_color" => leaf_color = Some(pic),
                "leaf_detail" => leaf_detail = Some(pic),
                "leaf_winter" => leaf_winter = Some(pic),
                _ => {}
            }
        }
        Ok(match (color, detail, snow) {
            (Some(color), Some(detail), Some(snow)) => {
                let lc = leaf_color.filter(|p| p.width == color.width && p.height == color.height)
                    .unwrap_or_else(|| Self::solid(color.width, color.height, [180, 0, 128, 255]));
                let ld = leaf_detail.filter(|p| p.width == detail.width && p.height == detail.height)
                    .unwrap_or_else(|| Self::solid(detail.width, detail.height, [128, 128, 190, 180]));
                let lw = leaf_winter.filter(|p| p.width == snow.width && p.height == snow.height)
                    .unwrap_or_else(|| Self::solid(snow.width, snow.height, [80, 120, 60, 128]));
                TreeSheets { color, detail, snow, leaf_color: lc, leaf_detail: ld, leaf_winter: lw }
            }
            _ => Self::fallback(),
        })
    }
}

pub struct Kit {
    pub items: Vec<Item>,
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub sheets: TreeSheets,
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
        let indices_end = first_index + 4 * indices;
        let indices: Vec<u32> = bytemuck::pod_collect_to_vec(block(first_index, indices_end)?);
        if indices.iter().any(|i| *i as usize >= corners.len()) {
            return Err(bad());
        }
        let sheets = TreeSheets::read_trailer(bytes.get(indices_end..).unwrap_or(&[]))?;
        let mut kit = Kit { items: Vec::new(), corners, indices, sheets };
        for i in 0..count {
            let at = 24 + i * ENTRY;
            let name = String::from_utf8_lossy(block(at, at + 32)?).trim_end_matches('\0').to_string();
            let (near, far) = ((word(at + 32)?, word(at + 36)?), (word(at + 40)?, word(at + 44)?));
            kit.add(name, near, far, rich).ok_or_else(bad)?;
        }
        super::company::add(&mut kit);
        kit.add_black_spruces(rich);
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
        self.items.push(Item { name: name.into(), spans: [span; VERSIONS], plain: span.1, low, high, cutout: false });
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
        let (mut low, mut high) = bounds(false);
        let (crown_low, crown_high) = bounds(true);
        let is_tree = crown_low[0] <= crown_high[0] && !name.starts_with("house") && !name.starts_with("farm");
        let pointed = name.starts_with("spruce");
        let leaf_kind = if is_tree && !pointed { broadleaf::Kind::of_name(&name) } else { None };
        let mut plain = far.1;
        let mut cutout = false;
        let spans = if is_tree {
            if pointed {
                let close = self.conifer(near, crown_low, crown_high, 0.06 * crown_high[1], false, if rich { &conifer::MAC } else { &conifer::TV });
                let middle = self.impostor(low, high, false, 3);
                let farthest = self.impostor(low, high, false, 2);
                plain = farthest.1;
                cutout = true;
                [close, middle, farthest]
            } else if let Some(kind) = leaf_kind {
                let (spans, m_low, m_high) = self.broadleaf(&name, kind, low, high, rich);
                low = m_low;
                high = m_high;
                plain = spans[2].1;
                cutout = true;
                spans
            } else {
                // The simpler models are smooth, and a smooth crown looks like clay. Loose sprays of
                // leaves give them the broken outline of the full one.
                let farthest = self.simple_crown(crown_low, crown_high, false);
                plain = farthest.1;
                let size = (crown_high[0] - crown_low[0]) * 0.10;
                [near, self.with_sprays(far, 64, size), if rich { self.with_sprays(farthest, 16, size * 1.7) } else { farthest }]
            }
        } else {
            [near, far, far]
        };
        self.items.push(Item { name, spans, plain, low, high, cutout });
        Some(())
    }

    /// Keep a tapered stem through every handoff. The near crown uses the spruce boughs,
    /// the other two the same crown and sprays as the distant conifers.
    pub(super) fn coast(&mut self, rich: bool) {
        let start = self.indices.len() as u32;
        let base = self.corners.len() as u32;
        // Alternate long buttresses with shaded hollows. Duplicate the first
        // column at one full turn so bark UVs never interpolate across the seam.
        const SIDES: u32 = 10;
        let profile = [(0.,1.75,0.94,0.40),(3.5,1.35,0.09,0.08),
                       (40.,0.70,0.,0.02),(64.,0.14,0.,0.02)];
        let rows = profile.len() as u32;
        for side in 0..=SIDES {
            let spoke = side % SIDES;
            let (s,c) = (spoke as f32 * core::f32::consts::TAU / SIDES as f32).sin_cos();
            let rib = if spoke.is_multiple_of(2) { 0.64 + 0.36*chance(hash(spoke as i32,0,231)) } else { 0. };
            for (y,core,flare,rise) in profile {
                let radius = core + rib*flare;
                let ny = rise*(0.35+rib);
                let unit = 127. / (1.0_f32 + ny*ny).sqrt();
                self.corners.push(Corner {
                    at: [radius*s,y,radius*c],
                    normal: [(s*unit) as i8,(ny*unit) as i8,(c*unit) as i8,REDWOOD],
                    color: [94+(spoke%3) as u8*7,((side*255+SIDES/2)/SIDES) as u8,0,
                            (225.-(1.-rib)*flare*58.) as u8],
                });
            }
            if side == SIDES { break; }
            for ring in 0..rows-1 {
                let a = base + side*rows + ring;
                let b = a + rows;
                self.indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        let stem = (start, self.indices.len() as u32 - start);
        let low = [-6.2, 23.0, -6.2];
        let high = [6.2, 70.0, 6.2];
        let near = self.conifer(stem, low, high, low[1], false, if rich { &conifer::MAC } else { &conifer::TV });
        let crown = self.simple_crown(low, high, true);
        let middle = self.conifer(stem, low, high, low[1], false, &conifer::FAR);
        let far = if rich { self.with_sprays(crown, 16, 3.0) } else { crown };
        let mut with_stem = |span: (u32, u32)| {
            let first = self.indices.len() as u32;
            for (at, count) in [stem, span] {
                self.indices.extend_from_within(at as usize..(at + count) as usize);
            }
            (first, self.indices.len() as u32 - first)
        };
        let spans = [near, middle, with_stem(far)];
        self.items.push(Item { name: "redwood".into(), spans, plain: stem.1 + crown.1, low: [-6.2, 0.0, -6.2], high, cutout: true });

        self.yucca(rich);
        self.palm(rich);
        self.sage(rich);
    }

    // A rosette of solid blades. Keep the tips fixed through every handoff,
    // removing the fold and then the bowed shoulder as the plant recedes.
    fn yucca(&mut self, rich: bool) {
        let mut spans = [(0, 0); VERSIONS];
        for (tier, span) in spans.iter_mut().enumerate() {
            let first = self.indices.len() as u32;
            for i in 0..24 {
                let pick = |seed| chance(hash(i, 73, seed));
                let (s, c) = (i as f32 * 2.399963 + 0.18 * pick(0)).sin_cos();
                let age = i as f32 / 23.;
                let reach = 0.12 + age * (0.71 + 0.17 * pick(1));
                let high = 1.2 - age * (0.79 + 0.26 * pick(2));
                let width = 0.055 + 0.033 * pick(3);
                let base = self.corners.len() as u32;
                let dry = (age * 4. - 2.7).clamp(0., 1.);
                let light = 0.86 + 0.24 * pick(4);
                let mut vertex = |d: f32, y: f32, w: f32, value: f32, open: u8| {
                    let v = light * value;
                    let tilt = w * 470.;
                    self.corners.push(Corner {
                        at: [s*d+c*w, y, c*d-s*w],
                        normal: [(-s*high*90.+c*tilt) as i8, (reach*113.) as i8,
                                 (-c*high*90.-s*tilt) as i8, YUCCA],
                        color: [(v*(111.+59.*dry)) as u8, (v*143.) as u8, (v*82.) as u8, open],
                    });
                };
                let root = if tier == 2 { width*1.55 } else { width*0.65 };
                vertex(0., 0., -root, 0.66, 112);
                vertex(0., 0., root, 0.66, 112);
                vertex(reach, high, 0., 1.18, 252);
                let faces: &[u32] = if tier == 2 {
                    &[0,1,2]
                } else {
                    let y = high*0.54 + 0.23*age;
                    vertex(reach*0.41, y, -width, 0.94, 204);
                    vertex(reach*0.41, y, width, 1.02, 204);
                    if tier == 0 && rich {
                        vertex(reach*0.41+0.025, y-0.019, 0., 0.76, 185);
                        &[0,1,5, 0,5,3, 5,1,4, 3,5,2, 5,4,2]
                    } else {
                        &[0,1,3, 3,1,4, 3,4,2]
                    }
                };
                self.indices.extend(faces.iter().map(|i| base+i));
            }
            *span = (first, self.indices.len() as u32 - first);
        }
        self.file("yucca", spans[0]);
        self.items.last_mut().unwrap().set(spans);
    }

    // Low desert scrub. Every branch starts in the soil. Keep the woody
    // fans when leaf cutouts thin out right beside the chase camera.
    fn sage(&mut self, rich: bool) {
        let mut spans = [(0,0); VERSIONS];
        for (tier, forks) in [if rich { 6 } else { 4 }, 2, 0].into_iter().enumerate() {
            let first = self.indices.len() as u32;
            for i in 0..11 {
                let pick = |seed| chance(hash(i, 42, seed));
                let (s,c) = (i as f32 * 2.399963).sin_cos();
                let r = (i as f32 / 10.).sqrt();
                let reach = r * (0.57 + 0.21*pick(1));
                let high = 1.04 - 0.47*r*r + 0.14*pick(2);
                let mut fan = |lo:f32, end:f32, side:f32, width:f32, light:u8, wood:bool| {
                    let base = self.corners.len() as u32;
                    let bend = |t:f32| (0.56*t + 0.44*t*t)*reach;
                    for (t,offset,shade) in [(lo,0.,0.56), (end*0.82,-width,0.91),
                                              (end,0.,1.), (end*0.82,width,0.8)] {
                        let d = bend(t);
                        let w = side*(t-lo)/(end-lo) + offset;
                        let v = (light as f32 * shade) as u8;
                        self.corners.push(Corner {
                            at: [s*d+c*w, high*t, c*d-s*w],
                            normal: [(s*96.) as i8,83,(c*96.) as i8,i8::from(wood)],
                            color: if wood { [v,v*4/5,v*3/5,178] } else { [v,v,v,225] },
                        });
                    }
                    self.indices.extend([base,base+1,base+2,base,base+2,base+3]);
                };
                if tier < 2 { fan(0.,0.79,0.,0.045,61,true); }
                fan(0.,1.,0.,if tier == 2 { 0.29 } else { 0.22 },113,false);
                for j in 0..forks {
                    let hand = if j%2 == 0 { -1. } else { 1. };
                    let tip = 0.64 + 0.33*pick(3+j);
                    fan(0.27,tip,hand*(0.13+0.22*pick(12+j)),0.11,103+(44.*pick(24+j)) as u8,false);
                }
            }
            spans[tier] = (first,self.indices.len() as u32-first);
        }
        self.items.push(Item { name:"bush_sage".into(), spans, plain:spans[2].1,
            low:[-1.,0.,-1.], high:[1.,1.18,1.], cutout: false });
    }

    fn palm(&mut self, rich: bool) {
        // One curved stem for every tier. Wider boots at the foot and
        // below the crown, with height in model space for the leaf scars.
        let start = self.indices.len() as u32;
        let base = self.corners.len() as u32;
        for side in 0..8 {
            let (s,c) = (side as f32 * core::f32::consts::TAU / 8.).sin_cos();
            for (y,r,lean,v) in [(0.,0.41,0.,87),(1.,0.28,0.04,131),(5.,0.21,0.25,148),
                                  (9.,0.19,0.14,119),(9.8,0.39,0.,86)] {
                self.corners.push(Corner { at:[r*s+lean,y,r*c], normal:[(127.*s) as i8,0,(127.*c) as i8,PALM_BARK],
                    color:[v,0,0,222] });
            }
            for k in 0..4 {
                let a = base+side*5+k;
                let b = base+(side+1)%8*5+k;
                self.indices.extend([a,b,b+1,a,b+1,a+1]);
            }
        }
        let stem_end = self.indices.len();
        let mut spans = [(start,0);VERSIONS];
        let near = if rich { (24,6) } else { (18,4) };
        for (tier,(count,steps)) in [near,(14,3),(8,2)].into_iter().enumerate() {
            let first = if tier == 0 { start } else { self.indices.len() as u32 };
            if tier != 0 { self.indices.extend_from_within(start as usize..stem_end); }
            for k in 0..count {
                // Interleave age classes so the short upright centre and
                // the drooping outer skirt survive every simplification.
                let pick = |seed| chance(hash(k, 37, seed));
                let (s,c) = (k as f32*2.399963 + 0.42*pick(0)).sin_cos();
                let age = (((k + 3*(k/8))%8) as f32 + pick(1))/8.;
                let reach = 1.15 + age*1.9 + 0.37*pick(2);
                let rise = 3.05 - 5.45*age;
                let bend = 0.49 + 1.10*age;
                let base = self.corners.len() as u32;
                for j in 0..=steps {
                    let t = j as f32 / steps as f32;
                    let y = 9.74 + t*rise + 4.*bend*t*(1.-t);
                    let slope = (rise + 4.*bend*(1.-2.*t))/reach;
                    let up = 124./(1.+slope*slope).sqrt();
                    let width = 0.043 + (0.48+0.17*pick(3))*4.*t*(1.-t);
                    let light = (88. + 43.*pick(4) + 24.*t) as u8;
                    for (side,u) in [(-width,0),(width,255)] {
                        self.corners.push(Corner {
                            at: [reach*t*s+side*c,y,reach*t*c-side*s],
                            normal: [(-s*slope*up) as i8,up as i8,(-c*slope*up) as i8,FROND],
                            color: [light,u,(255.*t) as u8,(154.+92.*t) as u8],
                        });
                    }
                    if j > 0 {
                        let a = base+2*(j-1);
                        self.indices.extend([a,a+1,a+2,a+2,a+1,a+3]);
                    }
                }
            }
            spans[tier] = (first,self.indices.len() as u32-first);
        }
        let plain = spans[VERSIONS - 1].1;
        self.items.push(Item {name:"palm".into(),spans,plain,low:[-3.5,0.,-3.5],high:[3.5,13.,3.5], cutout: false});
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
    fn palms_keep_their_centre_and_skirt_through_every_handoff() {
        for rich in [false,true] {
            let mut kit = kit(rich);
            kit.coast(rich);
            let palm = &kit.items[kit.find("palm").unwrap()];
            let mut previous = Vec::new();
            for ((first,count),limit) in palm.spans.into_iter().zip([if rich {352} else {208},148,96]) {
                assert!(count <= limit*3);
                let mut tips = Vec::new();
                let mut stem = [0; 2];
                for &i in &kit.indices[first as usize..(first+count) as usize] {
                    let v = kit.corners[i as usize];
                    if v.normal[3] == PALM_BARK {
                        stem[0] += usize::from(v.at[1] == 0.);
                        stem[1] += usize::from(v.at[1] >= 9.74);
                    }
                    assert!((0..3).all(|k| (palm.low[k]..=palm.high[k]).contains(&v.at[k])));
                    if v.normal[3] == FROND && v.color[2] == 255 { tips.push(v.at); }
                }
                assert_eq!(stem,[24,24]);
                assert!(tips.iter().any(|v| v[1] < 8.4));
                assert!(tips.iter().any(|v| v[1] > 12.));
                assert!(previous.is_empty() || tips.iter().all(|v| previous.contains(v)));
                previous = tips;
            }
        }
    }

    #[test]
    fn yucca_keeps_solid_blades_and_matching_tips() {
        for rich in [false, true] {
            let mut kit = kit(rich);
            kit.coast(rich);
            let item = &kit.items[kit.find("yucca").unwrap()];
            let mut tips = Vec::new();
            for ((first, count), triangles) in item.spans.into_iter().zip([if rich { 120 } else { 72 }, 72, 24]) {
                assert_eq!(count, triangles * 3);
                let mut found = Vec::new();
                for &index in &kit.indices[first as usize..(first+count) as usize] {
                    let v = kit.corners[index as usize];
                    assert_eq!(v.normal[3], YUCCA);
                    assert!((0..3).all(|k| (item.low[k]..=item.high[k]).contains(&v.at[k])));
                    if v.color[3] == 252 && !found.contains(&v.at) { found.push(v.at); }
                }
                assert_eq!(found.len(), 24);
                if tips.is_empty() { tips = found; } else { assert_eq!(tips, found); }
            }
        }
    }

    #[test]
    fn sage_keeps_its_roots_and_tips_across_distance_tiers() {
        for rich in [false,true] {
            let mut kit = kit(rich);
            kit.coast(rich);
            let sage = &kit.items[kit.find("bush_sage").unwrap()];
            for ((first,count),budget) in sage.spans.into_iter().zip([180,90,24]) {
                let points = kit.indices[first as usize..(first+count) as usize].iter().map(|&i| kit.corners[i as usize].at);
                assert!(points.clone().all(|p| (0..3).all(|i| (sage.low[i]..=sage.high[i]).contains(&p[i]))));
                assert!(points.clone().any(|p| p[1] == 0.));
                assert!(points.clone().any(|p| p[1] >= 1.));
                assert!(count/3 <= budget);
            }
        }
    }

    #[test]
    fn redwood_keeps_its_stem_and_high_crown_at_every_distance() {
        for rich in [true, false] {
            let mut kit = kit(rich);
            kit.coast(rich);
            let tree = &kit.items[kit.find("redwood").unwrap()];
            for (first, count) in tree.spans {
                let corners = kit.indices[first as usize..(first + count) as usize].iter().map(|i| kit.corners[*i as usize]);
                assert!(corners.clone().any(|c| c.at[1] == 0.0 && c.normal[3] == REDWOOD));
                assert!(corners.clone().all(|c| c.at[1] > 20.0 || c.normal[3] == REDWOOD));
                // Every bark face spans one tenth of a turn, including the join.
                for face in kit.indices[first as usize..(first+count) as usize].as_chunks::<3>().0 {
                    let bark = face.iter().map(|&i| kit.corners[i as usize]);
                    if bark.clone().all(|c| c.normal[3] == REDWOOD) {
                        let u = bark.map(|c| c.color[1]);
                        assert!(u.clone().max().unwrap() - u.min().unwrap() <= 26);
                    }
                }
                assert!(count / 3 <= if rich { 1600 } else { 900 });
            }
        }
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

    /// scenery.wgsl has a program for the cut-out trees and one for the rest, and neither knows what the other draws.
    #[test]
    fn a_cut_out_tree_is_made_only_of_what_its_program_draws() {
        use super::super::broadleaf::{LEAF_BARK, LEAF_IMPOSTOR, LEAF_TWIG};
        use super::super::conifer::{BOUGH, CORE, IMPOSTOR};
        for (rich, coast) in [(true, false), (false, false), (true, true), (false, true)] {
            let mut kit = kit(rich);
            if coast { kit.coast(rich); }
            for item in &kit.items {
                for (first, count) in item.spans {
                    for &i in &kit.indices[first as usize..(first + count) as usize] {
                        let stuff = kit.corners[i as usize].normal[3];
                        let boughs = [BOUGH, CORE, IMPOSTOR, LEAF_TWIG, LEAF_IMPOSTOR, LEAF_BARK].contains(&stuff);
                        // Bark has no number of its own that matters; leaves and redwood only grow on the coast.
                        assert!(if item.cutout { boughs || stuff == REDWOOD || (stuff == 0 && coast) || stuff == 1 } else { !boughs }, "{}: {stuff}", item.name);
                    }
                }
            }
        }
    }

    #[test]
    fn a_simple_crown_fills_the_place_of_the_real_one() {
        for (rich, corners) in [(true, 12..=120), (false, 12..=60)] {
            let kit = kit(rich);
            for tree in kit.items.iter().filter(|i| i.spans[2] != i.spans[1]) {
                let (first, count) = tree.spans[2];
                // Light aircraft have a simple model too, and no leaves. A tree in winter has none either, but costs as much.
                let near = tree.spans[0];
                let leafy = kit.indices[near.0 as usize..(near.0 + near.1) as usize].iter().any(|i| {
                    matches!(kit.corners[*i as usize].normal[3], 0 | super::super::conifer::BOUGH | super::super::broadleaf::LEAF_TWIG)
                });
                let bare = tree.name.starts_with("bare ");
                assert!(leafy == !(bare || tree.name.starts_with("plane ") || tree.name.starts_with("float ")), "{}", tree.name);
                assert!(!(leafy || bare) || corners.contains(&count), "{}: {count}", tree.name);
                let top = kit.indices[first as usize..(first + count) as usize].iter().map(|i| kit.corners[*i as usize].at[1]).fold(f32::MIN, f32::max);
                assert!((top / tree.height() - 1.0).abs() < 0.2, "{}: {top} against {}", tree.name, tree.height());
            }
        }
    }
}
