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
    pub generation: u64,
    pub near_view: wgpu::TextureView,
    pub far_view: wgpu::TextureView,
}

impl Hills {
    pub fn new(gpu: &Gpu) -> Hills {
        let map = |label, side| picture(gpu, label, wgpu::TextureFormat::Rgba16Float, side, 1);
        let (near, far) = (map("near shade", NEAR), map("far shade", FAR_NODES));
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        Hills { generation: 0, near_view: view(&near), far_view: view(&far), near, far }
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
        let mut casting = Casting::new(step, sun);
        let mut near = Vec::with_capacity(NEAR * NEAR);
        let mut far = Vec::with_capacity(FAR_NODES * FAR_NODES);
        casting.go(heights, seen, far_water, usize::MAX, |offset, data| {
            if offset < NEAR * NEAR { near.extend_from_slice(data); } else { far.extend_from_slice(data); }
        });
        HillShade { sun, near, far }
    }
}

/// The same, some rows at a time, for while pictures are being drawn. Nothing it is given may change until it
/// is finished.
pub struct Casting {
    pub sun: V3,
    metre: f32,
    far: Walk,
    near: Walk,
    rows: Vec<[f16; 4]>,
    filled: usize,
}

impl Casting {
    pub fn new(step: f64, sun: V3) -> Casting {
        Casting {
            sun,
            metre: step as f32,
            far: Walk::new(FAR_NODES, FAR_SPACING as f32, sun),
            near: Walk::new(NEAR, 2.0 * NEAR_SPACING as f32, sun),
            rows: Vec::new(),
            filled: 0,
        }
    }

    /// Work out so many more rows. True when there are none left. A row takes some 50 microseconds.
    pub fn go(&mut self, heights: [&[u16]; 2], seen: &[[f32; 2]], water: &[f32], mut rows: usize,
              mut emit: impl FnMut(usize, &[[f16;4]])) -> bool {
        let Casting { far, near, metre, .. } = self;
        rows = far.go(|k| heights[1][k] as f32 * *metre, |_, _| [OPEN, 0.0], rows);
        // Beyond the edge of the near map the far one has answered.
        let cell = |v: f32| (((v as f64 + FAR_HALF) / FAR_SPACING).max(0.0) as usize).min(FAR_NODES - 1);
        let answers = &far.out;
        rows = near.go(|k| heights[0][(k / NEAR * NEAR_NODES + k % NEAR) * 2] as f32 * *metre, |east, north| answers[cell(north) * FAR_NODES + cell(east)], rows);
        // Pack the two maps under the same budget as the shadow walk.
        // Offscreen loads can finish in one call without a second full-size allocation.
        while rows > 0 && self.filled < NEAR + FAR_NODES {
            let local = self.filled < NEAR;
            let (side, first, base) = if local { (NEAR, self.filled, 0) }
                else { (FAR_NODES, self.filled - NEAR, NEAR * NEAR) };
            let count = rows.min(side - first).min(256);
            self.rows.resize(count * side, [f16::ZERO;4]);
            let fill = |j: usize, row: &mut [[f16;4]]| {
                let start = (first+j)*side;
                if local {
                    pack_near(row, &near.out[start..start+side], seen, first+j);
                } else {
                    for (i, o) in row.iter_mut().enumerate() {
                        let k = start+i;
                        let [height, distance] = far.out[k];
                        *o = [height, distance, water[k], 0.].map(f16::from_f32);
                    }
                }
            };
            if count > 96 {
                guns_world::work::rows(&mut self.rows, side, fill);
            } else {
                for (j,row) in self.rows.chunks_mut(side).enumerate() { fill(j,row); }
            }
            emit(base + first*side, &self.rows);
            self.filled += count;
            rows -= count;
        }
        self.filled == NEAR + FAR_NODES
    }
}

// Stream completed rows into the inactive maps. The previous 40 MiB of
// staging buffers used to be copied in a single submission at publication.
pub(super) struct Pending {
    pub cast: Casting,
    ready: bool,
}

impl Pending {
    pub fn new(step: f64, sun: V3) -> Self {
        Self { cast: Casting::new(step,sun), ready: false }
    }

