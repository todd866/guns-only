//! A road book for Free Drive. Each sprint uses the same surveyed stops as the map,
//! snapped once to drivable roads. The clock runs from launch to the last ordered gate.
use super::{Wheels, together::Pass, explore::{MapView, Notice}, gears, highway::{self, SPINE}, motor::Motor};
use crate::land::Land;
use guns_render::guns_world::base::{GATE_DEPTH, GATE_HALF_WIDTH};
use guns_core::{DT, Device, DeviceInput, button, key, math::sq};

#[derive(Clone, Copy)]
pub(super) enum Trip {
    Roam([f64; 2], f64),
    Sprint(usize),
    Zone(usize),
    Flags(usize),
    Tour([f64; 2], [f64; 2]),
    Rally,
    Odyssey,
    Snow(usize),
    /// The road to one of `doors::DOORS`.
    Door(usize),
    Sea(super::Craft),
}

pub(super) const COURSES: [[usize; 4]; 7] = [
    [4,5,6,7],[12,13,14,15],[25,26,27,28],
    [7,8,9,10],[9,10,11,12],[15,16,17,19],[20,21,22,23],
];

// The fourth saved result belongs to Hatcher Pass on existing devices.
pub(super) fn record_id(course:usize) -> usize { course+usize::from(course>=3) }
fn race_name(id:usize) -> &'static str {
    TRIPS.iter().find(|(_,trip)|match trip {
        Trip::Sprint(i) => record_id(*i)==id,
        Trip::Rally => id==3,
        _ => false,
    }).expect("every race has a start").0
}
/// In the order of `SECTIONS`, so that right and left go through the pages as they stand.
pub(super) const TRIPS: &[(&str, Trip)] = &[
    ("POTTER TO BELUGA", Trip::Sprint(0)),
    ("INDIAN TO BIRD CREEK", Trip::Sprint(1)),
    ("TURNAGAIN CLIMB", Trip::Sprint(2)),
    ("HATCHER PASS", Trip::Rally),
    ("HATCHER PASS", Trip::Roam([-9_522.0, 51_406.0], 90.0)),
    ("PALMER", Trip::Roam([2_400.0, 31_200.0], 180.0)),
    ("ANCHORAGE", Trip::Roam(SPINE[0].0, 180.0)),
    ("RABBIT CREEK", Trip::Roam(highway::DEPARTURE, 165.0)),
    ("BELUGA POINT", Trip::Roam(SPINE[7].0, 110.0)),
    ("BIRD POINT", Trip::Roam(SPINE[16].0, 130.0)),
    ("GIRDWOOD", Trip::Roam(highway::GIRDWOOD_SPUR[2].0, 220.0)),
    ("PORTAGE LAKE", Trip::Roam(highway::PORTAGE_SPUR[2].0, 300.0)),
    ("TURNAGAIN PASS", Trip::Roam(SPINE[28].0, 20.0)),
    ("MARSH TO THE SEA", Trip::Tour(SPINE[3].0, SPINE[7].0)),
    ("ALYESKA DETOUR", Trip::Tour(SPINE[14].0, highway::GIRDWOOD_SPUR[2].0)),
    ("GLACIER ROAD", Trip::Tour(SPINE[19].0, highway::PORTAGE_SPUR[2].0)),
    ("RABBIT CREEK", Trip::Flags(0)),
    ("INDIAN", Trip::Flags(1)),
    ("TWENTY MILE", Trip::Flags(2)),
    ("BELUGA COAST", Trip::Sprint(3)),
    ("FALLS TO INDIAN", Trip::Sprint(4)),
    ("BIRD POINT DASH", Trip::Sprint(5)),
    ("PORTAGE FLATS", Trip::Sprint(6)),
    ("RABBIT CREEK", Trip::Zone(0)),
    ("WINDY CORNER", Trip::Zone(1)),
    ("BIRD POINT", Trip::Zone(2)),
    ("TURNAGAIN BENDS", Trip::Zone(3)),
    ("VEGAS RC", Trip::Odyssey),
    ("RESEARCH SUB", Trip::Sea(super::Craft::Scout)),
    ("NUCLEAR SUB", Trip::Sea(super::Craft::Nuclear)),
    ("FISHING BOAT", Trip::Sea(super::Craft::Seiner)),
    ("SPEEDBOAT", Trip::Sea(super::Craft::Launch)),
    ("COASTAL FREIGHTER", Trip::Sea(super::Craft::Freighter)),
    ("TUG AND BARGE", Trip::Sea(super::Craft::Tug)),
    ("ALPINE SKIING", Trip::Snow(0)),
    ("SNOWBOARDING", Trip::Snow(1)),
    ("PARA-SKIING", Trip::Snow(2)),
    ("DRIVE TO HILLTOP", Trip::Door(0)),
    ("DRIVE TO ALYESKA", Trip::Door(1)),
    ("REFINERY PARK", Trip::Snow(3)),
];

pub(super) const SECTIONS: [&str;6]=["RACE","ROAM","TOUR","EVENTS","SEA","SNOW"];
pub(super) fn section(i:usize)->usize {
    match TRIPS[i].1 {
        Trip::Sprint(3..)|Trip::Zone(_)|Trip::Odyssey=>3,
        Trip::Sprint(_)|Trip::Rally=>0,
        Trip::Roam(..)=>1,
        Trip::Tour(..)|Trip::Flags(_)=>2,
        Trip::Sea(_)=>4,
        Trip::Snow(_)|Trip::Door(_)=>5,
    }
}
pub(super) fn entries(tab:usize)->impl Iterator<Item=usize> {
    (0..TRIPS.len()).filter(move |&i|section(i)==tab)
}

