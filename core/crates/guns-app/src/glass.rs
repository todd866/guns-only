//! The game on a phone: words large enough to read at arm's length, lines far enough apart for a finger,
//! and nothing under a notch, whichever way it is held. What the finger does in the air is in hands.rs.
//!
//! A phone's own unit is the point, about a sixth of a millimetre. Everything here is laid out in points
//! and drawn in the overlay's units.

use crate::sheet;
use crate::helo_play::HeloPlay;
use crate::hud::{Shown, diamond, words};
use crate::menu::Choice;
use crate::runway::{Landing, Touchdown};
use guns_core::frame::Leg;
use crate::settings::Steer;
use crate::teach::caption;
use crate::teach::{Item, Toward};
use guns_core::math::{TAU, remainder};
use guns_core::units::{FT, KT, to_deg, to_ft, to_kt};
use guns_core::{Device, DeviceInput};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// The glass that is being touched, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub tall: f32,
    /// What the notch, the round corners and the home bar need: left, top, right, bottom.
    pub edges: [f32; 4],
}

/// The most height a line of a menu takes. The least a finger can hit without care is 44.
const LINE: f32 = 56.0;
const MARGIN: f32 = 12.0;
/// Top and bottom margin, so that an eight-line list still leaves 44 points a line on a 390-point phone.
const VERTICAL: f32 = 8.0;
/// Between the two halves of a wide menu.
const GAP: f32 = 12.0;

pub const FIRST_HINT: &str = "SLIDE A THUMB ANYWHERE TO FLY";
/// The same for whoever flies the jet itself.
pub const STICK_HINT: &str = "DOWN RAISES THE NOSE. TAP FOR THE MENU";
pub const TILT_HINT: &str = "TILT TO STEER. TAP FOR THE MENU";
pub const WAKE_TILT: &str = "TAP TO STEER BY TILTING";
pub const NO_TILT: &str = "THE PHONE WILL NOT SAY HOW IT IS HELD. USE A THUMB";
pub const NEXT_HINT: &str = "LIFT TO LEVEL. TAP FOR THE MENU";

const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.68, 0.78, 1.0];
const GREEN: Ink = [0.10, 1.0, 0.22, 0.95];
const AMBER: Ink = [1.0, 0.45, 0.04, 1.0];
const EDGE: Ink = [0.0, 0.02, 0.03, 0.8];

/// What the page's two round buttons would do now. The page draws them, because only it can.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Buttons {
    /// Nothing, so they are away.
    #[default]
    None = 0,
    Speed = 1,
    /// Take off, or stop.
    Power = 2,
    /// Only the first, to give up this landing and come round for another.
    GoAround = 3,
    /// Up and down, in the helicopter.
    Height = 4,
    /// The lever, which stays where it is put.
    Lever = 5,
    /// None of these: the phone steers by being tilted, so there is a lever for one thumb, and the view, the wheels
    /// and the middle for the other. In the helicopter there are no wheels to raise.
    Tilted = 6,
    TiltedHelicopter = 7,
    /// Independent throttle, gun and padlock.
    Fight = 8,
}

/// The card after a landing, and its two buttons, in points.
const GRADE: [f32; 2] = [320.0, 184.0];
const PRESS: f32 = 50.0;
/// The + and - at the end of a line, across.
const END: f32 = 52.0;

/// A box in overlay units: left, top, right, bottom.
type Area = [f32; 4];

impl Glass {
    /// Overlay units in a point.
    pub fn unit(&self) -> f32 {
        HEIGHT / self.tall.max(1.0)
    }

    /// Where words may go on a picture this many units wide.
    pub fn clear(&self, wide: f32) -> Area {
        let (u, [left, top, right, bottom]) = (self.unit(), self.edges);
        [(left + MARGIN) * u, (top + VERTICAL) * u, wide - (right + MARGIN) * u, HEIGHT - (bottom + VERTICAL) * u]
    }

