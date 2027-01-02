//! A shared assisted descent followed by independent surface traverses.
//! One training range, two geology trips and a floating weather station.
mod view;
use crate::{Go,couch::LocalPad};
use guns_core::{DT,Device,DeviceInput,Frame,V3,button,key,v3,math::{sq,sin,cos,sin_cos,atan2}};
use guns_render::alpine::Mesh;
use std::sync::Arc;

// Local gravity in m/s². Sources and simplifications in docs/game/facts.md.

fn gravity(world:Go)->f64 {
    match world {
        Go::Mars=>3.71,
        Go::Venus=>8.73, // approximately 50 km above the surface
        Go::Astronaut=>9.80665,
        _=>1.62,
    }
}

fn sample(world:Go,id:usize)->(&'static str,&'static str) {
    match world {
        Go::Mars=>[("BASALT","DARK VOLCANIC ROCK"),("GYPSUM","A VEIN LEFT BY WATER"),("HEMATITE","IRON OXIDE")][id],
        Go::Venus=>[("WEST INTAKE","CLOUD DROPLETS"),("EAST INTAKE","AIR FILTER"),("WIND LAB","WIND RECORDER")][id],
        Go::Astronaut=>[("PAD ONE","SUIT KIT"),("PAD TWO","RADIO KIT"),("PAD THREE","FLIGHT RECORDER")][id],
        _=>(SITES[id].2,SITES[id].3),
    }
}
const HOME:usize=3;
const SITES:[(f64,f64,&str,&str);3]=[
    (-36.,68.,"BASALT","COOLED LAVA FROM THE DARK PLAIN"),
    (52.,84.,"ANORTHOSITE","PALE CRUST FROM THE HIGHLANDS"),
    (8.,153.,"BRECCIA","ROCK FRAGMENTS FUSED BY IMPACT"),
];
const CRATERS:[(f64,f64,f64);8]=[
    (10.,185.,32.),(-61.,90.,18.),(99.,90.,39.),(-76.,-85.,46.),
    (-139.,149.,53.),(24.,-47.,16.),(147.,-76.,51.),(-130.,-5.,27.),
];

fn height(world:Go,x:f64,z:f64)->f64 {
    if world==Go::Venus {return 0.}
    if world==Go::Astronaut {
        return ((x*x+z*z).sqrt()-240.).max(0.)*(0.55+0.28*sin(x*0.08)+0.2*cos(z*0.09))
    }
    let mut h=1.6*sin(x*0.041)*sin(z*0.038)+0.38*sin(0.13*x+0.09*z)+0.15*cos(0.28*z-0.15*x);
    if world==Go::Mars {
        let radius=(x*x+z*z).sqrt();
        return h*((radius-26.)/24.).clamp(0.,1.)+(radius-238.).max(0.)*(0.36+0.14*cos(x*0.04))
    }
    for (cx,cz,r) in CRATERS {
        let q=((x-cx)*(x-cx)+(z-cz)*(z-cz))/(r*r);
        if q<2.56 {
            let d=q.sqrt();
            h+=r*(0.108*sq((1.-((d-1.)*2.8).abs()).max(0.))-0.22*sq((1.-q).max(0.)));
        }
    }
    let radius=(x*x+z*z).sqrt();
    h*((radius-26.)/24.).clamp(0.,1.) + (radius-246.).max(0.)*(0.29+0.10*sin(x*0.05)+0.08*cos(z*0.073))
}

#[derive(Clone,Copy,Default)]
struct Hand {
    steer:f64, gas:f64, brake:bool, guide:bool, work:bool, hop:bool, look:f64,
}

