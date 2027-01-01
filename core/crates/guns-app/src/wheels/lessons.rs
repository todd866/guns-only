//! The controls of driving, learned by using them. On a first drive one strip at the bottom, in the look of the strip of cars:
//! the key caps of whatever is in hand, each with one word. First GO, BRAKE and STEER; six seconds after they are done, CAR and
//! MAP; then VIEW and HORN. Each goes when it has been done for a second, never more than three are shown at once, and what is
//! done is kept in the save. When nothing has been pressed for twenty seconds they come back, for whoever has put it down and
//! forgotten it.

use super::cars;
use crate::sheet;
use crate::hud::{QUIET, WHITE};

const GOLD: [f32; 4] = [0.96, 0.78, 0.28, 0.95];
use guns_core::Device;
use guns_render::overlay::{Align, Overlay};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Go,
    Brake,
    Steer,
    Car,
    Map,
    View,
    Horn,
}

pub const ALL: [Lesson; 7] = [Lesson::Go, Lesson::Brake, Lesson::Steer, Lesson::Car, Lesson::Map, Lesson::View, Lesson::Horn];

/// What is shown together, in order, and how many of each row there are.
const ROWS: [[Lesson; 3]; 3] = [[Lesson::Go, Lesson::Brake, Lesson::Steer], [Lesson::Car, Lesson::Map, Lesson::Car], [Lesson::View, Lesson::Horn, Lesson::View]];
const IN_A_ROW: [usize; 3] = [3, 2, 2];

/// Seconds between one row going and the next coming.
pub const GAP: f64 = 6.0;
/// Seconds nothing is pressed before they come back.
pub const FORGOT: f64 = 20.0;
/// Seconds each has to be done for.
pub const HELD: f64 = 1.0;

impl Lesson {
    fn bit(self) -> u8 {
        1 << self as u8
    }

    /// Whether there is anything to say about it on this device: a remote and a thumb have no horn, only a pad and keys change
    /// the view, and on glass CAR and MAP are buttons with those words on them, always there.
    pub fn has(self, device: Device) -> bool {
        match self {
            Lesson::Horn | Lesson::View => matches!(device, Device::Pad | Device::Keyboard),
            Lesson::Car | Lesson::Map => device != Device::Touch,
            _ => true,
        }
    }

    /// What is on its cap, and whether an arrow is drawn for it.
    pub fn cap(self, device: Device) -> (&'static str, bool) {
        match (self, device) {
            (Lesson::Go, Device::Pad) => ("RT", false),
            (Lesson::Go, Device::Keyboard) => ("W", false),
            (Lesson::Go, Device::Remote) => ("CLICK", false),
            (Lesson::Go, Device::Touch) => ("+", false),
            (Lesson::Brake, Device::Pad) => ("LT", false),
            (Lesson::Brake, Device::Keyboard) => ("S", false),
            (Lesson::Brake, Device::Remote) => ("PLAY", false),
            (Lesson::Brake, Device::Touch) => ("-", false),
            (Lesson::Steer, Device::Pad) => ("STICK", false),
            (Lesson::Steer, Device::Keyboard) => ("A D", false),
            (Lesson::Steer, Device::Remote) => ("RING", false),
            (Lesson::Steer, Device::Touch) => ("SLIDE", false),
            (Lesson::Go | Lesson::Brake | Lesson::Steer, Device::None) => ("", false),
            (Lesson::Car, _) => cars::caps(device)[0],
            (Lesson::Map, _) => cars::caps(device)[1],
            (Lesson::View, Device::Pad) => ("R3", false),
            (Lesson::View, _) => ("C", false),
            (Lesson::Horn, Device::Pad) => ("X", false),
            (Lesson::Horn, _) => ("H", false),
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Lesson::Go => "GO",
            Lesson::Brake => "BRAKE",
            Lesson::Steer => "STEER",
            Lesson::Car => "CAR",
            Lesson::Map => "MAP",
            Lesson::View => "VIEW",
            Lesson::Horn => "HORN",
        }
    }

