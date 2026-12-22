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
mod motion;
mod pipelines;
mod plume;
mod pose;
mod rank;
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
use guns_core::{JetFrame, JetId, JetKind, V3, v3};
use hangar::{Aircraft, Hangar};
use lamp::LampUniforms;
use motion::{Motion, Mover};
use pipelines::Pipelines;
use pose::Show;
use rank::Ranks;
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
    coat: [f32; 4],
    up: [f32; 4],
    first_part: u32,
    lift: f32,
    outdoors: f32,
    channel: u32,
}

const MOST_JETS: usize = 24;
const MOST_PARTS: usize = 1024;
/// How far below the canopy frame its seal reaches, metres.
const SEAL: f64 = 0.06;

/// One jet as it will be drawn.
#[derive(Clone, Debug)]
struct Draw {
    aircraft: usize,
    level: usize,
    livery: guns_core::Livery,
    /// Its place in the table of [`JetUniforms`], and its flames' places in theirs.
    row: u32,
    flames: Range<u32>,
    /// Which of them the eye is inside.
    engulfed: [bool; 2],
}

/// What surrounds the pilot when the camera is in his seat.
struct Inside {
    /// The cockpit's place in the table of [`JetUniforms`].
    cockpit: u32,
    canopy: Draw,
    /// The canopy's frame again, a little lower. The frame and the cockpit's sill are different
    /// models and leave a slot between them; this fills it, as the rubber seal does.
    seal: Draw,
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
    inside: Option<Inside>,
    ranks: Ranks,
    /// Kept only for a scaler that follows things from picture to picture.
    motion: Option<Motion>,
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
        let motion = gpu.quality.upscaler.then(|| Motion::new(gpu, frame, &parts.buffer));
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
            ranks: Ranks::default(),
            motion,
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

    /// Decide how to draw every jet, and send the numbers to the graphics card. `clip` is the
    /// projection of this picture.
    pub fn prepare(&mut self, gpu: &Gpu, scene: &Scene<'_>, size: (u32, u32), clip: Mat4) {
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
        if let Some(m) = &mut self.motion {
            m.movers.clear();
        }
        let camera = &scene.camera;
        let view = View { camera, clip, size, sun: scene.light.sun, time: scene.time };

        let player = &scene.frame.player;
        let mut order: Vec<(&JetFrame, usize, Seen)> = core::iter::once(player)
            .chain(&scene.frame.others)
            .filter_map(|jet| {
                let aircraft = self.hangar.find(jet.kind)?;
                Some((jet, aircraft, look(&view, jet, &self.hangar.aircraft[aircraft])))
            })
            .collect();
        // A shadow can fall in view from a jet that is not, so these go by where the shadow lands, with
        // a little room for sloping ground to move it.
        let landings: Vec<_> = order
            .iter()
            .map(|(jet, _, _)| {
                let seen = seen::seen(camera, size, ground::landing(jet, view.sun)?, 25.0);
                seen.visible.then_some(seen.away)
            })
            .collect();
        let shading: Vec<JetId> = rank::nearest(&landings, ground::JETS).into_iter().map(|i| order[i].0.id).collect();
        order.retain(|(jet, _, seen)| seen.visible || shading.contains(&jet.id));
        // The player's jet first, whatever its distance, then the nearest that can be seen. So if any
        // table runs out of room it is the furthest jets that lose by it.
        let others: Vec<_> = order.iter().filter(|(jet, _, seen)| seen.visible && jet.id != player.id).map(|(jet, _, seen)| (jet.id, seen.away)).collect();
        self.ranks.update(&others);
        order.sort_by_key(|(jet, _, _)| (jet.id != player.id, self.ranks.of(jet.id)));
        let inside = scene.seat == Seat::Cockpit && self.place_cockpit(&view, player);
        for (jet, aircraft, seen) in &order {
            let own = scene.seat == Seat::Cockpit && jet.id == player.id;
            if own && !inside {
                continue;
            }
            // The first shadow map is the player's even when he is out of the picture. From his seat
            // the cockpit has it, and what he sees of his jet takes the next.
            let slot = usize::from(inside) + if jet.id == player.id { 0 } else { self.ranks.of(jet.id).saturating_add(1) };
            let show = if own { Show::FROM_INSIDE } else if jet.ejected { Show::EJECTED } else { Show::ALL };
            // Seen from its own cockpit a jet is all edges and no nose: the finest model would be wasted.
            let level = if own { 1 - gpu.quality.detail.min(1) as usize } else { seen::level(seen.width) };
            self.place(&view, jet, *aircraft, seen, level, &show, slot, shading.contains(&jet.id));
        }
        if let Some(m) = &mut self.motion {
            let steady = camera.view_proj(size.0 as f64 / size.1.max(1) as f64);
            let places = core::iter::once(player).chain(&scene.frame.others).map(|j| (j.id, j.att, j.pos)).collect();
            m.send(gpu, steady, camera.eye, places);
        }
        self.jets.send(gpu);
        self.parts.send(gpu);
        self.flames.send(gpu);
        self.sheet.send(gpu);
        self.lamps.send(gpu);
        self.ground.send(gpu);
    }

