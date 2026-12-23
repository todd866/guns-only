//! Something on four wheels: springs, tyres that grip and then slide, and a body that leans on them.
//!
//! Each wheel stands on a spring at its corner. Under it is a patch of rubber with so much grip to spend, on turning and
//! on going or stopping together. Spend more than there is and it slides, with a little less than it had. All that a car
//! does comes from that. The numbers of each vehicle are in makes.rs.

pub mod makes;

pub use makes::Make;

use guns_core::math::{G0, approach, atan, atan2, cos, sin, sq, tan};
use guns_core::{DT, Quat, V3, v3};

/// What a wheel finds at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    /// Metres above sea level.
    pub height: f64,
    /// Straight out of the ground.
    pub normal: V3,
    /// Share of a wheel's weight that it can push sideways with. Dry concrete is 1.
    pub grip: f64,
    /// Share of a wheel's weight that holds it back as it rolls.
    pub soft: f64,
    /// Height of the bumps, metres.
    pub rough: f64,
}

impl Footing {
    pub fn paved(height: f64, normal: V3) -> Footing {
        Footing { height, normal, grip: 1.0, soft: 0.012, rough: 0.002 }
    }
}

/// What hands and feet ask for, for one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pedals {
    /// -1 left to 1 right.
    pub steer: f64,
    /// 1 is all of the engine, and below nothing all of the brake.
    pub go: f64,
    /// From a standstill, backwards.
    pub reverse: bool,
    /// Holds the back wheels still.
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// How far its spring is pressed, metres.
    pub press: f64,
    /// Newtons on the ground.
    pub load: f64,
    /// Radians to the right.
    pub turned: f64,
    /// How far round it has rolled, radians.
    pub rolled: f64,
    /// Share of all its grip that is asked for. Over 1 it slides.
    pub asked: f64,
    /// How fast the rubber goes over the ground, m/s.
    pub slips: f64,
    /// Where it touches.
    pub at: V3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub make: &'static Make,
    /// Its centre of weight.
    pub pos: V3,
    pub att: Quat,
    pub vel: V3,
    /// Radians a second, in the world's axes.
    pub spin: V3,
    /// Front left, front right, back left, back right.
    pub wheels: [Wheel; 4],
    /// Of the front wheels, before the outer one is let off a little.
    pub steer: f64,
    /// How much of the engine is at work, 0..1, in its own time.
    pub push: f64,
    /// How hard it was hit in this tick, m/s.
    pub hit: f64,
    /// Newtons that something on a bar pulls with, and where. Set for each tick by whoever tows.
    pub pulled: Option<(V3, V3)>,
    /// How it is helped out of a slide, radians a second each second.
    kind: f64,
}

const PARTS: usize = 2;
const STEP: f64 = DT / PARTS as f64;

impl Car {
    /// Standing on its wheels. `height` is the ground's.
    pub fn new(make: &'static Make, at: [f64; 2], heading: f64, height: f64) -> Car {
        let pos = v3(at[0], height + make.high, at[1]);
        Car { make, pos, att: Quat::from_heading_pitch_bank(heading, 0.0, 0.0), vel: V3::ZERO, spin: V3::ZERO, wheels: Default::default(), steer: 0.0, push: 0.0, hit: 0.0, pulled: None, kind: 0.0 }
    }

    /// Along its own nose, m/s.
    pub fn speed(&self) -> f64 {
        self.vel.dot(self.att.forward())
    }
    /// The middle of it on the ground, for a drawing whose own middle is there.
    pub fn floor(&self) -> V3 {
        self.pos - self.att.up() * self.make.high
    }
    /// Metres right, up from the ground and ahead of the middle, to a place in the world.
    pub fn place(&self, right: f64, up: f64, ahead: f64) -> V3 {
        self.floor() + self.att.rotate(v3(right, up, ahead))
    }

    /// One tick.
    pub fn step(&mut self, pedals: &Pedals, under: &dyn Fn(f64, f64) -> Footing) {
        self.hit = 0.0;
        let m = self.make;
        let speed = self.speed();
        // Quick hands at a walk, small ones at speed. The wheels point where it is going when it slides, as a hand would let
        // them, so that a slide can be held by anybody.
        let side = self.vel.dot(self.att.right());
        let sliding = if speed > 5.0 { atan2(side, speed).clamp(-0.6, 0.6) } else { 0.0 };
        let most = m.most_turn / (1.0 + sq(speed / m.calm));
        let wanted = (pedals.steer.clamp(-1.0, 1.0) * most + m.catches * sliding).clamp(-m.most_turn, m.most_turn);
        self.steer = approach(self.steer, wanted, m.turns * DT);
        self.push = approach(self.push, pedals.go.max(0.0), DT / 0.12);
        // Past the angle at which a slide is still a slide, something holds it that no real truck has: a kind hand.
        let on_ground = self.wheels.iter().any(|w| w.load > 0.0);
        self.kind = if on_ground && !pedals.handbrake && self.vel.length() > 3.0 {
            let off = atan2(-side, speed);
            let over = (off.abs() - m.slides_to).max(0.0);
            let turning = self.spin.dot(self.att.up());
            if over > 0.0 && off.abs() < 2.2 { -off.signum() * 9.0 * over.min(0.5) - 3.5 * turning * (over * 6.0).min(1.0) * f64::from(u8::from(turning * off > 0.0)) } else { 0.0 }
        } else {
            0.0
        };
        for _ in 0..PARTS {
            self.part(pedals, speed, under);
        }
    }

