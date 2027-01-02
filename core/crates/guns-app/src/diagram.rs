//! An unobtrusive, faint outline of whatever controller is in the player's hands, in a corner of the screen,
//! with a few words on each control that does something in the current mode.
//!
//! It reads the same control-word tables the game reads (`hud::words::card`, which delegates to `remote::card`),
//! never a second hand-written list. It shows the first time a mode is ever used with that controller, fades once
//! its core controls have been used, and is not shown again by itself: which modes are known is kept in the career.
//! It comes back with one button (`L3`, or `OPTIONS` / `SELECT` via the controls card) or whenever the player pauses.
//! Driving starts with the diagram put away.

use crate::hud::{self, Shown};
use guns_core::frame::Leg;
use guns_core::{Device, DeviceInput, button};
use guns_render::overlay::{Align, Ink, Overlay};

/// Minimum text size on a 1080p television, in overlay units: readable from the couch.
pub const TV_TEXT_MIN: f32 = 18.0;
const LABEL_SIZE: f32 = 18.5;
const NOTE_SIZE: f32 = 18.5;
const PAD_RIGHT: f32 = hud::SAFE;
const PAD_TOP: f32 = 64.0;

/// Seconds the picture stays at full visibility before it may begin to fade once controls are used.
const MIN_SHOW: f64 = 4.0;
/// Seconds it lingers after every core control of the mode has been tried.
const HOLD_AFTER_USED: f64 = 2.5;
/// Seconds of active play after which it fades even if one control has not been tried.
const MAX_SHOW: f64 = 15.0;
/// Seconds over which it fades out.
const FADE_OUT: f64 = 2.0;
/// How many controls somebody new is told, one after another. The others are on the pause page.
pub const TOLD: usize = 3;
/// Seconds one of them is there if nobody does it, counted from the first thing done, and seconds it has to be done for.
const EACH: f64 = 5.0;
const DONE: f64 = 0.5;

/// Physical controls on a twin-stick controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadSlot {
    Lt = 0,
    Rt = 1,
    Lb = 2,
    Rb = 3,
    LeftStick = 4,
    RightStick = 5,
    Dpad = 6,
    A = 7,
    B = 8,
    X = 9,
    Y = 10,
    R3 = 11,
    Menu = 12,
}

impl PadSlot {
    pub const COUNT: usize = 13;
    pub const ALL: [PadSlot; Self::COUNT] = [
        PadSlot::Lt,
        PadSlot::Rt,
        PadSlot::Lb,
        PadSlot::Rb,
        PadSlot::LeftStick,
        PadSlot::RightStick,
        PadSlot::Dpad,
        PadSlot::A,
        PadSlot::B,
        PadSlot::X,
        PadSlot::Y,
        PadSlot::R3,
        PadSlot::Menu,
    ];

    pub const fn bit(self) -> u32 {
        1 << (self as u32)
    }

    /// Meta controls are shown when bound, but the player does not have to press them for the diagram to fade.
    pub const fn is_core(self) -> bool {
        !matches!(self, PadSlot::Menu | PadSlot::R3)
    }
}

/// Physical controls on the sideways television remote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RemoteSlot {
    Ring = 0,
    Middle = 1,
    PlayPause = 2,
    Back = 3,
}

impl RemoteSlot {
    pub const COUNT: usize = 4;
    pub const ALL: [RemoteSlot; Self::COUNT] = [RemoteSlot::Ring, RemoteSlot::Middle, RemoteSlot::PlayPause, RemoteSlot::Back];

    pub const fn bit(self) -> u32 {
        1 << (self as u32)
    }

    pub const fn is_core(self) -> bool {
        !matches!(self, RemoteSlot::Back)
    }
}

/// Optional seat or phase filter for modes whose control table holds two roles at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    All,
    Flying,
    Hoist,
    Driving,
    Ramp,
    Wing,
    Landing,
    Cruise,
}

/// What the current mode's real binding table says each control does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapped {
    pub pad: [Option<String>; PadSlot::COUNT],
    pub remote: [Option<String>; RemoteSlot::COUNT],
    /// Passive facts from the table, such as "THE ENGINE: FULL POWER, BY ITSELF" or "IT GOES BY ITSELF".
    pub notes: Vec<String>,
    /// Bitmask of core slots that should be tried before the picture fades out.
    pub core_mask: u32,
}

impl Mapped {
    pub fn pad_mask(&self) -> u32 {
        PadSlot::ALL.into_iter().filter(|s| self.pad[*s as usize].is_some()).fold(0, |m, s| m | s.bit())
    }

    pub fn remote_mask(&self) -> u32 {
        RemoteSlot::ALL.into_iter().filter(|s| self.remote[*s as usize].is_some()).fold(0, |m, s| m | s.bit())
    }

    fn set_pad(&mut self, slot: PadSlot, text: String) {
        if text.is_empty() {
            return;
        }
        let entry = &mut self.pad[slot as usize];
        match entry {
            Some(old) => {
                if !old.contains(&text) && old.len() + text.len() < 20 {
                    old.push_str(" / ");
                    old.push_str(&text);
                }
            }
            None => *entry = Some(text),
        }
        if slot.is_core() {
            self.core_mask |= slot.bit();
        }
    }

    fn set_remote(&mut self, slot: RemoteSlot, text: String) {
        if text.is_empty() {
            return;
        }
        let entry = &mut self.remote[slot as usize];
        match entry {
            Some(old) => {
                if !old.contains(&text) && old.len() + text.len() < 22 {
                    old.push_str(" / ");
                    old.push_str(&text);
                }
            }
            None => *entry = Some(text),
        }
        if slot.is_core() {
            self.core_mask |= slot.bit();
        }
    }
}

/// Which seat or phase player 0 is in right now, so two-role tables show only what applies to this seat.
pub fn active_role(s: &Shown) -> Role {
    if let Some(crew) = s.helo.and_then(|h| h.crew.as_ref()) {
        return if crew.winch == Some(0) && crew.pilot != Some(0) { Role::Hoist } else { Role::Flying };
    }
    if let Some((back, _)) = &s.back {
        return if back.master == Some(0) && back.pilot != Some(0) { Role::Ramp } else { Role::Driving };
    }
    if s.rally.is_some() { return Role::Driving; }
    if let Some((tow, _)) = &s.tow {
        return if tow.by_the_wing == Some(0) { Role::Wing } else { Role::Driving };
    }
    if s.device == Device::Remote && !s.own && s.helo.is_none() && s.bush.is_none() && s.race.is_none() && s.pair.is_none() && s.nordo.is_none() && s.quad.is_none() && s.foot.is_none() && s.wheels.is_none() {
        let landing = s.learn.landing.is_some() || !matches!(s.frame.approach.leg, Leg::None | Leg::Away);
        return if landing { Role::Landing } else { Role::Cruise };
    }
    Role::All
}

/// Parse the real control-word rows from `hud::words::card` / `remote::card` into physical controller slots.
pub fn map_rows(device: Device, rows: &[(&str, &str)], role: Role) -> Mapped {
    let mut out = Mapped::default();
    let mut section = Role::All;
    for &(raw_key, raw_what) in rows {
        let (key_role, key) = strip_section(raw_key);
        if let Some(r) = key_role {
            section = r;
        }
        if !applies(role, section, key, raw_what) {
            continue;
        }
        match device {
            Device::Remote => map_remote_row(&mut out, key, raw_what),
            Device::Pad => map_pad_row(&mut out, key, raw_what),
            _ => {}
        }
    }
    out
}

/// Whether a line of the controls is for this seat's role. Shared lines (pause / change seats) belong to every seat.
fn applies(role: Role, section: Role, key: &str, what: &str) -> bool {
    let shared = key == "BACK" || key == "MENU" || what.contains("CHANGE SEATS");
    shared || match role {
        Role::All => true,
        Role::Landing => section == Role::All || section == Role::Landing,
        Role::Cruise => section == Role::All || section == Role::Cruise,
        wanted => section == Role::All || section == wanted,
    }
}

