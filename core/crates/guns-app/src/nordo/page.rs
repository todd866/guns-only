//! What is written while two people talk with their hands: whose turn it is, what the buttons do to a hand, and what it could
//! have been. What a sign means is not written as it is made. At the end the whole conversation is read back.

use super::signs::Sign;
use super::Nordo;
use super::home::Leg;
use super::talk::{About, Line, Role, Said, Talk, Turn};
use crate::crew::page::badge;
use crate::glass::Glass;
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
    /// There is only one of them, and the other is the game.
    pub alone: bool,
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
        About::Fuel => "HOW MUCH FUEL? THE JET HOLDS 3,800. TELL HIM",
        About::Runway => "WHICH RUNWAY, FROM 01 TO 36? TELL HIM",
        About::Together => "WHEELS, FLAPS OR SPEED BRAKE. PICK ONE. ON THE NOD YOU BOTH DO IT",
    }
}

/// The buttons in the order that they stand on the picture: finger, thumb, side, flat, and the nod.
fn buttons(device: Device) -> [&'static str; 5] {
    match device {
        Device::Pad => ["A", "B", "X", "Y", "DOWN"],
        Device::Remote => ["MIDDLE", "RIGHT", "LEFT", "FAR SIDE", "NEAR SIDE"],
        Device::Touch => [""; 5],
        _ => ["J", "L", "K", "I", "SPACE"],
    }
}

fn again(device: Device) -> &'static str {
    match device {
        Device::Pad => "LB",
        Device::Remote => "PLAY / PAUSE",
        Device::Touch => "HERE",
        _ => "H",
    }
}

fn name(who: Role) -> &'static str {
    ["NO RADIO", "THE LEADER"][who]
}

/// Boxes to press, for a finger too: in one row, or in two on a phone held upright.
pub fn pads(many: usize, wide: f32, glass: Option<Glass>) -> Vec<[f32; 4]> {
    let k = scale(glass);
    let foot = HEIGHT - glass.map_or(56.0, |g| (g.edges[3] + 10.0) * HEIGHT / g.tall.max(1.0));
    let (tall, gap) = (68.0 * k, 14.0);
    let upright = wide < HEIGHT;
    let rows = if upright { many.div_ceil(3).max(1) } else { 1 };
    let each = many.div_ceil(rows);
    let side = if upright { 20.0 } else { 0.7 * SAFE };
    (0..many)
        .map(|i| {
            let (row, column) = (i / each, i % each);
            let here = if row + 1 == rows { many - each * row } else { each };
            let one = ((wide - 2.0 * side - gap * (here as f32 - 1.0)) / here as f32).min(430.0 * k);
            let from = (wide - one * here as f32 - gap * (here as f32 - 1.0)) * 0.5;
            let (left, foot) = (from + column as f32 * (one + gap), foot - (rows - 1 - row) as f32 * (tall + gap));
            [left, foot - tall, left + one, foot]
        })
        .collect()
}

fn scale(glass: Option<Glass>) -> f32 {
    glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75))
}

fn fit(words: &str, size: f32, wide: f32) -> f32 {
    size * (wide / Overlay::text_width(words, size).max(1.0)).min(1.0)
}

/// Who is meant, and one thing for him to know.
fn asked(o: &mut Overlay, place: Option<usize>, title: &str, line: &str, y: f32, k: f32) {
    let centre = o.width * 0.5;
    let most = o.width - 60.0;
    let size = 30.0 * k;
    let lines = if line.is_empty() { Vec::new() } else { wrapped(line, size, most - 60.0) };
    let small = fit(title, 24.0 * k, most - 160.0 * k);
    let widest = lines.iter().map(|l| Overlay::text_width(l, size)).fold(0.0, f32::max);
    let wide = widest.max(Overlay::text_width(title, small) + 110.0 * k) + 70.0;
    let row = 46.0;
    let tall = (72.0 + if lines.is_empty() { 0.0 } else { 6.0 + row * lines.len() as f32 }) * k;
    o.panel([centre - wide * 0.5, y], [wide, tall], 12.0, faded(CARD, 0.95));
    if place.is_some() {
        badge(o, [centre - Overlay::text_width(title, small) * 0.5 - 36.0 * k, y + 37.0 * k], place, false, 42.0 * k);
    }
    o.text(title, [centre, y + 46.0 * k], Align::Middle, small, QUIET);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre, y + (98.0 + row * i as f32) * k], Align::Middle, size, WHITE);
    }
}