    fn part(&mut self, pedals: &Pedals, speed: f64, under: &dyn Fn(f64, f64) -> Footing) {
        let m = self.make;
        let (up, forward) = (self.att.up(), self.att.forward());
        let mut force = V3::UP * (-m.weight * G0);
        let mut twist = V3::ZERO;
        // The air, and what the engine can do at this speed.
        let fast = self.vel.length();
        force = force - self.vel * (0.5 * 1.2 * m.blunt * fast);
        let way = if pedals.reverse { -1.0 } else { 1.0 };
        let limit = if pedals.reverse { m.back_speed } else { m.top_speed };
        let going = (speed * way).max(0.0);
        let most = m.pull.min(m.power / going.max(0.5)) * ((limit - going) / (0.12 * limit)).clamp(0.0, 1.0);
        let engine = way * self.push * most;
        let braking = (-pedals.go).clamp(0.0, 1.0);
        let (fronts, backs) = (tan(self.steer), -tan(m.crabs * self.steer));
        let round = (fronts - backs) / (m.front + m.back);
        for i in 0..4 {
            let (hand, front) = (if i % 2 == 0 { -1.0 } else { 1.0 }, i < 2);
            let ahead = if front { m.front } else { -m.back };
            let mount = self.pos + self.att.rotate(v3(hand * m.track * 0.5, m.hangs() - m.high, ahead));
            let ground = under(mount.x, mount.z);
            // The bumps come by as it rolls.
            let bump = ground.rough * (sin(mount.x * 2.9 + mount.z * 0.7) + sin(mount.z * 3.7 - mount.x * 1.1));
            let long = (mount.y - ground.height - bump) / up.y.max(0.3);
            let press = m.reach + m.radius - long;
            let wheel = &mut self.wheels[i];
            // Each end's springs are as strong as what they carry.
            let part = if front { m.back } else { m.front } * 2.0 / (m.front + m.back);
            let (share, spring) = (m.weight / 4.0, m.spring * part);
            // Every wheel points along its own circle, and the inner one's is smaller.
            let turned = atan((if front { fronts } else { backs }) / (1.0 - hand * 0.5 * m.track * round).max(0.2));
            (wheel.turned, wheel.press) = (turned, press.clamp(0.0, m.reach));
            wheel.at = mount - up * long.min(m.reach + m.radius);
            let rolls = |w: &mut Wheel, v: f64| w.rolled = (w.rolled + v / m.radius * STEP) % core::f64::consts::TAU;
            if press <= 0.0 || up.y < 0.3 {
                (wheel.load, wheel.asked, wheel.slips) = (0.0, 0.0, 0.0);
                rolls(wheel, speed);
                continue;
            }
            let arm = wheel.at - self.pos;
            let v = self.vel + self.spin.cross(arm);
            let stop = 6.0 * spring * (press - m.reach).max(0.0);
            let load = (spring * press + stop - m.damper * part * v.dot(up)).clamp(0.0, 6.0 * share * G0);
            let n = ground.normal;
            let along = (self.att.rotate(v3(sin(turned), 0.0, cos(turned)))).reject(n).unit_or(forward);
            let across = n.cross(along);
            let (roll, slide) = (v.dot(along), v.dot(across));
            let grip = m.grip * ground.grip * load * if front { 1.0 } else { m.tail_grip };
            // What would stop it dead in one step, and never more than that, or it shakes at rest.
            let dead = 0.45 * share / STEP;
            let held = pedals.handbrake && !front;
            let (mut go, turn);
            if held {
                let fast = (sq(roll) + sq(slide)).sqrt();
                let all = (0.82 * grip).min(dead * fast);
                (go, turn) = (-all * roll / fast.max(1e-6), -all * slide / fast.max(1e-6));
                (wheel.asked, wheel.slips) = (if fast > 0.4 { 1.4 } else { 0.0 }, fast);
            } else {
                let drives = if front { m.drives_front } else { 1.0 - m.drives_front } * 0.5;
                let stopping = braking * if front { m.brakes_front } else { 1.0 - m.brakes_front } * 0.5 * m.brakes * m.weight * G0;
                let still = stopping + ground.soft * load + if self.push == 0.0 { m.engine_brakes * share } else { 0.0 };
                go = engine * drives - still.min(dead * roll.abs()) * roll.signum();
                let angle = atan(slide / (roll.abs() + 0.8));
                // Up to its peak at some degrees, and a little less beyond.
                let curve = sin(1.45 * atan(angle.abs() * m.keen));
                let asked_go = go.abs() / grip.max(1.0);
                // A wheel that spins pushes a little less than one that is about to, and still holds the side a little:
                // that is what a slide hangs on.
                go = go.clamp(-m.spins * grip, m.spins * grip);
                // Whatever is spent on going is not there for turning.
                let left = (sq(grip) - sq(go)).max(0.0).sqrt();
                turn = -slide.signum() * (curve * left).min(dead * slide.abs());
                wheel.asked = asked_go.max(angle.abs() * m.keen / 1.9 * if roll.abs() + slide.abs() > 1.5 { 1.0 } else { 0.0 });
                wheel.slips = slide.abs() + if asked_go > 1.0 { 3.0 * (asked_go - 1.0) } else { 0.0 };
            }
            if !held {
                rolls(wheel, roll);
            }
            wheel.load = load;
            let push = along * go + across * turn;
            // The ground pushes straight out of itself, whichever way the car leans.
            force = force + n * load + push;
            // A little of the tyres' push goes in higher up than the road, which is what a bar between the springs does.
            twist = twist + arm.cross(n * load) + (arm + up * (m.stiff * m.high)).cross(push);
        }
        if let Some((pull, at)) = self.pulled {
            force = force + pull;
            twist = twist + (at - self.pos).cross(pull);
        }
        self.vel = self.vel + force * (STEP / m.weight);
        // Turning is worked out in its own axes, where how hard it is to turn does not change.
        let mine = self.att.unrotate(twist);
        let mut w = self.att.unrotate(self.spin);
        let [a, b, c] = m.lazy;
        w.y += self.kind * STEP;
        // It may go up on two wheels, and then it comes down on four: nobody here has to be pulled out of a car.
        if up.y < 0.85 {
            let back = self.att.unrotate(up.cross(V3::UP));
            w = w + back * (9.0 * STEP / 0.5) - v3(w.x, 0.0, w.z) * (2.5 * STEP);
        }
        w = w + v3(mine.x / (m.weight * a), mine.y / (m.weight * b), mine.z / (m.weight * c)) * STEP;
        w = w * (1.0 - 0.25 * STEP);
        self.spin = self.att.rotate(w);
        self.pos = self.pos + self.vel * STEP;
        // The floor of it lies on the ground when the springs have no more to give.
        let ground = under(self.pos.x, self.pos.z);
        let low = ground.height + 0.45 * m.high - self.pos.y;
        if low > 0.0 {
            self.pos.y += low;
            let into = self.vel.dot(ground.normal).min(0.0);
            self.vel = (self.vel - ground.normal * into) * (1.0 - 2.0 * STEP);
        }
        let turn = self.spin.length();
        if turn > 1e-9 {
            self.att = (Quat::from_axis_angle(self.spin * (1.0 / turn), turn * STEP) * self.att).normalized();
        }
    }

