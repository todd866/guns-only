//! The helicopter, its ship and its missions.
//!
//! `guns helo time [ASSETS] [SETTING]` says how long pictures take on this machine, at the sizes of `guns time`.
//!
//! `guns helo app DIRECTORY [WIDTHxHEIGHT] [detail]` goes through the game itself: the menu, the wait and the start of
//! every trip.
//!
//! `guns helo NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws one of the named pictures, or `all`. Models come
//! from core/assets, or from the workshop when the variable HELO_MODELS names it. HELO_BAKED names a folder of
//! textures from `guns bake`, to be used instead.

use crate::jets::{load_aircraft, models, read};
use crate::land::{assets, load_land};
use crate::offscreen::Stage;
use guns_app::helo::{HeloFlight, Sortie};
use guns_app::helo_guest::Guest;
use guns_app::helo_view::{HeloChase, Seen as Written, cockpit, write};
use guns_core::frame::{Rotors, Surfaces};
use guns_app::{App, Craft, CraftAssets, Go};
use guns_core::{Device, DeviceInput, button};
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, units::deg, v3};
use guns_render::jets::CockpitFiles;
use guns_render::guns_world::maps;
use guns_render::land::Season;
use guns_render::overlay::Overlay;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};
use guns_flight::helo::jobs::Stage as Job;
use std::path::{Path, PathBuf};

/// Pictures of the aircraft alone against the sky.
const STUDIO: [&str; 17] = ["seat", "seat-left", "seat-down", "seat-right", "seat-up", "seat-back", "seat-lean", "seat-dusk", "seat-night", "quarter", "side", "right", "behind", "above", "below", "nose", "parked"];

pub fn folder() -> PathBuf {
    std::env::var_os("HELO_MODELS").map_or_else(models, PathBuf::from)
}

pub fn load(stage: &mut Stage, dir: &Path) {
    let baked = std::env::var_os("HELO_BAKED").map(PathBuf::from);
    let paint = [(Livery::Army, "heron_army_color.webp".into()), (Livery::Navy, "heron_navy_color.webp".into())];
    load_aircraft(stage, JetKind::Heron, "heron", |file| read(dir, baked.as_deref(), "heron", file), &paint).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let ship = |file: &str| read(dir, baked.as_deref(), "ship", file).or_else(|_| read(&crate::jets::workshop(), None, "ship", file));
    load_aircraft(stage, JetKind::Ship, "ship", ship, &[(Livery::Navy, "ship_color.webp".into())]).unwrap_or_else(|e| eprintln!("drawing without the ship: {e}"));
    let part = |name: &str| read(dir, baked.as_deref(), "heron", name).unwrap_or_else(|e| panic!("{e}"));
    let (model, color, detail) = (part("heron_cockpit.glb"), part("heron_cockpit_color.webp"), part("heron_cockpit_detail.webp"));
    stage.load_cockpit_of(JetKind::Heron, &CockpitFiles { model: &model, color: &color, detail: &detail }).expect("the helicopter's cockpit");
}

pub fn turning(turn: f32) -> Rotors {
    Rotors { turn: [turn, turn * 4.6], spin: [27.0, 124.6], cone: 0.055, forward: 0.02, left: 0.015, tailplane: 0.5, wash: 14.0, ..Default::default() }
}

