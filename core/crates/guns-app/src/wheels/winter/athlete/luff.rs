//! Follow the pilot from a short flare into stalled flight and out again.
use super::*;
use super::super::{DT,ENDS,Input,Seat,Surface,breeze::Section};

fn pilot(second:bool)->Seat {
    let mut s=Seat::new(2,if second {1.6}else{-1.6});
    s.begin();
    s.first_person=true;
    s.rider=Rider::new(Sport::Wing,s.offset,2100.,0.);
    s.rider.grounded=false;
    s.rider.wing=1.;
    s.rider.vz=13.;
    s.rider.vy= -2.8;
    s
}

// Same order as a flying seat, in a still air mass high above the snow.
fn advance(s:&mut Seat,lean:f64,turn:f64) {
    s.ticks+=1;
    let mut input=Input{lean,turn,jump:false};
    let section=Section::default();
    s.flight.controls(&s.rider,&mut input,ENDS[s.run]);
    s.rider.step(input,|_,_|Surface{wind:section.mean,..Default::default()});
    s.flight.sail.advance(&s.rider,section,s.flight.pull);
    assert!(!s.rider.grounded && !s.rider.fallen && s.rider.wing>0.9);
}

#[derive(Clone,Copy)]
struct Sample {
    // Longitudinal boot travel relative to the hips, independent of airspeed.
    legs:[f64;2],
    // External hand height in the harness frame and helmet grip height on glass.
    hands:[[f64;2];2],
}

fn sample(s:&Seat,second:bool)->Sample {
    let r=&s.rider;
    let sail=&s.flight.sail;
    let m=Motion{luff:sail.luff,load:sail.load,sail:sail.shape,pull:s.flight.pull,
        toggle:s.flight.toggle,posture:Some((1.,0.)),..Default::default()};
    let mut p=compute_pose(r,second,[0.;2],f64::from(s.ticks)*DT,m);
    let bindings_and_arms=|p:&Pose| {
        for i in 0..2 {
            let socket=p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02);
            assert!(socket.sub(p.ankle[i]).len()<1e-7,"binding {i} tick {}",s.ticks);
            assert!((p.elbow[i].sub(p.shoulder[i]).len()-UPPER_ARM).abs()<1e-7);
            assert!((p.hand[i].sub(p.elbow[i]).len()-FOREARM).abs()<1e-7);
        }
    };
    bindings_and_arms(&p);
    let legs=[0,1].map(|i|{
        assert!((p.knee[i].sub(p.hip[i]).len()-0.44).abs()<1e-7);
        assert!((p.ankle[i].sub(p.knee[i]).len()-0.43).abs()<1e-7);
        p.ankle[i].sub(p.hip[i]).dot(p.horiz_b.f)
    });
    let outside=[0,1].map(|i|{
        let (handle,line)=toggle_handle(&p,i,false);
        assert!(handle.sub(p.hand[i]).len()<0.05 && line.sub(handle).len()<1e-7);
        handle.sub(p.shoulder_c).dot(p.torso_b.u)
    });
    let aspect=0.89;
    let cam=s.camera(aspect);
    helmet_sleeves(&mut p,cam,aspect,r,m);
    bindings_and_arms(&p);
    let helmet=[0,1].map(|i|{
        let (handle,line)=toggle_handle(&p,i,true);
        assert!(handle.sub(helmet::grip(&p,i)).len()<1e-7);
        assert!(line.sub(handle).sub(p.hand_b[i].u.mul(0.069)).len()<1e-7);
        let local=cam.att.unrotate(handle.v()-cam.eye);
        let (x,y)=cam.project(aspect,handle.v()).expect("brake behind the pilot");
        assert!(local.z>cam.near && x.abs()<0.95 && y.abs()<0.8,"tick {} grip {i}: {x} {y}",s.ticks);
        local.y
    });
    Sample{legs,hands:[outside,helmet]}
}

#[test]
fn hold_past_the_flare_then_refill_and_swing_back_under_the_wing() {
    for second in [false,true] {
        let mut deep=pilot(second);
        let mut short=pilot(second);
        let mut trim=deep.rider;
        let high=sample(&deep,second);
        let mut last=high;
        let mut low=high;
        let mut sink=0.;
        let mut surge=0_f64;
        let mut overshoot=0_f64;
        let mut travel=[0_f64;2];
        for tick in 1..=960 {
            advance(&mut deep,if tick<=480 {-1.}else{0.},0.);
            advance(&mut short,if tick<=90 {-0.45}else{0.},0.);
            let r=&deep.rider;
            let luff=deep.flight.sail.luff;
            let now=sample(&deep,second);
            assert!((luff.fold[0]-luff.fold[1]).abs()<1e-7 && luff.swing.is_finite());
            assert!((0.0..=1.0).contains(&luff.surge));
            for hand in now.hands {assert!((hand[0]-hand[1]).abs()<0.005);}
            for i in 0..2 {
                assert!((now.legs[i]-last.legs[i]).abs()<0.04,"leg {i} tick {tick}");
            }
            if tick<=90 {
                trim.step(Input::default(),|_,_|Surface::default());
                assert_eq!(*r,short.rider);
                assert!(r.wing_stall<0.05 && luff.fold[0]<0.1);
                if tick==72 {assert!(r.vy>trim.vy+0.5 && r.speed()<trim.speed()-0.5);}
            }else if tick==480 {
                assert!(r.wing_stall>0.9 && luff.fold[0]>0.3 && luff.swing>0.5);
                assert!(r.vy<short.rider.vy-3.);
                low=now;
                sink=r.vy;
                for view in 0..2 {
                    for i in 0..2 {assert!(high.hands[view][i]-low.hands[view][i]>0.15);}
                }
            }else if tick>480 {
                surge=surge.max(luff.surge);
                overshoot=overshoot.min(luff.swing);
                for (i,d) in travel.iter_mut().enumerate() {*d=d.max((now.legs[i]-low.legs[i]).abs());}
            }
            last=now;
        }
        assert!(deep.rider.vy>sink+3. && deep.rider.vz>9. && deep.rider.wing_stall<0.05);
        let luff=deep.flight.sail.luff;
        assert!(surge>0.1 && overshoot< -0.03 && luff.surge<0.05 && luff.fold[0]<0.05);
        assert!(travel.iter().all(|d|*d>0.04),"leg travel {travel:?}");
        for view in 0..2 {
            for i in 0..2 {assert!((last.hands[view][i]-high.hands[view][i]).abs()<0.02);}
        }
    }
}

