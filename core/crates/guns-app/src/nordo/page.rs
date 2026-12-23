//! What is written while two people talk with their hands: whose turn it is, what the buttons do to a hand, and what it could
//! have been. What a sign means is not written as it is made. At the end the whole conversation is read back.

use super::signs::Sign;
use super::talk::{About, Line, Role, Said, Talk, Turn};
use crate::crew::page::badge;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::page::wrapped;
use crate::scene::page::faded;
use guns_core::Device;
use guns_render::overlay::{Align, HEIGHT, Overlay};

/// Who sits where: the place on the couch of the one with no radio and of his leader, if it is a person, and what they hold.
#[derive(Clone, Copy, Debug)]
pub struct Seats {
    pub place: [Option<usize>; 2],
    pub device: [Device; 2],
}

pub fn means(said: Said, about: About) -> String {
    match said {
        Said::Number(a, b) if about == About::Runway => format!("RUNWAY {a}{b}"),
        Said::Number(a, b) => format!("{a},{b}00 POUNDS"),
        Said::Sign(sign) => match sign {
            Sign::Digit(n) => format!("{n}"),
            Sign::Radio => "MY RADIO IS DEAD".into(),
            Sign::Deaf => "I CAN'T HEAR".into(),
            Sign::Dumb => "I CAN'T TALK".into(),
            Sign::Fuel => "HOW MUCH FUEL?".into(),
            Sign::SpeedBrake => "SPEED BRAKE".into(),
            Sign::Gear => "WHEELS DOWN".into(),
            Sign::LandNow => "I MUST LAND NOW".into(),
            Sign::Flaps => "FLAPS DOWN".into(),
            Sign::Away => "GIVE ME ROOM".into(),
            Sign::Lead => "YOU LEAD".into(),
            Sign::Broken => "SOMETHING IS BROKEN".into(),
            Sign::Cleared => "YOU ARE CLEARED OFF".into(),
        },
    }
}

/// What he is asked to say. It is his to choose, and nobody is told what he chose.
fn asks(about: About) -> &'static str {
    match about {
        About::Need => "WHEELS DOWN, OR YOU MUST LAND NOW. TELL HIM WHICH",
        About::Fuel => "HOW MUCH FUEL DO YOU HAVE? TELL HIM ANY NUMBER",
        About::Runway => "WHICH RUNWAY? TELL HIM TWO FIGURES",
        About::Together => "WHEELS, FLAPS OR SPEED BRAKE. PICK ONE. ON THE NOD YOU BOTH DO IT",
    }
}

/// The buttons in the order that they stand on the picture: finger, thumb, side, flat, and the nod.
fn buttons(device: Device) -> [&'static str; 5] {
    match device {
        Device::Pad => ["A", "B", "X", "Y", "DOWN"],
        Device::Remote => ["CLICK", "RIGHT", "LEFT", "TOP", "BELOW"],
        Device::Touch => [""; 5],
        _ => ["J", "L", "K", "I", "SPACE"],
    }
}

fn again(device: Device) -> &'static str {
    match device {
        Device::Pad => "LB",
        Device::Remote => "PLAY",
        Device::Touch => "HERE",
        _ => "H",
    }
}

fn name(who: Role) -> &'static str {
    ["NO RADIO", "THE LEADER"][who]
}

