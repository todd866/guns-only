//! What a training fight puts on the screen: the circle, where he is, how much each has of the other, and one hint.

use crate::duel::End;
use crate::glass::marks;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::duel::{Duel, HIM, Hint, YOU};
use crate::mission::page::{View, faded, row};
use guns_core::V3;
use guns_core::math::{TAU, sin_cos, tan};
use guns_core::units::{deg, to_ft};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// How long the words that begin it stand there, seconds.
const BEGINS: f64 = 2.0;
/// Nearer than this he is large enough to need no mark, metres.
const NEAR: f64 = 260.0;
/// The one colour that is neither land nor sky.
const BRIGHT: Ink = [1.0, 0.86, 0.10, 1.0];

pub(super) fn flying(o: &mut Overlay, v: &View, d: &Duel) {
    let k = (0.75 * marks(v.glass.as_ref())).max(1.0);
    let glass = v.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT - 60.0], |g| g.clear(o.width));
    let [left, top, right, _] = glass;
    let Some(him) = d.seen() else { return };
    let from = o.mark();
    // Under the numbers, and on a phone held upright under the drawing of the controls as well.
    let y = if v.glass.is_none() { 254.0 } else { top + 92.0 * k + if o.width < HEIGHT { 104.0 } else { 0.0 } };
    if let Some(circle) = circle(o, v, d, k) {
        place_him(o, v, d, k, him, circle, [left, y + 58.0 * k, right, glass[3]]);
    }
    if let Some((r, at)) = v.ring.and_then(|r| Some((14.0 * k, on_screen(o, v, r.direction())?))) {
        o.ring(at, r, 3.0, GREEN);
    }
    let centre = o.width * 0.5;
    let line = |o: &mut Overlay, words: &str, y: f32, size: f32, ink: Ink| {
        let size = size.min((right - left) / Overlay::text_width(words, 1.0));
        o.text(words, [centre, y], Align::Middle, size, ink);
    };
    let called = matches!(d.round.ended, Some(End::TooClose | End::TooLow(_)));
    if called || d.round.time < BEGINS && d.round.ended.is_none() {
        let (words, ink) = if called { ("KNOCK IT OFF", AMBER) } else { ("FIGHT'S ON", WHITE) };
        crate::sheet::cue(o,words,ink == AMBER,k);
    } else if let Some((words, ink)) = hint(d, v).filter(|_| v.helped && d.round.ended.is_none()) {
        crate::sheet::cue(o,&words,ink == AMBER,k);
    }
    if d.round.time >= BEGINS {
        totals(o, d, [centre, y + 20.0 * k], k);
        let left = (d.setup.rules.limit - d.round.time).max(0.0);
        if left < 30.0 {
            line(o, &format!("{left:.0}"), y + 54.0 * k, 22.0 * k, if left < 10.0 { AMBER } else { QUIET });
        }
    }
    o.shade_since(from, EDGE);
}

/// How long each has held it so far, from the middle outwards: the player's to the left, his to the right. If the time runs out
/// the longer one has it.
fn totals(o: &mut Overlay, d: &Duel, [x, y]: [f32; 2], k: f32) {
    let [mine, his] = [YOU, HIM].map(|i| d.round.holds[i].total);
    let most = mine.max(his).max(3.0 * d.setup.rules.circle.holds);
    let (long, thick, gap) = (110.0 * k, 9.0 * k, 5.0 * k);
    for (side, share, ink) in [(-1.0, mine / most, GREEN), (1.0, his / most, AMBER)] {
        let bar = |o: &mut Overlay, wide: f32, ink: Ink| o.panel([x + side * gap - if side < 0.0 { wide } else { 0.0 }, y], [wide, thick], 0.5 * thick, ink);
        bar(o, long, CARD);
        if share > 0.0 {
            bar(o, (long * share as f32).max(thick), ink);
        }
    }
}

/// Left, top, right, bottom.
type Area = [f32; 4];

fn both(a: &Area, b: &Area) -> f32 {
    (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0)
}
fn round(at: [f32; 2], x: f32, y: f32) -> Area {
    [at[0] - x, at[1] - y, at[0] + x, at[1] + y]
}

