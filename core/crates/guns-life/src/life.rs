//! Everything alive near the jet. The land is divided into squares; those near the eye are peopled, a
//! few at a time, always with the same people, and those left behind are forgotten.

use crate::asks::{Ask, Home, cast};
use crate::birds::{self, Flock};
use crate::chance::{hash, pick};
use crate::country::Country;
use crate::dust::{self, Ageing};
use crate::ears::{EARSHOT, EVERY, Ears, Noise};
use crate::fields::{Cell, PARCEL, place};
use crate::folk::{Person, Temper};
use crate::hay::{self, Hay};
use crate::herds::{self, Herd};
use crate::picture::{Body, Moment, PUFFS, Picture, Shape, Sight, WASH};
use crate::sky::Sky;
use crate::smoke::{self, GUST_LASTS, Gust, Smoke};
use crate::traffic::{Held, Road, Trail, lanes_of, ploughing};
use crate::{trips, water};
use guns_core::{JetFrame, JetId, JetKind, Livery, Quat, V3};
use guns_world::roads::Roads;
use std::collections::VecDeque;
use std::sync::Arc;

/// Fields to a side of one square.
const BLOCK: i32 = 5;
const SQUARE: f64 = PARCEL * BLOCK as f64;
/// Squares nearer than this are peopled, and those farther than the second are forgotten, metres.
const NEAR: f64 = 7_000.0;
const FAR: f64 = 9_500.0;

/// Marks a trail that is smoke.
const SMOKE: u32 = u32::MAX;
const SMOKE_SIGHT: f64 = 4_000.0;
/// Moments of a low pass that are remembered.
const GUSTS: usize = 100;
/// Height of a jet's middle when it stands on its wheels.
const WHEELS: f64 = 2.1;

/// Something that happened to somebody, for missions, sound and the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Happening {
    pub time: f64,
    /// What [`Life::ask`] gave, if this was asked for.
    pub who: Option<u32>,
    pub what: What,
    pub at: V3,
    /// 1 is a fast pass at full dry power 100 metres away.
    pub loud: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// Birds broke up and scattered.
    BirdsScattered(Shape),
    /// Animals bolted.
    Startled(Shape),
    Waved,
    /// Somebody has shaken a fist.
    Annoyed,
    Filmed,
    CoveredEars,
    /// A field of cut hay is not in rows any more.
    HayBlown,
}

/// Something that stands where it is.
pub struct Fixture {
    pub body: Body,
    /// Washing flaps.
    pub flaps: bool,
}

/// All that lives in one square, or was asked for together.
#[derive(Default)]
pub struct Cast {
    pub roads: Vec<Road>,
    /// Ways that jets on the ground go along.
    pub taxiing: Vec<Road>,
    pub flocks: Vec<Flock>,
    pub herds: Vec<Herd>,
    pub folk: Vec<Person>,
    pub smokes: Vec<Smoke>,
    pub fixtures: Vec<Fixture>,
    pub hay: Option<Hay>,
}

struct Square {
    cell: Cell,
    who: Option<u32>,
    cast: Cast,
}

/// The number of an asked-for square is not on the map.
const ASKED: i32 = i32::MIN;

pub struct Life {
    seed: u32,
    land: Arc<dyn Country>,
    /// Near the ground.
    pub wind: V3,
    /// Share of drivers with their lamps on, 0..1.
    pub lamps: f32,
    /// Places with no birds, and how far round: runways, and the ways in and out of them.
    clear: Vec<([f64; 2], f64)>,
    /// Real roads. Without them there are the lanes between old fields.
    roads: Option<Arc<Roads>>,
    street: crate::townsfolk::Street,
    homes: Vec<Home>,
    asked: u32,
    /// Where the jet has just gone over very low, the latest last.
    gusts: VecDeque<Gust>,
    jet: V3,
    squares: Vec<Square>,
    /// Squares still to be peopled, the nearest last.
    wanted: Vec<Cell>,
    looked_from: Option<V3>,
    time: f64,
    listened: f64,
    happened: Vec<Happening>,
    trails: Vec<Trail>,
    ageing: Ageing,
    picture: Picture,
    /// Everybody else in the air, where there is anybody.
    pub sky: Option<Sky>,
    /// Nobody is out on the roads: they are closed for the day.
    pub roads_closed: bool,
    flues: Flues,
}

/// The chimneys that smoke, round one viewer and round a second one far from the first: looked up again only after going some way.
#[derive(Default)]
struct Flues([Seen; 2]);

/// Where they were looked up from, and the top of each with its bits.
#[derive(Default)]
struct Seen {
    from: Option<V3>,
    flues: Vec<(V3, u32)>,
}

impl Flues {
    const SEEN: f64 = 240.0;
    const AGAIN: f64 = 60.0;

    fn round(&mut self, eye: V3, towns: &guns_world::towns::Towns, roads: &Roads, land: &dyn Country) -> &[(V3, u32)] {
        let off = |f: &Seen| f.from.map_or(600.0 * 600.0, |from| (from - eye).flat().length_sq());
        let held = &mut self.0[usize::from(off(&self.0[1]) < off(&self.0[0]))];
        if off(held) > Self::AGAIN * Self::AGAIN {
            held.from = Some(eye);
            held.flues.clear();
            held.flues.extend(towns.near([eye.x, eye.z], Self::SEEN + Self::AGAIN).filter(|b| (crate::streets::flue_choice(b) >> 8).is_multiple_of(3)).filter_map(|b| {
                let (top, _, choice) = crate::streets::house_flue(b, |x, z| land.height(x, z), roads)?;
                Some((top + V3::UP * 1.35, choice))
            }));
        }
        &held.flues
    }
}