fn heron(pos: V3, att: Quat, livery: Livery, rotors: Rotors) -> JetFrame {
    JetFrame { id: JetId(1), kind: JetKind::Heron, livery, pos, att, surfaces: Surfaces { gear: 1.0, rotors, ..Default::default() }, agl: 900.0, ..Default::default() }
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "app") {
        return app(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "crew") {
        return crew(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "scene") {
        return scene(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "winter") {
        return winter(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "time-scenes") {
        return time_scenes(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "time") {
        return time(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "turntable") {
        return turntable(&args[1..]);
    }
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns helo NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]\npictures: {} or all\nflights: {}", STUDIO.join(", "), FILMS.map(|f| f.name).join(", "));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let detail = rest.get(1).map_or(1, |d| d.parse().unwrap());
    let quality = Quality { scale: 1.0, ..if detail == 0 { Quality::TV } else { Quality::MAC } };
    if let Some(film) = FILMS.iter().find(|f| f.name == name) {
        return film.shoot(dir, size, quality);
    }
    let names: Vec<&str> = STUDIO.into_iter().filter(|n| name == "all" || name == n).collect();
    if names.is_empty() {
        eprintln!("no picture called {name}");
        std::process::exit(2);
    }
    let mut stage = Stage::open(size, quality);
    load(&mut stage, &folder());
    for name in names {
        studio(&mut stage, name, dir);
        println!("{dir}/{name}.png");
    }
}

fn studio(stage: &mut Stage, name: &str, dir: &str) {
    let middle = v3(0.0, 1200.0, 0.0);
    let (from, fov, livery, rotors): (V3, f64, Livery, Rotors) = match name {
        "quarter" => (v3(-9.5, 2.2, 13.0), 46.0, Livery::Army, turning(0.4)),
        "side" => (v3(-19.0, 0.6, -2.5), 46.0, Livery::Army, turning(0.9)),
        "right" => (v3(11.0, 1.6, 7.0), 50.0, Livery::Navy, Rotors { doors: [0.0, 1.0], ..turning(0.2) }),
        "behind" => (v3(-8.0, 4.5, -19.0), 48.0, Livery::Navy, turning(0.1)),
        "above" => (v3(-6.0, 20.0, -3.0), 50.0, Livery::Army, turning(0.1)),
        "below" => (v3(-6.0, -13.0, 8.0), 56.0, Livery::Navy, turning(0.3)),
        "nose" => (v3(3.2, 0.7, 8.4), 42.0, Livery::Army, turning(0.3)),
        _ => (v3(-8.5, 0.0, 9.5), 60.0, Livery::Navy, Rotors { turn: [0.6, 0.2], doors: [1.0, 1.0], cone: -0.03, tailplane: 0.6, ..Default::default() }),
    };
    let att = Quat::from_heading_pitch_bank(0.0, deg(2.0), deg(-2.0));
    let sun = V3::from_heading(deg(-60.0), deg(32.0));
    if name.starts_with("seat") {
        let att = Quat::from_heading_pitch_bank(deg(20.0), deg(4.0), deg(-9.0));
        let mut player = heron(middle, att, Livery::Army, turning(0.4));
        (player.cas, player.vel.y, player.agl, player.throttle, player.power) = (41.0, 2.0, 62.0, 0.5, 0.71);
        let (side, up) = match name {
            "seat-left" => (-62.0, -8.0),
            "seat-down" => (-8.0, -32.0),
            "seat-right" => (48.0, -24.0),
            "seat-up" => (-22.0, 28.0),
            "seat-back" => (-145.0, -6.0),
            "seat-lean" => (4.0, -17.0),
            _ => (0.0, -7.0),
        };
        let lean = if name == "seat-lean" { v3(0.02, 0.17, 0.20) } else { V3::ZERO };
        let sun = match name {
            "seat-dusk" => V3::from_heading(deg(80.0), deg(2.5)),
            "seat-night" => V3::from_heading(deg(80.0), deg(-10.0)),
            _ => V3::from_heading(deg(80.0), deg(38.0)),
        };
        let camera = Camera { eye: middle + att.rotate(stage.eye(JetKind::Heron).unwrap() + lean), att: att * Quat::from_heading_pitch_bank(deg(side), deg(up), 0.0), fov_y: deg(64.0), near: 0.05 };
        let frame = Frame { player, ..Default::default() };
        let scene = Scene { camera, seat: Seat::Cockpit, light: Light { sun }, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame };
        return stage.picture(&scene).save(&format!("{dir}/{name}.png"));
    }
    let player = heron(middle, att, livery, rotors);
    let eye = middle + from;
    let to = middle + if name == "nose" { v3(0.0, -0.3, 2.6) } else { v3(0.0, 0.2, -2.3) };
    let up = if name == "above" { V3::FORWARD } else { V3::UP };
    let camera = Camera { eye, att: Quat::look(to - eye, up), fov_y: deg(fov), near: 0.1 };
    let frame = Frame { player, ..Default::default() };
    stage.picture(&Scene { camera, seat: Seat::Outside, light: Light { sun }, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame }).save(&format!("{dir}/{name}.png"));
}

/// A flight by a scripted guest, with pictures at some moments of it.
struct Film {
    name: &'static str,
    sortie: fn() -> Sortie,
    from: Seen,
    /// Seconds; or, below zero, that long before the job is done.
    moments: &'static [f64],
}

#[derive(Clone, Copy, PartialEq)]
enum Seen {
    Chase,
    Cockpit,
}

const FILMS: [Film; 7] = [
    Film { name: "home", sortie: Sortie::home, from: Seen::Chase, moments: &[2.0, 12.0] },
    Film { name: "clearing", sortie: Sortie::clearing, from: Seen::Chase, moments: &[4.0, -16.0, -7.0, 1e9] },
    Film { name: "clearing-inside", sortie: Sortie::clearing, from: Seen::Cockpit, moments: &[4.0, -16.0, -7.0, 1e9] },
    Film { name: "deck", sortie: || Sortie::deck(1.0), from: Seen::Chase, moments: &[3.0, -24.0, -8.0, 1e9] },
    Film { name: "deck-inside", sortie: || Sortie::deck(1.0), from: Seen::Cockpit, moments: &[3.0, -24.0, -8.0, 1e9] },
    Film { name: "winch", sortie: Sortie::winch, from: Seen::Chase, moments: &[3.0, -26.0, -13.0, -4.0] },
    Film { name: "valley", sortie: valley, from: Seen::Chase, moments: &[3.0, 14.0] },
];

/// Down the river.
fn valley() -> Sortie {
    Sortie { from: (33_300.0, 27_900.0), height: 25.0, heading: deg(133.0), speed: 55.0, ..Sortie::home() }
}

impl Film {
    fn shoot(&self, dir: &str, size: (u32, u32), quality: Quality) {
        let sortie = (self.sortie)();
        let mut stage = Stage::open(size, quality);
        load(&mut stage, &folder());
        let time_of_day = guns_render::TimeOfDay::Evening;
        load_land(&mut stage, &assets(), &maps::CANYON);
        stage.clouds(&time_of_day.weather(1));
        let ground = stage.land().ground().expect("the land").clone();
        stage.land().receive(&sortie.visitors()).expect("visitors");
        // Once without looking, to learn when the job is done.
        let fly = |see: &mut dyn FnMut(&HeloFlight, f64)| {
            let mut flight = HeloFlight::new(sortie, &ground);
            let mut guest = Guest::default();
            let mut done = None;
            for i in 0..220 * 120 {
                if done.is_some_and(|d| i > d + 240) || flight.crashed.is_some_and(|t| t > 1.0) {
                    break;
                }
                let ask = guest.ask(&flight, &ground);
                flight.step(&ask, &ground);
                if done.is_none() && flight.stage() == Job::Done {
                    done = Some(i);
                }
                see(&flight, i as f64 / 120.0);
            }
            (done.map(|d| d as f64 / 120.0), flight)
        };
        let (done, last) = fly(&mut |_, _| {});
        println!("{}: done after {done:?} s, {:?} {:?} {:?}", self.name, last.helo.broken, last.landing, last.pickup);
        let end = done.unwrap_or(30.0);
        let moments: Vec<f64> = self.moments.iter().map(|m| if *m < 0.0 { end + m } else { m.min(end + 1.5) }).collect();
        stage.sea(sortie.ship.map(|s| s.from.y));
        let mut chase = HeloChase::default();
        let mut next = 0;
        fly(&mut |flight, t| {
            let picture = ((t * 120.0).round() as u64).is_multiple_of(2);
            if !picture || next >= moments.len() {
                return;
            }
            let frame = flight.frame(&ground);
            chase.follow(&frame.player, 1.0 / 60.0);
            if t < moments[next] - 0.12 {
                return;
            }
            let sea = sortie.ship.map(|s| s.from.y);
            let (camera, seat) = match self.from {
                Seen::Chase => (chase.camera(&frame.player, Default::default(), &|p| sea.unwrap_or_else(|| ground.height(p.x, p.z))), Seat::Outside),
                Seen::Cockpit => cockpit(&frame.player, Default::default()),
            };
            let scene = Scene { camera, seat, light: time_of_day.light(), weather: time_of_day.weather(1), time: 100.0 + t, exposure: 1.0, frame: &frame };
            if t < moments[next] {
                return stage.draw(&scene);
            }
            let mut words = Overlay::new(size);
            write(&mut words, &Written { flight, frame: &frame, camera: &camera, land: &ground, feet: false, inside: self.from == Seen::Cockpit, small: false, middle: [0.0; 3] });
            stage.picture_under(&scene, &words).save(&format!("{dir}/{}-{}.png", self.name, next + 1));
            println!("{dir}/{}-{}.png at {t:.1} s, {:.0} m up", self.name, next + 1, flight.helo.height);
            next += 1;
        });
    }
}

/// `guns helo crew DIRECTORY [WIDTHxHEIGHT] [detail] [01,05,...]`: the hoist for two, with a scripted person on each of two controllers. A
/// picture at each step of it, and of people joining, changing seats and losing a controller.
fn crew(args: &[String]) {
    use guns_app::crew::Step;
    use guns_app::crew::guests::{Person, Skill};
    let [dir, rest @ ..] = args else { panic!("a folder") };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV } };
    let mut stage = Stage::open(size, quality);
    let files = guns_app::Assets::read_for(&assets(), b"").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes", false);
    let helo = CraftAssets::read(Craft::Heron, &assets()).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
    let mut people = [Person::new(1, Device::Pad, Skill::Careful), Person::new(2, Device::Pad, Skill::Careful)];
    let mut time = 0.0;
    let only = rest.get(2);
    let mut frames = |stage: &mut Stage, app: &mut App, people: &mut [Person; 2], n: u32, keep: Option<&str>| {
        let keep = keep.filter(|name| only.is_none_or(|o| o.split(',').any(|k| name.starts_with(k))));
        for i in 0..n {
            time += 1.0 / 60.0;
            let held: Vec<_> = people.iter_mut().filter(|p| p.connected).map(|p| p.held(app)).collect();
            app.advance_all(time, &held);
            stage.cut(app);
            if keep.is_some() && i + 9 >= n {
                stage.show_life(app);
                stage.draw(&app.scene());
            }
        }
        if let Some(name) = keep {
            let path = format!("{dir}/{name}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let said = app.helicopter().and_then(|p| p.crew.as_ref()?.voice.log.last().cloned());
            println!("{path} at {time:.0} s: {}", said.unwrap_or_default());
        }
    };
    app.fly_free();
    frames(&mut stage, &mut app, &mut people, 5, None);
    people[0].pressing = button::UP;
    frames(&mut stage, &mut app, &mut people, 5, None);
    app.fly_to(Go::Crew, &DeviceInput::default());
    app.wants();
    stage.bring(&mut app, &helo);
    stage.clouds(&app.scene().weather);
    frames(&mut stage, &mut app, &mut people, 90, Some("01-alone"));
    people[1].pressing = button::A;
    frames(&mut stage, &mut app, &mut people, 50, Some("02-joined"));
    let step = |app: &App| app.helicopter().and_then(|p| p.crew.as_ref()).map_or(Step::Done, |c| c.step);
    let parts = [(Step::Copy, 20, "03-copy"), (Step::Steer, 200, "04-called-in"), (Step::Hook, 30, "05-hook-down"), (Step::Hook, 200, "06-last-feet"), (Step::Hand, 60, "07-in-his-hand"),
        (Step::Signal, 20, "08-signal"), (Step::Lift, 60, "09-lift"), (Step::Asked, 15, "10-power"), (Step::Second, 90, "11-second"), (Step::Up, 330, "12-up"), (Step::Door, 20, "13-door"), (Step::Done, 100, "14-done")];
    for (part, after, name) in parts {
        let mut left = 60 * 200;
        while step(&app) < part && left > 0 {
            frames(&mut stage, &mut app, &mut people, 1, None);
            left -= 1;
        }
        frames(&mut stage, &mut app, &mut people, after, Some(name));
    }
    people[1].pressing = button::A;
    frames(&mut stage, &mut app, &mut people, 60, Some("15-again"));
    people[0].pressing = button::Y;
    frames(&mut stage, &mut app, &mut people, 40, Some("16-change-seats"));
    people[1].connected = false;
    frames(&mut stage, &mut app, &mut people, 60, Some("17-lost"));
    people[1].connected = true;
    frames(&mut stage, &mut app, &mut people, 5, None);
    people[1].pressing = button::MENU;
    frames(&mut stage, &mut app, &mut people, 20, Some("18-menu"));
}

/// `guns helo scene hover|lift|dusk|snow|auto DIRECTORY [WIDTHxHEIGHT] [detail] [phone]`: a scene that is flown by voice, by somebody
/// who listens, with a picture whenever somebody says something new.
fn scene(args: &[String]) {
    let [name, dir, rest @ ..] = args else { panic!("a scene and a folder") };
    let go = match name.as_str() {
        "hover" => Go::Still,
        "lift" => Go::Lift,
        "snow" => Go::Snow,
        "auto" => Go::Auto,
        _ => Go::Dusk,
    };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV } };
    let phone = rest.get(2).is_some_and(|p| p == "phone");
    let mut stage = Stage::open(size, quality);
    let over = format!("over {}", if go == Go::Auto { "canyon-about" } else { "alaska-knik" });
    let files = guns_app::Assets::read_for(&assets(), over.as_bytes()).expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    // GUNS_VIEW is cockpit or chase.
    let saved = format!("begun yes\n{over}\nview {}", std::env::var("GUNS_VIEW").unwrap_or("cockpit".into()));
    let mut app = App::new(Box::new(ground), saved.as_bytes(), false);
    if phone {
        app.set_glass(Some(guns_app::Glass { tall: size.1 as f32, edges: [47.0, 0.0, 47.0, 21.0] }));
        app.set_shape(size);
    }
    let device = if phone { Device::Touch } else { Device::Pad };
    let helo = CraftAssets::read(Craft::Heron, &assets()).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(go, &none);
    app.wants();
    stage.bring(&mut app, &helo);
    stage.clouds(&app.scene().weather);
    let mut listener = guns_app::helo_guest::Listener::new(device, 0.55, 16);
    // GUNS_PACE below 1 slows down too soon.
    let mut arriver = guns_app::helo_guest::Arriver::new(device, std::env::var("GUNS_PACE").ok().and_then(|p| p.parse().ok()).unwrap_or(1.0));
    let mut faller = guns_app::helo_guest::Faller::new(device, 0.22);
    // A few pictures from the middle are enough while something is being made: from this second, and so many.
    let [from, most] = [3, 4].map(|i| rest.get(i).and_then(|n| n.parse::<u32>().ok()));
    let (mut said, mut next, mut kept) = (0, f64::from(from.unwrap_or(0)), 0);
    for i in 1..60 * 300 {
        let play = app.helicopter().expect("the helicopter");
        let voice = play.scene.as_ref().expect("a scene").voice();
        let time = i as f64 / 60.0;
        // Near the ground there is something to see that nobody says anything about.
        let near = matches!(&play.scene, Some(guns_app::scene::Scene::Auto(a)) if a.height < 70.0 && a.part != guns_app::scene::auto::Part::Done);
        let new = voice.log.len() > said || near;
        // Half a second after a line, when it has settled, and never two pictures close together.
        if new && next <= time - if matches!(go, Go::Snow | Go::Auto) { 2.0 } else { 7.0 } {
            (said, next) = (voice.log.len(), time + 0.5);
        }
        let input = match go {
            Go::Snow => arriver.input(play),
            Go::Auto => faller.input(play),
            _ => listener.input(play),
        };
        app.advance(time, &input);
        stage.cut(&mut app);
        if time > next - 0.13 && time <= next + 0.01 {
            stage.torch(app.torch());
            stage.show_life(&mut app);
            stage.draw(&app.scene());
            if time > next - 0.01 {
                kept += 1;
                let path = format!("{dir}/{name}{}-{kept:02}.png", if phone { "-phone" } else { "" });
                stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
                println!("{path} at {time:.0} s: {}", app.helicopter().and_then(|p| p.scene.as_ref()?.voice().log.last().cloned()).unwrap_or_default());
            }
        }
        if app.scene_outcome().is_some() || most.is_some_and(|most| kept >= most) {
            break;
        }
    }
}

/// Hovering over the ice in December with more and more snow in the air, from outside and from the seat.
fn winter(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    let size = crate::size(args.get(1));
    let quality = Quality { scale: 1.0, ..if args.get(2).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV } };
    let mut stage = Stage::open(size, quality);
    load(&mut stage, &folder());
    load_land(&mut stage, &assets(), &maps::ALASKA);
    let ground = stage.land().ground().expect("the land").clone();
    let at = v3(43_600.0, ground.height(43_600.0, 4_000.0), 4_000.0);
    let light = Light { sun: maps::ALASKA.sun(355.0, 16.13) };
    for (name, up, snow, white, frost) in [("high", 45.0, 0.0, 0.0, 0.3), ("coming", 22.0, 0.45, 0.002, 0.3), ("in", 14.0, 1.0, 0.006, 0.5), ("lost", 14.0, 0.7, 0.03, 0.6)] {
        stage.land().season = Season { winter: 1.0, snow_line: 300.0, white, frost, ..Season::of(&maps::ALASKA) };
        let att = Quat::from_heading_pitch_bank(deg(90.0), deg(3.0), deg(-2.0));
        let mut player = heron(at + V3::UP * (up + 1.9), att, Livery::Army, Rotors { snow, ..turning(0.4) });
        player.agl = up;
        let frame = Frame { player, ..Default::default() };
        let mut chase = HeloChase::default();
        (0..400).for_each(|_| chase.follow(&player, 1.0 / 60.0));
        let outside = (chase.camera(&player, Default::default(), &|p| ground.height(p.x, p.z)), Seat::Outside);
        for (seat, (camera, sits)) in [("chase", outside), ("seat", cockpit(&player, Default::default()))] {
            let scene = Scene { camera, seat: sits, light, weather: guns_app::when::weather_over(&maps::ALASKA), time: 40.0, exposure: 1.0, frame: &frame };
            (0..10).for_each(|_| stage.draw(&scene));
            stage.picture(&scene).save(&format!("{dir}/winter-{name}-{seat}.png"));
            println!("{dir}/winter-{name}-{seat}.png");
        }
    }
}

