//! Fictional credits. Prices, clients and contracts are invented.
use super::*;

#[derive(Clone,Copy,PartialEq,Debug)]
pub(crate) struct Wallet {pub cash:u32,pub passes:u32,pub jobs:u32,pub wins:u32,pub losses:u32,pub ratings:[u8;clients::CLIENTS.len()],pub guided:u32,pub visit:u32,pub luck:u32,pub met:u32}
impl Default for Wallet {
    fn default()->Self {Self {cash:120,passes:0,jobs:0,wins:0,losses:0,ratings:[0;clients::CLIENTS.len()],guided:0,visit:5,luck:7109,met:0}}
}
impl Wallet {
    pub(crate) fn load(saved:&str)->[Self;2] {
        let mut result=[Self::default();2];
        for row in saved.lines().filter_map(|l|l.strip_prefix("alpine1 ")) {
            let mut fields=row.split_whitespace().map(|n|n.parse::<u32>().ok());
            if let [Some(i @ 0..=1),Some(cash),Some(passes),Some(jobs),Some(wins),Some(losses)]=std::array::from_fn(|_|fields.next().flatten()) {
                let ratings=std::array::from_fn(|_|fields.next().flatten().unwrap_or(0).min(5) as u8);
                let guided=fields.next().flatten().unwrap_or(0);
                let visit=fields.next().flatten().unwrap_or(5).max(5);
                let luck=fields.next().flatten().unwrap_or(7109);
                // Older saves only prove an introduction if the guide rated that guest.
                let met=fields.next().flatten().unwrap_or_else(||{
                    if ratings[1..clients::HUMAN].iter().any(|n|*n>0) {2}else{u32::from(ratings[0]>0)}
                }).min(2);
                result[i as usize]=Self{cash,passes,jobs,wins,losses,ratings,guided,visit,luck,met};
            }
        }
        result
    }
    pub(crate) fn save(pair:[Self;2])->String {
        pair.iter().enumerate().map(|(i,w)|{
            let stars=w.ratings.map(|n|n.to_string()).join(" ");
            format!("\nalpine1 {i} {} {} {} {} {} {stars} {} {} {} {}\n",
                w.cash,w.passes,w.jobs,w.wins,w.losses,w.guided,w.visit,w.luck,w.met)
        }).collect()
    }
}
impl Resort {
    pub(crate) fn sync(&mut self,wallets:&mut [Wallet;2])->bool {
        if !self.linked {
            for (s,w) in self.seats.iter_mut().zip(*wallets) {s.job.wallet=w;s.job.book();}
            self.linked=true;
        }
        let now=self.seats.each_ref().map(|s|s.job.wallet);
        let changed=*wallets!=now;
        *wallets=now;
        changed
    }
}

