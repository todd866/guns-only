//! Lower face, fleece and liner. Keep the exposed strip between fabric
//! and goggles continuous as the skier looks over a shoulder.
use super::*;

#[derive(Clone,Copy)]
pub(super) enum Profile { Long, Round }

// One half from the bridge, over the cheek and round to the nape. Two
// extra stations straddle the tip of the nose between the gasket ribs.
// Dimensions are in millimetres in the helmet frame.
const N:usize=20;
type Ring=[P;N];

struct Head {
    neck:Ring,
    jaw:Ring,
    roll:Ring,
    hem:Ring,
    lower:Ring,
    cheek:Ring,
    upper:Ring,
    contact:Ring,
}

fn half(i:usize)->usize { i.min(N-i) }

fn shape(p:&Pose,profile:Profile,seal:&[P;11])->Head {
    let b=p.head_b;
    let c=p.head_pos;
    let round=matches!(profile,Profile::Round);
    let point=|i,x:f64,y:f64,z:f64|{
        let side=if i>N/2 {-1.}else{1.};
        b.map(c,side*x*0.001,y*0.001,z*0.001)
    };
    let ring=|outline:[(f64,f64,f64);11]|std::array::from_fn(|i|{
        let (x,y,z)=outline[half(i)];
        point(i,x,y,z)
    });
    let contact=std::array::from_fn(|i|{
        let k=half(i);
        let rib=|s:usize|seal[if i>N/2 {5-s}else{5+s}];
        match k {
            0=>rib(0),
            1=>rib(0).lerp(rib(1),0.5),
            2..=6=>rib(k-1),
            _=>{
                let (x,y,z)=[(96.,-12.,18.),(83.,-15.,-49.),(48.,-16.,-89.),(0.,-16.,-104.)][k-7];
                point(i,x,y,z)
            }
        }
    });

    // A longer bridge and tapered jaw on one rider, fuller cheekbones
    // above a high collar on the other. Keep the nose round in profile,
    // even where only two samples separate the ridge from the visor.
    let cheek=if round {ring([
        (0.,-49.,145.),(10.,-50.,142.),(22.,-52.,132.),(43.,-50.,120.),
        (63.,-47.,108.),(78.,-43.,91.),(89.,-38.,68.),(96.,-34.,20.),
        (84.,-33.,-47.),(49.,-32.,-87.),(0.,-32.,-100.),
    ])}else{ring([
        (0.,-57.,153.),(9.,-57.,149.),(20.,-58.,135.),(40.,-55.,118.),
        (59.,-51.,104.),(75.,-47.,89.),(87.,-39.,66.),(95.,-35.,17.),
        (83.,-33.,-47.),(48.,-32.,-86.),(0.,-32.,-99.),
    ])};
    let hem=if round {ring([
        (0.,-76.,125.),(11.,-77.,124.),(22.,-78.,122.),(43.,-77.,116.),
        (62.,-73.,103.),(77.,-68.,84.),(88.,-62.,60.),(95.,-55.,17.),
        (83.,-51.,-44.),(46.,-49.,-82.),(0.,-48.,-95.),
    ])}else{ring([
        (0.,-96.,115.),(10.,-96.,115.),(20.,-95.,113.),(39.,-90.,107.),
        (57.,-83.,96.),(72.,-74.,80.),(85.,-65.,57.),(92.,-56.,16.),
        (82.,-51.,-44.),(46.,-49.,-82.),(0.,-48.,-95.),
    ])};
    let upper=std::array::from_fn(|i|{
        let depth=[4.,3.,1.,2.,2.,1.,0.][half(i).min(6)];
        contact[i].lerp(cheek[i],0.56).add(b.f.mul(depth*0.001))
    });
    // The wings of the nose turn under in front of the flatter upper lip.
    // A shallow depression on each side catches the shadow of the nostril.
    let lower=std::array::from_fn(|i|{
        let k=half(i);
        let depth=[4.,8.,2.,0.][k.min(3)];
        let down=[0.34,0.28,0.40,0.48][k.min(3)];
        cheek[i].lerp(hem[i],down).sub(b.f.mul(depth*0.001))
    });

    // Roll the last few millimetres of fleece over the face. Carry each
    // fold round to the back without a change of height at the ear cup.
    let outward=|v:P|{
        let o=v.sub(c);
        o.sub(b.u.mul(o.dot(b.u))).norm()
    };
    let roll=hem.map(|v|v.add(outward(v).mul(0.006)).sub(b.u.mul(0.005)));
    let jaw=std::array::from_fn(|i|{
        let v=roll[i];
        let front=outward(v).dot(b.f).max(0.);
        let depth=if round {0.009}else{0.014};
        v.sub(outward(v).mul(depth)).sub(b.u.mul(0.021+front*if round {0.009}else{-0.004}))
    });
    let neck=jaw.map(|v|b.map(p.neck_pos,0.,-0.022,0.).add(outward(v).mul(0.075)));
    Head{neck,jaw,roll,hem,lower,cheek,upper,contact}
}