#[test]
fn release_the_pulled_toggle_while_the_pilot_is_still_banked() {
    for (second,turn,side) in [(false,-1.,0),(true,1.,1)] {
        let mut s=pilot(second);
        let high=sample(&s,second);
        for _ in 0..24 {advance(&mut s,0.,turn);}
        let pulled=sample(&s,second);
        for _ in 0..18 {advance(&mut s,0.,0.);}
        let released=sample(&s,second);
        assert!(s.rider.edge*turn>0.05 && s.flight.toggle==0.);
        for view in 0..2 {
            let start=high.hands[view];
            let down=pulled.hands[view];
            let up=released.hands[view];
            assert!(start[side]-down[side]>0.12 && (start[1-side]-down[1-side]).abs()<0.04);
            for i in 0..2 {assert!((up[i]-start[i]).abs()<0.04);}
        }
    }
}

#[test]
fn real_ribs_tuck_then_surge_past_the_harness() {
    let mut s=pilot(false);
    let mut trim=0.;
    let mut forward=f64::NEG_INFINITY;
    let mut after=None;
    let mut peak=0_f64;
    let mut high=0_f64;
    let mut drift=0_f64;
    for tick in 1..=960 {
        advance(&mut s,if (121..=540).contains(&tick) {-1.}else{0.},0.);
        let f=&s.flight;
        let r=&s.rider;
        let sail=&f.sail;
        let m=Motion{luff:sail.luff,load:sail.load,sail:sail.shape,pull:f.pull,toggle:f.toggle,
            posture:Some((1.,0.)),..Default::default()};
        let t=f64::from(tick)*DT;
        let p=compute_pose(r,false,[0.;2],t,m);
        let mount=p.torso_b.map(p.shoulder_c,0.,-0.10,0.095);
        let c=canopy(r,&p,m,t,mount);
        if tick<=540 {
            assert_ne!(f.stall_cue(r),Some("Let the wing fill"),"still pulling on tick {tick}");
        }
        let width=c.prof[32][0].sub(c.prof[0][0]).dot(c.wing_b.r);
        // Compare the wind and collision envelope with the top skin a
        // quarter of the way back from the nose on the same three ribs.
        let stations=super::super::breeze::arch(r,sail);
        for (j,station) in [16,0,32].into_iter().zip(stations) {
            let gap=c.prof[j][1].lerp(c.prof[j][2],0.375).v()-station;
            high=high.max(gap.y.abs());
            drift=drift.max(gap.length());
        }
        let crown=c.prof[16][2].sub(mount);
        let tip=c.prof[0][2].sub(mount);
        // The upper surface clears the B attachment even in a thin cell.
        for (ring,angle) in c.prof.iter().zip(c.angles) {
            let normal=c.wing_b.vec(angle.sin(),angle.cos(),0.);
            let gap=ring[1].lerp(ring[2],7./12.).sub(ring[6]).dot(normal);
            assert!(gap>0.012,"tick {tick} skin separation {gap}");
        }
        if let Some((last,previous))=after {
            peak=peak.max(tip.sub(last).len()).max(crown.sub(previous).len());
        }
        after=Some((tip,crown));
        if tick==120 {trim=width;}
        if tick==210 {
            assert!(width>trim*0.97 && f.stall_cue(r).is_none());
            assert!(sail.flutter().iter().all(|v|*v<0.35));
        }
        if tick==540 {
            assert!(width<trim*0.82 && width>trim*0.68 && tip.1>0.20 && crown.2< -1.);
            assert_eq!(f.stall_cue(r),Some("Release brakes"));
            assert!(sail.flutter().iter().all(|v|*v>0.68));
            println!("luff span {trim:.2} to {width:.2} m, sink {:.2} m/s", -r.vy);
        }
        if tick==564 {assert_eq!(f.stall_cue(r),Some("Let the wing fill"));}
        if tick>540 {forward=forward.max(crown.2);}
        if tick==960 {
            assert!(width>trim*0.97 && f.stall_cue(r).is_none());
            assert!(sail.flutter().iter().all(|v|*v<0.2));
        }
    }
    println!("luff forward {forward:.3} m, largest step {peak:.3} m");
    println!("luff station error {high:.3} m vertical, {drift:.3} m total");
    assert!(high<0.14 && drift<0.24);
    assert!(forward>0.24 && peak<0.16);
}
