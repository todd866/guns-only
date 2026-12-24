//! Draws the page of help, text, units and buttons.

use crate::comfort::{Desk, Moving, Reach, Row};
use crate::gaze::{Into, degrees};
use crate::safety::PullUp;
use crate::settings::Settings;
use crate::teach::Known;
use guns_core::Device;
use guns_flight::Handling;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.68, 0.78, 1.0];
const LIT: Ink = [0.10, 1.0, 0.22, 0.95];
const CARD: Ink = [0.004, 0.010, 0.020, 0.82];

const TOP: f32 = 160.0;
const STEP: f32 = 58.0;

/// Every line: what it is called, what it is set to, and a word about it.
pub fn lines(desk: &Desk, settings: &Settings, known: &Known, device: Device) -> Vec<(&'static str, &'static str, &'static str)> {
    let c = &settings.comfort;
    let on = |b: bool, yes: &'static str, no: &'static str| if b { yes } else { no };
    Desk::rows(c, device, settings.help)
        .iter()
        .map(|row| match row {
            Row::Done => ("BACK TO THE MENU", "", ""),
            Row::Pilot => ("I ALREADY FLY", on(known.pilot, "YES", "NO"), "YES: EVERY INSTRUMENT, PLAIN CONTROLS, AND NOBODY EXPLAINS"),
            Row::Easy => ("EASY FLYING", on(settings.easy, "ON", "OFF"), "ON: LEAN TO TURN. LET GO AND IT FLIES LEVEL"),
            Row::Help => ("MARKS AND ADVICE", on(settings.help, "ON", "OFF"), ""),
            Row::Text => ("TEXT", on(c.large, "LARGE", "NORMAL"), ""),
            Row::Sight => ("G DIMS YOUR SIGHT", on(settings.sight, "ON", "OFF"), "TOO MUCH FOR TOO LONG AND YOU PASS OUT"),
            Row::Look => (
                "LOOK INTO TURNS",
                match settings.look.unwrap_or(desk.usual.0) {
                    Into::Off => "OFF",
                    Into::Some => "SOME",
                    Into::Full => "FULL",
                },
                "YOUR HEAD GOES WHERE THE JET IS GOING. YOUR OWN LOOK COMES FIRST",
            ),
            Row::Width => ("WIDTH OF THE VIEW", degrees(settings.width.unwrap_or(desk.usual.1)), "FROM THE SEAT. LEFT AND RIGHT CHANGE IT"),
            Row::PullUp => (
                "GROUND PULL-UP",
                on(settings.pull_up == PullUp::Late, "LATE", "OFF"),
                match device {
                    _ if settings.pull_up == PullUp::Off => "NOTHING STOPS YOU",
                    Device::Pad if !settings.easy && !c.moved() => "AT THE LAST MOMENT. HOLD X TO KEEP IT OFF",
                    Device::Keyboard | Device::None if !settings.easy && !c.moved() && c.reach == Reach::Both => "AT THE LAST MOMENT. HOLD SPACE TO KEEP IT OFF",
                    _ => "ONLY AT THE LAST MOMENT",
                },
            ),
            Row::Radio => ("TRUCK RADIO, IN WORDS", on(settings.captions, "ON", "OFF"), "WHAT IT SAYS, WRITTEN SMALL"),
            Row::Units => ("UNITS", on(c.metric, "KM/H AND METRES", "KNOTS AND FEET"), "PEOPLE IN THE STORY STILL SAY FEET"),
            Row::Climb => ("TO CLIMB", on(c.up, "PUSH UP", "PULL BACK"), "A REAL STICK IS PULLED BACK"),
            Row::Hands => (
                "HANDS",
                match c.reach {
                    Reach::Both => "BOTH",
                    Reach::Left => "LEFT ONLY",
                    Reach::Right => "RIGHT ONLY",
                },
                match (device, c.reach) {
                    (_, Reach::Both) => "ONE HAND CAN DO ALL OF IT, IF YOU LIKE",
                    (Device::Pad, Reach::Left) => "STICK FLIES, CLICK IT TO LOOK. LB FASTER, LT SLOWER",
                    (Device::Pad, Reach::Right) => "STICK FLIES, CLICK IT TO LOOK. RB FASTER, RT SLOWER, Y WHEELS",
                    (_, Reach::Left) => "W A S D FLY. T, G: SPEED. R: WHEELS. HOLD SPACE TO LOOK",
                    (_, Reach::Right) => "ARROWS FLY. P, L: SPEED. K: WHEELS. HOLD ENTER TO LOOK",
                },
            ),
            Row::Move => (
                "MOVE A BUTTON",
                match desk.moving {
                    Moving::No => "",
                    Moving::Which => "PRESS THE ONE TO MOVE",
                    Moving::Where(..) => "NOW PRESS ITS NEW PLACE",
                },
                "THE TWO CHANGE PLACES",
            ),
            Row::PutBack => ("BUTTONS", "PUT THEM ALL BACK", ""),
            Row::Controls => ("WHAT EVERYTHING DOES", "", "THE CONTROLS, ON ONE CARD"),
            Row::Handling => (
                "FLIGHT MODEL",
                on(settings.handling == Handling::Corrected, "CORRECTED", "ORIGINAL"),
                "ORIGINAL IS THE OLD GAME'S",
            ),
        })
        .collect()
}

pub fn draw(o: &mut Overlay, desk: &Desk, settings: &Settings, known: &Known, device: Device) {
    let rows = lines(desk, settings, known, device);
    let centre = o.width * 0.5;
    let wide = 1_060.0;
    let step = STEP.min((HEIGHT - TOP - 140.0) / rows.len() as f32);
    o.panel([centre - wide * 0.5, TOP - 70.0], [wide, step * rows.len() as f32 + 190.0], 16.0, CARD);
    let mut hint = "";
    for (i, (name, value, about)) in rows.iter().enumerate() {
        let y = TOP + i as f32 * step + 12.0;
        let lit = i == desk.item;
        if lit {
            hint = about;
            o.line([centre - 490.0, y - 24.0], [centre - 490.0, y + 2.0], 6.0, LIT);
        }
        let ink = if lit { WHITE } else { QUIET };
        o.text(name, [centre - 462.0, y], Align::Left, 26.0, ink);
        o.text(value, [centre + 490.0, y], Align::Right, 26.0, ink);
    }
    let foot = TOP + rows.len() as f32 * step + 40.0;
    // On its own line under the list, whatever the length of it.
    let size = 22.0f32.min((wide - 80.0) / Overlay::text_width(hint, 1.0).max(1.0));
    o.text(hint, [centre, foot.min(HEIGHT - 60.0)], Align::Middle, size, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comfort::Comfort;

    #[test]
    fn every_line_of_the_page_fits() {
        for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
            for reach in [Reach::Both, Reach::Left, Reach::Right] {
                let mut comfort = Comfort { reach, metric: true, ..Default::default() };
                comfort.swap(crate::comfort::Kind::Key, 1, 2);
                let settings = Settings { comfort, help: false, ..Default::default() };
                let rows = Desk::rows(&comfort, device, settings.help).len();
                for item in 0..rows {
                    let mut o = Overlay::new((1280, 960));
                    draw(&mut o, &Desk { item, moving: Moving::Where(crate::comfort::Kind::Key, 1), ..Default::default() }, &settings, &Known::default(), device);
                    let [l, t, r, b] = o.bounds();
                    assert!(l >= 0.0 && t >= 0.0 && r <= 1280.0 && b <= 960.0, "{:?}", o.bounds());
                }
            }
        }
    }
}
