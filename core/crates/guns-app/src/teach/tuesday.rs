//! The first mission: behind Halo over the plain, round a turn, down a river gorge and up over the top. What is asked
//! for is in play.rs. This is what he flies meanwhile, which is whatever makes the next thing worth doing.

use super::play::{Deed, Play};
use super::{Item, Teacher};
use crate::flight::{Flight, Intent};
use crate::help::Ring;
use crate::land::Land;
use guns_core::frame::Side;

use guns_core::units::{FT, KT, deg};
use guns_core::{Controls, DT, JetFrame, JetId, V3, v3};
use guns_flight::{Handling, Jet};

const HALO: JetId = JetId(2);

/// Roughly where it begins, and how high.
const FAR_OFF: V3 = v3(14_000.0, 0.0, 43_600.0);
const HEIGHT: f64 = 1_000.0;
/// How far round Halo goes to the gorge, and metres flown before that and after.
const TURN: f64 = 1.0;
const BEFORE_THE_TURN: f64 = 5_000.0;
const AFTER_THE_TURN: f64 = 6_000.0;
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
    /// He is on his way over the top, and has been upside down.
    looping: Option<bool>,
    /// The last tick has been seen, and he has said so.
    over: bool,
    said: Option<Deed>,
    opened: bool,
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
        let tuesday = Tuesday { now: Some(Deed::Roll), time: 0.0, halo, lost: 0.0, next: 0, looping: None, over: false, said: None, opened: false };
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

    /// Once for each picture: what he says, and what is on the display by now.
    pub fn direct(&mut self, teacher: &mut Teacher, play: &Play, dt: f64) {
        if self.over || dt <= 0.0 {
            return;
        }
        if !std::mem::replace(&mut self.opened, true) {
            teacher.say("play.open");
        }
        let now = play.now();
        if now != self.now {
            (self.now, self.time) = (now, 0.0);
            log::info!("first mission: {now:?}");
        }
        self.time += dt;
        // Only about what is happening, and only once.
        if self.said != now && play.ticked().is_none() {
            self.said = now;
            match now {
                Some(Deed::Round) => teacher.say("play.round"),
                Some(Deed::Low) => teacher.say("play.low"),
                Some(Deed::Over | Deed::Up) => teacher.say("play.over"),
                _ => {}
            }
        }
        let shows: &[Item] = match now {
            Some(Deed::Faster | Deed::Brake) => &[Item::Speed, Item::Power],
            Some(Deed::Round) => &[Item::Height],
            Some(Deed::Low) => &[Item::Ground],
            _ => &[],
        };
        shows.iter().for_each(|i| teacher.show(*i));
        if play.over() {
            self.over = true;
            teacher.say("play.end");
            teacher.known.meet_all();
            teacher.known.begun = true;
            teacher.unsaved = true;
        }
    }

    /// Halo's part of one tick.
    pub fn step(&mut self, player: &Jet, land: &dyn Land) {
        if self.fly_over_the_top(land) {
            return;
        }
        let way = self.way(player, land);
        let jet = &self.halo.jet;
        let along = player.vel.unit_or(V3::FORWARD);
        let apart = jet.pos - player.pos;
        // He keeps his place by his speed, a little ahead of whatever the player is doing.
        let short = way.ahead - apart.dot(along);
        let speed = if self.over { 400.0 * KT } else { (player.cas() + (0.10 * short).clamp(-45.0, 70.0)).clamp(170.0 * KT, 640.0 * KT) };
        let climb = ((way.height - jet.pos.y) / 900.0).clamp(-deg(9.0), deg(9.0));
        let ring = Ring { heading: way.heading, climb, power: 0.0, speed };
        self.halo.step(&Intent::Ring(ring), land);
        // Lost him? He comes past again, from behind.
        let astray = apart.length() > 2_500.0 && !self.over || self.halo.crashed.is_some();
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
        if self.now != Some(Deed::Over) || self.time < 2.5 && self.looping.is_none() {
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

    fn way(&mut self, player: &Jet, land: &dyn Land) -> Way {
        let at = self.halo.jet.pos;
        let direct = toward(at, GORGE[0]).heading();
        let flat = V3::from_heading(player.vel.heading(), 0.0);
        // Where they can see him, wherever they have got to.
        let before_them = (player.pos + flat * 1_500.0 + V3::UP.cross(flat) * 24.0 - at).heading();
        match self.now {
            _ if self.over => Way { heading: before_them, height: player.pos.y.max(land.height(at.x, at.z) + 350.0), ahead: 160.0 },
            Some(Deed::Round) => {
                // Round to the gorge, or right round for whoever is past it.
                let near = toward(at, GORGE[0]).length() < 2_500.0;
                Way { heading: if near { at.heading() + deg(90.0) } else { direct }, height: HEIGHT, ahead: 130.0 }
            }
            Some(Deed::Low) => self.down_the_river(land),
            Some(Deed::Over | Deed::Up) => Way { heading: before_them, height: (land.height(at.x, at.z) + 500.0).max(player.pos.y + 60.0), ahead: 220.0 },
            _ => Way { heading: before_them, height: player.pos.y.max(land.height(at.x, at.z) + 250.0), ahead: 120.0 },
        }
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
        Way { heading, height: (under + LOW).max(banks + 40.0), ahead: 130.0 }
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
