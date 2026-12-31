//! A downhill time trial. The centreline bends south over the shoulder,
//! crosses the old tow lane, then straightens over the last park lip.
use super::super::*;
use super::{FINISH,LAND_FROM,LAND_TO,LANE_HALF};
use guns_core::math::{PI,TAU,cos,sin_cos};
use super::super::skyline::{X,START};

// World x, clearance over the snow, downhill z, clear inside radius.
// Only gate() resolves the height, for both the flight and the picture.
pub(in super::super) const GATES:[[f64;4];11]=[
    [-197.,39.,300.,17.],[-228.,38.,500.,16.],[-235.,37.,700.,16.],
    [-189.,34.,900.,15.],[-172.,32.,1080.,15.],[-209.,34.,1280.,15.],
    [-235.,33.,1480.,15.],[-217.,31.,1660.,14.],[-184.,30.,1840.,14.],
    [-193.,24.,2010.,14.],[X,22.,2180.,13.],
];

pub(in super::super) fn gate(i:usize)->[f64;4] {
    let [x,h,z,r]=GATES[i];
    [x,height(x,z)+h,z,r]
}

type Dye=[f32;3];
const INK:Dye=[0.012,0.032,0.068];
const SNOW:Dye=[0.94,0.97,1.];
const EMBER:Dye=[1.,0.143,0.014];
const ICE:Dye=[0.015,0.42,0.61];
const STEEL:Dye=[0.16,0.235,0.29];

fn panel(m:&mut Mesh,[a,b,c,d]:[V3;4],colour:Dye) {
    m.tri(a,b,c,colour);
    m.tri(a,c,d,colour);
}

fn rod(m:&mut Mesh,a:V3,b:V3,r:f64,dye:Dye) {
    let dir=(b-a).unit_or(V3::UP);
    let x=dir.cross(V3::FORWARD).unit_or(V3::RIGHT)*r;
    let y=dir.cross(x);
    let section=[x,y,-x,-y];
    for i in 0..4 {
        let (u,v)=(section[i],section[(i+1)%4]);
        panel(m,[a+u,a+v,b+v,b+u],dye);
    }
}

// The arrows sit on rigid vanes bolted to the two side stays. Leave
// the entire scored aperture open, including on the smaller last ring.
fn vane(m:&mut Mesh,centre:V3,r:f64,side:f64,colour:Dye) {
    let at=|s:f64,h:f64,d:f64|centre+v3(side*(r+s),h,0.10*s-d);
    let mut panel_at=|mut points:[V3;4],dye|{
        if side>0. {points.reverse();}
        panel(m,points,dye);
    };
    panel_at([at(0.94,-1.96,0.),at(5.55,-1.44,0.),at(5.55,1.44,0.),at(0.94,1.96,0.)],INK);
    for offset in [1.32,3.18] {
        let p=|x,h|at(x+offset,h,0.038);
        for sign in [-1_f64,1.] {
            let mut points=[p(0.,0.),p(0.81,0.),p(1.97,1.31*sign),p(1.16,1.31*sign)];
            if sign<0. {points.reverse();}
            panel_at(points,if offset<2. {SNOW}else{colour});
        }
    }
}

fn hoop(m:&mut Mesh,centre:V3,r:f64,colour:Dye,near:bool) {
    // Both resolutions share the same stripe boundaries. The flat
    // chords, not the vertices, are tangent to the scoring circle.
    let sides=if near {64}else{32};
    let stride=if near {1}else{2};
    let inner=r/cos(PI/f64::from(sides));
    let tube:[_;8]=std::array::from_fn(|j|sin_cos(TAU*j as f64/8.));
    let section=|i:i32| {
        let (s,c)=sin_cos(TAU*f64::from(i%sides)/f64::from(sides));
        let radial=v3(c,s,0.);
        let origin=centre+radial*(inner+0.57);
        tube.map(|(a,b)|{
            let normal=radial*b+V3::FORWARD*a;
            (origin+normal*0.57,normal)
        })
    };
    let mut prev=section(0);
    for i in 0..sides {
        let row=section(i+1);
        let stripe=(i*64/sides)%16;
        for j in (0..8).step_by(stride) {
            let k=(j+stride)%8;
            let dye=if stripe<=1 {SNOW}
                else if j==4 || (near && j==3) {INK}
                else {colour};
            m.outerwear([prev[j],row[j],row[k]],dye,false);
            m.outerwear([prev[j],row[k],prev[k]],dye,false);
        }
        prev=row;
    }
    for sign in [-1_f64,1.] {
        let root=centre+V3::RIGHT*(sign*(r+0.89));
        let x=root.x+sign*3.2;
        let foot=v3(x,hill::sheet(x,root.z)-0.12,root.z);
        rod(m,foot,root,0.063,INK);
        rod(m,foot,foot+V3::UP*2.15,0.23,colour);
        vane(m,centre,r,sign,colour);
    }
}

