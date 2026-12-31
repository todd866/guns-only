//! Snow leaves the edges of the same belt in both directions.
use super::*;

impl Wake {
    pub(in super::super) fn track(&mut self,r:&Rider,speed:f64,drive:f64,s:Surface) {
        if !r.grounded || r.fallen || speed.abs()<1.5 {return}
        let up=v3(-s.dx,1.,-s.dz).unit();
        let forward=V3::from_heading(r.yaw,0.).reject(up).unit();
        let travel=forward*speed.signum();
        let across=up.cross(forward);
        let pace=smoothstep(speed.abs(),1.5,22.);
        let snow=s.powder.clamp(0.,1.);
        let load=(0.08+0.58*drive.max(0.)+0.86*(-drive).max(0.)+0.28*snow).min(1.);
        if !self.clock.is_multiple_of(2) && load*pace<0.1 {return}
        let wind=v3(s.wind[0],s.wind[1],s.wind[2]);
        // The running surface turns up at the rear idler on a climb.
        // In reverse it lifts off the snow under the engine.
        let z=if speed>0. {-1.18}else{0.19};
        let tail=v3(r.x,r.y,r.z)+forward*z;
        for side in [-1.,1.] {
            for i in 0..1+(pace*load*2.8) as usize {
                let origin=tail+across*(side*(0.09+self.random()*0.10))+travel*((self.random()-0.5)*0.12)
                    +up*(0.04+self.random()*0.055);
                let kick=1.3+speed.abs()*(0.10+0.07*load);
                let lateral=side*(0.25+self.random()*(0.9+pace*1.6));
                let rise=0.6+speed.abs()*(0.024+0.038*load)+self.random()*1.1;
                let velocity=travel*(-kick)+across*lateral+up*rise;
                let size=if i==0 {0.16+0.12*pace+0.14*snow}else{0.018+0.04*self.random()};
                let opacity=pace*load*if i==0 {0.34}else{1.12};
                let seed=(self.random()*512.) as f32;
                self.emit(Plume{origin,velocity,wind,birth:self.clock,size,opacity,seed});
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spray_peels_off_the_driven_end_of_the_belt() {
        let mut r=Rider::new(Sport::Ski,0.,0.,0.);
        let snow=Surface{wind:[4.,0.,-2.5],powder:0.7,..Default::default()};
        for speed in [-12.,12.] {
            let mut wake=Wake::default();
            r.vz=speed;
            wake.track(&r,speed,0.8,snow);
            assert!(wake.mist.len()>=2 && wake.cuts.is_empty());
            for p in &wake.mist {
                let target=if speed>0. {-1.18}else{0.19};
                assert!((p.origin.z-target).abs()<0.061 && p.origin.x.abs()<=0.19);
                assert!(p.velocity.z*speed<0. && p.velocity.x*p.origin.x>0.);
                assert_eq!(p.wind.x,4.);
            }
            for _ in 0..180 {wake.advance();wake.track(&r,speed,-1.,snow);}
            assert!(wake.mist.len()<=448);
            for _ in 0..96 {wake.advance();wake.track(&r,0.,1.,snow);}
            assert!(wake.mist.is_empty());
        }
    }
}
