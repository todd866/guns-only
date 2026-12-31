//! What is written over the picture: what he says, the words he can say, and the numbers at the end.

use super::body::Part;
use super::spots::GOES;
use super::{Back, Crew, Look, RULE, SILENCE, Stage, Went};
use crate::comfort::Comfort;
use crate::crew::page::badge;
use crate::glass::Glass;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::page::wrapped;
use crate::scene::page::{faded, operator, others};
use crate::teach::play::Seat;
use crate::teach::sofa::{self, Sofa, Who};
use guns_core::units::to_ft;
use guns_core::{Device, V3};
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Overlay};

/// The number somebody says for a distance in metres: never more than there is.
pub fn spoken(metres: f64) -> u32 {
    let feet = to_ft(metres).clamp(0.0, 900.0);
    let step = if feet > 60.0 { 10.0 } else if feet > 20.0 { 5.0 } else { 1.0 };
    ((feet / step).floor() * step) as u32
}

pub fn feet_in_words(n: u32) -> String {
    const SMALL: [&str; 20] = [
        "nothing", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n {
        0..=19 => SMALL[n as usize].into(),
        20..=99 if n.is_multiple_of(10) => TENS[n as usize / 10].into(),
        20..=99 => format!("{}-{}", TENS[n as usize / 10], SMALL[n as usize % 10]),
        _ if n.is_multiple_of(100) => format!("{} hundred", SMALL[(n / 100 % 20) as usize]),
        _ => format!("{} hundred {}", SMALL[(n / 100 % 20) as usize], feet_in_words(n % 100)),
    }
}

/// Everything the page needs that is not in the scene.
pub struct View<'a> {
    pub camera: &'a Camera,
    pub glass: Option<Glass>,
    pub floor: f64,
    /// What each of them has still to try, and the time for whatever moves in the drawing of it.
    pub sofa: &'a Sofa,
    pub time: f64,
}

/// The words on the ramp, in the order they stand on the picture: right wing's side first, because he looks back.
pub const PADS: [&str; 5] = ["TOWARDS FOUR", "STRAIGHT", "HOW FAR", "STOP", "TOWARDS ONE"];

pub(crate) fn scale(glass: Option<Glass>) -> f32 {
    glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75))
}

/// A size at which it fits.
pub(crate) fn fit(words: &str, size: f32, wide: f32) -> f32 {
    size * (wide / Overlay::text_width(words, size).max(1.0)).min(1.0)
}

/// Left, top, right and bottom of each of them.
pub fn pads(wide: f32, glass: Option<Glass>) -> [[f32; 4]; 5] {
    let k = scale(glass);
    let foot = HEIGHT - glass.map_or(48.0, |g| (g.edges[3] + 10.0) * HEIGHT / g.tall.max(1.0));
    let gap = 14.0;
    if wide < HEIGHT {
        // A phone held upright: two rows, with the three that matter most under the thumb.
        let tall = 68.0 * k;
        let place = |row: usize, i: usize, many: usize| {
            let one = (wide - 40.0 - gap * (many as f32 - 1.0)) / many as f32;
            let (left, foot) = (20.0 + i as f32 * (one + gap), foot - row as f32 * (tall + gap));
            [left, foot - tall, left + one, foot]
        };
        return [place(0, 0, 3), place(1, 0, 2), place(1, 1, 2), place(0, 1, 3), place(0, 2, 3)];
    }
    let one = ((wide - 1.6 * SAFE) / 5.0 - gap).min(330.0 * k);
    let from = (wide - 5.0 * one - 4.0 * gap) * 0.5;
    core::array::from_fn(|i| {
        let left = from + i as f32 * (one + gap);
        [left, foot - 68.0 * k, left + one, foot]
    })
}

