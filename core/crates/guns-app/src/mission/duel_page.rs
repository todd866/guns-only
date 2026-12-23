//! What a training fight puts on the screen: the circle, where he is, how much each has of the other, and one hint.

use crate::duel::End;
use crate::glass::marks;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::duel::{Duel, HIM, Hint, YOU};
use crate::mission::page::{DOT, View, bearing, faded, row};
use guns_core::V3;
use guns_core::math::{TAU, sin_cos, tan};
use guns_core::units::{deg, to_ft};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// How long the words that begin it stand there, seconds.
const BEGINS: f64 = 2.0;

pub(super) fn flying(o: &mut Overlay, v: &View, d: &Duel) {
    let k = (0.75 * marks(v.glass.as_ref())).max(1.0);
    let [left, top, right, _] = v.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT], |g| g.clear(o.width));
    let centre = o.width * 0.5;
    let Some(him) = d.seen() else { return };
    let far = to_ft((him - v.jet.pos).length());
    let words = format!("{} {:.0} FT", d.setup.who, (far / 100.0).round() * 100.0);
    // Beyond the edge of the picture, an arrow beside the circle says which way: that is where his eyes are.
    let seen = on_screen(o, v, (him - v.camera.eye).unit()).filter(|p| p[0] > left && p[0] < right && p[1] > top + 190.0 && p[1] < HEIGHT - 90.0);
    if seen.is_some() {
        bearing(o, v, him, &words);
    }
    let from = o.mark();
    if let Some((at, r)) = circle(o, v, d, k)
        && seen.is_none()
    {
        let side = v.camera.att.unrotate(him - v.camera.eye);
        let (x, y) = (side.x as f32, -side.y as f32);
        let long = (x * x + y * y).sqrt().max(1e-3);
        let (x, y, size) = (x / long, y / long, 34.0 * k);
        let tip = [at[0] + x * (r + 40.0 * k + size), at[1] + y * (r + 40.0 * k + size)];
        for turn in [1.0, -1.0] {
            o.line(tip, [tip[0] - (x + y * turn * 0.8) * size, tip[1] - (y - x * turn * 0.8) * size], 6.0 * k, DOT);
        }
        let half = Overlay::text_width(&words, 20.0 * k) * 0.5;
        o.text(&words, [at[0].clamp(left + half, right - half), at[1] + r + 34.0 * k + if y > 0.5 { 60.0 * k } else { 0.0 }], Align::Middle, 20.0 * k, DOT);
    }
    if let Some((r, at)) = v.ring.and_then(|r| Some((14.0 * k, on_screen(o, v, r.direction())?))) {
        o.ring(at, r, 3.0, GREEN);
    }
    // Under the numbers, and on a phone held upright under the drawing of the controls as well.
    let y = if v.glass.is_none() { 236.0 } else { top + 92.0 * k + if o.width < HEIGHT { 104.0 } else { 0.0 } };
    let line = |o: &mut Overlay, words: &str, y: f32, size: f32, ink: Ink| {
        let size = size.min((right - left) / Overlay::text_width(words, 1.0));
        o.text(words, [centre, y], Align::Middle, size, ink);
    };
    if d.round.ended == Some(End::TooClose) || matches!(d.round.ended, Some(End::TooLow(_))) {
        line(o, "KNOCK IT OFF", y, 40.0 * k, AMBER);
    } else if d.round.time < BEGINS && d.round.ended.is_none() {
        line(o, "FIGHT'S ON", y, 40.0 * k, WHITE);
    } else if let Some((words, ink)) = hint(d, v).filter(|_| v.helped && d.round.ended.is_none()) {
        line(o, &words, y, 27.0 * k, ink);
    }
    let left = (d.setup.rules.limit - d.round.time).max(0.0);
    if left < 30.0 {
        line(o, &format!("{left:.0}"), y + 34.0 * k, 22.0 * k, if left < 10.0 { AMBER } else { QUIET });
    }
    o.shade_since(from, EDGE);
}

fn on_screen(o: &Overlay, v: &View, way: V3) -> Option<[f32; 2]> {
    let (x, y) = v.camera.project(f64::from(o.width / HEIGHT), v.camera.eye + way * 2_000.0)?;
    Some([(x as f32 + 1.0) * 0.5 * o.width, (1.0 - y as f32) * 0.5 * HEIGHT])
}

