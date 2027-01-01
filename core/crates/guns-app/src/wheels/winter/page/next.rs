use super::*;

#[derive(Default)]
pub(super) struct Next {
    pub name:String,
    pub metres:f64,
    pub left:f64,
    pub height:Option<f64>,
    pub needle:Option<f32>,
    pub boost:Option<f32>,
    pub choice:String,
    pub cue:String,
    pub flight:Option<(String,f32)>,
    pub landed:bool,
    pub points:Option<u32>,
    pub gap:Option<(String,bool)>,
}

fn turn(error:f64,limit:f64)->&'static str {
    if error>limit {"Turn right"}else if error< -limit {"Turn left"}else{""}
}

fn gap(s:&Seat)->Option<(String,bool)> {
    let peer=s.job.opponent.as_ref()?;
    let name=shown(park::LOCALS[s.job.rival]);
    if peer.job.failed {return Some((format!("{name} stopped"),true))}
    let (lead,unit)=if s.freestyle() {
        let n=i64::from(s.points)-i64::from(peer.points);
        (n.signum(),format!("{} pts",n.abs()))
    }else{
        let delta=if s.phase==Phase::Finish && peer.phase==Phase::Finish {
            i64::from(s.race_time())-i64::from(peer.race_time())
        }else if s.gear==2 || s.split(peer).is_none() {
            // Before the first shared split, estimate from the trailing rider's pace.
            let (a,b)=(&s.rider,&peer.rider);
            let speed=if a.z>b.z {b.vz}else{a.vz};
            ((b.z-a.z)/speed.max(1.)/DT).round() as i64
        }else{s.split(peer)?.1};
        (-delta.signum(),format!("{:.2} s",delta.abs() as f64*DT))
    };
    let label=if lead==0 {format!("{name}  Level")}else{
        format!("{name}  {unit} {}",if lead>0 {"ahead"}else{"behind"})
    };
    Some((label,lead>0))
}

impl Next {
    pub fn read(s:&Seat)->Self {
        let r=&s.rider;
        let left=if s.machine() {r.z-RUNS[s.run].2}
            else if s.drone.active {powered::FINISH-r.z}else{ENDS[s.run]-r.z};
        let height=if matches!(s.gear,HELI|PILOT) || !r.grounded {
            Some((r.y-height(r.x,r.z)).max(0.))
        }else{None};
        let mut n=Next{name:"Finish".into(),metres:left,left:left.max(0.),height,gap:gap(s),
            points:(s.freestyle() || s.event.active || s.drone.active || s.points>0).then_some(s.points),
            ..Default::default()};
        if let Phase::Down(_)=s.phase {
            n.cue=if s.drone.active {"Try again"}else{match s.line.miss {
                park::Miss::Spin=>"Release in the window",park::Miss::Flip=>"Flip earlier",
                park::Miss::Impact=>"Slow down",park::Miss::None=>"Get up",
            }}.into();
        }else if s.job.offer>0 {
            let tip=[0,20,55,140][s.job.offer];
            let terms=if s.gear==GUIDE {format!("Below {:.0} mph",(s.limit(s.job.offer)*MPH).floor())}
                else{["","Light drift","Strong drift","Heavy drift"][s.job.offer].into()};
            n.name=format!("+{tip} cr   {terms}");
            n.choice=if s.gear==GUIDE {shown(s.client().pitch[s.job.offer-1])}else{"Fly closer".into()};
        }else if s.machine() {n.uphill(s);}
        else if s.gear==GUIDE {
            if let Some(distance)=s.check_distance().filter(|d|*d>0.) {
                n.name="Fork".into();n.metres=distance;
                if s.job.risk>0 && !s.can_bypass(s.job.risk) {n.cue=if r.grounded {"Brake"}else{"Land"}.into();}
            }else{n.choice=shown(&s.request_status());}
        }else if s.gear==2 {n.wing(s);}
        else if s.freestyle() {n.park(s);}
        else{
            let z=gate(s.run,s.next)[1];
            if z<ENDS[s.run] {n.name=format!("Gate {}",s.next+1);n.metres=z-r.z;}
            let angle=s.bearing();
            n.needle=Some(angle.clamp(-1.,1.) as f32);
            n.cue=if r.speed()<4. && s.input.lean<=0.1 {"Push"}
                else if angle.abs()>1.5 {"Turn back"}
                else if angle.abs()>0.52 && r.speed()>13. {"Brake"}else{turn(angle,0.14)}.into();
        }
        if s.gear<2 && s.phase==Phase::Riding {
            n.trick(s);
        }
        n
    }

