//! The two walkers use identical physics and camera rules. Each keeps their own stick, view and interpolation.
use super::*;

#[derive(Default)]
pub(super) struct Walk {
    pub(super) person: Option<Person>,
    pub(super) before: Person,
    pub(super) shown: Person,
    pub(super) foot_hands: FootHands,
    pub(super) yaw: f64,
    pub(super) pitch: f64,
    pub(super) eye_at: V3,
    pub(super) left_idle: f64,
}

impl Walk {
    pub(super) fn leave(&mut self, car: &Car, near: &Near, parked: &[Solid], land: &dyn Land) {
        self.foot_hands.rest();
        let heading = car.att.forward().heading();
        let side = |k: f64| car.place(k * (0.5 * car.make.wide + 0.55), 0.0, 0.1);
        let free = |p: &V3| !near.solids.iter().chain(parked).any(|s| s.top > p.y && Solid { half: s.half.map(|h| h + person::ROUND), ..*s }.holds(*p).is_some());
        // Prefer the usual door when both have room. Check a car length in
        // both directions so either push of the stick can clear the row.
        let [left, right] = [side(-1.), side(1.)];
        let clear_lane = |p: V3| (-6..=6).all(|metres| free(&(p + car.att.forward() * f64::from(metres))));
        let at = if !free(&left) || (!clear_lane(left) && clear_lane(right)) { right } else { left };
        // Between two parked cars, walk round the bumper if neither door has space.
        let at = if free(&at) { at } else {
            (1..=16).flat_map(|i| [left,right].into_iter().flat_map(move |p| [-1.,1.].map(|sign|
                p+car.att.forward()*(sign*f64::from(i)*0.5)))).find(free).unwrap_or(at)
        };
        let mut person = Person::at([at.x, at.z], heading, land);
        // Stand on the surface beside the door, independent of suspension travel.
        person.pos.y = near.footing([at.x, at.z], car.floor().y + 0.6, land, None).height;
        self.arrive(person);
    }

    pub(super) fn arrive(&mut self, person: Person) {
        self.person = Some(person);
        self.before = person;
        self.shown = person;
        self.yaw = person.heading;
        self.pitch = deg(-11.0);
        self.eye_at = person.pos;
        self.left_idle = 9.0;
    }

    pub(super) fn step(&mut self, person: &mut Person, inside: bool, near: &Near, solids: &[Solid], land: &dyn Land, country: Option<&dyn Country>) {
        self.before = *person;
        let wants = if inside && self.foot_hands.turns {
            person::turned([0.0, self.foot_hands.stick[1]], self.yaw)
        } else {
            person::turned(self.foot_hands.stick, self.yaw)
        };
        person.tick(wants, near, solids, land, country);
        if self.foot_hands.turns && self.foot_hands.stick[0].abs() > 0.05 {
            self.yaw = wrap_pi(self.yaw + self.foot_hands.stick[0] * 2.1 * DT);
        }
    }

    pub(super) fn follow(&mut self, p: &Person, blend: f64, dt: f64) {
        self.shown = self.before.between(p, blend);
        let look = self.foot_hands.look;
        let looked = look[0].abs() + look[1].abs() > 0.05;
        self.left_idle = if looked { 0.0 } else { self.left_idle + dt };
        self.yaw = wrap_pi(self.yaw + look[0] * 2.2 * dt);
        self.pitch = (self.pitch + look[1] * 1.5 * dt).clamp(deg(-35.0), deg(25.0));
        if self.left_idle > 1.2 && !self.foot_hands.turns && p.vel.flat().length() > 0.5 {
            // Walking is camera-relative. Following the character's heading here
            // would rotate a steady sideways or backward stick into a circle.
            // The right stick owns yaw on a pad. Only level the pitch on idle.
            self.pitch += (deg(-11.0) - self.pitch) * lag(dt, 1.0);
        }
        self.eye_at = self.eye_at + (self.shown.pos - self.eye_at) * lag(dt, 0.08);
    }

    pub(super) fn camera(&self, inside: bool, land: &dyn Land) -> Camera {
        let att = Quat::from_heading_pitch_bank(self.yaw, self.pitch, 0.0);
        if inside {
            return Camera { eye: self.shown.pos + V3::UP * person::EYES, att, fov_y: deg(62.0), near: 0.1 };
        }
        let pivot = self.eye_at + V3::UP * 1.36;
        let mut eye = pivot - att.forward() * 4.65 + V3::UP * 0.22;
        eye.y = eye.y.max(land.height(eye.x, eye.z) + 0.4);
        Camera { eye, att, fov_y: deg(53.0), near: 0.15 }
    }
}

pub(super) fn can_board(pressed: bool, offered: bool, unchanged: bool) -> bool {
    pressed && offered && unchanged
}

pub(super) fn parked_press(pad: bool, stopped: bool, car: bool, down: bool) -> bool {
    pad && stopped && car && down
}

fn reserve_remote_down(car: bool, before: bool, after: bool) -> bool {
    car && (before || after)
}

pub(super) fn pedals_held(hand: &DeviceInput) -> bool {
    hand.triggers.iter().any(|&v| v > 0.05)
}

// Hold only this driver's car while browsing, waiting for a reply or
// releasing the pedals. Preserve the system pause button.
fn hold_car(hand: &mut DeviceInput) {
    hand.pressed &= button::MENU;
    hand.buttons = button::RB;
    hand.triggers = [0.;2];
    hand.left = [0.;2];
    hand.right = [0.;2];
}

pub(super) fn recall(input: &DeviceInput) -> bool {
    match Device::from_u32(input.device) {
        Device::Pad => input.pressed & button::LB != 0,
        Device::Remote => input.pressed & button::DOWN != 0,
        Device::Keyboard => input.keys_pressed & key::R != 0,
        _ => false,
    }
}

pub(super) fn action(input: &DeviceInput) -> bool {
    input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::ENTER != 0
}

pub(super) fn walker_frame(p: &Person, id: u32, time: f64) -> Frame {
    let player = JetFrame { id: JetId(id), side: Side::Player, kind: JetKind::Car, pos: p.pos, vel: p.vel,
        att: Quat::from_heading_pitch_bank(p.heading, 0.0, 0.0), tas: p.vel.length(), on_ground: true, ..Default::default() };
    Frame { time, player, ..Default::default() }
}

use crate::menu::Go;

// The arena, tug and ramp all run with the Alaska terrain still loaded.
const GAMES: &[Go] = &[
    Go::AirRace, Go::Tow, Go::Back,
    #[cfg(not(target_arch = "wasm32"))]
    Go::SpaceCoop,
    // The pass offers the opposite direction only after both arrive.
    Go::Drive,
    #[cfg(not(target_arch = "wasm32"))]
    Go::Lunar,
    #[cfg(not(target_arch = "wasm32"))]
    Go::Mars,
    #[cfg(not(target_arch = "wasm32"))]
    Go::Venus,
    #[cfg(not(target_arch = "wasm32"))]
    Go::Astronaut,
    #[cfg(not(target_arch = "wasm32"))]
    Go::GoldRun,
    Go::Marines, Go::Rally, Go::KartSprint, Go::Alyeska,
];

/// The result banner expires independently of the next available trip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Pass {
    #[default]
    Off,
    Climbing,
    Summit,
    Descending,
    Valley,
}

impl Pass {
    pub(super) fn arrived(self, done: [bool;2]) -> Self {
        match (self,done) {
            (Self::Climbing,[true,true]) => Self::Summit,
            (Self::Descending,[true,true]) => Self::Valley,
            _ => self,
        }
    }
}

