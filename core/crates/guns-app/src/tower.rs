//! The tower, and what a pilot says to it on the way round the circuit. The words are in tower.txt.
//!
//! It is told how the flight goes and says who speaks. It draws nothing, marks nothing and knows of no mission. A pilot who
//! never presses anything is spoken for, a little late.

use guns_core::frame::Leg;
use std::collections::VecDeque;

const SCRIPT: &str = include_str!("tower.txt");

/// Seconds before the first words, and between one line and the next.
const FIRST: f64 = 1.0;
const BREATH: f64 = 0.5;
/// Seconds that a line stays, and more for each letter.
const LEAST: f64 = 1.3;
const LETTER: f64 = 0.045;
/// Seconds that a pilot has to say something: for initial, before being asked again; and then before it is said for them.
const ASKED: f64 = 7.0;
const SPOKEN_FOR: f64 = 4.0;
/// Seconds on base or final with no word of the wheels before the tower asks.
const WHEELS: f64 = 6.0;

/// What the pilot has to say next, if it is their turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Waiting {
    #[default]
    Nothing,
    Initial,
    /// That the wheels are down. Only once they are.
    Wheels,
    ReadBack,
}

/// How the flight goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub leg: Leg,
    /// Down and locked.
    pub wheels: bool,
    pub on_ground: bool,
    /// The pilot pressed the button to talk.
    pub talk: bool,
}

/// Somebody speaking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub who: &'static str,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Arriving,
    /// Has said initial, and has the break.
    Round,
    /// Has said that the wheels are down, and is cleared to land.
    Cleared,
    Down,
}

/// One pilot's talk with one tower.
#[derive(Clone, Debug)]
pub struct Tower {
    call: String,
    field: String,
    runway: String,
    wind: String,
    stage: Stage,
    /// What is still to be said. The first is being said.
    lines: VecDeque<(Said, f64)>,
    /// Seconds that something has been waited for, and whether it has been asked for.
    waited: f64,
    /// Told to report initial, and then once more.
    called: bool,
    asked: bool,
    read_back: bool,
    /// Came straight in, with no break over the runway.
    straight: bool,
    leg: Leg,
}

/// `230` as `two three zero`, which is how every number is said.
pub fn digits(number: &str) -> String {
    const WORDS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner"];
    number.chars().filter_map(|c| c.to_digit(10)).map(|d| WORDS[d as usize]).collect::<Vec<_>>().join(" ")
}

/// Where the wind comes from, in degrees, and its knots.
pub fn wind(from: u32, knots: u32) -> String {
    format!("{} at {}", digits(&format!("{:03}", if from == 0 { 360 } else { from })), digits(&knots.to_string()))
}

fn line(moment: &str) -> Option<(&'static str, &'static str)> {
    let mut lines = SCRIPT.lines().filter(|l| !l.starts_with('#') && !l.is_empty());
    let who = lines.find_map(|l| l.strip_prefix('[')?.split_once(']').filter(|(m, _)| *m == moment))?.1;
    Some((who.trim(), lines.next()?.trim()))
}

impl Tower {
    /// `runway` is its number, as `24`; `call` and `field` are as they are spoken.
    pub fn new(call: &str, field: &str, runway: &str, wind: String) -> Tower {
        Tower {
            call: call.to_owned(),
            field: field.to_owned(),
            runway: digits(runway),
            wind,
            stage: Stage::Arriving,
            lines: VecDeque::with_capacity(6),
            waited: 0.0,
            called: false,
            asked: false,
            read_back: true,
            straight: false,
            leg: Leg::None,
        }
    }

    fn say(&mut self, moment: &str) {
        let Some((who, text)) = line(moment) else { return };
        let text = text.replace("{call}", &self.call).replace("{field}", &self.field).replace("{runway}", &self.runway).replace("{wind}", &self.wind);
        let lasts = LEAST + LETTER * text.len() as f64 + BREATH;
        self.lines.push_back((Said { who, text }, lasts));
        self.waited = 0.0;
    }

    /// What is being said.
    pub fn said(&self) -> Option<&Said> {
        self.lines.front().filter(|(_, left)| *left > BREATH).map(|(said, _)| said)
    }

