//! Published figures: see `trainer/data.rs` for the sources by number.

use crate::*;

fn row(what: &str, ours: f64, theirs: f64, unit: &str) {
    println!("{what:46} {ours:9.1} {theirs:9.1} {unit}");
}
fn close(what: &str, ours: f64, theirs: f64, within: f64) {
    row(what, ours, theirs, "");
    assert!((ours - theirs).abs() <= within, "{what}: {ours}, and it should be {theirs} within {within}");
}

/// What the air and engines do in level flight at this true airspeed.
fn measured(pounds: f64, feet: f64, tas: f64, lever: f64) -> (f64, f64) {
    let mut t = level(pounds, feet, tas, 0.0, false);
    let (mach, density) = (t.mach(), t.air().density);
    t.step(&Hands { levers: [t.lever(); 2], ..Default::default() }, still, &far_below);
    let mut e = t.engines[0];
    e.speed = 1.0;
    e.burner = (lever - 1.0).max(0.0);
    (t.drag / data::LBF, 2.0 * e.thrust(mach, density))
}

#[test]
fn figures_drag_and_thrust_at_sea_level() {
    println!("\nlevel flight, 10,000 lb, sea level [2]");
    for (kt, drag, dry, wet) in [
        (155.0, 2_000.0, 4_300.0, 6_100.0),
        (200.0, 1_080.0, 4_350.0, 6_280.0),
        (245.0, 820.0, 4_400.0, 6_450.0),
        (300.0, 950.0, 4_440.0, 6_680.0),
        (400.0, 1_430.0, 4_480.0, 7_100.0),
        (500.0, 2_080.0, 4_420.0, 7_600.0),
        (600.0, 3_700.0, 4_150.0, 7_950.0),
        (620.0, 6_000.0, 4_080.0, 7_970.0),
    ] {
        let (d, t) = measured(10_000.0, 0.0, kt * KT, 1.0);
        let (_, w) = measured(10_000.0, 0.0, kt * KT, 2.0);
        println!("{kt:5.0} kt   drag {d:6.0} of {drag:6.0}   dry {t:6.0} of {dry:6.0}   burners {w:6.0} of {wet:6.0} lb");
        assert!((d / drag - 1.0).abs() < 0.17 && (t / dry - 1.0).abs() < 0.04 && (w / wet - 1.0).abs() < 0.04);
    }
}

/// Highest and fastest that thrust still holds it level.
#[test]
fn figures_envelope() {
    println!("\nenvelope, 9,000 lb [1]");
    let holds = |feet: f64, mach: f64, lever: f64| {
        let tas = mach * Atmosphere::Standard.at(feet * FT).sound;
        let t = level(9_000.0, feet, tas, 0.0, false);
        let (d, f) = measured(9_000.0, feet, tas, lever);
        f > d && t.gauge() < 0.85
    };
    let ceiling = |lever: f64| {
        let mut best = (0.0, 0.0);
        for h in 60..=130 {
            let feet = h as f64 * 500.0;
            if let Some(m) = (30..=130).map(|m| m as f64 * 0.01).find(|m| holds(feet, *m, lever)) {
                best = (feet, m);
            }
        }
        best
    };
    let fastest = |feet: f64, lever: f64| (60..=150).map(|m| m as f64 * 0.01).filter(|m| holds(feet, *m, lever)).fold(0.0, f64::max);
    let (dry, wet) = (ceiling(1.0), ceiling(2.0));
    close("ceiling, dry power, thousand ft", dry.0 / 1e3, 45.0, 3.0);
    close("ceiling, burners, thousand ft", wet.0 / 1e3, 54.0, 3.5);
    close("fastest at sea level, dry, Mach x 100", 100.0 * fastest(0.0, 1.0), 95.0, 4.0);
    close("fastest at sea level, burners, Mach x 100", 100.0 * fastest(0.0, 2.0), 103.0, 5.0);
    close("fastest at 36,000 ft, burners, Mach x 100", 100.0 * fastest(36_000.0, 2.0), 123.0, 7.0);
    close("fastest at 36,000 ft, dry, Mach x 100", 100.0 * fastest(36_000.0, 1.0), 97.0, 5.0);
}

