//! Draws a line of speech, and under it the control that does what it asks, for whatever the player holds.
//!
//! [`speech`] is the one place that decides how a line looks.

use super::{Caption, Line, Move};
use crate::sheet;
use crate::comfort::{Comfort, Kind, Reach};
use crate::remote_art::{self, Lit};
use crate::glass::Glass;
use guns_core::{Device, button, key};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.68, 0.78, 1.0];
const EDGE: Ink = [0.0, 0.02, 0.03, 0.55];
/// The control to move. Bright and thick as well as this colour.
const LIVE: Ink = [1.0, 0.62, 0.10, 1.0];

/// How everything about a control is drawn: what is held, how it has been arranged, and how big.
pub struct Hold<'a> {
    pub device: Device,
    pub comfort: &'a Comfort,
    pub scale: f32,
    /// Seconds, for whatever moves.
    pub time: f64,
    /// Where the words may begin, when they hang from the top, and where the lot must end.
    top: f32,
    foot: f32,
    corner: [f32; 2],
    /// Where the middle of the control is, as a share of the width.
    across: f32,
    /// Anything that flies by a stick is in the hand: on a controller its lever is the right stick and the triggers are its
    /// pedals. A truck, a drone and a ramp keep the lever on the triggers. See [`super::grip::Grip::of`].
    pub flying: bool,
    /// In the helicopter the pedals are the right stick across, and the triggers are free.
    pub helicopter: bool,
}

/// Capitals of the words, at an ordinary size.
const WORDS: f32 = 27.0;
/// The same on a phone, in points.
const WORDS_ON_GLASS: f32 = 12.5;

/// A picture narrower than this, of 1080 high, is a phone or a window held upright.
const NARROW: f32 = 1_100.0;

impl<'a> Hold<'a> {
    /// `wide` is the picture's width, of 1080 high. `under` leaves room for a line above the words.
    pub fn new(device: Device, comfort: &'a Comfort, glass: Option<Glass>, wide: f32, time: f64, under: bool) -> Hold<'a> {
        let large = if comfort.large { 1.25 } else { 1.0 };
        match glass {
            Some(g) => {
                let u = g.unit();
                let [left, top, _, bottom] = g.clear(wide);
                // Under the speed, which a phone has in that corner.
                let corner = [left + 4.0 * u, top + 34.0 * u];
                let top = top + if under { 76.0 } else { 50.0 } * u;
                Hold { device, comfort, scale: WORDS_ON_GLASS * u / WORDS * large, time, top, foot: bottom, across: 0.5, corner, flying: false, helicopter: false }
            }
            // Between the numbers in the corners, or above them where there is no between.
            None => Hold {
                device,
                comfort,
                scale: large,
                time,
                top: if under { 240.0 } else { 196.0 },
                foot: if wide > NARROW { HEIGHT - 52.0 } else { HEIGHT - 230.0 },
                corner: [44.0, 40.0],
                across: 0.5,
                flying: false,
                helicopter: false,
            },
        }
    }

    /// The projected heading occupies the normal radio slot on final.
    pub fn above_heading(self, glass: Option<Glass>, wide: f32) -> Self {
        Self { top: glass.map_or(20.0, |g| g.clear(wide)[1] + 4.0*g.unit()), ..self }
    }

    /// The runway is low in the glass during the flare. Keep the call
    /// above the heading and the control beside the glare shield.
    pub fn on_final(self, wide: f32) -> Hold<'a> {
        Hold { top: 28.0, ..self.beside(wide) }
    }

    /// The control to the left of the dials, where there is room beside them.
    pub fn beside(self, wide: f32) -> Hold<'a> {
        Hold { across: if wide > 1_500.0 { 0.14 } else { 0.5 }, ..self }
    }

    /// Where the live drawing of the controls goes: the left of the top, clear of a phone's edges.
    pub(super) fn corner(&self) -> [f32; 2] {
        self.corner
    }
    /// How tall the thing that is asked for is, and its middle.
    pub(super) fn large(&self, wide: f32) -> (f32, [f32; 2]) {
        let tall = 1.32 * self.tall();
        (tall, [wide * self.across, self.foot - tall * 0.5])
    }

    fn tall(&self) -> f32 {
        104.0 * self.scale.min(1.4)
    }

    /// Where the lower edge of the words goes, and the middle of the control.
    fn places(&self, caption: &Caption, wide: f32, outside: bool) -> (f32, f32) {
        let control = self.foot - self.tall() * 0.5;
        let words = match &caption.line {
            Some(line) if outside => self.top + speech_size(wide, line, self.scale).1,
            _ if caption.control.is_some() => self.foot - self.tall() - 18.0 * self.scale,
            _ => self.foot,
        };
        (words, control)
    }

    /// Whether a finger here, -1..1 right and up, is on the words or on the control.
    pub fn touched(&self, caption: &Caption, wide: f32, outside: bool, at: [f32; 2]) -> bool {
        let (x, y) = ((at[0] + 1.0) * 0.5 * wide - wide * 0.5, (1.0 - at[1]) * 0.5 * HEIGHT);
        let (foot, middle) = self.places(caption, wide, outside);
        let on_words = caption.line.as_ref().is_some_and(|line| {
            let ([across, _], tall, _) = speech_size(wide, line, self.scale);
            x.abs() < across * 0.5 && (foot - tall..foot).contains(&y)
        });
        let tall = self.tall();
        on_words || caption.control.is_some() && x.abs() < 1.8 * tall && (y - middle).abs() < 0.6 * tall
    }
}

