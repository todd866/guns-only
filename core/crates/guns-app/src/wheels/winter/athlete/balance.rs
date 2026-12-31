//! Snowboard arms. Let the jacket follow the socket and keep the elbow
//! on its own side of the pack as the hand swings past the outside thigh.
use super::*;

pub(super) struct Arm {
    pub chest:Basis,
    pub up:P,
    pub side:f64,
    pub open:f64,
    pub roll:f64,
    pub lead:f64,
    pub nose:f64,
}

impl Arm {
    pub(super) fn swing(&self,root:P,target:P,hip:P,knee:P,free:f64,grab:f64)->(P,P,P,Basis) {
        let Self{chest,up,side,open,roll,lead,nose}=*self;
        let out=chest.r.mul(side);
        // The hand can pass the thigh from either direction. Route it
        // round the outside rather than pushing it through at closest approach.
        let leg=knee.sub(hip);
        let near=hip.add(leg.mul((target.sub(hip).dot(leg)/leg.dot(leg)).clamp(0.,1.)));
        let offset=target.sub(near);
        let outside=offset.dot(out);
        let radius=(offset.dot(offset)-outside*outside).max(0.).sqrt();
        let clear=(0.174-outside).max(0.)*(1.-smooth01(radius,0.056,0.210));
        let wrist=target.add(out.mul(free*clear));

        // A small glide of the collar bone. The working shoulder leads
        // the turn, the other drops back. Preserve both anchor points at lock.
        let path=wrist.sub(root).norm();
        let lift=smooth01(path.dot(chest.u),-0.73,0.44);
        let forward=0.011*path.dot(chest.f)+0.011*lead*open;
        let shift=chest.vec(-side*0.008*lift,0.018*lift-0.010*(1.-open),forward);
        let shoulder=root.add(shift.mul(free));

        // Rotate the resting elbow plane along the reach. A fixed pole
        // could line up with a hanging arm and flip as the wrist passed it.
        let dir=wrist.sub(shoulder).norm();
        let back=up.cross(chest.r).norm();
        let lateral=back.cross(up).mul(side);
        let swivel=0.44+0.27*roll+0.16*lead-0.30*dir.dot(lateral);
        let (s,c)=swivel.sin_cos();
        let rest=back.mul(c).add(lateral.mul(s));
        let (bend,_)=tailor::transport(up.mul(-1.),dir,rest);
        let bend=if nose>0. {
            let (under,_)=tailor::transport(chest.f,dir,chest.u.mul(-1.));
            bend.lerp(under,nose)
        }else{bend};
        let (elbow,hand)=solve_ik(shoulder,wrist,UPPER_ARM,FOREARM,bend);

        // Keep the gauntlet on the forearm through vertical. Turn the
        // palm back onto the original equipment axis as the fingers close.
        let fore=hand.sub(elbow).norm();
        let (r,u)=tailor::transport(back.mul(-1.),fore,lateral.mul(side));
        let palm=Basis{r,u,f:fore}.rot_f(side*(0.46-0.31*open));
        (shoulder,elbow,hand,palm.blend(Basis::from_u_hint_f(up,fore),grab))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::{Seat,PARK,surface,key,DeviceInput,Device};

    fn sample(s:&Seat,second:bool)->Pose {
        let angle=s.spin+s.line.settle+if s.switch {PI}else{0.};
        let shifty=s.shifty(second);
        let mut r=s.rider;
        r.yaw+=angle+shifty;
        let hill=surface(r.x,r.z,false);
        let mut grade=[hill.dx,hill.dz];
        let posture=s.snow_posture(&mut grade);
        let motion=Motion{posture,cant:s.wake.glide.offset(&s.rider),twist:s.twist(shifty),ride_out:s.line.ride_out.balance(),reverse:reverse(angle),
            grip:s.line.grip,reach:s.line.reach,skate:s.stroke.skate,press:s.stroke.press,tuck:s.stroke.tuck,
            speed:Some(s.balance.speed),balance:Some(s.balance.pose),..Default::default()};
        compute_pose(&r,second,grade,0.,motion)
    }

    #[test]
    fn elbows_rest_below_the_jacket_and_lead_changes_with_travel() {
        let r=Rider::new(Sport::Board,0.,0.,0.);
        for second in [false,true] {
            for switch in [false,true] {
                let pose=|pace,edge| {
                    let mut rider=r;
                    rider.edge=edge;
                    compute_pose(&rider,second,[0.,-0.24],0.,Motion{
                        reverse:if switch {1.}else{0.},speed:Some(pace),..Default::default()
                    })
                };
                let quiet=pose(0.,0.);
                for i in 0..2 {
                    let down=quiet.horiz_b.u;
                    let drop=|joint:P|quiet.shoulder[i].sub(joint).dot(down);
                    assert!(drop(quiet.elbow[i])>0.16 && drop(quiet.hand[i])>0.32);
                }
                let i=usize::from(second^switch);
                let trail=|p:&Pose|{
                    let v=p.hand[1-i].sub(p.shoulder_c);
                    v.dot(p.horiz_b.f)*if switch {1.}else{-1.}
                };
                for edge in [-0.74,0.74] {
                    let loaded=pose(20.,edge);
                    let chest=loaded.torso_b;
                    assert!(trail(&loaded)>trail(&quiet)+0.12);
                    assert!(loaded.shoulder[i].sub(loaded.shoulder[1-i]).dot(chest.f)>0.003);
                }
            }
        }
    }

    #[test]
    fn both_feet_and_the_balance_arm_read_in_the_chase_through_a_turn() {
        for second in [false,true] {
            let mut s=Seat::new(1,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();
            for tick in 0..1095 {
                let keys=match tick {
                    788..863 | 1013..1095=>key::RIGHT,
                    863..1013=>key::LEFT,
                    _=>0,
                };
                s.read(DeviceInput{device:Device::Keyboard as u32,keys,..Default::default()});
                s.tick(false);
                if !matches!(tick+1,853|980|1080) {continue}
                let p=sample(&s,second);
                for aspect in [16./9.,8./9.,390./844.] {
                    let cam=s.camera(aspect);
                    let screen=|point:P| {
                        let (x,y)=cam.project(aspect,point.v()).unwrap();
                        assert!(x.abs()<0.96 && y.abs()<0.93,"{second} {tick} {aspect} {x} {y}");
                        (x*aspect,y)
                    };
                    let gap=|a:P,b:P| {
                        let (x,y)=screen(a);
                        let (u,v)=screen(b);
                        (x-u).hypot(y-v)
                    };
                    let end=|z|p.board_b.map(p.board_origin,0.,0.05,z);
                    let height=gap(p.head_pos,p.board_origin);
                    let spread=[gap(end(0.79),end(-0.79)),gap(p.ankle[0],p.ankle[1]),
                        gap(p.knee[0],p.knee[1]),gap(p.hand[0],p.hand[1])].map(|v|v/height);
                    // Ratios of projected lengths to rider height. In the old
                    // rear view both boots could fit behind a single cuff.
                    let minimum=if aspect>1. {[0.64,0.21,0.145,0.66]}
                        else if aspect>0.8 {[0.46,0.15,0.10,0.52]}
                        else {[0.40,0.13,0.10,0.45]};
                    let at=tick+1;
                    eprintln!("turn {second} {at} {aspect:.2} {spread:.3?}");
                    assert!(spread.into_iter().zip(minimum).all(|(v,min)|v>min),"{second} {at} {aspect} {spread:?}");
                }
            }
        }
    }

    #[test]
    fn wrists_pass_the_pack_and_thigh_in_the_moving_park_shot() {
        for second in [false,true] {
            let mut s=Seat::new(1,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();s.line.grip=Grip::Front;
            let mut prev=sample(&s,second);
            let mut high=[(0.,0);3];
            let mut gap=[(9.,0);2];
            let mut edges=[false;2];
            let mut skate=false;
            let mut air=0;
            let mut landing=0;
            let mut low=[(f64::INFINITY,0);2];
            let mut settled=[0.;2];
            for tick in 0..1596 {
                let keys=match tick {
                    0..92=>key::UP,
                    638..713 | 863..945=>key::RIGHT,
                    713..863=>key::LEFT,
                    1186..1245=>key::RIGHT|key::SPACE,
                    _=>0,
                };
                s.read(DeviceInput{device:Device::Keyboard as u32,keys,keys_pressed:if tick==1186 {keys}else{0},
                    ..Default::default()});
                s.tick(false);
                skate|=s.stroke.skate.is_some();
                if s.rider.edge.abs()>0.30 {edges[usize::from(s.rider.edge>0.)]=true;}
                if s.air>0 {air+=1;}
                else if air>0 && landing==0 {landing=tick+1;}
                let p=sample(&s,second);
                let (cut,starts,spray)=s.wake.contact_sample();
                if s.air>0 {assert!(!cut && !spray);}
                if tick+1==landing {assert!(cut && starts && spray);}
                if landing>0 {
                    let height=|point:P|point.sub(p.board_origin).dot(p.slope_b.u);
                    let above=[height(p.pelvis_pos),height(p.shoulder_c)];
                    for (slot,h) in low.iter_mut().zip(above) {if h<slot.0 {*slot=(h,tick+1);}}
                    if tick+1==landing+90 {settled=above;}
                }
                let kit=s.balance.kit.sample.fit(&p);
                let feet=|pose:&Pose|pose.ankle[usize::from(second)];
                for i in 0..2 {
                    let wrist=p.hand[i];
                    let v=wrist.sub(kit.base);
                    let pack=P((v.dot(kit.axes.r).abs()-0.160).max(0.),
                        ((v.dot(kit.axes.u)-0.20).abs()-0.20).max(0.),
                        ((v.dot(kit.axes.f)+0.067).abs()-0.09).max(0.)).len();
                    let leg=p.knee[i].sub(p.hip[i]);
                    let delta=wrist.sub(p.hip[i]);
                    let thigh=delta.sub(leg.mul((delta.dot(leg)/leg.dot(leg)).clamp(0.,1.))).len();
                    for (slot,d) in gap.iter_mut().zip([pack,thigh]) {if d<slot.0 {*slot=(d,tick);}}
                    let change=|a:P,b:P|a.sub(feet(&p)).sub(b.sub(feet(&prev))).len();
                    for (slot,d) in high.iter_mut().zip([change(wrist,prev.hand[i]),change(p.elbow[i],prev.elbow[i]),
                            p.hand_b[i].f.sub(prev.hand_b[i].f).len()]) {
                        if d>slot.0 {*slot=(d,tick);}
                    }
                    assert!((p.shoulder[i].sub(p.elbow[i]).len()-UPPER_ARM).abs()<1e-7);
                    assert!((wrist.sub(p.elbow[i]).len()-FOREARM).abs()<1e-7);
                }
                prev=p;
            }
            eprintln!("balance second {second} gaps {gap:?} steps {high:?} landing {landing} low {low:?} recovered {settled:?}");
            assert!(skate && edges==[true,true] && air>120);
            assert!(gap[0].0>0.085 && gap[1].0>0.165);
            assert!(high[0].0<0.115 && high[1].0<0.125 && high[2].0<0.46);
            assert_eq!((landing,s.points),(1356,330));
            for (i,(h,tick)) in low.into_iter().enumerate() {
                assert!((landing+1..landing+60).contains(&tick) && settled[i]>h+0.05);
            }
            assert!(s.last.grab && s.switch && s.last.spin==1 && s.falls==0);
        }
    }
}
