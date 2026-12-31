//! Flight instruments and brake travel, sampled on the same clock as the canopy.
use super::*;
mod hang;
pub(super) use hang::Hang;

// A copy of the airborne rider flies with released controls. No guidance
// force is fed back to either the pilot or a racing opponent.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Contact {
    pub point:V3,
    pub ticks:u32,
    pub hard:bool,
}

impl Contact {
    pub fn in_ring(self)->bool {
        let p=self.point;
        (p.x+205.)*(p.x+205.)+(p.z-2475.)*(p.z-2475.)<=100.
    }

    fn label(self,run:usize)->String {
        let seconds=(self.ticks as f64*DT).max(0.1);
        let p=self.point;
        if self.hard {return format!("HARD LANDING   /   {seconds:.1} S")}
        if run!=PARK || p.z<ENDS[PARK] {return format!("TO SNOW  {seconds:.1} S")}
        let (dx,dz)=(p.x+205.,p.z-2475.);
        let aim=if self.in_ring() {"IN RING".into()}
            else if dx.abs()>dz.abs() {format!("{:.0} M {}",dx.abs(),if dx>0. {"RIGHT"}else{"LEFT"})}
            else {format!("{:.0} M {}",dz.abs(),if dz>0. {"LONG"}else{"SHORT"})};
        format!("GLIDE  {seconds:.1} S   /   {aim}")
    }
}

#[derive(Default)]
pub(super) struct Flight {
    pub sail:breeze::Sail,
    pub harness:hang::Harness,
    // Load carried by the harness and by the support ski respectively.
    ski_grade:Option<[f64;2]>,
    pub suspension:f64,
    pub wire:f64,
    pub tow_view:f64,
    pub rail:V3,
    brake:u32,
    pub predicted:Option<Contact>,
    horizon:Option<(Rider,breeze::Sail)>,
    refresh:u32,
    steering:bool,
    next_air:Option<breeze::Air>,
    pub wind:[f64;3],
    pub pull:f64,
    pub toggle:f64,
    contact:u32,
    pub touchdown:Option<f64>,
    pub airborne:u32,
    pub peak:f64,
    pub clearance:f64,
    pub closing:f64,
}

// Effective brake travel is shared by the trailing edge, hands and sound.
pub(super) fn brakes(pull:f64,toggle:f64)->[f64;2] {
    [-1.,1.].map(|side|(pull+0.78*(side*toggle).max(0.)*(1.-pull)).clamp(0.,1.))
}

