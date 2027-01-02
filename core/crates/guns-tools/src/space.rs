//! `guns space FOLDER [WIDTHxHEIGHT] [tv]` renders the six space viewpoints: beside the moored ship, far off with the whole
//! rock, low over the ground, at the tunnel mouth, inside the haulage tunnel, and inside the cavern.

use crate::offscreen::Stage;
use guns_app::mine::table::space as n;
use guns_app::{App, Plain};
use guns_core::{Quat, V3};
use guns_render::Quality;

/// Turn just one camera away from the ship and change its exposure. Compare every pixel outside that cut,
/// including unused quadrants and the divider at the original display scale.
fn pane_isolation(dir:&str,size:(u32,u32),quality:Quality,count:usize) {
    let picture=|exposure| {
        let mut app=App::new(Box::new(Plain),b"begun yes\n",false);
        app.set_shape(size);
        app.advance(0.,&Default::default());
        app.fly_to(guns_app::Go::MineLink,&Default::default());
        let mut stage=Stage::open(size,quality);
        stage.settle_space(&mut app);
        let mut views=vec![app.space().unwrap().show(0.);count];
        views[count-1].exposure=exposure;
        if exposure > 1. {
            views[count-1].camera.att = Quat::from_heading_pitch_bank(1.1,0.7,0.);
        }
        let mut frame=|| stage.picture_by(|r,t| r.space.draw_panes(&r.gpu,&views,size,t),
            &guns_render::Overlay::new(size));
        frame();
        frame()
    };
    let lo=picture(0.05);
    let hi=picture(30.);
    let name=format!("{dir}/panes-{}-{}-{count}",size.0,size.1);
    hi.save(&format!("{name}.png"));
    let rects=guns_render::panes::cut(size,count);
    let mut changed=vec![0usize;count+1];
    for y in 0..size.1 {
        for x in 0..size.0 {
            let i=rects.iter().position(|&[a,b,w,h]|x>=a && x<a+w && y>=b && y<b+h).unwrap_or(count);
            let j=4*(y*size.0+x) as usize;
            if hi.rgba[j..j+3]!=lo.rgba[j..j+3] {changed[i]+=1;}
            if i==count {assert_eq!(hi.rgba[j..j+3],[0;3],"lit divider at {x},{y}");}
        }
    }
    println!("{name} changed pixels by pane, then divider {changed:?}");
    assert!(changed[count-1]>0);
    assert!(changed.iter().enumerate().all(|(i,&n)|i==count-1 || n==0));
}

