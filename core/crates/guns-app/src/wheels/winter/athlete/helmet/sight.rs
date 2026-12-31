//! Project the glove after both arm bones have been solved.
mod depth;
use super::*;
use super::super::super::{Seat,PARK,surface};

fn rider(s:&Seat,second:bool,aspect:f64)->(Camera,Pose) {
    let cam=s.camera(aspect);
    let mut r=s.rider;
    let angle=s.spin+s.line.settle+if s.switch {PI}else{0.};
    let shifty=s.shifty(second);
    r.yaw+=angle+shifty;
    let face=surface(r.x,r.z,false);
    let mut grade=[face.dx,face.dz];
    let posture=s.line.posture(&s.rider,s.air,true,&mut grade);
    let motion=Motion{switch_entry:s.line.switch_entry,twist:s.twist(shifty),grip:s.line.grip,reach:s.line.reach,
        held:Some(s.held),indy_fold:s.indy_fold(),reverse:reverse(angle),
        posture:Some(posture),balance:Some(s.riding_balance()),speed:Some(s.balance.speed),..Default::default()};
    let mut p=compute_pose(&r,second,grade,0.,motion);
    let points=p.hand;
    helmet_sleeves(&mut p,cam,aspect,&r,motion);
    super::tests::lengths(&p);
    if posture.0==1. && s.line.reach>0.9999 {
        for (i,held) in points.into_iter().enumerate() {
            let shin=p.knee[i].sub(p.ankle[i]);
            assert!((shin.len()-0.43).abs()<1e-6);
            assert!((p.hip[i].sub(p.knee[i]).len()-0.44).abs()<1e-6);
            let socket=if s.gear==0 {p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02)}
                else{p.board_b.map(p.board_origin,0.,0.105,if i==usize::from(second) {0.265}else{-0.265})};
            assert!(socket.sub(p.ankle[i]).len()<1e-6,
                "socket miss {} leg {} gear {} {:?} spin {} edge {} second {second} side {i}",
                socket.sub(p.ankle[i]).len(),socket.sub(p.hip[i]).len(),s.gear,s.line.grip,s.spin,s.rider.edge);
            if s.gear==0 {
                let pole=p.pole_tip[i].sub(grip(&p,i));
                assert!((pole.len()-1.08).abs()<1e-6);
                let shaft=cam.att.unrotate(pole.v());
                assert!(shaft.y< -0.6 && shaft.z<0.);
            }
            if !holds(s,second,i) {continue}
            let sign=if i==0 {-1.}else{1.};
            let target=match (s.gear,s.line.grip) {
                (0,Grip::Standard) if s.line.switch_entry=>p.ski_b[i].map(p.ski_origin[i],sign*0.048,0.021,-0.31),
                (0,Grip::Standard)=>p.ski_b[i].map(p.ski_origin[i],sign*0.04,0.026,0.33),
                (0,_)=>p.ski_b[i].map(p.ski_origin[i],sign*0.04,0.045,0.82),
                (_,Grip::Standard)=>p.board_b.map(p.board_origin,sign*0.125,0.04,-0.14),
                (_,Grip::Front)=>p.board_b.map(p.board_origin,0.,0.07,0.80),
                (_,Grip::Back)=>p.board_b.map(p.board_origin,0.,0.065,-0.765),
            };
            assert!(held.sub(grip(&p,i)).len()<1e-6);
            assert!(held.sub(target).len()<0.035,
                "miss {} gear {} {:?} spin {} edge {} second {second} side {i}",
                held.sub(target).len(),s.gear,s.line.grip,s.spin,s.rider.edge);
        }
    }
    (cam,p)
}

fn holds(s:&Seat,second:bool,i:usize)->bool {
    match (s.gear,s.line.grip) {
        (0,Grip::Standard)=>true,
        (0,Grip::Front)=>i==0,
        (0,Grip::Back)=>i==1,
        (_,Grip::Front)=>i==usize::from(second),
        _=>i!=usize::from(second),
    }
}

