//! Articulate the near arms about the stabilised eye. Keep world anchors
//! for the grips and solve both bones after the camera has moved.
use super::*;
use guns_render::Camera;

pub(super) const PALM:f64=0.05;
fn offset(p:&Pose,i:usize)->f64 {
    // A pole grip is measured at the shaft. The Indy is solved at the
    // wrist itself, with both cameras using the same finger lengths.
    PALM*(1.-p.indy.hand(p,i))
}

pub(super) fn grip(p:&Pose,i:usize)->P {
    p.hand[i].add(p.hand_b[i].f.mul(offset(p,i)))
}

// Intersect the ball reachable from a fixed hand or boot with the plane
// just below the glass. The shoulder or hip can slide along that plane
// while the hand keeps its grip and the boot stays in its binding.
fn covered(start:P,anchor:P,eye:P,rim:P,reach:f64,clearance:f64)->P {
    let delta=start.sub(anchor);
    let nearest=anchor.add(delta.norm().mul(delta.len().min(reach)));
    let over=nearest.sub(eye).dot(rim)+clearance;
    if over<=0. {return nearest}
    let base=nearest.sub(rim.mul(over));
    let gap=anchor.sub(base).dot(rim);
    let centre=anchor.sub(rim.mul(gap));
    let radius=(reach*reach-gap*gap).max(0.).sqrt();
    let along=base.sub(centre);
    centre.add(along.norm().mul(along.len().min(radius)))
}

// Frame the point on the equipment, not the moving glove. The arc of a
// reach is then independent of the lens. The ray through the lower part of
// the glass fixes where the eye must be on its horizontal plane. Moving on
// this plane keeps the horizon and camera height steady through a spin.
pub(in super::super) fn frame_grab(cam:&mut Camera,aspect:f64,r:&Rider,second:bool,motion:Motion) {
    let weight=motion.indy_fold.unwrap_or_else(||smooth01(motion.reach,0.,1.));
    let full=Motion{posture:Some((1.,0.)),reach:1.,indy_fold:None,..motion};
    let pose=compute_pose(r,second,[0.;2],0.,full);
    let (point,side)=match (r.sport,motion.grip) {
        (Sport::Ski,Grip::Standard)=>(pose.hand[0].lerp(pose.hand[1],0.5).v(),0.),
        (sport,kind)=>{
            let nose=matches!(kind,Grip::Front);
            let right=if sport==Sport::Board {second==nose}else{!nose};
            (pose.hand[usize::from(right)].v(),if right {1.}else{-1.})
        }
    };
    let tan=(cam.fov_y*0.5).tan();
    let lateral=(point-v3(r.x,r.y,r.z)).dot(cam.att.right());
    let wide=if matches!(motion.grip,Grip::Standard) {0.30}else if r.sport==Sport::Ski {0.125}else{0.20};
    let x=if side==0. {0.}else{(wide*side+0.22*lateral)*aspect.min(1.6)};
    // The outstretched ski is further from the hips than the board.
    // Keep its tip lower in the glass so the eye stays over the skier.
    let y=if side==0. {if motion.switch_entry {-0.52}else{-0.535}}else if matches!(motion.grip,Grip::Standard) {-0.62}
        else if r.sport==Sport::Ski {-0.605}else{-0.48};
    let ray=cam.att.rotate(v3(tan*x,tan*y,1.));
    let target=point-ray*((point.y-cam.eye.y)/ray.y);
    cam.eye=cam.eye.lerp(target,weight);
}

// The world lens stays on the landing. In the near view the rider also
// looks over the reaching shoulder. Keep the palm fixed, turning the
// whole lower rig together so the boots stay in their bindings.
fn over_shoulder(p:&mut Pose,pivot:P,rim:P,grab:f64) {
    let root=p.ankle[0].lerp(p.ankle[1],0.5);
    let ray=root.sub(pivot);
    let low=rim.mul(-1.);
    let axis=ray.cross(low);
    let angle=guns_core::math::atan2(axis.len(),ray.dot(low));
    if angle<0.4 {return}
    pivot_rig(p,pivot,axis.norm(),(angle-0.4)*grab);
}