fn launch(m:&mut Mesh) {
    let y=skyline::deck_height();
    let p=|x,h,z|v3(X+x,y+h,START+z);
    let stripe=|m:&mut Mesh,l,r,z,end,h,dye|{
        panel(m,[p(l,h,z),p(l,h,end),p(r,h,end),p(r,h,z)],dye);
    };
    stripe(m,-4.2,4.2,-16.,0.,0.,INK);
    stripe(m,-4.2,4.2,-0.44,0.,0.012,EMBER);
    panel(m,[p(-4.2,-0.47,0.),p(4.2,-0.47,0.),p(4.2,0.,0.),p(-4.2,0.,0.)],STEEL);
    for sign in [-1_f64,1.] {
        let x=sign*4.2;
        stripe(m,x.min(x*0.908),x.max(x*0.908),-16.,-0.44,0.012,SNOW);
        let mut skirt=[p(x,0.,0.),p(x,0.,-16.),p(x,-0.47,-16.),p(x,-0.47,0.)];
        if sign>0. {skirt.reverse();}
        panel(m,skirt,STEEL);
        for z in [-12.,-8.,-4.,-0.3] {
            let a=p(x,0.,z);
            let foot=v3(a.x,hill::sheet(a.x,a.z).min(y-0.5)-0.2,a.z);
            rod(m,foot,p(x,1.,z),0.095,STEEL);
        }
        rod(m,p(x,1.,-12.),p(x,1.,-0.3),0.067,EMBER);
        for z in [-6.6,-4.5,-2.4] {
            let mut arrow=[p(0.,0.016,z),p(0.,0.016,z+0.48),p(sign*1.2,0.016,z-0.54),p(sign*1.2,0.016,z-1.02)];
            if sign<0. {arrow.reverse();}
            panel(m,arrow,SNOW);
        }
    }
}

fn runout(m:&mut Mesh,z:f64) {
    // Lay dye on the rendered snow triangles. Short strips follow the
    // roll into the village without cutting into the ground.
    let mut patch=hill::Patch::default();
    let mut snow=|dx:f64,station:f64|{
        let x=X+dx;
        v3(x,patch.sample(x,station).0+0.044,station)
    };
    for sign in [-1_f64,1.] {
        let edge=sign*LANE_HALF;
        let strips=((LAND_TO-LAND_FROM)/3.).ceil() as u32;
        for j in 0..strips {
            let t=LAND_FROM+f64::from(j)*3.;
            let end=(t+3.).min(LAND_TO);
            if t+34.<z {continue}
            let (l,r)=(edge.min(edge+sign*0.63),edge.max(edge+sign*0.63));
            panel(m,[snow(l,t),snow(l,end),snow(r,end),snow(r,t)],if j.is_multiple_of(5) {EMBER}else{ICE});
        }
        for t in [LAND_FROM,LAND_TO,FINISH] {
            if t+34.<z {continue}
            let finish=t==FINISH;
            let a=snow(if finish {14.*sign}else{edge},t);
            let span=if finish {5.8}else{2.5};
            rod(m,a-V3::UP*0.18,a+V3::UP*span,0.104,INK);
            let outer=a+v3(sign*1.55,0.,0.24);
            for k in 0..4 {
                let up=V3::UP*(span-f64::from(k)*span*0.18);
                let down=up-V3::UP*(span*0.18);
                let mut cloth=[a+down,outer+down,outer+up,a+up];
                if sign>0. {cloth.reverse();}
                panel(m,cloth,if k==1 {SNOW}else if finish {INK}else{EMBER});
            }
        }
    }
    // The checkerboard belongs to the terrain shader. A second sheet
    // of dye here would hide skis and throw a shadow across the snow.
}

