//! What a rejoin puts on the screen: where the two of them are from above, one thing to do, and at the end what was
//! flown beside what the book says.

use crate::glass::marks;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::page::{DOT, View, faded, phone_row, row};
use crate::mission::rejoin::{Rejoin, Verdict};
use crate::comfort::Reach;
use guns_core::Device;
use guns_core::units::{to_ft, to_kt};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

pub(super) fn flying(o: &mut Overlay, v: &View, r: &Rejoin) {
    let k = (0.75 * marks(v.glass.as_ref())).max(1.0);
    let [left, top, right, _] = v.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT], |g| g.clear(o.width));
    let from = o.mark();
    let size = if o.width < HEIGHT { 76.0 } else { 92.0 };
    chart(o, r, [right - size - 6.0, top + if v.glass.is_some() { 78.0 * k } else { 118.0 }], size, 1.0);
    if let Some((words, urgent)) = r.advice(v.wing).map(|a| brake(v).unwrap_or(a)).filter(|_| v.helped && v.run.age > 0.2) {
        let most = right - left - 2.0 * size - 40.0;
        let wide = |s: f32| Overlay::text_width(words, s);
        // Upright there is no room beside the chart, so the words go under it.
        let (across, y) = if o.width < HEIGHT { (right - left, top + 78.0 * k + 1.9 * size) } else { (most.min(1_000.0), if v.glass.is_some() { top + 62.0 * k } else { 250.0 }) };
        let s = (25.0 * k).min(25.0 * k * across / wide(25.0 * k));
        o.text(words, [o.width * 0.5, y], Align::Middle, s, if urgent { AMBER } else { GREEN });
    }
    o.shade_since(from, EDGE);
}

/// With the lever right back there is only the speed brake, and it stays where it is put.
fn brake(v: &View) -> Option<(&'static str, bool)> {
    let out = v.jet.surfaces.brake > 0.5;
    let [on, off] = match v.device {
        _ if v.easy || v.comfort.reach != Reach::Both || v.wing.avoiding => return None,
        Device::Keyboard => ["STILL TOO FAST: SPEED BRAKE, B", "SPEED BRAKE IN: B"],
        Device::Pad => ["STILL TOO FAST: SPEED BRAKE, CLICK LEFT STICK", "SPEED BRAKE IN: CLICK LEFT STICK"],
        _ => return None,
    };
    if !out && v.jet.throttle < 0.05 && v.wing.power < -0.2 { Some((on, true)) } else if out && v.wing.power > 0.1 { Some((off, true)) } else { None }
}

/// The two of them from above, with the leader at the top and the way he flies straight up: the line at 45 degrees, the
/// way the player has come, and where he is.
pub(crate) fn chart(o: &mut Overlay, r: &Rejoin, [x, y]: [f32; 2], size: f32, solid: f32) {
    let turn = if r.turns_right() { 1.0 } else { -1.0 };
    let span = r.reach();
    // Square roots keep the last hundred metres as large as the first thousand.
    let place = |side: f32, along: f32| {
        let far = (side * side + along * along).sqrt().max(1.0);
        let shown = (far / span).sqrt().min(1.0) / far;
        [x + turn * side * shown * size, y - 0.62 * size - along * shown * 1.55 * size]
    };
    let quiet = faded(QUIET, 0.8 * solid);
    let line: Vec<_> = (1..=12).map(|i| i as f32 / 12.0 * 0.62 * span).map(|d| place(d, -d)).collect();
    for p in line.windows(2).step_by(2) {
        o.line(p[0], p[1], 2.0, quiet);
    }
    for p in r.trail.windows(2) {
        o.line(place(p[0][0], p[0][1]), place(p[1][0], p[1][1]), 2.4, faded(DOT, 0.85 * solid));
    }
    dart(o, place(0.0, 0.0), 0.62, faded(WHITE, solid));
    if let Some(p) = r.trail.last() {
        dart(o, place(p[0], p[1]), 0.5, faded(DOT, solid));
    }
}

fn dart(o: &mut Overlay, [x, y]: [f32; 2], k: f32, ink: Ink) {
    for (a, b) in [([0.0, -17.0], [12.0, 11.0]), ([0.0, -17.0], [-12.0, 11.0]), ([12.0, 11.0], [0.0, 5.0]), ([-12.0, 11.0], [0.0, 5.0])] {
        o.line([x + a[0] * k, y + a[1] * k], [x + b[0] * k, y + b[1] * k], 2.6, ink);
    }
}

/// Three hundred feet, not two hundred and ninety-seven.
fn feet(metres: f64, to: f64) -> f64 {
    (to_ft(metres) / to).round() * to
}

