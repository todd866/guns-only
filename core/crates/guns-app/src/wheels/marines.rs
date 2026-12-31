//! Robot Marines. One tracked hull, two independently controlled stations.
use super::*;
use crate::couch::LocalPad;
use guns_core::math::{PI, approach};
use guns_flight::car::makes::MORAINE;
use guns_render::overlay::{Overlay, HEIGHT};

pub(super) const X: f64 = -44_000.;
pub(super) const BEACH: f64 = -11_665.;
const FLAGS: [f64;3] = [85.,245.,435.];
const ALLY: [f32;3] = [0.075,0.26,0.28];
const RED: [f32;3] = [0.55,0.075,0.025];

fn ground(land:&dyn Land,x:f64,z:f64) -> V3 { v3(x,land.height(x,z),z) }
fn facing(yaw:f64,pitch:f64) -> Quat { Quat::from_heading_pitch_bank(yaw,pitch,0.) }

// Mirrors core/lean/Marines.lean. A reserved seat is distinct from a live input.
fn gunner(pair:bool,connected:bool) -> usize { usize::from(pair && connected) }
fn remote_fire(separate:bool,buttons:u32) -> bool {
    buttons & (if separate { button::CLICK } else { button::UP }) != 0
}
fn secure(stage:usize,alive:bool,clear:bool,arrived:bool) -> usize {
    stage+usize::from(stage<FLAGS.len() && alive && clear && arrived)
}

struct Bot {
    at: V3,
    home: V3,
    air: bool,
    hp: u8,
    fire: f64,
    flash: f64,
}

impl Bot {
    fn centre(&self) -> V3 { self.at + V3::UP * if self.air { 0. } else { 1.6 } }
}

struct Pulse { pos: V3, velocity: V3, ours: bool, left: f64 }
struct Burst { at: V3, age: f64, big: bool }

pub(super) struct Landing {
    pub(super) pair: bool,
    yaw: f64,
    pitch: f64,
    aim: [f64;2],
    operator: usize,
    devices: [Option<Device>;2],
    pub(super) pads: [LocalPad;2],
    assist: bool,
    trigger: bool,
    tap: bool,
    cool: f64,
    shield: f64,
    hit: f64,
    wave: usize,
    bots: Vec<Bot>,
    shots: Vec<Pulse>,
    bursts: Vec<Burst>,
    friends: [V3;4],
    town: Vec<Body>,
    manual: f64,
}

fn body(shape:Shape,at:V3,turn:Quat,tint:[f32;3]) -> Body {
    Body { shape,at,turn,tint,scale:1.,pose:[0.;4],vel:V3::ZERO }
}

impl Wheels {
    pub fn landing(land:&dyn Land,pair:bool) -> Self {
        // Use the truck's audio and suspension camera adapter. Physics and
        // geometry both belong to the tracked hull.
        let mut w = Self::at(Which::Truck,[X,BEACH],PI,land);
        w.car = Car::new(&MORAINE,[X,BEACH],PI,land.height(X,BEACH)+0.05);
        w.before = Pose::of(&w.car);
        w.now = w.before;
        w.shown = w.before;
        let mut town = vec![body(Shape::Lander,v3(X,0.,BEACH+10.),facing(PI,0.),ALLY)];
        w.parked.push(Solid { half:[4.,2.],top:5.,..Solid::post([X,BEACH+16.],2.) });
        for side in [-1.,1.] {
            w.parked.push(Solid { half:[0.35,7.5],top:2.5,..Solid::post([X+side*3.7,BEACH+10.],0.35) });
        }
        for row in 0..6 {
            for side in [-1.,1.] {
                let x = X + side*(17.+(row%2) as f64*5.);
                let z = BEACH-355.-row as f64*21.;
                let at = ground(land,x,z);
                let kind = if row%3==0 { Shape::ShopOuter } else { Shape::HouseOuter };
                town.push(body(kind,at,facing(-side*PI/2.,0.),[0.44,0.36,0.24]));
                w.parked.push(Solid { half:[4.,5.],top:at.y+6.,..Solid::post([x,z],4.) });
            }
        }
        let mut m = Landing {
            devices:[Some(Device::None);2],pads:[LocalPad::Ready;2],pair,yaw:PI,pitch:0.,aim:[0.;2],operator:usize::from(pair),assist:false,trigger:false,tap:false,cool:0.,shield:1.,hit:0.,wave:0,
            bots:Vec::new(),shots:Vec::new(),bursts:Vec::new(),manual:0.,town,
            friends:[-6.,-4.,4.,6.].map(|dx|ground(land,X+dx,BEACH+2.)),
        };
        m.deploy(land);
        w.marines = Some(Box::new(m));
        w
    }

