//! Flying with others: joining, staying, never touching, and a sky full of them.

use guns_app::flight::{Begin, Flight, Intent, PLAYER};
use guns_app::help::{Lean, Ring};
use guns_app::runway::Runway;
use guns_app::thumb::Thumb;
use guns_app::wing::{Body, FINGERTIP, FOLLOW, Friend, Help, Order, Place, ROUTE, Rail, Wing};

use guns_app::{App, Land, Plain};
use guns_core::frame::{Leg, WingFrame, WingPhase};
use guns_core::units::{KT, deg};
use guns_core::{Controls, Device, DeviceInput, EventKind, Frame, JetId, Quat, Rng, V3, v3};
use guns_flight::Handling;
use guns_render::guns_world::{Ground, Pack, maps};
use std::sync::Arc;

const LAWS: [Handling; 2] = [Handling::Original, Handling::Corrected];
const LEAD: JetId = JetId(2);
const HANDS_OFF: Intent = Intent::Hands(Controls {
    wheels_free: false,
    pitch: 0.0,
    roll: 0.0,
    yaw: 0.0,
    throttle: 0.6,
    trigger: false,
    speed_brake: false,
    override_limit: false,
    power_free: true,
    go_home: false,
    next_target: false,
});

/// A leader going north at 300 knots, 2,000 m up, and the player somewhere about him.
fn pair(law: Handling, from_lead: V3, heading: f64, knots: f64, order: Order, place: Place) -> Flight {
    let north = V3::FORWARD;
    let lead = Flight::begin(law, v3(0.0, 2_000.0, 0.0), north, 300.0 * KT);
    let mut me = Flight::begin(law, v3(0.0, 2_000.0, 0.0) + from_lead, V3::from_heading(heading, 0.0), knots * KT);
    me.wing = Wing::of(vec![Friend::new(LEAD, Body::Flight(Box::new(lead)), vec![order])]);
    me.wing.join(LEAD, place);
    me
}
fn facts(f: &Flight) -> WingFrame {
    f.frame(&Plain).wing
}
const STEADY: Order = Order::Turn { bank: 0.0, knots: 300.0 };

/// Whether two airframes overlap, as two boxes at any angle to each other: they do not if there is any
/// direction from which daylight shows between them.
fn touching(a: &Frame) -> bool {
    let half = [6.7, 1.9, 9.4];
    let axes = |q: Quat| [q.right(), q.up(), q.forward()];
    let me = axes(a.player.att);
    a.others.iter().any(|o| {
        let him = axes(o.att);
        let d = o.pos - a.player.pos;
        let reach = |of: &[V3; 3], n: V3| (0..3).map(|i| of[i].dot(n).abs() * half[i]).sum::<f64>();
        let edges = me.iter().flat_map(|m| him.iter().map(move |h| m.cross(*h))).filter(|n| n.length() > 1e-3);
        !me.iter().chain(&him).copied().chain(edges).any(|n| d.dot(n).abs() > reach(&me, n) + reach(&him, n))
    })
}

fn settle(f: &mut Flight, intent: Intent, most: f64) -> f64 {
    for tick in 0..(most * 120.0) as u32 {
        f.step(&intent, &Plain);
        assert!(!touching(&f.frame(&Plain)));
        if facts(f).phase == WingPhase::Settled {
            return tick as f64 / 120.0;
        }
    }
    panic!("not settled in {most} s: {:?}", facts(f));
}

#[test]
fn hands_off_it_joins_by_itself_from_anywhere_behind_and_stays() {
    for law in LAWS {
        for place in [ROUTE, FINGERTIP, FINGERTIP.left()] {
            for from in [v3(120.0, -30.0, -700.0), v3(-400.0, 40.0, -600.0), v3(0.0, 0.0, -250.0), v3(300.0, 0.0, 50.0)] {
                for intent in
                    [HANDS_OFF, Intent::Thumb(Thumb::default()), Intent::Lean(Lean { speed: 150.0, ..Default::default() })]
                {
                    let mut f = pair(law, from, 0.0, 330.0, STEADY, place);
                    let took = settle(&mut f, intent, 120.0);
                    let mut worst = 0.0f64;
                    for tick in 0..40 * 120 {
                        f.step(&intent, &Plain);
                        if tick > 8 * 120 {
                            worst = worst.max(facts(&f).off.length());
                        }
                    }
                    println!("{law:?} {place:?} from {from:?}: {took:.0} s, then within {worst:.1} m");
                    assert!(worst < 2.5, "{law:?} {place:?} {from:?}: {worst}");
                }
            }
        }
    }
}