    pub fn advance(&mut self, gpu: &Gpu, spare: &mut Option<Hills>, heights: [&[u16];2],
                   seen: &[[f32;2]], water: &[f32], rows: usize) -> bool {
        if self.ready { return true; }
        self.ready = self.cast.go(heights, seen, water, rows, |offset, pixels| {
            let maps = spare.get_or_insert_with(|| Hills::new(gpu));
            let (texture, side, first) = if offset < NEAR * NEAR {
                (&maps.near, NEAR, offset)
            } else {
                (&maps.far, FAR_NODES, offset - NEAR * NEAR)
            };
            debug_assert!(first.is_multiple_of(side) && pixels.len().is_multiple_of(side));
            let mut target = texture.as_image_copy();
            target.origin.y = (first / side) as u32;
            // Queue writes precede the next frame submission, including the
            // very last strip when this pane is about to use the new maps.
            gpu.queue.write_texture(target, bytemuck::cast_slice(pixels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 8), rows_per_image: None },
                wgpu::Extent3d { width: side as u32, height: (pixels.len() / side) as u32, depth_or_array_layers: 1 });
        });
        self.ready
    }
}

// The near map has exactly two texels per outlook sample. Expand pairs
// horizontally before averaging the two rows, as in the scalar filter.
// A small tile lets half use vector conversion without another map allocation.
fn pack_near(row: &mut [[f16; 4]], shade: &[Shade], seen: &[[f32; 2]], y: usize) {
    use half::slice::HalfFloatSliceExt;
    const TILE: usize = 128;
    const _: () = assert!(NEAR == OUTLOOK*2 && NEAR.is_multiple_of(TILE));
    let line = |j: usize| &seen[j*OUTLOOK..(j+1)*OUTLOOK];
    let top = line(y/2);
    let bottom = line((y/2+1).min(OUTLOOK-1));
    let average = |a: Shade, b: Shade| [a[0]*0.5+b[0]*0.5, a[1]*0.5+b[1]*0.5];
    let vertical = |a, b| if y.is_multiple_of(2) { a } else { average(a,b) };
    let mut tile = [[0f32;4];TILE];
    for (block, dest) in row.as_chunks_mut::<TILE>().0.iter_mut().enumerate() {
        let start = block*TILE;
        for (i, pair) in tile.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let x = start/2+i;
            let next = (x+1).min(OUTLOOK-1);
            let [a,b] = vertical(top[x],bottom[x]);
            let [c,d] = vertical(average(top[x],top[next]),average(bottom[x],bottom[next]));
            let [h0,d0] = shade[start+2*i];
            let [h1,d1] = shade[start+2*i+1];
            pair[0] = [h0,d0,a,b];
            pair[1] = [h1,d1,c,d];
        }
        dest.as_flattened_mut().convert_from_f32_slice(tile.as_flattened());
    }
}

#[cfg(test)]
/// How much sky is seen from a place of the near map, and how low the valley is there.
fn between(seen: &[[f32; 2]], k: usize) -> [f32; 2] {
    let along = |v: usize| (v / 2, (v / 2 + 1).min(OUTLOOK - 1), (v % 2) as f32 * 0.5);
    let ((i, i1, u), (j, j1, v)) = (along(k % NEAR), along(k / NEAR));
    let at = |i: usize, j: usize| seen[j * OUTLOOK + i];
    let mix = |c: usize| (at(i, j)[c] * (1.0 - u) + at(i1, j)[c] * u) * (1.0 - v) + (at(i, j1)[c] * (1.0 - u) + at(i1, j1)[c] * u) * v;
    [mix(0), mix(1)]
}

/// Height below which the sun is hidden, metres, and how far off the hill that hides it is, kilometres.
type Shade = [f32; 2];

/// Lower than any land, but within reach of the 16-bit numbers this ends up in.
const OPEN: f32 = -9000.0;

pub const NEAR: usize = NEAR_NODES / 2;

