//! An excursion holds the parked world intact. Each seat has its own equipment,
//! checkpoint, lift and clock. Snow contact and rendering use the same elevation field.
#[allow(clippy::disallowed_methods)] // pose and scenery only
mod athlete;
mod hill;
mod course;
mod motor;
mod lift;
mod park;
mod boxes;
mod runout;
mod slide;
#[allow(clippy::disallowed_methods)] // camera only
mod slide_camera;
mod start_camera;
#[allow(clippy::disallowed_methods)] // scenery only
mod box_art;
mod wing;
mod breeze;
mod skyline;
mod powered;
mod tow;
mod traverse;
mod traffic;
mod sound;
mod spray;
mod edge;
mod economy;
mod clients;
pub(crate) use economy::Wallet;
mod forest;
const PILOT:usize=7;
const GUIDE:usize=8;
use motor::{SLED,GROOM,CAT,HELI,Motor};
#[allow(clippy::disallowed_methods)] // pose and scenery only
mod village;
#[allow(clippy::disallowed_methods)] // pose and scenery only
mod view;
mod page;

use super::{Land,Order,PLACES,Wheels};
use guns_core::{DT,Device,DeviceInput,V3,button,key,v3};
use guns_flight::snow::{Input,Rider,Sport,Surface};
use guns_render::alpine::Mesh;
use hill::{ENDS,RUNS,height,surface,line,LIFT,LIFTS,PARK};
use std::{collections::VecDeque,sync::Arc};

const SPORTS:[Sport;3]=[Sport::Ski,Sport::Board,Sport::Wing];
const NAMES:[&str;9]=["SKIS","SNOWBOARD","SPEED WING","SNOWMOBILE","GROOMER","SNOWCAT BUS","HELI-SKIING","HELI PILOT","MOUNTAIN GUIDE"];
#[derive(Clone,Copy,PartialEq,Debug)]
enum Phase { Ready, Riding, Down(u32), Finish, Lift }
#[derive(Clone,Copy,Default,Debug)]
enum Grip {#[default] Standard, Front, Back}
impl Grip {
    fn name(self,board:bool)->&'static str {
        match (board,self) {
            (true,Self::Standard)=>"INDY",(true,Self::Front)=>"NOSE",(true,Self::Back)=>"TAIL",
            (false,Self::Standard)=>"DOUBLE",(false,Self::Front)=>"LEFT TIP",(false,Self::Back)=>"RIGHT TIP",
        }
    }
    fn ticks(self)->u32 {match self {Self::Standard=>21,_=>36}}
    fn value(self)->u32 {match self {Self::Standard=>100,_=>150}}
}
#[derive(Clone,Copy,Default,Debug)]
struct Trick {
    grip:Grip,
    spin:i32, flips:i32, grab:bool, switch:bool,
}
impl Trick {
    fn score(self)->u32 {
        let turn=self.spin.unsigned_abs()*180+self.flips.unsigned_abs()*450;
        turn+if self.grab {self.grip.value()}else{0}+if self.switch && turn>0 {75}else{0}
    }
}
// core/lean/Rider.lean. A passenger stays on the moving cable.
fn advances(connected: bool, on_lift: bool) -> bool { connected || on_lift }

struct Seat {
    away: bool,
    releasing: bool,
    balance:athlete::Balance,
    open_slide:bool,
    drone:powered::Wing,
    event:skyline::Event,boxes:boxes::Line,stop:Option<runout::Stop>,
    look:f64,job:economy::Job,motor:Motor,drop_gear:usize,
    stick:f32, flip:i32, flip_phase:f64, switch:bool, last:Trick, chain:u32, high:[u32;2],
    snow_depth:f64, camera_yaw:f64, camera_pitch:f64, compression:f64, impact:f64,
    stroke:traverse::Stroke,flight:wing::Flight,line:park::Line, skip_score_to:f64,
    rider:Rider, gear:usize, run:usize, phase:Phase, input:Input, device:Device,
    ticks:u32, falls:u32, gates:u32, next:usize, best:[[u32;5];3], safe:[f64;2],
    spin:f64, rate:f64, grab:bool, held:u32, points:u32, trick:u32, landed:u32, lift:f64,
    wake:spray::Wake,tracks:VecDeque<V3>, first_person:bool, offset:f64, air:u32, longest:u32,
}
pub(crate) struct Resort {
    // Direct web entry has no road network until the first departure.
    traffic:traffic::Traffic,linked:bool,seats:[Seat;2], terrain:Arc<Mesh>, ticks:u64, storm:bool,
}

fn gate(run:usize,i:usize)->[f64;2] {
    let start=RUNS[run].2;
    let z=start+45.+i as f64*72.;
    [line(run,z)+if i.is_multiple_of(2) {4.} else {-4.},z]
}

