//! Either driver can switch to a jet over their partner at the base. It runs on the
//! same clock, terrain, jet controls and camera as a solo flight.
use super::*;
use crate::flight::{Flight, Intent};
use crate::camera::{self, Chase, Eyes, View};
use crate::help::Lean;
use guns_flight::Handling;

pub(super) struct Wingman {
    flight: Flight,
    chase: Chase,
    view: View,
    controls: crate::hands::Hands,
    intent: Intent,
    pub(super) shown: JetFrame,
}

impl Wingman {
    pub(super) fn launch(car: &JetFrame, land: &dyn Land) -> Self {
        let direction = V3::from_heading(car.att.forward().heading(), 0.0);
        let mut at = if car.kind == JetKind::F22 {
            // Join behind and off the wing, with the other jet in sight. Repeated
            // regroups must not compound the ground launch altitude.
            car.pos - direction * 130.0 + V3 { x: direction.z, y: 0., z: -direction.x } * 35.
        } else {
            car.pos - direction * 240.0
        };
        let clearance = land.height(at.x, at.z) + 110.;
        at.y = clearance.max(if car.kind == JetKind::F22 { car.pos.y } else { car.pos.y + 110. });
        let flight = Flight::begin(Handling::Corrected, at, direction, 142.0);
        let intent = Intent::Lean(Lean { right: 0.0, pull: 0.0, power: 0.0, speed: 142.0 });
        let shown = flight.jet_frame(land);
        Self { flight, chase: Chase::default(), view: View::Cockpit, controls: Default::default(), intent, shown }
    }

    pub(super) fn tick(&mut self, car: &JetFrame, land: &dyn Land) {
        self.flight.step(&self.intent, land);
        if self.flight.crashed.is_some() {
            *self = Self::launch(car, land);
        }
        self.shown = self.flight.jet_frame(land);
    }

    fn read(&mut self, input: &DeviceInput, lead: &JetFrame, land: &dyn Land, dt: f64, easy: bool) -> bool {
        let mut cut = false;
        if input.pressed & button::LB != 0 {
            *self = Wingman::launch(lead, land);
            cut = true;
        }
        if input.pressed & button::R3 != 0 {
            self.view = if self.view == View::Cockpit { View::Chase } else { View::Cockpit };
            cut = true;
        }
        let frame = Frame { player: self.shown, ..Default::default() };
        self.intent = if easy || input.device == Device::Remote as u32 {
            self.controls.easy(input, &self.shown, dt, 142.0).intent
        } else {
            self.controls.fly(input, &frame, dt).0
        };
        self.chase.follow(&self.shown, dt);
        cut
    }

    pub(super) fn camera(&self) -> Camera {
        camera::camera(self.view, &self.shown, &self.chase, self.controls.look, &Eyes::default()).0
    }
}

impl Wheels {
    /// The mixed ground/air layout has just one pilot.
    pub fn pilot_seat(&self) -> Option<usize> {
        match [self.jet_for(0).is_some(), self.jet_for(1).is_some()] {
            [true, false] => Some(0),
            [false, true] => Some(1),
            _ => None,
        }
    }

    pub fn jet_for(&self, seat: usize) -> Option<&JetFrame> {
        Some(&self.world.as_ref()?.air.get(seat)?.as_ref()?.shown)
    }

    pub(super) fn parked_flights(&self) -> bool { self.at_base() || self.world.as_ref().is_some_and(|w| w.games.pass != together::Pass::Off) }

