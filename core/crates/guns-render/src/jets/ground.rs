//! Shadows of low jets on the ground, for whichever pass draws the ground.
//!
//! The sun is half a degree wide, so a shadow blurs as the jet climbs and is gone by about a
//! kilometre. An outline of each jet with ever smaller copies gives any amount of blur for a few
//! texture reads.

use crate::affine::Affine;
use crate::bindings::{PICTURE, SMOOTH, group, layout, picture, sampler};
use crate::gpu::Gpu;
use crate::jets::sunview::SunView;
use guns_core::{JetFrame, V3, math};
use wgpu::ShaderStages as Stages;

pub const JETS: usize = 4;
const SIDE: u32 = 512;
const LEVELS: u32 = 8;
pub const OUTLINE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Shadows start to fade at the first height, and jets above the second throw none. Metres.
const FADE: (f64, f64) = (500.0, 1200.0);

/// Shader source for `jet_shadow`, reading its data from bind group `number`. Set that group to
/// [`GroundShadows::group`], whose layout is [`GroundShadows::layout`].
pub fn ground_shadow_wgsl(number: u32) -> String {
    include_str!("../shaders/on_ground.wgsl").replace("GROUP)", &format!("{number})"))
}

/// Keep in step with `LowJet` in shaders/on_ground.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct LowJet {
    square: [[f32; 4]; 3],
    look: [f32; 4],
}

pub struct GroundShadows {
    pub layout: wgpu::BindGroupLayout,
    pub group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    outline: wgpu::TextureView,
    half: wgpu::ComputePipeline,
    halves: Vec<wgpu::BindGroup>,
    low: Vec<LowJet>,
}

/// Where a jet's shadow lands, if it throws one worth drawing. The ground is taken to be level,
/// which is near enough for deciding whose shadows matter most.
pub fn landing(jet: &JetFrame, sun: V3) -> Option<V3> {
    (jet.agl < FADE.1 && sun.y > 0.02).then(|| jet.pos - sun * (jet.agl / sun.y))
}

impl GroundShadows {
    pub fn new(gpu: &Gpu, smooth: &wgpu::Sampler) -> GroundShadows {
        let device = &gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jet outlines"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTLINE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let level = |n| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: n, mip_level_count: Some(1), ..Default::default() });
        let store = wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: OUTLINE_FORMAT,
            view_dimension: wgpu::TextureViewDimension::D2,
        };
        let half_layout = layout(gpu, "halve outlines", &[(Stages::COMPUTE, PICTURE), (Stages::COMPUTE, store)]);
        let half = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("halve outlines"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("halve outlines"),
                bind_group_layouts: &[Some(&half_layout)],
                immediate_size: 0,
            })),
            module: &gpu.shader("halve outlines", &[include_str!("../shaders/outline_half.wgsl")]),
            entry_point: Some("half"),
            compilation_options: Default::default(),
            cache: None,
        });
        let halves = (1..LEVELS).map(|n| group(gpu, "halve outlines", &half_layout, &[picture(&level(n - 1)), picture(&level(n))])).collect();
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("low jets"),
            size: (JETS * size_of::<LowJet>()) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let layout = layout(gpu, "jet shadows on the ground", &[(Stages::FRAGMENT, uniform), (Stages::FRAGMENT, PICTURE), (Stages::FRAGMENT, SMOOTH)]);
        let whole = texture.create_view(&Default::default());
        let group = group(gpu, "jet shadows on the ground", &layout, &[uniforms.as_entire_binding(), picture(&whole), sampler(smooth)]);
        GroundShadows { layout, group, uniforms, outline: level(0), half, halves, low: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.low.clear();
    }

    /// Give a jet a shadow if there is room. Returns its colour channel.
    pub fn add(&mut self, world: &Affine, view: &SunView, sun: V3, agl: f64) -> Option<u32> {
        if self.low.len() == JETS {
            return None;
        }
        let half = half_width(view);
        self.low.push(LowJet {
            square: onto_square(world, view, sun).rows(),
            look: [
                (SIDE as f64 / (2.0 * half)) as f32,
                (1.0 - math::smoothstep(agl, FADE.0, FADE.1)) as f32,
                (view.half.0 / half) as f32,
                (view.half.1 / half) as f32,
            ],
        });
        Some(self.low.len() as u32 - 1)
    }

    /// Draw into the same part of the outline that onto_square reads.
    pub fn aim(&self, pass: &mut wgpu::RenderPass<'_>, channel: u32) {
        let [_, _, x, y] = self.low[channel as usize].look;
        let side = SIDE as f32;
        pass.set_viewport((1.0 - x) * side * 0.5, (1.0 - y) * side * 0.5, x * side, y * side, 0.0, 1.0);
    }

    pub fn send(&self, gpu: &Gpu) {
        let mut all = [LowJet::default(); JETS];
        all[..self.low.len()].copy_from_slice(&self.low);
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&all));
    }

    pub fn pass<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jet outlines"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.outline,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        })
    }

    pub fn blur(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("halve outlines"), timestamp_writes: None });
        pass.set_pipeline(&self.half);
        for (n, group) in self.halves.iter().enumerate() {
            let side = SIDE >> (n + 1);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(side.div_ceil(8), side.div_ceil(8), 1);
        }
    }
}