    pub(crate) fn settlement(&self) -> Option<([f64;2],[f64;2])> {
        self.marines.as_ref().map(|_|([X,BEACH-403.],[32.,92.]))
    }

    pub fn landing_stage(&self) -> Option<usize> { self.marines.as_ref().map(|m|m.wave) }

    /// Two ordinary pads for a reproducible silent trip from the base through town.
    pub fn landing_pads(&self,step:u32) -> [guns_core::Held;2] {
        let pad = DeviceInput { device:Device::Pad as u32,pads:2,..Default::default() };
        let mut inputs = [pad;2];
        if let Some(m) = &self.marines {
            // Release both pads after accepting the invitation before driving.
            if step > 24 && !m.done() {
                let d = BEACH-FLAGS[m.wave]-self.car.pos.z;
                let turn = wrap_pi(v3(X-self.car.pos.x,0.,-24.).heading()-self.car.att.forward().heading());
                let target = if d > -35. && m.bots.iter().any(|b| b.hp>0) { 0. } else { 11. };
                let gas = ((target-self.car.speed())*0.5).clamp(-1.,1.) as f32;
                inputs[0].left[0] = (turn*1.8).clamp(-1.,1.) as f32;
                inputs[0].triggers = [(-gas).max(0.),gas.max(0.)];
                inputs[1].triggers = [1.,1.];
            }
        } else {
            let (seat,key) = match step {
                0 => (0,button::L3), 3 => (1,button::A), 12 => (0,button::LB|button::Y),
                22 => (1,button::A), _ => (0,0)
            };
            inputs[seat].pressed = key;
            inputs[seat].buttons = key;
        }
        [0,1].map(|i|guns_core::Held { id:i as u32+1,model:i as u32+3,input:inputs[i] })
    }

    pub(super) fn read_tank(&mut self,party:&[Option<DeviceInput>;PLACES],land:&dyn Land) -> Vec<Order> {
        let m = self.marines.as_mut().unwrap();
        if party.iter().take(2).flatten().any(|i| i.pressed & button::MENU != 0 || i.keys_pressed & key::ESCAPE != 0) {
            self.rest();
            return vec![Order::Pause];
        }
        m.devices = [0,1].map(|i|party[i].map(|hand|Device::from_u32(hand.device)));
        let mut driver = party[0].unwrap_or_default();
        if m.done() && party.iter().take(2).flatten().any(|i|
            i.pressed & (button::A|button::CLICK) != 0 || i.keys_pressed & key::ENTER != 0) {
            *self = Self::landing(land,m.pair);
            return Vec::new();
        }
        let seat = gunner(m.pair,party[1].is_some());
        if m.operator != seat {
            m.rest();
            m.operator=seat;
        }
        let gun = party[seat].unwrap_or_default();
        self.device = Device::from_u32(driver.device);
        let separate = seat==1;
        if !separate {
            let aim_keys = key::SPACE|key::LEFT|key::RIGHT|key::UP|key::DOWN;
            driver.keys &= !aim_keys;
            driver.keys_pressed &= !aim_keys;
            driver.buttons &= !button::RB;
            driver.pressed &= !button::RB;
        }
        self.hands.read_car(&driver);
        let fire = |buttons| if gun.device == Device::Remote as u32 {
            remote_fire(separate,buttons)
        } else {
            buttons & (button::RB | button::CLICK | if separate { button::A } else { 0 }) != 0
        };
        m.assist = separate && (gun.triggers[0]>0.25 || gun.device==Device::Remote as u32);
        m.trigger = fire(gun.buttons) || gun.keys & key::SPACE != 0 || (separate && gun.triggers[1]>0.2);
        m.tap |= fire(gun.pressed) || gun.keys_pressed & key::SPACE != 0;
        let axis = |a,b| f64::from(u8::from(gun.keys&a!=0))-f64::from(u8::from(gun.keys&b!=0));
        let stick = if separate && gun.right.iter().all(|x|x.abs()<0.12) { gun.left } else { gun.right };
        let dead = |x:f32| f64::from(x.signum()*((x.abs()-0.12)/0.88).max(0.));
        m.aim = [dead(stick[0])+axis(key::RIGHT,key::LEFT),dead(stick[1])+axis(key::UP,key::DOWN)];
        Vec::new()
    }

