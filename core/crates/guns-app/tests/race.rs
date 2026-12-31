//! End-to-end tests of the Air Race mode: three pilot skills, determinism, ghost & best lap,
//! pad/keyboard/remote controls, menu access, pylon bursts & penalties, and simulation step budget.

use guns_app::race::guest::{Guest, Skill};
use guns_app::race::rules::{Phase, Reason};
use guns_app::race::AirRace;
use guns_app::{App, Craft, Go, Land, Page, Plain};
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_render::guns_life::Shape;
use guns_render::guns_world::{Ground, Pack};
use std::sync::Arc;
use std::time::Instant;

fn alaska() -> Arc<Ground> {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).expect("alaska.gwp");
    Arc::new(Ground::read(&Pack::open(&bytes).expect("pack")).expect("ground"))
}

fn fly_scripted(land: &dyn Land, skill: Skill, device: Device) -> (AirRace, Vec<DeviceInput>) {
    let mut race = AirRace::new(land, None, None);
    let mut guest = Guest::new(device, skill);
    let mut recorded = Vec::new();
    for _ in 0..16_000 {
        let input = guest.input(&race, 0, land, DT);
        recorded.push(input);
        let _ = race.read(&[Some(input), None, None, None], land, DT);
        race.step(land);
        if race.first().state.phase.is_over() {
            break;
        }
    }
    (race, recorded)
}

#[test]
fn three_skills_finish_on_alaska_and_better_is_faster() {
    let land = alaska();
    let mut totals = Vec::new();
    for skill in Skill::ALL {
        let (race, _) = fly_scripted(&land, skill, Device::Pad);
        let s = &race.first().state;
        assert_eq!(s.phase, Phase::Finished, "{skill:?} did not finish: {:?}", s.phase);
        assert!(s.clock >= 60.0 && s.clock <= 95.0, "{skill:?} lap {:.2}s", s.clock);
        totals.push((skill, s.clock, s.penalty, s.total()));
    }
    assert!(totals[2].3 < totals[1].3, "Expert ({:?}) should beat Regular ({:?})", totals[2], totals[1]);
    assert!(totals[1].3 < totals[0].3, "Regular ({:?}) should beat Beginner ({:?})", totals[1], totals[0]);
    assert!((60.0..=90.0).contains(&totals[2].3), "Expert total {:.2}s outside 60..90s", totals[2].3);
}

#[test]
fn same_hands_give_the_same_lap() {
    let (a, inputs) = fly_scripted(&Plain, Skill::Expert, Device::Pad);
    assert_eq!(a.first().state.phase, Phase::Finished);

    let mut b = AirRace::new(&Plain, None, None);
    for input in &inputs {
        let _ = b.read(&[Some(*input), None, None, None], &Plain, DT);
        b.step(&Plain);
    }
    assert_eq!(b.first().state.phase, Phase::Finished);
    assert_eq!(a.first().state.clock.to_bits(), b.first().state.clock.to_bits());
    assert_eq!(a.first().state.penalty.to_bits(), b.first().state.penalty.to_bits());
    assert_eq!(a.first().cub.pos, b.first().cub.pos);
    assert_eq!(a.first().cub.vel, b.first().cub.vel);
    assert_eq!(a.first().cub.att, b.first().cub.att);
}

#[test]
fn best_lap_is_kept_and_its_ghost_flies_on_lap_two() {
    let land = alaska();
    let mut app = App::new(Box::new(Arc::clone(&land)), b"begun yes\nhelp off", false);
    app.arrives(Craft::Cub, true);
    app.fly_to(Go::AirRace, &DeviceInput::default());
    assert_eq!(app.page(), Page::Flying);
    assert!(app.race().is_some());

    let mut guest = Guest::new(Device::Pad, Skill::Expert);
    let mut t = 1.0;
    let dt = 1.0 / 60.0;
    for _ in 0..8_000 {
        let input = {
            let race = app.race().expect("in race");
            guest.input(race, 0, &land, dt)
        };
        t += dt;
        app.advance(t, &input);
        if app.race().is_some_and(|r| r.first().state.ready_for_again()) {
            break;
        }
    }
    let lap1_total = app.race().expect("race").first().state.total();
    assert_eq!(app.race().expect("race").first().state.phase, Phase::Finished);
    assert!(app.race().expect("race").ghost.is_some(), "best lap ghost recorded");
    assert!(app.career.quickest(Go::AirRace).is_some_and(|q| (q - lap1_total).abs() < 1e-6));

    // Press AGAIN via pad A button: starts a fresh lap with the ghost flying alongside.
    let press = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::A, pressed: button::A, ..Default::default() };
    t += dt;
    app.advance(t, &press);
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    for _ in 0..360 {
        t += dt;
        app.advance(t, &idle);
    }
    let race2 = app.race().expect("lap 2");
    assert_eq!(race2.first().state.phase, Phase::Racing, "crossed start on lap 2");
    assert!(race2.ghost.is_some(), "ghost kept across AGAIN");
    let bodies = race2.bodies(0, &land);
    let ghost_bodies: Vec<_> = bodies.iter().filter(|b| b.shape == Shape::Cub).collect();
    assert_eq!(ghost_bodies.len(), 1, "ghost aircraft is drawn on lap 2");
    assert!(ghost_bodies[0].at.y > 5.0, "ghost is flying above water at {:?}", ghost_bodies[0].at);
}