/// Both together. They stand on the bottom of the picture between the numbers. `outside`, where the jet itself
/// is, the words hang from the top instead, and the control stays below it.
pub fn draw(o: &mut Overlay, caption: &Caption, hold: &Hold, outside: bool) {
    let (foot, middle) = hold.places(caption, o.width, outside);
    if let Some(line) = &caption.line {
        speech(o, line, foot, hold.scale);
    }
    if let Some(control) = caption.control {
        let at = [o.width * hold.across, middle];
        if !o.where_clear(|o| draw_control(o, control, hold, at, hold.tall(), caption)) {
            for y in [HEIGHT * 0.3, HEIGHT * 0.7, HEIGHT * 0.5] {
                if o.where_clear(|o| draw_control(o, control, hold, [at[0], y], hold.tall(), caption)) { break; }
            }
        }
    }
}

/// Words on the radio. They keep out of the way of whoever is teaching, at the other end of the picture. When it is the
/// player's turn, what to press.
pub fn radio(o: &mut Overlay, (said, turn): (Option<&crate::tower::Said>, bool), hold: &Hold, outside: bool, control: bool) {
    let button = match hold.device {
        Device::Pad if hold.comfort.reach == Reach::Both => "D-PAD LEFT: TALK",
        Device::Keyboard if hold.comfort.reach == Reach::Both => "T: TALK",
        // He is spoken for before anybody could find a button that is not there.
        _ => "",
    };
    let line = match said {
        Some(said) => Line { who: said.who, text: said.text.clone() },
        None if turn && !button.is_empty() => {
            if let Some(pair) = button.split_once(": ") {
                o.where_clear(|o| crate::sheet::keys(o,o.width*0.5,hold.foot-36.,o.width-48.,hold.scale,&[pair]));
            }
            return;
        }
        None => return,
    };
    let tall = speech_size(o.width, &line, hold.scale).1;
    let foot = hold.foot - if control { hold.tall() + 18.0 * hold.scale } else { 0.0 };
    let y = if outside { foot } else { hold.top + tall };
    if !o.where_clear(|o| speech(o, &line, y, hold.scale)) {
        // The runway or heading can move through the usual radio slot.
        for alternative in [HEIGHT - 25., HEIGHT * 0.5, HEIGHT * 0.75, tall + 16.] {
            if o.where_clear(|o| speech(o, &line, alternative, hold.scale)) { break; }
        }
    }
}

/// What a line needs on a picture this wide: how wide and tall the box is, and its rows.
fn speech_size(wide: f32, line: &Line, scale: f32) -> ([f32; 2], f32, Vec<String>) {
    let (size, name, gap) = (WORDS * scale, 20.0 * scale, 20.0 * scale);
    let wide = if wide > NARROW { (wide - 480.0).min(1_150.0 * scale.max(1.0)) } else { wide - 40.0 };
    let rows = wrap(&line.text, size, wide - 2.0 * gap);
    let across = rows.iter().map(|r| Overlay::text_width(r, size)).fold(0.0, f32::max).max(Overlay::text_width(line.who, name)) + 2.0 * gap;
    let head = if line.who.is_empty() { 0.0 } else { name + gap * 0.7 };
    let step = size * 1.55;
    ([across, head], head + step * rows.len() as f32 - (step - size) + 2.0 * gap, rows)
}

/// A line of speech with its lower edge at `foot`.
pub fn speech(o: &mut Overlay, line: &Line, foot: f32, scale: f32) {
    let (size, name, gap) = (WORDS * scale, 20.0 * scale, 20.0 * scale);
    let ([across, head], tall, rows) = speech_size(o.width, line, scale);
    let (left, top) = (o.width * 0.5 - across * 0.5, foot - tall);
    // The narrator is on a plain strip; people have rounded balloons.
    sheet::card(o, [left, top], [across, tall]);
    if !line.who.is_empty() {
        o.text(line.who, [left + gap, top + gap + name], Align::Left, name, QUIET);
    }
    for (i, row) in rows.iter().enumerate() {
        o.text(row, [left + gap, top + gap + head + size + i as f32 * size * 1.55], Align::Left, size, WHITE);
    }
}

