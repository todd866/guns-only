//! Chase glove. The sleeve and gauntlet share the eight positions at the rim.
//! At this distance the four fingers read as one padded silhouette.
use super::*;

use glove::{LEATHER,SUEDE};
const TIP_RIM:f32=0.9;

fn tip<const N:usize>(m:&mut Mesh,rings:&[&[P;N]],end:P,cut:impl Fn(usize)->(Fabric,[f32;3])) {
    let row=rings.len()-1;
    let rim=surface::station(rings,row);
    let centre=rings[row].iter().copied().fold(P(0.,0.,0.),P::add).mul(1./N as f64);
    let axis=end.sub(centre).norm().v();
    for i in 0..N {
        let (a,n)=rim[i];
        let (b,q)=rim[(i+1)%N];
        let u=i as f32/N as f32;
        let v=(i+1) as f32/N as f32;
        let (finish,dye)=cut(i);
        m.tailored([(a,n,[u,TIP_RIM]),(b,q,[v,TIP_RIM]),(end.v(),axis,[(u+v)*0.5,1.])],dye,finish);
    }
}

pub(super) fn draw(m:&mut Mesh,p:&Pose,pal:&Palette,si:usize,cuff:Cuff,wrap:f64) {
    let side=if si==0 {-1.}else{1.};
    let wrist=p.hand[si];
    // Roll thumb-up to hold a pole. The forward axis and the solved grip
    // stay fixed even as the fingers close and the wrist rolls.
    let indy=p.indy.hand(p,si);
    let nose=if side*p.stance_sign<0. {p.nose}else{0.};
    let hand=p.hand_b[si].rot_f(side*wrap*PI*0.5*(1.-indy)*(1.-nose));
    let at=|x,y,z|hand.map(wrist,x,y,z);
    let bend=cuff.tangent.lerp(hand.f,0.32).norm();
    let (x,y)=transport(cuff.tangent,bend,cuff.rx);
    let cinch=make_ring::<8>(wrist.add(cuff.tangent.mul(0.004)),x,y,0.033,0.033,0.);
    // Keep each longitudinal seam on its own ray as the palm turns.
    // Picking the closest corner on a fixed oval would jump every 45°.
    let (x,y)=transport(cuff.tangent,hand.f,cuff.rx);
    let dirs:[(f64,f64);8]=std::array::from_fn(|i|{
        let radial=cuff.ring[i].sub(cuff.ring[(i+4)%8]).norm();
        let ray=x.mul(radial.dot(cuff.rx)).add(y.mul(radial.dot(cuff.ry)));
        (ray.dot(hand.r),ray.dot(hand.u))
    });
    let section=|centre:P,angle:f64,width:f64,depth:f64,sweep:f64|{
        let b=hand.rot_r(angle);
        dirs.map(|(u,v)|b.map(centre,width*u,depth*v,-sweep*side*u))
    };
    let [_,knuckle,_,pad,tip_pad]=p.indy.fingers();
    let station=|(y,z)|at(0.,y,z);
    // The raised shovel curves away from the wrist. Bring the knuckles
    // past the steel before curling the pad back under the running base.
    let heel=section(at(0.,0.003+0.006*wrap+0.005*indy,0.040-0.007*wrap).lerp(station((0.027,0.022)),nose),
        0.,0.044,0.029-0.004*(indy+nose),0.);
    let knuckles=section(at(0.,0.004+0.013*wrap,0.078-0.014*wrap).lerp(station(knuckle),indy)
        .lerp(station((0.036,0.072)),nose),0.11+0.42*wrap,0.046,0.022-0.005*(indy+nose),0.003*(1.-indy));
    // The single pad spans all four curled fingers. Its envelope is
    // thicker than the individual phalanges in the near view.
    let pad=(pad.0,pad.1+0.0051);
    let pads=section(at(0.,-0.007-0.007*wrap,0.118-0.045*wrap).lerp(station(pad),indy)
        .lerp(station((-0.020,0.093)),nose),
        0.42+1.40*wrap-0.25*indy,0.037,0.015-0.004*(indy*p.indy.pressure+nose),0.006*(1.-indy-nose));
    let rings=[&cuff.ring,&cinch,&heel,&knuckles,&pads];
    // Follow each panel through the curl. The cuff rays stay attached
    // to the sleeve, so their indices alone cannot identify the palm.
    let panel=|band:usize,i:usize|{
        if band==0 {return (Fabric::Rubber,tint(pal.glove,0.76))}
        let back=0.5*(dirs[i].1+dirs[(i+1)%8].1);
        let (finish,colour)=if back<0. {
            (Fabric::Palm,if band==2 {LEATHER}else{SUEDE})
        } else {
            let dye=match band {
                1=>tint(pal.jacket_main,0.70),
                2=>tint(pal.jacket_accent,0.86),
                _=>[0.065,0.077,0.098],
            };
            (Fabric::Rubber,dye)
        };
        let weight=smooth01(back.abs(),0.13,0.65) as f32;
        (finish,std::array::from_fn(|k|pal.glove[k]+(colour[k]-pal.glove[k])*weight))
    };
    surface::fitted(m,rings,[0.,0.15,0.41,0.68,TIP_RIM],panel);
    let end=at(-side*0.005,-0.020-0.016*wrap,0.140-0.088*wrap);
    tip(m,&rings,end.lerp(station(tip_pad),indy).lerp(station((-0.026,0.042)),nose),|i|panel(3,i));

    // The web starts under the leather at the heel. The last joint folds
    // across the fingertips, with a separate rounded pad on the inside.
    let mut thumb=[
        (0.016,-0.001,0.023, 0.016, 0.001,0.021),
        (0.043,-0.009,0.042, 0.040,-0.014,0.031),
        (0.057,-0.016,0.067, 0.029,-0.032,0.048),
        (0.058,-0.021,0.084, 0.009,-0.035,0.053),
    ].map(|(x,y,z,a,b,c)|at(-side*x,y,z).lerp(at(-side*a,b,c),wrap));
    if indy>0. {
        let arc=p.indy.thumb();
        for (joint,k) in thumb.iter_mut().zip([0,1,2,4]) {
            let (x,y,z)=arc[k];
            let flat=if k==2 {0.0040}else{0.};
            *joint=joint.lerp(at(-side*x,y,z+flat),indy);
        }
    }
    if nose>0. {
        let brace=[(0.018,0.012,0.011),(0.038,0.015,0.025),(0.033,0.008,0.038),(0.013,-0.010,0.045)];
        for (joint,(x,y,z)) in thumb.iter_mut().zip(brace) {
            *joint=joint.lerp(at(-side*x,y,z),nose);
        }
    }
    let root=thumb[1].sub(thumb[0]).norm();
    let (across,_)=ortho_frame(root,hand.u);
    let digit=|i:usize,r:f64|{
        let tangent=thumb[i+1].sub(thumb[i.saturating_sub(1)]).norm();
        let (x,y)=transport(root,tangent,across);
        make_ring::<5>(thumb[i],x,y,r,r*1.10,0.04)
    };
    let thumb_rings=[digit(0,0.015),digit(1,0.017),digit(2,0.013)];
    let thumb_rings=thumb_rings.each_ref();
    // The thumb's own frame tracks hand.u, with faces 4 and 0
    // straddling the back of the thumb on either hand.
    let thumb_panel=|band:usize,i:usize|match (band,i) {
        (0,0|4)=>(Fabric::Rubber,tint(pal.jacket_main,0.48)),
        (1,0|4)=>(Fabric::Rubber,[0.069,0.077,0.090]),
        _=>(Fabric::Palm,if band==0 {LEATHER}else{SUEDE}),
    };
    surface::fitted(m,thumb_rings,[0.,0.43,TIP_RIM],thumb_panel);
    tip(m,&thumb_rings,thumb[3],|i|thumb_panel(1,i));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point([x,y,z]:[f32;3])->P {P(f64::from(x),f64::from(y),f64::from(z))}

    fn check_finishes(m:&Mesh,up:P) {
        let vs=m.streams()[0];
        let check=|start:usize,len:usize,tag:u8|{
            for &[_,_,[_,g,v]] in &vs[start..start+len] {
                assert_eq!(g as u8,tag);
                assert!(g.fract()<=0.5 && (0.0..=1.0).contains(&v));
            }
        };
        check(0,48,21);
        // Recover the palm side from the emitted heel, independent of
        // the transported sleeve axes. The same panel wraps over the tip.
        let heel=|i:usize|point(vs[96+i*6][0]);
        let centre=(0..8).map(heel).fold(P(0.,0.,0.),P::add).mul(0.125);
        for i in 0..8 {
            let back=heel(i).lerp(heel((i+1)%8),0.5).sub(centre).dot(up);
            let tag=vs[96+i*6][2][1] as u8;
            assert!(matches!(tag,21|22));
            if back.abs()>1e-5 {assert_eq!(tag,if back<0. {22}else{21})}
            if back < -0.019 {
                let [r,g,b]=study::pigment(vs[96+i*6][2]);
                assert!(r>g && g>b && r>0.2);
            }
            for band in 1..=3 {check(band*48+i*6,6,tag)}
            check(192+i*3,3,tag);
        }
        for i in 0..5 {
            let tag=if matches!(i,0|4) {21}else{22};
            check(216+i*6,6,tag);
            check(246+i*6,6,tag);
            check(276+i*3,3,tag);
        }
    }

    #[test]
    fn the_open_glove_rolls_closed_without_a_step_at_the_wrist() {
        for second in [false,true] {
            let r=Rider::new(Sport::Board,0.,0.,0.);
            let pose=compute_pose(&r,second,[0.,-0.28],0.,Motion::default());
            let pal=palette(second);
            for si in 0..2 {
                let hand=pose.hand[si];
                let basis=pose.hand_b[si];
                let mut sleeve=Mesh::default();
                let cuff=draw_sleeve(&mut sleeve,&pose,&pal,si);
                let arm=sleeve.streams()[0];
                assert!(arm[arm.len()-96..].iter().all(|v|v[2][1] as u8==9));
                let mut last:Option<Vec<P>>=None;
                for step in 0..=32 {
                    let wrap=step as f64/32.;
                    let mut m=Mesh::default();
                    draw(&mut m,&pose,&pal,si,cuff,wrap);
                    let vs=m.streams()[0];
                    assert_eq!(vs.len(),291);
                    for (i,rim) in cuff.ring.iter().enumerate() {
                        assert_eq!(vs[i*6][0],rim.v().to_f32());
                    }
                    for &[v,n,_] in vs {
                        assert!((point(n).len()-1.).abs()<1e-5);
                        assert!(point(v).sub(hand).len()<0.15);
                    }
                    let points:Vec<_>=vs.iter().map(|v|point(v[0])).collect();
                    if let Some(prev)=&last {
                        for (&a,&b) in points.iter().zip(prev) {
                            assert!(a.sub(b).len()<0.010,"glove jump on hand {si} at {step}");
                        }
                    }
                    // The last vertex of each fan is the centre of its pad.
                    let thumb=points.last().unwrap().sub(hand);
                    let fingers=points[72*3-1].sub(hand);
                    let side=if si==0 {-1.}else{1.};
                    let rolled=basis.rot_f(side*wrap*PI*0.5);
                    check_finishes(&m,rolled.u);
                    let across=rolled.r;
                    assert!(thumb.dot(across)*side<0.);
                    if step==0 {
                        assert!(thumb.dot(across).abs()>0.05 && fingers.dot(basis.f)>0.135);
                    }
                    if step==32 {
                        assert!(thumb.sub(fingers).len()<0.010);
                        assert!((0.045..0.06).contains(&fingers.dot(basis.f)));
                    }
                    last=Some(points);
                }
            }
        }
    }

    #[test]
    fn a_bent_grip_has_no_collapsed_panels_or_open_fingertips() {
        for sport in [Sport::Ski,Sport::Wing,Sport::Board] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.grounded=false;
            r.vz=19.;
            r.y+=10.;
            if sport==Sport::Wing {r.wing=1.;}
            for grip in [Grip::Front,Grip::Standard,Grip::Back] {
                let motion=Motion{reach:1.,grip,press:0.9,pull:0.8,toggle:-0.6,..Default::default()};
                let pose=compute_pose(&r,false,[0.,-0.3],0.,motion);
                for si in 0..2 {
                    let pal=palette(false);
                    let cuff=draw_sleeve(&mut Mesh::default(),&pose,&pal,si);
                    let mut m=Mesh::default();
                    draw(&mut m,&pose,&pal,si,cuff,1.);
                    let (triangles,rest)=m.streams()[0].as_chunks::<3>();
                    assert!(rest.is_empty());
                    for [a,b,c] in triangles {
                        let base=point(a[0]);
                        assert!(point(b[0]).sub(base).cross(point(c[0]).sub(base)).len()>1e-6);
                    }
                    for fan in [&triangles[64..72],&triangles[92..97]] {
                        for (i,triangle) in fan.iter().enumerate() {
                            assert_eq!(triangle[2][0],fan[0][2][0]);
                            assert_eq!(&triangle[1][..2],&fan[(i+1)%fan.len()][0][..2]);
                        }
                    }
                }
            }
        }
    }
}