    pub(super) fn tank_tick(&mut self,land:&dyn Land,country:Option<&dyn Country>,others:&[Solid]) {
        if self.marines.as_ref().unwrap().done() { return; }
        let pedals = self.hands.pedals(self.car.speed());
        self.go(&pedals,land,country,others);
        let m = self.marines.as_mut().unwrap();
        for bot in &m.bots {
            if !bot.air {
                run_into(&mut self.car,&Solid { half:[1.65,3.2],top:bot.at.y+2.6,
                    heading:0.,..Solid::post([bot.at.x,bot.at.z],1.65) });
            }
        }
        self.now = Pose::of(&self.car);
        m.step(&self.car,self.time,land,&self.parked);
    }
}

impl Landing {
    fn done(&self) -> bool { self.wave == FLAGS.len() || self.shield<=0. }
    pub(super) fn rest(&mut self) { self.assist=false; self.trigger=false; self.tap=false; self.aim=[0.;2]; }

    fn deploy(&mut self,land:&dyn Land) {
        self.bots.clear();
        let Some(&gate) = FLAGS.get(self.wave) else { return };
        for (i,dx) in [-7.,9.,7.,-10.].into_iter().take(2+self.wave).enumerate() {
            let air = i%2==1;
            let home = ground(land,X+dx,BEACH-gate-14.*i as f64);
            self.bots.push(Bot { home,at:home+V3::UP*if air { 10. } else { 0. },air,
                hp:if air { 1 } else { 3 },fire:4.+i as f64*1.6,flash:0. });
        }
    }