pub(crate) fn wrap(text: &str, size: f32, wide: f32) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in text.split(' ') {
        let row = rows.last_mut().expect("there is always one");
        let longer = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
        if row.is_empty() || Overlay::text_width(&longer, size) <= wide {
            *row = longer;
        } else {
            rows.push(word.to_string());
        }
    }
    rows
}

/// What the movement does, in a word or two.
fn effect(control: Move) -> &'static str {
    match control {
        Move::Fly([x, y]) => match (y > 0.3, y < -0.3, x < -0.3, x > 0.3) {
            (true, _, true, _) => "CLIMB, LEFT",
            (true, _, _, true) => "CLIMB, RIGHT",
            (true, ..) => "CLIMB",
            (_, true, true, _) => "DOWN, LEFT",
            (_, true, _, true) => "DOWN, RIGHT",
            (_, true, ..) => "DOWN",
            _ if x < 0.0 => "LEFT",
            _ => "RIGHT",
        },
        Move::Power(p) if p < 0.0 => "SLOWER",
        Move::Power(_) => "FASTER",
        Move::Look(_) => "LOOK",
        Move::LetGo => "LET GO",
        Move::Wheels => "WHEELS",
        Move::Turn(_) => "TURN",
        Move::Press | Move::Named(_) | Move::Clicks(_) => "PRESS",
    }
}

fn draw_control(o: &mut Overlay, control: Move, hold: &Hold, middle: [f32; 2], tall: f32, caption: &Caption) {
    let urge = caption.urge;
    let words = match caption.label {
        _ if caption.showing => "WATCH",
        "" => effect(control),
        label => label,
    };
    let size = 24.0 * hold.scale.min(1.4);
    let picture = picture_width(control, hold, tall);
    let gap = 24.0;
    let across = picture + gap + Overlay::text_width(words, size) + 56.0;
    let left = middle[0] - across * 0.5;
    // Asking harder: a frame that breathes, so that it does not hang on a colour.
    let breath = guns_core::math::sin(hold.time * 5.0) as f32 * 0.5 + 0.5;
    if urge > 0.0 {
        let out = 3.0 + 9.0 * breath * urge;
        frame(o, [left - out, middle[1] - tall * 0.5 - out], [across + 2.0 * out, tall + 2.0 * out], 3.0, [LIVE[0], LIVE[1], LIVE[2], urge]);
    }
    sheet::card(o, [left, middle[1] - tall * 0.5], [across, tall]);
    let at = [left + 28.0 + picture * 0.5, middle[1]];
    draw_hands(o, control, hold, at, tall);
    o.text(words, [left + 28.0 + picture + gap, middle[1] + size * 0.5], Align::Left, size, WHITE);
}

/// How wide a button is with this printed on it, and how wide some of them are together.
fn button(name: &str, tall: f32) -> f32 {
    if name.len() < 2 { 0.6 * tall } else { (Overlay::text_width(name, 0.25 * tall) + 0.3 * tall).max(0.72 * tall) }
}
const BETWEEN: f32 = 0.12;
fn buttons(names: &[&str], tall: f32) -> f32 {
    names.iter().map(|n| button(n, tall) + BETWEEN * tall).sum::<f32>() - BETWEEN * tall
}

fn picture_width(control: Move, hold: &Hold, tall: f32) -> f32 {
    match control {
        Move::Named(names) => return buttons(names, tall),
        Move::Clicks(_) => return tall * REMOTE_WIDE,
        _ => {}
    }
    // With both hands and something that flies, the lever is the right stick and the pedals are the triggers.
    let both = hold.comfort.reach == Reach::Both;
    match (hold.device, control) {
        (Device::Pad, Move::Power(_)) if hold.flying && both => Overlay::text_width("RIGHT STICK", tall * 0.17),
        (Device::Pad, Move::Turn(_)) if hold.flying && !hold.helicopter && both => tall * 0.8,
        (Device::Pad, Move::Power(_) | Move::Wheels) => tall * 0.8,
        // The name of the stick is written under it.
        (Device::Pad, Move::Fly(_) | Move::Look(_) | Move::Turn(_) | Move::LetGo) => Overlay::text_width("RIGHT STICK", tall * 0.17),
        (Device::Remote, _) => tall * REMOTE_WIDE,
        (Device::Touch, Move::Power(_) | Move::Wheels) => tall * 0.74,
        (Device::Touch, Move::Fly(_) | Move::Look(_) | Move::Turn(_) | Move::LetGo) => tall * 1.1,
        (Device::Pad, Move::Press) => tall * 0.8,
        (Device::Touch, Move::Press) => tall * 0.74,
        (_, Move::Press) => tall,
        (_, Move::Power(_) | Move::Wheels) => tall * 0.55,
        _ => tall * 1.3,
    }
}

