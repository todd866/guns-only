//! Ordinary flight instruments: how fast, how high, which way, and where the jet is going. Then the
//! menus, and a card that says what the controls do.

use crate::camera::View;
use crate::circuit::{CLEAR, GEAR_LIMIT, aerobrake};
use crate::flight::Begin;
use crate::glass::{self, Glass};
use crate::helo_play::{HeloPlay, Trip};
use crate::helo_view::{self, Seen};
use crate::land::Land;
use crate::menu::{Choice, Menu, Page};
use crate::runway::{GLIDE, Landing, Runway, Touchdown};
use crate::settings::Settings;
use crate::timing::Second;
use guns_core::frame::Leg;
use guns_core::math::{TAU, cos, remainder, wrap_tau};
use guns_core::units::{FT, KT, NM, deg, to_deg, to_ft, to_kt};
use guns_core::{Device, Frame, V3};
use guns_flight::Handling;
use guns_flight::helo::Help;
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// A card of words that can be laid over the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Controls,
    Credits,
    /// Where to begin.
    Begin,
}

/// Something is on its way, or did not come, and the menu makes room to say so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    Coming,
    Failed,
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
    /// What broke it, in words, if there is something to learn.
    pub fault: Option<&'static str>,
    /// The helicopter, when it is flown and not the jet.
    pub helo: Option<&'a HeloPlay>,
    pub land: &'a dyn Land,
    /// What the next flight is, if it is in the helicopter.
    pub trip: Option<Trip>,
    pub wait: Option<Wait>,
    pub runway: Option<Runway>,
    /// The last landing, once its grade is sure.
    pub landed: Option<(Landing, Touchdown)>,
    /// Calibrated airspeed to raise the nose at, m/s.
    pub rotate: f64,
    /// Where the next flight begins.
    pub begin: Begin,
    /// How much of the picture is hidden in white, 0..1.
    pub veil: f32,
    pub timing: Option<&'a Second>,
    pub machine: &'a str,
    /// The phone it is drawn for, if it is one.
    pub glass: Option<Glass>,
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
    // A menu for fingers needs the whole of a phone.
    let seen = s.menu.page != Page::Title && !(s.menu.page == Page::Paused && s.glass.is_some());
    if let Some(helo) = s.helo.filter(|_| seen) {
        let inside = s.view == View::Cockpit;
        let (flight, small) = (&helo.flight, s.glass.is_some());
        helo_view::write(&mut o, &Seen { flight, frame: s.frame, camera: &s.camera, land: s.land, inside, thumb: s.device == Device::Remote, small });
        if let Some(g) = &s.glass {
            glass::helicopter(&mut o, s, g, helo);
        }
    } else if seen {
        let from = o.mark();
        let ink = if s.view == View::Cockpit { GREEN } else { WHITE };
        if s.view == View::Cockpit {
            attitude(&mut o, s, ink);
        }
        match &s.glass {
            Some(g) => glass::numbers(&mut o, s, g, ink),
            None => numbers(&mut o, s, ink),
        }
        runway(&mut o, s, ink);
        o.shade_since(from, EDGE);
    }
    let centre = o.width * 0.5;
    if s.menu.page != Page::Flying {
        // Messages from the air wait until the menu is out of the way.
    } else if s.frame.gcas.flying && s.crashed.is_none() {
        note(&mut o, s, "TERRAIN", 330.0, AMBER);
    } else if let Some((words, true)) = s.helo.and_then(|h| h.advice(s.device, s.land)) {
        note(&mut o, s, words, 330.0, AMBER);
    } else if let Some(words) = s.note {
        note(&mut o, s, words, 300.0, WHITE);
    } else if let Some((words, urgent)) = s.helo.and_then(|h| h.advice(s.device, s.land)) {
        note(&mut o, s, words, 250.0, if urgent { AMBER } else { GREEN });
    } else if let Some((words, ink)) = advice(s).filter(|_| s.settings.help && s.crashed.is_none()) {
        note(&mut o, s, &words, 250.0, ink);
    }
    if let Some((landing, touchdown)) = s.landed.filter(|_| s.menu.page == Page::Flying && s.crashed.is_none()) {
        match &s.glass {
            Some(g) => glass::landed(&mut o, g, &landing, &touchdown),
            None => landed(&mut o, s.device, &landing, &touchdown),
        }
    }
    if let Some((words, grade)) = s.helo.and_then(HeloPlay::result).filter(|_| s.menu.page == Page::Flying) {
        done(&mut o, s, words, grade);
    }
    if let Some(t) = s.crashed {
        // Fade out while the next flight is made ready.
        let dark = (t as f32 / 1.2).clamp(0.0, 1.0);
        let wide = o.width;
        o.panel([0.0, 0.0], [wide, HEIGHT], 0.0, [0.0, 0.0, 0.0, dark]);
        if let Some(fault) = s.fault.filter(|_| s.menu.page == Page::Flying) {
            note(&mut o, s, fault, 330.0, AMBER);
        }
    }
    match (s.menu.page, &s.glass) {
        (Page::Paused, _) if let Some(wait) = s.wait => waiting(&mut o, s, wait),
        (Page::Title, Some(g)) => glass::title(&mut o, s, g),
        (Page::Paused, Some(g)) if s.card.is_none() => glass::pause(&mut o, s, g),
        (_, Some(g)) => match s.card {
            Some(Card::Controls) => glass::controls(&mut o, s, g),
            Some(Card::Credits) => glass::credits(&mut o, g),
            Some(Card::Begin) => glass::begin(&mut o, s, g),
            None => {}
        },
        (Page::Title, None) => {
            title(&mut o, s);
            controls(&mut o, words::controls(s.device, false), centre, 560.0);
        }
        (Page::Paused, None) if s.card.is_none() => pause(&mut o, s),
        _ => match s.card {
            Some(Card::Controls) => controls(&mut o, words::controls(s.device, s.helo.is_some()), centre, 300.0),
            Some(Card::Credits) => credits(&mut o, centre),
            // Only a finger has a use for it. Others turn through the places in the menu.
            Some(Card::Begin) => {}
            None => {}
        },
    }
    // A phone has no way to ask for it, and no room.
    if let Some(second) = s.timing.filter(|_| s.glass.is_none()) {
        timing(&mut o, s, second, display);
    }
    o
}

