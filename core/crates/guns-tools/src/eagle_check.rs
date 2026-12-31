//! Silent pilot-eye checks. Run guns eagle-check FOLDER 1024x576 1 keys|ramp|circuit.
//! Keep keyboard manoeuvres distinct from the remote's assisted landing.
use crate::fly::{begin, keep};
use guns_app::{Go, Traveller};
use guns_core::{Device,DeviceInput,button,key,frame::{JetKind,Leg,StartStep}};
use guns_render::Seat;

pub fn run(args: &[String]) {
    let mode = args.get(3).map(String::as_str).expect("choose keys, ramp or circuit");
    let expected: &[&str] = match mode {
        "keys" => &["forward","panel","left","reset","roll","pull","power","recover"],
        "ramp" => &["cold","turning","failed","restart","running"],
        "circuit" => &["initial","break","downwind","base","final-panel","final","flare","touchdown","stopped"],
        _ => panic!("choose keys, ramp or circuit"),
    };
    // No pre-learned instruments. This also checks a direct launch on an empty record.
    let saved = b"begun yes\nflying stick\nview cockpit\nover alaska-knik\nfight-cockpit on\nhandling corrected\n";
    let (mut stage, mut app, size, folder) = begin(args,false,saved);
    app.set_shape(size);
    let mut traveller = Traveller::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref());
    app.fly_to(if mode=="ramp" {Go::Ramp06} else {Go::Eagle}, &DeviceInput::default());
    let mut time=0.;
    while app.bound_for().is_some() {
        assert!(time<120.,"travel did not finish");
        std::thread::sleep(std::time::Duration::from_millis(5));
        time+=1./60.;
        app.advance(time,&DeviceInput::default());
        stage.travel(&mut traveller,&mut app);
    }
    let mut seen=Vec::new();
    let mut last=Leg::None;
    let mut age=0;
    let mut prev=0;
    let mut eyes_up=None;
    for i in 0..14400 {
        let step=app.frame().start.step;
        let click=mode=="ramp" && matches!(step,StartStep::Cold|StartStep::Clear|StartStep::Dark) && i%90==89;
        let buttons=if click{button::CLICK}else{0};
        let input=if mode=="keys" {
            let keys=match i {220..=242=>key::LEFT,245..=278=>key::DOWN,290..=359=>key::W,360..=387=>key::RIGHT,_=>0};
            match i {
                60|270=>app.head_pose(0.,0.,false),
                61..=110|271..=329=>app.head_pose(0.,-0.212,false),
                111..=162=>app.head_pose(-0.38,0.,false),
                163|330=>app.head_pose(0.,0.,true),
                _=>()
            }
            let pressed=keys & !prev;
            prev=keys;
            DeviceInput{device:Device::Keyboard as u32,keys,keys_pressed:pressed,..Default::default()}
        } else {
            if mode=="ramp" || (last==Leg::Final && eyes_up.is_none()) {
                app.head_pose(0.,if age<3{0.}else{-0.212},false);
            }
            DeviceInput{device:Device::Remote as u32,buttons,pressed:buttons,..Default::default()}
        };
        time+=1./60.;
        app.advance(time,&input);
        let f=app.frame();
        if f.approach.leg!=last {last=f.approach.leg;age=0;}
        age+=1;
        let j=&f.player;
        assert_eq!(j.kind,JetKind::F15EX);
        assert!(j.alive);
        let name=match mode {
            "keys"=>match i {55=>"forward",110=>"panel",162=>"left",215=>"reset",242=>"roll",278=>"pull",329=>"power",475=>"recover",_=>continue},
            "ramp"=>match f.start.step {
                StartStep::Cold if age>55=>"cold",
                StartStep::Turning if f.start.turning>0.65 && seen.contains(&"failed")=>"restart",
                StartStep::Turning if f.start.turning>0.35=>"turning",
                StartStep::Dark=>"failed",
                StartStep::Running=>"running",
                _=>continue,
            },
            _=>match last {
                Leg::Initial if age>90=>"initial",
                Leg::Break if age>270=>"break",
                Leg::Downwind if age>120=>"downwind",
                Leg::Base if age>120=>"base",
                Leg::Final if f.approach.flare=>"flare",
                Leg::Final if age>100 && f.approach.pointers().is_some()=>match eyes_up {
                    None=>"final-panel",
                    Some(start) if i-start>=90=>"final",
                    _=>continue,
                },
                Leg::RollOut if j.on_ground && j.vel.length()<1.=>"stopped",
                Leg::RollOut if j.on_ground=>"touchdown",
                _=>continue,
            }
        };
        if seen.contains(&name){continue;}
        assert_eq!(expected[seen.len()],name);
        seen.push(name);
        let scene=app.scene();
        assert_eq!(scene.seat,Seat::Cockpit,"{name}");
        let ahead=scene.camera.att.forward().dot(j.att.forward());
        let glass=app.overlay(size);
        let lines=glass.projected_lines().count();
        match name {
            "forward"|"reset"|"initial"|"final"|"flare"=> {
                assert!(ahead>0.99 && lines>0,"{name} {ahead} {lines}");
                use guns_core::units::{to_ft,to_kt};
                let speed = format!("{:.0}",to_kt(j.cas));
                let altitude = format!("{:.0}",(to_ft(j.pos.y)/10.).round()*10.);
                for value in [speed,altitude] {
                    assert!(glass.labels().iter().any(|(word,_)|word==&value),"{name} missing {value}");
                }
            }
            "cold"|"failed"=>assert_eq!(lines,0),
            "panel"|"final-panel"=>assert!(ahead<0.95 && scene.camera.att.forward().y < -0.25),
            "left"=>assert!(ahead<0.7),
            "roll"=>assert!(j.att.heading_pitch_bank().2 < -0.1 && j.surfaces.aileron[0]<0.),
            "pull"=>assert!(j.g>1.5),
            "power"=>assert!(j.throttle>j.power && j.power>0.),
            "touchdown"|"stopped"=>{
                assert!(ahead>0.99 && lines>0,"{name} view left the runway");
                let gs = format!("GS {:.0}",guns_core::units::to_kt(j.vel.flat().length()));
                assert!(glass.labels().iter().any(|(word,_)|word==&gs),"{name} missing {gs}");
                assert!(!glass.labels().iter().any(|(word,_)|word.starts_with("AGL ") || word.ends_with(" NM")));
                assert_eq!(app.diagram_view().alpha,0.,"unrequested controller guide at {name}");
                assert_eq!(j.surfaces.gear_status(),guns_core::frame::GearIndication::Down);
            }
            _=>{}
        }
        println!("{name} t={:.2} speed={:.1} agl={:.2} gear={:?} fuel={:.0} start={:?} lines={lines}",f.time,j.vel.length(),j.agl,j.surfaces.gear_status(),j.dials.fuel,f.start.step);
        stage.show_life(&mut app);
        for _ in 0..4 {stage.draw(&app.scene());}
        keep(&mut stage,&app,size,format!("{folder}/{name}.png"));
        if name=="final-panel" {
            app.head_pose(0.,0.,true);
            eyes_up=Some(i);
        }
        if seen==expected{return;}
    }
    panic!("incomplete {mode} run: {seen:?}");
}
