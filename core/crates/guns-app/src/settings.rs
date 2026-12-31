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
    /// In the air, and on the ground: in a truck, on foot, with the small drone. The two are chosen apart.
    pub view: View,
    pub about: View,
    pub timing: bool,
    /// 0..[`LOUDEST`], kept while the sound is off.
    pub volume: u8,
    pub sound: bool,
    /// Coaching: marks to fly toward, a line of advice, and lessons. Never how anything flies.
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
    /// Brightness of the projected flight display, in tenths of full drive.
    pub hud: u8,
    /// Add moving scales to the digital readouts in the dogfight.
    pub scales: bool,
    /// Retain the physical cockpit in a dogfight. Independent of switching to chase and back.
    pub fight_cockpit: bool,
    /// In free flight the pilot can call up the training funnel before firing.
    pub practice_sight: bool,
    /// How a phone is steered. Nothing until the player has been asked.
    pub steer: Option<Steer>,
    /// What to begin with: what they last flew, if it was not over the first map, or what they are on their way
    /// to there. And what day it is in the north.
    pub over: Option<Go>,
    /// They are on their way there now, and the next thing the page does is to fly it.
    pub going: bool,
    pub when: When,
    /// Space pod look sensitivity notch (`1..=5`, default `3` = 100%).
    pub pod_look: u8,
    /// Selected Mine Arena map (`0` rig, `1` reactor, `2` junction).
    pub arena: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steer {
    Thumb,
    /// By tilting the phone: see tilt.rs.
    Tilt,
}

pub const LOUDEST: u8 = 10;
pub const HUD_NORMAL: u8 = 6;

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            handling: Handling::Corrected,
            view: View::default(),
            about: View::Chase,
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
            hud: HUD_NORMAL,
            scales: false,
            fight_cockpit: false,
            practice_sight: false,
            steer: None,
            over: None,
            going: false,
            when: When::default(),
            pod_look: 3,
            arena: 0,
        }
    }
}

