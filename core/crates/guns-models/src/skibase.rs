//! Shared survey for the land mesh, traffic and collision.
use guns_core::{math::{sin,smoothstep},v3,V3};
use crate::lodge::{Frame,DRIFT,quad};

#[derive(Clone,Copy)]
pub struct Base {
    pub name: &'static str,
    pub centre: [f64;2],
    pub yaw: f64,
    pub width: f64,
    pub height: f64,
    pub station: [f64;2],
    pub tower: [f64;2],
}

pub const BASES: [Base;2] = [
    Base { name:"Hilltop chalet",centre:[-32026.,-18604.],yaw:2.96,width:10.,height:5.,
        station:[-32003.,-18615.],tower:[-31905.,-18535.] },
    Base { name:"Alyeska day lodge",centre:[2052.,-39182.],yaw:-0.55,width:18.,height:7.,
        station:[2095.,-39173.],tower:[2142.,-39440.] },
];

impl Base {
    pub fn frame(self, height: impl Fn(f64,f64)->f64) -> Frame {
        let [x,z] = self.centre;
        let mut f = Frame::yaw(v3(x,0.,z),self.yaw);
        let foot = f.p(0.,0.,13.6);
        f.o.y = height(foot.x,foot.z)+1.62;
        f
    }

    pub fn axis(self) -> V3 {
        v3(self.tower[0]-self.station[0],0.,self.tower[1]-self.station[1]).unit()
    }
}

use crate::lodge::{Mesh,fbox};
use guns_core::math::{PI,TAU,sin_cos};

pub const RADIUS:f64 = 3.5;
pub const HANGER:f64 = 3.2;
const STEEL:[f32;3] = [0.065,0.10,0.14];
const RED:[f32;3] = [0.76,0.048,0.018];

/// One pair of ropes, from the loading wheel to the first crossarm in the landscape.
pub struct Line {
    pub frame:Frame,
    pub heads:Vec<V3>,
    pub hut:V3,
}

impl Base {
    pub fn line(self, height:impl Fn(f64,f64)->f64) -> Line {
        let [x,z] = self.station;
        let axis = self.axis();
        let frame = Frame::basis(v3(x,height(x,z),z),V3::UP.cross(axis),V3::UP,axis);
        let end = v3(self.tower[0],0.,self.tower[1]);
        let length = (end-frame.o).flat().length();
        let spans = (length/42.).ceil() as usize;
        let mut heads = vec![frame.p(0.,4.65,0.)];
        for i in 1..=spans {
            let at = frame.p(0.,0.,length*i as f64/spans as f64);
            heads.push(v3(at.x,height(at.x,at.z)+12.,at.z));
        }
        let p = frame.p(if x<0. { 8. } else { -8. },0.,0.);
        Line { frame,heads,hut:v3(p.x,height(p.x,p.z),p.z) }
    }
}

fn beam(m:&mut impl Mesh, a:V3, b:V3, r:f64, color:[f32;3]) {
    let dir = (b-a).unit();
    let x = dir.cross(V3::UP).unit_or(v3(1.,0.,0.));
    let f = Frame::basis(a,x,dir.cross(x),dir);
    fbox(m,&f,-r,r,-r,r,0.,(b-a).length(),color,true);
}

impl Line {
    pub fn draw(&self,m:&mut impl Mesh,origin:V3) {
        let f = Frame { o:self.frame.o-origin,..self.frame };
        let p = |x,y,z| f.p(x,y,z);
        let h = self.heads[0]-origin;
        for sign in [-1.,1.] {
            let x = sign*5.4;
            fbox(m,&f,x-0.32,x+0.32,-2.,5.7,-0.43,0.43,STEEL,true);
            fbox(m,&f,x-0.49,x+0.49,-1.,1.45,-0.56,0.56,RED,true);
            beam(m,p(x,3.8,0.),p(x*0.68,5.7,0.),0.17,STEEL);
        }
        fbox(m,&f,-6.,6.,5.45,6.35,-0.72,0.72,RED,true);
        fbox(m,&f,-6.1,6.1,6.35,6.55,-0.82,0.82,[0.84,0.91,1.],true);
        fbox(m,&f,-0.48,0.48,4.24,5.6,-0.48,0.48,STEEL,true);
        let rim = |i| {
            let (s,c) = sin_cos(TAU*f64::from(i)/24.);
            h+(f.rx*s+f.rz*c)*RADIUS
        };
        for i in 0..24 {
            beam(m,rim(i),rim(i+1),0.17,RED);
            if i%3==0 { beam(m,h,rim(i),0.105,STEEL); }
        }
        let hut = Frame { o:self.hut-origin,..f };
        fbox(m,&hut,-1.7,1.7,-1.,2.9,-1.8,1.8,crate::lodge::BOARDS,true);
        fbox(m,&hut,-1.72,1.72,1.1,2.52,-1.82,1.82,crate::lodge::DAY_GLASS,true);
        for x in [-1.66,0.,1.66] {
            for z in [-1.8,1.8] { fbox(m,&hut,x-0.09,x+0.09,0.,3.,z-0.12,z+0.12,STEEL,true); }
        }
        fbox(m,&hut,-2.,2.,2.85,3.12,-2.2,2.2,crate::lodge::TRIM,true);
        fbox(m,&hut,-2.09,2.09,3.12,3.38,-2.29,2.29,DRIFT,true);
        for (i,pair) in self.heads.windows(2).enumerate() {
            let [a,b] = [pair[0]-origin,pair[1]-origin];
            if i>0 {
                beam(m,a-V3::UP*14.,a,0.34,STEEL);
                beam(m,a-f.rx*4.2,a+f.rx*4.2,0.3,RED);
                for sign in [-1.,1.] {
                    beam(m,a-V3::UP*2.,a+f.rx*(sign*2.7),0.1,STEEL);
                }
            }
            for sign in [-1.,1.] {
                let d = f.rx*(sign*RADIUS);
                beam(m,a+d,b+d,0.07,STEEL);
            }
        }
    }

