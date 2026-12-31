//! Three fixed cutting stations share one shuttle and one sealed cassette.
//! A human can take the shuttle over while their pod holds position.
use super::*;
use crate::mine::site::{Machine,Run,reserve,route_at};
#[cfg(not(target_arch="wasm32"))]
use crate::mine::site::KG_PER_UNIT;
use guns_core::{Device,button as btn,key as keys};

const SHUTTLE: Machine=Machine::Hauler(0);
const HZ:u32=guns_core::TICK_HZ;

pub(super) struct Strip {
    pub(super) faces:Vec<V3>,
    normal:V3,
    pub(super) head:V3,
    pub(super) next:usize,
}

impl Strip {
    fn new(faces:Vec<V3>,normal:V3)->Self {
        Self {head:faces[0],faces,normal,next:0}
    }
    fn remaining(&self)->usize {self.faces.len()-self.next}
    pub(super) fn face(&self)->V3 {self.faces[self.next.min(self.faces.len()-1)]}

    // Work parallel to the inner face but high enough to leave the central
    // hand-mined crystal intact. Every cut is on the actual signed-distance field.
    fn claim(s:&Space,id:usize,rack:V3,up:V3)->Self {
        let (centre,radius)=s.rock.belt()[id];
        let normal=(rack-centre).unit();
        let along=up.cross(normal).unit();
        let rise=normal.cross(along);
        let faces=[-13.5,-4.5,4.5,13.5].map(|x| {
            let start=centre+normal*(1.7*radius)+along*x+rise*(radius*0.39);
            start-normal*s.rock.reach(start,-normal,radius*2.)
        });
        Self::new(faces.to_vec(),normal)
    }
}

#[derive(Clone,Copy,PartialEq,Eq)]
enum Command { Watch, Order(Run) }

fn command(i:&DeviceInput)->Option<Command> {
    let (bits,left,right,up)=match Device::from_u32(i.device) {
        Device::Remote if i.buttons&btn::PLAY_PAUSE==0=>return None,
        Device::Remote|Device::Pad|Device::Touch=>(i.pressed,btn::LEFT,btn::RIGHT,btn::UP),
        _=>(i.keys_pressed,keys::J,keys::L,keys::I),
    };
    if bits&up!=0 { Some(Command::Watch) }
    else if bits&(left|right)==left { Some(Command::Order(Run::West)) }
    else if bits&(left|right)==right { Some(Command::Order(Run::East)) }
    else {None}
}

pub(in crate::mine) struct Cell {
    pub shuttle: Ship,
    pub previous: (V3,Quat),
    pub rack: V3,
    up: V3,
    clearance:[f64;6],
    pub(super) strips:[Strip;3],
    pub active:Run,
    pub pending:Option<Run>,
    pub(super) via:bool,
    pub watching:[bool;2],
    pub(super) latch: u32,
    // Retain the arm's last contact point for a short release stroke.
    stow:Option<(V3,V3,u32)>,
    pub delivered: u32,
    input: Input,
    pub blocked: bool,
    locks: [bool;2],
}

pub(super) fn request(i:&DeviceInput) -> bool {
    match Device::from_u32(i.device) {
        Device::Remote => i.buttons&btn::PLAY_PAUSE!=0 && i.pressed&btn::DOWN!=0,
        Device::Pad|Device::Touch => i.buttons&btn::RB!=0 && i.buttons&btn::LB==0 && i.pressed&btn::Y!=0,
        _ => i.keys_pressed&keys::H!=0,
    }
}

