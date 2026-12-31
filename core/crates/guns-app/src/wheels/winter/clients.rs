//! Fictional regulars. The rating on the booking is the guide's own last review.
use super::*;
mod reaction;
pub(super) mod shelf;
pub(super) use reaction::Reaction;

pub(super) struct Client {
    pub name:&'static str,pub tag:&'static str,pub skill:u32,
    pub pitch:[&'static str;3],pub good:&'static str,pub bad:&'static str,
    pub coat:[f32;3],pub request:Request,
}
#[derive(Clone,Copy)]
pub(super) enum Request {Turns,Air,Pace,Fast}

impl Request {
    fn target(self)->u32 {
        match self {Self::Turns=>4,Self::Air=>60,Self::Pace|Self::Fast=>480}
    }
    pub(super) fn tip(self)->u32 {
        match self {Self::Turns=>40,Self::Air=>35,Self::Pace=>25,Self::Fast=>30}
    }
    pub(super) fn label(self)->&'static str {
        match self {
            Self::Turns=>"4 ALTERNATING TURNS",Self::Air=>"LAND A 0.5 S JUMP",
            Self::Pace=>"15 TO 35 KM/H FOR 4 S",Self::Fast=>"OVER 50 KM/H FOR 4 S",
        }
    }
}

#[derive(Default)]
pub(super) struct RequestRun {
    progress:u32,
    side:i32,
    hold:u32,
}
impl RequestRun {
    pub(super) fn step(&mut self,request:Request,r:&Rider,down:bool,air:u32) {
        if self.progress>=request.target() {return}
        if down || r.fallen {
            *self=Self::default();
            return
        }
        let speed=r.speed()*3.6;
        match request {
            Request::Air=>{
                if r.grounded {self.progress=self.progress.max(self.hold);self.hold=0;}
                else {self.hold=air;}
            }
            Request::Turns=>{
                // Require a sustained edge on moving skis. A tap or a held
                // circle cannot advance both halves of a linked pair.
                let side=if r.edge>0.28 {1}else if r.edge< -0.28 {-1}else{0};
                if !r.grounded || speed<12. || side==0 || side==self.side {self.hold=0;}
                else {
                    self.hold+=1;
                    if self.hold>=24 {self.side=side;self.progress+=1;self.hold=0;}
                }
            }
            Request::Pace|Request::Fast=>{
                let on_pace=match request {Request::Pace=>(15.0..=35.).contains(&speed),_=>speed>50.};
                self.progress=if on_pace && r.grounded {self.progress+1}else{0};
            }
        }
    }
}