    /// Done by a press, and so at once. The rest are done by holding or moving for a second.
    fn by_press(self) -> bool {
        matches!(self, Lesson::Car | Lesson::Map | Lesson::View | Lesson::Horn)
    }
}

/// What somebody has learned at the wheel, and what is being shown now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lessons {
    /// Each lesson done, one bit each. Kept in the save.
    pub done: u8,
    /// The row whose turn it is: nought to two, and three when every row is done.
    row: u8,
    /// Seconds left before the next row comes.
    wait: f64,
    /// Seconds each lesson of the row has been done for.
    held: [f64; 3],
    /// Seconds since anything was pressed.
    idle: f64,
    /// The rows have come back because nothing was pressed, and which of them has been done again.
    again: bool,
    redone: u8,
}

impl Default for Lessons {
    fn default() -> Lessons {
        Lessons { done: 0, row: 0, wait: 0.0, held: [0.0; 3], idle: 0.0, again: false, redone: 0 }
    }
}

/// The lessons of a row that this device has.
fn row(row: usize, device: Device) -> impl Iterator<Item = (usize, Lesson)> {
    ROWS[row][..IN_A_ROW[row]].iter().copied().enumerate().filter(move |(_, l)| l.has(device))
}

/// Only the bits of lessons there are.
pub fn kept(done: u8) -> u8 {
    done & ((1 << ALL.len() as u8) - 1)
}

impl Lessons {
    /// From the save. The row is found again from what is done, so that nothing already learned is asked for twice.
    pub fn saved(done: u8) -> Lessons {
        let done = kept(done);
        let all = |r: usize| ROWS[r][..IN_A_ROW[r]].iter().all(|l| done & l.bit() != 0);
        Lessons { done, row: (0..3).find(|r| !all(*r)).unwrap_or(3) as u8, ..Lessons::default() }
    }

    /// The row whose lessons are the ones in play.
    fn here(&self) -> usize {
        (self.row as usize).min(2)
    }

    fn bits(&self) -> u8 {
        if self.again { self.redone } else { self.done }
    }

    /// What the strip shows now, from the left: at most three, and nothing while the next row waits.
    pub fn shown(&self, device: Device) -> impl Iterator<Item = Lesson> + '_ {
        let (here, bits) = (self.here(), self.bits());
        let waiting = self.wait > 0.0 || self.row > 2;
        row(here, device).filter(move |(_, l)| !waiting && bits & l.bit() == 0).map(|(_, l)| l)
    }

    pub fn showing(&self, device: Device) -> bool {
        self.shown(device).next().is_some()
    }

    /// How far the first lesson on the strip is from done, 0 to 1.
    pub fn part(&self, device: Device) -> f64 {
        let here = self.here();
        match self.shown(device).next() {
            Some(first) => row(here, device).find(|(_, l)| *l == first).map_or(0.0, |(n, _)| self.held[n] / HELD),
            None => 0.0,
        }
    }

    /// Whether anything was learned since the save was written.
    pub fn learned(&self, saved: u8) -> bool {
        self.done != kept(saved)
    }

    /// Once for each tick, while driving. `doing` says what is being done now: a pedal held, the wheel turned, or a press
    /// since the last tick. `pressed` says anything at all was pressed since the last tick.
    pub fn watch(&mut self, doing: [bool; 7], pressed: bool, device: Device, dt: f64) {
        self.idle = if pressed { 0.0 } else { self.idle + dt };
        if self.wait > 0.0 {
            self.wait -= dt;
            if self.wait > 0.0 {
                return;
            }
            (self.wait, self.held) = (0.0, [0.0; 3]);
        }
        if !self.again && self.row > 2 && self.idle >= FORGOT && !pressed {
            // Nothing has been pressed for a while: they come back from the first, and each goes again when it has been done.
            (self.again, self.redone, self.row, self.held) = (true, 0, 0, [0.0; 3]);
        }
        if self.row > 2 {
            return;
        }
        let here = self.row as usize;
        let bits = self.bits();
        for (n, lesson) in row(here, device) {
            if bits & lesson.bit() != 0 {
                continue;
            }
            if !doing[lesson as usize] {
                continue;
            }
            // A press is over at once, so it counts as the whole second.
            self.held[n] += if lesson.by_press() { HELD } else { dt };
            if self.held[n] >= HELD {
                if self.again {
                    self.redone |= lesson.bit();
                } else {
                    self.done |= lesson.bit();
                }
                self.held[n] = 0.0;
            }
        }
        let bits = self.bits();
        if row(here, device).any(|(_, l)| bits & l.bit() == 0) {
            return;
        }
        // The row is done. The next comes after a pause, unless there is nothing in it for this device.
        self.held = [0.0; 3];
        if here < 2 && row(here + 1, device).any(|(_, l)| bits & l.bit() == 0) {
            (self.row, self.wait) = (self.row + 1, GAP);
        } else if self.again && here < 2 {
            self.row += 1;
        } else {
            (self.again, self.redone, self.row) = (false, 0, 3);
        }
    }
}

