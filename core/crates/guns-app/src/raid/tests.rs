//! Contract and gameplay tests for the attack helicopter raid.

use super::*;
use crate::career::Career;
use crate::helo::Sortie;
use crate::helo_play::HeloPlay;
use crate::land::Plain;
use guns_audio::{Bank, Cue, Heard, Synth};
use guns_core::math::{sin_cos, wrap_pi};
use guns_core::{Device, DeviceInput, button, key};
use guns_flight::helo::Help;

/// Synthetic Turnagain-style land with a prominent ridge between the player and the towers.
struct RidgeLand;
impl Land for RidgeLand {
    fn height(&self, _x: f64, z: f64) -> f64 {
        // A 55 m high ridge running east-west at z = 280 m.
        let d = (z - 280.0).abs();
        if d < 75.0 { 55.0 * (1.0 - d / 75.0) } else { 0.0 }
    }
    fn ceiling(&self, x: f64, z: f64, _radius: f64) -> f64 {
        self.height(x, z)
    }
}

/// Child's hands: steers stick/keys/ring/thumb directly toward the red mark, holds fire trigger, never ducks.
fn child_input(device: Device, flight: &HeloFlight, target: V3, tick: u32) -> DeviceInput {
    let pos = flight.helo.pos;
    let heading = flight.helo.att.heading_pitch_bank().0;
    let to = (target - pos).flat();
    let dist = to.length();
    let err = wrap_pi(to.heading() - heading);
    let forward = if dist > 320.0 { 0.85 } else if dist > 170.0 { 0.35 } else { 0.0 };
    let turn = (err * 1.4).clamp(-1.0, 1.0);
    let climb = ((32.0 - flight.helo.height) * 0.12).clamp(-0.6, 0.8);
    let mut input = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    match device {
        Device::Pad => {
            input.left = [0.0, forward as f32];
            input.right = [turn as f32, climb as f32];
            input.triggers = [0.0, 1.0]; // holds gun trigger
            if dist < 520.0 && tick.is_multiple_of(90) {
                input.buttons |= button::RB;
                input.pressed |= button::RB;
            }
        }
        Device::Keyboard => {
            if forward > 0.1 { input.keys |= key::UP; }
            if err > 0.08 { input.keys |= key::D; } else if err < -0.08 { input.keys |= key::A; }
            if climb > 0.15 { input.keys |= key::W; } else if climb < -0.15 { input.keys |= key::S; }
            input.keys |= key::SPACE;
            if dist < 520.0 && tick.is_multiple_of(90) {
                input.keys |= key::X;
                input.keys_pressed |= key::X;
            }
        }
        Device::Remote => {
            // Remote ring flies toward target (steers with lateral push + forward); middle held fires gun!
            let (s, c) = sin_cos(err);
            let push = if dist > 180.0 { 0.85 } else { 0.25 };
            input.left = [(s * push) as f32, (c * push) as f32];
            input.touching = crate::remote::TURNED;
            input.buttons = button::CLICK;
            if tick == 0 { input.pressed = button::CLICK; }
        }
        Device::Touch => {
            let (s, c) = sin_cos(err);
            let push = if dist > 180.0 { 0.85 } else { 0.25 };
            input.left = [(s * push) as f32, (c * push) as f32];
            input.touching = 1;
            input.buttons = button::CLICK;
            input.triggers = [0.0, 1.0];
        }
        Device::None => {}
    }
    input
}

/// Test 1: A child's hands (holds stick toward the mark, holds trigger, never ducks) gets through
/// the first two parts (RunIn + Road -> reaches Flats) with Easy on pad, keys, glass, and remote.
#[test]
fn childs_hands_clear_first_two_parts_with_easy_on_all_four_devices() {
    for device in [Device::Pad, Device::Keyboard, Device::Touch, Device::Remote] {
        let sortie = Sortie::gunship((0.0, 0.0), 0.0, 28.0);
        let mut play = HeloPlay::raid(sortie, 7, true, 0, true, Help::Easy, &Plain);
        let mut reached_flats = false;
        for step in 0..120 * 140 {
            let raid = play.raid.as_ref().unwrap();
            if raid.stage >= Stage::Flats {
                reached_flats = true;
                break;
            }
            assert!(!raid.downed, "{device:?}: child was downed at stage {:?} after {:.1} s (hits {})", raid.stage, raid.elapsed, raid.hits_taken);
            let target = raid.focus_point().unwrap_or(play.flight.helo.pos + V3::FORWARD * 400.0);
            if step % 2 == 0 {
                let input = child_input(device, &play.flight, target, step / 2);
                play.read_raid(&input, None, &Plain, 1.0 / 60.0);
            }
            play.step(&Plain);
        }
        let raid = play.raid.as_ref().unwrap();
        let left: Vec<_> = raid.foes.list.iter().filter(|f| f.alive).map(|f| (f.kind, f.pos, (f.pos - play.flight.helo.pos).length())).collect();
        assert!(
            reached_flats,
            "{device:?}: child only reached stage {:?} (alive foes {}, kills {}, hits {}, helo {:?}, locked {:?}, left {:?})",
            raid.stage,
            raid.foes.alive_count(),
            raid.total_kills,
            raid.hits_taken,
            play.flight.helo.pos,
            raid.arms.locked,
            left
        );
    }
}

