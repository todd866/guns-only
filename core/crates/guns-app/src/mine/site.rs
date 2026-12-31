//! One Mine Link shift. A lot is a sealed feedstock parcel, not refined metal.
//! Its index is stable for the shift. Only a receiving station can hand it to
//! the separator. All operating quantities are scenario assumptions in mine-site.md.
use super::{contract::HOLD, rock::Rock, space::OreKind, table::space as n};
use guns_core::V3;
use std::collections::VecDeque;

pub const KG_PER_UNIT: u32 = 20;
pub const KG_PER_HOLD: u32 = HOLD * KG_PER_UNIT;

/// Dispatch lanes share a single numbered cassette. A marker determines
/// separator yield, not the mass capacity of the shuttle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Run { #[default] Apron, West, East }

impl Run {
    pub fn name(self)->&'static str {
        match self {Self::Apron=>"APRON",Self::West=>"WEST",Self::East=>"EAST"}
    }
    pub fn source(self)->(District,OreKind) {
        match self {
            Self::Apron=>(District::Apron,OreKind::Cobalt),
            Self::West=>(District::Claim(0),OreKind::Gold),
            Self::East=>(District::Claim(2),OreKind::Platinum),
        }
    }
    pub fn kg_out(self)->u32 { self.source().1.grade()*KG_PER_UNIT/1000 }
    pub fn dwell(self)->u32 {
        match self { Self::Apron=>18, Self::West=>11, Self::East=>28 }
    }
}

/// Apply an order only at a safe handoff. Opposing requests in the same
/// batch leave the prior reservation alone, irrespective of seat order.
pub(crate) fn reserve(old:Option<Run>,a:Option<Run>,b:Option<Run>)->Option<Run> {
    match (a,b) {
        (None,None)=>old,
        (Some(x),Some(y)) if x!=y=>old,
        (Some(x),_)|(_,Some(x))=>if old==Some(x) {None} else {Some(x)},
    }
}

pub(crate) fn route_at(active:Run,order:Option<Run>,docked:bool,loaded:bool)->Run {
    if docked && !loaded {order.unwrap_or(active)} else {active}
}

pub const SHIPMENT_G:u64=96_000;

/// Two pilots sign off together. No ore in flight or feed in the hopper
/// may disappear when a new survey replaces the old one.
pub(crate) fn release_lease(votes:[bool;2],flight_kg:u64,hopper_kg:u64,product_g:u64,spent:bool)->bool {
    votes==[true;2] && flight_kg==0 && hopper_kg==0 && (product_g>=SHIPMENT_G || spent)
}

/// The first body is the working primary. The four surveyed companion rocks
/// are separate bodies even though the renderer uses a single distance field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body { Primary, Companion(usize) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District { Apron, Shaft, Chamber(usize), Hoist, Vent, Claim(usize) }

impl District {
    pub fn body(self) -> Body {
        match self { Self::Claim(id) => Body::Companion(id), _ => Body::Primary }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port { Home, Ship, Rig, Freight }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty { Apron, Hoist, Vent, Gallery, Survey(usize) }

/// Keep the physical assignments in the order of the eight moving work lights.
pub const TENDERS: [Duty;8] = [Duty::Apron,Duty::Apron,Duty::Hoist,Duty::Vent,
    Duty::Gallery,Duty::Gallery,Duty::Survey(0),Duty::Survey(2)];

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub seed: u64,
    pub companions: [(V3,f64);4],
    pub apron: V3,
    pub works: [V3;8],
    pub receivers: [(Port,V3);4],
}

impl Site {
    pub fn survey(rock:&Rock, home:V3, ship:V3, freight:V3) -> Self {
        Self { seed:rock.seed(),companions:*rock.belt(),apron:rock.mouth,works:rock.works(),
            receivers:[(Port::Home,home),(Port::Ship,ship),(Port::Rig,rock.cavern),(Port::Freight,freight)] }
    }

