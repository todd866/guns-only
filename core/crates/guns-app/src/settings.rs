//! What is kept between visits, as a few lines of text that a person could read. A line that makes no
//! sense is skipped, so an old or damaged record costs only what it got wrong.

use crate::camera::View;
use crate::comfort::Comfort;
use crate::gaze::{Into, WIDTHS};
use crate::menu::Go;
use crate::safety::PullUp;
use crate::when::When;
use guns_flight::Handling;
use guns_flight::helo::Help;
use guns_render::guns_world::{Map, maps};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub handling: Handling,
    pub view: View,
    pub timing: bool,
    /// 0..[`LOUDEST`], kept while the sound is off.
    pub volume: u8,
    pub sound: bool,
    /// Marks to fly toward, and a line of advice.
    pub help: bool,
    /// Lean to turn, let go to fly level, and the power looked after, in place of the jet's own controls. Nobody
    /// begins with it: they ask for it.
    pub easy: bool,
    /// Load on the body dims sight, and enough of it puts the pilot out.
    pub sight: bool,
    /// Whether the jet pulls itself off the ground at the last moment.
    pub pull_up: PullUp,
    /// How much of the flying is done for the player in the helicopter.
    pub helicopter: Help,
    /// What the radio in a truck says is written on the screen.
    pub captions: bool,
    pub comfort: Comfort,
    /// How much the pilot looks into his turns, and how wide the cockpit's picture is, degrees. Nothing until the player says so: what
    /// is usual depends on the screen.
    pub look: Option<Into>,
    pub width: Option<u8>,
    /// How a phone is steered. Nothing until the player has been asked.
    pub steer: Option<Steer>,
    /// What to begin with: what they last flew, if it was not over the first map, or what they are on their way
    /// to there. And what day it is in the north.
    pub over: Option<Go>,
    pub when: When,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steer {
    Thumb,
    /// By tilting the phone: see tilt.rs.
    Tilt,
}

pub const LOUDEST: u8 = 10;

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            handling: Handling::Corrected,
            view: View::default(),
            timing: false,
            volume: LOUDEST,
            sound: true,
            help: true,
            easy: false,
            sight: true,
            pull_up: PullUp::Late,
            helicopter: Help::Easy,
            captions: true,
            comfort: Comfort::default(),
            look: None,
            width: None,
            steer: None,
            over: None,
            when: When::default(),
        }
    }
}

const HANDLING: [(&str, Handling); 2] = [("original", Handling::Original), ("corrected", Handling::Corrected)];
const VIEW: [(&str, View); 2] = [("cockpit", View::Cockpit), ("chase", View::Chase)];
const HELICOPTER: [(&str, Help); 3] = [("easy", Help::Easy), ("steady", Help::Steady), ("none", Help::None)];
const FLYING: [(&str, bool); 2] = [("stick", false), ("easy", true)];
const PULL_UP: [(&str, PullUp); 2] = [("late", PullUp::Late), ("off", PullUp::Off)];
const STEER: [(&str, Steer); 2] = [("thumb", Steer::Thumb), ("tilt", Steer::Tilt)];
const SWITCH: [(&str, bool); 2] = [("off", false), ("on", true)];

