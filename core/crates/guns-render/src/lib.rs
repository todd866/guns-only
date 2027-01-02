//! One renderer for every platform. It draws straight through Metal on Apple devices and WebGPU in
//! a browser. A shell hands it a surface; tools hand it a texture.
//!
//! Order of work each frame: passes prepare their buffers, the scene is drawn in light units at
//! the scene resolution, and `finish` turns light into display colour at full size.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // nothing here feeds back into the simulation

pub mod atmosphere;
mod bindings;
pub mod camera;
pub mod cloud_field;
pub mod clouds;
mod contact;
pub mod darkroom;
pub mod film;
mod finish;
pub mod gpu;
#[cfg(not(target_arch = "wasm32"))]
pub mod hall;
#[cfg(not(target_arch = "wasm32"))]
pub mod space;
#[cfg(not(target_arch = "wasm32"))]
pub mod space_lod;
#[cfg(not(target_arch = "wasm32"))]
pub mod space_mesh;
#[cfg(not(target_arch = "wasm32"))]
pub mod space_props;
#[cfg(not(target_arch = "wasm32"))]
pub mod space_ship;
#[cfg(not(target_arch = "wasm32"))]
pub mod space_sky;
pub mod head;
pub mod jets;
pub mod land;
mod lettering;
pub mod typeface;
pub mod life;
pub mod overlay;
pub mod alpine;
pub mod panes;
pub mod sea;
mod table;
pub mod trails;
mod upload;
mod upscale;
pub mod weather;
mod wiring;

pub use darkroom::Darkroom;
pub use finish::{THERMAL_SPOTS, ThermalSpot};
pub use cloud_field::{CloudField, Grid};
pub use camera::{Camera, FrameUniforms, Light};
pub use gpu::{Gpu, GpuError, Quality, Target};
pub use guns_life;
pub use guns_world;
pub use guns_models::{self as models, affine};
pub use overlay::{Overlay, OverlayPass};
pub use trails::{TrailPoint, Trails};
pub use upscale::Upscale;
pub use weather::{TimeOfDay, Weather};
pub use wgpu;

use guns_core::{Frame, JetKind, V3};

use atmosphere::Atmosphere;
use clouds::Clouds;
use finish::Finish;
use jets::Jets;
use land::{Hills, Land};
use life::Life;
use upscale::Upscaling;
use wiring::{Slot, seen};
use gpu::{DEPTH_CLEAR, DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT, InAir};

/// Prepend these to a shader, in this order.
pub const FRAME_WGSL: &str = include_str!("shaders/frame.wgsl");
pub const LIGHT_WGSL: &str =
    concat!(include_str!("shaders/air.wgsl"), include_str!("shaders/cloud_field.wgsl"), include_str!("shaders/hills.wgsl"), include_str!("shaders/light.wgsl"));
/// What load on the pilot does to sight. Stands alone.
pub const EYES_WGSL: &str = include_str!("shaders/eyes.wgsl");

/// Bends the picture behind the player's nozzles. For the pass that reads the finished scene.
pub const SHIMMER_WGSL: &str = include_str!("shaders/shimmer.wgsl");

/// Where the camera sits, which decides what to draw of the player's own jet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seat {
    /// In the cockpit: draw the cockpit, and of the jet around it only what the pilot can see.
    Cockpit,
    /// Pilot eye with an unobstructed view and screen-space instruments.
    Hud,
    /// Outside: draw the whole jet.
    #[default]
    Outside,
}

/// Everything that decides one picture.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub camera: Camera,
    pub seat: Seat,
    pub light: Light,
    /// The cumulus appear once [`Renderer::give_clouds`] has been handed the field for this weather.
    pub weather: Weather,
    /// Seconds, for motion that belongs to the picture only.
    pub time: f64,
    /// Brighter or darker than the eye would settle by itself. 1 leaves it alone.
    pub exposure: f32,
    /// The world as the simulation left it, already blended to the moment of this picture.
    pub frame: &'a Frame,
}