/// What a control is called on a cap, where there is not room for its whole name.
fn short_key(key: &str) -> &str {
    match key {
        "LEFT STICK" => "L STICK",
        "RIGHT STICK" => "R STICK",
        "D-PAD UP" => "UP",
        "D-PAD DOWN" => "DOWN",
        "D-PAD LEFT" => "LEFT",
        "D-PAD RIGHT" => "RIGHT",
        "RIGHT STICK UP / DOWN" | "RIGHT STICK LEFT / RIGHT" => "R STICK",
        "A / D OR Q / E" => "A / D",
        _ => key,
    }
}

/// What a control does, in one line that fits beside its cap: the whole of it when it is short, and else only what comes
/// before its first pause.
fn first_pause(what: &str) -> &str {
    if what.len() <= 22 {
        return what;
    }
    what.split([',', '.', ';']).next().unwrap_or(what).trim()
}

/// The first four lines of the controls for this seat, with the way back and the menu left out: they are on the pause page.
fn four<'a>(rows: &[(&'a str, &'a str)], role: Role) -> Vec<(&'a str, &'a str)> {
    let mut section = Role::All;
    let mut out = Vec::new();
    for &(raw_key, raw_what) in rows {
        let (key_role, key) = strip_section(raw_key);
        if let Some(r) = key_role {
            section = r;
        }
        let what = first_pause(raw_what);
        // A fact and not a control, such as "THE ENGINE: FULL POWER, BY ITSELF", has no cap.
        if key == "MENU" || key == "BACK" || key.starts_with("THE ") || key.contains(',') || what.is_empty() || !applies(role, section, key, raw_what) {
            continue;
        }
        out.push((key, what));
        if out.len() == 4 {
            break;
        }
    }
    out
}

/// Which controls do each of the first few lines, for `Tracker::tell`. Nothing is there for a line that is not.
pub fn told(device: Device, rows: &[(&str, &str)], role: Role) -> [u32; TOLD] {
    let mut out = [0; TOLD];
    for (mask, (key, what)) in out.iter_mut().zip(four(rows, role)) {
        let one = map_rows(device, &[(key, what)], Role::All);
        *mask = if device == Device::Keyboard { keys(key) } else { one.pad_mask() | one.remote_mask() };
    }
    out
}

/// The corner of a lesson: a cap and a word, in place of the small crowded picture of the pad. `one` is the line that is being
/// told; somebody who asked has four of them. The whole picture is kept for the pause page, where there is room for it.
fn caps(o: &mut Overlay, rows: &[(&str, &str)], role: Role, one: Option<usize>, k: f32, top: f32, alpha: f32) {
    use crate::sheet;
    let mut lines = four(rows, role);
    for line in &mut lines { line.0 = short_key(line.0); }
    if let Some(one) = one {
        let last = lines.len().min(TOLD).saturating_sub(1);
        lines = lines.get(one.min(last)).copied().into_iter().collect();
    }
    if lines.is_empty() {
        return;
    }
    let (cap, step, pad, size, most) = (40.0 * k, 50.0 * k, 16.0 * k, 24.0 * k, 600.0 * k);
    let key = |on: &str| sheet::cap_width(on, k);
    // What is on a cap that steers or points is drawn, not set.
    let drawn = |on: &str| matches!(on, "UP" | "DOWN" | "LEFT" | "RIGHT" | "STICK" | "RING" | "SLIDE");
    let fits = |on: &str, word: &str| size.min((most - 2.0 * pad - key(on) - 12.0 * k) / Overlay::text_width(word, 1.0).max(1.0));
    let wide = lines.iter().map(|(on, word)| key(on) + 12.0 * k + Overlay::text_width(word, fits(on, word))).fold(0.0f32, f32::max) + 2.0 * pad;
    let tall = step * lines.len() as f32 - (step - cap) + 2.0 * pad;
    let left = (o.width - PAD_RIGHT - wide).max(PAD_RIGHT);
    // Where the corner has a figure or a line in it the card stands lower. It takes its whole room, not only that of its
    // words, so that nothing sticks out from under it: `where_clear` leaves it out if there is no room at all.
    let top = [top, top + 130.0, top + 260.0].into_iter().find(|t| o.is_clear([left - 8.0, *t, left + wide, t + tall])).unwrap_or(top);
    sheet::glass(o, [left, top], [wide, tall], alpha);
    o.keep([left, top, left + wide, top + tall]);
    let ink = |c: Ink| [c[0], c[1], c[2], c[3] * alpha];
    for (i, (on, word)) in lines.iter().enumerate() {
        let (x, y) = (left + pad, top + pad + i as f32 * step);
        sheet::cap_faded(o, [x, y], k, on, drawn(on), alpha);
        let size = fits(on, word);
        o.text(word, [x + key(on) + 12.0 * k, sheet::middle([0.0, y, 0.0, y + cap], size)], Align::Left, size, ink(sheet::WHITE));
    }
}

/// Separate an optional role prefix (`"FLYING: ..."`, `"HOIST: ..."`, `"DRIVING: ..."`, `"ON THE RAMP: ..."`,
/// `"AT THE WING: ..."`, `"LANDING: ..."`) from the control name.
fn strip_section(key: &str) -> (Option<Role>, &str) {
    let prefixes = [
        ("FLYING: ", Role::Flying),
        ("HOIST: ", Role::Hoist),
        ("DRIVING: ", Role::Driving),
        ("ON THE RAMP: ", Role::Ramp),
        ("AT THE WING: ", Role::Wing),
        ("LANDING: ", Role::Landing),
    ];
    for (prefix, role) in prefixes {
        if let Some(rest) = key.strip_prefix(prefix) {
            return (Some(role), rest);
        }
    }
    (None, key)
}

/// Condense a table description to a short, couch-readable callout without inventing new meanings.
fn short_what(what: &str) -> String {
    let first = what.split(". ").next().unwrap_or(what).trim();
    let first = first.strip_prefix("HELD: ").unwrap_or(first);
    let first = first.strip_prefix("THE ").unwrap_or(first);
    let first = first.strip_suffix(" TOO").unwrap_or(first);
    let first = first.strip_suffix(" VIEW").unwrap_or(first);
    if first == "COCKPIT OR CHASE" || first == "OTHER" {
        return "VIEW".into();
    }
    if first == "PULL PAST THE LIMIT" {
        return "PAST LIMIT".into();
    }
    if first == "ROLL, AND PULL OR PUSH" {
        return "ROLL/PULL".into();
    }
    if first == "POWER / BURNER" {
        return "POWER/BURNER".into();
    }
    if first == "LESS / BRAKE" {
        return "LESS/BRAKE".into();
    }
    if first == "SLOW, BRAKE" {
        return "SLOW/BRAKE".into();
    }
    if first == "LOOK ROUND" {
        return "LOOK".into();
    }
    if first.chars().count() <= 13 {
        return first.to_string();
    }
    if let Some((before, _)) = first.split_once(',') && before.chars().count() <= 13 {
        return before.trim().to_string();
    }
    let mut kept = String::new();
    for word in first.split_ascii_whitespace() {
        let next_len = if kept.is_empty() { word.len() } else { kept.len() + 1 + word.len() };
        if next_len > 13 && !kept.is_empty() {
            break;
        }
        if !kept.is_empty() {
            kept.push(' ');
        }
        kept.push_str(word);
    }
    kept
}

/// Split a paired description `"A / B"` or `"A, B"` for a paired control key (`"RT / LT"` etc.).
fn split_pair(what: &str) -> (String, String) {
    if let Some((a, b)) = what.split_once(" / ") {
        return (short_what(a), short_what(b));
    }
    if let Some((a, b)) = what.split_once(", ") && a.chars().count() <= 12 && b.chars().count() <= 12 {
        return (short_what(a), short_what(b));
    }
    if what.contains("POWER") && what.contains("BRAKE") {
        return ("POWER".into(), "LESS / BRAKE".into());
    }
    let s = short_what(what);
    (s.clone(), s)
}