pub fn run(args: &[String]) {
    if args.first().map(String::as_str) == Some("bench") {
        return bench(&args[1..]);
    }
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let tv = args.iter().any(|a| a == "tv");
    let quality = if tv { Quality { scale: 1.0, ..Quality::TV } } else { Quality { scale: 1.0, ..Quality::MAC } };
    let quality = if args.iter().any(|arg| arg == "native") {
        if tv { Quality::TV } else { Quality::MAC }
    } else { quality };
    if args.iter().any(|a|a=="isolation") {
        let count=if args.iter().any(|a|a=="four") {4} else if args.iter().any(|a|a=="three") {3} else {2};
        return pane_isolation(dir,size,quality,count);
    }
    let mut stage = Stage::open(size, quality);
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.set_shape(size);
    app.advance(0.0, &Default::default());
    if args.iter().any(|arg| arg=="haul") {
        use guns_app::mine::link::freight_sticks;
        let mut host = App::new(Box::new(Plain),b"begun yes\nmine-bank 30\n",false);
        for game in [&mut host,&mut app] {
            game.set_shape(size);
            game.fly_to(guns_app::Go::MineLink,&Default::default());
        }
        let mut loaded = [false;2];
        let mut approach = [false;2];
        for frame in 0..1800 {
            let time = f64::from(frame)/60.;
            for (i,game) in [&mut host,&mut app].into_iter().enumerate() {
                let hands = if frame==0 { Default::default() }
                    else { freight_sticks(game.space().unwrap(),i,&mut loaded[i]) };
                game.advance(time,&hands);
            }
            assert!(host.link_receive(true,&app.link_packet(false,time)));
            assert!(app.link_receive(false,&host.link_packet(true,time)));
            let bank = host.space().unwrap().banked_ore;
            assert_eq!(bank,app.space().unwrap().banked_ore);
            for (i,game) in [&mut host,&mut app].into_iter().enumerate() {
                let s = game.space().unwrap();
                let pod = &s.pods[i];
                let d = (pod.ship.pos-s.freight_lane().0).length();
                let scene = if frame==120 { "claim" }
                    else if loaded[i] && !approach[i] && d<74. {
                        approach[i]=true;
                        "approach"
                    } else if bank==54 { "unloaded" }
                    else { continue };
                stage.settle_space(game);
                stage.picture_of(game).save(&format!("{dir}/{scene}-{i}.png"));
                println!("{frame} pilot {i} {scene} bank={bank} {} triangles",stage.renderer_space_cost().triangles);
            }
            if bank==54 { break; }
        }
        assert_eq!(approach,[true,true]);
        assert_eq!(app.space().unwrap().banked_ore,54);
        return;
    }
    if args.iter().any(|arg| arg == "works") {
        println!("{} {}x{} TV={tv}", stage.device_name(),size.0,size.1);
        app.fly_to(guns_app::Go::MineLink, &Default::default());
        stage.settle_space(&mut app);
        stage.picture_of(&mut app).save(&format!("{dir}/launch.png"));
        let cost = stage.renderer_space_cost();
        println!("launch {} triangles {} calls",cost.triangles,cost.calls);
        if args.iter().any(|arg| arg=="fleet") {
            use guns_app::mine::site::Contact;
            for _ in 0..120*100 {
                let mine=app.space_mut().unwrap();
                mine.tick();
                if mine.shift.as_ref().unwrap().watch.contact==Contact::ConfirmedRaider {break;}
            }
            let view=app.space().unwrap().show(1.);
            for (name,class,range) in [("pod",0,9.),("cabin",0,3.5),("stern",0,8.),("tug",3,8.),("scout",1,6.),("heavy",2,12.)] {
                let (aim,att)=if class==0 {
                    let p=&view.pods[0];
                    (p.pos,p.att)
                } else {
                    let d=view.drones.iter().find(|d|if class==3 {d.class==0} else {d.class==class && d.hostile}).unwrap();
                    (d.pos,d.att)
                };
                let aim=if name=="cabin" {aim+att.up()*0.51+att.forward()*0.39} else {aim};
                let side=if matches!(name,"stern"|"tug") {-0.95} else {0.82};
                let eye=aim+(att.forward()*side+att.right()*0.63+att.up()*0.36)*range;
                app.space_mut().unwrap().place_camera(eye,Quat::look(aim-eye,att.up()),[0.;6],1.);
                stage.settle_space(&mut app);
                stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
            }
            return;
        }
        if args.iter().any(|arg| arg=="freight") {
            let mine = app.space_mut().unwrap();
            mine.restore_bank(30);
            let (centre,axis,up) = mine.freight_lane();
            let side = axis.cross(up);
            for (name,eye,load) in [
                ("outbound",mine.pods[0].ship.pos,0),
                ("freight",centre-axis*102.+side*47.+up*24.,12),
                ("throat",centre+axis*45.-up*4.,12),
                ("pass",centre-axis*7.,0),
            ] {
                let mine = app.space_mut().unwrap();
                mine.pods[0].cargo_ore = load;
                let aim = if load==0 { mine.objective_for(0).0 } else { centre };
                mine.place_camera(eye,Quat::look(aim-eye,up),[0.;6],1.);
                stage.settle_space(&mut app);
                stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
                println!("{name} {} triangles",stage.renderer_space_cost().triangles);
            }
            return;
        }
        if args.iter().any(|arg|arg=="returning") {
            app.space_mut().unwrap().restore_bank(12);
            stage.settle_space(&mut app);
            stage.picture_of(&mut app).save(&format!("{dir}/returning.png"));
            return;
        }
        let mine = app.space().unwrap();
        let n = mine.rock.mouth_out;
        let f = -mine.rock.bores[0].across.reject(n).unit();
        let m = mine.rock.mouth;
        let a = mine.rock.works();
        let x = n.cross(f);
        let site = m - x*31. - f*42.;
        let drone = m - x*63.5 - f*50. + n*21.;
        for (name, eye, aim, up) in [
            ("tender", drone + x*12. + f*7. - n*5., drone, n),
            ("face", site - f*18. + n*9., site, n),
            ("survey", mine.rock.belt()[0].0 - f*128. + x*56. + n*16., mine.rock.belt()[0].0, n),
            ("gallery", a[3]-x*39.+n*6., a[3]+f*42., n),
            ("belt", m + n*130., mine.rock.belt()[0].0, n),
            ("yard", m - f * 158. + n * 132., m + f * 73., n),
            ("arches", m - f*118. + n*48., m+f*46.+n*39.,n),
            ("return", a[0]-f*12.,m-f*115.+n*44.,n),
            ("west", a[0] - f * 65. + n * 10., a[1], n),
            ("east", a[6] - f * 52., a[5], n),
            ("vault", a[2], a[3], n),
            ("shaft", a[7], a[3], n),
        ] {
            let game = app.space_mut().unwrap();
            game.place_camera(eye, Quat::look(aim-eye, up), [0.; 6], 1.);
            stage.settle_space(&mut app);
            stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
            let cost = stage.renderer_space_cost();
            println!("{name} {} triangles {} calls",cost.triangles,cost.calls);
        }
        return;
    }
    if args.iter().any(|arg| arg == "reconnect") {
        let start = std::time::Instant::now();
        app.fly_to(guns_app::Go::MineLink, &Default::default());
        println!("cold shift {:.2} ms", start.elapsed().as_secs_f64() * 1e3);
        let mut counts = Vec::new();
        for shot in ["fresh", "cut", "rejoined"] {
            if shot == "cut" {
                let mine = app.space().unwrap();
                let at = mine.objective_for(0).0;
                assert!(mine.rock.carve(at, 18.0));
                assert!(mine.rock.field(at, 0.0) > 15.0);
            } else if shot == "rejoined" {
                let start = std::time::Instant::now();
                app.reset_link();
                println!("cached shift {:.2} ms", start.elapsed().as_secs_f64() * 1e3);
                assert_eq!(app.space().unwrap().rock.carve_count(), 0);
            }
            stage.settle_space(&mut app);
            stage.picture_of(&mut app).save(&format!("{dir}/{shot}.png"));
            counts.push(stage.renderer_space_cost().triangles);
        }
        println!("fresh, cut, rejoined triangles {counts:?}");
        assert_ne!(counts[0], counts[1], "excavation must change the drawn mesh");
        assert_eq!(counts[0], counts[2], "the new shift still shows the previous excavation");
        return;
    }
    if args.iter().any(|arg| arg == "link") {
        let mut peer = App::new(Box::new(Plain), b"begun yes\n", false);
        for game in [&mut app, &mut peer] {
            game.set_shape(size);
            game.fly_to(guns_app::Go::MineLink, &Default::default());
        }
        stage.settle_space(&mut app);
        stage.picture_of(&mut app).save(&format!("{dir}/link-wait.png"));
        if args.iter().any(|arg|arg=="handover") {
            use guns_core::{Device,DeviceInput,button,key};
            let mut save=String::new();
            let mut receipt=None;
            for frame in 0..2500 {
                let t=f64::from(frame)/60.;
                app.link_trial(true);
                peer.link_trial(false);
                assert!(app.link_receive(true,&peer.link_packet(false,t)));
                assert!(peer.link_receive(false,&app.link_packet(true,t)));
                if let Some(bytes)=app.unsaved() {save=bytes;}
                let s=app.space().unwrap();
                let yard=s.shift.as_ref().unwrap();
                if s.banked_ore==12 && yard.loaded() {
                    receipt=Some((s.rock.carve_count(),yard.balance()));
                    break;
                }
            }
            let (cuts,balance)=receipt.unwrap();
            println!("parked {cuts} cuts {balance:?} profile {} bytes",save.len());
            app=App::new(Box::new(Plain),save.as_bytes(),false);
            app.set_shape(size);
            app.advance(0.,&Default::default());
            app.fly_to(guns_app::Go::MineLink,&Default::default());
            peer.reset_link();
            let mut synced=None;
            let mut voted=false;
            let mut presented=false;
            let mut joins=0;
            for frame in 0..7000 {
                let t=f64::from(frame)/10.;
                let mut a=DeviceInput {device:Device::Keyboard as u32,..Default::default()};
                let mut b=DeviceInput {device:Device::Remote as u32,..Default::default()};
                if synced==Some(frame-45) {
                    a.keys_pressed=key::I;
                    // With the ring in the left hand, physical right becomes up.
                    b.buttons=button::PLAY_PAUSE | button::RIGHT;
                    b.pressed=button::RIGHT;
                }
                let s=app.space().unwrap();
                if s.lease==1 && s.watching(0) && s.shift.as_ref().unwrap().plant.concentrate_g>=96000 {
                    if !voted {a.keys_pressed=key::SPACE; voted=true;}
                    else if !presented {b.pressed=button::CLICK; presented=true;}
                }
                app.advance(t,&a);
                peer.advance(t,&b);
                assert!(app.link_receive(true,&peer.link_packet(false,t)));
                let packet=app.link_packet(true,t);
                assert!(peer.link_receive(false,&packet));
                if packet[0]==0xfe {joins+=1; continue;}
                if b.pressed==button::RIGHT {
                    assert!(app.space().unwrap().watching(0) && peer.space().unwrap().watching(1));
                }
                let s=app.space().unwrap();
                assert_eq!(s.shift,peer.space().unwrap().shift);
                let yard=s.shift.as_ref().unwrap();
                if synced.is_none() {
                    assert_eq!(s.rock.carve_count(),cuts);
                    assert_eq!(yard.balance(),balance);
                    assert_eq!(s.banked_ore,12);
                    synced=Some(frame);
                }
                let scene=if synced==Some(frame) {Some("resumed")}
                    else if a.keys_pressed==key::SPACE {Some("shipment")}
                    else if s.lease==2 {Some("next")}
                    else {None};
                if let Some(name)=scene {
                    println!("{name}  {} fragments  {} banked  {} g shipped",joins,s.banked_ore,s.shipped_g);
                    let view=if tv {&mut peer} else {&mut app};
                    stage.settle_space(view);
                    stage.picture_of(view).save(&format!("{dir}/{name}.png"));
                    if name=="next" {
                        assert!(view.space().unwrap().shipped_g>=96000);
                        assert_eq!(view.space().unwrap().banked_ore,12);
                        assert!(view.space().unwrap().shift.as_ref().unwrap().radiator);
                        return;
                    }
                }
            }
            let s=app.space().unwrap();
            panic!("second watch never took over {:?} {:?} {:?}",s.renew,s.line(),s.shift.as_ref().unwrap().balance());
        }
        if args.iter().any(|arg|arg=="dispatch") {
            use guns_app::mine::site::Run;
            use guns_core::{Device,DeviceInput,button,key};
            let mut west=None;
            let mut east=None;
            let mut ordered=false;
            let mut sent=false;
            let mut back=false;
            let mut flight=None;
            let mut samples=Vec::new();
            for frame in 0..4100 {
                let before=std::time::Instant::now();
                let now=f64::from(frame)/20.;
                let (run,state,kg)=app.space().unwrap().line().unwrap();
                let change=run==Run::West && state=="CUTTING" && !ordered;
                ordered|=change;
                let mut host=DeviceInput {device:Device::Keyboard as u32,..Default::default()};
                if frame==4 {host.keys_pressed=key::I;}
                if frame==6 {host.keys_pressed=key::J;}
                let mut other=DeviceInput {device:Device::Pad as u32,..Default::default()};
                if frame==10 {other.pressed=button::UP;}
                if change {other.pressed=button::RIGHT;}
                app.advance(now,&host);
                peer.advance(now,&other);
                assert!(app.link_receive(true,&peer.link_packet(false,now)));
                assert!(peer.link_receive(false,&app.link_packet(true,now)));
                let s=app.space().unwrap();
                let b=peer.space().unwrap();
                assert_eq!(s.line(),b.line());
                assert_eq!(s.shift,b.shift);
                assert!(s.shift.as_ref().unwrap().balance().conserved());
                if frame>=12 {assert!(s.watching(0) && b.watching(1));}
                if run==Run::West && state=="OUTBOUND" {flight.get_or_insert(frame);}
                if run==Run::West && state=="CUTTING" {west.get_or_insert(frame);}
                if run==Run::East && state=="CUTTING" {east.get_or_insert(frame);}
                let scene=if frame==28 {Some("order")}
                    else if flight==Some(frame-160) {Some("crossing")}
                    else if west==Some(frame-188) {Some("gold")}
                    else if run==Run::West && state=="INBOUND" && !sent {sent=true; Some("seal")}
                    else if east==Some(frame-530) {Some("platinum")}
                    else if kg>=60 && east.is_some() {back=true; Some("receipt")}
                    else {None};
                if let Some(name)=scene {
                    let game=if tv {&mut peer} else {&mut app};
                    stage.settle_space(game);
                    stage.picture_of(game).save(&format!("{dir}/{name}.png"));
                    println!("{name} {now:.2} s {kg} kg");
                } else if flight.is_some_and(|t|frame-t<200) {
                    stage.timed_space_frame(if tv {&mut peer} else {&mut app});
                    samples.push(before.elapsed().as_secs_f64()*1000.);
                }
                if back {break;}
            }
            assert!(back && sent && samples.len()>180);
            samples.sort_by(f64::total_cmp);
            println!("{} TV={tv} crossing frames={} p50={:.2} p95={:.2} max={:.2} ms",stage.device_name(),samples.len(),
                samples[samples.len()/2],samples[samples.len()*95/100],samples.last().unwrap());
            return;
        }
        if args.iter().any(|arg|arg=="pincer") {
            use guns_app::mine::{link::cover_sticks,site::Contact};
            let mut start=None;
            let mut locked=None;
            let mut clear=false;
            let mut times=Vec::new();
            for frame in 0..6100 {
                let now=f64::from(frame)/20.;
                let before=std::time::Instant::now();
                let hands=cover_sticks(app.space().unwrap(),0);
                let wing=cover_sticks(peer.space().unwrap(),1);
                app.advance(now,&hands);
                peer.advance(now,&wing);
                assert!(app.link_receive(true,&peer.link_packet(false,now)));
                assert!(peer.link_receive(false,&app.link_packet(true,now)));
                let s=app.space().unwrap();
                let shift=s.shift.as_ref().unwrap();
                assert_eq!(s.shift,peer.space().unwrap().shift);
                assert_eq!(s.pods[1].ship,peer.space().unwrap().pods[1].ship);
                if shift.lots().len()!=5 {continue;}
                if shift.watch.contact==Contact::Unknown {start.get_or_insert(frame);}
                let Some(first)=start else {continue;};
                let age=frame-first;
                if s.objective_for(0).1=="BREAK LOCK" || s.objective_for(1).1=="BREAK LOCK" {
                    locked.get_or_insert(frame);
                }
                let phase=if age==52 {Some("approach")}
                    else if Some(frame)==locked {Some("lock")}
                    else if locked==Some(frame-24) {Some("interrupt")}
                    else if locked==Some(frame-52) {Some("cover")}
                    else if shift.watch.contact==Contact::Clear && !shift.loaded() {clear=true;Some("delivery")}
                    else {None};
                if let Some(name)=phase {
                    for (tag,game) in [("mac",&mut app),("tv",&mut peer)] {
                        stage.settle_space(game);
                        stage.picture_of(game).save(&format!("{dir}/{tag}-{name}.png"));
                    }
                }
                if (84..244).contains(&age) && phase.is_none() {
                    stage.timed_space_frame(if tv {&mut peer} else {&mut app});
                    times.push(before.elapsed().as_secs_f64()*1000.);
                }
                if clear {break;}
            }
            assert!(clear && locked.is_some() && times.len()>120);
            times.sort_by(f64::total_cmp);
            println!("{} TV={tv} raid frames={} p50={:.2} p95={:.2} max={:.2} ms",stage.device_name(),times.len(),times[times.len()/2],times[times.len()*95/100],times.last().unwrap());
            return;
        }
        if args.iter().any(|arg| arg=="escort") {
            use guns_core::{DeviceInput,Device,button};
            use guns_app::mine::site::Contact;
            let mut start=None;
            let mut fired=false;
            let mut kill=false;
            let mut clear=false;
            for frame in 0..2300 {
                let now=f64::from(frame)/20.;
                let mine=app.space().unwrap();
                let contact=mine.shift.as_ref().unwrap().watch.contact;
                if contact==Contact::Unknown && start.is_none() {start=Some(frame);}
                let age=start.map_or(-1,|at|frame-at);
                let mut pilot=DeviceInput {device:Device::Pad as u32,..Default::default()};
                if age==1 {pilot.buttons=button::LB; pilot.pressed=button::Y;}
                if age>1 && contact!=Contact::Clear {
                    let ship=&mine.pods[0].ship;
                    let delta=mine.objective_for(0).0-ship.pos;
                    let local=ship.att.unrotate(delta.unit_or(V3::FORWARD));
                    let axis=|v:f64| if v.abs()<0.007 {0.} else {(v.signum()*0.16+1.6*v).clamp(-1.,1.) as f32};
                    pilot.right=[axis(guns_core::math::atan2(local.x,local.z)),axis(guns_core::math::asin(local.y))];
                    pilot.triggers[1]=1.;
                    if local.z>0.98 && delta.length()>95. {pilot.left[1]=0.25;}
                }
                app.advance(now,&pilot);
                peer.advance(now,&DeviceInput {device:Device::Keyboard as u32,..Default::default()});
                assert!(app.link_receive(true,&peer.link_packet(false,now)));
                assert!(peer.link_receive(false,&app.link_packet(true,now)));
                let mine=app.space().unwrap();
                let shift=mine.shift.as_ref().unwrap();
                assert_eq!(mine.shift,peer.space().unwrap().shift);
                assert_eq!(mine.pods[0].ship,peer.space().unwrap().pods[0].ship);
                assert!(shift.balance().conserved());
                assert_eq!(mine.banked_ore,0);
                let scene=if age==65 {"track"}
                    else if contact==Contact::ConfirmedRaider && !fired && mine.pods[0].hit_flash>0. {
                        fired=true;"firing"
                    } else if fired && !kill && mine.explosions.iter().any(|e|e.age>0.13 && e.age<0.3) {kill=true;"strike"}
                    else if age==145 {"crossfire"}
                    else if age>1 && contact==Contact::Clear && !shift.loaded() {clear=true;"return"}
                    else {continue};
                for (tag,game) in [("mac",&mut app),("tv",&mut peer)] {
                    stage.settle_space(game);
                    let picture=stage.picture_of(game);
                    picture.save(&format!("{dir}/escort-{tag}-{scene}.png"));
                    let white=picture.rgba.as_chunks::<4>().0.iter().filter(|p|p[0]>200 && p[1]>200 && p[2]>200).count();
                    let fraction=4.*white as f64/picture.rgba.len() as f64;
                    println!("{tag} {scene} bright fraction {fraction:.4}");
                    assert!(fraction<0.12,"impact obscures flight view");
                }
                if clear {break;}
            }
            assert!(fired && kill && clear,"hit={fired} explosion={kill} released={clear}");
            return;
        }
        if args.iter().any(|arg| arg=="shuttle") {
            use guns_core::{Device,DeviceInput,button};
            let mut sealed=None;
            let mut pilot=false;
            let mut dropped=false;
            let mut cut=false;
            for frame in 0..940 {
                let now=f64::from(frame)/20.;
                app.advance(now,&DeviceInput {device:Device::Keyboard as u32,..Default::default()});
                let take=matches!(frame,140|220) || sealed.is_some_and(|at| frame==at+28 || frame==at+50);
                peer.advance(now,&DeviceInput {device:Device::Pad as u32,
                    buttons:if take {button::RB} else {0},pressed:if take {button::Y} else {0},
                    left:if (150..164).contains(&frame) {[0.4,0.]} else {[0.;2]},..Default::default()});
                assert!(app.link_receive(true,&peer.link_packet(false,now)));
                assert!(peer.link_receive(false,&app.link_packet(true,now)));
                let mine=app.space().unwrap();
                let shift=mine.shift.as_ref().unwrap();
                assert_eq!(mine.shift,peer.space().unwrap().shift);
                assert_eq!(mine.banked_ore,0);
                assert!(shift.balance().conserved());
                let scene=if frame==160 { "manual" }
                    else if mine.beams.iter().any(|b| b.width==0.18) && !cut { cut=true; "cut" }
                    else if shift.loaded() && sealed.is_none() {sealed=Some(frame); "sealed"}
                    else if shift.loaded() && sealed==Some(frame-38) {
                        assert_eq!(shift.watch.operator(guns_app::mine::site::Machine::Hauler(0)),Some(1));
                        pilot=true; "return"
                    }
                    else if !shift.loaded() && sealed.is_some() {dropped=true; "received"}
                    else {continue};
                for (tag,game) in [("mac",&mut app),("tv",&mut peer)] {
                    stage.settle_space(game);
                    stage.picture_of(game).save(&format!("{dir}/shuttle-{tag}-{scene}.png"));
                }
                if dropped {break;}
            }
            assert!(sealed.is_some() && dropped && pilot && cut);
            return;
        }
        if args.iter().any(|arg| arg=="exercise") {
            use guns_core::{Device,DeviceInput,button};
            for frame in 0..226 {
                let time=f64::from(frame)/60.;
                let hands=DeviceInput {device:Device::Pad as u32,
                    buttons:if frame==4 {button::LB} else {0},
                    pressed:if frame==4 {button::Y} else {0},..Default::default()};
                app.advance(time,&DeviceInput {triggers:[0.,f32::from((20..74).contains(&frame))],..hands});
                peer.advance(time,&hands);
                assert!(app.link_receive(true,&peer.link_packet(false,time)));
                assert!(peer.link_receive(false,&app.link_packet(true,time)));
                if matches!(frame,14|36|70|222) {
                    if frame==70 {assert!(!app.space().unwrap().pods[1].alive);}
                    if frame==222 {assert!(peer.space().unwrap().pods[1].alive);}
                    for (tag,game) in [("mac",&mut app),("tv",&mut peer)] {
                        stage.settle_space(game);
                        stage.picture_of(game).save(&format!("{dir}/drill-{tag}-{frame}.png"));
                    }
                }
            }
            return;
        }
        // Fly the same opening a pair of pad pilots can fly. Capture the cut, the pickup and the first delivery.
        let mut returning = false;
        let mut picked = false;
        let inspect = args.iter().any(|arg| arg == "spall");
        let pace = args.iter().any(|arg| arg == "pace");
        let mut samples = Vec::new();
        let mut phases = Vec::new();
        let mut shadow_frames = 0;
        let mut shadow_draws = 0_u64;
        for frame in 0..900 {
            let start = std::time::Instant::now();
            let time = f64::from(frame) / 60.0;
            let mine = app.space().unwrap();
            let far = (mine.pods[0].ship.pos - mine.objective_for(0).0).length();
            let ahead = if returning { -0.38 } else if frame < 30 { 0.0 } else if far > 24.0 { 0.27 } else { 0.0 };
            let hands = guns_core::DeviceInput {
                device: guns_core::Device::Pad as u32, left: [0.0, ahead],
                triggers: [0.0, f32::from((6..30).contains(&frame))], ..Default::default()
            };
            let controls = start.elapsed().as_secs_f64()*1000.;
            app.advance(time, &hands);
            peer.advance(time, &hands);
            let advanced = start.elapsed().as_secs_f64()*1000.;
            assert!(app.link_receive(true, &peer.link_packet(false, time)));
            assert!(peer.link_receive(false, &app.link_packet(true, time)));
            let mine = app.space().unwrap();
            let done = mine.banked_ore >= 12;
            let scoop = !picked && mine.beams.iter().any(|b| b.width < 0.15);
            if scoop { picked = true; }
            if mine.pods.iter().all(|pod| pod.cargo_ore == 6) { returning = true; }
            if inspect {
                if frame < 39 { continue; }
                let site = mine.veins[mine.veins.len()-2].pos;
                let up = mine.rock.mouth_out;
                let back = mine.rock.bores[0].across.reject(up).unit();
                let eye = site + back*16. + up*9.;
                let count = mine.show(1.).spall.len();
                assert!(count>0 && mine.beams.iter().all(|b| !b.contact));
                // Only move the inspection camera once this short replay is over.
                app.space_mut().unwrap().place_camera(eye,Quat::look(site+up*2.-eye,up),[0.;6],1.);
                stage.settle_space(&mut app);
                stage.picture_of(&mut app).save(&format!("{dir}/spall.png"));
                println!("after release {count} ejecta {} triangles",stage.renderer_space_cost().triangles);
                return;
            }
            if pace {
                // Both simulations and packet exchange, one full render including GPU
                // completion. No readback, settling, display sync or artificial sleeps.
                let simulation = start.elapsed().as_secs_f64()*1000.;
                let (submit,wait) = stage.timed_space_frame(&mut app);
                let elapsed = start.elapsed().as_secs_f64()*1000.;
                samples.push(elapsed);
                let timing = stage.renderer_space_timing();
                shadow_frames += usize::from(timing.shadow_calls>0);
                shadow_draws += u64::from(timing.shadow_calls);
                phases.push([controls,advanced-controls,simulation-advanced,submit,wait,
                    timing.lod_ms.into(),timing.dyn_ms.into(),timing.encode_ms.into(),elapsed]);
                if done && frame >= 299 { break; }
                continue;
            }
            let scene = match frame {
                4 => "",
                10 => "-cut",
                26 => "-fracture",
                39 => "-drift",
                _ if done => "-bank",
                _ if scoop => "-scoop",
                _ => continue,
            };
            for (name, game) in [("mac", &mut app), ("tv", &mut peer)] {
                stage.settle_space(game);
                stage.picture_of(game).save(&format!("{dir}/link-{name}{scene}.png"));
            }
            if done { break; }
        }
        assert_eq!(peer.space().unwrap().banked_ore, 12);
        if pace {
            println!("shadow frames={shadow_frames} draws={shadow_draws}");
            for (i,label) in ["steer","advance","paired ticks","submit","completion wait","  lod","  dynamic","  encode","total"].iter().enumerate() {
                let mut column: Vec<_> = phases.iter().map(|row|row[i]).collect();
                column.sort_by(f64::total_cmp);
                println!("{label:>16} ms p50={:.3} p95={:.3} max={:.3}",column[column.len()/2],column[column.len()*95/100],column.last().unwrap());
            }
            samples.sort_by(f64::total_cmp);
            let pct = |p: usize| samples[(samples.len()*p).div_ceil(100)-1];
            println!("{} {}x{} TV={tv} frames={} bank=12 p50={:.2} p95={:.2} p99={:.2} max={:.2} ms over_60hz={}",
                stage.device_name(),size.0,size.1,samples.len(),pct(50),pct(95),pct(99),pct(100),
                samples.iter().filter(|&&ms| ms>1000./60.).count());
            return;
        }
        // Fixed inspection views after the actual flight above.
        for (name, underground) in [("rig", true), ("home", false)] {
            let mine = app.space_mut().unwrap();
            let up = mine.rock.mouth_out;
            let centre = if underground { mine.rock.cavern } else { mine.show(1.0).home.unwrap().0 };
            let from = if underground { centre + V3::FORWARD * 80.0 + V3::UP * 25.0 }
                else { mine.rock.mouth - up * 68.0 };
            mine.last_delivery_flash = 0.0;
            mine.feed_timer = 0.0;
            mine.pods[0].cargo_ore = 10;
            mine.place_camera(from, Quat::look((centre - from).unit(), if underground { V3::UP } else { up }), [0.0; 6], 1.0);
            stage.settle_space(&mut app);
            stage.picture_of(&mut app).save(&format!("{dir}/link-{name}.png"));
        }
        return;
    }
    app.start_space();

    let (rock, start_pos, start_att, moored_pos) = {
        let s = app.space().expect("space");
        (s.rock.clone(), s.ship.pos, s.ship.att, s.moored.0)
    };
    let (mouth, out) = (rock.mouth, rock.mouth_out);
    let back = (rock.bores[0].across - out * rock.bores[0].across.dot(out)).unit();
    let on = -back;
    let down = |far: f64| -> (V3, V3, V3) {
        let b = rock.bores.iter().rev().find(|b| b.far <= far).unwrap_or(&rock.bores[0]);
        (b.at + b.along * (far - b.far), b.along, b.across)
    };

    // 1. Beside the ship (the exact starting view).
    let v_ship = (start_pos, start_att);

    // 2. Far off with the whole rock (from the sunlit side so the entire rock reads crisply).
    let far_pos = (moored_pos.unit() * 0.72 + app.space().unwrap().sun * 0.48 + out * 0.25).unit() * 5_600.0;
    let v_far = (far_pos, Quat::look((-far_pos).unit(), out));

    // 3. Low over the ground, skimming craters looking toward the mouth and limb.
    let low_dir = (mouth - on * 680.0).unit();
    let low_pos = low_dir * (rock.surface(low_dir) + 65.0);
    let v_low = (low_pos, Quat::look((mouth + out * 20.0 - low_pos).unit(), low_dir));

    // 4. At the mouth of the tunnel, looking straight down the bore.
    let mouth_pos = mouth + out * 105.0 - on * 30.0;
    let v_mouth = (mouth_pos, Quat::look((mouth - out * 80.0 - mouth_pos).unit(), on));

    // 5. Deep inside the bending haulage tunnel.
    let (tun_pos, tun_along, tun_across) = down(n::TUNNEL_AT);
    let (tun_ahead, _, _) = down(n::TUNNEL_AT + 120.0);
    let v_tunnel = (tun_pos, Quat::look((tun_ahead - tun_pos).unit_or(tun_along), tun_across));

    // 6. Inside the 600 m cavern, looking across the vault toward the working face.
    let hub = rock.cavern;
    let there = (hub - mouth).unit();
    let cav_pos = hub - there * 170.0;
    let v_cavern = (cav_pos, Quat::look((hub + there * 180.0 - cav_pos).unit(), out));

    // 7. Looking past the moored ship toward the terrible white Sun disc.
    let sun_dir = app.space().unwrap().sun;
    let sun_pos = moored_pos - sun_dir * 130.0 + out * 16.0;
    let v_sun = (sun_pos, Quat::look((sun_dir * 0.92 - out * 0.14).unit(), out));

    // 8. Close-up of the moored bare-steel ship showing its nose, flaps, windows, open payload bay and aft engines.
    let ship_att = app.space().unwrap().moored.1;
    let close_pos = moored_pos + ship_att.up() * 34.0 + ship_att.right() * 36.0 - ship_att.forward() * 24.0;
    let v_close = (close_pos, Quat::look((moored_pos - close_pos).unit(), ship_att.up()));

    // 9. Shadowed night side of the asteroid, with the dark asteroid limb across the bottom and deep space + Milky Way above:
    // the eye opens up so faint stars down to magnitude 6.5 and the galactic band come up intensely.
    let shadow_dir = (-sun_dir * 0.90 + out * 0.43).unit();
    let shadow_pos = shadow_dir * (rock.surface(shadow_dir) + 320.0);
    let along_limb = (ship_att.right() - shadow_dir * ship_att.right().dot(shadow_dir)).unit();
    let shadow_look = (along_limb * 0.86 - shadow_dir * 0.51).unit();
    let v_shadow = (shadow_pos, Quat::look(shadow_look, shadow_dir));

    let shots = [
        ("01-ship", v_ship, [0.0; 6], 1.0),
        ("02-far", v_far, [0.0; 6], 1.0),
        ("03-low", v_low, [0.0, 0.0, 0.0, 0.0, 0.5, 0.0], 1.0),
        ("04-mouth", v_mouth, [0.0; 6], 1.0),
        ("05-tunnel", v_tunnel, [0.0, 0.0, 0.0, 0.0, 0.8, 0.0], 1.0),
        ("06-cavern", v_cavern, [0.0, 0.0, 0.0, 0.0, 0.4, 0.0], 1.0),
        ("07-sun", v_sun, [0.0; 6], 1.0),
        ("08-ship-close", v_close, [0.0; 6], 1.0),
        ("11-shadow-sky", v_shadow, [0.0; 6], 1.0),
    ];

    let mut max_tri = 0u32;
    for (name, (pos, att), jets, exp) in shots {
        if let Some(s) = app.space_mut() {
            s.place_camera(pos, att, jets.map(f64::from), exp);
            if name == "06-cavern" {
                s.shots.clear();
                s.bursts.clear();
                s.fire_now();
                for b in &mut s.shots {
                    b.pos += att.forward() * 26.0;
                }
                if let Some(m) = s.miners.first_mut() {
                    m.pos = pos + att.forward() * 55.0 - att.right() * 18.0 + att.up() * 6.0;
                    m.att = Quat::look(att.right(), att.up());
                }
                if let Some(d) = s.patrols.get_mut(1) {
                    d.pos = pos + att.forward() * 62.0 + att.right() * 12.0 + att.up() * 2.0;
                    d.att = Quat::look(-att.forward(), att.up());
                }
            }
        }
        stage.settle_space(&mut app);
        let pic = stage.picture_of(&mut app);
        let path = format!("{dir}/{name}.png");
        pic.save(&path);
        let cost = stage.renderer_space_cost();
        max_tri = max_tri.max(cost.triangles);
        println!(
            "{path}: {} tri, {} calls, {} passes, {} tex reads",
            cost.triangles, cost.calls, cost.passes, cost.texture_reads
        );
    }
    let limit = if tv { 150_000 } else { 400_000 };
    println!("peak triangles: {max_tri} (budget {limit} for {})", if tv { "Apple TV" } else { "Mac" });
    // 9. Inside Cavern 2 looking at the blazing spinning Fusion Reactor Core + HDR bloom.
    app.start_space_coop();
    if let Some(s) = app.space_mut() {
        let rpos = s.reactor.pos;
        let cam_pos = rpos - V3::FORWARD * 95.0 + V3::UP * 18.0;
        let cam_att = Quat::look((rpos - cam_pos).unit(), V3::UP);
        s.place_camera(cam_pos, cam_att, [0.0; 6], 1.0);
        s.has_blue_key = true;
        s.has_gold_key = true;
        s.shots.clear();
        s.fire_now();
        for b in &mut s.shots {
            b.pos += cam_att.forward() * 32.0;
        }
    }
    stage.settle_space(&mut app);
    let pic = stage.picture_of(&mut app);
    let path = format!("{dir}/09-reactor.png");
    pic.save(&path);
    let cost = stage.renderer_space_cost();
    max_tri = max_tri.max(cost.triangles);
    println!("{path}: {} tri, {} calls, {} passes, {} tex reads", cost.triangles, cost.calls, cost.passes, cost.texture_reads);

    // 10. Two-player split-screen co-op inside Cavern 0 showing teammate pods and split HUD.
    app.start_space_coop();
    if let Some(s) = app.space_mut() {
        let c0 = s.rock.caverns[0].0;
        let p0 = c0 - V3::FORWARD * 82.0 + V3::RIGHT * 16.0 + V3::UP * 10.0;
        let p1 = c0 - V3::FORWARD * 42.0 - V3::RIGHT * 24.0 + V3::UP * 14.0;
        s.pods[0].ship.pos = p0;
        s.pods[0].was.0 = p0;
        s.pods[0].ship.att = Quat::look((c0 - p0).unit(), V3::UP);
        s.pods[0].was.1 = s.pods[0].ship.att;
        s.pods[0].exposure = 1.0;
        s.pods[1].ship.pos = p1;
        s.pods[1].was.0 = p1;
        s.pods[1].ship.att = Quat::look((c0 - p1).unit(), V3::UP);
        s.pods[1].was.1 = s.pods[1].ship.att;
        s.pods[1].ship.jets[4] = 0.85;
        s.pods[1].exposure = 1.0;
        s.has_blue_key = true;
        s.rescued = 1;
        s.flares.push(guns_app::mine::space::StickyFlare {
            pos: c0 + V3::RIGHT * 24.0 - V3::UP * 14.0,
            vel: V3::ZERO,
            stuck: true,
            life: 20.0,
            color: [10.0, 6.5, 2.0],
        });
    }
    stage.settle_space(&mut app);
    let pic = stage.picture_of(&mut app);
    let path = format!("{dir}/10-coop-split.png");
    pic.save(&path);
    let cost = stage.renderer_space_cost();
    max_tri = max_tri.max(cost.triangles);
    println!("{path}: {} tri, {} calls, {} passes, {} tex reads", cost.triangles, cost.calls, cost.passes, cost.texture_reads);

    // 11. Mining Beam carving smooth rock into a glowing Cobalt/Gold crystal geode + floating ore + tractor ribbon.
    app.start_space();
    if let Some(s) = app.space_mut() {
        let v = s.veins[0];
        let nrm = v.normal.unit_or(V3::UP);
        let tang = nrm.cross(if nrm.y.abs() > 0.9 { V3::RIGHT } else { V3::UP }).unit();
        let bitang = nrm.cross(tang).unit();
        let cam_pos = v.pos + nrm * 26.0 + tang * 20.0 + bitang * 8.0;
        let cam_att = Quat::look((v.pos + nrm * 2.0 - cam_pos).unit(), V3::UP);
        let ore_pos = v.pos + nrm * 8.5 + tang * 6.0 + bitang * 2.0;
        s.place_camera(cam_pos, cam_att, [0.0; 6], 1.45);
        s.pods[0].tool = guns_app::mine::rules::Tool::Beam;
        s.pods[0].beam_on = true;
        s.rock.carve(v.pos - nrm * 2.0, 7.5);
        s.beams.push(guns_app::mine::space::BeamFx {
            start: cam_pos + cam_att.forward() * 1.4 - cam_att.right() * 2.85 - cam_att.up() * 2.15,
            end: v.pos + nrm * 1.2,
            color: [1.0, 0.62, 0.16],
            width: 0.28, contact: true,
        });
        s.ore_chunks.push(guns_app::mine::space::OreChunk {
            lot:None, pos: ore_pos,
            vel: V3::ZERO,
            att: Quat::look((cam_pos - ore_pos).unit(), V3::UP),
            kind: v.kind,
            value: 2,
            life: 60.0,
        });
        s.beams.push(guns_app::mine::space::BeamFx {
            start: cam_pos + cam_att.forward() * 1.4 + cam_att.right() * 2.85 - cam_att.up() * 2.15,
            end: ore_pos,
            color: [0.18, 0.86, 1.0],
            width: 0.10, contact: false,
        });
    }
    stage.settle_space(&mut app);
    let pic = stage.picture_of(&mut app);
    let path = format!("{dir}/11-mining-beam.png");
    pic.save(&path);
    let cost = stage.renderer_space_cost();
    max_tri = max_tri.max(cost.triangles);
    println!("{path}: {} tri, {} calls, {} passes, {} tex reads", cost.triangles, cost.calls, cost.passes, cost.texture_reads);

    // 12. Two-player split-screen Deathmatch arena inside Cavern 0 with live score strip and opponent pod.
    app.start_space_deathmatch();
    if let Some(s) = app.space_mut() {
        let c0 = s.rock.caverns[0].0;
        let p0 = c0 - V3::FORWARD * 52.0;
        let p1 = c0 - V3::FORWARD * 18.0 + V3::RIGHT * 10.0 + V3::UP * 5.0;
        s.pods[0].ship.pos = p0;
        s.pods[0].was.0 = p0;
        s.pods[0].ship.att = Quat::look((p1 - p0).unit(), V3::UP);
        s.pods[0].was.1 = s.pods[0].ship.att;
        s.pods[0].kills = 4;
        s.pods[0].exposure = 1.45;
        s.pods[1].ship.pos = p1;
        s.pods[1].was.0 = p1;
        s.pods[1].ship.att = Quat::look((p0 - p1).unit(), V3::UP);
        s.pods[1].was.1 = s.pods[1].ship.att;
        s.pods[1].kills = 3;
        s.pods[1].ship.jets[4] = 0.9;
        s.pods[1].exposure = 1.45;
    }
    stage.settle_space(&mut app);
    let pic = stage.picture_of(&mut app);
    let path = format!("{dir}/12-deathmatch-split.png");
    pic.save(&path);
    let cost = stage.renderer_space_cost();
    max_tri = max_tri.max(cost.triangles);
    println!("{path}: {} tri, {} calls, {} passes, {} tex reads", cost.triangles, cost.calls, cost.passes, cost.texture_reads);

    let limit = if tv { 150_000 } else { 400_000 };
    println!("peak triangles: {max_tri} (budget {limit} for {})", if tv { "Apple TV" } else { "Mac" });
}

