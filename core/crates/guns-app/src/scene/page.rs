//! What a scene writes over the picture: what is being said, and nothing else that could be looked at instead.
//!
//! The operator's line is the instrument that all of this is flown by. It stands in one place, in the middle and low, and
//! grows as she counts: the last thing said is large and bright, and what came before it is still there to be read.

use super::voice::Voice;
use super::{Scene, hover};
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, Shown, WHITE};
use crate::mission::page::wrapped;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

pub(crate) fn faded(ink: Ink, by: f32) -> Ink {
    [ink[0], ink[1], ink[2], ink[3] * by.clamp(0.0, 1.0)]
}

pub fn draw(o: &mut Overlay, scene: &Scene, s: &Shown) {
    // Large enough for a television across a room, and for a phone at arm's length.
    let k = s.glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75));
    let foot = HEIGHT - s.glass.map_or(76.0, |g| (g.edges[3] + 16.0) * HEIGHT / g.tall.max(1.0));
    let top = operator(o, scene.voice(), k, foot);
    others(o, scene.voice(), k, top - 22.0 * k);
    if let Scene::Hover(h) = scene {
        square(o, h, k);
    }
}

/// As few lines as fit, and about as long as each other: no word is left alone on the last.
pub(crate) fn balanced(words: &str, size: f32, wide: f32) -> Vec<String> {
    let mut best = wrapped(words, size, wide);
    let most = best.len();
    for step in 1..=9 {
        let next = wrapped(words, size, wide * (1.0 - 0.055 * step as f32));
        if next.len() > most {
            break;
        }
        best = next;
    }
    best
}

/// Returns the top of what it drew.
pub(crate) fn operator(o: &mut Overlay, voice: &Voice, k: f32, foot: f32) -> f32 {
    let (large, small) = (46.0 * k, 26.0 * k);
    let Some((last, before)) = voice.hers.split_last() else { return foot - large - 44.0 * k };
    let centre = o.width * 0.5;
    let widest = o.width - 2.0 * SAFE;
    // A long sentence is a sentence and not a number: smaller, and on as many lines as it needs.
    let short = last.text.len() <= 22;
    let size = if short { large } else { 30.0 * k };
    let lines = balanced(&last.text, size, widest.min(1_150.0 * k) - 80.0);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(0.0, f32::max);
    let gone: String = before.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
    let trail = Overlay::text_width(&gone, small);
    let wide = broad.max(trail).max(260.0 * k) + 84.0 * k;
    let row = size * 1.45;
    let tall = 34.0 * k + row * lines.len() as f32 + small * 1.7;
    let top = foot - tall;
    o.panel([centre - wide * 0.5, top], [wide, tall], 14.0, faded(CARD, 0.94));
    // What she has already said, quieter, above it: how the gap has been closing.
    let head = if gone.is_empty() { voice.operator().to_string() } else { gone };
    o.text(&head, [centre, top + small * 1.55], Align::Middle, small * if before.is_empty() { 0.62 } else { 1.0 }, QUIET);
    // Each number arrives like a breath: it is there at once, and settles.
    let fresh = 1.0 - (last.age as f32 / 0.35).clamp(0.0, 1.0);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre, top + small * 1.7 + 14.0 * k + row * (i as f32 + 0.72)], Align::Middle, size * (1.0 + 0.05 * fresh), WHITE);
    }
    top
}

/// Whoever else is speaking, above her and smaller.
pub(crate) fn others(o: &mut Overlay, voice: &Voice, k: f32, foot: f32) {
    let Some((said, age, left)) = &voice.other else { return };
    let solid = (*age as f32 / 0.2).min(*left as f32 / 0.4).clamp(0.0, 1.0);
    let (centre, size) = (o.width * 0.5, 23.0 * k);
    let lines = balanced(&said.text, size, (o.width - 2.0 * SAFE).min(900.0 * k) - 60.0);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(Overlay::text_width(&said.who, size * 0.66), f32::max) + 60.0 * k;
    let tall = size * (1.5 * lines.len() as f32 + 1.7);
    o.panel([centre - broad * 0.5, foot - tall], [broad, tall], 10.0, faded(CARD, 0.75 * solid));
    o.text(&said.who, [centre, foot - tall + size * 1.05], Align::Middle, size * 0.62, faded(QUIET, solid));
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre, foot - tall + size * (2.35 + 1.5 * i as f32)], Align::Middle, size, faded(WHITE, solid));
    }
}

/// The square from above, as the people on the sled see it: a guest is not left wondering which way is back.
fn square(o: &mut Overlay, h: &hover::Hover, k: f32) {
    if h.outcome.is_some() || h.t <= 0.0 {
        return;
    }
    let from = o.mark();
    let (half, middle) = (34.0 * k, [o.width - SAFE - 90.0 * k, SAFE + 90.0 * k]);
    let ink = if h.is_inside() { GREEN } else { AMBER };
    for i in 0..4 {
        let corner = |i: usize| [middle[0] + if i % 4 < 2 { half } else { -half }, middle[1] + if (i + 1) % 4 < 2 { half } else { -half }];
        o.line(corner(i), corner(i + 1), 2.4 * k, ink);
    }
    let scale = half / hover::HALF as f32;
    let most = 78.0 * k;
    let at = [middle[0] + (h.off[1] as f32 * scale).clamp(-most, most), middle[1] - (h.off[0] as f32 * scale).clamp(-most, most)];
    o.ring(at, 5.0 * k, 6.0 * k, WHITE);
    o.text(&format!("{:.0}", h.inside.floor()), [middle[0], middle[1] + 118.0 * k], Align::Middle, 30.0 * k, WHITE);
    o.shade_since(from, EDGE);
}
