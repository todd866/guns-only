//! The helicopter's sorties, flown through the same controls a person has, over the game's own land.

use guns_app::helo::{Ask, CLEARING, HeloFlight, Job, SEA, Sortie};
use guns_app::helo_guest::{Guest, Pilot};
use guns_app::helo_play::HeloPlay;
use guns_app::{Land, Plain};
use guns_core::{Device, DeviceInput, JetKind, V3, button};
use guns_flight::helo::Help;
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

/// The remote alone: the ring and its two buttons, which are pressed or not. He sees everything a fifth of a second late.
#[test]
fn the_remote_alone_flies_and_lands_on_the_ship() {
    let mut play = HeloPlay::new(Sortie::deck(0.5), Help::Easy, &Plain);
    let (dt, mut guest) = (1.0 / 60.0, guns_app::helo_guest::Guest::default());
    let mut seen = std::collections::VecDeque::from(vec![DeviceInput { device: Device::Remote as u32, ..Default::default() }; 12]);
    for i in 0..60 * 240 {
        let flight = &play.flight;
        if flight.stage() == Stage::Done {
            println!("remote, onto the deck: {:.0} s, {:?}", i as f64 * dt, flight.landing);
            return;
        }
        let guns_app::helo::Ask::Sticks(ask, _) = guest.ask(flight, &Plain) else { unreachable!() };
        let buttons = if ask.climb > 0.3 { button::CLICK } else if ask.climb < -0.3 { button::PLAY_PAUSE } else { 0 };
        // To turn he holds it to that side.
        let across = if ask.yaw.abs() > 0.3 { ask.yaw.signum() * 0.8 } else { ask.roll };
        seen.push_back(DeviceInput { device: Device::Remote as u32, left: [across as f32, -ask.pitch as f32], buttons, ..Default::default() });
        assert!(play.read(&seen.pop_front().unwrap(), dt).is_empty());
        (0..2).for_each(|_| play.step(&Plain));
        assert!(play.flight.crashed.is_none(), "lost it after {:.0} s", i as f64 * dt);
    }
    let flight = &play.flight;
    panic!("never landed: {:?}, {:?}", flight.helo.pos, flight.landing);
}

/// On a controller the cyclic goes to the blades, so letting go is no hover: what is going goes on, and nobody holds the place,
/// the height or the nose. It used to be a hover, when a controller flew the one-thumb law; a thumb on glass still does.
#[test]
fn letting_go_of_the_controller_is_no_hover() {
    let mut play = HeloPlay::new(Sortie { from: (SEA.x, SEA.z), height: 300.0, speed: 0.0, job: Job::None, ..Sortie::home() }, Help::Steady, &Plain);
    let input = |left: [f32; 2]| DeviceInput { device: Device::Pad as u32, left, ..Default::default() };
    let from = play.flight.helo.pos;
    // The cyclic a third forward for two seconds, and then nothing at all for eight.
    for i in 0..60 * 10 {
        play.read(&input([0.0, if (60..180).contains(&i) { 0.3 } else { 0.0 }]), 1.0 / 60.0);
        (0..2).for_each(|_| play.step(&Plain));
    }
    let frame = play.frame(&Plain);
    assert!(play.flight.crashed.is_none(), "{:?}", play.flight.helo.broken);
    // It has gone on: further than a hover's own drift, and still moving. Nobody has held the height either: it is lower, but
    // it came down no harder than a lever left at the hover's setting brings a nose-down aircraft down.
    assert!((play.flight.helo.pos.y - from.y) < -5.0, "the height was held: {}", play.flight.helo.pos.y - from.y);
    assert!((frame.player.pos - from).flat().length() > 15.0 && frame.player.vel.flat().length() > 2.0, "{:?} {:?}", frame.player.pos - from, frame.player.vel);
}

/// Existing helicopter missions flown by the scripted pilot (0.25 s late, unsteady thumb) on pad and keys with stabilisation on.
fn fly_mission(name: &str, sortie: Sortie, device: Device, land: &dyn Land) -> Result<(), String> {
    let mut play = HeloPlay::new(sortie, Help::Steady, land);
    let mut pilot = Pilot::new(device);
    for _ in 0..60 * 240 {
        let input = pilot.input(&play, land);
        play.read(&input, 1.0 / 60.0);
        (0..2).for_each(|_| play.step(land));
        if play.flight.crashed.is_some() {
            let h = &play.flight.helo;
            let goal = play.flight.goal(land).unwrap_or_default();
            return Err(format!("{name} on {device:?}: {:?} after {:.1} s, away {:.1} m, height {:.1} m, vel {:?}, att {:?}", h.broken, play.flight.time(), (goal - h.pos).flat().length(), h.height, h.vel, h.att.heading_pitch_bank()));
        }
        if play.flight.stage() == Stage::Done {
            println!("{name} on {device:?} (Steady): done in {:.0} s", play.flight.time());
            return Ok(());
        }
    }
    Err(format!("{name} on {device:?} not done after 240 s: pos {:?}, goal {:?}, stage {:?}, height {:.1}", play.flight.helo.pos, play.flight.goal(land), play.flight.stage(), play.flight.helo.height))
}

#[test]
fn existing_missions_are_flyable_on_pad_and_keys_stabilised() {
    let land = land();
    let mut failed = Vec::new();
    for device in [Device::Pad, Device::Keyboard] {
        for (name, sortie, ground) in [
            ("clearing", Sortie::clearing(), &land as &dyn Land),
            ("deck", Sortie::deck(0.5), &Plain as &dyn Land),
            ("winch", Sortie::winch(), &Plain as &dyn Land),
        ] {
            if let Err(why) = fly_mission(name, sortie, device, ground) {
                println!("FAIL: {why}");
                failed.push(why);
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
