//! Everybody else in the air over Alaska, over the real ground.

use guns_core::units::{FT, KT};
use guns_core::{JetFrame, V3, v3};
use guns_life::{Country, Cover, Shape, Sky};
use guns_world::towns::{Build, Towns};
use guns_world::{Ground, Pack};
use std::sync::OnceLock;

struct Alaska(Ground);
impl Country for Alaska {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.0.height(east, north)
    }
    fn cover(&self, _: f64, _: f64) -> Cover {
        Cover::default()
    }
}

fn land() -> &'static Alaska {
    static LAND: OnceLock<Alaska> = OnceLock::new();
    LAND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        Alaska(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    })
}
fn over(at: &V3) -> f64 {
    at.y - land().height(at.x, at.z)
}

fn far_away() -> JetFrame {
    JetFrame { pos: v3(0.0, 15_000.0, 0.0), alive: false, ..Default::default() }
}
fn jet(pos: V3, vel: V3) -> JetFrame {
    JetFrame { pos, vel, tas: vel.length(), alive: true, ..Default::default() }
}

/// An hour of it with nobody watching.
#[test]
fn nobody_flies_into_the_ground_or_each_other() {
    let mut sky = Sky::alaska(land(), 5);
    let mut nearest = (f64::MAX, String::new());
    let mut most = 0;
    for second in 0..3_600 {
        let time = f64::from(second);
        sky.step(&far_away(), time, land());
        let now: Vec<_> = sky.airborne(time).collect();
        for (shape, at, vel) in &now {
            let over = over(at);
            assert!(over > -3.0 && vel.length() < 200.0, "{shape:?} {over:.0} m over the ground at {at:?}, {time}");
            // Anybody who is not on the way down or up has room under him.
            let level = vel.y.abs() < 0.3 && vel.length() > 33.0 && over > 3.0;
            assert!(!level || over > 40.0, "{shape:?} {over:.0} m over the ground at {at:?}, {time}");
        }
        for (k, (a, p, _)) in now.iter().enumerate().filter(|(_, a)| over(&a.1) > 15.0) {
            for (b, q, _) in now[k + 1..].iter().filter(|o| over(&o.1) > 15.0) {
                // Three times as much on the level as in height.
                let gap = ((*p - *q).flat().length_sq() + 9.0 * (p.y - q.y) * (p.y - q.y)).sqrt();
                if gap < nearest.0 {
                    nearest = (gap, format!("{a:?} and {b:?} at {p:?}, {time}"));
                }
            }
        }
        most = most.max(now.len());
    }
    println!("{most} up at once, nearest {:.0} m: {}", nearest.0, nearest.1);
    assert!((20..40).contains(&most) && nearest.0 > 250.0, "{nearest:?}");
}

/// The map says who is tied down and where. Whoever moves on the ground or the water keeps clear of them, and of every roof.
#[test]
fn nobody_taxis_through_anybody() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwt")).unwrap();
    let towns = Towns::read(&bytes).unwrap();
    let mut sky = Sky::alaska(land(), 5);
    let mut hits = std::collections::BTreeMap::new();
    for half in 0..7_200 {
        let time = f64::from(half) * 0.5;
        sky.step(&far_away(), time, land());
        for (shape, at, _) in sky.airborne(time).filter(|a| over(&a.1) < 40.0) {
            for b in towns.near([at.x, at.z], 90.0).filter(|b| !matches!(b.build, Build::Fence | Build::Pier) && f64::from(b.height).max(4.0) + 2.0 > over(&at)) {
                let gap = v3(f64::from(b.at[0]) - at.x, 0.0, f64::from(b.at[1]) - at.z).length();
                let room = shape.reach() + 0.5 * f64::from(if b.build.is_aircraft() { b.length.max(b.width) } else { b.length.min(b.width) });
                if gap < room {
                    let worst = hits.entry((format!("{shape:?} {:?}", b.build), b.at.map(|v| v as i32))).or_insert(f64::MAX);
                    *worst = worst.min(gap - room);
                }
            }
        }
    }
    assert!(hits.is_empty(), "{hits:#?}");
}