/// A walk away from the sun, row by row. Each place looks one step toward the sun, at a place that has already
/// been answered. The near square has one every 60 m, and the far one every 480 m.
struct Walk {
    side: usize,
    spacing: f32,
    columns: bool,
    main: f32,
    slant: f32,
    step: f32,
    fall: f32,
    walked: usize,
    out: Vec<Shade>,
}

impl Walk {
    fn new(side: usize, spacing: f32, sun: V3) -> Walk {
        let flat = (sun.x * sun.x + sun.z * sun.z).sqrt().max(1e-6);
        let (east, north) = ((sun.x / flat) as f32, (sun.z / flat) as f32);
        let columns = east.abs() >= north.abs();
        let (main, other) = if columns { (east, north) } else { (north, east) };
        let slant = other / main.abs();
        let step = spacing * (1.0 + slant * slant).sqrt();
        Walk { side, spacing, columns, main, slant, step, fall: (sun.y.max(0.01) / flat) as f32, walked: 0, out: vec![[0.0; 2]; side * side] }
    }

    /// Go on for so many rows, and return how many of them were not needed.
    fn go(&mut self, height: impl Fn(usize) -> f32, beyond: impl Fn(f32, f32) -> Shade, rows: usize) -> usize {
        let Walk { side, spacing, columns, main, slant, step, fall, .. } = *self;
        let place = |a: usize, b: usize| if columns { b * side + a } else { a * side + b };
        let metres = |v: usize| v as f32 * spacing - side as f32 * spacing * 0.5;
        let last = self.walked.saturating_add(rows).min(side);
        let left = rows - (last - self.walked);
        let out = &mut self.out;
        for walked in self.walked..last {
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
                    let hill = mix(height(p), height(q));
                    let shade = mix(out[p][0], out[q][0]);
                    let km = step * 1e-3;
                    if hill >= shade { [hill - step * fall, km] } else { [(shade - step * fall).max(OPEN), mix(out[p][1], out[q][1]) + km] }
                };
            }
        }
        self.walked = last;
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::deg;

    #[test]
    fn batched_near_pixels_match_scalar_filter_including_clamped_edges() {
        let seen: Vec<_> = (0..OUTLOOK*OUTLOOK).map(|k|
            [(k%739) as f32/739., (k%13471) as f32*0.33-340.]).collect();
        let shade: Vec<_> = (0..NEAR).map(|x| [x as f32*7.3-9000., x as f32/37.]).collect();
        let mut row = vec![[f16::ZERO;4]; NEAR];
        for y in [0,1,754,755,NEAR-2,NEAR-1] {
            pack_near(&mut row,&shade,&seen,y);
            for (x,pixel) in row.iter().enumerate() {
                let [a,b] = between(&seen,y*NEAR+x);
                let [h,d] = shade[x];
                assert_eq!(pixel.map(f16::to_bits),[h,d,a,b].map(|v| f16::from_f32(v).to_bits()),"pixel {x},{y}");
            }
        }
    }

    #[test]
    fn a_hill_shades_what_lies_behind_it() {
        // One peak of 500 m on a plain, sun due west at 10 degrees.
        let side = 128;
        let mut h = vec![0u16; side * side];
        h[64 * side + 64] = (500.0 / 0.05) as u16;
        let sun = V3::from_heading(deg(270.0), deg(10.0));
        let mut walk = Walk::new(side, 60.0, sun);
        // In two goes, as well as in one.
        assert_eq!(walk.go(|k| h[k] as f32 * 0.05, |_, _| [OPEN, 0.0], 50), 0);
        assert_eq!(walk.go(|k| h[k] as f32 * 0.05, |_, _| [OPEN, 0.0], 100), 100 - (side - 50));
        let shade = &walk.out;
        let east_of = |cells: usize| shade[64 * side + 64 + cells];
        let expected = 500.0 - 10.0 * 60.0 * (10f32).to_radians().tan();
        assert!((east_of(10)[0] - expected).abs() < 1.0, "{} {expected}", east_of(10)[0]);
        assert!((east_of(10)[1] - 0.6).abs() < 0.01);
        // Toward the sun, and far enough behind, the plain is lit.
        assert!(shade[64 * side + 54][0] < 0.0 && east_of(55)[0] < 0.0);
    }
}
