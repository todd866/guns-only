//! What is written over the picture: what he says, the words he can say, and the numbers at the end.

use super::body::Part;
use super::spots::GOES;
use super::{Back, Crew, Look, RULE, SILENCE, Stage, Went};
use crate::glass::Glass;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::scene::page::{balanced, faded, operator, others};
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
        20..=99 if n % 10 == 0 => TENS[n as usize / 10].into(),
        20..=99 => format!("{}-{}", TENS[n as usize / 10], SMALL[n as usize % 10]),
        _ if n.is_multiple_of(100) => format!("{} hundred", SMALL[(n / 100 % 20) as usize]),
        _ => format!("{} hundred {}", SMALL[(n / 100 % 20) as usize], feet_in_words(n % 100)),
    }
}

/// Everything the page needs that is not in the scene.
pub struct View<'a> {
    pub camera: &'a Camera,
    pub device: Device,
    /// And the second person's, if there is one.
    pub other: Option<Device>,
    pub glass: Option<Glass>,
    pub floor: f64,
}

/// The words on the ramp, in the order they stand on the picture: right wing's side first, because he looks back.
pub const PADS: [&str; 4] = ["TOWARDS FOUR", "STRAIGHT", "STOP", "TOWARDS ONE"];

fn scale(glass: Option<Glass>) -> f32 {
    glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75))
}

/// Left, top, right and bottom of each of them.
pub fn pads(wide: f32, glass: Option<Glass>) -> [[f32; 4]; 4] {
    let k = scale(glass);
    let foot = HEIGHT - glass.map_or(48.0, |g| (g.edges[3] + 10.0) * HEIGHT / g.tall.max(1.0));
    let gap = 14.0;
    let one = ((wide - 2.0 * SAFE) / 4.0 - gap).min(330.0 * k);
    let from = (wide - 4.0 * one - 3.0 * gap) * 0.5;
    core::array::from_fn(|i| {
        let left = from + i as f32 * (one + gap);
        [left, foot - 62.0 * k, left + one, foot]
    })
}

