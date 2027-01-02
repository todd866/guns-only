//! Play tests for the firefighting drone flock:
//! 1. A child with one thumb points at the fire and presses; height clears ground and roofs; returns to truck.
//! 2. Flying straight into flames: updraught throws and tips the drone before its computer catches itself;
//!    staying too close blinks lamps, then turns away, goes home, and sulks for 10 s (never destroyed).
//! 3. The line alone against the shed: five good rounds of six bags put a small fire out, and a big one only slows.
//! 4. Heat view finds the coals that plain sight does not (glowing coals with zero flame under smoke).
//! 5. Hose drone pulls a 40 m sagging, swinging line, pulls back at its end, sprays 4 L/s into roof holes,
//!    and leans against the push of the water.
//! 6. Cold batteries last ~90 s, shift the lamp ring from white to amber, and swap in the same breath from the roof.

use super::*;
use crate::blaze::{Blaze, Outcome, Site};
use crate::Plain;
use guns_core::math::atan2;
use guns_core::{DT, Device, DeviceInput, V3, button, v3};
use guns_render::guns_life::fire::{Air, Tuning};

fn cold_air() -> Air {
    Air { wind: v3(3.0, 0.0, 1.5), cold: -8.0, drought: 0.3 }
}

fn calm_air() -> Air {
    Air { wind: v3(1.5, 0.0, 0.5), cold: -6.0, drought: 0.25 }
}

fn tick_all(flock: &mut Flock, blaze: &mut Blaze, seconds: f64) {
    let steps = (seconds / DT).round() as usize;
    for _ in 0..steps {
        flock.step(blaze, &Plain);
        blaze.step(&Plain);
    }
}

#[test]
fn child_with_one_thumb_flies_over_shed_drops_and_returns_to_truck() {
    let mut blaze = Blaze::begin(Site::Shed, 7, &Plain, cold_air(), Tuning::default());
    let middle = blaze.middle();
    let truck = middle + v3(-26.0, 0.0, -24.0);
    let roof = v3(truck.x, Plain.height(truck.x, truck.z) + 2.2, truck.z);
    let heading = atan2(middle.x - truck.x, middle.z - truck.z);
    assert!(Flock::can_launch(truck, 0.0, &blaze), "parked within 60 m");
    assert!(!Flock::can_launch(middle + v3(80.0, 0.0, 0.0), 0.0, &blaze), "too far");

    let mut flock = Flock::launch(roof, heading);
    flock.device = Device::Remote;
    let shed_ridge = blaze.fire.houses()[0].at.y + blaze.fire.houses()[0].height;

    // One thumb pushes forward on the ring toward the fire for 6 seconds.
    let push_ahead = DeviceInput {
        device: Device::Remote as u32,
        left: [0.0, 0.85],
        touching: crate::remote::TURNED,
        ..Default::default()
    };
    let mut min_over_roof = f64::MAX;
    for step in 0..(7.0 / DT) as usize {
        if step % 2 == 0 {
            flock.read(&push_ahead, &blaze, 1920.0, 1.0 / 60.0);
        }
        flock.step(&mut blaze, &Plain);
        blaze.step(&Plain);
        if (flock.scout.quad.pos - middle).flat().length() < 5.0 {
            min_over_roof = min_over_roof.min(flock.scout.quad.pos.y - shed_ridge);
        }
    }
    let dist_after = (flock.scout.quad.pos - middle).flat().length();
    assert!(dist_after < 14.0, "one thumb should fly right up to the fire (dist {dist_after:.1} m)");
    assert!(min_over_roof > 1.2 || min_over_roof == f64::MAX, "auto height cleared shed roof by {min_over_roof:.2} m");

    // Child presses once (middle button) to let the line drop.
    let press_drop = DeviceInput {
        device: Device::Remote as u32,
        pressed: button::CLICK,
        buttons: button::CLICK,
        ..Default::default()
    };
    flock.read(&press_drop, &blaze, 1920.0, 1.0 / 60.0);
    flock.hands.rest();
    tick_all(&mut flock, &mut blaze, 8.0);
    assert!(flock.drops_completed >= 1, "one press ordered bag drops: {}", flock.drops_completed);

    // Hands off in wind: lead drone stands still in the air.
    let hold_at = flock.scout.quad.pos;
    tick_all(&mut flock, &mut blaze, 4.0);
    assert!((flock.scout.quad.pos - hold_at).flat().length() < 1.5, "hands off holds spot in wind");

    // One press returns to the truck; drones fly home by themselves and land on the roof.
    flock.return_to_truck();
    assert!(!flock.flying);
    tick_all(&mut flock, &mut blaze, 18.0);
    assert_eq!(flock.scout.state, BirdState::Parked, "scout landed back on the roof");
    assert!((flock.scout.quad.pos - flock.scout.home(roof, heading)).length() < 0.8);
    println!(
        "[STORY: one-thumb] Child launched from parked truck, flew to {:.1} m of shed, ordered {} bag drops, returned to truck and scout landed on roof.",
        dist_after, flock.drops_completed
    );
}