    // B is also Pass and Back. Games consumes those edges before this point.
    // Same-frame launch requests leave both cars parked.
    pub(super) fn parked_flight(&mut self, party: &mut [Option<DeviceInput>; PLACES], land: &dyn Land, dt: f64) -> bool {
        if !self.parked_flights() || self.panes() != 2 { return false; }
        // Up is a second launch key only for the guest on the ground.
        // Consume it before resolving simultaneous requests. read_second
        // must only receive Up for a permitted launch or a pilot's return.
        let guest = self.companion().zip(party[1].as_mut()).is_some_and(|(car,hand)| {
            if hand.device != Device::Pad as u32 { return false }
            let pressed = hand.pressed & (button::B | button::UP) != 0;
            hand.pressed &= !button::UP;
            together::parked_press(true, car.car.vel.length()<0.6, car.person().is_none(), pressed)
        });
        if self.explore.kart.is_some() || self.explore.map_view == explore::MapView::Full
            || self.craft().is_some() { return false; }
        if self.jet_for(0).is_some() {
            if guest { party[1].as_mut().unwrap().pressed |= button::UP; }
            if let Some(hand) = party[0] {
                self.device = Device::from_u32(hand.device);
                let lead = self.traveller(1).player;
                let w = self.world.as_mut().unwrap();
                if hand.pressed & button::UP != 0 {
                    w.air[0] = None;
                    w.cut = true;
                } else if let Some(pilot) = &mut w.air[0] {
                    w.cut |= pilot.read(&hand, &lead, land, dt, w.easy_jet);
                }
            }
            return true;
        }
        let w = self.world.as_ref().unwrap();
        if w.games.open() { return false; }
        let first = party[0].is_some_and(|h| {
            together::parked_press(h.device == Device::Pad as u32, self.car.vel.length()<0.6,
                !self.is_walking(), h.pressed & button::B != 0)
        });
        match together::sender([first, guest]) {
            Some(0) => {
                let lead = self.traveller(1).player;
                self.hands.rest();
                self.hoots = false;
                self.car.vel = V3::ZERO;
                self.car.spin = V3::ZERO;
                self.car.push = 0.;
                self.trail.lift();
                let parked = Pose::of(&self.car);
                (self.before, self.now, self.shown) = (parked, parked, parked);
                let w = self.world.as_mut().unwrap();
                w.air[0] = Some(Box::new(Wingman::launch(&lead,land)));
                w.cut = true;
                return true;
            }
            Some(1) => party[1].as_mut().unwrap().pressed |= button::UP,
            _ => {}
        }
        false
    }

    pub(crate) fn jet_inside(&self, seat: usize) -> bool {
        self.world.as_ref().and_then(|w| w.air[seat].as_ref()).is_some_and(|p| p.view == View::Cockpit)
    }

    pub fn wingman(&self) -> Option<&JetFrame> {
        self.jet_for(0).or_else(|| self.jet_for(1))
    }

