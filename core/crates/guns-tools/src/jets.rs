//! `guns jets SCENE OUT.png [WIDTHxHEIGHT] [--detail 0|1] [--models DIR] [--baked DIR]`: named pictures of
//! aircraft, so that anyone can draw the same one again.

mod far;
mod scenes;

use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_core::{Frame, JetKind, Livery, V3};
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};
use scenes::{below, chase, cockpit, crowd, edge, engines, exhaust, flame, formation, high, pass, roll, vapour, heavies};
use std::path::{Path, PathBuf};

const SCENES: &[&str] = &["orbit", "chase", "brake", "pass", "below", "formation", "far", "steady", "roll", "cockpit-ahead", "cockpit-left", "cockpit-back", "cockpit-turn", "cockpit-turntable", "flame", "exhaust", "engines", "edge", "crowd", "high", "vapour", "heavies"];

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
        stage.picture(&Scene { camera: self.camera, seat: self.seat, light: Light { sun: self.sun }, weather: Weather::default(), time: self.time, exposure: 1.0, frame: &self.frame })
    }
}

pub fn run(args: &[String]) {
    let mut words = Vec::new();
    let mut detail = 0;
    let mut from: Option<PathBuf> = None;
    let mut baked: Option<PathBuf> = None;
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--detail" => detail = rest.next().and_then(|n| n.parse().ok()).expect("--detail 0 or 1"),
            "--models" => from = Some(rest.next().expect("--models DIR").into()),
            "--baked" => baked = Some(rest.next().expect("--baked DIR").into()),
            _ => words.push(a.as_str()),
        }
    }
    let [scene, out, size @ ..] = words.as_slice() else {
        eprintln!("usage: guns jets SCENE OUT.png [WIDTHxHEIGHT] [--detail 0|1] [--models DIR] [--baked DIR]\nscenes: {}", SCENES.join(", "));
        std::process::exit(2);
    };
    let size = size.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let quality = if detail == 0 { Quality::TV } else { Quality::MAC };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..quality });
    stage.clouds(&Weather::default());
    load_ours(&mut stage, from.as_ref().unwrap_or(&models()), baked.as_deref()).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    // Most scenes do without these.
    if let Err(e) = load_flankers(&mut stage, from.as_ref().unwrap_or(&workshop()), baked.as_deref()) {
        eprintln!("drawing without the Flankers: {e}");
    }
    let started = std::time::Instant::now();
    match *scene {
        "orbit" => {
            let frames: Vec<_> = (0..8).map(|i| {
                let mut shot = chase();
                let jet = &mut shot.frame.player;
                jet.att = guns_core::Quat::IDENTITY;
                jet.power = 0.0;
                jet.burner = 0.0;
                jet.surfaces = Default::default();
                let angle = guns_core::units::deg(45.0 * f64::from(i));
                let elevation = if i%2 == 0 { 14.0 } else { -22.0 };
                let eye = jet.pos + guns_core::V3::from_heading(angle, guns_core::units::deg(elevation)) * 22.0;
                shot.camera = scenes::looking(eye, jet.pos, 34.0);
                shot.sun = guns_core::V3::from_heading(angle, guns_core::units::deg(38.0));
                shot.draw(&mut stage)
            }).collect();
            Picture::grid(&frames, 2).save(out);
        }
        "chase" => chase().draw(&mut stage).save(out),
        "brake" => {
            let frames = [0.0, 1.0].map(|travel| scenes::brake(travel).draw(&mut stage));
            Picture::grid(&frames, 1).save(out);
        }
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
        "cockpit-turntable" => {
            // 8 directions around the eye + forward, panel, dusk and night with live Eagle displays over Alaska.
            let out_dir = Path::new(out);
            std::fs::create_dir_all(out_dir).expect("turntable directory");
            let mut stage_live = Stage::open(size, Quality { scale: 1.0, ..quality });
            stage_live.clouds(&Weather::default());
            let fallback = models();
            let dir = from.as_ref().unwrap_or(&fallback);
            load_aircraft(&mut stage_live, JetKind::F22, "f15", |file| read(dir, baked.as_deref(), "f15", file), &[(Livery::Raptor, "f15_color.webp".into()), (Livery::Regular, "f15_blue_color.webp".into())]).unwrap();
            let ck = |file: &str| read(dir, baked.as_deref(), "cockpit", file).unwrap();
            stage_live.load_cockpit(&CockpitFiles { model: &ck("cockpit.glb"), color: &ck("cockpit_color.webp"), detail: &ck("cockpit_detail.webp") }).unwrap();
            let mut make = |yaw: f64, pitch: f64, fov: f64, sun_el: f64| {
                let mut shot = cockpit(&stage_live, yaw, pitch, 0.0);
                shot.frame.player.pos = guns_core::v3(-37_200.0, 1_500.0, -6_500.0);
                shot.frame.player.att = guns_core::Quat::from_heading_pitch_bank(guns_core::units::deg(80.0), guns_core::units::deg(2.0), 0.0);
                shot.frame.player.cas = 300.0 * guns_core::units::KT;
                shot.frame.player.mach = 0.52;
                shot.frame.player.power = 0.85;
                shot.frame.player.throttle = 0.85;
                shot.frame.player.running = 1.0;
                shot.frame.player.dials.fuel = 8_400.0;
                shot.frame.player.ammo = 480;
                let eye = shot.frame.player.pos + shot.frame.player.att.rotate(stage_live.eye(JetKind::F22).unwrap());
                shot.camera = Camera {
                    eye,
                    att: shot.frame.player.att * guns_core::Quat::from_heading_pitch_bank(guns_core::units::deg(yaw), guns_core::units::deg(pitch), 0.0),
                    fov_y: guns_core::units::deg(fov),
                    near: 0.05,
                };
                shot.sun = V3::from_heading(guns_core::units::deg(155.0), guns_core::units::deg(sun_el));
                shot.draw(&mut stage_live)
            };
            let mut ring = Vec::new();
            for (k, yaw) in [0., 45., 90., 135., 180., -135., -90., -45.].into_iter().enumerate() {
                let pic = make(yaw, -6.0, 62.0, 28.0);
                pic.save(&format!("{}/dir-{k}-{yaw:+.0}.png", out_dir.display()));
                ring.push(pic);
            }
            Picture::grid(&ring, 4).save(&format!("{}/turntable.png", out_dir.display()));
            make(0.0, -3.0, 56.0, 28.0).save(&format!("{}/forward.png", out_dir.display()));
            make(0.0, -36.0, 54.0, 28.0).save(&format!("{}/panel.png", out_dir.display()));
            make(-42.0, -52.0, 56.0, 28.0).save(&format!("{}/hands-left.png", out_dir.display()));
            make(42.0, -52.0, 56.0, 28.0).save(&format!("{}/hands-right.png", out_dir.display()));
            make(0.0, -34.0, 54.0, 3.0).save(&format!("{}/dusk.png", out_dir.display()));
            make(0.0, -34.0, 54.0, -14.0).save(&format!("{}/night.png", out_dir.display()));
        }
        "exhaust" => exhaust().draw(&mut stage).save(out),
        "engines" => {
            // Idle, all the power there is without the afterburner, and with it.
            let frames = [(0.0, 0.0), (1.0, 0.0), (2.0, 1.0)].map(|(power, burner)| engines(power, burner).draw(&mut stage));
            Picture::grid(&frames, 3).save(out);
        }
        "edge" => edge().draw(&mut stage).save(out),
        "high" => high().draw(&mut stage).save(out),
        "flame" => {
            // The same moment at noon and at dusk.
            let frames = [55.0, 3.0].map(|height| flame(height).draw(&mut stage));
            Picture::grid(&frames, 1).save(out);
        }
        "crowd" => {
            // Alone and with seven jets out of sight behind the camera. The two should match.
            let frames = [0, 7].map(|behind| crowd(behind).draw(&mut stage));
            Picture::grid(&frames, 2).save(out);
        }
        "heavies" => {
            stage.load_heavies();
            let shot = heavies(0);
            stage.trails(shot.frame.others.iter().flat_map(|j| (0..60).map(|i| guns_render::TrailPoint { at: j.pos - j.vel * (f64::from(i) * 0.8) - j.vel * 0.12, age: i as f32 * 0.8, thick: if i < 59 { 1.0 } else { 0.0 } })).collect());
            let frames = [0, 1].map(|view| heavies(view).draw(&mut stage));
            Picture::grid(&frames, 1).save(out);
        }
        "vapour" => {
            let frames: Vec<Picture> = [(0, 0.9), (1, 0.9), (2, 0.9), (3, 0.9), (0, 0.35), (1, 0.35)].map(|(view, how)| vapour(view, how).draw(&mut stage)).into();
            Picture::grid(&frames, 2).save(out);
        }
        "steady" => far::steady(&mut stage, out, size),
        "far" => far::far(&mut stage, out, size),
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

/// The models the game ships.
pub fn models() -> PathBuf {
    crate::land::assets().join("models")
}

/// The workshop, which also has aircraft the game does not ship yet.
pub fn workshop() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/state/guns-only/assets/models")
}

