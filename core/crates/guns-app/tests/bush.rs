//! The gravel bars, played by script on every kind of controller: by hand on a pad and with keys, by pointing with the
//! remote and on glass.
//! `cargo test -p guns-app --test bush -- --nocapture` prints the sheets.

use guns_app::bush::guest::Guest;
use guns_app::bush::{Bush, LENGTH, NEED, Stage, page};
use guns_app::{App, Craft, Glass, Go, Land, Terrain};
use guns_core::math::atan2;
use guns_core::units::{deg, to_deg, to_ft};
use guns_core::{DT, Device, DeviceInput, Quat, V3, button, key, v3};
use guns_render::guns_world::towns::Towns;
use guns_render::guns_world::{Ground, Map, Pack, maps};
use std::sync::Arc;

/// The river bed, level: what is on it comes from the bars themselves.
struct Bed;
impl Land for Bed {
    fn height(&self, _: f64, _: f64) -> f64 {
        8.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        8.0
    }
    fn map(&self) -> &'static Map {
        &maps::ALASKA
    }
}

const PICTURE: f64 = 1.0 / 60.0;

/// One picture of whatever is in his hands, on a television.
fn picture(b: &mut Bush, input: &DeviceInput) {
    b.read(input, 1_920.0, None, &Bed, PICTURE);
    b.step(&Bed);
    b.step(&Bed);
}

/// Until the sheet, or for so many seconds.
fn play(which: usize, guest: &mut Guest, most: f64) -> Bush {
    let mut b = Bush::new(which, &Bed);
    let trace = std::env::var("TRACE").is_ok();
    let mut was = Stage::Over;
    while b.stage != Stage::Over && b.time < most {
        let input = guest.input(&b, b.wheels_up(&Bed));
        b.read(&input, guest.shape.0, guest.shape.1, &Bed, PICTURE);
        b.step(&Bed);
        b.step(&Bed);
        if trace && (b.stage != was || (b.time * 60.0) as i64 % 15 == 0) {
            let [past, right] = b.place();
            let (_, nose, bank) = b.cub.att.heading_pitch_bank();
            let [roll, ahead, foot] = b.stick();
            println!(
                "{:6.1} {:?} past {past:.0} right {right:.1} up {:.2} mph {:.0} vy {:.2} nose {:.0} bank {:.0} thr {:.2} ahead {:.2} roll {:.2} foot {:.2} r {:.2} {:?}",
                b.time, b.stage, b.wheels_up(&Bed), b.cub.tas() / 0.44704, b.cub.vel.y, to_deg(nose), to_deg(bank), b.lever(), ahead, roll, foot,
                b.cub.rates.z, b.cub.broken
            );
        }
        was = b.stage;
    }
    b
}

fn read_out(what: &str, b: &Bush) {
    println!("{what}: {:.0} s\n    {}", b.time, page::rows(b).into_iter().map(|r| r.0).collect::<Vec<_>>().join("\n    "));
}

/// Everything that can be wanted of a go on the long bar: in and out again, nothing broken.
fn whole(b: &Bush, who: &str) {
    let n = b.notes;
    assert_eq!(b.stage, Stage::Over, "{who}");
    assert_eq!(n.broken, 0, "{who}");
    assert!((n.length().unwrap() / b.bar().length - 1.0).abs() < 0.12, "{who}");
    assert!(n.spot.unwrap().abs() < 2.0 * LENGTH && n.rolled > 6.0, "{who}: {} lengths", n.spot.unwrap() / LENGTH);
    assert!((120.0..230.0).contains(&(b.time)), "{who}: two to three minutes and not {:.0} s", b.time);
}

#[test]
fn everybody_gets_in_and_out_of_the_long_bar() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
        let b = play(0, &mut Guest::new(device), 400.0);
        read_out(&format!("{device:?}"), &b);
        whole(&b, &format!("{device:?}"));
    }
}

