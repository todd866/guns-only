//! The trainer in the place of the jet: the runway, the circuit, a friend's wing and the ways to help all have to work
//! with an aircraft that has no computer.

use guns_app::{App, Craft, Go, Land};
use guns_app::flight::{Begin, Flight, Intent};
use guns_app::runway::Runway;
use guns_app::help::{Lean, Ring};
use guns_app::thumb::{SPEED_START, Thumb};
use guns_app::flight::PLAYER;
use guns_app::wing::touch::{Build, between_two};
use guns_app::wing::{Body, FINGERTIP, Friend, Order, Spot, Wing};
use guns_core::frame::{Leg, WingPhase};
use guns_core::units::{FT, KT, deg, to_deg};
use guns_core::{Controls, Device, DeviceInput, EventKind, JetId, JetKind, V3, key, v3};
use guns_flight::Handling;
use guns_render::guns_world::maps;

const FIELD: f64 = 335.8;
struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        FIELD
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        FIELD
    }
    fn runway(&self) -> Option<Runway> {
        Some(RUNWAY)
    }
}
const RUNWAY: Runway =
    Runway { threshold: v3(33_000.0, FIELD, 29_700.0), heading: 340.0 * core::f64::consts::PI / 180.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.2 };
const THUMB: Thumb = Thumb { touching: false, x: 0.0, y: 0.0, speed: SPEED_START, go: false, lifts: false, faster: 0.0 };

fn trainer(begin: Begin) -> Flight {
    Flight::from(begin, Handling::Corrected, &RUNWAY, &maps::CANYON).in_the_trainer()
}
fn leg(f: &Flight) -> Leg {
    f.frame(&Field).approach.leg
}
fn say(what: &str, f: &Flight) {
    let j = &f.jet;
    let at = RUNWAY.place(j.pos);
    let t = &f.seat.as_ref().unwrap().trainer;
    println!(
        "{what:16} {:4.0} kt  {:5.0} ft  {:4.2} G  gauge {:4.2}  bank {:4.0}  nose {:5.1}  rpm {:3.0}%  flaps {:.1} gear {:.1}  along {:6.0} cross {:5.0}  {:?}",
        j.cas() / KT, (j.pos.y - FIELD) / FT, j.g, t.gauge(), to_deg(j.lift_bank()), to_deg(j.att.heading_pitch_bank().1), 100.0 * t.engines[0].speed,
        t.surfaces.flaps, t.surfaces.gear, at.along, at.cross, leg(f)
    );
}

#[test]
fn it_begins_wherever_the_jet_can_and_looks_it() {
    for begin in [Begin::Air, Begin::Runway, Begin::Overhead, Begin::StraightIn, Begin::Join] {
        let mut f = trainer(begin);
        for _ in 0..240 {
            f.step(&Intent::Hands(Controls { throttle: if begin == Begin::Runway { 0.0 } else { 0.8 }, power_free: true, ..Default::default() }), &Field);
        }
        say(&format!("{begin:?}"), &f);
        let frame = f.frame(&Field).player;
        assert_eq!((frame.kind, frame.alive), (JetKind::Swift, true));
        assert!(frame.dials.fuel > 500.0 && frame.dials.rpm[0] > 0.4 && (f.jet.g - 1.0).abs() < 0.35, "{begin:?}");
    }
}