fn map_pad_row(out: &mut Mapped, key: &str, what: &str) {
    // Passive notes (no physical control).
    if key.is_empty() || key == "THE ENGINE" || key == "LET GO" {
        let note = if key.is_empty() { what.to_string() } else { format!("{key}: {what}") };
        if !out.notes.contains(&note) {
            out.notes.push(note);
        }
        return;
    }
    // Keep positional help independent of the legends printed on a pad.
    let key = match key {
        "BOTTOM BUTTON" => "Ⓐ",
        "TOP BUTTON" => "Ⓨ",
        "LEFT TRIGGER" => "LT",
        "RIGHT TRIGGER" => "RT",
        _ => key,
    };
    // Paired shoulder/trigger/face rows.
    let pairs: &[(&str, PadSlot, PadSlot)] = &[
        ("RT / LT", PadSlot::Rt, PadSlot::Lt),
        ("LT / RT", PadSlot::Lt, PadSlot::Rt),
        ("RT LT", PadSlot::Rt, PadSlot::Lt),
        ("BOTH TRIGGERS", PadSlot::Lt, PadSlot::Rt),
        ("RB / LB", PadSlot::Rb, PadSlot::Lb),
        ("LB / RB", PadSlot::Lb, PadSlot::Rb),
        ("RB / Ⓧ", PadSlot::Rb, PadSlot::X),
        ("Ⓐ / Ⓑ", PadSlot::A, PadSlot::B),
        ("Ⓧ / Ⓑ", PadSlot::X, PadSlot::B),
    ];
    for &(pat, a, b) in pairs {
        if key == pat {
            let (wa, wb) = split_pair(what);
            out.set_pad(a, wa);
            out.set_pad(b, wb);
            return;
        }
    }
    if key.starts_with("LEFT STICK") {
        out.set_pad(PadSlot::LeftStick, short_what(what));
    } else if key.starts_with("RIGHT STICK") {
        out.set_pad(PadSlot::RightStick, short_what(what));
    } else if key.starts_with("HOLD RB") {
        out.set_pad(PadSlot::Rb, short_what(what));
    } else if key.starts_with("HOLD LB") {
        out.set_pad(PadSlot::Lb, short_what(what));
    } else if key == "RT" || key.starts_with("RT,") || key.starts_with("RT ") {
        out.set_pad(PadSlot::Rt, short_what(what));
    } else if key == "LT" || key.starts_with("LT,") || key.starts_with("LT ") {
        out.set_pad(PadSlot::Lt, short_what(what));
    } else if key == "RB" || key.starts_with("RB,") || key.starts_with("RB ") {
        out.set_pad(PadSlot::Rb, short_what(what));
    } else if key == "LB" || key.starts_with("LB,") || key.starts_with("LB ") {
        out.set_pad(PadSlot::Lb, short_what(what));
    } else if key.starts_with("D-PAD") {
        // Timing display is a developer toggle; keep gear/trim/hook/stabilisation clean if already set.
        if !what.contains("TIMING") || out.pad[PadSlot::Dpad as usize].is_none() {
            out.set_pad(PadSlot::Dpad, short_what(what));
        }
    } else if key == "R3" {
        out.set_pad(PadSlot::R3, short_what(what));
    } else if key == "MENU" {
        out.set_pad(PadSlot::Menu, short_what(what));
    } else if key.contains('Ⓐ') {
        out.set_pad(PadSlot::A, short_what(what));
    } else if key.contains('Ⓑ') {
        out.set_pad(PadSlot::B, short_what(what));
    } else if key.contains('Ⓧ') {
        out.set_pad(PadSlot::X, short_what(what));
    } else if key.contains('Ⓨ') {
        out.set_pad(PadSlot::Y, short_what(what));
    }
}

fn map_remote_row(out: &mut Mapped, key: &str, what: &str) {
    if key.is_empty() || key == "THE ENGINE" {
        let note = if key.is_empty() { what.to_string() } else { format!("{key}: {what}") };
        if !out.notes.contains(&note) {
            out.notes.push(note);
        }
        return;
    }
    // The generic word limit loses the direction of both speed changes.
    match (key,what) {
        (_, "5 KNOTS FASTER") => return out.set_remote(RemoteSlot::Middle, "+5 KT".into()),
        (_, "5 KNOTS SLOWER") => return out.set_remote(RemoteSlot::PlayPause, "-5 KT".into()),
        (_, "LEAN ON WHAT IT DOES") => return out.set_remote(RemoteSlot::Ring, "STEER".into()),
        ("HOLD THE MIDDLE", "GO AROUND") => return out.set_remote(RemoteSlot::Middle, "HOLD GO AROUND".into()),
        _ => {}
    }
    if key == "MIDDLE, PLAY / PAUSE" {
        let (a, b) = split_pair(what);
        out.set_remote(RemoteSlot::Middle, a);
        out.set_remote(RemoteSlot::PlayPause, b);
        return;
    }
    if key.contains("PLAY / PAUSE") || key.starts_with("STANDING:") {
        out.set_remote(RemoteSlot::PlayPause, short_what(what));
    } else if key.contains("MIDDLE") {
        out.set_remote(RemoteSlot::Middle, short_what(what));
    } else if key == "BACK" {
        out.set_remote(RemoteSlot::Back, short_what(what));
    } else if key.contains("RING") || key.contains("SIDE") || key == "LEFT" || key == "LEFT OR RIGHT" || key.contains("HELD TO ONE") {
        out.set_remote(RemoteSlot::Ring, short_what(what));
    }
}

/// Which physical controls are currently active in `input`, as a slot bitmask.
pub fn live_mask(device: Device, input: &DeviceInput) -> u32 {
    match device {
        Device::Pad => {
            let mut m = 0u32;
            if input.triggers[0] > 0.25 { m |= PadSlot::Lt.bit(); }
            if input.triggers[1] > 0.25 { m |= PadSlot::Rt.bit(); }
            if (input.buttons | input.pressed) & button::LB != 0 { m |= PadSlot::Lb.bit(); }
            if (input.buttons | input.pressed) & button::RB != 0 { m |= PadSlot::Rb.bit(); }
            if input.left[0].abs().max(input.left[1].abs()) > 0.25 { m |= PadSlot::LeftStick.bit(); }
            if input.right[0].abs().max(input.right[1].abs()) > 0.25 { m |= PadSlot::RightStick.bit(); }
            if (input.buttons | input.pressed) & (button::UP | button::DOWN | button::LEFT | button::RIGHT) != 0 { m |= PadSlot::Dpad.bit(); }
            if (input.buttons | input.pressed) & button::A != 0 { m |= PadSlot::A.bit(); }
            if (input.buttons | input.pressed) & button::B != 0 { m |= PadSlot::B.bit(); }
            if (input.buttons | input.pressed) & button::X != 0 { m |= PadSlot::X.bit(); }
            if (input.buttons | input.pressed) & button::Y != 0 { m |= PadSlot::Y.bit(); }
            if (input.buttons | input.pressed) & button::R3 != 0 { m |= PadSlot::R3.bit(); }
            if (input.buttons | input.pressed) & button::MENU != 0 { m |= PadSlot::Menu.bit(); }
            m
        }
        Device::Remote => {
            let mut m = 0u32;
            let ring_bits = button::UP | button::DOWN | button::LEFT | button::RIGHT;
            if input.left[0].abs().max(input.left[1].abs()) > 0.2 || (input.buttons | input.pressed) & ring_bits != 0 {
                m |= RemoteSlot::Ring.bit();
            }
            if (input.buttons | input.pressed) & button::CLICK != 0 { m |= RemoteSlot::Middle.bit(); }
            if (input.buttons | input.pressed) & button::PLAY_PAUSE != 0 { m |= RemoteSlot::PlayPause.bit(); }
            if (input.buttons | input.pressed) & button::MENU != 0 { m |= RemoteSlot::Back.bit(); }
            m
        }
        Device::Keyboard => input.keys | input.keys_pressed,
        _ => 0,
    }
}

