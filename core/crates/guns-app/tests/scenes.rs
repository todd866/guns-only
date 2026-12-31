//! The scenes that somebody talks the player through, flown by people who listen, who do too much, and who do nothing. They
//! know only what a player knows: they hear the words and push the controls.

use guns_app::helo_guest::{Listener, push};
use guns_app::helo_play::HeloPlay;
use guns_app::land::Terrain;
use guns_app::scene::{Kind, Outcome, Scene, lift::Part};
use guns_app::Land;
use guns_core::{Device, DeviceInput};
use guns_flight::helo::Help;
use guns_render::guns_world::{Ground, Pack, maps, towns::Towns};
use std::sync::{Arc, OnceLock};

fn land() -> &'static Terrain {
    static LAND: OnceLock<Terrain> = OnceLock::new();
    LAND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).expect("the map");
        let towns = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwt")).expect("its towns");
        Terrain::new(Arc::new(Ground::read(&Pack::open(&bytes).expect("a pack")).expect("ground")), Some(Arc::new(Towns::read(&towns).expect("towns"))))
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Player {
    /// Does what the voice says, a little late, and lets go when it says stop.
    Listens,
    /// The same with the stick against the stop every time, and slow to let go.
    Heavy,
    /// Has put the controller down.
    Idle,
    /// Pushes toward the wall, whatever anybody says.
    Wrong,
}

struct Flown {
    outcome: Option<Outcome>,
    seconds: f64,
    log: Vec<String>,
    /// Farthest from the place while somebody was on the cable, and farthest toward the wall at any time.
    worst: f64,
    wall: f64,
}

fn fly(kind: Kind, before: Option<Outcome>, player: Player, device: Device) -> Flown {
    let land = land();
    let mut play = HeloPlay::scene(kind, before, 0.0, Help::Easy, land);
    let mut out = Flown { outcome: None, seconds: 0.0, log: Vec::new(), worst: 0.0, wall: f64::MIN };
    let mut listener = if player == Player::Heavy { Listener::new(device, 1.0, 30) } else { Listener::new(device, 0.55, 16) };
    for i in 0..60 * 60 * 14 {
        let input = match player {
            Player::Idle => DeviceInput { device: device as u32, ..Default::default() },
            Player::Wrong => push(device, [if i < 5 { 0.0 } else { 1.0 }, 0.0]),
            _ => listener.input(&play),
        };
        play.read(&input, 1.0 / 60.0);
        (0..2).for_each(|_| play.step(land));
        out.seconds += 1.0 / 60.0;
        assert!(play.flight.crashed.is_none(), "{kind:?} {player:?} {device:?}: {:?} after {:.0} s", play.flight.helo.broken, out.seconds);
        if let Some(Scene::Lift(l)) = &play.scene {
            if matches!(l.part, Part::Down | Part::Up) {
                out.worst = out.worst.max(l.gap.away());
            }
            out.wall = out.wall.max(-(play.flight.helo.pos.z - guns_app::scene::lift::PLACE[1]));
            if std::env::var_os("TRACE").is_some() && scene_said(&play, out.log.len()) {
                println!("{:6.1} s {:?}: {:5.1} ahead {:5.1} right {:4.1} up, cable {:4.1}, snow {:.2}: {}", out.seconds, l.part, l.gap.ahead, l.gap.right, play.flight.helo.height, play.flight.winch.out, play.flight.snow, l.voice.log.last().unwrap());
            }
        }
        out.log.clone_from(&play.scene.as_ref().unwrap().voice().log);
        if let Some(outcome) = play.scene.as_ref().unwrap().outcome() {
            out.outcome = Some(outcome);
            break;
        }
    }
    out
}

fn scene_said(play: &HeloPlay, before: usize) -> bool {
    play.scene.as_ref().is_some_and(|s| s.voice().log.len() > before)
}

const DEVICES: [Device; 4] = [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch];

#[test]
fn one_who_listens_brings_them_in_at_the_first_try_on_every_device() {
    for device in DEVICES {
        for kind in [Kind::Lift, Kind::Dusk] {
            let f = fly(kind, None, Player::Listens, device);
            let outcome = f.outcome.unwrap_or_else(|| panic!("{kind:?} {device:?} never ended: {:#?}", f.log));
            println!("{kind:?} by {device:?}: {:.0} s, {} tries, never more than {:.1} m off with somebody on the cable, {} things said", f.seconds, outcome.tries, f.worst, f.log.len());
            assert_eq!(outcome.tries, 1, "{kind:?} {device:?}: {:#?}", f.log);
            assert!(f.seconds < 260.0 && f.worst < 7.0);
        }
    }
}

