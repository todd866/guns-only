//! Nobody hits the ground by accident. Ground avoidance flies over hills and plains with the stick
//! held into the ground from every attitude.

use guns_app::flight::{Flight, Intent};
use guns_app::{Land, Plain};
use guns_core::math::{cos, sin};
use guns_core::units::deg;
use guns_core::{Controls, Quat, Rng, V3};
use guns_flight::Handling;

/// Steep hills 700 m high and 6 km across.
struct Hills;
impl Land for Hills {
    fn height(&self, east: f64, north: f64) -> f64 {
        350.0 * (sin(east / 950.0) * cos(north / 950.0) + 1.0)
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        700.0
    }
}

/// Put the jet somewhere awkward, as if it had been flown there.
fn upset(law: Handling, random: &mut Rng) -> Flight {
    let mut flight = Flight::new(law);
    let jet = &mut flight.jet;
    let speed = random.range(130.0, 330.0);
    let along = V3::from_heading(random.range(-3.1, 3.1), random.range(deg(-80.0), deg(40.0)));
    let turned = Quat::look(along, V3::UP) * Quat::from_axis_angle(V3::FORWARD, random.range(-3.1, 3.1));
    jet.vel = along * speed;
    jet.velocity_in_air = jet.vel;
    jet.att = turned;
    jet.lift_up = V3::UP.reject(along).unit();
    jet.pos.y = random.range(3_500.0, 6_000.0);
    flight
}

#[test]
fn a_stick_held_anywhere_never_reaches_the_ground() {
    let mut lowest = f64::MAX;
    for law in [Handling::Original, Handling::Corrected] {
        for seed in 0..30 {
            let mut random = Rng::stream(seed, "into the ground", 0);
            let mut flight = upset(law, &mut random);
            let mut hands = Controls::default();
            for tick in 0..90 * 120 {
                if tick % 180 == 0 {
                    hands = Controls {
                        pitch: random.range(-1.0, 1.0),
                        roll: random.range(-1.0, 1.0),
                        yaw: random.range(-0.3, 0.3),
                        throttle: random.range(0.3, 2.0),
                        ..Default::default()
                    };
                }
                flight.step(&Intent::Hands(hands), &Hills);
                let above = flight.jet.pos.y - Hills.height(flight.jet.pos.x, flight.jet.pos.z);
                lowest = lowest.min(above);
                assert!(flight.crashed.is_none(), "{law:?}, seed {seed}, after {:.1} s", tick as f64 / 120.0);
            }
        }
    }
    // Close enough to prove that it waits, far enough to be believed.
    assert!((5.0..60.0).contains(&lowest), "lowest {lowest} m");
}

/// It must not take the jet from someone flying low on purpose, nor give up early in a dive.
#[test]
fn it_waits_until_it_has_to() {
    for law in [Handling::Original, Handling::Corrected] {
        let mut flight = Flight::new(law);
        flight.jet.pos.y = 70.0;
        for _ in 0..20 * 120 {
            let climb = flight.jet.vel.elevation();
            flight.step(&Intent::Hands(Controls { pitch: -climb * 4.0, throttle: 0.7, ..Default::default() }), &Plain);
            assert!(!flight.frame(&Plain).gcas.flying, "{law:?} at {} m", flight.jet.pos.y);
        }

        let mut flight = Flight::new(law);
        let mut took_over = None;
        for _ in 0..60 * 120 {
            let steep = flight.jet.vel.elevation() < deg(-30.0);
            flight.step(
                &Intent::Hands(Controls { pitch: if steep { 0.0 } else { -0.8 }, throttle: 0.3, ..Default::default() }),
                &Plain,
            );
            if flight.frame(&Plain).gcas.flying {
                took_over = Some(flight.jet.pos.y);
                break;
            }
        }
        let height = took_over.expect("a dive into the ground");
        assert!((100.0..700.0).contains(&height), "{law:?} took over at {height} m");
    }
}

/// Hitting the ground, with the avoidance held off, ends the flight and nothing else.
#[test]
fn held_off_it_lets_the_jet_hit_the_ground() {
    let mut flight = Flight::new(Handling::Original);
    for _ in 0..60 * 120 {
        let pitch = if flight.jet.vel.elevation() > deg(-40.0) { -0.4 } else { 0.0 };
        flight.step(&Intent::Hands(Controls { pitch, override_limit: true, ..Default::default() }), &Plain);
    }
    assert!(flight.crashed.is_some() && !flight.frame(&Plain).player.alive);
}
