//! What two people see over the one picture: who has which seat, the one thing each should do now, and two rings to put
//! together. It is read from the far side of a room, so there is little of it and it is large.

use super::{Banner, CALLS, Crew, HIGH, Role, SWING, Step, Use};
use crate::helo::HeloFlight;
use crate::helo_view::{self, Seen};
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, Shown, WHITE};
use crate::scene::patter::Way;
use crate::scene::page::{operator, others};
use guns_core::math::TAU;
use guns_core::units::{FT, to_deg};
use guns_core::{Device, V3};
use guns_flight::helo::Help;
use guns_flight::helo::jobs::Stage;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// Each person's colour. The number is always beside it, for whoever cannot tell them apart.
pub const COLOURS: [Ink; 4] = [[0.16, 0.55, 1.0, 1.0], [1.0, 0.24, 0.52, 1.0], [0.20, 0.85, 0.35, 1.0], [0.95, 0.80, 0.12, 1.0]];
const DARK: Ink = [0.0, 0.01, 0.02, 1.0];
/// The computer has none.
const GREY: Ink = [0.40, 0.46, 0.54, 1.0];

/// The number of a person on their colour.
pub(crate) fn badge(o: &mut Overlay, [x, y]: [f32; 2], place: Option<usize>, gone: bool, size: f32) {
    let ink = place.filter(|_| !gone).map_or(GREY, |i| COLOURS[i]);
    o.panel([x - size * 0.5, y - size * 0.5], [size, size], size * 0.5, ink);
    if let Some(i) = place {
        o.text(&format!("{}", i + 1), [x, y + size * 0.25], Align::Middle, size * 0.68, DARK);
    }
}

pub fn draw(o: &mut Overlay, crew: &Crew, flight: &HeloFlight, s: &Shown) {
    if crew.door {
        rings(o, crew, flight, s);
    } else if !crew.is_done() {
        helo_view::write(o, &Seen { flight, frame: s.frame, camera: &s.camera, land: s.land, inside: false, thumb: device(crew, crew.pilot) == Device::Remote, feet: true, small: s.glass.is_some() });
    }
    tally(o, crew);
    seat(o, crew, flight, Role::Pilot);
    seat(o, crew, flight, Role::Winch);
    if crew.is_done() {
        result(o, crew);
    } else {
        middle(o, crew);
    }
    let top = operator(o, &crew.voice, 1.0, HEIGHT - 64.0);
    others(o, &crew.voice, 1.0, top - 20.0);
}

fn device(crew: &Crew, place: Option<usize>) -> Device {
    place.map_or(Device::None, |i| crew.devices[i])
}

/// A ring round whoever is waiting, and one on the water straight under the hook. Bring the one into the other.
fn rings(o: &mut Overlay, crew: &Crew, flight: &HeloFlight, s: &Shown) {
    let Some(p) = flight.pickup.filter(|p| p.stage == Stage::Going) else { return };
    let from = o.mark();
    let player = &s.frame.player;
    // From the picture's own frame, which lies between two steps of the flight.
    let rotors = &player.surfaces.rotors;
    let place = |at: [f32; 3]| player.pos + player.att.rotate(V3 { x: at[0].into(), y: at[1].into(), z: at[2].into() });
    let waiting = rotors.rider.map_or(p.at, |r| place(r) - V3::UP);
    let hook = rotors.hook.map_or(player.pos + player.att.rotate(guns_flight::helo::winch::BOOM), place);
    let under = V3 { y: waiting.y, ..hook };
    let ink = crew.winch.filter(|_| !crew.winched_by_computer()).map_or(WHITE, |i| COLOURS[i]);
    let near = (under - waiting).flat().length() < 2.2;
    ground_ring(o, s, waiting, 2.2, 5.0, if near { GREEN } else { AMBER });
    ground_ring(o, s, under, 0.8, 5.0, ink);
    if device(crew, crew.pilot) == Device::Remote && !crew.flown_by_computer() {
        // The circle that the pilot's thumb moves, as it lies under the hook and not under the aircraft.
        let circle = flight.spot.place(&flight.helo) - flight.helo.pos + under;
        ground_ring(o, s, V3 { y: waiting.y, ..circle }, 1.5, 3.0, crew.pilot.map_or(WHITE, |i| COLOURS[i]));
    }
    let shows = |p: V3| on_screen(o.width, s, p);
    if let (Some(a), Some(b)) = (shows(under), shows(waiting)) {
        // Which way, from the hook to the person: as an arrow that shrinks to nothing.
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = (dx * dx + dy * dy).sqrt();
        if !near && long > 60.0 {
            let (x, y) = (dx / long, dy / long);
            let (tail, tip) = ([a[0] + x * 34.0, a[1] + y * 34.0], [b[0] - x * 44.0, b[1] - y * 44.0]);
            o.line(tail, tip, 4.0, ink);
            for side in [-1.0, 1.0] {
                o.line([tip[0] - x * 20.0 - y * side * 13.0, tip[1] - y * 20.0 + x * side * 13.0], tip, 4.0, ink);
            }
        }
        if let Some(way) = crew.going {
            called(o, a, way, ink);
        }
    }
    o.shade_since(from, EDGE);
}

