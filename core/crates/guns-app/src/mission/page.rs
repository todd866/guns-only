//! What a mission puts on the screen: the title, who is speaking, where to go, the view through the
//! photographer's camera, and the photograph with what was written under it.

use crate::career::{Career, UNNAMED};
use crate::help::Ring;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE, path_marker};
use crate::mission::judge::GOOD;
use crate::mission::run::{Run, Stage, TITLE};
use crate::mission::{Ask, push, push_page};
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
        }
    }
}

pub struct View<'a> {
    pub run: &'a Run,
    pub career: &'a Career,
    pub camera: Camera,
    pub jet: &'a JetFrame,
    pub device: Device,
    /// Nobody has touched anything yet.
    pub waiting: bool,
    /// Flown with help, and with a thumb where the ring is.
    pub easy: bool,
    pub ring: Option<Ring>,
    pub buttons: &'a [Button],
    pub lit: usize,
    pub note: Option<&'static str>,
}

/// The warm yellow of a photographer's jacket, which nothing else on the screen has.
pub(super) const DOT: Ink = [1.0, 0.72, 0.22, 1.0];
const PAPER: Ink = [0.86, 0.85, 0.81, 1.0];
const INK: Ink = [0.018, 0.020, 0.028, 1.0];

/// Where the photograph goes, in pixels. `beside` leaves room for the results.
pub fn print_place(display: (u32, u32), beside: bool) -> Rect {
    let (w, h) = (display.0 as f32, display.1 as f32);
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
        card(o, v.run.mission.title, 1.0, 1.0);
        let from = o.mark();
        o.text("PRESS ANYTHING TO FLY", [o.width * 0.5, 510.0], Align::Middle, 26.0, DOT);
        return o.shade_since(from, EDGE);
    }
    if let Some(p) = v.run.push() {
        push_page::flying(o, v, p);
        if v.easy && !p.is_moment() && !p.is_led() {
            aim(o, v);
        }
        title(o, v);
        return speech(o, v);
    }
    let Some(p) = v.run.photographs() else { return };
    let away = (p.eye() - v.jet.pos).length();
    let words = if away > 950.0 { format!("DOT {:.1} NM", away / NM) } else { "DOT".into() };
    bearing(o, v, p.eye() + V3::UP * 6.0, &words);
    if v.easy {
        aim(o, v);
    }
    title(o, v);
    let from = o.mark();
    let what = match p.ask() {
        Ask::Top => "THE TOP",
        Ask::Burner => "BURNERS",
        Ask::Look => "A LOOK",
    };
    o.text(&format!("PASS {} OF {}", p.pass + 1, p.passes()), [SAFE, 118.0], Align::Left, 16.0, QUIET);
    o.text(what, [SAFE, 152.0], Align::Left, 24.0, DOT);
    o.shade_since(from, EDGE);
    speech(o, v);
}

