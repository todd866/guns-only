use super::*;
use crate::blaze::{Blaze, Site, hillside};
use guns_core::V3;
use guns_render::guns_life::fire::Tuning;

/// Minimal test land matching Site #3's real geometry: lake at 30 m around `LAKE_MID` (1,350 m long along
/// `LAKE_HEADING`), sloping 11 deg hillside from 40 m up to 105 m around `MIDDLE`, cabins at downwind edge.
struct SiteLand;

impl Land for SiteLand {
    fn height(&self, east: f64, north: f64) -> f64 {
        if self.wet(east, north) {
            return 30.0;
        }
        let along = V3::from_heading(hillside::HEADING, 0.0);
        let d = v3(east - hillside::MIDDLE[0], 0.0, north - hillside::MIDDLE[1]);
        // Gentle 11-degree rise across the hillside, tapering down to the lake shore (30 m).
        let to_lake = v3(east - hillside::LAKE_MID[0], 0.0, north - hillside::LAKE_MID[1]).length();
        let shore = smoothstep(to_lake, 220.0, 650.0);
        let slope = 30.0 + shore * (34.0 + (d.dot(along) * 0.14).clamp(-26.0, 42.0));
        slope.max(30.0)
    }

    fn ceiling(&self, east: f64, north: f64, _: f64) -> f64 {
        self.height(east, north) + 20.0
    }

    fn wet(&self, east: f64, north: f64) -> bool {
        let dir = V3::from_heading(hillside::LAKE_HEADING, 0.0);
        let across = v3(dir.z, 0.0, -dir.x);
        let d = v3(east - hillside::LAKE_MID[0], 0.0, north - hillside::LAKE_MID[1]);
        let along = d.dot(dir).abs();
        let lat = d.dot(across).abs();
        along <= hillside::LAKE_LENGTH * 0.5 && lat <= 180.0
    }
}

/// Run a scripted helicopter pilot on `Site::Hillside` (with optional computer scooper wingman) and return
/// `(cabins_standing, slope_standing, drops, avg_round_s)`.
fn run_helo_story(
    seed: u32,
    tuning: Tuning,
    mut pilot: HeloPilot,
    with_wingman: bool,
    seconds: u32,
    print_story: bool,
) -> (bool, f64, u32, f64) {
    let land = SiteLand;
    let mut blaze = Blaze::begin(Site::Hillside, seed, &land, hillside::air(), tuning);
    let mut air = AirFire::new(&land, true, true);
    let mut drop_times = Vec::new();
    let mut prev_drops = 0u32;

    for sec in 1..=seconds {
        for _ in 0..120 {
            let (ask, want_drop) = pilot.step(&air.helo.helo, &air.helo.bucket, &blaze, &land, air.time);
            air.helo.ask = ask;
            if want_drop && air.helo.bucket.release() {
                air.helo.drops += 1;
            }
            if !with_wingman {
                // Keep scooper parked out of the way for clean A/B comparison of bucket tactics.
                air.seats[CRAFT_SCOOPER] = Some(1);
                air.scooper.hands = ScooperHands { throttle: 0.65, flaps: 0.0, ..Default::default() };
            }
            air.step(&mut blaze, &land);
            blaze.step(&land);
        }
        if air.helo.drops > prev_drops {
            prev_drops = air.helo.drops;
            drop_times.push(f64::from(sec));
        }
        if print_story && (sec <= 15 || sec % 20 == 0 || air.helo.drops != prev_drops) {
            println!(
                "t={sec:3}s helo {:?} y={:.0}m bkt={:.0}L(h={:.0}m) drops={} | slope={:.1}% homes_lost={:.1}% burn={}",
                pilot.phase,
                air.helo.helo.pos.y,
                air.helo.bucket.litres,
                air.helo.bucket.height_below,
                air.helo.drops,
                blaze.slope_standing() * 100.0,
                blaze.fire.homes_lost() * 100.0,
                blaze.fire.burning(),
            );
        }
        if blaze.outcome().is_some() {
            break;
        }
    }
    let avg_round = if drop_times.len() >= 2 {
        (drop_times.last().copied().unwrap() - drop_times[0]) / (drop_times.len() - 1) as f64
    } else {
        0.0
    };
    (blaze.cabins_standing(), blaze.slope_standing(), air.helo.drops, avg_round)
}

#[test]
fn child_in_easy_saves_all_cabins_nine_times_in_ten_and_bucket_round_is_50_to_80s() {
    let mut saved = 0usize;
    let mut round_sum = 0.0;
    let mut round_n = 0usize;
    for seed in 1..=10u32 {
        let (cabins_ok, slope, drops, round_s) = run_helo_story(
            seed,
            hillside::easy_tuning(),
            HeloPilot::child(),
            true,
            540,
            seed == 1,
        );
        println!("seed={seed:2}: cabins_ok={cabins_ok} slope={:.1}% drops={drops} avg_round={round_s:.1}s", slope * 100.0);
        if cabins_ok {
            saved += 1;
        }
        if round_s > 0.0 {
            round_sum += round_s;
            round_n += 1;
        }
    }
    let mean_round = if round_n > 0 { round_sum / round_n as f64 } else { 0.0 };
    println!("Child Easy summary: saved {saved}/10 cabins, mean bucket round {mean_round:.1} s");
    assert!(saved >= 9, "expected >= 9/10 cabins saved with Easy, got {saved}/10");
    assert!((50.0..=80.0).contains(&mean_round), "bucket round {mean_round:.1} s outside target 50..80 s");
}

