use super::*;
#[path="stations.rs"]
mod stations;
#[path="coachwork.rs"]
mod coachwork;
use guns_core::{Quat,math::TAU};
use guns_render::{Camera,Renderer,Overlay,overlay::Align};

type Paint=[f32;3];
const MPH:f64=2.236_936;
const STEEL:Paint=[0.64,0.69,0.74];
const WHITE:Paint=[0.89,0.88,0.81];
const DARK:Paint=[0.074,0.083,0.10];
const GLASS:Paint=[0.042,0.12,0.18];
const GOLD:Paint=[0.97,0.48,0.075];
const BLUE:Paint=[0.04,0.48,0.88];
const UP:V3=V3::UP;
const X:V3=V3::RIGHT;
const Z:V3=V3::FORWARD;

fn quad(m:&mut Mesh,[a,b,c,d]:[V3;4],paint:Paint) {
    m.tri(a,b,c,paint);
    m.tri(a,c,d,paint);
}
fn block(m:&mut Mesh,p:V3,half:V3,col:Paint) {
    let [x,y,z]=[X*half.x,UP*half.y,Z*half.z];
    for (a,b,c) in [(x,y,z),(y,z,x),(z,x,y)] {
        for sign in [-1.,1.] {
            let q=p+a*sign;
            let u=b*sign;
            quad(m,[q-u-c,q+u-c,q+u+c,q-u+c],col);
        }
    }
}
fn tube(m:&mut Mesh,a:V3,b:V3,ra:f64,rb:f64,n:usize,col:Paint) {
    let axis=(b-a).unit_or(UP);
    let u=axis.cross(if axis.y.abs()>0.9 {X}else{UP}).unit();
    let v=axis.cross(u);
    let normal=|d:V3|(d*(b-a).length()+axis*(ra-rb)).unit_or(axis);
    let mut d=u;
    for i in 1..=n {
        let (s,c)=sin_cos(TAU*i as f64/n as f64);
        let e=u*c+v*s;
        let points=[a+d*ra,a+e*ra,b+e*rb,b+d*rb];
        m.smooth_quad(points,[normal(d),normal(e),normal(e),normal(d)],col);
        if ra>0. {m.tri(a,points[1],points[0],col);}
        if rb>0. {m.tri(b,points[3],points[2],col);}
        d=e;
    }
}

fn rock(m:&mut Mesh,p:V3,size:f64,seed:f64,col:Paint) {
    let edge=|i:usize,top:bool| {
        let a=TAU*(i%7) as f64/7.+seed;
        let h=sin(a*5.+seed);
        p+(forward(a)*(if top {0.62}else{1.}+0.16*h)+UP*(if top {0.75+0.29*h}else{-0.3}))*size
    };
    for i in 0..7 {
        let (a,b)=(edge(i,true),edge(i+1,true));
        m.tri(a,b,p+UP*size,col);
        quad(m,[edge(i,false),edge(i+1,false),b,a],col);
    }
}

fn relief(x:f64,z:f64)->f64 {
    use guns_core::math::{lerp,smoothstep};
    let sample=|i:i32,j:i32| {
        let n=(i as u32).wrapping_mul(374761393)^(j as u32).wrapping_mul(668265263);
        let h=(n^(n>>13)).wrapping_mul(1274126177);
        f64::from(h^(h>>16))/f64::from(u32::MAX)-0.5
    };
    let (i,j)=(x.floor() as i32,z.floor() as i32);
    let u=smoothstep(x-i as f64,0.,1.);
    let v=smoothstep(z-j as f64,0.,1.);
    lerp(lerp(sample(i,j),sample(i+1,j),u),lerp(sample(i,j+1),sample(i+1,j+1),u),v)
}

