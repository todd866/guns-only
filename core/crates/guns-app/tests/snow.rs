//! Landing in loose snow: the snow has a place of its own, and whoever keeps ahead of it lands.

use guns_app::Land;
use guns_app::helo::{Ask, HeloFlight, Sortie};
use guns_app::helo_guest::{Arriver, push};
use guns_app::helo_play::HeloPlay;
use guns_app::land::Terrain;
use guns_app::scene::snow::{CLEARINGS, Part, Why};
use guns_app::scene::{Kind, Scene};
use guns_core::units::{FT, KT, deg, to_deg};
use guns_core::{Device, DeviceInput};
use guns_flight::helo::{self, Help, STANDS};
use guns_render::guns_world::{Ground, Pack, towns::Towns};
use std::sync::{Arc, OnceLock};

const DEVICES: [Device; 4] = [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch];

fn land() -> &'static Terrain {
    static LAND: OnceLock<Terrain> = OnceLock::new();
    LAND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).expect("the map");
        Terrain::new(Arc::new(Ground::read(&Pack::open(&bytes).expect("a pack")).expect("ground")), Some(Arc::new(Towns::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwt")).expect("its towns")).expect("towns"))))
    })
}

struct Flown {
    ended: bool,
    seconds: f64,
    tries: u32,
    whys: Vec<Why>,
    landed: Vec<f64>,
    log: Vec<String>,
}

/// Fly it all with these hands. Nobody may break anything.
fn fly(what: &str, mut hands: impl FnMut(&HeloPlay) -> DeviceInput) -> Flown {
    let mut play = HeloPlay::scene(Kind::Snow, None, 0.0, Help::Easy, land());
    let mut out = Flown { ended: false, seconds: 0.0, tries: 0, whys: vec![], landed: vec![], log: vec![] };
    let mut was = Part::Look;
    for i in 0..60 * 900 {
        let input = hands(&play);
        play.read(&input, 1.0 / 60.0);
        (0..2).for_each(|_| play.step(land()));
        out.seconds += 1.0 / 60.0;
        let Some(Scene::Snow(s)) = &play.scene else { unreachable!() };
        assert!(play.flight.crashed.is_none(), "{what}: {:?} at {:.0} s, {:.0} m to go, {:.0} up", play.flight.helo.broken, out.seconds, s.to_go, s.height);
        if s.part != was {
            if s.part == Part::Around {
                out.whys.push(s.why.unwrap());
            }
            if std::env::var_os("TRACE").is_some() {
                println!("  {:5.1} s {:?}: {:.0} kt, {:.0} m to go, {:.1} aside, {:.1} up, sinking {:.1}", out.seconds, s.part, play.flight.helo.vel.flat().length() / KT, s.to_go, s.aside, s.height, -play.flight.helo.vel.y);
            }
            was = s.part;
        }
        if std::env::var_os("TRACE").is_some() && i % 60 == 0 && s.part == Part::Final && s.to_go < 260.0 {
            println!("     {:5.1} s {:4.0} m {:5.1} up {:4.0} kt  snow {:.2} front {:5.1} aside {:.1} pitch {:.0}", out.seconds, s.to_go, s.height, play.flight.helo.vel.flat().length() / KT, play.flight.snow, s.front, s.aside, to_deg(play.flight.helo.att.heading_pitch_bank().1));
        }
        if std::env::var_os("TRACE").is_some() && i % 15 == 0 && s.part == Part::Settle {
            let h = &play.flight.helo;
            let (y, p, b) = h.att.heading_pitch_bank();
            println!("       settle {:5.1} s {:4.1} kt side {:4.1} heading {:.0} pitch {:4.1} bank {:4.1} front {:.0} snow {:.2} collective {:.2} wheels {:?}", out.seconds, h.vel.flat().length() / KT, h.vel.dot(h.att.right()), to_deg(y), to_deg(p), to_deg(b), s.front, play.flight.snow, h.servos.collective, h.wheels.map(|w| w.load as i32));
        }
        (out.tries, out.landed, out.log) = (s.all, s.landed.clone(), s.voice.log.clone());
        if s.outcome.is_some() {
            out.ended = true;
            break;
        }
    }
    println!("{what}: {:.0} s, {} goes, {:?}, landed {:?}", out.seconds, out.tries, out.whys, out.landed.iter().map(|m| m.round()).collect::<Vec<_>>());
    out
}

