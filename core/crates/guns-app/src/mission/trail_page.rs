//! What a departure in trail puts on the screen: while they wait, the rules; then the one number that matters now, and
//! how far out each of them is; and at the end what was flown beside the rules, with both ways drawn from above.

use crate::hud::{AMBER, BACKING, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::page::{DOT, View, bearing, faded, row};
use crate::mission::ride_page::{Row, paper};
use crate::mission::trail::Trail;
use guns_core::Device;
use guns_core::units::{FT, KT, NM, to_deg};
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub(super) fn flying(o: &mut Overlay, v: &View, t: &Trail) {
    let r = &t.rules;
    let from = o.mark();
    let u = v.glass.as_ref().map_or(1.0, |g| g.unit() / 1.9);
    let (x, y) = (o.width * 0.5, if v.glass.is_some() { HEIGHT * 0.27 } else { 120.0 });
    let y = if v.glass.is_none() && !o.is_clear([x-470.,y-32.,x+470.,y+110.]) { 220. } else { y };
    let aside = if v.glass.is_some() { 130.0 * u } else { 340.0 };
    let pair = |o: &mut Overlay, what: &str, now: String, rule: String, close: bool| {
        if let Some(g) = &v.glass {
            let words = format!("{what}  {now}   RULE  {rule}");
            crate::glass::flight_cue(o, g, &words, !close);
            return;
        }
        for x in [x - aside, x + aside] {
            o.panel([x - 126.0 * u, y - 32.0 * u], [252.0 * u, 94.0 * u], 10.0 * u, BACKING);
        }
        o.text(what, [x - aside, y], Align::Middle, 17.0 * u, QUIET);
        o.text(&now, [x - aside, y + 52.0 * u], Align::Middle, 44.0 * u, if close { GREEN } else { WHITE });
        o.text("THE RULE", [x + aside, y], Align::Middle, 17.0 * u, QUIET);
        o.text(&rule, [x + aside, y + 52.0 * u], Align::Middle, 44.0 * u, DOT);
    };
    let (knots, bank) = (v.jet.cas / KT, to_deg(v.jet.att.heading_pitch_bank().2));
    if !t.has_rolled() {
        if let Some(g) = &v.glass {
            let since = t.since_lead_rolled();
            let wait = r.interval - since.unwrap_or(0.);
            let words = if since.is_none() { format!("GO {:.0} SECONDS AFTER HIM", r.interval) }
                else if wait > 0.5 { format!("WAIT {:.0} SECONDS", wait.ceil()) }
                else { "HOLD + FOR POWER".into() };
            crate::glass::flight_cue(o, g, &words, false);
            return;
        }
        rules(o, v, t, u);
        let since = t.since_lead_rolled();
        pair(o, "SINCE HE WENT", since.map_or("-".into(), |s| format!("{s:.0}")), format!("{:.0}", r.interval), since.is_some_and(|s| s > r.interval - 1.0));
        if since.is_some_and(|s| s > r.interval - 0.5) {
            let how = match v.device {
                Device::Pad => "HOLD RT FOR POWER",
                Device::Remote => "THE MIDDLE FOR POWER",
                Device::Touch => "HOLD + FOR POWER",
                _ => "HOLD W FOR POWER",
            };
            o.text(how, [x, y + 104.0 * u], Align::Middle, 22.0 * u, GREEN);
        }
    } else if let (Some(level), None) = (t.levels.map(|(level, _)| level), t.seen_him()) {
        pair(o, "FEET", format!("{:.0}", (v.jet.pos.y / FT / 10.0).round() * 10.0), format!("{level}000"), (v.jet.pos.y / FT - f64::from(level) * 1_000.0).abs() < 200.0);
        // No book has words for this, so nobody says it.
        if let Some((_, his)) = t.levels {
            let words = format!("YOU ARE AHEAD OF HIM. HE STOPS AT {his}000 FEET");
            let size = (22.0 * u).min((o.width - 80.0) / Overlay::text_width(&words, 1.0));
            let half = Overlay::text_width(&words, size) * 0.5 + 18.0 * u;
            o.panel([x - half, y + 74.0 * u], [2.0 * half, 42.0 * u], 10.0 * u, BACKING);
            o.text(&words, [x, y + 104.0 * u], Align::Middle, size, AMBER);
        }
    } else if let (Some(since), false) = (t.since_lead_turned(), t.has_turned()) {
        pair(o, "SINCE HE TURNED", format!("{since:.0}"), format!("{:.0}", r.interval), (since - r.interval).abs() < 2.0);
    } else if t.has_turned() && !t.is_out(v.jet.vel.heading()) {
        pair(o, "BANK, THE MOST", format!("{:.0}", bank.abs()), format!("{:.0}", r.bank), bank.abs() <= r.bank + 0.5);
        o.panel([x - 126.0 * u, y + 74.0 * u], [252.0 * u, 42.0 * u], 10.0 * u, BACKING);
        o.text(&format!("TURN TO {:03.0}", r.radial), [x, y + 104.0 * u], Align::Middle, 22.0 * u, WHITE);
    } else {
        pair(o, "KNOTS", format!("{knots:.0}"), format!("{:.0}", r.knots), (knots - r.knots).abs() < 10.0);
    }
    o.shade_since(from, EDGE);

    // Once there is something to know him by, he is there.
    if t.is_tied() {
        let away = (t.lead - v.jet.pos).length() / NM;
        bearing(o, v, t.lead, &format!("LEAD {away:.1} NM"));
    }
    // How far out each of them is: what he read out, and what the player can see for himself.
    if let Some(his) = t.lead_said.filter(|_| t.has_rolled() && !t.is_tied()) {
        let from = o.mark();
        let right = v.glass.as_ref().map_or(o.width - SAFE, |g| g.clear(o.width)[2]);
        let top = if v.glass.is_some() { HEIGHT * 0.42 } else { 330.0 };
        o.panel([right - 292.0 * u, top - 30.0 * u], [308.0 * u, 118.0 * u], 10.0 * u, BACKING);
        o.text("MILES FROM THE FIELD", [right, top], Align::Right, 15.0 * u, QUIET);
        o.text(&format!("HE SAID {his}"), [right, top + 38.0 * u], Align::Right, 24.0 * u, DOT);
        o.text(&format!("YOU {:.0}", t.miles_out(v.jet.pos)), [right, top + 74.0 * u], Align::Right, 24.0 * u, WHITE);
        o.shade_since(from, EDGE);
    }
    if let Some(call) = t.due() {
        let from = o.mark();
        let how = match v.device {
            Device::Pad => "Ⓐ",
            Device::Remote => "MIDDLE:",
            Device::Touch => "TAP HERE",
            _ => "SPACE",
        };
        if v.glass.is_some() {
            // The whole lower part of the screen answers the tower. Stay between the cockpit tapes.
            let words = format!("TAP: {}", call.name());
            crate::sheet::reading(o, [x, HEIGHT*0.66], u, &words, true);
            return;
        }
        let at = HEIGHT * 0.79;
        let words = format!("{how}  TO SAY  {}", call.name());
        let half = Overlay::text_width(&words, 24.0 * u) * 0.5 + 22.0 * u;
        o.panel([x - half, at - 38.0 * u], [2.0 * half, 54.0 * u], 10.0 * u, BACKING);
        o.text(&words, [x, at], Align::Middle, 24.0 * u, AMBER);
        o.shade_since(from, EDGE);
    }
}

/// While the clock counts there is time to read.
fn rules(o: &mut Overlay, v: &View, t: &Trail, u: f32) {
    let r = &t.rules;
    let lines = [
        format!("GO {:.0} SECONDS AFTER HIM", r.interval),
        format!("{:.0} KNOTS, {:.0} DEGREES OF BANK AT MOST", r.knots, r.bank),
        format!("WHEN HE SAYS HE IS TURNING, WAIT {:.0} SECONDS, THEN TURN", r.interval),
        format!("{:.0} FEET ABOVE OR BELOW HIM UNTIL YOU CAN SEE HIM", r.apart),
    ];
    let (wide, x) = (o.width, o.width * 0.5);
    let size = |words: &str, most: f32| most.min((wide - 60.0) / Overlay::text_width(words, 1.0));
    let top = if v.glass.is_some() { HEIGHT * 0.42 } else { 480.0 };
    let title = v.run.mission.title;
    o.text(title, [x, top], Align::Middle, size(title, 54.0 * u), WHITE);
    for (i, words) in lines.iter().enumerate() {
        o.text(words, [x, top + (62.0 + 42.0 * i as f32) * u], Align::Middle, size(words, 22.0 * u), WHITE);
    }
}

pub(super) fn sheet(o: &mut Overlay, v: &View, t: &Trail) {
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
        let middle = left + (right - left) * 0.56;
        ([left, top, middle, foot], [middle + gap, top, right, foot])
    };
    paper(o, v.run.mission.title, &rows(t), None, t.rules.source, sheet, solid);
    from_above(o, t, side, solid);
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}