#[test]
fn it_stays_in_place_while_the_leader_turns() {
    for law in LAWS {
        for bank in [25.0, -40.0] {
            for place in [ROUTE, FINGERTIP, FINGERTIP.left()] {
                let mut f = pair(law, v3(place.right * 1.2, 0.0, -80.0), 0.0, 300.0, STEADY, place);
                settle(&mut f, HANDS_OFF, 60.0);
                f.wing.order(LEAD, Order::Turn { bank, knots: 300.0 });
                let mut worst = 0.0f64;
                for _ in 0..40 * 120 {
                    f.step(&HANDS_OFF, &Plain);
                    assert!(!touching(&f.frame(&Plain)));
                    worst = worst.max(facts(&f).off.length());
                }
                println!("{law:?} bank {bank} {place:?}: within {worst:.1} m, at the end {:.1}", facts(&f).off.length());
                assert!(worst < 14.0 && facts(&f).off.length() < 2.5, "{law:?} {bank} {place:?} {worst} {:?}", facts(&f).off);
            }
        }
    }
}

/// Somebody who does his best to hit everybody. Nobody is ever touched, and nobody is thrown about.
#[test]
fn nobody_can_be_hit_however_hard_the_player_tries() {
    let mut nearest = f64::MAX;
    let mut jump = 0.0f64;
    for law in LAWS {
        for seed in 0..40 {
            for on_rails in [false, true] {
                let mut random = Rng::stream(seed, "ram", 0);
                let from = v3(random.range(-200.0, 200.0), random.range(-80.0, 80.0), random.range(-400.0, 400.0));
                let mut f = pair(law, from, random.range(-3.1, 3.1), random.range(250.0, 500.0), STEADY, FINGERTIP);
                if on_rails {
                    let rail = Rail::new(v3(0.0, 2_000.0, 0.0), V3::FORWARD * 170.0);
                    f.wing.friends = vec![Friend::new(LEAD, Body::Rail(rail), vec![STEADY])];
                }
                let mut was: Option<V3> = None;
                for _ in 0..60 * 120 {
                    let him = f.wing.friends[0].spot();
                    let to = him.pos + him.vel * 0.3 - f.jet.pos;
                    let ring = guns_app::help::Ring {
                        heading: to.heading(),
                        climb: to.elevation(),
                        power: 0.0,
                        speed: him.vel.length() + 25.0,
                        still: 0.0,
                    };
                    f.wing.with = None;
                    f.step(&Intent::Ring(ring), &Plain);
                    let frame = f.frame(&Plain);
                    assert!(!touching(&frame), "{law:?} seed {seed} rails {on_rails}: {:?}", frame.others[0].pos - f.jet.pos);
                    nearest = nearest.min((frame.others[0].pos - f.jet.pos).length());
                    if let Some(was) = was {
                        jump = jump.max((him.pos - was).length() - him.vel.length() / 120.0);
                    }
                    was = Some(him.pos);
                }
            }
        }
    }
    println!("nearest {nearest:.1} m, furthest moved out of the way in one tick {jump:.2} m");
    assert!(nearest < 40.0, "nobody came close, so nothing was tested");
}

#[test]
fn going_past_him_is_noticed_and_losing_him_too_and_he_comes_to_find_you() {
    let mut f = pair(Handling::Corrected, v3(60.0, 0.0, -120.0), 0.0, 420.0, STEADY, ROUTE);
    let mut told = Vec::new();
    let mut run = |f: &mut Flight, seconds: u32, intent: Intent| {
        for _ in 0..seconds * 120 {
            f.step(&intent, &Plain);
            told.extend(f.frame(&Plain).events.iter().map(|e| e.kind));
        }
    };
    let fast = Intent::Hands(Controls { throttle: 2.0, ..Default::default() });
    run(&mut f, 60, fast);
    assert_eq!(facts(&f).phase, WingPhase::Lost, "{:?}", facts(&f));
    let away = Intent::Lean(Lean { speed: 300.0 * KT, ..Default::default() });
    f.wing.order(LEAD, Order::Find { place: Place { right: -60.0, up: 0.0, ahead: 40.0 } });
    f.wing.with = None;
    run(&mut f, 200, away);
    let frame = f.frame(&Plain);
    let from_me = frame.others[0].pos - frame.player.pos;
    assert!(from_me.dot(frame.player.att.right()) < -20.0 && from_me.length() < 200.0, "{from_me:?}");
    assert!(told.contains(&EventKind::Overshot) && told.contains(&EventKind::LostLeader), "{told:?}");
}

