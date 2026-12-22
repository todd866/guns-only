//! The helicopter's sorties, flown through the same controls a person has, over the game's own land.

use guns_app::craft::{Choice, Craft, Wish};
use guns_app::helo::{Ask, CLEARING, HeloFlight, Job, SEA, Sortie};
use guns_app::helo_guest::Guest;
use guns_app::helo_hands::HeloHands;
use guns_app::{Land, Plain};
use guns_core::{Device, DeviceInput, JetKind, V3, button};
use guns_flight::helo::jobs::Stage;
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

fn land() -> Arc<Ground> {
    static LAND: OnceLock<Arc<Ground>> = OnceLock::new();
    LAND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).expect("the world");
        Arc::new(Ground::read(&Pack::open(&bytes).expect("a pack")).expect("ground"))
    })
    .clone()
}

/// Seconds until the job is done.
fn guest(sortie: Sortie, land: &dyn Land) -> (f64, HeloFlight) {
    let mut flight = HeloFlight::new(sortie, land);
    let mut guest = Guest::default();
    for _ in 0..240 * 120 {
        let ask = guest.ask(&flight, land);
        flight.step(&ask, land);
        assert!(flight.crashed.is_none(), "{:?} at {:?} after {:.0} s", flight.helo.broken, flight.helo.pos, flight.time());
        if flight.stage() == Stage::Done {
            return (flight.time(), flight);
        }
    }
    panic!("not done: hook {:?} going {:?} out {:.1}; {:?} {:?} {:?}", flight.winch.hook, flight.winch.speed, flight.winch.out, flight.helo.pos, flight.landing, flight.pickup);
}

#[test]
fn a_guest_lands_in_a_real_clearing() {
    let land = land();
    // Trees stand round it, and it is level.
    let here = land.height(CLEARING.0, CLEARING.1);
    let round = (0..16).filter(|i| { let p = V3::from_heading(*i as f64 * core::f64::consts::FRAC_PI_8, 0.0) * 62.0; land.height(CLEARING.0 + p.x, CLEARING.1 + p.z) > here + 5.0 }).count();
    assert!(round >= 8, "{round}");
    let (time, flight) = guest(Sortie::clearing(), &land);
    let landing = flight.landing.unwrap();
    println!("clearing: {time:.0} s, {:.1} m off, {:.1} m/s, grade {}", landing.miss, landing.hardest.sink, landing.grade(&flight.helo));
    assert!(landing.hardest.sink < 1.6 && landing.grade(&flight.helo) > 60);
}

#[test]
fn a_guest_lands_on_the_ship_in_any_sea() {
    for sea in [0.0, 0.5, 1.0] {
        let (time, flight) = guest(Sortie::deck(sea), &Plain);
        let landing = flight.landing.unwrap();
        println!("deck, sea {sea}: {time:.0} s, {:.1} m off, {:.1} m/s, grade {}", landing.miss, landing.hardest.sink, landing.grade(&flight.helo));
        assert!(landing.hardest.sink < 2.6);
    }
}

#[test]
fn a_guest_brings_someone_up() {
    let (time, flight) = guest(Sortie::winch(), &Plain);
    let pickup = flight.pickup.unwrap();
    println!("winch: {time:.0} s, wildest swing {:.0} degrees", pickup.wildest);
    assert!(pickup.wildest < 35.0);
}

#[test]
fn standing_at_home_is_level_and_still() {
    let land = land();
    let mut flight = HeloFlight::new(Sortie::home(), &land);
    (0..120 * 20).for_each(|_| flight.step(&Ask::default(), &land));
    let moved = flight.helo.vel.length();
    assert!(flight.helo.standing() && moved < 0.02 && flight.helo.att.up().y > 0.99, "{moved} {:?}", flight.helo.att.up());
    let frame = flight.frame(&land);
    assert_eq!(frame.player.kind, JetKind::Heron);
    // The doors are open to load.
    assert!(frame.player.surfaces.rotors.doors == [1.0, 1.0]);
}

