//! Verify that real `guns_flight::car::Car` physics produces coherent idle, pull, shift, and overrun states
//! for `guns_engine::DriveState`.

use guns_core::{DT, V3};
use guns_engine::DriveState;
use guns_flight::car::makes::PICKUP;
use guns_flight::car::{Car, Footing, Pedals};

/// Mirrors `guns_app::wheels::motor::Motor` for `TRUCKS` so `guns-engine` tests can drive the real `Car`
/// simulation without creating a cyclic dependency on `guns-app`.
struct Gearbox {
    gears: [f64; 5],
    idle: f64,
    most: f64,
    gear: usize,
    revs: f64,
    work: f64,
    load: f64,
    since: f64,
}

impl Gearbox {
    fn truck() -> Gearbox {
        Gearbox { gears: [7.0, 12.5, 19.0, 28.0, 46.0], idle: 11.5, most: 78.0, gear: 0, revs: 11.5, work: 0.0, load: 0.08, since: 9.0 }
    }

    fn follow(&mut self, car: &Car, dt: f64) -> DriveState {
        self.since += dt;
        self.work += (car.push - self.work) * guns_core::math::lag(dt, 0.08);
        let speed = car.speed().abs();
        let share = speed / self.gears[self.gear];
        if self.since > 0.7 {
            if share > 0.55 + 0.38 * self.work && self.gear + 1 < self.gears.len() {
                (self.gear, self.since) = (self.gear + 1, 0.0);
            } else if share < 0.30 + 0.12 * self.work && self.gear > 0 {
                (self.gear, self.since) = (self.gear - 1, 0.0);
            }
        }
        let spins = car.wheels[2..].iter().map(|w| (w.asked - 1.0).clamp(0.0, 1.0)).fold(0.0, f64::max) * self.work;
        let share = (speed / self.gears[self.gear]).max(0.32 * self.work).max(0.75 * spins).min(1.05);
        self.revs += (guns_core::math::lerp(self.idle, self.most, share) - self.revs) * guns_core::math::lag(dt, 0.10);
        let target_load = if car.push > 0.01 {
            let most_pull = car.make.pull.min(car.make.power / speed.max(0.5));
            let forward = car.att.forward();
            let push = car.wheels.iter().map(|w| w.push.dot(forward)).sum::<f64>().abs();
            let traction = (push / most_pull.max(1.0)).clamp(0.0, 1.0);
            (0.20 * self.work + 0.80 * traction.max(0.55 * self.work) * (1.0 - 0.30 * spins)).clamp(0.05, 1.0)
        } else if speed > 1.5 && self.revs > self.idle * 1.10 {
            let over = ((self.revs - self.idle) / (self.most - self.idle).max(1.0)).clamp(0.0, 1.0);
            -(0.25 + 0.75 * over)
        } else {
            0.08
        };
        self.load += (target_load - self.load) * guns_core::math::lag(dt, 0.06);
        DriveState::from_heard(self.revs as f32, self.work as f32, self.load as f32, (self.gear + 1) as f32, speed as f32, 0.0)
    }
}

#[test]
fn pickup_physics_drives_idle_pull_shifts_and_overrun() {
    let flat = |_: f64, _: f64| Footing::paved(0.0, V3::UP);
    let mut car = Car::new(&PICKUP, [0.0, 0.0], 0.0, 0.0);
    let mut box_ = Gearbox::truck();

    // 1. Settle at idle for 1 s.
    let mut idle = DriveState::default();
    for _ in 0..120 {
        car.step(&Pedals::default(), &flat);
        idle = box_.follow(&car, DT);
    }
    assert!((650.0..=730.0).contains(&idle.rpm), "idle rpm {}", idle.rpm);
    assert!(idle.throttle < 0.01 && idle.load > 0.0 && idle.load < 0.2 && idle.gear == 1);
    assert!(!idle.is_overrun(690.0));

    // 2. Full-throttle pull for 10 s: speed rises, gears shift up, load stays strongly positive.
    let mut max_gear = 1u8;
    let mut peak_rpm = 0.0f32;
    let mut peak_load = 0.0f32;
    for _ in 0..(10 * 120) {
        car.step(&Pedals { go: 1.0, ..Default::default() }, &flat);
        let s = box_.follow(&car, DT);
        max_gear = max_gear.max(s.gear);
        peak_rpm = peak_rpm.max(s.rpm);
        peak_load = peak_load.max(s.load);
    }
    assert!(max_gear >= 4, "expected upshifts through 4th+, got {max_gear}");
    assert!(peak_rpm > 3_800.0, "expected pull peak rpm > 3800, got {peak_rpm}");
    assert!(peak_load > 0.75, "expected positive pull load, got {peak_load}");

    // 3. Lift completely off throttle for 4 s: engine enters negative-load overrun and decelerates.
    let mut saw_overrun = false;
    let mut min_load = 0.0f32;
    for _ in 0..(4 * 120) {
        car.step(&Pedals::default(), &flat);
        let s = box_.follow(&car, DT);
        if s.is_overrun(690.0) {
            saw_overrun = true;
        }
        min_load = min_load.min(s.load);
    }
    assert!(saw_overrun, "expected overrun state after lift-off");
    assert!(min_load < -0.35, "expected negative engine-braking load, got {min_load}");
}
