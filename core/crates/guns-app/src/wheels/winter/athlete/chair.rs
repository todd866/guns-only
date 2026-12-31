//! Sit in the frame of the moving cushion. The suspended equipment
//! follows the shins. The other foot is free to swing on the way up.
use super::*;
use super::super::lift::Sway;

// On the open chair the pack stands on the thighs, facing out between
// the gloves. Follow the seat, not the independent sway of the shoulders.
pub(super) fn bag(p:&Pose)->(P,Basis) {
    let b=p.pelvis_b;
    let lap=p.knee[0].lerp(p.knee[1],0.5);
    (b.map(lap,0.,0.091,-0.182),b.rot_u(PI).rot_r(0.14))
}

// Carry the same rigid pair on the rear of the shell. The two clips
// land on the top crossbar and the vertical tube behind this seat.
pub(super) fn stow(m:&mut Mesh,p:&Pose,pal:&Palette) {
    let b=p.pelvis_b;
    let side= -p.stance_sign;
    let seat=b.map(p.pelvis_pos,0.,-0.14,0.022);
    let grips=b.map(seat,side*0.336,0.839,-0.424);
    let rack=Basis{r:b.vec(0.8,-side*0.6,0.),u:b.vec(side*0.6,0.8,0.),f:b.f};
    draw_pole_pair(m,pal,rack.r,[-0.051,0.051].map(|x| {
        let grip=rack.map(grips,x,0.,0.);
        (grip,grip.sub(rack.u))
    }));
    for drop in [0.125,0.56] {
        let clip=rack.map(grips,0.,-drop,0.016);
        box_basis(m,rack,clip,0.072,0.018,0.027,pal.goggle_frame);
        box_basis(m,rack,rack.map(clip,0.,0.,-0.029),0.062,0.009,0.003,pal.ski_secondary);
    }
}

// The seat moves before the chest on each set of rollers. One passenger
// looks up at the wheel train as the backrest pushes forward. The other
// checks the lap pack as their weight settles back over the cushion.
// Use the carrier state even if a rider joined in the middle of a swing.
fn head_reaction(second:bool,time:f64,q:Sway)->(f64,f64,f64) {
    let glance=(time*0.55+if second {2.3}else{0.}).sin()*0.35;
    let level=0.11+q.torso*0.08;
    if second {
        let settle=smooth01(q.torso,0.002,0.020);
        (glance-0.21*settle,level+0.14*settle,-0.056*settle)
    }else{
        let push=smooth01(q.seat-q.torso,0.003,0.021);
        (glance+0.18*push,level-0.15*push,0.044*push)
    }
}