impl Life {
    pub fn new(seed: u64, land: Arc<dyn Country>, wind: V3) -> Life {
        Life {
            seed: hash(seed as i32, (seed >> 32) as i32, 1),
            land,
            wind: wind.flat(),
            lamps: 0.0,
            clear: Vec::new(),
            roads: None,
            street: Default::default(),
            homes: Vec::new(),
            asked: 0,
            gusts: VecDeque::with_capacity(GUSTS),
            jet: V3::UP * 9_000.0,
            squares: Vec::new(),
            wanted: Vec::new(),
            looked_from: None,
            time: 0.0,
            listened: f64::MIN,
            happened: Vec::with_capacity(64),
            trails: Vec::with_capacity(96),
            ageing: Ageing::default(),
            picture: Picture::roomy(),
            sky: None,
            flues: Flues::default(),
            roads_closed: false,
        }
    }

    /// Keep every bird this far from a line on the map, such as a runway with its approaches or the climb
    /// of a heavy aircraft. Call before the flight begins.
    pub fn keep_birds_from(&mut self, from: [f64; 2], to: [f64; 2], reach: f64) {
        let parts = (crate::route::length(&[from, to]) / reach).ceil().max(1.0) as i32;
        self.clear.extend((0..=parts).map(|k| {
            let t = k as f64 / parts as f64;
            ([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t], reach * 1.12)
        }));
        self.forget();
    }

    /// Drive on these from now on.
    pub fn use_roads(&mut self, roads: Arc<Roads>) {
        self.roads = Some(roads);
        self.forget();
    }

    pub fn use_towns(&mut self, towns: Arc<guns_world::towns::Towns>) {
        if let Some(roads) = &self.roads { self.street.plan(towns, roads); }
    }

    pub fn street_weather(&mut self, winter: bool, falling: bool, late: bool) {
        self.street.winter = winter;
        self.street.falling = falling;
        self.street.late = late;
    }

    /// Say where people live: some of the houses get smoke, washing and somebody in the yard.
    pub fn add_homes(&mut self, homes: impl IntoIterator<Item = Home>) {
        self.homes.extend(homes);
        self.forget();
    }

    /// Whoever is here already may have to go.
    fn forget(&mut self) {
        self.squares.retain(|s| s.cell[0] == ASKED);
        self.looked_from = None;
    }

    /// Have something at a place for as long as the mission lasts. What happens to it is told with the number
    /// this returns.
    pub fn ask(&mut self, ask: &Ask) -> u32 {
        self.asked += 1;
        let mut cast = cast(ask, hash(self.asked as i32, 17, self.seed), self.land.as_ref(), self.roads.as_deref());
        cast.flocks.retain(|f| !self.clear.iter().any(|(at, reach)| f.visits(*at, *reach)));
        self.squares.push(Square { cell: [ASKED, self.asked as i32], who: Some(self.asked), cast });
        self.asked
    }

    /// Send home some of what was asked for.
    pub fn send_home(&mut self, who: &[u32]) {
        self.squares.retain(|s| s.who.is_none_or(|w| !who.contains(&w)));
    }

    /// Send home everything that was asked for.
    pub fn dismiss(&mut self) {
        self.squares.retain(|s| s.cell[0] != ASKED);
    }

    /// Begin another flight. Everybody has forgotten the last one.
    pub fn restart(&mut self) {
        for c in self.squares.iter_mut().map(|s| &mut s.cast) {
            c.flocks.iter_mut().for_each(|f| f.ears.forget());
            c.herds.iter_mut().for_each(|h| h.ears.forget());
            c.folk.iter_mut().for_each(|p| p.ears.forget());
            c.hay.iter_mut().for_each(|h| h.blown = None);
        }
        self.street.drivers(&[],0.);
        self.street.passing(std::iter::empty());
        self.gusts.clear();
        self.listened = f64::MIN;
        self.happened.clear();
        self.sky.iter_mut().for_each(Sky::restart);
    }

    /// Have everyone round here ready at once, behind a loading screen. In flight they come a few at a time.
    pub fn people_round(&mut self, at: V3) {
        self.forget();
        self.look_round(at);
        while let Some(cell) = self.wanted.pop() {
            self.people(cell);
        }
    }

