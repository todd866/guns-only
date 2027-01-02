//! Minimal HUD and end summary for aerial firefighting.
//!
//! Helicopter rule: nothing on screen except the height of the bucket above the water or the trees,
//! and only when it matters. A control is named once in a player's life, at the moment it is needed,
//! in one small line, and never again.

use super::{AirFire, CRAFT_HELO};
use crate::blaze::{Blaze, Outcome};
use crate::glass::Glass;
use crate::hud::{AMBER, SAFE, WHITE};
use crate::sheet;
use guns_core::Device;
use guns_core::units::{FT, KT};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};
use guns_render::panes::Rect;

const WATER_INK: Ink = [0.28, 0.76, 0.96, 0.95];
const BACK_BAR: Ink = [0.04, 0.08, 0.12, 0.65];

pub struct View {
    pub feet: bool,
    pub glass: Option<Glass>,
}

/// Single-pane draw.
pub fn draw(o: &mut Overlay, air: &AirFire, blaze: &Blaze, v: &View) {
    let wide = o.width;
    let craft = air.panes().first().copied().unwrap_or(CRAFT_HELO);
    draw_pane(o, air, blaze, craft, [0.0, 0.0, wide, HEIGHT], v.feet, v.glass, 1.0, false);
}

/// Two-pane split-screen draw (helicopter + scooping aeroplane over the same fire).
pub fn draw_panes(o: &mut Overlay, air: &AirFire, blaze: &Blaze, rects: &[Rect], display: (u32, u32), feet: bool) {
    let sx = o.width / display.0.max(1) as f32;
    let sy = HEIGHT / display.1.max(1) as f32;
    let split = rects.len() > 1;
    let k = if split { 0.78 } else { 1.0 };
    for (craft, &[px, py, pw, ph]) in air.panes().into_iter().zip(rects) {
        let rect = [px as f32 * sx, py as f32 * sy, (px + pw) as f32 * sx, (py + ph) as f32 * sy];
        draw_pane(o, air, blaze, craft, rect, feet, None, k, split);
    }
    if split {
        let seam = [0.05, 0.06, 0.08, 0.92];
        for &[px, py, pw, ph] in rects {
            let [l, t, r, b] = [px as f32 * sx, py as f32 * sy, (px + pw) as f32 * sx, (py + ph) as f32 * sy];
            if l > 1.0 {
                o.line([l, t], [l, b], 3.0, seam);
            }
            if t > 1.0 {
                o.line([l, t], [r, t], 3.0, seam);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pane(
    o: &mut Overlay,
    air: &AirFire,
    blaze: &Blaze,
    craft: usize,
    rect: [f32; 4],
    feet: bool,
    glass: Option<Glass>,
    k: f32,
    split: bool,
) {
    let [left, top, right, bottom] = rect;
    let w = right - left;
    let mid_x = 0.5 * (left + right);
    let safe_x = if split { 24.0 } else { SAFE.min(0.06 * w) };
    let safe_y = if split { 20.0 } else { 42.0 };

    if let Some(g) = glass.filter(|_| !split) {
        let u = HEIGHT / g.tall.max(1.0);
        o.text("MENU", [(g.edges[0] + 20.0) * u, (g.edges[1] + 34.0) * u], Align::Left, 14.0 * u, WHITE);
    }

    // After 3 seconds over the steaming hill, show one line with slope standing and cabin status.
    if air.end_ready() && (!split || craft == air.panes().first().copied().unwrap_or(CRAFT_HELO)) {
        draw_summary(o, air, blaze, mid_x, 0.5 * (top + bottom), w, k);
        return;
    }

    // The small bar of what still burns, the same at every fire (see `blaze::journey`).
    let bar = 150.0 * k;
    crate::blaze::journey::draw_bar(o, [mid_x - 0.5 * bar + 15.0 * k, top + safe_y], bar, k, crate::blaze::journey::still_burning(blaze));

    if craft == CRAFT_HELO {
        // Nothing on screen but the height of the bucket above water or trees, and only when it matters.
        let b = &air.helo.bucket;
        let matters = b.height_below < 36.0 || b.in_water || b.dumping;
        if matters {
            let label = if b.in_water {
                format!("{:.0} L", b.litres)
            } else if feet {
                format!("{:.0} FT", (b.height_below / FT).max(0.0))
            } else {
                format!("{:.0} M", b.height_below.max(0.0))
            };
            let bx = right - safe_x - 126.0 * k;
            let by = bottom - safe_y - 74.0 * k;
            sheet::card(o, [bx, by], [126.0 * k, 64.0 * k]);
            o.figures(&label, [bx + 63.0 * k, by + 35.0 * k], Align::Middle, 28.0 * k, if b.height_below < 3.0 && !b.over_water { AMBER } else { WHITE });
            // Thin water level bar along the bottom edge of the small card.
            let fill = b.fill() as f32;
            o.panel([bx + 12.0 * k, by + 50.0 * k], [102.0 * k, 6.0 * k], 3.0, BACK_BAR);
            if fill > 0.01 {
                o.panel([bx + 12.0 * k, by + 50.0 * k], [102.0 * k * fill, 6.0 * k], 3.0, WATER_INK);
            }
        }
    } else {
        // Scooping aeroplane: quiet speed (for the 70-90 kt lake scoop window) and tank fill when relevant.
        let s = &air.scooper.scooper;
        let matters = s.on_step || s.scooping || s.dumping || (s.over_water && s.height < 55.0) || s.water > 200.0;
        if matters {
            let bx = right - safe_x - 168.0 * k;
            let by = bottom - safe_y - 76.0 * k;
            sheet::card(o, [bx, by], [168.0 * k, 66.0 * k]);
            let kt = (s.tas() / KT).round();
            let speed_ink = if s.on_step && !(68.0..=92.0).contains(&kt) { AMBER } else { WHITE };
            o.figures(&format!("{kt:.0} KT"), [bx + 84.0 * k, by + 34.0 * k], Align::Middle, 26.0 * k, speed_ink);
            let fill = s.fill() as f32;
            o.panel([bx + 14.0 * k, by + 50.0 * k], [140.0 * k, 7.0 * k], 3.0, BACK_BAR);
            if fill > 0.01 {
                o.panel([bx + 14.0 * k, by + 50.0 * k], [140.0 * k * fill, 7.0 * k], 3.0, WATER_INK);
            }
        }
    }

    // One-time control hint at the moment the player first arrives loaded over the fire, and never again.
    if let Some(hint) = air.active_hint(craft) {
        let hw = (360.0 * k).min(w - 2.0 * safe_x);
        let hx = mid_x - 0.5 * hw;
        let hy = bottom - safe_y - 60.0 * k;
        sheet::card(o, [hx, hy], [hw, 48.0 * k]);
        o.text(hint, [mid_x, hy + 31.0 * k], Align::Middle, 20.0 * k, WHITE);
    }
}

fn draw_summary(o: &mut Overlay, air: &AirFire, blaze: &Blaze, mid_x: f32, mid_y: f32, w: f32, k: f32) {
    // The same ending as every fire: the thank-you and the one line of result.
    let outcome = blaze.outcome().unwrap_or(if blaze.cabins_standing() { Outcome::Saved(blaze.slope_standing()) } else { Outcome::Lost });
    let line = crate::blaze::journey::result(blaze, outcome);
    let cw = (760.0 * k).min(w - 60.0);
    let ch = 176.0 * k;
    let cx = mid_x - 0.5 * cw;
    let cy = mid_y - 0.5 * ch;
    sheet::card(o, [cx, cy], [cw, ch]);
    o.text(crate::blaze::journey::THANKS, [mid_x, cy + 44.0 * k], Align::Middle, 34.0 * k, WHITE);
    let sz = crate::back::page::fit(&line, 28.0 * k, cw - 40.0);
    o.text(&line, [mid_x, cy + 84.0 * k], Align::Middle, sz, WHITE);
    let device = air.devices[air.seats[0].unwrap_or(0)];
    let (again_key, back_key) = match device {
        Device::Pad => ("A", "B"),
        Device::Remote => ("CLICK", "MENU"),
        Device::Touch => ("TAP LEFT", "TAP RIGHT"),
        Device::Keyboard | Device::None => ("ENTER", "ESC"),
    };
    sheet::keys(o, mid_x, cy + 138.0 * k, cw - 48.0, k, &[(again_key, "AGAIN"), (back_key, "CONTINUE")]);
}
