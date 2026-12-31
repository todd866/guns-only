//! The timing stripe freezes a result, never the equipment. Each seat
//! keeps its own snow contact and clock for the sideways braking turn.
use super::*;
use guns_core::math::{G0,approach,atan2,lerp,smoothstep,wrap_pi};

pub(super) struct Stop {
    pub age:u32,
    pub pose:[f64;3],
    pub bearing:f64,
    pub side:f64,
    path:f64,
    entry:f64,
    skew:f64,
    still:u32,
}

impl Stop {
    pub fn new(r:&Rider,turn:f64,lane:f64)->Self {
        let entry=r.speed();
        let bearing=if entry>0.4 {atan2(r.vx,r.vz)}else{r.yaw};
        let skew=wrap_pi(r.yaw-bearing);
        // Continue an established skid. On a straight arrival a player
        // can choose the lead edge, or coast into an outward stop.
        let side=if skew.abs()>0.26 {skew}else if turn.abs()>0.20 {turn}
            else if r.edge.abs()>0.24 {r.edge}else{lane};
        Self{age:0,pose:[0.;3],bearing,side:side.signum(),path:bearing,entry,skew,still:0}
    }

    pub fn recovery(&self)->f64 {f64::from(self.still)*DT}

    fn step(&mut self,r:&mut Rider,storm:bool) {
        if self.still>=100 {
            // Only the camera and pose keep time after the edges are set.
            self.still=self.still.saturating_add(1);
            self.age=self.age.saturating_add(1);
            return
        }
        self.age+=1;
        let board=r.sport==Sport::Board;
        let speed=r.speed();
        let snow=surface(r.x,r.z,storm);
        let up=v3(-snow.dx,1.,-snow.dz).unit_or(V3::UP);
        let tangent=|yaw|{
            let d=V3::from_heading(yaw,0.);
            v3(d.x,d.x*snow.dx+d.z*snow.dz,d.z).unit_or(d)
        };
        let along=tangent(self.path);
        // Release the old edge before braking. Let a slow skier simply
        // glide to a halt rather than pivoting on stationary ski tips.
        let duration=if board {0.61}else{0.54};
        let pivot=smoothstep(f64::from(self.age)*DT,0.,duration);
        let amount=smoothstep(self.entry,0.8,8.);
        let delta=lerp(self.skew,self.side*1.50,pivot*amount);
        let steel=tangent(self.path+delta);
        let slip= -along.dot(up.cross(steel));
        let driving=speed>0.;
        if driving {
            let bite=slip.abs()*smoothstep(pivot,0.04,0.89);
            // Only the component of grip perpendicular to the direction
            // of travel can bend the track. The rest cuts into the snow.
            let mu=if board {1.36}else{1.48};
            let grip=G0*up.y*mu*bite*(1.-0.22*snow.powder);
            let deflect=grip*steel.dot(along).max(0.);
            self.path+=self.side*DT*(deflect/speed.max(7.)).min(0.52);
            r.yaw=wrap_pi(self.path+delta);
            let drag=0.0036*speed*speed;
            let plough=0.24+0.30*(1.-amount)+0.19*snow.powder+0.27*pivot;
            let decel=drag+grip*slip.abs()+G0*(plough*up.y+along.y);
            let next=(speed-decel.max(0.8)*DT).max(0.);
            let travel=tangent(self.path);
            let ds=0.5*(speed+next)*DT;
            r.x+=ds*travel.x;
            r.z+=ds*travel.z;
            let below=surface(r.x,r.z,storm);
            r.y=below.height;
            let direction=v3(travel.x,travel.x*below.dx+travel.z*below.dz,travel.z).unit_or(travel);
            let velocity=direction*next;
            (r.vx,r.vy,r.vz)=(velocity.x,velocity.y,velocity.z);
            r.skid=slip.abs()*next;
            let effort=smoothstep(next,0.,5.)*bite;
            let lateral=slip.signum()*grip/G0*smoothstep(next,0.,3.);
            r.lateral_g=lateral;
            r.support_delta=0.32*effort;
            r.normal_g=up.y+r.support_delta;
            self.pose[0]=self.side*pivot*amount;
            self.pose[1]=approach(self.pose[1],effort,DT*3.8);
        }else{
            self.still+=1;
            r.normal_g=up.y;
            r.skid=0.;r.lateral_g=0.;r.support_delta=0.;
            self.pose[1]=approach(self.pose[1],0.,DT*4.);
            self.pose[2]=smoothstep(f64::from(self.still),0.,94.);
        }
        r.touchdown=0.;
        let set=self.pose[0]*(0.13+0.62*self.pose[1]);
        r.edge=approach(r.edge,set,DT*3.85);
    }
}