pub fn draw(o: &mut Overlay, b: &Back, v: &View) {
    let k = scale(v.glass);
    match b.stage {
        Stage::Choosing => return choosing(o, b, v, k),
        Stage::Over => return b.last().into_iter().for_each(|w| over(o, w, v, k)),
        Stage::Done => return done(o, b, v, k),
        Stage::Backing => {}
    }
    paint(o, b, v);
    let mut foot = pads(o.width, v.glass)[0][3];
    if b.crew.talks() {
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
    if b.crew.drives() {
        wheel(o, b, k);
    }
    let from = o.mark();
    let hint = hint(b, v.device);
    if !hint.is_empty() {
        o.text(&hint, [o.width * 0.5, 120.0], Align::Middle, 26.0 * k, if b.nobody { AMBER } else { WHITE });
        o.shade_since(from, EDGE);
    }
}

fn hint(b: &Back, device: Device) -> String {
    let press = match device {
        Device::Pad => "A",
        Device::Remote => "CLICK",
        Device::Touch => "TAP",
        _ => "SPACE",
    };
    if b.nobody {
        return "NOBODY IS TALKING, SO IT STOPS".into();
    }
    match b.crew {
        Crew::OnTheRamp if !b.cleared && b.body.stopped() && b.time < 20.0 => "HE WAITS FOR A WORD FROM YOU".into(),
        Crew::OnTheRamp => String::new(),
        _ if b.cleared && b.braked && b.body.stopped() => format!("{press}: LET IT ROLL BACK"),
        _ if b.cleared && b.went.is_empty() && !b.body.stopped() && b.body.wheel.abs() < 1.0 => format!("STEER. {press}: STOP"),
        _ => String::new(),
    }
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
    let device = v.other.unwrap_or(v.device);
    let keys = match device {
        Device::Pad => ["X", "Y", "A", "B"],
        Device::Remote => ["LEFT", "TOP", "CLICK", "RIGHT"],
        Device::Touch => [""; 4],
        _ => ["J", "I", "K", "L"],
    };
    let areas = pads(o.width, v.glass);
    for (i, [left, top, right, foot]) in areas.into_iter().enumerate() {
        let mine = match i {
            0 if b.told > 0.0 => "MORE TURN",
            3 if b.told > 0.0 => "LESS TURN",
            0 if b.told < 0.0 => "LESS TURN",
            3 if b.told < 0.0 => "MORE TURN",
            _ => PADS[i],
        };
        o.panel([left, top], [right - left, foot - top], 10.0, faded(CARD, 0.9));
        let ink = if i == 2 { AMBER } else { WHITE };
        let line = (foot + top) * 0.5 + 9.0 * k;
        let size = 23.0 * k.min((right - left) / 250.0);
        let whole = if keys[i].is_empty() { mine.to_string() } else { format!("{}  {mine}", keys[i]) };
        let size = size.min(size * (right - left - 24.0) / Overlay::text_width(&whole, size).max(1.0));
        o.text(&whole, [(left + right) * 0.5, line], Align::Middle, size, ink);
    }
    let look = match device {
        Device::Pad => "LEFT STICK: LOOK AT A WING",
        Device::Remote | Device::Touch => "SLIDE: LOOK AT A WING",
        _ => "A, D: LOOK AT A WING",
    };
    if b.look == Look::Back && b.time < 25.0 {
        let from = o.mark();
        o.text(look, [o.width * 0.5, 170.0], Align::Middle, 24.0 * k, QUIET);
        o.shade_since(from, EDGE);
    }
    areas[0][1]
}

/// The nose wheel, as the pilot has it: left is left.
fn wheel(o: &mut Overlay, b: &Back, k: f32) {
    let (x, y, half) = (SAFE + 110.0 * k, HEIGHT * 0.5, 90.0 * k);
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

fn feet(metres: f64) -> String {
    let n = to_ft(metres.abs()).round();
    format!("{n:.0} {}", if n == 1.0 { "foot" } else { "feet" })
}

/// What happened, said flatly, with whether it was right.
pub fn told(w: &Went) -> Vec<(String, bool)> {
    let (near, what, which) = w.nearest;
    let mut all = Vec::new();
    if w.touched() {
        all.push((format!("The {} touched {what}.", part(which)), false));
        all.push(("Neither moves until somebody has looked at them.".into(), true));
        return all;
    }
    if near < 200.0 {
        all.push((format!("Nearest: {} from the {} to {what}. The rule is 25.", feet(near), part(which)), near >= RULE));
    }
    if w.cart {
        all.push((format!("{} from the mark. There is a light cart in the way.", feet(w.off[0])), true));
    } else {
        let long = if w.off[0] >= 0.0 { "short" } else { "past" };
        let side = if w.off[1] >= 0.0 { "right" } else { "left" };
        all.push((format!("From the mark: {} {long}, {} {side}.", feet(w.off[0]), feet(w.off[1])), true));
    }
    if w.ran_on > 0.15 {
        all.push((format!("After \"stop\" it went another {}.", feet(w.ran_on)), true));
    }
    match w.silences {
        0 => {}
        1 => all.push(("It stopped once because nobody was talking.".into(), true)),
        n => all.push((format!("It stopped {n} times because nobody was talking."), true)),
    }
    if w.sat {
        all.push(("The end of the ramp touched the ground.".into(), false));
    }
    all
}

fn card(o: &mut Overlay, title: &str, rows: &[(String, bool)], foot: &str, k: f32) {
    let size = 27.0 * k;
    let widest = (o.width - 2.0 * SAFE).min(1_180.0 * k);
    let lines: Vec<(String, bool)> = rows.iter().flat_map(|(t, good)| balanced(t, size, widest - 100.0 * k).into_iter().map(|l| (l, *good))).collect();
    let tall = (150.0 + 48.0 * lines.len() as f32) * k + 20.0 * k;
    let (left, top) = ((o.width - widest) * 0.5, (HEIGHT - tall) * 0.42);
    o.panel([left, top], [widest, tall], 14.0, CARD);
    o.text(title, [left + 50.0 * k, top + 56.0 * k], Align::Left, 22.0 * k, QUIET);
    for (i, (line, good)) in lines.iter().enumerate() {
        o.text(line, [left + 50.0 * k, top + (110.0 + 48.0 * i as f32) * k], Align::Left, size, if *good { WHITE } else { AMBER });
    }
    o.text(foot, [left + 50.0 * k, top + tall - 32.0 * k], Align::Left, 22.0 * k, GREEN);
}

fn keys(device: Device) -> [&'static str; 2] {
    match device {
        Device::Pad => ["A", "X"],
        Device::Remote => ["CLICK", "PLAY"],
        Device::Touch => ["TAP", "TAP HERE"],
        _ => ["ENTER", "R"],
    }
}

fn over(o: &mut Overlay, w: &Went, v: &View, k: f32) {
    let [yes, again] = keys(v.device);
    let foot = if w.kept_the_rule() { format!("{yes}: GO ON      {again}: AGAIN") } else { format!("{yes}: AGAIN      {again}: GO ON") };
    card(o, GOES[w.go].name, &told(w), &foot, k);
}

fn done(o: &mut Overlay, b: &Back, v: &View, k: f32) {
    let row = |w: &Went| {
        let mark = if w.cart { "stopped for the cart".into() } else { format!("{} from the mark", feet(guns_core::v3(w.off[0], 0.0, w.off[1]).length())) };
        let near = if w.touched() { "touched something".into() } else { format!("nearest {}", feet(w.nearest.0)) };
        (format!("{}: {near}, {mark}", GOES[w.go].name), w.kept_the_rule())
    };
    let rows: Vec<_> = b.went.iter().map(row).collect();
    let [yes, menu] = [keys(v.device)[0], if v.device == Device::Remote { "BACK" } else { "MENU" }];
    card(o, "THE RULE IS 25 FEET", &rows, &format!("{yes}: AGAIN      {menu}: SOMETHING ELSE"), k);
}

pub fn who(crew: Crew, device: Device) -> [&'static str; 2] {
    match crew {
        Crew::Drives => ["DRIVE", "Somebody on the ramp tells you where to go."],
        Crew::OnTheRamp => ["STAND ON THE RAMP", "Tell the pilot where to go. He can't see any of it."],
        Crew::Both if device == Device::Keyboard => ["TWO PEOPLE", "Arrows and space drive. A, D, J, I, K and L talk."],
        Crew::Both => ["TWO PEOPLE", "One drives. One talks. Pick up another controller."],
    }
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
    let from = o.mark();
    o.text("BACK UP A C-17", [o.width * 0.5, areas[0][1] - 50.0 * k], Align::Middle, 40.0 * k, WHITE);
    o.shade_since(from, EDGE);
    for (i, [left, top, right, foot]) in areas.into_iter().enumerate() {
        let [name, says] = who(Crew::ALL[i], v.device);
        let lit = i == b.lit;
        o.panel([left, top], [right - left, foot - top], 12.0, faded(CARD, if lit { 1.25 } else { 0.8 }));
        if lit {
            o.line([left + 14.0, top + 22.0 * k], [left + 14.0, foot - 22.0 * k], 6.0, GREEN);
        }
        o.text(name, [left + 40.0 * k, top + 48.0 * k], Align::Left, 28.0 * k, if lit { WHITE } else { QUIET });
        let size = 22.0 * k.min((right - left - 60.0 * k) / Overlay::text_width(says, 22.0));
        o.text(says, [left + 40.0 * k, top + 86.0 * k], Align::Left, size, QUIET);
    }
}
