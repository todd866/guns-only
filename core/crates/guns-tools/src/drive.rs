//! `guns drive FOLDER WIDTHxHEIGHT tug|truck behind|seat EVERY SECONDS SCRIPT [EAST NORTH HEADING]`: drives about at Elmendorf
//! and keeps a picture every so many seconds. SCRIPT is `circles` (full lock and more and more foot), `slide` (fast, then the
//! handbrake), `stand`, `block` (stands in front of whoever comes along the road and prints what he does), or places to go through as `east,north;east,north`, with `@metres a second` at the end.

use crate::offscreen::Stage;
use guns_app::wheels::guest::Guest;
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go};
use guns_core::units::{deg, to_deg};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;

mod apron;
mod balance;
mod indy;
mod pairs;
mod ski_grabs;
mod winter_pages;

pub fn run(args: &[String]) {
    if args.get(2).is_some_and(|w| w == "coast") {
        std::fs::create_dir_all(&args[0]).expect("a folder");
        return crate::land::coast(&args[0], crate::size(args.get(1)), &args[3..]);
    }
    if args.get(2).is_some_and(|w| w == "training") {
        let mut route = args.to_vec();
        route.insert(2, "seward".into());
        return seward(&route);
    }
    if args.get(2).is_some_and(|w| w == "seward") {
        seward(args);
        return;
    }
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let number = |i: usize| args.get(i).and_then(|n| n.parse::<f64>().ok());
    let which = if word(2) == "truck" { Which::Truck } else { Which::Tug };
    let (every, seconds) = (number(4).unwrap_or(2.0), number(5).unwrap_or(20.0));
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground.clone()), b"begun yes\nover alaska-knik", false);
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Drive, &none);
    app.bring_to_life(stage.land());
    if let (Some(east), Some(north), Some(heading)) = (number(7), number(8), number(9)) {
        app.drive(Wheels::at(which, [east, north], deg(heading), &ground));
    } else {
        app.drive(Wheels::new(which, &ground));
    }
    stage.clouds(&app.scene().weather);
    let mut script = word(6).to_string();
    if let Some(to) = script.strip_prefix("to:") {
        // By road.
        let (to, fast) = to.split_once('@').unwrap_or((to, "14"));
        let (e, n) = to.split_once(',').expect("east,north");
        let at = app.driving().expect("driving").car.pos;
        let roads = &guns_app::Land::built(&ground).expect("roads").roads;
        let places = guns_app::wheels::guest::by_road(roads, [at.x, at.z], [e.parse().expect("east"), n.parse().expect("north")]);
        let way = guns_core::math::atan2(places[2][0] - places[0][0], places[2][1] - places[0][1]);
        app.drive(Wheels::at(which, places[0], way, &ground));
        println!("by road: {} places, from {:?}", places.len(), places.first());
        script = places.iter().map(|p| format!("{:.1},{:.1}", p[0], p[1])).collect::<Vec<_>>().join(";") + "@" + fast;
    }
    let mut guest = script.contains(',').then(|| {
        let (places, fast) = script.split_once('@').unwrap_or((&script, "8"));
        let places = places.split(';').filter_map(|p| p.split_once(',')).map(|(e, n)| [e.parse().expect("east"), n.parse().expect("north")]).collect();
        Guest::new(Device::Pad, places, fast.parse().expect("a speed"))
    });
    // Whoever is nearest is met head on where he will be in eleven seconds.
    if script == "block" {
        for i in 1..240 {
            app.advance(i as f64 / 60.0, &none);
        }
        let here = app.driving().expect("driving").car.pos;
        let life = app.life().expect("life");
        let pairs = life.traffic().zip(life.traffic_in(11.0));
        let nearest = pairs.filter(|((s, _, v), (_, _, w))| (*s as u16) < 4 && v.length() > 6.0 && w.length() > 6.0).min_by(|a, b| (a.0.1 - here).length().total_cmp(&(b.0.1 - here).length()));
        let ((shape, at, v), (_, to, w)) = nearest.expect("somebody on the road");
        println!("{shape:?} comes from {:.0} {:.0} at {:.1} m/s", at.x, at.z, v.length());
        app.drive(Wheels::at(which, [to.x, to.z], w.heading() + std::f64::consts::PI, &ground));
    }
    let (mut kept, mut next) = (0, every.min(0.5));
    let mut turn = word(3) != "seat";
    let begins = if script == "block" { 239 } else { 0 };
    for i in 1..(60.0 * seconds) as usize {
        let clock = (i + begins) as f64 / 60.0;
        let time = i as f64 / 60.0;
        let mut input = match &mut guest {
            Some(g) => g.input(app.driving().expect("driving")),
            None => none,
        };
        match script.as_str() {
            "power" => {
                input.triggers[1] = if time < 2.5 { 0.6 } else { 1.0 };
                input.left[0] = if time > 2.5 { 0.8 } else { 0.0 };
            }
            "circles" => (input.left[0], input.triggers[1]) = (1.0, (time / seconds) as f32),
            "slide" => {
                input.triggers[1] = if time < 3.0 { 1.0 } else { 0.35 };
                input.left[0] = if time > 3.2 { 1.0 } else { 0.0 };
                input.buttons = if (3.3..4.4).contains(&time) { button::A } else { 0 };
            }
            _ => {}
        }
        if std::mem::take(&mut turn) {
            input.pressed |= button::R3;
        }
        app.advance(clock, &input);
        stage.cut(&mut app);
        if time >= next {
            next = time + every;
            kept += 1;
            stage.show_life(&mut app);
            stage.draw(&app.scene());
            stage.show_life(&mut app);
            let path = format!("{dir}/drive-{kept:02}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let w = app.driving().expect("driving");
            if script == "block" {
                let near = app.life().expect("life").traffic().filter(|(_, at, _)| (*at - w.car.pos).length() < 90.0).map(|(s, at, v)| format!("{s:?} {:.0} m off at {:.1} m/s", (at - w.car.pos).length(), v.length())).collect::<Vec<_>>();
                println!("  {near:?} hoots: {:?}", w.hooted.map(f64::round));
            }
            let (h, p, b) = w.car.att.heading_pitch_bank();
            println!("{path} {time:.1} s at {:.0} {:.0}, {:.1} m/s, heading {:.0}, nods {:.1}, leans {:.1}, slips {:.1}, hit {:.1}", w.car.pos.x, w.car.pos.z, w.car.speed(), to_deg(h), to_deg(p), to_deg(b), w.car.wheels.iter().map(|w| w.slips).fold(0.0, f64::max), w.knock.0);
        }
    }
}