    /// Leave the lever and the three round buttons outside the combat
    /// instruments. The lever extends 64 points in from the safe edge.
    pub(crate) fn combat_sides(&self, wide: f32) -> (f32, f32) {
        let [left, _, right, _] = self.edges;
        ((left+68.0)*self.unit(), wide-(right+68.0)*self.unit())
    }

    /// The lines of a menu, down one column, or two when the phone lies on its side and they are too many for one.
    pub fn lines(&self, wide: f32, count: usize) -> Vec<Area> {
        let [left, top, right, bottom] = self.clear(wide);
        let u = self.unit();
        let columns = if wide > HEIGHT && count as f32 * LINE * u > bottom - top { 2 } else { 1 };
        let (down, gaps) = (count.div_ceil(columns), (columns - 1) as f32);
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
        self.lines(wide, count).iter().position(|line| under(line, wide, input))
    }

    /// Which end of the volume's line a finger is on: -1 quieter, 1 louder, 0 neither.
    pub fn volume(&self, line: &Area, wide: f32, input: &DeviceInput) -> i32 {
        let [quieter, louder] = self.ends(line);
        under(&louder, wide, input) as i32 - under(&quieter, wide, input) as i32
    }

    /// The last two finger's widths of a line.
    fn ends(&self, [_, t, r, b]: &Area) -> [Area; 2] {
        let w = END * self.unit();
        [[r - 2.0 * w, *t, r - w, *b], [r - w, *t, *r, *b]]
    }

    /// The card after a landing, then its two buttons: land again, and the menu. On a phone held upright it
    /// is high enough to be clear of the page's round ones.
    fn grade(&self, wide: f32) -> [Area; 3] {
        let u = self.unit();
        let [left, top, right, bottom] = self.clear(wide);
        let (across, tall) = ((GRADE[0] * u).min(right - left), GRADE[1] * u);
        let x = (left + right - across) * 0.5;
        // Under the numbers and the line of advice.
        let y = if wide > HEIGHT { (bottom - tall).min(top + 76.0 * u) } else { top + 76.0 * u };
        let (foot, pad) = (y + tall - 10.0 * u, 10.0 * u);
        let middle = x + across * 0.62;
        [
            [x, y, x + across, y + tall],
            [x + pad, foot - PRESS * u, middle, foot],
            [middle + pad, foot - PRESS * u, x + across - pad, foot],
        ]
    }

    /// Whether a finger is on a message under the numbers: see [`note`].
    pub fn on_note(&self, wide: f32, input: &DeviceInput) -> bool {
        let (u, [left, top, right, _]) = (self.unit(), self.clear(wide));
        under(&[left + HANDS * u, top + 34.0 * u, right, top + 76.0 * u], wide, input)
    }

    /// The question of how to steer: a line of words over two large answers.
    fn answers(&self, wide: f32) -> [Area; 2] {
        let (u, [left, top, right, bottom]) = (self.unit(), self.clear(wide));
        let (across, tall, centre) = ((320.0 * u).min(right - left), 72.0 * u, (left + right) * 0.5);
        let y = (top + bottom) * 0.5 - tall + 20.0 * u;
        [0.0, tall + 10.0 * u].map(|down| [centre - across * 0.5, y + down, centre + across * 0.5, y + down + tall])
    }

    /// The answer that a finger is on.
    pub fn steer_at(&self, wide: f32, input: &DeviceInput) -> Option<Steer> {
        let [thumb, tilt] = self.answers(wide);
        if under(&thumb, wide, input) { Some(Steer::Thumb) } else { under(&tilt, wide, input).then_some(Steer::Tilt) }
    }

    /// Whether a finger is on the button to land again.
    pub fn lands_again(&self, wide: f32, input: &DeviceInput) -> bool {
        under(&self.grade(wide)[1], wide, input)
    }
}

pub fn under([l, t, r, b]: &Area, wide: f32, input: &DeviceInput) -> bool {
    let (x, y) = ((input.touch[0] + 1.0) * 0.5 * wide, (1.0 - input.touch[1]) * 0.5 * HEIGHT);
    (*l..*r).contains(&x) && (*t..*b).contains(&y)
}

