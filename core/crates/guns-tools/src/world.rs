//! The whole world with the player's jet in it.
//!
//! `guns world NAME DIRECTORY [WIDTHxHEIGHT] [detail] [scale] [scaler]` draws one of the named pictures,
//! or `all`. `scale` is the size of the scene against the picture, and the word `scaler` prepares it
//! for a scaler, then stretches it plainly.
//! `strip` flies low along the canyon and keeps 48 frames at 60 to the second. `steady` flies the
//! same way for five seconds and measures what changes from frame to frame that should not.
//! `shadows` holds a runway camera still for three heights in the morning and evening.

mod shadows;

use std::path::PathBuf;

use guns_core::frame::Surfaces;
use guns_core::{Frame, JetFrame, JetId, JetKind, Quat, V3, units::deg, v3};
use guns_life::{Life, Sight};
use guns_render::land::Season;
use guns_render::{Camera, Quality, Scene, Seat, TimeOfDay, head};

use crate::jets::{load_ours, models};
use crate::land::{assets, load_land};
use crate::offscreen::Stage;
use crate::picture::Picture;

const FRAME_TIME: f64 = 1.0 / 60.0;
const SPEED: f64 = 230.0;
const NAMES: [&str; 9] = ["high", "canyon", "forest", "final", "cockpit", "low", "shaded", "turning", "beneath"];

pub struct Shot {
    player: JetFrame,
    camera: Camera,
    seat: Seat,
    time: f64,
}