// Outside the driving boundary break the smooth rim into overlapping
// ridges. Wheels, outcrops and contact shadows keep the exact driving mesh.
fn skyline(world:Go,x:f64,z:f64)->f64 {
    let h=height(world,x,z);
    if world==Go::Venus {return h}
    let t=(((x*x+z*z).sqrt()-246.)/60.).clamp(0.,1.);
    if t==0. {return h}
    let a=0.8*x+0.6*z;
    let b=0.8*z-0.6*x;
    let ridge=relief(a/67.,b/67.)+0.43*relief(x/31.,z/31.);
    let detail=7.*relief(a/16.,b/16.)+3.6*relief(x/8.,z/8.)+1.3*relief(a/4.,b/4.);
    let rise=((x*x+z*z).sqrt()-246.)*(0.33+0.41*ridge);
    let peak=if world==Go::Astronaut {
        // A low broken foothill, then two separate ranges beyond the tree line.
        let r=(x*x+z*z).sqrt();
        let fold=relief(a/170.,b/170.);
        let near=(1.-((r-358.+42.*fold)/112.).abs()).max(0.);
        let far=(1.-((r-740.+165.*fold)/300.).abs()).max(0.);
        let back=(1.-((r-1290.+230.*fold)/410.).abs()).max(0.);
        let crest=near*(42.+30.*ridge)+far*(134.+108.*fold+48.*ridge)+back*(285.+198.*fold+62.*ridge);
        10.+crest+detail*1.5
    }else{rise+detail+5.};
    guns_core::math::lerp(h,peak,t*t*(3.-2.*t))
}

pub(super) fn landscape(world:Go)->Mesh {
    let mut m=Mesh::default();
    // Ground samples and wheels use the same continuous crater profile.
    // Keep the original two-metre grid. Widen only the added outer tiles.
    let extent=if world==Go::Astronaut {12}else{8};
    let axis=|i:i32| {
        let v=f64::from(i)*2.;
        v+v.signum()*0.05*sq((v.abs()-320.).max(0.))
    };
    for tx in -extent..extent {for tz in -extent..extent {
        if world==Go::Venus && !(-6..6).contains(&tx) {continue}
        if world==Go::Venus && !(-6..6).contains(&tz) {continue}
        let point=|i:i32,j:i32| {
            let x=axis(tx*20+i);
            let z=axis(tz*20+j);
            let p=v3(x,skyline(world,x,z),z);
            let step=0.6+0.03*(x.abs().max(z.abs())-320.).clamp(0.,220.);
            let n=v3(skyline(world,x-step,z)-skyline(world,x+step,z),2.*step,
                skyline(world,x,z-step)-skyline(world,x,z+step)).unit();
            (p,n)
        };
        m.slope_tile(20,20,|i,j| {
            let (p,n)=point(i as i32,j as i32);
            (p,n.to_f32(),0.43,0.425)
        },|_,_|None);
    }}
    stations::range(&mut m,world);
    if matches!(world,Go::Mars|Go::Lunar) {
    for i in 0..1800 {
        let a=i as f64;
        let x=230.*sin(a*14.783);
        let z=230.*cos(a*7.71);
        if x*x+z*z<430. {continue}
        let r=0.08+0.45*sq(sq(sq(sin(a*0.88))));
        rock(&mut m,v3(x,height(world,x,z),z),r,a,[0.27,0.26,0.25]);
        if r>0.41 {
            for k in 1..=4 {
                let q=v3(x,0.,z)+forward(a+k as f64*2.4)*(0.38+k as f64*0.34);
                rock(&mut m,q+UP*height(world,q.x,q.z),r/(1.6+k as f64),a*1.9,[0.27,0.26,0.25]);
            }
        }
        if i%100==0 {m.finish_tile();}
    }
    for (i,col) in [[0.17,0.17,0.19],[0.81,0.8,0.74],[0.49,0.39,0.32]].into_iter().enumerate() {
        let p=site(world,i);
        for k in 0..17 {
            let t=k as f64;
            let a=p+forward(t*2.4)*(0.8+t*0.24);
            rock(&mut m,v3(a.x,height(world,a.x,a.z),a.z),0.35+1.2*sq(sq(cos(t))),t,col);
        }
    }
    }
    // A distant enclosing cube supplies a ray for the airless sky.
    block(&mut m,V3::ZERO,v3(2000.,2000.,2000.),[-1.;3]);
    m
}

