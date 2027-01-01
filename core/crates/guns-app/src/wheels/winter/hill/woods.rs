//! Only the visible slope owns spruce. Root, crown shade and cast shadow
//! share one site on the same triangle, including the join to the valley.
use super::{Mesh,V3,LIFTS,christmas_runout,cos,distance,sin,smoothstep,v3};

const SIDE:usize=1024;
const PITCH:f64=2.5;
const X0:f64=-1024.;
const Z0:f64=512.;

pub(super) fn open(x:f64,z:f64)->bool {
    distance(x,z)<29. || christmas_runout(x,z) || LIFTS.iter().any(|&(_,[a,b],[c,d])| {
        let (u,v)=(c-a,d-b);
        let t=(((x-a)*u+(z-b)*v)/(u*u+v*v)).clamp(0.,1.);
        let (dx,dz)=(x-a-t*u,z-b-t*v);
        dx*dx+dz*dz<16.*16.
    })
}

// Interpolate the same diagonal as Mesh::slope_tile. Resolve the grade
// along the shadow on this face rather than using a fixed length.
pub(super) fn ground(x:f64,z:f64,xs:&[f64],zs:&[f64],rows:&[Vec<V3>])->(f64,f64) {
    let i=xs.partition_point(|&t|t<x)-1;
    let j=zs.partition_point(|&t|t<z)-1;
    let dx=xs[i+1]-xs[i];
    let dz=zs[j+1]-zs[j];
    let u=(x-xs[i])/dx;
    let v=(z-zs[j])/dz;
    let a=rows[j][i].y;
    let b=rows[j+1][i+1].y;
    let (rise,fall)=if u<v {
        let c=rows[j+1][i].y;
        (b-c,c-a)
    }else{
        let c=rows[j][i+1].y;
        (c-a,b-c)
    };
    (a+rise*u+fall*v,0.937*rise/dx-0.349*fall/dz)
}

// The red channel collects the loss of skylight around the rooted stand.
// Green is the silhouette projected along the low sun. Combine transmission
// so two crossing shadows cannot drive the snow below its ambient floor.
fn shade(map:&mut [u8],p:V3,h:f64,r:f64,grade:f64) {
    let (u,v)=((p.x-X0)/PITCH-0.5,(p.z-Z0)/PITCH-0.5);
    let reach=h/(0.483+grade).clamp(0.28,0.95);
    let spread=r*2.7+2.;
    let bounds=|q:f64,b:f64|(q+b/PITCH).round().clamp(1.,(SIDE-2) as f64) as usize;
    for j in bounds(v,-spread-0.349*reach)..=bounds(v,spread) {
        let z=(j as f64-v)*PITCH;
        for i in bounds(u,-spread)..=bounds(u,spread+0.937*reach) {
            let x=(i as f64-u)*PITCH;
            let along=x*0.937-z*0.349;
            let across=x*0.349+z*0.937;
            let well=(1.-(x*x+z*z)/(spread*spread)).max(0.);
            let t=(along/reach).clamp(0.,1.);
            let wind=r*(1.36-0.97*t)+1.5;
            let end=along-t*reach;
            let ray=(1.-(across*across+end*end)/(wind*wind)).max(0.);
            let at=(j*SIDE+i)*2;
            for (k,opacity) in [0.78*well*well,0.89*ray*(1.-0.44*t)].into_iter().enumerate() {
                let old=map[at+k];
                map[at+k]=old+((255.-f64::from(old))*opacity+0.5) as u8;
            }
        }
    }
}

