//! The sheet of little pictures that far jets are drawn into before they go on the screen.
//! `seen.rs` explains why, and does the arithmetic.

use crate::bindings::{group, picture, sampler};
use crate::gpu::{DEPTH_CLEAR, DEPTH_FORMAT, Gpu, HDR_FORMAT, Target};
use crate::jets::seen::{SPAN, Small, TILE};
use crate::table::Table;

const ACROSS: u32 = 4;
const DOWN: u32 = 2;
/// Jets that can be drawn this way at once. More than this are drawn straight into the scene.
pub const TILES: u32 = ACROSS * DOWN;

/// Keep in step with `Small` in shaders/small.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct SmallUniforms {
    corner: [f32; 4],
    look: [f32; 4],
}

pub struct Sheet {
    /// Multisampled light, or the light itself when there is only one sample.
    light: Target,
    resolved: Option<Target>,
    depth: Target,
    cards: Table<SmallUniforms>,
    group: wgpu::BindGroup,
}

impl Sheet {
    pub fn new(gpu: &Gpu, layout: &wgpu::BindGroupLayout, smooth: &wgpu::Sampler) -> Sheet {
        let size = (ACROSS * TILE, DOWN * TILE);
        let samples = gpu.quality.samples;
        let light = gpu.target("far jets", size, HDR_FORMAT, samples);
        let resolved = (samples > 1).then(|| gpu.target("far jets, resolved", size, HDR_FORMAT, 1));
        let depth = gpu.target("far jets depth", size, DEPTH_FORMAT, samples);
        let cards = Table::new(gpu, "far jets", TILES as usize);
        let sheet = &resolved.as_ref().unwrap_or(&light).view;
        let group = group(gpu, "far jets", layout, &[cards.buffer.as_entire_binding(), picture(sheet), sampler(smooth)]);
        Sheet { light, resolved, depth, cards, group }
    }

    pub fn clear(&mut self) {
        self.cards.clear();
    }

    /// Give a jet the next little picture. `depth` is what it has in the scene's depth buffer.
    pub fn add(&mut self, small: &Small, depth: f64, magnification: f64) -> Option<u32> {
        let (x, y) = corner(self.cards.len());
        // Enlarging spreads the same light over more of the screen.
        let strength = 1.0 / (small.grown * small.grown);
        let card = SmallUniforms {
            corner: [small.corner.0 as f32, small.corner.1 as f32, x as f32, y as f32],
            look: [depth as f32, strength as f32, (small.soft * magnification) as f32, SPAN as f32],
        };
        self.cards.add([card].into_iter())
    }

    pub fn send(&self, gpu: &Gpu) {
        self.cards.send(gpu);
    }

    /// Begin drawing the little pictures. The empty parts are clear, so that alpha ends up as the
    /// share of each pixel that the jet covers.
    pub fn pass<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        let store = if self.resolved.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("far jets"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.light.view,
                resolve_target: self.resolved.as_ref().map(|r| &r.view),
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth.view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(DEPTH_CLEAR), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }

    /// Point the pass at one little picture.
    pub fn aim(&self, pass: &mut wgpu::RenderPass<'_>, tile: u32) {
        let (x, y) = corner(tile);
        pass.set_viewport(x as f32, y as f32, TILE as f32, TILE as f32, 0.0, 1.0);
    }

    /// Put them all on the screen.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        if self.cards.len() > 0 {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &self.group, &[]);
            pass.draw(0..4, 0..self.cards.len());
        }
    }
}

fn corner(tile: u32) -> (u32, u32) {
    ((tile % ACROSS) * TILE, (tile / ACROSS) * TILE)
}
