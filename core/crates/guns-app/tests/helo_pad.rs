//! The helicopter on a controller, as the owner settled it: the pedals on the right stick across, the triggers free, one button
//! for the trim and the other for looking round. Flown by the instructor's hand through the controls a player has, and, for what
//! it is worth, by the pilot who is a quarter of a second late and never still.
//!
//! `cargo test -p guns-app --test helo_pad -- --nocapture` prints what was measured.

use guns_app::helo::{Job, SEA, Sortie};
use guns_app::helo_guest::Pilot;
use guns_app::helo_play::HeloPlay;
use guns_app::hands::Pad;
use guns_app::Plain;
use guns_core::math::{sin_cos, wrap_pi};
use guns_core::units::{FT, deg, to_deg};
use guns_core::{Device, DeviceInput, button};
use guns_flight::helo::Help;

const FRAME: f64 = 1.0 / 60.0;

/// Ten feet up over level ground, standing still, in rough air of so many knots and no steady wind.
fn hover(help: Help, knots: Option<f64>) -> HeloPlay {
    let mut play = HeloPlay::new(Sortie { from: (SEA.x, SEA.z), height: 10.0 * FT, speed: 0.0, job: Job::None, calm: true, ..Sortie::home() }, help, &Plain);
    play.flight.in_rough_air(knots);
    play
}

fn picture(play: &mut HeloPlay, input: &DeviceInput) {
    play.read(input, FRAME);
    (0..2).for_each(|_| play.step(&Plain));
}

fn pad() -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() }
}

fn heading(play: &HeloPlay) -> f64 {
    play.flight.helo.att.heading_pitch_bank().0
}

/// Where the right stick is, pushed all the way, with the thumb `off` degrees from straight up: round toward the right for a
/// positive angle, so that ninety is the right pedal and minus ninety the left.
fn thumb(off: f64) -> [f32; 2] {
    let (s, c) = sin_cos(deg(off));
    [s as f32, c as f32]
}

/// Twenty seconds of hover over where it is, so that the hand has it still.
fn settle(play: &mut HeloPlay, pilot: &mut Pilot) {
    pilot.over(play.flight.helo.pos, heading(play));
    for _ in 0..60 * 20 {
        let input = pilot.input(play, &Plain);
        picture(play, &input);
    }
}

/// The hover over a place at ten feet in rough air. Returns the worst and the root mean square of the metres off the place and of
/// the feet off ten, from fifteen seconds in, and whether it was down.
fn held(pilot: &mut Pilot, help: Help, knots: f64) -> ([f64; 2], [f64; 2], bool) {
    let mut play = hover(help, Some(knots));
    let place = play.flight.helo.pos;
    pilot.over(place, heading(&play));
    let (mut worst, mut root, mut n) = ([0.0f64; 2], [0.0f64; 2], 0.0f64);
    for i in 0..60 * 75 {
        let input = pilot.input(&play, &Plain);
        picture(&mut play, &input);
        if play.flight.crashed.is_some() {
            return (worst, root, true);
        }
        if i > 60 * 15 {
            let h = &play.flight.helo;
            let off = [(h.pos - place).flat().length(), (h.pos.y - place.y) / FT];
            for k in 0..2 {
                worst[k] = worst[k].max(off[k].abs());
                root[k] += off[k] * off[k];
            }
            n += 1.0;
        }
    }
    (worst, root.map(|v| (v / n).sqrt()), false)
}

