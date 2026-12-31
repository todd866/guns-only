//! What a mission puts on the screen: the title, who is speaking, where to go, the view through the
//! photographer's camera, and the photograph with what was written under it.

use crate::comfort::Comfort;
use crate::glass::Glass;
use crate::teach::caption::{self, Hold};
use crate::teach::{Caption, Move};
use crate::career::{Career, UNNAMED};
use crate::help::Ring;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE, path_marker};
use crate::mission::judge::GOOD;
use crate::mission::list;
use crate::mission::run::{Run, Stage, TITLE};
use crate::mission::{Ask, flypast_page, lead_page, low_page, push, push_page, closed_page, duel_page, rejoin_page, ride_page, trail_page};
use guns_core::units::NM;
use guns_core::{Device, JetFrame, V3};
use guns_render::Camera;
use guns_render::darkroom::Rect;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// What can be pressed under a photograph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Next,
    Again,
    Save,
    Album,
    Free,
    Close,
    /// On with a day that this was the flight of.
    Day,
    Home,
    NextDay,
    /// A departure again: from just before the turn, or from the beginning.
    FromTheTurn,
    FromTheRunway,
    /// For a finger, which has no other way to it.
    Menu,
    /// The same in the next light, by its name in the list.
    Another(&'static str),
}

impl Button {
    fn words(self) -> &'static str {
        match self {
            Button::Next => "NEXT",
            Button::Again => "AGAIN",
            Button::Save => "SAVE",
            Button::Album => "ALBUM",
            Button::Free => "SOMETHING ELSE",
            Button::Close => "CLOSE",
            Button::Day => "ON WITH THE DAY",
            Button::Home => "DRIVE HOME",
            Button::NextDay => "NEXT DAY",
            Button::FromTheTurn => "AGAIN, FROM HIS TURN",
            Button::FromTheRunway => "FROM THE RUNWAY",
            Button::Menu => "MENU",
            Button::Another(id) => list::find(id).map_or("", |m| m.light[0]),
        }
    }
}

pub struct View<'a> {
    pub run: &'a Run,
    pub career: &'a Career,
    pub camera: Camera,
    pub jet: &'a JetFrame,
    /// Seconds since the flight began.
    pub time: f64,
    pub device: Device,
    /// Nobody has touched anything yet.
    pub waiting: bool,
    /// Flown with help, and with a thumb where the ring is.
    pub easy: bool,
    pub ring: Option<Ring>,
    pub buttons: &'a [Button],
    pub lit: usize,
    pub note: Option<&'static str>,
    /// The phone it is on, if it is on one.
    pub glass: Option<Glass>,
    pub comfort: &'a Comfort,
    /// From the seat, and not from behind the jet.
    pub inside: bool,
    /// Seen from a seat whose dials are where the words would be.
    pub dials: bool,
    /// Whoever he flies beside, and whether he wants to be told what to do.
    pub wing: &'a guns_core::frame::WingFrame,
    pub helped: bool,
}

/// The warm yellow of a photographer's jacket, which nothing else on the screen has.
pub(super) const DOT: Ink = [1.0, 0.72, 0.22, 1.0];
pub(super) const PAPER: Ink = [0.86, 0.85, 0.81, 1.0];
pub(super) const INK: Ink = [0.018, 0.020, 0.028, 1.0];

/// The white card round a photograph.
const EDGING: f32 = 14.0;

/// Where the photograph goes, in pixels. `beside` leaves room for the results. On a phone the words and the
/// buttons need more of the picture.
pub fn print_place(display: (u32, u32), beside: bool, glass: Option<&Glass>) -> Rect {
    let (w, h) = (display.0 as f32, display.1 as f32);
    if let Some(g) = glass {
        let [left, top, right, _] = g.clear(w / h * HEIGHT).map(|v| v * h / HEIGHT);
        let edge = EDGING * h / HEIGHT;
        if w < h {
            let wide = right - left - 2.0 * edge;
            return [(left + edge).round(), (top + edge).round(), wide.round(), (wide / 1.5).round()];
        }
        let share = if beside { 0.46 } else { 0.58 };
        let left = if beside { left + edge } else { (left + right - w * share) * 0.5 };
        return [left.round(), (top + edge).round(), (w * share).round(), (h * share).round()];
    }
    let share = if beside { 0.56 } else { 0.76 };
    let left = if beside { 0.055 } else { (1.0 - share) * 0.5 };
    [(w * left).round(), (h * if beside { 0.17 } else { 0.055 }).round(), (w * share).round(), (h * share).round()]
}

/// Lines of at most this width.
pub fn wrapped(words: &str, size: f32, wide: f32) -> Vec<String> {
    let mut lines: Vec<String> = vec![String::new()];
    for word in words.split(' ') {
        let line = lines.last_mut().expect("there is always a line");
        let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if Overlay::text_width(&longer, size) > wide && !line.is_empty() {
            lines.push(word.to_string());
        } else {
            *line = longer;
        }
    }
    lines
}

