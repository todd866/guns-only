//! Something burns somewhere in the country, and this is that fire with everything that is poured on it.
//!
//! The fire and the water themselves are [`guns_render::guns_life::fire`]. Here is where it burns, when it is over and what
//! came of it: the same for whoever fights it from the road ([`engine`]), with drones ([`drones`]) or from the air
//! ([`air`]), so that two people can fight the same one in two ways.

pub mod air;
pub mod drones;
pub mod engine;
pub mod journey;

use crate::land::Land;
use guns_core::{DT, V3, math, v3};
use guns_render::guns_life::Country;
use guns_render::guns_life::fire::{Air, Fire, Fuel, House, Spray, Tuning};
use guns_render::land::Burnt;

/// Where something can burn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// An old shed on open ground beside a road on the south side of town, near where a drive begins.
    Shed,
    /// A spruce-and-grass slope above a handful of cabins, facing a long Alaskan lake near the road.
    Hillside,
}

/// Geometry of the Alaskan hillside fire site (Site #3 from the map search: a 10.8° wooded slope above
/// cabins beside a 1,350 m clear-ended lake near Elmendorf and the road).
pub mod hillside {
    use guns_core::V3;

    /// Centre of the 350 m x 224 m fire grid on the hillside, east and north (~540 m from the lake dip bay).
    pub const MIDDLE: [f64; 2] = [-33_730.0, -2_340.0];
    /// Compass heading from the upwind ignition edge toward the cabins, radians (~21° NNE).
    pub const HEADING: f64 = 0.372;
    /// Length along the wind/spread axis and width across the slope, metres (50 x 32 squares of 7 m).
    pub const SIZE: [f64; 2] = [350.0, 224.0];
    pub const SQUARE: f64 = 7.0;
    pub const COLS: usize = 50;
    pub const ROWS: usize = 32;

    /// Midpoint of the 1,350 m clear lake scoop corridor, east and north.
    pub const LAKE_MID: [f64; 2] = [-34_789.0, -2_168.0];
    /// Long-axis heading of the lake (NW to SE), radians (120°).
    pub const LAKE_HEADING: f64 = 120.0 * core::f64::consts::PI / 180.0;
    /// Usable straight water run, metres.
    pub const LAKE_LENGTH: f64 = 1_350.0;
    /// Closest calm dip spot on the lake to the burning slope (open SE bay, ~540 m from the fire).
    pub const DIP_AT: [f64; 2] = [-34_260.0, -2_460.0];
    /// Road overlook point beside the hillside where summer drivers see the smoke plume.
    pub const ROAD_AT: [f64; 2] = [-33_850.0, -2_520.0];

    /// Wind pushing the fire across the slope toward the cabins (~5 m/s).
    pub fn wind() -> V3 {
        V3::from_heading(HEADING, 0.0) * 5.0
    }

    /// Summer hillside fire day: warm dry air, 5 m/s wind toward the cabins.
    pub fn air() -> guns_render::guns_life::fire::Air {
        guns_render::guns_life::fire::Air { wind: wind(), cold: 21.0, drought: 0.72 }
    }

    /// Easier fire tuning for a child: slower spread, less water needed, gentler relight.
    /// Same rules and equations as standard; never a second fire model.
    pub fn easy_tuning() -> guns_render::guns_life::fire::Tuning {
        guns_render::guns_life::fire::Tuning { spread: 0.56, need: 0.55, relight: 0.45, freeze: 1.0, embers: 0.40 }
    }
}

/// The shed's middle, which way its long side runs, and how long, wide and high it is, metres.
const SHED: ([f64; 2], f64, [f64; 3]) = ([-36_705.0, -25_576.2], -0.173, [11.0, 7.0, 5.2]);
/// World `[east, north]` of the shed beside the road, metres.
pub const SHED_AT: [f64; 2] = SHED.0;

