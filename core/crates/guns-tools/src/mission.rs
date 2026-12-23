//! `guns mission FOLDER [WIDTHxHEIGHT] [keyboard|pad|remote|touch] [first|regular|expert|perfect|bad-NAME] [exposures] [detail] [only]`
//!
//! Flies the photograph mission through the app with a scripted player and keeps what the player sees: the
//! title, the valley, the moment itself, the film, each photograph and the results. The `bad-` players do
//! one thing wrong each: `belly`, `high`, `never`, `close` and `gear`.

use crate::offscreen::Stage;
use guns_app::mission::Stage as Part;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Assets, Page};
use guns_core::{Device, DeviceInput, key};
use guns_render::Quality;

const DT: f64 = 1.0 / 60.0;

/// What a bad player does to the hands of a good one.
fn spoil(how: &str, app: &App, input: &mut DeviceInput) {
    let Some(run) = app.run().filter(|_| app.page() == Page::Flying) else { return };
    let jet = &app.frame().player;
    let Some(p) = run.photographs() else { return };
    let (soon, _) = p.meeting(jet);
    match how {
        "belly" if (-1.0..2.6).contains(&soon) => input.keys = key::LEFT,
        "high" => input.keys = input.keys & !key::DOWN & !key::UP | if jet.pos.y < 1_500.0 && jet.vel.elevation() < 0.25 { key::DOWN } else if jet.pos.y > 1_550.0 { key::UP } else { 0 },
        "never" if run.age > 9.0 => input.keys = if run.age < 13.0 { key::LEFT | key::DOWN } else { 0 },
        // Straight at her.
        "close" if (0.0..9.0).contains(&soon) => {
            let to = p.eye() + guns_core::V3::UP * 12.0 - jet.pos;
            let aside = guns_core::math::wrap_pi(to.heading() - jet.vel.heading());
            let up = to.elevation() - jet.vel.elevation();
            input.keys = if aside > 0.01 { key::RIGHT } else if aside < -0.01 { key::LEFT } else { 0 } | if up > 0.012 { key::DOWN } else if up < -0.012 { key::UP } else { 0 };
        }
        "gear" if (0.5..0.52).contains(&run.age) => input.keys_pressed |= key::G,
        _ => {}
    }
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "push") {
        return crate::push::run(&args[1..]);
    }
    if let Some(id) = args.first().filter(|a| ["low", "flypast", "hold", "loop", "trail", "closed", "halo"].contains(&a.as_str())) {
        return crate::push::timed(id, &args[1..]);
    }
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let word = |i: usize, usual: &str| args.get(i).map_or(usual.to_string(), Clone::clone);
    let device = match word(2, "keyboard").as_str() {
        "pad" => Device::Pad,
        "remote" => Device::Remote,
        "touch" => Device::Touch,
        _ => Device::Keyboard,
    };
    let how = word(3, "expert");
    let bad = how.strip_prefix("bad-").unwrap_or("").to_string();
    let skill = match how.as_str() {
        "first" => Skill::First,
        "regular" => Skill::Regular,
        "perfect" => Skill::Perfect,
        _ => Skill::Expert,
    };
    let exposures: u32 = word(4, "48").parse().expect("a number of exposures");
    let quality = if word(5, "1") == "1" { Quality::MAC } else { Quality::TV };
    let mut stage = Stage::open(size, quality);
    let assets = Assets::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref()).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase", false);
    app.bring_to_life(stage.land());
    // Which light: a mission's name in the list.
    if let Ok(light) = std::env::var("GUNS_LIGHT") {
        assert!(app.begin_mission(&light), "no mission is called {light}");
    }
    app.offer_saving();
    crate::phone(&mut app, device, size);
    stage.clouds(&app.scene().weather);
    let mut player = Player::new(device, skill);
    let mut time = 1.0;
    let mut kept: Vec<String> = Vec::new();
    // Only pictures whose names have this in them.
    let only = word(6, "");
    let save = |stage: &mut Stage, app: &mut App, kept: &mut Vec<String>, name: String| {
        if !kept.contains(&name) {
            stage.play(app, exposures).save(&format!("{folder}/{name}.png"));
            if app.exposing(size).is_some() {
                std::fs::write(format!("{folder}/{name}-saved.png"), stage.saved().expect("a photograph")).expect("a writable folder");
            }
            println!("{name}");
            kept.push(name);
        }
    };
    let mut was = None;
    for _ in 0..(6.0 * 60.0 / DT) as u32 {
        let mut input = player.input(&app, DT);
        spoil(&bad, &app, &mut input);
        time += DT;
        app.advance(time, &input);
        let Some(run) = app.run() else { break };
        let (pass, age, part) = (run.photographs().map_or(0, |p| p.pass), run.age, run.stage);
        let (soon, _) = run.photographs().map_or((0.0, 0.0), |p| p.meeting(&app.frame().player));
        if was != Some((pass, part)) {
            was = Some((pass, part));
            stage.receive(app.company());
            stage.land().next = app.next_eye();
            let first = stage.choose_land(&app.scene());
            println!("pass {} {part:?}: choosing the land after the jump {first:.1} ms, then {:.1} ms", pass + 1, stage.choose_land(&app.scene()));
        }
        // What the display would have drawn meanwhile.
        if stage.land().next.is_some() {
            stage.choose_land(&app.scene());
        }
        // Each picture needs a few before it, for the light and the clouds to settle.
        let lead = if part == Part::Fly && pass == 0 && age < 2.0 { 1.2 } else { 0.2 };
        let moment = |at: f64, t: f64| if t < at && t >= at - lead { Some(false) } else if t >= at && t < at + 2.0 * DT { Some(true) } else { None };
        let wanted = match part {
            Part::Fly if pass == 0 => moment(1.6, age).map(|now| (now, "1-title".to_string()))
                .or(moment(11.0, age).map(|now| (now, "2-valley".into())))
                .or(moment(-3.0, -soon).map(|now| (now, "3-before".into())))
                .or(moment(-1.7, -soon).map(|now| (now, "3b-call".into())))
                .or(moment(-0.5, -soon).map(|now| (now, "4-moment".into()))),
            Part::Fly => moment(-0.8, -soon).map(|now| (now, format!("5-pass-{}", pass + 1))),
            Part::Film => moment(1.7, age).map(|now| (now, format!("6-film-{}", pass + 1))),
            Part::Print => moment(1.4, age).filter(|now| *now).map(|now| (now, format!("7-photo-{}", pass + 1))),
            Part::Done => moment(1.0, age).filter(|now| *now).map(|now| (now, "8-results".into())),
        };
        match wanted.filter(|(_, name)| name.contains(&only)) {
            Some((true, name)) => {
                if part == Part::Print && !kept.contains(&name) {
                    let p = app.run().and_then(|r| r.photographs()?.photo(Part::Print).cloned()).expect("a photograph");
                    println!("{:.0}  {}  {:?}\n    {:?}", p.score, p.caption.text, p.facts, p.sight);
                }
                save(&mut stage, &mut app, &mut kept, name);
            }
            Some((false, _)) => {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            None => {}
        }
        if part == Part::Done && age > 1.2 {
            break;
        }
    }
    println!("{:?}", app.record());
}