    fn step(&mut self,car:&Car,time:f64,land:&dyn Land,cover:&[Solid]) {
        let pivot = car.place(0.,2.1,0.);
        self.cool = (self.cool-DT).max(0.);
        self.hit = (self.hit-DT).max(0.);
        for b in &mut self.bursts { b.age+=DT; }
        self.bursts.retain(|b|b.age<1.25);
        for (i,b) in self.bots.iter_mut().enumerate() {
            if b.hp==0 { continue; }
            b.flash = (b.flash-DT).max(0.);
            let (s,c) = sin_cos(time*0.65+i as f64);
            let x = b.home.x+s*if b.air { 7. } else { 2.5 };
            let z = b.home.z+c*if b.air { 6. } else { 3. };
            b.at = ground(land,x,z)+V3::UP*if b.air { 11.+c*2. } else { 0. };
            let delta = pivot-b.centre();
            if delta.length()<135. {
                b.fire-=DT;
                if b.fire<=0. {
                    b.fire = if b.air { 5. } else { 6.5 };
                    self.shots.push(Pulse { pos:b.centre(),velocity:delta.unit()*36.,ours:false,left:4. });
                }
            }
        }
        let forward = facing(self.yaw,self.pitch).forward();
        let manual = self.aim.iter().any(|x| x.abs()>0.01);
        if manual {
            self.manual = 1.4;
            self.yaw = wrap_pi(self.yaw+self.aim[0]*DT*1.85);
            self.pitch = (self.pitch+self.aim[1]*DT*0.90).clamp(-0.34,0.85);
        } else {
            self.manual = (self.manual-DT).max(0.);
            let auto = self.assist || (self.operator==0 && self.manual==0.);
            let target = self.bots.iter().filter(|b| b.hp>0).map(|b|b.centre()-pivot)
                .filter(|d| auto || d.unit().dot(forward)>0.993)
                .min_by(|a,b| if auto { a.length().total_cmp(&b.length()) }
                    else { b.unit().dot(forward).total_cmp(&a.unit().dot(forward)) });
            if let Some(d) = target {
                self.yaw = wrap_pi(self.yaw+wrap_pi(d.heading()-self.yaw).clamp(-1.6*DT,1.6*DT));
                self.pitch = approach(self.pitch,d.elevation().clamp(-0.34,0.85),0.9*DT);
            }
        }
        if (self.trigger || self.tap) && self.cool<=0. {
            self.cool=0.48;
            self.tap=false;
            let dir = facing(self.yaw,self.pitch).forward();
            let muzzle = pivot+dir*4.2;
            self.shots.push(Pulse { pos:muzzle,velocity:dir*156.,ours:true,left:1.65 });
            self.bursts.push(Burst { at:muzzle,age:0.,big:false });
        }
        self.shots.retain_mut(|p| {
            p.pos += p.velocity*DT;
            p.left-=DT;
            if p.left<0. { return false; }
            let mut hit = p.pos.y<land.height(p.pos.x,p.pos.z)
                || cover.iter().any(|s| p.pos.y<s.top && s.holds(p.pos).is_some());
            let mut big = false;
            if !hit && p.ours {
                if let Some(b) = self.bots.iter_mut().find(|b| b.hp>0 && (b.centre()-p.pos).length()<if b.air { 2. } else { 2.6 }) {
                    b.hp-=1;
                    b.flash=0.15;
                    big=b.hp==0;
                    hit=true;
                }
            } else if !hit && (pivot-p.pos).length()<2.45 {
                self.shield=(self.shield-0.12).max(0.);
                self.hit=0.4;
                hit=true;
            }
            if hit { self.bursts.push(Burst { at:p.pos,age:0.,big }); }
            !hit
        });
        for (i,p) in self.friends.iter_mut().enumerate() {
            let dest = v3(car.pos.x+[-6.,-4.,4.,6.][i],0.,car.pos.z+[2.,-4.,-4.,2.][i]);
            let delta = dest-p.flat();
            let speed = (car.vel.length()+2.).clamp(7.,19.);
            let step = *p+delta.unit_or(V3::ZERO)*delta.length().min(speed*DT);
            *p = ground(land,step.x,step.z);
        }
        let arrived = (car.pos.x-X).abs()<35. && car.pos.z<=BEACH-FLAGS[self.wave]+12.;
        let next = secure(self.wave,self.shield>0.,self.bots.iter().all(|b| b.hp==0),arrived);
        if next!=self.wave {
            self.wave=next;
            if next==FLAGS.len() { self.shots.clear(); self.bursts.clear(); }
            log::info!("Robot Marines objective {} secured at {:.1} s",self.wave,time);
            self.shield=(self.shield+0.25).min(1.);
            self.deploy(land);
        }
    }
}

impl Landing {
    pub(super) fn camera(&self,p:&Pose,pane:usize,land:&dyn Land) -> Camera {
        let pivot = p.floor+p.att.up()*2.1;
        if pane==1 {
            let att = facing(self.yaw,self.pitch);
            return Camera { eye:pivot+att.forward()*1.1+V3::UP*0.37,att,fov_y:deg(53.),near:0.1 };
        }
        let yaw = if self.operator==1 { p.att.forward().heading() } else { self.yaw };
        let att = facing(yaw,if self.operator==1 { -0.22 } else { (-0.18+self.pitch*0.75).clamp(-0.40,0.5) });
        let mut eye = pivot-att.forward()*10.+V3::UP*1.6;
        eye.y = eye.y.max(land.height(eye.x,eye.z)+1.2);
        Camera { eye,att,fov_y:deg(58.),near:0.15 }
    }