    /// Bulk estimates only. The field is irregular and the flight model uses
    /// a sphere of equivalent volume, not a recovered density map.
    pub fn bulk_kg(&self) -> f64 { 4.18879*n::AXES.iter().product::<f64>()*n::DENSE }
    pub fn escape_m_s(&self) -> f64 { (2.*n::PULL*n::BALL).sqrt() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LotId(pub(super) usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent { Pilot(usize), Cutter, Hauler }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Custody { Free, Lost, Hold(usize), Hauler, Received(Port), Sorted(Port) }

#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    pub district: District,
    pub origin: V3,
    pub marker: OreKind,
    pub cutter: Agent,
    pub carrier: Option<Agent>,
    pub custody: Custody,
    pub feed_kg: u32,
    pub sorted_kg: u32,
}

impl Lot {
    /// Separator product per kg of bulk feed. No precious-metal purity is
    /// implied by the legacy survey marker. The residual stays contained.
    pub fn concentrate_per_kg(&self) -> u32 {
        self.marker.grade()
    }
}

impl OreKind {
    fn grade(self)->u32 {
        match self {
            OreKind::Cobalt => 300, OreKind::Gold => 400,
            OreKind::Emerald => 200, OreKind::Platinum => 600,
            OreKind::Iridium => 750,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Idle, Sorting, Cooling, Reserve }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plant {
    pub charge_kj: u32,
    pub heat_kj: u32,
    pub mode: Mode,
    pub concentrate_g: u64,
    pub residue_g: u64,
    pub work_kj: u64,
}

impl Default for Plant {
    fn default() -> Self {
        Self { charge_kj:600,heat_kj:0,mode:Mode::Idle,concentrate_g:0,residue_g:0,work_kj:0 }
    }
}

impl Plant {
    /// One plant second. Charge and reject heat first, then decide whether
    /// one kilogram can be separated without borrowing the return reserve.
    fn second(&mut self, lit:bool, grade:Option<u32>) -> bool {
        self.charge_kj = (self.charge_kj+if lit {30} else {0}).min(600);
        self.heat_kj = self.heat_kj.saturating_sub(8);
        let Some(yield_g) = grade else { self.mode=Mode::Idle; return false };
        if self.charge_kj<144 { self.mode=Mode::Reserve; return false; }
        if self.heat_kj>108 { self.mode=Mode::Cooling; return false; }
        self.mode=Mode::Sorting;
        self.charge_kj-=24;
        self.heat_kj+=12;
        self.work_kj+=24;
        self.concentrate_g+=u64::from(yield_g);
        self.residue_g+=u64::from(1000-yield_g);
        true
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    pub site: Site,
    pub plant: Plant,
    pub radiator: bool,
    pub watch:Watch,
    pub(super) lots: Vec<Lot>,
    pub(super) queue: VecDeque<LotId>,
    pub(super) holds: [Vec<LotId>;2],
    pub(super) cassette: Option<LotId>,
    pub(super) tick: u32,
}

impl Shift {
    pub fn new(site:Site) -> Self {
        Self { site,watch:Watch::default(),plant:Plant::default(),radiator:false,lots:Vec::new(),queue:VecDeque::new(),
               holds:Default::default(),cassette:None,tick:0 }
    }
    pub fn lots(&self) -> &[Lot] { &self.lots }

    pub(super) fn release(&mut self, district:District, origin:V3, marker:OreKind, cutter:usize) -> LotId {
        self.parcel(district,origin,marker,Agent::Pilot(cutter))
    }

    fn parcel(&mut self,district:District,origin:V3,marker:OreKind,cutter:Agent) -> LotId {
        let id = LotId(self.lots.len());
        self.lots.push(Lot { district,origin,marker,cutter,carrier:None,custody:Custody::Free,
            feed_kg:marker.value()*KG_PER_UNIT,sorted_kg:0 });
        id
    }

    pub fn loaded(&self) -> bool { self.cassette.is_some() }

    // The cutter only opens the sealed path when an empty cassette is latched.
    pub(super) fn seal(&mut self,origin:V3,run:Run) -> bool {
        if self.loaded() { return false; }
        let (district,marker)=run.source();
        let id=self.parcel(district,origin,marker,Agent::Cutter);
        self.lots[id.0].feed_kg=KG_PER_UNIT;
        self.lots[id.0].custody=Custody::Hauler;
        self.lots[id.0].carrier=Some(Agent::Hauler);
        self.cassette=Some(id);
        true
    }

    pub(super) fn unload(&mut self) -> u32 {
        let Some(id)=self.cassette.take() else { return 0 };
        let lot=&mut self.lots[id.0];
        lot.custody=Custody::Received(Port::Home);
        self.queue.push_back(id);
        lot.feed_kg
    }

    pub(super) fn lose(&mut self,id:LotId) {
        let lot=&mut self.lots[id.0];
        if lot.custody==Custody::Free { lot.custody=Custody::Lost; }
    }

    pub(super) fn capture(&mut self,id:LotId,seat:usize) -> bool {
        let Some(hold)=self.holds.get_mut(seat) else { return false };
        let kg:u32=hold.iter().map(|i| self.lots[i.0].feed_kg).sum();
        let lot=&mut self.lots[id.0];
        if lot.custody!=Custody::Free || kg+lot.feed_kg>KG_PER_HOLD { return false; }
        lot.custody=Custody::Hold(seat);
        lot.carrier=Some(Agent::Pilot(seat));
        hold.push(id);
        true
    }

    pub(super) fn receive(&mut self,seat:usize,port:Port) -> u32 {
        let mut kg=0;
        for id in self.holds[seat].drain(..) {
            let lot=&mut self.lots[id.0];
            lot.custody=Custody::Received(port);
            self.queue.push_back(id);
            kg+=lot.feed_kg;
        }
        kg
    }

    pub(super) fn advance(&mut self, rock:&Rock, sun:V3) {
        self.tick+=1;
        if self.tick<guns_core::TICK_HZ { return; }
        self.tick=0;
        let Some(&(_,array))=self.site.receivers.iter().find(|(port,_)| *port==Port::Ship) else { self.second(false); return };
        let lit=rock.reach(array,sun,5000.)>=5000.;
        self.second(lit);
    }

    fn second(&mut self,lit:bool) {
        let next=self.queue.front().copied();
        let grade=next.map(|id| self.lots[id.0].concentrate_per_kg());
        // A second radiator commissioned with the first shipment rejects
        // the remaining 4 kJ/s. It cannot supply electricity to the motor.
        if self.radiator {self.plant.heat_kj=self.plant.heat_kj.saturating_sub(4);}
        if !self.plant.second(lit,grade) { return; }
        let lot=&mut self.lots[next.expect("sorting requires a receipt").0];
        lot.sorted_kg+=1;
        if lot.sorted_kg==lot.feed_kg {
            let Custody::Received(port)=lot.custody else { unreachable!() };
            lot.custody=Custody::Sorted(port);
            self.queue.pop_front();
        }
    }

    pub fn balance(&self) -> Balance {
        let mut b=Balance::default();
        for lot in &self.lots {
            let kg=u64::from(lot.feed_kg);
            b.released_kg+=kg;
            match lot.custody {
                Custody::Free => b.free_kg+=kg,
                Custody::Lost => b.lost_kg+=kg,
                Custody::Hold(i) => b.holds_kg[i]+=kg,
                Custody::Hauler => b.hauler_kg+=kg,
                Custody::Received(_) | Custody::Sorted(_) => b.waiting_kg+=kg-u64::from(lot.sorted_kg),
            }
        }
        b.concentrate_g=self.plant.concentrate_g;
        b.residue_g=self.plant.residue_g;
        b
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Balance {
    pub released_kg:u64,
    pub free_kg:u64,
    pub lost_kg:u64,
    pub holds_kg:[u64;2],
    pub hauler_kg:u64,
    pub waiting_kg:u64,
    pub concentrate_g:u64,
    pub residue_g:u64,
}

impl Balance {
    pub fn conserved(&self) -> bool {
        1000*self.released_kg==1000*(self.hauler_kg+self.free_kg+self.lost_kg+self.holds_kg.iter().sum::<u64>()+self.waiting_kg)
            +self.concentrate_g+self.residue_g
    }
}

/// A remote link changes only who is operating a machine. Both pilots stay
/// sealed in their own craft. Two other people keep watch on the tender.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Berth { Pod(usize), Bridge, Engineering }
pub const WATCH: [Berth;4]=[Berth::Pod(0),Berth::Pod(1),Berth::Bridge,Berth::Engineering];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    Light(usize), Hauler(usize), Cutter(usize), Separator, Interceptor(usize), Battery(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contact {
    #[default]
    Clear, Unknown, ConfirmedRaider, Exercise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response { Standby, Track, Intercept, Simulate }

pub(crate) const LOCK_TICKS:u32=3*guns_core::TICK_HZ;

/// Losing line of sight or taking a pilot hit breaks the entire ranging solution.
pub(crate) fn lock_step(age:u32,live:bool,lane:bool,disrupted:bool)->(u32,bool) {
    if !live || !lane || disrupted { (0,false) }
    else if age>=LOCK_TICKS-1 { (0,true) }
    else { (age+1,false) }
}

impl Contact {
    pub fn response(self,clear_lane:bool) -> Response {
        match self {
            Self::Clear => Response::Standby,
            Self::Exercise => Response::Simulate,
            Self::ConfirmedRaider if clear_lane => Response::Intercept,
            _ => Response::Track,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    links:[Option<Machine>;2],
    pub contact:Contact,
}

impl Watch {
    pub fn operator(&self,unit:Machine) -> Option<usize> {
        self.links.iter().position(|m| *m==Some(unit))
    }
    pub fn take(&mut self,seat:usize,unit:Machine) -> bool {
        let installed=match unit {
            Machine::Light(i)=>i<TENDERS.len(),
            Machine::Hauler(i)|Machine::Cutter(i)|Machine::Battery(i)=>i<2,
            Machine::Interceptor(i)=>i<4,
            Machine::Separator=>true,
        };
        if !installed || self.operator(unit).is_some() || seat>=2 { return false; }
        self.links[seat]=Some(unit);
        true
    }
    pub fn release(&mut self,seat:usize) {
        if let Some(link)=self.links.get_mut(seat) { *link=None; }
    }
}

#[cfg(test)]
#[test]
fn lost_control_reverts_to_automation_without_moving_crew() {
    let mut w=Watch::default();
    let gun=Machine::Battery(0);
    assert!(w.take(0,gun));
    assert!(w.take(1,Machine::Light(3)));
    assert!(!w.take(1,gun));
    assert_eq!(w.operator(Machine::Light(3)),Some(1));
    w.release(0);
    assert_eq!(w.operator(gun),None);
    assert!(w.take(1,gun));
    assert_eq!(w.operator(Machine::Light(3)),None);
    assert_eq!(WATCH[1],Berth::Pod(1));
    assert_eq!(Contact::Exercise.response(true),Response::Simulate);
    assert_eq!(Contact::Unknown.response(true),Response::Track);
    assert_eq!(Contact::ConfirmedRaider.response(false),Response::Track);
    assert_eq!(Contact::ConfirmedRaider.response(true),Response::Intercept);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::space::Space;

    #[test]
    fn one_cassette_has_the_same_mass_on_every_route() {
        let mut shift=Space::new_link(1).shift.unwrap();
        let mut expected=0;
        for (run,count) in [(Run::Apron,6),(Run::West,4),(Run::East,4)] {
            for _ in 0..count {
                assert!(shift.seal(V3::ZERO,run));
                assert!(!shift.seal(V3::ZERO,Run::West));
                assert_eq!(shift.unload(),20);
                assert_eq!(shift.unload(),0);
                expected+=run.kg_out();
            }
        }
        for _ in 0..480 {
            shift.second(true);
            assert!(shift.balance().conserved());
        }
        assert_eq!(expected,116);
        assert_eq!(shift.plant.concentrate_g,116000);
        assert_eq!(shift.plant.residue_g,164000);
        assert_eq!(shift.balance().waiting_kg,0);
    }

    #[test]
    fn lot_identity_survives_handoff_and_missing_power() {
        let mut shift=Space::new_link(1).shift.unwrap();
        assert_eq!(shift.site.companions.len(),4);
        assert_eq!(District::Claim(2).body(),Body::Companion(2));
        let face=shift.site.companions[2].0;
        let release=|s:&mut Shift| s.release(District::Claim(2),face,OreKind::Platinum,0);
        let a=release(&mut shift);
        let b=release(&mut shift);
        let c=release(&mut shift);
        let d=release(&mut shift);
        assert!(shift.capture(a,1));
        assert!(!shift.capture(a,0));
        shift.lose(a);
        assert!(shift.capture(b,1) && shift.capture(c,1));
        assert!(!shift.capture(d,1));
        shift.lose(d);
        assert!(!shift.capture(d,0));
        assert_eq!(shift.balance().holds_kg,[0,240]);
        assert_eq!(shift.receive(1,Port::Freight),240);
        assert_eq!(shift.receive(1,Port::Freight),0);
        let vector=|s:&Shift| {
            let p=&s.plant;
            format!("{} {} {} {} {} {}",p.charge_kj,p.heat_kj,s.balance().waiting_kg,p.concentrate_g,p.residue_g,p.work_kj)
        };
        let mut rows=vec![vector(&shift)];
        for _ in 0..60 { shift.second(false); }
        rows.push(vector(&shift));
        assert_eq!(shift.plant.mode,Mode::Reserve);
        assert_eq!((shift.plant.charge_kj,shift.balance().waiting_kg),(120,220));
        let mut cooled=false;
        for _ in 0..400 {
            shift.second(true);
            cooled |= shift.plant.mode==Mode::Cooling;
            assert!(shift.balance().conserved());
            assert!(shift.plant.heat_kj<=120 && (120..=600).contains(&shift.plant.charge_kj));
        }
        rows.push(vector(&shift));
        for age in [0,358,359] {
            for live in [false,true] {
                for lane in [false,true] {
                    for disrupted in [false,true] {
                        let (n,hit)=lock_step(age,live,lane,disrupted);
                        rows.push(format!("{n} {hit}"));
                    }
                }
            }
        }
        for old in [None,Some(Run::West),Some(Run::East)] {
            for a in [None,Some(Run::West),Some(Run::East)] {
                for b in [None,Some(Run::West),Some(Run::East)] {
                    let order=reserve(old,a,b);
                    let lane=|d,l|route_at(Run::Apron,order,d,l).name();
                    rows.push(format!("{} {} {}",lane(false,false),lane(true,true),lane(true,false)));
                }
            }
        }
        for a in [false,true] {
            for b in [false,true] {
                for f in [0,20] {
                    for h in [0,1] {
                        for p in [95999,96000] {
                            for spent in [false,true] {
                                rows.push(release_lease([a,b],f,h,p,spent).to_string());
                            }
                        }
                    }
                }
            }
        }
        for lit in [false,true] {
            let mut twin=Space::new_link(1).shift.unwrap();
            twin.radiator=true;
            for _ in 0..3 {
                let id=twin.release(District::Vent,V3::ZERO,OreKind::Platinum,0);
                assert!(twin.capture(id,0));
            }
            assert_eq!(twin.receive(0,Port::Home),240);
            for _ in 0..60 {twin.second(lit);}
            rows.push(vector(&twin));
            assert!(twin.balance().conserved());
        }
        use super::super::space::record::Departure;
        for start in [Departure::Release,Departure::Parked,Departure::Flying] {
            for command in [false,true] {
                let mut latch=start;
                latch.accept(guns_core::DeviceInput {keys:u32::from(command),..Default::default()});
                rows.push((latch==Departure::Flying).to_string());
            }
        }
        assert_eq!(rows.join("\n"),include_str!("../../../../lean/vectors/mine-site.txt").trim());
        assert!(cooled);
        assert_eq!(shift.plant.mode,Mode::Idle);
        assert_eq!(shift.lots()[0].custody,Custody::Sorted(Port::Freight));
        assert_eq!(shift.lots()[0].carrier,Some(Agent::Pilot(1)));
        assert_eq!(shift.lots()[0].cutter,Agent::Pilot(0));
        assert_eq!(shift.balance(),Balance {released_kg:320,lost_kg:80,concentrate_g:144000,
            residue_g:96000,..Default::default()});
    }
}
