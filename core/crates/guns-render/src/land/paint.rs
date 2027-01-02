//! A map of the ground around the eye, seen from above: the shade of trees and houses, worn lanes,
//! mown grass. It is drawn again only when the eye has moved some way, because nothing on it moves.

use guns_core::V3;
use guns_world::{Ground, Paving};
use guns_world::towns::Build;

use super::clear::Built;
use super::kit::Kit;
use super::neighbourhood::District;
use super::places::{Mark, Places};
use super::plants::{Plants, SQUARE, Square};
use crate::Gpu;

/// Texels to a side, and metres to a texel.
const SIDE: u32 = 2048;
const TEXEL: f64 = 0.80;
const SIZES: u32 = 6;
/// Half the width of the map, metres.
pub const HALF: f64 = SIDE as f64 * TEXEL * 0.5;
/// Drawn again when the eye is this far from the middle.
const STRAY: f64 = 200.0;
/// Longest shade drawn, in heights of the thing that throws it.
const LONGEST: f64 = 7.0;
/// The thickest woods beside a road, at the resort's village, come to 51,000.
const ROOM: usize = 65_536;

const ROUND_TREE: u32 = 0;
const POINTED_TREE: u32 = 1;
const HOUSE: u32 = 2;
const LANE: u32 = 3;
const LAWN: u32 = 4;
/// Leaves no mark, but no grass grows there.
const KEPT: u32 = 5;
/// The same for a triangle.
const PAVED: u32 = 6;
/// Low bush sitting directly on the ground, with a strong base contact pool.
const BUSH: u32 = 7;
const WALK: u32 = 8;
/// The ground close under the walls of a building, which sees only half the sky.
const FOOTING: u32 = 9;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Stroke {
    ends: [f32; 4],
    size: [f32; 4],
    kind: u32,
}

// Max blending is order independent. Group only after the room limit has
// selected the marks, so a busy town keeps exactly the same shadows.
// The shader sweeps five faces for houses, one triangle for paving and
// one quad for everything else. Avoid submitting the unused faces.
fn batches(strokes: &mut [Stroke]) -> [(u32, std::ops::Range<usize>); 3] {
    let (mut houses, mut special) = (0, 0);
    for i in 0..strokes.len() {
        if !matches!(strokes[i].kind, PAVED | HOUSE) { continue; }
        strokes.swap(i, special);
        if strokes[special].kind == HOUSE {
            strokes.swap(special, houses);
            houses += 1;
        }
        special += 1;
    }
    [(30, 0..houses), (3, houses..special), (6, special..strokes.len())]
}

pub struct Paint {
    pub view: wgpu::TextureView,
    sizes: Vec<wgpu::TextureView>,
    halving: Vec<wgpu::BindGroup>,
    draw: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    strokes: wgpu::Buffer,
    /// Middle of the map as it was last drawn.
    middle: Option<V3>,
    had_district: bool,
}

/// What the map shows.
pub struct Ink<'a> {
    pub kit: &'a Kit,
    pub ground: &'a Ground,
    pub places: &'a Places,
    pub district: &'a District,
    pub plants: &'a Plants,
    pub built: Option<&'a Built>,
    pub sun: V3,
}