    pub(super) fn bodies(&self,p:&Pose,time:f64,pane:usize) -> Vec<Body> {
        let mut out = self.town.clone();
        let mut tank = |at:V3,turn:Quat,yaw:f64,pitch:f64,paint,back:f64,scope:bool| {
            let turret = facing(yaw,0.);
            let tube = facing(yaw,pitch);
            if !scope {
                out.push(body(Shape::Moraine,at,turn,paint));
                out.push(body(Shape::Bogies,at,turn,paint));
                if (at-p.floor).length()<45. {
                    for (side,x) in [-1.33,1.33].into_iter().enumerate() {
                        let travel = if paint==ALLY { p.wheels[side].2*MORAINE.radius } else { 0. };
                        let phase = travel - (travel/0.19).floor()*0.19;
                        out.push(body(Shape::TrackLinks,at+turn.rotate(v3(x,0.,-phase)),turn,paint));
                    }
                }
                out.push(body(Shape::Turret,at+turn.up()*1.55,turret,paint));
            }
            out.push(body(Shape::Barrel,at+turn.up()*2.1+tube.forward()*(0.9-back),tube,paint));
        };
        tank(p.floor,p.att,self.yaw,self.pitch,ALLY,(self.cool-0.35).max(0.)*2.,pane==1);
        for b in &self.bots {
            if !b.air {
                let yaw = (p.floor-b.at).heading();
                let paint = if b.hp==0 { [0.045;3] } else if b.flash>0. { [1.,0.65,0.2] } else { RED };
                tank(b.at,Quat::default(),if b.hp==0 { 0. } else { yaw },if b.hp==0 { -0.18 } else { 0. },paint,0.,false);
            }
        }
        for b in &self.bots {
            if b.air && b.hp>0 {
                out.push(body(Shape::ScoutDrone,b.at,facing((p.floor-b.at).heading(),-0.15),RED));
            }
        }
        for (i,&at) in self.friends.iter().enumerate() {
            let stride = (p.vel.length()*0.14).min(0.65);
            let phase = 14.*time+i as f64;
            let lift = sin_cos(phase).0.abs()*stride*0.12;
            let mut friend = body(Shape::Marine,at+V3::UP*lift,facing(PI,0.),ALLY);
            friend.pose = [phase as f32,stride as f32,0.,0.];
            out.push(friend);
        }
        out
    }

    pub(super) fn feedback(&self,seat:usize) -> [f32;2] {
        if self.done() { return [0.;2]; }
        let shot = if seat==self.operator { ((self.cool-0.34)/0.14).max(0.) as f32 } else { 0. };
        let struck = (self.hit/0.4) as f32;
        [0.64*struck+0.30*shot,0.12*struck+0.72*shot]
    }

    pub(super) fn smoke(&self,puffs:&mut Vec<Puff>) {
        for b in &self.bursts {
            let t = b.age as f32;
            let scale = if b.big { 3. } else { 0.85 };
            puffs.push(Puff { at:b.at+V3::UP*(b.age*2.),radius:(0.45+t)*scale,
                thick:(1.-t*0.8)*0.85,color:if t<0.13 { [1.,0.47,0.08] } else { [0.19,0.16,0.14] },
                above:2.+t,seed:0.6,age:t,lies:0. });
        }
    }

    // The seat stays put while the turret can change hands.
    fn station(&self,i:usize) -> (&'static str,&'static str) {
        let seat = if i==0 { "P1 DRIVER" } else { "P2 GUNNER" };
        match self.pads[i] {
            LocalPad::ChooseLeft => return (seat,"PRESS A"),
            LocalPad::ChooseRight => return (seat,"PRESS X"),
            LocalPad::Missing => return (seat,"RECONNECT OR A ON SPARE"),
            LocalPad::Held => return (seat,"RELEASE CONTROLS"),
            LocalPad::Ready => {}
        }
        let Some(device) = self.devices[i] else { return (seat,"RECONNECT"); };
        if self.done() {
            return (if i==0 { "P1" } else { "P2" },match device {
                Device::Remote => "CLICK REPLAY   MENU PAUSE",
                Device::Keyboard => "ENTER REPLAY   ESC PAUSE",
                _ => "A REPLAY   MENU PAUSE",
            });
        }
        if i==1 {
            (seat,match device {
                Device::Remote => "AUTO AIM   CLICK FIRE",
                Device::Keyboard => "ARROWS AIM   SPACE FIRE",
                _ => "R AIM   LT LOCK   RT FIRE",
            })
        } else if self.operator==1 {
            (seat,match device {
                Device::Remote => "CLICK GO   PLAY BRAKE",
                Device::Keyboard => "WASD DRIVE   SPACE BRAKE",
                _ => "L STEER   RT GO   LT BRAKE",
            })
        } else {
            (if self.pair { "P1 BOTH" } else { "TANK" },match device {
                Device::Remote => "CLICK GO   PLAY BRAKE   UP FIRE",
                Device::Keyboard => "WASD DRIVE   ARROWS AIM   SPACE FIRE",
                _ => "RT GO   LT BRAKE   R AIM   RB FIRE",
            })
        }
    }

