//! Scripted pilots do the small pieces of missions, with help and by hand.

use crate::by_hand::{Aim, Person};
use crate::*;
use guns_flight::helo::deck::{CIRCLE, CIRCLE_RADIUS, Ship};
use guns_flight::helo::jobs::{Landing, Pickup, Stage};
use guns_flight::helo::winch::{BOOM, Winch};

/// A round clearing 45 m across among trees 18 m high. The rotor alone is over 16 m.
fn clearing(at: V3) -> Under {
    Under::level(if at.flat().length() < 22.5 { 0.0 } else { 18.0 })
}

/// Sticks of someone with a controller, flying in `Easy`: forward toward a place, then little pushes.
fn guide(helo: &Helo, to: V3, carry: V3, height: f64) -> Ask {
    let heading = helo.att.heading_pitch_bank().0;
    let nose = V3::from_heading(heading, 0.0);
    let off = (to - helo.pos).flat();
    let push = |x: f64, full: f64| if x.abs() < 0.4 { 0.0 } else { (x * 0.3 / full).clamp(-0.6, 0.6) };
    let (ahead, right) = (off.dot(nose), off.dot(V3::UP.cross(nose)));
    let up = to.y + height + STANDS - helo.pos.y;
    let turn = if off.length() > 30.0 { guns_core::math::wrap_pi(off.heading() - heading).clamp(-1.0, 1.0) } else { 0.0 };
    Ask { pitch: -push(ahead, if ahead > 0.0 { hands::EASY_AHEAD } else { 8.0 }), roll: push(right, 11.0), yaw: turn, climb: if up.abs() < 0.7 { 0.0 } else { (up * 0.12).clamp(-1.0, 1.0) }, carry, ..Default::default() }
}

