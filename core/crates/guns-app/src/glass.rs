//! The game on a phone: words large enough to read at arm's length, lines far enough apart for a finger,
//! and nothing under a notch, whichever way it is held. What the finger does in the air is in hands.rs.
//!
//! A phone's own unit is the point, about a sixth of a millimetre. Everything here is laid out in points
//! and drawn in the overlay's units.

use crate::helo_play::HeloPlay;
use crate::hud::{Shown, words};
use crate::runway::Landing;
use guns_core::math::wrap_tau;
use guns_core::units::{to_deg, to_ft, to_kt};
use guns_core::{Device, DeviceInput};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// The glass that is being touched, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub tall: f32,
    /// What the notch, the round corners and the home bar need: left, top, right, bottom.
    pub edges: [f32; 4],
}

/// The most height a line of a menu takes, and the least that a finger can hit without care.
const LINE: f32 = 56.0;
const LEAST: f32 = 44.0;
const MARGIN: f32 = 14.0;
/// Between the two halves of a wide menu.
const GAP: f32 = 12.0;

pub const FIRST_HINT: &str = "SLIDE A THUMB ANYWHERE TO FLY";
pub const NEXT_HINT: &str = "LIFT TO LEVEL. TAP FOR THE MENU";

const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.68, 0.78, 1.0];
const GREEN: Ink = [0.10, 1.0, 0.22, 0.95];
const AMBER: Ink = [1.0, 0.45, 0.04, 1.0];
const EDGE: Ink = [0.0, 0.02, 0.03, 0.8];
const CARD: Ink = [0.004, 0.010, 0.020, 0.80];

/// A box in overlay units: left, top, right, bottom.
type Area = [f32; 4];

impl Glass {
    /// Overlay units in a point.
    fn unit(&self) -> f32 {
        HEIGHT / self.tall.max(1.0)
    }

    /// Where words may go on a picture this many units wide.
    fn clear(&self, wide: f32) -> Area {
        let (u, [left, top, right, bottom]) = (self.unit(), self.edges);
        [(left + MARGIN) * u, (top + MARGIN) * u, wide - (right + MARGIN) * u, HEIGHT - (bottom + MARGIN) * u]
    }

    /// The lines of a menu, down one column, or two when the phone lies on its side or is a small one.
    pub fn lines(&self, wide: f32, count: usize) -> Vec<Area> {
        let [left, top, right, bottom] = self.clear(wide);
        // Side by side as well when one column would leave too little for a finger.
        let columns = if wide > HEIGHT || (bottom - top) / (count as f32) < LEAST * self.unit() { 2 } else { 1 };
        let (down, gaps) = (count.div_ceil(columns), (columns - 1) as f32);
        let u = self.unit();
        let tall = (LINE * u).min((bottom - top) / down as f32);
        let across = ((right - left - GAP * u * gaps) / columns as f32).min(320.0 * u);
        let start = (left + right - across * columns as f32 - GAP * u * gaps) * 0.5;
        let first = (top + bottom - tall * down as f32) * 0.5;
        (0..count)
            .map(|i| {
                let (x, y) = (start + (i / down) as f32 * (across + GAP * u), first + (i % down) as f32 * tall);
                [x, y, x + across, y + tall]
            })
            .collect()
    }

    /// The line of a menu that a finger is on.
    pub fn line_at(&self, wide: f32, count: usize, input: &DeviceInput) -> Option<usize> {
        let (x, y) = ((input.touch[0] + 1.0) * 0.5 * wide, (1.0 - input.touch[1]) * 0.5 * HEIGHT);
        self.lines(wide, count).iter().position(|[l, t, r, b]| (*l..*r).contains(&x) && (*t..*b).contains(&y))
    }
}

/// Speed, heading and height along the top, out of the way of the thumbs and of the land ahead.
pub fn numbers(o: &mut Overlay, s: &Shown, g: &Glass, ink: Ink) {
    let (u, jet) = (g.unit(), &s.frame.player);
    let [left, top, right, _] = g.clear(o.width);
    let foot = top + 14.0 * u;
    let number = |o: &mut Overlay, words: &str, unit: &str, at: f32, align: Align| {
        let (big, small) = (14.0 * u, 7.5 * u);
        let wide = Overlay::text_width(words, big) + 5.0 * u;
        let start = if align == Align::Right { at - wide - Overlay::text_width(unit, small) } else { at };
        o.text(words, [start, foot], Align::Left, big, ink);
        o.text(unit, [start + wide, foot], Align::Left, small, ink);
    };
    number(o, &format!("{:.0}", to_kt(jet.cas)), "KT", left, Align::Left);
    number(o, &format!("{:.0}", (to_ft(jet.pos.y) / 10.0).round() * 10.0), "FT", right, Align::Right);
    let heading = to_deg(wrap_tau(jet.att.forward().heading())).round() as i32 % 360;
    o.text(&format!("{heading:03}"), [(left + right) * 0.5, foot], Align::Middle, 14.0 * u, ink);

    // Power, as a bar under the speed: past the notch is afterburner.
    let (y, long) = (foot + 10.0 * u, 60.0 * u);
    o.line([left, y], [left + long, y], u, [ink[0], ink[1], ink[2], 0.45]);
    o.line([left + long * 0.5, y - 3.0 * u], [left + long * 0.5, y + 3.0 * u], u, ink);
    let power = left + long * (jet.power as f32 * 0.5).clamp(0.0, 1.0);
    o.line([left, y], [power, y], 3.0 * u, if jet.power > 1.0 { AMBER } else { ink });
}