pub(super) fn faded(ink: Ink, by: f32) -> Ink {
    [ink[0], ink[1], ink[2], ink[3] * by]
}

pub fn flying(o: &mut Overlay, v: &View) {
    if v.waiting {
        card(o, v, 1.0, 1.0);
        let from = o.mark();
        let words = if v.glass.is_some() { "SLIDE A THUMB TO FLY" } else { "PRESS ANYTHING TO FLY" };
        o.text(words, [o.width * 0.5, 510.0], Align::Middle, 26.0f32.min((o.width - 60.0) / Overlay::text_width(words, 1.0)), DOT);
        return o.shade_since(from, EDGE);
    }
    if let Some(p) = v.run.push() {
        speech(o, v);
        push_page::flying(o, v, p);
        if v.easy && !p.is_moment() && !p.is_led() {
            aim(o, v);
        }
        return;
    }
    if let Some(f) = v.run.flypast() {
        speech(o, v);
        flypast_page::flying(o, v, f);
        if v.easy && f.over.is_none() {
            aim(o, v);
        }
        return;
    }
    if let Some(r) = v.run.rejoin() {
        rejoin_page::flying(o, v, r);
        return speech(o, v);
    }
    if let Some(c) = v.run.closed() {
        closed_page::flying(o, v, c);
        return speech(o, v);
    }
    if let Some(d) = v.run.duel() {
        return duel_page::flying(o, v, d);
    }
    if let Some(l) = v.run.lead() {
        speech(o, v);
        lead_page::flying(o, v, l);
        if v.easy {
            aim(o, v);
        }
        return;
    }
    if let Some(t) = v.run.trail() {
        speech(o, v);
        return trail_page::flying(o, v, t);
    }
    if let Some(r) = v.run.ride() {
        ride_page::flying(o, v, r);
        return speech(o, v);
    }
    if let Some(l) = v.run.low() {
        speech(o, v);
        low_page::flying(o, v, l);
        if v.easy && l.saved().is_none() && !l.is_looking_back() {
            aim(o, v);
        }
        return;
    }
    let Some(p) = v.run.photographs() else { return };
    speech(o, v);
    // A phone has no room for the title and for what is far off behind it.
    if v.glass.is_none() || !titled(v) {
        let away = (p.eye() - v.jet.pos).length();
        let words = if away > 950.0 { format!("DOT {:.1} NM", away / NM) } else { "DOT".into() };
        bearing(o, v, p.eye() + V3::UP * 6.0, &words);
    }
    if v.easy {
        aim(o, v);
    }
    let from = o.mark();
    let what = match p.ask() {
        Ask::Top => "THE TOP",
        Ask::Burner => "BURNERS",
        Ask::Look => "A LOOK",
    };
    let pass = format!("PASS {} OF {}", p.pass + 1, p.passes());
    if let Some(g) = &v.glass {
        // Under the heading, where the runway would be on another day.
        let u = g.unit();
        let [left, top, right, _] = g.clear(o.width);
        o.text(&format!("{pass}: {what}"), [(left + right) * 0.5, top + 30.0 * u], Align::Middle, 8.0 * u, DOT);
    } else {
        o.text(&pass, [SAFE, 118.0], Align::Left, 16.0, QUIET);
        o.text(what, [SAFE, 152.0], Align::Left, 24.0, DOT);
    }
    o.shade_since(from, EDGE);
}

