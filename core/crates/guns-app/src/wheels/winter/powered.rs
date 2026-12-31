//! A folding electric wing over the park. Position and velocity belong to
//! the same rider in flight and on skis. Only the forces change on contact.
use super::*;
use guns_core::math::{atan2,cos,lag,lerp,sin,sin_cos,smoothstep,TAU};
pub(super) mod course;

pub(super) const FINISH:f64=2420.;
pub(super) const AIM:f64=2340.;
const LAND_FROM:f64=2260.;
const LAND_TO:f64=2395.;
const LANE_HALF:f64=10.;
const BURST:u32=174;

#[derive(Clone,Copy,Default)]
pub(super) struct Wing {
    pub active:bool,
    pub open:f64,
    pub power:f64,
    pub rotor:f64,
    pub bank:f64,
    pub pitch:f64,
    pub speed:f64,
    pub clearance:f64,
    pub thrust:u32,
    pub charges:u32,
    pub wind:[f64;3],
    pub crossed:u32,
    pub last:u32,
    pub landed:bool,
    pub touchdown:[f64;2],
    pub impact:f64,
    pub reason:&'static str,
    pub best:u32,
}

impl Wing {
    pub fn burst_left(&self)->f32 {self.thrust as f32/BURST as f32}
    pub fn stage(&mut self,r:&mut Rider) {
        *self=Self{active:true,charges:3,best:self.best,..Self::default()};
        r.y=skyline::deck_height();
        r.yaw=0.;
        r.grounded=true;
        self.clearance=r.y-height(r.x,r.z);
    }
    pub fn launch(&mut self,r:&mut Rider) {
        r.grounded=false;
        r.vz=28.;
        r.vy=1.8;
        self.speed=28.;
        self.pitch=0.065;
        self.power=0.8;
    }

    // The stabiliser trims for the slope a little over a second ahead.
    // It never sees the hoops or changes position. A dive can still hit
    // a ridge, and a late flare can carry the skis over the landing lane.
    fn fly(&mut self,r:&mut Rider,input:Input,air:breeze::Air) {
        let approach=smoothstep(r.z,2110.,2210.);
        let brake=approach*(-input.lean).max(0.);
        if input.jump && self.thrust==0 && self.charges>0 && r.z<2150. {
            self.charges-=1;
            self.thrust=BURST;
        }
        let surge=smoothstep(f64::from(self.thrust),0.,38.);
        self.thrust=self.thrust.saturating_sub(1);
        self.wind=air.at(r.x,r.y+0.8,r.z);
        let [wx,wy,wz]=self.wind;
        self.power+=lag(DT,0.22)*(lerp(0.53+0.47*surge,0.08,approach)-self.power);
        self.rotor=(self.rotor+DT*(9.+self.power*106.))%TAU;
        self.bank+=lag(DT,0.265)*(input.turn*lerp(0.93,0.49,approach)-self.bank);
        let yaw_rate=14.*sin(self.bank)/self.speed.max(19.)-0.84*r.yaw;
        r.yaw=(r.yaw+DT*yaw_rate).clamp(-0.76,0.76);
        let (side,along)=sin_cos(r.yaw);
        let forward=self.speed*cos(self.pitch);
        let look=1.05;
        let ahead=r.z+forward*along*look;
        let floor=height(r.x+forward*side*look,ahead);
        let cruising=39.-7.*smoothstep(ahead,560.,1140.)-9.*smoothstep(ahead,1660.,2130.);
        let target=lerp(cruising,-4.,smoothstep(ahead,2180.,2350.));
        let sink=(floor+target-r.y)/look;
        let landing=smoothstep(r.z,2150.,2240.);
        let command=lerp(input.lean,input.lean.max(0.),landing);
        let elevator= -command*0.37+brake*0.048;
        let trim=atan2(sink,forward.max(14.));
        let requested=(trim+elevator-0.075*(1.-cos(self.bank))).clamp(-0.84,0.38);
        let rate=((requested-self.pitch)*2.65).clamp(-0.55,0.64);
        self.pitch+=rate*DT;
        // Drag rises in a bank. Diving converts height to airspeed. The
        // flare exposes the rider and skis to the air stream.
        let drag=0.0057+0.003*(1.-cos(self.bank))+approach*0.006+brake*0.010;
        let accel=9.6*self.power+10.8*surge-9.80665*sin(self.pitch)-drag*self.speed*self.speed;
        self.speed=(self.speed+DT*accel).clamp(14.,68.);
        let horizontal=self.speed*cos(self.pitch);
        r.vx=side*horizontal+wx;
        r.vy=self.speed*sin(self.pitch)+wy;
        r.vz=along*horizontal+wz;
        r.x+=r.vx*DT;
        r.y+=r.vy*DT;
        r.z+=r.vz*DT;
        self.clearance=r.y-height(r.x,r.z);
        let spread=smoothstep(r.z,skyline::START,skyline::START+27.);
        let fold=smoothstep(self.clearance,1.8,13.)*(1.-0.37*brake);
        self.open=spread*lerp(1.,fold,landing);
    }
}

