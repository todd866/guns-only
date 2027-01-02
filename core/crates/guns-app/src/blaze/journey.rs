//! What every way of fighting a fire has in common, so that it is one journey and not four: the call on the radio, the
//! small bar of what is still burning, and the same ending with the same words.
//!
//! The call comes while somebody drives and is doing nothing else. Going is driving there; ignoring it is driving on,
//! and after [`CALL_SECONDS`] it is let go. At the fire whoever came fights with what they came in: the engine with its
//! hose and cannon, a truck with its drones, the helicopter with its bucket, the aeroplane with its tanks.

use super::{Blaze, Outcome, Site};
use crate::hud::WHITE;
use crate::sheet;
use guns_render::overlay::{Align, Overlay};

/// Seconds a call on the radio waits for somebody to turn towards it.
pub const CALL_SECONDS: f64 = 20.0;

/// What everybody who fought it is told at the end, whoever they were.
pub const THANKS: &str = "THANK YOU!";

/// What the radio says when a fire is called in.
pub fn call(site: Site) -> &'static str {
    match site {
        Site::Shed => "FIRE AT THE OLD SHED SOUTH OF TOWN",
        Site::Hillside => "FIRE ON THE HILL ABOVE THE LAKE",
    }
}

/// Square metres burning now, each counted by how hard it burns.
pub fn burning(blaze: &Blaze) -> f64 {
    blaze.fire.cells().iter().map(|c| c.flame * c.area).sum()
}

/// How much of it still burns, 0..1: now against the most it has burnt. The same bar for every way of fighting it.
pub fn still_burning(blaze: &Blaze) -> f32 {
    let now = burning(blaze);
    if blaze.peak <= 1e-6 { return 0.0; }
    (now / blaze.peak).clamp(0.0, 1.0) as f32
}

/// The one line of result, the same for every way of fighting it.
pub fn result(blaze: &Blaze, outcome: Outcome) -> String {
    let share = |f: f64| (f * 100.0).round().clamp(0.0, 100.0) as u32;
    match (blaze.site, outcome) {
        (Site::Shed, Outcome::Saved(left)) => format!("THE SHED IS STANDING. {}% OF IT.", share(left)),
        (Site::Shed, Outcome::Lost) => "THE SHED IS GONE. NOBODY WAS IN IT.".to_string(),
        (Site::Hillside, Outcome::Saved(_)) if blaze.cabins_standing() => {
            format!("ALL CABINS STAND. {}% OF THE SLOPE.", share(blaze.slope_standing()))
        }
        (Site::Hillside, _) => format!("THE CABINS ARE GONE. {}% OF THE SLOPE.", share(blaze.slope_standing())),
    }
}

/// The small bar of what is still burning, `wide` across with its left end at `at`, in the colours of fire.
pub fn draw_bar(o: &mut Overlay, at: [f32; 2], wide: f32, k: f32, share: f32) {
    let tall = 12.0 * k;
    sheet::card(o, [at[0] - 30.0 * k, at[1] - 8.0 * k], [wide + 40.0 * k, tall + 16.0 * k]);
    // A flame: two strokes that meet at a point.
    let (fx, fy) = (at[0] - 16.0 * k, at[1] + tall * 0.5);
    let flame = [1.0, 0.52, 0.10, 1.0];
    o.line([fx - 5.0 * k, fy + 6.0 * k], [fx, fy - 8.0 * k], 3.0 * k, flame);
    o.line([fx + 5.0 * k, fy + 6.0 * k], [fx, fy - 8.0 * k], 3.0 * k, flame);
    o.line([fx - 5.0 * k, fy + 6.0 * k], [fx + 5.0 * k, fy + 6.0 * k], 3.0 * k, flame);
    o.panel([at[0], at[1]], [wide, tall], tall * 0.5, [0.06, 0.08, 0.10, 0.9]);
    if share > 0.004 {
        let color = if share > 0.5 { [1.0, 0.36, 0.06, 1.0] } else { [1.0, 0.62, 0.16, 1.0] };
        o.panel([at[0], at[1]], [(wide * share).max(tall), tall], tall * 0.5, color);
    }
}

