//! `guns raid OUT [SIZE] [mac|tv] [FILTER]` — render every key moment of the Turnagain Arm
//! attack helicopter raid, in snow and summer, for visual inspection.

use crate::helo::{folder, load as load_helo, turning};
use crate::jets::{load_aircraft, read};
use crate::land::{assets, load_land};
use crate::offscreen::Stage;
use guns_app::helo::{HeloFlight, Sortie};
use guns_app::helo_play::HeloPlay;
use guns_app::helo_view::{self, HeloChase};
use guns_app::land::Land;
use guns_app::raid::{self, Raid, Stage as RaidStage, arms::Strike, foes::{Kind, PropKind, foe_target_id, knee_target_id}};
use guns_core::frame::Surfaces;
use guns_core::units::deg;
use guns_core::{Device, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::guns_life::Picture as LifePic;
use guns_render::guns_world::maps;
use guns_render::jets::CockpitFiles;
use guns_render::land::Season;
use guns_render::overlay::{HEIGHT, Overlay};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

fn load_gunship(stage: &mut Stage) {
    load_helo(stage, &folder());
    let files = |file: &str| read(&folder(), None, "gunship", file);
    load_aircraft(stage, JetKind::Gunship, "gunship", files, &[(Livery::Army, "gunship_color.webp".into())])
        .expect("gunship aircraft");
    stage
        .load_cockpit_of(
            JetKind::Gunship,
            &CockpitFiles {
                model: &files("gunship_cockpit.glb").unwrap(),
                color: &files("gunship_cockpit_color.webp").unwrap(),
                detail: &files("gunship_cockpit_detail.webp").unwrap(),
            },
        )
        .expect("gunship cockpit");
}

#[allow(clippy::too_many_arguments)]
fn gunship_frame(pos: V3, vel: V3, att: Quat, agl: f64, snow: f32, look: [f32; 2], firing: bool, raid: &Raid) -> Frame {
    let mut rotors = turning(0.35);
    rotors.snow = snow;
    rotors.look = look;
    rotors.flash = if firing { raid.arms.flash.max(0.85) } else { raid.arms.flash };
    let player = JetFrame {
        id: JetId(1),
        kind: JetKind::Gunship,
        livery: Livery::Army,
        pos,
        vel,
        att,
        cas: vel.flat().length().max(1.0),
        power: 0.72,
        agl,
        firing,
        ammo: raid.arms.gun_rounds,
        alive: true,
        surfaces: Surfaces { gear: 1.0, rotors, ..Default::default() },
        ..Default::default()
    };
    Frame { player, rounds: raid.rounds(JetId(1)), ..Default::default() }
}

#[allow(clippy::too_many_arguments)]
fn render_one(
    stage: &mut Stage,
    land: &dyn Land,
    size: (u32, u32),
    raid: &Raid,
    frame: &Frame,
    camera: Camera,
    seat: Seat,
    light: Light,
    weather: Weather,
    path: &str,
) {
    let scene = Scene { camera, seat, light, weather, time: 12.0, exposure: 1.0, frame };
    stage.life().show(&LifePic::default());
    stage.life().show_also(raid.bodies(), raid.puffs(camera.eye, land));
    let mut o = Overlay::new(size);
    let inside = matches!(seat, Seat::Cockpit);
    if inside {
        helo_view::helmet(&mut o, &frame.player, &camera);
    }
    raid::page::draw(&mut o, raid, &frame.player, &camera, Device::Pad, inside);
    stage.picture_under(&scene, &o).save(path);
    println!("{path}");
}

pub fn run(args: &[String]) {
    let dir = args.first().expect("usage: guns raid OUT [SIZE] [mac|tv] [FILTER]");
    let size = crate::size(args.get(1));
    let preset = args.get(2).map(String::as_str).unwrap_or("tv");
    let filter = args.get(3).map(String::as_str);
    let quality = Quality {
        scale: 1.0,
        ..if preset == "mac" { Quality::MAC } else { Quality::TV }
    };
    std::fs::create_dir_all(dir).expect("create raid out dir");

    let mut stage = Stage::open(size, quality);
    load_gunship(&mut stage);
    load_land(&mut stage, &assets(), &maps::ALASKA);
    let ground = stage.land().ground().expect("alaska ground").clone();
    let weather = guns_app::when::weather_over(&maps::ALASKA);
    stage.clouds(&weather);

    let want = |name: &str| filter.is_none_or(|f| f.split(',').any(|p| name.contains(p)));

    for &(season_name, winter, sun_elev, snow_flag) in &[("snow", 1.0f32, 22.0f64, true), ("summer", 0.0f32, 44.0f64, false)] {
        stage.land().season = Season { winter, snow_line: if snow_flag { 280.0 } else { 1_350.0 }, ..Season::of(&maps::ALASKA) };
        let day_light = Light { sun: V3::from_heading(deg(-52.0), deg(sun_elev)) };
        let dusk_light = Light { sun: V3::from_heading(deg(-78.0), deg(4.2)) };

        // 1. Run-in: low over grey Turnagain Arm water with lone drone ahead, snow blowing off rotor.
        let name = format!("01-run-in-{season_name}");
        if want(&name) {
            let sortie = Sortie::gunship(raid::START_AT, raid::START_HEADING_DEG, 18.0);
            let mut flight = HeloFlight::new(sortie, &ground);
            let mut r = Raid::new(1, true, 0, snow_flag, &ground);
            // Bring the lone intro drone into clear dramatic view ~380 m ahead over the grey Arm.
            let ahead = V3::from_heading(deg(raid::START_HEADING_DEG), 0.0);
            if let Some(d) = r.foes.list.first_mut() {
                d.pos = flight.helo.pos + ahead * 240.0 + V3::UP * 6.0;
                d.hover_agl = 24.0;
            }
            for _ in 0..10 { r.step(&mut flight, ahead, &ground); }
            let frame = gunship_frame(flight.helo.pos, ahead * 48.0, flight.helo.att, 18.0, winter * 0.7, [0.0, -0.05], false, &r);
            let mut chase = HeloChase::default();
            for _ in 0..120 { chase.follow(&frame.player, 1.0 / 60.0); }
            let cam = chase.camera(&frame.player, Default::default(), &|p| ground.height(p.x, p.z));
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
        }

        // 2 & 3. Gun at work from behind and from the front gunner seat, firing bright tracers at shore road column (220 m range).
        if want(&format!("02-gun-behind-{season_name}")) || want(&format!("03-gun-seat-{season_name}")) {
            let (hx, hz) = (-4_440.0, -41_480.0);
            let pos = v3(hx, ground.height(hx, hz) + 26.0, hz);
            let col_pos = v3(-4_235.0, ground.height(-4_235.0, -41_340.0), -41_340.0);
            let heading = (col_pos - pos).flat().heading();
            let mut flight = HeloFlight::new(Sortie::gunship((hx, hz), guns_core::units::to_deg(heading), 26.0), &ground);
            flight.helo.pos = pos;
            flight.helo.att = Quat::from_heading_pitch_bank(heading, deg(-4.0), deg(5.0));
            let mut r = Raid::new(2, true, 0b1111, snow_flag, &ground);
            r.stage = RaidStage::Road;
            r.foes.list.clear();
            r.foes.spawn(Kind::Hull, col_pos, vec![[-3_422.0, -40_984.0]], &ground);
            r.foes.spawn(Kind::Walker, col_pos + v3(22.0, 0.0, 14.0), vec![[-3_422.0, -40_984.0]], &ground);
            r.foes.spawn(Kind::Walker, col_pos + v3(-18.0, 0.0, 22.0), vec![[-3_422.0, -40_984.0]], &ground);
            r.foes.spawn_prop(PropKind::Crates, col_pos + v3(10.0, 0.0, 18.0), deg(40.0), &ground);
            r.foes.spawn_drone_trio(col_pos + v3(25.0, 0.0, -10.0), vec![], &ground);
            r.stage_total = r.foes.alive_count();
            r.say("Red machines coming ashore on the road ahead.");
            let sight = (col_pos + V3::UP * 3.0 - pos).unit();
            for _ in 0..105 {
                r.intent.gun_down = true;
                r.step(&mut flight, sight, &ground);
            }
            r.hit_mark = 0.85;
            let frame = gunship_frame(
                flight.helo.pos,
                flight.helo.att.forward() * 34.0,
                flight.helo.att,
                32.0,
                winter * 0.25,
                [r.arms.turret[0] as f32, r.arms.turret[1] as f32],
                true,
                &r,
            );
            let name_behind = format!("02-gun-behind-{season_name}");
            if want(&name_behind) {
                let cam_eye = pos - flight.helo.att.forward() * 20.0 + flight.helo.att.right() * 4.5 + V3::UP * 4.0;
                let cam = Camera { eye: cam_eye, att: Quat::look(col_pos + V3::UP * 4.0 - cam_eye, V3::UP), fov_y: deg(50.0), near: 0.2 };
                render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name_behind}.png"));
            }
            let name_seat = format!("03-gun-seat-{season_name}");
            if want(&name_seat) {
                // Gunner sits in the front seat and sees no helmet in front of the panel.
                let (cam, seat) = helo_view::tandem(&frame.player, Default::default(), true);
                let mut o = Overlay::new(size);
                let ow = o.width;
                helo_view::helmet(&mut o, &frame.player, &cam);
                raid::page::draw_in(&mut o, &r, &frame.player, &cam, [0.0, 0.0, ow, HEIGHT], Device::Pad, true, true, false);
                let scene = Scene { camera: cam, seat, light: day_light, weather, time: 12.0, exposure: 1.0, frame: &frame };
                stage.life().show(&LifePic::default());
                stage.life().show_also(r.bodies(), r.puffs(cam.eye, &ground));
                let path = format!("{dir}/{name_seat}.png");
                stage.picture_under(&scene, &o).save(&path);
                println!("{path}");
            }
        }

        // 4. Rockets leaving in pairs with curling trails in rotor wash, 260 m from shore road column.
        let name = format!("04-rockets-{season_name}");
        if want(&name) {
            let (hx, hz) = (-4_480.0, -41_500.0);
            let pos = v3(hx, ground.height(hx, hz) + 34.0, hz);
            let tgt = v3(-4_235.0, ground.height(-4_235.0, -41_340.0), -41_340.0);
            let heading = (tgt - pos).flat().heading();
            let mut flight = HeloFlight::new(Sortie::gunship((hx, hz), guns_core::units::to_deg(heading), 34.0), &ground);
            flight.helo.pos = pos;
            flight.helo.att = Quat::from_heading_pitch_bank(heading, deg(-6.0), 0.0);
            let mut r = Raid::new(3, true, 0b1111, snow_flag, &ground);
            r.stage = RaidStage::Road;
            r.foes.list.clear();
            r.foes.spawn(Kind::Hull, tgt, vec![], &ground);
            r.foes.spawn(Kind::Walker, tgt + v3(24.0, 0.0, -12.0), vec![], &ground);
            r.foes.spawn_prop(PropKind::Bridge, tgt + v3(36.0, 0.0, 12.0), deg(68.0), &ground);
            r.stage_total = r.foes.alive_count();
            r.radio = None;
            let sight = (tgt - pos).unit();
            for t in 0..54 {
                r.intent.rocket_down = true;
                r.intent.rocket_pressed = t == 0;
                r.step(&mut flight, sight, &ground);
            }
            let frame = gunship_frame(pos, flight.helo.att.forward() * 38.0, flight.helo.att, 34.0, winter * 0.25, [0.0; 2], true, &r);
            let cam_eye = pos - flight.helo.att.forward() * 17.0 - flight.helo.att.right() * 6.5 + V3::UP * 3.5;
            let cam = Camera { eye: cam_eye, att: Quat::look(tgt + V3::UP * 8.0 - cam_eye, V3::UP), fov_y: deg(52.0), near: 0.2 };
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
        }

        // 5. A hit on each of the 5 kinds (clear of supply trucks, crisp action framing).
        if snow_flag || filter.is_some_and(|f| f.contains("summer")) {
            let kinds = [
                ("walker", Kind::Walker),
                ("hull", Kind::Hull),
                ("drone", Kind::Drone),
                ("tower", Kind::Tower),
                ("crane", Kind::Crane),
            ];
            for (label, kind) in kinds {
                let name = format!("05-hit-{label}-{season_name}");
                if !want(&name) { continue; }
                // Open flat tidal shore clear of trees and clear of TRUCK_SPOTS!
                let (fx, fz) = (-13_520.0, -41_050.0);
                let fpos = v3(fx, ground.height(fx, fz), fz);
                let mut r = Raid::new(4, true, 0b1111, snow_flag, &ground);
                r.foes.list.clear();
                r.trucks.clear();
                let id = r.foes.spawn(kind, fpos, vec![], &ground).unwrap();
                r.stage_total = 1;
                r.radio = None;
                let target_at = if kind == Kind::Crane { r.foes.list[0].knee_pos(0) } else { r.foes.list[0].pos + V3::UP * (kind.eye_height() * 0.6) };
                let tid = if kind == Kind::Crane { knee_target_id(id, 0) } else { foe_target_id(id) };
                let mut out = raid::foes::StepOut::default();
                r.foes.apply_strikes(&[Strike { at: target_at, vel: V3::FORWARD * 500.0, rocket: true, target: Some(tid), surface: None }], &mut out);
                let mut flight = HeloFlight::new(Sortie::gunship((fx - 180.0, fz - 120.0), 55.0, 28.0), &ground);
                for _ in 0..14 { r.step(&mut flight, V3::FORWARD, &ground); }
                let frame = gunship_frame(flight.helo.pos, V3::ZERO, flight.helo.att, 28.0, 0.0, [0.0; 2], false, &r);
                let dist = match kind { Kind::Crane => 38.0, Kind::Tower => 26.0, _ => 20.0 };
                let cam_eye = target_at + v3(-dist * 0.78, dist * 0.30, -dist * 0.62);
                let cam = Camera { eye: cam_eye, att: Quat::look(target_at + V3::UP * 1.5 - cam_eye, V3::UP), fov_y: deg(46.0), near: 0.2 };
                render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
            }
        }

        // 6. The gun towers' red targeting light on the open mud flats (220 m range, clear of trees).
        let name = format!("06-towers-red-light-{season_name}");
        if want(&name) {
            let (hx, hz) = (-3_020.0, -41_340.0);
            let pos = v3(hx, ground.height(hx, hz) + 34.0, hz);
            let t1 = v3(-2_810.0, ground.height(-2_810.0, -41_320.0), -41_320.0);
            let t2 = v3(-2_730.0, ground.height(-2_730.0, -41_410.0), -41_410.0);
            let heading = (t1 - pos).flat().heading();
            let mut flight = HeloFlight::new(Sortie::gunship((hx, hz), guns_core::units::to_deg(heading), 34.0), &ground);
            flight.helo.pos = pos;
            flight.helo.att = Quat::from_heading_pitch_bank(heading, deg(-4.0), 0.0);
            let mut r = Raid::new(6, true, 0b1111, snow_flag, &ground);
            r.stage = RaidStage::Flats;
            r.foes.list.clear();
            r.foes.spawn(Kind::Tower, t1, vec![], &ground);
            r.foes.spawn(Kind::Tower, t2, vec![], &ground);
            r.foes.spawn_prop(PropKind::FuelDrums, t1 + v3(11.0, 0.0, 7.0), deg(25.0), &ground);
            r.stage_total = 2;
            r.say("Gun towers on the flats. Use the ridge.");
            // Hold clear sight so both towers' thin red lights lock clearly onto the helicopter!
            for _ in 0..228 {
                flight.helo.pos = pos;
                flight.helo.vel = V3::ZERO;
                r.step(&mut flight, (t1 - pos).unit(), &ground);
            }
            let frame = gunship_frame(pos, V3::ZERO, flight.helo.att, 34.0, 0.0, [0.0; 2], false, &r);
            let cam_eye = pos - flight.helo.att.forward() * 19.0 + flight.helo.att.right() * 6.0 + V3::UP * 3.5;
            let cam = Camera { eye: cam_eye, att: Quat::look(t1 + V3::UP * 9.0 - cam_eye, V3::UP), fov_y: deg(50.0), near: 0.2 };
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
        }

        // 7. Behind the ridge: tucked low behind the snowy coastal shoulder while towers suppress the crest above!
        let name = format!("07-behind-ridge-{season_name}");
        if want(&name) {
            // Tucked behind the snowy coastal slope NW of the flats towers at ~460 m (within SIGHT_RANGE = 650 m).
            let (hx, hz) = (-3_220.0, -40_960.0);
            let g_h = ground.height(hx, hz);
            let pos = v3(hx, g_h + 10.0, hz);
            let tower_at = v3(-2_840.0, ground.height(-2_840.0, -41_300.0), -41_300.0);
            let heading = (tower_at - pos).flat().heading();
            let mut flight = HeloFlight::new(Sortie::gunship((hx, hz), guns_core::units::to_deg(heading), 10.0), &ground);
            flight.helo.pos = pos;
            flight.helo.att = Quat::from_heading_pitch_bank(heading, deg(2.0), deg(-5.0));
            let mut r = Raid::new(7, false, 0b1111, snow_flag, &ground);
            r.stage = RaidStage::Flats;
            r.foes.list.clear();
            r.foes.spawn(Kind::Tower, tower_at, vec![], &ground);
            r.foes.spawn(Kind::Tower, v3(-2_760.0, ground.height(-2_760.0, -41_230.0), -41_230.0), vec![], &ground);
            r.foes.spawn_prop(PropKind::FuelDrums, tower_at + v3(11.0, 0.0, 7.0), deg(25.0), &ground);
            r.stage_total = 2;
            r.say("Gun towers on the flats. Use the ridge.");
            // Pop up briefly so towers lock & open fire, then duck behind the ridge/trees so they blindly suppress!
            let pop_pos = v3(hx, g_h + 75.0, hz);
            for _ in 0..105 {
                flight.helo.pos = pop_pos;
                flight.helo.vel = V3::ZERO;
                r.step(&mut flight, (tower_at - pop_pos).unit(), &ground);
            }
            for _ in 0..65 {
                flight.helo.pos = pos;
                flight.helo.vel = V3::ZERO;
                r.step(&mut flight, (tower_at - pos).unit(), &ground);
            }
            let frame = gunship_frame(pos, V3::ZERO, flight.helo.att, 10.0, winter * 0.85, [0.0; 2], false, &r);
            let cam_eye = pos - flight.helo.att.forward() * 19.0 - flight.helo.att.right() * 7.5 + V3::UP * 4.5;
            let cam = Camera { eye: cam_eye, att: Quat::look(tower_at + V3::UP * 24.0 - cam_eye, V3::UP), fov_y: deg(52.0), near: 0.2 };
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
        }

        // 8. The 32 m walking crane on the dead-flat town highway & railway at Girdwood Junction (zero trees, feet level!).
        let name = format!("08-crane-{season_name}");
        if want(&name) {
            let (cx, cz) = (-1_020.0, -41_140.0);
            let cpos = v3(cx, ground.height(cx, cz), cz);
            let mut r = Raid::new(8, true, 0b1111, snow_flag, &ground);
            r.stage = RaidStage::Town;
            r.foes.list.clear();
            let cid = r.foes.spawn(Kind::Crane, cpos, vec![[-937.0, -41_052.0]], &ground).unwrap();
            if let Some(c) = r.foes.list.iter_mut().find(|f| f.id == cid) {
                c.heading = deg(119.0);
                c.plant_feet(&ground);
            }
            r.foes.spawn(Kind::Walker, cpos + v3(-24.0, 0.0, -18.0), vec![], &ground);
            r.foes.spawn(Kind::Hull, cpos + v3(-44.0, 0.0, -34.0), vec![], &ground);
            r.foes.spawn_drone_trio(cpos + v3(-18.0, 0.0, 22.0), vec![], &ground);
            r.stage_total = r.foes.alive_count();
            r.say("Walking crane at the town. Shoot its four knees.");
            let mut flight = HeloFlight::new(Sortie::gunship((cx - 160.0, cz - 110.0), 60.0, 32.0), &ground);
            for _ in 0..36 { r.step(&mut flight, V3::FORWARD, &ground); }
            let frame = gunship_frame(flight.helo.pos, V3::ZERO, flight.helo.att, 32.0, 0.0, [0.0; 2], false, &r);
            let cam_eye = cpos + v3(-64.0, 19.0, -52.0);
            let cam = Camera { eye: cam_eye, att: Quat::look(cpos + V3::UP * 14.0 - cam_eye, V3::UP), fov_y: deg(48.0), near: 0.2 };
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
        }

        // 9. Two people split screen (snow): pilot with rockets + gunner zoomed optics with gun!
        let name = format!("09-two-people-{season_name}");
        if snow_flag && want(&name) {
            let (hx, hz) = (-4_480.0, -41_500.0);
            let pos = v3(hx, ground.height(hx, hz) + 30.0, hz);
            let tgt = v3(-4_235.0, ground.height(-4_235.0, -41_340.0), -41_340.0);
            let heading = (tgt - pos).flat().heading();
            let mut play = HeloPlay::raid(Sortie::gunship((hx, hz), guns_core::units::to_deg(heading), 30.0), 9, true, 0b1111, true, guns_flight::helo::Help::Easy, &ground);
            play.flight.helo.pos = pos;
            play.flight.helo.att = Quat::from_heading_pitch_bank(heading, deg(-4.0), 0.0);
            play.zoom = true;
            if let Some(r) = &mut play.raid {
                r.foes.list.clear();
                r.foes.spawn(Kind::Hull, tgt, vec![], &ground);
                r.foes.spawn(Kind::Walker, tgt + v3(20.0, 0.0, -14.0), vec![], &ground);
                r.stage_total = 2;
                r.radio = None;
                let sight = (tgt + V3::UP * 2.5 - pos).unit();
                for _ in 0..92 {
                    r.intent.gun_down = true;
                    r.intent.zoom = true;
                    r.step(&mut play.flight, sight, &ground);
                }
            }
            let r = play.raid.as_ref().unwrap();
            let frame = gunship_frame(pos, play.flight.helo.att.forward() * 30.0, play.flight.helo.att, 34.0, 0.0, [0.0; 2], true, r);
            let panes = guns_render::panes::cut(size, 2);
            let views = [0, 1].map(|i| {
                let (camera, seat) = play.tandem_view(&frame.player, i);
                Scene { camera, seat, light: day_light, weather, time: 12.0, exposure: 1.0, frame: &frame }
            });
            stage.split(2);
            let mut o = Overlay::new(size);
            let o_panes = guns_render::panes::cut((o.width as u32, HEIGHT as u32), 2);
            for (i, pane) in o_panes.into_iter().enumerate() {
                let rect = pane.map(|v| v as f32);
                let inside = matches!(views[i].seat, Seat::Cockpit);
                let mark = o.mark();
                helo_view::helmet_in(&mut o, &frame.player, &views[i].camera, rect);
                o.shade_since(mark, [0.02, 0.08, 0.04, 0.72]);
                raid::page::draw_in(&mut o, r, &frame.player, &views[i].camera, rect, Device::Pad, inside, i != play.pilot, true);
            }
            let bodies = r.bodies();
            let puffs0 = r.puffs(views[0].camera.eye, &ground);
            let puffs1 = r.puffs(views[1].camera.eye, &ground);
            let pic = stage.picture_by(
                |renderer, out| {
                    renderer.split(&panes);
                    renderer.draw_panes(&views, out, |ren, idx| {
                        ren.life.show(&LifePic::default());
                        ren.life.show_also(bodies.clone(), if idx == 0 { puffs0.clone() } else { puffs1.clone() });
                    });
                },
                &o,
            );
            stage.split(1);
            let path = format!("{dir}/{name}.png");
            pic.save(&path);
            println!("{path}");
        }

        // 10. Glide down: engines stopped, trailing dark smoke toward open shore ground with rescue truck below.
        let name = format!("10-glide-down-{season_name}");
        if snow_flag && want(&name) {
            let (hx, hz) = (-15_120.0, -39_120.0);
            let pos = v3(hx, ground.height(hx, hz) + 22.0, hz);
            let mut flight = HeloFlight::new(Sortie::gunship((hx, hz), 115.0, 22.0), &ground);
            flight.helo.pos = pos;
            flight.helo.engines = [false, false];
            let mut r = Raid::new(10, false, 0b1111, snow_flag, &ground);
            r.foes.list.clear();
            r.hits_taken = 5;
            r.gliding = true;
            let truck_at = v3(hx + 75.0, ground.height(hx + 75.0, hz - 30.0), hz - 30.0);
            r.rescue_car = Some((truck_at, deg(-65.0)));
            r.say("Both engines stopped. Gliding down to open ground.");
            for _ in 0..80 {
                flight.helo.pos = pos;
                flight.helo.vel = flight.helo.att.forward() * 18.0 - V3::UP * 4.0;
                let fwd = flight.helo.att.forward();
                r.step(&mut flight, fwd, &ground);
            }
            let frame = gunship_frame(pos, flight.helo.vel, Quat::from_heading_pitch_bank(deg(115.0), deg(9.0), deg(-4.0)), 22.0, 0.0, [0.0; 2], false, &r);
            let cam_eye = pos - flight.helo.att.forward() * 20.0 - flight.helo.att.right() * 12.0 + V3::UP * 6.0;
            let cam = Camera { eye: cam_eye, att: Quat::look(pos + flight.helo.att.forward() * 18.0 - V3::UP * 4.0 - cam_eye, V3::UP), fov_y: deg(50.0), near: 0.2 };
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, day_light, weather, &format!("{dir}/{name}.png"));
        }

        // 11. Home at dusk: quiet, radio says thank you, flying home toward Elmendorf apron!
        let name = format!("11-home-dusk-{season_name}");
        if want(&name) {
            let (ax, az) = Sortie::APRON;
            let pos = v3(ax - 220.0, ground.height(ax, az) + 26.0, az - 320.0);
            let heading = (v3(ax, 0.0, az) - pos).flat().heading();
            let att = Quat::from_heading_pitch_bank(heading, deg(3.0), deg(-5.0));
            let mut r = Raid::new(11, true, 0b1111, snow_flag, &ground);
            r.foes.list.clear();
            r.stage = RaidStage::Home;
            r.stage_total = 0;
            r.say("Thank you. Town is clear. Home to the apron.");
            if let Some(line) = &mut r.radio { line.age = 0.8; }
            let frame = gunship_frame(pos, att.forward() * 26.0, att, 26.0, winter * 0.2, [0.0; 2], false, &r);
            let cam_eye = pos - att.forward() * 20.0 + att.right() * 8.0 + V3::UP * 4.0;
            let cam = Camera { eye: cam_eye, att: Quat::look(pos + att.forward() * 24.0 - cam_eye, V3::UP), fov_y: deg(50.0), near: 0.2 };
            render_one(&mut stage, &ground, size, &r, &frame, cam, Seat::Outside, dusk_light, weather, &format!("{dir}/{name}.png"));
        }
    }
}