    fn controls(&self,o:&mut Overlay,i:usize,mid:f32,bottom:f32,width:f32) {
        use guns_render::overlay::Align;
        let (role,keys) = self.station(i);
        let accent = if i==0 { [0.41,0.91,1.,1.] } else { [1.,0.80,0.31,1.] };
        let ink = [0.96,0.98,1.,1.];
        let card = [0.01,0.035,0.065,0.87];
        let span = width*0.90;
        let wide = |words:&str| Overlay::text_width(words,1.);
        let first = |words:&str| wide(role)+if words.is_empty() { 0. } else { 1.4+wide(words) };
        let mut lines = (keys,"");
        let mut units = first(keys);
        if (span-28.)/units < 23. {
            // Keep each physical button with its action. Balance the two lines
            // together so that the longer takeover hints fit a portrait pane.
            for (head,tail) in std::iter::once(("",keys)).chain(
                keys.match_indices("   ").map(|(at,_)|(&keys[..at],&keys[at+3..]))
            ) {
                let width = first(head).max(wide(tail));
                if width < units { lines=(head,tail); units=width; }
            }
        }
        let size = ((span-28.)/units).clamp(1.,30.);
        let half = units*size*0.5;
        let foot = bottom-46.;
        let rise = if lines.1.is_empty() { 0. } else { size*1.48 };
        o.panel([mid-half-14.,foot-size-rise-11.],[2.*half+28.,size+rise+22.],8.,card);
        let offset = first(lines.0)*size*0.5;
        o.text(role,[mid-offset,foot-rise],Align::Left,size,accent);
        if !lines.0.is_empty() { o.text(lines.0,[mid+offset,foot-rise],Align::Right,size,ink); }
        if !lines.1.is_empty() { o.text(lines.1,[mid,foot],Align::Middle,size,ink); }
    }

