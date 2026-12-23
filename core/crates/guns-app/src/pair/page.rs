//! What two people see over their halves of the screen. Everything is as large as on a whole one, because the sofa is as far away.

use super::{LEAD, Pair, WING};
use crate::crew::page::COLOURS;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, WHITE};
use crate::mission::rejoin::{BANK, KNOTS, Part, most};
use crate::mission::rejoin_page::{chart, headline, rows};
use guns_core::units::{to_deg, to_ft, to_kt};
use guns_core::{Device, V3};
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};
use guns_render::panes::Rect;

const DARK: Ink = [0.0, 0.01, 0.02, 1.0];
/// Clear of the edges that a television may cut off.
const SIDE: f32 = 78.0;
const EDGE_ROOM: f32 = 44.0;

/// A part of the screen in the overlay's units.
struct Half {
    left: f32,
    top: f32,
    wide: f32,
    high: f32,
}

impl Half {
    fn shows(&self, camera: &Camera, p: V3) -> Option<[f32; 2]> {
        let (x, y) = camera.project(f64::from(self.wide / self.high), p)?;
        let at = [self.left + (x as f32 + 1.0) * 0.5 * self.wide, self.top + (1.0 - y as f32) * 0.5 * self.high];
        let inside = (self.left + 20.0..self.left + self.wide - 20.0).contains(&at[0]) && (self.top + 14.0..self.top + self.high - 14.0).contains(&at[1]);
        inside.then_some(at)
    }
}

pub fn draw(o: &mut Overlay, p: &Pair, panes: &[Rect], cameras: &[Camera], display: (u32, u32)) {
    if p.is_done() {
        return result(o, p);
    }
    let k = HEIGHT / display.1.max(1) as f32;
    let ships = p.panes();
    for ((ship, at), camera) in ships.iter().zip(panes).zip(cameras) {
        let [x, y, w, h] = at.map(|v| v as f32 * k);
        let half = Half { left: x, top: y, wide: w, high: h };
        let from = o.mark();
        other(o, p, *ship, &half, camera);
        numbers(o, p, *ship, &half);
        o.shade_since(from, EDGE);
        name(o, p, *ship, &half);
        said(o, p, *ship, &half);
    }
}

fn badge(o: &mut Overlay, [x, y]: [f32; 2], place: Option<usize>, size: f32) {
    let ink = place.map_or(QUIET, |i| COLOURS[i]);
    o.panel([x - size * 0.5, y - size * 0.5], [size, size], size * 0.5, ink);
    if let Some(i) = place {
        o.text(&format!("{}", i + 1), [x, y + size * 0.25], Align::Middle, size * 0.68, DARK);
    }
}

/// Who this is, what he does, and the one thing to do now.
fn name(o: &mut Overlay, p: &Pair, ship: usize, h: &Half) {
    let place = p.flown_by(ship);
    let (words, ink) = now(p, ship);
    let title = if ship == LEAD { "LEAD" } else { "TWO" };
    let wide = 118.0 + Overlay::text_width(&words, 25.0).max(Overlay::text_width(title, 21.0));
    let (left, top) = (h.left + SIDE, h.top + EDGE_ROOM);
    o.panel([left, top], [wide, 84.0], 12.0, CARD);
    badge(o, [left + 46.0, top + 42.0], place, 54.0);
    o.text(title, [left + 90.0, top + 32.0], Align::Left, 21.0, QUIET);
    o.text(&words, [left + 90.0, top + 67.0], Align::Left, 25.0, ink);
    let rows = controls(ship, place.map_or(Device::Pad, |i| p.devices[i]));
    if p.is_new() {
        for (i, (control, does)) in rows.iter().enumerate() {
            let y = top + 122.0 + 32.0 * i as f32;
            let from = o.mark();
            o.text(control, [left + 6.0, y], Align::Left, 19.0, WHITE);
            o.text(does, [left + 218.0, y], Align::Left, 19.0, QUIET);
            o.shade_since(from, EDGE);
        }
    }
}

fn controls(ship: usize, device: Device) -> [(&'static str, &'static str); 3] {
    let look = if ship == LEAD { "LOOK AT TWO" } else { "LOOK AT LEAD" };
    match device {
        Device::Remote => [("SLIDE", "WHERE TO GO"), ("TOP / BOTTOM", "FASTER / SLOWER"), ("HOLD CLICK", look)],
        Device::Keyboard | Device::None => [("ARROWS", "TURN, PULL"), ("W / S", "FASTER / SLOWER"), ("HOLD ENTER", look)],
        _ => [("LEFT STICK", "TURN, PULL"), ("RT / LT", "FASTER / SLOWER"), ("HOLD A", look)],
    }
}