/// There is always a big one on the way down to Anchorage, and they keep their distance.
#[test]
fn a_heavy_is_always_on_final() {
    let mut sky = Sky::alaska(land(), 5);
    let heavy = |s: Shape| matches!(s, Shape::Jumbo | Shape::Widebody);
    for minute in 0..60 {
        let time = f64::from(minute) * 60.0 + 7.0;
        sky.step(&far_away(), time, land());
        let on_final = |at: &V3| (at.z + 15_300.0).abs() < 400.0 && at.x < -48_500.0 && at.y > 50.0;
        let mut line: Vec<V3> = sky.airborne(time).filter(|(s, at, _)| heavy(*s) && on_final(at)).map(|a| a.1).collect();
        line.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert!(!line.is_empty(), "minute {minute}");
        assert!(line.windows(2).all(|w| w[1].x - w[0].x > 6_000.0), "{line:?}");
        // Three degrees all the way.
        for at in line.iter().filter(|at| (-64_000.0..-50_000.0).contains(&at.x)) {
            let slope = (at.y - 32.4) / (-47_660.0 - at.x);
            assert!((slope - 0.0524).abs() < 0.002, "{slope}");
        }
    }
}

/// Whoever is aimed at gets out of the way in time.
#[test]
fn they_give_way() {
    let (mut worst, mut tries) = (f64::MAX, 0);
    let mut sky = Sky::alaska(land(), 5);
    for (n, knots) in [(0, 150.0), (1, 300.0), (2, 420.0), (3, 550.0)] {
        for from in 0..8 {
            for which in [Shape::Lightplane, Shape::Cub, Shape::FloatPlane, Shape::Glider, Shape::Rotorcraft, Shape::Jumbo, Shape::Commuter] {
                // Somewhere well off the ground.
                let meet = (200..3_000).map(|s| f64::from(s * 3 + n + from)).find_map(|time| {
                    sky.restart();
                    sky.step(&far_away(), time, land());
                    let all: Vec<_> = sky.airborne(time).filter(|(s, at, v)| *s == which && over(at) > 75.0 && v.length() > 15.0).collect();
                    all.get(from as usize % all.len().max(1)).map(|a| (time, a.1, a.2))
                });
                let Some((time, at, his)) = meet else { continue };
                let vel = V3::from_heading(his.heading() + f64::from(from) * core::f64::consts::TAU / 8.0, 0.0) * (knots * KT);
                let begins = time - 30.0;
                sky.restart();
                let mut near = f64::MAX;
                let mut who = String::new();
                for tick in 0..45 * 20 {
                    let t = begins + f64::from(tick) / 20.0;
                    let pos = at + vel * (t - time);
                    sky.step(&jet(pos, vel), t, land());
                    for (s, p, _) in sky.airborne(t).filter(|(_, p, _)| over(p) > 60.0) {
                        if (p - pos).length() < near {
                            near = (p - pos).length();
                            who = format!("{s:?} {:.0} s before, {:.0} m up, he is {:?} from him", time - t, over(&p), p - pos);
                        }
                    }
                }
                tries += 1;
                if near < worst {
                    worst = near;
                    println!("{which:?} from {} degrees at {knots} knots: {near:.0} m, {who}", from * 45);
                }
            }
        }
    }
    println!("{tries} tries, never nearer than {worst:.0} m");
    assert!(tries > 150 && worst > 120.0, "{worst}");
}

