//! Aircraft: the player's jet, everyone else's, their shadows on themselves, their glass and their
//! flames.
//!
//! Each frame [`Jets::prepare`] decides how to draw every jet and sends the numbers over.
//! [`Jets::before_scene`] draws the shadow maps and the little pictures of far jets. Then
//! [`Jets::draw_solid`] goes into the scene before the sky, and [`Jets::draw_clear`] after it.

mod flame;
mod hangar;
mod pipelines;
mod pose;
mod seen;
mod sheet;
mod sunmap;
mod sunview;

pub use hangar::AircraftFiles;

use crate::affine::Affine;
use crate::bindings::{group, picture, sampler};
use crate::camera::{Camera, Mat4};
use crate::gpu::Gpu;
use crate::models::ModelError;
use crate::table::Table;
use crate::{Scene, Seat};
use flame::FlameUniforms;
use guns_core::{JetFrame, JetKind, V3, v3};
use hangar::{Aircraft, Hangar, Shape};
use pipelines::Pipelines;
use pose::Show;
use seen::Seen;
use sheet::Sheet;
use std::ops::Range;
use sunmap::SunMap;

/// Keep in step with `Jet` in shaders/jet.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct JetUniforms {
    clip: Mat4,
    world: [[f32; 4]; 3],
    sun_view: [[f32; 4]; 3],
    sun_rect: [f32; 4],
    flame: [[f32; 4]; 2],
    exhaust: [f32; 4],
    glass: [f32; 4],
    first_part: u32,
    lift: f32,
    inside: f32,
    spare: f32,
}

const MOST_JETS: usize = 24;
const MOST_PARTS: usize = 1024;

/// One jet as it will be drawn.
#[derive(Clone, Debug)]
struct Draw {
    aircraft: usize,
    level: usize,
    livery: guns_core::Livery,
    /// Its place in the table of [`JetUniforms`], and its flames' places in theirs.
    row: u32,
    flames: Range<u32>,
}

pub struct Jets {
    pipelines: Pipelines,
    hangar: Hangar,
    sheen: wgpu::Sampler,
    jets: Table<JetUniforms>,
    parts: Table<[[f32; 4]; 3]>,
    flames: Table<FlameUniforms>,
    sun_map: SunMap,
    sheet: Sheet,
    scene_group: wgpu::BindGroup,
    caster_group: wgpu::BindGroup,
    flame_group: wgpu::BindGroup,
    near: Vec<Draw>,
    /// Small jets, each with the little picture it goes into.
    far: Vec<(u32, Draw)>,
    /// What to draw into each shadow map.
    casters: Vec<(usize, Draw)>,
}

/// What stays the same for every jet in one picture.
struct View<'a> {
    camera: &'a Camera,
    clip: Mat4,
    size: (u32, u32),
    sun: V3,
    time: f64,
}

