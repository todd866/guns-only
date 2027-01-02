//! From scene light to the display: exposure, the glow around bright things, the pilot's eyesight,
//! the film response, and enlarging when the scene is drawn smaller than the display.

use crate::film;
use crate::gpu::{Gpu, HDR_FORMAT, Target};
use crate::panes::Rect;
use crate::wiring::{self, Slot, seen};
use crate::{EYES_WGSL, FRAME_WGSL, LIGHT_WGSL, SHIMMER_WGSL, Scene};

mod deck;
pub(crate) const RESPONSE_WGSL: &str = include_str!("shaders/response.wgsl");
pub(crate) const DISPLAY_WGSL: &str = include_str!("shaders/display.wgsl");
/// Holds square roots of display light between the two last passes. Ten bits, so stretching and
/// sharpening do not show steps in the sky.
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// Sizes of glow, each half the last, starting at a quarter of the scene.
const GLOWS: usize = 6;
/// A gap longer than this is a cut, not a slow frame: exposure starts afresh.
const CUT: f64 = 0.5;

/// A change of time of day can happen with the game clock stopped.
/// Keep pupil adaptation through manoeuvres, clouds and gradual sunsets,
/// but meter a jump in sun height as a fresh picture in each pane.
fn interval(last: Option<(f64,f64)>, time: f64, sun_y: f64) -> f32 {
    let Some((then, height)) = last else { return -1.0 };
    let dt = time - then;
    if (0.0..CUT).contains(&dt) && (sun_y-height).abs() < 0.02 { dt as f32 } else { -1.0 }
}

const LOOK: usize = 0;
const SETTLE: usize = 1;
const PICK: usize = 2;
const SHRINK: usize = 3;
const SPREAD: usize = 4;

/// Maximum number of 3D thermal emitters passed to the last pass (fits inside WebGPU's 16 KB uniform guarantee).
pub const THERMAL_SPOTS: usize = 128;

/// One heat emitter in camera-relative metres, read by `develop.wgsl` when heat view is active.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ThermalSpot {
    /// Camera-relative world xyz (metres) and effective radius w (metres).
    pub at: [f32; 4],
    /// x: thermal strength (0.35..0.65 people/animals/engines, 0.70..1.05 coals, 1.1..1.8 flames)
    /// y: 0.0 = warm body (people/animals/engines/drones), 1.0 = fire/coals (glows through smoke and roofs)
    /// z: vertical stretch factor (1.0 = sphere, >1.0 = standing figure/flame)
    /// w: reserved
    pub info: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct HeatUniforms {
    /// x: 1.0 when heat view is active, y: smoke blinding in ordinary view (0..0.92), z: spot count, w: time (s).
    mode: [f32; 4],
    spots: [ThermalSpot; THERMAL_SPOTS],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FinishUniforms {
    pilot: [f32; 4],
    since: f32,
    pad: f32,
    inverse_display: [f32; 2],
}

struct Dispatch {
    pipeline: usize,
    group: wgpu::BindGroup,
    groups: (u32, u32),
}

/// Everything that depends on the size of the picture.
struct Sized {
    display: (u32,u32),
    meter: wgpu::BindGroup,
    /// The glow, in order.
    dispatches: Vec<Dispatch>,
    develop: wgpu::BindGroup,
    /// The developed picture and the pass that stretches it, when the display is larger.
    enlarge: Option<(Target, wgpu::BindGroup)>,
}

/// What one eye is used to: each pane of a shared display has its own.
pub struct Developed {
    meter: wgpu::Buffer,
    sized: Sized,
    last: Option<(f64, f64)>,
}

/// Everything that does not.
struct Fixed {
    uniforms: wgpu::Buffer,
    heat: wgpu::Buffer,
    film: wgpu::TextureView,
    /// Stands in for the shade of things close together, where none is worked out.
    open: wgpu::TextureView,
    sampler: wgpu::Sampler,
    meter_layout: wgpu::BindGroupLayout,
    bloom_layout: wgpu::BindGroupLayout,
    develop_layout: wgpu::BindGroupLayout,
    enlarge_layout: wgpu::BindGroupLayout,
}

pub struct Finish {
    fixed: Fixed,
    /// Numbered by the constants LOOK to SPREAD.
    compute: [wgpu::ComputePipeline; 5],
    plain: LastPass,
    /// The same with the heat camera in it, made when somebody first looks through one.
    hot: Option<LastPass>,
    format: wgpu::TextureFormat,
    enlarge: wgpu::RenderPipeline,
    seen: Developed,
    deck: Option<deck::Deck>,
}

/// The last pass: to a picture that is enlarged afterwards, and straight to the display.
struct LastPass {
    keep: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
}

/// Every dot goes through this one, so what only the heat camera needs is left out of it where there is none: a branch that
/// is never taken still costs every dot the room its numbers take.
fn last_pass(gpu: &Gpu, layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, hot: bool) -> LastPass {
    let (label, switch) = if hot { ("develop heat", HOT) } else { ("develop", COLD) };
    let module = gpu.shader(label, &last_source(switch));
    let screen = |label, entry, format| wiring::full_screen(&gpu.device, label, &module, entry, &[layout], &[format], None);
    LastPass { keep: screen(label, "keep", PICTURE_FORMAT), show: screen("develop to display", "show", format) }
}

const HOT: &str = "const HEAT_VIEW = true;\n";
const COLD: &str = "const HEAT_VIEW = false;\n";

fn last_source(switch: &str) -> [&str; 7] {
    [FRAME_WGSL, SHIMMER_WGSL, EYES_WGSL, DISPLAY_WGSL, RESPONSE_WGSL, switch, include_str!("shaders/develop.wgsl")]
}

/// What the finish reads from the rest of the renderer.
pub struct Inputs<'a> {
    pub frame: &'a wgpu::Buffer,
    pub scene: &'a wgpu::TextureView,
    /// How open each spot is to the sky: see contact.rs.
    pub shade: Option<&'a wgpu::TextureView>,
    pub scene_size: (u32, u32),
    pub display_size: (u32, u32),
}

