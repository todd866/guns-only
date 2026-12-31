//! The two banks share a sight line to the riders, independent of which
//! pane draws them. Each spectator has a stance, a gesture and a reaction time.
use super::{Frame,Mesh,V3,v3,quad,fbox};
pub(super) mod charter;
use super::super::{Seat,Phase,height};
use guns_core::math::{sin,cos,atan2,smoothstep};

type Rgb=[f32;3];
const INK:Rgb=[0.014,0.032,0.070];
const WOOL:Rgb=[0.83,0.78,0.63];
const COATS:[Rgb;10]=[
    [0.87,0.115,0.028],[0.013,0.24,0.23],[0.91,0.47,0.037],[0.033,0.071,0.151],[0.45,0.036,0.052],
    [0.14,0.32,0.49],[0.91,0.74,0.50],[0.20,0.072,0.135],[0.049,0.16,0.099],[0.023,0.24,0.51],
];
const FACES:[Rgb;5]=[[0.65,0.35,0.19],[0.77,0.44,0.30],[0.28,0.12,0.069],[0.92,0.55,0.38],[0.49,0.25,0.129]];

#[derive(Clone,Copy,PartialEq)]
enum Action {Clap,Wave,Photo,Flag,Fists}

struct Fan {
    foot:V3,
    bank:f64,
    seed:f64,
    scale:f64,
    coat:Rgb,
    trim:Rgb,
    hat:Rgb,
    skin:Rgb,
    action:Action,
    right:usize,
    pom:bool,
    goggles:bool,
}

impl Fan {
    fn new(bank:f64,i:usize,z:f64,x:f64)->Self {
        let idx=i+if bank<0. {1}else{49};
        let n=(idx*91+idx*idx*17)%173;
        let seed=idx as f64*2.413;
        let x=x+bank*(0.96+0.34*cos(seed*1.16));
        let z=z+sin(seed*0.73)*0.11;
        let action=match n%11 {
            0|5|10=>Action::Clap,1|6|8=>Action::Wave,2|9=>Action::Photo,4=>Action::Flag,_=>Action::Fists,
        };
        let trim=if n%3==1 {WOOL}else{COATS[(idx*3+5)%10]};
        Self{foot:v3(x,height(x,z),z),bank,seed,action,
            scale:if idx%7==2 {0.78+0.032*sin(seed)}else{1.+0.079*cos(seed)},
            coat:COATS[n%10],trim,hat:if n%4<2 {INK}else{trim},skin:FACES[(idx/3+n)%5],
            right:idx%2,pom:n%3!=2,goggles:!n.is_multiple_of(3)}
    }

    fn attention(&self,party:&[Seat])->(V3,f64) {
        let across=v3(-self.bank,0.,0.);
        let mut gaze=across*0.10;
        let mut energy=0_f64;
        for s in party {
            if !(s.event.active || s.drone.active) || !matches!(s.phase,Phase::Riding|Phase::Finish) {continue}
            let r=&s.rider;
            let delta=v3(r.x,r.y+1.1,r.z)-self.foot-V3::UP*(1.53*self.scale);
            let d=delta.length();
            let sight=1.-smoothstep(d,100.,210.);
            let mut pull=0.;
            if s.phase==Phase::Finish {
                // The nearest people recognise the landing first. An
                // answering wave ripples along the rail, then dies away.
                let delay=(delta.z.abs()*1.75+10.*(1.+sin(self.seed))).min(92.);
                let e=&s.event;
                let landing=if s.drone.active {
                    let t=s.stop.as_ref().map_or(0.,|stop|f64::from(stop.age))-delay;
                    smoothstep(t,0.,32.)*(1.-smoothstep(t,215.,485.))
                }else{smoothstep(f64::from(e.celebration)-delay,0.,37.)*e.applause};
                let a=f64::from(e.wave)-delay;
                let reply=smoothstep(a,27.,66.)*(1.-smoothstep(a,174.,287.));
                pull=(1.46*landing).max(reply).min(1.)*sight;
                energy=energy.max(pull);
            }
            let weight=if s.phase==Phase::Finish {0.5+2.5*pull}else{1.};
            gaze+=delta.unit_or(across)*(weight*sight/(1.+d*0.012));
        }
        (gaze.unit_or(across),energy)
    }
}

#[derive(Clone,Copy)]
struct Pose {
    boots:[V3;2],
    knees:[V3;2],
    hips:[V3;2],
    body:Frame,
    head:Frame,
    arms:[[V3;3];2],
}

