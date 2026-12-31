//! From the outside shoulder, let the whole running base clear the ticket
//! and activity rows. As the rider pushes out, ease onto the chase line.
use super::*;
use guns_core::{Quat,math::{atan,atan2,lerp,smoothstep,tan}};
use guns_render::Camera;

const SHOT_TICKS:u32=276;

pub(super) fn frame(s:&Seat,chase:Camera,aspect:f64,orbit:f64,aim:f64)->Camera {
    if s.gear>=2 || !matches!(s.phase,Phase::Ready|Phase::Riding) ||
        s.ticks>=SHOT_TICKS || s.falls!=0 {return chase}
    let r=&s.rider;
    let distance=(r.z-RUNS[s.run].2).abs();
    if distance>=18. {return chase}
    let age=f64::from(s.ticks);
    let start=(1.-smoothstep(age,20.,f64::from(SHOT_TICKS)))*(1.-smoothstep(distance,6.,18.));
    let push=smoothstep(age,0.,62.);
    let board=s.gear==1;
    let stance=if s.offset>0. {-1.}else{1.};
    let wide=smoothstep(aspect,0.45,0.95);
    let swing=if board {
        let across=0.68+0.22*wide;
        if s.boxes.active {across}else{-across}
    }else{0.54+0.13*wide};
    let p=v3(r.x,r.y,r.z);
    let offset=chase.eye-p;
    let opening=s.camera_yaw+stance*swing;
    let forward=V3::from_heading(lerp(orbit,opening,start),0.);
    let heading=lerp(aim,opening,start);
    let back=lerp(v3(offset.x,0.,offset.z).length(),4.38-0.85*push*wide,start);
    let mut eye=p-forward*back;
    eye.y+=lerp(offset.y,1.56-0.17*push,start);
    eye.y=eye.y.max(height(eye.x,eye.z)+1.12);

    // Find the limiting pitch of both tips and both tails. On a traverse
    // the downhill end may be lower in the picture even if it is farther.
    let axis=V3::from_heading(r.yaw,0.);
    let g=surface(r.x,r.z,false);
    let nose=v3(axis.x,axis.x*g.dx+axis.z*g.dz,axis.z).unit();
    let edge=v3(-g.dx,1.,-g.dz).cross(nose).unit();
    let mut low=0_f64;
    for tip in [-1.,1.] {
        let end=p-eye+nose*(tip*if board {0.84}else{1.11});
        for side in [-0.21,0.21] {
            let q=end+edge*side;
            low=low.min(atan2(q.y-0.035,q.dot(forward)));
        }
    }
    let high=atan2(p.y+1.76-eye.y,back-0.17);
    let half=0.5*(high-low);
    let tangent=tan(half);
    // At rest the clear interval is -0.314 .. +0.482 in pane space.
    // Leave room on a narrow pane for both poles and a moving glove.
    let scale=(tangent/(0.352+0.088*push)).max(1.23/(aspect*back*0.89));
    let pitch=(high+low)*0.5-0.084*scale/(1.+tangent*tangent);
    let (_,normal,bank)=chase.att.heading_pitch_bank();
    let att=Quat::from_heading_pitch_bank(heading,lerp(normal,pitch,start),bank*(1.-start));
    Camera{eye,att,fov_y:lerp(chase.fov_y,2.*atan(scale),start),near:chase.near}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charter_rotors_clear_the_ticket_and_lift_off_without_a_cut() {
        for gear in [PILOT,HELI] {
            for run in 0..RUNS.len() {
                for offset in [-1.6,1.6] {
                    let mut s=Seat::new(gear,offset);
                    s.run=run;s.ready();
                    let deck=s.motor.apron;
                    assert_eq!(s.rider.y,deck.y);
                    for i in 0..64 {
                        let p=deck+V3::from_heading(f64::from(i)*guns_core::math::TAU/64.,0.)*7.5;
                        assert!(deck.y>height(p.x,p.z));
                    }
                    let mut mesh=Mesh::default();
                    for t in [0.,0.043,0.19] {village::vehicle(&mut mesh,&s,t,false);}
                    assert!(!mesh.streams()[0].is_empty());
                    for aspect in [0.4,390./844.,0.58,0.64,8./9.,1.,16./9.,844./390.] {
                        let cam=s.camera(aspect);
                        for [point,_,_] in mesh.streams()[0] {
                            let [x,y,z]=point.map(f64::from);
                            let (u,v)=cam.project(aspect,v3(x,y,z)).unwrap();
                            assert!(u.abs()<0.95 && (-0.314..0.482).contains(&v),
                                "{gear} {run} {offset} {aspect} at {u} {v}");
                        }
                    }
                    let aspect=390./844.;
                    let ready=s.camera(aspect);
                    s.begin();
                    assert_eq!(s.camera(aspect),ready);
                    let relative=|s:&Seat|s.camera(aspect).eye-v3(s.rider.x,s.rider.y,s.rider.z);
                    let mut prev=relative(&s);
                    for _ in 0..600 {
                        s.tick(false);
                        if s.ticks==1 {assert!((s.rider.y-deck.y).abs()<0.002);}
                        let next=relative(&s);
                        assert!((next-prev).length()<0.31,"{gear} {run} {:?} {:?}",prev,next);
                        prev=next;
                    }
                }
            }
        }
    }

    #[test]
    fn the_tail_and_rotor_tips_stay_in_view_through_the_whole_orbit() {
        use guns_core::math::{PI,TAU,cos,sin};
        // Cover the whole disk while turning, then the three blade tips
        // after the rotor has stopped with one blade over the tail.
        let blade=|a:f64|v3(-5.36*cos(a),3.50,-5.36*sin(a)-0.08);
        let disk:Vec<_>=(0..24).map(|i|blade(f64::from(i)*TAU/24.)).collect();
        let parked=[0.,1.,2.].map(|i|blade(i*TAU/3.-PI*0.5));
        let tail=[v3(0.,3.02,7.22),v3(0.28,2.02,7.5),v3(0.,1.12,-3.6)];
        for run in 0..RUNS.len() {
            let mut s=Seat::new(PILOT,0.);
            s.run=run;s.ready();
            s.phase=Phase::Finish;
            s.motor.flight=1.;
            s.ticks=4440;
            for shift in [-4.5,0.,4.5] {
                let p=s.motor.landing.deck+V3::RIGHT*shift;
                s.rider.x=p.x;s.rider.y=p.y;s.rider.z=p.z;
                s.rider.yaw=PI;
                for aspect in [390./844.,8./9.,1.2,1.39,16./9.,844./390.] {
                    for tick in 0..=510 {
                        s.motor.landing.parked=tick;
                        let cam=s.camera(aspect);
                        let rotor=if s.motor.landing.on_pad()<1.4 {&disk[..]}else{&parked[..]};
                        for &point in tail.iter().chain(rotor) {
                            let (x,y)=cam.project(aspect,p+point).unwrap();
                            assert!(x.abs()<0.96 && y.abs()<0.80,
                                "run {run} shift {shift} aspect {aspect} tick {tick} {point:?} at {x} {y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn charter_views_share_one_aircraft_at_the_pad() {
        let mut world=Resort::new(&crate::land::Plain,3);
        world.select_charter();
        assert_eq!(world.ride_buttons(),crate::Buttons::None);
        let aspect=8./9.;
        let count=|i:usize,seats:usize|{
            let mut m=Mesh::default();
            world.moving(&mut m,world.seats[i].camera(aspect),aspect,i,seats);
            m.streams()[0].len()
        };
        assert_eq!(count(0,1),count(0,2));
        assert!(count(1,2)>0);
        for (gear,buttons) in [(PILOT,crate::Buttons::Height),(HELI,crate::Buttons::None),(1,crate::Buttons::Speed)] {
            world.seats[0]=Seat::new(gear,0.);
            world.seats[0].begin();
            assert_eq!(world.ride_buttons(),buttons);
        }
    }

    #[test]
    fn skip_and_landing_pay_once_and_the_deck_is_local_to_the_pilot() {
        for run in 0..RUNS.len() {
            for gear in [HELI,PILOT] {
                let mut s=Seat::new(gear,1.6);
                s.run=run;
                s.ready();
                s.begin();
                if gear==HELI {s.motor_action();}
                for _ in 0..12000 {
                    if gear==PILOT && s.motor.flight>=motor::FINAL {
                        s.input.lean=if s.motor.landing.manual {0.}else{1.};
                    }
                    s.tick(false);
                    if s.phase==Phase::Finish {break}
                }
                assert_eq!(s.phase,Phase::Finish);
                assert!(!s.job.failed);
                assert!(V3::from_heading(s.rider.yaw,0.).z< -0.999);
                let paid=s.job.wallet;
                s.settle();
                assert_eq!(s.job.wallet,paid);
                assert_eq!(paid.passes,1);
                let mut skier=Seat::new(0,-1.6);
                skier.run=run;
                skier.ready();
                assert!(s.shared_charter(&skier) && skier.shared_charter(&s));
                skier.rider.z+=20.;
                assert!(!s.shared_charter(&skier));
            }
        }
    }

    #[test]
    fn entire_rider_clears_both_rows_before_pushing_off() {
        for gear in [0,1] {
            for run in 0..RUNS.len() {
                for offset in [-1.6,0.,1.6] {
                    let mut s=Seat::new(gear,offset);
                    s.run=run;s.ready();
                    let r=&s.rider;
                    let mut mesh=Mesh::default();
                    let g=surface(r.x,r.z,false);
                    athlete::athlete(&mut mesh,r,offset>0.,[g.dx,g.dz],0.,Default::default(),None);
                    for aspect in [390./844.,8./9.,16./9.] {
                        let cam=s.camera(aspect);
                        let mut lo=1_f64;
                        let mut hi= -1_f64;
                        for [point,_,_] in mesh.streams()[0] {
                            let [x,y,z]=point.map(f64::from);
                            let (u,v)=cam.project(aspect,v3(x,y,z)).unwrap();
                            assert!(u.abs()<0.99,"{gear} {run} {offset} {aspect} side {u}");
                            lo=lo.min(v);hi=hi.max(v);
                        }
                        assert!(lo> -0.314 && hi<0.482 && hi-lo>0.46,
                            "gear {gear} run {run} lane {offset} aspect {aspect} from {lo} to {hi}");
                    }
                }
            }
        }
    }

    #[test]
    fn starting_the_clock_does_not_cut_the_shot_or_delay_steering() {
        for gear in [0,1] {
            for offset in [-1.6,1.6] {
                for aspect in [0.46,0.89,1.78] {
                    let mut s=Seat::new(gear,offset);
                    s.run=PARK;s.ready();
                    let mut prev=s.camera(aspect);
                    s.begin();
                    assert_eq!(s.camera(aspect),prev);
                    let mut point=v3(s.rider.x,s.rider.y,s.rider.z);
                    for i in 1..=SHOT_TICKS+2 {
                        s.input.lean=1.;
                        s.input.turn=if (55..125).contains(&i) {0.72}else{0.};
                        s.tick(false);
                        let cam=s.camera(aspect);
                        let r=&s.rider;
                        let q=v3(r.x,r.y,r.z);
                        assert!((cam.eye-q-(prev.eye-point)).length()<0.16,"{gear} tick {i}");
                        assert!(cam.att.dot(prev.att).abs()>0.9995 && (prev.fov_y-cam.fov_y).abs()<0.02);
                        assert!(cam.eye.y-height(cam.eye.x,cam.eye.z)>1.10);
                        for h in [0.,1.68] {
                            let (x,y)=cam.project(aspect,q+V3::UP*h).unwrap();
                            assert!(x.abs()<0.89 && y> -0.43 && y<0.76,"{gear} {i} {x} {y}");
                        }
                        if i==121 {assert!(r.edge>0.10);}
                        if i>=SHOT_TICKS {assert_eq!(cam,frame(&s,cam,aspect,0.,0.));}
                        point=q;
                        prev=cam;
                    }
                }
            }
        }
    }
}
