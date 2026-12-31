//! The load is carried by the spine. Keep the lag in world space through
//! a turn, and resolve it against the final posed back only when drawing.
//! A camera cut, another seat or a shadow pass cannot advance this spring.
use super::*;
use guns_core::{DT,math::exp};

#[derive(Default)]
pub(in super::super) struct Suspension {
    previous:Option<V3>,
    rate:V3,
    ends:[V3;2],
    air:V3,
    pub sample:Load,
}

#[derive(Clone,Copy,Default)]
pub(in super::super) struct Load {
    lag:V3,
    loose:[V3;2],
}

// A yielding strap stops a heavy landing from stretching the load away
// from the back. Match a small impulse without a hard stop at the limit.
fn bound(v:V3,limit:f64)->V3 {
    v*(limit/(limit*limit+v.length_sq()).sqrt())
}

impl Suspension {
    pub(super) fn step(&mut self,r:&Rider,rates:[f64;4]) {
        let lateral=V3::UP.cross(V3::from_heading(r.yaw,0.));
        let velocity=v3(r.vx,r.vy,r.vz);
        // The legs move the hips, the sternum contributes a smaller arc,
        // and yielding knees shorten the distance from snow to shoulder.
        let support=velocity+lateral*(0.23*rates[0]+0.052*rates[1])-V3::UP*(0.18*rates[3]);
        let last=self.previous.replace(support).unwrap_or(support);
        let impulse=bound(last-support,3.8);
        self.air+=(velocity-self.air)*0.07;
        self.integrate(impulse);
    }

    pub(in super::super) fn rest(&mut self) {
        self.previous=None;
        self.air*=0.90;
        self.integrate(V3::ZERO);
    }

    fn integrate(&mut self,impulse:V3) {
        // Exact critically damped solution over one skier tick. Impulses
        // change the relative velocity before either piece moves.
        let w=24.;
        let decay=exp(-w*DT);
        self.rate+=impulse;
        let k=self.rate+self.sample.lag*w;
        self.sample.lag=(self.sample.lag+k*DT)*decay;
        self.rate=(self.rate-k*(w*DT))*decay;

        // Webbing is much lighter than the bag. The two ends feel the
        // same airstream, but their different free lengths change the
        // period of the swing. Drag grows with the square of the speed.
        let wind=bound(self.air*(-self.air.length()*0.00155),0.86);
        for (i,w) in [17.,21.].into_iter().enumerate() {
            let angle=&mut self.sample.loose[i];
            let rate=&mut self.ends[i];
            *rate+=impulse*4.6;
            *rate+=((wind+self.sample.lag*10.-*angle)*(w*w)-*rate*(1.08*w))*DT;
            *angle+=*rate*DT;
        }
    }
}

pub(super) struct Fit {
    pub base:P,
    pub axes:Basis,
    pub tails:[[f64;2];2],
    pub hood:P,
}

impl Load {
    #[cfg(test)]
    pub(super) fn displaced(lag:V3,air:V3)->Self { Self{lag,loose:[air;2]} }

    pub(super) fn fit(self,p:&Pose)->Fit {
        let b=p.torso_b;
        let lag=bound(self.lag,0.039);
        let x=lag.dot(b.r.v());
        let y=lag.dot(b.u.v());
        let z=lag.dot(b.f.v());
        let axes=b.rot_f(-2.4*x).rot_u(-1.45*x).rot_r(1.4*z);
        // Pivot near the lumbar pad. The shoulder side of the bag can
        // swing, while the belt remains pinned around the lower jacket.
        let base=b.map(p.pelvis_pos,0.56*x,0.06+0.85*y,-0.135+0.32*z);
        let tails=std::array::from_fn(|i|{
            let a=self.loose[i];
            let side=if i==0 {-1.}else{1.};
            let away= -a.dot(axes.f.v());
            let lift=0.12+away+0.40*a.dot(axes.u.v());
            [(a.dot(axes.r.v())+side*0.13).clamp(-0.64,0.64),lift.clamp(0.,1.1)]
        });
        let flutter=(self.loose[0]+self.loose[1])*0.5;
        let hood=b.vec(0.7*x+0.026*flutter.dot(b.r.v()).clamp(-1.,1.),
            (0.40*y-0.032*flutter.dot(b.f.v())).clamp(-0.018,0.028),
            (0.50*z+0.016*flutter.dot(b.f.v())).clamp(-0.025,0.008));
        Fit{base,axes,tails,hood}
    }
}

impl Fit {
    pub(super) fn webbing(&self,p:&Pose,side:f64)->[P;7] {
        let top=p.torso_b.map(p.shoulder_c,side*0.124,0.041,0.006);
        let rear=self.axes.map(self.base,side*0.105,0.35,-0.012);
        // The bend over the top seam gives the moving upper attachment
        // room to pull on the pad without moving the collar itself.
        let curve=rear.lerp(top,0.45).add(p.torso_b.vec(0.,0.040,-0.028));
        [rear,curve,top,p.torso_b.map(p.shoulder_c,side*0.130,0.018,0.090),
            p.torso_b.map(p.shoulder_c,side*0.134,-0.035,0.135),
            p.torso_b.map(p.shoulder_c,side*0.14,-0.18,0.155),self.belt(p,side)[2]]
    }

