//! `guns race DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]`: flies the air race over Alaskan water and keeps pictures of
//! the start, a level gate, a pylon bursting and folding, the finish card, and 4-player split-screen with ghosts.

use crate::offscreen::Stage;
use guns_app::race::guest::{Guest, Skill};
use guns_app::race::rules::Phase;
use guns_app::{App, Craft, CraftAssets, Go, Plain};
use guns_core::{Device, DeviceInput, Held, button};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let [dir, rest @ ..] = args else {
        eprintln!("usage: guns race DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]");
        std::process::exit(2);
    };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "0") { Quality::TV } else { Quality::MAC } };
    std::fs::create_dir_all(dir).expect("a folder to write in");

    let mut stage = Stage::open(size, quality);
    let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    let files = guns_app::Assets::read_for(folder, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let craft = CraftAssets::read(Craft::Cub, folder).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));

    let mut app = App::new(Box::new(ground), b"begun yes\nover alaska-knik\nview chase", false);
    app.bring_to_life(stage.land());
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::AirRace, &none);
    app.wants();
    stage.bring(&mut app, &craft);
    stage.clouds(&app.scene().weather);

    let save = |stage: &mut Stage, app: &mut App, name: &str| {
        for _ in 0..3 {
            stage.draw_app(app);
        }
        let path = format!("{dir}/{name}.png");
        stage.picture_of(app).save(&path);
        println!("{path}");
    };

    // 1. Clean solo lap over real Knik Arm: capture start, flying through Gate 2, and the finish card.
    let mut guest = Guest::new(Device::Pad, Skill::Expert);
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let (mut got_start, mut got_gate, mut got_finish) = (false, false, false);
    for _ in 0..60 * 115 {
        let input = {
            let race = app.race().expect("in race");
            guest.input(race, 0, &Plain, dt)
        };
        t += dt;
        app.advance(t, &input);
        stage.cut(&mut app);

        let (phase, next_gate, dist) = {
            let r = app.race().expect("in race");
            let d = r.to_next(0, &Plain).map_or(9999.0, |(_, d)| d);
            (r.first().state.phase, r.first().state.next_gate, d)
        };

        if !got_start && phase == Phase::LeadIn && dist < 130.0 {
            save(&mut stage, &mut app, "01-start");
            got_start = true;
        }
        if !got_gate && next_gate == 2 && dist < 52.0 {
            save(&mut stage, &mut app, "02-gate");
            got_gate = true;
        }
        if !got_finish && app.race().is_some_and(|r| r.first().state.ready_for_again()) {
            save(&mut stage, &mut app, "04-finish");
            got_finish = true;
            break;
        }
    }
    assert!(got_start && got_gate && got_finish, "captured start={got_start} gate={got_gate} finish={got_finish}");

    // 2. Deliberate pylon burst on Gate 1: capture shortly after wing impact so burst puffs & folding pylon fill the view.
    app.fly_to(Go::AirRace, &none);
    let mut clipper = Guest::new(Device::Pad, Skill::Expert);
    clipper.clip_gate = Some(1);
    let mut burst_frames: Option<u32> = None;
    for _ in 0..60 * 25 {
        let input = {
            let race = app.race().expect("in race");
            clipper.input(race, 0, &Plain, dt)
        };
        t += dt;
        app.advance(t, &input);
        stage.cut(&mut app);
        if burst_frames.is_none() && app.race().is_some_and(|r| r.first().state.hits >= 1) {
            burst_frames = Some(0);
        }
        if let Some(n) = &mut burst_frames {
            *n += 1;
            if *n == 8 {
                save(&mut stage, &mut app, "03-burst");
                break;
            }
        }
    }
    assert!(burst_frames.is_some(), "captured pylon burst");

    // 3. Four-player split-screen with non-colliding coloured ghosts.
    app.fly_to(Go::AirRace, &none);
    // Join pads 1..4 on the couch so all 4 split-screen panes come alive.
    for i in 0..4u32 {
        t += dt;
        let held: Vec<Held> = (0..=i)
            .map(|id| Held {
                id: id + 1,
                model: 3,
                input: DeviceInput {
                    device: Device::Pad as u32,
                    pads: 4,
                    buttons: if id == i { button::A } else { 0 },
                    pressed: if id == i { button::A } else { 0 },
                    ..Default::default()
                },
            })
            .collect();
        app.advance_all(t, &held);
        stage.cut(&mut app);
    }
    let mut guests = [
        Guest::new(Device::Pad, Skill::Expert),
        Guest::new(Device::Pad, Skill::Regular),
        Guest::new(Device::Pad, Skill::Beginner),
        Guest::new(Device::Pad, Skill::Regular),
    ];
    for _ in 0..60 * 5 {
        let held: Vec<Held> = {
            let race = app.race().expect("4p race");
            (0..4)
                .map(|i| Held { id: i as u32 + 1, model: 3, input: guests[i].input(race, i, &Plain, dt) })
                .collect()
        };
        t += dt;
        app.advance_all(t, &held);
        stage.cut(&mut app);
    }
    save(&mut stage, &mut app, "05-split");
}