/// Roll rate that a held aileron comes to, and how long a nudge of the nose swings, against [1]'s own sums.
#[test]
fn figures_roll_and_yaw() {
    println!("\nroll: rad/s for each radian of aileron; and the Dutch roll, rad/s [1]");
    for (feet, mach, per, omega, iz) in [
        (0.0, 0.6, 6.137, 4.251, 34_000.0),
        (0.0, 0.8, 27.75 / 4.316, 6.2, 34_000.0),
        (25_000.0, 1.0, 13.98 / 2.435, 4.94, 34_000.0),
        (50_000.0, 0.8, 5.727 / 0.588, 2.187, 34_000.0),
        (40_000.0, 1.25, 7.941 / 1.286, 4.151, 34_000.0),
    ] {
        let sound = Atmosphere::Standard.at(feet * FT).sound;
        let mut t = level(10_000.0, feet, mach * sound, 0.0, false);
        let aileron = 5.0;
        let hands = Hands { roll: aileron / data::travel::AILERONS, levers: [t.lever(); 2], ..Default::default() };
        let mut most: f64 = 0.0;
        for i in 0..ticks(4.0) {
            t.step(&hands, still, &far_below);
            // The mean of the last second, so that a swing of the nose does not count.
            most += t.rates.x * f64::from(u8::from(i >= ticks(3.0))) / ticks(1.0) as f64;
        }
        // Swinging free, without the damper: count the crossings.
        let mut t = level(10_000.0, feet, mach * sound, 0.0, false);
        t.rates.z = 0.06;
        let (mut last, mut crossed) = (t.beta(), Vec::new());
        for i in 0..ticks(9.0) {
            t.step(&Hands { levers: [t.lever(); 2], ..Default::default() }, still, &far_below);
            if last * t.beta() < 0.0 {
                crossed.push(i as f64 * DT);
            }
            last = t.beta();
        }
        let half = (crossed[crossed.len().min(5) - 1] - crossed[0]) / (crossed.len().min(5) - 1) as f64;
        // The report's inertia in yaw is another weight's; the swing goes with its square root.
        let ours = guns_core::math::PI / half * (26_779.0f64 * 1.055 / iz).sqrt();
        println!("Mach {mach:.2} at {feet:6.0} ft   roll {:5.2} of {per:5.2}   swing {ours:5.2} of {omega:5.2}", most / rad(aileron));
        assert!((most / rad(aileron) / per - 1.0).abs() < 0.26 && (ours / omega - 1.0).abs() < 0.22);
    }
    println!("full aileron, degrees a second:");
    for (feet, kt) in [(5_000.0, 200.0), (5_000.0, 300.0), (10_000.0, 400.0), (10_000.0, 500.0), (25_000.0, 350.0)] {
        let mut tas = kt * KT;
        for _ in 0..30 {
            tas *= kt * KT / guns_flight::calibrated(tas, &Atmosphere::Standard.at(feet * FT));
        }
        let mut t = level(10_000.0, feet, tas, 0.0, false);
        let mut most: f64 = 0.0;
        for _ in 0..ticks(1.2) {
            t.step(&Hands { roll: 1.0, levers: [t.lever(); 2], ..Default::default() }, still, &far_below);
            most = most.max(t.rates.x);
        }
        println!("  {kt:4.0} knots at {feet:6.0} ft: {:4.0}", to_deg(most));
    }
}

/// The recorded approach: what the gauge read at a speed and load, with 1,200 lb of fuel and the flaps down.
#[test]
fn figures_gauge_on_a_recorded_approach() {
    println!("\nangle-of-attack gauge on a recorded approach [3], 8,950 lb");
    // Only where the load was steady: the gauge lags behind a pull.
    for (kt, g, flaps, read) in [(203.0, 0.99, 0.75, 0.42), (150.0, 0.98, 1.0, 0.648), (145.5, 0.97, 1.0, 0.76), (139.0, 0.97, 1.0, 0.75)] {
        let t = level(8_950.0 * g, 0.0, kt * KT, flaps, true);
        println!("{kt:6.1} kt {g:4.2} G   {:5.2} of {read:5.2}", t.gauge());
        assert!((t.gauge() - read).abs() < 0.09);
    }
}

