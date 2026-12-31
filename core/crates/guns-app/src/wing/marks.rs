//! What the display shows of flying beside somebody: where he is, where your place is, how far and how fast,
//! and one line about what to do.

use super::ANSWERED;
use super::join::too_fast;
use crate::camera::View;
use crate::hud::{AMBER, GREEN, Shown, diamond, shows_at};
use guns_core::{Device, V3};
use guns_core::frame::WingPhase;
use guns_core::math::{TAU, remainder, sin};
use guns_core::units::{NM, to_deg, to_ft, to_kt};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// Marks keep within this of the middle of the picture, clear of the numbers at the edges.
const REACH: f32 = 250.0;
/// Once settled, how far he is has been said for long enough after this, seconds.
const SAID: f64 = 5.0;

pub fn draw(o: &mut Overlay, s: &Shown, ink: Ink) {
    let w = &s.frame.wing;
    let Some(lead) = w.lead.and_then(|id| s.frame.jet(id)) else { return };
    let me = &s.frame.player;
    if me.on_ground {
        return;
    }
    let (wide, middle) = (o.width, [o.width * 0.5, HEIGHT * 0.5]);
    // Larger on a phone, and never off the side of it.
    let k = (0.75 * crate::glass::marks(s.glass.as_ref())).max(1.0);
    let [left, _, right, _] = s.glass.as_ref().map_or([24.0, 0.0, wide - 24.0, HEIGHT], |g| g.clear(wide));
    let write = |o: &mut Overlay, words: &str, at: [f32; 2], align: Align, size: f32, ink: Ink| {
        let long = Overlay::figures_width(words, size);
        let from = match align {
            Align::Left => at[0],
            Align::Middle => at[0] - long * 0.5,
            Align::Right => at[0] - long,
        };
        o.figures(words, [from.clamp(left, (right - long).max(left)), at[1]], Align::Left, size, ink);
    };
    let hurry = too_fast(w.distance, w.closing);
    let ink_now = if hurry { AMBER } else { ink };
    let seen = shows_at(s, wide, lead.pos).filter(|p| p[0] > 60.0 && p[0] < wide - 60.0 && p[1] > 60.0 && p[1] < HEIGHT - 60.0);

    let far = if w.distance > 0.5 * NM {
        format!("{:.1} NM", w.distance / NM)
    } else {
        format!("{:.0} FT", (to_ft(w.distance) / 10.0).round() * 10.0)
    };
    let knots = to_kt(w.closing).round();
    let speed = if knots.abs() < 2.0 {
        "HOLDING".to_string()
    } else if knots > 0.0 {
        // What it should be, for as long as that is something to aim at.
        let should = to_kt(w.overtake).round();
        if w.phase == WingPhase::Closing && should >= 5.0 { format!("CLOSING {knots:.0}, BEST {should:.0}") } else { format!("CLOSING {knots:.0}") }
    } else {
        format!("OPENING {:.0}", -knots)
    };
    match seen {
        Some(at) => {
            // Four corners round him while he is small, which fall away as he fills the window.
            let size = (9_000.0 / w.distance.max(1.0)).clamp(16.0, 70.0) as f32;
            if w.distance > 130.0 {
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let corner = [at[0] + x * size, at[1] + y * size];
                    o.line(corner, [corner[0] - x * size * 0.4, corner[1]], 2.0, ink_now);
                    o.line(corner, [corner[0], corner[1] - y * size * 0.4], 2.0, ink_now);
                }
            }
            let below = at[1] + size.max(3_000.0 / w.distance.max(20.0) as f32) + 26.0;
            // In the cockpit the speed and the height hang beside the glass at the height of the horizon. Words
            // about him go under them, not through them.
            let numbers = s.view == View::Cockpit && (middle[1] - 40.0..middle[1] + 84.0).contains(&below);
            let below = if numbers { middle[1] + 108.0 } else { below };
            // And under whatever else is written there.
            let half = 0.5 * Overlay::figures_width("OPENING 100", 19.0 * k);
            let below = (0..8).map(|n| below + 24.0 * k * n as f32).find(|y| o.is_clear([at[0] - half - size, y - 22.0 * k, at[0] + half + size, y + 28.0 * k])).unwrap_or(below);
            if w.settled < SAID {
                // On the side away from the diamond and the circle, which are where the eye should be.
                let marks = shows_at(s, wide, w.place).map_or(at[0], |p| p[0]);
                let (x, align) = if w.distance < 130.0 || (marks - at[0]).abs() > 230.0 {
                    (at[0], Align::Middle)
                } else if marks > at[0] {
                    (at[0] + size, Align::Right)
                } else {
                    (at[0] - size, Align::Left)
                };
                write(o, &far, [x, below], align, 19.0 * k, ink_now);
                write(o, &speed, [x, below + 24.0 * k], align, 15.0 * k, ink_now);
            }
        }
        // Nobody knows where he is, and the display does not either.
        None if w.blind.is_some_and(|t| t < ANSWERED) => {}
        None => {
            // Not in the picture: an arrow at the edge of it says which way to look.
            let round = remainder((lead.pos - me.pos).heading() - me.vel.heading(), TAU);
            let up = (lead.pos.y - me.pos.y) / w.distance.max(1.0);
            let (dx, dy) = (sin(round) as f32, -(up as f32));
            let long = (dx * dx + dy * dy).sqrt().max(0.05);
            let reach = REACH.min(wide * 0.5 - left - 8.0);
            let tip = [middle[0] + dx / long * reach, middle[1] + dy / long * reach * 0.7];
            let (nx, ny) = (dx / long, dy / long);
            for side in [1.0, -1.0] {
                o.line(tip, [tip[0] - nx * 26.0 - ny * 15.0 * side, tip[1] - ny * 26.0 + nx * 15.0 * side], 3.0, GREEN);
            }
            let clock = ((to_deg(round) / 30.0).round() as i32).rem_euclid(12);
            let clock = if clock == 0 { 12 } else { clock };
            // Behind the arrow, clear of its feathers.
            let words = format!("{clock} O'CLOCK");
            let room = 40.0 + Overlay::figures_width(&words, 17.0 * k) * 0.5;
            let toward = [tip[0] - nx * room, tip[1] - ny * 58.0 * k];
            // Up or down from there until neither is on a number.
            let half = room.max(40.0);
            let toward = (0..9)
                .map(|n| [toward[0], toward[1] + 24.0 * k * if n % 2 == 1 { (n + 1) as f32 * 0.5 } else { n as f32 * -0.5 }])
                .find(|t| o.is_clear([t[0] - half, t[1] - 20.0 * k, t[0] + half, t[1] + 26.0 * k]))
                .unwrap_or(toward);
            write(o, &words, toward, Align::Middle, 17.0 * k, GREEN);
            write(o, &far, [toward[0], toward[1] + 22.0 * k], Align::Middle, 15.0 * k, ink);
        }
    }

    if s.settings.help
        && w.phase != WingPhase::Settled
        && w.distance < 1_500.0
        && !w.detour
        && let Some(at) = shows_at(s, wide, w.place).filter(|p| p[0] > 0.0 && p[0] < wide && p[1] > 0.0 && p[1] < HEIGHT)
    {
        // The place itself, growing as you come to it.
        let away = (w.place - s.camera.eye).length().max(8.0);
        diamond(o, at, (1_600.0 / away).clamp(9.0, 46.0) as f32);
    }
    // Where to put the flight-path marker, fading with the rest of the help.
    let strong = if w.phase == WingPhase::Settled { w.help } else { w.help.max(0.35) };
    if s.settings.help
        && strong > 0.05
        && w.distance < 6_000.0
        && w.cue != V3::ZERO
        && let Some(at) = shows_at(s, wide, me.pos + w.cue * 2_000.0).filter(|p| p[0] > 60.0 && p[0] < wide - 60.0 && p[1] > 60.0 && p[1] < HEIGHT - 60.0)
    {
        o.ring(at, 9.0, 2.0, [GREEN[0], GREEN[1], GREEN[2], GREEN[3] * strong]);
    }
}

