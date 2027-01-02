//! The controls of driving, said once, when they are wanted, one at a time and small: a key and a word at the foot.
//!
//! Whoever drives off, turns and slows by themselves is told nothing. GO is said to somebody who has sat still for three
//! seconds, STEER to somebody who has driven on and never turned, BRAKE the first time the car is going fast, and VIEW and HORN
//! much later, on a first drive. Each goes as soon as it has been done, or after six seconds, and is not said again: what is
//! known is kept in the save. GO alone comes back, for somebody who stands still and presses everything else. CAR and MAP are
//! the two caps in the corner: they stay until both have been used, and from then on are there when the car stands still.
//! All of it is on the pause page at any time.

use super::cars;
use crate::sheet;
use crate::hud::WHITE;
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

/// What may be said at the foot, the most wanted first. The other two are the caps in the corner.
const SAID: [Lesson; 5] = [Lesson::Go, Lesson::Steer, Lesson::Brake, Lesson::View, Lesson::Horn];

/// Seconds the car stands still before GO is said, and seconds of pressing other things before it is said again.
pub const STILL: f64 = 3.0;
/// Seconds of driving on without once turning.
pub const STRAIGHT: f64 = 6.0;
/// Metres a second: fast enough to want the brake.
pub const FAST: f64 = 16.0;
/// Seconds of driving before the view and the horn are worth a word.
pub const LATER: [f64; 2] = [45.0, 90.0];
/// Seconds one of them stays if it is not done, and seconds until another may come.
pub const SHOWN: f64 = 6.0;
pub const GAP: f64 = 8.0;
/// Seconds each has to be done for.
pub const HELD: f64 = 1.0;
/// Seconds the corner takes to come or to go, and seconds on the move before it goes.
const FADE: f64 = 0.5;
const AWAY: f64 = 2.0;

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

/// What is being done at the wheel, once for each tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Doing {
    /// A pedal held, the wheel turned, or a press since the last tick, in the order of [`ALL`].
    pub what: [bool; 7],
    /// Anything at all was pressed since the last tick.
    pub pressed: bool,
    /// Metres a second over the ground.
    pub speed: f64,
    /// Something else has the foot of the picture, so nothing can be said there.
    pub busy: bool,
}

/// What somebody has learned at the wheel, and what is being said now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lessons {
    /// Each lesson done or said, one bit each. Kept in the save.
    pub done: u8,
    /// What is being said, and for how long it has been.
    now: Option<Lesson>,
    age: f64,
    /// Seconds until another may be said.
    wait: f64,
    /// Seconds GO, BRAKE and STEER have been done for.
    held: [f64; 3],
    /// Seconds the car has stood still, and seconds of pressing something else meanwhile.
    still: f64,
    lost: f64,
    /// Seconds on the move: since it last stood still, and altogether.
    moving: f64,
    driven: f64,
    /// How far the two caps in the corner are there, 0 to 1.
    caps: f64,
}

impl Default for Lessons {
    fn default() -> Lessons {
        Lessons { done: 0, now: None, age: 0.0, wait: 0.0, held: [0.0; 3], still: 0.0, lost: 0.0, moving: 0.0, driven: 0.0, caps: 1.0 }
    }
}

/// Only the bits of lessons there are.
pub fn kept(done: u8) -> u8 {
    done & ((1 << ALL.len() as u8) - 1)
}

impl Lessons {
    /// From the save, so that nothing already known is said again.
    pub fn saved(done: u8) -> Lessons {
        Lessons { done: kept(done), ..Lessons::default() }
    }

    pub fn knows(&self, lesson: Lesson) -> bool {
        self.done & lesson.bit() != 0
    }

    /// What is said at the foot now: one thing or nothing.
    pub fn said(&self) -> Option<Lesson> {
        self.now
    }

    /// How strongly the two caps in the corner are drawn. On glass they are the buttons themselves, and always there.
    pub fn caps(&self, device: Device) -> f32 {
        if device == Device::Touch { 1.0 } else { self.caps as f32 }
    }

    /// Whether anything was learned since the save was written.
    pub fn learned(&self, saved: u8) -> bool {
        self.done != kept(saved)
    }

    /// Whether this is the moment for it.
    fn wanted(&self, lesson: Lesson, speed: f64) -> bool {
        if lesson == Lesson::Go {
            return self.still >= STILL && (!self.knows(lesson) || self.lost >= STILL);
        }
        let now = match lesson {
            Lesson::Steer => self.driven >= STRAIGHT,
            Lesson::Brake => speed >= FAST,
            Lesson::View => self.driven >= LATER[0],
            Lesson::Horn => self.driven >= LATER[1],
            _ => false,
        };
        now && self.still == 0.0 && !self.knows(lesson)
    }

