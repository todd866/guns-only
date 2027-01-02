//! One flight in the helicopter: the aircraft, whoever is flying it, its winch, the ship if there is one,
//! and the job. The same shape as [`crate::flight::Flight`]: give it what the player wants, then ask for a
//! picture.

use crate::land::Land;
use guns_core::frame::{PilotFrame, Rotors, SortieFrame, Surfaces};
use guns_core::math::{lerp, smoothstep};
use guns_core::units::{KT, deg};
use guns_core::{DT, Event, EventKind, Frame, JetFrame, JetId, JetKind, Livery, V3, v3};
use guns_flight::helo::{air, data};
use guns_flight::helo::deck::{Afloat, CIRCLE, CIRCLE_RADIUS, Ship};
use guns_flight::helo::jobs::{Landing, Pickup, Stage};
use guns_flight::helo::winch::Winch;
use guns_flight::helo::{Below, Broken, Hands, Helo, STANDS, Slide, Spot, Start, Under};
use guns_flight::{Atmosphere, steady_wind};
use guns_render::land::Visitor;

/// What the player asks for this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// Sticks, on a controller or keys, and the winch: -1 up .. 1 down.
    Sticks(guns_flight::helo::Ask, f64),
    /// One thumb on the Siri Remote.
    Thumb(Slide),
}

impl Ask {
    /// Somebody is doing something.
    pub fn moves(&self) -> bool {
        match self {
            Ask::Sticks(a, _) => a.pitch != 0.0 || a.roll != 0.0 || a.climb != 0.0,
            Ask::Thumb(slide) => slide.x != 0.0 || slide.y != 0.0,
        }
    }
}

impl Default for Ask {
    fn default() -> Self {
        Ask::Sticks(Default::default(), 0.0)
    }
}

/// The open sea lies far outside the landscape, at height zero.
pub const SEA: V3 = v3(400_000.0, 0.0, 0.0);

/// What there is to do. Everything it needs to know is here, so a mission is one value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    Gunship,
    /// Nothing: fly.
    None,
    /// Put it down within this far of a place on the ground.
    Land { at: V3, within: f64 },
    /// Onto the ship's circle.
    Deck,
    /// Bring someone up from here. In the water they drift.
    Winch { at: V3, mass: f64, drift: V3 },
}

/// Where and how a flight begins, and what for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sortie {
    pub livery: Livery,
    /// East and north, and the height of the wheels above what is under them. 0 is standing there.
    pub from: (f64, f64),
    pub height: f64,
    pub heading: f64,
    pub speed: f64,
    /// Freight and passengers, kg.
    pub cargo: f64,
    pub ship: Option<Ship>,
    pub job: Job,
    /// Loose snow lies on the ground, and it is deep and light enough to hide everything.
    pub snow: bool,
    pub deep: bool,
    /// No wind.
    pub calm: bool,
}

/// A natural clearing among trees, 6 km from the runway: east and north.
pub const CLEARING: (f64, f64) = (34_958.0, 32_378.0);

impl Sortie {
    /// Across the lane from the two parked fighters, in the sight of whoever begins at the cars and out of their way. Its nose, in
    /// degrees, points between the fighters and the cars.
    pub const APRON: (f64,f64) = (-35_256.0,-6_462.0);
    pub const APRON_HEADING: f64 = 20.0;
    pub fn gunship(from: (f64, f64), heading: f64, height: f64) -> Self {
        Self {
            from, heading: deg(heading), height, cargo: 573.0, job: Job::Gunship, calm: true,
            speed: if height > 0.0 { 51.4 } else { 0.0 }, snow: true, ..Self::home()
        }
    }

