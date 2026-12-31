//! Freight interception on the apron. Live traffic and training never share targets.
//! The rack keeps one sealed cassette pending until its receiver is safe.
use super::*;
use crate::mine::site::{Contact,Response,LOCK_TICKS,lock_step};
use guns_core::TICK_HZ as HZ;

const ALLIES:usize=4;
const WARN:u32=4*HZ;
const LIMIT:u32=32*HZ;

#[derive(Clone,Copy,Debug,PartialEq)]
struct Craft {
    pos:V3,
    att:Quat,
    hp:u8,
    flash:u8,
    heavy:bool,
    ranging:u32,
    jam:u32,
    aim:Option<V3>,
}

#[derive(Debug,Default,PartialEq)]
pub(crate) struct Guard {
    fleet:Vec<Craft>,
    pub escort:[bool;2],
    pub scores:[u32;2],
    pub struck:[bool;2],
    pub alert:bool,
    pub repair:u32,
    pub waves:u32,
    age:u32,
    pub damage:u8,
    pub breaks:[u32;2],
    pub interrupted:u32,
    lock:[bool;2],
    beams:Vec<(u8,BeamFx)>,
}

fn clear(rock:&Rock,a:V3,b:V3)->bool {
    let d=b-a;
    let length=d.length();
    length>0.01 && rock.reach(a,d.unit(),length)>=length
}

fn crosses(a:V3,b:V3,at:V3,r:f64)->bool {
    let ray=b-a;
    let t=((at-a).dot(ray)/ray.length_sq().max(0.001)).clamp(0.,1.);
    (a+ray*t-at).length_sq()<r*r
}

// The receiver is hollow. A single bounding sphere would block its open bore.
fn rack_blocks(start:V3,end:V3)->bool {
    let segment=|centre:V3,extent:V3| {
        let a=(start-centre).to_f32();
        let d=(end-start).to_f32();
        let h=extent.to_f32();
        let (mut near,mut far)=(0_f32,1_f32);
        for i in 0..3 {
            if d[i].abs()<0.00001 {
                if a[i].abs()>h[i] {return false;}
            } else {
                let lo=(-h[i]-a[i])/d[i];
                let hi=(h[i]-a[i])/d[i];
                near=near.max(lo.min(hi));
                far=far.min(lo.max(hi));
                if near>far {return false;}
            }
        }
        true
    };
    segment(v3(0.,-5.72,0.),v3(6.61,0.72,1.06)) ||
        [-6.,6.].into_iter().any(|x|segment(v3(x,0.,0.),v3(1.13,5.19,1.19)))
}

impl Guard {
    pub fn active(&self)->bool { !self.fleet.is_empty() }
    pub fn confirmed(&self)->bool { self.active() && self.age>=WARN }
    pub fn count(&self)->usize { self.fleet.iter().skip(ALLIES).filter(|c| c.hp>0).count() }
    pub fn sealed(&self,contact:Contact)->bool { contact!=Contact::Clear || self.repair>0 }
    #[cfg(not(target_arch="wasm32"))]
    pub fn countdown(&self)->u32 { WARN.saturating_sub(self.age).div_ceil(HZ) }

    #[cfg(not(target_arch="wasm32"))]
    pub fn warning(&self)->Option<(usize,u32)> {
        let locks=self.fleet.iter().filter(|c|c.hp>0 && c.ranging>0).map(|c|c.ranging);
        let count=locks.clone().count();
        locks.max().map(|longest|(count,(LOCK_TICKS-longest).div_ceil(HZ)))
    }

    #[cfg(not(target_arch="wasm32"))]
    /// Give the paired controller replay a one-second human reaction delay.
    pub fn reacting(&self,seat:usize)->bool {
        self.fleet.iter().skip(ALLIES).filter(|c|c.heavy).nth(seat)
            .is_some_and(|c|c.ranging>=HZ)
    }

    pub fn objective(&self,seat:usize,at:V3)->Option<(V3,&'static str)> {
        let contacts=self.fleet.iter().skip(ALLIES).filter(|c|c.hp>0);
        // Keep assignments stable while a pilot suppresses a cutter. Either seat can cover both.
        if self.confirmed() {
            let heavy=contacts.clone().filter(|c|c.heavy);
            let assigned=if self.escort==[true,true] {heavy.clone().nth(seat)} else {None};
            if let Some(c)=assigned.or_else(||heavy.max_by_key(|c|(c.jam==0,c.ranging))) {
                return Some((c.pos,if c.ranging>0 {"BREAK LOCK"} else {"CUTTER"}));
            }
        }
        contacts.map(|c|c.pos).min_by(|a,b|(*a-at).length_sq().total_cmp(&(*b-at).length_sq()))
            .map(|pos|(pos,if self.confirmed() {"RAIDER"} else {"TRACK"}))
    }

