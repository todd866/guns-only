//! What is written over the picture: what the instructor in the right seat says, the watch, the marks on the gravel, and the
//! sheet at the end. With a pad and with keys he only talks, and the flying is the player's own; with the remote's ring and a
//! thumb on glass he has some of it, and says which. The marks and the words are coaching: see COACHING in the settings.

use super::{Bush, LENGTH, LIFT_OFF, MPH, NEED, Stage};
use crate::back::page::fit;
use crate::glass::Glass;
use crate::hud::{AMBER, EDGE, GREEN, QUIET, WHITE};
use crate::land::Land;
use crate::sheet;
use crate::scene::page::faded;
use guns_core::units::to_ft;
use guns_core::{Device, V3};
use guns_flight::cub::Broken;
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

pub struct View<'a> {
    pub camera: &'a Camera,
    pub land: &'a dyn Land,
    pub glass: Option<Glass>,
    /// From the seat, where the dials are.
    pub inside: bool,
    /// The marks on the gravel and what the instructor says: off with the coaching.
    pub coach: bool,
}

fn scale(glass: Option<Glass>) -> f32 {
    glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75))
}

/// The two lines of a card: left, top, right and bottom.
pub fn choices(wide: f32, glass: Option<Glass>) -> [[f32; 4]; 2] {
    let k = scale(glass);
    let (half, tall) = ((330.0 * k).min(wide * 0.5 - 24.0), 62.0 * k);
    let foot = HEIGHT - glass.map_or(96.0, |g| (g.edges[3] + 16.0) * HEIGHT / g.tall.max(1.0));
    let row = |i: f32| [wide * 0.5 - half, foot - (2.0 - i) * (tall + 10.0), wide * 0.5 + half, foot - (2.0 - i) * (tall + 10.0) + tall];
    [row(0.0), row(1.0)]
}

pub fn draw(o: &mut Overlay, b: &Bush, v: &View) {
    let k = scale(v.glass);
    if let Some(g) = v.glass {
        let point = HEIGHT / g.tall.max(1.0);
        let from = o.mark();
        o.text("MENU", [(g.edges[0] + 20.0) * point, (g.edges[1] + 34.0) * point], Align::Left, 14.0 * point, WHITE);
        o.shade_since(from, EDGE);
    }
    match b.stage {
        Stage::Decide => return decide(o, b, v, k),
        Stage::Over => return sheet(o, b, v, k),
        _ => {}
    }
    let from = o.mark();
    if v.coach {
        marks(o, b, v);
    }
    let middle = o.width * 0.5;
    o.shade_since(from, EDGE);
    let (words, urgent) = if v.coach { advice(b, v.land) } else { (String::new(), false) };
    if b.stage <= Stage::Middle && (b.watch.is_some() || b.notes.length().is_some()) {
        clock(o, b, [middle,116.], k);
    } else if !words.is_empty() {
        sheet::reading(o, [middle,110.], k, "INSTRUCTOR", false);
    } else if b.age < 6. {
        let name = format!("{}  {}", b.bar().name.to_uppercase(), part(b.stage));
        sheet::reading(o, [middle,110.], fit(&name,26.*k,o.width-80.)/26., &name, false);
    }
    if let Some((on,word)) = words.split_once(": ") {
        if v.glass.is_some() {
            let touch = format!("{on} {word}");
            sheet::keys(o, middle, 235., o.width-40., k, &[("",&touch)]);
        } else {
            sheet::keys(o, middle, 235., o.width-40., k, &[(on,word)]);
        }
    } else if urgent || b.age < 6. {
        sheet::cue(o, &words, urgent, k);
    }
    if !v.inside || v.glass.is_some() {
        numbers(o, b, v, k);
    }
}