/// Whoever is speaking, low in the middle where it hides nothing that matters. Written before the marks over places far off,
/// which then find room beside it.
fn speech(o: &mut Overlay, v: &View) {
    let Some((line, solid)) = v.run.speech.showing() else { return };
    // Somebody reads out a watch.
    let text = match v.run.push() {
        Some(p) if line.text.contains("{slow}") => line.text.replace("{slow}", &push::seconds(-p.watch_error)),
        Some(p) if line.text.contains("{watch}") => line.text.replace("{watch}", &push::said(p.watch() - v.run.speech.age())),
        _ => match v.run.flypast() {
            Some(f) if line.text.contains("{knots}") => line.text.replace("{knots}", &push::knots(f.asked())),
            _ => v.run.trail().map_or_else(|| line.text.to_string(), |t| t.filled(line.text)),
        },
    };
    if v.glass.is_some() {
        let said = crate::teach::Line { who: line.who, text };
        let shoot = v.run.photographs();
        let right = shoot.is_some_and(|p| (p.eye() - v.jet.pos).dot(V3::UP.cross(v.jet.vel)) > 0.0);
        let side = if right { 1.0 } else { -1.0 };
        let control = shoot.and_then(|p| p.calling()).map(|ask| match ask {
            Ask::Top => Move::Fly([side, 1.0]),
            Ask::Burner => Move::Power(1.0),
            Ask::Look => Move::Look(side),
        });
        let hold = Hold::new(v.device, v.comfort, v.glass, o.width, v.run.age, false);
        let turn = v.run.push().and_then(|p| p.turning(v.jet));
        let control = turn.map(|side| Move::Fly([side as f32, 0.0])).or(control);
        let label = match control {
            _ if turn.is_some() => "",
            Some(Move::Fly(_)) if right => "BANK RIGHT",
            Some(Move::Fly(_)) => "BANK LEFT",
            _ => "",
        };
        return caption::draw(o, &Caption { line: Some(said), control, label, ..Default::default() }, &hold, true);
    }
    let size = 23.0;
    // As wide as there is room for between the numbers, the height above the ground included.
    let wide = (o.width - 2.0 * SAFE - 890.0).clamp(520.0, 1_000.0);
    let lines = wrapped(&text, size, wide);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(0.0, f32::max).max(Overlay::text_width(line.who, 16.0));
    let turn = v.run.push().and_then(|p| p.turning(v.jet)).map(|side| {
        let hold = match v.device {
            Device::Pad => "STICK",
            Device::Remote => "RING",
            _ => "HOLD",
        };
        format!("{hold} {}", if side > 0.0 { "RIGHT" } else { "LEFT" })
    });
    let chip = v.run.photographs().and_then(|p| Some(control(p.calling()?, v.device, p.eye(), v.jet, v.easy))).or(turn);
    let tall = 62.0 + lines.len() as f32 * 36.0 + if chip.is_some() { 44.0 } else { 0.0 };
    let (centre, top) = (o.width * 0.5, HEIGHT - 44.0 - tall - if v.run.flypast().is_some() { flypast_page::RIBBON } else { 0.0 });
    let top = if v.dials { 258.0 } else { top };
    o.panel([centre - broad * 0.5 - 34.0, top], [broad + 68.0, tall], 10.0, faded(CARD, 0.92 * solid));
    let left = centre - broad * 0.5;
    o.text(line.who, [left, top + 34.0], Align::Left, 15.0, faded(DOT, solid));
    for (i, l) in lines.iter().enumerate() {
        o.text(l, [left, top + 72.0 + i as f32 * 36.0], Align::Left, size, faded(WHITE, solid));
    }
    if let Some(chip) = chip {
        o.text(&chip, [left, top + 78.0 + lines.len() as f32 * 36.0], Align::Left, 22.0, faded(GREEN, solid));
    }
}

/// How to do what she asks, with what is in the player's hands.
fn control(ask: Ask, device: Device, eye: V3, jet: &JetFrame, easy: bool) -> String {
    let right = (eye - jet.pos).dot(V3::UP.cross(jet.vel)) > 0.0;
    let side = if right { "RIGHT" } else { "LEFT" };
    let (bank, burner, look) = match device {
        Device::Pad if !easy => (format!("ROLL {side}, THEN PULL"), "HOLD RT", "HOLD Ⓐ"),
        Device::Keyboard | Device::None if !easy => (format!("ROLL {side}, THEN PULL"), "HOLD W", "HOLD ENTER"),
        Device::Pad => (format!("STICK {side}, PULL BACK"), "HOLD RT", "HOLD Ⓐ"),
        Device::Remote => (format!("RING {side} AND NEAR"), "MIDDLE", ""),
        _ => (format!("HOLD {side} AND DOWN"), "HOLD W", "HOLD SPACE"),
    };
    match ask {
        Ask::Top => bank,
        Ask::Burner => format!("{burner}  +  {bank}"),
        // With a remote he looks by himself.
        Ask::Look if look.is_empty() => bank,
        Ask::Look => format!("{look}  +  {bank}"),
    }
}

