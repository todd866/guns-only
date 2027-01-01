mod chair;
mod fans;
mod lodge;
mod platform;
#[cfg(test)]
pub(super) use chair::lap_geometry;
use super::{Mesh,Seat,height};
use guns_core::{V3, v3};
use super::LIFTS;
use super::lift::HANGER as LIFT_HANGER_LEN;
const COL_STEEL:[f32;3]=[0.27,0.29,0.32];
const COL_STEEL_DARK:[f32;3]=[0.09,0.10,0.115];
const COL_SEAT_PAD:[f32;3]=[0.045,0.055,0.075];
const COL_SAFETY_RED:[f32;3]=[0.58,0.045,0.035];
#[derive(Clone, Copy)]
struct Frame {
    o: V3,
    rx: V3,
    ry: V3,
    rz: V3,
}

impl Frame {
    // Right-handed horizontal frame rotated around +Y by yaw radians.
    // yaw = 0 => rx = +X, ry = +Y, rz = +Z (front/downhill).
    #[inline]
    fn yaw(o: V3, yaw: f64) -> Self {
        let (s, c) = (yaw.sin(), yaw.cos());
        Self { o, rx: v3(c, 0.0, s), ry: v3(0.0, 1.0, 0.0), rz: v3(-s, 0.0, c) }
    }

    #[inline]
    fn basis(o: V3, rx: V3, ry: V3, rz: V3) -> Self {
        Self { o, rx, ry, rz }
    }

    #[inline]
    fn p(&self, x: f64, y: f64, z: f64) -> V3 {
        v3(
            self.o.x + self.rx.x * x + self.ry.x * y + self.rz.x * z,
            self.o.y + self.rx.y * x + self.ry.y * y + self.rz.y * z,
            self.o.z + self.rx.z * x + self.ry.z * y + self.rz.z * z,
        )
    }
}

#[inline]
fn quad(m: &mut Mesh, a: V3, b: V3, c: V3, d: V3, rgb: [f32; 3]) {
    m.tri(a, b, c, rgb);
    m.tri(a, c, d, rgb);
}

// Axis-aligned box in local Frame coordinates [x0..x1, y0..y1, z0..z1].
#[allow(clippy::too_many_arguments)] // three pairs of box limits in the local frame
fn fbox(m: &mut Mesh, f: &Frame, x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, rgb: [f32; 3], bottom: bool) {
    let p000 = f.p(x0, y0, z0);
    let p100 = f.p(x1, y0, z0);
    let p101 = f.p(x1, y0, z1);
    let p001 = f.p(x0, y0, z1);
    let p010 = f.p(x0, y1, z0);
    let p110 = f.p(x1, y1, z0);
    let p111 = f.p(x1, y1, z1);
    let p011 = f.p(x0, y1, z1);
    // +Z, -Z, +X, -X, +Y
    quad(m, p001, p101, p111, p011, rgb);
    quad(m, p100, p000, p010, p110, rgb);
    quad(m, p101, p100, p110, p111, rgb);
    quad(m, p000, p001, p011, p010, rgb);
    quad(m, p010, p011, p111, p110, rgb);
    if bottom {
        quad(m, p000, p100, p101, p001, rgb);
    }
}

fn beam(m:&mut Mesh,a:V3,b:V3,width:f64,col:[f32;3]) {
    let d=(b-a).unit_or(V3::UP);
    let side=d.cross(V3::UP).unit_or(v3(1.,0.,0.))*width;
    let up=d.cross(side);
    for v in [side,up] {quad(m,a-v,a+v,b+v,b-v,col);}
}