impl Settings {
    /// The country to open over.
    pub fn map(&self) -> &'static Map {
        self.over.map_or(&maps::CANYON, Go::map)
    }

    pub fn read(bytes: &[u8]) -> Settings {
        let mut out = Settings::default();
        for line in String::from_utf8_lossy(bytes).lines() {
            match line.split_once(' ') {
                // Called "handling" while the browser game's laws were what everyone began with; those records say
                // nothing about what the player wants.
                Some(("laws", word)) => pick(&HANDLING, word, &mut out.handling),
                Some(("view", word)) => pick(&VIEW, word, &mut out.view),
                Some(("timing", word)) => pick(&SWITCH, word, &mut out.timing),
                Some(("sound", word)) => pick(&SWITCH, word, &mut out.sound),
                Some(("volume", word)) => out.volume = word.parse().map_or(out.volume, |v: u8| v.min(LOUDEST)),
                Some(("help", word)) => pick(&SWITCH, word, &mut out.help),
                // "help on" once meant this too. Nobody had asked for it, so everybody meets the stick.
                Some(("flying", word)) => pick(&FLYING, word, &mut out.easy),
                Some(("blackout", word)) => pick(&SWITCH, word, &mut out.sight),
                Some(("ground", word)) => pick(&PULL_UP, word, &mut out.pull_up),
                Some(("captions", word)) => pick(&SWITCH, word, &mut out.captions),
                Some(("helicopter", word)) => pick(&HELICOPTER, word, &mut out.helicopter),
                Some(("look", word)) => out.look = Into::ALL.iter().find(|(w, _)| *w == word).map(|(_, i)| *i),
                Some(("width", word)) => out.width = word.parse().ok().filter(|w| (WIDTHS.0..=WIDTHS.1).contains(w)),
                Some(("steer", word)) => out.steer = STEER.iter().find(|(w, _)| *w == word).map(|(_, s)| *s),
                Some(("over", word)) => out.over = Go::read(word),
                Some(("when", word)) => pick(&When::ALL, word, &mut out.when),
                Some((name, rest)) => out.comfort.read_line(name, rest),
                None => {}
            }
        }
        out
    }

    pub fn write(&self) -> String {
        format!(
            "laws {}\nview {}\ntiming {}\nsound {}\nvolume {}\nhelp {}\nflying {}\nblackout {}\nhelicopter {}\n{}",
            word(&HANDLING, self.handling),
            word(&VIEW, self.view),
            word(&SWITCH, self.timing),
            word(&SWITCH, self.sound),
            self.volume,
            word(&SWITCH, self.help),
            word(&FLYING, self.easy),
            word(&SWITCH, self.sight),
            word(&HELICOPTER, self.helicopter),
            self.comfort.write()
        ) + &self.look.map_or(String::new(), |l| format!("look {}\n", word(&Into::ALL, l)))
            + &self.width.map_or(String::new(), |w| format!("width {w}\n"))
            + &self.steer.map_or(String::new(), |s| format!("steer {}\n", word(&STEER, s)))
            + if self.pull_up == PullUp::Off { "ground off\n" } else { "" }
            + if self.captions { "" } else { "captions off\n" }
            + &self.over.and_then(Go::word).map_or(String::new(), |w| format!("over {w}\nwhen {}\n", word(&When::ALL, self.when)))
    }

    /// The volume as a gain. Its steps sound even.
    pub fn gain(&self) -> f32 {
        let v = if self.sound { self.volume as f32 / LOUDEST as f32 } else { 0.0 };
        v * v
    }
}

fn pick<T: Copy>(from: &[(&str, T)], word: &str, into: &mut T) {
    if let Some((_, value)) = from.iter().find(|(w, _)| *w == word) {
        *into = *value;
    }
}

fn word<T: Copy + PartialEq>(from: &[(&'static str, T)], value: T) -> &'static str {
    from.iter().find(|(_, v)| *v == value).map_or("", |(w, _)| w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        for handling in [Handling::Original, Handling::Corrected] {
            for view in [View::Cockpit, View::Chase] {
                let steer = if view == View::Chase { Some(Steer::Tilt) } else { None };
                let on = view == View::Chase;
                for helicopter in [Help::Easy, Help::Steady, Help::None] {
                    let s = Settings { handling, view, timing: on, volume: 3, sound: on, help: on, easy: !on, sight: on, helicopter, steer, pull_up: if on { PullUp::Off } else { PullUp::Late }, ..Default::default() };
                    assert_eq!(Settings::read(s.write().as_bytes()), s);
                }
            }
        }
    }

    #[test]
    fn nonsense_leaves_the_defaults() {
        assert_eq!(Settings::read(&[0xff, 0x00, b'\n', b'v']), Settings::default());
        assert_eq!(Settings::read(b"view sideways\nlaws original").handling, Handling::Original);
        assert_eq!(Settings::read(b"volume 200\nsound loud"), Settings::default());
    }
}
