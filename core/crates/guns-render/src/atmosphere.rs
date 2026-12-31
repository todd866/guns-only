//! The air: tables of how it scatters and absorbs sunlight, after Hillaire, "A Scalable and
//! Production Ready Sky and Atmosphere Rendering Technique" (2020).
//!
//! Two small tables depend only on what the air is made of, and are computed when that changes. The
//! view of the sky, the air between the eye and everything it can see, and the light falling on
//! surfaces are computed every frame, because the eye climbs and dives.

use crate::gpu::{Gpu, HDR_FORMAT};
use crate::weather::Weather;
use crate::wiring::{self, Slot, seen};
use crate::{FRAME_WGSL, FrameUniforms};

pub const AIR_WGSL: &str = include_str!("shaders/air.wgsl");
const MARCH_WGSL: &str = include_str!("shaders/air_march.wgsl");

const TRANSMITTANCE: (u32, u32) = (256, 64);
const BOUNCES: (u32, u32) = (32, 32);
const SKY_VIEW: (u32, u32) = (192, 108);

/// Scattering by air molecules at sea level for red, green and blue, per kilometre.
const MOLECULES: [f32; 3] = [5.802e-3, 13.558e-3, 33.1e-3];
/// Kilometres over which molecules, then haze, thin out by a factor of e.
const MOLECULE_HEIGHT: f32 = 8.0;
const HAZE_HEIGHT: f32 = 1.2;
/// Haze scatters nearly all it catches, and mostly onward.
const HAZE_SCATTERED: f32 = 0.94;
const HAZE_FORWARD: f32 = 0.74;
/// Absorption per kilometre in the heart of the ozone layer. It keeps a twilight sky blue.
const OZONE: [f32; 3] = [0.650e-3, 1.881e-3, 0.085e-3];
/// Sunlight above the air, as the brightness of a white card facing it. It is a little warmer than
/// the white of a display.
const SUNLIGHT: [f32; 3] = [6.4, 5.95, 5.7];
const SUN_RADIUS: f32 = 0.00465;
/// Fields and woods, averaged.
const GROUND: [f32; 3] = [0.115, 0.13, 0.07];
/// Contrast at which a dark hill is lost against the sky, by the usual definition of visibility.
const LOST: f32 = 0.02;

/// Keep in step with `Air` in air.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct AirUniforms {
    sun: [f32; 4],
    molecules: [f32; 4],
    haze: [f32; 4],
    ozone: [f32; 4],
    loss: [f32; 4],
    ground: [f32; 4],
}

impl AirUniforms {
    fn new(weather: &Weather, eye_height: f64) -> AirUniforms {
        let lost = haze_loss(weather.visibility);
        // Most sight lines run between the eye and the ground.
        let h = (eye_height as f32 * 0.5e-3).clamp(0.2, 10.0);
        let at_eye = MOLECULES.map(|m| m * (-h / MOLECULE_HEIGHT).exp() + lost * (-h / HAZE_HEIGHT).exp());
        let v4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        AirUniforms {
            sun: v4(SUNLIGHT, SUN_RADIUS),
            molecules: v4(MOLECULES, 1.0 / MOLECULE_HEIGHT),
            haze: [lost * HAZE_SCATTERED, lost, 1.0 / HAZE_HEIGHT, HAZE_FORWARD],
            ozone: v4(OZONE, 0.0),
            loss: v4(at_eye.map(|c| c / at_eye[1]), 0.0),
            ground: v4(GROUND, weather.cumulus),
        }
    }
}

/// Light lost to haze per kilometre at sea level when dark hills vanish at `visibility` metres.
fn haze_loss(visibility: f32) -> f32 {
    (-LOST.ln() / (visibility * 1e-3) - MOLECULES[1]).max(0.0)
}

struct Pass {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    size: (u32, u32),
}

pub struct Atmosphere {
    pub uniforms: wgpu::Buffer,
    pub ambient: wgpu::Buffer,
    pub transmittance: wgpu::TextureView,
    pub sky_view: wgpu::TextureView,
    pub volume: wgpu::TextureView,
    group: wgpu::BindGroup,
    /// Computed when the air changes, in order.
    once: [Pass; 2],
    /// Computed every frame, in order.
    always: [Pass; 3],
    /// The weather the tables stand for.
    known: Option<f32>,
}