pub fn draw(o: &mut Overlay, b: &Back, v: &View) {
    let k = scale(v.glass);
    if let Some(g) = v.glass {
        let point = HEIGHT / g.tall.max(1.0);
        let from = o.mark();
        o.text("MENU", [(g.edges[0] + 20.0) * point, (g.edges[1] + 34.0) * point], Align::Left, 14.0 * point, WHITE);
        o.shade_since(from, EDGE);
    }
    match b.stage {
        Stage::Choosing => return choosing(o, b, v, k),
        Stage::Over => return b.last().into_iter().for_each(|w| over(o, b, w, k)),
        Stage::Done => return done(o, b, k),
        Stage::Backing => {}
    }
    paint(o, b, v);
    let mut foot = pads(o.width, v.glass)[0][3];
    if b.talks() && b.bump.is_none() {
        foot = words(o, b, v, k) - 14.0 * k;
    }
    // How long until silence stops it, under what he last said.
    let left = 1.0 - ((b.silent - b.talks_for) / SILENCE).clamp(0.0, 1.0) as f32;
    if b.cleared && !b.body.stopped() {
        let (wide, middle) = (420.0 * k, o.width * 0.5);
        let ink = if left < 0.5 { AMBER } else { QUIET };
        o.line([middle - wide * 0.5, foot - 5.0], [middle + wide * 0.5, foot - 5.0], 7.0 * k, faded(CARD, 0.8));
        o.line([middle - wide * 0.5 * left, foot - 5.0], [middle + wide * 0.5 * left, foot - 5.0], 7.0 * k, ink);
        foot -= 18.0 * k;
    }
    let top = operator(o, &b.voice, k, foot);
    others(o, &b.voice, k, top - 18.0 * k);
    if b.drives() {
        wheel(o, b, k);
    }
    if b.bump.is_none() {
        to_try(o, b, v, k);
    }
    let from = o.mark();
    let hint = hint(b, tries(b, v));
    if !hint.is_empty() {
        o.text(&hint, [o.width * 0.5, 120.0], Align::Middle, fit(&hint, 26.0 * k, o.width - SAFE), if b.nobody { AMBER } else { WHITE });
        o.shade_since(from, EDGE);
    }
}

/// Whether the driver and whoever is on the ramp have something to try.
fn tries(b: &Back, v: &View) -> [bool; 2] {
    let has = |who: Option<usize>, seat: Seat| who.and_then(|i| v.sofa.play(i)).is_some_and(|p| p.seat == seat);
    [has(b.pilot, Seat::Back), has(b.master, Seat::Ramp)]
}

/// The driver's on the left under the wheel, and the other's on the right. A phone has only the middle.
fn to_try(o: &mut Overlay, b: &Back, v: &View, k: f32) {
    let on = tries(b, v);
    let mut top = 150.0;
    for (i, who) in [b.pilot, b.master].into_iter().enumerate() {
        let Some(place) = who.filter(|_| on[i]) else { continue };
        let at = if v.glass.is_some() { [o.width * 0.5, top] } else { [if i == 0 { SAFE + 270.0 } else { o.width - SAFE - 270.0 }, 590.0] };
        top += 170.0 * k;
        if b.many() > 1 && i == 1 {
            badge(o, [at[0], at[1] - 18.0], b.master, false, 44.0);
        }
        // The controls here are where they are, whatever has been arranged for flying.
        sofa::draw(o, v.sofa, &Who { place, device: b.devices[place], plain: false, comfort: &Comfort::default(), scale: k }, v.time, at);
    }
}

/// Nothing is said twice: see [`to_try`].
fn hint(b: &Back, [driver, ramp]: [bool; 2]) -> String {
    let press = match b.pilot.map_or(Device::None, |i| b.devices[i]) {
        Device::Pad => "Ⓐ",
        Device::Remote => "MIDDLE",
        Device::Touch => "TAP",
        _ => "SPACE",
    };
    if b.nobody {
        return "NOBODY IS TALKING, SO IT STOPS".into();
    }
    if b.cleared && b.braked && b.body.stopped() && b.drives() && !driver {
        return format!("{press}: LET IT ROLL BACK");
    }
    if !ramp && !b.cleared && b.body.stopped() && b.talks() && b.bump.is_none() && (b.ran < 1.0 || b.still > 3.0) {
        return if b.drives() { "NOTHING MOVES UNTIL SOMEBODY SPEAKS" } else { "HE WAITS FOR A WORD FROM YOU" }.into();
    }
    if !driver && b.drives() && b.cleared && b.went.is_empty() && b.time < 25.0 && !b.body.stopped() && b.body.wheel.abs() < 1.0 { format!("STEER. {press}: STOP") } else { String::new() }
}