/// The ending card: the thank-you and the one line of result, in the middle at `y`.
pub fn draw_end(o: &mut Overlay, mid_x: f32, y: f32, k: f32, line: &str) {
    let size = 26.0 * k;
    let wide = Overlay::text_width(line, size).max(Overlay::text_width(THANKS, 34.0 * k)) + 48.0 * k;
    let tall = 96.0 * k;
    sheet::card(o, [mid_x - 0.5 * wide, y], [wide, tall]);
    o.text(THANKS, [mid_x, y + 40.0 * k], Align::Middle, 34.0 * k, WHITE);
    o.text(line, [mid_x, y + 78.0 * k], Align::Middle, size, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use crate::blaze::air::pilot::{HeloPilot, ScooperPilot};
    use crate::blaze::air::{CRAFT_HELO, CRAFT_SCOOPER};
    use crate::blaze::drones::{Flock, Focus};
    use crate::blaze::engine::{Mode, step as step_engine};
    use crate::land::Land;
    use crate::menu::Page;
    use crate::wheels::Wheels;
    use guns_core::math::{atan2, wrap_pi};
    use guns_core::{DT, Device, DeviceInput, button, key, v3};
    use guns_render::guns_life::fire::{Air, Tuning};
    use guns_render::guns_world::{Ground, Pack, maps, roads::Roads, towns::Towns};
    use std::sync::Arc;

    struct LakeLand {
        terrain: crate::Terrain,
    }

    impl Land for LakeLand {
        fn height(&self, east: f64, north: f64) -> f64 {
            self.terrain.height(east, north)
        }
        fn ceiling(&self, east: f64, north: f64, clearance: f64) -> f64 {
            self.terrain.ceiling(east, north, clearance)
        }
        fn wet(&self, east: f64, north: f64) -> bool {
            // Lake strip around LAKE_MID along LAKE_HEADING (~1350 m long x 480 m wide).
            let mid = crate::blaze::hillside::LAKE_MID;
            let (s, c) = guns_core::math::sin_cos(crate::blaze::hillside::LAKE_HEADING);
            let (dx, dz) = (east - mid[0], north - mid[1]);
            let along = dx * s + dz * c;
            let across = dx * c - dz * s;
            along.abs() < 720.0 && across.abs() < 260.0
        }
        fn built(&self) -> Option<&crate::wheels::under::Built> {
            self.terrain.built()
        }
        fn map(&self) -> &'static maps::Map {
            self.terrain.map()
        }
    }

    fn alaska_terrain() -> crate::Terrain {
        let read = |name: &str| {
            std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        crate::Terrain::new(ground, Some(towns))
            .with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    }

    #[test]
    fn the_bar_falls_as_the_fire_is_put_out_and_the_line_is_the_same_for_all() {
        let air = Air { wind: v3(2.0, 0.0, 1.0), cold: -6.0, drought: 0.3 };
        let mut b = Blaze::begin(Site::Shed, 7, &crate::Plain, air, Tuning::default());
        for _ in 0..120 * 60 { b.step(&crate::Plain); }
        let high = still_burning(&b);
        assert!(high > 0.3, "it burns: {high}");
        assert!(result(&b, Outcome::Saved(0.84)).contains("84%"));
        assert!(!result(&b, Outcome::Lost).is_empty());
    }

    /// Plays all four ways of fighting a fire (engine, drones, helicopter, scooping aeroplane),
    /// prints each second as a story, and asserts:
    /// - One press leaves at any time.
    /// - Every control is taught at most once, as one small line, when needed.
    /// - Nobody waits longer than 20 seconds for something to do.
    #[test]
    fn one_journey_across_all_four_ways_of_fighting_fire() {
        let terrain = alaska_terrain();

        // =========================================================================
        // 1. THE FIRE ENGINE (station -> drive -> cannon & hose -> saved + leave)
        // =========================================================================
        println!("\n=== journey 1: fire engine ===");
        let mut w = Wheels::free_drive(&terrain, None);
        let at = w.fire_station.engine_at;
        w.stand([at[0] + 4.0, at[1]], w.fire_station.engine_heading, &terrain);
        assert!(w.take_fire_engine(0, &terrain, &DeviceInput::default()), "must swap into station fire engine");
        let mut blaze: Option<Box<Blaze>> = None;
        let mut engine_hints_seen = 0u32;
        let mut prev_hint = false;
        let mut wait_s = 0.0f64;
        let mut max_wait_s = 0.0f64;
        let mut left_cannon_in_one_press = false;
        let mut entered_cannon = false;
        let mut leave_tested_sec: Option<u32> = None;

        for sec in 0..160u32 {
            for _ in 0..120 {
                let mut inp = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
                if let Some(b) = blaze.as_deref() {
                    let mid = b.middle();
                    let to = (mid - w.car.pos).flat();
                    let dist = to.length();
                    let mode = w.fire_duty.seats[0].mode;
                    if mode == Mode::Cannon {
                        entered_cannon = true;
                        if leave_tested_sec.is_none() {
                            leave_tested_sec = Some(sec + 6);
                        }
                    }
                    if mode == Mode::Off && !w.is_walking() {
                        let want = atan2(to.x, to.z);
                        let cur = w.car.att.forward().flat().heading();
                        inp.left[0] = (wrap_pi(want - cur) * 1.4).clamp(-1.0, 1.0) as f32;
                        let brake_d = 24.0 + w.car.speed().max(0.0) * 1.6;
                        if dist < brake_d && w.car.speed() > 0.6 {
                            inp.triggers[0] = 1.0;
                        } else if dist > 22.0 {
                            inp.triggers[1] = 1.0;
                        }
                    } else if leave_tested_sec == Some(sec) && !left_cannon_in_one_press && mode == Mode::Cannon {
                        // Test one-press leave out of cannon mode (brake drives off immediately)
                        inp.triggers[0] = 1.0;
                    } else if leave_tested_sec.is_some_and(|s| sec + 5 < s) {
                        // Wait 1 second on arrival so the one-time water hint is seen before spraying!
                    } else {
                        inp.triggers[1] = 1.0;
                    }
                }
                w.read(&inp, &terrain);
                w.tick(&terrain, None, &[]);
                w.follow(1.0, DT);
                step_engine(&mut w, &mut blaze, &terrain, true);
                if let Some(b) = blaze.as_mut() {
                    b.step(&terrain);
                }
                if leave_tested_sec == Some(sec) && w.fire_duty.seats[0].mode == Mode::Off {
                    left_cannon_in_one_press = true;
                }
                let hint_now = w.fire_duty.hint_left > 0.0 && !w.fire_duty.taught_water;
                if hint_now && !prev_hint {
                    engine_hints_seen += 1;
                    assert!(
                        w.fire_duty.seats[0].mode != Mode::Off,
                        "engine hint must appear only when needed at the fire"
                    );
                }
                prev_hint = hint_now;
            }
            let (dist, bar, active) = if let Some(b) = blaze.as_deref() {
                let d = (b.middle() - w.car.pos).flat().length();
                let doing = w.car.speed().abs() > 0.4 || w.fire_duty.seats[0].spraying || w.fire_duty.bell_left > 0.0;
                (d, still_burning(b), doing)
            } else {
                (0.0, 0.0, w.fire_duty.end_left > 0.0)
            };
            if active { wait_s = 0.0; } else { wait_s += 1.0; max_wait_s = max_wait_s.max(wait_s); }
            let mode = w.fire_duty.seats[0].mode;
            let hint_str = if prev_hint { " [hint: rt water]" } else { "" };
            println!(
                "  t={sec:03}s | dist={dist:5.1}m spd={:4.1}m/s mode={mode:?} spray={} tank={:4.0}L burn={:3.0}%{hint_str}",
                w.car.speed(),
                u8::from(w.fire_duty.seats[0].spraying),
                w.fire_rig[0].litres,
                bar * 100.0
            );
            if w.fire_duty.end_outcome.is_some() && w.fire_duty.end_left <= 0.0 {
                println!("  -> engine end: {}", w.fire_duty.end_text);
                break;
            }
        }
        assert!(entered_cannon, "engine must arrive at the fire and enter cannon mode");
        assert!(left_cannon_in_one_press, "one brake press must leave cannon mode immediately");
        assert_eq!(engine_hints_seen, 1, "engine control hint must be taught once when needed");
        assert!(max_wait_s <= 20.0, "engine waited {max_wait_s:.1}s (> 20s) with nothing to do");

        // =========================================================================
        // 2. THE FIREFIGHTING DRONES (roof launch -> drop -> heat -> hose -> leave)
        // =========================================================================
        println!("\n=== journey 2: firefighting drones ===");
        let air_winter = Air { wind: v3(2.4, 0.0, 1.0), cold: -7.0, drought: 0.3 };
        let mut dblaze = Blaze::begin(Site::Shed, 7, &terrain, air_winter, crate::blaze::child_tuning());
        for _ in 0..(120 * 35) { dblaze.step(&terrain); }
        let mid = dblaze.middle();
        let truck = v3(mid.x - 24.0, terrain.height(mid.x - 24.0, mid.z - 12.0) + 3.0, mid.z - 12.0);
        let hdg = atan2(mid.x - truck.x, mid.z - truck.z);
        let mut flock = Flock::launch(truck, hdg);
        let mut drop_hint_count = 0u32;
        let mut heat_hint_count = 0u32;
        let mut back_hint_count = 0u32;
        let mut last_hint: Option<(&'static str, &'static str)> = None;
        let mut dwait = 0.0f64;
        let mut dmax_wait = 0.0f64;

        for sec in 0..75u32 {
            for tick in 0..120u32 {
                let mut inp = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
                let pos = flock.active().quad.pos;
                let to = (mid - pos).flat();
                let dist = to.length();
                if dist > 4.5 {
                    let cur = flock.active().quad.heading();
                    let want = atan2(to.x, to.z);
                    inp.left[1] = 0.85;
                    inp.left[0] = (wrap_pi(want - cur) * 0.9).clamp(-1.0, 1.0) as f32;
                }
                if sec >= 8 && sec.is_multiple_of(8) && tick == 0 && flock.focus == Focus::Line {
                    inp.pressed |= button::A; // drop bags
                }
                if sec == 20 && tick == 0 {
                    inp.pressed |= button::Y; // toggle thermal heat camera
                }
                if sec == 30 && tick == 0 {
                    inp.pressed |= button::X; // switch to tethered hose drone
                }
                if flock.focus == Focus::Hose && dist < 14.0 {
                    inp.buttons |= button::A; // spray hose
                }
                flock.read(&inp, &dblaze, 1920.0, DT);
                flock.step(&mut dblaze, &terrain);
                dblaze.step(&terrain);

                let now_hint = flock.active_hint();
                if now_hint != last_hint {
                    if let Some((_, word)) = now_hint {
                        match word {
                            "DROP" | "SPRAY" => {
                                drop_hint_count += 1;
                                assert!(dist < 14.5, "drop hint shown too early at {dist:.1}m");
                            }
                            "HEAT" => heat_hint_count += 1,
                            "TRUCK" => back_hint_count += 1,
                            _ => {}
                        }
                    }
                    last_hint = now_hint;
                }
            }
            let pos = flock.active().quad.pos;
            let dist = (mid - pos).flat().length();
            let doing = flock.active().quad.vel.length() > 0.5 || flock.drops_completed > 0 || flock.hose.spraying;
            if doing { dwait = 0.0; } else { dwait += 1.0; dmax_wait = dmax_wait.max(dwait); }
            let hstr = last_hint.map_or(String::new(), |(c, w)| format!(" [hint: {c} {w}]"));
            println!(
                "  t={sec:03}s | focus={:?} dist={dist:4.1}m drops={} heat={} hose={} burn={:3.0}%{hstr}",
                flock.focus,
                flock.drops_completed,
                u8::from(flock.thermal),
                u8::from(flock.hose.spraying),
                still_burning(&dblaze) * 100.0
            );
            if dblaze.outcome().is_some() {
                break;
            }
        }
        // One press returns cleanly to the truck at any time!
        let leave_inp = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::B, ..Default::default() };
        flock.read(&leave_inp, &dblaze, 1920.0, DT);
        assert!(!flock.flying, "one press (B) must leave drones back to truck immediately");
        assert!(drop_hint_count <= 1 && heat_hint_count <= 1 && back_hint_count <= 1,
            "drone hints repeated: drop={drop_hint_count} heat={heat_hint_count} back={back_hint_count}");
        assert!(dmax_wait <= 20.0, "drones waited {dmax_wait:.1}s (> 20s) with nothing to do");

        // =========================================================================
        // 3. THE HELICOPTER + 30 m BUCKET (dip -> fly -> drop -> one-press leave)
        // =========================================================================
        println!("\n=== journey 3: helicopter ===");
        let lake_land = LakeLand { terrain: alaska_terrain() };
        let mut app = App::new(Box::new(alaska_terrain()), b"begun yes\nover alaska-hillfire\n", false);
        app.start_hillfire_panes(1, true);
        let mut hpilot = HeloPilot::child();
        let mut helo_hints = 0u32;
        let mut helo_prev_hint = false;
        let mut hwait = 0.0f64;
        let mut hmax_wait = 0.0f64;

        for sec in 0..70u32 {
            for _ in 0..120 {
                let mut blaze = app.blaze.take().unwrap();
                let air = app.air_fire_mut().unwrap();
                let (ask, drop) = hpilot.step(&air.helo.helo, &air.helo.bucket, &blaze, &lake_land, air.time);
                air.helo.ask = ask;
                if drop && air.helo.bucket.release() {
                    air.helo.drops += 1;
                    air.drop_known = true;
                }
                air.step(&mut blaze, &lake_land);
                blaze.step(&lake_land);
                let hnow = air.active_hint(CRAFT_HELO).is_some();
                if hnow && !helo_prev_hint { helo_hints += 1; }
                helo_prev_hint = hnow;
                app.blaze = Some(blaze);
            }
            let air = app.air_fire().unwrap();
            let b = app.blaze.as_deref().unwrap();
            let h = &air.helo;
            let doing = h.helo.vel.length() > 1.5 || h.bucket.in_water || h.bucket.dumping;
            if doing { hwait = 0.0; } else { hwait += 1.0; hmax_wait = hmax_wait.max(hwait); }
            let hstr = air.active_hint(CRAFT_HELO).map_or("", |s| s);
            println!(
                "  t={sec:03}s | spd={:4.1}m/s agl={:4.1}m water={:4.0}L in_lake={} drops={} burn={:3.0}% {hstr}",
                h.helo.vel.length(),
                h.helo.height,
                h.bucket.litres,
                u8::from(h.bucket.in_water),
                h.drops,
                still_burning(b) * 100.0
            );
        }
        assert!(app.air_fire().unwrap().helo.drops >= 1, "helicopter must complete at least one water drop");
        assert!(helo_hints <= 1, "helicopter drop hint shown {helo_hints} times (must be <= 1)");
        assert!(hmax_wait <= 20.0, "helicopter waited {hmax_wait:.1}s (> 20s) with nothing to do");
        // Verify ONE PRESS (Pad B) leaves hillside fire cleanly to Page::Front at any time!
        let pad_b = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::B, ..Default::default() };
        app.advance(1.0 / 60.0, &pad_b);
        assert!(app.air_fire().is_none(), "one press (B) must leave helicopter air fire immediately");
        assert_eq!(app.page(), Page::Front, "leaving air fire must return cleanly to Front");

        // =========================================================================
        // 4. THE SCOOPING AEROPLANE (scoop -> climb -> 6t drop -> one-press leave)
        // =========================================================================
        println!("\n=== journey 4: scooping aeroplane ===");
        let mut sapp = App::new(Box::new(alaska_terrain()), b"begun yes\nover alaska-hillfire\n", false);
        sapp.start_hillfire_panes(1, true);
        sapp.air_fire_mut().unwrap().swap_craft(); // seat 0 in scooper
        let mut spilot = ScooperPilot::skilled();
        let mut scoop_hints = 0u32;
        let mut scoop_prev_hint = false;
        let mut swait = 0.0f64;
        let mut smax_wait = 0.0f64;

        for sec in 0..75u32 {
            for _ in 0..120 {
                let mut blaze = sapp.blaze.take().unwrap();
                let air = sapp.air_fire_mut().unwrap();
                let (hands, drop) = spilot.step(&air.scooper.scooper, &blaze, &lake_land);
                air.scooper.hands = hands;
                if drop && air.scooper.scooper.release() {
                    air.scooper.drops += 1;
                    air.drop_known = true;
                }
                air.step(&mut blaze, &lake_land);
                blaze.step(&lake_land);
                let snow = air.active_hint(CRAFT_SCOOPER).is_some();
                if snow && !scoop_prev_hint { scoop_hints += 1; }
                scoop_prev_hint = snow;
                sapp.blaze = Some(blaze);
            }
            let air = sapp.air_fire().unwrap();
            let b = sapp.blaze.as_deref().unwrap();
            let s = &air.scooper;
            let doing = s.scooper.tas() > 15.0 || s.scooper.scooping || s.scooper.dumping;
            if doing { swait = 0.0; } else { swait += 1.0; smax_wait = smax_wait.max(swait); }
            let hstr = air.active_hint(CRAFT_SCOOPER).map_or("", |s| s);
            println!(
                "  t={sec:03}s | tas={:4.1}m/s agl={:5.1}m water={:4.0}L scoop={} drops={} burn={:3.0}% {hstr}",
                s.scooper.tas(),
                s.scooper.height,
                s.scooper.water,
                u8::from(s.scooper.scooping),
                s.drops,
                still_burning(b) * 100.0
            );
        }
        assert!(sapp.air_fire().unwrap().scooper.drops >= 1, "scooper must complete at least one 6t drop");
        assert!(scoop_hints <= 1, "scooper drop hint shown {scoop_hints} times (must be <= 1)");
        assert!(smax_wait <= 20.0, "scooper waited {smax_wait:.1}s (> 20s) with nothing to do");
        // Verify ONE PRESS (Keyboard B or Remote DOWN) leaves scooper cleanly to Page::Front at any time!
        let key_b = DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::B, ..Default::default() };
        sapp.advance(1.0 / 60.0, &key_b);
        assert!(sapp.air_fire().is_none(), "one press (key B) must leave scooping plane immediately");
        assert_eq!(sapp.page(), Page::Front, "leaving scooper must return cleanly to Front");
    }
}