// Narrow steel facets catch the low sun as the wire moves.
fn cable_tube(m:&mut Mesh,a:V3,b:V3,r:f64,band:bool) {
    let d=(b-a).unit_or(V3::FORWARD);
    let side=V3::RIGHT.reject(d).unit_or(V3::RIGHT)*r;
    let up=d.cross(side);
    let one=(side+up)*std::f64::consts::FRAC_1_SQRT_2;
    let two=(up-side)*std::f64::consts::FRAC_1_SQRT_2;
    let ring=[side,one,up,two,-side,-one,-up,-two];
    for i in 0..8 {
        let (v,w)=(ring[i],ring[(i+1)%8]);
        let col=if band {[0.94,0.52,0.024]}else if i%2==0 {COL_STEEL_DARK}else{COL_STEEL};
        quad(m,a+v,a+w,b+w,b+v,col);
    }
}

// Rollers sit entirely below the ski base. The flanges support the
// underside of the wire without putting a stanchion through the foot.
fn tow_roller(m:&mut Mesh,centre:V3) {
    let amber=[0.94,0.45,0.02];
    let side=V3::RIGHT*0.085;
    let mut u=V3::UP;
    for n in 1..=12 {
        let (s,c)=guns_core::math::sin_cos(guns_core::math::TAU*n as f64/12.);
        let v=v3(0.,c,s);
        for sign in [-1.,1.] {
            let p=centre+side*sign;
            let hub=p+side*(0.25*sign);
            let (lo,hi)=if sign>0. {(u,v)}else{(v,u)};
            quad(m,p+lo*0.16,p+hi*0.16,p+hi*0.07,p+lo*0.07,amber);
            m.tri(hub,p+lo*0.07,p+hi*0.07,COL_STEEL_DARK);
        }
        let (a,b)=(centre+u*0.16,centre+v*0.16);
        quad(m,a-side,b-side,b+side,a+side,COL_STEEL);
        u=v;
    }
}

// One survey for the building tiles and both forest passes. Work in
// the local frame so tree clearings follow the eaves even on a diagonal.
struct Site {
    frame:Frame,
    w:f64,
    h:f64,
    hotel:bool,
}

fn sites()->&'static [Site] {
    static SITES:std::sync::OnceLock<Vec<Site>>=std::sync::OnceLock::new();
    SITES.get_or_init(|| {
        let mut sites=Vec::with_capacity(15);
        let mut add=|x,z,yaw,w,h,hotel|sites.push(Site{frame:Frame::yaw(v3(x,0.,z),yaw),w,h,hotel});
        for (x,z,yaw,w,h,hotel) in [(1120.,1570.,0.8,38.,22.,true),(1178.,1510.,-0.78,27.,20.,true),
            (-150.,2320.,0.1,20.,7.,false),(-92.,2300.,-0.4,16.,6.,false),(30.,2180.,0.2,13.,5.,false),
            (222.,576.,0.4,16.,6.,false),(-260.,2340.,-0.5,12.,6.,false)] {
            add(x,z,yaw,w,h,hotel);
        }
        for side in [-1.,1.] {
            for (j,z) in [2422.,2455.,2492.,2522.].into_iter().enumerate() {
                let x=super::skyline::X+side*(33.+(j%2) as f64*6.);
                add(x,z,side*1.48,10.+j as f64,5.+(j%3) as f64*2.,j==2);
            }
        }
        sites
    })
}

pub(super) fn under_eaves(x:f64,z:f64,radius:f64)->bool {
    sites().iter().any(|site|{
        let f=site.frame;
        let d=v3(x,0.,z)-f.o;
        // The gable ridge projects another 0.18 m beyond the 1.25 m eaves.
        let half=site.w+if site.hotel {4.6}else{1.45};
        let depth=if site.hotel {8.6}else{7.4};
        if d.x.abs().max(d.z.abs())>half+10.+radius {return false}
        let across=d.dot(f.rx).abs();
        let along=d.dot(f.rz);
        let touches=|w:f64,back:f64,front:f64| {
            let dx=(across-w).max(0.);
            let dz=along-along.clamp(back,front);
            dx*dx+dz*dz<=radius*radius
        };
        // The lobby steps reach 1.02 m past the 9.1 m hotel porch.
        touches(half,-depth,depth) || touches(7.1,6.,9.6) || (site.hotel && touches(2.2,9.6,10.15))
    })
}

