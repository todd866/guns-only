//! What a push puts on the screen: a watch, the place, and how long it is to it. Nothing else, because
//! nothing else would help.

use crate::hud::{EDGE, QUIET, SAFE, WHITE};
use crate::mission::page::{DOT, View, bearing, faded, medal, row};
use crate::mission::push::Push;
use guns_core::math::{TAU, cos, sin};
use guns_core::{V3, units::NM};
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub(super) fn flying(o: &mut Overlay, v: &View, p: &Push) {
    if p.is_moment() {
        return;
    }
    if let Some(g) = &v.glass {
        let time = p.watch().floor() as u32;
        let mut words = format!("{:02}:{:02}:{:02}", time/3600, time/60%60, time%60);
        if !p.is_led() {
            let there = p.at_this_speed(v.jet).round();
            words.push_str(&format!("   TO GO {:.0}:{:02.0}", (there/60.).floor(), there%60.));
        }
        crate::glass::flight_cue(o, g, &words, false);
    } else {
        watch(o, p.watch());
    }
    let over = p.place();
    let away = (over - v.jet.pos).flat().length();
    let far = format!("{} {:.0} NM", p.meeting.name, (away / NM).max(0.0));
    if away > 700.0 {
        bearing(o, v, over + V3::UP * 40.0, &far);
    }
    if !p.is_led() && v.glass.is_none() {
        // It is a matter of distance and speed, so say what the two come to.
        let from = o.mark();
        let there = p.at_this_speed(v.jet).round();
        let x = o.width * 0.5;
        o.text("AT THIS SPEED", [x, 120.0], Align::Middle, 17.0, QUIET);
        o.text(&format!("{:.0}:{:02.0}", (there / 60.0).floor(), there % 60.0), [x, 172.0], Align::Middle, 44.0, WHITE);
        o.shade_since(from, EDGE);
    }
}

/// A plain watch with a big second hand. It says what the player's own says, right or wrong.
pub(super) fn watch(o: &mut Overlay, time: f64) {
    let time = time.max(0.0);
    let (r, x, y) = (104.0f32, SAFE + 104.0, 92.0 + 104.0);
    let from = o.mark();
    let at = |turn: f64, out: f32| [x + sin(turn * TAU) as f32 * out, y - cos(turn * TAU) as f32 * out];
    o.keep([x - r, y - r, x + r, y + r]);
    o.ring([x, y], r, 3.0, WHITE);
    for i in 0..60 {
        let t = f64::from(i) / 60.0;
        let (long, thick) = if i % 15 == 0 { (20.0, 4.0) } else if i % 5 == 0 { (13.0, 3.0) } else { (5.0, 1.4) };
        o.line(at(t, r - 8.0), at(t, r - 8.0 - long), thick, faded(WHITE, if i % 5 == 0 { 1.0 } else { 0.6 }));
    }
    o.line([x, y], at(time / 43_200.0, 46.0), 6.5, WHITE);
    o.line([x, y], at(time / 3_600.0, 72.0), 4.5, WHITE);
    // The second hand ticks.
    let second = time.floor() / 60.0;
    o.line(at(second + 0.5, 22.0), at(second, 90.0), 2.6, DOT);
    o.ring([x, y], 3.0, 5.0, DOT);
    let whole = time.floor() as u32;
    o.text(&format!("{:02}:{:02}:{:02}", whole / 3_600, whole / 60 % 60, whole % 60), [x, y + r + 48.0], Align::Middle, 28.0, WHITE);
    o.shade_since(from, EDGE);
}

/// How it went, small, over the sky they have all gone into.
pub(super) fn results(o: &mut Overlay, v: &View) {
    let r = &v.run.record;
    let solid = (v.run.age as f32 / 0.6).clamp(0.0, 1.0);
    let from = o.mark();
    let late = r.late.unwrap_or(0.0);
    let by = late.abs().round();
    let words = if r.notes.contains(&"led") {
        "SOMEBODY ELSE GOT YOU THERE".to_string()
    } else if by < 1.0 {
        "ON TIME, TO THE SECOND".into()
    } else {
        format!("{by:.0} SECOND{} {}", if by > 1.0 { "S" } else { "" }, if late > 0.0 { "LATE" } else { "EARLY" })
    };
    o.text(v.run.mission.title, [SAFE, 128.0], Align::Left, 52.0, faded(WHITE, solid));
    let (name, ink) = medal(r.medal);
    o.text(&words, [SAFE, 184.0], Align::Left, 26.0, faded(WHITE, solid));
    o.text(name, [SAFE, 230.0], Align::Left, 26.0, faded(ink, solid));
    o.shade_since(from, EDGE);
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}