impl Seat {
    fn new(gear:usize,offset:f64)->Self {
        let mut s=Self {away:false,releasing:false,drone:Default::default(),balance:Default::default(),open_slide:false,event:Default::default(),boxes:Default::default(),stop:None,look:0.,job:Default::default(),motor:Motor::default(),drop_gear:0,
            stick:0.,flip:0,flip_phase:0.,switch:false,last:Trick::default(),chain:0,high:[0;2],
            snow_depth:0.,camera_yaw:0.,camera_pitch:0.,compression:0.,impact:0.,stroke:Default::default(),flight:Default::default(),line:Default::default(),skip_score_to:0.,rider:Rider::new(SPORTS[gear.min(2)],0.,0.,0.), gear,run:if gear==2 {1}else{0},phase:Phase::Ready,
            input:Input {turn:0.,lean:0.,jump:false},device:Device::Keyboard,ticks:0,falls:0,gates:0,next:0,
            best:[[0;5];3],safe:[0.;2],spin:0.,rate:0.,grab:false,held:0,points:0,trick:0,landed:0,lift:0.,wake:Default::default(),tracks:VecDeque::new(),first_person:false,offset,air:0,longest:0 };
        s.ready();
        s
    }
    fn machine(&self)->bool {(SLED..=PILOT).contains(&self.gear)}
    fn can_look(&self)->bool {!self.machine() || self.gear==SLED}
    fn ready(&mut self) {
        if self.phase==Phase::Lift {self.first_person=false;}
        self.look=0.;
        self.stop=None;
        self.job.reset();
        if self.machine() {self.first_person=false;}
        let (_,x,z)=RUNS[self.run];
        self.event.active &= self.run==PARK && self.gear==2;
        self.drone.active &= self.run==PARK && self.gear==2 && !self.event.active;
        self.event.reset();
        self.boxes.reset(self.boxes.active && self.gear<2 && self.run==PARK);
        self.safe=if self.boxes.active {
            self.job.rival=0;
            [boxes::lane(self.offset),z]
        }else if self.event.active || self.drone.active {
            self.job.rival=0;
            [skyline::X+self.offset,skyline::START]
        }else{[x+self.offset,z]};
        if self.machine() {self.motor_start();}
        if self.gear<2 {self.drop_gear=self.gear;}
        if self.gear>=SLED {self.job.rival=0;}
        self.respawn();
        self.phase=Phase::Ready;
        self.ticks=0;
        self.falls=0;
        self.gates=0;
        self.next=0;
        self.longest=0;
        self.flight=Default::default();
        self.line=Default::default();
        self.skip_score_to=0.;
        self.points=0; self.trick=0; self.landed=0;
    }
    fn respawn(&mut self) {
        if self.gear==GUIDE {
            self.job.hazard=0.;
            if self.job.cliff.is_some_and(|edge|self.safe[1]<edge.z-clients::CHECK) {
                self.job.bypass=None;
            }
            self.job.guests=Default::default();
            self.job.trail.clear();
            self.job.distance=0.;
        }
        self.flight.recover();
        self.boxes.recover();
        self.event.riding=false;
        self.event.tow=Default::default();
        self.event.brush=None;
        self.stroke=Default::default();
        let [x,z]=self.safe;
        self.rider=Rider::new(SPORTS[if self.gear==GUIDE {0}else{self.gear.min(2)}],x,height(x,z),z);
        self.rider.yaw=guns_core::math::atan2(line(self.run,z+24.)-line(self.run,z),24.);
        if self.drone.active {self.drone.stage(&mut self.rider);}
        if self.event.active && z==skyline::START {
            self.event.reset();
            self.event.launch(&mut self.rider);
            self.rider.yaw=0.;
        }
        if self.event.active && self.offset>0. {self.event.tow.lane=tow::SECOND;}
        self.input=Input {turn:0.,lean:0.,jump:false};
        self.balance=Default::default();
        self.compression=0.;
        self.impact=0.;
        self.snow_depth=0.;
        if self.machine() {self.park_machine();}
        self.camera_yaw=self.rider.yaw;
        self.camera_pitch=self.pitch_target();
        self.stick=0.;
        self.flip=0;
        self.flip_phase=0.;
        self.switch=false;
        self.chain=0;
        self.line.lip=None;
        self.line.wind=Default::default();
        self.line.ride_out=Default::default();
        self.line.spill=None;
        self.open_slide=false;
        self.line.settle=0.;
        self.line.reach=0.;
        self.line.shifty=0.;
        self.line.miss=park::Miss::None;
        self.landed=0;
        self.tracks.clear();
        self.wake.clear();
        self.rate=0.; self.spin=0.; self.held=0; self.grab=false;
        self.air=0;
        self.phase=Phase::Riding;
    }
    fn pitch_target(&self)->f64 {
        let r=&self.rider;
        let dir=V3::from_heading(self.camera_yaw,0.);
        // Sample a long chord across the lip, never chase its instantaneous normal.
        let ahead=height(r.x+dir.x*24.,r.z+dir.z*24.);
        let behind=height(r.x-dir.x*5.,r.z-dir.z*5.);
        guns_core::math::atan2(ahead-behind,29.).clamp(-0.95,0.28)
    }
    fn flip_angle(&self)->f64 {
        let first=if self.flip.abs()==2 {guns_core::math::TAU}else{0.};
        f64::from(self.flip.signum())*(first+park::rotation(self.flip_phase))
    }
    fn read(&mut self,d:DeviceInput) {
        self.read_at(d,None);
    }

