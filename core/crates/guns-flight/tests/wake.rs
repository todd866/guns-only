//! The air behind somebody, against what NASA measured with two F/A-18s: NASA/TM-2002-210732.

use guns_core::{DT, V3, v3};
use guns_flight::frame::F15;
use guns_flight::{Atmosphere, Handling, Jet, Outside, Start, Wake, f22, steady_wind};

const SPAN: f64 = F15.span;
const FT: f64 = 0.3048;

/// Mach 0.56 at 25,000 ft, and each lifting its own weight.
fn jet(pos: V3) -> Jet {
    let start = Start { pos, vel: V3::FORWARD * 173.0, bank: 0.0, mass: F15.fighting_kg(), lever: 0.8 };
    Jet::new(start, V3::ZERO, Atmosphere::Standard, Handling::Corrected)
}

/// `apart` is the room between the wing tips in spans, less than nothing when they overlap. `behind` is from tail to
/// nose, feet.
fn beside(apart: f64, up: f64, behind: f64) -> (Outside, Jet) {
    let mut wake = Wake::default();
    let mut lead = jet(v3(0.0, 25_000.0 * FT, 0.0));
    for _ in 0..240 {
        wake.leave(&lead, 0.0);
        lead.pos += (lead.vel + steady_wind(lead.pos)) * DT;
    }
    wake.leave(&lead, 0.0);
    let me = jet(lead.pos + v3((1.0 + apart) * SPAN, up * SPAN, -(18.9 + behind * FT)));
    (wake.on(&me), me)
}

#[test]
fn it_rolls_and_pulls_as_measured() {
    for behind in [20.0, 55.0, 110.0] {
        let row: Vec<(f64, f64, f64, f64)> = (-50..=50)
            .map(|i| f64::from(i) / 100.0)
            .map(|y| {
                let (o, me) = beside(y, 0.0, behind);
                let force = me.dynamic_pressure() * F15.wing_area;
                let stick = o.moment.x / (force * SPAN * f22::CL_AILERON * f22::AILERON_MAX);
                let drag = force * me.law.cd(me.alpha(), me.mach(), 0.0);
                (y, stick, -o.force.z / drag, o.moment.z / (force * SPAN))
            })
            .collect();
        for (y, stick, drag, yaw) in row.iter().step_by(5) {
            println!("{behind:4} ft: {y:5.2} b: stick {:5.1}%  drag {:5.1}%  yaw {yaw:8.5}", 100.0 * stick, 100.0 * drag);
        }
        let most = row.iter().filter(|r| r.0 > -0.3).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let turns = row.iter().rev().find(|r| r.0 < most.0 && r.1 < 0.0).unwrap();
        let least = row.iter().min_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        // Measured: most at 13% overlap, over at 25%, under 15% of the stick, and a drag a fifth lower there.
        assert!((most.0 + 0.13).abs() < 0.06 && (turns.0 + 0.25).abs() < 0.06, "{most:?} {turns:?}");
        assert!((0.08..0.19).contains(&most.1), "{most:?}");
        let there = row.iter().find(|r| (r.0 + 0.13).abs() < 0.006).unwrap();
        assert!((-0.27..-0.14).contains(&there.2) && there.3 > 0.0, "{there:?}");
        println!("most roll {:.0}% at {:.2}, turns over at {:.2}, least drag {:.0}% at {:.2}", 100.0 * most.1, most.0, turns.0, 100.0 * least.2, least.0);
    }
}

#[test]
fn it_dies_away_and_leaves_alone_whoever_is_not_in_it() {
    let far = |up: f64, side: f64| beside(side, up, 40.0).0;
    assert!(far(3.0, 0.0).moment.length() < 0.1 * far(0.0, -0.1).moment.length());
    assert_eq!(far(4.0, 0.0), Outside::default());
    // Between the two it presses him down.
    assert!(far(0.0, -1.0).force.y < -0.05 * F15.fighting_kg() * 9.8, "{:?}", far(0.0, -1.0));
}

/// Two miles out behind somebody who is landing it has sunk under the path and run out to the sides.
#[test]
fn near_the_ground_it_parts_and_leaves_the_middle_clear() {
    let after = |seconds: f64| {
        let mut wake = Wake::default();
        let mut lead = jet(v3(0.0, 40.0, 0.0));
        lead.vel = V3::FORWARD * 80.0;
        lead.velocity_in_air = lead.vel;
        let start = lead.pos;
        for i in 0..(seconds / DT) as u32 {
            wake.leave(&lead, 0.0);
            // Past the place where it is met, and then stay up out of the way.
            if i < 2_000 {
                lead.pos += lead.vel * DT;
            }
        }
        let mut me = jet(start + V3::FORWARD * 200.0 + steady_wind(start) * (seconds - 2.5));
        (me.vel, me.velocity_in_air) = (lead.vel, lead.vel);
        me.pos.y = 40.0;
        wake.on(&me)
    };
    let (soon, later) = (after(4.0), after(24.0));
    println!("after four seconds {soon:?}\nafter twenty-four {later:?}");
    assert!(soon.force.y < -0.10 * F15.fighting_kg() * 9.8 && later.force.length() < 0.12 * soon.force.length(), "{soon:?} {later:?}");
}