/// A hover at ten feet in twelve knots of rough air, by the table of checks: with the stabilisation on, within a metre on a
/// controller, by the instructor's hand and by the pilot who is a quarter of a second late and never still, and within a metre on
/// keys; bare on a controller, the same pilot is a few metres off and no further.
#[test]
fn a_hover_at_ten_feet_in_rough_air_is_held() {
    let check = |device: Device, help: Help, late: bool, most: f64| {
        let mut pilot = if late { Pilot::new(device) } else { Pilot::seeing(device) };
        let (worst, root, down) = held(&mut pilot, help, 12.0);
        println!(
            "{device:?}, {help:?}, {}, 12 kt of rough air at ten feet: at the worst {:.2} m off the place and {:.1} ft off ten; either way {:.2} m and {:.1} ft{}",
            if late { "a pilot a quarter of a second late" } else { "the instructor's hand" },
            worst[0],
            worst[1],
            root[0],
            root[1],
            if down { ", and it was down" } else { "" }
        );
        assert!(!down && worst[0] < most, "{device:?} {help:?} late {late}: {} m, down {down}", worst[0]);
    };
    check(Device::Pad, Help::Steady, false, 1.0);
    check(Device::Pad, Help::Steady, true, 1.0);
    check(Device::Keyboard, Help::Steady, false, 1.0);
    check(Device::Keyboard, Help::Steady, true, 1.0);
    check(Device::Pad, Help::None, false, 1.0);
    // Bare and late: the aircraft's own swinging is left to the pilot. On keys the stabilisation stays on, so there is no bare.
    check(Device::Pad, Help::None, true, 6.0);
}

/// What the thumbs have had to do: the most and the average of each, in `seconds` of flight, with a tap of the trim at the end
/// if `tap`.
fn thumbs(play: &mut HeloPlay, pilot: &mut Pilot, seconds: usize, tap: bool) -> ([f64; 3], [f64; 3], f64, f64, f64) {
    let (place, nose) = (play.flight.helo.pos, heading(play));
    let (mut most, mut mean, mut far, mut high, mut turned) = ([0.0f64; 3], [0.0f64; 3], 0.0f64, 0.0f64, 0.0f64);
    for i in 0..60 * seconds {
        let tap = tap && (1..4).contains(&i);
        let input = DeviceInput { buttons: if tap { button::LB } else { 0 }, pressed: if tap { button::LB } else { 0 }, ..pilot.input(play, &Plain) };
        let wants = pilot.wanted();
        picture(play, &input);
        assert!(play.flight.crashed.is_none(), "{:?}", play.flight.helo.broken);
        for ((m, s), v) in most.iter_mut().zip(mean.iter_mut()).zip([wants.pitch, wants.roll, wants.yaw]) {
            (*m, *s) = (m.max(v.abs()), *s + v);
        }
        let h = &play.flight.helo;
        far = far.max((h.pos - place).flat().length());
        high = high.max((h.pos.y - place.y).abs());
        turned = turned.max(to_deg(wrap_pi(heading(play) - nose).abs()));
        if tap && i < 4 {
            // The tap itself, with the thumbs still where they were, is not counted.
            (most, mean, far, high, turned) = ([0.0; 3], [0.0; 3], 0.0, 0.0, 0.0);
        }
    }
    (most, mean, far, high, turned)
}

/// A tap of the trim: the same hover is held with both thumbs near the middle, where before it took most of the pedal. The
/// trim takes where the pedal was, nothing jumps, and the hand holds the place as before.
#[test]
fn a_tap_of_the_trim_lets_a_hover_be_flown_with_both_thumbs_near_the_middle() {
    let mut play = hover(Help::Steady, None);
    let mut pilot = Pilot::seeing(Device::Pad);
    settle(&mut play, &mut pilot);
    let (before, mean, ..) = thumbs(&mut play, &mut pilot, 10, false);
    println!("before the trim: the thumbs on average {:.2} fore and aft, {:.2} across and {:.2} of the pedal; at the most {before:?}", mean[0] / 600.0, mean[1] / 600.0, mean[2] / 600.0);
    assert!(mean[2] / 600.0 < -0.4, "most of the left pedal to hover: {}", mean[2] / 600.0);
    let mark = play.flight.trim();
    let (most, mean, far, high, turned) = thumbs(&mut play, &mut pilot, 30, true);
    let now = play.flight.trim();
    println!(
        "the trim is now {:.2} fore and aft, {:.2} across and {:.2} of pedal, from {mark:?}; after it: on average {:.2}, {:.2} and {:.2}, at the most {most:?}; {:.1} m from the place at the most, {:.1} ft off ten, the nose {:.1} degrees off",
        now[0],
        now[1],
        now[2],
        mean[0] / 1800.0,
        mean[1] / 1800.0,
        mean[2] / 1800.0,
        far,
        high / FT,
        turned
    );
    assert!((now[2] - mark[2] + 0.65).abs() < 0.1 && now != mark, "{mark:?} -> {now:?}");
    // Both thumbs near the middle from then on, and the hover as well held as before.
    assert!(most[2] < 0.25 && mean[2] / 1797.0 > -0.1 && far < 1.5 && high < 1.0 && turned < 4.0, "{most:?} {far} {high} {turned}");
}