    fn read_at(&mut self,d:DeviceInput,offer:Option<bool>) {
        if d.device!=0 {self.device=Device::from_u32(d.device)}
        let press=|k,b|d.keys_pressed&k!=0 || d.pressed&b!=0;
        let axis=|plus,minus| f64::from(u8::from(d.keys&plus!=0))-f64::from(u8::from(d.keys&minus!=0));
        let tap=self.device==Device::Touch && d.pressed&button::A!=0;
        let action = !tap && press(key::SPACE|key::ENTER,button::CLICK|button::A)
            || tap && (self.phase!=Phase::Ready || d.touch[1]<0.38);
        if self.can_look() && (press(key::C,button::Y) || self.device==Device::Remote && d.pressed&button::UP!=0 && self.boxes.support.is_none() && (self.rider.grounded && self.phase==Phase::Riding || self.phase==Phase::Lift)) {self.first_person = !self.first_person;}
        if press(key::R,button::X|button::PLAY_PAUSE) {
            self.ready();
            return
        }
        match self.phase {
            Phase::Ready => {
                let prev=press(key::LEFT|key::A,button::LEFT);
                let next=press(key::RIGHT|key::D,button::RIGHT);
                if prev || next || tap && d.touch[1]>=0.38 && d.touch[0]<0. {
                    self.gear=(self.gear+if prev {NAMES.len()-1}else{1})%NAMES.len();
                    self.ready();
                }
                let up=press(key::UP|key::W,button::UP);
                if up || press(key::DOWN|key::S,button::DOWN) || tap && d.touch[1]>=0.38 && d.touch[0]>=0. {
                    // All three sports have an alternate course after Refinery.
                    if self.gear<=2 && (self.event.active || self.drone.active || self.boxes.active || self.run==PARK && !up || self.run==4 && up) {
                        if self.event.active || self.drone.active || self.boxes.active {
                            self.drone.active=false;
                            self.event.active=false;
                            self.boxes.active=false;
                            self.run=if up {PARK}else{4};
                        }else{
                            self.event.active=self.gear==2;
                            self.boxes.active=self.gear<2;
                            self.run=PARK;
                        }
                    }else{self.run=(self.run+if up {RUNS.len()-1}else{1})%RUNS.len();}
                    self.ready();
                }
                let browse=press(key::J,button::LB) || self.device==Device::Remote && press(0,button::CLICK) && d.touch[1]>0.3
                    || tap && (-0.49.. -0.27).contains(&d.touch[1]);
                if browse && (self.event.active || self.drone.active) {
                    self.drone.active= !self.drone.active;
                    self.event.active= !self.drone.active;
                    self.ready();
                }else if self.gear==GUIDE && browse {
                    self.job.slot=(self.job.slot+1)%clients::PEOPLE;
                    self.job.book();
                }else if self.gear<SLED && !self.event.active && !self.boxes.active && browse {
                    self.job.rival=(self.job.rival+1)%4;
                } else if action {self.begin();}
            }
            Phase::Riding=>{
                let choosing=self.job.offer>0;
                // A second thumb must start and finish on the same live
                // offer. A look gesture never becomes a reset or a jump.
                let mut accept=action;
                if self.device==Device::Touch && matches!(self.gear,PILOT|GUIDE) {
                    // Only the coloured action takes the tip. Leave
                    // the terms and the countdown safe to touch.
                    let on_offer=offer.unwrap_or_else(||(-0.95..= -0.07).contains(&d.touch[0]) &&
                        (d.touch[1]-0.49).abs()<=0.115);
                    if tap {accept=on_offer;}
                    if d.pressed&button::SECOND_DOWN!=0 {
                        self.job.touch_offer=if on_offer {self.job.offer}else{0};
                    }
                    if d.pressed&button::SECOND_TAP!=0 {
                        let started=std::mem::take(&mut self.job.touch_offer);
                        accept|=choosing && on_offer && started==self.job.offer;
                    }
                }
                if choosing && (accept || press(key::J,button::LB)) {self.answer(accept);}
                let action=action && !choosing;
                if self.machine() {
                    if self.gear==SLED && self.device==Device::Remote {
                        // A ring click requests a camera change. Sliding the
                        // thumb all the way up still gives full throttle.
                        let [x,y]=if (d.buttons|d.pressed)&button::UP!=0 {[0.;2]}
                            else if crate::remote::on_the_ring(&d) {d.left.map(f64::from)}
                            else {crate::remote::resting(&d)};
                        self.input.turn=x;
                        self.input.lean=y;
                    }else{
                        self.input.turn=(axis(key::RIGHT|key::D,key::LEFT|key::A)+f64::from(d.left[0])).clamp(-1.,1.);
                        self.input.lean=(axis(key::UP|key::W,key::DOWN|key::S)+f64::from(d.left[1]+d.triggers[1]-d.triggers[0])).clamp(-1.,1.);
                    }
                    if action {self.motor_action();}
                    return
                }
                let grip_y=if self.first_person {if self.stake()>0 {0.43}else{0.57}}else{-0.63};
                let selecting=self.gear<2 && !self.boxes.active && self.run==PARK && self.rider.grounded &&
                    (press(key::J,button::LB) || self.device==Device::Remote && press(0,button::DOWN)
                        || tap && d.touch[0].abs()<0.78 && (d.touch[1]-grip_y).abs()<0.06 && self.rider.z<hill::JUMPS[3]);
                if selecting {
                    self.line.grip=match self.line.grip {Grip::Standard=>Grip::Front,Grip::Front=>Grip::Back,Grip::Back=>Grip::Standard};
                }
                let action=action && !(selecting && tap);
                // A fresh push after takeoff commits to a somersault. A tuck
                // held through the lip has no effect on the rotation.
                if !self.rider.grounded && self.gear<2 && !self.boxes.slide.lost && (self.flip==0 || self.can_double()) && self.air+self.line.remaining>40 {
                    let forward=press(key::UP|key::W,button::UP) || d.left[1]>0.8 && self.stick<=0.8;
                    let backward=press(key::DOWN|key::S,button::DOWN) || d.left[1]< -0.8 && self.stick>= -0.8;
                    let push=i32::from(forward)-i32::from(backward);
                    if push!=0 && (self.flip==0 || self.flip==push) {
                        self.flip+=push;
                        self.flip_phase=0.;
                    }
                }
                self.input.turn=(axis(key::RIGHT|key::D,key::LEFT|key::A)+f64::from(d.left[0])).clamp(-1.,1.);
                self.input.lean=(axis(key::UP|key::W,key::DOWN|key::S)+f64::from(d.left[1]+d.triggers[1]-d.triggers[0])).clamp(-1.,1.);
                self.stick=d.left[1];
                self.grab=if self.device==Device::Touch { !self.rider.grounded && (self.grab || tap) }
                    else {d.keys&key::SPACE!=0 || d.buttons&(button::A|button::CLICK)!=0};
                self.input.jump|=action && (self.rider.grounded || self.gear==2);
            }
            // Never skip a rival's clock or cancel a judged slide with a tap.
            Phase::Down(_) if self.drone.active=>if action {self.ready();},
            Phase::Finish if self.drone.active=>if action {self.ready();},
            Phase::Down(_)=>if action && self.job.opponent.is_none() && self.line.spill.is_none() {self.respawn()},
            Phase::Finish if self.awaiting_result()=>{},
            Phase::Finish if self.event.active && (press(key::J,button::LB)
                || self.device==Device::Remote && press(0,button::UP)
                || tap && (0.47..=0.78).contains(&d.touch[1]) && d.touch[0]>0.)=>{
                if self.event.wave==0 {self.event.wave=1;}
            }
            Phase::Finish=>if self.gear==GUIDE && (press(key::J,button::LB) || self.device==Device::Remote && press(0,button::UP) || tap && d.touch[1]> -0.5) {
                self.rate_client();
            }else if action {if self.job.failed {self.ready();}else if self.machine() {self.unload();}else{self.ride_lift(0.);}},
            Phase::Lift=>{
                self.input.turn=(axis(key::RIGHT|key::D,key::LEFT|key::A)+f64::from(d.left[0])).clamp(-1.,1.);
                if action {self.ready()}
            }
        }
    }
    fn tick(&mut self,storm:bool) {
        self.wake.advance();
        if !advances(!self.away, self.phase == Phase::Lift) { return; }
        if self.event.active && self.phase==Phase::Finish {
            self.event.celebration=(self.event.celebration+1).min(600);
            self.event.wave=match self.event.wave {0|395.. =>0,n=>n+1};
        }
        self.event.applause=(self.event.applause-DT*0.16).max(0.);
        self.motor.landing.impact*=0.95;
        let riding=self.phase==Phase::Riding;
        // The race clock can be waiting for a rival, even on a park
        // line. Never fast-forward the player's stop with their time.
        if self.phase==Phase::Finish {
            self.runout(storm);
            if matches!(self.gear,PILOT|HELI) && !self.job.failed {
                let pad=&mut self.motor.landing;
                pad.parked=pad.parked.saturating_add(1);
            }
            if self.gear==GUIDE && self.job.failed {
                self.job.guests[0].slide(&mut self.wake,storm);
            }
        }
        if self.awaiting_result() {
            self.line.ride_out.advance();
            // Resolve the final landing or gate penalties if we beat the local
            // down the mountain. The player's clock remains at the line.
            for _ in 0..16 {
                self.advance_opponent(storm);
                if !self.awaiting_result() {self.settle();break}
            }
            return
        }
        if riding || matches!(self.phase,Phase::Down(_)) {self.advance_opponent(storm);}
        if self.phase==Phase::Finish && self.job.opponent.is_some() {
            // A judged park run plays out at normal speed. Fast-forward
            // only an unfinished chase, never a rival's braking turn.
            let steps=if self.freestyle() {1}else{8};
            for _ in 0..steps {
                self.advance_opponent(storm);
                if self.job.opponent.as_ref().is_some_and(|p|p.phase==Phase::Finish) {break}
            }
        }
        // During the cutaway the guide cannot finish first or respawn
        // over the guest. Settle the job only when the skier hits the snow.
        if riding && self.gear==GUIDE && self.job.hazard>0. {
            self.ticks+=1;
            self.follow_guests();
            if self.job.failed {
                let skier=self.job.guests[0].rider.as_ref().unwrap();
                self.wake.contact(skier,0.,hill::depth(skier.x,skier.z,storm),1.,storm);
                self.settle();
            }
            return
        }
        self.step(storm);
        // Only the two live views need landing instruments. Locals use step directly.
        if riding && self.gear==2 && !self.drone.active {self.flight.predict(&self.rider,self.input,self.air_at_tick(storm),&self.motor,self.event.next);}
        if riding {
            if matches!(self.gear,PILOT|GUIDE) {self.clients();}
            if self.phase==Phase::Finish && !self.awaiting_result() {self.settle();}
        }
    }
    fn air_at_tick(&self,storm:bool)->breeze::Air {
        breeze::Air{ticks:self.ticks,storm,skyline:self.event.active}
    }
    fn ride_wire(&mut self,section:breeze::Section) {
        self.input.jump=false;
        self.air=0;
        self.flight.record(&self.rider);
        self.flight.transfer(&self.rider,&self.event);
        self.flight.sail.advance(&self.rider,section,0.);
    }
    fn step(&mut self,storm:bool) {
        self.line.ride_out.advance();
        if self.phase==Phase::Riding && self.machine() {return self.drive_machine(storm)}
        match self.phase {
            Phase::Riding if self.drone.active=>self.fly_drone(storm),
            Phase::Down(n) if self.drone.active=>self.drone_stop(n,storm),
            Phase::Down(n)=>self.slide(n,storm),
            Phase::Lift=>{
                self.look=(self.look+self.input.turn*DT*1.32).clamp(-2.85,2.85);
                self.ride_lift(self.lift+DT/lift::rope(LIFT[self.run]).seconds);
            }
            Phase::Riding=>{
                self.ticks+=1;
                use guns_core::math::{lag,wrap_pi};
                self.camera_yaw+=wrap_pi(self.rider.yaw-self.camera_yaw)*lag(DT,0.115);
                if self.ticks.is_multiple_of(4) {
                    self.camera_pitch+=(self.pitch_target()-self.camera_pitch)*lag(4.*DT,0.23);
                }
                self.balance.step(&self.rider,self.compression);
                self.compression*=0.943;
                self.impact*=0.89;
                self.line.settle*=0.92;
                let air=self.air_at_tick(storm);
                let park_run=self.run==PARK && self.gear<2 && !self.boxes.active;
                if self.boxes.active {
                    self.boxes.relax();
                    if self.boxes.support.is_some() {return self.slide_box(storm)}
                }
                let r=&mut self.rider;
                let mut input=self.input;
                let end=ENDS[self.run];
                self.landed=self.landed.saturating_sub(1);
                if park_run && r.grounded {self.line.wind.on_snow(r,&mut input);}
                // A balance correction held over the coping is not a
                // request to spin or reach for a grab during a slip.
                if self.boxes.slide.lost {input=Input::default();}
                else if !r.grounded && self.gear<2 {
                    park::rotate(&mut self.spin,&mut self.rate,input.turn);
                    let reaching=self.line.reach_for(&mut self.flip_phase,self.grab,self.air,self.flip!=0);
                    if reaching {self.held+=1;}
                    else if self.held<self.line.grip.ticks() {self.held=0;}
                    input.turn=0.;
                }
                if self.gear==2 {self.flight.controls(r,&mut input,end);}
                if self.gear<2 || self.gear==GUIDE {self.stroke.step(r,input,|x,z|surface(x,z,storm));}
                let initial=*r;
                let section=if self.gear==2 {air.section(r,&self.flight.sail)}else{breeze::Section::default()};
                let wind=section.mean;
                if self.gear==2 {self.flight.wind=wind;}
                if self.event.active {
                    self.event.wind=wind;
                    let attached=self.event.riding;
                    if self.event.grind(r,input) {return self.ride_wire(section)}
                    if attached {input.jump=false;}
                    if (skyline::OFF..1600.).contains(&r.z) && r.grounded {input.jump=r.canopy_requested();}
                }
                let before=r.z;
                let tilled=self.motor.groomed.iter().rev().any(|(a,_)|(a.z-r.z).abs()<2.6 && (a.x-r.x).abs()<2.6);
                r.step(input,|x,z|{
                    let mut snow=if self.boxes.active && !initial.grounded && !self.boxes.slide.lost {
                        boxes::floor(x,z,storm,initial.y)
                    }else{surface(x,z,storm)};
                    if self.gear==2 {snow.wind=wind;}
                    if tilled {snow.powder=0.;}
                    snow
                });
                if self.gear==2 {
                    if self.event.active {
                        self.event.trim(&initial,r,input);
                        self.event.cross(&initial,r,self.ticks,&self.flight.sail);
                        if let Some(b)=self.event.brush.filter(|b|b.tick==self.ticks && b.cloth) {
                            self.flight.sail.brush(b.side,b.force);
                        }
                    }
                    // A part-tick tow contact is not a snow landing.
                    if self.event.riding {return self.ride_wire(section)}
                    self.flight.sail.advance(r,section,self.flight.pull);
                    self.flight.record(r);
                    self.flight.transfer(r,&self.event);
                }
                self.snow_depth=if tilled {0.}else{hill::depth(r.x,r.z,storm)};
                if park_run {
                    if initial.grounded && !r.grounded {self.rate=self.line.wind.launch();}
                    self.line.cross(r.x,before,r.z);
                    // The slope normal can launch the rider on the next step.
                    // Rolling through the lip must not bank a score for a later hop.
                    if self.air==0 && r.grounded && self.line.lip.is_some_and(|i|r.z>hill::JUMPS[i]+0.8) {
                        self.line.lip=None;
                    }
                }
                if self.boxes.active && !self.boxes.slide.lost {self.boxes.arrive(&initial,r);}
                if r.grounded && self.air>0 {
                    let halves=park::halves(self.spin);
                    let miss=park::judge(self.spin+park::drift(r,self.spin),self.flip,self.flip_phase,r.fallen);
                    if self.air>25 || miss!=park::Miss::Spin {
                        self.line.miss=miss;
                        r.fallen=miss!=park::Miss::None;
                    }
                    self.compression=athlete::landing(r);
                    self.impact=self.compression;
                    if !r.fallen {self.longest=self.longest.max(self.air);}
                    if self.gear<2 && (self.air>25 || self.boxes.pending.is_some()) {
                        self.landed=0;
                        self.last=Trick {spin:halves,flips:self.flip,grip:self.line.grip,grab:self.held>=self.line.grip.ticks(),switch:self.switch};
                        if !r.fallen {self.switch^=halves%2!=0;}
                        let scored=if self.boxes.active {
                            if self.boxes.support.is_none() || r.fallen {self.boxes.bank(r,self.last)}
                            else {self.boxes.link(self.last);None}
                        }else if park_run {
                            self.line.record(self.last,&mut self.chain)
                        }else if !r.fallen && r.z>self.skip_score_to {
                            self.skip_score_to=r.z+8.;
                            Some(self.last.score())
                        }else{None};
                        if let Some(points)=scored {
                            self.trick=points;
                            self.points+=points;
                            self.landed=if self.boxes.active && points==0 {0}else{210};
                        }
                    }else if park_run {self.line.lip=None;}
                    if r.fallen && self.gear<2 {
                        let yaw=self.spin+self.line.settle+if self.switch {guns_core::math::PI}else{0.};
                        let side=slide::fall_side(r,self.spin,self.offset);
                        self.line.catch=athlete::Catch{side,yaw:guns_core::math::wrap_pi(yaw),rate:self.rate,
                            pitch:athlete::Catch::residual(self.flip,park::rotation(self.flip_phase)),ticks:0};
                    }
                    self.line.reach=0.;
                    self.line.shifty=0.;
                    self.line.settle=if !r.fallen && self.gear<2 {park::error(self.spin)}else{0.};
                    self.line.ride_out=if !r.fallen && self.gear<2 {
                        park::RideOut::land(self.flip,self.flip_phase)
                    }else{Default::default()};
                    self.flip=0;
                    self.flip_phase=0.;
                    self.spin=0.; self.rate=0.; self.held=0;
                }
                let hit=if self.air>0 && r.grounded {self.impact}else{0.};
                if !self.boxes.active {
                    self.wake.glide.step(r,self.offset>0.,self.switch,input.lean);
                    self.wake.glide.load=self.balance.pose[0];
                }
                if self.boxes.support.is_none() {self.wake.contact(r,input.lean,self.snow_depth,hit,storm);}
                self.input.jump=false;
                if r.grounded && self.device==Device::Touch {self.grab=false;}
                if r.fallen || r.x < -730. || r.x>1250. || r.z < -60. || r.z>if self.gear==2 {2540.}else{2440.} ||
                    (r.grounded && (r.x-line(self.run,r.z)).abs()>190.) {
                    if r.fallen && self.gear<2 && self.air==0 {
                        self.line.miss=park::Miss::Impact;
                        let side=slide::fall_side(r,0.,self.offset);
                        self.line.catch=athlete::Catch{side,yaw:if self.switch {guns_core::math::PI}else{0.},..Default::default()};
                    }
                    self.open_slide=self.open_landing();
                    self.switch=false;
                    if self.boxes.active {self.boxes.recover();}
                    self.falls+=1; self.ticks+=144;
                    self.phase=Phase::Down(144);
                    return
                }
                if r.grounded {
                    self.air=0;
                    let clear=!self.boxes.active || !(0..4).any(|i|(boxes::start(i)-14.0..boxes::end(i)+3.).contains(&r.z));
                    if clear && r.z>self.safe[1]+60. && (r.x-line(self.run,r.z)).abs()<48. && r.z<end-35. {
                        let x=if self.boxes.active {boxes::lane(self.offset)}else{line(self.run,r.z)+self.offset};
                        self.safe=[x,r.z];
                    }
                } else {
                    self.air+=1;
                    // The guide still needs a launch and a landing plane.
                    // Only free riders can bank a trick or change stance.
                    if self.gear<2 || self.gear==GUIDE {
                        if self.air==1 && self.gear<2 {
                            self.line.switch_entry=self.switch;
                            self.line.ride_out=Default::default();
                        }
                        self.line.flight(r,input.lean,storm,self.air,&initial,self.boxes.active && !self.boxes.slide.lost);
                    }
                }
                if self.gear<2 {
                    let left=if r.grounded {0}else{self.line.remaining};
                    self.line.wind.follow(self.gear==1,self.switch,self.rate,self.spin,left,self.line.reach);
                }
                let [x,z]=gate(self.run,self.next);
                if r.z>=z && z<end && self.run!=PARK {
                    self.next+=1;
                    let hit=(r.x-x).abs()<course::HALF_GATE && r.grounded;
                    if hit {self.gates+=1;}
                    self.stroke.gate=Some((self.ticks,hit));
                }
                if r.z>=end && r.grounded && (self.gear!=2 || self.flight.settled(r)) {
                    self.phase=Phase::Finish;
                    if self.gear<2 {self.stop=Some(runout::Stop::new(r,self.input.turn,self.offset));}
                    if self.boxes.active {
                        self.boxes.best[self.gear]=self.boxes.best[self.gear].max(self.points);
                        return
                    }
                    if self.run==PARK && self.gear<2 {self.high[self.gear]=self.high[self.gear].max(self.points);}
                    if self.event.active {
                        self.points=self.event.finish(self.flight.touchdown,self.falls);
                        return
                    }
                    let best=&mut self.best[self.gear.min(2)][self.run];
                    if *best==0 || self.ticks<*best {*best=self.ticks;}
                }
                if self.gear<2 && self.next>self.job.splits.len() {
                    self.job.splits.push(self.race_time());
                }
            }
            _=>{}
        }
    }
}

