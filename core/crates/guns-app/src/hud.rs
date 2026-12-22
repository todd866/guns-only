//! Ordinary flight instruments: how fast, how high, which way, and where the jet is going. Then the
//! menus, and a card that says what the controls do.

use crate::camera::View;
use crate::menu::{Choice, Menu, Page};
use crate::runway::{Fault, Runway, Touchdown};
use crate::settings::Settings;
use crate::timing::Second;
use guns_core::math::{TAU, cos, remainder, wrap_tau};
use guns_core::units::{FT, KT, NM, deg, to_deg, to_ft, to_kt};
use guns_core::{Device, Frame, V3};
use guns_flight::Handling;
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// A card of words that can be laid over the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Controls,
    Credits,
}

pub struct Shown<'a> {
    pub menu: &'a Menu,
    pub frame: &'a Frame,
    pub camera: Camera,
    pub view: View,
    pub settings: &'a Settings,
    pub device: Device,
    pub card: Option<Card>,
    pub note: Option<&'static str>,
    pub crashed: Option<f64>,
    /// Why the touchdown broke the jet, if one did.
    pub fault: Option<Fault>,
    pub runway: Option<Runway>,
    /// The last landing and its grade, once the grade is sure.
    pub landed: Option<(u32, Touchdown)>,
    /// Calibrated airspeed to land at, m/s.
    pub land_at: f64,
    /// Every flight begins on the way in to land.
    pub practice: bool,
    /// How much of the picture is hidden in white, 0..1.
    pub veil: f32,
    pub timing: Option<&'a Second>,
    pub machine: &'a str,
}

const GREEN: Ink = [0.10, 1.0, 0.22, 0.95];
const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.55, 0.62, 0.72, 1.0];
const AMBER: Ink = [1.0, 0.45, 0.04, 1.0];
const EDGE: Ink = [0.0, 0.02, 0.03, 0.55];
const CARD: Ink = [0.004, 0.010, 0.020, 0.72];

/// Televisions may cut off the edges of the picture. Nothing goes closer to a side than this.
const SAFE: f32 = 90.0;
const MIDDLE: f32 = HEIGHT * 0.5;

pub fn draw(s: &Shown, display: (u32, u32)) -> Overlay {
    let mut o = Overlay::new(display);
    if s.veil > 0.0 {
        let wide = o.width;
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.80, 0.74, 0.66, s.veil]);
    }
    if s.menu.page != Page::Title {
        let from = o.mark();
        let ink = if s.view == View::Cockpit { GREEN } else { WHITE };
        if s.view == View::Cockpit {
            attitude(&mut o, s, ink);
        }
        numbers(&mut o, s, ink);
        landing(&mut o, s, ink);
        o.shade_since(from, EDGE);
    }
    let centre = o.width * 0.5;
    if s.menu.page != Page::Flying {
        // Messages from the air wait until the menu is out of the way.
    } else if s.frame.gcas.flying && s.crashed.is_none() {
        note(&mut o, "TERRAIN", 330.0, AMBER);
    } else if let Some((grade, touchdown)) = s.landed {
        landed(&mut o, s.device, grade, &touchdown);
    } else if s.frame.approach.flare && s.frame.approach.active {
        note(&mut o, "PULL GENTLY", 300.0, GREEN);
    } else if let Some(words) = s.note {
        note(&mut o, words, 300.0, WHITE);
    }
    if let Some(t) = s.crashed {
        // Fade out while the next flight is made ready.
        let dark = (t as f32 / 1.2).clamp(0.0, 1.0);
        let wide = o.width;
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.0, 0.0, 0.0, dark]);
        if let Some(fault) = s.fault.filter(|_| s.menu.page == Page::Flying) {
            note(&mut o, fault.words(), 330.0, AMBER);
        }
    }
    match s.menu.page {
        Page::Title => {
            title(&mut o, s);
            controls(&mut o, s.device, centre, 560.0);
        }
        Page::Paused if s.card.is_none() => pause(&mut o, s),
        _ => match s.card {
            Some(Card::Controls) => controls(&mut o, s.device, centre, 300.0),
            Some(Card::Credits) => credits(&mut o, centre),
            None => {}
        },
    }
    if let Some(second) = s.timing {
        timing(&mut o, s, second, display);
    }
    o
}