#[derive(Default)]
pub(super) struct Invitations {
    pub(super) base: bool,
    pub(super) pass: Pass,
    browsing: [Option<usize>; 2],
    pub(super) release_pedals: [bool; 2],
    pub(super) crowded: [bool; 2],
    simultaneous: bool,
    offer: Option<(usize, Go)>,
    pub(super) connected: [bool; 2],
    pub(super) active: [bool; 2],
}

impl Invitations {
    pub(super) fn holds_driver(&self, seat: usize) -> bool {
        self.browsing[seat].is_some() || self.offer.is_some_and(|(from,_)| from == seat)
    }

    pub(super) fn open(&self) -> bool {
        self.offer.is_some() || self.browsing.iter().any(Option::is_some)
    }

    pub(super) fn offers_drive(&self) -> bool {
        self.base || matches!(self.pass,Pass::Summit | Pass::Valley)
    }

    pub(super) fn label(&self, game: Go) -> &'static str {
        match (game,self.pass) {
            (Go::Drive,Pass::Summit) => "HATCHER DOWNHILL",
            (Go::Drive,Pass::Valley) => "HATCHER CLIMB",
            _ => title(game),
        }
    }

    fn choices(&self) -> &'static [Go] {
        static ON_PASS: std::sync::LazyLock<Vec<Go>> = std::sync::LazyLock::new(||
            GAMES.iter().copied().filter(|game| !matches!(game,Go::Drive|Go::Marines)).chain([Go::Drive]).collect());
        if self.base { GAMES }
        // Append the return run so a finish never moves an open selection.
        else if self.pass != Pass::Off { &ON_PASS[..ON_PASS.len()-usize::from(!self.offers_drive())] }
        else { GAMES.split(|&g| g == Go::Drive).next().unwrap() }
    }

    pub(super) fn list(&self, seat: usize) -> Option<(&'static [Go], usize, bool)> {
        // A matching parked selection keeps its controls behind the reply prompt.
        if self.offer.is_some() { return None }
        Some((self.choices(), self.browsing[seat]?, self.simultaneous))
    }
}

// Only a confirmation from an open list is an ask. Nearby doors and
// controller presses used to open the list cannot agree to a game.
fn parked_confirm(browsing:bool,car:bool,stopped:bool,pressed:bool)->bool {
    browsing && car && stopped && pressed
}

fn agreed(asks:[bool;2],same:bool)->bool { asks == [true;2] && same }

// Resolve the whole frame before either hand can create an offer.
pub(super) fn sender(asks: [bool; 2]) -> Option<usize> {
    match asks {
        [true, false] => Some(0),
        [false, true] => Some(1),
        _ => None,
    }
}

#[derive(Debug)]
pub(super) enum Reply { Wait, Pass, Join }

// core/lean/Invitation.lean. Gas, brake, horn and getting out belong to the driver.
pub(super) fn reply(eligible: bool, withdraw: bool, decline: bool, accept: bool) -> Reply {
    if withdraw || decline { Reply::Pass }
    else if eligible && accept { Reply::Join }
    else { Reply::Wait }
}

// A lost partner closes the menu, but this frame's confirmation
// still belongs to the menu the player saw.
fn menu_owns_action(browsing: bool, offered: bool, sender: bool, walking: bool) -> bool {
    browsing || offered && (sender || walking)
}

fn allow_trip_shortcuts(before: bool, after: bool) -> bool {
    !before && !after
}

fn select_pass(base: bool, walking: bool, browsing: bool, pad_y: bool) -> bool {
    base && (walking || browsing) && pad_y
}

pub(super) fn show_partner(connected: [bool;2], free: bool, browsing: bool, offer: bool) -> bool {
    connected == [true;2] && free && !browsing && !offer
}

fn can_meet(walking: bool, other_walking: bool, stopped: bool, other_stopped: bool) -> bool {
    if walking { other_walking || other_stopped } else { !other_walking && stopped && other_stopped }
}

pub(super) fn keep_braking(latched: bool, invited: bool, moving: bool, held: bool) -> bool {
    held && (latched || invited && moving)
}

fn pass_meet(walking: bool, finished: bool, both_active: bool, behind: bool) -> bool {
    walking || finished || both_active && behind
}

fn catch_up(free: bool, eligible: bool, apart: bool, browsing: bool) -> bool {
    free && eligible && apart && browsing
}

#[test]
fn invitation_replies_match_lean() {
    let mut rows = String::new();
    for f in [false, true] {
        for w in [false, true] {
            for d in [false, true] {
                for a in [false, true] {
                    rows.push_str(&format!("{:?}\n", reply(f, w, d, a)));
                }
            }
        }
    }
    for first in [false, true] {
        for second in [false, true] {
            rows.push_str(&format!("{}\n", sender([first, second]).map_or(0, |i| i + 1)));
        }
    }
    for mask in 0..8 {
        let [first,second,same]=[4,2,1].map(|bit|mask & bit != 0);
        rows.push_str(&format!("{}\n",agreed([first,second],same)));
    }
    for mask in 0..16 {
        let [browsing,car,stopped,pressed]=[8,4,2,1].map(|bit|mask & bit != 0);
        rows.push_str(&format!("{}\n",parked_confirm(browsing,car,stopped,pressed)));
    }
    for mask in 0..8 {
        let [pressed, offered, unchanged] = [4,2,1].map(|bit|mask & bit != 0);
        rows.push_str(&format!("{}\n",can_board(pressed,offered,unchanged)));
    }
    for mask in 0..16 {
        let [pad, stopped, car, down] = [8,4,2,1].map(|bit|mask & bit != 0);
        rows.push_str(&format!("{}\n",parked_press(pad,stopped,car,down)));
    }
    for mask in 0..8 {
        let [car,before,after] = [4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n",reserve_remote_down(car,before,after)));
    }
    for mask in 0..32 {
        let [first,second,free,browsing,offer] = [16,8,4,2,1].map(|bit|mask & bit != 0);
        rows.push_str(&format!("{}\n",show_partner([first,second],free,browsing,offer)));
    }
    for mask in 0..16 {
        let [browsing, offered, sender, walking] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", menu_owns_action(browsing, offered, sender, walking)));
    }
    for mask in 0..4 {
        rows.push_str(&format!("{}\n", allow_trip_shortcuts(mask & 2 != 0, mask & 1 != 0)));
    }
    for mask in 0..16 {
        let [base, walking, browsing, pad_y] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", select_pass(base,walking,browsing,pad_y)));
    }
    for mask in 0..16 {
        let [free, parked, apart, browsing] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", catch_up(free,parked,apart,browsing)));
    }
    for mask in 0..16 {
        let [a,b,s,t] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", can_meet(a,b,s,t)));
    }
    for mask in 0..16 {
        let [latched,invited,moving,held] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", keep_braking(latched,invited,moving,held)));
    }
    for mask in 0..16 {
        let [walking,finished,both_active,behind] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", pass_meet(walking,finished,both_active,behind)));
    }
    for mask in 0..16 {
        let [paired,menu,free,at_stop] = [8,4,2,1].map(|bit| mask & bit != 0);
        rows.push_str(&format!("{}\n", doors::ski_invite(paired,menu,free,at_stop)));
    }
    assert_eq!(rows, include_str!("../../../../lean/vectors/invitation.txt"));
}

pub(super) fn title(game: Go) -> &'static str {
    match game {
        Go::Drive => "HATCHER PASS 4X4",
        Go::Rally => "HATCHER PASS RALLY",
        Go::Marines => "ROBOT MARINES",
        Go::KartSprint => "RUNWAY KARTS",
        Go::Alyeska => "ALYESKA SKI + BOARD",
        Go::AirRace => "AIR RACE",
        Go::Tow => "TOW A JET",
        Go::Back => "PARK A C-17",
        Go::SpaceCoop => "MINE RESCUE",
        Go::Lunar | Go::Mars | Go::Venus | Go::Astronaut => game.name(false),
        Go::GoldRun => "GOLD RUN",
        _ => unreachable!(),
    }
}

