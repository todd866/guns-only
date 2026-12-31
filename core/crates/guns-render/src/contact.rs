//! The shade that things close together keep from one another: under a car, along the foot of a wall, in among the boughs
//! of a tree, between the panels of a cockpit. It is worked out at half the size of the finished scene from its depth and
//! a small copy of that, smoothed, and taken off the scene's light in develop.wgsl.

use crate::gpu::{Gpu, Target};
use crate::wiring::{self, Slot, seen};
use crate::FRAME_WGSL;

/// How open each spot is, and how far off it is, so that the smoothing does not run across an edge.
const FOUND: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const SMOOTH: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

pub struct Contact {
    copy_layout: wgpu::BindGroupLayout,
    find_layout: wgpu::BindGroupLayout,
    smooth_layout: wgpu::BindGroupLayout,
    copy: wgpu::RenderPipeline,
    find: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
}

/// What belongs to one size of picture.
pub struct Shade {
    metres: Target,
    found: Target,
    smooth: Target,
    copy_group: wgpu::BindGroup,
    find_group: wgpu::BindGroup,
    smooth_group: wgpu::BindGroup,
}

impl Contact {
    /// Nothing for a machine that does without: see [`crate::Quality::contact`].
    pub fn new(gpu: &Gpu) -> Option<Contact> {
        if !gpu.quality.contact {
            return None;
        }
        let device = &gpu.device;
        let many = gpu.quality.samples > 1;
        let depth = depth_input(many);
        let fragment = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let copy_layout = wiring::layout(device, "contact depth", fragment, &[Slot::Uniform, Slot::Depth { many }]);
        let find_layout = wiring::layout(device, "contact", fragment, &[Slot::Uniform, Slot::Depth { many }, Slot::Unfiltered]);
        let smooth_layout = wiring::layout(device, "contact smooth", fragment, &[Slot::Uniform, Slot::Flat]);
        let spiral = spiral(gpu.quality.detail >= 2);
        let module = gpu.shader("contact", &[FRAME_WGSL, &depth, spiral, include_str!("shaders/contact.wgsl")]);
        let copy = wiring::full_screen(device, "contact depth", &module, "copy_depth", &[&copy_layout],
            &[wgpu::TextureFormat::R32Float], None);
        let find = wiring::full_screen(device, "contact", &module, "find", &[&find_layout], &[FOUND], None);
        let module = gpu.shader("contact smooth", &[FRAME_WGSL, include_str!("shaders/contact_smooth.wgsl")]);
        let smooth = wiring::full_screen(device, "contact smooth", &module, "smooth_out", &[&smooth_layout], &[SMOOTH], None);
        Some(Contact { copy_layout, copy, find_layout, smooth_layout, find, smooth })
    }

    /// `scene` is the size of the scene, and `depth` how far off everything in it is.
    pub fn shade(&self, gpu: &Gpu, frame: &wgpu::Buffer, scene: (u32, u32), depth: &wgpu::TextureView) -> Shade {
        let half = (scene.0.div_ceil(2), scene.1.div_ceil(2));
        let metres = gpu.target_read("contact depth", half, wgpu::TextureFormat::R32Float, 1);
        let found = gpu.target("contact", half, FOUND, 1);
        let smooth = gpu.target("contact smooth", half, SMOOTH, 1);
        let copy_group = wiring::group(&gpu.device, "contact depth", &self.copy_layout, &[frame.as_entire_binding(), seen(depth)]);
        let find_group = wiring::group(&gpu.device, "contact", &self.find_layout,
            &[frame.as_entire_binding(), seen(depth), seen(&metres.view)]);
        let smooth_group = wiring::group(&gpu.device, "contact smooth", &self.smooth_layout, &[frame.as_entire_binding(), seen(&found.view)]);
        Shade { metres, copy_group, found, smooth, find_group, smooth_group }
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, shade: &Shade) {
        wiring::cover(encoder, "contact depth", &self.copy, &[&shade.copy_group], &[&shade.metres.view]);
        wiring::cover(encoder, "contact", &self.find, &[&shade.find_group], &[&shade.found.view]);
        wiring::cover(encoder, "contact smooth", &self.smooth, &[&shade.smooth_group], &[&shade.smooth.view]);
    }
}

impl Shade {
    pub fn view(&self) -> &wgpu::TextureView {
        &self.smooth.view
    }
}

fn spiral(ultra: bool) -> &'static str {
    if ultra { "const TAPS = 34; const TURNS = 13.0;\n" }
    else { "const TAPS = 14; const TURNS = 5.0;\n" }
}

fn depth_input(many: bool) -> String {
    let kind = if many { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
    format!("@group(0) @binding(1) var scene_depth: {kind};\n")
}

#[cfg(all(test,any(target_vendor="apple",target_os="linux")))]
#[test]
fn depth_copy_and_contact_accept_both_scene_sample_counts() {
    use wgpu::naga::{front::wgsl,valid::{Capabilities,ValidationFlags,Validator}};
    for (many,ultra) in [(false,false),(true,false),(true,true)] {
        let source = [FRAME_WGSL,&depth_input(many),spiral(ultra),include_str!("shaders/contact.wgsl")].concat();
        let module = wgsl::parse_str(&source).unwrap_or_else(|e|panic!("{}",e.emit_to_string(&source)));
        Validator::new(ValidationFlags::all(),Capabilities::empty()).validate(&module)
            .unwrap_or_else(|e|panic!("{}",e.emit_to_string(&source)));
        for pass in ["copy_depth","find"] {
            assert!(module.entry_points.iter().any(|e|e.name==pass));
        }
    }
}