/// A jet that takes off from Elmendorf finds nobody coming out of Anchorage across its way.
#[test]
fn the_tower_holds_them() {
    let mut sky = Sky::alaska(land(), 5);
    let mut leaving = |player: JetFrame| {
        sky.restart();
        let mut seen = 0;
        for second in 0..1_800 {
            let time = f64::from(second);
            sky.step(&player, time, land());
            let across = |p: V3, v: V3| p.y > 60.0 && v.y > 1.0 && (-48_500.0..-46_000.0).contains(&p.x) && (-13_000.0..-5_000.0).contains(&p.z);
            // Those who had gone already are gone by then.
            seen += usize::from(second > 400 && sky.airborne(time).any(|(_, p, v)| across(p, v)));
        }
        seen
    };
    assert_eq!(leaving(jet(v3(-40_000.0, 300.0, -7_000.0), v3(1.0, 0.0, 0.0))), 0);
    assert!(leaving(far_away()) > 100);
}

/// Somebody who comes to land at Palmer has the runway to himself: the one in the circuit goes round over it.
#[test]
fn the_circuit_stays_up_while_the_player_lands() {
    let mut sky = Sky::alaska(land(), 5);
    let player = jet(v3(6_500.0, 150.0, 31_800.0), V3::ZERO);
    let mut lowest = f64::MAX;
    for second in 0..900 {
        let time = f64::from(second);
        sky.step(&player, time, land());
        if second > 120 {
            let above = sky.airborne(time).filter(|(s, p, _)| *s == Shape::Lightplane && (p.x - 3_320.0).abs() < 120.0 && (p.z - 31_800.0).abs() < 1_200.0).map(|(_, p, _)| p.y - 75.9);
            lowest = above.fold(lowest, f64::min);
        }
    }
    println!("never lower than {:.0} ft over the runway", lowest / FT);
    assert!(lowest > 200.0 && lowest < 1_000.0, "{lowest}");
}

#[test]
fn the_same_flight_meets_the_same_people() {
    let fly = || {
        let mut sky = Sky::alaska(land(), 5);
        for tick in 0..120 * 60 {
            let time = f64::from(tick) / 120.0;
            sky.step(&jet(v3(-37_000.0 + 150.0 * time, 600.0, -10_500.0), v3(150.0, 0.0, 0.0)), time, land());
        }
        sky.airborne(60.0).map(|a| a.1).collect::<Vec<_>>()
    };
    assert_eq!(fly(), fly());
}

/// A mission may have a piece of the sky to itself, and nobody flies by eye in cloud, in the dark or off a frozen lake.
#[test]
fn some_stay_at_home() {
    let mut sky = Sky::alaska(land(), 5);
    let count = |sky: &mut Sky| {
        let mut most = std::collections::BTreeMap::new();
        for minute in 0..60 {
            let time = f64::from(minute) * 60.0;
            sky.step(&far_away(), time, land());
            for (shape, at, _) in sky.airborne(time) {
                assert!(!sky.closed.iter().any(|([e, n], reach)| (at - v3(*e, at.y, *n)).length() < *reach) || at.y > 200.0 && matches!(shape, Shape::Jumbo | Shape::Widebody | Shape::Airliner | Shape::Commuter), "{shape:?}");
                *most.entry(format!("{shape:?}")).or_insert(0) += 1;
            }
        }
        most
    };
    let usual = count(&mut sky);
    assert!(["Jumbo", "Widebody", "Airliner", "Commuter", "FloatPlane", "Lightplane", "Cub", "Glider", "Rotorcraft"].iter().all(|s| usual.contains_key(*s)), "{usual:?}");
    // An air show at Palmer.
    sky.closed = vec![([1_794.0, 30_282.0], 15_000.0)];
    assert!(!count(&mut sky).contains_key("Glider"));
    sky.closed.clear();
    sky.winter = true;
    let winter = count(&mut sky);
    assert!(!winter.contains_key("FloatPlane") && winter.contains_key("Lightplane"));
    (sky.winter, sky.dark) = (false, true);
    assert!(count(&mut sky).keys().all(|s| ["Jumbo", "Widebody", "Airliner", "Commuter"].contains(&s.as_str())));
    (sky.dark, sky.ceiling) = (false, 500.0);
    assert!(sky.airborne(600.0).all(|(s, at, _)| at.y < 500.0 || matches!(s, Shape::Jumbo | Shape::Widebody | Shape::Airliner | Shape::Commuter)));
}
