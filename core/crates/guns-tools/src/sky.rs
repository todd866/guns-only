//! Named views of the sky, so that anyone can draw the same picture again.
//!
//! `guns sky NAME DIR [WIDTHxHEIGHT] [detail]`, with detail 0 for Apple TV (which draws the scene
//! smaller and enlarges it) or 1 for a Mac, draws every view whose name contains NAME, or all of
//! them. Three names fly through a cloud instead and keep some of the frames: `strip` twelve of them a
//! quarter second apart, `flicker` twelve in a row on the way in, and `leaving` twenty in a row on the
//! way out. `cost` times the whole picture on a graphics card.

use guns_core::{Frame, Quat, frame::PilotFrame, V3, units::deg, v3};
use guns_render::{Camera, Quality, Scene, Seat, TimeOfDay, Weather, cloud_field, clouds};

use crate::offscreen::{Stage, save_png};

/// Every picture is taken in flight, because that is the only way the clouds are ever seen: this
/// many frames of it, at this speed, so that anything carried over from earlier frames shows.
const FRAMES: u32 = 24;
const SPEED: f64 = 230.0;
const FRAME_TIME: f64 = 1.0 / 60.0;

struct View {
    name: String,
    time: TimeOfDay,
    /// Where the last frame is taken, and the way the camera faces and flies.
    at: V3,
    att: Quat,
    pilot: PilotFrame,
}

fn views() -> Vec<View> {
    let mut out = Vec::new();
    for time in TimeOfDay::ALL {
        let (sun, height) = time.sun_angles();
        for metres in [200.0, 3000.0, 9000.0] {
            // Toward the sun the camera looks up only as far as keeps the ground in the picture.
            let up = if metres < 1000.0 { 8.0 } else { 0.0 };
            for (look, heading, pitch) in [("sun", sun, (height - 10.0).clamp(up, 14.0)), ("away", sun + 180.0, up - 6.0), ("level", sun + 100.0, up)] {
                out.push(View {
                    name: format!("{}-{metres}-{look}", time.name()),
                    time,
                    at: v3(0.0, metres, 0.0),
                    att: Quat::from_heading_pitch_bank(deg(heading), deg(pitch), 0.0),
                    pilot: PilotFrame::default(),
                });
            }
        }
    }
    // Among the clouds, turning hard to pass close by one.
    let hard = Quat::from_heading_pitch_bank(deg(40.0), deg(2.0), deg(70.0));
    let ahead = V3::from_heading(deg(40.0), 0.0);
    let beside = way_through(&TimeOfDay::Noon.weather(1), ahead) - ahead * 1100.0 + V3::from_heading(deg(130.0), 0.0) * 420.0;
    let among = v3(beside.x, 2500.0, beside.z);
    out.push(View {
        name: "banked".into(),
        time: TimeOfDay::Noon,
        at: among,
        att: hard,
        pilot: PilotFrame::default(),
    });
    out.push(View {
        name: "tops".into(),
        time: TimeOfDay::Evening,
        at: v3(0.0, 3700.0, 0.0),
        att: Quat::from_heading_pitch_bank(deg(262.0), deg(-4.0), 0.0),
        pilot: PilotFrame::default(),
    });
    // Above everything, where a sight line that climbs never meets a cloud again.
    for (name, time, metres, pitch) in [("high-11000", TimeOfDay::Evening, 11_000.0, -3.0), ("high-18000", TimeOfDay::Noon, 18_000.0, -8.0)] {
        out.push(View {
            name: name.into(),
            time,
            at: v3(0.0, metres, 0.0),
            att: Quat::from_heading_pitch_bank(deg(time.sun_angles().0), deg(pitch), 0.0),
            pilot: PilotFrame::default(),
        });
    }
    // What load does to sight, over the same hard turn.
    let awake = PilotFrame::default();
    for (name, pilot) in [
        ("eyes-grey", PilotFrame { grey: 0.6, tunnel: 0.2, ..awake }),
        ("eyes-tunnel", PilotFrame { grey: 1.0, tunnel: 0.7, ..awake }),
        ("eyes-red", PilotFrame { red: 0.8, ..awake }),
        ("eyes-going", PilotFrame { grey: 1.0, tunnel: 0.8, awake: 0.4, ..awake }),
    ] {
        out.push(View { name: name.into(), time: TimeOfDay::Noon, at: among, att: hard, pilot });
    }
    out
}

/// One frame of level flight along the camera's own nose, `before` seconds short of `at`.
fn frame(stage: &mut Stage, view: &View, before: f64, keep: bool) -> Option<Vec<u8>> {
    let frame = Frame { pilot: view.pilot, ..Frame::default() };
    let eye = view.at - view.att.forward() * (SPEED * before);
    let scene = Scene {
        seat: Seat::Outside,
        frame: &frame,
        camera: Camera { eye, att: view.att, fov_y: deg(60.0), near: 0.1 },
        light: view.time.light(),
        weather: view.time.weather(1),
        time: 100.0 - before,
        exposure: 1.0,
    };
    if keep {
        return Some(stage.picture(&scene));
    }
    stage.draw(&scene);
    None
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns sky NAME DIR [WIDTHxHEIGHT] [detail 0 or 1]\nviews: strip, flicker, leaving, cost, all, or any part of these names");
        views().iter().for_each(|v| eprintln!("  {}", v.name));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let detail = rest.get(1).map_or(0, |d| d.parse().unwrap());
    let mut stage = Stage::open(size, if detail == 0 { Quality::TV } else { Quality::MAC });
    if ["strip", "flicker", "leaving"].contains(&name.as_str()) {
        return strip(&mut stage, dir, size, name);
    }
    if name == "cost" {
        return cost(&mut stage);
    }
    for view in views().iter().filter(|v| name == "all" || v.name.contains(name.as_str())) {
        let start = std::time::Instant::now();
        stage.clouds(&view.time.weather(1));
        let mut picture = None;
        for i in (0..FRAMES).rev() {
            picture = frame(&mut stage, view, i as f64 * FRAME_TIME, i == 0);
        }
        let path = format!("{dir}/{}.png", view.name);
        save_png(&path, size, &picture.expect("at least one frame"));
        println!("{path} in {:.1} s", start.elapsed().as_secs_f64());
    }
}