#[test]
fn follow_a_locked_grip_around_the_full_circle() {
    for gear in 0..2 {
        for kind in [Grip::Front,Grip::Back,Grip::Standard] {
            for (second,switch) in [(false,false),(true,false),(false,true),(true,true)] {
                if switch && (gear!=0 || !matches!(kind,Grip::Standard)) {continue}
                let mut s=Seat::new(gear,if second {1.6}else{-1.6});
                s.run=PARK;s.ready();s.begin();s.first_person=true;
                s.switch=switch;s.line.grip=kind;
                for _ in 0..1320 {
                    s.grab=s.air>0;
                    s.tick(false);
                    if s.air==80 {break}
                }
                assert!(s.air==80 && s.line.reach>0.9999);
                assert_eq!(s.line.switch_entry,switch);
                for aspect in [0.46,0.89,1.78] {
                    for step in 0..360 {
                        s.rider.edge=[0.,0.6,-0.6][step/120];
                        s.spin=(step%120) as f64*PI/60.;
                        let (cam,p)=rider(&s,second,aspect);
                        for i in 0..2 {
                            let hip=cam.att.unrotate(p.hip[i].v()-cam.eye);
                            assert!(hip.y+hip.z*(cam.fov_y*0.5).tan()< -0.12);
                            assert!(p.knee[i].sub(p.ankle[i]).dot(p.foot_b[i].u)>0.);
                            if !holds(&s,second,i) {continue}
                            let point=grip(&p,i).v();
                            assert!(cam.att.unrotate(point-cam.eye).z>0.40);
                            let (x,y)=cam.project(aspect,point).expect("palm behind the lens");
                            assert!(x.abs()<0.55 && (-0.82..-0.28).contains(&y),"{gear} {kind:?} {step} {x} {y}");
                        }
                        if gear==0 && matches!(kind,Grip::Standard) {
                            let span=cam.att.unrotate(grip(&p,1).sub(grip(&p,0)).v()).x;
                            let left=p.pole_tip[0].sub(grip(&p,0));
                            let right=p.pole_tip[1].sub(grip(&p,1));
                            assert!(span*cam.att.unrotate(right.sub(left).v()).x>= -1e-8);
                        }
                    }
                }
            }
        }
    }
}

// Monitor the whole near rig. A stable palm alone cannot catch a
// binding flipping about that palm on the way into or out of a tuck.
struct Sample {
    eye:V3,
    aim:V3,
    hand:V3,
    boot:[V3;2],
    knees:[V3;2],
    elbows:[V3;2],
}