#[test]
fn ninety_in_the_sky_cost_next_to_nothing_and_fly_the_same_every_time() {
    let sky = || {
        let mut f = pair(Handling::Corrected, v3(60.0, 0.0, -300.0), 0.0, 300.0, STEADY, ROUTE);
        for i in 0..90u32 {
            let at = v3((i % 10) as f64 * 700.0, 2_500.0 + (i / 10) as f64 * 300.0, 4_000.0 + (i / 10) as f64 * 500.0);
            let order = Order::Turn { bank: 18.0, knots: 320.0 };
            f.wing.friends.push(Friend::new(JetId(10 + i), Body::Rail(Rail::new(at, V3::RIGHT * 165.0)), vec![order]));
        }
        f
    };
    let (mut a, mut b) = (sky(), sky());
    let start = std::time::Instant::now();
    for _ in 0..30 * 120 {
        a.step(&HANDS_OFF, &Plain);
        std::hint::black_box(a.frame(&Plain));
    }
    let each = start.elapsed().as_secs_f64() * 1e6 / 3_600.0;
    println!("{each:.0} us a tick with ninety others and one leader");
    for _ in 0..30 * 120 {
        b.step(&HANDS_OFF, &Plain);
    }
    assert_eq!(a.frame(&Plain), b.frame(&Plain));
    // They go round and round, level, and stay the distance apart they began at.
    let last = &a.wing.friends[90];
    assert!((last.spot().pos.y - 4_900.0).abs() < 5.0 && last.spot().bank > deg(15.0));
}