#[test]
fn flying_into_flames_throws_and_tips_drone_then_blinks_retreats_and_sulks_ten_seconds() {
    let mut blaze = Blaze::begin(Site::Shed, 7, &Plain, calm_air(), Tuning::default());
    // Let the fire build strong power so the updraught and radiant heat are fierce.
    for _ in 0..(85.0 / DT) as usize {
        blaze.step(&Plain);
    }
    let hot = blaze.fire.hearths().iter().max_by(|a, b| a.power.total_cmp(&b.power)).expect("burning hearth").at;
    let roof = hot + v3(-22.0, 2.2, -16.0);
    let mut flock = Flock::launch(roof, 0.7);
    // Disable instant reserve swap in this test so we can follow the single drone all the way to its 10 s sulk.
    flock.reserve.state = BirdState::Sulking;
    flock.reserve.sulk = 60.0;

    // Place the drone right over the burning hearth at 4.5 m above it.
    let start_y = hot.y + 4.5;
    flock.scout.quad = Quad::hovering_with(&Spec::FIRE, v3(hot.x, start_y, hot.z), 0.7);
    flock.scout.before = flock.scout.quad;
    flock.scout.state = BirdState::Airborne;
    flock.scout.rises = None;

    let mut max_rise = 0.0_f64;
    let mut max_tip = 0.0_f64;
    let mut saw_blink = false;
    let mut retreated_at = None;
    let mut sulked = false;

    for step in 0..(30.0 / DT) as usize {
        let t = step as f64 * DT;
        // Pilot recklessly pushes straight into the flames until the drone overrides and turns away home.
        if flock.scout.state == BirdState::Airborne {
            flock.hands.wish.climb = -0.35;
        } else {
            flock.hands.rest();
        }
        flock.step(&mut blaze, &Plain);
        blaze.step(&Plain);
        if flock.scout.state == BirdState::Airborne {
            max_rise = max_rise.max(flock.scout.quad.pos.y - start_y);
            let tip = (1.0 - flock.scout.quad.att.up().y.clamp(-1.0, 1.0)).sqrt() * 1.414;
            max_tip = max_tip.max(tip);
        }
        saw_blink |= flock.scout.lamps_blinking();
        if flock.scout.state == BirdState::Returning && retreated_at.is_none() {
            retreated_at = Some(t);
        }
        if flock.scout.state == BirdState::Sulking {
            sulked = true;
            assert!(flock.scout.sulk <= SULK_TIME + 0.1 && flock.scout.sulk > 0.0);
            break;
        }
    }

    println!(
        "[STORY: hot-air] Over {:.0} kW flames: thrown up {:.1} m, tipped {:.0} deg, lamps blinked={}, retreated at {:?} s, sulked={}, end state={:?} off={:?} vel={:.2}",
        blaze.fire.power(), max_rise, max_tip.to_degrees(), saw_blink, retreated_at, sulked,
        flock.scout.state, flock.scout.quad.pos - flock.scout.home(roof, 0.7), flock.scout.quad.vel.length()
    );
    assert!(max_rise > 1.5, "updraught should throw drone up several metres, got {max_rise:.2} m");
    assert!(max_tip > 0.18, "updraught should visibly tip drone, got {:.1} deg", max_tip.to_degrees());
    assert!(saw_blink, "warning lamps must blink before retreat");
    assert!(retreated_at.is_some(), "must turn away and head home by itself");
    assert!(sulked, "must land and sulk for 10 seconds on the roof");

    // After 10.5 seconds of sulking, it recovers and is never destroyed.
    tick_all(&mut flock, &mut blaze, SULK_TIME + 0.6);
    assert_eq!(flock.scout.state, BirdState::Parked, "recovered after sulking, never destroyed");
}

