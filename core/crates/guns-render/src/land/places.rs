//! What people have built that stands as models: on the first map the home airfield and a village on the rim
//! of the canyon, both invented. And the lights of every map's runways.

use guns_core::{V3, math, units::deg, v3};
use guns_world::{Ground, Map, Runway, base, maps, runway};

use super::LandError;
use super::bake::{chance, hash};
use super::clear::Built;
use super::crowd::{ALWAYS, Placed, turned};
use super::kit::Kit;
use super::plants::Soil;

pub struct Standing {
    pub item: usize,
    pub at: V3,
    pub heading: f64,
    pub placed: Placed,
}

/// Somebody or something that a mission puts on the ground for a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visitor {
    /// The name of a model in the scenery file, or `sheep` or `spotter`. Empty for a clearing with nobody in
    /// it.
    pub name: &'static str,
    /// East and north, metres, and the compass heading it faces, radians.
    pub at: [f64; 2],
    pub heading: f64,
    /// No tree stands nearer than this.
    pub room: f64,
}

/// The village, the airfield, the visitors, the ice in the lakes and the real airfield, each with a point of its own from which its things are
/// placed, so that they do not shake for want of digits.
pub const ORIGINS: usize = 5;
const VISITING: usize = 2;
const AFLOAT: usize = 3;

/// A strip or a round patch on the ground, metres, from one end to the other.
pub struct Mark {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub half_width: f64,
}

pub struct Lamp {
    pub at: V3,
    pub radius: f32,
    pub color: [f32; 3],
}

const WHITE: [f32; 3] = [1.0, 0.86, 0.62];

pub struct Places {
    map: &'static Map,
    pub origins: [V3; ORIGINS],
    pub standing: Vec<Standing>,
    /// Worn earth.
    pub lanes: Vec<Mark>,
    /// Short grass.
    pub lawns: Vec<Mark>,
    pub lamps: Vec<Lamp>,
    /// How many of `standing` belong here for good.
    settled: usize,
    visitors: Vec<Visitor>,
    away: Vec<usize>,
}

/// The water before the Knik glacier and the lake behind it: middle, width and height, metres.
const LAKES: [[f64; 4]; 2] = [[30_600.0, 8_600.0, 3_600.0, 9_500.0], [33_400.0, -3_000.0, 6_600.0, 5_200.0]];

pub const VILLAGE: [f64; 2] = [29_480.0, 30_930.0];

/// Across the runway to the right of the landing direction, and along it from the threshold.
fn beside_runway(across: f64, along: f64) -> [f64; 2] {
    let (s, c) = math::sin_cos(deg(runway::HEADING_DEG));
    [runway::THRESHOLD.x + s * along + c * across, runway::THRESHOLD.z + c * along - s * across]
}

/// Where nothing may grow: the airfield, and the way in and out of it.
fn on_airfield(east: f64, north: f64) -> bool {
    let (s, c) = math::sin_cos(deg(runway::HEADING_DEG));
    let (x, z) = (east - runway::THRESHOLD.x, north - runway::THRESHOLD.z);
    let (across, along) = (x * c - z * s, x * s + z * c);
    along > -900.0 && along < runway::LENGTH + 700.0 && (across.abs() < 170.0 || (-20.0..360.0).contains(&across) && (380.0..1540.0).contains(&along))
}

fn near_village(p: [f64; 2]) -> bool {
    (p[0] - VILLAGE[0]).abs().max((p[1] - VILLAGE[1]).abs()) < 1500.0
}

impl Mark {
    fn away(&self, p: [f64; 2]) -> f64 {
        let (d, q) = ([self.to[0] - self.from[0], self.to[1] - self.from[1]], [p[0] - self.from[0], p[1] - self.from[1]]);
        let long = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
        let t = ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0);
        let (x, y) = (q[0] - t * d[0], q[1] - t * d[1]);
        (x * x + y * y).sqrt() - self.half_width
    }
}