#[test]
fn wetting_the_strip_ahead_saves_more_of_the_slope_than_dropping_on_flames() {
    let (_, slope_flames, drops_flames, _) = run_helo_story(7, hillside::easy_tuning(), HeloPilot::child(), false, 480, false);
    let (_, slope_strip, drops_strip, _) = run_helo_story(7, hillside::easy_tuning(), HeloPilot::firebreak(), false, 480, true);
    println!(
        "Flames tactic: slope={:.1}% ({drops_flames} drops) vs Wet-strip tactic: slope={:.1}% ({drops_strip} drops)",
        slope_flames * 100.0,
        slope_strip * 100.0,
    );
    assert!(
        slope_strip > slope_flames && drops_strip <= drops_flames,
        "expected wetting strip ahead ({:.1}%, {drops_strip} drops) to save more slope with <= loads than flames ({:.1}%, {drops_flames} drops)",
        slope_strip * 100.0,
        slope_flames * 100.0
    );
}

#[test]
fn scooper_good_and_bad_touches_and_circuit_time() {
    let land = SiteLand;
    let mut blaze = Blaze::begin(Site::Hillside, 7, &land, hillside::air(), Tuning::default());
    let mut air = AirFire::new(&land, true, true);
    air.seats = [None, Some(0)];
    let mut pilot = ScooperPilot::skilled();
    let mut drop_times = Vec::new();
    let mut prev_drops = 0u32;

    for sec in 1..=260u32 {
        for _ in 0..120 {
            let (hands, drop) = pilot.step(&air.scooper.scooper, &blaze, &land);
            air.scooper.hands = hands;
            if drop && air.scooper.scooper.release() {
                air.scooper.drops += 1;
            }
            air.step(&mut blaze, &land);
            blaze.step(&land);
        }
        if air.scooper.drops > prev_drops {
            prev_drops = air.scooper.drops;
            drop_times.push(f64::from(sec));
        }
        if sec % 15 == 0 || air.scooper.scooper.scooping && sec % 5 == 0 {
            println!(
                "t={sec:3}s scooper {:?} h={:.1}m tas={:.0}kt water={:.0}L step={} scoop={} drops={}",
                pilot.phase,
                air.scooper.scooper.height,
                air.scooper.scooper.tas() / KT,
                air.scooper.scooper.water,
                air.scooper.scooper.on_step,
                air.scooper.scooper.scooping,
                air.scooper.drops,
            );
        }
    }
    println!("Scooper drops: {}, times: {drop_times:?}", air.scooper.drops);
    assert!(air.scooper.drops >= 2, "expected at least 2 scooper drops in 260 s, got {}", air.scooper.drops);
    let round = drop_times[1] - drop_times[0];
    println!("Scooper circuit round: {round:.1} s");
    assert!((70.0..=110.0).contains(&round), "scooper round {round:.1} s outside 70..110 s");

    // Bad touch: steep bank into water breaks the hull, then resets cleanly over the lake after 3 seconds.
    air.scooper.scooper.pos = v3(hillside::LAKE_MID[0], 34.0, hillside::LAKE_MID[1]);
    air.scooper.scooper.att = Quat::from_heading_pitch_bank(hillside::LAKE_HEADING, deg(-9.0), deg(28.0));
    air.scooper.scooper.vel = V3::from_heading(hillside::LAKE_HEADING, deg(-12.0)) * (80.0 * KT);
    air.easy[0] = false;
    air.scooper.hands = ScooperHands { pull: -0.4, roll: 0.5, yaw: 0.0, throttle: 0.5, flaps: 0.5 };
    let mut saw_broken = false;
    for _ in 0..(120 * 6) {
        air.step(&mut blaze, &land);
        if air.scooper.scooper.broken.is_some() {
            saw_broken = true;
        }
    }
    assert!(saw_broken, "bad steep banked water touch must break the scooper");
    assert!(air.scooper.scooper.broken.is_none(), "scooper must reset cleanly over the lake after 3 s");
}

#[test]
fn hillfire_launches_supports_split_screen_and_swaps_views() {
    let mut app = crate::App::new(Box::new(SiteLand), b"begun yes\n", false);
    app.start_hillfire_panes(1, true);
    assert_eq!(app.panes(), 1);
    assert!(app.blaze.is_some());
    assert!(app.air_fire().is_some());

    // Open-door view and cockpit view cycle cleanly on ChangeView.
    assert_eq!(app.air_fire().unwrap().helo.view, HeloView::Chase);
    app.air_fire_mut().unwrap().change_view(0);
    assert_eq!(app.air_fire().unwrap().helo.view, HeloView::Door);
    app.air_fire_mut().unwrap().change_view(0);
    assert_eq!(app.air_fire().unwrap().helo.view, HeloView::Cockpit);

    // Split screen: helicopter in pane 0, scooping aeroplane in pane 1, both over the same fire.
    app.start_hillfire_panes(2, true);
    assert_eq!(app.panes(), 2);
    let panes = app.air_fire().unwrap().panes();
    assert_eq!(panes, vec![CRAFT_HELO, CRAFT_SCOOPER]);
    let idle = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
    for f in 1..=30 {
        app.advance(f as f64 / 60.0, &idle);
    }
    let o = app.overlay((1280, 720));
    assert!(o.width > 0.0);
}