#[derive(Default)]
pub(super) struct Job {
    pub opponent:Option<Box<Seat>>,
    pub splits:Vec<u32>,
    pub wallet:Wallet,pub rival:usize,pub failed:bool,pub offer:usize,pub asked:usize,
    pub bonus:u32,pub risk:usize,pub receipt:String,pub until:u32,pub hazard:f64,pub bypass:Option<bool>,
    pub trail:VecDeque<(f64,V3)>,pub distance:f64,pub slot:usize,pub client:usize,pub companion_index:usize,
    pub answer:Option<(u32,bool)>,
    pub touch_offer:usize,
    pub request:clients::RequestRun,pub guests:[clients::Guest;2],pub cliff:Option<V3>,
}
impl Job {
    pub fn reset(&mut self) {
        let slot=if self.receipt.is_empty(){self.slot}else{0};
        *self=Self{wallet:self.wallet,rival:self.rival,slot,..Default::default()};
        self.book();
    }
}
impl Seat {
    pub(super) fn stake(&self)->u32 {if self.gear<SLED {[0,5,15,30][self.job.rival]}else{0}}
    pub(super) fn fare(&self)->u32 {
        match self.gear {
            HELI => 50,
            0..=2 if self.job.wallet.passes == 0 => {
                // A rider can always practise without entering a paid challenge.
                if self.job.rival == 0 && self.job.wallet.cash < 15 { 0 } else { 15 }
            }
            _ => 0,
        }
    }
    pub(super) fn wage(&self)->u32 {[0,0,0,30,45,60,0,80,55][self.gear]}
    pub(super) fn begin(&mut self) {
        let cost=self.stake()+self.fare();
        let w=&mut self.job.wallet;
        if cost>w.cash {self.job.receipt="SHORT ON CASH   /   TAKE A PAID JOB".into();return}
        w.cash-=cost;
        if self.gear<SLED {w.passes=w.passes.saturating_sub(1);}
        self.job.receipt.clear();
        self.start_opponent();
        if self.drone.active {self.drone.launch(&mut self.rider);}
        self.phase=Phase::Riding;
    }
    pub(super) fn progress(&self)->f64 {
        if matches!(self.gear,HELI|PILOT) {return self.motor.flight}
        if self.drone.active {return ((self.rider.z-skyline::START)/(powered::FINISH-skyline::START)).clamp(0.,1.)}
        if self.event.active {return ((self.rider.z-skyline::START)/(2475.-skyline::START)).clamp(0.,1.)}
        let end=ENDS[self.run];
        let span=end-RUNS[self.run].2;
        (if self.machine() {(end-self.rider.z)/span}else{1.-(end-self.rider.z)/span}).clamp(0.,1.)
    }
    pub(super) fn answer(&mut self,yes:bool) {
        let j=&mut self.job;
        if self.gear==GUIDE && j.offer>0 {j.answer=Some((self.ticks,yes));}
        if yes && j.offer>0 {
            j.bonus+=[0,20,55,140][j.offer];
            j.risk=j.offer;
        }
        j.offer=0;
    }
    pub(super) fn clients(&mut self) {
        let t=if self.gear==PILOT {self.motor.flight}else{self.progress()};
        let j=&mut self.job;
        if j.offer!=0 && self.ticks>=j.until {
            if self.gear==GUIDE {j.answer=Some((self.ticks,false));}
            j.offer=0;
        }
        if j.asked<3 && t>=[0.06,0.32,0.57][j.asked] && j.offer==0 {
            j.answer=None;
            j.asked+=1;
            j.offer=j.asked;
            j.until=self.ticks+480;
        }
        if self.gear==GUIDE {
            let req=self.client().request;
            self.job.request.step(req,&self.rider,matches!(self.phase,Phase::Down(_)),self.air);
            self.follow_guests();
        }
    }
    pub(super) fn settle(&mut self) {
        let wage=self.wage();
        let tip=if self.gear==GUIDE {self.request_tip()}else{0};
        let stake=self.stake();
        if self.drone.active {
            if self.phase!=Phase::Finish || !self.job.receipt.is_empty() {return}
            let reward=(self.points/46).min(55);
            self.job.wallet.cash=self.job.wallet.cash.saturating_add(reward);
            self.job.receipt=format!("DRONE WING    /    +{reward} CR");
            return
        }
        if self.boxes.active {
            if self.phase!=Phase::Finish || !self.job.receipt.is_empty() {return}
            let reward=(self.points/35).min(45);
            self.job.wallet.cash=self.job.wallet.cash.saturating_add(reward);
            self.job.receipt=format!("BOX LINE    /    +{reward} CR");
            return
        }
        if self.event.active {
            if self.phase!=Phase::Finish || !self.job.receipt.is_empty() {return}
            let reward=(self.points/50).min(45);
            self.job.wallet.cash=self.job.wallet.cash.saturating_add(reward);
            self.job.receipt=format!("{} PTS   /   BEST {}   /   +{reward} CR",self.points,self.event.best);
            return
        }
        // A receipt closes a job, including a fare, pass or repair bill.
        // Beginning another run clears it after payment succeeds.
        if !self.job.receipt.is_empty() {return}
        let result=match &self.job.opponent {
            Some(peer) if self.freestyle()=>self.points.cmp(&peer.points),
            Some(peer) if peer.job.failed || peer.phase!=Phase::Finish=>std::cmp::Ordering::Greater,
            Some(peer)=>peer.race_time().cmp(&self.race_time()),
            None=>std::cmp::Ordering::Equal,
        };
        let j=&mut self.job;
        let w=&mut j.wallet;
        if self.gear==GUIDE {
            if j.client<clients::HUMAN {w.met=(w.met+1).min(2);}
            w.luck=w.luck.wrapping_mul(1664525).wrapping_add(1013904223).wrapping_add(self.ticks);
            if w.guided==w.visit {w.visit=w.guided.saturating_add(6+w.luck%6);}
            w.guided=w.guided.saturating_add(1);
        }
        if j.failed {
            let bill=if self.gear==GUIDE {95}else{75}.min(w.cash);
            w.cash-=bill;
            let why=if self.gear==GUIDE {"CLIENT INJURED   /   LAWSUIT"}
                else if self.motor.landing.elapsed==0. {"CRASH   /   REPAIRS"}
                else if !self.motor.landing.aligned(self.rider.x) {"MISSED PAD"}
                else if self.motor.landing.sink>motor::SINK {"HARD LANDING"}
                else {"SKID STRIKE"};
            j.receipt=format!("{why}  -{bill} CR");
        } else if self.gear==GROOM && self.motor.cut<0.6*(ENDS[self.run]-RUNS[self.run].2) {
            j.failed=true;
            j.receipt="NO PAY   /   GROOM 60 PERCENT".into();
        } else if wage>0 || self.gear==HELI {
            let pay=wage+j.bonus+tip;
            w.cash=w.cash.saturating_add(pay);
            if wage>0 {w.jobs=w.jobs.saturating_add(1);}
            w.passes=w.passes.saturating_add(1);
            j.receipt=if pay==0 {"DROP ZONE   /   RIDE INCLUDED".into()}else{format!("PAID  +{pay} CR   /   FREE RIDE")};
        } else if stake>0 && self.gear==2 && !self.flight.qualified() {
            w.losses=w.losses.saturating_add(1);
            j.receipt=format!("NEED 2 S AIR   /   LOST  -{stake} CR");
        } else if stake>0 {
            j.receipt=match result {
                std::cmp::Ordering::Greater=>{w.cash=w.cash.saturating_add(stake*2);w.wins=w.wins.saturating_add(1);format!("WON  +{stake} CR")}
                std::cmp::Ordering::Equal=>{w.cash=w.cash.saturating_add(stake);"DRAW   /   STAKE RETURNED".into()}
                _=>{w.losses=w.losses.saturating_add(1);format!("LOST  -{stake} CR")}
            };
        }
    }
}

