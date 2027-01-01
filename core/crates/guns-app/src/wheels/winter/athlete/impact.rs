//! Rebuild the contact pose from the judged trick. No per-camera integration.
use super::*;
use guns_core::Quat;

#[derive(Clone,Copy,Default)]
pub(in super::super) struct Catch {
    pub yaw:f64,
    pub rate:f64,
    pub pitch:f64,
    pub ticks:u32,
    // The low shoulder, signed in travel space.
    pub side:f64,
}

impl Catch {
    // Once the shoulders have gone over, momentum carries the boots
    // through the rest of the arc instead of rewinding the somersault.
    pub fn residual(direction:i32,angle:f64)->f64 {
        let arc=if angle>=0.85*PI {angle-2.*PI}else{angle};
        f64::from(direction.signum())*arc
    }
    pub fn turn(self)->f64 {
        let t=f64::from(self.ticks);
        (self.yaw+self.rate*t/120.*(1.-smooth01(t,0.,26.)))*(1.-smooth01(t,3.,58.))
    }
    pub fn roll(self)->f64 {
        // Maintain angular speed through first contact. Spread the roll
        // over the full slide, with a braking ramp before the rise.
        let t=(f64::from(self.ticks)/62.).min(1.);
        self.pitch*(1.-t*(1.+t*(1.-t)))
    }
}

// Choose the short arc even when the shoulders are facing uphill.
fn arc(a:Basis,b:Basis,t:f64)->Basis {
    let q=|v:Basis|Quat::from_axes(v.r.v(),v.u.v(),v.f.v());
    let (a,b)=(q(a),q(b));
    let rot=a.scale(1.-t).plus(b.scale(if a.dot(b)<0. {-t}else{t})).normalized();
    Basis{r:point(rot.right()),u:point(rot.up()),f:point(rot.forward())}
}
fn point(v:V3)->P {P(v.x,v.y,v.z)}

mod getup;
pub(super) use getup::brace;

fn place_rig(p:&mut Pose,place:impl Fn(&mut P)) {
    for v in [&mut p.pelvis_pos,&mut p.shoulder_c,&mut p.neck_pos,&mut p.head_pos,&mut p.board_origin] {place(v)}
    for pair in [&mut p.hip,&mut p.knee,&mut p.ankle,&mut p.shoulder,&mut p.elbow,&mut p.hand,&mut p.pole_tip,&mut p.ski_origin] {
        for v in pair {place(v)}
    }
}

// Follow the actual snow under the loaded rail. The ramp curves up
// between the boots, then falls sharply away under the nose. A plane
// through the tips would tip the rider downhill before leaving the jump.
pub(super) fn ramp(p:&mut Pose,r:&Rider,lip:f64)->f64 {
    let mut patch=super::super::hill::Patch::default();
    let mut lift=f64::NEG_INFINITY;
    let mut check=|v:P| {
        let (snow,ny)=patch.sample(v.0,v.2);
        lift=lift.max(snow+0.004/ny-v.1);
    };
    let mut fit=|b:Basis,o:P,profile:&[(f64,f64,f64,f64)]| {
        for side in [-1.,1.] {
            let mut last=None::<P>;
            for &(z,w,y,_) in profile {
                let v=b.map(o,side*w,y,z);
                check(v);
                // A long steel segment can straddle the crest even if
                // both stations clear it, in either direction of travel.
                if let Some(a)=last {
                    if (a.2-lip)*(v.2-lip)<0. {check(a.lerp(v,(lip-a.2)/(v.2-a.2)));}
                    // Across the bevel a rail also crosses the seams
                    // between the narrow triangles beside the ramp.
                    if (r.x+205.).abs()>super::super::hill::FACE-1. {
                        for t in [0.25,0.5,0.75] {check(a.lerp(v,t));}
                    }
                }
                last=Some(v);
            }
        }
    };
    if r.sport==Sport::Board {
        fit(p.board_b,p.board_origin,&edge::BOARD);
    }else{
        for i in 0..2 {fit(p.ski_b[i],p.ski_origin[i],&edge::SKI);}
    }
    // The triangle under a bevel can sit below the physics surface.
    // Keep that difference at takeoff and touchdown, easing it away
    // with clearance. The loaded tail can still lift the whole rig.
    if !r.grounded {
        let ground=super::super::hill::height(r.x,r.z);
        let gap=r.y-ground;
        let correction=(patch.sample(r.x,r.z).0-ground)*(1.-smooth01(gap,0.,0.6));
        lift=lift.max(correction)*(1.-smooth01(gap,0.65,0.9));
    }
    let dy=lift.clamp(-0.06,0.06);
    place_rig(p,|v|v.1+=dy);
    dy
}