    pub(super) fn read_second(&mut self, input: &DeviceInput, land: &dyn Land, dt: f64) {
        let device2 = if input.device != 0 { Device::from_u32(input.device) } else { self.companion().map_or(Device::Pad, |c| c.device) };
        if self.fire_duty.passenger {
            if (input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0)
                && let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut())
            {
                c.inside = !c.inside;
                c.cut = true;
            }
            let exit = if device2 == Device::Remote { input.pressed & button::UP != 0 } else { action(input) };
            if exit && self.car.vel.length() < 3.0 {
                let engine_car = self.car.clone();
                if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
                    c.walk.leave(&engine_car, &self.near, &self.parked, land);
                    // Step out on the right (officer) side if clear.
                    if let Some(mut p) = c.walk.person {
                        let right_door = engine_car.place(0.5 * engine_car.make.wide + 0.75, 0.0, 2.0);
                        p.pos = v3(right_door.x, land.height(right_door.x, right_door.z), right_door.z);
                        c.walk.arrive(p);
                    }
                    c.inside = false;
                    c.cut = true;
                    c.hands.rest();
                }
                self.fire_duty.passenger = false;
            }
            return;
        }
        let walking2 = self.companion().is_some_and(|c| c.person().is_some());
        self.fire_duty.seats[1].read_input(input, device2, walking2);
        if !walking2 && self.companion().is_some_and(|c| c.which == Which::FireEngine) {
            let hoot = self.fire_rig[1].read_horn(input, dt);
            if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
                c.hoots = hoot;
            }
        }
        if walking2 {
            let target = if together::recall(input) { Some(Target::Current) }
                else if action(input) { self.nearby_car(1).map(|(target,_)|target) } else { None };
            if let Some(target) = target {
                self.board(1,target,land,input);
                return;
            }
        }
        let leave=if input.device==Device::Remote as u32 {input.pressed&button::UP!=0}else{action(input)};
        if leave && self.swap_sled(1,land,input) {return}
        if action(input) && (self.take_plough(1,land,input) || self.take_fire_engine(1, land, input)) { return; }
        if together::recall(input) && self.recover_pass(1,land) { return; }
        let invited = self.invitation().is_some_and(|(host,_)| host == 0);
        let lead = self.traveller(0).player;
        let Some(w) = self.world.as_mut() else { return };
        // A replacement remote must also be able to leave a flight started on a pad.
        let return_only = w.air[1].is_some() && input.device == Device::Remote as u32;
        if input.pressed & button::UP != 0 && (input.device == Device::Pad as u32 || return_only)
            && w.companion.as_ref().is_none_or(|c| c.person().is_none()) {
            if w.air[1].take().is_some() {
                w.cut = true;
                if (w.games.base || w.games.pass != together::Pass::Off) && let Some(mut car) = w.pilot_car.take() {
                    // Keep the parked car and camera even if the other driver has gone ahead.
                    car.device = Device::from_u32(input.device);
                    car.cut = true;
                    w.companion = Some(car);
                    w.parked_choice = None;
                } else {
                    // On a road trip Up rejoins the moving convoy in the same kind of car.
                    w.pilot_car = None;
                    self.add_second_player(land);
                }
            } else if let Some(mut car) = w.companion.take() {
                car.hands.rest();
                car.hoots = false;
                car.car.vel = V3::ZERO;
                car.car.spin = V3::ZERO;
                car.car.push = 0.0;
                car.trail.lift();
                let parked = Pose::of(&car.car);
                (car.before, car.now, car.shown) = (parked, parked, parked);
                w.parked_choice = Some(car.which);
                car.device = Device::from_u32(input.device);
                w.pilot_car = Some(car);
                w.air[1] = Some(Box::new(Wingman::launch(&lead, land)));
                w.cut = true;
                self.explore.rival = None;
                if self.explore.pass_arrivals.is_none() { self.explore.second_route = None; }
            }
            return;
        }
        if let Some(pilot) = &mut w.air[1] {
            if input.device != 0 && let Some(car) = &mut w.pilot_car {
                car.device = Device::from_u32(input.device);
            }
            w.cut |= pilot.read(input, &lead, land, dt, w.easy_jet);
        } else if let Some(comp) = &mut w.companion {
            let carrying = self.derby.as_ref().is_some_and(|d| d.carrying(1));
            let fire = match comp.device {
                Device::Pad => input.pressed & button::X != 0,
                Device::Remote => input.pressed & button::CLICK != 0,
                _ => input.keys_pressed & key::H != 0,
            };
            let trick_btn = match comp.device {
                Device::Pad => input.pressed & (button::A | button::RB) != 0 || (!carrying && input.pressed & button::X != 0),
                Device::Remote => input.pressed & button::CLICK != 0,
                _ => input.keys_pressed & key::SPACE != 0 || (!carrying && input.keys_pressed & key::H != 0),
            };
            if let Some(d) = &mut self.derby && d.active() {
                if trick_btn { d.queue_trick(1); }
                if comp.device == Device::Remote && input.pressed & button::CLICK != 0 {
                    d.queue_remote_click(1);
                }
            }
            comp.read(input, land, dt, invited);
            if carrying {
                comp.hoots = false;
                if fire && let Some(d) = &mut self.derby {
                    d.queue_fire(1);
                }
            }
        }
    }

    pub(super) fn bring_party(&mut self, land: &dyn Land) {
        let lead = self.frame().player;
        let Some(w) = self.world.as_mut() else { return };
        if let Some(pilot) = &mut w.air[1] {
            **pilot = Wingman::launch(&lead, land);
        } else if let Some(c) = &mut w.companion {
            // Travelling to a road start brings the convoy. A child exploring
            // on foot keeps both their position and their own parked car.
            if c.person().is_some() { return; }
            let p = self.car.pos - self.car.att.forward() * 9.0;
            let h = self.car.att.forward().heading();
            let (at, h, _) = highway::snap_to_road([p.x, p.z], h, land).unwrap_or(([p.x, p.z], h, p.y));
            **c = Companion::at(c.which, at, h, land);
            self.explore.rival = self.explore.sprint.clone();
            self.explore.second_route = self.explore.navigation.clone();
        }
    }
}
