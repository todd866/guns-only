//! Headless Free Drive approaches, starts and finishes in both living-room views.
use guns_app::{App, Go, wheels::{Wheels,Which,karting::Circuit,save::DriveSave}};
use guns_core::{Device,DeviceInput,DT};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("guns karting OUT");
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
        for (light,hour) in [("day",14.),("snow",14.),("night",0.)] {
            if args.get(2).is_some_and(|s| s != light) { continue }
            let c = Circuit::survey();
            for shot in ["road","grid","bend","finish","split"] {
                if args.get(3).is_some_and(|s| s != shot) { continue }
                let d = -3.;
                let (at,h) = c.lane(d,if shot=="split" { -1.7 } else { 0. });
                let (at,h) = if shot=="road" {
                    let (edge,h) = c.lane(-64.,-6.);
                    let (sn,cs) = guns_core::math::sin_cos(h);
                    let entrance = [edge[0]-34.*sn,edge[1]-34.*cs];
                    let aim = c.lane(-46.,0.).0;
                    (entrance,guns_core::math::atan2(aim[0]-entrance[0],aim[1]-entrance[1]))
                } else { (at,h) };
                let save = DriveSave { has_saved:true,which:Which::Kart,at,heading:h,..Default::default() };
                let mut w = Wheels::free_drive(&land,Some(&save));
                (w.sky.hour,w.sky.day,w.sky.phase) = (hour,if light=="snow" { 20. } else { 263. },0.3);
                w.stand(at,h,&land);
                w.inside = shot == "grid";
                w.hands.gentle = true;
                if shot == "split" {
                    w.add_second_player(&land);
                    w.stand_second(c.lane(d,1.7).0,h,&land);
                }
                let mut driver = c.driver(d,0.,if shot=="bend" { 11.7 } else { 12. });
                let racing = matches!(shot,"bend"|"finish");
                for tick in 0..if racing { 36000 } else if shot=="split" { 300 } else { 180 } {
                    let input = if tick<320 { idle } else { driver.input(&w) };
                    w.read(&input,&land);
                    w.tick(&land,None,&[]);
                    w.follow(1.,DT);
                    if shot=="bend" && w.kart_distance().is_some_and(|s| s>=103.) { break }
                    if w.kart_result().is_some() { break }
                }
                if shot=="finish" { assert!(w.kart_result().is_some()); }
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
