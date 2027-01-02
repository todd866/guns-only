//! Everything that makes the Seward Highway worth driving:
//! scenic lookouts worth stopping at, small towns, own-brand fuel stops,
//! roadside things to find, and a fog-of-war map that fills in as you explore.
//!
//! No story, no scripted scenes, no dialogue, no real brands or real people.

use crate::land::Land;
use crate::wheels::highway;
use guns_core::math::{atan2, sin_cos, sq};
use guns_core::{Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};
use guns_render::guns_world::NEAR_HALF;

/// A scenic turnout along the Seward Highway or its spurs worth pulling into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lookout {
    pub id: &'static str,
    pub name: &'static str,
    pub at: [f64; 2],
    /// Direction the lookout faces across the water or valley, degrees.
    pub view_deg: f64,
    pub km: f64,
    pub note: &'static str,
}

/// A small community along the route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Town {
    pub id: &'static str,
    pub name: &'static str,
    pub at: [f64; 2],
    pub radius: f64,
    pub km: f64,
}

pub use guns_render::guns_world::access::{FuelStop, FUEL_STOPS};

/// A roadside landmark or curiosity to discover along the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Find {
    pub id: &'static str,
    pub name: &'static str,
    pub at: [f64; 2],
    pub prop: FindProp,
    pub km: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindProp {
    Post,
    Cairn,
    Boards,
    Mast,
    Fence,
}

pub const LOOKOUTS: [Lookout; 6] = [
    Lookout { id: "potter", name: "POTTER MARSH OVERLOOK", at: [-34_843.0, -28_731.0], view_deg: 220.0, km: 21.8, note: "BROAD TIDAL MARSH AND WATERFOWL FLATS" },
    Lookout { id: "beluga", name: "BELUGA POINT", at: [-29_120.0, -33_779.0], view_deg: 195.0, km: 28.4, note: "ROCK HEADLAND OVER TURNAGAIN ARM" },
    Lookout { id: "windy", name: "WINDY CORNER CLIFFS", at: [-23_020.0, -36_225.0], view_deg: 35.0, km: 35.4, note: "SHEER CHUGACH WALLS, DALL SHEEP RANGE" },
    Lookout { id: "bird-pt", name: "BIRD POINT", at: [-10_942.0, -42_340.0], view_deg: 210.0, km: 48.2, note: "WIDE BEND TOWARD THE KENAI PEAKS" },
    Lookout { id: "twentymile", name: "TWENTY MILE FLATS", at: [6_288.0, -49_035.0], view_deg: 75.0, km: 70.9, note: "GLACIAL RIVER DELTA AT THE HEAD OF THE ARM" },
    Lookout { id: "portage-lk", name: "PORTAGE LAKE OVERLOOK", at: [16_575.0, -58_431.0], view_deg: 110.0, km: 86.9, note: "GLACIAL BASIN UNDER STEEP VALLEY WALLS" },
];

pub const TOWNS: [Town; 4] = [
    Town { id: "indian", name: "INDIAN", at: [-19_233.0, -36_052.0], radius: 420.0, km: 39.4 },
    Town { id: "bird-creek", name: "BIRD CREEK", at: [-15_506.0, -38_546.0], radius: 460.0, km: 44.4 },
    Town { id: "girdwood", name: "GIRDWOOD", at: [2_054.0, -38_735.0], radius: 720.0, km: 65.6 },
    Town { id: "portage", name: "PORTAGE", at: [8_950.0, -54_071.0], radius: 520.0, km: 78.8 },
];

pub const FINDS: [Find; 10] = [
    Find { id: "tide-gauge", name: "TIDE GAUGE POST", at: [-33_167.0, -30_961.0], prop: FindProp::Post, km: 22.5 },
    Find { id: "milepost-07", name: "OLD MILEPOST ZERO-SEVEN", at: [-31_193.0, -32_673.0], prop: FindProp::Boards, km: 25.9 },
    Find { id: "erratic", name: "GLACIAL ERRATIC BOULDER", at: [-26_952.0, -34_496.0], prop: FindProp::Cairn, km: 30.0 },
    Find { id: "sheep-cairn", name: "SHEEP TRAIL CAIRN", at: [-24_944.0, -36_084.0], prop: FindProp::Cairn, km: 33.4 },
    Find { id: "crib-bridge", name: "TIMBER CRIB ABUTMENT", at: [-17_598.0, -37_344.0], prop: FindProp::Boards, km: 40.9 },
    Find { id: "benchmark", name: "CREEK SURVEY BENCHMARK", at: [-14_273.0, -39_724.0], prop: FindProp::Post, km: 45.1 },
    Find { id: "windsock", name: "ESTUARY WINDSOCK", at: [-5_307.0, -41_382.0], prop: FindProp::Mast, km: 55.3 },
    Find { id: "trailhead", name: "VALLEY TRAILHEAD BOARD", at: [850.0, -39_800.0], prop: FindProp::Boards, km: 63.0 },
    Find { id: "snow-pole", name: "SNOW-DEPTH POLE", at: [13_000.0, -56_300.0], prop: FindProp::Fence, km: 83.2 },
    Find { id: "pass-mast", name: "PASS WEATHER MAST", at: [-3_199.0, -57_934.0], prop: FindProp::Mast, km: 95.2 },
];

