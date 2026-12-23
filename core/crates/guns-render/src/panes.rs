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
    frame_groups: [wgpu::BindGroup; 2],
    layer: usize,
}

#[derive(Default)]
pub(crate) struct Panes {
    pub(crate) at: Vec<Rect>,
    /// Those of every pane but the first, which is the renderer's own.
    others: Vec<Eye>,
}

/// The display cut into so many, for people side by side in the same order: two as two wide halves, four as quarters, and
/// three as four with one left over. A line of the display is left dark between them.
pub fn cut((w, h): (u32, u32), many: usize) -> Vec<Rect> {
    let line = (h / 270).max(2) & !1;
    let (half_w, half_h) = ((w - line) / 2, (h - line) / 2);
    let (right, below) = (w - half_w, h - half_h);
    match many {
        0 | 1 => vec![[0, 0, w, h]],
        2 => vec![[0, 0, w, half_h], [0, below, w, half_h]],
        _ => [[0, 0, half_w, half_h], [right, 0, half_w, half_h], [0, below, half_w, half_h], [right, below, half_w, half_h]].into_iter().take(many).collect(),
    }
}

impl Renderer {
    /// Draw into these parts of the display from now on: see [`cut`]. One is the whole of it, as always. It makes new targets,
    /// so do it with a cut. A scaler outside this crate works for one picture only, and is not asked with more.
    pub fn split(&mut self, panes: &[Rect]) {
        if panes == self.panes.at || panes.is_empty() {
            return;
        }
        let [_, _, w, h] = panes[0];
        let whole = panes.len() == 1 && self.panes.at.len() < 2 && (w, h) == self.targets.display;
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
        let targets = Targets::new(&self.gpu, display);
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
        // The land tends its trees and paints its ground round one place, which has to serve them all.
        let middle = scenes.iter().fold(V3::ZERO, |sum, s| sum + s.camera.eye) * (1.0 / scenes.len().max(1) as f64);
        self.land.about = (scenes.len() > 1).then_some(middle);
        for (i, scene) in scenes.iter().enumerate().take(self.panes.at.len()) {
            if i > 0 {
                self.change_eyes(i - 1);
            }
            show(self, i);
            self.draw_scene(scene);
            let at = self.panes.at[i];
            self.finish_in(scene, output, Some((at, i == 0)));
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
    fn panes_fit_and_never_touch() {
        for size in [(1920, 1080), (3840, 2160), (2560, 1664), (1281, 721)] {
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
    }
}