impl Wheels {
    // A split view bypasses the single camera frame. Keep HUD queries cheap
    // and add aircraft only when preparing a scene, relative to its own seat.
    pub(crate) fn scene_for(&self, pane: usize, map: &guns_render::guns_world::Map, missing: &[usize]) -> Frame {
        let mut frame = self.frame_for(pane);
        frame.others.extend(crate::land::parked(map, frame.player.pos, missing));
        frame
    }

    pub fn explore(land: &dyn Land) -> Self {
        let mut w = Self::open_world(land);
        w.world.as_mut().unwrap().games.base = true;
        w.explore.map_view = explore::MapView::Off;
        w.sky.hour = 16.0;
        w.get_out(land);
        w
    }

    pub(crate) fn return_label(&self) -> &'static str {
        if self.at_base() { "BACK TO BASE" }
        else if self.world.as_ref().is_some_and(|w| w.games.pass != Pass::Off) { "BACK TO HATCHER PASS" }
        else { "BACK TO EXPLORING" }
    }

    pub(crate) fn at_base(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.games.base)
    }

    /// Keep the controller and its traveller together, including a suspended return to base.
    pub(crate) fn play_solo(&mut self, seat: usize) {
        if let Some(m) = &mut self.marines { m.pair = false; m.rest(); return; }
        let Some(world) = &mut self.world else { return };
        self.snow_offer = None;
        self.explore.kart = None;
        if let Some(snow) = &mut self.winter { snow.keep_rider(seat); }
        let flying = world.air[1].is_some();
        world.air = [None, None];
        let second = world.companion.take().or(world.pilot_car.take());
        // Remember the other vehicle before promoting the remaining driver. Rejoin
        // creates a fresh car nearby, without reviving old throttle or steering.
        if let Some(other) = &second {
            world.parked_choice = Some(if seat == 1 { self.which } else { other.which });
        }
        if seat == 1 && let Some(c) = second {
            world.walk = c.walk;
            world.vessel = None;
            self.which = c.which;
            self.car = c.car;
            self.near = c.near;
            self.hands = c.hands;
            (self.before, self.now, self.shown) = (c.before, c.now, c.shown);
            (self.follow, self.inside, self.device) = (c.follow, c.inside, c.device);
            (self.motor, self.trail, self.loose) = (c.motor, c.trail, c.loose);
            (self.knock, self.wear, self.scuffs) = (c.knock, c.wear, c.scuffs);
            self.hooted = None;
            self.explore.navigation = self.explore.second_route.take();
            self.explore.sprint = self.explore.rival.take();
            self.explore.finish[0] = self.explore.finish[1];
            self.explore.notice = None;
            self.explore.refuelling = false;
            self.explore.map_view = if self.explore.navigation.is_some() {
                explore::MapView::Mini
            } else { explore::MapView::Off };
            // A solo pilot leaves the shared flight at their own parked car.
            if flying {
                self.car.vel = V3::ZERO;
                self.car.spin = V3::ZERO;
                let pose = Pose::of(&self.car);
                (self.before, self.now, self.shown) = (pose, pose, pose);
            }
        }
        world.joined = false;
        world.cut = true;
        world.save_dirty = true;
        world.games = Invitations { base: world.games.base, pass: world.games.pass, ..Default::default() };
        self.explore.second_route = None;
        self.explore.pass_arrivals = None;
        self.explore.rival = None;
        self.explore.finish[1] = None;
        self.hoots = false;
        self.rest();
    }

    pub fn invitation(&self) -> Option<(usize, Go)> {
        self.world.as_ref()?.games.offer
    }

    // Preview the action before opening Games. Only the open board may
    // consume the second button, which has other uses during free roam.
    pub(super) fn catch_up_tip(&self, seat: usize, device: Device) -> Option<&'static str> {
        let games = &self.world.as_ref()?.games;
        if device != Device::Pad || games.list(seat).is_some() || self.pad_hint(seat).is_some()
            || !self.catch_up_allowed(seat,true) { return None }
        Some(if self.walker_at(seat) { "X THEN RB TO CATCH UP" } else { "DOWN THEN X TO CATCH UP" })
    }

    pub(super) fn can_catch_up(&self, seat: usize) -> bool {
        self.catch_up_allowed(seat,self.world.as_ref().is_some_and(|w| w.games.list(seat).is_some()))
    }

    fn catch_up_allowed(&self, seat: usize, browsing: bool) -> bool {
        let Some(c) = self.companion() else { return false };
        let games = &self.world.as_ref().unwrap().games;
        let walking = [self.is_walking(),c.person().is_some()];
        let ex = &self.explore;
        let untracked = ex.navigation.is_none() && ex.second_route.is_none();
        let location = if games.base {
            untracked && ex.pass_arrivals.is_none()
        } else if games.pass != Pass::Off {
            let finished = matches!(games.pass,Pass::Summit | Pass::Valley) && untracked;
            let behind = ex.navigation.as_ref().zip(ex.second_route.as_ref()).and_then(|(a,b)| {
                let (p,q) = (self.car.pos,c.car.pos);
                a.lead([p.x,p.z],b,[q.x,q.z])
            }).is_some_and(|gap| (gap > 0) == (seat == 1));
            pass_meet(walking[seat],finished,ex.pass_arrivals==Some([false;2]),behind)
        } else { false };
        let free = location && games.connected == [true;2] && games.offer.is_none() && !games.simultaneous
            && self.winter.is_none() && self.craft().is_none() && self.wingman().is_none()
            && ex.map_view != explore::MapView::Full && ex.kart.is_none()
            && ex.sprint.is_none() && ex.rival.is_none();
        let stopped = [self.car.vel.length()<0.6,c.car.vel.length()<0.6];
        let eligible = can_meet(walking[seat],walking[1-seat],stopped[seat],stopped[1-seat]);
        let lead = self.person().map_or(self.car.pos,|p| p.pos);
        catch_up(free,eligible,(lead-c.position()).flat().length()>=15.,browsing)
    }

    pub(super) fn walker_at(&self, seat: usize) -> bool {
        if seat==0 { self.is_walking() } else { self.companion().is_some_and(|c|c.person().is_some()) }
    }

    fn meet_on_foot(&self, seat: usize, land: &dyn Land, traffic: &[Solid]) -> Option<Person> {
        let world = self.world.as_ref()?;
        let guest = self.companion()?;
        let (person,car,near) = if seat==0 { (guest.person(),&guest.car,&guest.near) }
            else { (self.person(),&self.car,&self.near) };
        let view = if seat==0 { guest.walk.yaw } else { world.walk.yaw };
        let (origin,h) = person.map_or_else(|| (car.floor(),car.att.forward().heading()),|p| (p.pos,view));
        let inside = if seat==0 { self.inside } else { guest.inside };
        let (s,c) = sin_cos(h);
        // Prefer the edge of the other walker's view. Keep both reserved cars clear.
        for (side,back) in [(1.4_f64,-1.8),(-1.4,-1.8),(2.4,0.),(-2.4,0.),(2.4,2.),(-2.4,2.),(0.,4.),(4.,0.),(-4.,0.)] {
            let p = origin + v3(c*side-s*back,0.,-s*side-c*back);
            let at = [p.x,p.z];
            let floor = near.footing(at,origin.y+0.6,land,None);
            if floor.normal.y<0.85 || (floor.height-origin.y).abs()>0.6 { continue }
            let blocked = near.solids.iter().chain(&self.parked).chain(traffic).copied()
                .chain(world.fleet.iter().map(Parked::solid)).chain([car_solid(&self.car),car_solid(&guest.car)])
                .any(|solid| solid.top > floor.height &&
                    Solid { half:solid.half.map(|r| r+person::ROUND+0.15),..solid }.holds(p).is_some());
            if !blocked {
                // A dead-centre partner would be hidden behind the arriving avatar.
                let offset = if inside { 0. } else { side.signum()*deg(26.) };
                let mut arrival = Person::at(at,(origin-p).heading()+offset,land);
                arrival.pos.y = floor.height;
                return Some(arrival)
            }
        }
        None
    }

    // Try the space just behind the partner first. Never fall back to an
    // occupied position, a different level of a bridge or a distant road.
    fn meeting_place(&self, seat: usize, land: &dyn Land, traffic: &[Solid]) -> Option<([f64;2],f64)> {
        let world = self.world.as_ref()?;
        let c = self.companion()?;
        let (lead,near) = if seat==0 { (&c.car,&c.near) } else { (&self.car,&self.near) };
        let clear = |at: [f64;2]| {
            let floor = near.footing(at,land.height(at[0],at[1]),land,None);
            if floor.normal.y<0.96 || (floor.height-lead.floor().y).abs()>1.5 { return false }
            let p = v3(at[0],floor.height,at[1]);
            !near.solids.iter().chain(&self.parked).chain(traffic).copied()
                .chain(world.fleet.iter().map(Parked::solid)).any(|solid| {
                    solid.top > floor.height && Solid { half: solid.half.map(|r| r+3.5), ..solid }.holds(p).is_some()
                })
        };
        if let Some(route) = [&self.explore.second_route,&self.explore.navigation][seat] {
            return route.behind([lead.pos.x,lead.pos.z],clear)
        }
        let heading = lead.att.forward().heading();
        let (s,c) = sin_cos(heading);
        for (back,side) in [(9.,0.),(9.,5.),(9.,-5.),(0.,8.),(0.,-8.),(13.,0.)] {
            let p = lead.pos + v3(c*side-s*back,0.,-s*side-c*back);
            let at = [p.x,p.z];
            if clear(at) { return Some((at,heading)) }
        }
        None
    }

    pub(crate) fn regroup(&mut self, all: &mut [Option<DeviceInput>; PLACES], land: &dyn Land, life: Option<&Life>, time: f64) {
        let [Some(a),Some(b),..] = *all else { return };
        let hands = [a,b];
        let Some(seat) = sender(hands.map(|h| h.device==Device::Pad as u32 && matches!(h.pressed,button::X|button::RB))) else { return };
        if !self.can_catch_up(seat) || hands[1-seat].pressed != 0 || hands[1-seat].keys_pressed != 0 { return }
        let walking = self.walker_at(seat);
        if walking != (hands[seat].pressed==button::RB) { return }
        let traffic = life.map(|l| going_by(l,time)).unwrap_or_default();
        if walking {
            let arrival = self.meet_on_foot(seat,land,&traffic);
            let world = self.world.as_mut().unwrap();
            let Some(person) = arrival else { world.games.crowded[seat] = true; return };
            let (walk,near) = if seat == 0 { (&mut world.walk,&mut self.near) } else {
                let guest = world.companion.as_mut().unwrap();
                (&mut guest.walk,&mut guest.near)
            };
            near.look(person.pos,land);
            walk.arrive(person);
            world.cut = true;
            world.games.browsing[seat] = None;
            let hand = all[seat].as_mut().unwrap();
            hand.pressed = 0;
            hand.buttons &= !button::RB;
            return
        }
        let Some((at,h)) = self.meeting_place(seat,land,&traffic) else {
            self.world.as_mut().unwrap().games.crowded[seat] = true;
            return
        };
        // Re-anchor just this seat. Its old cursor may be several bends away.
        if let Some(route) = [&self.explore.second_route,&self.explore.navigation][seat] {
            let mut resumed = route.clone();
            if resumed.update(at) { return }
            if seat==0 { self.explore.navigation = Some(resumed); }
            else { self.explore.second_route = Some(resumed); }
        }
        self.reset_driver(seat,at,h,land);
        let games = &mut self.world.as_mut().unwrap().games;
        games.browsing[seat] = None;
        let hand = all[seat].as_mut().unwrap();
        games.release_pedals[seat] = pedals_held(hand);
        // Keep the raw pedals for the release check in games().
        hand.pressed = 0;
        hand.buttons = button::RB;
    }

    pub(crate) fn games(&mut self, all: &mut [Option<DeviceInput>; PLACES]) -> Option<Go> {
        let games = &self.world.as_ref()?.games;
        let before = games.open();
        let offered = games.offer.is_some();
        let driving = [!self.is_walking(), self.companion().is_some_and(|c| c.person().is_none())];
        let cars = [driving[0] && self.craft().is_none(), driving[1]];
        // Read the physical pedals before hold_car supplies its synthetic handbrake.
        // Keep the controller present so the other player's list survives.
        let waiting = [0,1].map(|i| {
            let Some(hand) = &mut all[i] else { return false };
            let held = pedals_held(hand);
            let armed = games.release_pedals[i] || driving[i] && games.holds_driver(i);
            if games.release_pedals[i] && held { hold_car(hand); }
            crate::couch::wait_for_release(armed, true, held)
        });
        let result = self.read_games(all);
        let games = &mut self.world.as_mut()?.games;
        games.release_pedals = [0,1].map(|i| result.is_none() && waiting[i] && !games.holds_driver(i));
        for i in 0..2 {
            if games.browsing[i].is_none() { games.crowded[i] = false; }
        }
        // Read list navigation first. Routes and flight must not displace Games, even
        // on a simultaneous open, pass or disconnect. Remote Up still exits the car.
        if !allow_trip_shortcuts(before, games.open()) {
            for (seat, input) in all[..2].iter_mut().enumerate() {
                let Some(hand) = input else { continue };
                hand.keys_pressed &= !key::TAB;
                if hand.device == Device::Pad as u32 {
                    hand.pressed &= !(button::UP | button::B);
                } else if hand.device == Device::Remote as u32 {
                    if seat == 0 && driving[0] { hand.pressed &= !button::RIGHT; }
                    // An early reply, withdrawal or disconnect must not send
                    // the driver back to the road beneath the invitation.
                    if reserve_remote_down(cars[seat], offered, games.offer.is_some()) {
                        hand.pressed &= !button::DOWN;
                    }
                }
            }
        }
        result
    }

    fn read_games(&mut self, all: &mut [Option<DeviceInput>; PLACES]) -> Option<Go> {
        if self.winter.is_some() || self.explore.kart.is_some() || self.wingman().is_some() || (!self.is_walking() && self.explore.map_view == explore::MapView::Full) {
            let games = &mut self.world.as_mut()?.games;
            // The HUD can switch back to driving later in this same frame.
            *games = Invitations { base: games.base, pass: games.pass, connected: [all[0].is_some(), all[1].is_some()], ..Default::default() };
            return None;
        }
        let walking = [self.is_walking(), self.companion().is_some_and(|c| c.person().is_some())];
        let car = [!walking[0] && self.craft().is_none(), !walking[1] && self.companion().is_some()];
        let paired = all[0].is_some() && all[1].is_some();
        let knocks = [0, 1].map(|i| all[i].and_then(|hand| self.knocks(i, &hand, paired)));
        let stopped = [self.car.vel.length() < 0.6, self.companion().is_some_and(|c| c.car.vel.length() < 0.6)];
        let solo = self.panes() == 1;
        let games = &mut self.world.as_mut()?.games;
        // LB and remote Down immediately recall a car. Keep the old same-frame
        // combinations, but advertise modifiers a walker can actually hold.
        let beaches = |i:DeviceInput| i.keys_pressed & key::T != 0
            || (i.pressed & button::Y != 0 && (i.buttons & button::LB != 0
                || i.device == Device::Pad as u32 && i.triggers[0]>0.5))
            || (i.device == Device::Remote as u32 && i.buttons & (button::LEFT|button::DOWN) != 0
                && i.pressed & button::PLAY_PAUSE != 0);
        let mountain = |i: DeviceInput| i.device == Device::Pad as u32 && i.pressed & button::Y != 0;
        let consume = |i: &mut DeviceInput| {
            let mask = button::A | button::CLICK | button::PLAY_PAUSE | button::X | button::B | button::LB | button::DOWN;
            i.pressed &= !mask;
            i.buttons &= !mask;
            i.keys_pressed &= !(key::ENTER | key::G | key::R | key::SPACE);
        };
        let [Some(first), Some(second), ..] = *all else {
            for (seat, input) in all[..2].iter_mut().enumerate() {
                let Some(hand) = input else { continue };
                let sender = games.offer.is_some_and(|(from, _)| from == seat);
                if menu_owns_action(games.browsing[seat].is_some(), games.offer.is_some(), sender, walking[seat]) {
                    if walking[seat] { consume(hand); } else { hold_car(hand); }
                } else if games.offer.is_some() && hand.device == Device::Pad as u32 {
                    // An invited driver still controls the car, including A to get out.
                    hand.pressed &= !button::B;
                    hand.buttons &= !button::B;
                    if stopped[seat] && car[seat] {
                        hand.pressed &= !button::DOWN;
                        hand.buttons &= !button::DOWN;
                    }
                }
            }
            *games = Invitations { base: games.base, pass: games.pass, connected: [all[0].is_some(), all[1].is_some()], ..Default::default() };
            // A disconnected partner still owns their seat. Never turn a pending
            // invitation into a solo flight when their controller drops.
            if solo && games.base && walking[0] && all[0].is_some_and(beaches) { return Some(Go::Marines); }
            if solo && games.base && walking[0] && all[0].is_some_and(mountain) { return Some(Go::Drive); }
            if solo && games.base && walking[0] && all[0].is_some_and(|i| {
                i.pressed & (button::X | button::PLAY_PAUSE) != 0 || i.keys_pressed & key::G != 0
            }) { return Some(Go::KnikArm); }
            return None;
        };
        games.connected = [true; 2];
        let hands = [first, second];
        games.active = hands.map(|i| crate::couch::in_use(&i));
        let offered = games.offer.is_some();
        let shortcut = |seat: usize| {
            let hand = hands[seat];
            let enabled = hand.device == Device::Pad as u32 || offered && hand.device == Device::Remote as u32;
            parked_press(enabled, stopped[seat], car[seat], hand.pressed & button::DOWN != 0)
        };
        let more = |i: DeviceInput| i.pressed & (button::X | button::PLAY_PAUSE) != 0 || i.keys_pressed & key::G != 0;
        let cancel = |i: DeviceInput| i.pressed & button::B != 0;
        let landing = [0,1].map(|i| games.base && walking[i] && beaches(hands[i]));
        if let Some((from, game)) = games.offer {
            let guest = 1 - from;
            // The remote's Play is part of the chord, not a separate pass.
            let matching = game == Go::Marines && landing[guest];
            let pass = |i| cancel(i) || more(i);
            if walking[from] { consume(all[from].as_mut().unwrap()); }
            else { hold_car(all[from].as_mut().unwrap()); }
            // The remote ring steers until parked. Only a fresh click can
            // pass. Keep Play available to hold the car on the brake.
            let hand = all[guest].as_mut().unwrap();
            let decline = if walking[guest] {
                consume(hand);
                cancel(hands[guest]) || (!matching && more(hands[guest]))
            } else if hand.device == Device::Pad as u32 && cancel(*hand) {
                hand.pressed &= !button::B;
                hand.buttons &= !button::B;
                true
            } else if parked_press(hand.device == Device::Remote as u32, stopped[guest],
                car[guest], hand.pressed & button::LEFT != 0) {
                hand.pressed &= !(button::LEFT | button::UP | button::CLICK);
                hand.left = [0.; 2];
                true
            } else { false };
            // Both drivers already chose the same game. Keep the second
            // driver's A on that choice even if it arrives a frame later.
            let confirming = games.browsing[guest].is_some();
            let join_here = parked_confirm(confirming,car[guest],stopped[guest],action(&hands[guest]))
                || (!confirming && shortcut(guest));
            if confirming || join_here {
                // A remote has no RB handbrake. A simultaneous cancellation
                // must not interrupt the driver's ongoing Play brake.
                let play = hand.buttons & button::PLAY_PAUSE;
                hold_car(hand);
                if hand.device == Device::Remote as u32 { hand.buttons |= play; }
            }
            let withdraw = (confirming && (!car[guest] || !stopped[guest])) ||
                if walking[from] { pass(hands[from]) } else { cancel(hands[from]) || !stopped[from] };
            let accept = matching || join_here || walking[guest] && action(&hands[guest]);
            match reply(walking[guest] || join_here, withdraw, decline, accept) {
                Reply::Wait => {}
                result @ (Reply::Pass | Reply::Join) => {
                    games.offer = None;
                    games.browsing = [None;2];
                    if matches!(result,Reply::Join) { return Some(game); }
                }
            }
            return None;
        }
        let was_open = games.open();
        // Knocking at a door asks the other to come in. Both at once is a yes.
        if !was_open {
            if knocks[0].is_some() && knocks[0] == knocks[1] { return knocks[0]; }
            if let Some(from) = (0..2).find(|&i| knocks[i].is_some()) {
                games.offer = knocks[from].map(|game| (from, game));
                for seat in [from, 1 - from] {
                    let hand = all[seat].as_mut().unwrap();
                    if walking[seat] { consume(hand); } else if seat == from { hold_car(hand); }
                }
                return None;
            }
        }
        let drive = games.offers_drive();
        let choices = games.choices();
        let count = choices.len();
        let initial = if drive && !games.base { count - 1 } else { 0 };
        let mut asks = [false; 2];
        let directions = button::UP | button::DOWN | button::LEFT | button::RIGHT;
        for (seat, input) in hands.into_iter().enumerate() {
            if landing[seat] {
                // Don't also interpret Y as Hatcher Pass or Play as list navigation.
                let hand = all[seat].as_mut().unwrap();
                consume(hand);
                hand.pressed &= !button::Y;
                hand.keys_pressed &= !key::T;
                continue;
            }
            if !walking[seat] {
                if games.browsing[seat].is_none() {
                    if shortcut(seat) {
                        games.browsing[seat] = Some(initial);
                        games.simultaneous = false;
                        hold_car(all[seat].as_mut().unwrap());
                    }
                    continue;
                }
                if !stopped[seat] || !car[seat] {
                    games.browsing[seat] = None;
                    games.simultaneous = false;
                    continue;
                }
            }
            let pick = &mut games.browsing[seat];
            let navigation = input.device == Device::Pad as u32 && input.pressed & directions != 0;
            if more(input) || cancel(input) || mountain(input) || navigation { games.simultaneous = false; }
            if select_pass(drive, walking[seat], pick.is_some(), mountain(input)) {
                *pick = choices.iter().position(|&g| g == Go::Drive);
            } else if walking[seat] && more(input) {
                *pick = match *pick {
                    None => Some(initial),
                    Some(n) => {
                        let next = (n+1) % count;
                        (next != initial).then_some(next)
                    }
                };
            } else if pick.is_none() {
                continue;
            } else if cancel(input) {
                *pick = None;
            } else if navigation {
                let delta = if input.pressed & (button::LEFT | button::UP) != 0 { count - 1 } else { 1 };
                *pick = Some((pick.unwrap() + delta) % count);
            } else if action(&input) {
                asks[seat] = true;
            }
            let hand = all[seat].as_mut().unwrap();
            if walking[seat] { consume(hand); } else { hold_car(hand); }
            if navigation {
                hand.pressed &= !directions;
                hand.buttons &= !directions;
            }
        }
        // Both lists have now had a chance to open, close or confirm.
        if allow_trip_shortcuts(was_open, games.open()) {
            if agreed(landing,true) { return Some(Go::Marines); }
            if let Some(from) = sender(landing) {
                games.offer = Some((from,Go::Marines));
                if walking[1-from] { consume(all[1-from].as_mut().unwrap()); }
                return None;
            }
        }
        if agreed(asks,games.browsing[0] == games.browsing[1]) {
            let game=choices[games.browsing[0].unwrap()];
            games.browsing=[None;2];
            games.simultaneous=false;
            return Some(game);
        }
        if let Some(from) = sender(asks) {
            let guest = 1-from;
            games.offer = Some((from, choices[games.browsing[from].unwrap()]));
            if walking[guest] || games.browsing[guest] != games.browsing[from] {
                games.browsing[guest] = None;
            }
            games.browsing[from] = None;
            games.simultaneous = false;
            // A simultaneous boarding press cannot join or get into a nearby car.
            if walking[1-from] { consume(all[1-from].as_mut().unwrap()); }
        } else if asks == [true; 2] {
            games.simultaneous = true;
        }
        None
    }

    // Only label a stationary, reserved car within the same reach as boarding.
    // A real boarding prompt, invitation or controller recovery takes priority.
    fn beside_partner_car(&self, seat: usize) -> bool {
        let Some(other) = self.companion() else { return false };
        let (walker, car) = if seat == 0 { (self.person(), &other.car) } else { (other.person(), &self.car) };
        car.vel.length() < 0.6 && walker.is_some_and(|p| reach_box(car_solid(car)).holds(p.pos).is_some())
    }

    pub(super) fn hint(&self, seat: usize, device: Device, walking: bool, car: Option<&str>) -> String {
        let games = &self.world.as_ref().unwrap().games;
        let (more, yes, exit) = match device {
            Device::Remote => ("PLAY", "CLICK", "UP"),
            Device::Keyboard => ("G", "ENTER", "ENTER"),
            _ => ("X", "A", "A"),
        };
        if let Some(hint) = self.pad_hint(seat) { return hint.into() }
        if !games.connected[seat] { return "PRESS TO REJOIN".into() }
        if let Some((from, game)) = games.offer {
            if !walking {
                if from == seat { return format!("{}   B CANCEL", games.label(game)); }
                let reverse = if seat == 0 { self.hands.back } else { self.companion().is_some_and(|c| c.hands.back) };
                let step = if games.browsing[seat].is_some() { "A JOIN".into() }
                    else if car.is_some() && matches!(device, Device::Pad | Device::Remote) { "DOWN JOIN".into() }
                    else if car.is_some() { format!("{exit} {}", self.way_out(seat)) }
                    else if device == Device::Remote { "PLAY BRAKE".into() }
                    else if device == Device::Keyboard { if reverse { "W BRAKE" } else { "S BRAKE" }.into() }
                    else if reverse { "RT BRAKE".into() } else { "LT BRAKE".into() };
                let decline = match device {
                    Device::Pad => "   B PASS",
                    Device::Remote if car.is_some() => "   LEFT PASS",
                    _ => "",
                };
                return format!("{}?   {step}{decline}", games.label(game));
            }
            let back = if device == Device::Pad { "B" } else { more };
            return if from == seat {
                format!("{}   {back} CANCEL", games.label(game))
            } else {
                format!("{}   {yes} JOIN   {back} PASS", games.label(game))
            };
        }
        if games.browsing[seat].is_some() {
            if device == Device::Pad { return "D-PAD SELECT   A INVITE   B BACK".into(); }
            return format!("{more} NEXT    {yes} ASK");
        }
        if !walking {
            if device==Device::Remote && car.is_some() {
                return format!("CLICK GO   PLAY BRAKE   UP {}", self.way_out(seat));
            }
            return car.map_or_else(String::new, |_| format!("{exit} {}", self.way_out(seat)));
        }
        let mut hint = match car {
            Some(label) => format!("{yes} {label}"),
            None if self.beside_partner_car(seat) => format!("P{} CAR", 2-seat),
            None => String::new(),
        };
        if self.nearby_car(seat).is_none_or(|(target,_)|target!=Target::Current) {
            let back = match device { Device::Remote => "DOWN", Device::Keyboard => "R", _ => "LB" };
            if !hint.is_empty() { hint.push_str("   "); }
            hint.push_str(&format!("{back} MY CAR"));
        }
        if games.connected[1 - seat] && self.wingman().is_none() {
            if !hint.is_empty() { hint.push_str("   "); }
            hint.push_str(&format!("{more} GAMES"));
            if games.offers_drive() && device == Device::Pad { hint.push_str("   Y 4X4"); }
        }
        hint
    }
}