pub(super) const HUMAN:usize=4;
pub(super) const PEOPLE:usize=8;
pub(super) const CLIENTS:[Client;HUMAN+PEOPLE]=[
    Client{name:"LARCH",request:Request::Turns,tag:"LIFETIME PASS HOLDER",skill:2,coat:[0.82,0.09,0.025],
        pitch:["TAKE ME TO MY OLD RUN","THERE WAS A GLACIER HERE","THAT CLIFF USED TO BE A BUMP"],
        good:"SEE YOU NEXT CENTURY",bad:"MY LAWYER IS STILL ON THE FIRST CASE"},
    Client{name:"MOSS",request:Request::Pace,tag:"LIFT MECHANIC",skill:5,coat:[0.03,0.46,0.18],
        pitch:["GOOD SNOW OVER THERE","I CAN COVER LUNCH","ONE LAST DROP BEFORE MY SHIFT"],
        good:"THAT LINE WAS BEAUTIFUL",bad:"THE UNION HAS A REALLY GOOD LAWYER"},
    Client{name:"FIZZ",request:Request::Air,tag:"VIDEO BLOGGER",skill:1,coat:[0.86,0.075,0.35],
        pitch:["IS THIS MY GOOD SIDE","MY FOLLOWERS WANT AIR","FILM IT VERTICAL"],
        good:"I WILL TAG YOU THIS TIME",bad:"MY LAWYER ALREADY LIKED THE VIDEO"},
    Client{name:"GRAN ASH",request:Request::Fast,tag:"FORMER RACER",skill:4,coat:[0.42,0.14,0.89],
        pitch:["MY GRANDKIDS SKI FASTER","LOSER BUYS PIE","I MELTED THIS GLACIER ONCE"],
        good:"KEEP THE CHANGE KID",bad:"I AM TAKING YOU OUT OF THE WILL"},
    Client{name:"GRANT",request:Request::Turns,tag:"FUND MANAGER",skill:2,coat:[0.86,0.12,0.025],
        pitch:["I SKI BLACK DIAMONDS","IN THE LODGE SIMULATOR","MOUNTAIN GOD   SHOW ME A CLIFF"],
        good:"I KNEW YOU WERE A MOUNTAIN GOD",bad:"COUNSEL SAYS TO CALL YOU THE DEFENDANT"},
    Client{name:"JO",request:Request::Turns,tag:"SKI PATROL ALUM",skill:5,coat:[0.05,0.46,0.24],
        pitch:["THAT BOWL LOOKS GOOD","LUNCH IS ON ME","YOU LEAD   I WILL SWEEP"],
        good:"THAT WAS A LOVELY LINE",bad:"WELL   THERE GOES MY PERFECT RECORD"},
    Client{name:"KIT",request:Request::Air,tag:"TRAVEL VLOGGER",skill:1,coat:[0.91,0.11,0.44],
        pitch:["ARE WE ROLLING","CAN WE DO IT AGAIN","MY SPONSOR WANTS AIR"],
        good:"YOU MADE THE THUMBNAIL",bad:"MY LAWYER WANTS THE RAW FOOTAGE"},
    Client{name:"VAL",request:Request::Turns,tag:"RETIRED COACH",skill:4,coat:[0.51,0.18,0.82],
        pitch:["KNEES SOFT KID","LOSER BUYS PIE","MY GRANDKIDS WOULD SEND IT"],
        good:"GOOD WORK   SAME TIME TOMORROW",bad:"SEE YOU IN COURT SPORT"},
    Client{name:"PAT",request:Request::Pace,tag:"DENTIST",skill:3,coat:[0.01,0.55,0.63],
        pitch:["I HAVE A GAP AT TWO","THAT CHUTE LOOKS OPEN","I BROUGHT A MOUTHGUARD"],
        good:"I CAN FIT YOU IN ON FRIDAY",bad:"THAT WAS A VERY EXPENSIVE CROWN"},
    Client{name:"NELL",request:Request::Fast,tag:"HOTEL OWNER",skill:2,coat:[0.81,0.42,0.02],
        pitch:["CAN WE SKIP THE QUEUE","I CAN GET YOU A SUITE","I WAS PROMISED A DROP"],
        good:"I UPGRADED YOUR ROOM",bad:"YOUR ROOM IS NOW A CLOSET"},
    Client{name:"CAL",request:Request::Fast,tag:"OFF DUTY COOK",skill:4,coat:[0.15,0.30,0.78],
        pitch:["FIRST CHAIR TOMORROW","EXTRA FRIES IF WE MAKE IT","LAST RUN BEFORE DINNER"],
        good:"THERE IS A BURGER WITH YOUR NAME ON IT",bad:"I AM PUTTING THIS ON YOUR TAB"},
    Client{name:"RAE",request:Request::Pace,tag:"FIRST TIME SKIER",skill:1,coat:[0.47,0.64,0.04],
        pitch:["I GOT THE WEDGE DOWN","I LEARNED FROM A VIDEO","IT LOOKED SMALL FROM THE TRAM"],
        good:"I AM BUYING A PASS",bad:"MY MUM IS A LAWYER"},
];

impl super::economy::Job {
    // Keep a booking stable through resets and reloads. A finished outing
    // advances the board. No clock or external randomness enters the replay.
    pub(super) fn book(&mut self) {
        let w=self.wallet;
        self.client=if self.slot==0 && w.guided==w.visit {
            // Only a guest the guide actually took out can introduce the next one.
            match w.met {0=>0,1=>1,_=>(w.luck as usize>>10)%HUMAN}
        }else{
            HUMAN+(w.guided as usize*3+self.slot)%PEOPLE
        };
        // Keep the same companion on the results screen after the wallet advances.
        self.companion_index=if self.client<HUMAN {(w.luck as usize>>18)%PEOPLE}
            else {(self.client-HUMAN+1)%PEOPLE};
    }
    pub(super) fn party(&self,i:usize)->usize {
        if i==0 {self.client}else{HUMAN+self.companion_index}
    }
}
impl Seat {
    pub(super) fn request_tip(&self)->u32 {
        let req=self.client().request;
        if self.job.request.progress>=req.target() {req.tip()}else{0}
    }
    pub(super) fn request_status(&self)->String {
        let req=self.client().request;
        let run=&self.job.request;
        if self.request_tip()>0 {return format!("{}   /   TIP +{} CR AT FINISH",self.client().name,req.tip())}
        let progress=match req {
            Request::Turns=>format!("{} / 4 TURNS   {}",run.progress,match run.side {1=>"GO LEFT",-1=>"GO RIGHT",_=>"EITHER SIDE"}),
            Request::Air=>format!("LAND A JUMP   {:.2} / 0.50 S",run.progress.max(run.hold) as f64*DT),
            Request::Pace|Request::Fast=>format!("{}   {:.1} S",req.label(),(run.progress/12) as f64*0.1),
        };
        format!("{progress}   +{} CR",req.tip())
    }
    pub(super) fn client(&self)->&'static Client {&CLIENTS[self.job.client]}
    pub(super) fn limit(&self,risk:usize)->f64 {
        [100.,26.,17.,9.][risk]+(self.client().skill as f64-2.)*1.8
    }
    pub(super) fn rate_client(&mut self) {
        let slot=&mut self.job.wallet.ratings[self.job.client];
        *slot=*slot%5+1;
    }
    pub(super) fn can_bypass(&self,risk:usize)->bool {
        let r=&self.rider;
        r.speed()<=self.limit(risk) && (r.grounded || r.y-height(r.x,r.z)<0.25)
    }