    pub(super) fn belt(&self,p:&Pose,side:f64)->[P;3] {
        [self.axes.map(self.base,side*0.116,0.058,-0.027),
            p.torso_b.map(p.pelvis_pos,side*0.211,0.066,-0.020),
            p.torso_b.map(p.pelvis_pos,side*0.124,0.065,0.135)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::{PARK,Phase,Seat};

    #[test]
    fn a_constant_traverse_has_drag_but_no_pack_swing() {
        let mut s=Suspension::default();
        let mut r=Rider::new(Sport::Ski,10.,7.,42.);
        (r.vx,r.vy,r.vz)=(1.5,-4.,18.);
        for _ in 0..480 {
            s.step(&r,[0.;4]);
            assert_eq!(s.sample.lag,V3::ZERO);
        }
        assert!(s.sample.loose[0].z< -0.36);
        assert!((s.sample.loose[0]-s.sample.loose[1]).length()<1e-6);
        for _ in 0..200 {s.rest();}
        assert!(s.sample.loose.iter().all(|x|x.length()<1e-5));
        // Restarting from a chair, or a different origin, is never a kick.
        r.vz= -15.;
        s.step(&r,[0.;4]);
        assert_eq!(s.sample.lag,V3::ZERO);
    }

    #[test]
    fn both_turns_and_a_landing_pull_against_the_change_of_velocity() {
        for sport in [Sport::Board,Sport::Ski,Sport::Wing] {
            let mut r=Rider::new(sport,0.,0.,0.);
            for side in [-1.,1.] {
                let mut s=Suspension::default();
                r.vy= -6.;r.vx=0.;r.vz=12.;
                s.step(&r,[0.;4]);
                for _ in 0..36 {
                    r.vx+=side*0.11;
                    s.step(&r,[0.;4]);
                    assert!(side*s.sample.lag.x<0.);
                }
                assert!(s.sample.lag.x.abs()>0.017);
                r.vy=0.;
                let mut low=0_f64;
                for i in 0..210 {
                    s.step(&r,[0.;4]);
                    low=low.min(s.sample.lag.y);
                    if i==6 {
                        assert!(low< -0.03);
                        assert!((s.sample.loose[0]-s.sample.loose[1]).length()>0.01);
                    }
                }
                assert!(s.sample.lag.length()<1e-7);
                assert!(s.sample.loose.iter().all(|a|a.y.abs()<0.00001));
            }
        }
    }

    #[test]
    fn both_webs_stay_on_the_shoulders_and_belt_through_the_maximum_impulse() {
        for sport in [Sport::Board,Sport::Ski,Sport::Wing] {
            for second in [false,true] {
                let mut r=Rider::new(sport,12.,44.,182.);
                r.edge=0.77;r.vz=16.;
                let p=compute_pose(&r,second,[0.12,-0.34],1.,Motion::default());
                let rest=Load::default().fit(&p);
                for dir in [V3::UP,V3::RIGHT,V3::FORWARD,p.torso_b.u.v(),p.torso_b.f.v(),p.torso_b.r.v()] {
                    for d in [-1.,1.] {
                        let lag=dir*d*20.;
                        let gear=Load{lag,loose:[lag,-lag]};
                        let f=gear.fit(&p);
                        assert!(f.base.sub(rest.base).len()<0.034);
                        assert!(f.axes.u.dot(p.torso_b.u)>0.99);
                        assert!(f.hood.len()<0.065);
                        for (i,side) in [-1.,1.].into_iter().enumerate() {
                            let path=f.webbing(&p,side);
                            let fixed=rest.webbing(&p,side);
                            let belt=f.belt(&p,side);
                            for j in 2..path.len() {assert!(path[j].sub(fixed[j]).len()<1e-8);}
                            assert!(path[6].sub(belt[2]).len()<1e-8);
                            assert!(path[0].sub(fixed[0]).len()<0.048);
                            assert!(belt[0].sub(rest.belt(&p,side)[0]).len()<0.044);
                            assert!(path.windows(2).all(|v|v[0].sub(v[1]).len()<0.30));
                            let [sweep,lift]=f.tails[i];
                            assert!(sweep.abs()<=0.64 && (0.0..=1.1).contains(&lift));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_real_park_takeoff_loads_only_that_rider_and_restarts_clean() {
        for gear in 0..=1 {
            let mut seat=Seat::new(gear,-1.6);
            let bystander=Seat::new(1-gear,1.6);
            seat.run=PARK;seat.ready();seat.begin();
            let mut flying=false;
            let mut landed=0;
            let mut max_lag=0_f64;
            for tick in 0..2000 {
                seat.tick(false);
                assert_eq!(seat.phase,Phase::Riding);
                let bag=&seat.balance.kit;
                assert_eq!(bystander.balance.kit.sample.lag,V3::ZERO);
                if !seat.rider.grounded {flying=true;}
                if flying && seat.rider.grounded && landed==0 {landed=tick;}
                if landed>0 {
                    max_lag=max_lag.max(bag.sample.lag.length());
                    if tick>landed+30 {break}
                }
            }
            assert!(landed>1000 && max_lag>0.02,"{gear} {landed} {max_lag}");
            seat.respawn();
            assert!(seat.balance.kit.previous.is_none());
            assert_eq!(seat.balance.kit.sample.lag,V3::ZERO);
        }
    }
}
