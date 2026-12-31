//! Tip onto the low shoulder, load the glove and gather both feet before
//! pushing off. All distances are in the local plane of the running edges.
use super::*;

// Keep the original knee/elbow bend as we enter and leave the slide,
// independent of how straight the starting limb happens to be.
fn bend(root:P,joint:P,end:P)->P {
    let axis=end.sub(root).norm();
    let bone=joint.sub(root);
    bone.sub(axis.mul(bone.dot(axis))).norm()
}

pub(in super::super) fn brace(p:&mut Pose,r:&Rider,rise:f64,hit:Catch) {
    let t=f64::from(hit.ticks);
    let down=smooth01(t,0.,50.)*(1.-smooth01(rise,0.11,1.));
    if down==0. {return}
    let feet=P(r.x,r.y,r.z);
    let deck=p.slope_b;
    let board=r.sport==Sport::Board;
    let stance=p.stance_sign;
    let low=if hit.side<0. {-1.}else{1.};
    let gather=smooth01(rise,0.08,0.64);
    let loose=smooth01(t,5.,52.)*(1.-gather);
    let brace=smooth01(t,3.,45.)*(1.-smooth01(rise,0.16,0.76));
    let knee=[0,1].map(|i|bend(p.hip[i],p.knee[i],p.ankle[i]));
    // Capture the riding sockets in chest space before rolling the torso.
    // The collar bones settle into the brace, then resume their own swing.
    let sockets=p.shoulder.map(|joint|{
        let v=joint.sub(p.shoulder_c);
        P(v.dot(p.torso_b.r),v.dot(p.torso_b.u),v.dot(p.torso_b.f))
    });
    if !board {
        // Open the tips in the snow plane. Turning about its normal
        // keeps both low rails on the plane even on a banked traverse.
        for (i,side) in [-1.,1.].into_iter().enumerate() {
            let q=Quat::from_axis_angle(deck.u.v(),side*0.13*loose);
            let rotate=|a:P|point(q.rotate(a.v()));
            let b=p.ski_b[i];
            p.ski_b[i]=Basis{r:rotate(b.r),u:rotate(b.u),f:rotate(b.f)};
            p.ski_origin[i]=deck.map(p.ski_origin[i],side*0.105*loose,0.,side*low*0.07*loose);
            p.foot_b[i]=p.ski_b[i];
            p.ankle[i]=p.ski_b[i].map(p.ski_origin[i],0.,0.105,-0.02);
        }
    }
    // The weight transfers inboard before the torso rises. The low hip
    // stays off the steel, leaving enough space for both knees to fold.
    let seat=deck.map(feet,low*(0.29-0.19*gather),0.19+0.055*gather,
        if board {-0.04}else{-0.19+0.1*gather});
    let hips=deck.rot_f(low*0.19).rot_u(if board {stance*1.31}else{low*0.10}).rot_r(0.27);
    let chest=deck.rot_f(low*0.92).rot_u(if board {stance*0.83}else{low*0.16}).rot_r(0.20);
    let head=deck.rot_f(low*0.43).rot_u(if board {stance*0.46}else{low*0.15}).rot_r(0.05);
    p.pelvis_b=arc(p.pelvis_b,hips,down);
    p.pelvis_pos=planted(p.pelvis_pos.lerp(seat,down),p.pelvis_b,p.ankle,0.87);
    p.torso_b=arc(p.torso_b,chest,down);
    p.head_b=arc(p.head_b,head,down);
    p.shoulder_c=p.torso_b.map(p.pelvis_pos,0.,0.49,0.01);
    p.neck_pos=p.torso_b.map(p.shoulder_c,0.,0.06,0.01);
    p.head_pos=p.head_b.map(p.neck_pos,0.,0.135,0.02);
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        p.hip[i]=p.pelvis_b.map(p.pelvis_pos,side*0.105,-0.02,0.);
        let spread=if board {deck.f.mul(-side*stance)}else{deck.r.mul(side)};
        let fold=deck.u.add(p.foot_b[i].f.mul(0.63)).add(spread.mul(0.28));
        (p.knee[i],p.ankle[i])=solve_ik(p.hip[i],p.ankle[i],0.44,0.43,knee[i].lerp(fold,down));

        let P(x,y,z)=sockets[i].lerp(P(side*0.205,-0.02,0.),down);
        let shoulder=p.torso_b.map(p.shoulder_c,x,y,z);
        let rest=shoulder.add(p.hand[i].sub(p.shoulder[i]));
        let pole=p.pole_tip[i].sub(p.hand[i]);
        let elbow=bend(p.shoulder[i],p.elbow[i],p.hand[i]);
        let support=side==low;
        // Leave the support glove at the same point relative to the
        // sliding feet while the elbow opens. The other arm leads the rise.
        let (target,weight)=if support {
            let z=if board {0.11-0.15*stance*low}else{0.03};
            (deck.map(feet,side*0.91,0.052,z),brace)
        }else{
            let sweep=if board {-side*stance*0.23}else{0.24};
            (deck.map(shoulder,side*0.25,-0.15,sweep),down*(1.-gather))
        };
        let guide=deck.vec(side*0.85,0.45,-0.66);
        p.shoulder[i]=shoulder;
        (p.elbow[i],p.hand[i])=solve_ik(shoulder,rest.lerp(target,weight),
            UPPER_ARM,FOREARM,elbow.lerp(guide,weight));
        p.hand_b[i]=arc(p.hand_b[i],deck.rot_u(side*0.32),weight);
        if !board {
            // Let the low basket trail behind the glove, keeping
            // it clear of the tails as the skis open.
            let drag=deck.vec(if support {-side*0.12}else{side*0.56},-0.12,-0.92);
            let tip=p.hand[i].add(pole.lerp(drag,down));
            p.pole_tip[i]=poles::trail(p.hand[i],tip,feet,deck.u);
        }
    }
}

