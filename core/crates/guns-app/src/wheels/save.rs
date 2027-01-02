//! Persistent free-drive state kept beside Settings and Career: exact place, heading, vehicle,
//! fuel, cosmetic wear, weather/light phase, radio station, discovered places, and exploration map.
//!
//! Damage-tolerant line format: any unknown or corrupted line is skipped cleanly.

use crate::when::DriveSky;
use crate::wheels::Which;
use crate::wheels::explore::{DiscoveryMap, Exploration};
use crate::wheels::radio::DriveRadio;
use guns_render::guns_world::NEAR_HALF;

#[derive(Clone, Debug, PartialEq)]
pub struct DriveSave {
    pub best: [u32; 4],
    pub event_times: [u32;4],
    pub plough: bool,
    pub plough_star: bool,
    pub engine: bool,
    pub fire_best: u32,
    pub sled_stars: [bool;2],
    /// Kept across trips in memory. A new launch starts with fresh snow.
    pub snow_cuts: Vec<[[u64;16];2]>,
    pub stamps: u16,
    pub roadside: [u32;8],
    pub jumps: [u32;4],
    /// Drone race best finish `(best_place 1..=6, best_ticks at 120 Hz)`.
    pub derby_best: Option<(u8, u32)>,
    pub manifest: super::supplies::Manifest,
    pub has_saved: bool,
    pub pacific: bool,
    pub at: [f64; 2],
    /// Select the correct road layer at crossings. Never spawn directly at this height.
    pub level: Option<f64>,
    pub heading: f64,
    pub which: Which,
    pub fuel: f64,
    pub charge: f64,
    pub wear: f32,
    pub sky: DriveSky,
    pub radio: String,
    pub lookouts: u32,
    pub towns: u32,
    pub fuel_stops: u32,
    pub finds: u32,
    /// What has been learned at the wheel: one bit for each lesson. See `wheels::lessons`.
    pub lessons: u8,
    /// The same for whoever has the second car.
    pub second_lessons: u8,
    pub map: DiscoveryMap,
    /// The rally stages' best times, for each kind of car, and the runs that are played again.
    pub stages: super::stages::Records,
}

impl Default for DriveSave {
    fn default() -> DriveSave {
        DriveSave {
            best: [0; 4],
            plough:false,plough_star:false,engine:false,fire_best:0,sled_stars:[false;2],snow_cuts:Vec::new(),
            stamps:0,event_times:[0;4],roadside:[0;8],jumps:[0;4],derby_best:None,
            manifest: Default::default(),
            has_saved: false,
            pacific: false,
            at: [0.0, 0.0],
            level: None,
            heading: 0.0,
            which: Which::Truck,
            fuel: 1.0,
            charge: 1.,
            wear: 0.0,
            sky: DriveSky::default(),
            radio: "turnagain".into(),
            lookouts: 0,
            towns: 0,
            fuel_stops: 0,
            finds: 0,
            lessons: 0,
            second_lessons: 0,
            map: DiscoveryMap::default(),
            stages: Default::default(),
        }
    }
}

impl DriveSave {
    pub fn capture(
        at: [f64; 2],
        heading: f64,
        which: Which,
        wear: f32,
        sky: DriveSky,
        radio: &DriveRadio,
        explore: &Exploration,
    ) -> DriveSave {
        DriveSave {
            best: explore.best,
            plough:false,plough_star:false,engine:false,fire_best:0,sled_stars:[false;2],snow_cuts:Vec::new(),
            stamps:explore.events.stamps.bits, event_times:explore.events.times,roadside:explore.events.records,jumps:[0;4],derby_best:None,
            manifest: explore.manifest,
            has_saved: true,
            pacific: *explore.region == guns_render::guns_world::maps::PACIFIC,
            at,
            level: None,
            heading,
            which,
            charge: 1.,
            fuel: explore.fuel.clamp(0.01, 1.0),
            wear: wear.clamp(0.0, 1.0),
            sky,
            radio: radio.id().into(),
            lookouts: explore.lookouts,
            towns: explore.towns,
            fuel_stops: explore.fuel_stops,
            finds: explore.finds,
            lessons: 0,
            second_lessons: 0,
            map: explore.map.clone(),
            stages: Default::default(),
        }
    }

    pub fn read(bytes: &[u8]) -> DriveSave {
        let mut out = DriveSave::default();
        for line in String::from_utf8_lossy(bytes).lines() {
            let _ = out.read_line(line);
        }
        out
    }