impl Paint {
    pub fn new(gpu: &Gpu, blended: &wgpu::Sampler) -> Paint {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let device = &gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            mip_level_count: SIZES,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sizes: Vec<_> = (0..SIZES)
            .map(|level| {
                texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() })
            })
            .collect();
        let strongest = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint32];
        let pipeline = |label, source: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], blend| {
            let module = gpu.shader(label, &[source]);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let rows = wgpu::VertexBufferLayout { array_stride: size_of::<Stroke>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attributes };
        let draw = pipeline("paint", include_str!("../shaders/land/paint.wgsl"), &[Some(rows)], Some(wgpu::BlendState { color: strongest, alpha: strongest }));
        let halve = pipeline("halve", include_str!("../shaders/land/halve.wgsl"), &[], None);
        let layout = halve.get_bind_group_layout(0);
        let halving = sizes[..sizes.len() - 1]
            .iter()
            .map(|larger| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("halve"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(larger) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(blended) },
                    ],
                })
            })
            .collect();
        let strokes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint strokes"),
            size: (ROOM * size_of::<Stroke>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Paint { view: texture.create_view(&Default::default()), sizes, halving, draw, halve, strokes, middle: None, had_district: false }
    }

    pub(super) fn centre(&self) -> Option<V3> {
        self.middle
    }

    pub fn forget(&mut self) {
        self.middle = None;
    }

    /// Make sure the map lies round the eye. Returns its middle.
    pub fn follow(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, eye: V3, ink: &Ink<'_>) -> V3 {
        // A vertical descent can bring back the street layer without
        // crossing the horizontal refresh boundary. Repaint on arrival
        // only, not on each streamed chunk.
        let populated = ink.district.chunks().next().is_some();
        if (!populated || self.had_district) && let Some(middle) = self.middle.filter(|m| (*m - eye).flat().length() < STRAY) {
            return middle;
        }
        // On a whole texel, so that what is drawn twice looks the same twice.
        let whole = |v: f64| (v / TEXEL).round() * TEXEL;
        let middle = V3 { x: whole(eye.x), y: 0.0, z: whole(eye.z) };
        self.middle = Some(middle);
        self.had_district = populated;
        let mut strokes = marks(middle, ink);
        strokes.truncate(ROOM);
        let groups = batches(&mut strokes);
        gpu.queue.write_buffer(&self.strokes, 0, bytemuck::cast_slice(&strokes));
        let mut pass = into(encoder, &self.sizes[0]);
        pass.set_pipeline(&self.draw);
        for (vertices, rows) in groups {
            if rows.is_empty() { continue; }
            let offset = (rows.start * size_of::<Stroke>()) as u64;
            pass.set_vertex_buffer(0, self.strokes.slice(offset..));
            pass.draw(0..vertices, 0..rows.len() as u32);
        }
        drop(pass);
        for (smaller, group) in self.sizes[1..].iter().zip(&self.halving) {
            let mut pass = into(encoder, smaller);
            pass.set_pipeline(&self.halve);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        middle
    }
}

fn into<'a>(encoder: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("paint"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

/// Where the shadow of something `tall` metres high ends. Land that rises away from the sun catches it
/// sooner.
pub fn shadow_end(ground: &Ground, sun: V3, p: [f64; 2], tall: f64) -> [f64; 2] {
    let flat = sun.flat().length().max(1e-6);
    let away = [-sun.x / flat, -sun.z / flat];
    let n = ground.normal(p[0], p[1]);
    let rise = -(n.x * away[0] + n.z * away[1]) / n.y;
    let long = tall / (sun.y.max(0.02) / flat + rise).max(1.0 / LONGEST);
    [p[0] + away[0] * long, p[1] + away[1] * long]
}

fn nearest_first<'a>(squares: impl Iterator<Item = &'a Square>, middle: V3) -> Vec<&'a Square> {
    let mut squares: Vec<_> = squares.collect();
    let away = |q: &Square| (q.corner.x + SQUARE * 0.5 - middle.x).abs().max((q.corner.z + SQUARE * 0.5 - middle.z).abs());
    squares.sort_by(|a, b| away(a).total_cmp(&away(b)).then(a.corner.x.total_cmp(&b.corner.x)).then(a.corner.z.total_cmp(&b.corner.z)));
    squares
}

