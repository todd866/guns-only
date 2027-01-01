//! What the display shows on the ground: the line to follow, who is ahead, and one thing to do next.

use crate::camera::View;
use crate::hud::{AMBER, GREEN, Shown, shows_at};
use crate::taxi::ROOM;
use guns_core::Device;
use guns_core::V3;
use guns_core::frame::{Leg, StartStep};
use guns_core::units::to_ft;
use guns_render::overlay::{HEIGHT, Ink, Overlay};

/// Seconds between one jet's take-off and the next, on dry power.
pub const BETWEEN: f64 = 15.0;

pub fn draw(o: &mut Overlay, s: &Shown, _ink: Ink) {
    let t = &s.frame.taxi;
    if !t.on || !s.settings.help || !matches!(s.frame.start.step, StartStep::None | StartStep::Running) {
        return;
    }
    let wide = o.width;
    // From the cockpit the nearest of it is hidden by the panel.
    let lowest = if s.view == View::Cockpit { 0.74 * HEIGHT } else { HEIGHT };
    let on_screen = |p: V3| shows_at(s, wide, p).filter(|p| p[0] > 0.0 && p[0] < wide && p[1] > 0.0 && p[1] < lowest);
    // Arrow heads on the tarmac, smaller further on, as the line itself is.
    for pair in t.line.windows(2) {
        let way = (pair[1] - pair[0]).unit_or(V3::ZERO);
        let right = V3::UP.cross(way);
        let tip = pair[0] + way * 1.4;
        let wings = [pair[0] - right * 1.5, pair[0] + right * 1.5];
        if let (Some(tip), Some(a), Some(b)) = (on_screen(tip), on_screen(wings[0]), on_screen(wings[1])) {
            o.line(a, tip, 2.6, GREEN);
            o.line(b, tip, 2.6, GREEN);
        }
    }
}

/// How far it is to whoever rolls ahead, on a card like all that is written. Drawn after what shines on the glass, or the card
/// would shine too.
pub fn distance(o: &mut Overlay, s: &Shown) {
    let t = &s.frame.taxi;
    if !t.on || !s.settings.help || !matches!(s.frame.start.step, StartStep::None | StartStep::Running) { return; }
    if let Some(gap) = t.gap.filter(|g| *g < 160.0) {
        let near = gap < ROOM + 8.0;
        // From nose to tail, which is what anybody would call the distance.
        let feet = (to_ft((gap - 19.0).max(0.0)) / 10.0).round() * 10.0;
        crate::sheet::reading(o, [o.width*0.5,324.], 1., &format!("{feet:.0} FT TO HIM"), near);
    }
}

/// What to do next, on the ground with a line to follow, or on the runway behind somebody.
pub fn advice(s: &Shown) -> Option<(String, Ink)> {
    let (t, start) = (&s.frame.taxi, &s.frame.start);
    let button = match s.device {
        Device::Pad => "Ⓐ",
        Device::Remote => "MIDDLE",
        Device::Touch if s.settings.comfort.tilted => "TAP",
        Device::Touch => "TAP +",
        _ => "ENTER",
    };
    let say = |words: String| Some((words, GREEN));
    let warn = |words: &str| Some((words.to_string(), AMBER));
    if !t.on {
        // Behind a leader there is somebody to wait for, and a count to keep.
        if s.frame.approach.leg != Leg::LineUp || s.frame.wing.lead.is_none() {
            return None;
        }
        return match s.frame.wing.since {
            None => say("WAIT FOR HIM TO GO".into()),
            Some(after) if after < BETWEEN => say(format!("LEAVE HIM ROOM. COUNT FIFTEEN: {:.0}", after.floor())),
            Some(_) => None,
        };
    }
    match start.step {
        StartStep::Cold => say(format!("{button}: MAKE THE SIGN TO START")),
        StartStep::Signed if start.refused > 0 => warn("WAIT. A HAND MAY BE IN THERE"),
        StartStep::Signed => say("WAIT FOR THE SIGN TO COME BACK".into()),
        StartStep::Clear => say(format!("{button}: START")),
        StartStep::Turning => say("GIVE IT A MOMENT TO WAKE UP".into()),
        StartStep::Dark => warn("IT HAS ALL GONE DARK. SWITCH IT OFF"),
        StartStep::Counting => say(format!("COUNT TEN, THEN ON AGAIN: {}", start.count)),
        _ if t.on_grass => warn("OFF THE TARMAC. A TRACTOR IS COMING"),
        _ if t.held => warn("HOLD POSITION"),
        _ if t.gap.is_some_and(|g| g < ROOM + 3.0) => say("WAIT BEHIND HIM".into()),
        _ if s.frame.player.vel.length() < 0.5 => say(match s.device {
            Device::Pad => "RT TO GO, LT TO BRAKE, STICK TO STEER",
            Device::Touch if s.settings.comfort.tilted => "LEVER UP TO GO, DOWN TO BRAKE",
            Device::Remote => "MIDDLE: GO",
            Device::Touch => "SLIDE UP TO GO, DOWN TO BRAKE",
            _ => "W TO GO, S TO BRAKE, ARROWS TO STEER",
        }
        .into()),
        _ => None,
    }
}
