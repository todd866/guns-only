//! Flies the browser game's recorded flights again from their stick movements alone, and checks that
//! every one stays with the recording. Up to a minute of random flying, with wind, turbulence and fuel
//! burning off, must agree to 1e-8.

mod gusts;

use flate2::read::GzDecoder;
use guns_core::math::wrap_pi;
use guns_core::{Quat, V3, v3};
use guns_flight::{
    Atmosphere, Command, Handling, Jet, Pilot, Power, Roll, Start, Stick, calibrated, corner_speed, f22, steady_wind,
};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;

const CLOSE: f64 = 1e-8;

fn unpack(bytes: &[u8]) -> String {
    let mut text = String::new();
    GzDecoder::new(bytes).read_to_string(&mut text).unwrap();
    text
}

/// Recorded rows by flight, each a map from column to value. Empty columns are missing.
fn recordings() -> HashMap<String, Vec<HashMap<String, f64>>> {
    let text = unpack(include_bytes!("../data/flights.csv.gz"));
    let mut lines = text.lines();
    let names: Vec<&str> = lines.next().unwrap().split(',').collect();
    let mut out: HashMap<String, Vec<_>> = HashMap::new();
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        let values = names.iter().zip(&cells).skip(1).filter(|(_, v)| !v.is_empty());
        out.entry(cells[0].into()).or_default().push(values.map(|(k, v)| (k.to_string(), v.parse().unwrap())).collect());
    }
    out
}

/// The largest difference seen, and where.
#[derive(Debug, Default)]
struct Worst {
    size: f64,
    what: &'static str,
    tick: usize,
}

impl Worst {
    fn see(&mut self, what: &'static str, tick: usize, size: f64) {
        if size.is_nan() || size > self.size {
            *self = Worst { size: if size.is_nan() { f64::INFINITY } else { size }, what, tick };
        }
    }
}

