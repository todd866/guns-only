//! Free-drive vehicle radio with our own Alaskan music stations and a live coastal road & weather channel.
//!
//! All stations, ensembles, and track titles are invented for this game (no real brands, stations, or songs).
//! Advances deterministically from simulation ticks (`DT`) so replays match bit-for-bit.

use crate::when::{DriveSky, WeatherMood};
use crate::wheels::highway::Milepost;
use guns_core::math::{TAU, sin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub title: &'static str,
    pub ensemble: &'static str,
    /// Duration in seconds.
    pub seconds: u32,
    /// Tempo in beats per minute (used for the visual meter on the radio strip).
    pub bpm: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    pub id: &'static str,
    pub dial: &'static str,
    pub name: &'static str,
    pub style: &'static str,
    pub tracks: &'static [Track],
}

const TURNAGAIN_TRACKS: &[Track] = &[
    Track { title: "LOW TIDE AT POTTER MARSH", ensemble: "SALT FLATS TRIO", seconds: 192, bpm: 88 },
    Track { title: "SPRUCE AND GRAVEL", ensemble: "ALDER CREEK STRINGS", seconds: 214, bpm: 96 },
    Track { title: "MILEPOST FORTY-TWO", ensemble: "NORTH HARBOR FOLK", seconds: 185, bpm: 104 },
    Track { title: "COPPER RAIN", ensemble: "BIRCHLINE DUO", seconds: 228, bpm: 82 },
    Track { title: "CHUGACH EVENING", ensemble: "SALT FLATS TRIO", seconds: 205, bpm: 90 },
];

const NORTHBOUND_TRACKS: &[Track] = &[
    Track { title: "AMBER FOGLAMP", ensemble: "HIGHWAY NINE SYNTH", seconds: 210, bpm: 112 },
    Track { title: "HEADLIGHTS ON THE ARM", ensemble: "COLD COAST TAPE", seconds: 234, bpm: 106 },
    Track { title: "PORTAGE FLATS MIDNIGHT", ensemble: "BOREAL DRIFT", seconds: 248, bpm: 98 },
    Track { title: "CLEAR WINTER AIR", ensemble: "HIGHWAY NINE SYNTH", seconds: 196, bpm: 118 },
    Track { title: "LONG STRAIGHT SOUTH", ensemble: "COLD COAST TAPE", seconds: 220, bpm: 108 },
];

const RAILBELT_TRACKS: &[Track] = &[
    Track { title: "STUDDED TYRES", ensemble: "IRON SIDING", seconds: 178, bpm: 128 },
    Track { title: "FROST HEAVE SHUFFLE", ensemble: "GRAVEL SHOULDER", seconds: 194, bpm: 122 },
    Track { title: "PASS GRADE", ensemble: "IRON SIDING", seconds: 208, bpm: 132 },
    Track { title: "DIESEL MORNING", ensemble: "FOURTH AVENUE FOUR", seconds: 186, bpm: 116 },
    Track { title: "CREEK BRIDGE RUMBLE", ensemble: "GRAVEL SHOULDER", seconds: 202, bpm: 126 },
];

pub const CHANNELS: [Channel; 4] = [
    Channel { id: "turnagain", dial: "91.7 FM", name: "TURNAGAIN FM", style: "COASTAL ACOUSTIC", tracks: TURNAGAIN_TRACKS },
    Channel { id: "northbound", dial: "98.3 FM", name: "NORTHBOUND", style: "NIGHT HIGHWAY SYNTH", tracks: NORTHBOUND_TRACKS },
    Channel { id: "railbelt", dial: "103.5 FM", name: "RAILBELT ROCK", style: "ROADHOUSE GUITAR", tracks: RAILBELT_TRACKS },
    Channel { id: "weather", dial: "1620 AM", name: "ARM ROAD & WEATHER", style: "LIVE HIGHWAY REPORT", tracks: &[] },
];

/// Free-drive vehicle radio state. `station == CHANNELS.len()` means OFF.
#[derive(Clone, Debug, PartialEq)]
pub struct DriveRadio {
    pub station: usize,
    pub clock: f64,
    /// Seconds since the dial was last turned (for brief tuning banner & static sound).
    pub tuned: f64,
}

impl Default for DriveRadio {
    fn default() -> DriveRadio {
        DriveRadio { station: 0, clock: 18.0, tuned: 6.0 }
    }
}

