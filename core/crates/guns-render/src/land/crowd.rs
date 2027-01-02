//! Picks the trees and buildings in view and gathers them by model.
//!
//! Trees are taken a whole square at a time: each square keeps them ready to copy, sorted so that the
//! ones seen from farthest come first. Keep contiguous runs of visible distant trees. Only
//! close to the eye is every tree looked at, to choose how finely to draw it.

use std::ops::Range;

use guns_core::V3;

use super::kit::{Kit, VERSIONS};
use super::neighbourhood::District;
use super::patches::View;
use super::places::{Places, Standing};
use super::plants::{Plants, SQUARE, Square};
use super::{Budget, MAC, fallen};
use crate::Gpu;

/// The most trees and buildings drawn at once.
pub const ROOM: usize = 80_000;
/// Squares, and origins of groups of buildings, that can be in use at once.
pub const ORIGINS: usize = 1024;

/// One tree or building, as scenery.wgsl reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Placed {
    /// East, up and north of its origin, and its size.
    pub at: [f32; 3],
    pub scale: f32,
    /// Sine and cosine of its heading, scaled by relative width on spruce.
    pub turn: [i16; 2],
    /// Square root of the leaves' colour, and how far off it is seen: see `seen_from`.
    pub tint: [u8; 4],
    /// Its height, metres.
    pub tall: f32,
    /// Which origin.
    pub origin: u32,
}

/// Always drawn at full size, however far off.
pub const ALWAYS: u8 = 127;
const STEPS: f32 = 120.0;

/// Share of the greatest distance at which a tree is still drawn, in one byte. The top bit marks part
/// of a wood, whose trees grow wider as they thin out.
pub fn seen_from(share: f32, in_wood: bool) -> u8 {
    (share.clamp(0.0, 1.0) * STEPS) as u8 | if in_wood { 128 } else { 0 }
}

fn share(code: u8) -> f32 {
    (code & 127) as f32 / STEPS
}

pub fn turned(heading: f64) -> [i16; 2] {
    let (s, c) = heading.sin_cos();
    [s, c].map(|v| (v * 32767.0) as i16)
}

/// Whether a tree stands whole or is changing from one model to the next, when both are drawn, each in
/// the samples the other leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fade {
    Whole,
    /// So close that its leaves are cut out one by one.
    Near,
    /// The finer model on its way out, and the simpler one on its way in.
    Out,
    In,
}
const FADES: [Fade; 4] = [Fade::Whole, Fade::Near, Fade::Out, Fade::In];
/// Closer than this the leaves are cut out, metres. Keep in step with scenery.wgsl.
const LEAFY: f32 = 95.0;
/// The share of a model's range over which it changes to the next. Keep in step with scenery.wgsl.
const BAND: f32 = 0.15;
/// From here on a crown needs no sprays of leaves to break its outline, metres.
const PLAIN: f32 = 1_300.0;
/// Triangles of full models on a square metre that every machine draws as far off as it can. In a thicker wood the first
/// rows hide the others, and the full models end sooner, though never before this share of their range.
const THICK: f32 = 7.0;
const LEAST: f32 = 0.5;

/// What is left of the range of the full trees in a wood as thick as this.
pub(super) fn thinned(full: f32, thickness: f32) -> f32 {
    full * (THICK / thickness.max(THICK)).sqrt().max(LEAST)
}

// A short view range can end before the usual leaf cutout limit. Give
// the crossfade priority or the entire first transition is lost on TV.
fn tree_model(away2: f32, ends: &[[f32; 2]; 2]) -> (usize, Fade) {
    let version = usize::from(away2 > ends[0][1]) + usize::from(away2 > ends[1][1]);
    let fade = if version < 2 && away2 > ends[version][0] {
        Fade::Out
    } else if version == 0 && away2 < LEAFY * LEAFY {
        Fade::Near
    } else {
        Fade::Whole
    };
    (version, fade)
}

/// Indices of a model, and which of the rows are drawn with it.
pub struct Batch {
    pub fade: Fade,
    /// A tree of cut-out boughs, which has a program of its own.
    pub cutout: bool,
    pub indices: Range<u32>,
    pub rows: Range<u32>,
}

