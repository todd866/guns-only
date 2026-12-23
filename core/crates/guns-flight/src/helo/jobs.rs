//! Small pieces of missions: put it down somewhere, and bring someone up on the winch. They watch and
//! keep the score; they never touch the controls.

use super::winch::{HOOK_KG, MOST_LOAD, Winch};
use super::{Broken, Helo, Touch, data};
use guns_core::units::to_deg;
use guns_core::{DT, V3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Going,
    /// Doing it: wheels on, or someone on the hook.
    Working,
    Done,
    Failed,
}

/// Landing on a place: a clearing, a circle on a deck, or the mark at home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    /// How far from the middle still counts, metres.
    pub radius: f64,
    pub stage: Stage,
    /// The hardest touch on the place, and how far from its middle the aircraft stood.
    pub hardest: Touch,
    pub miss: f64,
    still: f64,
}

/// Standing for this long is a landing, seconds.
const STILL: f64 = 2.0;

impl Landing {
    pub fn on(radius: f64) -> Landing {
        Landing { radius, stage: Stage::Going, hardest: Touch { sink: 0.0, drift: 0.0 }, miss: 0.0, still: 0.0 }
    }

    /// `middle` is the place now, for one that moves.
    pub fn watch(&mut self, helo: &Helo, middle: V3) -> Stage {
        if matches!(self.stage, Stage::Done | Stage::Failed) {
            return self.stage;
        }
        if helo.broken.is_some() {
            self.stage = Stage::Failed;
            return self.stage;
        }
        self.miss = (helo.pos - middle).flat().length();
        if let Some(t) = helo.touched {
            self.hardest = Touch { sink: self.hardest.sink.max(t.sink), drift: self.hardest.drift.max(t.drift) };
        }
        let standing = helo.standing() && self.miss <= self.radius;
        self.still = if standing && helo.servos.collective < 0.2 { self.still + DT } else { 0.0 };
        self.stage = if self.still >= STILL { Stage::Done } else if standing { Stage::Working } else { Stage::Going };
        self.stage
    }

    /// 0..100: half for where, half for how softly.
    pub fn grade(&self, helo: &Helo) -> u32 {
        let soft = 1.0 - (self.hardest.sink - 0.8).max(0.0) / data::hardest_landing(helo.mass());
        let straight = 1.0 - (self.hardest.drift - 0.5).max(0.0) / 4.0;
        let close = 1.0 - (self.miss / self.radius) * 0.8;
        (50.0 * close.clamp(0.0, 1.0) + 50.0 * (soft.clamp(0.0, 1.0) * straight.clamp(0.0, 1.0))).round() as u32
    }
}

/// Someone to be winched up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pickup {
    pub at: V3,
    pub mass: f64,
    pub stage: Stage,
    /// Longest swing with them on the hook, degrees.
    pub wildest: f64,
    holding: f64,
}

/// How near the hook has to come, metres, for how long, and how slowly.
const REACH: f64 = 2.2;
const GRASP: f64 = 1.5;
const CALM: f64 = 1.6;

impl Pickup {
    pub fn of(at: V3, mass: f64) -> Pickup {
        debug_assert!(mass + HOOK_KG <= MOST_LOAD);
        Pickup { at, mass, stage: Stage::Going, wildest: 0.0, holding: 0.0 }
    }

    /// `drift` moves them while they wait: a current, or the deck they stand on. Changes the winch's load
    /// and, once they are at the door, the aircraft's.
    pub fn watch(&mut self, winch: &mut Winch, helo: &mut Helo, drift: V3) -> Stage {
        match self.stage {
            Stage::Going => {
                self.at += drift * DT;
                // With the hook deep in the water, the cable above it still runs up past them.
                let hook = V3 { y: winch.hook.y.max(self.at.y), ..winch.hook };
                let near = (hook - self.at).length() < REACH && (winch.speed - drift).length() < CALM;
                self.holding = if near { self.holding + DT } else { 0.0 };
                if self.holding > GRASP {
                    // He holds it up where he is, however deep it had gone.
                    winch.hook.y = winch.hook.y.max(self.at.y);
                    winch.load = self.mass;
                    self.stage = Stage::Working;
                }
            }
            Stage::Working => {
                self.at = winch.hook;
                self.wildest = self.wildest.max(to_deg(winch.swing(helo)));
                if winch.stowed() {
                    winch.load = 0.0;
                    helo.cargo += self.mass;
                    self.stage = Stage::Done;
                }
            }
            _ => {}
        }
        if helo.broken.is_some_and(|b| b != Broken::Landing) && self.stage != Stage::Done {
            self.stage = Stage::Failed;
        }
        self.stage
    }
}
