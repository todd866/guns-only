//! What laps of the runway put on the screen: the one number that matters on this part of the lap, the way round from
//! above with the last one under it, and what the last lap came to while there is nothing to do but gather speed.
//! At the end all the laps, side by side with the book.

use crate::circuit::{PULL_UP, SLOWEST};
use crate::hud::{AMBER, BACKING, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::closed::{BANK, Closed, GAP, LAPS, Lap, ROLLED_OUT, TOUCH, miles};
use crate::mission::page::{DOT, INK, PAPER, View, faded, phone_row, row};
use guns_core::frame::Leg;
use guns_core::units::{FT, KT, NM, to_deg};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// How long the last lap stays up after the wheels touch, seconds.
const SHOWN: f64 = 9.0;

pub(super) fn flying(o: &mut Overlay, v: &View, c: &Closed) {
    let from = o.mark();
    let u = v.glass.as_ref().map_or(1.0, |g| g.unit() / 1.9);
    let (x, y) = (o.width * 0.5, if v.glass.is_some() { HEIGHT * 0.36 } else { 120.0 });
    let aside = if v.glass.is_some() { 130.0 * u } else { 340.0 };
    let knots = v.jet.cas / KT;
    // The last lap is read first, and there is nothing to do meanwhile but gather speed.
    let reads = c.laps.last().filter(|_| c.now.took < SHOWN && matches!(c.leg, Leg::Roll | Leg::Rotate | Leg::RollOut | Leg::LineUp | Leg::Away));
    let (what, now, book, well) = match c.leg {
        _ if reads.is_some() => ("", String::new(), String::new(), false),
        Leg::Away => ("KNOTS", format!("{knots:.0}"), format!("{:.0} TO PULL", PULL_UP / KT), v.jet.cas >= PULL_UP),
        Leg::Break if v.jet.cas < SLOWEST => ("KNOTS", format!("{knots:.0}"), format!("{:.0} OR MORE", SLOWEST / KT), false),
        Leg::Break => {
            let out = (c.coming / NM).min(3.0);
            ("MILES, IF HELD", format!("{out:.1}"), format!("{} TO {}", GAP[0], GAP[1]), inside(out, GAP, 0.05))
        }
        Leg::Downwind => {
            let out = c.at[1] / NM;
            ("MILES OUT", format!("{out:.1}"), format!("{} TO {}", GAP[0], GAP[1]), inside(out, GAP, 0.05))
        }
        Leg::Base => {
            let bank = to_deg(v.jet.att.heading_pitch_bank().2).abs();
            ("BANK", format!("{bank:.0}"), format!("{BANK:.0} AT MOST"), bank < BANK + 0.5)
        }
        _ => ("", String::new(), String::new(), false),
    };
    // While looking across the circuit, read bank and spacing beside the plan view.
    // Keep the middle clear for the runway and the radio exchange.
    let beside = v.dials && o.width > HEIGHT && matches!(c.leg, Leg::Base | Leg::Downwind | Leg::Break);
    if !beside && !what.is_empty() {
        for (i, (over, words, ink)) in [(what, &now, if well { GREEN } else { WHITE }), ("THE BOOK", &book, DOT)].into_iter().enumerate() {
            let x = x + if i == 0 { -aside } else { aside };
            o.panel([x - 126.0 * u, y - 32.0 * u], [252.0 * u, 94.0 * u], 10.0 * u, BACKING);
            o.text(over, [x, y], Align::Middle, 17.0 * u, QUIET);
            let size = (44.0 * u).min(224.0 * u / Overlay::text_width(words, 1.0));
            o.text(words, [x, y + 50.0 * u], Align::Middle, size, ink);
        }
    }
    let below = y + if v.glass.is_some() { 104.0 } else { 122.0 } * u;
    if c.hurried {
        let words = format!("{} TIMES FASTER THAN LIFE  >>", c.hurry());
        line(o, &words, [x, below], 22.0 * u, DOT);
    } else if !c.is_due() && v.run.speech.showing().is_none()
        && let Some((words, urgent)) = c.advice(v.jet, v.device, v.helped)
    {
        crate::sheet::cue(o, &words, urgent, u.max(1.));
    }
    if c.is_due() {
        let how = match v.device {
            guns_core::Device::Pad => "Ⓐ",
            guns_core::Device::Remote => "MIDDLE",
            guns_core::Device::Touch => "",
            _ => "SPACE",
        };
        // Keep the call in the lower touch zone and above the padlock strip.
        let at = HEIGHT * 0.64;
        crate::sheet::keys(o,x,at,o.width-40.,u.max(1.),&[(how,"GEAR DOWN")]);
    }
    let [left, top, right, bottom] = v.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT], |g| g.clear(o.width));
    let size = if v.glass.is_some() { [150.0 * u, 210.0 * u] } else { [230.0, 320.0] };
    let right = v.glass.map_or(right, |g| g.combat_sides(o.width).1);
    let mut at = [right - size[0] - 14.0, if v.glass.is_some() { top + 150.0 * u } else { 190.0 }];
    if v.dials && v.glass.is_some() {
        // Two lines from the tower and the speaker name can extend over the top right.
        let lowest = bottom - size[1] - 113.0*u - 14.0;
        at[1] = (HEIGHT*0.38).min(lowest).max(top+14.0);
    }
    if o.width > HEIGHT {
        let coaching = beside && !what.is_empty();
        let footer = if coaching { 113.0 } else { 34.0 };
        o.panel([at[0] - 14.0, at[1] - 14.0], [size[0] + 28.0, size[1] + 28.0 + footer * u], 12.0, BACKING);
        from_above(o, c.laps.last().into_iter().chain([&c.now]), at, size, 1.0);
        let words = if c.is_last() { "FULL STOP".into() } else { format!("LAP {} OF {LAPS}", c.laps.len() + 1) };
        o.text(&words, [at[0] + size[0] * 0.5, at[1] + size[1] + 32.0 * u], Align::Middle, 17.0 * u, WHITE);
        if coaching {
            let middle = at[0]+size[0]*0.5;
            let label = match c.leg {
                Leg::Downwind => format!("{now} NM"),
                Leg::Break if v.jet.cas >= SLOWEST => format!("EST {now} NM"),
                _ => format!("{what} {now}"),
            };
            let limit = if c.leg == Leg::Base { format!("MAX {BANK:.0}") } else { book };
            for (text,dy,ink) in [(&label,72.,if well { GREEN } else { AMBER }),(&limit,102.,WHITE)] {
                let height = (22.0*u).min(size[0]/Overlay::text_width(text,1.0));
                o.text(text,[middle,at[1]+size[1]+dy*u],Align::Middle,height,ink);
            }
        }
    }
    if let Some(lap) = reads {
        let solid = (c.now.took / 0.3).min((SHOWN - c.now.took) / 0.5).clamp(0.0, 1.0) as f32;
        last(o, lap, [left, if v.glass.is_some() { top + 150.0 * u } else { 200.0 }], u, solid);
    }
    o.shade_since(from, EDGE);
}