pub fn draw(o: &mut Overlay, n: &Nordo, glass: Option<Glass>) {
    let (talk, seats, k) = (&n.talk, n.shown_seats(), scale(glass));
    if let Some(g) = glass {
        let point = HEIGHT / g.tall.max(1.0);
        let from = o.mark();
        o.text("MENU", [(g.edges[0] + 20.0) * point, (g.edges[1] + 34.0) * point], Align::Left, 14.0 * point, WHITE);
        o.shade_since(from, EDGE);
    }
    let top = glass.map_or(54.0, |g| (g.edges[1] + 44.0) * HEIGHT / g.tall.max(1.0));
    let mine = |who: Role| seats.place[who].filter(|_| !seats.alone);
    match (&n.home.leg, &talk.turn) {
        (_, Turn::Over) => return all_of_it(o, talk, &seats, k),
        (_, Turn::ReadBack(line, t)) => return read_back(o, &talk.lines[*line], *t, &seats, k),
        (Leg::Joining(_), _) => {
            let line = if n.home.time < 4.2 { "HIS RADIO WORKS AND YOURS DOES NOT. WAIT UNTIL HE ROCKS HIS WINGS" } else { "HE ROCKS HIS WINGS: COME IN" };
            let line = if seats.alone && seats.place[1].is_some() { "THE OTHER ONE HAS NO RADIO. HE COMES IN BESIDE YOU" } else { line };
            return asked(o, mine(0), name(0), line, top, k);
        }
        (Leg::Down, _) => {
            asked(o, mine(0), name(0), "STAY BESIDE HIM, AND COME UP LEVEL", top, k);
            if n.home.may_show() && seats.place[1].is_some() && n.is_not_showing() {
                let press = match seats.device[1] { Device::Touch => "TAP", d => buttons(d)[0] };
                asked(o, mine(1), name(1), &format!("{press}: SHOW HIM THE RUNWAY"), HEIGHT - 60.0 - 122.0 * k, k);
            }
            return;
        }
        (Leg::Alone | Leg::Rolled(_), _) => return,
        _ => {}
    }
    let who = if matches!(talk.turn, Turn::Signs(_)) { talk.signer() } else { 1 - talk.signer() };
    let person = seats.place[who].is_some();
    match &talk.turn {
        Turn::Signs(_) if person => asked(o, mine(who), &format!("{}, YOUR HANDS", name(who)), asks(talk.about()), top, k),
        Turn::Signs(_) => asked(o, None, name(who), watch(talk.about()), top, k),
        Turn::Reads(_) if person => asked(o, mine(who), &format!("{}, WHAT WAS THAT?", name(who)), if seats.alone { "" } else { "ONLY YOU KNOW WHAT YOU PRESS" }, top, k),
        Turn::Nodded(_) if talk.both().is_some() => asked(o, None, "BOTH AT ONCE", "", top, k),
        Turn::Reads(_) => {}
        _ => asked(o, mine(who), "HE NODS", "", top, k),
    }
    if !person {
        return;
    }
    let device = seats.device[who];
    let keys = buttons(device);
    let label = |key: &str, what: &str| if key.is_empty() { what.to_string() } else { format!("{key}  {what}") };
    match &talk.turn {
        Turn::Signs(_) => {
            let does = ["A FINGER", "THUMB DOWN", "ON ITS SIDE", "FLAT HAND", "NOD: THAT'S IT"];
            let all: Vec<String> = does.iter().zip(keys).map(|(what, key)| label(key, what)).collect();
            boxes(o, &all, &pads(all.len(), o.width, glass), k);
            let from = o.mark();
            let hint = if device == Device::Touch { "ONE TAP, OR SEVERAL QUICKLY" } else { "HOLD IT, OR TAP IT" };
            o.text(hint, [o.width * 0.5, pads(all.len(), o.width, glass)[0][1] - 20.0 * k], Align::Middle, fit(hint, 22.0 * k, o.width - 60.0), WHITE);
            o.shade_since(from, EDGE);
        }
        Turn::Reads(options) => {
            let mut all: Vec<String> = options.iter().zip(keys).map(|(said, key)| label(key, &means(*said, talk.about()))).collect();
            all.push(label(again(device), "AGAIN"));
            boxes(o, &all, &pads(all.len(), o.width, glass), k);
        }
        _ => {}
    }
}