impl Hand {
    fn read(i:&DeviceInput)->Self {
        let keys=|b| f64::from(u8::from(i.keys & b != 0));
        let stick=|v:f32| if v.abs()<0.1 {0.} else {f64::from(v)};
        let trigger=f64::from(i.triggers[1]-i.triggers[0]);
        Self {
            steer:(stick(i.left[0])+keys(key::RIGHT|key::D)-keys(key::LEFT|key::A)).clamp(-1.,1.),
            gas:(trigger+stick(i.left[1])+keys(key::W|key::UP)-keys(key::S|key::DOWN)).clamp(-1.,1.),
            brake:i.buttons & button::B!=0 || i.keys & key::SPACE!=0,
            guide:i.buttons & (button::X|button::PLAY_PAUSE)!=0 || i.keys & key::G!=0,
            work:i.buttons & (button::A|button::CLICK)!=0 || i.keys & key::ENTER!=0,
            hop:i.buttons & button::Y!=0 || i.keys & key::J!=0,
            look:stick(i.right[0]),
        }
    }
}

// Regulated cold-gas pack. Budget complete valve pulses per rover.
const PULSES:u8=4;
const PULSE_TICKS:u8=30;
const LIFT:f64=18.;
const SERVICE_TICKS:u16=180;

// A handoff needs a quiet controller. After work, only that button
// must come up. The first frame without it can already drive or follow.
#[derive(Default,Clone,Copy,PartialEq)]
enum Release {
    #[default]
    Free,
    Work,
    Controls,
}

impl Release {
    fn accepts(self,work:bool,moving:bool)->bool {
        match self {
            Self::Free=>true,
            Self::Work=>!work,
            Self::Controls=>!work && !moving,
        }
    }
}

#[derive(Default,Clone,Copy)]
struct Rover {
    rise:f64, airborne:bool, held:bool,
    spent:u8, jet:u8, service:u16,
    calls:[usize;2], radio:f64,
    p:V3, heading:f64, speed:f64, spin:f64, look:f64, drilling:f64,
    sample:Option<usize>, message:f64, ready:bool, followed:bool, release:Release,
}

fn forward(yaw:f64)->V3 {let (s,c)=sin_cos(yaw); v3(s,0.,c)}
fn bearing(yaw:f64,delta:V3)->f64 {
    let f=forward(yaw);
    atan2(delta.dot(V3::UP.cross(f)),delta.dot(f))
}

// Aim just outside the nearest blocking silhouette. Recompute the tangent
// as the rover rounds it, so releasing Follow always hands back the wheel.
// The destination and the working radius stay fixed at the actual outcrop.
fn guided_direction(delta:V3,obstacles:&[(V3,f64)],position:V3)->V3 {
    let to=delta.unit_or(V3::FORWARD);
    let right=V3::UP.cross(to);
    let mut best=delta.length();
    let mut direction=to;
    for &(centre,clearance) in obstacles {
        if clearance==0. {continue}
        let offset=(centre-position).flat();
        let radius=clearance+if clearance>3. {2.}else{1.6};
        let along=offset.dot(to);
        let across=offset.dot(right);
        if along<=0. || along>=best || across.abs()>=radius {continue}
        let out=offset.unit_or(to);
        let side=if across>0. {-1.} else {1.};
        let sine=(radius/offset.length()).min(1.);
        direction=out*(1.-sine*sine).sqrt()+V3::UP.cross(out)*(side*sine);
        best=along;
    }
    direction
}

pub struct Trip {
    world:Go, terrain:Arc<Mesh>,
    ship:V3, velocity:V3, aim:V3, flame:f64,
    rovers:[Rover;2], hands:[Hand;2], devices:[Device;2],
    pub(crate) pads:[LocalPad;2],
    players:usize, bank:u8, time:f64, landed:bool, launch:f64,
    /// Whoever plays knows the controls of these places from another day: no line says them.
    pub(crate) taught:bool,
}

impl Trip {
    pub(crate) fn new(players:usize,world:Go)->Self {
        Self {
            world,terrain:Arc::new(view::landscape(world)), ship:v3(0.,64.,0.), velocity:v3(0.,-4.,0.), aim:V3::ZERO, flame:0.5,
            rovers:[Rover::default();2],hands:[Hand::default();2],devices:[Device::Pad;2],
            pads:[LocalPad::Ready;2],players:players.clamp(1,2),bank:0,time:0.,landed:false,launch:0.,taught:false,
        }
    }

