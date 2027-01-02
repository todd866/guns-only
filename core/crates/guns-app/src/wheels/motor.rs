//! What the engine does, for the ear and the dials. Use the driven ratio when the car has a gearbox.

use guns_core::math::{lag, lerp};
use guns_flight::car::Car;

#[derive(Clone, Copy, Debug)]
pub struct Motor {
    pub(super) gear: usize,
    /// Turns a second.
    pub revs: f64,
    pub work: f64,
    /// Signed engine load derived from the car's real physics: positive under drive torque (0..1),
    /// negative under engine-braking overrun (-1..0).
    pub load: f64,
    /// Seconds since it changed gear.
    since: f64,
}

/// The fastest in each gear, m/s, and turns a second when idle and at the most.
pub struct Box {
    gears: &'static [f64],
    pub idle: f64,
    pub most: f64,
}
pub static TUGS: Box = Box { gears: &[4.5, 12.0], idle: 11.0, most: 40.0 };
pub static TRUCKS: Box = Box { gears: &[7.0, 12.5, 19.0, 28.0, 46.0], idle: 11.5, most: 78.0 };
pub static RALLYS: Box = Box { gears: &guns_flight::car::RALLY_REDLINE, idle: 15.0, most: 118.0 };
pub static BUGGYS: Box = Box { gears: &[9.0, 15.0, 22.0, 31.0, 43.0], idle: 18.0, most: 130.0 };
pub static RC: Box = Box { gears: &[14.], idle: 0., most: 420. };
pub static KARTS: Box = Box { gears: &[27.5], idle: 26.0, most: 177.0 };
pub static COUPES: Box = Box { gears: &[14.0, 23.0, 33.0, 45.0, 56.0, 68.0], idle: 11.0, most: 102.0 };
pub static TOURERS: Box = Box { gears: &[10.0, 17.0, 25.0, 34.0, 44.0, 54.0], idle: 12.0, most: 96.0 };

pub static ARCS: Box = Box { gears: &[71.], idle: 0., most: 119. };
pub static FLUXES: Box = Box { gears: &[45.], idle: 0., most: 110. };
pub static JADES: Box = Box { gears: &[69.], idle: 0., most: 116. };

impl Motor {
    pub fn new(b: &Box) -> Motor {
        Motor { gear: 0, revs: b.idle, work: 0.0, load: if b.idle==0. { 0. } else { 0.08 }, since: 9.0 }
    }

    /// Active forward gear, counted from 1.
    pub fn gear(&self) -> usize {
        self.gear + 1
    }

    /// Brief clutch pedal press right after a gear change (0..1).
    pub(super) fn shift_clutch(&self) -> f64 {
        if self.since < 0.35 {
            1.0 - guns_core::math::smoothstep(self.since, 0.08, 0.35)
        } else {
            0.0
        }
    }