fn pivot_rig(p:&mut Pose,pivot:P,axis:P,angle:f64) {
    let turn=guns_core::Quat::from_axis_angle(axis.v(),angle);
    let rotate=|v:P|{let q=turn.rotate(v.v());P(q.x,q.y,q.z)};
    let place=|v:&mut P|*v=pivot.add(rotate(v.sub(pivot)));
    let frame=|b:&mut Basis|*b=Basis{r:rotate(b.r),u:rotate(b.u),f:rotate(b.f)};
    place(&mut p.board_origin);
    frame(&mut p.board_b);
    for i in 0..2 {
        for v in [&mut p.hip[i],&mut p.knee[i],&mut p.ankle[i],&mut p.ski_origin[i]] {place(v)}
        for b in [&mut p.ski_b[i],&mut p.foot_b[i],&mut p.hand_b[i]] {frame(b)}
    }
}

pub(super) fn helmet_sleeves(p:&mut Pose,cam:Camera,aspect:f64,r:&Rider,motion:Motion) {
    let eye=P(cam.eye.x,cam.eye.y,cam.eye.z);
    let axis=|x,y,z|{
        let v=cam.att.rotate(v3(x,y,z));
        P(v.x,v.y,v.z)
    };
    let b=Basis{r:axis(1.,0.,0.),u:axis(0.,1.,0.),f:axis(0.,0.,1.)};
    let at=|x,y,z|b.map(eye,x,y,z);
    let rim=b.u.add(b.f.mul((0.5*cam.fov_y).tan())).norm();
    // Narrow the stance on glass by bringing the hands in toward the
    // centre, without scaling either bone.
    let width=(aspect/1.13).clamp(0.30,1.);
    let (air,preload)=motion.posture.unwrap_or((if r.grounded {0.}else{1.},0.));
    let [hips,chest,arms,flex]=motion.balance.unwrap_or([r.edge,r.edge,r.edge,motion.compression]);
    let load=(preload+flex).clamp(-0.24,1.)*(1.-air);
    let change=(hips-arms).clamp(-1.,1.);
    let turn=(0.55*chest+0.45*arms).clamp(-1.,1.);
    let tuck=motion.tuck*(1.-air);
    let press=motion.press*(1.-air);
    let hook=air*smooth01(motion.reach,0.,1.);
    let grab=motion.indy_fold.map_or(hook,|fold|hook.max(fold.min(air)));
    let reverse=motion.twist.map_or(motion.reverse,|p|p.stance)*(1.-grab);
    let sweep=motion.twist.map_or(0.,|p|p.arms+0.5*p.chest)*(1.-grab);
    let feet=P(r.x,r.y,r.z);
    let flying=if r.sport==Sport::Wing {smooth01(r.wing,0.05,0.65)}else{0.};
    let wire=motion.wire*(1.-flying);
    let long=!matches!(motion.grip,Grip::Standard);
    let rear=usize::from(p.stance_sign>0.);
    let indy=p.hand[rear];
    let mut between_knees=0.;
    if !long && r.sport==Sport::Board && grab>0. {
        // Draw the nose across the body, clear of the landing, then
        // look down over the toe edge as the tail comes around.
        let across=0.74*p.stance_sign*(1.-motion.reverse);
        let turn=b.vec(-0.30*motion.reverse,-across,across);
        pivot_rig(p,indy,turn.norm(),turn.len()*grab);
    }else if !long && r.sport==Sport::Ski && grab>0. {
        // Looking back between the bent knees, a high tail blocks the
        // landing. Keep the skis low when flat. On a bank the outside
        // knee needs room to pass the glove as the rider turns.
        let line=p.hand[1].sub(p.hand[0]).norm();
        between_knees=smooth01(-line.dot(b.r),0.83,1.)*(1.-smooth01(r.edge.abs(),0.,0.6));
        let lift=if motion.switch_entry {0.76-0.25*between_knees}else{0.51-0.45*between_knees};
        pivot_rig(p,p.hand[0],line,lift*smooth01(motion.reverse,0.,1.)*grab);
    }
    if long && grab>0. {
        let nose=matches!(motion.grip,Grip::Front);
        let right=if r.sport==Sport::Board {(p.stance_sign<0.)==nose}else{!nose};
        let hand=p.hand[usize::from(right)];
        let pivot=if r.sport==Sport::Board {
            // Aim over the end of the equipment throughout the reach.
            // The free arm can still be swinging away from the landing.
            let tip=if nose {glove::nose_grip(p.board_b,p.board_origin)}
                else{p.board_b.map(p.board_origin,0.,0.065,-0.765)};
            tip.lerp(hand,grab)
        }else{hand};
        over_shoulder(p,pivot,rim,air*motion.reach);
    }
    // With both hands down, carry the shoulders and poles around with
    // the line joining the grips. Their order reverses in a half turn.
    let double=if !long && r.sport==Sport::Ski {grab}else{0.};
    let span=b.r.lerp(p.hand[1].sub(p.hand[0]).norm(),double);
    let binding_offset=p.ankle[0].lerp(p.ankle[1],0.5).sub(p.hand[0].lerp(p.hand[1],0.5));
    for i in 0..2 {
        let sign=if i==0 {-1.}else{1.};
        let side=sign*span.dot(b.r);
        let front=sign*p.stance_sign<0.;
        let outside= -sign*turn;
        // Preserve the tips beneath the lens and the original ankle
        // sockets even through a switch landing.
        let ankle=cam.att.unrotate(p.ankle[i].v()-cam.eye);
        let knee=cam.att.unrotate(p.knee[i].v()-cam.eye);
        let low=at(knee.x*0.65+ankle.x*0.35,knee.y.min(-0.56),knee.z.min(0.34));
        let belt=at(sign*(1.-2.*motion.reverse)*0.12,-0.46,-0.11);
        if long {
            p.knee[i]=low.lerp(p.knee[i],grab);
            p.hip[i]=belt.lerp(p.hip[i],grab);
        }else if grab>0. {
            // Follow the lateral offset from grip to binding. The outside
            // of a knee changes sides on the glass as the rider spins.
            let (seat,bend,fold)=if r.sport==Sport::Board {
                let shift=p.ankle[i].lerp(p.ankle[rear],0.17).sub(indy).dot(b.r);
                // Let the hips follow the bindings through the crossover.
                // Steering the knee alone flips the shin past the glove.
                (b.vec(0.85*shift-0.09*p.stance_sign,-0.44,0.08),
                 b.vec(8.*shift-0.27*p.stance_sign,0.04,0.32),0.71_f64)
            }else{
                let centre=smooth01(side.abs(),0.72,1.)*motion.reverse;
                let shift=binding_offset.dot(b.r)*(1.-centre);
                let open=side*smooth01(motion.reverse,0.,1.);
                // For a grip behind the boot the shins point back at
                // the lens. Keep the bend on that side through the turn.
                let back=if motion.switch_entry {-1.55}else{0.};
                (b.vec(1.30*shift,-0.22,-0.08),b.vec(4.8*shift+0.86*open,-0.38,back),0.76)
            };
            // Leave enough extension to clear the bottom of a narrow lens.
            let reach=fold.max(p.ankle[i].sub(eye).dot(rim)+0.112).min(0.846);
            let hip=covered(belt.add(seat),p.ankle[i],eye,rim,reach,0.11);
            let hint=p.foot_b[i].vec(0.13*sign,1.,0.44).add(bend);
            let (folded,_)=solve_ik(hip,p.ankle[i],0.44,0.43,hint);
            p.knee[i]=low.lerp(folded,grab);
            p.hip[i]=belt.lerp(hip,grab);
        }else{
            p.knee[i]=low;
            p.hip[i]=belt;
        }
        let mut root=at(side*0.19+0.016*chest,-0.202-0.019*load+0.014*outside,
            -0.032+0.028*outside+0.018*tuck+0.12*sign*span.dot(b.f));
        let mut reach=at(sign*width*(0.326-0.046*tuck+0.024*outside+0.018*reverse),
            -0.235-0.054*outside-0.047*load+0.027*tuck+0.043*sign*change,
            0.475+0.04*outside+0.015*tuck-0.05*load-0.055*press-sign*0.105*sweep);
        let held=p.hand[i];
        let palm;
        let mut lock=0.;
        // The lens always looks along travel. Only the high hand swaps
        // when going switch. Move the grip before solving the ski pole.
        let recover=|target,lead:f64| {
            let lift=motion.ride_out[1];
            if lift==0. {return target}
            b.map(target,0.075*sign*lift.abs(),0.16*lift.abs()-0.115*lead*lift,-0.045*lift)
        };
        match r.sport {
            Sport::Board=>{
                // Sweep the back hand behind the hip on the skate stroke.
                // Change the leading shoulder on switch landings.
                let lead=if front {1.}else{-1.};
                let lead=lead*(1.-2.*reverse);
                let step=motion.skate.map_or(0.,|s|s.weight);
                let swing=lead*(0.045+0.045*step)-0.064*outside;
                root=root.add(b.f.mul(lead*0.040));
                reach=at(sign*width*(0.353-0.020*lead+0.045*outside-0.057*step),
                    -0.266+0.057*lead-0.074*outside-0.032*load+0.058*sign*change-0.045*lead*press,
                    0.444+swing-0.04*load-sign*0.105*sweep);
                reach=recover(reach,lead);
                if front==matches!(motion.grip,Grip::Front) {
                    lock=if front {glove::catch_nose(air,motion.reach)}else if long {grab}
                        else{hook+(1.-hook)*smooth01(hook,0.79,0.97)};
                }
                // Turn the palm round the raised nose. Both the wrist
                // and the grip turn with the board under a moving lens.
                let hold=if front && matches!(motion.grip,Grip::Front) {
                    glove::nose(p.board_b)
                }else{p.hand_b[i]};
                palm=b.rot_u(-sign*(0.28+0.14*lead)).rot_r(0.11-0.14*lead)
                    .rot_f(-sign*(0.32+0.24*turn*sign)).blend(hold,lock);
            }
            Sport::Ski=>{
                let pick=match motion.grip {Grip::Standard=>true,Grip::Front=>i==0,Grip::Back=>i==1};
                if pick {lock=grab;}
                reach=recover(reach,0.);
                // The basket stays on the marked point as the hands pass.
                let mut contact=None;
                if let Some((q,w))=motion.plant.and_then(|p|p.at(i)) {
                    let anchor=P(q.x,q.y,q.z);
                    if matches!(motion.plant,Some(super::super::traverse::Plant::Touch{..})) {
                        let swing=w*(1.-air)*(1.-reverse);
                        reach=b.map(reach,sign*width*0.036*swing,-0.024*swing,0.072*swing);
                    }
                    // Only the real shoulder can release a basket. The
                    // stabilised eye may sit higher on a steep traverse.
                    let (target,w)=poles::plant(p.shoulder[i],anchor,reach,w*(1.-air)*(1.-reverse));
                    reach=reach.lerp(target,w);
                    contact=Some((anchor,w));
                }
                let trail=p.pole_tip[i].sub(held);
                let mut aim=reach.add(trail.lerp(b.vec(sign*0.26,-0.78,-0.61),reverse));
                let mut support=feet;
                if let Some((anchor,w))=contact {
                    aim=aim.lerp(anchor,w);
                    support=feet.lerp(anchor,w);
                }
                let tip=poles::trail(reach,aim,support,p.slope_b.u);
                let centre=reach.lerp(held,lock);
                // Keep the basket down and outboard in the stabilised
                // view. A free pole must not slash across the landing.
                let low=centre.add(b.vec(side*0.37,-0.86,-0.55));
                p.pole_tip[i]=poles::rigid(centre,tip.lerp(low,air));
                palm=Basis::from_u_hint_f(centre.sub(p.pole_tip[i]),b.f.sub(b.r.mul(sign*0.22)));
            }
            Sport::Wing=>{
                let brake=p.brake_pull[i];
                let bank=motion.sail[0].clamp(-0.26,0.26);
                let raised=at(sign*0.19,-0.184-0.032*brake,0.028);
                root=root.lerp(raised,flying);
                let shield=(motion.brace[0]*sign).max(0.);
                let toggle=at(sign*(aspect*0.31).min(0.339)+0.035*bank*width-0.058*sign*shield*width,
                    0.128-0.266*brake-0.05*sign*bank+0.042*shield+0.041*motion.luff.surge,
                    0.468+0.021*brake-0.042*shield+0.078*motion.luff.surge-0.045*motion.luff.swing);
                let balance=at(sign*width*0.416,-0.204-sign*0.10*turn-0.09*motion.saddle,0.416);
                reach=reach.lerp(balance,wire).lerp(toggle,flying);
                palm=b.rot_u(-sign*0.30).rot_f(sign*(0.25+0.30*brake));
            }
        }
        // Fold toward a grab with the outside rider. Keep a little bend
        // even when the reaching shoulder has to roll forward.
        let wrist=reach.lerp(held,lock).sub(palm.f.mul(offset(p,i)));
        let root=covered(root,wrist,eye,rim,0.534,0.09);
        // Reach around the boots for a heel grab. On a forward
        // double the elbows pass inside the knees during the spin.
        let inward=if motion.switch_entry {0.}else{2.36*between_knees*double};
        let bend=b.vec(side*(0.71+0.22*outside-inward),-0.86,-0.27-0.30*flying);
        let (elbow,hand)=solve_ik(root,wrist,UPPER_ARM,FOREARM,bend);
        let (root,elbow)=if r.sport==Sport::Board && front && lock>0. {
            // Half way through a nose grab the running base can face the
            // lens. Carry the forearm round with the palm. A camera-fixed
            // elbow would send the cuff right through the rising shovel.
            let along=p.board_b.vec(0.30*sign,0.42,-1.).norm();
            let fore=elbow.sub(hand).norm().lerp(along,lock).norm();
            let backward=p.board_b.vec(-0.48*sign,0.22,-1.).norm();
            let upper=root.sub(elbow).norm().lerp(backward,lock).norm();
            let elbow=hand.add(fore.mul(FOREARM));
            (elbow.add(upper.mul(UPPER_ARM)),elbow)
        }else{(root,elbow)};
        p.shoulder[i]=root;
        p.elbow[i]=elbow;
        p.hand[i]=hand;
        p.hand_b[i]=palm;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::{Input,Seat};

    pub(super) fn lengths(p:&Pose) {
        for i in 0..2 {
            let upper=p.elbow[i].sub(p.shoulder[i]);
            let lower=p.hand[i].sub(p.elbow[i]);
            assert!((upper.len()-0.29).abs()<1e-7 && (lower.len()-0.26).abs()<1e-7);
            assert!(upper.dot(lower)<0.97*0.29*0.26);
            let b=p.hand_b[i];
            assert!(b.r.cross(b.u).dot(b.f)>0.99999);
        }
    }

    #[test]
    fn pushes_keep_the_pole_point_and_length_beneath_the_grip() {
        use super::super::super::traverse::Stroke;
        use guns_flight::snow::Surface;
        for (dx,dz,yaw) in [(0.,0.,0.),(0.16,-0.32,0.4),(-0.19,0.14,-0.52)] {
            for aspect in [0.46,0.89,1.78] {
                let snow=|x,z|Surface{height:dx*x+dz*z,dx,dz,..Default::default()};
                let mut seat=Seat::new(0,0.);
                seat.begin();seat.first_person=true;
                let mut stroke=Stroke::default();
                let id=seat.rider;
                let mut r=Rider::new(Sport::Ski,id.x,id.y,id.z);
                r.yaw=yaw;
                let mut last=None;
                for n in 0..108 {
                    let ground=|x,z|Surface{height:id.y+dx*(x-id.x)+dz*(z-id.z),..snow(x,z)};
                    stroke.step(&mut r,Input{lean:1.,..Default::default()},ground);
                    r.x+=r.vx/120.;r.z+=r.vz/120.;r.y=ground(r.x,r.z).height;
                    seat.rider=r;
                    seat.stroke.press=stroke.press;
                    let cam=seat.camera(aspect);
                    let motion=Motion{plant:stroke.plant,press:stroke.press,..Default::default()};
                    let mut p=compute_pose(&r,false,[dx,dz],0.,motion);
                    helmet_sleeves(&mut p,cam,aspect,&r,motion);
                    lengths(&p);
                    for i in 0..2 {
                        let tip=p.pole_tip[i];
                        let delta=grip(&p,i).sub(tip);
                        assert!((delta.len()-1.08).abs()<1e-6);
                        assert!(delta.norm().dot(p.hand_b[i].u)>0.99999);
                        assert!(tip.1-ground(tip.0,tip.2).height>= -1e-6);
                        if (21..=56).contains(&n) {
                            let point=stroke.plant.unwrap().at(i).unwrap().0;
                            let gap=(point-tip.v()).length();
                            assert!(gap<1e-5,"{aspect} {yaw} tick {n} arm {i} gap {gap}");
                        }
                    }
                    let hand=p.hand[0].v()-cam.eye;
                    if let Some(before)=last {
                        let d:V3=hand-before;
                        assert!(d.length()<0.09,"{aspect} {n} {}",d.length());
                    }
                    last=Some(hand);
                }
            }
        }
    }

    #[test]
    fn tip_and_board_grabs_hold_the_same_anchor_in_either_view() {
        for gear in [0,1] {
            let mut s=Seat::new(gear,0.);
            s.begin();s.first_person=true;
            s.rider.y+=10.;s.rider.grounded=false;s.rider.vz=19.;
            for aspect in [0.46,0.89,1.78] {
                for second in [false,true] {
                    for grip_kind in [Grip::Front,Grip::Back,Grip::Standard] {
                        // Exercise a fixed forward lens as well as the live
                        // helmet. A moving lens must use the same turn and
                        // the same rider as the arms in that frame.
                        s.offset=if second {1.6}else{-1.6};
                        s.line.grip=grip_kind;
                        s.line.reach=0.;
                        let mut fixed=s.camera(aspect);
                        let long=if matches!(grip_kind,Grip::Standard) {0.10}else{0.34};
                        fixed.eye+=V3::from_heading(s.rider.yaw,0.)*long-V3::UP*0.11;
                        s.line.reach=1.;
                        for step in 0..72 {
                            let mut r=s.rider;
                            s.spin=step as f64*PI/36.;
                            r.yaw+=s.spin;
                            let motion=Motion{reach:1.,grip:grip_kind,reverse:reverse(s.spin),..Default::default()};
                            for cam in [fixed,s.camera(aspect)] {
                                let mut p=compute_pose(&r,second,[0.,-0.34],0.,motion);
                                let outside=p.hand;
                                helmet_sleeves(&mut p,cam,aspect,&r,motion);
                                lengths(&p);
                                for (i,anchor) in outside.into_iter().enumerate() {
                                    let holding=if gear==1 {
                                        (i==usize::from(second))==matches!(grip_kind,Grip::Front)
                                    }else{
                                        matches!(grip_kind,Grip::Standard) || (i==0)==matches!(grip_kind,Grip::Front)
                                    };
                                    if holding {
                                        let err=grip(&p,i).sub(anchor).len();
                                        let a=cam.att.unrotate(p.shoulder[i].v()-cam.eye);
                                        let top=a.y+a.z*(cam.fov_y*0.5).tan();
                                        assert!(top< -0.11,"shoulder {gear} {step} {i}: {top}");
                                        assert!(err<1e-6,"{gear} {second} {step} {grip_kind:?} {i}: {err}");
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
    fn both_brakes_remain_visible_across_bank_flare_and_recovery() {
        let mut s=Seat::new(2,0.);
        s.begin();s.first_person=true;
        s.rider.grounded=false;s.rider.wing=1.;s.rider.y+=30.;
        for aspect in [0.46,0.89,1.78] {
            for edge in [-0.65,0.,0.65] {
                s.rider.edge=edge;
                let cam=s.camera(aspect);
                let pose=|pull,toggle| {
                    let motion=Motion{pull,toggle,sail:[edge*0.26,0.,0.,0.,0.],..Default::default()};
                    let mut p=compute_pose(&s.rider,false,[0.;2],0.,motion);
                    helmet_sleeves(&mut p,cam,aspect,&s.rider,motion);
                    lengths(&p);
                    [0,1].map(|i|{
                        let sign=if i==0 {-1.}else{1.};
                        let (x,y)=cam.project(aspect,grip(&p,i).v()).unwrap();
                        assert!((0.29..0.86).contains(&(sign*x)) && y.abs()<0.55,"{aspect} {x} {y}");
                        let elbow=cam.att.unrotate(p.elbow[i].v()-cam.eye);
                        assert!(elbow.x*sign>0.13);
                        y
                    })
                };
                let high=pose(0.,0.);
                for (i,t) in [-1.,1.].into_iter().enumerate() {
                    let down=pose(0.,t);
                    assert!(high[i]-down[i]>0.25 && (high[1-i]-down[1-i]).abs()<1e-6);
                }
                let flare=pose(1.,0.);
                assert!(high[0]-flare[0]>0.34 && high[1]-flare[1]>0.34);
            }
        }
    }

    #[test]
    fn landing_hands_clear_the_glass_and_take_the_poles_along() {
        for gear in [0,1] {
            for second in [false,true] {
                for aspect in [0.46,0.89,1.78] {
                    let mut s=Seat::new(gear,0.);
                    s.begin();s.first_person=true;s.rider.vz=17.;
                    let cam=s.camera(aspect);
                    for switch in [false,true] {
                        let mut r=s.rider;
                        if switch {r.yaw+=PI;}
                        let hands=|lift:f64| {
                            let motion=Motion{balance:Some([0.,0.,0.,0.65]),reverse:if switch {1.}else{0.},
                                ride_out:[0.6*lift,lift],..Default::default()};
                            let mut p=compute_pose(&r,second,[0.,-0.32],0.,motion);
                            helmet_sleeves(&mut p,cam,aspect,&r,motion);
                            lengths(&p);
                            [0,1].map(|i|{
                                let here=grip(&p,i);
                                if gear==0 {assert!((p.pole_tip[i].sub(here).len()-1.08).abs()<1e-6);}
                                let q=cam.att.unrotate(here.v()-cam.eye);
                                assert!(q.z>0.20 && q.x*if i==0 {-1.}else{1.}>0.02);
                                q.y
                            })
                        };
                        let rest=hands(0.);
                        for lift in [-1.,1.] {
                            let up=hands(lift);
                            assert!(up[0]>rest[0] && up[1]>rest[1]);
                            if gear==1 {
                                let high=usize::from(second ^ switch ^ (lift>0.));
                                assert!(up[high]-rest[high]>up[1-high]-rest[1-high]+0.18);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mirrored_riders_shift_the_lead_hand_without_crossing_the_lens() {
        for gear in [0,1] {
            for aspect in [0.46,0.89,1.78] {
                let run=|second:bool,edge:f64| {
                    let mut s=Seat::new(gear,0.);
                    s.begin();s.first_person=true;
                    s.rider.edge=edge;s.rider.vz=21.;
                    let cam=s.camera(aspect);
                    let motion=Motion{balance:Some([edge,edge,edge,0.18]),..Default::default()};
                    let mut p=compute_pose(&s.rider,second,[0.;2],0.,motion);
                    helmet_sleeves(&mut p,cam,aspect,&s.rider,motion);
                    lengths(&p);
                    [0,1].map(|i|cam.att.unrotate(grip(&p,i).v()-cam.eye))
                };
                for edge in [-0.87,0.,0.87] {
                    let normal=run(false,edge);
                    let mirrored=run(true,-edge);
                    for i in 0..2 {
                        let a=normal[i];
                        let b=mirrored[1-i];
                        assert!((a.x+b.x).abs()+(a.y-b.y).abs()+(a.z-b.z).abs()<1e-6);
                        assert!(a.x.abs()>0.10 && a.y< -0.11);
                    }
                    if gear==1 && edge==0. {assert!(normal[0].z-normal[1].z>0.08);}
                }
            }
        }
    }

    #[test]
    fn a_shifty_keeps_the_grab_in_the_phone_and_each_half_screen() {
        for aspect in [0.46,0.89,1.78] {
            for (gear,kind) in [(0,Grip::Front),(0,Grip::Back),(1,Grip::Front)] {
                for second in [false,true] {
                    let mut s=Seat::new(gear,if second {1.6}else{-1.6});
                    s.begin();s.first_person=true;
                    s.rider.y+=3.;s.rider.grounded=false;s.rider.vz=19.;
                    s.line.grip=kind;s.held=40;s.line.remaining=100;
                    for i in 1..=s.held {s.line.reach_for(&mut s.flip_phase,true,i,false);}
                    assert_eq!(s.line.shifty,1.);
                    let right=matches!(kind,Grip::Back) || (gear==1 && second);
                    // Exercise the actual straight take and the opposite
                    // heading reached during a spin. The same hand stays on.
                    let shift=s.shifty(second);
                    assert!((shift.abs()-0.58).abs()<1e-8);
                    for heading in [shift,-shift] {
                        s.spin=heading-shift;
                        let cam=s.camera(aspect);
                        let mut r=s.rider;
                        r.yaw+=heading;
                        let motion=Motion{grip:kind,reach:1.,..Default::default()};
                        let mut p=compute_pose(&r,second,[0.;2],0.,motion);
                        helmet_sleeves(&mut p,cam,aspect,&r,motion);
                        let (x,y)=cam.project(aspect,grip(&p,usize::from(right)).v()).unwrap();
                        assert!(x.abs()<0.94 && y.abs()<0.85,"{aspect} {gear} {second} {x} {y}");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod sight;