impl DriveRadio {
    pub fn from_id(id: &str) -> DriveRadio {
        if id == "off" {
            return DriveRadio { station: CHANNELS.len(), ..Default::default() };
        }
        let station = CHANNELS.iter().position(|c| c.id == id).unwrap_or(0);
        DriveRadio { station, ..Default::default() }
    }

    pub fn id(&self) -> &'static str {
        CHANNELS.get(self.station).map_or("off", |c| c.id)
    }

    pub fn is_on(&self) -> bool {
        self.station < CHANNELS.len()
    }

    pub fn channel(&self) -> Option<&'static Channel> {
        CHANNELS.get(self.station)
    }

    /// Cycle to the next station, then OFF, then wrap back to station 0.
    pub fn turn(&mut self) {
        self.station = (self.station + 1) % (CHANNELS.len() + 1);
        self.tuned = 0.0;
    }

    /// Advance the continuous broadcast clock by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        self.clock += dt;
        self.tuned = (self.tuned + dt).min(60.0);
    }

    /// Currently playing track on a music station, and seconds elapsed within it.
    pub fn now_playing(&self) -> Option<(&'static Track, f64)> {
        let ch = self.channel()?;
        if ch.tracks.is_empty() {
            return None;
        }
        let total: f64 = ch.tracks.iter().map(|t| f64::from(t.seconds)).sum();
        let mut at = (self.clock + self.station as f64 * 47.0).rem_euclid(total.max(1.0));
        for track in ch.tracks {
            let dur = f64::from(track.seconds);
            if at < dur {
                return Some((track, at));
            }
            at -= dur;
        }
        Some((&ch.tracks[0], 0.0))
    }

    /// Subtle deterministic 4-bar equalizer pulse (0..1) synced to the current track's tempo.
    pub fn levels(&self) -> [f32; 4] {
        let Some((track, at)) = self.now_playing() else {
            return if self.is_on() { [0.25, 0.40, 0.30, 0.20] } else { [0.0; 4] };
        };
        let beat = at * f64::from(track.bpm) / 60.0;
        std::array::from_fn(|i| {
            let f = 1.0 + 0.55 * i as f64;
            let wave = 0.5 + 0.5 * sin(TAU * (beat * f * 0.5 + 0.19 * i as f64));
            (0.22 + 0.72 * wave * wave) as f32
        })
    }

    /// Live status line for the HUD radio strip: music title/ensemble or live weather/highway report.
    pub fn line(&self, sky: &DriveSky, mp: &Milepost) -> Option<String> {
        let ch = self.channel()?;
        if let Some((track, _)) = self.now_playing() {
            return Some(format!("{}  {} - {}", ch.dial, track.title, track.ensemble));
        }
        let condition = match sky.mood() {
            WeatherMood::Clear => "CLEAR SKIES, DRY PAVEMENT",
            WeatherMood::Sunbreaks => "HIGH CLOUD AND SUNBREAKS",
            WeatherMood::CoastalMist => "COASTAL MIST ON TURNAGAIN ARM, HEADLAMPS ADVISED",
            WeatherMood::PassingSquall => "PASSING SQUALL, WATCH GUSTS AT PASS",
        };
        Some(format!("{}  {} {} - {}", ch.dial, mp.stretch, sky.clock_text(), condition))
    }

    /// Dial hum value matching `guns_audio::Heard::dial` (0 off, 1 tuned, 2 tuning static).
    pub fn sound(&self) -> f32 {
        if !self.is_on() {
            0.0
        } else if self.tuned < 0.35 {
            2.0
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::highway;

    #[test]
    fn radio_cycles_stations_and_tracks_advance() {
        let mut r = DriveRadio::default();
        assert!(r.is_on() && r.now_playing().is_some());
        let first = r.now_playing().unwrap().0.title;
        r.step(250.0);
        let later = r.now_playing().unwrap().0.title;
        assert_ne!(first, later, "playlist moves on to next track");

        // Cycle through all 4 channels to OFF and back.
        for _ in 0..CHANNELS.len() {
            r.turn();
        }
        assert!(!r.is_on() && r.sound() == 0.0);
        r.turn();
        assert!(r.is_on() && r.station == 0);

        // Weather station reflects live conditions.
        r.station = 3;
        let line = r.line(&DriveSky::default(), &highway::milepost(highway::DEPARTURE)).unwrap();
        assert!(line.contains("1620 AM") && line.contains("CLEAR SKIES"));
    }
}