/// Resolution of the fog-of-war exploration map (cells per side across the 122.88 km fine Alaska map).
pub const MAP_GRID: usize = 64;
const MAP_WORDS: usize = (MAP_GRID * MAP_GRID) / 64;
/// Radius revealed around a driving or walking player, metres.
const REVEAL_RADIUS: f64 = 1_850.0;

/// Fog-of-war map that fills in permanently as the player explores Alaska.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryMap {
    cells: [u64; MAP_WORDS],
}

impl Default for DiscoveryMap {
    fn default() -> DiscoveryMap {
        DiscoveryMap { cells: [0u64; MAP_WORDS] }
    }
}

impl DiscoveryMap {
    /// Convert world `(east, north)` metres into a grid cell `(col, row)` in `0..MAP_GRID`.
    pub fn cell_of(at: [f64; 2]) -> (usize, usize) {
        let span = 2.0 * NEAR_HALF;
        let col = (((at[0] + NEAR_HALF) / span) * MAP_GRID as f64).clamp(0.0, MAP_GRID as f64 - 1.0) as usize;
        let row = (((at[1] + NEAR_HALF) / span) * MAP_GRID as f64).clamp(0.0, MAP_GRID as f64 - 1.0) as usize;
        (col, row)
    }

    pub fn is_explored(&self, col: usize, row: usize) -> bool {
        if col >= MAP_GRID || row >= MAP_GRID {
            return false;
        }
        let bit = row * MAP_GRID + col;
        (self.cells[bit / 64] >> (bit % 64)) & 1 != 0
    }

    fn mark(&mut self, col: usize, row: usize) -> bool {
        let bit = row * MAP_GRID + col;
        let mask = 1u64 << (bit % 64);
        let before = self.cells[bit / 64];
        self.cells[bit / 64] |= mask;
        self.cells[bit / 64] != before
    }

    /// Reveal all cells within `REVEAL_RADIUS` of `at`. Returns true if any new cell was uncovered.
    pub fn reveal(&mut self, at: [f64; 2]) -> bool {
        let cell_m = 2.0 * NEAR_HALF / MAP_GRID as f64;
        let r_cells = (REVEAL_RADIUS / cell_m).ceil() as isize;
        let (cx, cz) = Self::cell_of(at);
        let mut changed = false;
        for dr in -r_cells..=r_cells {
            let r = cz as isize + dr;
            if !(0..MAP_GRID as isize).contains(&r) {
                continue;
            }
            for dc in -r_cells..=r_cells {
                let c = cx as isize + dc;
                if !(0..MAP_GRID as isize).contains(&c) {
                    continue;
                }
                let mid_e = -NEAR_HALF + (c as f64 + 0.5) * cell_m;
                let mid_n = -NEAR_HALF + (r as f64 + 0.5) * cell_m;
                if sq(mid_e - at[0]) + sq(mid_n - at[1]) <= sq(REVEAL_RADIUS + 0.5 * cell_m) {
                    changed |= self.mark(c as usize, r as usize);
                }
            }
        }
        changed
    }

    /// Number of explored cells out of `MAP_GRID * MAP_GRID`.
    pub fn explored_count(&self) -> u32 {
        self.cells.iter().map(|w| w.count_ones()).sum()
    }

    /// Compact hex encoding of non-zero `(word_index:hex)` pairs so saves stay tiny and damage-tolerant.
    pub fn encode(&self) -> String {
        let mut parts = Vec::new();
        for (i, w) in self.cells.iter().enumerate() {
            if *w != 0 {
                parts.push(format!("{i:x}:{w:x}"));
            }
        }
        parts.join(",")
    }

