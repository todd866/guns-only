//! Aircraft: the player's jet, everyone else's, their shadows on themselves, their glass and their
//! flames.
//!
//! Each frame [`Jets::prepare`] decides how to draw every jet and sends the numbers over.
//! [`Jets::before_scene`] draws the shadow maps and the little pictures of far jets. Then
//! [`Jets::draw_solid`] goes into the scene before the sky, and [`Jets::draw_clear`] after it.

mod cab;
mod car;
mod cockpit;
mod dials;
mod draw;
mod flame;
mod ground;
mod hangar;
mod lamp;
mod motion;
mod pipelines;
mod placard;
mod plume;
pub(crate) mod pose;
mod rank;
mod rotors;
mod seen;
mod sheet;
mod signs;
mod sunmap;
mod sunview;
mod traffic;
mod vapour;

pub use cab::CabPose;
pub use car::{CarBodyFiles, CarBodyPose};
pub use cockpit::CockpitFiles;
#[cfg(not(target_arch = "wasm32"))]
pub use cockpit::instrument_sheet;
pub use ground::{GroundShadows, ground_shadow_wgsl};
pub use hangar::AircraftFiles;
pub use traffic::{ALASKA_PAINTS, SCHOOL_BUS_PAINT, TRAFFIC_KINDS, TRAFFIC_LODS, TrafficFiles, TrafficKind, TrafficMetrics, TrafficPose, alaska_paint};

use crate::affine::Affine;
use crate::bindings::{group, picture, sampler};
use crate::camera::{Camera, Mat4};
use crate::gpu::Gpu;
use crate::models::ModelError;
use crate::table::Table;
use crate::{Scene, Seat};
use cockpit::{Cockpit, Inside};
use flame::FlameUniforms;
use guns_core::{JetFrame, JetId, JetKind, V3, v3};
use hangar::{Aircraft, Hangar};
use lamp::LampUniforms;
use motion::{Motion, Mover};
use pipelines::Pipelines;
use pose::Show;
use rank::Ranks;
use rotors::DiscUniforms;
use seen::Seen;
use sheet::Sheet;
use std::ops::Range;
use sunmap::SunMap;
use vapour::VapourUniforms;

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
    instruments: [f32; 4],
    air: [f32; 4],
    readings: [f32; 4],
    approach: [f32; 4],
    motion: [f32; 4],
    systems: [f32; 4],
    paint_light: [f32; 4],
}

const MOST_JETS: usize = 112;
/// An F-22 has some 45 moving parts, and one that finds no room for them is not drawn.
const MOST_PARTS: usize = 48 * MOST_JETS;

/// One jet as it will be drawn.
#[derive(Clone, Debug)]
struct Draw {
    aircraft: usize,
    level: usize,
    livery: guns_core::Livery,
    /// Its place in the table of [`JetUniforms`], and its flames' places in theirs.
    row: u32,
    /// The same for its shadow on the ground, which shows blades that the eye sees only as a blur.
    shadow: u32,
    flames: Range<u32>,
    /// Which of them the eye is inside.
    engulfed: [bool; 2],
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
    discs: Table<DiscUniforms>,
    disc_group: wgpu::BindGroup,
    vapours: Table<VapourUniforms>,
    vapour_group: wgpu::BindGroup,
    slices: u32,
    /// For the pass that draws the ground.
    pub ground: GroundShadows,
    /// One for each kind of aircraft the player can sit in.
    cockpits: Vec<(JetKind, Cockpit)>,
    cab: Option<cab::Cab>,
    cab_pose: Option<CabPose>,
    seated_cab: Option<cab::SeatedCab>,
    car_body: Option<car::CarBody>,
    car_poses: Vec<CarBodyPose>,
    car_draws: Vec<car::CarBodyDraw>,
    traffic_cars: Option<traffic::TrafficCars>,
    traffic_poses: Vec<TrafficPose>,
    traffic_override: bool,
    edge: wgpu::Sampler,
    near: Vec<Draw>,
    /// Small jets, each with the little picture it goes into.
    far: Vec<(u32, Draw)>,
    /// What to draw into each shadow map.
    casters: Vec<(usize, Draw)>,
    /// Jets that throw a shadow on the ground.
    low: Vec<(Draw, u32)>,
    inside: Option<Inside>,
    ranks: Ranks,
    /// Kept only for a scaler that follows things from picture to picture.
    motion: Option<Motion>,
}

/// What stays the same for every jet in one picture.
struct View<'a> {
    seat: Seat,
    display_height: u32,
    camera: &'a Camera,
    clip: Mat4,
    size: (u32, u32),
    sun: V3,
    time: f64,
}