#[test]
fn five_rounds_of_six_bags_put_small_fire_out_and_only_slow_a_big_one() {
    // 1. Small fire (just noticed): 5 good rounds of 6 bags put it out.
    let mut small = Blaze::begin(Site::Shed, 7, &Plain, calm_air(), Tuning::default());
    let middle = small.middle();
    let roof = middle + v3(-24.0, 2.2, -20.0);
    let heading = atan2(middle.x - roof.x, middle.z - roof.z);
    let mut flock = Flock::launch(roof, heading);

    let mut rounds = 0u32;
    let mut ticks = 0u32;
    while rounds < 5 && ticks < 120 * 240 && small.outcome().is_none() {
        ticks += 1;
        // Position the lead scout directly over the hottest active cell (flame or glowing coals).
        if ticks.is_multiple_of(30) {
            if let Some(hot) = small
                .fire
                .cells()
                .iter()
                .max_by(|a, b| (a.flame + 0.8 * a.coals).total_cmp(&(b.flame + 0.8 * b.coals)))
            {
                let hover = v3(hot.at.x, safe_altitude(hot.at.x, hot.at.z, &Plain, &small) + 0.2, hot.at.z);
                flock.scout.quad.pos = flock.scout.quad.pos.lerp(hover, 0.35);
                flock.scout.quad.vel = V3::ZERO;
            }
            let ready = flock.line.iter().filter(|b| b.job == line::BagJob::Follow && b.is_full()).count();
            if ready == 6 {
                flock.order_drop(&small);
                rounds += 1;
            }
        }
        flock.step(&mut small, &Plain);
        small.step(&Plain);
    }
    // Wait up to 20 s after the 5th round for last drops to land and coals to quiet.
    for _ in 0..120 * 25 {
        flock.step(&mut small, &Plain);
        small.step(&Plain);
        if small.outcome().is_some() {
            break;
        }
    }
    println!(
        "[STORY: small-shed] {} rounds, {} bags dropped -> outcome {:?}, lost {:.1} %, burning {}",
        rounds, flock.drops_completed, small.outcome(), 100.0 * small.fire.lost(), small.fire.burning()
    );
    assert!(matches!(small.outcome(), Some(Outcome::Saved(left)) if left > 0.75), "small fire should be put out: {:?}", small.outcome());

    // 2. Big fire (already burning 120 s before arrival): 5 rounds of 6 bags only slow it compared to unhelped.
    let mut big_helped = Blaze::begin(Site::Shed, 7, &Plain, calm_air(), Tuning::default());
    let mut big_alone = Blaze::begin(Site::Shed, 7, &Plain, calm_air(), Tuning::default());
    for _ in 0..120 * 120 {
        big_helped.step(&Plain);
        big_alone.step(&Plain);
    }
    let mut flock_big = Flock::launch(roof, heading);
    let mut big_rounds = 0u32;
    for t in 0..120 * 180u32 {
        if t.is_multiple_of(30) {
            if let Some(hot) = big_helped.fire.cells().iter().max_by(|a, b| a.flame.total_cmp(&b.flame)) {
                let hover = v3(hot.at.x, safe_altitude(hot.at.x, hot.at.z, &Plain, &big_helped) + 0.2, hot.at.z);
                flock_big.scout.quad.pos = flock_big.scout.quad.pos.lerp(hover, 0.35);
                flock_big.scout.quad.vel = V3::ZERO;
            }
            let ready = flock_big.line.iter().filter(|b| b.job == line::BagJob::Follow && b.is_full()).count();
            if ready == 6 && big_rounds < 5 {
                flock_big.order_drop(&big_helped);
                big_rounds += 1;
            }
        }
        flock_big.step(&mut big_helped, &Plain);
        big_helped.step(&Plain);
        big_alone.step(&Plain);
    }
    println!(
        "[STORY: big-shed] {} rounds ({} bags): helped lost {:.1}% (power {:.0} kW) vs alone lost {:.1}% (power {:.0} kW)",
        big_rounds, flock_big.drops_completed, 100.0 * big_helped.fire.lost(), big_helped.fire.power(),
        100.0 * big_alone.fire.lost(), big_alone.fire.power()
    );
    assert!(big_helped.fire.lost() < big_alone.fire.lost(), "five rounds must slow the big fire");
    assert!(big_helped.outcome().is_none() || big_helped.fire.burning() > 0, "five rounds alone only slow a big fire");
}