/// Where somewhere is: a mark over it, or an arrow at the edge toward it.
pub(super) fn bearing(o: &mut Overlay, v: &View, eye: V3, words: &str) {
    let wide = o.width;
    let k = crate::glass::marks(v.glass.as_ref());
    // Clear of the numbers and of the notch.
    let clear = v.glass.as_ref().map_or([SAFE, 0.0, wide - SAFE, HEIGHT], |g| g.clear(wide));
    let size = 17.0 * k;
    // The words stay on the glass even where the mark is close to its edge.
    let half = Overlay::text_width(words, size) * 0.5;
    let edges = if v.glass.is_some() { [clear[0], clear[2]] } else { [20.0, wide - 20.0] };
    let kept = |x: f32| x.clamp(edges[0] + half, edges[1] - half);
    let from = o.mark();
    let seen = v.camera.project(f64::from(wide / HEIGHT), eye);
    let place = seen.map(|(x, y)| [(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT]);
    match place.filter(|p| p[0] > clear[0] + 20.0 * k && p[0] < clear[2] - 20.0 * k && p[1] > 190.0 && p[1] < HEIGHT - 90.0) {
        Some([x, y]) => {
            let (tip, r) = (y - 10.0, 10.0 * k);
            if !o.is_clear([x - r, tip - 3.2 * r, x + r, tip]) {
                return;
            }
            for (a, b) in [([0.0, 0.0], [-r, -1.6 * r]), ([-r, -1.6 * r], [0.0, -3.2 * r]), ([0.0, -3.2 * r], [r, -1.6 * r]), ([r, -1.6 * r], [0.0, 0.0])] {
                o.line([x + a[0], tip + a[1]], [x + b[0], tip + b[1]], 2.6 * k, DOT);
            }
            // Over the mark, or under it where something is written already.
            let free = |at: &f32| o.is_clear([kept(x) - half, at - size, kept(x) + half, at + 4.0]);
            if let Some(at) = [tip - 38.0 * k - 10.0, tip + 12.0 + size].into_iter().find(free) {
                o.text(words, [kept(x), at], Align::Middle, size, DOT);
            }
        }
        None => {
            let side = v.camera.att.unrotate(eye - v.camera.eye);
            let (x, y) = (side.x as f32, -side.y as f32);
            let long = (x * x + y * y).sqrt().max(1e-3);
            let (x, y) = (x / long, y / long);
            // Round the edge of the picture, clear of the instruments.
            let reach = ((wide * 0.5 - clear[0].max(wide - clear[2]) - 90.0 * k.min(1.3)) / x.abs().max(1e-3)).min((HEIGHT * 0.5 - 210.0) / y.abs().max(1e-3));
            // Where there is no room beside the arrow, under it.
            let aside = if v.glass.is_some() && y.abs() < 0.8 { 38.0 * k } else { -y * 30.0 * k + 8.0 };
            let said = |at: [f32; 2]| [kept(at[0] - x * 24.0 * k), at[1] + aside];
            // Further in, where something is written or drawn at the edge already.
            let at = (0..12).map(|n| reach * (1.0 - 0.05 * n as f32)).map(|r| [wide * 0.5 + x * r, HEIGHT * 0.5 + y * r]);
            let free = |at: &[f32; 2]| { let [x, y] = said(*at); o.is_clear([x - half, y - size, x + half, y + 4.0]) };
            let at = { at }.find(free).unwrap_or([wide * 0.5 + x * reach, HEIGHT * 0.5 + y * reach]);
            let tip = [at[0] + x * 26.0 * k, at[1] + y * 26.0 * k];
            for turn in [1.0, -1.0] {
                o.line(tip, [at[0] - y * 15.0 * k * turn, at[1] + x * 15.0 * k * turn], 3.0 * k, DOT);
            }
            o.text(words, said(at), Align::Middle, size, DOT);
        }
    }
    o.shade_since(from, EDGE);
}

/// Where the jet is going, and for a thumb where it has been asked to go.
fn aim(o: &mut Overlay, v: &View) {
    let wide = o.width;
    let [left, top, right, foot] = v.glass.as_ref().map_or([0.0, 0.0, wide, HEIGHT], |g| g.clear(wide));
    let edge = 40.0 * crate::glass::marks(v.glass.as_ref());
    let at = |dir: V3| {
        let (x, y) = v.camera.project(f64::from(wide / HEIGHT), v.camera.eye + dir * 1000.0)?;
        let p = [(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT];
        (p[0] > left + edge && p[0] < right - edge && p[1] > top + edge && p[1] < foot - edge).then_some(p)
    };
    let from = o.mark();
    let going = at(v.jet.vel.unit_or(v.jet.att.forward()));
    if let Some(p) = going {
        path_marker(o, p, crate::glass::marks(v.glass.as_ref()), faded(WHITE, 0.8));
    }
    if let Some(p) = v.ring.and_then(|r| at(if v.run.is_live() { V3::from_heading(r.heading, 0.0) } else { r.direction() })) {
        o.ring(p, 30.0, 3.2, GREEN);
        if let Some(q) = going {
            let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
            let long = (dx * dx + dy * dy).sqrt();
            if long > 60.0 {
                o.line([q[0] + dx / long * 16.0, q[1] + dy / long * 16.0], [p[0] - dx / long * 32.0, p[1] - dy / long * 32.0], 1.8, faded(GREEN, 0.6));
            }
        }
    }
    o.shade_since(from, EDGE);
}

fn titled(v: &View) -> bool {
    v.run.photographs().is_none_or(|p| p.pass == 0) && v.run.age <= TITLE && v.run.is_first_go()
}

/// Its name, large, for its first seconds: drawn last and only where nobody is saying anything.
pub fn title(o: &mut Overlay, v: &View) {
    let age = v.run.age as f32;
    if v.waiting || !titled(v) {
        return;
    }
    let solid = (age / 0.25).min((TITLE as f32 - age) / 0.5).clamp(0.0, 1.0);
    // It opens like a shutter.
    card(o, v, solid, (age / 0.35).min(1.0));
}

fn card(o: &mut Overlay, v: &View, solid: f32, open: f32) {
    let words = v.run.mission.title;
    // On a phone what is said hangs from the top.
    let down = if v.glass.is_some() && !v.waiting { 190.0 } else { 0.0 };
    let centre = o.width * 0.5;
    let size = 104.0f32.min((o.width - 80.0) / Overlay::text_width(words, 1.0));
    let half = Overlay::text_width(words, size) * 0.5;
    let from = o.mark();
    for y in [250.0 + down, 432.0 + down] {
        o.line([centre - half * open, y], [centre + half * open, y], 3.0, faded(DOT, solid));
    }
    o.text(words, [centre, 341.0 + down + size * 0.5], Align::Middle, size, faded(WHITE, solid));
    o.shade_since(from, faded(EDGE, solid));
}

/// The film, the photograph or the results.
pub fn viewing(o: &mut Overlay, v: &View, display: (u32, u32)) {
    match v.run.stage {
        Stage::Fly => {}
        Stage::Film => viewfinder(o, v),
        Stage::Print => print(o, v, display),
        Stage::Done if v.run.flypast().is_some() => {
            if let Some(f) = v.run.flypast() {
                flypast_page::results(o, v, f);
            }
            speech(o, v);
        }
        Stage::Done if v.run.rejoin().is_some() => {
            if let Some(r) = v.run.rejoin() {
                rejoin_page::results(o, v, r);
            }
        }
        Stage::Done if v.run.closed().is_some() => {
            if let Some(c) = v.run.closed() {
                closed_page::sheet(o, v, c);
            }
        }
        Stage::Done if v.run.duel().is_some() => {
            if let Some(d) = v.run.duel() {
                duel_page::results(o, v, d);
            }
        }
        Stage::Done if v.run.lead().is_some() => {
            if let Some(l) = v.run.lead() {
                lead_page::results(o, v, l);
            }
        }
        Stage::Done if v.run.trail().is_some() => {
            if let Some(t) = v.run.trail() {
                trail_page::sheet(o, v, t);
            }
        }
        Stage::Done if v.run.ride().is_some() => {
            if let Some(r) = v.run.ride() {
                ride_page::sheet(o, v, r);
            }
        }
        Stage::Done if v.run.push().is_some() => {
            push_page::results(o, v);
            speech(o, v);
        }
        Stage::Done => results(o, v, display),
    }
}

fn viewfinder(o: &mut Overlay, v: &View) {
    // The picture as she frames it: half as wide again as it is tall.
    let (wide, half) = (o.width, HEIGHT * 0.46);
    let across = (half * 1.5).min(wide * 0.5 - 40.0);
    let half = if wide < HEIGHT { across / 1.5 } else { half };
    let small = 20.0f32.min(wide / 60.0);
    let (cx, cy) = (wide * 0.5, HEIGHT * 0.5);
    let from = o.mark();
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (x, y) = (cx + sx * across, cy + sy * half);
        o.line([x, y], [x - sx * 70.0, y], 3.0, WHITE);
        o.line([x, y], [x, y - sy * 70.0], 3.0, WHITE);
        let (x, y) = (cx + sx * 56.0, cy + sy * 40.0);
        o.line([x, y], [x - sx * 20.0, y], 2.4, GREEN);
        o.line([x, y], [x, y - sy * 16.0], 2.4, GREEN);
    }
    if let Some(snap) = v.run.snap() {
        let long = 12.0 / guns_core::math::tan(snap.fov * 0.5);
        let foot = cy + half - 26.0;
        o.text(&format!("{:.0} MM", (long / 10.0).round() * 10.0), [cx - across + 28.0, foot], Align::Left, small, WHITE);
        o.text("1/250  F7.1", [cx, foot], Align::Middle, small, WHITE);
        o.text(&format!("{}", v.run.photographs().map_or(0, |p| p.clicked())), [cx + across - 28.0, foot], Align::Right, small, WHITE);
    }
    o.shade_since(from, EDGE);
    // The mirror comes down between one picture and the next.
    let blink = v.run.photographs().map_or(0.0, |p| p.blink());
    if blink > 0.0 {
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.0, 0.0, 0.0, 0.55 * blink]);
    }
}

