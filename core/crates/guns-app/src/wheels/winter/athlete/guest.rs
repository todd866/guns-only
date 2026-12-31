//! The guide party shares the player's joints and equipment. Set the ski
//! and grip targets here, before the ordinary hip, knee and elbow solves.
use super::{Basis,P,UPPER_ARM,FOREARM};
use super::super::clients::{CLIENTS,Reaction,Request};

pub(super) fn blades(c:Reaction,deck:Basis,bases:&mut [Basis;2],centres:&mut [P;2]) {
    let wedge=c.nerves*(1.-c.air)*(1.-c.alarm);
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        // Yaw the whole ski in the tangent plane, keeping the low rail
        // on the snow. Spread the bindings before narrowing the tips.
        if wedge>0. {
            let b=bases[i];
            let yaw= -side*0.139*wedge;
            let (s,k)=yaw.sin_cos();
            let axis=deck.u;
            let spin=|v:P|v.mul(k).add(axis.cross(v).mul(s)).add(axis.mul(axis.dot(v)*(1.-k)));
            bases[i]=Basis{r:spin(b.r),u:spin(b.u),f:spin(b.f)};
            centres[i]=deck.map(centres[i],side*0.112*wedge,0.,0.);
        }
        // Kick one heel up, then reach for the landing with both feet.
        let kick=c.air*c.alarm;
        if kick>0. {
            let high=if i==0 {1.}else{0.};
            let open=0.18+0.11*side*c.beat;
            bases[i]=bases[i].rot_u(side*open*kick).rot_r((0.37*high-0.16)*kick);
            centres[i]=deck.map(centres[i],side*0.094*kick,(0.04+0.19*high)*kick,side*0.105*kick);
        }
    }
}

pub(super) fn chest(c:Reaction,b:Basis)->Basis {
    let side=c.side;
    let mate=side>0.;
    let (yaw,pitch,roll)=match CLIENTS[c.id].request {
        Request::Air=>(0.32,-0.25,-0.11-0.05*c.beat),
        Request::Turns=>(0.22,0.12+0.04*c.beat,0.09),
        Request::Pace=>(0.26,-0.22,-0.07),
        Request::Fast=>(0.28,0.22+0.05*c.beat,0.10),
    };
    let yes=c.answer.max(0.);
    let no=(-c.answer).max(0.);
    let live=(1.-c.alarm)*(1.-0.55*c.air);
    let twist=side*(0.22*c.glance+yaw*c.pitch+0.22*yes+if mate {0.16*no}else{-0.2*no});
    let bend= -0.08*c.glance+pitch*c.pitch+0.12*no-0.10*c.nerves-if mate {0.08*yes}else{0.24*yes};
    let bank=side*(0.04*c.glance+roll*c.pitch-0.08*yes-0.11*no)+0.06*c.beat*c.nerves;
    b.rot_u(twist*live-0.22*c.alarm)
        .rot_r(bend*live+(-0.48+0.17*c.beat)*c.alarm)
        .rot_f(bank*live+(0.28+0.14*c.beat)*c.alarm)
}