#[test]
fn hose_drone_pulls_40m_line_sprays_roof_and_leans_against_water_push() {
    let mut blaze = Blaze::begin(Site::Shed, 7, &Plain, calm_air(), Tuning::default());
    let middle = blaze.middle();
    let roof = middle + v3(-22.0, 2.2, 0.0);
    let mut flock = Flock::launch(roof, core::f64::consts::FRAC_PI_2);
    flock.toggle_focus();
    assert_eq!(flock.focus, Focus::Hose);

    // Fly out past 40 m to verify the hose sags and pulls back at its 40 m end.
    let mut saw_sag = false;
    let mut saw_tension = false;
    let go_far = DeviceInput { device: Device::Pad as u32, pads: 1, left: [0.0, 1.0], ..Default::default() };
    for step in 0..(14.0 / DT) as usize {
        if step % 2 == 0 {
            flock.read(&go_far, &blaze, 1920.0, 1.0 / 60.0);
        }
        flock.step(&mut blaze, &Plain);
        blaze.step(&Plain);
        let anchor = flock.hose.bird.home(roof, flock.roof_heading);
        let tip = flock.hose.bird.quad.pos;
        let straight_mid = anchor.lerp(tip, 0.5);
        if (tip - anchor).length() > 15.0 && flock.hose.hose.nodes[10].y < straight_mid.y - 0.5 {
            saw_sag = true;
        }
        if flock.hose.hose.tension > 20.0 {
            saw_tension = true;
        }
    }
    let leash_dist = (flock.hose.bird.quad.pos - flock.hose.bird.home(roof, flock.roof_heading)).length();
    assert!(saw_sag, "hose must sag under gravity");
    assert!(saw_tension, "hose must pull back when reaching 40 m end");
    assert!(leash_dist <= hose::HOSE_LENGTH + 1.0, "hose stays within 40 m leash ({leash_dist:.1} m)");

    // Now hover above and behind the shed and spray 4 L/s: water push moves the drone and it leans against it.
    let over = middle + v3(-6.0, 8.5, 0.0);
    flock.hose.bird.quad = Quad::hovering_with(&Spec::FIRE, over, core::f64::consts::FRAC_PI_2);
    flock.hose.bird.rises = None;
    flock.hands.rest();
    flock.hose.spraying = true;
    let mut max_push = 0.0_f64;
    let mut leaned = false;
    for _ in 0..(3.5 / DT) as usize {
        flock.step(&mut blaze, &Plain);
        blaze.step(&Plain);
        max_push = max_push.max(flock.hose.last_jet_push.length());
        if flock.hose.bird.quad.att.forward().y < -0.05 {
            leaned = true;
        }
    }
    println!("[STORY: hose] Leash max {:.1} m, sag={}, tension={}, peak water push {:.0} N, leaned={}", leash_dist, saw_sag, saw_tension, max_push, leaned);
    assert!(max_push > 40.0, "4 L/s jet pushes back ({max_push:.1} N)");
    assert!(leaned, "computer leans forward against the water push");
    assert!(!blaze.spray.parcels().is_empty() || !blaze.spray.splashes().is_empty(), "water poured onto the fire");
}