    /// The return side rounds the wheel at the same linear speed as the haul rope.
    pub fn chair(&self, distance:f64) -> (V3,V3) {
        let arc = PI*RADIUS;
        let x = self.frame.rx;
        let z = self.frame.rz;
        if distance.abs()<=arc*0.5 {
            let (s,c) = sin_cos(distance/RADIUS);
            return (self.heads[0]+(x*s-z*c)*RADIUS,x*c+z*s);
        }
        let mut along = distance.abs()-arc*0.5;
        let sign = distance.signum();
        for pair in self.heads.windows(2) {
            let span = (pair[1]-pair[0]).length();
            if along <= span {
                return (pair[0].lerp(pair[1],along/span)+x*(RADIUS*sign),z*sign);
            }
            along -= span;
        }
        (*self.heads.last().unwrap()+x*(RADIUS*sign),z*sign)
    }
}

impl Base {
    /// Last forty metres, across the contours to the foot of the loading area.
    pub fn run(self) -> Frame {
        if self.station[0]<0. {
            Frame::yaw(v3(-32011.,0.,-18613.),-0.61)
        } else {
            Frame::yaw(v3(2077.,0.,-39170.),3.04)
        }
    }

    pub fn finish(self,m:&mut impl Mesh,origin:V3,height:impl Fn(f64,f64)->f64) {
        let f = self.run();
        let p = |x,z| {
            let at = f.p(x,0.,z);
            at+V3::UP*(height(at.x,at.z)+0.085)-origin
        };
        for j in 0..20 {
            let z = 2.*f64::from(j);
            for i in -12..12 {
                let x = f64::from(i)*0.45;
                let snow = if i%2==0 { [0.83,0.89,0.98] } else { [0.73,0.81,0.96] };
                crate::lodge::quad(m,p(x,z),p(x,z+2.),p(x+0.45,z+2.),p(x+0.45,z),snow);
            }
            for sign in [-1.,1.] {
                let x = sign*5.4;
                let edge = |z| p(x+sign*0.42,z)+V3::UP*0.16;
                crate::lodge::quad(m,p(x,z),p(x,z+2.),edge(z+2.),edge(z),[0.6,0.74,0.9]);
            }
        }
    }

    pub fn fence(self,m:&mut impl Mesh,origin:V3,height:impl Fn(f64,f64)->f64) {
        let f = self.run();
        let p = |x,z| {
            let at = f.p(x,0.,z);
            at+V3::UP*height(at.x,at.z)-origin
        };
        let orange = [0.98,0.17,0.01];
        // Tensioned webbing is flat. Show the same tape from either side of the fence.
        let tape = |m:&mut dyn FnMut([V3;4]),a:V3,b:V3,r:V3| {
            m([a-r,a+r,b+r,b-r]);
            m([b-r,b+r,a+r,a-r]);
        };
        for i in 0..=5 {
            let z = f64::from(i)*4.;
            let a = p(-5.4,z);
            beam(m,a-V3::UP*0.3,a+V3::UP*1.35,0.055,RED);
            if i<5 {
                let b = p(-5.4,z+4.);
                let mut strip = |[a,b,c,d]:[V3;4]| crate::lodge::quad(m,a,b,c,d,orange);
                for y in [0.24,0.5,0.76,1.02] {
                    tape(&mut strip,a+V3::UP*y,b+V3::UP*y,V3::UP*0.036);
                }
                for j in 0..8 {
                    let foot = a.lerp(b,f64::from(j)/8.);
                    tape(&mut strip,foot+V3::UP*0.24,foot+V3::UP*1.02,f.rz*0.024);
                }
            }
        }
        for i in 0..4 {
            let at = p(5.4,6.+9.*f64::from(i));
            beam(m,at-V3::UP*0.3,at+V3::UP*2.35,0.043,STEEL);
            let a = at+V3::UP*2.3;
            let b = a+f.rx*1.18-V3::UP*0.18;
            for side in [true,false] {
                let (u,v) = if side { (a,b) } else { (b,a) };
                crate::lodge::quad(m,u,v,v-V3::UP*0.58,u-V3::UP*0.58,if i%2==0 { RED } else { [0.02,0.28,0.76] });
            }
        }
    }
}

