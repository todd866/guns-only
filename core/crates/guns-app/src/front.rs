//! Where the game opens, and where a flight ends: a line about it and what comes next, over a live picture of where he is.
//! What is on it is decided in app.rs. There is never nothing to do, and the first line is lit.

use crate::glass::Glass;
use crate::hud::{CARD, EDGE, GREEN, QUIET, WHITE};
use crate::mission::page::wrapped;
use guns_core::{Device, DeviceInput};
use guns_render::overlay::{Align, HEIGHT, Overlay};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// One aircraft against another, again and again.
    Dogfight,
    /// Straight into the air, with sensible defaults.
    Fly,
    /// Straight into a vehicle on the ground in Alaska.
    Drive,
    Explore,
    Return,
    /// Gravel rally stage over Hatcher Pass against the clock.
    Rally,
    /// Helicopter winch rescue, with sensible defaults.
    Rescue,
    /// Fly a pod into the asteroid mine. Native only.
    Mine,
    MineLink,
    /// On from the step of a day he is at. The last step is the way home.
    On,
    Home,
    NextDay,
    Again,
    /// The page of everything else there is to do, plus aircraft, weather and time of day.
    Else,
    /// After the first flight: land, go to the main menu, or stay up.
    Land,
    Ramp,
    Stay,
}

impl Next {
    fn words(self) -> &'static str {
        match self {
            Next::Dogfight => "DOGFIGHT",
            Next::Fly => "FLY",
            Next::Explore => "EXPLORE THE BASE",
            Next::Return => "BACK TO EXPLORING",
            Next::Drive => "DRIVE",
            Next::Rally => "RALLY",
            Next::Rescue => "RESCUE",
            Next::Mine => "MINE",
            Next::MineLink => "MINE LINK",
            Next::On => "ON WITH THE DAY",
            Next::Home => "DRIVE HOME",
            Next::NextDay => "NEXT DAY",
            Next::Again => "AGAIN",
            Next::Else => "SOMETHING ELSE",
            Next::Land => "LAND IT",
            Next::Ramp => "MAIN MENU",
            Next::Stay => "STAY UP HERE",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    pub line: String,
    pub all: Vec<Next>,
    pub lit: usize,
    /// A flight has just ended, and its picture stands still.
    pub over: bool,
}

/// Where each line is, in overlay units: left, top, right and bottom.
pub fn places(front: &Front, wide: f32, glass: Option<Glass>) -> Vec<[f32; 4]> {
    let n = front.all.len();
    let [left, bottom, across, row] = frame(wide, glass, n);
    if let Some(g) = glass {
        let [_, top, right, _] = g.clear(wide);
        if bottom - row * (n as f32) < top + 42.0 * g.unit() && wide > HEIGHT {
            let down = n.div_ceil(2);
            let gap = 10.0 * g.unit();
            let width = across.min((right - left - gap) * 0.5);
            return (0..n).map(|i| {
                let l = left + (i / down) as f32 * (width + gap);
                let t = bottom - (down - i % down) as f32 * row;
                [l, t, l + width, t + row]
            }).collect();
        }
    }
    (0..n).map(|i| { let t = bottom - (n - i) as f32 * row; [left, t, left + across, t + row] }).collect()
}

/// The left and the foot of the list, how wide it is, and how high a line. Low and to the left, where the picture has least to show.
fn frame(wide: f32, glass: Option<Glass>, n: usize) -> [f32; 4] {
    let Some(g) = glass else { return [110.0, HEIGHT - 90.0, 620.0, 58.0] };
    let (u, [left, top, right, bottom]) = (g.unit(), g.clear(wide));
    let room = bottom - top - 48.0 * u;
    let row = (room / n.max(1) as f32).clamp(44.5 * u, 50.0 * u);
    [left, bottom - 6.0 * u, (right - left).min(340.0 * u), row]
}

/// The line that a finger is on.
pub fn touched(front: &Front, wide: f32, glass: Option<Glass>, input: &DeviceInput) -> Option<usize> {
    places(front, wide, glass).iter().position(|p| crate::glass::under(p, wide, input))
}

pub fn draw(o: &mut Overlay, front: &Front, glass: Option<Glass>, device: Device) {
    let [left, _, across, row] = frame(o.width, glass, front.all.len());
    let u = glass.map_or(2.2, |g| g.unit());
    let (places, pad) = (places(front, o.width, glass), 14.0 * u);
    let size = 14.0 * u;
    let room = glass.map_or(o.width - 2.0 * left, |g| { let [l, _, r, _] = g.clear(o.width); r - l });
    let lines = wrapped(&front.line, size, room - pad);
    let top = places.first().map_or(HEIGHT, |p| p[1]);
    let from = o.mark();
    for (i, line) in lines.iter().rev().enumerate() {
        o.text(line, [left + 2.0 * u, top - 16.0 * u - i as f32 * 1.5 * size], Align::Left, size, WHITE);
    }
    o.shade_since(from, EDGE);
    for (i, ([l, t, r, b], next)) in places.iter().zip(&front.all).enumerate() {
        let lit = i == front.lit;
        o.panel([*l, *t + 2.0 * u], [across.min(r - l), row - 4.0 * u], 6.0 * u, CARD);
        // A finger needs no place in the list, and sees which is meant for most people all the same.
        if lit {
            o.line([l + 7.0 * u, t + 0.30 * row], [l + 7.0 * u, b - 0.30 * row], 2.4 * u, GREEN);
        }
        let ink = if lit || device == Device::Touch { WHITE } else { QUIET };
        let words = if glass.is_none() && *next == Next::Drive && front.all.contains(&Next::Explore) { "DRIVE  1-2 PLAYERS" } else { next.words() };
        o.text(words, [l + pad + 4.0 * u, 0.5 * (t + b) + 0.5 * 12.0 * u], Align::Left, 12.0 * u, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_every_screen_and_a_finger_finds_each_line() {
        let front = Front { line: "GUNS ONLY".into(), all: vec![Next::Explore, Next::Dogfight, Next::Fly, Next::Drive, Next::Rally, Next::Rescue, Next::Mine, Next::Else], lit: 0, over: false };
        let phone = |tall, edges| Some(Glass { tall, edges });
        for (display, glass) in [((1920, 1080), None), ((1280, 960), None), ((780, 1688), phone(844.0, [0.0, 47.0, 0.0, 34.0])), ((1688, 780), phone(390.0, [47.0, 0.0, 47.0, 21.0])), ((750, 1106), phone(553.0, [0.0; 4]))] {
            let mut o = Overlay::new(display);
            draw(&mut o, &front, glass, Device::Touch);
            let [l, t, r, b] = o.bounds();
            assert!(l >= 0.0 && t >= 0.0 && r <= display.0 as f32 && b <= display.1 as f32, "{display:?} {:?}", o.bounds());
            for (i, [l, t, r, b]) in places(&front, o.width, glass).into_iter().enumerate() {
                if let Some(g) = glass {
                    assert!((b - t) / g.unit() >= 44.0, "{display:?}: row too small {}", (b - t) / g.unit());
                }
                let touch = [(l + r) / o.width - 1.0, 1.0 - (t + b) / HEIGHT];
                assert_eq!(touched(&front, o.width, glass, &DeviceInput { touch, ..Default::default() }), Some(i));
            }
        }
    }
}
