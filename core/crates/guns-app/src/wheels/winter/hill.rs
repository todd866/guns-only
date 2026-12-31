//! Local +x north, +z west. Same 30 m Copernicus nodes as the Alaska pack.
//! Cubic B-splines round the DEM facets before taking contact derivatives.
mod fringe;
mod relief;
mod woods;
use super::*;
use guns_core::math::{sin,cos,smoothstep,lerp};

pub(super) const PARK:usize=3;
pub(super) const RUNS:[(&str,f64,f64);5]=[
    ("CHRISTMAS",131.,1886.),("MIGHTY MITE",303.,204.),("RACE TRAIL",-22.,1505.),
    ("REFINERY PARK",-205.,1580.),("BANJO",181.,657.)
];
pub(super) const ENDS:[f64;5]=[2103.,2110.,2090.,2190.,1510.];
pub(super) const LIFTS:[(&str,[f64;2],[f64;2]);6]=[
    ("BEAR CUB QUAD",[66.,2097.],[128.,1754.]),
    ("GLACIER BOWL EXPRESS",[-104.,1292.],[290.,121.]),
    ("TED'S EXPRESS",[-156.,2255.],[-131.,956.]),
    ("AERIAL TRAM",[1126.,1510.],[204.,586.]),
    ("CHAIR 7",[1039.,1522.],[222.,1693.]),
    // Start Tanaka at the first uphill tower. Keep the other nine
    // spans on their line and the whole platform off the blue lane.
    ("TANAKA",[-245.3,2285.4],[-518.,1965.]),
];
pub(super) const LIFT:[usize;5]=[0,1,2,2,3];
pub(super) fn line(run:usize,z:f64)->f64 {
    let path:&[[f64;2]]=match run {
        0=>&[[131.,1886.],[146.,1992.],[117.,2037.],[74.,2103.]],
        1=>&[[289.,87.],[328.,123.],[303.,204.],[277.,255.],[214.,447.],[141.,645.],[162.,734.],
            [213.,852.],[129.,1010.],[67.,1093.],[-17.,1204.],[-30.,1351.],[22.,1427.],[-22.,1505.]],
        2=>&[[-22.,1505.],[-76.,1551.],[-129.,1622.],[-155.,1704.],[-123.,1906.],[-127.,1967.],[-59.,2089.]],
        PARK=>return -205.,
        _=>&[[181.,657.],[235.,706.],[350.,852.],[507.,916.],[644.,1056.],[544.,1198.],
            [711.,1305.],[775.,1401.],[812.,1525.]],
    };
    for pair in path.windows(2) {
        let [[a,b],[c,d]]=[pair[0],pair[1]];
        if z<=d {return lerp(a,c,((z-b)/(d-b)).max(0.))}
    }
    if run==1 {line(2,z)} else {path.last().unwrap()[0]}
}
pub(super) const JUMPS:[f64;4]=[1680.,1815.,1950.,2080.];
pub(super) const FACE:f64=6.;
pub(super) const BYPASS:f64=15.;
fn park(x:f64,z:f64)->f64 {
    let mut y=313.-(z-1580.)*0.342;
    let shoulder=1.-smoothstep((x+205.).abs(),FACE,BYPASS);
    for (i,lip) in JUMPS.iter().enumerate() {
        let d=z-lip;
        let size=(3.2+i as f64*0.57)*shoulder;
        let ramp=14.+i as f64*2.2;
        if (-ramp..0.).contains(&d) {y+=size*guns_core::math::sq(1.+d/ramp)}
        else if (0.0..54.).contains(&d) {y+=size*(1.-smoothstep(d,0.,54.))}
    }
    y
}
fn spline(t:f64)->[f64;4] {
    [(1.-t)*(1.-t)*(1.-t)/6.,(4.-6.*t*t+3.*t*t*t)/6.,(1.+3.*t+3.*t*t-3.*t*t*t)/6.,t*t*t/6.]
}
// The raster rounds across a trail and its uphill wall. Restore a narrow
// graded bed through the mapped corners, retaining the natural slope outside.
fn bed(z:f64,points:&[[f64;2]])->f64 {
    let grade=|i:usize| (points[i+1][1]-points[i][1])/(points[i+1][0]-points[i][0]);
    let mut y=points[0][1]+grade(0)*(z-points[0][0]);
    for (i,point) in points.iter().enumerate().take(points.len()-1).skip(1) {
        let d=z-point[0];
        let ramp=if d.abs()<26. {guns_core::math::sq(d+26.)/104.}else{d.max(0.)};
        y+=(grade(i)-grade(i-1))*ramp;
    }
    y
}
pub(super) fn height(x:f64,z:f64)->f64 {
    let grid=include_bytes!("elevation.bin");
    let u=((x+1800.)/30.).clamp(1.,128.99);
    let v=((z+900.)/30.).clamp(1.,128.99);
    let mut y=0.;
    let a=spline(u.fract());
    for (j,b) in spline(v.fract()).iter().enumerate() {
        for (i,c) in a.iter().enumerate() {
            let k=((j+v as usize-1)*131+i+u as usize-1)*4;
            y+=f64::from(f32::from_le_bytes(grid[k..k+4].try_into().unwrap()))*b*c;
        }
    }
    let mut previous=0.;
    for (run,profile) in [
        (1,&[[204.,817.],[447.,731.],[645.,691.],[734.,681.],[852.,636.],[1010.,552.],[1204.,468.],[1427.,382.],[1505.,340.]][..]),
        (4,&[[657.,697.],[852.,547.],[916.,437.],[1056.,323.],[1198.,297.],[1305.,228.],[1510.,106.]][..]),
    ] {
        let lo=profile[0][0];
        let hi=profile[profile.len()-1][0];
        if z<lo-45. || z>hi+45. {continue}
        let side=(x-line(run,z)).abs();
        let strength=(1.-smoothstep(side,18.,65.))*smoothstep(z,lo-45.,lo)*(1.-smoothstep(z,hi,hi+45.));
        if strength>0. {
            // Both trails cross the fall line. Grade along
            // its tangent so a traverse doesn't become an icy side wall.
            let station={
                let left=line(run,z-24.);
                let right=line(run,z+24.);
                let tangent=(right-left)/48.;
                let mid=(left+2.*line(run,z)+right)*0.25;
                z+(x-mid)*tangent/(1.+tangent*tangent)
            };
            // The Banjo start sits beside the Mighty Mite bend. Never
            // raise the inside of that turn with the other trail's apron.
            y=lerp(y,bed(station,profile),strength*(1.-previous)*0.88);
            previous=strength;
        }
    }
    // The old tow lane joins the park above its first lip. A graded runout
    // below the cable lets the skis carry speed into the next take-off.
    if (915.0..1580.).contains(&z) && (x+205.).abs()<43. {
        let lane=(1.-smoothstep((x+205.).abs(),15.,43.))*smoothstep(z,915.,1010.);
        let deck=313.+(1580.-z)*0.279;
        y=lerp(y,deck,lane);
    }
    let blend=(1.-smoothstep((x+205.).abs(),20.,46.))*smoothstep(z,1510.,1570.)*(1.-smoothstep(z,2190.,2260.));
    lerp(y,park(x,z),blend)
}
fn mapped(x:f64,z:f64)->f64 {
    let u=((x+1800.)/6.).round().clamp(0.,650.) as usize;
    let v=((z+900.)/6.).round().clamp(0.,650.) as usize;
    let d=f64::from(include_bytes!("distance.bin")[v*651+u]);
    if (930.0..2200.).contains(&z) {d.min((x+205.).abs())} else {d}
}
// Keep the approach, ski rollout and the edge of the cut continuous. Use
// the same distance for packed snow, material blending and both tree sizes.
pub(super) fn distance(x:f64,z:f64)->f64 {
    let longitudinal=(z-z.clamp(2180.,2540.)).abs();
    mapped(x,z).min(((x+205.)*(x+205.)+longitudinal*longitudinal).sqrt())
}
// The gates bend towards Bear Cub. Keep the straight escape from
// Christmas open too, including the braking turn and the camera beyond
// it. This is ungroomed snow. Leave the mapped depth and surface intact.
pub(super) fn christmas_runout(x:f64,z:f64)->bool {
    let (_,start,top)=RUNS[0];
    let bend=1992.;
    let rise=ENDS[0]+44.-bend;
    let at=line(0,bend);
    let slope=(at-start)/(bend-top);
    let t=(((x-at)*slope+z-bend)/(1.+slope*slope)).clamp(0.,rise);
    let dx=x-at-slope*t;
    let dz=z-bend-t;
    dx*dx+dz*dz<22.*22.
}