fn inside(x: f64, [a, b]: [f64; 2], room: f64) -> bool {
    (a - room..b + room).contains(&x)
}

fn line(o: &mut Overlay, words: &str, [x, y]: [f32; 2], size: f32, ink: Ink) {
    let size = size.min((o.width - 80.0) / Overlay::text_width(words, 1.0));
    let half = Overlay::text_width(words, size) * 0.5 + 0.9 * size;
    o.panel([x - half, y - 1.55 * size], [2.0 * half, 2.2 * size], 10.0, BACKING);
    o.text(words, [x, y], Align::Middle, size, ink);
}

/// One thing in the book, what it says, and what each lap had: `None` where there was nothing to see.
struct Item {
    name: &'static str,
    book: String,
    of: fn(&Lap) -> Option<(String, bool)>,
}

fn items() -> [Item; 7] {
    [
        Item { name: "PULLED UP AT", book: format!("{:.0} KT OR MORE", PULL_UP / KT), of: |l| l.pull.map(|v| (format!("{:.0}", v / KT), v < PULL_UP - 0.5 * KT)) },
        Item { name: "SLOWEST GOING ROUND", book: format!("{:.0} KT OR MORE", SLOWEST / KT), of: |l| l.slowest.map(|v| (format!("{:.0}", v / KT), v < SLOWEST - 0.5 * KT)) },
        Item { name: "MILES OUT", book: format!("{} TO {}", GAP[0], GAP[1]), of: |l| l.gap.map(|v| (miles(v), false)) },
        Item { name: "WHEELS, THEN TURN", book: "DOWN".into(), of: |l| l.wheels.map(|d| (if d { "DOWN" } else { "UP" }.into(), !d)) },
        Item { name: "BANK IN THE LAST TURN", book: format!("{BANK:.0} DEG AT MOST"), of: |l| l.bank.map(|b| (format!("{b:.0}"), l.is_too_steep() && !l.around)) },
        Item { name: "WINGS LEVEL AT", book: format!("{} TO {} NM", ROLLED_OUT[0], ROLLED_OUT[1]), of: |l| l.out.map(|(m, _)| (miles(m), false)) },
        Item {
            name: "TOUCHED DOWN AT",
            book: format!("{:.0} TO {:.0} FT", TOUCH[0], TOUCH[1]),
            of: |l| if l.around { Some(("AROUND".into(), false)) } else { l.touch.map(|m| (format!("{:.0}", (m / FT / 10.0).round() * 10.0), false)) },
        },
    ]
}