/// The line on the ground and the bar where the main wheels stop. The ramp hides what is under it.
fn paint(o: &mut Overlay, b: &Back, v: &View) {
    let wide = o.width;
    let shows = |[x, z]: [f64; 2]| {
        let p = V3 { x, y: v.floor + 0.02, z };
        let (a, c) = v.camera.project(f64::from(wide / HEIGHT), p)?;
        Some([(a as f32 + 1.0) * 0.5 * wide, (1.0 - c as f32) * 0.5 * HEIGHT])
    };
    let hidden = |p: [f64; 2]| {
        let (s, c) = guns_core::math::sin_cos(b.body.heading);
        let d = [p[0] - b.body.at[0], p[1] - b.body.at[1]];
        d[0] * s + d[1] * c > -20.5
    };
    let from = o.mark();
    for (i, [a, c]) in GOES[b.go].paint().into_iter().enumerate() {
        const PARTS: usize = 40;
        let at = |j: usize| [0, 1].map(|n| a[n] + (c[n] - a[n]) * j as f64 / PARTS as f64);
        for j in 0..PARTS {
            if hidden(at(j)) || hidden(at(j + 1)) {
                continue;
            }
            if let (Some(p), Some(q)) = (shows(at(j)), shows(at(j + 1))) {
                o.line(p, q, if i == 0 { 3.0 } else { 6.0 }, AMBER);
            }
        }
    }
    o.shade_since(from, EDGE);
}

/// Returns the top of them.
fn words(o: &mut Overlay, b: &Back, v: &View, k: f32) -> f32 {
    let device = b.master.map_or(Device::None, |i| b.devices[i]);
    let keys = match device {
        Device::Pad => ["Ⓧ", "Ⓨ", "RB", "Ⓐ", "Ⓑ"],
        Device::Remote => ["LEFT", "FAR SIDE", "NEAR SIDE", "MIDDLE", "RIGHT"],
        Device::Touch => [""; 5],
        _ => ["J", "I", "H", "K", "L"],
    };
    let areas = pads(o.width, v.glass);
    for (i, [left, top, right, foot]) in areas.into_iter().enumerate() {
        let mine = match i {
            0 if b.told > 0.0 => "MORE TURN",
            4 if b.told > 0.0 => "LESS TURN",
            0 if b.told < 0.0 => "LESS TURN",
            4 if b.told < 0.0 => "MORE TURN",
            _ => PADS[i],
        };
        o.panel([left, top], [right - left, foot - top], 10.0, faded(CARD, 0.9));
        let ink = if i == 3 { AMBER } else { WHITE };
        let line = (foot + top) * 0.5 + 9.0 * k;
        let whole = if keys[i].is_empty() { mine.to_string() } else { format!("{}  {mine}", keys[i]) };
        let size = fit(&whole, 27.0 * k, right - left - 24.0);
        o.text(&whole, [(left + right) * 0.5, line], Align::Middle, size, ink);
    }
    let look = match device {
        Device::Pad => "LEFT STICK: LOOK AT A WING",
        Device::Remote => "REST A THUMB ON THE RING: LOOK AT A WING",
        Device::Touch => "SLIDE: LOOK AT A WING",
        _ => "A, D: LOOK AT A WING",
    };
    if b.look == Look::Back && b.time < 25.0 && !tries(b, v)[1] {
        let from = o.mark();
        o.text(look, [o.width * 0.5, 170.0], Align::Middle, fit(look, 26.0 * k, o.width - SAFE), WHITE);
        o.shade_since(from, EDGE);
    }
    if b.many() > 1 {
        badge(o, [areas[0][0] - 34.0, (areas[0][1] + areas[0][3]) * 0.5], b.master, !b.talks(), 44.0);
    }
    areas[1][1]
}