impl Seat {
    pub(super) fn fly_drone(&mut self,storm:bool) {
        self.ticks+=1;
        let air=self.air_at_tick(storm);
        self.impact*=0.931;
        self.compression*=0.953;
        let input=self.input;
        self.input.jump=false;
        let r=&mut self.rider;
        let wing=&mut self.drone;
        self.balance.step(r,self.compression);
        self.camera_yaw+=lag(DT,0.118)*(r.yaw-self.camera_yaw);
        if wing.landed {
            wing.power*=0.966;
            wing.rotor=(wing.rotor+DT*wing.power*110.)%TAU;
            r.step(self.input,|x,z|surface(x,z,storm));
            self.snow_depth=hill::depth(r.x,r.z,storm);
            self.wake.contact(r,input.lean,self.snow_depth,0.,storm);
            if r.fallen || (r.x-skyline::X).abs()>46. {
                return self.drone_miss("LEFT THE RUNOUT")
            }
            if r.z>=FINISH && r.grounded {
                if (r.x-skyline::X).abs()>14. {return self.drone_miss("MISSED THE FINISH")}
                self.phase=Phase::Finish;
                self.stop=Some(runout::Stop::new(r,self.input.turn,self.offset));
                let bonus=9600u32.saturating_sub(self.ticks)/10;
                self.points+=bonus.min(270);
                wing.best=wing.best.max(self.points);
            }
            return
        }
        self.air+=1;
        let old=*r;
        wing.fly(r,input,air);
        if self.next<course::GATES.len() {
            let [x,y,z,radius]=course::gate(self.next);
            if r.z>=z {
                let t=((z-old.z)/(r.z-old.z).max(0.001)).clamp(0.,1.);
                let dx=lerp(old.x,r.x,t)-x;
                let dy=lerp(old.y,r.y,t)+0.8-y;
                let miss=(dx*dx+dy*dy).sqrt();
                self.next+=1;
                wing.crossed=self.ticks;
                wing.last=0;
                if miss<radius-1.3 {
                    self.gates+=1;
                    wing.last=100+(75.*(1.-miss/(radius-1.3))) as u32;
                    self.points+=wing.last;
                }else if miss<radius+1.65 {
                    wing.speed*=0.84;
                    self.impact=0.63;
                }
            }
        }
        if (r.x-skyline::X).abs()>144. {return self.drone_miss("OFF COURSE")}
        if r.z>LAND_TO {return self.drone_miss("OVERSHOT THE LANDING")}
        if wing.clearance>0. {return}
        let snow=surface(r.x,r.z,storm);
        let normal=(1.+snow.dx*snow.dx+snow.dz*snow.dz).sqrt();
        let impact=((r.vx*snow.dx+r.vz*snow.dz-r.vy)/normal).max(0.);
        r.y=snow.height;
        wing.impact=impact;
        if r.z<LAND_FROM {return self.drone_miss("TOUCHED DOWN EARLY")}
        if (r.x-skyline::X).abs()>LANE_HALF {return self.drone_miss("OUTSIDE THE BLUE LANE")}
        if impact>6.2 || wing.bank.abs()>0.38 || r.yaw.abs()>0.4 {
            return self.drone_miss("HARD LANDING")
        }
        let tangent=v3(r.vx,r.vy,r.vz)+v3(-snow.dx,1.,-snow.dz)*(impact/normal);
        r.vx=tangent.x;
        r.vy=tangent.y;
        r.vz=tangent.z;
        r.grounded=true;
        r.normal_g=1.;
        r.touchdown=impact;
        wing.open=0.;
        wing.landed=true;
        wing.clearance=0.;
        wing.touchdown=[r.x,r.z];
        self.air=0;
        self.impact=(0.14+impact/7.5).min(1.);
        self.compression=self.impact;
        let quality=(1.-(r.x-skyline::X).abs()/12.-(r.z-AIM).abs()/108.-impact/16.).clamp(0.,1.);
        self.points+=150+(quality*400.) as u32;
        self.wake.contact(r,0.,hill::depth(r.x,r.z,storm),self.impact,storm);
    }

