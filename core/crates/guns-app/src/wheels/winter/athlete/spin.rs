//! Sample the solved skeleton, including the shifty and touchdown fold,
//! on every step of the same first jump as the park motion capture.
use super::*;
use super::super::{PARK,Seat,DT,surface};
use guns_core::math::{atan2,wrap_pi};

mod weight;

pub(super) fn pose(s:&Seat,second:bool)->Pose {
    let rot=s.spin+s.line.settle+if s.switch {PI}else{0.};
    let mut r=s.rider;
    r.yaw+=rot+s.shifty(second);
    let face=surface(r.x,r.z,false);
    let mut grade=[face.dx,face.dz];
    let posture=s.line.posture(&s.rider,s.air,true,&mut grade);
    let motion=Motion{switch_entry:s.line.switch_entry,twist:s.twist(s.shifty(second)),reverse:reverse(rot),reach:s.line.reach,
        grip:s.line.grip,posture:Some(posture),compression:s.compression,held:Some(s.held),
        indy_fold:s.indy_fold(),cant:s.wake.glide.offset(&s.rider),
        speed:Some(s.balance.speed),balance:Some(s.riding_balance()),..Default::default()};
    compute_pose(&r,second,grade,f64::from(s.ticks)*DT,motion)
}

fn check_bindings(p:&Pose,board:bool,second:bool) {
    for i in 0..2 {
        let boot=if board {
            let front=i==usize::from(second);
            p.board_b.map(p.board_origin,0.,0.105,if front {0.265}else{-0.265})
        }else{p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02)};
        assert!(p.ankle[i].sub(boot).len()<1e-7);
        for (a,b,len) in [(p.hip[i],p.knee[i],0.44),(p.knee[i],p.ankle[i],0.43),
            (p.shoulder[i],p.elbow[i],UPPER_ARM),(p.elbow[i],p.hand[i],FOREARM)] {
            assert!((a.sub(b).len()-len).abs()<1e-7);
        }
    }
}

#[test]
fn wind_unwind_and_spot_a_540_without_whipping_the_head_at_each_half_turn() {
    for gear in 0..2 {
        let board=gear==1;
        let (lip,landing,open)=if board {(1186,1369,19)}else{(1177,1367,28)};
        for second in [false,true] {
            for sign in [-1.,1.] {
                let starts=[(false,false,true),(true,false,true),(false,true,true),(true,true,true),(true,true,false)];
                for (switch,grab,wind) in starts {
                    let mut s=Seat::new(gear,-1.6);
                    s.run=PARK;s.ready();s.begin();
                    s.switch=switch;
                    s.line.grip=Grip::Front;
                    let mut prev=None;
                    for tick in 0..landing+84 {
                        let turning=if wind {lip-24..landing-open}else{lip..lip+59};
                        s.input.turn=if turning.contains(&tick) {sign}else{0.};
                        s.grab=grab && (lip..lip+70).contains(&tick);
                        s.tick(false);
                        if tick<lip-30 {continue}
                        let twist=s.line.wind.pose;
                        if wind && s.ticks==lip-1 {
                            assert!(twist.chest*sign< -0.21 && twist.arms*sign< -0.19);
                        }
                        if s.air==24 {
                            assert!(twist.gaze*sign>twist.chest*sign && twist.chest*sign>twist.arms*sign);
                        }
                        let p=pose(&s,second);
                        check_bindings(&p,board,second);
                        let eye=atan2(p.head_b.f.0,p.head_b.f.2);
                        if let Some(a)=prev {
                            let step=wrap_pi(eye-a)*sign;
                            let info=(gear,second,sign,switch,grab,tick);
                            assert!(step.abs()<0.115,"{info:?} step {step}, preloaded {wind}");
                            if !grab && s.air>48 && s.line.remaining>60 {
                                assert!(step>0.,"{info:?} reversed during the spin by {step}");
                            }
                        }
                        prev=Some(eye);
                    }
                    let turns=if wind {3}else{1};
                    assert_eq!(s.last.spin,turns*sign as i32);
                    assert_eq!(s.switch,!switch);
                    assert_eq!(s.falls,0);
                    assert!(wrap_pi(prev.unwrap()-s.rider.yaw).abs()<0.67);
                }
            }
        }
    }
}