impl Finish {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, frame_layout: &wgpu::BindGroupLayout, inputs: &Inputs<'_>, jets: &crate::Jets) -> Finish {
        let device = &gpu.device;
        let uniform = wgpu::BufferUsages::UNIFORM;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let uniforms = buffer("finish", size_of::<FinishUniforms>() as u64, uniform | wgpu::BufferUsages::COPY_DST);
        let heat = buffer("heat", size_of::<HeatUniforms>() as u64, uniform | wgpu::BufferUsages::COPY_DST);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("finish"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let compute = wgpu::ShaderStages::COMPUTE;
        let fragment = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let meter_layout = wiring::layout(
            device,
            "meter",
            compute,
            &[Slot::Flat, Slot::Uniform, Slot::Storage],
        );
        let bloom_layout = wiring::layout(
            device,
            "bloom",
            compute,
            &[Slot::Sampler, Slot::Flat, Slot::Flat, Slot::WriteFlat(HDR_FORMAT), Slot::Uniform],
        );
        let develop_layout = wiring::layout(
            device,
            "develop",
            fragment,
            &[Slot::Uniform, Slot::Sampler, Slot::Flat, Slot::Flat, Slot::Solid, Slot::Uniform, Slot::Uniform, Slot::Flat, Slot::Uniform],
        );
        let enlarge_layout = wiring::layout(device, "enlarge", fragment, &[Slot::Uniform, Slot::Sampler, Slot::Flat]);

        let metering = gpu.shader("meter", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/eye.wgsl"), include_str!("shaders/meter.wgsl")]);
        let blooming = gpu.shader("bloom", &[include_str!("shaders/bloom.wgsl")]);
        let resolve = if gpu.quality.detail >= 2 { "const SUPERSAMPLE = true;\n" } else { "const SUPERSAMPLE = false;\n" };
        let enlarge = gpu.shader("enlarge", &[FRAME_WGSL, DISPLAY_WGSL, resolve, include_str!("shaders/enlarge.wgsl")]);
        let pipelines = [
            wiring::compute(device, "look", &metering, "look", &[frame_layout, &meter_layout]),
            wiring::compute(device, "settle", &metering, "settle", &[frame_layout, &meter_layout]),
            wiring::compute(device, "pick", &blooming, "pick", &[&bloom_layout]),
            wiring::compute(device, "shrink", &blooming, "shrink", &[&bloom_layout]),
            wiring::compute(device, "spread", &blooming, "spread", &[&bloom_layout]),
        ];
        let screen = |label, module, entry, layout, format| wiring::full_screen(device, label, module, entry, &[layout], &[format], None);
        let plain = last_pass(gpu, &develop_layout, format, false);
        let deck = deck::Deck::new(gpu,format,frame_layout,jets,&develop_layout,&enlarge_layout,&enlarge);
        let enlarge = screen("enlarge", &enlarge, "fs", &enlarge_layout, format);

        let fixed = Fixed { uniforms, heat, film: film_cube(gpu), open: open_everywhere(gpu), sampler, meter_layout, bloom_layout, develop_layout, enlarge_layout };
        let seen = fixed.developed(gpu, inputs);
        Finish { fixed, compute: pipelines, plain, hot: None, format, enlarge, seen, deck }
    }

    pub fn resize(&mut self, gpu: &Gpu, inputs: &Inputs<'_>) {
        if let Some(deck) = &mut self.deck { deck.resize(inputs.display_size); }
        self.seen.sized = self.fixed.sized(gpu, inputs, &self.seen.meter);
    }
    pub fn another(&self, gpu: &Gpu, inputs: &Inputs<'_>) -> Developed {
        self.fixed.developed(gpu, inputs)
    }
    pub fn cut(&mut self) {
        self.seen.last = None;
    }
    pub fn swap(&mut self, other: &mut Developed) {
        std::mem::swap(&mut self.seen, other);
    }

    /// `frame_group` is group 0 as the scene was drawn with it. `at` is the part of the output to fill, and whether it is the
    /// first, for which the rest is made dark.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (frame_group,jets): (&wgpu::BindGroup,&crate::Jets),
        scene: &Scene<'_>,
        output: &wgpu::TextureView,
        at: Option<(Rect, bool)>,
        thermal: bool,
        smoke_blind: f32,
        spots: &[ThermalSpot],
    ) {
        let (time, sun_y) = (scene.time, scene.light.sun.y);
        let since = interval(self.seen.last.replace((time,sun_y)),time,sun_y);
        let pilot = &scene.frame.pilot;
        let uniforms = FinishUniforms {
            pilot: [pilot.grey, pilot.tunnel, pilot.red, pilot.awake],
            since,
            pad: 0.0,
            inverse_display: [1.0/self.seen.sized.display.0.max(1) as f32, 1.0/self.seen.sized.display.1.max(1) as f32],
        };
        gpu.queue.write_buffer(&self.fixed.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let count = if thermal { spots.len().min(THERMAL_SPOTS) } else { 0 };
        let mut heat = HeatUniforms {
            mode: [if thermal { 1.0 } else { 0.0 }, if thermal { 0.0 } else { smoke_blind.clamp(0.0, 0.94) }, count as f32, time as f32],
            spots: [ThermalSpot::default(); THERMAL_SPOTS],
        };
        if count > 0 {
            heat.spots[..count].copy_from_slice(&spots[..count]);
        }
        gpu.queue.write_buffer(&self.fixed.heat, 0, bytemuck::bytes_of(&heat));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("meter and glow"), ..Default::default() });
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &self.seen.sized.meter, &[]);
            for (pipeline, groups) in [(LOOK, (5, 3)), (SETTLE, (1, 1))] {
                pass.set_pipeline(&self.compute[pipeline]);
                pass.dispatch_workgroups(groups.0, groups.1, 1);
            }
            for d in &self.seen.sized.dispatches {
                pass.set_pipeline(&self.compute[d.pipeline]);
                pass.set_bind_group(0, &d.group, &[]);
                pass.dispatch_workgroups(d.groups.0, d.groups.1, 1);
            }
        }
        if thermal && self.hot.is_none() {
            self.hot = Some(last_pass(gpu, &self.fixed.develop_layout, self.format, true));
        }
        let pass = self.hot.as_ref().filter(|_| thermal).unwrap_or(&self.plain);
        match &self.seen.sized.enlarge {
            None => wiring::cover_part(encoder, "develop", &pass.show, &[&self.seen.sized.develop], &[output], at),
            Some((picture, group)) => {
                wiring::cover(encoder, "develop", &pass.keep, &[&self.seen.sized.develop], &[&picture.view]);
                if let Some(deck) = self.deck.as_ref().filter(|d| d.active) {
                    deck.draw(encoder,frame_group,jets,&self.seen.sized.develop,group,output);
                } else {
                    wiring::cover_part(encoder, "enlarge", &self.enlarge, &[group], &[output], at);
                }
            }
        }
    }
}

