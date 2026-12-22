//! `guns jets SCENE OUT.png [WIDTHxHEIGHT] [--detail 0|1] [--models DIR]`: named pictures of
//! aircraft, so that anyone can draw the same one again.

use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_core::frame::Surfaces;
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, Side, V3, units::deg, v3};
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::{Camera, Light, Quality, Scene, Seat, head};
use std::path::{Path, PathBuf};

const SCENES: &[&str] = &["chase", "pass", "below", "formation", "far", "steady", "roll", "cockpit-ahead", "cockpit-left", "cockpit-back", "cockpit-turn"];

/// One picture to draw: everything `Scene` needs, owned.
struct Shot {
    frame: Frame,
    camera: Camera,
    seat: Seat,
    sun: V3,
    time: f64,
}

impl Shot {
    fn draw(&self, stage: &mut Stage) -> Picture {
        stage.picture(&Scene { camera: self.camera, seat: self.seat, light: Light { sun: self.sun }, time: self.time, exposure: 1.0, frame: &self.frame })
    }
}

pub fn run(args: &[String]) {
    let mut words = Vec::new();
    let mut detail = 0;
    let mut models = home().join(".local/state/guns-only/assets/models");
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--detail" => detail = rest.next().and_then(|n| n.parse().ok()).expect("--detail 0 or 1"),
            "--models" => models = rest.next().expect("--models DIR").into(),
            _ => words.push(a.as_str()),
        }
    }
    let [scene, out, size @ ..] = words.as_slice() else {
        eprintln!("usage: guns jets SCENE OUT.png [WIDTHxHEIGHT] [--detail 0|1] [--models DIR]\nscenes: {}", SCENES.join(", "));
        std::process::exit(2);
    };
    let size = size.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let quality = if detail == 0 { Quality::TV } else { Quality::MAC };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..quality });
    load(&mut stage, &models);
    let started = std::time::Instant::now();
    match *scene {
        "chase" => chase().draw(&mut stage).save(out),
        "pass" => pass().draw(&mut stage).save(out),
        "below" => below().draw(&mut stage).save(out),
        "formation" => formation().draw(&mut stage).save(out),
        "cockpit-ahead" => cockpit(&stage, 0.0, -2.0, 0.0).draw(&mut stage).save(out),
        "cockpit-left" => cockpit(&stage, -112.0, -9.0, 0.0).draw(&mut stage).save(out),
        "cockpit-back" => cockpit(&stage, 141.0, -3.0, 0.0).draw(&mut stage).save(out),
        "cockpit-turn" => {
            // Shadows crossing the panel as the jet turns under a high sun.
            let frames: Vec<Picture> = (0..6).map(|i| cockpit(&stage, 0.0, -24.0, i as f64 * 60.0).draw(&mut stage)).collect();
            Picture::grid(&frames, 3).save(out);
        }
        "steady" => steady(&mut stage, out, size),
        "far" => far(&mut stage, out, size),
        "roll" => {
            let frames: Vec<Picture> = (0..12).map(|i| roll(i as f64 / 12.0).draw(&mut stage)).collect();
            Picture::grid(&frames, 4).save(out);
        }
        _ => {
            eprintln!("no scene called {scene}; there are {}", SCENES.join(", "));
            std::process::exit(2);
        }
    }
    println!("{out} on {} in {:.1} s", stage.device_name(), started.elapsed().as_secs_f64());
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// Load whichever models are there, and say which are not.
fn load(stage: &mut Stage, dir: &Path) {
    let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| eprintln!("no {name}: {e}")).ok();
    let family = |stem: &str| Some([read(&format!("{stem}_lod0.glb"))?, read(&format!("{stem}_lod1.glb"))?, read(&format!("{stem}_lod2.glb"))?]);
    let mut put = |kinds: &[(JetKind, &[Vec<u8>; 3])], detail: &str, colors: &[(Livery, String)]| {
        let Some(detail) = read(detail) else { return };
        let colors: Vec<(Livery, Vec<u8>)> = colors.iter().filter_map(|(l, name)| Some((*l, read(name)?))).collect();
        let files = AircraftFiles {
            kinds: &kinds.iter().map(|(k, [a, b, c])| (*k, [&a[..], &b[..], &c[..]])).collect::<Vec<_>>(),
            detail: &detail,
            colors: &colors.iter().map(|(l, c)| (*l, &c[..])).collect::<Vec<_>>(),
        };
        if let Err(e) = stage.load(&files) {
            eprintln!("could not load {:?}: {e}", files.kinds.iter().map(|k| k.0).collect::<Vec<_>>());
        }
    };
    if let Some(f22) = family("f22/f22") {
        put(&[(JetKind::F22, &f22)], "f22/f22_detail.png", &[(Livery::Raptor, "f22/f22_color.png".into())]);
    }
    for (kind, name) in [(JetKind::Su27, "flanker/flanker_su27"), (JetKind::Su35, "flanker/flanker_su35")] {
        let Some(flanker) = family(name) else { continue };
        let paint = [(Livery::Regular, "regular"), (Livery::Veteran, "veteran"), (Livery::Duellist, "duellist"), (Livery::Ace, "ace")];
        let paint = paint.map(|(livery, pilot)| (livery, format!("{name}_{pilot}_color.png")));
        put(&[(kind, &flanker)], &format!("{name}_detail.png"), &paint);
    }
    if let (Some(model), Some(color), Some(detail)) = (read("cockpit/cockpit.glb"), read("cockpit/cockpit_color.png"), read("cockpit/cockpit_detail.png")) {
        if let Err(e) = stage.load_cockpit(&CockpitFiles { model: &model, color: &color, detail: &detail }) {
            eprintln!("could not load the cockpit: {e}");
        }
        stage.show_on_displays(&test_card());
    }
}