/// White card round the photograph.
fn mount(o: &mut Overlay, display: (u32, u32), at: Rect) -> [f32; 4] {
    let scale = display.1 as f32 / HEIGHT;
    let [l, t, w, h] = at.map(|v| v / scale);
    let edge = EDGING;
    for (corner, size) in [
        ([l - edge, t - edge], [w + 2.0 * edge, edge]),
        ([l - edge, t + h], [w + 2.0 * edge, edge]),
        ([l - edge, t], [edge, h]),
        ([l + w, t], [edge, h]),
    ] {
        o.panel(corner, size, 0.0, PAPER);
    }
    [l, t, w, h]
}

/// What a finger can press under a photograph: large, side by side along the bottom of a phone.
pub fn pressed(g: &Glass, wide: f32, buttons: &[Button]) -> Vec<[f32; 4]> {
    let u = g.unit();
    let [left, _, right, bottom] = g.clear(wide);
    let gap = 8.0 * u;
    let count = buttons.len().max(1) as f32;
    let across = ((right - left - gap * (count - 1.0)) / count).min(150.0 * u);
    let start = (left + right - across * count - gap * (count - 1.0)) * 0.5;
    (0..buttons.len()).map(|i| start + i as f32 * (across + gap)).map(|x| [x, bottom - 46.0 * u, x + across, bottom]).collect()
}