/// The nose wheel, as the pilot has it: left is left.
fn wheel(o: &mut Overlay, b: &Back, k: f32) {
    let (x, y, half) = (SAFE + 110.0 * k, HEIGHT * 0.5, 90.0 * k);
    if b.many() > 1 {
        badge(o, [x, y - 56.0], b.pilot, !b.drives(), 44.0);
    }
    let from = o.mark();
    o.line([x - half, y], [x + half, y], 3.0, QUIET);
    o.line([x, y - 9.0], [x, y + 9.0], 3.0, QUIET);
    let at = x + half * (b.body.wheel / super::body::MOST_TURN) as f32;
    o.line([at, y - 15.0 * k], [at, y + 15.0 * k], 8.0 * k, WHITE);
    o.text("LEFT", [x - half, y + 44.0 * k], Align::Middle, 17.0 * k, QUIET);
    o.text("RIGHT", [x + half, y + 44.0 * k], Align::Middle, 17.0 * k, QUIET);
    o.shade_since(from, EDGE);
}

fn part(p: Part) -> &'static str {
    match p {
        Part::Left => "left wing",
        Part::Right => "right wing",
        Part::Tail => "tail",
    }
}

pub(crate) fn feet(metres: f64) -> String {
    let n = to_ft(metres.abs()).round();
    format!("{n:.0} {}", if n == 1.0 { "foot" } else { "feet" })
}

/// What happened, said flatly, with whether it was right.
pub fn told(w: &Went) -> Vec<(String, bool)> {
    let (near, what, which) = w.nearest;
    let mut all = Vec::new();
    if w.touched() {
        all.push((format!("The {} hit {what}. {}", part(which), if what == "the light cart" { "The lamp leans." } else { "Neither moves until somebody has looked at them." }), false));
        return all;
    }
    if near < 200.0 {
        all.push((format!("Nearest: {} from the {} to {what}. The rule is 25.", feet(near), part(which)), near >= RULE));
    }
    if w.grass {
        all.push(("The main wheels are on the grass. A tractor is coming.".into(), false));
    } else if w.lost {
        all.push((format!("{} off the line. It has to go round and begin again.", feet(w.off[1])), false));
    } else if w.cart {
        all.push((format!("{} from the mark. There is a light cart in the way.", feet(w.off[0])), true));
    } else {
        let long = if w.off[0] >= 0.0 { "short" } else { "past" };
        let side = if w.off[1] >= 0.0 { "right" } else { "left" };
        let side = if w.off[1].abs() < 0.16 { "and on the line".into() } else { format!("{} {side}", feet(w.off[1])) };
        all.push((format!("From the mark: {} {long}, {side}.", feet(w.off[0])), true));
    }
    if w.ran_on > 0.15 {
        all.push((format!("After \"stop\" it went another {}.", feet(w.ran_on)), true));
    }
    match w.silences {
        0 => {}
        1 => all.push(("It stopped once because nobody was talking.".into(), true)),
        n => all.push((format!("It stopped {n} times because nobody was talking."), true)),
    }
    if w.cone {
        all.push(("A cone went under the ramp.".into(), false));
    }
    if w.sat {
        all.push(("The end of the ramp touched the ground.".into(), false));
    }
    all
}

pub(crate) fn card(o: &mut Overlay, title: &str, rows: &[(String, bool)], foot: &str, mut k: f32) {
    let widest = (o.width - 2.0 * SAFE.min(0.04 * o.width)).min(1_180.0 * k);
    // On an upright phone much has to be said in little room.
    let (size, lines, tall) = loop {
        let size = 27.0 * k;
        let lines: Vec<(String, bool)> = rows.iter().flat_map(|(t, good)| wrapped(t, size, widest - 100.0 * k).into_iter().map(|l| (l, *good))).collect();
        let tall = (170.0 + 48.0 * lines.len() as f32) * k;
        if tall < HEIGHT - 260.0 || k < 0.5 {
            break (size, lines, tall);
        }
        k *= 0.92;
    };
    let (left, top) = ((o.width - widest) * 0.5, HEIGHT - 70.0 - tall);
    o.panel([left, top], [widest, tall], 14.0, CARD);
    o.text(title, [left + 50.0 * k, top + 56.0 * k], Align::Left, 22.0 * k, QUIET);
    for (i, (line, good)) in lines.iter().enumerate() {
        o.text(line, [left + 50.0 * k, top + (110.0 + 48.0 * i as f32) * k], Align::Left, size, if *good { WHITE } else { AMBER });
    }
    o.text(foot, [left + 50.0 * k, top + tall - 32.0 * k], Align::Left, fit(foot, 22.0 * k, widest - 100.0 * k), GREEN);
}