impl Resort {
    /// The other rider may already be moving when this rider is still picking gear.
    pub(crate) fn bindings(&self, seat: usize, device: Device) -> &'static [(&'static str, &'static str)] {
        let rider = self.seats.get(seat).unwrap_or(&self.seats[0]);
        let ready = rider.phase == Phase::Ready;
        match device {
            Device::Pad if ready => &[("D-PAD", "GEAR AND RUN"), ("Ⓐ", "START"), ("Ⓑ", "LEAVE"), ("MENU", "PAUSE")],
            Device::Pad if rider.phase == Phase::Riding && rider.gear < 2 => &[
                ("LEFT STICK", "TURN AND LEAN"), ("RT / LT", "TUCK / BRAKE"), ("Ⓐ", "JUMP OR GRAB"),
                ("Ⓨ", "CAMERA"), ("Ⓧ", "PICK GEAR"), ("Ⓑ", "LEAVE"), ("MENU", "PAUSE"),
            ],
            Device::Pad if rider.phase == Phase::Riding => &[
                ("LEFT STICK", "TURN AND LEAN"), ("Ⓐ", "ACTION"), ("Ⓧ", "PICK GEAR"), ("Ⓑ", "LEAVE"), ("MENU", "PAUSE"),
            ],
            Device::Pad => &[("Ⓐ", "CONTINUE"), ("Ⓧ", "PICK GEAR"), ("Ⓑ", "LEAVE"), ("MENU", "PAUSE")],
            Device::Remote if ready => &[("RING", "GEAR AND RUN"), ("MIDDLE", "START"), ("PLAY / PAUSE", "LEAVE"), ("BACK", "PAUSE")],
            Device::Remote => &[("RING", "STEER"), ("MIDDLE", "ACTION"), ("PLAY / PAUSE", "PICK GEAR"), ("BACK", "PAUSE")],
            Device::Touch => &[("TAP", "CHOOSE OR RIDE")],
            _ if ready => &[("ARROWS", "GEAR AND RUN"), ("SPACE", "START"), ("TAB", "LEAVE"), ("ESC", "PAUSE")],
            _ => &[("ARROWS", "TURN AND LEAN"), ("SPACE", "ACTION"), ("R", "PICK GEAR"), ("TAB", "LEAVE"), ("ESC", "PAUSE")],
        }
    }

    pub(super) fn new(land:&dyn Land,choice:usize)->Self {
        let seats=[-1.6,1.6].map(|offset| {
            if choice!=3 {return Seat::new(choice,offset)}
            let mut seat=Seat::new(1,offset);
            seat.run=PARK;
            seat.ready();
            seat
        });
        Self {traffic:Default::default(),linked:false,seats,terrain:Arc::new(hill::mountain(land)),ticks:0,storm:false}
    }
    #[cfg(test)]
    pub(crate) fn select_charter(&mut self) {
        for s in &mut self.seats {
            s.gear=PILOT;
            s.run=PARK;
            s.drop_gear=0; // Pack skis for the included run.
            s.ready();
        }
    }
    pub(crate) fn ride_buttons(&self)->crate::Buttons {
        use crate::Buttons;
        let s=&self.seats[0];
        if s.phase!=Phase::Riding {return Buttons::None}
        match s.gear {PILOT=>Buttons::Height,HELI=>Buttons::None,_=>Buttons::Speed}
    }
    pub(super) fn keep_rider(&mut self, seat: usize) {
        self.seats.swap(0, seat);
        // Reset the vacant rider without minting a new balance on every rejoin.
        let wallet = self.seats[1].job.wallet;
        self.seats[1] = Seat::new(self.seats[0].gear, -self.seats[0].offset);
        self.seats[1].job.wallet = wallet;
    }

    pub(crate) fn feedback(&self,seat:usize)->[f32;2] {
        let s=&self.seats[seat];
        if s.away { return [0.; 2]; }
        if s.gear==GUIDE && s.job.hazard>0. {
            // The guide is waiting at the lip. Don't keep vibrating at
            // their last edge load while looking at the airborne client.
            let hit=s.job.guests[0].impact();
            return [0.58*hit,hit]
        }
        let speed=(s.rider.speed()/26.).min(1.) as f32;
        match s.phase {
            Phase::Riding if s.drone.active && !s.drone.landed=>[0.19*s.drone.power as f32,s.impact.max(s.drone.power*0.2) as f32],
            Phase::Riding if s.gear==SLED=>[speed,s.motor.saddle.pulse as f32],
            Phase::Riding if s.boxes.on_deck(&s.rider)=>[speed,(0.22+0.38*speed+0.36*s.boxes.seam as f32).min(1.)],
            Phase::Riding if s.event.riding=>[speed,(0.16+0.32*speed+0.5*s.event.tow.pulse as f32).min(1.)],
            Phase::Riding=>{
                let snow=if s.rider.grounded {
                    let gain=if s.gear<2 {edge::pressure(&s.rider).gain as f32}else{1.};
                    let slip=spray::skid(&s.rider) as f32;
                    let bite=s.rider.edge.abs() as f32;
                    (speed*gain*(0.24+0.76*bite.max(slip))).min(1.).max(s.impact as f32)
                }else if s.gear==2 {s.flight.harness.pulse as f32}else{0.};
                [speed,snow.max(s.event.pulse(s.ticks).max(s.event.tow.pulse) as f32)]
            }
            Phase::Finish if let Some(stop)=&s.stop=>[speed,(speed*1.8).min(1.)*stop.pose[1] as f32],
            Phase::Down(t) if t>126=>[speed,0.94],
            Phase::Down(t) if s.on_runout()=>{
                let drag=(s.rider.speed() as f32/22.).min(1.);
                [speed*0.68,drag*(0.18+0.37*t as f32/126.)]
            }
            Phase::Lift=>[0.19,0.],
            _=>[0.;2],
        }
    }
    pub(super) fn tick(&mut self,seats:usize) {
        self.ticks+=1;
        if seats==2 {
            let [a,b]=&mut self.seats;
            // Once paired, hold separate lines through the bends until
            // each driver parks, even if the other gets there first.
            if a.gear==SLED && b.gear==SLED && a.run==b.run && a.phase==Phase::Riding && b.phase==Phase::Riding {
                a.motor.saddle.lane= -2.9;
                b.motor.saddle.lane=2.9;
            }
            if a.phase==Phase::Lift && b.phase==Phase::Lift && LIFT[a.run]==LIFT[b.run] {
                let gap=(a.lift-b.lift).abs()*lift::rope(LIFT[a.run]).length;
                if gap>0. && gap<12. {
                    let t=a.lift.max(b.lift);
                    a.ride_lift(t);b.ride_lift(t);
                }
            }
        }
        for seat in &mut self.seats[..seats] {seat.tick(self.storm)}
        self.traffic.tick(&self.seats[..seats],self.storm);
    }
}

