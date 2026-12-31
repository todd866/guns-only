//! What is written over the picture: what comes next and for how long, where it is, and what is under the thing.

use super::{Practice, course::Part};
use crate::foot::page::mark;
use crate::glass::Glass;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::page::wrapped;
use crate::scene::page::faded;
use guns_core::{Device, V3};
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub struct View<'a> {
    pub camera: &'a Camera,
    pub glass: Option<Glass>,
}

const SAYS: &str = "Have a go. In through the gap, round the tail, out the side door, back here. There are plenty of them. The blue one flies itself: beat it.";

pub fn draw(o: &mut Overlay, p: &Practice, v: &View) {
    let k = v.glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75));
    let upright = o.width < HEIGHT;
    let own = &p.own;
    let middle = 0.5 * o.width;
    let from = o.mark();
    if let Some(g) = v.glass {
        let u = HEIGHT / g.tall.max(1.0);
        o.text("MENU", [(g.edges[0] + 20.0) * u, (g.edges[1] + 34.0) * u], Align::Left, 14.0 * u, WHITE);
    }
    if let Some(part) = own.part() {
        mark(o, v.camera, p.room.out(part.at()) + V3::UP * 0.25, k);
        // How far down it is, and to what. On a chest that is as wide as this, one wants to know.
        if part == Part::Land && !own.stands && !p.inside {
            let at = own.quad.pos - V3::UP * p.room.under(own.quad.pos);
            if let Some([x, y]) = v.camera.project(f64::from(o.width / HEIGHT), at).map(|(a, c)| [(a as f32 + 1.0) * middle, (1.0 - c as f32) * 0.5 * HEIGHT]) {
                let r = 9.0 * k;
                o.line([x - r, y], [x + r, y], 3.0 * k, faded(WHITE, 0.8));
                o.line([x, y - 0.5 * r], [x, y + 0.5 * r], 3.0 * k, faded(WHITE, 0.8));
            }
        }
    }
    o.shade_since(from, EDGE);

    let new = own.stands && own.run.next == 0 && own.run.mistakes == 0;
    let clock = format!("{:.1}", own.run.clock());
    let head = match own.part() {
        _ if new => String::new(),
        Some(part) => format!("{}  {clock}", part.words()),
        None if p.leads() => format!("DOWN IN {clock} SECONDS, AND FIRST"),
        None => format!("DOWN IN {clock} SECONDS. BLUE WAS FIRST"),
    };
    let size = if upright { 19.0 } else { 27.0 } * k;
    let title = if upright { 18.0 } else { 24.0 } * k;
    let room = (o.width - 2.0 * SAFE.min(0.08 * o.width)).min(860.0 * k);
    let below = match own.part() {
        _ if new => wrapped(&SAYS.to_uppercase(), size, room - 40.0),
        None if p.is_best && p.best.is_some() => vec!["THE QUICKEST SO FAR. GO UP TO GO AGAIN".to_string()],
        None => vec![format!("THE QUICKEST WAS {:.1}. GO UP TO GO AGAIN", p.best.unwrap_or(own.run.clock()))],
        _ if p.leads() => vec!["YOU LEAD".to_string()],
        _ => vec!["BLUE LEADS".to_string()],
    };
    let size = below.iter().map(|l| size * ((room - 40.0) / Overlay::text_width(l, size)).min(1.0)).fold(size, f32::min);
    let heading = if head.is_empty() { 14.0 * k } else { 44.0 * k };
    let broad = below.iter().map(|l| Overlay::text_width(l, size)).fold(Overlay::text_width(&head, title), f32::max) + 44.0 * k;
    let top = v.glass.map_or(44.0, |g| (g.edges[1] + if upright { 116.0 } else { 52.0 }) * HEIGHT / g.tall.max(1.0));
    o.panel([middle - 0.5 * broad, top], [broad, heading + below.len() as f32 * size * 1.45], 12.0, faded(CARD, 0.80));
    o.text(&head, [middle, top + 30.0 * k], Align::Middle, title, if own.is_over() { GREEN } else { WHITE });
    for (i, line) in below.iter().enumerate() {
        o.text(line, [middle, top + heading - 10.0 * k + (i as f32 + 0.85) * size * 1.45], Align::Middle, size, WHITE);
    }

    // Broken, and here it is again.
    let foot = HEIGHT - v.glass.map_or(110.0, |g| (g.edges[3] + 40.0) * HEIGHT / g.tall.max(1.0));
    let fresh = 1.0 - (own.run.since as f32 / 0.9).clamp(0.0, 1.0);
    if fresh > 0.0 {
        o.text("ANOTHER ONE", [middle, foot - 130.0 * k], Align::Middle, 34.0 * k, faded(AMBER, 2.0 * fresh));
    }
    let hints: &[&str] = match p.device {
        _ if own.run.next > 0 || own.run.clock() > 6.0 => &[],
        Device::Pad if own.by_hand => &["LEFT STICK: LEAN. RIGHT TRIGGER: LIFT", "HALF WAY HOLDS IT UP"],
        Device::Pad => &["LEFT STICK: GO. LET GO: STOP", "RIGHT STICK: TURN, UP AND DOWN"],
        Device::Remote => &["RING: GO THAT WAY. LET GO: STOP", "MIDDLE: UP. PLAY / PAUSE: DOWN"],
        Device::Touch => &["SLIDE AND HOLD: GO THAT WAY. LIFT: STOP"],
        _ if own.by_hand => &["ARROWS: LEAN. W S: LIFT", "HALF WAY HOLDS IT UP"],
        _ => &["ARROWS: GO. LET GO: STOP", "A D: TURN. W S: UP AND DOWN"],
    };
    if hints.is_empty() {
        return;
    }
    let small = 24.0 * k;
    let long = hints.iter().map(|l| Overlay::text_width(l, small)).fold(0.0, f32::max);
    let small = small * ((o.width - 60.0) / long).min(1.0);
    let wide = (long + 44.0 * k).min(o.width - 16.0);
    let tall = small * 1.5 * hints.len() as f32 + 18.0 * k;
    o.panel([middle - 0.5 * wide, foot - tall], [wide, tall], 12.0, CARD);
    for (i, line) in hints.iter().enumerate() {
        o.text(line, [middle, foot - tall + 6.0 * k + small * 1.5 * (i as f32 + 0.78)], Align::Middle, small, if i == 0 { WHITE } else { QUIET });
    }
}
