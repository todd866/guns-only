//! What is written over the picture: what he is asked to do, where it is, and what the button does here.

use super::errand::How;
use super::{Foot, page};
use crate::glass::Glass;
use crate::hud::{CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::page::wrapped;
use crate::scene::page::faded;
use guns_core::{Device, V3};
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub struct View<'a> {
    pub camera: &'a Camera,
    pub glass: Option<Glass>,
    pub floor: f64,
}

fn scale(glass: Option<Glass>) -> f32 {
    glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75))
}

/// Where a finger does what is written, and where it leaves the rest out: left, top, right, bottom.
pub fn places(wide: f32, glass: Option<Glass>) -> [[f32; 4]; 2] {
    let k = scale(glass);
    let foot = HEIGHT - glass.map_or(96.0, |g| (g.edges[3] + 96.0) * HEIGHT / g.tall.max(1.0));
    let half = (210.0 * k).min(0.5 * wide - 20.0);
    let main = [0.5 * wide - half, foot - 62.0 * k, 0.5 * wide + half, foot];
    let top = glass.map_or(40.0, |g| (g.edges[1] + 14.0) * HEIGHT / g.tall.max(1.0));
    let right = wide - glass.map_or(SAFE, |g| (g.edges[2] + 14.0) * HEIGHT / g.tall.max(1.0));
    [main, [right - 230.0 * k, top, right, top + 44.0 * k]]
}

pub fn draw(o: &mut Overlay, f: &Foot, v: &View) {
    let k = scale(v.glass);
    let touch = f.device == Device::Touch;
    let button = match f.device {
        Device::Pad => "Ⓐ",
        Device::Remote => "MIDDLE",
        Device::Touch => "TAP",
        _ => "SPACE",
    };
    let [main, skip] = page::places(o.width, v.glass);
    let from = o.mark();
    if let Some(g) = v.glass {
        let p = HEIGHT / g.tall.max(1.0);
        o.text("MENU", [(g.edges[0] + 20.0) * p, (g.edges[1] + 34.0) * p], Align::Left, 14.0 * p, WHITE);
    }
    pointer(o, f, v, k);
    if f.drives && !f.inside {
        let speed = (f.truck.car.vel.length() * 2.236_936).round();
        // On a phone the radio is under it.
        let at = [o.width - SAFE - 62.0 * k, HEIGHT - 70.0 * k - v.glass.map_or(0.0, |g| (g.edges[3] + 30.0) * HEIGHT / g.tall.max(1.0))];
        if !touch {
            o.text(&format!("{speed:.0}"), at, Align::Right, 46.0 * k, WHITE);
            o.text(if f.truck.hands.back { "MPH  R" } else { "MPH" }, [at[0] + 10.0 * k, at[1]], Align::Left, 17.0 * k, QUIET);
        }
    }
    o.shade_since(from, EDGE);

    // Who asks and what for, until he has set off; after that only where to.
    let new = f.leg == 0 && f.age < f.told_for();
    let called = if f.wants_the_truck() { "YOUR TRUCK" } else { &f.goal().called };
    let metres = f.left();
    let far = if metres > 950.0 { format!("{:.1} KM", metres / 1_000.0) } else { format!("{:.0} M", (metres / 5.0).round() * 5.0) };
    let head = if f.slipped_by().is_some() { "BACK TO THE GATE. HE WANTS TO SEE YOUR ID".into() } else if new { f.errand.asks.clone() } else { format!("{called}  {far}") };
    // A phone held upright has the control in the corner, and less room.
    let upright = o.width < HEIGHT;
    let size = if upright { 19.0 } else { 27.0 } * k;
    let title = if upright { 18.0 } else { 22.0 } * k;
    let room = (o.width - 2.0 * SAFE.min(0.08 * o.width)).min(860.0 * k);
    // However long the name of a place is, there is a margin on both sides of it.
    let title = title * ((room - 44.0 * k) / Overlay::text_width(&head, title).max(1.0)).min(1.0);
    let says = if new { wrapped(&f.errand.says, size, room - 40.0) } else { Vec::new() };
    let broad = says.iter().map(|l| Overlay::text_width(l, size)).fold(Overlay::text_width(&head, title), f32::max) + 44.0 * k;
    let top = v.glass.map_or(44.0, |g| (g.edges[1] + if upright { 116.0 } else { 52.0 }) * HEIGHT / g.tall.max(1.0));
    let middle = 0.5 * o.width;
    o.panel([middle - 0.5 * broad, top], [broad, 44.0 * k + says.len() as f32 * size * 1.45], 12.0, faded(CARD, 0.80));
    o.text(&head, [middle, top + 30.0 * k], Align::Middle, title, if new { QUIET } else { WHITE });
    for (i, line) in says.iter().enumerate() {
        o.text(line, [middle, top + 34.0 * k + (i as f32 + 0.85) * size * 1.45], Align::Middle, size, WHITE);
    }

    // The button, if it does anything here and he is slow enough for it.
    let words = match f.offered() {
        Some(p) if touch => Some(p.prompt.to_string()),
        Some(p) => Some(format!("{button}: {}", p.prompt)),
        None if f.drives && f.line_ahead().is_some() => Some("STOP AT THE LINE".into()),
        None if !f.drives && !f.tried.walked => Some(match f.device {
            Device::Remote => "RING: WALK. PRESSED: RUN",
            Device::Touch => "SLIDE: WALK. ALL THE WAY: RUN",
            Device::Pad => "LEFT STICK: WALK. ALL THE WAY: RUN",
            _ => "ARROWS: WALK",
        }.into()),
        None => None,
    };
    if let Some(words) = words {
        let size = (30.0 * k).min(30.0 * k * (o.width - 60.0) / Overlay::text_width(&words, 30.0 * k).max(1.0));
        let wide = Overlay::text_width(&words, size) + 48.0 * k;
        o.panel([middle - 0.5 * wide, main[1]], [wide, main[3] - main[1]], 14.0, CARD);
        o.text(&words, [middle, main[1] + 0.67 * (main[3] - main[1])], Align::Middle, size, WHITE);
    }
    // Straight to the end of it.
    let ends = match f.errand.gives {
        super::Gives::Nothing => "LEAVE IT",
        super::Gives::Step => "STRAIGHT TO THE FLIGHT",
        _ => "STRAIGHT TO THE JET",
    };
    let holding = f.hands.holding() as f32;
    let words = if touch { ends.to_string() } else { format!("HOLD {button}: {ends}") };
    // Beside the way to the menu, however narrow the glass.
    let small = (17.0 * k).min((skip[2] - v.glass.map_or(0.0, |g| (g.edges[0] + 88.0) * HEIGHT / g.tall.max(1.0)) - 24.0 * k) / Overlay::text_width(&words, 1.0));
    let long = Overlay::text_width(&words, small) + 24.0 * k;
    // Under what he is told, where that is long enough to come this far.
    let down = (0..6).map(|n| n as f32 * 0.5 * (skip[3] - skip[1])).find(|d| o.is_clear([skip[2] - long, skip[1] + d - 6.0, skip[2], skip[3] + d + 6.0])).unwrap_or(0.0);
    let skip = [skip[0], skip[1] + down, skip[2], skip[3] + down];
    o.panel([skip[2] - long, skip[1]], [long, skip[3] - skip[1]], 10.0, faded(CARD, 0.62));
    o.text(&words, [skip[2] - 12.0 * k, skip[1] + 0.64 * (skip[3] - skip[1])], Align::Right, small, if holding > 0.0 { GREEN } else { WHITE });
    if holding > 0.0 {
        o.line([skip[2] - long + 8.0, skip[3] - 4.0], [skip[2] - 8.0 - (long - 16.0) * (1.0 - holding), skip[3] - 4.0], 4.0 * k, GREEN);
    }
}

