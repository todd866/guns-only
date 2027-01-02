//! The ground as the flight sees it.

use crate::runway::Runway;
use crate::taxi::{Path, Ways};
use crate::wheels::under::{Built, Solid};
use guns_render::guns_life::Country;
use guns_core::{JetFrame, JetId, Livery, Quat, V3, v3};
use guns_render::guns_world::{Ground, Map, Paving, Runway as Strip, base, maps};
use guns_render::guns_world::roads::Roads;
use guns_render::guns_world::towns::Towns;
use std::sync::{Arc, OnceLock};

/// Whatever lies below: heights in metres above sea level, at a place given east and north.
pub trait Land {
    fn height(&self, east: f64, north: f64) -> f64;
    /// Nothing within `reach` metres is higher than this. Asked first, because it is cheap.
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64;
    /// A lake or a river.
    fn wet(&self, _east: f64, _north: f64) -> bool {
        false
    }
    /// Top of the highest thing built within `margin` metres of a place, or far below ground where nothing is.
    fn roof(&self, _east: f64, _north: f64, _margin: f64) -> f64 {
        f64::MIN
    }
    /// Local tree canopy height in metres where forest stands, or 0 in the open.
    fn canopy(&self, _east: f64, _north: f64) -> f64 {
        0.0
    }
    /// Whether a building, or something tall that stands about today, reaches as high as this place, no farther than this from it.
    fn struck(&self, _at: V3, _round: f64) -> bool {
        false
    }
    /// Height of a level roof that this place is over, or only just under.
    fn deck(&self, _at: V3) -> Option<f64> {
        None
    }
    /// These tall things stand about from now on, and no others. What is as hard as a building counts in `roof` too.
    fn stand(&mut self, _tall: Vec<Solid>) {}
    /// Its roads and its buildings, if it has them, and the ground itself.
    fn built(&self) -> Option<&Built> {
        None
    }
    fn ground(&self) -> Option<&Ground> {
        None
    }
    /// Which country it is.
    fn map(&self) -> &'static Map {
        &maps::CANYON
    }
    /// How to drive from the ramp to the runway and back.
    fn ways(&self) -> Option<Ways> {
        None
    }
    /// This is the land itself, and not a rough map to be going on with.
    fn is_whole(&self) -> bool {
        true
    }
    /// Where to land, if there is anywhere: home.
    fn runway(&self) -> Option<Runway> {
        self.runways().first().copied()
    }
    /// Everywhere there is to land, home first, each way it can be used.
    fn runways(&self) -> &[Runway] {
        &[]
    }
}