/// Test 2: Somebody who hides behind a ridge, pops up, shoots, and ducks is hit at most once.
#[test]
fn hiding_behind_ridge_and_popping_up_takes_at_most_one_hit() {
    let mut raid = Raid::new(11, false, 0, true, &RidgeLand);
    raid.foes.list.clear();
    raid.foes.spawn(Kind::Tower, v3(0.0, 0.0, 520.0), vec![], &RidgeLand);
    raid.foes.spawn(Kind::Tower, v3(40.0, 0.0, 540.0), vec![], &RidgeLand);
    let mut flight = HeloFlight::new(Sortie::gunship((0.0, 0.0), 0.0, 22.0), &RidgeLand);

    // Three pop-up cycles: hide behind ridge (2.5 s at y=22 m), pop up briefly (1.6 s at y=125 m) and fire rockets/gun, duck back!
    for cycle in 0..3 {
        // Hidden behind 55 m ridge at z=280 m.
        for _ in 0..120 * 2 {
            flight.helo.pos = v3(0.0, 22.0, 0.0);
            flight.helo.vel = V3::ZERO;
            raid.intent = hands::Intent::default();
            raid.step(&mut flight, V3::FORWARD, &RidgeLand);
        }
        // Pop up for 1.6 s (less than the 2.0 s lock-on time!), fire gun & rockets at towers!
        let tower = raid.focus_point().unwrap_or(v3(0.0, 10.0, 520.0));
        let sight = (tower + V3::UP * 6.0 - v3(0.0, 125.0, 0.0)).unit();
        for t in 0..190 {
            flight.helo.pos = v3(0.0, 125.0, 0.0);
            flight.helo.vel = V3::ZERO;
            raid.intent = hands::Intent {
                gun_down: true,
                rocket_down: t < 10,
                rocket_pressed: t == 0,
                ..Default::default()
            };
            raid.step(&mut flight, sight, &RidgeLand);
        }
        assert!(raid.hits_taken <= 1, "cycle {cycle}: hiding pilot took {} hits", raid.hits_taken);
    }
    assert!(raid.hits_taken <= 1, "total hits while using ridge cover: {}", raid.hits_taken);
}

/// Test 3: Nobody is ever shot by something they could not see.
#[test]
fn nobody_is_ever_shot_by_an_unseen_machine() {
    let mut foes = foes::Foes::new(23);
    foes.spawn(Kind::Tower, v3(0.0, 0.0, 520.0), vec![], &RidgeLand);
    foes.spawn(Kind::Hull, v3(-35.0, 0.0, 480.0), vec![], &RidgeLand);
    foes.spawn(Kind::Crane, v3(35.0, 0.0, 560.0), vec![], &RidgeLand);

    for _ in 0..120 * 12 {
        let player = v3(0.0, 20.0, 0.0);
        // Confirm LOS is truly blocked by the ridge.
        for f in &foes.list {
            assert!(!foes::has_line_of_sight(f.eye(), player, &RidgeLand));
        }
        let out = foes.step(player, V3::ZERO, true, false, &RidgeLand);
        assert_eq!(out.foe_shots, 0, "unseen machine must never fire");
        assert_eq!(out.player_hits, 0, "unseen machine must never hit");
        assert!(foes.beams.is_empty(), "unseen machine casts no targeting beam");
    }
}

/// Test 4: The same seed number gives the exact same raid.
#[test]
fn same_seed_gives_identical_raid() {
    let run = |seed: u64| {
        let sortie = Sortie::gunship((0.0, 0.0), 0.0, 30.0);
        let mut play = HeloPlay::raid(sortie, seed, true, 0, true, Help::Easy, &Plain);
        for tick in 0..120 * 10 {
            if tick % 2 == 0 {
                let tgt = play.raid.as_ref().unwrap().focus_point().unwrap_or(V3::FORWARD * 600.0);
                let input = child_input(Device::Pad, &play.flight, tgt, tick / 2);
                play.read_raid(&input, None, &Plain, 1.0 / 60.0);
            }
            play.step(&Plain);
        }
        let r = play.raid.as_ref().unwrap();
        let positions: Vec<[i64; 3]> = r
            .foes
            .list
            .iter()
            .map(|f| [(f.pos.x * 1e4) as i64, (f.pos.y * 1e4) as i64, (f.pos.z * 1e4) as i64])
            .collect();
        (r.stage, r.total_kills, r.arms.gun_rounds, r.arms.rockets_left, positions)
    };
    assert_eq!(run(99), run(99), "identical seeds produce identical raids");
    assert_ne!(run(99).4, run(100).4, "different seeds vary enemy placements");
}

/// Test 5: An old save without raid fields still reads cleanly, and new raid fields round-trip.
#[test]
fn old_save_reads_and_raid_best_round_trips() {
    let old = b"callsign HALO\nregard boss 2\nbest dogfight 0 4.0\ntried alaska-knik\nknows 1 2 3 4\n";
    let mut career = Career::read(old);
    assert_eq!(career.callsign, "HALO");
    assert_eq!(career.raid_best, None);
    assert_eq!(career.raid_lessons, 0);
    assert_eq!(career.raid_runs, 0);

    assert!(career.record_raid(42, 85));
    assert!(!career.record_raid(43, 70));
    assert!(career.record_raid(44, 95));
    career.raid_lessons = 0b0111;
    career.raid_runs = 3;

    let written = career.write();
    let again = Career::read(written.as_bytes());
    assert_eq!(again.callsign, "HALO");
    assert_eq!(again.raid_best, Some((44, 95)));
    assert_eq!(again.raid_lessons, 0b0111);
    assert_eq!(again.raid_runs, 3);
}

