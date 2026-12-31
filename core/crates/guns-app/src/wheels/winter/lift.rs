//! One sampled rope for the tow arms, chair grips and passenger cameras.
//! Heights and sag are scenery approximations, not lift engineering data.
use super::*;
use std::sync::OnceLock;

pub(super) const HANGER:f64=2.6;
pub(super) const STEPS:usize=12;
const ROLLER_KICK:f64=0.022;
const DAMPING:f64=0.84;

// World angles, sampled from the same crossing as the carrier. A rider
// joining a friend's chair partway up gets its exact current motion.
#[derive(Default,Clone,Copy)]
pub(super) struct Sway {
    pub seat:f64,
    pub torso:f64,
    pub shin:f64,
    pub boot:f64,
}

// Response to the moving knee, or to the backrest for the upper body.
// q'' + 2*d*q' + k*q = follow*k*seat + lever*seat''.
// The chair mode is exp((-DAMPING + iw)t). Evaluate the forced mode and
// its free decay together. Include the pivot velocity jump at each wheel.
fn response(x:f64,w:f64,k:f64,d:f64,follow:f64,lever:f64)->f64 {
    use guns_core::math::{exp,sin_cos};
    let a=DAMPING*DAMPING-w*w;
    let b= -2.*DAMPING*w;
    let (nr,ni)=(follow*k+lever*a,lever*b);
    let (dr,di)=(a-2.*d*DAMPING+k,b+2.*d*w);
    let norm=dr*dr+di*di;
    let (re,im)=((nr*dr+ni*di)/norm,(ni*dr-nr*di)/norm);
    let natural=(k-d*d).sqrt();
    let initial=((lever-re)*w+(DAMPING-d)*im)/natural;
    let (s,c)=sin_cos(w*x);
    let (u,v)=sin_cos(natural*x);
    ROLLER_KICK*(exp(-DAMPING*x)*(re*s+im*c)+exp(-d*x)*(initial*u-im*v))
}

pub(super) struct Rope {
    pub nodes:Vec<V3>,
    metres:Vec<f64>,
    pub length:f64,
    pub up:V3,
    pub side:V3,
    pub seconds:f64,
}
pub(super) fn rope(index:usize)->&'static Rope {
    static LINES:OnceLock<[Rope;LIFTS.len()]>=OnceLock::new();
    &LINES.get_or_init(||std::array::from_fn(Rope::new))[index]
}

impl Rope {
    fn new(i:usize)->Self {
        let (_,a,b)=LIFTS[i];
        let base=v3(a[0],0.,a[1]);
        let axis=v3(b[0],0.,b[1])-base;
        let up=axis.unit();
        let side=V3::UP.cross(up);
        let tram=i==3;
        let spans=if tram {3}else{(axis.length()/51.).ceil() as usize};
        let sag=if tram {8.}else{0.86};
        let floor=|p:V3|[-2.5,0.,2.5].into_iter().map(|dx|{
            let q=p+side*dx;
            height(q.x,q.z)
        }).fold(f64::NEG_INFINITY,f64::max);
        let mut towers:Vec<_>=(0..=spans).map(|j|{
            let p=base+axis*(j as f64/spans as f64);
            p+V3::UP*(floor(p)+if tram {14.}else{8.5})
        }).collect();
        // Reserve clearance on both lanes, including the crests between towers.
        for j in 0..spans {
            let mut raise=0_f64;
            let steps=if tram {320}else{56};
            for k in 0..=steps {
                let t=k as f64/steps as f64;
                let p=towers[j].lerp(towers[j+1],t);
                raise=raise.max(floor(p)+6.5+4.*sag*t*(1.-t)-p.y);
            }
            towers[j].y+=raise;
            towers[j+1].y+=raise;
        }
        let mut nodes=vec![towers[0]];
        let mut metres=vec![0.];
        let mut length=0.;
        for pair in towers.windows(2) {
            for k in 1..=STEPS {
                let t=k as f64/STEPS as f64;
                let p=pair[0].lerp(pair[1],t)-V3::UP*(4.*sag*t*(1.-t));
                length+=(p-*nodes.last().unwrap()).length();
                nodes.push(p);
                metres.push(length);
            }
        }
        Self{nodes,metres,length,up,side,seconds:if tram {420.}else{length/5.}}
    }
    pub fn at(&self,t:f64)->V3 {
        let d=t.clamp(0.,1.)*self.length;
        let k=self.metres.partition_point(|&s|s<d).max(1);
        self.nodes[k-1].lerp(self.nodes[k],(d-self.metres[k-1])/(self.metres[k]-self.metres[k-1]))
    }
    // Seconds since the nearest crossarm. Negative on approach. Both
    // directions use distance along the sagging rope, including on the tram.
    pub fn crossing(&self,t:f64,sign:f64)->f64 {
        let d=t.clamp(0.,1.)*self.length;
        let span=self.metres.partition_point(|&s|s<d).saturating_sub(1)/STEPS;
        let a=d-self.metres[span*STEPS];
        let b=self.metres[(span+1)*STEPS]-d;
        sign*(if a<b {a}else{-b})*self.seconds/self.length
    }
    pub fn pitch(&self,t:f64,sign:f64)->f64 {
        use guns_core::math::{exp,sin,smoothstep,G0};
        let age=self.crossing(t,sign);
        if !(-0.15..4.).contains(&age) {return 0.}
        let mut pitch=0.;
        // Damped pendulum under the grip. Give each wheel a small impulse.
        let w=(G0/HANGER).sqrt();
        for step in [-1.,0.,1.] {
            let x=age-step*guns_audio::ROLLER_INTERVAL;
            if x>0. {pitch+=ROLLER_KICK*exp(-DAMPING*x)*sin(w*x);}
        }
        pitch*(1.-smoothstep(age,3.,4.))
    }
    pub fn sway(&self,t:f64)->Sway {
        use guns_core::math::{G0,smoothstep};
        let age=self.crossing(t,1.);
        if !(-guns_audio::ROLLER_INTERVAL..4.).contains(&age) {return Sway::default()}
        let fade=1.-smoothstep(age,3.,4.);
        let w=(G0/HANGER).sqrt();
        let mut q=Sway{seat:self.pitch(t,1.),..Default::default()};
        for offset in [-1.,0.,1.] {
            let x=age-offset*guns_audio::ROLLER_INTERVAL;
            if x<=0. {continue}
            q.torso+=fade*response(x,w,88.,8.,0.56,0.);
            // The ski or deck adds inertia below the ankle. A free boot
            // has a shorter period and swings back sooner.
            let arm=HANGER-0.09;
            q.shin+=fade*response(x,w,G0/0.54,1.32,0.,arm/0.54);
            q.boot+=fade*response(x,w,G0/0.36,1.64,0.,arm/0.36);
        }
        q
    }
    pub fn carrier(&self,t:f64,sign:f64)->(V3,V3,V3) {
        let (s,c)=guns_core::math::sin_cos(self.pitch(t,sign));
        let forward=self.up*sign;
        let vertical=V3::UP*c+forward*s;
        let seat=self.at(t)+self.side*(2.5*sign)+(V3::UP-vertical)*HANGER;
        (seat,vertical,forward*c-V3::UP*s)
    }
}