/// Something for the cockpit displays to show until the instruments are drawn: rings, a compass
/// card's ticks and a horizon, in the places given by `guns_render::models::SCREENS`.
fn test_card() -> Picture {
    let mut card = Picture::blank((1024, 1024));
    for (k, (_, [x, y, w, h])) in guns_render::models::SCREENS.iter().enumerate() {
        let (left, top, wide, high) = (x * 1024.0, y * 1024.0, w * 1024.0, h * 1024.0);
        for py in 0..high as u32 {
            for px in 0..wide as u32 {
                let (u, v) = ((px as f32 + 0.5) / wide * 2.0 - 1.0, ((py as f32 + 0.5) / high * 2.0 - 1.0) * high / wide);
                let (r, turn) = ((u * u + v * v).sqrt(), v.atan2(u).to_degrees());
                let line = |d: f32, width: f32| (1.0 - (d.abs() / width - 0.5).max(0.0) * 2.0).clamp(0.0, 1.0);
                let ring = line(r - 0.8, 0.012) + line(r - 0.4, 0.010) * 0.6;
                let tick = if (0.72..0.8).contains(&r) { line((turn / 10.0 - (turn / 10.0).round()) * 0.14, 0.012) } else { 0.0 };
                let jet = line(u, 0.02) * f32::from(v.abs() < 0.07) + line(v, 0.02) * f32::from(u.abs() < 0.05);
                let (ink, paper) = match k {
                    3 => ([0.2, 0.9, 1.0], if v + 0.2 * u < 0.0 { [0.02, 0.07, 0.16] } else { [0.10, 0.06, 0.02] }),
                    4 | 5 => ([1.0, 0.75, 0.3], [0.004, 0.005, 0.006]),
                    _ => ([0.35, 0.95, 0.6], [0.004, 0.010, 0.012]),
                };
                let on = if k >= 4 { line((v * 9.0 - (v * 9.0).round()) * 0.11, 0.03) * f32::from(u.abs() < 0.3 + 0.4 * ((v * 9.0).round() * 2.7).sin().abs()) } else { ring + tick + jet };
                let i = (((top as u32 + py) * 1024 + left as u32 + px) * 4) as usize;
                for c in 0..3 {
                    card.rgba[i + c] = ((paper[c] + (ink[c] - paper[c]) * on.min(1.0)).sqrt() * 235.0) as u8;
                }
            }
        }
    }
    card
}