    pub(crate) fn diagram(&self,device:Device,seat:usize)->&'static [(&'static str,&'static str)] {
        let remote=device==Device::Remote;
        if self.launch>0. {return &[]}
        if device==Device::Touch {
            return if self.landed {bindings(device)}else{&[("SLIDE","STEER"),("SLIDE UP","SLOW DESCENT")]};
        }
        if !self.landed {
            return match (remote,self.players,seat) {
                (true,2,0)=>&[("RING","STEER")],
                (true,2,_)=>&[("RING","UP TO BRAKE")],
                (true,_,_)=>&[("RING","STEER / BRAKE")],
                (false,2,0)=>&[("LEFT STICK","STEER")],
                (false,2,_)=>&[("RT","SLOW DESCENT")],
                _=>&[("LEFT STICK","STEER"),("RT","SLOW DESCENT")],
            }
        }
        if remote {return &[("RING","DRIVE"),("PLAY / PAUSE","HOLD FOLLOW"),("MIDDLE","HOLD ACTION")]}
        &[("LEFT STICK","STEER"),("RIGHT STICK","LOOK"),("RT / LT","GO / REVERSE"),("Ⓑ","BRAKE"),
          ("Ⓨ","HOP"),("Ⓧ","HOLD FOLLOW"),("Ⓐ","HOLD ACTION")]
    }

    pub fn destination(&self)->Go {self.world}
    pub fn on_surface(&self)->bool { self.landed && self.launch==0. }
    pub fn positions(&self)->[V3;2] { self.rovers.map(|r|r.p) }
    pub fn samples(&self)->u32 {self.bank.count_ones()}
    pub fn cargo(&self)->[Option<usize>;2] {self.rovers.map(|r|r.sample)}
    pub fn altitude(&self)->f64 {self.ship.y}
    pub fn panes(&self)->usize {if self.on_surface() {self.players} else {1}}
    pub(crate) fn finished(&self)->bool {self.launch>7.}
    pub(crate) fn rest(&mut self) {
        self.hands=[Hand::default();2];
        for r in &mut self.rovers {r.release=Release::Controls;}
    }
    pub(crate) fn keep_driver(&mut self,seat:usize) {
        if self.players!=2 || seat>1 {return}
        if seat==1 {
            self.pads.swap(0,1);
            self.rovers.swap(0,1);
            self.devices.swap(0,1);
        }
        // A dropped core is available at its outcrop again. Leave the
        // remaining rover, its cargo and all delivered cores untouched.
        self.players=1;
        self.rovers[1]=Rover{p:self.dock(1),..Default::default()};
        self.rest();
    }
    // Match the flat collision footprint, including when the first rover
    // is airborne. Reserve the next 1.5 s of travel in either gear.
    fn guest_arrival(&self)->V3 {
        let r=self.rovers[0];
        let path=forward(r.heading)*(r.speed*1.5);
        let clearance=|p:V3| {
            let delta=(p-r.p).flat();
            let t=(delta.dot(path)/path.length_sq().max(1e-12)).clamp(0.,1.);
            (delta-path*t).length_sq()
        };
        // Both outer points stay inside the guest's unloading radius.
        let dock=self.dock(1);
        let left=self.dock(0);
        let forward=dock+V3::FORWARD*8.;
        let right=dock+V3::RIGHT*8.;
        let index=arrival_slot(clearance(dock)>=16.,clearance(left)>=16.,clearance(forward)>=clearance(right));
        let mut p=[dock,left,forward,right][index];
        p.y=height(self.world,p.x,p.z);
        p
    }

    pub(crate) fn crew(&mut self,second:bool,pads:[LocalPad;2]) {
        if second && self.players==1 && self.launch==0. {
            self.players=2;
            if self.landed {
                let p=self.guest_arrival();
                self.rovers[1]=Rover{p,release:Release::Controls,..Default::default()};
                let (_,target)=self.target(1);
                self.rovers[1].heading=(target-p).heading();
            }
        }
        // A seat retains its cargo across a handoff, but its new driver must
        // deliberately board. Invalidate even on frames with no physics step.
        for (j,pad) in pads.iter().take(self.players).enumerate() {
            let r=&mut self.rovers[j];
            r.ready=retain_boarding(r.ready,*pad==LocalPad::Ready);
            if *pad!=LocalPad::Ready {
                self.hands[j]=Hand::default();
                r.drilling=0.;
                r.release=Release::Controls;
            }
        }
        self.pads=pads;
    }
    fn station(&self,j:usize)->Option<usize> {
        let p=self.rovers[j].p;
        if self.world!=Go::Mars {return None}
        (0..2).find(|&id|(p-site(self.world,id)-v3(0.,0.,9.)).flat().length()<34.)
    }
    pub(crate) fn read(&mut self,inputs:&[Option<DeviceInput>])->bool {
        let mut pause=false;
        for (j,slot) in inputs[..self.players].iter().enumerate() {
            self.hands[j]=Hand::default();
            if let Some(i)=slot {
                pause|=i.pressed & button::MENU!=0 || i.keys_pressed & key::ESCAPE!=0;
                self.devices[j]=Device::from_u32(i.device);
                if self.pads[j]!=LocalPad::Ready {continue}
                let h=Hand::read(i);
                let release=self.rovers[j].release;
                if release.accepts(h.work,h.gas.abs()>=0.08 || h.guide || h.hop) {
                    self.rovers[j].release=Release::Free;
                    if release==Release::Controls {continue}
                    self.hands[j]=h;
                    if self.on_surface() && (i.pressed & button::LB!=0 || i.keys_pressed & key::R!=0)
                        && let Some(id)=self.station(j) {
                        let r=&mut self.rovers[j];
                        r.calls[id]=r.calls[id]%3+1;
                        r.radio=6.;
                    }
                }
            }
        }
        pause
    }
    pub(crate) fn frame(&self)->Frame {
        let mut frame=Frame{time:self.time,..Default::default()};
        frame.player.pos=if self.on_surface(){self.rovers[0].p}else{self.ship};
        frame
    }

    fn fly(&mut self) {
        // Rate command descent with a braking envelope. A released controller
        // completes the flare. Only engine thrust acts against lunar gravity.
        let pilot=self.hands[0];
        let burn=self.hands[self.players-1];
        // Releasing the stick holds the chosen landing spot. Keep all four
        // feet inside the level clearing and arrest drift during the flare.
        if self.ship.y>5. {
            let drift=v3(pilot.steer,0.,if self.players==2 {pilot.gas}else{0.});
            self.aim+=drift*(3.2*DT);
            self.aim=self.aim*(12./self.aim.length().max(12.));
        }
        let correction=(self.aim-self.ship.flat())*1.3-self.velocity.flat()*2.1;
        let limit=(0.45+1.45*self.ship.y.sqrt()).min(7.);
        let rate=-(limit*(0.72-0.25*burn.gas)).min(self.ship.y*1.3+0.34);
        let g=gravity(self.world);
        let thrust=g+3.78;
        let lift=(g+(rate-self.velocity.y)*2.4).clamp(0.,thrust);
        self.flame=lift/thrust;
        let accel=correction*(1.6/correction.length().max(1.6))+V3::UP*(lift-g);
        self.velocity+=accel*DT;
        self.ship+=self.velocity*DT;
        if self.ship.y<=0. {
            self.ship.y=0.;
            self.velocity=V3::ZERO;
            self.landed=true;
            self.flame=0.;
            for (i,r) in self.rovers.iter_mut().enumerate() {
                let p=self.ship+v3(if i==0 {-4.}else{4.},0.,10.);
                *r=Rover{p,heading:(site(self.world,i)-p).heading(),release:Release::Controls,..Default::default()};
            }
            self.hands=[Hand::default();2];
        }
    }

    fn available(&self,i:usize)->bool {
        self.bank & (1<<i)==0 && self.rovers.iter().all(|r|r.sample!=Some(i))
    }
    fn dock(&self,j:usize)->V3 {self.ship+v3(if j==0 {-4.}else{4.},0.,10.)}
    fn target(&self,j:usize)->(usize,V3) {
        let r=self.rovers[j];
        if r.sample.is_none() {
            // Prefer a nearby outcrop the driver actually chose, even when
            // the other player's default route points to the same landmark.
            for i in 0..3 {
                if self.available(i) && (site(self.world,i)-r.p).flat().length()<9. {return (i,site(self.world,i))}
            }
            for n in 0..3 {
                let i=(j+n)%3;
                if self.available(i) {return (i,site(self.world,i))}
            }
        }
        (HOME,self.dock(j))
    }

    pub(crate) fn tick(&mut self) {
        self.time+=DT;
        if !self.landed {self.fly();return}
        if self.launch>0. {
            self.launch+=DT;
            self.flame=1.;
            self.velocity.y+=3.78*DT;
            self.ship.y+=self.velocity.y*DT;
            return
        }
        for j in 0..self.players { self.drive(j); }
        if launch(self.bank==7,self.players==2,self.rovers[0].ready,self.rovers[1].ready) {self.launch=DT;}
    }

    fn drive(&mut self,j:usize) {
        let (goal,dest)=self.target(j);
        let h=self.hands[j];
        let other=self.rovers[1-j].p;
        let dock=self.dock(j);
        let r=&mut self.rovers[j];
        let delta=(dest-r.p).flat();
        let d=delta.length();
        r.message=(r.message-DT).max(0.);
        r.radio=(r.radio-DT).max(0.);
        let fire=hop(h.hop,r.held,r.airborne,h.work,r.spent<PULSES);
        if h.gas.abs()>0.1 || h.guide || fire {r.ready=false;}
        if fire {
            r.spent+=1;
            r.jet=PULSE_TICKS;
            r.airborne=true;
        }
        r.held=h.hop;
        let auto=h.guide && !h.brake;
        r.followed|=h.guide;

        let mut steer=h.steer;
        let mut gas=h.gas;
        let mut stop=h.brake || h.work || r.ready || r.release==Release::Controls || self.pads[j]!=LocalPad::Ready;
        let mut obstacles=[(V3::ZERO,0.);5];
        obstacles[0]=(self.ship,7.);
        if self.players==2 {obstacles[1]=(other,2.9);}
        // A paired Mars habitat is a capsule along its pressurised tunnel.
        // Project onto that axis before applying the common hull clearance.
        if matches!(self.world,Go::Mars|Go::Venus) {
            for (i,item) in obstacles[2..].iter_mut().enumerate() {
                let (x,z,_,_)=SITES[i];
                if self.world==Go::Mars && i<2 {
                    *item=(v3(r.p.x.clamp(x,x+14.),0.,z+17.),7.5);
                } else if self.world==Go::Venus {
                    *item=(v3(x,0.,z+15.),7.5);
                }
            }
        }
        if auto {
            let direction=guided_direction(delta,&obstacles,r.p);
            let turn=bearing(r.heading,direction);
            steer=(turn*2.).clamp(-1.,1.);
            let desired=((d-5.5).max(0.)*1.65).sqrt().min(8.);
            gas=((desired-r.speed)*1.6).clamp(-1.,1.);
            stop|=d<6. || turn.abs()>0.48;
        }
        // Four-wheel steering, including a low-speed pivot. Bound lateral
        // acceleration by tyre grip and use the ground slope along the axle.
        let yaw_rate=(1.25/r.speed.abs().max(1.)).min(1.);
        if !r.airborne && (!auto || d>6.) {r.heading+=steer*yaw_rate*DT;}
        r.look+=(h.look*2.7-r.look)*(DT*5.);
        let f=forward(r.heading);
        let front=r.p+f;
        let back=r.p-f;
        let slope=(height(self.world,front.x,front.z)-height(self.world,back.x,back.z))*0.5;
        let force=if stop {0.} else {gas*1.33-gravity(self.world)*slope/(1.+slope*slope).sqrt()};
        let roll=if stop {1.45} else {0.12};
        if !r.airborne {
            r.speed=(r.speed+force*DT).clamp(-5.,11.);
            r.speed-=r.speed.clamp(-roll*DT,roll*DT);
        }
        let mut next=(r.p+f*(r.speed*DT)).flat();
        for (centre,clearance) in obstacles {
            if clearance==0. {continue}
            let offset=next-centre.flat();
            if offset.length()<clearance {next=centre.flat()+offset.unit_or(f)*clearance;r.speed=0.;}
        }
        if next.length()>235. {next=next.unit()*235.;r.speed=0.;}
        r.spin+=r.speed*DT/0.52;
        let floor=height(self.world,next.x,next.z);
        if r.airborne {
            // Carry the takeoff slope velocity. Only the pack and gravity
            // change vertical speed after the wheels leave the ground.
            if fire {r.rise=(floor-r.p.y)/DT;}
            let lift=if r.jet>0 {r.jet-=1;LIFT}else{0.};
            let accel=lift-gravity(self.world);
            next.y=r.p.y+(r.rise+accel*DT*0.5)*DT;
            r.rise+=accel*DT;
            if next.y<=floor {r.airborne=false;r.rise=0.;r.jet=0;}
        }
        if !r.airborne {next.y=floor;}
        r.p=next;
        if r.spent>0 && !r.airborne && r.speed==0. && (r.p-dock).flat().length()<9. {
            r.service+=1;
            if r.service==SERVICE_TICKS {r.spent=0;r.service=0;}
        } else {r.service=0;}
        let can_work=goal!=HOME || r.sample.is_some() || self.bank==7;
        if can_work && !r.airborne && h.work && r.release==Release::Free && d<9. && r.speed.abs()<0.35 && !r.ready {
            r.drilling+=DT;
            if r.drilling>=1.2 {
                r.drilling=0.;
                r.release=Release::Work;
                if goal!=HOME {r.sample=Some(goal);r.message=5.;}
                else if let Some(i)=r.sample.take() {self.bank|=1<<i;}
                else if self.bank==7 {r.ready=true;}
            }
        } else {r.drilling=0.;}
    }
}