impl Places {
    /// `soil` says where there is ice for some to float, and `built` where the taxiways are.
    pub fn new(kit: &Kit, ground: &Ground, soil: Option<&Soil>, built: Option<&Built>) -> Result<Places, LandError> {
        let origins = [v3(VILLAGE[0], 0.0, VILLAGE[1]), v3(runway::THRESHOLD.x, 0.0, runway::THRESHOLD.z), v3(1e9, 0.0, 1e9), v3(LAKES[0][0], 0.0, LAKES[0][1]), v3(base::MIDDLE[0], 0.0, base::MIDDLE[1])];
        let map = ground.map();
        let mut p = Places { map, origins, standing: Vec::new(), lanes: Vec::new(), lawns: Vec::new(), lamps: Vec::new(), settled: 0, visitors: Vec::new(), away: Vec::new() };
        if *map == maps::CANYON {
            p.airfield(kit, ground)?;
            p.village(kit, ground)?;
        }
        if let Some(soil) = soil.filter(|_| *map == maps::ALASKA) {
            p.float_ice(kit, ground, soil)?;
        }
        if let Some(built) = built {
            super::base::furnish(&mut p, kit, ground, built)?;
            super::city::furnish(&mut p, kit, ground, built)?;
        }
        map.runways.iter().filter(|r| r.lit && !r.closed).for_each(|r| p.light(r));
        // A taxiway or a live runway may cross a closed one. Leave its full width and shoulders dark.
        for r in map.runways.iter().filter(|r| r.closed) {
            p.lamps.retain(|lamp| !on_pavement(r,lamp.at));
        }
        p.settled = p.standing.len();
        Ok(p)
    }

    /// What has broken off the Knik glacier, in the lakes along its foot: most and largest near the ice.
    fn float_ice(&mut self, kit: &Kit, ground: &Ground, soil: &Soil) -> Result<(), LandError> {
        let kinds = ["berg a", "berg b", "berg c"].map(|name| kit.find(name));
        const APART: f64 = 65.0;
        for (l, [east, north, wide, tall]) in LAKES.into_iter().enumerate() {
            let (columns, rows) = ((wide / APART) as i32, (tall / APART) as i32);
            for (i, j) in (0..rows).flat_map(|j| (0..columns).map(move |i| (i, j))) {
                let pick = |seed: u32| chance(hash(i + 977 * l as i32, j, 740 + seed)) as f64;
                let p = [east + (i as f64 - columns as f64 * 0.5 + pick(0)) * APART, north + (j as f64 - rows as f64 * 0.5 + pick(1)) * APART];
                if soil.cover_at(p[0], p[1])[2] < 0.97 {
                    continue;
                }
                let icy = |r: f64| (0..8).filter(|k| { let (s, c) = (*k as f64 * 0.785).sin_cos(); soil.kinds_at(p[0] + s * r, p[1] + c * r)[0] > 0.5 }).count() as f64 / 8.0;
                let near = (icy(180.0) * 1.6 + icy(450.0) + icy(900.0) * 0.5).min(1.4);
                if pick(2) > 0.10 + 0.50 * near || near == 0.0 {
                    continue;
                }
                let size = (0.35 + 1.9 * pick(3).powi(4)) * (0.6 + 0.5 * near);
                let item = kinds[(pick(4) * 2.999) as usize].clone()?;
                let heading = pick(5) * core::f64::consts::TAU;
                let at = v3(p[0], ground.height(p[0], p[1]) - 0.2, p[1]);
                let placed = Placed { at: (at - self.origins[AFLOAT]).to_f32(), scale: size as f32, turn: turned(heading), tint: [0, 0, 0, ALWAYS], tall: kit.items[item].height() * size as f32, origin: AFLOAT as u32 };
                self.standing.push(Standing { item, at, heading, placed });
            }
        }
        Ok(())
    }

    /// What stands here now belongs here for good, and stays when visitors go.
    pub(super) fn settle(&mut self) {
        self.settled = self.standing.len();
    }

    /// Send the last visitors home and put these where they want to be.
    pub fn receive(&mut self, kit: &Kit, ground: &Ground, visitors: &[Visitor]) -> Result<(), LandError> {
        self.standing.truncate(self.settled);
        self.visitors = visitors.to_vec();
        if let Some(first) = visitors.first() {
            self.origins[VISITING] = v3(first.at[0], 0.0, first.at[1]);
        }
        visitors.iter().filter(|v| !v.name.is_empty()).try_for_each(|v| self.stand(kit, ground, v.name, v.at, v.heading))
    }

    /// Big aircraft stand on wheels that are drawn with the field. Those of one that is away go with it.
    pub fn leave_out(&mut self, kit: &Kit, missing: &[usize]) {
        if self.away == missing {
            return;
        }
        self.away = missing.to_vec();
        for s in self.standing[..self.settled].iter_mut().filter(|s| kit.items[s.item].name.ends_with(" gear")) {
            let is_away = missing.iter().any(|k| { let p = base::PARKED[*k].at; (p[0] - s.at.x).abs() + (p[1] - s.at.z).abs() < 1.0 });
            s.placed.scale = if is_away { 0.0 } else { 1.0 };
        }
    }

