//! Tones in the pilot's headset, and the ticks of the menu. Few, short and plain, as they are in a
//! cockpit: a tone says that something is so, and leaves it at that.

use crate::dsp::{CHUNK, Chunk, Follow, Rate, Turn};
use crate::heard::Cue;

/// Seconds after the cue, seconds long, hertz, level, and seconds to die away, or 0 to hold steady.
type Note = [f32; 5];

const fn notes(cue: Cue) -> &'static [Note] {
    match cue {
        Cue::Move => &[[0.0, 0.030, 1_250.0, 0.070, 0.008]],
        Cue::Choose => &[[0.0, 0.050, 940.0, 0.090, 0.014]],
        Cue::Back => &[[0.0, 0.050, 620.0, 0.090, 0.014]],
        // High, low, high: it is not a call for help, but the pilot must know who is flying.
        Cue::FlyUp => &[[0.0, 0.13, 1_050.0, 0.085, 0.0], [0.16, 0.13, 780.0, 0.085, 0.0], [0.32, 0.13, 1_050.0, 0.085, 0.0]],
        // A marker passed under the wing.
        Cue::GatePassed => &[[0.0, 0.085, 1_000.0, 0.090, 0.0]],
        Cue::GateMissed => &[[0.0, 0.12, 400.0, 0.115, 0.0], [0.17, 0.12, 400.0, 0.115, 0.0]],
        Cue::Bing => &[[0.0, 0.7, 1_180.0, 0.075, 0.16]],
        Cue::Phone => &[[0.0, 0.30, 171.0, 0.10, 0.0], [0.42, 0.30, 171.0, 0.10, 0.0]],
        // The chime of a cabin.
        Cue::Medal => &[[0.0, 1.1, 660.0, 0.100, 0.30], [0.28, 1.3, 880.0, 0.100, 0.36]],
        Cue::NewBest => &[[0.0, 1.3, 880.0, 0.100, 0.36]],
        // The game in the hangar: three notes, up, and then it is over.
        Cue::Won => &[[0.0, 0.22, 660.0, 0.085, 0.03], [0.24, 0.22, 880.0, 0.085, 0.03], [0.48, 0.7, 1_100.0, 0.085, 0.20]],
        _ => &[],
    }
}

fn of_the_menu(cue: Cue) -> bool {
    matches!(cue, Cue::Move | Cue::Choose | Cue::Back)
}

#[derive(Clone, Copy, Debug)]
struct Live {
    note: Note,
    menu: bool,
    age: f32,
    turn: Turn,
    level: Follow,
}

const ROOM: usize = 12;

pub struct Tones {
    live: [Option<Live>; ROOM],
}

impl Tones {
    pub fn new() -> Tones {
        Tones { live: [None; ROOM] }
    }

    pub fn cue(&mut self, cue: Cue) {
        for note in notes(cue) {
            // With no room left there is noise enough.
            if let Some(free) = self.live.iter_mut().find(|l| l.is_none()) {
                *free = Some(Live {
                    note: *note,
                    menu: of_the_menu(cue),
                    age: -note[0],
                    turn: Turn::default(),
                    level: Follow::default(),
                });
            }
        }
    }

    pub fn quiet(&self) -> bool {
        self.live.iter().all(Option::is_none)
    }

    /// `flight` fades the tones that belong to the flight; the menu's are always heard.
    pub fn play(&mut self, flight: f32, rate: Rate) -> Chunk {
        let mut out = [0.0; CHUNK];
        for slot in &mut self.live {
            let Some(l) = slot else { continue };
            let [_, long, hz, level, dies] = l.note;
            if l.age >= 0.0 {
                let fade = if dies > 0.0 { libm::expf(-l.age / dies) } else { 1.0 };
                let wanted = if l.age < long { level * fade * if l.menu { 1.0 } else { flight } } else { 0.0 };
                let from = l.level.0;
                let to = l.level.to(wanted, 0.0025, rate);
                for (i, x) in out.iter_mut().enumerate() {
                    let s = l.turn.sine(hz, rate);
                    // A little of the third harmonic, for small speakers.
                    let s = s * (1.0 + 0.2 * (3.0 - 4.0 * s * s));
                    *x += s * (from + (to - from) * i as f32 / CHUNK as f32);
                }
            }
            l.age += rate.chunk;
            if l.age > long + 0.03 {
                *slot = None;
            }
        }
        out
    }
}
