//! What is seen of the gun's work: the flash at a muzzle, smoke, sparks where a round lands, the fire of an aircraft that is
//! down, and somebody who got out. It is only a picture: nothing here changes how anything flies, and it goes by ticks and
//! never by a clock.

use super::gun::Hit;
use super::hurt::{Blow, Hurt};
use crate::land::Land;
use guns_core::math::{lag, sq};
use guns_core::{DT, Quat, Rng, V3};
use guns_render::guns_life::{Body as Drawn, Puff, Shape};

/// One ball of smoke, dust or flame on its way out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cloud {
    at: V3,
    vel: V3,
    /// The tick it was made on, and how many ticks it lasts.
    born: u64,
    lasts: u64,
    /// Metres it begins and ends at, and how thick it is at its middle.
    small: f32,
    big: f32,
    thick: f32,
    color: [f32; 3],
    /// Metres a second it rises.
    lifts: f64,
    seed: f32,
}

/// The most there are at once.
const CLOUDS: usize = 220;
const WHITE: [f32; 3] = [0.66, 0.66, 0.67];
const GREY: [f32; 3] = [0.30, 0.30, 0.31];
const BLACK: [f32; 3] = [0.035, 0.033, 0.03];
const FLAME: [f32; 3] = [1.0, 0.42, 0.07];
const FLASH: [f32; 3] = [1.0, 0.86, 0.52];
const DUST: [f32; 3] = [0.36, 0.29, 0.20];

/// How many ticks a cloud of this many seconds lasts.
fn ticks(seconds: f64) -> u64 {
    (seconds / DT).round().max(1.0) as u64
}

/// Somebody who got out, and his canopy.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Chute {
    at: V3,
    vel: V3,
    /// How much of the aircraft's way he keeps under the canopy, with the air.
    drift: V3,
    /// He is on the ground.
    down: bool,
    /// Seconds since he left.
    age: f64,
}

/// The smoke, the flash and the fire.
#[derive(Clone, Debug, PartialEq)]
pub struct Smoke {
    /// How many ticks it has seen. Clouds are dated by it.
    tick: u64,
    all: Vec<Cloud>,
    chute: Option<Chute>,
    luck: Rng,
}

impl Default for Smoke {
    fn default() -> Smoke {
        Smoke::new()
    }
}

impl Smoke {
    pub fn new() -> Smoke {
        Smoke { tick: 0, all: Vec::new(), chute: None, luck: Rng::stream(24, "the gun's smoke", 0) }
    }

    /// Another flight: nothing is left of the last.
    pub fn clear(&mut self) {
        (self.all, self.chute) = (Vec::new(), None);
    }