    /// Move on to `time`, seconds into the flight, with the jet where it is then. Once for each tick.
    pub fn step(&mut self, jet: &JetFrame, time: f64) {
        self.time = time;
        self.happened.clear();
        self.settle(jet.pos);
        if let Some(sky) = &mut self.sky {
            sky.step(jet, time, self.land.as_ref());
        }
        self.jet = jet.pos;
        self.street.jet = (jet.alive && !jet.on_ground && jet.vel.length_sq()>55.*55.).then_some(jet.pos);
        let noise = (time - self.listened >= EVERY - 1e-6 && jet.alive).then(|| Noise::of(jet, time));
        if noise.is_some() {
            self.listened = time;
            while self.gusts.front().is_some_and(|g| time - g.time > GUST_LASTS) || self.gusts.len() == GUSTS {
                self.gusts.pop_front();
            }
            self.gusts.extend(Gust::under(time, jet.pos, jet.vel, self.land.as_ref()));
        }
        let near = |at: V3| (at - jet.pos).length_sq() < EARSHOT * EARSHOT;
        let listen = |ears: &mut Ears, at: V3| {
            if let Some(noise) = noise.as_ref().filter(|_| near(at)) {
                ears.listen(noise, at);
            }
            ears.hear(time)
        };
        for Square { who, cast, .. } in &mut self.squares {
            let mut tell = |what, at, loud| self.happened.push(Happening { time, who: *who, what, at, loud });
            if let Some(hay) = cast.hay.as_mut().filter(|_| jet.alive)
                && hay.feel(time, jet.pos, jet.vel)
            {
                tell(What::HayBlown, hay.at, 1.0);
            }
            for flock in &mut cast.flocks {
                // Working out where they are takes longest, so only when it is needed.
                let at = if noise.is_some() { flock.centre(time) } else { V3::ZERO };
                if let Some(s) = listen(&mut flock.ears, at) {
                    tell(What::BirdsScattered(flock.shape), flock.centre(time), s.loud);
                }
            }
            for herd in &mut cast.herds {
                if let Some(s) = listen(&mut herd.ears, herd.at) {
                    herd.bolt(&s, self.land.as_ref());
                    tell(What::Startled(herd.shape), herd.at, s.loud);
                }
            }
            for person in cast.folk.iter_mut().filter(|p| p.temper != Temper::Marshals) {
                if let Some(s) = listen(&mut person.ears, person.at) {
                    let what = match person.temper {
                        Temper::Waves => What::Waved,
                        Temper::ShakesFist => What::Annoyed,
                        Temper::Films => What::Filmed,
                        _ => What::CoveredEars,
                    };
                    tell(what, person.at, s.loud);
                }
            }
        }
    }

    /// Somebody drives about among them, who is here, or something stands on the road. Those who come up to it brake. How near somebody is who
    /// hoots, metres.
    pub fn give_way(&mut self, to: &[V3], dt: f64) -> Option<f64> {
        self.give_way_siren(to, &[], dt)
    }

    /// The same, with emergency sirens that make traffic pull over to the right shoulder and stop further ahead (180 m).
    pub fn give_way_siren(&mut self, to: &[V3], sirens: &[V3], dt: f64) -> Option<f64> {
        let time = self.time;
        self.street.drivers(to,dt);
        let mut street = std::mem::take(&mut self.street);
        street.passing(self.traffic_near(to,110.));
        self.street = street;
        let mut traffic = Vec::new();
        for r in self.squares.iter().flat_map(|s| &s.cast.roads) { r.approaches(time,&mut traffic); }
        let held: Vec<Held> = self.squares.iter().flat_map(|s| &s.cast.roads).flat_map(|r| r.held(time)).collect();
        self.squares.iter_mut().flat_map(|s| &mut s.cast.roads).filter_map(|r| r.yield_to(to, sirens, &held, &traffic, time, dt)).min_by(f64::total_cmp)
    }

    /// What happened in the last step.
    pub fn happenings(&self) -> &[Happening] {
        &self.happened
    }

    /// People the squares round about, no more than one at a time and the nearest first.
    fn settle(&mut self, eye: V3) {
        match self.looked_from {
            None => self.people_round(eye),
            Some(p) if (p - eye).flat().length() > 250.0 => self.look_round(eye),
            Some(_) => {}
        }
        if let Some(cell) = self.wanted.pop() {
            self.people(cell);
        }
    }

    fn look_round(&mut self, eye: V3) {
        self.looked_from = Some(eye);
        self.squares.retain(|s| s.cell[0] == ASKED || away(eye, s.cell) < FAR);
        self.wanted.clear();
        let reach = (NEAR / SQUARE).ceil() as i32 + 1;
        let here = [eye.x, eye.z].map(|v| (v / SQUARE).floor() as i32);
        for (i, j) in (-reach..=reach).flat_map(|j| (-reach..=reach).map(move |i| (i, j))) {
            let cell = [here[0] + i, here[1] + j];
            if away(eye, cell) < NEAR && !self.squares.iter().any(|s| s.cell == cell) {
                self.wanted.push(cell);
            }
        }
        self.wanted.sort_by(|a, b| away(eye, *b).total_cmp(&away(eye, *a)));
    }