/// As wide as the rule says it is, and filling up while it counts. Round it, wider, what he has of the player. Returns where it is
/// and how large.
fn circle(o: &mut Overlay, v: &View, d: &Duel, k: f32) -> Option<([f32; 2], f32)> {
    let c = &d.setup.rules.circle;
    // From the jet and not from the camera behind it, or he would be in the one and not in the other.
    let far = (d.seen().unwrap_or(v.jet.pos) - v.jet.pos).length().clamp(150.0, 3_000.0);
    let nose = v.jet.att.forward();
    let ahead = v.jet.pos + nose * far;
    let at = on_screen(o, v, (ahead - v.camera.eye).unit())?;
    let away = (ahead - v.camera.eye).length();
    let r = (tan(deg(c.half)) * far / away / tan(0.5 * v.camera.fov_y)) as f32 * 0.5 * HEIGHT;
    let [mine, his] = [YOU, HIM].map(|i| d.round.holds[i]);
    o.ring(at, r, 2.6 * k, if mine.on { GREEN } else { faded(WHITE, 0.85) });
    arc(o, at, r + 9.0 * k, mine.share as f32, 7.0 * k, GREEN);
    arc(o, at, r + 24.0 * k, his.share as f32, 7.0 * k, AMBER);
    Some((at, r))
}

fn arc(o: &mut Overlay, [x, y]: [f32; 2], r: f32, share: f32, thick: f32, ink: Ink) {
    const PARTS: usize = 40;
    let point = |i: usize| {
        let (s, c) = sin_cos(TAU * i as f64 / PARTS as f64);
        [x + r * s as f32, y - r * c as f32]
    };
    for i in 0..(share * PARTS as f32).ceil() as usize {
        o.line(point(i), point(i + 1), thick, ink);
    }
}

fn hint(d: &Duel, v: &View) -> Option<(String, Ink)> {
    let who = d.setup.who;
    // Which end of the lever that is, for somebody who has one.
    Some(match d.hint {
        Hint::None => return None,
        Hint::TooLow => ("TOO LOW. CLIMB".into(), AMBER),
        Hint::HeHasYou => (format!("{who} HAS YOU. TURN HARD"), AMBER),
        Hint::Turn => ("TURN TOWARD THE ARROW, AND PULL".into(), WHITE),
        Hint::SlowDown if v.easy => ("SLOW DOWN TO TURN TIGHTER".into(), AMBER),
        Hint::SlowDown => ("SLOW DOWN TO TURN TIGHTER: POWER BACK".into(), AMBER),
        Hint::TooFast => ("TOO FAST. POWER BACK".into(), AMBER),
        Hint::TooSlow => ("TOO SLOW. PULL LESS".into(), AMBER),
        Hint::Closer => (format!("GET CLOSER THAN {:.0} FT", to_ft(d.setup.rules.circle.reach)), WHITE),
        Hint::HeadOn => ("PASS HIM ON YOUR LEFT".into(), WHITE),
        Hint::Circle => (format!("PUT THE CIRCLE ON {who}"), WHITE),
        Hint::HoldIt => ("HOLD IT THERE".into(), GREEN),
    })
}

pub(super) fn results(o: &mut Overlay, v: &View, d: &Duel) {
    let solid = (v.run.age as f32 / 0.3).clamp(0.0, 1.0);
    let k = (0.62 * marks(v.glass.as_ref())).max(1.0);
    let [left, top, right, _] = v.glass.as_ref().map_or([SAFE, 64.0, o.width - SAFE, HEIGHT], |g| g.clear(o.width));
    let who = d.setup.who;
    let (words, ink) = match d.round.ended {
        Some(End::Held(YOU)) => (format!("YOU GOT {who}"), GREEN),
        Some(End::Held(_)) => (format!("{who} GOT YOU"), AMBER),
        Some(End::TooClose) => (format!("KNOCK IT OFF. NEARER THAN {:.0} FT", to_ft(d.setup.rules.apart)), AMBER),
        Some(End::TooLow(_)) => (format!("KNOCK IT OFF. UNDER {:.0} FT", to_ft(d.setup.rules.floor)), AMBER),
        _ => ("TIME. NOBODY GOT ANYBODY".into(), WHITE),
    };
    let more = match d.round.ended {
        Some(End::Held(YOU)) if d.is_last() => format!("{:.0} SECONDS. THERE IS NOBODY BETTER", d.round.time),
        Some(End::Held(YOU)) => format!("{:.0} SECONDS. THE NEXT IS HARDER", d.round.time),
        _ => "THE SAME AGAIN".into(),
    };
    let level = format!("LEVEL {}", d.rung().level);
    let room = right - left - 28.0;
    let fit = |words: &str, size: f32| size.min(room / Overlay::text_width(words, 1.0));
    let sizes = [fit(&words, 38.0 * k), fit(&more, 23.0 * k), 17.0 * k];
    let wide = Overlay::text_width(&words, sizes[0]).max(Overlay::text_width(&more, sizes[1]));
    o.panel([left - 10.0, top - 6.0], [wide + 48.0, 140.0 * k], 12.0, faded(CARD, 0.86 * solid));
    for ((words, size), (down, ink)) in [&words, &more, &level].into_iter().zip(sizes).zip([(44.0, ink), (82.0, WHITE), (114.0, QUIET)]) {
        o.text(words, [left + 14.0, top + down * k], Align::Left, size, faded(ink, solid));
    }
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}
