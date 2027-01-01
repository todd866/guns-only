//! `guns stages FOLDER [WIDTHxHEIGHT] [tv|mac|both] [EVERY seconds] [HOUR] [DAY] [drive|stills|map|all]`: the rally stages as a player comes upon them,
//! drawn with no window. A scripted driver sets off from where Free Drive begins, goes through the first arch and turns off
//! halfway, with a picture every so many seconds and a few while the plate fades; then every stage's start from far and from
//! near, its middle and its finish, from a car standing on the road before each. The pictures are the point: what they cost is
//! only a measurement on a machine with a graphics card.

use guns_app::wheels::guest::{Guest, by_road};
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go, Land, Terrain};
use guns_core::math::sq;
use guns_core::{Device, DeviceInput};
use guns_render::Quality;

const FIRST: &str = "potter-marsh";

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let tier = args.get(2).map_or("both", String::as_str);
    let every: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let hour: f64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(14.0);
    let day: f64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(263.0);
    let part = args.get(6).map_or("all", String::as_str);
    for (name, quality) in [("tv", Quality::TV), ("mac", Quality::MAC)] {
        if tier == "both" || tier == name {
            pictures(dir, size, Quality { scale: 1.0, ..quality }, name, every, hour, day, part);
        }
    }
}

fn pad(steer: f32, go: f32) -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, left: [steer, 0.0], triggers: [(-go).max(0.0), go.max(0.0)], ..Default::default() }
}