const LOG:[f32;3] = [0.087,0.038,0.019];

fn log(m:&mut impl Mesh, a:V3, b:V3, radius:f64) {
    let along = (b-a).unit();
    let u = along.cross(V3::UP).unit_or(v3(1.,0.,0.));
    let v = along.cross(u);
    let offset = |i| {
        let (s,c) = sin_cos(TAU*f64::from(i)/10.);
        (u*c+v*s)*radius
    };
    for i in 0..10 {
        let (p,q) = (offset(i),offset((i+1)%10));
        quad(m,a+p,a+q,b+q,b+p,LOG);
        m.tri(a,a+q,a+p,LOG);
        m.tri(b,b+p,b+q,LOG);
    }
}

fn ridge(m:&mut impl Mesh, f:&Frame) {
    // The valleys stay above the beam, leaving one solid piece between the peaks.
    let outline = [(-3.4,6.39),(-1.85,7.63),(-1.04,7.10),(0.,8.01),
        (1.22,7.04),(1.83,7.51),(3.4,6.39)];
    let snow = [0.,0.43,0.,0.66,0.,0.41,0.];
    let white = [0.87,0.92,1.];
    for i in 0..6 {
        let ((x,y),(u,v)) = (outline[i],outline[i+1]);
        let (a,b) = (y-snow[i],v-snow[i+1]);
        for side in [-1.,1.] {
            let z = 0.19*side;
            let face = |x,y| f.p(x,y,z);
            let mut board = [face(x,6.22),face(u,6.22),face(u,b),face(x,a)];
            let mut cap = [face(x,a),face(u,b),if a<y {face(x,y)} else {face(u,v)}];
            if side<0. { board.reverse(); cap.reverse(); }
            quad(m,board[0],board[1],board[2],board[3],LOG);
            m.tri(cap[0],cap[1],cap[2],white);
        }
        quad(m,f.p(x,y,-0.19),f.p(x,y,0.19),f.p(u,v,0.19),f.p(u,v,-0.19),white);
    }
}

impl Base {
    pub fn gate(self,height:impl Fn(f64,f64)->f64) -> Frame {
        let (x,z,heading) = if self.station[0]<0. { (-32030.,-18654.,0.12) } else { (2054.,-39115.,PI) };
        Frame::yaw(v3(x,height(x,z),z),-heading)
    }

