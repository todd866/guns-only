//! The Mac orders the inputs and counts the 120 Hz steps. Both machines run the same batch.
//! TCP preserves batches across different display rates. A reconnect begins with the host's lease log.
use super::space::Space;
use guns_core::DeviceInput;
use crate::sound::Sound;

#[derive(Default)]
pub struct Link {
    pub seat: usize,
    pub ready: bool,
    pub paused: bool,
    local: DeviceInput,
    remote: DeviceInput,
    remote_pause: bool,
    last: Option<f64>,
    fraction: f64,
    opened: bool,
    written: usize,
    incoming: Vec<u8>,
}

fn merge(old: &mut DeviceInput, next: DeviceInput) {
    *old = DeviceInput { pressed: old.pressed | next.pressed, keys_pressed: old.keys_pressed | next.keys_pressed, ..next };
}

fn take(input: &mut DeviceInput) -> DeviceInput {
    let value = *input;
    input.pressed = 0;
    input.keys_pressed = 0;
    value
}

// Only fields used by the pod. No native padding, file paths, or menu commands.
const SIZE: usize = 44;
fn encode(input: DeviceInput, dst: &mut Vec<u8>) {
    let words = [input.device, input.buttons, input.pressed, input.keys, input.keys_pressed];
    for word in words { dst.extend(word.to_le_bytes()); }
    for axis in input.left.into_iter().chain(input.right).chain(input.triggers) { dst.extend(axis.to_le_bytes()); }
}

fn decode(src: &[u8]) -> Option<DeviceInput> {
    let mut words = src.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes);
    let mut input = DeviceInput {
        device: words.next()?, buttons: words.next()?, pressed: words.next()?,
        keys: words.next()?, keys_pressed: words.next()?, ..Default::default()
    };
    for axis in input.left.iter_mut().chain(&mut input.right).chain(&mut input.triggers) {
        *axis = f32::from_bits(words.next()?);
        if !(-1.0..=1.0).contains(axis) { return None; }
    }
    Some(input)
}

impl Link {
    // The same byte string is committed locally and sent to the other seat.
    // Keep the 512-byte native interface. These ordered frames precede tick zero.
    pub(crate) fn opening(&mut self,space:&mut Space,bank:u32,log:&mut super::space::record::Log)->Option<Vec<u8>> {
        if !self.opened {
            self.opened=true;
            if let Some(saved)=Space::reopen(&log.0,bank) { *space=saved; }
            else {
                log.0.clear();
                if space.banked_ore!=bank {space.restore_bank(bank);}
            }
        }
        if self.written==usize::MAX {return None;}
        if !self.ready {return Some(Vec::new());}
        if self.written<log.0.len() {
            let mut packet=vec![0xfe];
            packet.extend((self.written as u16).to_le_bytes());
            let end=(self.written+509).min(log.0.len());
            packet.extend(&log.0[self.written..end]);
            self.written=end;
            return Some(packet);
        }
        self.written=usize::MAX;
        None
    }

    pub fn sample(&mut self, input: DeviceInput) { merge(&mut self.local, input); }

    pub fn receive(&mut self, space: &mut Space, sound: &mut Sound, host: bool, bytes: &[u8]) -> bool {
        if host {
            if bytes.len() != 1 + SIZE || bytes[0] > 1 { return false; }
            let Some(input) = decode(&bytes[1..]) else { return false };
            self.remote_pause = bytes[0] == 1;
            merge(&mut self.remote, input);
        } else {
            if let [0xfe,lo,hi,part @ ..]=bytes {
                if self.ready || part.is_empty() || bytes.len()>512 ||
                    u16::from_le_bytes([*lo,*hi]) as usize!=self.incoming.len() ||
                    self.incoming.len()+part.len()>super::space::record::LIMIT {return false;}
                self.incoming.extend(part);
                return true;
            }
            if bytes.len() != 6 + SIZE * 2 || bytes[0] > 12 || bytes[1] > 1 { return false; }
            let Some(a) = decode(&bytes[2..2+SIZE]) else { return false };
            let Some(b) = decode(&bytes[2+SIZE..2+2*SIZE]) else { return false };
            let Ok(total) = <[u8; 4]>::try_from(&bytes[2+2*SIZE..]) else { return false };
            let total = u32::from_le_bytes(total);
            if !self.ready {
                if self.incoming.is_empty() { space.restore_bank(total); }
                else {
                    let Some(yard)=Space::reopen(&self.incoming,total) else {return false};
                    *space=yard;
                    self.incoming.clear();
                }
            }
            if space.banked_ore != total { return false; }
            self.paused = bytes[1] == 1;
            run(space, sound, 1, a, b, bytes[0]);
        }
        self.ready = true;
        true
    }