/// The helicopter as a player meets it: chosen from the page of things to fly, waited for, and flown a little from both
/// seats.
fn app(args: &[String]) {
    let (mut stage, mut app, size, folder) = crate::fly::begin(args, false, b"view cockpit");
    let files = CraftAssets::read(Craft::Heron, &assets()).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
    let mut time = 0.0;
    let mut frames = |stage: &mut Stage, app: &mut App, n: u32, input: DeviceInput| {
        for i in 0..n {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Pad as u32, pads: 1, ..input });
            stage.cut(app);
            // The sky, the clouds and the eye need a few pictures to settle.
            if n >= 30 && i + 8 >= n {
                stage.show_life(app);
                stage.draw(&app.scene());
            }
        }
    };
    let press = |b: u32| DeviceInput { pressed: b, buttons: b, ..Default::default() };
    let none = DeviceInput::default();
    frames(&mut stage, &mut app, 5, none);
    for b in [button::MENU, button::DOWN, button::DOWN, button::DOWN, button::A] {
        frames(&mut stage, &mut app, 1, press(b));
        frames(&mut stage, &mut app, 8, none);
    }
    // The helicopter is the fifth of the groups.
    for b in [button::DOWN, button::DOWN, button::DOWN, button::DOWN, button::A] {
        frames(&mut stage, &mut app, 1, press(b));
        frames(&mut stage, &mut app, 8, none);
    }
    frames(&mut stage, &mut app, 30, none);
    crate::fly::keep(&mut stage, &app, size, format!("{folder}/app-1-menu.png"));
    for (trip, name) in [(Go::Clearing, "clearing"), (Go::Ship, "ship"), (Go::Rescue, "rescue"), (Go::Hover, "free")] {
        app.fly_to(trip, &none);
        if app.wants().is_some() {
            frames(&mut stage, &mut app, 30, none);
            crate::fly::keep(&mut stage, &app, size, format!("{folder}/app-2-wait.png"));
            stage.bring(&mut app, &files);
        }
        frames(&mut stage, &mut app, 30, none);
        crate::fly::keep(&mut stage, &app, size, format!("{folder}/app-{name}-begins.png"));
        frames(&mut stage, &mut app, 1, press(button::R3));
        let on = if name == "free" { DeviceInput { right: [0.0, 0.8], ..none } } else { DeviceInput { left: [0.0, 0.5], ..none } };
        frames(&mut stage, &mut app, 300, on);
        crate::fly::keep(&mut stage, &app, size, format!("{folder}/app-{name}-other-seat.png"));
        frames(&mut stage, &mut app, 1, press(button::R3));
    }
}