fn lander(m:&mut Mesh,p:V3) {
    let at=|y|p+UP*y;
    for (a,b,r,s) in [(3.,31.,4.5,4.5),(31.,35.,4.5,4.2),(35.,39.,4.2,3.4),
        (39.,42.,3.4,2.25),(42.,44.,2.25,0.92),(44.,44.6,0.92,0.08)] {
        tube(m,at(a),at(b),r,s,40,STEEL);
    }
    for i in 1..16 {
        let h=3.+i as f64*1.72;
        tube(m,at(h),at(h+0.055),4.518,4.518,40,[0.28,0.32,0.35]);
    }
    for (y,c) in [(4.,DARK),(24.,WHITE),(25.,GOLD),(28.,GLASS),(30.,GLASS)] {
        tube(m,at(y),at(y+if y==25. {0.33}else{0.9}),4.53,4.53,40,c);
    }
    for i in 0..18 {
        let d=forward(i as f64*TAU/18.);
        tube(m,at(28.)+d*4.54,at(31.)+d*4.54,0.08,0.08,5,STEEL);
    }
    for i in 0..4 {
        let d=forward(0.78+i as f64*TAU/4.);
        let foot=p+d*6.8;
        let lateral=UP.cross(d);
        let hinge=at(8.)+d*4.38;
        let leg=hinge-foot;
        tube(m,foot,hinge,0.20,0.29,10,STEEL);
        tube(m,foot+leg*0.36,hinge,0.36,0.44,12,WHITE);
        for t in [0.35,0.42,0.80] {
            tube(m,foot+leg*t,foot+leg*(t+0.031),0.46,0.46,12,if t==0.42 {GOLD}else{DARK});
        }
        for side in [-1.,1.] {
            tube(m,foot+UP*0.55,at(4.8)+d*4.25+lateral*(side*1.32),0.087,0.13,8,STEEL);
        }
        tube(m,hinge-lateral*0.62,hinge+lateral*0.62,0.47,0.47,12,DARK);
        tube(m,foot+UP*0.34,foot+UP*0.51,0.61,0.58,12,GOLD);
        tube(m,foot,at(3.2)+d*3.4,0.13,0.17,8,DARK);
        tube(m,foot,foot+UP*0.36,1.1,0.65,12,DARK);
        let engine=d*1.95;
        tube(m,engine+at(1.6),engine+at(3.3),1.1,0.62,16,DARK);
        tube(m,engine+at(1.52),engine+at(1.65),1.14,1.14,16,STEEL);
        tube(m,engine+at(2.66),engine+at(2.82),0.88,0.85,16,STEEL);
    }
    // Recessed cargo door on the rover side, with sill, lift guides and
    // paired work lights. Keep all fittings within the docking clearance.
    let hatch=at(6.9)+Z*4.48;
    block(m,hatch,v3(1.79,2.64,0.13),DARK);
    block(m,hatch+Z*0.15,v3(1.54,2.43,0.04),WHITE);
    for j in -3..=3 {
        block(m,hatch+UP*(j as f64*0.61)+Z*0.205,v3(1.54,0.022,0.019),STEEL);
    }
    block(m,hatch-UP*2.48+Z*0.22,v3(1.68,0.088,0.18),GOLD);
    for side in [-1.,1.] {
        let x=X*side;
        let rail=hatch+x*1.69+Z*0.23;
        tube(m,rail-UP*2.5,rail+UP*2.5,0.084,0.084,8,STEEL);
        block(m,rail+UP*2.65,v3(0.34,0.09,0.05),[1.5,1.61,1.72]);
        for (y,h,b) in [(3.2,12.,8.),(32.,6.,6.6)] {
            let q=at(y);
            let wing=[q+x*3.9,q+x*b,q+x*b+UP*h*0.29,q+x*4.+UP*h];
            for d in [-0.19,0.19] {quad(m,wing.map(|v|v+Z*d),STEEL);}
            for i in 0..4 {
                let (a,b)=(wing[i],wing[(i+1)%4]);
                quad(m,[a-Z*0.19,b-Z*0.19,b+Z*0.19,a+Z*0.19],DARK);
            }
        }
    }
}