    pub fn decode(text: &str) -> DiscoveryMap {
        let mut out = DiscoveryMap::default();
        for item in text.split(',').filter(|s| !s.is_empty()) {
            let Some((idx, bits)) = item.split_once(':') else { continue };
            if let (Ok(i), Ok(v)) = (usize::from_str_radix(idx, 16), u64::from_str_radix(bits, 16))
                && i < MAP_WORDS
            {
                out.cells[i] = v;
            }
        }
        out
    }
}

/// How the discovery map is shown on the HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapView {
    #[default]
    Mini,
    Full,
    Off,
}

impl MapView {
    pub fn next(self) -> MapView {
        match self {
            MapView::Mini => MapView::Full,
            MapView::Full => MapView::Off,
            MapView::Off => MapView::Mini,
        }
    }
}

/// Short non-intrusive toast shown when discovering a lookout, town, fuel stop, or find.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub detail: String,
    pub left: f64,
}

/// Persistent and live exploration state for a free drive.
#[derive(Clone, Debug)]
pub struct Exploration {
    pub(super) coast_stops: Vec<[f64;2]>,
    pub(super) region: &'static guns_render::guns_world::Map,
    pub(super) kart: Option<super::atlas::KartHeat>,
    pub(super) selection: usize,
    pub(super) preview: Option<super::navigation::Navigation>,
    pub(super) preview_pending: bool,
    pub(super) second_route: Option<super::navigation::Navigation>,
    pub(super) pass_arrivals: Option<[bool; 2]>,
    pub(super) result_until: f64,
    pub(super) navigation: Option<super::navigation::Navigation>,
    pub(super) from: Option<[f64; 2]>,
    pub(super) pin: Option<[f64; 2]>,
    pub(super) route_error: bool,
    pub(super) rival: Option<super::atlas::Sprint>,
    pub(super) finish: [Option<u32>; 2],
    pub(super) sprint: Option<super::atlas::Sprint>,
    pub(crate) launch_rally: bool,
    /// Unlocked once the Turnagain Arm raid has been cleared once: shows its 4 parts on the map.
    pub(crate) raid_unlocked: bool,
    /// Fastest clear time (seconds) for each individual raid part, shown on the map.
    pub(crate) raid_part_best: [Option<f64>; 4],
    /// Set by one press on a raid-part map pin; consumed by `App` to launch that stage alone.
    pub(crate) launch_raid_part: Option<usize>,
    pub best: [u32; 4],
    pub(super) events: super::events::Events,
    pub manifest: super::supplies::Manifest,
    pub(super) loading: f64,
    pub map: DiscoveryMap,
    pub lookouts: u32,
    pub towns: u32,
    pub fuel_stops: u32,
    pub finds: u32,
    /// Fuel tank share, 0.0..=1.0. Full tank lasts ~180 km; reserve gently limits speed instead of stranding.
    pub fuel: f64,
    /// True while smoothly refuelling at a pump.
    pub refuelling: bool,
    /// Index of the lookout the player is currently stopped at, if any.
    pub at_lookout: Option<usize>,
    /// Seconds stopped at the current lookout.
    pub lookout_dwell: f64,
    /// Active discovery banner, if any.
    pub notice: Option<Notice>,
    /// Current map HUD display mode.
    pub(crate) places: Option<super::places::Places>,
    pub(super) country: Option<super::places::Country>,
    pub(super) fade_in: f64,
    pub map_view: MapView,
    /// Last town announced so we don't repeat banners while driving inside one town.
    last_town: Option<usize>,
    /// Set true whenever persistent discovery state changed (triggers auto-save).
    pub dirty: bool,
}

impl Default for Exploration {
    fn default() -> Exploration {
        Exploration {
            coast_stops: Vec::new(),
            region: &guns_render::guns_world::maps::ALASKA,
            selection: 0,
            kart: None,
            sprint: None,
            preview: None,
            preview_pending: false,
            second_route: None,
            pass_arrivals: None,
            result_until: 0.0,
            navigation: None,
            from: None,
            pin: None,
            route_error: false,
            rival: None,
            finish: [None; 2],
            launch_rally: false,
            raid_unlocked: false,
            raid_part_best: [None; 4],
            launch_raid_part: None,
            best: [0; 4],
            events: Default::default(),
            manifest: Default::default(),
            loading: 0.0,
            map: DiscoveryMap::default(),
            lookouts: 0,
            towns: 0,
            fuel_stops: 0,
            finds: 0,
            fuel: 1.0,
            refuelling: false,
            at_lookout: None,
            lookout_dwell: 0.0,
            notice: None,
            places: None,
            country: None,
            fade_in: 0.,
            map_view: MapView::Mini,
            last_town: None,
            dirty: false,
        }
    }
}