impl Flight {
    pub fn recover(&mut self) {
        self.ski_grade=None;
        self.suspension=0.;
        self.wire=0.;
        self.tow_view=0.;
        self.rail=V3::ZERO;
        self.contact=0;
        self.touchdown=None;
        self.predicted=None;
        self.horizon=None;
        self.refresh=0;
        self.brake=0;
        self.pull=0.;
        self.toggle=0.;
        self.sail=Default::default();
        self.harness=Default::default();
    }
    pub fn transfer(&mut self,r:&Rider,event:&skyline::Event) {
        use guns_core::math::{approach,smoothstep};
        // The snow normal can change abruptly just past a kicker lip.
        // Limit how quickly the skis pitch across that break in grade.
        if !event.riding {
            let face=surface(r.x,r.z,false);
            let target=[face.dx,face.dz];
            let grade=self.ski_grade.get_or_insert(target);
            for (axis,to) in grade.iter_mut().zip(target) {
                *axis=approach(*axis,to,DT*3.);
            }
        }
        // Reach for the snow earlier when descending quickly. Low passes
        // keep the skis close to the local grade without a contact toggle.
        let reach=0.48+0.32*self.closing.clamp(0.,8.);
        let mut target=smoothstep(self.clearance,0.,reach);
        if event.active {
            target*=1.-smoothstep(event.tow.reach,0.52,0.94);
            if event.riding || event.tow.reach>0. {
                self.rail=event.tow.direction(r.z.clamp(skyline::ON,skyline::OFF));
            }
        }
        self.suspension=approach(self.suspension,target,DT*4.8);
        if r.grounded && !event.riding {self.suspension=0.;}
        self.wire=approach(self.wire,smoothstep(event.tow.reach,0.63,0.99),DT*3.8);
        // The skis can leave instantly. Let the trailing camera take
        // two thirds of a second to drift back behind the rider.
        self.tow_view=approach(self.tow_view,event.tow.reach,DT*1.5);
        let suspended=if event.riding {0.}else{self.suspension*(1.-self.wire)};
        self.harness.step(r,self.sail.load,self.toggle,self.pull,suspended);
    }
    pub fn posture(&self,_r:&Rider,grade:&mut [f64;2])->(f64,f64) {
        if let Some(face)=self.ski_grade {*grade=face;}
        let wire=guns_core::math::smoothstep(self.wire,0.,1.);
        if wire>0. {
            grade[0]*=1.-wire;
            grade[1]+=(self.rail.y-grade[1])*wire;
        }
        (self.suspension,wire)
    }
    pub fn controls(&mut self,r:&Rider,input:&mut Input,end:f64) {
        if r.grounded && r.z>=end {
            // Keep the skis down on rollout even if the player holds the action button.
            input.jump=r.canopy_requested();
        }
        if r.grounded || r.wing<0.25 || input.lean>=-0.45 {
            self.brake=0;
        }else{
            // Full digital brake first pulls to the last attached angle.
            // Continuing the pull takes another half second to reach full travel.
            self.brake+=1;
            let limit=0.45+0.55*(self.brake.saturating_sub(90) as f64/60.).min(1.);
            input.lean=input.lean.max(-limit);
        }
        // Animate the limited brake command, including the slower deep pull.
        let target=if r.grounded {0.}else{(-input.lean).clamp(0.,1.)};
        self.pull=guns_core::math::approach(self.pull,target,DT*5.);
        // A toggle moves before the suspended mass banks. Releasing it
        // must also lift that hand while the glider is still turning.
        let turn=if r.grounded || r.wing<0.02 {0.}else{input.turn.clamp(-1.,1.)};
        self.toggle=guns_core::math::approach(self.toggle,turn,DT*8.);
    }
    pub fn record(&mut self,r:&Rider) {
        if r.grounded {
            if self.contact==0 && self.airborne>0 && r.z>=ENDS[PARK] && r.wing>0.5 && !r.fallen {
                self.touchdown=Some(((r.x+205.)*(r.x+205.)+(r.z-2475.)*(r.z-2475.)).sqrt());
            }
            self.contact+=1;
            self.clearance=0.;
            self.closing=0.;
        }else{
            self.contact=0;
            self.touchdown=None;
            self.clearance=(r.y-height(r.x,r.z)).max(0.);
            // Relative speed to the snow ahead. Descending over a steeper
            // slope can actually increase the pilot's available clearance.
            let ahead=height(r.x+r.vx*0.5,r.z+r.vz*0.5);
            self.closing=(ahead-r.y+self.clearance)*2.-r.vy;
            if r.wing>0.5 {
                self.airborne+=1;
                self.peak=self.peak.max(self.clearance);
            }
        }
    }
    pub fn predict(&mut self,r:&Rider,command:Input,air:breeze::Air,motor:&Motor,gate:usize) {
        let storm=air.storm;
        if air.skyline && r.z<skyline::ON || r.grounded || r.fallen || !r.canopy_requested() || r.wing<0.5 || self.airborne<120
            || self.clearance>32. || self.closing<0.05 && self.clearance>8. {
            self.predicted=None;
            self.horizon=None;
            self.refresh=0;
            return
        }
        let steering=command.lean!=0. || command.turn!=0.;
        // A neutral forecast is exact until an input or wind change. While
        // turning, sample ten times a second and always refresh on release.
        let mut copy=*r;
        let mut sail=self.sail;
        let mut first=1;
        if self.next_air.replace(air.later(1))==Some(air) && self.steering==steering {
            if let Some(hit)=&mut self.predicted {
                hit.ticks=hit.ticks.saturating_sub(1);
                if hit.ticks==0 {self.refresh=0;}
                else if !steering {return}
            }
            if !steering && let Some(ahead)=self.horizon.take() {
                // Slide an empty five-second window forward by one tick.
                (copy,sail)=ahead;
                first=600;
            }else if self.refresh>0 {self.refresh-=1;return}
        }
        self.steering=steering;
        self.refresh=if steering {11}else{0};
        self.predicted=None;
        self.horizon=None;
        for ticks in first..=600 {
            let before=copy;
            let section=air.later(ticks).section(&copy,&sail);
            let wind=section.mean;
            copy.step(Input::default(),|x,z|{
                let mut s=surface(x,z,storm);
                s.wind=wind;
                s
            });
            // A gate crossing can be inside the forecast window. Carry
            // its impulse forward into the cached horizon only once.
            if air.skyline && !copy.grounded && let Some([z,..])=skyline::GATES.get(gate)
                && before.z<*z && copy.z>=*z && let Some(b)=skyline::strike(gate,&before,&copy,0,&sail) {
                b.deflect(&mut copy);
                if b.cloth {sail.brush(b.side,b.force);}
            }
            if copy.grounded {
                // Powder only enters the airborne model at impact. Replay
                // that last step on packed snow after a grooming shift.
                if motor.groomed.iter().rev().any(|(a,_)|(a.z-before.z).abs()<2.6 && (a.x-before.x).abs()<2.6) {
                    copy=before;
                    copy.step(Input::default(),|x,z|{
                        let mut s=surface(x,z,storm);
                        s.wind=wind;
                        Surface{powder:0.,..s}
                    });
                }
                self.predicted=Some(Contact{point:v3(copy.x,copy.y,copy.z),ticks,hard:copy.fallen});
                return
            }
            // The released wing keeps moving. Cache its pressure and
            // pendulum along with the rider at the far end of the window.
            let release=guns_core::math::approach(sail.pull,0.,DT*5.);
            sail.advance(&copy,section,release);
        }
        if !steering {self.horizon=Some((copy,sail));}
    }
    pub fn settled(&self,r:&Rider)->bool {
        self.contact>=42 && !r.canopy_requested() && r.wing<=0.02
    }
    // The Skyline gate normally owns the hint row. Reuse it during a
    // stall so the pilot can read the state even through the helmet lens.
    pub fn stall_cue(&self,r:&Rider)->Option<&'static str> {
        if r.grounded || r.fallen || !r.canopy_requested() || r.wing<0.65 {return None}
        let loose=self.sail.luff;
        if r.wing_stall>=0.48 && loose.depth()>0.10 {
            return Some(if self.brake>0 {"STALL    /    RELEASE BRAKES"}else{"STALL    /    LOW AIRSPEED"})
        }
        // Soft cells also occur on the way into the stall. Wait until
        // the pilot eases off and the fabric starts taking the load.
        if self.brake==0 && (loose.depth()>0.16 && loose.depth()>r.wing_stall || loose.surge>0.35) {
            return Some("WING REFILLING")
        }
        None
    }
    pub fn cue(&self,r:&Rider,run:usize,action:&str,brake:&str)->String {
        let remaining=ENDS[run]-r.z;
        let offset=r.x-line(run,r.z);
        if offset.abs()>145. {
            return format!("RETURN {}    {:.0} M TO TRAIL",if offset>0. {"LEFT"}else{"RIGHT"},offset.abs())
        }
        if r.grounded && remaining<=0. {return "ROLL OUT    /    STOWING WING".into()}
        if !r.canopy_requested() {return format!("{action}  DEPLOY WING")}
        if r.grounded {
            return if self.airborne>60 {format!("SKIS DOWN    /    {action}  FOLD WING")}
                else {format!("CANOPY {:.0} PERCENT    /    BUILD SPEED",r.wing*100.)}
        }
        if self.brake>90 {return "DEEP BRAKE    /    RELEASE TO RECOVER".into()}
        if self.brake>0 {return "FLARING    /    RELEASE BEFORE STALL".into()}
        if let Some(hit)=self.predicted {
            if hit.ticks<=138 {
                return if r.edge.abs()>0.25 {"LEVEL WING".into()}else{format!("{brake}  FLARE NOW")}
            }
            return hit.label(run)
        }
        if self.airborne>=120 && self.closing>0.6 && self.clearance<self.closing*1.15 {
            return if r.edge.abs()>0.25 {"LEVEL WING".into()}else{format!("{brake}  FLARE")}
        }
        if (run==1 || run==4) && remaining<60. && self.clearance>12. {
            let turn=orbit(r,run,0.);
            let cue=if turn>0.12 {"RIGHT"}else if turn< -0.12 {"LEFT"}else{"HOLD"};
            return format!("CIRCLE {cue}    /    {:.0} M TO SNOW",self.clearance)
        }
        if run==PARK && remaining<=0. && r.z<2475. {
            let drift=if offset.abs()<3. {"ON LINE"}else if offset>0. {"LEFT"}else{"RIGHT"};
            return format!("TARGET  {:.0} M    /    {drift}",2475.-r.z)
        }
        let line=if remaining<=0. {"BEYOND LINE".into()}else{format!("{remaining:.0} M TO LINE")};
        format!("{line}    /    {}",self.wind_label(r.yaw))
    }
    pub fn wind_label(&self,yaw:f64)->String {
        use guns_core::math::{sin,cos};
        let [x,_,z]=self.wind;
        let along=x*sin(yaw)+z*cos(yaw);
        let cross=x*cos(yaw)-z*sin(yaw);
        let head=if along>0. {"TAIL"}else{"HEAD"};
        let side=if cross<0. {"L"}else{"R"};
        let drift=if cross.abs()<0.3 {String::new()}else{format!("  {side} {:.1}",cross.abs())};
        format!("{head} {:.1}{drift} M/S",along.abs())
    }
}