struct Targets {
    display: (u32, u32),
    scene: (u32, u32),
    /// Multisampled light, or the light itself when there is only one sample.
    light: Target,
    resolved: Option<Target>,
    depth: Target,
    shade: Option<contact::Shade>,
}

impl Targets {
    fn new(gpu: &Gpu, display: (u32, u32), frame: &wgpu::Buffer, contact: &Option<contact::Contact>) -> Targets {
        let q = gpu.quality;
        let scene = q.scene_size(display);
        let read = contact.is_some() && q.samples > 1;
        let depth = if read { gpu.target_read("depth", scene, DEPTH_FORMAT, q.samples) } else { gpu.target("depth", scene, DEPTH_FORMAT, q.samples) };
        Targets {
            display,
            scene,
            light: gpu.target("light", scene, HDR_FORMAT, q.samples),
            resolved: (q.samples > 1).then(|| gpu.target("resolved", scene, HDR_FORMAT, 1)),
            shade: contact.as_ref().map(|c| c.shade(gpu, frame, scene, &depth.view)),
            depth,
        }
    }

    fn for_upscaling(&self) -> upscale::Inputs<'_> {
        upscale::Inputs { light: self.seen(), depth: &self.depth.view, scene: self.scene, display: self.display }
    }

    /// Scene light with one sample per pixel, ready for the finish.
    fn seen(&self) -> &wgpu::TextureView {
        &self.resolved.as_ref().unwrap_or(&self.light).view
    }
}

pub struct Renderer {
    pub gpu: Gpu,
    pub alpine: alpine::Pass,
    uniforms: wgpu::Buffer,
    air: Atmosphere,
    clouds: Clouds,
    smooth_clamp: wgpu::Sampler,
    frame_layout: wgpu::BindGroupLayout,
    /// Group 0, once for each of the two cloud layers that take turns.
    frame_groups: FrameGroups,
    /// Which of them the latest scene was drawn with.
    layer: usize,
    sky: InAir<wgpu::RenderPipeline>,
    /// The air has once been thick, so what draws in it is there: see [`InAir`].
    been_thick: bool,
    windscreen: wgpu::RenderPipeline,
    finish: Finish,
    contact: Option<contact::Contact>,
    targets: Targets,
    pub land: Land,
    pub sea: sea::Sea,
    pub jets: Jets,
    pub trails: Trails,
    pub life: Life,
    /// The hangar for the game on foot, drawn simply: only where there is no page to fill first.
    #[cfg(not(target_arch = "wasm32"))]
    pub hall: hall::Hall,
    /// Open space: one asteroid rock and a moored ship, drawn apart from the jet's sky.
    #[cfg(not(target_arch = "wasm32"))]
    pub space: space::Space,
    upscaling: Option<Upscaling>,
    panes: panes::Panes,
    thermal: bool,
    smoke_blind: f32,
    thermal_spots: Vec<ThermalSpot>,
}

