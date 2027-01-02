//! guns winter OUT SIZE pages [mac|tv|touch] [pair] [helmet]
use super::*;
use crate::picture::Picture;
use guns_core::key;

fn flight()->Vec<u32> {
    let mut keys=vec![0;18001];
    for line in include_str!("summit.txt").lines() {
        let row:Vec<_>=line.split_whitespace().collect();
        if let [a,b,held]=row.as_slice() {
            for k in held.split('+') {
                let bit=match k {"LEFT"=>key::LEFT,"RIGHT"=>key::RIGHT,"DOWN"=>key::DOWN,
                    "UP"=>key::UP,"SPACE"=>key::SPACE,"C"=>0,_=>panic!("{k}")};
                for v in &mut keys[a.parse::<usize>().unwrap()..=b.parse::<usize>().unwrap()] {*v|=bit;}
            }
        }
    }
    keys
}

pub(super) fn draw(args:&[String],stage:&mut Stage,app:&mut App,land:&dyn guns_app::Land) {
    let dir=&args[0];
    let mut pictures=Vec::new();
    tour(args,app,land,|app,name,label| {
        println!("{name}-{label}");
        let p=stage.picture_of(app);
        p.save(&format!("{dir}/{name}-{label}.png"));
        pictures.push(p);
    });
    let (w,h)=pictures.first().expect("choose at least one winter kit").size;
    Picture::grid(&pictures,if w>h {5}else{9}).save(&format!("{dir}/sheet.png"));
}

fn tour(args:&[String],app:&mut App,land:&dyn guns_app::Land,mut take:impl FnMut(&mut App,&str,&str)) {
    let size=crate::size(args.get(1));
    let flag=|name:&str|args[3..].iter().any(|a|a==name);
    let pair=flag("pair");
    let device=if flag("touch") {Device::Touch}else if pair {Device::Pad}
        else if flag("tv") {Device::Remote}else{Device::Keyboard};
    let glass=flag("touch").then_some(guns_app::Glass{tall:size.1 as f32,
        edges:if size.0>size.1 {[47.,0.,47.,21.]}else{[0.,47.,0.,34.]}});
    let idle=DeviceInput{device:device as u32,..Default::default()};
    app.advance(0.,&idle);
    app.fly_to(Go::Drive,&idle);
    app.set_glass(glass);
    let input=|w:&mut Wheels,k,away:bool| {
        let party=std::array::from_fn(|i|(i==0 || i==1 && pair && !away)
            .then_some(DeviceInput{keys_pressed:k,pads:if pair {2}else{0},..idle}));
        w.read_all(&party,size.0 as f32,glass,land,guns_core::DT);
    };
    let flight=flight();
    for (name,kit,select) in [
        ("skis",0,&[key::J][..]),("board",1,&[]),("park",3,&[key::J]),("boxes",3,&[key::DOWN]),
        ("wing",3,&[key::RIGHT]),("skyline",3,&[key::RIGHT,key::DOWN]),
        ("drone",3,&[key::RIGHT,key::DOWN,key::J]),("sled",0,&[key::RIGHT;3]),
        ("guide",0,&[key::LEFT]),("pilot",0,&[key::LEFT;2]),("passenger",0,&[key::LEFT;3]),
        ("snowcat",0,&[key::LEFT;4]),("groomer",0,&[key::RIGHT;4]),
    ] {
        if let Some(only)=args[3..].iter().find_map(|s|s.strip_prefix("only="))
            && !only.split(',').any(|kit|kit==name) {continue}
        let mut w=Wheels::free_drive(land,None);
        if pair {w.add_second_player(land);}
        w.begin_snow(land,kit);
        for &k in select {input(&mut w,k,false);}
        input(&mut w,0,false);
        app.drive(w);
        let mut snap=|app:&mut App,label:&str|take(app,name,label);
        snap(app,"start");
        let w=app.driving_mut().unwrap();
        input(w,key::SPACE,false);
        if flag("helmet") {input(w,key::C,false);}
        let mut seen=std::collections::BTreeSet::new();
        for tick in 1..=30000 {
            let w=app.driving_mut().unwrap();
            let keys=flight.get(tick).copied().unwrap_or(0);
            let state=w.winter_tour(keys,keys & !flight.get(tick-1).copied().unwrap_or(0));
            w.tick(land,None,&[]);
            if tick==360 && pair && name=="skis" {
                input(w,0,true);
                snap(app,"away");
                input(app.driving_mut().unwrap(),0,false);
                continue
            }
            if state=="finish" {
                for _ in 0..340 {w.tick(land,None,&[]);}
                snap(app,state);
                if matches!(name,"skis"|"board"|"park"|"boxes"|"wing"|"skyline"|"guide") {
                    let w=app.driving_mut().unwrap();
                    input(w,key::SPACE,false);
                    for _ in 0..1200 {w.tick(land,None,&[]);}
                    if flag("helmet") {input(w,key::C,false);}
                    if w.winter_sound().snow_cable>0. {snap(app,"lift");}
                }
                break
            }
            if (state!="ride" || tick>=480) && seen.insert(state) {snap(app,state);}
            assert!(tick<30000,"{name} still {state}");
        }
    }
}

#[test]
fn the_tour_reaches_the_line_in_both_panes() {
    let land=guns_app::Plain;
    let mut app=App::new(Box::new(guns_app::Plain),crate::player::known("begun yes\nover alaska-drive\n").as_bytes(),false);
    let args=["out","1280x720","pages","tv","pair","helmet"].map(String::from);
    app.set_shape((1280,720));
    let mut finishes=0;
    tour(&args,&mut app,&land,|app,name,label| {
        assert_eq!(app.panes(),2);
        if label=="finish" {finishes+=1;}
        println!("{name}-{label}");
    });
    assert_eq!(finishes,13);
}
