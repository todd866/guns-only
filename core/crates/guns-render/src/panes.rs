//! Several pictures on one display, each through its own camera, for people who share a screen.
//!
//! What does not depend on who is looking is there once: the land, the models, the grown clouds and the shadows. Each pane
//! has only what does: the targets it is drawn in, the clouds as they have settled in it, and what its eye is used to.
//! They are drawn one after another through the same buffers, each handed over before the next is prepared.

use guns_core::V3;

use crate::{Renderer, Scene, Targets, clouds, finish, finish_inputs, frame_groups};

/// Where on the display, in pixels: left, top, width and height.
pub type Rect = [u32; 4];

/// Everything of the renderer's that belongs to one pane.
pub(crate) struct Eye {
    targets: Targets,
    clouds: clouds::Settled,
    finish: finish::Developed,
    frame_groups: crate::FrameGroups,
    layer: usize,
}

#[derive(Default)]
pub(crate) struct Panes {
    pub(crate) at: Vec<Rect>,
    /// Those of every pane but the first, which is the renderer's own.
    others: Vec<Eye>,
}

/// The display cut into so many, for people side by side in the same order: on widescreen displays two cuts down the
/// middle (left and right), on portrait displays top and bottom; four as quarters, and three as four with one left over.
/// A line of the display is left dark between them.
pub fn cut((w, h): (u32, u32), many: usize) -> Vec<Rect> {
    let line = (h.min(w) / 270).max(2) & !1;
    let (half_w, half_h) = ((w - line) / 2, (h - line) / 2);
    let (right, below) = (w - half_w, h - half_h);
    match many {
        0 | 1 => vec![[0, 0, w, h]],
        2 if w >= h => vec![[0, 0, half_w, h], [right, 0, half_w, h]],
        2 => vec![[0, 0, w, half_h], [0, below, w, half_h]],
        _ => [[0, 0, half_w, half_h], [right, 0, half_w, half_h], [0, below, half_w, half_h], [right, below, half_w, half_h]].into_iter().take(many).collect(),
    }
}

// Changing between solo and shared views already replaces every target.
// Set the new scale before allocating either eye, never redraw the old layout.
fn replaces_targets(old: &[Rect], next: &[Rect]) -> bool {
    !next.is_empty() && old != next && (old.len() > 1 || next.len() > 1)
}

// Leave room for the 200 m ground-paint update radius and for the TV
// street furniture (420 m). Hysteresis avoids reallocations near the cut.
fn separate(a: V3, b: V3, active: bool) -> bool {
    let radius = if active { 180.0 } else { 360.0 };
    (a - b).length_sq() > radius * radius
}

impl Renderer {
    /// Change resolution and pane count together on a cut.
    pub fn rescale_for(&mut self, scale: f32, panes: &[Rect]) {
        if replaces_targets(&self.panes.at, panes) {
            self.gpu.quality.scale = scale;
            self.split(panes);
        } else {
            self.rescale(scale);
        }
    }

    /// Draw into these parts of the display from now on: see [`cut`]. One is the whole of it, as always. It makes new targets,
    /// so do it with a cut. A scaler outside this crate works for one picture only, and is not asked with more.
    pub fn split(&mut self, panes: &[Rect]) {
        if panes == self.panes.at || panes.is_empty() {
            return;
        }
        let [_, _, w, h] = panes[0];
        let whole = panes.len() == 1 && self.panes.at.len() < 2 && (w, h) == self.targets.display;
        if panes.len() != 2 { self.land.drop_other(); }
        self.panes = Panes { at: panes.to_vec(), others: Vec::new() };
        if whole {
            return;
        }
        self.remake((w, h));
        self.panes.others = panes[1..].iter().map(|[_, _, w, h]| self.another((*w, *h))).collect();
        self.cut();
    }

    pub fn panes(&self) -> &[Rect] {
        &self.panes.at
    }

    fn another(&self, display: (u32, u32)) -> Eye {
        let targets = Targets::new(&self.gpu, display, &self.uniforms, &self.contact);
        let clouds = self.clouds.another(&self.gpu, targets.scene);
        let finish = self.finish.another(&self.gpu, &finish_inputs(&self.uniforms, &targets, &None));
        let frame_groups = frame_groups(&self.gpu.device, &self.frame_layout, &self.uniforms, &self.smooth_clamp, &self.air, &self.clouds, clouds.layers(), &self.land.hills);
        Eye { targets, clouds, finish, frame_groups, layer: 0 }
    }

    /// Put another size of scene in every pane, or forget what each had settled.
    pub(crate) fn each_pane(&mut self, mut what: impl FnMut(&mut Renderer)) {
        for i in 0..self.panes.others.len() {
            self.change_eyes(i);
            what(self);
            self.change_eyes(i);
        }
    }