/// One thumb that only asks to go, and then nothing: off the ground, round the circuit from the overhead, and down.
#[test]
fn a_thumb_takes_off_and_lands_from_the_overhead() {
    let mut f = trainer(Begin::Runway);
    let mut airborne = 0.0;
    for i in 0..60 * 120 {
        // It slides down the pad to raise the nose, as in the jet.
        let lift = leg(&f) == Leg::Rotate;
        f.step(&Intent::Thumb(Thumb { go: true, touching: lift, y: if lift { -1.0 } else { 0.0 }, speed: 300.0 * KT, ..THUMB }), &Field);
        if airborne == 0.0 && f.rollout.is_none() {
            airborne = i as f64 / 120.0;
            say("off the ground", &f);
            assert!((150.0..185.0).contains(&(f.jet.cas() / KT)));
        }
        assert!(f.crashed.is_none(), "{:?}", f.fault);
    }
    say("a minute later", &f);
    assert!(airborne > 10.0 && f.jet.pos.y > FIELD + 90.0 && !f.jet.gear.down);

    let mut f = trainer(Begin::Overhead);
    let mut was = Leg::None;
    let mut sink = 0.0;
    for _ in 0..420 * 120 {
        f.step(&Intent::Thumb(THUMB), &Field);
        if leg(&f) != was {
            was = leg(&f);
            say("", &f);
        }
        if let Some(e) = f.frame(&Field).events.iter().find(|e| e.kind == EventKind::Touchdown) {
            sink = e.strength * 3.0;
            say("touches down", &f);
        }
        assert!(f.crashed.is_none(), "{:?}", f.fault);
        if f.rollout.is_some_and(|r| r.stopped) {
            break;
        }
    }
    say("stopped", &f);
    println!("sinking {:.0} ft/min, {:?}", f64::from(sink) / FT * 60.0, f.landing());
    assert!(f.rollout.is_some_and(|r| r.stopped) && f.landing().unwrap().grade >= 60);
}

/// A player's hands go straight to the tail and the ailerons: a harder pull at the same speed is more G, half as fast
/// is far less, and held right back when slow it shakes, sinks and does not kill anybody by itself.
#[test]
fn hands_go_straight_through() {
    let pull = |knots: f64, pitch: f64| {
        let mut f = Flight::begin(Handling::Corrected, v3(0.0, 4_000.0, 0.0), V3::FORWARD, knots * KT).in_the_trainer();
        let mut most: f64 = 0.0;
        for _ in 0..300 {
            f.step(&Intent::Hands(Controls { pitch, throttle: 1.0, ..Default::default() }), &Field);
            most = most.max(f.jet.g);
        }
        (most, f)
    };
    let (soft, _) = pull(400.0, 0.3);
    let (hard, _) = pull(400.0, 0.7);
    let (slow, _) = pull(220.0, 0.7);
    println!("at 400 kt: {soft:.1} and {hard:.1} G; at 220: {slow:.1}");
    assert!(hard > soft + 1.0 && slow < hard - 1.0);
    let mut f = Flight::begin(Handling::Corrected, v3(0.0, 5_000.0, 0.0), V3::FORWARD, 200.0 * KT).in_the_trainer();
    let mut shook: f32 = 0.0;
    for _ in 0..25 * 120 {
        f.step(&Intent::Hands(Controls { pitch: 1.0, throttle: 0.5, ..Default::default() }), &Field);
        shook = shook.max(f.frame(&Field).player.dials.shake);
    }
    say("held back", &f);
    assert!(shook > 0.9 && f.crashed.is_none() && f.jet.vel.y < -15.0);
}

/// Dived at the ground by a player who holds on, somebody in the back seat takes it.
#[test]
fn the_man_behind_takes_it_before_the_ground_does() {
    for (knots, dive, bank) in [(300.0, 25.0, 0.0), (420.0, 40.0, 0.0), (350.0, 30.0, 100.0), (250.0, 60.0, 0.0)] {
        let path = V3::from_heading(0.0, -deg(dive));
        let mut f = Flight::begin(Handling::Corrected, v3(0.0, FIELD + 1_800.0, 0.0), path, knots * KT);
        f.jet.att = f.jet.att * guns_core::Quat::from_heading_pitch_bank(0.0, 0.0, deg(bank));
        let mut f = f.in_the_trainer();
        let mut lowest = f64::MAX;
        let mut took = false;
        for _ in 0..30 * 120 {
            f.step(&Intent::Hands(Controls { throttle: 0.8, ..Default::default() }), &Field);
            took |= f.frame(&Field).events.iter().any(|e| e.kind == EventKind::GcasOn);
            lowest = lowest.min(f.jet.pos.y - FIELD);
        }
        println!("{knots} kt, {dive} degrees down, banked {bank}: taken {took}, lowest {:.0} ft, {:.1} G at most", lowest / FT, f.seat.as_ref().unwrap().trainer.g_range[1]);
        assert!(f.crashed.is_none() && lowest > 3.0, "{:?}", f.fault);
        assert!(took || dive < 26.0);
    }
}