/// Where his label goes: near `near`, inside the glass, and over nothing in `clear`. The first of those that are as good.
fn label(size: [f32; 2], near: [f32; 2], from: f32, circle: &Area, glass: &Area, clear: &[Area]) -> Area {
    let (x, y) = (size[0] * 0.5, size[1] * 0.5);
    let ([left, top, right, foot], middle) = (*circle, [(circle[0] + circle[2]) * 0.5, (circle[1] + circle[3]) * 0.5]);
    let places = [
        [near[0], near[1] - from - y],
        [near[0], near[1] + from + y],
        [near[0] + from + x, near[1]],
        [near[0] - from - x, near[1]],
        [middle[0], top - y - 8.0],
        [right + x + 8.0, middle[1]],
        [left - x - 8.0, middle[1]],
        [right + x, top - y],
        [left - x, top - y],
        [middle[0], foot + y + 8.0],
        // Out of everybody's way, at either side.
        [glass[2], glass[1]],
        [glass[0], glass[1]],
        [glass[2], glass[3]],
        [glass[0], glass[3]],
    ];
    let inside = |p: [f32; 2]| round([p[0].clamp(glass[0] + x, (glass[2] - x).max(glass[0] + x)), p[1].clamp(glass[1] + y, (glass[3] - y).max(glass[1] + y))], x, y);
    let over = |a: &Area| clear.iter().chain([circle]).map(|c| both(a, c)).sum::<f32>();
    let mut best = inside(places[0]);
    for p in &places[1..] {
        let a = inside(*p);
        if over(&a) + 1.0 < over(&best) {
            best = a;
        }
    }
    best
}

/// The middle of an arrow of this size: beside the circle, on the side he is. Where the glass has no room for it there, it goes
/// along the edge of the glass until it is past the circle.
fn arrow(circle: &Area, [x, y]: [f32; 2], big: f32, glass: &Area) -> [f32; 2] {
    let (half, out) = ((circle[2] - circle[0]) * 0.5, 0.8 * big);
    let (middle, far) = ([(circle[0] + circle[2]) * 0.5, (circle[1] + circle[3]) * 0.5], (half + out) / x.abs().max(y.abs()));
    let inside = |[x, y]: [f32; 2]| [x.clamp(glass[0] + out, glass[2] - out), y.clamp(glass[1] + out, glass[3] - out)];
    let at = inside([middle[0] + x * far, middle[1] + y * far]);
    if both(&round(at, out, out), circle) < 1.0 {
        return at;
    }
    let past = |side: f32| {
        let step = side * (half + out);
        inside(if y.abs() > x.abs() { [middle[0] + step, at[1]] } else { [at[0], middle[1] + step] })
    };
    // To the side he is on, if there is room.
    let side = if y.abs() > x.abs() { x } else { y };
    let (first, other) = (past(1f32.copysign(side)), past(-1f32.copysign(side)));
    if both(&round(first, out, out), circle) < 1.0 { first } else { other }
}