/// A stick seen from above, a ring with a thumb on it, or a thumb on glass: what steers.
fn steerer(o: &mut Overlay, on: &str, [x, y]: [f32; 2], k: f32) {
    let ink = [0.02, 0.05, 0.08, 1.0];
    match on {
        "STICK" => {
            o.ring([x - 4.0 * k, y + 3.0 * k], 7.5 * k, 2.2 * k, ink);
            o.line([x - 2.0 * k, y + 1.0 * k], [x + 7.0 * k, y - 6.0 * k], 2.2 * k, ink);
            o.ring([x + 8.5 * k, y - 7.5 * k], 3.5 * k, 2.2 * k, ink);
        }
        "RING" => {
            o.ring([x, y], 9.5 * k, 2.2 * k, ink);
            o.line([x - 4.0 * k, y], [x + 4.0 * k, y], 2.2 * k, ink);
        }
        "SLIDE" => {
            o.ring([x, y], 3.5 * k, 2.6 * k, ink);
            o.line([x - 13.0 * k, y], [x - 6.0 * k, y], 2.2 * k, ink);
            o.line([x + 6.0 * k, y], [x + 13.0 * k, y], 2.2 * k, ink);
        }
        _ => {}
    }
}

/// How tall this strip is, before `k`.
const TALL: f32 = 118.0;

/// How wide the place of one cap and its word is.
fn place(k: f32, lesson: Lesson, device: Device) -> f32 {
    let (on, _) = lesson.cap(device);
    (crate::sheet::cap_width(on, 1.5 * k) + 40.0 * k).max(Overlay::text_width(lesson.word(), 28.0 * k) + 48.0 * k)
}

/// The strip of what is to be learned: caps as large as a finger, each with one word under it, on a panel only as wide as
/// they are. It takes the same place as the strip of cars in `band`. `part` is how far the first of them is from done.
/// Nothing is drawn when there is nothing to show.
pub fn draw(o: &mut Overlay, band: [f32; 4], dials: f32, glass: bool, lessons: &Lessons, device: Device, part: f64) {
    let shown: Vec<Lesson> = lessons.shown(device).collect();
    if shown.is_empty() {
        return;
    }
    let strip = cars::layout(band, dials, glass, Device::Touch);
    let k = strip.k;
    let tall = TALL * k;
    let wide: f32 = shown.iter().map(|l| place(k, *l, device)).sum::<f32>() + 16.0 * k;
    let (x0, y0) = (strip.mid - 0.5 * wide, if glass { strip.box_[1] } else { strip.box_[3] - tall });
    sheet::card(o, [x0, y0], [wide, tall]);
    let mut x = x0 + 8.0 * k;
    for (n, lesson) in shown.iter().enumerate() {
        let room = place(k, *lesson, device);
        let (on, cross) = lesson.cap(device);
        let cap = crate::sheet::cap_width(on, 1.5 * k);
        let left = x + 0.5 * (room - cap);
        // The one being done now fills with gold from below.
        if n == 0 && part > 0.0 {
            let full = (part as f32).min(1.0) * 62.0 * k;
            o.panel([left - 6.0 * k, y0 + 72.0 * k - full], [cap + 12.0 * k, full], 8.0 * k, [GOLD[0], GOLD[1], GOLD[2], 0.5]);
        }
        crate::sheet::cap(o, [left, y0 + 10.0 * k], 1.5 * k, on, cross);
        if matches!(on, "STICK" | "RING" | "SLIDE") {
            steerer(o, on, [left + 0.5 * cap, y0 + 40.0 * k], 1.5 * k);
        }
        o.text(lesson.word(), [x + 0.5 * room, y0 + 108.0 * k], Align::Middle, 28.0 * k, WHITE);
        if n + 1 < shown.len() {
            o.line([x + room, y0 + 30.0 * k], [x + room, y0 + 86.0 * k], 1.5 * k, QUIET);
        }
        x += room;
    }
}