fn rows(t: &Trail) -> Vec<Row> {
    let (r, f) = (&t.rules, &t.flown);
    let row = |name, book: String, flown: Option<String>, broken| Row { name, book, flown: flown.unwrap_or("-".into()), broken };
    let miles = |m: f64| format!("{:.1}", m.abs() / NM);
    let place = f.behind.map(|(behind, left)| {
        let along = if behind >= 0.0 { miles(behind) } else { format!("{} AHEAD", miles(behind)) };
        if behind >= 0.0 && left.abs() > 0.45 * NM { format!("{along}, {} {}", miles(left), if left < 0.0 { "RIGHT" } else { "LEFT" }) } else { along }
    });
    let near = f.behind.is_some_and(|(behind, left)| behind * behind + left * left < (r.miles[0] * NM) * (r.miles[0] * NM));
    vec![
        row("WENT AFTER HIM", format!("{:.0} S", r.interval), f.interval.map(|s| format!("{s:.0} S")), false),
        row("TURNED AFTER HIM", format!("{:.0} S", r.interval), f.turned.map(|s| format!("{s:.0} S")), false),
        row("SPEED", format!("{:.0} KT", r.knots), f.knots.map(|(a, b)| format!("{a:.0} TO {b:.0} KT")), false),
        row("BANK", format!("{:.0} DEG AT MOST", r.bank), Some(format!("{:.0} DEG", f.bank)), f.bank.round() > r.bank),
        row("MILES BEHIND HIM", format!("{:.1} TO {:.1}", r.miles[0], r.miles[1]), place, near),
        row("HEIGHT APART", format!("{:.0} FT OR MORE", r.apart), f.apart.map(|m| format!("{:.0} FT", (m / FT / 10.0).round() * 10.0)), f.apart.is_some_and(|m| m / FT < r.apart - 5.0)),
        row("CALLS MADE", format!("{}", f.calls.1), Some(format!("{}", f.calls.0)), false),
    ]
}