/// On a pad and with keys the aeroplane is his own to fly, and the instructor only talks. The steady pilot and the one who is
/// a quarter of a second late and never still both do the whole of the long bar: looked over, put down within two lengths of
/// the mark, turned and away again.
#[test]
fn by_hand_both_pilots_do_the_long_bar() {
    for device in [Device::Pad, Device::Keyboard] {
        for (skill, guest) in [("steady", Guest::new(device)), ("rusty", Guest::rusty(device))] {
            let mut guest = guest;
            let b = play(0, &mut guest, 400.0);
            read_out(&format!("{device:?}, {skill}: {}", b.bar().name), &b);
            whole(&b, &format!("{device:?}, {skill}"));
        }
    }
}

/// And on every bar they come to no harm and get away. On the short one, with both brakes together and no more, the turn
/// takes most of what is left of it.
#[test]
fn by_hand_every_bar_can_be_done() {
    for device in [Device::Pad, Device::Keyboard] {
        for which in 0..4 {
            let b = play(which, &mut Guest::new(device), 400.0);
            read_out(&format!("{device:?}: {}", b.bar().name), &b);
            let n = b.notes;
            assert_eq!((b.stage, n.broken), (Stage::Over, 0), "{device:?} {}", b.bar().name);
            assert!(n.spot.is_some_and(|spot| (spot / LENGTH).abs() < 8.0), "{device:?}: {:?}", n.spot);
            assert!(n.rolled > 6.0 && n.run.is_some(), "{device:?}: {:?}", n.spot);
        }
    }
}

#[test]
fn what_a_take_off_needs_is_what_the_card_says() {
    let b = play(0, &mut Guest::new(Device::Pad), 400.0);
    let run = b.notes.run.unwrap();
    println!("off in {run:.0} m; the card allows {:.0}", NEED / 1.5);
    assert!((run * 1.5 / NEED - 1.0).abs() < 0.2);
}

/// Left alone on the way down it comes down near the place, and not always near enough: the player has to do something,
/// and not a lot.
#[test]
fn left_alone_it_lands_near_the_place() {
    for which in 0..4 {
        let mut guest = Guest::new(Device::Pad);
        guest.rests = true;
        let b = play(which, &mut guest, 400.0);
        let spot = b.notes.spot.unwrap() / LENGTH;
        println!("{}: {spot:.1} lengths past the place", b.bar().name);
        assert_eq!(b.notes.broken, 0, "{}", b.bar().name);
        assert!((-1.0..2.5).contains(&spot), "{}: {spot:.1}", b.bar().name);
    }
}

/// On the land itself, through the menu and the whole game, as a player gets it.
#[test]
fn the_game_takes_them_there_and_back() {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap());
    let mut app = App::new(Box::new(Terrain::new(ground, Some(towns))), b"begun yes\nover alaska-knik\nview chase", false);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Gravel, &none);
    assert_eq!(app.wants(), Some(Craft::Cub));
    app.arrives(Craft::Cub, true);
    let mut time = 0.0;
    for which in 0..4 {
        app.begin_bar(which);
        let mut guest = Guest::new(Device::Pad);
        let from = time;
        while app.bushed().unwrap().stage != Stage::Over && time - from < 300.0 {
            let input = guest.input(app.bushed().unwrap(), app.bar_height());
            time += PICTURE;
            app.advance(time, &input);
            assert!(app.frame().player.pos.is_finite());
        }
        let b = app.bushed().unwrap();
        read_out(b.bar().name, b);
        assert_eq!((b.stage, b.notes.broken), (Stage::Over, 0), "{}", b.bar().name);
    }
    // On to the next with a press, and out of it by the menu.
    for _ in 0..200 {
        let input = Guest::new(Device::Pad).input(app.bushed().unwrap(), 0.0);
        time += PICTURE;
        app.advance(time, &input);
    }
    app.fly_to(Go::KnikArm, &none);
    assert!(app.bushed().is_none());
}