    pub fn entrance(self,m:&mut impl Mesh,origin:V3,height:impl Fn(f64,f64)->f64) {
        let mut f = self.gate(&height);
        f.o -= origin;
        let iron = [0.023,0.027,0.033];
        for sign in [-1.,1.] {
            // The cleared lot ends at two low berms, with an open centre aisle.
            let section = |i:i32| {
                let centre = f.p(sign*23.,0.,2.+2.5*f64::from(i));
                let ground = height(centre.x+origin.x,centre.z+origin.z)-origin.y;
                let top = if i==0 || i==8 { 0.05 } else { 0.66+0.07*f64::from(i%3) };
                let foot = v3(centre.x,ground,centre.z);
                [foot-f.rx*1.1-V3::UP*0.25,foot-f.rx*0.29+V3::UP*top,
                    foot+f.rx*0.29+V3::UP*top,foot+f.rx*1.1-V3::UP*0.25]
            };
            for i in 0..8 {
                let (a,b) = (section(i),section(i+1));
                for j in 0..3 {
                    crate::lodge::quad(m,a[j],b[j],b[j+1],a[j+1],[0.44,0.48,0.50]);
                }
            }
            if self.station[0]>0. {
                // Leave gaps for the cross aisle and for the cars beside the lodge.
                // What a plough leaves swells and sinks along its length, and runs out to nothing at both ends.
                let mut prev: Option<[V3;6]> = None;
                for i in 0..=20 {
                    let z = 19.+f64::from(i)*0.64;
                    let x = sign*(14.9+0.34*sin(z*0.9));
                    let at = f.p(x,0.,z);
                    let y = height(at.x+origin.x,at.z+origin.z)-origin.y-f.o.y;
                    let end = smoothstep(f64::from(i.min(20-i)),0.,4.);
                    let top = end*(0.86+0.13*sin(z*1.7+sign)+0.07*sin(z*3.1+1.3));
                    let next = [(-1.7,-0.22),(-1.05,0.45*top),(-0.42,0.91*top),(0.2,top),(0.88,0.62*top),(1.7,-0.22)]
                        .map(|(side,up)| f.p(x+side,y+up,z));
                    if let Some(last) = prev {
                        for j in 0..5 {
                            quad(m,last[j],next[j],next[j+1],last[j+1],DRIFT);
                        }
                    }
                    prev = Some(next);
                    if i%8==2 {
                        let u = x-sign*0.8;
                        fbox(m,&f,u-0.052,u+0.052,y-0.3,y+1.84,z-0.052,z+0.052,RED,false);
                        fbox(m,&f,u-0.058,u+0.058,y+1.45,y+1.66,z-0.058,z+0.058,DRIFT,false);
                    }
                }
            }
            let x = sign*9.;
            log(m,f.p(x,1.26,0.),f.p(x,6.34,0.),0.30);
            fbox(m,&f,x-0.51,x+0.51,-3.,1.4,-0.49,0.49,[0.25,0.24,0.22],true);
            log(m,f.p(x,3.8,0.),f.p(x*0.75,6.,0.),0.17);
            // Hang the lantern from a short iron arm on the approach side.
            beam(m,f.p(x,4.14,0.),f.p(x,4.14,-0.74),0.042,iron);
            beam(m,f.p(x,4.14,-0.59),f.p(x,3.83,-0.59),0.032,iron);
            fbox(m,&f,x-0.21,x+0.21,3.16,3.76,-0.8,-0.38,[1.,0.60,0.21],false);
            for y in [3.1,3.76] {
                fbox(m,&f,x-0.28,x+0.28,y,y+0.08,-0.87,-0.31,iron,true);
            }
            for dx in [-0.21,0.21] {
                for z in [-0.8,-0.38] {
                    let u = x+dx;
                    crate::lodge::wall_ring(m,&f,u-0.026,u+0.026,3.18,3.76,z-0.026,z+0.026,iron);
                }
            }
        }
        log(m,f.p(-10.,6.05,0.),f.p(10.,6.05,0.),0.39);
        fbox(m,&f,3.36,10.,6.35,6.49,-0.26,0.26,DRIFT,false);
        fbox(m,&f,-10.,-3.36,6.35,6.49,-0.26,0.26,DRIFT,false);
        ridge(m,&f);
    }

    pub fn racks(self,m:&mut impl Mesh,origin:V3,height:impl Fn(f64,f64)->f64,gear:bool) {
        let f = self.frame(&height);
        for sign in [-1.,1.] {
            let x = sign*5.7;
            let at = f.p(x,0.,11.7);
            let foot = height(at.x,at.z)-origin.y;
            let r = Frame { o:v3(at.x-origin.x,foot,at.z-origin.z),..f };
            if !gear {
                for u in [-1.6,1.6] {
                    fbox(m,&r,u-0.07,u+0.07,-0.6,1.12,-0.08,0.08,STEEL,true);
                }
                fbox(m,&r,-1.7,1.7,0.92,1.08,-0.09,0.09,[0.22,0.10,0.04],true);
            } else {
                fbox(m,&r,-1.72,1.72,1.08,1.17,-0.12,0.12,DRIFT,false);
                for i in 0..10 {
                    let x = -1.32+0.28*i as f64;
                    let y = if i<8 { 1.76 } else { 1.43 };
                    let r0 = if i<8 { 0.058 } else { 0.115 };
                    let color = [RED,STEEL,[0.06,0.65,0.6],[0.94,0.47,0.01]][i/2%4];
                    // A thin shovel turns up from each running surface.
                    let width = r.rx*r0;
                    let a = r.p(x,-0.25,0.39);
                    let b = r.p(x+0.11,y,0.06);
                    let c = r.p(x+0.12,y+0.12,0.14);
                    for d in [width,-width] {
                        quad(m,a-d,a+d,b+d,b-d,color);
                        quad(m,b-d,b+d,c+d*0.76,c-d*0.76,color);
                    }
                }
            }
        }
    }
}
