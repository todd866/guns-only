//! A Mine Link watch can stand down without closing the lease. Only the host
//! writes the log. Restore into a fresh Space, never onto a live ledger.
use super::*;
#[cfg(not(target_arch="wasm32"))]
use crate::mine::site::{Agent,Custody,KG_PER_UNIT,Lot,Mode,Run};

pub(crate) const LIMIT:usize=48*1024;
#[cfg(not(target_arch="wasm32"))]
const RUNS:[Run;3]=[Run::Apron,Run::West,Run::East];
#[cfg(not(target_arch="wasm32"))]
const PORTS:[Port;4]=[Port::Home,Port::Ship,Port::Rig,Port::Freight];

#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub(crate) enum Departure {
    Release,
    Parked,
    #[default]
    Flying,
}

impl Departure {
    pub(in crate::mine) fn accept(&mut self,hands:DeviceInput)->DeviceInput {
        let command=hands.buttons|hands.pressed|hands.keys|hands.keys_pressed!=0 ||
            hands.left.into_iter().chain(hands.right).chain(hands.triggers).any(|a|a.abs()>0.18);
        *self=match (*self,command) {
            (Self::Release,false)=>Self::Parked,
            (Self::Parked,true)=>Self::Flying,
            _=>*self,
        };
        if *self==Self::Flying {hands} else {DeviceInput::default()}
    }
}

#[derive(Default)]
pub(crate) struct Log(pub Vec<u8>);

impl Log {
    pub fn read(saved:&[u8])->Self {
        let Some(hex)=std::str::from_utf8(saved).ok().and_then(|s|s.lines().find_map(|l|l.strip_prefix("mine-log ")))
            else {return Self::default()};
        if !hex.len().is_multiple_of(2) || hex.len()>2*LIMIT || !hex.is_ascii() {return Self::default();}
        let bytes:Result<Vec<u8>,_>=(0..hex.len()).step_by(2).map(|i|u8::from_str_radix(&hex[i..i+2],16)).collect();
        Self(bytes.unwrap_or_default())
    }
    pub fn line(&self)->String {
        use std::fmt::Write;
        if self.0.is_empty() {return String::new();}
        let mut line=String::from("mine-log ");
        for byte in &self.0 {write!(line,"{byte:02x}").unwrap();}
        line.push('\n');
        line
    }
}

// A check for damaged or incomplete records, not an authentication token.
#[cfg(not(target_arch="wasm32"))]
fn check(bytes:&[u8])->u32 {
    bytes.iter().fold(2166136261,|v,b|(v^u32::from(*b)).wrapping_mul(16777619))
}

#[cfg(not(target_arch="wasm32"))]
#[derive(Default)]
struct Writer(Vec<u8>);
#[cfg(not(target_arch="wasm32"))]
impl Writer {
    fn byte(&mut self,n:u8) {self.0.push(n);}
    fn count(&mut self,n:usize) {self.0.extend((n as u16).to_le_bytes());}
    fn word(&mut self,n:u32) {self.0.extend(n.to_le_bytes());}
    fn number(&mut self,n:f64) {self.0.extend(n.to_le_bytes());}
    fn point(&mut self,v:V3) {for x in [v.x,v.y,v.z] {self.number(x);}}
    fn ship(&mut self,s:&Ship) {
        self.point(s.pos);
        for x in [s.att.w,s.att.x,s.att.y,s.att.z] {self.number(x);}
    }
    fn ids<'a>(&mut self,list:impl ExactSizeIterator<Item=&'a LotId>) {
        self.count(list.len());
        for i in list {self.count(i.0);}
    }
}

