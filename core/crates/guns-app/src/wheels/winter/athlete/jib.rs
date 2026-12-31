//! Straight slides on the box line. The two signed controls arrive in
//! travel space. The binding frame points uphill when riding switch.
use super::*;

#[derive(Default,Clone,Copy)]
pub(super) struct Slide {
    pub on:f64,
    press:f64,
    side:f64,
}

impl Slide {
    pub fn new(r:&Rider,m:Motion)->Self {
        let [on,press,side]=m.jib;
        if on<=0. || r.fallen || r.sport==Sport::Wing {return Self::default()}
        // On a pop, give the gripping hand back to the flight pose.
        let free=if r.grounded {1.}else{1.-smooth01(m.reach,0.,1.)};
        let direction=(1.-2.*m.reverse)*free;
        // A wide approach can start with a large imbalance before the
        // boots have accepted any weight. Ease the arms into that catch.
        let side=side.clamp(-1.,1.)*direction*smooth01(on,0.,0.45);
        Self{on:on.min(1.)*free,press:press.clamp(-1.,1.)*direction,side}
    }

    // Rotate about the running edge at the loaded end. The rocker can
    // transfer support to the next station as the other end rises. Match
    // the clearance of edge::sole even while rolling flat on entry.
    pub fn contact(self,b:Basis,up:P,profile:&[(f64,f64,f64,f64)])->(Basis,P) {
        if self.press==0. {return (b,P(0.,0.,0.))}
        let tilted=b.rot_r(0.18*self.press);
        let low=|frame:Basis,w:f64,y:f64,z:f64|{
            y*frame.u.dot(up)+z*frame.f.dot(up)-w*frame.r.dot(up).abs()
        };
        let mut before=f64::INFINITY;
        let mut after=f64::INFINITY;
        let mut pivot=P(0.,0.,0.);
        for &(z,w,y,_) in profile {
            before=before.min(low(b,w,y,z));
            let h=low(tilted,w,y,z);
            if h<after {
                after=h;
                pivot=b.vec(0.,y,z).sub(tilted.vec(0.,y,z));
            }
        }
        (tilted,pivot.add(up.mul(before-after-pivot.dot(up))))
    }

    pub fn seat(self,from:P,feet:P,deck:Basis,board:bool)->P {
        if self.on==0. {return from}
        let centre=deck.map(feet,0.,if board {0.65}else{0.69},0.);
        // Bring the unloaded foot up under the hips, leaving room to
        // compress the loaded knee across both binding orientations.
        let shift=if board {0.26}else{0.20};
        deck.map(from.lerp(centre,self.on),0.085*self.side,0.045*self.press.abs(),shift*self.press)
    }

    pub fn lean(self,from:Basis,board:bool)->Basis {
        if self.on==0. {return from}
        // Tip about the deck axes before the snowboarder's stance yaw.
        let rise=if board {0.}else{0.23*self.on};
        from.rot_f(-0.19*self.side).rot_r(0.25*self.press-rise)
    }

    pub fn arms(self,hands:&mut [P;2],shoulders:[P;2],deck:Basis,board:Option<f64>) {
        if self.on==0. {return}
        for (i,hand) in hands.iter_mut().enumerate() {
            let side=if i==0 {-1.}else{1.};
            let lead= -side*board.unwrap_or(0.);
            // A skier spreads both poles across the deck. A boarder
            // opens along the board, lowering the arm over the press.
            let (x,z)=if let Some(stance)=board {(0.06*stance,0.43*lead)}else{(0.42*side,0.08)};
            let open=deck.map(shoulders[i],x,-0.055,z);
            *hand=deck.map(hand.lerp(open,self.on),-0.10*self.side,
                0.17*side*self.side-0.15*lead*self.press,-0.12*self.press);
        }
    }
}

