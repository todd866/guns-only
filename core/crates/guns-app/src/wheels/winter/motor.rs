//! Uphill activities use the same metre grid and 120 Hz clock as the descents.
//! Vehicle performance and the charter flight are invented for the game.
use super::*;
use guns_core::math::{PI,approach,atan2,cos,lag,lerp,sin,smoothstep,wrap_pi};

mod saddle;
pub(super) use saddle::Saddle;

pub(super) const SLED:usize=3;
pub(super) const GROOM:usize=4;
pub(super) const CAT:usize=5;
pub(super) const HELI:usize=6;

pub(super) const FINAL:f64=0.90;
pub(super) const PAD:f64=4.5;
pub(super) const SINK:f64=2.6;
pub(super) const SLIDE:f64=2.2;

#[derive(Default)]
pub(super) struct Approach {
    pub deck:V3,
    pub sink:f64,
    pub slide:f64,
    pub height:f64,
    pub impact:f64,
    pub elapsed:f64,
    // The route brings the pilot to a hover. Only a deliberate input on
    // final hands over the controls. An idle stick cannot earn a fare.
    pub manual:bool,
    // Separate from elapsed and the fare clock. Waiting on the pad
    // must not change either the recorded approach or the payout.
    pub parked:u32,
}

impl Approach {
    pub fn on_pad(&self)->f64 {f64::from(self.parked)*DT}
    fn new(run:usize)->Self {
        let (_,x,z)=RUNS[run];
        Self{deck:Self::platform(x,z),..Default::default()}
    }
    fn platform(x:f64,z:f64)->V3 {
        let mut y=height(x,z);
        for i in 0..24 {
            let a=PI*i as f64/12.;
            y=y.max(height(x+7.5*cos(a),z+7.5*sin(a)));
        }
        v3(x,y+0.18,z)
    }
    pub fn floor(&self,x:f64)->f64 {
        if (x-self.deck.x).abs()<=7.5 {self.deck.y}else{height(x,self.deck.z)}
    }
    pub fn aligned(&self,x:f64)->bool {(self.deck.x-x).abs()<=PAD}
    pub fn stable(&self)->bool {self.sink<=SINK && self.slide.abs()<=SLIDE}
}

#[derive(Default)]
pub(super) struct Motor {
    pub saddle:Saddle,
    pub aboard:bool,
    pub dwell:u32,
    pub speed:f64,
    pub distance:f64,
    pub tool:bool,
    pub steer:f64,
    pub flight:f64,
    pub apron:V3,
    pub departure_yaw:f64,
    pub landing:Approach,
    pub cut:f64,
    pub groomed:VecDeque<(V3,V3)>,
    pub previous:Option<V3>,
    pub reverse:bool,
    pub limiter:f64,
}

pub(super) const BOARD_TICKS:u32=240;
pub(super) const BAY:f64=9.;

impl Seat {
    pub(super) fn stop_z(&self)->f64 {
        if self.motor.aboard {RUNS[self.run].2}else{ENDS[self.run]-110.}
    }
    pub(super) fn in_bay(&self)->bool {
        (self.rider.z-self.stop_z()).abs()<=BAY &&
            (self.rider.x-line(self.run,self.rider.z)).abs()<=6.
    }

    // A rolling pass never boards anyone. Hold the parking brake during
    // the door cycle so a passenger cannot be stranded halfway aboard.
    fn serve_stop(&mut self) {
        if !self.in_bay() || self.motor.speed!=0. {return}
        self.motor.dwell+=1;
        if self.motor.dwell==BOARD_TICKS {
            self.motor.reverse=false;
            if self.motor.aboard {
                self.phase=Phase::Finish;
            } else {
                self.motor.aboard=true;
                self.motor.dwell=0;
            }
        }
    }

    pub(super) fn motor_start(&mut self) {
        let z=ENDS[self.run]-6.;
        let x=line(self.run,z);
        self.safe=[x+self.offset,z];
        self.motor=Motor {
            apron:if self.gear>=HELI {Approach::platform(x,z)}else{V3::ZERO},
            landing:if self.gear>=HELI {Approach::new(self.run)}else{Default::default()},groomed:std::mem::take(&mut self.motor.groomed),..Default::default()};
    }

