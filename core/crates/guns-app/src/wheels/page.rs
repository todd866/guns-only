//! What is written over the picture: how fast, and the first few things to try.

use super::Wheels;
use crate::glass::Glass;
use crate::hud::{EDGE, QUIET, SAFE, WHITE};
use crate::teach::sofa::{self, Sofa, Who};
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub struct View<'a> {
    pub glass: Option<Glass>,
    pub sofa: &'a Sofa,
    pub time: f64,
}

/// Miles an hour in a metre a second.
const MPH: f64 = 2.236_936;

pub fn draw(o: &mut Overlay, w: &Wheels, v: &View) {
    let k = v.glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75));
    let edges = v.glass.map_or([SAFE, 60.0], |g| { let p = HEIGHT / g.tall.max(1.0); [(g.edges[2] + 20.0) * p, (g.edges[3] + 24.0) * p] });
    let from = o.mark();
    if let Some(g) = v.glass {
        let p = HEIGHT / g.tall.max(1.0);
        o.text("MENU", [(g.edges[0] + 20.0) * p, (g.edges[1] + 34.0) * p], Align::Left, 14.0 * p, WHITE);
    }
    // In the seat there are dials.
    if !w.inside {
        let right = o.width - edges[0];
        let foot = HEIGHT - edges[1] - if v.glass.is_some() { 110.0 * k } else { 0.0 };
        let speed = (w.car.vel.length() * MPH).round();
        o.text(&format!("{speed:.0}"), [right - 62.0 * k, foot], Align::Right, 46.0 * k, WHITE);
        o.text(if w.hands.back { "MPH  R" } else { "MPH" }, [right - 52.0 * k, foot], Align::Left, 17.0 * k, QUIET);
    }
    o.shade_since(from, EDGE);
    let who = Who { place: 0, device: w.device, plain: false, comfort: &Default::default(), scale: k };
    let top = if v.glass.is_some() { 150.0 } else { 60.0 };
    sofa::draw(o, v.sofa, &who, v.time, [o.width * 0.5, top]);
}
