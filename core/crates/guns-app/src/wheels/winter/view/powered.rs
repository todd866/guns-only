//! Keep the next hoop above the pilot's shoulders. Roll the horizon
//! only a little in chase view so the pilot's bank is easy to read.
use super::*;
use guns_core::math::{lerp,smoothstep};

pub(super) fn camera(s:&Seat,p:V3,aspect:f64)->Camera {
    let d=&s.drone;
    let settled=if d.landed {1.}else{smoothstep(s.rider.z,2170.,2295.)};
    let lift=smoothstep(f64::from(s.ticks),0.,130.);
    let flying=if d.landed {0.}else{lift*smoothstep(d.clearance,0.,8.)};
    let yaw=s.camera_yaw+0.48*(1.-lift);
    let pitch=lerp(-0.173,d.pitch*0.77-0.047,flying);
    let dir=V3::from_heading(yaw,pitch);
    let right=V3::UP.cross(dir).unit();
    let up=dir.cross(right);
    let wide=(1.11-aspect).clamp(0.,0.75);
    let boost=smoothstep(d.power,0.56,1.);
    if s.helmet() {
        let eye=p+dir*(0.3+0.86*d.open)+V3::UP*(1.58-0.465*d.open);
        let look=V3::from_heading(s.rider.yaw,pitch+0.045);
        return Camera{eye,att:Quat::look(look,up+right*(d.bank*0.58)),fov_y:1.13+wide*0.28+0.082*boost,near:0.045}
    }
    let fov_y=0.84+wide*0.26+flying*(0.089+0.095*boost);
    let back=lerp(5.15,4.79+settled*1.48,lift).max(4.62/aspect.max(0.28));
    let centre=p+V3::UP*0.94;
    let rise=lerp(0.075,0.145*back+0.18+settled*0.20,lift);
    let mut eye=centre-dir*back+up*rise;
    eye.y=eye.y.max(height(eye.x,eye.z)+1.12);
    let aim=centre+dir*back*1.75+up*lerp(-1.05,lerp(0.69,-0.74,settled),lift);
    Camera{eye,att:Quat::look((aim-eye).unit(),up+right*(flying*d.bank*0.124)),fov_y,near:0.06}
}
