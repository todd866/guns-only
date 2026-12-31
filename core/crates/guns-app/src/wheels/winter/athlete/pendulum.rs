//! Under the wing the foot targets move, but a boot never leaves its binding.
use super::*;
use super::super::{DT,Input,PARK,Resort,Seat};
use crate::land::Plain;

fn sample(s:&Seat,second:bool)->Pose {
    let f=&s.flight;
    let mut grade=[0.;2];
    let (air,wire)=f.posture(&s.rider,&mut grade);
    let m=Motion{posture:Some((air,0.)),wire,hang:f.harness.sample,balance:Some(s.balance.pose),
        sail:f.sail.shape,luff:f.sail.luff,load:f.sail.load,toggle:f.toggle,pull:f.pull,..Default::default()};
    let p=compute_pose(&s.rider,second,grade,f64::from(s.ticks)*DT,m);
    for i in 0..2 {
        let socket=p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02);
        assert!(socket.sub(p.ankle[i]).len()<1e-7,"boot {i} at {}",s.ticks);
        assert!((p.knee[i].sub(p.hip[i]).len()-0.44).abs()<1e-7);
        assert!((p.ankle[i].sub(p.knee[i]).len()-0.43).abs()<1e-7);
    }
    for (end,half,rise,_) in edge::SKI {
        let [l,r]=[0,1].map(|i|p.ski_b[i].map(p.ski_origin[i],if i==0 {half}else{-half},rise,end));
        assert!(r.sub(l).dot(p.horiz_b.r)>0.04,"crossed skis at {}",s.ticks);
    }
    p
}

#[test]
fn bank_then_reverse_under_a_storm_wing_in_both_seats() {
    let mut party=Resort::new(&Plain,3);
    party.storm=true;
    for s in &mut party.seats {
        s.gear=2;
        s.run=PARK;s.event.active=true;s.ready();s.begin();
        s.first_person=true;
    }
    let mut heading=[0.;2];
    let mut last=[0.;2];
    let mut pulse=[0_f32;2];
    for tick in 0..865 {
        for (i,s) in party.seats.iter_mut().enumerate() {
            let sign=if i==0 {1.}else{-1.};
            let turn=match tick {300..390=>sign,390..480=>-sign,_=>0.};
            s.input=Input{turn,lean:if (552..744).contains(&tick) {-1.}else{0.},jump:false};
        }
        party.tick(2);
        if tick<240 {continue}
        for (i,s) in party.seats.iter().enumerate() {
            assert!(!s.rider.grounded && s.rider.wing>0.9);
            let p=sample(s,i==1);
            let d=p.ski_origin[1].sub(p.ski_origin[0]);
            let lead=d.dot(p.horiz_b.f);
            let sign=if i==0 {1.}else{-1.};
            let pitch=p.ski_b[1].f.1-p.ski_b[0].f.1;
            if tick==300 || tick==412 {heading[i]=s.rider.yaw;}
            if tick>240 {assert!((lead-last[i]).abs()<0.018,"snap at {tick}");}
            last[i]=lead;
            if tick==380 || tick==470 {
                let inside=if tick==380 {sign}else{-sign};
                assert!(inside*lead>0.10 && inside*d.1>0.06 && inside*pitch>0.07);
                assert!(inside*s.rider.edge>0.5 && inside*s.flight.harness.sample.across< -0.025);
                assert!(inside*(s.rider.yaw-heading[i])>0.025);
                for aspect in [0.89,16./9.] {
                    let cam=s.camera(aspect);
                    let [l,r]=[0,1].map(|k|{
                        let tip=p.ski_b[k].map(p.ski_origin[k],0.,0.078,0.94);
                        let (x,y)=cam.project(aspect,tip.v()).expect("tip behind helmet");
                        assert!(x.abs()<0.92 && y.abs()<0.85);
                        y
                    });
                    assert!((r-l).abs()>0.06,"level tips in seat {i} at {tick}");
                }
            }
            if tick==412 {
                // The hand has already changed sides. The knees have yet
                // to pass each other and the skis still lead into turn one.
                assert!(s.flight.toggle*sign< -0.4 && lead*sign>0.);
            }
            if (390..480).contains(&tick) {pulse[i]=pulse[i].max(party.feedback(i)[1]);}
        }
    }
    assert!(pulse.into_iter().all(|n|n>0.14));
}

#[test]
fn unequal_tip_pressure_moves_the_knees_with_neutral_hands_and_settles() {
    let mut party=Resort::new(&Plain,3);
    let s=&mut party.seats[1];
    s.gear=2;s.ready();s.begin();
    s.rider=Rider::new(Sport::Wing,0.,2100.,0.);
    s.rider.grounded=false;
    s.rider.wing=1.;
    s.rider.vz=15.;
    s.flight.clearance=25.;
    let mut peak=0_f32;
    for tick in 0..300 {
        let s=&mut party.seats[1];
        s.flight.sail.load=if (45..105).contains(&tick) {[-0.18,0.15]}else{[0.;2]};
        s.flight.transfer(&s.rider,&s.event);
        if tick==100 {
            let p=sample(s,true);
            assert!(p.ski_origin[0].2-p.ski_origin[1].2>0.08);
        }
        peak=peak.max(party.feedback(1)[1]);
        assert_eq!(party.feedback(0)[1],0.);
    }
    assert!(peak>0.04 && peak<=0.4);
    assert_eq!(party.feedback(1)[1],0.);
    let s=&mut party.seats[1];
    assert!(s.flight.harness.sample.lead.abs()<0.0001);
    s.flight.sail.load=[0.21,-0.22];
    for _ in 0..32 {s.flight.transfer(&s.rider,&s.event);}
    assert!(s.flight.harness.sample.lead>0.3);
    s.rider.grounded=true;
    s.flight.transfer(&s.rider,&s.event);
    assert_eq!(s.flight.harness.sample.lead,0.);
    assert_eq!(s.flight.harness.pulse,0.);
}
