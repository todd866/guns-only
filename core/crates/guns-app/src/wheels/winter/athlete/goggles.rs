//! The gasket follows the same arch as the double lens. Its curved
//! normals travel with the head, including through a flip or a glance.
use super::*;

#[derive(Clone,Copy)]
struct Rib {
    rim:[V3;2],
    glass:[(V3,V3);3],
    seal:[V3;2],
}

const SEGMENTS:usize=10;

fn section(c:P,b:Basis,i:usize)->Rib {
    let u=i as f64*(2./SEGMENTS as f64)-1.;
    let (s,t)=(1.035*u).sin_cos();
    let nose=1.-smooth01(u.abs(),0.,0.36);
    let temple=u.powi(4);
    let high=0.053-0.016*temple;
    let low= -0.024+0.021*nose+0.021*temple;
    let point=|y:f64,r:f64|b.map(c,(0.126+r)*s,y,(0.142+r)*t+0.016).v();
    let glass=std::array::from_fn(|j| {
        let v=j as f64-1.;
        let y=0.5*((1.-v)*low+(1.+v)*high);
        // The top edge sits farther back than the cheek seal. Carry
        // that tilt into the curved normals as the helmet pitches down.
        let norm=b.vec(s*1.12,0.128+(y-0.015)*10.6,t).norm();
        (point(y,0.006*(1.-v*v)-0.128*(y-0.015)),norm.v())
    });
    let rim=[point(low-0.009,0.006),point(high+0.009,-0.003)];
    let seal=[point(low-0.006,-0.026),point(high+0.004,-0.026)];
    Rib{rim,glass,seal}
}

// Return the actual lower seal to the cheek loft. The skin must follow
// the rubber even when the lens curvature or the player's glance changes.
pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette)->[P;SEGMENTS+1] {
    let mut cheek=[p.head_pos;SEGMENTS+1];
    let mut tabs=[[p.head_pos;2];2];
    let contact=|v:V3|P(v.x,v.y,v.z);
    let make=|i|section(p.head_pos,p.head_b,i);
    let frame=|m:&mut Mesh,a:V3,b:V3,c:V3,d:V3|{
        m.tri(a,b,c,pal.goggle_frame);
        m.tri(a,c,d,pal.goggle_frame);
    };
    let mut a=make(0);
    cheek[0]=contact(a.seal[0]);
    for (i,point) in cheek.iter_mut().enumerate().skip(1) {
        let b=make(i);
        *point=contact(b.seal[0]);
        for j in 0..2 {
            m.lens([a.glass[j],b.glass[j],b.glass[j+1]],pal.goggle_lens);
            m.lens([a.glass[j],b.glass[j+1],a.glass[j+1]],pal.goggle_lens);
            let k=2*j;
            frame(m,a.rim[j],b.rim[j],b.glass[k].0,a.glass[k].0);
            frame(m,a.rim[j],b.rim[j],b.seal[j],a.seal[j]);
        }
        if i==1 || i==SEGMENTS {
            let e=if i==1 {a}else{b};
            let edge=p.head_b.r.mul(if i==1 {-0.009}else{0.009}).sub(p.head_b.f.mul(0.009)).v();
            let tab=[e.rim[0]+edge,e.rim[1]+edge];
            tabs[usize::from(i==SEGMENTS)]=tab.map(contact);
            let [lo,mid,hi]=e.glass.map(|v|v.0);
            let centre=tab[0].lerp(tab[1],0.5);
            frame(m,lo,mid,centre,tab[0]);
            frame(m,mid,hi,tab[1],centre);
            frame(m,tab[0],tab[1],e.seal[1],e.seal[0]);
        }
        a=b;
    }
    strap(m,p,pal,tabs);
    cheek
}

// Both ends of the elastic meet the outer edges of the lens tabs. The
// bottom binding curls in towards the liner. The weave lies over the
// rigid shell, with a short coloured panel on each side of the keeper.
fn strap(m:&mut Mesh,p:&Pose,pal:&Palette,tabs:[[P;2];2]) {
    const STEPS:usize=16;
    let b=p.head_b;
    let strip=|i|{
        let t=i as f64/STEPS as f64;
        let angle=1.035+t*(2.*PI-2.07);
        let (s,c)=angle.sin_cos();
        let radial=b.vec(s,0.,c);
        let point=|h:f64,pad:f64|{
            let centre=0.016-0.012*(angle-PI).cos().max(0.);
            b.map(p.head_pos,(0.129+pad)*s,centre+h,(0.148+pad)*c-0.008)
        };
        let (lo,hi)=if i==0 || i==STEPS {
            let [bottom,top]=tabs[usize::from(i==0)];
            (bottom.lerp(top,0.13),bottom.lerp(top,0.87))
        }else{(point(-0.020,0.),point(0.020,0.001))};
        let binding=lo.lerp(hi,0.15).add(radial.mul(0.002));
        [(lo.v(),radial.sub(b.u.mul(0.47)).norm().v()),(binding.v(),radial.v()),(hi.v(),radial.v())]
    };
    let mut left=strip(0);
    for i in 1..=STEPS {
        let right=strip(i);
        for j in 0..2 {
            let dye=match (j,i) {
                (0,_)=>tint(pal.goggle_strap,0.58),
                (_,8|9)=>pal.goggle_strap,
                _=>pal.goggle_frame,
            };
            m.outerwear([left[j],right[j],right[j+1]],dye,false);
            m.outerwear([left[j],right[j+1],left[j+1]],dye,false);
        }
        left=right;
    }
    let keeper=b.map(p.head_pos,0.,0.006,-0.157);
    box_basis(m,b,keeper,0.016,0.026,0.008,pal.metal);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lens_wraps_the_nose_and_tracks_each_head_turn() {
        for yaw in [-1.1,0.,1.2] {
            let face=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)}.rot_u(yaw).rot_r(0.17);
            let sample=|i|section(P(0.,0.,0.),face,i).glass;
            let mid=sample(SEGMENTS/2);
            assert!(mid[1].1.dot(face.f.v())>0.97);
            assert!((mid[0].0-sample(3)[0].0).dot(face.u.v())>0.012);
            let mut last=None;
            for i in 0..=SEGMENTS {
                let [bottom,front,top]=sample(i);
                assert!((top.0-bottom.0).dot(face.u.v())>0.039);
                assert!(bottom.1.dot(face.u.v())<0. && top.1.dot(face.u.v())>0.);
                for (_,normal) in [bottom,front,top] {
                    assert!((normal.length()-1.).abs()<1e-7);
                    assert!(normal.dot(face.f.v())>0.38);
                }
                if let Some(old)=last {assert!(front.1.dot(old)>0.95);}
                last=Some(front.1);
            }
        }
    }
}