/// The Mac's detail at three scales and the Apple TV's at two. The apps begin at 0.60 and 0.50.
pub(crate) const SETTINGS: [(&str, (u32, u32), Quality); 5] = [
    ("mac-1.00", (2560, 1664), Quality { scale: 1.0, ..Quality::MAC }),
    ("mac-0.77", (2560, 1664), Quality { scale: 0.77, ..Quality::MAC }),
    ("mac-0.60", (2560, 1664), Quality { scale: 0.60, ..Quality::MAC }),
    ("tv-1.00", (3840, 2160), Quality { scale: 1.0, ..Quality::TV }),
    ("tv-0.50", (3840, 2160), Quality { scale: 0.50, ..Quality::TV }),
];

/// The scenes in the snow, timed through the game itself in the thick of it.
fn time_scenes(args: &[String]) {
    let place = args.first().map_or_else(assets, PathBuf::from);
    println!("{:9} {:16} {:>7} {:>7} {:>7} {:>7}", "setting", "scene", "middle", "95th", "99th", "worst");
    for (setting, size, quality) in SETTINGS.into_iter().filter(|s| args.get(1).is_none_or(|w| s.0.contains(w.as_str()))) {
        for (name, go, from) in [("lift", Go::Lift, 55), ("dusk", Go::Dusk, 60), ("hover", Go::Still, 30), ("snow", Go::Snow, 38)] {
            let mut stage = Stage::open(size, quality);
            let files = guns_app::Assets::read_for(&place, b"over alaska-knik").expect("the game's files");
            let ground = stage.load_all(&files).expect("files that load");
            let mut app = App::new(Box::new(ground), b"begun yes\nover alaska-knik", false);
            let helo = CraftAssets::read(Craft::Heron, &place).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
            let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
            app.advance(0.0, &none);
            app.fly_to(go, &none);
            app.wants();
            stage.bring(&mut app, &helo);
            stage.clouds(&app.scene().weather);
            let mut listener = guns_app::helo_guest::Listener::new(Device::Pad, 0.55, 16);
            let mut arriver = guns_app::helo_guest::Arriver::new(Device::Pad, 1.0);
            let (mut waiting, mut done) = (None, Vec::new());
            for i in 1..=60 * from + 340 {
                let input = app.helicopter().map(|play| if go == Go::Snow { arriver.input(play) } else { listener.input(play) }).unwrap_or(none);
                app.advance(i as f64 / 60.0, &input);
                stage.cut(&mut app);
                if i <= 60 * from {
                    continue;
                }
                stage.torch(app.torch());
                stage.show_life(&mut app);
                stage.start(&app.scene());
                let mark = stage.mark();
                if let Some(before) = waiting.replace(mark) {
                    stage.wait(before);
                    done.push(std::time::Instant::now());
                }
            }
            stage.wait_all();
            report(setting, name, &done);
        }
    }
}