    fn uphill(&mut self,s:&Seat) {
        let r=&s.rider;
        let m=&s.motor;
        self.name="Summit".into();
        self.cue=match s.gear {
            CAT=>{
                self.metres=(r.z-s.stop_z()).abs();
                if !m.aboard {self.name="Pickup".into();}
                if m.dwell>0 {self.name=if m.aboard {"Unloading"}else{"Boarding"}.into();""}
                else if s.in_bay() {"Brake"}else if r.z<s.stop_z() && !m.reverse {"Reverse"}else{""}
            }
            GROOM if !m.tool=>"Lower blade",
            HELI|PILOT=>{
                self.name="Pad".into();
                let a=&m.landing;
                self.metres=v3(r.x-a.deck.x,0.,r.z-a.deck.z).length();
                if s.gear==HELI {""}
                else if m.flight<motor::FINAL {turn(-m.distance,2.)}
                else if !a.aligned(r.x) {turn(r.x-a.deck.x,0.)}
                else if !a.manual {"Take control"}
                else if a.sink>motor::SINK {"Climb"}
                else if a.slide.abs()>motor::SLIDE {"Ease steering"}
                else if a.sink<0.2 {"Release to land"}else{"Land"}
            }
            _ if m.limiter>0.=>"Turn back",
            _=>"",
        }.into();
    }

    fn wing(&mut self,s:&Seat) {
        let r=&s.rider;
        if s.drone.active {
            let d=&s.drone;
            self.boost=Some((d.charges as f32+d.burst_left())/3.);
            if let Some(g)=powered::course::GATES.get(s.next) {
                self.name=format!("Ring {}",s.next+1);self.metres=g[2]-r.z;
                self.cue=turn(g[0]-r.x-r.vx*(self.metres/r.vz.max(1.)).clamp(0.,2.),g[3]*0.6).into();
            }else if !d.landed {
                self.name="Landing".into();self.metres=powered::AIM-r.z;
                self.cue=if (skyline::X-r.x).abs()>5. {turn(skyline::X-r.x,5.)}
                    else if d.bank.abs()>0.30 {"Level wings"}else if s.input.lean< -0.3 {"Land"}else{"Flare"}.into();
            }
            return
        }
        if s.run==PARK {
            self.name="Landing ring".into();self.metres=2475.-r.z;
        }
        if s.event.active {
            let e=&s.event;
            if let Some(part)=e.clip(s.ticks) {self.choice=format!("{part} clip");}
            if e.riding {
                self.name="Cable".into();self.metres=skyline::OFF-r.z;
                self.cue=turn(-e.balance,0.3).replace("Turn","Lean");
                return
            }
            if let Some(&[z,dx,y,_])=skyline::GATES.get(e.next) {
                self.name=format!("{} {}",if y==0. {"Gate"}else{"Ring"},e.next+1);
                self.metres=z-r.z;
                self.cue=turn(skyline::X+dx-r.x,self.metres.max(1.)*0.045).into();
            }
        }
        let cue=s.flight.cue(r,s.run);
        if !cue.is_empty() {self.cue=cue.into();}
    }

    fn park(&mut self,s:&Seat) {
        let r=&s.rider;
        let board=s.gear==1;
        if s.boxes.active {
            if let Some(i)=s.boxes.support {
                self.name=format!("Box {}",i+1);self.metres=boxes::end(i)-r.z;
                self.choice=shown(s.boxes.slide.name());
            }else if let Some(i)=(0..4).find(|&i|boxes::start(i)>r.z) {
                self.name=format!("Box {}",i+1);self.metres=boxes::start(i)-r.z;
                self.cue=turn(boxes::lane(s.offset)-r.x,0.6).into();
            }
        }else if let Some((i,z))=hill::JUMPS.iter().enumerate().find(|(_,z)|**z>r.z) {
            self.name=format!("Jump {}",i+1);self.metres=z-r.z;
            self.choice=shown(s.line.grip.name(board));
            self.cue=s.line.wind.cue(r).into();
        }
    }

    fn trick(&mut self,s:&Seat) {
        let r=&s.rider;
        let board=s.gear==1;
        if !r.grounded && s.air>0 && !s.boxes.slide.lost {
            let (spin,miss)=s.release();
            let error=park::error(s.line.alignment(spin))/std::f64::consts::FRAC_PI_2;
            let name=Trick{spin:park::halves(spin),flips:s.flip,switch:s.switch,grab:s.grab,grip:s.line.grip}.name(board);
            self.flight=Some((shown(&name),error as f32));
            self.choice.clear();
            self.cue=match miss {
                park::Miss::Flip if s.tuck_lands(s.flip_phase)=>"Tuck",
                park::Miss::Spin if error*s.rate>0.=>"Check spin",
                park::Miss::Spin=>"Keep turning",
                _ if s.can_double() && s.release_needs_tuck() && s.tuck_lands(0.)=>"Hold tuck",
                _ if s.input.turn.abs()>0.1=>"Release",
                _ if !s.grab && s.line.remaining>=park::OPEN+s.line.grip.ticks()=>
                    if s.device==Device::Touch {"Tap to grab"}else{"Hold to grab"},
                _ if s.line.remaining<=park::OPEN=>"Land",
                _=>"",
            }.into();
        }else if s.landed>30 && s.trick>0 {
            self.landed=true;
            let name=s.boxes.last.and_then(|i|s.boxes.card[i])
                .filter(|_|s.boxes.active).map_or_else(||s.last.name(board),|c|c.name().into());
            self.cue=format!("{}  +{}",shown(&name),s.trick);
            if self.choice==shown(&name) {self.choice="Change grab".into();}
        }
    }
}