/// 0..1 and back, resting at both ends: a thumb that shows the way again and again.
fn sway(time: f64) -> f32 {
    let t = (time / 1.6).fract() as f32;
    ((t * 1.6).min(1.0) * std::f32::consts::PI * 0.5).sin() * if t > 0.85 { (1.0 - t) / 0.15 } else { 1.0 }
}

fn draw_hands(o: &mut Overlay, control: Move, hold: &Hold, at: [f32; 2], tall: f32) {
    match control {
        Move::Named(names) => return named(o, names, hold, at, tall),
        Move::Clicks(_) => return remote(o, control, hold, at, tall),
        _ => {}
    }
    match hold.device {
        Device::Pad => pad(o, control, hold, at, tall),
        Device::Remote => remote(o, control, hold, at, tall),
        Device::Touch => finger(o, control, hold, at, tall),
        Device::Keyboard | Device::None => keys(o, control, hold, at, tall),
    }
}

fn named(o: &mut Overlay, names: &[&str], hold: &Hold, [x, y]: [f32; 2], tall: f32) {
    let mut left = x - 0.5 * buttons(names, tall);
    for name in names {
        let wide = button(name, tall);
        let at = [left + wide * 0.5, y];
        if hold.device == Device::Pad && name.chars().count() == 1 {
            // Round, as it is in the hand.
            let r = wide * 0.5 - 3.0 * sway(hold.time);
            knob(o, at, r, [LIVE[0], LIVE[1], LIVE[2], 0.08 + 0.25 * sway(hold.time)]);
            o.ring(at, r, 4.0, LIVE);
            o.text(name, [at[0], y + 0.15 * tall], Align::Middle, 0.3 * tall, LIVE);
        } else {
            key_cap(o, at, [wide, tall * 0.56], name, true, sway(hold.time));
        }
        left += wide + BETWEEN * tall;
    }
}

/// On a stick or keys climbing is back, unless the player has asked for the other.
fn stick_way([x, y]: [f32; 2], hold: &Hold) -> [f32; 2] {
    [x, if hold.comfort.up { -y } else { y }]
}

fn pad(o: &mut Overlay, control: Move, hold: &Hold, [x, y]: [f32; 2], tall: f32) {
    let letters = tall * 0.17;
    let stick = |o: &mut Overlay, name: &str, way: [f32; 2]| {
        let (r, s) = (tall * 0.32, sway(hold.time));
        let middle = [x, y - tall * 0.08];
        o.ring(middle, r, 2.5, QUIET);
        // Up the screen is up the stick, away from the player.
        let to = [middle[0] + way[0] * r * 0.62 * s, middle[1] + way[1] * r * 0.62 * s];
        o.line(middle, to, 5.0, LIVE);
        knob(o, to, r * 0.42, LIVE);
        o.text(name, [x, y + tall * 0.42], Align::Middle, letters, QUIET);
    };
    let right = hold.comfort.reach == Reach::Right;
    let (fly, look) = match hold.comfort.reach {
        Reach::Right => ("RIGHT STICK", "CLICK R3"),
        Reach::Left => ("LEFT STICK", "CLICK L3"),
        // The right stick looks round directly in the jet, with RB held in the helicopter, and with LB held in the small aeroplane.
        Reach::Both => ("LEFT STICK", if hold.helicopter { "RB: RIGHT STICK" } else if hold.flying { "LB: RIGHT STICK" } else { "RIGHT STICK" }),
    };
    match control {
        // Climbing is pulling back, so the drawing's down is the right way.
        Move::Fly(way) => stick(o, fly, stick_way(way, hold)),
        Move::Look(side) => stick(o, look, [side, 0.0]),
        // The rudder of something with wings: the right trigger is the right pedal. In the helicopter the stick is drawn.
        Move::Turn(side) if hold.flying && !hold.helicopter && hold.comfort.reach == Reach::Both => key_cap(o, [x, y], [tall * 0.72, tall * 0.62], if side > 0.0 { "RT" } else { "LT" }, true, sway(hold.time)),
        Move::Turn(side) => stick(o, "RIGHT STICK", [side, 0.0]),
        Move::LetGo => {
            o.ring([x, y - tall * 0.08], tall * 0.32, 2.5, QUIET);
            knob(o, [x, y - tall * 0.08], tall * 0.13, QUIET);
            o.text(fly, [x, y + tall * 0.42], Align::Middle, letters, QUIET);
        }
        Move::Press => named(o, &["Ⓐ"], hold, [x, y], tall),
        Move::Named(_) | Move::Clicks(_) => {}
        Move::Wheels if right => key_cap(o, [x, y], [tall * 0.6; 2], "Ⓨ", true, sway(hold.time)),
        Move::Wheels => {
            // The cross, pressed at the bottom.
            let (arm, s) = (tall * 0.17, sway(hold.time));
            for [dx, dy] in [[0.0, -1.0], [-1.0, 0.0], [1.0, 0.0]] {
                frame(o, [x + dx * arm * 2.0 - arm, y + dy * arm * 2.0 - arm], [2.0 * arm; 2], 2.0, QUIET);
            }
            key_cap(o, [x, y + arm * 2.0], [2.0 * arm; 2], "", true, s);
        }
        // More is up the stick, and up the screen.
        Move::Power(p) if hold.flying && hold.comfort.reach == Reach::Both => stick(o, "RIGHT STICK", [0.0, if p > 0.0 { -1.0 } else { 1.0 }]),
        Move::Power(p) => {
            let name = match (hold.comfort.reach, p > 0.0) {
                (Reach::Both, true) => "RT",
                (Reach::Both, false) | (Reach::Left, false) => "LT",
                (Reach::Left, true) => "LB",
                (Reach::Right, true) => "RB",
                (Reach::Right, false) => "RT",
            };
            key_cap(o, [x, y], [tall * 0.72, tall * 0.62], name, true, sway(hold.time));
        }
    }
}