/// The ways of both, north up, with where each of them turned.
fn from_above(o: &mut Overlay, t: &Trail, [left, top, right, foot]: [f32; 4], solid: f32) {
    let u = ((right - left) / 700.0).min((foot - top) / 880.0).max(0.45);
    o.panel([left, top], [right - left, foot - top], 4.0, [0.012, 0.022, 0.042, 0.86 * solid]);
    let all = || t.ways.iter().flatten();
    let low = all().fold([f32::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
    let high = all().fold([f32::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
    let room = [right - left - 190.0 * u, foot - top - 250.0 * u];
    let k = (room[0] / (high[0] - low[0]).max(1.0)).min(room[1] / (high[1] - low[1]).max(1.0));
    let middle = [(left + right) * 0.5, top + 70.0 * u + room[1] * 0.5];
    let at = |p: &[f32; 2]| [middle[0] + (p[0] - (low[0] + high[0]) * 0.5) * k, middle[1] - (p[1] - (low[1] + high[1]) * 0.5) * k];
    let from = o.mark();
    for (which, (ink, thick)) in [(DOT, 3.0), (WHITE, 6.0)].into_iter().enumerate() {
        let way = &t.ways[which];
        for pair in way.windows(2).take((way.len() as f32 * solid) as usize) {
            o.line(at(&pair[0]), at(&pair[1]), thick * u, faded(ink, solid));
        }
        if let Some(p) = t.turned_at[which].and_then(|i| way.get(i)) {
            o.ring(at(p), 13.0 * u, 3.0 * u, faded(ink, solid));
        }
        if let Some(p) = way.last() {
            o.ring(at(p), 7.0 * u, 5.0 * u, faded(ink, solid));
        }
        let y = foot - 106.0 * u + which as f32 * 34.0 * u;
        o.line([left + 40.0 * u, y - 7.0 * u], [left + 92.0 * u, y - 7.0 * u], thick * u, faded(ink, solid));
        o.text(["LEAD", "YOU"][which], [left + 110.0 * u, y], Align::Left, 17.0 * u, faded(ink, solid));
    }
    let y = foot - 38.0 * u;
    o.ring([left + 66.0 * u, y - 7.0 * u], 11.0 * u, 3.0 * u, faded(WHITE, solid));
    o.text("BEGAN TO TURN", [left + 110.0 * u, y], Align::Left, 17.0 * u, faded(WHITE, solid));
    // Two miles, to measure by.
    let long = 2.0 * NM as f32 * k;
    let (r, y) = (right - 40.0 * u, foot - 66.0 * u);
    o.line([r - long, y], [r, y], 3.0 * u, faded(QUIET, solid));
    o.text("2 MILES", [r - long * 0.5, y + 28.0 * u], Align::Middle, 15.0 * u, faded(QUIET, solid));
    o.shade_since(from, faded(EDGE, solid));
}