#[derive(Default)]
pub struct Crowd {
    pub draws: Vec<Batch>,
    /// Where each origin lies from the eye.
    pub origins: Vec<[f32; 4]>,
    /// Estimated screen-space rasterized scenery pixels (dots): `[total, alpha_tested]`.
    pub dots: [u64; 2],
    /// Chosen one by one: by fade, then model, then version.
    piles: Vec<Vec<Placed>>,
    // The kit and its crowd share the same lifetime. Only measure models
    // actually used by a planted square, once per loaded landscape.
    bounds: Vec<Option<Crown>>,
}

// A vertical cylinder encloses the rotating branches more tightly than
// a sphere whose radius includes the full height of a spruce.
#[derive(Clone, Copy)]
struct Crown { radius: f32, low: f32, high: f32, area: [f32; VERSIONS] }

impl Crown {
    fn measure(kit: &Kit, item: usize) -> Self {
        let mut bounds = Self { radius: 0., low: 0., high: 0., area: [0.0; VERSIONS] };
        // The procedural sprays and simplified crowns can reach beyond
        // the original mesh. Include both sides of every detail fade.
        for (tier, (first, count)) in kit.items[item].spans.into_iter().enumerate() {
            let mut sum = 0.0_f32;
            let idx = &kit.indices[first as usize..(first + count) as usize];
            for &i in idx {
                let [x, y, z] = kit.corners[i as usize].at;
                bounds.radius = bounds.radius.max(x * x + z * z);
                bounds.low = bounds.low.min(y);
                bounds.high = bounds.high.max(y);
            }
            for face in idx.as_chunks::<3>().0 {
                let [a, b, c] = face.map(|i| kit.corners[i as usize].at);
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let cr = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                sum += 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            }
            bounds.area[tier] = sum;
        }
        bounds.radius = bounds.radius.sqrt() * 1.001; // Quantised heading.
        bounds
    }

    fn support(self, [_,up,_]: [f32;3]) -> f32 {
        // Horizontal projection is at most one. Using that bound avoids
        // a square root and only overestimates on the top and bottom planes.
        self.radius + up*if up < 0. { self.low } else { self.high }
    }
}

/// Runs of trees taken as they stand, by model: those a crown with sprays is for, then those beyond [`PLAIN`].
type Runs<'a> = Vec<[Vec<&'a [Placed]>; 2]>;

// A 240 m square can straddle the horizon of several species. The vertex
// shader used to reject the same out-of-range tree once per vertex.
// Match scenery.wgsl in eye coordinates, keeping a small rounding margin.
fn in_tree_range(code: u8, sight: f32, distance2: f32) -> bool {
    let limit = share(code)*sight + 0.02;
    code == ALWAYS || distance2 <= limit*limit
}

fn distant_tree(p: &Placed, corner: [f32;3], sides: &[[f32;3];4], sight: f32, extent: &[f32;4], jet_wash: bool) -> bool {
    let [x,y,z] = core::array::from_fn(|i| corner[i]+p.at[i]);
    let distance2 = x*x+y*y+z*z;
    if !in_tree_range(p.tint[3],sight,distance2) { return false; }
    // Only a live wash segment can displace branches inside 700 m.
    if jet_wash && distance2 < 701.*701. { return true; }
    // Outside jet wash a forest
    // crown widens by at most 1.95x, sinking by up to 2.805 heights.
    // Allow another metre for rotor wash and quantised rotations.
    sides.iter().zip(extent).all(|(&[a,b,c],&r)|
        a*x+b*y+c*z+2.*r*p.scale+1. >= b.min(0.)*3.*p.tall)
}