/// `guns rally FOLDER [WIDTHxHEIGHT] [cockpit]`: drives the Hatcher Pass rally stage with a scripted driver and keeps
/// pictures of the start arch, an early bend callout, a hairpin on the levelled hillside road, and the finish.
/// Append `chase contact` after the size for a low rear-quarter view on the same replay.
pub fn rally(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let quality = if args.iter().skip(3).any(|s| s == "mac") { Quality::MAC } else { Quality::TV };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..quality });
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-rally").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let inside = args.get(2).is_some_and(|s| s == "cockpit");
    let view = if inside { "cockpit" } else { "chase" };
    let save = format!("begun yes\nover alaska-rally\nabout {view}\n");
    let ghost = args.get(3).is_some_and(|s| s == "ghost");
    let save = if ghost {
        let mut run = guns_app::rally::Rally::new(&ground).unwrap();
        let mut driver = guns_app::rally::guest::Guest::new(Device::Pad,guns_app::rally::guest::GOOD);
        for _ in 0..60*240 {
            let input = driver.input(&run);
            run.rest();
            run.read(&input,size.0 as f32,1./60.);
            run.tick(&ground);
            run.tick(&ground);
            if run.finish.is_some() { break; }
        }
        let mut career = guns_app::career::Career::default();
        career.quicker(Go::Rally,run.own.run.clock());
        career.keep_run(Go::Rally,&run.take_best().expect("a clean first run"));
        save + &career.write()
    } else { save };
    let mut app = App::new(Box::new(ground.clone()), save.as_bytes(), false);
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Rally, &none);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    if args.get(3).is_some_and(|s| s == "controls") {
        for i in 1..=60 { app.advance(i as f64/60., &none); }
        stage.show_life(&mut app);
        stage.draw(&app.scene());
        for (name,pressed,time) in [("road",0,1.01),("controls",button::OPTIONS,1.03),("release",0,1.05),("resume",button::OPTIONS,1.07)] {
            app.advance(time,&DeviceInput { pressed, buttons:pressed, ..none });
            let overlay = app.overlay(size);
            assert_eq!(overlay.text_bounds(),[0.;4],"{name}");
            assert_eq!(app.page() == guns_app::Page::Paused, matches!(name,"controls"|"release"));
            stage.picture_under(&app.scene(),&overlay).save(&format!("{dir}/{name}.png"));
        }
        return;
    }
    let mut guest = guns_app::rally::guest::Guest::new(Device::Pad, guns_app::rally::guest::GOOD);
    let mut targets = vec![(1.0, "1-start"), (80.0, "2-gravel"), (810.0, "3-hairpin"), (1510.0, "4-hillside")];
    let tracks = args.get(3).is_some_and(|s| s == "tracks");
    let power_arc = args.get(3).is_some_and(|s| s=="powerslide");
    if power_arc { targets.clear(); }
    let mut peak = 0_f64;
    let mut pull = None;
    if tracks { targets = vec![(810.,"approach"),(818.,"slide"),(840.,"apex")]; }
    let mut saved_finish = false;
    for i in 1..60 * 240 {
        let time = i as f64 / 60.0;
        let mut input = app.rally().map_or(none, |r| guest.input(r));
        if power_arc {
            guns_app::rally::guest::power_entry(&mut input,app.rally().unwrap().own.along,i,&mut pull);
            if pull.is_some_and(|at| i-at>=160) {
                println!("no-lever hairpin peak {peak:.1} degrees");
                return;
            }
        }
        // Give the saved run a short head start.
        if ghost && time < 4.35 { input = none; }
        // Repeat the short pull in the pad hairpin test.
        if tracks && app.rally().is_some_and(|r|r.own.along >= 810.) {
            if i-*pull.get_or_insert(i) < 15 {
                input.buttons |= button::A;
                input.triggers = [0.;2];
                input.left[0] = -0.68;
            } else {
                input.buttons &= !button::A;
            }
        }
        app.advance(time, &input);
        stage.cut(&mut app);
        let Some(r) = app.rally() else { break };
        assert_eq!(r.inside, inside);
        if ghost { assert!(r.ghost().is_some(),"lost the replay at {time}"); }
        let arc_shot = if power_arc && let Some(start)=pull {
            let car=&r.own.wheels.car;
            let angle=to_deg(guns_core::math::wrap_pi(car.att.forward().heading()-car.vel.heading()));
            peak=peak.max(angle.abs());
            let tick=i-start;
            if tick%10==0 { println!("arc {tick} slip {angle:.1} speed {:.1} offset {:.1}",car.speed(),r.own.off); }
            match tick { 0=>Some("entry"),60=>Some("rotate"),90=>Some("hold"),115=>Some("catch"),155=>Some("exit"),_=>None }
        } else { None };
        let keep = if arc_shot.is_some() { arc_shot } else if let Some(idx) = targets.iter().position(|(m, _)| r.own.along >= *m && r.waits <= 0.0 || *m <= 2.0 && time > 1.5) {
            Some(targets.remove(idx).1)
        } else if r.finish.is_some() && !saved_finish {
            saved_finish = true;
            Some("5-finish")
        } else {
            None
        };
        if let Some(name) = keep {
            for _ in 0..2 {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            let path = format!("{dir}/{name}.png");
            if tracks {
                use guns_core::{Quat,v3};
                use guns_render::guns_life::{Picture,Shape};
                let r = app.rally().unwrap();
                let car = &r.own.wheels.car;
                let mut scene = app.scene();
                let offset = v3(2.8,5.8,-9.);
                scene.camera.eye = car.floor()+car.att.rotate(offset);
                let ray = car.att.rotate(v3(0.,0.,-4.)-offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(54.);
                let bodies = r.bodies();
                let count = bodies.iter().filter(|b| b.shape == Shape::Skid).count();
                println!("{name} {count} pieces");
                assert!(count > 0 && count <= 420);
                let mut baseline = Vec::new();
                for show in [false,true] {
                    stage.life().show(&Picture::default());
                    stage.life().show_also(bodies.iter().copied().filter(|b| show || b.shape != Shape::Skid),[]);
                    stage.draw(&scene);
                    let label = if show { "cut" } else { "clean" };
                    let image = stage.picture(&scene);
                    image.save(&format!("{dir}/{name}-{label}.png"));
                    if show {
                        let changed = baseline.iter().zip(&image.rgba).filter(|(a,b)| **a > b.saturating_add(5)).count();
                        println!("{name} {changed} channels darkened");
                        if size == (960,540) { assert!(changed > 1500, "missing track at {name}"); }
                    } else {
                        baseline = image.rgba;
                    }
                }
                // Re-render one real contact strip up close without its
                // tread data, then with it. Keep the underlying road fixed.
                let mark=bodies.iter().rev().find(|m|m.shape==Shape::Skid && m.pose[3]>0.
                    && m.tint[1].abs()>7. && (m.at-car.floor()).length()>4.).expect("rolling tyre on approach");
                scene.camera.eye=mark.at+mark.turn.rotate(v3(0.55,1.25,-0.72));
                scene.camera.att=Quat::look(mark.at-scene.camera.eye,mark.turn.up());
                scene.camera.fov_y=deg(39.);
                for detail in [false,true] {
                    stage.life().show(&Picture::default());
                    stage.life().show_also(bodies.iter().copied().map(|mut m|{
                        if !detail && m.shape==Shape::Skid {m.tint=[0.;3];}
                        m
                    }),[]);
                    stage.draw(&scene);
                    let image=stage.picture(&scene);
                    if detail {
                        let changed=baseline.iter().zip(&image.rgba).filter(|(a,b)|a.abs_diff(**b)>3).count();
                        println!("{name} {changed} channels of tread relief");
                        assert!(changed>100,"missing tread on {name}");
                        image.save(&format!("{dir}/{name}-tread.png"));
                    } else {
                        image.save(&format!("{dir}/{name}-smooth.png"));
                        baseline=image.rgba;
                    }
                }
                if targets.is_empty() { return; }
                continue;
            } else if args.get(3).is_some_and(|s| s == "contact") {
                use guns_core::{Quat,v3};
                let car = &app.rally().unwrap().own.wheels.car;
                let mut scene = app.scene();
                let offset = v3(4.2, 0.82, -4.75);
                scene.camera.eye = car.floor() + car.att.rotate(offset);
                let ray = car.att.rotate(v3(0.,0.51,-0.32)-offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(26.);
                stage.draw(&scene);
                stage.picture(&scene).save(&path);
            } else {
                stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            }
            let r = app.rally().unwrap();
            let w = &r.own.wheels;
            assert_eq!(w.car.gear_index(),Some(w.motor.gear()-1));
            println!("{path} {time:.1} s at {:.0} m, {:.1} m/s, gear {}, {:.0} rpm",
                r.own.along, w.car.speed(), w.motor.gear(), w.motor.revs*60.);
            if saved_finish {
                break;
            }
        }
    }
}

// guns drive DIR SIZE seward launch tv|mac [pictures|reference|overlap]
// Capture the first 16 live frames with and without road preparation.
// Neither capture mode writes timing samples because readback stalls the GPU.
// Time the actual TV trial from the first controller press, before the
// second driver joins. Offscreen work excludes display pacing and drawable wait.
fn launch(args: &[String], size: (u32,u32), dir: &str) {
    use std::time::Instant;
    let tv = match args.get(4).map(String::as_str) {
        Some("tv") => true, Some("mac") => false, _ => panic!("seward launch tv|mac"),
    };
    let quality = if tv { Quality::TV } else { Quality::MAC };
    let mut stage = Stage::open(size,quality);
    let files = guns_app::Assets::read_for(&crate::land::assets(),b"over alaska-drive").expect("game files");
    let ground = stage.load_all(&files).expect("the road");
    let mut app = App::new(Box::new(ground),b"",false);
    app.set_far(tv);
    app.open_base();
    app.set_shape(size);
    app.bring_to_life(stage.land());
    // Screen::load grows the map's field before open_base selects the
    // winter drive. Starting with winter here makes rally lighting depend
    // on when a background cloud job happens to finish.
    stage.clouds(&guns_app::when::weather_over(files.world.map));
    // Extend the same timing run through the non-contact overtake. Keep
    // readback out of the timed frames, as in the ordinary launch trial.
    let mode = args.get(5).map(String::as_str);
    let overlap = mode == Some("overlap");
    let capture = mode.filter(|_| !overlap);
    assert!(matches!(capture,None | Some("pictures" | "reference")) && args.len() <= 6);
    let loading = Instant::now();
    stage.rehearse(&mut app, capture != Some("reference"));
    let load_ms = loading.elapsed().as_secs_f64()*1000.;
    let mut trial = guns_app::rally::guest::Trial::default();
    let frames = if overlap { 325 } else if capture.is_some() { 16 } else { 100 };
    let mut trace = Vec::with_capacity(frames as usize);
    let mut joined = false;
    for tick in 0..frames {
        let start = Instant::now();
        let pads = trial.pads(&mut app);
        app.advance_all(f64::from(tick)/50.,&pads);
        stage.cut(&mut app);
        let panes = app.panes();
        if panes == 2 && !joined {
            if tv { stage.join_at_scale(quality.scale*0.70,panes); }
            joined = true;
        }
        let prepared = Instant::now();
        stage.submit_live(&mut app);
        let sent = Instant::now();
        stage.wait_all();
        let done = Instant::now();
        if capture.is_some() {
            stage.capture_output().save(&format!("{dir}/{tick:03}.png"));
            continue;
        }
        let clouds_ready = stage.clouds_ready(&app.scene().weather);
        trace.push((tick,panes,app.rally().is_some(),clouds_ready,[done-start,prepared-start,sent-prepared,done-sent]));
    }
    assert!(joined && app.panes()==2 && app.rally().is_some_and(|r| r.rival.is_some()));
    println!("loading rehearsal {load_ms:.2} ms");
    if capture.is_some() { return; }
    let mut csv = String::from("tick,panes,rally,frame_ms,update_setup_ms,submission_ms,remaining_wait_ms,clouds_ready\n");
    for (tick,panes,rally,clouds_ready,times) in trace {
        use std::fmt::Write;
        let [frame,update,submit,wait] = times.map(|d| d.as_secs_f64()*1000.);
        writeln!(csv,"{tick},{panes},{rally},{frame:.6},{update:.6},{submit:.6},{wait:.6},{clouds_ready}").unwrap();
    }
    println!("{} {size:?} {quality:?}",stage.device_name());
    std::fs::write(std::path::Path::new(dir).join("launch.csv"),csv).unwrap();
    stage.capture_output().save(&format!("{dir}/rally.png"));
}

// guns drive DIR SIZE seward film|timing|onefps mac|tv|ultra START_SECONDS SECONDS [pass|city|woods|mirrors]
// Reproduce the TV workload at 50 Hz, including the second driver's delayed
// launch. Render consecutive pictures so temporal effects have their history.
fn film(args: &[String], size: (u32,u32), dir: &str) {
    use std::time::Instant;
    let one_fps = args[3] == "onefps";
    let timing = args[3] == "timing";
    let quality = match args.get(4).map(String::as_str) {
        Some("tv") => Quality { scale: 0.40, ..Quality::TV },
        Some("mac") => Quality::MAC,
        Some("ultra") => Quality::ULTRA,
        _ => panic!("choose tv, mac or ultra"),
    };
    let seconds = |i: usize| args[i].parse::<u32>().expect("whole seconds");
    use guns_app::wheels::guest::DriveTrial;
    let route = args.get(7).map(String::as_str);
    let mirrors = route == Some("mirrors");
    let mut drive = match route {
        Some("city") => Some(DriveTrial::city()),
        Some("woods") => Some(DriveTrial::new(false)),
        Some("pass") => Some(DriveTrial::new(true)),
        None | Some("mirrors") => None,
        _ => panic!("choose pass, city, woods or mirrors"),
    };
    assert!((7..=8).contains(&args.len()), "seward film|timing|onefps mac|tv|ultra START_SECONDS SECONDS [pass|city|woods|mirrors]");
    assert!(seconds(5) <= 3600 && (1..=600).contains(&seconds(6)), "choose up to ten minutes in the first hour");
    assert!(drive.is_none() || seconds(5) >= 1, "allow one second for the drive trial to start");
    let start = 50 * seconds(5);
    let count = 50 * seconds(6);
    let mut trace = Vec::with_capacity(if timing { count as usize } else { 0 });
    let mut stage = Stage::open(size, quality);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets,b"over alaska-drive").expect("game files");
    let ground = stage.load_all(&files).expect("the road");
    let mut app = App::new(Box::new(ground),b"",false);
    app.set_far(true);
    app.open_base();
    app.set_shape(size);
    app.bring_to_life(stage.land());
    let mut trial = guns_app::rally::guest::Trial::default();
    println!("{} {size:?} {quality:?}",stage.device_name());
    let mut times = Vec::new();
    for tick in 0..start+count {
        let begin = Instant::now();
        let mut pads = match &mut drive {
            Some(road) => road.pads(&mut app,f64::from(tick)/50.),
            None => trial.pads(&mut app),
        };
        // Follow the other driver in the lead car's mirror while the
        // second pane sees the same pass through the windscreen.
        if mirrors && tick == 10 { pads[0].input.pressed |= button::R3; }
        app.advance_all(f64::from(tick)/50.,&pads);
        if tick < start.saturating_sub(50) { continue; }
        stage.cut(&mut app);
        stage.clouds(&app.scene().weather);
        // Warm-up, footage and timing all use the same incremental hill shadows,
        // trails and lighting as the native display. Only footage reads pixels back.
        let ready = Instant::now();
        stage.submit_live(&mut app);
        if tick < start {
            stage.wait_all();
            continue;
        }
        if drive.is_none() && tick >= 10 { assert_eq!(app.panes(),2); }
        let frame = tick-start;
        if one_fps {
            // Retain all fifty simulation and render steps for exposure, shadows and snow.
            stage.wait_all();
            times.push(begin.elapsed().as_secs_f64()*1000.);
            if frame.is_multiple_of(50) {
                stage.capture_output().save(&format!("{dir}/{:05}.png",frame/50));
            }
        } else if timing {
            let sent = Instant::now();
            stage.wait_all();
            let done = Instant::now();
            trace.push((tick,app.panes(),[done-begin,ready-begin,sent-ready,done-sent]));
        } else {
            stage.capture_output().save(&format!("{dir}/{frame:05}.png"));
        }
        if frame.is_multiple_of(50) {
            if drive.is_some() {
                let w = app.driving().expect("driving");
                if route == Some("pass") { assert!(w.car.pos.y > 500.); }
                if route == Some("city") {
                    let [x,z] = guns_app::wheels::highway::SPINE[0].0;
                    let [e,n] = [w.car.pos.x-x,w.car.pos.z-z];
                    assert!(e*e + n*n < 500.*500., "outside downtown");
                }
                println!("{frame} {} views {:.1} m {:.1} m/s",app.panes(),w.car.pos.y,w.car.speed());
                continue;
            }
            if tick == 0 {
                println!("0 starting with {} view(s)",app.panes());
                continue;
            }
            let r = app.rally().expect("on the stage");
            println!("{frame} {:.1} {:.1}",r.own.along,r.rival.as_ref().unwrap().own.along);
        }
    }
    if one_fps {
        times.sort_by(f64::total_cmp);
        println!("scene {:?}, {} frames including GPU wait, excluding readback and PNG, median {:.2} ms, p95 {:.2} ms",
            stage.scene_size(), times.len(), times[times.len()/2], times[times.len()*95/100]);
    }
    if timing {
        // The frame column indexes the corresponding film PNG. Only the
        // final wait is measured separately, not the GPU's entire workload.
        use std::fmt::Write;
        let mut csv = String::from("frame,tick,panes,frame_ms,update_setup_ms,submission_ms,remaining_wait_ms\n");
        for (frame,(tick,panes,times)) in trace.iter().enumerate() {
            let [total,setup,submit,wait] = times.map(|d| d.as_secs_f64()*1000.);
            writeln!(csv,"{frame},{tick},{panes},{total:.6},{setup:.6},{submit:.6},{wait:.6}").unwrap();
        }
        std::fs::write(format!("{dir}/timing.csv"),csv).unwrap();
        trace.sort_unstable_by_key(|(_,_,times)| times[0]);
        let ms = |i: usize| trace[i].2[0].as_secs_f64()*1000.;
        let n = trace.len();
        let over = trace.iter().filter(|(_,_,t)| t[0] > std::time::Duration::from_millis(20)).count();
        println!("offscreen update + draw ms median {:.2} p95 {:.2} max {:.2} at tick {} over 20 ms {over}/{n}",
            (ms((n-1)/2)+ms(n/2))*0.5,ms((95*n).div_ceil(100)-1),ms(n-1),trace[n-1].0);
    }
}

// Only for the fixed 1280x720 starting grid. Sample the clear strip between
// the countdown and helmet, away from the horizon lights and instruments.
fn check_night_grid(rgba: &[u8]) {
    for seat in 0..2 {
        let centre = 320 + seat * 640;
        let mut lit = 0;
        for y in 325..350 {
            for x in centre-80..centre+80 {
                let i = 4 * (1280 * y + x);
                if rgba[i] >= 40 && rgba[i+1] >= 35 { lit += 1; }
            }
        }
        println!("P{} runway: {lit}/4000 pixels lit",seat+1);
        assert!(lit >= 2000, "dark runway ahead of P{}",seat+1);
    }
}

// At 720p the rear guard moves vertically as the chase camera pulls back.
// Count saturated reds in three separate bands, excluding the orange body.
fn check_kart_lights(rgba: &[u8], braking: Option<usize>) {
    for seat in 0..2 {
        let centre = 320 + 640 * seat;
        let red = |start: usize, end: usize| {
            let mut count = 0;
            for y in 450..580 {
                for x in start..end {
                    let i = 4 * (1280 * y + x);
                    // Bright LEDs lift all three channels through the tone curve.
                    // Measure red dominance so braking cannot hide a lit lens.
                    let red = rgba[i];
                    if red > 128 && red / 2 > rgba[i+1].max(rgba[i+2]) { count += 1; }
                }
            }
            count
        };
        let left = red(centre-100,centre-39);
        let right = red(centre+39,centre+100);
        let stop = red(centre-28,centre+28);
        println!("P{} tail pixels: {left} {stop} {right}", seat+1);
        assert!(left > 30 && right > 30, "missing running lights on P{}",seat+1);
        assert_eq!(stop > 40, braking == Some(seat), "wrong stop lamp on P{}",seat+1);
    }
}

/// `guns drive FOLDER WIDTHxHEIGHT seward`: captures Seward Highway Free Drive pictures (Anchorage departure,
/// Beluga Point coastal mist, Girdwood/Turnagain sunset with expanded map, and 2-player split screen) and prints
/// measured frame and simulation timings on this machine.
fn seward(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    if args.get(3).is_some_and(|s| s=="launch") { return launch(args,size,dir); }
    if matches!(args.get(3).map(String::as_str),Some("film" | "timing" | "onefps")) { return film(args,size,dir); }
    // Compare the same Hatcher Pass run on both vegetation budgets.
    let mac = args.get(3).is_some_and(|a| a == "scrub" || a == "walkers" || a == "wet-gravel" || a == "electric" || a == "pickup-cab" || a == "shopfronts") && args.get(4).is_some_and(|a| a == "mac")
        || args.get(3).is_some_and(|a| a == "tour") && args.get(5).is_none_or(|a| a != "tv");
    let quality = if mac || args.get(3).is_some_and(|s| s == "cabin-mac") { Quality::MAC } else { Quality::TV };
    // Compare the same simulated rally frames at two shares of the TV base
    // resolution. Leave the output texture and native overlay at full size.
    let scale = match (args.get(3).map(String::as_str),args.get(4).map(String::as_str)) {
        (Some("duel"),Some("tv75")) => Quality::TV.scale*0.75,
        (Some("duel"),Some("tv80")) => Quality::TV.scale*0.80,
        _ => 1.,
    };
    // woods pictures [tv|mac] and woods timing tv|mac share the same route.
    // Preserve the original full-resolution reference without a tier.
    let wood_mode = args.get(3).filter(|s| *s=="woods").and_then(|_| args.get(4)).map(String::as_str);
    let timing = wood_mode == Some("timing");
    let woods = timing || wood_mode == Some("pictures");
    let tail_sweep = args.get(3).is_some_and(|s| s=="panels") && args.get(4).is_some_and(|s| s=="tail-sweep");
    // A single television or Mac picture, without the 200-frame timing loop.
    let still = args.get(3).is_some_and(|s| s=="tour") && args.get(5).is_some_and(|s| s.starts_with("still-tv") || s.starts_with("still-mac"));
    let preset = if still { if args[5].starts_with("still-mac") { Some("mac") } else { Some("tv") } }
        else if args.get(3).is_some_and(|a| a == "traffic-showcase") { args.get(5).map(String::as_str).or(Some("mac")) }
        else if args.get(3).is_some_and(|a| a=="tour") && args.get(5).is_some_and(|a| a=="ultra") { Some("ultra") }
        else if woods || tail_sweep { args.get(5).map(String::as_str) }
        else if args.get(3).is_some_and(|s| s=="lamps") { args.iter().skip(4).find(|s| matches!(s.as_str(),"mac"|"tv"|"ultra")).map(String::as_str) }
        else { None };
    let mut stage = Stage::open(size,match preset {
        Some("ultra") => Quality::ULTRA,
        Some("tv") => Quality::TV,
        Some("mac") => Quality::MAC,
        None if !timing => Quality { scale, ..quality },
        _ => panic!("woods pictures [tv|mac] or woods timing tv|mac"),
    });
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let mut other = if args.get(3).is_some_and(|s| s == "tour") && args.len() > 6 {
        assert!(args.len() == 8 && args[6] == "against" && matches!(args[5].as_str(), "mac" | "tv"),
            "tour STOPS mac|tv against same|without=NAME,...|scale=FRACTION|metalfx=FRACTION");
        let mut b = pairs::open(size, Quality { scale, ..quality }, &args[7]);
        b.load_all(&files).expect("files that load");
        if !args[7].contains("PICKUP") {
            b.load_pickup(&assets);
        }
        Some(b)
    } else { None };
    let ground = stage.load_all(&files).expect("files that load");
    stage.load_pickup(&assets);
    let mut app = App::new(Box::new(ground.clone()), crate::player::known("begun yes\nover alaska-drive\nview chase\n").as_bytes(), false);
    app.set_shape(size);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &pad);
    app.fly_to(Go::Drive, &pad);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);

    let snap = |stage: &mut Stage, app: &mut App, name: &str| {
        stage.cut(app);
        for _ in 0..2 {
            stage.draw_app(app);
        }
        let t0 = std::time::Instant::now();
        let img = stage.picture_of(app);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        let path = format!("{dir}/{name}.png");
        img.save(&path);
        println!("{path}: {ms:.1} ms ({}-pane)", app.panes());
        if size == (1920,1080) && name == "confirm" && args.get(3).is_some_and(|a|a=="together")
            && args.get(4).is_some_and(|a|a=="night") && args.iter().any(|a|a=="matching") {
            // Fixed parking spots. Sample inside each airframe, clear of the
            // sky, painted pavement, ladders and bright navigation lamps.
            for (seat,body,x,y) in [(1,"transport",15,327),(1,"fighter",625,389),
                                    (2,"transport",980,328),(2,"fighter",1712,367)] {
                let mut lit=0;
                for row in y..y+12 {
                    for col in x..x+68 {
                        let i:usize=4*(1920*row+col);
                        if img.rgba[i+2]>10 {lit+=1;}
                    }
                }
                println!("P{seat} {body}: {lit}/816 night pixels lit");
                assert!(lit>408,"P{seat} {body} lost its night lighting");
            }
        }
        if size == (1280,720) && args.get(3).is_some_and(|s| s=="mountain")
            && args.get(4).is_some_and(|s| s=="night") && matches!(name,"flyover"|"formation"|"guest-back") {
            for seat in 0..2 {
                if app.driving().unwrap().jet_for(seat).is_none() { continue }
                // Look through the windscreen, clear of the dials and player names.
                let mut lit = 0;
                for y in 140..410 {
                    for x in 640*seat+170..640*seat+470 {
                        let i = 4*(1280*y+x);
                        if img.rgba[i+2] >= 24 && img.rgba[i+1] >= 10 { lit += 1; }
                    }
                }
                println!("{name} P{}: {lit}/81000 cockpit pixels lit",seat+1);
                assert!(lit>24000,"missing night light for P{}",seat+1);
            }
        }
        if size == (1280,720) && args.get(3).is_some_and(|s| s == "stars")
            && args.get(4).is_some_and(|s| s == "night") {
            match name {
                "grid" => check_night_grid(&img.rgba),
                "gate-1" | "gate-2" => check_kart_lights(&img.rgba,None),
                "brake-1" => check_kart_lights(&img.rgba,Some(0)),
                "brake-2" => check_kart_lights(&img.rgba,Some(1)),
                _ => {}
            }
        }
    };

    // guns drive OUT 1280x720 seward ski-stop [night]
    // Both players park. Check the action before, during and after a guest's menu.
    if args.get(3).is_some_and(|arg| arg == "ski-stop") {
        let mut pair = Wheels::free_drive(&ground,None);
        pair.stand([-32_030.,-18_645.], deg(12.), &ground);
        pair.sky.hour = if args.get(4).is_some_and(|arg|arg=="night") { 1. } else { 14. };
        pair.add_second_player(&ground);
        app.drive(pair);
        for n in 1..=44 {
            let pads = [0,1].map(|seat| {
                let press = match (n,seat) {
                    (1,0) => button::L3, (4,1) | (31,1) => button::A,
                    (15,1) => button::DOWN, (23,1) | (39,0) => button::B, _ => 0,
                };
                guns_core::Held { id: seat+1, model: seat+3, input: DeviceInput {
                    pads:2, buttons:press, pressed:press, ..pad
                }}
            });
            app.advance_all(f64::from(n)/50.,&pads);
            let name = match n { 12=>"parked", 20=>"menu", 36=>"invite", 44=>"pass", _=>continue };
            assert_eq!(app.panes(),2);
            let w = app.driving().unwrap();
            assert_eq!(w.invitation(), (n == 36).then_some((1,Go::Alyeska)));
            assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
            snap(&mut stage,&mut app,name);
        }
        return;
    }

    if args.get(3).is_some_and(|arg| arg == "traffic-showcase") {
        use guns_app::{Land, wheels::highway::snap_to_road};
        use guns_core::{Quat, V3, v3};
        use guns_render::jets::{TrafficKind, TrafficPose};
        let mode = args.get(4).map(String::as_str).unwrap_or("winter");
        let summer = mode == "summer";
        let parked_snow = mode == "parked";
        let dusk = mode == "dusk";
        let (road_pt, road_hdg, _) = snap_to_road([-39445.0, -9972.0], deg(90.0), &ground).expect("downtown street");
        let mut w = Wheels::free_drive(&ground, None);
        w.stand([road_pt[0] - 45.0, road_pt[1]], road_hdg, &ground);
        w.sky.hour = if dusk { 19.3 } else { 13.5 };
        if summer { w.sky.day = 180.0; }
        w.sky.phase = 0.15;
        app.drive(w);
        let mut time = 0.0;
        for _ in 0..4 {
            time += 1.0 / 60.0;
            app.advance(time, &pad);
        }
        stage.clouds(&app.scene().weather);
        let floor_y = ground.height(road_pt[0], road_pt[1]) + guns_world::roads::PAVING;
        let car_floor = v3(road_pt[0], floor_y, road_pt[1]);
        let car_att = Quat::from_heading_pitch_bank(road_hdg, 0.0, 0.0);
        let fwd = car_att.forward();
        let right = car_att.right();
        let up = V3::UP;
        stage.jets().set_traffic_override(true);
        let filter = args.get(6).map(String::as_str);
        // Car numbers chosen so some driven showcase vehicles also display a passenger (`car_number % 5 < 2` or bus `% 4 != 0`).
        let colors: [u32; 6] = [4, 6, 7, 5, 0, 1];
        for (idx, kind) in TrafficKind::ALL.into_iter().enumerate() {
            if let Some(only) = filter && !only.split(',').any(|k| k == kind.name()) {
                continue;
            }
            let m = kind.metrics();
            let pose = TrafficPose {
                kind,
                floor: car_floor,
                att: car_att,
                scale: 1.0,
                car_number: colors[idx],
                paint_override: None,
                wheel_spin: 0.4,
                wheel_steer: if parked_snow { 0.0 } else { 0.18 },
                pitch_dip: if dusk { 0.028 } else { 0.0 },
                occupied: !parked_snow,
                parked: parked_snow,
                brake: if dusk { 1.0 } else { 0.0 },
                indicator: if dusk { -1.0 } else { 0.0 },
                dirt: if summer { 0.48 } else { 0.60 },
                frost: if parked_snow { 0.88 } else { 0.0 },
                scraped: if parked_snow { if idx.is_multiple_of(2) { 0.94 } else { 0.0 } } else { 0.0 },
                snow_cap: parked_snow && !summer,
            };
            stage.jets().clear_traffic();
            stage.jets().add_traffic(pose);
            // Camera placed ~4.8 m from car flank/corner (9.2 m for 10.55 m bus so full body fits cleanly).
            let dist = if kind == TrafficKind::Bus { 9.2 } else { 5.0 };
            let z_center = if kind == TrafficKind::Bus { -0.90 } else { 0.0 };
            let target = car_floor + fwd * z_center + up * (m.height * 0.46);
            let views: [(&str, V3); 3] = [
                ("front34", target + fwd * (dist * 0.72) + right * (dist * 0.70) + up * (m.height * 0.28)),
                ("side", target + right * (dist * 1.10) + up * (m.height * 0.18)),
                ("rear34", target - fwd * (dist * 0.76) + right * (dist * 0.66) + up * (m.height * 0.28)),
            ];
            for (tag, eye) in views {
                stage.cut(&mut app);
                let mut scene = app.scene();
                scene.camera.eye = eye;
                scene.camera.att = Quat::look((target - eye).unit(), up);
                scene.camera.fov_y = deg(44.0);
                scene.time = time;
                for _ in 0..2 { stage.draw(&scene); }
                let path = format!("{dir}/{}-{mode}-{tag}.png", kind.name());
                stage.picture(&scene).save(&path);
                println!("{path}: traffic {:?}", stage.jets().traffic_geometry());
            }
        }
        stage.jets().set_traffic_override(false);
        return;
    }

    // The same few stops every time, as the driver sees them, to compare the whole frame before and after a change.
    // `tour` draws them all; `tour town,arm` the ones whose name begins so. With `mac` or `tv` after that it also times
    // each one at that setting, a frame at a time, with the processor's part.
    if args.get(3).is_some_and(|arg| arg == "tour") {
        use guns_app::wheels::highway::{SPINE, milepost, snap_to_road};
        println!("{}",stage.device_name());
        // Its name, where, which way if not along the highway, the hour and the weather.
        type Stop = (&'static str,[f64;2],Option<f64>,f64,f64);
        let stops: [Stop;13] = [
            ("town",SPINE[0].0,None,14.,0.15),
            ("town-dusk",SPINE[0].0,None,19.3,0.15),
            ("suburb",SPINE[2].0,None,11.,0.15),
            ("home",[-36_100.,-22_300.],Some(180.),15.,0.15),
            ("marsh",SPINE[5].0,None,16.5,0.15),
            ("arm",SPINE[8].0,None,13.,0.15),
            ("arm-squall",SPINE[8].0,None,13.,7.35),
            ("woods",SPINE[14].0,None,12.,0.15),
            ("girdwood",[2_054.,-38_735.],Some(20.),14.5,0.15),
            ("hill",[-32_095.,-18_728.],Some(27.),14.,0.15),
            ("hill-parked",[-32_030.,-18_661.],Some(12.),14.,0.15),
            ("resort",[2_053.,-39_065.],Some(180.),13.,0.15),
            ("resort-parked",[2_054.,-39_128.],Some(178.),13.,0.15),
        ];
        let mut time = 0.;
        // Same front, same hour. Keep the extra captures opt-in.
        let mut tour = stops.to_vec();
        // The streets of the city, on request: `tour city` for all of them, `tour city-down` for the middle of it.
        if args.get(4).is_some_and(|names| names.split(',').any(|n| n.starts_with("city"))) {
            for (name,at,toward,hour) in [("city-downtown",[-39_445.,-9_970.],90.,14.),("city-downtown-west",[-38_900.,-10_050.],270.,11.),
                ("city-downtown-dusk",[-39_445.,-9_970.],270.,18.9),("city-fairview",[-37_045.,-11_212.],0.,14.),
                ("city-government-hill",[-37_910.,-8_822.],90.,14.),("city-mountain-view",[-35_810.,-9_390.],90.,11.),("city-midtown",[-38_900.,-12_900.],0.,14.)] {
                tour.push((name,at,Some(toward),hour,0.15));
            }
        }
        for name in ["pavement", "driver-seat", "street-minute"] {
            if args.get(4).is_some_and(|names| names.split(',').any(|n| n == name)) {
                let heading = if name=="street-minute" { 270. } else { 90. };
                tour.push((name,[-39_445.,-9_970.],Some(heading),14.,0.15));
            }
        }
        // Off the road and round in the snow, for the ruts behind the wheels.
        for (name,hour) in [("ruts",14.),("ruts-late",16.)] {
            if args.get(4).is_some_and(|names| names.split(',').any(|n| n == name)) {
                tour.push((name,[-32_070.,-18_640.],Some(12.),hour,0.15));
            }
        }
        // Waiting at the line of the drag strip, by day and under its lights.
        if args.get(4).is_some_and(|names| names.split(',').any(|n| n.starts_with("strip"))) {
            let (at,heading) = guns_app::wheels::strip::lane(0,-2.);
            tour.push(("strip-parked",at,Some(heading.to_degrees()),14.,0.15));
            tour.push(("strip-night-parked",at,Some(heading.to_degrees()),0.,0.15));
        }
        // On the grid of the drone race with everybody there, and the same by lamplight.
        if args.get(4).is_some_and(|names| names.split(',').any(|n| n.starts_with("derby"))) {
            use guns_app::wheels::derby::course::{Course, SITE};
            let (at,heading) = Course::lay(SITE,&ground).lane(-2.,0.);
            tour.push(("derby-parked",at,Some(heading.to_degrees()),14.,0.15));
            tour.push(("derby-night-parked",at,Some(heading.to_degrees()),0.,0.15));
        }
        if args.get(4).is_some_and(|names| names.split(',').any(|n| n.starts_with("thaw"))) {
            let plan = guns_app::course::find("hatcher-pass").unwrap();
            let line = guns_app::course::Course::lay(&plan,&ground).unwrap().line;
            let (summit,heading) = line.at(line.length()*0.85);
            tour.push(("thaw-town",SPINE[0].0,None,14.,3.35));
            tour.push(("thaw-pass",summit,Some(heading.to_degrees()),14.,3.35));
            if args[4].split(',').any(|n| n=="thaw-slide") {
                tour.push(("thaw-slide",summit,Some(heading.to_degrees()),14.,3.35));
            }
            tour.push(("thaw-clear",SPINE[0].0,None,14.,21.));
        }
        // Any place at all: `at=EAST_NORTH_HEADING`, on the nearest road, or just there with `-parked` after it.
        for name in args.get(4).iter().flat_map(|names| names.split(',')).filter(|n| n.starts_with("at=")) {
            let n: Vec<f64> = name[3..].trim_end_matches("-parked").split('_').map(|n| n.parse().expect("at=EAST_NORTH_HEADING")).collect();
            tour.push((Box::leak(name.to_owned().into_boxed_str()),[n[0],n[1]],Some(n[2]),14.,0.15));
        }
        // Parked variants of named tour stops (e.g. `town-parked`, `home-parked`, `city-government-hill-parked`).
        for wanted in args.get(4).iter().flat_map(|names| names.split(',')).filter(|n| n.ends_with("-parked") && !n.starts_with("at=")) {
            if !tour.iter().any(|s| s.0 == wanted)
                && let Some(base) = wanted.strip_suffix("-parked")
                && let Some(&(_, at, heading, hour, phase)) = tour.iter().find(|s| s.0 == base)
            {
                let toward = heading.map_or_else(|| milepost(at).heading, deg);
                let (snapped, hdg, _) = snap_to_road(at, toward, &ground).unwrap_or((at, toward, 0.));
                tour.push((Box::leak(wanted.to_owned().into_boxed_str()), snapped, Some(hdg.to_degrees()), hour, phase));
            }
        }
        if still && args[4].split(',').any(|s| s=="ski") {
            tour.extend([
                ("ski-lodge-parked",[2054.,-39128.],Some(180.),13.,0.15),
                ("ski-chair-parked",[2054.,-39128.],Some(180.),13.,0.15),
                ("ski-deck-parked",[2054.,-39128.],Some(180.),13.,0.15),
                ("ski-pair-parked",[-32030.,-18661.],Some(12.),14.,0.15),
                ("ski-snow-parked",[2054.,-39128.],Some(180.),13.,7.45),
                ("ski-summer-parked",[2054.,-39128.],Some(180.),13.,0.15),
            ]);
        }
        for (name,p,heading,hour,phase) in tour {
            if args.get(4).is_some_and(|only| !only.split(',').any(|o| name.starts_with(o))) { continue; }
            let toward = heading.map_or_else(|| milepost(p).heading, deg);
            // Parked is where it says, not on the nearest road.
            let parked = name.ends_with("-parked");
            let ruts = name.starts_with("ruts");
            let (at,heading,_) = if parked || ruts { (p,toward,0.) } else { snap_to_road(p,toward,&ground).expect("a road at every stop") };
            let mut w = Wheels::free_drive(&ground,None);
            if name=="thaw-slide" { w.change(&ground); w.change(&ground); }
            w.stand(at,heading,&ground);
            w.sky.hour = if still && args[5].ends_with("-dusk") { 19.3 } else if still && args[5].ends_with("-night") { 0.0 } else { hour };
            if name=="ski-summer-parked" || (still && args[5].ends_with("-summer")) { w.sky.day=180.; }
            if name=="ski-pair-parked" || still && args[5]=="still-tv-pair" { w.add_second_player(&ground); }
            w.sky.phase = phase;
            app.drive(w);
            stage.cut_pair(&mut app, other.as_mut());
            let slide = name=="thaw-slide";
            for i in 0..if slide { 185 } else if ruts { 250 } else { 90 } {
                time += 1./50.;
                let steer = if slide && i>=154 { 0.85 } else if ruts && i>=90 { 0.6 } else { 0. };
                let view = if name=="driver-seat" && i==12 { button::R3 } else { 0 };
                app.advance(time,&DeviceInput { left:[steer,0.], buttons:view, pressed:view,
                    triggers: [0.,if parked {0.} else if slide {1.} else {0.55}], ..pad });
            }
            if name=="driver-seat" { assert!(app.driving().unwrap().inside); }
            stage.clouds(&app.scene().weather);
            if let Some(b) = other.as_mut() {
                b.clouds(&app.scene().weather);
                stage.cut_pair(&mut app, Some(b));
                let drive = |app: &mut App| {
                    time += 1./60.;
                    app.advance(time,&DeviceInput { triggers: [0.,if parked {0.} else {0.55}], ..pad });
                };
                pairs::compare(&mut stage, b, &mut app, drive, &format!("{dir}/{name}"), &args[5], &args[7]);
                continue;
            }
            if name == "street-minute" {
                use guns_render::guns_life::{Body, Sight};
                let mut last: Option<(Sight,Vec<Body>)> = None;
                let start = app.driving().unwrap().car.pos;
                let mut seen = 0;
                let mut rolling = 0;
                let mut changes = 0;
                for frame in 0..3600 {
                    time += 1./60.;
                    let car = &app.driving().unwrap().car;
                    let speed = car.speed();
                    rolling += usize::from(speed>2.);
                    let gas = ((8.5-speed)*0.25).clamp(0.,0.45) as f32;
                    // Aim down this straight street with ordinary stick input. The
                    // camber and bumps otherwise take the truck into a car park.
                    let ahead = guns_core::V3::from_heading(heading,0.);
                    let side = guns_core::V3::UP.cross(ahead);
                    let error = (start-car.pos).dot(side)*0.07 - car.att.forward().dot(side);
                    let steer = if error.abs()<0.015 {0.} else {error.signum()*0.13+error*1.35};
                    app.advance(time,&DeviceInput { left:[steer.clamp(-0.45,0.45) as f32,0.],
                        triggers: [0.,gas], ..pad });
                    stage.show_life(&mut app);
                    let camera = app.scene().camera;
                    let sight = Sight::new(camera.eye,camera.att,camera.fov_y,size.0 as f64/size.1 as f64);
                    let people: Vec<_> = app.life().unwrap().last_picture().bodies.iter()
                        .filter(|b| b.shape==guns_render::guns_life::Shape::Person && b.pose[1]<=-4.).copied().collect();
                    if let Some((old,previous)) = last {
                        let mut check = |from: &[Body], to: &[Body], other: Sight| {
                            for b in from {
                                if (b.at-camera.eye).length()<60. && other.holds(b.at+guns_core::V3::UP,0.)
                                    && !to.iter().any(|q| b.tint==q.tint && (q.at-b.at).length()<0.8) {
                                    let car = &app.driving().unwrap().car;
                                    let nearest = to.iter().filter(|q| q.tint==b.tint)
                                        .min_by(|p,q| (p.at-b.at).length_sq().total_cmp(&(q.at-b.at).length_sq()));
                                    println!("frame {frame} at {:?}, nearest {:?}, car {:?} velocity {:?}",
                                        b.at, nearest.map(|q|q.at), car.pos, car.vel);
                                    changes += 1;
                                }
                            }
                        };
                        check(&previous,&people,sight);
                        check(&people,&previous,old);
                    }
                    seen += people.len();
                    last = Some((sight,people));
                }
                println!("3600 pictures, {seen} pedestrian instances, {:.0} m from start",
                    (app.driving().unwrap().car.pos-start).length());
                println!("{rolling} frames moving, {changes} street changes");
                assert_eq!(changes,0);
                assert!(seen>0 && rolling>3300, "moving for {rolling} frames");
            }
            if name=="pavement" {
                use guns_core::{Quat,V3};
                stage.show_life(&mut app);
                let b = app.life().unwrap().last_picture().bodies.iter()
                    .find(|b| b.shape == guns_render::guns_life::Shape::Person && b.pose[1]<=-4. && b.vel.length()>1.)
                    .expect("walker in view");
                let mut scene = app.scene();
                let toward = (scene.camera.eye-b.at).flat().unit();
                let side = V3::UP.cross(b.vel.unit());
                let off = (b.vel.unit()+side*side.dot(toward).signum()).unit();
                scene.camera.eye = b.at+off*4.+V3::UP*1.25;
                scene.camera.att = Quat::look(b.at+V3::UP*0.92-scene.camera.eye,V3::UP);
                scene.camera.fov_y = deg(40.);
                for _ in 0..4 { stage.draw(&scene); }
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                continue;
            }
            if matches!(name,"ski-lodge-parked"|"ski-chair-parked"|"ski-deck-parked") {
                use guns_core::{Quat,V3};
                use guns_app::Land;
                let base = guns_render::models::skibase::BASES[1];
                let f = base.frame(|x,z| ground.height(x,z));
                let (eye,target) = match name {
                    "ski-lodge-parked" => (f.p(-16.,0.,21.),f.p(0.,3.,7.)),
                    "ski-chair-parked" => {
                        let [x,z] = base.station;
                        let p = guns_core::v3(x,ground.height(x,z),z);
                        (p-base.axis()*9.,p+V3::UP*3.)
                    }
                    _ => (f.p(-4.,1.68,8.),f.p(13.,2.,11.)),
                };
                stage.show_life(&mut app);
                let mut scene = app.scene();
                scene.camera.eye = if name=="ski-deck-parked" { eye } else {
                    guns_core::v3(eye.x,ground.height(eye.x,eye.z)+1.68,eye.z)
                };
                scene.camera.att = Quat::look(target-scene.camera.eye,V3::UP);
                scene.camera.fov_y = deg(62.);
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                continue;
            }
            snap(&mut stage,&mut app,name);
            if ruts {
                use guns_core::{Quat,V3};
                use guns_render::guns_life::Shape;
                let marks: Vec<_> = app.driving().unwrap().bodies().into_iter().filter(|b| b.shape==Shape::Skid).collect();
                let car = app.driving().unwrap().car.pos;
                println!("{name}: {} pieces of rut, the truck at {car:?}",marks.len());
                let mark = marks.iter().filter(|m| (m.at-car).length()>9.).min_by(|a,b| (a.at-car).length().total_cmp(&(b.at-car).length())).expect("a rut behind the truck");
                let mut scene = app.scene();
                for (part,off,wide) in [("close",V3::from_heading(0.7,0.)*2.2+V3::UP*1.6,50.),("above",V3::from_heading(3.2,0.)*9.+V3::UP*7.,60.)] {
                    scene.camera.eye = mark.at+off;
                    scene.camera.att = Quat::look(mark.at-scene.camera.eye,V3::UP);
                    scene.camera.fov_y = deg(wide);
                    for _ in 0..4 { stage.draw(&scene); }
                    stage.picture(&scene).save(&format!("{dir}/{name}-{part}.png"));
                }
            }
            let count = app.life().unwrap().last_picture().bodies.iter()
                .filter(|b| b.shape == guns_render::guns_life::Shape::Person && b.pose[1]<=-4.).count();
            println!("{name}: {count} pedestrians");
            if still {
                let lb = stage.life().body_geometry();
                let tc = stage.jets().traffic_geometry();
                println!("{name} bodies {:?} (life {:?}, traffic {:?})", (lb.0 + tc.0, lb.1 + tc.1), lb, tc);
                println!("{name} (triangles, calls) {:?}, paving and buildings {:?}, vegetation {:?}",
                    stage.land().geometry(),stage.land().built_triangles(),stage.land().vegetation_stats());
            }
            if !still && args.len() > 5 && preset != Some("ultra") {
                let mut ms: Vec<f64> = (0..200).map(|_| {
                    let start = std::time::Instant::now();
                    stage.draw_app(&mut app);
                    stage.wait_all();
                    start.elapsed().as_secs_f64()*1e3
                }).skip(40).collect();
                ms.sort_by(f64::total_cmp);
                println!("{name} {}: a frame takes {:.2} ms in the middle, {:.2} at the quickest tenth",args[5],ms[80],ms[16]);
            }
        }
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "shopfronts") {
        use guns_app::{Land, wheels::highway::snap_to_road};
        use guns_core::{Quat, V3, v3};
        let mode = args.get(5).map(String::as_str).unwrap_or("views");
        let mut time = 0.0;
        let want_views = mode == "views" || mode == "all";
        let want_walk = mode == "walk" || mode == "all";
        let want_driveby = mode == "driveby" || mode == "all";
        if want_views {
            let shots = [
                ("home-sun", [-36_100., -22_300.], 180., 15., 0.15, false),
                ("downtown-sun", [-39_445., -9_970.], 90., 14., 0.15, false),
                ("downtown-cloud", [-39_445., -9_970.], 90., 14., 6.5, false),
                ("downtown-dusk", [-39_445., -9_970.], 270., 19.1, 0.15, false),
                ("downtown-night", [-39_445., -9_970.], 90., 1.0, 0.15, false),
                ("close-shop", [-39_395., -9_970.], 90., 14., 0.15, true),
                ("hill-sun", [-32_095., -18_728.], 27., 14., 0.15, false),
            ];
            for (name, p, hdg_deg, hour, phase, close_look) in shots {
                let (at, heading, _) = snap_to_road(p, deg(hdg_deg), &ground).expect("road at shopfront stop");
                let mut w = Wheels::free_drive(&ground, None);
                w.stand(at, heading, &ground);
                w.sky.hour = hour;
                w.sky.phase = phase;
                app.drive(w);
                stage.cut(&mut app);
                for _ in 0..40 {
                    time += 1.0 / 50.0;
                    app.advance(time, &DeviceInput { triggers: [0.0, if close_look { 0.0 } else { 0.45 }], ..pad });
                }
                stage.clouds(&app.scene().weather);
                stage.show_life(&mut app);
                if close_look {
                    // Standing street-level view outside the truck on the kerb, looking obliquely across the shopfronts.
                    let mut scene = app.scene();
                    let car = app.driving().unwrap().car.pos;
                    let right = V3::from_heading(heading + deg(90.0), 0.0);
                    let eye = v3(car.x + right.x * 2.6, ground.height(car.x, car.z) + 1.65, car.z + right.z * 2.6);
                    let aim = eye + V3::from_heading(heading + deg(28.0), deg(5.0)) * 18.0;
                    scene.camera.eye = eye;
                    scene.camera.att = Quat::look(aim - eye, V3::UP);
                    scene.camera.fov_y = deg(48.0);
                    for _ in 0..3 { stage.draw(&scene); }
                    let start = std::time::Instant::now();
                    stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                    println!("{dir}/{name}.png: {:.1} ms (standing)", start.elapsed().as_secs_f64() * 1e3);
                } else {
                    snap(&mut stage, &mut app, name);
                }
                println!("{name} (triangles, calls) {:?}, paving and buildings {:?}",
                    stage.land().geometry(), stage.land().built_triangles());
            }
        }
        if want_walk {
            // Walk up on foot to three different downtown shops (day & dusk), standing 2.6 m outside each shop's
            // street door on the cleared apron and looking directly into its doorway and display window.
            let walks = [
                ("walk-shop-1", [-39_386.0, -9_970.0], 90.0, 14.0, 0.15, [-39_354.4, -10_002.7]),
                ("walk-shop-2", [-39_418.0, -9_970.0], 270.0, 19.1, 0.15, [-39_417.8, -9_939.6]),
                ("walk-shop-3", [-32_095.0, -18_728.0], 27.0, 18.8, 0.15, [-32_070.0, -18_660.0]),
            ];
            let built = ground.built().expect("built roads and towns");
            let h_fn = |x: f64, z: f64| ground.height(x, z);
            for (name, road_p, hdg_deg, hour, phase, target_shop) in walks {
                let b = built.towns.near(target_shop, 40.0)
                    .filter(|b| b.build == guns_render::guns_world::towns::Build::Block && b.height <= 15.5 && b.length >= 6.5 && b.width >= 4.5)
                    .min_by(|a, c| {
                        let da = guns_core::math::sq(f64::from(a.at[0]) - target_shop[0]) + guns_core::math::sq(f64::from(a.at[1]) - target_shop[1]);
                        let dc = guns_core::math::sq(f64::from(c.at[0]) - target_shop[0]) + guns_core::math::sq(f64::from(c.at[1]) - target_shop[1]);
                        da.total_cmp(&dc)
                    })
                    .expect("shop near walk target");
                let oriented = b.commercial_face(&h_fn, &built.roads);
                let stand_xz = oriented.shop_door(2.8);
                let look_xz = oriented.shop_door(-0.5);
                let (at, heading, _) = snap_to_road(road_p, deg(hdg_deg), &ground).expect("road at shop walk");
                let mut w = Wheels::free_drive(&ground, None);
                w.stand(at, heading, &ground);
                w.sky.hour = hour;
                w.sky.phase = phase;
                app.drive(w);
                stage.cut(&mut app);
                for _ in 0..20 {
                    time += 1.0 / 50.0;
                    app.advance(time, &DeviceInput { ..pad });
                }
                stage.clouds(&app.scene().weather);
                stage.show_life(&mut app);
                let mut scene = app.scene();
                let pave_y = guns_render::guns_world::towns::pavement_height(stand_xz, &h_fn, &built.roads);
                let eye = v3(stand_xz[0], pave_y + 1.65, stand_xz[1]);
                let aim = v3(look_xz[0], pave_y + 1.75, look_xz[1]);
                scene.camera.eye = eye;
                scene.camera.att = Quat::look(aim - eye, V3::UP);
                scene.camera.fov_y = deg(54.0);
                for _ in 0..3 { stage.draw(&scene); }
                let start = std::time::Instant::now();
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                println!("{dir}/{name}.png: {:.1} ms (on-foot at {:?})", start.elapsed().as_secs_f64() * 1e3, b.at);
            }
        }
        if want_driveby {
            // Drive down Fourth Avenue at 50 km/h (13.9 m/s) and capture 12 consecutive frames (~5 m apart).
            let (at, heading, _) = snap_to_road([-39_500., -9_970.], deg(90.0), &ground).expect("road for driveby");
            let mut w = Wheels::free_drive(&ground, None);
            w.stand(at, heading, &ground);
            w.sky.hour = 14.0;
            w.sky.phase = 0.15;
            app.drive(w);
            stage.cut(&mut app);
            // Accelerate cleanly up to 50 km/h (13.89 m/s) while keeping straight along the street.
            let ahead = V3::from_heading(heading, 0.0);
            let side = V3::UP.cross(ahead);
            let start_pos = app.driving().unwrap().car.pos;
            let step_drive = |app: &mut App, t: &mut f64, ticks: usize| {
                for _ in 0..ticks {
                    *t += 1.0 / 60.0;
                    let car = &app.driving().unwrap().car;
                    let gas = ((13.89 - car.speed()) * 0.35).clamp(0.0, 0.95) as f32;
                    let err = (start_pos - car.pos).dot(side) * 0.08 - car.att.forward().dot(side);
                    let steer = (err * 1.4).clamp(-0.35, 0.35) as f32;
                    app.advance(*t, &DeviceInput { left: [steer, 0.0], triggers: [0.0, gas], ..pad });
                }
            };
            step_drive(&mut app, &mut time, 220);
            stage.clouds(&app.scene().weather);
            for k in 0..12 {
                stage.show_life(&mut app);
                let speed_kmh = app.driving().unwrap().car.speed() * 3.6;
                snap(&mut stage, &mut app, &format!("driveby-{k:02}"));
                println!("driveby-{k:02}: {:.1} km/h, (triangles, calls) {:?}", speed_kmh, stage.land().geometry());
                step_drive(&mut app, &mut time, 21);
            }
        }
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "houses") {
        use guns_app::{Land,wheels::highway::DEPARTURE};
        use guns_core::{Quat,v3,math::{sin_cos,sq}};
        use guns_render::guns_world::towns::Build;
        let built=ground.built().unwrap();
        let mut homes:Vec<_>=built.towns.buildings.iter()
            .filter(|b| b.build==Build::House && b.height>=6. && b.length>=10. && b.length<21.)
            .collect();
        homes.sort_by_key(|b| (sq(f64::from(b.at[0])-DEPARTURE[0])+sq(f64::from(b.at[1])-DEPARTURE[1])) as u64);
        assert!(homes.len()>=3);
        let mut open=0;
        for (i,b) in homes.into_iter().take(6).enumerate() {
            let [x,z]=b.at.map(f64::from);
            let (s,c)=sin_cos(f64::from(b.heading));
            let (foot,_,reverse)=b.house_base(|x,z| ground.height(x,z));
            let sign=if reverse {-1.} else {1.};
            let along=v3(s,0.,c)*sign;
            let out=v3(-c,0.,s)*sign;
            let wall=v3(x,ground.height(x,z),z)+out*(0.5*f64::from(b.width));
            let park=wall+out*32.;
            let length=f64::from(b.length);
            println!("house {i}: {x:.1} {z:.1} foot {foot:.2} centre {:.2}",wall.y);
            let mut w=Wheels::free_drive(&ground,None);
            w.stand([park.x,park.z],b.heading.into(),&ground);
            w.sky.hour=if i==2 {22.} else {15.};
            w.sky.phase=0.15;
            app.drive(w);
            for k in 1..=36 { app.advance(i as f64+f64::from(k)/60.,&pad); }
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let bays=(length/3.2).round();
            let left=wall+along*(0.5*length/bays-0.5*length);
            let door=wall+along*(((bays*0.5).floor()+0.5)*length/bays-0.5*length);
            // Keep the entire approach outside adjacent wings of a house.
            let entry_eye=[(4.8,-1.75),(4.8,1.75),(4.3,0.),(3.6,0.),(3.0,0.),(2.2,0.),(1.8,0.)].into_iter()
                .map(|(d,a)|door+out*d+along*a)
                .find(|eye| (1..=12).all(|k| {
                    let at=door+(*eye-door)*(f64::from(k)/12.);
                    built.towns.over([at.x,at.z],0.19).all(|other|std::ptr::eq(other,b))
                }));
            if entry_eye.is_some() {open+=1;} else {println!("house {i}: adjacent wing blocks the entrance view");}
            // Let the street streaming pass catch up with a camera cut.
            for _ in 0..5 { stage.draw(&app.scene()); }
            for (name,eye,aim) in [
                ("street",wall+out*(length*0.76)+along*1.2,wall),

                ("ridge",wall+out*6.+along*4.,wall-out*(0.5*f64::from(b.width))),
                ("pane",left+out*3.+along*1.4,left),
                ("reverse",left+out*3.-along*1.4,left)].into_iter()
                .chain(entry_eye.map(|eye|("door",eye,door))) {
                let mut scene=app.scene();
                scene.camera.eye=v3(eye.x,ground.height(eye.x,eye.z)+if name=="street" {2.6} else {1.65},eye.z);
                if name=="ridge" { scene.camera.eye.y=foot+f64::from(b.height)+1.; }
                let ray=v3(aim.x,foot+if name=="ridge" {f64::from(b.height)-0.4} else if name=="street" {2.9} else if name=="door" {1.43} else {2.02},aim.z)-scene.camera.eye;
                scene.camera.att=Quat::look(ray,guns_core::V3::UP);
                assert!(scene.camera.att.up().y>0.5 && scene.camera.att.forward().dot(ray.unit())>0.99);
                println!("{name} eye {:?} ray {:?}",scene.camera.eye,ray);
                scene.camera.fov_y=deg(43.);
                stage.draw(&scene);
                stage.picture(&scene).save(&format!("{dir}/{name}-{i}.png"));
            }
            if i==0 {
                let mut walks:Vec<_>=stage.land().garden_walks().filter(|[a,b]| {
                    let d=sq(a[0]-b[0])+sq(a[1]-b[1]);
                    (36.0..400.).contains(&d)
                }).collect();
                walks.sort_by(|[a,_],[b,_]| {
                    let dist=|p:[f64;2]|sq(p[0]-x)+sq(p[1]-z);
                    dist(*a).total_cmp(&dist(*b)).then(a[0].total_cmp(&b[0]))
                });
                assert!(walks.len()>=3,"expected three nearby connected yards");
                for (j,[a,b]) in walks.into_iter().take(3).enumerate() {
                    let pos=|p:[f64;2],h|v3(p[0],ground.height(p[0],p[1])+h,p[1]);
                    let mut scene=app.scene();
                    scene.camera.eye=pos(b,2.5);
                    scene.camera.att=Quat::look(pos(a,0.8)-scene.camera.eye,guns_core::V3::UP);
                    scene.camera.fov_y=deg(59.);
                    stage.draw(&scene);
                    println!("walk {j} {a:?} to {b:?}");
                    stage.picture(&scene).save(&format!("{dir}/walk-{j}.png"));
                    if j==2 {
                        // Park facing the yard, then use the actual in-car camera.
                        let heading=guns_core::math::atan2(a[0]-b[0],a[1]-b[1]);
                        let (s,c)=sin_cos(heading);
                        let mut car=Wheels::free_drive(&ground,None);
                        for _ in 0..2 { car.change(&ground); }
                        assert_eq!(car.which,Which::Rally);
                        car.stand([b[0]-s*2.6,b[1]-c*2.6],heading,&ground);
                        car.sky.hour=15.;
                        car.sky.phase=0.15;
                        app.drive(car);
                        for t in 37..=56 {
                            let key=if t==40 {button::R3} else {0};
                            app.advance(f64::from(t)/60.,&DeviceInput {buttons:key,pressed:key,..pad});
                        }
                        assert!(app.driving().unwrap().inside);
                        snap(&mut stage,&mut app,"driver");
                    }
                }
            }
            if i>=2 && open>=3 {break;}
        }
        assert!(open>=3,"expected three unobstructed doorway views");
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "fence") {
        use guns_app::Land;
        use guns_core::{Quat,V3,v3};
        use guns_render::{guns_life::Picture,guns_world::towns::Build};
        let mut w = Wheels::free_drive(&ground,None);
        for b in ground.built().unwrap().towns.buildings.iter().filter(|b| b.build==Build::Fence && b.length>12.) {
            let [x,z] = b.at.map(f64::from);
            let h = f64::from(b.heading)+std::f64::consts::FRAC_PI_2;
            let (s,c) = guns_core::math::sin_cos(h);
            w.stand([x-6.*s,z-6.*c],h,&ground);
            if !w.near.solids.iter().any(|p| p.who==3 && (p.at[0]-x).hypot(p.at[1]-z)<2.24)
                || w.near.solids.iter().any(|p| p.who!=3) { continue; }
            let target = v3(x,ground.height(x,z)+1.,z);
            let eye = target+w.car.att.right()*8.-w.car.att.forward()*5.+V3::UP*3.;
            let ray = target-eye;
            w.car.vel = w.car.att.forward()*10.;
            let mut impact = false;
            for tick in 0..=150 {
                if tick>0 { w.tick(&ground,None,&[]); }
                let frame = w.frame();
                let name = if tick==0 { "before" }
                    else if !impact && frame.fallen_fences.iter().any(|p| p[2].abs()>0.65) { impact=true; "impact" }
                    else if tick==150 { "after" } else { continue };
                w.follow(1.,1./60.);
                let mut scene = app.scene();
                scene.frame = &frame;
                scene.camera.eye = eye;
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(46.);
                stage.life().show(&Picture::default());
                stage.life().show_also(w.bodies(),[]);
                stage.draw(&scene);
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                println!("{name} at tick {tick}, {} panels",frame.fallen_fences.len());
            }
            assert!(impact);
            return;
        }
        panic!("no isolated fence");
    }

    if args.get(3).is_some_and(|arg| arg == "bends") {
        use guns_app::{Land,wheels::{highway::SPINE,guest::by_road}};
        use guns_render::guns_life::Shape;
        println!("{}",stage.device_name());
        for (index,n,name) in [(5,10,"windy"),(7,26,"turnagain")] {
            let mut w=Wheels::free_drive(&ground,None);
            for _ in 0..8 {
                if w.which==Which::Rally {break}
                w.change(&ground);
            }
            for b in [button::UP,button::RB,button::RB,button::RB].into_iter()
                .chain(std::iter::repeat_n(button::RIGHT,index)).chain([button::A]) {
                w.read(&DeviceInput{buttons:b,pressed:b,..pad},&ground);
            }
            let places=by_road(&ground.built().unwrap().roads,SPINE[n-1].0,SPINE[n+1].0);
            let mut guest=Guest::new(Device::Pad,places,21.);
            let mut approach=false;
            let mut start=None;
            app.drive(w);
            for step in 1..=50_000 {
                let w=app.driving().unwrap();
                let mut input=guest.input(w);
                let mut shot=None;
                if let Some(m)=w.drift_metres(0) {
                    let elapsed=step-*start.get_or_insert(step);
                    if elapsed<24 { input.left[0]=0.68; input.buttons=button::A; }
                    if elapsed==42 {println!("{name} slide {m} m");shot=Some("slide");}
                } else if start.is_some() {
                    println!("{name} result {} m",w.snapshot().roadside[index-4]);
                    snap(&mut stage,&mut app,&format!("{name}-exit"));
                    break;
                } else if !approach && step%15==0 && w.corridor_bodies(w.car.pos,&ground).iter()
                    .any(|b| b.shape==Shape::StageFlag && (b.at-w.car.pos).length()<36.) {
                    approach=true;
                    shot=Some("approach");
                }
                if let Some(tag)=shot {snap(&mut stage,&mut app,&format!("{name}-{tag}"));}
                app.advance(step as f64/60.,&input);
            }
        }
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "flags") {
        use guns_app::{Land,wheels::{highway::{DEPARTURE,SPINE},guest::by_road}};
        let mut book=Wheels::free_drive(&ground,None);
        for b in [button::UP,button::RB,button::RB,button::RIGHT,button::RIGHT,button::RIGHT,button::RIGHT] {
            book.read(&DeviceInput{buttons:b,pressed:b,..pad},&ground);
        }
        app.drive(book);
        snap(&mut stage,&mut app,"flag-book");
        let road=by_road(&ground.built().unwrap().roads,DEPARTURE,SPINE[5].0);

        let mut w=Wheels::free_drive(&ground,None);
        w.stand(road[0],guns_core::math::atan2(road[2][0]-road[0][0],road[2][1]-road[0][1]),&ground);
        let mut guest=Guest::new(Device::Pad,road,17.);
        app.drive(w);
        let mut bits=0;
        for n in 1..=7200 {
            let input=guest.input(app.driving().unwrap());
            app.advance(f64::from(n)/60.,&input);
            let now=app.driving().unwrap().snapshot().stamps;
            if n==400 || bits!=now {
                bits=now;
                snap(&mut stage,&mut app,&format!("flags-{bits}"));
                if bits==1 {
                    use guns_render::guns_life::Shape;
                    use guns_core::{Quat,v3};
                    let w=app.driving().unwrap();
                    let flag=w.corridor_bodies(w.car.pos,&ground).into_iter()
                        .filter(|b| b.shape==Shape::StageFlag)
                        .min_by(|a,b| (a.at-w.car.pos).length().total_cmp(&(b.at-w.car.pos).length())).unwrap();
                    for (name,eye,aim) in [("socket",v3(-0.63,0.76,-1.25),v3(0.,0.41,0.)),
                                          ("spar",v3(-1.5,2.1,-6.8),v3(0.48,2.45,0.))] {
                        let mut scene=app.scene();
                        let ray=flag.turn.rotate(aim-eye);
                        scene.camera.eye=flag.at+flag.turn.rotate(eye)*f64::from(flag.scale);
                        scene.camera.att=Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                        scene.camera.fov_y=deg(43.);
                        stage.draw(&scene);
                        stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                    }
                }
                if bits==7 {return;}
            }
        }
        panic!("missed flags {bits}");
    }
    if args.get(3).is_some_and(|arg| arg == "events") {
        println!("{}",stage.device_name());
        for (index,name) in [(0,"events"),(5,"drift")] {
            let mut w=Wheels::free_drive(&ground,None);
            for b in [button::UP,button::RB,button::RB,button::RB].into_iter().chain(std::iter::repeat_n(button::RIGHT,index)) {
                w.read(&DeviceInput{buttons:b,pressed:b,..pad},&ground);
            }
            app.drive(w);
            snap(&mut stage,&mut app,name);
        }
        use guns_app::{Land,wheels::{highway::SPINE,guest::by_road}};
        let mut w=Wheels::free_drive(&ground,None);
        for b in [button::UP,button::RB,button::RB,button::RB,button::RIGHT,button::RIGHT,
                  button::RIGHT,button::RIGHT,button::A] {
            w.read(&DeviceInput{buttons:b,pressed:b,..pad},&ground);
        }
        let places=by_road(&ground.built().unwrap().roads,SPINE[2].0,SPINE[4].0);
        let mut guest=Guest::new(Device::Pad,places,24.);
        for step in 0..100_000 {
            w.read(&guest.input(&w), &ground);
            w.tick(&ground,None,&[]);
            if step%60==0 && w.snapshot().roadside[0]>0 {break;}
        }
        println!("Rabbit Creek {} mph",w.snapshot().roadside[0]);
        app.drive(w);
        snap(&mut stage,&mut app,"speed");
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "tank-controls") {
        let remote = DeviceInput { device:Device::Remote as u32,..pad };
        for (name,first,second) in [("crew",pad,Some(pad)),("remote",pad,Some(remote)),("takeover",remote,None)] {
            let mut tank = Wheels::landing(&ground,true);
            tank.sky.hour = if args.get(4).is_some_and(|s|s=="night") { 1. } else { 15. };
            let party = [Some(first),second,None,None];
            tank.read_all(&party,size.0 as f32/size.1 as f32,None,&ground,1./60.);
            tank.follow(1.,1./50.);
            // The standalone tank has no road world to publish the sky to App.
            let light = tank.sky.conditions(guns_app::Land::map(&ground),tank.car.pos.y,0.);
            app.drive(tank);
            app.set_conditions(light);
            snap(&mut stage,&mut app,name);
        }
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "marines") {
        println!("{}",stage.device_name());
        app.open_base();
        let recovery = args.get(4).is_some_and(|s|s=="recovery");
        for step in 0..3000 {
            let w = app.driving().unwrap();
            let mut pads = w.landing_pads(step);
            let clear = w.landing_stage()==Some(3);
            if recovery && step==90 { pads[1].input.triggers=[0.;2]; }
            let count = if recovery && (60..75).contains(&step) { 1 } else { 2 };
            app.advance_all(step as f64/50.,&pads[..count]);
            if recovery {
                let shot = match step {
                    70 => Some(("lost",Some("RECONNECT OR PRESS A ON A SPARE"))),
                    80 => Some(("held",Some("RELEASE CONTROLS"))),
                    95 => Some(("rejoined",None)),
                    _ => None,
                };
                if let Some((name,hint)) = shot {
                    assert_eq!(app.driving().unwrap().pad_hint(1),hint);
                    snap(&mut stage,&mut app,name);
                }
            }
            if step%250==0 && let Some(w) = app.driving() {
                println!("frame {step} stage {:?} at {:?} speed {:.1}",w.landing_stage(),w.car.pos,w.car.speed());
            }
            if step==8 { snap(&mut stage,&mut app,"invite"); }
            if step==52 { snap(&mut stage,&mut app,"crew"); }
            if step==1800 { snap(&mut stage,&mut app,"town"); }
            if clear { snap(&mut stage,&mut app,"secured"); break; }
        }
        assert_eq!(app.driving().unwrap().landing_stage(),Some(3),"the crew stopped before town");
        let mut tank = Wheels::landing(&ground,false);
        for _ in 0..90 { tank.tick(&ground,None,&[]); }
        tank.follow(1.,1./50.);
        app.drive(tank);
        snap(&mut stage,&mut app,"beach");
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "woods") {
        use std::time::Instant;
        use guns_app::wheels::highway::{SPINE, milepost, snap_to_road};
        // Match the live renderer's incremental shadow work. Time CPU preparation
        // alone, outside readback, encoding, simulation and waiting for the GPU.
        stage.land().at_once = false;
        println!("{}",stage.device_name());
        let mut tick = 0;
        for (index, phase) in [(3,0.15),(14,0.15),(20,0.15),(25,0.15),(14,2.55)] {
            let (p,_,name) = SPINE[index];
            let Some((at,heading,_)) = snap_to_road(p,milepost(p).heading,&ground) else { continue };
            let mut w = Wheels::free_drive(&ground,None);
            w.stand(at,heading,&ground);
            w.sky.phase = phase;
            w.sky.hour = 14.;
            app.drive(w);
            stage.cut(&mut app);
            if index==14 && phase==0.15 && woods {
                app.advance(f64::from(tick)/50.,&pad);
                if !timing { snap(&mut stage,&mut app,"woodland-stop"); }
            }
            let mut times = Vec::new();
            let mut sun = None;
            let mut changes = 0;
            for n in 0..36 {
                tick += 1;
                app.advance(f64::from(tick)/50., &DeviceInput { triggers: [0.,0.65], ..pad });
                stage.show_life(&mut app);
                let scene = app.scene();
                if sun.replace(scene.light.sun) != Some(scene.light.sun) { changes += 1; }
                let ms = stage.choose_land(&scene);
                stage.wait_all();
                if n >= 6 { times.push(ms); }
            }
            times.sort_by(f64::total_cmp);
            let (plants,rows) = stage.land().vegetation_stats();
            println!("{index} {name} phase {phase} suns {changes} plants {plants} rows {rows} land ms median {:.2} p95 {:.2}",
                times[15],times[28]);
            if woods && index == 14 {
                if !timing { stage.picture_of(&mut app).save(&format!("{dir}/road-{phase}.png")); }
                let mut pair = App::new(Box::new(ground.clone()),crate::player::known("begun yes\nover alaska-drive\n").as_bytes(),false);
                pair.set_shape(size);
                pair.advance(0.,&pad);
                pair.fly_to(Go::Drive,&pad);
                pair.bring_to_life(stage.land());
                let mut cars = Wheels::free_drive(&ground,None);
                cars.stand(at,heading,&ground);
                cars.sky.phase = phase;
                cars.sky.hour = 14.;
                pair.drive(cars);
                let mut frames = Vec::with_capacity(150);
                let mut trace = Vec::with_capacity(150);
                let mut geometry = (0_usize,0_usize);
                for n in 1..=160 {
                    let pads = [0,1].map(|seat| {
                        let press = match (n,seat) { (1,0) => button::L3, (4,1) => button::A, _ => 0 };
                        guns_core::Held { id: seat+1, model: seat+3, input: DeviceInput {
                            pads:2, buttons:press, pressed:press, triggers:[0.,if n>7 {0.65} else {0.}], ..pad
                        }}
                    });
                    let begin = Instant::now();
                    pair.advance_all(f64::from(n)/50.,&pads);
                    if n < 8 { continue; }
                    stage.cut(&mut pair);
                    let start = Instant::now();
                    stage.submit_app(&mut pair);
                    let sent = Instant::now();
                    stage.wait_all();
                    let done = Instant::now();
                    if n > 10 {
                        frames.push((done-start).as_secs_f64()*1e3);
                        trace.push((n,[done-begin,start-begin,sent-start,done-sent]));
                        if preset.is_some() {
                            // Geometry counters belong to the last pane. Keep
                            // readback outside the synchronous draw timer.
                            geometry.0 += stage.land().geometry().0;
                            geometry.1 += stage.land().vegetation_stats().1;
                            if !timing && n % 10 == 0 {
                                stage.capture_output().save(&format!("{dir}/drive-{phase}-{n:03}.png"));
                            }
                        }
                    }
                }
                assert_eq!(pair.panes(),2);
                if preset.is_some() {
                    use std::fmt::Write;
                    let mut csv = String::from("tick,frame_ms,update_setup_ms,submission_ms,remaining_wait_ms\n");
                    for &(tick,durations) in &trace {
                        let [frame,update,submit,wait] = durations.map(|d| d.as_secs_f64()*1000.);
                        writeln!(csv,"{tick},{frame:.6},{update:.6},{submit:.6},{wait:.6}").unwrap();
                    }
                    std::fs::write(format!("{dir}/woods-{phase}.csv"),csv).unwrap();
                    if timing {
                        trace.sort_unstable_by_key(|(_,times)| times[0]);
                        let ms = |i: usize| trace[i].1[0].as_secs_f64()*1000.;
                        let over = trace.iter().filter(|(_,t)| t[0] > std::time::Duration::from_millis(20)).count();
                        let count = trace.len();
                        println!("phase {phase} offscreen update + draw ms p95 {:.2} max {:.2} over 20 ms {over}/{count}",
                            ms((95*count).div_ceil(100)-1),ms(count-1));
                    } else {
                        println!("Picture capture affects subsequent frames. Use woods timing tv|mac for frame pacing.");
                    }
                    println!("phase {phase} last pane means {} triangles {} instances",geometry.0/frames.len(),geometry.1/frames.len());
                }
                for (i,chunk) in frames.as_chunks_mut::<30>().0.iter_mut().enumerate() {
                    chunk.sort_by(f64::total_cmp);
                    println!("2 panes, block {i}, synchronous draw ms median {:.2} p95 {:.2}",chunk[15],chunk[28]);
                }
                if !timing { stage.picture_of(&mut pair).save(&format!("{dir}/split-{phase}.png")); }
            }
        }
        return;
    }

    if args.get(3).is_some_and(|arg| matches!(arg.as_str(),"guides"|"duel")) {
        app.advance_all(0.01, &[guns_core::Held { id: 1, model: 1, input: pad }]);
        let mut time = 0.01;
        let mut press = |app: &mut App, seat: usize, key| {
            for buttons in [key,0,0] {
                time += 1./60.;
                let held = [0,1].map(|i| {
                    let b = if i == seat { buttons } else { 0 };
                    let input = DeviceInput { pads: 2, buttons: b, pressed: b, ..pad };
                    guns_core::Held { id: i as u32+1, model: if i == 0 { 1 } else { guns_core::UNSURE }, input }
                });
                app.advance_all(time, &held);
            }
        };
        press(&mut app,1,button::A);
        assert_eq!(app.panes(),2);
        if args[3] == "duel" {
            use guns_app::rally::guest::{Guest,GOOD};
            app.fly_to(Go::Rally,&pad);
            assert_eq!(app.panes(),2);
            press(&mut app,1,button::R3);
            let mut drivers = [GOOD,GOOD].map(|skill| Guest::new(Device::Pad,skill));
            for tick in 0..60*300 {
                let r = app.rally().unwrap();
                let other = r.rival.as_ref().unwrap();
                if other.finish.is_some() && r.finish.is_some() {
                    snap(&mut stage,&mut app,"results");
                    return;
                }
                let a = drivers[0].input(r);
                let b = if tick < 300 { pad } else { drivers[1].input(other) };
                let held = [a,b].into_iter().enumerate().map(|(i,input)| guns_core::Held {
                    id: i as u32+1, model: if i==0 { 1 } else { guns_core::UNSURE }, input: DeviceInput { pads:2,..input }
                }).collect::<Vec<_>>();
                time += 1./60.;
                app.advance_all(time,&held);
                if tick==90 { snap(&mut stage,&mut app,"start"); }
                if tick==680 { snap(&mut stage,&mut app,"pass"); }
                if tick==1800 && scale<1. { snap(&mut stage,&mut app,"bend"); }
            }
            panic!("both cars should finish");
        }
        for (seat,name) in [(0,"labelled"),(1,"positional")] {
            press(&mut app,seat,button::OPTIONS);
            assert_eq!(app.page(),guns_app::Page::Paused);
            snap(&mut stage,&mut app,name);
            press(&mut app,seat,button::OPTIONS);
            assert_eq!(app.page(),guns_app::Page::Flying);
        }
        snap(&mut stage,&mut app,"resumed");
        return;
    }

    if args.get(3).is_some_and(|arg| arg=="gloves") {
        use guns_app::course::{self,Course};
        use guns_core::Quat;
        let line=Course::lay(&course::find("hatcher-pass").unwrap(),&ground).unwrap().line;
        let (start,heading)=line.at(1480.);
        let rally = args.get(4).is_some_and(|arg| arg=="rally");
        let cases = [("left",-0.8,false),("right",0.8,false),("seat",0.8,true),
            ("straight",0.,true),("left-lock",-1.,true),("right-lock",1.,true),("night",-0.65,true)];
        for (i,(name,steer,inside)) in cases.into_iter().take(if rally {7} else {3}).enumerate() {
            let mut w=Wheels::free_drive(&ground,None);
            for _ in 0..if rally {2} else {3} { w.change(&ground); }
            assert_eq!(w.which,if rally { Which::Rally } else { Which::Buggy });
            w.stand(start,heading,&ground);
            w.sky.hour=if name=="night" { 1. } else { 15. };
            // The first R3 press changes the saved view for subsequent cars.
            w.inside = i>2 && inside;

            app.drive(w);
            for tick in 1..=75 {
                let press=if tick==12 && app.driving().unwrap().inside!=inside { button::R3 } else { 0 };
                app.advance((i*75+tick) as f64/60.,&DeviceInput { pressed:press,buttons:press,left:[steer,0.],..pad });
            }
            assert_eq!(app.driving().unwrap().inside,inside);
            if inside {
                snap(&mut stage,&mut app,name);
                continue;
            }
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let car=&app.driving().unwrap().car;
            let mut scene=app.scene();
            let eye=car.place(-1.64,1.68,0.88);
            let ray=car.place(-0.36,1.16,0.12)-eye;
            scene.camera.eye=eye;
            scene.camera.att=Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
            scene.camera.fov_y=deg(36.);
            stage.draw(&scene);
            stage.picture(&scene).save(&format!("{dir}/{name}.png"));
        }
        return;
    }

    // The three new drivetrains at identical light and camera settings.
    if args.get(3).is_some_and(|s| s=="electric") {
        use guns_core::{Quat,v3};
        let mut time = 0.;
        for which in [Which::Arc,Which::Flux,Which::Jade] {
            let mut w=Wheels::free_drive(&ground,None);
            for _ in 0..10 {
                if w.which==which {break}
                w.change(&ground);
            }
            assert_eq!(w.which,which);
            w.sky.hour=15.;
            w.sky.phase=0.15;
            app.drive(w);
            for tick in 1..=90 {app.advance(time+f64::from(tick)/60.,&pad);}
            assert!(!app.driving().unwrap().inside);
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let car=&app.driving().unwrap().car;
            let mut scene=app.scene();
            for (name,x,z) in [("front",4.5,5.8),("tail",-4.5,-5.8)] {
                let offset=v3(x,2.25,z);
                scene.camera.eye=car.floor()+car.att.rotate(offset);
                let ray=car.att.rotate(v3(0.,0.83,0.)-offset);
                scene.camera.att=Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y=deg(27.);
                stage.draw(&scene);
                stage.picture(&scene).save(&format!("{dir}/{}-{name}.png",which.id()));
            }
            app.advance(time+91./60.,&DeviceInput { pressed:button::R3,buttons:button::R3,..pad });
            app.advance(time+92./60.,&pad);
            assert!(app.driving().unwrap().inside);
            snap(&mut stage,&mut app,&format!("{}-seat",which.id()));
            app.advance(time+93./60.,&DeviceInput { pressed:button::R3,buttons:button::R3,..pad });
            app.advance(time+94./60.,&pad);
            time+=94./60.;
            if which==Which::Jade {
                snap(&mut stage,&mut app,"jade-chase");
                let mut pair=Wheels::free_drive(&ground,None);
                for _ in 0..10 {
                    if pair.which==which {break}
                    pair.change(&ground);
                }
                assert_eq!(pair.which,which);
                pair.add_second_player(&ground);
                app.drive(pair);
                for tick in 1..=60 {app.advance(time+f64::from(tick)/60.,&pad);}
                assert_eq!(app.panes(),2);
                snap(&mut stage,&mut app,"jade-pair");
            }
        }
        return;
    }

    // guns drive OUT 1280x720 seward wet-gravel [mac]
    // Freeze lighting, clouds, exposure and camera for each comparison.
    if args.get(3).is_some_and(|arg| arg=="wet-gravel") {
        use guns_app::course::{self,Course};
        use guns_core::{Quat,v3};
        let line=Course::lay(&course::find("hatcher-pass").unwrap(),&ground).unwrap().line;
        let (start,heading)=line.at(80.);
        let mut w=Wheels::free_drive(&ground,None);
        for _ in 0..2 { w.change(&ground); }
        assert_eq!(w.which,Which::Rally);
        w.stand(start,heading,&ground);
        w.sky.hour=15.;
        w.sky.phase=3.45;
        app.drive(w);
        for tick in 1..=120 {
            app.advance(f64::from(tick)/60.,&DeviceInput { triggers:[0.,if tick>60 {0.68} else {0.}],..pad });
        }
        stage.clouds(&app.scene().weather);
        assert!(!app.driving().unwrap().inside);
        snap(&mut stage,&mut app,"chase");
        app.advance(121./60.,&DeviceInput { pressed:button::R3,buttons:button::R3,..pad });
        app.advance(122./60.,&pad);
        assert!(app.driving().unwrap().inside);
        snap(&mut stage,&mut app,"cockpit");
        stage.show_life(&mut app);
        let wet=stage.life().road_water;
        assert!(wet>0.99);
        let car=&app.driving().unwrap().car;
        assert!(car.wheels.iter().all(|w| w.loose>0.99));
        let mut scene=app.scene();
        // Compare only the lower centre of the mirror. The car and the
        // weather stay fixed while the reflected road changes.
        let (width,height)=(size.0 as usize,size.1 as usize);
        let lens=car.floor()+car.att.rotate(v3(-0.27,1.19,0.273));
        let (x,y)=scene.camera.project(width as f64/height as f64,lens).unwrap();
        let cx=((1.+x)*0.5*width as f64) as usize;
        let cy=((1.-y)*0.5*height as f64) as usize;
        let r=height/40;
        assert!(cx>r && cx+r<width && cy+r<height);
        stage.life().road_water=0.;
        let clear=stage.picture(&scene);
        stage.life().road_water=wet;
        let storm=stage.picture(&scene);
        let mut darker=0;
        for row in cy..cy+r {
            for col in cx-r..cx+r {
                let i=4*(row*width+col)+1;
                darker+=usize::from(storm.rgba[i].saturating_add(3)<clear.rgba[i]);
            }
        }
        println!("mirror: {darker}/{} pixels darker than dry",2*r*r);
        assert!(darker>r*r/4);
        scene.camera.eye=car.floor()+car.att.rotate(v3(0.,1.35,2.25));
        let ray=car.att.rotate(v3(0.,-0.25,1.));
        scene.camera.att=Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
        scene.camera.fov_y=deg(43.);
        let mut baseline=Vec::new();
        for (name,rain) in [("dry",0.),("damp",wet*0.5),("wet",wet)] {
            stage.life().road_water=rain;
            stage.draw(&scene);
            let image=stage.picture(&scene);
            image.save(&format!("{dir}/{name}.png"));
            let mut road=Vec::new();
            for y in height*3/5..height*9/10 {
                for x in width/3..width*2/3 {
                    road.push(image.rgba[4*(y*width+x)+1]);
                }
            }
            if rain==0. { baseline=road; continue; }
            let dark=road.iter().zip(&baseline).filter(|(a,b)| a.saturating_add(4)<**b).count();
            println!("{name} gravel: {dark}/{} pixels darker than dry",road.len());
            assert!(dark>road.len()/3);
        }
        for tick in 123..=196 {
            app.advance(f64::from(tick)/60.,&pad);
            if [136,154,174,196].contains(&tick) {
                snap(&mut stage,&mut app,&format!("sweep-{tick}"));
            }
        }
        return;
    }

    // Run the Jackrabbit from the gravel across the open hillside at Hatcher Pass.
    if args.get(3).is_some_and(|arg| arg=="scrub") {
        use guns_app::course::{self,Course};
        use guns_core::{Quat,v3};
        let line=Course::lay(&course::find("hatcher-pass").unwrap(),&ground).unwrap().line;
        let (start,heading)=line.at(1480.);
        let mut w=Wheels::free_drive(&ground,None);
        for _ in 0..3 { w.change(&ground); }
        assert_eq!(w.which,Which::Buggy);
        w.stand(start,heading,&ground);
        w.sky.hour=15.;
        w.sky.phase=0.15;
        app.drive(w);
        for tick in 1..=315 {
            let gas=if tick>60 {0.79} else {0.};
            let steer=if (160..215).contains(&tick) {0.64} else {0.};
            app.advance(f64::from(tick)/60.,&DeviceInput {triggers:[0.,gas],left:[steer,0.],..pad});
            let name=match tick { 150=>"gravel",205=>"turn",315=>"scrub",_=>continue };
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let w=app.driving().unwrap();
            let car=&w.car;
            let road=w.near.road([car.pos.x,car.pos.z]);
            assert_eq!(road.is_none(),tick==315);
            println!("{name} speed {:.1} road {road:?} loads {:?}",car.speed(),car.wheels.map(|wheel|wheel.load.round()));
            let mut scene=app.scene();
            let offset=if tick==205 { v3(3.64,0.93,4.76) } else { v3(-3.18,1.54,-5.31) };
            scene.camera.eye=car.floor()+car.att.rotate(offset);
            let ray=car.att.rotate(v3(0.,0.82,0.)-offset);
            scene.camera.att=Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
            scene.camera.fov_y=deg(29.);
            stage.draw(&scene);
            stage.picture(&scene).save(&format!("{dir}/{name}.png"));
        }
        return;
    }

    // Put the right-hand tyres over the shoulder cuts and film the same
    // upright at rest, under power and on the brakes.
    if args.get(3).is_some_and(|arg| arg == "patch") {
        use guns_app::{Land,wheels::highway};
        use guns_core::{Quat,v3};
        let mut w = Wheels::free_drive(&ground,None);
        for _ in 0..2 { w.change(&ground); }
        let roads = &ground.built().unwrap().roads;
        let spot = roads.nearest_drivable(highway::DEPARTURE,deg(165.),30.).unwrap();
        let (centre,heading) = roads.along(spot.way,20.);
        let (s,c) = heading.sin_cos();
        let off = roads.ways[spot.way].rumble_offset().unwrap() - 0.5*w.car.make.track;
        w.stand([centre[0]+c*off,centre[1]-s*off],heading,&ground);
        w.sky.hour = 15.;
        w.sky.phase = 0.15;
        app.drive(w);
        let mut buzz = 0_f64;
        for tick in 1..=190 {
            let triggers = match tick { 1..=60 => [0.,0.], 61..=165 => [0.,0.86], _ => [1.,0.] };
            app.advance(f64::from(tick)/60., &DeviceInput {triggers,..pad});
            let car = &app.driving().unwrap().car;
            buzz = buzz.max(car.wheels[1].vibration);
            let name = match tick { 60 => "rest", 128 => "shoulder", 190 => "brake", _ => continue };
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let car = &app.driving().unwrap().car;
            println!("{name} speed {:.1}, peak buzz {buzz:.2}, loads {:?}",car.speed(),car.wheels.map(|w| w.load.round()));
            let mut scene = app.scene();
            let offset = v3(3.48,0.65,2.76);
            scene.camera.eye = car.floor()+car.att.rotate(offset);
            let ray = car.att.rotate(v3(0.79,0.43,1.2)-offset);
            scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
            scene.camera.fov_y = deg(22.);
            stage.draw(&scene);
            stage.picture(&scene).save(&format!("{dir}/{name}.png"));
        }
        assert!(buzz>0.05);
        return;
    }

    // Matched production chase and walk-up views for the Kodiak asset review.
    if args.get(3).is_some_and(|arg| arg == "kodiak") {
        use guns_core::{Quat, V3};
        let full = args.get(4).is_some_and(|arg| arg == "full");
        let mut w = Wheels::free_drive(&ground, None);
        w.sky.hour = 16.;
        w.sky.phase = 0.15;
        app.drive(w);
        for tick in 1..=60 { app.advance(f64::from(tick) / 60., &pad); }
        snap(&mut stage, &mut app, "chase");
        let mut shots: Vec<(&str, f64, f64, f64, f64, f64)> = vec![
            ("quarter", 3.7, 1.58, -6.25, 0.98, -1.08),
            ("tail", -0.69, 1.22, -5.35, 0.98, -2.87),
        ];
        if full {
            shots.extend_from_slice(&[
                ("side", -7.2, 1.25, -0.35, 0.96, -0.35),
                ("front", 3.85, 1.50, 5.45, 0.88, 0.45),
                ("above", 2.05, 4.15, -4.60, 0.90, -1.55),
                ("under", 1.75, 0.34, -4.55, 0.46, -1.65),
            ]);
        }
        for (name, side, y, z, ty, tz) in shots {
            stage.show_life(&mut app);
            let car = &app.driving().unwrap().car;
            let eye = car.place(side, y, z);
            let target = car.place(0., ty, tz);
            let mut scene = app.scene();
            scene.camera = guns_render::Camera {
                eye, att: Quat::look(target - eye, V3::UP), fov_y: deg(38.), near: 0.08,
            };
            for _ in 0..2 { stage.draw(&scene); }
            stage.picture(&scene).save(&format!("{dir}/{name}.png"));
        }
        if full {
            // Weather, lighting, lamps, dirt/salt haze & snowfall checks!
            let states = [
                ("cloud", 14.0, 2.45, 0.25, false, false, ( 3.7, 1.58, -6.25), (0.98, -1.08)),
                ("dusk",  19.4, 0.15, 0.35, true,  false, ( 2.5, 1.45, -5.90), (0.96, -1.35)),
                ("night",  1.0, 0.15, 0.25, true,  true,  ( 3.2, 1.48,  5.30), (0.88,  0.35)),
                ("snow",  13.0, 7.45, 0.78, false, false, (-3.5, 1.62, -5.95), (0.98, -1.08)),
            ];
            for (name, hour, phase, wear, braking, front_lit, (sx, sy, sz), (ty, tz)) in states {
                let mut w = Wheels::free_drive(&ground, None);
                if name == "snow" {
                    // Place on high Turnagain Pass snow road so falling snow + wipers + salt haze are active!
                    w.stand([2054., -39128.], deg(180.), &ground);
                }
                w.sky.hour = hour;
                w.sky.phase = phase;
                w.wear = wear;
                app.drive(w);
                stage.clouds(&app.scene().weather);
                for tick in 1..=90 {
                    // Roll forward first so braking holds the stop lamps on without shifting into reverse!
                    let triggers = if braking {
                        if tick <= 55 { [0.0, 0.55] } else { [0.85, 0.0] }
                    } else {
                        [0.0, 0.0]
                    };
                    let left = if name == "dusk" { [-0.55, 0.0] } else { [0.0, 0.0] };
                    app.advance(f64::from(tick) / 60., &DeviceInput { triggers, left, ..pad });
                }
                stage.show_life(&mut app);
                let car = &app.driving().unwrap().car;
                let eye = car.place(sx, sy, sz);
                let target = car.place(0., ty, tz);
                let mut scene = app.scene();
                scene.camera = guns_render::Camera {
                    eye, att: Quat::look(target - eye, V3::UP), fov_y: deg(38.), near: 0.08,
                };
                for _ in 0..2 { stage.draw(&scene); }
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                // Also capture rear night view with brake + tail + plate lamps glowing!
                if front_lit {
                    let eye_r = car.place(-2.2, 1.40, -5.85);
                    let tgt_r = car.place(0., 0.96, -1.50);
                    scene.camera = guns_render::Camera {
                        eye: eye_r, att: Quat::look(tgt_r - eye_r, V3::UP), fov_y: deg(38.), near: 0.08,
                    };
                    for _ in 0..2 { stage.draw(&scene); }
                    stage.picture(&scene).save(&format!("{dir}/{name}-rear.png"));
                }
            }
        }
        return;
    }

    // Stay behind the vehicle when reverse would ordinarily turn the chase camera around.
    if args.get(3).is_some_and(|arg| arg == "lamps") {
        use guns_core::{Quat, v3};
        let mut w = Wheels::free_drive(&ground, None);
        let coupe=args.iter().skip(4).any(|arg|arg=="coupe");
        let tourer=args.iter().skip(4).any(|arg|arg=="tourer");
        let truck=args.iter().skip(4).any(|arg|arg=="truck");
        for _ in 0..if truck {0} else if coupe {4} else if tourer {1} else {2} { w.change(&ground); }
        assert_eq!(w.which, if truck {Which::Truck} else if coupe {Which::Coupe} else if tourer {Which::Tourer} else {Which::Rally});
        w.sky.hour = if args.iter().skip(4).any(|arg|arg=="night") { 1. } else { 15. };
        w.sky.phase = 0.15;
        app.drive(w);
        let mut off = [[0.;2];2];
        for tick in 1..=245 {
            let triggers = match tick { 1..=60 => [0.,0.], 61..=120 => [0.,0.76], _ => [1.,0.] };
            app.advance(f64::from(tick)/60., &DeviceInput { triggers, ..pad });
            let name = match tick { 60 => "idle", 132 => "stop", 245 => "back", _ => continue };
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let w = app.driving().unwrap();
            println!("{name} speed {:.1}, pressure {:.2}, reverse {}",w.car.speed(),w.car.pressure,w.hands.back);
            assert_eq!(w.hands.back, tick == 245);
            assert_eq!(w.car.pressure > 0.18, tick == 132);
            let mut scene = app.scene();
            let offset = if truck { v3(0.64,1.41,-6.65) } else { v3(1.48,1.32,-5.8) };
            scene.camera.eye = w.car.floor()+w.car.att.rotate(offset);
            let ray = w.car.att.rotate(v3(0.,0.71,-1.5)-offset);
            scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
            scene.camera.fov_y = deg(25.);
            stage.draw(&scene);
            let image = stage.picture(&scene);
            image.save(&format!("{dir}/{name}.png"));
            if truck {
                // Project the physical lenses so a broken material or an occluded
                // lamp fails even when the gearbox and brake inputs are correct.
                let (width,height) = (image.size.0 as usize,image.size.1 as usize);
                let sample = |point,channel: usize| {
                    let (x,y) = scene.camera.project(width as f64/height as f64,point).unwrap();
                    let cx = ((1.+x)*0.5*width as f64) as usize;
                    let cy = ((1.-y)*0.5*height as f64) as usize;
                    let r = (height/180).max(1);
                    assert!(cx>=r && cy>=r && cx+r<width && cy+r<height);
                    let mut total = 0.;
                    for row in cy-r..=cy+r {
                        for col in cx-r..=cx+r {
                            total += f64::from(image.rgba[4*(width*row+col)+channel]);
                        }
                    }
                    total / ((2*r+1).pow(2) as f64)
                };
                for (i,side) in [-1.,1.].into_iter().enumerate() {
                    let red = sample(w.car.place(side*0.949,0.89,-3.109),0);
                    let white = sample(w.car.place(side*0.885,0.821,-3.112),1);
                    if name=="idle" { off[i]=[red,white]; }
                    println!("{name} side {side} brake {red:.1} reverse {white:.1}");
                    assert_eq!(red>off[i][0]+35.,name=="stop","{name} brake {side}");
                    assert_eq!(white>off[i][1]+35.,name=="back","{name} reverse {side}");
                }
                // Same simulation tick as the lamp check. Look across the
                // loaded tyre at road level without advancing suspension.
                if args.iter().any(|arg| arg == "tyre") {
                    let axle = w.car.wheels[3].at;
                    scene.camera.eye = axle + w.car.att.rotate(v3(2.35,0.65,-1.85));
                    let ray = axle + w.car.att.up()*0.42 - scene.camera.eye;
                    scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                    scene.camera.fov_y = deg(24.);
                    stage.draw(&scene);
                    stage.picture(&scene).save(&format!("{dir}/tyre-{name}.png"));
                }
            }
        }
        return;
    }

    // Reproduce the seat view under power and through a turn without an attached camera.
    if args.get(3).is_some_and(|arg| arg == "cockpit") {
        let mut w = Wheels::free_drive(&ground, None);
        for _ in 0..2 { w.change(&ground); }
        assert_eq!(w.which, Which::Rally);
        w.sky.hour = if args.get(4).is_some_and(|arg| arg == "night") { 1. } else { 15. };
        w.sky.phase = 0.15;
        app.drive(w);
        for tick in 1..=265 {
            let press = if tick == 61 || tick == 226 { button::R3 } else { 0 };
            let gas = if tick > 60 { 0.72 } else { 0. };
            // Exercise the same right-stick look available to each tvOS player.
            let right = if (186..=225).contains(&tick) { [0.28,-0.18] } else { [0.; 2] };
            app.advance(f64::from(tick)/60., &DeviceInput {
                buttons: press, pressed: press, triggers: [0.,gas],
                left: [if (196..=225).contains(&tick) { 0.54 } else { 0. },0.], right, ..pad
            });
            if let Some(name) = match tick { 150 => Some("seat"), 185 => Some("shift"), 225 => Some("turn"), 265 => Some("chase"), _ => None } {
                let car = app.driving().unwrap();
                assert_eq!(car.inside, tick < 226);
                println!("{name} {:.1} m/s at {:.0} rpm", car.car.speed(), car.motor.revs*60.);
                snap(&mut stage, &mut app, name);
            }
        }
        return;
    }

    // Fixed focal length and sun for comparing bodywork in the actual landscape.
    if args.get(3).is_some_and(|arg| arg == "panels") {
        use guns_core::{Quat, v3};
        let mut w = Wheels::free_drive(&ground, None);
        let tourer = args.get(4).is_some_and(|arg| arg == "tourer");
        let seven = args.get(4).is_some_and(|arg| arg == "rally");
        let buggy = args.get(4).is_some_and(|arg| arg == "buggy");
        let coupe = args.get(4).is_some_and(|arg| arg == "coupe");
        let traffic = args.get(4).is_some_and(|arg| arg == "traffic");
        let passing = coupe && args.get(5).is_some_and(|arg|arg=="passing");
        let kart = args.get(4).is_some_and(|arg| arg == "kart");
        if kart {
            for _ in 0..5 { w.change(&ground); }
            assert_eq!(w.which,Which::Kart);
        } else if tourer {
            w.change(&ground);
            assert_eq!(w.which,Which::Tourer);
        } else if coupe {
            for _ in 0..4 { w.change(&ground); }
            assert_eq!(w.which,Which::Coupe);
        } else if buggy {
            for _ in 0..3 { w.change(&ground); }
            assert_eq!(w.which,Which::Buggy);
        } else if seven {
            for _ in 0..2 { w.change(&ground); }
            assert_eq!(w.which, Which::Rally);
        }
        w.sky.hour = if args.get(5).is_some_and(|arg| arg == "night") { 1. } else { 15. };
        w.sky.phase = 0.15;
        // A repeatable drop onto the same road. The eye stays put while
        // the four tyres go from hanging free to carrying the car again.
        if seven && args.get(5).is_some_and(|arg| arg == "drop") {
            let origin = w.car.floor();
            let turn = w.car.att;
            w.car.pos.y += 1.25;
            app.drive(w);
            for tick in 1..=90 {
                app.advance(f64::from(tick)/60.,&pad);
                let name = match tick { 4 => "clear", 21 => "falling", 90 => "settled", _ => continue };
                stage.cut(&mut app);
                stage.show_life(&mut app);
                let car = &app.driving().unwrap().car;
                let loads = car.wheels.iter().filter(|b| b.load > 0.).count();
                println!("{name}: {loads} loaded, gaps {:?}",car.wheels.map(|b| b.clearance));
                assert_eq!(loads,if tick == 90 { 4 } else { 0 });
                let mut scene = app.scene();
                let offset = v3(4.6,2.85,-5.7);
                scene.camera.eye = origin + turn.rotate(offset);
                let ray = turn.rotate(v3(0.,1.05,0.)-offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(32.);
                stage.draw(&scene);
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
            }
            return;
        }
        app.drive(w);
        for tick in 1..=60 { app.advance(f64::from(tick) / 60., &pad); }
        stage.cut(&mut app);
        stage.show_life(&mut app);
        // guns drive OUT 768x432 seward panels tail-sweep tv|mac
        // Magnify the actual detail switch. Hold the tail at the same
        // image size while backing across the threshold in life::prepare.
        if tail_sweep {
            let limit = match preset { Some("tv") => 28., Some("mac") => 52., _ => panic!("tail-sweep tv|mac") };
            let car = &app.driving().unwrap().car;
            let mut previous = Vec::new();
            for i in 0..12 {
                let distance = limit + (f64::from(i)-5.5)*0.12;
                let offset = v3(0.,1.65,-(distance*distance-1.65*1.65).sqrt());
                let mut scene = app.scene();
                scene.camera.eye = car.floor()+car.att.rotate(offset);
                let ray = car.att.rotate(v3(0.,0.87,-3.08)-offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = 2.*(0.87/ray.length()).atan();
                stage.draw(&scene);
                let image = stage.picture(&scene);
                image.save(&format!("{dir}/tail-{i:02}.png"));
                // Compare the painted gate, lamp stacks and bumper either
                // side of the switch. Exclude the moving background.
                if image.size == (768,432) && (i == 5 || i == 6) {
                    let crop: Vec<u8> = (136..366).flat_map(|y| {
                        &image.rgba[4*(y*768+134)..4*(y*768+634)]
                    }).copied().collect();
                    if i == 6 {
                        let delta: u64 = crop.iter().zip(&previous).map(|(a,b)| u64::from(a.abs_diff(*b))).sum();
                        let mean = delta as f64 / (500.*230.*3.);
                        println!("Tail switch mean RGB change {mean:.2}");
                        assert!(mean < 12., "pickup tail changes at {limit} m");
                    }
                    previous = crop;
                }
            }
            return;
        }
        // Check the number in both doors from the same eye height.
        // Neither winding nor mirrored coordinates may reverse the seven.
        if seven && args.get(5).is_some_and(|s|s=="doors") {
            let car = &app.driving().unwrap().car;
            for (name,h) in [("left",-1.),("right",1.)] {
                let mut scene = app.scene();
                let offset = v3(h*3.25,0.84,-0.038);
                scene.camera.eye = car.floor()+car.att.rotate(offset);
                let ray = car.att.rotate(v3(h*0.83,0.624,-0.038)-offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(26.);
                stage.draw(&scene);
                let image = stage.picture(&scene);
                image.save(&format!("{dir}/{name}.png"));
                let (width,height) = (size.0 as usize,size.1 as usize);
                let sample = |u:f64,y:f64| {
                    let p = car.place(h*0.83,y,-0.038+h*u);
                    let (x,y) = scene.camera.project(width as f64/height as f64,p).unwrap();
                    let x = ((1.+x)*0.5*width as f64) as usize;
                    let y = ((1.-y)*0.5*height as f64) as usize;
                    let mut green = 0.;
                    for j in y-2..=y+2 {
                        for i in x-2..=x+2 {
                            green += f64::from(image.rgba[4*(width*j+i)+1]);
                        }
                    }
                    green/25.
                };
                let ink = sample(0.064,0.671);
                let paper = sample(-0.10,0.671);
                println!("{name} ink {ink:.1} paper {paper:.1}");
                if size == (960,540) { assert!(paper > ink+25.); }
            }
            return;
        }
        // guns drive OUT 960x540 seward panels rally tail
        // Compare the same lenses on and off, then look across the
        // bumper at the rolled edge of the exhaust and recovery loop.
        let high_stop = seven && args.get(5).is_some_and(|arg| arg == "glass");
        if high_stop || (seven || kart) && args.get(5).is_some_and(|arg| arg == "tail") {
            let rear = if kart { v3(0.,0.48,-2.3) } else { v3(0.,0.86,-4.18) };
            let plate = if kart { v3(0.,0.28,-0.77) } else { v3(0.,0.57,-1.93) };
            let mut tick = 60;
            let mut off = [[0.;2];2];
            let mut dark = 0.;
            for (name,offset,aim,frames,triggers) in [
                ("rest",rear,plate,0,[0.,0.]),
                ("pipe",v3(-1.38,0.33,-3.02),v3(-0.37,0.33,-1.94),0,[0.,0.]),
                ("loop",v3(1.30,0.31,-2.95),v3(0.37,0.33,-1.94),0,[0.,0.]),
                ("reverse",rear,plate,5,[0.55,0.]),
                ("drive",rear,plate,35,[0.,0.84]),
                ("stop",rear,plate,7,[0.65,0.]),
                ("release",rear,plate,5,[0.,0.]),
            ] {
                if kart && matches!(name,"pipe"|"loop"|"reverse") { continue; }
                if high_stop && matches!(name,"pipe"|"loop") { continue; }
                let (offset,aim) = if high_stop { (v3(0.,1.96,-4.9),v3(0.,0.89,-1.76)) } else { (offset,aim) };
                for _ in 0..frames {
                    tick += 1;
                    app.advance(f64::from(tick)/60.,&DeviceInput { triggers, ..pad });
                }
                stage.show_life(&mut app);
                let w = app.driving().unwrap();
                let car = &w.car;
                println!("{name} pressure {:.3}, reverse {}, speed {:.2}",car.pressure,w.hands.back,car.speed());
                assert_eq!(w.hands.back,name=="reverse");
                assert_eq!(car.pressure>0.4,name=="stop");
                let mut scene = app.scene();
                scene.camera.eye = car.floor()+car.att.rotate(offset);
                let ray = car.att.rotate(aim-offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(29.);
                stage.draw(&scene);
                let image = stage.picture(&scene);
                image.save(&format!("{dir}/{name}.png"));
                if matches!(name,"pipe"|"loop") { continue; }
                // Sample the actual pixels on both sides. Pressure alone
                // cannot detect a lamp hidden behind a guard or a mask.
                let (width,height) = (image.size.0 as usize,image.size.1 as usize);
                let patch = |point,channel:usize| {
                    let (x,y) = scene.camera.project(width as f64/height as f64,point).unwrap();
                    let cx = ((1.+x)*0.5*width as f64) as usize;
                    let cy = ((1.-y)*0.5*height as f64) as usize;
                    let r = (height/70).max(1);
                    assert!(cx>=r && cy>=r && cx+r<width && cy+r<height);
                    let mut sum = 0.;
                    for row in cy-r..=cy+r {
                        for col in cx-r..=cx+r {
                            sum += f64::from(image.rgba[4*(width*row+col)+channel]);
                        }
                    }
                    sum / ((2*r+1)*(2*r+1)) as f64
                };
                if high_stop {
                    let red = patch(car.place(0.,1.294,-0.957),0);
                    if name == "rest" { dark = red; }
                    println!("{name} high stop {red:.1}");
                    assert_eq!(red > dark+35., name=="stop", "{name} high stop");
                }
                for (i,side) in [-1.,1.].into_iter().enumerate() {
                    let lens = if kart { car.place(side*0.375,0.173,-0.777) } else { car.place(side*0.468,0.78,-1.934) };
                    let red = patch(lens,0);
                    let white = if kart { 0. } else { patch(car.place(side*0.2505,0.78,-1.94),1) };
                    if name=="rest" { off[i] = [red,white]; }
                    println!("{name} side {side} red {red:.1} reverse {white:.1}");
                    assert_eq!(red>off[i][0]+45.,name=="stop","{name} side {side}");
                    assert_eq!(white>off[i][1]+45.,name=="reverse","{name} side {side}");
                }
            }
            return;
        }
        // guns drive OUT 960x540 seward panels rally wheels
        // See both brake assemblies behind the moving spokes. The hub
        // follows the simulated upright even on uneven ground.
        if (seven || coupe || tourer) && args.get(5).is_some_and(|arg| arg == "wheels") {
            use guns_render::guns_life::Shape;
            for (name,side,depth,ticks) in [("face",-1.,0.,0),("dish",1.,0.93,0),("rolling",-1.,0.,22)] {
                for tick in 61..=60+ticks {
                    app.advance(f64::from(tick)/60., &DeviceInput { triggers:[0.,0.72], ..pad });
                }
                stage.show_life(&mut app);
                let w = app.driving().unwrap();
                let car = &w.car;
                let hub = w.bodies().into_iter().filter(|b| b.shape == Shape::RallyCaliper)
                    .find(|b| { let d = car.att.unrotate(b.at-car.floor()); d.x*side>0. && d.z>0. })
                    .expect("front upright");
                let mut scene = app.scene();
                let offset = car.att.rotate(v3(1.42*side,0.17,depth));
                scene.camera.eye = hub.at + offset;
                let ray = -offset;
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(35.);
                stage.draw(&scene);
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                println!("{name} at {:.2} m/s",car.speed());
            }
            return;
        }
        // guns drive OUT 960x540 seward panels rally mirrors
        // Hold the driver's eye still and look at each mirror as a car
        // comes up the neighbouring lane, then leaves the field of view.
        if seven && args.get(5).is_some_and(|a| a=="mirrors") {
            use guns_render::guns_life::{Body,Shape};
            app.advance(61./60., &DeviceInput { pressed:button::R3, buttons:button::R3, ..pad });
            app.advance(62./60., &pad);
            assert!(app.driving().unwrap().inside);
            stage.cut(&mut app);
            for (side,hand) in [("left",-1.),("right",1.),("centre",0.)] {
                let mut baseline = Vec::new();
                for (name,z) in [("empty",None),("behind",Some(-9.)),("close",Some(-5.5)),("clear",None),("no-road",None)] {
                    stage.show_life(&mut app);
                    if name == "no-road" { stage.life().mirror_road = Default::default(); }
                    let car = &app.driving().unwrap().car;
                    if let Some(z) = z {
                        stage.life().show_also([Body {
                            shape:Shape::Car, at:car.floor()+car.att.rotate(v3(hand*3.45,0.,z-1.30)),
                            turn:car.att,tint:[0.78,0.035,0.014],scale:1.,pose:[0.,0.,0.,0.],vel:guns_core::V3::ZERO,
                        }],[]);
                    }
                    let mut scene = app.scene();
                    let lens = if hand == 0. { v3(-0.27,1.19,0.273) } else { v3(hand*0.925,1.013,0.468) };
                    let ray = car.floor()+car.att.rotate(lens)-scene.camera.eye;
                    scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                    scene.camera.fov_y = deg(if hand == 0. { 12. } else if hand < 0. { 13. } else { 8. });
                    stage.draw(&scene);
                    let image = stage.picture(&scene);
                    image.save(&format!("{dir}/{side}-{name}.png"));
                    let (w,h) = (image.size.0 as usize,image.size.1 as usize);
                    let glass: Vec<u8> = (h*36/100..h*64/100).flat_map(|y| {
                        &image.rgba[4*(y*w+w*42/100)..4*(y*w+w*58/100)]
                    }).copied().collect();
                    if baseline.is_empty() { baseline = glass; continue; }
                    let changed = glass.iter().zip(&baseline).filter(|(a,b)| a.abs_diff(**b)>8).count();
                    if w >= 960 && w*9 == h*16 {
                        if z.is_some() {
                            assert!(changed > glass.len()/20,"{side} mirror lost the {name} car");
                        } else if name == "no-road" {
                            assert!(changed > glass.len()/12,"{side} mirror lost the road");
                        } else {
                            assert!(changed < glass.len()/1000,"{side} mirror retained a departed car");
                        }
                    }
                    println!("{side} {name} changed {changed} of {} mirror channels",glass.len());
                }
            }
            return;
        }
        if passing {
            use guns_render::guns_life::{Body, Shape};
            // The other car stays outside the frame. Measure only the door
            // so a shadow cast on the road cannot pass as a reflection.
            let mut baseline: Vec<u8> = Vec::new();
            for (name, z) in [("empty", None), ("approach", Some(6.4)), ("alongside", Some(3.4)), ("clear", None)] {
                stage.show_life(&mut app);
                let car = &app.driving().unwrap().car;
                if let Some(z) = z {
                    stage.life().show_also([Body {
                        shape: Shape::Car, at: car.floor()+car.att.rotate(v3(3.65,0.,z+1.30)),
                        turn: car.att*Quat::from_axis_angle(guns_core::V3::UP,deg(180.)),
                        tint: [0.77,0.69,0.53], scale: 1., pose: [0.26,1.,0.,1.], vel: guns_core::V3::ZERO,
                    }], []);
                }
                let mut scene = app.scene();
                let offset = v3(3.68,1.30,-3.76);
                scene.camera.eye = car.floor() + car.att.rotate(offset);
                let ray = car.att.rotate(v3(0.6,0.793,0.) - offset);
                scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y = deg(23.);
                stage.draw(&scene);
                let image = stage.picture(&scene);
                image.save(&format!("{dir}/{name}.png"));
                let (w,h) = (image.size.0 as usize,image.size.1 as usize);
                let door: Vec<u8> = (h*54/100..h*74/100).flat_map(|y| {
                    &image.rgba[4*(y*w+w*42/100)..4*(y*w+w*64/100)]
                }).copied().collect();
                if baseline.is_empty() { baseline = door; } else {
                    let changed = door.iter().zip(&baseline).filter(|(a,b)| a.abs_diff(**b)>4).count();
                    println!("{name} changed {changed} of {} door channels",door.len());
                    // This crop is specific to the 16:9 comparison camera.
                    if w >= 960 && w*9 == h*16 {
                        if z.is_some() {
                            assert!(changed > door.len()/250, "missing reflection at {name}");
                        } else {
                            assert!(changed < door.len()/1000, "reflection remained after the lane cleared");
                        }
                    }
                }
            }
            return;
        }
        if seven || buggy || coupe || kart || tourer { snap(&mut stage, &mut app, "chase"); }
        let car = &app.driving().unwrap().car;
        if traffic {
            use guns_render::guns_life::{Body,Picture,Shape};
            stage.life().show(&Picture::default());
            stage.life().show_also([Body {
                shape: Shape::Car, at: car.floor()-car.att.forward()*1.30, turn: car.att,
                tint: [0.075,0.17,0.255], scale: 1., pose: [0.26,1.,0.,0.], vel: guns_core::V3::ZERO,
            }], []);
        }
        for (name, offset) in [
            ("bow", v3(-5.3, 1.53, 6.8)), ("stern", v3(4.9, 1.83, -7.1)),
            ("profile", v3(-8.65, 1.19, -0.2)), ("gate", v3(-0.4, 1.74, -6.6)),
        ] {
            let offset = if tourer && name=="gate" { offset*0.91 } else if kart { offset * (if name=="gate" { 0.44 } else { 0.36 }) } else if seven || coupe || traffic || tourer { offset * 0.73 } else if buggy { offset * 0.78 } else { offset };
            let mut scene = app.scene();
            scene.camera.eye = car.floor() + car.att.rotate(offset);
            let ray = car.att.rotate(if kart { v3(0.,0.51,0.) } else if seven || coupe || traffic || tourer { v3(0.,0.72,0.) } else { v3(0.,0.89,-0.22) } - offset);
            scene.camera.att = Quat::from_heading_pitch_bank(ray.heading(), ray.elevation(), 0.);
            scene.camera.fov_y = deg(27.);
            stage.draw(&scene);
            stage.picture(&scene).save(&format!("{dir}/{name}.png"));
            println!("{name}");
        }
        if seven || buggy || coupe || kart || tourer {
            for tick in 61..=150 {
                let press = if tick == 61 { button::R3 } else { 0 };
                app.advance(f64::from(tick)/60., &DeviceInput { pressed: press, buttons: press, triggers: [0.,0.72], ..pad });
            }
            assert!(app.driving().unwrap().inside);
            snap(&mut stage, &mut app, "seat");
        }
        return;
    }

    if args.get(3).is_some_and(|arg| arg == "grip") {
        for (i, name) in ["dry", "squall"].iter().enumerate() {
            let mut w = Wheels::free_drive(&ground, None);
            w.sky.phase = if i == 0 { 0.15 } else { 3.45 };
            w.sky.hour = 16.0;
            app.drive(w);
            for tick in 1..=270 {
                app.advance((i * 270 + tick) as f64 / 60., &DeviceInput { triggers: if tick > 255 { [1.,0.] } else { [0.,0.86] }, ..pad });
                if tick == 30 || tick == 255 || tick == 270 { snap(&mut stage, &mut app, &format!("{name}-{tick}")); }
                // guns drive OUT 960x540 seward grip reflections
                // Keep the vehicle, its actual red lenses and the sky fixed.
                // Switch only the projected rear light off and on.
                if tick == 270 && args.get(4).is_some_and(|a| a == "reflections") {
                    let lights = stage.life().road_lights.unwrap();
                    assert!(lights[0].unwrap().2[3]>0.9);
                    let scene = app.scene();
                    let mut dark = lights;
                    dark[0].as_mut().unwrap().2[3] = 0.;
                    stage.life().road_lights = Some(dark);
                    let off = stage.picture(&scene);
                    stage.life().road_lights = Some(lights);
                    let on = stage.picture(&scene);
                    off.save(&format!("{dir}/{name}-off.png"));
                    on.save(&format!("{dir}/{name}-on.png"));
                    let (width,height) = (size.0 as usize,size.1 as usize);
                    for side in 0..2 {
                        let mut red = 0;
                        for y in 4*height/5..height {
                            for x in side*width/2..(side+1)*width/2 {
                                let k = 4*(y*width+x);
                                let change = |c:usize| i16::from(on.rgba[k+c])-i16::from(off.rgba[k+c]);
                                if change(0)>12+change(1).abs() { red+=1; }
                            }
                        }
                        println!("{name} side {side} reflected {red} red pixels");
                        if size == (960,540) {
                            if i == 0 { assert!(red < 15); } else { assert!(red > 30); }
                        }
                    }
                }
            }
        }
        return;
    }

    if args.get(3).is_some_and(|arg| arg == "kart") {
        let mut w = Wheels::free_drive(&ground, None);
        for _ in 0..5 { w.change(&ground); }
        app.drive(w);
        for tick in 1..=150 {
            let press = if tick == 91 { button::R3 } else { 0 };
            app.advance(f64::from(tick) / 60., &DeviceInput { pressed: press, buttons: press, triggers: [0.,0.56], ..pad });
            if tick == 90 { snap(&mut stage, &mut app, "kart"); }
        }
        snap(&mut stage, &mut app, "kart-seat");
        return;
    }

    if args.get(3).is_some_and(|a| a == "cabin-mac" || a == "cabin-tv") {
        let mut vehicle = Wheels::new(Which::Truck, &ground);
        vehicle.inside = true;
        app.drive(vehicle);
        app.advance(0.02, &pad);
        while let Some(craft) = app.wants().or_else(|| app.wants_cab()) {
            let cf = guns_app::CraftAssets::read(craft, &assets).and_then(guns_app::CraftAssets::prepared).expect("pickup cab");
            stage.bring(&mut app, &cf);
        }
        snap(&mut stage, &mut app, &args[3]);
        return;
    }

    if args.get(3).is_some_and(|a| a == "pickup-cab") {
        let tag = if mac { "mac" } else { "tv" };
        let vehicle = Wheels::free_drive(&ground, None);
        app.drive(vehicle);
        let mut t = 0.0;
        let drive_input = DeviceInput { left: [0.14, 0.0], triggers: [0.0, 0.85], ..pad };
        for i in 0..160 {
            t += 1.0 / 60.0;
            let press = if i == 12 { button::R3 } else { 0 };
            app.advance(t, &DeviceInput { buttons: press, pressed: press, ..drive_input });
            while let Some(craft) = app.wants().or_else(|| app.wants_cab()) {
                let cf = guns_app::CraftAssets::read(craft, &assets).and_then(guns_app::CraftAssets::prepared).expect("pickup cab");
                stage.bring(&mut app, &cf);
            }
        }
        assert!(app.driving().is_some_and(|w| w.inside && !w.is_walking() && w.which == Which::Truck), "must be seated inside pickup");
        // Day seat driving.
        if let Some(w) = app.driving_mut() { w.sky.hour = 14.0; w.sky.phase = 0.15; }
        t += 1.0 / 60.0; app.advance(t, &drive_input);
        snap(&mut stage, &mut app, &format!("{tag}-day"));

        // Dusk seat.
        if let Some(w) = app.driving_mut() { w.sky.hour = 19.3; w.sky.phase = 0.15; }
        t += 1.0 / 60.0; app.advance(t, &drive_input);
        snap(&mut stage, &mut app, &format!("{tag}-dusk"));

        // Night seat.
        if let Some(w) = app.driving_mut() { w.sky.hour = 1.0; w.sky.phase = 0.15; }
        t += 1.0 / 60.0; app.advance(t, &drive_input);
        snap(&mut stage, &mut app, &format!("{tag}-night"));

        // Snowfall seat (wipers active, flakes outside).
        if let Some(w) = app.driving_mut() { w.sky.hour = 13.0; w.sky.phase = 7.45; }
        for _ in 0..36 {
            t += 1.0 / 60.0;
            app.advance(t, &drive_input);
        }
        snap(&mut stage, &mut app, &format!("{tag}-snow"));

        // Two players on one screen, each seated inside their own pickup.
        if let Some(w) = app.driving_mut() {
            w.sky.hour = 14.0;
            w.sky.phase = 0.15;
            w.add_second_player(&ground);
            if let Some(c) = w.companion_mut() {
                c.which = Which::Truck;
                c.inside = true;
            }
        }
        t += 1.0 / 60.0;
        let held = [
            guns_core::Held { id: 1, model: 1, input: drive_input },
            guns_core::Held { id: 2, model: 1, input: DeviceInput { left: [-0.22, 0.0], triggers: [0.0, 0.7], ..pad } },
        ];
        app.advance_all(t, &held);
        assert!(app.driving().is_some_and(|w| w.inside && w.companion().is_some_and(|c| c.inside && c.person().is_none() && c.which == Which::Truck)), "both must be seated in pickups");
        snap(&mut stage, &mut app, &format!("{tag}-split"));
        return;
    }
    // guns drive OUT 1920x1080 seward together
    if args.get(3).is_some_and(|a| matches!(a.as_str(), "training" | "mars" | "venus" | "moon" | "stars" | "gold" | "apart" | "garage" | "walkers" | "together"
        | "convoy" | "mountain" | "summit" | "shore" | "alyeska")) {
        app.set_far(true);
        let night = matches!(args[3].as_str(), "garage" | "apart" | "stars" | "mountain" | "summit" | "together") && args.get(4).is_some_and(|arg| arg == "night");
        if night {
            let mut w = Wheels::explore(&ground);
            w.sky.hour = 1.;
            w.sky.phase = 0.15;
            app.drive(w);
        } else {
            app.open_base();
        }
        let mut t = 0.0;
        let remote_join = args[3] == "together" && args.iter().any(|a| a == "remote-join");
        let mut sticks = |app: &mut App, n: usize, press: [u32; 2], movement: [[f32; 2]; 2], gas: [f32; 2], hold: u32| {
            for j in 0..n {
                t += 1.0 / 60.0;
                let held = [0, 1].map(|i| {
                    let b = if j == 0 { press[i] } else { 0 };
                    // A negative pedal asks for LT instead of RT.
                    let triggers = [(-gas[i]).max(0.), gas[i].max(0.)];
                    let mut input = DeviceInput { pads: if remote_join { 1 } else { 2 }, buttons: b | hold, pressed: b, left: movement[i], triggers, ..pad };
                    if remote_join && i == 1 {
                        input.device = Device::Remote as u32;
                        input.touching = guns_app::remote::TURNED;
                    }
                    guns_core::Held { id: (i + 1) as u32, model: 3, input }
                });
                app.advance_all(t, &held);
            }
        };
        let mut frame = |app: &mut App, n, press, movement: [f32; 2], gas, hold| {
            sticks(app, n, press, movement.map(|y| [0., y]), gas, hold)
        };
        let mut step = |app: &mut App, n, press, movement| frame(app, n, press, movement, [0.0; 2], 0);
        step(&mut app, 10, [button::L3, 0], [0.0; 2]);
        let entry = args[3]=="together" && args.iter().any(|a|a=="base-entry");
        if entry {
            assert_eq!(app.panes(),1);
            snap(&mut stage,&mut app,"join");
        }
        step(&mut app, 20, [0, if remote_join { button::CLICK } else { button::A }], [0.0; 2]);
        assert_eq!(app.panes(), 2);
        if entry {
            let w = app.driving().unwrap();
            assert!(w.is_walking() && w.companion().unwrap().person().is_some());
            snap(&mut stage,&mut app,"both");
            step(&mut app,15,[button::A,if remote_join {button::CLICK} else {button::A}],[0.;2]);
            let w = app.driving().unwrap();
            assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
            snap(&mut stage,&mut app,"cars");
            if !remote_join {
                for key in [button::DOWN,button::UP,button::UP,button::UP,button::UP] {
                    step(&mut app,5,[key,0],[0.;2]);
                }
                snap(&mut stage,&mut app,"games");
                step(&mut app,5,[button::A,0],[0.;2]);
                assert_eq!(app.driving().unwrap().invitation(),Some((0,Go::Marines)));
                snap(&mut stage,&mut app,"invite");
            }
            return;
        }
        if remote_join {
            for press in [[0,button::CLICK],[0,button::PLAY_PAUSE],[button::Y,0],[button::A,0]] {
                step(&mut app,12,press,[0.;2]);
            }
            assert_eq!(app.driving().unwrap().invitation(),Some((0,Go::Drive)));
            snap(&mut stage,&mut app,"remote-invite");
            let parked = app.driving().unwrap().positions()[1];
            step(&mut app,12,[0,button::LEFT],[0.;2]);
            let w = app.driving().unwrap();
            assert_eq!(w.invitation(),None);
            assert!(w.companion().unwrap().person().is_none());
            assert!((w.positions()[1]-parked).flat().length() < 0.3);
            snap(&mut stage,&mut app,"remote-pass");
            for key in [button::Y,button::A] { step(&mut app,12,[key,0],[0.;2]); }
            step(&mut app,12,[0,button::DOWN],[0.;2]);
            assert_eq!(app.driving().unwrap().pass_arrivals(),Some([false;2]));
            snap(&mut stage,&mut app,"remote-joined");
            return;
        }
        if args[3] == "together" && args.iter().any(|a|a=="reserved") {
            step(&mut app, 12, [0, button::A], [0.; 2]);
            let w = app.driving().unwrap();
            let to_car = (w.companion().unwrap().car.pos - w.person().unwrap().pos).flat();
            let dir = to_car / to_car.length();
            let stick = [dir.dot(w.car.att.right()) as f32, dir.dot(w.car.att.forward()) as f32];
            for j in 0..180 {
                let w = app.driving().unwrap();
                let dist = (w.companion().unwrap().car.pos - w.person().unwrap().pos).flat().length();
                if dist < 2.1 { break }
                assert!(j < 179, "did not reach partner car: {dist} m, stick {stick:?}");
                sticks(&mut app, 1, [0; 2], [stick, [0.; 2]], [0.; 2], 0);
            }
            let mut press = |app: &mut App, key| sticks(app, 20, [key, 0], [[0.; 2]; 2], [0.; 2], 0);
            press(&mut app,button::A);
            assert!(app.driving().unwrap().is_walking());
            snap(&mut stage,&mut app,"reserved");
            press(&mut app,button::LB);
            assert!(!app.driving().unwrap().is_walking());
            snap(&mut stage,&mut app,"own");
            return;
        }
        if args[3] == "together" && args.iter().any(|a|a=="matching") {
            step(&mut app,40,[button::A;2],[0.;2]);
            for key in [button::DOWN,button::Y] {step(&mut app,8,[key;2],[0.;2]);}
            step(&mut app,10,[button::A,0],[0.;2]);
            assert_eq!(app.driving().unwrap().invitation(),Some((0,Go::Drive)));
            snap(&mut stage,&mut app,"confirm");
            step(&mut app,20,[0,button::A],[0.;2]);
            assert_eq!(app.driving().unwrap().pass_arrivals(),Some([false;2]));
            snap(&mut stage,&mut app,"climb");
            return;
        }
        if args[3] == "stars" {
            for key in [button::X,button::UP,button::UP,button::A] { step(&mut app,6,[key,0],[0.;2]); }
            step(&mut app,12,[0,button::A],[0.;2]);
            snap(&mut stage, &mut app, "grid");
            let mut stars = 0;
            for _ in 0..180 {
                frame(&mut app,6,[0;2],[0.;2],[1.,0.96],0);
                let now = app.driving().unwrap().kart_stars();
                if now != stars {
                    assert_eq!(now,stars+1);
                    stars = now;
                    snap(&mut stage, &mut app, &format!("gate-{stars}"));
                    if night && stars == 1 {
                        for (name, pedals) in [("brake-1",[-1.,1.]), ("brake-2",[1.,-1.])] {
                            frame(&mut app,12,[0;2],[0.;2],pedals,0);
                            snap(&mut stage, &mut app, name);
                        }
                    }
                }
                if app.driving().unwrap().sprint_times().iter().all(Option::is_some) { break; }
            }
            assert_eq!(stars,3);
            return;
        }
        snap(&mut stage, &mut app, "walk");
        if let Some((index,world))=["moon","mars","venus","training"].iter().position(|s|*s==args[3])
            .map(|n|(n,[Go::Lunar,Go::Mars,Go::Venus,Go::Astronaut][n])) {
            for _ in 0..6+index {step(&mut app,6,[0,button::X],[0.;2]);}
            snap(&mut stage,&mut app,"games");
            step(&mut app,8,[0,button::A],[0.;2]);
            assert_eq!(app.driving().unwrap().invitation(),Some((1,world)));
            step(&mut app,120,[button::A,0],[0.;2]);
            snap(&mut stage,&mut app,"descent");
            step(&mut app,540,[0;2],[0.;2]);
            snap(&mut stage,&mut app,"landing");
            step(&mut app,650,[0;2],[0.;2]);
            assert!(app.moon().unwrap().on_surface());
            snap(&mut stage,&mut app,"rovers");
            step(&mut app,8,[0,button::MENU],[0.;2]);
            step(&mut app,8,[0;2],[0.;2]);
            // The page opens on RESUME; leaving is one line of settings now, with the seats.
            assert_eq!(guns_app::Told::down_to(&app.told(),"resume"),0);
            assert!(app.way("leave").len() > 1, "{:?}", app.menu_kept());
            snap(&mut stage,&mut app,"rover-pause");
            step(&mut app,8,[0,button::MENU],[0.;2]);
            frame(&mut app,10,[button::Y,0],[0.;2],[0.;2],0);
            snap(&mut stage,&mut app,"pulse");
            frame(&mut app,18,[0;2],[0.;2],[0.;2],0);
            snap(&mut stage,&mut app,"hop");
            frame(&mut app,340,[0;2],[0.;2],[0.;2],0);
            for (n,hold,name) in [(460,button::X,"plain"),(1000,button::X,"rocks"),(54,button::A,"core"),
                (40,button::A,"sample"),(10,0,"loaded"),(710,button::X,"home"),(1100,button::X,"dock"),(90,button::A,"lab")] {
                let call=if world==Go::Mars && name=="core" {button::LB}else{0};
                frame(&mut app,n,[call;2],[0.;2],[0.;2],hold);
                snap(&mut stage,&mut app,name);
            }
            assert_eq!(app.moon().unwrap().samples(),2);
            // Go straight from unloading to reverse, with no idle frame.
            let dock=app.moon().unwrap().positions();
            frame(&mut app,260,[0;2],[0.;2],[-1.,0.],0);
            let before=app.moon().unwrap().positions();
            assert!((before[0]-dock[0]).flat().length()>9.);
            frame(&mut app,10,[button::Y,0],[0.;2],[0.;2],0);
            let after=app.moon().unwrap().positions();
            assert!(after[0].y>before[0].y+0.05 && after[1]==before[1]);
            snap(&mut stage,&mut app,"boost");
            return;
        }
        if args[3] == "gold" {
            for _ in 0..10 { step(&mut app, 5, [0, button::X], [0.; 2]); }
            snap(&mut stage, &mut app, "games");
            step(&mut app, 5, [0, button::A], [0.; 2]);
            step(&mut app, 5, [button::A, 0], [0.; 2]);
            let mut shot = |app: &mut App, name: &str| {
                stage.settle_space(app);
                stage.picture_of(app).save(&format!("{dir}/{name}.png"));
            };
            assert!(app.space().unwrap().is_gold_run());
            shot(&mut app, "pockets");
            let mut loaded = false;
            for tick in 0..900 {
                let mine = app.space().unwrap();
                let range = (mine.pods[0].ship.pos - mine.objective_for(0).0).length();
                let ahead = if loaded { -0.38 } else if tick >= 30 && range > 24. { 0.27 } else { 0. };
                let cut = f32::from((6..30).contains(&tick));
                frame(&mut app, 1, [0; 2], [ahead; 2], [cut; 2], 0);
                if tick == 18 { shot(&mut app, "cut"); }
                if !loaded && app.space().unwrap().pods.iter().all(|p| p.cargo_ore == 6) {
                    loaded = true;
                    shot(&mut app, "loaded");
                }
                if app.space().unwrap().banked_ore == 12 {
                    shot(&mut app, "delivered");
                    frame(&mut app, 8, [0, button::MENU], [0.; 2], [0.; 2], 0);
                    assert_eq!(app.page(), guns_app::Page::Paused);
                    shot(&mut app, "paused");
                    return;
                }
            }
            panic!("two holds did not reach the bay");
        }
        if args[3] == "apart" {
            step(&mut app, 420, [0;2], [1.,0.]);
            step(&mut app, 40, [0;2], [0.;2]);
            let separated = |app: &App| {
                let pos = app.driving().unwrap().positions();
                (pos[0]-pos[1]).flat().length() >= 15.
            };
            assert!(separated(&app), "{:?}", app.driving().unwrap().positions());
            snap(&mut stage, &mut app, "apart");
            if args.iter().any(|a| a == "foot-meet") {
                let before = app.driving().unwrap().positions();
                step(&mut app,24,[0,button::X],[0.;2]);
                snap(&mut stage,&mut app,"walk-list");
                step(&mut app,24,[0,button::RB],[0.;2]);
                let w = app.driving().unwrap();
                assert!(w.is_walking() && w.companion().unwrap().person().is_some());
                let after = w.positions();
                assert!((after[0]-before[0]).length()<0.1 && (after[0]-after[1]).flat().length()<4.5);
                snap(&mut stage,&mut app,"walk-together");
                step(&mut app,30,[0,button::LB],[0.;2]);
                assert!(separated(&app));
                snap(&mut stage,&mut app,"own-car");
                return;
            }
            step(&mut app, 30, [0,button::LB], [0.;2]);
            snap(&mut stage, &mut app, "mixed");
            step(&mut app, 90, [0,button::UP], [0.;2]);
            let w = app.driving().unwrap();
            assert!(w.is_walking() && w.wingman().is_some());
            snap(&mut stage, &mut app, "walker-jet");
            step(&mut app, 30, [0,button::UP], [0.;2]);
            let w = app.driving().unwrap();
            assert!(w.is_walking() && w.companion().is_some_and(|c| c.person().is_none()));
            snap(&mut stage, &mut app, "jet-return");
            step(&mut app, 30, [button::LB,0], [0.;2]);
            step(&mut app, 30, [button::R3;2], [0.;2]);
            frame(&mut app, 360, [0;2], [0.;2], [0.85,0.], 0);
            // The handbrake can still be sliding after four seconds on the apron.
            for _ in 0..120 {
                frame(&mut app,6,[0;2],[0.;2],[0.;2],button::RB);
                if app.driving().unwrap().car.vel.length()<0.25 { break }
            }
            assert!(app.driving().unwrap().car.vel.length()<0.25);
            assert!(separated(&app), "{:?}", app.driving().unwrap().positions());
            snap(&mut stage, &mut app, "parked");
            if args.iter().any(|a| a == "regroup") {
                let old = app.driving().unwrap().positions();
                frame(&mut app,24,[0,button::DOWN],[0.;2],[0.;2],0);
                snap(&mut stage,&mut app,"catch-up");
                frame(&mut app,36,[0,button::X],[0.;2],[0.;2],0);
                let new = app.driving().unwrap().positions();
                assert!((new[0]-old[0]).length()<0.5 && (new[1]-old[1]).length()>1. && !separated(&app),"{old:?} -> {new:?}");
                snap(&mut stage,&mut app,"together");
            }
            return;
        }
        if args[3] == "garage" {
            if night {
                step(&mut app, 45, [button::A, 0], [0.; 2]);
                snap(&mut stage, &mut app, "mixed");
                step(&mut app, 30, [0, button::A], [0.; 2]);
            } else {
                step(&mut app, 45, [button::A; 2], [0.; 2]);
            }
            step(&mut app, 30, [0, button::Y], [0.; 2]);
            let w = app.driving().unwrap();
            assert_eq!([w.which, w.companion().unwrap().which], [Which::Truck, Which::Rally]);
            if !night { snap(&mut stage, &mut app, "outside"); }
            for (press, name) in [([0, button::R3], "guest"), ([button::R3, 0], "cabins"),
                                  ([0, button::R3], "host")] {
                step(&mut app, 30, press, [0.; 2]);
                if !night || name == "cabins" { snap(&mut stage, &mut app, name); }
            }
            frame(&mut app, 120, [0,button::R3], [0.;2], [0.55,0.82], 0);
            let w = app.driving().unwrap();
            assert!(w.inside && w.companion().unwrap().inside);
            assert!(w.car.speed() > 1. && w.companion().unwrap().car.speed() > 1.);
            snap(&mut stage, &mut app, "driving");
            return;
        }
        if args[3] == "walkers" {
            use guns_core::{Quat, V3, v3};
            step(&mut app, 105, [0; 2], [1., 0.]);
            snap(&mut stage, &mut app, "run");
            step(&mut app, 61, [0; 2], [0., 0.72]);
            snap(&mut stage, &mut app, "swap");
            step(&mut app, 115, [0; 2], [1., 0.]);
            step(&mut app, 80, [0; 2], [0.; 2]);
            // Restore the full target aspect for single-camera wardrobe checks.
            stage.split(1);
            // Same camera angle and framing either side of the real LOD cut.
            // A long lens makes it possible to inspect the distant shape.
            let cut = f64::from(guns_render::life::explorer_distance(mac));
            eprintln!("Walkers on {} at {} m", stage.device_name(), cut);
            let back = v3(1.08,0.43,-2.95);
            let front = v3(-1.46,0.43,2.88);
            for (name, offset) in [("pack",back), ("face",front),
                ("near-back",back.unit()*(cut-0.5)), ("far-back",back.unit()*(cut+0.5)),
                ("near-front",front.unit()*(cut-0.5)), ("far-front",front.unit()*(cut+0.5))] {
                stage.show_life(&mut app);
                let walker = app.driving().unwrap().person().unwrap();
                let aim = walker.pos + V3::UP*0.96;
                let eye = aim + Quat::from_heading_pitch_bank(walker.heading, 0., 0.).rotate(offset);
                assert_eq!((eye-walker.pos).length() > cut, name.starts_with("far"));
                let mut scene = app.scene();
                scene.camera = guns_render::Camera {
                    eye, att: Quat::look(aim-eye, V3::UP), fov_y: 2.*(1.07/offset.length()).atan(), near: 0.08,
                };
                for _ in 0..2 { stage.draw(&scene); }
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
            }
            return;
        }
        if args[3] == "alyeska" {
            use guns_app::wheels::explore::MapView;
            let mut press = |app: &mut App, buttons| step(app, 12, buttons, [0.; 2]);
            press(&mut app, [button::A, 0]);
            // Seating the driver loads the springs. Compare the same stationary
            // pose at departure and return, and check horizontal drift immediately.
            let seated = app.driving().unwrap().positions();
            for _ in 0..10 { press(&mut app, [0; 2]); }
            let parked = app.driving().unwrap().positions();
            assert!((parked[0]-seated[0]).flat().length() < 0.01);
            assert_eq!(parked[1], seated[1]);
            for _ in 0..2 {
                if app.driving().unwrap().explore.map_view != MapView::Full { press(&mut app, [button::UP, 0]); }
            }
            press(&mut app, [button::LB, 0]);
            press(&mut app, [button::A; 2]);
            assert!(!app.in_resort());
            snap(&mut stage, &mut app, "ask");
            press(&mut app, [0, button::A]);
            assert!(app.in_resort() && app.panes() == 2);
            press(&mut app, [0, button::RIGHT]);
            let frozen = app.driving().unwrap().positions();
            snap(&mut stage, &mut app, "gear");
            press(&mut app, [button::A, 0]);
            press(&mut app, [0, button::A]);
            step(&mut app, 180, [0; 2], [0.; 2]);
            snap(&mut stage, &mut app, "ride");
            step(&mut app, 12, [0, button::Y], [0.; 2]);
            snap(&mut stage, &mut app, "board-helmet");
            step(&mut app, 12, [button::Y; 2], [0.; 2]);
            snap(&mut stage, &mut app, "ski-helmet");
            step(&mut app, 12, [0, button::MENU], [0.; 2]);
            assert_eq!(app.page(), guns_app::Page::Paused);
            snap(&mut stage, &mut app, "paused");
            step(&mut app, 12, [0, button::A], [0.; 2]);
            assert_eq!(app.page(), guns_app::Page::Flying);
            assert_eq!(app.driving().unwrap().positions(), frozen, "the parked pair moved on the hill");
            step(&mut app, 12, [0, button::B], [0.; 2]);
            assert!(!app.in_resort() && app.panes() == 2);
            let after = app.driving().unwrap().positions();
            assert!((after[0] - seated[0]).flat().length() < 0.01);
            assert!((after[0] - parked[0]).length() < 0.01, "parked {parked:?}, on hill {frozen:?}, after {after:?}");
            assert_eq!(after[1], parked[1]);
            assert_eq!([app.place_of(1), app.place_of(2)], [Some(0), Some(1)]);
            snap(&mut stage, &mut app, "returned");
            return;
        }
        if args[3] == "shore" {
            use guns_app::wheels::explore::MapView;
            step(&mut app, 12, [button::A, 0], [0.0; 2]);
            let start = app.driving().unwrap().positions();
            for _ in 0..2 {
                if app.driving().unwrap().explore.map_view != MapView::Full {
                    step(&mut app, 12, [button::UP, 0], [0.0; 2]);
                }
            }
            for _ in 0..2 { step(&mut app, 12, [button::LB, 0], [0.0; 2]); }
            step(&mut app, 12, [button::A, 0], [0.0; 2]);
            assert!(app.driving().unwrap().cutaway());
            assert_eq!(app.driving().unwrap().positions()[1], start[1]);
            step(&mut app, 90, [button::DOWN, 0], [0.0, 1.0]);
            step(&mut app, 45, [0; 2], [0.0; 2]);
            let moved = app.driving().unwrap().positions()[1];
            assert!((moved - start[1]).length() > 1.0);
            snap(&mut stage, &mut app, "underwater");
            step(&mut app, 12, [0, button::X], [0.0; 2]);
            step(&mut app, 12, [0, button::A], [0.0; 2]);
            step(&mut app, 12, [button::A, 0], [0.0; 2]);
            assert_eq!(app.driving().unwrap().invitation(), Some((1, Go::AirRace)));
            snap(&mut stage, &mut app, "shore-offer");
            step(&mut app, 12, [button::Y, 0], [0.0; 2]);
            step(&mut app, 12, [button::A, 0], [0.0; 2]);
            let w = app.driving().unwrap();
            assert!(w.is_walking() && w.companion().unwrap().person().is_some());
            assert_eq!(w.positions()[1], moved);
            snap(&mut stage, &mut app, "ashore");
            return;
        }
        if args[3] == "summit" {
            use guns_app::course::{self,Course};
            let line = Course::lay(&course::find("hatcher-pass").unwrap(),&ground).unwrap().line;
            let mut w = app.driving().unwrap().mountain_drive(&ground,line.length()-44.).unwrap();
            if night { w.sky.hour = 1.; w.sky.phase = 0.15; }
            app.drive(w);
            let flyover = args.iter().any(|a| a=="flyover");
            for (seat,name) in ["first","together"].into_iter().enumerate() {
                for _ in 0..60 {
                    let mut gas = [0.;2];
                    gas[seat] = 0.8;
                    frame(&mut app,5,[0;2],[0.;2],gas,0);
                    if app.driving().unwrap().pass_arrivals().unwrap()[seat] { break }
                }
                let w = app.driving().unwrap();
                assert_eq!(w.pass_arrivals(),Some([true,seat==1]));
                assert_eq!(w.road_distances().map(|d| d.is_none()),[true,seat==1]);
                snap(&mut stage,&mut app,name);
                if flyover && seat == 0 {
                    frame(&mut app,12,[0,button::B],[0.;2],[0.;2],0);
                    assert_eq!(app.driving().unwrap().pilot_seat(),Some(1));
                    snap(&mut stage,&mut app,"driver-finished");
                    frame(&mut app,12,[0,button::UP],[0.;2],[0.;2],0);
                    for _ in 0..120 {
                        if app.driving().unwrap().car.vel.length() < 0.25 { break }
                        frame(&mut app,6,[0;2],[0.;2],[0.;2],button::RB);
                    }
                    frame(&mut app,12,[button::B,0],[0.;2],[0.;2],0);
                    assert_eq!(app.driving().unwrap().pilot_seat(),Some(0));
                    snap(&mut stage,&mut app,"guest-climb");
                }
            }
            if flyover {
                frame(&mut app,12,[button::UP,0],[0.;2],[0.;2],0);
                let w = app.driving().unwrap();
                assert!(w.wingman().is_none());
                assert_eq!(w.pass_arrivals(),Some([true;2]));
                snap(&mut stage,&mut app,"returned");
            }
            if args.iter().any(|a| a=="downhill") {
                frame(&mut app,540,[0;2],[0.;2],[0.;2],button::RB);
                assert_eq!(app.driving().unwrap().pass_arrivals(),None);
                frame(&mut app,12,[0,button::DOWN],[0.;2],[0.;2],0);
                snap(&mut stage,&mut app,"choose-downhill");
                frame(&mut app,12,[0,button::A],[0.;2],[0.;2],0);
                assert_eq!(app.driving().unwrap().invitation(),Some((1,Go::Drive)));
                snap(&mut stage,&mut app,"invite-downhill");
                frame(&mut app,12,[button::DOWN,0],[0.;2],[0.;2],0);
                let w = app.driving().unwrap();
                assert_eq!(w.pass_arrivals(),Some([false;2]));
                let start = w.road_distances();
                frame(&mut app,110,[0;2],[0.;2],[0.8;2],0);
                let after = app.driving().unwrap().road_distances();
                for i in 0..2 { assert!(after[i].unwrap()<start[i].unwrap()-1.); }
                snap(&mut stage,&mut app,"downhill");
            }
            return;
        }
        if args[3] == "mountain" {
            if args.iter().any(|a| a == "braking") {
                step(&mut app,60,[0,button::A],[0.;2]);
                frame(&mut app,55,[0;2],[0.;2],[0.,-1.],0);
                frame(&mut app,20,[button::Y,0],[0.;2],[0.,-1.],0);
                frame(&mut app,15,[button::A,0],[0.;2],[0.,-1.],0);
                let w = app.driving().unwrap();
                assert_eq!(w.invitation(),Some((0,Go::Drive)));
                assert!(w.companion().unwrap().car.speed() < -1.);
                snap(&mut stage,&mut app,"reverse");
                frame(&mut app,240,[0;2],[0.;2],[0.,1.],0);
                assert!(app.driving().unwrap().companion().unwrap().car.vel.length()<0.6);
                snap(&mut stage,&mut app,"stopped");
                frame(&mut app,60,[0,button::DOWN],[0.;2],[0.,1.],0);
                let w = app.driving().unwrap();
                assert_eq!(w.pass_arrivals(),Some([false;2]));
                assert_eq!(w.pad_hint(1),Some("RELEASE CONTROLS"));
                snap(&mut stage,&mut app,"joined");
                return;
            }
            // P2 parks a rally car and invites P1 on foot. P1 passes, then
            // gets in their own car to accept a second invitation with Down.
            let parked = args.iter().skip(4).any(|a| a == "parked");
            if parked {
                for key in [button::A, button::Y, button::DOWN, button::Y] {
                    step(&mut app,12,[0,key],[0.;2]);
                }
                snap(&mut stage,&mut app,"choose-pass");
                step(&mut app,12,[0,button::A],[0.;2]);
                assert_eq!(app.driving().unwrap().invitation(),Some((1,Go::Drive)));
                snap(&mut stage,&mut app,"invite-walker");
                step(&mut app,12,[button::B,0],[0.;2]);
                assert_eq!(app.driving().unwrap().invitation(),None);
                step(&mut app,12,[button::A,0],[0.;2]);
                step(&mut app,12,[0,button::DOWN],[0.;2]);
            }
            let start = app.driving().unwrap().positions();
            step(&mut app, 12, [0, button::Y], [0.0; 2]);
            step(&mut app, 12, [0, button::A], [0.0; 2]);
            assert_eq!(app.driving().unwrap().invitation(), Some((1, Go::Drive)));
            snap(&mut stage, &mut app, "climb-invite");
            let join = if parked { button::DOWN } else { button::A };
            step(&mut app, 12, [join, 0], [0.0; 2]);
            let w = app.driving().unwrap();
            assert_eq!([w.which, w.companion().unwrap().which], [Which::Buggy; 2]);
            let at = w.positions();
            println!("Hatcher Pass: {:.0} metres to drive", w.road_distance().unwrap());
            assert_eq!(w.road_lead(),None);
            if args.iter().any(|a| a=="meet") {
                frame(&mut app,155,[0;2],[0.;2],[0.95,0.],0);
                frame(&mut app,160,[0;2],[0.;2],[0.;2],button::RB);
                let w = app.driving().unwrap();
                assert!(w.road_lead().is_some_and(|gap|gap>=25));
                let parked = w.positions();
                snap(&mut stage,&mut app,"apart");
                for (key,name) in [(button::A,"walking"),(button::X,"on-foot"),(button::RB,"walkers"),
                    (button::LB,"parked"),(button::DOWN,"meet"),(button::X,"together")] {
                    frame(&mut app,12,[0,key],[0.;2],[0.;2],0);
                    let w = app.driving().unwrap();
                    assert!((w.positions()[0]-parked[0]).flat().length()<0.3);
                    if key==button::RB {
                        let guest = w.companion().unwrap();
                        assert!((guest.person().unwrap().pos-parked[0]).flat().length()<5.);
                        assert!((guest.car.pos-parked[1]).flat().length()<0.2);
                    }
                    if !name.is_empty() { snap(&mut stage,&mut app,name); }
                }
                let cars = app.driving().unwrap().positions();
                assert!((8.5..18.5).contains(&(cars[1]-cars[0]).flat().length()));
                return;
            }
            if args.iter().any(|a| a=="flyover") {
                let routes = w.road_distances();
                snap(&mut stage,&mut app,"buggies");
                for (keys,name,air) in [
                    ([0,button::B],"flyover",[false,true]),
                    ([button::B,0],"formation",[true,true]),
                    ([0,button::UP],"guest-back",[true,false]),
                    ([button::UP,0],"both-back",[false,false]),
                ] {
                    step(&mut app,42,keys,[0.;2]);
                    let w = app.driving().unwrap();
                    assert_eq!([0,1].map(|i|w.jet_for(i).is_some()),air);
                    assert_eq!(w.pass_arrivals(),Some([false;2]));
                    for i in 0..2 {
                        assert!((w.road_distances()[i].unwrap()-routes[i].unwrap()).abs()<1.);
                        if !air[i] { assert!((w.positions()[i]-at[i]).length()<1.); }
                    }
                    snap(&mut stage,&mut app,name);
                }
                return;
            }
            if args.iter().any(|a| a=="detour") {
                for key in [button::DOWN,button::UP,button::UP] { step(&mut app,8,[key,0],[0.;2]); }
                snap(&mut stage,&mut app,"pass-games");
                step(&mut app,8,[button::A,0],[0.;2]);
                assert_eq!(app.driving().unwrap().invitation(),Some((0,Go::KartSprint)));
                snap(&mut stage,&mut app,"kart-invite");
                step(&mut app,12,[0,button::DOWN],[0.;2]);
                assert_eq!(app.driving().unwrap().which,Which::Kart);
                snap(&mut stage,&mut app,"kart-detour");
                step(&mut app,12,[0,button::MENU],[0.;2]);
                // The way back to the pass stands where the main menu does: the ring and the middle reach it.
                let way = app.way("end");
                for s in &way[..way.len() - 1] { step(&mut app,12,[0,if s.is_choose() {button::A} else {s.button()}],[0.;2]); }
                assert!(app.told().iter().any(|r| r.lit && r.name=="end" && r.says=="BACK TO HATCHER PASS"), "{:?}", app.told());
                snap(&mut stage,&mut app,"return-to-pass");
                step(&mut app,12,[0,button::A],[0.;2]);
                let resumed = app.driving().unwrap();
                assert_eq!(resumed.pass_arrivals(),Some([false;2]));
                assert_eq!(resumed.which,Which::Buggy);
                let positions = resumed.positions();
                assert_eq!(positions.len(),2);
                assert!(positions.iter().zip(&at).all(|(now,then)| (*now-*then).length()<1.));
                snap(&mut stage,&mut app,"resumed");
            }
            frame(&mut app, 100, [0; 2], [0.0; 2], [0.95, 0.82], 0);
            let moved = app.driving().unwrap().positions();
            for i in 0..2 { assert!((moved[i] - at[i]).length() > 1.0, "buggy {i}"); }
            snap(&mut stage, &mut app, "climb");
            for _ in 0..30 {
                frame(&mut app, 5, [0; 2], [0.; 2], [1., -1.], 0);
                if app.driving().unwrap().road_lead().is_some_and(|gap| gap >= 30) { break }
            }
            let gap = app.driving().unwrap().road_lead().expect("drivers separated on the pass");
            assert!(gap >= 25);
            println!("P1 leads by {gap} metres on the route");
            snap(&mut stage, &mut app, "gap");
            if args.iter().any(|a| a == "recover") {
                // Keep going straight through the first bend until the buggy
                // leaves the route. Only the driver in the meadow needs help.
                for _ in 0..60 {
                    frame(&mut app,5,[0;2],[0.;2],[1.,0.],0);
                    if app.driving().unwrap().off_pass(0) { break }
                }
                let w = app.driving().unwrap();
                assert!(w.off_pass(0) && !w.off_pass(1));
                let parked = w.companion().unwrap().car.pos;
                snap(&mut stage,&mut app,"missed-bend");
                frame(&mut app,8,[button::LB,0],[0.;2],[0.;2],0);
                let w = app.driving().unwrap();
                assert!(!w.off_pass(0) && !w.off_pass(1));
                assert!((w.companion().unwrap().car.pos-parked).length() < 0.5);
                assert_eq!(w.pass_arrivals(),Some([false;2]));
                assert!(w.road_distances().iter().all(Option::is_some));
                snap(&mut stage,&mut app,"back-on-road");
            }
            let mut tap = |app: &mut App, b| frame(app, 18, [b, 0], [0.0; 2], [0.0; 2], 0);
            tap(&mut app, button::MENU);
            // The ring and the middle reach the main menu.
            for s in app.way("end") { tap(&mut app, if s.is_choose() { button::A } else { s.button() }); }
            let home = app.driving().unwrap();
            if parked {
                assert!(!home.is_walking() && home.companion().unwrap().person().is_none());
                assert_eq!(home.companion().unwrap().which,Which::Rally);
                for (pos,old) in home.positions().iter().zip(start) { assert!((*pos-old).length() < 0.5); }
            } else {
                assert_eq!(home.positions(), start);
            }
            assert_eq!([app.place_of(1), app.place_of(2)], [Some(0), Some(1)]);
            snap(&mut stage, &mut app, "home");
            return;
        }
        if args[3] == "convoy" {
            step(&mut app, 45, [button::A; 2], [0.0; 2]);
            let w = app.driving().unwrap();
            assert!(!w.is_walking() && w.companion().unwrap().person().is_none());
            let before = w.positions();
            frame(&mut app, 90, [0; 2], [0.0; 2], [0.85, 0.65], 0);
            let moved = app.driving().unwrap().positions();
            for i in 0..2 { assert!((moved[i] - before[i]).length() > 0.5, "driver {i}"); }
            snap(&mut stage, &mut app, "convoy");
            frame(&mut app, 180, [0; 2], [0.0; 2], [0.0; 2], button::RB);
            let mut tap = |press| frame(&mut app, 20, press, [0.0; 2], [0.0; 2], 0);
            tap([0, button::MENU]);
            assert_eq!(app.page(), guns_app::Page::Paused);
            snap(&mut stage, &mut app, "controllers");
            let mut tap = |press| frame(&mut app, 20, press, [0.0; 2], [0.0; 2], 0);
            tap([0, button::MENU]);
            tap([button::A, 0]);
            tap([button::X, 0]);
            tap([button::X, 0]);
            tap([button::A, 0]);
            assert_eq!(app.driving().unwrap().invitation(), Some((0, Go::Tow)));
            snap(&mut stage, &mut app, "park");
            frame(&mut app, 20, [0, button::A], [0.0; 2], [0.0; 2], 0);
            assert_eq!(app.driving().unwrap().invitation(), Some((0, Go::Tow)));
        } else {
            step(&mut app, 95, [0; 2], [1.0, -1.0]);
            step(&mut app, 60, [0; 2], [0.0; 2]);
            step(&mut app, 10, [0, button::X], [0.0; 2]);
            step(&mut app, 12, [0, button::A], [0.0; 2]);
            assert_eq!(app.driving().unwrap().invitation(), Some((1, Go::AirRace)));
        }
        let w = app.driving().unwrap();
        let places = w.positions();
        let cars = [w.car.pos, w.companion().unwrap().car.pos];
        let convoy = args[3] == "convoy";
        let mut frame = |app: &mut App, n, press, movement: [f32; 2], gas, hold| {
            sticks(app, n, press, movement.map(|y| [0., y]), gas, hold)
        };
        let mut step = |app: &mut App, n, press, movement| frame(app, n, press, movement, [0.0; 2], 0);
        snap(&mut stage, &mut app, "invite");
        step(&mut app, 12, if convoy { [0, button::A] } else { [button::A, 0] }, [0.0; 2]);
        if let Some(craft) = app.wants() {
            let files = guns_app::CraftAssets::read(craft, &assets).and_then(guns_app::CraftAssets::prepared).expect("activity aircraft");
            stage.bring(&mut app, &files);
            step(&mut app, 12, [0; 2], [0.0; 2]);
        }
        if convoy { assert!(app.towing().is_some()); }
        else { assert!(app.race().is_some() && app.panes() == 2); }
        snap(&mut stage, &mut app, if convoy { "tow" } else { "flight" });

        // The second player pauses while the first is still playing.
        step(&mut app, 18, [button::A, button::MENU], [0.0; 2]);
        assert_eq!(app.page(), guns_app::Page::Paused);
        // The ring and the middle reach the main menu.
        let way = app.way("end");
        for s in &way[..way.len() - 1] {
            step(&mut app, 12, [0, if s.is_choose() { button::A } else { s.button() }], [0.0; 2]);
        }
        step(&mut app, 12, [0, button::A], [0.0; 2]);
        assert_eq!(app.page(), guns_app::Page::Flying);
        assert!(app.race().is_none() && app.towing().is_none());
        assert_eq!(app.panes(), 2);
        assert_eq!([app.place_of(1), app.place_of(2)], [Some(0), Some(1)]);
        let w = app.driving().unwrap();
        assert_eq!(w.positions(), places);
        assert_eq!([w.car.pos, w.companion().unwrap().car.pos], cars);
        snap(&mut stage, &mut app, "returned");
        return;
    }

    // Solo route planning, two drivers, then an airborne second controller.
    if args.get(3).is_some_and(|arg| arg == "dive-pair") {
        use guns_core::Held;
        app.start_drive_panes(2);
        for k in 1..=660 {
            let b = match k {1=>button::A,3=>button::UP,630=>button::LB,_=>0};
            let player = |id,pressed,power| Held {id,model:1,input:DeviceInput{
                pads:2,pressed,buttons:pressed,triggers:[0.,power],..pad
            }};
            let a=match k {5=>button::UP, 7|9=>button::LB, 11=>button::RIGHT, 17|630=>button::A,_=>0};
            app.advance_all(k as f64/60.,&[player(1,a,0.51),player(2,b,0.)]);
        }
        assert!(app.driving().unwrap().wingman().is_some());
        assert!(app.driving().unwrap().cutaway());
        snap(&mut stage,&mut app,"air-sea");
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "depths") {
        for (i,name) in ["sonar","scout","serpent"].iter().enumerate() {
            let mut w = Wheels::free_drive(&ground,None);
            let mut press = |b| { w.read(&DeviceInput { buttons:b, pressed:b, ..pad },&ground); };
            press(button::UP);
            for _ in 0..2 { press(button::LB); }
            for _ in 0..[1,0,5][i] { press(button::RIGHT); }
            press(button::A);
            assert!(w.craft().is_some());
            app.drive(w);
            for k in 1..=660 {
                let pressed = if i<2 && k==630 {button::A} else {0};
                app.advance(i as f64*12.0+k as f64/60.0,&DeviceInput{pressed,triggers:[0.0,0.51],..pad});
            }
            snap(&mut stage,&mut app,name);
        }
        return
    }
    if args.get(3).is_some_and(|arg| arg == "sea") {
        for (i, name) in ["tow", "cargo", "speedboat", "fishing"].iter().enumerate() {
            let mut w = Wheels::free_drive(&ground,None);
            let mut press = |b| { w.read(&DeviceInput { buttons:b, pressed:b, ..pad },&ground); };
            press(button::UP);
            for _ in 0..2 { press(button::LB); }
            for _ in i..5 { press(button::RIGHT); }
            press(button::A);
            assert!(w.craft().is_some(), "no berth for {name}");
            app.drive(w);
            for k in 1..=660 {
                let stick = if k > 510 { 0.48 } else { 0.0 };
                app.advance(i as f64*12.0+k as f64/60.0,&DeviceInput{left:[stick,0.0],triggers:[0.0,0.93],..pad});
            }
            snap(&mut stage,&mut app,name);
        }
        app.advance(48.0,&DeviceInput{pressed:button::UP,..pad});
        snap(&mut stage,&mut app,"harbour");
        return
    }
    if args.get(3).is_some_and(|arg| arg == "shared") {
        use guns_core::Held;
        let driver = |id, b, throttle| Held { id, model: 1, input: DeviceInput {
            pads: 2, pressed: b, buttons: b, triggers: [0.0, throttle], ..pad
        }};
        let mut w = Wheels::free_drive(&ground, None);
        let mut press = |b| { w.read(&DeviceInput { buttons: b, pressed: b, ..pad }, &ground); };
        press(button::UP);
        for _ in 0..2 { press(button::RB); }
        app.drive(w);
        app.advance(0.05, &pad);
        snap(&mut stage, &mut app, "planner");
        app.advance(0.10, &DeviceInput { pressed: button::A, buttons: button::A, ..pad });
        for k in 1..=420 { app.advance(0.1+k as f64/60.0, &DeviceInput { triggers:[0.0,0.83], ..pad }); }
        snap(&mut stage, &mut app, "coast");
        app.start_drive_panes(2);
        for k in 1..=180 {
            let b = match k { 5 => button::UP, 12 => button::A, _ => 0 };
            app.advance_all(7.1+k as f64/60.0, &[driver(1,b,0.8),driver(2,if k==1 {button::A} else {0},0.7)]);
        }
        snap(&mut stage, &mut app, "duel");
        for k in 1..=34 {
            app.advance_all(10.1+k as f64/60.0, &[driver(1,0,0.8),driver(2,if k==1 {button::UP} else {0},0.0)]);
        }
        assert!(app.driving().unwrap().wingman().is_some());
        snap(&mut stage, &mut app, "flyby");
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "books") {
        let small=size.0<950;
        if small {app.set_glass(Some(guns_app::Glass {tall:393.,edges:[47.,0.,47.,21.]}));}
        for (i,name) in ["race","roam","tour","events","sea","snow"].iter().enumerate() {
            let mut w=Wheels::free_drive(&ground,None);
            w.sky.hour=if i%2==0 {12.}else{20.65};
            w.read(&DeviceInput{pressed:button::UP,..pad},&ground);
            for _ in 0..i {w.read(&DeviceInput{pressed:button::RB,..pad},&ground);}
            app.drive(w);
            let input=if small {DeviceInput{device:Device::Touch as u32,..Default::default()}}else{pad};
            app.advance(i as f64+0.05,&input);
            snap(&mut stage,&mut app,name);
        }
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "routes-touch") {
        app.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [47.0, 0.0, 47.0, 21.0] }));
        let touch = DeviceInput { device: Device::Touch as u32, ..Default::default() };
        for (i, name) in ["day", "day-book", "dusk", "dusk-book"].iter().enumerate() {
            let mut w = Wheels::free_drive(&ground, None);
            w.sky.hour = if i < 2 { 12.0 } else { 20.65 };
            if i % 2 == 1 { w.read(&DeviceInput { pressed: button::UP, ..pad }, &ground); }
            app.drive(w);
            for k in 1..=30 { app.advance(i as f64 + f64::from(k) / 60.0, &touch); }
            snap(&mut stage, &mut app, name);
        }
        return;
    }
    if args.get(3).is_some_and(|arg| arg == "routes") {
        for (i, name) in ["buggy", "fastback", "routes", "tourer"].iter().enumerate() {
            let mut w = Wheels::free_drive(&ground, None);
            for _ in 0..[3, 4, 4, 1][i] { w.change(&ground); }
            let mut press = |b| { w.read(&DeviceInput { buttons: b, pressed: b, ..pad }, &ground); };
            press(button::UP);
            if i == 0 {
                for _ in 0..4 { press(button::RIGHT); }
            }
            if i != 2 { press(button::A); }
            app.drive(w);
            for k in 1..=210 {
                app.advance(i as f64 * 4.0 + f64::from(k) / 60.0, &DeviceInput { triggers: [0.0, 0.66], ..pad });
            }
            snap(&mut stage, &mut app, name);
        }
        return;
    }
    if args.get(3).is_some_and(|arg|arg=="access") {
        use guns_app::Land;
        use guns_app::wheels::explore::FUEL_STOPS;
        use guns_core::{Quat,v3};
        for (i,f) in FUEL_STOPS.iter().enumerate() {
            let mut w=Wheels::free_drive(&ground,None);
            w.stand(f.point(12.8,-2.),deg(f.heading_deg),&ground);
            w.sky.hour=15.;
            w.sky.phase=0.15;
            app.drive(w);
            for k in 1..=40 { app.advance(i as f64+f64::from(k)/60.,&pad); }
            stage.cut(&mut app);
            stage.show_life(&mut app);
            let pt=|x,z,height| {
                let [e,n]=f.point(x,z);
                v3(e,ground.height(e,n)+height,n)
            };
            let pump=f.local(f.island())[0];
            let [e,n]=f.island();
            let pump_pt=|x,z,h| {
                let [a,b]=f.point(pump+x,z);
                v3(a,ground.height(e,n)+h,b)
            };
            for (name,eye,target) in [
                ("meter",pump_pt(-1.48,-2.15,1.52),pump_pt(-0.46,-2.,1.37)),
                ("bay",pump_pt(3.9,3.1,1.72),pump_pt(0.,2.,1.69)),
                (f.id,pt(-32.,37.,42.),pt(10.,0.,0.)),("approach",pt(2.,-34.,3.4),pt(12.,-10.,1.))] {
                if i!=0 && name!=f.id {continue;}
                let mut scene=app.scene();
                scene.camera.eye=eye;
                let ray=target-eye;
                scene.camera.att=Quat::from_heading_pitch_bank(ray.heading(),ray.elevation(),0.);
                scene.camera.fov_y=deg(43.);
                stage.draw(&scene);
                stage.picture(&scene).save(&format!("{dir}/{name}.png"));
                println!("{name}");
            }
        }
        let f = FUEL_STOPS[0];
        let mut w = Wheels::free_drive(&ground,None);
        w.stand(f.point(4.,-20.), deg(f.heading_deg+38.), &ground);
        w.sky.hour = 15.;
        w.sky.phase = 0.15;
        app.drive(w);
        for k in 1..=60 {
            let press = if k == 12 { button::R3 } else { 0 };
            app.advance(4.+f64::from(k)/60., &DeviceInput { pressed: press, buttons: press, ..pad });
        }
        assert!(app.driving().unwrap().inside);
        stage.show_life(&mut app);
        snap(&mut stage,&mut app,"driver");
        return;
    }

    // Optional close views of the actual delivery sites, in daylight and towards dusk.
    if args.get(3).is_some_and(|arg| arg == "supplies") {
        use guns_app::wheels::{explore::FUEL_STOPS, supplies::Manifest};
        for (i, name) in ["fuel", "kiosk"].iter().enumerate() {
            let mut w = Wheels::free_drive(&ground, None);
            w.explore.manifest = Manifest::decode(0, i).unwrap();
            let dest = w.explore.manifest.target(FUEL_STOPS[0].at).unwrap();
            let h = if i == 0 { deg(FUEL_STOPS[0].heading_deg) }
                    else { guns_app::wheels::highway::milepost(dest.at).heading };
            let (s, c) = guns_core::math::sin_cos(h);
            let side = if i == 0 { -10.0 } else { -9.0 };
            let at = [dest.at[0] - 18.0 * s + side * c, dest.at[1] - 18.0 * c - side * s];
            w.stand(at, h + deg(18.0), &ground);
            w.sky.hour = if i == 0 { 12.0 } else { 18.5 };
            app.drive(w);
            for k in 1..=45 { app.advance(2.0 * i as f64 + f64::from(k) / 60.0, &pad); }
            snap(&mut stage, &mut app, name);
        }
        return;
    }

    // 1. South Anchorage Seward Highway departure in Turnagain Tourer.
    app.advance(0.05, &DeviceInput { buttons: button::Y, pressed: button::Y, ..pad });
    for k in 1..=90 {
        app.advance(0.05 + f64::from(k) / 60.0, &DeviceInput { triggers: [0.0, 0.7], ..pad });
    }
    snap(&mut stage, &mut app, "1-seward-departure");

    // 2. Beluga Point coastal mist along Turnagain Arm.
    let mut w = Wheels::free_drive(&ground, None);
    w.which = Which::Tourer;
    w.stand(guns_app::wheels::explore::LOOKOUTS[1].at, deg(102.0), &ground);
    w.sky.hour = 17.4;
    w.sky.phase = 2.35;
    w.explore.map.reveal(guns_app::wheels::highway::DEPARTURE);
    w.explore.map.reveal(guns_app::wheels::explore::LOOKOUTS[0].at);
    w.explore.map.reveal(guns_app::wheels::explore::LOOKOUTS[1].at);
    app.drive(w);
    for k in 1..=60 {
        app.advance(2.0 + f64::from(k) / 60.0, &DeviceInput { triggers: [0.0, 0.4], ..pad });
    }
    snap(&mut stage, &mut app, "2-beluga-mist");

    // 3. Expanded exploration map near Bird Point / Girdwood sunset.
    let mut w = Wheels::free_drive(&ground, None);
    w.which = Which::Truck;
    w.stand(guns_app::wheels::explore::LOOKOUTS[3].at, deg(94.0), &ground);
    w.sky.hour = 19.0;
    w.sky.phase = 0.25;
    w.explore.lookouts = 0b00_1111;
    w.explore.towns = 0b0011;
    w.explore.fuel_stops = 0b0011;
    w.explore.finds = 0b01_1111;
    for &(p, _, _) in guns_app::wheels::highway::SPINE.iter().take(20) {
        w.explore.map.reveal(p);
    }
    w.explore.map_view = guns_app::wheels::explore::MapView::Full;
    app.drive(w);
    app.advance(4.0, &pad);
    snap(&mut stage, &mut app, "3-discovery-map");

    // 4. 2-player split screen along Turnagain Arm!
    app.start_drive_panes(2);
    for k in 1..=45 {
        app.advance(5.0 + f64::from(k) / 60.0, &DeviceInput { triggers: [0.0, 0.6], ..pad });
    }
    snap(&mut stage, &mut app, "4-split-screen");
}

/// Silent, headless trip through the normal route planner and the snow controls.
pub fn winter(args:&[String]) {
    use guns_core::key;
    let dir=&args[0];
    std::fs::create_dir_all(dir).unwrap();
    let size=crate::size(args.get(1));
    let mut stage=Stage::open(size,Quality::TV);
    let folder=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let assets=guns_app::Assets::read_for(&folder,b"over alaska-drive").unwrap();
    let land=stage.load_all(&assets).unwrap();
    let mut app=App::new(Box::new(land.clone()),crate::player::known("begun yes\nover alaska-drive\n").as_bytes(),false);
    app.set_shape(size);
    if args.get(2).is_some_and(|s|s=="pages") {return winter_pages::draw(args,&mut stage,&mut app,&land)}
    let idle=DeviceInput {device:Device::Keyboard as u32,..Default::default()};
    app.advance(0.,&idle);
    app.fly_to(Go::Drive,&idle);
    let press=|w:&mut Wheels,k| {
        w.read(&DeviceInput {keys_pressed:k,..idle},&land);
        w.read(&idle,&land);
    };
    if args.get(2).is_some_and(|s|s=="charter") && args[3..].iter().any(|s|s=="pair") {
        // Two independent bookings on one pad. Each camera should see
        // one machine and two guests, even when the other pilot leaves.
        for (label,leave) in [("pair",false),("one-skis",true)] {
            let mut w=Wheels::free_drive(&land,None);
            w.add_second_player(&land);
            w.begin_snow(&land,3);
            if args[3..].iter().any(|s|s=="storm") {press(&mut w,key::T);}
            let pads=|w:&mut Wheels,buttons:[u32;2],lift:f32| {
                let party=std::array::from_fn(|i|(i<2).then(||DeviceInput{
                    device:Device::Pad as u32,pads:2,pressed:buttons[i],buttons:buttons[i],triggers:[0.,lift],..Default::default()
                }));
                w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
            };
            for k in [button::LEFT,button::LEFT,button::LEFT,button::A] {
                pads(&mut w,[k;2],0.);pads(&mut w,[0;2],0.);
            }
            for tick in 0..if leave {5400}else{5140} {
                if tick==3800 {pads(&mut w,[0;2],1.);}
                if tick==3812 {pads(&mut w,[0;2],0.);}
                if leave && matches!(tick,5110|5130) {
                    pads(&mut w,[button::A,0],0.);pads(&mut w,[0;2],0.);
                }
                w.tick(&land,None,&[]);
            }
            if leave {
                assert!(w.rumble_for(0)[1]>0.);
                assert_eq!(w.rumble_for(1),[0.;2]);
            }
            app.drive(w);
            assert!(app.in_resort() && app.panes()==2);
            stage.picture_of(&mut app).save(&format!("{dir}/{label}.png"));
            println!("two pilots, {label}");
        }
        return
    }
    if args.get(2).is_some_and(|s|s=="charter") {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::LEFT,key::LEFT,key::LEFT] {press(&mut w,k);}
        let storm=args[3..].iter().any(|s|s=="storm");
        if storm {press(&mut w,key::T);}
        app.drive(w);
        app.advance(0.,&DeviceInput{keys_pressed:key::SPACE,..idle});
        let mut touchdown=None;
        let carve=args[3..].iter().any(|s|s=="carve");
        let mut sounding=0;
        let take_over=if storm && !carve {4900}else{3800};
        for tick in 1..=7100 {
            let age=touchdown.map(|t|tick-t);
            let keys_pressed=if matches!(age,Some(744|768)) {key::SPACE}else{0};
            let keys=if (take_over..take_over+12).contains(&tick) {key::UP}
                else if carve && matches!(age,Some(997..=1056)) {key::RIGHT}else{0};
            app.advance(f64::from(tick)*guns_core::DT,&DeviceInput{keys_pressed,keys,..idle});
            let sound=app.heard();
            if tick==240 {assert!(sound.snow_rotor>0.5);}
            if tick==take_over-1 {
                assert!(sound.snow_rotor>0.5 && touchdown.is_none());
                stage.picture_of(&mut app).save(&format!("{dir}/hover.png"));
            }
            if tick>240 && sound.snow_rotor==0. && touchdown.is_none() {
                assert!(sound.snow_landing>0. && sound.snow_landing<0.6);
                touchdown=Some(tick);
            }
            let Some(then)=touchdown else {continue};
            // A straight glide builds more slowly in powder. Require contact
            // at the same mark and a sustained edge on the way to 3 seconds.
            let age=tick-then;
            if (1056..=1128).contains(&age) {
                assert!(sound.snow_skis>0. && sound.snow_board==0. && sound.snow_rotor==0.);
                if storm {assert!(sound.snow_powder>0.);}
                if sound.snow_skis>0.05 {sounding+=1;}
            }
            let name=match age {
                0=>"skids",144=>"door",228=>"first",316=>"second",420=>"walk",
                559=>"turn",664=>"salute",734=>"wave",756=>"unload",
                1056=>{
                    println!("ski edge {} powder {} board {}",sound.snow_skis,sound.snow_powder,sound.snow_board);
                    if !storm || carve {assert!(sound.snow_skis>0.05);}
                    "descent"
                }
                1128=>{
                    println!("glide above 0.05 for {sounding}/73 ticks, final edge {}",sound.snow_skis);
                    assert!(sounding>=30);
                    return
                }
                _=>continue,
            };
            stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
            println!("{name}  tick {tick}, {} since contact",tick-then);
            if name=="descent" && carve {return}
        }
        panic!("charter did not reach the ski descent");
    }
    if args.get(2).is_some_and(|s|s=="powered") {
        // guns winter OUT WIDTHxHEIGHT powered [TIMING|-] [movie] [pair] [pad] [storm] [remote]
        // One-based ticks at 120 Hz. Hold keys over an inclusive interval,
        // name a still, or select a film interval. Overlapping inputs add.
        // E.g. 780 845 LEFT+SPACE, 830 bank, 6010 6609 movie on separate lines.
        let flags=&args[3..];
        let movie=flags.iter().any(|s|s=="movie");
        let pair=flags.iter().any(|s|s=="pair");
        // With pad, START END X Y [SPACE] also accepts a normalised stick.
        let pad=flags.iter().any(|s|s=="pad");
        let remote=flags.iter().any(|s|s=="remote");
        let storm=flags.iter().any(|s|s=="storm");
        let mut files=flags.iter().filter(|s|!matches!(s.as_str(),"movie"|"pair"|"pad"|"storm"|"remote"|"-"));
        let timing=if let Some(path)=files.next() {
            assert!(files.next().is_none(),"expected one powered flight timing file");
            std::fs::read_to_string(path).expect("powered flight timing file")
        }else{
            include_str!("drive/summit.txt").to_owned()
        };
        const LIMIT:u32=18000;
        let mut keys=vec![0_u32;LIMIT as usize+1];
        let mut sticks=vec![None;keys.len()];
        let mut stills=std::collections::BTreeMap::<u32,&str>::new();
        let mut clips=Vec::new();
        for (i,line) in timing.lines().enumerate() {
            let row=i+1;
            let tick=|s:&str|s.parse::<u32>().ok().filter(|t|(1..=LIMIT).contains(t))
                .unwrap_or_else(||panic!("bad tick at line {row}"));
            let parts:Vec<_>=line.split('#').next().unwrap().split_whitespace().collect();
            match parts.as_slice() {
                []=>{}
                [at,name]=>{
                    assert!(name.starts_with(|c:char|c.is_ascii_alphabetic()) &&
                        name.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'-' || b==b'_'),"bad still name at line {row}");
                    assert!(!matches!(*name,"ready"|"touchdown"|"runout"|"finish"|"pair"|"remote"|"miss") &&
                        !stills.values().any(|n|n==name),"duplicate still name at line {row}");
                    assert!(stills.insert(tick(at),*name).is_none(),"duplicate still tick at line {row}");
                }
                [a,b,x,y,extra @ ..] if pad && matches!(extra,[]|["SPACE"])=>{
                    let (start,end)=(tick(a),tick(b));
                    assert!(start<=end,"reversed interval at line {row}");
                    let axis=|s:&str|s.parse::<f32>().ok().filter(|v|(-1.0..=1.0).contains(v))
                        .unwrap_or_else(||panic!("bad stick value on line {row}"));
                    let stick=[axis(x),axis(y)];
                    for t in start as usize..=end as usize {
                        assert!(sticks[t].replace(stick).is_none(),"overlapping stick at line {row}");
                        if !extra.is_empty() {keys[t]|=key::SPACE;}
                    }
                }
                [a,b,buttons]=>{
                    let (start,end)=(tick(a),tick(b));
                    assert!(start<=end,"reversed interval at line {row}");
                    if *buttons=="movie" {clips.push(start..=end);continue}
                    let mut mask=0;
                    for k in buttons.split('+') {
                        mask|=match k {
                            "LEFT"=>key::LEFT,"RIGHT"=>key::RIGHT,"UP"=>key::UP,"DOWN"=>key::DOWN,
                            "SPACE"=>key::SPACE,"C"=>key::C,"T"=>key::T,
                            _=>panic!("unknown key {k} at line {row}"),
                        };
                    }
                    for held in &mut keys[start as usize..=end as usize] {*held|=mask;}
                }
                _=>panic!("bad timing line {row}"),
            }
        }
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        if pad {
            for b in [button::RIGHT,button::DOWN,button::LB] {
                w.read(&DeviceInput{device:Device::Pad as u32,pads:1,buttons:b,pressed:b,..Default::default()},&land);
            }
        }else{
            for k in [key::RIGHT,key::DOWN,key::J] {press(&mut w,k);}
        }
        if storm {press(&mut w,key::T);}
        app.drive(w);
        assert!(app.in_resort());
        app.advance(0.,&idle);
        assert_eq!(app.heard().whirr,0.,"browsing the wing started a flight");
        stage.picture_of(&mut app).save(&format!("{dir}/ready.png"));
        let input=|tick:usize| {
            let held=keys[tick];
            let pressed=if tick==0 {key::SPACE}else{held & !keys[tick-1]};
            if !pad {return DeviceInput{keys:held,keys_pressed:pressed,..idle}}
            let axis=|a:u32,b:u32|f32::from(u8::from(held&a!=0))-f32::from(u8::from(held&b!=0));
            let left=sticks[tick].unwrap_or_else(||[axis(key::RIGHT,key::LEFT),axis(key::UP,key::DOWN)]);
            let map=|mask:u32|[(key::SPACE,button::A),(key::C,button::Y),(key::T,button::RB)]
                .into_iter().fold(0,|bits,(k,b)|if mask&k!=0 {bits|b}else{bits});
            DeviceInput{device:Device::Pad as u32,pads:1,left,buttons:map(held),pressed:map(pressed),..Default::default()}
        };
        // Pay for this run at time zero. Tick one is already in flight.
        app.advance(0.,&input(0));
        let cash=|app:&mut App|{
            let saved=app.unsaved().expect("missing resort wallet update");
            let row=saved.lines().find_map(|l|l.strip_prefix("alpine1 0 ")).expect("missing pilot");
            row.split_whitespace().next().unwrap().parse::<u32>().unwrap()
        };
        let mut frames=0;
        let (mut flying,mut contact,mut finish)=(0_u32,None,None);
        let (mut peak,mut skid,mut boost)=(0_f32,0_f32,false);
        for tick in 1..=LIMIT {
            let signal=input(tick as usize);
            app.advance(f64::from(tick)*guns_core::DT,&signal);
            assert!(app.in_resort(),"left powered run at tick {tick}");
            if tick==1 {assert_eq!(cash(&mut app),105,"expected one 15 CR pass");}
            let h=app.heard();
            for x in [h.whirr,h.rush,h.uneven,h.snow_skis,h.snow_landing,h.snow_crowd] {
                assert!((0.0..=1.0).contains(&x),"bad powered sound at {tick}: {x}");
            }
            if h.whirr>0. {
                assert!(contact.is_none() && h.rush>0. && h.snow_skis==0. && h.snow_wing==0.,
                    "unexpected flight mix at {tick}");
                flying+=1;
                peak=peak.max(h.whirr);
                boost|=signal.pressed&button::A!=0 || signal.keys_pressed&key::SPACE!=0;
            }else if contact.is_none() {
                if h.snow_skis==0. || h.snow_landing==0. {
                    stage.picture_of(&mut app).save(&format!("{dir}/miss.png"));
                    panic!("lost fans before ski touchdown at {tick}, skis={} hit={}",h.snow_skis,h.snow_landing);
                }
                contact=Some(tick);
            }
            skid=skid.max(h.snow_skis);
            if finish.is_none() && h.snow_crowd>0.28 {finish=Some(tick);}
            let event=if contact==Some(tick) {Some("touchdown")}
                else if contact.is_some_and(|t|tick==t+60) {Some("runout")}
                else if finish.is_some_and(|t|tick==t+120) {Some("finish")}
                else {None};
            let still=stills.remove(&tick);
            let film=movie && if clips.is_empty() {tick.is_multiple_of(5)}
                else {clips.iter().any(|r|r.contains(&tick) && (tick-*r.start()).is_multiple_of(5))};
            if film || still.is_some() || event.is_some() {
                let shot=stage.picture_of(&mut app);
                for name in still.into_iter().chain(event) {
                    shot.save(&format!("{dir}/{name}.png"));
                    println!("powered {name} tick={tick} fans={:.3} skis={:.3} hit={:.3} crowd={:.3}",
                        h.whirr,h.snow_skis,h.snow_landing,h.snow_crowd);
                }
                if film {
                    shot.save(&format!("{dir}/{frames:04}.png"));
                    frames+=1;
                }
            }
            if finish.is_some_and(|t|tick==t+120) {break}
        }
        println!("powered flight={flying} ticks, peak={peak:.3}, skis={contact:?} peak={skid:.3}, applause={finish:?}, frames={frames} at 24 fps");
        assert!(flying>=120 && (!boost || peak>0.9),"missing sustained fan flight or boost");
        assert!(contact.zip(finish).is_some_and(|(at,end)|at==flying+1 && at<end && end+120<=LIMIT),
            "expected fan flight, ski contact, then finish");
        assert!(stills.is_empty(),"unreached powered stills {stills:?}");
        if movie {assert!(frames>0,"no powered film frames");}
        let paid=cash(&mut app);
        assert!((108..=160).contains(&paid),"missing powered prize, balance {paid}");
        println!("powered wallet 120 to 105 to {paid}");
        if remote {
            // The physical ring is held at the left end of the remote.
            // Right, down, a high click to browse, then a centre click to go.
            let mut w=Wheels::free_drive(&land,None);
            w.begin_snow(&land,3);
            app.drive(w);
            let base=finish.unwrap()+120;
            let step=|app:&mut App,n:u32,pressed,thumb:f32|{
                let raw=DeviceInput{device:Device::Remote as u32,pressed,buttons:pressed,
                    touching:u32::from(thumb!=0.),touch:[thumb,0.],..Default::default()};
                app.advance(f64::from(base+n)*guns_core::DT,&raw);
                app.heard()
            };
            for n in 1..=180 {
                let b=match n {8=>button::DOWN,20=>button::LEFT,32|44|82=>button::CLICK,_=>0};
                let h=step(&mut app,n,b,if n==32 {0.65}else{0.});
                if n==33 {assert_eq!(h.whirr,0.);}
                if n==55 {assert!(h.whirr>0. && h.snow_skis==0.,"remote launch");}
                if n==180 {assert!(h.whirr>0.9 && h.snow_wing==0.,"remote boost");}
            }
            stage.picture_of(&mut app).save(&format!("{dir}/remote.png"));
        }
        if pair {
            // Both pads launch from the same deck. The left rider watches
            // the neighbouring ski pilot peel away through the helmet view.
            let mut w=Wheels::free_drive(&land,None);
            w.add_second_player(&land);
            w.begin_snow(&land,3);
            if storm {press(&mut w,key::T);}
            let pads=|w:&mut Wheels,buttons:[u32;2],turn:f32| {
                let party=std::array::from_fn(|i|(i<2).then(||DeviceInput{
                    device:Device::Pad as u32,pads:2,pressed:buttons[i],buttons:buttons[i],
                    left:[if i==1 {turn}else{0.},0.],..Default::default()
                }));
                w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
            };
            for k in [button::RIGHT,button::DOWN,button::LB,button::A] {pads(&mut w,[k;2],0.);}
            pads(&mut w,[button::Y,0],0.);
            for n in 0..390 {
                pads(&mut w,[0;2],if n>=315 {1.}else{0.});
                w.tick(&land,None,&[]);
            }
            for seat in 0..2 {assert!(w.rumble_for(seat)[0]>0.,"missing powered seat {seat}");}
            app.drive(w);
            assert!(app.in_resort() && app.panes()==2);
            stage.picture_of(&mut app).save(&format!("{dir}/pair.png"));
        }
        return
    }
    // Both pads ride Refinery Park on boards and board the same chair.
    // Swing the first camera round to the front to show the gap between
    // the boards. The other keeps a three-quarter view of the pendulum.
    let chair_pair=|lift_ticks:u32| {
        let mut w=Wheels::free_drive(&land,None);
        w.add_second_player(&land);
        w.begin_snow(&land,3);
        let pads=|w:&mut Wheels,pressed,look| {
            let party=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                device:Device::Pad as u32,pads:2,pressed,buttons:pressed,
                left:[if i==0 {look}else{0.},0.],..Default::default()
            }));
            w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
        };
        pads(&mut w,button::A,0.);
        pads(&mut w,0,0.);
        for _ in 0..600 {w.tick(&land,None,&[]);}
        for i in 0..2 {assert!(w.rumble_for(i)[1]>0.,"board {i} did not start");}
        for _ in 600..8000 {w.tick(&land,None,&[]);}
        pads(&mut w,button::A,0.);
        pads(&mut w,0,1.);
        for _ in 0..120 {w.tick(&land,None,&[]);}
        pads(&mut w,0,0.);
        for _ in 120..lift_ticks {w.tick(&land,None,&[]);}
        assert_eq!(w.panes(),2);
        w
    };
    let chair_solo=|ski:bool,ticks:u32,inside:bool| {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        if ski {press(&mut w,key::LEFT);}
        press(&mut w,key::SPACE);
        for _ in 0..8000 {w.tick(&land,None,&[]);}
        press(&mut w,key::SPACE);
        for _ in 0..ticks {w.tick(&land,None,&[]);}
        if inside {press(&mut w,key::C);}
        w
    };
    if args.get(2).is_some_and(|s|matches!(s.as_str(),"chair-study"|"terminals")) {
        // Cable sound is mixed by maximum. Skip one passenger at a time
        // on two probe rides so neither can mask a missed chair or an
        // early exit by the other. Measure the actual first unloaded tick.
        let advance=|app:&mut App,ticks:u32| {
            let w=app.driving_mut().unwrap();
            for _ in 0..ticks {w.tick(&land,None,&[]);}
            w.winter_sound()
        };
        let mut arrival=|skip:usize| {
            let mut w=chair_pair(31000);
            // An absent pad silences that rider, including the cable.
            let party=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                device:Device::Pad as u32,pads:2,pressed:if i==skip {button::A}else{0},..Default::default()
            }));
            w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
            app.drive(w);
            assert!(advance(&mut app,0).snow_cable>0.);
            (31001..36000).find(|_|advance(&mut app,1).snow_cable==0.).expect("Ted's Express did not unload")
        };
        let end=arrival(0);
        assert_eq!(arrival(1),end,"chairmates arrived separately");
        let capture=|app:&mut App,stage:&mut Stage,panes:usize,name:&str| {
            assert!(app.in_resort());
            assert_eq!(app.panes(),panes);
            let heard=app.driving().unwrap().winter_sound();
            assert!(heard.snow_cable>0. && heard.snow_board==0. && heard.snow_skis==0.);
            for i in 0..panes {assert_eq!(app.driving().unwrap().rumble_for(i),[0.;2]);}
            stage.picture_of(app).save(&format!("{dir}/{name}.png"));
        };
        // Ted's runs at 5 m/s, or 24 ticks per metre. Centre both
        // sequences on the moving bar, 14 m out and 17 m from arrival.
        let close=14*24;
        let open=end-17*24;
        println!("Ted's Express unload tick {end}, bar midpoints {close} and {open}");
        if args[2]=="terminals" {
            for (first,mid) in [(0,close),(84,open)] {
                app.drive(chair_pair(mid-42*5));
                for n in 0..84 {
                    advance(&mut app,if n==0 {0}else{5});
                    capture(&mut app,&mut stage,2,&format!("{:04}",first+n));
                }
            }
        }else{
            for (tick,name) in [(120,"chair-load"),(close,"chair-close"),(1215,"chair-tower"),
                (1280,"chair-sway"),(open,"chair-open"),(end-72,"chair-unload")] {
                app.drive(chair_pair(tick));
                let heard=advance(&mut app,0);
                if name=="chair-tower" {assert_eq!(heard.snow_sheaves,1.);}
                capture(&mut app,&mut stage,2,name);
            }
            let mut rack=chair_solo(true,3010,false);
            rack.read(&DeviceInput{device:Device::Pad as u32,pads:1,left:[-1.,0.],..Default::default()},&land);
            for _ in 0..290 {rack.tick(&land,None,&[]);}
            app.drive(rack);
            advance(&mut app,0);
            capture(&mut app,&mut stage,1,"chair-rack");
            for (ski,tick,helmet,name) in [(true,3300,false,"chair-ski"),(false,5600,true,"chair-helmet")] {
                app.drive(chair_solo(ski,tick,helmet));
                advance(&mut app,0);
                capture(&mut app,&mut stage,1,name);
            }
        }
        return
    }
    if args.get(2).is_some_and(|s|s=="rollers") {
        // Start one second before the first crossarm on Ted's Express.
        // At 24 fps, leave three seconds to see the legs settle afterwards.
        app.drive(chair_pair(1090));
        let mut tower=None;
        for frame in 0..96 {
            app.advance(f64::from(frame)/24.,&idle);
            assert_eq!(app.panes(),2);
            let heard=app.heard();
            assert!(heard.snow_cable>0. && heard.snow_board==0.);
            if heard.snow_sheaves==1. && tower.is_none() {tower=Some(frame);}
            stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
        }
        let tower=tower.expect("missed the first lift tower");
        assert!((20..30).contains(&tower),"unexpected crossarm at frame {tower}");
        println!("chair-pair at 0, first crossarm at {tower} (24 fps)");
        return
    }
    let sunlight=args.get(2).is_some_and(|s|s=="sunlight");
    if sunlight || args.get(2).is_some_and(|s|matches!(s.as_str(),"vista"|"valley")) {
        // Take the same planner shortcut as the full winter glide. The
        // default for a wing is the upper bowl, for skis it is Christmas.
        let ride=|gear:usize,run:usize,helmet:bool,storm:bool,split:bool,ticks:usize| {
            let mut w=Wheels::free_drive(&land,None);
            if split {w.add_second_player(&land);}
            w.begin_snow(&land,gear);
            for _ in 0..run {press(&mut w,key::DOWN);}
            if helmet {press(&mut w,key::C);}
            if storm {press(&mut w,key::T);}
            press(&mut w,key::SPACE);
            for n in 0..ticks {
                if n==490 && gear==2 {press(&mut w,key::SPACE);}
                w.tick(&land,None,&[]);
            }
            w
        };
        if args[2]=="valley" {
            app.drive(ride(2,0,false,false,false,1450));
            for tick in 1..=600 {
                app.advance(f64::from(tick)/120.,&idle);
                if tick%5==0 {
                    assert!(app.heard().snow_wing>0.5,"wing at {tick}");
                    let frame=tick/5-1;
                    stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                }
            }
            return
        }
        for (name,gear,run,helmet,storm,split,ticks) in [
            ("glide",2,0,false,false,false,1750),
            ("glide-helmet",2,0,true,false,false,1750),
            ("glide-storm",2,0,false,true,false,1750),
            ("ski-close",0,0,false,false,false,520),
            ("board-close",1,1,false,false,false,520),
            ("ski-park",0,3,false,false,false,900),
            ("board-park",1,3,false,false,false,900),
            ("split-valley",2,0,false,false,true,1750),
            ("storm-ski",0,2,false,true,false,680),
            ("upper-wing",2,0,false,false,false,2950),
            ("upper-helmet",2,0,true,false,false,2950),
            ("upper-storm",2,0,false,true,false,2950),
        ] {
            if sunlight && !matches!(name,"glide"|"glide-storm") {continue}
            app.drive(ride(gear,run,helmet,storm,split,ticks));
            assert!(app.in_resort());
            if split {assert_eq!(app.panes(),2);}
            stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
        }
        if !sunlight {return}
    }
    // Skip the approach between cuts. During each shot the regular input
    // router advances the rider, five ticks per frame except for late flips.
    let carve=|tick|match tick {
        788..863 | 1013..1095=>key::RIGHT,
        863..1013=>key::LEFT,
        _=>0,
    };
    if args.get(2).is_some_and(|s|matches!(s.as_str(),"balance"|"apron")) {
        let begin=|ski:bool,storm:bool,helmet:bool| {
            let mut w=Wheels::free_drive(&land,None);
            w.begin_snow(&land,3);
            if ski {press(&mut w,key::LEFT);}
            if storm {press(&mut w,key::T);}
            press(&mut w,key::SPACE);
            press(&mut w,key::J); // Board nose or left ski tip.
            if helmet {press(&mut w,key::C);}
            w
        };
        if args[2]=="apron" {apron::capture(dir,&mut app,&mut stage,begin);}
        else {balance::capture(dir,&mut app,&mut stage,|helmet|begin(false,false,helmet),carve);}
        return
    }
    // First Refinery Park jump, left starting lane. Each input is read
    // *after* this many completed ticks, just before the next physics step.
    let board_arc=(1186_u32,1369_u32);
    let ski_arc=(1177_u32,1367_u32);
    // Cycling J three times returns to the standard Indy / Double grip.
    let tip=|name:&str|match name {
        "b-nose"|"s-left"=>1,"b-tail"|"s-right"=>2,
        "b-indy"|"s-double"|"b-switch"|"s-switch"=>3,_=>0,
    };
    let visor_controls=|w:&mut Wheels,name:&str| {
        press(w,key::C);
        for _ in 0..tip(name) {press(w,key::J);}
    };
    let park_input=|ski:bool,name:&str,(lip,land):(u32,u32),tick:u32| {
        let turn=if ski!=(tip(name)==2) {key::LEFT}else{key::RIGHT};
        let (start,end,held)=if name.ends_with("180") {
            // The familiar 59-tick half turn begins in the air.
            (lip,lip+59,turn|key::SPACE)
        }else if name.ends_with("-switch") {
            // The longer second jump leaves time to coast from 6.4 rad/s
            // to rest after 156 ticks of driving the spin in the air.
            (lip-24,lip+156,turn)
        }else{
            // Start cleanly on the snow. Release in time to spot the landing.
            let release=if ski {28}else{19};
            (lip-24,land-release,turn)
        };
        // Reach only after leaving the lip. Open the hand with 24 ticks
        // still in the air so the release is visible before touchdown.
        let mut input=DeviceInput {
            keys:if (start..end).contains(&tick) {held}else{0},
            keys_pressed:if tick==start {held}else{0},
            ..idle
        };
        if tip(name)>0 && (lip..land-24).contains(&tick) {
            input.keys|=key::SPACE;
            if tick==lip {input.keys_pressed|=key::SPACE;}
        }
        input
    };
    let jacket=args.get(2).is_some_and(|s|s=="jacket");
    if sunlight || jacket {
        // Fresh snow changes the speed into the first lip. Measure the
        // launch and touchdown in this weather before turning in the air.
        let mut clock=0_u32;
        for (weather,storm) in [("clear",false),("storm",true)] {
            let begin=|| {
                let mut w=Wheels::free_drive(&land,None);
                w.begin_snow(&land,3);
                if storm {press(&mut w,key::T);}
                press(&mut w,key::SPACE);
                if !jacket {press(&mut w,key::J);} // Default Indy for the jacket study.
                w
            };
            let mut probe=begin();
            let mut air=None;
            let (lip,landing)=(1..2200).find_map(|done| {
                probe.tick(&land,None,&[]);
                if done>900 && probe.rumble_for(0)[1]==0. {
                    air.get_or_insert(done);
                    None
                }else{air.map(|start|(start,done))}
            }).expect("missing first park jump");
            assert!(landing>lip+123,"{weather} jump too short for a held grab");
            println!("{weather} board takes off at {lip}, lands at {landing}");
            // Match lens frame 09 on the lip and 24 during the spin.
            // The wrist is opening eight ticks after Space comes up.
            let frames=[(lip-5,"approach"),(lip+70,"held"),(landing-16,"release")];
            for camera in ["chase","helmet"] {
                let mut w=begin();
                if camera=="helmet" {press(&mut w,key::C);}
                // Include the approach and the weight settling over the board.
                // Make the lip frame 12 in both weathers. Copy the same input
                // history into the helmet and chase passes at 24 pictures/s.
                let start=lip-if jacket {61}else{25};
                let end=landing+if jacket {55}else{0};
                for _ in 0..start {w.tick(&land,None,&[]);}
                app.drive(w);
                for tick in start..end {
                    clock+=1;
                    // Stop driving the turn early enough to coast into
                    // the same 360 on the shorter flight in fresh snow.
                    let grip=if jacket {"b-indy"}else{"b-nose"};
                    let mut input=park_input(false,grip,(lip,landing),tick);
                    if tick>=lip+98 {input.keys&=!key::RIGHT;}
                    app.advance(f64::from(clock)/120.,&input);
                    let done=tick+1;
                    assert_eq!(app.heard().snow_board>0.,!(lip..landing).contains(&done),
                        "{weather} {camera} unexpected contact at tick {done}");
                    if jacket {
                        if (tick-start).is_multiple_of(5) {
                            let frame=(tick-start)/5;
                            stage.picture_of(&mut app).save(&format!("{dir}/{weather}-{camera}-{frame:03}.png"));
                        }
                        continue
                    }
                    for &(at,name) in &frames {
                        if done==at {
                            stage.picture_of(&mut app).save(&format!("{dir}/{weather}-{camera}-{name}.png"));
                        }
                    }
                }
            }
        }
        return
    }
    if args.get(2).is_some_and(|s|s=="sighting") {
        // Land a half turn and commit to two opposite arcs without
        // resetting stance. Take both board edges into the first turn.
        let mut clock=0;
        for (name,first,second) in [("left",key::LEFT,key::RIGHT),("right",key::RIGHT,key::LEFT)] {
            let mut w=Wheels::free_drive(&land,None);
            w.begin_snow(&land,3);
            press(&mut w,key::SPACE);
            for _ in 0..board_arc.0 {w.tick(&land,None,&[]);}
            app.drive(w);
            for tick in board_arc.0..=board_arc.1+320 {
                let age=i64::from(tick)-i64::from(board_arc.1);
                let input=if age<0 {park_input(false,"180",board_arc,tick)}else{
                    DeviceInput{keys:match age {42..=109=>first,110..=236=>second,237..=298=>first,_=>0},..idle}
                };
                clock+=1;
                app.advance(f64::from(clock)/120.,&input);
                let h=app.heard();
                assert_eq!(h.snow_board>0.,age>= -1,"{name} contact at {age}");
                if [-62,-21,0,36,56,78,109,122,137,154,188,224,248,270,295,320].contains(&age) {
                    stage.picture_of(&mut app).save(&format!("{dir}/{name}-{:03}.png",age+100));
                }
            }
        }
        return
    }
    if args.get(2).is_some_and(|s|matches!(s.as_str(),"party"|"shelf"|"pitches")) {
        // Keep a single clock through the bookings. Guide on the park run,
        // leave the throttle alone and miss the fork. For the short reel
        // turn Jo down, then take up Kit and Grant on their offers.
        let shelf=args[2]=="shelf";
        let pitches=args[2]=="pitches";
        let first=if pitches {610}else{4080};
        let mut frame=0;
        let mut clock=0;
        // Finish Grant's job last. A settled booking changes the next roster.
        for (name,client) in [("jo",1),("kit",2),("split",0),("grant",0)] {
            if shelf && name!="grant" {continue}
            let split=name=="split";
            if pitches && split {continue}
            let mut w=Wheels::free_drive(&land,None);
            if split {w.add_second_player(&land);}
            w.begin_snow(&land,3);
            for k in [key::LEFT,key::LEFT] {press(&mut w,k);}
            for _ in 0..client {press(&mut w,key::J);}
            if split {
                // The other player takes a separate booking on Race Trail.
                for pressed in [button::LEFT,0,button::LEFT,0,button::UP,0,button::LB,0,button::A,0] {
                    let party=std::array::from_fn(|i|(i==1).then_some(DeviceInput{
                        device:Device::Pad as u32,pads:2,pressed,buttons:pressed,..idle
                    }));
                    w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
                }
            }
            press(&mut w,key::SPACE);
            app.drive(w);
            let mut impact=0;
            let end=if pitches {970}else if split {890}else if name=="grant" {4680}else{1460};
            for tick in 0..end {
                let accept=if pitches && name=="jo" && tick==800 {key::J}
                    else if matches!(tick,800|2020|3060) {key::SPACE}else{0};
                clock+=1;
                app.advance(f64::from(clock)/120.,&DeviceInput{keys:accept,keys_pressed:accept,..idle});
                // The guide touches down on jump four just before the cut.
                // Only the client's hit has the simultaneous powder burst.
                let heard=app.heard();
                if tick>4256 && impact==0 && heard.snow_landing>0.75 && heard.snow_powder>0.75 {impact=tick;}
                if pitches || shelf {
                    if tick>=first && tick%5==0 {
                        stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                        frame+=1;
                    }
                }else{
                    let pitch=matches!(tick,745|872);
                    let jump=matches!(tick,640|692|817|1210|1300|1406|1450);
                    let fall=matches!(tick,4080|4220|4252|4260|4275|4295|4315|4332|4344|4351|4355|4364|4380|4400|4430|4570);
                    if pitch || !split && (jump || fall) {
                        if split {assert_eq!(app.panes(),2);}
                        stage.picture_of(&mut app).save(&format!("{dir}/{name}-{tick:04}.png"));
                    }
                }
            }
            if !pitches && name=="grant" {assert!((4320..4390).contains(&impact),"missed the shelf landing at {impact}");}
        }
        if pitches {assert_eq!(frame,216);}
        if shelf {assert_eq!(frame,120);}
        return
    }
    if args.get(2).is_some_and(|s|matches!(s.as_str(),"green"|"ovation"|"banks")) {
        // Follow the same dive, cut and redeploy as Skyline in the browser.
        // Wait for the natural applause to end before asking for a reply.
        let movie=args[2]=="ovation";
        let quick=args[2]=="banks";
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::RIGHT,key::DOWN,key::SPACE] {press(&mut w,k);}
        w.read(&DeviceInput{keys:key::UP,..idle},&land);
        for n in 0..22100 {
            match n {
                11955=>{w.read(&idle,&land);}
                16935=>press(&mut w,key::SPACE),
                _=>{}
            }
            w.tick(&land,None,&[]);
        }
        app.drive(w);
        let mut end=None;
        let mut frame=0;
        let mut reply=0_f32;
        for n in 1..=10000 {
            let tap=end.is_some_and(|t|n==t+722);
            let keys=if tap {key::J}else{0};
            app.advance(f64::from(n)/120.,&DeviceInput{keys,keys_pressed:keys,..idle});
            let h=app.heard();
            if !movie && !quick && [90,1160,2140,2720,3080].contains(&n) {
                stage.picture_of(&mut app).save(&format!("{dir}/in-{n:04}.png"));
            }
            if h.snow_crowd>0.28 && end.is_none() {
                println!("Skyline contact at {}, applause {:.3}",22100+n,h.snow_crowd);
                end=Some(n);
            }
            let Some(at)=end else{continue};
            let tick=n-at;
            if tick>720 {reply=reply.max(h.snow_crowd);}
            if movie {
                if tick%5==0 && (tick<360 || (720..1080).contains(&tick)) {
                    stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                    frame+=1;
                }
            }else if [0,71,360,808,864,1150].contains(&tick) ||
                !quick && [15,46,92,123,148,211,280,495,670,741,774,792,826,887,940,1020].contains(&tick) {
                stage.picture_of(&mut app).save(&format!("{dir}/green-{tick:04}.png"));
            }
            if tick>=1220 {
                println!("Reply peak {reply}, rest {}",h.snow_crowd);
                assert!(reply>0.3 && h.snow_crowd==0.);
                break
            }
        }
        assert!(end.is_some() && reply>0.3);
        if movie {assert_eq!(frame,144);}
        if movie || quick {return}
        for at in [25610,25930,26480,26610,26810] {
            let mut w=Wheels::free_drive(&land,None);
            w.add_second_player(&land);
            w.begin_snow(&land,3);
            for n in 0..at {
                if matches!(n,0..=3|11958|16938|16939|26370|26371|26510|26511) {
                    let pads=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                        device:Device::Pad as u32,pads:2,
                        pressed:match n {
                            0=>button::RIGHT,1=>button::DOWN,2|16938=>button::A,
                            26370 if i==0=>button::LB,26510 if i==1=>button::LB,_=>0,
                        },
                        left:[0.,if (3..11958).contains(&n) {1.}else{0.}],..Default::default()
                    }));
                    w.read_all(&pads,size.0 as f32,None,&land,guns_core::DT);
                }
                w.tick(&land,None,&[]);
            }
            app.drive(w);
            assert_eq!(app.panes(),2);
            stage.picture_of(&mut app).save(&format!("{dir}/pair-{at}.png"));
        }
        return
    }
    if args.get(2).is_some_and(|s|s=="kit" || s=="depart") {
        // The two passes start stationary. Follow a real push, a left
        // and right edge exchange and the first jump on the same clock.
        let movie=args[2]=="depart";
        let mut frame=0;
        let mut clock=0;
        for (name,ski) in [("board",false),("ski",true)] {
            let mut w=Wheels::free_drive(&land,None);
            w.begin_snow(&land,3);
            if ski {press(&mut w,key::LEFT);}
            app.drive(w);
            let mut air=None;
            let mut hit=None;
            for tick in 0..1600 {
                let mut input=idle;
                if tick==0 {input.keys_pressed=key::SPACE;}
                if tick<140 {input.keys=key::UP;}
                if tick>=788 {input.keys=carve(tick);}
                clock+=1;
                app.advance(f64::from(clock)/120.,&input);
                let h=app.heard();
                let glide=if ski {h.snow_skis}else{h.snow_board};
                if tick>950 && air.is_none() && glide==0. && h.snow_powder==0. && h.snow_wind>0.08 {air=Some(tick);}
                if air.is_some() && hit.is_none() && h.snow_landing>0.5 {hit=Some(tick);}
                let contact=hit.map(|t|tick-t);
                if movie {
                    if tick%5==0 && (tick<240 || (820..940).contains(&tick)) ||
                        contact.is_some_and(|d|d<120 && d%5==0) {
                        stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                        frame+=1;
                    }
                }else if [0,12,25,40,55,72,92,109,130,157,190,220,254,276,819,874,940,1013].contains(&tick)
                    || contact.is_some_and(|d|[0,3,6,10,14,21,32,48,72,96,120].contains(&d)) {
                    stage.picture_of(&mut app).save(&format!("{dir}/{name}-{tick:04}.png"));
                }
                if contact==Some(120) {break}
            }
            println!("{name} take-off {air:?} contact {hit:?}");
            assert!(hit.is_some() && hit>air,"missing landing on {name}");
        }
        if movie {assert_eq!(frame,192);}
        return
    }
    let pendulum=args.get(2).is_some_and(|s|matches!(s.as_str(),"swing"|"pendulum"));
    let outriggers=args.get(2).is_some_and(|s|matches!(s.as_str(),"outriggers"|"throttle"));
    let touches=args.get(2).is_some_and(|s|s=="touch");
    let helmet=touches || args.get(2).is_some_and(|s|s=="wrists" || s=="hands");
    let mitts=args.get(2).is_some_and(|s|matches!(s.as_str(),"mitts"|"fists"));
    let visor=mitts || args.get(2).is_some_and(|s|matches!(s.as_str(),"visor"|"lens"|"clasp"));
    let windup=visor || args.get(2).is_some_and(|s|matches!(s.as_str(),"windup"|"spot"|"indy"|"nose"|"tips"));
    let stomp=args.get(2).is_some_and(|s|matches!(s.as_str(),"stomp"|"heels"|"rebound"));
    let luff=args.get(2).is_some_and(|s|matches!(s.as_str(),"luff"|"ribs"));
    let boxes=args.get(2).is_some_and(|s|matches!(s.as_str(),"boxes"|"jib"));
    let runout=args.get(2).is_some_and(|s|matches!(s.as_str(),"runout"|"brake"|"breath"));
    let slide=args.get(2).is_some_and(|s|matches!(s.as_str(),"slide"|"scrub"));
    if slide || runout || boxes || helmet || windup || stomp || luff || pendulum || outriggers || args.get(2).is_some_and(|s|matches!(s.as_str(),"reel"|"tow"|"carve"|"pass")) {
        let mut frame=0;
        let begin=|gear:&[u32]| {
            let mut w=Wheels::free_drive(&land,None);
            w.begin_snow(&land,3);
            for k in gear.iter().chain([key::SPACE].iter()) {press(&mut w,*k);}
            w
        };
        if outriggers {
            let movie=args[2]=="throttle";
            let samples=[0,100,175,235,268,320,385,420,475,570,765,845,950];
            let mut elapsed=0_u32;
            for view in ["chase","helmet"] {
                let mut w=begin(&[key::RIGHT,key::RIGHT]);
                if view=="helmet" {press(&mut w,key::C);}
                app.drive(w);
                for tick in 0..=950 {
                    let keys=match tick {
                        60..180|840..951=>key::UP,
                        180..250|390..420=>key::RIGHT|key::UP,
                        250..390=>key::LEFT|key::UP,
                        420..465=>key::RIGHT|key::DOWN,
                        465..780=>key::DOWN,
                        _=>0,
                    };
                    let keys_pressed=if tick==800 {key::SPACE}else{0};
                    elapsed+=1;
                    app.advance(f64::from(elapsed)/120.,&DeviceInput{keys,keys_pressed,..idle});
                    let sled=app.heard().snow_sled;
                    assert!(app.in_resort() && sled>=0.19);
                    match tick {
                        175|950=>assert!(sled>0.51,"{view} no drive at {tick}"),
                        385=>assert!(sled>0.68,"{view} no turn under power"),
                        765=>assert!(sled<0.201,"{view} still moving before reverse"),
                        _=>{}
                    }
                    if movie {
                        if (120..480).contains(&tick) && tick%5==0 {
                            let frame=(tick-120)/5;
                            stage.picture_of(&mut app).save(&format!("{dir}/{view}-{frame:04}.png"));
                        }
                    }else if samples.contains(&tick) {
                        stage.picture_of(&mut app).save(&format!("{dir}/{view}-{tick:04}.png"));
                    }
                }
            }
            if !movie {
                let mut w=Wheels::free_drive(&land,None);
                w.add_second_player(&land);
                w.begin_snow(&land,3);
                for n in 0..225 {
                    let party=std::array::from_fn(|i|(i<2).then(||{
                        let pressed=match n {0|1=>button::RIGHT,2=>button::A,3 if i==0=>button::Y,_=>0};
                        let turn=if n<160 {0.}else if i==0 {-0.65}else{0.65};
                        DeviceInput{device:Device::Pad as u32,pads:2,pressed,buttons:pressed,left:[turn,1.],..Default::default()}
                    }));
                    w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
                    w.tick(&land,None,&[]);
                }
                assert_eq!(w.panes(),2);
                app.drive(w);
                stage.picture_of(&mut app).save(&format!("{dir}/split-steering.png"));
            }
            return
        }
        if pendulum {
            let stills=args[2]=="swing";
            let samples=[240,300,320,345,380,405,430,465,490,530,620,730,780,864];
            let mut elapsed=0_u32;
            for view in ["chase","helmet"] {
                let mut w=begin(&[key::RIGHT,key::DOWN]);
                press(&mut w,key::T);
                if view=="helmet" {press(&mut w,key::C);}
                app.drive(w);
                let mut brake_seen=false;
                let mut released=false;
                for tick in 0..=864 {
                    let keys=match tick {
                        300..390=>key::RIGHT,
                        390..480=>key::LEFT,
                        552..744=>key::DOWN,
                        _=>0,
                    };
                    let input=DeviceInput{keys,..idle};
                    elapsed+=1;
                    app.advance(f64::from(elapsed)/120.,&input);
                    let h=app.heard();
                    if tick==364 {assert!(h.wing_brake_r>0.65 && h.wing_brake_l<0.04);}
                    if tick==460 {assert!(h.wing_brake_l>0.65 && h.wing_brake_r<0.04);}
                    if (552..744).contains(&tick) && h.wing_brake_l.max(h.wing_brake_r)>0.65 {
                        brake_seen=true;
                    }
                    if tick>=744 && h.wing_brake_l.max(h.wing_brake_r)<0.15 {released=true;}
                    if tick>=270 {
                        assert!(app.in_resort() && h.snow_wing>0. && h.snow_skis==0. && h.snow_landing==0.,
                            "{view} lost clear flight at {tick}: wing {} skis {} landing {}",
                            h.snow_wing,h.snow_skis,h.snow_landing);
                    }
                    if stills {
                        if samples.contains(&tick) {
                            stage.picture_of(&mut app).save(&format!("{dir}/{view}-{tick:04}.png"));
                        }
                    }else if (270..570).contains(&tick) && tick%5==0 {
                        let frame=(tick-270)/5;
                        stage.picture_of(&mut app).save(&format!("{dir}/{view}-{frame:04}.png"));
                    }
                }
                assert!(brake_seen,"{view} never reached an audible brake state");
                assert!(released,"{view} brake did not release");
            }
            if stills {
                // Two real pads. Opposing banks must stay independent
                // even when both pilots use the helmet camera.
                for stop in [380,412,470] {
                    let mut w=Wheels::free_drive(&land,None);
                    w.add_second_player(&land);
                    w.begin_snow(&land,3);
                    press(&mut w,key::T);
                    let pads=|w:&mut Wheels,pressed,turn:f32| {
                        let party=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                            device:Device::Pad as u32,pads:2,pressed,buttons:pressed,
                            left:[if i==0 {turn}else{-turn},0.],..Default::default()
                        }));
                        w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
                    };
                    for k in [button::RIGHT,button::DOWN,button::A,button::Y] {pads(&mut w,k,0.);}
                    let mut peak=[0_f32;2];
                    for tick in 0..=stop {
                        pads(&mut w,0,match tick {0..300=>0.,300..390=>1.,_=>-1.});
                        w.tick(&land,None,&[]);
                        if (300..380).contains(&tick) {
                            for (i,p) in peak.iter_mut().enumerate() {*p=p.max(w.rumble_for(i)[1]);}
                        }
                    }
                    assert!(peak.iter().all(|v|*v>0.02),"missing bank feedback {peak:?}");
                    app.drive(w);
                    assert!(app.in_resort() && app.panes()==2);
                    stage.picture_of(&mut app).save(&format!("{dir}/pair-{stop:04}.png"));
                }
            }
            return
        }
        if slide {
            // Leave the snow under player control. Detect actual contact
            // and handover in the exact signal the audio worklet sees.
            let stills=args[2]=="slide";
            let mut clock=0;
            for (name,ski,park,sign) in [("board",false,false,1.),("ski",true,false,-1.),
                ("spin",false,true,-1.),("tips",true,true,1.)] {
                if !stills && park {break}
                let mut actions=Vec::new();
                if ski {actions.push(key::LEFT);}
                if !park {actions.extend([key::DOWN;3]);}
                app.drive(begin(&actions));
                let mut hit=None;
                let mut free=None;
                let mut first_air=None;
                for tick in 0..2500 {
                    let mut input=idle;
                    if !park && tick<480 {input.keys=key::UP;}
                    if !park && tick==480 {input.keys_pressed=key::SPACE;}
                    if first_air.is_some_and(|off|(off+4..off+34).contains(&tick)) {
                        input.keys=if sign>0. {key::RIGHT}else{key::LEFT};
                    }
                    if free.is_some_and(|t|t+23==tick) {input.keys_pressed=key::SPACE;}
                    clock+=1;
                    app.advance(f64::from(clock)/120.,&input);
                    let h=app.heard();
                    let edge=if ski {h.snow_skis}else{h.snow_board};
                    if first_air.is_none() && tick>if park {800}else{469} && edge==0. && h.snow_powder==0. && h.snow_wind>0.08 {
                        first_air=Some(tick);
                    }
                    if first_air.is_some() && h.snow_landing>0.6 && hit.is_none() {hit=Some(tick);}
                    let Some(start)=hit else{continue};
                    let t=tick-start;
                    if free.is_none() && t>10 && edge>0. {free=Some(tick);}
                    if stills {
                        if [0,10,20,32,44,56,64,77,89,100,114,126,136,143,144,145,146,160,195,266].contains(&t) {
                            stage.picture_of(&mut app).save(&format!("{dir}/{name}-{t:03}.png"));
                        }
                    }else if t%5==0 {
                        stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                        frame+=1;
                    }
                    if t==295 {break}
                }
                println!("{name}: air {first_air:?} impact {hit:?} riding {free:?}");
                let duration=free.expect("still down")-hit.expect("did not miss the spin");
                assert!((144..=148).contains(&duration),"{name} {duration}");
                if stills && !park {
                    // Leave the gate line after the second jump. A
                    // straight run should finish clear of the spruce.
                    let mut rest=0;
                    for _ in 0..3400 {
                        clock+=1;
                        app.advance(f64::from(clock)/120.,&DeviceInput{keys:key::UP,..idle});
                        let h=app.heard();
                        if h.snow_wind<0.08 {rest+=1;}
                        if rest==290 {break}
                    }
                    assert_eq!(rest,290);
                    stage.picture_of(&mut app).save(&format!("{dir}/{name}-stop.png"));
                }
            }
            if !stills {assert_eq!(frame,120);return}
            for at in [562,625,650,718] {
                let mut w=Wheels::free_drive(&land,None);
                w.add_second_player(&land);
                w.begin_snow(&land,3);
                for n in 0..at {
                    let pads=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                        device:Device::Pad as u32,pads:2,
                        pressed:match n {0 if i==1=>button::LEFT,1..=3=>button::DOWN,4|485=>button::A,_=>0},
                        triggers:if (5..485).contains(&n) {[0.,1.]}else{[0.,0.]},
                        left:if (490..520).contains(&n) {[if i==0 {1.}else{-1.},0.]}else{[0.,0.]},
                        ..Default::default()
                    }));
                    w.read_all(&pads,size.0 as f32,None,&land,guns_core::DT);
                    w.tick(&land,None,&[]);
                }
                app.drive(w);
                assert_eq!(app.panes(),2);
                stage.picture_of(&mut app).save(&format!("{dir}/pair-{at}.png"));
            }
            return
        }
        if runout {
            // Use the timing stripe heard by the worklet. The two riders
            // take slightly different times to reach it from the start.
            let stills=args[2]=="runout";
            let duration=if args[2]=="brake" {415}else{715};
            let mut elapsed=0;
            for (name,ski,switch) in [("board",false,false),("ski",true,false),("reverse",false,true),("back",true,true)] {
                if switch && !stills {break}
                app.drive(begin(if ski {&[key::LEFT,key::DOWN]}else{&[key::DOWN]}));
                let mut end=None;
                let mut peak=0_f32;
                let (mut on,mut boxes,mut third)=(false,0,0);
                for tick in 0..6500 {
                    elapsed+=1;
                    let mut input=idle;
                    if switch && boxes==3 {
                        // Ride out the third feature switch and carry the
                        // other stance through the fourth box and the stop.
                        match tick-third {
                            146=>input.keys_pressed=key::SPACE,
                            147..206=>input.keys=key::RIGHT,
                            _=>{}
                        }
                    }
                    app.advance(f64::from(elapsed)/120.,&input);
                    let h=app.heard();
                    if h.snow_grind>0.2 && !on {
                        boxes+=1;
                        if boxes==3 {third=tick;}
                    }
                    on=h.snow_grind>0.2;
                    if end.is_none() && tick>3950 && h.snow_wind<0.08 {end=Some(tick);}
                    let Some(start)=end else{continue};
                    let t=tick-start;
                    let skid=if ski {h.ski_skid}else{h.board_skid};
                    peak=peak.max(skid);
                    if stills {
                        if [0,20,40,64,90,120,160,200,245,305,350,390,415,455,500,565,630,715].contains(&t) {
                            stage.picture_of(&mut app).save(&format!("{dir}/{name}-{t:03}.png"));
                        }
                    }else if t%5==0 {
                        stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                        frame+=1;
                    }
                    if t==duration {
                        println!("{name} over at {start}, peak {peak:.3}, stopped {skid:.3}");
                        assert!(peak>0.1 && skid==0.);
                        break
                    }
                }
                assert!(end.is_some() && boxes==4);
            }
            if !stills {assert_eq!(frame,if duration==415 {168}else{288});return}
            for at in [4610,4900,5010,5200] {
                let mut w=Wheels::free_drive(&land,None);
                w.add_second_player(&land);
                w.begin_snow(&land,3);
                for n in 0..at {
                    let pads=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                        device:Device::Pad as u32,pads:2,
                        pressed:match n {0 if i==1=>button::LEFT,1=>button::DOWN,2=>button::A,_=>0},
                        ..Default::default()
                    }));
                    w.read_all(&pads,size.0 as f32,None,&land,guns_core::DT);
                    w.tick(&land,None,&[]);
                }
                app.drive(w);
                assert_eq!(app.panes(),2);
                stage.picture_of(&mut app).save(&format!("{dir}/pair-{at}.png"));
            }
            return
        }
        if boxes {
            let stills=args[2]=="boxes";
            let mut elapsed=0_u32;
            for (name,ski) in [("board",false),("ski",true)] {
                let w=begin(if ski {&[key::LEFT,key::DOWN]}else{&[key::DOWN]});
                app.drive(w);
                let mut entries=[0;4];
                let mut exits=[0;4];
                let mut n=0_usize;
                let mut on=false;
                for tick in 1..=5000 {
                    let at=entries[n.saturating_sub(1)];
                    let age=tick-at;
                    let keys=match n {
                        1 if age<=78=>key::UP,
                        2 if age<=78=>key::DOWN,
                        3 if age==146=>key::SPACE,
                        3 if (147..206).contains(&age)=>key::RIGHT,
                        _=>0,
                    };
                    let pressed=if n==3 && age==146 {key::SPACE}
                        else if !ski && n==1 && age==460 || !ski && n==2 && age==440 {key::C}else{0};
                    elapsed+=1;
                    app.advance(f64::from(elapsed)/120.,&DeviceInput{keys,keys_pressed:pressed,..idle});
                    let h=app.heard();
                    let deck=h.snow_grind>0.2;
                    if deck && !on {
                        println!("{name} box {} entered {tick}",n+1);
                        entries[n]=tick;
                        n+=1;
                    }
                    if !deck && on {
                        exits[n-1]=tick;
                        println!("{name} box {n} off {tick}, {} steps on plastic",tick-entries[n-1]);
                    }
                    on=deck;
                    if on {assert_eq!(h.snow_board+h.snow_skis,0.);}
                    if n==0 {continue}
                    let t=tick-entries[n-1];
                    let cut=match (ski,n) {(false,1)=>1,(true,2)=>2,(false,3)=>3,_=>0};
                    if stills {
                        if [4,60,138].contains(&t) || n==3 && [160,196,236,302].contains(&t) || tick==4950 {
                            stage.picture_of(&mut app).save(&format!("{dir}/{name}-{n}-{t:03}.png"));
                        }
                    }else if cut!=0 && t%5==0 && (cut<3 && t<240 || cut==3 && (100..340).contains(&t)) {
                        let k=(cut-1)*48+(t-if cut==3 {100}else{0})/5;
                        stage.picture_of(&mut app).save(&format!("{dir}/{k:04}.png"));
                        frame+=1;
                    }
                }
                assert_eq!(n,4);
                assert!(exits[3]>entries[3]);
            }
            if stills {
                let mut w=Wheels::free_drive(&land,None);
                w.add_second_player(&land);
                w.begin_snow(&land,3);
                for n in 0..=1188 {
                    let pads=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                        device:Device::Pad as u32,pads:2,
                        pressed:match n {0 if i==1=>button::LEFT,1=>button::DOWN,2=>button::A,_=>0},
                        left:[0.,if n<1060 {0.}else if i==0 {1.}else{-1.}],..Default::default()
                    }));
                    w.read_all(&pads,size.0 as f32,None,&land,guns_core::DT);
                    w.tick(&land,None,&[]);
                }
                app.drive(w);
                assert_eq!(app.panes(),2);
                stage.picture_of(&mut app).save(&format!("{dir}/pair.png"));
            }else{assert_eq!(frame,144);}
            return
        }
        if luff {
            // Fly clear of Skyline's first ring, then spend two seconds
            // at trim. Replay the same input from the deck for the helmet.
            let sparse=args[2]=="ribs";
            let mut elapsed=0_u32;
            for view in ["chase","helmet"] {
                let inside=view=="helmet";
                if inside && !sparse {break}
                let samples:&[u32]=if inside {&[0,24,56,78,81,87,143]}
                    else {&[0,15,24,29,36,56,78,81,87,95,111,143]};
                let mut w=begin(&[key::RIGHT,key::DOWN]);
                if inside {press(&mut w,key::C);}
                w.read(&DeviceInput{keys:key::UP,..idle},&land);
                for tick in 0..30*120-5 {
                    if tick==28*120 {w.read(&idle,&land);}
                    w.tick(&land,None,&[]);
                }
                app.drive(w);
                println!("Skyline {view} at 30s, pull after frame 6, release after 78 (24 fps)");
                for n in 0..144 {
                    // Five live steps per picture. Down for exactly 360
                    // ticks, including the initial attached flare.
                    let keys=if (7..=78).contains(&n) {key::DOWN}else{0};
                    for step in 0..5 {
                        elapsed+=1;
                        let input=DeviceInput{keys,keys_pressed:if n==7 && step==0 {keys}else{0},..idle};
                        app.advance(f64::from(elapsed)/120.,&input);
                        let h=app.heard();
                        assert!(app.in_resort() && h.snow_wing>0. && h.snow_skis==0. &&
                            h.snow_grind==0. && h.snow_landing==0.,"{view} lost clear flight at {n}/{step}");
                        for pull in [h.wing_brake_l,h.wing_brake_r] {
                            match n {
                                0..=6 | 84..=143=>assert!(pull<0.01,"{view} brake held at {n}: {pull}"),
                                10..=24=>assert!((0.44..0.46).contains(&pull),"{view} flare at {n}: {pull}"),
                                37..=78=>assert!(pull>0.95,"{view} shallow pull at {n}: {pull}"),
                                _=>{}
                            }
                        }
                    }
                    if !sparse {
                        stage.picture_of(&mut app).save(&format!("{dir}/{n:04}.png"));
                    }else if samples.contains(&n) {
                        let h=app.heard();
                        println!("{view} {n:03} brakes {:.2}/{:.2} flutter {:.2}/{:.2} flow {:.2}",
                            h.wing_brake_l,h.wing_brake_r,h.wing_luff_l,h.wing_luff_r,h.wing_flow);
                        stage.picture_of(&mut app).save(&format!("{dir}/{view}-{n:03}.png"));
                    }
                }
            }
            return
        }
        if stomp {
            // Frame zero is the last instant before a fresh flip command.
            // Sample the movie every three ticks (40 fps), but retain the
            // individual simulation steps on each side of contact in heels.
            let near=args[2]=="rebound";
            let samples=if near {&[-6,0,18,48][..]}else{&[-111,-72,-45,-18,-6,-1,0,1,3,9,18,48][..]};
            let mut elapsed=0_u32;
            for (name,ski,push) in [
                ("b-front",false,key::UP),("b-back",false,key::DOWN),
                ("s-front",true,key::UP),("s-back",true,key::DOWN),
            ] {
                let (lip,landing)=if ski {ski_arc}else{board_arc};
                let mut w=begin(if ski {&[key::LEFT]}else{&[]});
                if near {press(&mut w,key::C);}
                for done in 1..=landing-114 {
                    w.tick(&land,None,&[]);
                    if done>=lip-3 {
                        assert_eq!(w.rumble_for(0)[1]>0.,done<lip,"{name} takeoff at tick {done}");
                    }
                }
                app.drive(w);
                println!("{name} at {frame}, touchdown at {} (40 fps)",frame+37);
                for offset in -113..=72 {
                    // This step starts with 111 ticks to land. A tap gives
                    // the flip edge without a sustained tuck, brake or yaw.
                    let input=DeviceInput{keys_pressed:if offset== -110 {push}else{0},..idle};
                    elapsed+=1;
                    app.advance(f64::from(elapsed)/120.,&input);
                    assert!(app.in_resort());
                    let h=app.heard();
                    let glide=if ski {h.snow_skis}else{h.snow_board};
                    assert_eq!(glide>0.,offset>=0,"{name} unexpected snow contact at T{offset:+}");
                    if near || args[2]=="heels" {
                        if let Some(i)=samples.iter().position(|&t|t==offset) {
                            stage.picture_of(&mut app).save(&format!("{dir}/{name}-{i:02}-t{offset:+04}.png"));
                        }
                    }else if offset%3==0 {
                        stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                    }
                    if offset%3==0 {frame+=1;}
                }
            }
            return
        }
        // Ride into switch by landing a half turn. Check contact through
        // the runout, beyond the short vibration a crash can also produce.
        let enter_switch=|w:&mut Wheels,ski:bool,until:u32| {
            let arc=if ski {ski_arc}else{board_arc};
            for tick in 0..until {
                if tick==arc.0 || tick==arc.0+59 {
                    w.read(&park_input(ski,"180",arc,tick),&land);
                }
                w.tick(&land,None,&[]);
                let done=tick+1;
                if done>=arc.0-5 {
                    assert_eq!(w.rumble_for(0)[1]>0.,!(arc.0..arc.1).contains(&done),
                        "switch approach lost contact at tick {done}");
                }
            }
        };
        // Measure the next lip and touchdown in a silent straight pass.
        // The actual take starts from the same route and replays the 180.
        let next_jump=|gear:&[u32]| {
            let ski=!gear.is_empty();
            let mut w=begin(gear);
            let runout=if ski {ski_arc.1}else{board_arc.1}+48;
            enter_switch(&mut w,ski,runout);
            let mut lip=None;
            for done in runout+1..3600 {
                w.tick(&land,None,&[]);
                if w.rumble_for(0)[1]==0. {
                    lip.get_or_insert(done);
                }else if let Some(start)=lip {
                    assert!((180..=320).contains(&(done-start)),"second jump {start}..{done}");
                    return (start,done)
                }
            }
            panic!("missing second jump for ski={ski}");
        };
        if args[2]=="tips" {
            ski_grabs::capture(dir,&mut app,&mut stage,[ski_arc,next_jump(&[key::LEFT])],
                args.get(3).map(String::as_str),|name,helmet,until| {
                let mut w=begin(&[key::LEFT]);
                if helmet {press(&mut w,key::C);}
                // Land the same 180 before choosing the grip for jump two.
                enter_switch(&mut w,true,until);
                for _ in 0..tip(name) {press(&mut w,key::J);}
                w
            },|name,arc,tick|park_input(true,name,arc,tick));
            return
        }
        if matches!(args[2].as_str(),"indy"|"nose") {
            indy::capture(dir,&mut app,&mut stage,[board_arc,next_jump(&[])],&args[2..],|name,helmet,until| {
                let mut w=begin(&[]);
                if helmet {visor_controls(&mut w,name);}else if name=="b-nose" {press(&mut w,key::J);}
                // The first cut stops before the 180. The second rides it out.
                enter_switch(&mut w,false,until);
                w
            },|name,arc,tick|park_input(false,name,arc,tick));
            return
        }
        let second=if mitts {[next_jump(&[]),next_jump(&[key::LEFT])]}else{[board_arc,ski_arc]};
        let cuts:&[(&str,&[u32],u32,u32)]=if touches {
            &[("chase",&[key::LEFT],769,59),("helmet",&[key::LEFT],769,59)]
        }else if mitts {
            &[
                ("b-indy",&[],board_arc.0-55,64),
                ("s-double",&[key::LEFT],ski_arc.0-55,64),
                ("b-switch",&[],second[0].0-55,80),
                ("s-switch",&[key::LEFT],second[1].0-55,80),
            ]
        }else if args[2]=="clasp" {
            &[
                ("b-indy",&[],board_arc.0-55,64),
                ("s-double",&[key::LEFT],ski_arc.0-55,64),
            ]
        }else if visor {
            &[
                ("b-nose",&[],board_arc.0-55,64),
                ("b-tail",&[],board_arc.0-55,64),
                ("s-left",&[key::LEFT],ski_arc.0-55,64),
                ("s-right",&[key::LEFT],ski_arc.0-55,64),
            ]
        }else if windup {
            &[
                ("b540",&[],board_arc.0-55,64),
                ("s540",&[key::LEFT],ski_arc.0-55,64),
                ("b180",&[],board_arc.0-45,60),
                ("s180",&[key::LEFT],ski_arc.0-45,60),
            ]
        }else if helmet {
            &[
                ("poles",&[key::LEFT],0,26),
                ("ski-turn",&[key::LEFT],770,59),
                ("ski-grab",&[key::LEFT],1155,44),
                ("skate",&[],0,25),
                ("board-turn",&[],770,59),
                ("nose",&[],1155,44),
                ("toggle",&[key::RIGHT],3600,55),
            ]
        }else if args[2]=="tow" {
            &[("balance",&[key::RIGHT,key::DOWN],11770,282)]
        }else if args[2]=="pass" {
            // Give the skier in the left lane a head start, then catch up.
            &[("public",&[],70,324)]
        }else if args[2]=="carve" {
            &[("ski-turn",&[key::LEFT],735,86),("board-turn",&[],735,86)]
        }else{&[
            ("poles",&[key::LEFT],0,36),
            ("edge",&[key::LEFT],886,34),
            ("skate",&[],0,36),
            ("grab",&[],1106,69),
            ("wing",&[key::RIGHT,key::DOWN],7264,65),
            ("wire",&[key::RIGHT,key::DOWN],11926,54),
        ]};
        for &(name,gear,skip,count) in cuts {
            let mut w=begin(gear);
            if visor {
                visor_controls(&mut w,name);
            }else if helmet && name!="chase" {
                let sub=match name {"nose"|"ski-grab"=>Some(key::J),"toggle"=>Some(key::SPACE),_=>None};
                for k in [Some(key::C),sub].into_iter().flatten() {
                    w.read(&DeviceInput{keys_pressed:k,..idle},&land);
                    w.read(&idle,&land);
                }
            }
            let keys=|tick|match name {
                "nose"|"ski-grab" if (1186..1290).contains(&tick)=>key::SPACE,
                "toggle" if (3632..3692).contains(&tick)=>key::RIGHT,
                "toggle" if (3693..3753).contains(&tick)=>key::LEFT,
                "toggle" if (3772..3846).contains(&tick)=>key::DOWN,
                "ski-turn"|"board-turn"|"chase"|"helmet"=>carve(tick),
                "public" if tick<410=>key::DOWN,
                "public" if tick<1200=>key::UP,
                "poles"|"skate"=>key::UP,
                "edge" if (945..1040).contains(&tick)=>key::LEFT,
                "grab" if (1186..1245).contains(&tick)=>key::RIGHT|key::SPACE,
                "wing"|"wire"|"balance" if tick<11955=>key::UP,
                "balance" if (12180..12200).contains(&tick)=>key::RIGHT,
                "balance" if (12340..12360).contains(&tick)=>key::LEFT,
                _=>0,
            };
            w.read(&DeviceInput{keys:keys(0),..idle},&land);
            let ski=!gear.is_empty();
            let grab=name.ends_with("180");
            let switch=name.ends_with("-switch");
            let (lip,landing)=if switch {second[usize::from(ski)]}else if ski {ski_arc}else{board_arc};
            if switch {
                enter_switch(&mut w,ski,skip);
                println!("{name} takes off at {lip}, lands at {landing}");
            }else{
                for _ in 0..skip {w.tick(&land,None,&[]);}
            }
            app.drive(w);
            println!("{name} at {frame}");
            for n in 0..count {
                for i in 0..5 {
                    let tick=frame*5+i+1;
                    let now=skip+n*5+i;
                    let input=if windup {park_input(ski,name,(lip,landing),now)}else{DeviceInput{keys:keys(now),..idle}};
                    app.advance(f64::from(tick)/120.,&input);
                    if windup {
                        // A crash produces a landing thump and sliding powder,
                        // but only a clean ride-out restores the base on snow.
                        let h=app.heard();
                        let glide=if ski {h.snow_skis}else{h.snow_board};
                        let done=now+1;
                        assert_eq!(glide>0.,!(lip..landing).contains(&done),
                            "{name} unexpected contact at tick {done}, glide {glide}");
                    }
                }
                assert!(app.in_resort());
                if matches!(args[2].as_str(),"carve"|"windup") {
                    // Sample the worklet inputs at the exact tick of the picture.
                    // A quiet edge alone cannot tell a fall from a clean jump.
                    let h=app.heard();
                    let (contact,skid)=if ski {(h.snow_skis,h.ski_skid)}
                        else {(h.snow_board,h.board_skid)};
                    let tick=skip+(n+1)*5;
                    println!("{name} frame={frame:04} tick={tick} contact={contact:.3} skid={skid:.3} powder={:.3} landing={:.3}",
                        h.snow_powder,h.snow_landing);
                }
                if matches!(args[2].as_str(),"spot"|"lens"|"clasp"|"fists") {
                    // Include both profiles of the windup spin, plus the
                    // hand closing and releasing on the shorter grab.
                    let samples:&[u32]=if switch {&[9,15,20,24,29,35,41,48,55,62,72]}
                        else if visor {&[9,14,20,24,29,35,44,52]}
                        else if grab {&[5,10,16,21,29,45,55]}else{&[6,9,16,22,29,40,55]};
                    if samples.contains(&n) {
                        stage.picture_of(&mut app).save(&format!("{dir}/{name}-{n:02}.png"));
                    }
                }else if touches {
                    // Five ticks per picture. Frame 21 is the left pole
                    // at the edge change, frame 51 the corresponding right.
                    if matches!(n,17..=24|47..=54) {
                        stage.picture_of(&mut app).save(&format!("{dir}/{name}-{n:02}.png"));
                    }
                }else if args[2]=="hands" {
                    let samples=match name {
                        "poles"|"skate"=>[0,5,10,19],
                        "toggle"=>[0,16,29,46],
                        "nose"|"ski-grab"=>[3,15,24,38],
                        _=>[2,16,24,42],
                    };
                    if samples.contains(&n) {
                        stage.picture_of(&mut app).save(&format!("{dir}/{name}-{n}.png"));
                    }
                }else{
                    stage.picture_of(&mut app).save(&format!("{dir}/{frame:04}.png"));
                }
                frame+=1;
            }
        }
        return
    }
    // Exercise the outer input router too. Tab normally opens the flight controls.
    let mut frame=0;
    let mut key_frame=|app:&mut App,keys:u32| {
        frame+=1;
        app.advance(f64::from(frame)/60.,&DeviceInput {keys,keys_pressed:keys,..idle});
    };
    for _ in 0..36 {key_frame(&mut app,0);}
    for k in [key::TAB,0,key::LEFT,0,key::ENTER,0] {key_frame(&mut app,k);}
    assert!(app.in_resort(),"Free Drive should reach Refinery Park");
    stage.picture_of(&mut app).save(&format!("{dir}/ready.png"));
    key_frame(&mut app,key::TAB);
    assert!(!app.in_resort(),"Tab should return to Free Drive");
    let mut w=Wheels::free_drive(&land,None);
    press(&mut w,key::TAB);
    press(&mut w,key::LEFT);
    press(&mut w,key::ENTER);
    let review=args.get(2).is_some_and(|s|s=="composition");
    let snap=|stage:&mut Stage,app:&mut App,w:Wheels,name:&str| {
        if review && !matches!(name,"park"|"visor-tip"|"visor-tail"|"outside-ski"|"heel-edge"|"edge-view"|
            "glide"|"chair-view"|"arch"|"pair"|"two-helmets"|"dual-tow"|"windup"|"spin") {return}
        app.drive(w);
        assert!(app.in_resort());
        stage.picture_of(app).save(&format!("{dir}/{name}.png"));
    };
    press(&mut w,key::SPACE);
    for n in 0..1260 {
        if n==1186 {w.read(&DeviceInput {keys:key::RIGHT|key::SPACE,..idle},&land);}
        w.tick(&land,None,&[]);
    }
    snap(&mut stage,&mut app,w,"park");
    // Match these exact frames in the spot and lens reviews. The tail
    // and tip pass back under the rider while the camera looks downhill.
    for (ski,shot,frame,name) in [
        (false,"b540",9,"windup"),(true,"s540",29,"spin"),
        (false,"b-tail",35,"visor-tail"),(true,"s-right",20,"visor-tip"),
    ] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        if ski {press(&mut w,key::LEFT);}
        press(&mut w,key::SPACE);
        if tip(shot)>0 {visor_controls(&mut w,shot);}
        let arc=if ski {ski_arc}else{board_arc};
        for n in 0..arc.0-55+(frame+1)*5 {
            w.read(&park_input(ski,shot,arc,n),&land);
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    snap(&mut stage,&mut app,chair_pair(1280),"chair-pair");
    for (ski,ticks,inside,name) in [(false,90,false,"chair"),(true,3300,false,"chair-ski"),(false,5600,true,"chair-view")] {
        snap(&mut stage,&mut app,chair_solo(ski,ticks,inside),name);
    }
    let mut w=Wheels::free_drive(&land,None);
    w.begin_snow(&land,3);
    press(&mut w,key::SPACE);
    for n in 0..1410 {
        if n==1186 {w.read(&DeviceInput {keys:key::RIGHT|key::SPACE,..idle},&land);}
        if n==1245 {w.read(&idle,&land);}
        w.tick(&land,None,&[]);
    }
    snap(&mut stage,&mut app,w,"landed");
    for (ticks,release,name) in [(1244,1245,"release"),(1220,1216,"off-axis"),(1380,1216,"missed"),(5100,1245,"scores")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::J,key::SPACE] {press(&mut w,k);}
        for n in 0..ticks {
            if n==1186 {w.read(&DeviceInput {keys:key::RIGHT|key::SPACE,..idle},&land);}
            if n==release {w.read(&idle,&land);}
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    for inside in [false,true] {
        let mut w=Wheels::free_drive(&land,None);
        w.add_second_player(&land);
        w.begin_snow(&land,3);
        if inside {
            let gear=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                device:Device::Pad as u32,pressed:if i==0 {button::LEFT}else{0},..Default::default()
            }));
            w.read_all(&gear,size.0 as f32,None,&land,guns_core::DT);
        }
        for n in 0..1005 {
            if matches!(n,0|1|945) {
                let party=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                    device:Device::Pad as u32,
                    pressed:if n==0 {button::A}else if inside && n==1 {button::Y}else{0},
                    left:if n==945 {[if i==0 {-1.}else{1.},0.]}else{[0.;2]},
                    ..Default::default()
                }));
                w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
            }
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,if inside {"two-helmets"}else{"two-edges"});
    }
    for (ski,ticks,helmet,name) in [
        (true,853,false,"outside-ski"),
        (true,894,false,"cross-over"),
        (true,980,false,"return-ski"),
        (false,853,false,"toe-edge"),
        (false,980,false,"heel-edge"),
        (false,980,true,"edge-view"),
    ] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        if ski {press(&mut w,key::LEFT);}
        if helmet {press(&mut w,key::C);}
        press(&mut w,key::SPACE);
        for n in 0..ticks {
            w.read(&DeviceInput {keys:carve(n),..idle},&land);
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    for (ski,snow,turn,ticks,name) in [
        (true,false,key::LEFT,1010,"carve"),
        (false,true,key::RIGHT,1010,"spray"),
        (false,true,key::DOWN,1040,"stop"),
        (false,false,0,1385,"touch"),
    ] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        if ski {press(&mut w,key::LEFT);}
        if snow {press(&mut w,key::T);}
        press(&mut w,key::SPACE);
        for n in 0..ticks {
            if n==945 {w.read(&DeviceInput {keys:turn,..idle},&land);}
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    for (ski,ticks,name) in [(true,54,"plant"),(false,46,"pump"),(true,810,"tuck"),(false,1220,"bend")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::DOWN,key::DOWN,key::DOWN] {press(&mut w,k);}
        if ski {press(&mut w,key::LEFT);}
        press(&mut w,key::SPACE);
        w.read(&DeviceInput {keys:key::UP,..idle},&land);
        for _ in 0..ticks {w.tick(&land,None,&[]);}
        snap(&mut stage,&mut app,w,name);
    }
    // With no lateral correction the left starting lane clips the
    // third ring. Follow the same line through impact and recovery.
    for (ticks,name) in [(7310,"arch"),(7432,"brush"),(7520,"refill")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::RIGHT,key::DOWN,key::SPACE] {press(&mut w,k);}
        w.read(&DeviceInput{keys:key::UP,..idle},&land);
        for _ in 0..ticks {w.tick(&land,None,&[]);}
        snap(&mut stage,&mut app,w,name);
    }
    for (ticks,name) in [(11935,"reach"),(12235,"lean"),(12493,"saddle"),(12465,"pop"),(12974,"leave")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::RIGHT,key::DOWN,key::SPACE] {press(&mut w,k);}
        w.read(&DeviceInput{keys:key::UP,..idle},&land);
        for n in 0..ticks {
            match n {
                11955|12200|12360=>{w.read(&idle,&land);},
                12180=>{w.read(&DeviceInput{keys:key::RIGHT,..idle},&land);},
                12340=>{w.read(&DeviceInput{keys:key::LEFT,..idle},&land);},
                12430 if name=="pop"=>press(&mut w,key::SPACE),
                _=>{}
            }
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    {
        let mut w=Wheels::free_drive(&land,None);
        w.add_second_player(&land);
        w.begin_snow(&land,3);
        for (pressed,lean,ticks) in [(button::RIGHT,0.,0),(button::DOWN,0.,0),(button::A,0.,0),
            (0,1.,11955),(0,0.,325)] {
            let party=std::array::from_fn(|i|(i<2).then_some(DeviceInput{
                device:Device::Pad as u32,pressed,left:[0.,lean],..Default::default()
            }));
            w.read_all(&party,size.0 as f32,None,&land,guns_core::DT);
            for _ in 0..ticks {w.tick(&land,None,&[]);}
        }
        snap(&mut stage,&mut app,w,"dual-tow");
    }
    for (ticks,name) in [(8170,"meadow"),(10620,"final"),(11010,"flare"),(11600,"rollout")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::RIGHT,key::SPACE,key::SPACE] {press(&mut w,k);}
        for n in 0..ticks {
            if n==10950 {w.read(&DeviceInput {keys:key::DOWN,..idle},&land);}
            if n==11015 {w.read(&idle,&land);}
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    for (ticks,name) in [(4320,"shelf"),(4700,"claim")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in [key::LEFT,key::LEFT,key::SPACE] {press(&mut w,k);}
        for n in 0..ticks {
            if [910,2100,3180].contains(&n) {press(&mut w,key::SPACE);}
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
    for (name,keys) in [("roster",vec![key::LEFT,key::LEFT]),("vlogger",vec![key::LEFT,key::LEFT,key::J,key::J]),("rival",vec![key::J,key::SPACE])] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for k in keys {press(&mut w,k);}
        snap(&mut stage,&mut app,w,name);
    }
    for (gear,name) in [(3,"sled"),(4,"groomer"),(5,"bus"),(6,"heli"),(7,"pilot"),(8,"guide")] {
        let mut w=Wheels::free_drive(&land,None);
        w.begin_snow(&land,3);
        for _ in 1..gear {press(&mut w,key::RIGHT);}
        press(&mut w,key::SPACE);
        if gear==4 {press(&mut w,key::SPACE);}
        if gear<6 {w.read(&DeviceInput{keys:key::UP,..idle},&land);}
        for _ in 0..if gear==8 {960}else{540} {w.tick(&land,None,&[]);}
        snap(&mut stage,&mut app,w,name);
    }
    for (name,gear,run,ticks) in [("start",0,0,0),("glide",2,0,1750),("powder",0,2,460),("pair",1,0,0)] {
        let mut w=Wheels::free_drive(&land,None);
        if name=="pair" {w.add_second_player(&land);}
        press(&mut w,key::TAB);
        press(&mut w,key::K);
        for _ in 0..gear {press(&mut w,key::RIGHT);}
        press(&mut w,key::ENTER);
        if name=="pair" {
            let guest = DeviceInput {device:Device::Pad as u32, pressed:button::A, ..Default::default()};
            w.read_all(&[Some(idle), Some(guest), None, None],1920.,None,&land,0.);
        }
        for _ in 0..run {press(&mut w,key::DOWN);}
        if name=="powder" {press(&mut w,key::T);}
        if ticks>0 {press(&mut w,key::SPACE);}
        for n in 0..ticks {
            if n==490 && gear==2 {press(&mut w,key::SPACE);}
            w.tick(&land,None,&[]);
        }
        snap(&mut stage,&mut app,w,name);
    }
}