/// A tight fit is good for the jet's own shadow map. The outline needs clear
/// ground around it for the coarsest filters, with the same scale on both axes.
/// Keep the outline in the middle 40%, leaving a clear texel on every edge
/// even at the last (4 by 4) level.
fn half_width(view: &SunView) -> f64 {
    2.5 * view.half.0.max(view.half.1)
}

/// From positions relative to the eye to the outline picture, 0..1 with y down, and in z how many
/// metres past the sunward face along the light. `world` takes the jet's body axes to positions relative to
/// the eye.
fn onto_square(world: &Affine, view: &SunView, sun: V3) -> Affine {
    let back = |axis: V3| V3 { x: axis.dot(world.x), y: axis.dot(world.y), z: axis.dot(world.z) };
    let half = half_width(view);
    let place = |r: V3| {
        let q = view.square.point(back(r - world.origin));
        V3 { x: q.x * 0.5 * view.half.0 / half + 0.5, y: 0.5 - q.y * 0.5 * view.half.1 / half, z: view.sunward + (world.origin - r).dot(sun) }
    };
    let origin = place(V3::ZERO);
    Affine { x: place(V3::RIGHT) - origin, y: place(V3::UP) - origin, z: place(V3::FORWARD) - origin, origin }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jets::sunview::fit;
    use guns_core::{Quat, v3};

    #[test]
    fn the_shadow_falls_where_sunlight_through_the_jet_would_land() {
        let att = Quat::from_heading_pitch_bank(0.4, 0.1, 0.6);
        let world = Affine::new(att, v3(5.0, 40.0, -12.0));
        let sun = V3::from_heading(2.0, 0.5);
        let view = fit(att.unrotate(sun), &[v3(0.0, 0.0, 10.0), v3(7.0, 0.0, -3.0), v3(-7.0, 0.0, -3.0), v3(0.0, 3.0, -8.0)], 0.0);
        let square = onto_square(&world, &view, sun);
        let nose = v3(0.0, 0.0, 10.0);
        let landed = world.point(nose) - sun * 80.0;
        let (q, expected) = (square.point(landed), view.square.point(nose));
        assert!((q.x - (expected.x * 0.5 * view.half.0 / half_width(&view) + 0.5)).abs() < 1e-9 && (q.y - (0.5 - expected.y * 0.5 * view.half.1 / half_width(&view))).abs() < 1e-9);
        assert!((q.z - view.sunward - 80.0 + (world.point(nose) - world.origin).dot(sun)).abs() < 1e-9);
    }

    #[test]
    fn the_tail_still_casts_a_shadow_just_before_touchdown() {
        let sun = V3::from_heading(math::PI, math::PI / 6.0);
        let tail = v3(0.0, 0.0, -8.5);
        let view = fit(sun, &[tail, v3(0.0, 0.0, 10.0)], 0.0);
        let square = onto_square(&Affine::IDENTITY, &view, sun);
        let runway = tail - sun * (2.0 / sun.y);
        assert!(square.point(runway).z > 0.0);
        assert!(square.point(tail + sun).z < 0.0);
    }

    #[test]
    fn equal_metres_use_equal_texels_even_under_a_low_sun() {
        let points = [v3(0.0, 0.0, 10.0), v3(7.0, 0.0, -3.0), v3(-7.0, 0.0, -3.0), v3(0.0, 3.0, -8.0)];
        for when in [crate::TimeOfDay::Morning, crate::TimeOfDay::Evening] {
            let sun = when.light().sun;
            let across = V3::UP.cross(sun).unit();
            let up = sun.cross(across);
            let view = fit(sun, &points, 0.0);
            let square = onto_square(&Affine::IDENTITY, &view, sun);
            let along = square.point(V3::ZERO);
            let pixel = 1.0 / (2.0 * half_width(&view));
            for axis in [across, up] {
                assert!(((square.point(axis) - along).length() - pixel).abs() < 1e-9);
            }
            for point in points {
                let q = square.point(point);
                assert!((0.25..0.75).contains(&q.x) && (0.25..0.75).contains(&q.y));
                for feet in [100, 500, 1500] {
                    let distance = f64::from(feet) * 0.3048 / sun.y;
                    let hit = square.point(point - sun * distance);
                    assert!((hit - q - V3::FORWARD * distance).length() < 1e-8);
                }
            }
        }
    }

    #[test]
    fn the_nearest_shadow_may_belong_to_the_further_jet() {
        let sun = V3::from_heading(0.0, 0.5);
        let low = |z: f64, agl: f64| JetFrame { pos: v3(0.0, agl, z), agl, ..Default::default() };
        let eye = v3(0.0, 100.0, 0.0);
        // The sun is to the north, so this one throws its shadow back under the eye.
        let away = |jet: &JetFrame| (landing(jet, sun).unwrap() - eye).length();
        assert!(away(&low(1100.0, 600.0)) < away(&low(-300.0, 500.0)));
        assert!(landing(&low(0.0, 1300.0), sun).is_none());
        assert!(landing(&low(0.0, 100.0), V3::from_heading(0.0, -0.1)).is_none());
    }

    #[test]
    fn the_group_number_goes_everywhere() {
        let source = ground_shadow_wgsl(2);
        assert!(source.matches("@group(2)").count() == 3 && !source.contains("GROUP"));
    }
}
