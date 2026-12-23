//! The things that are taught in it, each flown the way the manual says, to see that the aircraft does what the manual
//! says it will. Paragraphs are those of [4] in `trainer/data.rs`.
//!
//! `cargo test -p guns-flight --test trainer -- --nocapture flying` prints what each came to.

use crate::*;
use guns_core::math::wrap_pi;

/// A flight with a few things written down.
struct Sortie {
    t: Trainer,
    arm: Arm,
    hands: Hands,
    highest: f64,
    lowest: f64,
    slowest: f64,
    most_g: f64,
    from: V3,
    seconds: f64,
    asked: f64,
}

impl Sortie {
    fn at(pounds: f64, feet: f64, kt: f64, help: Help) -> Sortie {
        let air = Atmosphere::Standard.at(feet * FT);
        let mut tas = kt * KT;
        for _ in 0..30 {
            tas *= kt * KT / guns_flight::calibrated(tas, &air);
        }
        let mut t = level(pounds, feet, tas, 0.0, false);
        t.help = help;
        let levers = [t.lever(); 2];
        let from = t.pos;
        Sortie { t, arm: Arm::default(), hands: Hands { levers, ..Default::default() }, highest: from.y, lowest: from.y, slowest: 1e3, most_g: 1.0, from, seconds: 0.0, asked: 1.0 }
    }
    fn power(mut self, lever: f64) -> Sortie {
        self.hands.levers = [lever; 2];
        for e in &mut self.t.engines {
            e.speed = 0.5 + 0.5 * lever.min(1.0);
        }
        self
    }
    fn tick(&mut self) {
        self.t.step(&self.hands, still, &far_below);
        assert_eq!(self.t.broken, None);
        self.seconds += DT;
        self.highest = self.highest.max(self.t.pos.y);
        self.lowest = self.lowest.min(self.t.pos.y);
        self.slowest = self.slowest.min(knots(self.t.cas()));
        self.most_g = self.most_g.max(self.t.g);
    }
    /// Pull straight: the wings are kept square to the way it goes over, whichever way up.
    fn square(&self) -> f64 {
        let up = self.t.att.up().y;
        let steep = self.t.att.forward().y.abs();
        if steep > 0.95 { -0.3 * self.t.rates.x } else { (1.6 * self.t.att.right().y * up.signum() - 0.3 * self.t.rates.x).clamp(-1.0, 1.0) }
    }
    /// 4.5 to 5 G while there is speed for it, and then the light buffet: "the green donut".
    fn pull_over(&mut self, g: f64) {
        // Smoothly.
        self.asked += (g - self.asked).clamp(-2.0 * DT, 2.0 * DT);
        self.hands.pull = self.arm.load(&self.t, self.asked, 0.61);
        self.hands.roll = self.square();
        self.tick();
    }
    /// Down the far side: as hard as it takes to be level at a height, by eye.
    fn pull_out(&mut self, floor: f64) {
        let v = self.t.vel;
        let level = v.elevation();
        let turned = if self.t.att.up().y > 0.0 { guns_core::math::cos(level) } else { -guns_core::math::cos(level) };
        let radius = (self.t.pos.y - floor).max(150.0) / (1.0 - turned).max(0.02);
        self.pull_over((v.length_sq() / (radius * G0) + turned).clamp(1.0, 4.8));
    }
    /// Make the path go where a finger points: this far round and this far up.
    fn follow(&mut self, heading: f64, climb: f64) {
        let now = self.t.vel.unit();
        let to = V3::from_heading(heading, climb);
        let lift = (to - now).reject(now) * (self.t.vel.length() * 0.17) + (V3::UP * G0).reject(now);
        let (up, right) = (self.t.att.up().reject(now).unit(), self.t.att.right().reject(now).unit());
        let lean = guns_core::math::atan2(lift.dot(right), lift.dot(up));
        self.hands.roll = (0.9 * lean - 0.35 * self.t.rates.x).clamp(-1.0, 1.0);
        self.asked += (lift.length() / G0 - self.asked).clamp(-2.0 * DT, 2.0 * DT);
        self.hands.pull = self.arm.load(&self.t, self.asked.clamp(0.3, 4.0), 0.66);
        self.tick();
    }
    fn roll_to(&mut self, bank: f64) {
        for _ in 0..ticks(4.0) {
            self.hands.pull = self.arm.path(&self.t, self.t.vel.elevation().max(0.0));
            self.hands.roll = to_bank(&self.t, bank);
            self.tick();
        }
    }
    fn feet(&self, from: f64, to: f64) -> f64 {
        (to - from) / FT
    }
}

