//! Read-only measurement audit of the F-15EX, Pickup Truck, Tow Tug, and Quadcopter against published figures.
//! Measures and prints exact model values without modifying any vehicle physics.

use guns_core::math::{G0, cos, sin, wrap_pi};
use guns_core::units::{FT, KT, LBF, deg, to_deg, to_kt};
use guns_core::{DT, V3, v3};

const MPH: f64 = 0.44704;
use guns_flight::car::makes::{PICKUP, TUG};
use guns_flight::car::{Car, Footing, Pedals};
use guns_flight::frame::F15;
use guns_flight::quad::{Ask, Quad};
use guns_flight::{Atmosphere, Handling, Jet, Pilot, Power, Start, Stick, f22};

fn flat(_: f64, _: f64) -> Footing {
    Footing::paved(0.0, V3::UP)
}

#[test]
fn audit_f15_cars_and_quad() {
    // 1. F-15EX (Handling::Corrected, default)
    let sl = Atmosphere::Standard.at(0.0);
    let fl400 = Atmosphere::Standard.at(40_000.0 * FT);
    let fl100 = Atmosphere::Standard.at(10_000.0 * FT);

    let f15_dry_sl_lbf = Handling::Corrected.thrust(&F15, 1.0, 0.0, &sl) / LBF;
    let f15_wet_sl_lbf = Handling::Corrected.thrust(&F15, f22::LEVER_MAX, 0.0, &sl) / LBF;

    let max_mach_at = |air: &guns_flight::Air, lever: f64| -> f64 {
        let mut best = 0.0f64;
        for m in 30..280 {
            let mach = f64::from(m) * 0.01;
            let v = mach * air.sound;
            let q = 0.5 * air.density * v * v;
            let cl = (F15.fighting_kg() * G0) / (q * F15.wing_area);
            let alpha = Handling::Corrected.alpha_for(cl, 0.0);
            let drag = q * F15.wing_area * Handling::Corrected.cd(alpha, mach, 0.0);
            let thrust = Handling::Corrected.thrust(&F15, lever, mach, air) * cos(alpha);
            if thrust >= drag {
                best = mach;
            }
        }
        best
    };
    let f15_sl_dry_m = max_mach_at(&sl, 1.0);
    let f15_sl_wet_m = max_mach_at(&sl, f22::LEVER_MAX);
    let f15_sl_wet_kt = to_kt(f15_sl_wet_m * sl.sound);
    let f15_40k_dry_m = max_mach_at(&fl400, 1.0);
    let f15_40k_wet_m = max_mach_at(&fl400, f22::LEVER_MAX);

    // F-15EX clean 1g stall speed at sea level (fighting weight)
    let f15_vs_kt = to_kt((2.0 * F15.fighting_kg() * G0 / (sl.density * F15.wing_area * Handling::Corrected.cl_max(0.0))).sqrt());

    // F-15EX roll rate at 350 kt, 10,000 ft
    let mut jet = Jet::new(
        Start { pos: v3(0.0, 10_000.0 * FT, 0.0), vel: V3::FORWARD * (350.0 * KT), bank: 0.0, mass: F15.fighting_kg(), lever: 1.0 },
        V3::ZERO,
        Atmosphere::Standard,
        Handling::Corrected,
    );
    let mut pilot = Pilot::default();
    let mut f15_roll_deg_s = 0.0f64;
    for _ in 0..180 {
        let cmd = pilot.command(&Stick { roll: 1.0, power: Power::Lever(1.0), ..Default::default() }, &jet);
        jet.step(&cmd, |_| V3::ZERO);
        f15_roll_deg_s = f15_roll_deg_s.max(to_deg(jet.rates.x).abs());
    }

    // F-15EX max sustained turn rate and G at 10,000 ft, full burner
    let mut f15_sust_rate = 0.0f64;
    let mut f15_sust_g = 0.0f64;
    for m in 40..150 {
        let mach = f64::from(m) * 0.01;
        let v = mach * fl100.sound;
        let qs = 0.5 * fl100.density * v * v * F15.wing_area;
        for i in 1..320 {
            let alpha = deg(f64::from(i) * 0.1);
            let thrust = Handling::Corrected.thrust(&F15, f22::LEVER_MAX, mach, &fl100);
            let lift = qs * Handling::Corrected.cl(alpha, 0.0) + thrust * sin(alpha);
            let g = lift / (F15.fighting_kg() * G0);
            if (1.0..=9.0).contains(&g) && thrust * cos(alpha) >= qs * Handling::Corrected.cd(alpha, mach, 0.0) {
                f15_sust_rate = f15_sust_rate.max(to_deg((g * g - 1.0).sqrt() * G0 / v));
                f15_sust_g = f15_sust_g.max(g);
            }
        }
    }

    // 2. Pickup Truck ("THE TRUCK")
    let mut truck = Car::new(&PICKUP, [0.0; 2], 0.0, 0.0);
    let mut t_0_60 = None;
    for i in 0..120 * 35 {
        truck.step(&Pedals { go: 1.0, ..Default::default() }, &flat);
        if t_0_60.is_none() && truck.speed() >= 60.0 * MPH {
            t_0_60 = Some(f64::from(i) * DT);
        }
    }
    let truck_top_mph = truck.speed() / MPH;

    // 60-0 mph braking distance
    let mut truck_b = Car::new(&PICKUP, [0.0; 2], 0.0, 0.0);
    truck_b.vel = V3::FORWARD * (60.0 * MPH);
    let z0 = truck_b.pos.z;
    for _ in 0..120 * 10 {
        truck_b.step(&Pedals { go: -1.0, ..Default::default() }, &flat);
        if truck_b.speed() <= 0.05 {
            break;
        }
    }
    let truck_60_0_ft = (truck_b.pos.z - z0) / FT;

    // Steady-state lateral G on skidpad (sweep speed/throttle with full/moderate steer)
    let mut truck_max_lat_g = 0.0f64;
    for go_cmd in [0.25, 0.40, 0.60, 0.80, 1.0] {
        for steer_cmd in [0.4, 0.7, 1.0] {
            let mut c = Car::new(&PICKUP, [0.0; 2], 0.0, 0.0);
            let mut prev_hdg = 0.0;
            for i in 0..120 * 12 {
                c.step(&Pedals { go: go_cmd, steer: steer_cmd, ..Default::default() }, &flat);
                let hdg = c.vel.flat().heading();
                if i > 120 * 6 && c.vel.length() > 5.0 {
                    let omega = wrap_pi(hdg - prev_hdg).abs() / DT;
                    let lat_g = c.vel.flat().length() * omega / G0;
                    truck_max_lat_g = truck_max_lat_g.max(lat_g);
                }
                prev_hdg = hdg;
            }
        }
    }

    // Low-speed turning circle diameter
    let turning_circle = |make: &'static guns_flight::car::Make| -> f64 {
        let mut c = Car::new(make, [0.0; 2], 0.0, 0.0);
        let mut turned = 0.0;
        let mut dist = 0.0;
        let mut was = 0.0;
        for _ in 0..120 * 25 {
            let throttle = if c.speed() < 3.0 { 0.25 } else { 0.04 };
            c.step(&Pedals { go: throttle, steer: 1.0, ..Default::default() }, &flat);
            let h = c.att.heading_pitch_bank().0;
            turned += wrap_pi(h - was).abs();
            was = h;
            dist += c.vel.flat().length() * DT;
        }
        2.0 * dist / turned.max(1e-6)
    };
    let truck_circle_m = turning_circle(&PICKUP);
    let tug_circle_m = turning_circle(&TUG);

    // 3. Tow Tug ("THE TUG")
    let mut tug = Car::new(&TUG, [0.0; 2], 0.0, 0.0);
    for _ in 0..120 * 20 {
        tug.step(&Pedals { go: 1.0, ..Default::default() }, &flat);
    }
    let tug_top_mph = tug.speed() / MPH;

    // 4. Quadcopter Drone
    let mut q_go = Quad::hovering(v3(0.0, 20.0, 0.0), 0.0);
    for _ in 0..120 * 6 {
        q_go.step(&Ask::Go { right: 0.0, ahead: 1.0, climb: 0.0, turn: 0.0 }, V3::ZERO, 20.0);
    }
    let quad_go_ms = q_go.vel.flat().length();

    let mut q_up = Quad::hovering(v3(0.0, 20.0, 0.0), 0.0);
    for _ in 0..120 * 4 {
        q_up.step(&Ask::Rates { roll: 0.0, pitch: 0.0, turn: 0.0, thrust: 1.0 }, V3::ZERO, 20.0);
    }
    let quad_rates_up_ms = q_up.vel.y;

    println!("=== VEHICLE AUDIT MEASUREMENTS ===");
    println!("F-15EX SL static thrust: dry {f15_dry_sl_lbf:.0} lbf, wet {f15_wet_sl_lbf:.0} lbf");
    println!("F-15EX SL max Mach: dry {f15_sl_dry_m:.2}, wet {f15_sl_wet_m:.2} ({f15_sl_wet_kt:.0} kt)");
    println!("F-15EX 40k ft max Mach: dry (supercruise) {f15_40k_dry_m:.2}, wet {f15_40k_wet_m:.2}");
    println!("F-15EX clean 1g stall SL: {f15_vs_kt:.1} kt");
    println!("F-15EX roll rate (350 kt, 10k ft): {f15_roll_deg_s:.1} deg/s");
    println!("F-15EX sustained turn (10k ft, burner): {f15_sust_rate:.1} deg/s, max sust G {f15_sust_g:.2} G");
    println!("PICKUP 0-60 mph: {:?} s, top speed: {truck_top_mph:.1} mph", t_0_60);
    println!("PICKUP 60-0 mph braking: {truck_60_0_ft:.1} ft ({:.1} m)", truck_60_0_ft * FT);
    println!("PICKUP max steady skidpad lateral G: {truck_max_lat_g:.2} G");
    println!("PICKUP low-speed turning circle: {truck_circle_m:.1} m ({:.1} ft)", truck_circle_m / FT);
    println!("TUG top speed: {tug_top_mph:.1} mph, 4WS turning radius: {:.2} m (circle {tug_circle_m:.2} m)", 0.5 * tug_circle_m);
    println!("QUAD Go max horiz: {quad_go_ms:.1} m/s, Rates full-thrust climb: {quad_rates_up_ms:.1} m/s");
}