// Shade at shared vertices so the cheeks and the shade under the gasket
// move continuously through the light. The rim of the fleece has its own
// tangent frame, independent of the cheek directly above it.
fn panels(m:&mut Mesh,rows:&[&Ring],dye:impl Fn(usize,usize)->[f32;3]) {
    let section=|r|->[(V3,V3,[f32;3]);N]{
        let samples=surface::station(rows,r);
        std::array::from_fn(|i|(samples[i].0,samples[i].1,dye(r,half(i))))
    };
    let mut a=section(0);
    for r in 1..rows.len() {
        let b=section(r);
        for i in 0..N {
            let j=(i+1)%N;
            m.shaded_patch([a[i],a[j],b[j]]);
            m.shaded_patch([a[i],b[j],b[i]]);
        }
        a=b;
    }
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,seal:&[P;11]) {
    let h=shape(p,pal.profile,seal);
    panels(m,&[&h.neck,&h.jaw,&h.roll,&h.hem],|r,k|{
        let edge=if k<6 {1.}else{0.82};
        tint(pal.gaiter,[0.52,1.17,2.34,1.20][r]*edge)
    });
    panels(m,&[&h.hem,&h.lower,&h.cheek,&h.upper,&h.contact],|r,k|{
        if k>=6 {return tint(pal.gaiter,1.16)}
        let mut skin=tint(pal.skin,[0.67,0.94,1.00,0.91,0.54][r]);
        // Flush the exposed skin around the cheekbones. Lower the value
        // at the sides of the nose and where the rubber seats on the face.
        if k<=4 && r==2 {skin[1]*=0.74;skin[2]*=0.81;}
        if k==2 && r>=2 {skin=tint(skin,0.72);}
        if k<=1 && r==1 {skin=tint(skin,if k==1 {0.28}else{0.68});}
        skin
    });
    // Outward normals on the hidden caps, too. Traverse each boundary
    // in the opposite direction to the last row of skin or fleece.
    for i in 1..N-1 {tri(m,h.neck[0],h.neck[i+1],h.neck[i],pal.gaiter);}
    let inside=p.head_b.map(p.head_pos,0.,0.026,0.);
    for i in 0..N {tri(m,h.contact[i],h.contact[(i+1)%N],inside,pal.gaiter);}
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cheek_meets_the_seal_through_each_glance_and_the_nose_stays_rounded() {
        for second in [false,true] {
            let pal=palette(second);
            let r=Rider::new(Sport::Ski,274.,61.,1948.);
            let mut p=compute_pose(&r,second,[0.,-0.2],0.4,Motion::default());
            for yaw in [-1.1,0.,0.73] {
                let b=p.torso_b.rot_r(0.24).rot_u(yaw).rot_f(-0.2);
                p.head_b=b;
                p.head_pos=b.map(p.neck_pos,0.,0.12,0.02);
                let mut lens=Mesh::default();
                let seal=goggles::draw(&mut lens,&p,&pal);
                let h=shape(&p,pal.profile,&seal);
                let rows=[&h.neck,&h.jaw,&h.roll,&h.hem,&h.lower,&h.cheek,&h.upper,&h.contact];
                let depth=|v:P|v.sub(p.head_pos).dot(b.f);
                for i in 0..N {
                    let k=half(i);
                    if k<=6 {
                        let rib=if i>N/2 {5-k.saturating_sub(1)}else{5+k.saturating_sub(1)};
                        let point=if k==1 {seal[5].lerp(seal[if i>N/2 {4}else{6}],0.5)}else{seal[rib]};
                        assert!(h.contact[i].sub(point).len()<1e-9);
                    }
                    for pair in rows.windows(2) {
                        assert!(pair[1][i].sub(pair[0][i]).dot(b.u)>0.002,"pinch at {i}");
                    }
                    assert!(depth(h.cheek[i])<0.155);
                }
                let height=seal[5].sub(h.hem[0]).dot(b.u);
                assert!(if second {height<0.070}else{height>0.083});
                let tip=depth(h.cheek[0]);
                assert!(if second {tip<0.15}else{tip>0.15});
                let rise=tip-depth(h.cheek[1]);
                assert!((0.001..0.006).contains(&rise));
                assert!(rise<depth(h.cheek[1])-depth(h.cheek[2]));

                let mut mesh=Mesh::default();
                draw(&mut mesh,&p,&pal,&seal);
                let verts=mesh.streams()[0];
                assert!(verts.len()*36<=34*1024);
                for v in verts {
                    let [x,y,z]=v[1];
                    assert!((x*x+y*y+z*z-1.).abs()<1e-4);
                }
                // Require an opposite half-edge, including at the nape and
                // under the seal. Counting undirected edges misses flipped caps.
                let mut edges=std::collections::BTreeSet::new();
                let (faces,tail)=verts.as_chunks::<3>();
                assert!(tail.is_empty());
                for face in faces {
                    for i in 0..3 {
                        let a=face[i][0].map(f32::to_bits);
                        let b=face[(i+1)%3][0].map(f32::to_bits);
                        assert_ne!(a,b);
                        assert!(edges.insert((a,b)),"duplicate edge");
                    }
                }
                assert!(edges.iter().all(|&(a,b)|edges.contains(&(b,a))));
            }
        }
    }
}
