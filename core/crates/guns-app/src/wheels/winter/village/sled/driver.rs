//! Driver coordinates live on the sprung deck. The two seat cameras use
//! the same hands and bar ends, including the tilted steering column.
use super::*;
use guns_core::{Quat,V3,v3};
use guns_render::Camera;

const PIVOT:P3=[0.,1.07,0.42];

pub(super) fn handle(steer:f64,x:f64,y:f64,z:f64)->P3 {
    let axis=norm([0.,0.35,-0.05]);
    let (s,c)=(steer*0.38).sin_cos();
    let v=[x,y,z];
    add(PIVOT,add(mul(v,c),add(mul(cross(axis,v),s),mul(axis,dot(axis,v)*(1.-c)))))
}

pub(super) struct Driver {
    pub pelvis:P3,
    pub axes:(P3,P3,P3),
    pub grips:[P3;2],
}

impl Driver {
    pub fn point(&self,x:f64,y:f64,z:f64)->P3 {
        let (r,u,f)=self.axes;
        lp(self.pelvis,r,u,f,x,y,z)
    }
    pub fn new(s:&Seat)->Self {
        let steer=s.motor.steer;
        let a=&s.motor.saddle;
        let grips=[-1.,1.].map(|side|handle(steer,0.31*side,-0.005,-0.06));
        // The legs open under power and flex to isolate the upper body
        // from a crest. Keep the shoulders following the outside grip.
        let pose=|amount:f64|{
            let rise=0.125*a.stand-0.04*a.compression;
            let pelvis=[0.107*a.lean*amount,0.81+rise.max(-0.017)*amount,
                -0.19+amount*(0.038*a.stand-0.028*a.pitch)];
            let axes=basis(0.21*steer+amount*0.06*a.lean,0.48+amount*(0.12*a.stand+0.10*a.pitch-0.08*a.brake),
                amount*(0.19*a.lean-0.07*a.compression*a.lean));
            Self{pelvis,axes,grips}
        };
        // Limit the weight shift at the first extended arm. Never solve
        // an unreachable elbow by sliding a glove along the bar.
        let reaches=|p:&Self|[-1.,1.].into_iter().zip(grips).all(|(side,g)|{
            let arm=sub(g,p.point(side*0.205,0.41,0.01));
            dot(arm,arm)<=0.61*0.61
        });
        let full=pose(1.);
        if reaches(&full) {return full}
        let (mut lo,mut hi)=(0.,1.);
        for _ in 0..10 {
            let t=0.5*(lo+hi);
            if reaches(&pose(t)) {lo=t;}else{hi=t;}
        }
        pose(lo)
    }
}

// Work in the chassis plane. The rear belt follows a chord through the
// two rails, while each ski finds its own snow beneath the spindle.
pub(super) fn belt(s:&Seat)->Frame {
    let r=&s.rider;
    let p=v3(r.x,r.y,r.z);
    let nose=V3::from_heading(r.yaw,0.);
    let across=V3::UP.cross(nose);
    let ground=|v:V3|v3(v.x,height(v.x,v.z),v.z);
    let tail=ground(p-nose*1.16);
    let lead=ground(p+nose*0.18);
    let span=ground(p+across*0.46)-ground(p-across*0.46);
    let forward=(lead-tail).unit();
    let up=forward.cross(span).unit();
    let centre=tail.lerp(lead,1.16/1.34);
    Frame::basis(centre,up.cross(forward),up,forward)
}

pub(super) fn deck(f:&Frame,a:&Saddle)->Frame {
    let (sp,cp)=(0.043*a.pitch).sin_cos();
    let (sr,cr)=(-0.069*a.lean).sin_cos();
    let nose=f.rz*cp+f.ry*sp;
    let cross=f.ry*cp-f.rz*sp;
    let right=f.rx*cr-cross*sr;
    Frame::basis(f.o-f.ry*(0.047*a.compression),right,nose.cross(right),nose)
}

pub(super) fn camera(s:&Seat,aspect:f64)->Camera {
    let a=&s.motor.saddle;
    let f=belt(s);
    let d=deck(&f,a);
    let narrow=(1.-aspect).clamp(0.,0.7);
    // Stabilise the eye between the shoulders. Back off on a tall lens
    // to keep both gloves and the trail in view without moving the bars.
    let eye=d.p(0.056*a.lean,1.395+0.055*a.stand-0.018*a.compression,-0.267-0.35*narrow+0.018*a.pitch);
    let gaze=f.rz+f.rx*(0.15*a.gaze)-f.ry*(0.215-0.012*a.pitch);
    let up=V3::UP.lerp(f.ry,0.64)+f.rx*(0.038*a.lean);
    let tan=0.73_f64.max(0.78/aspect.max(0.45));
    Camera{eye,att:Quat::look(gaze.unit(),up),fov_y:2.*tan.atan(),near:0.038}
}