    /// What the pilot is expected to say now. Nothing while anybody is speaking.
    pub fn waiting(&self, heard: &Heard) -> Waiting {
        match self.stage {
            _ if !self.lines.is_empty() => Waiting::Nothing,
            Stage::Arriving if self.called => Waiting::Initial,
            Stage::Round if turned_in(heard.leg) && heard.wheels => Waiting::Wheels,
            Stage::Cleared if !self.read_back => Waiting::ReadBack,
            _ => Waiting::Nothing,
        }
    }

    pub fn cleared(&self) -> bool {
        self.stage == Stage::Cleared
    }

    pub fn step(&mut self, heard: &Heard, dt: f64) {
        if let Some((_, left)) = self.lines.front_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.lines.pop_front();
            }
        }
        let before = std::mem::replace(&mut self.leg, heard.leg);
        if heard.on_ground {
            self.stage = Stage::Down;
            return;
        }
        if self.stage == Stage::Down && matches!(heard.leg, Leg::Home | Leg::Initial) {
            // Up again, and back for another.
            (self.stage, self.called, self.asked, self.read_back, self.straight) = (Stage::Arriving, false, false, true, false);
        }
        // Down to the runway and past it, or climbing off it again.
        let gave_up = matches!(before, Leg::Final | Leg::Base | Leg::RollOut) && matches!(heard.leg, Leg::None | Leg::Away | Leg::Home);
        if gave_up && !matches!(self.stage, Stage::Arriving | Stage::Down) {
            self.lines.clear();
            (self.stage, self.read_back) = (Stage::Round, true);
            self.say("around");
            return self.say("around.back");
        }
        match self.stage {
            Stage::Arriving => self.arrive(heard, dt),
            Stage::Round => {
                if !turned_in(heard.leg) || !self.lines.is_empty() {
                    return;
                }
                self.waited += dt;
                if heard.wheels && (heard.talk || self.waited > SPOKEN_FOR) {
                    self.say(if self.straight { "down" } else { "base" });
                    self.say("land");
                    (self.stage, self.read_back) = (Stage::Cleared, false);
                } else if !heard.wheels && self.waited > WHEELS {
                    self.say("wheels");
                }
            }
            Stage::Cleared if !self.read_back && self.lines.is_empty() => {
                self.waited += dt;
                if heard.talk || self.waited > 0.5 * SPOKEN_FOR {
                    self.say("land.back");
                    self.read_back = true;
                }
            }
            Stage::Down | Stage::Cleared => {}
        }
    }

    fn arrive(&mut self, heard: &Heard, dt: f64) {
        // Already turning over the runway: it cannot wait any longer.
        let late = turned_in(heard.leg) || matches!(heard.leg, Leg::Break | Leg::Downwind);
        // Nobody is called before they are there.
        if !self.lines.is_empty() || !late && heard.leg != Leg::Initial {
            return;
        }
        self.waited += dt;
        if !self.called && turned_in(heard.leg) {
            if self.waited > FIRST {
                self.say("straight");
                self.say("straight.back");
                (self.stage, self.straight) = (Stage::Round, true);
            }
        } else if late || self.called && heard.talk || self.asked && self.waited > SPOKEN_FOR {
            self.say("initial");
            self.say("break");
            self.stage = Stage::Round;
        } else if !self.called && self.waited > FIRST {
            self.say("report");
            self.called = true;
        } else if self.called && !self.asked && self.waited > ASKED {
            self.say("report.again");
            self.asked = true;
        }
    }
}