/// Two chevrons beside the hook, the way that the operator is calling.
fn called(o: &mut Overlay, [x, y]: [f32; 2], way: Way, ink: Ink) {
    let (ax, ay) = match way {
        Way::Forward => (0.0, -1.0),
        Way::Back => (0.0, 1.0),
        Way::Left => (-1.0, 0.0),
        Way::Right => (1.0, 0.0),
    };
    for far in [70.0, 96.0] {
        let tip = [x + ax * far, y + ay * far];
        for side in [-1.0, 1.0] {
            o.line([tip[0] - ax * 22.0 - ay * side * 30.0, tip[1] - ay * 22.0 + ax * side * 30.0], tip, 8.0, ink);
        }
    }
}

fn on_screen(wide: f32, s: &Shown, p: V3) -> Option<[f32; 2]> {
    let (x, y) = s.camera.project(f64::from(wide / HEIGHT), p)?;
    let at = [(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT];
    ((4.0..wide - 4.0).contains(&at[0]) && (4.0..HEIGHT - 4.0).contains(&at[1])).then_some(at)
}

fn ground_ring(o: &mut Overlay, s: &Shown, middle: V3, radius: f64, width: f32, ink: Ink) {
    let at = |i: u32| on_screen(o.width, s, middle + V3::from_heading(f64::from(i) / 28.0 * TAU, 0.0) * radius);
    let all: Vec<_> = (0..=28).map(at).collect();
    for pair in all.windows(2) {
        if let [Some(a), Some(b)] = pair {
            o.line(*a, *b, width, ink);
        }
    }
}

/// How far along it is: a mark for each call that has its place.
fn tally(o: &mut Overlay, crew: &Crew) {
    let from = o.mark();
    let centre = o.width * 0.5;
    for (i, (step, ..)) in CALLS.iter().enumerate() {
        let x = centre + (i as f32 - (CALLS.len() - 1) as f32 * 0.5) * 34.0;
        let (made, now) = (crew.made & (1 << i) != 0, *step == crew.step);
        o.ring([x, 84.0], 9.0, if made { 9.0 } else { 3.0 }, if made { GREEN } else if now { WHITE } else { QUIET });
    }
    o.shade_since(from, EDGE);
}

const BROAD: f32 = 540.0;

/// Whose seat this is, the one thing to do in it now, and for a while what its controls are.
fn seat(o: &mut Overlay, crew: &Crew, flight: &HeloFlight, role: Role) {
    let place = if role == Role::Pilot { crew.pilot } else { crew.winch };
    let computer = if role == Role::Pilot { crew.flown_by_computer() } else { crew.winched_by_computer() };
    let gone = place.is_some_and(|i| !crew.here[i]);
    let left = if role == Role::Pilot { SAFE } else { o.width - SAFE - BROAD };
    let rows: Vec<(&str, &str, f32)> = match place {
        Some(i) if !gone && !crew.is_done() => controls(role, crew.devices[i], crew.hands[i].help).iter().map(|(c, d, u)| (*c, *d, crew.forgets(i, *u) as f32)).filter(|r| r.2 > 0.0).collect(),
        _ => Vec::new(),
    };
    let top = 60.0;
    // Each closes up behind it as it goes.
    let tall = 104.0 + rows.iter().map(|r| 38.0 * r.2).sum::<f32>() + 14.0 * rows.iter().map(|r| r.2).fold(0.0, f32::max);
    o.panel([left, top], [BROAD, tall], 14.0, CARD);
    let ink = place.filter(|_| !gone).map_or(GREY, |i| COLOURS[i]);
    o.panel([left, top], [8.0, tall], 4.0, ink);
    badge(o, [left + 56.0, top + 52.0], place, gone, 58.0);
    let name = if role == Role::Pilot { "PILOT" } else { "HOIST" };
    let name = if computer { format!("{name}: COMPUTER") } else { name.to_string() };
    let size = 28.0 * ((BROAD - 122.0) / Overlay::text_width(&name, 28.0).max(1.0)).min(1.0);
    o.text(&name, [left + 102.0, top + 42.0], Align::Left, size, WHITE);
    let (words, ink) = match (role, computer) {
        // The empty seat asks for somebody.
        _ if gone => ("CONTROLLER LOST".to_string(), AMBER),
        (_, true) if place.is_none() => ("SECOND CONTROLLER: PRESS A".to_string(), GREEN),
        (_, true) => ("PRESS ANYTHING TO TAKE IT".to_string(), QUIET),
        (Role::Pilot, _) => pilot_now(crew, flight),
        (Role::Winch, _) => winch_now(crew, flight),
    };
    let size = 23.0 * ((BROAD - 122.0) / Overlay::text_width(&words, 23.0).max(1.0)).min(1.0);
    o.text(&words, [left + 102.0, top + 80.0], Align::Left, size, ink);
    let mut y = top + 134.0;
    for (control, does, there) in rows {
        let faded = |ink: Ink| [ink[0], ink[1], ink[2], ink[3] * there * there];
        o.text(control, [left + 26.0, y], Align::Left, 19.0, faded(WHITE));
        o.text(does, [left + BROAD - 20.0, y], Align::Right, 19.0, faded(QUIET));
        y += 38.0 * there;
    }
}

fn controls(role: Role, device: Device, help: Help) -> &'static [(&'static str, &'static str, Use)] {
    use Use::*;
    match (role, device) {
        (Role::Pilot, Device::Pad | Device::Touch) if help == Help::Easy => &[("LEFT STICK", "GO THAT WAY", First), ("RT / LT", "UP / DOWN", Second), ("RIGHT STICK", "TURN", Third), ("Y", "CHANGE SEATS", Seats)],
        (Role::Pilot, Device::Pad | Device::Touch) => &[("LEFT STICK", "LEAN", First), ("RT / LT", "POWER UP / DOWN", Second), ("LB / RB", "PEDALS", Third), ("Y", "CHANGE SEATS", Seats)],
        (Role::Pilot, Device::Remote) => &[("SLIDE", "MOVE THE CIRCLE", First), ("PLAY / PAUSE", "CHANGE SEATS", Seats)],
        (Role::Pilot, _) => &[("ARROWS", "GO THAT WAY", First), ("W / S", "UP / DOWN", Second), ("A / D", "TURN", Third), ("X", "CHANGE SEATS", Seats)],
        (Role::Winch, Device::Pad | Device::Touch) => &[("RIGHT STICK", "TELL THE PILOT", Second), ("LT / RT", "HOOK DOWN / UP", First), ("LEFT STICK", "PUSH THE CABLE", Third), ("Y", "CHANGE SEATS", Seats)],
        (Role::Winch, Device::Remote) => &[("CLICK AN EDGE", "TELL THE PILOT", Second), ("SLIDE DOWN / UP", "HOOK DOWN / UP", First), ("PLAY / PAUSE", "CHANGE SEATS", Seats)],
        (Role::Winch, _) => &[("I J K L", "TELL THE PILOT", Second), ("S / W", "HOOK DOWN / UP", First), ("ARROWS", "PUSH THE CABLE", Third), ("X", "CHANGE SEATS", Seats)],
    }
}