pub fn draw(o: &mut Overlay, talk: &Talk, seats: &Seats) {
    let centre = o.width * 0.5;
    if talk.turn == Turn::Over {
        return read_back(o, talk, seats);
    }
    let who = if matches!(talk.turn, Turn::Signs(_)) { talk.signer() } else { 1 - talk.signer() };
    let (title, line) = match &talk.turn {
        Turn::Signs(_) => (format!("{}, YOUR HANDS", name(who)), asks(talk.about())),
        Turn::Reads(_) => (format!("{}, WHAT WAS THAT?", name(who)), "ONLY YOU KNOW WHAT YOU PRESS"),
        Turn::Nodded(_) if talk.both().is_some() => ("BOTH AT ONCE".into(), ""),
        _ => ("HE NODS".into(), ""),
    };
    let size = 30.0;
    let wide = Overlay::text_width(line, size).max(Overlay::text_width(&title, 24.0) + 80.0) + 90.0;
    let tall = if line.is_empty() { 74.0 } else { 124.0 };
    o.panel([centre - wide * 0.5, 54.0], [wide, tall], 12.0, faded(CARD, 0.95));
    if talk.both().is_none() {
        badge(o, [centre - Overlay::text_width(&title, 24.0) * 0.5 - 40.0, 92.0], seats.place[who], false, 42.0);
    }
    o.text(&title, [centre, 101.0], Align::Middle, 24.0, QUIET);
    o.text(line, [centre, 154.0], Align::Middle, size, WHITE);
    let keys = buttons(seats.device[who]);
    match &talk.turn {
        Turn::Signs(_) => {
            let does = ["A FINGER", "THUMB DOWN", "ON ITS SIDE", "FLAT HAND", "NOD: THAT'S IT"];
            row(o, &std::array::from_fn::<_, 5, _>(|i| format!("{}  {}", keys[i], does[i])), HEIGHT - 60.0);
            let from = o.mark();
            o.text("HOLD IT, OR TAP IT", [centre, HEIGHT - 146.0], Align::Middle, 22.0, WHITE);
            o.shade_since(from, EDGE);
        }
        Turn::Reads(options) => {
            let all: [String; 4] = std::array::from_fn(|i| format!("{}  {}", keys[i], means(options[i], talk.about())));
            row(o, &all, HEIGHT - 60.0);
            let from = o.mark();
            o.text(&format!("{}: SHOW ME AGAIN", again(seats.device[who])), [centre, HEIGHT - 146.0], Align::Middle, 22.0, WHITE);
            o.shade_since(from, EDGE);
        }
        _ => {}
    }
}

/// Boxes side by side, as wide as each other.
fn row(o: &mut Overlay, words: &[String], foot: f32) {
    let gap = 14.0;
    let wide = ((o.width - 1.4 * SAFE - gap * (words.len() as f32 - 1.0)) / words.len() as f32).min(430.0);
    let from = (o.width - wide * words.len() as f32 - gap * (words.len() as f32 - 1.0)) * 0.5;
    for (i, words) in words.iter().enumerate() {
        let left = from + i as f32 * (wide + gap);
        o.panel([left, foot - 66.0], [wide, 66.0], 10.0, faded(CARD, 0.95));
        let size = 27.0 * ((wide - 28.0) / Overlay::text_width(words, 27.0).max(1.0)).min(1.0);
        o.text(words, [left + wide * 0.5, foot - 23.0], Align::Middle, size, WHITE);
    }
}

fn person(seats: &Seats, who: Role) -> String {
    seats.place[who].map_or(if who == 0 { "THE ONE WITH NO RADIO" } else { "THE LEADER" }.into(), |i| format!("PLAYER {}", i + 1))
}

/// One exchange, as it was: what was said, and what it was taken for.
pub fn told(line: &Line, seats: &Seats) -> String {
    let (by, to) = (person(seats, line.by), person(seats, 1 - line.by));
    let (said, took) = (means(line.said, line.about), means(line.took, line.about));
    let again = match line.again {
        0 => String::new(),
        1 => " IT TOOK TWO GOES.".into(),
        n => format!(" IT TOOK {} GOES.", n + 1),
    };
    if line.is_right() { format!("{by} SAID \"{said}\", AND {to} GOT IT.{again}") } else { format!("{by} SAID \"{said}\". {to} TOOK IT AS \"{took}\".{again}") }
}

fn read_back(o: &mut Overlay, talk: &Talk, seats: &Seats) {
    let (size, wide) = (28.0, (o.width - 2.0 * SAFE).min(1_350.0));
    let rows: Vec<(Vec<String>, bool)> = talk.lines.iter().map(|l| (wrapped(&told(l, seats), size, wide - 110.0), l.is_right())).collect();
    let lines: usize = rows.iter().map(|r| r.0.len()).sum();
    let tall = 170.0 + 42.0 * lines as f32 + 22.0 * rows.len() as f32;
    let (left, top) = ((o.width - wide) * 0.5, (HEIGHT - tall) * 0.5);
    o.panel([left, top], [wide, tall], 14.0, faded(CARD, 1.2));
    o.text("WHAT YOU TWO TALKED ABOUT", [left + 55.0, top + 58.0], Align::Left, 24.0, QUIET);
    let mut y = top + 118.0;
    for (words, right) in &rows {
        for line in words {
            o.text(line, [left + 55.0, y], Align::Left, size, if *right { WHITE } else { AMBER });
            y += 42.0;
        }
        y += 22.0;
    }
    let press = buttons(seats.device[0])[0];
    o.text(&format!("{press}: CHANGE PLACES AND GO AGAIN"), [left + 55.0, top + tall - 36.0], Align::Left, 24.0, GREEN);
}