/// The keys that a line names, such as `W / S`, `ARROWS` or `A / D OR Q / E`.
fn keys(named: &str) -> u32 {
    use guns_core::key;
    named.split([' ', '/']).fold(0, |all, word| all | match word {
        "ARROWS" => key::UP | key::DOWN | key::LEFT | key::RIGHT,
        "WASD" => key::W | key::A | key::S | key::D,
        "UP" => key::UP,
        "DOWN" => key::DOWN,
        "LEFT" => key::LEFT,
        "RIGHT" => key::RIGHT,
        "SPACE" => key::SPACE,
        "SHIFT" => key::SHIFT,
        "ENTER" => key::ENTER,
        "A" => key::A,
        "B" => key::B,
        "C" => key::C,
        "D" => key::D,
        "G" => key::G,
        "H" => key::H,
        "I" => key::I,
        "J" => key::J,
        "K" => key::K,
        "L" => key::L,
        "P" => key::P,
        "R" => key::R,
        "S" => key::S,
        "T" => key::T,
        "V" => key::V,
        "W" => key::W,
        "X" => key::X,
        "Z" => key::Z,
        _ => 0,
    })
}

/// Snapshot passed to `hud::Shown` each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiagramView {
    /// 0..=1 visibility (0 = faded out, 1 = full faint corner outline).
    pub alpha: f32,
    /// Bitmask of controls currently being pressed/moved by the player.
    pub live: u32,
    /// Current thumb position on the remote ring, if touching.
    pub ring: Option<[f32; 2]>,
    /// True when the active controller uses positional face buttons (e.g. 8BitDo / Switch layout).
    pub by_place: bool,
    /// The one line that somebody new is being told, or the whole card for whoever asked for it.
    pub one: Option<usize>,
}

impl Default for DiagramView {
    fn default() -> DiagramView {
        DiagramView { alpha: 1.0, live: 0, ring: None, by_place: false, one: None }
    }
}

/// Tracks visibility, usage-based fading, mode/controller switching, and one-button toggle.
#[derive(Clone, Debug)]
pub struct Tracker {
    /// (mode tag, device, by_place). When any of these changes, the picture resets freshly.
    key: (u8, Device, bool),
    age: f64,
    used: u32,
    done_for: f64,
    pinned: bool,
    pub(crate) on_request: bool,
    /// Which modes have been shown to the end, one bit for each tag: with a pad, with a pad whose letters lie elsewhere,
    /// and with the remote.
    pub(crate) known: [u32; 4],
    live: u32,
    ring: Option<[f32; 2]>,
    /// The line being told, seconds since anything was done with it there, and seconds it has been done for.
    line: usize,
    there: f64,
    held: f64,
}

impl Default for Tracker {
    fn default() -> Tracker {
        Tracker { key: (0, Device::None, false), age: 0.0, used: 0, done_for: 0.0, pinned: false, on_request: false, known: [0; 4], live: 0, ring: None, line: 0, there: 0.0, held: 0.0 }
    }
}

impl Tracker {
    /// Advance by one frame while in play.
    pub fn step(&mut self, key: (u8, Device, bool), core_mask: u32, input: &DeviceInput, playing: bool, dt: f64) {
        if key != self.key {
            self.key = key;
            self.refresh();
        }
        self.live = live_mask(key.1, input);
        self.ring = (key.1 == Device::Remote && (input.left != [0.0; 2])).then_some(input.left);
        if !playing {
            return;
        }
        self.used |= self.live;
        // Time begins with the first thing done: somebody who only looks has not been told yet.
        self.age += if self.used != 0 { dt } else { 0.0 };
        if core_mask != 0 && (self.used & core_mask) == core_mask && self.age >= MIN_SHOW {
            self.done_for += dt;
        }
        // Watched until it went: this one need not come by itself again.
        if !self.pinned && !self.on_request && self.alpha(false) == 0.0 {
            self.known[self.hand()] |= 1 << key.0;
        }
    }

    /// One control after another, each until it has been done. Whatever was done already is not told at all, and somebody who
    /// has done nothing yet keeps the first.
    pub fn tell(&mut self, told: [u32; TOLD], dt: f64) {
        if self.pinned || self.on_request || self.alpha(false) == 0.0 {
            return;
        }
        if let Some(&mask) = told.get(self.line) {
            self.there += if self.used != 0 { dt } else { 0.0 };
            self.held += if self.live & mask != 0 { dt } else { 0.0 };
            if mask == 0 || self.held >= DONE || self.there >= EACH {
                (self.line, self.there, self.held) = (self.line + 1, 0.0, 0.0);
                while told.get(self.line).is_some_and(|&next| next == 0 || self.used & next != 0) {
                    self.line += 1;
                }
            }
        } else {
            self.done_for = self.done_for.max(HOLD_AFTER_USED) + dt;
        }
    }

    fn hand(&self) -> usize {
        match self.key.1 {
            Device::Remote => 2,
            Device::Keyboard => 3,
            _ => usize::from(self.key.2),
        }
    }

    pub(crate) fn knows(&self) -> bool {
        self.known[self.hand()] & 1 << self.key.0 != 0
    }

    fn put_away(&mut self) {
        (self.age, self.used, self.done_for, self.pinned) = (MAX_SHOW + FADE_OUT, u32::MAX, HOLD_AFTER_USED + FADE_OUT, false);
    }

    /// Bring the picture back or put it away with one press.
    pub fn toggle(&mut self) {
        self.toggle_visible(true);
    }

    pub(crate) fn toggle_visible(&mut self, automatic: bool) {
        if self.pinned || (automatic && self.alpha(false) > 0.1) {
            self.put_away();
        } else {
            self.pinned = true;
            self.age = 0.0;
            self.done_for = 0.0;
        }
    }

    pub(crate) fn pinned(&self) -> bool { self.pinned }

    /// For a new session, or after peeking at the controls card: shown from the start, unless it is known.
    pub fn refresh(&mut self) {
        if self.knows() {
            self.put_away();
        } else {
            (self.age, self.used, self.done_for, self.pinned) = (0.0, 0, 0.0, false);
            (self.line, self.there, self.held) = (0, 0.0, 0.0);
        }
    }

    /// Current visibility, 0..=1. Always 1 when paused or pinned.
    pub fn alpha(&self, paused: bool) -> f32 {
        if paused || self.pinned {
            return 1.0;
        }
        if self.on_request { return 0.; }
        if self.done_for > HOLD_AFTER_USED {
            return (1.0 - (self.done_for - HOLD_AFTER_USED) / FADE_OUT).clamp(0.0, 1.0) as f32;
        }
        if self.age > MAX_SHOW && self.used != 0 {
            return (1.0 - (self.age - MAX_SHOW) / FADE_OUT).clamp(0.0, 1.0) as f32;
        }
        1.0
    }

    pub fn view(&self, paused: bool, by_place: bool) -> DiagramView {
        DiagramView { alpha: self.alpha(paused), live: self.live, ring: self.ring, by_place, one: (!paused && !self.pinned).then_some(self.line) }
    }
}