    pub fn visitors(&self) -> &[Visitor] {
        &self.visitors
    }

    /// Whether a tree of this half width may stand here.
    pub fn free(&self, p: [f64; 2], half_width: f64) -> bool {
        if !self.visitors.iter().all(|v| (v.at[0] - p[0]).powi(2) + (v.at[1] - p[1]).powi(2) > v.room * v.room) {
            return false;
        }
        if *self.map != maps::CANYON {
            return true;
        }
        !on_airfield(p[0], p[1])
            && (!near_village(p)
                || self.lanes.iter().all(|l| l.away(p) > half_width * 0.5)
                    && self.standing.iter().all(|s| {
                        let (x, z) = (s.at.x - p[0], s.at.z - p[1]);
                        x * x + z * z > (half_width + 9.0) * (half_width + 9.0)
                    }))
    }

    /// Whether this is somebody's garden, where trees have been planted.
    pub fn is_garden(&self, p: [f64; 2]) -> bool {
        *self.map == maps::CANYON && near_village(p) && self.lawns.iter().any(|l| (0.0..22.0).contains(&l.away(p)))
    }

    /// Set something down. On a slope it stands where the lowest part of it touches.
    pub(super) fn stand(&mut self, kit: &Kit, ground: &Ground, name: &str, at: [f64; 2], heading: f64) -> Result<(), LandError> {
        let item = kit.find(name)?;
        let r = kit.items[item].spread() as f64 * 0.7;
        let low = [(0.0, 0.0), (r, r), (-r, r), (r, -r), (-r, -r)].iter().map(|(e, n)| ground.height(at[0] + e, at[1] + n)).fold(f64::MAX, f64::min);
        let at = v3(at[0], low, at[1]);
        let origin = (0..ORIGINS).min_by(|a, b| (self.origins[*a] - at).length_sq().total_cmp(&(self.origins[*b] - at).length_sq())).unwrap_or(0);
        // The straw of a roof and the ivy on a ruin.
        let tint = [103, 109, 66, ALWAYS];
        let placed = Placed { at: (at - self.origins[origin]).to_f32(), scale: 1.0, turn: turned(heading), tint, tall: kit.items[item].height(), origin: origin as u32 };
        self.standing.push(Standing { item, at, heading, placed });
        Ok(())
    }

    /// The same at a height of its own, over water or on a deck.
    pub(super) fn stand_at(&mut self, kit: &Kit, name: &str, at: V3, heading: f64) -> Result<(), LandError> {
        let item = kit.find(name)?;
        let origin = (0..ORIGINS).min_by(|a, b| (self.origins[*a] - at).length_sq().total_cmp(&(self.origins[*b] - at).length_sq())).unwrap_or(0);
        let placed = Placed { at: (at - self.origins[origin]).to_f32(), scale: 1.0, turn: turned(heading), tint: [0, 0, 0, ALWAYS], tall: kit.items[item].height(), origin: origin as u32 };
        self.standing.push(Standing { item, at, heading, placed });
        Ok(())
    }