impl Cell {
    pub(super) fn new(s:&Space)->Self {
        let up=s.rock.mouth_out;
        let side=s.spawn_att.right().reject(up).unit();
        let rack=s.spawn_at+up*12.+side*21.;
        let across=s.rock.bores[0].across.reject(up).unit();
        let faces:[V3;6]=std::array::from_fn(|i| {
            let p=s.rock.mouth+across*74.+side*(63.+7.*i as f64)+up*135.;
            p-up*s.rock.reach(p,-up,240.)
        });
        // Choose each standoff from its approach corridor. A local high
        // point between the rack and the face can mask the last few metres.
        let clearance=faces.map(|face| {
            (0..=8).map(|i|16.+8.*f64::from(i)).find(|&height| {
                let d=face+up*height-rack;
                (0..=48).all(|i|s.rock.field(rack+d*(f64::from(i)/48.),0.)>5.5)
            }).unwrap_or(80.)
        });
        let att=Quat::look((faces[0]+up*clearance[0]-rack).unit(),up);
        let strips=[Strip::new(faces.to_vec(),up),Strip::claim(s,0,rack,up),Strip::claim(s,2,rack,up)];
        Self {shuttle:Ship::new(rack,att),previous:(rack,att),rack,up,clearance,strips,active:Run::Apron,
            pending:None,via:false,watching:[false;2],latch:0,stow:None,
            delivered:0,input:Input::default(),blocked:false,locks:[false;2]}
    }

