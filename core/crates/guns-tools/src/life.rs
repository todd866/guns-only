//! Named pictures of what lives on the land.
//!
//! `guns life NAME DIRECTORY [WIDTHxHEIGHT] [detail] [scale] [scaler]` draws every scene whose name contains NAME,
//! or `all`. A scene of several moments gives one numbered picture for each. `guns life look -` says what
//! there is near each place.

use guns_core::{Frame, JetFrame, JetId, JetKind, Quat, V3, units::deg, v3};
use guns_life::{Ask, Body, Country, Life, Picture, Shape, Sight, Temper};
use guns_render::{Camera, Quality, Scene, Seat, TimeOfDay};

use crate::offscreen::Stage;
use crate::world;

const TIME: TimeOfDay = TimeOfDay::Evening;
const WIND: V3 = v3(3.2, 0.0, 1.9);
/// Where the scenes are laid.
const PLACE: V3 = v3(29_480.0, 0.0, 30_930.0);

struct Shot {
    camera: Camera,
    player: Option<JetFrame>,
}

struct Set<'a> {
    stage: &'a mut Stage,
    life: Life,
    size: (u32, u32),
    dir: String,
    seat: Seat,
    others: Vec<JetFrame>,
}

/// A jet out of the way, for scenes that have none.
fn nobody(at: V3) -> JetFrame {
    JetFrame { id: JetId(1), pos: at + V3::UP * 6_000.0, alive: false, ..Default::default() }
}

fn flying(pos: V3, heading: f64, speed: f64, bank: f64) -> JetFrame {
    let way = V3::from_heading(heading, 0.0);
    JetFrame { id: JetId(1), kind: JetKind::F22, pos, att: Quat::from_heading_pitch_bank(heading, deg(1.5), bank), vel: way * speed, tas: speed, g: 1.0, power: 1.0, throttle: 1.0, ..Default::default() }
}

fn looking(eye: V3, at: V3, tall: f64) -> Camera {
    Camera { eye, att: Quat::look((at - eye).unit(), V3::UP), fov_y: deg(tall), near: 0.5 }
}