/// Whoever is speaking, low in the middle where it hides nothing that matters.
fn speech(o: &mut Overlay, v: &View) {
    let Some((line, solid)) = v.run.speech.showing() else { return };
    let size = 23.0;
    // Somebody reads out a watch.
    let text = match v.run.push() {
        Some(p) if line.text.contains("{watch}") => line.text.replace("{watch}", &push::said(p.watch() - v.run.speech.age())),
        _ => line.text.to_string(),
    };
    let wide = (o.width - 2.0 * SAFE - 560.0).clamp(520.0, 1_000.0);
    let lines = wrapped(&text, size, wide);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(0.0, f32::max).max(Overlay::text_width(line.who, 16.0));
    let chip = v.run.photographs().and_then(|p| Some(control(p.calling()?, v.device, p.eye(), v.jet)));
    let tall = 62.0 + lines.len() as f32 * 36.0 + if chip.is_some() { 44.0 } else { 0.0 };
    let (centre, top) = (o.width * 0.5, HEIGHT - 44.0 - tall);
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
fn control(ask: Ask, device: Device, eye: V3, jet: &JetFrame) -> String {
    let right = (eye - jet.pos).dot(V3::UP.cross(jet.vel)) > 0.0;
    let side = if right { "RIGHT" } else { "LEFT" };
    let (bank, burner, look) = match device {
        Device::Pad => (format!("STICK {side}, PULL BACK"), "HOLD RT", "HOLD A"),
        Device::Remote => (format!("SLIDE {side}"), "CLICK THE TOP", "PRESS THE MIDDLE"),
        _ => (format!("HOLD {side} AND DOWN"), "HOLD W", "HOLD SPACE"),
    };
    match ask {
        Ask::Top => bank,
        Ask::Burner => format!("{burner}  +  {bank}"),
        Ask::Look => format!("{look}  +  {bank}"),
    }
}

/// Where somewhere is: a mark over it, or an arrow at the edge toward it.
pub(super) fn bearing(o: &mut Overlay, v: &View, eye: V3, words: &str) {
    let wide = o.width;
    // The words stay on the glass even where the mark is close to its edge.
    let room = Overlay::text_width(words, 17.0) * 0.5 + 20.0;
    let kept = |x: f32| x.clamp(room, wide - room);
    let from = o.mark();
    let seen = v.camera.project(f64::from(wide / HEIGHT), eye);
    let place = seen.map(|(x, y)| [(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT]);
    match place.filter(|p| p[0] > SAFE && p[0] < wide - SAFE && p[1] > 190.0 && p[1] < HEIGHT - 90.0) {
        Some([x, y]) => {
            let (tip, r) = (y - 10.0, 10.0);
            for (a, b) in [([0.0, 0.0], [-r, -1.6 * r]), ([-r, -1.6 * r], [0.0, -3.2 * r]), ([0.0, -3.2 * r], [r, -1.6 * r]), ([r, -1.6 * r], [0.0, 0.0])] {
                o.line([x + a[0], tip + a[1]], [x + b[0], tip + b[1]], 2.6, DOT);
            }
            o.text(words, [kept(x), tip - 48.0], Align::Middle, 17.0, DOT);
        }
        None => {
            let side = v.camera.att.unrotate(eye - v.camera.eye);
            let (x, y) = (side.x as f32, -side.y as f32);
            let long = (x * x + y * y).sqrt().max(1e-3);
            let (x, y) = (x / long, y / long);
            // Round the edge of the picture, clear of the instruments.
            let reach = ((wide * 0.5 - SAFE - 90.0) / x.abs().max(1e-3)).min((HEIGHT * 0.5 - 210.0) / y.abs().max(1e-3));
            let at = [wide * 0.5 + x * reach, HEIGHT * 0.5 + y * reach];
            let tip = [at[0] + x * 26.0, at[1] + y * 26.0];
            for turn in [1.0, -1.0] {
                o.line(tip, [at[0] - y * 15.0 * turn, at[1] + x * 15.0 * turn], 3.0, DOT);
            }
            o.text(words, [kept(at[0] - x * 24.0), at[1] - y * 30.0 + 8.0], Align::Middle, 17.0, DOT);
        }
    }
    o.shade_since(from, EDGE);
}

/// Where the jet is going, and for a thumb where it has been asked to go.
fn aim(o: &mut Overlay, v: &View) {
    let wide = o.width;
    let at = |dir: V3| {
        let (x, y) = v.camera.project(f64::from(wide / HEIGHT), v.camera.eye + dir * 1000.0)?;
        let p = [(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT];
        (p[0] > 40.0 && p[0] < wide - 40.0 && p[1] > 40.0 && p[1] < HEIGHT - 40.0).then_some(p)
    };
    let from = o.mark();
    let going = at(v.jet.vel.unit_or(v.jet.att.forward()));
    if let Some(p) = going {
        path_marker(o, p, 1.0, faded(WHITE, 0.8));
    }
    if let Some(p) = v.ring.and_then(|r| at(if v.run.push().is_some() { V3::from_heading(r.heading, 0.0) } else { r.direction() })) {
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

fn title(o: &mut Overlay, v: &View) {
    let age = v.run.age as f32;
    if v.run.photographs().is_some_and(|p| p.pass > 0) || f64::from(age) > TITLE || !v.run.is_first_go() {
        return;
    }
    let solid = (age / 0.25).min((TITLE as f32 - age) / 0.5).clamp(0.0, 1.0);
    // It opens like a shutter.
    card(o, v.run.mission.title, solid, (age / 0.35).min(1.0));
}

fn card(o: &mut Overlay, words: &str, solid: f32, open: f32) {
    let centre = o.width * 0.5;
    let size = 104.0;
    let half = Overlay::text_width(words, size) * 0.5;
    let from = o.mark();
    for y in [250.0, 432.0] {
        o.line([centre - half * open, y], [centre + half * open, y], 3.0, faded(DOT, solid));
    }
    o.text(words, [centre, 392.0], Align::Middle, size, faded(WHITE, solid));
    o.shade_since(from, faded(EDGE, solid));
}

/// The film, the photograph or the results.
pub fn viewing(o: &mut Overlay, v: &View, display: (u32, u32)) {
    match v.run.stage {
        Stage::Fly => {}
        Stage::Film => viewfinder(o, v),
        Stage::Print => print(o, v, display),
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
        o.text(&format!("{:.0} MM", (long / 10.0).round() * 10.0), [cx - across + 28.0, foot], Align::Left, 20.0, WHITE);
        o.text("1/250  F7.1", [cx, foot], Align::Middle, 20.0, WHITE);
        o.text(&format!("{}", v.run.photographs().map_or(0, |p| p.clicked())), [cx + across - 28.0, foot], Align::Right, 20.0, WHITE);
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
    let edge = 14.0;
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

fn print(o: &mut Overlay, v: &View, display: (u32, u32)) {
    let [l, t, w, h] = mount(o, display, print_place(display, false));
    let Some(p) = v.run.photographs() else { return };
    let Some(photo) = p.photo(v.run.stage) else { return };
    let foot = t + h + 14.0;
    // The caption comes a moment after the picture, like somebody clearing their throat.
    let solid = ((v.run.age as f32 - 0.7) / 0.3).clamp(0.0, 1.0);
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
    let [l, t, w, _] = mount(o, display, print_place(display, true));
    let r = &v.run.record;
    o.text(v.run.mission.title, [l, t - 62.0], Align::Left, 58.0, WHITE);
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
    if let Some((line, solid)) = v.run.speech.showing() {
        let words = wrapped(line.text, 22.0, right - x);
        for (i, l) in words.iter().enumerate() {
            o.text(l, [x, y + 62.0 + i as f32 * 36.0], Align::Left, 22.0, faded(DOT, solid));
        }
    }
    row(o, v, l, HEIGHT - 60.0);
}

/// A photograph from the album.
pub fn album(o: &mut Overlay, career: &Career, at: usize, display: (u32, u32), device: Device) {
    let Some(kept) = career.album.get(at) else {
        o.text("NOTHING IN THE ALBUM YET", [o.width * 0.5, HEIGHT * 0.5], Align::Middle, 34.0, WHITE);
        o.text("DOT IS ON THE RIDGE BY EIGHT", [o.width * 0.5, HEIGHT * 0.5 + 54.0], Align::Middle, 20.0, QUIET);
        return;
    };
    let [l, t, w, h] = mount(o, display, print_place(display, false));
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
