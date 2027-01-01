//! Beyond the runs, shorter clumps overlap the last individually shaded
//! spruces. These spires are static, outside the instance stream and atlas.
use super::{Mesh,V3,cos,sin,smoothstep,v3,woods};

pub(super) fn plant(m:&mut Mesh,xs:&[f64],zs:&[f64],rows:&[Vec<V3>]) {
    for j in 2..20 {
        for i in -10..12 {
            let mut seed=((j*22+i+10) as u32).wrapping_mul(0x9e37_79b9);
            let mut rand=|| {
                seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
                f64::from(seed)/4294967296.
            };
            for _ in 0..22 {
                let x=(f64::from(i)+rand())*256.;
                let z=(f64::from(j)+rand())*256.;
                let edge=((x-255.).abs()-1110.).max(z-2952.);
                // Thin whole families outwards, then shorten the outer shoots.
                let far=smoothstep(edge,360.,1840.);
                if rand()>smoothstep(edge,-90.,86.)*(1.-far) {continue}
                let drift=sin(x*0.014-z*0.009)+0.67*cos(z*0.021+x*0.007);
                let stock=smoothstep(drift,-1.4,1.);
                let age=(11.+8.*rand()+5.*stock)*(1.-0.32*far);
                let axis=rand()*std::f64::consts::TAU;
                let (a,b)=(cos(axis),sin(axis));
                for _ in 0..(3.+10.*stock) as usize {
                    let (u,v)=(rand()*2.-1.,rand()*2.-1.);
                    let px=x+u*52.*a-v*22.*b;
                    let pz=z+u*52.*b+v*22.*a;
                    if pz<610. || woods::open(px,pz) {continue}
                    let (y,grade)=woods::ground(px,pz,xs,zs,rows);
                    let high=smoothstep(y+grade*48.,326.,470.);
                    if !(6.0..470.).contains(&y) || grade.abs()>0.83 || rand()<high {continue}
                    let h=age*(1.-0.32*u.abs())*(0.74+0.45*rand())*(1.-0.38*high);
                    let r=h*(0.20+0.11*rand());
                    let tip=v3(px+r*(rand()-0.46)*0.42,y+h,pz);
                    let yaw=std::f64::consts::TAU*rand();
                    let rim=|angle:f64|v3(px+cos(angle)*r,y-r,pz+sin(angle)*r);
                    let snow=(0.19+0.67*rand()) as f32*(1.-0.44*far as f32);
                    // Keep the three face draws in the seeded sequence.
                    let caps=[rand(),rand(),rand()];
                    if super::super::village::under_eaves(px,pz,r) {continue}
                    let mut last=rim(yaw);
                    for (k,light) in (1..=3).zip(caps) {
                        let next=rim(yaw+f64::from(k)*(std::f64::consts::TAU/3.));
                        let cap=snow*(0.27+0.73*light as f32);
                        let frost=|t:f32|[0.016+t*0.83,-0.048-t*0.91,0.057+t];
                        m.tinted_tri([last,tip,next],[frost(0.),frost(cap),frost(0.14*cap)]);
                        last=next;
                    }
                }
            }
            m.finish_tile();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(y:f64)->Mesh {
        let axis=[-10000.,10000.];
        let row=axis.map(|z|axis.map(|x|v3(x,y,z)).to_vec());
        let mut mesh=Mesh::default();
        plant(&mut mesh,&axis,&axis,&row);
        mesh
    }

    #[test]
    fn outer_stands_overlap_the_inner_trees_and_stop_above_water() {
        assert!(sample(0.).streams()[0].is_empty());
        assert!(sample(600.).streams()[0].is_empty());
        let plain=sample(75.);
        let crowns=plain.streams()[0];
        assert_eq!(crowns,sample(75.).streams()[0]);
        assert!(crowns.len()>9000 && crowns.len()<9*36000);
        let mut bands=[0;3];
        let (trees,remaining)=crowns.as_chunks::<9>();
        assert!(remaining.is_empty());
        for tree in trees {
            let [x,y,z]=tree[1][0];
            assert!(y>75. && tree[0][0][1]<75.);
            assert!(tree[1][2][0]>tree[0][2][0]);
            assert_eq!(tree[1][0],tree[4][0]);
            assert_eq!(tree[1][0],tree[7][0]);
            let edge=((x-255.).abs()-1110.).max(z-2952.);
            assert!(edge> -155. && edge<1905.);
            bands[usize::from(edge>0.)+usize::from(edge>1000.)]+=1;
        }
        assert!(bands.into_iter().all(|n|n>0));
    }
}
