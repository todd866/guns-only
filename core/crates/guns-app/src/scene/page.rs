//! What a scene writes over the picture: what is being said, and nothing else that could be looked at instead.
//!
//! The operator's line is the instrument that all of this is flown by. It stands in one place, in the middle and low, and
//! grows as she counts: the last thing said is large and bright, and what came before it is still there to be read.

use super::voice::Voice;
use super::{Scene, auto, hover, snow};
use crate::helo_play::HeloPlay;
use guns_core::Device;
use guns_core::units::{FT, KT};
use crate::helo_view;
use crate::sheet;
use crate::hud::{AMBER, EDGE, GREEN, QUIET, SAFE, Shown, WHITE};
use crate::mission::page::wrapped;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

pub(crate) fn faded(ink: Ink, by: f32) -> Ink {
    [ink[0], ink[1], ink[2], ink[3] * by.clamp(0.0, 1.0)]
}

pub fn draw(o: &mut Overlay, scene: &Scene, s: &Shown) {
    // Large enough for a television across a room, and for a phone at arm's length.
    let k = s.glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75));
    let foot = HEIGHT - s.glass.map_or(76.0, |g| (g.edges[3] + 16.0) * HEIGHT / g.tall.max(1.0));
    let top = operator(o, scene.voice(), k, foot);
    others(o, scene.voice(), k, top - 22.0 * k);
    if let Scene::Hover(h) = scene {
        square(o, h, k);
        if let (Some(practice), Some(play)) = (h.practice.as_deref(), s.helo) {
            lesson(o, practice, play, s, k);
        }
    }
    if let Scene::Snow(n) = scene {
        behind(o, n, s, k);
    }
    if let Scene::Auto(a) = scene {
        rotor(o, a, s, k);
    }
}

/// As few lines as fit, and about as long as each other: no word is left alone on the last.
fn balanced(words: &str, size: f32, wide: f32) -> Vec<String> {
    let mut best = wrapped(words, size, wide);
    let most = best.len();
    for step in 1..=9 {
        let next = wrapped(words, size, wide * (1.0 - 0.055 * step as f32));
        if next.len() > most {
            break;
        }
        best = next;
    }
    best
}

/// Returns the top of what it drew.
pub(crate) fn operator(o: &mut Overlay, voice: &Voice, k: f32, foot: f32) -> f32 {
    let (large, small) = (46.0 * k, 26.0 * k);
    let Some((last, before)) = voice.hers.split_last() else { return foot - large - 44.0 * k };
    let centre = o.width * 0.5;
    let widest = o.width - 40.;
    // A long sentence is a sentence and not a number: smaller, and on as many lines as it needs.
    let short = last.text.len() <= 22;
    let size = if short { large } else { 30.0 * k };
    let lines = balanced(&last.text, size, widest.min(1_150.0 * k) - 80.0);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(0.0, f32::max);
    let gone: String = before.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
    let trail = Overlay::text_width(&gone, small);
    let wide = (broad.max(trail).max(260.0*k)+84.*k).min(widest);
    let row = size * 1.45;
    let tall = 34.0 * k + row * lines.len() as f32 + small * 1.7;
    let top = foot - tall;
    sheet::card(o, [centre-wide*0.5,top], [wide,tall]);
    // What she has already said, quieter, above it: how the gap has been closing.
    let head = if gone.is_empty() { voice.operator().to_string() } else { gone };
    o.text(&head, [centre, top + small * 1.55], Align::Middle, crate::back::page::fit(&head,small,wide-24.), QUIET);
    // Each number arrives like a breath: it is there at once, and settles.
    let fresh = 1.0 - (last.age as f32 / 0.35).clamp(0.0, 1.0);
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre, top + small * 1.7 + 14.0 * k + row * (i as f32 + 0.72)], Align::Middle, size * (1.0 + 0.05 * fresh), WHITE);
    }
    top
}