/// The words of a rejoin with the computer, for one with a friend: by what each of them is called on the radio.
fn ours(words: &str) -> String {
    let pairs = [("HE TURNS", "LEAD TURNS"), ("HIS TURN", "THE TURN"), ("HIS TAIL", "LEAD'S TAIL"), (" HIM", " LEAD"), ("YOU WENT", "TWO WENT")];
    pairs.iter().fold(words.to_string(), |w, (a, b)| w.replace(a, b))
}

fn now(p: &Pair, ship: usize) -> (String, Ink) {
    let say = |words: &str, ink| (words.to_string(), ink);
    if p.crashed.is_some() {
        return say("THAT ONE DOES NOT COUNT. AGAIN", AMBER);
    }
    let r = p.rules();
    if ship == WING && r.caller.is_some_and(|c| !c.begun) {
        return say("LEAD CALLS WHEN TO BEGIN", WHITE);
    }
    if ship == WING && r.part == Part::Coming && r.call() == Some("SLIDE IN") {
        return say("STAY THERE UNTIL LEAD CALLS YOU IN", GREEN);
    }
    if ship == WING {
        let facts = p.ships[WING].shown.wing;
        return match r.advice(&facts) {
            Some((words, urgent)) => say(&ours(words), if urgent { AMBER } else { GREEN }),
            None => say("LEAD TURNS IN A MOMENT", WHITE),
        };
    }
    let him = p.ships[LEAD].player();
    let (bank, knots) = (to_deg(him.att.heading_pitch_bank().2).abs(), to_kt(him.cas));
    let side = if r.turns_right() { "RIGHT" } else { "LEFT" };
    if let Some(words) = r.call().filter(|_| r.part != Part::Coming || r.caller.is_some_and(|c| !c.begun) || r.call() == Some("SLIDE IN")) {
        // These are due. That he is too fast is for the leader to see.
        (format!("{}: \"{words}\"", taps(p.lead.map_or(Device::Pad, |i| p.devices[i]))), WHITE)
    } else if !p.is_turning() {
        (format!("TURN {side} AND HOLD 30 DEGREES"), GREEN)
    } else if (bank - BANK).abs() > 7.0 {
        say(if bank > BANK { "TOO STEEP. HOLD 30 DEGREES" } else { "STEEPER. HOLD 30 DEGREES" }, AMBER)
    } else if (knots - KNOTS).abs() > 15.0 {
        say(if knots > KNOTS { "SLOWER. HOLD 300 KNOTS" } else { "FASTER. HOLD 300 KNOTS" }, AMBER)
    } else {
        // The best of it is behind him, and he will not see it unless he looks.
        let device = p.lead.map_or(Device::Pad, |i| p.devices[i]);
        let words = match r.part {
            Part::Past => "TWO IS GOING PAST. STAY SMOOTH".into(),
            Part::Beside | Part::In => format!("TWO IS BESIDE YOU. {} TO LOOK", controls(ship, device)[2].0),
            _ if r.caller.is_some_and(|c| c.told.is_some()) => "GOOD. STAY SMOOTH".into(),
            _ => "GOOD. TELL TWO HOW FAST IT LOOKS".into(),
        };
        (words, GREEN)
    }
}

/// The button that looks, tapped.
fn taps(device: Device) -> &'static str {
    match device {
        Device::Remote => "CLICK",
        Device::Keyboard | Device::None => "ENTER",
        _ => "A",
    }
}