fn site(world:Go,i:usize)->V3 {let (x,z,_,_)=SITES[i];v3(x,height(world,x,z),z)}

fn arrival_slot(home:bool,left:bool,forward_safer:bool)->usize {
    if home {0} else if left {1} else if forward_safer {2} else {3}
}

fn hop(down:bool,held:bool,airborne:bool,working:bool,charged:bool)->bool {
    down && !held && !airborne && !working && charged
}

fn retain_boarding(boarded:bool,connected:bool)->bool {
    boarded && connected
}

fn launch(full:bool,paired:bool,first:bool,second:bool)->bool {
    full && first && (!paired || second)
}

pub(crate) fn bindings(device:Device)->&'static [(&'static str,&'static str)] {
    match device {
        Device::Touch=>&[("SLIDE","DRIVE"),("HOLD STILL","DRILL / UNLOAD / BOARD")],
        Device::Keyboard=>&[("WASD","DRIVE"),("J","HOP"),("SPACE","BRAKE"),("HOLD G","FOLLOW ARROW"),("HOLD ENTER","DRILL / UNLOAD / BOARD")],
        Device::Remote=>&[("RING","DRIVE"),("HOLD PLAY","FOLLOW ARROW"),("HOLD CLICK","DRILL / UNLOAD / BOARD")],
        _=>&[("LEFT STICK","STEER"),("RIGHT STICK","LOOK"),("RT / LT","GO / REVERSE"),("B","BRAKE"),("Y","HOP"),
            ("HOLD X","FOLLOW ARROW"),("HOLD A","DRILL / UNLOAD / BOARD")],
    }
}

