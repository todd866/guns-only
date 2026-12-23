//! Coming down without the engines, by people who have the stick and the rotor's note and nothing else.

use guns_app::helo_guest::Faller;
use guns_app::helo_play::HeloPlay;
use guns_app::land::Terrain;
use guns_app::scene::auto::{End, PLACE, Part, ROUNDS};
use guns_app::scene::{Kind, Scene};
use guns_app::Land;
use guns_core::units::{FT, KT};
use guns_core::{Device, DeviceInput, V3, key};
use guns_flight::helo::Help;
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

const DEVICES: [Device; 4] = [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch];

fn land() -> &'static Terrain {
    static LAND: OnceLock<Terrain> = OnceLock::new();
    LAND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).expect("the map");
        Terrain::new(Arc::new(Ground::read(&Pack::open(&bytes).expect("a pack")).expect("ground")), None)
    })
}

#[derive(Default, Debug)]
struct Flown {
    ended: bool,
    seconds: f64,
    /// For each go: which round, how it ended, seconds, feet, knots, feet from the mark, and whether it was shown.
    goes: Vec<(usize, End, f64, f64, f64, f64, bool)>,
    log: Vec<String>,
}

fn fly(what: &str, mut hands: impl FnMut(&HeloPlay) -> DeviceInput) -> Flown {
    let mut play = HeloPlay::scene(Kind::Auto, None, 0.0, Help::Easy, land());
    let mut out = Flown::default();
    let (mut was, mut began) = (Part::Ready, 0.0);
    for i in 0..60 * 900 {
        let input = hands(&play);
        play.read(&input, 1.0 / 60.0);
        (0..2).for_each(|_| play.step(land()));
        out.seconds += 1.0 / 60.0;
        let h = &play.flight.helo;
        let Some(Scene::Auto(a)) = &play.scene else { unreachable!() };
        let show = |what: &str| println!("   {:6.1} {what:14} {:4.0} ft {:3.0} kt sink {:5.0} rotor {:.3} torque {:.2} pitch {:3.0} bank {:3.0} to go {:4.0} push {:?} heading {:.0}", out.seconds, a.height, h.vel.flat().length() / KT, -h.vel.y / FT * 60.0, h.rotor_speed(), h.torque(), h.att.heading_pitch_bank().1.to_degrees(), h.att.heading_pitch_bank().2.to_degrees(), a.to_go.dot(V3::from_heading(340f64.to_radians(), 0.0)), a.well(), h.att.heading_pitch_bank().0.to_degrees());
        assert!(play.flight.crashed.is_none(), "{what}: {:?} in round {} after {:.0} s", h.broken, a.round, out.seconds);
        let trace = std::env::var_os("TRACE").is_some();
        if a.part != was {
            if trace { show(&format!("{:?}", a.part)); }
            if a.part == Part::Done {
                if trace { println!("   touched {:?}", h.touched.map(|t| t.sink)); }
                let s = a.stopped.unwrap_or_default();
                out.goes.push((a.round, a.end.unwrap(), out.seconds - began, s.height, s.knots, s.away, a.shown));
            }
            if a.part == Part::Ready { began = out.seconds; }
            was = a.part;
        } else if trace && i % 30 == 0 && (a.height < 220.0 || a.round == 2) && a.part != Part::Done { show("") }
        out.log.clone_from(&a.voice.log);
        if a.outcome.is_some() {
            out.ended = true;
            break;
        }
    }
    println!("{what}: {:.0} s", out.seconds);
    for g in &out.goes { println!("    round {} {:?} in {:.0} s: {:.0} ft, {:.0} kt, {:.0} ft from the mark{}", g.0 + 1, g.1, g.2, g.3, g.4, g.5, if g.6 { ", shown" } else { "" }); }
    out
}

#[test]
fn whoever_goes_by_the_note_does_all_five_on_every_device() {
    for device in DEVICES {
        let mut ears = Faller::new(device, 0.22);
        let f = fly(&format!("{device:?}"), |p| ears.input(p));
        assert!(f.ended && f.goes.len() == ROUNDS.len() && f.goes.iter().all(|g| g.1 == End::Good && !g.6), "{:#?}", f.log);
        assert!(f.goes.iter().all(|g| g.2 < if g.0 == 2 { 36.0 } else if g.0 == 4 { 31.0 } else { 27.0 } && g.5 < 260.0), "about twenty seconds each, and somewhere near the mark: {:?}", f.goes);
    }
}

#[test]
fn whoever_pulls_too_early_or_not_at_all_is_told_which_and_is_shown() {
    let mut ears = Faller::new(Device::Pad, 0.1);
    ears.hasty = true;
    let f = fly("too early", |p| ears.input(p));
    assert!(f.ended && f.goes[0].1 == End::High && f.goes.iter().any(|g| g.6), "{:?}", f.goes);
    let mut ears = Faller::new(Device::Pad, 0.1);
    ears.frozen = true;
    let f = fly("never pulls", |p| ears.input(p));
    assert!(f.ended && f.goes.iter().any(|g| g.0 == 4 && g.1 == End::Hard), "{:?}", f.goes);
}

#[test]
fn nobody_can_break_it_or_be_there_for_ever() {
    for keys in [0, key::W, key::S, key::DOWN, key::UP, key::RIGHT, key::DOWN | key::LEFT] {
        // On and off, or it would be one press for the whole of it.
        let mut n = 0;
        let f = fly(&format!("keys {keys}"), |_| {
            n += 1;
            DeviceInput { device: Device::Keyboard as u32, keys: if n % 90 < 70 { keys } else { 0 }, ..Default::default() }
        });
        assert!(f.ended && f.goes.len() <= 3 * ROUNDS.len(), "keys {keys}");
    }
}

#[test]
fn the_grass_is_level_and_nothing_stands_on_it() {
    let h = |e: f64, n: f64| land().height(PLACE[0] + e, PLACE[1] + n);
    let here = h(0.0, 0.0);
    for i in -4..=4 {
        for j in -8..=8 {
            assert!((h(f64::from(i) * 15.0, f64::from(j) * 15.0) - here).abs() < 2.0, "{i} {j}: {}", h(f64::from(i) * 15.0, f64::from(j) * 15.0) - here);
        }
    }
}