    fn strip(&self)->&Strip {&self.strips[self.active as usize]}
    fn face(&self)->V3 {self.strip().face()}
    #[cfg(not(target_arch="wasm32"))]
    pub fn sites(&self,run:Run)->usize {self.strips[run as usize].faces.len()}
    pub fn left(&self,run:Run)->usize {self.strips[run as usize].remaining()}
    fn clamp(&self)->V3 {
        let height=if self.active==Run::Apron {self.clearance[self.strip().next.min(5)]} else {16.};
        self.face()+self.strip().normal*height
    }
    fn lift(&self)->V3 {self.rack+self.rack_att().up()*48.}
    pub(super) fn dwell(&self)->u32 {self.active.dwell()*HZ}
    fn home(&mut self) {
        let mut next=route_at(self.active,self.pending,true,false);
        self.pending=None;
        if self.left(next)==0 {next=Run::Apron;}
        self.active=next;
        self.via=next!=Run::Apron;
    }
    pub fn goal(&self,loaded:bool)->(V3,&'static str) {
        if self.via { (self.lift(),"TRANSIT") }
        else if loaded || self.strip().remaining()==0 { (self.rack,"RACK") }
        else { (self.clamp(),"CLAMP") }
    }
    pub fn state(&self,loaded:bool)->&'static str {
        if self.blocked { "HOLD" } else if loaded { "INBOUND" } else if self.strip().remaining()==0 { "DONE" }
        else if self.latch>0 { "CUTTING" } else { "OUTBOUND" }
    }

    // Keep a clear route back to both terminals. A remote operator cannot
    // strand the vehicle behind a ridge after relinquishing the link.
    fn clear(rock:&Rock,p:V3,to:V3)->bool {
        let d=to-p;
        let dist=d.length();
        dist<1. || rock.reach(p,d.unit(),dist)>=dist
    }

    fn fly(&mut self,rock:&Rock,shift:&mut Shift,beams:&mut Vec<BeamFx>,sealed:bool) {
        if let Some((start,end,t))=self.stow {
            self.stow=(t>1).then_some((start,end,t.saturating_sub(1)));
        }
        for strip in &mut self.strips {
            let traverse=strip.face()-strip.head;
            strip.head+=traverse.unit_or(V3::ZERO)*traverse.length().min(2.*DT);
        }
        let manual=shift.watch.operator(SHUTTLE).is_some();
        let loaded=shift.loaded();
        let orbital=self.active!=Run::Apron;
        let goal=self.goal(loaded).0;
        let p=self.shuttle.pos;
        let delta=goal-p;
        self.previous=(p,self.shuttle.att);
        self.shuttle.mass=Contract::mass(u32::from(loaded));
        if manual {
            let mut place=rock.place(&self.shuttle,60.);
            place.top=if orbital {42.} else {18.};
            self.shuttle.step(&self.input,&place);
            let q=self.shuttle.pos;
            let (a,b)=if !orbital {(self.rack,self.clamp())}
                else if self.via==loaded {(self.lift(),self.clamp())}
                else {(self.rack,self.lift())};
            self.blocked=(q-self.rack).length()>if orbital {650.} else {175.} || rock.field(q,0.)<5.
                || !Self::clear(rock,q,a) || !Self::clear(rock,q,b);
            if self.blocked {
                self.shuttle.pos=p;
                self.shuttle.vel=V3::ZERO;
                self.shuttle.struck();
            }
        } else {
            let distance=delta.length();
            let dir=delta.unit_or(self.shuttle.att.forward());
            let cruise=if orbital {
                // Leave braking room for the intermediate waypoint as well as the final latch.
                (distance*27.).sqrt().min(if loaded {39.} else {52.})
            } else if loaded {11.} else {15.};
            let target=dir*(distance*1.6).min(cruise);
            let dv=target-self.shuttle.vel;
            let impulse=dv.unit_or(V3::ZERO)*dv.length().min(18.*DT);
            self.shuttle.vel+=impulse;
            // Show the acceleration actually commanded, including the braking
            // burn. Carrying momentum on the transfer leg needs no exhaust.
            let demand=self.shuttle.att.unrotate(impulse)/(18.*DT);
            self.shuttle.show_thrust([demand.x,demand.y,demand.z]);
            let q=p+self.shuttle.vel*DT;
            self.blocked=rock.field(q,0.)<4.;
            if self.blocked { self.shuttle.vel=V3::ZERO; }
            else { self.shuttle.pos=q; }
            if distance>1. { self.shuttle.att=self.shuttle.att.nlerp(Quat::look(dir,self.up),0.04); }
            self.shuttle.spin=V3::ZERO;
            self.shuttle.struck();
        }
        if (self.shuttle.pos-goal).length()>4. || self.shuttle.vel.length()>1.5 {
            self.latch=0;
            return;
        }
        if self.via {self.via=false; return;}
        if loaded {
            if sealed { self.blocked=true; } else {
                self.delivered+=shift.unload();
                self.strips[self.active as usize].next+=1;
                self.home();
            }
            return;
        }
        if self.strip().remaining()==0 {
            self.home();
            return;
        }
        if (self.face()-self.strip().head).length()>0.01 { return; }
        let face=self.face();
        if rock.field(face,0.)>0.5 {
            // A pilot already opened this patch. Skip it without minting ore.
            self.strips[self.active as usize].next+=1;
            if orbital && self.strip().remaining()==0 {self.via=true;}
            self.latch=0;
            return;
        }
        self.latch+=1;
        if self.latch>self.dwell()-4*HZ {
            beams.push(BeamFx {start:face+self.strip().normal*6.,end:face,width:0.18,color:[1.,0.48,0.09],contact:true});
        }
        if self.latch>=self.dwell() {
            if rock.carve(face,3.) {
                assert!(shift.seal(face,self.active));
                let start=face+self.strip().normal*8.2;
                let end=self.shuttle.pos-self.shuttle.att.up()*0.84+self.shuttle.att.forward()*1.98;
                self.stow=Some((start,end,HZ));
                self.via=orbital;
            } else { self.blocked=true; }
            self.latch=0;
        }
    }

    #[cfg(not(target_arch="wasm32"))]
    pub fn payload(&self,loaded:bool)->u32 { u32::from(loaded)*KG_PER_UNIT }
    #[cfg(not(target_arch="wasm32"))]
    pub fn seconds_left(&self)->u32 { (self.dwell()-self.latch).div_ceil(HZ) }
    pub fn rack_att(&self)->Quat { Quat::look((self.strips[0].faces[0]+self.up*self.clearance[0]-self.rack).unit(),self.up) }
}