/// Draw the corner controller picture for the current mode and active controller.
pub fn draw(o: &mut Overlay, s: &Shown) {
    // Phones have on-screen touch controls and small viewports; keep the diagram for TV and desktop.
    if s.glass.is_some() {
        return;
    }
    let paused = s.menu.page == crate::menu::Page::Paused;
    // The keys are on a card of their own there.
    if !matches!(s.device, Device::Pad | Device::Remote) && (paused || s.device != Device::Keyboard) {
        return;
    }
    // At the wheel the pause page has the controls in words beside it, not the small signs of the corner.
    if paused && s.menu.driving && s.card.is_none() {
        return;
    }
    let flying = s.menu.page == crate::menu::Page::Flying && s.crashed.is_none();
    if !(flying || paused) || s.card.is_some() || s.learn.desk.is_some() || s.learn.office.is_some() || s.learn.elsewhere.is_some() {
        return;
    }
    let alpha = if paused { 1.0 } else { s.diagram.alpha };
    if alpha <= 0.01 {
        return;
    }
    // Reserve the full pause panel and seat labels on compact displays.
    if paused && s.space_rows.is_some() && o.width < 1680. { return; }
    let rows = hud::words::card(s);
    let mapped = map_rows(s.device, rows, active_role(s));
    // At the wheel whoever asks sees the whole pad in road signs, and on the pause page with its words.
    let road = (paused || s.diagram.one.is_none()) && s.device == Device::Pad && is_road(&mapped);
    let scale = if s.settings.comfort.large { 1.12 } else { 1.0 };
    // On narrower desktop windows (< 1560 wide at 1080 tall), shrink gracefully so nothing leaves the picture.
    let fit = ((o.width - 2.0 * PAD_RIGHT) / 560.0).clamp(0.75, 1.0);
    let k = scale * fit;
    // In split flight the right-hand pane has its own clock and gate count.
    let top = if flying && s.race.as_ref().is_some_and(|(r, _)| r.racers.len() > 1) { 100.0 } else { PAD_TOP };
    if road {
        draw_pad(o, &mapped, s.diagram, k, alpha, Some(top));
        return;
    }
    // On the pause page the four caps stand at the right of its card, when there is room for them.
    if paused {
        let (left, across) = hud::pause_card(o.width);
        if o.width - PAD_RIGHT - (left + across + 40.0) >= 300.0 {
            caps(o, rows, active_role(s), None, 1.0, 130.0, 1.0);
        }
        return;
    }
    caps(o, rows, active_role(s), s.diagram.one, k, top, alpha);
}

fn fade(ink: Ink, alpha: f32) -> Ink {
    [ink[0], ink[1], ink[2], ink[3] * alpha]
}

const BACK: Ink = [0.008, 0.014, 0.024, 0.48];
const RIM: Ink = [0.78, 0.86, 0.94, 0.24];
const SHELL: Ink = [0.84, 0.90, 0.97, 0.56];
const DIM: Ink = [0.75, 0.82, 0.90, 0.22];
const ACTIVE: Ink = [0.92, 0.96, 1.0, 0.86];
const LEADER: Ink = [0.84, 0.90, 0.97, 0.44];
const LIVE: Ink = [1.0, 0.72, 0.16, 0.96];
const NOTE: Ink = [1.0, 0.82, 0.36, 0.92];
const SHADE: Ink = [0.0, 0.02, 0.03, 0.50];

/// The requested guide takes the centre of the paused view. Keep the
/// same assignments, physical layout and live highlights as the corner.
pub(crate) fn driving_controls(o: &mut Overlay, s: &Shown, rows: &[(&str,&str)]) {
    let mapped = map_rows(Device::Pad, rows, Role::Driving);
    let scale = if s.settings.comfort.large { 4.2 } else { 3.6 };
    let k = ((o.width - 2.0 * PAD_RIGHT) / 286.0).clamp(0.75, scale);
    draw_pad(o, &mapped, s.diagram, k, 1.0, None);
}

/// Road controls use familiar dashboard symbols. Unrecognised assignments
/// fall through to the ordinary guide so a new binding cannot vanish.
fn road_symbol(o: &mut Overlay, label: &str, [x,y]: [f32;2], k: f32, ink: Ink) {
    let at = |a:f32,b:f32| [x+a*k,y+b*k];
    let line = |o: &mut Overlay,a,b,c,d| o.line(at(a,b),at(c,d),1.7*k,ink);
    match label {
        "STEER" => {
            o.ring([x,y],9.*k,1.8*k,ink);
            for (a,b) in [(-8.,-2.),(8.,-2.),(0.,8.)] { line(o,0.,0.,a,b); }
            o.ring([x,y],2.*k,2.*k,ink);
        }
        "HANDBRAKE" | "BRAKE" => {
            o.ring([x,y],8.*k,1.5*k,ink);
            for h in [-1.,1.] {
                for v in [-1.,1.] { line(o,12.*h,0.,10.*h,6.*v); }
            }
            if label == "HANDBRAKE" {
                line(o,-2.,5.,-2.,-4.); line(o,-2.,-4.,2.,-4.);
                line(o,2.,-4.,2.,0.); line(o,2.,0.,-2.,0.);
            } else {
                line(o,0.,-4.,0.,1.); line(o,0.,4.,0.,4.5);
            }
        }
        "GO" => for a in [-5.,2.] {
            for b in [-7.,7.] { line(o,a,b,a+6.,0.); }
        },
        "VIEW" => {
            draw_frame(o,at(-10.,-5.),[20.*k,13.*k],1.7*k,ink);
            o.ring(at(0.,1.5),4.*k,1.6*k,ink);
            line(o,-4.,-8.,4.,-8.);
        }
        "RESET" => {
            for i in 0..16 {
                let arc = |j:i32| { let (s,c) = (j as f32*0.33-1.57).sin_cos(); at(8.*c,8.*s) };
                o.line(arc(i),arc(i+1),1.8*k,ink);
            }
            line(o,0.,-8.,4.,-12.); line(o,0.,-8.,4.,-4.);
        }
        "HORN" => {
            for h in [-1.,1.] { line(o,-8.,3.*h,1.,8.*h); line(o,5.,3.*h,8.,5.*h); }
            line(o,1.,-8.,1.,8.); line(o,-8.,-3.,-8.,3.);
        }
        "LOOK" => {
            for h in [-1.,1.] { for v in [-1.,1.] { line(o,0.,6.*v,10.*h,0.); } }
            o.ring([x,y],3.*k,1.6*k,ink);
        }
        "CAR" => {
            for h in [-1.,1.] {
                line(o,-9.*h,-4.*h,9.*h,-4.*h);
                line(o,9.*h,-4.*h,5.*h,-8.*h);
            }
        }
        _ => unreachable!(),
    }
}

fn road_pad(o: &mut Overlay, mapped: &Mapped, view: DiagramView, scale: f32, alpha: f32, corner: Option<f32>) {
    let k = if corner.is_some() { scale*1.22 } else { scale };
    let (w,h) = (280.*k,152.*k);
    let (x,y) = match corner {
        Some(top) => (o.width-PAD_RIGHT-w,top),
        None => ((o.width-w)*0.5,(1080.-h)*0.5),
    };
    o.panel([x,y],[w,h],12.*k,fade([0.008,0.014,0.024,0.86],alpha));
    let (cx,cy) = (x+w*0.5,y+h*0.5);
    let anchors = draw_pad_outline(o,[cx,cy],k,view.by_place,mapped.pad_mask(),view.live,alpha);
    use PadSlot::*;
    for (slot,dir,row) in [(Lt,-1.,-48.), (Rt,1.,-48.), (Y,1.,-22.), (A,1.,5.), (R3,1.,51.),
        (LeftStick,-1.,if view.by_place { 25. } else { -9. }), (Dpad,-1.,if view.by_place { -9. } else { 25. }),
        (X,1.,-3.), (RightStick,1.,29.)] {
        let Some(label) = &mapped.pad[slot as usize] else { continue };
        let (dx,dy) = if slot == X { (35.,-51.) } else { (115.*dir,row) };
        let ink = if view.live & slot.bit() != 0 { LIVE } else { ACTIVE };
        let end = if slot == X { [cx+dx*k,cy+(dy+13.)*k] } else { [cx+(dx-17.*dir)*k,cy+dy*k] };
        o.line(anchors[slot as usize],end,k.max(1.5),fade(LEADER,alpha));
        road_symbol(o,label,[cx+dx*k,cy+dy*k],k,fade(ink,alpha));
    }
}

/// Faint gamepad outline (ordinary controller or symmetrical positional 8BitDo pad) with callout labels.
/// Whether these are the controls of a car on a pad, which are drawn as road signs.
fn is_road(mapped: &Mapped) -> bool {
    mapped.pad[PadSlot::A as usize].as_deref() == Some("HANDBRAKE") && mapped.notes.is_empty()
        && mapped.pad.iter().flatten().all(|s| matches!(s.as_str(),"STEER"|"BRAKE"|"HANDBRAKE"|"GO"|"RESET"|"VIEW"|"CAR"|"HORN"|"LOOK"))
}