// Solve the bend on a preferred plane at a constant sleeve or trouser
// length. A fully outstretched arm still has a little room in the elbow.
fn chain(start:V3,goal:V3,pole:V3,len:f64)->[V3;3] {
    let line=goal-start;
    let axis=line.unit_or(V3::UP);
    let bend=pole.reject(axis).unit_or(V3::RIGHT);
    let half=(line.length()*0.5).clamp(0.001,0.997*len);
    [start,start+axis*half+bend*(len*len-half*half).sqrt(),start+axis*(half*2.)]
}

fn lean(f:Frame,a:f64)->Frame {
    Frame::basis(f.o,f.rx,f.ry*cos(a)+f.rz*sin(a),f.rz*cos(a)-f.ry*sin(a))
}

fn pose(f:&Fan,party:&[Seat],time:f64)->Pose {
    let (look,energy)=f.attention(party);
    let size=f.scale;
    let pace=5.52+1.19*cos(f.seed*3.71);
    let t=f.seed+time*pace;
    let breath=sin(time*2.49+f.seed);
    let feet=Frame::yaw(f.foot,f.bank*std::f64::consts::FRAC_PI_2+0.10*sin(f.seed));
    let yaw=atan2(-look.dot(feet.rx),look.dot(feet.rz)).clamp(-1.32,1.32);
    let bounce=energy*(0.055*cos(t*1.42)-0.007);
    let sway=0.026*breath+energy*0.045*sin(t);
    let boots=[-1.,1.].map(|side|{
        let mut b=feet.p(size*side*0.142,0.,size*side*0.064*cos(f.seed));
        b.y=height(b.x,b.z)+size*0.094;
        b
    });
    let pivot=feet.p(size*sway,size*(0.866+bounce+0.009*breath),size*(-0.05+0.018*breath));
    let body=lean(Frame::yaw(pivot,f.bank*std::f64::consts::FRAC_PI_2+yaw*0.46),0.121-0.085*energy+0.033*breath);
    let hips=[-1.,1.].map(|d|body.p(d*0.103*size,0.,0.));
    let knees=std::array::from_fn(|i|chain(boots[i],hips[i],feet.rz,0.442*size)[1]);
    let hat=body.p(0.,0.665*size,0.024*size);
    let pitch=atan2(look.y,look.x.hypot(look.z)).clamp(-0.2,0.76);
    let head=lean(Frame::yaw(hat,f.bank*std::f64::consts::FRAC_PI_2+yaw),
        -pitch+0.034*breath+energy*0.065*cos(t*1.42));
    let arms=std::array::from_fn(|i|{
        let d=if i==0 {-1.}else{1.};
        let shoulder=body.p(size*d*0.195,size*0.438,0.);
        let high=i==f.right;
        let rest=body.p(size*d*0.24,size*(0.163+0.038*breath),size*0.264);
        let overhead=|x,y,z|body.p(x*size,y*size,z*size);
        let target=match f.action {
            Action::Clap=>{
                // Palm pads meet on the centre plane. Pause in contact.
                let gap=(0.5+0.5*sin(t*2.89)).max(0.12)-0.12;
                overhead(d*(0.056+0.25*gap),0.43+0.10*energy,0.389)
            }
            Action::Photo=>head.p(d*size*0.105,-0.033*size,0.268*size),
            Action::Flag if high=>overhead(d*(0.333+0.165*cos(t)),0.73+0.055*sin(t),0.21),
            Action::Wave if high=>overhead(d*(0.273+0.262*sin(t*1.7)),0.9-0.071*cos(t*3.4),0.16),
            Action::Fists=>overhead(d*0.356,0.812+0.122*sin(t*1.35+d*0.36),0.142),
            _=>overhead(d*0.32,0.365+0.093*sin(t),0.26),
        };
        let amount=match f.action {Action::Photo=>1.,Action::Flag if high=>0.56+energy*0.44,
            Action::Clap=>0.17+0.83*energy,_=>energy};
        let pole=body.rx*(0.68*d)-V3::UP-body.rz*0.38;
        chain(shoulder,rest.lerp(target,amount),pole,0.294*size)
    });
    Pose{boots,knees,hips,body,head,arms}
}