impl Set<'_> {
    fn height(&mut self, at: V3) -> f64 {
        self.stage.land().ground().expect("the land is loaded").height(at.x, at.z)
    }

    fn above(&mut self, at: V3, up: f64) -> V3 {
        v3(at.x, self.height(at) + up, at.z)
    }

    fn draw(&mut self, shot: &Shot, time: f64, name: Option<&str>) {
        let sight = Sight::new(shot.camera.eye, shot.camera.att, shot.camera.fov_y, self.size.0 as f64 / self.size.1 as f64);
        let picture = self.life.picture(&sight, time);
        self.stage.life().show(picture);
        self.expose(shot, time, name);
    }

    fn expose(&mut self, shot: &Shot, time: f64, name: Option<&str>) {
        let frame = Frame { player: shot.player.unwrap_or(JetFrame { alive: false, ..nobody(shot.camera.eye) }), others: self.others.clone(), ..Default::default() };
        let scene = Scene { camera: shot.camera, seat: self.seat, light: TIME.light(), weather: TIME.weather(1), time, exposure: 1.0, frame: &frame };
        match name {
            None => self.stage.draw(&scene),
            Some(name) => {
                let path = format!("{}/{name}.png", self.dir);
                self.stage.picture(&scene).save(&path);
                println!("{path}");
            }
        }
    }

    /// One moment, with a few pictures before it for the clouds to settle.
    fn still(&mut self, name: &str, shot: &Shot, time: f64) {
        for i in (1..8).rev() {
            self.draw(shot, time - i as f64 / 60.0, None);
        }
        self.draw(shot, time, Some(name));
        let p = self.life.last_picture();
        println!("  {} bodies, {} puffs", p.bodies.len(), p.puffs.len());
    }

    /// Life as it is at a moment with nobody flying near. Returns the time.
    fn settle(&mut self, at: V3, time: f64) -> f64 {
        self.life.restart();
        self.life.people_round(at);
        self.life.step(&nobody(at), time);
        time
    }

    /// Fly for some seconds, and keep one picture in so many. `at` says where the jet and the camera are.
    fn film(&mut self, name: &str, start: f64, long: f64, every: usize, at: impl Fn(&mut Set<'_>, f64) -> (JetFrame, Camera, Seat)) {
        for frame in 0..(long * 60.0) as usize {
            let t = frame as f64 / 60.0;
            let (jet, camera, seat) = at(self, t);
            for k in 0..2 {
                let time = start + t + k as f64 / 120.0;
                self.life.step(&JetFrame { pos: jet.pos + jet.vel * (k as f64 / 120.0), ..jet }, time);
                for h in self.life.happenings() {
                    println!("  {:.2}: {:?} {:?}, loudness {:.3}", h.time - start, h.who, h.what, h.loud);
                }
            }
            let keep = frame % every == 0;
            // The clouds and the eye need a few pictures to settle, not all of them.
            if keep || frame % every > every.saturating_sub(5) {
                self.seat = seat;
                self.draw(&Shot { camera, player: Some(jet) }, start + t, keep.then(|| format!("{name}-{frame:03}")).as_deref());
            }
        }
        self.seat = Seat::Outside;
    }

    /// The nearest place with a level dry field for a good way round.
    fn open_field(&mut self, near: V3) -> V3 {
        let land = self.stage.land().country().expect("the land is loaded");
        let open = |p: V3| {
            (0..49).all(|k| {
                let (e, n) = (p.x + (k % 7 - 3) as f64 * 38.0, p.z + (k / 7 - 3) as f64 * 38.0);
                let c = land.cover(e, n);
                c.field > 0.75 && c.forest < 0.1 && land.steepness(e, n) < 0.09
            })
        };
        let spots = (0..81 * 81).map(|k| near + v3((k % 81 - 40) as f64 * 100.0, 0.0, (k / 81 - 40) as f64 * 100.0));
        let best = spots.filter(|p| open(*p)).min_by(|a, b| (*a - near).length().total_cmp(&(*b - near).length())).expect("an open field");
        println!("  in the field at {:.0} {:.0}", best.x, best.z);
        best
    }

    /// Somewhere with a boat on it.
    fn lake(&mut self) -> Option<V3> {
        for k in 0..400 {
            let at = PLACE + v3((k % 20 - 10) as f64 * 5_000.0, 0.0, (k / 20 - 10) as f64 * 5_000.0);
            self.life.people_round(at);
            if let Some(t) = self.life.traffic().find(|t| t.0 == Shape::Boat && t.2.length() > 3.0) {
                return Some(t.1);
            }
        }
        None
    }

    /// Geese near by, at least so many: where and how they fly.
    fn geese(&self, count: f64) -> (V3, V3) {
        let all = self.life.flocks().filter(|f| f.0 == Shape::Goose);
        let (_, n, at, vel) = all.min_by(|a, b| ((a.1 as f64 - count).abs()).total_cmp(&(b.1 as f64 - count).abs())).expect("some geese");
        println!("  {n} geese at {at:?}");
        (at, vel)
    }

    /// The vehicle that is going fastest near here, on its way for a while already.
    fn runner(&self, at: V3, within: f64) -> (Shape, V3, V3) {
        let near = self.life.traffic().filter(|t| (t.1 - at).flat().length() < within);
        near.max_by(|a, b| a.2.length().total_cmp(&b.2.length())).expect("someone is driving")
    }
}

/// Seconds before a jet meets the geese.
const MEET: f64 = 8.0;

const SCENES: [&str; 17] = ["airfield", "load", "models", "birds", "beasts", "liftoff", "farm", "bolt", "village", "boat", "wash", "dust-side", "dust-back", "dust-mile", "geese", "scatter", "pass"];

