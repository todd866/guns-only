//! Formation as a pilot flies it: a scripted one with a stick, a throttle, a quarter of a second to think, and a
//! hand that shakes a little. He joins, moves in close, stays there for two minutes of turns, and goes under to the
//! other side. Set FORM_TRACES to a folder to keep what he did as tables.

use guns_app::flight::{Flight, Intent};
use guns_app::wing::{Body, FINGERTIP, Friend, Help, Order, Place, ROUTE, Spot, Wing, heavier, touch};
use guns_app::Plain;
use guns_core::frame::{WingFrame, WingPhase};
use guns_core::math::{G0, atan2, cos, wrap_pi};
use guns_core::units::{KT, deg, to_deg, to_kt};
use guns_core::{Controls, DT, EventKind, JetId, Rng, V3, v3};
use guns_flight::Handling;
use std::collections::VecDeque;
use std::fmt::Write;

const LEAD: JetId = JetId(2);
const TICKS: u32 = 120;

/// What he sees: what the display says, the leader's bank, and how far the circle is from where he is going, across and up.
type Seen = (WingFrame, f64, [f64; 2]);

struct Hand {
    seen: VecDeque<Seen>,
    random: Rng,
    controls: Controls,
    /// What his power has settled to, and where his hand on the stick is going.
    trim: f64,
    aim: [f64; 2],
    /// Stick he has learnt to hold against the leader's air, as anybody trims.
    held: [f64; 2],
    last_bank: f64,
}

impl Hand {
    fn new(seed: u64) -> Hand {
        let controls = Controls { throttle: 0.6, ..Default::default() };
        Hand { seen: VecDeque::new(), random: Rng::stream(seed, "hand", 0), controls, trim: 0.55, aim: [0.0; 2], held: [0.0; 2], last_bank: 0.0 }
    }

    /// He looks and thinks ten times a second, and acts on what he saw a quarter of a second ago.
    fn fly(&mut self, tick: u32, f: &Flight) -> Intent {
        let bank = f.wing.friend(LEAD).unwrap().spot().bank;
        let (w, going) = (f.wing.facts(), f.jet.vel);
        self.seen.push_back((w, bank, [wrap_pi(w.cue.heading() - going.heading()), w.cue.elevation() - going.elevation()]));
        if self.seen.len() > 30 {
            self.seen.pop_front();
        }
        if tick.is_multiple_of(12) {
            let (w, his_bank, [aside, climb]) = self.seen[0];
            // He sees him rolling, too, and rolls with him.
            let his_bank = his_bank + (his_bank - self.last_bank).clamp(-0.02, 0.02) * 3.5;
            self.last_bank = self.seen[0].1;
            let jet = &f.jet;
            let speed = jet.tas();
            let close = w.distance < 120.0;
            // Close in he only ever leans a little one way or the other of what the leader does.
            let lean = atan2(speed * (if close { 0.65 } else { 0.5 }) * aside, G0);
            let bank = if close { his_bank + lean.clamp(-deg(12.0), deg(12.0)) } else { lean + if w.distance < 600.0 { his_bank } else { 0.0 } };
            let bank = bank.clamp(-deg(60.0), deg(60.0));
            let now = jet.lift_bank();
            if close {
                self.held[0] = (self.held[0] + 0.012 * wrap_pi(bank - now)).clamp(-0.09, 0.09);
            }
            let roll = 0.55 * wrap_pi(bank - now) - 0.10 * jet.rates.x + self.held[0];
            if close {
                self.held[1] = (self.held[1] + 0.015 * speed / G0 * climb).clamp(-0.4, 0.4);
            }
            let g = (1.0 + speed / G0 * 0.45 * climb) / cos(now).max(0.4) + self.held[1];
            let pitch = if g > 1.0 { (g - 1.0) / (jet.pull_available() - 1.0) } else { (g - 1.0) / 2.0 };
            let shake = |r: &mut Rng, by: f64| r.range(-by, by);
            self.aim = [
                (roll + shake(&mut self.random, 0.012)).clamp(-0.5, 0.5),
                (pitch + shake(&mut self.random, 0.006)).clamp(-0.4, 0.7),
            ];
            // The speed he closes at is on the display, and so is what it should be.

            let closing = w.closing * if w.distance > 200.0 { 1.0 } else { 0.0 } + if w.distance > 200.0 { 0.0 } else { along_speed(f) };
            let want = w.overtake;
            let short = want - closing;
            // He knows his engines: a heavier jet wants more of the lever.
            let more = heavier(&f.jet);
            self.trim = (self.trim + more * 0.0035 * short.clamp(-6.0, 6.0)).clamp(0.0, 1.0);
            let lever = (self.trim + more * 0.05 * short).clamp(0.0, 1.0);
            // A hand on a throttle moves it so far in a tenth of a second and no further.
            self.controls.throttle += (lever - self.controls.throttle).clamp(-0.06, 0.06);
        }
        for (now, aim) in [&mut self.controls.roll, &mut self.controls.pitch].into_iter().zip(self.aim) {
            *now += (aim - *now) * (DT / 0.08);
        }
        // Nearly right back is the brake, or idle.
        let throttle = if self.controls.throttle < 0.08 { 0.0 } else { self.controls.throttle };
        Intent::Hands(Controls { throttle, ..self.controls })
    }
}
fn along_speed(f: &Flight) -> f64 {
    let him = f.wing.friend(LEAD).unwrap().spot();
    // Against his place, which in a turn goes slower than the leader on the inside, and faster outside.
    let place = f.wing.with.map_or(him.vel, |(_, p)| p.moving(&him).1);
    (f.jet.vel - place).dot(him.vel.unit())
}