/// One file of a model, from a folder of its own as in the workshop or from beside all the others as in
/// the game. A texture comes from `baked` when there is one.
pub fn read(dir: &Path, baked: Option<&Path>, folder: &str, name: &str) -> Result<Vec<u8>, String> {
    let (dir, name) = match baked {
        Some(baked) if is_picture(name) => (baked, name.replace(".png", ".astc").replace(".webp", ".astc")),
        _ => (dir, name.to_string()),
    };
    let own = dir.join(folder).join(&name);
    let path = if own.exists() { own } else { dir.join(&name) };
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn is_picture(name: &str) -> bool {
    name.ends_with(".png") || name.ends_with(".webp")
}

pub fn load_aircraft(stage: &mut Stage, kind: JetKind, name: &str, read: impl Fn(&str) -> Result<Vec<u8>, String>, paint: &[(Livery, String)]) -> Result<(), String> {
    let [a, b, c] = [0, 1, 2].map(|i| read(&format!("{name}_lod{i}.glb")));
    let (a, b, c) = (a?, b?, c?);
    let detail = read(&format!("{name}_detail.png")).or_else(|_| read(&format!("{name}_detail.webp")))?;
    let colors = paint.iter().map(|(livery, file)| Ok((*livery, read(file)?))).collect::<Result<Vec<_>, String>>()?;
    let files = AircraftFiles { kinds: &[(kind, [&a, &b, &c])], detail: &detail, colors: &colors.iter().map(|(l, c)| (*l, &c[..])).collect::<Vec<_>>() };
    stage.load(&files).map_err(|e| format!("{name}: {e}"))
}

/// Load the F-15EX and its cockpit.
pub fn load_ours(stage: &mut Stage, dir: &Path, baked: Option<&Path>) -> Result<(), String> {
    load_aircraft(stage, JetKind::F22, "f15", |file| read(dir, baked, "f15", file), &[(Livery::Raptor, "f15_color.webp".into()), (Livery::Regular, "f15_blue_color.webp".into())])?;
    let cockpit = |file: &str| read(dir, baked, "cockpit", file);
    let (model, color, detail) = (cockpit("cockpit.glb")?, cockpit("cockpit_color.webp")?, cockpit("cockpit_detail.webp")?);
    stage.load_cockpit(&CockpitFiles { model: &model, color: &color, detail: &detail }).map_err(|e| format!("cockpit: {e}"))?;
    stage.show_on_displays(&test_card());
    Ok(())
}

fn load_flankers(stage: &mut Stage, dir: &Path, baked: Option<&Path>) -> Result<(), String> {
    for (kind, name) in [(JetKind::Su27, "flanker_su27"), (JetKind::Su35, "flanker_su35")] {
        let paint = [(Livery::Regular, "regular"), (Livery::Veteran, "veteran"), (Livery::Duellist, "duellist"), (Livery::Ace, "ace")];
        let paint = paint.map(|(livery, pilot)| (livery, format!("{name}_{pilot}_color.png")));
        load_aircraft(stage, kind, name, |file| read(dir, baked, "flanker", file), &paint)?;
    }
    Ok(())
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
