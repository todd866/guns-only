//! Automatic, self-saving persistence for the house, tackle shop, pretend money, gear,
//! trophy wall mounts, and Alaskan Fish Book.
//!
//! Plain text lines beside settings/career: every line is validated independently so a damaged
//! line costs only itself and nothing is ever lost.

use crate::home::fish::{CaughtFish, FishBook, Season, Species};
use crate::home::house::{DOORS, DRAWERS, House, LIGHTS, PLAQUES, TAPS, TV_CHANNELS};
use crate::home::shop::{BUCKET_CAP, Lure, Rod, TackleBox};

/// Complete snapshot of everything saved automatically on change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedHome {
    pub tackle: TackleBox,
    pub book: FishBook,
    pub season: Season,
    pub lights_on: [bool; LIGHTS],
    pub taps_on: [bool; TAPS],
    pub doors_open: [bool; DOORS],
    pub drawers_open: [bool; DRAWERS],
    pub tv_channel: u8,
    pub mounts: [Option<CaughtFish>; PLAQUES],
    pub dog_pets: u32,
}

impl SavedHome {
    pub fn from_live(tackle: &TackleBox, book: &FishBook, season: Season, house: &House, dog_pets: u32) -> SavedHome {
        SavedHome {
            tackle: tackle.clone(),
            book: book.clone(),
            season,
            lights_on: house.lights_on,
            taps_on: house.taps_on,
            doors_open: house.doors_open,
            drawers_open: house.drawers_open,
            tv_channel: house.tv_channel,
            mounts: house.mounts,
            dog_pets,
        }
    }

    pub fn write(&self) -> String {
        let mut out = format!("coins {}\n", self.tackle.coins);
        let rods: Vec<_> = Rod::ALL.iter().filter(|r| self.tackle.has_rod(**r)).map(|r| r.spec().id).collect();
        if !rods.is_empty() {
            out += &format!("rods {}\n", rods.join(" "));
        }
        let lures: Vec<_> = Lure::ALL.iter().filter(|l| self.tackle.has_lure(**l)).map(|l| l.spec().id).collect();
        if !lures.is_empty() {
            out += &format!("lures {}\n", lures.join(" "));
        }
        out += &format!("equip {} {}\n", self.tackle.equipped_rod.spec().id, self.tackle.equipped_lure.spec().id);
        out += &format!("season {}\n", self.season.key());
        for (i, sp) in Species::ALL.iter().enumerate() {
            let e = self.book.entries[i];
            if e.count > 0 {
                out += &format!("book {} {} {}\n", sp.info().id, e.count, e.best_cm);
            }
        }
        for f in &self.tackle.bucket {
            out += &format!("bucket {} {} {}\n", f.species.info().id, f.length_cm, f.season.key());
        }
        for (i, m) in self.mounts.iter().enumerate() {
            if let Some(f) = m {
                out += &format!("mount {} {} {} {}\n", i, f.species.info().id, f.length_cm, f.season.key());
            }
        }
        let bits = |arr: &[bool]| arr.iter().map(|b| if *b { '1' } else { '0' }).collect::<String>();
        out += &format!(
            "house {} {} {} {} {}\n",
            bits(&self.lights_on),
            bits(&self.taps_on),
            bits(&self.doors_open),
            bits(&self.drawers_open),
            self.tv_channel
        );
        if self.dog_pets > 0 {
            out += &format!("dog {}\n", self.dog_pets);
        }
        out
    }

    pub fn read(bytes: &[u8]) -> SavedHome {
        let mut out = SavedHome {
            lights_on: House::default().lights_on,
            ..Default::default()
        };
        for line in String::from_utf8_lossy(bytes).lines() {
            let _ = out.read_line(line);
        }
        out
    }

    fn read_line(&mut self, line: &str) -> Option<()> {
        let mut w = line.split_ascii_whitespace();
        match w.next()? {
            "coins" => self.tackle.coins = w.next()?.parse::<u32>().ok()?.min(999_999),
            "rods" => {
                self.tackle.owned_rods = 0;
                for id in w {
                    if let Some(r) = Rod::read(id) {
                        self.tackle.owned_rods |= r.bit();
                    }
                }
            }
            "lures" => {
                self.tackle.owned_lures = 0;
                for id in w {
                    if let Some(l) = Lure::read(id) {
                        self.tackle.owned_lures |= l.bit();
                    }
                }
            }
            "equip" => {
                if let Some(r) = Rod::read(w.next()?) {
                    self.tackle.equipped_rod = r;
                }
                if let Some(l) = Lure::read(w.next()?) {
                    self.tackle.equipped_lure = l;
                }
            }
            "season" => {
                self.season = Season::read(w.next()?)?;
            }
            "book" => {
                let sp = Species::read(w.next()?)?;
                let count = w.next()?.parse::<u32>().ok()?;
                let best_cm = w.next()?.parse::<u16>().ok()?.clamp(10, 150);
                self.book.entries[sp as usize] = crate::home::fish::BookEntry { count, best_cm };
            }
            "bucket" => {
                if self.tackle.bucket.len() < BUCKET_CAP {
                    let sp = Species::read(w.next()?)?;
                    let cm = w.next()?.parse::<u16>().ok()?.clamp(10, 150);
                    let season = Season::read(w.next()?)?;
                    self.tackle.bucket.push(CaughtFish::from_length(sp, cm, season));
                }
            }
            "mount" => {
                let slot = w.next()?.parse::<usize>().ok()?;
                if slot < PLAQUES {
                    let sp = Species::read(w.next()?)?;
                    let cm = w.next()?.parse::<u16>().ok()?.clamp(10, 150);
                    let season = Season::read(w.next()?)?;
                    self.mounts[slot] = Some(CaughtFish::from_length(sp, cm, season));
                }
            }
            "house" => {
                let fill = |s: &str, out: &mut [bool]| {
                    for (dst, ch) in out.iter_mut().zip(s.bytes()) {
                        *dst = ch == b'1';
                    }
                };
                fill(w.next()?, &mut self.lights_on);
                fill(w.next()?, &mut self.taps_on);
                fill(w.next()?, &mut self.doors_open);
                fill(w.next()?, &mut self.drawers_open);
                self.tv_channel = w.next()?.parse::<u8>().ok()? % TV_CHANNELS;
            }
            "dog" => self.dog_pets = w.next()?.parse::<u32>().ok()?,
            _ => {}
        }
        Some(())
    }
}