impl Jets {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> Jets {
        let pipelines = Pipelines::new(gpu, frame);
        let smooth = |label, anisotropy_clamp, compare: Option<wgpu::CompareFunction>| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: if compare.is_none() { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
                anisotropy_clamp,
                compare,
                ..Default::default()
            })
        };
        let sheen = smooth("skin", if gpu.quality.detail > 0 { 8 } else { 4 }, None);
        let edge = smooth("shadow edge", 1, Some(wgpu::CompareFunction::LessEqual));
        let jets = Table::new(gpu, "jets", MOST_JETS);
        let parts = Table::new(gpu, "jet parts", MOST_PARTS);
        let flames = Table::new(gpu, "flames", 2 * MOST_JETS);
        let sun_map = SunMap::new(gpu);
        let sheet = Sheet::new(gpu, &pipelines.small_layout, &smooth("far jets", 1, None));
        let rows = [jets.buffer.as_entire_binding(), parts.buffer.as_entire_binding()];
        let caster_group = group(gpu, "jets as the sun sees them", &pipelines.caster_layout, &rows);
        let [jet_rows, part_rows] = rows;
        let scene_group = group(gpu, "jets", &pipelines.scene_layout, &[jet_rows, part_rows, picture(sun_map.view()), sampler(&edge)]);
        let flame_group = group(gpu, "flames", &pipelines.flame_layout, &[flames.buffer.as_entire_binding()]);
        Jets {
            pipelines,
            hangar: Hangar::default(),
            sheen,
            jets,
            parts,
            flames,
            sun_map,
            sheet,
            scene_group,
            caster_group,
            flame_group,
            near: Vec::new(),
            far: Vec::new(),
            casters: Vec::new(),
        }
    }

    pub fn load(&mut self, gpu: &Gpu, files: &AircraftFiles<'_>) -> Result<(), ModelError> {
        self.hangar.load(gpu, &self.pipelines.skin_layout, &self.sheen, files)
    }

    /// Where the pilot's eye is in this kind of jet, in body axes, once it is loaded.
    pub fn eye(&self, kind: JetKind) -> Option<V3> {
        self.hangar.find(kind).and_then(|a| self.hangar.aircraft[a].levels[0].model.locator("loc_eye"))
    }

    /// Decide how to draw every jet, and send the numbers to the graphics card.
    pub fn prepare(&mut self, gpu: &Gpu, scene: &Scene<'_>, size: (u32, u32)) {
        self.jets.clear();
        self.parts.clear();
        self.flames.clear();
        self.sheet.clear();
        self.near.clear();
        self.far.clear();
        self.casters.clear();
        let camera = &scene.camera;
        let view = View { camera, clip: camera.view_proj(size.0 as f64 / size.1.max(1) as f64), size, sun: scene.light.sun, time: scene.time };

        let mut order: Vec<(&JetFrame, usize, Seen)> = Vec::new();
        let own = (scene.seat == Seat::Outside).then_some(&scene.frame.player);
        for jet in own.into_iter().chain(&scene.frame.others) {
            let Some(aircraft) = self.hangar.find(jet.kind) else { continue };
            let seen = look(&view, jet, &self.hangar.aircraft[aircraft]);
            if seen.visible {
                order.push((jet, aircraft, seen));
            }
        }
        // The player's jet first, whatever its distance, and then the nearest. So if any table runs
        // out of room it is the furthest jets that lose by it.
        order.sort_by(|a, b| (a.0.id != scene.frame.player.id).cmp(&(b.0.id != scene.frame.player.id)).then(a.2.depth.total_cmp(&b.2.depth)));
        let own_slot = usize::from(own.is_none());
        for (rank, (jet, aircraft, seen)) in order.iter().enumerate() {
            self.place(&view, jet, *aircraft, seen, rank + own_slot);
        }
        self.jets.send(gpu);
        self.parts.send(gpu);
        self.flames.send(gpu);
        self.sheet.send(gpu);
    }

    fn place(&mut self, view: &View<'_>, jet: &JetFrame, aircraft: usize, seen: &Seen, slot: usize) {
        let craft = &self.hangar.aircraft[aircraft];
        let world = Affine::new(jet.att, jet.pos - view.camera.eye);
        let level = seen::level(seen.width).min(craft.levels.len() - 1);
        let shape = &craft.levels[level];

        // Small jets go into a little picture first, with a projection of their own.
        let mut clip = view.clip;
        let mut tile = None;
        if seen.width < seen::SMALL {
            let per_metre = seen.width / (2.0 * craft.radius);
            let small = seen::small(seen, per_metre, craft.outline, jet.att.unrotate(-world.origin).unit());
            tile = self.sheet.add(&small, view.camera.near / seen.depth);
            if tile.is_some() {
                clip = seen::narrowed(&view.clip, seen, &small, view.size);
            }
        }

        let show = if jet.ejected { Show::EJECTED } else { Show::ALL };
        let pose = shape.rig.pose(&shape.model, &jet.surfaces, &show);
        let Some(first_part) = self.parts.add(pose.iter().map(Affine::rows)) else { return };
        let sun_view = sunview::fit(jet.att.unrotate(view.sun), &shape.model.reach, 0.0);
        let flames = self.add_flames(view, jet, aircraft, &world, &clip);
        let craft = &self.hangar.aircraft[aircraft];
        let angles = craft.levels[level].rig.exhaust_angles(&jet.surfaces);
        let exhaust = world.direction(flame::place(V3::ZERO, angles[0]).z);
        let root = |k: usize| {
            let p = world.point(nozzle(craft, k));
            [p.x as f32, p.y as f32, p.z as f32, jet.burner]
        };
        let row = JetUniforms {
            clip: world.projected(&clip),
            world: world.rows(),
            sun_view: sun_view.square.rows(),
            sun_rect: SunMap::rect(slot),
            flame: [root(0), root(1)],
            exhaust: [exhaust.x as f32, exhaust.y as f32, exhaust.z as f32, heat(jet)],
            glass: glass(jet.kind),
            first_part,
            lift: self.sun_map.lift(slot, &sun_view),
            inside: 0.0,
            spare: 0.0,
        };
        let Some(row) = self.jets.add([row].into_iter()) else { return };
        let draw = Draw { aircraft, level, livery: jet.livery, row, flames };
        if SunMap::rect(slot)[2] > 0.0 {
            self.casters.push((slot, draw.clone()));
        }
        match tile {
            Some(tile) => self.far.push((tile, draw)),
            None => self.near.push(draw),
        }
    }

    fn add_flames(&mut self, view: &View<'_>, jet: &JetFrame, aircraft: usize, world: &Affine, clip: &Mat4) -> Range<u32> {
        let first = self.flames.len();
        if jet.burner <= 0.01 {
            return first..first;
        }
        let craft = &self.hangar.aircraft[aircraft];
        let angles = craft.levels[0].rig.exhaust_angles(&jet.surfaces);
        let pair = [0, 1].map(|k| flame::uniforms(jet, k, &flame::place(nozzle(craft, k), angles[k]), world, clip, view.time));
        match self.flames.add(pair.into_iter()) {
            Some(first) => first..first + 2,
            None => first..first,
        }
    }

    /// The shadow maps, and the little pictures of far jets.
    pub fn before_scene(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup) {
        if !self.casters.is_empty() {
            let mut pass = self.sun_map.pass(encoder);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, &self.caster_group, &[]);
            pass.set_pipeline(&self.pipelines.caster);
            for (slot, draw) in &self.casters {
                self.sun_map.aim(&mut pass, *slot);
                let shape = self.shape(draw);
                shape.bind(&mut pass);
                pass.draw_indexed(shape.model.solid.clone(), 0, draw.row..draw.row + 1);
            }
        }
        if !self.far.is_empty() {
            let mut pass = self.sheet.pass(encoder);
            pass.set_bind_group(0, frame, &[]);
            for (tile, draw) in &self.far {
                self.sheet.aim(&mut pass, *tile);
                let one = core::slice::from_ref(draw);
                self.draw_shapes(&mut pass, &self.pipelines.solid, one, |s| s.model.solid.clone());
                self.draw_glass(&mut pass, one);
                self.draw_flames(&mut pass, one);
            }
        }
    }

    /// Everything that hides what is behind it.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_shapes(pass, &self.pipelines.solid, &self.near, |s| s.model.solid.clone());
    }

    /// Glass and flames, which need the sky and the ground to be there already, and the little
    /// pictures of far jets.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.sheet.show(pass, &self.pipelines.small);
        self.draw_glass(pass, &self.near);
        self.draw_flames(pass, &self.near);
    }

    fn shape(&self, draw: &Draw) -> &Shape {
        &self.hangar.aircraft[draw.aircraft].levels[draw.level]
    }

    fn draw_glass(&self, pass: &mut wgpu::RenderPass<'_>, draws: &[Draw]) {
        self.draw_shapes(pass, &self.pipelines.tint, draws, |s| s.model.glass.clone());
        self.draw_shapes(pass, &self.pipelines.glint, draws, |s| s.model.glass.clone());
    }

    fn draw_shapes(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, draws: &[Draw], range: impl Fn(&Shape) -> Range<u32>) {
        if draws.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.scene_group, &[]);
        for draw in draws {
            let shape = self.shape(draw);
            let Some(skin) = self.hangar.skin(self.hangar.aircraft[draw.aircraft].family, draw.livery) else { continue };
            pass.set_bind_group(2, skin, &[]);
            shape.bind(pass);
            pass.draw_indexed(range(shape), 0, draw.row..draw.row + 1);
        }
    }

    fn draw_flames(&self, pass: &mut wgpu::RenderPass<'_>, draws: &[Draw]) {
        if draws.iter().any(|d| !d.flames.is_empty()) {
            pass.set_pipeline(&self.pipelines.flame);
            pass.set_bind_group(1, &self.flame_group, &[]);
            for draw in draws {
                pass.draw(0..36, draw.flames.clone());
            }
        }
    }
}

