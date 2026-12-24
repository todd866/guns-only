//! `guns props OUT WIDTHxHEIGHT [FOLDER] [EAST NORTH]` draws one place on each day of a campaign that is something else there: from
//! the road, and from the air. Without a folder it is the sample's, and without a place it is where most of that is.
//! `guns props cost WIDTHxHEIGHT` draws two hundred of them, and nothing, and says how long each took on this machine.

use crate::inbox::{days, ground};
use crate::offscreen::Stage;
use guns_app::inbox::{Inbox, mail};
use guns_app::props::{Props, read};
use guns_app::{App, Land, Terrain};
use guns_core::{DeviceInput, Quat, V3, v3};
use guns_render::guns_life::Picture;
use guns_render::guns_world::base;
use guns_render::{Camera, Quality, Scene};
use std::path::Path;
use std::time::Instant;

fn begin(size: (u32, u32), quality: Quality) -> (Stage, Terrain, App) {
    let mut stage = Stage::open(size, quality);
    let land = ground(&mut stage);
    let mut app = App::new(Box::new(land.clone()), b"begun yes\nover alaska-knik\nview chase", false);
    app.set_shape(size);
    app.advance(0.0, &DeviceInput::default());
    stage.clouds(&app.scene().weather);
    (stage, land, app)
}

/// From here to there.
fn camera(eye: V3, to: V3) -> Camera {
    Camera { eye, att: Quat::look((to - eye).unit(), V3::UP), fov_y: 0.8, near: 0.3 }
}

pub fn run(args: &[String]) {
    let size = crate::size(args.get(1));
    if args.first().is_some_and(|a| a == "cost") {
        return cost(size);
    }
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let folder = args.get(2).filter(|a| Path::new(a).is_dir());
    let at: Vec<f64> = args.iter().skip(2).filter_map(|a| a.parse().ok()).collect();
    let pack = mail::pack(&days(folder.map(Path::new))).unwrap_or_else(|f| panic!("{f:?}"));
    // Where the first of them is, or as he says.
    let [east, north] = at.first_chunk::<2>().copied().or_else(|| pack.props.first().map(|p| p.at)).expect("something that stands somewhere");
    let (mut stage, land, app) = begin(size, Quality { scale: 1.0, ..Quality::TV });
    let place = v3(east, land.height(east, north), north);
    let from = |right: f64, up: f64, ahead: f64| { let p = place + v3(right, 0.0, ahead); V3 { y: land.height(p.x, p.z) + up, ..p } };
    let mut props = Props::new(pack.props.clone());
    for day in &pack.days {
        let inbox = Inbox::read(format!("inbox {}\n", day.number).as_bytes(), pack.days.clone(), false);
        props.lay_out(&inbox, &land);
        stage.land().leave_out(props.missing());
        for (name, camera) in [("road", camera(from(-58.0, 2.2, -33.5), place + V3::UP * 5.0)), ("air", camera(from(-150.0, 95.0, -120.0), place))] {
            let base = app.scene();
            let mut frame = base.frame.clone();
            frame.others = guns_app::land::parked(land.map(), camera.eye, props.missing()).collect();
            let scene = Scene { camera, frame: &frame, ..base };
            for _ in 0..3 {
                stage.life().show(&Picture::default());
                stage.life().show_also(props.bodies(camera.eye), []);
                stage.draw(&scene);
            }
            let path = format!("{dir}/day-{}-{name}.png", day.number);
            stage.picture(&scene).save(&path);
            println!("{path}");
        }
    }
}

fn cost(size: (u32, u32)) {
    let (mut stage, land, app) = begin(size, Quality::MAC);
    let kinds = ["mast", "cars", "sandbags", "netted-tank", "trailer", "cones", "road-works", "snow-fence"];
    let middle = base::MIDDLE;
    let text: String = (0..200).map(|k| format!("[p{k}]\nkind: {}\nat: {} {}\n", kinds[k % 8], middle[0] + 30.0 * (k % 20) as f64, middle[1] + 30.0 * (k / 20) as f64)).collect();
    let mut props = Props::new(read::props(&text, 0).expect("they read"));
    props.lay_out(&Inbox::default(), &land);
    let to = v3(middle[0] + 300.0, land.height(middle[0], middle[1]), middle[1] + 135.0);
    let scene = Scene { camera: camera(to + v3(-330.0, 110.0, -260.0), to), ..app.scene() };
    println!("on {}, at {}x{}:", stage.device_name(), size.0, size.1);
    let mut round = |with: bool| {
        let mut times: Vec<[f64; 2]> = (0..12).map(|_| {
            let from = Instant::now();
            stage.life().show(&Picture::default());
            if with {
                stage.life().show_also(props.bodies(scene.camera.eye), []);
            }
            stage.start(&scene);
            let handed = from.elapsed().as_secs_f64();
            stage.wait_all();
            [handed * 1e3, from.elapsed().as_secs_f64() * 1e3]
        }).skip(2).collect();
        [0, 1].map(|k| { times.sort_by(|a, b| a[k].total_cmp(&b[k])); times[times.len() / 2][k] })
    };
    // Twice over, one after the other, because a busy machine drifts.
    for _ in 0..2 {
        for (name, with) in [("nothing", false), ("two hundred", true)] {
            let [handed, done] = round(with);
            println!("  {name}: {handed:.2} ms to hand over, {done:.1} ms until it is drawn");
        }
    }
    println!("  {} pieces of them in view", props.bodies(scene.camera.eye).count());
}