// Leave the lens and the boot sockets alone. Shift the projected grip
// before solving the arm, so a raised basket never drags the hand away.
pub(super) fn helmet_sleeves(p:&mut Pose,cam:guns_render::Camera,aspect:f64,r:&Rider,mut m:Motion) {
    let slide=Slide::new(r,m);
    if slide.on==0. {return helmet::helmet_sleeves(p,cam,aspect,r,m)}
    m.plant=None;
    m.skate=None;
    m.press*=1.-slide.on;
    m.tuck*=1.-slide.on;
    helmet::helmet_sleeves(p,cam,aspect,r,m);
    let width=(aspect/1.13).clamp(0.30,1.);
    let deck=p.slope_b;
    let feet=P(r.x,r.y,r.z);
    let travel=1.-2.*m.reverse;
    for i in 0..2 {
        let sign=if i==0 {-1.}else{1.};
        // Keep the projected belt below the glass and let the unloaded
        // knee rise from its socket as the other boot accepts the load.
        let socket=p.ankle[i];
        let leg=p.hip[i].sub(socket);
        let hip=socket.add(leg.norm().mul(leg.len().min(0.83)));
        let (knee,_)=solve_ik(hip,socket,0.44,0.43,p.foot_b[i].f);
        p.hip[i]=p.hip[i].lerp(hip,slide.on);
        p.knee[i]=p.knee[i].lerp(knee,slide.on);
        let lead=if r.sport==Sport::Board {-sign*p.stance_sign}else{0.};
        let palm=helmet::grip(p,i);
        let grip=cam.att.unrotate(palm.v()-cam.eye);
        // The screen sees the opposite hand on each side in switch.
        let side=sign*travel;
        let lean=slide.side*travel;
        let want=grip+v3(width*(0.036*side*slide.on-0.04*lean),
            0.055*slide.on+0.075*side*lean-0.065*lead*slide.press,-0.035*slide.press*travel);
        let h=0.84*(0.5*cam.fov_y).tan()*want.z.max(cam.near);
        let safe=v3(want.x.clamp(-h*aspect,h*aspect),want.y.clamp(-h,h),want.z);
        let shift=cam.att.rotate(want.lerp(safe,slide.on)-grip);
        let target=palm.add(P(shift.x,shift.y,shift.z));
        if r.sport==Sport::Ski {
            let free=deck.map(target,sign*0.34*travel,-0.46,-0.88*travel);
            let tip=poles::trail(target,p.pole_tip[i].lerp(free,slide.on),feet,deck.u);
            p.hand_b[i]=Basis::from_u_hint_f(target.sub(tip),p.hand_b[i].f);
        }
        let wrist=target.sub(p.hand_b[i].f.mul(palm.sub(p.hand[i]).len()));
        let bend=p.elbow[i].sub(p.shoulder[i]);
        (p.elbow[i],p.hand[i])=solve_ik(p.shoulder[i],wrist,UPPER_ARM,FOREARM,bend);
        if r.sport==Sport::Ski {
            let grip=helmet::grip(p,i);
            p.pole_tip[i]=poles::rigid(grip,grip.sub(p.hand_b[i].u));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::Seat;

    fn check_limbs(p:&Pose,board:bool,second:bool,near:bool) {
        for i in 0..2 {
            let socket=if board {
                p.board_b.map(p.board_origin,0.,0.105,if i==usize::from(second) {0.265}else{-0.265})
            }else{p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02)};
            assert!(p.ankle[i].sub(socket).len()<1e-7);
            assert!((p.hip[i].sub(p.knee[i]).len()-0.44).abs()<1e-7);
            assert!((p.knee[i].sub(socket).len()-0.43).abs()<1e-7);
            assert!((p.shoulder[i].sub(p.elbow[i]).len()-UPPER_ARM).abs()<1e-7);
            assert!((p.elbow[i].sub(p.hand[i]).len()-FOREARM).abs()<1e-7);
            if !board {
                let hand=if near {helmet::grip(p,i)}else{p.hand[i]};
                assert!((p.pole_tip[i].sub(hand).len()-1.08).abs()<1e-7);
                if near {assert!(hand.sub(p.pole_tip[i]).norm().dot(p.hand_b[i].u)>0.99999);}
            }
        }
    }

    #[test]
    fn the_loaded_end_tracks_the_deck_in_both_directions() {
        for sport in [Sport::Ski,Sport::Board] {
            let board=sport==Sport::Board;
            for second in [false,true] {
                for travel in [-1.,1.] {
                    let mut r=Rider::new(sport,4.,96.,135.);
                    r.vz=19.;
                    r.yaw=0.21+if travel<0. {PI}else{0.};
                    let feet=P(r.x,r.y,r.z);
                    for grade in [[0.;2],[0.23,-0.38],[-0.34,-0.62]] {
                        for edge in [-0.72,0.,0.72] {
                            r.edge=edge;
                            for (on,press) in [(0.35,-0.22),(0.55,0.30),(1.,-1.),(1.,0.),(1.,1.)] {
                                let m=Motion{jib:[on,press,edge],reverse:0.5*(1.-travel),..Default::default()};
                                let p=compute_pose(&r,second,grade,0.,m);
                                check_limbs(&p,board,second,false);
                                let n=p.slope_b.u;
                                for i in 0..2 {
                                    let (o,b,profile)=if board {(p.board_origin,p.board_b,&edge::BOARD[..])}
                                        else {(p.ski_origin[i],p.ski_b[i],&edge::SKI[..])};
                                    let (mut low,mut at)=(f64::INFINITY,0.);
                                    for &(z,w,y,_) in profile {
                                        for x in [-w,w] {
                                            let h=b.map(o,x,y,z).sub(feet).dot(n);
                                            if h<low {(low,at)=(h,z);}
                                            if z*travel*press< -0.70 {assert!(h>0.20);}
                                        }
                                    }
                                    let info=(sport,second,travel,grade,edge,on,press);
                                    assert!((low-0.004).abs()<1e-8,"contact {low} at {at} {info:?}");
                                    if press.abs()==1. {assert!(at*travel*press>0.50,"wrong end {at} {info:?}");}
                                    if on==1. {
                                        assert!(b.r.dot(n).abs()<1e-7);
                                        if !board {assert!(p.pole_tip[i].sub(feet).dot(n)>0.05);}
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
    fn hips_follow_the_press_and_arms_counterbalance_it() {
        for sport in [Sport::Ski,Sport::Board] {
            for second in [false,true] {
                for travel in [-1.,1.] {
                    let mut r=Rider::new(sport,0.,0.,0.);
                    r.vz=17.;
                    r.yaw=if travel<0. {PI}else{0.};
                    let pose=|press,side|compute_pose(&r,second,[0.06,-0.31],0.,
                        Motion{jib:[1.,press,side],reverse:0.5*(1.-travel),..Default::default()});
                    let (nose,tail)=(pose(1.,0.),pose(-1.,0.));
                    let up=nose.slope_b.u;
                    let forward=nose.slope_b.f.mul(travel);
                    assert!(nose.pelvis_pos.sub(tail.pelvis_pos).dot(forward)>0.34);
                    assert!(nose.shoulder_c.sub(tail.shoulder_c).dot(forward)>0.43);
                    let (left,right)=(pose(0.,-1.),pose(0.,1.));
                    assert!(right.pelvis_pos.sub(left.pelvis_pos).dot(right.slope_b.r)*travel>0.13);
                    for i in 0..2 {
                        let arm=|p:&Pose|p.hand[i].sub(p.shoulder[i]);
                        let sign=if i==0 {-1.}else{1.};
                        let change=arm(&nose).sub(arm(&tail));
                        assert!(arm(&right).sub(arm(&left)).dot(up)*travel*sign>0.25);
                        if sport==Sport::Board {
                            let leading= -sign*nose.stance_sign*travel;
                            assert!(change.dot(up)*leading< -0.22);
                        }else{assert!(change.dot(forward)< -0.18);}
                    }
                }
            }
        }
    }

    #[test]
    fn the_pop_returns_each_boot_and_hand_to_the_free_pose_without_a_step() {
        for sport in [Sport::Ski,Sport::Board] {
            for second in [false,true] {
                for reverse in [0.,1.] {
                    let mut r=Rider::new(sport,0.,5.,0.);
                    r.yaw=PI*reverse;r.vz=18.;
                    for end in [-1.,1.] {
                        let mut last:Option<[P;7]>=None;
                        for tick in 0..=48 {
                            let t=f64::from(tick);
                            r.grounded=tick<=24;
                            let air=smooth01(t,24.,48.);
                            let on=smooth01(t,0.,24.)*(1.-air);
                            let m=Motion{jib:[on,on*end,0.56*(1.-air)],reverse,posture:Some((air,0.)),..Default::default()};
                            let p=compute_pose(&r,second,[0.06,-0.36],0.,m);
                            check_limbs(&p,sport==Sport::Board,second,false);
                            let joints=[p.ankle[0],p.ankle[1],p.knee[0],p.knee[1],p.hand[0],p.hand[1],p.head_pos];
                            if let Some(prev)=last {
                                for (i,(a,b)) in joints.into_iter().zip(prev).enumerate() {
                                    let step=a.sub(b).len();
                                    assert!(step<0.11,"{sport:?} {second} {reverse} {end} tick {tick} joint {i}: {step}");
                                }
                            }
                            last=Some(joints);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn press_keeps_the_helmet_grips_in_view_and_the_same_boot_sockets() {
        for gear in 0..2 {
            for second in [false,true] {
                let mut s=Seat::new(gear,if second {1.6}else{-1.6});
                s.begin();s.first_person=true;
                s.rider.vz=19.;
                for reverse in [0.,1.] {
                    let mut r=s.rider;
                    r.yaw+=PI*reverse;
                    for aspect in [0.46,0.89,1.78] {
                        let cam=s.camera(aspect);
                        for (press,side) in [(-1.,-1.),(-1.,1.),(1.,-1.),(1.,1.)] {
                            let m=Motion{jib:[1.,press,side],reverse,..Default::default()};
                            let mut p=compute_pose(&r,second,[0.04,-0.36],0.,m);
                            let boots=p.ankle;
                            helmet_sleeves(&mut p,cam,aspect,&r,m);
                            check_limbs(&p,gear==1,second,true);
                            for (i,boot) in boots.into_iter().enumerate() {
                                assert!(boot.sub(p.ankle[i]).len()<1e-7);
                                let hand=helmet::grip(&p,i).v();
                                let (x,y)=cam.project(aspect,hand).unwrap();
                                assert!(cam.att.unrotate(hand-cam.eye).z>cam.near);
                                assert!(x.abs()<0.96 && y.abs()<0.96,"{gear} {aspect} {i} {x} {y}");
                            }
                        }
                    }
                }
            }
        }
    }
}