#[test]
fn charter_offer_needs_a_deliberate_tap_on_the_same_live_price() {
    for gear in [PILOT,GUIDE] {
        let mut s=Seat::new(gear,0.);
        let touch=|pressed,x,y|DeviceInput{device:Device::Touch as u32,pressed,
            left:[-0.125,0.75],touch:[x,y],..Default::default()};
        let down=touch(button::SECOND_DOWN,-0.5,0.49);
        let up=touch(button::SECOND_TAP,-0.5,0.49);
        s.read(down);s.read(up);
        assert_eq!(s.phase,Phase::Ready);
        s.begin();
        s.read(down);
        s.job.offer=1;
        s.read(up);
        s.read(touch(button::SECOND_DOWN,0.3,0.49));s.read(up);
        s.read(down);s.read(touch(button::SECOND_TAP,-0.5,0.1));
        s.read(touch(button::A,0.3,0.49));
        assert_eq!((s.job.offer,s.job.bonus),(1,0));
        s.read(down);
        s.job.offer=2;
        s.read(up);
        assert_eq!((s.job.offer,s.job.bonus),(2,0));
        s.read(down);s.read(up);s.read(up);
        assert_eq!((s.job.offer,s.job.bonus,s.job.risk),(0,55,2));
        if gear==PILOT {assert_eq!((s.input.turn,s.input.lean),(-0.125,0.75));}
    }
}