/// What each control does at the wheel, for the pause page: what is on its cap, whether an arrow is drawn, and the word.
/// A remote already has its own picture with words, and a thumb has the caps on the glass.
pub fn card(device: Device) -> &'static [(&'static str, bool, &'static str)] {
    match device {
        Device::Pad => &[
            ("L STICK", false, "STEER"), ("RT", false, "GO"), ("LT", false, "BRAKE"), ("Y", false, "CAR"), ("UP", true, "MAP"),
            ("X", false, "HORN"), ("LB", false, "BACK ON THE ROAD"), ("R3", false, "VIEW"), ("A", false, "GET OUT"), ("R STICK", false, "LOOK"),
        ],
        _ => &[
            ("A D", false, "STEER"), ("W", false, "GO"), ("S", false, "BRAKE"), ("Z X", false, "CAR"),
            ("TAB", false, "MAP"), ("H", false, "HORN"), ("R", false, "BACK ON THE ROAD"), ("C", false, "VIEW"), ("ENTER", false, "GET OUT"),
        ],
    }
}

/// A pad seen from above, as most of them are laid out: a stick over the cross on the left, the four buttons over the other
/// stick on the right.
fn pad(o: &mut Overlay, [cx, cy]: [f32; 2], k: f32) {
    let ink = [0.78, 0.86, 0.94, 0.75];
    let body = [0.19, 0.27, 0.36, 1.0];
    for x in [-82.0, 46.0] {
        o.panel([cx + x * k, cy - 53.0 * k], [36.0 * k, 9.0 * k], 4.5 * k, ink);
    }
    // The body, and a grip under each hand.
    o.panel([cx - 100.0 * k, cy - 40.0 * k], [200.0 * k, 66.0 * k], 33.0 * k, body);
    for x in [-96.0, 56.0] {
        o.panel([cx + x * k, cy + 4.0 * k], [40.0 * k, 44.0 * k], 20.0 * k, body);
    }
    for [x, y] in STICKS {
        o.ring([cx + x * k, cy + y * k], 12.0 * k, 2.4 * k, ink);
        o.ring([cx + x * k, cy + y * k], 5.0 * k, 2.0 * k, ink);
    }
    for (dx, dy) in [(0.0, -10.0), (0.0, 10.0), (-10.0, 0.0), (10.0, 0.0)] {
        o.line([cx + CROSS[0] * k, cy + CROSS[1] * k], [cx + (CROSS[0] + dx) * k, cy + (CROSS[1] + dy) * k], 7.0 * k, ink);
    }
    for ([dx, dy], letter) in BUTTONS {
        let at = [cx + (62.0 + dx) * k, cy + (-10.0 + dy) * k];
        o.ring(at, 8.5 * k, 2.0 * k, ink);
        if !o.by_place {
            crate::diagram::draw_face_letter(o, at, 7.0 * k, letter, WHITE);
        }
    }
}