fn keys(device: Device) -> [&'static str; 2] {
    match device {
        Device::Pad => ["Ⓐ", "Ⓧ"],
        Device::Remote => ["MIDDLE", "PLAY / PAUSE"],
        Device::Touch => ["TAP LEFT", "TAP RIGHT"],
        _ => ["ENTER", "R"],
    }
}

fn over(o: &mut Overlay, b: &Back, w: &Went, k: f32) {
    let [yes, again] = keys(b.devices[0]);
    let foot = if w.kept_the_rule() { format!("{yes}: GO ON      {again}: AGAIN") } else { format!("{yes}: AGAIN      {again}: GO ON") };
    card(o, GOES[w.go].name, &told(w), &foot, k);
}

fn done(o: &mut Overlay, b: &Back, k: f32) {
    let row = |w: &Went| {
        let mark = if w.cart { "stopped for the cart".into() } else { format!("{} from the mark", feet(guns_core::v3(w.off[0], 0.0, w.off[1]).length())) };
        let near = if w.touched() { "touched something".into() } else { format!("nearest {}", feet(w.nearest.0)) };
        (format!("{}: {near}, {mark}", GOES[w.go].name), w.kept_the_rule())
    };
    let rows: Vec<_> = b.went.iter().map(row).collect();
    let [yes, menu] = [keys(b.devices[0])[0], if b.devices[0] == Device::Remote { "BACK" } else { "MENU" }];
    card(o, "THE RULE IS 25 FEET", &rows, &format!("{yes}: AGAIN      {menu}: SOMETHING ELSE"), k);
}

fn who(crew: Crew, two: bool, device: Device) -> [&'static str; 2] {
    match crew {
        Crew::Drives if two => ["DRIVE", "Back up while your partner guides you from the ramp."],
        Crew::Drives => ["DRIVE", "Somebody on the ramp tells you where to go."],
        Crew::OnTheRamp if two => ["STAND ON THE RAMP", "Guide the driver and call out when to stop."],
        Crew::OnTheRamp => ["STAND ON THE RAMP", "Tell the pilot where to go. He can't see any of it."],
        Crew::Both if matches!(device, Device::Keyboard | Device::None) => ["TWO PEOPLE", "Arrows and space drive. A, D, H, I, J, K and L talk."],
        Crew::Both => ["TWO PEOPLE", "The other one presses any button to join."],
    }
}

/// Where a finger says the other thing under the numbers.
pub fn second(wide: f32, glass: Option<Glass>) -> Option<[f32; 4]> {
    glass.map(|_| [wide * 0.5, HEIGHT * 0.5, wide, HEIGHT])
}

/// Where the three lines are, for a finger too.
pub fn choices(wide: f32, glass: Option<Glass>) -> [[f32; 4]; 3] {
    let k = scale(glass);
    let half = (wide * 0.5 - SAFE).min(520.0 * k);
    core::array::from_fn(|i| {
        let top = 330.0 + (i as f32 * 124.0 - 60.0 * (k - 1.0)) * k;
        [wide * 0.5 - half, top, wide * 0.5 + half, top + 110.0 * k]
    })
}