/// Three away one behind another with proper room, the player second, a join in the air, and home round the overhead: the
/// leader and his other wing man fly themselves, and the player is one thumb.
#[test]
fn a_flight_of_three_goes_out_and_comes_home_with_proper_spacing() {
    let runway =
        Runway { threshold: v3(0.0, 100.0, 0.0), heading: 0.6, length: 3_000.0, width: 60.0, break_left: true, circuit: 457.2 };
    struct Field(Runway);
    impl Land for Field {
        fn height(&self, _: f64, _: f64) -> f64 {
            100.0
        }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
            100.0
        }
        fn runway(&self) -> Option<Runway> {
            Some(self.0)
        }
    }
    let land = Field(runway);
    let law = Handling::Corrected;
    let third = JetId(3);
    let away = Order::Go { heading: 20.0, height: 1_300.0, knots: 300.0 };
    let ahead = |by: f64| {
        let mut f = Flight::lined_up(law, &runway);
        f.jet.pos += runway.forward() * by;
        Body::Flight(Box::new(f))
    };
    let mut me = Flight::lined_up(law, &runway);
    me.wing = Wing::of(vec![
        Friend::new(LEAD, ahead(300.0), vec![Order::Wait(1.0), Order::TakeOff, away, STEADY]),
        Friend::new(
            third,
            ahead(-45.0),
            vec![Order::Wait(34.0), Order::TakeOff, Order::With { lead: LEAD, place: ROUTE.left() }],
        ),
    ]);
    me.wing.join(LEAD, ROUTE);
    let (mut rolled, mut took) = (None, None);
    let mut others_off = [None; 2];
    for tick in 0..150 * 120 {
        let now = tick as f64 / 120.0;
        let w = me.frame(&land).wing;
        let leg = me.leg();
        // Fifteen seconds after him.
        let go = w.since.is_some_and(|t| t >= 15.0);
        if go && rolled.is_none() {
            rolled = Some(now);
        }
        let lift = leg == Leg::Rotate;
        me.step(
            &Intent::Thumb(Thumb {
                go,
                touching: lift,
                y: if lift { -0.6 } else { 0.0 },
                speed: 300.0 * KT,
                ..Default::default()
            }),
            &land,
        );
        let f = me.frame(&land);
        assert!(!touching(&f), "{now}");
        for (off, o) in others_off.iter_mut().zip(&f.others) {
            if off.is_none() && !o.on_ground {
                *off = Some(now);
            }
        }
        if took.is_none() && w.phase == WingPhase::Settled {
            took = Some(now);
        }
    }
    println!("rolled at {rolled:?}, others off at {others_off:?}, in place at {took:?}; {:?}", facts_on(&me, &land));
    assert!(rolled.unwrap() - 1.0 >= 14.9 && others_off[1].unwrap() - others_off[0].unwrap() >= 15.0);
    assert!(took.expect("joined") < 120.0);

    // Home together, all on the side away from the turn. He breaks, the player five seconds after him, and
    // the third five seconds after that.
    let outside = Place { right: 100.0, up: -6.0, ahead: -80.0 };
    me.wing.order(third, Order::Follow { lead: LEAD, place: outside, after: 10.0 });
    for _ in 0..40 * 120 {
        me.step(&Intent::Thumb(Thumb { speed: 300.0 * KT, ..Default::default() }), &land);
        assert!(!touching(&me.frame(&land)));
    }
    me.wing.order(LEAD, Order::Overhead);
    me.follow_home(5.0);
    let (mut broke, mut landed) = ([None; 3], [None; 3]);
    for tick in 0..700 * 120 {
        let now = tick as f64 / 120.0;
        let flare = me.flaring();
        me.step(
            &Intent::Thumb(Thumb { touching: flare, y: if flare { -1.0 } else { 0.0 }, speed: 300.0 * KT, ..Default::default() }),
            &land,
        );
        // Until they can turn off the runway, those who have landed stand in each other's way.
        assert!(me.rollout.is_some() || !touching(&me.frame(&land)), "{now}: {:?}", me.leg());
        let all = [Some(&me), flight_of(&me, LEAD), flight_of(&me, third)];
        for (i, f) in all.into_iter().flatten().enumerate() {
            if broke[i].is_none() && f.leg() == Leg::Break {
                broke[i] = Some(now);
            }
            if landed[i].is_none() && f.landing().is_some() {
                landed[i] = f.landing();
            }
        }
        if landed.iter().all(Option::is_some) {
            break;
        }
    }
    println!("broke at {broke:?}, landed {landed:?}");
    let at = broke.map(|b| b.expect("broke"));
    assert!(at[0] - at[1] >= 5.0 && at[2] - at[0] >= 4.9 && at[2] - at[1] < 12.0, "{at:?}");
    assert!(landed.iter().all(|l| l.is_some_and(|l| l.grade >= 75)), "{landed:?}");
}
fn facts_on(f: &Flight, land: &dyn Land) -> WingFrame {
    f.frame(land).wing
}
fn flight_of(me: &Flight, id: JetId) -> Option<&Flight> {
    match &me.wing.friend(id)?.body {
        Body::Flight(f) => Some(f),
        Body::Rail(_) | Body::Roll(_) => None,
    }
}

/// Somebody new, with a ring to point and nothing else: he points at the leader and does no more than that.
#[test]
fn a_beginner_who_only_points_is_following_within_a_minute() {
    for law in LAWS {
        for (help, most) in [(Help::All, 60.0), (Help::Brake, 75.0)] {
            let easy = Order::LetCatch { heading: 0.0, height: 2_000.0 };
            let mut f = pair(law, v3(-250.0, -40.0, -1_300.0), 0.2, 360.0, easy, FOLLOW);
            f.wing.help = help;
            let mut took = None;
            for tick in 0..150 * 120 {
                let w = facts(&f);
                let him = f.wing.friends[0].spot().pos;
                // He keeps the leader in the middle, and once he is near, the place, looking on past it.
                let on = f.wing.friends[0].spot().vel.unit() * 350.0;
                let to = if w.distance > 500.0 { him } else { w.place + on } - f.jet.pos;
                let ring = Ring { heading: to.heading(), climb: to.elevation(), power: 0.0, speed: 360.0 * KT, still: 0.0 };
                f.step(&Intent::Ring(ring), &Plain);
                assert!(!touching(&f.frame(&Plain)));
                if took.is_none() && facts(&f).phase == WingPhase::Settled {
                    took = Some(tick as f64 / 120.0);
                }
            }
            println!(
                "{law:?} {help:?}: following after {took:?}, at the end {:?} {:.0} m off",
                facts(&f).phase,
                facts(&f).off.length()
            );
            assert!(took.expect("following") < most && facts(&f).phase == WingPhase::Settled);
        }
    }
}