fn note(o: &mut Overlay, words: &str, y: f32, ink: Ink) {
    let from = o.mark();
    let centre = o.width * 0.5;
    o.text(words, [centre, y], Align::Middle, 24.0, ink);
    o.shade_since(from, EDGE);
}

/// Horizon and climb lines where they really are, where the nose points, and where the jet is going.
fn attitude(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (jet, eye) = (&s.frame.player, s.camera.eye);
    let wide = o.width;
    let on_screen = |dir: V3| {
        let (x, y) = s.camera.project(wide as f64 / HEIGHT as f64, eye + dir * 1000.0)?;
        Some([(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT])
    };
    let Some(nose) = on_screen(jet.att.forward()) else { return };
    // The glass is only so big. Keep to a circle round the nose.
    let on_glass = |p: [f32; 2]| ((p[0] - nose[0]).powi(2) + (p[1] - nose[1]).powi(2)).sqrt() < 235.0;

    for (a, b) in [([-26.0, 0.0], [-11.0, 0.0]), ([-11.0, 0.0], [-5.5, 9.0]), ([-5.5, 9.0], [0.0, 0.0])] {
        for side in [1.0, -1.0] {
            o.line([nose[0] + a[0] * side, nose[1] + a[1]], [nose[0] + b[0] * side, nose[1] + b[1]], 2.4, ink);
        }
    }
    let along = jet.vel.unit_or(jet.att.forward());
    let heading = along.heading();
    for step in -9..=9 {
        let climb = deg(step as f64 * 10.0);
        // A degree of heading narrows toward straight up; keep the lines the same length.
        let narrow = cos(climb).max(0.05);
        let at = |across: f64| on_screen(V3::from_heading(heading + deg(across) / narrow, climb));
        let (inner, outer) = if step == 0 { (2.6, 11.0) } else { (2.6, 6.2) };
        for side in [1.0, -1.0] {
            let (Some(a), Some(b)) = (at(inner * side), at(outer * side)) else { continue };
            if !on_glass(a) || !on_glass(b) {
                continue;
            }
            if step < 0 {
                // Below the horizon the lines are broken.
                for part in [0.0, 0.4, 0.8] {
                    let mix = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    o.line(mix(part), mix((part + 0.22f32).min(1.0)), 2.0, ink);
                }
            } else {
                o.line(a, b, 2.0, ink);
            }
            if step != 0
                && let Some(end) = at((outer + 1.1) * side)
            {
                o.text(&format!("{}", step * 10), [end[0], end[1] + 7.0], Align::Middle, 14.0, ink);
            }
        }
    }
    if let Some([x, y]) = on_screen(along).filter(|p| on_glass(*p)) {
        o.ring([x, y], 9.0, 2.4, ink);
        o.line([x - 24.0, y], [x - 9.0, y], 2.4, ink);
        o.line([x + 9.0, y], [x + 24.0, y], 2.4, ink);
        o.line([x, y - 9.0], [x, y - 19.0], 2.4, ink);
    }
}

fn numbers(o: &mut Overlay, s: &Shown, ink: Ink) {
    let jet = &s.frame.player;
    let centre = o.width * 0.5;
    // Beside the glass in the cockpit, out of the jet's way behind it.
    let (aside, y) = if s.view == View::Cockpit { (430.0, MIDDLE + 12.0) } else { (centre - SAFE - 130.0, HEIGHT - 120.0) };
    let (left, right) = (centre - aside, centre + aside - 60.0);
    o.text(&format!("{:.0}", to_kt(jet.cas)), [left, y], Align::Right, 34.0, ink);
    o.text("KT", [left + 14.0, y], Align::Left, 15.0, ink);
    let feet = (to_ft(jet.pos.y) / 10.0).round() * 10.0;
    o.text(&format!("{feet:.0}"), [right + 60.0, y], Align::Right, 34.0, ink);
    o.text("FT", [right + 74.0, y], Align::Left, 15.0, ink);

    // Power, as a bar under the speed: past the notch is afterburner.
    let (bar, foot) = (110.0, y + 26.0);
    let start = left - bar;
    o.line([start, foot], [left, foot], 1.6, [ink[0], ink[1], ink[2], 0.45]);
    let notch = start + bar * 0.5;
    o.line([notch, foot - 6.0], [notch, foot + 6.0], 1.6, ink);
    let power = start + bar * (jet.power as f32 * 0.5).clamp(0.0, 1.0);
    o.line([start, foot], [power, foot], 5.0, if jet.power > 1.0 { AMBER } else { ink });

    // Heading, on a strip that slides past a mark.
    let heading = to_deg(wrap_tau(jet.att.forward().heading()));
    let (top, per_degree) = (118.0, 11.0);
    let first = ((heading - 17.0) / 5.0).ceil() as i32;
    for i in first..=((heading + 17.0) / 5.0).floor() as i32 {
        let x = centre + (i as f64 * 5.0 - heading) as f32 * per_degree;
        let long = i % 2 == 0;
        o.line([x, top], [x, top - if long { 14.0 } else { 8.0 }], 2.0, ink);
        if long {
            o.text(&format!("{:02}", (i / 2).rem_euclid(36)), [x, top - 24.0], Align::Middle, 16.0, ink);
        }
    }
    o.line([centre, top + 6.0], [centre - 7.0, top + 17.0], 2.0, ink);
    o.line([centre, top + 6.0], [centre + 7.0, top + 17.0], 2.0, ink);
    o.text(&format!("{:03}", heading.round() as i32 % 360), [centre, top + 48.0], Align::Middle, 22.0, ink);
}

/// Where the runway is, and with the wheels down, how to reach it.
fn landing(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (jet, a) = (&s.frame.player, &s.frame.approach);
    let centre = o.width * 0.5;
    if jet.surfaces.gear > 0.0 {
        let words = if jet.surfaces.gear < 1.0 { "GEAR MOVING" } else { "GEAR DOWN" };
        o.text(words, [centre, HEIGHT - 94.0], Align::Middle, 17.0, if jet.surfaces.gear < 1.0 { AMBER } else { ink });
    }
    let Some(runway) = s.runway.filter(|_| !jet.on_ground) else { return };
    let to = runway.threshold - jet.pos;
    // A diamond on the heading strip, held at its end when the runway is further round.
    let round = to_deg(remainder(to.heading() - jet.att.forward().heading(), TAU));
    let (x, y) = (centre + round.clamp(-19.0, 19.0) as f32 * 11.0, 134.0);
    for [a, b] in [[[-7.0, 0.0], [0.0, -8.0]], [[0.0, -8.0], [7.0, 0.0]], [[7.0, 0.0], [0.0, 8.0]], [[0.0, 8.0], [-7.0, 0.0]]] {
        o.line([x + a[0], y + a[1]], [x + b[0], y + b[1]], 2.0, GREEN);
    }
    o.text(&format!("RUNWAY {:.1} NM", to.flat().length() / NM), [centre, 194.0], Align::Middle, 15.0, ink);
    if !a.active {
        return;
    }
    o.text(
        &format!("LAND AT {:.0} KT", to_kt(s.land_at)),
        [centre, HEIGHT - 124.0],
        Align::Middle,
        17.0,
        if a.fast.abs() > 10.0 * KT { AMBER } else { ink },
    );

    // Its outline, which shows long before the tarmac does.
    let wide = o.width;
    let half = runway.width * 0.5;
    let corner = |along: f64, cross: f64| {
        let (x, y) = s.camera.project(wide as f64 / HEIGHT as f64, runway.point(along, cross))?;
        let p = [(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT];
        (p[0] > 0.0 && p[0] < wide && p[1] > 0.0 && p[1] < HEIGHT).then_some(p)
    };
    let corners = [corner(0.0, -half), corner(runway.length, -half), corner(runway.length, half), corner(0.0, half)];
    for i in 0..4 {
        if let (Some(a), Some(b)) = (corners[i], corners[(i + 1) % 4]) {
            o.line(a, b, 1.6, GREEN);
        }
    }

    // Two scales, as on an airliner: the mark is where the right path is, so fly toward it. They grow finer
    // as the runway nears.
    let full = (a.distance.max(0.0) * 0.03).max(15.0);
    let at = |off: f64| (-off / full).clamp(-1.0, 1.0) as f32 * 90.0;
    let (across, up) = (HEIGHT - 170.0, centre + 330.0);
    for i in -2..=2 {
        let step = i as f32 * 45.0;
        let r = if i == 0 { 5.0 } else { 3.0 };
        o.ring([centre + step, across], r, 1.6, ink);
        if !a.flare {
            o.ring([up, MIDDLE + step], r, 1.6, ink);
        }
    }
    let x = centre + at(a.lateral);
    o.line([x, across - 15.0], [x, across + 15.0], 5.0, GREEN);
    // Near the ground there is no path left to follow, only a gentle pull.
    if !a.flare {
        let y = MIDDLE - at(a.vertical);
        o.line([up - 15.0, y], [up + 15.0, y], 5.0, GREEN);
    }
}

fn landed(o: &mut Overlay, device: Device, grade: u32, t: &Touchdown) {
    let centre = o.width * 0.5;
    let top = 230.0;
    backdrop(o, centre, top, 620.0, 290.0);
    let verdict = match grade {
        _ if t.fault.is_some() => "HEAVY LANDING",
        95.. => "PERFECT",
        85.. => "SMOOTH",
        65.. => "GOOD",
        _ => "SAFE",
    };
    o.text(verdict, [centre, top + 56.0], Align::Middle, 24.0, if t.fault.is_some() { AMBER } else { GREEN });
    o.text(&format!("{grade}"), [centre, top + 138.0], Align::Middle, 64.0, WHITE);
    let feet = |m: f64| (m / FT).abs();
    let side = if t.place.cross < 0.0 { "LEFT" } else { "RIGHT" };
    let facts = format!(
        "SINK {:.0} FT/MIN   {:.0} FT {side}   {:.0} FT ALONG",
        feet(t.sink) * 60.0,
        feet(t.place.cross),
        feet(t.place.along)
    );
    o.text(&facts, [centre, top + 190.0], Align::Middle, 17.0, QUIET);
    let again = match device {
        Device::Pad => "A: LAND AGAIN",
        Device::Remote => "CLICK: LAND AGAIN",
        _ => "ENTER: LAND AGAIN",
    };
    o.text(again, [centre, top + 246.0], Align::Middle, 20.0, WHITE);
}

fn title(o: &mut Overlay, s: &Shown) {
    let centre = o.width * 0.5;
    let from = o.mark();
    o.text("GUNS ONLY", [centre, 300.0], Align::Middle, 96.0, WHITE);
    let start = match s.device {
        Device::Pad => "PRESS A TO FLY",
        Device::Remote => "CLICK TO FLY",
        _ => "PRESS ENTER TO FLY",
    };
    o.text(start, [centre, 400.0], Align::Middle, 28.0, GREEN);
    o.shade_since(from, EDGE);
}

fn pause(o: &mut Overlay, s: &Shown) {
    let centre = o.width * 0.5;
    let (top, row) = (320.0, 66.0);
    backdrop(o, centre, top - 70.0, 620.0, row * s.menu.choices().len() as f32 + 90.0);
    for (i, choice) in s.menu.choices().iter().enumerate() {
        let words = match choice {
            Choice::Resume => "RESUME".into(),
            Choice::Restart => "RESTART".into(),
            Choice::Landing => if s.practice { "FREE FLIGHT" } else { "LANDING PRACTICE" }.into(),
            Choice::Handling => format!("HANDLING: {}", handling(s.settings.handling)),
            Choice::View => format!("VIEW: {}", if s.settings.view == View::Cockpit { "COCKPIT" } else { "CHASE" }),
            Choice::Controls => "CONTROLS".into(),
            Choice::Credits => "CREDITS".into(),
            Choice::End => "END FLIGHT".into(),
            Choice::Classic => "CLASSIC GAME".into(),
        };
        let (y, lit) = (top + 30.0 + i as f32 * row, i == s.menu.item);
        if lit {
            o.line([centre - 270.0, y - 24.0], [centre - 270.0, y + 2.0], 5.0, GREEN);
        }
        o.text(&words, [centre - 240.0, y], Align::Left, 26.0, if lit { WHITE } else { QUIET });
    }
}

fn handling(law: Handling) -> &'static str {
    match law {
        Handling::Original => "ORIGINAL",
        Handling::Corrected => "CORRECTED",
    }
}

fn backdrop(o: &mut Overlay, centre: f32, top: f32, width: f32, height: f32) {
    o.panel([centre - width * 0.5, top], [width, height], 16.0, CARD);
}

fn controls(o: &mut Overlay, device: Device, centre: f32, top: f32) {
    let rows: &[(&str, &str)] = match device {
        Device::Pad => &[
            ("LEFT STICK", "FLY: PULL BACK TO CLIMB"),
            ("RIGHT STICK", "LOOK ROUND"),
            ("RT / LT", "POWER UP / DOWN"),
            ("RB / LB", "RUDDER"),
            ("HOLD X", "PULL PAST THE LIMIT"),
            ("R3", "COCKPIT OR CHASE VIEW"),
            ("D-PAD LEFT", "SWITCH HANDLING"),
            ("D-PAD DOWN", "GEAR, AND WITH IT THE WAY IN"),
        ],
        Device::Remote => &[
            ("REST A THUMB AND SLIDE", "LEAN AND TURN"),
            ("SLIDE DOWN / UP", "CLIMB / DIVE"),
            ("LIFT YOUR THUMB", "LEVELS OFF BY ITSELF"),
            ("CLICK TOP / BOTTOM", "FASTER / SLOWER"),
            ("CLICK RIGHT", "GEAR, THEN IT LANDS ITSELF"),
            ("PLAY / PAUSE", "COCKPIT OR CHASE VIEW"),
            ("BACK", "PAUSE"),
        ],
        _ => &[
            ("ARROWS", "FLY: DOWN TO CLIMB"),
            ("W / S", "POWER UP / DOWN"),
            ("A / D", "RUDDER"),
            ("I J K L", "LOOK ROUND"),
            ("HOLD SPACE", "PULL PAST THE LIMIT"),
            ("C", "COCKPIT OR CHASE VIEW"),
            ("G", "GEAR, AND WITH IT THE WAY IN"),
            ("T", "SWITCH HANDLING"),
            ("R", "START AGAIN"),
            ("H", "THIS CARD"),
        ],
    };
    let step = 40.0;
    backdrop(o, centre, top, 900.0, rows.len() as f32 * step + 44.0);
    for (i, (control, what)) in rows.iter().enumerate() {
        let y = top + 48.0 + i as f32 * step;
        o.text(control, [centre - 20.0, y], Align::Right, 19.0, WHITE);
        o.text(what, [centre + 20.0, y], Align::Left, 19.0, QUIET);
    }
}

/// The notices that the landscape's licences ask for, word for word. See assets/world/ATTRIBUTION.md.
const CREDITS: [&str; 5] = [
    "Elevation: produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 \
     provided under COPERNICUS by the European Union and ESA; all rights reserved",
    "The organisations in charge of the Copernicus programme by law or by delegation do not incur any liability for any use of \
     the Copernicus WorldDEM-30",
    "Land cover and fields: © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by \
     ESA WorldCover consortium",
    "Modified for this game: reprojected, smoothed and simplified; settlements, roads and airfields replaced with invented land \
     cover; a fictional runway added. Not for navigation.",
    "WorldCover: Creative Commons Attribution 4.0, creativecommons.org/licenses/by/4.0",
];

fn credits(o: &mut Overlay, centre: f32) {
    let (size, wide, step) = (17.0, 1000.0, 32.0);
    let mut lines: Vec<String> = Vec::new();
    for notice in CREDITS {
        let mut line = String::new();
        for word in notice.split(' ') {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if Overlay::text_width(&longer, size) > wide {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
        lines.push(String::new());
    }
    let tall = lines.len() as f32 * step + 30.0;
    let top = (HEIGHT - tall) * 0.5;
    backdrop(o, centre, top, wide + 90.0, tall);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre - wide * 0.5, top + 50.0 + i as f32 * step], Align::Left, size, WHITE);
    }
}