#[test]
fn departure_and_hopper_follow_lean() {
    let mut rows=String::new();
    for mask in 0..16 {
        let [full,paired,a,b]=[8,4,2,1].map(|bit|mask & bit!=0);
        rows.push_str(&format!("{}\n",launch(full,paired,a,b)));
    }
    for mask in 0..32 {
        let [down,held,airborne,working,charged]=[16,8,4,2,1].map(|bit|mask & bit!=0);
        rows.push_str(&format!("{}\n",hop(down,held,airborne,working,charged)));
    }
    for mask in 0..4 {
        let [boarded,connected]=[2,1].map(|bit|mask & bit!=0);
        rows.push_str(&format!("{}\n",retain_boarding(boarded,connected)));
    }
    for release in [Release::Free,Release::Work,Release::Controls] {
        for (work,moving) in [(false,false),(false,true),(true,false),(true,true)] {
            rows.push_str(&format!("{}\n",release.accepts(work,moving)));
        }
    }
    for mask in 0..8 {
        let [home,left,forward_safer]=[4,2,1].map(|bit|mask & bit!=0);
        rows.push_str(&format!("{}\n",arrival_slot(home,left,forward_safer)));
    }
    assert_eq!(rows,include_str!("../../../../lean/vectors/lunar.txt"));
}