    pub(super) fn hud(&self,o:&mut Overlay,w:&Wheels,land:&dyn Land) {
        use guns_render::overlay::Align;
        const GREEN:[f32;4] = [0.25,1.,0.80,0.95];
        const AMBER:[f32;4] = [1.,0.64,0.14,1.];
        const ALERT:[f32;4] = [1.,0.2,0.08,1.];
        const SHADE:[f32;4] = [0.01,0.02,0.025,0.77];
        let panes = guns_render::panes::cut((o.width as u32,HEIGHT as u32),w.panes());
        for (i,[left,top,width,height]) in panes.into_iter().enumerate() {
            let (x,y,a,h) = (left as f32,top as f32,width as f32,height as f32);
            let mid = x+a*0.5;
            let cam = w.camera_for(i,land);
            let screen = |v:V3| {
                let (u,t) = cam.project(f64::from(a/h),v)?;
                (u.abs()<0.93 && t.abs()<0.90).then_some([mid+u as f32*a*0.5,y+(1.-t as f32)*h*0.5])
            };
            for p in &self.shots {
                let ink = if p.ours { GREEN } else { ALERT };
                if let Some(at) = screen(p.pos) {
                    if let Some(tail) = screen(p.pos-p.velocity*0.055) { o.line(tail,at,4.,ink); }
                    o.ring(at,5.,4.,ink);
                }
            }
            for b in &self.bots {
                if b.hp==0 { continue; }
                if let Some([u,v]) = screen(b.centre()) {
                    let ink = if b.flash>0. { GREEN } else { AMBER };
                    for side in [-1.,1.] {
                        let t = u+side*19.;
                        o.line([t,v-8.],[t,v+8.],3.,ink);
                        o.line([t,v-8.],[t-side*5.,v-8.],3.,ink);
                    }
                }
            }
            if i==1 || self.operator==0 {
                let aim = w.shown.floor+w.shown.att.up()*2.1+facing(self.yaw,self.pitch).forward()*80.;
                if let Some(at) = screen(aim) {
                    o.ring(at,13.,5.,SHADE);
                    o.ring(at,13.,2.,if self.cool>0. { AMBER } else { GREEN });
                    o.ring(at,2.,2.,GREEN);
                }
            }
            self.controls(o,i,mid,y+h,a);
            let line = y+75.;
            o.panel([mid-83.,line-7.],[166.,14.],5.,SHADE);
            let ink = if self.hit>0. || self.shield<0.3 { ALERT } else { GREEN };
            if self.shield>0. { o.line([mid-78.,line],[mid-78.+156.*self.shield as f32,line],6.,ink); }
            for j in 0..3 {
                let at = [mid+(j as f32-1.)*24.,y+48.];
                o.ring(at,6.,if j<self.wave { 9. } else { 3. },if j==self.wave { AMBER } else { GREEN });
            }
            if self.done() {
                let text = if self.shield<=0. { "RETRY" } else { "TOWN SECURE" };
                o.panel([mid-119.,y+h*0.5-32.],[238.,64.],8.,SHADE);
                o.text(text,[mid,y+h*0.5+10.],Align::Middle,26.,GREEN);
            } else if i==0 {
                let dest = v3(X,0.,BEACH-FLAGS[self.wave]);
                let angle = wrap_pi((dest-w.car.pos.flat()).heading()-cam.att.forward().heading());
                let u = mid+angle.clamp(-1.,1.) as f32*a*0.38;
                o.line([u-9.,y+94.],[u,y+103.],4.,GREEN);
                o.line([u,y+103.],[u+9.,y+94.],4.,GREEN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_render::guns_world::{Ground,Pack,roads::Roads,towns::Towns};
    use std::sync::Arc;

    #[test]
    fn crew_and_capture_agree_with_lean() {
        let mut rows = String::new();
        let bits = [false,true];
        for pair in bits {
            for online in bits { rows.push_str(&format!("{}\n",gunner(pair,online))); }
        }
        for separate in bits {
            for click in [0,button::CLICK] {
                for up in [0,button::UP] { rows.push_str(&format!("{}\n",remote_fire(separate,click|up))); }
            }
        }
        for wave in 0..=3 {
            for alive in bits {
                for clear in bits {
                    for arrived in bits { rows.push_str(&format!("{}\n",secure(wave,alive,clear,arrived))); }
                }
            }
        }
        assert_eq!(rows,include_str!("../../../../lean/vectors/marines.txt"));
    }

    struct TidalFlat;
    impl Country for TidalFlat {
        fn height(&self,_:f64,_:f64) -> f64 { 0. }
        fn cover(&self,_:f64,z:f64) -> guns_render::guns_life::Cover {
            guns_render::guns_life::Cover { water:if z>BEACH-155. { 1. } else { 0. },..Default::default() }
        }
    }

    fn terrain() -> crate::Terrain {
        let read = |name:&str| std::fs::read(format!("{}/../../assets/world/{name}",env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        crate::Terrain::new(ground,Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    }

    #[test]
    fn a_remote_driver_keeps_speed_and_fire_separate_when_the_gunner_drops_and_returns() {
        let land = terrain();
        let mut w = Wheels::landing(&land,true);
        let mut party = [None;PLACES];
        let hand = |device:Device,b| Some(DeviceInput { device:device as u32,buttons:b,pressed:b,..Default::default() });
        party[0] = hand(Device::Remote,0);
        party[1] = hand(Device::Pad,button::RB);
        w.read_tank(&party,&land);
        let m = w.marines.as_ref().unwrap();
        assert!(m.tap && m.trigger && m.station(0).1.contains("CLICK GO") && m.station(1).1.contains("RT FIRE"));
        party[1] = None;
        party[0] = hand(Device::Remote,button::CLICK);
        w.read_tank(&party,&land);
        let m = w.marines.as_ref().unwrap();
        assert_eq!(w.panes(),2);
        assert_eq!(m.station(1).1,"RECONNECT");
        assert!(m.station(0).1.contains("UP FIRE") && !m.tap && !m.trigger);
        assert!(w.hands.pedals(0.).go>0.);
        w.set_pads([LocalPad::Ready,LocalPad::Held]);
        assert_eq!(w.marines.as_ref().unwrap().station(1).1,"RELEASE CONTROLS");
        w.set_pads([LocalPad::Ready;2]);
        party[0] = hand(Device::Remote,button::UP);
        w.read_tank(&party,&land);
        assert!(w.marines.as_ref().unwrap().tap);
        party[1] = hand(Device::Remote,0);
        w.read_tank(&party,&land);
        let m = w.marines.as_ref().unwrap();
        assert!(!m.tap && !m.trigger && m.station(1).1.contains("CLICK FIRE"));
        party[1] = hand(Device::Remote,button::CLICK);
        w.read_tank(&party,&land);
        assert!(w.marines.as_ref().unwrap().tap);
    }

    #[test]
    fn station_prompts_fit_their_own_screen() {
        let w = Wheels::landing(&terrain(),true);
        let mut m = w.marines.unwrap();
        for size in [(320,568),(390,844),(1280,720),(1440,900),(1920,1080),(1024,1024)] {
            for device in [None,Some(Device::Keyboard),Some(Device::Remote),Some(Device::Pad)] {
                m.devices = [device;2];
                for (op,wave) in [(0,0),(1,0),(1,3)] {
                    m.operator=op;
                    m.wave=wave;
                    for (i,[x,y,a,b]) in guns_render::panes::cut(size,2).into_iter().enumerate() {
                        let mut o = Overlay::new(size);
                        let k = HEIGHT/size.1 as f32;
                        m.controls(&mut o,i,(x as f32+a as f32*0.5)*k,(y+b) as f32*k,a as f32*k);
                        let [l,t,r,d] = o.text_bounds();
                        assert!(l>x as f32 && r<(x+a) as f32 && t>y as f32 && d<(y+b) as f32);
                        assert!(o.smallest_text()>=10.,"{size:?} {:?} {}",m.station(i),o.smallest_text());
                    }
                }
            }
        }
    }

    #[test]
    fn solo_takes_the_beach_and_reaches_town_on_the_loaded_alaska_map() {
        let land = terrain();
        let mut w = Wheels::landing(&land,false);
        let mut party = [None;PLACES];
        for tick in 0..120*85 {
            let m = w.marines.as_ref().unwrap();
            if m.done() { break; }
            let d = BEACH-FLAGS[m.wave]-w.car.pos.z;
            let turn = wrap_pi(v3(X-w.car.pos.x,0.,-24.).heading()-w.car.att.forward().heading());
            let speed = w.car.speed();
            let target = if d > -35. && m.bots.iter().any(|b| b.hp>0) { 0. } else { 11. };
            let gas = ((target-speed)*0.5).clamp(-1.,1.) as f32;
            party[0]=Some(DeviceInput { device:Device::Pad as u32,buttons:button::RB,left:[(turn*1.8) as f32,0.],
                triggers:[(-gas).max(0.),gas.max(0.)],..Default::default() });
            w.read_all(&party,1.77,None,&land,1./120.);
            w.tick(&land,Some(&TidalFlat),&[]);
            if tick%600==0 { println!("{} {:?} {:?} {speed:.1}",tick/120,w.landing_stage(),w.car.pos); }
        }
        let m = w.marines.as_ref().unwrap();
        assert_eq!(m.wave,3,"at {:?}, shield {}, bots {:?}",w.car.pos,m.shield,m.bots.iter().map(|b|b.hp).collect::<Vec<_>>());
        assert!(m.shield>0.);
    }
}
