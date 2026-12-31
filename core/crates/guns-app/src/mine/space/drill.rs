//! Training runs on copies of both craft in the surveyed terrain.
//! The live flight, material ledger and weapons are parked until either pilot exits.
use super::*;
use guns_core::{Device, button as btn, key as keys};

#[derive(Default)]
pub(in crate::mine) struct Drill {
    pub votes: [bool; 2],
    parked: Vec<Pod>,
    locks: [bool; 2],
    pub cover: [u16; 2],
    wings: Vec<Unit>,
    pub points: [u32; 2],
    ticks: u32,
}

struct Unit {
    base: V3,
    pos: V3,
    att: Quat,
    hp: i32,
    rebuild: u16,
}

pub(super) fn request(i: &DeviceInput) -> bool {
    if super::cell::request(i) { return false; }
    match Device::from_u32(i.device) {
        Device::Remote => i.buttons & btn::PLAY_PAUSE != 0 && i.pressed & btn::CLICK != 0,
        Device::Pad | Device::Touch => i.buttons & btn::LB != 0 && i.pressed & btn::Y != 0,
        _ => i.keys_pressed & keys::ENTER != 0,
    }
}

impl Drill {
    pub fn active(&self) -> bool { !self.parked.is_empty() }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&self, drones: &mut Vec<guns_render::space::SpaceDrone>, seat: usize) {
        for (i, u) in self.wings.iter().enumerate() {
            if u.hp > 0 {
                drones.push(guns_render::space::SpaceDrone {jets:[0.;6], pos: u.pos, att: u.att,
                    hostile: i%2 != seat, hit_flash: 0., carrying_ore: false, class: if i<2 { 3 } else { 1 } });
            }
        }
    }

    pub fn interlock(&mut self, seat: usize, input: &DeviceInput, act: &mut pod_hands::Actions) {
        if request(input) { self.locks[seat] = true; act.switch_tool = false; }
        if !act.fire { self.locks[seat] = false; }
        if self.locks[seat] { act.fire = false; }
        if self.active() { act.decoy = false; act.switch_tool = false; }
    }
}

impl Space {
    pub(super) fn rail(&self, seat: usize) -> (V3, Quat) {
        let up = self.rock.mouth_out;
        let axis = up.cross(self.rock.bores[0].across).unit();
        let dir = if seat == 0 { axis } else { -axis };
        let center = self.rock.mouth + up*104.;
        (center - dir*58., Quat::look(dir,up))
    }

    pub(super) fn vote(&mut self, inputs: &[Option<DeviceInput>]) {
        let pressed = [0,1].map(|i| inputs.get(i).and_then(Option::as_ref).is_some_and(request));
        if !pressed.contains(&true) { return; }
        if self.drill.active() {
            self.pods = std::mem::take(&mut self.drill.parked);
            self.drill = Drill { locks: [true;2], ..Default::default() };
            self.beams.clear();
            self.bursts.clear();
            self.explosions.clear();
            #[cfg(not(target_arch = "wasm32"))]
            self.spall.clear();
            self.sync_from_pod0();
            return;
        }
        for (v, tap) in self.drill.votes.iter_mut().zip(pressed) { *v ^= tap; }
        if self.drill.votes != [true,true] { return; }
        self.drill.parked = self.pods.clone();
        self.drill.locks = [true;2];
        self.feed_timer = 0.;
        let up = self.rock.mouth_out;
        for i in 0..2 {
            let (pos,att) = self.rail(i);
            let p = &mut self.pods[i];
            p.ship = Ship::new(pos,att);
            p.was = (pos,att);
            p.kills = 0;
            p.shields = 100.;
            p.energy = 100.;
            p.cargo_ore = 0;
            p.cool = 0.;
        }
        for i in 0..10 {
            let (pos,att) = self.rail(i%2);
            let rank = (i/2) as f64;
            let mut base = pos + att.right()*(if i%4<2 { -1. } else { 1. })*(24.+rank*10.);
            if i<2 { base -= up*(self.rock.reach(base,-up,180.)-3.); }
            self.drill.wings.push(Unit { base,pos:base,att,hp:if i<2 { 12 } else { 3 },rebuild:0 });
        }
    }

    pub(super) fn breakup(&mut self, pos: V3, radius: f32) {
        self.boom_chime = true;
        self.bursts.push(SpaceBurst {pos,color:[24.,11.,3.],range:82.,life:0.18});
        self.explosions.push(Explosion {pos,radius,age:0.,dur:0.9,color:[1.,0.46,0.13]});
        for axis in [self.rock.mouth_out,-self.rock.mouth_out] { self.eject(pos,axis,3.); }
    }

