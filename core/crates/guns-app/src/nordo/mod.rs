//! Two jets, one radio. Whoever has none talks with his hands, and so does whoever answers him.

pub mod guest;
pub mod hand;
pub mod home;
pub mod press;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod signs;
pub mod talk;

use crate::couch::PLACES;
use crate::glass::Glass;
use crate::hands::Order;
use crate::land::Land;
use crate::runway::Runway;
use guest::Guest;
use guns_core::math::{asin, atan2};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, button, key, v3};
use guns_render::Camera;
use guns_render::land::Visitor;
use hand::Keys;
use home::{Home, Leg};
use page::Seats;
use press::Press;
use signs::{Sign, signer};
use talk::{Role, Said, Talk, Turn};

/// The front seat, in body axes.
const EYE: V3 = v3(0.0, 0.93, 3.62);
/// The two jets and the two pilots, by role.
const JETS: [u32; 2] = [60, 61];
const PILOTS: [u32; 2] = [62, 63];

/// Where the two of them are: the one with no radio, and his leader.
pub type Places = [(V3, Quat); 2];

fn eye((pos, att): (V3, Quat)) -> V3 {
    pos + att.rotate(EYE)
}

/// Which way one looks to see the other, right and up from ahead, radians.
fn towards(from: (V3, Quat), to: (V3, Quat)) -> [f64; 2] {
    let way = from.1.unrotate(eye(to) - eye(from)).unit_or(V3::FORWARD);
    [atan2(way.x, way.z), asin(way.y)]
}

/// Where it is looked at from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shot {
    /// Closely at one of them, by the other.
    Close(Role),
    /// Both, from ahead of them.
    Both,
    /// From behind the one with no radio, with his leader in the picture.
    Behind,
    /// From beside the runway.
    Runway,
}

pub struct Nordo {
    pub talk: Talk,
    pub home: Home,
    /// Who has which seat, by their places on the couch. Nobody is the game.
    pub seats: [Option<usize>; 2],
    people: [bool; PLACES],
    here: [bool; PLACES],
    devices: [Device; PLACES],
    guests: [Guest; 2],
    press: [Press; PLACES],
    keys: [Keys; PLACES],
    sticks: [[f64; 2]; PLACES],
    /// Seconds since the leader began to show him the runway.
    showing: Option<f64>,
    done: bool,
    round: u64,
    shot: Shot,
    cut: bool,
    pub visitors: Vec<Visitor>,
    runway: Runway,
}

impl Nordo {
    /// The first person has no radio, and the game leads until somebody else does.
    pub fn new(land: &dyn Land, round: u64, seats: [Option<usize>; 2]) -> Nordo {
        let runway = land.runway().unwrap_or(Runway { threshold: V3::UP * land.height(0.0, 0.0), heading: 0.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 });
        Nordo {
            talk: Talk::new(round),
            home: Home::new(runway, round),
            seats,
            people: [true, false, false, false],
            here: [true, false, false, false],
            devices: [Device::None; PLACES],
            guests: [0, 1].map(|role| Guest::ordinary(role, round)),
            press: Default::default(),
            keys: Default::default(),
            sticks: Default::default(),
            showing: None,
            done: false,
            round,
            shot: Shot::Behind,
            cut: true,
            visitors: Vec::new(),
            runway,
        }
    }

    /// Another conversation, with the seats the other way round. A third person takes the place of whoever led.
    fn next(&mut self, land: &dyn Land) {
        let [none, lead] = self.seats;
        let waits = (0..PLACES).find(|i| self.people[*i] && !self.seats.contains(&Some(*i)));
        self.renew(land, self.round + 1, [lead, waits.or(none)]);
    }

    fn renew(&mut self, land: &dyn Land, round: u64, seats: [Option<usize>; 2]) {
        *self = Nordo { people: self.people, here: self.here, devices: self.devices, press: self.press.clone(), ..Nordo::new(land, round, seats) };
    }

    /// The same round from its beginning.
    pub fn again(&mut self, land: &dyn Land) {
        self.renew(land, self.round, self.seats);
    }
    pub fn swap(&mut self, land: &dyn Land) {
        self.renew(land, self.round, [self.seats[1], self.seats[0]]);
    }

    /// Who is playing, and whose controller works.
    pub fn meet(&mut self, people: [bool; PLACES], here: [bool; PLACES]) {
        (self.people, self.here) = (people, here);
        self.seats = self.seats.map(|s| s.filter(|i| people[*i]));
        for i in (0..PLACES).filter(|i| people[*i]) {
            if !self.seats.contains(&Some(i)) && let Some(empty) = self.seats.iter_mut().find(|s| s.is_none()) {
                *empty = Some(i);
            }
        }
    }

    fn by_hand(&self, role: Role) -> Option<usize> {
        self.seats[role].filter(|i| self.here[*i])
    }