/// Full tank range in metres at steady highway cruise (invented for a satisfying 1-stop Seward Highway round trip).
pub const TANK_RANGE_M: f64 = 180_000.0;
/// Below this share of fuel, reserve mode activates gently (never strands or fails the player).
pub const RESERVE_FUEL: f64 = 0.03;

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

impl Exploration {
    pub fn found_lookouts(&self) -> u32 { self.lookouts.count_ones() }
    pub fn found_towns(&self) -> u32 { self.towns.count_ones() }
    pub fn found_fuel_stops(&self) -> u32 { self.fuel_stops.count_ones() }
    pub fn found_finds(&self) -> u32 { self.finds.count_ones() }

    pub fn has_lookout(&self, i: usize) -> bool { (self.lookouts >> i) & 1 != 0 }
    pub fn has_town(&self, i: usize) -> bool { (self.towns >> i) & 1 != 0 }
    pub fn has_fuel_stop(&self, i: usize) -> bool { (self.fuel_stops >> i) & 1 != 0 }
    pub fn has_find(&self, i: usize) -> bool { (self.finds >> i) & 1 != 0 }

    /// Distance and name of the nearest fuel stop ahead/nearby.
    pub fn nearest_fuel(&self, at: [f64; 2]) -> (&'static FuelStop, f64) {
        FUEL_STOPS
            .iter()
            .map(|f| (f, apart(at, f.service_point(at))))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("fuel stops non-empty")
    }

    /// True if fuel is at reserve level (player can still drive smoothly to a fuel stop).
    pub fn on_reserve(&self) -> bool {
        self.fuel <= RESERVE_FUEL
    }

    /// Step exploration for one 1/120 s tick given a player position, speed (m/s), throttle work (0..1),
    /// elevation (m), and optional second player position (in split screen).
    /// Returns true if the car was washed clean at a fuel stop this tick.
    pub fn tick(
        &mut self,
        at: [f64; 2],
        speed: f64,
        work: f64,
        elevation: f64,
        other: Option<[f64; 2]>,
        dt: f64,
    ) -> bool {
        if let Some(n) = &mut self.notice {
            n.left -= dt;
            if n.left <= 0.0 {
                self.notice = None;
            }
        }
        // Reveal fog-of-war map cells around both players.
        if self.map.reveal(at) {
            self.dirty = true;
        }
        if let Some(p2) = other && self.map.reveal(p2) {
            self.dirty = true;
        }
        // Burn fuel proportionally to distance and engine work (floor at tiny reserve so nobody ever fails).
        let burn = (speed.abs() * dt / TANK_RANGE_M) * (0.65 + 0.70 * work.clamp(0.0, 1.0));
        self.fuel = (self.fuel - burn).max(0.01);

        let near_any = |target: [f64; 2], reach: f64| {
            apart(at, target) <= reach || other.is_some_and(|p2| apart(p2, target) <= reach)
        };

        if *self.region == guns_render::guns_world::maps::PACIFIC {
            for (i, &place) in self.coast_stops.iter().enumerate() {
                if !self.has_town(i) && near_any(place, 600.) {
                    self.towns |= 1 << i;
                    self.dirty = true;
                }
            }
            return false;
        }

        // Fuel stops: pulling in slowly tops up the tank and washes off cosmetic wear.
        let mut washed = false;
        self.refuelling = false;
        for (i, stop) in FUEL_STOPS.iter().enumerate() {
            if near_any(stop.island(), 110.0) && !self.has_fuel_stop(i) {
                self.fuel_stops |= 1 << i;
                self.dirty = true;
                self.announce(stop.name, "FUEL AND WASH STOP MARKED ON MAP", 4.5);
            }
            if stop.in_bay(at) && speed.abs() < 4.5 {
                if self.fuel < 0.999 {
                    self.fuel = (self.fuel + 0.35 * dt).min(1.0);
                    self.refuelling = true;
                    self.dirty = true;
                }
                washed = true;
            }
        }

        // Lookouts: pulling in and slowing down discovers the lookout and engages scenic info.
        let mut inside_lookout = None;
        for (i, lo) in LOOKOUTS.iter().enumerate() {
            let d = apart(at, lo.at);
            if d <= 95.0 {
                inside_lookout = Some(i);
                if speed.abs() < 4.0 {
                    self.lookout_dwell += dt;
                    if self.lookout_dwell >= 0.45 && !self.has_lookout(i) {
                        self.lookouts |= 1 << i;
                        self.dirty = true;
                        let elev_ft = (elevation * 3.280_84).round();
                        self.announce(lo.name, &format!("LOOKOUT, {:.0} FT - {}", elev_ft, lo.note), 6.0);
                    }
                } else {
                    self.lookout_dwell = 0.0;
                }
                break;
            } else if other.is_some_and(|p2| apart(p2, lo.at) <= 80.0) && !self.has_lookout(i) {
                self.lookouts |= 1 << i;
                self.dirty = true;
                self.announce(lo.name, lo.note, 5.0);
            }
        }
        if inside_lookout != self.at_lookout {
            self.at_lookout = inside_lookout;
            self.lookout_dwell = 0.0;
        }

        // Small towns along the Seward Highway.
        let mut current_town = None;
        for (i, town) in TOWNS.iter().enumerate() {
            if near_any(town.at, town.radius) {
                current_town = Some(i);
                if !self.has_town(i) {
                    self.towns |= 1 << i;
                    self.dirty = true;
                    let elev_ft = (elevation * 3.280_84).round();
                    self.announce(town.name, &format!("MILE {:.0}, ELEV {:.0} FT", town.km * 1_000.0 / highway::MILE_M, elev_ft), 5.0);
                } else if self.last_town != Some(i) {
                    let elev_ft = (elevation * 3.280_84).round();
                    self.announce(town.name, &format!("ELEV {:.0} FT", elev_ft), 3.5);
                }
                break;
            }
        }
        self.last_town = current_town;

        // Roadside things to find.
        for (i, find) in FINDS.iter().enumerate() {
            if !self.has_find(i) && near_any(find.at, 55.0) {
                self.finds |= 1 << i;
                self.dirty = true;
                self.announce(find.name, &format!("FOUND {}/{}", self.found_finds(), FINDS.len()), 5.0);
            }
        }
        washed
    }