// Pitch around the rider's travel axis. Support the whole rig on its lowest
// point, including the tips when the boots are still above the landing.
pub(super) fn support(p:&mut Pose,r:&Rider,axis:V3,pitch:f64) {
    let sliding=r.fallen && r.grounded && r.sport!=Sport::Wing;
    if sliding && pitch==0. {return}
    let turn=Quat::from_axis_angle(axis,pitch);
    let pivot=P(r.x,r.y+0.85,r.z);
    let rotate=|v:P|point(turn.rotate(v.v()));
    let frame=|b:&mut Basis|*b=Basis{r:rotate(b.r),u:rotate(b.u),f:rotate(b.f)};
    // The runout can use a fitted plane over the full equipment span.
    // Keep its offset and normal through the last degree of the roll.
    let (floor,n)=if sliding {(P(r.x,r.y,r.z),p.slope_b.u)}else{
        let grade=super::super::surface(r.x,r.z,false);
        (P(r.x,super::super::height(r.x,r.z),r.z),P(-grade.dx,1.,-grade.dz).norm())
    };
    let mut lift=f64::NEG_INFINITY;
    let mut check=|v:P,radius:f64|{
        let here=pivot.add(rotate(v.sub(pivot)));
        lift=lift.max(radius-here.sub(floor).dot(n));
    };
    check(p.head_pos,0.145);
    check(p.pelvis_pos,0.13);
    for i in 0..2 {
        check(p.shoulder[i],0.105);
        check(p.elbow[i],0.06);
        check(p.hand[i],0.05);
        check(p.knee[i],0.08);
        // A bank can put the low edge well below the centre line.
        // Include the curved ends and preserve edge::sole's clearance as
        // the last degree of pitch comes off the rig.
        let (base,b,profile)=if r.sport==Sport::Board {
            if i!=0 {continue}
            (p.board_origin,p.board_b,&edge::BOARD[..])
        }else{(p.ski_origin[i],p.ski_b[i],&edge::SKI[..])};
        for &(z,w,y,_) in profile {
            for x in [-w,w] {check(b.map(base,x,y,z),0.004);}
        }
    }
    // Blend out any gap as the path reaches the plane. A helmet or a
    // shoulder can touch before the base, even when both feet are up.
    if lift<0. {
        let height=(r.y-floor.1)*n.1;
        lift=(lift+height).min(0.)*(1.-smooth01(height,0.,0.85));
    }
    let root=pivot.add(n.mul(lift));
    let place=|v:&mut P|*v=root.add(rotate(v.sub(pivot)));
    place_rig(p,place);
    for b in [&mut p.pelvis_b,&mut p.torso_b,&mut p.head_b,&mut p.board_b] {frame(b)}
    for pair in [&mut p.foot_b,&mut p.hand_b,&mut p.ski_b] {for b in pair {frame(b)}}
    // Baskets trail on the snow. Never lever the body up around a pole.
    if r.sport==Sport::Ski && (!r.fallen || sliding) {
        for i in 0..2 {
            p.pole_tip[i]=poles::trail(p.hand[i],p.pole_tip[i],floor,n);
        }
    }
}

#[test]
fn bindings_and_contact_survive_the_catch_in_both_stances() {
    use super::super::{Seat,PARK,surface,Phase};
    for gear in 0..2 {
        for second in [false,true] {
            for (flip,turn) in [(0,1.),(0,-1.),(1,0.),(-1,0.)] {
                let mut s=Seat::new(gear,if second {1.6}else{-1.6});
                s.run=PARK;s.ready();s.begin();
                while s.air==0 || s.line.remaining>66 {
                    s.input.turn=if s.air>0 && s.air<31 {turn}else{0.};
                    s.tick(false);
                    assert!(s.ticks<2000);
                }
                s.flip=flip;
                let mut last:Option<[P;7]>=None;
                let mut step=[0_f64;7];
                for _ in 0..211 {
                    let mut r=s.rider;
                    let base=P(r.x,r.y,r.z);
                    let plane=surface(r.x,r.z,false);
                    let axis=V3::UP.cross(V3::from_heading(r.yaw,0.));
                    let mut grade=[plane.dx,plane.dz];
                    let posture=s.line.posture(&r,s.air,true,&mut grade);
                    let down=matches!(s.phase,Phase::Down(_));
                    let hit=if let Phase::Down(n)=s.phase {Catch{ticks:144-n,..s.line.catch}}
                        else {Catch{yaw:s.spin,pitch:s.flip_angle(),..Default::default()}};
                    if down {assert!(s.on_runout());}
                    r.yaw+=hit.turn();
                    let m=Motion{balance:Some(s.balance.pose),speed:Some(s.balance.speed),reverse:reverse(hit.turn()),
                        posture:Some(posture),catch:down.then_some(hit),rise:f64::from(hit.ticks.saturating_sub(62))/82.,..Default::default()};
                    let mut p=compute_pose(&r,second,grade,0.,m);
                    support(&mut p,&r,axis,hit.roll());
                    for i in 0..2 {
                        let boot=if gear==0 {p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02)}
                            else{p.board_b.map(p.board_origin,0.,0.105,if i==usize::from(second) {0.265}else{-0.265})};
                        assert!(boot.sub(p.ankle[i]).len()<1e-7);
                        for (a,b,len) in [(p.hip[i],p.knee[i],0.44),(p.knee[i],p.ankle[i],0.43),
                            (p.shoulder[i],p.elbow[i],0.29),(p.elbow[i],p.hand[i],0.26)] {
                            assert!((a.sub(b).len()-len).abs()<1e-7);
                        }
                    }
                    if down {
                        let n=P(-plane.dx,1.,-plane.dz).norm();
                        assert!(p.head_pos.sub(base).dot(n)>=0.145-1e-6);
                        assert!(p.pelvis_pos.sub(base).dot(n)>=0.13-1e-6);
                    }
                    let joints=[p.head_pos,p.pelvis_pos,p.knee[0],p.knee[1],p.hand[0],p.hand[1],p.ankle[0]].map(|q|q.sub(base));
                    if let Some(before)=last && down {
                        for i in 0..7 {step[i]=step[i].max(joints[i].sub(before[i]).len());}
                    }
                    last=Some(joints);
                    s.tick(false);
                }
                println!("catch {gear} {second} {flip} {turn} {step:.3?}");
                assert_eq!((s.falls,s.points,s.phase),(1,0,Phase::Riding));
                assert!(step.into_iter().all(|v|v<0.15));
            }
        }
    }
}

#[cfg(test)]
mod stomp;
