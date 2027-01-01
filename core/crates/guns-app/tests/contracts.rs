//! Core playability and flight-model contracts across devices and modes.
//!
//! Each test holds one concrete invariant: cockpit-first views, up-is-up look outside aircraft, late ground pull-up that
//! leaves low flying alone, direct default controls with speed brake at idle, steady views on quick pull taps, short menus,
//! honest helicopter and bush controls, and single-thumb remote / binary-trigger controller handling.

use guns_app::bush::Bush;
use guns_app::career::Career;
use guns_app::comfort::{Comfort, Desk, Reach, Row};
use guns_app::dogfight::Phase;
use guns_app::flight::{Flight, Intent};
use guns_app::foot::errand::{By, Errand, Gives, How, Place};
use guns_app::foot::Foot;
use guns_app::hands::{Hands, Pad};
use guns_app::helo::{HeloFlight, Sortie};
use guns_app::helo_hands::HeloHands;
use guns_app::land::Plain;
use guns_app::pair::Pair;
use guns_app::quad::hands::Hands as QuadHands;
use guns_app::remote::{self, Boost, End};
use guns_app::runway::Runway;
use guns_app::shootout::Shootout;
use guns_app::wheels::view::{Follow, Ride};
use guns_app::{App, Go, Land, Settings};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{Controls, Device, DeviceInput, Frame, Quat, V3, button, key, v3};
use guns_flight::helo::{self, Help};
use guns_flight::{Handling, Stick};
use guns_render::Seat;

struct FlatField;
impl Land for FlatField {
    fn height(&self, _: f64, _: f64) -> f64 {
        300.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        300.0
    }
    fn runway(&self) -> Option<Runway> {
        Some(Runway { threshold: v3(33_000.0, 300.0, 29_700.0), heading: 5.93, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.2 })
    }
}

/// Every aircraft mode opens in cockpit view by default: jet, bush plane, and every seat of two-player rejoin.
#[test]
fn cockpit_is_the_default_view_for_aircraft_flights() {
    let settings = Settings::default();
    assert!(!settings.easy, "default flying uses the aircraft's own stick");
    let mut app = App::new(Box::new(Plain), b"begun yes\npilot yes\n", false);
    app.fly_free();
    app.advance(1.0, &DeviceInput::default());
    assert_eq!(app.scene().seat, Seat::Cockpit, "jet free flight starts in cockpit");

    let bush = Bush::new(0, &Plain);
    assert!(bush.inside(), "bush plane starts in cockpit");

    let mut career = Career::default();
    let pair = Pair::new(&Plain, app.conditions().light(), &mut career, false, settings.view);
    for (i, v) in pair.views.iter().enumerate() {
        assert_eq!(*v, settings.view, "pair seat {i} starts in cockpit view");
    }
}

