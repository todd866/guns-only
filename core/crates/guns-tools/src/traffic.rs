//! Pictures of other people's aircraft over Alaska.
//!
//! `guns traffic NAME DIRECTORY [WIDTHxHEIGHT] [detail] [august|september|clear]` draws every scene whose name contains
//! NAME, or `all`: each kind of aircraft on its own airfield, and in the air where the player would meet it. `guns traffic
//! where -` says who is up and where, minute by minute. `guns traffic cost -` says how long it takes.

use guns_app::when::When;
use guns_app::{App, Assets, Go};
use guns_core::{Device, DeviceInput, JetFrame, JetId, Quat, V3, units::deg, v3};
use guns_life::{Country, Life, Shape, Sight, Sky};
use guns_render::guns_world::maps::ALASKA;
use guns_render::{Camera, Quality, Scene};

use crate::offscreen::Stage;

const SCENES: [&str; 16] = ["jet", "above", "lineup", "final", "terminal", "freight", "hood", "docks", "merrill", "palmer", "cub", "bar", "glacier", "glider", "highway", "beside"];

struct Set {
    stage: Stage,
    app: App,
    life: Life,
    dir: String,
    size: (u32, u32),
    /// The player, where a picture has him in it.
    player: Option<JetFrame>,
}

fn nobody() -> JetFrame {
    JetFrame { id: JetId(1), pos: v3(0.0, 15_000.0, 0.0), alive: false, ..Default::default() }
}

fn looking(eye: V3, at: V3, tall: f64) -> Camera {
    Camera { eye, att: Quat::look((at - eye).unit(), V3::UP), fov_y: deg(tall), near: 0.5 }
}

impl Set {
    fn draw(&mut self, name: &str, camera: Camera, time: f64) {
        self.life.people_round(camera.eye);
        for i in (0..9).rev() {
            let t = time - f64::from(i) / 60.0;
            self.life.step(&nobody(), t);
            let sight = Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(self.size.0) / f64::from(self.size.1));
            self.stage.life().show(self.life.picture(&sight, t));
            let mut frame = self.app.scene().frame.clone();
            if let Some(jet) = self.player {
                frame.player = JetFrame { pos: jet.pos - jet.vel * (f64::from(i) / 60.0), ..jet };
            }
            let scene = Scene { camera, time: t, frame: &frame, ..self.app.scene() };
            if i > 0 {
                self.stage.draw(&scene);
            } else {
                let path = format!("{}/{name}.png", self.dir);
                self.stage.picture(&scene).save(&path);
                println!("{path}: {} bodies", self.life.last_picture().bodies.len());
            }
        }
    }

    /// The first moment from `from` at which one of these is up here, and where he is and goes.
    fn when(&mut self, shape: Shape, from: f64, here: impl Fn(V3, V3) -> bool) -> (f64, V3, V3) {
        for k in 0..60 * 90 {
            let time = from + f64::from(k);
            self.life.step(&nobody(), time);
            let found = self.life.sky.as_ref().expect("the sky is there").airborne(time).find(|(s, at, vel)| *s == shape && here(*at, *vel));
            if let Some((_, at, vel)) = found {
                println!("  a {shape:?} at {time:.0} s: {at:?} going {:.0} m/s", vel.length());
                return (time, at, vel);
            }
        }
        panic!("no {shape:?} there");
    }

    /// From a place beside somebody: so far to the right of him, above him, and in front.
    fn beside(&mut self, name: &str, (time, at, vel): (f64, V3, V3), [right, up, ahead]: [f64; 3], tall: f64) {
        let way = vel.flat().unit_or(V3::FORWARD);
        let across = V3::UP.cross(way);
        let ground = self.stage.land().ground().expect("the land is loaded").clone();
        let mut eye = at + across * right + V3::UP * up + way * ahead;
        eye.y = eye.y.max(ground.height(eye.x, eye.z) + 2.0);
        self.draw(name, looking(eye, at + V3::UP * 1.5, tall), time);
    }
}

