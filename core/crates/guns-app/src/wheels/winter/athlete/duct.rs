//! A folding, fan-assisted glider. The centre section stays on the
//! harness. Each outboard panel swings about a pin beside the fan case.
use super::*;

type Dye=[f32;3];
const CARBON:Dye=[0.014,0.024,0.041];
const GRAPHITE:Dye=[0.044,0.067,0.093];
const ICE:Dye=[0.80,0.86,0.89];
const RIM:Dye=[0.34,0.42,0.50];
const AXLE:f64=0.47;
const TIPS:f64=1.14;

fn carry(a:Basis,b:Basis,v:P)->P {b.vec(a.r.dot(v),a.u.dot(v),a.f.dot(v))}

// Sweep in the torso frame so even a steep dive has an unambiguous
// elbow plane. Normalise each segment separately to preserve its length.
fn sweep(a:Basis,b:Basis,v:P,local:P,t:f64)->P {
    carry(a,b,v).norm().lerp(local.norm(),t).norm().mul(v.len())
}

pub(super) fn pose(p:&mut Pose,open:f64,bank:f64,pitch:f64) {
    let t=smooth01(open,0.,1.);
    if t==0. {return}
    let air=p.horiz_b.rot_r(-pitch).rot_f(bank);
    let (hip,chest)=(p.pelvis_b,p.torso_b);
    let (seat,shoulder)=(p.pelvis_pos,p.shoulder_c);
    let body=chest.blend(air.rot_r(PI*0.5-0.09),t);
    let belt=hip.blend(air.rot_r(PI*0.5-0.04),t);
    let centre=p.board_origin.add(P(0.,0.88,0.)).add(air.f.mul(0.10));
    p.pelvis_pos=seat.lerp(centre,t);
    p.pelvis_b=belt;
    p.torso_b=body;
    p.shoulder_c=p.pelvis_pos.add(carry(chest,body,shoulder.sub(seat)));
    let neck=p.neck_pos;
    p.neck_pos=p.shoulder_c.add(carry(chest,body,neck.sub(shoulder)));
    let gaze=air.rot_f(-0.32*bank).rot_r(0.21);
    p.head_b=p.head_b.blend(gaze,t);
    let head=p.head_pos.sub(neck);
    p.head_pos=p.neck_pos.add(head.norm().lerp(air.vec(0.,0.55,0.835),t).norm().mul(head.len()));
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        let thigh=p.knee[i].sub(p.hip[i]);
        let calf=p.ankle[i].sub(p.knee[i]);
        p.hip[i]=p.pelvis_pos.add(carry(hip,belt,p.hip[i].sub(seat)));
        p.knee[i]=p.hip[i].add(sweep(hip,belt,thigh,belt.vec(side*0.074,-0.93,0.36),t));
        p.ankle[i]=p.knee[i].add(sweep(hip,belt,calf,belt.vec(side*0.065,-0.99,0.145),t));

        // A free heel lets the shins extend without pointing both ski
        // tips at the ground. The toe pivot is common to boot and ski
        // from the first degree of lift to the last degree of retraction.
        let ski=p.ski_b[i].blend(air.rot_u(-side*0.061).rot_r(0.074),t);
        p.ski_b[i]=ski;
        p.foot_b[i]=ski.rot_r(0.76*t);
        let toe=p.foot_b[i].map(p.ankle[i],0.,-0.095,0.185);
        p.ski_origin[i]=ski.map(toe,0.,-0.010,-0.165);

        let upper=p.elbow[i].sub(p.shoulder[i]);
        let fore=p.hand[i].sub(p.elbow[i]);
        p.shoulder[i]=p.shoulder_c.add(carry(chest,body,p.shoulder[i].sub(shoulder)));
        let brace=side*bank;
        let arm=body.vec(side*0.50,-0.84,0.19+0.09*brace);
        let wrist=body.vec(-side*0.28,-0.91,0.34-0.08*brace);
        p.elbow[i]=p.shoulder[i].add(sweep(chest,body,upper,arm,t));
        let reach=sweep(chest,body,fore,wrist,t);
        p.hand[i]=p.elbow[i].add(reach);
        let hand=p.hand_b[i];
        let aim=carry(chest,body,hand.f).lerp(reach.norm(),t).norm();
        let (r,u)=tailor::transport(carry(chest,body,hand.f),aim,carry(chest,body,hand.r));
        p.hand_b[i]=Basis{r,u,f:aim};
    }
}

// Pilot frame to airframe. Positive y is now out of the back and the
// inlet points towards the crown of the helmet.
fn mount(p:&Pose)->(P,Basis) {
    let t=p.torso_b;
    let b=Basis{r:t.r,u:t.f.mul(-1.),f:t.u};
    (b.map(p.pelvis_pos,0.,0.212,0.222),b)
}