fn rover(m:&mut Mesh,r:&Rover,i:usize,world:Go) {
    let p=r.p;
    let f=forward(r.heading);
    let x=UP.cross(f);
    let ground=|v:V3|height(world,v.x,v.z);
    let up=(UP-f*((ground(p+f)-ground(p-f))*0.5)-x*((ground(p+x)-ground(p-x))*0.5)).unit();
    let paint=if i==0 {BLUE}else{GOLD};
    m.rotated(p,Quat::look(x.cross(up).unit(),up),|m|{
        let at=|x,y,z|p+v3(x,y,z);
        coachwork::cabin(m,p,paint,i);
        // A transverse pressure bottle in two saddles, above the tow bar.
        coachwork::bottle(m,at(0.,0.86,-1.92));
        for s in [-1.,1.] {
            for z in [-1.99,1.99] {
                let valve=at(s*1.08,0.84,z);
                coachwork::pod(m,at(s*0.97,0.,z*0.945),paint);
                tube(m,valve,valve-UP*0.21,0.12,0.08,10,STEEL);
                tube(m,valve-UP*0.21,valve-UP*0.40,0.08,0.18,12,DARK);
                tube(m,valve-UP*0.37,valve-UP*0.42,0.18,0.19,12,STEEL);
                if r.jet>0 {
                    // Stylised expansion plume, no combustion glow.
                    let exit=valve-UP*0.42;
                    let length=(0.42+p.y-ground(p)).clamp(0.2,1.1);
                    tube(m,exit,exit-UP*length,0.14,0.31,10,[0.55,0.77,0.85]);
                }
            }
            for z in [-1.32,0.,1.32] {
                let hub=at(s*1.21,0.53,z);
                coachwork::wheel(m,hub,X*s,r.spin,paint);
                tube(m,hub,at(s*0.62,0.86,z+0.38),0.08,0.08,6,STEEL);
            }
        }
        tube(m,at(-0.63,1.5,-0.88),at(-0.63,2.62,-0.88),0.042,0.042,8,WHITE);
        block(m,at(-0.63,2.62,-0.88),v3(0.25,0.115,0.1),DARK);
        tube(m,at(0.54,1.4,-0.96),at(0.54,2.45,-0.96),0.055,0.055,8,STEEL);
        coachwork::dish(m,at(0.54,2.38,-1.06));
        tube(m,at(0.54,2.71,-1.41),at(0.54,2.76,-1.46),0.06,0.06,8,WHITE);
        for x in [-0.73,-0.54] {
            tube(m,at(x,2.62,-0.975),at(x,2.62,-1.05),0.084,0.079,10,STEEL);
            tube(m,at(x,2.62,-1.05),at(x,2.62,-1.065),0.059,0.059,10,[0.012,0.045,0.069]);
        }
        if let Some(k)=r.sample {
            if matches!(world,Go::Venus|Go::Astronaut) {
                block(m,at(0.,1.78,-1.16),v3(0.35,0.21,0.29),WHITE);
                block(m,at(0.,1.81,-1.16),v3(0.36,0.06,0.30),[BLUE,GOLD,DARK][k]);
            } else {rock(m,at(0.,1.6,-1.16),0.35,3.,[DARK,WHITE,GOLD][k]);}
        }
        if r.drilling>0. && matches!(world,Go::Mars|Go::Lunar) {
            tube(m,at(0.8,1.,-1.1),at(1.9,1.9,-1.),0.08,0.08,10,GOLD);
            tube(m,at(1.9,1.9,-1.),at(1.9,1.-r.drilling,-1.),0.12,0.08,10,STEEL);
        }
    });
}

fn instruction(o: &mut Overlay, mid: f32, y: f32, max: f32, k: f32, on: &str, word: &str) {
    crate::sheet::keys(o, mid, y, max, k, &[(on, word)]);
}

/// Where to: an arrow, the place, how far, and the three samples: a ring for one still out there, a ring with a dot for one
/// on a rover, and a full one for one delivered.
struct Way<'a> { turn: f64, place: &'a str, metres: f64, samples: [u8; 3] }

