//! Relative motion of the pilot below the risers. Only the pose and
//! feedback sample this state. The release forecast flies the same wing.
use super::{DT,Rider,V3,v3};

#[derive(Default,Clone,Copy)]
pub struct Hang {
    // Common displacement in metres and signed right-knee lead.
    pub across:f64,
    pub ahead:f64,
    pub lead:f64,
}

#[derive(Default)]
struct Spring {x:f64,rate:f64}

impl Spring {
    // Semi-implicit, one 120 Hz step. Limit travel at the anatomical
    // stop without storing velocity against it for the next reversal.
    fn step(&mut self,target:f64,omega:f64,limit:f64)->f64 {
        self.rate+=DT*omega*(omega*(target.clamp(-limit,limit)-self.x)-1.34*self.rate);
        self.x+=DT*self.rate;
        if self.x.abs()>limit {
            self.x=self.x.clamp(-limit,limit);
            self.rate=0.;
        }
        self.x
    }
}

#[derive(Default)]
pub struct Harness {
    previous:Option<V3>,
    lateral:Spring,
    fore:Spring,
    shift:Spring,
    pub sample:Hang,
    pub pulse:f64,
}

impl Harness {
    pub(super) fn step(&mut self,r:&Rider,load:[f64;2],toggle:f64,pull:f64,suspended:f64) {
        if r.grounded || r.fallen || r.wing<0.1 || suspended<=0. {
            *self=Self::default();
            return
        }
        // Difference in world space first. Turning the rider frame alone
        // must never kick both legs sideways. Acceleration is in g.
        let v=v3(r.vx,r.vy,r.vz);
        let a=(v-self.previous.replace(v).unwrap_or(v))*(1./(9.81*DT));
        let forward=V3::from_heading(r.yaw,0.);
        let right=V3::UP.cross(forward);
        let split=load[1]-load[0];
        // The pilot draws the inside knee up before the mass has fully
        // swung out. A different pressure at each tip also rocks the seat
        // in straight flight. A flare throws both boots forward.
        let across=self.lateral.step(-0.23*a.dot(right)-0.08*split,6.8,0.14);
        let ahead=self.fore.step(-0.19*a.dot(forward)+0.046*pull,7.4,0.115);
        let lead=self.shift.step(0.28*toggle+0.82*r.edge-1.65*split,10.8,1.);
        self.sample=Hang{across,ahead,lead};
        // A brief tug on transfer. Steady turns and small trim changes
        // stay quiet, and the effect dies away before ski contact.
        let rate=0.078*self.shift.rate.abs()+0.23*self.lateral.rate.abs()+0.18*self.fore.rate.abs();
        let tug=(rate-0.115).clamp(0.,0.40);
        self.pulse=tug.max(self.pulse-DT*2.8).min(0.40*suspended);
    }
}