/// What the last lap came to, for as long as it takes to read.
fn last(o: &mut Overlay, lap: &Lap, [left, top]: [f32; 2], u: f32, solid: f32) {
    let rows: Vec<_> = items().into_iter().filter(|i| i.name != "WHEELS, THEN TURN").filter_map(|i| Some(((i.of)(lap)?, i))).collect();
    let step = 34.0 * u;
    o.panel([left - 12.0, top - 34.0 * u], [590.0 * u, 34.0 * u + rows.len() as f32 * step], 10.0, faded(CARD, solid));
    for (n, ((words, broken), item)) in rows.iter().enumerate() {
        let y = top + n as f32 * step;
        o.text(item.name, [left, y], Align::Left, 14.0 * u, faded(QUIET, solid));
        o.text(words, [left + 366.0 * u, y], Align::Right, 21.0 * u, faded(if *broken { AMBER } else { WHITE }, solid));
        o.text(&item.book, [left + 384.0 * u, y], Align::Left, 12.0 * u, faded(DOT, solid));
    }
}

/// The runway and the way round it from above, with the runway up the picture, the older laps thin.
fn from_above<'a>(o: &mut Overlay, laps: impl Iterator<Item = &'a Lap>, [left, top]: [f32; 2], [wide, high]: [f32; 2], solid: f32) {
    let laps: Vec<&Lap> = laps.collect();
    // Under four miles by a mile and a half, and more when somebody goes further.
    let mut reach = [-3_300.0f32, 3_600.0, 0.0, 2_700.0];
    for p in laps.iter().flat_map(|l| &l.way) {
        reach = [reach[0].min(p[0]), reach[1].max(p[0]), reach[2].min(p[1]), reach[3].max(p[1])];
    }
    let k = (high / (reach[1] - reach[0])).min(wide / (reach[3] - reach[2]));
    // He turns left, so out to the side is to the left.
    let at = |p: [f32; 2]| [left + wide - (p[1] - reach[2]) * k - (wide - (reach[3] - reach[2]) * k) * 0.5, top + high - (p[0] - reach[0]) * k];
    let way = |o: &mut Overlay, way: &[[f32; 2]], thick: f32, ink: Ink| {
        for p in way.windows(2) {
            o.line(at(p[0]), at(p[1]), thick, ink);
        }
    };
    // The gap the book asks for.
    let gap = GAP.map(|m| (m * NM) as f32);
    for g in gap {
        for i in 0..8 {
            let along = -1_500.0 + i as f32 * 560.0;
            o.line(at([along, g]), at([along + 280.0, g]), 1.6, faded(GREEN, 0.55 * solid));
        }
    }
    o.line(at([0.0, 0.0]), at([2_800.0, 0.0]), 7.0, faded(QUIET, solid));
    let many = laps.len();
    for (i, lap) in laps.iter().enumerate() {
        let newest = i + 1 == many;
        way(o, &lap.way, if newest { 4.0 } else { 2.0 }, faded(if newest { WHITE } else { DOT }, if newest { solid } else { 0.6 * solid }));
    }
    if let Some(p) = laps.last().and_then(|l| l.way.last()) {
        o.ring(at(*p), 6.0, 4.0, faded(WHITE, solid));
    }
}