fn say(what: &str, s: &Sortie) {
    println!(
        "{what:14} {:4.0} s   up {:6.0} ft   down {:6.0} ft   slowest {:4.0} kt   most {:3.1} G   ends at {:4.0} kt",
        s.seconds, s.feet(s.from.y, s.highest), s.feet(s.lowest, s.from.y), s.slowest, s.most_g, knots(s.t.cas())
    );
}

#[test]
fn flying_loop() {
    for help in [NONE, ALL] {
        let mut s = Sortie::at(10_000.0, 8_000.0, 500.0, help).power(1.0);
        while s.t.att.up().y > 0.0 || s.seconds < 3.0 {
            s.pull_over(4.8);
            assert!(s.seconds < 60.0);
        }
        let mut top = 0.0;
        while !(s.t.att.up().y > 0.0 && s.t.vel.y > -2.0) {
            if top == 0.0 && s.t.vel.y < 0.0 {
                top = knots(s.t.cas());
            }
            s.pull_out(s.from.y);
            assert!(s.seconds < 90.0);
        }
        say("loop", &s);
        println!("               over the top at {top:.0} kt, heading off by {:.1}, {:.0} ft from where it began", to_deg(wrap_pi(s.t.vel.heading())), s.feet(s.from.y, s.t.pos.y));
        let tall = s.feet(s.from.y, s.highest);
        assert!((7_000.0..11_000.0).contains(&tall), "8,000 to 10,000 ft, 5.39.3");
        assert!((150.0..290.0).contains(&top));
        assert!(wrap_pi(s.t.vel.heading()).abs() < rad(12.0));
        assert!((s.t.pos.y - s.from.y).abs() / FT < 3_000.0 && knots(s.t.cas()) > 400.0);
    }
}

#[test]
fn flying_immelmann_and_split_s() {
    let mut s = Sortie::at(10_000.0, 8_000.0, 500.0, ALL).power(1.0);
    while !(s.t.att.up().y < 0.0 && s.t.vel.elevation() < rad(12.0)) {
        s.pull_over(4.8);
        assert!(s.seconds < 60.0);
    }
    let slow = knots(s.t.cas());
    s.roll_to(0.0);
    say("immelmann", &s);
    assert!((7_000.0..11_000.0).contains(&s.feet(s.from.y, s.highest)), "8,000 to 10,000 ft, 5.41.3");
    assert!(slow > 150.0 && (wrap_pi(s.t.vel.heading()).abs() - guns_core::math::PI).abs() < rad(15.0));

    // 200 knots, a little nose up, over on its back, and through.
    let mut s = Sortie::at(9_500.0, 18_000.0, 200.0, ALL).power(1.0);
    for i in 0..ticks(4.5) {
        s.hands.pull = if i < ticks(2.0) { s.arm.path(&s.t, rad(10.0)) } else { 0.0 };
        s.hands.roll = if i < ticks(2.0) { 0.0 } else { (0.9 * wrap_pi(guns_core::math::PI - s.t.att.heading_pitch_bank().2) - 0.35 * s.t.rates.x).clamp(-1.0, 1.0) };
        s.tick();
    }
    assert!(s.t.att.up().y < -0.9);
    s.arm = Arm::default();
    while !(s.t.att.up().y > 0.0 && s.t.vel.y > -3.0) {
        s.pull_over(4.5);
        assert!(s.seconds < 60.0);
    }
    say("split S", &s);
    let lost = s.feet(s.lowest, s.highest);
    assert!((5_500.0..10_500.0).contains(&lost), "7,000 to 10,000 ft, 5.40.3: {lost}");
    assert!((330.0..430.0).contains(&knots(s.t.cas())), "380 to 400 knots is typical");
}

