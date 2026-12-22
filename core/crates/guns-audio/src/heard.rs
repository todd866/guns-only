//! What the game tells the synthesiser.

use std::sync::atomic::{AtomicU32, Ordering};

/// Something heard once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    // The menu.
    Move,
    Choose,
    Back,
    // The jet.
    GearUnlocked,
    GearLocked,
    /// As hard as [`Heard::firmness`] says.
    Touchdown,
    Crash,
    // Tones in the headset.
    /// Ground avoidance has taken the jet.
    FlyUp,
    GatePassed,
    GateMissed,
    Medal,
    NewBest,
}

impl Cue {
    pub const ALL: [Cue; 12] = [
        Cue::Move,
        Cue::Choose,
        Cue::Back,
        Cue::GearUnlocked,
        Cue::GearLocked,
        Cue::Touchdown,
        Cue::Crash,
        Cue::FlyUp,
        Cue::GatePassed,
        Cue::GateMissed,
        Cue::Medal,
        Cue::NewBest,
    ];
}

const CUES: usize = Cue::ALL.len();

macro_rules! heard {
    ($($(#[$doc:meta])* $name:ident: $low:literal .. $high:literal,)*) => {
        /// Everything that can be heard at one moment. Plain numbers, so that it goes through a C interface
        /// or a browser's message port as it is.
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct Heard {
            $($(#[$doc])* pub $name: f32,)*
            /// How often each [`Cue`] has happened. A count that goes up is a cue to play, so one missed
            /// picture loses nothing.
            pub counts: [f32; CUES],
        }

        const PLAIN: usize = [$(stringify!($name)),*].len();

        impl Heard {
            pub const SIZE: usize = PLAIN + CUES;

            pub fn to_array(&self) -> [f32; Self::SIZE] {
                let mut out = [0.0; Self::SIZE];
                out[..PLAIN].copy_from_slice(&[$(self.$name),*]);
                out[PLAIN..].copy_from_slice(&self.counts);
                out
            }

            pub fn from_array(from: &[f32; Self::SIZE]) -> Heard {
                let mut counts = [0.0; CUES];
                counts.copy_from_slice(&from[PLAIN..]);
                let [$($name),*] = *from.first_chunk().expect("the plain numbers come first");
                Heard { $($name,)* counts }
            }

            /// The same with everything inside its range, and nothing that is not a number.
            pub(crate) fn sane(&self) -> Heard {
                Heard {
                    $($name: if self.$name.is_nan() { 0.0 } else { self.$name.clamp($low, $high) },)*
                    counts: self.counts.map(|n| if n.is_finite() { n } else { 0.0 }),
                }
            }
        }
    };
}

heard! {
    /// When this was written, in seconds from any start. After a gap, old cues are dropped, not played late.
    clock: 0.0 .. 1e9,
    /// 1 while the flight goes on, 0 while it is paused.
    playing: 0.0 .. 1.0,
    /// 0..1, as a gain.
    volume: 0.0 .. 1.0,
    /// 0 in the cockpit, 1 outside.
    outside: 0.0 .. 1.0,
    /// Seen from the jet, where the listener outside is: 1 ahead, -1 behind.
    ahead: -1.0 .. 1.0,
    /// 0 idle .. 1 full power without the afterburner.
    power: 0.0 .. 1.0,
    /// Afterburner, 0..1.
    burner: 0.0 .. 1.0,
    /// Pressure of the oncoming air, pascals.
    q: 0.0 .. 150_000.0,
    mach: 0.0 .. 4.0,
    /// Angle of attack, degrees.
    alpha: -90.0 .. 90.0,
    /// How hard the jet shakes near its limit, 0..1.
    buffet: 0.0 .. 1.0,
    /// The pilot straining against load, 0..1.
    strain: 0.0 .. 1.0,
    /// The pilot's senses going, 0..1.
    faint: 0.0 .. 1.0,
    /// Wheels, 0 up .. 1 down, and 1 while they move.
    gear: 0.0 .. 1.0,
    gear_moving: 0.0 .. 1.0,
    brake: 0.0 .. 1.0,
    /// Speed of the wheels over the runway, m/s. 0 in the air.
    rolling: 0.0 .. 200.0,
    /// 0 once the jet is wrecked.
    alive: 0.0 .. 1.0,
    /// How hard it last touched down: 1 is firm.
    firmness: 0.0 .. 3.0,
}

impl Heard {
    pub fn cue(&mut self, cue: Cue) {
        // Far below where an f32 stops counting in ones.
        let n = &mut self.counts[cue as usize];
        *n = (*n + 1.0) % 65_536.0;
    }
}

/// The latest [`Heard`], written by the game and read by the audio thread, with neither ever waiting. A
/// reader may catch half of an update: every number stands by itself, and each is smoothed.
#[derive(Debug)]
pub struct Board([AtomicU32; Heard::SIZE]);

impl Default for Board {
    fn default() -> Board {
        Board(std::array::from_fn(|_| AtomicU32::new(0)))
    }
}

impl Board {
    pub fn write(&self, heard: &Heard) {
        // The counts come last, so whoever sees a new one also sees what goes with it.
        for (to, from) in self.0.iter().zip(heard.to_array()) {
            to.store(from.to_bits(), Ordering::Release);
        }
    }

    pub fn read(&self) -> Heard {
        let mut out = [0.0; Heard::SIZE];
        for (to, from) in out.iter_mut().zip(&self.0).rev() {
            *to = f32::from_bits(from.load(Ordering::Acquire));
        }
        Heard::from_array(&out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read() {
        let mut heard = Heard { clock: 3.0, firmness: 0.5, gear: 1.0, ..Default::default() };
        heard.cue(Cue::NewBest);
        heard.cue(Cue::Move);
        heard.cue(Cue::Move);
        let board = Board::default();
        assert_eq!(board.read(), Heard::default());
        board.write(&heard);
        assert_eq!(board.read(), heard);
        assert_eq!(heard.counts[Cue::Move as usize], 2.0);
        assert!(Cue::ALL.iter().enumerate().all(|(i, c)| *c as usize == i));
    }
}
