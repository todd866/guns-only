//! Draws the page of settings: what is used on the first page, the rest of it behind MORE, and the part for what is
//! being played behind IN THIS GAME. The credits are the last line.

use crate::menu::Choice;
use crate::sheet;
use crate::camera::View;
use crate::comfort::{Desk, Moving, Reach, Row};
use crate::gaze::{Into, degrees};
use crate::safety::PullUp;
use crate::remote::End;
use crate::settings::Settings;
use guns_core::Device;
use guns_flight::Handling;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.68, 0.78, 1.0];

const TOP: f32 = 160.0;
const STEP: f32 = 58.0;

/// Every line: what it is called, what it is set to, and a word about it.
pub fn lines(desk: &Desk, settings: &Settings, device: Device) -> Vec<(&'static str, String, &'static str)> {
    let c = &settings.comfort;
    let on = |b: bool, yes: &'static str, no: &'static str| if b { yes } else { no };
    desk.rows(c, device)
        .iter()
        .map(|row| match row {
            Row::Done => ("BACK TO THE MENU", String::new(), ""),
            Row::Back => ("BACK", String::new(), "TO WHAT IS USED"),
            Row::More => ("MORE", String::new(), "WHAT IS SELDOM USED"),
            Row::View if desk.fight => {
                let (value, hint) = match settings.view {
                    View::Chase => ("CHASE".to_owned(), "PRESS FOR HUD"),
                    View::Cockpit => {
                        let width = degrees(settings.width.unwrap_or(desk.usual.1));
                        if settings.fight_cockpit {
                            (format!("COCKPIT, {width}"), "PRESS FOR CHASE. LEFT AND RIGHT ADJUST VIEW WIDTH")
                        } else {
                            (format!("HUD, {width}"), "PRESS FOR COCKPIT. LEFT AND RIGHT ADJUST VIEW WIDTH")
                        }
                    }
                };
                ("VIEW", value, if device == Device::Touch { "" } else { hint })
            }
            Row::View => (
                "VIEW",
                match settings.view {
                    View::Cockpit => format!("FROM THE SEAT, {}", degrees(settings.width.unwrap_or(desk.usual.1))),
                    View::Chase => "FROM OUTSIDE".to_owned(),
                },
                match (device, settings.view) {
                    (_, View::Chase) => "A PRESS: BACK TO THE SEAT",
                    (Device::Touch, _) => "",
                    _ => "A PRESS: THE OTHER. LEFT AND RIGHT: HOW WIDE",
                },
            ),
            Row::Hud => (
                "HUD LIGHT", format!("{}%", settings.hud * 10),
                match device {
                    Device::Keyboard | Device::None => "LEFT OR RIGHT TO ADJUST. BRACKET KEYS IN FLIGHT. PRESS TO RESET",
                    Device::Touch => "",
                    _ => "LEFT TO DIM, RIGHT TO BRIGHTEN. PRESS TO RESET",
                },
            ),
            Row::Sound => (
                "SOUND",
                if settings.sound { format!("{}%", settings.volume as u32 * 10) } else { "OFF".to_owned() },
                // On glass a finger has no left and right: the two ends of the line are quieter and louder.
                match device {
                    Device::Touch if settings.sound => "THE ENDS OF THE LINE: QUIETER AND LOUDER",
                    Device::Touch => "A PRESS: ON",
                    _ => "A PRESS: ON OR OFF. LEFT AND RIGHT: QUIETER AND LOUDER",
                },
            ),
            Row::Controls => ("WHAT EVERYTHING DOES", String::new(), "THE CONTROLS, ON ONE CARD"),
            Row::Coach => {
                ("COACHING", on(settings.help, "ON", "OFF").to_owned(), "MARKS, ADVICE AND LESSONS. IT NEVER CHANGES HOW ANYTHING FLIES")
            }
            Row::Text => ("TEXT", on(c.large, "LARGE", "NORMAL").to_owned(), ""),
            Row::Units => ("UNITS", on(c.metric, "KM/H AND METRES", "KNOTS AND FEET").to_owned(), "PEOPLE ON THE RADIO STILL SAY FEET"),
            Row::Sight => ("G DIMS YOUR SIGHT", on(settings.sight, "ON", "OFF").to_owned(), "TOO MUCH FOR TOO LONG AND YOU PASS OUT"),
            Row::Look => (
                "LOOK INTO TURNS",
                match settings.look.unwrap_or(desk.usual.0) {
                    Into::Off => "OFF",
                    Into::Some => "SOME",
                    Into::Full => "FULL",
                }
                .to_owned(),
                "YOUR HEAD GOES WHERE THE JET IS GOING. YOUR OWN LOOK COMES FIRST",
            ),
            Row::PodLook => (
                "POD LOOK SPEED",
                format!("{}%", (settings.pod_look_scale() * 100.0).round() as u32),
                "LEFT AND RIGHT: SLOWER OR FASTER FOR THE MINE POD",
            ),
            Row::PullUp => (
                "GROUND PULL-UP",
                on(settings.pull_up == PullUp::Late, "LATE", "OFF").to_owned(),
                match device {
                    _ if settings.pull_up == PullUp::Off => "NOTHING STOPS YOU",
                    Device::Pad if !settings.easy && !c.moved() => "AT THE LAST MOMENT. HOLD X TO KEEP IT OFF",
                    Device::Keyboard | Device::None if !settings.easy && !c.moved() && c.reach == Reach::Both => "AT THE LAST MOMENT. HOLD SPACE TO KEEP IT OFF",
                    _ => "ONLY AT THE LAST MOMENT",
                },
            ),
            Row::Radio => ("TRUCK RADIO, IN WORDS", on(settings.captions, "ON", "OFF").to_owned(), "WHAT IT SAYS, WRITTEN SMALL"),
            Row::Climb => ("TO CLIMB", on(c.up, "PUSH UP", "PULL BACK").to_owned(), "A REAL STICK IS PULLED BACK"),
            Row::Easy => ("EASY FLYING", on(settings.easy, "ON", "OFF").to_owned(), "ON: LEAN TO TURN. LET GO AND IT FLIES LEVEL"),
            Row::Ring => ("REMOTE, WHILE YOU PLAY", on(c.ring == End::Left, "RING ON THE LEFT", "RING ON THE RIGHT").to_owned(), "HELD SIDEWAYS. UPRIGHT IN THE MENUS"),
            Row::Faces => ("SWAP A AND B, X AND Y", on(c.turned, "YES", "NO").to_owned(), "IF THE NEAR ONE OF THE FOUR DOES NOT CHOOSE. FOR THIS KIND OF CONTROLLER"),
            Row::Hands => (
                "HANDS",
                match c.reach {
                    Reach::Both => "BOTH",
                    Reach::Left => "LEFT ONLY",
                    Reach::Right => "RIGHT ONLY",
                }
                .to_owned(),
                match (device, c.reach) {
                    (_, Reach::Both) => "ONE HAND CAN DO ALL OF IT, IF YOU LIKE",
                    (Device::Pad, Reach::Left) => "STICK FLIES, CLICK IT TO LOOK. LB FASTER, LT SLOWER",
                    (Device::Pad, Reach::Right) => "STICK FLIES, CLICK IT TO LOOK. RB FASTER, RT SLOWER, Ⓨ WHEELS",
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
                }
                .to_owned(),
                "THE TWO CHANGE PLACES",
            ),
            Row::PutBack => ("BUTTONS", "PUT THEM ALL BACK".to_owned(), ""),
            Row::Trips => ("ALL TRIPS", String::new(), ""),
            Row::Game => ("IN THIS GAME", String::new(), "WHAT WAS ON THE PAUSE MENU FOR IT"),
            Row::Credits => ("CREDITS", String::new(), "WHOSE IT IS, AND WHAT WAS USED TO MAKE IT"),
            Row::Kept => ("", String::new(), ""),
            Row::Handling => (
                "FLIGHT MODEL",
                on(settings.handling == Handling::Corrected, "CORRECTED", "ORIGINAL").to_owned(),
                "ORIGINAL IS THE OLD GAME'S",
            ),
        })
        .collect()
}