/// One leaf: up at 2 to 3 G, laid on its back a quarter turn away, and through like the split S.
#[test]
fn flying_cloverleaf() {
    let mut s = Sortie::at(10_000.0, 8_000.0, 450.0, ALL).power(1.0);
    while s.t.vel.elevation() < rad(45.0) {
        s.pull_over(2.8);
        assert!(s.seconds < 30.0);
    }
    // A slow roll while the pull goes on, until it has come round to a quarter turn.
    let mut rolled = 0.0;
    let mut top = 0.0;
    while s.t.vel.y > 0.0 {
        s.asked += (2.0 - s.asked).clamp(-DT, DT);
        s.hands.pull = s.arm.load(&s.t, s.asked, 0.61);
        s.hands.roll = if rolled < rad(88.0) { (0.3 * (rad(9.0) - s.t.rates.x)).clamp(-0.2, 0.2) + 0.025 } else { -0.3 * s.t.rates.x };
        rolled += s.t.rates.x * DT;
        s.tick();
        top = knots(s.t.cas());
        assert!(s.seconds < 60.0);
    }
    while !(s.t.att.up().y > 0.0 && s.t.vel.y > -3.0) {
        s.pull_out(s.from.y);
        assert!(s.seconds < 90.0);
    }
    say("cloverleaf", &s);
    let turned = to_deg(wrap_pi(s.t.vel.heading()));
    println!("               over the top at {top:.0} kt, turned {turned:.0} degrees");
    assert!((150.0..260.0).contains(&top), "175 to 200 knots, 5.43.3");
    assert!((7_000.0..11_500.0).contains(&s.feet(s.from.y, s.highest)));
    assert!((turned.abs() - 90.0).abs() < 35.0);
}

#[test]
fn flying_lazy_eight_and_barrel_roll() {
    // Half an eight: a climbing turn that is 90 degrees banked, and slow, as the nose comes down through the horizon.
    let mut s = Sortie::at(10_000.0, 10_000.0, 380.0, ALL).power(0.9);
    let (mut over, mut banked) = (0.0, 0.0);
    let mut turned = 0.0;
    while turned < rad(172.0) {
        s.follow(turned + rad(24.0), rad(36.0) * guns_core::math::sin(2.0 * (turned + rad(12.0))));
        turned = s.t.vel.heading().max(0.0);
        if over == 0.0 && s.t.vel.y < 0.0 && s.seconds > 5.0 {
            (over, banked) = (knots(s.t.cas()), to_deg(s.t.att.heading_pitch_bank().2));
        }
        assert!(s.seconds < 90.0);
    }
    say("lazy eight", &s);
    println!("               over the top at {over:.0} kt with {banked:.0} degrees of bank");
    assert!((3_000.0..7_500.0).contains(&s.feet(s.from.y, s.highest)), "4,000 to 6,000 ft, 5.37.6");
    assert!((170.0..280.0).contains(&over), "about 200 knots, 5.37.3");

    let mut s = Sortie::at(10_000.0, 10_000.0, 390.0, ALL).power(0.9);
    let mut rolled = 0.0;
    let mut least: f64 = 9.0;
    while s.t.vel.elevation() < rad(30.0) {
        s.asked = (s.asked + 2.0 * DT).min(3.0);
        s.hands.pull = s.arm.load(&s.t, s.asked, 0.66);
        s.hands.roll = -0.3 * s.t.rates.x + 0.01;
        s.tick();
    }
    while rolled < rad(355.0) {
        // Lighter over the top, where the weight helps it round, but never light.
        let to = 1.9 + 0.6 * guns_core::math::cos(rolled);
        s.asked += (to - s.asked).clamp(-1.5 * DT, 1.5 * DT);
        s.hands.pull = s.arm.load(&s.t, s.asked, 0.66);
        s.hands.roll = (0.3 * (rad(20.0) - s.t.rates.x)).clamp(-0.4, 0.4) + 0.05;
        rolled += s.t.rates.x * DT;
        least = least.min(s.t.g);
        s.tick();
        assert!(s.seconds < 60.0);
    }
    say("barrel roll", &s);
    assert!(least > 0.3, "positive all the way round, 5.38.5: {least}");
    assert!((2_500.0..8_500.0).contains(&s.feet(s.from.y, s.highest)), "4,000 to 8,000 ft, 5.38.6");
}

