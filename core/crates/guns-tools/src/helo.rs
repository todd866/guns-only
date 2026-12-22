//! The helicopter, its ship and its missions.
//!
//! `guns helo NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws one of the named pictures, or `all`. Models come
//! from core/assets, or from the workshop when the variable HELO_MODELS names it.

use crate::jets::{load_aircraft, models, read};
use crate::land::{assets, load_land};
use crate::offscreen::Stage;
use guns_app::helo::{HeloFlight, Sortie};
use guns_app::helo_guest::Guest;
use guns_app::helo_view::{HeloChase, cockpit, overlay};
use guns_core::frame::{Rotors, Surfaces};
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, units::deg, v3};
use guns_render::jets::CockpitFiles;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};
use guns_flight::helo::jobs::Stage as Job;
use std::path::PathBuf;

/// Pictures of the aircraft alone against the sky.
const STUDIO: [&str; 12] = ["seat", "seat-left", "seat-down", "seat-right", "quarter", "side", "right", "behind", "above", "below", "nose", "parked"];

pub fn folder() -> PathBuf {
    std::env::var_os("HELO_MODELS").map_or_else(models, PathBuf::from)
}

pub fn load(stage: &mut Stage) {
    let dir = folder();
    let paint = [(Livery::Army, "heron_army_color.png".into()), (Livery::Navy, "heron_navy_color.png".into())];
    load_aircraft(stage, JetKind::Heron, "heron", |file| read(&dir, None, "heron", file), &paint).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let ship = |file: &str| read(&dir, None, "ship", file).or_else(|_| read(&crate::jets::workshop(), None, "ship", file));
    load_aircraft(stage, JetKind::Ship, "ship", ship, &[(Livery::Navy, "ship_color.png".into())]).unwrap_or_else(|e| eprintln!("drawing without the ship: {e}"));
    let part = |name: &str| read(&dir, None, "heron", name).unwrap_or_else(|e| panic!("{e}"));
    let (model, color, detail) = (part("heron_cockpit.glb"), part("heron_cockpit_color.png"), part("heron_cockpit_detail.png"));
    stage.load_cockpit_of(JetKind::Heron, &CockpitFiles { model: &model, color: &color, detail: &detail }).expect("the helicopter's cockpit");
}

pub fn turning(turn: f32) -> Rotors {
    Rotors { turn: [turn, turn * 4.6], spin: [27.0, 124.6], cone: 0.055, forward: 0.02, left: 0.015, tailplane: 0.5, wash: 14.0, ..Default::default() }
}

fn heron(pos: V3, att: Quat, livery: Livery, rotors: Rotors) -> JetFrame {
    JetFrame { id: JetId(1), kind: JetKind::Heron, livery, pos, att, surfaces: Surfaces { gear: 1.0, rotors, ..Default::default() }, agl: 900.0, ..Default::default() }
}

pub fn run(args: &[String]) {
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
    load(&mut stage);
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
            _ => (0.0, -7.0),
        };
        let camera = Camera { eye: middle + att.rotate(stage.eye(JetKind::Heron).unwrap()), att: att * Quat::from_heading_pitch_bank(deg(side), deg(up), 0.0), fov_y: deg(64.0), near: 0.05 };
        let frame = Frame { player, ..Default::default() };
        let scene = Scene { camera, seat: Seat::Cockpit, light: Light { sun: V3::from_heading(deg(80.0), deg(38.0)) }, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame };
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
        load(&mut stage);
        let time_of_day = guns_render::TimeOfDay::Evening;
        load_land(&mut stage, &assets());
        stage.clouds(&time_of_day.weather(1));
        let ground = stage.land().ground().expect("the land").clone();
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
            let picture = (t * 120.0).round() as u64 % 2 == 0;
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
            let words = overlay(flight, &frame, &camera, &ground, false, size);
            stage.picture_under(&scene, &words).save(&format!("{dir}/{}-{}.png", self.name, next + 1));
            println!("{dir}/{}-{}.png at {t:.1} s, {:.0} m up", self.name, next + 1, flight.helo.height);
            next += 1;
        });
    }
}