    pub(super) fn command(&mut self,seat:usize,input:&DeviceInput,remote:bool,act:&mut pod_hands::Actions) {
        if self.active() && drill::request(input) && !remote {
            self.escort[seat] = !self.escort[seat];
            self.lock[seat]=true;
            act.switch_tool=false;
        }
        if remote { self.escort[seat]=false; }
        if !act.fire { self.lock[seat]=false; }
        if self.lock[seat] { act.fire=false; }
        if self.escort[seat] { act.switch_tool=false; }
    }

    fn launch(&mut self,rack:V3,up:V3,right:V3,mount:Quat) {
        self.age=0;
        self.damage=0;
        self.waves+=1;
        self.alert=true;
        let forward=up.cross(right);
        for i in 0..(8+self.waves as usize) {
            let heavy=i==ALLIES || (self.waves==2 && i==ALLIES+1);
            let approach=if self.waves==2 && i%2==1 {-forward} else {forward};
            let hand=if i%2==0 {-1.} else {1.};
            let pos=if i<2 {rack+mount.right()*(hand*6.)+mount.up()*5.6}
                else if i<ALLIES { rack+right*(hand*42.)+up*24. }
                else {rack+approach*225.+up*(62.+(i-ALLIES) as f64*15.)+right*(hand*(46.+i as f64*7.))};
            self.fleet.push(Craft {pos,att:Quat::look(if i<ALLIES {forward} else {-approach},up),
                hp:if heavy {if self.waves==2 {34} else {14}} else {match i {0|1=>16,2|3=>9,_=>6}},
                flash:0,heavy,ranging:0,jam:0,aim:None});
        }
    }

    fn tracer(&mut self,start:V3,end:V3,enemy:bool) {
        let color=if enemy {[1.,0.16,0.045]} else {[0.12,0.78,1.]};
        self.beams.push((10,BeamFx {start,end,color,width:0.16,contact:true}));
    }

    #[cfg(not(target_arch="wasm32"))]
    pub fn draw(&self,drones:&mut Vec<guns_render::space::SpaceDrone>) {
        for (i,c) in self.fleet.iter().enumerate().filter(|(_,c)|c.hp>0) {
            drones.push(guns_render::space::SpaceDrone {jets:[0.;6],pos:c.pos,att:c.att,hostile:i>=ALLIES && self.confirmed(),
                carrying_ore:false,hit_flash:f32::from(c.flash)/16.,class:if c.heavy {2} else if i<2 {4} else {1}});
        }
    }
}

impl Space {
    fn guard_hit(&mut self,i:usize,power:u8,seat:Option<usize>) {
        let c=&mut self.guard.fleet[i];
        c.flash=15;
        if let Some(k)=seat && c.heavy {
            if c.ranging>0 {
                self.guard.breaks[k]+=1;
                self.guard.interrupted=HZ;
                self.guard.alert=true;
            }
            c.ranging=0;
            c.jam=HZ;
        }
        c.hp=c.hp.saturating_sub(power);
        if c.hp>0 {return;}
        let pos=c.pos;
        if let Some(k)=seat {self.guard.scores[k]+=1;}
        let heavy=c.heavy;
        self.breakup(pos,if heavy {12.} else {6.});
    }