pub(super) fn phone_row(o: &mut Overlay, g: &Glass, v: &View) {
    let u = g.unit();
    for (b, [l, t, r, foot]) in v.buttons.iter().zip(pressed(g, o.width, v.buttons)) {
        o.panel([l, t], [r - l, foot - t], 10.0 * u, CARD);
        let size = (11.0 * u).min((r - l - 12.0 * u) / Overlay::text_width(b.words(), 1.0));
        o.text(b.words(), [(l + r) * 0.5, (t + foot + size) * 0.5], Align::Middle, size, WHITE);
    }
    if let Some(note) = v.note {
        let [_, _, right, bottom] = g.clear(o.width);
        o.text(note, [right, bottom - 54.0 * u], Align::Right, 9.0 * u, AMBER);
    }
}

/// Her words and the score, under a photograph whose foot is at `foot`.
fn phone_words(o: &mut Overlay, g: &Glass, words: &str, score: f64, foot: f32, solid: f32) {
    let u = g.unit();
    let [left, _, right, _] = g.clear(o.width);
    let (left, right) = (left.max(o.width * 0.5 - 300.0 * u), right.min(o.width * 0.5 + 300.0 * u));
    let mut size = 11.0 * u;
    let wide = right - left - 44.0 * u;
    while wrapped(words, size, wide).len() > 3 && size > 8.0 * u {
        size *= 0.96;
    }
    for (i, line) in wrapped(words, size, wide).iter().enumerate() {
        o.text(line, [left, foot + EDGING + 20.0 * u + i as f32 * size * 1.5], Align::Left, size, faded(DOT, solid));
    }
    o.text(&format!("{score:.0}"), [right, foot + EDGING + 26.0 * u], Align::Right, 17.0 * u, faded(if score >= GOOD { GREEN } else { WHITE }, solid));
}

fn phone_album(o: &mut Overlay, g: &Glass, career: &Career, at: usize, foot: f32) {
    let Some(kept) = career.album.get(at) else { return };
    let u = g.unit();
    let [left, _, right, bottom] = g.clear(o.width);
    let words = career.words.find(kept.mark).map_or("", |line| line.text);
    phone_words(o, g, words, kept.score, foot, 1.0);
    let many = format!("{} OF {}. SIDES TO LEAF, MIDDLE TO CLOSE", at + 1, career.album.len());
    let size = (8.5 * u).min((right - left) / Overlay::text_width(&many, 1.0));
    o.text(&many, [(left + right) * 0.5, bottom - 6.0 * u], Align::Middle, size, QUIET);
}

/// The results on a phone: the photograph, and the figures beside it or under it.
fn phone_results(o: &mut Overlay, v: &View, g: &Glass, display: (u32, u32)) {
    let [l, t, w, h] = mount(o, display, print_place(display, true, Some(g)));
    let (u, r) = (g.unit(), &v.run.record);
    let [left, top, right, _] = g.clear(o.width);
    let lying = o.width > HEIGHT;
    let (x, mut y) = if lying { (l + w + 26.0 * u, top + 18.0 * u) } else { (left, t + h + 34.0 * u) };
    let (medal, ink) = MEDALS[r.medal.min(4)];
    let fit = |words: &str, size: f32| size.min((right - x) / Overlay::text_width(words, 1.0));
    let title = format!("{}: {medal}", v.run.mission.title);
    o.text(&title, [x, y], Align::Left, fit(&title, 15.0 * u), ink);
    y += 24.0 * u;
    let Some(p) = v.run.photographs() else { return };
    for (ask, photo) in p.asks().iter().zip(&p.photos) {
        let what = match ask {
            Ask::Top => "TOP",
            Ask::Burner => "BURNERS",
            Ask::Look => "LOOK",
        };
        o.text(what, [x, y], Align::Left, 10.0 * u, if photo.asked { WHITE } else { QUIET });
        o.text(&format!("{:.0}", photo.score), [right, y], Align::Right, 11.0 * u, if photo.score >= GOOD { GREEN } else { WHITE });
        y += 20.0 * u;
    }
    let best = v.career.best(v.run.mission.id, usize::from(v.run.remote)).unwrap_or(r.score);
    let all = if r.new_best { "ALL TOLD, NEW BEST".to_string() } else { format!("ALL TOLD, BEST {best:.0}") };
    o.text(&all, [x, y + 4.0 * u], Align::Left, fit(&all, 10.0 * u), if r.new_best { GREEN } else { WHITE });
    o.text(&format!("{:.0}", r.score), [right, y + 6.0 * u], Align::Right, 16.0 * u, ink);
    if let Some((line, solid)) = v.run.speech.showing() {
        let size = 10.0 * u;
        for (i, l) in wrapped(line.text, size, right - x).iter().take(3).enumerate() {
            o.text(l, [x, y + 30.0 * u + i as f32 * size * 1.5], Align::Left, size, faded(DOT, solid));
        }
    }
    phone_row(o, g, v);
}