    /// One tick: what has lasted its time goes.
    pub fn pass(&mut self) {
        self.tick += 1;
        self.all.retain(|c| self.tick - c.born < c.lasts);
    }

    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, at: V3, vel: V3, lasts: u64, small: f32, big: f32, thick: f32, color: [f32; 3], lifts: f64, seed: f32) {
        if self.all.len() >= CLOUDS {
            self.all.remove(0);
        }
        self.all.push(Cloud { at, vel, born: self.tick, lasts, small, big, thick, color, lifts, seed });
    }

    fn any(&mut self) -> [f64; 4] {
        [(); 4].map(|()| self.luck.unit())
    }

    /// The flash at a muzzle, and a little smoke after it.
    pub fn muzzle(&mut self, at: V3, mine: bool) {
        let any = self.any();
        self.put(at, V3::ZERO, ticks(0.06), 2.2, 3.0, 0.9, if mine { FLASH } else { WHITE }, 0.0, any[3] as f32);
        self.put(at, V3 { x: any[0] - 0.5, y: any[1] * 0.6, z: any[2] - 0.5 } * 6.0, ticks(0.9), 1.2, 4.5, 0.3, GREY, 1.0, any[3] as f32);
    }

    /// A round reached the ground.
    pub fn ground(&mut self, at: V3) {
        let any = self.any();
        self.put(at, V3 { x: any[0] - 0.5, y: 1.5, z: any[2] - 0.5 } * 4.0, ticks(1.4), 1.0, 7.0, 0.3, DUST, 2.0, any[3] as f32);
    }

    /// A round came into an aircraft: sparks and smoke where it landed.
    pub fn struck(&mut self, hit: &Hit, blow: Blow) {
        let any = self.any();
        let about = V3 { x: any[0] - 0.5, y: any[1] - 0.5, z: any[2] - 0.5 };
        self.put(hit.at, hit.way * 60.0 + about * 40.0, ticks(0.16), 1.2, 2.6, 0.9, FLAME, 0.0, any[3] as f32);
        let heavy = matches!(blow, Blow::Heavy | Blow::Down);
        self.put(hit.at, hit.way * 12.0 + V3 { y: 0.5, ..about } * 8.0, ticks(1.6), 1.5, 7.0, if heavy { 0.6 } else { 0.4 }, GREY, 1.5, any[3] as f32);
        if matches!(blow, Blow::Engine | Blow::EngineOut | Blow::Down) {
            self.put(hit.at, V3::ZERO, ticks(0.25), 3.0, 7.0, 0.85, FLAME, 0.0, any[3] as f32);
        }
    }

    /// What an aircraft that has been struck leaves behind it, every so many ticks: smoke from the holes, and fire from an
    /// engine that is wounded. One that will not fly again burns all over.
    pub fn trail(&mut self, pos: V3, vel: V3, hurt: &Hurt, down: bool, every: u32) {
        let (smoke, fire) = hurt.burning();
        let (smoke, fire) = (smoke.max(f32::from(down)), fire.max(f32::from(down)));
        if smoke <= 0.0 || !self.tick.is_multiple_of(u64::from(every.max(1))) {
            return;
        }
        let any = self.any();
        let drift = V3 { x: any[0] - 0.5, y: any[1] - 0.5, z: any[2] - 0.5 } * 6.0;
        self.put(pos + drift, vel * 0.85 + drift, ticks(3.0), 1.5, 16.0, 0.75 * smoke, BLACK, 1.5, any[3] as f32);
        self.put(pos + drift, vel * 0.8 + drift, ticks(4.5), 2.5, 26.0, 0.45 * smoke, GREY, 2.0, any[3] as f32);
        if fire > 0.0 {
            self.put(pos - vel.unit_or(V3::FORWARD) * 3.0, vel * 0.97, ticks(0.22), 1.4, 3.2 + 4.0 * fire, 0.85, FLAME, 0.0, any[3] as f32);
        }
    }

    /// An aircraft went down: one ball of fire and a column of smoke. Whoever got out left it before that.
    pub fn fireball(&mut self, at: V3, vel: V3, out: bool) {
        let any = self.any();
        if !out {
            for _ in 0..6 {
                let d = self.any();
                self.put(at + V3 { x: d[0] - 0.5, y: d[1] - 0.5, z: d[2] - 0.5 } * 14.0, vel * 0.6 + V3 { x: d[0] - 0.5, y: d[1] * 0.7, z: d[2] - 0.5 } * 60.0, ticks(0.5 + 0.4 * d[3]), 4.0, 22.0, 0.9, FLAME, 0.0, d[3] as f32);
            }
        }
        self.put(at, vel * 0.5, ticks(7.0), 8.0, 60.0, 0.8, BLACK, 3.0, any[3] as f32);
    }

    /// Orange smoke on the ground, where he is waited for.
    pub fn flare(&mut self, at: V3, wind: V3) {
        self.put(at, wind, ticks(9.0), 0.7, 5.0, 0.9, [1.0, 0.16, 0.01], 5.0, self.tick as f32);
    }

    /// Of the seat, on its way up the rail.
    pub fn exhaust(&mut self, at: V3, vel: V3) {
        self.put(at, vel, ticks(1.2), 0.18, 1.4, 0.95, WHITE, 0.5, self.tick as f32);
    }

    /// He got out: his canopy and he, from where the aircraft was.
    pub fn bale_out(&mut self, at: V3, vel: V3) {
        self.chute = Some(Chute { at, vel, drift: vel.flat() * 0.05, down: false, age: 0.0 });
    }

    /// His canopy and he, hanging under it, for as long as he is in the air.
    pub fn bodies(&self) -> Vec<Drawn> {
        let Some(c) = self.chute else { return Vec::new() };
        if c.down {
            return Vec::new();
        }
        vec![
            Drawn { shape: Shape::RescueChute, at: c.at - V3::UP * 2.6, turn: Quat::IDENTITY, scale: 1.0, tint: WHITE, pose: [0.0, 0.0, 1.0, 0.0], vel: c.vel },
            Drawn { shape: Shape::Person, at: c.at - V3::UP * 4.0, turn: Quat::look(c.vel.flat().unit_or(V3::FORWARD), V3::UP), scale: 1.0, tint: WHITE, pose: [0.0; 4], vel: c.vel },
        ]
    }

    /// The canopy goes on down: the seat throws him up, and then it takes him at a walking pace, along with the air.
    pub fn fall(&mut self, land: &dyn Land) {
        let Some(c) = &mut self.chute else { return };
        if c.down {
            return;
        }
        c.age += DT;
        if c.age <= 0.6 {
            let thrown = V3 { y: 28.0 - 40.0 * c.age, ..c.vel * 0.5 };
            c.vel += (thrown - c.vel) * lag(DT, 0.5);
        } else {
            let under = V3 { y: -5.0, ..c.drift };
            c.vel += (under - c.vel) * lag(DT, 0.9);
        }
        c.at += c.vel * DT;
        if c.at.y <= land.height(c.at.x, c.at.z) + 5.5 {
            (c.down, c.at.y) = (true, land.height(c.at.x, c.at.z) + 5.5);
        }
    }

    /// What goes in the picture, the farthest first.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut all: Vec<Puff> = self
            .all
            .iter()
            .map(|c| {
                let age = (self.tick - c.born) as f64 * DT;
                let share = (age / (c.lasts as f64 * DT)).min(1.0);
                let at = c.at + c.vel * age + V3 { y: c.lifts * age, ..V3::ZERO };
                Puff {
                    at,
                    radius: c.small + (c.big - c.small) * share.sqrt() as f32,
                    thick: c.thick * sq(1.0 - share) as f32,
                    color: c.color,
                    above: (at.y - land.height(at.x, at.z)).max(0.05) as f32,
                    seed: c.seed,
                    age: age as f32,
                    lies: c.vel.flat().heading() as f32,
                }
            })
            .collect();
        all.sort_by(|a, b| (b.at - eye).length_sq().total_cmp(&(a.at - eye).length_sq()));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use guns_core::v3;

    /// A cloud that lasts a second is gone after one, and the flash of a muzzle is briefer than the smoke after it.
    #[test]
    fn smoke_last_as_long_as_they_say_and_no_longer() {
        let mut s = Smoke::new();
        s.muzzle(V3::ZERO, true);
        assert_eq!(s.all.len(), 2);
        s.pass();
        assert_eq!(s.puffs(V3::ZERO, &Plain).len(), 2);
        (0..8).for_each(|_| s.pass());
        assert_eq!(s.all.len(), 1, "the flash is over in six frames' worth of ticks");
        (0..115).for_each(|_| s.pass());
        assert!(s.all.is_empty());
        let mut full = Smoke::new();
        (0..400).for_each(|_| full.ground(V3::ZERO));
        assert_eq!(full.all.len(), CLOUDS);
    }

    /// Somebody who got out comes down under a canopy and stands on the ground.
    #[test]
    fn he_who_got_out_comes_down_slowly() {
        let mut s = Smoke::new();
        s.bale_out(v3(0.0, 2_000.0, 0.0), V3::FORWARD * 150.0);
        assert_eq!(s.bodies().len(), 2);
        let mut most = f64::MIN;
        let ticks = (0..120 * 900).find(|_| {
            s.fall(&Plain);
            most = most.max(-s.chute.as_ref().unwrap().vel.y);
            s.bodies().is_empty()
        });
        let c = s.chute.unwrap();
        assert!(ticks.is_some() && most <= 5.5 && (c.at.y - 5.5).abs() < 1e-9, "{} m down at most, and he is at {}", most, c.at.y);
    }
}