/// What the other one is about to say, when it is the game.
fn watch(about: About) -> &'static str {
    match about {
        About::Need => "HE NEEDS SOMETHING. WATCH HIS HANDS",
        About::Fuel => "HE TELLS YOU HIS FUEL",
        About::Runway => "HE TELLS YOU THE RUNWAY",
        About::Together => "ON THE NOD YOU BOTH DO IT",
    }
}

fn boxes(o: &mut Overlay, words: &[String], areas: &[[f32; 4]], k: f32) {
    for (words, [left, top, right, foot]) in words.iter().zip(areas) {
        o.panel([*left, *top], [right - left, foot - top], 10.0, faded(CARD, 0.95));
        o.text(words, [(left + right) * 0.5, (top + foot) * 0.5 + 10.0 * k], Align::Middle, fit(words, 27.0 * k, right - left - 26.0), WHITE);
    }
}

fn person(seats: &Seats, who: Role) -> String {
    match seats.place[who] {
        Some(_) if seats.alone => "YOU".into(),
        Some(i) => format!("PLAYER {}", i + 1),
        None => "HE".into(),
    }
}

/// One exchange, as it was: what was said, what it was taken for, and how often it had to be done again.
pub fn told(line: &Line, seats: &Seats) -> [String; 2] {
    let (by, to) = (person(seats, line.by), person(seats, 1 - line.by));
    let again = match line.again {
        0 => String::new(),
        1 => ", THE SECOND TIME".into(),
        n => format!(", AFTER {} TIMES", n + 1),
    };
    [format!("{by} SAID \"{}\"", means(line.said, line.about)), format!("{to} TOOK IT AS \"{}\"{again}", means(line.took, line.about))]
}

/// One line at a time, under the hand that said it.
fn read_back(o: &mut Overlay, line: &Line, t: f64, seats: &Seats, k: f32) {
    let [said, took, _] = Talk::beats(line);
    let centre = o.width * 0.5;
    let words = told(line, seats);
    let size = 40.0 * k;
    let edge = 0.03 * o.width;
    let widest = words.iter().map(|w| Overlay::text_width(w, size)).fold(0.0, f32::max);
    let size = size * ((o.width - 2.0 * edge - 130.0 * k) / widest).min(1.0);
    let wide = widest.min(o.width - 2.0 * edge - 130.0 * k) + 120.0;
    // The box waits for what will be in it, so that nothing jumps.
    if t < said {
        return;
    }
    let top = HEIGHT - 70.0 - 180.0 * k;
    o.panel([centre - wide * 0.5, top], [wide, 180.0 * k], 14.0, faded(CARD, 1.1));
    for (i, (words, from)) in words.iter().zip([said, took]).enumerate() {
        let shows = (((t - from) / 0.25) as f32).clamp(0.0, 1.0);
        let who = seats.place[if i == 0 { line.by } else { 1 - line.by }];
        let y = top + (74.0 + 68.0 * i as f32) * k;
        if shows > 0.0 {
            badge(o, [centre - wide * 0.5 + 46.0 * k, y - 14.0 * k], who, false, 44.0 * k);
            o.text(words, [centre - wide * 0.5 + 92.0 * k, y], Align::Left, size, faded(WHITE, shows));
        }
    }
}