pub(super) fn hands(c:Reaction,targets:&mut [P;2],shoulders:[P;2],frame:Basis) {
    let beat=c.beat;
    let live=(1.-c.alarm)*(1.-0.72*c.air);
    let inside=usize::from(c.side>0.);
    let mut reach=|i:usize,x:f64,y:f64,z:f64,weight:f64|{
        let sign=if i==0 {-1.}else{1.};
        let v=frame.vec(sign*x,y,z);
        let end=shoulders[i].add(v.mul(((UPPER_ARM+FOREARM)*0.94/v.len()).min(1.)));
        targets[i]=targets[i].lerp(end,weight);
    };
    let other=1-inside;
    let nerves=live*c.nerves;
    reach(inside,0.31-0.03*beat,0.02-0.04*beat,0.24,nerves*0.85);
    reach(other,0.37+0.03*beat,-0.02+0.04*beat,0.20,nerves*0.85);
    let pitch=c.pitch*live;
    if pitch>0. {
        // The vlogger holds a glove up for the shot. The skier asking
        // for turns points downhill. A worried skier asks for room.
        match CLIENTS[c.id].request {
            Request::Air=>{
                reach(inside,0.10,0.06-0.03*beat,0.34,0.78*pitch);
                reach(other,0.19+0.03*beat,0.41+0.05*beat,0.12,pitch);
            }
            Request::Turns=>{
                reach(inside,0.05,0.04-0.06*beat,0.49+0.01*beat,pitch);
                reach(other,0.29,-0.19,0.11,0.72*pitch);
            }
            Request::Pace=>{
                reach(inside,0.14,0.18-0.08*beat,0.36,pitch);
                reach(other,0.26,0.10-0.08*beat,0.30,0.92*pitch);
            }
            Request::Fast=>{
                reach(inside,0.18,0.26+0.09*beat,0.29-0.10*beat,pitch);
                reach(other,0.16,-0.22,0.27,0.85*pitch);
            }
        }
    }
    let response=c.answer.abs()*live;
    if c.side>0. {
        reach(inside,0.14,0.10*c.answer+0.03*beat,0.34,0.72*response);
        reach(other,0.20,-0.21,0.30,0.26*response);
    }else if c.answer>0. {
        let both=matches!(CLIENTS[c.id].request,Request::Air);
        reach(inside,0.16,if both {0.39-0.04*beat}else{0.12},if both {0.16}else{0.38},response);
        reach(other,0.21,0.40+0.05*beat,0.15,response);
    }else{
        reach(inside,0.34,0.12-0.05*beat,0.22,response);
        reach(other,0.42,0.06+0.06*beat,0.14,response);
    }
    // One glove sails high while the other sweeps for the snow.
    reach(0,0.30,0.36+0.13*beat,0.16,c.alarm);
    reach(1,0.45,-0.19-0.20*beat,0.12,c.alarm);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Motion,Pose,compute_pose};
    use super::super::super::{GUIDE,PARK,Seat,Phase,DT};

    fn check(p:&Pose) {
        for i in 0..2 {
            let boot=p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02);
            assert!(p.ankle[i].sub(boot).len()<1e-7);
            for (a,b,span) in [(p.hip[i],p.knee[i],0.44),(p.knee[i],p.ankle[i],0.43),
                (p.shoulder[i],p.elbow[i],UPPER_ARM),(p.elbow[i],p.hand[i],FOREARM),
                (p.hand[i],p.pole_tip[i],1.08)] {
                assert!((a.sub(b).len()-span).abs()<1e-7);
            }
            assert!(p.hand[i].sub(p.head_pos).len()>0.19);
        }
    }

    #[test]
    fn an_enthusiastic_pitch_a_direction_and_a_warning_are_distinct() {
        use guns_flight::snow::{Rider,Sport};
        let mut r=Rider::new(Sport::Ski,0.,0.,0.);
        r.grounded=true;
        r.vz=14.;
        for (id,client) in CLIENTS.iter().enumerate() {
            let c=Reaction{id,side:-1.,pitch:1.,glance:1.,..Default::default()};
            let p=compute_pose(&r,true,[0.,-0.26],0.,Motion{guest:Some(c),..Default::default()});
            check(&p);
            assert!(p.head_b.f.0< -0.64);
            let up=|i:usize|p.hand[i].sub(p.shoulder[i]).dot(p.slope_b.u);
            let point=p.hand[0].sub(p.shoulder[0]).dot(p.slope_b.f);
            match client.request {
                Request::Air=>assert!(up(1)>0.36 && up(0)<0.10),
                Request::Turns=>assert!(point>0.46 && up(1)< -0.12),
                Request::Pace=>assert!(up(0)>0.14 && up(1)>0.06),
                Request::Fast=>assert!(up(0)-up(1)>0.4),
            }
        }
    }

    // The guide uses the same four jumps as a skier but never scores a
    // trick. Include ski tips as well as joints in the transition budget.
    #[test]
    fn guide_meets_every_lip_and_landing_on_the_ski_plane() {
        for second in [false,true] {
            let mut s=Seat::new(GUIDE,if second {1.6}else{-1.6});
            s.run=PARK;
            s.ready();
            s.begin();
            let mut last=None::<(bool,[P;6])>;
            let mut contacts=0;
            let mut loaded=0;
            let mut peak=0_f64;
            let mut max=0_f64;
            for _ in 0..6000 {
                let r=&s.rider;
                let face=super::super::super::surface(r.x,r.z,false);
                let mut grade=[face.dx,face.dz];
                let posture=s.snow_posture(&mut grade);
                peak=peak.max(posture.map_or(0.,|(_,load)|load));
                let motion=Motion{posture,balance:Some(s.balance.pose),speed:posture.map(|_|s.balance.speed),
                    plant:s.stroke.plant,press:s.stroke.press,skate:s.stroke.skate,tuck:s.stroke.tuck,..Default::default()};
                let p=compute_pose(r,second,grade,f64::from(s.ticks)*DT,motion);
                check(&p);
                let tips=|i:usize|p.ski_b[i].map(p.ski_origin[i],0.,0.,1.);
                let rel=[tips(0),tips(1),p.pelvis_pos,p.head_pos,p.hand[0],p.hand[1]]
                    .map(|v|v.sub(P(r.x,r.y,r.z)));
                if let Some((ground,prev))=last && ground!=r.grounded {
                    for (a,b) in rel.iter().zip(prev) {max=max.max(a.sub(b).len());}
                    if ground {
                        if peak>0.9 {loaded+=1;}
                        peak=0.;
                    }else{contacts+=1;}
                }
                last=Some((r.grounded,rel));
                s.tick(false);
                if s.phase!=Phase::Riding {break}
            }
            println!("guide second {second}, peak across contact {max:.5} m, loaded {loaded}, touches {contacts}");
            assert!(max<0.01,"guide second {second}, jump step {max}");
            assert_eq!((loaded,contacts,s.points),(4,4,0));
            assert_eq!(s.job.wallet.cash,175);
        }
    }

    #[test]
    fn bindings_survive_the_offer_jump_and_shoulder_landing() {
        for slot in [0,1,2,4,5] {
            let mut s=Seat::new(GUIDE,0.);
            s.run=PARK;
            s.job.slot=slot;
            s.ready();
            s.begin();
            let mut high=false;
            let mut low=false;
            let mut prev=None::<[P;3]>;
            for tick in 0..4650 {
                if [800,2020,3060].contains(&tick) {s.answer(true);}
                s.tick(false);
                let g=&s.job.guests[0];
                let r=g.rider.unwrap();
                let shelf=s.job.cliff.filter(|_|s.job.bypass==Some(false) && s.job.hazard==0.);
                let motion=g.motion();
                let p=compute_pose(&r,true,g.grade(&r,shelf),f64::from(tick)*DT,motion);
                check(&p);
                let feet=P(r.x,r.y,r.z);
                let at=[p.head_pos,p.hand[0],p.hand[1]].map(|pt|pt.sub(feet));
                if let Some(last)=prev {
                    for (i,pt) in at.iter().enumerate() {
                        let step=pt.sub(last[i]).len();
                        assert!(step<0.15,"slot {slot} tick {tick} joint {i} jumped {step}");
                    }
                }
                prev=Some(at);
                if s.job.hazard>1.32 && !r.grounded && p.hand[0].1>p.head_pos.1 {high=true;}
                if r.fallen && g.skid>65 {
                    let glove=at[2].dot(p.slope_b.u);
                    low=glove>0.02 && glove<0.105;
                }
            }
            assert!(s.phase==Phase::Finish && high && low,"slot {slot} high {high} low {low}");
        }
    }
}