    pub(super) fn check_distance(&self)->Option<f64> {
        self.job.cliff.map(|edge|edge.z-CHECK-self.rider.z)
    }

    pub(super) fn follow_guests(&mut self) {
        use guns_core::math::{sin,smoothstep};
        let people=[0,1].map(|i|self.job.party(i));
        let safe=self.can_bypass(self.job.risk);
        let r=&self.rider;
        let j=&mut self.job;
        let p=v3(r.x,r.y,r.z);
        // Accumulate distance along the actual line. The clients hold their
        // positions on a stop and follow the bend after the guide has turned.
        let step=j.trail.back().map_or(0.,|(_,last)|(p-*last).flat().length());
        if j.trail.is_empty() || step>=0.14 {
            j.distance+=step;
            j.trail.push_back((j.distance,p));
            while j.trail.len()>2 && j.trail[1].0<j.distance-9. {j.trail.pop_front();}
        }
        let distance=j.distance+if step<0.14 {step}else{0.};
        if j.risk>0 && j.cliff.is_none() {
            let z=RUNS[self.run].2+0.87*(ENDS[self.run]-RUNS[self.run].2);
            let x=line(self.run,z)+5.;
            j.cliff=Some(v3(x,height(x,z),z));
        }
        if let Some(edge)=j.cliff && j.bypass.is_none() && r.z>=edge.z-CHECK {
            j.bypass=Some(safe);
        }
        for (i,g) in j.guests.iter_mut().enumerate() {
            let rank=f64::from(CLIENTS[people[i]].skill);
            let sign=if i==0 {1.}else{-1.};
            // A tentative skier checks speed and leaves a little more room.
            // Keep the action on the path, never move the target backwards
            // on a stop or at the approach to the signed fork.
            let desired=(distance-(4.7-0.45*rank+i as f64*0.65)).max(0.);
            let check=0.84*g.reaction.nerves*(1.-smoothstep(r.z,RUNS[self.run].2+0.62*(ENDS[self.run]-RUNS[self.run].2),
                RUNS[self.run].2+0.76*(ENDS[self.run]-RUNS[self.run].2)));
            let at=(desired-check).max(g.station.min(desired));
            g.station=at;
            let k=j.trail.partition_point(|(s,_)|*s<at);
            let (a,start)=j.trail[k.saturating_sub(1)];
            let (b,end)=j.trail.get(k).copied().unwrap_or((distance,p));
            let mut goal=start.lerp(end,((at-a)/(b-a).max(0.001)).clamp(0.,1.));
            let wave=sin(at*(0.27-rank*0.022)+rank+i as f64);
            let along=(end-start).flat().unit_or(V3::from_heading(r.yaw,0.));
            let normal=V3::UP.cross(along);
            goal+=normal*(sign*(1.55+smoothstep(at,0.,8.)*(1.3+wave*(5.8-rank)*0.31)));
            // Both lanes stay together until the fork. Only the lead client
            // can be tempted onto the shelf. Rejoin the guide below it.
            if let Some(edge)=j.cliff && i==0 && let Some(safe)=j.bypass {
                let side=if safe {edge.x-5.}else{edge.x};
                goal.x+=(side-goal.x)*smoothstep(goal.z,edge.z-30.,edge.z-4.)
                    *(1.-smoothstep(goal.z,edge.z+2.,edge.z+28.));
            }
            let shelf=j.cliff.filter(|_|i==0 && j.bypass==Some(false));
            if i==0 && j.hazard>0. {
                // Once launched, the skier follows the velocity at the lip.
                // No steering toward the guide or new tracks during the fall.
                let guest=g.rider.as_mut().unwrap();
                j.hazard+=DT;
                guest.vy-=guns_core::math::G0*DT;
                guest.x+=guest.vx*DT;
                guest.y+=guest.vy*DT;
                guest.z+=guest.vz*DT;
                let snow=height(guest.x,guest.z);
                let release=smoothstep(j.hazard,1.,1.22);
                g.clearance=(guest.y-snow-3.5*(1.-release)).max(0.);
                if guest.y<=snow {
                    guest.y=snow;
                    guest.fallen=true;
                    guest.grounded=true;
                    j.failed=true;
                    self.phase=Phase::Finish;
                }
            }else{
                g.follow(goal,rank,shelf);
                if let Some(edge)=shelf && let Some(guest)=&mut g.rider && guest.z>=edge.z {
                    guest.grounded=false;
                    j.hazard=1.;
                }
            }
            let hazard=if i==0 {j.hazard}else{0.};
            g.respond(people[i],sign,self.ticks,j.until,j.answer,hazard);
        }
    }
}