fn panel(b:Basis,side:f64,open:f64)->Basis {
    let closed=1.-smooth01(open,0.,1.);
    b.rot_f(-side*(0.048+1.165*closed)).rot_u(side*0.47*closed)
}

// Cross sections run from the nose, over the camber and back under
// the spar. A swept colour break crosses the skin with the hinge.
fn foil(m:&mut Mesh,pivot:P,b:Basis,pal:&Palette,side:f64) {
    // Distance from hinge, rise, leading edge, chord, section thickness.
    let stations=[
        (-0.025,0.,0.159,0.337,0.054),
        (0.070,0.004,0.166,0.369,0.056),
        (0.465,0.016,0.038,0.340,0.042),
        (0.679,0.020,-0.067,0.294,0.033),
        (0.772,0.023,-0.109,0.273,0.032),
        (0.984,0.044,-0.221,0.219,0.027),
        (1.069,0.088,-0.283,0.185,0.024),
        (TIPS,0.202,-0.383,0.117,0.019),
    ];
    let profile=[(0.,0.),(0.067,0.59),(0.32,0.81),(0.78,0.35),
        (1.,0.),(0.76,-0.135),(0.34,-0.29),(0.060,-0.26)];
    let rows=stations.map(|(x,h,z,c,t)|profile.map(|(s,y)|{
        // A small bias in the two paint seams, away from the spar.
        let bias=if (0.6..0.8).contains(&x) {0.082*(s-0.5)}else{0.};
        b.map(pivot,side*(x+bias),h+t*y,z-c*s-0.45*bias)
    }));
    surface::sew(m,&rows.each_ref(),true,|bay,panel|{
        match (bay,panel) {
            (0,_)=>GRAPHITE,
            (6,_)=>pal.wing_band,
            (_,0|7)=>CARBON,
            (_,3|4)=>GRAPHITE,
            (3,_)=>ICE,
            (4,_)=>pal.wing_band,
            (5,_)=>CARBON,
            (_,5|6)=>pal.wing_under,
            (1,1) if side<0.=>ICE,
            _=>pal.wing_main,
        }
    });
    cap_ring(m,&rows[0],CARBON);
    cap_ring(m,&rows[rows.len()-1],ICE);
}

fn fairing(m:&mut Mesh,o:P,b:Basis,pal:&Palette) {
    let hull=|z,h,w,d|make_ring::<10>(b.map(o,0.,h,z),b.r,b.u,w,d,0.18);
    let rows=[hull(-0.335,-0.044,0.051,0.041),hull(-0.240,-0.017,0.133,0.082),
        hull(-0.152,0.,0.159,0.097),hull(0.094,0.,0.172,0.100),
        hull(0.180,-0.006,0.140,0.087),hull(0.241,-0.026,0.082,0.055)];
    surface::sew(m,&rows.each_ref(),true,|bay,i|match (bay,i) {
        (_,4..=9)=>CARBON,
        (1,_)=>pal.wing_band,
        (2,2)=>GRAPHITE,
        (0|4,_)=>GRAPHITE,
        _=>pal.wing_main,
    });
    cap_ring(m,&rows[0],CARBON);
    cap_ring(m,&rows[5],GRAPHITE);
    for side in [-1.,1.] {
        // Rear hardpoints, shoulder yokes and shoulder straps, attached
        // to the same chest frame as the nacelles.
        let at=|x:f64,y,z|b.map(o,side*x,y,z);
        let path=[at(0.105,0.006,-0.217),at(0.142,-0.081,-0.100),
            at(0.145,-0.095,0.189),at(0.151,-0.155,0.260),
            at(0.149,-0.241,0.271),at(0.138,-0.315,0.201),
            at(0.116,-0.341,0.067),at(0.103,-0.337,-0.044),
            at(0.158,-0.284,-0.135),at(0.183,-0.198,-0.174),
            at(0.141,-0.080,-0.198)];
        let tape=path.map(|p|[p.sub(b.r.mul(0.020)),p.add(b.r.mul(0.020))]);
        for (k,pair) in tape.windows(2).enumerate() {
            quad(m,pair[0][0],pair[0][1],pair[1][1],pair[1][0],
                if k==3 || k==6 {pal.wing_band}else{CARBON});
        }
        let spar=|x,h,z,c,t|make_ring::<8>(at(x,h,z),b.u,b.f,t,c,0.);
        let root=[spar(0.082,0.,0.,0.212,0.076),spar(0.207,0.013,0.,0.204,0.066),
            spar(0.321,0.024,-0.023,0.170,0.046)];
        surface::sew(m,&root.each_ref(),true,|i,j|match (i,j) {
            (_,1|2)=>CARBON,(1,0|7)=>ICE,(_,3..=5)=>GRAPHITE,_=>pal.wing_main,
        });
        let pin=[spar(0.626,0.032,-0.025,0.117,0.041),spar(0.707,0.041,-0.025,0.141,0.057)];
        surface::sew(m,&pin.each_ref(),true,|_,i|if i==0 || i==7 {RIM}else{GRAPHITE});
        cap_ring(m,&pin[1],GRAPHITE);
    }
}