fn draw_pad(o: &mut Overlay, mapped: &Mapped, view: DiagramView, k: f32, alpha: f32, corner: Option<f32>) {
    // Road signs serve in the corner while driving. On the pause page and its card the same picture has words beside its lines.
    if corner.is_some() && is_road(mapped) {
        return road_pad(o,mapped,view,k,alpha,corner);
    }
    let text_h = (LABEL_SIZE * k).max(if o.width >= 1600.0 { TV_TEXT_MIN } else { 14.0 });
    let step = text_h + 11.0 * k;
    let by_place = view.by_place;

    // Order left and right callouts top-to-bottom to match physical button height on the outline.
    let left_order: &[PadSlot] = if by_place {
        &[PadSlot::Lt, PadSlot::Lb, PadSlot::Dpad, PadSlot::LeftStick, PadSlot::Menu]
    } else {
        &[PadSlot::Lt, PadSlot::Lb, PadSlot::LeftStick, PadSlot::Dpad, PadSlot::Menu]
    };
    let right_order: &[PadSlot] = &[PadSlot::Rt, PadSlot::Rb, PadSlot::Y, PadSlot::X, PadSlot::B, PadSlot::A, PadSlot::RightStick, PadSlot::R3];

    let left_items: Vec<(PadSlot, &str)> = left_order.iter().filter_map(|&s| mapped.pad[s as usize].as_deref().map(|w| (s, w))).collect();
    let right_items: Vec<(PadSlot, &str)> = right_order.iter().filter_map(|&s| mapped.pad[s as usize].as_deref().map(|w| (s, w))).collect();

    let max_w = |items: &[(PadSlot, &str)]| items.iter().map(|(_, w)| Overlay::text_width(w, text_h)).fold(0.0f32, f32::max);
    let col_l = max_w(&left_items).max(40.0 * k);
    let col_r = max_w(&right_items).max(40.0 * k);
    let body_w = 122.0 * k;
    let gap = 12.0 * k;
    let pad_x = 12.0 * k;
    let pad_y = 14.0 * k;

    let note_w = mapped.notes.iter().map(|n| Overlay::text_width(n, text_h)).fold(0.0f32, f32::max);
    let max_panel = if o.width >= 1800.0 { 548.0 * k } else { o.width - 2.0 * PAD_RIGHT };
    let panel_w = (pad_x * 2.0 + col_l + gap + body_w + gap + col_r).max(note_w + pad_x * 2.0).min(max_panel);
    let rows_n = left_items.len().max(right_items.len()).max(4);
    let body_h = (rows_n as f32 * step).max(120.0 * k);
    let notes_h = if mapped.notes.is_empty() { 0.0 } else { mapped.notes.len() as f32 * (text_h + 10.0 * k) + 8.0 * k };
    let panel_h = pad_y * 2.0 + body_h + notes_h;

    let (left, top) = match corner {
        Some(top) => ((o.width - PAD_RIGHT - panel_w).max(PAD_RIGHT), top),
        None => ((o.width-panel_w)*0.5, (1080.-panel_h)*0.5),
    };

    o.panel([left, top], [panel_w, panel_h], 14.0 * k, fade(BACK, alpha));
    draw_frame(o, [left, top], [panel_w, panel_h], 1.5, fade(RIM, alpha));

    // Centre the gamepad outline proportionally between the left and right label columns.
    let inner = (panel_w - 2.0 * pad_x - 2.0 * gap - body_w).max(80.0);
    let share_l = (col_l / (col_l + col_r).max(1.0)).clamp(0.32, 0.52);
    let col_l_w = inner * share_l;
    let cx = left + pad_x + col_l_w + gap + body_w * 0.5;
    let cy = top + pad_y + body_h * 0.5;
    let anchors = draw_pad_outline(o, [cx, cy], k * 0.72, by_place, mapped.pad_mask(), view.live, alpha);

    let from = o.mark();
    let col_l_x = cx - body_w * 0.5 - gap;
    let col_r_x = cx + body_w * 0.5 + gap;
    let avail_l = (col_l_x - (left + pad_x)).max(40.0);
    let avail_r = ((left + panel_w - pad_x) - col_r_x).max(40.0);

    for (items, align, col_x, avail, dir) in [
        (&left_items, Align::Right, col_l_x, avail_l, -1.0f32),
        (&right_items, Align::Left, col_r_x, avail_r, 1.0f32),
    ] {
        let total_h = items.len() as f32 * step;
        let y0 = cy - total_h * 0.5 + step * 0.5;
        for (i, &(slot, label)) in items.iter().enumerate() {
            let y = y0 + i as f32 * step;
            let is_live = view.live & slot.bit() != 0;
            let ink = fade(if is_live { LIVE } else { ACTIVE }, alpha);
            let anchor = anchors[slot as usize];
            let elbow = [col_x - dir * 8.0 * k, y];
            o.line(anchor, elbow, 1.5, fade(if is_live { LIVE } else { LEADER }, alpha));
            let fit_h = text_h.min(text_h * avail / Overlay::text_width(label, text_h).max(1.0));
            o.text(label, [col_x, y + fit_h * 0.45], align, fit_h, ink);
        }
    }

    // Passive notes (e.g. "FLIES LEVEL BY ITSELF") centred along the foot of the box.
    for (i, note) in mapped.notes.iter().enumerate() {
        let y = top + pad_y + body_h + 8.0 * k + (i as f32 + 1.0) * (text_h + 6.0 * k) - 4.0 * k;
        let fit_h = NOTE_SIZE.min(NOTE_SIZE * (panel_w - 2.0 * pad_x) / Overlay::text_width(note, NOTE_SIZE).max(1.0));
        o.text(note, [left + panel_w * 0.5, y], Align::Middle, fit_h, fade(NOTE, alpha));
    }
    o.shade_since(from, fade(SHADE, alpha));
}