/// Whoever else is speaking, above her and smaller.
pub(crate) fn others(o: &mut Overlay, voice: &Voice, k: f32, foot: f32) {
    let Some((said, age, left)) = &voice.other else { return };
    let solid = (*age as f32 / 0.2).min(*left as f32 / 0.4).clamp(0.0, 1.0);
    let (centre, size) = (o.width * 0.5, 23.0 * k);
    let lines = balanced(&said.text, size, (o.width - 2.0 * SAFE).min(900.0 * k) - 60.0);
    let broad = lines.iter().map(|l| Overlay::text_width(l, size)).fold(Overlay::text_width(&said.who, size * 0.66), f32::max) + 60.0 * k;
    let tall = size * (1.5 * lines.len() as f32 + 1.7);
    sheet::glass(o, [centre-broad*0.5,foot-tall], [broad,tall], 0.9*solid);
    o.text(&said.who, [centre, foot - tall + size * 1.05], Align::Middle, size * 0.62, faded(QUIET, solid));
    for (i, line) in lines.iter().enumerate() {
        o.text(line, [centre, foot - tall + size * (2.35 + 1.5 * i as f32)], Align::Middle, size, faded(WHITE, solid));
    }
}

/// The square from above, as the people on the sled see it: a guest is not left wondering which way is back.
fn square(o: &mut Overlay, h: &hover::Hover, k: f32) {
    if h.outcome.is_some() || h.t <= 0.0 {
        return;
    }
    let from = o.mark();
    let (half, middle) = (34.0 * k, [o.width - SAFE - 90.0 * k, SAFE + 90.0 * k]);
    let ink = if h.is_inside() { GREEN } else { AMBER };
    for i in 0..4 {
        let corner = |i: usize| [middle[0] + if i % 4 < 2 { half } else { -half }, middle[1] + if (i + 1) % 4 < 2 { half } else { -half }];
        o.line(corner(i), corner(i + 1), 2.4 * k, ink);
    }
    let scale = half / hover::HALF as f32;
    let most = 78.0 * k;
    let at = [middle[0] + (h.off[1] as f32 * scale).clamp(-most, most), middle[1] - (h.off[0] as f32 * scale).clamp(-most, most)];
    o.ring(at, 5.0 * k, 6.0 * k, WHITE);
    let count = match h.practice.as_ref().and_then(|p| p.wanted()) {
        Some(wanted) => format!("{:.0} OF {wanted:.0}", h.inside.floor()),
        _ => format!("{:.0}", h.inside.floor()),
    };
    o.text(&count, [middle[0], middle[1] + 118.0 * k], Align::Middle, 30.0 * k, WHITE);
    o.shade_since(from, EDGE);
}

/// The hover practice: what the instructor has, in his words and in the colour of his controls; what is being asked; and the
/// controls themselves on the cross.
fn lesson(o: &mut Overlay, practice: &hover::Practice, play: &HeloPlay, s: &Shown, k: f32) {
    let from = o.mark();
    let at = if s.glass.is_some() { [SAFE + 70.0, SAFE + 168.0] } else { [SAFE + 110.0, HEIGHT - SAFE - 54.0] };
    let whose = practice.instructor().map(|words| (words, practice.holding().rest()));
    helo_view::cross(o, at, k, &play.flight, play.hands.middle(), whose);

    let words = match practice.asks(s.device) {
        Some((words, _)) if !words.is_empty() => Some(words),
        _ if practice.lesson == super::practice::DOWN => Some("LAND IT WHEN YOU LIKE"),
        _ => None,
    };
    o.shade_since(from, EDGE);
    if let Some(words) = words.filter(|_| practice.t < 6.) {
        instruction(o, s, words, k);
    }
}

