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
/// The first days of March: the deepest snow of the year, a noon sun twenty degrees up and eleven hours of light.
pub const MARCH_2: f64 = 61.0;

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

    /// Late winter, at an hour by the clocks that the map keeps. The snow of December with a sun to see it by.
    pub fn march(map: &Map, hour: f64, weather: Weather) -> Conditions {
        Conditions { winter: 1.0, snow_line: 300.0, ..Conditions::north(map, MARCH_2, hour, weather) }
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
    /// The same March as the roads and the fight have, late in the afternoon.
    #[default]
    Winter,
    September,
    /// No cumulus, and air so clean that the great mountain stands on the horizon.
    Clear,
    /// The green morning of the first chapter.
    August,
}

impl When {
    /// By the words they are kept under. September was the usual day before the winter came, and was written down as "september" by
    /// everybody who had chosen nothing: that word is not read any more.
    pub const ALL: [(&str, When); 4] = [("winter", When::Winter), ("autumn", When::September), ("clear", When::Clear), ("august", When::August)];

    pub fn name(self) -> &'static str {
        match self {
            When::Winter => "DAY: WINTER",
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
            // Cold air grows few clouds, as over the roads.
            When::Winter => Conditions::march(map, 16.6, Weather { cumulus: usual.cumulus * 0.35, ..usual }),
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

/// Smoothly changing light and coastal weather during a long drive along Turnagain Arm.
/// Deterministic from simulation steps (`DT`), never reads a wall clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriveSky {
    /// Day of the year: the first days of March, with the roads ploughed. Not kept in a save.
    pub day: f64,
    /// Local Alaska clock hour (wraps across daylight & bright northern twilight so the road stays readable).
    pub hour: f64,
    /// Continuous weather cycle phase, 0..4:
    /// 0..1 Clear coastal, 1..2 High cloud & sunbreaks, 2..3 Turnagain Arm mist, 3..4 Passing squall & clearing.
    /// It runs on through [`FRONTS`] such cycles, which in winter are not alike.
    pub phase: f64,
}

/// What one cycle of winter weather brings with it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Front {
    /// It snows above this, metres.
    level: f64,
    /// How hard, and how much cloud and mist come with it: 1 is the usual amount.
    fall: f64,
    cloud: f64,
}

/// By the water it snows on some days and not on others. Three of these reach the sea, three keep to the hills, and two
/// go by with a clear sky. (judgement)
const WINTER: [Front; 8] = [
    Front { level: 300.0, fall: 0.8, cloud: 1.0 },
    Front { level: -200.0, fall: 1.0, cloud: 1.0 },
    Front { level: 0.0, fall: 0.0, cloud: 0.15 },
    Front { level: -200.0, fall: 0.45, cloud: 0.8 },
    Front { level: 420.0, fall: 1.0, cloud: 0.7 },
    Front { level: 0.0, fall: 0.0, cloud: 0.3 },
    Front { level: 220.0, fall: 1.0, cloud: 1.0 },
    Front { level: -200.0, fall: 1.4, cloud: 1.0 },
];
/// How far `phase` runs before the weather begins again.
pub const FRONTS: f64 = 4.0 * WINTER.len() as f64;

/// Named weather mood for the radio weather report and subtle HUD indicator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherMood {
    Clear,
    Sunbreaks,
    CoastalMist,
    PassingSquall,
}

impl WeatherMood {
    pub fn label(self) -> &'static str {
        match self {
            WeatherMood::Clear => "CLEAR COASTAL",
            WeatherMood::Sunbreaks => "SUNBREAKS",
            WeatherMood::CoastalMist => "TURNAGAIN MIST",
            WeatherMood::PassingSquall => "PASSING SQUALL",
        }
    }
}

impl Default for DriveSky {
    fn default() -> DriveSky {
        DriveSky { day: MARCH_2, hour: 11.5, phase: 0.15 }
    }
}

impl DriveSky {
    /// Advance light and weather by one deterministic step (`dt` seconds).
    /// One simulated hour passes every 10 minutes of driving; a full weather cycle takes ~16 minutes.
    pub fn step(&mut self, dt: f64) {
        self.hour += dt / 600.0;
        // Keep the drive in usable Alaska daylight and golden/blue twilight: 06:30..20:45 in September, and in
        // March the sun is up from about 08:40 to 19:20.
        let (first, last) = if self.snowy() { (8.6, 19.9) } else { (6.5, 20.75) };
        if self.hour >= last {
            self.hour = first + (self.hour - last);
        }
        self.phase = (self.phase + dt / 240.0).rem_euclid(FRONTS);
    }