#[test]
fn heavy_hands_no_hands_and_the_wrong_way_all_end_well() {
    for (player, device) in [(Player::Heavy, Device::Keyboard), (Player::Heavy, Device::Pad), (Player::Idle, Device::Pad), (Player::Wrong, Device::Remote), (Player::Wrong, Device::Keyboard)] {
        let f = fly(Kind::Lift, None, player, device);
        let outcome = f.outcome.unwrap_or_else(|| panic!("{player:?} {device:?} never ended: {:#?}", &f.log[f.log.len().saturating_sub(30)..]));
        println!("{player:?} by {device:?}: {:.0} s, {} tries, {:.1} m toward the wall at most", f.seconds, outcome.tries, f.wall);
        assert!(outcome.tries <= 5 && f.wall < 45.0);
    }
}

#[test]
fn somebody_unsteady_is_given_smaller_numbers() {
    let wobbled = Some(Outcome { inside: 8.0, ..Default::default() });
    let f = fly(Kind::Lift, wobbled, Player::Listens, Device::Pad);
    assert!(f.outcome.is_some());
    let words = ["twenty", "thirty", "forty", "fifty", "sixty"];
    let numbers = f.log.iter().filter(|l| ["Forward", "Back", "Left", "Right"].iter().any(|w| l.contains(&format!(": {w} "))));
    for line in numbers {
        assert!(!words.iter().any(|w| line.contains(w)), "{line}");
    }
}

/// The square for one thumb, on glass: somebody good, somebody who overdoes it, and nobody at all.
#[test]
fn two_minutes_over_a_square() {
    let land = land();
    for (name, gain, late) in [("good", 0.5f64, 8usize), ("a beginner", 1.0, 40), ("nobody", 0.0, 1)] {
        // The square for one thumb, on glass. On a controller and on keys the hover is the practice instead: tests/practice.rs.
        let mut play = HeloPlay::scene(Kind::Hover, None, 0.0, Help::Easy, land);
        let mut seen = std::collections::VecDeque::from(vec![[0.0f64; 4]; late]);
        let (mut seconds, mut far) = (0.0, 0.0f64);
        let outcome = loop {
            let Some(Scene::Hover(h)) = &play.scene else { unreachable!() };
            let off = h.off;
            let before = *seen.back().unwrap();
            seen.push_back([off[0], off[1], (off[0] - before[0]) * 60.0, (off[1] - before[1]) * 60.0]);
            let at = seen.pop_front().unwrap();
            far = far.max((off[0] * off[0] + off[1] * off[1]).sqrt());
            let want = |p: f64, v: f64| (-(p * 0.45 + v * if late > 20 { 0.35 } else { 1.1 }) * gain).clamp(-1.0, 1.0) as f32;
            play.read(&push(Device::Touch, [want(at[1], at[3]), want(at[0], at[2])]), 1.0 / 60.0);
            (0..2).for_each(|_| play.step(land));
            seconds += 1.0 / 60.0;
            assert!(play.flight.crashed.is_none(), "{name}: {:?} at {seconds:.0} s", play.flight.helo.broken);
            if let Some(o) = play.scene.as_ref().unwrap().outcome() {
                break o;
            }
            assert!(seconds < 150.0);
        };
        println!("{name}: {:.0} s inside of {seconds:.0}, {far:.0} m away at most: {:#?}", outcome.inside, play.scene.as_ref().unwrap().voice().log);
        match name {
            "good" => assert!(outcome.inside >= 60.0 && far < 14.0),
            "a beginner" => assert!(outcome.inside < 60.0 && far > 9.0),
            _ => assert!(far < 60.0 && outcome.inside < 60.0),
        }
    }
}

#[test]
fn they_are_over_the_map_they_were_written_for() {
    let ground = land();
    assert_eq!(*ground.map(), maps::ALASKA);
    let [e, n] = guns_app::scene::lift::PLACE;
    let here = ground.height(e, n);
    // Level enough to work on, and a wall close on the right of somebody who faces east.
    assert!((-3..=3).all(|i| (-3..=3).all(|j| (ground.height(e + 6.0 * i as f64, n + 6.0 * j as f64) - here).abs() < 4.0)));
    assert!(ground.height(e, n - 200.0) > here + 40.0 && ground.height(e, n - 600.0) > here + 300.0);
}
