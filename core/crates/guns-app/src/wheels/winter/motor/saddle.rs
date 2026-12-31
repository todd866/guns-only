//! Snowmobile load transfer, shared by the two cameras, sound and pad.
//! Keep the sprung mass separate from the ground-following belt and runners.
use super::*;
use guns_core::math::G0;

#[derive(Default)]
struct Damper {x:f64,rate:f64}

impl Damper {
    fn follow(&mut self,target:f64,frequency:f64)->f64 {
        self.rate+=DT*frequency*(frequency*(target-self.x)-1.45*self.rate);
        self.x+=DT*self.rate;
        self.x
    }
}

#[derive(Default)]
pub struct Saddle {
    seat:Damper,legs:Damper,shock:Damper,rock:Damper,
    pub lane:f64,
    pub lean:f64,
    pub stand:f64,
    pub pitch:f64,
    pub compression:f64,
    pub gaze:f64,
    pub brake:f64,
    pub gas:f64,
    pub load:f64,
    pub pulse:f64,
    // Positions of the left steel, belt and right steel in world space.
    pub marks:VecDeque<[V3;3]>,
    pub odd:bool,
}

impl Saddle {
    pub(super) fn step(&mut self,r:&Rider,old:V3,speed:f64,steer:f64,drive:f64,snow:Surface) {
        let up=v3(-snow.dx,1.,-snow.dz).unit();
        let nose=V3::from_heading(r.yaw,0.).reject(up).unit();
        let dv=(v3(r.vx,r.vy,r.vz)-old)*(1./(DT*G0));
        let rise=dv.dot(up).clamp(-1.4,2.);
        let push=dv.dot(nose).clamp(-1.4,1.);
        let pace=smoothstep(speed.abs(),0.,12.);
        // Steering at rest moves the wrists. In a corner, wait for
        // lateral acceleration before moving the hips off the seat.
        let side=(r.edge/0.42).clamp(-1.,1.)*pace;
        self.lean=self.seat.follow(side,11.).clamp(-1.,1.);
        self.gaze+=(0.31*steer+0.12*side-self.gaze)*lag(DT,0.085);
        self.gas+=(drive.max(0.)-self.gas)*lag(DT,0.055);
        self.brake+=((-drive).max(0.)-self.brake)*lag(DT,0.052);
        let lift=pace*(0.28+side.abs()*0.53+0.19*self.gas+0.20*snow.powder);
        self.stand=self.legs.follow(lift,9.).clamp(0.,1.);
        self.compression=self.shock.follow(rise,21.).clamp(-1.,1.);
        self.pitch=self.rock.follow(push,13.).clamp(-1.,1.);
        let bump=(self.shock.rate.abs()*0.032).min(0.5);
        self.load=pace*(0.18+0.27*snow.powder+0.33*self.brake+0.16*self.gas);
        self.pulse=(self.load*0.30+bump+0.19*self.lean.abs()+0.12*self.pitch.abs()*pace).clamp(0.,0.8);
        let p=v3(r.x,r.y,r.z);
        let rear=p-nose*if speed<0. {-0.18}else{1.16};
        if speed.abs()<0.1 || self.marks.back().is_some_and(|last|(last[1]-rear).length_sq()<0.14) {return}
        let side=up.cross(nose)*0.46;
        let front=p+nose*0.96;
        let mark=[front-side,rear,front+side].map(|q|v3(q.x,height(q.x,q.z)+0.067,q.z));
        if self.marks.len()>=280 {self.marks.pop_front();self.odd= !self.odd;}
        self.marks.push_back(mark);
    }
}