    /// Its outline from above: right and ahead of the middle.
    pub fn corners(&self) -> [V3; 4] {
        let m = self.make;
        [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]].map(|[a, b]| self.place(a * m.wide * 0.5, 0.5, if b > 0.0 { m.nose } else { -m.tail }))
    }

    /// Something solid is `deep` metres inside it at a place. It is pushed out, and gives a little: nothing here breaks.
    pub fn bump(&mut self, at: V3, out: V3, deep: f64, vel: V3) {
        let m = self.make;
        self.pos = self.pos + out * (deep.min(0.25) * 0.6);
        let arm = (at - self.pos).flat();
        let v = self.vel + self.spin.cross(arm) - vel;
        let into = -v.dot(out);
        if into <= 0.0 {
            return;
        }
        let lever = arm.cross(out).y;
        let heavy = 1.0 / m.weight + sq(lever) / (m.weight * m.lazy[1]);
        let give = 1.15 * into / heavy;
        let scrape = v.reject(out).flat();
        let rub = scrape.unit_or(V3::ZERO) * -(0.25 * give).min(scrape.length() / heavy * 0.5);
        let push = out * give + rub;
        self.vel = self.vel + push * (1.0 / m.weight);
        self.spin = self.spin + V3::UP * (arm.cross(push).y / (m.weight * m.lazy[1]));
        self.hit = self.hit.max(into);
    }
}