/// Gentler fire tuning for Easy / young players: slower spread and relight, less water needed. Same physics rules.
pub fn child_tuning() -> Tuning {
    Tuning { spread: 0.68, need: 0.72, relight: 0.48, freeze: 1.0, embers: 0.50 }
}
/// It burns this long before anybody is called, ticks.
const SMELT: u32 = 20 * 120;
/// Seconds without anything that could flare up again before it counts as out.
const OUT: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// It is out, and this share of what stood there is still there.
    Saved(f64),
    /// There was nothing left to save.
    Lost,
}

#[derive(Clone)]
pub struct Blaze {
    pub site: Site,
    pub fire: Fire,
    pub spray: Spray,
    /// Firefighting drone flock launched from a parked truck or fire engine roof.
    pub drones: Option<drones::Flock>,
    /// The most that has burnt at once, square metres, for the bar of what still burns ([`journey::still_burning`]).
    pub peak: f64,
}

impl Blaze {
    /// Easier fire tuning for a child: spreads more slowly, needs less water, and coals relight less eagerly.
    pub fn easy_tuning() -> Tuning {
        Tuning { spread: 0.72, need: 0.75, relight: 0.65, freeze: 0.80, embers: 0.70 }
    }

    /// A fire that somebody has just noticed.
    pub fn begin(site: Site, seed: u32, land: &dyn Land, air: Air, tuning: Tuning) -> Blaze {
        Self::begin_with_country(site, seed, land, None, air, tuning)
    }