impl Jets {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> Jets {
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
        let ground = GroundShadows::new(gpu, &smooth("ground shadow", 1, None));
        let pipelines = Pipelines::new(gpu, frame, &ground.layout);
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
        let lamps = Table::new(gpu, "lamps", lamp::LAMPS_EACH * MOST_JETS);
        let lamp_group = group(gpu, "lamps", &pipelines.flame_layout, &[lamps.buffer.as_entire_binding()]);
        let discs = Table::new(gpu, "rotors", 2 * MOST_JETS);
        let disc_group = group(gpu, "rotors", &pipelines.flame_layout, &[discs.buffer.as_entire_binding()]);
        let vapours = Table::new(gpu, "vapour", 4);
        let vapour_group = group(gpu, "vapour", &pipelines.flame_layout, &[vapours.buffer.as_entire_binding()]);
        let slices = pipelines::slices(gpu);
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
            discs,
            disc_group,
            vapours,
            vapour_group,
            slices,
            ground,
            cockpits: Vec::new(),
            cab: None,
            cab_pose: None,
            seated_cab: None,
            car_body: None,
            car_poses: Vec::new(),
            car_draws: Vec::new(),
            traffic_cars: None,
            traffic_poses: Vec::new(),
            traffic_override: false,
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

    /// See [`crate::gpu::InAir`].
    pub(crate) fn suit(&mut self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, thick: bool) {
        self.pipelines.suit(gpu, frame, &self.ground.layout, thick);
        for (kind, cockpit) in &mut self.cockpits {
            cockpit.solid.suit(thick, |thick| self.pipelines.cockpit(gpu, *kind, thick));
            if let Some(under) = &mut cockpit.under {
                under.suit(thick, |thick| self.pipelines.cockpit_under(gpu, *kind, thick));
            }
        }
        if let Some(cab) = &mut self.cab {
            cab.cockpit.solid.suit(thick, |thick| self.pipelines.cockpit(gpu, JetKind::Car, thick));
        }
    }

    pub fn load(&mut self, gpu: &Gpu, files: &AircraftFiles<'_>) -> Result<(), ModelError> {
        self.hangar.load(gpu, &self.pipelines.skin_layout, &self.sheen, files)
    }

    /// Make the pilot who talks with his hands ready to be drawn.
    pub fn make_signer(&mut self, gpu: &Gpu) -> Result<(), ModelError> {
        self.hangar.make_signer(gpu, &self.pipelines.skin_layout, &self.sheen)
    }

    pub fn load_cockpit(&mut self, gpu: &Gpu, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        self.load_cockpit_of(gpu, JetKind::F22, files)
    }

