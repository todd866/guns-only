//! A late but legal rotation still has pitch left when the judge awards
//! the trick. Follow the visible rig across that exact simulation step.
use super::*;
use super::super::super::{DT,Device,DeviceInput,PARK,Phase,Seat,key,surface};

// Rider-relative head, pelvis, ankles, then tip and tail on each outside rail.
fn frame(s:&Seat,second:bool,tick:i32)->[P;8] {
    let mut r=s.rider;
    let plane=surface(r.x,r.z,false);
    let mut grade=[plane.dx,plane.dz];
    let posture=s.line.posture(&r,s.air,true,&mut grade);
    let axis=V3::UP.cross(V3::from_heading(r.yaw,0.));
    let angle=s.spin+s.line.settle+if s.switch {PI}else{0.};
    r.yaw+=angle;
    let pitch=s.stunt_pitch().map(|a|(axis,a));
    assert!(tick>0 || pitch.is_some());
    let m=Motion{pitch,ride_out:s.line.ride_out.balance(),twist:s.twist(0.),reverse:reverse(angle),posture:Some(posture),
        balance:Some(s.balance.pose),speed:Some(s.balance.speed),compression:s.compression,
        grip:s.line.grip,reach:s.line.reach,press:s.stroke.press,tuck:s.stroke.tuck,
        plant:s.stroke.plant,skate:s.stroke.skate,..Default::default()};
    let mut p=compute_pose(&r,second,grade,f64::from(s.ticks)*DT,m);
    if let Some((axis,a))=pitch {support(&mut p,&r,axis,a);}

    let floor=P(r.x,plane.height,r.z);
    let normal=P(-plane.dx,1.,-plane.dz).norm();
    let board=r.sport==Sport::Board;
    let profile=if board {&edge::BOARD[..]}else{&edge::SKI[..]};
    let mut lowest=f64::INFINITY;
    let mut ends=|i:usize| {
        let (base,b,z)=if board {
            (p.board_origin,p.board_b,if i==usize::from(second) {0.265}else{-0.265})
        }else{(p.ski_origin[i],p.ski_b[i],-0.02)};
        assert!(b.map(base,0.,0.105,z).sub(p.ankle[i]).len()<1e-7);
        for (a,c,len) in [(p.hip[i],p.knee[i],0.44),(p.knee[i],p.ankle[i],0.43),
            (p.shoulder[i],p.elbow[i],UPPER_ARM),(p.elbow[i],p.hand[i],FOREARM)] {
            assert!((a.sub(c).len()-len).abs()<1e-7);
        }
        if !board {
            assert!((p.pole_tip[i].sub(p.hand[i]).len()-1.08).abs()<1e-6);
            assert!(p.pole_tip[i].sub(floor).dot(normal)>= -1e-6);
        }
        // Both bottom corners at every mesh station, including the rocker.
        if !board || i==0 {
            for &(z,w,y,_) in profile {
                for x in [-w,w] {
                    let gap=b.map(base,x,y,z).sub(floor).dot(normal);
                    lowest=lowest.min(gap);
                    assert!(gap>= -1e-6,"{} {second} {} t={tick} rail {i} x={x} z={z} gap={gap}",
                        s.gear,s.last.flips);
                }
            }
        }
        [profile.len()-1,0].map(|k|{
            let (z,w,y,_)=profile[k];
            b.map(base,if i==0 {-w}else{w},y,z)
        })
    };
    let [tip_l,tail_l]=ends(0);
    let [tip_r,tail_r]=ends(1);
    // With yaw left over, just one ski can take the first contact.
    if tick>=0 && pitch.is_some() {assert!((lowest-0.004).abs()<1e-5,"t={tick} gap {lowest}");}
    [p.head_pos,p.pelvis_pos,p.ankle[0],p.ankle[1],tip_l,tail_l,tip_r,tail_r]
        .map(|v|v.sub(P(r.x,r.y,r.z)))
}

#[test]
fn late_clean_flips_settle_without_a_cut_at_contact() {
    for gear in 0..2 {
        for second in [false,true] {
            for (flip,push) in [(1,key::UP),(-1,key::DOWN)] {
                for switch in [false,true] {
                    // No yaw, or a half turn released on opposite sides
                    // of the centre. A half turn swaps the loaded end.
                    for spin in [0,-51,67] {landing(gear,second,flip,push,switch,spin);}
                }
            }
        }
    }
}

fn landing(gear:usize,second:bool,flip:i32,push:u32,switch:bool,spin:i32) {
    let mut s=Seat::new(gear,if second {1.6}else{-1.6});
    s.run=PARK;s.ready();s.begin();s.switch=switch;
    while s.air==0 || s.line.remaining>111 {
        let turning=s.air>0 && s.air<=spin.unsigned_abs();
        let keys=if !turning {0}else if spin>0 {key::RIGHT}else{key::LEFT};
        s.read(DeviceInput{device:Device::Keyboard as u32,keys,..Default::default()});
        s.tick(false);
        assert!(s.ticks<2000);
    }
    assert_eq!(s.line.remaining,111);
    assert!(s.stunt_pitch().is_none());
    s.read(DeviceInput{device:Device::Keyboard as u32,keys_pressed:push,..Default::default()});
    assert_eq!(s.flip,flip);
    for _ in 0..96 {s.tick(false);}
    for t in -15..-1 {
        frame(&s,second,t);
        s.tick(false);
    }
    assert!(!s.rider.grounded);
    let mut before=frame(&s,second,-1);
    let mut contact=[0.;8];
    let mut after=[0_f64;8];
    for tick in 0..=60 {
        s.tick(false);
        assert!(s.rider.grounded);
        if tick==12 {
            let [hip,arms]=s.line.ride_out.balance();
            assert!(hip*f64::from(flip)>0.90 && arms*f64::from(flip)>0.6);
        }
        let now=frame(&s,second,tick);
        let peak=if tick==0 {&mut contact}else{&mut after};
        for i in 0..8 {peak[i]=peak[i].max(now[i].sub(before[i]).len());}
        before=now;
    }
    println!("stomp {gear} {second} {flip} {switch} {spin} contact {contact:.3?} recovery {after:.3?}");
    assert_eq!((s.last.switch,s.switch,s.last.spin),(switch,switch ^ (spin!=0),spin.signum()));
    assert_eq!(s.line.ride_out.balance(),[0.;2]);
    let value=450+75*u32::from(switch)+180*u32::from(spin!=0);
    assert_eq!((s.last.flips,s.last.grab,s.points,s.falls,s.phase),(flip,false,value,0,Phase::Riding));
    assert!(s.stunt_pitch().is_none());
    assert!(contact.into_iter().chain(after).all(|step|step<0.095));
}