/// A few small words under the heading.
pub fn under_heading(o: &mut Overlay, g: &Glass, words: &str, ink: Ink) {
    let u = g.unit();
    let [left, top, right, _] = g.clear(o.width);
    o.text(words, [(left + right) * 0.5, top + 30.0 * u], Align::Middle, 8.0 * u, ink);
}

/// How a landing went, and that a tap is for another.
pub fn landed(o: &mut Overlay, g: &Glass, device: Device, landing: &Landing, bad: bool) {
    done(o, g, landing.reason, Some(landing.grade), words::again(device), if bad { AMBER } else { GREEN });
}

/// A card in the middle: what happened, a number if there is one, and what a tap does.
pub fn done(o: &mut Overlay, g: &Glass, words: &str, grade: Option<u32>, next: &str, ink: Ink) {
    let u = g.unit();
    let [left, top, right, bottom] = g.clear(o.width);
    let more = if grade.is_some() { 48.0 } else { 0.0 };
    let (centre, half, tall) = ((left + right) * 0.5, (150.0 * u).min((right - left) * 0.5), (72.0 + more) * u);
    let head = (top + bottom - tall) * 0.5;
    o.panel([centre - half, head], [2.0 * half, tall], 12.0 * u, CARD);
    let mut line = |words: &str, foot: f32, most: f32, ink: Ink| {
        let size = (most * u).min((2.0 * half - 24.0 * u) / Overlay::text_width(words, 1.0));
        o.text(words, [centre, head + foot * u], Align::Middle, size, ink);
    };
    line(words, 28.0, 12.0, ink);
    if let Some(grade) = grade {
        line(&format!("{grade}"), 76.0, 34.0, WHITE);
    }
    line(next, 56.0 + more, 11.0, WHITE);
}

/// Speed and height of the helicopter along the top, with the torque under the speed.
pub fn helicopter(o: &mut Overlay, s: &Shown, g: &Glass, helo: &HeloPlay) {
    let (u, from) = (g.unit(), o.mark());
    let [left, top, right, _] = g.clear(o.width);
    let (aircraft, foot) = (&s.frame.player, top + 14.0 * u);
    let speed = format!("{:.0} KT", to_kt(aircraft.vel.flat().length()));
    let height = format!("{:.0} FT UP", to_ft(helo.flight.helo.height.max(0.0)));
    o.text(&speed, [left, foot], Align::Left, 13.0 * u, WHITE);
    o.text(&height, [right, foot], Align::Right, 13.0 * u, WHITE);
    let (y, long) = (foot + 10.0 * u, 60.0 * u);
    let torque = (aircraft.power / helo.flight.helo.torque_limit()) as f32;
    o.line([left, y], [left + long, y], u, QUIET);
    o.line([left, y], [left + long * torque.clamp(0.0, 1.1), y], 3.0 * u, if torque > 1.0 { AMBER } else { WHITE });
    o.shade_since(from, EDGE);
}

/// A passing message, under the numbers.
pub fn note(o: &mut Overlay, g: &Glass, words: &str, ink: Ink) {
    let (u, from) = (g.unit(), o.mark());
    let [left, top, right, _] = g.clear(o.width);
    let size = (12.0 * u).min((right - left) / Overlay::text_width(words, 1.0));
    o.text(words, [(left + right) * 0.5, top + 58.0 * u], Align::Middle, size, ink);
    o.shade_since(from, EDGE);
}

pub fn title(o: &mut Overlay, s: &Shown, g: &Glass) {
    let (u, from) = (g.unit(), o.mark());
    let [left, top, right, bottom] = g.clear(o.width);
    let centre = (left + right) * 0.5;
    let name = "GUNS ONLY";
    let size = (38.0 * u).min((right - left) * 0.9 / Overlay::text_width(name, 1.0));
    o.text(name, [centre, top + (bottom - top) * 0.30], Align::Middle, size, WHITE);
    o.text(words::start(s.device), [centre, top + (bottom - top) * 0.80], Align::Middle, 14.0 * u, GREEN);
    o.shade_since(from, EDGE);
}