#[test]
fn figures_engine_speed_on_the_glide_path() {
    println!("\nengine speed on the approach, per cent");
    for (what, fuel, kt, slope, flaps, theirs) in [
        ("3 degrees, 155 kt, all flaps: about 90 [4]", 1_000.0, 155.0, 3.0, 1.0, 90.0),
        ("5.5 degrees, 162 kt, all flaps [3]", 1_200.0, 162.0, 5.5, 1.0, 85.0),
        ("level, 155 kt, all flaps: 93 to 95 [4]", 1_000.0, 155.0, 0.0, 1.0, 94.0),
        ("level, 155 kt, half flaps: 90 to 91 [4]", 1_000.0, 155.0, 0.0, 0.6, 90.5),
    ] {
        let t = along(8_000.0 + fuel, 1_000.0, V3::from_heading(0.0, -rad(slope)) * (kt * KT * 1.015), flaps, true);
        close(what, 100.0 * t.engines[0].speed, theirs, 3.5);
    }
}

#[test]
fn figures_engine_response() {
    println!("\nengine");
    let mut t = level(10_000.0, 1_000.0, 160.0 * KT, 1.0, true);
    t.engines = [Engine::idling(); 2];
    let mut e = t.engines[0];
    let mut full = 0.0;
    while e.speed < 0.98 {
        e.step(1.0, DT);
        full += DT;
    }
    close("idle to 98%, s: about 3 [3]", full, 3.0, 0.8);
    let mut half = 0.0;
    let mut e = Engine::idling();
    while e.thrust(0.24, 1.2) < 0.5 * 2_150.0 {
        e.step(1.0, DT);
        half += DT;
    }
    row("idle to half the push, s", half, f64::NAN, "");
    let mut lit = 0.0;
    while e.burner < 1.0 {
        e.step(2.0, DT);
        lit += DT;
    }
    row("and to both burners full, s", half + lit, f64::NAN, "");
    let mut t = level(10_000.0, 5_000.0, 300.0 * KT * 1.077, 0.0, false);
    let lever = t.lever();
    let before = t.fuel_lb;
    for _ in 0..ticks(36.0) {
        t.step(&Hands { levers: [lever; 2], ..Default::default() }, still, &far_below);
    }
    close("fuel at 300 kt at 5,000 ft, lb an hour [4]", 100.0 * (before - t.fuel_lb), 2_400.0, 700.0);
}

/// Level at 80% of engine speed, and the stick comes slowly right back.
#[test]
fn figures_full_stall() {
    // The needle stops short of the real fall when it is clean, the book says, so more is no fault.
    for (what, down, sinks, off) in [("wheels and flaps down", true, 6_000.0, 900.0), ("clean", false, 9_950.0, 1_500.0)] {
        full_stall(what, down, sinks, off);
    }
}