    /// The inside of another aircraft that the player can fly.
    pub fn load_cockpit_of(&mut self, gpu: &Gpu, kind: JetKind, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        let cockpit = Cockpit::load(gpu, &self.pipelines, &self.sheen, kind, files)?;
        self.cockpits.retain(|c| c.0 != kind);
        self.cockpits.push((kind, cockpit));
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
    pub fn prepare(&mut self, gpu: &Gpu, scene: &Scene<'_>, size: (u32, u32), display_height: u32, clip: Mat4, variation: f64) {
        self.jets.clear();
        self.parts.clear();
        self.flames.clear();
        self.sheet.clear();
        self.near.clear();
        self.far.clear();
        self.casters.clear();
        self.lamps.clear();
        self.discs.clear();
        self.vapours.clear();
        self.ground.clear();
        self.low.clear();
        self.inside = None;
        self.seated_cab = None;
        if let Some(cab) = &mut self.cab {
            cab.dirty = false;
        }
        if let Some(m) = &mut self.motion {
            m.movers.clear();
        }
        let camera = &scene.camera;
        let view = View { seat: scene.seat, display_height, camera, clip, size, sun: scene.light.sun, time: scene.time };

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
                // The outline is of the whole thing, so a ship would seem to stand in its own shadow.
                if matches!(jet.kind, JetKind::Ship | JetKind::Signer) {
                    return None;
                }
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
        let inside = scene.seat == Seat::Cockpit && self.place_cockpit(&view, scene.frame, variation);
        if !inside && let Some(pose) = self.cab_pose {
            self.place_cab(gpu, &view, &pose);
        }
        self.place_car_bodies(&view);
        self.place_traffic(gpu, &view);
        for (jet, aircraft, seen) in &order {
            let own = scene.seat != Seat::Outside && jet.id == player.id;
            if own && !inside {
                continue;
            }
            // The first shadow map is the player's even when he is out of the picture. From his seat
            // the cockpit has it, and what he sees of his jet takes the next.
            let slot = usize::from(inside) + if jet.id == player.id { 0 } else { self.ranks.of(jet.id).saturating_add(1) };
            let show = if own && matches!(jet.kind, JetKind::Gunship | JetKind::Heron | JetKind::F15EX) { Show::NOTHING } else if own { Show::FROM_INSIDE } else if jet.ejected { Show::EJECTED } else if jet.surfaces.signs.apart { Show { crew: false, ..Show::ALL } } else { Show::ALL };
            // Seen from its own cockpit a jet is all edges and no nose: the finest model would be wasted.
            let level = if own && jet.kind == JetKind::Cub { 0 } else if own { 1 - gpu.quality.detail.min(1) as usize } else { seen::level(seen.width) };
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
        self.discs.send(gpu);
        self.vapours.send(gpu);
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
        let assist = view.seat == Seat::Hud || (view.seat == Seat::Cockpit && jet.side == guns_core::Side::Bandit);
        let fighter = assist && jet.kind == JetKind::F22 && !jet.on_ground;
        let mut magnification = 1.0;
        if seen.visible && seen.width < seen::SMALL {
            let mut picture = *seen;
            if fighter {
                // Centre the lens on the same point as the sight. The centre
                // of the bounding box moves when the afterburner lights.
                let centre = seen::seen(view.camera, view.size, jet.pos, craft.radius);
                magnification = seen::fighter_scale(&centre, view.size.1, view.display_height);
                // Once the lens has faded out the tile can fill right
                // to its edge. Keep its original allowance for the flame.
                if magnification > 1.0 {
                    picture.at = centre.at;
                    picture.per_metre = centre.per_metre * magnification;
                }
            }
            let mut small = seen::small(&picture, craft.outline, jet.att.unrotate(-world.origin).unit());
            tile = self.sheet.add(&small, view.camera.near / seen.depth, magnification);
            if tile.is_some() {
                // Only the subpixel filter spreads a fixed amount of light.
                // The lens enlarges the projected aircraft at full contrast.
                small.grown *= magnification;
                clip = seen::narrowed(&view.clip, &picture, &small, view.size);
            } else {
                magnification = 1.0;
            }
        }

        let mut surfaces = jet.surfaces;
        if jet.kind == JetKind::F15EX {
            let opening = (1.0 - jet.power as f32).max(jet.burner);
            surfaces.nozzle = [opening; 2];
            surfaces.gun_door = if jet.on_ground && jet.running == 0.0 && jet.tas < 0.1 { 1.0 } else { 0.0 };
            surfaces.leading_flap = (jet.alpha as f32 * 3.0).clamp(0.0, 1.0);
        }
        let pose = shape.rig.pose(&shape.model, &surfaces, show, jet.att);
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
        let paint_light = if tile.is_some() && jet.kind == JetKind::F22 {
            seen::fighter_light(seen.width)
        } else { 1.0 };
        let apron_snow = if jet.kind == JetKind::Gunship {
            let low = 1.0 - guns_core::math::smoothstep(jet.agl, 0.08, 0.45);
            let still = 1.0 - guns_core::math::smoothstep(jet.surfaces.rotors.spin[0] as f64, 0.5, 3.5);
            (low * still) as f32
        } else {
            0.0
        };
        let uniforms = JetUniforms {
            clip: world.projected(&clip),
            world: world.rows(),
            sun_view: sun_view.square.rows(),
            sun_rect: SunMap::rect(slot),
            flame: [root(0), root(1)],
            exhaust: [exhaust.x as f32, exhaust.y as f32, exhaust.z as f32, heat(jet)],
            glass: glass(jet.kind),
            coat: coat(jet.kind),
            up: [world.y.x as f32, world.y.y as f32, world.y.z as f32, mud(jet)],
            first_part,
            lift: self.sun_map.lift(slot, &sun_view),
            outdoors: 1.0 - jet.indoors,
            paint_light: [paint_light; 4],
            channel: channel.unwrap_or(0),
            instruments: [0.0; 4],
            air: [0.0, 0.0, apron_snow, 0.0],
            readings: [0.0; 4],
            approach: [0.0; 4],
            motion: [0.0; 4],
            systems: [0.0; 4],
        };
        let Some(row) = self.jets.add([uniforms].into_iter()) else { return };
        let livery = if jet.kind == JetKind::F22 && jet.side == guns_core::Side::Bandit {
            guns_core::Livery::Regular
        } else { jet.livery };
        let mut draw = Draw { aircraft, level, livery, row, shadow: row, flames, engulfed };
        if channel.is_some() && (!show.body || jet.surfaces.rotors.spin[0] > 0.0) {
            // Again with every part there, for its shadow alone.
            let mut slow = surfaces;
            slow.rotors.spin = [0.0; 2];
            let shape = &self.hangar.aircraft[aircraft].levels[level];
            let pose = shape.rig.pose(&shape.model, &slow, &Show { body: true, ..*show }, jet.att);
            if let Some(first_part) = self.parts.add(pose.iter().map(Affine::rows)) {
                draw.shadow = self.jets.add([JetUniforms { first_part, ..uniforms }].into_iter()).unwrap_or(row);
            }
        }
        if let Some(channel) = channel {
            self.low.push((draw.clone(), channel));
        }
        if !seen.visible {
            return;
        }
        self.discs.add(rotors::discs(jet, &world));
        if show.canopy && seen.width > 12.0 {
            self.vapours.add(vapour::uniforms(jet, &world, view.time, magnification).into_iter());
        }
        let lamps = lamp::lamps(jet, craft, &world, view.sun, view.time, magnification, fighter);
        self.lamps.add(lamps.into_iter());
        if SunMap::rect(slot)[2] > 0.0 {
            self.casters.push((slot, draw.clone()));
        }
        if let Some(m) = &mut self.motion {
            // Room for two pixels all round.
            let swell = if tile.is_some() { magnification + 2.0 / (seen.per_metre * craft.radius) } else { 1.0 };
            let mover = Mover { draw: draw.clone(), jet: jet.id, in_jet: Affine::IDENTITY, drawn: world.projected(&view.clip), first_part, swell: swell as f32, is_cockpit: false };
            m.movers.push(mover);
        }
        match tile {
            Some(tile) => self.far.push((tile, draw)),
            None => self.near.push(draw),
        }
    }

    fn add_flames(&mut self, view: &View<'_>, jet: &JetFrame, aircraft: usize, world: &Affine, clip: &Mat4) -> (Range<u32>, [bool; 2]) {
        let first = self.flames.len();
        if jet.burner <= 0.01 {
            return (first..first, [false; 2]);
        }
        let craft = &self.hangar.aircraft[aircraft];
        let angles = craft.levels[0].rig.exhaust_angles(&jet.surfaces);
        let pair = [0, 1].map(|k| flame::uniforms(jet, k, &flame::place(nozzle(craft, k), angles[k]), world, clip, view.time));
        let count = 2;
        let engulfed = pair.map(|f| f.holds_the_eye(view.camera.near));
        match self.flames.add(pair.into_iter().take(count)) {
            Some(first) => (first..first + count as u32, engulfed),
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

/// What the canopy lets through, and how much it mirrors straight on.
fn glass(kind: JetKind) -> [f32; 4] {
    match kind {
        // Thick acrylic, a little smoky.
        JetKind::F22 => [0.82, 0.85, 0.84, 0.05],
        JetKind::Gunship | JetKind::Heron | JetKind::Ship => [0.84, 0.89, 0.87, 0.05],
        // Flat, thin and a little scratched.
        JetKind::Cub => [0.90, 0.93, 0.92, 0.05],
        // Clear, and scratched by ten thousand students.
        JetKind::Swift => [0.90, 0.92, 0.91, 0.045],
        _ => [0.80, 0.86, 0.84, 0.06],
    }
}

/// How muddy it is, 0..1. The Army lands in fields. The Navy hoses the salt off every night.
fn mud(jet: &JetFrame) -> f32 {
    if jet.kind == JetKind::Heron && jet.livery == guns_core::Livery::Army { 0.9 } else { 0.0 }
}

/// What the paint is made of: how much its shiny outer layer mirrors straight on, how rough that
/// layer is, and the share of metal flakes underneath. Last comes how golden the canopy's reflections are.
fn coat(kind: JetKind) -> [f32; 4] {
    match kind {
        // Flat paint, so that nothing glints.
        JetKind::F22 => [0.03, 0.50, 0.0, 0.0],
        JetKind::Gunship => [0.02, 0.68, 0.0, 0.0],
        JetKind::Heron => [0.03, 0.52, 0.0, 0.0],
        JetKind::Ship => [0.03, 0.46, 0.0, 0.0],
        // Gloss paint, polished by students.
        JetKind::Swift => [0.045, 0.16, 0.0, 0.0],
        // Painted cloth.
        JetKind::Cub => [0.04, 0.30, 0.0, 0.0],
        _ => [0.04, 0.36, 0.0, 0.0],
    }
}