pub(crate) fn report(setting: &str, name: &str, done: &[std::time::Instant]) {
    let mut ms: Vec<f64> = done.windows(2).skip(40).map(|w| (w[1] - w[0]).as_secs_f64() * 1e3).collect();
    ms.sort_by(f64::total_cmp);
    let at = |share: f64| ms.get(((ms.len().max(1) - 1) as f64 * share) as usize).copied().unwrap_or(f64::NAN);
    println!("{setting:9} {name:16} {:7.2} {:7.2} {:7.2} {:7.2}", at(0.5), at(0.95), at(0.99), at(1.0));
}

/// Milliseconds from one finished picture to the next, over the last five seconds of each flight: where it lands, or
/// has someone on the hook, which is the most there is to draw. The same measure as "frame to frame" in `guns time`.
fn time(args: &[String]) {
    let place = args.first().map_or_else(assets, PathBuf::from);
    println!("{:9} {:16} {:>7} {:>7} {:>7} {:>7}", "setting", "flight", "middle", "95th", "99th", "worst");
    for (setting, size, quality) in SETTINGS.into_iter().filter(|s| args.get(1).is_none_or(|w| s.0.contains(w.as_str()))) {
        let mut stage = Stage::open(size, quality);
        crate::jets::load_ours(&mut stage, &place.join("models"), None).unwrap_or_else(|e| panic!("{e}"));
        load(&mut stage, &place.join("models"));
        load_land(&mut stage, &place, &maps::CANYON);
        let time_of_day = guns_render::TimeOfDay::Evening;
        stage.clouds(&time_of_day.weather(1));
        let ground = stage.land().ground().expect("the land").clone();
        for film in &FILMS {
            let sortie = (film.sortie)();
            let mut flight = HeloFlight::new(sortie, &ground);
            let (mut guest, mut chase) = (Guest::default(), HeloChase::default());
            let mut frames = std::collections::VecDeque::new();
            let sea = sortie.ship.map(|s| s.from.y);
            for i in 0..100 * 120 {
                let ask = guest.ask(&flight, &ground);
                flight.step(&ask, &ground);
                if i % 2 == 0 {
                    let frame = flight.frame(&ground);
                    chase.follow(&frame.player, 1.0 / 60.0);
                    let camera = match film.from {
                        Seen::Chase => (chase.camera(&frame.player, Default::default(), &|p| sea.unwrap_or_else(|| ground.height(p.x, p.z))), Seat::Outside),
                        Seen::Cockpit => cockpit(&frame.player, Default::default()),
                    };
                    frames.push_back((frame, camera));
                    if frames.len() > 340 {
                        frames.pop_front();
                    }
                }
                if flight.stage() == Job::Done || flight.crashed.is_some() {
                    break;
                }
            }
            stage.sea(sea);
            stage.land().receive(&sortie.visitors()).expect("visitors");
            let (mut waiting, mut done) = (None, Vec::new());
            for (i, (frame, (camera, seat))) in frames.iter().enumerate() {
                stage.start(&Scene { camera: *camera, seat: *seat, light: time_of_day.light(), weather: time_of_day.weather(1), time: i as f64 / 60.0, exposure: 1.0, frame });
                let mark = stage.mark();
                if let Some(before) = waiting.replace(mark) {
                    stage.wait(before);
                    done.push(std::time::Instant::now());
                }
            }
            stage.wait_all();
            report(setting, film.name, &done);
        }
    }
}

