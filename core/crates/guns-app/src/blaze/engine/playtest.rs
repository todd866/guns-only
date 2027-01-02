//! Step 8 playtests:
//! 1. Five-year-old player on Pad, Remote and Glass across ten different beginnings
//!    (drives roughly toward the fire, brakes late, holds everything down, aims badly).
//!    Prints every 0.5 s as a short story and asserts 90..=200 s from noticing to out.
//! 2. Somebody who does nothing at all: the shed is lost cleanly and nothing else happens.
//! 3. Somebody who parks in the worst place (right beside the shed on winter runoff):
//!    stands on an ice rink, spins wheels leaving, and breaks free within 10 s.

use super::{Duty, Mode, step};
use crate::blaze::{Blaze, Outcome, Site};
use crate::land::Land;
use crate::wheels::{Wheels, Which};
use guns_core::math::{atan2, sin, sq, wrap_pi};
use guns_core::{DT, Device, DeviceInput, V3, button};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static ALASKA: LazyLock<crate::Terrain> = LazyLock::new(|| {
    let read = |name: &str| {
        std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    };
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    crate::Terrain::new(ground, Some(towns))
        .with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

/// Five-year-old controller: steers roughly toward the smoke, brakes late, holds controls down,
/// sweeps aim sloppily, and hops out with the hose when flames hide on the far side of the shed.
struct KidBot {
    device: Device,
    seed: u32,
    remote_clicked: bool,
    walk_side_time: f64,
    stuck_on_cannon: f64,
    stuck_drive: f64,
    back_left: f64,
    best_hot: f64,
}

impl KidBot {
    fn new(device: Device, seed: u32) -> KidBot {
        KidBot {
            device,
            seed,
            remote_clicked: false,
            walk_side_time: 0.0,
            stuck_on_cannon: 0.0,
            stuck_drive: 0.0,
            back_left: 0.0,
            best_hot: f64::INFINITY,
        }
    }

    fn input(&mut self, w: &Wheels, b: &Blaze, land: &dyn Land, t: f64) -> DeviceInput {
        let mid = b.middle();
        let walking = w.is_walking();
        let mode = w.fire_duty.seats[0].mode;
        let wobble = sin(t * 2.1 + f64::from(self.seed)) * 0.28 + sin(t * 5.3 + f64::from(self.seed) * 0.7) * 0.16;

        let mut inp = DeviceInput { device: self.device as u32, ..Default::default() };

        if !walking && mode != Mode::Cannon {
            // Driving roughly toward the shed, braking late like a 5-year-old.
            self.remote_clicked = false;
            let to = (mid - w.car.pos).flat();
            let dist = to.length();
            // Five-year-old listens to the bell & hits the siren briefly at the station on Pad/Glass before pulling out!
            if self.device != Device::Remote && t < 8.5 && dist > 650.0 {
                if t > 1.0 && t < 1.05 {
                    inp.pressed |= button::X; // turns on siren!
                }
                return inp;
            }
            let speed = w.car.speed();
            let want_hdg = atan2(to.x, to.z);
            let cur_hdg = w.car.att.forward().flat().heading();
            // Sloppy steering with kid wobble
            let err = wrap_pi(want_hdg - cur_hdg) + wobble * 0.22;
            let steer = (err * 1.4).clamp(-1.0, 1.0) as f32;
            inp.left[0] = steer;

            // Brakes late: keeps full throttle until ~46 m (when 21 t takes ~35 m to stop!)
            let brake_dist = 24.0 + speed.max(0.0) * 1.6;
            let should_brake = dist < brake_dist && speed > 0.7;
            let overshot = dist < 15.0 && speed > 0.4;

            // If bumped into a tree/building while trying to drive toward the fire, back up and steer around.
            if dist > 40.0 && speed.abs() < 0.9 && !should_brake {
                self.stuck_drive += DT;
                if self.stuck_drive > 1.2 {
                    self.back_left = 2.0;
                    self.stuck_drive = 0.0;
                }
            } else {
                self.stuck_drive = 0.0;
            }
            if self.back_left > 0.0 {
                self.back_left -= DT;
                inp.left[0] = if self.seed.is_multiple_of(2) { 1.0 } else { -1.0 };
                match self.device {
                    Device::Pad | Device::Touch => inp.triggers[0] = 1.0,
                    Device::Remote => inp.buttons |= button::PLAY_PAUSE,
                    _ => {}
                }
                return inp;
            }

            match self.device {
                Device::Pad | Device::Touch => {
                    if should_brake || overshot {
                        inp.triggers[0] = 1.0;
                        // 5-year-old often holds throttle briefly while braking late
                        if dist > 26.0 && wobble > 0.15 {
                            inp.triggers[1] = 0.5;
                        }
                    } else if dist > 22.0 {
                        inp.triggers[1] = 1.0;
                    }
                }
                Device::Remote => {
                    if should_brake || overshot {
                        inp.buttons |= button::PLAY_PAUSE;
                    } else if speed < 17.5 && ((t * 1.5) as u32).is_multiple_of(2) {
                        inp.pressed |= button::CLICK;
                    }
                }
                _ => {}
            }
            return inp;
        }

        // Track if cannon has stopped reducing total flame+coal energy (e.g. only hidden back-wall flames left).
        let (active_hot, hot_sum) = b.fire.cells().iter().fold((0usize, 0.0f64), |(n, s), c| {
            if c.flame > 0.0 || (c.left > 0.05 && c.coals > 0.32) {
                (n + 1, s + c.flame + c.coals)
            } else {
                (n, s)
            }
        });

        if !walking && mode == Mode::Cannon {
            if active_hot > 0 && hot_sum >= self.best_hot - 0.05 {
                self.stuck_on_cannon += DT;
            } else {
                self.best_hot = hot_sum;
                self.stuck_on_cannon = 0.0;
            }

            // If cannon stops making progress for > 10 s (flames hidden on back side), hop out with the hose!
            let pivot = w.car.floor() + V3::UP * 3.36;
            if self.stuck_on_cannon > 10.0 && active_hot > 0 {
                self.stuck_on_cannon = 0.0;
                match self.device {
                    Device::Pad => inp.pressed |= button::A,
                    Device::Remote => inp.pressed |= button::PLAY_PAUSE,
                    Device::Touch => inp.pressed |= button::A,
                    _ => {}
                }
                return inp;
            }

            // Aim sloppily toward the nearest hot spot, letting Easy 12-deg glide catch it.
            let aim_cmd = self.sloppy_aim(w, b, pivot, t);
            match self.device {
                Device::Pad => {
                    inp.triggers[1] = 1.0; // holds water full on!
                    inp.right = aim_cmd;
                }
                Device::Touch => {
                    inp.triggers[1] = 1.0;
                    inp.left = aim_cmd;
                }
                Device::Remote => {
                    if !self.remote_clicked {
                        inp.pressed |= button::CLICK;
                        self.remote_clicked = true;
                    }
                    inp.buttons |= button::CLICK;
                    inp.left = aim_cmd;
                }
                _ => {}
            }
            return inp;
        }

        // On foot with the handheld hose: walk around toward the side with remaining flames and spray!
        if let Some(p) = w.person() {
            self.walk_side_time += DT;
            // Pick the nearest burning/glowing cell to the firefighter so we finish this side before walking round!
            let target_cell = b
                .fire
                .cells()
                .iter()
                .filter(|c| c.flame > 0.0 || (c.left > 0.05 && c.coals > 0.32))
                .min_by(|a, c2| {
                    let da = (a.at - p.pos).flat().length() - a.flame * 3.0;
                    let db = (c2.at - p.pos).flat().length() - c2.flame * 3.0;
                    da.total_cmp(&db)
                });
            if let Some(cell) = target_cell {
                // Stand ~10 m out in front of the burning face so the hose has a clear line to it.
                let stand_dir = if cell.face.flat().length() > 0.2 {
                    cell.face.flat().unit()
                } else {
                    (cell.at - mid).flat().unit_or(V3::FORWARD)
                };
                let ideal = mid + stand_dir * 12.5;
                let to_ideal = (ideal - p.pos).flat();
                if to_ideal.length() > 3.5 {
                    // Walk cleanly around the shed perimeter at ~12 m radius (inside the parked engine, outside walls).
                    let radial = (p.pos - mid).flat();
                    let r_len = radial.length().max(0.1);
                    let r_hat = radial * (1.0 / r_len);
                    let ideal_hat = (ideal - mid).flat().unit_or(r_hat);
                    let move_dir = if r_hat.dot(ideal_hat) < 0.75 {
                        let cross = r_hat.x * ideal_hat.z - r_hat.z * ideal_hat.x;
                        let tangent = if cross >= 0.0 {
                            guns_core::v3(-r_hat.z, 0.0, r_hat.x)
                        } else {
                            guns_core::v3(r_hat.z, 0.0, -r_hat.x)
                        };
                        let radial_corr = ((12.0 - r_len) * 0.30).clamp(-0.5, 0.5);
                        (tangent + r_hat * radial_corr).unit_or(V3::FORWARD)
                    } else {
                        to_ideal.unit_or(V3::FORWARD)
                    };
                    // Convert world move direction into camera-relative stick input (matching Walk::step)
                    let cam_fwd = w.camera_for(0, land).att.forward().flat().unit_or(V3::FORWARD);
                    let cam_right = guns_core::v3(cam_fwd.z, 0.0, -cam_fwd.x);
                    inp.left = [
                        move_dir.dot(cam_right).clamp(-1.0, 1.0) as f32,
                        move_dir.dot(cam_fwd).clamp(-1.0, 1.0) as f32,
                    ];
                }
                let shoulder = p.pos + V3::UP * 1.28;
                // Spray whenever reasonably in front of this cell (or already on the right side), while walking into position
                let face_ok = cell.face.y > 0.35 || (p.pos - cell.at).flat().unit_or(V3::FORWARD).dot(cell.face.flat()) > 0.15;
                let arrived = to_ideal.length() <= 5.5 || face_ok;
                if arrived {
                    let aim_cmd = self.sloppy_aim_at(w, b, shoulder, cell.at, t);
                    match self.device {
                        Device::Pad => {
                            inp.triggers[1] = 1.0;
                            if to_ideal.length() <= 5.5 {
                                inp.right = aim_cmd;
                            }
                        }
                        Device::Touch => {
                            inp.triggers[1] = 1.0;
                        }
                        Device::Remote => {
                            inp.buttons |= button::CLICK;
                        }
                        _ => {}
                    }
                }
            }
        }
        inp
    }

    fn sloppy_aim(&self, w: &Wheels, b: &Blaze, from: V3, t: f64) -> [f32; 2] {
        let hot = b
            .fire
            .cells()
            .iter()
            .filter(|c| c.flame > 0.0 || (c.left > 0.05 && c.coals > 0.32))
            .min_by(|a, c2| {
                let vis = |c: &&guns_render::guns_life::fire::Cell| {
                    let f = (from - c.at).unit_or(V3::UP).dot(c.face);
                    if f > 0.12 || c.face.y > 0.30 {
                        0.0
                    } else {
                        25.0
                    }
                };
                let sa = (a.at - from).length() + vis(a) - a.flame * 4.0 - a.coals * 2.0;
                let sb = (c2.at - from).length() + vis(c2) - c2.flame * 4.0 - c2.coals * 2.0;
                sa.total_cmp(&sb)
            });
        let Some(target) = hot else {
            return [0.0, 0.0];
        };
        self.sloppy_aim_at(w, b, from, target.at, t)
    }

    fn sloppy_aim_at(&self, w: &Wheels, b: &Blaze, from: V3, target: V3, t: f64) -> [f32; 2] {
        let Some(cur_aim) = w.fire_duty.seats[0].aim_at else {
            return [0.0, 0.0];
        };
        let mid = b.middle();
        // Sloppy 5-year-old aiming: waves stick roughly toward the fire with child wobble,
        // holding water down while letting Easy 12-degree glide settle onto the flames.
        let cur_dir = (cur_aim - from).unit_or((mid - from).unit_or(V3::FORWARD));
        let want_dir = (target - from).unit_or(cur_dir);
        let dyaw = wrap_pi(atan2(want_dir.x, want_dir.z) - atan2(cur_dir.x, cur_dir.z));
        let cur_pitch = atan2(cur_dir.y, (cur_dir.x * cur_dir.x + cur_dir.z * cur_dir.z).sqrt().max(1e-4));
        let want_pitch = atan2(want_dir.y, (want_dir.x * want_dir.x + want_dir.z * want_dir.z).sqrt().max(1e-4));
        let dpitch = want_pitch - cur_pitch;
        // Brief playful drift of a few degrees every ~12 s, but stays pointed at the shed
        let play_wave = sin(t * 0.52 + f64::from(self.seed) * 0.9);
        if play_wave > 0.88 && dyaw.abs() < 0.25 {
            return [(sin(t * 2.1 + f64::from(self.seed)) * 0.28) as f32, (sin(t * 1.5) * 0.18) as f32];
        }
        if dyaw.abs() < 0.14 && dpitch.abs() < 0.10 {
            return [0.0, 0.0];
        }
        let jx = sin(t * 3.7 + f64::from(self.seed)) * 0.28;
        let jy = sin(t * 2.9 + f64::from(self.seed) * 1.3) * 0.20;
        [(dyaw * 2.0 + jx).clamp(-1.0, 1.0) as f32, (dpitch * 2.3 + jy).clamp(-1.0, 1.0) as f32]
    }
}

#[test]
fn five_year_old_puts_out_the_shed_in_90_to_200_seconds_across_ten_beginnings() {
    let land = &*ALASKA;
    // Ten varied beginnings across Pad, Remote and Touch (glass): station departures (all 3 devices)
    // plus seven different directions/distances around town & the south road (~550..850 m away).
    struct Start {
        device: Device,
        seed: u32,
        custom: Option<([f64; 2], f64)>,
        label: &'static str,
    }
    let beginnings = [
        Start { device: Device::Pad, seed: 101, custom: None, label: "station-pad" },
        Start { device: Device::Remote, seed: 102, custom: None, label: "station-remote" },
        Start { device: Device::Touch, seed: 103, custom: None, label: "station-glass" },
        Start { device: Device::Pad, seed: 104, custom: Some(([-36735.0, -26280.0], 0.08)), label: "south-road-pad" },
        Start { device: Device::Remote, seed: 105, custom: Some(([-36040.0, -25560.0], -1.55)), label: "east-approach-remote" },
        Start { device: Device::Touch, seed: 106, custom: Some(([-37320.0, -25580.0], 1.57)), label: "west-approach-glass" },
        Start { device: Device::Pad, seed: 107, custom: Some(([-36410.0, -25080.0], -2.65)), label: "northeast-pad" },
        Start { device: Device::Remote, seed: 108, custom: Some(([-37100.0, -25980.0], 0.72)), label: "southwest-remote" },
        Start { device: Device::Touch, seed: 109, custom: Some(([-36560.0, -24920.0], 2.85)), label: "north-street-glass" },
        Start { device: Device::Pad, seed: 110, custom: Some(([-36760.0, -26180.0], -0.15)), label: "south-far-pad" },
    ];

    let mut summary = Vec::new();
    for (idx, start) in beginnings.iter().enumerate() {
        let (device, seed, custom_start, label) = (&start.device, &start.seed, &start.custom, &start.label);
        let mut w = Wheels::free_drive(land, None);
        if let Some((start_at, start_hdg)) = custom_start {
            w.pick_car(Which::FireEngine, land);
            w.stand(*start_at, *start_hdg, land);
        } else {
            let at = w.fire_station.engine_at;
            w.stand([at[0] + 4.0, at[1]], w.fire_station.engine_heading, land);
            assert!(w.take_fire_engine(0, land, &DeviceInput::default()), "must swap into station fire engine");
        }
        let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, *seed, land, Duty::air_of(&w), Duty::tuning(true))));
        w.fire_duty.called_out = true;
        let mut bot = KidBot::new(*device, *seed);
        let mut outcome = None;
        let mut out_time = 0.0;

        println!("=== Beginning {}/10: {label} ({device:?}, seed={seed}) ===", idx + 1);
        for tick in 0..120 * 240 {
            let t = tick as f64 * DT;
            let Some(b) = blaze.as_ref() else {
                break;
            };
            let inp = bot.input(&w, b, land, t);
            // On Pad/Remote/Touch when kid decides to get out on foot for back wall
            let wants_out = inp.pressed & button::A != 0
                || (*device == Device::Remote && inp.pressed & button::PLAY_PAUSE != 0);
            if wants_out && !w.is_walking() && w.fire_duty.seats[0].mode == Mode::Cannon {
                w.get_out(land);
            } else {
                w.read(&inp, land);
            }
            w.tick(land, None, &[]);
            w.follow(1.0, DT);
            step(&mut w, &mut blaze, land, true);
            if let Some(b) = blaze.as_mut() {
                b.step(land);
                if tick % 60 == 0 && idx == 0 {
                    // Print full 0.5 s story for beginning #1
                    let pos = w.person().map_or(w.car.pos, |p| p.pos);
                    let dist = (pos - b.middle()).flat().length();
                    let mode_s = match w.fire_duty.seats[0].mode {
                        Mode::Off => "drive",
                        Mode::Cannon => "cannon",
                        Mode::Hose => "hose",
                    };
                    println!(
                        "  t={t:5.1}s dist={dist:5.1}m spd={:4.1} mode={mode_s:6} burning={:2} lost={:4.1}% tank={:4.0}L",
                        w.car.speed(),
                        b.fire.burning(),
                        b.fire.lost() * 100.0,
                        w.fire_rig[0].litres,
                    );
                }
                if let Some(out) = b.outcome() {
                    outcome = Some(out);
                    out_time = b.going();
                    break;
                }
            }
        }
        let rem_burn = blaze.as_ref().map_or(0, |b| b.fire.burning());
        let end_dist = blaze.as_ref().map_or(0.0, |b| (w.person().map_or(w.car.pos, |p| p.pos) - b.middle()).flat().length());
        println!(
            "  -> {label}: outcome={outcome:?} at {out_time:.1}s, tank={:.0}L (end_dist={end_dist:.1}m, burning={rem_burn})",
            w.fire_rig[0].litres
        );
        if outcome.is_none()
            && let Some(b) = blaze.as_ref()
        {
            let mid = b.middle();
            let p = w.person().map_or(w.car.pos, |p| p.pos) - mid;
            let a = w.fire_duty.seats[0].aim_at.map(|v| v - mid);
            println!(
                "     LEFT pos=({:.1},{:.1},{:.1}) aim={:?} mode={:?} spray={} cmd_spray={:.2} parcels={} splashes={:?}",
                p.x, p.y, p.z,
                a.map(|v| (v.x, v.y, v.z)),
                w.fire_duty.seats[0].mode,
                w.fire_duty.seats[0].spraying,
                w.fire_duty.seats[0].cmd_spray,
                b.spray.parcels().len(),
                b.spray.splashes().last().map(|s| (s.at - mid, s.solid))
            );
            for c in b.fire.cells().iter().filter(|c| c.flame > 0.0 || (c.left > 0.05 && c.coals > 0.32)).take(4) {
                let d = c.at - mid;
                println!("     CELL off=({:.1},{:.1},{:.1}) face=({:.2},{:.2},{:.2}) flame={:.2} coals={:.2} wet={:.2}", d.x, d.y, d.z, c.face.x, c.face.y, c.face.z, c.flame, c.coals, c.wet);
            }
        }
        summary.push((*label, outcome, out_time));
    }

    for (label, outcome, out_time) in summary {
        assert!(
            matches!(outcome, Some(Outcome::Saved(share)) if share > 0.15),
            "{label} failed to save shed: outcome={outcome:?} at {out_time:.1}s"
        );
        assert!(
            (90.0..=200.0).contains(&out_time),
            "{label} finished at {out_time:.1}s (target 90..=200 s)"
        );
    }
}