fn scene(set: &mut Set, name: &str) {
    match name {
        // Every kind in a row on the long runway at Elmendorf.
        "lineup" => {
            let along = ALASKA.home().heading();
            let kinds = [Shape::Jumbo, Shape::Widebody, Shape::Airliner, Shape::Commuter, Shape::Rotorcraft, Shape::Glider, Shape::FloatPlane, Shape::Cub, Shape::Lightplane];
            for (n, (turn, eye, tall)) in [(150.0, [150.0, 0.0], 60.0), (35.0, [150.0, 0.0], 60.0), (120.0, [330.0, 0.0], 26.0)].into_iter().enumerate() {
                let mut far = 40.0;
                let mut p = guns_life::Picture::default();
                for (k, shape) in kinds.iter().enumerate() {
                    let half = shape.reach();
                    far += half + if k > 0 { kinds[k - 1].reach() } else { 0.0 } * 0.9 + 3.0;
                    let at = ALASKA.home().point(far, 0.0);
                    let tint = [[0.03, 0.05, 0.20], [0.34, 0.05, 0.03], [0.03, 0.16, 0.13], [0.55, 0.06, 0.03], [0.50, 0.03, 0.02], [0.8, 0.8, 0.79], [0.62, 0.20, 0.02], [0.72, 0.42, 0.02], [0.03, 0.10, 0.32]][k];
                    p.add(guns_life::Body { shape: *shape, at, turn: Quat::from_heading_pitch_bank(along + deg(turn), 0.0, 0.0), scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO });
                }
                set.stage.life().show(&p);
                let look = if n < 2 { 150.0 } else { 330.0 };
                let camera = looking(ALASKA.home().point(eye[0], if n < 2 { 130.0 } else { 90.0 }) + V3::UP * 22.0, ALASKA.home().point(look, 0.0) + V3::UP * 4.0, tall);
                for i in 0..8 {
                    set.stage.draw(&Scene { camera, time: f64::from(i) / 60.0, ..set.app.scene() });
                }
                set.stage.picture(&Scene { camera, time: 0.14, ..set.app.scene() }).save(&format!("{}/lineup-{n}.png", set.dir));
            }
        }
        "final" => {
            let him = set.when(Shape::Jumbo, 100.0, |at, _| (-52_500.0..-51_000.0).contains(&at.x) && at.y < 700.0);
            set.beside("final-1", him, [260.0, 60.0, 330.0], 40.0);
            // From the coast trail, with the city's own runway behind.
            set.draw("final-2", looking(v3(-49_100.0, 24.0, -15_250.0), him.1, 50.0), him.0);
            // And from a jet over the city, twelve kilometres off.
            set.draw("final-3", looking(v3(-40_500.0, 900.0, -11_800.0), v3(-52_000.0, 200.0, -15_500.0), 50.0), him.0);
        }
        // What the player sees: from behind his own jet, a freighter on the way down, and a light one on the highway.
        "jet" => {
            for (n, (shape, right, up, back, tall)) in [(Shape::Jumbo, 210.0, 70.0, 420.0, 55.0), (Shape::Lightplane, 52.0, 16.0, 95.0, 55.0), (Shape::Cub, 52.0, 24.0, 90.0, 55.0)].into_iter().enumerate() {
                let (time, at, vel) = set.when(shape, 90.0, |at, v| match n {
                    0 => (-53_000.0..-51_000.0).contains(&at.x) && at.y < 500.0,
                    1 => (-24_000.0..-5_000.0).contains(&at.x) && v.x > 0.0 && at.y > 900.0,
                    _ => (19_000.0..28_000.0).contains(&at.x) && v.length() > 35.0 && v.x > 0.0,
                });
                let way = vel.flat().unit();
                let pos = at - way * back + V3::UP.cross(way) * right + V3::UP * up;
                let heading = way.heading() - deg(4.0);
                let att = Quat::from_heading_pitch_bank(heading, deg(3.0), deg(-14.0));
                set.player = Some(JetFrame { id: JetId(1), kind: guns_core::JetKind::F22, pos, att, vel: V3::from_heading(heading, 0.0) * 160.0, tas: 160.0, g: 1.1, power: 0.7, throttle: 0.7, alive: true, ..Default::default() });
                let view = Quat::from_heading_pitch_bank(heading - deg(9.0), deg(-5.0), deg(-5.0));
                set.draw(&format!("jet-{n}"), Camera { eye: pos + view.rotate(v3(5.0, 6.0, -34.0)), att: view, fov_y: deg(tall), near: 0.5 }, time);
            }
            set.player = None;
        }
        // Straight down on each apron, to see whether anybody stands in a building.
        "above" => {
            for (n, [east, north, up]) in [[-45_700.0, -12_800.0, 1_100.0], [-44_850.0, -16_050.0, 700.0], [-43_800.0, -15_000.0, 1_100.0], [-37_150.0, -10_700.0, 950.0], [3_050.0, 31_750.0, 1_300.0], [-43_950.0, -13_700.0, 1_300.0]].into_iter().enumerate() {
                let camera = Camera { eye: v3(east, up, north), att: Quat::from_heading_pitch_bank(0.0, deg(-89.5), 0.0), fov_y: deg(60.0), near: 0.5 };
                set.draw(&format!("above-{n}"), camera, 400.0);
            }
        }
        "terminal" => set.draw(name, looking(v3(-42_700.0, 260.0, -15_900.0), v3(-44_100.0, 32.0, -15_000.0), 50.0), 400.0),
        "freight" => {
            set.draw("freight-south", looking(v3(-44_300.0, 190.0, -16_600.0), v3(-44_950.0, 32.0, -16_000.0), 55.0), 400.0);
            set.draw("freight-north", looking(v3(-45_050.0, 220.0, -12_100.0), v3(-45_750.0, 32.0, -12_800.0), 60.0), 400.0);
        }
        "hood" => {
            let him = set.when(Shape::FloatPlane, 60.0, |at, vel| at.y < 40.0 && vel.length() > 20.0 && at.x < -43_700.0);
            set.beside(name, him, [45.0, 7.0, 60.0], 45.0);
        }
        "docks" => set.draw(name, looking(v3(-43_300.0, 170.0, -14_750.0), v3(-43_900.0, 22.0, -13_950.0), 55.0), 500.0),
        "merrill" => {
            set.draw("merrill-1", looking(v3(-36_500.0, 170.0, -11_150.0), v3(-37_250.0, 40.0, -10_600.0), 60.0), 300.0);
            let him = set.when(Shape::Lightplane, 100.0, |at, _| at.y < 120.0 && at.y > 55.0 && (-36_500.0..-35_600.0).contains(&at.x) && at.z < -10_200.0 && at.z > -10_400.0);
            set.beside("merrill-2", him, [-60.0, 12.0, -90.0], 45.0);
        }
        "palmer" => {
            let him = set.when(Shape::Lightplane, 60.0, |at, vel| (at.x - 3_325.0).abs() < 60.0 && (29_800.0..30_900.0).contains(&at.z) && vel.y < -0.5);
            set.beside(name, him, [30.0, 10.0, -70.0], 50.0);
        }
        "cub" => {
            let him = set.when(Shape::Cub, 60.0, |at, vel| (21_000.0..26_000.0).contains(&at.x) && at.y > 60.0 && vel.length() > 30.0);
            set.beside("cub-1", him, [35.0, 18.0, -55.0], 50.0);
            set.beside("cub-2", him, [250.0, 130.0, -420.0], 40.0);
        }
        "bar" => {
            let him = set.when(Shape::Cub, 30.0, |at, vel| (25_000.0..25_300.0).contains(&at.x) && vel.length() < 3.0);
            set.beside(name, him, [40.0, 9.0, 30.0], 45.0);
            set.beside("bar-wide", him, [-420.0, 260.0, -500.0], 50.0);
        }
        "glacier" => {
            let him = set.when(Shape::Rotorcraft, 30.0, |at, vel| (31_000.0..37_000.0).contains(&at.x) && vel.length() > 30.0);
            set.beside(name, him, [30.0, 10.0, -40.0], 50.0);
        }
        "glider" => {
            let him = set.when(Shape::Glider, 30.0, |at, _| at.y > 700.0);
            set.beside(name, him, [30.0, 22.0, -35.0], 50.0);
        }
        "highway" => {
            let him = set.when(Shape::Lightplane, 30.0, |at, _| (-22_000.0..-8_000.0).contains(&at.x));
            set.beside(name, him, [25.0, 6.0, -45.0], 50.0);
        }
        _ => {
            let him = set.when(Shape::Widebody, 30.0, |at, vel| (-60_000.0..-48_000.0).contains(&at.x) && vel.y > 3.0);
            set.beside(name, him, [130.0, 15.0, -120.0], 45.0);
        }
    }
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns traffic NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1] [august|september|clear]\nscenes: {}, or all; or where, or cost", SCENES.join(", "));
        std::process::exit(2);
    };
    let size = crate::size(rest.first());
    let quality = if rest.get(1).is_some_and(|d| d == "0") { Quality::TV } else { Quality::MAC };
    let when = rest.get(2).and_then(|w| When::ALL.into_iter().find(|(n, _)| n == w)).map_or(When::August, |(_, w)| w);
    let word = When::ALL.into_iter().find(|(_, w)| *w == when).map_or("", |(n, _)| n);
    let mut stage = Stage::open(size, quality);
    let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), &ALASKA).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    let mut app = App::new(Box::new(ground), format!("begun yes\nview chase\nwhen {word}").as_bytes(), false);
    app.fly_to(Go::KnikArm, &DeviceInput { device: Device::Pad as u32, ..Default::default() });
    stage.clouds(&app.scene().weather);
    stage.show_life(&mut app);
    let country = stage.land().country().expect("the land is loaded");
    let mut life = Life::new(1, country.clone(), v3(1.5, 0.0, 0.8));
    if let Some(roads) = stage.land().roads() {
        life.use_roads(roads.clone());
    }
    let start = std::time::Instant::now();
    life.sky = Some(Sky::alaska(country.as_ref(), 5));
    println!("made in {:.1} ms, {} standing about", start.elapsed().as_secs_f64() * 1e3, life.sky.as_ref().map_or(0, |s| s.standing().len()));
    let sky = life.sky.as_mut().expect("just made");
    if name == "bars" {
        // Level gravel by the river, long enough for a Cub, with nothing growing on it.
        for k in 0..160 * 90 {
            let (e, n) = (12_000.0 + 100.0 * f64::from(k % 160), 12_000.0 + 100.0 * f64::from(k / 160));
            for turn in 0..8 {
                let way = V3::from_heading(deg(22.5 * f64::from(turn)), 0.0);
                let along: Vec<_> = (0..19).map(|i| { let p = v3(e, 0.0, n) + way * (20.0 * f64::from(i) - 180.0); (country.cover(p.x, p.z), country.height(p.x, p.z)) }).collect();
                let (low, high) = along.iter().fold((f64::MAX, f64::MIN), |(l, h), a| (l.min(a.1), h.max(a.1)));
                if high - low < 1.5 && along.iter().all(|(c, _)| c.gravel > 0.8 && c.water < 0.02 && c.forest < 0.02) {
                    println!("  {e:.0} {n:.0} heading {:.0}, {low:.1} to {high:.1}", 22.5 * f64::from(turn));
                }
            }
        }
        return;
    }
    if name == "where" {
        for minute in 0..30 {
            let time = f64::from(minute) * 60.0;
            sky.step(&nobody(), time, country.as_ref());
            println!("{minute} min");
            for (shape, at, vel) in sky.airborne(time) {
                println!("  {shape:?} at {:.0} {:.0}, {:.0} m up, {:.0} over the ground, {:.0} m/s", at.x, at.z, at.y, at.y - country.height(at.x, at.z), vel.length());
            }
        }
        return;
    }
    if name == "cost" {
        for (what, eye, at) in [("over the city", v3(-37_000.0, 900.0, -4_000.0), v3(-44_000.0, 100.0, -14_500.0)), ("at the lake", v3(-43_000.0, 60.0, -15_000.0), v3(-44_000.0, 22.0, -14_000.0)), ("up the Knik", v3(10_000.0, 500.0, 22_000.0), v3(30_000.0, 100.0, 12_500.0))] {
            let camera = looking(eye, at, 55.0);
            let sight = Sight::new(eye, camera.att, camera.fov_y, 1.6);
            life.people_round(eye);
            let jet = JetFrame { pos: eye, vel: (at - eye).unit() * 200.0, alive: true, ..Default::default() };
            let mut spent = [0.0; 4];
            for (k, with) in [false, true].into_iter().enumerate() {
                life.sky = with.then(|| Sky::alaska(country.as_ref(), 5));
                for turn in 0..2 {
                    let start = std::time::Instant::now();
                    for i in 0..6_000 {
                        let time = 100.0 + f64::from(i) / 120.0;
                        if turn == 0 { life.step(&jet, time) } else if i % 2 == 0 { std::hint::black_box(life.picture(&sight, time)); }
                    }
                    spent[turn * 2 + k] = start.elapsed().as_secs_f64() * 1e6 / if turn == 0 { 6_000.0 } else { 3_000.0 };
                }
            }
            println!("{what}: a tick {:.2} us, and {:.2} with them; a picture {:.0} us, and {:.0}; {} bodies", spent[0], spent[1], spent[2], spent[3], life.last_picture().bodies.len());
        }
        return;
    }
    let mut set = Set { stage, app, life, dir: dir.clone(), size, player: None };
    std::fs::create_dir_all(dir).expect("the folder should be writable");
    for s in SCENES.iter().filter(|s| name == "all" || s.contains(name.as_str())) {
        println!("{s}");
        scene(&mut set, s);
    }
}