    fn read_line(&mut self, line: &str) -> Option<()> {
        let mut words = line.split_ascii_whitespace();
        match words.next()? {
            key @ ("drive-at" | "drive-pacific-at") => {
                let e: f64 = words.next()?.parse().ok()?;
                let n: f64 = words.next()?.parse().ok()?;
                let h: f64 = words.next()?.parse().ok()?;
                if e.is_finite() && n.is_finite() && h.is_finite() && e.abs() <= NEAR_HALF && n.abs() <= NEAR_HALF {
                    self.pacific = key == "drive-pacific-at";
                    self.at = [e, n];
                    self.level = words.next().and_then(|s| s.parse::<f64>().ok())
                        .filter(|y| (-500.0..=9000.0).contains(y));
                    self.heading = guns_core::math::wrap_pi(h);
                    self.has_saved = true;
                }
            }
            "drive-car" => {
                let which = Which::from_id(words.next()?)?;
                let fuel: f64 = words.next()?.parse().ok()?;
                let wear: f32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0.0);
                if fuel.is_finite() && wear.is_finite() {
                    self.which = which;
                    self.fuel = fuel.clamp(0.01, 1.0);
                    self.wear = wear.clamp(0.0, 1.0);
                }
            }
            "drive-charge" => {
                let level: f64 = words.next()?.parse().ok()?;
                if level.is_finite() { self.charge = level.clamp(0.,1.); }
            }
            "drive-sky" => {
                let hour: f64 = words.next()?.parse().ok()?;
                let phase: f64 = words.next()?.parse().ok()?;
                if hour.is_finite() && phase.is_finite() {
                    self.sky.hour = hour.clamp(6.0, 21.5);
                    self.sky.phase = phase.rem_euclid(crate::when::FRONTS);
                }
            }
            "drive-radio" => {
                let id = words.next()?;
                if id.len() <= 20 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    self.radio = id.into();
                }
            }
            "drive-found" => {
                self.lookouts = u32::from_str_radix(words.next()?, 16).ok()?;
                self.towns = u32::from_str_radix(words.next()?, 16).ok()?;
                self.fuel_stops = u32::from_str_radix(words.next()?, 16).ok()?;
                self.finds = u32::from_str_radix(words.next()?, 16).ok()?;
            }
            "drive-lessons" => {
                // A bit for a lesson there is not is dropped, so that nothing is claimed that was never done.
                self.lessons = super::lessons::kept(words.next()?.parse::<u8>().ok()?);
                self.second_lessons = words.next().and_then(|w| w.parse::<u8>().ok()).map_or(0, super::lessons::kept);
            }
            "drive-sled" => {
                let stars=words.next()?.parse::<u8>().ok().filter(|&n|n<4)?;
                self.sled_stars=[stars&1!=0,stars&2!=0];
            }
            "drive-plough" => {
                self.plough=true;
                self.plough_star=words.next()==Some("star");
            }
            "drive-engine" => {
                self.engine = true;
                self.fire_best = words.next().and_then(|w| w.parse::<u32>().ok()).unwrap_or(0).min(100);
            }
            "drive-stamps" => { self.stamps = words.next()?.parse::<u16>().ok().filter(|&bits|bits<512)?; }
            "drive-events" => {
                let mut values=[0u32;12];
                for v in &mut values { *v=words.next()?.parse().ok()?; }
                self.event_times.copy_from_slice(&values[..4]);
                self.roadside.copy_from_slice(&values[4..]);
            }
            "drive-jumps" => {
                let mut values = [0u32; 4];
                for v in &mut values { *v = words.next()?.parse().ok()?; }
                self.jumps = values;
            }
            "drive-derby" => {
                let place: u8 = words.next()?.parse().ok()?;
                let ticks: u32 = words.next()?.parse().ok()?;
                if (1..=6).contains(&place) && ticks > 0 && words.next().is_none() {
                    self.derby_best = Some((place, ticks));
                }
            }
            "drive-times" => {
                self.best = [words.next()?.parse().ok()?, words.next()?.parse().ok()?, words.next()?.parse().ok()?,
                    words.next().and_then(|n| n.parse().ok()).unwrap_or_default()];
            }
            "drive-supplies" => {
                self.manifest = super::supplies::Manifest::decode(words.next()?.parse().ok()?, words.next()?.parse().ok()?)?;
            }
            "drive-map" => {
                let encoded = words.next().unwrap_or("");
                self.map = DiscoveryMap::decode(encoded);
            }
            "drive-stage" | "drive-ghost" | "drive-lookout" => { self.stages.read_line(line); }
            _ => {}
        }
        Some(())
    }

    pub fn write(&self) -> String {
        if !self.has_saved {
            return String::new();
        }
        // Old builds must never interpret a Pacific location as an Alaska save.
        let key = if self.pacific { "drive-pacific-at" } else { "drive-at" };
        let level = self.level.map_or_else(String::new, |y| format!(" {y:.2}"));
        let mut out = format!(
            "{key} {:.2} {:.2} {:.4}{level}\ndrive-car {} {:.3} {:.3}\ndrive-sky {:.3} {:.3}\ndrive-radio {}\ndrive-found {:x} {:x} {:x} {:x}\n",
            self.at[0],
            self.at[1],
            self.heading,
            self.which.id(),
            self.fuel,
            self.wear,
            self.sky.hour,
            self.sky.phase,
            self.radio,
            self.lookouts,
            self.towns,
            self.fuel_stops,
            self.finds,
        );
        if self.charge < 1. { out.push_str(&format!("drive-charge {:.6}\n",self.charge)); }
        if self.second_lessons!=0 { out+=&format!("drive-lessons {} {}\n",self.lessons,self.second_lessons); }
        else if self.lessons!=0 { out+=&format!("drive-lessons {}\n",self.lessons); }
        let stars=u8::from(self.sled_stars[0])+2*u8::from(self.sled_stars[1]);
        if stars!=0 {out+=&format!("drive-sled {stars}\n");}
        if self.plough { out+=if self.plough_star { "drive-plough star\n" } else { "drive-plough\n" }; }
        if self.engine || self.fire_best > 0 {
            if self.fire_best > 0 {
                out += &format!("drive-engine {}\n", self.fire_best.min(100));
            } else {
                out += "drive-engine\n";
            }
        }
        if self.stamps!=0 { out+=&format!("drive-stamps {}\n",self.stamps); }
        if self.event_times!=[0;4] || self.roadside!=[0;8] {
            out.push_str("drive-events");
            for v in self.event_times.into_iter().chain(self.roadside) { out+=&format!(" {v}"); }
            out.push('\n');
        }
        if self.jumps != [0; 4] {
            out.push_str("drive-jumps");
            for v in self.jumps { out += &format!(" {v}"); }
            out.push('\n');
        }
        if let Some((place, ticks)) = self.derby_best {
            out += &format!("drive-derby {place} {ticks}\n");
        }
        let [a, b, c, gravel] = self.best;
        out += &format!("drive-times {a} {b} {c} {gravel}\n");
        let (done, cargo) = self.manifest.encode();
        out += &format!("drive-supplies {done} {cargo}\n");
        let map_str = self.map.encode();
        if !map_str.is_empty() {
            out += &format!("drive-map {map_str}\n");
        }
        out += &self.stages.write();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_level_is_optional_and_belongs_to_its_own_location() {
        let text = "drive-pacific-at 12 34 0.1 56.78";
        let saved = DriveSave::read(text.as_bytes());
        assert_eq!(DriveSave::read(saved.write().as_bytes()).level,Some(56.78));
        for hint in [""," NaN"," inf"," -9000"," 10000"," invalid"] {
            let old = DriveSave::read(format!("{text}\ndrive-at 1 2 3{hint}").as_bytes());
            assert_eq!(old.level,None);
            assert_eq!(old.at,[1.,2.]);
            assert!(!old.pacific);
        }
    }

    #[test]
    fn drive_save_round_trips_and_survives_damage() {
        let mut ex = Exploration::default();
        ex.map.reveal([-29_120.0, -33_779.0]);
        ex.lookouts = 0b101;
        ex.towns = 0b11;
        ex.fuel_stops = 0b1;
        ex.finds = 0b1101;
        ex.fuel = 0.64;
        ex.manifest = crate::wheels::supplies::Manifest::decode(5, 2).unwrap();
        let sky = DriveSky { day: 263.0, hour: 15.25, phase: 2.35 };
        let radio = DriveRadio::from_id("northbound");
        let saved = DriveSave::capture([-29_120.25, -33_778.5], 1.72, Which::Tourer, 0.25, sky, &radio, &ex);
        let text = saved.write();
        let back = DriveSave::read(text.as_bytes());
        assert!(back.has_saved);
        assert_eq!(back.manifest, ex.manifest);
        for bad in ["1 1", "0 256", "16 0", "x y"] {
            assert_eq!(DriveSave::read(format!("drive-supplies {bad}").as_bytes()).manifest, Default::default());
        }
        assert_eq!(back.which, Which::Tourer);
        assert!((back.at[0] - saved.at[0]).abs() < 0.02 && (back.at[1] - saved.at[1]).abs() < 0.02);
        assert!((back.heading - saved.heading).abs() < 0.001);
        assert!((back.fuel - 0.64).abs() < 0.002 && (back.wear - 0.25).abs() < 0.002);
        assert_eq!((back.lookouts, back.towns, back.fuel_stops, back.finds), (0b101, 0b11, 0b1, 0b1101));
        assert_eq!(back.radio, "northbound");
        assert_eq!(back.map, saved.map);

        // Damaged lines never panic and keep good lines intact.
        let damaged = format!("drive-at nan 9999999 0\ndrive-car spaceship 2.0\n{text}");
        let recovered = DriveSave::read(damaged.as_bytes());
        assert_eq!(recovered.which, Which::Tourer);
        assert!(recovered.has_saved);
    }
}
