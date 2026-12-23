//! Flying with others: joining, staying, never touching, and a sky full of them.

use guns_app::flight::{Begin, Flight, Intent, PLAYER};
use guns_app::help::{Lean, Ring};
use guns_app::runway::Runway;
use guns_app::thumb::Thumb;
use guns_app::wing::{Spot, touch, Body, FINGERTIP, FOLLOW, Friend, Order, Place, ROUTE, Rail, Wing};

use guns_app::{App, Land, Plain};
use guns_core::frame::{Leg, WingFrame, WingPhase};
use guns_core::units::{KT, deg};
use guns_core::{Controls, Device, DeviceInput, EventKind, Frame, JetId, V3, v3};
use guns_flight::Handling;
use guns_render::guns_world::{Ground, Pack, maps};
use std::sync::Arc;

const LAWS: [Handling; 2] = [Handling::Original, Handling::Corrected];
const LEAD: JetId = JetId(2);
const HANDS_OFF: Intent = Intent::Hands(Controls {
    wheels_free: false,
    brake_free: true,
    feet: 0.0,
    unhelped: false,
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

fn touching(a: &Frame) -> bool {
    let me = (a.player.pos, a.player.att);
    a.others.iter().any(|o| touch::room(me, (o.pos, o.att)) < 0.0)
}
/// Pointing at the circle, and nothing more.
fn at_the_circle(f: &Flight) -> Intent {
    let cue = facts(f).cue;
    let to = if cue == V3::ZERO { f.jet.vel } else { cue };
    Intent::Ring(Ring { heading: to.heading(), climb: to.elevation(), power: 0.0, speed: 330.0 * KT })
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
    run(&mut f, 420, away);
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
    for tick in 0..270 * 120 {
        let now = tick as f64 / 120.0;
        let w = me.frame(&land).wing;
        let leg = me.leg();
        // Fifteen seconds after him.
        let go = w.since.is_some_and(|t| t >= 15.0);
        if go && rolled.is_none() {
            rolled = Some(now);
        }
        let lift = leg == Leg::Rotate;
        let up = leg == Leg::None && me.rollout.is_none() && w.distance < 4_000.0;
        me.step(
            &if up { at_the_circle(&me) } else { Intent::Thumb(Thumb {
                go,
                touching: lift,
                y: if lift { -0.6 } else { 0.0 },
                speed: 300.0 * KT,
                ..Default::default()
            }) },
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
    assert!(took.expect("joined") < 260.0);

    // Home together, all on the side away from the turn. He breaks, the player five seconds after him, and
    // the third five seconds after that.
    let outside = Place { right: 100.0, up: -6.0, ahead: -80.0 };
    me.wing.order(third, Order::Follow { lead: LEAD, place: outside, after: 10.0 });
    for _ in 0..40 * 120 {
        me.step(&at_the_circle(&me), &land);
        assert!(!touching(&me.frame(&land)));
    }
    me.wing.order(LEAD, Order::Overhead);
    me.follow_home(5.0);
    let (mut broke, mut landed) = ([None; 3], [None; 3]);
    for tick in 0..700 * 120 {
        let now = tick as f64 / 120.0;
        let flare = me.flaring();
        // Beside him until it is time to break, and then round and down.
        let out = me.leg() == Leg::None && me.rollout.is_none();
        me.step(
            &if out { at_the_circle(&me) } else { Intent::Thumb(Thumb { touching: flare, y: if flare { -1.0 } else { 0.0 }, speed: 300.0 * KT, ..Default::default() }) },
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
        {
            let easy = Order::Go { heading: 0.0, height: 2_000.0, knots: 300.0 };
            let mut f = pair(law, v3(-250.0, -40.0, -1_300.0), 0.2, 360.0, easy, FOLLOW);
            let mut took = None;
            for tick in 0..150 * 120 {
                let w = facts(&f);
                let him = f.wing.friends[0].spot().pos;
                // He keeps the leader in the middle, and once he is near, the place, looking on past it.
                let on = f.wing.friends[0].spot().vel.unit() * 350.0;
                let to = if w.distance > 500.0 { him } else { w.place + on } - f.jet.pos;
                let ring = Ring { heading: to.heading(), climb: to.elevation(), power: 0.0, speed: 360.0 * KT };
                f.step(&Intent::Ring(ring), &Plain);
                assert!(!touching(&f.frame(&Plain)));
                if took.is_none() && facts(&f).phase == WingPhase::Settled {
                    took = Some(tick as f64 / 120.0);
                }
            }
            println!(
                "{law:?}: following after {took:?}, at the end {:?} {:.0} m off",
                facts(&f).phase,
                facts(&f).off.length()
            );
            assert!(took.expect("following") < 100.0 && facts(&f).phase == WingPhase::Settled);
        }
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
    for order in [Order::Go { heading: 0.0, height: 2_000.0, knots: 300.0 }, STEADY] {
        let mut f = pair(Handling::Corrected, v3(180.0, -40.0, -1_500.0), 0.0, 330.0, order, FOLLOW);
        let mut nearest = [f64::MAX; 2];
        for _ in 0..150 * 120 {
            f.step(&at_the_circle(&f), &Ridges);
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
        {
            let mut f = Flight::behind_a_leader(map, Handling::Corrected);
            let (mut lowest, mut took) = (f64::MAX, None);
            for tick in 0..240 * 120 {
                f.step(&at_the_circle(&f), &land);
                let a = f.frame(&land);
                assert!(!a.events.iter().any(|e| matches!(e.kind, EventKind::GcasOn)), "{} after {} s", map.name, tick / 120);
                lowest = lowest.min(a.player.agl);
                if took.is_none() && a.wing.phase == WingPhase::Settled {
                    took = Some(tick / 120);
                }
            }
            println!("{}: following after {took:?} s, never under {lowest:.0} m", map.name);
            assert!(took.is_some_and(|t| t < 150) && lowest > 120.0);
        }
    }
}


/// Whoever goes to find somebody flies all the way there, turns round if he has to, and arrives beside him.
#[test]
fn whoever_comes_looking_really_flies_there() {
    for (from, heading) in [(v3(0.0, 0.0, -9_000.0), 1.0), (v3(6_000.0, 500.0, 2_000.0), 3.0)] {
        let mut f = pair(Handling::Corrected, from, heading, 300.0, STEADY, ROUTE);
        let place = Place { right: 60.0, up: 0.0, ahead: 20.0 };
        f.wing.with = None;
        f.wing.order(LEAD, Order::Find { place });
        let on = Intent::Lean(Lean { speed: 300.0 * KT, ..Default::default() });
        let (mut was, mut there) = (f.wing.friends[0].spot(), None);
        for tick in 0..300 * 120 {
            f.step(&on, &Plain);
            let now = f.wing.friends[0].spot();
            assert!((now.pos - was.pos).length() < was.vel.length() / 120.0 * 1.05 + 0.02, "he was moved");
            assert!(!touching(&f.frame(&Plain)));
            was = now;
            if there.is_none() && (place.at(&Spot::of(&f.jet)) - now.pos).length() < 15.0 {
                there = Some(tick / 120);
            }
        }
        println!("from {from:?} he was there after {there:?} s");
        assert!(there.is_some_and(|t| t > 40));
    }
}

/// The whole game as somebody new has it, with each thing he may hold, easy flying or not. He who follows the circle
/// is behind his friend in two minutes; he who touches nothing is not put there.
#[test]
fn nobody_is_carried_into_place() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
    let land = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut app = App::new(Box::new(land.clone()), b"begun yes", false);
        app.start(Begin::Join);
        let mut time = 0.0;
        for _ in 0..90 * 60 {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: device as u32, ..Default::default() });
        }
        let w = app.frame().wing;
        println!("{device:?}: {:?}, {:.0} m off", w.phase, w.off.length());
        assert!(w.phase != WingPhase::Settled, "{device:?}");
    }
}