/// Speed, heading and height along the top, out of the way of the thumbs and of the land ahead.
pub fn numbers(o: &mut Overlay, s: &Shown, g: &Glass, ink: Ink) {
    let (u, jet) = (g.unit(), &s.frame.player);
    let [left, top, right, _] = g.clear(o.width);
    let foot = top + 14.0 * u;
    let number = |o: &mut Overlay, words: &str, unit: &str, at: f32, align: Align| {
        let (big, small) = (14.0 * u, 7.5 * u);
        let wide = Overlay::figures_width(words, big) + 5.0 * u;
        let start = if align == Align::Right { at - wide - Overlay::figures_width(unit, small) } else { at };
        o.figures(words, [start, foot], Align::Left, big, ink);
        o.figures(unit, [start + wide, foot], Align::Left, small, ink);
    };
    let teacher = s.learn.teacher;
    let metric = s.settings.comfort.metric;
    let high = |m: f64| if metric { ((m / 5.0).round() * 5.0, "M") } else { ((to_ft(m) / 10.0).round() * 10.0, "FT") };
    // What each one is, the first time, with a box that closes in on it.
    let first = |o: &mut Overlay, item: Item, x: [f32; 2], words: String| {
        let Some(age) = teacher.lit(item) else { return };
        caption::point_out(o, [x[0], foot - 14.0 * u, x[1], foot], age);
        if teacher.explains(item) {
            let size = (8.5 * u).min((right - left) / Overlay::figures_width(&words, 1.0));
            o.figures(&words, [(left + right) * 0.5, foot + 32.0 * u], Align::Middle, size, WHITE);
        }
    };
    if s.sees(Item::Speed) {
        let (speed, unit) = if metric { (jet.cas * 3.6, "KM/H") } else { (to_kt(jet.cas), "KT") };
        number(o, &format!("{speed:.0}"), unit, left, Align::Left);
        first(o, Item::Speed, [left, left + 56.0 * u], format!("SPEED. {:.0} KNOTS = {:.0} KM/H", to_kt(jet.cas), jet.cas * 3.6));
    }
    if s.sees(Item::Height) {
        let (height, unit) = high(jet.pos.y);
        number(o, &format!("{height:.0}"), unit, right, Align::Right);
        first(o, Item::Height, [right - 66.0 * u, right], format!("HEIGHT. {:.0} FEET = {:.0} METRES", to_ft(jet.pos.y), jet.pos.y));
    }
    // Under the height: the height asked for, or how far down the ground is.
    let under = |o: &mut Overlay, words: &str, ink: Ink| o.figures(words, [right, foot + 18.0 * u], Align::Right, 8.0 * u, ink);
    match teacher.toward() {
        Toward::Height(to) if teacher.busy() => {
            let (wanted, unit) = high(to);
            let way = if to > jet.pos.y { "UP" } else { "DOWN" };
            under(o, &format!("{way} TO {wanted:.0} {unit}"), AMBER);
        }
        toward
            if s.sees(Item::Ground)
                && !jet.on_ground
                && jet.surfaces.gear == 0.0
                && (jet.agl < 1_500.0 * FT || matches!(toward, Toward::Ground(_))) =>
        {
            let (above, unit) = if metric { (jet.agl, "M") } else { (to_ft(jet.agl), "FT") };
            under(o, &format!("GROUND {:.0} {unit}", ((above / 10.0).round() * 10.0).max(0.0)), ink);
            first(o, Item::Ground, [right - 90.0 * u, right], "HOW FAR DOWN THE GROUND IS".into());
        }
        _ => {}
    }
    if s.sees(Item::Compass) {
        let heading = (to_deg(jet.att.forward().heading()) - s.land.map().variation).rem_euclid(360.0).round() as i32 % 360;
        let middle = (left + right) * 0.5;
        o.figures(&format!("{heading:03}"), [middle, foot], Align::Middle, 14.0 * u, ink);
        if let Toward::Heading(to) = teacher.toward()
            && teacher.busy()
        {
            let round = to_deg(remainder(to - jet.att.forward().heading(), TAU)).clamp(-19.0, 19.0) as f32 / 19.0;
            diamond(o, [middle + round * 56.0 * u, foot + 8.0 * u], 4.5 * u);
        }
        first(o, Item::Compass, [middle - 22.0 * u, middle + 22.0 * u], "COMPASS. NORTH IS 000, EAST 090".into());
    }

    if !s.sees(Item::Power) {
        return;
    }
    // Power, as a bar under the speed: past the notch is afterburner.
    let (y, long) = (foot + 10.0 * u, 60.0 * u);
    o.line([left, y], [left + long, y], u, [ink[0], ink[1], ink[2], 0.45]);
    o.line([left + long * 0.5, y - 3.0 * u], [left + long * 0.5, y + 3.0 * u], u, ink);
    let power = left + long * (jet.power as f32 * 0.5).clamp(0.0, 1.0);
    o.line([left, y], [power, y], 3.0 * u, if jet.power > 1.0 { AMBER } else { ink });

    let fuel = s.frame.sortie.fuel;
    if crate::hud::braking(jet) {
        o.line([left, y], [left + 8.0 * u, y], 5.0 * u, AMBER);
        o.figures("BRAKE", [left + long + 5.0 * u, y + 3.0 * u], Align::Left, 7.5 * u, AMBER);
    } else if fuel > 0.0 && !s.learn.no_runway && !jet.on_ground {
        o.figures(&format!("FUEL {:.1}", fuel / 1000.0), [left + long + 5.0 * u, y + 3.0 * u], Align::Left, 7.5 * u, if fuel < 3_000.0 { AMBER } else { ink });
    }

    // Under the speed, the speed to fly. Under the height, the wheels.
    let (a, small, y) = (&s.frame.approach, 8.0 * u, foot + 26.0 * u);
    if s.settings.help && a.leg != Leg::None && !jet.on_ground && !s.learn.no_runway && s.learn.landing.is_none_or(|(_, speed)| speed) {
        let off = (jet.cas - a.speed).abs() > 15.0 * KT;
        o.figures(&format!("FLY {:.0}", to_kt(a.speed)), [left, y], Align::Left, small, if off { AMBER } else { ink });
    }
    let gear = jet.surfaces.gear_status();
    if gear != guns_core::frame::GearIndication::Up {
        let (words, ink) = if gear.in_transit() { ("GEAR MOVING", AMBER) } else { ("GEAR DOWN", ink) };
        o.figures(words, [right, foot + 18.0 * u], Align::Right, small, ink);
    }
}