    pub(super) fn announce(&mut self, title: &str, detail: &str, lasts: f64) {
        self.notice = Some(Notice { title: title.into(), detail: detail.into(), left: lasts });
    }

    /// Roadside world props for lookouts, fuel stops, and finds within 450 m of `eye`.
    pub fn bodies(&self, eye: V3, land: &dyn Land) -> Vec<Body> {
        const REACH_SQ: f64 = 450.0 * 450.0;
        const LOOKOUT_GOLD: [f32; 3] = [0.68, 0.44, 0.06];
        const FUEL_GREEN: [f32; 3] = [0.04, 0.34, 0.14];
        const FUEL_CREAM: [f32; 3] = [0.64, 0.62, 0.56];
        const FIND_CYAN: [f32; 3] = [0.10, 0.42, 0.46];
        let mut out = Vec::new();

        let mut put = |shape, x, z, heading, tint| {
            let (at, turn) = super::doors::stood(shape, x, z, heading, land);
            out.push(Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO });
        };
        for (i, lo) in LOOKOUTS.iter().enumerate() {
            if sq(lo.at[0] - eye.x) + sq(lo.at[1] - eye.z) > REACH_SQ { continue; }
            let [x, z] = super::supplies::board(i);
            let h = highway::milepost(lo.at).heading;
            let (s, c) = sin_cos(h);
            put(Shape::TrailKiosk, x, z, atan2(x - lo.at[0], z - lo.at[1]), LOOKOUT_GOLD);
            let view = guns_core::units::deg(lo.view_deg);
            let (prop, tint) = match lo.id {
                "potter" => (Shape::Car, [0.10, 0.18, 0.28]),
                "beluga" => (Shape::Pickup, [0.42, 0.08, 0.05]),
                "windy" => (Shape::SnowFence, FUEL_CREAM),
                "bird-pt" => (Shape::Bus, FUEL_CREAM),
                "twentymile" => (Shape::Boards, LOOKOUT_GOLD),
                _ => (Shape::Pickup, FUEL_GREEN),
            };
            put(prop, x + s * 9.0, z + c * 9.0, h, tint);
            put(Shape::Person, x - s * 3.0, z - c * 3.0, view, [0.52, 0.26, 0.05]);
            if matches!(lo.id, "potter" | "bird-pt" | "beluga") {
                put(Shape::Person, x - s * 4.3, z - c * 4.3, view, FUEL_GREEN);
            }
        }