fn part(stage: Stage) -> &'static str {
    match stage {
        Stage::High => "1 OF 3: HIGH",
        Stage::Middle => "2 OF 3: THE OTHER WAY",
        Stage::Low => "3 OF 3: LOW, BESIDE IT",
        Stage::Wheel => "ONE WHEEL",
        Stage::Final | Stage::Down => "LANDING",
        Stage::Away => "LEAVING",
        Stage::Decide | Stage::Over => "",
    }
}

/// The watch, and what it comes to: at sixty a second is 88 feet.
fn clock(o: &mut Overlay, b: &Bush, at: [f32; 2], k: f32) {
    let done = b.notes.timed[usize::from(b.stage == Stage::Middle)];
    if let Some(t) = b.watch {
        sheet::reading(o, at, k, &format!("{t:.1}"), false);
    } else if let Some(long) = done {
        let words = format!("{:.1} S AT 88 FEET A SECOND: {:.0} FT", long / super::PASS, to_ft(long));
        sheet::reading(o, at, fit(&words,26.*k,o.width-80.)/26., &words, false);
    }
}

/// What the instructor in the right seat says. He says what is wanted and no more, and while he has something he says so.
fn advice(b: &Bush, land: &dyn Land) -> (String, bool) {
    let by = |pad: &'static str, remote: &'static str, touch: &'static str, keys: &'static str| match b.device {
        Device::Remote => remote,
        Device::Touch => touch,
        Device::Keyboard => keys,
        _ => pad,
    };
    // Whether a thumb points and the guide flies it, or it is flown by hand.
    let pointed = matches!(b.device, Device::Remote | Device::Touch);
    let press = by("Ⓐ", "MIDDLE", "TAP", "SPACE");
    let power = by("RIGHT STICK UP", "MIDDLE", "HOLD +", "HOLD W");
    let stop = by("BOTH TRIGGERS: STOP", "PLAY / PAUSE: STOP", "-: STOP", "S: STOP");
    let brake = by("BOTH TRIGGERS", "PLAY / PAUSE", "-", "S");
    let [past, right] = b.place();
    let long = b.bar().length;
    if b.fallen.is_some() {
        let why = match b.cub.broken {
            Some(Broken::Nose) => "ON ITS NOSE",
            Some(Broken::Legs) => "THE LEGS GAVE WAY",
            Some(Broken::Water) => "IN THE RIVER",
            _ => "A WING TOUCHED",
        };
        // From wherever it was last whole: the top of this pass, the top of the approach, or the gravel it stood on.
        let again = match b.stage {
            Stage::Final | Stage::Down => "ANOTHER APPROACH",
            Stage::Away => "FROM THE GRAVEL AGAIN",
            _ => "ANOTHER PASS",
        };
        return (format!("{why}. {again}"), true);
    }
    let up = b.wheels_up(land);
    let speed = b.cub.vel.flat().length();
    let words = match b.stage {
        Stage::High | Stage::Middle => match (b.watch, b.notes.timed[usize::from(b.stage == Stage::Middle)]) {
            (None, None) if past < -60.0 => {
                format!("{press}: AT EACH END")
            }
            (None, None) if past < long * 0.4 => format!("{press}: NEAR END"),
            (Some(_), _) => format!("{press}: FAR END"),
            _ => String::new(),
        },
        Stage::Low if b.notes.soft.is_some() => "SOFT FROM THERE. NOTED".into(),
        Stage::Low => format!("{press}: MARK THE SOFT GROUND"),
        Stage::Wheel if b.cub.wheels[..2].iter().any(|w| w.load > 0.0) => {
            let soft = guns_render::guns_world::bars::footing(land.map(), [b.cub.pos.x, b.cub.pos.z]).is_some_and(|f| f.soft > 0.4);
            if soft { "IT DRAGS. SOFT".into() } else { "IT RUMBLES. FIRM".into() }
        }
        Stage::Wheel if past > long - 70.0 => format!("{power}: AWAY AGAIN"),
        Stage::Wheel if b.notes.rolled >= super::ROLLED => "ENOUGH. LIFT IT OFF".into(),
        // Up, and the guide lets a wheel down.
        Stage::Wheel if pointed => by("", "RING AWAY, AND I'LL LET ONE WHEEL DOWN", "SLIDE UP AND I'LL LET ONE WHEEL DOWN", "").into(),
        Stage::Wheel => by("STICK FORWARD, GENTLY: ONE WHEEL ON", "", "", "UP ARROW, GENTLY: ONE WHEEL ON").into(),
        Stage::Final if b.missed() => return (format!("{power}: GO AROUND"), true),
        Stage::Final if past > -140.0 && right.abs() > 9.0 && up > 1.0 => return ("OFF THE LINE".into(), true),
        Stage::Final if past > -60.0 && pointed => by("", "RING AWAY PUTS IT DOWN", "UP PUTS IT DOWN", "").into(),
        Stage::Final if past > -60.0 => "LET IT DOWN NOW, GENTLY".into(),
        Stage::Final if pointed => "KEEP THE WINGS LEVEL".into(),
        Stage::Final => "BOTH WHEELS BETWEEN THE LINES".into(),
        Stage::Down if speed > 11.0 => format!("{brake}: BRAKE NOW OR NOT AT ALL"),
        Stage::Down if b.notes.stood => format!("{power}: A LITTLE, AND TURN"),
        Stage::Down if past < NEED && !b.notes.stood =>
            format!("ROLL ON. {} BEHIND. NEED {}", feet(past.max(0.0)), feet(NEED)),
        Stage::Down if pointed => "I'LL BRING IT ROUND. NO BRAKES NOW".into(),
        Stage::Down => "NO BRAKES NOW. TURN ROUND WHILE IT ROLLS".into(),
        Stage::Away if b.cub.throttle < 0.5 && pointed => format!("{power}: AND OFF"),
        Stage::Away if b.cub.throttle < 0.5 => {
            by("RIGHT STICK UP: AND OFF", "", "", "HOLD W: AND OFF").into()
        }
        Stage::Away if b.cub.on_ground() && b.notes.half.is_some_and(|h| h < 0.7) => {
            return (stop.to_string(), true);
        }
        _ => String::new(),
    };
    (words, false)
}

