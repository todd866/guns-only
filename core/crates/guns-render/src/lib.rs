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
pub mod darkroom;
pub mod film;
mod finish;
pub mod gpu;
pub mod head;
pub mod jets;
pub mod land;
mod lettering;
pub mod life;
pub mod overlay;
pub mod panes;
pub mod sea;
mod table;
pub mod trails;
mod upload;
mod upscale;
pub mod weather;
mod wiring;

pub use darkroom::Darkroom;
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
}

impl Targets {
    fn new(gpu: &Gpu, display: (u32, u32)) -> Targets {
        let q = gpu.quality;
        let scaled = |n: u32| ((n as f32 * q.scale).round() as u32).max(1);
        let scene = (scaled(display.0), scaled(display.1));
        Targets {
            display,
            scene,
            light: gpu.target("light", scene, HDR_FORMAT, q.samples),
            resolved: (q.samples > 1).then(|| gpu.target("resolved", scene, HDR_FORMAT, 1)),
            depth: gpu.target("depth", scene, DEPTH_FORMAT, q.samples),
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
    uniforms: wgpu::Buffer,
    air: Atmosphere,
    clouds: Clouds,
    smooth_clamp: wgpu::Sampler,
    frame_layout: wgpu::BindGroupLayout,
    /// Group 0, once for each of the two cloud layers that take turns.
    frame_groups: [wgpu::BindGroup; 2],
    /// Which of them the latest scene was drawn with.
    layer: usize,
    sky: InAir<wgpu::RenderPipeline>,
    /// The air has once been thick, so what draws in it is there: see [`InAir`].
    been_thick: bool,
    windscreen: wgpu::RenderPipeline,
    finish: Finish,
    targets: Targets,
    pub land: Land,
    pub sea: sea::Sea,
    pub jets: Jets,
    pub trails: Trails,
    pub life: Life,
    upscaling: Option<Upscaling>,
    panes: panes::Panes,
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
        let targets = Targets::new(&gpu, display);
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
        let finish = Finish::new(&gpu, format, &frame_layout, &finish_inputs(&uniforms, &targets, &upscaling));
        Renderer { gpu, uniforms, air, clouds, smooth_clamp, frame_layout, frame_groups, layer: 0, sky, been_thick: false, windscreen, finish, targets, land, sea, jets, trails, life, upscaling, panes: panes::Panes::default() }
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
        self.targets = Targets::new(&self.gpu, display);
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
        self.each_pane(|r| r.clouds.cut());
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
        // One of these is not drawn, and need not be made.
        if self.sea.level.is_some() { self.sea.suit(gpu, frame, &self.jets.ground.layout, thick) } else { self.land.suit(gpu, thick) }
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
        self.suit(scene);
        let t = &self.targets;
        let mut u = scene.camera.uniforms(&scene.light, t.scene, scene.time, scene.exposure);
        (u.plume, u.plume_look) = self.jets.plume(scene, t.scene.0 as f64 / t.scene.1.max(1) as f64);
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
        }
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        if self.sea.level.is_none() {
            self.land.wash.clear();
            self.land.wash.extend_from_slice(self.life.wash());
            self.land.blown = land::Blown::under(&scene.frame.player);
            self.land.prepare(&self.gpu, &mut encoder, &scene.camera, &scene.light, t.scene);
        }
        self.sea.prepare(&self.gpu, &scene.camera, scene.frame, scene.time);
        self.air.prepare(&self.gpu, &mut encoder, &u, &scene.weather);
        let layer = self.clouds.prepare(&self.gpu, &mut encoder, &u, scene);
        self.layer = layer;
        // The clouds settle by themselves, so only what comes after them is shifted.
        if let Some(up) = &mut self.upscaling {
            up.prepare(&self.gpu, &mut u, scene);
        }
        self.gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        self.trails.prepare(&self.gpu, scene.camera.eye);
        self.jets.prepare(&self.gpu, scene, t.scene, u.view_proj);
        self.life.prepare(&self.gpu, scene, t.scene.0 as f64 / t.scene.1.max(1) as f64);
        self.clouds.draw(&mut encoder, &self.frame_groups[1 - layer], layer);
        self.jets.before_scene(&mut encoder, &self.frame_groups[layer]);
        {
            let store = if t.resolved.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
            let kept = if self.upscaling.is_some() { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard };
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
            pass.set_bind_group(0, &self.frame_groups[layer], &[]);
            // Solid things go here, nearest first; the sky fills whatever they leave.
            self.jets.draw_solid(&mut pass);
            self.life.draw_solid(&mut pass);
            if self.sea.level.is_none() {
                self.land.draw_solid(&mut pass, &self.jets.ground.group);
            }
            self.sea.draw(&mut pass, &self.jets.ground.group);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            // Things that let light through, once all that can show through them is there.
            if self.sea.level.is_none() {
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
            up.draw(&mut encoder, &self.frame_groups[layer], &self.jets, &self.life, &t.depth.view);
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
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("finish") });
        self.finish.run(&self.gpu, &mut encoder, &self.frame_groups[self.layer], &scene.frame.pilot, scene.time, output, at);
        self.gpu.queue.submit([encoder.finish()]);
    }
}

fn sky(gpu: &Gpu, frame: &wgpu::BindGroupLayout, thick: bool) -> wgpu::RenderPipeline {
    let module = gpu.shader_in(thick, "sky", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/sky.wgsl")]);
    wiring::full_screen(&gpu.device, "sky", &module, "fs", &[frame], &[HDR_FORMAT], Some((behind_everything(), gpu.quality.samples)))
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
) -> [wgpu::BindGroup; 2] {
    layers.map(|[light, reach]| {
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
    })
}

fn finish_inputs<'a>(frame: &'a wgpu::Buffer, targets: &'a Targets, upscaling: &'a Option<Upscaling>) -> finish::Inputs<'a> {
    let (scene, scene_size) = match upscaling {
        Some(up) => (up.enlarged(), targets.display),
        None => (targets.seen(), targets.scene),
    };
    finish::Inputs { frame, scene, scene_size, display_size: targets.display }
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