/// Pushing a stick up looks up (never inverted) across non-aircraft modes: hangar first-person, walking, driving cameras,
/// small drone, and pilot head look.
#[test]
fn non_aircraft_look_pushes_up_to_look_up() {
    // 1. Hangar first-person shootout: right stick up pitches aim upward.
    let mut shootout = Shootout::new(1);
    shootout.meet([true, false, false, false]);
    let up_pad = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.0, 1.0], ..Default::default() };
    for _ in 0..30 {
        shootout.read(&[Some(up_pad), None, None, None]);
        shootout.tick();
    }
    assert!(shootout.fighters[0].pitch > 0.1 && shootout.fighters[0].axes().2.y > 0.1, "shootout up looks up: {}", shootout.fighters[0].pitch);

    // 2. Walking on foot (both inside/first-person and third-person): right stick up pitches camera upward.
    let place = Place { name: "START".into(), at: [0.0, 0.0], heading_deg: 0.0, how: How::Door, called: "START".into() };
    let end = Place { name: "END".into(), at: [0.0, 50.0], heading_deg: 0.0, how: How::Door, called: "END".into() };
    let errand = Errand { title: "WALK".into(), asks: String::new(), says: String::new(), from: place, legs: vec![(By::Foot, end)], gives: Gives::Nothing };
    for inside in [true, false] {
        let mut foot = Foot::new(errand.clone(), Vec::new(), &Plain);
        foot.inside = inside;
        let before = foot.camera(&Plain).att.forward().y;
        for _ in 0..30 {
            foot.read(&up_pad, 1920.0, None, &Plain, 1.0 / 60.0);
            foot.follow(1.0, 1.0 / 60.0);
        }
        let after = foot.camera(&Plain).att.forward().y;
        assert!(after > before + 0.15, "foot inside={inside} up looks up: {before} -> {after}");
    }

    // 3. Driving camera (both interior and chase): positive vertical look tilts camera upward.
    let ride = Ride { floor: V3::ZERO, att: Quat::IDENTITY, vel: V3::FORWARD * 10.0, eye: v3(-0.4, 1.2, 0.2), down: 0.0, back: 5.5, up: 2.0 };
    let mut neutral = Follow::default();
    let mut looked_up = Follow::default();
    for _ in 0..30 {
        neutral.follow(&ride, [0.0, 0.0], 1.0 / 60.0);
        looked_up.follow(&ride, [0.0, 1.0], 1.0 / 60.0);
    }
    assert!(looked_up.inside(&ride).att.forward().y > neutral.inside(&ride).att.forward().y + 0.1, "driving inside up looks up");
    assert!(looked_up.behind(&ride, &|_, _| 0.0).att.forward().y > neutral.behind(&ride, &|_, _| 0.0).att.forward().y + 0.1, "driving chase up looks up");

    // 4. Small drone: stick up climbs and goes forward without inversion.
    let mut quad = QuadHands::default();
    let drone_in = DeviceInput { device: Device::Pad as u32, pads: 1, left: [0.0, 1.0], right: [0.0, 1.0], ..Default::default() };
    quad.read(&drone_in, 1.0 / 60.0);
    assert!(quad.wish.ahead > 0.5 && quad.wish.climb > 0.5, "drone sticks are up-is-up: {:?}", quad.wish);

    // 5. Pilot head look on right stick: pushing up pitches head upward.
    let mut hands = Hands::default();
    let frame = Frame::default();
    for _ in 0..20 {
        hands.fly(&up_pad, &frame, 1.0 / 60.0);
    }
    assert!(hands.look.up > 0.2, "head look up is positive: {}", hands.look.up);
}

/// Low treetop flight and steep dives miles above the ground do not trip automatic ground pull-up; switching it off or
/// holding the paddle override lets the pilot keep the jet.
#[test]
fn low_level_flight_and_high_dives_do_not_trip_ground_pull_up() {
    // Treetop pass at 25 m AGL, 400 kt, level for 5 seconds: never trips pull-up.
    let mut low = Flight::begin(Handling::Corrected, v3(0.0, 25.0, 0.0), V3::FORWARD, 400.0 * KT);
    for _ in 0..120 * 5 {
        low.step(&Intent::Stick(Stick { g: Some(1.0), ..Default::default() }), &Plain);
        assert!(!low.frame(&Plain).gcas.flying, "level flight at 25 m AGL must not trip pull-up");
    }

    // Steep 35-degree dive at 1,800 m AGL (~6,000 ft) for 2 seconds: miles of room, never trips pull-up.
    let dive = V3::from_heading(0.0, -deg(35.0));
    let mut high_dive = Flight::begin(Handling::Corrected, v3(0.0, 1_800.0, 0.0), dive, 450.0 * KT);
    for _ in 0..120 * 2 {
        high_dive.step(&Intent::Stick(Stick { g: Some(1.0), ..Default::default() }), &Plain);
        assert!(!high_dive.frame(&Plain).gcas.flying, "dive at 1,800 m AGL must not trip pull-up");
    }

    // Hard 70-degree banked turn at 60 m AGL while the pilot is pulling to hold level: pilot's path clears.
    let mut turn = Flight::begin(Handling::Corrected, v3(0.0, 60.0, 0.0), V3::FORWARD, 380.0 * KT);
    turn.jet.att = Quat::from_heading_pitch_bank(0.0, 0.0, deg(70.0));
    for _ in 0..120 * 3 {
        turn.step(&Intent::Stick(Stick { g: Some(3.0), ..Default::default() }), &Plain);
        assert!(!turn.frame(&Plain).gcas.flying, "banked turn pulling clear at 60 m AGL must not trip pull-up");
    }

    // With pull-up OFF, a nose-down dive meets the ground without intervention.
    let mut off = Flight::begin(Handling::Corrected, v3(0.0, 300.0, 0.0), V3::from_heading(0.0, -deg(35.0)), 420.0 * KT);
    off.pull_up = guns_app::flight::PullUp::Off;
    for _ in 0..120 * 8 {
        off.step(&Intent::Stick(Stick { g: Some(1.0), ..Default::default() }), &Plain);
        assert!(!off.frame(&Plain).gcas.flying, "pull-up off must never engage");
        if off.crashed.is_some() {
            break;
        }
    }
    assert!(off.crashed.is_some(), "with pull-up off a steep dive into terrain crashes");

    // Holding override_limit holds off automatic pull-up even in a low dive.
    let mut held_off = Flight::begin(Handling::Corrected, v3(0.0, 260.0, 0.0), V3::from_heading(0.0, -deg(35.0)), 420.0 * KT);
    for _ in 0..120 * 6 {
        held_off.step(&Intent::Stick(Stick { g: Some(1.0), override_limit: true, ..Default::default() }), &Plain);
        assert!(!held_off.frame(&Plain).gcas.flying, "override paddle must hold off pull-up");
        if held_off.crashed.is_some() {
            break;
        }
    }
    assert!(held_off.crashed.is_some(), "holding override into the ground lets it crash");
}