pub(super) fn sheet(o: &mut Overlay, v: &View, c: &Closed) {
    const RED: Ink = [0.60, 0.05, 0.03, 1.0];
    let solid = (v.run.age as f32 / 0.5).clamp(0.0, 1.0);
    let tall = o.width < HEIGHT;
    let [left, top, right, foot] = v.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT - 110.0], |g| {
        let [l, t, r, b] = g.clear(o.width);
        [l, t, r, b - 56.0 * g.unit()]
    });
    let gap = 28.0;
    let (paper, side) = if tall {
        let middle = top + (foot - top) * 0.60;
        ([left, top, right, middle], [left, middle + gap, right, foot])
    } else {
        let middle = left + (right - left) * 0.64;
        ([left, top, middle, foot], [middle + gap, top, right, foot])
    };
    let [l, t, r, b] = paper;
    let u = ((r - l) / 1_050.0).min((b - t) / 880.0);
    let ink = |c: Ink| faded(c, solid);
    o.panel([l, t], [r - l, b - t], 4.0, ink(PAPER));
    let (l, r) = (l + 34.0 * u, r - 34.0 * u);
    let rule = |o: &mut Overlay, y: f32, thick: f32| o.line([l, y], [r, y], thick, ink(INK));
    let laps = &c.laps[c.laps.len().saturating_sub(5)..];
    let first = c.laps.len() - laps.len();
    let mut y = t + 58.0 * u;
    o.text(v.run.mission.title, [l, y], Align::Left, 30.0 * u, ink(INK));
    y += 24.0 * u;
    rule(o, y, 3.0 * u);
    y += 32.0 * u;
    let book = l + (r - l) * if laps.len() > 3 { 0.56 } else { 0.62 };
    let column = |i: usize| book + (r - book) * (i as f32 + 1.0) / laps.len().max(1) as f32;
    o.text("THE BOOK", [book, y], Align::Right, 16.0 * u, ink(INK));
    for i in 0..laps.len() {
        o.text(&format!("LAP {}", first + i + 1), [column(i), y], Align::Right, 16.0 * u, ink(INK));
    }
    let items = items();
    let step = (((b - y) - 130.0 * u) / items.len() as f32).min(74.0 * u);
    for item in &items {
        y += step;
        o.text(item.name, [l, y], Align::Left, 18.0 * u, ink(INK));
        o.text(&item.book, [book, y], Align::Right, 16.0 * u, ink(faded(INK, 0.7)));
        for (i, lap) in laps.iter().enumerate() {
            let (words, broken) = (item.of)(lap).unwrap_or(("-".into(), false));
            let size = if words.len() > 4 { 15.0 } else { 21.0 } * u;
            o.text(&words, [column(i), y], Align::Right, size, ink(if broken { RED } else { INK }));
            if broken {
                o.line([column(i) - Overlay::text_width(&words, size), y + 7.0 * u], [column(i), y + 7.0 * u], 3.0 * u, ink(RED));
            }
        }
        rule(o, y + step * 0.32, 1.0 * u);
    }
    let source = "AETCMAN 11-251, 10 SEPTEMBER 2024, 4.5 TO 4.7. AFMAN 11-2T-38 V3, 3.24.1. BANK: AETCMAN 11-248, 5.8.3.7.";
    let small = (13.0 * u).min((r - l) / Overlay::text_width(source, 1.0));
    o.text(source, [l, b - 22.0 * u], Align::Left, small, ink(faded(INK, 0.7)));

    let [l, t, r, b] = side;
    o.panel([l, t], [r - l, b - t], 4.0, [0.012, 0.022, 0.042, 0.86 * solid]);
    let from = o.mark();
    let edge = 34.0 * u.max(0.45);
    from_above(o, laps.iter(), [l + edge, t + edge], [r - l - 2.0 * edge, b - t - 2.0 * edge - 60.0 * u], solid);
    o.text("GREEN: THE GAP TO KEEP", [(l + r) * 0.5, b - edge], Align::Middle, 15.0 * u.max(0.6), faded(GREEN, solid));
    if solid >= 1.0 {
        match &v.glass {
            Some(g) => phone_row(o, g, v),
            None => row(o, v, SAFE + 18.0, HEIGHT - 60.0),
        }
    }
    o.shade_since(from, faded(EDGE, solid));
}