fn note(o: &mut Overlay, s: &Shown, words: &str, y: f32, ink: Ink) {
    if let Some(g) = &s.glass {
        return glass::note(o, g, words, ink);
    }
    let from = o.mark();
    let centre = o.width * 0.5;
    o.text(words, [centre, y], Align::Middle, 24.0, ink);
    o.shade_since(from, EDGE);
}

/// Horizon and climb lines where they really are, where the nose points, and where the jet is going.
fn attitude(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (jet, eye) = (&s.frame.player, s.camera.eye);
    let (wide, size) = (o.width, glass::small(s.glass.as_ref()));
    let on_screen = |dir: V3| shows_at(s, wide, eye + dir * 1000.0);
    let Some(nose) = on_screen(jet.att.forward()) else { return };
    // The glass is only so big. Keep to a circle round the nose.
    let on_glass = |p: [f32; 2]| {
        (40.0..wide - 40.0).contains(&p[0]) && ((p[0] - nose[0]).powi(2) + (p[1] - nose[1]).powi(2)).sqrt() < 235.0
    };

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
                o.text(&format!("{}", step * 10), [end[0], end[1] + size * 0.5], Align::Middle, size, ink);
            }
        }
    }
    // This one goes lower than the rest: with the nose high in the flare it is what the pilot lands by.
    if let Some(at) = on_screen(along)
        .filter(|p| on_glass(*p) || (p[0] - nose[0]).abs() < 235.0 && (0.0..430.0).contains(&(p[1] - nose[1])))
    {
        path_marker(o, at, glass::marks(s.glass.as_ref()), ink);
    }
}

