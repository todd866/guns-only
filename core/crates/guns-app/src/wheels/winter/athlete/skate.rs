//! Reach out across the toe edge. Keep the sole in the mountain frame
//! through the push, then lift over the deck before clicking back in.
use super::{Basis,P,BOARD_ANKLE,smooth01};
use super::super::traverse::Skate;

pub(super) fn push(stride:Skate,second:bool,weight:f64,bound:P,boot:Basis,hill:Basis)->(P,Basis,f64) {
    let (spot,normal)=stride.feet[usize::from(second)];
    let up=P(normal.x,normal.y,normal.z).norm();
    let ankle=P(spot.x,spot.y,spot.z).add(up.mul(BOARD_ANKLE));
    let delta=ankle.sub(bound);
    let side=if second {-1.}else{1.};
    // On a traverse the board can turn into the footprint. Lift away
    // from it early, also when gravity carries the rider out of reach.
    let outside=smooth01(side*delta.dot(hill.r),0.14,0.30);
    let reach=1.-smooth01(delta.len(),0.52,0.86);
    let w=stride.weight*weight*outside*reach;
    if w<=0. {return (bound,boot,0.)}
    let yaw=stride.yaw+side*0.29;
    let planted=Basis::from_u_hint_f(up,P(yaw.sin(),0.,yaw.cos()));
    let lift=0.14*4.*w*(1.-w);
    (bound.lerp(ankle,w).add(hill.u.mul(lift)),boot.blend(planted,w),w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{compute_pose,Motion,Rider,Sport};
    use super::super::super::traverse::Stroke;
    use guns_flight::snow::{Input,Surface};

    #[test]
    fn mirrored_skate_keeps_sole_still_and_steps_back_in() {
        for second in [false,true] {
            for (dx,dz) in [(0.,0.),(0.17,-0.09),(-0.17,0.09)] {
                let snow=|x,z|Surface{height:dx*x+dz*z,dx,dz,..Default::default()};
                let mut r=Rider::new(Sport::Board,0.,0.,0.);
                let mut stroke=Stroke::default();
                let mut print=None;
                let mut peak=0_f64;
                let mut last:Option<P>=None;
                let front=usize::from(second);
                let back=1-front;
                for tick in 0..92 {
                    let input=Input{lean:1.,..Default::default()};
                    stroke.step(&mut r,input,snow);
                    r.step(input,snow);
                    let p=compute_pose(&r,second,[dx,dz],tick as f64/120.,Motion{
                        skate:stroke.skate,press:stroke.press,..Default::default()
                    });
                    for i in 0..2 {
                        assert!((p.hip[i].sub(p.knee[i]).len()-0.44).abs()<1e-6);
                        assert!((p.ankle[i].sub(p.knee[i]).len()-0.43).abs()<1e-6);
                    }
                    let bound=|z|p.board_b.map(p.board_origin,0.,0.105,z);
                    assert!(p.ankle[front].sub(bound(0.265)).len()<1e-6);
                    let foot=p.ankle[back];
                    let sole=foot.sub(p.foot_b[back].u.mul(BOARD_ANKLE));
                    if (20..=48).contains(&tick) {
                        let start=*print.get_or_insert(sole);
                        let gap=sole.1-snow(sole.0,sole.2).height;
                        assert!(gap.abs()<1e-6 && sole.sub(start).len()<1e-6,
                            "{second} {dx} {dz} {tick} gap {gap} drift {}",sole.sub(start).len());
                        assert!(sole.0*(if second {-1.}else{1.})>0.28);
                    }
                    if tick==91 {assert!(foot.sub(bound(-0.265)).len()<1e-6);}
                    if let Some(a)=last {peak=peak.max(foot.sub(a).len());}
                    last=Some(foot);
                }
                assert!(peak<0.075,"{dx} {dz} peak {peak}");
            }
        }
    }

    #[test]
    fn release_turn_hop_and_fast_glide_clear_the_footprint() {
        use super::super::super::park::Line;
        for second in [false,true] {
            for mode in 0..5 {
                let dz=if mode==3 {-0.38}else{0.};
                let snow=|_,z|Surface{height:dz*z,dz,..Default::default()};
                let mut r=Rider::new(Sport::Board,0.,0.,0.);
                if mode==4 {r.vz=9.;}
                let mut stroke=Stroke::default();
                let mut air=0;
                let line=Line::default();
                let mut last:Option<P>=None;
                let mut peak=0_f64;
                let mut out=0_f64;
                for tick in 0..92 {
                    let input=Input{
                        lean:if mode==0 && tick>=30 {0.}else{1.},
                        turn:if mode==1 && tick>=26 {if second {-1.}else{1.}}else{0.},
                        jump:mode==2 && tick==34
                    };
                    stroke.step(&mut r,input,snow);
                    r.step(input,snow);
                    if !r.grounded {air+=1;}
                    let mut grade=[0.,dz];
                    let posture=line.posture(&r,air,false,&mut grade);
                    let p=compute_pose(&r,second,grade,tick as f64/120.,Motion{
                        skate:stroke.skate,press:stroke.press,posture:Some(posture),..Default::default()
                    });
                    let foot=p.ankle[usize::from(!second)];
                    let free=foot.sub(p.board_b.map(p.board_origin,0.,0.105,-0.265));
                    out=out.max(free.len());
                    if tick>=87 || mode==4 || (mode==2 && air>=18) {assert!(free.len()<1e-6);}
                    if let Some(a)=last {peak=peak.max(free.sub(a).len());}
                    last=Some(free);
                }
                if mode==2 {assert!(air>=18);}
                if mode!=4 {assert!(out>0.26);}
                assert!(peak<0.10,"mode {mode}, step {peak}");
            }
        }
    }
}