impl Fixed {
    fn developed(&self, gpu: &Gpu, inputs: &Inputs<'_>) -> Developed {
        let meter = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("meter"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Developed { sized: self.sized(gpu, inputs, &meter), meter, last: None }
    }

    fn sized(&self, gpu: &Gpu, inputs: &Inputs<'_>, meter_buffer: &wgpu::Buffer) -> Sized {
        let device = &gpu.device;
        let sampler = || wgpu::BindingResource::Sampler(&self.sampler);
        let glow_size = |i: usize| ((inputs.scene_size.0 >> (i + 2)).max(1), (inputs.scene_size.1 >> (i + 2)).max(1));
        let glow = |label, i| gpu.canvas(label, glow_size(i), HDR_FORMAT).view;
        let shrunk: Vec<_> = (0..GLOWS).map(|i| glow("glow shrunk", i)).collect();
        let spread: Vec<_> = (0..GLOWS - 1).map(|i| glow("glow spread", i)).collect();

        let meter = wiring::group(
            device,
            "meter",
            &self.meter_layout,
            &[seen(inputs.scene), self.uniforms.as_entire_binding(), meter_buffer.as_entire_binding()],
        );
        let mut dispatches = Vec::new();
        let mut bloom = |pipeline, fine: &wgpu::TextureView, coarse: &wgpu::TextureView, out: &wgpu::TextureView, i| {
            let group = wiring::group(
                device,
                "bloom",
                &self.bloom_layout,
                &[sampler(), seen(fine), seen(coarse), seen(out), meter_buffer.as_entire_binding()],
            );
            let (w, h) = glow_size(i);
            dispatches.push(Dispatch { pipeline, group, groups: (w.div_ceil(8), h.div_ceil(8)) });
        };
        bloom(PICK, inputs.scene, inputs.scene, &shrunk[0], 0);
        for i in 1..GLOWS {
            bloom(SHRINK, &shrunk[i - 1], &shrunk[i - 1], &shrunk[i], i);
        }
        for i in (0..GLOWS - 1).rev() {
            let coarse = if i == GLOWS - 2 { &shrunk[i + 1] } else { &spread[i + 1] };
            bloom(SPREAD, &shrunk[i], coarse, &spread[i], i);
        }

        let develop = wiring::group(
            device,
            "develop",
            &self.develop_layout,
            &[
                inputs.frame.as_entire_binding(),
                sampler(),
                seen(inputs.scene),
                seen(&spread[0]),
                seen(&self.film),
                meter_buffer.as_entire_binding(),
                self.uniforms.as_entire_binding(),
                seen(inputs.shade.unwrap_or(&self.open)),
                self.heat.as_entire_binding(),
            ],
        );
        let enlarge = (inputs.scene_size != inputs.display_size).then(|| {
            let picture = gpu.target("picture", inputs.scene_size, PICTURE_FORMAT, 1);
            let group =
                wiring::group(device, "enlarge", &self.enlarge_layout, &[inputs.frame.as_entire_binding(), sampler(), seen(&picture.view)]);
            (picture, group)
        });
        Sized { display: inputs.display_size, meter, dispatches, develop, enlarge }
    }
}

/// One white pixel.
fn open_everywhere(gpu: &Gpu) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("open"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    gpu.queue.write_texture(texture.as_image_copy(), &[255], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1), rows_per_image: Some(1) }, size);
    texture.create_view(&Default::default())
}