    fn people(&mut self, cell: Cell) {
        let land = self.land.as_ref();
        let own = hash(cell[0], cell[1], self.seed);
        let mut cast = Cast::default();
        let corner = cell.map(|c| c as f64 * SQUARE);
        match &self.roads {
            Some(roads) => trips::trips_from(roads, &self.street.kerb, corner, SQUARE, own, land, &mut cast.roads),
            None => {
                for k in 0..BLOCK * BLOCK {
                    lanes_of([cell[0] * BLOCK + k % BLOCK, cell[1] * BLOCK + k / BLOCK], self.seed, land, &mut cast.roads);
                }
            }
        }
        // Somewhere in the square, the same each time.
        let spot = |k: i32| place([0, 1].map(|a| (cell[a] as f64 + pick(own, k, 1 + a as i32)) * BLOCK as f64));
        for k in 0..6 {
            let spot = spot(k);
            let cover = land.cover(spot[0], spot[1]);
            let own = hash(k, 3, own);
            let open = cover.forest < 0.3 && cover.water < 0.5;
            match pick(own, 0, 3) {
                p if k < 2 && p < 0.10 && open => cast.flocks.push(birds::cranes(spot, own, land)),
                p if k < 2 && p < 0.55 && open => cast.flocks.push(birds::geese(spot, own, land)),
                p if k == 2 && p < 0.55 && cover.field > 0.7 && open => cast.flocks.push(birds::feeding(spot, 120 + (160.0 * pick(own, 0, 4)) as i32, own, land)),
                p if k > 2 && p < 0.35 && cover.field > 0.6 => cast.flocks.push(birds::crows(spot, own, land)),
                p if k == 5 && p > 0.6 => cast.flocks.push(birds::eagle(spot, own, land)),
                _ => {}
            }
        }
        for k in 10..18 {
            cast.herds.extend(herds::at_spot(spot(k), hash(k, 4, own), land));
        }
        for k in 50..62 {
            water::at_spot(spot(k), hash(k, 5, own), land, &mut cast.roads);
        }
        // At most two at the plough, and somebody at the edge of the field.
        let mut ploughs = 0;
        for k in 30..42 {
            let field = [0, 1].map(|a| cell[a] * BLOCK + (pick(own, k, 1 + a as i32) * BLOCK as f64) as i32);
            let mine = hash(k, 6, own);
            if ploughs < 2 && let Some(road) = ploughing(field, mine, land) {
                ploughs += 1;
                cast.plough(road, mine, land);
            }
        }
        let inside = |h: &&Home| (0..2).all(|k| (corner[k]..corner[k] + SQUARE).contains(&[h.at.x, h.at.z][k]));
        for (k, home) in self.homes.iter().filter(inside).enumerate() {
            cast.live_at(home, hash(k as i32, 7, own), land);
        }
        cast.flocks.retain(|f| !self.clear.iter().any(|(at, reach)| f.visits(*at, *reach)));
        self.squares.push(Square { cell, who: None, cast });
    }

    /// Everything in view at `time`, which may be up to a tick from the last step.
    pub fn picture(&mut self, sight: &Sight, time: f64) -> &Picture {
        let land = self.land.as_ref();
        self.picture.bodies.clear();
        self.picture.traffic_motion.clear();
        self.picture.reflected.clear();
        self.picture.puffs.clear();
        self.picture.wakes.clear();
        self.trails.clear();
        let now = Moment { time, sight, land, lamps: self.lamps };
        if let Some(sky) = &self.sky {
            sky.show(&now, &mut self.picture);
        }
        if let Some(roads) = &self.roads && !self.roads_closed {
            self.street.show(&now,roads,self.seed,&mut self.picture);
        }
        let mut number = 0;
        for cast in self.squares.iter().map(|s| &s.cast) {
            for road in &cast.roads {
                if !self.roads_closed {
                    let first = self.picture.bodies.len();
                    road.show(number, &now, &mut self.picture, &mut self.trails);
                    for i in (first..self.picture.bodies.len()).rev() {
                        if self.street.hidden(&now,&self.picture.bodies[i]) {
                            self.picture.bodies.remove(i);
                        }
                    }
                }
                number += 1;
            }
            cast.flocks.iter().for_each(|f| f.show(&now, &mut self.picture));
            cast.herds.iter().for_each(|h| h.show(&now, &mut self.picture));
            cast.folk.iter().for_each(|p| p.show(&now, self.jet, &mut self.picture));
            for f in cast.fixtures.iter().filter(|f| sight.shows(f.body.at, 2.5)) {
                let mut body = f.body;
                if f.flaps {
                    // Harder for a while where a jet has gone over.
                    let gust = self.gusts.iter().map(|g| g.strength * (1.0 - (g.at - body.at).flat().length() / 60.0).max(0.0) * (1.0 - (time - g.time) / GUST_LASTS)).fold(0.0, f64::max);
                    let breeze = (self.wind.length() * 0.12).min(0.9);
                    body.pose = [((time * 5.0) % guns_core::math::TAU) as f32, (breeze + 1.2 * gust) as f32, 0.0, 0.0];
                }
                self.picture.add(body);
            }
            for (k, s) in cast.smokes.iter().enumerate() {
                let away = (s.at - sight.eye).length();
                if away < SMOKE_SIGHT && self.trails.len() < self.trails.capacity() && sight.holds(s.at + self.wind * 8.0 + V3::UP * 8.0, 60.0) {
                    self.trails.push(Trail { road: SMOKE, vehicle: number + k as u32, away });
                }
            }
            number += cast.smokes.len() as u32;
        }
        // The nearest have first call on the room there is, and are drawn last.
        self.trails.sort_unstable_by(|a, b| a.away.total_cmp(&b.away));
        let blowing = self.squares.iter().filter(|s| s.cast.hay.is_some_and(|h| h.blown.is_some())).count();
        let mut room = PUFFS - 6 * self.gusts.len() - hay::COST * blowing;
        let fit = self.trails.iter().take_while(|t| {
            let cost = if t.road == SMOKE { smoke::COST } else { dust::cost(t.away) };
            let fits = cost <= room;
            room = room.saturating_sub(cost);
            fits
        });
        let fit = fit.count();
        for t in self.trails[..fit].iter().rev() {
            if t.road == SMOKE {
                if let Some(s) = nth_smoke(&self.squares, t.vehicle) {
                    s.raise(time, self.wind, sight, &mut self.picture.puffs);
                }
            } else if let Some(road) = nth_road(&self.squares, t.road) {
                dust::raise(&road.plume(t.vehicle, time), sight, self.wind, land, &self.ageing, &mut self.picture.puffs);
            }
        }
        for hay in self.squares.iter().filter_map(|s| s.cast.hay.as_ref()) {
            hay.raise(time, self.wind, land, sight, &mut self.picture.puffs);
        }
        // Thin, slow woodsmoke from about a third of nearby residential flues on cold days.
        if self.street.winter
            && let (Some(towns), Some(roads)) = (self.street.towns(), self.roads.as_deref())
        {
            let eye = sight.eye;
            let mut flues = [(f64::MAX, V3::ZERO, 0u32); 8];
            let mut count = 0usize;
            for &(tip, choice) in self.flues.round(eye, towns, roads, land) {
                let d2 = (tip - eye).length_sq();
                if d2 < Flues::SEEN * Flues::SEEN && sight.holds(tip + V3::UP * 3.0, 12.0) {
                    if count < flues.len() {
                        flues[count] = (d2, tip, choice);
                        count += 1;
                    } else if let Some(slot) = flues.iter_mut().max_by(|a, b| a.0.total_cmp(&b.0))
                        && d2 < slot.0
                    {
                        *slot = (d2, tip, choice);
                    }
                }
            }
            for &(_, tip, choice) in &flues[..count] {
                Smoke::flue(tip, choice).raise_flue(time, self.wind, sight, &mut self.picture.puffs);
            }
        }
        // Trees and grass bend for a few seconds, and need to know only every third of a second of it.
        self.picture.wash.clear();
        self.picture.wash.extend(self.gusts.iter().rev().step_by(9).filter(|g| time - g.time < 4.0).take(WASH).map(|g| (g.at, (time - g.time) as f32, g.strength as f32)));
        // The jet is always nearer to its own wash than anything else is.
        self.gusts.iter().for_each(|g| g.raise(time, self.wind, sight, &mut self.picture.puffs));
        &self.picture
    }