fn print(o: &mut Overlay, v: &View, display: (u32, u32)) {
    let [l, t, w, h] = mount(o, display, print_place(display, false, v.glass.as_ref()));
    let Some(p) = v.run.photographs() else { return };
    let Some(photo) = p.photo(v.run.stage) else { return };
    let foot = t + h + 14.0;
    // The caption comes a moment after the picture, like somebody clearing their throat.
    let solid = ((v.run.age as f32 - 0.7) / 0.3).clamp(0.0, 1.0);
    if let Some(g) = &v.glass {
        phone_words(o, g, photo.caption.text, photo.score, t + h, solid);
        return phone_row(o, g, v);
    }
    if solid > 0.0 {
        let score = format!("{:.0}", photo.score);
        let aside = Overlay::text_width("100", 46.0) + 60.0;
        let mut size = 25.0;
        while wrapped(photo.caption.text, size, w - aside).len() > 2 && size > 17.0 {
            size -= 1.0;
        }
        for (i, line) in wrapped(photo.caption.text, size, w - aside).iter().enumerate() {
            o.text(line, [l, foot + 46.0 + i as f32 * 36.0], Align::Left, size, faded(DOT, solid));
        }
        o.text(&score, [l + w, foot + 62.0], Align::Right, 46.0, faded(if photo.score >= GOOD { GREEN } else { WHITE }, solid));
    }
    let (now, all) = p.leafed();
    if all > 1 {
        o.text(&format!("{now} OF {all}"), [l + w, HEIGHT - 44.0], Align::Right, 16.0, QUIET);
        let x = l + w - Overlay::text_width("88 OF 88", 16.0) - 26.0;
        for up in [1.0, -1.0] {
            let y = HEIGHT - 51.0 - up * 8.0;
            o.line([x - 8.0, y + up * 8.0], [x, y], 2.4, QUIET);
            o.line([x, y], [x + 8.0, y + up * 8.0], 2.4, QUIET);
        }
    }
    row(o, v, l, HEIGHT - 40.0);
}

pub(super) fn medal(medal: usize) -> (&'static str, Ink) {
    MEDALS[medal.min(4)]
}

const MEDALS: [(&str, Ink); 5] = [
    ("NO MEDAL", QUIET),
    ("BRONZE", [0.62, 0.30, 0.12, 1.0]),
    ("SILVER", [0.62, 0.68, 0.76, 1.0]),
    ("GOLD", [1.0, 0.62, 0.10, 1.0]),
    ("PRINTED", [1.0, 0.94, 0.80, 1.0]),
];

