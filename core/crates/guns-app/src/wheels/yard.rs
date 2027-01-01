//! A driver who has stopped alongside either parked plough can swap straight into it.
//! Keeping the old vehicle in that fleet slot also reserves it against a simultaneous press.
use super::{DeviceInput,Land,Target,Wheels,Which};
use guns_core::{V3,v3};
use guns_flight::car::Car;
use guns_render::guns_life::{Body,Shape};

impl Wheels {
    pub(super) fn take_plough(&mut self,seat:usize,land:&dyn Land,input:&DeviceInput) -> bool {
        if self.jet_for(seat).is_some() || !self.sky.snowy() { return false }
        let Some(world)=&self.world else { return false };
        let (which,car)=if seat==0 { (self.which,&self.car) } else {
            let Some(c)=self.companion() else { return false };
            if c.person().is_some() { return false }
            (c.which,&c.car)
        };
        if which==Which::Plough || car.vel.length()>=0.6 { return false }
        let Some((i,_))=world.fleet.iter().enumerate().filter(|(_,p)| p.which==Which::Plough)
            .map(|(i,p)|(i,(p.car.pos-car.pos).length_sq())).filter(|&(_,d)| d<64.)
            .min_by(|a,b| a.1.total_cmp(&b.1)) else { return false };
        self.board(seat,Target::Fleet(i),land,input);
        true
    }
}

#[derive(Clone,Default)]
pub(super) struct Cones(Vec<V3>);

impl Cones {
    pub fn lay(land:&dyn Land) -> Self {
        Self([(-36715.,-24658.),(-36709.,-24658.),(-36703.,-24658.)].map(|(x,z)|v3(x,land.height(x,z),z)).to_vec())
    }

    pub fn push(&mut self,car:&Car) {
        if car.speed()<=0. {return}
        for at in &mut self.0 {
            let p=car.att.unrotate(*at-car.floor());
            if p.y.abs()>0.6 || p.x.abs()>1.82 || (p.z+0.279*p.x-3.84).abs()>0.45 {continue}
            // Slide along the angled face and leave the cone just outside the right marker.
            let d=car.speed()*guns_core::DT;
            let right=(p.x+0.85*d).min(1.84);
            let next=car.place(right,0.,4.04-0.279*right);
            (at.x,at.z)=(next.x,next.z);
        }
    }

    pub fn draw(&self,eye:V3,land:&dyn Land,out:&mut Vec<Body>) {
        for &at in &self.0 {
            if (at-eye).length_sq()>150.*150. {continue}
            out.push(Body {shape:Shape::Cone,at:v3(at.x,land.height(at.x,at.z),at.z),
                turn:guns_core::Quat::from_heading_pitch_bank(0.,0.,0.),scale:1.,pose:[0.;4],
                tint:[0.77,0.12,0.012],vel:V3::ZERO});
        }
    }
}