#[cfg(not(target_arch="wasm32"))]
struct Reader<'a>(&'a [u8]);
#[cfg(not(target_arch="wasm32"))]
impl Reader<'_> {
    fn take<const N:usize>(&mut self)->Option<[u8;N]> {
        let (bytes,tail)=self.0.split_first_chunk()?;
        self.0=tail;
        Some(*bytes)
    }
    fn byte(&mut self)->Option<u8> {Some(self.take::<1>()?[0])}
    fn flag(&mut self)->Option<bool> {match self.byte()? {0=>Some(false),1=>Some(true),_=>None}}
    fn count(&mut self,max:usize)->Option<usize> {
        let n=usize::from(u16::from_le_bytes(self.take()?));
        (n<=max).then_some(n)
    }
    fn word(&mut self,max:u32)->Option<u32> {
        let n=u32::from_le_bytes(self.take()?);
        (n<=max).then_some(n)
    }
    fn number(&mut self,max:f64)->Option<f64> {
        let n=f64::from_le_bytes(self.take()?);
        (n.abs()<=max).then_some(n)
    }
    fn point(&mut self)->Option<V3> {Some(v3(self.number(1e9)?,self.number(1e9)?,self.number(1e9)?))}
    fn ship(&mut self)->Option<Ship> {
        let p=self.point()?;
        let q=Quat::new(self.number(1.01)?,self.number(1.01)?,self.number(1.01)?,self.number(1.01)?);
        if (q.dot(q)-1.).abs()>0.001 {return None;}
        // Park on loss of signal. Never resume thrust or an unattended trigger.
        let mut ship=Ship::new(p,q);
        ship.att=q;
        Some(ship)
    }
}

// Material changes commit on their batch. Otherwise park the moving ships
// every five seconds. Training never replaces the operational ships.
#[cfg(not(target_arch="wasm32"))]
#[derive(PartialEq,Eq)]
pub(crate) struct Stamp {
    lease:u32, bank:u32, cuts:usize, vein_hp:u32, free:usize, lots:usize, holds:[u32;2],
    next:[usize;3], active:Run, pending:Option<Run>, sorted:u64, repair:u32, cleared:u32, interval:u64,
}

#[cfg(not(target_arch="wasm32"))]
impl Space {
    pub(crate) fn stamp(&self)->Option<Stamp> {
        if self.drill.active() {return None;}
        let c=self.cell.as_ref()?;
        let s=self.shift.as_ref()?;
        Some(Stamp {lease:self.lease,bank:self.banked_ore,cuts:self.rock.carve_count(),
            vein_hp:self.veins.iter().filter(|v|v.alive).map(|v|v.hp as u32).sum(),
            free:self.ore_chunks.len(),lots:s.lots.len(),holds:[self.pods[0].cargo_ore,self.pods[1].cargo_ore],
            next:RUNS.map(|r|c.left(r)),active:c.active,pending:c.pending,sorted:s.plant.work_kj,
            repair:self.guard.repair.div_ceil(guns_core::TICK_HZ),cleared:self.guard.waves-u32::from(self.guard.active()),
            interval:(self.time/5.) as u64})
    }

    pub(crate) fn record(&self)->Option<Vec<u8>> {
        let c=self.cell.as_ref()?;
        let s=self.shift.as_ref()?;
        if self.drill.active() {return None;}
        let mut w=Writer::default();
        w.byte(1);
        w.word(self.banked_ore);
        w.word(self.lease);
        w.0.extend(self.shipped_g.to_le_bytes());
        let cuts=self.rock.cuts();
        w.count(cuts.len());
        for cut in cuts {w.point(cut.pos); w.number(cut.radius);}
        w.count(self.veins.len());
        for v in &self.veins {w.byte(if v.alive {v.hp as u8} else {0});}
        for p in &self.pods {w.ship(&p.ship);}
        w.ship(&c.shuttle);
        w.byte(c.active as u8);
        w.byte(c.pending.map_or(0,|r|r as u8));
        w.byte(u8::from(c.via));
        w.word(c.latch);
        for strip in &c.strips {w.count(strip.next); w.point(strip.head);}
        w.word(self.guard.waves-u32::from(self.guard.active()));
        w.word(self.guard.repair);
        w.word(s.tick);
        w.word(s.plant.charge_kj);
        w.word(s.plant.heat_kj);
        w.byte(s.plant.mode as u8);
        w.count(s.lots.len());
        for lot in &s.lots {
            // Refer to the immutable survey. Neither mass nor grade comes
            // from a packet, and a pilot can never create a cutter receipt.
            match lot.cutter {
                Agent::Pilot(i)=>{
                    w.byte(i as u8);
                    w.count(self.veins.iter().position(|v|v.pos==lot.origin)?);
                }
                Agent::Cutter=>{
                    w.byte(2);
                    let r=RUNS.into_iter().find(|r|r.source().0==lot.district)?;
                    w.byte(r as u8);
                    w.count(c.strips[r as usize].faces.iter().position(|f|*f==lot.origin)?);
                }
                Agent::Hauler=>return None,
            }
            w.byte(match lot.carrier {None=>0,Some(Agent::Pilot(i))=>1+i as u8,Some(Agent::Hauler)=>3,_=>return None});
            w.byte(match lot.custody {
                Custody::Free=>0,Custody::Lost=>1,Custody::Hold(i)=>2+i as u8,Custody::Hauler=>4,
                Custody::Received(p)=>5+p as u8,Custody::Sorted(p)=>9+p as u8,
            });
            w.byte(lot.sorted_kg as u8);
        }
        for ids in &s.holds {w.ids(ids.iter());}
        w.ids(s.queue.iter());
        w.count(self.ore_chunks.len());
        for ore in &self.ore_chunks {
            w.count(ore.lot?.0);
            w.point(ore.pos);
            w.point(ore.vel);
            w.number(ore.life);
        }
        w.word(check(&w.0));
        (w.0.len()<=LIMIT).then_some(w.0)
    }

