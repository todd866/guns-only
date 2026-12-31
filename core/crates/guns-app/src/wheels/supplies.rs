//! Optional field deliveries. A stop loads the car, a walk to the kiosk finishes the job.
//! Only the manifest survives a save. A half-finished stop must start again.
use super::explore::{FUEL_STOPS, LOOKOUTS};
use guns_core::math::{sin_cos, sq};
use guns_core::units::deg;
use guns_core::DT;

const RUNS: [(&str, usize); 4] = [("FIELD GUIDES", 0), ("TRAIL MAPS", 3), ("SURVEY KIT", 4), ("ICE CORES", 5)];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Manifest {
    done: u8,
    cargo: Option<usize>,
}

#[derive(Clone, Copy)]
pub struct Stop {
    pub at: [f64; 2],
    pub name: &'static str,
    pub distance: f64,
    pub run: usize,
    in_bay: bool,
}

/// The first canopy is ahead of the starting vehicle, on the right shoulder.
pub fn island(i: usize) -> [f64; 2] {
    FUEL_STOPS[i].island()
}

pub fn board(i: usize) -> [f64; 2] {
    let lo = LOOKOUTS[i];
    let (vs, vc) = sin_cos(deg(lo.view_deg));
    let (s, c) = sin_cos(super::highway::milepost(lo.at).heading);
    let off = if vs * c - vc * s >= 0.0 { 12.0 } else { -12.0 };
    [lo.at[0] + c * off, lo.at[1] - s * off]
}

/// Reuse the renderer's mission clearings, so trees return when the player leaves Free Drive.
pub(crate) fn clearings() -> &'static [guns_render::land::Visitor] {
    use guns_render::land::Visitor;
    static SITES: std::sync::LazyLock<Vec<Visitor>> = std::sync::LazyLock::new(|| {
        let clearing = |at| Visitor { name: "", at, heading: 0.0, room: 16.0 };
        FUEL_STOPS.iter().map(|f| Visitor { room: 30., ..clearing(f.island()) })
            .chain((0..LOOKOUTS.len()).map(board).map(clearing)).collect()
    });
    &SITES
}

impl Manifest {
    pub fn encode(self) -> (u8, usize) {
        (self.done, self.cargo.map_or(0, |i| i + 1))
    }

    pub fn decode(done: u8, load: usize) -> Option<Self> {
        if done >= 1 << RUNS.len() || load > RUNS.len() || (load > 0 && done & (1 << (load - 1)) != 0) {
            return None;
        }
        Some(Self { done, cargo: load.checked_sub(1) })
    }

    pub fn count(self) -> u32 { self.done.count_ones() }
    pub fn loaded(self) -> bool { self.cargo.is_some() }