impl Flight {
    pub fn qualified(&self)->bool {self.airborne>=240}

    // Fly the ground track in wind, steering toward a point ahead rather
    // than matching the air-relative heading of the canopy.
    pub fn pilot(&self,r:&Rider,run:usize,local:usize,lane:f64)->Input {
        use guns_core::math::{atan2,wrap_pi};
        let look=if r.grounded {16.}else{45.};
        let z=(r.z+look).min(ENDS[run]);
        let target=line(run,z)+lane;
        let yaw=if r.grounded {r.yaw}else{atan2(r.vx,r.vz)};
        let mut turn=wrap_pi(atan2(target-r.x,look)-yaw)*if r.grounded {2.2}else{1.4};
        // Christmas has a short ridge before the trail bends left.
        if run==0 && self.airborne<460 {turn=wrap_pi(atan2(142.-r.x,35.)-yaw)*1.3;}
        // The two high launches arrive well above the runout. Fly a
        // descending orbit around the meadow beyond the timing line.
        if (run==1 || run==4) && !r.grounded && r.z>ENDS[run]-60. {
            turn=orbit(r,run,lane);
        }
        let flare=self.closing>0.6 && self.clearance<self.closing*0.8;
        let lean=if run==0 && self.airborne<460 {0.}
            else if r.grounded && run==0 {[0.,0.12,0.6,1.][local]}
            else if r.grounded {0.65}
            else if flare {-0.36}
            else {[0.,0.,0.25,0.5][local]};
        Input{turn:turn.clamp(-1.,1.),lean,jump:!r.canopy_requested() && r.z<ENDS[run]}
    }
}