/// Each picture `before` seconds before its moment, so that the clouds and the scaler have frames to
/// lead up with.
pub fn shot(stage: &mut Stage, name: &str, before: f64) -> Shot {
    let (att, pos, above) = match name {
        // Over the river, burners lit, the evening sun ahead and to the right.
        "canyon" => (Quat::from_heading_pitch_bank(deg(212.0), deg(5.0), deg(24.0)), v3(17_600.0, 0.0, 33_400.0), 420.0),
        "forest" => (Quat::from_heading_pitch_bank(deg(200.0), deg(3.0), deg(-72.0)), v3(-20_000.0, 0.0, -22_000.0), 75.0),
        // A mile and a half out on a three degree slope.
        "final" => {
            let back = V3::from_heading(deg(340.0), 0.0) * -2_400.0;
            let touch = guns_world::runway::THRESHOLD + V3::from_heading(deg(340.0), 0.0) * 300.0;
            (Quat::from_heading_pitch_bank(deg(340.0), deg(5.5), 0.0), touch + back + V3::UP * 141.0, f64::NAN)
        }
        "cockpit" => (Quat::from_heading_pitch_bank(deg(133.0), deg(-3.0), deg(-14.0)), v3(33_050.0, 0.0, 28_250.0), 300.0),
        // Skimming a field away from the sun, with the jet's own shadow racing ahead of it.
        "low" => (Quat::from_heading_pitch_bank(deg(62.0), 0.0, 0.0), v3(21_600.0, 0.0, 12_300.0), 16.0),
        // Among the mountains, where one of them stands before the sun.
        "shaded" => (Quat::from_heading_pitch_bank(deg(150.0), 0.0, deg(4.0)), out_of_the_sun(stage), 60.0),
        // The first hard turn of a flight, a little below the clouds. Their bases stand on edge.
        "turning" => (Quat::from_heading_pitch_bank(deg(205.0), deg(6.0), deg(62.0)), v3(18_000.0, 1_140.0, 42_000.0), f64::NAN),
        // Just under the bases, looking along them.
        "beneath" => (Quat::from_heading_pitch_bank(deg(225.0), deg(4.0), 0.0), v3(18_000.0, 1_330.0, 42_000.0), f64::NAN),
        // Above the cirrus.
        "high" => (Quat::from_heading_pitch_bank(deg(225.0), deg(2.0), deg(8.0)), v3(18_000.0, 11_500.0, 42_000.0), f64::NAN),
        // Down the canyon, below its rim.
        _ => (Quat::from_heading_pitch_bank(deg(133.0), 0.0, deg(4.0)), v3(33_300.0, 0.0, 27_900.0), 85.0),
    };
    let landing = name == "final";
    let speed = if landing { 72.0 } else { SPEED };
    let way = if landing { V3::from_heading(deg(340.0), deg(-3.0)) } else { V3::from_heading(att.forward().heading(), 0.0) };
    let ground = |stage: &mut Stage, p: V3| stage.land().ground().expect("the land is loaded").height(p.x, p.z);
    let start = if above.is_nan() { pos } else { v3(pos.x, ground(stage, pos) + above, pos.z) };
    // The long flight is a straight line, and has to clear everything along it.
    let start = if name == "steady" { v3(start.x, (0..130).map(|i| ground(stage, start - way * (i as f64 * 10.0))).fold(0.0, f64::max) + 45.0, start.z) } else { start };
    let pos = start - way * (speed * before);
    let mut player = JetFrame { id: JetId(1), kind: JetKind::F22, pos, att, vel: way * speed, tas: speed, g: 1.0, agl: pos.y - ground(stage, pos), power: 1.0, throttle: 1.0, ..Default::default() };
    player.surfaces = Surfaces { leading_flap: 0.25, tail: [-0.15, -0.1], flaperon: [0.1, -0.1], ..Default::default() };
    match name {
        "canyon" => (player.power, player.burner) = (2.0, 1.0),
        "forest" => (player.g, player.power, player.burner, player.surfaces.tail) = (6.0, 2.0, 0.6, [-0.35, -0.35]),
        "final" => player.surfaces = Surfaces { leading_flap: 0.8, tail: [-0.3, -0.3], flaperon: [0.6, 0.6], gear: 1.0, ..Default::default() },
        _ => {}
    }
    let (heading, _, bank) = att.heading_pitch_bank();
    // The outside camera rides behind and a little above, and rolls half as far as the jet.
    let behind = |side: f64, up: f64, back: f64, down: f64, turn: f64| {
        let view = Quat::from_heading_pitch_bank(heading + deg(turn), deg(down), bank * 0.45);
        (Camera { eye: player.pos + view.rotate(v3(side, up, -back)), att: view, fov_y: deg(60.0), near: 0.5 }, Seat::Outside)
    };
    let (camera, seat) = match name {
        "canyon" => behind(1.0, 3.2, 21.0, -7.0, 14.0),
        "forest" => behind(-1.0, 4.0, 24.0, -5.0, -6.0),
        // As the game's own camera does, this one rolls with the jet.
        "turning" => (Camera { eye: player.pos + att.rotate(v3(0.0, 5.5, -27.0)), att, fov_y: deg(52.0), near: 0.5 }, Seat::Outside),
        "beneath" => (Camera { eye: player.pos + att.rotate(v3(0.0, 4.0, -27.0)), att: Quat::from_heading_pitch_bank(heading, deg(12.0), 0.0), fov_y: deg(60.0), near: 0.5 }, Seat::Outside),
        "low" => behind(3.0, 7.0, 26.0, -8.0, 4.0),
        "final" => behind(2.0, 4.5, 27.0, -5.0, -7.0),
        "cockpit" => {
            let motion = head::motion(&player);
            let eye = motion.eye(&player, stage.eye(JetKind::F22).unwrap_or(v3(0.0, 1.2, 5.0)));
            let look = Quat::from_heading_pitch_bank(deg(-8.0), deg(-7.0), 0.0);
            (Camera { eye, att: player.att * motion.applied(look), fov_y: deg(66.0), near: 0.05 }, Seat::Cockpit)
        }
        _ => behind(0.0, 3.0, 20.0, -4.0, 0.0),
    };
    Shot { player, camera, seat, time: 100.0 - before }
}

/// The place among the mountains, 60 m up, that lies deepest in the shade of the evening.
fn out_of_the_sun(stage: &mut Stage) -> V3 {
    let sun = TimeOfDay::Evening.light().sun;
    let ground = stage.land().ground().expect("the land is loaded");
    let depth = |p: V3| (1..200).map(|i| p + sun * (i as f64 * 25.0)).map(|q| ground.height(q.x, q.z) - q.y).fold(f64::MIN, f64::max);
    let spots = (0..60 * 60).map(|k| v3(-38_000.0 + (k % 60) as f64 * 150.0, 0.0, -40_000.0 + (k / 60) as f64 * 150.0));
    let up = |p: V3| v3(p.x, ground.height(p.x, p.z) + 60.0, p.z);
    spots.max_by(|a, b| depth(up(*a)).total_cmp(&depth(up(*b)))).expect("some spots")
}

const TIME: TimeOfDay = TimeOfDay::Evening;

impl Shot {
    pub fn place(&self) -> V3 {
        self.player.pos
    }