// Tailored cross sections. The surface normals are shared around each
// sleeve, including at the change of colour on a cuff or hat.
fn coat<const N:usize>(m:&mut Mesh,f:Frame,s:f64,rows:&[(f64,f64,f64,Rgb)]) {
    let ring=|i:usize|{
        let (y,w,d,_)=rows[i];
        let a=rows[i.saturating_sub(1)];
        let b=rows[(i+1).min(rows.len()-1)];
        std::array::from_fn::<_,N,_>(|j|{
            let (x,z)=(j as f64*std::f64::consts::TAU/N as f64).sin_cos();
            let slope=(x*x*(b.1-a.1)+z*z*(b.2-a.2))/(b.0-a.0);
            let n=(f.rx*x+f.rz*(z*w/d)-f.ry*slope).unit_or(f.ry);
            (f.p(x*w*s,y*s,z*d*s),n)
        })
    };
    let mut a=ring(0);
    for (i,r) in rows.iter().enumerate().skip(1) {
        let b=ring(i);
        for j in 0..N {
            let k=(j+1)%N;
            m.outerwear([a[j],a[k],b[j]],r.3,false);
            m.outerwear([b[j],a[k],b[k]],r.3,false);
        }
        a=b;
    }
}

fn narrow(m:&mut Mesh,a:V3,b:V3,r:f64,end:f64,c:Rgb) {
    let axis=(b-a).unit_or(V3::UP);
    let right=if axis.z.abs()<0.8 {axis.cross(V3::FORWARD)}else{axis.cross(V3::UP)}.unit_or(V3::RIGHT);
    let frame=Frame::basis(a,right,axis,right.cross(axis));
    coat::<5>(m,frame,1.,&[(-0.34*r,r,r,c),((b-a).length()+0.31*end,end,end,c)]);
}

fn glove(m:&mut Mesh,p:V3,axis:V3,s:f64,c:Rgb) {
    let right=if axis.z.abs()<0.8 {axis.cross(V3::FORWARD)}else{axis.cross(V3::UP)}.unit_or(V3::RIGHT);
    let f=Frame::basis(p,right,axis,right.cross(axis));
    coat::<5>(m,f,s,&[(-0.061,0.046,0.046,c),(0.019,0.065,0.051,c),(0.082,0.003,0.003,c)]);
}

fn pennant(m:&mut Mesh,p:V3,r:V3,f:&Fan,time:f64) {
    let size=f.scale;
    let top=p+V3::UP*(0.59*size)+r*(0.077*sin(f.seed+time*3.1));
    narrow(m,p-V3::UP*0.16,top,0.012,0.010,INK);
    let mut last=top;
    let mut edge=last-V3::UP*(0.251*size);
    for i in 1..=6 {
        let t=i as f64/6.;
        let wave=t*sin(time*8.23+f.seed-6.3*t);
        let next=top+(r*(0.458*t)+V3::UP*(0.042*wave-0.051*t)+V3::FORWARD*(0.068*wave))*size;
        let low=next-V3::UP*((0.251-0.111*t)*size);
        quad(m,last,next,low,edge,if i==3 {WOOL}else{[0.88,0.095,0.026]});
        last=next;
        edge=low;
    }
}