fn jet(id: u32, kind: JetKind, livery: Livery, pos: V3, att: Quat) -> JetFrame {
    let side = if kind == JetKind::F22 { Side::Player } else { Side::Bandit };
    JetFrame { id: JetId(id), side, kind, livery, pos, att, vel: att.forward() * 180.0, tas: 180.0, power: 1.0, throttle: 1.0, ..Default::default() }
}

fn raptor(pos: V3, att: Quat) -> JetFrame {
    jet(1, JetKind::F22, Livery::Raptor, pos, att)
}

/// From the pilot's seat in a hard left turn, looking `side` degrees right and `up` degrees up,
/// with the turn `round` degrees further on.
fn cockpit(stage: &Stage, side: f64, up: f64, round: f64) -> Shot {
    let bank = if round == 0.0 && up > -20.0 { -52.0 } else { -20.0 };
    let mut player = raptor(v3(0.0, 1800.0, 0.0), Quat::from_heading_pitch_bank(deg(20.0 + round), deg(4.0), deg(bank)));
    player.g = 4.0;
    player.surfaces = Surfaces { tail: [-0.3, -0.3], leading_flap: 0.4, ..Default::default() };
    let head = head::motion(&player);
    // Looking behind, a pilot twists and leans toward that side.
    let lean = v3(0.17 * side.signum(), 0.03, 0.07) * (side.abs() / 60.0 - 1.0).clamp(0.0, 1.0);
    let eye = head.eye(&player, stage.eye(JetKind::F22).unwrap_or(v3(0.0, 1.2, 5.0)) + lean);
    let others = vec![jet(2, JetKind::Su27, Livery::Regular, player.pos + player.att.rotate(v3(-30.0, 60.0, 260.0)), player.att)];
    Shot {
        camera: Camera { eye, att: player.att * head.applied(Quat::from_heading_pitch_bank(deg(side), deg(up), 0.0)), fov_y: deg(60.0), near: 0.1 },
        frame: Frame { player, others, ..Default::default() },
        seat: Seat::Cockpit,
        sun: V3::from_heading(deg(150.0), deg(34.0)),
        time: 5.0,
    }
}

/// A camera at `from`, looking at `to`, level with the horizon.
fn looking(from: V3, to: V3, fov_deg: f64) -> Camera {
    Camera { eye: from, att: Quat::look(to - from, V3::UP), fov_y: deg(fov_deg), near: 0.1 }
}

/// Where the outside camera rides in play: behind and a little above, rolling half as far as the jet.
fn chase() -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(6.0), deg(30.0));
    let mut player = raptor(v3(0.0, 1500.0, 0.0), att);
    player.power = 2.0;
    player.burner = 1.0;
    player.surfaces = Surfaces { leading_flap: 0.25, tail: [-0.25, -0.1], flaperon: [0.1, -0.1], nozzle: [0.35, 0.35], ..Default::default() };
    let view = Quat::from_heading_pitch_bank(deg(20.0), deg(-5.0), deg(12.0));
    let eye = player.pos + view.rotate(v3(0.0, 3.5, -16.0));
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: Camera { eye, att: view, fov_y: deg(60.0), near: 0.1 },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(118.0), deg(11.0)),
        time: 3.0,
    }
}

/// Slow and nose-high, 20 m above the ground, seen from beside its path.
fn pass() -> Shot {
    let mut player = raptor(v3(0.0, 20.0, 0.0), Quat::from_heading_pitch_bank(deg(90.0), deg(17.0), deg(-4.0)));
    player.agl = 20.0;
    player.surfaces = Surfaces { leading_flap: 0.8, tail: [-0.45, -0.45], flaperon: [0.6, 0.6], gear: 1.0, ..Default::default() };
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: looking(v3(12.0, 15.0, -30.0), v3(1.0, 13.0, 0.0), 58.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(215.0), deg(24.0)),
        time: 1.0,
    }
}