pub(super) fn infrastructure(m:&mut Mesh,height:impl Fn(f64,f64)->f64) {
    for site in sites() {
        let mut frame=site.frame;
        frame.o.y=height(frame.o.x,frame.o.z);
        lodge::draw(m,&frame,site.w,site.h,site.hotel,true);
        m.finish_tile();
    }
    for i in 0..LIFTS.len() {
        let line=super::lift::rope(i);
        let side=line.side;
        let grip=V3::UP*LIFT_HANGER_LEN;
        for (n,&seat) in line.nodes.iter().enumerate() {
            let top=seat+grip;
            if n>0 {
                let prev=line.nodes[n-1]+grip;
                for shift in [side*2.5,side*(-2.5)] {beam(m,prev+shift,top+shift,0.036,COL_STEEL_DARK);}
            }
            if !n.is_multiple_of(super::lift::STEPS) {continue}
            let f=Frame::basis(top,side,V3::UP,line.up);
            beam(m,top,v3(top.x,height(top.x,top.z)-1.,top.z),0.28,COL_STEEL_DARK);
            fbox(m,&f,-3.1,3.1,0.12,0.39,-0.19,0.19,COL_STEEL,true);
            for sign in [-1.,1.] {
                beam(m,f.p(0.,-2.1,0.),f.p(sign*1.85,0.18,0.),0.11,COL_STEEL);
                let spacing=guns_audio::ROLLER_INTERVAL*line.length/line.seconds;
                for z in [-spacing,0.,spacing] {
                    let x=sign*2.5;
                    fbox(m,&f,x-0.12,x+0.12,0.04,0.2,z-0.17,z+0.17,COL_STEEL_DARK,true);
                }
            }
            if n==0 || n==line.nodes.len()-1 {
                fbox(m,&f,-4.,4.,0.32,2.2,-6.,6.,COL_SAFETY_RED,true);
                fbox(m,&f,-4.1,4.1,2.2,2.5,-6.1,6.1,[0.9;3],false);
                platform::draw(m,line,n>0,i==3,&height);
            }
            m.finish_tile();
        }
    }
}

fn draw_tram(m:&mut Mesh,f:&Frame,d:f64) {
    fbox(m,f,-1.57,1.57,-1.,-0.11,-2.2,2.2,COL_SAFETY_RED,true);
    fbox(m,f,-1.62,1.62,1.28,1.48,-2.25,2.25,COL_SAFETY_RED,true);
    fbox(m,f,-1.61,1.61,1.48,1.53,-2.22,2.22,[0.81,0.86,0.9],false);
    for x in [-1.52,1.52] {
        for z in [-2.15,-0.7,0.7,2.15] {
            beam(m,f.p(x,-0.11,z),f.p(x,1.3,z),0.062,COL_STEEL_DARK);
        }
        beam(m,f.p(x,0.12,-2.15),f.p(x,0.12,2.15),0.033,COL_STEEL);
    }
    for z in [-1.5,1.5] {beam(m,f.p(0.,1.5,z),f.p(0.,2.6,0.),0.12,COL_STEEL);}
    if d>32. {fbox(m,f,-1.49,1.49,-0.11,1.29,-2.13,2.13,[0.055,0.11,0.16],true);}
}

