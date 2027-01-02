//! From the road: the station, the engine, the callout, the hose and the cannon on the roof.

pub mod fight;
#[cfg(test)]
mod playtest;
pub mod station;

pub use fight::{Mode, SeatFire};
pub use station::Station;

use super::{Blaze, Outcome, SHED_AT, Site, child_tuning};
use crate::land::Land;
use crate::wheels::{Wheels, Which};
use guns_core::math::{sin_cos, sq};
use guns_core::{DT, V3, v3};
use guns_render::guns_life::Puff;
use guns_render::guns_life::fire::{Air, Tuning, Yard};
use guns_render::guns_world::maps;

/// Ten-minute minimum cooldown between roadside fires (seconds).
pub const ROADSIDE_COOLDOWN: f64 = 600.0;
/// Seconds the station alarm bell rings on a callout.
pub const BELL_SECONDS: f64 = 4.5;
/// Three-second look at the shed once a fire is out or lost.
pub const END_SECONDS: f64 = 3.0;

/// Cached 2 m ice-slip grid copied from `Fire::slip` so every wheel and boot reads frozen runoff
/// without changing `Wheels::tick`'s signature. Stays frozen after the fire is out until thawed/left.
#[derive(Clone, Debug, Default)]
pub struct IceRink {
    from: [f64; 2],
    cells: Vec<u8>,
}