pub(super) fn pose(r:&Rider,second:bool,tram:bool,time:f64,q:Sway)->Pose {
    let mut model=*r;
    if tram {
        // The standing boots sit inside the enclosed lower cabin.
        model.y-=0.87;
        model.sport=Sport::Ski;
    }
    let mut p=compute_pose(&model,second,[0.;2],time,Motion::default());
    if tram {return p}
    let seat=P(r.x,r.y,r.z);
    let level=p.horiz_b;
    let b=level.rot_r(q.seat);
    let board=r.sport==Sport::Board;
    let front=usize::from(second);
    p.pelvis_pos=b.map(seat,0.,0.14,-0.022);
    p.pelvis_b=b;
    p.torso_b=level.rot_r(0.09+q.torso);
    p.shoulder_c=p.torso_b.map(p.pelvis_pos,0.,0.47,0.);
    p.neck_pos=p.torso_b.map(p.shoulder_c,0.,0.07,0.01);
    // Look across the valley independently. Stabilise the gaze before
    // the chest catches up. Two chairmates should not move in unison.
    let (yaw,pitch,roll)=head_reaction(second,time,q);
    p.head_b=level.rot_u(yaw).rot_r(pitch).rot_f(roll);
    p.head_pos=p.head_b.map(p.neck_pos,0.,0.12,0.02);
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        let attached=board && i==front;
        let loose=board && !attached;
        p.hip[i]=b.map(p.pelvis_pos,side*0.105,-0.02,0.);
        let lateral:f64=if attached {0.011}else{0.044};
        let forward=(0.44*0.44-lateral*lateral-0.03*0.03).sqrt();
        p.knee[i]=b.map(p.hip[i],side*lateral,-0.03,forward);
        // Bend the loaded knee outward a little. The front highback
        // follows the deck. The tail drops below the empty binding.
        let leg=level.rot_r(if loose {q.boot}else{q.shin});
        let (dx,dz):(f64,f64)=if attached {(0.173,0.146)}else if loose {(0.022,0.034)}else{(0.006,0.022)};
        let drop=(0.43*0.43-dx*dx-dz*dz).sqrt();
        p.ankle[i]=leg.map(p.knee[i],side*dx,-drop,dz);
        if attached {
            let sign=p.stance_sign;
            let deck=leg.rot_u(-sign*1.835).rot_r(-0.92+0.20*(q.shin-q.seat));
            p.board_b=deck;
            p.board_origin=deck.map(p.ankle[i],0.,-0.105,-0.265);
            p.foot_b[i]=deck.rot_u(sign*(0.5*PI-0.26));
        }else if loose {
            p.foot_b[i]=leg.rot_u(side*0.11).rot_r(0.14);
        }else{
            p.foot_b[i]=leg.rot_r(-0.055);
            p.ski_b[i]=p.foot_b[i];
            p.ski_origin[i]=p.ski_b[i].map(p.ankle[i],0.,-0.105,0.02);
        }
        // Rest the glove above the thigh. Keep the palm there while
        // the elbow opens and closes to take up the motion of the torso.
        let shoulder=p.torso_b.map(p.shoulder_c,side*0.2,-0.02,0.);
        let wrist=b.map(p.knee[i],0.,0.134,-0.115);
        let (elbow,hand)=solve_ik(shoulder,wrist,UPPER_ARM,FOREARM,b.vec(side*0.56,-0.75,-0.94));
        p.shoulder[i]=shoulder;
        p.elbow[i]=elbow;
        p.hand[i]=hand;
        p.hand_b[i]=b.rot_r(0.25);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::lift;

    #[test]
    fn attention_passes_from_the_rollers_to_the_lap_then_returns_to_the_valley() {
        let line=lift::rope(2);
        let mut peaks=[(0.,0);2];
        let mut last=[None;2];
        for tick in 1000..=1750 {
            let seconds=f64::from(tick)/120.;
            let q=line.sway(seconds/line.seconds);
            for (i,second) in [false,true].into_iter().enumerate() {
                let (look,pitch,roll)=head_reaction(second,seconds,q);
                let idle=head_reaction(second,seconds,Sway::default());
                let attention=if second {idle.0-look}else{look-idle.0};
                if attention>peaks[i].0 {peaks[i]=(attention,tick);}
                if attention>0.15 {
                    if second {assert!(pitch>0.20 && roll<0.);}
                    else {assert!(pitch<0. && roll>0.);}
                }
                if let Some(prior)=last[i] {
                    let change=P(look,pitch,roll).sub(prior);
                    assert!(change.len()*120.<2.3,"head snapped at tick {tick}");
                }
                last[i]=Some(P(look,pitch,roll));
                if tick==1000 || tick==1750 {assert_eq!(idle,(look,pitch,roll));}
            }
        }
        assert!(peaks[0].0>0.16 && peaks[1].0>0.19);
        assert!((30..65).contains(&(peaks[1].1-peaks[0].1)),"{peaks:?}");
    }

    #[test]
    fn each_helmet_camera_omits_its_own_face_but_keeps_the_other_passenger() {
        use super::super::super::{Resort,LIFT,PARK};
        let mut resort=Resort::new(&crate::land::Plain,3);
        let line=lift::rope(LIFT[PARK]);
        for tick in [336,1215,1260,1310,32362] {
            resort.ticks=tick;
            for s in &mut resort.seats {
                s.ride_lift(tick as f64/120./line.seconds);
                s.first_person=true;
            }
            for (i,look) in [(0,1.32),(1,-1.32)] {
                resort.seats[i].look=look;
                for aspect in [390./844.,8./9.,16./9.] {
                    let camera=resort.seats[i].camera(aspect);
                    let mut m=Mesh::default();
                    resort.moving(&mut m,camera,aspect,i,2);
                    let mut count=[0;2];
                    for &[pos,_,dye] in m.streams()[0] {
                        for (j,n) in count.iter_mut().enumerate() {
                            let [r,g,b]=palette(j==1).goggle_lens;
                            if dye!=[-2.-r,g,b] {continue}
                            let [x,y,z]=pos.map(f64::from);
                            let d=(v3(x,y,z)-camera.eye).length();
                            if d<1.5 {
                                assert!(d>0.69,"glass inside the camera at {tick}");
                                *n+=1;
                            }
                        }
                    }
                    assert_eq!(count[i],0);
                    assert!(count[1-i]>0,"missing neighbour at {tick}");
                }
            }
        }
    }

    #[test]
    fn both_baskets_stay_behind_their_own_pad_and_above_the_ski_tails() {
        let line=lift::rope(2);
        for second in [false,true] {
            let side=if second {1.}else{-1.};
            let pal=palette(second);
            for tick in (0..480).step_by(12) {
                let time=f64::from(tick)/120.;
                let t=time/line.seconds;
                let (seat,up,forward)=line.carrier(t,1.);
                let origin=seat+line.side*(side*0.48);
                let mut r=Rider::new(Sport::Ski,origin.x,origin.y,origin.z);
                r.yaw=line.up.heading();
                let mut mesh=Mesh::default();
                stow(&mut mesh,&pose(&r,second,false,time,line.sway(t)),&pal);
                let mut rims=[0_f64;2];
                for [point,_,colour] in mesh.streams()[0] {
                    let [x,y,z]=point.map(f64::from);
                    let d=v3(x,y,z)-seat;
                    let (x,y,z)=(side*d.dot(line.side),d.dot(up),-d.dot(forward));
                    // Clear the centre hanger, outboard hinges and seat shell.
                    assert!((0.10..0.93).contains(&x) && (-0.07..0.94).contains(&y) && (0.38..0.48).contains(&z));
                    if y<0.1 && *colour==pal.ski_secondary {
                        let across=0.8*(x-0.816)-0.6*(y-0.839);
                        let i=usize::from(across>0.);
                        let radius=((across.abs()-0.051).powi(2)+(z-0.424).powi(2)).sqrt();
                        rims[i]=rims[i].max(radius);
                    }
                }
                assert!(rims.into_iter().all(|r|(0.043..0.045).contains(&r)),"{rims:?}");
            }
        }
    }

    #[test]
    fn the_restraint_sweeps_clear_of_both_passengers_and_their_gear() {
        use super::super::super::village::lap_geometry;

        const EMPTY:[(f64,f64);3]=[(f64::INFINITY,f64::NEG_INFINITY);3];
        let include=|bounds:&mut [(f64,f64);3],point:V3,r:f64| {
            for ((lo,hi),v) in bounds.iter_mut().zip([point.x,point.y,point.z]) {
                *lo=lo.min(v-r);
                *hi=hi.max(v+r);
            }
        };
        // Bound each tube over short arcs. Allow 5 mm beyond the padding
        // for the motion between samples and the world-space vertex upload.
        let mut sweep=[[EMPTY;3];4];
        for (arc,tubes) in sweep.iter_mut().enumerate() {
            for step in 0..=120 {
                let open=(arc*120+step) as f64/480.;
                for (bounds,(a,b,r)) in tubes.iter_mut().zip(lap_geometry(open)) {
                    include(bounds,a,r+0.005);
                    include(bounds,b,r+0.005);
                }
            }
        }

        let line=lift::rope(2);
        // Find the largest seat and limb excursions at the first tower
        // on the rider clock, then apply the entire sweep to each pose.
        let mut peaks=[(0.,0.);4];
        for tick in 720..=2160 {
            let t=f64::from(tick)/120./line.seconds;
            let q=line.sway(t);
            for (peak,angle) in peaks.iter_mut().zip([q.seat,q.torso-q.seat,q.shin-q.seat,q.boot-q.seat]) {
                if angle.abs()>peak.0 {*peak=(angle.abs(),t);}
            }
        }
        assert!(peaks.iter().all(|p|p.0>0.));
        let stations=[0.,14./line.length,1.-17./line.length,1.-1./(120.*line.seconds)];
        for t in stations.into_iter().chain(peaks.map(|(_,t)|t)) {
            let (seat,up,forward)=line.carrier(t,1.);
            for second in [false,true] {
                let origin=seat+line.side*if second {0.48}else{-0.48};
                for sport in [Sport::Ski,Sport::Board,Sport::Wing] {
                    let mut r=Rider::new(sport,origin.x,origin.y,origin.z);
                    r.yaw=line.up.heading();
                    let mut mesh=Mesh::default();
                    passenger(&mut mesh,&r,second,false,t*line.seconds,line.sway(t));
                    // Use whole triangles, including the lap pack, gloves,
                    // helmet, binding highbacks, deck and stowed ski poles.
                    assert!(!mesh.streams()[0].is_empty());
                    for tri in mesh.streams().into_iter().flat_map(|stream| {
                        let (faces,tail)=stream.as_chunks::<3>();
                        assert!(tail.is_empty());
                        faces
                    }) {
                        let mut rider=EMPTY;
                        for [point,_,_] in tri {
                            let [x,y,z]=point.map(f64::from);
                            let d=v3(x,y,z)-seat;
                            include(&mut rider,v3(d.dot(line.side),d.dot(up),-d.dot(forward)),0.);
                        }
                        for (i,tube) in sweep.iter().flatten().enumerate() {
                            assert!(tube.iter().zip(rider).any(|(&(a,b),(lo,hi))|hi<a || lo>b),
                                "{sport:?} second={second} t={t} arc={} tube={} {rider:?} {tube:?}",i/3,i%3);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn open_chair_pack_stays_between_the_gloves_and_out_of_the_backrest() {
        let line=lift::rope(2);
        for gear in [Sport::Ski,Sport::Board] {
            for second in [false,true] {
                let mut r=Rider::new(gear,-24.,80.,100.);
                r.yaw=2.41;
                for i in (900..2100).step_by(12) {
                    let t=f64::from(i)/120.;
                    let p=pose(&r,second,false,t,line.sway(t/line.seconds));
                    let (root,b)=bag(&p);
                    let d=root.sub(p.knee[0].lerp(p.knee[1],0.5));
                    assert!((d.dot(p.pelvis_b.u)-0.091).abs()<1e-8);
                    for hand in p.hand {
                        let h=hand.sub(root);
                        assert!((0.11..0.16).contains(&h.dot(b.r).abs()));
                        assert!((0.02..0.05).contains(&h.dot(b.u)));
                        assert!((-0.08..-0.06).contains(&h.dot(b.f)));
                    }
                    let mut m=Mesh::default();
                    satchel::draw(&mut m,&palette(second),root,b,[[-0.1,0.05],[0.1,0.05]]);
                    for [point,_,_] in m.streams()[0] {
                        let [x,y,z]=point.map(f64::from);
                        let q=P(x,y,z).sub(p.pelvis_pos);
                        assert!(q.dot(p.pelvis_b.f)>0.17 && q.dot(p.pelvis_b.r).abs()<0.18);
                        assert!(q.dot(p.pelvis_b.u)>0.03 && q.dot(p.pelvis_b.u)<0.50);
                    }
                }
            }
        }
    }

    #[test]
    fn arms_rest_on_the_lap_and_the_bound_boot_stays_in_its_socket() {
        let line=lift::rope(2);
        for gear in [Sport::Ski,Sport::Board,Sport::Wing] {
            for second in [false,true] {
                let mut r=Rider::new(gear,-24.,80.,100.);
                r.yaw=2.41;
                for tick in 0..600 {
                    let q=line.sway(tick as f64/120./line.seconds);
                    let p=pose(&r,second,false,4.,q);
                    let b=p.pelvis_b;
                    let seat=P(r.x,r.y,r.z);
                    assert!(b.map(p.pelvis_pos,0.,-0.14,0.).sub(seat).dot(b.u).abs()<1e-7);
                    for i in 0..2 {
                        let lengths=[p.hip[i].sub(p.knee[i]),p.knee[i].sub(p.ankle[i]),
                            p.shoulder[i].sub(p.elbow[i]),p.elbow[i].sub(p.hand[i])];
                        for (v,len) in lengths.into_iter().zip([0.44,0.43,0.29,0.26]) {
                            assert!((v.len()-len).abs()<1e-7);
                        }
                        assert!(p.hand[i].sub(b.map(p.knee[i],0.,0.134,-0.115)).len()<1e-7);
                        if gear==Sport::Board {
                            let front=i==usize::from(second);
                            let boot=p.board_b.map(p.board_origin,0.,0.105,if front {0.265}else{-0.265});
                            let gap=p.ankle[i].sub(boot).len();
                            if front {
                                let toe=p.board_b.rot_u(p.stance_sign*(PI/2.-0.26)).f;
                                assert!(toe.dot(p.foot_b[i].f)>0.99999 && gap<1e-7);
                            }else{
                                assert!(gap>0.28,"rear boot still in the catch {gap}");
                            }
                        }else{
                            let boot=p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02);
                            assert!(p.ankle[i].sub(boot).len()<1e-7);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn two_hanging_boards_clear_the_bar_the_cushion_and_each_other() {
        let line=lift::rope(2);
        for second in [false,true] {
            let side=if second {1.}else{-1.};
            let r=Rider::new(Sport::Board,side*0.48,0.,0.);
            for tick in 0..600 {
                let q=line.sway(tick as f64/120./line.seconds);
                let p=pose(&r,second,false,0.,q);
                let b=p.pelvis_b;
                let check=|point:P| {
                    let (x,y,z)=(point.dot(b.r)*side,point.dot(b.u),point.dot(b.f));
                    assert!(x>0.038,"both boards at centre {x} {y} {z}");
                    assert!(y< -0.19 || z>0.266,"chair through nose {x} {y} {z}");
                    assert!(z>0.32 || y> -0.53 || y< -0.63,"foot bar {x} {y} {z}");
                };
                for (z,w,y,h) in edge::BOARD {
                    for side in [-w,w] {
                        for top in [y,y+h] {check(p.board_b.map(p.board_origin,side,top,z));}
                    }
                }
                for (z,angle) in [(0.265,-0.26),(-0.265,0.15)] {
                    let socket=p.board_b.map(p.board_origin,0.,0.022,z);
                    let boot=p.board_b.rot_u(p.stance_sign*(PI/2.+angle));
                    for x in [-0.068,0.068] {
                        check(boot.map(socket,x,0.,0.132));
                        check(boot.rot_r(0.18).map(socket,x,0.255,-0.116));
                    }
                }
            }
        }
    }

    #[test]
    fn keep_the_tails_above_the_lift_readout_in_both_views() {
        use super::super::super::{Seat,PARK,LIFT};
        let line=lift::rope(LIFT[PARK]);
        let mut s=Seat::new(1,-1.6);
        s.run=PARK;
        for tick in (1080..1650).step_by(6) {
            s.ride_lift(f64::from(tick)/120./line.seconds);
            for second in [false,true] {
                let mut r=s.rider;
                let shift=line.side*if second {0.48}else{-0.48};
                r.x+=shift.x;r.z+=shift.z;
                let p=pose(&r,second,false,0.,line.sway(s.lift));
                for look in [-2.85,0.,1.32] {
                    s.look=look;
                    for aspect in [390./844.,8./9.,16./9.] {
                        let camera=s.camera(aspect);
                        for point in [p.head_pos,p.board_b.map(p.board_origin,0.,0.056,-0.78),
                                p.board_b.map(p.board_origin,0.,0.068,0.82)] {
                            let (x,y)=camera.project(aspect,point.v()).unwrap();
                            assert!(x.abs()<0.94 && y> -0.55 && y<0.74,"{second} {look} {aspect} {x} {y}");
                        }
                    }
                }
            }
        }
    }
}