fn scene(set: &mut Set<'_>, name: &str) {
    let sun = TIME.light().sun;
    let level = |v: V3| v.flat().unit();
    match name {
        // Every model in a row, near enough to judge.
        "models" | "birds" | "beasts" => {
            let birds = name == "birds";
            let beasts = name == "beasts";
            let at = set.above(guns_world::runway::THRESHOLD + V3::from_heading(deg(340.0), 0.0) * 1_200.0, 0.0);
            let away = if birds { 5.0 } else if beasts { 9.0 } else { 46.0 };
            let step = if birds { 1.7 } else if beasts { 2.4 } else { 7.2 };
            let shapes: Vec<Shape> = Shape::ALL.into_iter().filter(|s| if birds { s.is_bird() } else { !s.is_bird() && (*s as u16 >= Shape::Cow as u16) == beasts }).collect();
            let along = V3::from_heading(deg(340.0), 0.0);
            let across = v3(along.z, 0.0, -along.x);
            for (k, turn) in [deg(150.0), deg(35.0)].into_iter().enumerate() {
                let mut p = Picture::default();
                for (i, shape) in shapes.iter().enumerate() {
                    let up = if birds { 3.0 } else { 0.0 };
                    let spot = at + along * ((i as f64 - (shapes.len() - 1) as f64 * 0.5) * step) + V3::UP * up;
                    let tint = match shape {
                        Shape::Goose => [0.355, 0.290, 0.220],
                        Shape::Gull => [0.62, 0.62, 0.60],
                        Shape::Crow => [0.018, 0.018, 0.021],
                        Shape::SnowGoose => [0.78, 0.77, 0.74],
                        Shape::Cow => [0.16, 0.060, 0.028],
                        Shape::Horse => [0.10, 0.040, 0.018],
                        Shape::Sheep => [0.55, 0.51, 0.43],
                        Shape::Moose => [0.040, 0.026, 0.018],
                        Shape::Bear => [0.085, 0.045, 0.022],
                        Shape::Crane => [0.36, 0.335, 0.30],
                        Shape::Eagle => [0.075, 0.048, 0.030],
                        Shape::Bus => [0.68, 0.33, 0.012],
                        Shape::Tractor => [0.035, 0.19, 0.04],
                        _ => [0.34, 0.025, 0.020],
                    };
                    p.add(Body { shape: *shape, at: spot, turn: Quat::from_heading_pitch_bank(deg(340.0) + turn, 0.0, 0.0), scale: 1.0, tint, pose: if beasts { [1.3 + 2.0 * k as f32, 0.45 * k as f32, if *shape == Shape::Person { 2.7 } else { 0.0 }, 0.4] } else { [0.9 + 1.4 * k as f32, 0.6, 0.12, 0.0] }, vel: V3::ZERO });
                }
                set.stage.life().show(&p);
                let shot = Shot { camera: looking(at - across * away + V3::UP * (away * 0.42), at + V3::UP * if birds { 2.7 } else { 0.8 }, 38.0), player: None };
                (0..6).for_each(|i| set.expose(&shot, i as f64 / 60.0, None));
                set.expose(&shot, 0.1, Some(&format!("{name}-{k}")));
            }
        }
        "dust-side" | "dust-back" | "dust-mile" => {
            let time = set.settle(PLACE, 200.0);
            let (shape, at, vel) = set.runner(PLACE, 5_000.0);
            println!("  a {shape:?} at {at:?} going {:.1} m/s", vel.length());
            let way = level(vel);
            let mut side = v3(way.z, 0.0, -way.x);
            // With the sun behind the camera, or in its face.
            if (side.dot(sun) > 0.0) == (name == "dust-back") {
                side *= -1.0;
            }
            let middle = at - way * 70.0;
            let (off, up) = if name == "dust-mile" { (1_600.0, 160.0) } else { (130.0, 60.0) };
            let eye = set.above(middle + side * off + way * (off * 0.25), up);
            set.still(name, &Shot { camera: looking(eye, middle + V3::UP * 2.0, if name == "dust-mile" { 40.0 } else { 52.0 }), player: None }, time);
        }
        "geese" => {
            let time = set.settle(PLACE, 200.0);
            let (at, vel) = set.geese(18.0);
            let n = 20;
            let way = level(vel);
            let side = v3(way.z, 0.0, -way.x);
            let middle = at - way * (n as f64 * 0.45);
            for k in 0..4 {
                let t = time + k as f64 * 0.09;
                let shot = Shot { camera: looking(middle + side * 24.0 + way * (12.0 + 1.5 * k as f64) - V3::UP * 5.0, middle + way * (1.5 * k as f64), 50.0), player: None };
                set.still(&format!("{name}-{k}"), &shot, t);
            }
        }
        // The jet through the middle of the flock, seen from behind it.
        "scatter" => {
            let time = set.settle(PLACE, 200.0);
            let (at, vel) = set.geese(30.0);
            let there = at + vel * MEET;
            let heading = vel.heading() + deg(35.0);
            let path = |t: f64| flying(there + V3::from_heading(heading, 0.0) * ((t - time - MEET) * 220.0), heading, 220.0, deg(8.0));
            let mut tick = 0;
            for frame in 0..60 * 12 {
                let t = time + frame as f64 / 60.0;
                while time + tick as f64 / 120.0 <= t {
                    let t = time + tick as f64 / 120.0;
                    set.life.step(&path(t), t);
                    for h in set.life.happenings() {
                        println!("  {:.2}: {:?}, loudness {:.3}", h.time - time, h.what, h.loud);
                    }
                    tick += 1;
                }
                let geese = set.life.flocks().map(|f| f.2).min_by(|a, b| (*a - at - vel * (t - time)).length().total_cmp(&(*b - at - vel * (t - time)).length())).expect("geese");
                let across = V3::from_heading(heading + deg(90.0), 0.0);
                let eye = geese - V3::from_heading(heading, 0.0) * 70.0 + across * 75.0 - V3::UP * 14.0;
                let shot = Shot { camera: looking(eye, geese + V3::UP * 6.0, 62.0), player: Some(path(t)) };
                let keep = frame >= 150 && frame % 30 == 0;
                set.draw(&shot, t, keep.then(|| format!("{name}-{:03}", frame)).as_deref());
            }
        }
        // White geese in a stubble field, from the cockpit at a hundred feet, straight at them.
        "liftoff" => {
            let field = set.open_field(PLACE);
            let time = set.settle(field, 200.0);
            set.life.ask(&Ask::Feeding { count: 280, at: [field.x, field.z] });
            let heading = deg(25.0);
            set.film(name, time, 7.4, 12, |set, t| {
                let mut jet = flying(field + V3::from_heading(heading, 0.0) * ((t - 7.0) * 215.0), heading, 215.0, 0.0);
                jet.pos.y = set.height(field) + 31.0;
                let eye = set.stage.eye(JetKind::F22).unwrap_or(v3(0.0, 1.2, 5.0));
                (jet, Camera { eye: jet.pos + jet.att.rotate(eye), att: Quat::from_heading_pitch_bank(heading, deg(-3.5), 0.0), fov_y: deg(66.0), near: 0.05 }, Seat::Cockpit)
            });
        }
        // Animals and a tractor in a field, and a jet that comes over low.
        "farm" | "bolt" => {
            let field = set.open_field(PLACE);
            let time = set.settle(field, 200.0);
            let at = |e: f64, n: f64| [field.x + e, field.z + n];
            if name == "farm" {
                set.life.ask(&Ask::Tractor { from: at(-120.0, 10.0), to: at(120.0, 30.0) });
                set.life.ask(&Ask::Audience { cars: 4, at: at(20.0, -62.0), facing: 0.3 });
            } else {
                set.life.ask(&Ask::Animals { shape: Shape::Cow, count: 16, at: at(-22.0, 0.0), spread: 34.0 });
                set.life.ask(&Ask::Animals { shape: Shape::Horse, count: 6, at: at(30.0, 14.0), spread: 22.0 });
                set.life.ask(&Ask::Animals { shape: Shape::Sheep, count: 26, at: at(16.0, -26.0), spread: 20.0 });
            }
            set.life.ask(&Ask::Person { at: at(-8.0, -46.0), facing: 0.0, temper: Temper::ShakesFist });
            set.life.ask(&Ask::Person { at: at(-5.5, -45.0), facing: 0.0, temper: Temper::Waves });
            let heading = deg(80.0);
            set.film(name, time, 9.0, 60, |set, t| {
                let mut jet = flying(field + v3(0.0, 0.0, 60.0) + V3::from_heading(heading, 0.0) * ((t - 5.0) * 220.0), heading, 220.0, deg(6.0));
                jet.pos.y = set.height(field) + 34.0;
                let eye = set.above(field + v3(-26.0, 0.0, -78.0), 15.0);
                let look = field + v3(4.0, 0.0, 6.0);
                (jet, looking(eye, set.above(look, 3.0), 56.0), Seat::Outside)
            });
        }
        // People and jets at work round the apron.
        "airfield" => {
            let home = guns_world::maps::CANYON.home();
            let time = set.settle(home.point(720.0, 190.0), 200.0);
            let point = |along: f64, across: f64| {
                let p = home.point(along, across);
                [p.x, p.z]
            };
            set.life.ask(&Ask::Airfield { taxiway: vec![point(560.0, 120.0), point(1_100.0, 120.0)], jets: 2, apron: point(720.0, 190.0), facing: home.heading() });
            let eye = set.above(home.point(620.0, 80.0), 16.0);
            let camera = looking(eye, set.above(home.point(720.0, 175.0), 1.0), 50.0);
            for k in 0..3 {
                set.others = set.life.taxiing(time + 6.0 * k as f64).collect();
                set.still(&format!("{name}-{k}"), &Shot { camera, player: None }, time + 6.0 * k as f64);
            }
            set.others.clear();
        }
        "village" => {
            let time = set.settle(PLACE, 200.0);
            let eye = set.above(PLACE + v3(-150.0, 0.0, -120.0), 42.0);
            let at = set.above(PLACE, 2.0);
            set.still(name, &Shot { camera: looking(eye, at, 50.0), player: None }, time);
        }
        "boat" => {
            let Some(at) = set.lake() else { return println!("  no water wide enough") };
            let time = set.settle(at, 200.0);
            for (shape, at, vel) in set.life.traffic().filter(|t| matches!(t.0, Shape::Boat | Shape::FloatPlane)).collect::<Vec<_>>() {
                let way = level(vel);
                let eye = at - way * 34.0 + v3(way.z, 0.0, -way.x) * 22.0 + V3::UP * 17.0;
                set.still(&format!("{name}-{shape:?}"), &Shot { camera: looking(eye, at - way * 10.0, 50.0), player: None }, time);
            }
        }
        // What a very low pass does to dry grass, seen from beside it.
        "wash" => {
            let field = set.open_field(PLACE);
            let time = set.settle(field, 200.0);
            let heading = deg(60.0);
            set.film(name, time, 6.0, 30, |set, t| {
                let mut jet = flying(field + V3::from_heading(heading, 0.0) * ((t - 3.0) * 240.0), heading, 240.0, 0.0);
                jet.pos.y = set.height(jet.pos) + 11.0;
                let eye = set.above(field + V3::from_heading(heading + deg(200.0), 0.0) * 46.0, 7.0);
                (jet, looking(eye, set.above(field + V3::from_heading(heading, 0.0) * 25.0, 4.0), 60.0), Seat::Outside)
            });
        }
        // How long the card takes over the worst of it, with and without.
        "load" => {
            let field = set.open_field(PLACE);
            let start = set.settle(field, 200.0);
            for k in 0..720 {
                let mut jet = flying(field + V3::from_heading(deg(60.0), 0.0) * ((k as f64 / 120.0 - 4.5) * 240.0), deg(60.0), 240.0, 0.0);
                jet.pos.y = set.height(jet.pos) + 11.0;
                set.life.step(&jet, start + k as f64 / 120.0);
            }
            let time = start + 6.0;
            let village = set.above(PLACE + v3(-150.0, 0.0, -120.0), 42.0);
            let beside = set.above(field + V3::from_heading(deg(260.0), 0.0) * 46.0, 7.0);
            let along = set.above(field - V3::from_heading(deg(60.0), 0.0) * 30.0, 12.0);
            for (place, camera) in [
                ("the village", looking(village, village + (PLACE - village).flat() - V3::UP * 40.0, 50.0)),
                ("beside a low pass", looking(beside, set.above(field + V3::from_heading(deg(60.0), 0.0) * 25.0, 4.0), 60.0)),
                ("in the wash of it", looking(along, set.above(field + V3::from_heading(deg(60.0), 0.0) * 200.0, 6.0), 60.0)),
            ] {
                let shot = Shot { camera, player: None };
                let mut took = [Vec::new(), Vec::new()];
                for i in 0..160 {
                    let with = i % 2;
                    let sight = Sight::new(camera.eye, camera.att, camera.fov_y, set.size.0 as f64 / set.size.1 as f64);
                    let none = Picture::default();
                    set.stage.life().show(if with == 1 { set.life.picture(&sight, time) } else { &none });
                    let begun = std::time::Instant::now();
                    set.expose(&shot, time, None);
                    took[with].push(begun.elapsed().as_secs_f64() * 1e3);
                }
                let [without, with] = took.map(|mut t| {
                    t.sort_by(f64::total_cmp);
                    t[t.len() / 2]
                });
                let p = set.life.last_picture();
                println!("  {place}: {without:.2} ms without, {with:.2} ms with {} bodies and {} puffs", p.bodies.len(), p.puffs.len());
            }
        }
        // Low across the country behind the jet, as a player sees it.
        _ => {
            let start = v3(26_500.0, 0.0, 27_500.0);
            let heading = deg(42.0);
            let time = set.settle(start, 200.0);
            let way = V3::from_heading(heading, 0.0);
            let mut up = set.height(start) + 75.0;
            let mut tick = 0;
            for frame in 0..60 * 14 {
                let t = time + frame as f64 / 60.0;
                let mut jet = flying(start + way * ((t - time) * 200.0), heading, 200.0, 0.0);
                let ahead = (0..8).map(|k| set.height(jet.pos + way * (k as f64 * 60.0))).fold(0.0, f64::max) + 55.0;
                up += (ahead - up) * 0.02;
                jet.pos.y = up;
                while time + tick as f64 / 120.0 <= t {
                    set.life.step(&jet, time + tick as f64 / 120.0);
                    tick += 1;
                }
                let camera = Camera { eye: jet.pos - way * 26.0 + V3::UP * 6.5, att: Quat::from_heading_pitch_bank(heading, deg(-7.0), 0.0), fov_y: deg(60.0), near: 0.5 };
                if frame % 30 >= 24 || frame % 30 == 0 {
                    set.draw(&Shot { camera, player: Some(jet) }, t, (frame % 30 == 0).then(|| format!("{name}-{:03}", frame)).as_deref());
                }
            }
        }
    }
}