    /// Skip to the next weather/light mood on player request while staying deterministic.
    pub fn cycle(&mut self) {
        self.phase = ((self.phase.floor() + 1.0) % FRONTS) + 0.25;
        self.hour = match self.phase as u32 % 4 {
            0 => 10.5,
            1 => 14.5,
            2 => 17.5,
            _ => 19.2,
        };
    }

    /// The front that is over the drive now. Only winter has any.
    fn front(&self) -> Option<&'static Front> {
        self.snowy().then(|| &WINTER[(self.phase.rem_euclid(FRONTS) / 4.0) as usize % WINTER.len()])
    }

    fn cloud(&self) -> f64 {
        self.front().map_or(1.0, |f| f.cloud)
    }

    pub fn mood(&self) -> WeatherMood {
        match self.phase.rem_euclid(4.0) {
            p if self.front().is_some_and(|f| f.fall == 0.0) => if (1.0..3.0).contains(&p) { WeatherMood::Sunbreaks } else { WeatherMood::Clear },
            p if p < 1.0 => WeatherMood::Clear,
            p if p < 2.0 => WeatherMood::Sunbreaks,
            p if p < 3.0 => WeatherMood::CoastalMist,
            _ => WeatherMood::PassingSquall,
        }
    }

    /// Share of traffic and player headlamps that should be lit (0..1).
    pub fn lamps(&self, map: &Map) -> f32 {
        let sun_y = map.sun(self.day, self.hour).y;
        let dusk = smoothstep(0.18 - sun_y, 0.0, 0.22);
        let mist_part = self.mist_factor();
        dusk.max(0.75 * mist_part).clamp(0.0, 1.0) as f32
    }

    fn mist_factor(&self) -> f64 {
        let p = self.phase.rem_euclid(4.0);
        self.cloud() * smoothstep(p, 1.75, 2.35) * (1.0 - smoothstep(p, 2.95, 3.55))
    }

    // Low cloud pools in coastal valleys. Two broad bands travel with
    // the wind. Both panes sample the same field, independent of camera yaw.
    pub(crate) fn fog(&self, pos: V3, coastal: f64) -> f64 {
        use guns_core::math::sin;
        let drift = 240. * self.phase.rem_euclid(4.) * self.wind().length();
        let along = 0.8*pos.x + 0.6*pos.z - drift;
        let banks = 0.5 + 0.31*sin(along/370.) + 0.19*sin((along+pos.z*0.42)/153.);
        let low = 1.-smoothstep(pos.y,65.,390.);
        self.mist_factor() * low * (0.32+0.68*coastal) * (0.22+0.78*smoothstep(banks,0.18,0.82))
    }

    /// Whether the winter fronts are active. Snow cover also depends on elevation.
    pub fn snowy(&self) -> bool {
        !(100.0..300.0).contains(&self.day)
    }

    /// A run of mild coastal weather clears the low roads. Snow persists
    /// above the thaw line, including during the clear spell after a storm.
    /// This envelope spans fronts so crossing midnight cannot reset the road.
    pub(crate) fn snow_cover(&self, elevation: f64, coastal: f64) -> f64 {
        if !self.snowy() { return 0.; }
        let p = self.phase.rem_euclid(FRONTS);
        let thaw = |a,b,c,d| smoothstep(p,a,b)*(1.-smoothstep(p,c,d));
        let mild = thaw(0.55,2.3,3.8,5.9).max(thaw(14.9,17.7,22.7,26.5));
        let level = 185. + 65.*coastal.clamp(0.,1.) + 100.*smoothstep(p,14.,18.);
        1. - mild*(1.-smoothstep(elevation,level-95.,level+95.))
    }

    pub(crate) fn road_weather(&self, pos: V3) -> (f64,f64) {
        let coastal = smoothstep(-pos.z,22_000.,32_000.);
        let snow = self.snow_cover(pos.y,coastal);
        let liquid = self.front().map_or(1., |f| 1. - smoothstep(pos.y, f.level - 120., f.level + 60.));
        (snow, self.squall_factor() * liquid * (1.-snow))
    }

    pub(crate) fn squall_factor(&self) -> f64 {
        let p = self.phase.rem_euclid(4.0);
        let brings = self.front().map_or(1.0, |f| f.fall.min(1.0));
        brings * smoothstep(p, 2.75, 3.25) * (1.0 - smoothstep(p, 3.70, 4.0))
    }

    fn cloud_cover(&self) -> f64 {
        let p = self.phase.rem_euclid(4.0);
        self.cloud() * smoothstep(p, 0.65, 1.45) * (1.0 - smoothstep(p, 3.65, 4.0))
    }

    pub(crate) fn wind(&self) -> V3 {
        let speed = 3.0 + 4.5 * self.cloud_cover() + 6.5 * self.squall_factor();
        guns_core::v3(speed * 0.8, 0.0, speed * 0.6)
    }

    /// Atmospheric conditions at this place (`elevation` metres above sea level, `coastal` 0..1 along Turnagain Arm).
    pub fn conditions(&self, map: &Map, elevation: f64, coastal: f64) -> Conditions {
        let base = weather_over(map);
        let cloud_wave = self.cloud_cover();
        let mist_f = self.mist_factor() * (0.45 + 0.55 * coastal.clamp(0.0, 1.0));
        let squall_f = self.squall_factor();
        let visibility = (280_000.0 - 150_000.0 * cloud_wave - 95_000.0 * mist_f - 60_000.0 * squall_f).clamp(24_000.0, 320_000.0) as f32;
        let cirrus = (0.20 + 0.55 * cloud_wave + 0.20 * squall_f).clamp(0.1, 0.95) as f32;
        // Keep the grown cumulus seed/density constant so the GPU never stalls regrowing the cloud field.
        // Cold air grows few of them.
        let cumulus = if self.snowy() { base.cumulus * 0.35 } else { base.cumulus };
        let w = Weather { visibility, cirrus, cumulus, wind: self.wind(), ..base };
        let mut c = if self.snowy() { Conditions::march(map, self.hour, w) } else { Conditions::north(map, self.day, self.hour, w) };
        c.winter = self.snow_cover(elevation,coastal);
        c.mist = 0.000_26 * mist_f + 0.000_12 * squall_f;
        // Light alpine snow flurries when a squall hits high Turnagain Pass elevation.
        let high_pass = smoothstep(elevation, 180.0, 340.0);
        c.white = match self.front() {
            Some(f) => 0.001_1 * squall_f * f.fall.max(1.0) * smoothstep(elevation, f.level - 120.0, f.level + 60.0) * (0.6 + 0.4 * high_pass),
            None => 0.000_35 * squall_f * high_pass,
        };
        c
    }

    /// Formatted Alaska time of day, e.g. `"14:20"`.
    pub fn clock_text(&self) -> String {
        let total_min = (self.hour.rem_euclid(24.0) * 60.0).floor() as u32;
        format!("{:02}:{:02}", (total_min / 60) % 24, total_min % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::to_deg;
    use guns_render::guns_world::maps::ALASKA;

    #[test]
    fn coastal_thaw_leaves_the_pass_white_and_the_low_roads_bare() {
        let mut sky = DriveSky { phase:3.35, ..DriveSky::default() };
        let town = guns_core::v3(-25000.,45.,-18000.);
        let pass = guns_core::v3(0.,650.,-39000.);
        let low = sky.conditions(&ALASKA,town.y,0.);
        let high = sky.conditions(&ALASKA,pass.y,1.);
        assert_eq!((low.winter,low.white),(0.,0.));
        assert_eq!(sky.road_weather(town),(0.,0.8));
        assert_eq!(sky.road_weather(pass),(1.,0.));
        assert!(high.white>0. && high.winter==1.);
        sky.phase = 21.;
        assert_eq!(sky.road_weather(town),(0.,0.));
        assert_eq!(sky.road_weather(pass),(1.,0.));
        sky.phase = 7.35;
        assert_eq!(sky.road_weather(town),(1.,0.));
        sky.day = SEPTEMBER_20;
        assert_eq!(sky.road_weather(pass),(0.,1.));
    }

    #[test]
    fn some_winter_days_bring_snow_to_the_coast_and_others_do_not() {
        let mut sky = DriveSky::default();
        let mut days = Vec::new();
        for _ in 0..WINTER.len() {
            // The most that falls by the water and on the pass, in one cycle; and it is clear when that begins.
            let mut most = [0.0f64; 2];
            for i in 0..960 {
                let white = [2.0, 500.0].map(|up| sky.conditions(&ALASKA, up, 1.0).white);
                assert!(white[1] >= white[0] && (i > 0 || white == [0.0; 2]), "{sky:?}: {white:?}");
                most = [0, 1].map(|k| most[k].max(white[k]));
                sky.step(1.0);
            }
            days.push(most);
        }
        let count = |what: fn(&[f64; 2]) -> bool| days.iter().filter(|d| what(d)).count();
        assert!(count(|d| d[0] > 0.0) >= 2 && count(|d| d[0] == 0.0 && d[1] > 0.0) >= 2 && count(|d| d[1] == 0.0) >= 1, "{days:?}");
        assert!((sky.phase - DriveSky::default().phase).abs() < 1e-6, "then the weather begins again: {}", sky.phase);
        // Skipping on by hand goes through all of them too.
        let mut fronts = std::collections::BTreeSet::new();
        for _ in 0..4 * WINTER.len() {
            sky.cycle();
            fronts.insert((sky.phase / 4.0) as usize);
        }
        assert_eq!(fronts.len(), WINTER.len());
    }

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