pub fn gunship(args: &[String]) {
    let dir = args.first().expect("a picture directory");
    std::fs::create_dir_all(dir).unwrap();
    let mut size = (1280u32, 720u32);
    let mut rest: Vec<&str> = Vec::new();
    for a in &args[1..] {
        if let Some((w, h)) = a.split_once('x')
            && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
        {
            size = (w, h);
        } else {
            rest.push(a.as_str());
        }
    }
    let want_q = rest.first().copied();
    let want_d = rest.get(1).copied();
    let want_v: Vec<&str> = if rest.len() > 2 { rest[2..].to_vec() } else { Vec::new() };
    let inspect_all = want_v.contains(&"inspect");
    for (quality, label) in [(Quality::TV, "tv"), (Quality::MAC, "mac")] {
        if want_q.is_some_and(|s| s != "all" && s != label) { continue }
        let mut stage = Stage::open(size, Quality { scale: 1.0, ..quality });
        load(&mut stage, &folder());
        let files = |file: &str| read(&folder(), None, "gunship", file);
        load_aircraft(&mut stage, JetKind::Gunship, "gunship", files, &[(Livery::Army, "gunship_color.webp".into())]).unwrap();
        load_land(&mut stage, &assets(), &maps::ALASKA);
        stage.load_cockpit_of(JetKind::Gunship, &CockpitFiles {
            model: &files("gunship_cockpit.glb").unwrap(), color: &files("gunship_cockpit_color.webp").unwrap(),
            detail: &files("gunship_cockpit_detail.webp").unwrap(),
        }).unwrap();
        let ground = stage.land().ground().unwrap().clone();
        for (day, winter, elevation) in [("snow",1.0,23.0),("dusk",1.0,3.0),("summer",0.0,45.0),("night",1.0,-9.0)] {
            if want_d.is_some_and(|s| s != "all" && !s.split(',').any(|d| d == day)) { continue }
            stage.land().season = Season { winter, snow_line: 300.0, ..Season::of(&maps::ALASKA) };
            for (name, from, height) in [
                ("pilot",V3::ZERO,35.0), ("pilot-dl",V3::ZERO,35.0), ("pilot-dr",V3::ZERO,35.0), ("pilot-up",V3::ZERO,35.0),
                ("front",V3::ZERO,35.0), ("front-dl",V3::ZERO,35.0), ("front-dr",V3::ZERO,35.0), ("front-up",V3::ZERO,35.0),
                ("split",V3::ZERO,35.0),
                ("pilot-down",V3::ZERO,35.0), ("turntable",V3::ZERO,35.0), ("front-turntable",V3::ZERO,35.0),
                ("quarter",v3(-9.0,2.4,11.0),0.0), ("side",v3(15.0,1.3,-1.0),0.0),
                ("rear",v3(-8.0,2.7,-14.0),0.0), ("turn",v3(4.0,4.0,-17.0),24.0),
                ("nose",v3(0.0,0.2,14.0),31.0), ("below",v3(5.0,-13.0,6.0),32.0),
                ("hover",v3(8.0,1.0,13.0),6.0), ("landing",v3(-12.0,0.5,4.0),0.25),
                ("pair",v3(-43.0,4.0,55.0),120.0),
            ] {
                let is_inspect = matches!(name, "pilot" | "pilot-dl" | "pilot-dr" | "pilot-up" | "front" | "front-dl" | "front-dr" | "front-up" | "split");
                if !want_v.is_empty() && !want_v.contains(&name) && !(inspect_all && is_inspect) { continue }
                if want_v.is_empty() && matches!(name, "pilot-dl" | "pilot-dr" | "pilot-up" | "front-dl" | "front-dr" | "front-up" | "split" | "pilot-down" | "turntable" | "front-turntable") { continue }
                let (x,z) = if height > 10.0 { (-26952.0,-37100.0) } else { Sortie::APRON };
                let pos = v3(x,ground.height(x,z)+1.78+height,z);
                let mut rotors = if height == 0.0 { Rotors::default() } else { turning(0.35) };
                if name == "hover" { rotors.snow = winter * 0.85; }
                if height == 0.0 { rotors.squash = [0.15,0.15,0.13]; }
                let att = Quat::from_heading_pitch_bank(0.0,0.0,if name == "turn" { deg(32.0) } else { 0.0 });
                let player = JetFrame { kind: JetKind::Gunship, cas: 51.4, vel: V3::FORWARD*51.4, power: 0.67, agl: height, ..heron(pos,att,Livery::Army,rotors) };
                let mut frame = Frame { player, ..Default::default() };
                if name == "pair" {
                    frame.others.push(JetFrame { id: JetId(2), ..heron(pos+v3(23.0,1.0,0.0),att,Livery::Navy,turning(0.8)) });
                }
                let light = Light { sun: V3::from_heading(deg(-52.0),deg(elevation)) };
                if name == "split" {
                    let (cam_l, seat_l) = guns_app::helo_view::tandem(&player, Default::default(), false);
                    let (cam_r, seat_r) = guns_app::helo_view::tandem(&player, Default::default(), true);
                    let scenes = [
                        Scene { camera: cam_l, seat: seat_l, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame },
                        Scene { camera: cam_r, seat: seat_r, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame },
                    ];
                    stage.split(2);
                    let path = format!("{dir}/{label}-{day}-{name}.png");
                    stage.panes_under(&scenes, &Overlay::new(size)).save(&path);
                    stage.split(1);
                    println!("{path}");
                    continue;
                }
                if name == "turntable" || name == "front-turntable" {
                    let is_front = name == "front-turntable";
                    for k in 0..8 {
                        let yaw = deg(f64::from(k) * 45.0);
                        let look = guns_app::hands::Look { right: yaw, up: deg(-10.0) };
                        let (camera, seat) = guns_app::helo_view::tandem(&player, look, is_front);
                        let scene = Scene { camera, seat, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame };
                        let path = format!("{dir}/{label}-{day}-{name}-{:03}.png", k * 45);
                        stage.picture(&scene).save(&path);
                        println!("{path}");
                    }
                    continue;
                }
                let camera = Camera { eye: pos+from, att: Quat::look(v3(0.0,0.2,-1.6)-from,V3::UP), fov_y: deg(44.0), near: 0.05 };
                let mut overlay = Overlay::new(size);
                let (camera,seat) = if from == V3::ZERO {
                    let look = match name {
                        "pilot-down" => guns_app::hands::Look { right: 0.0, up: deg(-26.0) },
                        "pilot-dl" | "front-dl" => guns_app::hands::Look { right: deg(-36.0), up: deg(-26.0) },
                        "pilot-dr" | "front-dr" => guns_app::hands::Look { right: deg(36.0), up: deg(-26.0) },
                        "pilot-up" | "front-up" => guns_app::hands::Look { right: 0.0, up: deg(26.0) },
                        _ => Default::default(),
                    };
                    let view = guns_app::helo_view::tandem(&player, look, name.starts_with("front"));
                    if matches!(name, "pilot" | "front") {
                        guns_app::helo_view::helmet(&mut overlay,&player,&view.0);
                    }
                    view
                } else { (camera,Seat::Outside) };
                let scene = Scene { camera, seat, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame };
                let path = format!("{dir}/{label}-{day}-{name}.png");
                stage.picture_under(&scene, &overlay).save(&path);
                println!("{path}");
            }
        }

    }
}