    /// A fire using real land cover (`country`) where available so wild fuel matches what grows there.
    pub fn begin_with_country(
        site: Site,
        seed: u32,
        land: &dyn Land,
        country: Option<&dyn Country>,
        air: Air,
        tuning: Tuning,
    ) -> Blaze {
        let mut fire = Fire::new(seed, air, tuning);
        match site {
            Site::Shed => {
                let (at, heading, [length, width, height]) = SHED;
                let house = House { at: v3(at[0], land.height(at[0], at[1]), at[1]), heading, length, width, height }
                    .stand(|e, n| land.height(e, n));
                fire.house(house);
                fire.ignite(house.place(length * 0.5, 0.0, 0.5), 1.2);
                let mut blaze = Blaze { site, fire, spray: Spray::new(seed), drones: None, peak: 0.0 };
                for _ in 0..SMELT { blaze.step(land); }
                blaze
            }
            Site::Hillside => {
                let ground = |e: f64, n: f64| land.height(e, n);
                let fuel_at = |e: f64, n: f64| -> Option<Fuel> {
                    if let Some(c) = country {
                        let cov = c.cover(e, n);
                        if cov.water > 0.35 {
                            return None;
                        }
                        if cov.forest > 0.42 {
                            return Some(Fuel::Spruce);
                        }
                        if cov.field > 0.30 || cov.forest > 0.14 {
                            return Some(Fuel::Brush);
                        }
                        return Some(Fuel::Grass);
                    }
                    // Deterministic spruce + brush + dry grass mosaic matching Site #3's cover (71% spruce, 23% open).
                    let h = (math::sin(e * 0.037) * math::cos(n * 0.041) + 0.35 * math::sin(e * 0.013 + n * 0.019)).clamp(-1.0, 1.0);
                    if h > -0.30 { Some(Fuel::Spruce) } else if h > -0.68 { Some(Fuel::Brush) } else { Some(Fuel::Grass) }
                };
                fire.hillside(hillside::MIDDLE, hillside::HEADING, hillside::SIZE, hillside::SQUARE, ground, fuel_at);

                // Place cabins right along the downwind edge of the hillside so an unchecked fire reaches them
                // after crossing the slope in ~8 minutes. Use real buildings from the map where they stand nearby.
                let along = V3::from_heading(hillside::HEADING, 0.0);
                let across = v3(along.z, 0.0, -along.x);
                let edge_mid = v3(hillside::MIDDLE[0], 0.0, hillside::MIDDLE[1]) + along * (hillside::SIZE[0] * 0.5 + 3.0);
                let mut added = 0usize;
                if let Some(built) = land.built() {
                    let mut near: Vec<_> = built
                        .towns
                        .near([edge_mid.x, edge_mid.z], 260.0)
                        .filter(|b| matches!(b.build, guns_render::guns_world::towns::Build::House | guns_render::guns_world::towns::Build::Shed | guns_render::guns_world::towns::Build::Barn))
                        .collect();
                    near.sort_by(|a, b| {
                        let da = math::sq(a.at[0] as f64 - edge_mid.x) + math::sq(a.at[1] as f64 - edge_mid.z);
                        let db = math::sq(b.at[0] as f64 - edge_mid.x) + math::sq(b.at[1] as f64 - edge_mid.z);
                        da.total_cmp(&db)
                    });
                    for b in near.into_iter().take(4) {
                        let (e, n) = (b.at[0] as f64, b.at[1] as f64);
                        // Only link buildings within reach of the downwind fire edge.
                        let d = v3(e - hillside::MIDDLE[0], 0.0, n - hillside::MIDDLE[1]);
                        let al = d.dot(along);
                        let ac = d.dot(across);
                        if al > hillside::SIZE[0] * 0.5 - 24.0 && al < hillside::SIZE[0] * 0.5 + 9.0 && ac.abs() < hillside::SIZE[1] * 0.45 {
                            fire.house(House {
                                at: v3(e, land.height(e, n), n),
                                heading: f64::from(b.heading),
                                length: f64::from(b.length).clamp(7.0, 16.0),
                                width: f64::from(b.width).clamp(5.0, 11.0),
                                height: f64::from(b.height).clamp(4.2, 7.5),
                            }.stand(|e, n| land.height(e, n)));
                            added += 1;
                        }
                    }
                }
                if added == 0 {
                    // Three timber cabins standing just below the downwind edge of the slope.
                    for lat in [-48.0, 0.0, 46.0] {
                        let p = edge_mid + across * lat;
                        fire.house(House {
                            at: v3(p.x, land.height(p.x, p.z), p.z),
                            heading: hillside::HEADING + 0.2,
                            length: 10.5,
                            width: 6.8,
                            height: 4.8,
                        }.stand(|e, n| land.height(e, n)));
                    }
                }

                // Ignite a crisp initial fire front near the upwind foot of the hillside (35 m wide line).
                let start = v3(hillside::MIDDLE[0], 0.0, hillside::MIDDLE[1]) - along * (hillside::SIZE[0] * 0.42);
                for lat in [-18.0, 0.0, 18.0] {
                    let p = start + across * lat;
                    fire.ignite(v3(p.x, land.height(p.x, p.z), p.z), 9.0);
                }
                let mut blaze = Blaze { site, fire, spray: Spray::new(seed), drones: None, peak: 0.0 };
                // Establish the front for 20 s before the player arrives so smoke is already rising cleanly.
                for _ in 0..SMELT { blaze.step(land); }
                blaze
            }
        }
    }

    /// The middle of it, on the ground.
    pub fn middle(&self) -> V3 {
        match self.site {
            Site::Shed => self.fire.houses().first().map_or(V3::ZERO, |h| h.at),
            Site::Hillside => {
                // Average of burning cells if any, otherwise the hillside centre.
                let mut sum = V3::ZERO;
                let mut w = 0.0;
                for c in self.fire.cells() {
                    if c.flame > 0.05 {
                        sum += c.at * c.flame;
                        w += c.flame;
                    }
                }
                if w > 0.0 { sum * (1.0 / w) } else { v3(hillside::MIDDLE[0], 0.0, hillside::MIDDLE[1]) }
            }
        }
    }