    pub fn packet(&mut self, space: &mut Space, sound: &mut Sound, host: bool, now: f64, paused: bool) -> Vec<u8> {
        self.seat = usize::from(!host);
        if !host {
            let mut out = vec![u8::from(paused)];
            encode(take(&mut self.local), &mut out);
            return out;
        }
        let elapsed = self.last.replace(now).map_or(0.0, |t| (now - t).clamp(0.0, 0.1));
        if !self.ready { return Vec::new(); }
        self.paused = paused || self.remote_pause;
        if !self.paused { self.fraction += elapsed * 120.0; }
        let count = self.fraction as u8;
        self.fraction -= f64::from(count);
        let mut out = vec![count, u8::from(self.paused)];
        let (a, b) = if count == 0 { (self.local, self.remote) } else { (take(&mut self.local), take(&mut self.remote)) };
        encode(a, &mut out);
        encode(b, &mut out);
        out.extend(space.banked_ore.to_le_bytes());
        run(space, sound, 0, a, b, count);
        out
    }
}

fn run(space: &mut Space, sound: &mut Sound, seat: usize, a: DeviceInput, b: DeviceInput, count: u8) {
    if count == 0 { return; }
    space.read_all(&[Some(a), Some(b)]);
    for _ in 0..count {
        space.tick();
        sound.tick_space(space, Some(seat));
    }
}

/// Replay input for the paired flight test and offscreen camera run. Uses
/// marker, hold and attitude only. Never alters either ship or the ledger.
pub fn freight_sticks(space:&Space, seat:usize, loaded:&mut bool) -> DeviceInput {
    use guns_core::{Device,V3};
    let pod = &space.pods[seat];
    let (at,name) = space.objective_for(seat);
    let delta = at-pod.ship.pos;
    let d = delta.length();
    let local = pod.ship.att.unrotate(delta.unit_or(V3::FORWARD));
    let axis = |v:f64| if v.abs()<0.002 { 0. } else { (v.signum()*0.16+1.3*v).clamp(-1.,1.) as f32 };
    let mut hands = DeviceInput { device:Device::Pad as u32,..Default::default() };
    let seam = matches!(name,"PLATINUM"|"GOLD"|"EMERALD"|"COBALT");
    *loaded |= name=="FREIGHT" && pod.cargo_ore==12;
    if *loaded && pod.cargo_ore==0 { return hands; }
    hands.right = [axis(guns_core::math::atan2(local.x,local.z)),axis(guns_core::math::asin(local.y))];
    hands.triggers[1] = f32::from(seam && d<72. && local.z>0.9999);
    if local.z>0.95 && !(seam && d<55. || name=="SCOOP" && d<25.) {
        hands.left[1] = if d>85. { 0.78 } else { 0.44 };
    }
    hands
}