/// The one thing that the pilot should do now.
fn pilot_now(crew: &Crew, flight: &HeloFlight) -> (String, Ink) {
    let away = Crew::gap(flight).away();
    let feet = flight.helo.height / FT;
    let say = |words: &str, ink| (words.to_string(), ink);
    if let Some(call) = crew.due(Role::Pilot) {
        return (spoken(crew, crew.pilot, call), GREEN);
    }
    match crew.step {
        Step::Done => say("HOLD IT HERE", QUIET),
        Step::Asked | Step::Lift | Step::Power | Step::Second => (format!("HOLD STILL. TORQUE {:.0}%", 100.0 * flight.helo.torque() / flight.helo.torque_limit()), GREEN),
        Step::Hand | Step::Signal | Step::Up | Step::Door => say("HOLD STILL", GREEN),
        _ if away > 60.0 => say("FLY TO THE ARROW", WHITE),
        _ if flight.helo.height > HIGH => say("COME DOWN TO SEE HIM", AMBER),
        _ if feet > 60.0 => (format!("{feet:.0} FEET. COME DOWN TO 50"), WHITE),
        _ if away > 2.2 => (format!("{feet:.0} FEET. GO WHERE YOU ARE TOLD"), WHITE),
        _ => (format!("{feet:.0} FEET. STAY OVER HIM"), GREEN),
    }
}