fn way(o: &mut Overlay, mid: f32, y: f32, k: f32, ink: [f32; 4], way: &Way) {
    use crate::sheet;
    let size = 26.0 * k;
    // As wide for one figure as for three, so that nothing moves on the way.
    let (name, far) = (Overlay::text_width(way.place, size), Overlay::text_width("888 M", size));
    let whole = 44.0 * k + name + 16.0 * k + far + 24.0 * k + 62.0 * k;
    let (left, top) = (mid - whole * 0.5, y - 29.0 * k);
    sheet::card(o, [left - 16.0 * k, top], [whole + 32.0 * k, 58.0 * k]);
    let (s, c) = (sin(way.turn) as f32, cos(way.turn) as f32);
    let point = |f: f32, t: f32| [left + 16.0 * k + (f * s + t * c) * k, y + (-f * c + t * s) * k];
    o.line(point(-15.0, 0.0), point(15.0, 0.0), 4.0 * k, ink);
    for side in [-1.0, 1.0] {
        o.line(point(15.0, 0.0), point(3.0, side * 11.0), 4.0 * k, ink);
    }
    let line = sheet::middle([0.0, top, 0.0, top + 58.0 * k], size);
    let from = left + 44.0 * k;
    o.text(way.place, [from, line], Align::Left, size, sheet::WHITE);
    o.text(&format!("{:.0} M", way.metres), [from + name + 16.0 * k + far, line], Align::Right, size, sheet::WHITE);
    for (i, state) in way.samples.into_iter().enumerate() {
        let at = [left + whole - 54.0 * k + i as f32 * 23.0 * k, y];
        o.ring(at, 8.0 * k, 2.5 * k, sheet::WHITE);
        if state > 0 {
            let r = if state > 1 { 8.0 } else { 4.0 } * k;
            o.panel([at[0] - r, at[1] - r], [2.0 * r; 2], r, sheet::WHITE);
        }
    }
}

/// A line of words over the picture: on the card, in the typeface, its letters in the middle of the row at `y`.
fn line(o: &mut Overlay, mid: f32, y: f32, max: f32, text: &str, font: f32, ink: [f32; 4]) {
    let size = font.min((max - 32.) / Overlay::text_width(text, 1.).max(1.));
    let width = Overlay::text_width(text, size) + 32.;
    let area = [mid - width * 0.5, y - size * 0.6 - 12., 0., y + size * 0.6 + 12.];
    crate::sheet::card(o, [area[0], area[1]], [width, area[3] - area[1]]);
    o.text(text, [mid, crate::sheet::middle(area, size)], Align::Middle, size, ink);
}

impl Trip {
    pub(crate) fn camera(&self,i:usize,aspect:f64)->Camera {
        let (eye,aim,fov)=if self.on_surface() {
            let r=self.rovers[i];
            let offset=forward(r.heading+r.look);
            // Shorten the boom near the hull. Widen the lens instead
            // of climbing over the roof and losing the horizon at spawn.
            let away=(r.p-self.ship).flat();
            let along=away.dot(offset).clamp(0.,10.);
            let near=((8.4-(away-offset*along).length())/3.).clamp(0.,1.);
            let limit=(away.length()-5.4).max(2.);
            let reach=10.-near*(10.-limit).max(0.);
            let tight=(10.-reach)/8.;
            let mut eye=r.p-offset*reach+UP*(3.65-1.3*tight+3.8*sq(sq(sq(tight))));
            eye.y=eye.y.max(height(self.world,eye.x,eye.z)+1.2);
            (eye,r.p+offset*(4.2-3.6*tight)+UP*(1.37-0.4*tight),0.92+0.56*tight)
        } else {
            let focus=self.ship+UP*20.;
            let distance=if self.landed {86.}else{72.};
            let angle=0.46+0.016*self.time.min(25.);
            let eye=focus+v3(sin(angle)*distance,12.-self.ship.y*0.42,-cos(angle)*distance);
            if self.world==Go::Astronaut {
                // Keep the landing circle below the feet through the approach.
                let extra=9.+self.ship.y*0.79;
                let back=v3(sin(angle),0.,-cos(angle));
                (eye+back*extra,focus-UP*(2.+self.ship.y*0.37),1.065)
            }else{(eye,focus,0.99)}
        };
        Camera{eye,att:Quat::look((aim-eye).unit(),UP),fov_y:fov+(0.78-aspect).max(0.)*0.35,near:0.08}
    }