    /// Shared by the reticle and trigger. Only a clear lane can discharge.
    pub(in crate::mine) fn obstruction(&self,seat:usize,end:V3)->Option<&'static str> {
        let start=self.pods[seat].ship.pos;
        let cell=self.cell.as_ref()?;
        if crosses(start,end,cell.shuttle.pos,4.) {return Some("HAULER");}
        if crosses(start,end,self.pods[1-seat].ship.pos,4.) {return Some("PILOT");}
        let mount=cell.rack_att();
        if rack_blocks(mount.unrotate(start-cell.rack),mount.unrotate(end-cell.rack)) {
            return Some("RACK");
        }
        if self.guard.fleet.iter().take(ALLIES).any(|c|c.hp>0 && crosses(start,end,c.pos,3.)) {
            return Some("DEFENCE");
        }
        if !clear(&self.rock,start,end) {return Some("ROCK");}
        None
    }

    fn escort_fire(&mut self,seat:usize) {
        let p=&self.pods[seat];
        if p.shields<=0. || !self.guard.escort[seat] || !p.alive || !p.fire_held || p.cool>0. {return;}
        let start=p.ship.pos;
        let dir=p.ship.att.forward();
        let mut range=380.;
        let mut hit=None;
        for (j,c) in self.guard.fleet.iter().enumerate().skip(ALLIES) {
            let offset=c.pos-start;
            let depth=offset.dot(dir);
            if c.hp>0 && depth>0. && depth<range && (offset-dir*depth).length()<3.5+depth*0.045 {
                hit=Some(j);
                range=depth;
            }
        }
        let Some(j)=hit else {return};
        let end=self.guard.fleet[j].pos;
        if self.obstruction(seat,end).is_some() {return;}
        let p=&mut self.pods[seat];
        p.cool=0.19;
        p.hit_flash=0.15;
        p.fired_rivet=true;
        self.guard.tracer(start+dir*2.-p.ship.att.up(),end,false);
        self.guard_hit(j,3,Some(seat));
    }

    pub(super) fn guard_tick(&mut self) {
        self.guard.struck=[false;2];
        self.guard.alert=false;
        self.guard.interrupted=self.guard.interrupted.saturating_sub(1);
        self.guard.repair=self.guard.repair.saturating_sub(1);
        let (Some(cell),Some(shift))=(&self.cell,&mut self.shift) else {return};
        let rack=cell.rack;
        let shuttle=cell.shuttle.pos;
        let up=self.rock.mouth_out;
        let right=cell.rack_att().right().reject(up).unit();
        let axis=up.cross(right);
        if !self.guard.active() {
            if self.guard.waves>=2 || cell.delivered<20+60*self.guard.waves || !shift.loaded() {return;}
            self.guard.launch(rack,up,right,cell.rack_att());
            self.drill.votes=[false;2];
            shift.watch.contact=Contact::Unknown;
        }
        self.guard.age+=1;
        let age=self.guard.age;
        if age==WARN { self.guard.alert=true; shift.watch.contact=Contact::ConfirmedRaider; }
        let contact=shift.watch.contact;
        let t=f64::from(age)*DT;
        let direction=if self.guard.waves==1 {1.} else {-1.};
        for (i,c) in self.guard.fleet.iter_mut().enumerate() {
            c.flash=c.flash.saturating_sub(1);
            if c.hp==0 || i<2 { continue; }
            let k=i as f64;
            let hand=if i%2==0 {-1.} else {1.};
            let old=c.pos;
            let target=if c.heavy && self.guard.waves==2 {
                // Approach from opposite ends. Orbit above the yard where both guns can bear.
                rack+axis*(hand*(-71.+13.*cos(t*0.45)))+right*(hand*36.*sin(t*0.36))+up*(39.+9.*sin(t*0.6+k))
            } else if i<ALLIES {
                rack+right*(hand*(44.+24.*sin(t*0.6)))+axis*(48.+32.*cos(t*0.39+k))+up*(32.+18.*sin(t*0.4+k))
            } else {
                let phase=direction*t*0.23+k*1.48;
                let radius=if c.heavy {56.} else {85.+10.*sin(t+k)};
                rack+axis*(radius*cos(phase))+right*(radius*sin(phase))+up*(43.+24.*sin(phase*2.1))
            };
            let delta=target-old;
            let step=delta.unit_or(V3::ZERO)*delta.length().min(if c.heavy {17.*DT} else {28.*DT});
            let next=old+step;
            if self.rock.field(next,0.)>5. {c.pos=next;} else {c.pos+=up*DT*12.;}
            let nose=if c.heavy {rack-c.pos} else {c.aim.map_or(step,|at|at-c.pos)};
            c.att=c.att.nlerp(Quat::look(nose.unit_or(c.att.forward()),up),0.085);
        }
        if contact!=Contact::ConfirmedRaider {return;}
        for i in 0..2 {self.escort_fire(i);}
        for i in 0..self.guard.fleet.len() {
            let c=self.guard.fleet[i];
            if c.hp==0 {continue;}
            let enemy=i>=ALLIES;
            if c.heavy && self.guard.damage<4 {
                let lane=(rack-c.pos).length()<106. && clear(&self.rock,c.pos,rack);
                let (age,hit)=lock_step(c.ranging,contact==Contact::ConfirmedRaider,lane,c.jam>0);
                self.guard.fleet[i].jam=c.jam.saturating_sub(1);
                self.guard.fleet[i].ranging=age;
                if age>0 {
                    if age==1 { self.guard.alert=true; }
                    let strength=age as f32/LOCK_TICKS as f32;
                    self.beams.push(BeamFx {start:c.pos+c.att.forward()*3.,end:rack,
                        color:[0.65+strength,0.17,0.013],width:0.039+0.068*strength,contact:false});
                    continue;
                }
                if hit {
                    self.guard.tracer(c.pos,rack,true);
                    self.guard.damage+=1;
                    self.guard.alert=true;
                    if self.guard.damage==4 {
                        self.guard.repair=18*HZ;
                        for attacker in &mut self.guard.fleet {attacker.ranging=0;}
                    }
                    continue;
                }
            }
            let period=if enemy {165} else if i<2 {126} else {146};
            if !(age-WARN+i as u32*33).is_multiple_of(period) {continue;}
            if enemy {
                let pilot=(0..2).filter(|&s| self.guard.escort[s] && self.pods[s].alive)
                    .find(|&s| (self.pods[s].ship.pos-c.pos).length()<85.
                        && clear(&self.rock,c.pos,self.pods[s].ship.pos));
                if let Some(seat)=pilot {
                    let pod=&mut self.pods[seat];
                    // Terminate on the near side of the shield, never at the pilot's eye.
                    let outward=(c.pos-pod.ship.pos).unit_or(up);
                    self.guard.tracer(c.pos,pod.ship.pos+outward*3.2,true);
                    pod.damage_flash=0.24;
                    pod.quiet_time=0.;
                    pod.shields=(pod.shields-12.).max(0.);
                    self.guard.struck[seat]=true;
                    if pod.shields==0. {
                        self.guard.escort[seat]=false;
                        pod.fire_held=false;
                        self.guard.lock[seat]=true;
                        self.post_feed(format!("P{}   SHIELD DOWN   ESCORT OFFLINE",seat+1));
                    }
                    continue;
                }
            }
            let target=self.guard.fleet.iter().enumerate().filter(|(j,v)| (*j<ALLIES)==enemy && v.hp>0)
                .filter(|(_,v)| (v.pos-c.pos).length()<if enemy {135.} else {174.})
                .filter(|(_,v)| contact.response(clear(&self.rock,c.pos,v.pos)
                    && !self.pods.iter().any(|p|crosses(c.pos,v.pos,p.ship.pos,5.))
                    && !crosses(c.pos,v.pos,shuttle,4.))==Response::Intercept)
                .min_by(|(_,a),(_,b)| (a.pos-c.pos).length_sq().total_cmp(&(b.pos-c.pos).length_sq()))
                .map(|(j,v)|(j,v.pos));
            self.guard.fleet[i].aim=target.map(|(_,pos)|pos);
            if let Some((j,pos))=target {
                self.guard.fleet[i].att=Quat::look(pos-c.pos,up);
                self.guard.tracer(c.pos,pos,enemy);
                self.guard_hit(j,if enemy {1} else {2},None);
            }
        }
        self.guard.beams.retain_mut(|(life,b)| {
            self.beams.push(*b);
            *life-=1;
            *life>0
        });
        if self.guard.count()==0 || age>=LIMIT {
            let cleared=self.guard.count()==0;
            self.guard.fleet.clear();
            self.guard.beams.clear();
            for (i,p) in self.pods.iter_mut().enumerate() {
                if self.guard.escort[i] { p.fire_held=false; self.guard.lock[i]=true; }
            }
            self.guard.escort=[false;2];
            self.shift.as_mut().unwrap().watch.contact=Contact::Clear;
            self.post_feed(if cleared {"YARD CLEAR"} else {"RAIDERS WITHDRAWING"});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Device,button as btn,key as keys};
    use crate::mine::site::Custody;

    #[test]
    fn receiver_blocks_posts_and_tray_but_not_the_open_bore() {
        for (x,y,hit) in [(-6.,0.,true),(6.,4.5,true),(0.,-5.7,true),(0.,0.,false),(4.,2.,false)] {
            let a=v3(x,y,-12.);
            let b=v3(x,y,12.);
            assert_eq!(rack_blocks(a,b),hit);
            assert_eq!(rack_blocks(b,a),hit);
            assert!(!rack_blocks(a,v3(x,y,-2.)));
        }
        assert!(rack_blocks(v3(-9.,0.,0.),v3(9.,0.,0.)));
    }

    fn inbound()->Space {
        let mut s=Space::new_link(1);
        for _ in 0..90*HZ {
            s.tick();
            if s.guard.active() {break;}
        }
        assert_eq!(s.shift.as_ref().unwrap().watch.contact,Contact::Unknown);
        assert_eq!(s.cell.as_ref().unwrap().delivered,20);
        assert_eq!(s.shift.as_ref().unwrap().balance().hauler_kg,20);
        s
    }

    #[test]
    fn auto_defence_seals_and_reopens_without_losing_the_cassette() {
        let mut s=inbound();
        let mut exchanged=false;
        let mut lost=false;
        let mut repaired=false;
        let mut held=false;
        for _ in 0..56*HZ {
            s.tick();
            if s.guard.active() || s.guard.repair>0 {
                assert_eq!(s.cell.as_ref().unwrap().delivered,20);
                assert!(s.shift.as_ref().unwrap().loaded());
                held |= s.cell.as_ref().unwrap().blocked;
            }
            if s.guard.confirmed() {
                exchanged |= !s.guard.beams.is_empty();
                lost |= s.guard.count()<5;
            }
            repaired |= s.guard.repair>0;
            if s.cell.as_ref().unwrap().delivered==40 {break;}
        }
        println!("escort-free incident: exchanged={exchanged} disabled={lost} repair={repaired} held={held} time={}",s.time);
        assert!(exchanged && lost && held);
        assert!(!s.guard.active());
        assert_eq!(s.cell.as_ref().unwrap().delivered,40);
        let shift=s.shift.as_ref().unwrap();
        assert!(shift.balance().conserved());
        assert_eq!(shift.watch.contact,Contact::Clear);
        assert_eq!(shift.lots().len(),2);
        assert!(matches!(shift.lots()[1].custody,Custody::Received(Port::Home)|Custody::Sorted(Port::Home)));
        assert_eq!(s.banked_ore,0);
        assert_eq!(s.guard.scores,[0;2]);
    }

    #[test]
    fn a_breached_screen_pauses_reception_even_after_disengagement() {
        let mut s=inbound();
        // Fault injection. Isolate the heavy and disable both batteries and both escorts.
        for (i,c) in s.guard.fleet.iter_mut().enumerate() {
            if i!=ALLIES { c.hp=0; }
        }
        for _ in 0..LIMIT {
            s.tick();
            if s.guard.repair>0 {break;}
        }
        assert_eq!(s.guard.repair,18*HZ);
        assert!(s.shift.as_ref().unwrap().loaded());
        s.guard_hit(ALLIES,20,None);
        for _ in 0..18*HZ-1 { s.tick(); }
        assert_eq!(s.shift.as_ref().unwrap().watch.contact,Contact::Clear);
        assert!(s.shift.as_ref().unwrap().loaded());
        s.tick();
        assert_eq!(s.cell.as_ref().unwrap().delivered,40);
        assert!(!s.shift.as_ref().unwrap().loaded());
    }

    #[test]
    fn pilots_can_intercept_but_never_fire_on_unknowns_or_through_each_other() {
        let mut s=inbound();
        let a=DeviceInput {device:Device::Keyboard as u32,keys_pressed:keys::ENTER,..Default::default()};
        let b=DeviceInput {device:Device::Pad as u32,buttons:btn::LB,pressed:btn::Y,..Default::default()};
        s.read_all(&[Some(a),Some(b)]);
        assert!(!s.drill.active());
        assert_eq!(s.guard.escort,[true,true]);
        let held=DeviceInput {keys:keys::SPACE,keys_pressed:0,..a};
        s.read_all(&[Some(held),None]);
        let cuts=s.rock.carve_count();
        while s.guard.age<WARN-1 {
            s.tick();
            assert!(s.guard.beams.is_empty());
            assert!(!s.pods[0].fired_rivet);
            assert_eq!(s.rock.carve_count(),cuts);
        }
        let target=s.guard.fleet[ALLIES].pos;
        let up=s.rock.mouth_out;
        let at=target+up*38.;
        s.pods[0].ship=Ship::new(at,Quat::look(-up,V3::UP));
        s.pods[1].ship=Ship::new(at-up*18.,Quat::look(-up,V3::UP));
        s.tick();
        assert!(!s.pods[0].fired_rivet);
        let offset=s.pods[1].ship.att.right()*20.; s.pods[1].ship.pos+=offset;
        s.tick();
        assert!(s.pods[0].fired_rivet);
        for _ in 0..180 {
            s.pods[0].ship.att=Quat::look((s.guard.fleet[ALLIES].pos-s.pods[0].ship.pos).unit(),V3::UP);
            s.tick();
            if s.guard.scores[0]>0 {break;}
        }
        assert_eq!(s.guard.scores,[1,0]);
        assert_eq!(s.guard.fleet[ALLIES].hp,0);
        assert!(s.explosions.iter().any(|x|x.radius==12.));
        s.read_all(&[Some(DeviceInput {keys:keys::SPACE,..a}),None]);
        assert!(!s.guard.escort[0] && !s.pods[0].fire_held);
        assert_eq!(s.rock.carve_count(),cuts);
    }
}