fn behind(from: V3, order: Order, place: Place, help: Help) -> Flight {
    let law = Handling::Corrected;
    let start = v3(0.0, 3_000.0, 0.0);
    let lead = Flight::begin(law, start, V3::FORWARD, 300.0 * KT);
    let mut me = Flight::begin(law, start + from, V3::FORWARD, 320.0 * KT);
    me.wing = Wing::of(vec![Friend::new(LEAD, Body::Flight(Box::new(lead)), vec![order])]);
    me.wing.join(LEAD, place);
    me.wing.help = help;
    me
}
const STRAIGHT: Order = Order::Go { heading: 0.0, height: 3_000.0, knots: 300.0 };

/// Everything of interest, ten times a second.
struct Trace {
    name: String,
    rows: String,
}
impl Trace {
    fn new(name: &str) -> Trace {
        Trace { name: name.into(), rows: "seconds,feet_to_leader,feet_right,feet_up,feet_ahead,closing_kt,roll_stick,pitch_stick,throttle,g,leader_bank,room_ft\n".into() }
    }
    fn note(&mut self, tick: u32, f: &Flight, c: &Controls) {
        if !tick.is_multiple_of(12) {
            return;
        }
        let (w, him) = (f.wing.facts(), f.wing.friends[0].spot());
        let ft = |m: f64| m / 0.3048;
        let room = touch::room((f.jet.pos, f.jet.att), (him.pos, him.att));
        writeln!(
            self.rows,
            "{:.1},{:.0},{:.1},{:.1},{:.1},{:.1},{:.3},{:.3},{:.3},{:.2},{:.0},{:.1}",
            f64::from(tick) * DT, ft(w.distance), ft(w.off.x), ft(w.off.y), ft(w.off.z), to_kt(w.closing), c.roll, c.pitch, c.throttle, f.jet.g, to_deg(him.bank), ft(room)
        )
        .unwrap();
    }
    fn keep(&self) {
        if let Ok(folder) = std::env::var("FORM_TRACES") {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(format!("{folder}/{}.csv", self.name), &self.rows).unwrap();
        }
    }
}