/// Test 6: Damage thresholds (3 smoke, 5 engines stop; doubled with Easy), glide down, rescue car, one-press retry.
#[test]
fn hits_cause_smoke_then_engine_out_glide_down_and_one_press_retry() {
    for (easy, smoke_at, out_at) in [(false, 3u32, 5u32), (true, 6u32, 10u32)] {
        let sortie = Sortie::gunship((0.0, 0.0), 0.0, 35.0);
        let mut play = HeloPlay::raid(sortie, 15, easy, 0, true, Help::Easy, &Plain);
        // Place incoming enemy bolts directly onto the helicopter one by one.
        for hit in 1..=out_at {
            {
                let pos = play.flight.helo.pos;
                let r = play.raid.as_mut().unwrap();
                r.foes.shots.push(foes::EnemyShot { id: hit, from_foe: 1, pos, vel: V3::ZERO, age: 0.0 });
            }
            play.step(&Plain);
            let r = play.raid.as_ref().unwrap();
            assert_eq!(r.hits_taken, hit);
            assert_eq!(r.hits_taken >= r.smoke_hits(), hit >= smoke_at);
            assert_eq!(r.gliding, hit >= out_at);
        }
        assert_eq!(play.flight.helo.engines, [false, false], "both engines stopped");

        // Let the helicopter glide down by itself and roll out safely.
        for _ in 0..120 * 35 {
            play.step(&Plain);
            if play.raid.as_ref().unwrap().downed { break; }
        }
        let r = play.raid.as_ref().unwrap();
        assert!(r.downed, "glides down and rolls out safely (easy={easy})");
        assert!(r.rescue_car.is_some(), "rescue truck comes for the crew");
        assert!(play.flight.crashed.is_none(), "nobody dies");

        // One press retries from the last quiet checkpoint with full engines.
        let retry = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::A, buttons: button::A, ..Default::default() };
        play.read_raid(&retry, None, &Plain, 1.0 / 60.0);
        play.step(&Plain);
        assert_eq!(play.flight.helo.engines, [true, true]);
        assert!(!play.raid.as_ref().unwrap().downed);
        assert_eq!(play.raid.as_ref().unwrap().hits_taken, 0);
    }
}

/// Test 7: Two people split pilot (flight + rockets) and gunner (gun + closer look) and can swap seats with Y.
#[test]
fn two_people_split_rockets_and_gun_and_swap_seats() {
    let sortie = Sortie::gunship((0.0, 0.0), 0.0, 35.0);
    let mut play = HeloPlay::raid(sortie, 5, true, 0, true, Help::Easy, &Plain);
    let p1 = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::RB, pressed: button::RB, ..Default::default() };
    let p2 = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [1.0, 1.0], ..Default::default() };
    play.read_raid(&p1, Some(&p2), &Plain, 1.0 / 60.0);
    let intent = play.raid.as_ref().unwrap().intent;
    assert!(intent.rocket_pressed && intent.gun_down && intent.zoom, "pilot fires rockets, gunner fires gun & zooms");
    assert_eq!(play.pilot, 0);
    // Press Y to swap seats!
    let swap = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::Y, pressed: button::Y, ..Default::default() };
    play.read_raid(&swap, Some(&p2), &Plain, 1.0 / 60.0);
    assert_eq!(play.pilot, 1, "seats swapped");
}

/// Test 8: Sound cues synthesize distinct non-zero waveforms with no display and no playback.
#[test]
fn gun_rocket_and_metal_hit_sounds_synthesize_cleanly() {
    let bank = std::sync::Arc::new(Bank::default());
    let measure = |cue: Cue| -> (f32, f32) {
        let mut synth = Synth::new(48_000.0, bank.clone());
        let mut heard = Heard { clock: 0.0, playing: 1.0, volume: 1.0, alive: 1.0, ..Default::default() };
        let (mut l, mut r) = ([0.0f32; 512], [0.0f32; 512]);
        // Prime the initial cue baseline so the next increment triggers the cue once.
        synth.render(&heard, &mut l, &mut r);
        heard.cue(cue);
        let mut early = 0.0f32;
        let mut tail = 0.0f32;
        for chunk in 0..40 {
            heard.clock = (chunk + 1) as f32 * (512.0 / 48_000.0);
            synth.render(&heard, &mut l, &mut r);
            let e: f32 = l.iter().zip(&r).map(|(a, b)| a * a + b * b).sum();
            if chunk < 4 { early += e; } else if chunk >= 12 { tail += e; }
        }
        (early, tail)
    };
    let (cannon_early, _) = measure(Cue::Cannon);
    let (rocket_early, rocket_tail) = measure(Cue::Rocket);
    let (hit_light, _) = measure(Cue::MetalHitLight);
    let (hit_early, _) = measure(Cue::MetalHit);
    let (hit_heavy, _) = measure(Cue::MetalHitHeavy);
    let (kill1, _) = measure(Cue::Kill1);
    let (kill4, _) = measure(Cue::Kill4);
    assert!(cannon_early > 0.05, "cannon knock has strong energy: {cannon_early}");
    assert!(rocket_early > 0.05 && rocket_tail > 0.01, "rocket hiss is sustained: {rocket_early}, {rocket_tail}");
    assert!(hit_light > 0.01 && hit_early > 0.01 && hit_heavy > 0.01, "all three armour knocks ring cleanly");
    assert!(kill1 > 0.05 && kill4 > 0.05, "rising kill booms synthesize cleanly");
}

