//! A landing forecast and a scorecard. Only the actual crossing and touchdown
//! count for scoring. The forecast never steers or changes the rider.
mod ride_out;
pub(super) use ride_out::RideOut;
mod windup;
pub(super) use windup::{Windup,Twist};
use super::*;
use guns_core::math::{PI,TAU,approach};

const TORQUE:f64=16.;
pub(super) const WINDOW:f64=0.68;
const FLIP_WINDOW:f64=0.48;

pub(super) fn rotate(spin:&mut f64, rate:&mut f64, turn:f64) {
    // Open up and check the spin harder when steering against it.
    let torque=if turn * *rate < 0. {TORQUE*(1.+0.8*turn.abs())}else{TORQUE};
    *rate=approach(*rate,turn*6.4,DT*torque);
    *spin+=*rate*DT;
}

pub(super) const FULL:f64=132.;
pub(super) const OPEN:u32=14;

pub(super) fn rotation(phase:f64)->f64 {
    let t=(phase/FULL).min(1.);
    TAU*t*t*(3.-2.*t)
}

// Phase is measured in extended-body ticks. Pulling the boots toward
// the hips reduces the pitch inertia, without adding any yaw torque.
// Ramp through the same reach as the IK. Open before the skis touch.
fn progress(phase:&mut f64,reach:&mut f64,grip:bool,left:u32,air:u32,flipping:bool,switch:bool)->bool {
    use guns_core::math::smoothstep;
    let pulling=grip && left>OPEN;
    // From switch, allow the full double-grab interval to bring the
    // uphill shoulder round. Both stances can open in the final 14 ticks.
    let ticks=if switch && pulling {Grip::Standard.ticks()}else{OPEN};
    *reach=approach(*reach,if pulling {1.}else{0.},1./f64::from(ticks));
    if flipping {
        let tuck=smoothstep(*reach,0.,1.)*smoothstep(f64::from(air+1),0.,18.)
            *smoothstep(f64::from(left.saturating_sub(1)),0.,24.);
        *phase=(*phase+1./(1.-0.40*tuck)).min(FULL);
    }
    pulling
}

impl Line {
    pub fn reach_for(&mut self,phase:&mut f64,grab:bool,air:u32,flipping:bool)->bool {
        let pulling=progress(phase,&mut self.reach,grab,self.remaining,air,flipping,self.switch_entry);
        // An unfinished grab loses its points immediately, but the feet
        // still have to swing smoothly out from under the glove.
        self.shifty=if pulling {(self.shifty+1./36.).min(1.)}else{(self.shifty-1./24.).max(0.)};
        pulling
    }
    // Use exactly the same ramp for a release now and a sustained tuck.
    pub fn projected(&self,mut phase:f64,air:u32,grab:bool)->f64 {
        let mut reach=self.reach;
        for (air,left) in (air..).zip((1..=self.remaining).rev()) {
            if phase>=FULL {break}
            progress(&mut phase,&mut reach,grab,left,air,true,self.switch_entry);
        }
        phase
    }
}

#[derive(Clone,Copy,Default,PartialEq,Debug)]
pub(super) enum Miss {
    #[default]
    None,
    Spin,
    Flip,
    Impact,
}
pub(super) fn judge(spin:f64,flip:i32,phase:f64,hard:bool)->Miss {
    if hard {Miss::Impact}
    else if flip!=0 && TAU-rotation(phase)>FLIP_WINDOW {Miss::Flip}
    else if error(spin).abs()>WINDOW {Miss::Spin}
    else {Miss::None}
}
// Judge a spinning landing against travel on the snow, including lateral drift.
// A straight jump preserves the ski model's normal skid and edge behaviour.
pub(super) fn drift(r:&Rider,spin:f64)->f64 {
    if spin.abs()<0.15 || r.vx*r.vx+r.vz*r.vz<1. {return 0.}
    guns_core::math::wrap_pi(r.yaw-guns_core::math::atan2(r.vx,r.vz))
}
pub(super) fn halves(spin:f64)->i32 {(spin/PI).round() as i32}
pub(super) fn error(spin:f64)->f64 {spin-f64::from(halves(spin))*PI}

fn coast(mut spin:f64,mut rate:f64,left:u32)->f64 {
    for _ in 0..left {
        if rate==0. {break}
        rotate(&mut spin,&mut rate,0.);
    }
    spin
}