#[cfg(test)]
mod paths {
    use super::*;

    fn hold(trip:&mut Trip,buttons:u32,seconds:usize) {
        let input=DeviceInput{buttons,device:Device::Pad as u32,..Default::default()};
        for _ in 0..seconds*24 {
            trip.read(&[Some(input);2]);
            for _ in 0..5 {trip.tick();}
        }
        trip.read(&[Some(DeviceInput::default());2]);
    }

    #[test]
    fn joining_during_a_hop_does_not_shove_the_first_rover() {
        let mut t=Trip::new(1,Go::Lunar);
        hold(&mut t,0,23);
        let dock=t.dock(1);
        t.rovers[0]=Rover{p:dock,sample:Some(1),..Default::default()};
        t.hands[0].hop=true;
        for _ in 0..300 {t.tick();}
        assert!(t.rovers[0].p.y>5.);
        t.crew(true,[LocalPad::Ready;2]);
        t.tick();
        assert_eq!(t.rovers[0].p.flat(),dock.flat());
        assert_eq!(t.cargo(),[Some(1),None]);
        assert_eq!(t.rovers[0].spent,1);
        assert_eq!(t.rovers[1].spent,0);
        let guest=t.rovers[1];
        assert_eq!(t.target(1).0,2);
        assert!(forward(guest.heading).dot((site(t.world,2)-guest.p).flat().unit())>0.999);
    }