    pub(super) fn park_machine(&mut self) {
        let r=&mut self.rider;
        let aim=line(self.run,r.z-12.)-line(self.run,r.z);
        r.yaw=atan2(aim,-12.);
        self.motor.departure_yaw=r.yaw;
        self.motor.speed=0.;
        self.motor.previous=None;
        self.motor.steer=0.;
        self.motor.saddle=Default::default();
        if self.gear>=HELI {r.y=self.motor.apron.y;}
    }

    pub(super) fn motor_action(&mut self) {
        match self.gear {
            GROOM=>{self.motor.tool= !self.motor.tool;self.motor.previous=None;}
            HELI=>self.motor.flight=1.,
            CAT|SLED if self.motor.dwell==0=>self.motor.reverse= !self.motor.reverse,
            _=>{}
        }
    }

    pub(super) fn unload(&mut self) {
        if self.gear==SLED {self.first_person=false;}
        self.gear=self.drop_gear;
        self.ready();
    }

    // The charter holds the fore-and-aft station. The pilot flies the
    // crosswind and descent, with a hover assist outside the landing circle.
    fn final_approach(&mut self) {
        let m=&mut self.motor;
        let a=&mut m.landing;
        let r=&mut self.rider;
        a.elapsed+=DT;
        a.manual|=self.input.turn.abs().max(self.input.lean.abs())>0.12;
        let (turn,lift)=if a.manual {(self.input.turn,self.input.lean)}else{(0.,0.)};
        let drift=self.job.risk as f64*0.44;
        a.slide+=(turn*6.5+drift-a.slide)*lag(DT,0.32);
        let dx=(a.deck.x-r.x+a.slide*DT).clamp(-24.,24.);
        let x=a.deck.x-dx;
        let aligned=a.aligned(x);
        let floor=a.floor(x);
        let ahead=a.floor(a.deck.x-(dx+a.slide*0.6).clamp(-24.,24.));
        let rise=floor.max(ahead).max(a.deck.y)-a.deck.y;
        let mut target=1.5-lift*3.6;
        if !aligned || !a.manual {
            // Slow the descent before the lip. A deliberate dive still
            // carries momentum, so check contact before awarding the fare.
            target=target.min((a.height-rise-3.5)*1.1);
        }
        a.sink+=(target-a.sink)*lag(DT,0.4);
        a.height-=a.sink*DT;
        // The ceiling limits climb, never pushes a high approach down.
        if a.height>=18.+rise && a.sink<0. {
            a.height+=a.sink*DT;
            a.sink=0.;
        }
        r.yaw+=wrap_pi(PI-r.yaw)*lag(DT,0.6);
        let y=a.deck.y+a.height;
        r.vx=(x-r.x)/DT;
        r.vy=(y-r.y)/DT;
        r.vz=0.;
        r.x=x;
        r.y=y;
        r.edge+=(a.slide*0.045-r.edge)*lag(DT,0.28);
        m.flight=FINAL+0.099*(1.-a.height/18.).clamp(0.,1.);
        if y<=floor {
            r.y=floor;
            a.height=floor-a.deck.y;
            r.grounded=true;
            r.vx=0.;r.vy=0.;r.vz=0.;
            self.job.failed= !a.manual || !aligned || !a.stable();
            a.impact=if self.job.failed {1.}else{0.24+a.sink.max(0.)*0.09};
            r.edge=if self.job.failed {0.37}else{0.};
            m.flight=1.;
            self.phase=Phase::Finish;
        }
    }