const STICKS: [[f32; 2]; 2] = [[-62.0, -10.0], [30.0, 14.0]];
const CROSS: [f32; 2] = [-30.0, 14.0];
/// Where each button is from the middle of the four, which is how a thumb knows them.
const BUTTONS: [([f32; 2], &str); 4] = [([0.0, -17.0], "Y"), ([-17.0, 0.0], "X"), ([17.0, 0.0], "B"), ([0.0, 17.0], "A")];

/// The controls of the wheel on the pause page: a pad with words beside it, or the keys as caps, each with one word. It
/// fills `room`, left, top, right and bottom, and is left out when there is not room for words large enough for a couch.
pub fn controls_card(o: &mut Overlay, device: Device, [left, top, right, bottom]: [f32; 4]) -> bool {
    let rows = card(device);
    // The words stand in one column beside the caps.
    let caps = rows.iter().map(|(on, ..)| crate::sheet::cap_width(on, 1.0)).fold(0.0f32, f32::max);
    let wide = caps + 14.0 + rows.iter().map(|(_, _, word)| Overlay::text_width(word, 24.0)).fold(0.0f32, f32::max) + 40.0;
    let tall = rows.len() as f32 * 46.0 + if device == Device::Pad { 140.0 } else { 20.0 };
    let k = ((right - left) / wide).min((bottom - top) / tall).min(1.0);
    // Twenty-four of these units are twenty-four pixels on a television: no smaller than four fifths of that.
    if k < 0.8 {
        return false;
    }
    let (x, y) = (left + ((right - left) - wide * k) * 0.5, top + ((bottom - top) - tall * k) * 0.5);
    sheet::card(o, [x, y], [wide * k, tall * k]);
    let mut at = y + 12.0 * k;
    if device == Device::Pad {
        pad(o, [x + wide * k * 0.5, at + 56.0 * k], k);
        at += 126.0 * k;
    }
    for &(on, cross, word) in rows {
        crate::sheet::cap(o, [x + 20.0 * k, at], k, on, cross);
        o.text(word, [x + (20.0 + caps + 14.0) * k, at + 29.5 * k], Align::Left, 24.0 * k, WHITE);
        at += 46.0 * k;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(lessons: &mut Lessons, device: Device, doing: [bool; 7], pressed: bool, for_: f64) {
        for _ in 0..(for_120th(for_)) {
            lessons.watch(doing, pressed, device, 1.0 / 120.0);
        }
    }

    /// The picture of a pad has its buttons where the other picture of one has them: A nearest the player, B to its right.
    #[test]
    fn the_buttons_are_where_a_thumb_finds_them() {
        let at = |name: &str| BUTTONS.iter().find(|(_, n)| *n == name).unwrap().0;
        assert!(at("A")[1] > 0.0 && at("Y")[1] < 0.0 && at("B")[0] > 0.0 && at("X")[0] < 0.0);
        let apart = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        assert!(STICKS.iter().all(|s| apart(*s, CROSS) > 24.0), "the cross stands clear of both sticks");
    }

    fn for_120th(for_: f64) -> usize {
        (for_ * 120.0) as usize
    }

    fn names(lessons: &Lessons, device: Device) -> Vec<Lesson> {
        lessons.shown(device).collect()
    }

    fn one(lesson: Lesson) -> [bool; 7] {
        let mut doing = [false; 7];
        doing[lesson as usize] = true;
        doing
    }

    #[test]
    fn a_new_driver_is_shown_go_brake_and_steer_and_each_goes_after_a_second() {
        for device in [Device::Keyboard, Device::Pad, Device::Remote, Device::Touch] {
            let mut lessons = Lessons::default();
            assert_eq!(names(&lessons, device), [Lesson::Go, Lesson::Brake, Lesson::Steer]);
            seconds(&mut lessons, device, one(Lesson::Go), true, 0.9);
            assert_eq!(names(&lessons, device).len(), 3, "too soon on {device:?}");
            seconds(&mut lessons, device, one(Lesson::Go), true, 0.2);
            assert_eq!(names(&lessons, device), [Lesson::Brake, Lesson::Steer]);
            seconds(&mut lessons, device, one(Lesson::Brake), true, 1.1);
            seconds(&mut lessons, device, one(Lesson::Steer), true, 1.1);
            assert!(!lessons.showing(device), "the next row waits on {device:?}");
            if device == Device::Touch {
                // CAR and MAP are buttons with those words on them: nothing more to say.
                seconds(&mut lessons, device, [false; 7], false, 8.0);
                assert!(!lessons.showing(device));
                continue;
            }
            assert!(lessons.wait > 0.0);
            seconds(&mut lessons, device, [false; 7], false, 5.5);
            assert!(!lessons.showing(device), "six seconds, not five");
            seconds(&mut lessons, device, [false; 7], false, 0.6);
            assert_eq!(names(&lessons, device), [Lesson::Car, Lesson::Map]);
        }
    }

    #[test]
    fn car_and_map_go_by_the_press_and_view_and_horn_only_where_there_are_any() {
        for device in [Device::Keyboard, Device::Pad, Device::Remote] {
            let mut lessons = Lessons::saved(0b111);
            assert_eq!(names(&lessons, device), [Lesson::Car, Lesson::Map]);
            seconds(&mut lessons, device, one(Lesson::Car), true, 0.1);
            assert_eq!(names(&lessons, device), [Lesson::Map]);
            seconds(&mut lessons, device, one(Lesson::Map), true, 0.1);
            let last = if matches!(device, Device::Keyboard | Device::Pad) { vec![Lesson::View, Lesson::Horn] } else { vec![] };
            seconds(&mut lessons, device, [false; 7], false, 6.2);
            assert_eq!(names(&lessons, device), last, "on {device:?}");
            for lesson in last {
                seconds(&mut lessons, device, one(lesson), true, 0.1);
            }
            assert!(!lessons.showing(device), "never again on {device:?}");
            let all = if matches!(device, Device::Keyboard | Device::Pad) { 0b111_1111 } else { 0b11_111 };
            assert_eq!(lessons.done, all);
            assert_eq!(Lessons::saved(lessons.done).done, all);
            assert!(!Lessons::saved(lessons.done).showing(device), "asked again on {device:?}");
        }
    }

    #[test]
    fn they_come_back_after_twenty_seconds_of_nothing_and_go_again_when_done() {
        let mut lessons = Lessons::saved(0b111_1111);
        seconds(&mut lessons, Device::Pad, [false; 7], false, 19.5);
        assert!(!lessons.showing(Device::Pad));
        seconds(&mut lessons, Device::Pad, [false; 7], false, 0.6);
        assert_eq!(names(&lessons, Device::Pad), [Lesson::Go, Lesson::Brake, Lesson::Steer]);
        // What was learned is kept: only the showing of it came back.
        assert_eq!(lessons.done, 0b111_1111);
        let rows: [&[Lesson]; 3] = [&[Lesson::Go, Lesson::Brake, Lesson::Steer], &[Lesson::Car, Lesson::Map], &[Lesson::View, Lesson::Horn]];
        for row in rows {
            assert_eq!(names(&lessons, Device::Pad), row.to_vec());
            for lesson in row {
                seconds(&mut lessons, Device::Pad, one(*lesson), true, 1.1);
            }
            assert!(!lessons.showing(Device::Pad), "the next row waits");
            seconds(&mut lessons, Device::Pad, [false; 7], false, 6.2);
        }
        assert!(!lessons.showing(Device::Pad));
        assert_eq!(lessons.done, 0b111_1111);
        // A press at any time keeps them away.
        seconds(&mut lessons, Device::Pad, [false; 7], true, 30.0);
        assert!(!lessons.showing(Device::Pad));
    }

    #[test]
    fn nothing_learned_is_lost_or_claimed_by_a_damaged_line() {
        assert_eq!(kept(0b1111_1111), 0b111_1111);
        assert_eq!(Lessons::saved(0b1010_0000).done, 0b10_0000);
        assert!(Lessons::saved(0).learned(0b1));
        assert!(!Lessons::saved(0b11).learned(0b11));
    }
}