impl Seat {
    pub(super) fn runout(&mut self,storm:bool) {
        let Some(stop)=self.stop.as_mut() else{
            self.balance.kit.rest();
            return
        };
        stop.step(&mut self.rider,storm);
        let r=&self.rider;
        self.balance.step(r,self.compression);
        self.compression*=0.92;
        self.line.settle*=0.92;
        self.impact*=0.89;
        self.stroke.press*=0.91;
        self.stroke.tuck*=0.91;
        self.stroke.plant=None;
        self.stroke.skate=None;
        if stop.still<=1 {
            self.snow_depth=hill::depth(r.x,r.z,storm);
            self.wake.stop(r,self.snow_depth,storm,stop.pose[1]);
        }
    }
}

// The close finish camera can see both ends of the running base.
// Fit a plane across the full steel, not just below the boot, then
// lift it by the smallest amount that clears any break in the grade.
pub(super) fn footing(r:&Rider)->(f64,[f64;2]) {
    let along=V3::from_heading(r.yaw,0.);
    let across=V3::UP.cross(along);
    let length=if r.sport==Sport::Board {0.58}else{0.76};
    let width=if r.sport==Sport::Board {0.15}else{0.25};
    let sheet=|u:f64,v:f64| {
        let d=along*(length*u)+across*(width*v);
        hill::sheet(r.x+d.x,r.z+d.z)
    };
    let mut y=sheet(0.,0.);
    let (a,b)=(sheet(-1.,0.),sheet(1.,0.));
    let (c,d)=(sheet(0.,-1.),sheet(0.,1.));
    let slope=along*((b-a)/(2.*length))+across*((d-c)/(2.*width));
    y=y.max((a+b)*0.5).max((c+d)*0.5);
    for u in [-1.,1.] {
        for v in [-1.,1.] {
            y=y.max(sheet(u,v)-0.5*((b-a)*u+(d-c)*v));
        }
    }
    (y,[slope.x,slope.z])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crossing(gear:usize,run:usize,offset:f64,speed:f64)->Rider {
        let z=ENDS[run];
        let x=line(run,z)+offset;
        let s=surface(x,z,false);
        let mut r=Rider::new(SPORTS[gear],x,s.height,z);
        r.vz=speed/(1.+s.dz*s.dz).sqrt();
        r.vy=r.vz*s.dz;
        r
    }

    #[test]
    fn steel_stays_on_the_hill_and_reaches_static_hold_on_every_run() {
        for (run,_) in RUNS.iter().enumerate() {
            for gear in 0..2 {
                for lane in [-1.6,1.6] {
                    for storm in [false,true] {
                        for v in [0.,0.35,3.,11.,24.,33.] {
                            let mut r=crossing(gear,run,lane,v);
                            let mut stop=Stop::new(&r,0.,lane);
                            let initial=r;
                            let mut stopped=None;
                            let mut peak=0_f64;
                            for n in 0..640 {
                                let before=r;
                                stop.step(&mut r,storm);
                                let ds=v3(r.x-before.x,r.y-before.y,r.z-before.z).length();
                                assert!(ds<=before.speed()*DT*1.06+1e-6);
                                assert!(r.speed()<=before.speed()+1e-8);
                                assert!((r.y-height(r.x,r.z)).abs()<0.00001);
                                assert!(r.grounded && !r.fallen);
                                assert!(wrap_pi(r.yaw-before.yaw).abs()<0.040);
                                if r.speed()==0. && stopped.is_none() {stopped=Some(n);}
                                peak=peak.max(r.skid);
                            }
                            let end=stopped.unwrap();
                            if v>=11. {
                                assert!(end>65 && end<500,"{run} {gear} {lane} {storm} {v} {end}");
                                assert!(peak>v*0.38 && r.yaw*lane.signum()>1.35);
                                assert!(r.z>initial.z+1. && r.z<initial.z+65.);
                            }
                            if v<0.5 {assert!(r.yaw.abs()<1e-8);}
                            assert_eq!((r.skid,stop.pose[1],stop.pose[2]),(0.,0.,1.));
                            let at_rest=r;
                            let at=stop.recovery();
                            stop.step(&mut r,storm);
                            assert!((stop.recovery()-at-DT).abs()<1e-9);
                            assert_eq!(r,at_rest);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_rival_may_catch_up_but_never_accelerates_the_players_stop() {
        let mut s=Seat::new(1,-1.6);
        s.run=PARK;s.ready();s.job.rival=1;s.begin();
        s.rider=crossing(1,PARK,s.offset,18.);
        s.switch=true;
        s.input.turn=1.;
        s.tick(false);
        assert!(s.awaiting_result());
        let time=s.race_time();
        let mut z=s.rider.z;
        for n in 1..=120 {
            s.tick(false);
            assert_eq!(s.stop.as_ref().unwrap().age,n);
            assert_eq!(s.race_time(),time);
            assert!(s.rider.z>=z && s.rider.z-z<=18.1*DT);
            assert!(s.switch && s.phase==Phase::Finish);
            z=s.rider.z;
        }
        assert!(s.rider.yaw>1.25 && s.rider.skid>0.);
        let rival=s.job.opponent.as_ref().unwrap();
        assert!(rival.ticks>1200);
        for _ in 0..1000 {s.tick(false);}
        let paid=s.job.wallet;
        assert!(!s.awaiting_result() && !s.job.receipt.is_empty());
        assert_eq!(s.rider.speed(),0.);
        for _ in 0..500 {s.tick(false);}
        assert_eq!(paid,s.job.wallet);
        assert_eq!(time,s.race_time());
    }

    #[test]
    fn take_the_chair_or_restart_during_the_skid() {
        for button in [button::A,button::X] {
            let mut s=Seat::new(0,1.6);
            s.run=0;s.ready();s.begin();
            s.rider=crossing(0,0,s.offset,19.);
            for _ in 0..73 {s.tick(false);}
            assert_eq!(s.phase,Phase::Finish);
            assert!(s.rider.skid>1.);
            let wallet=s.job.wallet;
            s.read(DeviceInput{pressed:button,..Default::default()});
            s.tick(false);
            assert_eq!(s.phase,if button==button::A {Phase::Lift}else{Phase::Ready});
            assert!(s.stop.is_none());
            assert_eq!(s.job.wallet,wallet);
        }
    }

    #[test]
    fn two_box_lanes_stop_independently_and_keep_their_crossing_scores() {
        let mut party=Resort::new(&crate::land::Plain,3);
        party.seats[1].read(DeviceInput{pressed:button::LEFT,..Default::default()});
        for s in &mut party.seats {
            s.read(DeviceInput{pressed:button::DOWN,..Default::default()});
            s.read(DeviceInput{pressed:button::A,..Default::default()});
            assert!(s.boxes.active);
        }
        let mut paid=[None,None];
        let mut peaks=[0_f32;2];
        let mut both=false;
        for _ in 0..5500 {
            party.tick(2);
            let mut h=guns_audio::Heard::default();
            party.sound(2,&mut h);
            for (i,s) in party.seats.iter().enumerate() {
                if s.phase!=Phase::Finish {continue}
                let stop=s.stop.as_ref().unwrap();
                let receipt=(s.ticks,s.points,s.job.wallet,s.job.receipt.clone(),s.boxes.best,s.falls);
                assert_eq!(paid[i].get_or_insert_with(||receipt.clone()),&receipt);
                assert_eq!(s.job.wallet.cash,105+(s.points/35).min(45));
                if stop.age==0 {assert!(s.rider.speed()>12.);}
                assert!(stop.side*s.offset>0.);
                let skid=if i==0 {h.board_skid}else{h.ski_skid};
                if skid>0.20 {assert!(party.feedback(i)[1]>0.);}
                peaks[i]=peaks[i].max(skid);
                if !stop.age.is_multiple_of(5) {continue}
                for aspect in [0.46,0.89,1.35,1.78,2.2] {
                    let cam=s.camera(aspect);
                    let p=v3(s.rider.x,s.rider.y,s.rider.z);
                    for point in [p,p+V3::UP*1.75] {
                        let (x,y)=cam.project(aspect,point).unwrap();
                        assert!(x.abs()<0.91 && y.abs()<0.86,"{aspect} {x} {y}");
                        if aspect>=1.15 {assert!(x< -0.12);}else{assert!(y>0.083);}
                    }
                }
            }
            if paid.iter().all(Option::is_some) {
                both|=h.ski_skid>0.15 && h.board_skid>0.15;
                if party.seats.iter().all(|s|s.stop.as_ref().unwrap().still>=100) {
                    assert_eq!((h.board_skid,h.ski_skid,h.snow_board,h.snow_skis),(0.,0.,0.,0.));
                    assert_eq!(party.feedback(0),[0.,0.]);
                    assert_eq!(party.feedback(1),[0.,0.]);
                    break
                }
            }
        }
        assert!(both && peaks.iter().all(|&p|p>0.52));
        for s in &mut party.seats {
            assert!(s.rider.speed()==0.);
            let wallet=s.job.wallet;
            let action=DeviceInput{pressed:button::A,..Default::default()};
            s.read(action);
            assert!(s.stop.is_none() && s.phase==Phase::Lift);
            s.read(action);
            assert!(s.stop.is_none() && s.phase==Phase::Ready);
            assert_eq!(s.job.wallet,wallet);
        }
    }
}