/// Where the leader is from the player, as he would say it: "two o'clock, three miles, a thousand feet above you".
pub fn where_he_is(frame: &guns_core::Frame) -> String {
    const HOURS: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    let me = &frame.player;
    let Some(him) = frame.wing.lead.and_then(|id| frame.jet(id)) else { return String::new() };
    let to = him.pos - me.pos;
    let clock = (to_deg(remainder(to.heading() - me.vel.heading(), TAU)) / 30.0).round() as i32;
    let miles = (to.length() / NM).round().max(1.0) as usize;
    let far = if miles == 1 { "one mile".into() } else { format!("{} miles", HOURS.get(miles).copied().map_or(miles.to_string(), String::from)) };
    let feet = (to_ft(to.y) / 500.0).round() * 500.0;
    let high = if feet.abs() < 500.0 { String::new() } else { format!(", {:.0} feet {}", feet.abs(), if feet > 0.0 { "high" } else { "low" }) };
    format!("{} o'clock, {far}{high}", HOURS[clock.rem_euclid(12) as usize])
}

/// What to do next.
pub fn advice(s: &Shown) -> Option<(String, Ink)> {
    let w = &s.frame.wing;
    w.lead?;
    let say = |words: &str| Some((words.to_string(), GREEN));
    let warn = |words: &str| Some((words.to_string(), AMBER));
    if w.avoiding {
        return warn("TOO CLOSE: THE JET IS TURNING AWAY");
    }
    if w.broke.is_some_and(|t| t < 6.0) {
        return warn("HE BROKE AWAY FROM YOU. JOIN AGAIN");
    }
    match w.crossing {
        1 => return say("DOWN AND BACK, UNDER HIS TAIL"),
        2 => return say("ACROSS, AT A WALK"),
        3 => return say("UP INTO PLACE"),
        _ => {}
    }
    let turning = s.frame.jet(w.lead?).is_some_and(|him| him.att.heading_pitch_bank().2.abs() > 0.25);
    match w.phase {
        WingPhase::Apart => say("TURN TOWARD HIM"),
        WingPhase::Closing if too_fast(w.distance, w.closing) => warn("SLOW DOWN: CLOSING TOO FAST"),
        WingPhase::Closing if w.power > 0.12 => say("MORE POWER"),
        WingPhase::Closing if w.power < -0.12 => say("LESS POWER"),
        WingPhase::Closing if w.distance > 500.0 && turning => say("FLY TO THE CIRCLE, INSIDE HIS TURN"),
        WingPhase::Closing if w.distance > 500.0 => say("FLY TO THE CIRCLE. CATCH UP SLOWLY"),
        WingPhase::Closing if w.distance < 90.0 => say("HIS WING TIP JUST UNDER HIS CANOPY"),
        WingPhase::Closing => say("EASE INTO THE DIAMOND"),
        WingPhase::Overshot if turning => warn("GONE PAST: LOW, WINGS LEVEL, POWER BACK"),
        WingPhase::Overshot => warn("GONE PAST: LOW, POWER BACK, STAY OUT"),
        WingPhase::Lost if w.blind.is_some_and(|t| t < ANSWERED) => {
            let side = remainder(w.cue.heading() - s.frame.player.vel.heading(), TAU);
            warn(if side < -0.1 {
                "BLIND: TURN LEFT, AWAY FROM HIM"
            } else if side > 0.1 {
                "BLIND: TURN RIGHT, AWAY FROM HIM"
            } else {
                "BLIND: HOLD THIS AND WAIT"
            })
        },
        WingPhase::Lost => say(&format!("HE SEES YOU. {}", where_he_is(s.frame).to_uppercase())),
        WingPhase::Settled if w.settled < 5.0 => say("THAT IS IT. HOLD IT THERE"),
        WingPhase::Settled if s.device == Device::Remote && w.distance > 40.0 && w.settled < 20.0 => {
            say("MIDDLE: MOVE IN CLOSER")
        }
        WingPhase::Settled => None,
    }
}