#[test]
fn whoever_comes_looking_comes_from_behind() {
    let mut f = pair(Handling::Corrected, v3(0.0, 0.0, -9_000.0), 1.0, 300.0, STEADY, ROUTE);
    f.wing.order(LEAD, Order::Find { place: Place { right: 60.0, up: 0.0, ahead: 45.0 } });
    let on = Intent::Lean(Lean { speed: 300.0 * KT, ..Default::default() });
    f.wing.with = None;
    let mut first_seen = None;
    for tick in 0..90 * 120 {
        f.step(&on, &Plain);
        let a = f.frame(&Plain);
        let to = a.others[0].pos - a.player.pos;
        if first_seen.is_none() && to.unit().dot(a.player.vel.unit()) > 0.3 {
            first_seen = Some((tick as f64 / 120.0, to.length()));
        }
    }
    let (when, away) = first_seen.expect("he came by");
    println!("in the window after {when:.0} s, {away:.0} m off");
    assert!(when > 3.0 && away < 220.0);
}

#[test]
fn a_beginner_who_does_nothing_at_all_is_brought_in_behind_him() {
    for intent in [HANDS_OFF, Intent::Thumb(Thumb::default()), Intent::Lean(Lean { speed: 330.0 * KT, ..Default::default() })] {
        let mut f = pair(
            Handling::Corrected,
            v3(180.0, -40.0, -1_500.0),
            0.0,
            330.0,
            Order::LetCatch { heading: 0.0, height: 2_000.0 },
            FOLLOW,
        );
        let took = settle(&mut f, intent, 100.0);
        println!("doing nothing: following after {took:.0} s");
    }
}

/// The player leads: three friends keep their places on him through a turn, and leave together when told.
#[test]
fn others_can_fly_on_the_player_and_leave_all_at_once() {
    let mut f = pair(Handling::Corrected, v3(0.0, 0.0, 0.0), 0.0, 300.0, STEADY, FINGERTIP);
    let places = [FINGERTIP, FINGERTIP.left(), Place { right: 32.0, up: -2.4, ahead: -26.0 }];
    f.wing.friends.clear();
    f.wing.with = None;
    for (i, place) in places.iter().enumerate() {
        let at = f.jet.pos + v3(place.right * 1.5, 0.0, place.ahead - 30.0);
        let body = if i == 0 {
            Body::Flight(Box::new(Flight::begin(Handling::Corrected, at, V3::FORWARD, 300.0 * KT)))
        } else {
            Body::Rail(Rail::new(at, f.jet.vel))
        };
        f.wing.friends.push(Friend::new(JetId(10 + i as u32), body, vec![Order::With { lead: PLAYER, place: *place }]));
    }
    let lean = |right: f64| Intent::Lean(Lean { right, speed: 300.0 * KT, ..Default::default() });
    let mut worst = 0.0f64;
    for tick in 0..70 * 120 {
        f.step(&lean(if (30..50).contains(&(tick / 120)) { 0.4 } else { 0.0 }), &Plain);
        assert!(!touching(&f.frame(&Plain)), "{tick}");
        if tick > 25 * 120 {
            let me = guns_app::wing::Spot::of(&f.jet);
            for (friend, place) in f.wing.friends.iter().zip(&places) {
                worst = worst.max((friend.spot().pos - place.at(&me)).length());
            }
        }
    }
    println!("in their places within {worst:.1} m");
    assert!(worst < 14.0, "{worst}");
    f.wing.order_all(10..13, Order::Go { heading: 90.0, height: 3_000.0, knots: 400.0 });
    for _ in 0..40 * 120 {
        f.step(&lean(0.0), &Plain);
    }
    for w in &f.wing.friends {
        let at = w.spot();
        println!("{:?}: heading {:.0}, {:.0} m up", w.id, at.vel.heading().to_degrees(), at.pos.y);
        assert!((at.vel.heading() - deg(90.0)).abs() < deg(6.0), "{:?} {}", w.id, at.vel.heading());
    }
}