/// Controller replay for the split attack. Both seats fly the cues on their glass.
pub fn cover_sticks(space:&Space,seat:usize)->DeviceInput {
    use guns_core::{Device,V3,button};
    let mut pilot=DeviceInput {device:Device::Pad as u32,..Default::default()};
    if !space.guard.active() || space.guard.waves!=2 {return pilot;}
    if !space.guard.escort[seat] {
        if !space.guard.confirmed() {pilot.buttons=button::LB; pilot.pressed=button::Y;}
        return pilot;
    }
    let ship=&space.pods[seat].ship;
    let (at,name)=space.objective_for(seat);
    let local=ship.att.unrotate((at-ship.pos).unit_or(V3::FORWARD));
    let axis=|v:f64| if v.abs()<0.007 {0.} else {(v.signum()*0.16+1.6*v).clamp(-1.,1.) as f32};
    pilot.right=[axis(guns_core::math::atan2(local.x,local.z)),axis(guns_core::math::asin(local.y))];
    pilot.triggers[1]=f32::from(space.guard.reacting(seat) || name=="RAIDER" || space.guard.breaks[seat]>0);
    pilot
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Device, Quat, V3, button, key};

    #[test]
    fn both_screens_see_the_kill_respawn_and_safe_return() {
        let (mut host,mut tv)=(Link::default(),Link::default());
        let (mut a,mut b)=(Space::new_link(1),Space::new_link(1));
        let (mut left,mut right)=(Sound::default(),Sound::default());
        let home=a.pods[0].ship.pos;
        let mut boom=false;
        let mut respawn=false;
        for frame in 0..260 {
            let now=f64::from(frame)/60.;
            host.sample(DeviceInput {device:Device::Keyboard as u32,
                keys_pressed:if frame==2 || frame==245 {key::ENTER} else {0},
                keys:if (10..65).contains(&frame) || frame>=244 {key::SPACE} else {0},..Default::default()});
            tv.sample(DeviceInput {device:Device::Remote as u32, buttons:if frame==6 {button::PLAY_PAUSE} else {0},
                pressed:if frame==6 {button::CLICK} else {0},..Default::default()});
            assert!(host.receive(&mut a,&mut left,true,&tv.packet(&mut b,&mut right,false,now,false)));
            assert!(tv.receive(&mut b,&mut right,false,&host.packet(&mut a,&mut left,true,now,false)));
            assert_eq!(a.drill.points,b.drill.points);
            assert_eq!(a.pods[1].alive,b.pods[1].alive);
            assert_eq!(a.shift,b.shift);
            if frame==4 { assert!(!a.drill.active()); }
            if frame==8 { assert!(a.drill.active()); }
            if !a.pods[1].alive && !a.explosions.is_empty() {
                assert!(a.show_for_pod(0,1.).pods.is_empty());
                assert!(b.show_for_pod(1,1.).camera.eye!=b.pods[1].ship.pos);
                assert_eq!(a.drill.points,[5,0]);
                boom=true;
            }
            if boom && a.drill.cover[1]>0 && a.pods[1].alive { respawn=true; }
            if frame>245 { assert!(!a.pods[0].fire_held && a.beams.is_empty()); }
        }
        assert!(boom && respawn);
        assert!(!a.drill.active());
        assert!((home-a.pods[0].ship.pos).length()<1.);
        assert_eq!(a.banked_ore,0);
        assert_eq!(a.pods[0].kills,0);
    }

    #[test]
    fn radio_and_loaded_return_agree_across_two_freight_contacts() {
        use crate::mine::site::Contact;
        let (mut host,mut tv)=(Link::default(),Link::default());
        let (mut a,mut b)=(Space::new_link(1),Space::new_link(1));
        let (mut left,mut right)=(Sound::default(),Sound::default());
        let mut joins=0;
        let mut first=false;
        let mut done=false;
        for frame in 0..5400 {
            let now=f64::from(frame)/20.;
            let join=a.guard.active() && a.guard.waves>joins;
            if join {joins+=1;}
            let pause=a.guard.confirmed() && !first;
            first|=pause;
            host.sample(DeviceInput::default());
            tv.sample(DeviceInput {device:Device::Remote as u32,
                buttons:if join {button::PLAY_PAUSE} else {0},pressed:if join {button::CLICK} else {0},..Default::default()});
            let before=a.time;
            assert!(host.receive(&mut a,&mut left,true,&tv.packet(&mut b,&mut right,false,now,pause)));
            assert!(tv.receive(&mut b,&mut right,false,&host.packet(&mut a,&mut left,true,now,false)));
            if pause {assert_eq!(before,a.time);}
            assert_eq!(a.guard,b.guard);
            assert_eq!(a.shift,b.shift);
            if join {assert_eq!(a.guard.escort,[false,true]);}
            let shift=a.shift.as_ref().unwrap();
            assert!(shift.balance().conserved());
            if shift.watch.contact!=Contact::Clear {assert!(shift.loaded());}
            if joins==2 && !a.guard.active() && !shift.loaded() {
                assert_eq!(a.cell.as_ref().unwrap().delivered,100);
                assert_eq!(a.guard.escort,[false;2]);
                done=true;
                break;
            }
        }
        assert!(first && done);
        assert_eq!(a.banked_ore,0);
    }

    #[test]
    fn opposite_cutter_runs_with_and_without_cover() {
        let mut unattended=0.;
        for cover in [false,true] {
            let (mut host,mut tv)=(Link::default(),Link::default());
            let (mut a,mut b)=(Space::new_link(1),Space::new_link(1));
            let (mut left,mut right)=(Sound::default(),Sound::default());
            let mut peak=0;
            let mut first_lock=None;
            for frame in 0..6100 {
                let now=f64::from(frame)/20.;
                if cover {
                    host.sample(cover_sticks(&a,0));
                    tv.sample(cover_sticks(&b,1));
                }
                assert!(host.receive(&mut a,&mut left,true,&tv.packet(&mut b,&mut right,false,now,false)));
                assert!(tv.receive(&mut b,&mut right,false,&host.packet(&mut a,&mut left,true,now,false)));
                assert_eq!(a.guard,b.guard);
                assert_eq!(a.shift,b.shift);
                if a.guard.waves!=2 {continue;}
                if let Some((n,_))=a.guard.warning() {
                    peak=peak.max(n);
                    first_lock.get_or_insert(frame);
                }
                if a.cell.as_ref().unwrap().delivered==100 {break;}
            }
            println!("cover={cover} peak={peak} lock={first_lock:?} time={} hits={} breaks={:?} scores={:?}",a.time,a.guard.damage,a.guard.breaks,a.guard.scores);
            assert_eq!(a.cell.as_ref().unwrap().delivered,100);
            assert_eq!(a.shift.as_ref().unwrap().lots().len(),5);
            assert!(a.shift.as_ref().unwrap().balance().conserved());
            assert!(first_lock.is_some());
            if cover {
                assert!(a.time<unattended);
                assert!(a.guard.scores.iter().all(|n| *n>0));
                assert_eq!(a.guard.damage,0);
                assert!(a.guard.breaks.iter().all(|n| *n>0));
            } else {
                unattended=a.time;
                assert_eq!(peak,2);
                assert!(a.guard.damage>0);
            }
        }
    }

    #[test]
    fn two_clocks_one_rock() {
        let (mut host, mut tv) = (Link::default(), Link::default());
        let (mut a, mut b) = (Space::new_link(1), Space::new_link(1));
        for s in [&mut a, &mut b] {
            let v = s.veins[0];
            s.pods[0].ship.pos = v.pos + v.normal * 16.0;
            s.pods[0].ship.att = Quat::look(-v.normal, V3::UP);
        }
        let (mut host_sound, mut tv_sound) = (Sound::default(), Sound::default());
        let start = b.pods[1].ship.pos;
        assert!(host.packet(&mut a, &mut host_sound, true, 0.0, false).is_empty());
        for i in 1..=360 {
            let now = f64::from(i) / 120.0;
            host.sample(DeviceInput { device: Device::Keyboard as u32, keys: key::SPACE, ..Default::default() });
            if i % 4 == 1 {
                tv.sample(DeviceInput { device: Device::Pad as u32, left: [0.7, 0.0],
                    pressed: if i == 5 { button::Y } else { 0 }, ..Default::default() });
                let packet = tv.packet(&mut b, &mut tv_sound, false, now, (241..281).contains(&i));
                assert!(host.receive(&mut a, &mut host_sound, true, &packet));
            }
            let before = a.time;
            let packet = host.packet(&mut a, &mut host_sound, true, now, false);
            assert!(tv.receive(&mut b, &mut tv_sound, false, &packet));
            if (241..281).contains(&i) { assert_eq!(a.time, before); }
            assert_eq!(a.time, b.time);
            for seat in 0..2 {
                assert_eq!(a.pods[seat].ship.pos, b.pods[seat].ship.pos);
                assert_eq!(a.pods[seat].ship.att, b.pods[seat].ship.att);
                assert_eq!(a.pods[seat].cargo_ore, b.pods[seat].cargo_ore);
            }
            assert_eq!(a.rock.carve_count(), b.rock.carve_count());
            assert_eq!(a.contract, b.contract);
        }
        assert!(!b.veins[0].alive && b.rock.carve_count() > 0);
        assert!((a.pods[1].ship.pos - start).length() > 1.0);
        assert_eq!(a.pods[1].tool, super::super::rules::Tool::Beam.flip());
        assert_eq!((host.seat, tv.seat), (0, 1));
    }

    #[test]
    fn first_contract_flies_from_the_pad_to_the_face_and_home() {
        let (mut mac, mut tv) = (Link::default(), Link::default());
        let (mut a, mut b) = (Space::new_link(1), Space::new_link(1));
        let (mut local, mut remote) = (Sound::default(), Sound::default());
        let targets = [a.objective_for(0), a.objective_for(1)];
        assert_ne!(targets[0].0, targets[1].0);
        for (pilot, (at, label)) in a.pods.iter().zip(targets) {
            assert_eq!(label, "GOLD");
            let delta = at - pilot.ship.pos;
            assert!(delta.length() < 94.0 && pilot.ship.att.forward().dot(delta.unit()) > 0.999);
            assert!((a.rock.reach(pilot.ship.pos, delta.unit(), 95.0) - delta.length()).abs() < 1.0);
        }
        // Both pilots hold the beam, ease forward, then back out once the ore is aboard.
        let mut returning = false;
        for i in 0..900 {
            let now = f64::from(i) / 60.0;
            let progress = (a.pods[0].ship.pos - a.objective_for(0).0).length();
            let ahead = if returning { -0.38 } else if i < 30 { 0.0 } else if progress > 24.0 { 0.27 } else { 0.0 };
            let controls = DeviceInput { device: Device::Pad as u32, left: [0.0, ahead],
                triggers: [0.0, f32::from((6..30).contains(&i))], ..Default::default() };
            mac.sample(controls);
            tv.sample(controls);
            let input = tv.packet(&mut b, &mut remote, false, now, false);
            assert!(mac.receive(&mut a, &mut local, true, &input));
            let batch = mac.packet(&mut a, &mut local, true, now, false);
            assert!(tv.receive(&mut b, &mut remote, false, &batch));
            assert_eq!(a.shift,b.shift);
            let audit = a.shift.as_ref().unwrap().balance();
            assert!(audit.conserved());
            for seat in 0..2 {
                assert_eq!(audit.holds_kg[seat],20*u64::from(a.pods[seat].cargo_ore));
            }
            if !returning && a.pods.iter().all(|p| p.cargo_ore == 6) {
                assert_eq!(a.objective_for(0).1, "HOME");
                assert_eq!(a.objective_for(1).1, "HOME");
                returning = true;
            }
            assert_eq!(a.banked_ore, b.banked_ore);
            if a.banked_ore == 12 { break; }
        }
        assert_eq!(a.banked_ore, 12, "loads {:?}, left {}, target {:?}, returning {returning}",
            a.pods.iter().map(|p| p.cargo_ore).collect::<Vec<_>>(), a.ore_chunks.len(), a.objective_for(0));
        assert_eq!(b.contract.unwrap().number, 2);
        assert!(a.wide_beam && b.wide_beam);
        let mine=a.shift.as_ref().unwrap();
        assert_eq!(mine.lots().len(),6);
        assert_eq!(mine.balance().released_kg,240);
        assert!(mine.lots().iter().all(|lot| lot.district==crate::mine::site::District::Apron &&
            lot.custody==crate::mine::site::Custody::Received(crate::mine::site::Port::Home)));
        use guns_audio::Cue;
        for sound in [local,remote] {
            let counts = sound.heard().counts;
            assert_eq!(counts[Cue::SeamBreak as usize],1.);
            assert!(counts[Cue::OreLatch as usize]>=1.);
            assert_eq!(counts[Cue::BayRelease as usize],1.);
            assert!(counts[Cue::FreightReceipt as usize]>=1.);
            assert_eq!(counts[Cue::Choose as usize],0.);
        }
    }

    #[test]
    fn fly_below_the_rim_and_deliver_a_second_load_on_sticks() {
        haul_on_sticks(true);
    }

    #[test]
    fn fly_a_branch_and_return_on_sticks() {
        haul_on_sticks(false);
    }

    fn haul_on_sticks(deep: bool) {
        let (mut host, mut guest) = (Link::default(), Link::default());
        let (mut a, mut b) = (Space::new_link(1), Space::new_link(1));
        let (mut sound_a, mut sound_b) = (Sound::default(), Sound::default());
        if deep {
            // Simulate an exhausted hoist and vent, leaving the original deep haul intact.
            for s in [&mut a,&mut b] { s.veins.drain(24..26); }
        }
        let mut opened = false;
        let mut deepest: f64 = 0.0;
        let mut arrived = false;
        for frame in 0..7_200 {
            let now = f64::from(frame) / 60.0;
            let pod = &a.pods[0];
            let (target, name) = a.objective_for(0);
            let delta = target - pod.ship.pos;
            let distance = delta.length();
            let local = pod.ship.att.unrotate(delta.unit_or(V3::FORWARD));
            let depth = (a.rock.mouth - pod.ship.pos).dot(a.rock.mouth_out);
            deepest = deepest.max(depth);
            if frame % 60 == 0 {
                println!("{frame} {name} {distance:.1} depth {depth:.1} aim {:.2} cargo {} bank {}",local.z,pod.cargo_ore,a.banked_ore);
            }
            let mut hands = DeviceInput { device: Device::Pad as u32, ..Default::default() };
            if !opened {
                hands.triggers[1] = f32::from((6..30).contains(&frame));
                hands.left[1] = if arrived { -0.38 } else if frame >= 30 && distance > 24.0 { 0.27 } else { 0.0 };
                guest.sample(hands);
            } else {
                // Only steer from the displayed marker. The other pod waits at the dock.
                guest.sample(DeviceInput { device: Device::Pad as u32, ..Default::default() });
                let axis = |v: f64| if v.abs() < 0.002 { 0.0 } else { (v.signum() * 0.16 + 1.3 * v).clamp(-1.0, 1.0) as f32 };
                hands.right = [axis(guns_core::math::atan2(local.x, local.z)), axis(guns_core::math::asin(local.y))];
                let seam = matches!(name, "COBALT" | "GOLD" | "EMERALD" | "PLATINUM");
                hands.triggers[1] = f32::from(seam && distance < 72.0 && local.z > 0.9999);
                if local.z > 0.95 && !(seam && distance < 55.0 || name == "SCOOP" && distance < 25.0) {
                    hands.left[1] = if distance > 85.0 { 0.78 } else { 0.44 };
                }
            }
            host.sample(hands);
            let input = guest.packet(&mut b, &mut sound_b, false, now, false);
            assert!(host.receive(&mut a, &mut sound_a, true, &input));
            let batch = host.packet(&mut a, &mut sound_a, true, now, false);
            assert!(guest.receive(&mut b, &mut sound_b, false, &batch));
            arrived |= a.pods.iter().all(|p| p.cargo_ore == 6);
            opened |= a.banked_ore >= 12;
            assert_eq!(a.pods[0].ship.pos, b.pods[0].ship.pos);
            if a.banked_ore >= 21 { break; }
        }
        assert!(deepest > if deep { 400.0 } else { 60.0 }, "depth {deepest}");
        assert!(a.banked_ore >= 21, "bank {}", a.banked_ore);
        assert_eq!(a.banked_ore, b.banked_ore);
    }

    #[test]
    fn both_pilots_fly_the_archways_loaded_and_empty() {
        let (mut host,mut guest) = (Link::default(),Link::default());
        let (mut a,mut b) = (Space::new_link(1),Space::new_link(1));
        a.restore_bank(12);
        let (mut sa,mut sb) = (Sound::default(),Sound::default());
        let mut crossed = [[false;2];2];
        let mut picked = [false;2];
        let up = a.rock.mouth_out;
        let f = -a.rock.bores[0].across.reject(up).unit();
        let side = up.cross(f);
        for frame in 0..3600 {
            let now = f64::from(frame)/60.;
            for (i,link) in [&mut host,&mut guest].into_iter().enumerate() {
                let pod = &a.pods[i];
                let q = pod.ship.pos-a.rock.mouth;
                let loaded = pod.cargo_ore>=9;
                picked[i] |= loaded;
                if (q.dot(f)-46.).abs()<3. && (15.0..60.0).contains(&q.dot(up))
                    && q.dot(side)*(if i==0 { -1. } else { 1. })>52. {
                    crossed[i][usize::from(loaded)] = true;
                }
                if frame%180==0 {
                    println!("{frame} seat {i} {} at {:?} cargo {} bank {}",a.objective_for(i).1,
                        (q.dot(side),q.dot(f),q.dot(up)),pod.cargo_ore,a.banked_ore);
                }
                link.sample(freight_sticks(&a,i,&mut picked[i]));
            }
            let input = guest.packet(&mut b,&mut sb,false,now,false);
            assert!(host.receive(&mut a,&mut sa,true,&input));
            let batch = host.packet(&mut a,&mut sa,true,now,false);
            assert!(guest.receive(&mut b,&mut sb,false,&batch));
            assert_eq!(a.banked_ore,b.banked_ore);
            for i in 0..2 {
                assert_eq!(a.pods[i].ship.pos,b.pods[i].ship.pos);
            }
            if a.banked_ore>=30 { break; }
        }
        assert_eq!(crossed,[[true,true];2]);
        assert!(a.banked_ore>=30);
        assert_eq!(b.contract.unwrap().number,3);
    }

    #[test]
    fn split_the_belt_and_fly_both_loads_through_freight() {
        let (mut host,mut guest) = (Link::default(),Link::default());
        let (mut a,mut b) = (Space::new_link(1),Space::new_link(1));
        a.restore_bank(30);
        let (mut sa,mut sb) = (Sound::default(), Sound::default());
        assert_eq!(a.objective_for(0).1,"WEST BELT");
        assert_eq!(a.objective_for(1).1,"EAST BELT");
        let mut reached = [false;2];
        for frame in 0..5400 {
            let now = f64::from(frame)/60.;
            for (i,link) in [&mut host,&mut guest].into_iter().enumerate() {
                link.sample(freight_sticks(&a,i,&mut reached[i]));
            }
            let input = guest.packet(&mut b,&mut sb,false,now,false);
            assert!(host.receive(&mut a,&mut sa,true,&input));
            let batch = host.packet(&mut a,&mut sa,true,now,false);
            assert!(guest.receive(&mut b,&mut sb,false,&batch));
            assert_eq!(a.banked_ore,b.banked_ore);
            if a.banked_ore>=54 { break; }
        }
        assert_eq!(reached,[true,true]);
        assert_eq!(a.banked_ore,54);
        assert_eq!(b.contract.unwrap().number,4);
    }

    #[test]
    fn malformed_controls_cannot_advance_a_shift() {
        let mut link = Link::default();
        let mut sound = Sound::default();
        let mut s = Space::new_link(1);
        assert!(!link.receive(&mut s, &mut sound, false, &[13; 6 + 2 * SIZE]));
        assert!(!link.receive(&mut s, &mut sound, true, &[0; 6]));
        let mut bad = [0; 1 + SIZE];
        bad[21..25].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(!link.receive(&mut s, &mut sound, true, &bad));
        assert!(!link.ready);
        assert_eq!(s.time, 0.0);
    }
}