#[test]
fn cold_battery_shifts_lamps_white_to_amber_and_swaps_in_same_breath() {
    let mut blaze = Blaze::begin(Site::Shed, 7, &Plain, cold_air(), Tuning::default());
    let roof = blaze.middle() + v3(-35.0, 2.2, 0.0);
    let mut flock = Flock::launch(roof, 0.0);
    let white_lamp = flock.scout.lamp_tint(0.0);
    assert!(white_lamp[2] > 0.85, "fresh battery lamps are crisp white: {white_lamp:?}");

    // Fly calmly away from flames for 88 seconds in the cold: lamps turn amber, then hot-swap launches fresh drone.
    let mut saw_amber = false;
    for _ in 0..(92.0 / DT) as usize {
        flock.step(&mut blaze, &Plain);
        blaze.step(&Plain);
        let c = flock.scout.lamp_tint(flock.time);
        if flock.scout.charge < 0.25 && c[0] > 0.5 && c[2] < 0.25 {
            saw_amber = true;
        }
    }
    println!(
        "[STORY: battery] After 92 s in the cold: saw_amber={}, swaps={}, active charge {:.0}%, outgoing state {:?}",
        saw_amber, flock.swaps, flock.scout.charge * 100.0, flock.reserve.state
    );
    assert!(saw_amber, "lamp ring must shift from white to amber as battery drains");
    assert!(flock.swaps >= 1, "reserve must launch from roof in the same breath so nobody waits");
    assert!(flock.scout.charge > 0.7 && flock.scout.state == BirdState::Airborne, "active drone is fresh and flying");
}

#[test]
fn heat_view_finds_glowing_coals_when_plain_sight_sees_no_flame() {
    let mut blaze = Blaze::begin(Site::Shed, 7, &Plain, calm_air(), Tuning::default());
    // Let fire build coals for 45 s, then splash water on flames so flames go out while coals stay hot!
    for _ in 0..(45.0 / DT) as usize {
        blaze.step(&Plain);
    }
    let burning_spots: Vec<V3> = blaze.fire.cells().iter().filter(|c| c.flame > 0.05).map(|c| c.at).collect();
    for at in burning_spots {
        // Light splash knocks out flames while leaving hot coals (> 0.32) that will relight!
        blaze.fire.strike(at, 1.5, 13.5, true);
    }
    let flames_left = blaze.fire.burning();
    let hidden_coals: Vec<_> = blaze
        .fire
        .cells()
        .iter()
        .filter(|c| c.flame <= 0.01 && c.coals > 0.32)
        .collect();
    println!(
        "[STORY: heat-coals] After light splash: visible flames={}, hidden glowing coals under roof={}",
        flames_left, hidden_coals.len()
    );
    assert!(!hidden_coals.is_empty(), "coals remain hot with zero flame");
    // Verify thermal patch readout (`hot` from Fire::patches()) strongly illuminates these hidden coals.
    let hot_patches = blaze.fire.patches().filter(|p| p.hot > 0.12).count();
    assert!(hot_patches >= hidden_coals.len(), "heat view sees every hidden coal patch ({hot_patches})");
}