/// The end of it with the ring and the buttons is what counts, but it is drawn whole, or nobody would know it.
const REMOTE_WIDE: f32 = 2.0;

fn remote(o: &mut Overlay, control: Move, hold: &Hold, [x, y]: [f32; 2], tall: f32) {
    let s = sway(hold.time);
    let mut lit = Lit::default();
    match control {
        // Climbing is the side that is nearer, as a stick is pulled back.
        Move::Fly(way) => lit.ring = Some([0, 1].map(|i| stick_way([way[0], way[1]], hold)[i] * [1.0, -1.0][i])),
        Move::Clicks(spots) => {
            let at = spots[(hold.time / 1.6) as usize % spots.len().max(1)];
            if at == [0.0; 2] { lit.middle = true } else { lit.ring = Some(at) }
        }
        Move::Power(p) => (lit.middle, lit.play) = (p > 0.0, p <= 0.0),
        Move::Look(_) | Move::Turn(_) | Move::Press => lit.middle = true,
        // It sees to these by itself.
        Move::LetGo | Move::Wheels | Move::Named(_) => {}
    }
    remote_art::draw(o, [x, y], tall * REMOTE_WIDE / remote_art::size(1.0)[0], hold.comfort.ring, 1.0, &lit, s);
}

fn finger(o: &mut Overlay, control: Move, hold: &Hold, [x, y]: [f32; 2], tall: f32) {
    let s = sway(hold.time);
    if hold.comfort.tilted && phone(o, control, hold, [x, y], tall) {
        return;
    }
    if let Move::Power(p) = control {
        return key_cap(o, [x, y], [tall * 0.62; 2], if p > 0.0 { "+" } else { "-" }, true, s);
    }
    if matches!(control, Move::Wheels | Move::Press) {
        // This very box is the button.
        return key_cap(o, [x, y], [tall * 0.72, tall * 0.5], "TAP", true, s);
    }
    frame(o, [x - tall * 0.52, y - tall * 0.34], [tall * 1.04, tall * 0.68], 2.5, QUIET);
    let slide = |o: &mut Overlay, from: [f32; 2], way: [f32; 2]| {
        let to = [from[0] + way[0] * tall * 0.24 * s, from[1] - way[1] * tall * 0.2 * s];
        o.line(from, to, 5.0, LIVE);
        knob(o, to, tall * 0.1, LIVE);
    };
    match control {
        // Up is climb where a thumb points. Where it is the stick it is down, unless the player has asked for the other.
        Move::Fly([right, up]) => slide(o, [x, y], [right, if hold.comfort.pulls && !hold.comfort.up { -up } else { up }]),
        Move::Look(side) | Move::Turn(side) => {
            // A second finger, while the first may stay.
            knob(o, [x - tall * 0.28, y], tall * 0.08, QUIET);
            slide(o, [x + tall * 0.06, y], [side, 0.0]);
        }
        _ => {}
    }
}