/// What a thumb that is ten degrees off straight gives the other way: the nose turned by a pull on the collective, and the lever
/// moved while the pedals are used. The cyclic and the pedals, or the lever, are the hand's; one way of the right stick is the
/// thumb's, all the way out.
#[test]
fn a_thumb_ten_degrees_off_straight_gives_little_the_other_way() {
    // A clean pull on the collective, a tenth more lever: the stick all the way up for a third of a second, with the pedal where
    // the hover had it. How far the nose swings in the four seconds after, with the thumb straight and with it ten degrees off
    // either way.
    let mut pull = Vec::new();
    for off in [0.0, 10.0, -10.0] {
        let mut play = hover(Help::Steady, None);
        let mut pilot = Pilot::seeing(Device::Pad);
        settle(&mut play, &mut pilot);
        let frozen = pilot.wanted().yaw;
        let (nose, high) = (heading(&play), play.flight.helo.pos.y);
        let mut turned = 0.0f64;
        for i in 0..60 * 4 {
            let mut input = pilot.input(&play, &Plain);
            let push = if i < 20 { thumb(off) } else { [0.0, 0.0] };
            input.right = [Pad::pedals(frozen) + push[0], push[1]];
            let wants = pilot.wanted();
            let right = input.right;
            picture(&mut play, &DeviceInput { left: Pad::cyclic(wants.pitch, wants.roll), right, ..pad() });
            turned = turned.max(to_deg(wrap_pi(heading(&play) - nose).abs()));
        }
        assert!(play.flight.crashed.is_none(), "{off}");
        pull.push(turned);
        println!("a tenth more collective in a third of a second, nobody on the pedals, the thumb {off:.0} degrees off straight: the nose {turned:.0} degrees off at the most in four seconds, and {:.1} ft climbed", (play.flight.helo.pos.y - high) / FT);
    }
    let given = 0.5 * ((pull[1] - pull[0]).abs() + (pull[2] - pull[0]).abs());
    println!("so of that a thumb ten degrees off straight gives {given:.1} degrees");
    assert!(given < 6.0, "{pull:?}");
    // What the thumb gives the other way, read straight from the stick.
    let mut reader = Pad::default();
    let mut along = |at: [f32; 2]| reader.helo(&DeviceInput { right: at, ..pad() }, FRAME);
    println!("the stick all the way up, ten degrees off: {:.1} % of pedal; four fifths of the way up: {:.1} %; all the way across, ten degrees off: {:.1} % of lever", 100.0 * along(thumb(10.0)).yaw, 100.0 * along([0.8 * thumb(10.0)[0], 0.8 * thumb(10.0)[1]]).yaw, 100.0 * along(thumb(80.0)).lever);
    assert!(along(thumb(10.0)).yaw < 0.04 && along(thumb(100.0)).lever < -0.02);
    assert!(along([0.8 * thumb(10.0)[0], 0.8 * thumb(10.0)[1]]).yaw == 0.0 && along([0.8 * thumb(80.0)[0], 0.8 * thumb(80.0)[1]]).lever == 0.0);
    // So only the pedals, hard over, move the lever: what that costs is measured below.
}

/// The right stick pushed `across` for the pedals (right positive), with the thumb `off` degrees from straight, round toward
/// less collective: so a pull meant as straight across moves the lever a little the other way.
fn pushed(across: f64, off: f64) -> [f32; 2] {
    let (s, c) = sin_cos(deg(off));
    [(across * c) as f32, (-across.abs() * s) as f32]
}