/// Measure startup (`Rock::new`, `furnish`), CPU sim ticks, and per-zone frame breakdown across the mine.
fn bench(args: &[String]) {
    use std::time::Instant;
    let size = crate::size(args.first());
    let tv = args.iter().any(|a| a == "tv");
    let quality = if tv { Quality { scale: 1.0, ..Quality::TV } } else { Quality { scale: 1.0, ..Quality::MAC } };
    let mut stage = Stage::open(size, quality);

    let t_rock = Instant::now();
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.set_shape(size);
    app.advance(0.0, &Default::default());
    let t_start = Instant::now();
    app.time_space();
    let start_ms = t_start.elapsed().as_secs_f64() * 1e3;
    let _ = t_rock;
    println!("device={} size={}x{} tv={}", stage.device_name(), size.0, size.1, tv);
    println!("start_space (Rock::new + spawn): {:.2} ms", start_ms);

    // Measure 240 ticks (2 seconds of sim) along the autonomous path.
    let mut tick_ms = Vec::with_capacity(240);
    for i in 1..=240 {
        let t0 = Instant::now();
        app.advance(f64::from(i) / 120.0, &Default::default());
        tick_ms.push(t0.elapsed().as_secs_f64() * 1e3);
    }
    tick_ms.sort_by(|a, b| a.total_cmp(b));
    println!(
        "sim 240 ticks (1/120s each): p50={:.3}ms p95={:.3}ms max={:.3}ms",
        tick_ms[120], tick_ms[228], tick_ms[239]
    );

    // Measure first frame (furnish + initial LOD) and 20 streaming frames right after start.
    let t_first = Instant::now();
    stage.draw_app(&mut app);
    let first_ms = t_first.elapsed().as_secs_f64() * 1e3;
    let ft = stage.renderer_space_timing();
    let fc = stage.renderer_space_cost();
    println!(
        "first frame: total={:.2}ms furnish={:.2}ms lod={:.2}ms dyn={:.2}ms enc={:.2}ms up={} tri={} calls={} sh={} pass={}",
        first_ms, ft.furnish_ms, ft.lod_ms, ft.dyn_ms, ft.encode_ms, ft.uploads, fc.triangles, fc.calls, ft.shadow_calls, fc.passes
    );

    // Stream 10 frames (sleeping 15 ms between so workers produce chunks like real-time).
    let (mut max_lod, mut max_dyn, mut max_enc, mut total_up) = (0.0_f32, 0.0_f32, 0.0_f32, 0u32);
    for i in 1..=10 {
        app.advance(2.0 + f64::from(i) / 60.0, &Default::default());
        std::thread::sleep(std::time::Duration::from_millis(15));
        stage.draw_app(&mut app);
        let t = stage.renderer_space_timing();
        max_lod = max_lod.max(t.lod_ms);
        max_dyn = max_dyn.max(t.dyn_ms);
        max_enc = max_enc.max(t.encode_ms);
        total_up += t.uploads;
    }
    println!(
        "streaming 10 frames: max_lod={:.2}ms max_dyn={:.2}ms max_enc={:.2}ms total_uploads={}",
        max_lod, max_dyn, max_enc, total_up
    );

    // Measure settled frames in each key zone (open, tunnel, cavern, reactor, 2p coop).
    let rock = app.space().unwrap().rock.clone();
    let (mouth, out) = (rock.mouth, rock.mouth_out);
    let down = |far: f64| -> (V3, V3, V3) {
        let b = rock.bores.iter().rev().find(|b| b.far <= far).unwrap_or(&rock.bores[0]);
        (b.at + b.along * (far - b.far), b.along, b.across)
    };
    let (tun_pos, tun_along, tun_across) = down(n::TUNNEL_AT);
    let (tun_ahead, _, _) = down(n::TUNNEL_AT + 120.0);
    let hub = rock.cavern;
    let there = (hub - mouth).unit();
    let rpos = app.space().unwrap().reactor.pos;

    let zones = [
        ("start", app.space().unwrap().ship.pos, app.space().unwrap().ship.att, 1.0_f32),
        ("mouth", mouth + out * 105.0, Quat::look((-out).unit(), V3::UP), 1.0),
        ("tunnel", tun_pos, Quat::look((tun_ahead - tun_pos).unit_or(tun_along), tun_across), 1.0),
        ("cavern", hub - there * 170.0, Quat::look(there, out), 1.0),
        ("reactor", rpos - V3::FORWARD * 95.0 + V3::UP * 18.0, Quat::look((rpos - (rpos - V3::FORWARD * 95.0 + V3::UP * 18.0)).unit(), V3::UP), 1.0),
    ];
    for (name, pos, att, exp) in zones {
        if let Some(s) = app.space_mut() {
            s.pilot = None;
            s.place_camera(pos, att, [0.0; 6], exp);
        }
        stage.settle_space(&mut app);
        // Warmup 1 frame, then measure 2 steady frames.
        stage.draw_app(&mut app);
        let mut draw_tot = 0.0_f64;
        let (mut lod_s, mut dyn_s, mut enc_s) = (0.0_f32, 0.0_f32, 0.0_f32);
        for _ in 0..2 {
            let t0 = Instant::now();
            stage.draw_app(&mut app);
            draw_tot += t0.elapsed().as_secs_f64() * 1e3;
            let t = stage.renderer_space_timing();
            lod_s += t.lod_ms;
            dyn_s += t.dyn_ms;
            enc_s += t.encode_ms;
        }
        let c = stage.renderer_space_cost();
        let t = stage.renderer_space_timing();
        println!(
            "zone {:7}: draw_wait={:6.1}ms (cpu: lod={:.2} dyn={:.2} enc={:.2}) tri={:6} calls={:3} sh={:3} pass={} chunks={}",
            name,
            draw_tot / 2.0,
            lod_s / 2.0,
            dyn_s / 2.0,
            enc_s / 2.0,
            c.triangles,
            c.calls,
            t.shadow_calls,
            c.passes,
            t.chunks,
        );
    }

    // 2-player split-screen in cavern.
    app.start_space_coop();
    if let Some(s) = app.space_mut() {
        let c0 = s.rock.caverns[0].0;
        let p0 = c0 - V3::FORWARD * 82.0 + V3::RIGHT * 16.0 + V3::UP * 10.0;
        let p1 = c0 - V3::FORWARD * 42.0 - V3::RIGHT * 24.0 + V3::UP * 14.0;
        s.pods[0].ship.pos = p0;
        s.pods[0].was.0 = p0;
        s.pods[0].ship.att = Quat::look((c0 - p0).unit(), V3::UP);
        s.pods[0].was.1 = s.pods[0].ship.att;
        s.pods[1].ship.pos = p1;
        s.pods[1].was.0 = p1;
        s.pods[1].ship.att = Quat::look((c0 - p1).unit(), V3::UP);
        s.pods[1].was.1 = s.pods[1].ship.att;
    }
    stage.settle_space(&mut app);
    stage.draw_app(&mut app);
    // The middle one of many: a single frame differs by half from one run to the next.
    let mut frames: Vec<f64> = (0..41).map(|_| {
        let t0 = Instant::now();
        stage.draw_app(&mut app);
        t0.elapsed().as_secs_f64() * 1e3
    }).collect();
    frames.sort_by(f64::total_cmp);
    let coop_ms = frames[20];
    let c = stage.renderer_space_cost();
    let t = stage.renderer_space_timing();
    println!(
        "zone {:7}: draw_wait={:6.1}ms (cpu: lod={:.2} dyn={:.2} enc={:.2}) tri={:6} calls={:3} sh={:3} pass={} chunks={}",
        "coop-2p", coop_ms, t.lod_ms, t.dyn_ms, t.encode_ms, c.triangles, c.calls, t.shadow_calls, c.passes, t.chunks
    );
}