    fn drone_miss(&mut self,why:&'static str) {
        let r=&mut self.rider;
        r.grounded=r.y<=height(r.x,r.z)+0.001;
        r.fallen=true;
        if r.grounded {self.drone.open=0.;}
        self.line.catch=athlete::Catch{side:slide::fall_side(r,0.,self.offset),..Default::default()};
        self.drone.reason=why;
        self.drone.power=0.;
        self.phase=Phase::Down(144);
        self.falls+=1;
        self.impact=1.;
        self.job.failed=true;
    }

    pub(super) fn drone_stop(&mut self,n:u32,storm:bool) {
        if n==0 {return}
        let r=&mut self.rider;
        let contact=r.grounded;
        r.step(Input::default(),|x,z|surface(x,z,storm));
        let d=&mut self.drone;
        d.clearance=(r.y-height(r.x,r.z)).max(0.);
        d.open=d.open.min(smoothstep(d.clearance,0.6,9.));
        if r.grounded {
            self.snow_depth=hill::depth(r.x,r.z,storm);
            self.wake.slide(r,self.snow_depth,storm,145-n,self.line.catch.side);
            self.balance.step(r,self.compression);
        }
        self.impact=if !contact && r.grounded {1.}else{self.impact*0.93};
        self.phase=Phase::Down(n-1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entered(second:bool)->Seat {
        let mut s=Seat::new(2,if second {1.6}else{-1.6});
        s.run=PARK;
        s.event.active=true;
        s.ready();
        s.read(DeviceInput{device:Device::Keyboard as u32,keys_pressed:key::J,..Default::default()});
        assert!(s.drone.active && !s.event.active && s.rider.grounded);
        s.read(DeviceInput{device:Device::Keyboard as u32,keys_pressed:key::SPACE,..Default::default()});
        assert_eq!(s.phase,Phase::Riding);
        assert!(!s.rider.grounded);
        s
    }


    #[test]
    fn three_bursts_cannot_stack_or_recharge_in_flight() {
        let mut s=entered(false);
        let boost=DeviceInput{device:Device::Pad as u32,pressed:button::A,..Default::default()};
        for remaining in (0..3).rev() {
            s.read(boost);
            s.tick(false);
            assert_eq!((s.drone.charges,s.drone.thrust),(remaining,BURST-1));
            // A second press during a burst neither extends it nor queues another.
            s.read(boost);
            for _ in 1..BURST {s.tick(false);}
            assert_eq!((s.drone.charges,s.drone.thrust),(remaining,0));
            s.tick(false);
            assert_eq!((s.drone.charges,s.drone.thrust),(remaining,0));
        }
        s.read(boost);
        s.tick(false);
        assert_eq!(s.phase,Phase::Riding);
        assert_eq!((s.drone.charges,s.drone.thrust),(0,0));
    }

    #[test]
    fn missing_a_ring_costs_that_gate_only_and_a_rim_hit_scrubs_speed() {
        for (margin,clip) in [(4.,false),(0.,true)] {
            let mut s=entered(false);
            let [x,y,z,radius]=course::gate(0);
            s.rider.x=x+radius+margin;
            s.rider.y=y-0.8;
            s.rider.z=z-0.01;
            s.tick(false);
            assert_eq!(s.phase,Phase::Riding);
            assert_eq!((s.next,s.gates,s.points,s.drone.last),(1,0,0,0));
            assert_eq!(s.drone.crossed,s.ticks);
            assert_eq!(s.drone.speed<25.,clip);
            assert_eq!(s.impact>0.5,clip);
            let [x,y,z,_]=course::gate(1);
            s.rider.x=x;
            s.rider.y=y-0.8;
            s.rider.z=z-0.01;
            s.tick(false);
            assert_eq!((s.next,s.gates),(2,1));
            assert!(s.points>=174 && s.points==s.drone.last);
        }
    }

    #[test]
    fn failed_approaches_never_pay_and_retry_restages_the_wing() {
        for (x,z,why) in [(0.,AIM,"HARD LANDING"),(11.,AIM,"OUTSIDE THE BLUE LANE"),
            (0.,2240.,"TOUCHED DOWN EARLY"),(0.,2395.1,"OVERSHOT THE LANDING")] {
            let mut s=entered(false);
            let paid=s.job.wallet;
            s.next=course::GATES.len();
            s.points=970;
            s.drone.best=1410;
            s.drone.charges=0;
            s.drone.speed=32.;
            s.drone.pitch= -0.72;
            s.rider.x=skyline::X+x;
            s.rider.z=z;
            s.rider.y=height(s.rider.x,z)+if z>2395. {8.}else{0.01};
            s.tick(false);
            assert_eq!(s.drone.reason,why);
            if why=="HARD LANDING" {assert!(s.drone.impact>6.2);}
            assert_eq!(s.phase,Phase::Down(144));
            assert!(s.job.failed && !s.drone.landed);
            assert_eq!((s.falls,s.drone.best),(1,1410));
            for _ in 0..150 {s.tick(false);}
            s.settle();
            assert_eq!(s.job.wallet,paid);
            assert!(s.job.receipt.is_empty());
            s.read(DeviceInput{device:Device::Pad as u32,pressed:button::A,..Default::default()});
            assert_eq!(s.phase,Phase::Ready);
            assert!(s.drone.active && s.rider.grounded && !s.job.failed);
            assert_eq!((s.drone.reason,s.drone.charges,s.drone.thrust,s.drone.best),("",3,0,1410));
            assert_eq!((s.points,s.falls,s.next,s.ticks),(0,0,0,0));
            assert_eq!((s.rider.z,s.rider.y),(skyline::START,skyline::deck_height()));
            assert_eq!(s.job.wallet,paid);
        }
    }

    #[test]
    fn only_the_finishing_seat_gets_paid_once_and_its_motor_goes_quiet() {
        let mut resort=Resort::new(&crate::land::Plain,3);
        resort.seats[0].begin();
        resort.seats[1]=entered(true);
        let board=resort.seats[0].job.wallet;
        let mut expected=resort.seats[1].job.wallet;
        let mut alone=guns_audio::Heard::default();
        let mut both=guns_audio::Heard::default();
        resort.sound(1,&mut alone);
        resort.sound(2,&mut both);
        assert_eq!(alone.whirr,0.);
        assert!(both.whirr>0. && both.rush>0.);
        // Cross the actual finish plane at a known split on grounded skis.
        let s=&mut resort.seats[1];
        s.drone.landed=true;
        s.next=course::GATES.len();
        s.points=1250;
        s.ticks=7379;
        let r=&mut s.rider;
        r.grounded=true;
        r.x=skyline::X;
        r.z=FINISH-0.01;
        let snow=surface(r.x,r.z,false);
        r.y=snow.height;
        r.vz=14.;
        r.vy=r.vz*snow.dz;
        resort.tick(2);
        let s=&mut resort.seats[1];
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!((s.points,s.drone.best),(1472,1472));
        expected.cash+=32;
        assert_eq!(s.job.wallet,expected);
        assert!(!s.job.receipt.is_empty());
        s.settle();
        for _ in 0..48 {resort.tick(2);}
        let mut finished=guns_audio::Heard::default();
        resort.sound(2,&mut finished);
        assert_eq!(finished.whirr,0.);
        assert!(finished.snow_crowd>0.);
        let [boarder,pilot]=&mut resort.seats;
        assert_eq!(boarder.phase,Phase::Riding);
        assert!(!boarder.drone.active && boarder.ticks==49);
        assert_eq!(boarder.job.wallet,board);
        assert_eq!(pilot.job.wallet,expected);
        pilot.read(DeviceInput{device:Device::Keyboard as u32,keys_pressed:key::R,..Default::default()});
        assert_eq!(pilot.phase,Phase::Ready);
        assert_eq!((pilot.points,pilot.drone.best),(0,1472));
        assert_eq!(pilot.job.wallet,expected);
        assert!(pilot.job.receipt.is_empty());
    }

    #[test]
    fn recorded_keyboard_run_flies_every_gate_then_changes_to_ski_physics() {
        let mut s=entered(false);
        let mut keys=vec![0;12000];
        for line in include_str!("../../../../guns-tools/src/drive/summit.txt").lines() {
            let words=line.split_whitespace().collect::<Vec<_>>();
            if let [start,end,buttons]=words.as_slice() {
                let a=start.parse::<usize>().unwrap();
                let b=end.parse::<usize>().unwrap();
                for name in buttons.split('+') {
                    let k=match name {
                        "LEFT"=>key::LEFT,"RIGHT"=>key::RIGHT,"DOWN"=>key::DOWN,"UP"=>key::UP,
                        "SPACE"=>key::SPACE,"C"=>key::C,_=>panic!("unexpected input"),
                    };
                    for v in &mut keys[a..=b] {*v|=k;}
                }
            }
        }
        let mut land=None;
        for pair in keys.windows(2) {
            let held=pair[1];
            s.read(DeviceInput{device:Device::Keyboard as u32,keys:held,keys_pressed:held&!pair[0],..Default::default()});
            let r=s.rider;
            s.tick(false);
            if s.drone.landed && land.is_none() {
                assert!(s.rider.grounded && !r.grounded);
                assert!((r.vz-s.rider.vz).abs()<1. && (r.x-s.rider.x).abs()<0.1);
                assert!((2260.0..=2395.).contains(&s.rider.z) && s.drone.impact<3.);
                land=Some(s.ticks);
            }
            if s.phase!=Phase::Riding {break}
        }
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!(s.gates,11);
        assert!(land.unwrap()+200<s.ticks);
        assert_eq!(s.drone.charges,0);
    }

    #[test]
    fn remote_can_switch_skyline_to_a_powered_launch() {
        let mut app=crate::App::new(Box::new(crate::land::Plain),b"begun yes\nover alaska-drive\n",false);
        let idle=DeviceInput{device:Device::Keyboard as u32,..Default::default()};
        app.advance(0.,&idle);
        app.fly_to(crate::Go::Drive,&idle);
        let mut w=super::super::super::Wheels::free_drive(&crate::land::Plain,None);
        w.winter=Some(Box::new(Resort::new(&crate::land::Plain,3)));
        app.drive(w);
        for tick in 1..=180 {
            let pressed=match tick {8=>button::DOWN,20=>button::LEFT,32|44|82=>button::CLICK,_=>0};
            let browse=tick==32;
            let raw=DeviceInput{device:Device::Remote as u32,pressed,buttons:pressed,
                touching:u32::from(browse),touch:[if browse {0.65}else{0.},0.],..Default::default()};
            app.advance(f64::from(tick)*DT,&raw);
            let h=app.heard();
            if tick==33 {assert_eq!(h.whirr,0.);}
            if tick==55 {assert!(h.whirr>0. && h.snow_skis==0.);}
            if tick==180 {assert!(h.whirr>0.9 && h.snow_wing==0.);}
        }
    }

    #[test]
    fn both_storm_and_clear_runs_score_all_eleven_hoops_on_the_stick() {
        for (second,storm) in [(false,false),(true,true)] {
            let mut s=entered(second);
            for tick in 1..=15000 {
                let r=&s.rider;
                let [x,_,z,_]=if s.drone.landed {[skyline::X,0.,FINISH,0.]}
                    else if s.next<course::GATES.len(){course::gate(s.next)}
                    else{[skyline::X,0.,AIM,0.]};
                let speed=(r.vz.max(15.)*0.96).min(60.);
                let t=((z-r.z)/speed).clamp(0.7,3.);
                let velocity=((x-r.x)/t).clamp(-12.,12.);
                let turn=if s.drone.landed {
                    ((x-r.x)*0.022-r.vx*0.081).clamp(-0.45,0.45)
                }else{
                    ((velocity-s.drone.wind[0])/15.+(velocity-r.vx)*0.112).clamp(-1.,1.)
                };
                let boost=matches!(tick,300|2100|4260);
                let flare=!s.drone.landed && r.z>2230.;
                s.read(DeviceInput{device:Device::Pad as u32,left:[turn as f32,if flare {-1.}else{0.}],
                    pressed:if boost {button::A}else{0},..Default::default()});
                let was=s.drone.landed;
                let count=s.next;
                s.tick(storm);
                if s.next!=count || s.drone.landed!=was || tick%1000==0 || s.phase!=Phase::Riding {
                    let r=&s.rider;
                    eprintln!("drone {storm} {tick} {:?} gate {} score {} pos {:.1} {:.1} {:.1} clear {:.1} vz {:.2} hit {:.2} {}",
                        s.phase,s.next,s.points,r.x,r.y,r.z,s.drone.clearance,r.vz,s.drone.impact,s.drone.reason);
                }
                if s.phase!=Phase::Riding {break}
            }
            assert_eq!(s.phase,Phase::Finish);
            assert_eq!(s.gates,11);
        }
    }
}