impl Atmosphere {
    pub fn new(gpu: &Gpu, frame: &wgpu::Buffer) -> Atmosphere {
        let device = &gpu.device;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let uniforms = buffer("air", size_of::<AirUniforms>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let ambient = buffer("ambient", 11 * 16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE);
        let table = |label, (w, h), slices: Option<u32>| table(device, label, w, h, slices);
        let transmittance = table("transmittance", TRANSMITTANCE, None);
        let bounces = table("bounces", BOUNCES, None);
        let sky_view = table("sky view", SKY_VIEW, None);
        let across = if gpu.quality.detail > 0 { 48 } else { 32 };
        let volume = table("air volume", (across, across), Some(across));

        let compute = wgpu::ShaderStages::COMPUTE;
        let shared = wiring::layout(device, "air", compute, &[Slot::Uniform, Slot::Uniform]);
        let group = wiring::group(device, "air", &shared, &[frame.as_entire_binding(), uniforms.as_entire_binding()]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("air"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sampler = || wgpu::BindingResource::Sampler(&sampler);
        let pass = |label, sources: &[&str], slots: &[Slot], resources: &[wgpu::BindingResource<'_>], size| {
            let module = gpu.shader(label, &[&[FRAME_WGSL, AIR_WGSL], sources].concat());
            let layout = wiring::layout(device, label, compute, slots);
            Pass {
                pipeline: wiring::compute(device, label, &module, "main", &[&shared, &layout]),
                group: wiring::group(device, label, &layout, resources),
                size,
            }
        };
        let flat = Slot::WriteFlat(HDR_FORMAT);
        let once = [
            pass("transmittance", &[include_str!("shaders/air_transmittance.wgsl")], &[flat], &[seen(&transmittance)], TRANSMITTANCE),
            pass(
                "bounces",
                &[include_str!("shaders/air_bounces.wgsl")],
                &[Slot::Sampler, Slot::Flat, flat],
                &[sampler(), seen(&transmittance), seen(&bounces)],
                BOUNCES,
            ),
        ];
        let always = [
            pass(
                "sky view",
                &[MARCH_WGSL, include_str!("shaders/air_sky_view.wgsl")],
                &[Slot::Sampler, Slot::Flat, Slot::Flat, flat],
                &[sampler(), seen(&transmittance), seen(&bounces), seen(&sky_view)],
                SKY_VIEW,
            ),
            pass(
                "air volume",
                &[MARCH_WGSL, include_str!("shaders/air_volume.wgsl")],
                &[Slot::Sampler, Slot::Flat, Slot::Flat, Slot::WriteSolid(HDR_FORMAT)],
                &[sampler(), seen(&transmittance), seen(&bounces), seen(&volume)],
                (across, across),
            ),
            pass(
                "ambient",
                &[include_str!("shaders/air_ambient.wgsl")],
                &[Slot::Sampler, Slot::Flat, Slot::Flat, Slot::Storage],
                &[sampler(), seen(&transmittance), seen(&sky_view), ambient.as_entire_binding()],
                (1, 1),
            ),
        ];
        Atmosphere { uniforms, ambient, transmittance, sky_view, volume, group, once, always, known: None }
    }

    /// Bring every table up to date for this frame.
    pub fn prepare(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, frame: &FrameUniforms, weather: &Weather) {
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&AirUniforms::new(weather, frame.eye[3] as f64)));
        // Only haze density affects the transmittance and bounce tables.
        // Measure accumulated change from the last bake, not the last frame.
        let loss = haze_loss(weather.visibility);
        let stale = self.known.is_none_or(|old| (loss-old).abs() > 0.002 * (old + MOLECULES[1]));
        if stale { self.known = Some(loss); }
        let once = if stale { &self.once[..] } else { &[] };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("air"), ..Default::default() });
        pass.set_bind_group(0, &self.group, &[]);
        for p in once.iter().chain(&self.always) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(1, &p.group, &[]);
            pass.dispatch_workgroups(p.size.0.div_ceil(8), p.size.1.div_ceil(8), 1);
        }
    }
}

fn table(device: &wgpu::Device, label: &str, width: u32, height: u32, slices: Option<u32>) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: slices.unwrap_or(1) },
        mip_level_count: 1,
        sample_count: 1,
        dimension: if slices.is_some() { wgpu::TextureDimension::D3 } else { wgpu::TextureDimension::D2 },
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haze_makes_up_the_visibility_asked_for() {
        for v in [30e3, 60e3, 120e3] {
            let per_km = haze_loss(v) + MOLECULES[1];
            assert!(((-per_km * v * 1e-3).exp() - LOST).abs() < 1e-4);
        }
        // Air with no haze at all still ends the view somewhere.
        assert_eq!(haze_loss(1e6), 0.0);
    }

    #[test]
    fn far_things_lose_blue_first() {
        let u = AirUniforms::new(&Weather::default(), 3000.0);
        assert!(u.loss[0] < 1.0 && u.loss[1] == 1.0 && u.loss[2] > 1.0);
    }
}