impl Renderer {
    /// `format` is what the caller's surface or texture stores.
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, display: (u32, u32)) -> Renderer {
        let device = &gpu.device;
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let air = Atmosphere::new(&gpu, &uniforms);
        let smooth_clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let frame_layout = wiring::layout(
            device,
            "frame",
            wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
            &[
                Slot::Uniform,
                Slot::Uniform,
                Slot::Uniform,
                Slot::Sampler,
                Slot::Sampler,
                Slot::Uniform,
                Slot::Flat,
                Slot::Flat,
                Slot::Solid,
                Slot::Solid,
                Slot::Flat,
                Slot::Flat,
                Slot::Flat,
                Slot::Flat,
            ],
        );
        let contact = contact::Contact::new(&gpu);
        let targets = Targets::new(&gpu, display, &uniforms, &contact);
        let jets = Jets::new(&gpu, &frame_layout);
        let land = Land::new(&gpu, &frame_layout, &jets.ground.layout);
        let sea = sea::Sea::new(&gpu, &frame_layout, &jets.ground.layout);
        let trails = Trails::new(&gpu, &frame_layout);
        let clouds = Clouds::new(&gpu, &uniforms, &air.uniforms, &frame_layout, targets.scene);
        let frame_groups = frame_groups(device, &frame_layout, &uniforms, &smooth_clamp, &air, &clouds, clouds.layers(), &land.hills);
        let sky = InAir::open(|thick| sky(&gpu, &frame_layout, thick));
        let windscreen = wiring::full_screen_over(
            device,
            "cold windscreen",
            &gpu.shader("windscreen", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/windscreen.wgsl")]),
            "fs",
            &[&frame_layout],
            &[HDR_FORMAT],
            Some((behind_everything(), gpu.quality.samples)),
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let upscaling = gpu.quality.upscaler.then(|| Upscaling::new(&gpu, &frame_layout, targets.for_upscaling()));
        let mut life = Life::new(&gpu, &frame_layout);
        if let Some(up) = &upscaling {
            life.follow(&gpu, &frame_layout, &up.before);
        }
        let finish = Finish::new(&gpu, format, &frame_layout, &finish_inputs(&uniforms, &targets, &upscaling), &jets);
        #[cfg(not(target_arch = "wasm32"))]
        let hall = hall::Hall::new(&gpu, format);
        #[cfg(not(target_arch = "wasm32"))]
        let space = space::Space::new(&gpu, format);
        Renderer { alpine: alpine::Pass::new(format), gpu, uniforms, air, clouds, smooth_clamp, frame_layout, frame_groups, layer: 0, sky, been_thick: false, windscreen, finish, contact, targets, land, sea, jets, trails, life, upscaling, panes: panes::Panes::default(), thermal: false, smoke_blind: 0.0, thermal_spots: Vec::with_capacity(THERMAL_SPOTS), #[cfg(not(target_arch = "wasm32"))] hall, #[cfg(not(target_arch = "wasm32"))] space }
    }

    /// Configure the last-pass heat camera and ordinary-view smoke blinding for the next finished frame.
    /// `spots` holds fire/coal/drone emitters in camera-relative metres; warm living bodies (people,
    /// animals, vehicles) from [`Life`] are added automatically when `active` is true.
    pub fn set_thermal(&mut self, active: bool, smoke_blind: f32, spots: &[ThermalSpot]) {
        self.thermal = active;
        self.smoke_blind = smoke_blind;
        self.thermal_spots.clear();
        self.thermal_spots.extend_from_slice(&spots[..spots.len().min(THERMAL_SPOTS)]);
    }

    /// Size the scene is drawn at, before it is enlarged.
    pub fn scene_size(&self) -> (u32, u32) {
        self.targets.scene
    }

    pub fn resize(&mut self, display: (u32, u32)) {
        if self.panes.at.len() < 2 && display != self.targets.display {
            self.remake(display);
        }
    }

    /// Draw the scene at another share of the display's size, to keep up the frame rate.
    pub fn rescale(&mut self, scale: f32) {
        self.gpu.quality.scale = scale;
        self.remake(self.targets.display);
        self.each_pane(|r| r.remake(r.targets.display));
    }

    fn remake(&mut self, display: (u32, u32)) {
        self.targets = Targets::new(&self.gpu, display, &self.uniforms, &self.contact);
        self.clouds.resize(&self.gpu, self.targets.scene);
        self.frame_groups =
            frame_groups(&self.gpu.device, &self.frame_layout, &self.uniforms, &self.smooth_clamp, &self.air, &self.clouds, self.clouds.layers(), &self.land.hills);
        if let Some(up) = &mut self.upscaling {
            up.resize(&self.gpu, self.targets.for_upscaling());
        }
        self.finish.resize(&self.gpu, &finish_inputs(&self.uniforms, &self.targets, &self.upscaling));
    }

    /// Say that the next picture is a cut: another camera, or another flight. Nothing carried over from
    /// the last one is used in it. Long gaps and long jumps are noticed without being told.
    pub fn cut(&mut self) {
        self.clouds.cut();
        self.finish.cut();
        self.each_pane(|r| {
            r.clouds.cut();
            r.finish.cut();
        });
        if let Some(up) = &mut self.upscaling {
            up.cut();
        }
    }

    /// Whether this scene needs what has not been made yet, which takes a moment. [`Renderer::draw_scene`] makes it in
    /// any case; a caller that asks first can do that where nobody waits for the next picture.
    pub fn must_make_ready(&self, scene: &Scene<'_>) -> bool {
        self.in_thick_air(scene) && !self.been_thick
    }

    fn in_thick_air(&self, scene: &Scene<'_>) -> bool {
        scene.weather.blanket.is_some() || (self.sea.level.is_none() && scene.frame.player.surfaces.rotors.snow_deep > 0.0)
    }

    /// Draw from now on with what this scene's air calls for: see [`InAir`].
    fn suit(&mut self, scene: &Scene<'_>) {
        let thick = self.in_thick_air(scene);
        let (gpu, frame) = (&self.gpu, &self.frame_layout);
        self.been_thick |= thick;
        self.sky.suit(thick, |thick| sky(gpu, frame, thick));
        self.clouds.suit(gpu, frame, thick);
        self.jets.suit(gpu, frame, thick);
        self.finish.suit_deck(gpu,frame,&self.jets,thick);
        // One of these is not drawn, and need not be made.
        if self.sea.level.is_some() { self.sea.suit(gpu, frame, &self.jets.ground.layout, thick) } else { self.land.suit(gpu, thick) }
    }

    /// Prepare the loaded weather before the first visible frame. A change
    /// of sunlight still goes through the normal lighting update.
    pub fn prime_clouds(&mut self, weather: &Weather, sun: guns_core::V3) {
        self.clouds.prime(&self.gpu, weather, sun);
    }

    /// Whether this layout has fully faded in for a deterministic capture.
    pub fn clouds_ready(&self, weather: &Weather) -> bool {
        self.clouds.ready(weather)
    }

    /// How finely this machine wants its clouds grown.
    pub fn cloud_grid(&self) -> Grid {
        Grid::of(self.gpu.quality)
    }

    /// Hand over a field grown with [`CloudField::grow`], on another thread if there is one. Until the
    /// field matches the scene's weather the sky has no cumulus, and drawing never waits for it.
    pub fn give_clouds(&mut self, field: &CloudField) {
        self.clouds.take(&self.gpu, field);
    }

    /// Draw one picture into `output`, which must have the display size and format given earlier.
    /// A scaler outside this crate has no chance to run: see [`Renderer::draw_scene`].
    pub fn draw(&mut self, scene: &Scene<'_>, output: &wgpu::TextureView) {
        self.draw_scene(scene);
        self.enlarge_plainly();
        self.finish(scene, output);
    }

    /// Do a scaler's work without one, by stretching the scene. Nothing to do unless one is expected.
    pub fn enlarge_plainly(&self) {
        if let Some(up) = &self.upscaling {
            let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("enlarge") });
            up.enlarge_plainly(&mut encoder);
            self.gpu.queue.submit([encoder.finish()]);
        }
    }

    /// Draw everything but the last steps. With [`Quality::upscaler`] this returns what the scaler
    /// needs. Run it, then call [`Renderer::finish`].
    pub fn draw_scene(&mut self, scene: &Scene<'_>) -> Option<Upscale<'_>> {
        self.draw_view(scene, true)
    }

    fn draw_view(&mut self, scene: &Scene<'_>, first_view: bool) -> Option<Upscale<'_>> {
        self.suit(scene);
        #[cfg(not(target_arch = "wasm32"))]
        if self.land.about.is_none() { self.clouds.follow(&self.gpu, scene); }
        let t = &self.targets;
        let mut u = scene.camera.uniforms(&scene.light, t.scene, scene.time, scene.exposure);
        u.shift[3]=f32::from(self.life.cutaway);
        u.road[0] = self.life.road_water;
        (u.plume, u.plume_look) = self.jets.plume(scene, t.scene.0 as f64 / t.scene.1.max(1) as f64);
        if u.plume_look[2] <= 0.0 && self.gpu.quality.detail > 0 {
            (u.plume, u.plume_look) = self.life.fire_shimmer(scene, t.scene.0 as f64 / t.scene.1.max(1) as f64);
        }
        u.fires = self.life.fire_glows(scene.camera.eye, self.gpu.quality.detail);
        u.hearths = life::blaze::hearth::hearths(&u.fires, u.sun[3], u.sun[1]);
        if self.sea.level.is_none() {
            let (season, at) = (&self.land.season, scene.frame.player.pos);
            let ground = self.land.ground().map_or(at.y - 2.0, |g| g.height(at.x, at.z));
            let [x, y, z] = (V3 { y: ground, ..at } - scene.camera.eye).to_f32();
            let r = &scene.frame.player.surfaces.rotors;
            u.snow = [x + r.snow_at[0], y, z + r.snow_at[1], r.snow * season.winter];
            u.white = [season.white, season.frost, season.winter, r.snow_in];
            u.shift[2] = r.snow_deep;
            let q = scene.frame.player.att;
            u.craft = [q.x, q.y, q.z, q.w].map(|n| n as f32);
            if scene.light.sun.y < 0.16 && self.land.ground().is_some_and(|g| *g.map()==guns_world::maps::ALASKA) {
                let dusk = ((0.16-scene.light.sun.y)/0.14).min(1.) as f32;
                let feet = guns_world::base::strip_masts();
                if (feet[2]-scene.camera.eye).length_sq() < 1600.*1600. {
                    u.floods = feet.map(|at| {
                        let [x,y,z] = (at+V3::UP*24.3-scene.camera.eye).to_f32();
                        [x,y,z,dusk]
                    });
                }
            }
            let night = scene.light.sun.y < 0.09;
            // Keep the same moonlight and eye adaptation after boarding on the apron.
            if scene.frame.player.kind == guns_core::JetKind::Gunship { u.road[1] = f32::from(night); }
            // A flyover shares the driver's night sky even when both cars
            // are parked. Only occupied cars supply beams in road_lights.
            if let Some(lamps) = self.life.road_lights
                && (night || u.road[0] > 0.001 || lamps.iter().flatten().any(|lamp| lamp.3 || lamp.2[3] > 0.01)) {
                use guns_core::math::smoothstep;
                u.road[1] = f32::from(night);
                let running = 0.08*(1.-smoothstep(scene.light.sun.y,-0.025,0.09));
                for (i, lamp) in lamps.iter().enumerate() {
                    let Some((origin, turn, stops, plough)) = lamp else { continue };
                    let delta = *origin - scene.camera.eye;
                    // The beams fade out by 104 m. Skip distant companions.
                    if delta.length_sq() > 160. * 160. { continue; }
                    u.headlights[i][..3].copy_from_slice(&delta.to_f32());
                    u.headlights[i][3] = if *plough { 2. } else { f32::from(night) };
                    if stops[0] > 0. {
                        u.stops[i] = *stops;
                        u.stops[i][3] = (smoothstep(f64::from(stops[3]),0.01,0.18)+running) as f32;
                    }
                    u.lamp_turns[i] = [turn.x,turn.y,turn.z,turn.w].map(|n| n as f32);
                }
            }
        }
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        if self.sea.level.is_none() {
            self.land.panels.clone_from(&scene.frame.fallen_fences);
            self.land.tyres = self.life.tyres(scene.camera.eye);
            self.land.wash.clear();
            self.land.wash.extend_from_slice(self.life.wash());
            self.land.blown = land::Blown::under(&scene.frame.player);
            self.land.prepare(&self.gpu, &mut encoder, &scene.camera, &scene.light, t.scene);
        }
        // Each eye has its own cloud bindings and can be inactive during
        // publication. Refresh it on first use, including after a solo cut.
        if self.frame_groups.generation != self.land.hills.generation {
            self.frame_groups = frame_groups(&self.gpu.device, &self.frame_layout, &self.uniforms, &self.smooth_clamp,
                &self.air, &self.clouds, self.clouds.layers(), &self.land.hills);
        }
        self.sea.prepare(&self.gpu, &scene.camera, scene.frame, scene.time);
        self.air.prepare(&self.gpu, &mut encoder, &u, &scene.weather);
        let layer = self.clouds.prepare(&self.gpu, &mut encoder, &u, scene, first_view);
        self.layer = layer;
        // The clouds settle by themselves, so only what comes after them is shifted.
        if let Some(up) = &mut self.upscaling {
            up.prepare(&self.gpu, &mut u, scene);
        }
        self.gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        self.trails.prepare(&self.gpu, scene.camera.eye);
        self.life.parked.clear();
        if self.sea.level.is_none() {
            self.life.parked.extend_from_slice(&self.land.parked);
        }
        let use_traffic = self.jets.has_traffic() && self.sea.level.is_none();
        self.life.traffic_workshop = use_traffic;
        if use_traffic && !self.jets.is_traffic_override() {
            self.jets.clear_traffic();
            self.life.collect_traffic(self.land.season.winter, self.jets.traffic_poses_mut());
        }
        self.jets.prepare(&self.gpu, scene, t.scene, t.display.1, u.view_proj, self.land.variation());
        self.life.reflect(&self.gpu, self.sea.level.is_none().then_some(&self.land), scene.camera.eye);
        self.life.prepare(&self.gpu, scene, t.scene.0 as f64 / t.scene.1.max(1) as f64);
        self.clouds.draw(&mut encoder, &self.frame_groups.layers[1 - layer], layer);
        self.jets.before_scene(&mut encoder, &self.frame_groups.layers[layer]);
        self.finish.prepare_deck(&self.gpu,&self.jets,self.panes.at.len());
        {
            let store = if t.resolved.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
            let kept = if self.upscaling.is_some() || t.shade.is_some() { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.light.view,
                    resolve_target: t.resolved.as_ref().map(|r| &r.view),
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth.view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(DEPTH_CLEAR), store: kept }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_groups.layers[layer], &[]);
            // Solid things go here, nearest first; the sky fills whatever they leave.
            // Keep the coaming in the meter and the glow threshold. The sun
            // behind the panel cannot light up the pilot's whole view.
            self.jets.draw_solid(&mut pass, self.finish.draws_deck());
            self.life.draw_solid(&mut pass);
            if !self.life.cutaway && self.sea.level.is_none() {
                self.land.draw_solid(&mut pass, &self.jets.ground.group);
            }
            if !self.life.cutaway { self.sea.draw(&mut pass, &self.jets.ground.group); }
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            // Things that let light through, once all that can show through them is there.
            if !self.life.cutaway && self.sea.level.is_none() {
                self.land.draw_clear(&mut pass, &self.jets.ground.group);
            }
            self.life.draw_clear(&mut pass);
            self.trails.draw(&mut pass);
            self.jets.draw_clear(&mut pass);
            let cold = u.white[1] > 0.0 || u.snow[3] > 0.0;
            if cold && scene.seat == Seat::Cockpit && scene.frame.player.kind == JetKind::Heron {
                pass.set_pipeline(&self.windscreen);
                pass.draw(0..3, 0..1);
            }
        }
        if let Some(up) = &mut self.upscaling {
            up.draw(&mut encoder, &self.frame_groups.layers[layer], &self.jets, &self.life, &t.depth.view);
        }
        if let (Some(contact), Some(shade)) = (&self.contact, &t.shade) {
            contact.draw(&mut encoder, shade);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.upscaling.as_ref().map(|up| up.ready(&self.gpu, &t.light.texture, &t.depth.texture))
    }

    /// Turn the scene, enlarged or not, into display colour in `output`.
    pub fn finish(&mut self, scene: &Scene<'_>, output: &wgpu::TextureView) {
        self.finish_in(scene, output, None);
    }

    /// The same in one part of it, and whether that is the first.
    fn finish_in(&mut self, scene: &Scene<'_>, output: &wgpu::TextureView, at: Option<(panes::Rect, bool)>) {
        let mut spots = self.thermal_spots.clone();
        if self.thermal {
            self.life.warm_spots(scene.camera.eye, &mut spots);
            // Keep fire/coal spots first, then nearest warm living/mechanical bodies up to THERMAL_SPOTS.
            if spots.len() > THERMAL_SPOTS {
                spots.sort_by(|a, b| {
                    let fire_cmp = b.info[1].total_cmp(&a.info[1]);
                    if fire_cmp != std::cmp::Ordering::Equal {
                        return fire_cmp;
                    }
                    let da = a.at[0] * a.at[0] + a.at[1] * a.at[1] + a.at[2] * a.at[2];
                    let db = b.at[0] * b.at[0] + b.at[1] * b.at[1] + b.at[2] * b.at[2];
                    da.total_cmp(&db)
                });
                spots.truncate(THERMAL_SPOTS);
            }
        }
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("finish") });
        self.finish.run(&self.gpu, &mut encoder, (&self.frame_groups.layers[self.layer],&self.jets), scene, output, at, self.thermal, self.smoke_blind, &spots);
        self.gpu.queue.submit([encoder.finish()]);
    }
}

