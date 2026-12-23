//! The first mission: behind Halo over the plain, round a turn, down a river gorge and up over the top. What is asked
//! for is in play.rs. This is what he flies meanwhile, which is whatever makes the next thing worth doing.

use super::play::{Deed, Play};
use super::{Item, Teacher};
use crate::flight::{Flight, Intent};
use crate::help::Ring;
use crate::land::Land;
use guns_core::frame::Side;

use guns_core::math::wrap_pi;
use guns_core::units::{FT, KT, deg};
use guns_core::{Controls, DT, JetFrame, JetId, V3, v3};
use guns_flight::{Handling, Jet};

const HALO: JetId = JetId(2);

/// Roughly where it begins, and how high.
const FAR_OFF: V3 = v3(14_000.0, 0.0, 43_600.0);
const HEIGHT: f64 = 1_000.0;
/// How far round Halo goes to the gorge, and metres flown before that and after.
const TURN: f64 = 1.0;
const BEFORE_THE_TURN: f64 = 4_500.0;
const AFTER_THE_TURN: f64 = 4_500.0;
/// How far round he goes at least, radians.
const ROUND: f64 = 1.0;
/// How far ahead of the player he stays, to be in the middle of the picture: before the turn, and on the way down.
const AHEAD: f64 = 330.0;
const AHEAD_LOW: f64 = 420.0;
const SPEED: f64 = 400.0 * KT;

/// The middle of the river, from where the plain opens to where it is time to go home.
const GORGE: [[f64; 2]; 17] = [
    [24_375.0, 35_850.0],
    [25_200.0, 35_627.0],
    [26_386.0, 34_877.0],
    [26_864.0, 33_800.0],
    [26_359.0, 32_600.0],
    [26_455.0, 31_441.0],
    [27_450.0, 30_664.0],
    [28_582.0, 29_873.0],
    [29_577.0, 28_836.0],
    [30_750.0, 28_373.0],
    [31_950.0, 28_250.0],
    [33_150.0, 27_895.0],
    [34_323.0, 26_900.0],
    [35_345.0, 25_700.0],
    [36_450.0, 24_514.0],
    [37_650.0, 23_655.0],
    [38_850.0, 22_959.0],
];

/// Height above the ground on the way down the river.
const LOW: f64 = 500.0 * FT;

pub struct Tuesday {
    /// What is being asked for, and how long it has been.
    now: Option<Deed>,
    time: f64,
    halo: Flight,
    /// How long he has been out of touch.
    lost: f64,
    /// Next point of the river.
    next: usize,
    /// He goes round with somebody behind him: how far so far, radians, and his heading at the last look.
    leads: bool,
    round: f64,
    side: f64,
    way: f64,
    /// He is on his way over the top, and has been upside down.
    looping: Option<bool>,
    /// The last tick has been seen.
    over: bool,
}

/// Where he is going: compass heading, height above the sea, and how far ahead he likes to be.
struct Way {
    heading: f64,
    height: f64,
    ahead: f64,
}

fn toward(from: V3, to: [f64; 2]) -> V3 {
    v3(to[0] - from.x, 0.0, to[1] - from.z)
}

/// Fly this way, by the law that everybody who leads flies by.
fn toward_velocity(jet: &Jet, wanted: V3) -> Intent {
    let climb = wanted.elevation().clamp(-deg(18.0), deg(18.0));
    Intent::Ring(Ring { heading: wanted.heading(), climb, power: 0.0, speed: calibrated(jet, wanted.length()) })
}
/// What the dial shows at this true speed, here.
fn calibrated(jet: &Jet, speed: f64) -> f64 {
    speed * jet.cas() / jet.tas().max(1.0)
}

impl Tuesday {
    /// The flight, and the player's own jet at the start of it: to one side of the way to the gorge, so that the turn
    /// behind Halo ends on it.
    pub fn begin(law: Handling) -> (Tuesday, Flight) {
        let to_gorge = toward(FAR_OFF, GORGE[0]).heading();
        let turn = v3(GORGE[0][0], 0.0, GORGE[0][1]) - V3::from_heading(to_gorge, 0.0) * AFTER_THE_TURN;
        let path = V3::from_heading(to_gorge - TURN, 0.0);
        let right = V3::UP.cross(path);
        let start = v3(turn.x, HEIGHT, turn.z) - path * BEFORE_THE_TURN;
        let halo = Flight::begin(law, start + path * 115.0 + right * 24.0 + V3::UP * 6.0, path, SPEED);
        let tuesday = Tuesday { now: Some(Deed::Roll), time: 0.0, halo, lost: 0.0, next: 0, leads: false, round: 0.0, side: 1.0, way: 0.0, looping: None, over: false };
        (tuesday, Flight::begin(law, start, path, SPEED))
    }