// Aim along the tangent, then tighten the turn when outside the orbit.
fn orbit(r:&Rider,run:usize,lane:f64)->f64 {
    use guns_core::math::{atan2,wrap_pi};
    let dx=line(run,ENDS[run])+lane-r.x;
    let dz=ENDS[run]+165.-r.z;
    let radius=(dx*dx+dz*dz).sqrt();
    let angle=atan2(dx,dz)+std::f64::consts::FRAC_PI_2-((radius-88.)/65.).clamp(-1.,1.);
    wrap_pi(angle-atan2(r.vx,r.vz))*1.45
}

#[test]
fn projected_glide_carries_a_rim_hit_in_its_five_second_window() {
    let mut s=Seat::new(2,0.);
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    s.event.next=7;
    let [z,_,y,rad]=skyline::GATES[7];
    let r=&mut s.rider;
    r.z=z-0.9;r.x=skyline::X+rad-0.09;r.y=y-3.;
    r.vz=10.;r.vy= -6.;r.grounded=false;r.wing=1.;
    s.flight.airborne=300;
    s.tick(false);
    let (forecast,_)=s.flight.horizon.unwrap();
    assert!(s.event.brush.is_none());
    for _ in 0..600 {s.tick(false);}
    assert!(s.event.brush.is_some() && !s.rider.grounded);
    let position=|r:Rider|v3(r.x,r.y,r.z);
    assert_eq!(position(s.rider),position(forecast));
}