#[allow(clippy::too_many_arguments)] // it is a command line
fn pictures(dir: &str, size: (u32, u32), quality: Quality, tier: &str, every: f64, hour: f64, day: f64, part: &str) {
    let mut stage = crate::offscreen::Stage::open(size, quality);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let ground: Terrain = stage.load_all(&files).expect("files that load");
    let land: &dyn Land = &ground;
    let mut app = App::new(Box::new(ground.clone()), b"begun yes\nover alaska-drive\nview chase\n", false);
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Drive, &none);
    let snap = |stage: &mut crate::offscreen::Stage, app: &mut App, name: &str| {
        stage.cut(app);
        for _ in 0..2 {
            stage.show_life(app);
            stage.draw_app(app);
        }
        stage.show_life(app);
        let path = format!("{dir}/{tier}-{name}.png");
        stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
        let w = app.driving().expect("driving");
        let on = w.stage(0).map_or_else(|| "no stage".to_string(), |s| format!("{} {:.1} s, {:.0} m along, {:.0} m off{}", s.name, s.seconds, s.along, s.off, if w.stage_leaving(0) { ", fading" } else { "" }));
        println!("{path}: at {:.0} {:.0}, {:.1} m/s, {on}", w.car.pos.x, w.car.pos.z, w.car.speed());
    };

    // The full map is opaque. Draw the same overlay once for each sky and seating arrangement.
    if part == "map" {
        for (season,day) in [("day",180.),("snow",20.)] {
            for pair in [false,true] {
                let mut w = Wheels::free_drive(land,None);
                w.sky.day = day;
                w.device = if size.1 < 500 { Device::Touch } else if pair { Device::Pad } else { Device::Remote };
                if pair { w.add_second_player(land); }
                w.open_map(land);
                app.drive(w);
                let seats = if pair { "split" } else { "solo" };
                let overlay = app.overlay(size);
                stage.picture_by(|_,_| {}, &overlay).save(&format!("{dir}/{tier}-{season}-{seats}.png"));
            }
        }
        return;
    }

    // From where Free Drive begins: down the way out to the trunk road, and along the first stage's line to its middle.
    if matches!(part, "all" | "drive") {
        app.bring_to_life(stage.land());
    let (begin, line) = {
        let w = app.driving().expect("driving");
        ([w.car.pos.x, w.car.pos.z], w.stage_road(FIRST).expect("the first stage is laid").course.line.clone())
    };
    // The first node of the trunk road that the causeway is on.
    let trunk = [-36_708.0, -25_713.0];
    let mut places = by_road(land.built().expect("roads").roads.as_ref(), begin, trunk);
    places.extend(line.points.iter().copied());
    let ([ax, az], _) = line.at(0.5 * line.length());
    let mut guest = Guest::new(Device::Pad, places, 15.0);
    let (mut next, mut turned, mut faded, mut shots) = (0.0_f64, None, 0, 0);
    for frame in 1..60 * 240 {
        let t = frame as f64 / 60.0;
        let here = app.driving().unwrap().car.pos;
        let past = app.driving().unwrap().stage(0).is_some() && apart([here.x, here.z], [ax, az]) < 25.0;
        if past && turned.is_none() {
            turned = Some(frame);
        }
        // Off the stage: to the right under power for a moment, on a little, then to a standstill.
        let input = match turned {
            None => guest.input(app.driving().expect("driving")),
            Some(at) if (frame - at) < 45 => pad(0.5, 0.4),
            Some(at) if (frame - at) < 110 => pad(0.0, 0.3),
            Some(_) => pad(0.0, -1.0),
        };
        app.advance(t, &input);
        if app.driving().unwrap().stage_leaving(0) && faded < 4 {
            faded += 1;
            snap(&mut stage, &mut app, &format!("first-fade-{faded}"));
        }
        let since = turned.map_or(0.0, |at| (frame - at) as f64 / 60.0);
        if t >= next && since < 10.0 {
            next = t + every;
            shots += 1;
            snap(&mut stage, &mut app, &format!("first-{shots:02}"));
        }
        if since >= 10.0 {
            break;
        }
    }
    }
    if !matches!(part, "all" | "stills" | "junctions") {
        return;
    }

    // The shared map opened by MAP on the pause page.
    if part != "junctions" {
        let mut w = Wheels::free_drive(land, None);
        w.open_map(land);
        app.drive(w);
        for i in 1..=6 { app.advance(0.3 + i as f64 / 60.0, &none); }
        snap(&mut stage, &mut app, "map-full");
        // And the round one on the way up to Hatcher Pass.
        if let Some((at, heading)) = app.driving().expect("driving").stage_approach("hatcher-pass", 300.0, land) {
            let mut w = Wheels::free_drive(land, None);
            w.stand(at, heading, land);
            app.drive(w);
            for i in 1..=12 { app.advance(i as f64 / 60.0, &none); }
            snap(&mut stage, &mut app, "map-mini");
        }
    }

    // Every stage: its start from far off and from near, its middle and its finish, each from a car standing on the
    // road before it and looking the way the stage goes.
    for name in guns_app::wheels::stages::NAMES {
        let line = app.driving().expect("driving").stage_road(name).expect("laid").course.line.clone();
        let long = line.length();
        // As far back as the road before the arch allows, and then from near.
        for (what, backs) in [("start-far", &[300.0, 240.0, 180.0, 120.0, 80.0][..]), ("start", &[60.0, 45.0, 30.0][..])] {
            if part == "junctions" { break; }
            let Some((at, heading)) = backs.iter().find_map(|back| app.driving().expect("driving").stage_approach(name, *back, land)) else { continue };
            stand(&mut app, &mut stage, land, size, tier, dir, name, what, at, heading, hour, day, &none);
        }
        // The sign on the main road at the junction before it, from a car that is coming to the junction.
        if let Some((at, way)) = app.driving().expect("driving").stage_junction(name) {
            let (s, c) = guns_core::math::sin_cos(way);
            stand(&mut app, &mut stage, land, size, tier, dir, name, "junction", [at[0] - s * 70.0, at[1] - c * 70.0], way, hour, day, &none);
        }
        for (what, along) in [("middle", 0.5 * long - 90.0), ("finish", long - 150.0)] {
            if part == "junctions" { break; }
            let (at, heading) = line.at(along);
            stand(&mut app, &mut stage, land, size, tier, dir, name, what, at, heading, hour, day, &none);
        }
    }
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

#[allow(clippy::too_many_arguments)]
fn stand(app: &mut App, stage: &mut crate::offscreen::Stage, land: &dyn Land, size: (u32, u32), tier: &str, dir: &str, name: &str, what: &str, at: [f64; 2], heading: f64, hour: f64, day: f64, none: &DeviceInput) {
    let mut w = Wheels::free_drive(land, None);
    while w.which != Which::Rally {
        w.change(land);
    }
    (w.sky.hour, w.sky.day, w.sky.phase) = (hour, day, 0.3);
    w.stand(at, heading, land);
    app.drive(w);
    for i in 1..=12 {
        app.advance(i as f64 / 60.0, none);
    }
    stage.cut(app);
    for _ in 0..2 {
        stage.show_life(app);
        stage.draw_app(app);
    }
    stage.show_life(app);
    let path = format!("{dir}/{tier}-{name}-{what}.png");
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
    let w = app.driving().expect("driving");
    println!("{path}: at {:.0} {:.0}, {:.0} m up", w.car.pos.x, w.car.pos.z, w.car.pos.y);
}