    /// Rectangles of pavement are drawn by pavement.wgsl; this puts things on and beside them.
    fn airfield(&mut self, kit: &Kit, ground: &Ground) -> Result<(), LandError> {
        let along = deg(runway::HEADING_DEG);
        let (to_runway, to_approach) = (along - deg(90.0), along + deg(180.0));
        let list: &[(&str, f64, f64, f64)] = &[
            ("control_tower", 292.0, 905.0, to_runway),
            ("hangar_arched", 278.0, 540.0, to_runway),
            ("hangar_arched", 278.0, 610.0, to_runway),
            ("hangar_arched", 278.0, 750.0, to_runway),
            ("hardened_shelter", 188.0, 1240.0, to_runway),
            ("hardened_shelter", 188.0, 1330.0, to_runway),
            ("hardened_shelter", 188.0, 1420.0, to_runway),
            ("fuel_truck", 236.0, 668.0, along + 0.3),
            ("fuel_truck", 230.0, 674.0, along + 0.3),
            ("tug", 215.0, 590.0, along + 2.0),
            ("tug", 160.0, 1268.0, along + 2.9),
            ("arresting_gear", -34.0, 480.0, to_runway + deg(180.0)),
            ("arresting_gear", 34.0, 480.0, to_runway),
            ("windsock", -85.0, 260.0, 0.6),
            ("windsock", -85.0, runway::LENGTH - 260.0, 0.6),
            ("gate_chainlink", 330.0, 690.0, to_runway),
            ("water_tower", 318.0, 830.0, 0.0),
        ];
        for (name, across, up, heading) in list {
            self.stand(kit, ground, name, beside_runway(*across, *up), *heading)?;
        }
        for k in 0..4 {
            self.stand(kit, ground, "papi_box", beside_runway(-37.0 - 9.0 * k as f64, 400.0), to_approach)?;
        }
        for k in 1..=10 {
            self.stand(kit, ground, "approach_light_mast", beside_runway(0.0, -60.0 * k as f64), to_approach)?;
        }
        self.lawns.push(Mark { from: beside_runway(60.0, -120.0), to: beside_runway(60.0, runway::LENGTH + 120.0), half_width: 130.0 });
        self.lawns.push(Mark { from: beside_runway(220.0, 480.0), to: beside_runway(220.0, 1440.0), half_width: 110.0 });
        self.lanes.push(Mark { from: beside_runway(250.0, 690.0), to: beside_runway(700.0, 690.0), half_width: 4.0 });

        Ok(())
    }

    fn light(&mut self, r: &Runway) {
        const RED: [f32; 3] = [1.0, 0.07, 0.05];
        let edge = r.width * 0.5 + 1.5;
        // The last part is amber.
        let last = (r.length * 0.5).min(600.0);
        for k in 0..=(r.length / 60.0) as i32 {
            let up = k as f64 * 60.0;
            let color = if r.length - up < last { [1.0, 0.62, 0.18] } else { WHITE };
            self.lamp(r, [-edge, up, 0.8], 0.5, color, 1.0);
            self.lamp(r, [edge, up, 0.8], 0.5, color, 1.0);
        }
        for k in -7..=7 {
            let across = k as f64 * r.width / 14.0;
            self.lamp(r, [across, -2.0, 0.6], 0.45, [0.12, 1.0, 0.35], 1.1);
            self.lamp(r, [across, r.length + 2.0, 0.6], 0.45, RED, 1.0);
        }
        if r.length < 2000.0 {
            return;
        }
        self.light_way_in(r);
        if self.map.northern {
            self.light_way_in(&r.other_way());
        }
    }

    /// The rows of lights before the threshold, and the four beside it that show the way down.
    fn light_way_in(&mut self, r: &Runway) {
        for k in 1..=14 {
            let half = if k % 5 == 0 { 5 } else { 1 };
            (-half..=half).for_each(|i| self.lamp(r, [3.0 * i as f64, -60.0 * k as f64, 2.4], 0.5, WHITE, 1.5));
        }
        for k in 0..4 {
            let across = -(r.width * 0.5 + 14.5) - 9.0 * k as f64;
            self.lamp(r, [across, 399.0, 0.7], 0.7, if k < 2 { [1.0, 0.07, 0.05] } else { [1.0, 0.95, 0.85] }, 2.6);
        }
    }

    /// At metres across a runway, along it, and above it.
    fn lamp(&mut self, r: &Runway, [across, along, above]: [f64; 3], radius: f32, color: [f32; 3], gain: f32) {
        self.lamps.push(Lamp { at: r.point(along, across) + V3::UP * above, radius, color: color.map(|c| c * gain) });
    }