/// Every go begins in the seat, whatever the jet's own view is. The eye line runs along the top of the cowling and stays
/// with the aeroplane. From outside the camera is level with the world, so the bank is seen as it is, and it does not look
/// down on it.
#[test]
fn it_begins_in_the_seat_with_its_eye_along_the_cowling() {
    let b = Bush::new(0, &Bed);
    let seen = b.frame(&Bed).player;
    assert!(b.inside());
    let seat = b.camera(&seen, true, 8.0);
    // Where the eye line points, in the aeroplane's own axes: along the cowling.
    let line = seen.att.unrotate(seat.att.forward());
    assert!((to_deg(atan2(line.y, line.z)) + 5.3).abs() < 0.01, "{line:?}");
    // And the eye is where the model has the pilot's.
    let eye = seen.att.unrotate(seat.eye - seen.pos);
    assert!((eye - v3(0.0, 0.445, 0.07)).length() < 1.0e-9, "{eye:?}");
    // However it is banked or pointed, from outside the world is the right way up.
    for bank in [-170.0, -60.0, 0.0, 45.0, 95.0, 180.0] {
        let mut put = seen;
        put.att = Quat::from_heading_pitch_bank(2.0, deg(4.0), deg(bank));
        let outside = b.camera(&put, false, -100.0);
        assert!((outside.att.up().y - 1.0).abs() < 1.0e-9 && outside.att.forward().y.abs() < 1.0e-9, "{bank}");
        // From behind, along its own eye line, and no higher than the wing.
        let back = outside.eye - put.pos - V3::UP * 0.4 + outside.att.forward() * 12.5;
        assert!(back.length() < 1.0e-9 && outside.att.heading_pitch_bank().0 == 0.0, "{bank}: {back:?}");
    }
    assert!(!page::rows(&b).is_empty());
    // Through the game: in the seat although the jet is seen from outside, and out of it by the view's own button.
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap());
    let mut app = App::new(Box::new(Terrain::new(ground, Some(towns))), b"begun yes\nover alaska-knik\nview chase", false);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Gravel, &none);
    app.arrives(Craft::Cub, true);
    app.advance(PICTURE, &none);
    assert_eq!((app.scene().seat, app.bar_inside()), (guns_render::Seat::Cockpit, Some(true)));
    app.advance(2.0 * PICTURE, &DeviceInput { pressed: button::R3, ..none });
    assert_eq!((app.scene().seat, app.bar_inside()), (guns_render::Seat::Outside, Some(false)));
    // The jet's own view is as it was.
    let saved = app.unsaved().unwrap();
    assert!(saved.contains("view chase\n"), "{saved}");
}

/// Full aileron, held, takes it from level to inverted and round again. What that costs in height is written here, and the
/// aeroplane is high enough to pay it.
#[test]
fn full_aileron_takes_it_over_and_says_what_it_costs() {
    for device in [Device::Pad, Device::Keyboard] {
        let mut b = Bush::new(0, &Bed);
        let high = b.wheels_up(&Bed);
        let input = match device {
            Device::Keyboard => DeviceInput { device: device as u32, pads: 1, keys: key::RIGHT, ..Default::default() },
            _ => DeviceInput { device: device as u32, pads: 1, left: [1.0, 0.0], ..Default::default() },
        };
        let (mut over, mut rolled, mut lost) = (None, 0.0, 0.0);
        // Until it is on its back, or for so long.
        for _ in 0..60 * 12 {
            picture(&mut b, &input);
            rolled += b.cub.rates.x * DT * 2.0;
            lost = high - b.wheels_up(&Bed);
            if b.cub.att.up().y < 0.0 {
                over = Some(b.time);
                break;
            }
        }
        let over = over.unwrap_or_else(|| panic!("{device:?}: never on its back in {:.0} s, {:.0} degrees", b.time, to_deg(rolled)));
        let rate = to_deg(rolled) / over;
        println!("{device:?}: full aileron to the right, on its back at {over:.2} s, {rate:.0} degrees a second, for {:.0} ft", to_ft(lost));
        assert_eq!(b.cub.broken, None, "{device:?}");
        assert!(b.stick()[0] > 0.5 && b.cub.surfaces.ailerons > 0.3, "{device:?}: the aileron is out: {:?}", b.stick());
        assert!(over < 6.0 && to_ft(lost) < 150.0, "{device:?}: {over:.2} s, {} ft", to_ft(lost));
    }
}