/// One throttle owns power and the speed brake at idle; dogfight starts ready to fire and knock-it-off leaves the pilot
/// flying freely without crashing or reloading.
#[test]
fn speed_brake_lives_at_idle_and_dogfight_fires_and_knocks_off() {
    // Speed brake extends when throttle is brought all the way to idle (0.0) and retracts when power comes back up.
    let mut f = Flight::begin(Handling::Corrected, v3(0.0, 2_000.0, 0.0), V3::FORWARD, 400.0 * KT);
    let idle = Intent::Hands(Controls { throttle: 0.0, ..Default::default() });
    for _ in 0..120 {
        f.step(&idle, &Plain);
    }
    assert!(f.frame(&Plain).player.surfaces.brake > 0.3, "idle throttle extends speed brake");
    let power = Intent::Hands(Controls { throttle: 0.8, ..Default::default() });
    for _ in 0..120 {
        f.step(&power, &Plain);
    }
    assert!(f.frame(&Plain).player.surfaces.brake < 0.1, "advancing throttle retracts speed brake");

    // Dogfight: button shoots immediately on press, stops on release, and knock-it-off enters Phase::Left cleanly.
    let mut app = App::new(Box::new(FlatField), b"begun yes\npilot yes\n", false);
    app.fly_to(Go::Dogfight, &DeviceInput::default());
    assert!(app.dogfight().phase.is_on());
    let mut t = 10.0;
    app.advance(t, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    t += 1.0 / 60.0;
    app.advance(t, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    let ammo_before = app.frame().player.ammo;
    assert_eq!(ammo_before, 480, "dogfight begins with a full gun");
    for _ in 0..15 {
        t += 1.0 / 60.0;
        app.advance(t, &DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::RB, ..Default::default() });
    }
    let ammo_after = app.frame().player.ammo;
    assert!(ammo_after < ammo_before, "pressing shoot fires rounds: {ammo_before} -> {ammo_after}");
    for _ in 0..10 {
        t += 1.0 / 60.0;
        app.advance(t, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    }
    assert_eq!(app.frame().player.ammo, ammo_after, "releasing shoot stops firing");

    let pos_before = app.frame().player.pos;
    app.knock_it_off();
    assert_eq!(app.dogfight().phase, Phase::Left, "knock-it-off ends the fight quietly");
    t += 1.0 / 60.0;
    app.advance(t, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    assert!(app.frame().player.alive && (app.frame().player.pos - pos_before).length() < 30.0, "flight carries on from same place");
}

#[test]
fn holding_the_trigger_after_the_last_round_stops_the_firing_effects() {
    let mut app = App::new(Box::new(FlatField), b"begun yes\npilot yes\n", false);
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.fly_to(Go::Dogfight, &input);
    app.advance(10.0, &input);
    input.buttons = button::RB;
    for frame in 1..=310 {
        app.advance(10.0 + f64::from(frame) / 60.0, &input);
        if frame == 30 {
            assert!(app.frame().player.firing && app.frame().player.ammo > 0);
        }
    }
    let player = &app.frame().player;
    assert!(player.alive);
    assert_eq!(player.ammo, 0);
    assert!(!player.firing);
}

/// A quick pull tap leaves the cockpit camera steady on pad, keyboard, and remote alike; a sustained pull looks up into
/// the turn.
#[test]
fn quick_pull_tap_leaves_view_steady_on_every_device() {
    let measure = |device: Device, seconds: f64| {
        let mut app = App::new(Box::new(FlatField), b"begun yes\npilot yes\nview cockpit\nlook full\n", false);
        app.fly_free();
        let mut t = 5.0;
        app.advance(t, &DeviceInput { device: device as u32, pads: 1, ..Default::default() });
        let up_of = |a: &App| {
            let (cam, att) = (a.scene().camera, a.frame().player.att);
            to_deg(att.unrotate(cam.att.forward()).elevation())
        };
        let (mut most, mut quickest, mut was) = (0.0f64, 0.0f64, up_of(&app));
        for i in 0..160 {
            let held = f64::from(i) / 60.0 < seconds;
            t += 1.0 / 60.0;
            let input = match device {
                Device::Keyboard => DeviceInput { device: device as u32, keys: if held { key::DOWN } else { 0 }, ..Default::default() },
                Device::Remote => DeviceInput { device: device as u32, left: [0.0, if held { -1.0 } else { 0.0 }], touching: remote::TURNED, ..Default::default() },
                _ => DeviceInput { device: device as u32, pads: 1, left: [0.0, if held { -1.0 } else { 0.0 }], ..Default::default() },
            };
            app.advance(t, &input);
            let now = up_of(&app);
            (most, quickest, was) = (most.max(now), quickest.max((now - was).abs() * 60.0), now);
        }
        (most, quickest)
    };
    for device in [Device::Pad, Device::Keyboard, Device::Remote] {
        let (tap_up, tap_rate) = measure(device, 0.15);
        assert!(tap_up < 1.5 && tap_rate < 8.0, "{device:?} quick tap whipped camera: {tap_up:.2} deg at {tap_rate:.1} deg/s");
        let (held_up, _) = measure(device, 2.5);
        assert!(held_up > 15.0, "{device:?} sustained pull should look into the turn: {held_up:.1} deg");
    }
}

/// First-page settings stay within ten lines on every device, the last one the credits, and the front door opens
/// with DOGFIGHT first and lit.
#[test]
fn settings_first_page_is_compact_and_front_door_opens_on_dogfight() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
        for reach in [Reach::Both, Reach::Left, Reach::Right] {
            let mut comfort = Comfort::default();
            comfort.reach = reach;
            let rows = Desk::default().rows(&comfort, device);
            // What is used, MORE, and then the credits.
            assert!(rows.len() <= 10, "{device:?} {reach:?} first settings page exceeds 10 rows: {}", rows.len());
            assert_eq!(rows.last(), Some(&Row::Credits), "{device:?} {reach:?}");
        }
    }
    let mut app = App::new(Box::new(FlatField), b"begun yes\npilot yes\n", false);
    app.open_front();
    assert!(app.dogfight().phase.is_on());
    assert!(app.told().is_empty());
    app.pause();
    // The ring and the middle alone: the main menu is the last line but one of the page.
    let way = app.way("end");
    let mut time = 0.0;
    for b in way.iter().map(|step| if step.is_choose() { button::A } else { step.button() }) {
        for n in 0..20 {
            time += 1.0 / 60.0;
            let held = if n == 0 { b } else { 0 };
            app.advance(time, &DeviceInput { device: Device::Pad as u32, buttons: held, pressed: held, ..Default::default() });
        }
    }
    let told = app.told();
    assert!(!told.is_empty(), "front door lists choices");
    assert_eq!(told[0].name, "dogfight", "first front-door line is dogfight: {:?}", told[0]);
    assert!(told[0].lit, "dogfight is lit by default on the front door");
}

/// Helicopter pad controls never fall back to easy ground-speed steering, pass raw right-stick yaw, freeze collective while
/// RB looks round, and cap rate damping at 10%; bush plane trim responds directly to the D-pad.
#[test]
fn helicopter_and_bush_controls_stay_honest_on_pad() {
    // Helicopter on pad: even constructed with Help::Easy, pad runs Help::Steady (never Easy).
    let flight = HeloFlight::new(Sortie::home(), &Plain);
    let mut hands = HeloHands::with(Help::Easy);
    let yaw_in = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.8, 0.0], ..Default::default() };
    let (ask, _) = hands.fly(&yaw_in, &flight, false, 1.0 / 60.0);
    let guns_app::helo::Ask::Sticks(s, _) = ask else { panic!("expected Sticks") };
    assert_eq!(s.help, Help::Steady, "pad helicopter never uses Help::Easy");
    assert!(s.yaw > 0.4, "right stick across produces raw yaw: {}", s.yaw);
    assert!((helo::AUTHORITY - 0.10).abs() < 1e-9, "rate damping authority stays capped at 10%");

    // Holding RB turns right stick into look and freezes collective/yaw.
    let lever_before = hands.shown_lever();
    let look_in = DeviceInput { device: Device::Pad as u32, pads: 1, right: [0.9, 0.9], buttons: button::RB, ..Default::default() };
    let (ask, _) = hands.fly(&look_in, &flight, false, 1.0 / 60.0);
    let guns_app::helo::Ask::Sticks(s, _) = ask else { panic!("expected Sticks") };
    assert_eq!(s.yaw, 0.0, "RB look freezes yaw");
    assert!((hands.shown_lever() - lever_before).abs() < 1e-9, "RB look freezes collective");
    assert!(hands.look.right > 0.0 && hands.look.up > 0.0, "RB look moves camera: {:?}", hands.look);

    // Holding LB engages single-button trim.
    let trim_in = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::LB, ..Default::default() };
    let (ask, _) = hands.fly(&trim_in, &flight, false, 1.0 / 60.0);
    let guns_app::helo::Ask::Sticks(s, _) = ask else { panic!("expected Sticks") };
    assert!(s.trim, "LB engages helicopter trim");

    // Bush plane on pad: D-pad adjusts pitch and rudder trim manually.
    let mut bush = Bush::new(0, &Plain);
    let (pitch_trim0, rudder_trim0) = (bush.cub.trim, bush.cub.rudder_trim);
    let trim_pad = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::DOWN | button::RIGHT, ..Default::default() };
    for _ in 0..30 {
        bush.read(&trim_pad, 1920.0, None, &Plain, 1.0 / 60.0);
        bush.step(&Plain);
    }
    assert!(bush.cub.trim > pitch_trim0 + 0.02, "D-pad down trims nose up");
    assert!(bush.cub.rudder_trim > rudder_trim0 + 0.02, "D-pad right trims right rudder");
}