    fn charter(&mut self) {
        if self.gear==PILOT && self.motor.flight>=FINAL {
            return self.final_approach()
        }
        let m=&mut self.motor;
        let r=&mut self.rider;
        let from=ENDS[self.run]-6.;
        let (_,x,z)=RUNS[self.run];
        let duration=16.+(from-z)/32.;
        m.flight=(m.flight+DT/duration).min(1.);
        let t=if self.gear==PILOT {m.flight.min(FINAL)}else{m.flight};
        let f=smoothstep(t,0.09,0.9);
        let ax=line(self.run,from);
        let arch=sin(PI*f);
        let mut nx=lerp(ax,x,f)+self.offset+arch*65.;
        let nz=lerp(from,z,f);
        let takeoff=smoothstep(t,0.,0.18);
        let approach=1.-smoothstep(t,0.78,1.);
        let mut clearance=32.+arch*75.;
        if self.gear==PILOT {
            let risk=self.job.risk as f64;
            m.steer+=(self.input.turn*26.-m.steer)*lag(DT,0.38);
            m.distance=(m.distance+(m.steer+risk*2.5)*DT).clamp(-120.,120.);
            m.speed+=(self.input.lean*19.-m.speed)*lag(DT,0.45);
            m.cut=(m.cut+(m.speed-risk*2.8)*DT).clamp(-140.,32.);
            // Screen right is negative X looking uphill. Retain part of
            // the accumulated offset instead of snapping onto the pad.
            nx-=m.distance*takeoff*(1.-0.84*smoothstep(t,0.72,FINAL));
            clearance+=m.cut-m.distance.abs()*0.45-risk*5.;
            if clearance<=0. {
                self.job.failed=true;
                self.phase=Phase::Finish;
                m.landing.impact=1.;
                clearance=0.;
            }
        }
        let roof=height(nx,nz);
        let settle=smoothstep(t,0.78,FINAL);
        // Start with the skids on the same level deck the player sees.
        // Give the rising terrain control as the aircraft lifts clear.
        let floor=lerp(m.apron.y.max(roof),roof+0.25,takeoff);
        let mut ny=floor+clearance.max(0.)*takeoff*approach;
        if !self.job.failed {
            let a=&mut m.landing;
            if self.gear==PILOT {
                a.height=8.+0.04*m.cut;
                ny=lerp(ny,a.deck.y.max(roof)+a.height,settle).max(floor);
                if t>=FINAL {
                    a.height=ny-a.deck.y;
                    a.slide=(m.steer+self.job.risk as f64*2.5)*0.16;
                }
            }else{
                ny=lerp(ny,a.deck.y+8.*approach,settle);
            }
        }
        let heading=atan2(x-ax+cos(PI*f)*65.*PI,z-from);
        let yaw=heading+wrap_pi(PI-heading)*settle;
        r.yaw+=wrap_pi(yaw-r.yaw)*lag(DT,0.6);
        r.vx=(nx-r.x)/DT;
        r.vz=(nz-r.z)/DT;
        r.vy=(ny-r.y)/DT;
        if self.gear==PILOT && t>=FINAL && !self.job.failed {
            m.landing.sink= -r.vy;
        }
        r.x=nx; r.z=nz; r.y=ny;
        r.grounded=t>=1. || self.job.failed;
        r.edge=arch*0.13+m.steer*0.012;
        // A passenger can skip the flight. Complete the same approach
        // bearing as the long route before opening either cabin door.
        if t>=1. && !self.job.failed {r.yaw=PI;r.edge=0.;}
        if t>=1. || self.job.failed {
            r.vx=0.;r.vy=0.;r.vz=0.;
            self.phase=Phase::Finish;
        }
    }