/// Only the pedals are used: from a trimmed hover, the right stick is pushed `across` (0..1) for `held` seconds with the thumb
/// `off` degrees from straight toward less collective (`0.0` is straight across), then released to the middle for the rest of
/// ten seconds. The cyclic stays where the hover had it and nobody touches the lever. Returns the lever fallen, the height lost
/// at three seconds and at ten seconds, metres, and the nose turned, degrees.
fn only_pedals(across: f64, held: f64, off: f64) -> (f64, f64, f64, f64) {
    let mut play = hover(Help::Steady, None);
    let mut pilot = Pilot::seeing(Device::Pad);
    settle(&mut play, &mut pilot);
    // Tap trim so that letting go holds the hover cyclic and hover pedal.
    for i in 0..4 {
        let tap = i == 1 || i == 2;
        let input = DeviceInput { buttons: if tap { button::LB } else { 0 }, pressed: if tap { button::LB } else { 0 }, ..pilot.input(&play, &Plain) };
        picture(&mut play, &input);
    }
    // Wait a moment with sticks centred so waiting-for-centre clears.
    for _ in 0..10 {
        picture(&mut play, &pad());
    }
    let (place, nose, collective) = (play.flight.helo.pos, heading(&play), play.hands.shown_lever());
    let mut lost = [0.0f64; 2];
    let mut turned = 0.0f64;
    for i in 0..60 * 10 {
        let right = if (i as f64) < held * 60.0 { pushed(across, off) } else { [0.0, 0.0] };
        picture(&mut play, &DeviceInput { right, ..pad() });
        assert!(play.flight.crashed.is_none(), "{across} {held} {off}: {:?}", play.flight.helo.broken);
        let h = &play.flight.helo;
        turned = turned.max(to_deg(wrap_pi(heading(&play) - nose).abs()));
        if i == 60 * 3 - 1 {
            lost[0] = place.y - h.pos.y;
        }
        if i == 60 * 10 - 1 {
            lost[1] = place.y - h.pos.y;
        }
    }
    (collective - play.hands.shown_lever(), lost[0], lost[1], turned)
}

/// What a thumb off straight costs when only the pedals are used: the lever is left alone and still falls if the thumb clears
/// the dead band, and with nobody on it the aircraft goes down with it. Measured up to ten degrees off straight.
#[test]
fn height_lost_when_only_the_pedals_are_used() {
    // At four fifths across, even ten degrees off stays inside the dead band: zero lever drop.
    let mid_straight = only_pedals(0.8, 2.0, 0.0);
    let mid_ten = only_pedals(0.8, 2.0, 10.0);
    println!(
        "pedals 80% for 2 s, thumb 10 deg off straight: lever fell {:.2} %, height lost {:.2} m at 3 s (extra {:.2} m) and {:.2} m at 10 s (extra {:.2} m); nose {:.0} deg",
        100.0 * mid_ten.0,
        mid_ten.1,
        mid_ten.1 - mid_straight.1,
        mid_ten.2,
        mid_ten.2 - mid_straight.2,
        mid_ten.3
    );
    assert_eq!(mid_ten.0, 0.0);
    for held in [1.0, 2.0, 4.0] {
        let straight = only_pedals(1.0, held, 0.0);
        for off in [5.0, 8.0, 10.0] {
            let crooked = only_pedals(1.0, held, off);
            let extra_3 = crooked.1 - straight.1;
            let extra_10 = crooked.2 - straight.2;
            println!(
                "pedals hard over for {held:.0} s, thumb {off:.0} deg off straight: lever fell {:.2} % (straight {:.2} %), height lost {:.2} m at 3 s (extra {:.2} m) and {:.2} m at 10 s (extra {:.2} m); nose {:.0} deg",
                100.0 * crooked.0,
                100.0 * straight.0,
                crooked.1,
                extra_3,
                crooked.2,
                extra_10,
                crooked.3
            );
            assert!(straight.0.abs() < 1e-12, "straight across moved the lever: {}", straight.0);
            if off <= 8.0 {
                // sin(8 deg) = 0.139 < DEAD (0.14): inside the dead band, zero lever movement.
                assert!(crooked.0.abs() < 1e-12 && extra_10.abs() < 0.05, "{held} {off}: {crooked:?} vs {straight:?}");
            } else {
                // At 10 deg, sin(10 deg) = 0.174 barely crosses the 0.14 dead band.
                assert!(crooked.0 > 0.005 * held && crooked.0 < 0.012 * held, "{held}: the lever fell {}", crooked.0);
            }
        }
    }
}