fn draw_one(m:&mut Mesh,f:&Fan,p:Pose,time:f64,distance:f64) {
    let size=f.scale;
    let shell=f.coat;
    let shade=shell.map(|v|v*0.65);
    let body=p.body;
    let head=p.head;
    let near=distance<31.;
    let detailed=distance<51.;
    let hem=if f.pom {shade}else{INK};
    // The near side sees the spectator's chest. Give even the last row
    // a head, a hem and mitts at exactly the same joint positions.
    if !detailed {
        coat::<5>(m,body,size,&[(-0.117,0.197,0.15,shell),(0.483,0.224,0.14,shell),(0.547,0.10,0.09,shade)]);
        coat::<5>(m,head,size,&[(-0.137,0.09,0.087,INK),(0.03,0.121,0.135,f.skin),(0.185,0.051,0.05,f.hat)]);
    }else{
        coat::<8>(m,body,size,&[(-0.127,0.178,0.146,hem),(-0.069,0.21,0.157,hem),
            (0.194,0.209,0.164,shell),(0.404,0.246,0.164,shell),(0.496,0.215,0.126,shade),
            (0.54,0.079,0.075,shade)]);
        coat::<7>(m,head,size,&[(-0.145,0.074,0.086,f.skin),(-0.04,0.113,0.134,f.skin),
            (0.072,0.12,0.13,f.skin),(0.124,0.076,0.099,f.skin)]);
        coat::<7>(m,head,size,&[(0.016,0.137,0.152,f.hat),(0.067,0.148,0.156,f.trim),
            (0.134,0.124,0.123,f.hat),(0.193,0.006,0.007,f.hat)]);
        let scarf=if f.goggles {f.trim}else{INK};
        coat::<7>(m,body,size,&[(0.452,0.147,0.136,scarf),(0.537,0.172,0.169,scarf),(0.586,0.128,0.118,scarf)]);
        let at=|x,y,d|head.p(x*size,y*size,d*size);
        if f.goggles {
            let lens=if f.pom {[0.061,0.193,0.25]}else{[0.34,0.114,0.034]};
            for d in [-1.,1.] {
                let end=d*0.123;
                quad(m,at(0.,-0.066,0.153),at(end,-0.045,0.068),at(end,0.033,0.068),at(0.,0.021,0.153),INK);
                quad(m,at(0.,-0.044,0.155),at(end*0.84,-0.032,0.086),at(end*0.84,0.014,0.086),at(0.,0.007,0.155),lens);
                if near {
                    quad(m,at(0.,-0.002,0.157),at(end*0.82,0.005,0.09),at(end*0.82,0.012,0.09),at(0.,0.006,0.157),[0.65,0.70,0.59]);
                }
            }
        }else if near {
            for d in [-1.,1.] {
                quad(m,at(d*0.023,0.,0.134),at(d*0.071,0.,0.104),at(d*0.065,-0.017,0.108),at(d*0.024,-0.017,0.134),INK);
            }
            m.tri(at(-0.029,-0.071,0.126),at(0.029,-0.071,0.126),at(0.,-0.092,0.123),[0.28,0.049,0.028]);
        }
        if near {
            if f.pom {glove(m,at(0.,0.188,0.),head.ry,0.94*size,f.trim);}
            let z=|x,y|body.p(x*size,y*size,0.167*size);
            quad(m,z(-0.01,-0.058),z(0.01,-0.058),z(0.01,0.444),z(-0.01,0.444),INK);
            for d in [-1.,1.] {
                let at=|x,y|body.p(x*d*size,y*size,(0.174-0.293*x)*size);
                quad(m,at(0.061,0.07),at(0.177,0.19),at(0.178,0.21),at(0.061,0.084),hem);
            }
        }
    }
    for (i,[shoulder,elbow,palm]) in p.arms.into_iter().enumerate() {
        let b=p.boots[i];
        let k=p.knees[i];
        let hip=p.hips[i];
        if near {
            narrow(m,b,k,0.082*size,0.096*size,INK);
            narrow(m,k,hip,0.095*size,0.103*size,INK);
            let shoe=Frame::yaw(b,f.bank*std::f64::consts::FRAC_PI_2);
            fbox(m,&shoe,-0.084*size,0.084*size,-0.109*size,0.064*size,-0.108*size,0.191*size,INK,false);
        }else{
            super::beam(m,b,hip,0.102*size,INK);
        }
        if detailed {
            narrow(m,shoulder,elbow,0.103*size,0.083*size,shell);
            let wrist=elbow.lerp(palm,0.79);
            narrow(m,elbow,wrist,0.086*size,0.067*size,if f.goggles {shell}else{shade});
            let dir=(palm-elbow).unit_or(body.ry);
            if near {
                narrow(m,wrist,palm,0.069*size,0.052*size,hem);
                glove(m,palm,dir,size,INK);
            }else{
                narrow(m,wrist,palm+dir*0.055,0.056,0.046,INK);
            }
        }else{
            super::beam(m,shoulder,elbow,0.091*size,shell);
            super::beam(m,elbow,palm,0.084*size,shell);
        }
        if i==f.right && f.action==Action::Flag {
            pennant(m,palm,body.rx*if i==0 {-1.}else{1.},f,time);
        }
    }
    if detailed && f.action==Action::Photo {
        let mut phone=head;
        phone.o=p.arms[0][2].lerp(p.arms[1][2],0.5);
        fbox(m,&phone,-0.092*size,0.092*size,-0.052*size,0.052*size,0.,0.034*size,INK,true);
        fbox(m,&phone,-0.068*size,-0.022*size,0.,0.036*size,0.034*size,0.043*size,COL_GLASS,true);
    }
}

const COL_GLASS:Rgb=[0.33,0.66,0.83];

pub(super) fn draw(m:&mut Mesh,party:&[Seat],eye:V3,time:f64,bank:f64,x:f64) {
    self::bank(m,party,eye,time,bank,x,2454.);
}