fn marks(middle: V3, ink: &Ink<'_>) -> Vec<Stroke> {
    let on_map = |p: [f64; 2]| [((p[0] - middle.x) / HALF) as f32, ((p[1] - middle.z) / HALF) as f32];
    let near = |p: [f64; 2], margin: f64| (p[0] - middle.x).abs().max((p[1] - middle.z).abs()) < HALF + margin;
    let scaled = |v: f64| (v / HALF) as f32;
    let ends = |from: [f64; 2], to: [f64; 2]| {
        let (a, b) = (on_map(from), on_map(to));
        [a[0], a[1], b[0], b[1]]
    };
    let mut out = Vec::new();
    let mut ground_marks = |list: &[Mark], kind| {
        for m in list.iter().filter(|m| near(m.from, 1000.0) || near(m.to, 1000.0)) {
            out.push(Stroke { ends: ends(m.from, m.to), size: [scaled(m.half_width), 0.0, 0.0, 0.0], kind });
        }
    };
    ground_marks(&ink.places.lanes, LANE);
    ground_marks(&ink.places.lawns, LAWN);
    for s in ink.places.standing.iter().filter(|s| near([s.at.x, s.at.z], 100.0)) {
        let item = &ink.kit.items[s.item];
        let (sin, cos) = s.heading.sin_cos();
        let half = |k: usize| scaled((item.high[k] - item.low[k]) as f64 * 0.44);
        let p = [s.at.x, s.at.z];
        if item.height() < 0.6 {
            // Scattered straw is no box, and throws no shade worth the name.
            continue;
        }
        out.push(Stroke { ends: ends(p, shadow_end(ink.ground, ink.sun, p, item.height() as f64 * 0.8)), size: [half(0), half(2), sin as f32, cos as f32], kind: HOUSE });
    }
    // Larger streamed street-level props (parked vehicles and transit shelters) cast crisp ground shadows.
    for chunk in ink.district.chunks().filter(|c| near([c.center.x, c.center.z], c.radius)) {
        for &[from,to] in &chunk.walks {
            if (from[0]-middle.x).abs().max((from[1]-middle.z).abs()) > STRAY+140. {continue;}
            out.push(Stroke {ends:ends(from,to),size:[scaled(1.28),0.,0.,0.],kind:WALK});
        }
        for &(from, to, half) in &chunk.drives {
            if (from[0]-middle.x).abs().max((from[1]-middle.z).abs()) > STRAY+220. {continue;}
            out.push(Stroke {ends:ends(from,to),size:[scaled(half+0.4),0.,0.,0.],kind:KEPT});
        }
        for s in &chunk.standing {
            let item = &ink.kit.items[s.item];
            if item.spread() < 0.75 || !near([s.at.x, s.at.z], 40.0) {
                continue;
            }
            let (sin, cos) = s.heading.sin_cos();
            let half = |k: usize| scaled((item.high[k] - item.low[k]) as f64 * 0.44);
            let p = [s.at.x, s.at.z];
            out.push(Stroke { ends: ends(p, shadow_end(ink.ground, ink.sun, p, item.height() as f64 * 0.8)), size: [half(0), half(2), sin as f32, cos as f32], kind: HOUSE });
        }
    }
    if let Some(built) = ink.built {
        let here = [middle.x, middle.z];
        for w in built.roads.near(here, HALF * 1.42).into_iter().filter(|w| !built.roads.ways[*w].tunnel) {
            let way = &built.roads.ways[w];
            for p in built.roads.line(w).windows(2) {
                let [from, to] = [p[0], p[1]].map(|q| q.map(|v| v as f64));
                if near(from, 2_100.0) && near(to, 2_100.0) {
                    out.push(Stroke { ends: ends(from, to), size: [scaled(way.width * 0.5 + 0.8), 0.0, 0.0, 0.0], kind: KEPT });
                    if way.surface.dusty() {
                        // Earth thrown aside by wheels.
                        out.push(Stroke { ends: ends(from, to), size: [scaled(way.width * 0.5 + 1.6), 0.0, 0.0, 0.0], kind: LANE });
                    }
                }
            }
        }
        // Clear grass and stones with the same sections that carry the tyres.
        // Bake once into the local mask instead of checking every grass vertex.
        if *ink.ground.map() == guns_world::maps::ALASKA {
            use guns_world::access::{FUEL_STOPS, PATCHES};
            for site in FUEL_STOPS.into_iter().filter(|site| near(site.island(), 50.)) {
                for [left, right, low, high, rise] in PATCHES {
                    for x in left..=right {
                        let at = |z| site.point(f64::from(x), f64::from(z + rise*x));
                        out.push(Stroke { ends: ends(at(low),at(high)), size: [scaled(1.),0.,0.,0.], kind: KEPT });
                    }
                }
            }
            // Keep grass tufts off the ploughed drone-race track, driveway and start yard.
            let derby_center = guns_world::derby::SITE.world([4.0, 60.0]);
            if near(derby_center, 200.0) {
                let (samples, _, _) = guns_world::derby::loop_samples(guns_world::derby::SITE);
                let m = samples.len();
                for i in 0..m {
                    let a = samples[i];
                    let b = samples[(i + 1) % m];
                    out.push(Stroke { ends: ends(a.at, b.at), size: [scaled(a.half_width + 1.2), 0.0, 0.0, 0.0], kind: KEPT });
                }
                let (df, dt, dh) = guns_world::derby::driveway(guns_world::derby::SITE);
                out.push(Stroke { ends: ends(df, dt), size: [scaled(dh + 1.4), 0.0, 0.0, 0.0], kind: KEPT });
            }
        }
        // The airfield is mown a good way out from its lights.
        for r in ink.ground.map().runways.iter().filter(|r| r.paving != Paving::Grass) {
            let [from, to] = [0.0, r.length].map(|along| r.point(along, 0.0)).map(|p| [p.x, p.z]);
            if near(from, 4_000.0) || near(to, 4_000.0) {
                let half = r.width * 0.5 + if r.lit { 45.0 } else { 3.0 };
                out.push(Stroke { ends: ends(from, to), size: [scaled(half), 0.0, 0.0, 0.0], kind: KEPT });
            }
        }
        for t in built.paved(here, HALF) {
            let third = on_map(t[2]);
            out.push(Stroke { ends: ends(t[0], t[1]), size: [third[0], third[1], 0.0, 0.0], kind: PAVED });
        }
        for b in built.towns.near(here, HALF + 60.0) {
            let p = b.at.map(|v| v as f64);
            let (sin, cos) = (b.heading as f64).sin_cos();
            let top_above = (b.top_with_roads(ink.ground, Some(&built.roads)) - ink.ground.height(p[0], p[1])).max(0.0);
            let tall = top_above * if b.build == Build::House { 0.8 } else { 0.95 };
            let size = [scaled(b.width as f64 * 0.5), scaled(b.length as f64 * 0.5), sin as f32, cos as f32];
            out.push(Stroke { ends: ends(p, shadow_end(ink.ground, ink.sun, p, tall)), size, kind: HOUSE });
            if b.height > 2.2 {
                out.push(Stroke { ends: ends(p, p), size, kind: FOOTING });
            }
            // Keep grass/weeds off cleared commercial shopfront aprons.
            if b.build == Build::Block && b.height <= 15.5 && b.length >= 7.0 && b.width >= 5.0 {
                let oriented = super::towns::face_road(ink.ground, b, &built.roads);
                let (os, oc) = guns_core::math::sin_cos(f64::from(oriented.heading));
                let front = f64::from(oriented.width) * 0.5 + 1.1;
                let half_l = f64::from(oriented.length) * 0.5;
                let [ox, oz] = oriented.at.map(f64::from);
                let a = [ox - os * half_l - oc * front, oz - oc * half_l + os * front];
                let z = [ox + os * half_l - oc * front, oz + oc * half_l + os * front];
                out.push(Stroke { ends: ends(a, z), size: [scaled(1.15), 0.0, 0.0, 0.0], kind: KEPT });
            }
        }
    }
    // Clear grass and stones around every kept yard (e.g. fire station apron + embankment) with the same 2 m margin
    // that `Plants::grow` keeps clear of trees and bushes.
    for k in &ink.plants.kept {
        let margin = super::plants::KEPT_OFF;
        let reach = k.half[0].max(k.half[1]) + margin;
        if !near(k.middle, reach) {
            continue;
        }
        let (s, c) = guns_core::math::sin_cos(k.heading);
        let (hl, hw) = (k.half[0] + margin, k.half[1] + margin);
        let pt = |al: f64, ac: f64| [k.middle[0] + s * al + c * ac, k.middle[1] + c * al - s * ac];
        let [a, b, d, e] = [pt(-hl, -hw), pt(hl, -hw), pt(hl, hw), pt(-hl, hw)];
        for tri in [[a, b, d], [a, d, e]] {
            let third = on_map(tri[2]);
            out.push(Stroke { ends: ends(tri[0], tri[1]), size: [third[0], third[1], 0.0, 0.0], kind: PAVED });
        }
    }
    // A deep wood has more trees than there is room for. Leave out the furthest, and the same ones every time: squares come
    // in no order, and shade close by must not come and go as the map is drawn again.
    let squares = ink.plants.squares().filter(|q| near([q.corner.x + SQUARE * 0.5, q.corner.z + SQUARE * 0.5], SQUARE));
    for square in nearest_first(squares, middle) {
        for s in &square.shades {
            let at = |v: [f32; 2]| [square.corner.x + v[0] as f64, square.corner.z + v[1] as f64];
            let kind = if s.bush { BUSH } else if s.pointed { POINTED_TREE } else { ROUND_TREE };
            let foot = at(s.from);
            let tip = shadow_end(ink.ground,ink.sun,foot,f64::from(s.shown));
            out.push(Stroke { ends: ends(foot,tip), size: [scaled(s.half_width as f64), 0.82, 0.0, 0.0], kind });
        }
    }
    out
}