    pub(crate) fn reopen(bytes:&[u8],bank:u32)->Option<Self> {
        let (data,sum)=bytes.split_last_chunk::<4>()?;
        if bytes.len()>LIMIT || check(data)!=u32::from_le_bytes(*sum) {return None;}
        let mut r=Reader(data);
        if r.byte()?!=1 || r.word(u32::MAX)?!=bank {return None;}
        let lease=r.word(u32::MAX)?;
        if lease==0 {return None;}
        let mut yard=Self::new_link(seed(lease));
        yard.lease=lease;
        yard.departure=[Departure::Release;2];
        yard.shipped_g=u64::from_le_bytes(r.take()?);
        yard.restore_bank(bank);
        for _ in 0..r.count(512)? {
            let pos=r.point()?;
            let radius=r.number(18.)?;
            if radius<3. || !yard.rock.carve(pos,radius) {return None;}
        }
        if r.count(64)?!=yard.veins.len() {return None;}
        for vein in &mut yard.veins {
            vein.hp=f64::from(r.byte()?);
            if vein.hp>vein.max_hp {return None;}
            vein.alive=vein.hp>0.;
        }
        for p in &mut yard.pods {
            p.ship=r.ship()?;
            p.was=(p.ship.pos,p.ship.att);
        }
        let c=yard.cell.as_mut()?;
        let s=yard.shift.as_mut()?;
        c.shuttle=r.ship()?;
        c.previous=(c.shuttle.pos,c.shuttle.att);
        c.active = *RUNS.get(r.byte()? as usize)?;
        c.pending=match r.byte()? {0=>None,1=>Some(Run::West),2=>Some(Run::East),_=>return None};
        c.via=r.flag()?;
        c.latch=r.word(c.dwell()-1)?;
        for strip in &mut c.strips {
            strip.next=r.count(strip.faces.len())?;
            strip.head=r.point()?;
        }
        yard.guard.waves=r.word(2)?;
        yard.guard.repair=r.word(18*guns_core::TICK_HZ)?;
        s.radiator=yard.shipped_g>=super::super::site::SHIPMENT_G;
        s.tick=r.word(guns_core::TICK_HZ-1)?;
        s.plant.charge_kj=r.word(600)?;
        s.plant.heat_kj=r.word(120)?;
        if s.plant.charge_kj<120 {return None;}
        s.plant.mode = *[Mode::Idle,Mode::Sorting,Mode::Cooling,Mode::Reserve].get(r.byte()? as usize)?;
        let len=r.count(4*yard.veins.len()+14)?;
        let mut split=vec![0;yard.veins.len()];
        let mut taken=[[false;6];3];
        let mut credited=0;
        for i in 0..len {
            let who=r.byte()?;
            let (district,origin,marker,cutter,feed_kg)=match who {
                0|1=>{
                    let key=r.count(yard.veins.len()-1)?;
                    let v=&yard.veins[key];
                    split[key]+=1;
                    if v.alive || split[key]>if v.kind.value()<=2 {3} else {4} {return None;}
                    (v.district,v.pos,v.kind,Agent::Pilot(who as usize),v.kind.value()*KG_PER_UNIT)
                }
                2=>{
                    let run=*RUNS.get(r.byte()? as usize)?;
                    let strip=&c.strips[run as usize];
                    let site=r.count(strip.faces.len()-1)?;
                    if std::mem::replace(&mut taken[run as usize][site],true) {return None;}
                    let carrier=site==strip.next && c.active==run;
                    if carrier {
                        if s.cassette.replace(LotId(i)).is_some() {return None;}
                    } else if site<strip.next {c.delivered+=KG_PER_UNIT;}
                    else {return None;}
                    let (district,marker)=run.source();
                    let p=strip.faces[site];
                    if yard.rock.field(p,0.)<0.5 {return None;}
                    (district,p,marker,Agent::Cutter,KG_PER_UNIT)
                }
                _=>return None,
            };
            let carrier=match r.byte()? {0=>None,1=>Some(Agent::Pilot(0)),2=>Some(Agent::Pilot(1)),3=>Some(Agent::Hauler),_=>return None};
            let custody=match r.byte()? {
                0=>Custody::Free,1=>Custody::Lost,2=>Custody::Hold(0),3=>Custody::Hold(1),4=>Custody::Hauler,
                n @ 5..=8=>Custody::Received(PORTS[n as usize-5]),n @ 9..=12=>Custody::Sorted(PORTS[n as usize-9]),
                _=>return None,
            };
            let sorted_kg=u32::from(r.byte()?);
            let receipt=matches!(custody,Custody::Received(_)|Custody::Sorted(_));
            if sorted_kg>feed_kg || (!receipt && sorted_kg!=0) ||
                matches!(custody,Custody::Sorted(_))!=(sorted_kg==feed_kg) {return None;}
            if who==2 {
                if carrier!=Some(Agent::Hauler) {return None;}
                if s.cassette==Some(LotId(i)) {
                    if custody!=Custody::Hauler {return None;}
                } else if !matches!(custody,Custody::Received(Port::Home)|Custody::Sorted(Port::Home)) {return None;}
            } else {
                match custody {
                    Custody::Free|Custody::Lost if carrier.is_none()=>(),
                    Custody::Hold(seat) if carrier==Some(Agent::Pilot(seat))=>(),
                    _ if receipt && matches!(carrier,Some(Agent::Pilot(_)))=>credited+=feed_kg/KG_PER_UNIT,
                    _=>return None,
                }
            }
            let lot=Lot {district,origin,marker,cutter,carrier,custody,feed_kg,sorted_kg};
            let grams=u64::from(sorted_kg*lot.concentrate_per_kg());
            s.plant.concentrate_g+=grams;
            s.plant.residue_g+=1000*u64::from(sorted_kg)-grams;
            s.plant.work_kj+=24*u64::from(sorted_kg);
            s.lots.push(lot);
        }
        if credited>bank || (s.loaded() && c.latch>0) {return None;}
        // Each non-terminal parcel occurs in one and only one live list.
        let mut seen=vec![false;len];
        let mut unique=|r:&mut Reader|->Option<LotId> {
            let i=r.count(len.checked_sub(1)?)?;
            (!std::mem::replace(&mut seen[i],true)).then_some(LotId(i))
        };
        for (seat,hold) in s.holds.iter_mut().enumerate() {
            let p=&mut yard.pods[seat];
            for _ in 0..r.count(HOLD as usize)? {
                let id=unique(&mut r)?;
                let lot=&s.lots[id.0];
                if lot.custody!=Custody::Hold(seat) {return None;}
                hold.push(id);
                p.cargo_ore+=lot.feed_kg/KG_PER_UNIT;
            }
            if p.cargo_ore>HOLD {return None;}
            p.ship.mass=Contract::mass(p.cargo_ore);
        }
        for j in 0..r.count(len)? {
            let id=unique(&mut r)?;
            let lot=&s.lots[id.0];
            if !matches!(lot.custody,Custody::Received(_)) || (j!=0 && lot.sorted_kg>0) {return None;}
            s.queue.push_back(id);
        }
        for _ in 0..r.count(len)? {
            let id=unique(&mut r)?;
            let lot=&s.lots[id.0];
            if lot.custody!=Custody::Free {return None;}
            let (pos,vel,life)=(r.point()?,r.point()?,r.number(90.)?);
            if life<=0. {return None;}
            yard.ore_chunks.push(OreChunk {lot:Some(id),pos,vel,att:Quat::IDENTITY,kind:lot.marker,value:lot.marker.value(),life});
        }
        for (i,lot) in s.lots.iter().enumerate() {
            if seen[i]!=matches!(lot.custody,Custody::Received(_)|Custody::Free|Custody::Hold(_)) {return None;}
        }
        if !r.0.is_empty() || !s.balance().conserved() {return None;}
        c.shuttle.mass=Contract::mass(u32::from(s.loaded()));
        let line=format!("LEASE {:02}   /   {} CUTS   /   {:.1} KG PRODUCT   /   RESUMED",
            lease,yard.rock.carve_count(),s.plant.concentrate_g as f64/1000.);
        yard.sync_from_pod0();
        yard.post_feed(line);
        Some(yard)
    }
}

