//! Which hills stand between a place and the sun. The sun keeps still through a sortie, so one
//! sweep across the map answers for every height at once: anything lower than the answer is in shade.

use guns_core::V3;
use half::f16;

use super::{Gpu, bake::OUTLOOK, picture, write};
use guns_world::{FAR_HALF, FAR_NODES, FAR_SPACING, NEAR_NODES, NEAR_SPACING};

/// Maps that every shader of the world reads, in the air or on the ground. Empty until the land is
/// loaded, which leaves everything in the sun.
pub struct Hills {
    near: wgpu::Texture,
    far: wgpu::Texture,
    pub near_view: wgpu::TextureView,
    pub far_view: wgpu::TextureView,
}

impl Hills {
    pub fn new(gpu: &Gpu) -> Hills {
        let map = |label, side| picture(gpu, label, wgpu::TextureFormat::Rgba16Float, side, 1);
        let (near, far) = (map("near shade", NEAR), map("far shade", FAR_NODES));
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        Hills { near_view: view(&near), far_view: view(&far), near, far }
    }

    pub fn show(&self, gpu: &Gpu, shade: &HillShade) {
        write(gpu, &self.near, 0, NEAR, 0, bytemuck::cast_slice(&shade.near));
        write(gpu, &self.far, 0, FAR_NODES, 0, bytemuck::cast_slice(&shade.far));
    }
}

/// What [`Hills`] shows, for one place of the sun.
pub struct HillShade {
    pub sun: V3,
    pub near: Vec<[f16; 4]>,
    pub far: Vec<[f16; 4]>,
}

impl HillShade {
    /// Needs no graphics card. `heights` are the near and far grids, in steps of `step` metres, `seen` the share of sky in view and
    /// the valley floor, every 120 m, and `far_water` the share of water at each far node.
    pub fn cast(heights: [&[u16]; 2], step: f64, sun: V3, seen: &[[f32; 2]], far_water: &[f32]) -> HillShade {
        let side = NEAR;
        let every_other: Vec<u16> = (0..side * side).map(|k| heights[0][(k / side * NEAR_NODES + k % side) * 2]).collect();
        let (near, far) = sweep(&every_other, heights[1], step as f32, sun);
        let four = |a: f32, b: f32, c: f32, d: f32| [a, b, c, d].map(f16::from_f32);
        let between = |k: usize| {
            let along = |v: usize| (v / 2, (v / 2 + 1).min(OUTLOOK - 1), (v % 2) as f32 * 0.5);
            let ((i, i1, u), (j, j1, v)) = (along(k % side), along(k / side));
            let at = |i: usize, j: usize| seen[j * OUTLOOK + i];
            let mix = |c: usize| (at(i, j)[c] * (1.0 - u) + at(i1, j)[c] * u) * (1.0 - v) + (at(i, j1)[c] * (1.0 - u) + at(i1, j1)[c] * u) * v;
            [mix(0), mix(1)]
        };
        let mut rows = vec![[f16::ZERO; 4]; side * side];
        guns_world::work::rows(&mut rows, side, |j, row| {
            for (i, o) in row.iter_mut().enumerate() {
                let k = j * side + i;
                let [open, floor] = between(k);
                *o = four(near[k][0], near[k][1], open, floor);
            }
        });
        let far = far.iter().zip(far_water).map(|(s, water)| four(s[0], s[1], *water, 0.0)).collect();
        HillShade { sun, near: rows, far }
    }
}

/// Height below which the sun is hidden, metres, and how far off the hill that hides it is, kilometres.
type Shade = [f32; 2];

/// Lower than any land, but within reach of the 16-bit numbers this ends up in.
const OPEN: f32 = -9000.0;

pub const NEAR: usize = NEAR_NODES / 2;

/// For the near square every 60 m, and the far one every 480 m.
fn sweep(near: &[u16], far: &[u16], step: f32, sun: V3) -> (Vec<Shade>, Vec<Shade>) {
    let far = one(far, step, FAR_NODES, FAR_SPACING as f32, sun, |_, _| [OPEN, 0.0]);
    let near = one(near, step, NEAR, 2.0 * NEAR_SPACING as f32, sun, |east, north| {
        let cell = |v: f32| (((v as f64 + FAR_HALF) / FAR_SPACING).max(0.0) as usize).min(FAR_NODES - 1);
        far[cell(north) * FAR_NODES + cell(east)]
    });
    (near, far)
}

/// Walk away from the sun row by row. Each place looks one step toward the sun, at a place that has
/// already been answered.
fn one(heights: &[u16], metre: f32, side: usize, spacing: f32, sun: V3, beyond: impl Fn(f32, f32) -> Shade) -> Vec<Shade> {
    let flat = (sun.x * sun.x + sun.z * sun.z).sqrt().max(1e-6);
    let (east, north) = ((sun.x / flat) as f32, (sun.z / flat) as f32);
    let fall = (sun.y.max(0.01) / flat) as f32;
    let columns = east.abs() >= north.abs();
    let (main, other) = if columns { (east, north) } else { (north, east) };
    let slant = other / main.abs();
    let step = spacing * (1.0 + slant * slant).sqrt();
    let place = |a: usize, b: usize| if columns { b * side + a } else { a * side + b };
    let metres = |v: usize| v as f32 * spacing - side as f32 * spacing * 0.5;
    let mut out = vec![[OPEN, 0.0]; side * side];
    for walked in 0..side {
        let a = if main > 0.0 { side - 1 - walked } else { walked };
        let sunward = if main > 0.0 { a + 1 } else { a.wrapping_sub(1) };
        for b in 0..side {
            let from = b as f32 + slant;
            let first = from.floor();
            out[place(a, b)] = if walked == 0 || first < 0.0 || first as usize + 1 >= side {
                if columns { beyond(metres(a), metres(b)) } else { beyond(metres(b), metres(a)) }
            } else {
                let (p, q) = (place(sunward, first as usize), place(sunward, first as usize + 1));
                let part = from - first;
                let mix = |x: f32, y: f32| x * (1.0 - part) + y * part;
                let hill = mix(heights[p] as f32, heights[q] as f32) * metre;
                let shade = mix(out[p][0], out[q][0]);
                let km = step * 1e-3;
                if hill >= shade { [hill - step * fall, km] } else { [(shade - step * fall).max(OPEN), mix(out[p][1], out[q][1]) + km] }
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::deg;

    #[test]
    fn a_hill_shades_what_lies_behind_it() {
        // One peak of 500 m on a plain, sun due west at 10 degrees.
        let side = 128;
        let mut h = vec![0u16; side * side];
        h[64 * side + 64] = (500.0 / 0.05) as u16;
        let sun = V3::from_heading(deg(270.0), deg(10.0));
        let shade = one(&h, 0.05, side, 60.0, sun, |_, _| [OPEN, 0.0]);
        let east_of = |cells: usize| shade[64 * side + 64 + cells];
        let expected = 500.0 - 10.0 * 60.0 * (10f32).to_radians().tan();
        assert!((east_of(10)[0] - expected).abs() < 1.0, "{} {expected}", east_of(10)[0]);
        assert!((east_of(10)[1] - 0.6).abs() < 0.01);
        // Toward the sun, and far enough behind, the plain is lit.
        assert!(shade[64 * side + 54][0] < 0.0 && east_of(55)[0] < 0.0);
    }
}