#[test]
fn paint_batches_keep_every_mark_and_only_live_vertices() {
    for kinds in [
        vec![], vec![PAVED], vec![HOUSE], vec![POINTED_TREE; ROOM],
        vec![PAVED, BUSH, HOUSE, ROUND_TREE, PAVED, LAWN, HOUSE, KEPT, WALK, LANE, POINTED_TREE],
    ] {
        let mut marks: Vec<_> = kinds.iter().enumerate().map(|(i, &kind)|
            Stroke { ends: [i as f32; 4], size: [0.; 4], kind }).collect();
        let mut seen = vec![false; kinds.len()];
        for (vertices, rows) in batches(&mut marks) {
            for mark in &marks[rows] {
                let i = mark.ends[0] as usize;
                assert!(!seen[i]);
                seen[i] = true;
                assert_eq!(mark.kind, kinds[i]);
                assert_eq!(vertices, match mark.kind { HOUSE => 30, PAVED => 3, _ => 6 });
            }
        }
        assert!(seen.into_iter().all(|s| s));
    }
}

#[test]
fn a_wood_with_too_many_trees_leaves_out_the_furthest_shade_and_always_the_same() {
    let square = |x: i32, z: i32| Square {
        corner: V3 { x: f64::from(x) * SQUARE, y: 0.0, z: f64::from(z) * SQUARE },
        origin: 0, low: 0.0, high: 0.0, placed: vec![], groups: vec![], shades: vec![],
    };
    let mut wood: Vec<_> = (-4..4).flat_map(|x| (-4..4).map(move |z| square(x, z))).collect();
    let middle = V3 { x: 30.0, y: 0.0, z: -50.0 };
    let order = |wood: &[Square]| nearest_first(wood.iter(), middle).iter().map(|q| [q.corner.x, q.corner.z]).collect::<Vec<_>>();
    let first = order(&wood);
    assert_eq!(first[0], [0.0, -SQUARE]);
    let away = |c: &[f64; 2]| (c[0] + SQUARE * 0.5 - middle.x).abs().max((c[1] + SQUARE * 0.5 - middle.z).abs());
    assert!(first.is_sorted_by(|a, b| away(a) <= away(b)));
    for turn in 1..wood.len() {
        wood.rotate_left(turn);
        assert_eq!(order(&wood), first);
    }
}