// The guide crosses this mark before either guest reaches the split.
pub(super) const CHECK:f64=36.;

#[derive(Default)]
pub(super) struct Guest {
    pub rider:Option<Rider>,
    pub compression:f64,
    pub tracks:VecDeque<V3>,
    station:f64,
    clearance:f64,
    reaction:Reaction,
    balance:athlete::Balance,
    pub skid:u32,
}

fn rise(edge:V3,x:f64,z:f64)->f64 {
    use guns_core::math::smoothstep;
    3.5*smoothstep(z,edge.z-16.,edge.z)*(1.-smoothstep((x-edge.x).abs(),2.6,3.))
}

impl Guest {
    fn follow(&mut self,goal:V3,skill:f64,shelf:Option<V3>) {
        use guns_core::math::{atan2,lag,wrap_pi,G0};
        let r=self.rider.get_or_insert_with(||Rider::new(Sport::Ski,goal.x,height(goal.x,goal.z),goal.z));
        let tau=0.19-0.024*skill;
        let old=v3(r.x,r.y,r.z);
        let next=old.lerp(goal,lag(DT,tau));
        let v=(next-old).flat()*(1./DT);
        r.x=next.x;
        r.z=next.z;
        r.vx=v.x;
        r.vz=v.z;
        let speed=v.length();
        let turn=if speed>0.15 {wrap_pi(atan2(v.x,v.z)-r.yaw)*lag(DT,0.09)}else{0.};
        r.yaw+=turn;
        let bank=if r.grounded {atan2(speed*turn,DT*G0).clamp(-0.75,0.75)}else{0.};
        r.edge+=(bank-r.edge)*lag(DT,0.16);
        r.lateral_g=(speed*turn/(DT*G0)).clamp(-1.6,1.6);
        let snow=|x:f64,z:f64|height(x,z)+shelf.map_or(0.,|edge|rise(edge,x,z));
        let ground=snow(r.x,r.z);
        let slope=(ground-snow(old.x,old.z))/DT;
        r.vy-=G0*DT;
        self.compression*=0.93;
        let gap=r.y+r.vy*DT-ground;
        let tolerance=if r.grounded {0.2*DT}else{0.};
        // Jump four can carry the client over the start of the shelf.
        // Let the rising snow meet the skis before resuming contact.
        self.clearance=gap.max(0.);
        if gap>tolerance {
            r.y+=r.vy*DT;
            r.grounded=false;
        }else{
            // Contact removes only the velocity into the hill. Zeroing the
            // vertical component launches another hop on a downhill grade.
            if !r.grounded {self.compression=((slope-r.vy)/8.).clamp(0.,1.);}
            r.vy=slope;
            r.y=ground;
            r.grounded=true;
            let foot=v3(r.x,r.y,r.z);
            if self.tracks.back().is_none_or(|last|(foot-*last).length_sq()>0.16) {
                self.tracks.push_back(foot);
                if self.tracks.len()>84 {self.tracks.pop_front();}
            }
        }
    }
}

#[cfg(test)]
mod reactions {
    use super::*;

    fn booking(slot:usize)->Seat {
        let mut seat=Seat::new(GUIDE,0.);
        seat.run=PARK;
        seat.job.slot=slot;
        seat.ready();
        seat.begin();
        seat
    }