impl Seat {
    pub(super) fn ride_lift(&mut self,t:f64) {
        if t>=1. {return self.ready()}
        let route=rope(LIFT[self.run]);
        self.lift=t;
        self.phase=Phase::Lift;
        self.stop=None;
        let p=route.carrier(t,1.).0;
        let r=&mut self.rider;
        r.x=p.x;r.y=p.y;r.z=p.z;r.yaw=route.up.heading();
        r.edge=0.;r.wing=0.;r.vx=0.;r.vy=0.;r.vz=0.;
        if t==0. {self.first_person=false;}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suspended_boot_responds_to_the_acceleration_of_the_knee() {
        let w=(guns_core::math::G0/HANGER).sqrt();
        let k=guns_core::math::G0/0.54;
        let arm=(HANGER-0.09)/0.54;
        let leg=|x|response(x,w,k,1.32,0.,arm);
        let seat=|x:f64|ROLLER_KICK*guns_core::math::exp(-DAMPING*x)*guns_core::math::sin(w*x);
        let dt=0.0001;
        assert!(leg(0.).abs()<1e-9 && (leg(dt)/dt-arm*ROLLER_KICK*w).abs()<0.0001);
        for n in 1..300 {
            let t=n as f64/100.;
            let second=|f:&dyn Fn(f64)->f64|(f(t+dt)+f(t-dt)-2.*f(t))/(dt*dt);
            let speed=(leg(t+dt)-leg(t-dt))/(2.*dt);
            assert!((second(&leg)+2.*1.32*speed+k*leg(t)-arm*second(&seat)).abs()<1e-6);
        }
    }

    #[test]
    fn the_chair_passes_under_the_body_then_the_equipment_settles() {
        for i in 0..LIFTS.len() {
            let line=rope(i);
            let at=|seconds:f64|line.sway((line.metres[STEPS]/line.length)+seconds/line.seconds);
            let first=at(0.);
            assert!(first.shin>first.seat && first.torso<first.seat);
            assert!(at(0.8).shin<0. && at(0.8).seat>0.);
            assert!(at(0.8).torso.abs()<at(0.8).seat.abs());
            for rate in [5,24,30,60,120] {
                let mut peak=0_f64;
                let mut separate=0_f64;
                let mut last=at(-1.);
                for frame in -rate..=4*rate {
                    let s=at(f64::from(frame)/f64::from(rate));
                    assert!((s.shin-last.shin).abs()*f64::from(rate)<0.8);
                    peak=peak.max(s.shin.abs());
                    separate=separate.max((s.shin-s.boot).abs());
                    last=s;
                }
                assert!(peak>0.06 && peak<0.09 && separate>0.025);
                assert!(last.seat.abs()+last.shin.abs()+last.boot.abs()+last.torso.abs()<1e-7);
            }
        }
    }
}
