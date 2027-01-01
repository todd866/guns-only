//! Where the game opens, and where a flight ends: a line about it and what comes next, over a live picture of where he is.
//! What is on it is decided in app.rs. There is never nothing to do, and the first line is lit.

use crate::glass::Glass;
use crate::mission::page::wrapped;
use crate::sheet::{self, Icon};
use guns_core::{Device, DeviceInput};
use guns_render::overlay::{Align, HEIGHT, Overlay};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// One aircraft against another, again and again.
    Dogfight,
    /// Straight into a vehicle on the ground in Alaska.
    Drive,
    /// In the jet, with nobody to fight and nothing that has to be done.
    Free,
    Explore,
    Return,
    /// On from the step of a day he is at. The last step is the way home.
    On,
    Home,
    NextDay,
    Again,
    /// The page of everything else there is to do, plus aircraft, weather and time of day.
    Else,
    Settings,
    /// After the first flight: land, go to the main menu, or stay up.
    Land,
    Ramp,
    Stay,
}

impl Next {
    fn words(self) -> &'static str {
        match self {
            Next::Dogfight => "DOGFIGHT",
            Next::Explore => "EXPLORE THE BASE",
            Next::Return => "BACK TO EXPLORING",
            Next::Drive => "FREE DRIVE",
            Next::Free => "FREE FLIGHT",
            Next::On => "ON WITH THE DAY",
            Next::Home => "DRIVE HOME",
            Next::NextDay => "NEXT DAY",
            Next::Again => "AGAIN",
            Next::Else => "FLY AND MORE",
            Next::Settings => "SETTINGS",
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

/// How tall the words over the lines are, and how far one line of them is below another: beside its own units, and on glass.
fn words_over(front: &Front, wide: f32, glass: Option<Glass>) -> (f32, f32, Vec<String>) {
    let (size, room) = match glass {
        Some(g) => (13.0 * g.unit(), rows(wide, glass)[1] - 2.0 * 16.0 * g.unit()),
        None => (28.0, rows(wide, glass)[1] - 2.0 * 30.0),
    };
    (size, 1.5 * size, wrapped(&front.line, size, room))
}

/// The left of the lines, and how wide they are: where the pause page has its own, so that one menu is the other.
fn rows(wide: f32, glass: Option<Glass>) -> [f32; 2] {
    match glass {
        Some(g) => {
            let [left, _, right, _] = g.clear(wide);
            let across = (right - left).min(320.0 * g.unit());
            [(left + right - across) * 0.5, across]
        }
        None => {
            let (left, across) = crate::hud::pause_card(wide);
            [left + 16.0, across - 32.0]
        }
    }
}

/// Where each line is, in overlay units: left, top, right and bottom.
pub fn places(front: &Front, wide: f32, glass: Option<Glass>) -> Vec<[f32; 4]> {
    let n = front.all.len();
    let ([left, across], (_, apart, over)) = (rows(wide, glass), words_over(front, wide, glass));
    let over = apart * over.len() as f32;
    let (top, bottom, most, least) = match glass {
        // Inside the card's own edge, which is round the words and the lines.
        Some(g) => {
            let ([_, top, _, bottom], u) = (g.clear(wide), g.unit());
            (top + 14.0 * u + over, bottom - 4.0 * u, 56.0 * u, 44.5 * u)
        }
        None => (120.0 + over, HEIGHT - 100.0, 66.0, 0.0),
    };
    // Two beside each other when a phone lies on its side and there are too many for one column.
    let columns = if (bottom - top) / (n.max(1) as f32) < least && wide > HEIGHT { 2 } else { 1 };
    let down = n.div_ceil(columns).max(1);
    let tall = ((bottom - top) / down as f32).clamp(least, most);
    let first = top + ((bottom - top - tall * down as f32) * 0.5).max(0.0);
    let (left, across) = if columns == 2 { let g = glass.map_or([0.0, 0.0, wide, HEIGHT], |g| g.clear(wide)); (g[0], (g[2] - g[0]) * 0.5) } else { (left, across) };
    (0..n).map(|i| {
        let (l, t) = (left + (i / down) as f32 * across, first + (i % down) as f32 * tall);
        [l, t, l + across, t + tall]
    }).collect()
}

/// The picture that stands for a line.
fn icon(next: Next) -> Icon {
    match next {
        Next::Dogfight | Next::Free | Next::Land => Icon::Jet,
        Next::Drive | Next::Home => Icon::Car,
        Next::Explore => Icon::People,
        Next::On => Icon::Flag,
        Next::Settings => Icon::Settings,
        Next::Again => Icon::Restart,
        Next::Stay => Icon::Resume,
        Next::NextDay => Icon::Sun,
        Next::Else => Icon::MapPin,
        Next::Return | Next::Ramp => Icon::Back,
    }
}

/// The line that a finger is on.
pub fn touched(front: &Front, wide: f32, glass: Option<Glass>, input: &DeviceInput) -> Option<usize> {
    places(front, wide, glass).iter().position(|p| crate::glass::under(p, wide, input))
}

pub fn draw(o: &mut Overlay, front: &Front, glass: Option<Glass>, device: Device) {
    let places = places(front, o.width, glass);
    let Some(first) = places.first() else { return };
    let (size, apart, lines) = words_over(front, o.width, glass);
    let u = glass.map_or(1.0, |g| g.unit());
    // On glass a row is its own, with a gap to the next. On a card for a pad they are plain, and the lit one is gold.
    let (round, gap, side, pad) = if glass.is_some() { (10.0 * u, 3.0 * u, 13.0 * u, 16.0 * u) } else { (16.0, 0.0, 30.0, 14.0) };
    let [l, t, r, b] = places.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, q| [a[0].min(q[0]), a[1].min(q[1]), a[2].max(q[2]), a[3].max(q[3])]);
    let head = apart * lines.len() as f32 + 0.8 * size;
    sheet::card(o, [l - round, t - head - gap], [r - l + 2.0 * round, b - t + head + gap + if glass.is_some() { gap } else { round }]);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [l + pad, t - 0.65 * size - (lines.len() - 1 - i) as f32 * apart], Align::Left, size, sheet::WHITE);
    }
    for (i, ([l, t, r, b], next)) in places.iter().zip(&front.all).enumerate() {
        let area = [*l, t + gap, *r, b - gap];
        if glass.is_some() {
            sheet::touch(o, area);
        }
        // A finger needs no place in the list.
        let ink = sheet::row(o, area, i == front.lit && device != Device::Touch);
        sheet::icon(o, icon(*next), [l + if glass.is_some() { 11.0 * u } else { pad }, (area[1] + area[3] - side) * 0.5], side, ink);
        let (words, from) = (next.words(), pad + side + if glass.is_some() { 8.0 * u } else { 16.0 });
        let most = if glass.is_some() { 11.5 * u } else { 26.0 };
        let size = most * ((first[2] - first[0] - from - pad) / Overlay::text_width(words, most).max(1.0)).min(1.0);
        o.text(words, [l + from, sheet::middle(area, size)], Align::Left, size, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_every_screen_and_a_finger_finds_each_line() {
        let front = Front { line: "GUNS ONLY".into(), all: vec![Next::Dogfight, Next::Drive, Next::Free, Next::Explore, Next::Else, Next::Settings, Next::Again, Next::Stay], lit: 0, over: false };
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