    #[test]
    fn each_booking_settles_once_on_snow_and_the_guide_can_retry() {
        for slot in 0..PEOPLE {
            let mut guide=booking(slot);
            let mut offers=0;
            let mut lift=0;
            let mut air=0;
            let mut landed=false;
            for tick in 1..7000 {
                if guide.job.offer>0 {
                    offers+=1;
                    guide.answer(true);
                }
                guide.tick(false);
                let guest=guide.job.guests[0].rider.unwrap();
                if !guest.grounded {air+=1;}
                if air>40 && guest.grounded && guide.job.hazard==0. {landed=true;}
                if guide.job.hazard>0. && lift==0 {lift=tick;}
                if guide.phase==Phase::Finish {break}
                assert_eq!(guide.job.wallet.cash,120);
            }
            let lead=&guide.job.guests[0];
            let r=lead.rider.unwrap();
            assert!(landed && lift>0 && guide.ticks-lift>65 && guide.job.failed && r.grounded && r.fallen);
            assert_eq!(offers,3);
            assert_eq!(guide.job.wallet.cash,25);
            assert!(!guide.job.guests[1].rider.unwrap().fallen);
            let paid=guide.job.wallet;
            let time=guide.ticks;
            for tick in 1..=190 {
                guide.tick(false);
                let now=guide.job.guests[0].rider.unwrap();
                assert_eq!(now.y,height(now.x,now.z));
                if tick==60 {assert!(now.z>r.z+0.5 && now.speed()<r.speed()*0.09);}
                assert_eq!(guide.job.wallet,paid);
            }
            assert_eq!(time,guide.ticks);
            assert_eq!(guide.job.guests[0].rider.unwrap().speed(),0.);
            guide.read(DeviceInput{keys_pressed:key::SPACE,..Default::default()});
            assert_eq!(guide.phase,Phase::Ready);
            assert!(guide.job.guests.iter().all(|g|g.rider.is_none() && g.skid==0));
            assert_eq!(guide.job.wallet,paid);
        }
    }

    #[test]
    fn the_second_skier_waits_to_answer_and_a_pass_draws_a_shrug() {
        for yes in [true,false] {
            let mut guide=booking(0);
            for _ in 0..1000 {
                guide.tick(false);
                if guide.job.offer==1 {break}
            }
            assert_eq!(guide.job.offer,1);
            for _ in 0..10 {guide.tick(false);}
            assert!(guide.job.guests[0].reaction.glance>0.);
            assert_eq!(guide.job.guests[0].reaction.pitch,0.);
            assert_eq!(guide.job.guests[1].reaction.glance,0.);
            for _ in 0..55 {guide.tick(false);}
            assert!(guide.job.guests[0].reaction.pitch>0.99 && guide.job.guests[1].reaction.glance>0.);
            assert_eq!(guide.job.guests[1].reaction.pitch,0.);
            guide.answer(yes);
            let direction=if yes {1.}else{-1.};
            for _ in 0..22 {guide.tick(false);}
            assert!(guide.job.guests[0].reaction.answer*direction>0.2);
            assert_eq!(guide.job.guests[1].reaction.answer,0.);
            for _ in 0..56 {guide.tick(false);}
            assert!(guide.job.guests.iter().all(|g|g.reaction.answer*direction>0.95));
            for _ in 0..170 {guide.tick(false);}
            assert!(guide.job.guests.iter().all(|g|g.reaction.answer==0. && g.reaction.glance==0.));
        }
    }

    #[test]
    fn two_guides_can_take_opposite_offers_and_replay_them() {
        let mut take=booking(2);
        let mut replay=booking(2);
        let mut decline=booking(2);
        for tick in 0..4800 {
            for guide in [&mut take,&mut replay,&mut decline] {guide.tick(false);}
            if [800,2020,3060].contains(&tick) {
                take.answer(true);
                replay.answer(true);
                decline.answer(false);
            }
            for i in 0..2 {
                let a=&take.job.guests[i];
                let b=&replay.job.guests[i];
                assert_eq!(a.reaction,b.reaction);
                assert_eq!(a.balance.pose,b.balance.pose);
                assert_eq!(a.station,b.station);
            }
        }
        assert_eq!(take.job.wallet.cash,25);
        assert_eq!(take.job.wallet,replay.job.wallet);
        assert_eq!(decline.job.wallet.cash,210);
        assert!(decline.job.guests.iter().all(|g|g.skid==0 && !g.rider.unwrap().fallen));
    }
}