/// What to do with a phone that is tilted to steer, and with the lever at its edge. False when it is something that a
/// finger does as ever.
fn phone(o: &mut Overlay, control: Move, hold: &Hold, [x, y]: [f32; 2], tall: f32) -> bool {
    let s = sway(hold.time);
    let way = match control {
        Move::Fly([right, up]) => [right, if hold.comfort.up { -up } else { up }],
        Move::LetGo => [0.0; 2],
        Move::Power(p) => {
            let (long, end) = (tall * 0.36, if p > 0.0 { -1.0 } else { 1.0 });
            o.line([x, y - long], [x, y + long], 3.0, QUIET);
            o.line([x - tall * 0.1, y], [x + tall * 0.1, y], 2.5, QUIET);
            knob(o, [x, y + end * long * (1.6 * s - 0.8)], tall * 0.12, LIVE);
            return true;
        }
        _ => return false,
    };
    // Turned like a wheel, or with its top edge nearer and so larger.
    let (turn, near) = (way[0] * 0.45 * s, way[1] * 0.28 * s);
    let (sin, cos) = (guns_core::math::sin(f64::from(turn)) as f32, guns_core::math::cos(f64::from(turn)) as f32);
    let corner = |a: f32, b: f32| {
        let (px, py) = (a * tall * 0.38 * (1.0 - b * near), b * tall * 0.21 * (1.0 - near.abs()));
        [x + px * cos - py * sin, y + px * sin + py * cos]
    };
    let ink = if control == Move::LetGo { QUIET } else { LIVE };
    let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
    (0..4).for_each(|i| o.line(corners[i], corners[(i + 1) % 4], 4.0, ink));
    // How it was.
    frame(o, [x - tall * 0.38, y - tall * 0.21], [tall * 0.76, tall * 0.42], 1.5, [QUIET[0], QUIET[1], QUIET[2], 0.4]);
    true
}

/// One key by what it does, `size` across, lit while it is held.
pub(super) fn key(o: &mut Overlay, at: [f32; 2], size: f32, what: u32, held: bool, hold: &Hold) {
    cap(o, at, [size; 2], key_for(what, hold), held, 1.0);
}

/// The control and a word, large. `both` ways will do, so it is drawn going one way and then the other.
#[allow(clippy::too_many_arguments)]
pub(super) fn large(o: &mut Overlay, control: Move, [words, note]: [&str; 2], both: bool, hold: &Hold, middle: [f32; 2], tall: f32, most: f32) {
    let other = both && (hold.time / 1.6) as i64 % 2 == 1;
    let control = match control {
        Move::Fly([x, y]) if other => Move::Fly([-x, y]),
        Move::Power(p) if other => Move::Power(-p),
        Move::Turn(t) if other => Move::Turn(-t),
        c => c,
    };
    let picture = picture_width(control, hold, tall);
    let gap = 30.0;
    let size = tall * 0.32;
    let size = size.min(size * (most - picture - gap - 60.0) / Overlay::text_width(words, size));
    let small = tall * 0.15;
    let small = small.min(small * (most - picture - gap - 60.0) / Overlay::text_width(note, small).max(1.0));
    let across = picture + gap + Overlay::text_width(words, size).max(Overlay::text_width(note, small)) + 60.0;
    let left = middle[0] - across * 0.5;
    sheet::card(o, [left, middle[1] - tall * 0.5], [across, tall]);
    draw_hands(o, control, hold, [left + 30.0 + picture * 0.5, middle[1]], tall * 0.94);
    if both && matches!(hold.device, Device::Keyboard | Device::None) && let Move::Fly([x, _]) = control {
        // Both keys are the answer, so both are lit.
        let t = tall * 0.94;
        cap(o, [left + 30.0 + picture * 0.5 - x * (0.38 * t + 6.0), middle[1] + 0.19 * t + 3.0], [0.38 * t; 2], key_for(if x > 0.0 { key::LEFT } else { key::RIGHT }, hold), true, 0.0);
    }
    let (x, up) = (left + 30.0 + picture + gap, if note.is_empty() { 0.5 * size } else { 0.22 * size });
    o.text(words, [x, middle[1] + up], Align::Left, size, WHITE);
    o.text(note, [x, middle[1] + up + 2.0 * small], Align::Left, small, QUIET);
}

/// What is printed on a key.
fn printed(bit: u8) -> &'static str {
    const NAMES: [&str; 28] =
        ["UP", "DN", "LF", "RT", "A", "D", "W", "S", "SPACE", "G", "H", "R", "T", "C", "P", "I", "J", "K", "L", "ENTER", "ESC", "X", "TAB", "SHIFT", "1", "2", "3", "B"];
    NAMES.get(bit as usize).copied().unwrap_or("")
}

/// The wheels move over when one hand has G for something else: see comfort.rs.
fn gear_key(hold: &Hold) -> u8 {
    let key = match hold.comfort.reach {
        Reach::Both => key::G,
        Reach::Left => key::R,
        Reach::Right => key::K,
    };
    hold.comfort.place(Kind::Key, key.trailing_zeros() as u8)
}

/// Which key does this now, in whichever arrangement.
fn key_for(want: u32, hold: &Hold) -> u8 {
    let c = hold.comfort;
    let arranged = match c.reach {
        Reach::Both => want,
        Reach::Left => match want {
            key::UP => key::W,
            key::DOWN => key::S,
            key::LEFT => key::A,
            key::RIGHT => key::D,
            key::W => key::T,
            key::S => key::G,
            other => other,
        },
        Reach::Right => match want {
            key::W => key::P,
            key::S => key::L,
            other => other,
        },
    };
    c.place(Kind::Key, arranged.trailing_zeros() as u8)
}