/// A bright mark round him while he is small, or beyond the edge of the picture an arrow beside the circle, which is where the
/// player's eyes are; and how far he is.
fn place_him(o: &mut Overlay, v: &View, d: &Duel, k: f32, him: V3, (at, r): ([f32; 2], f32), glass: Area) {
    let far = (him - v.jet.pos).length();
    let words = format!("{} {:.0} FT", d.setup.who, (to_ft(far) / 100.0).round() * 100.0);
    // Across a room, letters have to be larger than in a hand.
    let letters = if v.glass.is_none() { 32.0 } else if o.width < HEIGHT { 17.0 * k } else { 20.0 * k };
    let size = [Overlay::text_width(&words, letters), letters * 1.1];
    let circle = round(at, r + 30.0 * k, r + 30.0 * k);
    let mut clear = Vec::new();
    // The player's own jet, from outside it.
    if !v.inside && let Some(jet) = on_screen(o, v, (v.jet.pos - v.camera.eye).unit()) {
        let a_metre = HEIGHT * 0.5 / (tan(0.5 * v.camera.fov_y) * (v.jet.pos - v.camera.eye).length()) as f32;
        clear.push(round(jet, 7.0 * a_metre, 4.0 * a_metre));
    }
    let seen = on_screen(o, v, (him - v.camera.eye).unit()).filter(|p| p[0] > glass[0] && p[0] < glass[2] && p[1] > glass[1] && p[1] < glass[3]);
    let (near, from) = if let Some([x, y]) = seen {
        let tall = (9.0 / far / tan(0.5 * v.camera.fov_y)) as f32 * HEIGHT * 0.5;
        let half = (tall + 10.0 * k).max(if v.glass.is_some() { 20.0 * k } else { 30.0 });
        if far > NEAR {
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                let c = [x + a * half, y + b * half];
                o.line(c, [c[0] - a * half * 0.55, c[1]], 4.5 * k, BRIGHT);
                o.line(c, [c[0], c[1] - b * half * 0.55], 4.5 * k, BRIGHT);
            }
        }
        ([x, y], half + 6.0 * k)
    } else {
        let side = v.camera.att.unrotate(him - v.camera.eye);
        let (x, y) = (side.x as f32, -side.y as f32);
        let long = (x * x + y * y).sqrt().max(1e-3);
        let (way, big) = ([x / long, y / long], 34.0 * k);
        let middle = arrow(&circle, way, big, &glass);
        let tip = [middle[0] + way[0] * 0.5 * big, middle[1] + way[1] * 0.5 * big];
        for turn in [1.0, -1.0] {
            o.line(tip, [tip[0] - (way[0] + way[1] * turn * 0.8) * big, tip[1] - (way[1] - way[0] * turn * 0.8) * big], 6.0 * k, BRIGHT);
        }
        clear.push(round(middle, 0.8 * big, 0.8 * big));
        (middle, big)
    };
    // Nor over anything that is written already.
    clear.extend(o.labels().iter().map(|(_, at)| *at));
    let [x, _, _, foot] = label(size, near, from, &circle, &glass, &clear);
    o.text(&words, [x, foot - 0.1 * letters], Align::Left, letters, BRIGHT);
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
        Some(End::Longer(YOU)) => ("YOURS. YOU HELD IT LONGER".into(), GREEN),
        Some(End::Longer(_)) => (format!("{who} HELD IT LONGER"), AMBER),
        Some(End::TooClose) => (format!("KNOCK IT OFF. NEARER THAN {:.0} FT", to_ft(d.setup.rules.apart)), AMBER),
        Some(End::TooLow(_)) => (format!("KNOCK IT OFF. UNDER {:.0} FT", to_ft(d.setup.rules.floor)), AMBER),
        _ => ("A DRAW".into(), WHITE),
    };
    let won = d.round.ended.and_then(End::winner) == Some(YOU);
    let next = if !won { "THE SAME AGAIN" } else if d.is_last() { "THERE IS NOBODY BETTER" } else { "THE NEXT IS HARDER" };
    let more = if d.round.ended == Some(End::Held(YOU)) { format!("{:.0} SECONDS. {next}", d.round.time) } else { next.into() };
    let level = format!("LEVEL {}", d.rung().level);
    let room = right - left - 28.0;
    let fit = |words: &str, size: f32| size.min(room / Overlay::text_width(words, 1.0));
    let sizes = [fit(&words, 38.0 * k), fit(&more, 23.0 * k), 17.0 * k];
    let wide = Overlay::text_width(&words, sizes[0]).max(Overlay::text_width(&more, sizes[1])).max(Overlay::text_width(&level, sizes[2]) + 262.0 * k);
    o.panel([left - 10.0, top - 6.0], [wide + 48.0, 140.0 * k], 12.0, faded(CARD, 0.86 * solid));
    for ((words, size), (down, ink)) in [&words, &more, &level].into_iter().zip(sizes).zip([(44.0, ink), (82.0, WHITE), (114.0, QUIET)]) {
        o.text(words, [left + 14.0, top + down * k], Align::Left, size, faded(ink, solid));
    }
    totals(o, d, [left + 14.0 + Overlay::text_width(&level, sizes[2]) + 145.0 * k, top + 104.0 * k], k);
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a phone both ways up and on a television, wherever he is and wherever the circle has got to.
    #[test]
    fn the_label_and_the_arrow_keep_inside_and_clear() {
        for (glass, k) in [([13.0f32, 330.0, 487.0, 1_020.0], 1.05f32), ([143.0, 230.0, 2_194.0, 1_000.0], 2.0), ([90.0, 312.0, 1_830.0, 1_020.0], 1.0)] {
            let wide = glass[0] + glass[2];
            let (r, big) = (75.0 * k.min(1.4), 34.0 * k);
            let letters = if wide < HEIGHT { 17.0 * k } else if k > 1.0 { 20.0 * k } else { 32.0 };
            let size = [Overlay::text_width("HALO 12300 FT", letters), 1.1 * letters];
            for (cx, cy) in (0..5).flat_map(|i| (0..4).map(move |j| (0.35 + 0.075 * i as f32, 0.34 + 0.06 * j as f32))) {
                let at = [wide * cx, HEIGHT * cy];
                let circle = round(at, r + 30.0 * k, r + 30.0 * k);
                let jet = round([wide * 0.5, HEIGHT * 0.72], 150.0f32.min(0.36 * wide), 85.0);
                for turn in 0..24 {
                    let (s, c) = sin_cos(TAU * f64::from(turn) / 24.0);
                    let way = [s as f32, c as f32];
                    let middle = arrow(&circle, way, big, &glass);
                    let drawn = round(middle, 0.8 * big, 0.8 * big);
                    assert!(drawn[0] >= glass[0] - 0.1 && drawn[2] <= glass[2] + 0.1 && drawn[1] >= glass[1] - 0.1 && drawn[3] <= glass[3] + 0.1, "{drawn:?}");
                    assert!(both(&drawn, &circle) < 1.0, "{drawn:?} over {circle:?}, {glass:?}");
                    let a = label(size, middle, big, &circle, &glass, &[jet, drawn]);
                    assert!(a[0] >= glass[0] - 0.1 && a[2] <= glass[2] + 0.1 && a[1] >= glass[1] - 0.1 && a[3] <= glass[3] + 0.1, "{a:?} in {glass:?}");
                    assert!(both(&a, &circle) < 1.0 && both(&a, &jet) < 1.0, "{a:?} over {circle:?} or {jet:?}, {glass:?}");
                }
            }
        }
    }
}