// Measure sky blocked by the other trees around each well. The strongest
// crown already has its own shadow. Keeping it separate leaves a solitary
// spruce unchanged and makes the sum independent of planting order.
const GRID:usize=SIDE/2+1;
fn shelter(grid:&mut [[u8;2]],p:V3,r:f64) {
    let step=PITCH*2.;
    let (x,z)=(p.x-X0,p.z-Z0);
    let reach=10.+3.*r;
    let strength=(23.*r).min(96.);
    let bounds=|q:f64|((q-reach)/step).ceil() as usize..=(((q+reach)/step) as usize).min(GRID-1);
    for j in bounds(z) {
        let dz=j as f64*step-z;
        for i in bounds(x) {
            let dx=i as f64*step-x;
            let t=(1.-(dx*dx+dz*dz)/(reach*reach)).max(0.);
            let cover=(strength*t*t+0.5) as u8;
            let [peak,rest]=&mut grid[j*GRID+i];
            *rest=rest.saturating_add(cover.min(*peak));
            *peak=cover.max(*peak);
        }
    }
}

// Resolve the 5 m lattice at texel centres before generating the mips.
// Only attenuate the skylight still reaching the snow. Leave direct sun,
// the cleared corridors and the transparent guard around the map alone.
fn snow_floor(map:&mut [u8],grid:&[[u8;2]]) {
    for j in 1..SIDE-1 {
        let row=j/2*GRID;
        let v=1+2*(j%2);
        for i in 1..SIDE-1 {
            let k=row+i/2;
            let u=1+2*(i%2);
            let line=|a:usize|(4-u)*usize::from(grid[a][1])+u*usize::from(grid[a+1][1]);
            let sum=((4-v)*line(k)+v*line(k+GRID)+8)/16;
            if sum==0 {continue}
            let x=X0+(i as f64+0.5)*PITCH;
            let z=Z0+(j as f64+0.5)*PITCH;
            if open(x,z) {continue}
            let red=&mut map[(j*SIDE+i)*2];
            let loss=128*sum/(sum+56);
            *red+=(((255-usize::from(*red))*loss+127)/255) as u8;
        }
    }
}

