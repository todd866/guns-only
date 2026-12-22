//! The day, the hour and the weather of a flight, which decide where the sun stands and what grows. A mission
//! says when it is flown; nothing else has to be told.

use crate::app::{SKY, weather};
use guns_core::V3;
use guns_core::math::smoothstep;
use guns_core::units::deg;
use guns_render::guns_world::Map;
use guns_render::land::Season;
use guns_render::{Light, Weather};

/// What a mission may change over the first map, which has one season.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Compass heading and height of the sun, degrees.
    pub sun: [f64; 2],
    pub snow_line: f64,
    /// Mist on the valley floors, and falling snow: see [`Conditions`].
    pub mist: f64,
    pub falling: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// Toward the sun.
    pub sun: V3,
    pub weather: Weather,
    /// 0 is full summer and 1 the height of autumn.
    pub autumn: f64,
    /// Metres above which there is snow.
    pub snow_line: f64,
    /// Mist on the valley floors: thickness per metre, 0 for none.
    pub mist: f64,
    /// How much of December it is, 0..1; falling snow or cloud, as what each metre of it hides; and frost on the
    /// inside of the glass, 0..1.
    pub winter: f64,
    pub white: f64,
    pub frost: f64,
}

/// Days of the year.
pub const AUGUST_14: f64 = 226.0;
pub const SEPTEMBER_4: f64 = 247.0;
pub const SEPTEMBER_20: f64 = 263.0;
pub const SHORTEST: f64 = 355.0;

impl Conditions {
    /// The evening that every flight over the first map has.
    pub fn valley(map: &Map) -> Conditions {
        Conditions { sun: SKY.light().sun, weather: weather(), autumn: 1.0, snow_line: map.snow_line, mist: 0.0, winter: 0.0, white: 0.0, frost: 0.0 }
    }

    /// The same valley under another sky.
    pub fn under(self, sky: &Sky) -> Conditions {
        let [round, up] = sky.sun.map(deg);
        Conditions { sun: V3::from_heading(round, up), snow_line: sky.snow_line, mist: sky.mist, white: sky.falling, ..self }
    }

    /// In the north on a day of the year, at an hour by the clocks there. The leaves turn in the first weeks of
    /// September, and the snow comes down the mountains with them.
    pub fn north(map: &Map, day: f64, hour: f64, weather: Weather) -> Conditions {
        let turned = smoothstep(day, 236.0, 262.0);
        let fallen = smoothstep(day, 232.0, SEPTEMBER_20);
        let deep = smoothstep(day, SEPTEMBER_20, 300.0);
        Conditions { sun: map.sun(day, hour), weather, autumn: turned, snow_line: 2_000.0 - (2_000.0 - map.snow_line) * fallen - 600.0 * deep, mist: 0.0, winter: 0.0, white: 0.0, frost: 0.0 }
    }

    /// The shortest day, at an hour by the clocks that the map keeps, which are the summer's: an hour more than those
    /// on the wall.
    pub fn december(map: &Map, hour: f64) -> Conditions {
        let usual = weather_over(map);
        let weather = Weather { visibility: 180e3, cumulus: 0.0, cirrus: 0.5, ..usual };
        Conditions { winter: 1.0, snow_line: 300.0, frost: 0.4, ..Conditions::north(map, SHORTEST, hour, weather) }
    }

    pub fn light(&self) -> Light {
        Light { sun: self.sun }
    }

    pub fn season(&self, usual: Season) -> Season {
        Season { autumn: self.autumn as f32, snow_line: self.snow_line as f32, mist: self.mist as f32, winter: self.winter as f32, white: self.white as f32, frost: self.frost as f32, ..usual }
    }
}

/// What the player may choose between, over a map that has seasons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum When {
    #[default]
    September,
    /// No cumulus, and air so clean that the great mountain stands on the horizon.
    Clear,
    /// The green morning of the first chapter.
    August,
}

impl When {
    pub const ALL: [(&str, When); 3] = [("september", When::September), ("clear", When::Clear), ("august", When::August)];

    pub fn name(self) -> &'static str {
        match self {
            When::September => "DAY: SEPT EVENING",
            When::Clear => "DAY: CLEAR EVENING",
            When::August => "DAY: AUG MORNING",
        }
    }

    pub fn next(self) -> When {
        let at = Self::ALL.iter().position(|(_, w)| *w == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()].1
    }

    pub fn conditions(self, map: &Map) -> Conditions {
        if !map.northern {
            return Conditions::valley(map);
        }
        let usual = weather_over(map);
        match self {
            When::September => Conditions::north(map, SEPTEMBER_20, 18.4, usual),
            When::Clear => Conditions::north(map, SEPTEMBER_20, 18.4, Weather { visibility: 420e3, cumulus: 0.0, ..usual }),
            When::August => Conditions::north(map, AUGUST_14, 7.75, usual),
        }
    }
}

/// The weather a map's clouds are grown for. All of [`When`] share it, so that changing the day costs nothing; with no
/// cumulus asked for, none are shown.
pub fn weather_over(map: &Map) -> Weather {
    if map.northern { Weather { visibility: 280e3, cumulus: 0.14, ..weather() } } else { weather() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::to_deg;
    use guns_render::guns_world::maps::ALASKA;

    #[test]
    fn the_sun_is_low_and_the_leaves_are_right() {
        let height = |w: When| to_deg(guns_core::math::asin(w.conditions(&ALASKA).sun.y));
        assert!((9.0..15.0).contains(&height(When::September)), "{}", height(When::September));
        assert!((7.0..13.0).contains(&height(When::August)), "{}", height(When::August));
        let (green, gold) = (When::August.conditions(&ALASKA), When::September.conditions(&ALASKA));
        assert!(green.autumn == 0.0 && gold.autumn == 1.0 && green.snow_line > gold.snow_line + 500.0);
        // Morning light comes from the east and evening light from the west.
        assert!(green.sun.x > 0.8 && gold.sun.x < -0.8);
    }
}