    #[test]
    fn joining_keeps_clear_of_an_incoming_driver_in_either_direction() {
        for world in [Go::Lunar,Go::Mars,Go::Astronaut,Go::Venus] {
            let mut t=Trip::new(1,world);
            hold(&mut t,0,23);
            for (start,speed) in [(-12.,11.),(10.,-5.)] {
                t.players=1;
                let p=t.ship+v3(start,0.,10.);
                t.rovers[0]=Rover{p,speed,heading:V3::RIGHT.heading(),..Default::default()};
                t.crew(true,[LocalPad::Ready;2]);
                let guest=t.positions()[1];
                assert!((guest-t.dock(1)).flat().length()<9.);
                for _ in 0..180 {
                    t.tick();
                    let [a,b]=t.positions();
                    assert!((a-b).flat().length()>=4.,"{world:?} {speed}: {a:?} {b:?}");
                    assert_eq!(b,guest);
                }
                assert!(t.rovers[0].speed.abs()>speed.abs()-0.25);
            }
        }
    }

    #[test]
    fn two_guides_can_share_the_last_outcrop_then_board() {
        for world in [Go::Lunar,Go::Mars,Go::Venus,Go::Astronaut] { round_trip(world); }
    }

    fn round_trip(world:Go) {
        let mut trip=Trip::new(2,world);
        let follow=button::X;
        let work=button::A;
        hold(&mut trip,0,23);
        for count in [2,3] {
            hold(&mut trip,follow,36);
            hold(&mut trip,work,2);
            assert_eq!(trip.cargo().iter().flatten().count(),if count==2 {2}else{1},"{:?}",trip.positions());
            hold(&mut trip,follow,36);
            hold(&mut trip,work,2);
            assert_eq!(trip.samples(),count,"{:?}",trip.positions());
        }
        hold(&mut trip,work,2);
        assert!(trip.launch>0.,"{:?}",trip.positions());
    }