/// The wing shakes first, long before; it rocks and sinks with the nose nearly level; and it flies as soon as the stick
/// is let forward, with the power left alone.
#[test]
fn flying_a_full_stall_and_out_of_it() {
    let mut s = Sortie::at(9_500.0, 18_000.0, 185.0, NONE).power(0.6);
    s.t.rates.x = 0.03;
    s.hands.pull = 0.1;
    let (mut trembled, mut heavy, mut rocked, mut dropped) = (0.0, 0.0, 0.0f64, 0.0f64);
    for _ in 0..ticks(40.0) {
        s.hands.pull = (s.hands.pull + 0.05 * DT).min(1.0);
        if s.t.gauge() < 0.8 {
            s.hands.roll = to_bank(&s.t, 0.0) * 0.3;
        } else {
            s.hands.roll = 0.0;
        }
        s.tick();
        let (_, nose, bank) = s.t.att.heading_pitch_bank();
        rocked = rocked.max(bank.abs());
        dropped = dropped.min(nose);
        if trembled == 0.0 && s.t.buffet > 0.06 {
            trembled = knots(s.t.cas());
        }
        if heavy == 0.0 && s.t.buffet > 0.6 {
            heavy = knots(s.t.cas());
        }
    }
    let sink = -s.t.vel.y / FT * 60.0;
    println!("full stall     trembles at {trembled:.0} kt, heavy at {heavy:.0}, sinks {sink:.0} ft/min at {:.0} kt, rocks to {:.0} degrees, nose never below {:.0}", knots(s.t.cas()), to_deg(rocked), to_deg(dropped));
    assert!(trembled > 150.0 && trembled > heavy + 3.0);
    assert!(sink > 3_500.0 && rocked < rad(90.0) && dropped > rad(-30.0));
    // Let go. Nothing else.
    s.hands.pull = 0.0;
    let mut out = 0.0;
    for i in 0..ticks(12.0) {
        s.hands.roll = to_bank(&s.t, 0.0);
        s.tick();
        if out == 0.0 && s.t.gauge() < 0.6 {
            out = i as f64 * DT;
        }
    }
    println!("               and flies again {out:.1} s after the stick is let go");
    assert!(out > 0.0 && out < 3.0 && s.t.gauge() < 0.6);
}

/// The same hand on the stick does more the faster it goes, and the aircraft wants a different trim at each speed.
#[test]
fn flying_stick_and_speed() {
    println!("a quarter of a pull, and the same lean of the stick, at each speed:");
    let mut before = (0.0, 0.0);
    for kt in [160.0, 220.0, 300.0, 400.0, 500.0] {
        let mut s = Sortie::at(10_000.0, 10_000.0, kt, NONE);
        let trim = s.t.trim;
        let mut g = 0.0;
        for i in 0..ticks(3.0) {
            s.hands.pull = 0.25;
            s.tick();
            // The mean, once it has stopped bobbing.
            g += if i >= ticks(1.0) { s.t.g / ticks(2.0) as f64 } else { 0.0 };
        }
        let mut s = Sortie::at(10_000.0, 10_000.0, kt, NONE);
        for _ in 0..ticks(1.0) {
            s.hands.roll = 0.3;
            s.tick();
        }
        let roll = to_deg(s.t.rates.x);
        println!("  {kt:4.0} kt   {g:4.2} G   {roll:4.0} degrees a second   trim {trim:5.2}");
        // Past 400 the wing twists against the ailerons, and it rolls a little less.
        assert!(g > before.0 && (roll > before.1 || kt > 450.0));
        before = (g, roll);
    }
    // Slowed without trimming, the nose is heavy: 5.10.
    let mut s = Sortie::at(9_500.0, 10_000.0, 300.0, NONE);
    s.hands.levers = [0.2; 2];
    while knots(s.t.cas()) > 180.0 {
        s.hands.pull = s.arm.path(&s.t, 0.0);
        s.hands.roll = to_bank(&s.t, 0.0);
        s.tick();
    }
    println!("  trimmed for 300 kt and flown at 180: a pull of {:.0} lb to stay level", s.t.stick_force);
    assert!(s.t.stick_force > 3.0);
    // With help, it is trimmed for him as soon as he lets go.
    s.t.help = ALL;
    s.hands.levers = [0.62; 2];
    for _ in 0..ticks(14.0) {
        s.hands.pull = 0.0;
        s.hands.roll = to_bank(&s.t, 0.0);
        s.tick();
    }
    println!("  let go with help: {:.2} G, path {:.1} degrees", s.t.g, to_deg(s.t.vel.elevation()));
    assert!((s.t.g - 1.0).abs() < 0.12);
}