/// `guns helo turntable DIRECTORY [WIDTHxHEIGHT] [detail]`: eight directions from the pilot eye plus panel, overhead,
/// leaning, dusk and night shots, all in one stage load.
fn turntable(args: &[String]) {
    let [dir, rest @ ..] = args else { panic!("a folder for the turntable") };
    std::fs::create_dir_all(dir).expect("turntable folder");
    let size = crate::size(rest.first());
    let detail = rest.get(1).map_or(1, |d| d.parse().unwrap());
    let quality = Quality { scale: 1.0, ..if detail == 0 { Quality::TV } else { Quality::MAC } };
    let mut stage = Stage::open(size, quality);
    load(&mut stage, &folder());
    let middle = v3(0.0, 1200.0, 0.0);
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(2.0), deg(-4.0));
    let mut player = heron(middle, att, Livery::Army, turning(0.4));
    (player.cas, player.vel.y, player.agl, player.throttle, player.power) = (41.0, 2.0, 62.0, 0.52, 0.71);
    player.dials.fuel = 1850.0;
    let frame = Frame { player, ..Default::default() };
    let eye_base = stage.eye(JetKind::Heron).expect("heron eye");
    let shots: [(&str, f64, f64, V3, f64); 14] = [
        ("dir-000-fwd", 0.0, -7.0, V3::ZERO, 38.0),
        ("dir-045-fr", 45.0, -10.0, V3::ZERO, 38.0),
        ("dir-090-right", 90.0, -22.0, V3::ZERO, 38.0),
        ("dir-135-br", 135.0, -8.0, V3::ZERO, 38.0),
        ("dir-180-back", 180.0, -8.0, V3::ZERO, 38.0),
        ("dir-225-bl", -135.0, -8.0, V3::ZERO, 38.0),
        ("dir-270-left", -90.0, -8.0, V3::ZERO, 38.0),
        ("dir-315-fl", -45.0, -8.0, V3::ZERO, 38.0),
        ("panel", -8.0, -30.0, V3::ZERO, 38.0),
        ("overhead", -20.0, 28.0, V3::ZERO, 38.0),
        ("lean", 4.0, -17.0, v3(0.02, 0.17, 0.20), 38.0),
        ("dusk", -4.0, -12.0, V3::ZERO, 2.0),
        ("night", -4.0, -16.0, V3::ZERO, -10.0),
        ("console", -26.0, -48.0, V3::ZERO, 38.0),
    ];
    for (name, yaw, pitch, off, sun_el) in shots {
        let camera = Camera {
            eye: middle + att.rotate(eye_base + off),
            att: att * Quat::from_heading_pitch_bank(deg(yaw), deg(pitch), 0.0),
            fov_y: deg(64.0),
            near: 0.05,
        };
        let scene = Scene {
            camera,
            seat: Seat::Cockpit,
            light: Light { sun: V3::from_heading(deg(80.0), deg(sun_el)) },
            weather: Weather::default(),
            time: 2.0,
            exposure: 1.0,
            frame: &frame,
        };
        let path = format!("{dir}/{name}.png");
        stage.picture(&scene).save(&path);
        println!("{path}");
    }
}