/// And the operator.
fn winch_now(crew: &Crew, flight: &HeloFlight) -> (String, Ink) {
    let w = &flight.winch;
    let swing = to_deg(w.swing(&flight.helo));
    let away = Crew::gap(flight).away();
    let say = |words: &str, ink| (words.to_string(), ink);
    if crew.step >= Step::Lift && crew.step < Step::Door && swing > SWING[1] {
        return say("STOP. PUSH AGAINST THE SWING", AMBER);
    }
    if let Some(call) = crew.due(Role::Winch) {
        return (spoken(crew, crew.winch, call), GREEN);
    }
    match crew.step {
        Step::Done => say("DOOR CLOSED", QUIET),
        Step::Hand => say("WAIT FOR HIS SIGNAL", WHITE),
        Step::Lift => say("LIFT HIM TEN FEET AND STOP", WHITE),
        Step::Asked => say("WAIT FOR THE PILOT", WHITE),
        Step::Second => say("WAIT FOR HIS SECOND SIGNAL", WHITE),
        Step::Up => say("CABLE IN", GREEN),
        _ if away > 95.0 => say("WATCH FOR HIM", QUIET),
        _ if away > 3.0 => say("TELL THE PILOT WHICH WAY", WHITE),
        _ if w.down => say("LET HIM TAKE IT", GREEN),
        _ => say("HOOK DOWN", WHITE),
    }
}

/// The call that is due, with the button that makes it.
fn spoken(crew: &Crew, place: Option<usize>, call: &str) -> String {
    let button = match device(crew, place) {
        Device::Remote => "CLICK",
        Device::Keyboard => "ENTER",
        _ => "A",
    };
    let words = match call {
        "crew.final" => "ON FINAL APPROACH",
        "crew.copy" => "COPY, TARGET IN SIGHT",
        "crew.tension" => "TAKING TENSION",
        "crew.load" => "HOW'S YOUR POWER?",
        "crew.power" => "POWER IS GOOD",
        "crew.second" => "GETTING THE SECONDARY",
        _ => "THE LOAD IS ON SAFETY",
    };
    format!("{button}: \"{words}\"")
}

