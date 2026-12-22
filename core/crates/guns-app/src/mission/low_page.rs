//! What the low route puts on the screen: how far down the ground is, and where to go next.

use crate::hud::{EDGE, QUIET, WHITE};
use crate::mission::low::Low;
use crate::mission::page::{DOT, View, bearing, faded};
use guns_core::V3;
use guns_core::units::{NM, to_ft};
use guns_render::overlay::{Align, HEIGHT, Overlay};

/// What to do, once, under the title.
const ASKED: f64 = 8.5;

pub(super) fn flying(o: &mut Overlay, v: &View, l: &Low) {
    let x = o.width * 0.5;
    if let Some(at) = l.saved() {
        // The blood comes back slowly.
        let gone = (v.time - at) as f32;
        let grey = (gone / 0.4).min((9.0 - gone) / 6.0).clamp(0.0, 1.0);
        let wide = o.width;
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.30, 0.31, 0.32, 0.62 * grey]);
        return;
    }
    if l.is_looking_back() {
        return;
    }
    let (name, place) = l.goal();
    let away = (place - v.jet.pos).flat().length();
    if away > 500.0 {
        bearing(o, v, place + V3::UP * 20.0, &format!("{name} {:.0} NM", (away / NM).max(1.0)));
    }
    let from = o.mark();
    if v.run.age > 3.4 && v.run.age < ASKED && v.run.is_first_go() {
        let solid = ((v.run.age - 3.4) / 0.3).min((ASKED - v.run.age) / 0.6).clamp(0.0, 1.0) as f32;
        o.text("DOWN TO 500 FEET. FOLLOW THE RIVER.", [x, 330.0], Align::Middle, 30.0, faded(DOT, solid));
    }
    if !v.easy {
        // The ordinary instruments are there, and say it.
        return o.shade_since(from, EDGE);
    }
    o.text("ABOVE THE GROUND", [x, 120.0], Align::Middle, 17.0, QUIET);
    let feet = to_ft(v.jet.agl).max(0.0);
    o.text(&format!("{:.0} FT", (feet / 10.0).round() * 10.0), [x, 172.0], Align::Middle, 44.0, WHITE);
    o.shade_since(from, EDGE);
}