/// Milliseconds the processor takes over a low flight across the busiest country.
fn cost(life: &mut Life, ground: &guns_world::Ground) {
    let start = v3(26_500.0, 0.0, 27_500.0);
    let way = V3::from_heading(deg(42.0), 0.0);
    life.people_round(start);
    let (mut steps, mut pictures) = (Vec::new(), Vec::new());
    let (mut bodies, mut puffs) = (0, 0);
    for frame in 0..1200 {
        let t = 200.0 + frame as f64 / 60.0;
        let mut jet = flying(start + way * ((t - 200.0) * 220.0), deg(42.0), 220.0, 0.0);
        jet.pos.y = ground.height(jet.pos.x, jet.pos.z) + 60.0;
        let begun = std::time::Instant::now();
        (0..2).for_each(|k| life.step(&jet, t + k as f64 / 120.0));
        let stepped = std::time::Instant::now();
        let p = life.picture(&Sight::new(jet.pos + V3::UP * 6.0, Quat::from_heading_pitch_bank(deg(42.0), deg(-5.0), 0.0), deg(60.0), 1.54), t);
        (bodies, puffs) = (bodies.max(p.bodies.len()), puffs.max(p.puffs.len()));
        pictures.push(stepped.elapsed().as_secs_f64() * 1e3);
        steps.push((stepped - begun).as_secs_f64() * 1e3);
    }
    for (name, mut ms) in [("moving on", steps), ("the picture", pictures)] {
        ms.sort_by(f64::total_cmp);
        println!("{name}: middle {:.3} ms, 99th in a hundred {:.3}, worst {:.3}", ms[ms.len() / 2], ms[ms.len() * 99 / 100], ms[ms.len() - 1]);
    }
    println!("at most {bodies} bodies and {puffs} puffs");
}