const ARENAS: [(&str, u8); 3] = [("rig", 0), ("reactor", 1), ("junction", 2)];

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
        // Records from before there were two views were put outside by the game itself, and say nothing about what the player wants.
        let old = bytes.starts_with(b"laws ") && !String::from_utf8_lossy(bytes).contains("\nabout ");
        for line in String::from_utf8_lossy(bytes).lines() {
            match line.split_once(' ') {
                // Called "handling" while the browser game's laws were what everyone began with; those records say
                // nothing about what the player wants.
                Some(("laws", word)) => pick(&HANDLING, word, &mut out.handling),
                Some(("view", word)) if !old => pick(&VIEW, word, &mut out.view),
                Some(("about", word)) => pick(&VIEW, word, &mut out.about),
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
                Some(("funnel", word)) => pick(&SWITCH, word, &mut out.practice_sight),
                Some(("hud", word)) => out.hud = word.parse().ok().filter(|v| (1..=10).contains(v)).unwrap_or(out.hud),
                Some(("scales", word)) => pick(&SWITCH, word, &mut out.scales),
                Some(("fight-cockpit", word)) => pick(&SWITCH, word, &mut out.fight_cockpit),
                Some(("width", word)) => out.width = word.parse().ok().filter(|w| (WIDTHS.0..=WIDTHS.1).contains(w)),
                Some(("steer", word)) => out.steer = STEER.iter().find(|(w, _)| *w == word).map(|(_, s)| *s),
                Some(("over", word)) => out.over = Go::read(word),
                Some(("going", word)) => pick(&SWITCH, word, &mut out.going),
                Some(("when", word)) => pick(&When::ALL, word, &mut out.when),
                Some(("pod-look", word)) => {
                    if let Ok(v) = word.parse::<u8>()
                        && (1..=5).contains(&v)
                    {
                        out.pod_look = v;
                    }
                }
                Some(("arena", word)) => pick(&ARENAS, word, &mut out.arena),
                Some((name, rest)) => out.comfort.read_line(name, rest),
                None => {}
            }
        }
        out
    }

    pub fn write(&self) -> String {
        format!(
            "laws {}\nview {}\nabout {}\ntiming {}\nsound {}\nvolume {}\nhelp {}\nflying {}\nblackout {}\nhelicopter {}\n{}",
            word(&HANDLING, self.handling),
            word(&VIEW, self.view),
            word(&VIEW, self.about),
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
            + &if self.hud == HUD_NORMAL { String::new() } else { format!("hud {}\n", self.hud) }
            + if self.scales { "scales on\n" } else { "" }
            + if self.fight_cockpit { "fight-cockpit on\n" } else { "" }
            + if self.practice_sight { "funnel on\n" } else { "" }
            + if self.going { "going on\n" } else { "" }
            + if self.captions { "" } else { "captions off\n" }
            + &if self.pod_look != 3 { format!("pod-look {}\n", self.pod_look) } else { String::new() }
            + &if self.arena != 0 { format!("arena {}\n", word(&ARENAS, self.arena)) } else { String::new() }
            + &self.over.and_then(Go::word).map_or(String::new(), |w| format!("over {w}\nwhen {}\n", word(&When::ALL, self.when)))
    }

    /// Sensitivity multiplier for the space mine pod look stick/ring (`pod_look` 1..=5).
    pub fn pod_look_scale(&self) -> f64 {
        match self.pod_look {
            1 => 0.65,
            2 => 0.82,
            3 => 1.00,
            4 => 1.22,
            _ => 1.48,
        }
    }

    pub fn turn_hud(&mut self, brighter: bool) {
        self.hud = if brighter { (self.hud + 1).min(10) } else { self.hud.saturating_sub(1).max(1) };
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
                    let s = Settings { handling, view, timing: on, scales: on, fight_cockpit: on, practice_sight: on, volume: 3, sound: on, help: on, easy: !on, sight: on, helicopter, steer, pull_up: if on { PullUp::Off } else { PullUp::Late }, ..Default::default() };
                    assert_eq!(Settings::read(s.write().as_bytes()), s);
                }
            }
        }
    }

    /// A record from before coaching was one switch, and from before the rest went behind MORE, says the same as it did.
    #[test]
    fn old_records_are_still_read() {
        let old = b"help off\nflying easy\nlaws original\nview chase\nwidth 72\nlook some\nground off\ncaptions off";
        let s = Settings::read(old);
        assert_eq!((s.help, s.easy), (false, true));
        assert_eq!(s.handling, Handling::Original);
        assert_eq!((s.view, s.width, s.look), (View::Chase, Some(72), Some(Into::Some)));
        assert_eq!((s.pull_up, s.captions), (PullUp::Off, false));
    }

    #[test]
    fn nonsense_leaves_the_defaults() {
        assert_eq!(Settings::read(&[0xff, 0x00, b'\n', b'v']), Settings::default());
        assert_eq!(Settings::read(b"view sideways\nlaws original").handling, Handling::Original);
        assert_eq!(Settings::read(b"volume 200\nsound loud"), Settings::default());
        assert_eq!(Settings::read(b"pod-look 9\narena volcano"), Settings::default());
    }

    #[test]
    fn pod_look_and_arena_round_trip() {
        for n in 1..=5 {
            let s = Settings { pod_look: n, arena: n % 3, ..Default::default() };
            assert_eq!(Settings::read(s.write().as_bytes()), s);
        }
        assert!((Settings { pod_look: 1, ..Default::default() }.pod_look_scale() - 0.65).abs() < 1e-9);
        assert!((Settings { pod_look: 3, ..Default::default() }.pod_look_scale() - 1.00).abs() < 1e-9);
        assert!((Settings { pod_look: 5, ..Default::default() }.pod_look_scale() - 1.48).abs() < 1e-9);
    }
}