    #[allow(clippy::too_many_arguments)]
    fn place(&mut self, view: &View<'_>, jet: &JetFrame, aircraft: usize, seen: &Seen, level: usize, show: &Show, slot: usize, shades: bool) {
        let craft = &self.hangar.aircraft[aircraft];
        let world = Affine::new(jet.att, jet.pos - view.camera.eye);
        let shape = &craft.levels[level];

        // Small jets go into a little picture first, with a projection of their own.
        let mut clip = view.clip;
        let mut tile = None;
        if seen.visible && seen.width < seen::SMALL {
            let small = seen::small(seen, craft.outline, jet.att.unrotate(-world.origin).unit());
            tile = self.sheet.add(&small, view.camera.near / seen.depth);
            if tile.is_some() {
                clip = seen::narrowed(&view.clip, seen, &small, view.size);
            }
        }

        let pose = shape.rig.pose(&shape.model, &jet.surfaces, show);
        let Some(first_part) = self.parts.add(pose.iter().map(Affine::rows)) else { return };
        let sun_view = sunview::fit(jet.att.unrotate(view.sun), &shape.model.reach, 0.0);
        let (flames, engulfed) = self.add_flames(view, jet, aircraft, &world, &clip);
        let craft = &self.hangar.aircraft[aircraft];
        let angles = craft.levels[level].rig.exhaust_angles(&jet.surfaces);
        let exhaust = world.direction(flame::place(V3::ZERO, angles[0]).z);
        let root = |k: usize| {
            let p = world.point(nozzle(craft, k));
            [p.x as f32, p.y as f32, p.z as f32, jet.burner]
        };
        let channel = if shades { self.ground.add(&world, &sun_view, view.sun, jet.agl) } else { None };
        let row = JetUniforms {
            clip: world.projected(&clip),
            world: world.rows(),
            sun_view: sun_view.square.rows(),
            sun_rect: SunMap::rect(slot),
            flame: [root(0), root(1)],
            exhaust: [exhaust.x as f32, exhaust.y as f32, exhaust.z as f32, heat(jet)],
            glass: glass(jet.kind),
            coat: coat(jet.kind),
            up: vec4(world.y),
            first_part,
            lift: self.sun_map.lift(slot, &sun_view),
            outdoors: 1.0,
            channel: channel.unwrap_or(0),
        };
        let Some(row) = self.jets.add([row].into_iter()) else { return };
        let draw = Draw { aircraft, level, livery: jet.livery, row, flames, engulfed };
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
        if let Some(m) = &mut self.motion {
            // Room for two pixels all round.
            let swell = if tile.is_some() { 1.0 + 2.0 / (seen.per_metre * self.hangar.aircraft[aircraft].radius) } else { 1.0 };
            let mover = Mover { draw: draw.clone(), jet: jet.id, in_jet: Affine::IDENTITY, drawn: world.projected(&view.clip), first_part, swell: swell as f32, is_cockpit: false };
            m.movers.push(mover);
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
        let show = Show { canopy: true, ..Show::FROM_INSIDE };
        // The canopy and its frame are near enough for the finest model. Their shadows are not.
        let shell = |level: usize| craft.levels[level].rig.pose(&craft.levels[level].model, &jet.surfaces, &show);
        let mut add = |pose: Vec<Affine>| self.parts.add(pose.iter().map(Affine::rows));
        let (Some(cockpit_parts), Some(canopy_parts), Some(shade_parts)) = (add(cockpit.pose(jet)), add(shell(0)), add(shell(1))) else { return false };
        // The glass comes within a hand of the pilot's head, so it is drawn like the cockpit.
        let clip = cockpit::close_up(&view.clip);
        let row = |place: &Affine, sun: &SunView, first_part: u32| JetUniforms {
            clip: place.projected(&clip),
            world: place.rows(),
            sun_view: sun.square.rows(),
            sun_rect: SunMap::rect(0),
            flame: [[0.0; 4]; 2],
            exhaust: [0.0; 4],
            glass: glass(jet.kind),
            coat: [0.0; 4],
            up: vec4(place.y),
            first_part,
            lift: self.sun_map.lift(0, sun),
            outdoors: 0.86,
            channel: 0,
        };
        let rows = [
            row(&seat, &sun_view, cockpit_parts),
            row(&body, &around, canopy_parts),
            row(&Affine { origin: body.point(-V3::UP * SEAL), ..body }, &around, canopy_parts),
            row(&body, &around, shade_parts),
        ];
        let Some(first) = self.jets.add(rows.into_iter()) else { return false };
        let canopy = Draw { aircraft, level: 0, livery: jet.livery, row: first + 1, flames: 0..0, engulfed: [false; 2] };
        self.casters.push((0, Draw { level: 1, row: first + 3, ..canopy.clone() }));
        if let Some(m) = &mut self.motion {
            let mover = |in_jet: Affine, clip: &Mat4, first_part, is_cockpit| Mover { draw: canopy.clone(), jet: jet.id, in_jet, drawn: body.of(&in_jet).projected(clip), first_part, swell: 1.0, is_cockpit };
            m.movers.push(mover(Affine { origin: eye, ..Affine::IDENTITY }, &cockpit::close_up(&view.clip), cockpit_parts, true));
        }
        self.inside = Some(Inside { cockpit: first, seal: Draw { row: first + 2, ..canopy.clone() }, canopy });
        true
    }

    fn add_flames(&mut self, view: &View<'_>, jet: &JetFrame, aircraft: usize, world: &Affine, clip: &Mat4) -> (Range<u32>, [bool; 2]) {
        let first = self.flames.len();
        if jet.burner <= 0.01 {
            return (first..first, [false; 2]);
        }
        let craft = &self.hangar.aircraft[aircraft];
        let angles = craft.levels[0].rig.exhaust_angles(&jet.surfaces);
        let pair = [0, 1].map(|k| flame::uniforms(jet, k, &flame::place(nozzle(craft, k), angles[k]), world, clip, view.time));
        let engulfed = pair.map(|f| f.holds_the_eye(view.camera.near));
        match self.flames.add(pair.into_iter()) {
            Some(first) => (first..first + 2, engulfed),
            None => (first..first, [false; 2]),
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

/// What the paint is made of: how much its shiny outer layer mirrors straight on, how rough that
/// layer is, and the share of metal flakes underneath. The F-22's radar coating is full of flakes and
/// shines like brushed bronze when the sun is low. The Flankers wear ordinary semi-matt paint.
fn coat(kind: JetKind) -> [f32; 4] {
    match kind {
        JetKind::F22 => [0.06, 0.28, 0.55, 0.0],
        JetKind::Su27 | JetKind::Su35 => [0.04, 0.36, 0.0, 0.0],
    }
}