/// Overhead in a turn, seen from the ground side against the sky.
fn below() -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(75.0), deg(8.0), deg(-38.0));
    let mut player = raptor(v3(0.0, 600.0, 0.0), att);
    player.power = 2.0;
    player.burner = 0.7;
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: looking(v3(4.0, 578.0, -16.0), v3(0.0, 600.0, 0.0), 50.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(235.0), deg(16.0)),
        time: 2.0,
    }
}

/// Every paint scheme, in a loose line abreast stepped down the slope of the picture.
fn formation() -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(4.0), deg(8.0));
    let lead = v3(0.0, 2500.0, 0.0);
    let line = [
        (JetKind::Su27, Livery::Regular, v3(-17.0, 2.0, -9.0)),
        (JetKind::Su27, Livery::Veteran, v3(-33.0, 5.0, -20.0)),
        (JetKind::Su35, Livery::Duellist, v3(17.0, -2.0, -9.0)),
        (JetKind::Su35, Livery::Ace, v3(33.0, -4.0, -20.0)),
    ];
    let others = line.iter().enumerate().map(|(i, (kind, livery, at))| jet(i as u32 + 2, *kind, *livery, lead + att.rotate(*at), att)).collect();
    Shot {
        frame: Frame { player: raptor(lead, att), others, ..Default::default() },
        camera: looking(lead + att.rotate(v3(-10.0, 9.0, 31.0)), lead + att.rotate(v3(-3.0, 0.5, -10.0)), 56.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(-62.0), deg(15.0)),
        time: 4.0,
    }
}

/// A bandit turning away at `distance`, just above the horizon.
fn bandit_at(distance: f64, time: f64) -> Shot {
    let eye = v3(0.0, 2000.0, 0.0);
    let to = V3::from_heading(deg(24.0), deg(2.5));
    let att = Quat::from_heading_pitch_bank(deg(80.0) + time * 0.2, deg(5.0), deg(-65.0));
    let mut other = jet(2, JetKind::Su27, Livery::Regular, eye + to * distance, att);
    other.surfaces.tail = [-0.4, -0.4];
    Shot {
        frame: Frame { player: raptor(eye - to * 500.0, Quat::IDENTITY), others: vec![other], ..Default::default() },
        camera: looking(eye, eye + V3::from_heading(deg(22.0), deg(1.0)) * 100.0, 60.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(250.0), deg(20.0)),
        time,
    }
}

/// Four distances, each as a whole picture, and a sheet of close-ups with every pixel enlarged.
fn far(stage: &mut Stage, out: &str, size: (u32, u32)) {
    let stem = out.strip_suffix(".png").unwrap_or(out);
    let close: Vec<Picture> = [200.0, 600.0, 1500.0, 3000.0]
        .iter()
        .map(|&distance| {
            let shot = bandit_at(distance, 0.0);
            let whole = shot.draw(stage);
            whole.save(&format!("{stem}-{distance:.0}m.png"));
            let (x, y) = shot.camera.project(size.0 as f64 / size.1 as f64, shot.frame.others[0].pos).expect("the bandit is ahead");
            let at = ((x * 0.5 + 0.5) * size.0 as f64, (0.5 - y * 0.5) * size.1 as f64);
            let span = if distance < 400.0 { 120 } else { 60 };
            whole.close_up(at, (span, span), 720 / span)
        })
        .collect();
    Picture::grid(&close, 4).save(out);
}