pub(super) fn carriers(m:&mut Mesh,time:f64,eye:V3,party:&[super::Seat]) {
    for i in 0..LIFTS.len() {
        let line=super::lift::rope(i);
        let on_line=|s:&&super::Seat|s.phase==super::Phase::Lift && super::LIFT[s.run]==i;
        let tram=i==3;
        let count=if tram {1}else{(line.length/39.) as usize};
        let draw=|m:&mut Mesh,t:f64,sign:f64,occupied:bool| {
            let (p,vertical,forward)=line.carrier(t,sign);
            let d=(p-eye).length();
            if (d<950. || tram) && m.in_view_or_shadow(p,if tram {4.}else{3.}) {
                let f=Frame::basis(p,line.side*sign,vertical,-forward);
                if tram {draw_tram(m,&f,d);}
                else {chair::draw(m,&f,d,line,t,sign,occupied);}
            }
        };
        // A departing group has a dedicated cabin. Leave a gap in the passing
        // chairs around its grip instead of drawing two benches in one place.
        for sign in [-1.,1.] {
            for j in 0..count {
                let phase=if tram {party.iter().find(on_line).map_or_else(
                    ||1.-((time/line.seconds)%2.-1.).abs(),|s|s.lift)
                }else{(time/line.seconds+j as f64/count as f64).fract()};
                if sign>0. && party.iter().filter(on_line).any(|s|(s.lift-phase).abs()*line.length<14.) {continue}
                draw(m,if sign>0. {phase}else{1.-phase},sign,false);
            }
        }
        let mut previous=None;
        for s in party.iter().filter(on_line) {
            if previous!=Some(s.lift) {draw(m,s.lift,1.,true);}
            previous=Some(s.lift);
        }
    }
}

mod bird;
mod cat;
mod sled;

pub(super) fn sled_camera(s:&super::Seat,aspect:f64)->guns_render::Camera {
    sled::camera(s,aspect)
}

pub(super) fn vehicle(m:&mut Mesh,s:&super::Seat,time:f64,helmet:bool) {
    if s.gear==super::SLED {return sled::sled(m,s,helmet)}
    let r=&s.rider;
    let snow=super::surface(r.x,r.z,false);
    let up=if s.gear>=super::HELI {v3(r.edge,1.,0.).unit()}else{v3(-snow.dx,1.,-snow.dz).unit()};
    let right=up.cross(V3::from_heading(r.yaw,0.)).unit();
    let f=Frame::basis(v3(r.x,r.y,r.z),right,up,right.cross(up));
    match s.gear {
        super::GROOM|super::CAT=>cat::cat(m,&f,s.gear==super::CAT,s.motor.tool,s.motor.distance,time),
        _=>{
            let landing=&s.motor.landing;
            let age=landing.on_pad();
            let outside=fans::charter::unload(m,f,landing.deck,age,time);
            bird::helicopter(m,&f,time,age,outside);
        }
    }
}

// The open mouth is on a swivel. Each cloth ring trails the previous
// one, with more sag in the lighter wind and more free motion at the tip.
pub(super) fn windsock(m:&mut Mesh,time:f64,air:super::breeze::Air) {
    use guns_core::math::{cos,sin,TAU};
    let (x,z)=(-184.,2475.);
    let ground=super::surface(x,z,air.storm);
    let [wx,_,wz]=air.at(x,ground.height+5.,z);
    let wind=v3(wx,0.,wz);
    let along=wind.unit_or(v3(0.,0.,-1.));
    let side=V3::UP.cross(along);
    let foot=v3(x,ground.height-0.4,z);
    let top=foot+V3::UP*5.6;
    beam(m,foot,top,0.065,COL_STEEL_DARK);
    let mouth=top+along*0.68;
    let sag=1.85/wind.length().max(1.);
    let ring=|i:usize| {
        let t=i as f64/10.;
        let phase=time*5.-t*5.5;
        let centre=mouth+along*(t*3.2)+side*(0.18*t*sin(phase))
            +V3::UP*(t*t*(0.085*cos(phase)-sag));
        let radius=0.44-t*0.27;
        std::array::from_fn::<_,10,_>(|j| {
            let a=j as f64*TAU/10.;
            centre+(side*cos(a)+V3::UP*sin(a))*radius
        })
    };
    let mut prev=ring(0);
    for i in [0,3,6,8] {beam(m,top,prev[i],0.012,COL_STEEL);}
    for i in 1..=10 {
        let next=ring(i);
        let color=if (i-1)%4<2 {[1.,0.104,0.009]}else{[0.95;3]};
        for j in 0..10 {
            let k=(j+1)%10;
            quad(m,prev[j],prev[k],next[k],next[j],color);
        }
        prev=next;
    }
}

