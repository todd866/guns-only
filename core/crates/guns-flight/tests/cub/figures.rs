use super::*;

/// Close to a published figure, said aloud.
fn about(what: &str, is: f64, book: f64, within: f64) {
    println!("{what:<42} {is:>8.1}   book {book:>7.1}   {:+.0}%", 100.0 * (is / book - 1.0));
    assert!((is / book - 1.0).abs() < within, "{what}: {is:.1} and not {book:.1}");
}

/// Slows a mile an hour each second with the power off, until it goes down faster than it can hold, and says how slow it got.
fn stall(flaps: f64) -> f64 {
    let mut c = flying(65.0, deg(-6.0), flaps, 1_000.0);
    let mut h = Hands { flaps, ..Default::default() };
    let (mut speed, mut slowest) = (c.tas(), f64::MAX);
    for i in 0..60 * 120 {
        speed -= 0.45 * DT;
        steady(&c, &mut h, speed);
        c.step(&h, calm, &field);
        slowest = slowest.min(c.tas());
        if i > 240 && (h.pull > 0.98 || c.alpha() > deg(19.0)) { break }
    }
    slowest / MPH
}

#[test]
fn it_stalls_where_the_book_says() {
    about("stall, flaps up, mph", stall(0.0), 47.0, 0.05);
    about("stall, full flap, mph", stall(1.0), 43.0, 0.05);
}

/// Climbs at a speed with everything the engine has, and says how fast.
fn climb(mph: f64, flaps: f64) -> f64 {
    let mut c = flying(mph, deg(4.0), flaps, 5.0);
    let mut h = Hands { throttle: 1.0, flaps, ..Default::default() };
    let mut from = 0.0;
    for i in 0..30 * 120 {
        steady(&c, &mut h, mph * MPH);
        c.step(&h, calm, &field);
        c.pos.y = c.pos.y.min(1.0e9);
        if i == 20 * 120 { from = c.pos.y }
    }
    assert!((c.tas() / MPH - mph).abs() < 2.0, "{}", c.tas() / MPH);
    (c.pos.y - from) / 10.0 / FT * 60.0
}

#[test]
fn it_climbs_as_the_book_says() {
    about("best climb at 75 mph, ft a minute", climb(75.0, 0.0), 960.0, 0.06);
    about("steepest climb at 45 mph, full flap", climb(45.0, 1.0), 777.0, 0.12);
}

#[test]
fn its_top_speed_is_the_books() {
    let mut c = flying(120.0, 0.0, 0.0, 30.0);
    let mut h = Hands { throttle: 1.0, ..Default::default() };
    for _ in 0..90 * 120 {
        // Holds a height with the nose.
        let (_, nose, bank) = c.att.heading_pitch_bank();
        let wanted = (0.02 * (30.0 - c.pos.y) - 0.04 * c.vel.y).clamp(-0.1, 0.1);
        h.pull = (h.pull + (wanted - 0.5 * c.vel.y / c.tas() - 0.0 * nose - 1.2 * c.rates.y) * DT * 2.0).clamp(-1.0, 1.0);
        level(&c, &mut h, bank);
        c.step(&h, calm, &|_| Surface::level(-500.0));
    }
    println!("propeller at {:.0} a minute", c.rpm());
    about("top speed, mph", c.tas() / MPH, 130.0, 0.04);
}

/// The shortest take-off, as the book has it: flaps up, stick forward a little to raise the tail, and all of the flap at 32.
#[test]
fn it_leaves_the_ground_in_the_books_run() {
    let mut c = standing(0.0);
    let mut h = Hands { throttle: 1.0, pull: 1.0, brakes: [1.0; 2], ..Default::default() };
    let (mut run, mut over, from) = (None, None, c.pos);
    for i in 0..40 * 120 {
        if i == 180 { h.brakes = [0.0; 2]; }
        let mph = c.tas() / MPH;
        let (heading, nose, bank) = c.att.heading_pitch_bank();
        if i > 180 {
            h.flaps = if mph > 32.0 { 1.0 } else { 0.0 };
            if run.is_none() {
                let wanted = if mph > 35.0 { deg(14.0) } else { deg(7.0) };
                h.pull = (3.0 * (wanted - nose) - 1.0 * c.rates.y).clamp(-1.0, 1.0);
                h.yaw = (-4.0 * guns_core::math::wrap_pi(heading) - 1.5 * c.rates.z).clamp(-1.0, 1.0);
                h.roll = (-2.0 * bank).clamp(-1.0, 1.0);
            } else {
                steady(&c, &mut h, 44.0 * MPH);
            }
        }
        c.step(&h, calm, &field);
        if run.is_none() && i > 200 && !c.on_ground() && c.pos.y > 1.6 { run = Some((c.pos - from).flat().length() / FT); println!("off at {mph:.0} mph, {:.1} s", i as f64 * DT - 1.5) }
        if over.is_none() && c.pos.y - from.y > 50.0 * FT { over = Some((c.pos - from).flat().length() / FT) }
    }
    assert_eq!(c.broken, None);
    about("take-off run, ft", run.unwrap(), 200.0, 0.20);
    about("over fifty feet, ft", over.unwrap(), 500.0, 0.20);
}

#[test]
fn what_is_left_over_is_as_much_as_the_climb_needs() {
    let c = flying(75.0, 0.0, 0.0, 1_000.0);
    println!("at 75: angle {:.1}, throttle {:.2}, push {:.0} lb, {:.0} a minute", to_deg(c.alpha()), c.throttle, c.thrust / LBF, c.rpm());
    let least = c.mass * G0 * sin(deg(1.0));
    assert!(c.thrust > least && c.throttle < 0.8);
}
