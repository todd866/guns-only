//! Set the boots first. A tip grab scissors the skis under the hips,
//! leaving the other leg long. A double folds over two parallel shins.
use super::*;

pub(super) struct Hold {
    pub axis:Basis,
    amount:f64,
    end:f64,
    heel:bool,
}

impl Hold {
    pub fn new(amount:f64,end:f64,heading:Basis,switch_entry:bool,reach:f64)->Self {
        // Twist from the waist. The head still spots the landing and
        // the timed shifty unwinds independently of the reach.
        let axis=if amount*end==0. {heading}else{heading.rot_u(-0.61*end*amount)};
        // On a switch double, catch the tails behind both boots.
        // Keep that grip behind the brakes through the entire spin.
        let heel=switch_entry && end==0.;
        // The boots sweep a longer arc than the hands on this grab.
        // Easing twice would whip the shins past the hips on release.
        Self{axis,amount:if heel {reach}else{amount},end,heel}
    }

    pub fn double_grip(&self,ski:Basis,origin:P,side:f64)->P {
        if self.heel {ski.map(origin,side*0.048,0.021,-0.31)}
        else {ski.map(origin,side*0.04,0.026,0.33)}
    }

    pub fn blade(&self,free:Basis,side:f64)->Basis {
        if self.amount==0. {return free.rot_r(-0.20)}
        let (spread,lift)=if self.heel {(0.057,0.315)}
            else if self.end==0. {(0.065,0.12)}
            else if self.end==side {(0.075,0.01)}else{(0.055,0.19)};
        free.rot_u(side*spread*self.amount).rot_r(-0.20-lift*self.amount)
    }

    pub fn boot(&self,feet:P,side:f64)->P {
        let (width,rise,lead)=if self.heel {(-0.023,0.513,0.267)}
            else if self.end==0. {(-0.055,0.205,0.06)}
            else if self.end==side {(0.020,0.093,-0.09)}else{(0.010,0.22,0.018)};
        // Swing forward below the knees before lifting the heels.
        let a=self.amount;
        let arc=if self.heel {a*(1.-a)}else{0.};
        self.axis.map(feet,side*(0.175+width*a),0.14+rise*a-0.35*arc,-0.06+lead*a+0.95*arc)
    }

    pub fn body(&self,feet:P,bank:f64)->(P,Basis,Basis) {
        let a=self.amount;
        let single=self.end.abs();
        let (rise,back,fold)=if self.heel {(0.015,0.34,0.52)}else{(-0.04,0.15+0.055*single,0.65)};
        let hips=self.axis.map(feet,bank*0.20,0.74+rise*a,0.02-back*a);
        let belt=self.axis.rot_f(bank).rot_r(0.28);
        let chest=belt.rot_r(0.18+fold*a).rot_f(-bank*0.35+0.09*self.end*a);
        (hips,belt,if self.end*a==0. {chest}else{chest.rot_u(0.33*self.end*a)})
    }

    pub fn knee(&self,ski:Basis,slope:Basis,edge:f64,side:f64)->P {
        // Follow the thigh through the tuck. Following a rising tip
        // can reverse the knee as the ski swings up under the hips.
        let riding=ski.f.add(slope.r.mul(edge*0.28+side*0.06));
        let lateral=if self.heel {0.374*side}else if self.end==0. {-0.12*side}else{0.08*side};
        riding.lerp(self.axis.vec(lateral,0.42,1.),self.amount)
    }
}

pub(super) fn wrists(p:&mut Pose,m:Motion) {
    let a=m.posture.map_or(1.,|v|v.0)*smooth01(m.reach,0.,1.);
    if a<=0. {return}
    let double=matches!(m.grip,Grip::Standard);
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        if !double && (i==0)!=matches!(m.grip,Grip::Front) {continue}
        let ski=p.ski_b[i];
        let aim=if double {ski.vec(-side,if m.switch_entry {0.15}else{0.34},0.)}else{ski.vec(-side,-2.10,0.)};
        let b=p.hand_b[i].blend(Basis::from_u_hint_f(ski.f,aim),a);
        let target=p.hand[i].sub(b.f.mul(helmet::PALM*a));
        let root=p.shoulder[i];
        let pole=if double {ski.vec(side,-0.55,if m.switch_entry {-0.30}else{0.25})}else{ski.vec(side*0.6,-0.3,-0.7)};
        let hint=p.elbow[i].sub(root).lerp(pole.mul(0.25),a);
        (p.elbow[i],p.hand[i])=solve_ik(root,target,UPPER_ARM,FOREARM,hint);
        p.hand_b[i]=b;
    }
}