#[derive(Clone,Copy,Default)]
pub(super) struct Entry {
    pub trick:Trick,
    pub points:u32,
    pub bonus:u32,
    pub miss:Miss,
}

#[derive(Default)]
pub(super) struct Line {
    pub wind:Windup,
    pub ride_out:RideOut,
    pub card:[Option<Entry>;hill::JUMPS.len()],
    pub lip:Option<usize>,
    pub spill:Option<usize>,
    pub catch:athlete::Catch,
    pub miss:Miss,
    pub remaining:u32,
    launch_grade:[f64;2],
    contact_grade:Option<[f64;2]>,
    pub reach:f64,
    pub shifty:f64,
    pub switch_entry:bool,
    pub grip:Grip,
    pub settle:f64,
    pub heavy:bool,
    drift:f64,
    lean:f64,
    storm:bool,
}
// The smooth physics normal samples ten centimetres each way. Over
// the last handspan the far sample sees the drop. Keep the equipment
// on the takeoff face, then carry that same tangent into the air.
fn lip_grade(r:&Rider,dz:f64)->f64 {
    if (r.x+205.).abs()>=hill::BYPASS {return dz}
    let Some(lip)=hill::JUMPS.into_iter().find(|&lip|(0.0..0.1).contains(&(lip-r.z))) else {return dz};
    let face=(hill::height(r.x,lip)-hill::height(r.x,lip-0.2))*5.;
    // A rider creeping over the crest can tip onto the drop. Blend
    // continuously into the takeoff tangent as speed builds.
    guns_core::math::lerp(dz,face,guns_core::math::smoothstep(r.vz,0.,2.))
}

impl Line {
    // Drift can spoil the landing, but cannot earn an extra half turn.
    pub fn alignment(&self,spin:f64)->f64 {
        if spin.abs()<0.15 {spin}else{spin+self.drift}
    }
    pub fn flight(&mut self,r:&Rider,lean:f64,storm:bool,air:u32,previous:&Rider,on_boxes:bool) {
        if air==1 {
            let face=if on_boxes {boxes::floor(previous.x,previous.z,storm,previous.y)}
                else{surface(previous.x,previous.z,storm)};
            self.launch_grade=[face.dx,if on_boxes {face.dz}else{lip_grade(previous,face.dz)}];
        }
        // Reuse the flight model, including drag, wind and landing normals.
        // A neutral spin has no effect on the path. Recompute on a material
        // change of tuck, rather than every frame of a noisy analogue trigger.
        if air!=1 && (lean-self.lean).abs()<0.15 && storm==self.storm && self.remaining>1 {
            self.remaining-=1;
            return
        }
        self.storm=storm;
        self.lean=lean;
        let mut ghost=*r;
        self.heavy=false;
        self.drift=0.;
        for n in 1..=360 {
            let above=ghost.y;
            let ground=|x,z|if on_boxes {boxes::floor(x,z,storm,above)}else{surface(x,z,storm)};
            ghost.step(Input {lean,..Default::default()},ground);
            if ghost.grounded {
                let contact=ground(ghost.x,ghost.z);
                self.contact_grade=Some([contact.dx,contact.dz]);
                self.remaining=n;
                self.heavy=ghost.fallen;
                self.drift=drift(&ghost,PI);
                return
            }
        }
        self.contact_grade=None;
        self.remaining=360;
    }
    // Pose only. A short hop never has time to pull both feet fully up.
    // Retain the launch normal over the drop and match the forecast plane
    // before contact, including when a spin brings the tails around first.
    pub fn posture(&self,r:&Rider,air:u32,park:bool,grade:&mut [f64;2])->(f64,f64) {
        use guns_core::math::{lerp,smoothstep};
        if r.grounded {
            if !park || r.fallen {return (0.,0.)}
            grade[1]=lip_grade(r,grade[1]);
            if r.vz<2. {return (0.,0.)}
            let z=hill::JUMPS.iter().copied().find(|&z|z>=r.z);
            let Some(z)=z else{return (0.,0.)};
            let t=(z-r.z)/r.vz;
            let side=(r.x+r.vx*t+205.).abs();
            let load=(1.-smoothstep(side,hill::FACE,hill::BYPASS))
                *smoothstep(r.vz,2.,9.)*smoothstep(t,0.04,0.23)*(1.-smoothstep(t,0.23,0.56));
            return (0.,load)
        }
        let mut rise=smoothstep(f64::from(air),0.,18.);
        // A low hop across a banked shoulder can leave the downhill
        // rail beside the crest. Level the equipment only as the base
        // has room to roll, then match the bevel again on touchdown.
        if park && self.launch_grade[0].abs()>0.06 {
            let clearance=r.y-hill::height(r.x,r.z);
            let bank=smoothstep(self.launch_grade[0].abs(),0.06,0.35);
            rise*=lerp(1.,smoothstep(clearance,0.05,0.68),bank);
        }
        let Some(landing)=self.contact_grade else {
            *grade=self.launch_grade;
            return (rise,0.)
        };
        let left=f64::from(self.remaining);
        let elapsed=f64::from(air);
        let phase=smoothstep(elapsed/(elapsed+left).max(1.),0.,1.);
        for (i,value) in grade.iter_mut().enumerate() {
            *value=lerp(self.launch_grade[i],landing[i],phase);
        }
        // An Indy can still be held during the last part of the flight.
        // Keep the boots up until the wrist starts to open. The reach
        // clock always returns to zero before the board takes weight.
        let extend=smoothstep(left,0.,24.);
        let tuck=if r.sport==Sport::Board && matches!(self.grip,Grip::Standard) {
            extend.max(smoothstep(self.reach,0.,1.))
        }else{extend};
        (rise*tuck,0.)
    }
    pub fn cross(&mut self,x:f64,before:f64,z:f64) {
        if (x+205.).abs()<=hill::FACE {
            self.lip=hill::JUMPS.iter().position(|&lip|before<lip && lip<=z).or(self.lip);
        }
    }
    pub fn record(&mut self,trick:Trick,chain:&mut u32)->Option<u32> {
        let index=self.lip.take()?;
        if self.card[index].is_some() {return None}
        let previous=index>0 && self.card[index-1].is_some_and(|e|e.points>0 && (e.trick.spin!=0 || e.trick.flips!=0));
        let mut points=trick.score();
        let turns=trick.spin!=0 || trick.flips!=0;
        if !previous || !turns || self.miss!=Miss::None {*chain=0;}
        if self.miss!=Miss::None {points=0;}
        if turns && points>0 {*chain+=1;}
        let bonus=chain.saturating_sub(1)*100;
        points+=bonus;
        self.spill=(self.miss!=Miss::None).then_some(index);
        self.card[index]=Some(Entry {trick,points,bonus,miss:self.miss});
        Some(points)
    }
}