/// Draw the controller silhouette itself and return each slot's anchor coordinate for leader lines.
fn draw_pad_outline(o: &mut Overlay, [cx, cy]: [f32; 2], k: f32, by_place: bool, active: u32, live: u32, alpha: f32) -> [[f32; 2]; PadSlot::COUNT] {
    let shell = fade(SHELL, alpha);
    let stroke = |slot: PadSlot| {
        if live & slot.bit() != 0 {
            fade(LIVE, alpha)
        } else if active & slot.bit() != 0 {
            fade(ACTIVE, alpha)
        } else {
            fade(DIM, alpha)
        }
    };
    let pt = |dx: f32, dy: f32| [cx + dx * k, cy + dy * k];

    // Outer body outline: symmetrical rounded pill grips for 8BitDo / positional pads;
    // sculpted asymmetric grips for ordinary controllers.
    let contour: &[[f32; 2]] = if by_place {
        &[
            [-46.0, -34.0], [46.0, -34.0], [68.0, -24.0], [78.0, -4.0],
            [74.0, 26.0], [58.0, 44.0], [38.0, 38.0], [26.0, 22.0],
            [-26.0, 22.0], [-38.0, 38.0], [-58.0, 44.0], [-74.0, 26.0],
            [-78.0, -4.0], [-68.0, -24.0],
        ]
    } else {
        &[
            [-44.0, -34.0], [44.0, -34.0], [66.0, -24.0], [78.0, 4.0],
            [76.0, 38.0], [58.0, 48.0], [42.0, 34.0], [30.0, 18.0],
            [-30.0, 18.0], [-42.0, 34.0], [-58.0, 48.0], [-76.0, 38.0],
            [-78.0, 4.0], [-66.0, -24.0],
        ]
    };
    for i in 0..contour.len() {
        o.line(pt(contour[i][0], contour[i][1]), pt(contour[(i + 1) % contour.len()][0], contour[(i + 1) % contour.len()][1]), 2.2 * k, shell);
    }

    // Triggers (LT, RT) along the top edge.
    let lt = pt(-52.0, -48.0);
    let rt = pt(52.0, -48.0);
    draw_pill(o, lt, [24.0 * k, 10.0 * k], stroke(PadSlot::Lt));
    draw_pill(o, rt, [24.0 * k, 10.0 * k], stroke(PadSlot::Rt));

    // Bumpers (LB, RB) just beneath the triggers.
    let lb = pt(-50.0, -34.0);
    let rb = pt(50.0, -34.0);
    o.line(pt(-62.0, -32.0), pt(-36.0, -36.0), 3.6 * k, stroke(PadSlot::Lb));
    o.line(pt(36.0, -36.0), pt(62.0, -32.0), 3.6 * k, stroke(PadSlot::Rb));

    // Left stick & D-pad: swapped vertically between ordinary (stick up) and 8BitDo (D-pad up, symmetrical sticks).
    let (ls, dpad, rs) = if by_place {
        (pt(-26.0, 10.0), pt(-50.0, -8.0), pt(26.0, 10.0))
    } else {
        (pt(-48.0, -10.0), pt(-26.0, 10.0), pt(26.0, 10.0))
    };

    // Draw both thumbsticks.
    for (at, slot) in [(ls, PadSlot::LeftStick), (rs, PadSlot::RightStick)] {
        let ink = stroke(slot);
        o.ring(at, 12.0 * k, 2.0 * k, ink);
        if (active | live) & slot.bit() != 0 {
            o.panel([at[0] - 4.5 * k, at[1] - 4.5 * k], [9.0 * k; 2], 4.5 * k, ink);
        }
    }
    // Right stick click (R3) ring highlight if active.
    if (active | live) & PadSlot::R3.bit() != 0 {
        o.ring(rs, 7.0 * k, 1.6 * k, stroke(PadSlot::R3));
    }

    // D-pad cross.
    let dp_ink = stroke(PadSlot::Dpad);
    o.line([dpad[0] - 9.0 * k, dpad[1]], [dpad[0] + 9.0 * k, dpad[1]], 4.0 * k, dp_ink);
    o.line([dpad[0], dpad[1] - 9.0 * k], [dpad[0], dpad[1] + 9.0 * k], 4.0 * k, dp_ink);

    // Four face buttons in a diamond on the right.
    let face_c = pt(50.0, -8.0);
    let step = 11.5 * k;
    let face = [
        (PadSlot::Y, [face_c[0], face_c[1] - step], "Y"),
        (PadSlot::X, [face_c[0] - step, face_c[1]], "X"),
        (PadSlot::B, [face_c[0] + step, face_c[1]], "B"),
        (PadSlot::A, [face_c[0], face_c[1] + step], "A"),
    ];
    for (slot, at, letter) in face {
        let ink = stroke(slot);
        let r = 5.2 * k;
        o.ring(at, r, 1.8 * k, ink);
        if by_place {
            // Positional pad (e.g. 8BitDo): fill active physical position instead of printing letters that may differ.
            if (active | live) & slot.bit() != 0 {
                o.panel([at[0] - r * 0.68, at[1] - r * 0.68], [r * 1.36; 2], r * 0.68, ink);
            }
        } else {
            // Ordinary controller: draw crisp small letter inside the circle without pulling down Overlay::smallest_text.
            draw_face_letter(o, at, r * 0.9, letter, ink);
        }
    }

    // Centre Menu button.
    let menu = pt(10.0, -14.0);
    let opts = pt(-10.0, -14.0);
    o.ring(opts, 3.6 * k, 1.5 * k, fade(DIM, alpha));
    o.ring(menu, 3.6 * k, 1.5 * k, stroke(PadSlot::Menu));

    let mut anchors = [[cx, cy]; PadSlot::COUNT];
    anchors[PadSlot::Lt as usize] = [lt[0] - 12.0 * k, lt[1]];
    anchors[PadSlot::Rt as usize] = [rt[0] + 12.0 * k, rt[1]];
    anchors[PadSlot::Lb as usize] = [lb[0] - 12.0 * k, lb[1]];
    anchors[PadSlot::Rb as usize] = [rb[0] + 12.0 * k, rb[1]];
    anchors[PadSlot::LeftStick as usize] = [ls[0] - 12.0 * k, ls[1]];
    anchors[PadSlot::RightStick as usize] = [rs[0] + 12.0 * k, rs[1]];
    anchors[PadSlot::Dpad as usize] = [dpad[0] - 10.0 * k, dpad[1]];
    anchors[PadSlot::A as usize] = [face[3].1[0] + 5.0 * k, face[3].1[1]];
    anchors[PadSlot::B as usize] = [face[2].1[0] + 5.0 * k, face[2].1[1]];
    anchors[PadSlot::X as usize] = [face[1].1[0] + 5.0 * k, face[1].1[1]];
    anchors[PadSlot::Y as usize] = [face[0].1[0] + 5.0 * k, face[0].1[1]];
    anchors[PadSlot::R3 as usize] = [rs[0] + 10.0 * k, rs[1] + 5.0 * k];
    anchors[PadSlot::Menu as usize] = [menu[0], menu[1] - 4.0 * k];
    anchors
}

/// Draw a tiny vector A / B / X / Y glyph inside a button circle via line strokes (so it stays decorative and does not
/// skew `Overlay::smallest_text`).
pub(crate) fn draw_face_letter(o: &mut Overlay, [x, y]: [f32; 2], s: f32, letter: &str, ink: Ink) {
    let w = (s * 0.28).max(1.0);
    let mut seg = |a: [f32; 2], b: [f32; 2]| o.line([x + a[0] * s, y + a[1] * s], [x + b[0] * s, y + b[1] * s], w, ink);
    match letter {
        "A" => { seg([-0.6, 0.7], [0.0, -0.7]); seg([0.0, -0.7], [0.6, 0.7]); seg([-0.35, 0.2], [0.35, 0.2]); }
        "B" => { seg([-0.5, -0.7], [-0.5, 0.7]); seg([-0.5, -0.7], [0.3, -0.7]); seg([0.3, -0.7], [0.5, -0.35]); seg([0.5, -0.35], [0.2, 0.0]); seg([-0.5, 0.0], [0.3, 0.0]); seg([0.3, 0.0], [0.55, 0.35]); seg([0.55, 0.35], [0.3, 0.7]); seg([0.3, 0.7], [-0.5, 0.7]); }
        "X" => { seg([-0.55, -0.65], [0.55, 0.65]); seg([0.55, -0.65], [-0.55, 0.65]); }
        "Y" => { seg([-0.55, -0.65], [0.0, 0.0]); seg([0.55, -0.65], [0.0, 0.0]); seg([0.0, 0.0], [0.0, 0.7]); }
        _ => {}
    }
}


fn draw_pill(o: &mut Overlay, [x, y]: [f32; 2], [w, h]: [f32; 2], ink: Ink) {
    draw_frame(o, [x - w * 0.5, y - h * 0.5], [w, h], 1.8, ink);
}

