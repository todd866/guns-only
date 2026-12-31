//! Share a tangent frame across adjacent cloth panels, including at
//! colour changes. Flat caps, metal and binding hardware keep hard edges.
use super::*;

// Ring order can follow either the spine or the limbs. Decide outward
// relative to this section rather than assuming one winding throughout.
pub(super) fn station<const N:usize>(rings:&[&[P;N]],row:usize)->[(V3,V3);N] {
    let ring=rings[row];
    let centre=ring.iter().copied().fold(P(0.,0.,0.),P::add).mul(1./N as f64);
    let before=rings[row.saturating_sub(1)];
    let after=rings[(row+1).min(rings.len()-1)];
    std::array::from_fn(|i|{
        let point=ring[i];
        let radial=point.sub(centre);
        let around=ring[(i+1)%N].sub(ring[(i+N-1)%N]);
        let along=after[i].sub(before[i]);
        let n=around.cross(along);
        let outward=if n.dot(radial)<0. {n.mul(-1.)}else{n};
        (point.v(),outward.v().unit_or(radial.v().unit_or(V3::UP)))
    })
}

pub(super) fn sew<const N:usize>(m:&mut Mesh,rings:&[&[P;N]],helmet:bool,mut colour:impl FnMut(usize,usize)->[f32;3]) {
    let mut a=station(rings,0);
    for band in 0..rings.len()-1 {
        let b=station(rings,band+1);
        for i in 0..N {
            let j=(i+1)%N;
            let dye=colour(band,i);
            m.outerwear([a[i],a[j],b[j]],dye,helmet);
            m.outerwear([a[i],b[j],b[i]],dye,helmet);
        }
        a=b;
    }
}

// Wrap u only at the last face. A shared position has u=0 on one seam
// edge and u=1 on the other, so stitches never run across the entire palm.
pub(super) fn fitted<const N:usize,const R:usize>(
    m:&mut Mesh,rings:[&[P;N];R],v:[f32;R],cut:impl FnMut(usize,usize)->(Fabric,[f32;3]),
) {
    panels(m,&rings,&v,false,cut);
}

// A fingertip closes to a single point. Include it in the last tangent
// without emitting a collapsed quad, then share that row with the cap.
pub(super) fn fingertip<const N:usize>(
    m:&mut Mesh,rings:[&[P;N];4],v:[f32;4],tip:P,cut:impl FnMut(usize,usize)->(Fabric,[f32;3]),
)->[(V3,V3);N] {
    let [a,b,c,d]=rings;
    panels(m,&[a,b,c,d,&[tip;N]],&v,false,cut)
}

// Reflect the printed pattern at the same time as the cloth. Reversing
// the order of the geometry here would put the cuff out of step with the hand.
pub(super) fn panels<const N:usize>(
    m:&mut Mesh,rings:&[&[P;N]],v:&[f32],mirror:bool,mut cut:impl FnMut(usize,usize)->(Fabric,[f32;3]),
)->[(V3,V3);N] {
    let mut a=station(rings,0);
    for row in 1..v.len() {
        let b=station(rings,row);
        for i in 0..N {
            let pair=|k:usize| {
                let (p,n)=a[k%N];
                let (q,o)=b[k%N];
                let u=if mirror {N-k}else{k} as f32/N as f32;
                ((p,n,[u,v[row-1]]),(q,o,[u,v[row]]))
            };
            let (p,q)=pair(i);
            let (r,s)=pair(i+1);
            let (kind,dye)=cut(row-1,i);
            m.tailored([p,r,s],dye,kind);
            m.tailored([p,s,q],dye,kind);
        }
        a=b;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_panel_wraps_without_interpolating_across_the_glove() {
        let ring=|y|make_ring::<10>(P(0.,y,0.),P(1.,0.,0.),P(0.,0.,1.),0.052,0.055,0.);
        let (a,b,c)=(ring(-0.03),ring(0.),ring(0.04));
        let mut m=Mesh::default();
        fitted(&mut m,[&a,&b,&c],[0.,0.42,1.],|_,_|(Fabric::Knuckle,[0.034;3]));
        let vertices=m.streams()[0];
        assert_eq!(vertices.len(),120);
        for band in vertices.as_chunks::<60>().0 {
            for (i,panel) in band.as_chunks::<6>().0.iter().enumerate() {
                let end=panel[1];
                let next=band[(i+1)%10*6];
                assert_eq!(&end[..2],&next[..2]);
                let u=|colour:[f32;3]|colour[1].fract()*2.;
                assert!((u(end[2])-u(panel[0][2])-0.1).abs()<2e-6);
                assert_eq!(u(end[2])-u(next[2]),if i==9 {1.}else{0.});
            }
        }
    }

    #[test]
    fn a_two_colour_seam_shares_light_and_keeps_the_dyes_separate() {
        let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)}.rot_u(1.2).rot_f(0.8);
        for long in [b.f,b.f.mul(-1.)] {
            let r=|t:f64|make_ring::<8>(b.u.mul(t),b.r,long,0.18-t*0.12,0.12,0.05);
            let (a,c,e)=(r(0.),r(0.2),r(0.34));
            let rings=[&a,&c,&e];
            let verts=station(&rings,1);
            for (i,(p,n)) in verts.into_iter().enumerate() {
                assert!((n.length()-1.).abs()<1e-8);
                assert!(n.dot(p-b.u.mul(0.2).v())>0.09);
                assert!(n.dot(verts[(i+1)%8].1)>0.32);
            }
            for hard in [false,true] {
                let mut m=Mesh::default();
                sew(&mut m,&rings,hard,|row,i|[row as f32,0.25,i as f32/8.]);
                let triangles=m.streams()[0];
                assert_eq!(triangles.len(),96);
                for i in 0..8 {
                    let j=(i+1)%8;
                    let a=triangles[i*6+2];
                    let b=triangles[j*6+48];
                    assert_eq!(&a[..2],&b[..2]);
                    assert_ne!(a[2],b[2]);
                    assert_eq!(a[2][1],if hard {6.25}else{4.25});
                }
            }
        }
    }
}
