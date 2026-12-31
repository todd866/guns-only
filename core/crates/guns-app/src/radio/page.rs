//! What is said, small and out of the way, and the name of the station when the dial is turned.

use super::Radio;
use crate::glass::Glass;
use crate::hud::{EDGE, QUIET, WHITE};
use crate::mission::page::wrapped;
use guns_core::Device;
use guns_render::overlay::{Align, HEIGHT, Overlay};

/// Where the name of the set is on glass, which a finger turns the dial with, and the foot of what is said.
fn places(wide: f32, glass: Option<Glass>) -> ([f32; 4], f32, f32) {
    let Some(g) = glass else { return ([0.0; 4], HEIGHT - 26.0, 22.0) };
    let u = HEIGHT / g.tall.max(1.0);
    let bottom = HEIGHT - (g.edges[3] + 6.0) * u;
    // Beside the thumb that steers and not under it, and clear of what else is written in the middle.
    let set = [0.5 * wide - 90.0 * u, bottom - 44.0 * u, 0.5 * wide + 90.0 * u, bottom];
    (set, set[1], 9.5 * u)
}

/// Whether a finger is on it.
pub fn on_the_set(wide: f32, glass: Option<Glass>, input: &guns_core::DeviceInput) -> bool {
    glass.is_some() && crate::glass::under(&places(wide, glass).0, wide, input)
}

pub fn draw(o: &mut Overlay, radio: &Radio, glass: Option<Glass>, device: Device, words: bool, driving: bool) {
    if !radio.is_here() {
        return;
    }
    let (set, foot, size) = places(o.width, glass);
    let (middle, from) = (0.5 * o.width, o.mark());
    if glass.is_some() {
        o.text(&format!("RADIO: {}", radio.name()), [middle, (set[1] + set[3] + size) * 0.5], Align::Middle, size, QUIET);
    }
    if let Some(name) = radio.named().filter(|_| glass.is_none() && !driving) {
        let hold = match device {
            Device::Pad => "R3 HELD, OR THE MENU,",
            Device::Remote => "THE MENU",
            _ => "HOLD C",
        };
        o.text(&format!("RADIO: {name}.  {hold} TO CHANGE"), [middle, foot], Align::Middle, size, QUIET);
    } else if let Some(said) = radio.says().filter(|_| words) {
        let line = format!("{}: {}", said.who, said.words);
        let (long, room) = (Overlay::text_width(&line, size), (o.width - 4.0 * size).min(62.0 * size));
        // Two lines are about as long as each other.
        let lines = wrapped(&line, size, if long > room { (0.58 * long).min(room) } else { room });
        for (i, line) in lines.iter().rev().enumerate() {
            o.text(line, [middle, foot - i as f32 * 1.5 * size], Align::Middle, size, WHITE);
        }
    }
    o.shade_since(from, EDGE);
}