pub fn pause(o: &mut Overlay, s: &Shown, g: &Glass) {
    let u = g.unit();
    let choices = s.menu.choices();
    let gap = 3.0 * u;
    for (i, (choice, [l, t, r, b])) in choices.iter().zip(g.lines(o.width, choices.len())).enumerate() {
        o.panel([l, t + gap], [r - l, b - t - 2.0 * gap], 10.0 * u, CARD);
        // A finger needs no place in the menu. A controller does.
        let lit = i == s.menu.item && s.device != Device::Touch;
        let words = words::choice(*choice, s);
        let size = (11.5 * u).min((r - l - 32.0 * u) / Overlay::text_width(&words, 1.0));
        o.text(&words, [l + 16.0 * u, (t + b + size) * 0.5], Align::Left, size, if lit { GREEN } else { WHITE });
    }
}

pub fn controls(o: &mut Overlay, s: &Shown, g: &Glass) {
    let (u, wide) = (g.unit(), o.width);
    let [left, top, right, bottom] = g.clear(wide);
    let rows = words::controls(s.device, s.helo.is_some());
    let centre = (left + right) * 0.5;
    // Side by side when the phone lies down, and one above the other when it stands.
    let stacked = wide < HEIGHT;
    let step = (if stacked { 52.0 } else { 34.0 } * u).min((bottom - top - 20.0 * u) / rows.len() as f32);
    let half = (300.0 * u).min((right - left) * 0.5);
    let tall = step * rows.len() as f32 + 20.0 * u;
    let head = (top + bottom - tall) * 0.5;
    o.panel([centre - half, head], [2.0 * half, tall], 12.0 * u, CARD);
    let size = 10.0 * u;
    for (i, (control, what)) in rows.iter().enumerate() {
        let y = head + 10.0 * u + i as f32 * step;
        if stacked {
            o.text(control, [centre, y + step * 0.38], Align::Middle, size, WHITE);
            o.text(what, [centre, y + step * 0.38 + 17.0 * u], Align::Middle, size, QUIET);
        } else {
            o.text(control, [centre - 10.0 * u, y + (step + size) * 0.5], Align::Right, size, WHITE);
            o.text(what, [centre + 10.0 * u, y + (step + size) * 0.5], Align::Left, size, QUIET);
        }
    }
}

pub fn credits(o: &mut Overlay, g: &Glass) {
    let u = g.unit();
    let [left, top, right, bottom] = g.clear(o.width);
    let wide = right - left - 24.0 * u;
    // As large as fits.
    let mut size = 9.0 * u;
    let mut lines = words::credits(size, wide);
    while size > 4.0 * u && lines.len() as f32 * size * 1.7 > bottom - top - 20.0 * u {
        size *= 0.95;
        lines = words::credits(size, wide);
    }
    let tall = lines.len() as f32 * size * 1.7 + 20.0 * u;
    let head = (top + bottom - tall) * 0.5;
    o.panel([left, head], [right - left, tall], 12.0 * u, CARD);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [left + 12.0 * u, head + 10.0 * u + (i as f32 + 0.8) * size * 1.7], Align::Left, size, WHITE);
    }
}

/// How large the numbers on the climb lines are.
pub fn small(g: Option<&Glass>) -> f32 {
    g.map_or(14.0, |g| 8.0 * g.unit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phones held both ways: points across and down, and what the browser says to keep clear.
    const PHONES: [(f32, f32, [f32; 4]); 6] = [
        (844.0, 390.0, [47.0, 0.0, 47.0, 21.0]),
        (390.0, 844.0, [0.0, 47.0, 0.0, 34.0]),
        (956.0, 380.0, [62.0, 0.0, 62.0, 21.0]),
        (440.0, 760.0, [0.0, 0.0, 0.0, 34.0]),
        (667.0, 331.0, [0.0; 4]),
        (375.0, 553.0, [0.0; 4]),
    ];

    #[test]
    fn every_line_is_large_enough_for_a_finger_and_clear_of_the_notch() {
        for (across, tall, edges) in PHONES {
            let g = Glass { tall, edges };
            let u = g.unit();
            for count in [4, 8, 12] {
                for [l, t, r, b] in g.lines(across * u, count) {
                    assert!((b - t) / u >= 44.0 && (r - l) / u > 150.0, "{across} x {tall}, {count}: {}", (b - t) / u);
                    assert!(l / u >= edges[0] && t / u >= edges[1] && r / u <= across - edges[2] && b / u <= tall - edges[3]);
                }
            }
        }
    }

    #[test]
    fn a_finger_finds_the_line_it_is_on_and_nothing_beside_the_menu() {
        for (across, tall, edges) in PHONES {
            let g = Glass { tall, edges };
            let wide = across * g.unit();
            for (i, [l, t, r, b]) in g.lines(wide, 8).into_iter().enumerate() {
                let touch = [(l + r) / wide - 1.0, 1.0 - (t + b) / HEIGHT];
                assert_eq!(g.line_at(wide, 8, &DeviceInput { touch, ..Default::default() }), Some(i));
            }
            assert_eq!(g.line_at(wide, 8, &DeviceInput { touch: [-0.99, 0.99], ..Default::default() }), None);
        }
    }
}