#[test]
fn the_five_second_instrument_carries_a_refilling_wing_in_moving_air() {
    let mut s=Seat::new(2,0.);
    s.run=PARK;s.ready();s.begin();
    s.rider.y=height(s.rider.x,s.rider.z)+145.;
    s.rider.grounded=false;s.rider.wing=1.;s.rider.vy= -2.8;s.rider.vz=13.;
    s.input.lean= -1.;
    for _ in 0..390 {s.tick(true);}
    assert!(s.flight.sail.luff.depth()>0.75);
    s.input.lean=0.;
    s.rider.y=height(s.rider.x,s.rider.z)+26.;
    s.tick(true);
    let air=s.air_at_tick(true).later(1);
    let here=air.section(&s.rider,&s.flight.sail).mean;
    assert_ne!(here,air.rider(&s.rider));
    let hit=s.flight.predicted;
    let far=s.flight.horizon;
    s.tick(true);
    assert_eq!(s.flight.wind,here);
    if let Some(hit)=hit {
        for _ in 1..hit.ticks {s.tick(true);}
        let r=s.rider;
        assert!(r.grounded);
        assert_eq!(v3(r.x,r.y,r.z),hit.point);
    }else{
        let (predicted,sail)=far.expect("missing recovery prediction");
        for _ in 1..600 {s.tick(true);}
        assert_eq!(s.rider,predicted);
        assert_eq!(s.flight.sail.luff,sail.luff);
    }
}

#[test]
fn refilling_tip_brush_survives_a_rolling_horizon() {
    let mut s=Seat::new(2,0.);
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    s.event.next=7;
    let [z,_,y,rad]=skyline::GATES[7];
    let r=&mut s.rider;
    r.z=z-0.9;r.x=skyline::X+rad-1.35;r.y=y-3.;
    r.vz=10.;r.vy= -6.;r.grounded=false;r.wing=1.;
    s.flight.airborne=300;
    s.flight.sail.luff=breeze::Luff{fold:[0.85,0.95],swing:1.,surge:0.};
    s.tick(false);
    let first=s.flight.horizon.unwrap();
    s.tick(false);
    let shifted=s.flight.horizon.unwrap();
    assert!(s.event.brush.is_none());
    for _ in 1..600 {
        s.tick(false);
        if let Some(b)=s.event.brush.filter(|b|b.tick==s.ticks) {
            assert!(b.cloth && b.side>0. && s.flight.sail.luff.depth()>0.4);
        }
    }
    assert!(s.event.brush.is_some() && !s.rider.grounded);
    for (r,sail) in [first,shifted] {
        assert_eq!(s.rider,r);
        assert_eq!(s.flight.sail.luff,sail.luff);
        assert_eq!(s.flight.sail.load,sail.load);
        s.tick(false);
    }
}

#[test]
fn skyline_warns_before_release_and_refills_only_after() {
    let mut s=Seat::new(2,0.);
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    // Same line and brake timing as the 24 fps chase replay, checking
    // all five physical steps between pictures as well as the pictures.
    let pull=30*120+6*5;
    let release=pull+3*120;
    let mut warned=false;
    let mut refilled=false;
    for tick in 1..=release+300 {
        s.input.lean=if tick<=28*120 {1.}else if tick>pull && tick<=release {-1.}else{0.};
        s.tick(false);
        if tick<=pull {continue}
        assert!(!s.rider.grounded && s.rider.wing>0.9);
        match s.flight.stall_cue(&s.rider) {
            Some("WING REFILLING")=>{
                assert!(tick>release && warned,"refill during brake travel on tick {tick}");
                refilled=true;
            }
            Some("STALL    /    RELEASE BRAKES")=>{
                assert!(tick<=release);
                warned=true;
            }
            _=>{}
        }
    }
    assert!(warned && refilled && s.flight.stall_cue(&s.rider).is_none());
}