/// Raising the collective by a tenth with nobody on the pedals swings the nose, both damped and bare: nothing cancels it for the
/// player. Damping slows the swing without stopping it.
#[test]
fn raising_the_collective_by_a_tenth_swings_the_nose_damped_or_not() {
    let mut swung = [0.0; 2];
    for (k, help) in [Help::None, Help::Steady].into_iter().enumerate() {
        let mut play = hover(help, None);
        let mut pilot = Pilot::seeing(Device::Pad);
        settle(&mut play, &mut pilot);
        // Trim the hover so that centred sticks hold the hover cyclic and pedal.
        for i in 0..4 {
            let tap = i == 1 || i == 2;
            let input = DeviceInput { buttons: if tap { button::LB } else { 0 }, pressed: if tap { button::LB } else { 0 }, ..pilot.input(&play, &Plain) };
            picture(&mut play, &input);
        }
        for _ in 0..10 {
            picture(&mut play, &pad());
        }
        let (nose, before) = (heading(&play), play.hands.shown_lever());
        // A clean pull on the collective: right stick straight up for a third of a second (~0.10 collective), nobody on pedals.
        let mut most = 0.0f64;
        for i in 0..60 * 4 {
            let right = if i < 20 { [0.0, 1.0] } else { [0.0, 0.0] };
            picture(&mut play, &DeviceInput { right, ..pad() });
            most = most.max(to_deg(wrap_pi(heading(&play) - nose).abs()));
        }
        let raised = play.hands.shown_lever() - before;
        println!("{help:?}: collective +{:.1} %, nobody on pedals -> nose swung {most:.1} deg in 4 s", 100.0 * raised);
        assert!((raised - 0.10).abs() < 0.01, "{help:?}: raised {raised}");
        swung[k] = most;
    }
    assert!(swung[0] > 20.0 && swung[1] > 5.0 && swung[0] > 1.8 * swung[1], "bare vs damped: {swung:?}");
}

/// Taking off, as the owner does: both sticks forward together. On keys the same pilot is printed, and has not been made to
/// fly from the trim it takes off to.
#[test]
fn the_pilot_takes_off_with_both_sticks_forward() {
    for device in [Device::Pad, Device::Keyboard] {
        let mut play = HeloPlay::new(Sortie { from: (SEA.x, SEA.z), calm: true, ..Sortie::home() }, Help::Steady, &Plain);
        let mut pilot = Pilot::seeing(device);
        let place = play.flight.helo.pos;
        pilot.over(place, heading(&play));
        let (mut lift, mut forward, mut quickest) = (f64::MAX, 0.0f64, 0.0f64);
        for i in 0..60 * 60 {
            let input = pilot.input(&play, &Plain);
            if i == 3 && device == Device::Pad {
                let sticks = (input.left, input.right);
                println!("{device:?}: taking off, the left stick {:?} and the right {:?}", sticks.0, sticks.1);
                assert!(sticks.0[1] > 0.2 && sticks.0[0].abs() < 0.02 && sticks.1[1] > 0.5, "{sticks:?}");
            }
            picture(&mut play, &input);
            assert!(device != Device::Pad || play.flight.crashed.is_none(), "{device:?}: {:?} after {:.1} s", play.flight.helo.broken, i as f64 * FRAME);
            let h = &play.flight.helo;
            if !h.on_ground() {
                lift = lift.min(i as f64 * FRAME);
            }
            forward = forward.max(h.vel.flat().length());
            quickest = quickest.max(h.vel.y);
        }
        let h = &play.flight.helo;
        println!(
            "{device:?}: off the ground after {lift:.1} s, {forward:.1} m/s at the most and climbing at {quickest:.1} m/s at the most; after a minute {:.1} ft up, {:.1} m from where it took off, going {:.1} m/s",
            h.height / FT,
            (h.pos - place).flat().length(),
            h.vel.flat().length()
        );
        if device == Device::Pad {
            assert!(lift < 10.0 && forward > 1.0 && h.height > 6.0 * FT && h.vel.flat().length() < 1.5, "{device:?}");
        }
    }
}