/// The figures that the book has numbers for, for this one.
fn numbers(o: &mut Overlay, p: &Pair, ship: usize, h: &Half) {
    let me = p.ships[ship].player();
    let foot = h.top + h.high - EDGE_ROOM;
    let big = |o: &mut Overlay, x: f32, align: Align, value: &str, what: &str, ink: Ink| {
        o.text(value, [x, foot - 26.0], align, 42.0, ink);
        o.text(what, [x, foot], align, 18.0, QUIET);
    };
    let (left, right) = (h.left + SIDE, h.left + h.wide - SIDE);
    let ink = |off: f64, most: f64| if off.abs() > most { AMBER } else { WHITE };
    let knots = to_kt(me.cas);
    if ship == LEAD {
        let bank = to_deg(me.att.heading_pitch_bank().2).abs();
        big(o, left, Align::Left, &format!("{knots:.0}"), "HOLD 300 KNOTS", ink(knots - KNOTS, 15.0));
        let turning = p.is_turning();
        big(o, left + 270.0, Align::Left, &format!("{bank:.0}"), "HOLD 30 DEGREES", if turning { ink(bank - BANK, 7.0) } else { WHITE });
        // What he sees of the other over his shoulder, and what the book allows from there. The other has to be told.
        let size = 74.0;
        chart(o, p.rules(), [right - size, foot - 1.28 * size], size, 1.0);
        let r = p.rules();
        if r.caller.is_none_or(|c| c.begun) && !matches!(r.part, Part::Beside | Part::In) {
            let (faster, most) = (to_kt(p.ships[WING].player().cas - me.cas), to_kt(most(r.off())));
            let x = right - 2.0 * size - 30.0;
            let what = if faster < -1.0 { "TWO IS SLOWER".into() } else { format!("TWO IS FASTER. BOOK: {most:.0} AT MOST") };
            big(o, x, Align::Right, &format!("{:.0}", faster.abs()), &what, if faster > most + 2.0 { AMBER } else { WHITE });
            if let Some(words) = r.call().filter(|_| r.part == Part::Coming && r.call() != Some("SLIDE IN")) {
                o.text(&format!("{}: \"{words}\"", taps(p.lead.map_or(Device::Pad, |i| p.devices[i]))), [x, foot - 78.0], Align::Right, 22.0, WHITE);
            }
        }
        return;
    }
    let him = p.ships[LEAD].player();
    if p.rules().caller.is_some() {
        // How that looks is for the leader to say.
        big(o, left, Align::Left, &format!("{knots:.0}"), "KNOTS. LEAD HAS 300", WHITE);
        return;
    }
    let faster = to_kt(me.cas - him.cas);
    big(o, left, Align::Left, &format!("{knots:.0}"), "KNOTS", WHITE);
    let words = if faster < -1.0 { "SLOWER THAN LEAD" } else { "FASTER THAN LEAD. ABOUT 30" };
    let near = p.ships[WING].shown.wing.distance < 90.0;
    big(o, left + 150.0, Align::Left, &format!("{:.0}", faster.abs()), if near { "FASTER THAN LEAD" } else { words }, if near { WHITE } else { ink(faster - 30.0, 22.0) });
    let size = 74.0;
    chart(o, p.rules(), [right - size, foot - 1.28 * size], size, 1.0);
}

/// Where the other one is, and for whoever joins, where to point the jet.
fn other(o: &mut Overlay, p: &Pair, ship: usize, h: &Half, camera: &Camera) {
    let s = &p.ships[ship];
    let him = p.ships[1 - ship].player();
    let ink = p.flown_by(1 - ship).map_or(WHITE, |i| COLOURS[i]);
    let far = (him.pos - s.player().pos).length();
    if let Some([x, y]) = h.shows(camera, him.pos)
        && far > 70.0
    {
        let r = (5_000.0 / far).clamp(15.0, 60.0) as f32;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            let c = [x + a * r, y + b * r];
            o.line(c, [c[0] - a * r * 0.4, c[1]], 3.0, ink);
            o.line(c, [c[0], c[1] - b * r * 0.4], 3.0, ink);
        }
        o.text(&format!("{:.0} FT", (to_ft(far) / 50.0).round() * 50.0), [x, y + r + 28.0], Align::Middle, 21.0, ink);
    } else if far > 70.0 {
        // Which way to look for him.
        let round = guns_core::math::wrap_pi((him.pos - s.player().pos).heading() - camera.att.forward().heading());
        let right = round > 0.0;
        let (x, y) = (if right { h.left + h.wide - SIDE } else { h.left + SIDE }, h.top + h.high * 0.5);
        let d = if right { 1.0 } else { -1.0 };
        for side in [-1.0, 1.0f32] {
            o.line([x - d * 20.0, y + side * 20.0], [x, y], 5.0, ink);
        }
        o.text(&format!("{:.0} FT", (to_ft(far) / 50.0).round() * 50.0), [x - d * 34.0, y + 8.0], if right { Align::Right } else { Align::Left }, 21.0, ink);
    }
    let w = &s.shown.wing;
    if ship == WING && w.cue != V3::ZERO {
        if let Some(at) = h.shows(camera, s.player().pos + w.cue * 2_000.0) {
            o.ring(at, 15.0, 4.0, GREEN);
        }
        // Where the jet is going now: put the one in the other.
        if let Some([x, y]) = h.shows(camera, s.player().pos + s.player().vel.unit_or(V3::FORWARD) * 2_000.0) {
            o.ring([x, y], 5.0, 3.0, WHITE);
            for d in [-1.0, 1.0f32] {
                o.line([x + d * 5.0, y], [x + d * 17.0, y], 3.0, WHITE);
            }
        }
    }
}

