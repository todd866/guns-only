//! Shadow maps: one texture shared by the jet that matters most and its nearest neighbours.

use crate::gpu::{Gpu, Target};
use crate::jets::pipelines::SUN_MAP_FORMAT;
use crate::jets::sunview::SunView;

/// Corner and size of each map, as shares of the texture. The first is for the player's own jet or
/// cockpit. Every jet gets some map, however small, so that none turns brighter as it flies away.
const SLOTS: [[f32; 4]; 6] = {
    const T: f32 = 1.0 / 3.0;
    [
        [0.0, 0.0, 2.0 * T, 1.0],
        [2.0 * T, 0.0, T, 0.5],
        [2.0 * T, 0.5, 0.5 * T, 0.25],
        [2.5 * T, 0.5, 0.5 * T, 0.25],
        [2.0 * T, 0.75, 0.5 * T, 0.25],
        [2.5 * T, 0.75, 0.5 * T, 0.25],
    ]
};

pub struct SunMap {
    target: Target,
    size: (u32, u32),
}

impl SunMap {
    pub fn new(gpu: &Gpu) -> SunMap {
        let side = if gpu.quality.detail > 0 { 2048 } else { 1024 };
        let size = (side * 3 / 2, side);
        SunMap { target: gpu.target("jet shadow maps", size, SUN_MAP_FORMAT, 1), size }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.target.view
    }

    /// Where map number `slot` lies, or nowhere when they have run out.
    pub fn rect(slot: usize) -> [f32; 4] {
        SLOTS.get(slot).copied().unwrap_or_default()
    }

    /// How far to lift a surface off itself before asking whether it is in shadow: enough to clear
    /// the neighbouring texels of a map of this view.
    pub fn lift(&self, slot: usize, view: &SunView) -> f32 {
        let [_, _, w, h] = SunMap::rect(slot);
        let texel = |half: f64, share: f32, side: u32| 2.0 * half / (share * side as f32).max(1.0) as f64;
        (1.5 * texel(view.half.0, w, self.size.0).max(texel(view.half.1, h, self.size.1))) as f32
    }

    /// Begin drawing all the maps.
    pub fn pass<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jet shadows"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.target.view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }

    /// Point the pass at one map.
    pub fn aim(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        let [x, y, w, h] = SunMap::rect(slot);
        let (sx, sy) = (self.size.0 as f32, self.size.1 as f32);
        pass.set_viewport(x * sx, y * sy, w * sx, h * sy, 0.0, 1.0);
    }
}