/// The remote alone. The thumb slides toward where the place should go, sees it move a fifth of a second
/// late, runs out of pad and lifts, and starts again somewhere else on the pad.
#[test]
fn the_remote_alone_flies_and_lands_on_the_ship() {
    let mut craft = Craft::new(Choice::Helo(Sortie::deck(0.5)), &Plain);
    let dt = 1.0 / 60.0;
    let mut seen = std::collections::VecDeque::from([V3::ZERO; 12]);
    let (mut thumb, mut rest, mut strokes, mut sliding) = ([0.0f64; 2], 0u32, 0, false);
    for i in 0..60 * 200 {
        let Craft::Helo(flight, _) = &craft else { unreachable!() };
        if flight.stage() == Stage::Done {
            println!("remote, onto the deck: {:.0} s, {strokes} strokes, {:?}", i as f64 * dt, flight.landing);
            return;
        }
        let goal = flight.goal(&Plain).unwrap();
        let away = (goal - flight.helo.pos).flat().length();
        let up = V3::from_heading(flight.helo.att.heading_pitch_bank().0, 0.0);
        let off = (goal - flight.spot.place(&flight.helo)).flat();
        seen.push_back(V3 { x: off.dot(V3::UP.cross(up)), y: 0.0, z: off.dot(up) });
        let off = seen.pop_front().unwrap();
        // Already cruising the right way: leave it alone until the ship is near.
        let content = off.length() < 1.3 || (flight.spot.cruising() && away > 330.0 && off.angle_to(V3::FORWARD) < 0.15);
        let mut input = DeviceInput { device: Device::Remote as u32, ..Default::default() };
        if rest > 0 {
            rest -= 1;
        } else if !content {
            if !sliding {
                (thumb, sliding, strokes) = ([-0.4 * off.x.signum(), -0.4 * off.z.signum()], true, strokes + 1);
            }
            let quick = off.unit() * (off.length() / 16.0).clamp(0.25, 3.0) * dt;
            thumb = [thumb[0] + quick.x, thumb[1] + quick.z];
            if thumb.iter().any(|v| v.abs() > 0.95) {
                (sliding, rest) = (false, 15);
            }
            (input.touching, input.touch) = (1, thumb.map(|v| v as f32));
        } else {
            sliding = false;
            if off.length() < 1.3 && away < 8.0 && !flight.spot.landing {
                (input.pressed, input.buttons, rest) = (button::CLICK, button::CLICK, 40);
            }
        }
        let (mut wish, orders) = craft.read(&input, dt).unwrap();
        assert!(!orders.pause);
        for _ in 0..2 {
            craft.step(&wish, &Plain);
            if let Wish::Helo(ask) = &mut wish {
                HeloHands::after_first_tick(ask);
            }
        }
        assert!(craft.crashed().is_none(), "lost it after {:.0} s", i as f64 * dt);
    }
    let Craft::Helo(flight, _) = &craft else { unreachable!() };
    panic!("never landed: {:?}, place {:?}, landing {} {:?}", flight.helo.pos, flight.spot.place(&flight.helo), flight.spot.landing, flight.landing);
}

#[test]
fn letting_go_of_the_controller_is_a_hover() {
    let mut craft = Craft::new(Choice::Helo(Sortie { from: (SEA.x, SEA.z), height: 20.0, speed: 0.0, job: Job::None, ..Sortie::home() }), &Plain);
    let input = |left: [f32; 2]| DeviceInput { device: Device::Pad as u32, left, ..Default::default() };
    for i in 0..60 * 45 {
        // Push forward for five seconds, then nothing at all.
        let wish = craft.read(&input([0.0, if i < 300 { 0.8 } else { 0.0 }]), 1.0 / 60.0).unwrap().0;
        (0..2).for_each(|_| craft.step(&wish, &Plain));
    }
    let frame = craft.frame(&Plain);
    assert!(frame.player.vel.length() < 0.6 && (15.0..30.0).contains(&(frame.player.agl - 1.9)), "{:?} {}", frame.player.vel, frame.player.agl);
}