/// What is said, in the half of whoever says it.
fn said(o: &mut Overlay, p: &Pair, ship: usize, h: &Half) {
    let Some((line, solid)) = p.run().speech.showing() else { return };
    let speaker = if line.who == "YOU" { WING } else { LEAD };
    if speaker != ship && p.panes().len() > 1 {
        return;
    }
    let size = 27.0;
    let wide = Overlay::text_width(line.text, size) + 60.0;
    // Clear of the jets and of the figures along the foot.
    let (x, foot) = (h.left + h.wide - SIDE - wide * 0.5, h.top + EDGE_ROOM + 156.0);
    o.panel([x - wide * 0.5, foot - 52.0], [wide, 52.0], 12.0, [CARD[0], CARD[1], CARD[2], CARD[3] * solid]);
    o.text(line.text, [x, foot - 16.0], Align::Middle, size, [WHITE[0], WHITE[1], WHITE[2], solid]);
}

/// Both of them beside the book.
fn result(o: &mut Overlay, p: &Pair) {
    let centre = o.width * 0.5;
    let r = p.rules();
    let (words, ink) = headline(r);
    let words = &ours(words);
    let s = &p.steady;
    let mut all: Vec<(Option<usize>, [String; 3])> = rows(r).into_iter().map(|w| (p.wing, w.map(|w| ours(&w)))).collect();
    let span = |[a, b]: [f64; 2]| format!("{a:.0} TO {b:.0}");
    all.push((p.lead, ["BANK".into(), format!("{} DEGREES", span(s.bank)), "30".into()]));
    all.push((p.lead, ["SPEED".into(), format!("{} KNOTS", span(s.knots)), "300".into()]));
    if let Some(c) = &r.caller {
        let feet = |m: f64| (to_ft(m) / 100.0).round() * 100.0;
        let words = match (c.seen, c.told) {
            (Some(_), Some(at)) => Some(format!("AT {:.0} FEET", feet(at))),
            (Some(at), None) => Some(format!("NOT SAID. DUE AT {:.0} FEET", feet(at))),
            (None, Some(_)) => Some("SAID, AND NO NEED".into()),
            (None, None) => None,
        };
        all.extend(words.map(|w| (p.lead, ["\"GO PAST ME\"".into(), w, "EARLY".into()])));
    }
    let (wide, step) = (1_340.0, 46.0);
    let high = 214.0 + step * all.len() as f32;
    let (left, top) = (centre - wide * 0.5, (HEIGHT - high) * 0.5);
    o.panel([left, top], [wide, high], 16.0, [CARD[0], CARD[1], CARD[2], 0.88]);
    let size = 32.0 * (1_100.0 / Overlay::text_width(words, 32.0).max(1.0)).min(1.0);
    o.text(words, [centre, top + 58.0], Align::Middle, size, ink);
    o.text("THE BOOK", [left + wide - 30.0, top + 98.0], Align::Right, 18.0, QUIET);
    let mut y = top + 136.0;
    for (who, [what, his, book]) in &all {
        badge(o, [left + 44.0, y - 8.0], *who, 32.0);
        o.text(what, [left + 78.0, y], Align::Left, 20.0, QUIET);
        o.text(his, [left + 410.0, y], Align::Left, 23.0, WHITE);
        o.text(book, [left + wide - 30.0, y], Align::Right, 20.0, GREEN);
        y += step;
    }
    let playing = |d: Device| (0..4).filter(|i| p.people[*i]).all(|i| p.devices[i] == d);
    let button = if playing(Device::Remote) { "CLICK" } else if playing(Device::Keyboard) { "ENTER" } else { "A" };
    let again = match p.many() {
        1 => "AGAIN, IN THE OTHER JET",
        2 => "CHANGE ABOUT",
        _ => "THE NEXT ONE GETS IN",
    };
    o.text(&format!("{button}: {again}"), [centre, y + 28.0], Align::Middle, 28.0, WHITE);
}