/// Which way the runway is, -1..1 to the right, and how far, under the heading.
pub fn runway(o: &mut Overlay, g: &Glass, round: f32, away: &str, ink: Ink) {
    let u = g.unit();
    let [left, top, right, _] = g.clear(o.width);
    let centre = (left + right) * 0.5;
    diamond(o, [centre + round * 56.0 * u, top + 22.0 * u], 4.5 * u);
    o.figures(away, [centre, top + 37.0 * u], Align::Middle, 7.5 * u, ink);
}

/// How much larger the marks that are flown by have to be than on a larger screen.
pub fn marks(g: Option<&Glass>) -> f32 {
    g.map_or(1.0, |g| (0.7 * g.unit()).max(1.0))
}

/// A single flight instruction. In landscape it fits above the radio, in portrait below it.
pub(crate) fn flight_cue(o: &mut Overlay, g: &Glass, words: &str, danger: bool) {
    let k = marks(Some(g));
    if o.width < HEIGHT {
        sheet::cue(o, words, danger, k);
    } else {
        let [left, top, right, _] = g.clear(o.width);
        sheet::reading(o, [(left+right)*0.5, top+28.*k], k, words, danger);
    }
}

/// How to steer, asked once.
pub fn steer(o: &mut Overlay, g: &Glass) {
    let u = g.unit();
    let answers = g.answers(o.width);
    let [l, t, r, _] = answers[0];
    note_at(o, g, "HOW DO YOU WANT TO STEER?", (l + r) * 0.5, t - 24.0 * u, (r - l) * 0.5, WHITE);
    for ([l, t, r, b], [name, how]) in answers.into_iter().zip([
        ["WITH A THUMB", "SLIDE IT ON THE GLASS"],
        ["BY TILTING THE PHONE", "ALLOW MOTION WHEN YOUR PHONE ASKS"],
    ]) {
        sheet::card(o, [l, t], [r - l, b - t]);
        let fit = |words: &str, size: f32| (size * u).min((r - l - 32.0 * u) / Overlay::text_width(words, 1.0));
        o.text(name, [l + 16.0 * u, t + 32.0 * u], Align::Left, fit(name, 13.0), WHITE);
        o.text(how, [l + 16.0 * u, t + 54.0 * u], Align::Left, fit(how, 8.5), QUIET);
    }
}