/// Wheels down and slow, a full kick of rudder and off again. After a moment it rolls right over on its side: 5.11.
#[test]
fn flying_rudder_when_slow() {
    let mut s = Sortie::at(9_000.0, 12_000.0, 150.0, NONE);
    s.t.surfaces.gear = 1.0;
    s.hands.gear = true;
    s.hands.levers = [0.82; 2];
    for _ in 0..ticks(5.0) {
        s.hands.pull = s.arm.load(&s.t, 1.0 + 1.5 * (0.80 - s.t.gauge()), 0.84);
        s.hands.roll = to_bank(&s.t, 0.0);
        s.tick();
    }
    let start = s.t.gauge();
    let (mut most, mut late) = (0.0f64, 0.0);
    for i in 0..ticks(4.5) {
        s.hands.yaw = if i < ticks(0.9) { 1.0 } else { 0.0 };
        s.hands.roll = 0.0;
        s.tick();
        let bank = s.t.att.heading_pitch_bank().2;
        most = most.max(bank);
        if late == 0.0 && bank > rad(20.0) {
            late = i as f64 * DT;
        }
    }
    println!("rudder kick at {start:.2} on the gauge: 20 degrees of bank after {late:.1} s, and {:.0} in the end", to_deg(most));
    assert!(late > 0.5 && late < 2.5 && most > rad(45.0) && most < rad(150.0));
}

/// Below flying speed with the nose high, pushed to half a G it still answers: 5.20.
#[test]
fn flying_slow_and_light() {
    let mut s = Sortie::at(9_500.0, 14_000.0, 260.0, NONE).power(0.7);
    while s.t.vel.elevation() < rad(50.0) && knots(s.t.cas()) > 150.0 {
        s.hands.pull = s.arm.load(&s.t, 2.2, 0.75);
        s.hands.roll = s.square();
        s.tick();
    }
    let mut worst: f64 = 0.0;
    while knots(s.t.cas()) < 180.0 || s.t.vel.y > 0.0 {
        s.hands.pull = s.arm.load(&s.t, 0.45, 0.6);
        s.hands.roll = s.square();
        s.tick();
        worst = worst.max(s.t.gauge());
        assert!(s.seconds < 60.0);
    }
    println!("nose high and out of speed: {:.0} kt at the slowest, gauge never past {worst:.2}", s.slowest);
    assert!(worst < 0.95 && s.slowest < 165.0);
}

/// 5.22: the flaps come up at approach speed, and it is a stall coming on. From all to half, it speeds up.
#[test]
fn flying_flaps_up_too_soon() {
    let mut ends = Vec::new();
    for (from, to) in [(0.6, 0.0), (1.0, 0.6)] {
        let mut s = Sortie::at(9_000.0, 3_000.0, 155.0, NONE);
        s.t = along(9_000.0, 3_000.0, V3::FORWARD * (155.0 * KT * 1.045), from, true);
        let lever = s.t.lever();
        s.hands = Hands { levers: [lever; 2], gear: true, flaps: to, ..Default::default() };
        for _ in 0..ticks(12.0) {
            s.hands.pull = s.arm.path(&s.t, 0.0);
            s.hands.roll = to_bank(&s.t, 0.0);
            s.tick();
        }
        println!("flaps from {from} to {to}: {:.0} kt, gauge {:.2}, shaking {:.2}", knots(s.t.cas()), s.t.gauge(), s.t.buffet);
        ends.push((knots(s.t.cas()), s.t.gauge(), s.t.buffet));
    }
    assert!(ends[0].1 > ends[1].1 + 0.1 && ends[0].2 > 0.09, "nearer the stall, and it shakes");
    assert!(ends[1].0 > 160.0, "faster");
}