impl Seat {
    pub(super) fn release(&self)->(f64,Miss) {
        let spin=coast(self.spin,self.rate,self.line.remaining);
        let phase=if self.flip==0 {0.}else{self.line.projected(self.flip_phase,self.air,false)};
        (spin,judge(self.line.alignment(spin),self.flip,phase,self.line.heavy))
    }

    pub(super) fn tuck_lands(&self,phase:f64)->bool {
        TAU-rotation(self.line.projected(phase,self.air,true))<=FLIP_WINDOW
    }

    pub(super) fn release_needs_tuck(&self)->bool {
        TAU-rotation(self.line.projected(0.,self.air,false))>FLIP_WINDOW
    }

    pub(super) fn can_double(&self)->bool {
        self.flip.abs()==1 && self.flip_phase>=FULL
    }
}
impl Trick {
    pub(super) fn name(self,board:bool)->String {
        let mut parts=Vec::with_capacity(4);
        if self.switch && (self.spin!=0 || self.flips!=0) {parts.push("SWITCH".into());}
        if self.flips.abs()==2 {parts.push("DOUBLE".into());}
        if self.flips!=0 {parts.push(if self.flips>0 {"FRONT FLIP"}else{"BACK FLIP"}.into());}
        if self.spin!=0 {parts.push(format!("{} {}",if self.spin<0 {"LEFT"}else{"RIGHT"},self.spin.unsigned_abs()*180));}
        if self.grab {
            let grip=if !board && self.flips.abs()==2 && matches!(self.grip,Grip::Standard) {"BOTH SKIS"}else{self.grip.name(board)};
            parts.push(grip.into());
        }
        if parts.is_empty() {"STRAIGHT AIR".into()}else{parts.join(" ")}
    }
}