fn sky(gpu: &Gpu, frame: &wgpu::BindGroupLayout, thick: bool) -> wgpu::RenderPipeline {
    let module = gpu.shader_in(thick, "sky", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/sky.wgsl")]);
    wiring::full_screen(&gpu.device, "sky", &module, "fs", &[frame], &[HDR_FORMAT], Some((behind_everything(), gpu.quality.samples)))
}

struct FrameGroups {
    generation: u64,
    layers: [wgpu::BindGroup; 2],
}

/// Group 0: what light.wgsl needs, with either of the two cloud layers.
#[allow(clippy::too_many_arguments)]
fn frame_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &wgpu::Buffer,
    smooth_clamp: &wgpu::Sampler,
    air: &Atmosphere,
    clouds: &Clouds,
    layers: [[&wgpu::TextureView; 2]; 2],
    hills: &Hills,
) -> FrameGroups {
    let layers = layers.map(|[light, reach]| {
        let resources = [
            uniforms.as_entire_binding(),
            air.uniforms.as_entire_binding(),
            clouds.uniforms.as_entire_binding(),
            wgpu::BindingResource::Sampler(smooth_clamp),
            wgpu::BindingResource::Sampler(&clouds.tiled),
            air.ambient.as_entire_binding(),
            seen(&air.transmittance),
            seen(&air.sky_view),
            seen(&air.volume),
            seen(&clouds.shade),
            seen(light),
            seen(reach),
            seen(&hills.near_view),
            seen(&hills.far_view),
        ];
        wiring::group(device, "frame", layout, &resources)
    });
    FrameGroups { generation: hills.generation, layers }
}

fn finish_inputs<'a>(frame: &'a wgpu::Buffer, targets: &'a Targets, upscaling: &'a Option<Upscaling>) -> finish::Inputs<'a> {
    let (scene, scene_size) = match upscaling {
        Some(up) => (up.enlarged(), targets.display),
        None => (targets.seen(), targets.scene),
    };
    finish::Inputs { frame, scene, shade: targets.shade.as_ref().map(|s| s.view()), scene_size, display_size: targets.display }
}

/// Fills only what no solid thing has covered.
fn behind_everything() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(false),
        depth_compare: Some(DEPTH_COMPARE),
        stencil: Default::default(),
        bias: Default::default(),
    }
}