/// The lines of the page that is open: what each is called, and what it is set to. `named` says what a line of the part
/// for what is being played is called: it is a line of the pause page, and knows what is flown or driven.
pub fn page(desk: &Desk, settings: &Settings, device: Device, named: &dyn Fn(Choice) -> String) -> Vec<(String, String)> {
    if desk.game {
        let mut rows = vec![("BACK TO THE SETTINGS".to_owned(), String::new())];
        rows.extend((0..desk.lines).map(|i| (named(desk.kept[i]), String::new())));
        if desk.trips { rows.push(("ALL TRIPS".into(), String::new())); }
        return rows;
    }
    lines(desk, settings, device).into_iter().map(|(name, value, _)| (name.to_owned(), value)).collect()
}

/// A word about the line that is lit, if it has one.
pub fn hint(desk: &Desk, settings: &Settings, device: Device) -> &'static str {
    if desk.game { return ""; }
    lines(desk, settings, device).get(desk.item).map_or("", |(_, _, about)| *about)
}

pub fn draw(o: &mut Overlay, desk: &Desk, settings: &Settings, device: Device, named: &dyn Fn(Choice) -> String) {
    let rows = page(desk, settings, device, named);
    let centre = o.width * 0.5;
    // As wide as a television's page, and no wider than a narrow window less its margins: everything across scales with it.
    let k = ((o.width - 48.0) / 1_160.0).min(1.0);
    let wide = 1_060.0 * k;
    let step = STEP.min((HEIGHT - TOP - 140.0) / rows.len() as f32);
    // The card ends a little under the line of the hint, and no further.
    sheet::card(o, [centre - wide * 0.5, TOP - 70.0], [wide, step * rows.len() as f32 + 150.0]);
    for (i, (name, value)) in rows.iter().enumerate() {
        let y = TOP + i as f32 * step + 12.0;
        // The row that is lit is gold, as on every page, with dark words on it.
        let area = [centre - 520.0 * k, y - step * 0.5 + 4.0, centre + 520.0 * k, y + step * 0.5 - 4.0];
        let ink = sheet::row(o, area, i == desk.item);
        let ink = if i == desk.item { ink } else { QUIET };
        let stand = sheet::middle(area, 26.0 * k);
        // A long name is made smaller to leave the room its value takes; never larger than the page's words.
        let room = 940.0 * k - Overlay::text_width(value, 26.0 * k);
        let size = 26.0 * k * (room / Overlay::text_width(name, 26.0 * k).max(1.0)).min(1.0);
        o.text(name, [centre - 462.0 * k, stand], Align::Left, size, ink);
        o.text(value, [centre + 490.0 * k, stand], Align::Right, 26.0 * k, ink);
    }
    // On its own line under the list, whatever the length of it.
    let hint = hint(desk, settings, device);
    let foot = TOP + rows.len() as f32 * step + 40.0;
    let size = (22.0 * k).min((wide - 80.0 * k) / Overlay::text_width(hint, 1.0).max(1.0));
    o.text(hint, [centre, foot.min(HEIGHT - 60.0)], Align::Middle, size, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comfort::{Comfort, MOST_KEPT};

    const KEEP: [Choice; 8] = [Choice::Radio, Choice::Else, Choice::Steer, Choice::View, Choice::Players, Choice::KnockItOff, Choice::HudScales, Choice::Mail];

    /// The first page says what is used, in nine lines; the rest is behind MORE.
    #[test]
    fn the_first_page_is_what_is_used() {
        for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
            let settings = Settings::default();
            let first: Vec<_> = lines(&Desk::default(), &settings, device).into_iter().map(|(name, _, _)| name).collect();
            // The credits are the last line, and there is no part for a game when nothing is being played.
            let used = ["BACK TO THE MENU", "VIEW", "SOUND", "WHAT EVERYTHING DOES", "COACHING", "TEXT", "UNITS", "MORE", "CREDITS"];
            assert_eq!(first, used, "{device:?}");
            let in_game = lines(&Desk::default().keep([Choice::Radio]), &settings, device);
            assert_eq!(in_game[7].0, "IN THIS GAME", "{device:?}");
            assert_eq!((in_game[..7].iter().map(|l| l.0).collect::<Vec<_>>(), in_game[8..].iter().map(|l| l.0).collect::<Vec<_>>()), (used[..7].to_vec(), used[7..].to_vec()), "{device:?}");
            let rest: Vec<_> = lines(&Desk { more: true, ..Default::default() }, &settings, device).into_iter().map(|(name, _, _)| name).collect();
            assert_eq!(rest[0], "BACK", "{device:?}");
            for name in [if device == Device::Remote { "REMOTE, WHILE YOU PLAY" } else { "EASY FLYING" }, "LOOK INTO TURNS", "GROUND PULL-UP", "FLIGHT MODEL", "G DIMS YOUR SIGHT"] {
                assert!(rest.contains(&name), "{device:?} {name}");
            }
            for old in ["I ALREADY FLY", "MARKS AND ADVICE", "COACHING"] {
                assert!(!rest.contains(&old), "{device:?} {old}");
            }
        }
    }

    /// Every line says what it is set to: nothing is left blank that has a setting.
    #[test]
    fn every_line_that_is_a_setting_says_what_it_is_set_to() {
        for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
            for more in [false, true] {
                for (name, value, _) in lines(&Desk { more, ..Default::default() }, &Settings::default(), device) {
                    // What is a press and not a setting, and the two whose setting is that they are large or not.
                    let plain = ["BACK TO THE MENU", "BACK", "MORE", "WHAT EVERYTHING DOES", "TEXT", "MOVE A BUTTON", "IN THIS GAME", "MAIN MENU", "CREDITS", "END FLIGHT"];
                    assert!(plain.contains(&name) || !value.is_empty(), "{device:?} {name}");
                }
            }
        }
        let wide = Settings { width: Some(66), volume: 7, ..Default::default() };
        assert_eq!(lines(&Desk::default(), &wide, Device::Pad)[1].1, "FROM THE SEAT, 66 DEGREES");
        assert_eq!(lines(&Desk::default(), &wide, Device::Pad)[2].1, "70%");
        let quiet = Settings { sound: false, ..Default::default() };
        assert_eq!(lines(&Desk::default(), &quiet, Device::Pad)[2].1, "OFF");
    }

    #[test]
    fn every_line_of_the_page_fits() {
        // A television's page, and a window narrower than some phones are tall.
        for display in [(1280, 960), (1920, 1080), (390, 844), (320, 568)] {
            for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
                for reach in [Reach::Both, Reach::Left, Reach::Right] {
                    let mut comfort = Comfort { reach, metric: true, ..Default::default() };
                    comfort.swap(crate::comfort::Kind::Key, 1, 2);
                    let settings = Settings { comfort, help: false, ..Default::default() };
                    let named = |c: Choice| format!("{c:?} A LINE LONG ENOUGH TO HAVE TO BE MADE SMALLER TO FIT");
                    // With nothing behind IN THIS GAME, with one line behind it, and with as many as there can be.
                    for kept in [0, 1, MOST_KEPT] {
                        let kept = (0..kept).map(|i| KEEP[i % KEEP.len()]);
                        let first = Desk { moving: Moving::Where(crate::comfort::Kind::Key, 1), ..Default::default() }.keep(kept);
                        assert_eq!(first.rows(&settings.comfort, device).len(), 9 + usize::from(first.has_game()), "{display:?}");
                        for (page, open) in [("used", first), ("more", Desk { more: true, ..first }), ("game", first.into_game())] {
                            let how_many = open.rows(&settings.comfort, device).len();
                            assert!(how_many >= 9 || page == "game", "{display:?} {page}");
                            for item in 0..how_many {
                                let mut o = Overlay::new(display);
                                draw(&mut o, &Desk { item, ..open }, &settings, device, &named);
                                let [l, t, r, b] = o.bounds();
                                assert!(l >= 0.0 && t >= 0.0 && r <= o.width && b <= HEIGHT, "{display:?} {device:?} {page} {item}: {:?}", o.bounds());
                            }
                        }
                    }
                }
            }
        }
    }
}