#[test]
fn doing_nothing_at_all_loses_the_shed_cleanly_and_nothing_else_happens() {
    let land = &*ALASKA;
    let mut w = Wheels::free_drive(land, None);
    w.pick_car(Which::FireEngine, land);
    let at = w.fire_station.engine_at;
    w.stand(at, w.fire_station.engine_heading, land);
    let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 202, land, Duty::air_of(&w), Duty::tuning(true))));
    let idle = DeviceInput::default();
    let mut lost_at = None;
    for tick in 0..120 * 900 {
        w.read(&idle, land);
        w.tick(land, None, &[]);
        if let Some(b) = blaze.as_mut() {
            b.step(land);
        }
        step(&mut w, &mut blaze, land, true);
        if lost_at.is_none() && blaze.as_ref().and_then(|b| b.outcome()) == Some(Outcome::Lost) {
            lost_at = Some(tick as f64 * DT);
            break;
        }
    }
    println!("doing_nothing: shed lost at {lost_at:?}s (lost={:.1}%)", blaze.as_ref().map_or(0.0, |b| b.fire.lost() * 100.0));
    assert!(lost_at.is_some(), "unattended shed must be lost eventually");
    assert!(w.fire_duty.shed_charred, "lost shed stays charred for the rest of the day");
    assert!(w.fire_duty.end_line().is_none(), "no scolding when shed is lost");
    assert_eq!(w.fire_duty.best_saved, 0, "lost shed does not overwrite best saved");
    // Player's engine at the station is completely untouched and ready to drive.
    assert!((sq(w.car.pos.x - at[0]) + sq(w.car.pos.z - at[1])).sqrt() < 3.0);
}