// Cross the exhaust lip, sweep the casing forward and come back
// through the inlet. Radial normals are smooth around the fan. At
// the two rolled rims they turn towards the front or rear camera.
fn fan(m:&mut Mesh,o:P,b:Basis,pal:&Palette,side:f64,power:f64,phase:f64) {
    const N:usize=18;
    let axis=b.f;
    let radial=make_ring::<N>(P(0.,0.,0.),b.r,b.u,1.,1.,0.);
    let shell=|z,r,n:f64,axial:f64|radial.map(|d|{
        let v=o.add(d.mul(r)).add(axis.mul(z));
        (v.v(),d.mul(n).add(axis.mul(axial)).norm().v())
    });
    let rows=[
        shell(-0.220,0.130,-0.58,-0.83),
        shell(-0.218,0.153,0.35,-0.94),
        shell(-0.155,0.177,0.95,-0.30),
        shell(0.098,0.182,1.,0.02),
        shell(0.151,0.174,0.87,0.49),
        shell(0.167,0.155,-0.13,0.99),
        shell(0.144,0.139,-0.94,0.36),
        shell(-0.163,0.132,-1.,0.),
    ];
    if power>0.02 {
        m.fan_light(o.sub(axis.mul(0.232)).v(),b.r.mul(0.49).v(),b.u.mul(0.49).v(),power as f32);
    }
    let light=[0.16+1.52*power as f32,0.083+0.81*power as f32,0.026+0.28*power as f32];
    for k in 0..rows.len() {
        let a=rows[k];
        let c=rows[(k+1)%rows.len()];
        for i in 0..N {
            let j=(i+1)%N;
            let upper=matches!(i,1..=7);
            let paint=match k {
                0=>light,
                1=>GRAPHITE,
                2 if i==2 || i==6=>ICE,
                2 if upper=>pal.wing_main,
                3=>pal.wing_band,
                4|5=>RIM,
                _=>CARBON,
            };
            for tri in [[a[i],a[j],c[j]],[a[i],c[j],c[i]]] {
                match k {
                    0=>m.tri(tri[0].0,tri[1].0,tri[2].0,paint),
                    4|5=>m.alloy(tri,paint),
                    _=>m.outerwear(tri,paint,true),
                }
            }
        }
    }

    // Keep the two rotors contra-rotating. The tips broaden into their
    // wake at speed and lose contrast rather than blinking against snow.
    let swept=b.rot_f(side*phase);
    let tips=make_ring::<9>(P(0.,0.,0.),swept.r,swept.u,1.,1.,0.);
    let hub=o.sub(axis.mul(0.108));
    for d in tips {
        let chord=axis.cross(d).mul(side);
        let at=|r,s,z|hub.add(d.mul(r)).add(chord.mul(s)).add(axis.mul(z));
        let blade=tint(RIM,(0.81-0.48*power) as f32);
        quad(m,at(0.024,0.006,-0.009),at(0.119,0.038,0.008),
            at(0.128,-0.004-0.025*power,0.017),at(0.026,-0.012,0.005),blade);
    }
    // The static vanes pass behind the rotating blades.
    for d in make_ring::<5>(P(0.,0.,0.),b.r,b.u,1.,1.,0.) {
        let c=axis.cross(d);
        let root=o.add(d.mul(0.022)).add(axis.mul(0.015));
        let tip=o.add(d.mul(0.143)).add(axis.mul(0.044));
        quad(m,root.sub(c.mul(0.007)),root.add(c.mul(0.012)),tip.add(c.mul(0.018)),tip,GRAPHITE);
    }
    let cone=|z,r|make_ring::<10>(o.add(axis.mul(z)),b.r,b.u,r,r,0.);
    let spindle=[cone(-0.176,0.016),cone(-0.119,0.038),cone(0.045,0.037),cone(0.107,0.010)];
    surface::sew(m,&spindle.each_ref(),true,|bay,_|if bay==1 {GRAPHITE}else{RIM});
    cap_ring(m,&spindle[0],light);
    cap_ring(m,&spindle[3],CARBON);
}