/// What was flown, and what the book says of it.
pub(crate) fn rows(r: &Rejoin) -> Vec<[String; 3]> {
    let mut out = Vec::new();
    if r.closing.most > 0.0 {
        let c = r.closing;
        out.push(["FASTER THAN HIM".into(), format!("{:.0} KNOTS AT {:.0} FEET", to_kt(c.speed), feet(c.from, 100.0)), format!("{:.0} AT MOST", to_kt(c.most))]);
    }
    out.push(["LOWER THAN HIM".into(), format!("{:.0} FEET", feet(r.below(), 10.0)), "ABOUT 50".into()]);
    out.push(["OFF HIS TAIL".into(), format!("{:.0} DEGREES", r.line()), "ABOUT 45".into()]);
    if let Some(p) = r.past {
        out.push(["WENT PAST".into(), format!("{:.0} FEET BEHIND, {:.0} LOW", feet(p.behind, 10.0).max(0.0), feet(p.below, 10.0)), "120 BEHIND, 50 LOW".into()]);
    }
    out
}

pub(crate) fn headline(r: &Rejoin) -> (&'static str, Ink) {
    match r.verdict() {
        Verdict::Joined => ("BESIDE HIM", GREEN),
        Verdict::WentPast => ("TOO FAST, SO YOU WENT PAST. WELL DONE", GREEN),
        Verdict::Saved if r.past.is_some() => ("YOU WENT PAST TOO CLOSE. LEAVE MORE ROOM", AMBER),
        Verdict::Saved => ("TOO FAST. NEXT TIME GO PAST HIM", AMBER),
        Verdict::Under => ("YOU WENT UNDER HIM", AMBER),
        Verdict::InFront => ("YOU WENT ACROSS IN FRONT OF HIM", AMBER),
    }
}

pub(super) fn results(o: &mut Overlay, v: &View, r: &Rejoin) {
    let solid = (v.run.age as f32 / 0.4).clamp(0.0, 1.0);
    let k = (0.62 * marks(v.glass.as_ref())).max(1.0);
    let tall = o.width < HEIGHT;
    let [left, top, right, _] = v.glass.as_ref().map_or([SAFE, 64.0, o.width - SAFE, HEIGHT], |g| g.clear(o.width));
    let (words, ink) = headline(r);
    let took = r.took.unwrap_or(r.now);
    let clock = |t: f64| format!("{:.0}:{:02.0}", (t / 60.0).floor(), (t % 60.0).floor());
    let best = v.career.best(v.run.mission.id, usize::from(v.run.remote)).filter(|b| *b > 0.0).map(|b| clock(300.0 - b));
    let time = match best {
        Some(_) if v.run.record.new_best => format!("{}. YOUR BEST", clock(took)),
        Some(b) if b != clock(took) => format!("{}. BEST {b}", clock(took)),
        _ => clock(took),
    };
    let rows = rows(r);
    let long = |i: usize, size: f32| rows.iter().map(|w| Overlay::text_width(&w[i], size)).fold(0.0, f32::max);
    // His, then the book's beside it, or where there is no room under it.
    let (small, large) = (17.0 * k, 21.0 * k);
    let chart_size = if tall { 78.0 } else { 118.0 * k.min(1.25) };
    let cols = if tall { [0.0, 0.0, 0.0] } else { [0.0, long(0, small) + 34.0, long(0, small) + long(1, large) + 78.0] };
    let table = if tall { right - left } else { cols[2] + Overlay::text_width("BOOK: ", small) + long(2, small) };
    let chart_wide = 2.0 * chart_size + 30.0;
    let wide = if tall { right - left } else { (table + chart_wide + 60.0).min(right - left) };
    let step = if tall { 86.0 * k } else { 35.0 * k };
    let high = 118.0 * k + rows.len() as f32 * step;
    let high = high.max(if tall { 0.0 } else { 2.35 * chart_size + 20.0 });
    o.panel([left - 10.0, top - 6.0], [wide + 20.0, high], 12.0, faded(CARD, 0.86 * solid));
    let (x, room) = (left + 14.0, wide - if tall { 28.0 } else { chart_wide + 20.0 });
    let fit = |words: &str, size: f32| size.min(size * room / Overlay::text_width(words, size));
    let mut y = top + 40.0 * k;
    o.text(words, [x, y], Align::Left, fit(words, 32.0 * k), faded(ink, solid));
    y += 34.0 * k;
    o.text(&time, [x, y], Align::Left, 23.0 * k, faded(WHITE, solid));
    y += 42.0 * k;
    for [what, yours, book] in &rows {
        o.text(what, [x + cols[0], y], Align::Left, small, faded(WHITE, 0.62 * solid));
        let down = if tall { 26.0 * k } else { 0.0 };
        o.text(yours, [x + cols[1], y + down], Align::Left, large, faded(WHITE, solid));
        o.text(&format!("BOOK: {book}"), [x + cols[2], y + 1.9 * down], Align::Left, small, faded(GREEN, 0.95 * solid));
        y += step;
    }
    let middle = if tall { [right - chart_size - 14.0, top + 116.0 * k + 1.62 * step] } else { [left + wide - chart_size - 10.0, top + 1.12 * chart_size] };
    chart(o, r, middle, chart_size, solid);
    if solid >= 1.0 {
        let from = o.mark();
        match &v.glass {
            Some(g) => phone_row(o, g, v),
            None => row(o, v, SAFE + 18.0, HEIGHT - 60.0),
        }
        o.shade_since(from, EDGE);
    }
}