/// A map's runways that a jet can use. The first map's is used one way only.
pub fn runways(map: &'static Map) -> &'static [Runway] {
    static LISTS: [OnceLock<Vec<Runway>>; maps::MAPS.len()] = [const { OnceLock::new() }; maps::MAPS.len()];
    let Some(place) = maps::MAPS.iter().position(|m| *m == map) else { return &[] };
    LISTS[place].get_or_init(|| {
        let open = map.runways.iter().filter(|r| !r.closed && r.paving == Paving::Paved && r.length > 1_000.0);
        open.flat_map(|r| if map.northern { vec![*r, r.other_way()] } else { vec![*r] }).map(|r| Runway::from(&r)).collect()
    })
}

/// The way from the ramp to home's runway and back.
fn ways(map: &'static Map) -> Option<Ways> {
    static WAYS: OnceLock<[Ways; 2]> = OnceLock::new();
    let [valley, north] = WAYS.get_or_init(|| [home_ways(&maps::CANYON.home().into()), elmendorf_ways(&maps::ALASKA.home().into())]);
    [(&maps::CANYON, valley), (&maps::ALASKA, north)].into_iter().find(|(m, _)| *m == map).map(|(_, ways)| ways.clone())
}

/// Along the public map's taxiways: out from a ramp south of the beginning of runway 06, and back from its far end
/// across the closed runway and past the long apron, or straight in after a landing on 24.
fn elmendorf_ways(runway: &Runway) -> Ways {
    let on_runway = |along: f64| {
        let p = runway.point(along, 0.0);
        [p.x, p.z]
    };
    let out = [
        [-36_492.0, -6_800.0],
        [-36_479.0, -6_642.0],
        [-36_563.0, -6_680.0],
        [-36_952.0, -6_809.0],
        [-37_067.0, -6_851.0],
        [-37_184.0, -6_869.0],
        [-37_212.0, -6_851.0],
        [-37_239.0, -6_700.0],
        [-37_225.0, -6_645.0],
        on_runway(110.0),
        on_runway(260.0),
    ];
    let back = [
        on_runway(100.0),
        on_runway(2_960.0),
        [-34_284.0, -6_172.0],
        [-34_248.0, -6_348.0],
        [-34_262.0, -6_385.0],
        [-34_520.0, -6_427.0],
        [-34_542.0, -6_434.0],
        [-34_635.0, -6_434.0],
        [-34_707.0, -6_424.0],
        [-34_792.0, -6_417.0],
        [-35_442.0, -6_411.0],
        [-36_235.0, -6_542.0],
        [-36_305.0, -6_566.0],
        [-36_479.0, -6_642.0],
        [-36_492.0, -6_800.0],
    ];
    // Landed on 24, the way back is the way out, from the far end of a long landing.
    let mut other_back = out.to_vec();
    other_back.pop();
    other_back.push(on_runway(2_900.0));
    other_back.reverse();
    Ways { out: Arc::new(Path::new(&out, 0.0)), back: Arc::new(Path::new(&back, 2_860.0)), other_back: Some(Arc::new(Path::new(&other_back, 2_790.0))) }
}

/// The yellow lines of the first airfield, which pavement.wgsl paints: a taxiway beside the runway, 120 m to
/// the right of it, with a way across at each end, and the ramp half way along.
fn home_ways(runway: &Runway) -> Ways {
    let line = |places: &[(f64, f64)], on_runway: f64| {
        let corners: Vec<[f64; 2]> = places
            .iter()
            .map(|(along, right)| {
                let p = runway.point(*along, *right);
                [p.x, p.z]
            })
            .collect();
        Arc::new(Path::new(&corners, on_runway))
    };
    let far = runway.length - 12.0;
    Ways {
        out: line(&[(720.0, 215.0), (720.0, 120.0), (12.0, 120.0), (12.0, 0.0), (90.0, 0.0)], 0.0),
        back: line(&[(100.0, 0.0), (far, 0.0), (far, 120.0), (720.0, 120.0), (720.0, 215.0)], far - 100.0),
        other_back: None,
    }
}

impl From<&Strip> for Runway {
    fn from(r: &Strip) -> Runway {
        // A jet lands past any part of the paving that may not be landed on.
        Runway {
            threshold: r.point(r.short[0], 0.0),
            heading: r.heading(),
            length: r.length - r.short[0],
            width: r.width,
            break_left: r.break_left,
            circuit: r.circuit,
        }
    }
}

/// Land that knows its lakes and rivers, from the same map that colours them.
pub struct Watered<'a> {
    pub land: &'a dyn Land,
    pub country: Option<&'a dyn Country>,
}

impl Land for Watered<'_> {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.land.height(east, north)
    }
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 {
        self.land.ceiling(east, north, reach)
    }
    fn roof(&self, east: f64, north: f64, margin: f64) -> f64 {
        self.land.roof(east, north, margin)
    }
    fn canopy(&self, east: f64, north: f64) -> f64 {
        self.country.map_or(0.0, |c| if c.cover(east, north).forest > 0.32 { 15.0 } else { 0.0 })
    }
    fn struck(&self, at: V3, round: f64) -> bool {
        self.land.struck(at, round)
    }
    fn deck(&self, at: V3) -> Option<f64> {
        self.land.deck(at)
    }
    fn wet(&self, east: f64, north: f64) -> bool {
        self.country.is_some_and(|c| c.cover(east, north).water > 0.5)
    }
    fn runway(&self) -> Option<Runway> {
        self.land.runway()
    }
    fn map(&self) -> &'static Map {
        self.land.map()
    }
}