fn full_stall(what: &str, down: bool, sinks: f64, off: f64) {
    println!("\nstick held right back in level flight, {what}, 80% power, 9,500 lb, from 19,500 ft: below 20,000 [6]");
    let mut t = level(9_500.0, 19_500.0, 210.0 * KT * 1.35, f64::from(u8::from(down)), down);
    let mut pull: f64 = 0.0;
    let (mut arm, mut shook, mut heavy) = (Arm::default(), 0.0, 0.0);
    let (mut sum, mut n) = ([0.0; 4], 0.0);
    let mut banked: f64 = 0.0;
    t.rates.x = 0.03;
    for i in 0..ticks(130.0) {
        let force = if t.gauge() < 0.60 && pull == 0.0 { arm.path(&t, 0.0) } else { pull = (pull.max(0.08) + 0.06 * DT).min(1.0); pull };
        let (_, _, bank) = t.att.heading_pitch_bank();
        banked = banked.max(bank.abs());
        t.step(&Hands { pull: force, roll: 0.5 * to_bank(&t, 0.0), levers: [0.6; 2], flaps: f64::from(u8::from(down)), gear: down, ..Default::default() }, still, &far_below);
        if shook == 0.0 && t.buffet > 0.06 {
            shook = knots(t.cas());
        }
        if heavy == 0.0 && t.buffet > 0.5 {
            heavy = knots(t.cas());
        }
        if i > ticks(70.0) {
            let (_, nose, _) = t.att.heading_pitch_bank();
            sum = [sum[0] + knots(t.cas()), sum[1] - t.vel.y / FT * 60.0, sum[2] + t.gauge(), sum[3] + to_deg(nose)];
            n += 1.0;
        }
    }
    let [kt, sink, gauge, nose] = sum.map(|s| s / n);
    row("buffet begins, kt", shook, f64::NAN, "");
    row("and is heavy, kt", heavy, f64::NAN, "");
    row("most bank while it rocks, degrees", to_deg(banked), f64::NAN, "");
    row("nose, degrees: slightly low", nose, f64::NAN, "");
    // Only the first has a speed in the book.
    if down {
        close("speed, kt", kt, 140.0, 14.0);
    }
    close("sink, ft/min", sink, sinks, off);
    close("gauge x 100", 100.0 * gauge, 110.0, 20.0);
}

fn take_off(pounds: f64, lever: f64) -> (f64, f64, f64) {
    let mut t = standing(pounds);
    let mut hands = Hands { levers: [lever; 2], flaps: 0.6, gear: true, brakes: 1.0, ..Default::default() };
    for _ in 0..ticks(6.0) {
        t.step(&hands, still, &plain);
    }
    let from = t.pos.z;
    hands.brakes = 0.0;
    let mut nose = 0.0;
    for _ in 0..ticks(60.0) {
        let (_, pitch, _) = t.att.heading_pitch_bank();
        let kt = knots(t.cas());
        hands.pull = if kt > 145.0 { (0.55 + 4.0 * (rad(7.0) - pitch) - 1.5 * t.rates.y).clamp(0.0, 1.0) } else { 0.0 };
        t.step(&hands, still, &plain);
        if nose == 0.0 && t.squash[0] == 0.0 {
            nose = kt;
        }
        if !t.on_ground() {
            assert_eq!(t.broken, None);
            return ((t.pos.z - from) / FT, nose, kt);
        }
    }
    panic!("never left the ground: {:?} {:?}", t.vel, t.broken);
}

#[test]
fn figures_take_off() {
    println!("\ntake-off, sea level, half flaps, pull at 145 knots [4]");
    let (roll, nose, kt) = take_off(11_500.0, 2.0);
    close("burners, 11,500 lb: ground roll, ft [5, light]", roll, 2_500.0, 600.0);
    close("nose wheel leaves, kt", nose, 155.0, 8.0);
    close("it flies, kt", kt, 165.0, 9.0);
    let (roll, ..) = take_off(11_500.0, 1.0);
    row("dry power: ground roll, ft", roll, f64::NAN, "");
}