impl Space {
    pub(crate) fn remote_ship(&self,seat:usize)->Option<&Ship> {
        let shift=self.shift.as_ref()?;
        if self.drill.active() || shift.watch.operator(SHUTTLE)!=Some(seat) { return None; }
        Some(&self.cell.as_ref()?.shuttle)
    }

    pub fn watching(&self,seat:usize)->bool {
        self.cell.as_ref().is_some_and(|c|c.watching.get(seat)==Some(&true))
    }

    /// Read-only telemetry used by the paired controller replay.
    pub fn line(&self)->Option<(Run,&'static str,u32)> {
        let cell=self.cell.as_ref()?;
        Some((cell.active,cell.state(self.shift.as_ref()?.loaded()),cell.delivered))
    }

    pub(crate) fn spent(&self)->bool {
        self.rock.carve_count()>=498 || !self.veins.iter().any(|v|v.alive)
            || self.cell.as_ref().is_some_and(|c|c.strips.iter().all(|s|s.remaining()==0))
    }

    pub(crate) fn offer(&self)->bool {
        self.shift.as_ref().is_some_and(|s|s.plant.concentrate_g>=super::super::site::SHIPMENT_G || self.spent())
    }

    fn ship_product(&mut self) {
        if self.renew!=[true;2] || self.guard.active() || self.guard.repair>0 {return;}
        let Some(s)=&self.shift else {return};
        let b=s.balance();
        let flight=b.free_kg+b.hauler_kg+b.holds_kg.iter().sum::<u64>();
        if !super::super::site::release_lease(self.renew,flight,b.waiting_kg,b.concentrate_g,self.spent()) {return;}
        let lease=self.lease.saturating_add(1);
        let mut next=Space::new_link(super::record::seed(lease));
        next.lease=lease;
        next.departure=[super::record::Departure::Release;2];
        next.shipped_g=self.shipped_g.saturating_add(b.concentrate_g);
        next.shift.as_mut().unwrap().radiator=next.shipped_g>=super::super::site::SHIPMENT_G;
        next.restore_bank(self.banked_ore);
        let system=if next.shift.as_ref().unwrap().radiator && !s.radiator {"SECOND RADIATOR ONLINE"} else {"NEW SURVEY"};
        next.post_feed(format!("LEASE {lease:02}   /   {:.1} KG SHIPPED   /   {system}",b.concentrate_g as f64/1000.));
        *self=next;
    }

    pub(super) fn dispatch(&mut self,inputs:&[Option<DeviceInput>]) {
        let offer=self.offer();
        let (Some(cell),Some(shift))=(&mut self.cell,&mut self.shift) else { return };
        if self.drill.active() {
            self.renew=[false;2];
            cell.watching=[false;2];
            if let Some(i)=shift.watch.operator(SHUTTLE) { shift.watch.release(i); }
            return;
        }
        let mut orders=[None;2];
        for (i,input) in inputs.iter().take(2).enumerate() {
            let Some(input)=input else {continue};
            if drill::request(input) {cell.watching[i]=false;}
            if offer && cell.watching[i] && match Device::from_u32(input.device) {
                Device::Remote=>input.pressed&btn::CLICK!=0 && input.buttons&btn::PLAY_PAUSE==0,
                Device::Pad|Device::Touch=>input.pressed&btn::A!=0,
                _=>input.keys_pressed&keys::SPACE!=0,
            } {
                self.renew[i] = !self.renew[i];
                continue;
            }
            if !request(input) {
                match command(input) {
                    Some(Command::Order(run))=>{
                        if cell.left(run)==0 {
                            self.feed_text=format!("{}   SURVEY EXHAUSTED",run.name());
                            self.feed_timer=2.;
                        } else {orders[i]=Some(run);}
                    }
                    Some(Command::Watch) if !self.guard.escort[i]=>{
                        if shift.watch.operator(SHUTTLE)==Some(i) {shift.watch.release(i);}
                        cell.watching[i] = !cell.watching[i];
                        cell.locks[i]=true;
                    }
                    _=>{}
                }
                continue;
            }
            cell.watching[i]=false;
            cell.locks[i]=true;
            if shift.watch.operator(SHUTTLE)==Some(i) { shift.watch.release(i); }
            else if !shift.watch.take(i,SHUTTLE) {
                self.feed_text="HAULER IN USE".to_string();
                self.feed_timer=1.5;
            }
        }
        for (vote,watch) in self.renew.iter_mut().zip(cell.watching) { *vote &= watch; }
        cell.pending=reserve(cell.pending,orders[0],orders[1]);
        if orders[0].is_some() && orders[1].is_some() && orders[0]!=orders[1] {
            self.feed_text="ORDERS DIFFER   /   ROUTE UNCHANGED".into();
            self.feed_timer=2.;
        }
    }