    pub(super) fn exercise(&mut self) {
        self.drill.ticks += 1;
        let t = f64::from(self.drill.ticks)*DT;
        let up = self.rock.mouth_out;
        for (i,u) in self.drill.wings.iter_mut().enumerate() {
            if u.hp<=0 {
                u.rebuild -= 1;
                if u.rebuild==0 { u.hp=if i<2 { 12 } else { 3 }; }
            }
            if i>=2 {
                let phase = t*0.63 + (i/2) as f64*1.7;
                let dir = (self.rock.mouth+up*104.-u.base).unit();
                u.pos = u.base + dir*(34.+34.*sin(phase)) + up*(22.*cos(phase));
            }
        }
        for i in 0..self.drill.wings.len() {
            let u = &self.drill.wings[i];
            if u.hp<=0 { continue; }
            let pos = u.pos;
            let Some((j,v)) = self.drill.wings.iter().enumerate().filter(|(j,v)| j%2!=i%2 && v.hp>0)
                .min_by(|(_,a),(_,b)| (pos-a.pos).length_sq().total_cmp(&(pos-b.pos).length_sq())) else { continue };
            let to = v.pos;
            let dir = (to-pos).unit_or(V3::FORWARD);
            self.drill.wings[i].att = Quat::look(dir,up);
            let period = if i<2 { 84 } else { 156 };
            let phase = (self.drill.ticks + i as u32*37)%period;
            if phase>=12 || self.rock.reach(pos,dir,200.)<(to-pos).length() { continue; }
            self.beams.push(BeamFx {start:pos,end:to,width:0.13,color:POD_COLORS[i%2],contact:true});
            if phase==0 {
                let target = &mut self.drill.wings[j];
                target.hp -= 1;
                if target.hp==0 { target.rebuild=480; self.breakup(to,5.); }
            }
        }
        for i in 0..2 {
            self.drill.cover[i] = self.drill.cover[i].saturating_sub(1);
            let p = &mut self.pods[i];
            if !p.alive || !p.fire_held { continue; }
            let pulse = p.cool<=0.;
            if pulse { p.cool=0.2; p.fired_rivet=true; }
            if p.cool<0.11 { continue; }
            self.drill.cover[i]=0;
            let pos=p.ship.pos;
            let dir=p.ship.att.forward();
            let start=pos+dir*2.-p.ship.att.up()*0.7;
            let mut range=self.rock.reach(pos,dir,350.);
            let mut target=None;
            let mut check=|at:V3,r:f64,id:usize| {
                let along=(at-pos).dot(dir);
                if along>0. && along<range && (at-pos-dir*along).length_sq()<r*r {
                    range=along;
                    target=Some(id);
                }
            };
            let other=1-i;
            let q=&self.pods[other];
            if q.alive && self.drill.cover[other]==0 { check(q.ship.pos,3.2,0); }
            for (j,u) in self.drill.wings.iter().enumerate() {
                if j%2!=i && u.hp>0 { check(u.pos,2.6,j+1); }
            }
            self.beams.push(BeamFx {start,end:pos+dir*range,color:POD_COLORS[i],width:0.21,contact:target.is_some()});
            if !pulse { continue; }
            let Some(id)=target else { continue };
            self.pods[i].hit_flash=0.16;
            if id==0 {
                let q=&mut self.pods[other];
                q.shields-=25.;
                q.damage_flash=0.22;
                if q.shields<=0. {
                    let at=q.ship.pos;
                    q.alive=false;
                    q.respawn=2.5;
                    self.pods[i].kills+=1;
                    self.drill.points[i]+=5;
                    self.breakup(at,12.);
                }
            } else {
                let u=&mut self.drill.wings[id-1];
                u.hp-=2;
                if u.hp<=0 {
                    let at=u.pos;
                    u.rebuild=480;
                    self.drill.points[i]+=if id<=2 {3} else {1};
                    self.breakup(at,6.);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rock_blocks_fire_and_the_wings_fight_on_their_own() {
        let mut s=Space::new_link(1);
        let yes=Some(DeviceInput {device:Device::Keyboard as u32,keys_pressed:keys::ENTER,..Default::default()});
        s.read_all(&[yes,yes]);
        let mut exchanged=false;
        let mut destroyed=false;
        for _ in 0..600 {
            s.tick();
            exchanged |= !s.beams.is_empty();
            destroyed |= s.drill.wings.iter().any(|u| u.hp<=0);
        }
        assert!(exchanged && destroyed);
        assert_eq!(s.drill.points,[0;2]);
        let v=*s.veins.last().unwrap();
        s.pods[0].ship.pos=v.pos+v.normal*24.;
        s.pods[0].ship.att=Quat::look(-v.normal,s.rock.bores[0].across);
        s.pods[1].ship.pos=v.pos-v.normal*16.;
        s.pods[0].fire_held=true;
        s.exercise();
        assert_eq!(s.pods[1].shields,100.);
        assert!(!s.beams.last().unwrap().contact);
    }
}
