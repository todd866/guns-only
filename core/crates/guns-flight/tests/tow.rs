//! A jet behind the tug, in numbers.

use guns_core::V3;
use guns_core::math::wrap_pi;
use guns_core::units::to_deg;
use guns_flight::car::makes::TUG;
use guns_flight::car::tow::{EAGLE, Towed};
use guns_flight::car::{Car, Footing, Pedals};

struct Train {
    car: Car,
    jet: Towed,
    bangs: Vec<f64>,
}

impl Train {
    fn new() -> Train {
        let car = Car::new(&TUG, [0.0; 2], 0.0, 0.0);
        let jet = Towed::behind(&car, &EAGLE);
        Train { car, jet, bangs: Vec::new() }
    }
    fn run(&mut self, seconds: f64, pedals: impl Fn(&Car) -> Pedals, mut see: impl FnMut(&Train)) {
        for _ in 0..(seconds * 120.0) as usize {
            self.car.pulled = self.jet.step(&EAGLE, &self.car, 0.0, 0.0);
            let p = pedals(&self.car);
            self.car.step(&p, &|_, _| Footing::paved(0.0, V3::UP));
            if self.jet.bang > 0.35 {
                self.bangs.push(self.jet.bang);
            }
            see(self);
        }
    }
    fn heading(&self) -> f64 {
        self.car.att.forward().heading()
    }
}

fn at(speed: f64, steer: f64) -> impl Fn(&Car) -> Pedals {
    move |c| Pedals { steer, go: ((speed - c.speed()) * 0.35).clamp(-0.25, 0.35), ..Default::default() }
}

#[test]
fn a_gentle_foot_moves_it_without_a_bang() {
    let mut t = Train::new();
    t.run(12.0, at(2.2, 0.0), |_| ());
    println!("gently: {:.2} m/s, jet {:.2}, bangs {:?}", t.car.speed(), t.jet.speed, t.bangs);
    assert!((t.jet.speed - t.car.speed()).abs() < 0.1 && t.car.speed() > 1.8 && t.bangs.is_empty());
    let mut rough = Train::new();
    rough.run(3.0, |_| Pedals { go: 1.0, ..Default::default() }, |_| ());
    rough.run(2.0, |_| Pedals { go: -1.0, ..Default::default() }, |_| ());
    println!("roughly: bangs {:?}", rough.bangs);
    assert!(!rough.bangs.is_empty());
}

/// Round a corner the nose follows late, the main wheels cut inside, and the tail goes out the other way.
#[test]
fn it_follows_late_cuts_the_corner_and_swings_its_tail() {
    let mut t = Train::new();
    t.run(10.0, at(2.0, 0.0), |_| ());
    let (line, tail) = (t.jet.at[0], t.jet.place(&EAGLE, -4.0, -8.4)[0]);
    let mut late = 0.0;
    let mut swung = 0.0f64;
    let mut most = 0.0f64;
    let (mut time, mut car_at, mut jet_at) = (0.0, 0.0, 0.0);
    t.run(16.0, |c| Pedals { steer: if to_deg(c.att.forward().heading()) < 86.0 { 0.35 } else { 0.0 }, ..at(2.0, 0.0)(c) }, |t| {
        time += 1.0 / 120.0;
        if car_at == 0.0 && to_deg(t.heading()) > 45.0 { car_at = time; }
        if jet_at == 0.0 && to_deg(t.jet.heading) > 45.0 { jet_at = time; }
        late = jet_at - car_at;
        swung = swung.min(t.jet.place(&EAGLE, -4.0, -8.4)[0] - tail);
        most = most.max(to_deg(t.jet.wheel).abs());
    });
    println!("{late:.1} s late, the tail out by {:.2} m, the nose wheel at most {most:.0} degrees, ends at {:.0} degrees, bangs {:?}, from line {line:.1}", -swung, to_deg(t.jet.heading), t.bangs);
    assert!(late > 1.5 && swung < -0.4 && (60.0..90.0).contains(&to_deg(t.jet.heading)) && most < 60.0);
}

/// Backwards it folds up unless somebody steers against it.
#[test]
fn backwards_it_folds_up() {
    let mut t = Train::new();
    t.car.vel = V3::ZERO;
    t.jet.heading = 0.03;
    let mut folds = 0.0f64;
    t.run(14.0, |c| Pedals { brake: 0., steer: 0.0, go: ((1.2 + c.speed()) * 0.35).clamp(-0.25, 0.35), reverse: true, handbrake: false }, |t| folds = folds.max(to_deg(wrap_pi(t.heading() - t.jet.heading)).abs()));
    println!("backwards: folds to {folds:.0} degrees, {:.1} m/s", t.car.speed());
    assert!(folds > 25.0 && t.car.pos.is_finite());
}