    fn change_eyes(&mut self, other: usize) {
        let mut eye = std::mem::take(&mut self.panes.others);
        let o = &mut eye[other];
        std::mem::swap(&mut self.targets, &mut o.targets);
        self.clouds.swap(&mut o.clouds);
        self.finish.swap(&mut o.finish);
        std::mem::swap(&mut self.frame_groups, &mut o.frame_groups);
        std::mem::swap(&mut self.layer, &mut o.layer);
        self.panes.others = eye;
    }

    /// Draw one scene in each pane. `show` is called before each, to put into the renderer what only that pane sees.
    pub fn draw_panes<'a>(&mut self, scenes: &[Scene<'a>], output: &wgpu::TextureView, mut show: impl FnMut(&mut Renderer, usize)) {
        // Keep the shared path for close racing. Far apart the midpoint can
        // be kilometres outside both players' sight, even on the same road.
        let pair = scenes.len() == 2 && self.panes.at.len() == 2;
        let apart = pair && separate(scenes[0].camera.eye, scenes[1].camera.eye, self.land.has_other());
        let mut foliage = None;
        let middle = scenes.iter().fold(V3::ZERO, |sum, s| sum + s.camera.eye) * (1.0 / scenes.len().max(1) as f64);
        self.land.about = (scenes.len() > 1).then_some(middle);
        #[cfg(not(target_arch = "wasm32"))]
        if scenes.len() > 1 { self.clouds.follow(&self.gpu, &scenes[0]); }
        for (i, scene) in scenes.iter().enumerate().take(self.panes.at.len()) {
            if i > 0 {
                self.change_eyes(i - 1);
            }
            show(self, i);
            // A local snow line can strip the leaves in just one view. Sharing
            // that woodland would then rebuild every tree twice per frame.
            let season = (self.land.season.autumn, self.land.season.winter > 0.5);
            let own = pair && i == 1 && (apart || foliage != Some(season));
            foliage = Some(season);
            if apart || own { self.land.about = Some(scene.camera.eye); }
            if own {
                self.land.swap_local(&self.gpu);
            } else if i == 1 {
                self.land.drop_other();
            }
            self.draw_view(scene, i == 0);
            let at = self.panes.at[i];
            self.finish_in(scene, output, Some((at, i == 0)));
            if own { self.land.swap_local(&self.gpu); }
            if i > 0 {
                self.change_eyes(i - 1);
            }
        }
        self.land.about = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_scenery_stays_shared_in_a_race_but_follows_a_distant_driver_or_pilot() {
        let road = guns_core::v3(-15357.,34.,-38692.);
        assert!(!separate(road, road + V3::FORWARD * 24., false));
        assert!(separate(road, guns_core::v3(3300.,76.,31800.), false));
        assert!(separate(road, road + V3::UP * 500., false));
        let between = road + V3::FORWARD * 250.;
        assert!(!separate(road, between, false));
        assert!(separate(road, between, true));
        assert!(!separate(road, road + V3::FORWARD * 120., true));
    }

    #[test]
    fn panes_fit_and_never_touch() {
        for size in [(1920, 1080), (3840, 2160), (2560, 1664), (1281, 721)] {
            let two = cut(size, 2);
            assert_eq!(two[0][0], 0);
            assert!(two[1][0] > two[0][2], "widescreen splits down the middle: {two:?}");
            assert_eq!((two[0][1], two[1][1], two[0][3], two[1][3]), (0, 0, size.1, size.1));
            for many in 1..=4 {
                let all = cut(size, many);
                assert_eq!(all.len(), many);
                for (i, [x, y, w, h]) in all.iter().enumerate() {
                    assert!(x + w <= size.0 && y + h <= size.1 && *w > 0 && *h > 0);
                    for [a, b, c, d] in &all[i + 1..] {
                        assert!(x + w < *a || a + c < *x || y + h < *b || b + d < *y, "{all:?}");
                    }
                }
            }
        }
        let portrait = cut((720, 1280), 2);
        assert!(portrait[1][1] > portrait[0][3], "portrait stacks top/bottom: {portrait:?}");
        assert_eq!((portrait[0][0], portrait[1][0], portrait[0][2], portrait[1][2]), (0, 0, 720, 720));
    }

    #[test]
    fn scale_change_reuses_the_split_rebuild_in_both_directions() {
        let solo = cut((3840,2160),1);
        let pair = cut((3840,2160),2);
        assert!(replaces_targets(&[],&pair));
        assert!(replaces_targets(&solo,&pair));
        assert!(replaces_targets(&pair,&solo));
        assert!(!replaces_targets(&pair,&pair));
        assert!(!replaces_targets(&pair,&[]));
        assert!(!replaces_targets(&[],&solo));
    }
}