/// The life of the loaded land, with nobody in it yet.
pub fn peopled(stage: &mut Stage) -> Life {
    let mut life = Life::new(1, stage.land().country().expect("the land is loaded"), WIND);
    life.lamps = 0.6;
    life.add_homes(stage.land().homes());
    life
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns life NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1] [scale] [scaler]\nscenes: {}, or all; or look, or cost", SCENES.join(", "));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1280, 832), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let detail = rest.get(1).map_or(1, |d| d.parse().unwrap());
    let scale = rest.get(2).map_or(1.0, |s| s.parse().unwrap());
    let quality = Quality { scale, upscaler: rest.get(3).is_some_and(|w| w == "scaler"), ..if detail == 0 { Quality::TV } else { Quality::MAC } };
    let mut stage = world::open(size, quality, &world::Files::default());
    let mut life = peopled(&mut stage);
    if name == "look" {
        for at in [PLACE, v3(18_000.0, 0.0, 42_000.0), v3(21_600.0, 0.0, 12_300.0), v3(33_000.0, 0.0, 29_700.0)] {
            let start = std::time::Instant::now();
            life.people_round(at);
            life.step(&nobody(at), 200.0);
            println!("near {at:?}, peopled in {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
            for (shape, at, vel) in life.traffic() {
                println!("  {shape:?} at {:.0} {:.0}, {:.0} m/s", at.x, at.z, vel.length());
            }
            for (shape, n, at) in life.herds() {
                println!("  {n} {shape:?} at {:.0} {:.0}", at.x, at.z);
            }
            for (temper, at) in life.folk() {
                println!("  someone who {temper:?} at {:.0} {:.0}", at.x, at.z);
            }
            for (shape, n, at, _) in life.flocks() {
                println!("  {n} {shape:?} at {:.0} {:.0}, {:.0} up", at.x, at.z, at.y);
            }
        }
        return;
    }
    if name == "cost" {
        return cost(&mut life, stage.land().ground().expect("the land is loaded"));
    }
    let mut set = Set { stage: &mut stage, life, size, dir: dir.clone(), seat: Seat::Outside, others: Vec::new() };
    for s in SCENES.iter().filter(|s| name == "all" || s.contains(name.as_str())) {
        println!("{s}");
        scene(&mut set, s);
    }
}