        for (i, stop) in FUEL_STOPS.iter().enumerate() {
            if sq(stop.at[0] - eye.x) + sq(stop.at[1] - eye.z) > REACH_SQ { continue; }
            let h = guns_core::units::deg(stop.heading_deg);
            let (s, c) = sin_cos(h);
            let [x, z] = super::supplies::island(i);
            let paint = [FUEL_GREEN, [0.48, 0.08, 0.03], FIND_CYAN, [0.09, 0.15, 0.28]][i];
            put(Shape::FuelIsland, x, z, h, paint);
            let [tx, tz] = stop.tanker();
            put(Shape::FuelTruck, tx, tz, h, FUEL_CREAM);
            for k in [-5.4, 5.4] {
                put(Shape::Cone, x + s * k, z + c * k, h, paint);
            }
        }

        for (i, find) in FINDS.iter().enumerate() {
            if sq(find.at[0] - eye.x) + sq(find.at[1] - eye.z) > REACH_SQ {
                continue;
            }
            let mp = highway::milepost(find.at);
            let (s, c) = sin_cos(mp.heading);
            let p = [find.at[0] - c * 9.5, find.at[1] + s * 9.5];
            let y = land.height(p[0], p[1]);
            let turn = Quat::from_heading_pitch_bank(atan2(c, -s), 0.0, 0.0);
            let tint = if self.has_find(i) { LOOKOUT_GOLD } else { FIND_CYAN };
            let shape = match find.prop {
                FindProp::Post => Shape::Booth,
                FindProp::Cairn => Shape::Heap,
                FindProp::Boards => Shape::Boards,
                FindProp::Mast => Shape::MastPiece,
                FindProp::Fence => Shape::SnowFence,
            };
            out.push(Body { shape, at: v3(p[0], y, p[1]), turn, scale: 0.95, tint, pose: [0.0; 4], vel: V3::ZERO });
        }

        out
    }
}

impl Exploration {
    pub(super) fn rc_start(&self) -> [f64;2] {
        guns_render::guns_world::base::rc_start(self.region).unwrap_or(super::odyssey::START)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_map_reveals_and_round_trips() {
        let mut map = DiscoveryMap::default();
        assert_eq!(map.explored_count(), 0);
        assert!(map.reveal([-36_842.0, -24_972.0]));
        let count = map.explored_count();
        assert!((4..=16).contains(&count), "{count}");
        // Same point reveals nothing new.
        assert!(!map.reveal([-36_842.0, -24_972.0]));
        assert!(map.reveal([-29_120.0, -33_779.0]));
        let encoded = map.encode();
        assert_eq!(DiscoveryMap::decode(&encoded), map);
    }

    #[test]
    fn lookouts_fuel_stops_and_finds_discover_and_never_fail() {
        let mut ex = Exploration::default();
        // Drive fuel all the way down to reserve: never hits 0 or fails.
        for _ in 0..120 * 100 {
            ex.tick([-36_000.0, -26_000.0], 35.0, 1.0, 20.0, None, 1.0 / 120.0);
        }
        assert!(ex.fuel > 0.0 && ex.fuel < 1.0);
        // Pull into Beluga Point lookout and stop.
        for _ in 0..120 {
            ex.tick(LOOKOUTS[1].at, 0.5, 0.0, 12.0, None, 1.0 / 120.0);
        }
        assert!(ex.has_lookout(1) && ex.found_lookouts() == 1);
        // Pull up to a fuel stop slowly: tops up fuel and washes car.
        ex.fuel = 0.25;
        let mut washed = false;
        for _ in 0..120 * 3 {
            washed |= ex.tick(FUEL_STOPS[0].point(13.,0.), 0.5, 0.0, 15.0, None, 1.0 / 120.0);
        }
        assert!(washed && ex.fuel > 0.99 && ex.has_fuel_stop(0));
        // Discover a roadside find.
        ex.tick(FINDS[0].at, 12.0, 0.4, 8.0, None, 1.0 / 120.0);
        assert!(ex.has_find(0) && ex.found_finds() == 1);
    }
}