    /// Bring life on to the moment of this picture, as the game does, and hand it over.
    pub fn live(&self, life: &mut Option<Life>, stage: &mut Stage) {
        if let Some(life) = life {
            (0..2).for_each(|k| life.step(&self.player, self.time + k as f64 / 120.0));
            let (w, h) = stage.scene_size();
            let sight = Sight::new(self.camera.eye, self.camera.att, self.camera.fov_y, w as f64 / h as f64);
            stage.life().show(life.picture(&sight, self.time));
        }
    }

    /// The same moment from the cockpit or the camera of each of so many in one formation, `apart` metres from one to the next.
    pub fn formation(&self, many: usize, apart: f64) -> Vec<(Frame, Camera, Seat)> {
        let across = self.player.att.right().flat().unit_or(V3::RIGHT);
        let back = self.player.vel.flat().unit_or(V3::FORWARD);
        let place = |i: usize| {
            let side = [0.0, 1.0, -1.0, 2.0][i % 4];
            across * (side * apart) - back * (side.abs() * apart)
        };
        let jet = |i: usize| JetFrame { id: JetId(1 + i as u32), pos: self.player.pos + place(i), ..self.player };
        (0..many)
            .map(|i| {
                let others = (0..4).filter(|k| *k != i).map(jet).collect();
                (Frame { player: jet(i), others, ..Default::default() }, Camera { eye: self.camera.eye + place(i), ..self.camera }, self.seat)
            })
            .collect()
    }

    pub fn scene<'a>(&self, (frame, camera, seat): &'a (Frame, Camera, Seat)) -> Scene<'a> {
        Scene { camera: *camera, seat: *seat, light: TIME.light(), weather: TIME.weather(1), time: self.time, exposure: 1.0, frame }
    }

    pub fn with<T>(&self, use_it: impl FnOnce(&Scene<'_>) -> T) -> T {
        let frame = Frame { player: self.player, ..Default::default() };
        use_it(&Scene { camera: self.camera, seat: self.seat, light: TIME.light(), weather: TIME.weather(1), time: self.time, exposure: 1.0, frame: &frame })
    }
}

/// Where to find what the world is made of.
pub struct Files {
    /// core/assets.
    pub assets: PathBuf,
    pub models: PathBuf,
    /// Aircraft textures packed by `guns bake`, if they are.
    pub baked: Option<PathBuf>,
}

impl Default for Files {
    fn default() -> Files {
        Files { assets: assets(), models: models(), baked: None }
    }
}

/// Ends the program if anything is missing: a picture or a time without the jet would mislead.
pub fn open(size: (u32, u32), quality: Quality, files: &Files) -> Stage {
    let mut stage = Stage::open(size, quality);
    load_ours(&mut stage, &files.models, files.baked.as_deref()).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    load_land(&mut stage, &files.assets, &guns_render::guns_world::maps::CANYON);
    stage.land().season = Season { lamps: 150.0, ..Season::default() };
    stage.clouds(&TIME.weather(1));
    stage
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns world NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1] [scale] [scaler]\npictures: {}, strip, steady, shadows or all", NAMES.join(", "));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let detail = rest.get(1).map_or(1, |d| d.parse().unwrap());
    let scale = rest.get(2).map_or(1.0, |s| s.parse().unwrap());
    let quality = Quality { scale, upscaler: rest.get(3).is_some_and(|w| w == "scaler"), ..if detail == 0 { Quality::TV } else { Quality::MAC } };
    if name == "shadows" {
        std::fs::create_dir_all(dir).expect("a folder for shadow pictures");
        let mut stage = Stage::open(size, quality);
        load_ours(&mut stage, &models(), None).expect("the jet");
        load_land(&mut stage, &assets(), &guns_render::guns_world::maps::CANYON);
        shadows::pictures(|file, scene| {
            stage.picture(scene).save(&format!("{dir}/{file}.png"));
        });
        return;
    }
    if name == "steady" {
        return steady(dir, size, quality);
    }
    let mut stage = open(size, quality, &Files::default());
    if let Some(many) = name.strip_prefix("panes-") {
        // `panes-2-cockpit`: that view from each of two jets in one formation.
        let (many, view) = many.split_once('-').expect("how many, and a view");
        let many = many.parse().expect("how many");
        stage.split(many);
        for i in (0..24).rev() {
            let shot = shot(&mut stage, view, i as f64 * FRAME_TIME);
            let all = shot.formation(many, 14.0);
            let scenes: Vec<_> = all.iter().map(|one| shot.scene(one)).collect();
            if i > 0 {
                stage.start_panes(&scenes, |_, _| {});
                stage.wait_all();
            } else {
                stage.panes_under(&scenes, &guns_render::Overlay::new(size)).save(&format!("{dir}/{name}.png"));
            }
        }
        return;
    }
    if name == "strip" {
        for i in 0..48 + 20 {
            let shot = shot(&mut stage, name, (67 - i) as f64 * FRAME_TIME);
            if i < 20 {
                shot.with(|s| stage.draw(s));
            } else {
                shot.with(|s| stage.picture(s)).save(&format!("{dir}/strip-{:02}.png", i - 19));
            }
        }
        return;
    }
    for name in NAMES.iter().filter(|n| name == "all" || *n == name) {
        for i in (1..24).rev() {
            shot(&mut stage, name, i as f64 * FRAME_TIME).with(|s| stage.draw(s));
        }
        shot(&mut stage, name, 0.0).with(|s| stage.picture(s)).save(&format!("{dir}/{name}.png"));
        println!("{dir}/{name}.png");
    }
}