/// People coming and going, and a seat that is offered.
fn middle(o: &mut Overlay, crew: &Crew) {
    let line = |o: &mut Overlay, y: f32, place: Option<usize>, words: &str, ink: Ink| {
        let size = 34.0;
        let wide = Overlay::text_width(words, size) + 150.0;
        let left = (o.width - wide) * 0.5;
        o.panel([left, y], [wide, 84.0], 14.0, CARD);
        badge(o, [left + 52.0, y + 42.0], place, false, 56.0);
        o.text(words, [left + 100.0, y + 54.0], Align::Left, size, ink);
    };
    if let Some((who, _)) = crew.offer {
        let other = if crew.pilot == Some(who) { crew.winch } else { crew.pilot };
        line(o, 346.0, Some(who), "CHANGE SEATS?", WHITE);
        let words = match device(crew, other) {
            Device::Remote => "PLAY / PAUSE: YES",
            Device::Keyboard => "X: YES",
            _ => "Y: YES",
        };
        line(o, 440.0, other, words, GREEN);
        return;
    }
    let Some((banner, _)) = crew.banner else { return };
    match banner {
        Banner::Joined(i) => line(o, 346.0, Some(i), if crew.pilot == Some(i) { "IS IN, AND FLIES" } else { "IS IN, ON THE HOIST" }, WHITE),
        Banner::Waits(i) => line(o, 346.0, Some(i), "IS IN, AND GETS THE NEXT TURN", WHITE),
        Banner::Back(i) => line(o, 346.0, Some(i), "IS BACK", WHITE),
        Banner::Lost(i) => line(o, 346.0, Some(i), "CONTROLLER LOST. THE COMPUTER HAS IT", AMBER),
        Banner::Changed => {
            line(o, 346.0, crew.pilot, if crew.pilot.is_some() { "FLIES" } else { "THE COMPUTER FLIES" }, WHITE);
            line(o, 440.0, crew.winch, if crew.winch.is_some() { "WORKS THE HOIST" } else { "THE COMPUTER WORKS THE HOIST" }, WHITE);
        }
    }
}

fn result(o: &mut Overlay, crew: &Crew) {
    let centre = o.width * 0.5;
    let (wide, top) = (940.0, 240.0);
    o.panel([centre - wide * 0.5, top], [wide, 330.0], 16.0, CARD);
    o.text("ABOARD AND ON SAFETY", [centre, top + 64.0], Align::Middle, 34.0, GREEN);
    let all = CALLS.len() as u32;
    let lines = [
        format!("CALLS MADE: {} OF {all}", crew.made.count_ones()),
        format!("WIDEST SWING: {:.0} DEGREES. STOP AT {:.0}", crew.swing, SWING[1]),
        if crew.hasty { "PAST TEN FEET BEFORE THE POWER WAS GOOD".to_string() } else { "HELD AT TEN FEET FOR THE POWER".to_string() },
    ];
    for (i, line) in lines.iter().enumerate() {
        let good = [crew.made.count_ones() == all, crew.swing <= SWING[1], !crew.hasty][i];
        o.text(line, [centre, top + 122.0 + 42.0 * i as f32], Align::Middle, 25.0, if good { WHITE } else { AMBER });
    }
    let playing = || (0..4).filter(|i| crew.people[*i]);
    let button = if playing().all(|i| crew.devices[i] == Device::Remote) { "CLICK" } else if playing().all(|i| crew.devices[i] == Device::Keyboard) { "ENTER" } else { "A" };
    let again = match crew.many() {
        1 => "AGAIN, IN THE OTHER SEAT",
        2 => "AGAIN, IN EACH OTHER'S SEATS",
        _ => "AGAIN, AND THE NEXT GETS IN",
    };
    o.text(&format!("{button}: {again}"), [centre, top + 290.0], Align::Middle, 28.0, WHITE);
}