/// A card in the middle: what happened, a number if there is one, and what a tap does.
pub fn done(o: &mut Overlay, g: &Glass, words: &str, grade: Option<u32>, next: &str, ink: Ink) {
    let u = g.unit();
    let [left, top, right, bottom] = g.clear(o.width);
    let more = if grade.is_some() { 48.0 } else { 0.0 };
    let (centre, half, tall) = ((left + right) * 0.5, (150.0 * u).min((right - left) * 0.5), (72.0 + more) * u);
    let head = (top + bottom - tall) * 0.5;
    sheet::card(o, [centre - half, head], [2.0 * half, tall]);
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
    o.figures(&speed, [left, foot], Align::Left, 13.0 * u, WHITE);
    o.figures(&height, [right, foot], Align::Right, 13.0 * u, WHITE);
    let (y, long) = (foot + 10.0 * u, 60.0 * u);
    let torque = (aircraft.power / helo.flight.helo.torque_limit()) as f32;
    o.line([left, y], [left + long, y], u, QUIET);
    o.line([left, y], [left + long * torque.clamp(0.0, 1.1), y], 3.0 * u, if torque > 1.0 { AMBER } else { WHITE });
    o.shade_since(from, EDGE);
}

/// How far the live drawing of the controls reaches from the left, with a little to spare: see grip.rs.
const HANDS: f32 = 120.0;

/// A passing message, under the numbers, or over the heading where that is `on_the_glass` of a jet. With the live drawing there, a
/// phone held upright has room only beside it.
/// Under whatever is written at the top already, such as a mission's own strip.
pub fn note(o: &mut Overlay, g: &Glass, words: &str, ink: Ink, hands: bool, on_the_glass: bool) {
    let u = g.unit();
    let [left, top, right, _] = g.clear(o.width);
    let middle = (left + right) * 0.5;
    let left = if hands { left + HANDS * u } else { left };
    let half = (Overlay::text_width(words, 11.0 * u) * 0.5 + 10.0 * u).min((right - left) * 0.5);
    let first = if on_the_glass && o.width > HEIGHT { 44.0 } else { 60.0 };
    let centre = middle.max(left + half);
    let clear = |down: &f32| o.is_clear([centre - half, top + (down - 20.0) * u, centre + half, top + (down + 9.0) * u]);
    let down = (0..12).map(|i| first + 6.0 * i as f32).find(clear).unwrap_or(first);
    note_at(o, g, words, centre, top + down * u, half, ink);
}

/// `half` is the most it may reach to either side.
fn note_at(o: &mut Overlay, g: &Glass, words: &str, centre: f32, foot: f32, half: f32, ink: Ink) {
    let u = g.unit();
    let pad = 10.0 * u;
    let size = (11.0 * u).min(2.0 * (half - pad) / Overlay::text_width(words, 1.0));
    let half = Overlay::text_width(words, size) * 0.5 + pad;
    // The sky behind it may be white, and there is sun on the glass as well.
    sheet::cue_at(o, [centre-half,foot-size-7.*u,centre+half,foot+7.*u],words,size,ink == crate::hud::AMBER);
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
    let all: Vec<String> = s.menu.choices().iter().map(|c| words::choice(*c, s)).collect();
    // A finger needs no place in the menu. A controller does. Each row has its picture.
    let icons: Vec<sheet::Icon> = s.menu.choices().iter().map(|c| crate::hud::icon(*c)).collect();
    list(o, g, &all, (s.device != Device::Touch).then_some(s.menu.item), Some(&icons));
    let sound = s.menu.choices().iter().position(|c| *c == Choice::Sound);
    if let Some(i) = sound.filter(|_| s.device == Device::Touch) {
        adjust(o, g, &g.lines(o.width, all.len())[i]);
    }
}