// After an early release the chase camera can run through the tow
// while the skis fall beneath it. Cut away the already passed section
// as the camera eases in behind the pilot. Never cut a support contact.
fn tow_cut(s:&super::Seat,eye:V3)->f64 {
    use super::skyline::{ON,OFF};
    let r=&s.rider;
    if s.event.riding || r.z<ON || s.event.cable_metres>=OFF-ON-0.01 || eye.z>=r.z {
        return ON
    }
    let reveal=guns_core::math::smoothstep(s.flight.tow_view,0.18,0.92);
    (r.z+0.35+(eye.z-r.z-0.35)*reveal).max(ON)
}

pub(super) fn runout(m:&mut Mesh,party:&[Seat],eye:V3,time:f64) {
    if eye.z<2230. {return}
    for side in [-1.,1.] {
        let x=super::skyline::X+side*15.8;
        for i in 0..14 {
            let z=super::powered::FINISH-14.+i as f64*2.55;
            let p=v3(x,height(x,z),z);
            let q=v3(x,height(x,z+2.55),z+2.55);
            if !m.in_view_or_shadow(p+v3(0.,0.8,1.3),2.3) {continue}
            let up=V3::UP;
            beam(m,p,p+up*0.94,0.047,[0.035,0.054,0.108]);
            quad(m,p,p+up*0.77,q+up*0.77,q,if i%4==1 {[0.93,0.19,0.024]}else{[0.023,0.066,0.125]});
            quad(m,p+up*0.77,p+up*0.85,q+up*0.85,q+up*0.77,[0.98,0.44,0.03]);
        }
        fans::bank(m,party,eye,time,side,x,super::powered::FINISH-14.);
    }
}

