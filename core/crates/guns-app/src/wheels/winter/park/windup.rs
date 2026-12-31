//! A fresh direction at a marked lip sets rotation against the snow.
//! Carving into the window never steals the steering from either player.
use super::*;
use guns_core::math::{approach,lag,smoothstep};

#[derive(Clone,Copy,Default)]
pub(in super::super) struct Twist {
    pub stance:f64,
    pub gaze:f64,
    pub chest:f64,
    pub arms:f64,
}

const WINDOW_S:f64=0.30;
const CENTRED:f64=0.16;
const LIMIT:f64=4.2;

#[derive(Default)]
pub(in super::super) struct Windup {
    pub pose:Twist,
    pub seed:f64,
    steering:bool,
}

impl Windup {
    pub fn seconds_to_lip(r:&Rider)->Option<f64> {
        if !r.grounded || r.fallen || r.vz<9. {return None}
        let dz=hill::JUMPS.iter().find(|&&lip|lip>=r.z-0.65)?-r.z;
        let t=dz.max(0.)/r.vz;
        let x=r.x+r.vx*t;
        if (x+205.).abs()>hill::FACE-0.25 || (r.x+205.).abs()>hill::FACE {return None}
        Some(t)
    }
    pub fn on_snow(&mut self,r:&Rider,input:&mut Input) {
        let turn=input.turn;
        let was=self.steering;
        self.steering=turn.abs()>CENTRED;
        // Lean and turn share a stick. A slight downward tilt while
        // flicking left or right should not switch into a hard carve.
        let braking= -input.lean>0.25_f64.max(0.6*turn.abs());
        if !self.steering || input.jump || braking ||
            !Self::seconds_to_lip(r).is_some_and(|t|t<=WINDOW_S) ||
            (was && self.seed*turn<=0.) {
            self.seed=0.;
            return
        }
        // Deliberately below the amount that could score a spin or cost
        // a fall by itself. Releasing at the lip still lands straight.
        self.seed=approach(self.seed,turn*LIMIT,DT*20.);
        input.turn=0.;
    }
    pub fn launch(&mut self)->f64 {
        let seed=self.seed;
        self.seed=0.;
        self.steering=false;
        seed
    }
    pub fn cue(&self,r:&Rider)->Option<String> {
        if self.seed!=0. {
            let side=if self.seed>0. {"RIGHT"}else{"LEFT"};
            return Some(format!("HOLD {side} TO LIP  {:.0}%",100.*self.seed.abs()/LIMIT))
        }
        let t=Self::seconds_to_lip(r)?;
        if self.steering || t>1.5 {return None}
        if t>WINDOW_S {Some(format!("WIND UP IN  {:.1} S",((t-WINDOW_S)*10.).ceil()*0.1))}
        else {Some("WIND UP NOW  /  LEFT OR RIGHT".into())}
    }