    pub(super) fn step_cell(&mut self) {
        if let (Some(cell),Some(shift))=(&mut self.cell,&mut self.shift) {
            let sealed=self.guard.sealed(shift.watch.contact);
            if !self.renew.contains(&true) || shift.loaded() {
                cell.fly(&self.rock,shift,&mut self.beams,sealed);
            } else {
                cell.shuttle.show_thrust([0.;3]);
            }
            self.ship_product();
        }
    }
}

impl Cell {
    pub(super) fn route(&mut self,i:usize,input:&DeviceInput,remote:bool,wish:&mut Input,act:&mut pod_hands::Actions) {
        if self.watching[i] {
            *wish=Input {direct:true,..Default::default()};
            *act=pod_hands::Actions {pause:act.pause,..Default::default()};
            self.locks[i]=true;
            return;
        }
        if request(input) {
            act.switch_tool=false;
            *wish=Input {direct:true,..Default::default()};
        }
        if !act.fire { self.locks[i]=false; }
        if self.locks[i] && (!remote || request(input)) { act.fire=false; }
        if remote {
            self.input = *wish;
            if Device::from_u32(input.device)==Device::Remote {
                self.input.direct=true;
                self.input.ahead=if act.fire {1.} else if self.input.brake>0. {-0.55} else {0.};
                self.input.brake=0.;
            }
            *wish=Input {direct:true,..Default::default()};
            *act=pod_hands::Actions {pause:act.pause,..Default::default()};
            self.locks[i]=true;
        }
    }
}