/// How big a jet looks, with room for its flames.
fn look(view: &View<'_>, jet: &JetFrame, craft: &Aircraft) -> Seen {
    let tail = if jet.burner > 0.01 { flame::LENGTH } else { 0.0 };
    let middle = craft.middle - V3::FORWARD * (tail * 0.5);
    seen::seen(view.camera, view.size, jet.pos + jet.att.rotate(middle), craft.radius + tail * 0.5)
}

/// Middle of a nozzle's exit, left then right, in body axes.
fn nozzle(craft: &Aircraft, engine: usize) -> V3 {
    let name = ["loc_ab_l", "loc_ab_r"][engine];
    craft.levels[0].model.locator(name).unwrap_or(v3([-0.85, 0.85][engine], 0.0, -7.5))
}

/// How brightly the inside of the nozzles glows, 0..1. Power runs 0 idle, 1 full dry, 2 full
/// afterburner.
fn heat(jet: &JetFrame) -> f32 {
    (0.42 * jet.power.clamp(0.0, 1.0) as f32 + 0.58 * jet.burner).clamp(0.0, 1.0)
}

/// What the canopy lets through, and how much it mirrors. The F-22's carries a thin gold-tinted
/// metal film; the Flankers' is plain acrylic.
fn glass(kind: JetKind) -> [f32; 4] {
    match kind {
        JetKind::F22 => [0.80, 0.68, 0.46, 0.13],
        JetKind::Su27 | JetKind::Su35 => [0.80, 0.86, 0.84, 0.06],
    }
}