#[test]
fn both_palms_stay_behind_the_brakes_as_a_switch_540_turns_forward() {
    for second in [false,true] {
        for sign in [-1.,1.] {
            let mut s=Seat::new(0,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();s.switch=true;
            s.line.grip=Grip::Standard;
            let mut forward=0;
            for tick in 0..1367 {
                s.input.turn=if (1153..1339).contains(&tick) {sign}else{0.};
                s.grab=(1177..1343).contains(&tick);
                s.tick(false);
                if s.air==0 {continue}
                let mut p=pose(&s,second);
                check_bindings(&p,false,second);
                if s.line.reach<0.9999 {continue}
                assert!(s.line.switch_entry);
                if s.spin.cos()< -0.95 {forward+=1;}
                ski_grab::wrists(&mut p,Motion{grip:s.line.grip,reach:s.line.reach,
                    switch_entry:s.line.switch_entry,..Default::default()});
                for (i,side) in [-1.,1.].into_iter().enumerate() {
                    let heel=p.ski_b[i].map(p.ski_origin[i],side*0.048,0.021,-0.31);
                    assert!(helmet::grip(&p,i).sub(heel).len()<1e-6,"{second} {sign} {tick} {i}");
                }
            }
            assert!(forward>0 && !s.switch && s.falls==0 && s.last.grab);
            assert_eq!(s.last.spin,3*sign as i32);
        }
    }
}

#[test]
fn dropping_a_tip_one_tick_early_loses_the_points_without_snapping_the_equipment_back() {
    for gear in 0..2 {
        for grip in [Grip::Front,Grip::Back] {
            let mut s=Seat::new(gear,-1.6);
            s.run=PARK;s.ready();s.begin();
            s.line.grip=grip;
            for _ in 0..1250 {
                s.tick(false);
                if s.air>0 {break}
            }
            s.grab=true;
            for _ in 1..grip.ticks() {s.tick(false);}
            assert_eq!(s.held,35);
            s.grab=false;
            let mut angle=s.shifty(false);
            assert!(angle.abs()>0.57);
            for _ in 0..s.line.remaining {
                s.tick(false);
                let next=s.shifty(false);
                assert_eq!(s.held,0);
                assert!((next-angle).abs()<0.037);
                angle=next;
            }
            assert_eq!(angle,0.);
            assert!(s.rider.grounded && s.points==0 && !s.last.grab);
        }
    }
}

#[test]
fn a_delayed_grab_from_switch_unwinds_the_neck_even_without_a_spin() {
    for gear in 0..2 {
        let mut s=Seat::new(gear,-1.6);
        s.run=PARK;s.ready();s.begin();
        s.switch=true;
        for _ in 0..1250 {
            s.tick(false);
            if s.air==20 {break}
        }
        let yaw=|s:&Seat| {
            let eye=pose(s,false).head_b.f;
            atan2(eye.0,eye.2)
        };
        let mut last=yaw(&s);
        for tick in 0..86 {
            s.grab=tick<40;
            s.tick(false);
            let now=yaw(&s);
            assert!(wrap_pi(now-last).abs()<0.115,"gear {gear}, tick {tick}");
            last=now;
        }
        assert!(s.held>=Grip::Standard.ticks() && s.line.reach==0.);
    }
}

#[test]
fn a_switch_boarder_spots_the_next_carve_in_the_direction_of_travel() {
    for second in [false,true] {
        for travel in [-0.73_f64,0.,0.81] {
            let forward=P(travel.sin(),0.,travel.cos());
            let right=P(forward.2,0.,-forward.0);
            for rotation in [0.,PI,-PI] {
                let mut r=Rider::new(Sport::Board,0.,0.,0.);
                r.vx=17.*forward.0;
                r.vz=17.*forward.2;
                r.yaw=travel+rotation;
                let motion=Motion{reverse:reverse(rotation),..Default::default()};
                for edge in [-0.78,0.78] {
                    r.edge=edge;
                    let p=compute_pose(&r,second,[0.,0.],0.,motion);
                    check_bindings(&p,true,second);
                    let glance=p.head_b.f.dot(right);
                    assert!(edge*glance>0.075,"second {second} heading {travel}, rotation {rotation}, edge {edge}, glance {glance}");
                    assert!(p.head_b.f.dot(forward)>0.93);
                    assert!(p.head_b.f.dot(p.torso_b.f)>0.10);
                }
            }
        }
    }
}

#[test]
fn the_deck_takes_the_weight_of_both_arms_at_full_contact() {
    for second in [false,true] {
        for sport in [Sport::Ski,Sport::Board] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.vz=17.;
            for rotation in [0.,PI] {
                r.yaw=rotation;
                let slide=|lag|compute_pose(&r,second,[0.,-0.14],0.,Motion{
                    jib:[1.,0.65,-0.31],reverse:reverse(rotation),
                    balance:Some([0.,0.,lag,0.]),..Default::default()
                });
                let p=slide(0.);
                for lag in [-0.85,0.85] {
                    let q=slide(lag);
                    assert!(q.torso_b.f.sub(p.torso_b.f).len()<1e-7,"stale edge pressure twisted the torso");
                    for i in 0..2 {
                        assert!(p.ankle[i].sub(q.ankle[i]).len()<1e-7);
                        assert!(p.hand[i].sub(q.hand[i]).len()<1e-7);
                    }
                }
            }
        }
    }
}
