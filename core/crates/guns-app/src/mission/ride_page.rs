//! What an instructor's ride puts on the screen: the one number that matters now, and afterwards the sheet, with
//! the way it went drawn from the side beside the way it was meant to go.

use crate::hud::{EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::figure::{self, Grade, Item, Mark, Point};
use crate::mission::page::{DOT, INK, PAPER, View, faded, row, wrapped};
use crate::mission::ride::{Part, Ride};
use guns_core::Device;
use guns_core::units::{FT, KT};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

pub(super) fn flying(o: &mut Overlay, v: &View, r: &Ride) {
    let f = &r.figure;
    let from = o.mark();
    let u = v.glass.as_ref().map_or(1.0, |g| g.unit() / 1.9);
    // To either side of the heading, and on a phone under whatever is being said.
    let (x, y) = (o.width * 0.5, if v.glass.is_some() { HEIGHT * 0.27 } else { 120.0 });
    let aside = if v.glass.is_some() { 130.0 * u } else { 340.0 };
    let (what, now, asked, close) = match r.part {
        Part::Before => ("SPEED", format!("{:.0}", v.jet.cas / KT), format!("{:.0}", f.knots), (v.jet.cas / KT - f.knots).abs() < 12.0),
        Part::In if r.is_coming_down() => {
            let feet = |m: f64| format!("{:.0}", (m / FT / 10.0).round() * 10.0);
            ("FEET", feet(v.jet.pos.y), feet(r.height()), (v.jet.pos.y - r.height()).abs() < 100.0)
        }
        // As much as there is to have at this speed: over the top the wing gives less than the figure asks for below.
        Part::In => {
            let asked = figure::pull(f, v.jet.cas / KT, v.jet.vel, r.flown.turned, v.jet.pos.y - r.height());
            ("G", format!("{:.1}", v.jet.g), format!("{asked:.1}"), (v.jet.g - asked).abs() < 0.6)
        }
        Part::Hers | Part::After => ("", String::new(), String::new(), false),
    };
    if !what.is_empty() {
        o.text(what, [x - aside, y], Align::Middle, 17.0 * u, QUIET);
        o.text(&now, [x - aside, y + 52.0 * u], Align::Middle, 44.0 * u, if close { GREEN } else { WHITE });
        o.text("ASKED FOR", [x + aside, y], Align::Middle, 17.0 * u, QUIET);
        o.text(&asked, [x + aside, y + 52.0 * u], Align::Middle, 44.0 * u, DOT);
    }
    // How to do it, until it has been done once.
    let how = match (r.part, v.device) {
        _ if r.go > 0 || r.is_coming_down() => "",
        (Part::Before, Device::Pad) if !r.is_asked() => "HOLD RT FOR POWER",
        (Part::Before, Device::Remote) if !r.is_asked() => "HOLD THE TOP FOR POWER",
        (Part::Before, Device::Touch) if !r.is_asked() => "HOLD + FOR POWER",
        (Part::Before, _) if !r.is_asked() => "HOLD W FOR POWER",
        (Part::Before | Part::In, Device::Pad) => "STICK BACK",
        (Part::Before | Part::In, Device::Touch | Device::Remote) => "THUMB DOWN, AND HOLD",
        (Part::Before | Part::In, _) => "HOLD THE DOWN ARROW",
        _ => "",
    };
    o.text(how, [x, y + 104.0 * u], Align::Middle, 22.0 * u, GREEN);
    o.shade_since(from, EDGE);
}

fn ink(grade: Grade) -> Ink {
    match grade {
        Grade::Unsatisfactory => [0.60, 0.05, 0.03, 1.0],
        Grade::Fair => [0.42, 0.22, 0.01, 1.0],
        Grade::Good => INK,
        Grade::Excellent => [0.01, 0.22, 0.08, 1.0],
    }
}

/// What was asked for and what was flown, as it is written on the sheet.
fn written(m: &Mark) -> [String; 2] {
    let feet = |v: f64| format!("{:+.0} FT", (v / FT / 10.0).round() * 10.0);
    match m.item {
        Item::Entry | Item::Top | Item::Speed => [format!("{:.0} KT", m.asked), format!("{:.0} KT", m.flown)],
        Item::Pull => [format!("{:.1} G", m.asked), format!("{:.1} G", m.flown)],
        Item::Wings => ["LEVEL".into(), if m.flown.abs() < 1.0 { "LEVEL".into() } else { format!("{:.0} DEG {}", m.flown.abs(), if m.flown > 0.0 { "RIGHT" } else { "LEFT" }) }],
        Item::Height => ["AS BEGUN".into(), feet(m.flown)],
        Item::Heading => ["AS BEGUN".into(), format!("{:+.0} DEG", m.flown)],
    }
}

/// The sheet, and beside it or under it the way it went.
pub(super) fn sheet(o: &mut Overlay, v: &View, r: &Ride) {
    let solid = (v.run.age as f32 / 0.5).clamp(0.0, 1.0);
    let tall = o.width < HEIGHT;
    let [left, top, right, foot] = v.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT - 110.0], |g| {
        let [l, t, r, b] = g.clear(o.width);
        [l, t, r, b - 56.0 * g.unit()]
    });
    let gap = 28.0;
    let (sheet, side) = if tall {
        let middle = top + (foot - top) * 0.60;
        ([left, top, right, middle], [left, middle + gap, right, foot])
    } else {
        let middle = left + (right - left) * 0.52;
        ([left, top, middle, foot], [middle + gap, top, right, foot])
    };
    table(o, v, r, sheet, solid);
    from_the_side(o, r, side, solid);
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}