fn timing(o: &mut Overlay, s: &Shown, t: &Second, display: (u32, u32)) {
    let jet = &s.frame.player;
    let lines = [
        format!("{:.1} FPS  LONGEST GAP {:.1} MS", t.pictures_per_second, t.worst_gap),
        format!("WORK {:.2} MS  MOST {:.2}", t.cost.think + t.cost.draw, t.worst_work),
        format!("THINK {:.2}  DRAW {:.2}  WAIT {:.2}", t.cost.think, t.cost.draw, t.cost.wait),
        format!("{} X {}  {}", display.0, display.1, s.machine),
        format!("G {:.1}  ALPHA {:.0}  MACH {:.2}  {}", jet.g, to_deg(jet.alpha), jet.mach, handling(s.settings.handling)),
    ];
    let from = o.mark();
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [SAFE, 90.0 + i as f32 * 26.0], Align::Left, 14.0, WHITE);
    }
    o.shade_since(from, EDGE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runway::Place;
    use guns_core::v3;

    /// Every screen, on every shape of display, with every device: nothing may leave the picture.
    #[test]
    fn everything_stays_on_the_screen() {
        let mut frame = Frame::default();
        frame.player.surfaces.gear = 1.0;
        frame.player.pos = V3::UP * 300.0;
        frame.approach.active = true;
        let runway = Runway { threshold: v3(100.0, 0.0, 3_000.0), heading: 0.0, length: 2_800.0, width: 45.0 };
        let touchdown = Touchdown { sink: 3.9, place: Place { along: 1_500.0, cross: -20.0 }, fault: None };
        let camera = Camera { eye: V3::ZERO, att: Default::default(), fov_y: 1.0, near: 0.1 };
        for display in [(1920, 1080), (2560, 1664), (3840, 2160), (1280, 960)] {
            for page in [Page::Title, Page::Flying, Page::Paused] {
                for device in [Device::None, Device::Pad, Device::Remote] {
                    for view in [View::Cockpit, View::Chase] {
                        for card in [None, Some(Card::Controls), Some(Card::Credits)] {
                            let menu = Menu { page, item: 0, classic: true };
                            let settings = Settings { view, ..Default::default() };
                            let (second, machine) = (Second::default(), "APPLE M5");
                            let shown = Shown {
                                menu: &menu,
                                frame: &frame,
                                camera,
                                view,
                                settings: &settings,
                                device,
                                card,
                                note: Some("CORRECTED HANDLING"),
                                crashed: None,
                                fault: None,
                                runway: Some(runway),
                                landed: (view == View::Chase).then_some((62, touchdown)),
                                land_at: 65.0,
                                practice: false,
                                veil: 0.5,
                                timing: Some(&second),
                                machine,
                            };
                            let [left, top, right, bottom] = draw(&shown, display).bounds();
                            let (w, h) = (display.0 as f32, display.1 as f32);
                            assert!(
                                left >= 0.0 && top >= 0.0 && right <= w && bottom <= h,
                                "{display:?} {page:?} {device:?} {card:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