    pub(crate) fn draw(&self,renderer:&mut Renderer,display:(u32,u32),out:&guns_render::wgpu::TextureView) {
        let panes=guns_render::panes::cut(display,self.panes());
        let aspect=|[_,_,w,h]:[u32;4]|f64::from(w)/f64::from(h.max(1));
        let cameras:Vec<_>=panes.iter().enumerate().map(|(i,&rect)|self.camera(i,aspect(rect))).collect();
        let mut m=renderer.alpine.shared_mesh();
        lander(&mut m,self.ship);
        if self.on_surface() {
            for (j,r) in self.rovers[..self.players].iter().enumerate() {rover(&mut m,r,j,self.world);}
            for k in 0..3 {
                if !self.available(k) {continue}
                let p=site(self.world,k);
                tube(&mut m,p,p+UP*4.,0.075,0.05,8,STEEL);
                block(&mut m,p+UP*3.8,v3(0.36,0.35,0.36),[1.9,0.85,0.12]);
                for j in 0..=k {block(&mut m,p+UP*(3.1-j as f64*0.35),v3(0.25,0.08,0.25),WHITE);}
            }
        }
        let finish=[self.ship.x as f32,self.ship.y as f32,self.ship.z as f32,self.flame as f32];
        let scene=guns_render::alpine::SharedScene{cameras,mesh:m,finish};
        renderer.alpine.draw_shared(&renderer.gpu,display,out,&self.terrain,scene,match self.world {
            Go::Mars=>-2.,Go::Venus=>-3.,Go::Astronaut=>-4.,_=>-1.,
        });
    }

