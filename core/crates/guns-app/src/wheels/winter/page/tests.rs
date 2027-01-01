use super::*;

fn check(s:&Seat,size:(u32,u32),rect:[u32;4],player:usize) {
    let area=rect.map(|n|n as f32*HEIGHT/size.1 as f32);
    let [x,y,w,h]=area;
    let mut o=Overlay::new(size);
    Room::new(area,None,player).start(&mut o,s);
    let context=(size,rect,player,s.device,s.gear,s.run,s.job.client,s.job.rival);
    assert!(!o.is_empty() && o.smallest_text()>0.,"missing start text {context:?}");
    let [l,t,r,b]=o.bounds().map(|n|n*HEIGHT/size.1 as f32);
    assert!(l>=x && t>=y && r<=x+w && b<=y+h,"{context:?} {:?}",o.bounds());
    // The ticket is either beside the rider or below the running base.
    for (_,a) in o.labels() {
        let beside=a[2]<=x+w*0.39;
        assert!(beside || a[3]<=y+h*0.259+0.001 || a[1]>=y+h*0.657-0.001,
            "start row covers rider {context:?} {a:?}");
    }
}

#[test]
fn start_rows_leave_the_rider_clear_in_each_pane() {
    for (size,device) in [((390,844),Device::Touch),((844,390),Device::Touch),
        ((1366,768),Device::Keyboard),((1920,1080),Device::Remote),((3840,2160),Device::Pad)] {
        for players in 1..=2 {
            for (i,rect) in guns_render::panes::cut(size,players).into_iter().enumerate() {
                let player=if players==1 {0}else{i+1};
                let draw=|s:&Seat|check(s,size,rect,player);
                for gear in 0..NAMES.len() {
                    let mut s=Seat::new(gear,if i==0 {-1.6}else{1.6});
                    s.device=if i==0 {device}else{Device::Pad};
                    for run in 0..RUNS.len() {
                        s.run=run;s.ready();
                        draw(&s);
                    }
                    s.run=PARK;s.ready();
                    if gear==GUIDE {
                        for client in 0..clients::CLIENTS.len() {
                            s.job.client=client;
                            s.job.wallet.ratings[client]=5;
                            draw(&s);
                        }
                    }else if gear<SLED {
                        s.job.rival=2;
                        draw(&s);
                        s.job.wallet.cash=0;s.begin();
                        assert!(!s.job.receipt.is_empty());
                        draw(&s);
                        s.job.wallet.cash=u32::MAX;
                        s.job.wallet.passes=12;
                        s.boxes.active=gear<2;
                        s.event.active=gear==2;
                        s.ready();
                        draw(&s);
                    }
                }
            }
        }
    }
}

