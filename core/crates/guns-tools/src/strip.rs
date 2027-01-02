//! Headless Free Drive approaches, starts and finishes in both living-room views.
use guns_app::{App, Go, wheels::{Wheels,strip}};
use guns_core::{Device,DeviceInput,DT};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("guns strip OUT");
    std::fs::create_dir_all(dir).expect("picture directory");
    let size = (1280,720);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets,b"over alaska-drive").expect("drive assets");
    for (tier,quality) in [("tv",Quality::TV),("mac",Quality::MAC)] {
        if args.get(1).is_some_and(|s| s != tier) { continue }
        let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1., ..quality });
        let land = stage.load_all(&files).expect("Alaska");
        let mut chase = App::new(Box::new(land.clone()),crate::player::known("begun yes\nover alaska-drive\nview chase\n").as_bytes(),false);
        let mut cab = App::new(Box::new(land.clone()),crate::player::known("begun yes\nover alaska-drive\nabout cockpit\n").as_bytes(),false);
        let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        for app in [&mut chase,&mut cab] {
            app.set_shape(size);
            app.advance(0.,&idle);
            app.fly_to(Go::Drive,&idle);
        }
        for (light,hour) in [("day",14.),("night",0.)] {
            if args.get(2).is_some_and(|s| s != light) { continue }
            for shot in ["road","line","snow","finish","split","driver","close","rally","rally-driver","rally-split","rally-snow"] {
                let mut w = Wheels::free_drive(&land,None);
                let snow = shot.ends_with("snow");
                (w.sky.hour,w.sky.day,w.sky.phase) = (hour,if snow { 20. } else { 263. },0.3);
                let (at,h) = match shot {
                    "road" => {
                        let ([x,z],h) = strip::road_sign();
                        ([x-28.,z+6.],h)
                    }
                    "close" => {
                        let (at,h) = strip::lane(0,1.);
                        (at,h-1.25)
                    }
                    s if s.starts_with("rally") => w.stage_approach("potter-marsh",16.,&land).expect("stage approach"),
                    "snow" => strip::lane(0,-18.),
                    _ => strip::lane(0,-2.),
                };
                w.stand(at,h,&land);
                w.inside = shot.ends_with("driver");
                w.hands.gentle = true;
                if shot.ends_with("split") {
                    w.add_second_player(&land);
                    let other = if shot == "split" { strip::lane(1,-2.).0 }
                        else { w.stage_approach("potter-marsh",24.,&land).unwrap().0 };
                    w.stand_second(other,h,&land);
                }
                for tick in 0..if shot == "finish" { 6000 } else { 180 } {
                    let go = if tick > 340 { 1. } else { 0. };
                    w.read(&DeviceInput { triggers: [0.,go], ..idle },&land);
                    w.tick(&land,None,&[]);
                    w.follow(1.,DT);
                    if w.strip_time(0).is_some() { break }
                }
                if shot == "finish" { assert!(w.strip_time(0).is_some()); }
                let app = if w.inside { &mut cab } else { &mut chase };
                app.drive(w);
                for i in 1..=4 { app.advance(i as f64/60.,&idle); }
                stage.cut(app);
                stage.draw_app(app);
                let path = format!("{dir}/{tier}-{light}-{shot}.png");
                stage.picture_of(app).save(&path);
                let (land_tri,land_calls) = stage.land().geometry();
                let (body_tri,body_calls) = stage.life().body_geometry();
                println!("{path} last pane (triangles, calls) land {land_tri} {land_calls} bodies {body_tri} {body_calls}");
            }
        }
    }
}