fn adjust(o: &mut Overlay, g: &Glass, line: &Area) {
    let u = g.unit();
    for ([l, t, r, b], plus) in g.ends(line).into_iter().zip([false, true]) {
        let (x, y, arm) = ((l + r) * 0.5, (t + b) * 0.5, 7.0 * u);
        o.line([l, y - 14.0 * u], [l, y + 14.0 * u], u, QUIET);
        o.line([x - arm, y], [x + arm, y], 1.8 * u, WHITE);
        if plus {
            o.line([x, y - arm], [x, y + arm], 1.8 * u, WHITE);
        }
    }
}

/// The page of settings. Show the two adjustment targets beside volume and HUD light.
pub fn desk(o: &mut Overlay, s: &Shown, g: &Glass, rows: &[(&str, &str)], lit: usize) {
    let all: Vec<String> = rows.iter().map(|(name, value)| if value.is_empty() { name.to_string() } else { format!("{name}: {value}") }).collect();
    list(o, g, &all, (s.device != Device::Touch).then_some(lit), None);
    if s.device == Device::Touch && let Some(desk) = &s.learn.desk {
        let lines = g.lines(o.width, rows.len());
        for (i, row) in desk.rows(&s.settings.comfort, s.device).iter().enumerate() {
            if matches!(row, crate::comfort::Row::Hud | crate::comfort::Row::Sound) { adjust(o, g, &lines[i]); }
        }
    }
}

/// How the landing went, and what to do next.
pub fn landed(o: &mut Overlay, g: &Glass, landing: &Landing, t: &Touchdown) {
    let u = g.unit();
    let [[l, top, r, b], again, menu] = g.grade(o.width);
    let centre = (l + r) * 0.5;
    sheet::card(o, [l, top], [r - l, b - top]);
    let fit = |words: &str, size: f32| size.min((r - l - 24.0 * u) / Overlay::text_width(words, 1.0));
    let ink = if t.fault.is_some() { AMBER } else { GREEN };
    o.text(landing.reason, [centre, top + 25.0 * u], Align::Middle, fit(landing.reason, 11.5 * u), ink);
    o.text(&format!("{}", landing.grade), [centre, top + 65.0 * u], Align::Middle, 30.0 * u, WHITE);
    for (i, fact) in words::touchdown(t).iter().enumerate() {
        o.text(fact, [centre, top + (86.0 + i as f32 * 17.0) * u], Align::Middle, fit(fact, 8.5 * u), QUIET);
    }
    for ([l, t, r, b], words) in [(again, "LAND AGAIN"), (menu, "MENU")] {
        sheet::card(o, [l, t], [r - l, b - t]);
        o.text(words, [(l + r) * 0.5, (t + b + 11.0 * u) * 0.5], Align::Middle, 11.0 * u, sheet::WHITE);
    }
}

fn list(o: &mut Overlay, g: &Glass, all: &[String], lit: Option<usize>, icons: Option<&[sheet::Icon]>) {
    let u = g.unit();
    let gap = 3.0 * u;
    let lines = g.lines(o.width, all.len());
    // One card behind the whole list, and on it every row is a row of its own: a finger finds where it ends.
    let [l, t, r, b] = lines.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, q| [a[0].min(q[0]), a[1].min(q[1]), a[2].max(q[2]), a[3].max(q[3])]);
    let (pad, round) = (gap, 10.0 * u);
    sheet::card(o, [l - round, t - pad], [r - l + 2.0 * round, b - t + 2.0 * pad]);
    for (i, (words, [l, t, r, b])) in all.iter().zip(lines).enumerate() {
        let area = [l, t + gap, r, b - gap];
        sheet::touch(o, area);
        // The row that is lit is gold, with dark words on it.
        let ink = sheet::row(o, area, lit == Some(i));
        // A row with a picture has it at its left, and its words after it.
        let (side, gap) = if icons.is_some() { (13.0 * u, 8.0 * u) } else { (0.0, 0.0) };
        if let Some(which) = icons.and_then(|icons| icons.get(i)) {
            sheet::icon(o, *which, [l + 11.0 * u, sheet::middle(area, 0.0) - side * 0.5], side, ink);
        }
        let size = (11.5 * u).min((r - l - 32.0 * u - side - gap) / Overlay::text_width(words, 1.0));
        o.text(words, [l + 16.0 * u + side + gap, sheet::middle(area, size)], Align::Left, size, ink);
    }
}

