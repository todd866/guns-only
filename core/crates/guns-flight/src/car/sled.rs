//! The skis cut in and the belt climbs onto the powder as speed builds.
use super::{Footing,smoothstep};

pub fn sink(speed:f64) -> f64 {
    0.025+0.155*(1.-smoothstep(speed.abs(),3.,7.))
}

pub fn surface((mut foot,loose):(Footing,f64),snow:f64,speed:f64) -> (Footing,f64) {
    if foot.soft>=0.5 { return (foot,loose) }
    let powder=snow*loose;
    foot.height-=sink(speed)*powder;
    // The runners scrub on bare paving. Loose ground without cover is slower too.
    let bare=0.075+0.00092*speed*speed;
    foot.soft=bare+(0.025+0.69*sink(speed)-bare)*powder;
    foot.grip=0.54+0.12*loose+0.79*powder;
    foot.rough*=1.-0.65*powder;
    (foot,loose)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::{Car,Pedals,makes::{PICKUP,SNOWMOBILE}};
    use guns_core::{V3,v3,Quat,DT,math::{PI,G0}};

    fn run(sled:bool,snow:f64,grade:f64) -> Car {
        let mut car=Car::new(if sled {&SNOWMOBILE}else{&PICKUP},[0.,0.],0.,0.);
        let gas=Pedals{go:1.,..Default::default()};
        for _ in 0..1800 {
            let speed=car.speed();
            car.step_on(&gas,&|_,z| {
                let mut foot=Footing::paved(grade*z,v3(0.,1.,-grade).unit());
                if snow>0. {foot.grip=0.60;foot.soft=0.055;}
                if sled {surface((foot,snow),snow,speed)} else {(foot,snow)}
            });
        }
        car
    }

    #[test]
    fn powder_paving_and_restart_on_a_grade() {
        let powder=run(true,1.,0.);
        let road=run(true,0.,0.);
        assert_eq!(powder,run(true,1.,0.));
        assert!((31. ..36.).contains(&powder.speed()),"{}",powder.speed());
        assert!((10. ..24.).contains(&road.speed()),"{}",road.speed());
        assert!(sink(2.)>0.17 && sink(7.)<0.03 && sink(5.)>0.09);
        let hill=run(true,1.,0.62);
        assert!(hill.pos.z>60.,"{:?}",hill.pos);
        assert!(run(false,1.,0.62).pos.z<5.);
    }

    #[test]
    fn ballistic_then_sprung_and_upright() {
        let mut car=Car::new(&SNOWMOBILE,[0.,0.],0.,0.);
        car.vel=v3(0.,5.,12.);
        let idle=Pedals::default();
        for i in 1..=240 {
            car.step(&idle,&|_,_|Footing::paved(0.,V3::UP));
            if i<=108 {
                let t=i as f64*DT;
                assert!((car.floor().y-5.*t+0.5*G0*t*t).abs()<0.08);
            }
        }
        assert!(car.floor().y.abs()<0.05 && car.wheels.iter().all(|w|w.load>0.));
        car.att=Quat::from_axis_angle(V3::FORWARD,PI);
        for _ in 0..240 { car.step(&idle,&|_,_|Footing::paved(0.,V3::UP)); }
        assert!(car.att.up().y>0.92,"{:?}",car.att);
    }
}
