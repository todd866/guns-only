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

type Ink=[f32;4];
const INK:Ink=[0.004,0.016,0.031,0.92];
const SNOW:Ink=[0.97,0.985,1.,1.];
const GOLD:Ink=[1.,0.57,0.098,1.];

fn centre(o:&mut Overlay,text:&str,[cx,cy,span]:[f32;3],size:f32,ink:Ink) {
    let cap=size.min(span/Overlay::figures_width(text,1.).max(1.));
    o.figures(text,[cx,cy+cap*0.48],Align::Middle,cap,ink);
}

pub(super) fn draw(o:&mut Overlay,s:&Seat,[x,y,w,h]:[f32;4],accent:Ink,action:&str) {
    let d=&s.drone;
    let r=&s.rider;
    let u=h.min(w*1.32);
    let cx=x+w*0.5;
    let left=x+w*0.027;
    let right=x+w*0.973;
    let top=y+h*0.032;
    let width=(u*0.27).min(w*0.44);
    let gates=powered::course::GATES.len();
    let touch=s.device==Device::Touch;
    let title=if touch {"CAM"}else if s.helmet() {"FPV"}else{"GATES"};
    let score=if touch {"RESET".into()}else{format!("{} PTS",s.points)};
    for (l,label,value) in [(left,title,format!("{}/{gates}",s.gates)),(right-width,score.as_str(),clock(s.ticks))] {
        o.panel([l,top],[width,u*0.063],0.,INK);
        o.panel([l,top],[u*0.005,u*0.063],0.,accent);
        centre(o,label,[l+width*0.26,top+u*0.031,width*0.42],u*0.019,accent);
        centre(o,&value,[l+width*0.742,top+u*0.031,width*0.469],u*0.026,SNOW);
    }
    if s.phase!=Phase::Riding {
        let ok=s.phase==Phase::Finish;
        let span=(0.83*u).min(w*0.94);
        let col=if ok {accent}else{GOLD};
        let cy=y+h*0.795;
        let (title,detail)=if ok {
            (format!("{} PTS   /   BEST {}",s.points,d.best),format!("{}   /   {} CR",s.job.receipt,s.job.wallet.cash))
        }else{
            (d.reason.into(),if d.landed {"STEER BETWEEN THE FLAGS"}else{"WINGS LEVEL   /   DOWN TO FLARE"}.into())
        };
        o.panel([cx-span*0.5,cy-u*0.102],[span,u*0.204],u*0.004,INK);
        for (t,off,cap,ink) in [(title,-0.059,0.037,col),(detail,0.,0.023,SNOW),
            (format!("{action}   RETURN TO SUMMIT"),0.058,0.022,col)] {
            centre(o,&t,[cx,cy+u*off,span*0.92],u*cap,ink);
        }
        return
    }
    let approach=r.z>=2150. || s.next>=gates;
    let speed=format!("{:.0}",r.speed()*3.6);
    let clearance=if !d.landed {format!("{:.0} M AGL",d.clearance.max(0.))}
        else{format!("{:.0} M LEFT",(powered::FINISH-r.z).max(0.))};
    let sw=width*0.88;
    let cy=y+h*0.962-0.060*u;
    o.panel([right-sw,cy-u*0.06],[sw,u*0.12],0.,INK);
    centre(o,&speed,[right-sw*0.65,cy-u*0.021,sw*0.61],u*0.047,SNOW);
    centre(o,"KM/H",[right-sw*0.222,cy-u*0.015,sw*0.337],u*0.018,accent);
    centre(o,&clearance,[right-sw*0.5,cy+u*0.031,sw*0.92],u*0.022,SNOW);

    let (band,msg,col)=if d.landed {
        ("ON SKIS".into(),"RIDE OUT".into(),accent)
    }else if approach {
        ("GEAR DOWN".into(),if s.input.lean< -0.3 {"FLARING"}else{"DOWN  FLARE"}.into(),GOLD)
    }else{
        let hot=d.thrust!=0;
        let label=if d.charges==0 && !hot {"GLIDE".into()}else if hot {"BOOST".into()}else{format!("{action}  BOOST")};
        let range=powered::course::GATES[s.next][2]-r.z;
        (label,format!("GATE  {:.0} M",range.max(0.)),if hot {GOLD}else{accent})
    };
    o.panel([left,cy-u*0.06],[width,u*0.12],0.,INK);
    centre(o,&band,[left+width*0.5,cy-u*0.03,width*0.9],u*0.021,col);
    centre(o,&msg,[left+width*0.5,cy+u*0.020,width*0.9],u*0.026,SNOW);
    if !approach {
        for n in 0..3 {
            let at=[left+width*(0.05+0.31*n as f32),cy-u*0.009];
            let lit=if n<d.charges {1.}else if n==d.charges {d.burst_left()}else{0.};
            o.panel(at,[0.28*width,u*0.006],0.,[0.106,0.16,0.23,1.]);
            if lit>0. {o.panel(at,[0.28*width*lit,u*0.006],0.,col);}
        }
    }
    let guide=if approach {
        let dx=skyline::X-r.x;
        if dx.abs()>5. {format!("{:.0} M {}",dx.abs(),if dx>0. {"RIGHT"}else{"LEFT"})}
        else if d.landed {"SKI TO THE FLAGS".into()}
        else if d.bank.abs()>0.30 {"LEVEL THE WING".into()}else{"HOLD THE BLUE LANE".into()}
    }else if d.crossed!=0 && s.ticks-d.crossed<112 {
        if d.last>0 {format!("+{}  PTS",d.last)}else{"GATE MISSED".into()}
    }else if s.ticks<510 {
        match s.device {
            Device::Keyboard|Device::None=>"LEFT / RIGHT  BANK     UP  DIVE     C  CAM",
            Device::Pad=>"STICK  BANK / DIVE     Y  CAM",
            _=>"DRAG TO BANK AND DIVE",
        }.into()
    }else{String::new()};
    if !guide.is_empty() {
        let span=(w*0.90).min(u*0.024*Overlay::figures_width(&guide,1.)+u*0.054);
        let yy=if s.ticks<510 && d.crossed==0 {top+u*0.111}
            else if span+width*2.2>w*0.94 {cy-u*0.11}else{cy};
        o.panel([cx-span/2.,yy-u*0.031],[span,u*0.062],u*0.005,INK);
        centre(o,&guide,[cx,yy,span*0.95],u*0.023,if approach {GOLD}else{SNOW});
    }
}
