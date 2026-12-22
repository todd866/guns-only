//! Aircraft: the player's jet, everyone else's, their shadows on themselves, their glass and their
//! flames.
//!
//! Each frame [`Jets::prepare`] decides how to draw every jet and sends the numbers over.
//! [`Jets::before_scene`] draws the shadow maps and the little pictures of far jets. Then
//! [`Jets::draw_solid`] goes into the scene before the sky, and [`Jets::draw_clear`] after it.

mod cockpit;
mod draw;
mod flame;
mod ground;
mod hangar;
mod lamp;
mod pipelines;
mod pose;
mod seen;
mod sheet;
mod sunmap;
mod sunview;

pub use cockpit::CockpitFiles;
pub use ground::{GroundShadows, ground_shadow_wgsl};
pub use hangar::AircraftFiles;

use crate::affine::Affine;
use crate::bindings::{group, picture, sampler};
use crate::camera::{Camera, Mat4};
use crate::gpu::Gpu;
use crate::models::ModelError;
use crate::table::Table;
use crate::{Scene, Seat};
use cockpit::Cockpit;
use flame::FlameUniforms;
use guns_core::{JetFrame, JetKind, V3, math, v3};
use hangar::{Aircraft, Hangar};
use lamp::LampUniforms;
use pipelines::Pipelines;
use pose::Show;
use seen::Seen;
use sheet::Sheet;
use std::ops::Range;
use sunmap::SunMap;
use sunview::SunView;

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
    up: [f32; 4],
    first_part: u32,
    lift: f32,
    outdoors: f32,
    channel: u32,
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
    lamps: Table<LampUniforms>,
    lamp_group: wgpu::BindGroup,
    /// For the pass that draws the ground.
    pub ground: GroundShadows,
    cockpit: Option<Cockpit>,
    edge: wgpu::Sampler,
    near: Vec<Draw>,
    /// Small jets, each with the little picture it goes into.
    far: Vec<(u32, Draw)>,
    /// What to draw into each shadow map.
    casters: Vec<(usize, Draw)>,
    /// Jets that throw a shadow on the ground.
    low: Vec<Draw>,
    /// The cockpit's place in the table of [`JetUniforms`], and the canopy over it.
    inside: Option<(u32, Draw)>,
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
        let blank = gpu.target("displays switched off", (1, 1), wgpu::TextureFormat::Rgba8UnormSrgb, 1);
        let scene_group = scene_group(gpu, &pipelines, &jets, &parts, &sun_map, &edge, &blank.view);
        let lamps = Table::new(gpu, "lamps", 3 * MOST_JETS);
        let lamp_group = group(gpu, "lamps", &pipelines.flame_layout, &[lamps.buffer.as_entire_binding()]);
        let ground = GroundShadows::new(gpu, &smooth("ground shadow", 1, None));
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
            lamps,
            lamp_group,
            ground,
            cockpit: None,
            edge,
            near: Vec::new(),
            far: Vec::new(),
            casters: Vec::new(),
            low: Vec::new(),
            inside: None,
        }
    }

    pub fn load(&mut self, gpu: &Gpu, files: &AircraftFiles<'_>) -> Result<(), ModelError> {
        self.hangar.load(gpu, &self.pipelines.skin_layout, &self.sheen, files)
    }

    pub fn load_cockpit(&mut self, gpu: &Gpu, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        self.cockpit = Some(Cockpit::load(gpu, &self.pipelines.skin_layout, &self.sheen, files)?);
        Ok(())
    }

    /// What the cockpit displays show from now on: a colour texture laid out as in
    /// [`crate::models::SCREENS`]. The caller keeps drawing into it.
    pub fn show_on_displays(&mut self, gpu: &Gpu, screens: &wgpu::TextureView) {
        self.scene_group = scene_group(gpu, &self.pipelines, &self.jets, &self.parts, &self.sun_map, &self.edge, screens);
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
        self.lamps.clear();
        self.ground.clear();
        self.low.clear();
        self.inside = None;
        let camera = &scene.camera;
        let view = View { camera, clip: camera.view_proj(size.0 as f64 / size.1.max(1) as f64), size, sun: scene.light.sun, time: scene.time };

        let mut order: Vec<(&JetFrame, usize, Seen)> = Vec::new();
        let player = &scene.frame.player;
        for jet in core::iter::once(player).chain(&scene.frame.others) {
            let Some(aircraft) = self.hangar.find(jet.kind) else { continue };
            let seen = look(&view, jet, &self.hangar.aircraft[aircraft]);
            if seen.visible || ground::is_low(jet.agl) {
                order.push((jet, aircraft, seen));
            }
        }
        // The player's jet first, whatever its distance, and then the nearest. So if any table runs
        // out of room it is the furthest jets that lose by it.
        order.sort_by(|a, b| (a.0.id != player.id).cmp(&(b.0.id != player.id)).then(a.2.depth.total_cmp(&b.2.depth)));
        let inside = scene.seat == Seat::Cockpit && self.place_cockpit(&view, player);
        for (rank, (jet, aircraft, seen)) in order.iter().enumerate() {
            let own = scene.seat == Seat::Cockpit && jet.id == player.id;
            if own && !inside {
                continue;
            }
            let show = if own { Show::FROM_INSIDE } else if jet.ejected { Show::EJECTED } else { Show::ALL };
            // Seen from its own cockpit a jet is all edges and no nose: the finest model would be wasted.
            let level = if own { 1 - gpu.quality.detail.min(1) as usize } else { seen::level(seen.width) };
            self.place(&view, jet, *aircraft, seen, level, &show, rank + usize::from(inside));
        }
        self.jets.send(gpu);
        self.parts.send(gpu);
        self.flames.send(gpu);
        self.sheet.send(gpu);
        self.lamps.send(gpu);
        self.ground.send(gpu);
    }

    #[allow(clippy::too_many_arguments)]
    fn place(&mut self, view: &View<'_>, jet: &JetFrame, aircraft: usize, seen: &Seen, level: usize, show: &Show, slot: usize) {
        let craft = &self.hangar.aircraft[aircraft];
        let world = Affine::new(jet.att, jet.pos - view.camera.eye);
        let shape = &craft.levels[level];

        // Small jets go into a little picture first, with a projection of their own.
        let mut clip = view.clip;
        let mut tile = None;
        if seen.visible && seen.width < seen::SMALL {
            let per_metre = seen.width / (2.0 * craft.radius);
            let small = seen::small(seen, per_metre, craft.outline, jet.att.unrotate(-world.origin).unit());
            tile = self.sheet.add(&small, view.camera.near / seen.depth);
            if tile.is_some() {
                clip = seen::narrowed(&view.clip, seen, &small, view.size);
            }
        }

        let pose = shape.rig.pose(&shape.model, &jet.surfaces, show);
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
        let channel = self.ground.add(&world, &sun_view, view.sun, jet.agl);
        let row = JetUniforms {
            clip: world.projected(&clip),
            world: world.rows(),
            sun_view: sun_view.square.rows(),
            sun_rect: SunMap::rect(slot),
            flame: [root(0), root(1)],
            exhaust: [exhaust.x as f32, exhaust.y as f32, exhaust.z as f32, heat(jet)],
            glass: glass(jet.kind),
            up: vec4(world.y),
            first_part,
            lift: self.sun_map.lift(slot, &sun_view),
            outdoors: 1.0,
            channel: channel.unwrap_or(0),
        };
        let Some(row) = self.jets.add([row].into_iter()) else { return };
        let draw = Draw { aircraft, level, livery: jet.livery, row, flames };
        if channel.is_some() {
            self.low.push(draw.clone());
        }
        if !seen.visible {
            return;
        }
        self.lamps.add(lamp::lamps(jet, &self.hangar.aircraft[aircraft], &world, view.time).into_iter());
        if SunMap::rect(slot)[2] > 0.0 {
            self.casters.push((slot, draw.clone()));
        }
        match tile {
            Some(tile) => self.far.push((tile, draw)),
            None => self.near.push(draw),
        }
    }

    /// The cockpit, the canopy over it, and the shadows both throw inside. False if the models are
    /// not there, and the view is then of the world alone.
    fn place_cockpit(&mut self, view: &View<'_>, jet: &JetFrame) -> bool {
        let (Some(cockpit), Some(aircraft)) = (&self.cockpit, self.hangar.find(jet.kind)) else { return false };
        let craft = &self.hangar.aircraft[aircraft];
        let Some(eye) = craft.levels[0].model.locator("loc_eye") else { return false };
        let body = Affine::new(jet.att, jet.pos - view.camera.eye);
        let seat = Affine { origin: body.point(eye), ..body };
        // The jet around the pilot shades him from below, so its whole depth counts.
        let sun_view = sunview::fit(jet.att.unrotate(view.sun), &cockpit.shape.model.reach, 2.0 * craft.radius);
        let around = SunView { square: sun_view.square.of(&Affine { origin: -eye, ..Affine::IDENTITY }), ..sun_view };
        let shell = &craft.levels[1];
        let shell_pose = shell.rig.pose(&shell.model, &jet.surfaces, &Show { canopy: true, ..Show::FROM_INSIDE });
        let cockpit_parts = self.parts.add(cockpit.pose(jet).iter().map(Affine::rows));
        let shell_parts = self.parts.add(shell_pose.iter().map(Affine::rows));
        let (Some(cockpit_parts), Some(shell_parts)) = (cockpit_parts, shell_parts) else { return false };
        let row = |place: &Affine, clip: Mat4, sun: &SunView, first_part: u32| JetUniforms {
            clip: place.projected(&clip),
            world: place.rows(),
            sun_view: sun.square.rows(),
            sun_rect: SunMap::rect(0),
            flame: [[0.0; 4]; 2],
            exhaust: [0.0; 4],
            glass: glass(jet.kind),
            up: vec4(place.y),
            first_part,
            lift: self.sun_map.lift(0, sun),
            outdoors: 0.86,
            channel: 0,
        };
        let rows = [row(&seat, cockpit::close_up(&view.clip), &sun_view, cockpit_parts), row(&body, view.clip, &around, shell_parts)];
        let Some(first) = self.jets.add(rows.into_iter()) else { return false };
        let canopy = Draw { aircraft, level: 1, livery: jet.livery, row: first + 1, flames: 0..0 };
        self.casters.push((0, canopy.clone()));
        self.inside = Some((first, canopy));
        true
    }

    /// The hot air behind the player's nozzles, for the last pass to bend the picture with: the two
    /// numbers of the same names in [`crate::FrameUniforms`].
    pub fn plume(&self, scene: &Scene<'_>, aspect: f64) -> ([f32; 4], [f32; 4]) {
        /// How far back the air still visibly shakes, metres.
        const LONG: f64 = 14.0;
        const NONE: ([f32; 4], [f32; 4]) = ([0.0; 4], [0.0; 4]);
        let (jet, camera) = (&scene.frame.player, &scene.camera);
        let Some(aircraft) = self.hangar.find(jet.kind) else { return NONE };
        if scene.seat == Seat::Cockpit || !jet.alive {
            return NONE;
        }
        let craft = &self.hangar.aircraft[aircraft];
        let start = jet.pos + jet.att.rotate((nozzle(craft, 0) + nozzle(craft, 1)) * 0.5);
        let away = |p: V3| (p - camera.eye).dot(camera.att.forward());
        let (near, back) = (away(start), -jet.att.forward());
        if near < 2.0 || near > 400.0 {
            return NONE;
        }
        // Stop well short of a camera that rides in the exhaust.
        let coming = -back.dot(camera.att.forward());
        let long = if coming > 0.0 { LONG.min(0.6 * near / coming) } else { LONG };
        let end = start + back * long;
        let (Some(a), Some(b)) = (camera.project(aspect, start), camera.project(aspect, end)) else { return NONE };
        let share = 1.0 / math::tan(camera.fov_y * 0.5);
        let half = |r: f64, p: V3| (r * share / away(p)) as f32;
        let strength = 0.35 + 0.65 * (jet.power * 0.5).clamp(0.0, 1.0);
        ([a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32], [half(1.5, start), half(2.2, end), strength as f32, 0.0])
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
}

/// How big a jet looks, with room for its flames.
fn look(view: &View<'_>, jet: &JetFrame, craft: &Aircraft) -> Seen {
    let tail = if jet.burner > 0.01 { flame::LENGTH } else { 0.0 };
    let middle = craft.middle - V3::FORWARD * (tail * 0.5);
    seen::seen(view.camera, view.size, jet.pos + jet.att.rotate(middle), craft.radius + tail * 0.5)
}

fn vec4(v: V3) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, 0.0]
}

fn scene_group(
    gpu: &Gpu,
    p: &Pipelines,
    jets: &Table<JetUniforms>,
    parts: &Table<[[f32; 4]; 3]>,
    sun_map: &SunMap,
    edge: &wgpu::Sampler,
    screens: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let things = [jets.buffer.as_entire_binding(), parts.buffer.as_entire_binding(), picture(sun_map.view()), sampler(edge), picture(screens)];
    group(gpu, "jets", &p.scene_layout, &things)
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
