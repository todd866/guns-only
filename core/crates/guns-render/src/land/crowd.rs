//! Picks the trees and buildings in view and gathers them by model.
//!
//! Trees are taken a whole square at a time: each square keeps them ready to copy, sorted so that the
//! ones seen from farthest come first, and the graphics card does the arithmetic for each one. Only
//! close to the eye is every tree looked at, to choose how finely to draw it.

use std::ops::Range;

use guns_core::V3;

use super::kit::{Kit, VERSIONS};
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
    /// Sine and cosine of its heading.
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

/// Indices of a model, and which of the rows are drawn with it.
pub struct Batch {
    pub fade: Fade,
    pub indices: Range<u32>,
    pub rows: Range<u32>,
}

#[derive(Default)]
pub struct Crowd {
    pub draws: Vec<Batch>,
    /// Where each origin lies from the eye.
    pub origins: Vec<[f32; 4]>,
    /// Chosen one by one: by fade, then model, then version.
    piles: Vec<Vec<Placed>>,
}

/// Runs of trees taken as they stand, by model.
type Runs<'a> = Vec<Vec<&'a [Placed]>>;

// A 240 m square can straddle the horizon of several species. The vertex
// shader used to reject the same out-of-range tree once per vertex.
// Match scenery.wgsl in eye coordinates, keeping a small rounding margin.
fn in_tree_range(code: u8, sight: f32, distance2: f32) -> bool {
    let limit = share(code)*sight + 0.02;
    code == ALWAYS || distance2 <= limit*limit
}

fn distant_tree(p: &Placed, corner: [f32;3], sides: &[[f32;3];4], sight: f32, reach: f32, jet_wash: bool) -> bool {
    let [x,y,z] = core::array::from_fn(|i| corner[i]+p.at[i]);
    let distance2 = x*x+y*y+z*z;
    if !in_tree_range(p.tint[3],sight,distance2) { return false; }
    // Only a live wash segment can displace branches inside 700 m.
    if jet_wash && distance2 < 701.*701. { return true; }
    // Outside jet wash a forest crown widens by at most 1.95x, sinking by up to 2.805 heights.
    // Allow another metre for rotor wash and quantised rotations.
    let radius = 2.*reach*p.scale+1.;
    sides.iter().all(|&[a,b,c]| a*x+b*y+c*z+radius >= b.min(0.)*3.*p.tall)
}

impl Crowd {
    /// Choose, and write the rows into `placed`.
    #[allow(clippy::too_many_arguments)]
    pub fn gather(&mut self, gpu: &Gpu, placed: &wgpu::Buffer, view: &View, budget: &Budget, kit: &Kit, plants: &Plants, places: &Places, jet_wash: bool) {
        self.piles.resize_with(FADES.len() * kit.items.len() * VERSIONS, Vec::new);
        self.piles.iter_mut().for_each(Vec::clear);
        self.origins.clear();
        self.origins.resize(ORIGINS, [0.0; 4]);
        let from_eye = |p: V3| {
            let [x, y, z] = (p - view.eye).to_f32();
            [x, y, z, 0.0]
        };
        for (i, origin) in places.origins.iter().enumerate() {
            self.origins[i] = from_eye(*origin);
        }
        let mut runs: Runs<'_> = vec![Vec::new(); kit.items.len()];
        for square in plants.squares() {
            self.origins[square.origin as usize] = from_eye(square.corner);
            self.add_square(&mut runs, view, budget, kit, square, jet_wash);
        }
        for s in &places.standing {
            self.add_standing(view, budget, kit, s);
        }
        self.write(gpu, placed, kit, &runs);
    }

    /// Finest first, which is also nearest first, and those that are changing or cut out last, because the
    /// card cannot tell early what they hide. Whatever there is no room for is far away.
    fn write(&mut self, gpu: &Gpu, placed: &wgpu::Buffer, kit: &Kit, runs: &Runs<'_>) {
        self.draws.clear();
        let mut parts: Vec<&[Placed]> = Vec::new();
        let mut used = 0;
        let kinds = kit.items.len() * VERSIONS;
        for (k, fade) in FADES.into_iter().enumerate() {
            for (version, item) in (0..kinds).map(|i| (i / kit.items.len(), i % kit.items.len())) {
                let first = used;
                let pile = self.piles[k * kinds + item * VERSIONS + version].as_slice();
                let far: &[&[Placed]] = if fade == Fade::Whole && version == VERSIONS - 1 { &runs[item] } else { &[] };
                for part in core::iter::once(pile).chain(far.iter().copied()) {
                    let part = &part[..part.len().min(ROOM - used)];
                    parts.push(part);
                    used += part.len();
                }
                if used > first {
                    let (start, count) = kit.items[item].spans[version];
                    self.draws.push(Batch { fade, indices: start..start + count, rows: first as u32..used as u32 });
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

    fn add_square<'a>(&mut self, runs: &mut Runs<'a>, view: &View, budget: &Budget, kit: &Kit, square: &'a Square, jet_wash: bool) {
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
        for (item, range) in &square.groups {
            let all = &square.placed[range.clone()];
            // The rest are seen only from nearer than any part of this square is.
            let seen = &all[..all.partition_point(|p| share(p.tint[3]) * budget.sight > nearest)];
            let pile = item * VERSIONS;
            let reach = kit.items[*item].reach();
            if nearest > budget.simple {
                let visible = |p: &Placed| distant_tree(p,corner,&sides,budget.sight,reach,jet_wash);
                runs[*item].extend(seen.split(|p| !visible(p)).filter(|part| !part.is_empty()));
                continue;
            }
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
                let version = (away > ends[0][1]) as usize + (away > ends[1][1]) as usize;
                if away < LEAFY * LEAFY && version == 0 {
                    self.piles[Fade::Near as usize * kinds + pile].push(*p);
                } else if version < 2 && away > ends[version][0] {
                    self.piles[Fade::Out as usize * kinds + pile + version].push(*p);
                    self.piles[Fade::In as usize * kinds + pile + version + 1].push(*p);
                } else {
                    self.piles[pile + version].push(*p);
                }
            }
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distant_culling_keeps_the_crown_and_the_fade_band() {
        let tree = Placed { at:[0.;3], scale:1., turn:turned(0.), tint:[0,0,0,seen_from(0.5,true)], tall:10., origin:0 };
        let sees = |x,y,z,plane| distant_tree(&tree,[x,y,z],&[plane;4],1800.,11.,false);
        let side = [1.,0.,0.];
        assert!(sees(0.,0.,899.99,side));
        assert!(!sees(0.,0.,901.,side));
        assert!(sees(-20.,0.,800.,side));
        assert!(!sees(-30.,0.,800.,side));
        assert!(sees(-20.,0.,650.,side));
        assert!(!sees(-30.,0.,650.,side));
        let washed = |z| distant_tree(&tree,[-30.,0.,z],&[side;4],1800.,11.,true);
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