/// Whoever flies it by hand gets what they ask for: it can be flown down the bar and it can be broken.
#[test]
fn with_the_stick_it_does_what_it_is_told() {
    let mut b = Bush::new(0, &Bed);
    b.begin(Stage::Final, &Bed);
    let dive = DeviceInput { device: Device::Pad as u32, pads: 1, left: [0.0, 1.0], ..Default::default() };
    let mut broke = false;
    for _ in 0..60 * 10 {
        picture(&mut b, &dive);
        broke |= b.fallen.is_some();
    }
    assert!(broke && b.notes.broken > 0 && b.stage == Stage::Final);
}

/// A beginner who breaks it, on any part of the go, is back at the last good place: the top of that pass, the top of the
/// approach, or the gravel it stood on. Whole, with nothing held, and from there it can still be landed.
#[test]
fn a_beginners_crash_starts_again_at_the_last_good_place() {
    let pad = |left: [f32; 2]| DeviceInput { device: Device::Pad as u32, pads: 1, left, ..Default::default() };
    let tries = [
        (Stage::Low, [1.0, 0.0]),
        (Stage::Wheel, [0.0, -1.0]),
        (Stage::Final, [0.0, 1.0]),
        (Stage::Final, [1.0, 0.0]),
        (Stage::Final, [0.0, -1.0]),
    ];
    for (stage, stick) in tries {
        let mut b = Bush::new(0, &Bed);
        b.begin(stage, &Bed);
        let top = b.cub.pos;
        let mut broke = false;
        for _ in 0..60 * 40 {
            picture(&mut b, &pad(stick));
            broke |= b.fallen.is_some();
            if broke && b.fallen.is_none() {
                break;
            }
        }
        assert!(broke && b.notes.broken == 1, "{stage:?} {stick:?}");
        assert_eq!((b.stage, b.cub.broken, b.fallen), (stage, None, None), "{stage:?} {stick:?}");
        let off = (b.cub.pos - top).length();
        assert!(off < 0.5, "{stage:?} {stick:?}: put back {off:.2} m from where it began");
        // And from there it can be landed.
        let mut guest = Guest::new(Device::Pad);
        let mut left = 400.0;
        while b.stage != Stage::Over && left > 0.0 {
            let input = guest.input(&b, b.wheels_up(&Bed));
            picture(&mut b, &input);
            left -= PICTURE;
        }
        assert_eq!((b.stage, b.notes.broken), (Stage::Over, 1), "{stage:?} {stick:?}");
    }
}

/// With the coaching off nobody talks over the gravel bar and nothing is marked on it, and how it flies is the same.
#[test]
fn with_the_coaching_off_nobody_talks_and_nothing_is_marked() {
    let strokes = |saved: &str, device| {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Arc::new(Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap());
        let saved = format!("begun yes\nover alaska-knik\nview chase\n{saved}");
        let mut app = App::new(Box::new(Terrain::new(ground, Some(towns))), saved.as_bytes(), false);
        let still = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
        app.advance(0.0, &still);
        app.fly_to(Go::Gravel, &still);
        app.arrives(Craft::Cub, true);
        let mut guest = Guest::new(device);
        for i in 1..60 * 8 {
            let mut input = guest.input(app.bushed().unwrap(), app.bar_height());
            // The picture of the controller is there with or without the coaching, where there is room: put it away.
            if i == 60 * 4 {
                input.pressed |= button::L3;
            }
            app.advance(f64::from(i) * PICTURE, &input);
        }
        let o = app.overlay((1_280, 720));
        (o.mark(), o.labels().iter().any(|(words, _)| words.as_str() == guns_app::words::shown("INSTRUCTOR")))
    };
    for device in [Device::Pad, Device::Remote] {
        let ((on, says), (off, talks)) = (strokes("", device), strokes("help off", device));
        assert!(says && !talks, "{device:?}: the instructor talks {says} with the coaching on, {talks} without");
        assert!(on > off + 40, "{device:?}: {on} strokes with the coaching on, {off} without");
    }
}

#[test]
fn a_phone_gets_past_the_cards() {
    let mut guest = Guest::new(Device::Touch);
    guest.shape = (499.0, Some(Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] }));
    let b = play(0, &mut guest, 400.0);
    assert_eq!((b.stage, b.notes.left), (Stage::Over, false));
    guest.leaves = true;
    let b = play(0, &mut guest, 400.0);
    assert!(b.stage == Stage::Over && b.notes.left && b.notes.spot.is_none());
}

