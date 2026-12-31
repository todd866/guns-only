//! The pilot's own law, with the aircraft's stabilisation and its trim: what the sticks ask for is what the blades get, and
//! what the stabilisation adds is a tenth of a control and no more. And an instructor's hand on the rest of the controls.
//!
//! `cargo test -p guns-flight --test helo -- --nocapture law` prints what was measured.

use crate::*;
use guns_core::math::{sin, wrap_pi};

use guns_core::units::{FT, KT, deg, to_deg};

/// Steady at a speed on the one-thumb law, then the sticks left as they are: where they are is what it takes.
fn trimmed(pounds: f64, height: f64, knots: f64) -> (Helo, Sticks) {
    let mut helo = Helo::new(start(pounds, height + STANDS, knots), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let ask = Ask { cruise: (knots > 0.0).then_some(knots * KT), ..Default::default() };
    for _ in 0..ticks(90.0) {
        helo.fuel = FUEL;
        let s = hands.sticks(&ask, &helo, &plain);
        helo.step(&s, |_| V3::ZERO, &plain, None);
    }
    let servos = helo.servos;
    (helo, servos)
}

/// An upset, then the sticks left exactly where they are. Returns, every tick, how far the attitude is from where it was
/// trimmed, degrees, and how far it has been carried, metres; and when it was first fifteen metres away.
fn left(help: Help, helo: &mut Helo, held: Sticks, upset: V3, wind: &dyn Fn(V3, f64) -> V3, seconds: f64) -> Left {
    let (_, pitch, bank) = helo.att.heading_pitch_bank();
    let from = helo.pos;
    helo.vel += upset;
    let mut hands = Hands::default();
    let ask = Ask { help, lever: held.collective, pitch: held.pitch, roll: held.roll, yaw: held.yaw, ..Default::default() };
    let mut trace = Vec::new();
    for i in 0..ticks(seconds) {
        let t = i as f64 * DT;
        let s = hands.sticks(&ask, helo, &plain);
        helo.step(&s, |p| wind(p, t), &plain, None);
        let (_, p, b) = helo.att.heading_pitch_bank();
        trace.push((to_deg(wrap_pi(p - pitch)), to_deg(wrap_pi(b - bank)), (helo.pos - from).flat().length()));
        if helo.broken.is_some() {
            break;
        }
    }
    let past = |metres: f64| trace.iter().position(|t| t.2 > metres).map(|i| i as f64 * DT);
    let (lost, thirty) = (past(15.0), past(30.0));
    (trace, lost, thirty)
}

/// The first two ways the attitude swings: the most of one sign in half a second either way.
fn swings(trace: &[(f64, f64, f64)], across: bool) -> Option<[(f64, f64); 2]> {
    let at = |i: usize| if across { trace[i].1 } else { trace[i].0 };
    let mut found = Vec::new();
    let mut i = 30;
    while i + 30 < trace.len() && found.len() < 2 {
        let here = at(i);
        let around = (i - 30..=i + 30).map(at).fold(0.0f64, |most, v| if most.abs() >= v.abs() { most } else { v });
        if here.abs() >= 0.5 && here == around {
            found.push((i as f64 * DT, here));
            i += 30;
        }
        i += 1;
    }
    found.try_into().ok()
}

/// What comes out of the hands without the stabilisation's share: the pilot's own controls.
fn pilot(added: [f64; 3], s: &Sticks) -> Sticks {
    Sticks { pitch: s.pitch - added[0], roll: s.roll - added[1], yaw: s.yaw - added[2], ..*s }
}

/// How its attitude swung and how far it was carried, every tick, and when it was first fifteen and thirty metres away.
type Left = (Vec<(f64, f64, f64)>, Option<f64>, Option<f64>);

/// Seconds to double, and the period, from one swing to the next.
fn doubled(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    ((b.0 - a.0) * core::f64::consts::LN_2 / guns_core::math::ln(b.1.abs() / a.1.abs()), 2.0 * (b.0 - a.0))
}

#[test]
fn what_the_sticks_take_to_hover_and_to_go_fast() {
    let (hover, h) = trimmed(16_638.0, 10.0, 0.0);
    let (fast, f) = trimmed(16_638.0, 500.0, 140.0);
    println!("at the hover: {:.0} % left pedal, the cyclic {:.2} forward and {:.2} left, the lever {:.2}", -100.0 * h.yaw, -h.pitch, -h.roll, h.collective);
    println!("at 140 kt: {:.0} % left pedal, the cyclic {:.0} % forward, the lever {:.2}", -100.0 * f.yaw, -100.0 * f.pitch, f.collective);
    assert!(hover.vel.flat().length() < 0.5 && hover.vel.y.abs() < 0.1 && (fast.vel.flat().length() / KT - 140.0).abs() < 4.0, "{:?} {:?}", hover.vel, fast.vel);
    assert!(0.60 < -h.yaw && -h.yaw < 0.76 && 0.04 < -f.yaw && -f.yaw < 0.13, "pedals {:.2} {:.2}", h.yaw, f.yaw);
    assert!(0.40 < -f.pitch && -f.pitch < 0.52, "cyclic {:.2} at 140 kt", f.pitch);
}

#[test]
fn a_trim_press_never_moves_the_blades() {
    for help in [Help::None, Help::Steady] {
        let (mut helo, held) = trimmed(16_638.0, 40.0, 0.0);
        let mut hands = Hands::default();
        // The thumb holds it off the middle: forward and left, with half the left pedal in.
        let push = Sticks { collective: held.collective, pitch: -0.30, roll: -0.20, yaw: -0.50, brakes: 0.0 };
        let ask = |held: Sticks, trim: bool| Ask { help, lever: held.collective, pitch: held.pitch, roll: held.roll, yaw: held.yaw, trim, ..Default::default() };
        for _ in 0..ticks(6.0) {
            let s = hands.sticks(&ask(push, false), &helo, &plain);
            helo.step(&s, |_| V3::ZERO, &plain, None);
        }
        // What comes out without the stabilisation's share: the pilot's own controls, from their middle.
        let mut was = hands.sticks(&ask(push, false), &helo, &plain);
        was = pilot(hands.added, &was);
        // The press, and the thumb still out.
        let mut moved = 0.0f64;
        for _ in 0..ticks(0.5) {
            let s = hands.sticks(&ask(push, true), &helo, &plain);
            let mine = pilot(hands.added, &s);
            moved = moved.max((mine.pitch - was.pitch).abs().max((mine.roll - was.roll).abs()).max((mine.yaw - was.yaw).abs()));
            helo.step(&s, |_| V3::ZERO, &plain, None);
        }
        assert!(moved < 1e-12, "{help:?}: the controls moved {moved}");
        // The thumb comes back over a second, and nothing moves while it does.
        let mark = hands.mark;
        let (mut jumps, mut out) = (0.0f64, was);
        let mut was = push;
        for i in 0..ticks(1.5) {
            // As a pad reports it: inside the stick's dead zone it is exactly in the middle.
            let back = (1.0 - i as f64 / ticks(1.0) as f64).max(0.0);
            let back = if back < 0.14 { 0.0 } else { (back - 0.14) / 0.86 };
            let held = Sticks { pitch: push.pitch * back, roll: push.roll * back, yaw: push.yaw * back, ..push };
            let mut s = hands.sticks(&ask(held, false), &helo, &plain);
            s = pilot(hands.added, &s);
            // No more than the thumb itself moved.
            for (now, was, thumb, was_thumb) in [(s.pitch, out.pitch, held.pitch, was.pitch), (s.roll, out.roll, held.roll, was.roll), (s.yaw, out.yaw, held.yaw, was.yaw)] {
                // Before it is nearly back nothing moves; after that it moves no more than the thumb did.
                jumps = jumps.max((now - was).abs() - (thumb - was_thumb).abs() - 1e-12);
            }
            (was, out) = (held, s);
            helo.step(&s, |_| V3::ZERO, &plain, None);
        }
        assert!(jumps == 0.0, "{help:?}: {jumps}");
        // Where they were, to within what is nearly the middle.
        assert!((mark[0] - push.pitch).abs() < 1e-12 && (mark[1] - push.roll).abs() < 1e-12 && (mark[2] - push.yaw).abs() < 1e-12, "{mark:?}");
        let rest = hands.mark;
        assert!((rest[0] - push.pitch).abs() <= BACK && (rest[1] - push.roll).abs() <= BACK && (rest[2] - push.yaw).abs() <= BACK, "{rest:?}");
        // Let go, and there they stay.
        let s = hands.sticks(&ask(Sticks { pitch: 0.0, roll: 0.0, yaw: 0.0, ..push }, false), &helo, &plain);
        let s = pilot(hands.added, &s);
        assert!((s.pitch - out.pitch).abs() < 1e-12 && (s.roll - out.roll).abs() < 1e-12 && (s.yaw - out.yaw).abs() < 1e-12);
        // A press with the thumb in the middle moves nothing either.
        let s = hands.sticks(&ask(Sticks { pitch: 0.0, roll: 0.0, yaw: 0.0, ..push }, true), &helo, &plain);
        let s = pilot(hands.added, &s);
        assert!((s.pitch - out.pitch).abs() < 1e-12 && (s.yaw - out.yaw).abs() < 1e-12);
    }
}

/// The trim held does what a tap does, both ways round: put down with the thumbs away from the sticks and let go with them out,
/// and put down with them out and let go in the middle.
#[test]
fn the_trim_held_does_what_a_tap_does() {
    for help in [Help::None, Help::Steady] {
        let (mut helo, held) = trimmed(16_638.0, 40.0, 0.0);
        let mut hands = Hands::default();
        let ask = |pitch: f64, roll: f64, yaw: f64, trim: bool| Ask { help, lever: held.collective, pitch, roll, yaw, trim, ..Default::default() };
        let step = |helo: &mut Helo, hands: &mut Hands, pitch: f64, roll: f64, yaw: f64, trim: bool| {
            let s = hands.sticks(&ask(pitch, roll, yaw, trim), helo, &plain);
            helo.step(&s, |_| V3::ZERO, &plain, None);
            pilot(hands.added, &s)
        };
        for _ in 0..ticks(2.0) {
            step(&mut helo, &mut hands, 0.0, 0.0, 0.0, false);
        }
        let was = step(&mut helo, &mut hands, 0.0, 0.0, 0.0, false);
        // Down goes the button with both thumbs in the middle: nothing moves.
        let s = step(&mut helo, &mut hands, 0.0, 0.0, 0.0, true);
        assert!((s.pitch - was.pitch).abs() < 1e-12 && (s.yaw - was.yaw).abs() < 1e-12, "{help:?}");
        // While it is down the sticks are live: forward and left, with the left pedal in.
        let mut thumb = was;
        for i in 0..ticks(1.0) {
            let out = (i as f64 / ticks(0.5) as f64).min(1.0);
            thumb = Sticks { pitch: -0.30 * out, roll: -0.10 * out, yaw: -0.50 * out, ..was };
            let s = step(&mut helo, &mut hands, thumb.pitch, thumb.roll, thumb.yaw, true);
            // Where the thumb put them, from the middle they had.
            assert!((s.pitch - thumb.pitch).abs() < 1e-12 && (s.roll - thumb.roll).abs() < 1e-12 && (s.yaw - thumb.yaw).abs() < 1e-12, "{help:?}");
        }
        let now = step(&mut helo, &mut hands, thumb.pitch, thumb.roll, thumb.yaw, true);
        assert!((now.pitch + 0.30).abs() < 1e-12 && (now.roll + 0.10).abs() < 1e-12 && (now.yaw + 0.50).abs() < 1e-12, "{help:?}: {now:?}");
        // Let go with the sticks still out, and nothing moves: not then, and not as the thumbs come back.
        let mut moved = 0.0f64;
        for i in 0..ticks(1.5) {
            // The thumbs come back evenly.
            let back = (1.0 - i as f64 / ticks(1.0) as f64).max(0.0);
            let s = step(&mut helo, &mut hands, -0.30 * back, -0.10 * back, -0.50 * back, false);
            moved = moved.max((s.pitch - now.pitch).abs().max((s.roll - now.roll).abs()).max((s.yaw - now.yaw).abs()));
        }
        assert!(moved <= BACK + 1e-12 && helo.broken.is_none(), "{help:?}: {moved}");
        // Where the sticks were when it was let go is the middle, to within the last of the thumb's way back, and letting go
        // changes nothing more.
        let mark = hands.mark;
        assert!((mark[0] + 0.30).abs() <= BACK && (mark[1] + 0.10).abs() <= BACK && (mark[2] + 0.50).abs() <= BACK, "{mark:?}");
        let s = step(&mut helo, &mut hands, 0.0, 0.0, 0.0, false);
        assert!((s.pitch - now.pitch).abs() <= BACK && (s.yaw - now.yaw).abs() <= BACK, "{help:?}: let go, and they moved");
        // From there a stick is followed as before: a tenth of pedal is a tenth of pedal.
        let s = step(&mut helo, &mut hands, 0.0, 0.0, 0.10, false);
        assert!((s.yaw - mark[2] - 0.10).abs() < 1e-12, "{help:?}");
        // The other way round: down with the left pedal out, held while the thumb comes back, and up in the middle. Nothing pulls
        // the pedal back to where the middle was.
        let was = step(&mut helo, &mut hands, 0.0, 0.0, -0.40, false);
        let s = step(&mut helo, &mut hands, 0.0, 0.0, -0.40, true);
        assert!((s.yaw - was.yaw).abs() < 1e-12, "{help:?}");
        let mut moved = 0.0f64;
        for i in 0..ticks(1.5) {
            let back = (1.0 - i as f64 / ticks(1.0) as f64).max(0.0);
            let held = i < ticks(1.0) + 15;
            let s = step(&mut helo, &mut hands, 0.0, 0.0, -0.40 * back, held);
            moved = moved.max((s.yaw - was.yaw).abs());
        }
        assert!(moved <= BACK + 1e-12, "{help:?}: {moved}");
        assert!((hands.mark[2] - mark[2] + 0.40).abs() <= BACK + 1e-9, "{help:?}: {}", hands.mark[2]);
    }
}

#[test]
fn the_stabilisation_never_moves_a_control_more_than_a_tenth() {
    let mut random = Rng::stream(19, "law", 0);
    for help in [Help::Steady, Help::None] {
        let mut helo = Helo::new(start(16_638.0, 400.0, 0.0), V3::ZERO, Atmosphere::Standard);
        let mut hands = Hands::default();
        let mut ask = Ask { help, lever: 0.5, ..Default::default() };
        let mut most = 0.0f64;
        for i in 0..ticks(40.0) {
            if i % 45 == 0 {
                // Anywhere at all, changed faster than anybody would, and a trim press now and then.
                let mut pick = || [-1.0, -0.7, -0.2, 0.0, 0.0, 0.3, 0.8, 1.0][random.below(8) as usize];
                ask = Ask { pitch: pick(), roll: pick(), yaw: pick(), trim: random.chance(0.2), ..ask };
            }
            let s = hands.sticks(&ask, &helo, &plain);
            for (k, (now, held)) in [s.pitch, s.roll, s.yaw].into_iter().zip([ask.pitch, ask.roll, ask.yaw]).enumerate() {
                // From where the pilot has it, or from the middle while the thumb is still out.
                let from = (hands.mark[k] + held).clamp(-1.0, 1.0);
                most = most.max((now - from).abs().min((now - hands.mark[k]).abs()));
            }
            helo.step(&s, |_| v3(9.0, 0.0, 5.0), &plain, None);
            if helo.broken.is_some() {
                break;
            }
        }
        let most = if help == Help::Steady { most } else { hands.added.iter().fold(0.0f64, |m, a| m.max(a.abs())) };
        println!("{help:?}: a control is moved at most {most:.3}");
        assert!(most <= AUTHORITY + 1e-12, "{help:?}: {most}");
    }
}

#[test]
fn everything_let_go_at_five_knots_is_lost_within_fifteen_seconds() {
    for help in [Help::Steady, Help::None] {
        for height in [10.0, 100.0] {
            let (mut lost, mut carried) = (f64::MAX, 0.0f64);
            let mut never = 0;
            for seed in 1..3 {
                for way in [0.0, 90.0, 180.0, 270.0] {
                    let (mut helo, held) = trimmed(16_638.0, height, 0.0);
                    let mut rough = air::Rough::new(seed);
                    let mean = V3::from_heading(deg(way), 0.0) * 5.0 * KT;
                    rough.blowing(mean);
                    let (_, at15, at30) = left(help, &mut helo, held, V3::ZERO, &|p, t| rough.gust(p, t, p.y) + mean, 14.0);
                    lost = lost.min(at15.expect("it is carried away"));
                    match at30 {
                        Some(t) => carried = carried.max(t),
                        None => never += 1,
                    }
                }
            }
            println!("{help:?}, {height} ft, trimmed for calm and then rough air at 5 kt: fifteen metres away after {lost:.1} s at the soonest, thirty after {carried:.1} s at the latest ({never} of 8 were down or broken before thirty metres)");
            assert!(lost < 15.0, "{help:?}: {lost}");
        }
    }
}

#[test]
fn a_small_upset_doubles_in_two_to_five_seconds_with_an_eleven_second_period() {
    for (name, upset, across) in [("fore and aft", V3::FORWARD * 0.3, false), ("across", V3::RIGHT * 0.3, true)] {
        let (mut helo, held) = trimmed(16_638.0, 1_500.0, 0.0);
        let (trace, _, _) = left(Help::None, &mut helo, held, upset, &|_, _| V3::ZERO, 16.0);
        let [a, b] = swings(&trace, across).unwrap_or_else(|| panic!("no swings in {:?}", trace.iter().step_by(120).collect::<Vec<_>>()));
        let (doubling, period) = doubled(a, b);
        println!("bare, upset {name}: {:.1} degrees at {:.1} s and {:.1} at {:.1} s: doubles in {doubling:.1} s, period {period:.1} s", a.1, a.0, b.1, b.0);
        assert!((2.0..=5.0).contains(&doubling) && (11.0..=12.0).contains(&period), "{name}: {doubling} {period}");
    }
}

#[test]
fn a_tenth_more_lever_swings_the_nose_a_third_as_far_with_the_stabilisation_on() {
    let swing = |help: Help| {
        let (mut helo, held) = trimmed(16_638.0, 40.0, 0.0);
        let was = helo.att.heading_pitch_bank().0;
        let ask = Ask { help, lever: (held.collective + 0.10).min(1.0), pitch: held.pitch, roll: held.roll, yaw: held.yaw, ..Default::default() };
        let mut hands = Hands::default();
        for _ in 0..ticks(4.0) {
            let s = hands.sticks(&ask, &helo, &plain);
            helo.step(&s, |_| V3::ZERO, &plain, None);
        }
        to_deg(wrap_pi(helo.att.heading_pitch_bank().0 - was))
    };
    let (bare, damped) = (swing(Help::None), swing(Help::Steady));
    println!("a tenth more lever, four seconds: the nose swings {bare:.0} degrees bare, {damped:.0} with the stabilisation on");
    assert!((30.0..48.0).contains(&bare) && (8.0..14.0).contains(&damped), "{bare} {damped}");
}

/// Twelve knots of rough air at ten feet from the right of an aircraft facing north. For the first thirty seconds the hand has
/// everything; then the player has what `has` says and the hand the rest. Whoever has only one control is clumsy with it: it is
/// never still. Returns the worst and the root mean square of the metres off the place, the metres off the height and the
/// degrees off the heading, from ten seconds after that until `until`.
fn held_down(feel: instructor::Feel, help: Help, has: Holding, which: usize, size: f64, rate: f64, until: f64) -> (Option<[f64; 3]>, [f64; 3], bool) {
    let place = v3(0.0, STANDS + 10.0 * FT, 0.0);
    let mut helo = Helo::new(start(16_638.0, place.y, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut rough = air::Rough::new(4);
    let mean = V3::from_heading(1.1, 0.0) * 12.0 * KT;
    rough.blowing(mean);
    let mut hand = Hand::with(&Sight::of(&helo), feel);
    let mut hands = Hands::default();
    let aim = Aim { place, velocity: V3::ZERO, heading: 0.0, down: false };
    let mut theirs = hand.needed();
    let mut seen = std::collections::VecDeque::new();
    let mut away = None;
    let (mut worst, mut root, mut n) = ([0.0f64; 3], [0.0f64; 3], 0.0f64);
    for i in 0..ticks(until) {
        let t = i as f64 * DT;
        // What the player saw a quarter of a second ago.
        seen.push_back((helo.pos, helo.vel, helo.att.heading_pitch_bank().0));
        let late = seen[0];
        // Whoever has only the cyclic soon has it away: then the hand takes the aircraft until it is back over the place.
        if (helo.pos - place).flat().length() > 6.0 && t > 30.0 {
            away = Some(t);
        }
        if away.is_some_and(|since| (helo.pos - place).flat().length() < 1.0 && t > since + 2.0) {
            away = None;
        }
        let given = has.any() && t > 30.0 && away.is_none();
        if given {
            // Somebody who tries, a quarter of a second late, far too gently, and never holds anything still.
            let still = hand.needed();
            let unsteady = size * sin(t * rate) + 0.6 * size * sin(t * 2.3);
            theirs = still;
            if which == 1 {
                theirs[2] = (still[2] + 0.03 * (0.5 * (place.x - late.0.x) - late.1.x) + 0.7 * unsteady).clamp(-1.0, 1.0);
            }
            theirs[which] = (still[which]
                + match which {
                    0 => 0.03 * (place.y - late.0.y) - 0.015 * late.1.y,
                    1 => -0.03 * (0.5 * (place.z - late.0.z) - late.1.z),
                    _ => 0.8 * wrap_pi(aim.heading - late.2),
                }
                + unsteady)
                .clamp(if which == 0 { 0.0 } else { -1.0 }, 1.0);
        }
        if seen.len() > 30 {
            seen.pop_front();
        }
        let mine = hand.sticks(&Sight::of(&helo), &aim, if given { has.rest() } else { Holding::ALL }, theirs);
        let ask = Ask { help, lever: mine.collective, pitch: mine.pitch, roll: mine.roll, yaw: mine.yaw, ..Default::default() };
        let s = hands.sticks(&ask, &helo, &plain);
        helo.step(&s, |p| rough.gust(p, t, p.y) + mean, &plain, None);
        if helo.broken.is_some() {
            return (None, worst, true);
        }
        if t > 40.0 {
            let heading = helo.att.heading_pitch_bank().0;
            let off = [(helo.pos - place).flat().length(), (helo.pos.y - place.y).abs(), to_deg(wrap_pi(heading).abs())];
            for k in 0..3 {
                worst[k] = worst[k].max(off[k]);
                root[k] += off[k] * off[k];
            }
            n += 1.0;
        }
    }
    (Some(worst), root.map(|v| (v / n).sqrt()), false)
}

/// Twelve knots of rough air at ten feet, and an instructor's hand on everything the player has not.
#[test]
fn an_instructor_holds_the_rest_over_a_place_in_rough_air() {
    // Whoever has only the cyclic loses the place in fifteen seconds or so, and has it away: twenty seconds is what the
    // hand's holding of the height and the heading can be judged over.
    let clumsy = [
        (Holding { lever: true, ..Holding::NONE }, 0usize, 0.006, 0.5, 150.0),
        (Holding { cyclic: true, ..Holding::NONE }, 1, 0.02, 0.5, 150.0),
        (Holding { pedals: true, ..Holding::NONE }, 3, 0.03, 0.5, 150.0),
    ];
    for (has, which, size, rate, until) in [(Holding::NONE, 0, 0.0, 0.0, 150.0)].into_iter().chain(clumsy) {
        // Bare, with only somebody clumsy on the cyclic, it is lost: that is what a crash is, and the stabilisation is on for
        // that lesson.
        for help in [Help::Steady, Help::None].into_iter().filter(|h| *h == Help::Steady || !has.cyclic) {
            let (worst, root, down) = held_down(instructor::Feel::default(), help, has, which, size, rate, until);
            let worst = worst.unwrap_or_else(|| panic!("{has:?} {help:?}: it was down or broken"));
            println!("instructor, {help:?}, the player has {:?}: at the worst {worst:?} (m, m, degrees), either way {root:?}", has.any().then_some(has));
            assert!(!down, "{has:?} {help:?}");
            // It holds what it has: the place with the cyclic, the height with the lever, the heading with the pedals. Tighter with
            // everything than when somebody clumsy has a control and it is taken away and given back.
            let (near, high, off_nose) = if has.any() { (2.5, 2.0, 15.0) } else { (1.5, 1.0, 6.0) };
            if !has.cyclic {
                assert!(worst[0] < near && root[0] < 0.7 * near, "{has:?} {help:?}: {} m off", worst[0]);
            }
            if !has.lever {
                assert!(worst[1] < high, "{has:?} {help:?}: {worst:?}");
            }
            if !has.pedals {
                assert!(worst[2] < off_nose, "{has:?} {help:?}: {worst:?}");
            }
        }
    }
}