/// Click-ring remote works sideways without motion sensors, switches boost modes cleanly, and binary on/off triggers ramp
/// smoothly for partial rudder control.
#[test]
fn remote_and_binary_trigger_pads_behave_honestly() {
    // Sideways remote rotates ring directions cleanly without tilt.
    let raw = DeviceInput { device: Device::Remote as u32, buttons: button::UP, ..Default::default() };
    let turned = remote::sideways(&raw, End::Left);
    assert!(turned.left[0] < -0.9 && turned.left[1].abs() < 0.01, "ring up on left-hand sideways remote steers left: {:?}", turned.left);

    // Context-sensitive boost: free flight middle = all power; finals/close middle = +5 kt step.
    let mut boost = Boost::default();
    let click = DeviceInput { device: Device::Remote as u32, buttons: button::CLICK, pressed: button::CLICK, ..Default::default() };
    let free = boost.read(&click, false, 300.0 * KT, 300.0 * KT, (160.0 * KT, 500.0 * KT), 1.0 / 60.0);
    assert_eq!(free.power, 1.0, "free-flight middle press commands full power");
    let mut finals = Boost::little();
    let step = finals.read(&click, true, 160.0 * KT, 160.0 * KT, (140.0 * KT, 220.0 * KT), 1.0 / 60.0);
    assert_eq!(step.power, 0.0, "finals tap must not command afterburner");
    assert!((step.speed - 165.0 * KT).abs() < 0.1, "finals tap steps speed by 5 kt");

    // Binary on/off triggers ramp over ~0.5 s instead of snapping straight to 1.0.
    let mut pad = Pad::default();
    let on = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 1.0], ..Default::default() };
    let first = pad.read(&on, 0.1);
    assert!(first.pedals > 0.1 && first.pedals < 0.35, "binary trigger ramps smoothly: {}", first.pedals);
    for _ in 0..6 {
        pad.read(&on, 0.1);
    }
    let full = pad.read(&on, 0.1);
    assert!((full.pedals - 1.0).abs() < 1e-6, "binary trigger reaches full travel when held: {}", full.pedals);
}
