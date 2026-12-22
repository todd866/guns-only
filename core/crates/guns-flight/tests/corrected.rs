//! The faults the corrected handling exists to put right, each flown both ways.

use guns_core::math::G0;
use guns_core::units::{KT, deg, to_deg};
use guns_core::{DT, V3, v3};
use guns_flight::{Atmosphere, Handling, Jet, Pilot, Power, Start, Stick, calibrated, f22};

/// Fly from level flight at a calibrated airspeed in knots, looking at the jet after every tick.
fn fly(law: Handling, knots: f64, seconds: f64, hand: impl Fn(f64) -> Stick, mut look: impl FnMut(f64, &Jet)) {
    let height = 3048.0;
    let air = Atmosphere::Standard.at(height);
    let mut speed = knots * KT;
    for _ in 0..50 {
        speed *= knots * KT / calibrated(speed, &air);
    }
    let start = Start { pos: v3(0.0, height, 0.0), vel: V3::FORWARD * speed, bank: 0.0, mass: f22::FIGHTING_KG, lever: 1.0 };
    let mut jet = Jet::new(start, V3::ZERO, Atmosphere::Standard, law);
    let mut pilot = Pilot::default();
    for tick in 0..(seconds / DT) as u32 {
        let t = tick as f64 * DT;
        let command = pilot.command(&hand(t), &jet);
        jet.step(&command, |_| V3::ZERO);
        look(t, &jet);
    }
}

fn stick(pitch: f64, roll: f64) -> Stick {
    Stick { pitch, roll, power: Power::Lever(1.0), ..Default::default() }
}

/// Greatest sideslip in degrees, least and greatest G.
fn extremes(law: Handling, knots: f64, seconds: f64, hand: impl Fn(f64) -> Stick) -> (f64, f64, f64) {
    let mut out = (0.0f64, f64::MAX, f64::MIN);
    fly(law, knots, seconds, hand, |_, jet| {
        out = (out.0.max(to_deg(jet.beta().abs())), out.1.min(jet.g), out.2.max(jet.g));
    });
    out
}

#[test]
fn a_straight_pull_with_the_override_stays_straight() {
    let pull = |t: f64| Stick { override_limit: t < 4.0, ..stick(if t < 4.0 { 1.0 } else { 0.0 }, 0.0) };
    let mut end = 0.0;
    fly(Handling::Corrected, 300.0, 9.0, pull, |_, jet| end = to_deg(jet.alpha()));
    assert!(end < 20.0, "still at {end} degrees five seconds after letting go");
    let (slip, ..) = extremes(Handling::Corrected, 300.0, 9.0, pull);
    assert!(slip < 0.5, "{slip}");
    assert!(extremes(Handling::Original, 300.0, 9.0, pull).0 > 30.0);
}

#[test]
fn rolling_while_pulling_keeps_the_g_on() {
    for knots in [350.0, 450.0, 550.0] {
        let pull_and_roll = |t: f64| stick(0.5, if (1.5..2.8).contains(&t) { 1.0 } else { 0.0 });
        let mut least = f64::MAX;
        fly(Handling::Corrected, knots, 4.0, pull_and_roll, |t, jet| {
            if t > 1.5 {
                least = least.min(jet.g);
            }
        });
        assert!(least > 1.5, "{knots} kt: {least}");
        let (_, least, most) = extremes(Handling::Corrected, knots, 3.0, |_| stick(1.0, 1.0));
        assert!(least > 0.0 && most < 11.0, "{knots} kt full aft and full roll: {least} to {most}");
    }
    assert!(extremes(Handling::Original, 550.0, 3.0, |_| stick(1.0, 1.0)).1 < -5.0);
}

#[test]
fn the_pedals_do_less_the_faster_it_goes() {
    let pedal = |_| Stick { yaw: 1.0, ..stick(0.0, 0.0) };
    let slip = |law, knots| extremes(law, knots, 3.0, pedal).0;
    let (slow, fast) = (slip(Handling::Corrected, 250.0), slip(Handling::Corrected, 550.0));
    assert!((8.0..20.0).contains(&slow) && fast < 7.0, "{slow} {fast}");
    assert!(slip(Handling::Original, 550.0) > 25.0);
}

#[test]
fn a_hard_turn_costs_speed() {
    // Hold about 80 degrees of bank and full aft stick for eight seconds.
    let speed_left = |law| {
        let mut end = 0.0;
        let hand = |t: f64| stick(if t > 0.6 { 1.0 } else { 0.0 }, if t < 0.5 { 1.0 } else { 0.0 });
        fly(law, 400.0, 8.0, hand, |_, jet| end = jet.vel.length_sq() / (2.0 * G0) + jet.pos.y);
        end
    };
    let (old, new) = (speed_left(Handling::Original), speed_left(Handling::Corrected));
    assert!(new < old - 1000.0, "energy height {old} m against {new} m");
}

#[test]
fn hands_off_it_flies_straight_and_level() {
    for law in [Handling::Original, Handling::Corrected] {
        fly(
            law,
            350.0,
            20.0,
            |_| Stick { power: Power::Speed(350.0 * KT), ..stick(0.0, 0.0) },
            |t, jet| {
                assert!(jet.vel.elevation().abs() < deg(3.0) && jet.bank.abs() < deg(0.1), "{law:?} at {t}");
                assert!((jet.cas() / KT - 350.0).abs() < 8.0, "{law:?} {} at {t}", jet.cas() / KT);
            },
        );
    }
}

/// Any stick, for ever, must leave the numbers sane: a jet that turns to NaN ends the game.
#[test]
fn wild_flying_never_breaks_the_numbers() {
    for law in [Handling::Original, Handling::Corrected] {
        for seed in 0..12 {
            let mut random = guns_core::Rng::stream(seed, "wild stick", 0);
            let moves: Vec<Stick> = (0..240)
                .map(|_| Stick {
                    pitch: random.range(-1.0, 1.0),
                    g: None,
                    roll: random.range(-1.0, 1.0),
                    yaw: random.range(-1.0, 1.0),
                    power: Power::Lever(random.range(0.0, 1.35)),
                    override_limit: random.range(0.0, 1.0) > 0.5,
                    hold_level: false,
                })
                .collect();
            fly(
                law,
                300.0,
                120.0,
                |t| moves[(t * 2.0) as usize],
                |t, jet| {
                    let sane =
                        jet.att.is_finite() && jet.pos.is_finite() && jet.vel.length() < 1200.0 && jet.rates.length() < 12.0;
                    assert!(sane, "{law:?} {seed} at {t}: {jet:?}");
                    // The browser game reached 69 G here. A limiter that anyone can trust is the point.
                    assert!(law == Handling::Original || (-4.0..14.0).contains(&jet.g), "{} G, {seed} at {t}", jet.g);
                },
            );
        }
    }
}