pub(super) fn plant(m:&mut Mesh,xs:&[f64],zs:&[f64],rows:&[Vec<V3>]) {
    let mut field=vec![0;SIDE*SIDE*2];
    let mut grid=vec![[0;2];GRID*GRID];
    let mut seed=812u32;
    let mut rand=|| {seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);f64::from(seed)/4294967296.};
    // Patches run across the hillside. A thicket shares age and exposure,
    // with a tall centre and shorter stems fringing the clearing.
    for _ in 0..3900 {
        let x=-855.+rand()*2220.;
        let z=622.+rand()*2330.;
        let bend=sin(0.014*z+sin(0.019*x)*1.7);
        let glade=sin(x*0.022+z*0.009+1.6*bend)+0.81*bend+0.54*cos(z*0.041-x*0.026);
        let stock=smoothstep(glade,-1.35,0.75);
        if rand()>0.22+0.78*stock {continue}
        let age=9.+rand()*11.+stock*3.;
        let axis=rand()*std::f64::consts::TAU;
        for k in 0..(3.+stock*9.) as usize {
            let a=rand()*std::f64::consts::TAU;
            let radius=if k==0 {0.}else{0.20+rand()*0.80};
            let (dx,dz)=(cos(a)*radius*46.,sin(a)*radius*23.);
            let u=x+cos(axis)*dx-sin(axis)*dz;
            let v=z+sin(axis)*dx+cos(axis)*dz;
            if open(u,v) {continue}
            let (y,grade)=ground(u,v,xs,zs,rows);
            if !(4.0..485.).contains(&y) {continue}
            let fringe=smoothstep(y,330.,485.);
            if rand()<fringe*0.82 {continue}
            let h=age*(1.-radius*0.54)*(0.81+rand()*0.34)*(1.-0.36*fringe);
            // Consume the variant first. Clearing a roof must not move
            // the rest of the forest, including trunks and snow shadows.
            let variant=(rand()*1e8) as u32;
            if super::super::village::under_eaves(u,v,0.25*h) {continue}
            let p=v3(u,y,v);
            let r=super::super::forest::plant(m,p,h,variant);
            shade(&mut field,p,h,r,grade);
            shelter(&mut grid,p,r);
        }
    }
    snow_floor(&mut field,&grid);
    m.stand_shade(field);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_wells_stay_at_the_stem_and_shadows_shorten_uphill() {
        let p=v3(X0+512.5*PITCH,53.,Z0+512.5*PITCH);
        let mut field=vec![0;SIDE*SIDE*2];
        let root=(512*SIDE+512)*2;
        let tip=(509*SIDE+520)*2;
        shade(&mut field,p,14.,3.,0.47);
        assert!(field[root]>170 && field[root+1]>200);
        assert_eq!(field[tip+1],0);
        shade(&mut field,p,14.,3.,0.);
        assert!(field[root]>220 && field[tip+1]>90);
        assert_eq!(field[tip],0);
        assert_eq!(field[(515*SIDE+504)*2+1],0);
    }

    #[test]
    fn only_neighbours_shelter_the_snow_between_wells() {
        let x=X0+128.5*PITCH;
        let z=Z0+420.5*PITCH;
        let mid=(420*SIDE+128)*2;
        let [a,b]=[-11.,11.].map(|dx|v3(x+dx,74.,z));
        let mut grid=vec![[0;2];GRID*GRID];
        let mut field=vec![0;SIDE*SIDE*2];
        shade(&mut field,a,14.,3.,0.);
        shelter(&mut grid,a,3.);
        let lone=field.clone();
        snow_floor(&mut field,&grid);
        assert!(field==lone,"a lone tree gained a second shadow");

        shade(&mut field,b,14.,3.,0.);
        shelter(&mut grid,b,3.);
        assert_eq!(field[mid],0);
        let before=field.clone();
        snow_floor(&mut field,&grid);
        assert!(field[mid]>30 && field[mid]<100);
        assert!(field[mid+8*SIDE]<field[mid]);
        assert_eq!(field[mid+20*SIDE],0);
        for (old,new) in before.as_chunks::<2>().0.iter().zip(field.as_chunks::<2>().0) {
            assert!(old[0]<=new[0]);
            assert_eq!(old[1],new[1]);
        }
    }

    #[test]
    fn shelter_stops_at_cleared_lanes_and_the_map_guard() {
        let mut grid=vec![[0;2];GRID*GRID];
        let mut field=vec![0;SIDE*SIDE*2];
        let sample=|x:f64,z:f64| {
            let i=((x-X0)/PITCH) as usize;
            let j=((z-Z0)/PITCH) as usize;
            (j*SIDE+i)*2
        };
        let sites=[(-205.,2475.),(166.,2136.),(-518.,1965.),(X0,1600.),(X0+2559.,1600.)];
        for (x,z) in sites {
            for dx in [-5.,5.] {shelter(&mut grid,v3(x+dx,100.,z),3.)}
        }
        snow_floor(&mut field,&grid);
        for (x,z) in sites {assert_eq!(field[sample(x,z)],0)}
        assert!(field[sample(X0+4.,1600.)]>0);
    }

    #[test]
    fn a_crease_uses_the_two_drawn_triangles() {
        let rows=[vec![v3(0.,0.,0.),v3(2.,2.,0.)],vec![v3(0.,4.,4.),v3(2.,2.,4.)]];
        let at=|x,z|ground(x,z,&[0.,2.],&[0.,4.],&rows);
        assert_eq!(at(1.5,1.),(1.5,0.937));
        assert_eq!(at(0.5,3.),(2.5,-0.937-0.349));
        assert_eq!(at(1.,2.).0,1.);
    }

    #[test]
    fn cables_and_the_runout_stay_in_the_clear() {
        for (_,a,b) in LIFTS {
            for i in 0..=40 {
                let t=f64::from(i)/40.;
                assert!(open(a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t));
            }
        }
        assert!(open(-205.,2475.));
        assert!(open(super::super::line(0,1992.),1992.));
    }
}