/// A second one of the same kind, whose pilot keeps his place on the player: close in, and through a turn.
#[test]
fn another_of_its_kind_flies_on_it() {
    let mut f = Flight::begin(Handling::Corrected, v3(0.0, 3_000.0, 0.0), V3::FORWARD, 300.0 * KT);
    let place = FINGERTIP;
    let beside = Flight::begin(Handling::Corrected, f.jet.pos + v3(place.right * 1.5, place.up, place.ahead - 20.0), V3::FORWARD, 300.0 * KT);
    f.wing = Wing::of(vec![Friend::new(JetId(9), Body::Flight(Box::new(beside)), vec![Order::With { lead: PLAYER, place }])]);
    let mut f = f.in_the_trainer();
    let (mut level, mut turning) = (0.0f64, 0.0f64);
    for i in 0..90 * 120 {
        let seconds = i / 120;
        let right = if (40..70).contains(&seconds) { 0.35 } else { 0.0 };
        f.step(&Intent::Lean(Lean { right, speed: 300.0 * KT, ..Default::default() }), &Field);
        assert!(f.crashed.is_none(), "{:?} at {seconds}", f.fault);
        let off = (f.wing.friends[0].spot().pos - place.of(Build::Swift).at(&Spot::of(&f.jet))).length();
        if (25..40).contains(&seconds) {
            level = level.max(off);
        } else if seconds >= 40 {
            turning = turning.max(off);
        }
    }
    println!("off his place by {level:.1} m at most in level flight, {turning:.1} m through a turn");
    assert_eq!(f.frame(&Field).others[0].kind, JetKind::Swift);
    assert!(level < 3.0 && turning < 14.0);
}

/// Pointing at the circle, and nothing more.
fn at_the_circle(f: &Flight) -> Intent {
    let cue = f.frame(&Field).wing.cue;
    let to = if cue == V3::ZERO { f.jet.vel } else { cue };
    Intent::Ring(Ring { heading: to.heading(), climb: to.elevation(), power: 0.0, speed: 330.0 * KT })
}

/// Behind a leader who flies to be caught, by somebody who only points at the circle.
#[test]
fn it_catches_and_follows_a_leader() {
    let mut f = Flight::behind_a_leader(&maps::CANYON, Handling::Corrected).in_the_trainer();
    let mut settled = None;
    for i in 0..240 * 120 {
        f.step(&at_the_circle(&f), &Field);
        assert!(f.crashed.is_none(), "{:?}", f.fault);
        if settled.is_none() && f.frame(&Field).wing.phase == WingPhase::Settled {
            settled = Some(i / 120);
        }
    }
    println!("following after {settled:?} s, {:?}", f.frame(&Field).wing);
    assert!(settled.is_some());
}