/// Carry each frame over to the next along the motion worked out for a scaler, and see what is left.
/// Things that stand still in the world should match. What does not is flicker, popping, or motion
/// worked out wrongly.
fn steady(dir: &str, size: (u32, u32), quality: Quality) {
    const FRAMES: usize = 300;
    let mut stage = open(size, quality, &Files::default());
    // A second renderer tells how everything moved. Its own pictures are not used.
    let mut follower = open(size, Quality { upscaler: true, ..quality }, &Files::default());
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut last: Option<Vec<f32>> = None;
    let mut total = vec![0f32; w * h];
    let mut worst = vec![0f32; w * h];
    let mut each = Vec::new();
    let (mut still, mut carried) = (0.0, 0.0);
    for i in 0..FRAMES + 20 {
        let before = (FRAMES + 19 - i) as f64 * FRAME_TIME;
        let picture = shot(&mut stage, "steady", before).with(|s| stage.picture(s));
        let motion = shot(&mut follower, "steady", before).with(|s| follower.motion(s));
        let grey: Vec<f32> = picture.rgba.as_chunks::<4>().0.iter().map(|c| 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32).collect();
        if i == FRAMES / 2 {
            picture.save(&format!("{dir}/steady-halfway.png"));
        }
        if let Some(last) = last.replace(grey.clone()).filter(|_| i >= 20) {
            let mut sum = 0.0;
            for y in 2..h - 2 {
                for x in 2..w - 2 {
                    let k = y * w + x;
                    let [mx, my] = motion[k];
                    let (px, py) = (x as f32 + mx, y as f32 + my);
                    if px < 2.0 || py < 2.0 || px > (w - 3) as f32 || py > (h - 3) as f32 {
                        continue;
                    }
                    let (fx, fy) = (px.fract(), py.fract());
                    let at = |i: usize, j: usize| last[(py as usize + j) * w + px as usize + i];
                    let there = (at(0, 0) * (1.0 - fx) + at(1, 0) * fx) * (1.0 - fy) + (at(0, 1) * (1.0 - fx) + at(1, 1) * fx) * fy;
                    let off = (grey[k] - there).abs();
                    sum += off;
                    still += (grey[k] - last[k]).abs() as f64;
                    total[k] += off / FRAMES as f32;
                    worst[k] = worst[k].max(off);
                }
            }
            carried += sum as f64;
            each.push(sum / (w * h) as f32);
        }
    }
    let save = |name: &str, values: &[f32], times: f32| {
        let rgba = values.iter().flat_map(|v| [(v * times).min(255.0) as u8; 3].into_iter().chain([255])).collect();
        Picture { size, rgba }.save(&format!("{dir}/{name}.png"));
    };
    save("steady-mean", &total, 8.0);
    save("steady-worst", &worst, 2.0);
    let mut sorted = each.clone();
    sorted.sort_by(f32::total_cmp);
    println!("left over after following motion: {:.0} % of the plain difference", 100.0 * carried / still);
    println!("each frame, in steps of 255: middle {:.2}, highest {:.2}", sorted[each.len() / 2], sorted[each.len() - 1]);
    let mut order: Vec<usize> = (0..each.len()).collect();
    order.sort_by(|a, b| each[*b].total_cmp(&each[*a]));
    println!("worst frames: {:?}", order.iter().take(8).map(|i| (*i, each[*i])).collect::<Vec<_>>());
}