#[test]
fn a_finish_preserves_an_open_list_and_offers_the_other_direction_next_time() {
    for (leg,name) in [(Pass::Climbing,"HATCHER DOWNHILL"),(Pass::Descending,"HATCHER CLIMB")] {
        let mut games = Invitations { pass:leg, ..Default::default() };
        let before = games.choices();
        assert!(!before.contains(&Go::Drive));
        games.pass = leg.arrived([true,false]);
        assert!(!games.offers_drive());
        games.pass = leg.arrived([true,true]);
        assert_eq!(&games.choices()[..before.len()],before);
        assert_eq!(games.choices().last(),Some(&Go::Drive));
        assert_eq!(games.label(Go::Drive),name);
    }
}

#[test]
fn pass_prompts_follow_the_controller_and_the_drivers_speed() {
    let mut w = Wheels::explore(&crate::Plain);
    w.add_second_player(&crate::Plain);
    for host in 0..2 {
        let guest = 1-host;
        let games = &mut w.world.as_mut().unwrap().games;
        games.connected = [true;2];
        games.offer = Some((host,Go::Drive));
        let hint = |seat, device, walking, car| w.hint(seat,device,walking,car);
        for walking in [true,false] {
            assert_eq!(hint(host, Device::Pad, walking, None),"HATCHER PASS 4X4   B CANCEL");
        }
        assert_eq!(hint(guest,Device::Pad,true,None),"HATCHER PASS 4X4   A JOIN   B PASS");
        assert_eq!(hint(guest,Device::Pad,false,None),"HATCHER PASS 4X4?   LT BRAKE   B PASS");
        assert_eq!(hint(guest,Device::Pad,false,Some("GET OUT")),"HATCHER PASS 4X4?   DOWN JOIN   B PASS");
        assert_eq!(hint(guest,Device::Remote,false,Some("GET OUT")),"HATCHER PASS 4X4?   DOWN JOIN   LEFT PASS");
        assert_eq!(hint(guest,Device::Remote,true,None),"HATCHER PASS 4X4   CLICK JOIN   PLAY PASS");
        assert_eq!(hint(guest,Device::Keyboard,true,None),"HATCHER PASS 4X4   ENTER JOIN   G PASS");
        let back = |w: &mut Wheels, value| {
            if guest == 0 { w.hands.back = value }
            else { w.world.as_mut().unwrap().companion.as_mut().unwrap().hands.back = value }
        };
        assert_eq!(hint(guest,Device::Keyboard,false,None),"HATCHER PASS 4X4?   S BRAKE");
        back(&mut w,true);
        assert_eq!(w.hint(guest,Device::Keyboard,false,None),"HATCHER PASS 4X4?   W BRAKE");
        assert_eq!(w.hint(guest,Device::Remote,false,None),"HATCHER PASS 4X4?   PLAY BRAKE");
        assert_eq!(w.hint(guest,Device::Pad,false,None),"HATCHER PASS 4X4?   RT BRAKE   B PASS");
        back(&mut w,false);
        let games = &mut w.world.as_mut().unwrap().games;
        games.browsing[guest]=games.choices().iter().position(|&g|g==Go::Drive);
        assert!(games.list(guest).is_none());
        assert_eq!(w.hint(guest,Device::Pad,false,Some("GET OUT")),"HATCHER PASS 4X4?   A JOIN   B PASS");
        w.world.as_mut().unwrap().games.browsing[guest]=None;
    }
}