    pub(crate) fn overlay(&self,display:(u32,u32),glass:Option<&crate::glass::Glass>)->Overlay {
        use crate::sheet;
        let mut o=Overlay::new(display);
        let white=[0.97,0.98,1.,1.];
        for (i,area) in guns_render::panes::cut((o.width as u32,1080),self.panes()).into_iter().enumerate() {
            let [x,y,w,h]=area.map(|n|n as f32);
            let mid=x+w*0.5;
            let max=w*0.9;
            let ink=crate::crew::page::COLOURS[i];
            let k=(h/800.).clamp(0.74,1.);
            let phone=glass.filter(|_|self.players==1);
            let k=phone.map_or(k,|g|crate::glass::marks(Some(g)));
            let top=phone.map_or(y+70.*k,|g|g.clear(w)[1]+34.*k);
            let bottom=phone.map_or(y+h-72.*k,|g|g.clear(w)[3]-60.*k);
            // Where it is for a car.
            let dial_at=[x+w*0.97-32.-98.*k,y+h-63.-93.*k];
            // Words keep clear of it: beside it where there is room, over it in a narrow picture.
            let dial_top=dial_at[1]-71.*k;
            let low=if w<760. {dial_top-68.*k}else{bottom};
            if !self.on_surface() {
                if self.landed {
                    line(&mut o,mid,top,max,"RETURN TO ALASKA",35.,white);
                    line(&mut o,mid,bottom,max,match self.world {Go::Astronaut=>"TRAINING COMPLETE",Go::Venus=>"3 INSTRUMENTS RETURNED",_=>"3 ROCK TYPES DELIVERED"},28.,white);
                } else {
                    let place=match self.world {Go::Mars=>"MARS",Go::Venus=>"VENUS",Go::Astronaut=>"ALASKA",_=>"MOON"};
                    line(&mut o,mid,top,max,&format!("{place}    {:.2} G",gravity(self.world)/9.80665),30.,white);
                    if phone.is_some() {
                        sheet::cue(&mut o,"SLIDE UP TO SLOW DESCENT",false,k);
                        sheet::reading(&mut o,[mid,bottom],k,&format!("{:.0} M   {:.1} M/S",self.ship.y,-self.velocity.y),false);
                        continue;
                    }
                    let (number,above)=(format!("{:.1}",-self.velocity.y),format!("{:.0} M",self.ship.y));
                    sheet::dial(&mut o,dial_at,k,&sheet::Dial{number:&number,unit:"M/S",small:17.*k,above:Some(&above),share:-self.velocity.y/7.});
                    let drift=match self.devices[0] {Device::Keyboard=>"ARROWS",Device::Remote=>"RING",_=>"LEFT STICK"};
                    let brake=match self.devices[self.players-1] {Device::Keyboard=>"W",Device::Remote=>"UP",_=>"RT"};
                    let (a,b)=if self.players==2 {("P1  ","P2  ")}else{("","")};
                    // How to come down: a key cap with a word, for each of the two.
                    if !self.taught {crate::sheet::keys(&mut o,mid,low,max,k,&[(drift,&format!("{a}STEER")),(brake,&format!("{b}SLOW DESCENT"))]);}
                }
                continue
            }
            let r=self.rovers[i];
            let (target,p)=self.target(i);
            let delta=(p-r.p).flat();
            let d=delta.length();
            let name=if target==HOME {"LANDER"} else {sample(self.world,target).0};
            let samples=[0,1,2].map(|k| if self.bank&(1<<k)!=0 {2} else {u8::from(!self.available(k))});
            way(&mut o,mid,top,k,ink,&Way{turn:bearing(r.heading+r.look,delta),place:name,metres:d,samples});
            let (work,guide,drive)=match self.devices[i] {
                Device::Touch=>("","",&[] as &[(&str,&str)]),
                Device::Keyboard=>("ENTER","G",&[("W A S D","DRIVE"),("SPACE","BRAKE"),("J","HOP")] as &[_]),
                Device::Remote=>("CLICK","PLAY",&[("RING","DRIVE")] as &[_]),
                _=>("A","X",&[("RT","GO"),("LT","BACK"),("Y","HOP")] as &[_]),
            };
            let holding=|word:&str|format!("HOLD TO {word}");
            let action=if let Some(hint)=self.pads[i].hint() {("",hint.into())}
                else if r.airborne {("",String::new())}
                else if r.ready {("","WAITING FOR CREW".into())}
                else if r.release==Release::Work {(work,"LET GO".into())}
                else if r.release==Release::Controls {("","RELEASE CONTROLS".into())}
                else if d<9. && target==HOME && r.sample.is_none() && self.bank<7 {("","WAITING FOR SAMPLE".into())}
                else if d<9. {
                    (work,holding(if target!=HOME {if matches!(self.world,Go::Venus|Go::Astronaut) {"COLLECT"}else{"DRILL"}}else if r.sample.is_some() {"UNLOAD"}else {"BOARD"}))
                } else if phone.is_some() && !self.taught {("","SLIDE TO DRIVE TOWARD THE ARROW".into())}
                // The easy way there is said until it has been used once.
                else if self.taught || r.followed {("",String::new())}
                else {(guide,holding("FOLLOW ARROW"))};
            if phone.is_some() {
                sheet::cue(&mut o,&action.1,false,k);
                if r.message>0. && let Some(id)=r.sample {
                    sheet::reading(&mut o,[mid,bottom],k,sample(self.world,id).0,false);
                }
                continue;
            }
            if r.drilling>0. {
                o.panel([mid-max*0.3,bottom-99.*k],[max*0.6*(r.drilling/1.2) as f32,7.],3.,ink);
            }
            if let Some(id)=self.station(i) {
                let base=["US BASE","CHINA BASE"][id];
                match self.devices[i] {
                    Device::Remote=>line(&mut o,mid,top+68.*k,max,base,23.*k,white),
                    other=>instruction(&mut o,mid,top+68.*k,max,k,if other==Device::Keyboard {"R"}else{"LB"},&format!("CALL {base}")),
                }
                if r.radio>0. && r.calls[id]>0 {
                    let lines=[
                        ["WELCOME   THE KETTLE IS ON","A DRONE CLIPPED OUR ANTENNA","WHO FLIES WITH NO LIGHTS"],
                        ["COME IN   WE GREW A TOMATO","OUR DRONES ARE ALL IN THE SHED","CHECK THE RIDGE AT SUNSET"],
                    ];
                    line(&mut o,mid,top+130.*k,max,lines[id][r.calls[id]-1],22.*k,ink);
                }
            }
            match action {
                ("",word) if word.is_empty()=>{}
                ("",word)=>line(&mut o,mid,low,max,&word,25.*k,white),
                (key,word)=>instruction(&mut o,mid,low,max,k,key,&word),
            }
            // Over it whatever is new: what this stone is, where there is gas, or, beside the ship, how to drive.
            let over=if w<1300. {low.min(dial_top)-68.*k}else{low-68.*k};
            if r.message>0. && let Some(id)=r.sample {
                let (what,why)=sample(self.world,id);
                line(&mut o,mid,over,max,&format!("{what}   {why}"),23.*k,white);
            } else if r.spent==PULSES && !r.airborne && r.service==0 {
                line(&mut o,mid,over,max,"FOR GAS   STOP AT LANDER",23.*k,white);
            } else if !self.taught && self.bank==0 && r.sample.is_none() && (r.p-self.dock(i)).flat().length()<14. {
                crate::sheet::keys(&mut o,mid,over,max,k,drive);
            }
            // How fast, and under it the four hops that are left, as the fuel is for a car.
            let (number,above)=(format!("{:.0}",r.speed.abs()*MPH),format!("{:.0} M",r.p.y-height(self.world,r.p.x,r.p.z)));
            sheet::dial(&mut o,dial_at,k,&sheet::Dial{number:&number,unit:if r.speed< -0.4 {"R   MPH"}else{"MPH"},small:17.*k,above:r.airborne.then_some(above.as_str()),share:r.speed.abs()/11.});
            let left=if r.service>0 {f32::from(r.service)*f32::from(PULSES)/f32::from(SERVICE_TICKS)}else{f32::from(PULSES-r.spent)};
            for n in 0..PULSES {
                let from=dial_at[0]+(f32::from(n)*24.-46.)*k;
                let full=(left-f32::from(n)).clamp(0.,1.);
                let y=dial_at[1]+77.*k;
                o.line([from,y],[from+20.*k,y],5.*k,[0.85,0.9,0.93,0.36]);
                if full>0. {o.line([from,y],[from+20.*k*full,y],5.*k,[0.32,0.84,0.46,0.95]);}
            }
        }
        o
    }
}

