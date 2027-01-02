//! A single rig for the rider in the chase view and the hands in the helmet view.
use super::*;

pub(super) fn bodies(p:&Pose,car:&Car,inside:bool,occupied:bool,paint:[f32;3])->Vec<Body> {
    let mut parts=Vec::with_capacity(24);
    let at=|x,y,z|p.floor+p.att.rotate(v3(x,y,z));
    let up=p.att.up();
    let mut put=|shape,at,turn,tint,scale|parts.push(Body{shape,at,turn,tint,scale,vel:p.vel,pose:[0.;4]});
    let navy=[0.018,0.038,0.071];
    put(Shape::SledHull,p.floor,p.att,paint,1.);
    let belt=(p.wheels[2].0+p.wheels[3].0)*0.5-up*car.make.radius+p.att.forward()*car.make.back;
    put(Shape::SledTrack,belt,p.att,paint,1.);
    for &(centre,yaw,_) in &p.wheels[..2] {
        put(Shape::SledSki,centre-up*car.make.radius,p.att*Quat::from_axis_angle(V3::UP,yaw),paint,1.);
    }
    let bars=at(0.,0.99,0.055);
    let turn=p.att*Quat::from_axis_angle(V3::UP,p.steer);
    put(Shape::SledBars,bars,turn,paint,1.);
    let dial=p.att*Quat::from_axis_angle(V3::RIGHT,0.76);
    let gauge=at(0.,1.053,0.319);
    put(Shape::SledDial,gauge,dial,paint,1.);
    let angle=2.32-4.64*(p.vel.length()/36.).min(1.);
    put(Shape::Needle,gauge-dial.forward()*0.03,dial*Quat::from_axis_angle(V3::FORWARD,angle),paint,1.42);
    if !occupied {return parts}
    let lean=car.lean;
    let bump=(p.loads.iter().sum::<f64>()/(car.make.weight*guns_core::math::G0)-1.).abs().min(1.);
    let stand=(0.45*lean.abs()+0.55*bump+0.29*guns_core::math::smoothstep(p.vel.length(),3.,16.)).min(1.);
    let hip=at(0.13*lean,0.68+0.19*stand,-0.41+0.08*stand);
    let torso=p.att*Quat::from_axis_angle(V3::FORWARD,-0.34*lean)*Quat::from_axis_angle(V3::RIGHT,0.24);
    if !inside {
        put(Shape::SledCoat,hip,torso,paint,1.);
        put(Shape::SledHelmet,hip+torso.rotate(v3(0.,0.69,0.08)),
            torso*Quat::from_axis_angle(V3::UP,0.5*lean),paint,1.);
    }
    for (s,glove) in [(-1.,Shape::LeftGlove),(1.,Shape::RightGlove)] {
        let shoulder=hip+torso.rotate(v3(s*0.19,0.48,0.04));
        let hand=bars+turn.rotate(v3(s*0.333,0.062,-0.065));
        let wrist=hand-turn.forward()*0.056;
        let span=wrist-shoulder;
        let elbow=shoulder+span*0.5+(p.att.right()*s-up).reject(span.unit()).unit()*elbow_offset(0.31,span.length());
        let ankle=at(s*0.29,0.43,-0.47);
        let knee=at(s*0.26+0.07*lean,0.67+0.07*stand,-0.11-0.085*stand);
        for (i,(a,b,tint)) in [(wrist,elbow,paint),(elbow,shoulder,paint),
            (hip+torso.right()*(s*0.12),knee,navy),(knee,ankle,navy)].into_iter().enumerate() {
            if !inside || i==0 {
                put(Shape::SledSleeve,a,Quat::look((b-a).unit(),up),tint,(b-a).length() as f32);
            }
        }
        put(glove,hand,turn*Quat::from_axis_angle(V3::FORWARD,-s*1.45),navy,1.1);
        if !inside {put(Shape::SledBoot,ankle-up*0.081,p.att,navy,1.);}
    }
    parts
}

#[test]
fn both_strips_and_save_keep_the_sled() {
    use cars::{Strip,Way};
    for plough in [false,true] {
        let strip=Strip{plough,engine:false,left:0.};
        let before=if plough {Which::Plough}else{Which::Tug};
        assert_eq!(strip.next(before,Way::On),Which::Snowmobile);
        assert_eq!(strip.next(Which::Truck,Way::Back),Which::Snowmobile);
        assert_eq!(strip.next(Which::Snowmobile,Way::Back),before);
        assert_eq!(strip.next(Which::Snowmobile,Way::On),Which::Truck);
    }
    let saved=DriveSave::read(b"drive-at 0 0 0\ndrive-car snowmobile 1 0\n");
    assert_eq!(DriveSave::read(saved.write().as_bytes()).which,Which::Snowmobile);
}

pub(super) fn sit(parts:&mut Vec<Body>,hull:Body) {
    parts.retain(|p|matches!(p.shape,Shape::SledHull|Shape::SledTrack|Shape::SledSki|Shape::SledBars|
        Shape::SledDial|Shape::Needle));
    let at=|x,y,z|hull.at+hull.turn.rotate(v3(0.96+x,y,-0.5+z));
    let mut put=|shape,at,turn,scale|parts.push(Body{shape,at,turn,scale,..hull});
    put(Shape::SledCoat,at(0.,0.22,0.),hull.turn,1.);
    put(Shape::SledHelmet,at(0.,0.91,0.08),hull.turn,1.);
    for (s,glove) in [(-1.,Shape::LeftGlove),(1.,Shape::RightGlove)] {
        let knee=at(s*0.17,0.44,0.34);
        let boot=at(s*0.19,0.16,0.65);
        let hand=knee+hull.turn.up()*0.1;
        for (a,b) in [(at(s*0.19,0.7,0.04),hand),(at(s*0.13,0.22,0.),knee),(knee,boot)] {
            put(Shape::SledSleeve,a,Quat::look((b-a).unit(),hull.turn.up()),(b-a).length() as f32);
        }
        put(glove,hand,hull.turn,1.);
        put(Shape::SledBoot,boot,hull.turn,1.);
    }
}