fn instruction(o: &mut Overlay, s: &Shown, words: &str, k: f32) {
    if words.is_empty() || s.helo.and_then(|h| h.scene.as_ref()).is_some_and(|scene| {
        let voice = scene.voice();
        !voice.hers.is_empty() || voice.other.is_some()
    }) { return; }
    if let Some((on,action)) = words.split_once(": ") {
        let touch = on.to_string()+" "+action;
        let pair = if s.glass.is_some() { ("",touch.as_str()) } else { (on,action) };
        let y = if s.glass.is_some() { 830. } else { 943. };
        o.where_clear(|o| sheet::keys(o, o.width*0.5,y,o.width-48.,k,&[pair]));
    } else {
        sheet::cue(o,words,false,k);
    }
}

/// The helicopter from the side, and how far along it its own snow has come; the speed that keeps it there, and the feet
/// under the wheels. And, the first time down, what the hands do.
fn behind(o: &mut Overlay, n: &snow::Snow, s: &Shown, k: f32) {
    if n.part != snow::Part::Final && n.part != snow::Part::Settle {
        return;
    }
    let from = o.mark();
    let (metre, middle) = (7.0 * k, [o.width - SAFE - 100.0 * k, SAFE + 60.0 * k]);
    let x = |m: f32| middle[0] + m * metre;
    // Tail to nose, the fin, the cabin and the rotor over it.
    let ink = if n.front as f32 > 6.0 { AMBER } else { WHITE };
    o.line([x(-10.0), middle[1]], [x(-2.0), middle[1] + 6.0 * k], 3.0 * k, ink);
    o.line([x(-10.0), middle[1]], [x(-11.0), middle[1] - 14.0 * k], 3.0 * k, ink);
    o.line([x(-2.0), middle[1] + 7.0 * k], [x(4.5), middle[1] + 7.0 * k], 13.0 * k, ink);
    o.line([x(-7.5), middle[1] - 13.0 * k], [x(7.5), middle[1] - 13.0 * k], 1.6 * k, ink);
    let front = (n.front as f32).clamp(-15.0, 9.0);
    if s.frame.player.surfaces.rotors.snow > 0.08 {
        for i in 0..7 {
            let back = i as f32 * 0.9;
            let solid = (1.0 - 0.11 * i as f32) * 0.62;
            if front - back > -15.5 {
                o.line([x(front - back), middle[1] - 9.0 * k], [x(front - back), middle[1] + 20.0 * k], 0.75 * metre, [0.86, 0.91, 1.0, solid]);
            }
        }
    }
    let jet = &s.frame.player;
    let (speed, unit) = if s.settings.comfort.metric { (jet.vel.flat().length() * 3.6, "KM/H") } else { (jet.vel.flat().length() / KT, "KT") };
    o.text(&format!("{speed:.0} {unit}"), [middle[0], middle[1] + 58.0 * k], Align::Middle, 24.0 * k, WHITE);
    let high = if s.settings.comfort.metric { format!("{:.0} M", n.height.max(0.0)) } else { format!("{:.0} FT", (n.height / FT).max(0.0)) };
    o.text(&high, [middle[0], middle[1] + 92.0 * k], Align::Middle, 24.0 * k, WHITE);
    if n.t < 6. && n.clearing == 0 && n.all < 3 && n.part == snow::Part::Final {
        let [slow, up] = match s.device {
            Device::Pad => ["LEFT STICK BACK: SLOWER", "RIGHT STICK UP: GO AROUND"],
            Device::Touch if s.helo.is_some_and(|h| h.hands.tilted) => ["TILT BACK: SLOWER", "LEVER UP: GO AROUND"],
            Device::Touch => ["THUMB DOWN: SLOWER", "+: GO AROUND"],
            Device::Remote => ["RING TOWARD YOU: SLOWER", "MIDDLE: GO AROUND"],
            _ => ["DOWN ARROW: SLOWER", "W: GO AROUND"],
        };
        instruction(o, s, if n.front > 6. { up } else { slow }, k);
    }
    o.shade_since(from, EDGE);
}