#[test]
fn pass_regroup_uses_the_leaders_bend_and_moves_only_the_trailing_car() {
    use super::navigation::Navigation;
    for seat in 0..2 {
        let leader = 1-seat;
        let mut w = Wheels::open_world(&crate::Plain);
        w.add_second_player(&crate::Plain);
        let start = [1000.,1000.];
        let ahead = [1000.,1440.];
        let mut far = Navigation::from_path((0..151).map(|i| [1000.,1000.+4.*i as f64]).collect()).unwrap();
        let near = far.clone();
        for i in 1..=110 { far.update([1000.,1000.+4.*i as f64]); }
        w.reset_driver(seat,start,0.,&crate::Plain);
        w.reset_driver(leader,ahead,0.,&crate::Plain);
        let [a,b] = if seat==0 { [near,far] } else { [far,near] };
        w.explore.navigation = Some(a);
        w.explore.second_route = Some(b);
        w.explore.pass_arrivals = Some([false;2]);
        let games = &mut w.world.as_mut().unwrap().games;
        games.pass = Pass::Descending;
        games.connected = [true;2];
        assert_eq!(w.catch_up_tip(seat,Device::Pad),Some("DOWN THEN X TO CATCH UP"));
        assert_eq!(w.catch_up_tip(leader,Device::Pad),None);
        assert!(!w.can_catch_up(seat));
        w.world.as_mut().unwrap().games.browsing = [Some(0);2];
        assert_eq!(w.catch_up_tip(seat,Device::Pad),None);
        let mut arrived = [false;2];
        arrived[leader] = true;
        w.explore.pass_arrivals = Some(arrived);
        assert!(!w.can_catch_up(seat));
        w.explore.pass_arrivals = Some([false;2]);
        assert!(w.can_catch_up(seat));
        assert!(!w.can_catch_up(leader));
        assert!(w.meeting_place(seat,&crate::Plain,&[Solid::post(ahead,25.)]).is_none());
        let mut hands = [None;PLACES];
        for (i,hand) in hands[..2].iter_mut().enumerate() {
            *hand = Some(DeviceInput { device:Device::Pad as u32, pressed:if i==seat {button::X} else {0}, ..Default::default() });
        }
        w.regroup(&mut hands,&crate::Plain,None,0.);
        let at = [w.car.pos,w.companion().unwrap().car.pos];
        assert_eq!([at[leader].x,at[leader].z],ahead);
        assert_eq!([at[seat].x,at[seat].z],[1000.,1428.]);
        w.race_tick();
        assert!(!w.off_pass(seat));
        assert_eq!(w.road_distances()[seat],Some(172.));
        assert_eq!(w.road_distances()[leader],Some(160.));
        assert_eq!(w.pass_arrivals(),Some([false;2]));
        assert!(w.world.as_ref().unwrap().games.list(leader).is_some());
    }
}

