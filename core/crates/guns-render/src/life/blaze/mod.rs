//! Everything there is to see of a fire: the burning building, flames, smoke, steam, sparks,
//! water streams, ice and icicles, and firelight.
mod flames;
pub(crate) mod hearth;
mod house;
mod ice;
mod smoke;
mod water;

use super::{Life, Shade};
use crate::{Gpu, Scene};
use guns_core::{Quat, V3, math};
use guns_life::fire::{Fire, Glow, House, Spray};

/// Counted geometry of the current fire frame (for budgets & cards).
#[derive(Clone, Copy, Debug, Default)]
pub struct FireStats {
    pub house_tris: usize,
    pub house_corners: usize,
    pub flame_tris: usize,
    pub flame_corners: usize,
    pub flame_steps: u32,
    pub flames: usize,
    pub smoke_puffs: usize,
    pub sparks: usize,
    pub smoke_tris: usize,
    pub smoke_corners: usize,
    pub water_drops: usize,
    pub water_tris: usize,
    pub water_corners: usize,
    pub ice_tris: usize,
    pub ice_corners: usize,
    pub lights: usize,
    pub calls: usize,
}

impl FireStats {
    pub fn total_tris(self) -> usize {
        self.house_tris + self.flame_tris + self.smoke_tris + self.water_tris + self.ice_tris
    }

    pub fn total_corners(self) -> usize {
        self.house_corners + self.flame_corners + self.smoke_corners + self.water_corners + self.ice_corners
    }
}

pub(super) struct BlazePass {
    house: house::HousePass,
    flames: flames::FlamesPass,
    smoke: smoke::SmokePass,
    water: water::WaterPass,
    ice: ice::IcePass,
    glows: Vec<Glow>,
    houses: Vec<(House, f32)>,
    wind: V3,
    detail: u32,
    far_400: bool,
    active: bool,
    draw_flames: bool,
    draw_smoke: bool,
}

impl BlazePass {
    pub(super) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, folds: &wgpu::BindGroupLayout) -> BlazePass {
        BlazePass {
            house: house::HousePass::new(gpu, frame),
            flames: flames::FlamesPass::new(gpu, frame, folds),
            smoke: smoke::SmokePass::new(gpu, frame, folds),
            water: water::WaterPass::new(gpu, frame, folds),
            ice: ice::IcePass::new(gpu, frame),
            glows: Vec::new(),
            houses: Vec::new(),
            wind: V3::ZERO,
            detail: gpu.quality.detail,
            far_400: false,
            active: false,
            draw_flames: true,
            draw_smoke: true,
        }
    }

    pub(super) fn clear(&mut self) {
        if self.active {
            self.house.clear();
            self.flames.clear();
            self.smoke.clear();
            self.water.clear();
            self.ice.clear();
            self.glows.clear();
            self.houses.clear();
            self.far_400 = false;
            self.active = false;
        }
    }

    pub(super) fn prepare(&mut self, gpu: &Gpu) {
        if !self.active { return; }
        self.house.upload(gpu);
        self.flames.upload(gpu);
        self.smoke.upload(gpu);
        self.water.upload(gpu);
        self.ice.upload(gpu);
    }

    pub(super) fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.active { return; }
        self.house.draw(pass);
    }

    pub(super) fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, folds: &wgpu::BindGroup) {
        if !self.active { return; }
        self.ice.draw(pass);
        if self.draw_smoke {
            self.smoke.draw_column(pass, folds);
            self.smoke.draw_puffs(pass, folds);
        }
        if self.draw_flames {
            self.flames.draw(pass, folds);
        }
        self.water.draw(pass, folds);
        if self.draw_smoke {
            self.smoke.draw_sparks(pass);
        }
    }

    /// Sun-cast ground shadows for burning houses, using Life's existing shade pass with soft
    /// rounded penumbras and contact occlusion tucked inside the wall footprint so no hard square
    /// ever shows around the building on snow.
    pub(super) fn shadows(&self, eye: V3, out: &mut Vec<Shade>) {
        if !self.active { return; }
        for &(h, lost) in &self.houses {
            let rel = h.at - eye;
            if rel.length_sq() > 400.0 * 400.0 { continue; }
            let q = Quat::from_heading_pitch_bank(h.heading, 0.0, 0.0);
            let [x, y, z] = rel.to_f32();
            let hh = (h.eaves() * 0.54) as f32;
            let thick = (0.62 * (1.0 - 0.55 * lost)).clamp(0.18, 0.62);
            let coach = (0.625 + 0.375 * (1.0 - 0.55 * lost)).clamp(0.68, 1.0);
            out.push(Shade {
                at: [x, y, z, 1.0],
                turn: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
                blocks: [
                    [h.width as f32 * 0.48, hh, h.length as f32 * 0.48, hh, 0.0, thick, 0.0, coach],
                    [0.0; 8],
                ],
            });
        }
    }

    pub(super) fn stats(&self) -> FireStats {
        if !self.active { return FireStats::default(); }
        let house_tris = self.house.triangles();
        let flame_tris = self.flames.triangles();
        let (smoke_puffs, sparks, smoke_tris, smoke_calls) = self.smoke.counts();
        let (water_drops, water_tris, water_calls) = self.water.counts();
        let (ice_tris, ice_calls) = self.ice.counts();
        let light_limit = if self.far_400 { 1 } else if self.detail == 0 { 2 } else { 4 };
        FireStats {
            house_tris,
            house_corners: self.house.corners(),
            flame_tris,
            flame_corners: self.flames.corners(),
            flame_steps: flames::steps(self.detail),
            flames: self.flames.count(),
            smoke_puffs,
            sparks,
            smoke_tris,
            smoke_corners: self.smoke.corners(),
            water_drops,
            water_tris,
            water_corners: self.water.corners(),
            ice_tris,
            ice_corners: self.ice.corners(),
            lights: self.glows.len().min(light_limit),
            calls: usize::from(house_tris > 0) + usize::from(flame_tris > 0) + smoke_calls + water_calls + ice_calls,
        }
    }
}