pub(super) fn rig(m:&mut Mesh,p:&Pose,pal:&Palette,open:f64,power:f64,phase:f64) {
    let (o,b)=mount(p);
    fairing(m,o,b,pal);
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        fan(m,b.map(o,AXLE*side,0.028,-0.027),b,pal,side,power.clamp(0.,1.),phase);
        foil(m,b.map(o,0.701*side,0.041,-0.025),panel(b,side,open),pal,side);
        // Link the raised heel to the ski while the front lug pivots.
        if open>0. {
            for x in [-0.028,0.028] {
                let socket=p.ski_b[i].map(p.ski_origin[i],x,0.053,-0.145);
                let heel=p.foot_b[i].map(p.ankle[i],x,-0.077,-0.090);
                let mid=socket.lerp(heel,0.52).sub(p.ski_b[i].f.mul(0.023));
                ribbon_line(m,socket,mid,0.010,GRAPHITE);
                ribbon_line(m,mid,heel,0.007,RIM);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rider(second:bool)->Pose {
        let mut r=Rider::new(Sport::Wing,0.,20.,0.);
        r.yaw=if second {0.76}else{-0.47};
        r.vz=17.;
        r.edge=if second {-0.36}else{0.36};
        compute_pose(&r,second,[0.06,-0.23],0.,Motion::default())
    }

    #[test]
    fn folding_keeps_every_bone_and_both_toe_pivots() {
        for second in [false,true] {
            for (bank,pitch) in [(-0.93,-0.65),(0.,0.),(0.93,0.65)] {
                let initial=rider(second);
                let mut last=initial.head_pos;
                for tick in 0..=120 {
                    let open=f64::from(tick)/120.;
                    let mut p=rider(second);
                    pose(&mut p,open,bank,pitch);
                    assert!(p.head_pos.sub(last).len()<0.055);
                    last=p.head_pos;
                    for i in 0..2 {
                        if tick==0 {
                            assert!(p.ski_origin[i].sub(initial.ski_origin[i]).len()<1e-8);
                            assert!(p.ankle[i].sub(initial.ankle[i]).len()<1e-8);
                        }
                        let lug=p.foot_b[i].map(p.ankle[i],0.,-0.095,0.185);
                        let pivot=p.ski_b[i].map(p.ski_origin[i],0.,0.010,0.165);
                        assert!(lug.sub(pivot).len()<1e-7);
                        for (a,c,length) in [
                            (p.hip[i],p.knee[i],0.44),(p.knee[i],p.ankle[i],0.43),
                            (p.shoulder[i],p.elbow[i],UPPER_ARM),(p.elbow[i],p.hand[i],FOREARM),
                        ] {assert!((a.sub(c).len()-length).abs()<1e-7);}
                        for b in [p.torso_b,p.hand_b[i],p.foot_b[i],p.ski_b[i]] {
                            assert!(b.r.cross(b.u).dot(b.f)>0.99999);
                        }
                        if tick==120 {
                            let along=p.horiz_b.rot_r(-pitch).f;
                            assert!(p.head_pos.sub(p.ankle[i]).dot(along)>1.35);
                            assert!(p.ski_b[i].f.dot(along)>0.98);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_fold_clears_the_helmet_and_the_fans_turn_in_their_cases() {
        for second in [false,true] {
            let pal=palette(second);
            let mut widths=[0_f64;2];
            for (i,t) in [0.,0.5,1.].into_iter().enumerate() {
                let mut p=rider(second);
                pose(&mut p,t,0.88,-0.32);
                let mut mesh=Mesh::default();
                rig(&mut mesh,&p,&pal,t,t,1.1);
                let v=mesh.streams()[0];
                assert!(!v.is_empty() && v.len()<=3*1400);
                let mut span=0_f64;
                for &[xyz,n,dye] in v {
                    assert!(xyz.into_iter().chain(n).chain(dye).all(f32::is_finite));
                    let [x,y,z]=xyz.map(f64::from);
                    let q=P(x,y,z);
                    assert!(q.sub(p.head_pos).len()>0.145);
                    span=span.max(q.sub(p.pelvis_pos).dot(p.torso_b.r).abs());
                }
                if i!=1 {widths[i/2]=span;}
                let (o,b)=mount(&p);
                let c=b.map(o,AXLE,0.028,-0.027);
                let motor=|angle|{
                    let mut m=Mesh::default();
                    fan(&mut m,c,b,&pal,1.,t,angle);
                    m
                };
                let (a,d)=(motor(0.),motor(0.26));
                let mut moving=0;
                for (u,w) in a.streams()[0].iter().zip(d.streams()[0]) {
                    if u[0]==w[0] {continue}
                    let [x,y,z]=u[0].map(f64::from);
                    let arm=P(x,y,z).sub(c);
                    let radius=arm.sub(b.f.mul(arm.dot(b.f))).len();
                    assert!(radius<0.132);
                    moving+=1;
                }
                assert_eq!(moving,9*6);
            }
            assert!(widths[0]<1.18 && widths[1]>1.78);
        }
    }
}