fn fly(case: &Value, rows: &[HashMap<String, f64>]) -> Worst {
    let start = |k: &str| case["initial"][k].as_f64().unwrap();
    let day = if case["atmosphere"] == "isa76" { Atmosphere::Standard } else { Atmosphere::Temperate };
    let turbulence = (case["wind"] == "turbulence_b0a7").then(gusts::Turbulence::new);
    let wind = |at: V3| match (&turbulence, case["wind"].as_str().unwrap()) {
        (Some(t), _) => t.sample(at),
        (None, "modern_high") => steady_wind(at),
        (None, "none") => V3::ZERO,
        (None, other) => panic!("no such wind: {other}"),
    };
    let from = v3(start("x"), start("y"), start("z"));
    let begin = Start {
        pos: from,
        vel: V3::from_heading(start("chi"), start("gamma")) * start("speed"),
        bank: start("bank"),
        mass: start("mass"),
        lever: case["engine_seed"].as_f64().unwrap(),
    };
    let mut jet = Jet::new(begin, wind(from), day, Handling::Original);
    jet.fuel = case["fuel_initial_lb"].as_f64();
    let mut pilot = Pilot::default();
    let mut lever = begin.lever;
    let assisted = case["assisted"].as_bool().unwrap();
    let segments = case["segments"].as_array().unwrap();
    let (mut next, mut now) = (0, &segments[0]);
    let mut rows = rows.iter().peekable();
    let mut worst = Worst::default();

    for tick in 0..case["ticks"].as_u64().unwrap() as usize {
        if next < segments.len() && segments[next]["tick"] == tick {
            now = &segments[next];
            next += 1;
        }
        let input = |k: &str| now[k].as_f64().unwrap_or(0.0);
        let command = if case["level"] == "stick" {
            lever = now["lever01"].as_f64().map_or(lever, |x| x * f22::LEVER_MAX);
            let stick = Stick {
                pitch: input("pitch"),
                g: None,
                roll: input("roll"),
                yaw: input("yaw"),
                power: if assisted && now["lever01"].is_null() { Power::Speed(corner_speed(&jet)) } else { Power::Lever(lever) },
                override_limit: now["override"].as_bool().unwrap(),
                hold_level: assisted,
            };
            jet.gear.down = case["gear_system"].as_bool().unwrap() && now["gear_down"].as_bool().unwrap_or(false);
            pilot.command(&stick, &jet)
        } else {
            Command {
                g: input("g"),
                bank: if now["bank"] == "follow" { jet.bank } else { input("bank") },
                lever: input("throttle"),
                rudder: input("rudder"),
                roll: if now["direct"].as_bool().unwrap() { Roll::Stick(input("roll") + input("sas")) } else { Roll::ToBank },
                alpha: now["alpha"].as_f64(),
            }
        };
        jet.step(&command, wind);

        while rows.peek().is_some_and(|r| r["tick"] <= tick as f64) {
            rows.next();
        }
        let Some(row) = rows.peek().filter(|r| r["tick"] == tick as f64 + 1.0) else { continue };
        let r = |k: &str| row.get(k).copied().unwrap_or(0.0);
        let mut see = |what, size: f64| worst.see(what, tick + 1, size);
        let place = v3(r("x"), r("y"), r("z"));
        see("position over distance flown", (jet.pos - place).length() / (place - from).length().max(200.0));
        let velocity = V3::from_heading(r("chi"), r("gamma")) * r("speed");
        see("velocity over speed", (jet.vel - velocity).length() / r("speed").max(20.0));
        let turned = jet.att.conjugate() * Quat::new(r("qw"), r("qx"), r("qy"), r("qz"));
        see("attitude", 2.0 * v3(turned.x, turned.y, turned.z).length());
        see("rates", (jet.rates - v3(r("p"), r("q"), r("r"))).length());
        see("reported bank", wrap_pi(jet.bank - r("bank")).abs());
        see("mass", (jet.mass / r("mass") - 1.0).abs());
        see("fuel", (jet.fuel.unwrap_or(0.0) - r("fuel_lb")).abs() / 12_000.0);
        see("gear", (jet.gear.leg - r("gear")).abs() + (jet.gear.door - r("gear_door")).abs());
        see("spool", (jet.spool - r("spool")).abs());
        see("nozzle", (jet.nozzle - r("nozzle")).abs());
        see("speed brake", (jet.brake - r("speed_brake")).abs());
        see("flap", (jet.leading_flap - r("lef")).abs());
        see("command g", (command.g - r("cmd_g")).abs() / 10.0);
        see("command bank", wrap_pi(command.bank - r("cmd_bank")).abs());
        see("command alpha", (command.alpha.unwrap_or(0.0) - r("cmd_alpha")).abs());
        see("lift", (jet.lift_g - r("nz_lift")).abs() / 10.0);
        see("felt g", (jet.g - r("nz_pilot")).abs() / 10.0);
        see("thrust", (jet.thrust - r("thrust_n")).abs() / 3e5);
        see("mach", (jet.mach() - r("mach")).abs());
        see("airspeed", (calibrated(jet.tas(), &jet.air()) * 1.94384 - r("kcas")).abs() / 500.0);
        see("alpha", (jet.alpha() - r("alpha")).abs());
        see("beta", (jet.beta() - r("beta")).abs());
        see("buffet", (jet.buffet as u32 as f64 - r("buffet")).abs());
    }
    worst
}

#[test]
fn every_recorded_flight_is_flown_again() {
    let cases: Vec<Value> = serde_json::from_str(&unpack(include_bytes!("../data/cases.json.gz"))).unwrap();
    let recorded = recordings();
    assert_eq!(cases.len(), 32);
    let mut bad = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        let worst = fly(case, &recorded[id]);
        println!("{id:<24} {:.1e} {} at tick {}", worst.size, worst.what, worst.tick);
        if worst.size > CLOSE {
            bad.push((id, worst));
        }
    }
    assert!(bad.is_empty(), "left the recording: {bad:#?}");
}