fn keys(o: &mut Overlay, control: Move, hold: &Hold, [x, y]: [f32; 2], tall: f32) {
    let s = sway(hold.time);
    // Four keys as they lie on a keyboard.
    let four = |o: &mut Overlay, names: [u8; 4], live: [bool; 4]| {
        let (w, h) = (tall * 0.38, tall * 0.38);
        let (dx, dy) = (w + 6.0, h * 0.5 + 3.0);
        let spots = [[x, y - dy], [x, y + dy], [x - dx, y + dy], [x + dx, y + dy]];
        for i in 0..4 {
            cap(o, spots[i], [w, h], names[i], live[i], s);
        }
    };
    let all = |set: [u32; 4]| set.map(|k| key_for(k, hold));
    let arrows = [key::UP, key::DOWN, key::LEFT, key::RIGHT];
    match control {
        Move::Fly(way) => {
            let [right, up] = stick_way(way, hold);
            // Climbing is the key nearest the player: back.
            four(o, all(arrows), [up < -0.3, up > 0.3, right < -0.3, right > 0.3]);
        }
        Move::LetGo => four(o, all(arrows), [false; 4]),
        Move::Look(side) => match hold.comfort.reach {
            Reach::Both => four(o, all([key::I, key::K, key::J, key::L]), [false, false, side < 0.0, side > 0.0]),
            _ => {
                let held = if hold.comfort.reach == Reach::Left { key::SPACE } else { key::ENTER };
                cap(o, [x - tall * 0.2, y], [tall * 0.8, tall * 0.38], key_for(held, hold), true, 1.0);
                cap(o, [x + tall * 0.45, y], [tall * 0.38; 2], key_for(if side > 0.0 { key::RIGHT } else { key::LEFT }, hold), true, s);
            }
        },
        Move::Named(_) | Move::Clicks(_) => {}
        Move::Press => cap(o, [x, y], [tall * 0.95, tall * 0.5], key_for(key::ENTER, hold), true, s),
        Move::Wheels => cap(o, [x, y], [tall * 0.52; 2], gear_key(hold), true, s),
        Move::Turn(side) => {
            for (dx, k, live) in [(-0.3, key::A, side < 0.0), (0.3, key::D, side > 0.0)] {
                cap(o, [x + dx * tall, y], [tall * 0.5; 2], key_for(k, hold), live, s);
            }
        }
        Move::Power(p) => cap(o, [x, y], [tall * 0.52; 2], key_for(if p > 0.0 { key::W } else { key::S }, hold), true, s),
    }
}

/// A key by its bit: arrows are drawn as arrows.
fn cap(o: &mut Overlay, at: [f32; 2], size: [f32; 2], bit: u8, live: bool, down: f32) {
    let arrow = match 1u32 << bit {
        key::UP => Some([0.0, -1.0]),
        key::DOWN => Some([0.0, 1.0]),
        key::LEFT => Some([-1.0, 0.0]),
        key::RIGHT => Some([1.0, 0.0]),
        _ => None,
    };
    key_cap(o, at, size, if arrow.is_some() { "" } else { printed(bit) }, live, down);
    if let Some([dx, dy]) = arrow {
        let (ink, r) = (if live { LIVE } else { QUIET }, size[1] * 0.2);
        let tip = [at[0] + dx * r, at[1] + dy * r];
        o.line([at[0] - dx * r, at[1] - dy * r], tip, 3.0, ink);
        for side in [1.0, -1.0] {
            o.line(tip, [tip[0] - dx * r * 0.8 + dy * r * 0.8 * side, tip[1] - dy * r * 0.8 + dx * r * 0.8 * side], 3.0, ink);
        }
    }
}

/// A key or trigger with its name on. The one to use is outlined thickly, and goes down.
fn key_cap(o: &mut Overlay, [x, y]: [f32; 2], [w, h]: [f32; 2], name: &str, live: bool, down: f32) {
    let ink = if live { LIVE } else { QUIET };
    let inset = if live { 3.0 * down } else { 0.0 };
    if live {
        o.panel([x - w * 0.5 + inset, y - h * 0.5 + inset], [w - 2.0 * inset, h - 2.0 * inset], 6.0, [LIVE[0], LIVE[1], LIVE[2], 0.08 + 0.25 * down]);
    }
    frame(o, [x - w * 0.5 + inset, y - h * 0.5 + inset], [w - 2.0 * inset, h - 2.0 * inset], if live { 4.0 } else { 2.0 }, ink);
    if !name.is_empty() {
        let size = (h * 0.42).min(w * 0.8 / Overlay::text_width(name, 1.0));
        o.text(name, [x, y + size * 0.5], Align::Middle, size, ink);
    }
}