impl Wheels {
    /// Selected equipment, position and active camera on each run for the simulator journey.
    #[cfg(all(target_os = "tvos", target_abi = "sim"))]
    pub fn resort_progress(&self) -> Option<[(u32, f64, bool, f64); 2]> {
        let snow = self.winter.as_ref()?;
        Some(snow.seats.each_ref().map(|s| (s.gear as u32 + 1, s.rider.z, s.helmet(), s.rider.wing)))
    }

    #[cfg(test)]
    fn read_snow(&mut self,party:&[Option<DeviceInput>;PLACES])->Vec<Order> {
        self.read_snow_at(party,1920.,None)
    }

    pub(super) fn read_snow_at(&mut self,party:&[Option<DeviceInput>;PLACES],wide:f32,
        screen:Option<crate::Glass>)->Vec<Order> {
        let seats=self.panes();
        let snow=self.winter.as_mut().unwrap();
        for (i,d) in party[..seats].iter().enumerate() {
            let seat = &mut snow.seats[i];
            seat.away = d.is_none();
            seat.releasing = self.world.as_ref().is_some_and(|w| w.pads[i] == crate::couch::LocalPad::Held);
            let Some(d) = *d else {
                seat.input = Input { turn: 0., lean: 0., jump: false };
                seat.grab = false;
                seat.stick = 0.;
                continue;
            };
            if d.pressed&button::MENU!=0 || d.keys_pressed&key::ESCAPE!=0 {return vec![Order::Pause]}
            let phone=screen.filter(|_|seats==1 && d.device==Device::Touch as u32);
            let d=if let Some(g)=phone {
                page::tap(seat,wide,g,d)
            }else{d};
            let glass=phone.is_none() && Device::from_u32(d.device)==Device::Touch && d.touching==0 && d.pressed&button::A!=0;
            let ready=snow.seats[i].phase==Phase::Ready;
            if glass && d.touch[1]>0.81 && !ready {
                let seat=&mut snow.seats[i];
                if d.touch[0]< -0.52 && seat.can_look() && seat.phase==Phase::Riding {
                    seat.first_person = !seat.first_person;
                }else{seat.ready();}
                continue
            }
            if d.keys_pressed&key::TAB!=0 || d.device==Device::Remote as u32 && d.pressed&button::PLAY_PAUSE!=0 && snow.seats[i].phase==Phase::Ready || d.pressed&button::B!=0 ||
                glass && d.touch[1]>0.81 {
                self.winter=None;
                self.rest();
                return vec![]
            }
            if i==0 && (d.keys_pressed&key::T!=0 || d.pressed&button::RB!=0) {snow.storm = !snow.storm}
            if let Some(g)=phone {snow.seats[i].read_at(d,Some(page::offered(wide,g,&d)));}
            else{snow.seats[i].read(d);}
        }
        vec![]
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod slide_tests;

#[cfg(test)]
mod grandstand_tests;

#[cfg(not(target_arch="wasm32"))]
impl Wheels {
    /// Follow the same lines as the locals for the picture tour. The caller
    /// supplies the recorded powered flight and advances the normal clock.
    pub fn winter_tour(&mut self,keys:u32,pressed:u32)->&'static str {
        let n=self.panes();
        let seats=&mut self.winter.as_mut().unwrap().seats[..n];
        for s in &mut *seats {
            if s.phase!=Phase::Riding {continue}
            match s.gear {
                SLED|GROOM|CAT=>{
                    if s.gear==GROOM && !s.motor.tool {s.motor_action();}
                    s.input.lean=if s.gear==CAT && s.in_bay() {-1.}else{1.};
                }
                PILOT=>s.input.lean=if s.motor.flight>=motor::FINAL && !s.motor.landing.manual {0.5}else{0.},
                HELI=>{},
                2 if s.event.active=>{
                    s.input.lean=if s.ticks<11955 {1.}else{0.};
                    s.input.jump=s.ticks==16935;
                }
                2 if s.drone.active=>s.read(DeviceInput{keys,keys_pressed:pressed,..Default::default()}),
                2=>s.input=s.flight.pilot(&s.rider,s.run,2,s.offset.signum()*9.),
                _ if s.freestyle()=>s.grab= !s.rider.grounded,
                _=>s.race_input(2),
            }
        }
        let s=&seats[0];
        match s.phase {
            Phase::Finish if seats.iter().all(|p|p.phase==Phase::Finish && !p.awaiting_result())=>"finish",
            Phase::Down(_)=>"down",
            Phase::Lift=>"lift",
            Phase::Riding if s.job.offer>0=>"offer",
            Phase::Riding if s.gear==PILOT && s.motor.flight>=motor::FINAL=>"pad",
            Phase::Riding if s.motor.dwell>0=>"doors",
            Phase::Riding if s.event.riding=>"cable",
            Phase::Riding if s.gear==0 && s.next==2=>"split",
            Phase::Riding if s.freestyle() && s.air>42=>"trick",
            Phase::Riding if s.landed>120=>"landed",
            Phase::Riding if s.gear==2 && !s.rider.grounded && s.rider.z>ENDS[s.run]=>"approach",
            _=>"ride",
        }
    }
}