    /// Beside the home runway with the rotor turning.
    pub fn home() -> Sortie {
        Sortie { livery: Livery::Army, from: (32_860.0, 30_300.0), height: 0.0, heading: deg(20.0), speed: 0.0, cargo: 400.0, ship: None, job: Job::None, snow: false, deep: false, calm: false }
    }
    /// Half a mile short of the clearing.
    pub fn clearing() -> Sortie {
        let to = v3(CLEARING.0, 0.0, CLEARING.1);
        let from = to - V3::from_heading(deg(35.0), 0.0) * 850.0;
        Sortie { from: (from.x, from.z), height: 55.0, heading: deg(35.0), speed: 28.0, job: Job::Land { at: to, within: 9.0 }, ..Sortie::home() }
    }
    /// Astern of the ship, on the way in. `sea` 0..1 is how much it moves.
    pub fn deck(sea: f64) -> Sortie {
        let ship = Ship { from: SEA, heading: deg(75.0), speed: 6.0, sea };
        let from = ship.at(0.0).place(v3(-60.0, 0.0, -700.0));
        Sortie { livery: Livery::Navy, from: (from.x, from.z), height: 45.0, heading: deg(80.0), speed: 30.0, cargo: 300.0, ship: Some(ship), job: Job::Deck, snow: false, deep: false, calm: false }
    }
    /// Someone in the water, a little way from the ship.
    pub fn winch() -> Sortie {
        let at = SEA + v3(-420.0, 0.0, 260.0);
        let from = at - V3::from_heading(deg(75.0), 0.0) * 600.0;
        Sortie { from: (from.x, from.z), job: Job::Winch { at, mass: 88.0, drift: v3(0.25, 0.0, 0.1) }, ..Sortie::deck(0.6) }
    }
}

impl Sortie {
    /// Who waits on the ground, and where trees must not stand: hand it to `renderer.land.receive` with the
    /// cut that begins the flight. Lone trees are only in the picture, so this keeps them away from the rotor.
    pub fn visitors(&self) -> Vec<Visitor> {
        let Job::Land { at, within } = self.job else { return Vec::new() };
        let ahead = V3::from_heading(self.heading, 0.0);
        let marshal = at + ahead * 19.0;
        vec![
            Visitor { name: "", at: [at.x, at.z], heading: 0.0, room: within + 20.0 },
            Visitor { name: "spotter", at: [marshal.x, marshal.z], heading: self.heading + core::f64::consts::PI, room: 4.0 },
        ]
    }
}

pub struct HeloFlight {
    pub helo: Helo,
    pub winch: Winch,
    pub spot: Spot,
    hands: Hands,
    sortie: Sortie,
    pub landing: Option<Landing>,
    pub pickup: Option<Pickup>,
    /// Cabin doors, left and right, 0..1.
    doors: [f64; 2],
    /// Snow in the air round it, and how much is left to blow up here, 0..1.
    pub snow: f64,
    loose: f64,
    /// How far its front is ahead of the mast along the way it flies, metres, and which way that is.
    front: f64,
    way: V3,
    tick: u64,
    /// Seconds since it was broken.
    pub crashed: Option<f64>,
    /// What somebody else does with the winch: -1 up .. 1 down. Then the pilot does nothing with it.
    pub winchman: Option<f64>,
    /// The rough air of the flight, if it has any, and where it was begun: the gusts are carried past from there.
    rough: Option<(air::Rough, V3)>,
    /// A lesson's own wind: how hard it blows, m/s, the way the day's wind goes. None is the day's own.
    light: Option<f64>,
    events: Vec<Event>,
}

/// The ground, or the sea, and the ship on it.
struct Beneath<'a> {
    land: &'a dyn Land,
    ship: Option<Afloat>,
}

impl Below for Beneath<'_> {
    fn under(&self, at: V3) -> Under {
        if let Some(ship) = &self.ship {
            // A ship is always at sea.
            return ship.under(at);
        }
        // A level roof is under what is above it, as a deck is.
        if let Some(roof) = self.land.deck(at) {
            return Under::level(roof);
        }
        let height = self.land.height(at.x, at.z);
        // The slope that a wheel stands on.
        let d = 1.5;
        let (e, n) = (self.land.height(at.x + d, at.z) - height, self.land.height(at.x, at.z + d) - height);
        // Only asked for near the surface, where it makes a difference.
        if at.y < height + 3.0 && self.land.wet(at.x, at.z) {
            return Under { wet: true, ..Under::level(height) };
        }
        Under { normal: v3(-e / d, 1.0, -n / d).unit(), ..Under::level(height) }
    }
}

/// Where the front of its own snow is, metres ahead of the mast: well behind the tail, and level with the cabin door.
const BEHIND: f64 = -16.0;
const AT_THE_DOOR: f64 = 0.0;