fn results(o: &mut Overlay, v: &View, display: (u32, u32)) {
    if let Some(g) = &v.glass {
        return phone_results(o, v, g, display);
    }
    let [l, t, w, _] = mount(o, display, print_place(display, true, None));
    let r = &v.run.record;
    o.text(v.run.mission.title, [l, t - 62.0], Align::Left, 58.0, WHITE);
    o.text(v.run.mission.light[0], [l + w, t - 62.0], Align::Right, 26.0, DOT);
    let (x, right) = (l + w + 70.0, o.width - SAFE);
    let (medal, ink) = MEDALS[r.medal.min(4)];
    // A disc for the medal: rings close enough to run together.
    let disc = [x + 46.0, t + 46.0];
    if r.medal > 0 {
        (1..=9).for_each(|i| o.ring(disc, i as f32 * 5.0, 6.0, ink));
        o.ring(disc, 38.0, 2.0, INK);
    } else {
        o.ring(disc, 44.0, 3.0, ink);
    }
    let mut size = 40.0;
    while Overlay::text_width(medal, size) > right - x - 122.0 {
        size -= 1.0;
    }
    o.text(medal, [x + 122.0, t + 44.0], Align::Left, size, ink);
    let best = v.career.best(v.run.mission.id, usize::from(v.run.remote)).unwrap_or(r.score);
    o.text(&if r.new_best { "NEW BEST".into() } else { format!("BEST {best:.0}") }, [x + 122.0, t + 82.0], Align::Left, 18.0, if r.new_best { GREEN } else { QUIET });
    let mut y = t + 170.0;
    let (asks, photos) = v.run.photographs().map_or((&[][..], &[][..]), |p| (p.asks(), &p.photos[..]));
    for (ask, photo) in asks.iter().zip(photos) {
        let what = match ask {
            Ask::Top => "TOP",
            Ask::Burner => "BURNERS",
            Ask::Look => "LOOK",
        };
        o.text(what, [x, y], Align::Left, 22.0, if photo.asked { WHITE } else { QUIET });
        o.text(&format!("{:.0}", photo.score), [right, y], Align::Right, 26.0, if photo.score >= GOOD { GREEN } else { WHITE });
        y += 52.0;
    }
    o.line([x, y - 22.0], [right, y - 22.0], 2.0, QUIET);
    o.text("ALL TOLD", [x, y + 24.0], Align::Left, 22.0, WHITE);
    o.text(&format!("{:.0}", r.score), [right, y + 24.0], Align::Right, 36.0, ink);
    y += 84.0;
    let name = &v.career.callsign;
    let mention = if name == UNNAMED { "CALLSIGN PENDING".to_string() } else { format!("CALLSIGN {name}") };
    o.text(&mention, [x, y], Align::Left, 16.0, QUIET);
    if let Some(shut) = list::opened_by(v.run.mission.id).filter(|m| !v.career.is_open(m)) {
        o.text(&format!("BRONZE BRINGS {}", shut.light[0]), [x, y + 26.0], Align::Left, 16.0, QUIET);
    }
    if let Some((line, solid)) = v.run.speech.showing() {
        let words = wrapped(line.text, 22.0, right - x);
        for (i, l) in words.iter().enumerate() {
            o.text(l, [x, y + 62.0 + i as f32 * 36.0], Align::Left, 22.0, faded(DOT, solid));
        }
    }
    row(o, v, l, HEIGHT - 60.0);
}

/// A photograph from the album.
#[allow(clippy::too_many_arguments)]
pub fn album(o: &mut Overlay, career: &Career, at: usize, here: bool, display: (u32, u32), device: Device, glass: Option<&Glass>) {
    let Some(kept) = career.album.get(at) else {
        o.text("NOTHING IN THE ALBUM YET", [o.width * 0.5, HEIGHT * 0.5], Align::Middle, 34.0, WHITE);
        o.text("DOT IS ON THE RIDGE BY EIGHT", [o.width * 0.5, HEIGHT * 0.5 + 54.0], Align::Middle, 20.0, QUIET);
        return;
    };
    let [l, t, w, h] = mount(o, display, print_place(display, false, glass));
    if !here {
        // It is printed again from the land itself.
        let country = list::find(&kept.mission).map_or("", |m| m.map.name).to_uppercase();
        o.panel([l, t], [w, h], 0.0, [0.03, 0.03, 0.035, 1.0]);
        o.text(&format!("TAKEN IN {country}"), [l + w * 0.5, t + h * 0.5], Align::Middle, (w / 26.0).min(26.0), PAPER);
    }
    if let Some(g) = glass {
        return phone_album(o, g, career, at, t + h);
    }
    let foot = t + h + 14.0;
    if let Some(line) = career.words.find(kept.mark) {
        for (i, words) in wrapped(line.text, 24.0, w - 150.0).iter().enumerate() {
            o.text(words, [l, foot + 46.0 + i as f32 * 36.0], Align::Left, 24.0, DOT);
        }
    }
    o.text(&format!("{:.0}", kept.score), [l + w, foot + 62.0], Align::Right, 46.0, WHITE);
    let turn = match device {
        Device::Pad | Device::Remote => "LEFT / RIGHT TO LEAF, BACK TO CLOSE",
        _ => "LEFT / RIGHT TO LEAF, ESC TO CLOSE",
    };
    o.text(turn, [l, HEIGHT - 44.0], Align::Left, 16.0, QUIET);
    o.text(&format!("{} OF {}", at + 1, career.album.len()), [l + w, HEIGHT - 44.0], Align::Right, 16.0, QUIET);
}

/// What can be done now, side by side.
pub(super) fn row(o: &mut Overlay, v: &View, left: f32, y: f32) {
    if let Some(g) = &v.glass {
        return phone_row(o, g, v);
    }
    let mut x = left;
    for (i, b) in v.buttons.iter().enumerate() {
        let words = b.words();
        let wide = Overlay::text_width(words, 24.0);
        let lit = i == v.lit;
        if lit {
            o.panel([x - 18.0, y - 38.0], [wide + 36.0, 52.0], 8.0, GREEN);
        }
        o.text(words, [x, y], Align::Left, 24.0, if lit { INK } else { WHITE });
        x += wide + 62.0;
    }
    if let Some(note) = v.note {
        o.text(note, [x + 10.0, y], Align::Left, 18.0, AMBER);
    }
}