#[test]
fn the_snow_stays_behind_until_it_slows_and_then_comes_from_the_tail() {
    let from = CLEARINGS[0].at;
    let sortie = |speed: f64| Sortie { from: (from[0], from[1] - 400.0), height: 8.0, heading: 0.0, speed, snow: true, ..Sortie::home() };
    let after = |speed: f64, seconds: f64| {
        let mut f = HeloFlight::new(sortie(speed), land());
        let keep = helo::Ask { help: Help::Easy, cruise: (speed > 0.0).then_some(speed), ..Default::default() };
        let mut when = [None; 3];
        for i in 0..(seconds * 120.0) as usize {
            f.step(&Ask::Sticks(keep, -1.0), land());
            for (w, at) in when.iter_mut().zip([-10.0, 0.0, 6.0]) {
                if f.front() > at && w.is_none() { *w = Some(i as f64 / 120.0); }
            }
        }
        (f.front(), f.snow, when)
    };
    let (fast, thick, _) = after(25.0 * KT, 9.0);
    assert!(fast < -10.0 && thick > 0.3, "at 25 knots it is behind the tail: {fast} {thick}");
    let (door, _, _) = after(10.0 * KT, 9.0);
    assert!((-3.0..4.0).contains(&door), "at ten it is at the door: {door}");
    let (round, _, when) = after(0.0, 12.0);
    println!("standing still: tail, door and pilot after {when:?} s");
    assert!(round > 12.0 && when[0] < when[1] && when[1] < when[2]);
}

#[test]
fn whoever_keeps_it_moving_lands_in_all_three_on_every_device() {
    for device in DEVICES {
        let mut pilot = Arriver::new(device, 1.0);
        let f = fly(&format!("{device:?}"), |p| pilot.input(p));
        assert!(f.ended && f.tries == 3 && f.landed.iter().all(|m| m.abs() < 22.0), "{:#?}", f.log);
        assert!((90.0..230.0).contains(&f.seconds));
        let order = ["Snow at the tail.", "Wheels down."].map(|w| f.log.iter().position(|l| l.contains(w)));
        assert!(order[0].is_some() && order[0] < order[1], "{:#?}", f.log);
    }
}

#[test]
fn whoever_stops_too_soon_is_caught_and_whoever_does_not_slow_goes_long_and_both_get_there() {
    for (pace, why) in [(0.25, Why::Caught), (1.9, Why::Long)] {
        let mut pilot = Arriver::new(Device::Pad, pace);
        let f = fly(&format!("at {pace} of the pace"), |p| pilot.input(p));
        assert!(f.whys.contains(&why) && f.ended, "{:?}", f.whys);
    }
}

#[test]
fn going_round_is_one_press_and_costs_nothing() {
    for device in DEVICES {
        let mut pilot = Arriver::new(device, 1.0);
        pilot.thinks_again = true;
        let f = fly(&format!("{device:?} thinks again"), |p| pilot.input(p));
        assert!(f.ended && f.whys == [Why::Asked] && f.tries == 4);
    }
}

#[test]
fn nobody_can_break_it_or_be_there_for_ever() {
    for (name, right, ahead) in [("nobody", 0.0, 0.0), ("forward", 0.0, 1.0), ("back", 0.0, -1.0), ("right", 1.0, 0.0), ("left and back", -1.0, -0.6)] {
        let f = fly(name, |_| if (right, ahead) == (0.0, 0.0) { DeviceInput { device: Device::Pad as u32, ..Default::default() } } else { push(Device::Pad, [right, ahead]) });
        assert!(f.ended && f.tries <= 9, "{name}: {:?}", f.whys);
    }
}

#[test]
fn each_clearing_is_level_and_open_behind_and_has_trees_ahead() {
    for c in &CLEARINGS {
        let h = |a: f64, r: f64| {
            let (n, e) = (guns_core::V3::from_heading(deg(c.course), 0.0), guns_core::V3::from_heading(deg(c.course + 90.0), 0.0));
            land().height(c.at[0] + n.x * a + e.x * r, c.at[1] + n.z * a + e.z * r)
        };
        let here = h(0.0, 0.0);
        assert!([(-20.0, 0.0), (20.0, 0.0), (0.0, 20.0), (0.0, -20.0)].iter().all(|(a, r)| (h(*a, *r) - here).abs() < 1.5));
        assert!((1..36).all(|i| h(-15.0 * f64::from(i), 0.0) - here < (0.17 * 15.0 * f64::from(i)).min(60.0) - 1.0 + STANDS), "{:?}", c.at);
        assert!((5..10).any(|i| (-3..=3).any(|j| h(15.0 * f64::from(i), 15.0 * f64::from(j)) - here > 10.0 * FT)));
    }
}