    #[test]
    fn either_driver_can_call_either_station_without_moving_the_other() {
        let mut trip=Trip::new(2,Go::Mars);
        hold(&mut trip,0,23);
        for j in 0..2 {
            for station in 0..2 {
                trip.rovers[j].p=site(Go::Mars,station);
                let other=trip.rovers[1-j];
                let mut hands=[Some(DeviceInput::default());2];
                hands[j]=Some(DeviceInput{pressed:button::LB,..Default::default()});
                trip.read(&hands);
                assert_eq!(trip.rovers[j].calls[station],1);
                assert_eq!(trip.rovers[1-j].calls,other.calls);
                assert_eq!(trip.rovers[1-j].p,other.p);
                assert_eq!(trip.samples(),0);
            }
        }
    }

    #[test]
    fn one_pulse_four_flights_and_a_stationary_partner() {
        for (world,g) in [(Go::Lunar,1.62),(Go::Mars,3.71),(Go::Venus,8.73),(Go::Astronaut,9.80665)] {
            let mut t=Trip::new(2,world);
            hold(&mut t,0,23);
            let start=t.positions();
            let mut peak=0_f64;
            t.hands[0].hop=true;
            for n in 1..=720 {
                t.tick();
                let height=t.positions()[0].y;
                peak=peak.max(height);
                assert_eq!(start[1],t.positions()[1]);
                let time=n as f64*DT;
                let burn=time.min(0.25);
                let expected=(18.*burn*(time-0.5*burn)-0.5*g*time*time).max(0.);
                assert!((height-expected).abs()<1e-8,"{world:?} at {time} s");
            }
            assert!((peak-(4.5*4.5/(2.*g)-4.5*0.125)).abs()<0.001);
            assert_eq!(start,t.positions());
        }
    }

    #[test]
    fn separate_tanks_need_a_continuous_stop_and_a_fresh_press() {
        let mut t=Trip::new(2,Go::Astronaut);
        hold(&mut t,0,23);
        t.rovers[1].p=v3(30.,0.,30.);
        for used in 1..=PULSES {
            t.hands[1].hop=true;
            t.tick();
            assert_eq!(t.rovers[1].jet,PULSE_TICKS-1);
            t.hands[1].hop=false;
            for _ in 0..120 {t.tick();}
            assert_eq!(t.rovers[1].spent,used);
            assert_eq!(t.rovers[0].spent,0);
        }
        t.hands[1].hop=true;
        for _ in 0..240 {t.tick();assert!(!t.rovers[1].airborne);}
        t.rovers[1].p=t.dock(1);
        for _ in 1..SERVICE_TICKS {t.tick();}
        t.rovers[1].speed=1.;
        t.tick();
        assert_eq!(t.rovers[1].service,0);
        t.rovers[1].speed=0.;
        for _ in 1..SERVICE_TICKS {t.tick();}
        assert_eq!(t.rovers[1].spent,PULSES);
        t.tick();
        assert_eq!(t.rovers[1].spent,0);
        t.tick();
        assert!(!t.rovers[1].airborne);
        t.hands[1].hop=false;
        t.tick();
        t.hands[1].hop=true;
        t.tick();
        assert!(t.rovers[1].airborne);
        assert_eq!(t.rovers[1].service,0);
    }

    #[test]
    fn guide_can_return_from_behind_the_ship_and_pass_a_parked_partner() {
        let mut trip=Trip::new(2,Go::Lunar);
        hold(&mut trip,0,23);
        trip.bank=7;
        for (start,parked) in [((-4.,-45.),(4.,10.)),((-4.,58.),(-4.,30.))] {
            trip.rovers[0]=Rover{p:v3(start.0,0.,start.1),..Default::default()};
            let other=v3(parked.0,0.,parked.1);
            trip.rovers[1]=Rover{p:other,..Default::default()};
            trip.hands[0].guide=true;
            for _ in 0..35*120 {
                trip.tick();
                assert!((trip.rovers[1].p-other).flat().length()<0.01);
            }
            assert!((trip.rovers[0].p-trip.dock(0)).length()<9.,"{:?}",trip.positions());
        }
    }
}
