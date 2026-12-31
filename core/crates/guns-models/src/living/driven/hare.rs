//! Fjord Jackrabbit. Each corner is built facing out along X and fitted
//! to either side by rotating it about the chassis vertical.
use super::*;
use std::f32::consts::TAU;
type P = [f32;3];
const CHALK: Ink = ink([0.79,0.76,0.66],Stuff::Clearcoat);
const BLUE: Ink = ink([0.012,0.083,0.21],Stuff::Clearcoat);
const BLACK: Ink = ink([0.008,0.011,0.014],Stuff::Dull);
const ORANGE: Ink = ink([0.93,0.134,0.008],Stuff::Clearcoat);
const FRAME: Ink = ink([0.08,0.092,0.105],Stuff::Brushed);
const HUB: P = [0.765,0.4,0.];

fn mix(a:P,b:P,t:f32)->P { core::array::from_fn(|i| a[i]+(b[i]-a[i])*t) }
fn axis(a:P,b:P)->(P,P) {
    let unit = |p:P| p.map(|x| x/p.iter().map(|v|v*v).sum::<f32>().sqrt());
    let cross = |a:P,b:P| [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
    let d = unit(core::array::from_fn(|i| b[i]-a[i]));
    let u = unit(cross(d,if d[2].abs()<0.9 { [0.,0.,1.] } else { [1.,0.,0.] }));
    (u,cross(d,u))
}

pub(super) fn tube(s:&mut Solid,a:P,b:P,r:f32,paint:Ink,tip:Option<&Ink>) {
    let (u,v) = axis(a,b);
    let ring = |i:u32,p:P| {
        let (sn,cs) = (TAU*i as f32/8.).sin_cos();
        core::array::from_fn(|k| p[k]+r*(sn*u[k]+cs*v[k]))
    };
    s.skin([8,1],|i,j| ring(i,if j==0 {a} else {b}),mix(a,b,0.5),&paint);
    if let Some(cap)=tip { s.face(&(0..8).map(|i|ring(i,b)).collect::<Vec<_>>(),a,cap); }
}

// Joint 17 uses one byte per vertex for the share of the hub displacement.
// Applying it to the spring winding as well makes its pitch respond to load.
fn bind(s:&mut Solid,start:usize,a:P,b:P,ends:[f32;2]) {
    let d:P = core::array::from_fn(|i| b[i]-a[i]);
    let length2 = d.iter().map(|v| v*v).sum::<f32>();
    for v in &mut s.corners[start..] {
        let t = (0..3).map(|i| (v.at[i]-a[i])*d[i]).sum::<f32>() / length2;
        v.joint[0]=17;
        v.joint[2]=((ends[0]+(ends[1]-ends[0])*t.clamp(0.,1.))*255.).round() as u8;
    }
}

pub fn corner()->Solid {
    let mut s=Solid::default();
    let mut link=|a,b,r,ink,ends| {
        let start=s.corners.len();
        tube(&mut s,a,b,r,ink,None);
        bind(&mut s,start,a,b,ends);
    };
    for z in [-0.23,0.23] {
        link([0.316,0.346,z],[0.765,0.322,0.],0.024,FRAME,[0.,1.]);
        link([0.36,0.568,z*0.72],[0.765,0.504,0.],0.016,STEEL,[0.,1.]);
    }
    link([0.765,0.322,0.],[0.765,0.504,0.],0.038,IRON,[1.;2]);
    link([0.26,0.462,0.],HUB,0.021,STEEL,[0.,1.]);
    let (top,foot)=([0.448,1.04,0.],[0.685,0.33,0.]);
    link(top,foot,0.022,STEEL,[0.,0.82]);
    link(top,mix(top,foot,0.44),0.041,BLUE,[0.;2]);
    for t in [0.11,0.8] {
        link(mix(top,foot,t),mix(top,foot,t+0.034),0.073,FRAME,[0.82*t,0.82*(t+0.034)]);
    }
    let (u,v)=axis(top,foot);
    let start=s.corners.len();
    // Six turns with a diamond wire section.
    s.skin([48,4],|i,j| {
        let t=i as f32/48.;
        let (sn,cs)=(TAU*t*6.).sin_cos();
        let (a,b)=(TAU*j as f32/4.).sin_cos();
        let p=mix(top,foot,0.145+0.65*t+0.016*a);
        core::array::from_fn(|k| p[k]+(0.059+0.011*b)*(sn*u[k]+cs*v[k]))
    },mix(top,foot,0.5),&ORANGE);
    bind(&mut s,start,top,foot,[0.,0.82]);
    s
}

/// Wide sand casing with a bronze beadlock ring and six graphite spokes.
pub fn wheel()->Solid {
    let mut s=Solid::default();
    let point=|a:f32,r:f32,x:f32| [x,r*a.cos(),r*a.sin()];
    let ring=|i:u32,r,x| point(TAU*i as f32/32.,r,x);
    let profile=[(0.89,-0.34),(1.,-0.267),(1.,0.267),(0.936,0.34),(0.774,0.365),(0.526,0.319)];
    s.moves(Joint::Tyre);
    s.skin([32,5],|i,j| { let (r,x)=profile[j as usize];ring(i,r,x) },[0.;3],&ink([0.036,0.033,0.029],Stuff::Tread));
    s.moves(Joint::Fixed);
    let bronze=ink([0.61,0.28,0.068],Stuff::Brushed);
    s.skin([32,1],|i,j| if j==0 {ring(i,0.54,0.32)} else {ring(i,0.466,0.349)},[0.;3],&bronze);
    s.skin([32,1],|i,j| ring(i,0.466,0.349-0.244*j as f32),[1.,0.,0.],&FRAME);
    for (r,x,ink) in [(0.89,-0.34,BLACK),(0.465,0.105,STEEL),(0.17,0.339,FRAME),(0.09,0.36,ORANGE)] {
        s.face(&(0..32).map(|i|ring(i,r,x)).collect::<Vec<_>>(),[0.;3],&ink);
    }
    for (r,x,ink) in [(0.516,-0.344,FRAME),(0.398,-0.348,IRON),(0.24,-0.352,BLACK)] {
        s.face(&(0..20).map(|i|point(TAU*i as f32/20.,r,x)).collect::<Vec<_>>(),[0.;3],&ink);
    }
    for i in 0..6 {
        let a=TAU*i as f32/6.;
        s.face(&[point(a-0.32,0.13,0.328),point(a-0.15,0.47,0.32),point(a+0.14,0.47,0.32),point(a+0.32,0.13,0.328)],[0.;3],&FRAME);
    }
    for i in 0..16 {
        let a=TAU*i as f32/16.;
        let bolt=|d,r|point(a+d,r,0.351);
        s.face(&[bolt(-0.038,0.486),bolt(0.038,0.486),bolt(0.038,0.519),bolt(-0.038,0.519)],[0.;3],&STEEL);
    }
    s
}

pub fn panels()->Solid {
    let mut s=Solid::default();
    let inside=[0.,0.64,0.];
    // Broad rolled shoulders narrowing toward the skid plate.
    let stations=[(0.42,1.141,0.565),(0.65,1.165,0.551),(1.02,1.061,0.43),(1.45,0.92,0.355),(1.687,0.824,0.321)];
    both(|h| {
        let bonnet=|i:u32,j:u32| {
            let (z,y,w)=stations[i as usize];
            let (span,drop)=[(0.,0.),(0.46,0.012),(0.81,0.034),(0.96,0.071),(1.,0.115),(0.92,0.259)][j as usize];
            [h*w*span,y-drop,z]
        };
        s.skin([4,1],bonnet,inside,&BLUE);
        s.skin([4,3],|i,j|bonnet(i,j+1),inside,&PAINT);
        s.skin([4,1],|i,j|bonnet(i,j+4),inside,&CHALK);
        s.face(&(0..6).map(|j|bonnet(4,j)).chain([[0.,0.565,1.687]]).collect::<Vec<_>>(),inside,&BLUE);
        // The side sill curls in under the cockpit. A pale flash wraps the intake.
        let pod=|z:f32,y:f32,x:f32| [h*x,y,z];
        let sill=|i:u32,j:u32| {
            let (z,rise,inset)=[(-0.81,0.213,0.104),(-0.645,0.117,0.028),(-0.19,0.,0.),(0.36,0.078,0.012),(0.65,0.21,0.141)][i as usize];
            let (x,y,k)=[(0.54,0.386,0.),(0.735,0.418,0.),(0.787,0.53,0.),(0.793,0.722,0.84),(0.746,0.84,1.),(0.603,0.865,1.),(0.59,0.45,0.)][j as usize];
            pod(z,y+rise*k,x-inset)
        };
        for (start,n,ink) in [(0,2,BLUE),(2,1,CHALK),(3,2,PAINT),(5,1,BLACK)] {
            s.skin([4,n],|i,j|sill(i,start+j),inside,&ink);
        }
        for k in [0,4] { s.face(&(0..7).map(|j|sill(k,j)).collect::<Vec<_>>(),inside,&BLUE); }
        for i in 0..3 {
            let z=-0.57+i as f32*0.122;
            let stripe=|z:f32,y|pod(z,y,0.799+z*0.056+0.012);
            s.face(&[stripe(z,0.534),stripe(z+0.068,0.534),stripe(z+0.193,0.744),stripe(z+0.125,0.744)],inside,&BLUE);
        }
        // Kick rail, coilover tower and rear stay.
        tube(&mut s,pod(-0.74,0.455,0.776),pod(0.64,0.455,0.776),0.03,FRAME,None);
        for z in [1.18,-1.26] {
            tube(&mut s,pod(z,0.734,0.334),pod(z,1.044,0.448),0.035,FRAME,Some(&STEEL));
        }
        tube(&mut s,pod(-0.68,0.9,0.611),pod(-1.26,1.044,0.448),0.029,FRAME,None);
        // Twin projector lamps on the nose and smaller ones on the roof.
        for (cx,y,z,r) in [(0.239,0.835,1.788,0.084),(0.365,1.897,0.154,0.059),(0.123,1.897,0.154,0.059)] {
            let sections = if y>1.5 { 6 } else { 10 };
            let sample=|i:u32,j:u32| {
                let (sn,cs)=(TAU*i as f32/sections as f32).sin_cos();
                let (w,d)=[(0.67,-0.124),(1.,-0.021),(0.85,0.),(0.688,-0.004)][j as usize];
                [h*(cx+r*w*sn),y+r*w*cs,z+d]
            };
            let mid=[h*cx,y,z-0.055];
            s.skin([sections,2],sample,mid,&FRAME);
            s.skin([sections,1],|i,j|sample(i,j+2),mid,&STEEL);
            for j in [0,3] { s.face(&(0..sections).map(|i|sample(i,j)).collect::<Vec<_>>(),mid,if j==0 {&BLACK} else {&LAMP}); }
        }
    });
    s
}

pub fn cooler()->Solid {
    let mut s=Solid::default();
    // A short sun shield spans the rear roof hoop. Leave the front open.
    let canopy=|i:u32,j:u32| {
        let u=i as f32*0.25-1.;
        let t=j as f32;
        [0.553*u,1.899+0.035*(1.-u*u)-0.029*t,-0.639+0.494*t]
    };
    s.skin([8,1],canopy,[0.,1.45,-0.41],&PAINT);
    s.skin([8,1],|i,j| {
        let [x,y,z]=canopy(i,j);
        [x,y-0.011,z]
    },[0.,2.1,-0.41],&BLACK);
    // Slant the cooler between the rear stays. Positive depth faces the chase camera.
    let panel=|x:f32,y:f32,d:f32| [x,1.282+y*0.8+d*0.6,-1.21+y*0.6-d*0.8];
    let inside=panel(0.,0.,-0.09);
    let mut strip=|a,b,y,t,d,ink|s.face(&[panel(a,y,d),panel(b,y,d),panel(b,t,d),panel(a,t,d)],inside,&ink);
    strip(-0.456,0.456,-0.226,0.226,0.,BLACK);
    for k in 0..19 {
        let y=-0.201+k as f32*0.022;
        strip(-0.445,0.445,y,y+0.008,0.003,IRON);
    }
    for y in [-0.235,0.205] { strip(-0.49,0.49,y,y+0.03,0.018,PAINT); }
    both(|h| {
        tube(&mut s,panel(h*0.456,-0.23,0.),panel(h*0.456,0.23,0.),0.022,FRAME,None);
        let fan=|a:f32,r:f32,d:f32|panel(h*(0.222+r*a.cos()),r*a.sin(),d);
        let centre=panel(h*0.222,0.,-0.012);
        let rim=|i:u32,j:u32| {
            let (r,d)=[(0.197,0.005),(0.2,0.055),(0.181,0.063),(0.174,0.02)][j as usize];
            fan(TAU*i as f32/20.,r,d)
        };
        s.skin([20,3],rim,centre,&FRAME);
        let blades=s.corners.len();
        for k in 0..9 {
            let a=TAU*k as f32/9.;
            s.face(&[fan(a,0.035,0.035),fan(a+0.33,0.168,0.023),fan(a+0.68,0.16,0.032),fan(a+0.36,0.035,0.04)],centre,&IRON);
        }
        for v in &mut s.corners[blades..] {
            v.joint[0]=18;
            v.pivot=centre;
        }
        for (r,d,paint) in [(0.052,0.046,BLACK),(0.034,0.052,ORANGE)] {
            s.face(&(0..12).map(|i|fan(TAU*i as f32/12.,r,d)).collect::<Vec<_>>(),centre,&paint);
        }
        for i in 0..3 {
            let a=TAU*i as f32/3.;
            tube(&mut s,fan(a,0.04,0.05),fan(a,0.184,0.061),0.009,IRON,None);
        }
        for j in 0..7 {
            let y=-0.15+j as f32*0.05;
            let edge=|x,t|panel(h*x,y+t,0.074);
            s.face(&[edge(0.,0.),edge(0.444,0.),edge(0.444,0.009),edge(0.,0.009)],inside,&BLACK);
        }
        // Gussets tie the cooler frame into the cage and the header into the block.
        tube(&mut s,[0.489*h,1.14,-1.42],[0.612*h,0.84,-0.72],0.025,BLUE,None);
        for k in 0..4 {
            let z=-1.34+0.094*k as f32;
            side(&mut s,h,[0.242,0.404],[0.7,0.896],[z,z+0.029],&FRAME);
        }
        tube(&mut s,[0.54*h,1.78,-0.62],[0.,1.07,-0.81],0.021,FRAME,None);
    });
    s
}