pub(super) const LOCALS:[&str;4]=["SOLO","MOOSE","LUNCHBOX","GOGGLES"];

// The preview and the on-snow inputs use one routine. Only landed tricks
// go on the actual card, including any switch and consecutive-hit bonuses.
fn routine(local:usize,index:usize)->Trick {
    let (spin,flips,grab)=match (local,index) {
        (1,0|2)|(2,0|3)|(3,3)=>(0,0,true),
        (2,1)|(3,0)=>(1,0,true),
        (3,1)=>(-1,0,true),
        (3,2)=>(0,-1,false),
        _=>(0,0,false),
    };
    Trick {spin,flips,grab,switch:false,grip:Grip::Standard}
}
#[cfg(test)]
pub(super) fn preview(local:usize)->u32 {
    let mut line=Line::default();
    let (mut chain,mut switch,mut total)=(0,false,0);
    for i in 0..hill::JUMPS.len() {
        line.lip=Some(i);
        let trick=Trick{switch,..routine(local,i)};
        total+=line.record(trick,&mut chain).unwrap_or_default();
        switch^=trick.spin%2!=0;
    }
    total
}

impl Seat {
    pub(super) fn freestyle(&self)->bool {self.run==PARK && self.gear<2}

    pub(super) fn start_opponent(&mut self) {
        self.job.opponent=None;
        if self.stake()==0 {return}
        // Opposite sides in split screen. A local never has a wager or
        // access to a player's wallet, and cannot start another opponent.
        let lane=if self.gear==2 {4.}else{3.4};
        let mut peer=Seat::new(self.gear,if self.offset>0. {-lane}else{lane});
        peer.run=self.run;
        peer.ready();
        peer.phase=Phase::Riding;
        if self.freestyle() {peer.rider.vz=2.5;}
        self.job.opponent=Some(Box::new(peer));
    }

    pub(super) fn advance_opponent(&mut self,storm:bool) {
        let Some(peer)=self.job.opponent.as_mut() else {return};
        if peer.phase==Phase::Finish {
            peer.wake.advance();
            if peer.stop.is_some() {peer.runout(storm);}
            else if !peer.freestyle() && !peer.job.failed && peer.rider.speed()>0.05 {
                // The clock is stopped. Scrub speed beyond the timing line.
                let r=&mut peer.rider;
                let turn=peer.offset.signum()*0.42;
                r.step(Input{lean:-1.,turn,jump:false},|x,z|surface(x,z,storm));
                peer.wake.contact(r,-1.,hill::depth(r.x,r.z,storm),0.,storm);
            }
            return
        }
        if !peer.freestyle() {
            if peer.gear==2 {
                peer.input=peer.flight.pilot(&peer.rider,peer.run,self.job.rival,peer.offset.signum()*9.);
            }else{
                peer.race_input(self.job.rival);
            }
            peer.wake.advance();
            peer.step(storm);
            if peer.ticks>=120*390 && peer.phase!=Phase::Finish
                || peer.phase==Phase::Finish && peer.gear==2 && !peer.flight.qualified() {
                peer.job.failed=true;
                peer.phase=Phase::Finish;
            }
            return
        }
        let mut d=DeviceInput::default();
        if let Some(i)=peer.line.lip && peer.air>0 {
            let trick=routine(self.job.rival,i);
            if trick.grab {d.keys|=key::SPACE;}
            if peer.air<60 {
                if trick.spin>0 {d.keys|=key::RIGHT;}
                if trick.spin<0 {d.keys|=key::LEFT;}
            }
            if peer.air<12 && peer.flip==0 && trick.flips<0 {d.keys_pressed=key::DOWN;}
        }
        peer.read(d);
        peer.wake.advance();
        peer.step(storm);
        // A stalled local keeps the points already landed at the time limit.
        if peer.ticks>=120*90 {peer.phase=Phase::Finish;}
    }

    pub(super) fn awaiting_result(&self)->bool {
        self.phase==Phase::Finish && (self.gear!=2 || self.flight.qualified()) && self.job.opponent.as_ref().is_some_and(|p|
            p.phase!=Phase::Finish && if self.freestyle() {
                p.line.card[hill::JUMPS.len()-1].is_none()
            }else{
                // Once their unfinished clock reaches our adjusted finish
                // time, the result can no longer change.
                p.race_time()<self.race_time()
            })
    }
}