#[test]
fn armour_knocks_kill_streak_slow_mo_and_rocket_shudder() {
    let mut raid = Raid::new(21, false, 0, true, &Plain);
    raid.foes.list.clear();
    let d_id = raid.foes.spawn(Kind::Drone, v3(0.0, 0.0, 200.0), vec![], &Plain).unwrap();
    let w_id = raid.foes.spawn(Kind::Walker, v3(20.0, 0.0, 200.0), vec![], &Plain).unwrap();
    let h_id = raid.foes.spawn(Kind::Hull, v3(-20.0, 0.0, 200.0), vec![], &Plain).unwrap();
    let mut flight = HeloFlight::new(Sortie::gunship((0.0, 0.0), 0.0, 35.0), &Plain);

    // Hit drone (light) and kill it in 2 hits -> MetalHitLight + Kill1 + 0.06 s slow_mo!
    let mut out = foes::StepOut::default();
    raid.foes.apply_strikes(&[arms::Strike { at: v3(0.0, 15.0, 200.0), vel: V3::FORWARD, rocket: false, target: Some(foes::foe_target_id(d_id)), surface: None }], &mut out);
    assert!(out.hit_armour[0] && !out.hit_armour[1] && !out.hit_armour[2], "drone registers light armour hit");

    // Kill drone via rocket -> Kill1 + 0.06 s slow_mo
    raid.foes.list.clear();
    raid.foes.spawn(Kind::Drone, v3(0.0, 0.0, 200.0), vec![], &Plain);
    raid.foes.spawn(Kind::Walker, v3(15.0, 0.0, 200.0), vec![], &Plain);
    let _ = (w_id, h_id);
    // Fire a rocket pair to verify airframe shudder!
    raid.intent = hands::Intent { rocket_down: true, rocket_pressed: true, ..Default::default() };
    raid.step(&mut flight, V3::FORWARD, &Plain);
    assert!(raid.arms.shudder > 0.9, "rockets shudder the whole aircraft");

    // Verify kill streak rises within 4 s and last foe of group triggers longer slow_mo (0.22 s).
    let mut o1 = foes::StepOut::default();
    let id1 = raid.foes.list[0].id;
    raid.foes.apply_strikes(&[arms::Strike { at: v3(0.0, 15.0, 200.0), vel: V3::FORWARD, rocket: true, target: Some(foes::foe_target_id(id1)), surface: None }], &mut o1);
    assert_eq!(o1.kills, 1);
    raid.foes.list[0].alive = true; // restore so raid.step handles both via strikes cleanly
    raid.foes.list[0].hp = 1;
    raid.foes.list[1].hp = 1;
    // Place shells right onto foe 1 then foe 2.
    raid.arms.shells.push(arms::Shell { id: 901, pos: raid.foes.list[0].pos + V3::UP * 0.4, vel: V3::FORWARD * 100.0, age: 0.0 });
    raid.intent = hands::Intent::default();
    raid.step(&mut flight, V3::FORWARD, &Plain);
    let cues1 = raid.take_cues();
    assert!(cues1.contains(&Cue::Kill1), "first kill emits Kill1: {cues1:?}");
    assert!((raid.slow_mo - 0.06).abs() < 0.01, "normal kill slows for 0.06 s, got {}", raid.slow_mo);
    assert!(raid.hit_mark > 0.8 && raid.kill_mark > 0.8);

    // Second kill within 4 s is the last foe of the group -> Kill2 + longer 0.22 s slow_mo!
    let p2 = raid.foes.list[1].pos + V3::UP * (Kind::Walker.eye_height() * 0.65);
    raid.arms.shells.push(arms::Shell { id: 902, pos: p2, vel: V3::FORWARD * 100.0, age: 0.0 });
    raid.step(&mut flight, V3::FORWARD, &Plain);
    let cues2 = raid.take_cues();
    assert!(cues2.contains(&Cue::Kill2), "second kill within 4 s rises to Kill2: {cues2:?}");
    assert!(raid.slow_mo >= 0.20, "last foe of group gives longer slow moment, got {}", raid.slow_mo);
}