fn helps() -> [(Help, &'static str); 2] {
    [(Help::All, "help"), (Help::None, "alone")]
}

/// Seconds to be in place, having never closed too fast for the distance.
fn join(f: &mut Flight, hand: &mut Hand, trace: &mut Trace, tick: &mut u32, most: f64) -> f64 {
    let from = *tick;
    loop {
        let intent = hand.fly(*tick, f);
        f.step(&intent, &Plain);
        assert!(f.crashed.is_none(), "{} at {}", trace.name, *tick / TICKS);
        trace.note(*tick, f, &hand.controls);
        *tick += 1;
        let took = f64::from(*tick - from) * DT;
        if f.wing.facts().phase == WingPhase::Settled && took > 1.0 {
            return took;
        }
        assert!(took < most, "{} not there in {most} s: {:?}", trace.name, f.wing.facts());
    }
}

#[test]
fn he_joins_from_a_mile_and_stays_through_two_minutes_of_turns() {
    // How often he comes at the leader so that the leader breaks away from him.
    let mut frightened = 0;
    for (help, name) in helps() {
        for seed in 0..3 {
            let mut f = behind(v3(150.0, -40.0, -1_500.0), STRAIGHT, ROUTE, help);
            let (mut hand, mut trace, mut tick) = (Hand::new(seed), Trace::new(&format!("join-{name}-{seed}")), 0);
            let route = join(&mut f, &mut hand, &mut trace, &mut tick, 160.0);
            f.wing.close_up(true);
            let close = join(&mut f, &mut hand, &mut trace, &mut tick, 90.0);
            trace.keep();
            let mut flown = 120 * TICKS;
            // Thirty degrees toward him, thirty away, and forty-five each way, with a straight piece before each.
            let mut trace = Trace::new(&format!("fingertip-{name}-{seed}"));
            let (mut worst, mut sum, mut nearest, mut inside, mut hardest) = (0.0f64, 0.0, f64::MAX, 0, 0.0f64);
            for t in 0..120 * TICKS {
                if t % (15 * TICKS) == 0 {
                    let bank = [0.0, 30.0, 0.0, -30.0, 0.0, 45.0, 0.0, -45.0][(t / (15 * TICKS)) as usize];
                    f.wing.order(LEAD, Order::Turn { bank, knots: 300.0 });
                }
                let intent = hand.fly(tick, &f);
                f.step(&intent, &Plain);
                trace.note(t, &f, &hand.controls);
                tick += 1;
                let (w, him) = (f.wing.facts(), f.wing.friends[0].spot());
                assert!(f.crashed.is_none(), "{name} {seed}: touched at {} s", t / TICKS);
                if w.broke.is_some() {
                    assert!(help == Help::None, "{name} {seed}: with help on nobody comes at him like that");
                    frightened += 1;
                    flown = t;
                    break;
                }
                worst = worst.max(w.off.length());
                sum += w.off.length();
                inside += u32::from(w.off.length() < 5.0);
                nearest = nearest.min(touch::room((f.jet.pos, f.jet.att), (him.pos, him.att)));
                hardest = hardest.max(f.jet.g);
            }
            trace.keep();
            let share = f64::from(inside) / f64::from(flown);
            println!(
                "{name} {seed}: in route after {route:.0} s, close after {close:.0} more; then {:.1} m off on average, {worst:.1} at most, {:.0}% within 5 m, never less than {nearest:.1} m between them, {hardest:.1} G",
                sum / f64::from(flown),
                100.0 * share
            );
            // Help makes a steady hand of him. Without it he wanders, and nobody puts him back but himself.
            let (least, most) = if help == Help::All { (0.88, 13.0) } else { (0.55, 45.0) };
            assert!(share > least && worst < most, "{name} {seed} {share} {worst}");
        }
    }
    assert!(frightened <= 1, "{frightened}");
}

/// The leader goes round and he cuts the corner, inside the turn and up the line at 45 degrees.
#[test]
fn he_joins_in_a_turn_from_inside_it() {
    for (help, name) in helps() {
        let turn = Order::Turn { bank: -30.0, knots: 300.0 };
        let mut f = behind(v3(100.0, 0.0, -1_800.0), turn, ROUTE.left(), help);
        let (mut hand, mut trace, mut tick) = (Hand::new(1), Trace::new(&format!("turning-join-{name}")), 0);
        let took = join(&mut f, &mut hand, &mut trace, &mut tick, 200.0);
        trace.keep();
        println!("{name}: joined in the turn after {took:.0} s");
    }
}

#[test]
fn he_goes_under_to_the_other_side_in_three_moves() {
    for (help, name) in helps() {
        let mut f = behind(v3(FINGERTIP.right + 8.0, -4.0, -40.0), STRAIGHT, FINGERTIP, help);
        let (mut hand, mut trace, mut tick) = (Hand::new(2), Trace::new(&format!("cross-under-{name}")), 0);
        join(&mut f, &mut hand, &mut trace, &mut tick, 60.0);
        f.wing.cross_under();
        let (mut steps, mut least, from) = (Vec::new(), f64::MAX, tick);
        while f.wing.crossing() > 0 || tick - from < TICKS {
            let intent = hand.fly(tick, &f);
            f.step(&intent, &Plain);
            trace.note(tick, &f, &hand.controls);
            tick += 1;
            let him = f.wing.friends[0].spot();
            if steps.last() != Some(&f.wing.crossing()) {
                steps.push(f.wing.crossing());
            }
            let across = (f.jet.pos - him.pos).x.abs() < 9.0;
            let room = touch::room((f.jet.pos, f.jet.att), (him.pos, him.att));
            least = least.min(if across { room } else { f64::MAX });
            assert!(f.crashed.is_none() && tick - from < 90 * TICKS, "{name} {steps:?} {:?}", f.wing.facts());
        }
        trace.keep();
        let right = Spot::of(&f.jet).pos.x - f.wing.friends[0].spot().pos.x;
        println!("{name}: {steps:?} in {} s, now {right:.0} m to the right, {least:.1} m clear as he went under", (tick - from) / TICKS);
        assert!(steps.starts_with(&[1, 2, 3, 0]) && right < -10.0 && least > 3.0);
    }
}

/// Somebody who flies straight at him. With help on his own jet turns away in time. Without it they meet, unless the
/// leader sees it coming early enough.
#[test]
fn whoever_flies_at_the_leader_is_turned_away_by_his_own_jet_or_hits_him() {
    let (mut turned, mut hit, mut met, mut hardest) = (0, 0, 0, 0.0f64);
    let mut nearest = f64::MAX;
    for help in [Help::All, Help::None] {
        for seed in 0..60 {
            let mut random = Rng::stream(seed, "ram", 0);
            let from = v3(random.range(-250.0, 250.0), random.range(-90.0, 90.0), random.range(-500.0, 100.0));
            let mut f = behind(from, STRAIGHT, FINGERTIP, help);
            f.wing.with = None;
            let (mut avoided, mut last) = (false, f.jet.pos);
            for _ in 0..60 * TICKS {
                let him = f.wing.friends[0].spot();
                let to = him.pos + him.vel * 0.3 - f.jet.pos;
                let ring = guns_app::help::Ring { heading: to.heading(), climb: to.elevation(), power: 0.0, speed: him.vel.length() + 25.0 };
                f.step(&Intent::Ring(ring), &Plain);
                let frame = f.frame(&Plain);
                avoided |= frame.events.iter().any(|e| e.kind == EventKind::AvoidOn);
                hardest = hardest.max(if frame.wing.avoiding || avoided { f.jet.g } else { 0.0 });
                // Nobody is ever put somewhere: he moves as fast as he is going, and no faster.
                assert!((f.jet.pos - last).length() < f.jet.vel.length() * DT * 1.05 + 0.02);
                last = f.jet.pos;
                let after = f.wing.friends[0].spot();
                assert!((after.pos - him.pos).length() < him.vel.length() * DT * 1.05 + 0.02, "the leader was moved");
                if f.crashed.is_some() {
                    break;
                }
                let room = touch::room((f.jet.pos, f.jet.att), (after.pos, after.att));
                if help == Help::All {
                    nearest = nearest.min(room);
                }
            }
            match help {
                Help::All => {
                    met += u32::from(f.crashed.is_some());
                    turned += u32::from(avoided);
                }
                _ => hit += u32::from(f.crashed.is_some()),
            }
        }
    }
    println!("turned away in {turned} of 60, at up to {hardest:.1} G, never nearer than {nearest:.1} m; without help {hit} of 60 hit him");
    assert_eq!(met, 0);
    assert!(turned > 20 && hit > 3 && hardest < 9.5);
}

/// Close on his wing the leader's air rolls the jet away from him and has to be held against; behind and below him it
/// throws the jet about.
#[test]
fn his_air_pushes_and_rocks() {
    let felt = |place: Place| {
        let mut f = behind(v3(place.right, place.up, place.ahead), STRAIGHT, place, Help::None);
        f.wing.with = None;
        let mut most = 0.0f64;
        for _ in 0..4 * TICKS {
            // Let the air get there, and hold the jet where it is meant to be.
            let him = f.wing.friends[0].spot();
            (f.jet.pos, f.jet.vel) = (place.at(&him), him.vel);
            f.step(&Intent::Hands(Controls { throttle: 0.55, ..Default::default() }), &Plain);
            most = most.max(f.jet.outside.moment.x.abs());
        }
        (f.jet.outside, most)
    };
    let (close, _) = felt(FINGERTIP);
    let (wake, _) = felt(Place { right: 6.0, up: -1.5, ahead: -90.0 });
    let (route, _) = felt(ROUTE);
    println!("fingertip {close:?}\nin his wake {wake:?}\nroute {route:?}");
    assert!(close.moment.x > 5_000.0, "it rolls away from him");
    assert!(wake.moment.x.abs() > 1.4 * close.moment.x && wake.rough > 4.0 * close.rough && wake.force.y < -50_000.0);
    assert!(route.moment.length() < 0.35 * close.moment.length());
}

/// One press at a time: following, loose, close, and only then under him. And back out the same way.
#[test]
fn he_moves_in_by_every_step_and_out_again() {
    let mut f = behind(v3(45.0, 0.0, -150.0), STRAIGHT, guns_app::wing::FOLLOW, Help::All);
    let place = |f: &Flight| f.wing.with.unwrap().1;
    for wanted in [ROUTE, FINGERTIP] {
        f.wing.closer_or_across();
        assert_eq!((place(&f), f.wing.crossing()), (wanted, 0));
    }
    f.wing.closer_or_across();
    assert_eq!(f.wing.crossing(), 1);
    for wanted in [ROUTE, guns_app::wing::FOLLOW, guns_app::wing::FOLLOW] {
        f.wing.close_up(false);
        assert_eq!((place(&f), f.wing.crossing()), (wanted, 0));
    }
}

/// He loses sight of the leader. He turns away from where he was, and after the answer he goes back to him.
#[test]
fn whoever_goes_blind_turns_away_first_and_is_told_where_to_look() {
    let mut f = behind(v3(1_600.0, -300.0, 500.0), STRAIGHT, ROUTE, Help::All);
    // Going the other way, with the leader over his right shoulder.
    f.jet = Flight::begin(Handling::Corrected, f.jet.pos, V3::from_heading(-2.6, 0.0), 300.0 * KT).jet;
    let (mut lost, mut away, mut told) = (None, None, String::new());
    for tick in 0..300 * TICKS {
        let w = f.wing.facts();
        let cue = if w.cue == V3::ZERO { f.jet.vel } else { w.cue };
        let going = if lost.is_none() { f.jet.vel } else { cue };
        let ring = guns_app::help::Ring { heading: going.heading(), climb: going.elevation(), power: 0.0, speed: 300.0 * KT };
        f.step(&Intent::Ring(ring), &Plain);
        let frame = f.frame(&Plain);
        if frame.events.iter().any(|e| e.kind == EventKind::LostLeader) {
            lost = Some(tick);
            let to = f.wing.friends[0].spot().pos - f.jet.pos;
            let right = |v: V3| v.dot(V3::UP.cross(f.jet.vel.flat().unit()));
            away = Some(right(to) * right(frame.wing.cue) < 0.0);
        }
        if frame.wing.blind.is_some_and(|t| t > 5.0) && told.is_empty() {
            told = guns_app::wing::where_he_is(&frame);
        }
        if let Some(when) = lost.filter(|_| frame.wing.blind.is_none()) {
            println!("blind at {} s, told \"{told}\", sees him again at {} s", when / TICKS, tick / TICKS);
            assert!(away == Some(true) && told.contains("o'clock"));
            return;
        }
    }
    panic!("lost {lost:?} away {away:?} told {told}: {:?}", f.wing.facts());
}