    /// Once for each tick, while driving.
    pub fn watch(&mut self, doing: &Doing, device: Device, dt: f64) {
        let go = doing.what[Lesson::Go as usize];
        if doing.speed < 0.6 {
            (self.still, self.moving) = (self.still + dt, 0.0);
            self.lost += if doing.pressed && !go { dt } else { 0.0 };
        } else {
            (self.still, self.lost) = (0.0, 0.0);
            (self.moving, self.driven) = (self.moving + dt, self.driven + dt);
        }
        for lesson in ALL {
            if !doing.what[lesson as usize] {
                continue;
            }
            // A press is over at once, so it counts as the whole second.
            let long = lesson.by_press() || {
                let held = &mut self.held[lesson as usize];
                *held += dt;
                *held >= HELD
            };
            if long {
                self.done |= lesson.bit();
                if self.now == Some(lesson) {
                    (self.now, self.wait) = (None, GAP);
                }
            }
        }
        // The corner.
        let both = self.knows(Lesson::Car) && self.knows(Lesson::Map);
        let there = !both || self.moving < AWAY;
        self.caps = (self.caps + (if there { dt } else { -dt }) / FADE).clamp(0.0, 1.0);
        // The foot.
        if doing.busy {
            return;
        }
        if let Some(now) = self.now {
            self.age += dt;
            let over = if now == Lesson::Go { self.still == 0.0 } else { self.age >= SHOWN };
            if over {
                // It has been read. Only GO waits to be done.
                self.done |= if now == Lesson::Go { 0 } else { now.bit() };
                (self.now, self.wait) = (None, GAP);
            }
            return;
        }
        self.wait = (self.wait - dt).max(0.0);
        let next = SAID.into_iter().find(|l| l.has(device) && self.wanted(*l, doing.speed));
        if let Some(next) = next.filter(|l| *l == Lesson::Go || self.wait == 0.0) {
            (self.now, self.age) = (Some(next), 0.0);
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

/// One key and one word, as small as the two in the corner, at the foot where the strip of cars stands in `band`.
pub fn draw(o: &mut Overlay, band: [f32; 4], dials: f32, glass: bool, lessons: &Lessons, device: Device) {
    let Some(lesson) = lessons.said() else { return };
    let strip = cars::layout(band, dials, glass, Device::Touch);
    let k = 1.15 * strip.k;
    let (on, cross) = lesson.cap(device);
    let cap = sheet::cap_width(on, k);
    let (wide, tall) = (cap + Overlay::text_width(lesson.word(), 26.0 * k) + 40.0 * k, 56.0 * k);
    let from = o.mark();
    let (x, y) = (strip.mid - 0.5 * wide, if glass { strip.box_[1] } else { strip.box_[3] - tall });
    sheet::card(o, [x, y], [wide, tall]);
    sheet::cap(o, [x + 14.0 * k, y + 8.0 * k], k, on, cross);
    if matches!(on, "STICK" | "RING" | "SLIDE") {
        steerer(o, on, [x + 14.0 * k + 0.5 * cap, y + 28.0 * k], k);
    }
    o.text(lesson.word(), [x + cap + 26.0 * k, y + 37.5 * k], Align::Left, 26.0 * k, WHITE);
    // It comes in softly, and not with a jump.
    o.fade_since(from, (lessons.age / 0.25).min(1.0) as f32);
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
    let wide = caps + 14.0 + rows.iter().map(|(_, _, word)| Overlay::text_width(word, 24.0)).fold(0.0f32, f32::max) + 46.0;
    let tall = rows.len() as f32 * 46.0 + if device == Device::Pad { 152.0 } else { 28.0 };
    let k = ((right - left) / wide).min((bottom - top) / tall).min(1.0);
    // Twenty-four of these units are twenty-four pixels on a television: no smaller than four fifths of that.
    if k < 0.8 {
        return false;
    }
    let (x, y) = (left + ((right - left) - wide * k) * 0.5, top + ((bottom - top) - tall * k) * 0.5);
    sheet::card(o, [x, y], [wide * k, tall * k]);
    let mut at = y + 16.0 * k;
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

    fn seconds(lessons: &mut Lessons, device: Device, what: &[Lesson], speed: f64, for_: f64) {
        let mut doing = Doing { pressed: !what.is_empty(), speed, ..Doing::default() };
        for l in what {
            doing.what[*l as usize] = true;
        }
        for _ in 0..(for_ * 120.0) as usize {
            lessons.watch(&doing, device, 1.0 / 120.0);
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

    const HANDS: [Device; 4] = [Device::Keyboard, Device::Pad, Device::Remote, Device::Touch];

    #[test]
    fn whoever_drives_off_turns_and_brakes_is_told_none_of_it() {
        for device in HANDS {
            let mut l = Lessons::default();
            for (what, speed, for_) in [(Lesson::Go, 5.0, 2.0), (Lesson::Steer, 12.0, 2.0), (Lesson::Brake, 12.0, 1.5), (Lesson::Go, 25.0, 30.0)] {
                for _ in 0..(for_ * 10.0) as usize {
                    seconds(&mut l, device, &[what], speed, 0.1);
                    assert_eq!(l.said(), None, "{device:?} while doing {what:?}");
                }
            }
        }
    }

    #[test]
    fn go_is_said_after_three_seconds_of_nothing_and_goes_when_it_is_done() {
        for device in HANDS {
            let mut l = Lessons::default();
            seconds(&mut l, device, &[], 0.0, 2.8);
            assert_eq!(l.said(), None, "too soon on {device:?}");
            seconds(&mut l, device, &[], 0.0, 0.4);
            assert_eq!(l.said(), Some(Lesson::Go));
            seconds(&mut l, device, &[], 0.0, 30.0);
            assert_eq!(l.said(), Some(Lesson::Go), "it waits for whoever has not found it");
            seconds(&mut l, device, &[Lesson::Go], 1.0, 1.1);
            assert_eq!(l.said(), None);
            assert!(l.knows(Lesson::Go));
            // Parked for a minute, hands off: nothing. Pressing everything but that: it is said again.
            seconds(&mut l, device, &[], 0.0, 60.0);
            assert_eq!(l.said(), None, "asked again on {device:?}");
            seconds(&mut l, device, &[Lesson::Steer], 0.0, 3.2);
            assert_eq!(l.said(), Some(Lesson::Go));
        }
    }

    #[test]
    fn steer_and_brake_are_said_when_they_are_wanted_once_and_one_at_a_time() {
        let mut l = Lessons::default();
        seconds(&mut l, Device::Pad, &[Lesson::Go], 20.0, 1.1);
        assert_eq!(l.said(), Some(Lesson::Brake), "fast, and never braked");
        seconds(&mut l, Device::Pad, &[Lesson::Go], 20.0, 6.1);
        assert_eq!(l.said(), None, "six seconds is enough");
        seconds(&mut l, Device::Pad, &[Lesson::Go], 20.0, 6.0);
        assert_eq!(l.said(), None, "and then a while of nothing");
        seconds(&mut l, Device::Pad, &[Lesson::Go], 20.0, 2.0);
        assert_eq!(l.said(), Some(Lesson::Steer));
        seconds(&mut l, Device::Pad, &[Lesson::Steer], 20.0, 1.1);
        assert_eq!(l.said(), None);
        // Another day.
        let mut l = Lessons::saved(l.done);
        seconds(&mut l, Device::Pad, &[Lesson::Go], 25.0, 40.0);
        assert_eq!(l.said(), None, "said twice");
    }

    #[test]
    fn view_and_horn_come_late_and_only_where_there_are_any() {
        for device in HANDS {
            let mut l = Lessons::saved(0b111);
            let mut said = Vec::new();
            for _ in 0..1_200 {
                seconds(&mut l, device, &[Lesson::Go], 20.0, 0.1);
                if let Some(now) = l.said().filter(|n| said.last() != Some(n)) {
                    said.push(now);
                }
            }
            let any = matches!(device, Device::Keyboard | Device::Pad);
            assert_eq!(said, if any { vec![Lesson::View, Lesson::Horn] } else { vec![] }, "{device:?}");
        }
    }

    #[test]
    fn the_corner_stays_until_both_are_known_and_then_only_stands_with_the_car() {
        let mut l = Lessons::default();
        seconds(&mut l, Device::Pad, &[Lesson::Go], 20.0, 60.0);
        assert_eq!(l.caps(Device::Pad), 1.0, "nobody has found them yet");
        seconds(&mut l, Device::Pad, &[Lesson::Car], 20.0, 0.1);
        seconds(&mut l, Device::Pad, &[Lesson::Map], 20.0, 0.1);
        seconds(&mut l, Device::Pad, &[Lesson::Go], 20.0, 1.0);
        assert_eq!(l.caps(Device::Pad), 0.0);
        assert_eq!(l.caps(Device::Touch), 1.0, "on glass they are the buttons");
        seconds(&mut l, Device::Pad, &[], 0.0, 0.6);
        assert_eq!(l.caps(Device::Pad), 1.0);
        // It starts there on another day, and goes two seconds down the road.
        let mut l = Lessons::saved(l.done);
        assert_eq!(l.caps(Device::Pad), 1.0);
        seconds(&mut l, Device::Pad, &[Lesson::Go], 8.0, 2.6);
        assert_eq!(l.caps(Device::Pad), 0.0);
    }

    #[test]
    fn nothing_is_said_or_counted_as_read_while_something_else_has_the_foot() {
        let mut l = Lessons::default();
        for _ in 0..2_400 {
            l.watch(&Doing { busy: true, ..Doing::default() }, Device::Pad, 1.0 / 120.0);
        }
        assert_eq!((l.said(), l.done), (None, 0));
    }

    #[test]
    fn nothing_learned_is_lost_or_claimed_by_a_damaged_line() {
        assert_eq!(kept(0b1111_1111), 0b111_1111);
        assert_eq!(Lessons::saved(0b1010_0000).done, 0b10_0000);
        assert!(Lessons::saved(0).learned(0b1));
        assert!(!Lessons::saved(0b11).learned(0b11));
    }
}