    /// Nothing is left to ask for. He goes on about the sky.
    pub fn over(&self) -> bool {
        self.over
    }
    /// He has gone on ahead and need not be drawn.
    pub fn gone(&self, player: V3) -> bool {
        self.over && (self.halo.jet.pos - player).length() > 4_000.0
    }

    /// Once for each picture: what is on the display by now. Halo says nothing: no book has words for it.
    pub fn direct(&mut self, teacher: &mut Teacher, play: &Play, dt: f64) {
        if self.over || dt <= 0.0 {
            return;
        }
        let now = play.now();
        if now != self.now {
            (self.now, self.time) = (now, 0.0);
            log::info!("first mission: {now:?}");
        }
        self.time += dt;
        let shows: &[Item] = match now {
            Some(Deed::Faster | Deed::Brake) => &[Item::Speed, Item::Power],
            Some(Deed::Round) => &[Item::Height],
            Some(Deed::Low) => &[Item::Ground],
            _ => &[],
        };
        shows.iter().for_each(|i| teacher.show(*i));
        if play.over() {
            self.over = true;
            teacher.known.meet_all();
            teacher.known.begun = true;
            teacher.unsaved = true;
        }
    }

    /// Halo's part of one tick.
    pub fn step(&mut self, player: &Jet, land: &dyn Land) {
        if (self.halo.jet.pos - player.pos).length() < 3_000.0 && self.fly_over_the_top(land) {
            return;
        }
        let intent = match self.now {
            // Until there is something to follow him through he stays across the player's nose, whatever they do.
            _ if self.over => self.stay_ahead(player, land, AHEAD),
            Some(Deed::Round) => self.lead_round(player, land),
            Some(Deed::Low) => self.go_low(player, land),
            _ => self.stay_ahead(player, land, AHEAD),
        };
        let apart = self.halo.jet.pos - player.pos;
        self.halo.step(&intent, land);
        // Lost him? He comes past again, from behind.
        let astray = apart.length() > 3_000.0 || self.halo.crashed.is_some();
        self.lost = if astray { self.lost + DT } else { 0.0 };
        if self.lost > 3.0 {
            self.lost = 0.0;
            let flat = V3::from_heading(player.vel.heading(), 0.0);
            let beside = player.pos - flat * 200.0 + V3::UP.cross(flat) * 70.0 + V3::UP * 25.0;
            let clear = v3(beside.x, beside.y.max(land.height(beside.x, beside.z) + 90.0), beside.z);
            self.halo = Flight::begin(self.halo.jet.law, clear, flat, player.cas() + 45.0 * KT);
        }
    }

    /// A loop of his own, when that is what comes next: straight up, over, and out level the way he went in.
    fn fly_over_the_top(&mut self, land: &dyn Land) -> bool {
        if self.now != Some(Deed::Over) || self.time < 0.8 && self.looping.is_none() {
            // Whoever is over first finds him level.
            self.looping = self.looping.filter(|_| self.halo.jet.att.rotate(V3::UP).y < 0.9);
            if self.looping.is_none() {
                return false;
            }
        }
        let jet = &self.halo.jet;
        let (up, climb) = (jet.att.rotate(V3::UP).y, jet.vel.elevation());
        let round = self.looping.get_or_insert(false);
        *round |= up < 0.0;
        if *round && up > 0.9 && climb > -deg(12.0) {
            // He waits, and then goes again for whoever has not.
            (self.looping, self.time) = (None, if self.now == Some(Deed::Over) { -9.0 } else { self.time });
            return false;
        }
        let pull = if climb.abs() > deg(60.0) || up < 0.0 { 0.42 } else { 0.50 };
        self.halo.step(&Intent::Hands(Controls { pitch: pull, throttle: 2.0, wheels_free: true, ..Default::default() }), land);
        true
    }