fn all_of_it(o: &mut Overlay, talk: &Talk, seats: &Seats, k: f32) {
    let wide = (o.width - 0.08 * o.width).min(1_350.0 * k);
    let k = k.min(wide / 760.0);
    let size = 28.0 * k;
    let tall = (210.0 + 62.0 * talk.lines.len() as f32) * k;
    let (left, top) = ((o.width - wide) * 0.5, HEIGHT - 70.0 - tall);
    let (one, two, half) = (left + 100.0 * k, left + wide * 0.56, wide * 0.44 - 30.0 * k);
    o.panel([left, top], [wide, tall], 14.0, faded(CARD, 1.2));
    for (x, words) in [(one, "SAID"), (two, "TAKEN AS")] {
        o.text(words, [x, top + 56.0 * k], Align::Left, 22.0 * k, QUIET);
    }
    for (i, line) in talk.lines.iter().enumerate() {
        let y = top + (112.0 + 62.0 * i as f32) * k;
        let [said, took] = [line.said, line.took].map(|s| means(s, line.about));
        badge(o, [left + 58.0 * k, y - 10.0 * k], seats.place[line.by], false, 38.0 * k);
        o.text(&said, [one, y], Align::Left, fit(&said, size, half), WHITE);
        o.text(&took, [two, y], Align::Left, fit(&took, size, half), if line.is_right() { WHITE } else { AMBER });
    }
    let press = match seats.device[0] { Device::Touch => "TAP", d => buttons(d)[0] };
    let foot = format!("{press}: CHANGE PLACES AND GO AGAIN");
    o.text(&foot, [left + 50.0 * k, top + tall - 36.0 * k], Align::Left, fit(&foot, 24.0 * k, wide - 100.0 * k), GREEN);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nordo::guest::Hands;
    use crate::land::Plain;
    use crate::couch::PLACES;

    /// Every page of a whole round, on a television and on a phone held either way.
    #[test]
    fn it_all_stays_on_the_picture() {
        let phone = |tall: f32, edges| Some(Glass { tall, edges });
        for (display, glass, device, two) in [
            ((1920, 1080), None, Device::Pad, true),
            ((2560, 1664), None, Device::Keyboard, false),
            ((1170, 2532), phone(844.0, [0.0, 47.0, 0.0, 34.0]), Device::Touch, false),
            ((2532, 1170), phone(390.0, [47.0, 0.0, 47.0, 21.0]), Device::Touch, false),
        ] {
            let wide = display.0 as f32 / display.1 as f32 * HEIGHT;
            for role in 0..2 {
                let mut n = Nordo::new(&Plain, 3, if role == 0 { [Some(0), None] } else { [None, Some(0)] });
                n.meet([true, two, false, false], [true, two, false, false]);
                let mut people: Vec<Hands> = (0..1 + usize::from(two)).map(|i| Hands::new(i, device, 3, wide, glass)).collect();
                for picture in 0..60 * 200 {
                    let mut all = [None; PLACES];
                    people.iter_mut().enumerate().for_each(|(i, p)| all[i] = Some(p.input(&n)));
                    n.read(&all, wide, glass, 1.0 / 60.0, &Plain);
                    (0..2).for_each(|_| n.tick());
                    if picture % 20 == 0 {
                        let mut o = Overlay::new(display);
                        draw(&mut o, &n, glass);
                        if !o.is_empty() {
                            let [l, t, r, f] = o.bounds();
                            assert!(l >= 0.0 && t >= 0.0 && r <= display.0 as f32 && f <= display.1 as f32, "{:?} {:?} on {display:?}: {l} {t} {r} {f}", n.home.leg, n.talk.turn);
                        }
                    }
                    if n.talk.turn == Turn::Over {
                        break;
                    }
                }
                assert_eq!(n.talk.turn, Turn::Over, "{device:?} {role} {:?} step {} {:?}", n.home.leg, n.talk.step, n.home.time);
            }
        }
    }
}