/// Where a pilot says that the wheels are down.
fn turned_in(leg: Leg) -> bool {
    matches!(leg, Leg::Base | Leg::Final)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;

    struct Radio(Tower, Vec<String>);
    impl Radio {
        fn new() -> Radio {
            Radio(Tower::new("Viper Two", "Palmer", "09", wind(80, 12)), Vec::new())
        }
        /// Some seconds of this, with a press the first time that `press` is waited for.
        fn hear(&mut self, seconds: f64, mut heard: Heard, press: Option<Waiting>) {
            let mut press = press;
            for _ in 0..(seconds / DT) as u32 {
                heard.talk = press.is_some_and(|p| p == self.0.waiting(&heard));
                if heard.talk {
                    press = None;
                }
                self.0.step(&heard, DT);
                if let Some(said) = self.0.said().map(|s| format!("{}: {}", s.who, s.text))
                    && self.1.last() != Some(&said)
                {
                    self.1.push(said);
                }
            }
        }
    }
    fn on(leg: Leg, wheels: bool) -> Heard {
        Heard { leg, wheels, ..Default::default() }
    }

    const ALL: [&str; 7] = [
        "TOWER: Viper Two, Palmer Tower, runway zero niner, wind zero eight zero at one two, report initial.",
        "YOU: Viper Two, initial.",
        "TOWER: Viper Two, break approved.",
        "YOU: Viper Two, base, gear down, full stop.",
        "TOWER: Viper Two, runway zero niner, wind zero eight zero at one two, cleared to land.",
        "YOU: Runway zero niner, cleared to land, Viper Two.",
        "TOWER: Viper Two, check wheels down.",
    ];

    #[test]
    fn a_pilot_who_talks_is_answered() {
        let mut r = Radio::new();
        r.hear(16.0, on(Leg::Initial, false), Some(Waiting::Initial));
        r.hear(20.0, on(Leg::Downwind, true), None);
        assert!(!r.0.cleared());
        r.hear(3.0, on(Leg::Base, true), Some(Waiting::Wheels));
        assert!(r.0.cleared());
        r.hear(14.0, on(Leg::Final, true), Some(Waiting::ReadBack));
        assert_eq!(r.1, ALL[..6]);
    }

    #[test]
    fn a_pilot_who_never_does_is_asked_once_and_then_spoken_for() {
        let mut r = Radio::new();
        r.hear(30.0, on(Leg::Initial, false), None);
        r.hear(10.0, on(Leg::Base, false), None);
        assert_eq!(r.1.last().unwrap(), ALL[6]);
        assert!(!r.0.cleared(), "nobody lands with the wheels up");
        r.hear(20.0, on(Leg::Final, true), None);
        let mut all = ALL[..6].to_vec();
        all.insert(1, "TOWER: Viper Two, report initial.");
        all.insert(4, ALL[6]);
        assert_eq!(r.1, all);
    }

    #[test]
    fn going_around_is_always_allowed_and_begins_again_from_the_break() {
        let mut r = Radio::new();
        r.hear(30.0, on(Leg::Initial, false), None);
        r.hear(20.0, on(Leg::Final, true), None);
        assert!(r.0.cleared());
        r.hear(8.0, on(Leg::Away, true), None);
        assert!(!r.0.cleared());
        assert_eq!(r.1[r.1.len() - 2..], ["YOU: Going around, Viper Two.", "TOWER: Viper Two, roger."]);
        r.hear(20.0, on(Leg::Final, true), None);
        assert!(r.0.cleared());
    }

    #[test]
    fn a_pilot_who_breaks_at_once_has_said_so() {
        let mut r = Radio::new();
        r.hear(8.0, on(Leg::Break, false), None);
        assert_eq!(r.1, ALL[1..3]);
    }

    #[test]
    fn whoever_comes_straight_in_says_that_and_not_the_other() {
        let mut r = Radio::new();
        r.hear(12.0, on(Leg::Final, true), None);
        r.hear(30.0, on(Leg::Final, true), None);
        assert!(r.0.cleared());
        assert_eq!(r.1[..3], ["YOU: Viper Two, straight in, full stop.", "TOWER: Viper Two, report gear down.", "YOU: Viper Two, gear down."]);
        assert_eq!(r.1[3..], ALL[4..6]);
    }

    #[test]
    fn everything_it_can_say_is_written() {
        for moment in ["straight", "straight.back", "down", "report", "report.again", "initial", "break", "wheels", "base", "land", "land.back", "around", "around.back"] {
            assert!(line(moment).is_some(), "{moment}");
        }
        assert_eq!(wind(0, 5), "three six zero at five");
    }
}