/// Idle from the threshold, hold it off, nose held up to slow it, then the brakes.
#[test]
fn figures_landing() {
    println!("\nlanding, full flaps, 1,000 lb of fuel [4]");
    let path = V3::from_heading(0.0, -rad(3.0));
    let mut t = along(8_750.0, 100.0, path * (155.0 * KT), 1.0, true);
    let (mut arm, mut lever) = (Arm::default(), t.lever());
    let (mut down, mut held) = (None, 0.0);
    for _ in 0..ticks(60.0) {
        let high = t.pos.y - STANDS;
        let kt = knots(t.cas());
        let mut h = Hands { gear: true, flaps: 1.0, roll: to_bank(&t, 0.0), ..Default::default() };
        if down.is_none() {
            let sink = if high > 12.0 { rad(3.0) } else { rad(0.10 + 2.9 * ((high - 0.8) / 11.2).max(0.0)) };
            h.pull = arm.path(&t, -sink);
            if high < 14.0 {
                lever = 0.0;
            } else {
                lever = (lever + (0.02 * (155.0 - kt)) * DT).clamp(0.0, 1.0);
            }
            if let Some(touch) = t.touched {
                down = Some((kt, touch.sink / FT * 60.0, t.pos.z));
                held = t.att.heading_pitch_bank().1;
            }
        } else {
            lever = 0.0;
            let (_, nose, _) = t.att.heading_pitch_bank();
            // The nose comes up smoothly: snatched, a light one leaps back into the air.
            held = (held + rad(1.2) * DT).min(rad(11.0));
            h.pull = if kt > 100.0 { (0.35 + 4.0 * (held - nose) - 2.5 * t.rates.y).clamp(0.0, 1.0) } else { 0.0 };
            h.brakes = if kt < 100.0 && t.squash[0] > 0.0 { 1.0 } else { 0.0 };
        }
        h.levers = [lever; 2];
        t.step(&h, still, &plain);
        assert_eq!(t.broken, None, "{down:?} {high} {:?} {:?}", t.att.heading_pitch_bank(), t.touched);
        if down.is_some() && t.vel.length() < 1.0 {
            break;
        }
    }
    let (kt, sink, from) = down.expect("it lands");
    close("touches down at, kt", kt, 132.0, 8.0);
    row("sinking, ft/min: hard is 590", sink, f64::NAN, "");
    close("ground roll, ft: 2,500 and a foot for each lb", (t.pos.z - from) / FT, 3_500.0, 900.0);
}

/// The best rate of climb there is, and burners all the way at Mach 0.88.
#[test]
fn figures_climb() {
    println!("\nclimb with burners");
    let tas = 0.88 * Atmosphere::Standard.at(0.0).sound;
    let (drag, push) = measured(9_000.0, 0.0, tas, 2.0);
    close("best rate at sea level, 9,000 lb, thousand ft/min [5]", (push - drag) / 9_000.0 * tas / FT * 60.0 / 1e3, 33.6, 3.5);
    let mut t = level(11_000.0, 1_000.0, tas, 0.0, false);
    let (mut arm, mut nose) = (Arm::default(), rad(24.0));
    let mut reached = [0.0; 2];
    for i in 0..ticks(240.0) {
        let fast = (t.mach() - 0.88) * 100.0;
        nose = (nose + rad(0.15 * fast) * DT).clamp(0.0, rad(65.0));
        t.step(&Hands { pull: arm.path(&t, nose + rad(1.0 * fast)), roll: to_bank(&t, 0.0), levers: [2.0; 2], ..Default::default() }, still, &far_below);
        for (at, feet) in reached.iter_mut().zip([30_000.0, 40_000.0]) {
            if *at == 0.0 && t.pos.y > feet * FT {
                *at = i as f64 * DT;
            }
        }
    }
    row("11,000 lb to 30,000 ft, s: the fact sheet says 60", reached[0], 60.0, "");
    row("and to 40,000 ft, s", reached[1], f64::NAN, "");
    assert!(reached[0] > 45.0 && reached[0] < 110.0);
}

/// The warm-up before the hard turns, and two exercises in turning: dry power, and how steep a dive just holds each load
/// and speed. The book gives a range for each, and what is here is its middle.
#[test]
fn figures_dive_that_holds_a_load() {
    println!("\ndive that holds the speed in a turn, dry power, 10,000 lb at 12,000 ft [4]");
    let air = Atmosphere::Standard.at(12_000.0 * FT);
    for (kt, g, theirs) in [(435.0, 4.0, 7.0), (435.0, 5.0, 16.0), (400.0, 4.5, 10.0), (362.0, 4.25, 12.5)] {
        let mut tas = kt * KT;
        for _ in 0..30 {
            tas *= kt * KT / guns_flight::calibrated(tas, &air);
        }
        let (drag, _) = measured(10_000.0 * g, 12_000.0, tas, 1.0);
        let (_, push) = measured(10_000.0, 12_000.0, tas, 1.0);
        close(&format!("{kt} kt, {g} G, degrees down"), to_deg(guns_core::math::asin(((drag - push) / 10_000.0).clamp(-1.0, 1.0))), theirs, 4.0);
    }
}