    /// Jets going about on the ground, for the frame's other aircraft.
    pub fn taxiing(&self, time: f64) -> impl Iterator<Item = JetFrame> {
        self.squares.iter().flat_map(|s| &s.cast.taxiing).flat_map(|r| r.vehicles.iter().map(move |v| (r, v))).enumerate().map(move |(k, (r, v))| {
            let spot = r.route.at_time(time + v.ahead);
            let mut jet = JetFrame { id: JetId(9_000 + k as u32), side: guns_core::Side::Friend, kind: JetKind::F22, livery: Livery::Raptor, on_ground: true, power: 0.2, ..Default::default() };
            (jet.pos, jet.vel, jet.tas) = (spot.at + V3::UP * WHEELS, spot.vel, spot.vel.length());
            jet.att = Quat::from_heading_pitch_bank(spot.vel.heading(), 0.0, 0.0);
            jet.surfaces.gear = 1.0;
            jet
        })
    }

    /// The latest one again.
    pub fn last_picture(&self) -> &Picture {
        &self.picture
    }

    /// Where the traffic is now, for whoever looks for a good place to stand.
    pub fn traffic(&self) -> impl Iterator<Item = (Shape, V3, V3)> {
        self.traffic_in(0.0)
    }
    /// Where it will be in so many seconds, if nobody gets in its way.
    pub fn traffic_in(&self, seconds: f64) -> impl Iterator<Item = (Shape, V3, V3)> {
        self.traffic_on(seconds, |_| true)
    }

    /// Traffic within horizontal reach of any driver. Each route ball encloses
    /// every segment, so reject entire roads before interpolating their vehicles.
    /// Keep the original road order even when both drivers share a street.
    pub fn traffic_near<'a>(&'a self, drivers: &'a [V3], radius: f64) -> impl Iterator<Item = (Shape, V3, V3)> + 'a {
        let close = move |at: V3, reach: f64| drivers.iter().any(|p| {
            let (dx,dz) = (at.x-p.x,at.z-p.z);
            dx*dx + dz*dz <= reach*reach
        });
        self.traffic_on(0.,move |r| close(r.route.centre,r.route.reach+radius))
            .filter(move |(_,at,_)| close(*at,radius))
    }

    fn traffic_on<'a>(&'a self, seconds: f64, include: impl Fn(&Road) -> bool + 'a)
        -> impl Iterator<Item = (Shape, V3, V3)> + 'a {
        self.squares.iter().flat_map(|s| &s.cast.roads).filter(move |r| include(r)).flat_map(move |r| {
            r.vehicles.iter().map(move |v| {
                let spot = r.route.at_time(self.time + v.ahead + seconds);
                (v.shape, spot.at, spot.vel * v.pace)
            })
        })
    }

    /// And the animals: the kind, how many, and where.
    pub fn herds(&self) -> impl Iterator<Item = (Shape, i32, V3)> {
        self.squares.iter().flat_map(|s| &s.cast.herds).map(|h| (h.shape, h.count, h.at))
    }

    pub fn folk(&self) -> impl Iterator<Item = (Temper, V3)> {
        self.squares.iter().flat_map(|s| &s.cast.folk).map(|p| (p.temper, p.at))
    }

    /// And the flocks: the kind, how many, where and how they fly.
    pub fn flocks(&self) -> impl Iterator<Item = (Shape, i32, V3, V3)> {
        self.squares.iter().flat_map(|s| &s.cast.flocks).map(|f| {
            let (at, vel) = f.path.at(self.time + f.ahead);
            (f.shape, f.count, at, vel)
        })
    }
}