#[test]
fn into_a_clearing_and_out_again_with_help() {
    let mut helo = Helo::new(Start { pos: v3(-30.0, 45.0, -260.0), ..start(17_432.0, 0.0, 25.0) }, V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let mut landing = Landing::on(6.0);
    let mut gusts = Gusts::new(v3(3.0, 0.0, 3.0), 1.5);
    let mut time = 0.0;
    while landing.watch(&helo, V3::ZERO) != Stage::Done {
        let over = helo.pos.flat().length() < 2.0;
        let mut ask = guide(&helo, V3::ZERO, V3::ZERO, if over { -1.0 } else { 26.0 });
        if over { ask.climb = -1.0; }
        let sticks = hands.sticks(&ask, &helo, &clearing);
        let wind = gusts.blow();
        helo.step(&sticks, |_| wind, &clearing, None);
        time += DT;
        trace(&helo, time);
        assert!(landing.stage != Stage::Failed && time < 180.0, "{:?} {:?} after {time:.0} s", helo.broken, helo.pos);
    }
    println!("clearing with help: {time:.0} s, {:.1} m/s, {:.1} m off, grade {}", landing.hardest.sink, landing.miss, landing.grade(&helo));
    assert!(landing.hardest.sink < 1.5 && landing.grade(&helo) > 60);
    for _ in 0..ticks(12.0) {
        let sticks = hands.sticks(&Ask { climb: 1.0, ..Default::default() }, &helo, &clearing);
        helo.step(&sticks, |_| V3::ZERO, &clearing, None);
        assert!(helo.broken.is_none());
    }
    assert!(helo.height > 25.0, "{}", helo.height);
}

#[test]
fn into_a_clearing_by_hand() {
    let mut helo = Helo::new(Start { pos: v3(0.0, 40.0, -60.0), ..start(16_638.0, 0.0, 0.0) }, V3::ZERO, Atmosphere::Standard);
    let mut person = Person::new(&helo);
    let mut hands = Hands::default();
    let mut landing = Landing::on(6.0);
    let mut gusts = Gusts::new(v3(1.5, 0.0, 2.0), 0.8);
    let (mut time, mut level) = (0.0, 40.0);
    while landing.watch(&helo, V3::ZERO) != Stage::Done {
        let near = helo.pos.flat().length() < 2.5 && helo.vel.flat().length() < 0.8;
        // Down a step at a time, waiting whenever it is not steady over the middle.
        if near { level = (level - 1.3 * DT).max(helo.pos.y - 1.5); }
        let aim = Aim { place: v3(0.0, level, 0.0), velocity: V3::ZERO, heading: 0.0, down: helo.height < 0.3 };
        person.step(&mut helo, &mut hands, &aim, gusts.blow(), &clearing);
        time += DT;
        trace(&helo, time);
        assert!(landing.stage != Stage::Failed && time < 240.0, "{:?} {:?} after {time:.0} s", helo.broken, helo.pos);
    }
    println!("clearing by hand: {time:.0} s, {:.1} m/s, {:.1} m off, grade {}", landing.hardest.sink, landing.miss, landing.grade(&helo));
}

const SHIP: Ship = Ship { from: v3(0.0, 0.0, 400.0), heading: 0.0, speed: 5.0, sea: 1.0 };

/// Land on the moving deck; true when done.
fn onto_the_deck(sea: f64, by_hand: bool) -> (f64, Landing) {
    let ship = Ship { sea, ..SHIP };
    let begin = ship.at(0.0).place(CIRCLE) + v3(0.0, 22.0, -70.0);
    let carry = V3::FORWARD * ship.speed;
    let mut helo = Helo::new(Start { pos: begin, vel: carry, ..start(16_638.0, 0.0, 0.0) }, V3::ZERO, Atmosphere::Standard);
    let mut person = Person::new(&helo);
    let mut hands = Hands::default();
    let mut landing = Landing::on(CIRCLE_RADIUS);
    let mut gusts = Gusts::new(v3(1.5, 0.0, -4.0), if by_hand { 0.7 } else { 1.5 });
    let (mut time, mut level) = (0.0, begin.y);
    let (mut stood, mut near) = (0.0, false);
    while stood < 25.0 {
        let deck = ship.at(time);
        let circle = deck.place(CIRCLE);
        let stage = landing.watch(&helo, circle);
        assert!(stage != Stage::Failed && time < 300.0, "sea {sea}: {:?} {:?} after {time:.0} s, hardest {:?}", helo.broken, helo.pos - circle, landing.hardest);
        if stage == Stage::Done { stood += DT; }
        let still = v3(circle.x, 0.0, circle.z);
        near = (helo.pos - circle).flat().length() < if near { 2.6 } else { 1.4 };
        let wind = gusts.blow();
        if by_hand {
            // Flies on the ship's middle height, not on every wave, and goes down when it is quiet.
            let calm = deck.att.up().angle_to(V3::UP) < 0.03 && deck.vel.y.abs() < 0.5;
            let mean = ship.from.y + CIRCLE.y + STANDS;
            if near && (calm || level > mean + 2.5) { level = (level - 1.1 * DT).max(mean - 1.0).max(helo.pos.y - 1.6); }
            let aim = Aim { place: v3(still.x, level, still.z), velocity: carry, heading: 0.0, down: helo.height < 0.4 };
            person.step(&mut helo, &mut hands, &aim, wind, &deck);
        } else {
            let mut ask = guide(&helo, V3 { y: ship.from.y + CIRCLE.y, ..circle }, carry, 8.0);
            if near || stage != Stage::Going { ask = Ask { climb: -1.0, carry, ..Default::default() }; }
            let sticks = hands.sticks(&ask, &helo, &deck);
            helo.step(&sticks, |_| wind, &deck, None);
        }
        time += DT;
        trace(&helo, time);
    }
    // It has to be there still, after half a minute of rolling.
    assert!((helo.pos - ship.at(time).place(CIRCLE)).flat().length() < CIRCLE_RADIUS + 0.5);
    (time, landing)
}

#[test]
fn onto_a_ship_with_help() {
    for sea in [0.0, 0.5, 1.0] {
        let (time, l) = onto_the_deck(sea, false);
        println!("deck with help, sea {sea}: {time:.0} s, {:.1} m/s, {:.1} m off", l.hardest.sink, l.miss);
        assert!(l.hardest.sink < 2.4);
    }
}

#[test]
fn onto_a_ship_by_hand() {
    for sea in [0.0, 0.5] {
        let (time, l) = onto_the_deck(sea, true);
        println!("deck by hand, sea {sea}: {time:.0} s, {:.1} m/s, {:.1} m off", l.hardest.sink, l.miss);
    }
}

#[test]
fn someone_is_winched_from_the_water() {
    let sea = |_: V3| Under { wet: true, ..Under::level(0.0) };
    let mut helo = Helo::new(start(17_000.0, 18.0, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let mut winch = Winch::new(&helo);
    let mut person = Pickup::of(v3(9.0, 0.2, 14.0), 95.0);
    let mut gusts = Gusts::new(v3(2.0, 0.0, 4.0), 1.0);
    let drift = v3(0.3, 0.0, 0.1);
    let before = helo.cargo;
    let mut time = 0.0;
    let mut heaviest = 0.0f64;
    while person.stage != Stage::Done {
        // The winchman talks the pilot over them: the boom is to go above, not the middle of the aircraft.
        let boom = helo.att.rotate(BOOM).flat();
        let ask = if person.stage == Stage::Going { guide(&helo, V3 { y: 0.0, ..person.at - boom }, V3::ZERO, 14.0) } else { Ask::default() };
        let over = (person.at - boom - helo.pos).flat().length() < 3.0;
        let run = if person.stage == Stage::Working { -1.0 } else if over { 1.0 } else { 0.0 };
        let sticks = hands.sticks(&ask, &helo, &sea);
        let wind = gusts.blow();
        let pull = winch.pull(&helo);
        helo.step(&sticks, |_| wind, &sea, pull);
        winch.step(run, &helo, |_| wind, &sea);
        person.watch(&mut winch, &mut helo, drift);
        heaviest = heaviest.max(winch.tension);
        time += DT;
        trace(&helo, time);
        assert!(person.stage != Stage::Failed && time < 200.0, "{:?} hook {:?} at {:?} after {time:.0} s", person.stage, winch.hook, person.at);
    }
    println!("winched up in {time:.0} s, wildest swing {:.0} degrees, most pull {heaviest:.0} N", person.wildest);
    assert!(helo.cargo == before + 95.0 && person.wildest < 35.0 && heaviest > 95.0 * 9.8);
}

#[test]
fn a_load_swings_like_a_pendulum() {
    let mut helo = Helo::new(start(16_638.0, 60.0, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let mut winch = Winch::new(&helo);
    for _ in 0..ticks(30.0) {
        let s = hands.sticks(&Ask::default(), &helo, &plain);
        helo.step(&s, |_| V3::ZERO, &plain, winch.pull(&helo));
        winch.step(if winch.out < 25.0 { 1.0 } else { 0.0 }, &helo, |_| V3::ZERO, &plain);
    }
    winch.load = 200.0;
    winch.speed += V3::RIGHT * 4.0;
    let mut crossings = Vec::new();
    // It may hang a hair to the left to begin with, which is no crossing.
    let mut last = -1.0;
    for i in 0..ticks(40.0) {
        let s = hands.sticks(&Ask::default(), &helo, &plain);
        helo.step(&s, |_| V3::ZERO, &plain, winch.pull(&helo));
        winch.step(0.0, &helo, |_| V3::ZERO, &plain);
        let side = (winch.hook - helo.place(BOOM)).x;
        if side < 0.0 && last >= 0.0 { crossings.push(i as f64 * DT); }
        last = side;
    }
    let period = (crossings[2] - crossings[0]) / 2.0;
    let expected = core::f64::consts::TAU * (winch.out / 9.81f64).sqrt();
    assert!((period / expected - 1.0).abs() < 0.08, "{period:.2} s against {expected:.2} s");
}

#[test]
fn one_thumb_takes_off_goes_somewhere_and_lands() {
    let mut helo = parked();
    let mut spot = Spot::default();
    let to = v3(260.0, 0.0, 900.0);
    let mut landing = Landing::on(8.0);
    let mut random = Rng::stream(5, "thumb", 0);
    let (mut time, mut rest) = (0.0, 0.0);
    let mut stroke: Option<(V3, f64)> = None;
    let mut presses = 0;
    while landing.watch(&helo, to) != Stage::Done {
        let mut slide = Slide::default();
        // Strokes of a quarter to half a second with the thumb off the pad between them, and rarely exact.
        if let Some((by, left)) = &mut stroke {
            (slide.touching, slide.x, slide.y) = (true, by.x * DT, by.z * DT);
            *left -= DT;
            if *left <= 0.0 { stroke = None; rest = 0.35; }
        } else if rest > 0.0 {
            rest -= DT;
        } else if helo.on_ground() && presses == 0 {
            (slide.press, rest, presses) = (true, 3.0, 1);
        } else if !spot.landing {
            let off = (to - spot.place(&helo)).flat();
            let left = (to - helo.pos).flat().length();
            if off.length() < 4.0 && left < 12.0 {
                (slide.press, rest, presses) = (true, 1.0, 2);
            } else if off.length() > 3.0 && !(spot.cruising() && left > 330.0 && off.angle_to(helo.vel.flat()) < 0.15 && helo.vel.length() > 15.0) {
                let heading = helo.att.heading_pitch_bank().0;
                let up = V3::from_heading(heading, 0.0);
                let size = (off.length() / 60.0).clamp(0.4, 4.0);
                let aim = v3(off.unit().dot(V3::UP.cross(up)), 0.0, off.unit().dot(up)) * size;
                stroke = Some((aim + v3(random.signed(), 0.0, random.signed()) * (0.2 * size), 0.3));
            }
        }
        let sticks = spot.sticks(&slide, &helo, &plain);
        helo.step(&sticks, |_| v3(3.0, 0.0, 1.0), &plain, None);
        time += DT;
        trace(&helo, time);
        assert!(helo.broken.is_none() && time < 240.0, "{:?} at {:?}, place {:?}, landing {}", helo.broken, helo.pos, spot.place(&helo), spot.landing);
    }
    println!("one thumb: {time:.0} s, {:.1} m/s, {:.1} m off", landing.hardest.sink, landing.miss);
    assert!(landing.hardest.sink < 1.6);
}

/// Settled on a lake it stays up for a while, can be flown off again, and otherwise fills and goes down.
#[test]
fn water_holds_it_up_for_a_few_seconds() {
    let lake = |_: V3| Under { wet: true, ..Under::level(0.0) };
    let mut helo = Helo::new(start(17_000.0, 9.0, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let mut fly = |helo: &mut Helo, climb: f64, seconds: f64| {
        for _ in 0..(seconds / DT) as u32 {
            let sticks = hands.sticks(&Ask { climb, ..Default::default() }, helo, &lake);
            helo.step(&sticks, |_| V3::ZERO, &lake, None);
        }
    };
    for _ in 0..30 {
        if helo.afloat == 0.0 { fly(&mut helo, -1.0, 1.0); }
    }
    fly(&mut helo, -1.0, 3.0);
    println!("afloat for {:.1} s, {:.2} m up, {:.0} degrees over", helo.afloat, helo.pos.y, helo.att.up().angle_to(V3::UP).to_degrees());
    assert!(helo.broken.is_none() && helo.afloat > 2.0 && helo.pos.y > 0.2);
    fly(&mut helo, 1.0, 6.0);
    assert!(helo.broken.is_none() && helo.afloat == 0.0 && helo.height > 3.0, "{:?} {}", helo.broken, helo.height);
    for _ in 0..60 {
        fly(&mut helo, -1.0, 1.0);
    }
    assert_eq!(helo.broken, Some(Broken::Water));
    assert!(helo.pos.y < 0.0, "it went down: {}", helo.pos.y);
}
