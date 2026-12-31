//! What every course has on the screen: the clock, one hint at a time, and what stands there at the finish.

use crate::glass::{Glass, under};
use crate::hud::{CARD, EDGE, GREEN, QUIET, WHITE};
use crate::menu::Reader;
use crate::scene::page::faded;
use guns_core::{Device, DeviceInput, button};
use guns_render::overlay::{Align, HEIGHT, Overlay};

/// The size of things, for a television and for a phone.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub k: f32,
    /// Overlay units that are kept free above and below.
    pub top: f32,
    pub foot: f32,
}

impl Room {
    pub fn new(wide: f32, glass: Option<Glass>) -> Room {
        let Some(g) = glass else { return Room { k: 1.0, top: 44.0, foot: 70.0 } };
        let u = HEIGHT / g.tall.max(1.0);
        Room { k: (u * 0.52).clamp(1.0, 1.75), top: (g.edges[1] + if wide < HEIGHT { 70.0 } else { 14.0 }) * u, foot: (g.edges[3] + 40.0) * u }
    }
}

/// 83.4 as 1:23.4.
pub fn clock(seconds: f64) -> String {
    let tenths = (seconds * 10.0) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// The clock, and how far before or behind the best run at the last gate. Gives how high it is.
pub fn head(o: &mut Overlay, room: &Room, seconds: f64, against: Option<f64>) -> f32 {
    let (k, middle) = (room.k, 0.5 * o.width);
    let from = o.mark();
    o.text(&clock(seconds), [middle, room.top + 30.0 * k], Align::Middle, 34.0 * k, WHITE);
    if let Some(d) = against {
        let words = format!("{}{:.1}", if d < 0.0 { "-" } else { "+" }, d.abs());
        o.text(&words, [middle, room.top + 60.0 * k], Align::Middle, 22.0 * k, if d < 0.0 { GREEN } else { QUIET });
    }
    o.shade_since(from, EDGE);
    72.0 * k
}

/// Seconds that each hint is there.
pub const HINT: f64 = 4.5;

/// The one that is up, so many seconds after the first of them went up.
pub fn hint<'a>(all: &[&'a str], since: f64) -> Option<&'a str> {
    if since < 0.0 { None } else { all.get((since / HINT) as usize).copied() }
}

/// One or two lines at the foot of the picture.
pub fn say(o: &mut Overlay, room: &Room, words: &str) {
    let k = room.k;
    let size = 25.0 * k;
    let lines = crate::mission::page::wrapped(words, size, o.width - 120.0);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(0.0, f32::max) + 48.0 * k;
    let tall = size * 1.5 * lines.len() as f32 + 20.0 * k;
    let (middle, top) = (0.5 * o.width, HEIGHT - room.foot - tall);
    o.panel([middle - 0.5 * broad, top], [broad, tall], 12.0, CARD);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [middle, top + 6.0 * k + size * 1.5 * (i as f32 + 0.78)], Align::Middle, size, WHITE);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Again,
    Menu,
}

/// How it went, and what now. Again is lit, so one press of anything is another go.
#[derive(Clone, Debug)]
pub struct Finish {
    pub seconds: f64,
    /// The best before this one.
    pub before: Option<f64>,
    lit: Choice,
    age: f64,
    reader: Reader,
}

/// Whoever is still steering when he gets there has chosen nothing by it.
const DEAF: f64 = 0.9;

impl Finish {
    pub fn new(seconds: f64, before: Option<f64>) -> Finish {
        Finish { seconds, before, lit: Choice::Again, age: 0.0, reader: Reader::default() }
    }

    /// Once for each picture. `wide` is the overlay's.
    pub fn read(&mut self, input: &DeviceInput, wide: f32, dt: f64) -> Option<Choice> {
        self.age += dt;
        let presses = self.reader.read(input);
        if self.age < DEAF {
            return None;
        }
        if Device::from_u32(input.device) == Device::Touch {
            let hit = [Choice::Again, Choice::Menu].into_iter().zip(boxes(wide)).find(|(_, area)| under(area, wide, input));
            return hit.filter(|_| input.pressed & button::A != 0).map(|(c, _)| c);
        }
        if presses.left || presses.up {
            self.lit = Choice::Again;
        }
        if presses.right || presses.down {
            self.lit = Choice::Menu;
        }
        if presses.back { Some(Choice::Menu) } else { presses.choose.then_some(self.lit) }
    }
}