#[test]
fn catch_up_checks_traffic_and_refuses_an_occupied_destination() {
    let mut w = Wheels::open_world(&crate::Plain);
    w.add_second_player(&crate::Plain);
    w.stand([1000.,1000.],0.,&crate::Plain);
    let games = &mut w.world.as_mut().unwrap().games;
    games.base = true;
    games.connected = [true;2];
    assert_eq!(w.catch_up_tip(1,Device::Pad),Some("DOWN THEN X TO CATCH UP"));
    assert_eq!(w.catch_up_tip(1,Device::Remote),None);
    assert_eq!(w.catch_up_tip(1,Device::Keyboard),None);
    w.car.vel = V3::RIGHT;
    assert_eq!(w.catch_up_tip(1,Device::Pad),None);
    w.car.vel = V3::ZERO;
    w.world.as_mut().unwrap().games.release_pedals[1] = true;
    assert_eq!(w.catch_up_tip(1,Device::Pad),None);
    w.world.as_mut().unwrap().games.release_pedals[1] = false;
    w.world.as_mut().unwrap().games.browsing[1] = Some(0);
    assert!(w.can_catch_up(1));
    let (at,_) = w.meeting_place(1,&crate::Plain,&[]).unwrap();
    let (other,_) = w.meeting_place(1,&crate::Plain,&[Solid::post(at,1.)]).unwrap();
    assert_ne!(at,other);
    assert!(w.meeting_place(1,&crate::Plain,&[Solid::post([1000.,1000.],20.)]).is_none());
    w.car.vel = V3::RIGHT;
    assert!(!w.can_catch_up(1));
    w.car.vel = V3::ZERO;
    w.world.as_mut().unwrap().games.connected[0] = false;
    assert!(!w.can_catch_up(1));
    let games = &mut w.world.as_mut().unwrap().games;
    games.connected[0] = true;
    games.browsing[1] = None;
    let exit = DeviceInput { device:Device::Pad as u32, pressed:button::A, ..Default::default() };
    w.read_second(&exit,&crate::Plain,0.);
    assert_eq!(w.catch_up_tip(1,Device::Pad),Some("X THEN RB TO CATCH UP"));
    assert_eq!(w.catch_up_tip(0,Device::Pad),None);
}