/// Aircraft that stand about at home, for anybody near enough to see them. Only for the picture.
/// `missing` are those that are away today.
pub fn parked(map: &Map, from: V3, missing: &[usize]) -> impl Iterator<Item = JetFrame> {
    const SEEN: f64 = 9_000.0;
    let near = *map == maps::ALASKA && (from - v3(base::MIDDLE[0], from.y, base::MIDDLE[1])).length() < SEEN;
    let ground = if near { map.home().threshold.y } else { 0. };
    base::PARKED.iter().filter(move |_| near).enumerate().filter(|(k, _)| !missing.contains(k)).map(move |(k, p)| {
        let mut jet = JetFrame { id: JetId(9_500 + k as u32), kind: p.kind, livery: Livery::Raptor, on_ground: true, running: 0.0, ..Default::default() };
        jet.pos = v3(p.at[0], ground + base::standing(p.kind), p.at[1]);
        jet.att = Quat::from_heading_pitch_bank(p.heading_deg.to_radians(), 0.0, 0.0);
        jet.surfaces.gear = 1.0;
        jet
    })
}

/// A plain at sea level, for tests.
pub struct Plain;

impl Land for Plain {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        0.0
    }
}

impl Land for Arc<Ground> {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.as_ref().height(east, north)
    }
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 {
        self.as_ref().ceiling(east, north, reach)
    }
    fn map(&self) -> &'static Map {
        self.as_ref().map()
    }
    fn runways(&self) -> &[Runway] {
        runways(self.as_ref().map())
    }
    fn ways(&self) -> Option<Ways> {
        ways(self.map())
    }
}

/// The ground with whatever has been built on it.
#[derive(Clone)]
pub struct Terrain {
    ground: Arc<Ground>,
    towns: Option<Arc<Towns>>,
    built: Option<Built>,
    tall: Vec<Solid>,
}

impl Terrain {
    pub fn new(ground: Arc<Ground>, towns: Option<Arc<Towns>>) -> Terrain {
        Terrain { ground, towns, built: None, tall: Vec::new() }
    }
    pub fn with_roads(self, roads: Option<Arc<Roads>>) -> Terrain {
        let built = roads.zip(self.towns.clone()).map(|(roads, towns)| Built { roads, towns, curbside: Arc::default(), kerb: Arc::default() });
        let mut terrain = Terrain { built, ..self };
        if *terrain.map() == guns_render::guns_world::maps::PACIFIC {
            let cars = crate::wheels::coast::curbside(&terrain);
            if let Some(built) = &mut terrain.built { built.curbside = cars.into(); }
        }
        if *terrain.map() == maps::ALASKA && let Some(built) = &mut terrain.built {
            let mut cars = Vec::new();
            guns_render::guns_life::streets::kerb_cars(&built.roads,&built.towns,|_,_,_,at,heading| {
                cars.push(Solid::parked(at,heading,terrain.ground.height(at[0],at[1])));
            });
            built.kerb = cars.into();
        }
        terrain
    }

    /// The tall things that a place is inside of, or this near to.
    fn tall_at(&self, at: V3, round: f64) -> impl Iterator<Item = &Solid> {
        // Most are nowhere near, and that is told first.
        let near = move |s: &&Solid| { let far = s.half[0] + s.half[1] + round; (s.at[0] - at.x).abs() < far && (s.at[1] - at.z).abs() < far };
        self.tall.iter().filter(near).filter(move |s| Solid { half: s.half.map(|h| h + round), ..**s }.holds(at).is_some())
    }

    /// The land that is being drawn, if any is.
    pub fn of(land: &guns_render::land::Land) -> Option<Terrain> {
        let mut terrain = Terrain::new(land.ground()?.clone(), land.towns().cloned()).with_roads(land.roads().cloned());
        if let Some(built) = &mut terrain.built {
            let mut kerb = built.kerb.to_vec();
            for (at, heading, y) in land.driveway_cars() {
                kerb.push(Solid::parked(at, heading, y));
            }
            built.kerb = kerb.into();
        }
        Some(terrain)
    }
}