/// Somebody who flies straight at his leader: the man behind takes it in time.
#[test]
fn whoever_flies_at_his_leader_is_turned_away() {
    let mut turned = 0;
    for (right, up, back) in [(-120.0, -20.0, -300.0), (60.0, 40.0, -200.0), (150.0, -60.0, -80.0), (-40.0, 0.0, -350.0), (200.0, 30.0, 0.0)] {
        let him = v3(0.0, 3_000.0, 0.0);
        let mut f = Flight::begin(Handling::Corrected, him + v3(right, up, back), V3::FORWARD, 320.0 * KT);
        let lead = Flight::begin(Handling::Corrected, him, V3::FORWARD, 300.0 * KT);
        f.wing = Wing::of(vec![Friend::new(JetId(9), Body::Flight(Box::new(lead)), vec![Order::Turn { bank: 0.0, knots: 300.0 }])]);
        let mut f = f.in_the_trainer();
        let (mut nearest, mut avoided) = (f64::MAX, false);
        for _ in 0..40 * 120 {
            let him = f.wing.friends[0].spot();
            let to = him.pos + him.vel * 0.3 - f.jet.pos;
            f.step(&Intent::Ring(Ring { heading: to.heading(), climb: to.elevation(), power: 0.0, speed: him.vel.length() + 20.0 }), &Field);
            assert!(f.crashed.is_none(), "from {right} {up} {back}");
            avoided |= f.frame(&Field).events.iter().any(|e| e.kind == EventKind::AvoidOn);
            let (me, him) = (Spot::of(&f.jet), f.wing.friends[0].spot());
            nearest = nearest.min(between_two((me.build, me.pos, me.att), (him.build, him.pos, him.att)));
        }
        println!("from {right} {up} {back}: never nearer than {nearest:.1} m");
        turned += u32::from(avoided);
    }
    assert!(turned >= 3);
}

/// Chosen in the menu it is waited for once, flown again when the flight begins again, and left for the jet.
#[test]
fn everything_on_its_page_is_flown_in_it() {
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    let mut app = App::new(Box::new(Field), b"begun yes", false);
    let mut time = 0.0;
    let mut frames = |app: &mut App, n: u32, keys: u32| {
        for _ in 0..n {
            time += 1.0 / 60.0;
            let device = if keys == 0 { Device::Pad } else { Device::Keyboard };
            app.advance(time, &DeviceInput { device: device as u32, pads: 1, keys, keys_pressed: keys, ..Default::default() });
        }
    };
    frames(&mut app, 5, 0);
    let mut asked = 0;
    for go in Go::all().filter(|go| go.craft() == Craft::Swift) {
        app.fly_to(go, &none);
        if let Some(craft) = app.wants() {
            asked += 1;
            frames(&mut app, 60, 0);
            assert_eq!((craft, app.frame().player.kind), (Craft::Swift, JetKind::F22), "the jet flies on meanwhile");
            app.arrives(craft, true);
        }
        frames(&mut app, 30, 0);
        let jet = &app.frame().player;
        assert!(jet.kind == JetKind::Swift && jet.alive, "{go:?}");
        assert_eq!(jet.on_ground, go == Go::SchoolOff);
        assert_eq!(app.run().is_some(), matches!(go, Go::Loop | Go::SchoolFollow | Go::Closed));
        // R begins it again.
        frames(&mut app, 1, key::R);
        frames(&mut app, 30, 0);
        assert_eq!(app.frame().player.kind, JetKind::Swift, "{go:?} again");
    }
    assert_eq!(asked, 1);
    app.fly_to(Go::About, &none);
    frames(&mut app, 5, 0);
    assert_eq!(app.frame().player.kind, JetKind::F22);
}

/// The first time in it there are four things to try, and nobody has to.
#[test]
fn its_own_controls_are_tried_once() {
    use guns_app::teach::Move;
    let mut app = App::new(Box::new(guns_app::Plain), b"begun yes", false);
    let mut time = 5.0;
    app.fly_to(Go::SchoolAbout, &DeviceInput::default());
    app.arrives(Craft::Swift, true);
    let mut step = |app: &mut App, keys: u32| {
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        time
    };
    let from = step(&mut app, 0);
    assert_eq!(app.frame().player.kind, JetKind::Swift);
    let mut now = step(&mut app, 0);
    while app.tries().is_some() {
        let keys = match app.caption().control {
            Some(Move::Fly([x, _])) if x != 0.0 => key::RIGHT,
            Some(Move::Fly(_)) => key::DOWN,
            Some(Move::Power(p)) => if p > 0.0 { key::W } else { key::S },
            _ => 0,
        };
        now = step(&mut app, keys);
        assert!(now - from < 40.0 && app.frame().player.alive, "{:?}", app.lesson());
    }
    println!("{:.0} s", now - from);
    assert!(now - from > 2.0);
}