/// Lines across the gravel: where to put it down, and half way when it leaves.
fn marks(o: &mut Overlay, b: &Bush, v: &View) {
    let wide = o.width;
    let shows = |p: V3| {
        let (x, y) = v.camera.project(f64::from(wide / HEIGHT), p)?;
        Some([(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT])
    };
    let across = |o: &mut Overlay, along: f64, ink: Ink, width: f32| {
        let half = 0.5 * b.bar().width;
        let at = |right: f64| shows(b.on_it(along, right, v.land) + V3::UP * 0.05);
        // In short pieces, so that what is behind the eye only leaves out its own.
        for i in 0..8 {
            let ends = [i, i + 1].map(|n| at(half * (f64::from(n) / 4.0 - 1.0)));
            if let [Some(p), Some(q)] = ends {
                o.line(p, q, width, ink);
            }
        }
    };
    let long = b.bar().length;
    if b.stage <= Stage::Final {
        // Where it is, for somebody who has never seen one: its ends and its sides.
        if b.stage <= Stage::Low {
            across(o, 0.0, WHITE, 4.0);
        }
        across(o, long, WHITE, 4.0);
        let half = 0.5 * b.bar().width;
        for side in [-half, half] {
            for i in 0..26 {
                let ends = [f64::from(i), f64::from(i) + 0.45].map(|n| shows(b.on_it(long * n / 26.0, side, v.land) + V3::UP * 0.05));
                if let [Some(p), Some(q)] = ends {
                    o.line(p, q, 2.0, faded(WHITE, 0.55));
                }
            }
        }
    }
    match b.stage {
        Stage::Final => {
            let ink = if b.missed() { AMBER } else { GREEN };
            across(o, 0.0, faded(ink, 0.8), 3.0);
            across(o, 2.0 * LENGTH, faded(ink, 0.8), 3.0);
            across(o, LENGTH, ink, 5.0);
        }
        Stage::Away => across(o, b.bar().length - b.half_way(), GREEN, 4.0),
        Stage::Low | Stage::Wheel => {
            if let Some(soft) = b.notes.soft {
                across(o, soft, AMBER, 5.0);
            }
        }
        _ => {}
    }
}

fn numbers(o: &mut Overlay, b: &Bush, v: &View, k: f32) {
    let y = HEIGHT - v.glass.map_or(60.0, |g| (g.edges[3] + 78.0) * HEIGHT / g.tall.max(1.0));
    let feet = to_ft(b.wheels_up(v.land).max(0.0));
    let at = o.width * 0.5;
    for (side, number, unit) in [(-1.0, format!("{:.0}", b.cub.tas() / MPH), "MPH"), (1.0, format!("{feet:.0}"), "FT")] {
        o.text(&number, [at + side * 110.0 * k, y], Align::Middle, 40.0 * k, WHITE);
        o.text(unit, [at + side * 110.0 * k, y + 26.0 * k], Align::Middle, 17.0 * k, QUIET);
    }
}

fn card(o: &mut Overlay, b: &Bush, v: &View, k: f32, title: &str, rows: &[(String, Ink)], lines: [&str; 2]) {
    let areas = choices(o.width, v.glass);
    let (half, step) = ((470.0 * k).min(o.width * 0.5 - 20.0), 38.0 * k);
    let foot = areas[0][1] - 24.0 * k;
    let tall = 78.*k + rows.len().min(4) as f32 * step;
    let (left,top) = (o.width*0.5-half,foot-tall);
    sheet::card(o, [left,top], [2.*half,areas[1][3]-top+10.]);
    o.text(title, [o.width*0.5,top+44.*k], Align::Middle, fit(title,30.*k,2.*half-40.), WHITE);
    let mut ranked = rows.iter().collect::<Vec<_>>();
    ranked.sort_by_key(|(_,ink)| *ink != AMBER);
    for (i,(words,ink)) in ranked.into_iter().take(4).enumerate() {
        sheet::fact(o, [left+18.*k,top+80.*k+i as f32*step,2.*half-36.*k], k, words, *ink != AMBER);
    }
    for (i,(area,words)) in areas.into_iter().zip(lines).enumerate() {
        if v.glass.is_some() { sheet::touch(o,area); }
        let ink = sheet::row(o,area,i == b.lit && b.device != Device::Touch);
        let size = fit(words,27.*k,area[2]-area[0]-24.);
        o.text(words, [o.width*0.5,sheet::middle(area,size)], Align::Middle, size, ink);
    }
}

fn feet(metres: f64) -> String {
    format!("{:.0} FT", to_ft(metres))
}

fn decide(o: &mut Overlay, b: &Bush, v: &View, k: f32) {
    let n = &b.notes;
    let length = n.length().map_or(("YOU DID NOT TIME IT".to_string(), AMBER), |l| (format!("BY YOUR WATCH IT IS {}", feet(l)), WHITE));
    let soft = match (n.soft, n.dragged) {
        (Some(at), _) => (format!("YOU MARKED IT SOFT AFTER {}", feet(at)), WHITE),
        (None, true) => say("THE WHEEL FOUND IT SOFT", AMBER),
        _ => say("YOU MARKED NOTHING SOFT", WHITE),
    };
    let wheel = if n.rolled >= super::ROLLED { (format!("ONE WHEEL ROLLED {}", feet(n.rolled)), WHITE) } else { say("NO WHEEL HAS BEEN ON IT", AMBER) };
    let need = (format!("TO LEAVE WITH HALF TO SPARE: {}", feet(NEED)), QUIET);
    card(o, b, v, k, "IS IT GOOD ENOUGH?", &[length, soft, wheel, need], ["LAND ON IT", "LEAVE IT"]);
}

fn say(words: &str, ink: Ink) -> (String, Ink) {
    (words.to_string(), ink)
}

fn sheet(o: &mut Overlay, b: &Bush, v: &View, k: f32) {
    let rows = rows(b);
    card(o, b, v, k, b.bar().name.to_uppercase().as_str(), &rows, ["THE NEXT BAR", "THIS ONE AGAIN"]);
}

/// What the tape and the tyre marks say.
pub fn rows(b: &Bush) -> Vec<(String, Ink)> {
    let n = &b.notes;
    let good = |is: bool| if is { WHITE } else { AMBER };
    let mut rows = Vec::new();
    let long = b.bar().length;
    rows.push(match n.length() {
        Some(l) => (format!("TAPE: {}. WATCH: {}", feet(long), feet(l)), good((l / long - 1.0).abs() < 0.12)),
        None => (format!("LENGTH: {} BY THE TAPE. NOT TIMED", feet(long)), AMBER),
    });
    if b.bar().soft_after < 1.0 {
        rows.push(match n.soft {
            Some(at) => (format!("SOFT FROM {}. YOU SAID {}", feet(b.firm()), feet(at)), good((at - b.firm()).abs() < 25.0)),
            None => (format!("SOFT FROM {}. NOT MARKED", feet(b.firm())), AMBER),
        });
    } else if n.soft.is_some() {
        rows.push(("IT WAS FIRM ALL THE WAY".into(), QUIET));
    }
    if n.left {
        let enough = b.firm() >= NEED;
        rows.push((if enough { format!("LEFT IT. THERE WAS ENOUGH FIRM GRAVEL: {}", feet(b.firm())) } else { "LEFT IT. IT WAS TOO SHORT".into() }, WHITE));
        return rows;
    }
    if let Some(spot) = n.spot {
        let near = spot.abs() <= LENGTH;
        let side = if spot < 0.0 { "SHORT OF" } else { "PAST" };
        rows.push((format!("TOUCHED {} {side} THE MARK{}", feet(spot.abs()), if near { "" } else if spot > 0.0 { ": GO AROUND" } else { ": TOO SHORT" }), good(near)));
    }
    if n.around > 0 {
        rows.push((format!("WENT AROUND: {}", n.around), WHITE));
    }
    if let Some(room) = n.room {
        rows.push((if room > 0.0 { format!("{} LEFT WHERE IT TURNED", feet(room)) } else { format!("{} PAST THE END", feet(-room)) }, good(room > 0.0)));
    }
    rows.push(match (n.stood, n.late_brakes) {
        (true, _) => say("STOPPED BEFORE IT TURNED: STONES IN THE PROPELLER", AMBER),
        (_, true) => say("BRAKES IN THE LAST FEW YARDS", AMBER),
        _ => say("NO BRAKES AT THE END, TURNED WHILE IT ROLLED", WHITE),
    });
    if let Some(run) = n.run {
        let half = n.half.unwrap_or(1.0);
        rows.push((format!("OFF AGAIN IN {}. HALF WAY: {:.0} PERCENT OF {:.0} MPH", feet(run), 100.0 * half.min(1.5), LIFT_OFF / MPH), good(half >= 0.7)));
    }
    if n.broken > 0 {
        rows.push((format!("BROKE IT: {}", n.broken), AMBER));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::FT;

    #[test]
    fn a_second_is_eighty_eight_feet() {
        assert!((super::super::PASS / FT - 88.0).abs() < 0.01);
    }

    #[test]
    fn the_two_lines_stay_on_the_glass() {
        for (wide, glass) in [(1_920.0, None), (498.0, Some(Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] })), (2_337.0, Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }))] {
            let [a, b] = choices(wide, glass);
            assert!(a[0] > 0.0 && a[2] < wide && b[3] < HEIGHT && a[3] < b[1], "{a:?} {b:?}");
        }
    }
}