/// Where a place in the world shows on the screen, if it is ahead.
fn shows_at(s: &Shown, wide: f32, place: V3) -> Option<[f32; 2]> {
    let (x, y) = s.camera.project(wide as f64 / HEIGHT as f64, place)?;
    Some([(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT])
}

/// Where the jet is going, whatever its nose is doing.
fn path_marker(o: &mut Overlay, [x, y]: [f32; 2], k: f32, ink: Ink) {
    let (r, wing, fin, thick) = (9.0 * k, 24.0 * k, 19.0 * k, 2.4 * k);
    o.ring([x, y], r, thick, ink);
    o.line([x - wing, y], [x - r, y], thick, ink);
    o.line([x + r, y], [x + wing, y], thick, ink);
    o.line([x, y - r], [x, y - fin], thick, ink);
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

    // Under the speed, the speed to fly. Under the height, the wheels.
    let a = &s.frame.approach;
    if s.settings.help && a.speed > 0.0 && !jet.on_ground {
        let off = (jet.cas - a.speed).abs() > 15.0 * KT;
        o.text(&format!("FLY {:.0}", to_kt(a.speed)), [left, y + 58.0], Align::Right, 17.0, if off { AMBER } else { ink });
    }
    let gear = jet.surfaces.gear;
    if gear > 0.0 {
        let (words, ink) = if gear < 1.0 { ("GEAR MOVING", AMBER) } else { ("GEAR DOWN", ink) };
        o.text(words, [right + 60.0, y + 34.0], Align::Right, 17.0, ink);
    }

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

/// Where the runway is, and near it, how to reach it.
fn runway(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (jet, a) = (&s.frame.player, &s.frame.approach);
    let (wide, centre) = (o.width, o.width * 0.5);
    let Some(runway) = s.runway.filter(|_| !jet.on_ground) else { return };
    let to = runway.threshold - jet.pos;
    // A diamond on the heading strip, held at its end when the runway is further round.
    let round = to_deg(remainder(to.heading() - jet.att.forward().heading(), TAU)).clamp(-19.0, 19.0) as f32 / 19.0;
    let away = format!("RUNWAY {:.1} NM", to.flat().length() / NM);
    let k = glass::marks(s.glass.as_ref());
    if let Some(g) = &s.glass {
        glass::runway(o, g, round, &away, ink);
    } else {
        diamond(o, [centre + round * 209.0, 134.0], 8.0);
        o.text(&away, [centre, 194.0], Align::Middle, 15.0, ink);
    }
    if a.leg == Leg::None {
        return;
    }

    // Everything here is flown by the path marker, so it shows from behind the jet too.
    let eye = s.camera.eye;
    let toward = |dir: V3| shows_at(s, wide, eye + dir * 1000.0);
    let marker = toward(jet.vel.unit_or(jet.att.forward()));
    if let Some(at) = marker.filter(|_| s.view == View::Chase) {
        path_marker(o, at, k, ink);
    }
    if a.leg == Leg::Final {
        // Put this dashed line and the marker on the near end of the runway, and that is the glide path.
        for i in [-3.5, -2.5, -1.5, 1.5, 2.5, 3.5] {
            let at = |across: f64| toward(V3::from_heading(runway.heading + deg(across), -deg(GLIDE)));
            if let (Some(a), Some(b)) = (at(i - 0.3), at(i + 0.3)) {
                o.line(a, b, 2.0, ink);
            }
        }
        if let Some(at) = marker {
            angle_bracket(o, at, k, to_deg(jet.alpha - s.settings.handling.on_speed()) as f32, ink);
        }
    }
    if !s.settings.help {
        return;
    }
    if a.active {
        // The runway's outline, which shows long before the tarmac does.
        let half = runway.width * 0.5;
        let corner = |along: f64, cross: f64| {
            shows_at(s, wide, runway.point(along, cross))
                .filter(|p| p[0] > 0.0 && p[0] < wide && p[1] > 0.0 && p[1] < HEIGHT)
        };
        let corners = [corner(0.0, -half), corner(runway.length, -half), corner(runway.length, half), corner(0.0, half)];
        for i in 0..4 {
            if let (Some(a), Some(b)) = (corners[i], corners[(i + 1) % 4]) {
                o.line(a, b, 1.6, GREEN);
            }
        }
    }
    // Where to put the marker. In a hard turn that is further round than the screen, so it waits at the edge
    // of a circle that keeps clear of the numbers.
    if let (Some(m), true) = (marker, a.steer != V3::ZERO) {
        let mut at = toward(a.steer).unwrap_or_else(|| {
            let right = remainder(a.steer.heading() - jet.vel.heading(), TAU) > 0.0;
            [if right { wide } else { 0.0 }, MIDDLE]
        });
        let (dx, dy) = (at[0] - m[0], at[1] - m[1]);
        let far = (dx * dx + dy * dy).sqrt();
        let reach = CUE_REACH.min(wide * 0.32);
        if far > reach {
            at = [m[0] + dx * reach / far, m[1] + dy * reach / far];
            let along = |d: f32| [m[0] + dx * d * k / far, m[1] + dy * d * k / far];
            o.line(along(34.0), along(80.0), 2.4 * k, GREEN);
        }
        diamond(o, at, 15.0 * k);
    }
}

const CUE_REACH: f32 = 220.0;

pub fn diamond(o: &mut Overlay, [x, y]: [f32; 2], r: f32) {
    let points = [[x - r, y], [x, y - r], [x + r, y], [x, y + r]];
    for i in 0..4 {
        o.line(points[i], points[(i + 1) % 4], 2.2, GREEN);
    }
}

/// Beside the marker, which sits in the middle of it at the right angle of attack: high in the bracket is
/// slow, and low is fast.
fn angle_bracket(o: &mut Overlay, [x, y]: [f32; 2], k: f32, slow: f32, ink: Ink) {
    let degree = 12.0 * k;
    let middle = y + slow.clamp(-5.0, 5.0) * degree;
    let (left, right) = (x - 46.0 * k, x - 34.0 * k);
    for off in [-2.0, 0.0, 2.0] {
        o.line([left, middle + off * degree], [right, middle + off * degree], 2.0 * k, ink);
    }
    o.line([left, middle - 2.0 * degree], [left, middle + 2.0 * degree], 2.0 * k, ink);
}

/// The one thing to do next, on the ground and round the circuit.
fn advice(s: &Shown) -> Option<(String, Ink)> {
    if s.helo.is_some() {
        return None;
    }
    let (jet, a) = (&s.frame.player, &s.frame.approach);
    let per = |pad: &'static str, remote: &'static str, touch: &'static str, keys: &'static str| match s.device {
        Device::Pad => pad,
        Device::Remote => remote,
        Device::Touch => touch,
        _ => keys,
    };
    let say = |words: &str| Some((words.to_string(), GREEN));
    let warn = |words: &str| Some((words.to_string(), AMBER));
    let gear = jet.surfaces.gear;
    // The jet works the gear for a single thumb.
    let by_hand = !matches!(s.device, Device::Remote | Device::Touch);
    if gear > 0.0 && !jet.on_ground && jet.cas > GEAR_LIMIT + 5.0 * KT && by_hand {
        return warn("TOO FAST FOR THE GEAR");
    }
    match a.leg {
        Leg::None => None,
        Leg::LineUp => say(per("HOLD RT FOR POWER", "CLICK THE TOP FOR POWER", "TAP + TO TAKE OFF", "HOLD W FOR POWER")),
        Leg::Roll => Some((format!("ROTATE AT {:.0}", to_kt(s.rotate)), GREEN)),
        Leg::Rotate => {
            say(per("PULL BACK GENTLY", "SLIDE DOWN TO LIFT OFF", "SLIDE UP TO LIFT OFF", "HOLD DOWN TO LIFT OFF"))
        }
        Leg::Away if gear < 1.0 || !by_hand => None,
        Leg::Away if jet.vel.y > 1.0 && jet.agl > CLEAR => say(per("GEAR UP: D-PAD DOWN", "", "", "GEAR UP: G")),
        Leg::Away => say("LET IT CLIMB"),
        Leg::Home => say("FOLLOW THE DIAMOND HOME"),
        Leg::Initial => {
            let r = s.runway?;
            Some((
                format!(
                    "INITIAL: LEVEL AT {:.0} FEET, 300 KNOTS",
                    (to_ft(r.threshold.y + r.circuit) / 100.0).round() * 100.0
                ),
                GREEN,
            ))
        }
        Leg::Break if s.runway?.break_left => say("BREAK LEFT: 3 G, HOLD YOUR HEIGHT"),
        Leg::Break => say("BREAK RIGHT: 3 G, HOLD YOUR HEIGHT"),
        Leg::Downwind | Leg::Base | Leg::Final if gear == 0.0 && by_hand => say(if jet.cas < GEAR_LIMIT {
            per("GEAR DOWN: D-PAD DOWN", "", "", "GEAR DOWN: G")
        } else {
            "SLOW BELOW 250 FOR THE GEAR"
        }),
        Leg::Downwind => say("DOWNWIND: HOLD 200 KNOTS"),
        Leg::Base => say("TURN DOWN TO THE RUNWAY"),
        Leg::Final if a.flare => say(per("PULL GENTLY", "SLIDE DOWN GENTLY", "SLIDE UP GENTLY", "PULL GENTLY")),
        // The rule is wings level and on the line by a mile out, or not at all.
        Leg::Final if a.distance < 1_600.0 && (a.lateral.abs() > 60.0 || a.vertical.abs() > 40.0) => warn(per(
            "NOT LINED UP: GO AROUND",
            "NOT LINED UP: CLICK THE TOP",
            "NOT LINED UP: GO AROUND",
            "NOT LINED UP: GO AROUND",
        )),
        Leg::Final if a.fast > 12.0 * KT => warn("TOO FAST"),
        Leg::Final if a.fast < -10.0 * KT => warn(if by_hand { "TOO SLOW: ADD POWER" } else { "TOO SLOW" }),
        Leg::Final => say("FINAL: MARKER ON THE NEAR END"),
        Leg::RollOut if by_hand && aerobrake(jet.cas, &s.runway?, jet.pos) => say("KEEP THE NOSE UP TO SLOW DOWN"),
        Leg::RollOut if jet.vel.length() > 10.0 => say("NOSE DOWN, BRAKES ON"),
        Leg::RollOut => None,
    }
}

fn landed(o: &mut Overlay, device: Device, landing: &Landing, t: &Touchdown) {
    let centre = o.width * 0.5;
    let top = 290.0;
    backdrop(o, centre, top, 620.0, 316.0);
    let bad = t.fault.is_some();
    o.text(landing.reason, [centre, top + 56.0], Align::Middle, 24.0, if bad { AMBER } else { GREEN });
    o.text(&format!("{}", landing.grade), [centre, top + 138.0], Align::Middle, 64.0, WHITE);
    for (i, fact) in words::touchdown(t).iter().enumerate() {
        o.text(fact, [centre, top + 184.0 + i as f32 * 28.0], Align::Middle, 17.0, QUIET);
    }
    o.text(words::again(device), [centre, top + 272.0], Align::Middle, 20.0, WHITE);
}

/// A job in the helicopter is done, and how well if there is a number for it.
fn done(o: &mut Overlay, s: &Shown, words: &str, grade: Option<u32>) {
    let again = words::another(s.device);
    if let Some(g) = &s.glass {
        return glass::done(o, g, words, grade, again, GREEN);
    }
    let centre = o.width * 0.5;
    let (top, more) = (200.0, if grade.is_some() { 84.0 } else { 0.0 });
    backdrop(o, centre, top, 560.0, 136.0 + more);
    o.text(words, [centre, top + 52.0], Align::Middle, 26.0, GREEN);
    if let Some(grade) = grade {
        o.text(&format!("{grade}"), [centre, top + 126.0], Align::Middle, 56.0, WHITE);
    }
    o.text(again, [centre, top + 100.0 + more], Align::Middle, 20.0, WHITE);
}

fn waiting(o: &mut Overlay, s: &Shown, wait: Wait) {
    let (words, ink) = match wait {
        Wait::Coming => ("GETTING THE HELICOPTER READY", WHITE),
        Wait::Failed => ("THE HELICOPTER DID NOT ARRIVE", AMBER),
    };
    let back = words::back(s.device);
    if let Some(g) = &s.glass {
        return glass::done(o, g, words, None, back, ink);
    }
    let centre = o.width * 0.5;
    backdrop(o, centre, 460.0, 780.0, 136.0);
    o.text(words, [centre, 516.0], Align::Middle, 26.0, ink);
    o.text(back, [centre, 564.0], Align::Middle, 18.0, QUIET);
}

fn title(o: &mut Overlay, s: &Shown) {
    let centre = o.width * 0.5;
    let from = o.mark();
    o.text("GUNS ONLY", [centre, 300.0], Align::Middle, 96.0, WHITE);
    o.text(words::start(s.device), [centre, 400.0], Align::Middle, 28.0, GREEN);
    o.shade_since(from, EDGE);
}

fn pause(o: &mut Overlay, s: &Shown) {
    let centre = o.width * 0.5;
    let count = s.menu.choices().len();
    // Closer together when there are more than fit at the usual distance on a television.
    let row = (760.0 / count as f32).min(66.0);
    let top = if count > 10 { 250.0 } else { 320.0 };
    backdrop(o, centre, top - 70.0, 700.0, row * count as f32 + 90.0);
    for (i, choice) in s.menu.choices().iter().enumerate() {
        let words = words::choice(*choice, s);
        let (y, lit) = (top + 30.0 + i as f32 * row, i == s.menu.item);
        if lit {
            o.line([centre - 310.0, y - 24.0], [centre - 310.0, y + 2.0], 5.0, GREEN);
        }
        o.text(&words, [centre - 280.0, y], Align::Left, 26.0, if lit { WHITE } else { QUIET });
    }
}

/// What is said on a screen of any shape.
pub mod words {
    use super::*;

    pub fn start(device: Device) -> &'static str {
        match device {
            Device::Pad => "PRESS A TO FLY",
            Device::Remote => "CLICK TO FLY",
            Device::Touch => "TAP TO FLY",
            _ => "PRESS ENTER TO FLY",
        }
    }

    pub fn again(device: Device) -> &'static str {
        match device {
            Device::Pad => "A: LAND AGAIN",
            Device::Remote => "CLICK: LAND AGAIN",
            _ => "ENTER: LAND AGAIN",
        }
    }

    /// The help in the helicopter, in the menu and by itself.
    pub fn helicopter_help(help: Help) -> (&'static str, &'static str) {
        match help {
            Help::Easy => ("EASY", "HELP: EASY"),
            Help::Steady => ("SOME", "HELP: SOME. IT ONLY HOLDS LEVEL"),
            Help::None => ("NONE", "HELP: NONE"),
        }
    }

    pub fn another(device: Device) -> &'static str {
        match device {
            Device::Pad => "A: DO IT AGAIN",
            Device::Remote => "CLICK: DO IT AGAIN",
            Device::Touch => "TAP: DO IT AGAIN",
            _ => "ENTER: DO IT AGAIN",
        }
    }

    pub fn back(device: Device) -> &'static str {
        match device {
            Device::Pad => "B: THE MENU",
            Device::Remote => "BACK: THE MENU",
            Device::Touch => "TAP: THE MENU",
            _ => "ESC: THE MENU",
        }
    }

    pub fn choice(choice: Choice, s: &Shown) -> String {
        let settings = s.settings;
        match choice {
            Choice::Resume => "RESUME".into(),
            Choice::Restart => "RESTART".into(),
            Choice::Begin if s.trip.is_some() => "BEGIN: IN THE JET".into(),
            Choice::Helicopter => format!("HELICOPTER: {}", s.trip.map_or("NO", Trip::words)),
            Choice::Help if s.helo.is_some() => format!("HELP: {}", helicopter_help(settings.helicopter).0),
            Choice::Begin => format!("BEGIN: {}", place(s.begin)),
            Choice::Help => format!("RUNWAY HELP: {}", if settings.help { "ON" } else { "OFF" }),
            Choice::Handling => format!("HANDLING: {}", handling(settings.handling)),
            Choice::View => format!("VIEW: {}", if settings.view == View::Cockpit { "COCKPIT" } else { "CHASE" }),
            Choice::Sound if settings.gain() == 0.0 => "SOUND: OFF".into(),
            Choice::Sound => format!("SOUND: {}%", settings.volume as u32 * 10),
            Choice::Controls => "CONTROLS".into(),
            Choice::Credits => "CREDITS".into(),
            Choice::End => "END FLIGHT".into(),
            Choice::Classic => "CLASSIC GAME".into(),
        }
    }

    pub fn place(begin: Begin) -> &'static str {
        match begin {
            Begin::Air => "IN THE AIR",
            Begin::Runway => "ON THE RUNWAY",
            Begin::Overhead => "OVERHEAD BREAK",
            Begin::StraightIn => "STRAIGHT IN",
        }
    }

    /// The figures of a landing.
    pub fn touchdown(t: &Touchdown) -> [String; 2] {
        let feet = |m: f64| (m / FT).abs();
        let side = if t.place.cross < 0.0 { "LEFT" } else { "RIGHT" };
        [
            format!("SINK {:.0} FT/MIN AT {:.0} DEGREES", feet(t.sink) * 60.0, to_deg(t.alpha)),
            format!("{:.0} FT {side}, {:.0} FT ALONG", feet(t.place.cross), feet(t.place.along)),
        ]
    }

    /// `helicopter` is the card for that and not for the jet.
    pub fn controls(device: Device, helicopter: bool) -> &'static [(&'static str, &'static str)] {
        if helicopter {
            return in_helicopter(device);
        }
        match device {
            Device::Pad => &[
                ("LEFT STICK", "FLY: PULL BACK TO CLIMB"),
                ("RIGHT STICK", "LOOK ROUND"),
                ("RT / LT", "POWER UP / DOWN"),
                ("RB / LB", "RUDDER"),
                ("HOLD X", "PULL PAST THE LIMIT"),
                ("R3", "COCKPIT OR CHASE VIEW"),
                ("D-PAD LEFT", "SWITCH HANDLING"),
                ("D-PAD DOWN", "GEAR"),
            ],
            Device::Remote => &[
                ("REST A THUMB AND SLIDE", "LEAN AND TURN"),
                ("SLIDE DOWN / UP", "CLIMB / DIVE"),
                ("LIFT YOUR THUMB", "LEVELS OFF BY ITSELF"),
                ("CLICK TOP / BOTTOM", "FASTER / SLOWER"),
                ("PLAY / PAUSE", "COCKPIT OR CHASE VIEW"),
                ("BACK", "PAUSE"),
            ],
            Device::Touch => &[
                ("SLIDE A THUMB", "LEAN AND TURN"),
                ("SLIDE UP / DOWN", "CLIMB / DIVE"),
                ("LIFT YOUR THUMB", "LEVELS OFF BY ITSELF"),
                ("+ / -", "FASTER / SLOWER"),
                ("SLIDE A SECOND THUMB", "LOOK ROUND"),
                ("TAP", "THE MENU"),
            ],
            _ => &[
                ("ARROWS", "FLY: DOWN TO CLIMB"),
                ("W / S", "POWER UP / DOWN"),
                ("A / D", "RUDDER"),
                ("I J K L", "LOOK ROUND"),
                ("HOLD SPACE", "PULL PAST THE LIMIT"),
                ("C", "COCKPIT OR CHASE VIEW"),
                ("G", "GEAR"),
                ("T", "SWITCH HANDLING"),
                ("R", "START AGAIN"),
                ("H", "THIS CARD"),
            ],
        }
    }

    fn in_helicopter(device: Device) -> &'static [(&'static str, &'static str)] {
        match device {
            Device::Pad => &[
                ("LEFT STICK", "GO THAT WAY. LET GO TO STOP"),
                ("RT / LT", "UP / DOWN"),
                ("RIGHT STICK", "TURN AND LOOK"),
                ("D-PAD DOWN / UP", "HOOK DOWN / UP"),
                ("A", "KEEP THIS SPEED"),
                ("R3", "COCKPIT OR CHASE VIEW"),
                ("D-PAD LEFT", "MORE OR LESS HELP"),
            ],
            Device::Remote => &[
                ("SLIDE", "MOVE THE CIRCLE. IT FOLLOWS"),
                ("CLICK", "LAND THERE, OR LOWER THE HOOK"),
                ("PLAY / PAUSE", "COCKPIT OR CHASE VIEW"),
                ("BACK", "PAUSE"),
            ],
            Device::Touch => &[
                ("SLIDE A THUMB", "GO THAT WAY"),
                ("LIFT YOUR THUMB", "IT STOPS"),
                ("+ / -", "UP / DOWN"),
                ("SLIDE A SECOND THUMB", "TURN"),
                ("TAP OVER SOMEONE", "LOWER THE HOOK"),
                ("TAP", "THE MENU"),
            ],
            _ => &[
                ("ARROWS", "GO THAT WAY. LET GO TO STOP"),
                ("W / S", "UP / DOWN"),
                ("A / D", "TURN"),
                ("G / H", "HOOK DOWN / UP"),
                ("SPACE", "KEEP THIS SPEED"),
                ("I J K L", "LOOK ROUND"),
                ("C", "COCKPIT OR CHASE VIEW"),
                ("T", "MORE OR LESS HELP"),
                ("R", "START AGAIN"),
            ],
        }
    }

    /// The notices, broken into lines no wider than `wide`, with an empty one after each.
    pub fn credits(size: f32, wide: f32) -> Vec<String> {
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
        lines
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

fn controls(o: &mut Overlay, rows: &[(&str, &str)], centre: f32, top: f32) {
    let step = 40.0;
    backdrop(o, centre, top, 900.0, rows.len() as f32 * step + 44.0);
    for (i, (control, what)) in rows.iter().enumerate() {
        let y = top + 48.0 + i as f32 * step;
        o.text(control, [centre - 20.0, y], Align::Right, 19.0, WHITE);
        o.text(what, [centre + 20.0, y], Align::Left, 19.0, QUIET);
    }
}

/// The notices that the landscape's licences ask for, word for word. See assets/world/ATTRIBUTION.md.
const CREDITS: [&str; 6] = [
    "Elevation: produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 \
     provided under COPERNICUS by the European Union and ESA; all rights reserved",
    "The organisations in charge of the Copernicus programme by law or by delegation do not incur any liability for any use of \
     the Copernicus WorldDEM-30",
    "Land cover and fields: © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by \
     ESA WorldCover consortium",
    "Modified for this game: reprojected, smoothed and simplified; settlements, roads and airfields replaced with invented land \
     cover; a fictional runway added. Not for navigation.",
    "WorldCover: Creative Commons Attribution 4.0, creativecommons.org/licenses/by/4.0",
    "Sound: shaped from public-domain recordings by the United States military and the National Park Service, who do not \
     endorse this game",
];

fn credits(o: &mut Overlay, centre: f32) {
    let (size, wide, step) = (17.0, 1000.0, 32.0);
    let lines = words::credits(size, wide);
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
    use crate::land::Plain;
    use crate::runway::Place;
    use guns_core::v3;

    /// Each card and none, in the jet and in the helicopter over a ship and with its job done.
    fn cards() -> impl Iterator<Item = (Option<Card>, Option<HeloPlay>)> {
        [None, Some(Card::Controls), Some(Card::Credits), Some(Card::Begin)].into_iter().flat_map(|card| {
            let ship = HeloPlay::new(Trip::Ship.sortie(), Help::Easy, &Plain);
            let mut home = HeloPlay::new(Trip::Free.sortie(), Help::Easy, &Plain);
            home.finish();
            [None, Some(ship), Some(home)].map(|helo| (card, helo))
        })
    }
    fn on_final() -> Frame {
        let mut frame = Frame::default();
        frame.player.surfaces.gear = 1.0;
        frame.player.pos = V3::UP * 300.0;
        (frame.approach.active, frame.approach.leg) = (true, Leg::Final);
        frame.approach.steer = V3::from_heading(1.0, 0.0);
        frame
    }
    fn field() -> (Runway, Touchdown) {
        let runway = Runway {
            threshold: v3(100.0, 0.0, 3_000.0),
            heading: 0.0,
            length: 2_800.0,
            width: 45.0,
            break_left: true,
            circuit: 457.0,
        };
        let touchdown =
            Touchdown { sink: 3.9, alpha: 0.2, slow: 0.0, place: Place { along: 1_500.0, cross: -20.0 }, fault: None };
        (runway, touchdown)
    }

    /// Every screen, on every shape of display, with every device: nothing may leave the picture.
    #[test]
    fn everything_stays_on_the_screen() {
        let frame = on_final();
        let (runway, touchdown) = field();
        let camera = Camera { eye: V3::ZERO, att: Default::default(), fov_y: 1.0, near: 0.1 };
        for display in [(1920, 1080), (2560, 1664), (3840, 2160), (1280, 960)] {
            for page in [Page::Title, Page::Flying, Page::Paused] {
                for device in [Device::None, Device::Pad, Device::Remote] {
                    for view in [View::Cockpit, View::Chase] {
                        for (card, helo) in cards() {
                            let menu = Menu { page, item: 0, classic: true, helicopter: helo.is_some() };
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
                                helo: helo.as_ref(),
                                land: &Plain,
                                trip: helo.as_ref().map(|_| Trip::Free),
                                wait: (helo.is_some() && device == Device::Pad).then_some(Wait::Coming),
                                runway: Some(runway),
                                landed: (view == View::Chase).then(|| (touchdown.landing(), touchdown)),
                                rotate: 70.0,
                                begin: Begin::Overhead,
                                veil: 0.5,
                                timing: Some(&second),
                                machine,
                                glass: None,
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

    /// The same on phones held either way, whatever is in the player's hands.
    #[test]
    fn everything_stays_on_a_phone() {
        let mut frame = on_final();
        (frame.player.surfaces.gear, frame.approach.speed) = (0.5, 70.0);
        let (runway, touchdown) = field();
        let camera = Camera { eye: V3::ZERO, att: Default::default(), fov_y: 1.4, near: 0.1 };
        let phones = [
            ((1688, 780), 390.0, [47.0, 0.0, 47.0, 21.0]),
            ((780, 1688), 844.0, [0.0, 47.0, 0.0, 34.0]),
            ((750, 1106), 553.0, [0.0; 4]),
        ];
        for (display, tall, edges) in phones {
            for page in [Page::Title, Page::Flying, Page::Paused] {
                for device in [Device::Touch, Device::Pad, Device::Keyboard] {
                    for view in [View::Cockpit, View::Chase] {
                        for (card, helo) in cards() {
                            let menu = Menu { page, item: 0, classic: true, helicopter: helo.is_some() };
                            let shown = Shown {
                                menu: &menu,
                                frame: &frame,
                                camera,
                                view,
                                settings: &Settings::default(),
                                device,
                                card,
                                note: Some(glass::NEXT_HINT),
                                crashed: None,
                                fault: None,
                                helo: helo.as_ref(),
                                land: &Plain,
                                trip: helo.as_ref().map(|_| Trip::Free),
                                wait: (helo.is_some() && device == Device::Pad).then_some(Wait::Coming),
                                runway: Some(runway),
                                landed: Some((touchdown.landing(), touchdown)),
                                rotate: 70.0,
                                begin: Begin::Overhead,
                                veil: 0.0,
                                timing: None,
                                machine: "",
                                glass: Some(Glass { tall, edges }),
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