    pub fn shown_seats(&self) -> Seats {
        Seats { place: self.seats, device: self.seats.map(|s| s.map_or(self.devices[0], |i| self.devices[i])), alone: self.people.iter().filter(|p| **p).count() < 2 }
    }

    /// Everybody's controls by their places, once for each picture.
    pub fn read(&mut self, all: &[Option<DeviceInput>; PLACES], wide: f32, glass: Option<Glass>, dt: f64, land: &dyn Land) -> Vec<Order> {
        for (i, input) in all.iter().enumerate().filter_map(|(i, h)| Some((i, h.as_ref()?))) {
            if input.device != 0 {
                self.devices[i] = Device::from_u32(input.device);
            }
            let tap = self.devices[i] == Device::Touch && input.pressed & button::A != 0;
            let corner = tap && input.touch[0] < -0.72 && input.touch[1] > 0.70;
            if i == 0 && (corner || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0) {
                return vec![Order::Pause];
            }
            let reads = matches!(self.talk.turn, Turn::Reads(_));
            let pads = page::pads(5, wide, glass);
            (self.keys[i], self.sticks[i]) = self.press[i].read(input, &pads, wide, reads, dt);
            let choose = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::ENTER | key::SPACE | key::J) != 0;
            if self.talk.turn == Turn::Over && choose {
                self.next(land);
                return Vec::new();
            }
        }
        // Whoever has gone lets go.
        for (i, input) in all.iter().enumerate() {
            if input.is_none() {
                (self.keys[i], self.sticks[i]) = Default::default();
            }
        }
        Vec::new()
    }

    /// Nobody has the controls.
    pub fn rest(&mut self) {
        (self.keys, self.sticks) = Default::default();
    }

    /// One tick. Same buttons, same ticks, same misunderstandings.
    pub fn tick(&mut self) {
        let hands = [0, 1].map(|role: Role| self.by_hand(role));
        let keys = [0, 1].map(|role: Role| match hands[role] {
            Some(i) => self.keys[i],
            // He does not begin before there is anybody to see it.
            None if self.home.leg == Leg::Beside => self.guests[role].keys(&self.talk),
            None => Keys::default(),
        });
        // A stick is for flying, and a hand is for talking: the leader's jet looks after itself while he signs.
        let sticks = [0, 1].map(|role: Role| hands[role].map_or([0.0; 2], |i| self.sticks[i]));
        if self.home.leg == Leg::Beside && self.talk.turn != Turn::Flies {
            self.talk.step(&keys);
            if let Some(both) = self.talk.both().filter(|_| !self.done) {
                self.home.both(both);
                self.done = true;
            }
            if self.talk.turn == Turn::Flies {
                self.home.go_down();
                // Somebody who is thought to have to land at once is met, on the far side from whoever holds the camera.
                if self.talk.lines.iter().any(|l| l.by == 0 && l.took == Said::Sign(Sign::LandNow)) {
                    let at = |along: f64| {
                        let p = self.runway.point(along, -self.runway.width * 0.5 - 13.0);
                        Visitor { name: "fire engine", at: [p.x, p.z], heading: self.runway.heading + 1.1, room: 6.0 }
                    };
                    self.visitors = vec![at(600.0), at(640.0), at(680.0)];
                }
            }
        }
        let high = self.home.high();
        if self.home.may_show() && self.showing.is_none() {
            let k = keys[1];
            let asked = k.finger || k.side || k.thumb || k.flat || k.push;
            if hands[1].is_some() && asked || high < if hands[1].is_some() { 72.0 } else { 88.0 } {
                self.showing = Some(0.0);
            }
        }
        if let Some(t) = &mut self.showing {
            *t += DT;
            if *t > 1.7 {
                self.home.show();
            }
        }
        self.home.step(sticks);
        if self.home.is_over() && self.talk.turn == Turn::Flies {
            self.talk.read_back();
            self.home.beside_again();
            self.visitors.clear();
        }
        let shot = self.shot_now();
        self.cut |= shot != self.shot;
        self.shot = shot;
    }

    fn shot_now(&self) -> Shot {
        match self.home.leg {
            Leg::Joining(_) => Shot::Behind,
            Leg::Beside if self.talk.both().is_some() => Shot::Both,
            Leg::Beside => Shot::Close(self.talk.looked_at()),
            _ if self.showing.is_some_and(|t| t < 2.3) => Shot::Close(1),
            Leg::Down => Shot::Behind,
            Leg::Alone if self.home.high_of_him() > 9.0 => Shot::Behind,
            Leg::Alone | Leg::Rolled(_) => Shot::Runway,
        }
    }

    pub fn round(&self) -> u64 {
        self.round
    }
    pub(crate) fn is_not_showing(&self) -> bool {
        self.showing.is_none()
    }

    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// Both jets and both pilots, as they look now.
    pub fn frame(&self) -> Frame {
        let places = self.home.places();
        let jets = [0, 1].map(|who: Role| {
            let (pos, att) = places[who];
            let down = self.home.down(who);
            let speed = self.home.speed_of(who);
            let mut jet = JetFrame {
                id: JetId(JETS[who]),
                kind: JetKind::Swift,
                livery: Livery::School,
                pos,
                att,
                vel: att.forward() * speed,
                tas: speed,
                cas: speed,
                agl: (pos.y - self.runway.threshold.y).max(0.0),
                power: if who == 1 && self.home.leg == Leg::Alone { 1.0 } else { 0.5 },
                throttle: 0.5,
                ..Default::default()
            };
            jet.surfaces.signs.apart = true;
            (jet.surfaces.gear, jet.surfaces.flaperon, jet.surfaces.brake) = (down.gear, [down.flaps; 2], down.brake);
            if who == 0 && self.home.landed() {
                jet.on_ground = true;
            }
            jet
        });
        let pilots = [0, 1].map(|who: Role| {
            let to = towards(places[who], places[1 - who]);
            let mut pilot = JetFrame { id: JetId(PILOTS[who]), kind: JetKind::Signer, livery: Livery::School, pos: eye(places[who]), att: places[who].1, ..Default::default() };
            pilot.surfaces.signs = match self.showing.filter(|_| who == 1 && self.talk.turn == Turn::Flies) {
                Some(t) => signer(Sign::Cleared.at(t), (t * 4.0).min(((2.6 - t) * 4.0).max(0.0)), to, 0.0),
                None => self.talk.hand(who).pose(to),
            };
            pilot
        });
        let time = self.home.time;
        if let Shot::Close(who) = self.shot {
            // Whoever looks closely does not see his own canopy, his seat or himself.
            let mine = JetFrame { ejected: true, ..jets[1 - who] };
            return Frame { time, player: mine, others: vec![jets[who], pilots[who]], ..Default::default() };
        }
        Frame { time, player: jets[0], others: vec![jets[1], pilots[0], pilots[1]], ..Default::default() }
    }

    /// `shown` is the frame that will be drawn, which lies between two ticks.
    pub fn camera(&self, shown: &Frame) -> Camera {
        let find = |id: u32| std::iter::once(&shown.player).chain(&shown.others).find(|j| j.id == JetId(id)).map_or((V3::ZERO, Quat::IDENTITY), |j| (j.pos, j.att));
        let [wing, lead] = JETS.map(find);
        let look = |from: V3, at: V3, fov: f64, near: f64| Camera { eye: from, att: Quat::look(at - from, V3::UP), fov_y: deg(fov), near };
        let level = |jet: (V3, Quat)| Quat::from_heading_pitch_bank(jet.1.heading_pitch_bank().0, 0.0, 0.0);
        match self.shot {
            Shot::Close(who) => {
                let him = [wing, lead][who];
                look(eye([lead, wing][who]), eye(him) + him.1.rotate(v3(0.0, -0.03, 0.10)), 5.2, 0.1)
            }
            Shot::Both => {
                let middle = (wing.0 + lead.0) * 0.5;
                look(middle + level(lead).rotate(v3(3.0, -3.5, 24.0)), middle, 40.0, 0.1)
            }
            Shot::Behind if matches!(self.home.leg, Leg::Joining(_)) => {
                // Over his shoulder at the one he is coming to.
                let apart = lead.0 - wing.0;
                let far = guns_core::math::smoothstep(apart.length(), 14.0, 80.0);
                let from = wing.0 - apart.flat().unit() * 17.0 + level(wing).rotate(v3(4.0 - 4.0 * far, 3.4 - 1.7 * far, -11.0 * (1.0 - far)));
                look(from, wing.0.lerp(lead.0, guns_core::math::lerp(0.5, 0.96, far)), guns_core::math::lerp(46.0, 26.0, far), 0.3)
            }
            Shot::Behind => {
                let from = wing.0 + level(wing).rotate(v3(5.5, 3.2, -21.0));
                // As he comes in his leader is far off, and once he is left alone there is only the runway.
                let ahead = wing.0 + level(wing).rotate(v3(-4.0, -1.0, 60.0));
                let apart = (lead.0 - wing.0).length();
                let at = if self.home.leg == Leg::Alone { ahead } else { ahead.lerp(lead.0, guns_core::math::smoothstep(apart, 20.0, 90.0)) };
                look(from, at, 50.0, 0.3)
            }
            Shot::Runway => {
                let from = self.runway.point(crate::runway::AIM + 330.0, self.runway.width * 0.5 - 1.0) + V3::UP * 1.9;
                // Whoever holds the camera keeps him about as large all the way.
                let far = (wing.0 - from).length().max(1.0);
                look(from, wing.0 + V3::UP * 0.4, guns_core::units::to_deg(2.0 * atan2(9.5, far)).clamp(1.6, 38.0), 0.2)
            }
        }
    }
}