    pub(super) fn drive_machine(&mut self,storm:bool) {
        self.ticks+=1;
        if self.gear==CAT && self.motor.dwell!=0 {
            self.serve_stop();
            return
        }
        if self.gear>=HELI {
            self.charter();
        } else {
            let m=&mut self.motor;
            let r=&mut self.rider;
            let snow=surface(r.x,r.z,storm);
            let sled=self.gear==SLED;
            let old=v3(r.vx,r.vy,r.vz);
            let cutting=m.tool && self.gear==GROOM;
            let (top,power,turn)=match self.gear {
                SLED=>(29.,8.6,1.65),GROOM if cutting=>(5.,2.8,0.62),GROOM=>(7.2,3.9,0.78),_=>(9.,3.4,0.67)
            };
            let grip=1.-snow.powder*if sled {0.33}else{0.15};
            let grade=sin(r.yaw)*snow.dx+cos(r.yaw)*snow.dz;
            let gas=self.input.lean.max(0.);
            let brake=(-self.input.lean).max(0.);
            let sign=if m.reverse {-1.}else{1.};
            let target=sign*top*gas*grip/(1.+(grade*sign).max(0.)*0.7);
            let decel=if gas<0.03 || target*m.speed<0. {if sled {3.5}else{5.}}else{power*grip};
            m.speed=approach(m.speed,target,(decel+brake*9.)*DT);
            m.steer+=lag(DT,0.14)*(self.input.turn-m.steer);
            let authority=if sled {(m.speed/4.).clamp(-1.,1.)/(1.+m.speed.abs()*0.037)}
                else if m.speed<0. || m.speed==0. && m.reverse {-1.}else{1.};
            let backing=self.gear==CAT && authority<0.;
            let aim=if backing {atan2(r.x-line(self.run,r.z+10.),-10.)}
                else {atan2(line(self.run,r.z-10.)+m.saddle.lane-r.x,-10.)};
            let assist=if backing {-1.}else if m.reverse {0.}else{1.}
                *wrap_pi(aim-r.yaw).clamp(-0.8,0.8)*(1.-m.steer.abs())*2.;
            let yaw_rate=(m.steer*turn+assist)*authority;
            r.yaw=wrap_pi(r.yaw+yaw_rate*DT);
            r.edge=if sled {yaw_rate*m.speed*0.023}else{0.};
            let speed=m.speed/(1.+grade*grade).sqrt();
            let dx=sin(r.yaw)*speed*DT;
            let dz=cos(r.yaw)*speed*DT;
            let nz=r.z+dz;
            let nx=r.x+dx;
            let limit=if sled {125.}else{58.};
            // Stop at the operating boundary. Steering and reverse remain live.
            let lateral=(nx-line(self.run,nz)).abs();
            let boundary=lateral>limit || nz>ENDS[self.run]+26. || nz<RUNS[self.run].2-22.;
            if boundary {
                m.speed=0.; m.limiter=1.;
                r.vx=0.;r.vz=0.;r.vy=0.;
                if sled {r.yaw=wrap_pi(r.yaw+self.input.turn*DT);}
            } else {
                m.limiter=(m.limiter-DT).max(0.);
                let y=height(nx,nz);
                r.vx=dx/DT;r.vz=dz/DT;r.vy=(y-r.y)/DT;
                r.x=nx;r.z=nz;r.y=y;
                m.distance+=m.speed*DT;
                let p=v3(nx,y,nz);
                if !sled && self.tracks.back().is_none_or(|b|(p-*b).length_sq()>0.42) {
                    if self.tracks.len()>=220 {self.tracks.pop_front();}
                    self.tracks.push_back(p);
                }
                if cutting {
                    let tail=p-V3::from_heading(r.yaw,0.)*2.85;
                    if let Some(a)=m.previous {
                        let len=(tail-a).length();
                        if len>0.82 {
                            m.previous=Some(tail);
                            m.cut+=(a.z-tail.z).clamp(0.,len).min((ENDS[self.run]-tail.z-m.cut).max(0.));
                            if m.groomed.len()>=3600 {m.groomed.pop_front();}
                            m.groomed.push_back((a,tail));
                        }
                    } else {m.previous=Some(tail);}
                }
                if self.gear!=CAT && nz<=RUNS[self.run].2+5. && lateral<14. {
                    m.speed=0.;
                    r.vx=0.;r.vz=0.;r.vy=0.;
                    self.phase=Phase::Finish;
                }
            }
            if sled {
                m.saddle.step(r,old,m.speed,m.steer,self.input.lean,snow);
                self.wake.track(r,m.speed,self.input.lean,snow);
            }else if self.gear==CAT && !boundary {self.serve_stop();}
        }
        self.camera_yaw+=wrap_pi(self.rider.yaw-self.camera_yaw)*lag(DT,0.18);
        if self.ticks.is_multiple_of(4) {self.camera_pitch+=lag(4.*DT,0.26)*(self.pitch_target()-self.camera_pitch);}
    }
}