pub(in super::super) fn draw(m:&mut Mesh,z:f64,next:usize) {
    if z<165. {launch(m);}
    for (i,&[x,_,at,_]) in GATES.iter().enumerate() {
        let dz=at-z;
        if !(-48.0..=455.).contains(&dz) {continue}
        let [_,y,_,r]=gate(i);
        let centre=v3(x,y,at);
        if !m.in_view_or_shadow(centre,r+6.) {continue}
        let colour=if i==next {EMBER}else if i<next {INK}else{ICE};
        hoop(m,centre,r,colour,dz<105.);
    }
    if (1810.0..=2460.).contains(&z) {runout(m,z);}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_wing_clears_the_lifts_and_lodges_on_either_stripe() {
        let mut mesh=Mesh::default();
        village::infrastructure(&mut mesh,height);
        // A panel reaches 1.84 m from centre. Reserve 3 m on every
        // side for bank, yaw, the skis and the width of the dye.
        // Project the full triangles. A wire can cross the strip with
        // both endpoints outside it, and a roof can overhang its posts.
        let margin=3.;
        let mut gap=f64::INFINITY;
        for face in mesh.streams()[0].as_chunks::<3>().0 {
            let bounds=|axis:usize|face.iter().map(|v|f64::from(v[0][axis]))
                .fold((f64::INFINITY,f64::NEG_INFINITY),|(a,b),n|(a.min(n),b.max(n)));
            let (near,far)=bounds(2);
            if far<LAND_FROM-margin || near>FINISH+margin {continue}
            let (left,right)=bounds(0);
            gap=gap.min((left-X).max(X-right)-LANE_HALF);
        }
        println!("Nearest fixed structure {gap:.2} m beyond the blue line");
        assert!(gap.is_finite() && gap>=margin,"nearest structure {gap:.2} m outside the stripe");
    }

    #[test]
    fn the_line_clears_the_ridge_and_last_lip() {
        let mut previous=v3(X,skyline::deck_height(),START);
        for i in 0..GATES.len() {
            let [x,y,z,r]=gate(i);
            let centre=v3(x,y,z);
            let d=centre-previous;
            assert!((160.0..=210.).contains(&d.z));
            assert!(d.y<0. && d.y> -0.56*d.z && d.x.abs()<0.25*d.z);
            for j in 0..64 {
                let (a,b)=sin_cos(TAU*f64::from(j)/64.);
                let p=centre+v3(a,b,0.)*(r+1.25);
                assert!(p.y>hill::sheet(p.x,p.z)+6.,"ring {i} too low");
            }
            for j in 0..=100 {
                let p=previous.lerp(centre,f64::from(j)*0.01);
                let minimum=if i==0 {2.}else{16.};
                assert!(p.y>height(p.x,p.z)+minimum,"leg {i} at {}",p.z);
            }
            previous=centre;
        }
        assert_eq!(previous.x,X);
        assert_eq!(previous.z,2180.);
        assert!(previous.z>hill::JUMPS[3]);
        assert!((previous.y-height(X,2340.))/(2340.-previous.z)<0.30);
    }

    #[test]
    fn the_active_gate_moves_without_changing_its_aperture() {
        let [x,y,z,r]=gate(0);
        let mut race=Mesh::default();
        let mut passed=Mesh::default();
        draw(&mut race,z-40.,0);
        draw(&mut passed,z-40.,1);
        let highlight=|m:&Mesh|m.streams()[0].iter().find(|v|v[2][0]==EMBER[0]).unwrap()[0][2];
        assert!((f64::from(highlight(&race))-z).abs()<0.6);
        assert!((f64::from(highlight(&passed))-gate(1)[2]).abs()<0.6);
        assert_eq!(race.streams()[0].len(),passed.streams()[0].len());
        for (v,w) in race.streams()[0].iter().zip(passed.streams()[0]) {
            assert_eq!(v[0],w[0]);
            assert_eq!(v[1],w[1]);
            if (f64::from(v[0][2])-z).abs()>0.6 {continue}
            let dx=f64::from(v[0][0])-x;
            let dy=f64::from(v[0][1])-y;
            assert!(dx*dx+dy*dy>r*r-0.001);
        }
        for s in (120..=2450).step_by(10) {
            let mut m=Mesh::default();
            draw(&mut m,f64::from(s),0);
            let v=m.streams()[0];
            assert!(v.len()<3*2400 && !v.is_empty(),"{} triangles at {s}",v.len()/3);
            assert!(v.iter().flatten().flatten().all(|c|c.is_finite()));
        }
    }
}