impl Trip {
    pub(super) fn pin(self, ex: &super::Exploration) -> [f64; 2] {
        match self {
            Self::Roam(at, _) | Self::Tour(at, _) => at,
            Self::Flags(i) => ex.events.stamps.target(i).unwrap_or(SPINE[super::stamps::ANCHORS[i]].0),
            Self::Zone(i) => super::events::tour(i).0,
            Self::Sprint(i) => SPINE[COURSES[i][0]].0,
            Self::Sea(kind) => kind.berth(),
            Self::Snow(_) => [2155.,-39156.],
            Self::Door(i) => super::doors::DOORS[i].at,
            Self::Odyssey => ex.rc_start(),
            Self::Rally => [-9_522.0, 51_406.0],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TeamGate {
    #[default]
    Open,
    Waiting(u32),
    Star,
    Missed,
}

// Both lane clocks begin at GO and keep ticking through a recovery.
fn team_star(a: u32, b: u32, paired: bool) -> bool {
    paired && a.abs_diff(b) <= guns_core::TICK_HZ
}

#[derive(Clone, Debug, Default)]
pub(super) struct KartHeat {
    pub start: u32,
    pub ready: [bool; 2],
    pub release: [bool; 2],
    pub gates: [TeamGate; 3],
}

use crate::couch::wait_for_release;

impl KartHeat {
    // Each lane advances its own next gate exactly once, even after a reset.
    fn cross(&mut self, gate: usize, tick: u32, paired: bool) {
        use TeamGate::*;
        let mark = &mut self.gates[gate-1];
        *mark = match *mark {
            Open if paired => Waiting(tick),
            Waiting(first) if team_star(first, tick, paired) => Star,
            Open | Waiting(_) => Missed,
            done => done,
        };
    }

    pub(super) fn gate_inputs(&mut self, inputs: &mut [Option<DeviceInput>]) {
        for (wait,hand) in self.release.iter_mut().zip(inputs) {
            let held = hand.as_ref().is_some_and(|h| {
                h.buttons | h.pressed | h.keys | h.keys_pressed != 0
                    || h.triggers.iter().any(|&t| t > 0.05) || h.left[0].abs() > 0.1
            });
            *wait = wait_for_release(*wait, hand.is_some(), held);
            if *wait { *hand = None; }
        }
    }

    // A fresh press toggles only that player's vote. A lost hand clears both.
    fn rematch(&mut self, hands: &[Option<DeviceInput>]) -> bool {
        let [Some(a), Some(b), ..] = hands else { self.ready = [false; 2]; return false };
        for (i, hand) in [a,b].into_iter().enumerate() {
            let vote = match Device::from_u32(hand.device) {
                Device::Remote => hand.pressed & button::DOWN != 0,
                Device::Keyboard => hand.keys_pressed & key::ENTER != 0,
                _ => hand.pressed & button::A != 0,
            };
            self.ready[i] ^= vote;
        }
        self.ready == [true; 2]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CourseKind {
    Road(usize),
    Karts,
    Odyssey,
}

#[derive(Clone, Debug)]
pub(super) struct Sprint {
    gates: [([f64; 2], f64); 4],
    course: CourseKind,
    next: usize,
    ticks: u32,
}

pub(super) fn clock(ticks: u32) -> String {
    let t = (ticks as f64 * DT * 100.0).round() as u64;
    format!("{}:{:02}.{:02}", t / 6000, t / 100 % 60, t % 100)
}

impl Sprint {
    pub(super) fn odyssey(&self) -> bool {
        self.course == CourseKind::Odyssey
    }

    pub(super) fn restart(&self) -> Self { Self { next:1,ticks:0,..self.clone() } }

    pub(super) fn gate(&self) -> ([f64; 2], f64) { self.gates[self.next] }

    fn offsets(&self, pos: guns_core::V3) -> (f64,f64) {
        let ([x,z],heading) = self.gate();
        let delta = guns_core::v3(pos.x-x,0.,pos.z-z);
        let forward = guns_core::V3::from_heading(heading,0.);
        (delta.dot(forward),delta.dot(guns_core::V3::UP.cross(forward)))
    }

    pub(super) fn off_line(&self, pos: guns_core::V3) -> bool {
        let (along,cross) = self.offsets(pos);
        let ([x,z],heading) = self.gates[self.next-1];
        let since = guns_core::v3(pos.x-x,0.,pos.z-z).dot(guns_core::V3::from_heading(heading,0.));
        cross.abs()>GATE_HALF_WIDTH || along>GATE_DEPTH || since < -3.
    }

    pub(super) fn cue(&self, at: [f64; 2]) -> String {
        let [x, z] = self.gate().0;
        let distance = (sq(x - at[0]) + sq(z - at[1])).sqrt();
        let time = if self.ticks == 0 { "GO".into() } else { clock(self.ticks) };
        format!("{time}   {}/3   {distance:.0} M", self.next)
    }
}

impl Wheels {
    /// Follow the surveyed gravel line in either direction without running the rally clock.
    /// The two buggies start on the line itself so snapping cannot put one on another hairpin.
    pub fn mountain_drive(&self, land: &dyn Land, start_metres: f64) -> Option<Self> {
        let plan = crate::course::find("hatcher-pass")?;
        let mut line = crate::course::Course::lay(&plan, land).ok()?.line;
        let from = self.world.as_ref()?.games.pass;
        let downhill = from == Pass::Summit;
        if downhill {
            line.points.reverse();
            line.heights.reverse();
            line.wide.reverse();
        }
        if !(0.0..=line.length()-36.).contains(&start_metres) { return None; }
        let (at, heading) = line.at(start_metres+16.0);
        let (behind, second_heading) = line.at(start_metres+4.0);
        let mut save = self.snapshot();
        save.level = None;
        save.at = at;
        save.heading = heading;
        save.which = super::Which::Buggy;
        save.wear = 0.0;
        save.fuel = 1.0;
        let mut w = Self::free_drive(land, Some(&save));
        let world = w.world.as_mut()?;
        world.games.pass = if downhill { Pass::Descending } else { Pass::Climbing };
        if from != Pass::Off {
            w.sky = self.sky;
            w.inside = self.inside;
        }
        if self.panes() == 2 {
            world.joined = true;
            let mut guest = super::Companion::at(save.which, behind, second_heading, land);
            if from != Pass::Off && let Some(c) = self.companion() { guest.inside = c.inside; }
            world.companion = Some(Box::new(guest));
        } else {
            world.parked_choice = Some(save.which);
        }
        let mut points = line.points;
        points.drain(..(start_metres/crate::course::lay::STEP) as usize);
        let route = super::navigation::Navigation::from_path(points)?;
        if world.joined {
            w.explore.second_route = Some(route.clone());
            w.explore.pass_arrivals = Some([false;2]);
        }
        w.explore.navigation = Some(route);
        w.explore.map_view = MapView::Mini;
        Some(w)
    }

    pub(crate) fn kart_sprint(&self, land: &dyn Land) -> Option<Self> {
        let strip = land.runway()?;
        if strip.length < 700. || strip.width < 16. || self.panes() != 2 { return None; }
        let point = |along, cross| {
            let p = strip.point(300. + along, cross);
            [p.x, p.z]
        };
        let mut save = self.snapshot();
        save.level = None;
        save.which = super::Which::Kart;
        save.at = point(0., -2.);
        save.heading = strip.heading;
        save.fuel = 1.;
        save.wear = 0.;
        let mut w = Self::free_drive(land, Some(&save));
        let world = w.world.as_mut()?;
        world.joined = true;
        world.companion = Some(Box::new(super::Companion::at(save.which,point(0.,2.),strip.heading,land)));
        let gates = [0.,60.,130.,200.].map(|m| (point(m,0.), strip.heading));
        let race = Sprint { gates, course: CourseKind::Karts, next: 1, ticks: 0 };
        w.explore.kart = Some(KartHeat { start: 3 * guns_core::TICK_HZ, ..Default::default() });
        w.explore.sprint = Some(race.clone());
        w.explore.rival = Some(race);
        w.explore.map_view = MapView::Mini;
        Some(w)
    }

    // A checkpoint belongs to a single lane. Never rebuild the heat, reset
    // the clock, reassign a hand or move a kart that has already finished.
    pub(super) fn recover_karts(&mut self, hands: &[Option<DeviceInput>], land: &dyn Land) {
        let Some(heat) = &self.explore.kart else { return };
        let running = heat.start == 0;
        for (i,hand) in hands.iter().take(2).enumerate() {
            let Some(hand) = hand else { continue };
            let pressed = match Device::from_u32(hand.device) {
                Device::Pad => hand.pressed & button::LB != 0,
                Device::Remote => hand.pressed & button::DOWN != 0,
                Device::Keyboard => hand.keys_pressed & key::R != 0,
                _ => false,
            };
            let race = if i==0 { &self.explore.sprint } else { &self.explore.rival };
            let Some(index) = checkpoint(running, race.as_ref().map(|r|r.next), pressed) else { continue };
            let ([x,z],heading) = race.as_ref().unwrap().gates[index];
            let right = guns_core::V3::UP.cross(guns_core::V3::from_heading(heading,0.));
            let lane = if i==0 { -2. } else { 2. };
            let at = [x+lane*right.x,z+lane*right.z];
            self.reset_driver(i,at,heading,land);
        }
    }

    pub(super) fn reset_driver(&mut self, seat: usize, at: [f64;2], heading: f64, land: &dyn Land) {
        if seat==0 {
            self.stand(at,heading,land);
            self.hands.rest();
            self.motor = Motor::new(gears(self.which));
            self.loose = [0.;4];
            if let Some(world) = &mut self.world { world.cut = true; }
        } else if let Some(c) = self.world.as_mut().and_then(|w|w.companion.as_deref_mut()) {
            let mut fresh = super::Companion::at(c.which,at,heading,land);
            (fresh.device,fresh.inside,fresh.wear,fresh.scuffs) = (c.device,c.inside,c.wear,c.scuffs);
            *c = fresh;
        }
    }

    /// Offer a way back only to a driver who still has a climb to finish.
    pub fn off_pass(&self, seat: usize) -> bool {
        if self.explore.pass_arrivals.is_none() || self.jet_for(seat).is_some() { return false }
        let Some(c) = self.world.as_ref().and_then(|w| w.companion.as_deref().or_else(|| w.parked_pilot())) else { return false };
        let (car,route) = match seat {
            0 if !self.is_walking() => (&self.car,&self.explore.navigation),
            1 if c.person().is_none() => (&c.car,&self.explore.second_route),
            _ => return false,
        };
        route.as_ref().is_some_and(|nav| car.att.up().y < 0.3 || nav.off_road([car.pos.x,car.pos.z]))
    }

    pub(super) fn recover_pass(&mut self, seat: usize, land: &dyn Land) -> bool {
        // In a stage, back onto its own line where the driver has got to. The clock runs on.
        if self.explore.sprint.is_none() && self.explore.kart.is_none() && self.explore.pass_arrivals.is_none() && let Some((at, heading)) = self.stage_place(seat) {
            self.reset_driver(seat, at, heading, land);
            return true;
        }
        if self.explore.pass_arrivals.is_none() || self.jet_for(seat).is_some() { return false }
        let Some(c) = self.world.as_ref().and_then(|w| w.companion.as_deref().or_else(|| w.parked_pilot())) else { return false };
        let (other,walker,route) = if seat == 0 {
            (c.car.pos,c.position(),&mut self.explore.navigation)
        } else {
            let person = self.person().map_or(self.car.pos,|p|p.pos);
            (self.car.pos,person,&mut self.explore.second_route)
        };
        let Some(route) = route else { return false };
        let (at,heading) = route.recover([[other.x,other.z],[walker.x,walker.z]]);
        self.reset_driver(seat,at,heading,land);
        true
    }

    pub(super) fn replay_karts(&mut self, hands: &[Option<DeviceInput>], land: &dyn Land) -> bool {
        if self.explore.finish.iter().all(Option::is_some)
            && let Some(heat) = &mut self.explore.kart
            && heat.rematch(hands)
            && let Some(next) = self.kart_sprint(land) {
            *self = next;
            return true;
        }
        false
    }

    pub(super) fn race_tick(&mut self) {
        let lead = !self.is_walking() && self.jet_for(0).is_none();
        let first = lead && self.explore.navigation.as_mut().is_some_and(|nav| nav.update([self.car.pos.x,self.car.pos.z]));
        if first {
            self.explore.navigation = None;
            if self.explore.sprint.is_none() && self.explore.pass_arrivals.is_none() {
                self.explore.notice = Some(Notice { title: "ARRIVED".into(), detail: String::new(), left: 5.0 });
            }
        }
        let other = self.companion().filter(|c| c.person().is_none()).map(|c| (c.car.pos, c.car.speed()));
        let second = other.is_some_and(|(pos,_)| self.explore.second_route.as_mut()
            .is_some_and(|route| route.update([pos.x,pos.z])));
        if second {
            self.explore.second_route = None;
        }
        let flying = self.wingman().is_some();
        if let Some(done) = &mut self.explore.pass_arrivals {
            if *done == [true;2] {
                // The launch and return still belong to this trip until both pilots land.
                if !flying && self.time >= self.explore.result_until { self.explore.pass_arrivals = None; }
            } else {
                done[0] = reached(done[0],lead,first);
                done[1] = reached(done[1],other.is_some(),second);
                if let Some(world) = &mut self.world { world.games.pass = world.games.pass.arrived(*done); }
                if *done == [true;2] { self.explore.result_until = self.time + 8.; }
            }
        }
        let moving = (lead && self.car.speed().abs() >= 0.5) || other.is_some_and(|(_, speed)| speed.abs() >= 0.5);
        let ex = &mut self.explore;
        let drivers = [lead.then_some(self.car.pos),other.map(|v|v.0)];
        for (i,slot) in [&mut ex.sprint,&mut ex.rival].into_iter().enumerate() {
            let Some(race) = slot.as_mut() else { continue };
            let (advance,score) = race_step(race.course == CourseKind::Karts || race.ticks > 0,moving,drivers[i].is_some());
            if advance { race.ticks = race.ticks.saturating_add(1); }
            let Some(pos) = drivers[i].filter(|_|score) else { continue };
            let ([x, z], _) = race.gate();
            if !matches!(race.course,CourseKind::Road(_)) {
                // Both lanes cross the same line. A radius would reward cutting toward the centre.
                let (along,cross) = race.offsets(pos);
                if !(0.0..=GATE_DEPTH).contains(&along) || cross.abs()>GATE_HALF_WIDTH {
                    continue;
                }
                if let Some(heat) = &mut ex.kart {
                    let paired = heat.release == [false;2] && self.world.as_ref()
                        .is_some_and(|w| w.pads == [crate::couch::LocalPad::Ready;2]);
                    heat.cross(race.next, race.ticks, paired);
                }
            } else if sq(x - pos.x) + sq(z - pos.z) > sq(15.0) { continue }
            race.next += 1;
            if race.next < race.gates.len() { continue }
            ex.result_until = self.time + 8.0;
            ex.finish[i] = Some(race.ticks);
            let CourseKind::Road(course) = race.course else {
                if race.odyssey() && other.is_none() {
                    ex.notice = Some(Notice { title: "VEGAS RC".into(), detail: clock(race.ticks), left: 5. });
                }
                *slot = None;
                continue;
            };
            let best = if course<4 { &mut ex.best[course] } else { &mut ex.events.times[course-4] };
            let record = *best == 0 || race.ticks < *best;
            if record { *best = race.ticks }
            ex.notice = Some(Notice {
                title: if record { "PERSONAL BEST" } else { "FINISH" }.into(),
                detail: format!("{}   {}   BEST {}", race_name(course), clock(race.ticks), clock(*best)),
                left: 7.0,
            });
            *slot = None;
            if let Some(world) = &mut self.world { world.save_dirty = true }
        }
    }

    // Solve only when a selection changes or the cursor stops moving.
    pub(super) fn preview_route(&mut self, land: &dyn Land) {
        let ex = &mut self.explore;
        ex.preview_pending = false;
        let trip = TRIPS[ex.selection].1;
        let endpoints = match (ex.from, ex.pin, trip) {
            (Some(a), b, _) => Some((a, b.unwrap_or(trip.pin(ex)))),
            (None,None,Trip::Door(i)) => Some(([self.car.pos.x,self.car.pos.z],super::doors::DOORS[i].at)),
            (None,None,Trip::Flags(i)) => ex.events.stamps.target(i).map(|at| ([self.car.pos.x,self.car.pos.z],at)),
            (None,None,Trip::Zone(i)) => Some(super::events::tour(i)),
            (None, None, Trip::Tour(a,b)) => Some((a,b)),
            (None, None, Trip::Sprint(i)) => Some((trip.pin(ex), SPINE[COURSES[i][3]].0)),
            _ => None,
        };
        ex.preview = endpoints.and_then(|(a,b)| super::navigation::Navigation::plan(&land.built()?.roads, a, b));
    }

    /// On the ski hill at once, with this kit: skis, board, wing, or the board at Refinery Park.
    pub fn begin_snow(&mut self, land: &dyn Land, gear: usize) {
        self.cancel_planner(MapView::Mini);
        self.rest();
        self.winter = Some(Box::new(super::winter::Resort::new(land, gear)));
    }

    pub(super) fn can_guide_car(&self) -> bool {
        !self.is_walking() && self.craft().is_none() && self.jet_for(0).is_none()
            && self.explore.sprint.is_none() && self.explore.kart.is_none()
    }

    /// Start the same race used by the atlas on a fresh drive.
    pub fn odyssey_drive(land: &dyn Land) -> Option<Self> {
        guns_render::guns_world::base::rc_start(land.map())?;
        let mut w = Self::free_drive(land, None);
        w.explore.selection = TRIPS.iter().position(|(_, t)| matches!(t, Trip::Odyssey))?;
        w.depart(land)?;
        Some(w)
    }

    fn depart(&mut self, land: &dyn Land) -> Option<()> {
        let (mut name, mut trip) = TRIPS[self.explore.selection];
        let pin = self.explore.pin.unwrap_or(trip.pin(&self.explore));
        if let Some(from) = self.explore.from {
            name = "CUSTOM DRIVE";
            trip = Trip::Tour(from, pin);
        } else if self.explore.pin.is_some() {
            name = "MAP PIN";
            trip = Trip::Roam(pin, 0.0);
        }
        let mut route = None;
        let (at, heading, sprint) = match trip {
            Trip::Flags(_) | Trip::Door(_) => {
                if !self.can_guide_car() { return None; }
                let at = match trip {
                    Trip::Flags(i) => self.explore.events.stamps.target(i)?,
                    _ => pin,
                };
                let start = [self.car.pos.x,self.car.pos.z];
                let nearby = sq(start[0]-at[0])+sq(start[1]-at[1]) < sq(35.);
                let nav = if nearby { None } else {
                    Some(super::navigation::Navigation::plan(&land.built()?.roads,start,at)?)
                };
                self.cancel_planner(MapView::Mini);
                self.explore.navigation = nav;
                return Some(());
            }
            Trip::Snow(gear) => {
                if self.panes() == 2 {
                    self.snow_offer = Some((gear, self.companion().map_or(Device::Pad, |c| c.device)));
                } else {
                    self.begin_snow(land, gear);
                }
                return Some(());
            }
            Trip::Sea(kind) => return self.embark(kind,land),
            Trip::Tour(..) | Trip::Zone(_) => {
                let (from,to) = match trip {
                    Trip::Zone(i) => super::events::tour(i),
                    Trip::Tour(from,to) => (from,to),
                    _ => unreachable!(),
                };
                let nav = super::navigation::Navigation::plan(&land.built()?.roads, from, to)?;
                let (at, h, _) = highway::snap_to_road(from, nav.heading(), land)?;
                route = Some(nav);
                (at,h,None)
            }
            Trip::Odyssey => {
                if self.is_walking() || self.jet_for(0).is_some() { return None; }
                let gates = super::odyssey::GATES.map(|p| (super::odyssey::point(self.explore.rc_start(), p),0.));
                self.which = super::Which::Odyssey;
                self.car.make = self.which.make();
                self.car.charge = 1.;
                self.inside = false;
                self.explore.kart = None;
                (super::odyssey::point(self.explore.rc_start(), [-2.,0.]),0.,Some(Sprint { gates, course:CourseKind::Odyssey, next:1,ticks:0 }))
            }
            // Hatcher Pass is a place now, as the other stages are: the way is laid to its arch, and nobody is moved.
            // The clock begins there, when the arch is gone through.
            Trip::Rally => {
                if !self.can_guide_car() { return None; }
                let placed = self.stages.survey.iter().flat_map(|s| s.iter()).find(|p| p.name == super::stages::NAMES[super::stages::HATCHER])?;
                let start = [self.car.pos.x, self.car.pos.z];
                let nearby = sq(start[0] - placed.at[0]) + sq(start[1] - placed.at[1]) < sq(35.);
                let nav = if nearby { None } else { Some(super::navigation::Navigation::plan(&land.built()?.roads, start, placed.at)?) };
                self.cancel_planner(MapView::Mini);
                self.explore.navigation = nav;
                return Some(());
            }
            Trip::Roam(at, degrees) => {
                let (at, h, _) = highway::snap_to_road(at, guns_core::units::deg(degrees), land)?;
                (at, h, None)
            }
            Trip::Sprint(course) => {
                let mut gates = [([0.0; 2], 0.0); 4];
                for (gate, i) in gates.iter_mut().zip(COURSES[course]) {
                    let at = SPINE[i].0;
                    let (p, h, _) = highway::snap_to_road(at, highway::milepost(at).heading, land)?;
                    *gate = (p, h);
                }
                route = super::navigation::Navigation::plan(&land.built()?.roads, gates[0].0, gates[3].0);
                if course >= 3 {
                    // Nearby service roads and parallel lanes can be closer to a
                    // landmark than the through road. Put the flags on the line.
                    let nav = route.as_ref()?;
                    gates[0].1 = nav.heading();
                    for (n,gate) in gates.iter_mut().enumerate().skip(1) {
                        let j = (n*(nav.path.len()-1)/3).max(1);
                        let [x,z] = nav.path[j];
                        let [a,b] = nav.path[j-1];
                        *gate = ([x,z], guns_core::math::atan2(x-a,z-b));
                    }
                }
                (gates[0].0, gates[0].1, Some(Sprint { gates, course: CourseKind::Road(record_id(course)), next: 1, ticks: 0 }))
            }
        };
        self.explore.second_route = None;
        self.explore.pass_arrivals = None;
        self.explore.preview = None;
        self.explore.navigation = route;
        self.explore.from = None;
        self.explore.pin = None;
        if let Some(world) = &mut self.world && world.vessel.take().is_some() {
            self.inside = false;
            self.hands = Default::default();
        }
        self.stand(at, heading, land);
        self.motor = Motor::new(gears(self.which));
        self.hands.rest();
        self.explore.loading = 0.0;
        self.explore.events.drivers=Default::default();
        self.jumps.drivers = Default::default();
        self.explore.sprint = sprint;
        self.explore.finish = [None; 2];
        self.explore.rival = None;
        if matches!(trip,Trip::Odyssey) && self.companion().is_some_and(|c| c.person().is_none()) {
            self.reset_driver(1,super::odyssey::point(self.explore.rc_start(), [2.,0.]),0.,land);
            self.explore.rival = self.explore.sprint.clone();
        } else {
            self.bring_party(land);
        }
        self.explore.map_view = MapView::Mini;
        // Another place has been chosen: a stage is left at once.
        self.drop_stage(0);
        self.drop_stage(1);
        self.explore.notice = Some(Notice { title: name.into(), detail: self.which.label().into(), left: 3.0 });
        if let Some(world) = &mut self.world { world.cut = true; world.save_dirty = true }
        Some(())
    }

    pub(super) fn cancel_planner(&mut self, next: MapView) {
        self.snow_offer = None;
        self.explore.from = None;
        self.explore.pin = None;
        self.explore.preview = None;
        self.explore.preview_pending = false;
        self.explore.route_error = false;
        self.explore.places = None;
        self.explore.map_view = next;
    }

    pub(super) fn atlas_input(&mut self, input: &DeviceInput, wide: f32, glass: Option<crate::glass::Glass>, land: &dyn Land, dt: f64) -> bool {
        if !self.is_open_world() || self.is_walking() { return false }
        let touch = self.device == Device::Touch && input.pressed & button::A != 0;
        let toggle = input.keys_pressed & key::TAB != 0 || (self.device == Device::Pad && input.pressed & button::UP != 0);
        if self.explore.map_view != MapView::Full {
            if touch && crate::glass::under(&super::page::routes_box(wide, glass), wide, input)
                || self.device == Device::Remote && input.pressed & button::RIGHT != 0 && (self.craft().is_some() || self.car.speed().abs() < 0.6) {
                self.open_map(land);
                self.hands.rest();
                return true
            }
            if toggle {
                self.hands.rest();
                self.explore.map_view = self.explore.map_view.next();
                if self.explore.map_view == MapView::Full {
                    // Preserve the pad's direct road book shortcut, including Up again to hide it.
                    // MAP on the pause page opens Places, where all four directions move the light.
                    if self.device == Device::Pad { self.all_trips(land); } else { self.open_map(land); }
                }
                return true
            }
            return false
        }
        let old_selection = self.explore.selection;
        let tab=section(old_selection);
        let jump=if touch {
            (0..SECTIONS.len()).find(|&i| crate::glass::under(&super::page::section_box(wide,i),wide,input))
        } else if input.pressed & button::LB!=0 || input.keys_pressed & key::K!=0 {
            Some((tab+SECTIONS.len()-1)%SECTIONS.len())
        } else if input.pressed & button::RB!=0 || input.keys_pressed & key::J!=0 {
            Some((tab+1)%SECTIONS.len())
        } else {None};
        let cursor = self.explore.pin.unwrap_or(TRIPS[self.explore.selection].1.pin(&self.explore));
        let [x,y,r,b] = super::page::map_box(wide);
        let north = TRIPS[self.explore.selection].1.pin(&self.explore)[1] > 9000.0;
        let max_z = if north { 60_000.0 } else { 10_000.0 };
        let axis = |plus,minus| f64::from(u8::from(input.keys & plus != 0))-f64::from(u8::from(input.keys & minus != 0));
        let dx = axis(key::D,key::A) + f64::from(input.right[0]);
        let dz = axis(key::W,key::S) + f64::from(input.right[1]);
        if touch && crate::glass::under(&[x,y,r,b],wide,input) {
            let px = (input.touch[0]+1.0)*wide*0.5;
            let py = (1.0-input.touch[1])*540.0;
            self.explore.pin = Some([-48_000.0 + 72_000.0*f64::from((px-x)/(r-x)),max_z - 72_000.0*f64::from((py-y)/(b-y))]);
            self.explore.route_error = false;
            self.preview_route(land);
            return true
        }
        if dx.abs().max(dz.abs()) > 0.16 {
            let step = 16_000.0 * dt.clamp(0.0,0.05);
            self.explore.pin = Some([(cursor[0]+dx*step).clamp(-48_000.0,24_000.0),(cursor[1]+dz*step).clamp(max_z-72_000.0,max_z)]);
            self.explore.route_error = false;
            self.explore.preview = None;
            self.explore.preview_pending = true;
        } else if self.explore.preview_pending {
            self.preview_route(land);
        }
        if input.keys_pressed & key::SPACE != 0 || input.pressed & button::X != 0
            || (self.device == Device::Remote && input.pressed & button::UP != 0)
            || (touch && crate::glass::under(&super::page::start_box(wide),wide,input)) {
            self.explore.from = if self.explore.from.is_some() { None } else { Some(self.explore.pin.unwrap_or(cursor)) };
            self.explore.route_error = false;
            self.preview_route(land);
            return true
        }
        let tap = |i| touch && crate::glass::under(&super::page::trip_box(wide, i), wide, input);
        if toggle || input.keys_pressed & key::ESCAPE != 0 || input.pressed & (button::B | button::PLAY_PAUSE) != 0 || tap(3) {
            self.cancel_planner(if toggle { MapView::Off } else { MapView::Mini });
        } else if let Some(i)=jump.and_then(|group|entries(group).next()) {
            self.explore.pin = None;
            self.explore.route_error = false;
            self.explore.selection = i;
        } else if touch && let Some((_,i)) = entries(tab).enumerate().find(|(row,_)| {
            crate::glass::under(&super::page::row_box(wide, *row), wide, input)
        }) {
            self.explore.pin = None;
            self.explore.route_error = false;
            self.explore.selection = i;
        } else if input.keys_pressed & (key::LEFT | key::UP) != 0 || input.pressed & button::LEFT != 0 || tap(0) {
            self.explore.pin = None;
            self.explore.route_error = false;
            self.explore.selection = (self.explore.selection + TRIPS.len() - 1) % TRIPS.len();
        } else if input.keys_pressed & (key::RIGHT | key::DOWN) != 0 || input.pressed & button::RIGHT != 0 || tap(2) {
            self.explore.pin = None;
            self.explore.route_error = false;
            self.explore.selection = (self.explore.selection + 1) % TRIPS.len();
        } else if input.keys_pressed & key::ENTER != 0 || (!touch && input.pressed & (button::A | button::CLICK) != 0) || tap(1) {
            if self.depart(land).is_none() {
                self.explore.route_error = true;
            }
        } else if !matches!(TRIPS[self.explore.selection].1, Trip::Sea(_) | Trip::Snow(_) | Trip::Odyssey) && (self.panes() > 1 || !matches!(TRIPS[self.explore.selection].1, Trip::Rally))
            && (input.keys_pressed & key::X != 0 || input.pressed & button::Y != 0
                || self.device == Device::Remote && input.pressed & button::DOWN != 0
                || touch && crate::glass::under(&super::page::garage_box(wide), wide, input)) {
            self.switch_vehicle_in_place(land);
        }
        if self.explore.map_view == MapView::Full && (old_selection != self.explore.selection || touch && self.explore.pin.is_none()) {
            self.preview_route(land);
        }
        true
    }
}

/// One kilometre per sample. Keep lowlands, ridges and water visible between the
/// discovered cells. Each horizontal run of one elevation band is a single stroke.
#[derive(Default)]
pub(super) struct Relief {
    pub rows: Vec<(u8, u8, u8, u8)>,
    pub roads: Vec<[[f64; 2]; 2]>,
}

impl Relief {
    pub fn survey(land: &dyn Land) -> Self {
        use guns_render::guns_world::roads::Kind;
        let mut out = Self::default();
        let Some(built) = land.built() else { return out };
        for row in 0..122 {
            let z = 59_500.0 - f64::from(row) * 1_000.0;
            let mut start = 0;
            let mut last = 0;
            for col in 0..=72 {
                let x = -47_500.0 + f64::from(col) * 1_000.0;
                let h = land.height(x, z);
                let band = if h <= 0.0 || land.wet(x, z) { 0 } else if h < 150.0 { 1 }
                    else if h < 450.0 { 2 } else if h < 900.0 { 3 } else if h < 1_350.0 { 4 } else { 5 };
                if band != last || col == 72 {
                    if start < col { out.rows.push((row, start, col, last)) }
                    start = col;
                    last = band;
                }
            }
        }
        for (i, way) in built.roads.ways.iter().enumerate() {
            if way.tunnel || !matches!(way.kind, Kind::Motorway | Kind::Trunk | Kind::Primary | Kind::Secondary | Kind::Tertiary) { continue }
            let points = built.roads.line(i);
            let mut a = points[0].map(f64::from);
            for (n, p) in points.iter().enumerate().skip(1) {
                let b = p.map(f64::from);
                if sq(b[0] - a[0]) + sq(b[1] - a[1]) < sq(850.0) && n + 1 < points.len() { continue }
                out.roads.push([a, b]);
                a = b;
            }
        }
        out
    }
}

impl Wheels {
    pub fn road_distance(&self) -> Option<f64> {
        self.explore.navigation.as_ref().map(|route| route.remaining)
    }
    /// Remaining metres for each driver, including a route waiting at a parked car.
    pub fn road_distances(&self) -> [Option<f64>; 2] {
        [self.road_distance(), self.explore.second_route.as_ref().map(|route| route.remaining)]
    }

    /// Each driver's arrival on the untimed climb, through the shared finish.
    pub fn pass_arrivals(&self) -> Option<[bool;2]> { self.explore.pass_arrivals }

    /// Signed metres P1 leads by on a shared route. Quiet while close together.
    pub fn road_lead(&self) -> Option<i64> {
        let games = &self.world.as_ref()?.games;
        let other = self.companion()?;
        let ex = &self.explore;
        let driving = !self.is_walking() && other.person().is_none() && self.craft().is_none()
            && self.wingman().is_none() && ex.sprint.is_none() && ex.rival.is_none() && ex.kart.is_none();
        let browsing = games.list(0).is_some() || games.list(1).is_some();
        if !super::together::show_partner(games.connected,driving,browsing,self.invitation().is_some()) {
            return None;
        }
        let (a,b) = (self.car.pos,other.car.pos);
        ex.navigation.as_ref()?.lead([a.x,a.z],ex.second_route.as_ref()?,[b.x,b.z])
    }

    pub fn sprint_times(&self) -> [Option<u32>; 2] { self.explore.finish }

    pub fn kart_stars(&self) -> u32 {
        self.explore.kart.as_ref().map_or(0, |heat|
            heat.gates.iter().filter(|&&gate| gate == TeamGate::Star).count() as u32)
    }

    pub(super) fn kart_clock(&self) -> u32 {
        self.explore.sprint.as_ref().or(self.explore.rival.as_ref()).map_or(0, |race| race.ticks)
    }
}

fn reached(before: bool, driver: bool, inside: bool) -> bool {
    before || (driver && inside)
}

#[test]
fn pass_arrivals_match_lean() {
    let mut rows = String::new();
    for mask in 0..8 {
        rows.push_str(&format!("{}\n",reached(mask & 4 != 0,mask & 2 != 0,mask & 1 != 0)));
    }
    for leg in [Pass::Off,Pass::Climbing,Pass::Summit,Pass::Descending,Pass::Valley] {
        for mask in 0..4 {
            rows.push_str(&format!("{:?}\n",leg.arrived([mask & 2 != 0,mask & 1 != 0])));
        }
    }
    assert_eq!(rows,include_str!("../../../../lean/vectors/pass.txt"));
}

// An empty car cannot earn a gate. The shared clock still runs.
fn race_step(started: bool, moving: bool, occupied: bool) -> (bool,bool) {
    let clock = started || moving;
    (clock,clock && occupied)
}

/// Whether to dismiss an orphaned map and whether P2 can act in the world this frame.
pub(super) fn planner_frame(before: bool, after: bool, owner: bool, partner: bool) -> (bool, bool) {
    (after && !owner && partner, partner && !before && !after)
}

pub(super) fn map_driver(first: bool, second: bool) -> usize {
    if first { 0 } else if second { 1 } else { 2 }
}

#[test]
fn planner_frames_match_lean() {
    let mut rows = String::new();
    for mask in 0..16 {
        let (dismiss, play) = planner_frame(mask & 8 != 0, mask & 4 != 0, mask & 2 != 0, mask & 1 != 0);
        rows.push_str(&format!("{dismiss} {play}\n"));
    }
    for mask in 0..4 {
        rows.push_str(&format!("{}\n", map_driver(mask & 2 != 0, mask & 1 != 0)));
    }
    for mask in 0..8 {
        let (advance,score) = race_step(mask & 4 != 0,mask & 2 != 0,mask & 1 != 0);
        rows.push_str(&format!("{advance} {score}\n"));
    }
    assert_eq!(rows, include_str!("../../../../lean/vectors/planner.txt"));
}

fn checkpoint(running: bool, next: Option<usize>, pressed: bool) -> Option<usize> {
    if running && pressed { next?.checked_sub(1) } else { None }
}

#[test]
fn a_missed_pair_leaves_the_next_arch_open() {
    let mut heat = KartHeat::default();
    heat.cross(1,300,true);
    heat.cross(1,421,true);
    heat.cross(2,800,true);
    heat.cross(2,920,true);
    heat.cross(3,1100,false);
    heat.cross(3,1100,true);
    assert_eq!(heat.gates,[TeamGate::Missed, TeamGate::Star, TeamGate::Missed]);
}

#[test]
fn rematch_votes_match_lean() {
    let mut rows = String::new();
    for mask in 0..32 {
        let [paired,a,b,x,y] = [16,8,4,2,1].map(|bit| mask & bit != 0);
        let mut heat = KartHeat { ready: [a,b], ..Default::default() };
        let pad = |yes| DeviceInput { device: Device::Pad as u32, pressed: if yes {button::A} else {0}, ..Default::default() };
        let restart = heat.rematch(&[Some(pad(x)),paired.then_some(pad(y))]);
        rows.push_str(&format!("{} {} {restart}\n",heat.ready[0],heat.ready[1]));
    }
    for running in [false,true] {
        for next in [None,Some(1),Some(2),Some(3)] {
            for pressed in [false,true] {
                let target = checkpoint(running,next,pressed).map_or(0, |n|n+1);
                rows.push_str(&format!("{target}\n"));
            }
        }
    }
    for mask in 0..8 {
        let [waiting,connected,held] = [4,2,1].map(|bit|mask & bit != 0);
        rows.push_str(&format!("{}\n",wait_for_release(waiting,connected,held)));
    }
    for both in [false,true] {
        for a in [0,500] {
            for gap in [0,119,120,121,900] {
                rows.push_str(&format!("{} {}\n", team_star(a,a+gap,both),team_star(a+gap,a,both)));
            }
        }
    }
    assert_eq!(rows, include_str!("../../../../lean/vectors/kart.txt"));
}

#[test]
fn recovery_on_the_pass_belongs_to_the_requesting_driver() {
    use super::navigation::Navigation;
    for seat in [0,1] {
        let mut w = Wheels::open_world(&crate::Plain);
        w.add_second_player(&crate::Plain);
        let origin = w.car.pos;
        let mut route = Navigation::from_path((0..50).map(|i|
            [origin.x,origin.z+4.*i as f64]).collect()).unwrap();
        route.update([origin.x,origin.z+80.]);
        w.explore.navigation = Some(route.clone());
        w.explore.second_route = Some(route);
        w.explore.pass_arrivals = Some([false;2]);
        let c = w.world.as_mut().unwrap().companion.as_mut().unwrap();
        let (driver,partner) = if seat==0 { (&mut w.car,&mut c.car) } else { (&mut c.car,&mut w.car) };
        driver.pos = origin + guns_core::v3(60.,0.,120.);
        partner.pos = origin + guns_core::v3(0.,0.,80.);
        let parked = partner.pos;
        w.race_tick();
        assert!(w.off_pass(seat));
        assert!(!w.off_pass(1-seat));
        w.world.as_mut().unwrap().games.connected = [true;2];
        for (device,label) in [(Device::Pad,"LB BACK TO ROAD"),(Device::Remote,"DOWN BACK TO ROAD"),
            (Device::Keyboard,"R BACK TO ROAD")] {
            assert_eq!(super::page::pass_cue(&w,seat,device).as_deref(),Some(label));
        }
        let other_route = w.road_distances()[1-seat];
        let mut hands = [None;super::PLACES];
        hands[seat] = Some(DeviceInput { device:Device::Pad as u32,pressed:button::LB,..Default::default() });
        w.read_all(&hands,1920.,None,&crate::Plain,DT);
        let cars = [&w.car,&w.companion().unwrap().car];
        assert_eq!(cars[1-seat].pos,parked);
        assert_eq!(w.road_distances()[1-seat],other_route);
        assert_eq!(cars[seat].pos.z,origin.z+68.);
        assert!(cars[seat].att.forward().z > 0.99);
        assert!(!w.off_pass(seat));
        assert_eq!(w.pass_arrivals(),Some([false;2]));
    }
}

#[test]
fn a_pilot_cannot_finish_the_climb_until_back_in_the_buggy() {
    use super::navigation::Navigation;
    for pilot in 0..2 {
        let mut w = Wheels::open_world(&crate::Plain);
        w.add_second_player(&crate::Plain);
        w.world.as_mut().unwrap().games.pass = Pass::Climbing;
        let end = w.car.pos;
        let route = Navigation::from_path(vec![[end.x,end.z-100.],[end.x,end.z]]).unwrap();
        w.explore.navigation = Some(route.clone());
        w.explore.second_route = Some(route);
        w.explore.pass_arrivals = Some([false;2]);
        // Both front axles touch the finish, but one driver leaves before the next tick.
        w.world.as_mut().unwrap().companion.as_mut().unwrap().car.pos = end;
        let press = |w: &mut Wheels, pressed| {
            let mut hands = [None;crate::couch::PLACES];
            hands[pilot] = Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
            w.read_all(&hands,1920.,None,&crate::Plain,DT);
            w.race_tick();
        };
        press(&mut w,button::B);
        assert_eq!(w.pilot_seat(),Some(pilot));
        assert_eq!(w.pass_arrivals(),Some([pilot==1,pilot==0]));
        assert!(w.road_distances()[pilot].is_some());
        w.world.as_mut().unwrap().games.connected = [true;2];
        assert_eq!(super::page::pass_cue(&w,pilot,Device::Pad),None);
        assert_eq!(super::page::pass_cue(&w,1-pilot,Device::Pad).as_deref(),Some("FINISHED"));
        press(&mut w,button::UP);
        assert!(w.wingman().is_none());
        assert_eq!(w.pass_arrivals(),Some([true;2]));
    }
}

#[test]
fn pass_finish_keeps_each_route_until_its_driver_arrives() {
    use super::navigation::Navigation;
    for first in [0,1] {
        let mut w = Wheels::open_world(&crate::Plain);
        w.add_second_player(&crate::Plain);
        let mut end = w.car.pos;
        end.z += 100.;
        let route = Navigation::from_path(vec![[end.x,end.z-100.],[end.x,end.z]]).unwrap();
        w.explore.navigation = Some(route.clone());
        w.explore.second_route = Some(route);
        w.explore.pass_arrivals = Some([false;2]);
        let enter = |w: &mut Wheels, seat| {
            if seat == 0 { w.car.pos = end; }
            else { w.world.as_mut().unwrap().companion.as_mut().unwrap().car.pos = end; }
            w.race_tick();
        };
        enter(&mut w,first);
        assert_eq!(w.pass_arrivals(),Some([first==0,first==1]));
        assert!(w.road_distances()[1-first].is_some());
        w.time += 90.;
        w.race_tick();
        assert_eq!(w.pass_arrivals(),Some([first==0,first==1]));
        enter(&mut w,1-first);
        assert_eq!(w.pass_arrivals(),Some([true;2]));
        assert_eq!(w.road_distances(),[None;2]);
        w.time += 7.;
        w.race_tick();
        assert_eq!(w.pass_arrivals(),Some([true;2]));
        w.time += 1.;
        w.race_tick();
        assert_eq!(w.pass_arrivals(),None);
    }
}

#[test]
fn road_finish_requires_a_driver_even_when_the_parked_car_is_inside_the_gate() {
    for walker in 0..2 {
        let mut w = Wheels::open_world(&crate::Plain);
        w.add_second_player(&crate::Plain);
        let gate = |p: guns_core::V3| Sprint {
            gates: [([p.x,p.z],0.);4], course: CourseKind::Road(0), next: 3, ticks: 120,
        };
        w.explore.sprint = Some(gate(w.car.pos));
        w.explore.rival = Some(gate(w.companion().unwrap().car.pos));
        let press = |w:&mut Wheels, bit| {
            let mut hands = [None;super::PLACES];
            hands[walker] = Some(DeviceInput { device:Device::Pad as u32, pressed:bit, ..Default::default() });
            w.read_all(&hands,1920.,None,&crate::Plain,DT);
        };
        press(&mut w,button::A);
        for _ in 0..60 { w.tick(&crate::Plain,None,&[]); }
        assert_eq!(w.sprint_times()[walker],None);
        assert_eq!(w.sprint_times()[1-walker],Some(121));
        press(&mut w,button::LB);
        w.tick(&crate::Plain,None,&[]);
        assert_eq!(w.sprint_times()[walker],Some(181));
        assert_eq!(w.sprint_times()[1-walker],Some(121));
        assert_eq!(w.explore.best[0],121);
    }
}

#[test]
fn right_and_left_go_through_the_pages_as_they_stand() {
    let pages: Vec<_> = (0..TRIPS.len()).map(section).collect();
    assert!(pages.is_sorted() && pages.last() == Some(&(SECTIONS.len() - 1)), "{pages:?}");
    // From the first trip, one press left is the park.
    assert_eq!(TRIPS.last().unwrap().0, "REFINERY PARK");
    assert!((0..SECTIONS.len()).all(|tab| (1..=9).contains(&entries(tab).count())));
}

#[test]
fn vegas_rc_waits_for_motion_and_each_driver_needs_three_ordered_gates() {
    use super::{Which, odyssey::GATES};
    let point = |p| super::odyssey::point(super::odyssey::START, p);
    let land = &crate::Plain;
    let mut w = Wheels::free_drive(land,None);
    w.add_second_player(land);
    w.explore.selection = TRIPS.iter().position(|(_,t)| matches!(t,Trip::Odyssey)).unwrap();
    w.depart(land).unwrap();
    assert_eq!(w.which,Which::Odyssey);
    for _ in 0..30 { w.race_tick(); }
    assert_eq!(w.explore.sprint.as_ref().unwrap().ticks,0);
    w.car.vel=guns_core::V3::FORWARD*4.;
    for k in [3,1,3,2,3] {
        let [x,z]=point(GATES[k]);
        w.car.pos=guns_core::v3(x,0.,z);
        w.race_tick();
    }
    assert_eq!(w.sprint_times(),[Some(5),None]);
    for gate in &GATES[1..] {
        let [x,z]=point(*gate);
        w.world.as_mut().unwrap().companion.as_mut().unwrap().car.pos=guns_core::v3(x,0.,z);
        w.race_tick();
    }
    assert_eq!(w.sprint_times(),[Some(5),Some(8)]);
    assert_eq!(w.explore.best,[0;4]);
}


#[test]
fn odyssey_finish_counts_both_edges_but_neither_shoulder() {
    use super::odyssey::GATES;
    let point = |p| super::odyssey::point(super::odyssey::START, p);
    let land = &crate::Plain;
    let mut w = Wheels::free_drive(land,None);
    w.explore.selection = TRIPS.iter().position(|(_,t)| matches!(t,Trip::Odyssey)).unwrap();
    for side in [-1.,1.] {
        w.depart(land).unwrap();
        w.car.vel=guns_core::V3::FORWARD*4.;
        for gate in &GATES[1..3] {
            let [x,z] = point(*gate);
            w.car.pos=guns_core::v3(x,0.,z);
            w.race_tick();
        }
        let [x,z] = point(GATES[3]);
        for (across,along) in [(6.01,0.5),(5.9,-0.01),(5.9,1.01)] {
            w.car.pos=guns_core::v3(x+side*across,0.,z+along);
            w.race_tick();
            assert_eq!(w.sprint_times()[0],None);
        }
        w.car.pos=guns_core::v3(x+side*6.,0.,z+if side<0. {0.} else {1.});
        w.race_tick();
        assert_eq!(w.sprint_times()[0],Some(6));
    }
}

#[test]
fn pacific_odyssey_shares_the_vegas_pad_with_a_late_joiner() {
    use guns_render::guns_world::{Map, maps, base::VEGAS_RC_START};
    struct Desert;
    impl Land for Desert {
        fn map(&self) -> &'static Map { &maps::PACIFIC }
        fn height(&self, _: f64, _: f64) -> f64 { 919.7 }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 { 920. }
    }
    let mut w = Wheels::odyssey_drive(&Desert).unwrap();
    w.add_second_player(&Desert);
    assert_eq!(Trip::Odyssey.pin(&w.explore), VEGAS_RC_START);
    let [x, z] = VEGAS_RC_START;
    let positions = w.positions();
    assert_eq!(positions.len(), 2);
    for (p, offset) in positions.iter().zip([-2., 2.]) {
        assert!((p.x - x - offset).abs() < 0.01 && (p.z - z).abs() < 0.01);
        assert!((p.y - 919.7).abs() < 2.);
    }
    for race in [&w.explore.sprint, &w.explore.rival] {
        assert_eq!(race.as_ref().unwrap().gate().0, [x, z + 32.]);
    }
    let bodies = w.corridor_bodies(positions[0], &Desert);
    let arches = |items: &[guns_render::guns_life::Body]| items.iter()
        .filter(|b| b.shape == guns_render::guns_life::Shape::StageArch)
        .map(|b| (b.at, b.tint[0] > 0.9)).collect::<Vec<_>>();
    let before = arches(&bodies);
    assert_eq!(before.len(), 3);
    assert_eq!(before.iter().map(|a| a.1).collect::<Vec<_>>(), [true,false,false]);
    w.car.vel = guns_core::V3::FORWARD * 4.;
    w.car.pos = guns_core::v3(x, 920., z + 32.);
    w.race_tick();
    let after = arches(&w.corridor_bodies(w.car.pos, &Desert));
    assert_eq!(after, [(before[0].0,true), (before[1].0,true), (before[2].0,false)]);
    assert!(bodies.iter().all(|body| (body.at.y - 919.8).abs() < 0.01));
    let mut solids = Vec::new();
    super::odyssey::obstacles([x, z], 150., &Desert, &mut solids);
    assert!(solids.iter().any(|s| s.at == [x + 12., z + 24.]));
    let pits = bodies.iter().filter(|b| b.shape == guns_render::guns_life::Shape::OdysseyPit).collect::<Vec<_>>();
    let flags = bodies.iter().filter(|b| b.shape == guns_render::guns_life::Shape::StageFlag
        && (b.at.x-x).abs() < 7. && b.at.z < z-20. && b.at.z > z-80.).collect::<Vec<_>>();
    assert_eq!(flags.len(),6);
    for flag in flags {
        let east = flag.at.x > x;
        assert_eq!(flag.tint[0] > flag.tint[2], east);
        assert_eq!(flag.turn.right().x > 0., east);
        assert!((flag.at.x-x).abs() > 5.);
    }
    let [fx,fz] = super::odyssey::GATES[3];
    let finish = bodies.iter().filter(|b| b.shape == guns_render::guns_life::Shape::StageFlag
        && b.at.z == z+fz).collect::<Vec<_>>();
    assert_eq!(finish.len(),2);
    for flag in finish {
        assert!((flag.at.x-x-fx).abs() - 0.32*f64::from(flag.scale) > 7.25);
        assert!(flag.scale*4.8 > 1.25*4.5);
    }
    assert_eq!(pits.len(),4);
    for pit in pits {
        assert!((pit.at.x-x).abs() >= 9.);
        let hits = |dx,dz| solids.iter().any(|s| s.holds(pit.at + guns_core::v3(dx,0.,dz)).is_some());
        assert!(hits(1.84,-1.84) && hits(-1.84,1.84) && hits(0.,1.));
        assert!(!hits(0.,-1.84) && !hits(0.,0.));
    }
    assert!(Wheels::odyssey_drive(&crate::Plain).is_none());
}

#[test]
fn all_trips_lists_every_departure_once() {
    let listed: Vec<_> = (0..SECTIONS.len()).flat_map(entries).collect();
    assert_eq!(listed, (0..TRIPS.len()).collect::<Vec<_>>());
    assert_eq!(listed.len(), 40);
}