#[test]
fn remote_keyboard_and_pad_all_fly_and_control_speed() {
    // Television remote: Middle faster, Play/Pause slower, ring rolls and bank stays when released.
    let mut race = AirRace::new(&Plain, None, None);
    let remote = |left: [f32; 2], buttons: u32, pressed: u32| DeviceInput {
        device: Device::Remote as u32,
        left,
        buttons,
        pressed,
        touching: guns_app::remote::TURNED,
        ..Default::default()
    };
    // Slow down with Play/Pause held.
    let start_th = race.first().hands.throttle;
    for _ in 0..90 {
        let _ = race.read(&[Some(remote([0.0, 0.0], button::PLAY_PAUSE, 0)), None, None, None], &Plain, DT);
        race.step(&Plain);
    }
    let slowed = race.first().hands.throttle;
    assert!(slowed < start_th - 0.15, "Play/Pause slows remote: {start_th} -> {slowed}");

    // Speed back up with Middle click.
    let _ = race.read(&[Some(remote([0.0, 0.0], button::CLICK, button::CLICK)), None, None, None], &Plain, DT);
    for _ in 0..90 {
        let _ = race.read(&[Some(remote([0.0, 0.0], button::CLICK, 0)), None, None, None], &Plain, DT);
        race.step(&Plain);
    }
    assert!(race.first().hands.throttle > slowed + 0.25, "Middle speeds remote back up");

    // Roll right, then let go: bank stays (not on rails).
    for _ in 0..45 {
        let _ = race.read(&[Some(remote([0.75, 0.0], 0, 0)), None, None, None], &Plain, DT);
        race.step(&Plain);
    }
    let (_, _, bank_after_roll) = race.first().cub.att.heading_pitch_bank();
    assert!(bank_after_roll.to_degrees() > 25.0, "remote rolls aircraft: {:.1}°", bank_after_roll.to_degrees());
    for _ in 0..120 {
        let _ = race.read(&[Some(remote([0.0, 0.0], 0, 0)), None, None, None], &Plain, DT);
        race.step(&Plain);
    }
    let (_, _, bank_held) = race.first().cub.att.heading_pitch_bank();
    assert!(bank_held.to_degrees() > 15.0, "bank stays where remote leaves it: {:.1}°", bank_held.to_degrees());

    // Keyboard flies through W/S and arrow keys.
    let mut kb_race = AirRace::new(&Plain, None, None);
    let kb_slow = DeviceInput { device: Device::Keyboard as u32, keys: key::S | key::RIGHT, ..Default::default() };
    for _ in 0..60 {
        let _ = kb_race.read(&[Some(kb_slow), None, None, None], &Plain, DT);
        kb_race.step(&Plain);
    }
    assert!(kb_race.first().hands.throttle < 0.75, "S key slows keyboard racer");
    assert!(kb_race.first().cub.att.heading_pitch_bank().2.to_degrees() > 20.0, "RIGHT arrow rolls keyboard racer");

    // Scripted remote pilot finishes the whole course.
    let (remote_finish, _) = fly_scripted(&Plain, Skill::Regular, Device::Remote);
    assert_eq!(remote_finish.first().state.phase, Phase::Finished, "remote pilot finishes the course");
}

#[test]
fn pylon_hit_bursts_adds_penalty_and_three_hits_ends_run() {
    let mut race = AirRace::new(&Plain, None, None);
    let mut guest = Guest::new(Device::Pad, Skill::Expert);
    guest.clip_gate = Some(1);
    let mut saw_burst = false;
    for _ in 0..3_000 {
        let input = guest.input(&race, 0, &Plain, DT);
        let _ = race.read(&[Some(input), None, None, None], &Plain, DT);
        race.step(&Plain);
        if race.first().state.hits >= 1 {
            saw_burst = true;
            assert!(!race.puffs(0, race.first().cub.pos, &Plain).is_empty(), "pylon burst creates fabric puffs");
            assert!(race.first().state.pylons.iter().any(|p| p.burst.is_some()), "clipped pylon folds");
            assert!(race.first().state.penalty >= 3.0, "pylon hit adds 3s penalty");
            let cues = race.take_cues();
            assert!(!cues.is_empty(), "pylon hit emits sound cues");
            break;
        }
    }
    assert!(saw_burst, "scripted clip hit Gate 1 pylon");

    // Verify 3 hits ends the run quickly and lights AGAIN.
    let mut race2 = AirRace::new(&Plain, None, None);
    let mut guest2 = Guest::new(Device::Pad, Skill::Expert);
    for target_gate in [1usize, 2, 3, 4] {
        guest2.clip_gate = Some(target_gate);
        for _ in 0..1_200 {
            let input = guest2.input(&race2, 0, &Plain, DT);
            let _ = race2.read(&[Some(input), None, None, None], &Plain, DT);
            race2.step(&Plain);
            if race2.first().state.phase == Phase::Disqualified(Reason::TooManyHits)
                || race2.first().state.next_gate > target_gate
            {
                break;
            }
        }
        if race2.first().state.phase.is_over() {
            break;
        }
    }
    assert_eq!(race2.first().state.phase, Phase::Disqualified(Reason::TooManyHits));
    for _ in 0..60 {
        race2.step(&Plain);
    }
    assert!(race2.first().state.ready_for_again(), "AGAIN is lit within 0.5 s after disqualification");
}