/// Whether a far jet holds still to the eye. Prints how much light it takes from the sky, and how
/// dark its darkest pixel is, as it creeps across one pixel in eighths, nose-on where the wings are
/// thinnest. Then how much the picture changes where one way of drawing takes over from another.
fn steady(stage: &mut Stage, out: &str, size: (u32, u32)) {
    let look = |stage: &mut Stage, distance: f64, creep: f64| {
        let eye = v3(0.0, 2000.0, 0.0);
        let pixel = 2.0 * (deg(30.0)).tan() / size.1 as f64;
        let to = V3::from_heading(0.0, deg(6.0));
        let att = Quat::look(-to, V3::UP) * Quat::from_heading_pitch_bank(deg(6.0), 0.0, deg(20.0));
        let other = jet(2, JetKind::Su27, Livery::Veteran, eye + to * distance + V3::RIGHT * (creep * pixel * distance), att);
        let shot = Shot {
            frame: Frame { player: raptor(eye - to * 500.0, Quat::IDENTITY), others: vec![other], ..Default::default() },
            camera: looking(eye, eye + to, 60.0),
            seat: Seat::Outside,
            sun: V3::from_heading(deg(200.0), deg(35.0)),
            time: 0.0,
        };
        shot.draw(stage).close_up((size.0 as f64 * 0.5, size.1 as f64 * 0.5), (100, 100), 1)
    };
    // The same sky with the jet too far away to see.
    let empty = look(stage, 4.0e6, 0.0);
    let dark = |p: &Picture| {
        let brightness = |t: &[u8; 4]| (t[0] as f64 + t[1] as f64 + t[2] as f64) / 3.0;
        let pairs = empty.rgba.as_chunks::<4>().0.iter().zip(p.rgba.as_chunks::<4>().0);
        // One step of difference is only the noise that hides banding.
        let taken = pairs.map(|(sky, t)| brightness(sky) - brightness(t)).filter(|d| *d > 1.0);
        taken.fold((0.0, 0.0f64), |(sum, most), d| (sum + d, most.max(d)))
    };
    let mut close = Vec::new();
    for distance in [1500.0, 3000.0, 6000.0] {
        println!("{distance:.0} m: total and deepest darkening at each eighth of a pixel");
        for i in 0..8 {
            let p = look(stage, distance, i as f64 / 8.0);
            let (sum, most) = dark(&p);
            assert!(sum > 0.0 && sum < 100_000.0, "expected one small jet, but found {sum}");
            println!("  {i}/8  {sum:7.0} {most:5.1}");
            if i % 2 == 0 {
                close.push(p.close_up((50.0, 50.0), (24, 24), 16));
            }
        }
    }
    Picture::grid(&close, 4).save(out);
    // Same jet a hair nearer and further than each change-over, found from its width in pixels.
    let per_metre = size.1 as f64 / (2.0 * (deg(30.0)).tan());
    for width in [300.0, 60.0, 8.0] {
        let there = |w: f64| 2.0 * 11.6 * per_metre / w;
        let (a, b) = (look(stage, there(width * 1.02), 0.0), look(stage, there(width * 0.98), 0.0));
        let (c, d) = (look(stage, there(width * 1.10), 0.0), look(stage, there(width * 1.06), 0.0));
        let differ = |a: &Picture, b: &Picture| a.rgba.iter().zip(&b.rgba).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / dark(a).0.max(1.0);
        println!("{width:3.0} pixels wide: change across the change-over {:.3}, for the same step beside it {:.3}", differ(&a, &b), differ(&c, &d));
    }
}

/// One twelfth of a turn each, seen from the chase position with the camera level.
fn roll(turn: f64) -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(4.0), deg(360.0 * turn));
    let mut player = raptor(v3(0.0, 1500.0, 0.0), att);
    player.surfaces = Surfaces { aileron: [0.5, -0.5], tail: [0.2, -0.2], ..Default::default() };
    let view = Quat::from_heading_pitch_bank(deg(20.0), deg(1.0), 0.0);
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: Camera { eye: player.pos + view.rotate(v3(0.0, 3.0, -17.0)), att: view, fov_y: deg(52.0), near: 0.1 },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(118.0), deg(14.0)),
        time: turn * 2.0,
    }
}
