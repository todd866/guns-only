//! What the sky is like. Chosen before a sortie and then left alone: the clouds keep their places
//! and only drift.

use guns_core::{V3, units::deg, v3};

use crate::Light;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    /// Decides where every cloud stands.
    pub seed: u64,
    /// How far away a dark hill can still be made out at sea level, metres.
    pub visibility: f32,
    /// How much of the sky fair-weather cumulus covers, 0..1.
    pub cumulus: f32,
    /// How much of the sky high cirrus covers, 0..1.
    pub cirrus: f32,
    /// What the clouds drift with, m/s.
    pub wind: V3,
}

impl Default for Weather {
    fn default() -> Weather {
        TimeOfDay::Noon.weather(1)
    }
}

/// The three skies the game is flown in, chosen for beauty and for seeing another aircraft clearly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimeOfDay {
    /// Clean air after a cold night, with a few young clouds.
    Morning,
    /// High summer sun over a full field of cumulus.
    #[default]
    Noon,
    /// Low gold light, long shadows, and cloud lit from the side.
    Evening,
}

impl TimeOfDay {
    pub const ALL: [TimeOfDay; 3] = [TimeOfDay::Morning, TimeOfDay::Noon, TimeOfDay::Evening];

    pub fn name(self) -> &'static str {
        match self {
            TimeOfDay::Morning => "morning",
            TimeOfDay::Noon => "noon",
            TimeOfDay::Evening => "evening",
        }
    }

    /// Compass heading and height of the sun, degrees.
    pub fn sun_angles(self) -> (f64, f64) {
        match self {
            TimeOfDay::Morning => (105.0, 24.0),
            TimeOfDay::Noon => (195.0, 58.0),
            TimeOfDay::Evening => (284.0, 7.5),
        }
    }

    pub fn light(self) -> Light {
        let (heading, height) = self.sun_angles();
        Light { sun: V3::from_heading(deg(heading), deg(height)) }
    }

    pub fn weather(self, seed: u64) -> Weather {
        let (visibility, cumulus, cirrus, wind) = match self {
            TimeOfDay::Morning => (110e3, 0.12, 0.35, v3(4.0, 0.0, 2.0)),
            TimeOfDay::Noon => (80e3, 0.30, 0.15, v3(6.0, 0.0, 3.0)),
            TimeOfDay::Evening => (70e3, 0.22, 0.45, v3(5.0, 0.0, 2.0)),
        };
        Weather { seed, visibility, cumulus, cirrus, wind }
    }
}