pub(super) fn seed(lease:u32)->u64 { [1,2,3][((lease-1)%3) as usize] }

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Device,button as btn,key as keys};

    fn cycle(s:&Space)->Space {
        let bytes=s.record().unwrap();
        assert!(bytes.len()<LIMIT);
        let yard=Space::reopen(&bytes,s.banked_ore).unwrap();
        assert_eq!(yard.record().unwrap(),bytes);
        assert_eq!(yard.rock.cuts(),s.rock.cuts());
        assert_eq!(yard.shift.as_ref().unwrap().balance(),s.shift.as_ref().unwrap().balance());
        assert_eq!(yard.shift.as_ref().unwrap().lots(),s.shift.as_ref().unwrap().lots());
        yard
    }

    #[test]
    fn no_receipt_or_cut_can_be_replayed_twice() {
        let mut s=Space::new_link(1);
        let v=s.veins.last().unwrap().pos;
        s.fracture_veins_near(v,1.,0);
        s.fracture_veins_near(v,1.,0);
        assert_eq!(s.ore_chunks.len(),3);
        let mut s=cycle(&s);
        let parcel=s.ore_chunks.remove(1).lot.unwrap();
        assert!(s.shift.as_mut().unwrap().capture(parcel,1));
        s.pods[1].cargo_ore=2;
        let mut s=cycle(&s);
        assert_eq!(s.pods[1].cargo_ore,2);
        assert_eq!(s.shift.as_mut().unwrap().receive(1,Port::Ship),40);
        s.pods[1].cargo_ore=0;
        s.banked_ore=2;
        let mut s=cycle(&s);
        let bytes=s.record().unwrap();
        for n in 0..bytes.len() {
            assert!(Space::reopen(&bytes[..n],2).is_none());
        }
        assert!(Space::reopen(&bytes,3).is_none());
        let mut damaged=bytes;
        damaged[10]^=1;
        assert!(Space::reopen(&damaged,2).is_none());
        let shift=s.shift.as_mut().unwrap();
        assert_eq!(shift.receive(1,Port::Ship),0);
        shift.queue.push_back(parcel);
        assert!(Space::reopen(&s.record().unwrap(),2).is_none());
    }

    #[test]
    fn held_triggers_cannot_launch_either_pod_on_rejoin() {
        let mut s=cycle(&Space::new_link(1));
        let start=[s.pods[0].ship.pos,s.pods[1].ship.pos];
        let stuck=DeviceInput {device:Device::Keyboard as u32,keys:keys::SPACE|keys::W,..Default::default()};
        let remote=DeviceInput {device:Device::Remote as u32,buttons:btn::CLICK,..Default::default()};
        let ring=DeviceInput {buttons:0,left:[0.04,0.02],..remote};
        for frame in 0..300 {
            let held=frame<60;
            s.read_all(&[Some(if held {stuck} else {Default::default()}),Some(if held {remote} else {ring})]);
            s.tick();
            assert_eq!(s.rock.carve_count(),0);
            assert_eq!([s.pods[0].ship.pos,s.pods[1].ship.pos],start);
        }
        assert_eq!(s.departure,[Departure::Parked;2]);
        s.read_all(&[Some(stuck),Some(ring)]);
        for _ in 0..30 {s.tick();}
        assert_ne!(s.pods[0].ship.pos,start[0]);
        assert_eq!(s.pods[1].ship.pos,start[1]);
        assert!(s.rock.carve_count()>0);
        s.read_all(&[None,Some(DeviceInput {left:[0.4,0.],..ring})]);
        s.tick();
        assert_ne!(s.pods[1].ship.pos,start[1]);
    }

    #[test]
    fn resuming_a_raid_keeps_the_receiver_locked_until_safe() {
        let mut s=Space::new_link(1);
        let mut reopened=false;
        let mut repair=false;
        for _ in 0..165*guns_core::TICK_HZ {
            s.guard_tick();
            s.step_cell();
            s.beams.clear();
            s.shift.as_mut().unwrap().advance(&s.rock,s.sun);
            if !reopened && s.guard.confirmed() {
                s=cycle(&s);
                assert_eq!(s.guard.waves,0);
                assert!(s.shift.as_ref().unwrap().loaded());
                reopened=true;
                s.guard_tick();
                assert!(s.guard.active());
            }
            // Inject receiver damage independently of how well the guns defend the approach.
            if reopened && s.guard.active() {s.guard.repair=18*guns_core::TICK_HZ;}
            if reopened && !repair && s.guard.repair>0 && !s.guard.active() {
                s=cycle(&s);
                assert!(s.guard.repair>0 && s.guard.waves==1);
                repair=true;
            }
            if s.cell.as_ref().unwrap().delivered==40 {break;}
        }
        assert!(reopened && repair);
        let s=cycle(&s);
        assert_eq!(s.cell.as_ref().unwrap().delivered,40);
        assert_eq!(s.rock.carve_count(),2);
        assert_eq!(s.shift.as_ref().unwrap().lots.len(),2);
    }

    #[test]
    fn each_lease_can_ship_all_fourteen_parcels_and_advance_by_joint_vote() {
        let mut s=Space::new_link(1);
        for lease in 1..=3 {
            assert_eq!(s.lease,lease);
            assert_eq!(s.rock.seed(),seed(lease));
            let mut west=false;
            let mut east=false;
            for _ in 0..1000*guns_core::TICK_HZ {
                let c=s.cell.as_mut().unwrap();
                if !west {c.pending=Some(Run::West); west=true;}
                if c.delivered==100 && !east {c.pending=Some(Run::East); east=true;}
                s.step_cell();
                s.beams.clear();
                s.shift.as_mut().unwrap().advance(&s.rock,s.sun);
                if s.shift.as_ref().unwrap().plant.concentrate_g==116000 {break;}
            }
            let c=s.cell.as_ref().unwrap();
            let balance=s.shift.as_ref().unwrap().balance();
            assert_eq!(c.delivered,280,"lease {lease} {:?} {:?} {:?} {:?}",c.active,c.shuttle.pos,c.blocked,balance);
            assert_eq!(balance.concentrate_g,116000,"lease {lease} {balance:?}");
            s=cycle(&s);
            s.read_all(&[Some(DeviceInput::default());2]);
            let input=|key| Some(DeviceInput {device:Device::Keyboard as u32,keys_pressed:key,..Default::default()});
            let ring=|button,buttons|Some(DeviceInput {device:Device::Remote as u32,pressed:button,buttons,..Default::default()});
            s.read_all(&[input(keys::I),ring(btn::UP,btn::PLAY_PAUSE)]);
            s.read_all(&[input(keys::SPACE),None]);
            s.step_cell();
            assert_eq!(s.lease,lease);
            assert_eq!(s.renew,[true,false]);
            assert_eq!(cycle(&s).renew,[false;2]);
            s.read_all(&[None,ring(btn::CLICK,0)]);
            s.step_cell();
            assert_eq!(s.lease,lease+1);
            assert_eq!(s.shipped_g,116000*u64::from(lease));
            assert!(s.shift.as_ref().unwrap().radiator);
            assert_eq!(s.banked_ore,0);
            assert_eq!(s.rock.carve_count(),0);
            s=cycle(&s);
        }
    }
}