/// A leader who is being followed takes whoever is behind him over a mountain, not into it.
#[test]
fn a_leader_goes_over_the_hills_with_room_for_who_follows() {
    /// A ridge across the way, higher than they start, with a sharp edge and another behind it.
    struct Ridges;
    impl Land for Ridges {
        fn height(&self, _: f64, north: f64) -> f64 {
            [(9_000.0, 2_150.0, 2_500.0), (16_000.0, 2_600.0, 4_000.0)]
                .iter()
                .map(|(at, high, wide)| high * (1.0 - (north - at).abs() / wide).max(0.0))
                .fold(0.0, f64::max)
        }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
            2_600.0
        }
    }
    for order in [Order::LetCatch { heading: 0.0, height: 2_000.0 }, STEADY] {
        let mut f = pair(Handling::Corrected, v3(180.0, -40.0, -1_500.0), 0.0, 330.0, order, FOLLOW);
        let mut nearest = [f64::MAX; 2];
        for _ in 0..150 * 120 {
            f.step(&HANDS_OFF, &Ridges);
            for (least, at) in nearest.iter_mut().zip([f.wing.friends[0].spot().pos, f.jet.pos]) {
                *least = least.min(at.y - Ridges.height(at.x, at.z));
            }
        }
        println!("{order:?}: the leader clears it by {:.0} m, the player by {:.0} m", nearest[0], nearest[1]);
        assert!(nearest[0] > 250.0 && nearest[1] > 170.0, "{nearest:?}");
        assert!(f.frame(&Ridges).wing.phase == WingPhase::Settled && f.jet.pos.z > 16_000.0);
    }
}

/// Following a friend, as the menu begins it, over the real ground of every country, with nobody's hands on
/// anything: he goes over what is there, and ground avoidance has nothing to do.
#[test]
fn following_a_friend_from_the_menu_never_meets_a_mountain() {
    for map in [&maps::CANYON, &maps::ALASKA] {
        let bytes = std::fs::read(format!("{}/../../assets/world/{}", env!("CARGO_MANIFEST_DIR"), map.world)).unwrap();
        let land = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
        for intent in [HANDS_OFF, Intent::Thumb(Thumb::default()), Intent::Lean(Lean { speed: 330.0 * KT, ..Default::default() })]
        {
            let mut f = Flight::behind_a_leader(map, Handling::Corrected);
            let (mut lowest, mut took) = (f64::MAX, None);
            for tick in 0..240 * 120 {
                f.step(&intent, &land);
                let a = f.frame(&land);
                assert!(!a.events.iter().any(|e| matches!(e.kind, EventKind::GcasOn)), "{} after {} s", map.name, tick / 120);
                lowest = lowest.min(a.player.agl);
                if took.is_none() && a.wing.phase == WingPhase::Settled {
                    took = Some(tick / 120);
                }
            }
            println!("{}: following after {took:?} s, never under {lowest:.0} m", map.name);
            assert!(took.is_some_and(|t| t < 90) && lowest > 120.0);
        }
    }
}

/// The whole game as somebody new has it, help and all, with each thing he may hold: he begins behind a friend
/// and touches nothing, or rests a thumb and no more. Then the thumb moves, and he is free to go.
#[test]
fn somebody_new_who_rests_his_hands_is_brought_in_whatever_he_holds() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
    let land = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
    for (device, touching) in
        [(Device::Remote, 1), (Device::Remote, 0), (Device::Keyboard, 0), (Device::Pad, 0), (Device::Touch, 0)]
    {
        let mut app = App::new(Box::new(land.clone()), b"", false);
        let mut time = 0.0;
        let mut fly = |app: &mut App, touching: u32, touch: [f32; 2]| {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: device as u32, touching, touch, ..Default::default() });
        };
        (0..5).for_each(|_| fly(&mut app, touching, [0.0; 2]));
        app.start(Begin::Join);
        let took = (0..90 * 60).find(|_| {
            fly(&mut app, touching, [0.0; 2]);
            app.frame().wing.phase == WingPhase::Settled
        });
        let w = app.frame().wing;
        println!("{device:?}, touching {touching}: {took:?} pictures, {:.0} m off", w.off.length());
        assert!(took.is_some(), "{device:?} touching {touching}: {w:?}");
        (0..30 * 60).for_each(|_| fly(&mut app, touching, [0.0; 2]));
        assert!(app.frame().wing.phase == WingPhase::Settled, "{device:?} {:?}", app.frame().wing);
        if touching == 1 {
            let way = app.frame().player.vel.heading();
            (0..30).for_each(|i| fly(&mut app, 1, [i as f32 / 30.0, 0.0]));
            (0..8 * 60).for_each(|_| fly(&mut app, 1, [1.0, 0.0]));
            let turned = guns_core::math::wrap_pi(app.frame().player.vel.heading() - way);
            assert!(turned > deg(18.0), "he may leave: {turned}");
        }
    }
}