#[test]
fn parking_in_the_worst_place_builds_rink_and_still_frees_within_ten_seconds() {
    let land = &*ALASKA;
    let mut w = Wheels::free_drive(land, None);
    w.pick_car(Which::FireEngine, land);
    let mut blaze = Some(Box::new(Blaze::begin(Site::Shed, 303, land, Duty::air_of(&w), guns_render::guns_life::fire::Tuning::default())));
    let mid = blaze.as_ref().unwrap().middle();

    // Find the lowest (downhill) ground 7.5 m around the shed — the worst place to park in winter!
    let mut worst = [mid.x + 7.5, mid.z];
    let mut lowest = f64::INFINITY;
    for k in 0..16 {
        let a = f64::from(k) * guns_core::math::TAU / 16.0;
        let (sa, ca) = guns_core::math::sin_cos(a);
        let p = [mid.x + ca * 7.5, mid.z + sa * 7.5];
        let h = land.height(p[0], p[1]);
        if h < lowest {
            lowest = h;
            worst = p;
        }
    }
    let hdg_to_shed = atan2(mid.x - worst[0], mid.z - worst[1]);
    w.stand(worst, hdg_to_shed, land);

    // Spray the fire sloppily from that worst spot (waving stick so runoff pours down the shed walls
    // and into the yard around the wheels over 3 minutes in winter).
    for t in 0..120 * 180 {
        if t % (120 * 25) == 0 {
            w.fire_rig[0].litres = 4_000.0;
        }
        let wave = sin(t as f64 * DT * 1.4) as f32;
        let inp = if t < 120 * 110 {
            DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], right: [wave * 0.6, -0.35], ..Default::default() }
        } else {
            DeviceInput::default()
        };
        w.read(&inp, land);
        w.tick(land, None, &[]);
        step(&mut w, &mut blaze, land, false);
        if let Some(b) = blaze.as_mut() {
            b.step(land);
        }
    }

    let slip = w.fire_duty.ice_at(w.car.pos.x, w.car.pos.z);
    assert!(slip > 0.5, "parking in the worst downhill spot must freeze a rink under the wheels, slip={slip:.3}");

    // Now try to drive away under throttle: wheels spin, yet the engine frees itself within 10 s!
    blaze = None;
    step(&mut w, &mut blaze, land, true);
    let start = w.car.pos;
    let go = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 1.0], ..Default::default() };
    let mut spin = 0.0f64;
    let mut free_at = None;
    for tick in 0..120 * 10 {
        w.read(&go, land);
        w.tick(land, None, &[]);
        step(&mut w, &mut blaze, land, true);
        for wh in &w.car.wheels {
            spin = spin.max(wh.slips);
        }
        if free_at.is_none() && (w.car.pos - start).flat().length() > 5.0 {
            free_at = Some(tick as f64 * DT);
        }
    }
    assert!(spin > 1.0, "wheels must spin on the downhill ice rink, spin={spin:.2}");
    assert!(free_at.is_some_and(|s| s < 10.0), "must break free from worst spot within 10 s, got {free_at:?}");
}
