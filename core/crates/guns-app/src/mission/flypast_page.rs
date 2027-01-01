//! What a flypast puts on the screen: the same watch and time to go as a push, the speed that is asked for, and
//! the song as a ribbon with two jets on it.

use crate::hud::{AMBER, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::flypast::{CLOSE, Flypast, Over, singing};
use crate::mission::page::{DOT, View, bearing, faded, medal, row};
use crate::mission::push_page::watch;
use guns_core::V3;
use guns_core::units::{NM, to_kt};
use guns_render::overlay::{Align, HEIGHT, Overlay};

/// Room that the ribbon takes at the foot of the picture.
pub(super) const RIBBON: f32 = 96.0;
/// Metres from the fair at which two tents are two tents.
const TWO: f64 = 5_500.0;

pub(super) fn flying(o: &mut Overlay, v: &View, f: &Flypast) {
    ribbon(o, v, f);
    if f.over.is_some() {
        return;
    }
    if v.glass.is_none() { watch(o, f.clock()); }
    let away = (f.fair() - v.jet.pos).flat().length();
    if away < TWO {
        flags(o, v, f);
    }
    let from = o.mark();
    let x = o.width * 0.5;
    let (now, asked) = (to_kt(v.jet.cas), f.asked());
    if let Some(g) = &v.glass {
        crate::glass::flight_cue(o, g, &format!("HOLD {asked:.0} KNOTS"), false);
        if away > TWO {
            bearing(o, v, f.fair() + V3::UP * 30.0, &format!("{} {:.0} NM", f.show.name, (away / NM).max(1.0)));
        }
        return;
    }
    let right = (now - asked).abs() < 6.0;
    o.text("YOUR SPEED", [x - 118.0, 120.0], Align::Middle, 17.0, QUIET);
    o.text(&format!("{now:.0}"), [x - 118.0, 172.0], Align::Middle, 44.0, if right { GREEN } else { WHITE });
    o.text("ASKED FOR", [x + 118.0, 120.0], Align::Middle, 17.0, QUIET);
    o.text(&format!("{asked:.0}"), [x + 118.0, 172.0], Align::Middle, 44.0, DOT);
    let there = f.at_this_speed(v.jet).round();
    let right = o.width - SAFE;
    o.text("AT THIS SPEED", [right, 120.0], Align::Right, 17.0, QUIET);
    o.text(&format!("{:.0}:{:02.0}", (there / 60.0).floor(), there % 60.0), [right, 172.0], Align::Right, 44.0, WHITE);
    if away > TWO {
        bearing(o, v, f.fair() + V3::UP * 30.0, &format!("{} {:.0} NM", f.show.name, (away / NM).max(1.0)));
    }
    o.shade_since(from, EDGE);
}

/// Over each tent the flag it has, as large against the other as it really is.
fn flags(o: &mut Overlay, v: &View, f: &Flypast) {
    let wide = o.width;
    let from = o.mark();
    for (tent, size) in f.tents().into_iter().zip([13.0f32, 74.0]) {
        let Some((x, y)) = v.camera.project(f64::from(wide / HEIGHT), tent + V3::UP * 10.0) else { continue };
        let (x, y) = ((x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT - 10.0);
        if !(SAFE..wide - SAFE - size).contains(&x) || !(230.0..HEIGHT - 120.0).contains(&y) {
            continue;
        }
        let (top, tall) = (y - 20.0 - size * 0.9, size * 0.55);
        o.line([x, y], [x, top], 2.4, DOT);
        for i in 0..=3 {
            let at = top + tall * i as f32 / 3.0;
            o.line([x, at], [x + size, at], if size > 40.0 { 3.0 } else { 1.8 }, DOT);
        }
        o.line([x + size, top], [x + size, top + tall], 2.0, DOT);
    }
    o.shade_since(from, EDGE);
}

/// The song from its first note to its last, how much of it is sung, and where in it the jets arrive.
fn ribbon(o: &mut Overlay, v: &View, f: &Flypast) {
    let from = o.mark();
    let (left, y) = v.glass.as_ref().map_or((SAFE, HEIGHT - 34.), |g| {
        let [l, _, r, b] = g.clear(o.width);
        (l.max(o.width-r).max(SAFE), b-16.)
    });
    // The last note is short of the edge, because it is possible to miss it.
    let long = (o.width - 2.0 * SAFE) * 0.90;
    let at = |t: f64| left + long * t as f32;
    let sung = f.sung().min(1.06);
    o.line([left, y], [at(1.0), y], 3.0, faded(WHITE, 0.45));
    o.line([left, y], [at(sung), y], 8.0, DOT);
    o.line([at(1.0), y - 15.0], [at(1.0), y + 12.0], 4.0, WHITE);
    if f.over.is_none() {
        let there = f.arrives(v.jet).clamp(0.0, 1.09);
        let x = at(there);
        let ink = if (there - 1.0).abs() < 0.02 { GREEN } else { AMBER };
        // Two of them, as seen from below.
        for (dx, dy) in [(0.0, 0.0), (-17.0, 9.0)] {
            for side in [-1.0, 1.0] {
                o.line([x + dx + 9.0, y - 26.0 + dy], [x + dx - 8.0, y - 26.0 + dy + 8.0 * side], 3.4, ink);
            }
        }
    }
    let (words, done) = singing(f.song());
    // The whole line is set in small letters before it is cut in two, or the second half would begin like a sentence.
    let line = crate::words::shown(words);
    let words: &str = &line;
    // On a phone held upright a line can be longer than the ribbon: it stands in the middle then, as large as the glass allows.
    if v.glass.is_some() {
        let size = (24.*crate::glass::marks(v.glass.as_ref())).min((o.width-40.)/Overlay::text_width(words,1.).max(1.));
        let x = if o.width < HEIGHT { o.width*0.5 } else { left+Overlay::text_width(words,size)*0.5 };
        o.where_clear(|o| o.text(words,[x,y-46.],Align::Middle,size,DOT));
        o.shade_since(from, EDGE);
        return;
    }
    let size = 24.0 * ((o.width - 40.0) / Overlay::text_width(words, 24.0)).min(1.0);
    let wide = Overlay::text_width(words, size);
    let last = at(1.0) - wide - 50.0;
    let begin = if last < left { 0.5 * (o.width - wide) } else { (at(sung) - wide * done as f32).clamp(left, last) };
    let cut = (words.len() as f64 * done).round() as usize;
    let cut = (cut..=words.len()).find(|i| words.is_char_boundary(*i)).unwrap_or(words.len());
    o.text(&words[..cut], [begin, y - 24.0 - if f.over.is_none() { 22.0 } else { 0.0 }], Align::Left, size, DOT);
    // From the far end, because a space at a cut has no width of its own.
    let rest = words[cut..].trim_start();
    let gone = wide - Overlay::text_width(rest, size);
    o.text(rest, [begin + gone, y - 24.0 - if f.over.is_none() { 22.0 } else { 0.0 }], Align::Left, size, faded(WHITE, 0.7));
    o.shade_since(from, EDGE);
}

/// How it went, over the people it went over.
pub(super) fn results(o: &mut Overlay, v: &View, f: &Flypast) {
    let r = &v.run.record;
    let solid = (v.run.age as f32 / 0.6).clamp(0.0, 1.0);
    let from = o.mark();
    let late = r.late.unwrap_or(0.0);
    let by = late.abs().round().max(1.0);
    let when = if late.abs() < CLOSE {
        "ON THE LAST NOTE".to_string()
    } else {
        format!("{by:.0} SECOND{} {}", if by > 1.0 { "S" } else { "" }, if late > 0.0 { "LATE" } else { "EARLY" })
    };
    let words = match f.over.map(|(over, ..)| over) {
        Some(Over::Right) => format!("THE RIGHT TENT, {when}"),
        Some(Over::Wrong) if late.abs() < CLOSE => "THE OTHER TENT, TO THE SECOND".into(),
        Some(Over::Wrong) => format!("THE OTHER TENT, {when}"),
        _ => "NEITHER TENT".into(),
    };
    o.text(v.run.mission.title, [SAFE, 128.0], Align::Left, 52.0, faded(WHITE, solid));
    o.text(&words, [SAFE, 184.0], Align::Left, 26.0, faded(WHITE, solid));
    let (name, ink) = medal(r.medal);
    o.text(name, [SAFE, 230.0], Align::Left, 26.0, faded(ink, solid));
    if r.notes.contains(&"letter") {
        o.text("AND A LETTER ABOUT THE HEIGHT", [SAFE, 272.0], Align::Left, 20.0, faded(DOT, solid));
    }
    o.shade_since(from, EDGE);
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}
