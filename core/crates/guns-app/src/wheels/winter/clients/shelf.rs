//! A snow lip over broken beds of slate. The two flanks and end share
//! columns around both corners, so the cutaway never sees inside the hill.
use super::*;
use guns_core::math::smoothstep;

const WIDTH:f64=2.6;
const SNOW:[f32;3]=[0.90,0.94,1.];

fn top(edge:V3,x:f64,z:f64)->V3 {
    v3(x,height(x,z)+rise(edge,x,z)+0.006,z)
}

fn rand(column:usize,band:usize)->f64 {
    let mut s=(column as u32+83*band as u32).wrapping_mul(0x7feb352d);
    s=(s^(s>>16)).wrapping_mul(0x846ca68b);
    f64::from(s^(s>>16))/4294967296.
}

// Along the sides the cornice rolls away from the track. At the end
// keep the top flush with take-off, tucking the dark rock underneath it.
fn column(edge:V3,i:usize)->[V3;8] {
    let side=if i<=16 {-1.}else if i>=20 {1.}else{0.};
    let d=i.min(36-i).min(16) as f64;
    let x=edge.x+if side==0. {(i as f64-18.)*WIDTH/2.}else{side*WIDTH};
    let p=top(edge,x,edge.z+d-16.);
    let depth=p.y-height(p.x,p.z);
    let out=v3(side,0.,if d==16. {0.42}else{0.});
    let along=v3(out.z,0.,-side);
    let size=smoothstep(d,0.,7.);
    let block=rand(i,0);
    let joint=rand(i,1)-0.5;
    let cap=(0.28+0.27*rand(i,2))*size;
    let bed=(depth-cap).max(0.);
    let point=|reach:f64,lower:f64,slip:f64|p+out*reach-V3::UP*lower+along*(slip*size);
    [
        p,
        point(0.19+0.09*block,0.075*size+0.014,0.08*joint),
        point(0.36+0.10*block,cap*0.72+0.07,0.16*joint),
        point(0.15+0.12*block,cap+0.08,0.14*joint),
        point(0.10+0.43*block,cap+bed*(0.32+0.13*joint)+0.09,0.19*joint+0.14),
        point(0.04+0.29*block,cap+bed*(0.37+0.13*joint)+0.11,0.18*joint+0.14),
        point(0.18+0.49*rand(i,3),cap+bed*(0.68+0.15*joint)+0.12,0.23*joint-0.11),
        point(0.62+0.21*rand(i,4),depth+0.48,0.09*joint),
    ]
}

pub(in super::super) fn outcrop(m:&mut Mesh,edge:V3) {
    if !m.in_view_or_shadow(edge+v3(0.,2.,-8.),14.) {return}
    let row=|d:usize|[-WIDTH,0.,WIDTH].map(|x|top(edge,edge.x+x,edge.z+d as f64-16.));
    let mut prev=row(0);
    for d in 1..=16 {
        let next=row(d);
        for k in 0..2 {
            m.tri(prev[k],next[k],prev[k+1],SNOW);
            // Match all four stations of the front face on the final metre.
            if d==16 {
                let mut p=next[k];
                for j in 1..=2 {
                    let q=column(edge,16+2*k+j)[0];
                    m.tri(p,q,prev[k+1],SNOW);
                    p=q;
                }
            }else{m.tri(next[k],next[k+1],prev[k+1],SNOW);}
        }
        prev=next;
    }
    let mut a=column(edge,0);
    for i in 1..=36 {
        let b=column(edge,i);
        for j in 0..7 {
            let face=rand(i,j+6) as f32;
            let col=match j {
                0=>SNOW,
                1=>[0.76,0.85,0.97],
                2=>[0.48,0.62,0.81],
                4 if face>0.63=>[0.54,0.66,0.76],
                4=>[0.064,0.071,0.087],
                6=>[0.70,0.79,0.91],
                _=>[0.118+0.15*face,0.125+0.11*face,0.155+0.09*face],
            };
            let tint=if j<3 {1.}else{0.68+0.46*face};
            m.tri(a[j],b[j],a[j+1],col);
            m.tri(a[j+1],b[j],b[j+1],col.map(|v|v*tint));
        }
        a=b;
    }
}

#[test]
fn snow_cap_meets_the_ski_line_and_both_corners_are_closed() {
    for (i,&(_,_,start)) in RUNS.iter().enumerate() {
        let z=start+0.87*(ENDS[i]-start);
        let x=line(i,z)+5.;
        let edge=v3(x,height(x,z),z);
        let mut m=Mesh::default();
        outcrop(&mut m,edge);
        let [solid,veil]=m.streams();
        assert!(solid.len()<1800 && veil.is_empty());
        let (triangles,remaining)=solid.as_chunks::<3>();
        assert!(remaining.is_empty());
        assert_eq!(triangles.len(),66+36*14);
        for (index,triangle) in triangles.iter().enumerate() {
            let [a,b,c]=[0,1,2].map(|k|{
                let [x,y,z]=triangle[k][0];
                v3(x.into(),y.into(),z.into())
            });
            let n=(b-a).cross(c-a);
            assert!(n.length_sq()>1e-12);
            if index<66 {assert!(n.y>0.);}
            for (point,vertex) in [a,b,c].into_iter().zip(triangle) {
                assert!((point.x-edge.x).abs()<3.6);
                assert!((edge.z-16.2..edge.z+0.6).contains(&point.z));
                let h=point.y-height(point.x,point.z);
                assert!((-2.0..5.0).contains(&h),"edge {i} height {h}");
                let [x,y,z]=vertex[1];
                let normal=v3(x.into(),y.into(),z.into());
                assert!((normal.length_sq()-1.).abs()<1e-5 && n.dot(normal)>0.);
            }
        }
        for d in 0..=16 {
            let along=z-16.+f64::from(d);
            let p=top(edge,x,along);
            assert!((p.y-height(x,along)-rise(edge,x,along)).abs()<0.01);
            assert_eq!(column(edge,d as usize)[0],top(edge,x-WIDTH,along));
            assert_eq!(column(edge,36-d as usize)[0],top(edge,x+WIDTH,along));
        }
    }
}