/// Height of the strop above the water round somebody who floats, metres.
pub const FLOATING: f64 = 1.2;
const PLAYER: JetId = JetId(1);
const SHIP: JetId = JetId(900);

impl HeloFlight {
    pub fn new(sortie: Sortie, land: &dyn Land) -> HeloFlight {
        let beneath = Beneath { land, ship: sortie.ship.map(|s| s.at(0.0)) };
        let from = v3(sortie.from.0, 0.0, sortie.from.1);
        let ground = beneath.under(from + V3::UP * 500.0).height;
        let pos = V3 { y: ground + STANDS + sortie.height, ..from };
        let parked = sortie.height <= 0.0;
        let start = Start { pos, vel: V3::from_heading(sortie.heading, 0.0) * sortie.speed, heading: sortie.heading, cargo: sortie.cargo, fuel: 0.85 * data::FUEL_KG, parked };
        let mut helo = if sortie.job == Job::Gunship {
            Helo::of(&data::GUNSHIP, Start { fuel: 900.0, ..start }, wind(&sortie)(pos), Atmosphere::Temperate)
        } else {
            Helo::new(start, wind(&sortie)(pos), Atmosphere::Temperate)
        };
        if parked {
            // Let it settle on its legs before anyone looks.
            for _ in 0..240 {
                helo.step(&Default::default(), wind(&sortie), &beneath, None);
            }
        }
        let landing = match sortie.job {
            Job::Land { within, .. } => Some(Landing::on(within)),
            Job::Deck => Some(Landing::on(CIRCLE_RADIUS)),
            _ => None,
        };
        let pickup = match sortie.job {
            Job::Winch { at, mass, .. } => Some(Pickup::of(V3 { y: beneath.under(at + V3::UP * 500.0).height + 0.2, ..at }, mass)),
            _ => None,
        };
        HeloFlight { winch: Winch::new(&helo), helo, spot: Spot::default(), hands: Hands::default(), sortie, landing, pickup, doors: [0.0; 2], snow: 0.0, loose: 1.0, front: BEHIND, way: V3::from_heading(sortie.heading, 0.0), tick: 0, crashed: None, winchman: None, rough: None, light: None, events: Vec::new() }
    }

    /// Rough air, as strong as the wind is here; or, for a lesson, as strong as a wind of so many knots.
    pub fn in_rough_air(&mut self, knots: Option<f64>) {
        self.rough = Some((air::Rough::new(7), v3(self.sortie.from.0, 0.0, self.sortie.from.1)));
        self.light = knots.map(|k| k * KT);
    }

    /// Where the cyclic and the pedals are trimmed to: fore and aft, across, and right pedal.
    pub fn trim(&self) -> [f64; 3] {
        self.hands.mark
    }

    /// What the stabilisation is adding to each control now, and whether it is at work: the same three.
    pub fn steadying(&self) -> ([f64; 3], bool) {
        (self.hands.added, self.hands.steadied())
    }

    /// The air the aircraft meets this tick: the day's wind, and the roughness in it if the flight has any. It is the same over
    /// the whole rotor for a day that is not rough, as it always was.
    fn blowing(&mut self, land: &dyn Land) -> impl Fn(V3) -> V3 + use<> {
        let (blows, from) = (wind(&self.sortie), self.helo.pos);
        let still = blows(from);
        let mean = self.light.map_or(still, |knots| still.flat().unit_or(V3::FORWARD) * knots);
        // Rougher behind anything taller than the rotor.
        let hub = self.helo.place(data::main::HUB);
        let along = mean.flat().unit_or(V3::FORWARD);
        let (t, above) = (self.time(), self.helo.height);
        let rough = self.rough.as_mut().map(|(rough, origin)| {
            rough.blowing(mean);
            rough.waked(|back| land.ceiling(hub.x - along.x * back, hub.z - along.z * back, 8.0) > hub.y);
            rough.walled(above, |dx, dz| land.ceiling(hub.x + dx, hub.z + dz, 4.0) > hub.y + 3.0);
            (mean, rough.clone(), *origin, t, above)
        });
        move |at| match &rough {
            Some((mean, rough, origin, t, above)) => *mean + rough.gust(at - *origin, *t, *above),
            None => still,
        }
    }