pub(super) fn depth(x:f64,z:f64,storm:bool)->f64 {
    lerp(if storm {0.32}else{0.05},0.86,smoothstep(distance(x,z),10.,31.))
}
pub(super) fn surface(x:f64,z:f64,storm:bool)->Surface {
    Surface {height:height(x,z),dx:(height(x+0.1,z)-height(x-0.1,z))*5.,
        dz:(height(x,z+0.1)-height(x,z-0.1))*5.,powder:depth(x,z,storm),
        wind:[if storm {4.0}else{1.1},0.,-2.5]}
}
fn stations()->&'static (Vec<f64>,Vec<f64>) {
    static GRID:std::sync::OnceLock<(Vec<f64>,Vec<f64>)>=std::sync::OnceLock::new();
    GRID.get_or_init(make_stations)
}
fn make_stations()->(Vec<f64>,Vec<f64>) {
    // Non-uniform rows share their edges from the groomer to the skyline.
    let axis=|a:i32,b:i32,step:i32| {
        let mut out=vec![];
        for s in [-1,1] {
            let mut d=step;
            while d<32000 {
                out.push((if s<0 {a-d}else{b+d}) as f64);
                d+=(d/17).max(step);
            }
        }
        out.extend((a..=b).step_by(step as usize).map(f64::from));
        out.sort_by(f64::total_cmp);
        out
    };
    // Preserve the crossfall and clear bypass lanes in the rendered mesh.
    let mut xs=axis(-760,1280,8);
    for side in [-1.,1.] {
        xs.extend((6..=15).map(|d|-205.+side*f64::from(d)));
        xs.push(-205.+side*20.);
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    let mut zs=axis(-80,2480,8);
    for lip in JUMPS {
        zs.extend((-22..=54).map(|d|lip+f64::from(d)));
    }
    zs.sort_by(f64::total_cmp);
    zs.dedup();
    (xs,zs)
}

// Height of the two triangles emitted by Mesh::slope_tile. Use the
// actual diagonal even on the irregular rows beside park features.
// This is for posing equipment on the visible surface in close shots.
// The contact solver and the race clock always use the smooth grade.
pub(super) fn sheet(x:f64,z:f64)->f64 {
    Patch::default().sample(x,z).0
}

// A deck normally covers one or two tiles. Reuse their corners for the
// two rails and the soft margin instead of resampling the DEM per vertex.
#[derive(Default)]
pub(super) struct Patch {
    tiles:[Option<Panel>;4],
    next:usize,
}
struct Panel {
    x:[f64;2],
    z:[f64;2],
    y:[f64;4],
}
impl Panel {
    fn new(x:f64,z:f64)->Self {
        let bounds=|v:&[f64],p:f64| {
            let i=v.partition_point(|&s|s<=p).clamp(1,v.len()-1);
            [v[i-1],v[i]]
        };
        let (xs,zs)=stations();
        let [x0,x1]=bounds(xs,x);
        let [z0,z1]=bounds(zs,z);
        let y=[height(x0,z0),height(x1,z1),height(x0,z1),height(x1,z0)];
        Self{x:[x0,x1],z:[z0,z1],y}
    }
    fn sample(&self,x:f64,z:f64)->(f64,f64) {
        let [a,b,c,d]=self.y;
        let dx=self.x[1]-self.x[0];
        let dz=self.z[1]-self.z[0];
        let u=(x-self.x[0])/dx;
        let v=(z-self.z[0])/dz;
        let (y,gx,gz)=if v>=u {(a*(1.-v)+c*(v-u)+b*u,(b-c)/dx,(c-a)/dz)}
            else {(a*(1.-u)+d*(u-v)+b*v,(d-a)/dx,(b-d)/dz)};
        (y,1./(1.+gx*gx+gz*gz).sqrt())
    }
}
impl Patch {
    // Sheet height and vertical component of the drawn triangle normal.
    pub(super) fn sample(&mut self,x:f64,z:f64)->(f64,f64) {
        for tile in self.tiles.iter().flatten() {
            if x>=tile.x[0] && x<tile.x[1] && z>=tile.z[0] && z<tile.z[1] {return tile.sample(x,z)}
        }
        let slot=self.next;
        self.next=(slot+1)%self.tiles.len();
        self.tiles[slot].insert(Panel::new(x,z)).sample(x,z)
    }
}

pub(super) fn mountain(land:&dyn Land)->Mesh {
    let mut m=Mesh::default();
    if *land.map()==guns_render::guns_world::maps::ALASKA {
        m.ridge_relief(relief::survey(land));
    }
    let (xs,zs)=stations();
    // Compute each surveyed height once. All adjacent triangles reuse the
    // same gradient, including where the rows tighten around a jump.
    let rows:Vec<Vec<_>>=zs.iter().map(|&z|xs.iter().map(|&x|{
        let blend=smoothstep((x-200.).abs().max((z-1200.).abs()),1350.,1580.);
        let y=if blend==0. {height(x,z)} else {lerp(height(x,z),land.height(4410.-z,-39000.+x),blend)};
        v3(x,y,z)
    }).collect()).collect();
    let mut strips=Vec::with_capacity(zs.len());
    for (j,row) in rows.iter().enumerate() {
        let north=&rows[j.saturating_sub(1)];
        let south=&rows[(j+1).min(rows.len()-1)];
        let strip:Vec<_>=row.iter().enumerate().map(|(i,&p)| {
            let east=row[(i+1).min(xs.len()-1)]-row[i.saturating_sub(1)];
            let n=(south[i]-north[i]).cross(east).unit_or(V3::UP);
            // Estimate the ridge horizon in the sun direction. Use metres,
            // not row counts, because the raster has variable resolution.
            let mut horizon=0_f64;
            let mut iz=j;
            for step in [2,5,11,23,47,94,180] {
                if i<step {break}
                let dx=p.x-xs[i-step];
                let z=p.z+dx*(0.314/0.844);
                while iz+1<zs.len() && zs[iz+1]<z {iz+=1;}
                if iz+1>=zs.len() {break}
                let t=(z-zs[iz])/(zs[iz+1]-zs[iz]);
                let y=lerp(rows[iz][i-step].y,rows[iz+1][i-step].y,t);
                horizon=horizon.max((y-p.y)/dx);
            }
            let exposure=1.-smoothstep(horizon,0.43,0.58);
            let trail=if (-750.0..1260.).contains(&p.x) && (0.0..2590.).contains(&p.z) {
                distance(p.x,p.z).min(64.)
            }else{64.};
            (p,n.to_f32(),trail as f32,exposure as f32)
        }).collect();
        strips.push(strip);
    }
    // Contiguous patches share their border samples. Each split view can
    // skip whole patches that lie outside its own field of view.
    for z in (0..zs.len()-1).step_by(32) {
        for x in (0..xs.len()-1).step_by(32) {
            m.slope_tile(32.min(xs.len()-1-x),32.min(zs.len()-1-z),
                |i,j|strips[z+j][x+i],
                |i,j|if (xs[x+i]+205.).abs()<24. {
                    JUMPS.iter().find(|&&lip|(zs[z+j]-lip).abs()<52.).copied()
                }else{None});
        }
    }
    woods::plant(&mut m,xs,zs,&rows);
    fringe::plant(&mut m,xs,zs,&rows);
    super::village::infrastructure(&mut m,height);
    // Sky hull.
    for i in 0..32 {
        let point=|j| {let a=j as f64*std::f64::consts::TAU/32.;v3(cos(a),0.,sin(a))*44000.};
        for top in [V3::UP*44000.,V3::UP*(-44000.)] {
            m.tri(point(i),point(i+1),top,[-1.;3]);
        }
    }
    super::forest::crowns(&mut m);
    m
}