    // The feet can keep turning while the eyes pick a landing. Move
    // toward a neutral stance mid-spin, then open over one shoulder.
    // A brake tap can change the forecast by 180 in one tick. It must
    // never move the head by 180 in one tick.
    pub fn follow(&mut self,board:bool,switch:bool,rate:f64,spin:f64,left:u32,reach:f64) {
        let back=f64::from(switch^(halves(coast(spin,rate,left))%2!=0));
        let middle=if board {0.42}else{0.12};
        // Begin unwinding the switch stance on the face. Waiting for
        // take-off leaves too little room for an immediate tip grab.
        let coil=self.seed/LIMIT;
        let prepare=smoothstep(coil.abs(),0.,0.85);
        let free=smoothstep(rate.abs(),0.45,4.6)*smoothstep(f64::from(left),8.,62.);
        let target=(back+(middle-back)*free.max(prepare)).min(1.-reach*if board {0.28}else{0.57});
        let p=&mut self.pose;
        // Leave angular room for the head to lead the bindings at speed.
        let step=(5.6-free*1.75)*DT/if board {PI}else{2.52};
        p.stance+=((target-p.stance)*lag(DT,0.073)).clamp(-step,step);
        // Load against the snow, then unwind from the head down through
        // the shoulders and arms. Keep these on the fixed physics clock.
        let speed=rate/6.4;
        p.gaze+=((speed*0.61-coil*0.08-p.gaze)*lag(DT,0.073)).clamp(-2.1*DT,2.1*DT);
        p.chest+=(speed*0.31-coil*0.48-p.chest)*lag(DT,0.096);
        p.arms+=(speed*0.21-coil*0.51-p.arms)*lag(DT,0.133);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(gear:usize,offset:f64)->Seat {
        let mut s=Seat::new(gear,offset);
        s.run=PARK;
        s.ready();
        s.begin();
        s
    }

    #[test]
    fn steering_belongs_to_the_rider_until_a_new_turn_on_the_face() {
        let mut r=run(0,0.).rider;
        r.vz=20.;
        let mut w=Windup::default();
        let check=|w:&mut Windup,r:&Rider,turn,lean,jump| {
            let mut input=Input{turn,lean,jump};
            w.on_snow(r,&mut input);
            input.turn
        };
        for z in [1673.,1675.,1678.] {
            r.z=z;
            assert_eq!(check(&mut w,&r,0.6,0.,false),0.6);
            assert_eq!(w.seed,0.);
        }
        for (turn,brake,jump) in [(0.,0.,false),(-1.,0.,false),(1.,-1.,false),(1.,0.,true)] {
            check(&mut w,&r,0.,0.,false);
            assert_eq!(check(&mut w,&r,1.,0.,false),0.);
            assert!(w.seed>0.);
            assert_eq!(check(&mut w,&r,turn,brake,jump),turn);
            assert_eq!(w.launch(),0.);
        }
        for sign in [-1.,1.] {
            for tilt in [-0.42,-0.27,0.,0.27,0.42] {
                let turn=sign*0.90;
                assert_eq!(check(&mut w,&r,turn,tilt,false),0.);
                assert!(w.launch()*sign>0.);
            }
        }
        for (x,vx,vz) in [(-197.,0.,20.),(-205.,-70.,20.),(-205.,0.,8.)] {
            r.x=x;r.vx=vx;r.vz=vz;
            assert_eq!(check(&mut w,&r,-1.,0.,false),-1.);
            assert_eq!(w.launch(),0.);
        }
        let angle=coast(0.,LIMIT,180);
        assert!(angle<WINDOW);
        assert_eq!(halves(angle),0);
    }

    #[test]
    fn drift_changes_alignment_but_never_buys_another_half_turn() {
        let mut s=run(1,0.);
        for sign in [-1.,1.] {
            s.spin=sign*1.54;
            s.line.drift=sign*1.10;
            let (angle,miss)=s.release();
            assert_eq!(miss,Miss::None);
            assert_eq!(halves(angle),0);
            assert_eq!(halves(s.line.alignment(angle)),sign as i32);
            s.line.drift=0.;
            assert_eq!(s.release().1,Miss::Spin);
        }
    }

    #[test]
    fn checking_a_spin_can_rescue_a_sideways_forecast_and_reset_clears_the_coil() {
        for gear in 0..2 {
            let mut s=run(gear,-1.6);
            for _ in 0..1250 {
                if Windup::seconds_to_lip(&s.rider).is_some_and(|t|t<=0.20) {s.input.turn=1.;}
                s.tick(false);
                if s.air>0 {break}
            }
            assert!(s.rate>3.6);
            while s.air>0 && s.release().0<PI+0.79 {s.tick(false);}
            assert_eq!(s.release().1,Miss::Spin);
            s.input.turn= -1.;
            for _ in 0..18 {
                s.tick(false);
                if s.release().1==Miss::None {break}
            }
            assert_eq!(s.release().1,Miss::None);
            s.input.turn=0.;
            for _ in 0..s.line.remaining {s.tick(false);}
            assert!(s.rider.grounded && s.switch && s.falls==0);
            assert_eq!(s.points,180);
            s.line.wind.seed=LIMIT;
            s.respawn();
            assert_eq!(s.line.wind.launch(),0.);
            assert_eq!(s.line.wind.pose.stance,0.);
        }
    }

    #[test]
    fn both_lanes_can_set_a_spin_ride_switch_and_keep_the_predicted_score() {
        for gear in 0..2 {
            for (offset,sign) in [(-1.6,1.),(1.6,-1.)] {
                for n in 1..=3 {
                    for switch in [false,true] {
                        let mut s=run(gear,offset);
                        let mut straight=run(gear,offset);
                        s.switch=switch;
                        s.line.grip=Grip::Front;
                        for _ in 0..1250 {
                            if Windup::seconds_to_lip(&s.rider).is_some_and(|t|t<=0.20) {s.input.turn=sign;}
                            s.tick(false);
                            straight.tick(false);
                            let (a,b)=(&s.rider,&straight.rider);
                            assert_eq!((a.x,a.z,a.yaw),(b.x,b.z,b.yaw));
                            if s.air>0 {break}
                        }
                        assert!(s.rate*sign>3.6);
                        let landing=s.ticks+s.line.remaining;
                        let mut released=false;
                        while s.ticks<landing {
                            let (angle,miss)=s.release();
                            if !released && (angle.abs()-f64::from(n)*PI).abs()<0.14 {
                                assert_eq!(miss,Miss::None);
                                s.input.turn=0.;
                                released=true;
                            }
                            s.grab=s.air<70;
                            s.tick(false);
                        }
                        assert!(released && s.rider.grounded && s.falls==0,"{gear} {offset} {n} {switch}");
                        assert_eq!(s.last.spin,n*sign as i32);
                        assert_eq!(s.switch,switch^(n%2!=0));
                        let score=n as u32*180+150+75*u32::from(switch);
                        assert_eq!(s.line.card[0].unwrap().points,score);
                        for _ in 0..60 {s.tick(false);}
                        assert_eq!(s.points,score);
                        assert!((s.line.wind.pose.stance-f64::from(s.switch)).abs()<0.025);
                    }
                }
            }
        }
    }
}