impl Trip {
    pub(crate) fn controls(&self,display:(u32,u32),device:Device)->Overlay {
        let mut o=Overlay::new(display);
        let mid=o.width*0.5;
        let width=o.width*0.85;
        line(&mut o,mid,275.,width,self.world.name(false),37.,crate::crew::page::COLOURS[0]);
        for (i,(key,action)) in bindings(device).iter().enumerate() {
            instruction(&mut o,mid,365.+i as f32*69.,width,1.,key,action);
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_dock_cameras_keep_the_horizon_and_the_whole_rover() {
        let mut t=Trip::new(2,Go::Lunar);
        t.landed=true;
        t.ship=V3::ZERO;
        for i in 0..2 {
            let p=t.dock(i);
            t.rovers[i]=Rover{p,heading:(site(t.world,i)-p).heading(),..Default::default()};
            for aspect in [640./720.,390./422.,1.6] {
                let cam=t.camera(i,aspect);
                let tan=sin(cam.fov_y*0.5)/cos(cam.fov_y*0.5);
                let front=cam.att.forward();
                assert!(cam.eye.flat().length()>5.);
                assert!(front.y.abs()<sin(cam.fov_y*0.45));
                let tyre=p-front.flat().unit()*1.32-cam.eye;
                // The action prompt begins just below 84% of each pane.
                assert!(-tyre.dot(cam.att.up())<0.67*tan*tyre.dot(front));
                for y in [0.,2.75] {
                    let v=p+UP*y-cam.eye;
                    assert!(v.dot(cam.att.up()).abs()<tan*v.dot(front));
                }
            }
        }
    }

    #[test]
    fn close_rover_mesh_is_bounded_and_finite() {
        let mut m=Mesh::default();
        let r=Rover{sample:Some(0),jet:10,drilling:0.7,..Default::default()};
        rover(&mut m,&r,1,Go::Lunar);
        let vertices=m.streams()[0];
        let count=vertices.len()/3;
        eprintln!("{count} rover triangles");
        assert!(count>0 && count<=6000,"{count} rover triangles");
        assert!(vertices.iter().flatten().flatten().all(|x|x.is_finite()));
    }
}