// Suspended festival beacons, a dedicated stunt tow and spectators at the green.
pub(super) fn skyline(m:&mut Mesh,s:&super::Seat,party:&[super::Seat],eye:V3,time:f64,storm:bool) {
    use super::{breeze,height,skyline::{X,ON,OFF,GATES,RIM,cable}};
    use guns_core::math::{sin,cos,TAU};
    let orange=[1.,0.16,0.025];
    let navy=[0.013,0.052,0.11];
    let yellow=[1.,0.67,0.035];
    let teal=[0.01,0.63,0.59];
    let snow=[0.96,0.98,1.];
    let streamer=|m:&mut Mesh,root:V3,seed:f64| {
        let [x,y,z]=breeze::wind(root.x,root.y,root.z,s.ticks,storm);
        let mut a=root;
        for i in 1..=8 {
            let u=i as f64/8.;
            let wave=sin(time*7.-u*5.+seed);
            let b=root+v3(x+0.35*wave,y-0.55*u+0.35*wave,z)*u;
            let w=V3::UP*0.26;
            quad(m,a-w,a+w,b+w,b-w,if i%2==0 {snow}else{orange});
            a=b;
        }
    };
    if eye.z<145. {
        let start=super::skyline::START;
        let h=super::skyline::deck_height();
        let deck=Frame::yaw(v3(X,h,start),0.);
        fbox(m,&deck,-4.,4.,-0.44,-0.04,-16.,0.6,navy,true);
        fbox(m,&deck,-4.,4.,-0.04,0.,-16.,0.6,snow,false);
        for sign in [-1.,1.] {
            let x=3.9*sign;
            for z in [-15.,-10.,-5.,0.] {
                beam(m,deck.p(x,-6.,z),deck.p(x,1.15,z),0.085,navy);
                if z<0. {
                    beam(m,deck.p(x,1.15,z),deck.p(x,1.15,z+5.),0.08,orange);
                    beam(m,deck.p(x,-0.4,z),deck.p(x,-4.8,z+5.),0.07,COL_STEEL);
                }
            }
            beam(m,deck.p(x,0.,0.),deck.p(x,4.,0.),0.09,navy);
            streamer(m,deck.p(x,4.,0.),sign);
        }
    }
    for (i,[z,dx,y,radius]) in GATES.into_iter().enumerate() {
        if z<eye.z-60. || z>eye.z+380. {continue}
        let x=X+dx;
        let col=if s.event.brush.is_some_and(|b|b.gate==i) {yellow}
            else if i<s.event.next {navy}else if i==s.event.next {orange}else{teal};
        // A clean pass leaves the festival hardware taut. A brush gives one
        // obstacle a short, springy displacement after contact, with the
        // radial falloff keeping the opposite half of the frame steady.
        let brush=s.event.brush.filter(|b|b.gate==i).map(|b|{
            let age=f64::from(s.ticks.saturating_sub(b.tick))*super::DT;
            let settle=sin(age*14.)*(-age*4.2).exp()*b.force;
            (b.normal[0],b.normal[1],settle,b.outward)
        });
        let flex=|p:V3,center:V3| -> V3 {
            let Some((nx,ny,force,outward))=brush else{return p};
            let radial=p-center;
            let length=(radial.x*radial.x+radial.y*radial.y).sqrt().max(0.01);
            let toward=(radial.x/length*nx+radial.y/length*ny).max(0.);
            p+v3(nx*1.9*outward,ny*1.9*outward,1.4)*(force*toward*toward*toward*toward)
        };
        if y>0. {
            let o=v3(x,y,z);
            // Sewn inflatable tube. Keep the inside edge at the scored
            // radius. Narrow paired bands wrap all the way round the cloth.
            let far=(z-eye.z).abs()>95.;
            let tube:[(f64,f64);8]=std::array::from_fn(|j|{
                let a=TAU*j as f64/8.;
                (cos(a)*RIM*0.5,sin(a)*RIM*0.5)
            });
            let section=|u:f64| {
                let a=TAU*u/48.;
                let radial=v3(cos(a),sin(a),0.);
                let centre=flex(o+radial*(radius+RIM*0.5),o);
                tube.map(|(dr,dz)|centre+radial*dr+v3(0.,0.,dz))
            };
            let mut a=section(0.);
            for n in 0..48 {
                let u=n as f64;
                let mut stitch=|to:f64,colour| {
                    let b=section(to);
                    let step=if far {2}else{1};
                    for j in (0..8).step_by(step) {
                        let k=(j+step)%8;
                        let fabric=if (3..5).contains(&j) && colour==col {navy}else{colour};
                        quad(m,a[j],b[j],b[k],a[k],fabric);
                    }
                    a=b;
                };
                if far && n%6==0 {
                    stitch(u+1.,snow);
                    continue
                }
                if n%6==0 {
                    stitch(u+0.45,snow);
                    stitch(u+0.65,navy);
                    stitch(u+0.85,snow);
                }
                stitch(u+1.,col);
            }
            for side in [-1.,1.] {
                let p=flex(o+v3(side*(radius+0.85),0.,0.),o);
                streamer(m,p,z+side);
                let foot=x+side*(radius+0.85);
                let anchor=v3(foot,height(foot,z),z);
                beam(m,p,anchor,0.046,navy);
                beam(m,anchor,anchor+V3::UP*2.4,0.19,col);
            }
        }else{
            for side in [-1.,1.] {
                let p=v3(x+side*radius,height(x+side*radius,z),z);
                let (bend,outward)=brush.map_or((0.,1.),|(nx,_,force,outward)|(force*(side*nx).max(0.),outward));
                let mast=|h:f64| {
                    let a=bend*(0.5+0.22*h);
                    p+v3(side*outward*0.28*sin(a),cos(a),0.96*sin(a))*h
                };
                for n in 0..4 {beam(m,mast(n as f64),mast((n+1) as f64),0.12,navy);}
                let outer=v3(side*1.65,0.,0.);
                for j in 0..4 {
                    let lower=1.+j as f64*0.7;
                    let upper=lower+0.7;
                    let a=mast(lower);
                    let b=mast(upper);
                    quad(m,a,b,b+outer,a+outer,if j==2 {snow}else{col});
                }
            }
        }
    }
    if eye.z<OFF+50. && eye.z>ON-420. {
        // The tow owns the loaded curve. The renderer samples the exact same
        // nodes as the contact solver, so a sag never separates from the ski.
        let active=||party.iter().filter(|seat|seat.event.active);
        let cut=tow_cut(s,eye);
        let n=super::tow::N;
        for i in 0..n {
            let u=i as f64/n as f64;
            let v=(i+1) as f64/n as f64;
            let (z0,z1)=(ON+(OFF-ON)*u,ON+(OFF-ON)*v);
            for seat in active() {
                // The other player may still be riding alongside us.
                let z0=if seat.event.riding {z0}else{z0.max(cut)};
                if z0>=z1 {continue}
                let top=|z|seat.event.tow.point(z)-V3::UP*0.055;
                cable_tube(m,top(z0),top(z1),0.055,i%8==0);
            }
            let z0=z0.max(cut);
            if z0>=z1 {continue}
            let back=|z|v3(X+5.,cable(z)-0.07,z);
            beam(m,back(z0),back(z1),0.032,COL_STEEL_DARK);
        }
        for z in [ON,(ON+OFF)*0.5,OFF] {
            if z+0.5<cut && (z-eye.z).abs()<1.5 {continue}
            let cross=v3(X,cable(z)-0.64,z);
            let post=cross+v3(3.,0.,0.);
            let foot=v3(post.x,height(post.x,z)-0.4,z);
            let frame=Frame::yaw(cross,0.);
            fbox(m,&frame,2.83,3.17,foot.y-post.y,0.06,-0.18,0.18,navy,true);
            fbox(m,&frame,-0.34,5.34,-0.12,0.04,-0.16,0.16,navy,true);
            for i in 0..4 {
                let h= -0.28-i as f64*0.20;
                if post.y+h>foot.y {fbox(m,&frame,2.81,3.19,h-0.14,h,-0.19,0.19,orange,false);}
            }
            for dx in active().map(|seat|seat.event.tow.lane).chain([5.]) {
                let joint=cross+v3(dx,0.,0.);
                beam(m,joint,post-V3::UP*(post.y-foot.y).min(1.2),0.06,COL_STEEL);
                fbox(m,&frame,dx-0.15,dx+0.15,0.04,0.14,-0.53,0.53,yellow,true);
                for offset in [-0.38,0.,0.38] {
                    let at=z+offset;
                    let h=cable(z)+super::skyline::tangent(z)*offset-0.28;
                    let hub=v3(X+dx,h,at);
                    beam(m,joint+v3(0.,0.12,offset),hub,0.055,COL_STEEL_DARK);
                    tow_roller(m,hub);
                }
            }
        }
        for sign in [-1.,1.] {
            let edge=if sign>0. && party.len()>1 && party[1].event.active {super::tow::SECOND}else{0.};
            let p=v3(X+edge+sign*2.25,cable(ON)-0.055,ON);
            beam(m,v3(p.x,height(p.x,p.z),p.z),p+V3::UP*2.8,0.14,orange);
            streamer(m,p+V3::UP*2.8,sign);
        }
        for s in active().filter(|seat|seat.event.tow.trail>0) {
            let loaded=|z:f64|s.event.tow.point(z)-V3::UP*0.055;
            // A short fan of flecks leaves the tail, falls away and
            // trails behind the base. No new particles while paused.
            for n in 0..13 {
                let ticks=(s.ticks+3*n)%37;
                if ticks<37-s.event.tow.trail {continue}
                let age=f64::from(ticks)*super::DT;
                let at=s.rider.z-s.rider.vz*age-0.43;
                if at<ON {continue}
                let phase=f64::from(n)*2.4;
                let v=v3(1.84*cos(phase),0.2+0.95*sin(phase),0.32);
                let p=loaded(at)+V3::UP*0.065+v*age-V3::UP*(4.905*age*age);
                let tail=p+(v-V3::UP*(9.81*age))*0.026;
                let width=0.013*(1.-age*2.);
                beam(m,p,tail,width,if n%3==1 {yellow}else{snow});
            }
        }
    }
    if eye.z<2140. {return}
    for sign in [-1.,1.] {
        let x=X+sign*14.8;
        for j in 0..18 {
            let z=2454.+j as f64*2.55;
            let p=v3(x,height(x,z),z);
            let q=v3(x,height(x,z+2.55),z+2.55);
            if !m.in_view_or_shadow(p+v3(0.,1.9,1.3),3.31) {continue}
            let face=|t,y|p.lerp(q,t)+V3::UP*y;
            let sail=if j%4==1 {orange}else{navy};
            let hem=[0.10,0.26,0.31];
            for (y0,y1,c) in [(-0.035,0.13,hem),(0.13,0.767,sail),(0.767,0.82,orange),(0.82,0.865,navy)] {
                quad(m,face(0.,y0),face(0.,y1),face(1.,y1),face(1.,y0),c);
            }
            beam(m,p,p+V3::UP*0.93,0.037,navy);
            if j%4==3 {
                let mark=|t,y|face(t,y)-V3::RIGHT*(sign*0.012);
                for (a,b,h) in [(0.258,0.55,0.682),(0.46,0.742,0.558)] {
                    let top=0.5*(a+b);
                    quad(m,mark(a,0.273),mark(a+0.044,0.273),mark(top+0.021,h),mark(top-0.021,h),snow);
                    quad(m,mark(top-0.021,h),mark(top+0.021,h),mark(b,0.273),mark(b-0.044,0.273),snow);
                }
            }
            if j%6==0 {
                beam(m,p,p+V3::UP*4.,0.048,navy);
                streamer(m,p+V3::UP*4.,z);
            }
        }
        fans::draw(m,party,eye,time,sign,x);
    }
}