#[test]
fn menu_reaches_air_race_under_what_there_is_to_do() {
    assert_eq!(Go::read("alaska-race"), Some(Go::AirRace));
    assert_eq!(Go::AirRace.name(true), "AIR RACE");
    let mut app = App::new(Box::new(alaska()), b"begun yes\nhelp off", false);
    app.fly_to(Go::AirRace, &DeviceInput::default());
    assert_eq!(app.wants(), Some(Craft::Cub));
    app.arrives(Craft::Cub, true);
    assert!(app.race().is_some());
    assert_eq!(app.page(), Page::Flying);
}

#[test]
fn step_cost_is_inside_simulation_budget() {
    let mut race = AirRace::new(&Plain, None, None);
    let mut guest = Guest::new(Device::Pad, Skill::Expert);
    let inputs: Vec<DeviceInput> = (0..1_200)
        .map(|_| {
            let i = guest.input(&race, 0, &Plain, DT);
            let _ = race.read(&[Some(i), None, None, None], &Plain, DT);
            race.step(&Plain);
            i
        })
        .collect();
    let mut timed = AirRace::new(&Plain, None, None);
    let start = Instant::now();
    for i in &inputs {
        let _ = timed.read(&[Some(*i), None, None, None], &Plain, DT);
        timed.step(&Plain);
    }
    let per_step_us = start.elapsed().as_secs_f64() * 1e6 / inputs.len() as f64;
    // Budget in docs/game/budgets.md: 1/120 s step well under 1 ms (1,000 us).
    assert!(per_step_us < 1_000.0, "mean race step {per_step_us:.1} us exceeds 1 ms budget");
}

#[test]
fn two_to_four_players_split_screen_with_non_colliding_ghosts() {
    for count in [2usize, 3, 4] {
        let mut race = AirRace::new(&Plain, None, None);
        let people = std::array::from_fn(|i| i < count);
        race.meet(people, &Plain);
        assert_eq!(race.panes().len(), count);
        assert_eq!(race.racers.len(), count);
        for pane in 0..count {
            let ghosts: Vec<_> = race.bodies(pane, &Plain).into_iter().filter(|b| b.shape == Shape::Cub).collect();
            assert_eq!(ghosts.len(), count - 1, "pane {pane} of {count} should see {} ghost rivals", count - 1);
        }
    }

    // Two racers occupying the exact same airspace pass straight through each other without colliding.
    let mut overlap = AirRace::new(&Plain, None, None);
    overlap.meet([true, true, false, false], &Plain);
    let pos0 = overlap.racers[0].cub.pos;
    overlap.racers[1].cub.pos = pos0;
    for _ in 0..120 {
        overlap.step(&Plain);
    }
    assert!(overlap.racers[0].cub.broken.is_none());
    assert!(overlap.racers[1].cub.broken.is_none());

    // Three racers of different skills race together on one screen; standings rank Expert, Regular, Beginner.
    let mut three = AirRace::new(&Plain, None, None);
    three.meet([true, true, true, false], &Plain);
    let mut guests = [
        Guest::new(Device::Pad, Skill::Beginner),
        Guest::new(Device::Pad, Skill::Regular),
        Guest::new(Device::Pad, Skill::Expert),
    ];
    for _ in 0..16_000 {
        let ins: [Option<DeviceInput>; 4] = [
            Some(guests[0].input(&three, 0, &Plain, DT)),
            Some(guests[1].input(&three, 1, &Plain, DT)),
            Some(guests[2].input(&three, 2, &Plain, DT)),
            None,
        ];
        let _ = three.read(&ins, &Plain, DT);
        three.step(&Plain);
        if three.racers.iter().all(|r| r.state.phase.is_over()) {
            break;
        }
    }
    for (i, r) in three.racers.iter().enumerate() {
        assert_eq!(r.state.phase, Phase::Finished, "racer {i} did not finish");
    }
    let standings = three.standings(&Plain);
    assert_eq!(standings, vec![2, 1, 0], "expected Expert (2), Regular (1), Beginner (0)");
}

#[test]
fn app_split_screen_panes_and_overlay_work_for_two_to_four_players() {
    let land = alaska();
    for count in [2usize, 3, 4] {
        let mut app = App::new(Box::new(Arc::clone(&land)), b"begun yes\nhelp off", false);
        app.arrives(Craft::Cub, true);
        app.start_race_panes(count);
        assert_eq!(app.panes(), count);
        let overlay = app.overlay((1280, 720));
        assert!(overlay.mark() > 0, "{count}-player overlay draws HUD");
    }
}

