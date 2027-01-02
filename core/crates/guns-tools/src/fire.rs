//! `guns fire OUT [WIDTHxHEIGHT] [mac|tv]`: the shed by the road, from the road and from close by, at four moments: just
//! noticed, well alight, under water, and after.
use guns_app::blaze::{Blaze, Site};
use guns_app::wheels::Wheels;
use guns_app::App;
use guns_core::{Device, DeviceInput, V3, v3};
use guns_core::math::atan2;
use guns_render::Quality;
use guns_render::guns_life::fire::{Air, Jet, Stream, Tuning};

pub fn run(args: &[String]) {
    let dir = args.first().expect("guns fire OUT [WIDTHxHEIGHT] [mac|tv]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size = args.get(1).and_then(|s| s.split_once('x')).map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let (name, tier) = if args.get(2).is_some_and(|t| t == "tv") { ("tv", Quality::TV) } else { ("mac", Quality::MAC) };
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
    let land = stage.load_all(&files).expect("the Alaska map");

    let air = Air { wind: v3(2.5, 0.0, 1.0), cold: -6.0, drought: 0.3 };
    let mut blaze = Blaze::begin(Site::Shed, 7, &land, air, Tuning::default());
    let middle = blaze.middle();
    let stand = middle + v3(0.0, 1.5, 0.0) + V3::from_heading(2.6, 0.0) * 16.0;
    let mut told = 0u32;
    for (label, until, hoses, hour) in [("1-noticed", 1.0, false, 13.0), ("2-alight", 75.0, false, 13.0), ("3-water", 110.0, true, 13.0), ("4-night", 120.0, true, 21.5), ("5-after", 420.0, true, 13.0)] {
        while f64::from(told) < until * 120.0 {
            told += 1;
            if hoses {
                let hot = blaze.fire.cells().iter().max_by(|a, b| (a.flame + 0.4 * a.coals).total_cmp(&(b.flame + 0.4 * b.coals))).map(|c| c.at);
                if let Some(aim) = hot.and_then(|to| Jet::aim(stand, to, V3::ZERO, blaze.fire.air.wind, Stream::Hose)) {
                    blaze.spray.pour(&Jet::from_nozzle(stand, aim, V3::ZERO, Stream::Hose), 0);
                }
            }
            blaze.step(&land);
        }
        for (near, turn, far) in [("road", 0.6, 46.0), ("close", 2.3, 21.0)] {
            let from = middle + V3::from_heading(turn, 0.0) * far;
            let cfg = crate::player::known("begun yes\nover alaska-drive\nview chase\n");
            let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
            app.set_shape(size);
            let mut w = Wheels::free_drive(&land, None);
            (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, hour, 0.0);
            w.stand([from.x, from.z], atan2(middle.x - from.x, middle.z - from.z), &land);
            app.drive(w);
            app.blaze = Some(Box::new(blaze.clone()));
            let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
            for f in 0..=24 { app.advance(f as f64 / 60.0, &idle); }
            let path = format!("{dir}/{name}-{label}-{near}.png");
            stage.picture_of(&mut app).save(&path);
            println!("{path} lost {:.0} % power {:.0} kW", 100.0 * blaze.fire.lost(), blaze.fire.power());
        }
    }
}