const TALL: f32 = 380.0;

fn card(wide: f32) -> [f32; 4] {
    let half = (0.5 * wide - 30.0).min(330.0);
    let top = 0.5 * (HEIGHT - TALL) - 40.0;
    [0.5 * wide - half, top, 0.5 * wide + half, top + TALL]
}
/// Again and the menu: left, top, right, bottom.
fn boxes(wide: f32) -> [[f32; 4]; 2] {
    let [l, _, r, b] = card(wide);
    let part = (r - l - 60.0) * 0.5;
    [[l + 20.0, b - 110.0, l + 20.0 + part, b - 20.0], [r - 20.0 - part, b - 110.0, r - 20.0, b - 20.0]]
}

pub fn finish(o: &mut Overlay, title: &str, f: &Finish) {
    let [l, t, r, b] = card(o.width);
    let middle = 0.5 * (l + r);
    let fit = |words: &str, size: f32| size * ((r - l - 40.0) / Overlay::text_width(words, size)).min(1.0);
    o.panel([l, t], [r - l, b - t], 16.0, CARD);
    o.text(title, [middle, t + 46.0], Align::Middle, fit(title, 24.0), QUIET);
    let best = f.before.is_none_or(|was| f.seconds < was);
    o.text(&clock(f.seconds), [middle, t + 140.0], Align::Middle, 78.0, if best { GREEN } else { WHITE });
    if let Some(was) = f.before {
        let gap = format!("{:+.1}",f.seconds-was);
        o.text(&gap,[middle,t+200.],Align::Middle,32.,if best { GREEN } else { QUIET });
    } else {
        // Chequered finish stripe on a first run.
        for col in 0..12 {
            let x = middle + (col as f32 - 6.)*13.;
            o.panel([x,t+174.+(col%2) as f32*13.],[13.,13.],0.,WHITE);
        }
    }
    for ((choice, words), [l, t, r, b]) in [(Choice::Again, "AGAIN"), (Choice::Menu, "MENU")].into_iter().zip(boxes(o.width)) {
        let lit = choice == f.lit;
        o.panel([l, t], [r - l, b - t], 12.0, if lit { faded(GREEN, 0.9) } else { faded(WHITE, 0.12) });
        o.text(words, [0.5 * (l + r), 0.5 * (t + b) + 11.0], Align::Middle, 30.0, if lit { [0.0, 0.03, 0.01, 1.0] } else { WHITE });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_is_another_go() {
        for device in [Device::Pad, Device::Remote, Device::Keyboard] {
            let mut f = Finish::new(100.0, None);
            let press = DeviceInput { device: device as u32, pressed: button::A | button::CLICK, keys_pressed: guns_core::key::ENTER, ..Default::default() };
            assert_eq!(f.read(&press, 1920.0, 0.1), None, "too soon to be meant");
            assert_eq!(f.read(&press, 1920.0, 1.0), Some(Choice::Again));
            f.read(&DeviceInput { pressed: button::RIGHT, keys_pressed: guns_core::key::RIGHT, ..press }, 1920.0, 0.1);
            assert_eq!(f.read(&press, 1920.0, 0.1), Some(Choice::Menu));
        }
        let mut f = Finish::new(100.0, None);
        let [l, t, r, b] = boxes(1920.0)[0];
        let at = [(l + r) / 1920.0 - 1.0, 1.0 - (t + b) / HEIGHT];
        assert_eq!(f.read(&DeviceInput { device: Device::Touch as u32, pressed: button::A, touch: at, ..Default::default() }, 1920.0, 1.0), Some(Choice::Again));
    }

    #[test]
    fn times_read_as_times() {
        assert_eq!([0.0, 9.96, 60.0, 183.44].map(clock), ["0:00.0", "0:09.9", "1:00.0", "3:03.4"]);
        assert_eq!((hint(&["A", "B"], 5.0), hint(&["A", "B"], 9.1), hint(&["A"], -1.0)), (Some("B"), None, None));
    }
}
