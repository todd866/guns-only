//! Minimal overlay for the firefighting drones.
//!
//! In heat view: no words at all, just one small cross in the middle.
//! In ordinary view: no battery numbers or bag counts (the drones themselves show those),
//! at most one small one-time control line at the foot when needed, and clean touch buttons on glass.

use super::{Flock, Focus};
use crate::glass::Glass;
use crate::hud::{SAFE, WHITE};
use crate::sheet;
use guns_core::Device;
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub struct View {
    pub glass: Option<Glass>,
    /// How much of the fire still burns, for the same small bar as at every fire.
    pub burning: f32,
}

/// Draw the drone overlay.
pub fn draw(o: &mut Overlay, flock: &Flock, view: &View) {
    let mid_x = 0.5 * o.width;
    let mid_y = 0.5 * HEIGHT;
    let k = view.glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75));

    // In heat view: NO words, one small crisp cross in the middle!
    if flock.thermal {
        let arm = 13.0 * k;
        let gap = 4.0 * k;
        let ink = [0.96, 0.97, 0.98, 0.88];
        let shadow = [0.02, 0.02, 0.03, 0.65];
        for (w, c) in [(4.0 * k, shadow), (2.0 * k, ink)] {
            o.line([mid_x - arm, mid_y], [mid_x - gap, mid_y], w, c);
            o.line([mid_x + gap, mid_y], [mid_x + arm, mid_y], w, c);
            o.line([mid_x, mid_y - arm], [mid_x, mid_y - gap], w, c);
            o.line([mid_x, mid_y + gap], [mid_x, mid_y + arm], w, c);
        }
        return;
    }

    // The small bar of what still burns, the same at every fire (see `blaze::journey`).
    let bar = 150.0 * k;
    crate::blaze::journey::draw_bar(o, [mid_x - 0.5 * bar + 15.0 * k, 40.0 * k], bar, k, view.burning);

    // Subtle aiming cross when in nose camera or spraying with the hose.
    if flock.nose_cam || flock.focus == Focus::Hose {
        let r = 10.0 * k;
        let ink = [0.96, 0.97, 0.98, 0.72];
        o.line([mid_x - r, mid_y], [mid_x + r, mid_y], 2.0 * k, ink);
        o.line([mid_x, mid_y - r], [mid_x, mid_y + r], 2.0 * k, ink);
    }

    // On glass (Touch): compact one-thumb pills along the bottom right/left so one thumb can do everything.
    if flock.device == Device::Touch {
        let foot = HEIGHT - view.glass.map_or(84.0, |g| (g.edges[3] + 18.0) * HEIGHT / g.tall.max(1.0));
        let h = 48.0 * k;
        let labels = [
            "TRUCK",
            "HEAT",
            match flock.focus { Focus::Line => "HOSE", Focus::Hose => "LINE" },
            match flock.focus { Focus::Line => "DROP", Focus::Hose => "SPRAY" },
        ];
        let gap = 12.0 * k;
        let widths: [f32; 4] = labels.map(|w| Overlay::text_width(w, 22.0 * k) + 32.0 * k);
        let total: f32 = widths.iter().sum::<f32>() + gap * 3.0;
        let mut x = (mid_x - 0.5 * total).max(SAFE);
        let mut boxes = [[0.0; 4]; 4];
        for (i, (word, w)) in labels.iter().zip(widths).enumerate() {
            let box_ = [x, foot - h, x + w, foot];
            boxes[i] = box_;
            sheet::card(o, [box_[0], box_[1]], [w, h]);
            o.text(word, [x + 0.5 * w, foot - 0.5 * h + 8.0 * k], Align::Middle, 22.0 * k, WHITE);
            x += w + gap;
        }
        flock.touch_boxes.set(boxes);
        return;
    }

    // One-time minimal hint line at the foot, shown only once when needed and never again.
    if let Some((cap, word)) = flock.active_hint() {
        let size = 24.0 * k;
        let cap_w = sheet::cap_width(cap, k) + 12.0 * k;
        let wide = cap_w + Overlay::text_width(word, size) + 34.0 * k;
        let tall = 46.0 * k;
        let at = [mid_x - 0.5 * wide, HEIGHT - 58.0 * k];
        sheet::card(o, at, [wide, tall]);
        sheet::cap(o, [at[0] + 12.0 * k, at[1] + 3.0 * k], k, cap, false);
        o.text(word, [at[0] + cap_w + 16.0 * k, at[1] + 0.5 * tall + 8.0 * k], Align::Left, size, WHITE);
    }
}