    pub fn target(self, pos: [f64; 2]) -> Option<Stop> {
        let stop = |at: [f64; 2], name, run, in_bay| Stop {
            at, name, run, in_bay, distance: (sq(pos[0] - at[0]) + sq(pos[1] - at[1])).sqrt(),
        };
        if let Some(i) = self.cargo {
            let j = RUNS[i].1;
            return Some(stop(board(j), LOOKOUTS[j].name, i, false));
        }
        FUEL_STOPS.iter().enumerate().filter(|(i, _)| self.done & (1 << i) == 0)
            .map(|(i, f)| stop(f.service_point(pos), f.name, i, f.in_bay(pos)))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub fn cue(self, stop: Stop, walking: bool, loading: f64) -> String {
        if loading > 0.0 {
            return format!("LOADING {}  {:.1} S", RUNS[stop.run].0, 2.0 - loading);
        }
        let action = match (self.loaded(), walking, stop.distance) {
            (false, true, _) if stop.in_bay => "GET IN TO LOAD",
            (false, _, _) if stop.in_bay => "BRAKE TO LOAD",
            (false, _, d) if d < 100.0 => "STOP BY PUMPS",
            (false, _, _) => "PICKUP",
            (true, false, d) if d <= 65.0 => "PARK AND WALK TO KIOSK",
            (true, true, d) if d <= 65.0 => "WALK TO KIOSK",
            _ => RUNS[stop.run].0,
        };
        let range = if stop.distance < 300.0 { format!("{:.0} M", stop.distance) }
                    else { format!("{:.1} MI", stop.distance / super::highway::MILE_M) };
        let near = if self.loaded() { 65.0 } else { 100.0 };
        if stop.distance < near {
            format!("{action}  {range}")
        } else {
            format!("{action}  /  {}  {range}", stop.name)
        }
    }
}

impl super::explore::Exploration {
    pub(super) fn supply_tick(&mut self, pos: [f64; 2], speed: f64, walking: bool) {
        let Some(stop) = self.manifest.target(pos) else { return };
        let i = stop.run;
        if self.manifest.loaded() {
            if !walking || stop.distance > 5.0 { return; }
            self.manifest.done |= 1 << i;
            self.manifest.cargo = None;
            let detail = format!("{} DELIVERED  {}/{}", RUNS[i].0, self.manifest.count(), RUNS.len());
            self.announce(if self.manifest.count() == RUNS.len() as u32 { "ALL STATIONS SUPPLIED" } else { stop.name }, &detail, 6.0);
        } else {
            if walking || !stop.in_bay || speed.abs() > 0.8 {
                self.loading = 0.0;
                return;
            }
            self.loading += DT;
            if self.loading < 2.0 { return; }
            self.loading = 0.0;
            self.manifest.cargo = Some(i);
            self.announce(RUNS[i].0, &format!("DELIVER TO {}", LOOKOUTS[RUNS[i].1].name), 5.0);
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::explore::Exploration;

    #[test]
    fn directions_and_loading_agree_even_at_the_tanker() {
        for (i, f) in FUEL_STOPS.into_iter().enumerate() {
            let mut e = Exploration::default();
            for p in [f.island(), f.tanker(), f.point(13., 6.5), f.point(10., -10.)] {
                let stop = e.manifest.target(p).unwrap();
                assert!(f.in_bay(stop.at));
                assert!(!e.manifest.cue(stop, false, 0.).contains("BRAKE"));
                for _ in 0..300 { e.supply_tick(p, 0., false); }
                assert!(!e.manifest.loaded());
            }
            let far = e.manifest.target(f.tanker()).unwrap().at;
            assert_eq!(far, f.point(19., 0.));
            for _ in 0..300 { e.supply_tick(far, 0., false); }
            assert_eq!(e.manifest.encode(), (0, i+1));
        }
    }

    #[test]
    fn supply_runs_in_any_order_require_a_stop_then_a_walk() {
        let mut e = Exploration::default();
        for i in [2, 0, 3, 1] {
            let p = FUEL_STOPS[i].service_point(FUEL_STOPS[i].at);
            for _ in 0..300 { e.supply_tick(p, 8.0, false); }
            for _ in 0..150 { e.supply_tick(p, 0.0, false); }
            e.supply_tick(p, 0.0, true);
            for _ in 0..150 { e.supply_tick(p, 0.0, false); }
            assert!(!e.manifest.loaded());
            for _ in 0..100 { e.supply_tick(p, 0.0, false); }
            assert!(e.manifest.loaded());
            let goal = board(RUNS[i].1);
            e.supply_tick(goal, 0.0, false);
            e.supply_tick(p, 0.0, true);
            assert!(e.manifest.loaded());
            e.supply_tick(goal, 0.0, true);
            assert!(!e.manifest.loaded());
            for _ in 0..300 { e.supply_tick(p, 0.0, false); }
            assert!(!e.manifest.loaded());
        }
        assert_eq!(e.manifest.count(), 4);
        assert!(e.manifest.target([0.0; 2]).is_none());
    }
}
