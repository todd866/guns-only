//! What an instructor's ride puts on the screen: the one number that matters now, and afterwards the sheet, with
//! the way it went drawn from the side beside the way it was meant to go.

use crate::hud::{EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::figure::{self, Item, Mark, Point, Rule};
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
    if v.glass.is_some() && !what.is_empty() && !o.is_clear([x-260.*u,y-22.*u,x+260.*u,y+60.*u]) {
        crate::sheet::reading(o, [x, y+92.*u], u, &format!("{what}  {now}   ASKED FOR  {asked}"), false);
        return;
    }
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
        (Part::Before, Device::Remote) if !r.is_asked() => "THE MIDDLE FOR POWER",
        (Part::Before, Device::Touch) if !r.is_asked() => "HOLD + FOR POWER",
        (Part::Before, _) if !r.is_asked() => "HOLD W FOR POWER",
        (Part::Before | Part::In, Device::Pad) => "STICK BACK",
        (Part::Before | Part::In, Device::Remote) => "RING TOWARD YOU, AND HOLD",
        (Part::Before | Part::In, Device::Touch) => "THUMB DOWN, AND HOLD",
        (Part::Before | Part::In, _) => "HOLD THE DOWN ARROW",
        _ => "",
    };
    o.text(how, [x, y + 104.0 * u], Align::Middle, 22.0 * u, GREEN);
    o.shade_since(from, EDGE);
}

/// What the manual says and what was flown, as it is written on the sheet.
fn written(m: &Mark) -> [String; 2] {
    let (unit, of): (fn(f64) -> String, &str) = match m.item {
        Item::Entry | Item::Top | Item::Speed => (|v| format!("{v:.0}"), " KT"),
        Item::Pull | Item::Bottom => (|v| format!("{v:.1}"), " G"),
        Item::Wings => (|v| format!("{:.0}", v.abs()), " DEG"),
        Item::Room | Item::Height | Item::Floor => (|v| format!("{:.0}", (v / FT / 100.0).round() * 100.0), " FT"),
    };
    let rule = match m.rule {
        _ if m.item == Item::Wings => "LEVEL".into(),
        Rule::About(v) => unit(v) + of,
        Rule::Between(a, b) => format!("{} TO {}{of}", unit(a), unit(b)),
        Rule::AtLeast(v) => format!("{}{of} OR MORE", unit(v)),
        Rule::AsBegun => "AS BEGUN".into(),
    };
    let flown = match m.item {
        Item::Wings if m.flown.abs() < 0.5 => "LEVEL".into(),
        Item::Wings => format!("{}{of} {}", unit(m.flown), if m.flown > 0.0 { "RIGHT" } else { "LEFT" }),
        Item::Height if m.flown.abs() < 50.0 * FT => "AS BEGUN".into(),
        Item::Height => format!("{}{of} {}", unit(m.flown.abs()), if m.flown > 0.0 { "HIGH" } else { "LOW" }),
        _ => unit(m.flown) + of,
    };
    [rule, flown]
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

fn table(o: &mut Overlay, v: &View, r: &Ride, at: [f32; 4], solid: f32) {
    let rows: Vec<Row> = r.marks.iter().map(|m| (written(m), m)).map(|([book, flown], m)| Row { name: m.item.name(), book, flown, broken: m.is_broken() }).collect();
    paper(o, v.run.mission.title, &rows, r.remark.map(|l| l.text), r.figure.source, at, solid);
}

pub(super) struct Row {
    pub name: &'static str,
    pub book: String,
    pub flown: String,
    /// The book sets a limit here, and it was broken.
    pub broken: bool,
}

/// A sheet of paper: what the rule is, what was flown, and nobody's opinion of it.
pub(super) fn paper(o: &mut Overlay, title: &str, rows: &[Row], remark: Option<&str>, source: &str, [left, top, right, foot]: [f32; 4], solid: f32) {
    const RED: Ink = [0.60, 0.05, 0.03, 1.0];
    let (wide, high) = (right - left, foot - top);
    // Everything on it is drawn to the size of the paper.
    let u = (wide / 900.0).min(high / 880.0);
    let ink = |c: Ink| faded(c, solid);
    o.panel([left, top], [wide, high], 4.0, ink(PAPER));
    let edge = 34.0 * u;
    let (l, rr) = (left + edge, right - edge);
    let line = |o: &mut Overlay, y: f32, thick: f32| o.line([l, y], [rr, y], thick, ink(INK));
    let mut y = top + 58.0 * u;
    o.text(title, [l, y], Align::Left, 30.0 * u, ink(INK));
    y += 24.0 * u;
    line(o, y, 3.0 * u);
    let across = rr - l;
    let rule = l + across * 0.70;
    y += 32.0 * u;
    o.text("THE BOOK", [rule, y], Align::Right, 16.0 * u, ink(INK));
    o.text("YOU", [rr, y], Align::Right, 16.0 * u, ink(INK));
    let step = (((foot - y) - 210.0 * u) / rows.len().max(1) as f32).min(68.0 * u);
    for r in rows {
        y += step;
        o.text(r.name, [l, y], Align::Left, 20.0 * u, ink(INK));
        o.text(&r.book, [rule, y], Align::Right, 19.0 * u, ink(faded(INK, 0.7)));
        let wide = Overlay::text_width(&r.flown, 20.0 * u);
        o.text(&r.flown, [rr, y], Align::Right, 20.0 * u, ink(if r.broken { RED } else { INK }));
        if r.broken {
            o.line([rr - wide, y + 7.0 * u], [rr, y + 7.0 * u], 3.0 * u, ink(RED));
        }
        line(o, y + step * 0.32, 1.0 * u);
    }
    if let Some(said) = remark {
        let size = 24.0 * u;
        for (i, words) in wrapped(said, size, across).iter().take(2).enumerate() {
            o.text(words, [l, y + 62.0 * u + i as f32 * size * 1.55], Align::Left, size, ink([0.02, 0.05, 0.30, 1.0]));
        }
    }
    let small = 13.0 * u;
    let lines = wrapped(source, small, across);
    for (i, words) in lines.iter().enumerate() {
        o.text(words, [l, foot - 22.0 * u - (lines.len() - 1 - i) as f32 * small * 1.5], Align::Left, small, ink(faded(INK, 0.7)));
    }
}

/// Both of them from the side, to one scale: the way it should go thin, and what was flown thick.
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
    for (n, (words, ink, thick)) in [("YOUR INSTRUCTOR", DOT, 3.0), ("YOU, WITH KNOTS", WHITE, 6.0)].into_iter().enumerate() {
        let y = foot - 72.0 * u + n as f32 * 34.0 * u;
        o.line([left + 40.0 * u, y - 7.0 * u], [left + 92.0 * u, y - 7.0 * u], thick * u, faded(ink, solid));
        o.text(words, [left + 110.0 * u, y], Align::Left, 17.0 * u, faded(ink, solid));
    }
    o.shade_since(from, faded(EDGE, solid));
}