/// Looking round with the right bumper: the collective stays where it is, and let go with the stick off its middle nothing moves
/// until it is back.
#[test]
fn the_right_bumper_has_the_right_stick_looking_round_and_nothing_else() {
    let mut play = hover(Help::Steady, None);
    // One picture, for the hands to take the lever from the aircraft.
    picture(&mut play, &pad());
    let lever = play.hands.shown_lever();
    let mark = play.flight.trim();
    for _ in 0..60 * 2 {
        picture(&mut play, &DeviceInput { buttons: button::RB, right: [0.0, 1.0], ..pad() });
    }
    let look = play.hands.look.up;
    println!("two seconds of looking up: {:.0} degrees, the collective {}", to_deg(look), play.hands.shown_lever());
    assert!(look > deg(60.0) && play.hands.shown_lever() == lever && play.flight.trim() == mark, "{look}");
    // Let go with the stick still all the way up: the collective does not move, and the look springs back.
    for _ in 0..30 {
        picture(&mut play, &DeviceInput { right: [0.0, 1.0], ..pad() });
    }
    assert!(play.hands.shown_lever() == lever, "the collective moved: {}", play.hands.shown_lever());
    assert!(play.hands.look.up == 0.0, "{:?}", play.hands.look);
    // Back in the middle, and then the stick is the lever again.
    picture(&mut play, &pad());
    for _ in 0..30 {
        picture(&mut play, &DeviceInput { right: [0.0, 1.0], ..pad() });
    }
    assert!(play.hands.shown_lever() > lever, "{}", play.hands.shown_lever());
}

/// The triggers are not the pedals: the left one holds the wheel brakes, and neither works the tail rotor.
#[test]
fn the_triggers_are_not_the_pedals() {
    let mut reader = Pad::default();
    let on = DeviceInput { triggers: [1.0, 1.0], ..pad() };
    let held = (0..40).fold(Pad::default().helo(&on, FRAME), |_, _| reader.helo(&on, FRAME));
    println!("both triggers: the pedals {}, the brakes {}", held.yaw, held.brakes);
    assert!(held.yaw == 0.0 && held.pedals == 0.0 && held.brakes > 0.99);
    let right = DeviceInput { triggers: [0.0, 1.0], ..pad() };
    let held = (0..40).fold(Pad::default().helo(&right, FRAME), |_, _| reader.helo(&right, FRAME));
    assert!(held.yaw == 0.0 && held.brakes == 0.0, "the right trigger is free: {held:?}");
}

/// Moving deck, no broken legs in ten landings, stabilised, with the pilot who is a quarter of a second late and never still.
#[test]
fn moving_deck_no_broken_legs_in_ten_stabilised() {
    use guns_flight::helo::jobs::Stage;
    let mut landed = 0u32;
    let mut worst_sink = 0.0f64;
    for i in 0..10 {
        let mut sortie = Sortie::deck(0.5 + 0.05 * f64::from(i));
        // Vary the approach offset slightly so each landing meets a different phase of the swell.
        sortie.from.0 -= 20.0 * f64::from(i);
        let mut play = HeloPlay::new(sortie, Help::Steady, &Plain);
        let mut pilot = Pilot::new(Device::Pad);
        let mut done = false;
        for _ in 0..60 * 180 {
            let input = pilot.input(&play, &Plain);
            picture(&mut play, &input);
            assert!(play.flight.crashed.is_none(), "deck run {i} crashed: {:?} after {:.1} s", play.flight.helo.broken, play.flight.time());
            if play.flight.stage() == Stage::Done {
                done = true;
                let sink = play.flight.landing.unwrap().hardest.sink;
                worst_sink = worst_sink.max(sink);
                println!("deck run {i} (sea {:.2}): landed in {:.0} s, sink {:.2} m/s, miss {:.1} m", sortie.ship.unwrap().sea, play.flight.time(), sink, play.flight.landing.unwrap().miss);
                break;
            }
        }
        assert!(done, "deck run {i} did not finish: pos {:?}, stage {:?}", play.flight.helo.pos, play.flight.stage());
        landed += 1;
    }
    println!("moving deck: {landed}/10 landed with no broken legs, worst sink {worst_sink:.2} m/s");
    assert_eq!(landed, 10);
}