/// Half flaps, one engine at 60 per cent, on the approach: the good one goes to full burner, and it climbs away. On full
/// dry power alone it hardly can.
#[test]
fn flying_away_on_one_engine() {
    let mut climbs = Vec::new();
    for lever in [2.0, 1.0] {
        let mut t = along(9_000.0, 600.0, V3::from_heading(0.0, -rad(3.0)) * (155.0 * KT), 0.6, true);
        let mut arm = Arm::default();
        let mut most: f64 = 0.0;
        let on_the_path = t.lever();
        for i in 0..ticks(22.0) {
            let going = i > ticks(3.0);
            // He keeps the speed and takes what climb there is, foot on the good engine's side.
            let fast = knots(t.cas()) - 155.0;
            let path = if going { rad((0.5 * fast).clamp(-3.0, 8.0)) } else { rad(-3.0) };
            let h = Hands {
                pull: arm.path(&t, path),
                roll: to_bank(&t, 0.0),
                yaw: (3.0 * t.beta() - 0.2 * t.rates.z).clamp(-1.0, 1.0),
                levers: [0.2, if going { lever } else { 1.6 * on_the_path }],
                flaps: 0.6,
                gear: !going || i < ticks(8.0),
                ..Default::default()
            };
            t.step(&h, still, &far_below);
            most = most.max(t.beta().abs());
        }
        let climb = t.vel.y / FT * 60.0;
        println!("one engine, {}: {climb:.0} ft/min at {:.0} kt, slipping {:.1} degrees at most", if lever > 1.0 { "burner" } else { "dry" }, knots(t.cas()), to_deg(most));
        climbs.push(climb);
    }
    assert!(climbs[0] > 400.0 && climbs[0] > climbs[1] + 400.0);
}

/// Down, power up with the nose held, and off again.
#[test]
fn flying_touch_and_go() {
    let mut t = along(9_200.0, 120.0, V3::from_heading(0.0, -rad(3.0)) * (157.0 * KT), 0.6, true);
    let (mut arm, mut lever) = (Arm::default(), t.lever());
    let mut down = None;
    let mut up = 0.0;
    for i in 0..ticks(60.0) {
        let high = t.pos.y - STANDS;
        let mut h = Hands { gear: true, flaps: 0.6, roll: to_bank(&t, 0.0), ..Default::default() };
        if down.is_none() {
            h.pull = arm.path(&t, -if high > 12.0 { rad(3.0) } else { rad(0.10 + 2.9 * ((high - 0.8) / 11.2).max(0.0)) });
            lever = if high < 12.0 { 0.0 } else { lever };
            down = t.touched.map(|_| (i, knots(t.cas())));
        } else {
            lever = 1.0;
            let (_, nose, _) = t.att.heading_pitch_bank();
            h.pull = (0.30 + 4.0 * (rad(7.0) - nose) - 2.0 * t.rates.y).clamp(0.0, 1.0);
            if high > 30.0 {
                up = i as f64 * DT;
                break;
            }
        }
        h.levers = [lever; 2];
        t.step(&h, still, &plain);
        assert_eq!(t.broken, None);
    }
    let (i, kt) = down.expect("it lands");
    println!("touch and go: down at {kt:.0} kt, a hundred feet up again {:.0} s later", up - i as f64 * DT);
    assert!(up > 0.0 && up - (i as f64 * DT) < 30.0);
}

/// Nobody's hands, in level flight, for a minute: it stays about where it was, without help and with it.
#[test]
fn flying_hands_off() {
    for help in [NONE, ALL] {
        let mut s = Sortie::at(10_000.0, 12_000.0, 320.0, help);
        s.t.rates = v3(0.02, 0.03, 0.01);
        for _ in 0..ticks(40.0) {
            s.tick();
        }
        let (_, _, bank) = s.t.att.heading_pitch_bank();
        println!("hands off for 40 s ({help:?}): {:.0} kt, {:.0} ft, bank {:.0}", knots(s.t.cas()), s.feet(s.from.y, s.t.pos.y), to_deg(bank));
        assert!(bank.abs() < rad(60.0) && (s.t.g - 1.0).abs() < 0.8);
    }
}

/// The same hands give the same flight, to the last bit.
#[test]
fn flying_repeats() {
    let fly = || {
        let mut s = Sortie::at(10_000.0, 9_000.0, 420.0, ALL).power(1.0);
        for i in 0..ticks(15.0) {
            s.hands.pull = 0.3 + 0.2 * guns_core::math::sin(i as f64 * 0.01);
            s.hands.roll = 0.3 * guns_core::math::sin(i as f64 * 0.013);
            s.t.step(&s.hands, guns_flight::steady_wind, &far_below);
        }
        (s.t.pos, s.t.att, s.t.fuel_lb.to_bits())
    };
    assert_eq!(fly(), fly());
}