fn draw_frame(o: &mut Overlay, [x, y]: [f32; 2], [w, h]: [f32; 2], thick: f32, ink: Ink) {
    let c = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    (0..4).for_each(|i| o.line(c[i], c[(i + 1) % 4], thick, ink));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::words;
    use crate::remote::{self, PARTS};

    #[test]
    fn landing_remote_distinguishes_speed_taps_from_a_hold() {
        let m = map_rows(Device::Remote,remote::card(remote::Part::Landing),Role::All);
        assert_eq!(m.remote[RemoteSlot::Ring as usize].as_deref(),Some("STEER"));
        assert_eq!(m.remote[RemoteSlot::Middle as usize].as_deref(),Some("+5 KT / HOLD GO AROUND"));
        assert_eq!(m.remote[RemoteSlot::PlayPause as usize].as_deref(),Some("-5 KT"));
    }

    /// Every row of every control-word table for Pad and Remote must map to at least one physical slot or a passive note.
    /// Nothing in the real tables may be silently dropped.
    #[test]
    fn every_real_binding_row_maps_onto_the_picture() {
        let pad_tables: &[(&str, &[(&str, &str)])] = &[
            ("helped", words::controls(Device::Pad, true)),
            ("jet", words::controls(Device::Pad, false)),
            ("own", hud::own_rows(Device::Pad)),
            ("helicopter", words::in_helicopter(Device::Pad)),
            ("tandem", words::in_tandem(Device::Pad)),
            ("raid", words::in_raid(Device::Pad)),
            ("crew", words::in_crew(Device::Pad)),
            ("bush", words::in_bush(Device::Pad)),
            ("drone", words::drone(Device::Pad)),
            ("walking", words::walking(Device::Pad)),
            ("wheels", words::at_the_wheel(Device::Pad)),
            ("tow", words::on_tow(Device::Pad)),
            ("nordo", words::by_hand(Device::Pad)),
            ("back", words::behind(Device::Pad)),
        ];
        for &(name, rows) in pad_tables {
            for &row in rows {
                let single = map_rows(Device::Pad, &[row], Role::All);
                assert!(
                    single.pad_mask() != 0 || !single.notes.is_empty(),
                    "Pad table '{name}' row {row:?} mapped to nothing on the picture"
                );
            }
            let all = map_rows(Device::Pad, rows, Role::All);
            assert!(all.pad_mask() != 0, "Pad table '{name}' produced an empty diagram");
        }

        for part in PARTS {
            let rows = remote::card(part);
            for &row in rows {
                let single = map_rows(Device::Remote, &[row], Role::All);
                assert!(
                    single.remote_mask() != 0 || !single.notes.is_empty(),
                    "Remote part {part:?} row {row:?} mapped to nothing on the picture"
                );
            }
            let all = map_rows(Device::Remote, rows, Role::All);
            assert!(all.remote_mask() != 0, "Remote part {part:?} produced an empty diagram");
        }
    }

    /// The picture shows for the first part of a session, fades once core controls are used, resets when the player
    /// switches controllers, and comes back with toggle or pause.
    #[test]
    fn lifecycle_shows_fades_switches_and_returns() {
        let mut tracker = Tracker::default();
        let core = PadSlot::LeftStick.bit() | PadSlot::Rt.bit();
        let still = DeviceInput { device: Device::Pad as u32, ..Default::default() };

        // First part of the session: visible.
        for _ in 0..60 {
            tracker.step((1, Device::Pad, false), core, &still, true, 1.0 / 60.0);
        }
        assert_eq!(tracker.alpha(false), 1.0);

        // Use both core controls, then wait past MIN_SHOW + HOLD_AFTER_USED + FADE_OUT.
        let use_stick = DeviceInput { left: [0.8, 0.0], ..still };
        let use_rt = DeviceInput { triggers: [0.0, 0.9], ..still };
        tracker.step((1, Device::Pad, false), core, &use_stick, true, 0.1);
        tracker.step((1, Device::Pad, false), core, &use_rt, true, 0.1);
        for _ in 0..600 {
            tracker.step((1, Device::Pad, false), core, &still, true, 1.0 / 60.0);
        }
        assert_eq!(tracker.alpha(false), 0.0, "fades out once core controls have been used");

        // Pausing brings it right back.
        assert_eq!(tracker.alpha(true), 1.0, "always visible while paused");

        // One-button toggle brings it back in flight and puts it away again.
        tracker.toggle();
        assert_eq!(tracker.alpha(false), 1.0);
        tracker.toggle();
        assert_eq!(tracker.alpha(false), 0.0);

        // Switching to the Apple TV remote resets visibility immediately.
        let rem = DeviceInput { device: Device::Remote as u32, ..Default::default() };
        tracker.step((1, Device::Remote, false), RemoteSlot::Ring.bit(), &rem, true, 1.0 / 60.0);
        assert_eq!(tracker.alpha(false), 1.0, "switching controllers brings the new picture back");

        // Switching from ordinary pad to 8BitDo (by_place = true) also resets immediately.
        tracker.toggle();
        assert_eq!(tracker.alpha(false), 0.0);
        tracker.step((1, Device::Pad, true), core, &still, true, 1.0 / 60.0);
        assert_eq!(tracker.alpha(false), 1.0, "switching to positional 8BitDo pad brings its picture back");
    }

    /// Somebody new is told one control at a time, each until it has been done; what was done already is left out.
    #[test]
    fn a_newcomer_is_told_one_thing_at_a_time() {
        let told = told(Device::Pad, &[("LEFT STICK", "STEER"), ("RIGHT STICK", "LOOK"), ("RT / LT", "POWER"), ("Ⓐ", "HOOK")], Role::All);
        assert_eq!(told, [PadSlot::LeftStick.bit(), PadSlot::RightStick.bit(), PadSlot::Rt.bit() | PadSlot::Lt.bit()]);
        let still = DeviceInput { device: Device::Pad as u32, ..Default::default() };
        let [steer, look, power] = [DeviceInput { left: [0.9, 0.0], ..still }, DeviceInput { right: [0.9, 0.0], ..still }, DeviceInput { triggers: [0.0, 0.9], ..still }];
        let play = |tracker: &mut Tracker, input: &DeviceInput, seconds: f64| {
            for _ in 0..(seconds * 60.0) as u32 {
                tracker.step((11, Device::Pad, false), u32::MAX, input, true, 1.0 / 60.0);
                tracker.tell(told, 1.0 / 60.0);
            }
            (tracker.view(false, false).one, tracker.alpha(false))
        };
        let mut slow = Tracker::default();
        assert_eq!(play(&mut slow, &still, 30.0), (Some(0), 1.0), "nobody has done anything yet");
        assert_eq!(play(&mut slow, &steer, 0.7), (Some(1), 1.0));
        assert_eq!(play(&mut slow, &still, 5.2), (Some(2), 1.0), "it has been read");
        assert_eq!(play(&mut slow, &power, 3.0).1, 0.0);
        assert!(slow.knows());
        let mut quick = Tracker::default();
        play(&mut quick, &look, 0.3);
        play(&mut quick, &power, 0.3);
        assert_eq!(play(&mut quick, &steer, 3.0).1, 0.0, "whoever does it is told nothing more");
        quick.toggle();
        assert_eq!(quick.view(false, false).one, None, "asked for, it is the whole card");
    }

    /// On a 1080p television, every word drawn by the controller pictures meets the couch readability budget (>= 18 px),
    /// stays inside the screen, and the pad's picture, the positional pad's and the remote's four caps differ visibly.
    #[test]
    fn television_readability_and_device_matching() {
        let mut o_pad = Overlay::new((1920, 1080));
        let mut o_8bit = Overlay::new((1920, 1080));
        let mut o_rem = Overlay::new((1920, 1080));
        o_8bit.by_place = true;

        let own_pad = map_rows(Device::Pad, hud::own_rows(Device::Pad), Role::All);
        // The remote's corner is the same four caps: it has no picture of its own.
        let own_rem = remote::card(remote::Part::Own);

        draw_pad(&mut o_pad, &own_pad, DiagramView::default(), 1.0, 1.0, Some(PAD_TOP));
        draw_pad(&mut o_8bit, &own_pad, DiagramView { by_place: true, ..DiagramView::default() }, 1.0, 1.0, Some(PAD_TOP));
        caps(&mut o_rem, own_rem, Role::All, None, 1.0, PAD_TOP, 1.0);

        for (name, o) in [("pad", &o_pad), ("8bitdo", &o_8bit), ("remote", &o_rem)] {
            assert!(o.smallest_text() >= TV_TEXT_MIN, "{name} smallest text {} < {TV_TEXT_MIN}", o.smallest_text());
            let [l, t, r, b] = o.bounds();
            assert!(l >= 0.0 && t >= 0.0 && r <= 1920.0 && b <= 1080.0, "{name} out of bounds: [{l}, {t}, {r}, {b}]");
        }
        // Each hardware kind produces a distinct picture.
        assert_ne!(o_pad.mark(), o_8bit.mark());
        assert_ne!(o_pad.mark(), o_rem.mark());
    }

    #[test]
    fn the_first_press_shows_a_guide_in_a_quiet_cockpit() {
        let mut tracker = Tracker::default();
        assert!(!tracker.pinned());
        tracker.toggle_visible(false);
        assert!(tracker.pinned());
        tracker.toggle_visible(false);
        assert!(!tracker.pinned());
        assert_eq!(tracker.alpha(false),0.0);
        assert_eq!(tracker.alpha(true),1.0);
    }
}