impl Crowd {
    /// Choose, and write the rows into `placed`.
    #[allow(clippy::too_many_arguments)]
    pub fn gather(&mut self, gpu: &Gpu, placed: &wgpu::Buffer, view: &View, budget: &Budget, full: f32, pixel_scale: f32, kit: &Kit, plants: &Plants, places: &Places, district: &District, jet_wash: bool) {
        self.piles.resize_with(FADES.len() * kit.items.len() * VERSIONS, Vec::new);
        self.piles.iter_mut().for_each(Vec::clear);
        self.bounds.resize(kit.items.len(),None);
        self.dots = [0; 2];
        self.origins.clear();
        self.origins.resize(ORIGINS, [0.0; 4]);
        let from_eye = |p: V3| {
            let [x, y, z] = (p - view.eye).to_f32();
            [x, y, z, 0.0]
        };
        for (i, origin) in places.origins.iter().enumerate() {
            self.origins[i] = from_eye(*origin);
        }
        let mut runs: Runs<'_> = vec![Default::default(); kit.items.len()];
        let woods = Budget { full, ..*budget };
        // The nearest first here too: whatever there is no room for at the end should be far off.
        let mut squares: Vec<(f64, &Square)> = plants.squares().map(|s| {
            let to = s.corner - view.eye;
            ((to.x + SQUARE * 0.5).powi(2) + (to.z + SQUARE * 0.5).powi(2), s)
        }).collect();
        squares.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, square) in squares {
            self.origins[square.origin as usize] = from_eye(square.corner);
            self.add_square(&mut runs, view, &woods, pixel_scale, kit, square, jet_wash);
        }
        for s in &places.standing {
            self.add_standing(view, budget, kit, s);
        }
        self.add_district(view, budget, kit, district);
        // The nearest first, so that they hide the needles behind them before those are cut out and lit.
        let from_eye = |p: &Placed| {
            let o = self.origins[p.origin as usize];
            (o[0] + p.at[0]).powi(2) + (o[1] + p.at[1]).powi(2) + (o[2] + p.at[2]).powi(2)
        };
        for pile in self.piles.iter_mut().step_by(VERSIONS) {
            pile.sort_unstable_by(|a, b| from_eye(a).total_cmp(&from_eye(b)));
        }
        self.write(gpu, placed, kit, &runs);
    }

    /// Finest first, which is also nearest first, and those that are changing or cut out last, because the
    /// card cannot tell early what they hide. Whatever there is no room for is far away.
    fn write(&mut self, gpu: &Gpu, placed: &wgpu::Buffer, kit: &Kit, runs: &Runs<'_>) {
        self.draws.clear();
        let mut parts: Vec<&[Placed]> = Vec::new();
        let mut used = 0;
        // The runs of far trees share what those chosen one by one leave of the room.
        let mut spare = ROOM.saturating_sub(self.piles.iter().map(Vec::len).sum());
        let kinds = kit.items.len() * VERSIONS;
        for (k, fade) in FADES.into_iter().enumerate() {
            for (version, item) in (0..kinds).map(|i| (i / kit.items.len(), i % kit.items.len())) {
                let cutout = kit.items[item].cutout;
                if fade == Fade::Whole && cutout {
                    // Cutout conifers and impostors draw in Fade::Near so opaque scenery keeps early-Z.
                    continue;
                }
                let extra_whole = if fade == Fade::Near && cutout {
                    self.piles[item * VERSIONS + version].as_slice()
                } else {
                    &[]
                };
                let pile = self.piles[k * kinds + item * VERSIONS + version].as_slice();
                let last = (fade == Fade::Whole || (fade == Fade::Near && cutout)) && version == VERSIONS - 1;
                let [far, beyond]: [&[&[Placed]]; 2] = if last { runs[item].each_ref().map(Vec::as_slice) } else { [&[]; 2] };
                let (start, count) = kit.items[item].spans[version];
                let same_plain = count == kit.items[item].plain;
                let passes = if same_plain {
                    [(pile, extra_whole, far, beyond, count), (&[] as &[Placed], &[] as &[Placed], &[] as &[&[Placed]], &[] as &[&[Placed]], 0)]
                } else {
                    [(pile, extra_whole, far, &[] as &[&[Placed]], count), (&[], &[], beyond, &[], kit.items[item].plain)]
                };
                for (pile, extra, far, far2, count) in passes {
                    if count == 0 { continue; }
                    let first = used;
                    let pile = &pile[..pile.len().min(ROOM - used)];
                    parts.push(pile);
                    used += pile.len();
                    let extra = &extra[..extra.len().min(ROOM - used)];
                    parts.push(extra);
                    used += extra.len();
                    for part in far.iter().chain(far2.iter()) {
                        let part = &part[..part.len().min(spare)];
                        parts.push(part);
                        used += part.len();
                        spare -= part.len();
                    }
                    if used > first {
                        self.draws.push(Batch { fade, cutout, indices: start..start + count, rows: first as u32..used as u32 });
                    }
                }
            }
        }
        let Some(size) = wgpu::BufferSize::new((used * size_of::<Placed>()) as u64) else { return };
        // Straight into the memory the card copies from, rather than through a list of our own.
        let Some(mut rows) = gpu.queue.write_buffer_with(placed, 0, size) else { return };
        let mut at = 0;
        for part in parts {
            let bytes: &[u8] = bytemuck::cast_slice(part);
            rows.slice(at..at + bytes.len()).copy_from_slice(bytes);
            at += bytes.len();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_square<'a>(&mut self, runs: &mut Runs<'a>, view: &View, budget: &Budget, pixel_scale: f32, kit: &Kit, square: &'a Square, jet_wash: bool) {
        let to = square.corner - view.eye;
        let gap = |v: f64| v.max(-v - SQUARE).max(0.0);
        let level = gap(to.x).powi(2) + gap(to.z).powi(2);
        // Heights in a square lie within its range, so this is never more than the true distance.
        let below = (to.y + square.low).max(-to.y - square.high).max(0.0);
        let nearest = (level + below * below).sqrt() as f32;
        let half = V3 { x: SQUARE * 0.5, y: (square.low + square.high) * 0.5, z: SQUARE * 0.5 };
        let radius = (2.0 * (SQUARE * 0.5).powi(2) + ((square.high - square.low) * 0.5 + 25.0).powi(2)).sqrt();
        if nearest > budget.sight || !view.holds(square.corner + half, radius) {
            return;
        }
        // One square is small enough for 32-bit sums.
        let (corner, sides) = (to.to_f32(), view.sides.map(V3::to_f32));
        let kinds = kit.items.len() * VERSIONS;
        // Squared distances at which each of the first two models begins to go, and has gone.
        let ends = [budget.full, budget.simple].map(|end| [(end * (1.0 - BAND)).powi(2), end * end]);
        let mut dot_sum = 0.0_f64;
        let mut alpha_sum = 0.0_f64;
        for (item, range) in &square.groups {
            let all = &square.placed[range.clone()];
            // The rest are seen only from nearer than any part of this square is.
            let seen = &all[..all.partition_point(|p| share(p.tint[3]) * budget.sight > nearest)];
            if seen.is_empty() { continue; }
            let crown = *self.bounds[*item].get_or_insert_with(|| Crown::measure(kit,*item));
            let extent = sides.map(|plane| crown.support(plane));
            let pile = item * VERSIONS;
            let reach = kit.items[*item].reach();
            let cutout = kit.items[*item].cutout;
            if nearest > budget.simple {
                let area_far = crown.area[VERSIONS - 1];
                let visible = |p: &Placed| distant_tree(p,corner,&sides,budget.sight,&extent,jet_wash);
                for part in seen.split(|p| !visible(p)).filter(|part| !part.is_empty()) {
                    for p in part {
                        let [x, y, z] = core::array::from_fn(|k| corner[k] + p.at[k]);
                        let d2 = (x * x + y * y + z * z).max(4.0);
                        let d = f64::from(0.5 * area_far * p.scale * p.scale * pixel_scale / d2);
                        dot_sum += d;
                        if cutout { alpha_sum += d; }
                    }
                    runs[*item][usize::from(nearest > PLAIN)].push(part);
                }
                continue;
            }
            // Only tighten the test near the car, before the shader
            // widens distant crowns. Keep the broad bounds in jet wash.
            let close = if jet_wash { 0. } else { budget.sight * super::plants::DENSE };
            for p in seen {
                let middle = [corner[0] + p.at[0], corner[1] + p.at[1] + p.tall * 0.5, corner[2] + p.at[2]];
                let radius = reach * p.scale;
                if sides.iter().any(|n| n[0] * middle[0] + n[1] * middle[1] + n[2] * middle[2] < -radius) {
                    continue;
                }
                // Measured to the foot, as the shader does.
                let foot = middle[1] - p.tall * 0.5;
                let away = middle[0] * middle[0] + foot * foot + middle[2] * middle[2];
                if !in_tree_range(p.tint[3],budget.sight,away) { continue; }
                if away < close*close && nearest < close {
                    // Sinking starts at 90% of each species' range. Keep
                    // the wide bounds there. Rotor wash moves tips by <= 0.8 m.
                    let fixed = budget.sight * 0.89 * share(p.tint[3]);
                    if away < fixed*fixed && sides.iter().zip(extent).any(|(&[a,b,c],r)|
                        a*middle[0] + b*foot + c*middle[2] + r*p.scale + 0.82 < 0.) {
                        continue;
                    }
                }
                let (version, fade) = tree_model(away, &ends);
                let d2 = away.max(4.0);
                let d = f64::from(0.5 * crown.area[version] * p.scale * p.scale * pixel_scale / d2);
                dot_sum += d;
                if cutout || fade != Fade::Whole { alpha_sum += d; }
                self.piles[fade as usize * kinds + pile + version].push(*p);
                if fade == Fade::Out {
                    let d_in = f64::from(0.5 * crown.area[version + 1] * p.scale * p.scale * pixel_scale / d2);
                    dot_sum += d_in;
                    alpha_sum += d_in;
                    self.piles[Fade::In as usize * kinds + pile + version + 1].push(*p);
                }
            }
        }
        self.dots[0] += dot_sum as u64;
        self.dots[1] += alpha_sum as u64;
    }

    fn add_standing(&mut self, view: &View, budget: &Budget, kit: &Kit, s: &Standing) {
        let item = &kit.items[s.item];
        let away = (s.at - view.eye).length();
        let reach = item.reach() * s.placed.scale;
        // Dropped when smaller than about a pixel.
        if away as f32 > reach * 1_600.0 || !view.holds(s.at - V3::UP * fallen(away), reach as f64) {
            return;
        }
        let near = (15.0 + 7.5 * reach) * budget.full / MAC.full * 1.6;
        let version = (away as f32 > near) as usize + (away as f32 > near * 3.0) as usize;
        self.piles[s.item * VERSIONS + version].push(s.placed);
    }

    /// Frustum-cull streamed street-furniture chunks nearest first, respecting the per-frame instance budget.
    fn add_district(&mut self, view: &View, budget: &Budget, kit: &Kit, district: &District) {
        let sight = budget.street_sight as f64;
        let mut visible: Vec<(f64, &super::neighbourhood::DistrictChunk)> = district
            .chunks()
            .filter_map(|c| {
                let away = ((c.center - view.eye).length() - c.radius).max(0.0);
                (away < sight && view.holds(c.center - V3::UP * fallen(away), c.radius)).then_some((away, c))
            })
            .collect();
        visible.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut kept = 0usize;
        for (_, chunk) in visible {
            for s in &chunk.standing {
                if kept >= budget.street_max {
                    return;
                }
                let item = &kit.items[s.item];
                let reach = item.reach() * s.placed.scale;
                let yard_cap = if item.name.starts_with("yard_") {
                    Some(if matches!(item.name.as_str(), "yard_snowman" | "yard_sled" | "yard_shovel" | "yard_birdhouse") {
                        120.0_f64
                    } else {
                        260.0_f64
                    })
                } else {
                    None
                };
                let max_d = yard_cap.unwrap_or_else(|| (reach as f64 * 120.0).min(sight)).min(sight);
                let away = (s.at - view.eye).length();
                if away > max_d || !view.holds(s.at - V3::UP * fallen(away), reach as f64) {
                    continue;
                }
                let mut placed = s.placed;
                if let Some(cap) = yard_cap {
                    // Encode fade range in 120ths of `budget.sight` so scenery.wgsl sinks props smoothly at the cutoff.
                    let step = ((cap as f32 / budget.sight) * STEPS).floor().clamp(1.0, STEPS) as u8;
                    let fade_end = f64::from(step) / f64::from(STEPS) * f64::from(budget.sight);
                    if away > fade_end {
                        continue;
                    }
                    placed.tint[3] = step;
                }
                let version = usize::from(away > f64::from(budget.full) * 0.52 && item.spans[1] != item.spans[0] && item.spans[0].1 > 3000);
                self.piles[s.item * VERSIONS + version].push(placed);
                kept += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_bounds_include_wide_sprays_and_roots_at_every_detail() {
        let mut kit = Kit { items: vec![], corners: vec![], indices: vec![0,1,2], sheets: super::super::kit::TreeSheets::fallback() };
        for at in [[0.,12.,0.],[3.,4.,-4.],[1.,-2.,0.]] {
            kit.corners.push(super::super::kit::Corner { at, normal:[0;4], color:[0;4] });
        }
        kit.file("tree",(0,1));
        kit.items[0].set([(0,1),(1,1),(2,1)]);
        let crown = Crown::measure(&kit,0);
        let side = crown.support([1.,0.,0.]);
        assert!((5.0..5.01).contains(&side));
        assert!(side < kit.items[0].reach());
        assert!(crown.support([0.,-1.,0.]) >= 2.);
        assert!(crown.support([0.,1.,0.]) >= 12.);
    }

    #[test]
    fn leaf_cutouts_never_replace_either_tree_transition() {
        for budget in [super::super::TV, MAC] {
            for zoom in [1., 1.2, 2.] {
                let limits = [budget.full, budget.simple].map(|m| m * zoom);
                let ends = limits.map(|m| [(m * (1. - BAND)).powi(2), m * m]);
                let at = |m: f32| tree_model(m * m, &ends);
                assert_eq!(at(40.), (0, Fade::Near));
                for (v, end) in limits.into_iter().enumerate() {
                    let start = end * (1. - BAND);
                    assert_ne!(at(start - 0.01).1, Fade::Out);
                    for m in [start + 0.01, 0.5 * (start + end), end] {
                        assert_eq!(at(m), (v, Fade::Out));
                    }
                    assert_eq!(at(end + 0.01), (v + 1, Fade::Whole));
                }
            }
        }
    }

    #[test]
    fn narrow_crown_uses_height_only_on_tilted_planes() {
        let tree = Placed { at:[0.;3], scale:1., turn:turned(0.), tint:[0,0,0,seen_from(1.,true)], tall:18., origin:0 };
        let crown = Crown { radius:2., low:0., high:18., area:[0.; VERSIONS] };
        let sees = |x,y,plane| distant_tree(&tree,[x,y,800.],&[plane;4],1800.,&[crown.support(plane);4],false);
        assert!(!sees(-6.,0.,[1.,0.,0.]));
        assert!(sees(-4.9,0.,[1.,0.,0.]));
        assert!(sees(0.,-34.,[0.,1.,0.]));
        assert!(sees(0.,50.,[0.,-1.,0.]));
    }

    #[test]
    fn distant_culling_keeps_the_crown_and_the_fade_band() {
        let tree = Placed { at:[0.;3], scale:1., turn:turned(0.), tint:[0,0,0,seen_from(0.5,true)], tall:10., origin:0 };
        let sees = |x,y,z,plane| distant_tree(&tree,[x,y,z],&[plane;4],1800.,&[11.;4],false);
        let side = [1.,0.,0.];
        assert!(sees(0.,0.,899.99,side));
        assert!(!sees(0.,0.,901.,side));
        assert!(sees(-20.,0.,800.,side));
        assert!(!sees(-30.,0.,800.,side));
        assert!(sees(-20.,0.,650.,side));
        assert!(!sees(-30.,0.,650.,side));
        let washed = |z| distant_tree(&tree,[-30.,0.,z],&[side;4],1800.,&[11.;4],true);
        assert!(washed(650.));
        assert!(!washed(710.));
        assert!(sees(0.,40.,800.,[0.,-1.,0.]));
    }

    #[test]
    fn forest_square_straddles_the_last_row_of_short_plants() {
        for wood in [false,true] {
            let code = seen_from(0.125,wood);
            assert!(in_tree_range(code,1800.,224_f32.powi(2)));
            assert!(in_tree_range(code,1800.,225.01_f32.powi(2)));
            assert!(!in_tree_range(code,1800.,226_f32.powi(2)));
        }
        assert!(in_tree_range(ALWAYS,1800.,2400_f32.powi(2)));
    }

    #[test]
    fn a_byte_holds_how_far_a_tree_is_seen() {
        for (far, wood) in [(0.3, false), (1.0, true), (0.55, true)] {
            let code = seen_from(far, wood);
            assert!((share(code) - far).abs() < 0.01 && (code > 127) == wood && code != ALWAYS);
        }
    }
}