impl Life {
    /// Enable or disable flames / smoke layers independently (used by tools to measure pixel coverage).
    pub fn set_fire_layers(&mut self, flames: bool, smoke: bool) {
        self.blaze.draw_flames = flames;
        self.blaze.draw_smoke = smoke;
    }

    /// Everything there is to see of one fire. `ground` is a height, `eye` whoever looks.
    pub fn show_fire(&mut self, fire: &Fire, spray: &Spray, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        self.blaze.active = true;
        self.blaze.wind = fire.air.wind.flat();
        self.blaze.glows = fire.glows(4);
        self.blaze.far_400 = self.blaze.glows.iter().all(|g| (g.at - eye).length_sq() > 400.0 * 400.0)
            && fire.houses().iter().all(|h| (h.at - eye).length_sq() > 400.0 * 400.0);
        let lost = fire.lost() as f32;
        self.blaze.houses.clear();
        self.blaze.houses.extend(fire.houses().iter().map(|&h| (h, lost)));
        self.blaze.house.build(fire, eye, ground);
        self.blaze.flames.build(fire, eye, ground);
        self.blaze.smoke.build(fire, spray, eye, ground);
        self.blaze.water.build(fire, spray, eye);
        self.blaze.ice.build(fire, eye, ground);
    }

    pub fn fire_stats(&self) -> FireStats {
        self.blaze.stats()
    }

    /// Eye-relative fire glows packed for `FrameUniforms::fires`: 2 at TV/Phone quality, 4 at Mac/Ultra,
    /// and at most 1 beyond 400 m. Zero when no fire is active.
    pub(crate) fn fire_glows(&self, eye: V3, detail: u32) -> [[f32; 4]; 4] {
        if !self.blaze.active || self.blaze.glows.is_empty() {
            return [[0.0; 4]; 4];
        }
        let far = self.blaze.glows.iter().all(|g| (g.at - eye).length_sq() > 400.0 * 400.0);
        let limit = if far { 1 } else if detail == 0 { 2 } else { 4 };
        let mut out = [[0.0f32; 4]; 4];
        for (slot, g) in out.iter_mut().zip(self.blaze.glows.iter().take(limit)) {
            let rel = g.at + V3::UP * 1.4 - eye;
            let [x, y, z] = rel.to_f32();
            *slot = [x, y, z, g.power];
        }
        out
    }

    /// Heat shimmer rising over the hottest hearth (used at Mac/Ultra quality only, via `shimmer.wgsl`).
    pub(crate) fn fire_shimmer(&self, scene: &Scene<'_>, aspect: f64) -> ([f32; 4], [f32; 4]) {
        const NONE: ([f32; 4], [f32; 4]) = ([0.0; 4], [0.0; 4]);
        if !self.blaze.active { return NONE; }
        let Some(hot) = self.blaze.glows.first().filter(|g| g.power > 150.0) else { return NONE };
        let cam = &scene.camera;
        let away = |p: V3| (p - cam.eye).dot(cam.att.forward());
        let start = hot.at + V3::UP * 1.2;
        let near = away(start);
        if !(3.0..150.0).contains(&near) { return NONE; }
        let strong = ((hot.power / 4_000.0).powf(0.45) as f64).clamp(0.35, 1.0);
        let end = start + V3::UP * (5.5 + 4.5 * strong) + self.blaze.wind * 0.7;
        let (Some(a), Some(b)) = (cam.project(aspect, start), cam.project(aspect, end)) else { return NONE };
        let share = 1.0 / math::tan(cam.fov_y * 0.5);
        let half = |r: f64, p: V3| (r * share / away(p).max(2.0)) as f32;
        (
            [a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32],
            [half(2.2, start), half(3.4, end), (0.65 * strong) as f32, 0.0],
        )
    }
}