#[test]
fn early_release_keeps_the_wire_clear_of_the_chase_view() {
    use super::{Seat,PARK,skyline::{ON,OFF}};
    let mut s=Seat::new(2,-1.6);
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    s.rider.z=ON+26.;
    let eye=v3(s.rider.x,s.rider.y,s.rider.z-14.);
    s.event.riding=true;
    assert_eq!(tow_cut(&s,eye),ON);
    s.event.riding=false;
    s.event.cable_metres=26.;
    let mut last=eye.z;
    for n in 0..=80 {
        s.flight.tow_view=1.-n as f64/80.;
        let cut=tow_cut(&s,eye);
        assert!(cut>=last-1e-6 && cut-last<0.4);
        last=cut;
    }
    assert!(last>s.rider.z);
    s.rider.z=OFF+1.;
    s.event.cable_metres=OFF-ON;
    assert_eq!(tow_cut(&s,eye),ON);
}

#[test]
fn both_rooflines_and_the_porches_are_clear_of_spruce() {
    // From the chair at Ted's Express the shorter of these two trees
    // used to show through the snow cap on the first lodge.
    assert!(under_eaves(-132.472,2315.385,0.));
    assert!(under_eaves(-140.678,2321.193,0.));
    for site in sites() {
        let mut mesh=Mesh::default();
        lodge::draw(&mut mesh,&site.frame,site.w,site.h,site.hotel,true);
        for &[[x,_,z],_,_] in mesh.streams()[0] {
            assert!(under_eaves(x.into(),z.into(),0.001),"{x} {z}");
        }
        let p=site.frame.p(0.,0.,-12.);
        assert!(!under_eaves(p.x,p.z,0.1),"cleared beyond the back wall {p:?}");
    }
}