fn knob(o: &mut Overlay, [x, y]: [f32; 2], r: f32, ink: Ink) {
    o.panel([x - r, y - r], [2.0 * r, 2.0 * r], r, ink);
}

pub fn frame(o: &mut Overlay, [x, y]: [f32; 2], [w, h]: [f32; 2], line: f32, ink: Ink) {
    let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    (0..4).for_each(|i| o.line(corners[i], corners[(i + 1) % 4], line, ink));
}

/// A box that closes in on something the first time it is pointed at. `age` is 0..1.
pub fn point_out(o: &mut Overlay, [x0, y0, x1, y1]: [f32; 4], age: f32) {
    let out = 12.0 + 60.0 * (1.0 - age * 6.0).max(0.0);
    let ink = [LIVE[0], LIVE[1], LIVE[2], (1.0 - age).min(0.25) * 4.0];
    let from = o.mark();
    frame(o, [x0 - out, y0 - out], [x1 - x0 + 2.0 * out, y1 - y0 + 2.0 * out], 3.5, ink);
    o.shade_since(from, [EDGE[0], EDGE[1], EDGE[2], EDGE[3] * ink[3]]);
}

/// The button that says it again, for the card and the menu.
pub fn again_button(device: Device) -> &'static str {
    match device {
        Device::Pad => "Ⓑ",
        Device::Remote => "THE MIDDLE",
        Device::Touch => "TAP THE WORDS",
        _ => "H",
    }
}

/// The way past the first flight for those who fly, in one press.
pub fn way_out(device: Device) -> &'static str {
    match device {
        Device::Pad => "I ALREADY FLY: PRESS Ⓨ",
        Device::Remote => "I ALREADY FLY: BACK, THEN SKIP",
        Device::Touch => "I ALREADY FLY: TAP HERE",
        _ => "I ALREADY FLY: PRESS P",
    }
}

/// Whether the player has just said so. None of these is what somebody new tries first.
pub fn already_flies(input: &guns_core::DeviceInput) -> bool {
    let press = |b: u32| input.pressed & b != 0;
    match Device::from_u32(input.device) {
        Device::Pad => press(button::Y),
        // There it is the brake, which the first flight asks for. The menu has a line for it.
        Device::Remote => false,
        // On those words themselves: see glass.rs.
        Device::Touch => false,
        _ => input.keys_pressed & key::P != 0,
    }
}

/// Whether the player has just asked to hear it again.
pub fn asks_again(input: &guns_core::DeviceInput) -> bool {
    let press = |b: u32| input.pressed & b != 0;
    match Device::from_u32(input.device) {
        // There it is power, and it is not asked for a second time by accident.
        Device::Remote => false,
        Device::Pad | Device::Touch => press(button::B),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every control, on every device, in every arrangement and size: inside the picture, and never on top
    /// of the numbers in the corners.
    #[test]
    fn captions_fit_between_the_numbers() {
        let line = Line { who: "HALO", text: "Something in her pulls you up before you hit. Don't make her use it.".into() };
        let upright = Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] };
        let lying = Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] };
        for (display, glass) in [
            ((1920, 1080), None),
            ((2560, 1664), None),
            ((1280, 960), None),
            ((844, 390), Some(lying)),
            ((390, 844), Some(upright)),
        ] {
            for device in [Device::Pad, Device::Remote, Device::Keyboard, Device::Touch] {
                for reach in [Reach::Both, Reach::Left, Reach::Right] {
                    for (large, tilted) in [(false, false), (true, false), (true, true)] {
                        let comfort = Comfort { large, reach, tilted, ..Default::default() };
                        for control in [Move::Fly([1.0, 0.0]), Move::Fly([0.0, -1.0]), Move::Power(1.0), Move::Look(1.0), Move::Turn(1.0), Move::LetGo, Move::Wheels] {
                            let mut o = Overlay::new(display);
                            let mut hold = Hold::new(device, &comfort, glass, o.width, 1.2, false);
                            // Once as a truck has it, and once as an aircraft: the lever of that is the right stick.
                            hold.flying = control == Move::Fly([0.0, -1.0]);
                            hold.helicopter = control == Move::Turn(1.0);
                            draw(&mut o, &Caption { line: Some(line.clone()), control: Some(control), urge: 1.0, ..Default::default() }, &hold, false);
                            let [l, t, r, b] = o.bounds();
                            let k = display.1 as f32 / HEIGHT;
                            let room = if o.width > NARROW { 210.0 * k } else { 0.0 };
                            assert!(l > room && r < display.0 as f32 - room && t > if o.width > NARROW { 0.35 } else { 0.2 } * display.1 as f32 && b < display.1 as f32, "{display:?} {device:?} {large} {control:?} {:?}", o.bounds());
                        }
                    }
                }
            }
        }
    }
}
