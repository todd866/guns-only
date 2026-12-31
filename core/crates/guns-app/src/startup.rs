//! Starting the engines, as something two people do: the pilot makes a sign, whoever stands in front looks
//! round and makes it back, and only then does anybody press anything.
//!
//! One button does it all. Where somebody else has to answer, a scene says when with [`Startup::answer`]; with
//! nobody to do that he answers by himself after a decent look round.

use guns_core::DT;
use guns_core::frame::{StartFrame, StartStep};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Startup {
    step: StartStep,
    age: f64,
    /// The first try goes dark, and everything has to be switched off and on again.
    fails: bool,
    /// Somebody else says when the sign is answered.
    scripted: bool,
    count: u32,
    /// Pressed before it was safe.
    refused: u32,
}

/// How long he looks round for before he answers by himself.
const LOOK_ROUND: f64 = 2.2;
/// The first try gets this far before it dies.
const DIES_AFTER: f64 = 4.0;
/// Seconds for the count of ten.
const TEN: u32 = 10;
/// From a press to both engines idling. A real one takes about a minute.
const RUN_UP: f64 = 16.0;

impl Startup {
    pub fn new(fails: bool, scripted: bool) -> Startup {
        Startup { step: StartStep::Cold, age: 0.0, fails, scripted, count: 0, refused: 0 }
    }

    fn go(&mut self, step: StartStep) {
        (self.step, self.age) = (step, 0.0);
    }

    /// The other one has looked left and right and made the sign back: it is safe to press.
    pub fn answer(&mut self) {
        if self.step == StartStep::Signed {
            self.go(StartStep::Clear);
        }
    }

    /// The one button.
    pub fn press(&mut self) {
        match self.step {
            StartStep::Cold => self.go(StartStep::Signed),
            // Somebody may still have a hand in there. Nothing happens, and it is noticed.
            StartStep::Signed => self.refused += 1,
            StartStep::Clear => self.go(StartStep::Turning),
            StartStep::Dark => {
                self.count = 0;
                self.go(StartStep::Counting);
            }
            // Tapping it out is quicker than waiting, but not by much.
            StartStep::Counting if self.age > 0.15 => self.tick_off(),
            _ => {}
        }
    }

    fn tick_off(&mut self) {
        (self.count, self.age) = (self.count + 1, 0.0);
        if self.count >= TEN {
            self.fails = false;
            self.go(StartStep::Turning);
        }
    }

    pub fn step(&mut self) {
        self.age += DT;
        match self.step {
            StartStep::Signed if !self.scripted && self.age > LOOK_ROUND => self.answer(),
            StartStep::Turning if self.fails && self.age > DIES_AFTER => self.go(StartStep::Dark),
            StartStep::Turning if self.age > RUN_UP => self.go(StartStep::Running),
            StartStep::Counting if self.age > 1.0 => self.tick_off(),
            _ => {}
        }
    }

    /// While parked the starter consumes fuel at the existing idle rate.
    /// Waiting for clearance and the failed-start countdown consume none.
    pub(crate) fn parked(&self, jet: &mut guns_flight::Jet) {
        if self.step == StartStep::Turning {
            jet.run_engines(0.0);
        }
        jet.thrust = 0.0;
        jet.settle(guns_flight::steady_wind(jet.pos));
    }

    pub fn running(&self) -> bool {
        self.step == StartStep::Running
    }

    /// How far the engines have come: 0 cold .. 1 idling.
    fn turning(&self) -> f64 {
        let up = (self.age / RUN_UP).min(1.0);
        match self.step {
            StartStep::Turning => up * (2.0 - up),
            StartStep::Running => 1.0,
            // It sinks away.
            StartStep::Dark => (0.4 - 0.2 * self.age).max(0.0),
            _ => 0.0,
        }
    }

    pub fn frame(&self) -> StartFrame {
        let up = self.turning();
        StartFrame {
            step: self.step,
            turning: up as f32,
            // The warnings come on with the power and go out one by one as things wake up.
            warnings: match self.step {
                StartStep::Turning => 1.0 - (self.age / RUN_UP).min(1.0) as f32,
                _ => 0.0,
            },
            count: self.count,
            refused: self.refused,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(s: &mut Startup, seconds: f64) {
        (0..(seconds / DT) as u32).for_each(|_| s.step());
    }

    #[test]
    fn nothing_turns_until_the_sign_is_answered() {
        let mut s = Startup::new(false, true);
        s.press();
        wait(&mut s, 30.0);
        s.press();
        assert_eq!((s.frame().step, s.frame().refused, s.frame().turning), (StartStep::Signed, 1, 0.0));
        s.answer();
        s.press();
        wait(&mut s, RUN_UP + 1.0);
        assert!(s.running() && s.frame().turning == 1.0);
    }

    #[test]
    fn one_that_goes_dark_is_switched_off_for_a_count_of_ten() {
        let mut s = Startup::new(true, false);
        s.press();
        wait(&mut s, LOOK_ROUND + 0.1);
        s.press();
        wait(&mut s, DIES_AFTER + 0.1);
        assert_eq!(s.frame().step, StartStep::Dark);
        s.press();
        (0..4).for_each(|_| {
            wait(&mut s, 0.3);
            s.press();
        });
        assert_eq!((s.frame().step, s.frame().count), (StartStep::Counting, 4));
        // Left alone it counts by itself.
        wait(&mut s, 6.2);
        assert_eq!(s.frame().step, StartStep::Turning);
        wait(&mut s, RUN_UP + 0.1);
        assert!(s.running());
    }
}