    /// Once for each picture.
    pub fn follow(&mut self, b: &Box, car: &Car, dt: f64) {
        self.since += dt;
        self.work += (car.push - self.work) * lag(dt, 0.08);
        let speed = car.speed().abs();
        if car.electrified() {
            let front = car.make.drives_front;
            let tread = |i:usize| car.wheels[i].rim_speed.abs();
            let axle = 0.5*(front*(tread(0)+tread(1))+(1.-front)*(tread(2)+tread(3)));
            let shaft = (axle / b.gears[0]).min(1.)*b.most;
            self.revs += (shaft-self.revs)*lag(dt,0.036);
            let braking = (car.regen/4.).clamp(0.,1.)*((speed-0.4)/5.).clamp(0.,1.);
            let load = if car.push>0.01 {car.push} else {-braking};
            self.load += (load-self.load)*lag(dt,0.045);
            return;
        }
        if let Some(gear) = car.gear_index() {
            self.gear = gear;
        } else {
            let share = speed / b.gears[self.gear];
            if self.since > 0.7 {
                // With a heavy foot it holds on to a gear for longer.
                if share > 0.55 + 0.38 * self.work && self.gear + 1 < b.gears.len() {
                    (self.gear, self.since) = (self.gear + 1, 0.0);
                } else if share < 0.30 + 0.12 * self.work && self.gear > 0 {
                    (self.gear, self.since) = (self.gear - 1, 0.0);
                }
            }
        }
        // Wheels that spin let it run away, and it slips a little as it sets off.
        let spins = if car.gear_index().is_some() {
            // All four wheels drive. Side force alone cannot flare the engine.
            let rims = car.wheels.iter().map(|w| w.rim_speed).sum::<f64>().abs()*0.25;
            ((rims-speed)/(0.75*b.gears[self.gear])).clamp(0.,1.) * self.work
        } else {
            car.wheels[2..].iter().map(|w| (w.asked - 1.0).clamp(0.0, 1.0)).fold(0.0, f64::max) * self.work
        };
        let road = speed / b.gears[self.gear];
        let running = if car.gear_index().is_some() { road + 0.75*spins } else { road.max(0.75*spins) };
        let share = running.max(0.32 * self.work).min(1.05);
        self.revs += (lerp(b.idle, b.most, share) - self.revs) * lag(dt, 0.10);
        // Real load from tyre push, throttle, and engine-braking overrun.
        let target_load = if car.push > 0.01 {
            let most_pull = car.make.pull.min(car.make.power / speed.max(0.5));
            let forward = car.att.forward();
            let push = car.wheels.iter().map(|w| w.push.dot(forward)).sum::<f64>().abs();
            let traction = (push / most_pull.max(1.0)).clamp(0.0, 1.0);
            (0.20 * self.work + 0.80 * traction.max(0.55 * self.work) * (1.0 - 0.30 * spins)).clamp(0.05, 1.0)
        } else if speed > 1.5 && self.revs > b.idle * 1.10 {
            let over = ((self.revs - b.idle) / (b.most - b.idle).max(1.0)).clamp(0.0, 1.0);
            -(0.25 + 0.75 * over)
        } else {
            0.08
        };
        self.load += (target_load - self.load) * lag(dt, 0.06);
    }
}

#[test]
fn rally_shifts_at_the_tyres_regardless_of_picture_rate() {
    use guns_core::{DT,V3};
    use guns_flight::car::{Footing,Pedals,makes::{RALLY,KART}};
    let flat = |_,_| Footing::paved(0.,V3::UP);
    let mut car = Car::new(&RALLY,[0.;2],0.,0.);
    assert_eq!(Car::new(&KART,[0.;2],0.,0.).gear_index(),None);
    let mut motors = [Motor::new(&RALLYS);3];
    let mut seen = vec![1];
    let mut force = Vec::new();
    for tick in 1..=1440 {
        car.step(&Pedals { go: if tick <= 720 { 1. } else { -1. }, ..Pedals::default() },&flat);
        let gear = car.gear_index().unwrap()+1;
        if seen.last() != Some(&gear) {
            println!("tick {tick} gear {gear} at {:.2} m/s",car.speed());
            seen.push(gear);
        }
        for (motor,n) in motors.iter_mut().zip([1,2,4]) {
            if tick % n == 0 {
                motor.follow(&RALLYS,&car,DT*f64::from(n));
                assert_eq!(motor.gear(),gear);
            }
        }
        if seen.len() == 2 && force.len() < 16 {
            force.push(car.wheels.iter().map(|w| w.push.dot(car.att.forward())).sum::<f64>());
        }
    }
    println!("first change at tyres {force:.0?}");
    assert_eq!(seen,[1,2,3,4,5,4,3,2,1]);
    assert!(force[6] < 0.94*force[0] && force[12] > 1.06*force[6]);
    assert!(car.speed().abs() < 0.1);
}
pub static PLOUGHS: Box = Box { gears: &[4.,8.,14.,22.3], idle: 10., most: 39. };
pub static FIRE_ENGINES: Box = Box { gears: &[5.0, 10.0, 16.5, 22.5, 28.5], idle: 10.5, most: 42.0 };