pub fn controls(o: &mut Overlay, s: &Shown, g: &Glass) {
    let (u, wide) = (g.unit(), o.width);
    let [left, top, right, bottom] = g.clear(wide);
    let rows = words::card(s);
    let centre = (left + right) * 0.5;
    // Side by side when the phone lies down, and one above the other when it stands.
    let stacked = wide < HEIGHT;
    let step = (if stacked { 52.0 } else { 34.0 } * u).min((bottom - top - 20.0 * u) / rows.len() as f32);
    let half = (300.0 * u).min((right - left) * 0.5);
    let tall = step * rows.len() as f32 + 20.0 * u;
    let head = (top + bottom - tall) * 0.5;
    sheet::card(o, [centre - half, head], [2.0 * half, tall]);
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
    sheet::card(o, [left, head], [right - left, tall]);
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

    /// On an upright phone the two were on top of each other.
    #[test]
    fn a_message_keeps_clear_of_the_drawing_of_the_controls() {
        for (across, tall, edges) in PHONES {
            let g = Glass { tall, edges };
            for (words, on_the_glass) in [("I ALREADY FLY: TAP HERE", false), ("MORE TO FLY IS IN THE MENU", false), ("MIN FUEL: GO HOME AND LAND", true)] {
                let mut o = Overlay::new(((across * 2.0) as u32, (tall * 2.0) as u32));
                note(&mut o, &g, words, WHITE, true, on_the_glass);
                let [left, top, right, _] = o.bounds().map(|x| x * 0.5);
                assert!(left >= edges[0] + 114.0 && right <= across - edges[2] && top >= edges[1], "{across} {words}: {left} {right} {top}");
            }
        }
    }

    #[test]
    fn every_line_is_large_enough_for_a_finger_and_clear_of_the_notch() {
        for (across, tall, edges) in PHONES {
            let g = Glass { tall, edges };
            let u = g.unit();
            for count in [4, 10, 12] {
                for [l, t, r, b] in g.lines(across * u, count) {
                    assert!((b - t) / u >= 44.0 && (r - l) / u > 150.0, "{across} x {tall}, {count}: {}", (b - t) / u);
                    assert!(
                        l / u >= edges[0] && t / u >= edges[1] && r / u <= across - edges[2] && b / u <= tall - edges[3]
                    );
                }
            }
        }
    }

    #[test]
    fn the_card_after_a_landing_fits_and_is_clear_of_the_advice_and_the_round_buttons() {
        for (across, tall, edges) in PHONES {
            let g = Glass { tall, edges };
            let u = g.unit();
            let [card, again, menu] = g.grade(across * u).map(|a| a.map(|v| v / u));
            assert!(card[1] >= edges[1] + MARGIN + 60.0 && card[3] <= tall - edges[3], "{across} x {tall}: {card:?}");
            for [l, t, r, b] in [again, menu] {
                assert!(b - t >= 44.0 && r - l >= 60.0 && l >= card[0] && r <= card[2] && b <= card[3], "{l} {t} {r} {b}");
            }
            // See #speed in apps/web/index.html: at the right, half way down or two thirds, 66 points either way.
            let beside = card[2] <= across - edges[2] - 70.0;
            assert!(beside || card[3] <= tall * 0.66 - 66.0, "{across} x {tall}: {card:?}");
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