fn table(o: &mut Overlay, v: &View, r: &Ride, [left, top, right, foot]: [f32; 4], solid: f32) {
    let (wide, high) = (right - left, foot - top);
    // Everything on it is drawn to the size of the paper.
    let u = (wide / 900.0).min(high / 880.0);
    let ink_ = |c: Ink| faded(c, solid);
    o.panel([left, top], [wide, high], 4.0, ink_(PAPER));
    let edge = 34.0 * u;
    let (l, rr) = (left + edge, right - edge);
    let line = |o: &mut Overlay, y: f32, thick: f32| o.line([l, y], [rr, y], thick, ink_(INK));
    let mut y = top + 58.0 * u;
    o.text("GRADE SHEET", [l, y], Align::Left, 30.0 * u, ink_(INK));
    o.text(v.run.mission.title, [rr, y], Align::Right, 30.0 * u, ink_(INK));
    y += 24.0 * u;
    line(o, y, 3.0 * u);
    // Asked, flown, and the four letters with a ring round one.
    let across = rr - l;
    let (asked, flown) = (l + across * 0.52, l + across * 0.77);
    let letter = |k: usize| l + across * (0.83 + 0.052 * k as f32);
    y += 32.0 * u;
    o.text("ASKED", [asked, y], Align::Right, 16.0 * u, ink_(INK));
    o.text("FLOWN", [flown, y], Align::Right, 16.0 * u, ink_(INK));
    let step = ((foot - y) - 250.0 * u) / (r.marks.len().max(1) + 1) as f32;
    let step = step.min(68.0 * u);
    for m in &r.marks {
        y += step;
        let [a, f] = written(m);
        o.text(m.item.name(), [l, y], Align::Left, 21.0 * u, ink_(INK));
        o.text(&a, [asked, y], Align::Right, 20.0 * u, ink_(faded(INK, 0.7)));
        o.text(&f, [flown, y], Align::Right, 20.0 * u, ink_(INK));
        letters(o, m.grade, letter, y, 20.0 * u, solid);
        line(o, y + step * 0.32, 1.0 * u);
    }
    let all = r.overall();
    y += step * 1.15;
    o.text("OVERALL", [l, y], Align::Left, 26.0 * u, ink_(INK));
    letters(o, all, letter, y, 24.0 * u, solid);
    y += step * 0.42;
    line(o, y, 3.0 * u);
    // The one thing.
    if let Some(said) = r.remark {
        let size = 25.0 * u;
        for (i, words) in wrapped(said.text, size, across).iter().take(3).enumerate() {
            o.text(words, [l, y + 48.0 * u + i as f32 * size * 1.55], Align::Left, size, ink_([0.02, 0.05, 0.30, 1.0]));
        }
    }
}