impl IceRink {
    pub fn update_from(&mut self, blaze: &Blaze) {
        let Some(yard) = blaze.fire.yard() else { return };
        self.from = [yard.from.x, yard.from.z];
        let total = Yard::SIDE * Yard::SIDE;
        if self.cells.len() != total {
            self.cells.resize(total, 0);
        } else {
            self.cells.fill(0);
        }
        for (pos, _water, _ice) in yard.squares() {
            let slip = blaze.fire.slip(pos);
            if slip > 0.001 {
                let gx = ((pos.x - self.from[0]) / Yard::SQUARE) as isize;
                let gz = ((pos.z - self.from[1]) / Yard::SQUARE) as isize;
                if (0..Yard::SIDE as isize).contains(&gx) && (0..Yard::SIDE as isize).contains(&gz) {
                    let idx = gz as usize * Yard::SIDE + gx as usize;
                    self.cells[idx] = (slip.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
    }

    pub fn slip_at(&self, x: f64, z: f64) -> f64 {
        if self.cells.is_empty() {
            return 0.0;
        }
        let gx = ((x - self.from[0]) / Yard::SQUARE).floor() as isize;
        let gz = ((z - self.from[1]) / Yard::SQUARE).floor() as isize;
        if !(0..Yard::SIDE as isize).contains(&gx) || !(0..Yard::SIDE as isize).contains(&gz) {
            return 0.0;
        }
        f64::from(self.cells[gz as usize * Yard::SIDE + gx as usize]) / 255.0
    }
}

/// Ongoing fire-engine duty state held on [`Wheels`].
#[derive(Clone, Debug)]
pub struct Duty {
    /// Seconds left for the station brass alarm bell to ring.
    pub bell_left: f64,
    /// Minimum seconds until another roadside smoke encounter may start.
    pub cooldown: f64,
    /// Location of the active fire, for the minimap ring pointer and audio.
    pub active_at: Option<[f64; 2]>,
    /// Whether the current fire was started by climbing into the fire engine (vs driving past smoke).
    pub called_out: bool,
    /// True once a player has worked at this fire (cannon or hose), so driving away ends it quietly.
    pub was_at_fire: bool,
    /// Per-seat cannon / handheld hose state.
    pub seats: [SeatFire; 2],
    /// True when Player 2 is riding in the officer's second seat of Player 1's fire engine.
    pub passenger: bool,
    /// Frozen yard runoff copied from `Fire::slip` for every wheel and boot near the fire.
    pub rink: IceRink,
    /// Seconds each seat's vehicle has been spinning wheels on ice under throttle (lets tyres bite free within 10 s).
    pub ice_spin: [f64; 2],
    /// Single-shot control hint state (shown once in a player's life at their first fire).
    pub taught_water: bool,
    pub hint_shown: bool,
    pub hint_left: f64,
    /// Whether the shed has already burned out today (stays charred until the next day).
    pub shed_charred: bool,
    /// Day index on which the shed was charred.
    pub charred_day: i32,
    /// Best saved percentage (0..100), persisted in `DriveSave`.
    pub best_saved: u32,
    /// Three-second end look timer after a fire finishes (`Saved` or `Lost`).
    pub end_left: f64,
    /// Seconds elapsed since the fire finished (drives last steam & collapse sparks).
    pub end_age: f64,
    /// Outcome shown during the three-second end look.
    pub end_outcome: Option<Outcome>,
    /// Shed world position remembered for end-of-fire steam & collapse sparks.
    pub end_at: Option<V3>,
    /// The one line of result, the same for every way of fighting a fire ([`super::journey::result`]).
    pub end_text: String,
    /// Seconds left for a call on the radio to be answered by turning towards it.
    pub call_left: f64,
    /// How much of the fire still burns, 0..1, for the bar everybody at a fire sees ([`super::journey::still_burning`]).
    pub burning: f32,
    /// How far the nearest of them was from the fire on the last tick, to tell going from ignoring.
    call_far: f64,
    /// True once the current blaze's outcome has been recorded.
    end_recorded: bool,
    /// Whether each seat was in `Which::FireEngine` on the previous tick (detects fresh entry).
    in_engine: [bool; 2],
    /// Deterministic callout counter for varying fire seeds.
    calls: u32,
    /// Current audio levels `(bell, water, roar)` in `0..1`.
    pub sound_bell: f32,
    pub sound_water: f32,
    pub sound_roar: f32,
}

impl Default for Duty {
    fn default() -> Duty {
        Duty {
            bell_left: 0.0,
            cooldown: 0.0,
            active_at: None,
            called_out: false,
            was_at_fire: false,
            seats: [SeatFire::default(); 2],
            passenger: false,
            rink: IceRink::default(),
            ice_spin: [0.0; 2],
            taught_water: false,
            hint_shown: false,
            hint_left: 0.0,
            shed_charred: false,
            charred_day: -1,
            best_saved: 0,
            end_left: 0.0,
            end_age: 0.0,
            end_outcome: None,
            end_at: None,
            end_text: String::new(),
            call_left: 0.0,
            burning: 0.0,
            call_far: f64::INFINITY,
            end_recorded: false,
            in_engine: [false; 2],
            calls: 0,
            sound_bell: 0.0,
            sound_water: 0.0,
            sound_roar: 0.0,
        }
    }
}

impl Duty {
    /// Build fire weather conditions directly from the open-world sky.
    pub fn air_of(wheels: &Wheels) -> Air {
        let cold = if wheels.sky.snowy() { -6.0 } else { 14.0 };
        let wind = wheels.sky.wind();
        Air {
            wind: if wind.length_sq() > 0.1 { wind } else { guns_core::v3(2.2, 0.0, 1.0) },
            cold,
            drought: 0.35,
        }
    }

    pub fn tuning(easy: bool) -> Tuning {
        if easy { child_tuning() } else { Tuning::default() }
    }

    /// True when the compact water tank gauge should appear on `pane` (only while at the fire or refilling).
    pub fn show_gauge(&self, pane: usize) -> bool {
        let s = &self.seats[pane.min(1)];
        s.mode != Mode::Off || s.refilling
    }

    /// True when `seat` is currently using throttle as roof cannon instead of driving.
    pub fn in_cannon(&self, seat: usize) -> bool {
        self.seats[seat.min(1)].mode == Mode::Cannon
    }

    /// Current 3D landing ring position for `pane`, if aiming cannon or hose.
    pub fn aim_ring(&self, pane: usize) -> Option<guns_core::V3> {
        let s = &self.seats[pane.min(1)];
        (s.mode != Mode::Off).then_some(s.aim_at).flatten()
    }

    /// One short end line during the 3-second look after putting a fire out; none when lost (no scolding).
    pub fn end_line(&self) -> Option<String> {
        if self.end_left <= 0.0 {
            return None;
        }
        match self.end_outcome? {
            Outcome::Saved(_) => Some(format!("{}   BEST {}%", self.end_text, self.best_saved)),
            Outcome::Lost => None,
        }
    }

    /// Emit last steam wisps (when saved) or roof-collapse sparks and ash (when lost) during the 3-second end look.
    pub fn end_puffs(&self, out: &mut Vec<Puff>) {
        if self.end_left <= 0.0 {
            return;
        }
        let Some(mid) = self.end_at else { return };
        let t = self.end_age;
        match self.end_outcome {
            Some(Outcome::Saved(_)) => {
                let fade = (self.end_left / END_SECONDS).clamp(0.0, 1.0) as f32;
                for i in 0..8 {
                    let a = i as f64 * 0.785 + t * 0.4;
                    let (sa, ca) = sin_cos(a);
                    let r = 1.6 + (i % 3) as f64 * 1.1;
                    let rise = 1.4 + t * (1.2 + (i % 4) as f64 * 0.35);
                    out.push(Puff {
                        at: mid + v3(ca * r, rise, sa * r),
                        radius: (1.0 + t * 0.45) as f32,
                        thick: 0.28 * fade,
                        color: [0.88, 0.90, 0.93],
                        above: rise as f32,
                        seed: (i as f32) * 0.123,
                        age: t as f32,
                        lies: 0.0,
                    });
                }
            }
            Some(Outcome::Lost) => {
                // Collapsing roof ash cloud + rising bright orange sparks.
                let fade = (self.end_left / END_SECONDS).clamp(0.0, 1.0) as f32;
                for i in 0..6 {
                    let a = i as f64 * 1.05;
                    let (sa, ca) = sin_cos(a);
                    let spread = 1.2 + t * 1.8;
                    let y = (3.8 - t * 0.9).max(1.2) + (i % 2) as f64 * 0.6;
                    out.push(Puff {
                        at: mid + v3(ca * spread, y, sa * spread),
                        radius: (2.2 + t * 1.1) as f32,
                        thick: 0.52 * fade,
                        color: [0.16, 0.15, 0.14],
                        above: y as f32,
                        seed: (i as f32) * 0.17,
                        age: t as f32,
                        lies: 0.0,
                    });
                }
                for i in 0..14 {
                    let a = i as f64 * 2.399 + t * 0.7;
                    let (sa, ca) = sin_cos(a);
                    let r = 0.8 + (i % 5) as f64 * 0.9 + t * 1.4;
                    let rise = 2.6 + t * (2.6 + (i % 4) as f64 * 0.7);
                    out.push(Puff {
                        at: mid + v3(ca * r, rise, sa * r),
                        radius: (0.28 + (i % 3) as f64 * 0.08) as f32,
                        thick: 0.88 * fade,
                        color: [1.0, 0.52, 0.08],
                        above: rise as f32,
                        seed: (i as f32) * 0.071,
                        age: t as f32,
                        lies: 0.0,
                    });
                }
            }
            None => {}
        }
    }

    /// Frozen runoff slip (`0..1`) at world `[x, z]`, directly from `Fire::slip`.
    pub fn ice_at(&self, x: f64, z: f64) -> f64 {
        self.rink.slip_at(x, z)
    }

    /// Apply frozen runoff ice grip reduction to a wheel `Footing` for `seat`, while letting
    /// sustained wheelspin chew enough glaze after a few seconds so nobody ever gets stranded (> 10 s).
    pub fn apply_wheel_ice(&self, seat: usize, x: f64, z: f64, foot: &mut guns_flight::car::Footing) {
        let slip = self.rink.slip_at(x, z);
        if slip <= 0.01 {
            return;
        }
        // Starts glassy (~0.15 grip -> hilarious wheelspin & wide slides), then tyres chew/warm
        // a little bite after 2..6 seconds of throttle so the engine always comes free within 10 s.
        let bite = ((self.ice_spin[seat.min(1)] - 1.8) / 3.8).clamp(0.0, 1.0);
        let floor_factor = 0.15 + 0.19 * bite;
        let factor = 1.0 - (1.0 - floor_factor) * slip;
        foot.grip *= factor;
        foot.soft *= 1.0 - 0.55 * slip;
    }
}

/// Advance fire-engine callouts, bell, roadside encounters, and audio levels by one simulation tick.
pub fn step(wheels: &mut Wheels, blaze: &mut Option<Box<Blaze>>, land: &dyn Land, easy: bool) {
    if !wheels.is_open_world() || *land.map() != maps::ALASKA {
        wheels.fire_duty.sound_bell = 0.0;
        wheels.fire_duty.sound_water = 0.0;
        wheels.fire_duty.sound_roar = 0.0;
        return;
    }

    let day = wheels.sky.day.floor() as i32;
    if wheels.fire_duty.shed_charred && day != wheels.fire_duty.charred_day {
        wheels.fire_duty.shed_charred = false;
        wheels.fire_duty.end_recorded = false;
        wheels.fire_duty.end_outcome = None;
        wheels.fire_duty.end_left = 0.0;
        wheels.fire_duty.rink = IceRink::default();
        *blaze = None;
    }

    wheels.fire_duty.bell_left = (wheels.fire_duty.bell_left - DT).max(0.0);
    wheels.fire_duty.cooldown = (wheels.fire_duty.cooldown - DT).max(0.0);
    if wheels.fire_duty.end_left > 0.0 {
        wheels.fire_duty.end_left = (wheels.fire_duty.end_left - DT).max(0.0);
        wheels.fire_duty.end_age += DT;
        if wheels.fire_duty.end_left == 0.0 {
            wheels.fire_duty.was_at_fire = false;
        }
    }

    // Detect either seat climbing into the fire engine.
    let now_in = [
        wheels.which == Which::FireEngine && !wheels.is_walking() && wheels.jet_for(0).is_none(),
        wheels
            .companion()
            .is_some_and(|c| c.which == Which::FireEngine && c.person().is_none() && wheels.jet_for(1).is_none()),
    ];
    let mut newly_seated = false;
    for seat in 0..2 {
        if now_in[seat] && !wheels.fire_duty.in_engine[seat] {
            newly_seated = true;
            wheels.fire_rig[seat].lamps = true;
        }
    }
    wheels.fire_duty.in_engine = now_in;

    // 1. Sitting in the fire engine rings the bell and dispatches a shed fire to the south.
    if newly_seated && blaze.is_none() && !wheels.fire_duty.shed_charred {
        wheels.fire_duty.calls = wheels.fire_duty.calls.wrapping_add(1);
        let seed = 0xF1AE_0000u32.wrapping_add(wheels.fire_duty.calls);
        let air = Duty::air_of(wheels);
        let b = Blaze::begin(Site::Shed, seed, land, air, Duty::tuning(easy));
        let mid = b.middle();
        *blaze = Some(Box::new(b));
        wheels.fire_duty.bell_left = BELL_SECONDS;
        wheels.fire_duty.active_at = Some([mid.x, mid.z]);
        wheels.fire_duty.called_out = true;
        wheels.fire_duty.was_at_fire = false;
        wheels.fire_duty.end_recorded = false;
        wheels.fire_duty.end_left = 0.0;
        wheels.fire_duty.end_outcome = None;
        wheels.fire_duty.cooldown = ROADSIDE_COOLDOWN;
    }

    // 2. Without going to the station: a call on the radio now and then while driving and doing nothing else, never
    // twice in 10 minutes. Going is driving there; ignoring it is driving on (see `journey`).
    wheels.fire_duty.call_left = (wheels.fire_duty.call_left - DT).max(0.0);
    let busy = wheels.is_side_activity();
    if blaze.is_none() && !busy && !wheels.fire_duty.shed_charred && wheels.fire_duty.cooldown <= 0.0 {
        let p = wheels.car.pos;
        let dist_sq = sq(p.x - SHED_AT[0]) + sq(p.z - SHED_AT[1]);
        if wheels.car.speed().abs() > 2.0 && (sq(140.0)..sq(3_000.0)).contains(&dist_sq) {
            wheels.fire_duty.call_left = super::journey::CALL_SECONDS;
            wheels.fire_duty.call_far = dist_sq.sqrt();
            wheels.fire_duty.calls = wheels.fire_duty.calls.wrapping_add(1);
            let seed = 0xA0AD_0000u32.wrapping_add(wheels.fire_duty.calls);
            let air = Duty::air_of(wheels);
            let b = Blaze::begin(Site::Shed, seed, land, air, Duty::tuning(easy));
            let mid = b.middle();
            *blaze = Some(Box::new(b));
            wheels.fire_duty.active_at = Some([mid.x, mid.z]);
            wheels.fire_duty.called_out = false;
            wheels.fire_duty.was_at_fire = false;
            wheels.fire_duty.end_recorded = false;
            wheels.fire_duty.end_left = 0.0;
            wheels.fire_duty.end_outcome = None;
            wheels.fire_duty.cooldown = ROADSIDE_COOLDOWN;
        }
    }

    // 3. Driving past an active roadside fire without stopping clears it quietly; nothing bad comes of it.
    // The fire on the hillside is not the engine's: it belongs to whoever flies there.
    if let Some(b) = blaze.as_ref().filter(|b| b.site == Site::Shed) {
        let mid = b.middle();
        if let Some(outcome) = b.outcome() {
            // Fire finished (Out or Lost): record once, start 3 s look, keep black shed until next day.
            wheels.fire_duty.active_at = None;
            if !wheels.fire_duty.end_recorded {
                wheels.fire_duty.end_recorded = true;
                wheels.fire_duty.shed_charred = true;
                wheels.fire_duty.charred_day = day;
                wheels.fire_duty.end_outcome = Some(outcome);
                wheels.fire_duty.end_text = super::journey::result(b, outcome);
                wheels.fire_duty.end_at = Some(mid);
                wheels.fire_duty.end_age = 0.0;
                // Only pause for the 3-second look if a player is actually near the shed.
                let near_sq = wheels
                    .positions()
                    .into_iter()
                    .map(|p| sq(p.x - mid.x) + sq(p.z - mid.z))
                    .fold(f64::INFINITY, f64::min);
                wheels.fire_duty.end_left = if near_sq < sq(90.0) { END_SECONDS } else { 0.0 };
                for seat in 0..2 {
                    if now_in[seat] {
                        wheels.fire_rig[seat].lamps = true;
                    }
                }
                if let Outcome::Saved(share) = outcome {
                    let pct = (share * 100.0).round().clamp(0.0, 100.0) as u32;
                    if pct > wheels.fire_duty.best_saved {
                        wheels.fire_duty.best_saved = pct;
                    }
                    wheels.explore.dirty = true;
                }
            }
        } else {
            let near_sq = wheels
                .positions()
                .into_iter()
                .map(|p| sq(p.x - mid.x) + sq(p.z - mid.z))
                .fold(f64::INFINITY, f64::min);
            // Turning towards it answers the call; driving away from it, or letting it wait, lets it go.
            let near = near_sq.sqrt();
            let going = near < wheels.fire_duty.call_far - 1e-3;
            let leaving = near > wheels.fire_duty.call_far + 1e-3;
            wheels.fire_duty.call_far = near;
            if going && wheels.fire_duty.call_left > 0.0 {
                wheels.fire_duty.call_left = super::journey::CALL_SECONDS;
            }
            if !wheels.fire_duty.called_out && near_sq > sq(750.0) && (leaving || wheels.fire_duty.call_left <= 0.0) {
                *blaze = None;
                wheels.fire_duty.active_at = None;
            } else {
                wheels.fire_duty.active_at = Some([mid.x, mid.z]);
            }
        }
    } else {
        wheels.fire_duty.active_at = None;
    }

    // Clear second-seat passenger if Player 1 no longer has the fire engine or Player 2 left.
    if wheels.which != Which::FireEngine || wheels.companion().is_none() {
        wheels.fire_duty.passenger = false;
    }

    wheels.fire_duty.burning = blaze.as_ref().map_or(0.0, |b| super::journey::still_burning(b));

    // 4. Roof cannon, handheld hose, tank refill, and one-shot hint.
    fight::step_fight(wheels, blaze, land, easy);
    fight::tick_hint(&mut wheels.fire_duty);

    // 4b. Snapshot Fire::slip into the shared IceRink so every wheel & boot feels frozen runoff.
    if let Some(b) = blaze.as_ref() && b.fire.age().is_multiple_of(12) {
        wheels.fire_duty.rink.update_from(b);
    }
    // Track sustained wheelspin on ice so vehicles spin hilariously at first, yet always break free within 10 s.
    for seat in 0..2 {
        let on_ice = if seat == 0 {
            let slip = wheels.fire_duty.ice_at(wheels.car.pos.x, wheels.car.pos.z);
            slip > 0.15 && wheels.car.push > 0.15 && wheels.car.speed().abs() < 3.5
        } else {
            wheels.companion().is_some_and(|c| {
                let slip = wheels.fire_duty.ice_at(c.car.pos.x, c.car.pos.z);
                slip > 0.15 && c.car.push > 0.15 && c.car.speed().abs() < 3.5
            })
        };
        if on_ice {
            wheels.fire_duty.ice_spin[seat] = (wheels.fire_duty.ice_spin[seat] + DT).min(8.0);
        } else {
            wheels.fire_duty.ice_spin[seat] = (wheels.fire_duty.ice_spin[seat] - DT * 1.5).max(0.0);
        }
    }

    // 5. Update station bell & fire roar audio cues based on distance.
    let ear = wheels.car.pos;
    let bell_dist = (ear - wheels.fire_station.at).length();
    wheels.fire_duty.sound_bell = if wheels.fire_duty.bell_left > 0.0 && bell_dist < 180.0 {
        (1.0 - bell_dist / 180.0).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    wheels.fire_duty.sound_roar = if let Some(b) = blaze.as_ref() {
        let dist = (ear - b.middle()).length();
        let power = (b.fire.power() / 8_000.0).clamp(0.0, 1.0);
        if dist < 110.0 && power > 0.02 {
            (power * (1.0 - dist / 110.0)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    } else {
        0.0
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Land;
    use crate::wheels::{Wheels, Which, cars::Way, save::DriveSave};
    use guns_core::{Device, DeviceInput, button, key};
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::{Arc, LazyLock};

    static ALASKA: LazyLock<crate::Terrain> = LazyLock::new(|| {
        let read = |name: &str| {
            std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        crate::Terrain::new(ground, Some(towns))
            .with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    });

    #[test]
    fn station_sits_on_level_open_ground_beside_the_street_with_engine_outside() {
        let land = &*ALASKA;
        let st = Station::lay(land);
        assert!(st.present);
        let dep = crate::wheels::highway::DEPARTURE;
        let dist_dep = (sq(st.at.x - dep[0]) + sq(st.at.z - dep[1])).sqrt();
        assert!((180.0..380.0).contains(&dist_dep), "distance from departure {dist_dep:.1} m");
        let h0 = land.height(st.at.x, st.at.z);
        let h_eng = land.height(st.engine_at[0], st.engine_at[1]);
        assert!((h0 - h_eng).abs() < 1.8, "slope between station {h0:.2} and engine {h_eng:.2}");
        for s in &st.solids {
            assert!(s.holds(guns_core::v3(st.engine_at[0], h_eng, st.engine_at[1])).is_none());
        }
        assert!(st.hydrants.len() >= 2);
        assert!(st.near_water(st.engine_at));
    }

    #[test]
    fn driving_up_to_station_swaps_into_fire_engine_and_unlocks_car_strip() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        assert!(w.fire_station.present);
        assert!(!w.cars.engine);
        assert_eq!(w.cars.next(Which::Truck, Way::Back), Which::Snowmobile);
        let at = w.fire_station.engine_at;
        w.stand([at[0] + 4.0, at[1]], w.fire_station.engine_heading, land);
        assert!(w.take_fire_engine(0, land, &Default::default()));
        assert_eq!(w.which, Which::FireEngine);
        w.tick(land, None, &[]);
        assert!(w.cars.engine);
        assert_eq!(w.cars.next(Which::Snowmobile, Way::Back), Which::FireEngine);
        let save = DriveSave::read(w.snapshot().write().as_bytes());
        assert!(save.engine);
        assert_eq!(save.which, Which::FireEngine);
        let w2 = Wheels::free_drive(land, Some(&save));
        assert!(w2.cars.engine);
        assert_eq!(w2.which, Which::FireEngine);
    }

    #[test]
    fn sitting_in_engine_rings_bell_starts_south_fire_and_siren_toggles_or_honks() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        let mut blaze = None;
        let at = w.fire_station.engine_at;
        w.stand([at[0] + 4.0, at[1]], w.fire_station.engine_heading, land);
        assert!(w.take_fire_engine(0, land, &Default::default()));
        step(&mut w, &mut blaze, land, true);
        assert!(blaze.is_some(), "sitting in fire engine must start a fire");
        assert!(w.fire_duty.bell_left > 4.0, "station bell must ring on callout");
        assert!(w.fire_rig[0].lamps, "roof lamps must turn on when seated");
        let fire_at = w.fire_duty.active_at.expect("map ring target");
        assert!(fire_at[1] < w.fire_station.at.z - 400.0, "fire must be to the south of the station");

        // Short press toggles siren on, second short press toggles off; hold sounds horn without flipping siren
        let tap = DeviceInput { device: Device::Pad as u32, pressed: button::X, buttons: 0, ..Default::default() };
        assert!(!w.fire_rig[0].siren);
        assert!(!w.fire_rig[0].read_horn(&tap, 1.0 / 60.0));
        assert!(w.fire_rig[0].siren);
        assert!(!w.fire_rig[0].read_horn(&tap, 1.0 / 60.0));
        assert!(!w.fire_rig[0].siren);

        // Hold horn for 0.5 s: air horn sounds while held, siren stays off on release
        let press_hold = DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::H, keys: key::H, ..Default::default() };
        let hold = DeviceInput { device: Device::Keyboard as u32, keys: key::H, ..Default::default() };
        w.fire_rig[0].read_horn(&press_hold, 1.0 / 60.0);
        let mut honked = false;
        for _ in 0..30 {
            honked |= w.fire_rig[0].read_horn(&hold, 1.0 / 60.0);
        }
        assert!(honked, "holding horn button must sound the horn");
        w.fire_rig[0].read_horn(&DeviceInput::default(), 1.0 / 60.0);
        assert!(!w.fire_rig[0].siren, "holding horn must not flip siren");
    }

    #[test]
    fn roadside_smoke_appears_while_driving_clears_when_passed_and_respects_ten_minute_cooldown() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        let mut blaze = None;
        // Approach the shed in the regular pickup without visiting the station
        w.stand([SHED_AT[0], SHED_AT[1] + 300.0], guns_core::math::PI, land);
        w.car.vel = guns_core::v3(0.0, 0.0, -12.0);
        step(&mut w, &mut blaze, land, true);
        assert!(blaze.is_some(), "smoke beside the road should start while driving near");
        assert!(!w.fire_duty.called_out);
        assert!(w.fire_duty.cooldown >= 599.0);

        // Drive past (> 750 m away): fire clears quietly and nothing bad happens
        w.stand([SHED_AT[0], SHED_AT[1] - 900.0], guns_core::math::PI, land);
        step(&mut w, &mut blaze, land, true);
        assert!(blaze.is_none(), "driving past should clear roadside fire quietly");

        // Come back immediately: cooldown prevents a second fire within 10 minutes
        w.stand([SHED_AT[0], SHED_AT[1] + 300.0], guns_core::math::PI, land);
        w.car.vel = guns_core::v3(0.0, 0.0, -12.0);
        step(&mut w, &mut blaze, land, true);
        assert!(blaze.is_none(), "must not start a second roadside fire within 10 minutes");
    }

    #[test]
    fn siren_pulls_traffic_over_and_stops_further_ahead_than_horn() {
        use guns_render::guns_life::route::{Manner, Route, Surface};
        use guns_render::guns_life::traffic::{Road, Vehicle};
        use guns_render::guns_life::Shape;
        let line: Vec<[f64; 2]> = (0..=40).map(|i| [0.0, i as f64 * 10.0]).collect();
        let route = Arc::new(Route::there_and_back(&line, &Manner::road(Surface::Paved, 15.0), &guns_render::guns_life::country::Prairie));
        let mut road_plain = Road { route: route.clone(), vehicles: vec![Vehicle::new(Shape::Car, 12.0, 1)], train: None };
        let mut road_siren = Road { route, vehicles: vec![Vehicle::new(Shape::Car, 12.0, 1)], train: None };
        // Place the fire engine 140 m away (beyond the 90 m normal give_way range, inside 180 m siren range)
        let car_at = road_plain.route.at_time(12.0).at;
        let engine_at = car_at + guns_core::v3(0.0, 0.0, 140.0);
        for _ in 0..360 {
            road_plain.give_way(&[engine_at], &[], 0.0, DT);
            road_siren.give_way_siren(&[engine_at], &[engine_at], &[], 0.0, DT);
        }
        assert!(road_plain.vehicles[0].pace > 0.99, "normal traffic ignores 140 m obstacle");
        assert!(road_siren.vehicles[0].pace < 0.05, "siren must stop traffic 140 m away, pace={}", road_siren.vehicles[0].pace);
        assert!(road_siren.vehicles[0].pulled_over > 0.8, "siren must pull traffic over to shoulder, pulled={}", road_siren.vehicles[0].pulled_over);
    }

    #[test]
    fn cannon_at_fire_uses_throttle_32_lps_easy_aim_recoil_and_hydrant_refill() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        w.pick_car(Which::FireEngine, land);
        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 7, land, Duty::air_of(&w), Duty::tuning(true))));
        let mid = blaze.as_ref().unwrap().middle();
        // Stand 26 m north of the shed facing south toward it.
        w.stand([mid.x, mid.z + 26.0], guns_core::math::PI, land);
        let trigger = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        let start_litres = w.fire_rig[0].litres;
        let mut max_recoil = 0.0f64;
        for _ in 0..120 * 2 {
            w.read(&trigger, land);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
            if let Some(b) = blaze.as_mut() {
                b.step(land);
            }
            max_recoil = max_recoil.max(w.fire_rig[0].recoil.length());
        }
        assert_eq!(w.fire_duty.seats[0].mode, Mode::Cannon);
        assert!(w.fire_duty.show_gauge(0));
        assert!(w.fire_duty.aim_ring(0).is_some());
        let used = start_litres - w.fire_rig[0].litres;
        assert!((55.0..70.0).contains(&used), "expected ~64 L in 2 s at 32 L/s, used {used:.1} L");
        assert!(max_recoil > 2_000.0, "cannon recoil should rock the engine, got {max_recoil:.0} N");
        assert!(!blaze.as_ref().unwrap().spray.parcels().is_empty(), "water parcels must be flying");

        // Park at a street hydrant and watch tank self-refill to full 4,000 L.
        let hyd = w.fire_station.hydrants[0];
        w.stand(hyd, 0.0, land);
        w.fire_rig[0].litres = 1_000.0;
        for _ in 0..120 * 2 {
            step(&mut w, &mut blaze, land, true);
        }
        assert!(w.fire_rig[0].litres > 1_750.0, "tank should self-refill at hydrant, got {:.0}", w.fire_rig[0].litres);

        // Driving off > 85 m after working at the fire ends it quietly.
        w.stand([mid.x, mid.z + 120.0], 0.0, land);
        step(&mut w, &mut blaze, land, true);
        assert!(blaze.is_none(), "driving off should end the fire quietly");
    }

    #[test]
    fn handheld_hose_throws_36m_leans_and_slides_back_on_ice() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        w.pick_car(Which::FireEngine, land);
        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 7, land, Duty::air_of(&w), Duty::tuning(true))));
        let mid = blaze.as_ref().unwrap().middle();

        // Verify 36 m hose throw solver succeeds at 35 m.
        let far_nozzle = mid + guns_core::v3(0.0, 1.3, 35.0);
        let jet35 = fight::hose_jet(far_nozzle, mid + guns_core::v3(0.0, 1.2, 0.0), guns_core::V3::ZERO, guns_core::v3(1.0, 0.0, 0.0));
        assert!(jet35.is_some(), "handheld hose must reach up to 36 m");

        // Park 20 m from shed and get out on foot.
        w.stand([mid.x, mid.z + 20.0], guns_core::math::PI, land);
        w.get_out(land);
        assert!(w.is_walking());

        // Spray on dry ground: hose active, firefighter leans in, minimal slide.
        let spray = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        let start_pos = w.person().unwrap().pos;
        for _ in 0..60 {
            w.read(&spray, land);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
            if let Some(b) = blaze.as_mut() { b.step(land); }
        }
        assert_eq!(w.fire_duty.seats[0].mode, Mode::Hose);
        assert!(w.fire_duty.seats[0].lean > 0.15, "firefighter must lean into hose pushback");
        let dry_slide = (w.person().unwrap().pos - start_pos).flat().length();

        // Pour runoff water under the firefighter's boots and let it freeze in winter (-6 C) to form ice.
        let boot_pos = w.person().unwrap().pos;
        {
            let b = blaze.as_mut().unwrap();
            b.fire.strike(boot_pos, 4.0, 600.0, false);
            for _ in 0..120 * 120 { b.fire.step(); }
            assert!(b.fire.slip(boot_pos) > 0.4, "yard should freeze under boots, slip={}", b.fire.slip(boot_pos));
        }
        let ice_start = w.person().unwrap().pos;
        for _ in 0..60 {
            w.read(&spray, land);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
            if let Some(b) = blaze.as_mut() { b.step(land); }
        }
        let ice_slide = (w.person().unwrap().pos - ice_start).flat().length();
        assert!(ice_slide > dry_slide + 0.35, "hose on ice ({ice_slide:.2} m) should slide firefighter back more than dry ({dry_slide:.2} m)");
    }

    #[test]
    fn two_players_share_one_fire_engine_cannon_plus_hose_and_dual_hoses() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        w.pick_car(Which::FireEngine, land);
        w.add_second_player(land);
        assert_eq!(w.panes(), 2);
        // P2 has a regular car, not a second fire engine.
        assert_ne!(w.companion().unwrap().which, Which::FireEngine);

        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 7, land, Duty::air_of(&w), Duty::tuning(true))));
        let mid = blaze.as_ref().unwrap().middle();
        w.stand([mid.x, mid.z + 24.0], guns_core::math::PI, land);

        // P2 steps beside P1's fire engine, rides in the second seat, then hops out at the fire.
        let p2_enter = DeviceInput { device: Device::Pad as u32, pressed: button::A, ..Default::default() };
        let idle = DeviceInput { device: Device::Pad as u32, ..Default::default() };
        // Put P2 on foot beside the fire engine and board second seat.
        w.read_all(&[Some(idle), Some(p2_enter), None, None], 1920.0, None, land, DT);
        // Teleport P2 walker right beside P1's engine door so boarding finds SecondSeat.
        let door = w.car.place(2.0, 0.0, 1.5);
        w.push_walker(1, guns_core::V3::ZERO, 0.0);
        // Stand P2's own car near the fire and let P2 walk right next to the engine.
        let p1_spray = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        let p2_spray = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        // Place P2 walker directly at the fire beside the shared engine.
        w.place_walker_for_test(1, [door.x, door.z], land);
        // Board the officer's second seat.
        w.read_all(&[Some(idle), Some(p2_enter), None, None], 1920.0, None, land, DT);
        assert!(w.fire_duty.passenger, "P2 should be able to ride in the fire engine's second seat");
        // Hop out of the second seat at the fire.
        w.read_all(&[Some(idle), Some(p2_enter), None, None], 1920.0, None, land, DT);
        assert!(!w.fire_duty.passenger);
        assert!(w.companion().unwrap().person().is_some(), "P2 should step out on foot at the fire");

        // Both spray at once: P1 on roof cannon (32 L/s) + P2 on handheld hose (8 L/s) = 40 L/s from shared tank!
        let before = w.fire_rig[0].litres;
        for _ in 0..120 {
            w.read_all(&[Some(p1_spray), Some(p2_spray), None, None], 1920.0, None, land, DT);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
            if let Some(b) = blaze.as_mut() { b.step(land); }
        }
        assert_eq!(w.fire_duty.seats[0].mode, Mode::Cannon);
        assert_eq!(w.fire_duty.seats[1].mode, Mode::Hose);
        assert!(w.fire_duty.seats[0].spraying && w.fire_duty.seats[1].spraying);
        let used = before - w.fire_rig[0].litres;
        assert!((36.0..44.0).contains(&used), "expected ~40 L/s combined draw, used {used:.1} L");

        // Now P1 gets out too: BOTH hold hoses from the one shared fire engine!
        w.get_out(land);
        for _ in 0..30 {
            w.read_all(&[Some(p1_spray), Some(p2_spray), None, None], 1920.0, None, land, DT);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
            if let Some(b) = blaze.as_mut() { b.step(land); }
        }
        assert_eq!(w.fire_duty.seats[0].mode, Mode::Hose);
        assert_eq!(w.fire_duty.seats[1].mode, Mode::Hose);
        let mut bodies = Vec::new();
        fight::draw_hoses(&w.fire_duty, land, &mut bodies);
        let nozzles = bodies.iter().filter(|b| b.shape == guns_render::guns_life::Shape::FireHose).count();
        assert_eq!(nozzles, 2, "both walkers must carry hoses, saw {nozzles}");
    }

    #[test]
    fn winter_runoff_freezes_under_engine_spins_wheels_and_frees_within_ten_seconds() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        assert!(w.sky.snowy(), "winter sky must be snowy");
        w.pick_car(Which::FireEngine, land);
        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 9, land, Duty::air_of(&w), Tuning::default())));
        let mid = blaze.as_ref().unwrap().middle();

        // Park the fire engine close beside the shed (7.5 m out from centre, right next to the long wall runoff)
        // and spray the fire + shed walls in winter for 3 minutes (180 s), refilling as needed.
        w.stand([mid.x + 7.5, mid.z + 2.0], -1.57, land);
        for t in 0..120 * 180 {
            if t % (120 * 20) == 0 {
                w.fire_rig[0].litres = 4_000.0;
            }
            let wave = guns_core::math::sin(t as f64 * DT * 1.4) as f32;
            // Spray sloppily across the walls for the first 100 s, then let runoff spread and freeze over the remaining 80 s
            let inp = if t < 120 * 100 {
                DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], right: [wave * 0.6, -0.35], ..Default::default() }
            } else {
                DeviceInput::default()
            };
            w.read(&inp, land);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, false);
            if let Some(b) = blaze.as_mut() {
                b.step(land);
            }
        }

        let eng_pos = w.car.pos;
        let slip_under = w.fire_duty.ice_at(eng_pos.x, eng_pos.z);
        assert!(slip_under > 0.5, "engine parked beside shed for 3 min in winter must stand on an ice rink, slip={slip_under:.3}");

        // Clear the blaze so throttle drives the engine (no longer locked in cannon mode) while the ice rink remains!
        blaze = None;
        step(&mut w, &mut blaze, land, true);
        assert!(w.fire_duty.ice_at(eng_pos.x, eng_pos.z) > 0.5, "rink stays frozen after fire ends");

        // Leave under full throttle: wheels must spin noticeably on the ice, yet the engine frees itself within 10 s!
        let go = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        let start = w.car.pos;
        let mut max_spin = 0.0f64;
        let mut freed_at: Option<f64> = None;
        for tick in 0..120 * 10 {
            w.read(&go, land);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
            for wh in &w.car.wheels {
                max_spin = max_spin.max(wh.slips);
            }
            let moved = (w.car.pos - start).flat().length();
            if freed_at.is_none() && moved > 6.0 {
                freed_at = Some(tick as f64 * DT);
            }
        }
        let moved_total = (w.car.pos - start).flat().length();
        assert!(max_spin > 1.0, "wheels should visibly spin on the frozen rink, max_spin={max_spin:.2}");
        assert!(freed_at.is_some(), "engine must break free within 10 s under throttle, moved only {moved_total:.2} m");
        let freed = freed_at.unwrap();
        assert!(freed < 10.0, "engine freed at {freed:.2} s (must be < 10 s)");

        // Verify a second player's ordinary car AND a walker on boots also experience the same ice rink!
        let mut w2 = Wheels::free_drive(land, None);
        w2.fire_duty.rink = w.fire_duty.rink.clone();
        w2.stand([eng_pos.x, eng_pos.z], 0.0, land);
        let mut foot_ice = guns_flight::car::Footing { grip: 1.0, soft: 0.2, rough: 0.0, height: 0.0, normal: guns_core::V3::UP };
        w2.fire_duty.apply_wheel_ice(0, eng_pos.x, eng_pos.z, &mut foot_ice);
        assert!(foot_ice.grip < 0.35, "every wheel near the shed gets reduced ice grip, got {:.3}", foot_ice.grip);

        // Second car pushes the parked fire engine off the rink on purpose!
        w.stand([eng_pos.x, eng_pos.z], 0.0, land);
        w.car.vel = guns_core::V3::ZERO;
        w.add_second_player(land);
        let push_from = w.car.place(0.0, 0.0, -7.5);
        w.companion_mut().unwrap().car = guns_flight::car::Car::new(
            Which::Truck.make(),
            [push_from.x, push_from.z],
            0.0,
            land.height(push_from.x, push_from.z) + 0.08,
        );
        w.companion_mut().unwrap().car.vel = guns_core::v3(0.0, 0.0, 9.0);
        let before_push = w.car.pos;
        let idle = DeviceInput::default();
        let p2_go = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        for _ in 0..120 * 3 {
            w.read_all(&[Some(idle), Some(p2_go), None, None], 1920.0, None, land, DT);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
        }
        let pushed_dist = (w.car.pos - before_push).flat().length();
        assert!(pushed_dist > 1.5, "fire engine on ice rink can be pushed off by another vehicle, moved {pushed_dist:.2} m");

        // Walker on boots glides further when releasing stick on the ice rink than on dry ground.
        let mut w_dry = Wheels::free_drive(land, None);
        w_dry.stand([eng_pos.x, eng_pos.z], 0.0, land);
        w_dry.get_out(land);
        let mut w_ice = Wheels::free_drive(land, None);
        w_ice.fire_duty.rink = w.fire_duty.rink.clone();
        w_ice.stand([eng_pos.x, eng_pos.z], 0.0, land);
        w_ice.get_out(land);
        let run = DeviceInput { device: Device::Pad as u32, left: [0.0, 1.0], ..Default::default() };
        for _ in 0..120 {
            w_dry.read(&run, land); w_dry.tick(land, None, &[]);
            w_ice.read(&run, land); w_ice.tick(land, None, &[]);
        }
        let dry_stop_from = w_dry.person().unwrap().pos;
        let ice_stop_from = w_ice.person().unwrap().pos;
        for _ in 0..150 {
            w_dry.read(&idle, land); w_dry.tick(land, None, &[]);
            w_ice.read(&idle, land); w_ice.tick(land, None, &[]);
        }
        let dry_coast = (w_dry.person().unwrap().pos - dry_stop_from).flat().length();
        let ice_coast = (w_ice.person().unwrap().pos - ice_stop_from).flat().length();
        assert!(ice_coast > dry_coast * 2.0 && ice_coast > 0.8, "boots on frozen runoff ({ice_coast:.2} m) must slide further than dry ({dry_coast:.2} m)");
    }

    #[test]
    fn end_saved_shows_three_second_line_saves_best_and_returns_to_driving() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        w.pick_car(Which::FireEngine, land);
        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 11, land, Duty::air_of(&w), Duty::tuning(true))));
        let mid = blaze.as_ref().unwrap().middle();
        w.stand([mid.x, mid.z + 24.0], guns_core::math::PI, land);
        w.fire_rig[0].lamps = true;
        w.fire_duty.was_at_fire = true;

        // Douse every burning cell so the shed is saved cleanly.
        {
            let b = blaze.as_mut().unwrap();
            for _ in 0..4 {
                b.fire.strike(mid + guns_core::v3(4.0, 2.0, 0.0), 12.0, 6_000.0, true);
            }
            for _ in 0..120 * 10 {
                b.step(land);
            }
            assert!(matches!(b.outcome(), Some(Outcome::Saved(_))), "shed should be saved, outcome={:?}", b.outcome());
        }

        step(&mut w, &mut blaze, land, true);
        assert!((w.fire_duty.end_left - END_SECONDS).abs() < 0.05, "must start 3-second end look");
        assert!(w.fire_rig[0].lamps, "roof lamps must keep turning");
        assert!(w.fire_duty.active_at.is_none(), "minimap ring clears when fire is out");
        let line = w.fire_duty.end_line().expect("short line shown when saved");
        assert!(line.contains("STANDING") && line.contains("BEST"), "unexpected end line: {line}");
        assert!(w.fire_duty.best_saved > 50, "best saved percentage must be recorded");
        assert!(w.fire_duty.shed_charred, "charred shed stays for the rest of the day");

        // Steam puffs emitted during the 3-second look.
        let mut puffs = Vec::new();
        w.fire_duty.end_puffs(&mut puffs);
        assert!(!puffs.is_empty(), "last steam wisps must be emitted while end_left > 0");

        // Best saved record survives DriveSave round-trip.
        let save = DriveSave::read(w.snapshot().write().as_bytes());
        assert_eq!(save.fire_best, w.fire_duty.best_saved);
        let w_loaded = Wheels::free_drive(land, Some(&save));
        assert_eq!(w_loaded.fire_duty.best_saved, w.fire_duty.best_saved);

        // After 3 seconds, the banner clears and the player can drive again immediately!
        for _ in 0..120 * 3 + 5 {
            step(&mut w, &mut blaze, land, true);
        }
        assert_eq!(w.fire_duty.end_left, 0.0);
        assert!(w.fire_duty.end_line().is_none());
        assert!(blaze.is_some(), "charred shed remains visible for the rest of the day");
        let go = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
        let start = w.car.pos;
        for _ in 0..120 * 2 {
            w.read(&go, land);
            w.tick(land, None, &[]);
            step(&mut w, &mut blaze, land, true);
        }
        assert!((w.car.pos - start).flat().length() > 2.0, "player must be driving again after 3 s");

        // Advancing to the next day clears the charred shed.
        w.sky.day += 1.0;
        step(&mut w, &mut blaze, land, true);
        assert!(!w.fire_duty.shed_charred);
        assert!(blaze.is_none(), "charred shed clears on the next day");
    }

    #[test]
    fn end_lost_emits_sparks_without_scolding_and_keeps_charred_shed_until_next_day() {
        let land = &*ALASKA;
        let mut w = Wheels::free_drive(land, None);
        w.pick_car(Which::FireEngine, land);
        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 13, land, Duty::air_of(&w), Tuning::default())));
        let mid = blaze.as_ref().unwrap().middle();
        w.stand([mid.x, mid.z + 24.0], guns_core::math::PI, land);

        // Let the shed burn all the way out with nobody helping.
        {
            let b = blaze.as_mut().unwrap();
            for _ in 0..120 * 420 {
                b.step(land);
                if b.outcome().is_some() {
                    break;
                }
            }
            assert_eq!(b.outcome(), Some(Outcome::Lost));
        }

        step(&mut w, &mut blaze, land, true);
        assert!((w.fire_duty.end_left - END_SECONDS).abs() < 0.05);
        assert!(w.fire_duty.end_line().is_none(), "lost outcome must not scold the player");
        assert!(w.fire_duty.shed_charred);
        let mut puffs = Vec::new();
        w.fire_duty.end_puffs(&mut puffs);
        assert!(puffs.iter().any(|p| p.color[0] > 0.9 && p.color[1] > 0.4), "roof collapse must emit sparks");
        assert!(blaze.is_some(), "black charred shed stays until the next day");
    }
}