fn choosing(o: &mut Overlay, b: &Back, v: &View, k: f32) {
    let areas = choices(o.width, v.glass);
    let pads = b.many() == 2 && v.glass.is_none() && b.devices[..2].iter().all(|&d| d == Device::Pad);
    if pads {
        let [left, top, right, _] = areas[0];
        o.panel([left-18.,top-120.], [right-left+36.,areas[1][3]-top+214.], 14., [0.008,0.019,0.032,0.94]);
    }
    let from = o.mark();
    o.text("BACK UP A C-17", [o.width * 0.5, areas[0][1] - 50.0 * k], Align::Middle, fit("BACK UP A C-17", 40.0 * k, o.width - SAFE), WHITE);
    o.shade_since(from, EDGE);
    if pads {
        let hint = "EITHER PLAYER   D-PAD SELECT   A TAKE ROLE";
        let mark = o.mark();
        o.text(hint, [o.width*0.5, areas[1][3]+62.], Align::Middle, fit(hint, 26., o.width-2.*SAFE), WHITE);
        o.shade_since(mark, EDGE);
    }
    for (i, [left, top, right, foot]) in areas.into_iter().take(b.choices(v.glass)).enumerate() {
        let [name, says] = who(Crew::ALL[i], b.many() > 1, b.devices[0]);
        let lit = i == b.lit;
        let fill = match (pads,lit) {
            (true,true) => [0.028,0.105,0.139,1.],
            (true,false) => [0.015,0.037,0.052,1.],
            (false,_) => faded(CARD, if lit { 1.0 } else { 0.8 }),
        };
        o.panel([left, top], [right - left, foot - top], 12.0, fill);
        if lit {
            o.line([left + 14.0, top + 22.0 * k], [left + 14.0, foot - 22.0 * k], 6.0, GREEN);
        }
        o.text(name, [left + 40.0 * k, top + 48.0 * k], Align::Left, fit(name, 28.0 * k, right - left - 60.0 * k), if lit { WHITE } else { QUIET });
        let size = fit(says, 22.0 * k, right - left - 60.0 * k);
        o.text(says, [left + 40.0 * k, top + 86.0 * k], Align::Left, size, QUIET);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couch::PLACES;
    use crate::teach::Known;
    use guns_core::{Quat, V3};

    /// On a television and on a phone held either way, for every page there is.
    #[test]
    fn it_all_stays_on_the_picture() {
        let camera = Camera { eye: V3::ZERO, att: Quat::from_heading_pitch_bank(0.0, 0.0, 0.0), fov_y: 1.0, near: 0.05 };
        let phone = |tall: f32, edges| Some(Glass { tall, edges });
        for (display, glass, device) in [
            ((1920, 1080), None, Device::Remote),
            ((2560, 1664), None, Device::Keyboard),
            ((1170, 2532), phone(844.0, [0.0, 47.0, 0.0, 34.0]), Device::Touch),
            ((2532, 1170), phone(390.0, [47.0, 0.0, 47.0, 21.0]), Device::Touch),
        ] {
            let bad = Went { go: 2, nearest: (6.0, "the light cart", Part::Left), off: [-20.0, 31.0], ran_on: 6.0, silences: 12, sat: true, cart: true, lost: false, grass: true, cone: true };
            for stage in [Stage::Choosing, Stage::Backing, Stage::Over, Stage::Done] {
                let mut b = Back::new();
                b.meet([true, glass.is_none(), false, false], [true, glass.is_none(), false, false]);
                b.devices = [device; PLACES];
                b.start(Crew::OnTheRamp, 0);
                (b.told, b.stage) = (12.0, stage);
                b.went = vec![bad; 3];
                b.voice.now("cart", &[], "", false);
                let (mut sofa, mut known) = (Sofa::default(), Known::default());
                let both = [0, 1].map(|i| sofa::backed(&b, &sofa, &known, i));
                both.into_iter().enumerate().for_each(|(i, d)| _ = sofa.step(i, d, &mut known, 0.01));
                let mut o = Overlay::new(display);
                draw(&mut o, &b, &View { camera: &camera, glass, floor: -3.0, sofa: &sofa, time: 0.4 });
                let [l, t, r, f] = o.bounds();
                assert!(l >= 0.0 && t >= 0.0 && r <= display.0 as f32 && f <= display.1 as f32, "{stage:?} on {display:?}: {l} {t} {r} {f}");
            }
        }
    }

    #[test]
    fn what_he_says_is_never_more_than_there_is() {
        for tenths in 0..2_000u32 {
            let metres = f64::from(tenths) / 10.0;
            assert!(f64::from(spoken(metres)) <= to_ft(metres) + 1e-9);
        }
        assert_eq!(["nothing", "nineteen", "thirty-five", "one hundred", "two hundred ten"].map(String::from), [0, 19, 35, 100, 210].map(feet_in_words));
    }
}