impl Land for Terrain {
    fn built(&self) -> Option<&Built> {
        self.built.as_ref()
    }
    fn ground(&self) -> Option<&Ground> {
        Some(&self.ground)
    }
    fn height(&self, east: f64, north: f64) -> f64 {
        self.ground.height(east, north)
    }
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 {
        let built = self.ground.ceiling(east, north, reach) + self.towns.as_ref().map_or(0.0, |t| t.tallest([east, north], reach));
        let near = |s: &&Solid| { let far = s.half[0] + s.half[1] + reach; (s.at[0] - east).abs() < far && (s.at[1] - north).abs() < far };
        self.tall.iter().filter(near).fold(built, |top, s| top.max(s.top))
    }
    fn roof(&self, east: f64, north: f64, margin: f64) -> f64 {
        let roads = self.built.as_ref().map(|b| &*b.roads);
        let built = self.towns.as_ref().and_then(|t| t.roof_with_roads([east, north], margin, &self.ground, roads)).unwrap_or(f64::MIN);
        self.tall_at(v3(east, 0.0, north), margin).fold(built, |top, s| top.max(s.top))
    }
    fn struck(&self, at: V3, round: f64) -> bool {
        let roads = self.built.as_ref().map(|b| &*b.roads);
        self.tall_at(at, round).any(|s| at.y < s.top) || self.towns.as_ref().is_some_and(|t| t.over([at.x, at.z], round).any(|b| at.y < b.top_with_roads(&self.ground, roads)))
    }
    fn deck(&self, at: V3) -> Option<f64> {
        // A wheel sinks in a little. Lower than that it is inside and not on it.
        const SINKS: f64 = 1.0;
        let roads = self.built.as_ref().map(|b| &*b.roads);
        let level = self.towns.as_ref()?.over([at.x, at.z], 0.0).filter(|b| b.is_level());
        level.map(|b| b.top_with_roads(&self.ground, roads)).filter(|top| at.y > top - SINKS).reduce(f64::max)
    }
    fn stand(&mut self, tall: Vec<Solid>) {
        self.tall = tall;
    }
    fn map(&self) -> &'static Map {
        self.ground.map()
    }
    fn runways(&self) -> &[Runway] {
        // A draft of a map has no paving yet.
        if self.ground.map().towns.is_some() && self.towns.is_none() { &[] } else { runways(self.ground.map()) }
    }
    fn ways(&self) -> Option<Ways> {
        ways(self.map())
    }
}

/// A rough map of how high the ground may be, for the first minute of a visit to the web page, before
/// the land itself has come. It is never lower than the land, so nothing is hit that cannot be seen.
pub struct Floor {
    heights: Vec<u8>,
    map: &'static Map,
}

impl Floor {
    pub const SIDE: usize = 256;
    const SPACING: f64 = 480.0;
    const HALF: f64 = 61_440.0;

    /// The file made by apps/web/pack.py: the highest land within one cell of each node, south row first.
    pub fn read(heights: Vec<u8>, map: &'static Map) -> Option<Floor> {
        (heights.len() == Self::SIDE * Self::SIDE).then_some(Floor { heights, map })
    }
}

impl Land for Floor {
    fn is_whole(&self) -> bool {
        false
    }
    fn height(&self, east: f64, north: f64) -> f64 {
        let place = |v: f64| ((v + Self::HALF) / Self::SPACING).clamp(0.0, Self::SIDE as f64 - 1.001);
        let (x, y) = (place(east), place(north));
        let (i, j) = (x as usize, y as usize);
        let at = |i: usize, j: usize| self.heights[j * Self::SIDE + i] as f64 * self.map.floor_step;
        let (u, v) = (x - i as f64, y - j as f64);
        (at(i, j) * (1.0 - u) + at(i + 1, j) * u) * (1.0 - v) + (at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u) * v
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        255.0 * self.map.floor_step
    }
    fn map(&self) -> &'static Map {
        self.map
    }
}