fn film_cube(gpu: &Gpu) -> wgpu::TextureView {
    let n = film::SIZE;
    let size = wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("film"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    gpu.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&film::cube()),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 8), rows_per_image: Some(n) },
        size,
    );
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_the_hour_meters_the_new_light_even_with_the_clock_stopped() {
        let day = Some((10.0,0.65));
        let night = Some((10.0,-0.09));
        assert!(interval(None,10.0,0.65) < 0.0);
        assert!(interval(day,10.0,-0.09) < 0.0);
        assert!(interval(night,10.016,0.65) < 0.0);
        assert!(interval(day,10.5,0.65) < 0.0);
        assert!(interval(day,9.99,0.65) < 0.0);
        assert_eq!(interval(day,10.0,0.65),0.0);
        assert_eq!(interval(night,10.125,-0.095),0.125);
    }

    #[cfg(any(target_vendor = "apple", target_os = "linux"))]
    #[test]
    fn develop_shader_with_thermal_heat_validates() {
        use wgpu::naga::{front::wgsl, valid::{Capabilities, ValidationFlags, Validator}};
        for switch in [HOT, COLD] {
            let source = last_source(switch).concat();
            let module = wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            Validator::new(ValidationFlags::all(), Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            assert!(module.entry_points.iter().any(|e| e.name == "show"));
            assert!(module.entry_points.iter().any(|e| e.name == "keep"));
        }
    }
}