pub(super) fn bank(m:&mut Mesh,party:&[Seat],eye:V3,time:f64,bank:f64,x:f64,start:f64) {
    let count=if start<2454. {28}else{36};
    for i in 0..count {
        let f=Fan::new(bank,i,start+i as f64*1.275,x);
        let centre=f.foot+V3::UP*1.26;
        if !m.in_view_or_shadow(centre,1.98) {continue}
        let distance=(eye-centre).length();
        draw_one(m,&f,pose(&f,party,time),time,distance);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::skyline::X;

    fn arrival(x:f64,z:f64)->Seat {
        let mut s=Seat::new(2,0.);
        s.event.active=true;
        s.phase=Phase::Finish;
        s.event.celebration=600;
        s.event.wave=122;
        s.rider.x=x;
        s.rider.y=height(x,z);
        s.rider.z=z;
        s
    }

    #[test]
    fn across_both_banks_the_bootprints_hold_and_the_claps_meet() {
        let party=[arrival(X,2476.)];
        let mut actions=[0;5];
        for d in [-1.,1.] {
            for i in 0..36 {
                let f=Fan::new(d,i,2454.+i as f64*1.275,X+14.8*d);
                let rest=pose(&f,&[],0.);
                actions[f.action as usize]+=1;
                let mut gap=f64::INFINITY;
                let mut span=0_f64;
                let mut above=false;
                for t in 0..180 {
                    let p=pose(&f,&party,t as f64/120.);
                    for (k,[a,b,c]) in p.arms.iter().copied().enumerate() {
                        let foot=p.boots[k];
                        assert!((foot-rest.boots[k]).length()<1e-9);
                        assert!((foot.y-height(foot.x,foot.z)-0.094*f.scale).abs()<1e-8);
                        for (l,bone) in [(0.442,foot-p.knees[k]),(0.442,p.knees[k]-p.hips[k]),(0.294,a-b),(0.294,b-c)] {
                            assert!((bone.length()/f.scale-l).abs()<1e-7,"bank {d}, fan {i}, leg or sleeve {l}, length {}",bone.length()/f.scale);
                        }
                        above|=c.y>p.head.o.y;
                    }
                    let palms=(p.arms[1][2]-p.arms[0][2]).dot(p.body.rx)/f.scale;
                    gap=gap.min(palms);
                    span=span.max(palms);
                }
                match f.action {
                    Action::Clap=>assert!((0.111..0.113).contains(&gap) && span>0.5),
                    Action::Wave|Action::Fists=>assert!(above),
                    _=>{}
                }
            }
        }
        assert!(actions.into_iter().all(|n|n>=2));
    }

    #[test]
    fn spectators_watch_the_glide_and_answer_the_nearest_finish_first() {
        for d in [-1.,1.] {
            let f=Fan::new(d,18,2476.,X+14.8*d);
            let mut s=arrival(X,2417.);
            s.phase=Phase::Riding;
            s.rider.y=f.foot.y+33.;
            let p=pose(&f,std::slice::from_ref(&s),0.);
            assert!(p.head.rz.z< -0.75 && p.head.rz.y>0.27);
            assert!(p.body.rz.z< -0.34 && p.body.rz.z>p.head.rz.z);
            let mut other=arrival(X,2476.);
            other.event.wave=61;
            let near=f.attention(std::slice::from_ref(&other)).1;
            let far=Fan::new(d,0,2454.,X+14.8*d).attention(std::slice::from_ref(&other)).1;
            assert!(near>0.17 && far<0.01);
            let mut pair=[s,other];
            let (a,e)=f.attention(&pair);
            assert_eq!(e,near);
            pair.swap(0,1);
            let (b,q)=f.attention(&pair);
            assert_eq!(e,q);
            assert!((a-b).length()<1e-10);
            pair[0].event.wave=390;
            assert_eq!(f.attention(&pair).1,0.);
        }
    }

    #[test]
    fn each_spectator_and_shadow_fits_inside_its_draw_bound() {
        let party=[arrival(X,2476.)];
        let mut vertices=0;
        for d in [-1.,1.] {
            for i in 0..36 {
                let f=Fan::new(d,i,2454.+i as f64*1.275,X+14.8*d);
                let centre=f.foot+V3::UP*1.26;
                for distance in [16.,34.,70.] {
                    let mut m=Mesh::default();
                    draw_one(&mut m,&f,pose(&f,&party,2.),2.,distance);
                    let mut count=0;
                    for stream in m.streams() {
                        for &[p,n,c] in stream {
                            count+=1;
                            assert!(p.into_iter().chain(n).chain(c).all(f32::is_finite));
                            assert!((v3(p[0].into(),p[1].into(),p[2].into())-centre).length()<=1.98);
                        }
                    }
                    assert!(count>0);
                    if distance<31. {vertices+=count;}
                }
            }
        }
        assert!(vertices<90_000,"both banks: {vertices} vertices");
    }
}