    /// One long lane with houses on both sides, a side lane up to the church, and barns behind.
    fn village(&mut self, kit: &Kit, ground: &Ground) -> Result<(), LandError> {
        let place = |x: f64, y: f64| {
            let (s, c) = math::sin_cos(deg(34.0));
            [VILLAGE[0] + x * c - y * s, VILLAGE[1] + x * s + y * c]
        };
        let lane: Vec<[f64; 2]> =
            [(-620.0, -60.0), (-380.0, -10.0), (-220.0, 14.0), (-90.0, 4.0), (40.0, -14.0), (170.0, 2.0), (300.0, 34.0), (560.0, 60.0), (900.0, 150.0)].map(|(x, y)| place(x, y)).into();
        let side: Vec<[f64; 2]> = [(40.0, -14.0), (52.0, 40.0), (44.0, 96.0), (70.0, 170.0), (40.0, 420.0)].map(|(x, y)| place(x, y)).into();
        for (path, half_width) in [(&lane, 2.9), (&side, 2.2)] {
            self.lanes.extend(path.windows(2).map(|w| Mark { from: w[0], to: w[1], half_width }));
        }
        let houses = ["house_a", "house_b", "house_c", "house_a", "house_b", "house_d"];
        let mut n = 0;
        for (path, first, last) in [(&lane, 200.0, 1010.0), (&side, 40.0, 150.0)] {
            let mut walked = 0.0;
            let mut next = first;
            for w in path.windows(2) {
                let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let long = (dx * dx + dy * dy).sqrt();
                let (dx, dy) = (dx / long, dy / long);
                while next < walked + long && next < last {
                    let pick = |seed| chance(hash(n, 17, seed)) as f64;
                    let hand = if n % 2 == 0 { 1.0 } else { -1.0 };
                    // Front doors face the lane.
                    let faces = v3(-dy * hand, 0.0, dx * hand);
                    let back = 15.0 + 8.0 * pick(1);
                    let t = next - walked;
                    let at = [w[0][0] + dx * t - faces.x * back, w[0][1] + dy * t - faces.z * back];
                    let heading = faces.heading() + 0.25 * (pick(2) - 0.5);
                    self.stand(kit, ground, houses[(pick(3) * houses.len() as f64) as usize % houses.len()], at, heading)?;
                    self.lawns.push(Mark { from: at, to: [at[0] - faces.x * 14.0, at[1] - faces.z * 14.0], half_width: 17.0 });
                    let gate = [w[0][0] + dx * t, w[0][1] + dy * t];
                    self.lanes.push(Mark { from: gate, to: [at[0] + faces.x * 5.0, at[1] + faces.z * 5.0], half_width: 1.3 });
                    let yard = [at[0] - faces.x * 34.0, at[1] - faces.z * 34.0];
                    let room = self.standing.iter().all(|s| (s.at.x - yard[0]).powi(2) + (s.at.z - yard[1]).powi(2) > 27.0 * 27.0);
                    if n % 4 == 1 && room {
                        self.stand(kit, ground, "barn_long", yard, heading + deg(90.0))?;
                        self.lanes.push(Mark { from: at, to: yard, half_width: 5.0 });
                    }
                    next += 17.0 + 13.0 * pick(4);
                    n += 1;
                }
                walked += long;
            }
        }
        self.stand(kit, ground, "church_wooden", place(98.0, 128.0), deg(270.0))?;
        self.lawns.push(Mark { from: place(98.0, 128.0), to: place(98.0, 128.0), half_width: 34.0 });
        self.stand(kit, ground, "water_tower", place(-250.0, 74.0), 0.0)?;
        self.stand(kit, ground, "grain_silos", place(470.0, 96.0), deg(120.0))?;
        self.stand(kit, ground, "farm_ruin", place(-560.0, 60.0), deg(200.0))?;
        for k in 0..14 {
            let (row, i) = (k / 5, k % 5);
            self.stand(kit, ground, "hay_bale", place(150.0 + 27.0 * i as f64 + 5.0 * row as f64, 110.0 + 31.0 * row as f64), 0.9 + k as f64)?;
        }
        for (k, (x, y)) in [(-60.0, 150.0), (-54.0, 157.0), (-68.0, 161.0), (-49.0, 146.0), (-75.0, 149.0)].into_iter().enumerate() {
            self.stand(kit, ground, if k % 3 == 0 { "horse" } else { "horse_grazing" }, place(x, y), 0.8 * k as f64)?;
        }
        Ok(())
    }
}

fn on_pavement(r: &Runway, at: V3) -> bool {
    let ahead = V3::from_heading(r.heading(),0.);
    let delta = at-r.threshold;
    let along = delta.dot(ahead);
    // Seven metres of shoulder on either side, as in runway.wgsl.
    (-0.5..=r.length+0.5).contains(&along) && delta.dot(V3::UP.cross(ahead)).abs() <= r.width*0.5+7.
}

#[test]
fn crossing_lamps_stay_off_the_closed_paving() {
    let r = maps::ALASKA.runways.iter().find(|r| r.closed).unwrap();
    for d in [0.,540.,942.,r.length] {
        for x in [-28.,-5.5,0.,5.5,28.] {
            assert!(on_pavement(r,r.point(d,x)+V3::UP*0.8));
        }
    }
    assert!(!on_pavement(r,r.point(540.,34.)));
}