/// Every Turnagain Arm raid stage spawns on open water, beach, road, or flat ground (never under trees),
/// at 150–500 m fight range, and the 32 m walking crane stands level on the flat by the town.
#[test]
fn alaska_raid_stages_sit_in_the_open_with_level_crane_by_town() {
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;
    let read = |ext: &str| std::fs::read(format!("{}/../../assets/world/alaska.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read("gwp")).unwrap()).unwrap();
    let land = crate::Terrain::new(Arc::new(ground), Some(Arc::new(Towns::read(&read("gwt")).unwrap())))
        .with_roads(Some(Arc::new(Roads::read(&read("gwr")).unwrap())));

    for stage in [Stage::RunIn, Stage::Road, Stage::Flats, Stage::Town] {
        let mut raid = Raid::new(42, true, 0, true, &land);
        raid.checkpoint = stage;
        let sortie = raid.retry_checkpoint(&land);
        let start = v3(sortie.from.0, land.height(sortie.from.0, sortie.from.1) + sortie.height, sortie.from.1);
        assert!(!raid.foes.list.is_empty(), "{stage:?} spawned no foes");
        let mut min_dist = f64::MAX;
        for f in &raid.foes.list {
            assert!(land.canopy(f.pos.x, f.pos.z) <= 0.1, "{stage:?} {:?} spawned under trees at {:?}", f.kind, f.pos);
            let d = (f.pos - start).flat().length();
            min_dist = min_dist.min(d);
            if f.kind == Kind::Crane {
                let fmin = f.foot_y.iter().copied().fold(f64::MAX, f64::min);
                let fmax = f.foot_y.iter().copied().fold(f64::MIN, f64::max);
                assert!(fmax - fmin <= 0.5, "crane feet uneven on slope: {:.2} m ({:?})", fmax - fmin, f.foot_y);
            }
        }
        assert!((150.0..=550.0).contains(&min_dist), "{stage:?} nearest foe at {min_dist:.0} m (want 150–550 m)");
    }
    // Check that all foes use real Raider shapes (no makeshift Marine/Moraine/MastPiece).
    let mut raid = Raid::new(42, true, 0, true, &land);
    for stage in [Stage::RunIn, Stage::Road, Stage::Flats, Stage::Town] {
        raid.checkpoint = stage;
        raid.retry_checkpoint(&land);
        for b in raid.foes.bodies() {
            assert!(
                matches!(
                    b.shape,
                    Shape::RaiderWalker | Shape::RaiderHull | Shape::RaiderDrone | Shape::RaiderTower | Shape::RaiderCrane
                        | Shape::RaiderWalkerWreck | Shape::RaiderHullWreck | Shape::RaiderDroneWreck
                        | Shape::RaiderTowerWreck | Shape::RaiderCraneWreck
                        | Shape::RaiderPartFoot | Shape::RaiderPartPlate | Shape::RaiderPartBarrel
                        | Shape::RaiderPartRing | Shape::RaiderPartHead | Shape::SnowFence
                        | Shape::DerbyFireDrum | Shape::Boards | Shape::TimberBridge
                ),
                "unexpected makeshift shape {:?} in stage {stage:?}",
                b.shape
            );
        }
    }
}

/// Item 3 rhythm contracts: shore props (fuel drums blast towers, bridge slows advancing machines),
/// 5 s shore truck mend & refill, and silent mercy (-1 robot after 2 losses on same stage, unannounced).
#[test]
fn shore_props_truck_five_second_mend_and_silent_mercy() {
    // 1. Fuel drums beside a gun tower blast it when shot; blowing up their bridge slows ground units.
    let mut foes = foes::Foes::new(31);
    let tid = foes.spawn(Kind::Tower, v3(0.0, 0.0, 300.0), vec![], &Plain).unwrap();
    let did = foes.spawn_prop(foes::PropKind::FuelDrums, v3(10.0, 0.0, 306.0), 0.0, &Plain);
    let mut out = foes::StepOut::default();
    foes.apply_strikes(&[arms::Strike { at: v3(10.0, 1.5, 306.0), vel: V3::FORWARD, rocket: false, target: Some(foes::prop_target_id(did)), surface: None }], &mut out);
    foes.apply_strikes(&[arms::Strike { at: v3(10.0, 1.5, 306.0), vel: V3::FORWARD, rocket: false, target: Some(foes::prop_target_id(did)), surface: None }], &mut out);
    assert_eq!(out.prop_blown, Some(foes::PropKind::FuelDrums));
    let tower = foes.list.iter().find(|f| f.id == tid).unwrap();
    assert!(tower.hp <= 1, "fuel drums blast adjacent tower heavily (hp={})", tower.hp);

    let wid = foes.spawn(Kind::Walker, v3(0.0, 0.0, 500.0), vec![[0.0, 1000.0]], &Plain).unwrap();
    let bid = foes.spawn_prop(foes::PropKind::Bridge, v3(0.0, 0.0, 580.0), 0.0, &Plain);
    foes.step(v3(0.0, 40.0, 0.0), V3::ZERO, true, true, &Plain);
    let v_before = foes.list.iter().find(|f| f.id == wid).unwrap().vel.length();
    let mut bout = foes::StepOut::default();
    foes.apply_strikes(&[arms::Strike { at: v3(0.0, 1.5, 580.0), vel: V3::FORWARD, rocket: true, target: Some(foes::prop_target_id(bid)), surface: None }], &mut bout);
    assert!(foes.bridge_broken && bout.prop_blown == Some(foes::PropKind::Bridge));
    foes.step(v3(0.0, 40.0, 0.0), V3::ZERO, true, true, &Plain);
    let v_after = foes.list.iter().find(|f| f.id == wid).unwrap().vel.length();
    assert!(v_after < v_before * 0.6, "blown bridge slows advancing machines: {v_before:.2} -> {v_after:.2}");

    // 2. Landing beside a shore supply truck mends damage and refills arms in 5 seconds.
    let mut raid = Raid::new(33, false, 0, true, &Plain);
    let truck = raid.trucks[0].0;
    let mut flight = HeloFlight::new(Sortie::gunship((truck.x + 8.0, truck.z), 0.0, 2.0), &Plain);
    raid.hits_taken = 3;
    raid.arms.gun_rounds = 100;
    raid.arms.rockets_left = 4;
    for _ in 0..120 * 4 {
        flight.helo.pos = truck + v3(8.0, 1.5, 0.0);
        flight.helo.height = 1.5;
        raid.step(&mut flight, V3::FORWARD, &Plain);
    }
    assert_eq!(raid.hits_taken, 3, "not yet mended before 5 s");
    for _ in 0..120 * 2 {
        flight.helo.pos = truck + v3(8.0, 1.5, 0.0);
        flight.helo.height = 1.5;
        raid.step(&mut flight, V3::FORWARD, &Plain);
    }
    assert_eq!(raid.hits_taken, 0, "mended after 5 s beside truck");
    assert_eq!(raid.arms.gun_rounds, arms::GUN_CAPACITY);
    assert_eq!(raid.arms.rockets_left, arms::ROCKET_CAPACITY);

    // 3. Losing twice at the same stage silently spawns one robot fewer and never mentions it.
    let mut r = Raid::new(41, false, 0, true, &Plain);
    r.checkpoint = Stage::Flats;
    r.retry_checkpoint(&Plain);
    let normal_count = r.foes.alive_count();
    let mut f = HeloFlight::new(Sortie::gunship((0.0, 1000.0), 0.0, 35.0), &Plain);
    for _ in 0..2 {
        r.hits_taken = r.engine_out_hits() - 1;
        r.foes.shots.push(foes::EnemyShot { id: 77, from_foe: 1, pos: f.helo.pos, vel: V3::ZERO, age: 0.0 });
        r.step(&mut f, V3::FORWARD, &Plain);
        assert!(r.gliding);
        r.retry_checkpoint(&Plain);
        f = HeloFlight::new(Sortie::gunship((0.0, 1000.0), 0.0, 35.0), &Plain);
    }
    assert_eq!(r.stage_losses[Stage::Flats as usize], 2);
    assert_eq!(r.foes.alive_count(), normal_count - 1, "two losses at Flats silently removes one robot");
    assert!(
        r.radio.is_none_or(|line| !line.text.to_lowercase().contains("fewer") && !line.text.to_lowercase().contains("easier")),
        "mercy reduction is never announced"
    );
}

/// Item 4: Once the raid has been cleared once, each of its four parts appears on the Alaska map
/// at the place where it happens, starts with one press, keeps its best time, and repeats with the same press.
#[test]
fn completed_raid_unlocks_single_part_map_replay_with_best_time_and_one_press_again() {
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;
    let read = |ext: &str| std::fs::read(format!("{}/../../assets/world/alaska.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read("gwp")).unwrap()).unwrap();
    let land = crate::Terrain::new(Arc::new(ground), Some(Arc::new(Towns::read(&read("gwt")).unwrap())))
        .with_roads(Some(Arc::new(Roads::read(&read("gwr")).unwrap())));

    // 1. Career saves and restores per-part best times without breaking old saves.
    let mut career = Career::read(b"callsign HALO\nraid-best 4 92\n");
    assert_eq!(career.raid_part_best, [None; 4]);
    assert!(career.record_raid_part(1, 44.5));
    assert!(!career.record_raid_part(1, 51.0));
    assert!(career.record_raid_part(1, 38.2));
    assert!(career.record_raid_part(3, 52.7));
    let again = Career::read(career.write().as_bytes());
    assert_eq!(again.raid_part_best[0], None);
    assert!((again.raid_part_best[1].unwrap() - 38.2).abs() < 0.05);
    assert!((again.raid_part_best[3].unwrap() - 52.7).abs() < 0.05);

    // 2. Before clearing the raid, no raid-part pins appear on the Free Drive map; after clearing, all 4 appear.
    let mut w = crate::wheels::Wheels::free_drive(&land, None);
    w.open_map(&land);
    let before_count = w.explore.places.as_ref().unwrap().sign_count();
    w.explore.raid_unlocked = true;
    w.explore.raid_part_best = again.raid_part_best;
    w.open_map(&land);
    let after_count = w.explore.places.as_ref().unwrap().sign_count();
    assert_eq!(after_count, before_count + 4, "all four raid parts appear on the map once raid is cleared");
    // One press (A) on any of the four raid pins launches that part immediately from the map!
    for part in 0..4 {
        w.open_map(&land);
        assert!(w.explore.places.as_mut().unwrap().select_raid_part(part), "raid part {part} pin present");
        let press_a = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::A, buttons: button::A, ..Default::default() };
        w.place_input([Some(press_a), None], 1920.0, &land);
        assert_eq!(w.explore.launch_raid_part.take(), Some(part), "one press starts raid part {part}");
    }

    // 3. Playing a single part alone finishes on clear, keeps best time, and replays with the same press!
    let mut play = HeloPlay::raid_part(Stage::Road, 7, true, 0, Some(48.0), Help::Easy, &land);
    let raid = play.raid.as_mut().unwrap();
    assert_eq!(raid.solo_stage, Some(Stage::Road));
    assert_eq!(raid.stage, Stage::Road);
    // Clear every foe in Road and advance past the 0.9 s settle pause.
    raid.stage_time = 36.4;
    for f in &mut raid.foes.list {
        f.alive = false;
    }
    for _ in 0..120 * 2 {
        play.step(&land);
        if play.raid.as_ref().unwrap().solo_done.is_some() {
            break;
        }
    }
    let done = play.raid.as_ref().unwrap();
    assert!(done.solo_done.is_some(), "single part finishes on clear");
    assert!(done.solo_new_best, "36.4+ s beats 48.0 s best");
    assert!(done.solo_best.unwrap() < 40.0);

    // Same one press (A) restarts that exact part immediately with live foes!
    let press_a = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::A, buttons: button::A, ..Default::default() };
    play.read_raid(&press_a, None, &land, 1.0 / 60.0);
    play.step(&land);
    let restarted = play.raid.as_ref().unwrap();
    assert_eq!(restarted.solo_stage, Some(Stage::Road));
    assert_eq!(restarted.stage, Stage::Road);
    assert_eq!(restarted.solo_done, None);
    assert!(restarted.foes.alive_count() > 0, "same press restarts the same part with fresh machines");
}

/// Item 5: Play the raid as three people across 10 different seeds (1..=10) and print each 0.5 s as a story.
/// 1. Child (Easy): flies at nearest foe, holds trigger, never hides -> destroys something in <= 20 s & clears RunIn + Road.
/// 2. Hider (non-Easy): hides behind ridge, pops up, shoots, ducks -> destroys foes and takes at most 1 hit.
/// 3. Open hover at 60 m (non-Easy): stays exposed at 60 m -> shot down twice (glides down, retries, shot down again).
#[test]
fn three_players_play_the_raid_across_ten_beginnings() {
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;
    let read = |ext: &str| std::fs::read(format!("{}/../../assets/world/alaska.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read("gwp")).unwrap()).unwrap();
    let alaska = crate::Terrain::new(Arc::new(ground), Some(Arc::new(Towns::read(&read("gwt")).unwrap())))
        .with_roads(Some(Arc::new(Roads::read(&read("gwr")).unwrap())));

    for seed in 1u64..=10 {
        let tell = seed == 1;

        // --- 1. The child (flies at nearest foe on real Turnagain Arm, holds trigger, never hides) ---
        if tell {
            println!("\n=== STORY 1 (seed {seed}): CHILD ON TURNAGAIN ARM (Easy, holds trigger, never hides) ===");
        }
        let sortie = Sortie::gunship(START_AT, START_HEADING_DEG, START_HEIGHT_M);
        let mut play = HeloPlay::raid(sortie, seed, true, 0, true, Help::Easy, &alaska);
        let mut first_kill_at: Option<f64> = None;
        let mut cleared_two = false;
        for step in 0..120 * 150 {
            let raid = play.raid.as_ref().unwrap();
            if first_kill_at.is_none() && raid.total_kills > 0 {
                first_kill_at = Some(raid.elapsed);
            }
            if tell && step % 60 == 0 {
                let nearest = raid
                    .foes
                    .list
                    .iter()
                    .filter(|f| f.alive)
                    .min_by(|a, b| (a.pos - play.flight.helo.pos).length_sq().total_cmp(&(b.pos - play.flight.helo.pos).length_sq()));
                let desc = match nearest {
                    Some(f) => format!("{:?} at {:.0} m", f.kind, (f.pos - play.flight.helo.pos).length()),
                    None => "clear".into(),
                };
                println!(
                    "  t={:5.1}s | {:?} agl={:4.0}m spd={:4.0}m/s | foes={:2} kills={:2} hits={} beams={} | {desc}",
                    raid.elapsed,
                    raid.stage,
                    play.flight.helo.height,
                    play.flight.helo.vel.flat().length(),
                    raid.foes.alive_count(),
                    raid.total_kills,
                    raid.hits_taken,
                    raid.foes.beams.len(),
                );
            }
            if raid.stage >= Stage::Flats {
                cleared_two = true;
                break;
            }
            assert!(
                !raid.downed,
                "seed {seed}: child was downed in {:?} at t={:.1}s (kills={}, hits={})",
                raid.stage,
                raid.elapsed,
                raid.total_kills,
                raid.hits_taken
            );
            let target = raid
                .foes
                .list
                .iter()
                .filter(|f| f.alive)
                .min_by(|a, b| (a.pos - play.flight.helo.pos).length_sq().total_cmp(&(b.pos - play.flight.helo.pos).length_sq()))
                .map(|f| f.pos)
                .unwrap_or(play.flight.helo.pos + V3::from_heading(deg(START_HEADING_DEG), 0.0) * 400.0);
            if step % 2 == 0 {
                let input = child_input(Device::Pad, &play.flight, target, step / 2);
                play.read_raid(&input, None, &alaska, 1.0 / 60.0);
            }
            play.step(&alaska);
        }
        let r = play.raid.as_ref().unwrap();
        let fk = first_kill_at.unwrap_or(999.0);
        assert!(
            fk <= 20.0,
            "seed {seed}: child first kill took {fk:.1} s (must be <= 20 s)"
        );
        assert!(
            cleared_two,
            "seed {seed}: child only reached {:?} (alive={}, kills={}, hits={})",
            r.stage,
            r.foes.alive_count(),
            r.total_kills,
            r.hits_taken
        );

        // --- 2. Somebody who hides behind the ridge and pops up (non-Easy) ---
        if tell {
            println!("\n=== STORY 2 (seed {seed}): POP-UP HIDER BEHIND RIDGE (non-Easy) ===");
        }
        let mut hider = Raid::new(seed + 100, false, 0, true, &RidgeLand);
        hider.foes.list.clear();
        let mut rng = guns_core::Rng::stream(seed, "story hider", 0);
        let j = |r: &mut guns_core::Rng, s: f64| (r.unit() - 0.5) * 2.0 * s;
        hider.foes.spawn(Kind::Tower, v3(-45.0 + j(&mut rng, 20.0), 0.0, 510.0 + j(&mut rng, 25.0)), vec![], &RidgeLand);
        hider.foes.spawn(Kind::Tower, v3(45.0 + j(&mut rng, 20.0), 0.0, 535.0 + j(&mut rng, 25.0)), vec![], &RidgeLand);
        hider.foes.spawn(Kind::Walker, v3(j(&mut rng, 35.0), 0.0, 485.0 + j(&mut rng, 20.0)), vec![], &RidgeLand);
        let mut hflight = HeloFlight::new(Sortie::gunship((0.0, 0.0), 0.0, 20.0), &RidgeLand);
        let mut htick = 0u32;
        for cycle in 0..5 {
            // Lateral bob behind ridge (each pop-up emerges from a different spot along the ridge!).
            let x_spot = (cycle as f64 - 2.0) * 42.0;
            // Duck behind 55 m ridge for 2.2 s -> crest gets suppressed blindly, hider stays safe.
            for _ in 0..264 {
                hflight.helo.pos = v3(x_spot, 18.0, 0.0);
                hflight.helo.vel = V3::ZERO;
                hider.intent = hands::Intent::default();
                hider.step(&mut hflight, V3::FORWARD, &RidgeLand);
                if tell && htick.is_multiple_of(60) {
                    println!(
                        "  t={:5.1}s | HIDING x={:5.0}m y=18m | foes={} kills={} hits={} beams={} foe_shots={}",
                        hider.elapsed,
                        x_spot,
                        hider.foes.alive_count(),
                        hider.total_kills,
                        hider.hits_taken,
                        hider.foes.beams.len(),
                        hider.foes.shots.len(),
                    );
                }
                htick += 1;
            }
            if hider.foes.alive_count() == 0 {
                break;
            }
            // Pop up cleanly for 1.35 s, fire a rocket pair + gun burst, then duck back!
            let target = hider
                .foes
                .list
                .iter()
                .find(|f| f.alive)
                .map(|f| f.pos + V3::UP * (f.kind.eye_height() * 0.6))
                .unwrap_or(v3(0.0, 8.0, 520.0));
            let pop_pos = v3(x_spot, 122.0, 0.0);
            let sight = (target - pop_pos).unit();
            let heading = (target - pop_pos).flat().heading();
            hflight.helo.att = Quat::from_heading_pitch_bank(heading, -0.05, 0.0);
            for t in 0..162 {
                hflight.helo.pos = pop_pos;
                hflight.helo.vel = V3::ZERO;
                hider.intent = hands::Intent {
                    gun_down: true,
                    rocket_down: t < 8,
                    rocket_pressed: t == 0,
                    ..Default::default()
                };
                hider.step(&mut hflight, sight, &RidgeLand);
                if tell && htick.is_multiple_of(60) {
                    println!(
                        "  t={:5.1}s | POP-UP x={:5.0}m y=122m | foes={} kills={} hits={} beams={} foe_shots={}",
                        hider.elapsed,
                        x_spot,
                        hider.foes.alive_count(),
                        hider.total_kills,
                        hider.hits_taken,
                        hider.foes.beams.len(),
                        hider.foes.shots.len(),
                    );
                }
                htick += 1;
            }
        }
        assert!(
            hider.hits_taken <= 1,
            "seed {seed}: pop-up hider took {} hits (must be <= 1)",
            hider.hits_taken
        );
        assert!(
            hider.total_kills >= 1,
            "seed {seed}: pop-up hider should destroy at least one machine"
        );

        // --- 3. Somebody who stays in the open at 60 m (non-Easy) -> shot down twice ---
        if tell {
            println!("\n=== STORY 3 (seed {seed}): STAYING IN THE OPEN AT 60 m (non-Easy) ===");
        }
        let mut open = Raid::new(seed + 200, false, 0, true, &Plain);
        open.checkpoint = Stage::Flats;
        let mut oflight = HeloFlight::new(open.retry_checkpoint(&Plain), &Plain);
        let mut shoot_downs = 0u32;
        for otick in 0u32..120 * 110 {
            if !open.gliding && !open.downed {
                // Hover dead in the open at 60 m AGL, 260 m in front of the flats group!
                let focus = open.focus_point().unwrap_or(v3(0.0, 0.0, 1450.0));
                oflight.helo.pos = v3(focus.x, 60.0, focus.z - 260.0);
                oflight.helo.vel = V3::ZERO;
                oflight.helo.height = 60.0;
                open.intent = hands::Intent::default();
                open.step(&mut oflight, V3::FORWARD, &Plain);
            } else if open.gliding && !open.downed {
                let mut ask = crate::helo::Ask::default();
                open.adjust_ask(&mut ask, &oflight, &Plain);
                oflight.step(&ask, &Plain);
                open.step(&mut oflight, V3::FORWARD, &Plain);
                if open.downed {
                    shoot_downs += 1;
                    if tell {
                        println!(
                            "  t={:5.1}s | *** SHOT DOWN #{shoot_downs} (downed safely, rescue truck arriving) ***",
                            open.elapsed
                        );
                    }
                    if shoot_downs >= 2 {
                        break;
                    }
                    // Retry with one press and hover in the open at 60 m again!
                    let sortie = open.retry_checkpoint(&Plain);
                    oflight = HeloFlight::new(sortie, &Plain);
                }
            }
            if tell && otick.is_multiple_of(60) {
                println!(
                    "  t={:5.1}s | OPEN 60m | agl={:4.0}m hits={}/{} gliding={} downed={} beams={} foe_shots={} downs={}",
                    open.elapsed,
                    oflight.helo.height,
                    open.hits_taken,
                    open.engine_out_hits(),
                    open.gliding,
                    open.downed,
                    open.foes.beams.len(),
                    open.foes.shots.len(),
                    shoot_downs,
                );
            }
        }
        assert_eq!(
            shoot_downs, 2,
            "seed {seed}: hovering in the open at 60 m was shot down {shoot_downs} times (must be 2)"
        );
    }
}