    /// Fly so as to be in front of the player, as hard as it takes: he is good at this.
    fn stay_ahead(&self, player: &Jet, land: &dyn Land, ahead: f64) -> Intent {
        let jet = &self.halo.jet;
        let along = player.vel.unit_or(V3::FORWARD);
        // A little over the player's canopy, or from behind he would be hidden by their own jet.
        let there = player.pos + along * ahead + player.att.up() * 38.0;
        let there = v3(there.x, there.y.max(land.height(there.x, there.z) + 180.0), there.z);
        let off = there - jet.pos;
        // Across at once, and along by the throttle.
        let across = off - along * off.dot(along);
        let wanted = along * (player.vel.length() + (0.20 * off.dot(along)).clamp(-50.0, 90.0)) + across * (0.45_f64).min(110.0 / across.length().max(1.0));
        toward_velocity(jet, wanted)
    }

    /// Round in a turn that anybody can stay behind, and then to the gorge. He comes back across the nose of whoever has
    /// lost sight of him, and begins again.
    fn lead_round(&mut self, player: &Jet, land: &dyn Land) -> Intent {
        let jet = &self.halo.jet;
        let to = jet.pos - player.pos;
        let (far, off) = (to.length(), to.angle_to(player.vel));
        self.leads = if self.leads { far < 1_300.0 && off < deg(70.0) } else { far < 700.0 && off < deg(22.0) };
        if !self.leads {
            self.round = 0.0;
            return self.stay_ahead(player, land, AHEAD);
        }
        let way = jet.vel.heading();
        if self.round == 0.0 {
            self.way = way;
        }
        let gorge = wrap_pi(toward(jet.pos, GORGE[0]).heading() - way);
        if self.round == 0.0 {
            self.side = gorge.signum();
        }
        self.round += wrap_pi(way - self.way).abs();
        self.way = way;
        let aside = if self.round < ROUND { self.side * deg(13.0) } else { gorge.clamp(-deg(13.0), deg(13.0)) };
        let speed = (player.vel.length() + 0.12 * (AHEAD - far)).clamp(110.0, 260.0);
        toward_velocity(jet, V3::from_heading(way + aside, 0.6 * jet.vel.elevation()) * speed)
    }

    /// Down first, and along the river, so that there is somebody down there to go after.
    fn go_low(&mut self, player: &Jet, land: &dyn Land) -> Intent {
        let way = self.down_the_river(land);
        let jet = &self.halo.jet;
        let short = way.ahead - (jet.pos - player.pos).dot(player.vel.unit_or(V3::FORWARD));
        let speed = (player.vel.length() + (0.10 * short).clamp(-70.0, 40.0)).clamp(110.0, 270.0);
        let climb = ((way.height - jet.pos.y) / 500.0).clamp(-deg(16.0), deg(12.0));
        toward_velocity(jet, V3::from_heading(way.heading, climb) * speed)
    }

    fn down_the_river(&mut self, land: &dyn Land) -> Way {
        let at = self.halo.jet.pos;
        if self.next == 0 {
            // Wherever it is nearest, with room to turn into it.
            let near = |i: usize| toward(at, GORGE[i]).length();
            let first = (0..GORGE.len() - 4).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0);
            self.next = if near(first) < 2_500.0 { first + 1 } else if first > 0 { first } else { 0 };
        }
        while self.next < GORGE.len() - 1 && toward(at, GORGE[self.next]).length() < 1_150.0 {
            self.next += 1;
        }
        let heading = toward(at, GORGE[self.next]).heading();
        // Down to the water, but never lower than the banks he is about to cross.
        let banks = (1..=10).map(|i| at + self.halo.jet.vel * (0.35 * f64::from(i))).map(|p| land.height(p.x, p.z)).fold(0.0, f64::max);
        let under = land.height(at.x, at.z);
        Way { heading, height: (under + LOW).max(banks + 40.0), ahead: AHEAD_LOW }
    }

    /// Land has come that may be higher than what was there.
    pub fn lift(&mut self, land: &dyn Land, clear: f64) {
        let pos = &mut self.halo.jet.pos;
        pos.y = pos.y.max(land.height(pos.x, pos.z) + clear);
    }

    /// Halo, for the picture.
    pub fn halo(&self, land: &dyn Land) -> JetFrame {
        JetFrame { id: HALO, side: Side::Friend, ..self.halo.frame(land).player }
    }

    /// Whether anything about the runway belongs on the display yet.
    pub fn hides(&self, item: Item) -> bool {
        item == Item::Runway && !self.over
    }
}