/// Average time of a frame, with nothing in it but the sky. Meaningless on a software device.
fn cost(stage: &mut Stage) {
    const TIMED: u32 = 300;
    stage.clouds(&TimeOfDay::Noon.weather(1));
    for view in views().iter().filter(|v| v.time == TimeOfDay::Noon && v.pilot == PilotFrame::default()) {
        frame(stage, view, 0.0, false);
        let start = std::time::Instant::now();
        for i in (0..TIMED).rev() {
            frame(stage, view, i as f64 * FRAME_TIME, false);
        }
        println!("{:18} {:.2} ms on {}", view.name, start.elapsed().as_secs_f64() * 1e3 / TIMED as f64, stage.device_name());
    }
}

/// The middle of a cloud that takes about a second and a half to fly through along `way`.
fn way_through(weather: &Weather, way: V3) -> V3 {
    let puffs: Vec<(V3, f64)> = cloud_field::plant(weather)
        .iter()
        .map(|p| (clouds::in_world(weather, 100.0, [p.at[0] as f64, p.at[1] as f64]) + V3::UP * p.at[2] as f64, p.radius as f64))
        .collect();
    let deep = |at: V3| puffs.iter().map(|(c, r)| r - (at - *c).length()).fold(f64::MIN, f64::max);
    let clear = |at: V3| deep(at) < -40.0;
    let through = |c: V3| clear(c - way * 420.0) && clear(c + way * 420.0) && clear(c - way * 750.0);
    let middles = puffs.iter().map(|p| p.0).filter(|c| c.y > 1900.0 && through(*c));
    middles.max_by(|a, b| deep(*a).total_cmp(&deep(*b))).expect("some cloud is the right size")
}

/// Every frame is flown at the full rate, so a flicker or a smear has nowhere to hide.
fn strip(stage: &mut Stage, dir: &str, size: (u32, u32), name: &str) {
    const KEPT: u32 = 12;
    const APART: u32 = 15;
    /// The frame in which the first blue shows.
    const LEAVING: u32 = 120;
    let time = TimeOfDay::Noon;
    let att = Quat::from_heading_pitch_bank(deg(60.0), 0.0, 0.0);
    // The middle of the cloud comes two thirds of the way through.
    let past = SPEED * (KEPT * APART) as f64 * FRAME_TIME * 0.33;
    let view = View { name: "strip".into(), time, at: way_through(&time.weather(1), att.forward()) + att.forward() * past, att, pilot: PilotFrame::default() };
    stage.clouds(&time.weather(1));
    for i in 0..KEPT * APART {
        let before = (KEPT * APART - 1 - i) as f64 * FRAME_TIME;
        let (keep, number) = match name {
            "strip" => (i % APART == APART - 1, i / APART),
            "flicker" => ((APART..APART + KEPT).contains(&i), i.saturating_sub(APART)),
            _ => ((LEAVING..LEAVING + 20).contains(&i), i.saturating_sub(LEAVING)),
        };
        if let Some(picture) = frame(stage, &view, before, keep) {
            save_png(&format!("{dir}/{name}-{:02}.png", number + 1), size, &picture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One value that is not a number spreads through the exposure to the whole picture, so look at a
    /// small one from every kind of height. Needs a graphics device, real or software: run it under
    /// `./gpu-env` where there is no card.
    #[test]
    fn no_height_turns_the_picture_black() {
        let size = (96, 54);
        let mut stage = match Stage::try_open(size, Quality::MAC) {
            Ok(stage) => stage,
            Err(why) => return eprintln!("not checked: {why}"),
        };
        for time in [TimeOfDay::Noon, TimeOfDay::Evening] {
            stage.clouds(&time.weather(1));
            for metres in [15.0, 1_450.0, 2_500.0, 5_400.0, 9_800.0, 10_200.0, 10_900.0, 18_000.0] {
                for pitch in [-60.0, -5.0, 40.0] {
                    let att = Quat::from_heading_pitch_bank(deg(time.sun_angles().0), deg(pitch), 0.0);
                    let view = View { name: String::new(), time, at: v3(0.0, metres, 0.0), att, pilot: PilotFrame::default() };
                    frame(&mut stage, &view, FRAME_TIME, false);
                    let picture = frame(&mut stage, &view, 0.0, true).unwrap();
                    let dark = picture.chunks(4).filter(|p| p[0].max(p[1]).max(p[2]) < 8).count();
                    assert!(dark * 50 < picture.len() / 4, "{} at {metres} m, pitch {pitch}: {dark} black pixels", time.name());
                }
            }
        }
    }
}