/// A mark over the next bit of the way, or at the edge of the picture on the side that it is on.
fn pointer(o: &mut Overlay, f: &Foot, v: &View, k: f32) {
    let last = f.slipped_by().is_none() && !f.wants_the_truck() && f.left() < if f.drives { 60.0 } else { 14.0 };
    let [x, z] = if last { f.goal_at() } else { f.ahead() };
    let up = if last && f.goal().how == How::Jet { 2.4 } else { 1.4 };
    mark(o, v.camera, V3 { x, y: v.floor + up, z }, k);
}

/// A mark over a place, or at the edge of the picture on the side that it is on.
pub(crate) fn mark(o: &mut Overlay, camera: &Camera, p: V3, k: f32) {
    let wide = o.width;
    let ink = faded(GREEN, 0.85);
    let shown = camera.project(f64::from(wide / HEIGHT), p).map(|(a, c)| [(a as f32 + 1.0) * 0.5 * wide, (1.0 - c as f32) * 0.5 * HEIGHT]);
    match shown.filter(|p| p[0] > 60.0 && p[0] < wide - 60.0) {
        Some([x, y]) => {
            let (y, r) = (y.clamp(150.0 * k, HEIGHT - 220.0 * k), 13.0 * k);
            o.line([x - r, y - 1.1 * r], [x, y], 4.0 * k, ink);
            o.line([x + r, y - 1.1 * r], [x, y], 4.0 * k, ink);
        }
        None => {
            let to = p - camera.eye;
            let side = if to.dot(camera.att.right()) < 0.0 { -1.0 } else { 1.0 };
            let (x, y, r) = (0.5 * wide + side * (0.5 * wide - 46.0 * k), 0.5 * HEIGHT, 15.0 * k);
            o.line([x - side * r, y - r], [x, y], 5.0 * k, ink);
            o.line([x - side * r, y + r], [x, y], 5.0 * k, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_finds_both_on_every_glass() {
        for (wide, glass) in [(1_920.0, None), (499.0, Some(Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] })), (2_337.0, Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }))] {
            let [a, b] = places(wide, glass);
            assert!(a[0] > 0.0 && a[2] < wide && a[3] < HEIGHT && b[0] > 0.0 && b[3] < a[1], "{a:?} {b:?}");
        }
    }
}