    /// The same, already hovering steadily when it is first seen.
    pub fn settled(sortie: Sortie, land: &dyn Land) -> HeloFlight {
        let mut out = HeloFlight::new(sortie, land);
        if sortie.height > 0.0 {
            let from = out.helo.pos;
            for _ in 0..12 * 120 {
                out.step(&Ask::default(), land);
            }
            out.helo.pos = from;
            (out.winch, out.tick) = (Winch::new(&out.helo), 0);
        }
        out
    }

    pub fn sortie(&self) -> &Sortie {
        &self.sortie
    }
    pub fn time(&self) -> f64 {
        self.tick as f64 * DT
    }
    fn beneath<'a>(&self, land: &'a dyn Land) -> Beneath<'a> {
        Beneath { land, ship: self.sortie.ship.map(|s| s.at(self.time())) }
    }

    /// The place the job is about, now.
    pub fn goal(&self, land: &dyn Land) -> Option<V3> {
        match self.sortie.job {
            Job::None | Job::Gunship => None,
            Job::Land { at, .. } => Some(V3 { y: land.height(at.x, at.z), ..at }),
            Job::Deck => Some(self.sortie.ship?.at(self.time()).place(CIRCLE)),
            Job::Winch { .. } => self.pickup.map(|p| p.at),
        }
    }
    pub fn stage(&self) -> Stage {
        self.landing.map(|l| l.stage).or(self.pickup.map(|p| p.stage)).unwrap_or_default()
    }

    /// What "standing still" should mean here: near a ship under way, keeping up with it.
    fn carry(&self) -> V3 {
        let Some(ship) = self.sortie.ship else { return V3::ZERO };
        if self.sortie.job != Job::Deck {
            return V3::ZERO;
        }
        let now = ship.at(self.time());
        if (now.place(CIRCLE) - self.helo.pos).flat().length() < 120.0 { now.vel.flat() } else { V3::ZERO }
    }

    pub fn step(&mut self, ask: &Ask, land: &dyn Land) {
        self.events.clear();
        self.tick += 1;
        let beneath = self.beneath(land);
        let carry = self.carry();
        let (sticks, run) = match ask {
            Ask::Sticks(ask, run) => {
                self.spot = Spot::default();
                (self.hands.sticks(&guns_flight::helo::Ask { carry, ..*ask }, &self.helo, &beneath), *run)
            }
            Ask::Thumb(slide) => {
                let sticks = self.spot.sticks(&Slide { carry, ..*slide }, &self.helo, &beneath);
                // The winchman sees when to bring it up again.
                let up = !self.spot.hook_down || self.pickup.is_some_and(|p| p.stage != Stage::Going);
                (sticks, if up { -1.0 } else { 1.0 })
            }
        };
        let run = self.winchman.unwrap_or(run);
        let wind = self.blowing(land);
        self.helo.step(&sticks, &wind, &beneath, self.winch.pull(&self.helo));
        self.winch.step(run, &self.helo, &wind, &beneath);
        if self.helo.touched.is_some_and(|t| t.sink > 0.25) {
            self.tell(EventKind::Touchdown);
        }
        // The walls of a building, a mast or a train are as hard for the blades as for the body.
        let hub = self.helo.place(data::main::HUB);
        if land.struck(hub - V3::UP * 0.3, data::main::RADIUS) || land.struck(self.helo.place(V3::UP * -1.2), 1.5) {
            self.helo.broken.get_or_insert(Broken::Rotor);
        }
        self.watch(land);
        // The right door is open for the winch, and both while it stands somewhere to load.
        let open = [self.helo.standing(), self.helo.standing() || !self.winch.stowed() || self.pickup.is_some_and(|p| p.stage == Stage::Going)];
        for (door, open) in self.doors.iter_mut().zip(open) {
            *door = guns_core::math::approach(*door, f64::from(u8::from(open)), DT / 1.6);
        }
        self.blow();
        match (&mut self.crashed, self.helo.broken) {
            (Some(t), _) => *t += DT,
            (None, Some(how)) => {
                self.crashed = Some(0.0);
                self.tell(if how == Broken::Water { EventKind::CrashedWater } else { EventKind::CrashedGround });
            }
            _ => {}
        }
    }

    /// Low down it sits in a cloud of its own making, which comes up in some seconds, thins as the loose snow is blown
    /// away, and begins again wherever it moves to.
    fn blow(&mut self) {
        if !self.sortie.snow {
            return;
        }
        let h = &self.helo;
        let low = 1.0 - smoothstep(h.height, 7.0, 27.0);
        let wanted = low * (h.rotor.inflow / 11.0).clamp(0.0, 1.0) * self.loose;
        self.snow = guns_core::math::approach(self.snow, wanted, if wanted > self.snow { if self.sortie.deep { 0.20 } else { 0.13 } } else { 0.10 } * DT);
        let moving = smoothstep(h.vel.flat().length(), 1.5, 8.0);
        self.loose = guns_core::math::approach(self.loose, if moving > 0.3 { 1.0 } else { 0.62 }, (0.010 * self.snow + 0.2 * moving) * DT);

        // It is made under the rotor and stays where it was made. Flown fast it is left behind the tail; as the
        // helicopter slows it comes forward past the door, and round one that stands still it closes in seconds.
        let flat = h.vel.flat();
        let knots = flat.length() / KT;
        let nose = V3::from_heading(h.att.heading_pitch_bank().0, 0.0);
        let way = if knots > 4.0 { flat.unit_or(nose) } else { nose };
        self.way = (self.way + (way - self.way) * guns_core::math::lag(DT, 0.6)).unit_or(nose);
        let to = if knots > 10.0 { lerp(AT_THE_DOOR, BEHIND, smoothstep(knots, 10.0, 22.0)) } else { lerp(self.round(), AT_THE_DOOR, smoothstep(knots, 4.0, 10.0)) };
        let quick = if to > self.front { 7.0 * self.snow.max(0.25).sqrt() } else { flat.length().max(3.0) };
        self.front = guns_core::math::approach(self.front, to, quick * DT);
    }

    /// How far out it reaches from its own middle, as the picture has it.
    fn round(&self) -> f64 {
        0.9 * (16.0 + 34.0 * self.snow)
    }
    /// How far the front of the blown snow is ahead of the mast, metres. The tail is ten behind and the pilot three ahead.
    pub fn front(&self) -> f64 {
        self.front
    }

    fn watch(&mut self, land: &dyn Land) {
        let was = self.stage();
        if let (Some(goal), Some(landing)) = (self.goal(land), self.landing.as_mut()) {
            landing.watch(&self.helo, goal);
        }
        if let (Job::Winch { drift, .. }, Some(pickup)) = (self.sortie.job, self.pickup.as_mut()) {
            pickup.watch(&mut self.winch, &mut self.helo, drift);
        }
        if was != Stage::Done && self.stage() == Stage::Done {
            self.tell(EventKind::Stopped);
        }
    }

    fn tell(&mut self, kind: EventKind) {
        self.events.push(Event { tick: self.tick, kind, jet: PLAYER, pos: self.helo.pos, vel: self.helo.vel, strength: 1.0 });
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        let elapsed = self.time();
        Frame {
            tick: self.tick,
            time: elapsed,
            time_scale: 1.0,
            player: self.aircraft(land),
            others: self.sortie.ship.map(|s| ship_frame(&s.at(elapsed))).into_iter().collect(),
            pilot: PilotFrame::default(),
            sortie: SortieFrame { elapsed, fuel: self.helo.fuel, ..Default::default() },
            events: self.events.clone(),
            ..Default::default()
        }
    }

    fn aircraft(&self, land: &dyn Land) -> JetFrame {
        let h = &self.helo;
        let beneath = self.beneath(land);
        let near = 1.0 - smoothstep(h.height, 4.0, 28.0);
        let eng_on = [h.engines[0] && h.fuel > 0.0, h.engines[1] && h.fuel > 0.0];
        let ng = (0.62 + 0.36 * h.torque().clamp(0.0, 1.1)) as f32;
        JetFrame {
            id: PLAYER,
            kind: if self.sortie.job == Job::Gunship { JetKind::Gunship } else { JetKind::Heron },
            livery: self.sortie.livery,
            pos: h.pos,
            vel: h.vel,
            att: h.att,
            rates: h.rates,
            g: h.g,
            tas: h.tas(),
            cas: h.cas(),
            mach: h.tas() / h.air().sound,
            agl: h.pos.y - beneath.under(h.pos).height,
            // The lever in the pilot's left hand, and the torque it is taking.
            throttle: h.servos.collective,
            power: h.torque(),
            running: if eng_on[0] || eng_on[1] { 1.0 } else { 0.0 },
            surfaces: Surfaces {
                // The cyclic, for the hand that holds it: forward, and left against right.
                tail: [-h.servos.pitch as f32; 2],
                aileron: [h.servos.roll as f32, -h.servos.roll as f32],
                rudder: [-h.servos.yaw as f32; 2],
                brake: h.servos.brakes as f32,
                gear: 1.0,
                engines_out: [!eng_on[0], !eng_on[1]],
                rotors: self.rotors(near, |at| beneath.under(at).height),
                ..Default::default()
            },
            dials: guns_core::frame::Dials {
                rpm: [if eng_on[0] { ng } else { 0.0 }, if eng_on[1] { ng } else { 0.0 }],
                fuel: (h.fuel / guns_core::units::LB) as f32,
                ..Default::default()
            },
            alive: self.crashed.is_none(),
            on_ground: h.on_ground(),
            ..Default::default()
        }
    }

    fn rotors(&self, near: f64, surface: impl Fn(V3) -> f64) -> Rotors {
        let (h, r) = (&self.helo, &self.helo.rotor);
        let tail = r.make.tail_omega / r.make.omega;
        let hook = h.att.unrotate(self.winch.hook - h.pos);
        Rotors {
            look: [0.0; 2],
            turn: [r.turn as f32, (r.turn * tail % guns_core::math::TAU) as f32],
            spin: [r.omega as f32, (r.omega * tail) as f32],
            cone: r.cone as f32,
            forward: r.forward as f32,
            left: r.left as f32,
            tailplane: h.tailplane as f32,
            squash: h.wheels.map(|w| w.squash as f32),
            rolled: h.rolled as f32,
            doors: self.doors.map(|d| d as f32),
            hook: (!self.winch.stowed() || self.winch.load > 0.0).then(|| hook.to_f32()),
            rider: self.pickup.filter(|p| matches!(p.stage, Stage::Going | Stage::Working)).map(|p| {
                // In the water they float to the shoulders, a metre and a bit below where the strop will pull.
                // Until the cable lifts them out they go on floating.
                let strop = if p.stage == Stage::Working { V3 { y: p.at.y.max(surface(p.at) + FLOATING), ..p.at } } else { p.at + V3::UP * 1.0 };
                h.att.unrotate(strop - h.pos).to_f32()
            }),
            wash: (r.inflow * near) as f32,
            snow: self.snow as f32,
            snow_at: {
                let back = self.way * -(self.round() - self.front).max(0.0);
                [back.x as f32, back.z as f32]
            },
            snow_deep: f32::from(u8::from(self.sortie.deep)),
            snow_in: smoothstep(self.front, 1.0, 9.0) as f32,
            sas: self.steadying().1,
            hoist_armed: self.pickup.is_some() || !self.winch.stowed(),
            flash: 0.0,
        }
    }
}

/// The wind over the land, or a steady breeze over the sea from ahead of the ship.
fn wind(sortie: &Sortie) -> impl Fn(V3) -> V3 + use<> {
    let sea = sortie.ship.map(|s| V3::from_heading(s.heading + deg(170.0), 0.0) * 5.0);
    let calm = sortie.calm;
    move |at| if calm { V3::ZERO } else { sea.unwrap_or_else(|| steady_wind(at)) }
}

fn ship_frame(ship: &Afloat) -> JetFrame {
    JetFrame { id: SHIP, kind: JetKind::Ship, livery: Livery::Navy, pos: ship.pos, vel: ship.vel, att: ship.att, tas: ship.vel.length(), agl: 0.0, ..Default::default() }
}