#[test]
fn park_instruments_leave_the_landing_open_in_each_pane() {
    for gear in [0,1] {
        let mut s=Seat::new(gear,-1.6);
        s.run=PARK;
        s.ready();
        s.job.rival=if gear==0 {2}else{0};
        s.begin();
        for _ in 0..2400 {
            s.tick(false);
            if s.air>45 {break}
        }
        assert!(s.air>45);
        s.grab=true;
        s.held=37;
        s.line.grip=Grip::Back;
        s.points=8295;
        for air in [true,false] {
            if !air {
                s.air=0;
                s.rider.grounded=true;
                s.last=Trick{spin:-4,flips:-2,switch:true,grab:true,grip:Grip::Back};
                s.trick=2095;
                s.chain=4;
                s.landed=120;
            }
            for size in [(390,844),(844,390),(1366,768),(1920,1080),(2200,1200)] {
                let scale=1080./size.1 as f32;
                for players in 1..=2 {
                    for rect in guns_render::panes::cut(size,players) {
                        let [x,y,w,h]=rect.map(|n|n as f32);
                        for first in [false,true] {
                            s.first_person=first;
                            s.device=if players==2 {Device::Pad}else if size.0<=844 {Device::Touch}else{Device::Keyboard};
                            let mut o=Overlay::new(size);
                            Room::new([x,y,w,h].map(|v|v*scale),None,players-1).ride(&mut o,&s);
                            let cover=o.labels().iter().filter(|(word,_)|word.is_empty())
                                .map(|(_,a)|(a[2]-a[0])*(a[3]-a[1])).sum::<f32>()/(w*h*scale*scale);
                            let [l,t,r,b]=o.bounds();
                            assert!(l>=x && t>=y && r<=x+w && b<=y+h,"{size:?} {rect:?} {:?}",o.bounds());
                            if first {
                                // Both cameras keep the landing in the middle open.
                                let clear=[x+w*0.39,y+h*0.39,x+w*0.61,y+h*0.61];
                                assert!(o.is_clear(clear.map(|v|v*scale)),"{size:?} {rect:?} {b}");
                            }
                            if size==(1920,1080) {
                                assert!(o.smallest_text()>=16.,"gear {gear} {players} air {air} smallest {} {:?}",o.smallest_text(),o.labels());
                                if players==1 && air {
                                    eprintln!("park {gear} helmet {first} backing {:.2}% min {:.1}px",100.*cover,o.smallest_text());
                                    assert!(cover<0.10);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn gate_and_gap_follow_the_same_split_in_either_camera() {
    let mut s=Seat::new(0,0.);
    s.job.rival=1;
    s.begin();
    s.next=2;
    s.job.splits.push(600);
    s.job.opponent.as_mut().unwrap().job.splits.push(720);
    for helmet in [true,false] {
        s.first_person=helmet;
        let n=Next::read(&s);
        assert_eq!((n.name.as_str(),n.metres),("Gate 3",189.));
        assert_eq!(n.gap,Some(("Moose  1.00 s ahead".into(),true)));
        assert!(n.needle.is_some() && n.height.is_none() && n.points.is_none());
    }
    s.job.splits[0]=840;
    assert_eq!(Next::read(&s).gap,Some(("Moose  1.00 s behind".into(),false)));
    s.next=3;
    assert_eq!(Next::read(&s).name,"Finish");
}

#[test]
fn show_the_trick_for_one_and_a_half_seconds_then_back_to_the_next_jump() {
    let mut s=Seat::new(1,0.);
    s.run=PARK;
    s.ready();
    s.job.rival=1;
    s.begin();
    s.trick=240;
    s.points=240;
    s.last.grab=true;
    for ticks in [210,31,30,0] {
        s.landed=ticks;
        let n=Next::read(&s);
        assert_eq!(n.name,"Jump 1");
        assert_eq!(n.points,Some(240));
        assert_eq!(n.landed,ticks>30);
        assert_eq!(n.cue=="Indy  +240",n.landed);
        assert!(n.gap.unwrap().1);
    }
    s.boxes.active=true;
    assert_eq!(Next::read(&s).name,"Box 1");
}

#[test]
fn a_pad_gets_one_instruction_even_with_three_errors() {
    let mut s=Seat::new(PILOT,0.);
    s.begin();
    s.motor.flight=motor::FINAL;
    s.motor.landing.manual=true;
    s.motor.landing.sink=motor::SINK+1.;
    s.motor.landing.slide=motor::SLIDE+1.;
    s.rider.x=s.motor.landing.deck.x-10.;
    assert_eq!(Next::read(&s).cue,"Turn left");
    s.rider.x=s.motor.landing.deck.x;
    assert_eq!(Next::read(&s).cue,"Climb");
    s.motor.landing.sink=1.;
    assert_eq!(Next::read(&s).cue,"Ease steering");
    s.motor.landing.slide=0.;
    assert_eq!(Next::read(&s).cue,"Land");
}

#[test]
fn uphill_stops_and_boost_are_read_from_the_vehicle() {
    let mut s=Seat::new(CAT,0.);
    s.begin();
    assert_eq!(Next::read(&s).name,"Pickup");
    s.rider.z=s.stop_z();
    s.rider.x=line(s.run,s.rider.z);
    assert_eq!(Next::read(&s).cue,"Brake");
    s.motor.aboard=true;
    assert_eq!(Next::read(&s).name,"Summit");
    let mut s=Seat::new(2,0.);
    s.run=PARK;
    s.drone.active=true;
    s.ready();
    s.begin();
    let n=Next::read(&s);
    assert_eq!(n.name,"Ring 1");
    assert_eq!(n.boost,Some(1.));
    s.drone.charges=1;
    s.next=1;
    let n=Next::read(&s);
    assert_eq!(n.name,"Ring 2");
    assert_eq!(n.boost,Some(1./3.));
}

#[test]
fn each_phone_reads_its_own_rows_and_view_key() {
    for (width,tall,edges) in [(390.,844.,[0.,47.,0.,34.]),(844.,390.,[47.,0.,47.,21.])] {
        let g=Glass{tall,edges};
        let wide=width*g.unit();
        let room=Room::new([0.,0.,wide,HEIGHT],Some(g),0);
        let mut s=Seat::new(0,0.);
        let touch=|a:Area,at:f32|{
            assert!(a[3]-a[1]>=room.finger-0.001 && a[2]-a[0]>=room.finger);
            DeviceInput{device:Device::Touch as u32,pressed:button::A,
                touch:[2.*(a[0]+at*(a[2]-a[0]))/wide-1.,1.-(a[1]+a[3])/HEIGHT],..Default::default()}
        };
        let ticket=room.ticket(&s,false,5);
        let row=|i|touch(ticket.row(i),0.8);
        for i in [0,1,1,1,2,4] {s.read(tap(&s,wide,g,row(i)));}
        assert_eq!((s.gear,s.run,s.job.rival,s.phase),(1,PARK,1,Phase::Riding));
        let [l,_,r,b]=room.target();
        let grip=touch([l,b,r,b+room.finger],0.5);
        for first in [true,false] {
            s.first_person=first;
            let old=s.line.grip.name(true);
            s.read(tap(&s,wide,g,grip));
            assert_ne!(s.line.grip.name(true),old);
            assert!(!s.input.jump);
        }
    }
}

#[test]
fn the_foot_goes_quiet_at_six_seconds_in_either_camera() {
    let room=Room::new([0.,0.,1920.,1080.],None,0);
    for helmet in [true,false] {
        let mut s=Seat::new(0,0.);
        s.begin();
        s.first_person=helmet;
        for ticks in [719,720] {
            s.ticks=ticks;
            let mut o=Overlay::new((1920,1080));
            room.ride(&mut o,&s);
            assert_eq!(o.labels().iter().any(|(word,_)|word.eq_ignore_ascii_case("Jump")),ticks<720);
            assert!(!o.labels().iter().any(|(word,_)|word.contains('/')));
        }
    }
}

#[test]
fn the_rejoin_card_leaves_the_rider_in_view() {
    let room=Room::new([960.,0.,960.,1080.],None,2);
    let mut s=Seat::new(1,0.);
    for phase in [Phase::Riding,Phase::Lift] {
        s.phase=phase;
        for releasing in [false,true] {
            s.releasing=releasing;
            let mut o=Overlay::new((1920,1080));
            room.away(&mut o,&s);
            assert!(o.labels().iter().any(|(word,_)|word.contains("P2")));
            let [l,t,r,b]=o.bounds();
            assert!(l>=960. && r<=1920. && t>=0. && b<270.);
        }
    }
}

#[test]
fn a_thumb_can_find_the_offer_and_lift_keys_in_either_orientation() {
    for (width,tall,edges) in [(390.,844.,[0.,47.,0.,34.]),(844.,390.,[47.,0.,47.,21.])] {
        let g=Glass{tall,edges};
        let wide=width*g.unit();
        let room=Room::new([0.,0.,wide,HEIGHT],Some(g),0);
        let mut s=Seat::new(GUIDE,0.);
        s.device=Device::Touch;
        s.begin();
        s.job.offer=1;
        let mut o=Overlay::new((width as u32,tall as u32));
        room.ride(&mut o,&s);
        let touch=|o:&Overlay,word:&str| {
            let [l,t,r,b]=o.labels().iter().find(|(w,_)|w.eq_ignore_ascii_case(word)).unwrap().1;
            DeviceInput{device:Device::Touch as u32,pressed:button::A,touch:[(l+r)/wide-1.,1.-(t+b)/HEIGHT],..Default::default()}
        };
        let d=touch(&o,"Accept");
        assert!(offered(wide,g,&d));
        assert!(!offered(wide,g,&touch(&o,"Reset")));
        s.read_at(tap(&s,wide,g,d),Some(offered(wide,g,&d)));
        assert_eq!(s.job.bonus,20);
        s.ride_lift(0.1);
        let mut o=Overlay::new((width as u32,tall as u32));
        room.lift(&mut o,&s);
        s.read(tap(&s,wide,g,touch(&o,"View")));
        assert!(s.first_person && s.phase==Phase::Lift);
        s.read(tap(&s,wide,g,touch(&o,"Skip")));
        assert_eq!(s.phase,Phase::Ready);
    }
}

#[test]
fn flare_clears_the_ski_tips_and_the_first_six_seconds_of_keys() {
    for width in [1920.,958.] {
        let room=Room::new([0.,0.,width,HEIGHT],None,usize::from(width<1920.));
        let n=Next{cue:"Flare".into(),..Default::default()};
        let mut o=Overlay::new((1920,1080));
        room.cue(&mut o,&n);
        let [_,top,_,bottom]=o.bounds();
        assert!(top>HEIGHT*0.86);
        assert!(bottom<room.edges[3]-58.*room.k);
    }
}