/// The rotor's speed on a bar with its green in the middle, for whoever looks as well as listens; speed and height; whether
/// there are engines; and how the last go came out.
fn rotor(o: &mut Overlay, a: &auto::Auto, s: &Shown, k: f32) {
    let from = o.mark();
    let metric = s.settings.comfort.metric;
    let (half, middle) = (95.0 * k, [o.width - SAFE - 105.0 * k, SAFE + 44.0 * k]);
    // From 80 to 120 percent.
    let x = |r: f64| middle[0] + half * (((r - 1.0) / 0.20).clamp(-1.0, 1.0) as f32);
    o.line([x(0.8), middle[1]], [x(1.2), middle[1]], 3.0 * k, QUIET);
    o.line([x(auto::GREEN[0]), middle[1]], [x(auto::GREEN[1]), middle[1]], 10.0 * k, GREEN);
    let low = a.rotor < auto::GREEN[0];
    o.line([x(a.rotor), middle[1] - 15.0 * k], [x(a.rotor), middle[1] + 15.0 * k], 5.0 * k, if low { AMBER } else { WHITE });
    o.text("ROTOR", [middle[0], middle[1] + 36.0 * k], Align::Middle, 15.0 * k, QUIET);
    let speed = s.frame.player.vel.flat().length();
    let words = if metric { [format!("{:.0} KM/H", speed * 3.6), format!("{:.0} M", (a.height * FT).max(0.0))] } else { [format!("{:.0} KT", speed / KT), format!("{:.0} FT", a.height.max(0.0))] };
    for (i, w) in words.iter().enumerate() {
        o.text(w, [middle[0], middle[1] + (74.0 + 34.0 * i as f32) * k], Align::Middle, 24.0 * k, WHITE);
    }
    o.shade_since(from, EDGE);
    if a.is_real() {
        sheet::reading(o, [middle[0],middle[1]+158.*k], k, "NO ENGINES", true);
    }
    if let (auto::Part::Done, Some(e)) = (a.part, a.stopped) {
        let far = |feet: f64| if metric { format!("{:.0} M", feet * FT) } else { format!("{feet:.0} FT") };
        let speed = if metric { format!("{:.0} KM/H", e.knots * KT * 3.6) } else { format!("{:.0} KT", e.knots) };
        let words = if a.is_real() { format!("{speed} AT THE END") } else { format!("STOPPED AT {}   {speed}", far(e.height)) };
        sheet::cue(o, &words, false, k);
        if auto::ROUNDS[a.round].marked {
            sheet::reading(o, [o.width*0.5,320.], k, &format!("{} FROM THE MARK",far(e.away)),false);
        }
    } else if a.shown && a.t < 6. {
        instruction(o,s,"WATCH, AND LISTEN",k);
    } else if !a.shown && a.t < 6. && a.round < 2 && a.part != auto::Part::Done {
        let [lever, back] = match s.device {
            // The lever is moved with the right stick: down for it to go down, and up to pull.
            Device::Pad => ["RIGHT STICK", "LEFT STICK BACK"],
            Device::Touch if s.helo.is_some_and(|h| h.hands.tilted) => ["LEVER", "TILT BACK"],
            Device::Touch => ["+", "THUMB DOWN"],
            Device::Remote => ["MIDDLE", "RING TOWARD YOU"],
            _ => ["W", "DOWN ARROW"],
        };
        let words = match a.part {
            auto::Part::Ready if s.device == Device::Pad => "RIGHT STICK DOWN: LEVER DOWN".into(),
            auto::Part::Ready => format!("{lever}: LEVER DOWN"),
            auto::Part::Fall => format!("{back}: AT 110 FEET"),
            auto::Part::Flare if s.device == Device::Pad => "RIGHT STICK UP: PULL".into(),
            auto::Part::Flare => format!("{lever}: PULL"),
            _ => String::new(),
        };
        instruction(o,s,&words,k);
    }
}