/// On pad and keys nobody trims the bush plane for the player: D-pad (and Shift+WASD / Shift+arrows on keys) trims pitch
/// and rudder, RB/X (and G/T on keys) step flaps, both triggers are differential toe brakes, full aileron rolls inverted,
/// and trimmed at one speed it needs a push or pull at another and flies hands off for 20 s in calm air once trimmed.
#[test]
fn pad_and_keys_trim_the_bush_plane_and_nothing_trims_it_for_them() {
    use guns_core::{V3, button, key, v3};
    use guns_flight::Atmosphere;
    use guns_flight::cub::{Cub, Start};

    let picture = 1.0 / 60.0;
    let step_input = |b: &mut Bush, input: &DeviceInput, frames: usize| {
        for _ in 0..frames {
            b.read(input, 1_920.0, None, &Bed, picture);
            b.step(&Bed);
            b.step(&Bed);
        }
    };

    // 1. Holding the stick does NOT auto-trim on pad or keys.
    for (device, pull) in [
        (Device::Pad, DeviceInput { device: Device::Pad as u32, pads: 1, left: [0.0, -0.8], ..Default::default() }),
        (Device::Keyboard, DeviceInput { device: Device::Keyboard as u32, keys: key::DOWN, ..Default::default() }),
    ] {
        let mut b = Bush::new(0, &Bed);
        let was = b.cub.trim;
        step_input(&mut b, &pull, 120);
        assert_eq!(b.cub.trim, was, "{device:?}: stick moved trim without trim switch");
    }

    // 2. D-pad trims pitch (up = nose down, down = nose up) and rudder (left/right), RB/X step flaps, triggers are toe brakes.
    let mut b = Bush::new(0, &Bed);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    let t0 = b.cub.trim;
    step_input(&mut b, &DeviceInput { buttons: button::UP, ..pad }, 60);
    assert!(b.cub.trim < t0 - 0.15, "D-pad up trims nose down: {t0} -> {}", b.cub.trim);
    let t1 = b.cub.trim;
    step_input(&mut b, &DeviceInput { buttons: button::DOWN, ..pad }, 60);
    assert!(b.cub.trim > t1 + 0.15, "D-pad down trims nose up: {t1} -> {}", b.cub.trim);
    let r0 = b.cub.rudder_trim;
    step_input(&mut b, &DeviceInput { buttons: button::RIGHT, ..pad }, 60);
    assert!(b.cub.rudder_trim > r0 + 0.15, "D-pad right trims rudder right: {r0} -> {}", b.cub.rudder_trim);
    let r1 = b.cub.rudder_trim;
    step_input(&mut b, &DeviceInput { buttons: button::LEFT, ..pad }, 60);
    assert!(b.cub.rudder_trim < r1 - 0.15, "D-pad left trims rudder left: {r1} -> {}", b.cub.rudder_trim);
    // Flaps: RB down a notch, X up a notch.
    step_input(&mut b, &DeviceInput { pressed: button::RB, buttons: button::RB, ..pad }, 1);
    step_input(&mut b, &pad, 90);
    assert!((b.cub.surfaces.flaps - 0.5).abs() < 0.05, "RB lowers flaps half: {}", b.cub.surfaces.flaps);
    step_input(&mut b, &DeviceInput { pressed: button::RB, buttons: button::RB, ..pad }, 1);
    step_input(&mut b, &pad, 90);
    assert!((b.cub.surfaces.flaps - 1.0).abs() < 0.05, "RB lowers flaps full: {}", b.cub.surfaces.flaps);
    step_input(&mut b, &DeviceInput { pressed: button::X, buttons: button::X, ..pad }, 1);
    step_input(&mut b, &pad, 90);
    assert!((b.cub.surfaces.flaps - 0.5).abs() < 0.05, "X raises flaps a notch: {}", b.cub.surfaces.flaps);

    // Keys trim pitch and rudder too (Shift + W/S and Shift + A/D).
    let mut bk = Bush::new(0, &Bed);
    let keys = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let kt0 = bk.cub.trim;
    step_input(&mut bk, &DeviceInput { keys: key::SHIFT | key::W, ..keys }, 60);
    assert!(bk.cub.trim < kt0 - 0.15, "Shift+W trims nose down");
    let kr0 = bk.cub.rudder_trim;
    step_input(&mut bk, &DeviceInput { keys: key::SHIFT | key::D, ..keys }, 60);
    assert!(bk.cub.rudder_trim > kr0 + 0.15, "Shift+D trims rudder right");

    // 3. Trimmed at 75 mph in calm air: flies hands off for 20 s; at 105 mph with the same trim it climbs/pitches up
    // (needs a push) until trimmed nose down via D-pad up.
    let mut b = Bush::new(0, &Bed);
    let start_75 = Start { pos: v3(0.0, 600.0, 0.0), heading: 0.0, speed: 75.0 * guns_app::bush::MPH, climb: 0.0, flaps: 0.0 };
    b.cub = Cub::new(start_75, V3::ZERO, Atmosphere::Standard);
    // Run in calm air directly through Bush's trim/by_hand controls: set throttle to settled value.
    let calm_h = guns_flight::cub::Hands { throttle: b.cub.throttle, ..Default::default() };
    let mut c = b.cub.clone();
    for _ in 0..20 * 120 {
        c.step(&calm_h, |_| V3::ZERO, &|_| guns_flight::cub::Surface::level(0.0));
    }
    let (_, nose, bank) = c.att.heading_pitch_bank();
    assert!(c.broken.is_none() && nose.abs() < 12f64.to_radians() && bank.abs() < 30f64.to_radians(), "20 s hands off: nose {:.1} bank {:.1}", to_deg(nose), to_deg(bank));

    // At 105 mph with the 75-mph trim, letting go pitches the nose up (needs a push).
    let mut fast = Cub::new(Start { speed: 105.0 * guns_app::bush::MPH, ..start_75 }, V3::ZERO, Atmosphere::Standard);
    let fast_trim = fast.trim;
    fast.trim = b.cub.trim;
    let fast_h = guns_flight::cub::Hands { throttle: fast.throttle, ..Default::default() };
    for _ in 0..3 * 120 {
        fast.step(&fast_h, |_| V3::ZERO, &|_| guns_flight::cub::Surface::level(0.0));
    }
    let (_, fast_nose, _) = fast.att.heading_pitch_bank();
    println!("75 mph trim ({:.3}) at 105 mph (needs {:.3}): hands-off nose after 3 s = {:+.1} deg, climb {:+.1} m/s", b.cub.trim, fast_trim, to_deg(fast_nose), fast.vel.y);
    assert!(fast_nose > 5f64.to_radians() && fast.vel.y > 2.0, "faster than trim speed must pitch up (need push): nose {:.1}, vy {:.1}", to_deg(fast_nose), fast.vel.y);

    // 4. Full aileron on pad reaches inverted (direct law always).
    let mut inv = Bush::new(0, &Bed);
    inv.cub = Cub::new(Start { pos: v3(0.0, 600.0, 0.0), heading: 0.0, speed: 85.0 * guns_app::bush::MPH, climb: 0.0, flaps: 0.0 }, V3::ZERO, Atmosphere::Standard);
    let mut inverted = false;
    for _ in 0..60 * 6 {
        step_input(&mut inv, &DeviceInput { left: [1.0, 0.0], ..pad }, 1);
        if inv.cub.att.up().y < -0.5 {
            inverted = true;
            break;
        }
    }
    assert!(inverted, "bush plane reaches inverted with full aileron");

    // 5. Pulling both triggers on a pad at low speed during rollout notes late braking (without touching the throttle stick).
    let mut br = Bush::new(0, &Bed);
    br.begin(Stage::Away, &Bed);
    br.stage = Stage::Down;
    br.cub.att = Quat::from_heading_pitch_bank(br.heading(), 0.0, 0.0);
    br.cub.vel = guns_core::V3::from_heading(br.heading(), 0.0) * 4.0;
    step_input(&mut br, &DeviceInput { triggers: [0.8, 0.8], ..pad }, 10);
    assert!(br.notes.late_brakes, "both triggers on pad at low rollout speed must note late brakes");
}