#[test]
fn reach_hold_open_and_return_to_the_landing_in_both_stances() {
    for gear in 0..2 {
        for grip_kind in [Grip::Standard,Grip::Front,Grip::Back] {
            for (second,sign) in [(false,1.),(true,-1.)] {
                for switch in [false,true] {
                    let mut s=Seat::new(gear,if second {1.6}else{-1.6});
                    s.run=PARK;s.ready();s.begin();s.first_person=true;
                    s.switch=switch;
                    s.line.grip=grip_kind;
                    let mut prev:[Option<Sample>;3]=[const {None};3];
                    let mut obscured=[[0;2];3];
                    let (lip,landing,open)=if gear==1 {(1186,1369,19)}else{(1177,1367,28)};
                    for tick in 0..landing+10 {
                        s.input.turn=if (lip-24..landing-open).contains(&tick) {sign}else{0.};
                        s.grab=(lip..landing-24).contains(&tick);
                        s.tick(false);
                        if tick<lip-4 {continue}
                        for (j,aspect) in [0.46,0.89,1.78].into_iter().enumerate() {
                            let (cam,p)=rider(&s,second,aspect);
                            if matches!(grip_kind,Grip::Standard) && s.line.reach>0.9999 {
                                for (i,f) in depth::held(&s,cam,&p,second,aspect).into_iter().enumerate() {
                                    let Some(f)=f else {continue};
                                    // At 120 Hz a passing knee gets at most a tenth of a second.
                                    let count=&mut obscured[j][i];
                                    *count=if f<0.5 {*count+1}else{0};
                                    assert!(*count<=12,"{gear} {second} {switch} {aspect} hand {i} tick {tick}");
                                }
                            }
                            let r=&s.rider;
                            let eye=cam.eye-v3(r.x,r.y,r.z);
                            let aim=cam.att.forward();
                            let side=usize::from(!holds(&s,second,0));
                            let hand=cam.att.unrotate(grip(&p,side).v()-cam.eye);
                            let boot=p.ankle.map(|v|cam.att.unrotate(v.v()-cam.eye));
                            let elbows=p.elbow.map(|v|cam.att.unrotate(v.v()-cam.eye));
                            let knees=p.knee.map(|v|cam.att.unrotate(v.v()-cam.eye));
                            assert!(eye.x.hypot(eye.z)<1.03);
                            if let Some(last)=&prev[j] {
                                assert!((eye-last.eye).length()<0.10 && (eye.y-last.eye.y).abs()<0.014,
                                    "eye {gear} {grip_kind:?} {second} {switch} {tick} {aspect} {:?}",eye-last.eye);
                                assert!((aim-last.aim).length()<0.008 && (hand-last.hand).length()<0.12,
                                    "hand {gear} {grip_kind:?} {second} {switch} {tick} {aspect} step {}",
                                    (hand-last.hand).length());
                                for i in 0..2 {
                                    assert!((boot[i]-last.boot[i]).length()<0.25,
                                        "boot {gear} {grip_kind:?} {second} {switch} {tick} {i} {aspect} step {}",
                                        (boot[i]-last.boot[i]).length());
                                    assert!((knees[i]-last.knees[i]).length()<0.21);
                                    if gear==0 && matches!(grip_kind,Grip::Standard) {
                                        let step=(elbows[i]-last.elbows[i]).length();
                                        assert!(step<0.14,"elbow {second} {switch} {tick} {i} {aspect} step {step}");
                                    }
                                    if gear==1 && matches!(grip_kind,Grip::Standard) && s.line.reach>0.9999 {
                                        // Remove the board's travel. A sudden change of bend can
                                        // whip the knee across the lens even with a steady hand.
                                        let shin=knees[i]-boot[i];
                                        let delta=(shin-(last.knees[i]-last.boot[i])).length();
                                        assert!(delta<0.075,"shin {second} {switch} {tick} {i} {aspect} step {delta}");
                                    }
                                }
                            }
                            prev[j]=Some(Sample{eye,aim,hand,boot,knees,elbows});
                        }
                    }
                    assert_eq!(s.falls,0);
                    assert!(s.last.grab && s.last.spin.abs()==3 && s.switch!=switch);
                }
            }
        }
    }
}

#[test]
fn delayed_indys_and_second_catches_reach_the_same_edge_in_both_views() {
    for second in [false,true] {
        for switch in [false,true] {
            // First full reach well after takeoff, a complete release and
            // re-grab, then the last 21 ticks before the automatic opening.
            for (start,again) in [(1230,false),(1270,true),(1334,false)] {
                let mut s=Seat::new(1,if second {1.6}else{-1.6});
                s.run=PARK;s.ready();s.begin();s.first_person=true;
                s.switch=switch;
                for tick in 0..1369 {
                    s.input.turn=if (1162..1350).contains(&tick) {if second {-1.}else{1.}}else{0.};
                    s.grab=tick>=start || (again && (1186..1210).contains(&tick));
                    s.tick(false);
                    if tick<start {continue}
                    for aspect in [0.46,1.78] {
                        let (_,p)=rider(&s,second,aspect);
                        if tick==start+20 {
                            assert!(p.indy.pressure>0.999,"{start} {again} {second} {switch} {}",p.indy.pressure);
                        }
                        if tick>=1358 {assert_eq!(p.indy.pressure,0.);}
                    }
                }
                assert_eq!((s.last.grab,s.falls,s.last.spin),(true,0,if second {-3}else{3}),
                    "{start} {again} {second} {switch}");
            }
        }
    }
}