fn nth_road(squares: &[Square], mut n: u32) -> Option<&Road> {
    for s in squares {
        let (roads, smokes) = (s.cast.roads.len() as u32, s.cast.smokes.len() as u32);
        if n < roads {
            return s.cast.roads.get(n as usize);
        }
        n = n.checked_sub(roads + smokes)?;
    }
    None
}

/// Roads and fires are numbered together, those of each square one after the other.
fn nth_smoke(squares: &[Square], mut n: u32) -> Option<&Smoke> {
    for s in squares {
        let (roads, smokes) = (s.cast.roads.len() as u32, s.cast.smokes.len() as u32);
        if n < roads + smokes {
            return s.cast.smokes.get(n.checked_sub(roads)? as usize);
        }
        n -= roads + smokes;
    }
    None
}

/// Metres to the nearest part of a square, on the level.
fn away(eye: V3, cell: Cell) -> f64 {
    let gap = |v: f64, n: i32| (n as f64 * SQUARE - v).max(v - (n + 1) as f64 * SQUARE).max(0.0);
    let (x, z) = (gap(eye.x, cell[0]), gap(eye.z, cell[1]));
    (x * x + z * z).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;
    use guns_core::{Quat, v3};

    fn jet(time: f64) -> JetFrame {
        let vel = v3(160.0, 0.0, 160.0);
        JetFrame { pos: v3(0.0, 60.0, 0.0) + vel * time, vel, tas: vel.length(), power: 1.0, ..Default::default() }
    }

    fn look(time: f64) -> Sight {
        Sight::new(jet(time).pos + v3(0.0, 5.0, 0.0), Quat::from_heading_pitch_bank(0.78, -0.1, 0.0), 1.05, 1.6)
    }

    /// Two flights along the same path find the same world, whatever pictures were taken on the way.
    #[test]
    fn the_same_flight_meets_the_same_life() {
        let fly = |pictures: bool| {
            let mut life = Life::new(7, Arc::new(Prairie), v3(3.0, 0.0, 1.0));
            let mut happened = Vec::new();
            for k in 0..120 * 30 {
                let time = k as f64 / 120.0;
                life.step(&jet(time), time);
                happened.extend_from_slice(life.happenings());
                if pictures && k % 2 == 0 {
                    life.picture(&look(time), time);
                }
            }
            let p = life.picture(&look(30.0), 30.0);
            (happened, p.bodies.iter().map(|b| b.at).collect::<Vec<_>>(), p.puffs.iter().map(|p| p.at).collect::<Vec<_>>())
        };
        let (a, b) = (fly(true), fly(false));
        assert!(!a.0.is_empty() && a.1.len() > 10 && a.2.len() > 100, "{} {} {}", a.0.len(), a.1.len(), a.2.len());
        assert!(a == b);
    }

    #[test]
    fn nearby_traffic_matches_a_full_scan_for_both_drivers() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap();
        let mut life = Life::new(7,Arc::new(Prairie),V3::ZERO);
        life.use_roads(Arc::new(Roads::read(&bytes).unwrap()));
        life.people_round(v3(-38_527.,36.,-10_311.));
        for time in [0.,19.,80.,271.] {
            life.time = time;
            let all: Vec<_> = life.traffic().collect();
            let first = all[0].1;
            let second = all.iter().find(|(_,p,_)| (p.x-first.x).abs()>500.).unwrap().1;
            for drivers in [vec![first],vec![first,first],vec![first,second+V3::UP*500.]] {
                let expected: Vec<_> = all.iter().copied().filter(|(_,p,_)|
                    drivers.iter().any(|d| { let [e,n] = [p.x-d.x,p.z-d.z]; (e*e + n*n).sqrt() <= 128. })).collect();
                assert!(!expected.is_empty() && expected.len()<all.len());
                assert_eq!(life.traffic_near(&drivers,128.).collect::<Vec<_>>(),expected);
            }
        }
    }

    /// Real roads: everyone keeps to the road, on the right of it, and nobody leaps.
    #[test]
    fn traffic_keeps_to_real_roads() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap();
        let roads = Arc::new(Roads::read(&bytes).unwrap());
        let mut life = Life::new(4, Arc::new(Prairie), V3::ZERO);
        life.use_roads(roads.clone());
        // Farms round Palmer.
        let at = v3(2_000.0, 500.0, 32_000.0);
        let start = std::time::Instant::now();
        life.people_round(at);
        println!("peopled in {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
        let still = JetFrame { pos: at, alive: false, ..Default::default() };
        life.step(&still, 50.0);
        // Not those at the plough.
        let on_roads = |life: &Life, time: f64| -> Vec<(V3, V3)> {
            let all = life.squares.iter().flat_map(|s| &s.cast.roads).filter(|r| r.route.through);
            all.flat_map(|r| r.vehicles.iter().map(move |v| r.route.at_time(time + v.ahead))).map(|s| (s.at, s.vel)).collect()
        };
        let (before, after) = (on_roads(&life, 50.0), on_roads(&life, 50.0 + 1.0 / 60.0));
        let begun = std::time::Instant::now();
        for k in 0..200 {
            life.picture(&Sight::new(at + V3::UP * 60.0, Quat::from_heading_pitch_bank(k as f64 * 0.03, -0.1, 0.0), 1.05, 1.6), 50.0 + k as f64 / 60.0);
        }
        println!("a picture takes {:.3} ms", begun.elapsed().as_secs_f64() * 5.0);
        println!("{} on the road, {} of them on dust", before.len(), life.squares.iter().flat_map(|s| &s.cast.roads).filter(|r| r.route.dusty()).count());
        assert!(before.len() > 60);
        let (mut leaps, mut lost, mut right) = (0, 0, 0);
        for ((a, vel), (b, _)) in before.iter().zip(&after) {
            leaps += ((*b - *a).length() > 0.7) as usize;
            let near = roads.near([a.x, a.z], 12.0);
            lost += near.is_empty() as usize;
            let way = vel.unit();
            // The nearest road's middle ought to be to the left.
            right += near.iter().any(|w| {
                let (mut best, mut side) = (f64::MAX, 0.0);
                for pair in roads.line(*w).windows(2) {
                    let [p, q] = [pair[0], pair[1]].map(|p| v3(p[0] as f64, 0.0, p[1] as f64));
                    let t = ((*a - p).flat().dot(q - p) / (q - p).length_sq().max(1e-9)).clamp(0.0, 1.0);
                    let off = (p + (q - p) * t - *a).flat();
                    if off.length() < best {
                        (best, side) = (off.length(), off.dot(v3(way.z, 0.0, -way.x)));
                    }
                }
                side < 0.3
            }) as usize;
        }
        println!("{leaps} leaps, {lost} off the road, {right} on the right");
        // One may go round to the start of its trip in that moment.
        assert!(leaps <= 2 && lost * 50 < before.len() && right * 10 > before.len() * 9);
        assert!((0..40).any(|k| {
            life.people_round(v3(-40_000.0 + 1_500.0 * k as f64, 100.0, 10_000.0));
            life.squares.iter().any(|s| s.cast.roads.iter().any(|r| r.train.is_some()))
        }), "no train anywhere");
    }

    /// Somebody stops in a street in the middle of Anchorage. Those who come up to him stop behind one another, and somebody
    /// hoots. Nobody runs into him or through anybody who stands, and when he has gone they all go on.
    #[test]
    fn traffic_waits_and_hoots_and_goes_on() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap();
        let mut life = Life::new(1, Arc::new(Prairie), V3::ZERO);
        life.use_roads(Arc::new(Roads::read(&bytes).unwrap()));
        let at = v3(-39_600.0, 0.0, -10_000.0);
        life.people_round(at);
        let still = JetFrame { pos: at, alive: false, ..Default::default() };
        life.step(&still, 0.0);
        let near = life.traffic_in(12.0).filter(|(_, p, v)| (*p - at).length() < 250.0 && v.length() > 6.0);
        let (_, here, _) = near.min_by(|a, b| (a.1 - at).length().total_cmp(&(b.1 - at).length())).unwrap();
        let away = here + V3::UP * 5_000.0 + v3(9_000.0, 0.0, 0.0);
        let (mut hoots, mut most, mut nearest, mut through) = (0, 0, f64::MAX, 0);
        let mut worst = 0.0f64;
        for k in 0..120 * 80 {
            let time = f64::from(k) / 120.0;
            life.step(&still, time);
            let begun = std::time::Instant::now();
            let heard = life.give_way(&[if time < 50.0 { here } else { away }], 1.0 / 120.0);
            worst += begun.elapsed().as_secs_f64();
            hoots += i32::from(heard.is_some());
            if k % 12 == 0 && time < 50.0 {
                let held: Vec<Held> = life.squares.iter().flat_map(|s| &s.cast.roads).flat_map(|r| r.held(time)).filter(|h| h.stood > 0.5).collect();
                most = most.max(held.len());
                for h in &held {
                    nearest = h.body.iter().map(|p| (*p - here).flat().length()).fold(nearest, f64::min);
                    let others = life.squares.iter().flat_map(|s| &s.cast.roads).filter(|r| r.train.is_none()).flat_map(|r| r.vehicles.iter().map(move |v| (v.seed, r.route.at_time(time + v.ahead).at)));
                    through += others.filter(|(seed, p)| *seed != h.seed && h.body[1..3].iter().any(|b| (*b - *p).flat().length() < 1.2)).count();
                }
            }
        }
        let slow = life.squares.iter().flat_map(|s| &s.cast.roads).flat_map(|r| &r.vehicles).filter(|v| v.pace < 0.95).count();
        println!("{most} stood at once, {hoots} ticks of hooting, the nearest {nearest:.1} m from his middle, {through} looks at somebody inside another, {slow} still slow after; {:.1} us a tick", worst / 9_600.0 * 1e6);
        assert!(most >= 1 && hoots > 20 && nearest > 2.6 && slow == 0 && through == 0);
    }

    #[test]
    fn no_bird_goes_near_the_runway() {
        let mut life = Life::new(5, Arc::new(Prairie), V3::ZERO);
        life.step(&jet(0.0), 0.0);
        assert!(life.flocks().any(|f| f.2.flat().length() < 3_500.0));
        life.keep_birds_from([-4_000.0, 0.0], [4_000.0, 0.0], 2_000.0);
        for k in 0..60 {
            life.step(&jet(0.0), k as f64 * 9.0);
            for (_, _, at, _) in life.flocks() {
                let to_line = v3((at.x.abs() - 4_000.0).max(0.0), 0.0, at.z).length();
                assert!(to_line > 2_000.0, "{at:?}");
            }
        }
        assert!(life.flocks().count() > 3);
    }

    #[test]
    fn a_picture_needs_no_more_memory() {
        let mut life = Life::new(3, Arc::new(Prairie), v3(3.0, 0.0, 1.0));
        life.step(&jet(0.0), 0.0);
        let room = |l: &Life| (l.picture.bodies.capacity(), l.picture.puffs.capacity(), l.trails.capacity());
        let before = room(&life);
        for k in 0..200 {
            life.picture(&look(k as f64 * 0.1), k as f64 * 0.1);
        }
        assert_eq!(before, room(&life));
    }

    #[test]
    fn yard_props_and_cold_day_flue_smoke_stay_clear_and_seasonal() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let world = read("world/alaska.gwp");
        let pack = guns_world::Pack::open(&world).unwrap();
        let ground = guns_world::Ground::read(&pack).unwrap();
        let roads = Arc::new(Roads::read(&read("world/alaska.gwr")).unwrap());
        let towns = Arc::new(guns_world::towns::Towns::read(&read("world/alaska.gwt")).unwrap());

        let (mut houses, mut bare, mut with_props, mut total_items) = (0usize, 0usize, 0usize, 0usize);
        for b in towns.near([-37_900.0, -8_850.0], 600.0) {
            if !crate::streets::furnished_house(b) {
                continue;
            }
            houses += 1;
            let items = crate::streets::house_yard_items(b, |x, z| ground.height(x, z), &roads, &towns);
            let again = crate::streets::house_yard_items(b, |x, z| ground.height(x, z), &roads, &towns);
            assert_eq!(items.len(), again.len());
            if items.is_empty() {
                bare += 1;
            } else {
                with_props += 1;
            }
            for it in &items {
                total_items += 1;
                // Never in a road carriageway.
                for w in roads.near(it.at, 12.0) {
                    let way = &roads.ways[w];
                    assert!(way.tunnel || roads.away(w, it.at) > way.width * 0.5, "yard item {:?} in road", it.prop);
                }
                // Never inside another building.
                assert!(towns.over(it.at, 0.05).all(|other| std::ptr::eq(other, b)));
            }
        }
        println!("yard check: {houses} houses ({bare} bare, {with_props} furnished, {total_items} items)");
        assert!(houses > 50 && bare > 5 && with_props > 30 && total_items > 60);

        let mut life = Life::new(7, Arc::new(Prairie), V3::ZERO);
        life.use_roads(roads.clone());
        life.use_towns(towns.clone());
        let flue_at = towns
            .near([-37_900.0, -8_850.0], 600.0)
            .find_map(|b| {
                let (top, _, choice) = crate::streets::house_flue(b, |_, _| 0.0, &roads)?;
                (choice >> 8).is_multiple_of(3).then_some(top)
            })
            .expect("smoking flue in Government Hill");
        let eye = v3(flue_at.x, 4.0, flue_at.z - 40.0);
        let sight = Sight::new(eye, Quat::from_heading_pitch_bank(0.0, 0.08, 0.0), 1.05, 1.6);
        life.street_weather(true, false, false);
        let winter_puffs = life.picture(&sight, 15.0).puffs.len();
        life.street_weather(false, false, false);
        let summer_puffs = life.picture(&sight, 15.0).puffs.len();
        println!("flue smoke: winter={winter_puffs} puffs, summer={summer_puffs} puffs");
        assert!(winter_puffs >= 6 && summer_puffs == 0);

        // Whoever drives about sees the same chimneys as somebody who has just come, and two far apart do not disturb each other.
        let mut held = Flues::default();
        let (mut fresh, mut kept) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
        let seen = |list: &[(V3, u32)], eye: V3| list.iter().filter(|f| (f.0 - eye).flat().length() < Flues::SEEN).map(|f| f.1).collect::<Vec<_>>();
        for n in 0..400 {
            for eye in [v3(-37_900.0 + 2.0 * n as f64, 4.0, -8_850.0), v3(-39_000.0, 4.0, -12_000.0 - 2.0 * n as f64)] {
                let t = std::time::Instant::now();
                let mut now = seen(held.round(eye, &towns, &roads, &Prairie), eye);
                kept += t.elapsed();
                let t = std::time::Instant::now();
                let mut anew = seen(Flues::default().round(eye, &towns, &roads, &Prairie), eye);
                fresh += t.elapsed();
                now.sort_unstable();
                anew.sort_unstable();
                assert_eq!(now, anew, "step {n}");
            }
        }
        println!("chimneys: {:.1} us a picture looked up each time, {:.2} us remembered", fresh.as_secs_f64() * 1e6 / 800.0, kept.as_secs_f64() * 1e6 / 800.0);
        assert!(kept * 4 < fresh);
    }
}
