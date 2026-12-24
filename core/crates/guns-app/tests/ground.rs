//! Ground avoidance, for somebody who has stopped flying: over hills and plains with the stick held into the ground from every
//! attitude. It waits for the last moment, so once in a long while it is too late. How well it leaves the others alone is in gentle.rs.

use guns_app::flight::{Flight, Intent};
use guns_app::{Land, Plain};
use guns_core::math::{cos, sin};
use guns_core::units::deg;
use guns_core::{Controls, Quat, Rng, V3, v3};
use guns_flight::Handling;
use guns_render::guns_world::{Ground, Pack};
use std::sync::Arc;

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
fn a_stick_held_into_the_ground_is_nearly_always_saved() {
    let (mut lowest, mut hits) = (f64::MAX, 0);
    for law in [Handling::Original, Handling::Corrected] {
        for seed in 0..60 {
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
                if flight.crashed.is_some() {
                    println!("{law:?}, seed {seed}, after {:.1} s", tick as f64 / 120.0);
                    hits += 1;
                    break;
                }
                lowest = lowest.min(above);
            }
        }
    }
    // Three hours of it, over hills as steep as any, with a hand that moves the stick somewhere else every second and a half.
    assert!(hits <= 2, "{hits}");
    // Close enough to prove that it waits.
    assert!(lowest < 12.0, "lowest {lowest} m");
}

/// It must not take the jet from someone flying low on purpose, nor give up early in a dive.
#[test]
fn it_waits_until_it_has_to() {
    for law in [Handling::Original, Handling::Corrected] {
        let mut flight = Flight::new(law);
        flight.jet.pos.y = 9.0;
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

/// Down among the treetops with the stick rammed forward: it nudges the jet clear and hands it back
/// at once, again and again, without throwing it up into the sky.
#[test]
fn pushing_at_treetop_height_is_a_nudge_not_a_climb() {
    for law in [Handling::Original, Handling::Corrected] {
        for bank in [0.0, 60.0, 90.0] {
            let mut flight = Flight::new(law);
            flight.jet.pos.y = 12.0;
            flight.jet.att = flight.jet.att * Quat::from_axis_angle(V3::FORWARD, deg(bank));
            let (mut lowest, mut highest, mut longest, mut now) = (f64::MAX, 0.0f64, 0, 0);
            for _ in 0..30 * 120 {
                flight.step(&Intent::Hands(Controls { pitch: -0.5, throttle: 0.8, ..Default::default() }), &Plain);
                (lowest, highest) = (lowest.min(flight.jet.pos.y), highest.max(flight.jet.pos.y));
                now = if flight.frame(&Plain).gcas.flying { now + 1 } else { 0 };
                longest = longest.max(now);
                assert!(flight.crashed.is_none(), "{law:?} from {bank} degrees");
            }
            assert!(
                lowest > 3.0 && highest < 45.0 && longest < 240,
                "{law:?} from {bank}: {lowest} to {highest} m, {longest} ticks"
            );
        }
    }
}

/// Over the real hills, canyon and woods, a steady pilot at 420 knots can hold fifty feet above the
/// treetops and hardly ever feel it. A wild one is nearly always kept out of them.
#[test]
fn it_leaves_a_pilot_alone_at_the_treetops() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
    let land = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
    let above = |f: &Flight| f.jet.pos.y - land.height(f.jet.pos.x, f.jet.pos.z);
    let speed = 216.0;
    let mut hits = 0;
    for law in [Handling::Original, Handling::Corrected] {
        let (mut taken, mut ticks, mut lowest) = (0, 0, f64::MAX);
        for seed in 0..8 {
            let mut random = Rng::stream(seed, "low", 0);
            let mut flight = Flight::new(law);
            let (east, north) = (random.range(5_000.0, 30_000.0), random.range(20_000.0, 40_000.0));
            let along = V3::from_heading(random.range(-3.1, 3.1), 0.0);
            let jet = &mut flight.jet;
            jet.pos = v3(east, land.height(east, north) + 60.0, north);
            (jet.vel, jet.velocity_in_air) = (along * speed, along * speed);
            (jet.att, jet.lift_up) = (Quat::look(along, V3::UP), V3::UP);
            for tick in 0..60 * 120 {
                let jet = &flight.jet;
                let ahead = jet.vel.flat();
                // Aim to pass over what is seen in the next two and a half seconds.
                let climb = [1.0, 1.75, 2.5].map(|s| {
                    let p = jet.pos + ahead * s;
                    guns_core::math::atan2(land.height(p.x, p.z) + 15.0 - jet.pos.y, ahead.length() * s)
                });
                let pitch = (climb.into_iter().fold(f64::MIN, f64::max) - jet.vel.elevation()) * 4.0;
                let hands = Controls {
                    pitch: pitch.clamp(-0.5, 0.8),
                    roll: -1.5 * jet.lift_bank(),
                    throttle: if jet.tas() > speed { 0.3 } else { 1.0 },
                    ..Default::default()
                };
                flight.step(&Intent::Hands(hands), &land);
                assert!(flight.crashed.is_none(), "{law:?}, seed {seed}");
                if tick > 10 * 120 {
                    ticks += 1;
                    taken += flight.frame(&land).gcas.flying as u32;
                    lowest = lowest.min(above(&flight));
                }
            }
        }
        assert!(lowest < 15.0 && taken * 25 < ticks, "{law:?}: lowest {lowest} m, took over for {taken} of {ticks} ticks");

        for seed in 0..12 {
            let mut random = Rng::stream(seed, "wild", 0);
            let mut flight = Flight::new(law);
            let (east, north) = (random.range(-44_000.0, 30_000.0), random.range(-44_000.0, 40_000.0));
            flight.jet.pos = v3(east, land.height(east, north) + 800.0, north);
            let mut hands = Controls::default();
            for tick in 0..60 * 120 {
                if tick % 180 == 0 {
                    hands = Controls {
                        pitch: random.range(-1.0, 0.7),
                        roll: random.range(-1.0, 1.0),
                        throttle: random.range(0.3, 2.0),
                        ..Default::default()
                    };
                }
                flight.step(&Intent::Hands(hands), &land);
                if flight.crashed.is_some() {
                    println!("{law:?}, wild seed {seed}, after {:.1} s", tick as f64 / 120.0);
                    hits += 1;
                    break;
                }
            }
        }
    }
    assert!(hits <= 1, "{hits}");
}