impl Cell {
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn chase(&self,rock:&Rock,blend:f64)->(V3,Quat) {
        let pos=self.previous.0.lerp(self.shuttle.pos,blend);
        let att=self.previous.1.nlerp(self.shuttle.att,blend);
        let outward=self.strip().normal;
        let approach=(self.clamp()-self.rack).unit();
        let near=(1.-((pos-self.clamp()).length()-5.).max(0.)/56.).max(0.);
        let flank=self.up.cross(approach).unit_or(self.rack_att().right());
        // Blend to a broadside view at the clamp so the seal and cut remain visible.
        let offset=(-att.forward()*13.+att.right()*6.+att.up()*4.)
            .lerp(flank*21.+self.up*7.+outward*5.,near);
        let distance=offset.length();
        let back=offset.unit_or(self.up);
        let eye=pos+back*(rock.reach(pos,back,distance+1.)-1.).clamp(0.,distance);
        let aim=pos-outward*(6.*near)+att.forward()*(3.*(1.-near));
        (eye,Quat::look((aim-eye).unit_or(att.forward()),self.up))
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn transfer(&self,blend:f64)->Option<guns_render::space::Transfer> {
        use guns_render::space::Transfer;
        let ease=|v:f64| {let t=v.clamp(0.,1.); t*t*(3.-2.*t)};
        if let Some((base,end,t))=self.stow {
            return Some(Transfer {base,tip:base.lerp(end,ease(f64::from(t)/f64::from(HZ))),carrier:None});
        }
        if self.latch==0 {return None;}
        let seconds=f64::from(self.dwell()-self.latch)/f64::from(HZ);
        let base=self.face()+self.strip().normal*8.2;
        let att=self.previous.1.nlerp(self.shuttle.att,blend);
        let centre=self.previous.0.lerp(self.shuttle.pos,blend)-att.up()*0.84;
        let reach=(centre-base).length();
        let axis=(centre-base).unit_or(self.strip().normal);
        let travel=ease(1.-seconds/4.);
        let drum=base.lerp(centre,travel);
        let tip=base+axis*((reach*travel-1.95).max(0.));
        let carrier=if seconds<4. {
            let orient=Quat::look(-axis,att.up()).nlerp(att,travel);
            Some((drum+orient.up()*0.84,orient))
        } else {None};
        Some(Transfer {base,tip,carrier})
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn cutters(&self,drones:&mut Vec<guns_render::space::SpaceDrone>) {
        for (i,s) in self.strips.iter().enumerate() {
            let guide=(s.faces[1]-s.faces[0]).reject(s.normal).unit();
            drones.push(guns_render::space::SpaceDrone {jets:[0.;6],pos:s.head+s.normal*7.,
                att:Quat::look(-s.normal,guide),hostile:false,hit_flash:0.,
                carrying_ore:i==self.active as usize && self.latch>0,class:5});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mine::site::{Agent,Custody};

    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn each_pilot_sees_exactly_the_shuttle_and_load_on_the_manifest() {
        let mut s=Space::new_link(1);
        let mut loaded=false;
        for i in 0..60*HZ {
            let cell=s.cell.as_ref().unwrap();
            let shift=s.shift.as_ref().unwrap();
            if i%12==0 || loaded!=shift.loaded() || cell.delivered>0 {
                let mass=shift.balance().hauler_kg;
                for seat in 0..2 {
                    let view=s.show_for_pod(seat,1.);
                    let mut ships=view.drones.iter().filter(|d|d.class==0);
                    let ship=ships.next().expect("transfer shuttle");
                    assert!(ships.next().is_none(),"phantom hauler on seat {seat}");
                    assert!((ship.pos-cell.shuttle.pos).length()<0.001);
                    assert_eq!(ship.jets,cell.shuttle.jets.map(|x|x as f32));
                    assert_eq!(ship.carrying_ore,mass>0);
                    assert_eq!(mass,u64::from(cell.payload(ship.carrying_ore)));
                    assert!(s.rock.field(ship.pos,0.)>=4.,"shuttle intersected terrain");
                }
                loaded |= shift.loaded();
                if cell.delivered>0 {
                    assert!(loaded);
                    assert_eq!(cell.delivered,KG_PER_UNIT);
                    assert_eq!(mass,0);
                    return;
                }
            }
            s.tick();
        }
        panic!("no receipt on first run");
    }

    #[test]
    fn transfer_has_separate_drive_coast_and_braking_phases() {
        let mut s=Space::new_link(1);
        let mut phases=[false;3];
        for _ in 0..24*HZ {
            s.step_cell();
            let c=s.cell.as_ref().unwrap();
            let j=c.shuttle.jets;
            assert!(j.iter().all(|x| (0.0..=1.000001).contains(x)));
            assert_eq!(j[4]*j[5],0.);
            phases[0]|=j[4]>0.5;
            phases[1]|=j.iter().all(|x| *x<0.01) && c.shuttle.vel.length()>8.;
            phases[2]|=j[5]>0.5;
            if c.latch>0 { break; }
        }
        assert_eq!(phases,[true;3]);
    }

    #[test]
    fn limited_survey_runs_to_exhaustion_without_pilot_credit() {
        let mut s=Space::new_link(1);
        for _ in 0..240*guns_core::TICK_HZ {
            s.step_cell();
            s.beams.clear();
            let shift=s.shift.as_mut().unwrap();
            shift.advance(&s.rock,s.sun);
            assert!(shift.balance().conserved());
        }
        let c=s.cell.as_ref().unwrap();
        let shift=s.shift.as_ref().unwrap();
        assert_eq!(c.delivered,120,"{} {:?} rack {:?} face {:?} distance {}",c.state(shift.loaded()),c.shuttle.pos,c.rack,c.face(),(c.shuttle.pos-c.goal(shift.loaded()).0).length());
        assert_eq!(s.banked_ore,0);
        assert_eq!(s.rock.carve_count(),6);
        assert_eq!(shift.lots().len(),6);
        assert!(shift.lots().iter().all(|l| l.cutter==Agent::Cutter && l.carrier==Some(Agent::Hauler)
            && matches!(l.custody,Custody::Received(Port::Home)|Custody::Sorted(Port::Home))));
        assert!(shift.plant.work_kj>0);
    }

    #[test]
    fn shared_hauler_crosses_both_lanes_and_returns_to_apron() {
        let mut s=Space::new_link(1);
        let order=|key|DeviceInput {device:Device::Keyboard as u32,keys_pressed:key,..Default::default()};
        s.read_all(&[Some(order(keys::J)),Some(order(keys::L))]);
        assert_eq!(s.cell.as_ref().unwrap().pending,None);
        s.read_all(&[Some(order(keys::J)),Some(order(keys::J))]);
        let mut routed=false;
        let mut last=0;
        for tick in 0..850*HZ {
            s.step_cell();
            s.beams.clear();
            let cell=s.cell.as_ref().unwrap();
            let loaded=s.shift.as_ref().unwrap().loaded();
            if tick%HZ==0 {
                assert!(!cell.blocked,"{} {:?} {:?} to {:?} loaded={loaded} via={}",tick/HZ,cell.active,cell.shuttle.pos,cell.goal(loaded),cell.via);
            }
            if cell.delivered!=last {
                last=cell.delivered;
                println!("at {}s {} kg {:?} {}",tick/HZ,last,cell.active,cell.state(loaded));
            }
            if last==100 && !routed {
                s.read_all(&[None,Some(DeviceInput {device:Device::Pad as u32,pressed:btn::RIGHT,..Default::default()})]);
                routed=true;
            }
            if last==280 {break;}
        }
        assert_eq!(last,280);
        let shift=s.shift.as_ref().unwrap();
        let lots=shift.lots();
        assert_eq!(lots.len(),14);
        assert_eq!(s.rock.carve_count(),14);
        for (district,marker,count) in [(District::Apron,OreKind::Cobalt,6),(District::Claim(0),OreKind::Gold,4),(District::Claim(2),OreKind::Platinum,4)] {
            assert_eq!(lots.iter().filter(|l|l.district==district && l.marker==marker && l.feed_kg==20).count(),count);
        }
        assert!(shift.balance().conserved());
        assert_eq!(shift.balance().waiting_kg,280);
        assert_eq!(s.banked_ore,0);
    }

    #[test]
    fn camera_never_takes_a_link_and_firing_requires_release_on_return() {
        let mut s=Space::new_link(1);
        let key=|k|DeviceInput {device:Device::Keyboard as u32,keys_pressed:k,keys:keys::SPACE,..Default::default()};
        let ring=|k|DeviceInput {device:Device::Remote as u32,buttons:btn::PLAY_PAUSE,pressed:k,..Default::default()};
        s.read_all(&[Some(key(keys::I)),Some(ring(btn::UP))]);
        assert!(s.watching(0) && s.watching(1));
        assert!(s.remote_ship(0).is_none() && s.remote_ship(1).is_none());
        assert!(s.show(1.).observing);
        assert_eq!(s.show(1.).pods.len(),2);
        s.read_all(&[Some(key(keys::J)),Some(ring(btn::RIGHT))]);
        assert!(s.cell.as_ref().unwrap().pending.is_none());
        s.read_all(&[None,Some(ring(btn::RIGHT))]);
        assert_eq!(s.cell.as_ref().unwrap().pending,Some(Run::East));
        s.read_all(&[None,Some(ring(btn::RIGHT))]);
        assert_eq!(s.cell.as_ref().unwrap().pending,None);
        s.read_all(&[Some(key(keys::I)),Some(ring(btn::DOWN))]);
        assert!(!s.watching(0) && !s.watching(1));
        assert!(s.remote_ship(1).is_some());
        assert!(!s.pods[0].fire_held);
        s.read_all(&[Some(key(0)),None]);
        assert!(!s.pods[0].fire_held);
        s.read_all(&[Some(DeviceInput {keys:0,..key(0)}),None]);
        s.read_all(&[Some(key(0)),None]);
        assert!(s.pods[0].fire_held);
    }

    #[test]
    fn remote_ring_and_centre_request_different_actions() {
        use crate::remote::{sideways,End};
        for (end,edge) in [(End::Left,btn::LEFT),(End::Right,btn::RIGHT)] {
            let mut s=Space::new_link(1);
            let tap=|key| sideways(&DeviceInput { device:Device::Remote as u32,
                buttons:btn::PLAY_PAUSE|key,pressed:key,..Default::default() },end);
            s.read_all(&[None,Some(tap(edge))]);
            assert!(s.remote_ship(1).is_some());
            assert_eq!(s.drill.votes,[false;2]);
            s.read_all(&[None,Some(tap(edge))]);
            assert!(s.remote_ship(1).is_none());
            s.read_all(&[None,Some(tap(btn::CLICK))]);
            assert_eq!(s.drill.votes,[false,true]);
            assert!(s.remote_ship(1).is_none());
        }
    }

    #[test]
    fn two_requests_one_link_and_a_loaded_return() {
        let mut s=Space::new_link(1);
        for _ in 0..40*guns_core::TICK_HZ {
            s.tick();
            if s.shift.as_ref().unwrap().loaded() { break; }
        }
        assert!(s.shift.as_ref().unwrap().loaded());
        let home=s.pods[0].ship.pos;
        let tap=DeviceInput {device:Device::Keyboard as u32,keys_pressed:keys::H,..Default::default()};
        let pad=DeviceInput {device:Device::Pad as u32,buttons:btn::RB,pressed:btn::Y,..Default::default()};
        s.read_all(&[Some(tap),Some(pad)]);
        assert!(s.remote_ship(1).is_none());
        let start=s.remote_ship(0).unwrap().pos;
        assert_eq!(s.show_for_pod(0,1.).camera.eye,start);
        assert_eq!(s.show_for_pod(0,1.).pallet,Some(true));
        assert_eq!(s.show_for_pod(1,1.).pallet,None);
        assert!(s.show_for_pod(1,1.).rack.is_some_and(|r| r.2));
        s.read_all(&[Some(DeviceInput {keys:keys::D|keys::SPACE,keys_pressed:0,..tap}),None]);
        for _ in 0..120 { s.tick(); }
        assert!((s.remote_ship(0).unwrap().pos-start).length()>3.);
        assert!((s.pods[0].ship.pos-home).length()<1.);
        assert_eq!(s.rock.carve_count(),1);
        assert!(!s.pods[0].fire_held);
        assert_eq!(s.shift.as_ref().unwrap().balance().hauler_kg,20);
        s.read_all(&[Some(DeviceInput {keys:keys::SPACE,..tap}),None]);
        assert!(!s.pods[0].fire_held);
        assert!(s.remote_ship(0).is_none());
        for _ in 0..1800 { s.tick(); }
        assert_eq!(s.cell.as_ref().unwrap().delivered,20);
        let shift=s.shift.as_mut().unwrap();
        assert_eq!(shift.unload(),0);
        assert!(shift.balance().conserved());
    }
}