#[test]
fn both_gloves_can_catch_the_slide_and_release_into_the_riding_pose() {
    for sport in [Sport::Ski,Sport::Board] {
        for second in [false,true] {
            for side in [-1.,1.] {
                let mut r=Rider::new(sport,4.,72.,190.);
                let feet=P(r.x,r.y,r.z);
                r.vz=12.;
                r.yaw=0.41;
                let support_hand=usize::from(side>0.);
                let mut prev:Option<[P;12]>=None;
                let mut plant=None;
                let mut low=0.;
                for tick in 0..=145_u32 {
                    r.fallen=tick<=144;
                    r.edge=side*0.49*(1.-smooth01(f64::from(tick),0.,75.));
                    let hit=Catch{side,ticks:tick,..Default::default()};
                    let rise=f64::from(tick.saturating_sub(62).min(82))/82.;
                    let m=Motion{catch:r.fallen.then_some(hit),rise,..Default::default()};
                    let mut p=compute_pose(&r,second,[0.17,-0.37],4.,m);
                    if r.fallen {support(&mut p,&r,V3::UP,0.);}
                    let up=p.slope_b.u;
                    for i in 0..2 {
                        let (o,b,profile,z)=if sport==Sport::Board {
                            (p.board_origin,p.board_b,&edge::BOARD[..],if i==usize::from(second) {0.265}else{-0.265})
                        }else{(p.ski_origin[i],p.ski_b[i],&edge::SKI[..],-0.02)};
                        let mut rail=f64::INFINITY;
                        for &(along,w,y,_) in profile {
                            for x in [-w,w] {rail=rail.min(b.map(o,x,y,along).sub(feet).dot(up));}
                        }
                        assert!((rail-0.004).abs()<1e-7);
                        assert!(p.ankle[i].sub(b.map(o,0.,0.105,z)).len()<1e-7);
                        for (a,b,len) in [(p.hip[i],p.knee[i],0.44),(p.knee[i],p.ankle[i],0.43),
                            (p.shoulder[i],p.elbow[i],UPPER_ARM),(p.elbow[i],p.hand[i],FOREARM)] {
                            assert!((a.sub(b).len()-len).abs()<1e-7);
                        }
                        if sport==Sport::Ski {
                            assert!((p.pole_tip[i].sub(p.hand[i]).len()-1.08).abs()<1e-7);
                            assert!(p.pole_tip[i].sub(feet).dot(up)>= -1e-7);
                        }
                    }
                    let hand=p.hand[support_hand];
                    if (52..=73).contains(&tick) {
                        assert!((hand.sub(feet).dot(up)-0.052).abs()<1e-6);
                        assert!(hand.sub(feet).dot(p.slope_b.r)*side>0.80);
                        assert!(p.hand[1-support_hand].sub(hand).dot(up)>0.12);
                        assert!(hand.sub(*plant.get_or_insert(hand)).len()<1e-7);
                        low=p.pelvis_pos.sub(feet).dot(up);
                    }
                    if tick==132 {
                        assert!(hand.sub(feet).dot(up)>0.50);
                        assert!(p.pelvis_pos.sub(feet).dot(up)>low+0.40);
                    }
                    let now=[p.head_pos,p.pelvis_pos,p.ankle[0],p.ankle[1],p.knee[0],p.knee[1],
                        p.elbow[0],p.elbow[1],p.hand[0],p.hand[1],p.shoulder[0],p.shoulder[1]];
                    if let Some(last)=prev {
                        for (i,(a,b)) in now.into_iter().zip(last).enumerate() {
                            let delta=a.sub(b).len();
                            let limit=if tick==145 {1e-8}else if tick>=143 {0.005}else{0.13};
                            assert!(delta<limit,"{sport:?} {second} {side} tick {tick} joint {i}: {delta}");
                        }
                    }
                    prev=Some(now);
                }
            }
        }
    }
}