#[test]
fn a_walker_keeps_vehicle_controls_but_cannot_invite_an_airborne_partner() {
    let mut w = Wheels::explore(&crate::Plain);
    w.add_second_player(&crate::Plain);
    let pad = |pressed| DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() };
    w.read_second(&pad(button::A), &crate::Plain, 0.);
    w.read_second(&pad(button::UP), &crate::Plain, 0.);
    assert!(w.is_walking() && w.wingman().is_some());
    let mut inputs = [None; PLACES];
    inputs[0] = Some(pad(button::X));
    inputs[1] = Some(pad(0));
    assert!(w.games(&mut inputs).is_none());
    for (device, key) in [(Device::Pad,"A"), (Device::Remote,"CLICK"), (Device::Keyboard,"ENTER")] {
        assert_eq!(w.hint(0, device, true, Some("DRIVE")), format!("{key} DRIVE"));
    }
    w.read_second(&pad(button::UP), &crate::Plain, 0.);
    assert!(w.hint(0, Device::Pad, true, w.prompt()).contains("X GAMES"));
}

#[test]
fn jet_return_only_prompts_the_missing_controller() {
    let pad = DeviceInput { device: Device::Pad as u32, ..Default::default() };
    let up = DeviceInput { pressed: button::UP, ..pad };
    for first in [Some(pad), None] {
        let mut w = Wheels::open_world(&crate::Plain);
        w.world.as_mut().unwrap().games.base = true;
        w.add_second_player(&crate::Plain);
        w.read_second(&up, &crate::Plain, 0.);
        assert!(w.wingman().is_some());
        let mut inputs = [None; PLACES];
        inputs[0] = first;
        inputs[1] = Some(up);
        assert!(w.games(&mut inputs).is_none());
        w.read_second(&up, &crate::Plain, 0.);
        assert!(w.companion().is_some());
        for seat in 0..2 {
            assert_eq!(w.hint(seat, Device::Pad, false, None) == "PRESS TO REJOIN",
                seat == 0 && first.is_none());
        }
    }
}