fn letters(o: &mut Overlay, grade: Grade, x: impl Fn(usize) -> f32, y: f32, size: f32, solid: f32) {
    for (k, g) in [Grade::Unsatisfactory, Grade::Fair, Grade::Good, Grade::Excellent].into_iter().enumerate() {
        let this = g == grade;
        o.text(g.letter(), [x(k), y], Align::Middle, size, faded(if this { ink(g) } else { INK }, solid * if this { 1.0 } else { 0.3 }));
        if this {
            o.ring([x(k), y - size * 0.5], size * 0.95, size * 0.12, faded(ink(g), solid));
        }
    }
}

/// Both of them from the side, to one scale: what was asked for thin, and what was flown thick.
fn from_the_side(o: &mut Overlay, r: &Ride, [left, top, right, foot]: [f32; 4], solid: f32) {
    let u = ((right - left) / 760.0).min((foot - top) / 880.0).max(0.45);
    o.panel([left, top], [right - left, foot - top], 4.0, [0.012, 0.022, 0.042, 0.86 * solid]);
    let all = || r.model.trace.iter().chain(&r.flown.trace);
    let low = all().fold([f32::MAX; 2], |m, p| [m[0].min(p.at[0]), m[1].min(p.at[1])]);
    let high = all().fold([f32::MIN; 2], |m, p| [m[0].max(p.at[0]), m[1].max(p.at[1])]);
    let room = [right - left - 150.0 * u, foot - top - 250.0 * u];
    let k = (room[0] / (high[0] - low[0]).max(1.0)).min(room[1] / (high[1] - low[1]).max(1.0));
    let middle = [(left + right) * 0.5, top + 100.0 * u + room[1] * 0.5];
    let at = |p: &Point| [middle[0] + (p.at[0] - (low[0] + high[0]) * 0.5) * k, middle[1] - (p.at[1] - (low[1] + high[1]) * 0.5) * k];
    let from = o.mark();
    for pair in r.model.trace.windows(2) {
        o.line(at(&pair[0]), at(&pair[1]), 3.0 * u, faded(DOT, 0.75 * solid));
    }
    // It draws itself.
    for pair in r.flown.trace.windows(2).take((r.flown.trace.len() as f32 * solid) as usize) {
        o.line(at(&pair[0]), at(&pair[1]), 6.0 * u, faded(WHITE, solid));
    }
    // How fast, four times on the way round.
    let many = r.flown.trace.len();
    for (n, share) in [0.0, 0.25, 0.5, 0.75].into_iter().enumerate() {
        let Some(p) = r.flown.trace.get((many as f32 * share) as usize) else { continue };
        let [x, y] = at(p);
        o.ring([x, y], 7.0 * u, 4.0 * u, faded(WHITE, solid));
        let (dx, dy, align) = [(0.0, 40.0, Align::Middle), (18.0, 8.0, Align::Left), (0.0, -22.0, Align::Middle), (-18.0, 8.0, Align::Right)][n];
        o.text(&format!("{:.0}", p.knots), [x + dx * u, y + dy * u], align, 19.0 * u, faded(WHITE, solid));
    }
    for (n, (words, ink, thick)) in [("ASKED FOR", DOT, 3.0), ("YOU, WITH KNOTS", WHITE, 6.0)].into_iter().enumerate() {
        let y = foot - 72.0 * u + n as f32 * 34.0 * u;
        o.line([left + 40.0 * u, y - 7.0 * u], [left + 92.0 * u, y - 7.0 * u], thick * u, faded(ink, solid));
        o.text(words, [left + 110.0 * u, y], Align::Left, 17.0 * u, faded(ink, solid));
    }
    o.shade_since(from, faded(EDGE, solid));
}