    /// Leading downwind edge of the active flames (where a wet strip stops the spread).
    pub fn front_ahead(&self, lead_metres: f64) -> V3 {
        let dir = self.fire.air.wind.flat().unit_or(V3::from_heading(hillside::HEADING, 0.0));
        let mut best: Option<(f64, V3)> = None;
        for c in self.fire.cells() {
            if c.flame > 0.08 && c.fuel.is_wild() {
                let proj = c.at.dot(dir);
                if best.is_none_or(|(b, _)| proj > b) {
                    best = Some((proj, c.at));
                }
            }
        }
        best.map_or_else(|| self.middle(), |(_, p)| p + dir * lead_metres)
    }

    /// Share of the hillside vegetation still standing (0..1).
    pub fn slope_standing(&self) -> f64 {
        let (left, all) = self
            .fire
            .cells()
            .iter()
            .filter(|c| c.fuel.is_wild())
            .fold((0.0, 0.0), |(l, a), c| (l + c.left * c.area, a + c.area));
        if all > 0.0 { left / all } else { 1.0 }
    }

    /// Whether every cabin at the site is still standing (< 15% lost).
    pub fn cabins_standing(&self) -> bool {
        self.fire.homes_lost() < 0.15
    }

    /// Burnt tree mask for the landscape renderer so spruce and birch turn into black trunks as the fire passes.
    pub fn burnt_mask(&self) -> Option<Burnt> {
        if self.site != Site::Hillside {
            return None;
        }
        let along = V3::from_heading(hillside::HEADING, 0.0);
        let across = v3(along.z, 0.0, -along.x);
        let mut char = vec![0u8; hillside::COLS * hillside::ROWS];
        let mut any = false;
        for c in self.fire.cells() {
            if !c.fuel.is_wild() || c.left > 0.88 {
                continue;
            }
            let dx = c.at.x - hillside::MIDDLE[0];
            let dz = c.at.z - hillside::MIDDLE[1];
            let af = (dx * along.x + dz * along.z) / hillside::SQUARE + hillside::COLS as f64 * 0.5;
            let bf = (dx * across.x + dz * across.z) / hillside::SQUARE + hillside::ROWS as f64 * 0.5;
            if af >= 0.0 && bf >= 0.0 && (af as usize) < hillside::COLS && (bf as usize) < hillside::ROWS {
                let idx = af as usize * hillside::ROWS + bf as usize;
                let v = ((1.0 - c.left).clamp(0.0, 1.0) * 255.0) as u8;
                char[idx] = char[idx].max(v);
                if v > 50 {
                    any = true;
                }
            }
        }
        any.then_some(Burnt {
            middle: hillside::MIDDLE,
            heading: hillside::HEADING,
            size: hillside::SIZE,
            square: hillside::SQUARE,
            cols: hillside::COLS,
            rows: hillside::ROWS,
            char,
        })
    }

    /// One tick: drones fly and drop/spray water, what is in the air flies on and lands, and then it burns.
    pub fn step(&mut self, land: &dyn Land) {
        if let Some(mut drones) = self.drones.take() {
            drones.step(self, land);
            self.drones = Some(drones);
        }
        self.spray.step(&mut self.fire, |e, n| land.height(e, n));
        self.fire.step();
        self.peak = self.peak.max(journey::burning(self));
    }

    /// Seconds since somebody noticed it.
    pub fn going(&self) -> f64 {
        f64::from(u32::try_from(self.fire.age()).unwrap_or(u32::MAX).saturating_sub(SMELT)) * DT
    }

    pub fn outcome(&self) -> Option<Outcome> {
        match self.site {
            Site::Shed => {
                let lost = self.fire.lost();
                if lost > 0.9 { return Some(Outcome::Lost); }
                (self.fire.quiet() > OUT).then_some(Outcome::Saved(1.0 - lost))
            }
            Site::Hillside => {
                if self.fire.homes_lost() > 0.85 {
                    return Some(Outcome::Lost);
                }
                if self.fire.quiet() > OUT {
                    return Some(if self.cabins_standing() {
                        Outcome::Saved(self.slope_standing())
                    } else {
                        Outcome::Lost
                    });
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