#[test]
fn road_lights_follow_occupied_vehicles_through_an_airfield_flight() {
    let mut w = Wheels::explore(&crate::Plain);
    w.add_second_player(&crate::Plain);
    assert_eq!(w.road_lights(), [None, None]);
    w.get_in(&crate::Plain,&DeviceInput::default());
    let pickup = w.road_lights()[0].expect("driver at the wheel");
    assert_eq!(w.road_lights(), [Some(pickup), None]);
    let pad = |pressed| DeviceInput { device: Device::Pad as u32, pressed, buttons: pressed, ..Default::default() };
    w.read_second(&pad(button::A), &crate::Plain, 0.);
    w.world.as_mut().unwrap().companion.as_mut().unwrap().car.pressure = 0.75;
    let pair = w.road_lights();
    assert_eq!(pair[0].unwrap().2[3],0.);
    assert_eq!(pair[1].unwrap().2[3],0.75);
    assert!(pair[1].unwrap().2[2] < 0.);
    assert_ne!(pair[1].expect("second driver").0, pickup.0);
    w.read_second(&pad(button::R3), &crate::Plain, 0.);
    assert_eq!(w.road_lights(), pair);
    w.read_second(&pad(button::UP), &crate::Plain, 0.);
    assert_eq!(w.road_lights(), [Some(pickup), None]);
    w.read_second(&pad(button::UP), &crate::Plain, 0.);
    assert_eq!(w.road_lights(), pair);
    w.get_out(&crate::Plain);
    assert_eq!(w.road_lights(), [None, pair[1]]);
}

#[test]
fn walkers_find_their_own_car_beside_either_reserved_vehicle() {
    for seat in 0..2 {
        let mut w = Wheels::explore(&crate::Plain);
        w.add_second_player(&crate::Plain);
        let at = if seat == 0 { w.companion().unwrap().car.pos } else { w.car.pos };
        let world = w.world.as_mut().unwrap();
        world.games.connected = [true; 2];
        let walk = if seat == 0 { &mut world.walk } else { &mut world.companion.as_mut().unwrap().walk };
        walk.person.as_mut().unwrap().pos = at;
        assert!(w.nearby_car(seat).is_none());
        for (device,key) in [(Device::Pad,"LB"),(Device::Keyboard,"R"),(Device::Remote,"DOWN")] {
            assert!(w.hint(seat,device,true,None).starts_with(&format!("P{} CAR   {key} MY CAR",2-seat)));
        }
        assert!(w.hint(seat,Device::Pad,true,Some("DRIVE TUG")).starts_with("A DRIVE TUG"));
        let car = if seat == 0 { &mut w.world.as_mut().unwrap().companion.as_mut().unwrap().car } else { &mut w.car };
        car.vel = v3(2.,0.,0.);
        assert!(w.hint(seat,Device::Pad,true,None).starts_with("LB MY CAR"));
    }
}

#[test]
fn parked_cars_are_shared_but_a_single_press_never_claims_a_replacement() {
    for same in [false,true] {
        let mut w = Wheels::explore(&crate::Plain);
        w.add_second_player(&crate::Plain);
        let start = w.car.pos;
        let world = w.world.as_mut().unwrap();
        let car = |i:usize| world.fleet[i].car.pos;
        let first = car(0);
        let second = car(if same {0} else {1});
        world.walk.person.as_mut().unwrap().pos = first;
        let c = world.companion.as_mut().unwrap();
        c.walk.person.as_mut().unwrap().pos = second;
        let guest = c.car.pos;
        assert_eq!(w.nearby_car(1).unwrap().0,Target::Fleet(if same {0} else {1}));
        let mut party = [None;PLACES];
        let pad = |pressed|Some(DeviceInput {device:Device::Pad as u32,pressed,..Default::default()});
        party[0] = pad(button::A);
        party[1] = pad(button::A);
        w.read_all(&party,1920.,None,&crate::Plain,0.);
        assert_eq!(w.car.pos,first);
        assert_eq!(w.world.as_ref().unwrap().fleet[0].car.pos,start);
        let c = w.companion().unwrap();
        assert_eq!(c.person().is_some(),same);
        assert_eq!(c.car.pos,if same {guest} else {second});
        if !same { assert_eq!(w.world.as_ref().unwrap().fleet[1].car.pos,guest); }
        party[0] = pad(0);
        party[1] = pad(button::LB);
        if same {
            w.world.as_mut().unwrap().games.connected = [true; 2];
            assert!(w.hint(1,Device::Pad,true,None).starts_with("P1 CAR   LB MY CAR"));
            w.read_all(&party,1920.,None,&crate::Plain,0.);
            assert!(w.companion().unwrap().person().is_none());
            assert_eq!(w.companion().unwrap().car.pos,guest);
        }
    }
}

#[test]
fn split_ramp_shows_the_same_aircraft_as_the_collision_world() {
    let mut w = Wheels::explore(&crate::Plain);
    w.add_second_player(&crate::Plain);
    let away = [1, 8];
    let solids = parked_without(&away);
    for pane in 0..2 {
        let scene = w.scene_for(pane, &maps::ALASKA, &away);
        assert_eq!(scene.others.len(), base::PARKED.len() - away.len());
        for jet in &scene.others {
            assert!(solids.iter().any(|s| s.who == jet.id.0));
        }
    }
    w.world.as_mut().unwrap().walk.person.as_mut().unwrap().pos = V3::ZERO;
    assert!(w.scene_for(0, &maps::ALASKA, &away).others.is_empty());
    assert!(!w.scene_for(1, &maps::ALASKA, &away).others.is_empty());
}