/// The same drive and camera as the player, including the two independent panes.
pub fn rough(args:&[String]) {
    use guns_core::{V3,math::atan2};
    let dir=args.first().expect("guns rough OUT [tv|mac] [summer|snow|night|flurries|all] [scene]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size=(1280,720);
    let assets=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files= guns_app::Assets::read_for(&assets,b"over alaska-drive").expect("the game's files");
    for (name,tier) in [("tv",Quality::TV),("mac",Quality::MAC)] {
        if args.get(1).is_some_and(|s| s!=name) { continue }
        let mut stage=crate::offscreen::Stage::open(size,Quality { scale:1.,..tier });
        let land=stage.load_all(&files).expect("the Alaska map");
        for (season,day,hour,phase) in [
            ("summer",180.,13.,0.), ("snow",60.,13.,0.), ("night",60.,0.,0.), ("flurries",60.,13.,7.35),
        ] {
            if args.get(2).is_none() && matches!(season,"night"|"flurries") { continue }
            if args.get(2).is_some_and(|s| s!="all" && s!=season) { continue }
            for (scene,at,heading,speed) in [
                ("sign",[-43968.,-19368.],core::f64::consts::PI,0.),
                ("rocks",[-44004.,-19391.],atan2(-48.,-11.),0.),
                ("ruts",[-44185.,-19636.],0.,0.),
                ("bridge",[-44180.,-19654.],0.,0.),
                ("ford",[-44185.,-19650.],0.,6.),
                ("top",[-44145.,-19369.],-2.85,0.),
                ("split",[-44185.,-19651.],0.,5.),
            ] {
                if args.get(3).is_some_and(|s| s!=scene) { continue }
                let mut app=App::new(Box::new(land.clone()),b"begun yes\nover alaska-drive\nview chase\n",false);
                app.set_shape(size);
                let mut w=Wheels::free_drive(&land,None);
                (w.sky.hour,w.sky.day,w.sky.phase)=(hour,day,phase);
                w.stand(at,heading,&land);
                if scene=="split" { w.add_second_player(&land); }
                w.car.vel=V3::from_heading(heading,0.)*speed;
                app.drive(w);
                let input=DeviceInput { device:Device::Pad as u32,pads:if scene=="split" { 2 } else { 1 },
                    triggers:[0.,if speed>0. { 0.4 } else { 0. }],..Default::default() };
                let mut pads=[1,2].map(|id| guns_core::Held { id,model:id,input });
                for i in 0..=36 {
                    if scene=="split" {
                        let press=if i==1 { guns_core::button::A } else { 0 };
                        pads[1].input.pressed=press;
                        pads[1].input.buttons=press;
                        app.advance_all(i as f64/60.,&pads);
                    }
                    else { app.advance(i as f64/60.,&input); }
                }
                let path=format!("{dir}/{name}-{season}-{scene}.png");
                stage.picture_of(&mut app).save(&path);
                let (lt,lc) = stage.land().geometry();
                let (bt,bc) = stage.life().body_geometry();
                println!("{path} {:?} last pane (triangles, calls) land {lt} {lc} bodies {bt} {bc}",
                    app.driving().unwrap().car.pos);
            }
        }
    }
}

pub fn plough(args:&[String]) {
    use guns_core::{Quat,V3,v3,units::deg};
    let dir=args.first().expect("guns plough OUT [tv|mac] [day|dusk|night|snow] [scene]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size=(1280,720);
    let assets=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files=guns_app::Assets::read_for(&assets,b"over alaska-drive").expect("the game's files");
    for (name,tier) in [("tv",Quality::TV),("mac",Quality::MAC)] {
        if args.get(1).is_some_and(|s| s!="all" && s!=name) { continue }
        let mut stage=crate::offscreen::Stage::open(size,Quality { scale:1.,..tier });
        let land=stage.load_all(&files).expect("the Alaska map");
        // The driving clock wraps late evening to morning. Start before
        // dawn for darkness, and sample the low winter front at its peak.
        for (light,hour) in [("day",13.),("dusk",18.25),("night",3.),("snow",13.)] {
            if args.get(2).is_none() && matches!(light,"night"|"snow") { continue }
            if args.get(2).is_some_and(|s| s!="all" && !s.split(',').any(|v| v==light)) { continue }
            for (scene,offset) in [
                ("yard",v3(0.,2.8,16.)),("front",v3(4.,2.6,8.)),("side",v3(-9.,2.3,1.)),
                ("back",v3(-5.,3.,-8.)),("seat",V3::ZERO),("behind",v3(4.,4.,-10.)),
                ("oncoming",v3(3.,2.,11.)),("above",v3(0.,29.,-5.)),("split",V3::ZERO),
            ] {
                if args.get(3).is_some_and(|s| !s.split(',').any(|v| v==scene)) { continue }
                let save=if scene=="seat" { "about cockpit" } else { "about chase" };
                let mut app=App::new(Box::new(land.clone()),format!("begun yes\nover alaska-drive\n{save}\n").as_bytes(),false);
                app.set_shape(size);
                let mut w=Wheels::free_drive(&land,None);
                (w.sky.hour,w.sky.day,w.sky.phase)=(hour,60.,if light=="snow" {7.5} else {0.});
                let moving=matches!(scene,"seat"|"behind"|"oncoming"|"above"|"split");
                let heading=if scene=="yard" {0.} else {deg(90.32)};
                if scene!="yard" { w.pick_car(Which::Plough,&land); }
                w.stand(if scene=="yard" {[-36725.,-24664.5]} else {[-36673.,-24664.6]},heading,&land);
                w.cars.left=0.;
                w.inside=scene=="seat";
                if scene=="split" { w.add_second_player(&land); }
                if moving { w.car.vel=V3::from_heading(heading,0.)*(40./3.6); }
                app.drive(w);
                let input=DeviceInput { device:Device::Pad as u32,pads:if scene=="split" {2} else {1},
                    triggers:[0.,if moving {0.4} else {0.}],..Default::default() };
                let mut pads=[1,2].map(|id| guns_core::Held { id,model:id,input });
                for i in 0..=if moving {100} else {36} {
                    if scene=="split" {
                        let press=if i==1 {guns_core::button::A} else {0};
                        pads[1].input.pressed=press;
                        pads[1].input.buttons=press;
                        app.advance_all(i as f64/60.,&pads);
                    } else { app.advance(i as f64/60.,&input); }
                }
                let path=format!("{dir}/{name}-{light}-{scene}.png");
                if offset==V3::ZERO { stage.picture_of(&mut app).save(&path); }
                else {
                    stage.cut(&mut app);
                    stage.show_life(&mut app);
                    let car=&app.driving().unwrap().car;
                    let mut view=app.scene();
                    let focus=if scene=="yard" {v3(-36709.,car.floor().y+1.4,-24653.)}
                        else {car.floor()+car.att.rotate(v3(0.,1.4,0.55))};
                    view.camera.eye=if scene=="yard" {car.floor()+v3(16.,2.8,-4.5)} else {car.floor()+car.att.rotate(offset)};
                    view.camera.att=Quat::look(focus-view.camera.eye,V3::UP);
                    view.camera.fov_y=deg(40.);
                    stage.picture(&view).save(&path);
                }
                println!("{path} land {:?} bodies {:?}",stage.land().geometry(),stage.life().body_geometry());
            }
        }
    }
}

/// Optional filters: quality, season, comma-separated views.
pub fn sledding(args:&[String]) {
    use guns_core::{DT,V3,units::deg};
    let dir=args.first().expect("guns sledding OUT [tv|mac|all] [snow|dusk|night|summer|all] [views]");
    std::fs::create_dir_all(dir).expect("picture directory");
    let size=(1280,720);
    let assets=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files=guns_app::Assets::read_for(&assets,b"over alaska-drive").expect("drive assets");
    let show=|i,name:&str|args.get(i).is_none_or(|s:&String|s=="all" || s.split(',').any(|v|v==name));
    for (tier,quality) in [("tv",Quality::TV),("mac",Quality::MAC)] {
        if !show(1,tier) {continue}
        let mut stage=crate::offscreen::Stage::open(size,Quality{scale:1.,..quality});
        let land=stage.load_all(&files).expect("Alaska");
        for (light,hour) in [("snow",13.),("dusk",18.25),("night",3.),("summer",14.)] {
            if !show(2,light) {continue}
            for (shot,start,yaw) in [
                ("road",[-9489.,51641.],-31.),("turn",[-9530.,51664.],-88.),
                ("bars",[-9530.,51664.],-88.),("jump",[-9810.,51748.],91.),
                ("climb",[-9830.,51740.],-74.),("top",[-10220.,51908.],110.),
                ("split",[-9540.,51664.],-90.),
            ] {
                if !show(3,shot) {continue}
                let mut app=App::new(Box::new(land.clone()),b"begun yes\nover alaska-drive\nabout chase\n",false);
                app.set_shape(size);
                let mut w=Wheels::free_drive(&land,None);
                (w.sky.hour,w.sky.day,w.sky.phase)=(hour,if light=="summer" {185.}else{60.},0.15);
                let heading=deg(yaw);
                if shot!="road" { w.pick_car(Which::Snowmobile,&land); }
                w.stand(start,heading,&land);
                w.cars.left=0.;
                w.inside=shot=="bars";
                if shot=="split" {
                    w.add_second_player(&land);
                    for _ in 0..14 {
                        if w.companion().unwrap().which==Which::Snowmobile {break}
                        w.step_car_at(1,guns_app::wheels::cars::Way::On,&land);
                        w.tick(&land,None,&[]);
                    }
                    w.stand_second([start[0]-4.,start[1]+4.],heading,&land);
                }
                let moving=!matches!(shot,"road"|"top");
                let input=DeviceInput{device:Device::Pad as u32,pads:if shot=="split" {2}else{1},
                    triggers:[0.,if moving {0.72}else{0.}],..Default::default()};
                if moving {w.car.vel=V3::from_heading(heading,0.)*12.;}
                for tick in 0..180 {
                    let steer=if shot=="turn" && tick>68 {0.64}else{0.};
                    w.read(&DeviceInput{left:[steer,0.],..input},&land);
                    if shot=="jump" && tick==118 {w.car.vel.y=8.;}
                    w.tick(&land,None,&[]);
                    w.follow(1.,DT);
                }
                app.drive(w);
                if shot=="split" {
                    let mut pads=[1,2].map(|id| guns_core::Held{id,model:id,input});
                    for i in 0..70 {
                        let press=if i==1 {guns_core::button::A}else{0};
                        pads[1].input.pressed=press;
                        pads[1].input.buttons=press;
                        app.advance_all(i as f64/60.,&pads);
                    }
                }
                let path=format!("{dir}/{tier}-{light}-{shot}.png");
                if shot=="jump" {
                    stage.cut(&mut app);
                    stage.show_life(&mut app);
                    let car=&app.driving().unwrap().car;
                    let mut view=app.scene();
                    view.camera.eye=car.pos+guns_core::v3(-3.,-0.8,-7.);
                    view.camera.att=guns_core::Quat::look(car.pos-view.camera.eye,V3::UP);
                    view.camera.fov_y=deg(42.);
                    stage.picture(&view).save(&path);
                } else {
                    stage.picture_of(&mut app).save(&path);
                }
                println!("{path} land {:?} bodies {:?}",stage.land().geometry(),stage.life().body_geometry());
            }
            if light=="summer" || !show(3,"slab") {continue}
            for second in 0..=11 {
                let mut app=App::new(Box::new(land.clone()),b"begun yes\nover alaska-drive\nabout chase\n",false);
                app.set_shape(size);
                let mut w=Wheels::free_drive(&land,None);
                (w.sky.hour,w.sky.day,w.sky.phase)=(hour,60.,0.15);
                w.pick_car(Which::Snowmobile,&land);
                w.stand([-10220.,51860.],0.,&land);
                w.car.vel=V3::FORWARD*8.;
                w.cars.left=0.;
                for _ in 0..(second*120).max(38) {
                    w.tick(&land,None,&[]);
                    w.follow(1.,DT);
                }
                let front=w.slab_front(&land).expect("cross the crown");
                app.drive(w);
                let path=format!("{dir}/{tier}-{light}-slab-{second:02}.png");
                stage.cut(&mut app);
                stage.show_life(&mut app);
                let mut view=app.scene();
                view.camera.eye=front+if second==0 {guns_core::v3(9.,3.,15.)}else{guns_core::v3(49.,13.,39.)};
                view.camera.att=guns_core::Quat::look(front-view.camera.eye,V3::UP);
                view.camera.fov_y=deg(53.);
                // The front moves beyond the rider's draw distance.
                let eye=view.camera.eye;
                let w=app.driving().unwrap();
                let mut bodies=w.bodies();
                bodies.extend(w.corridor_bodies(eye,&land));
                stage.life().show(&Default::default());
                stage.life().show_also(bodies,w.puffs(eye,&land));
                stage.picture(&view).save(&path);
                println!("{path} land {:?} bodies {:?}",stage.land().geometry(),stage.life().body_geometry());
            }
        }
    }
}
