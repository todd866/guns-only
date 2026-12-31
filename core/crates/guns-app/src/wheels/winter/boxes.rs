//! Two parallel jib lanes on the graded shoulders of Refinery Park.
use super::*;
use guns_core::math::{G0,approach,atan2,wrap_pi};

pub(super) const HALF:f64=1.10;
pub(super) fn lane(offset:f64)->f64 {if offset>0. {-187.5}else{-222.5}}
pub(super) fn start(i:usize)->f64 {hill::JUMPS[i]-14.}
pub(super) fn end(i:usize)->f64 {start(i)+[26.,30.,33.,36.][i]}
pub(super) fn top(i:usize,z:f64)->f64 {
    let apron=0.56*((z-start(i)+8.)/8.).clamp(0.,1.);
    let rise=0.48*((z-start(i))/(end(i)-start(i))).clamp(0.,1.);
    313.-(z-1580.)*0.342+apron+rise
}
fn slope(i:usize,z:f64)->f64 {
    -0.342+if z<start(i) {0.56/8.}else{0.48/(end(i)-start(i))}
}
fn under(x:f64,z:f64)->Option<usize> {
    if ((x+205.).abs()-17.5).abs()>HALF {return None}
    (0..4).find(|&i|(start(i)-8.0..end(i)).contains(&z))
}

// A pop can come down on the same deck. A low approach from the
// side mustn't snap the rider up onto the top.
pub(super) fn floor(x:f64,z:f64,storm:bool,above:f64)->Surface {
    let mut snow=surface(x,z,storm);
    if let Some(i)=under(x,z) && above>=top(i,z)-0.015 {
        snow.height=top(i,z);
        snow.dx=0.;snow.dz=slope(i,z);snow.powder=0.;
    }
    snow
}

#[derive(Default,Clone,Copy,Debug)]
pub(super) struct Slide {
    pub metres:f64,
    nose:f64,
    tail:f64,
    pub pop:bool,
    exit:Trick,
    linked:u32,
    pub lost:bool,
    pub points:u32,
}
impl Slide {
    pub fn name(self)->&'static str {
        if self.lost {"SLIP"}
        else if self.nose>=4. && self.tail>=4. {"TRANSFER"}
        else if self.nose>=4. {"NOSE PRESS"}
        else if self.tail>=4. {"TAIL PRESS"}
        else {"50-50"}
    }
    pub fn label(self,board:bool)->String {
        let mut name=format!("{}   {:.0} M",self.name(),self.metres);
        if !self.lost {
            if self.linked>0 {name.push_str("   LINK");}
            if self.exit.grab || self.exit.flips!=0 {name.push_str(&format!("   {}",self.exit.name(board)));}
            else if self.exit.spin!=0 {name.push_str(&format!("   {} OUT",180*self.exit.spin.abs()));}
            else if self.pop {name.push_str("   POP");}
        }
        name
    }
    fn score(self,clean:bool,trick:Trick)->u32 {
        if self.lost || self.metres<2. {return 0}
        let style=if self.nose>=4. && self.tail>=4. {160}else if self.nose.max(self.tail)>=4. {90}else{0};
        let press=2.*(self.nose+self.tail);
        (5.*self.metres+press).round() as u32+style+if clean {50}else{0}
            +if self.pop {60}else{0}+trick.score()+self.linked
    }
}

#[derive(Default)]
pub(super) struct Line {
    pub active:bool,
    pub best:[u32;2],
    pub card:[Option<Slide>;4],
    pub support:Option<usize>,
    pub pending:Option<usize>,
    pub slide:Slide,
    pub last:Option<usize>,
    pub pose:[f64;3],
    pub seam:f64,
    pub follow:f64,
    roll_rate:f64,
    centre:f64,
}
impl Line {
    pub fn reset(&mut self,on:bool) {
        *self=Self{active:on,best:self.best,..Default::default()};
    }
    pub fn recover(&mut self) {
        self.support=None;
        self.pending=None;
        self.slide=Slide::default();
        self.pose=[0.;3];
        self.seam=0.;
        self.follow=0.;
        self.roll_rate=0.;
    }
    pub fn on_deck(&self,r:&Rider)->bool {self.support.is_some_and(|i|r.z>=start(i))}
    pub fn grade(&self,z:f64)->Option<f64> {self.support.map(|i|slope(i,z))}
    fn distance(&self,r:&Rider)->f64 {r.x-self.centre}

    // Only a real arrival at the apron or a landing from above counts.
    // Preserve the lateral speed and offset at entry.
    pub fn arrive(&mut self,before:&Rider,r:&mut Rider) {
        if !self.active || r.fallen || !r.grounded {return}
        let Some(i)=under(r.x,r.z) else{return};
        if r.y<top(i,r.z)-0.08 {
            // A low side entry glances off the wall. Only the rising
            // apron and a landing from above can lift the equipment.
            let centre=lane(r.x+205.);
            let side=(before.x-centre).signum();
            r.x=centre+side*(HALF+0.12);
            r.vx=side*r.vx.abs()*0.22;
            return
        }
        if before.grounded && before.z>=start(i)-8. {return}
        if r.vz<=0.3 || (r.y-top(i,r.z)).abs()>0.08 {return}
        if self.pending!=Some(i) {
            self.slide=Slide::default();
            self.centre=lane(r.x+205.);
            self.pose=[0.,0.,(0.52*self.distance(r)+0.26*r.edge).clamp(-0.9,0.9)];
        }
        self.roll_rate=0.;
        self.support=Some(i);
        self.pending=Some(i);
        let grade=slope(i,r.z);
        r.y=top(i,r.z);
        r.vz=(r.vz+grade*r.vy)/(1.+grade*grade);
        r.vy=r.vz*grade;
        if r.z>=start(i) {self.seam=1.;}
    }
    pub fn relax(&mut self) {
        self.seam*=0.81;
        // Enter on the rising apron and unwind through the dismount.
        self.follow=if self.support.is_some() {(self.follow+DT*1.68).min(1.)}
            else {(self.follow-DT*1.22).max(0.)};
        if self.support.is_none() {
            for v in &mut self.pose {*v=approach(*v,0.,DT*6.);}
        }
    }

    // Gravity accelerates along the rail. Plastic has little grip to
    // steer with. An off-axis entry can run straight over the coping.
    fn ride(&mut self,r:&mut Rider,input:Input,storm:bool) {
        let i=self.support.unwrap();
        let old=r.z;
        let deck=old>=start(i);
        let grade=slope(i,old);
        let norm=(1.+grade*grade).sqrt();
        let offset=self.distance(r);
        let [load,press,roll]=&mut self.pose;
        *load=approach(*load,1.,DT*4.);
        *press=approach(*press,if deck {input.lean}else{0.},DT*4.5);
        let risk=press.abs();
        let skew=wrap_pi(r.yaw-atan2(r.vx,r.vz));
        r.yaw=wrap_pi(r.yaw-skew*DT*1.8);
        // Both boots carry a flat slide. With only one end supporting the
        // rider the same lean can build into a fall unless checked.
        // Flex at a loaded tip feeds a small twisting moment back into
        // the stance. Reversing the press reverses the drift.
        let twist=if self.centre< -205. {1.}else{-1.};
        let torque=(5.*risk-1.8)* *roll+6.4*input.turn+offset*1.3+skew*2.3+1.32*twist* *press;
        self.roll_rate+=DT*(torque-3.1*self.roll_rate);
        *roll+=DT*self.roll_rate;
        if !self.slide.lost && (roll.abs()>=1. || offset.abs()>HALF-0.10 || skew.abs()>0.72) {
            // Break balance once. The base is still supported while
            // it skitters out to the lip, even after the score is gone.
            self.slide.lost=true;
            let side=if offset.abs()>0.55 {offset}else if roll.abs()>=1. {*roll}else{skew};
            r.vx=side.signum()*r.vx.abs().max(2.8);
        }
        *roll=roll.clamp(-1.,1.);
        if input.jump && !self.slide.lost {
            // Use the same normal impulse and relative wind as a snow jump.
            r.step(Input{jump:true,..Default::default()},|x,z|floor(x,z,storm,f64::INFINITY));
            self.slide.pop|=deck;
        }else{
            let mu=if deck {0.015+0.006*risk}else{0.054};
            let drag=0.0032*(r.vz+2.5)*(r.vz+2.5);
            r.vz=approach(r.vz-DT*(G0*grade/(norm*norm)+drag),0.,DT*mu*G0/norm);
            r.vx=approach(r.vx,0.,DT*mu*G0/norm);
            r.x+=r.vx*DT;r.z+=r.vz*DT;
            r.y=top(i,r.z);
            r.vy=r.vz*slope(i,r.z);
            r.skid=0.;r.touchdown=0.;r.lateral_g=0.;r.normal_g=1./norm;r.support_delta=0.;
            r.edge=approach(r.edge,0.,DT*4.);
            let dz=(r.z.min(end(i))-old.max(start(i))).max(0.);
            self.slide.metres+=dz;
            if *press>0. {self.slide.nose+=dz * *press;}else{self.slide.tail-=dz * *press;}
            let joint=|z:f64|((z-start(i))/4.).floor();
            if joint(old)<joint(r.z) {self.seam=if deck {0.45}else{1.};}
            if (r.x-self.centre).abs()>=HALF || r.z>=end(i) {
                self.slide.lost|=(r.x-self.centre).abs()>=HALF;
                r.grounded=false;
                r.normal_g=0.;
            }
        }
        if !r.grounded {self.support=None;}
    }

    pub fn link(&mut self,trick:Trick) {
        if self.slide.pop {self.slide.linked+=trick.score();}
    }

    // Bank once, on snow. Each feature has a single slot, even if an
    // early pop lands on it again or a rider retraces a checkpoint.
    pub fn bank(&mut self,r:&Rider,trick:Trick)->Option<u32> {
        let i=self.pending.take()?;
        let mut slide=std::mem::take(&mut self.slide);
        if self.card[i].is_some() {return None}
        slide.lost|=r.fallen;
        slide.exit=trick;
        slide.points=slide.score(r.z>=end(i) && slide.metres>=end(i)-start(i)-0.35,trick);
        self.card[i]=Some(slide);
        self.last=Some(i);
        Some(slide.points)
    }
}

impl Seat {
    pub(super) fn slide_box(&mut self,storm:bool) {
        let before=self.rider;
        let r=&mut self.rider;
        self.boxes.ride(r,self.input,storm);
        self.input.jump=false;
        self.snow_depth=0.;
        self.landed=0;
        self.stroke=Default::default();
        if !r.grounded {
            self.air=1;
            self.line.switch_entry=self.switch;
            self.line.ride_out=Default::default();
            self.line.flight(r,self.input.lean,storm,1,&before,!self.boxes.slide.lost);
        }
    }
}

#[test]
fn both_lanes_pay_on_actual_landings_and_return_by_chair() {
    for gear in 0..=1 {
        for storm in [false,true] {
            for offset in [-1.6,1.6] {
                let mut s=Seat::new(gear,offset);
                s.run=PARK;s.ready();
                s.read(DeviceInput{keys_pressed:key::DOWN,..Default::default()});
                assert!(s.boxes.active);
                s.begin();
                assert_eq!(s.job.wallet.cash,105);
                let mut ticks=[0;4];
                let mut airs=[0;4];
                for _ in 0..10000 {
                    s.input=Input::default();
                    if let Some(i)=s.boxes.support.filter(|_|s.boxes.on_deck(&s.rider)) {
                        let n=ticks[i];
                        if i<2 && n<76 {s.input.lean=if i==0 {1.}else{-1.};}
                        if i==2 && n==94 {s.input.jump=true;}
                        ticks[i]+=1;
                        assert!((s.rider.y-top(i,s.rider.z)).abs()<0.00001);
                        assert!(s.boxes.card[i].is_none());
                    }else if let Some(i)=s.boxes.pending && !s.rider.grounded {airs[i]+=1;}
                    s.tick(storm);
                    if s.phase==Phase::Finish {break}
                    assert_eq!(s.job.wallet.cash,105);
                }
                println!("boxes {gear} {offset} {storm} {:?} {ticks:?} {airs:?} {} {:.3} {} {}",
                    s.phase,s.ticks,s.rider.x,s.points,s.job.wallet.cash);
                assert_eq!(s.phase,Phase::Finish);
                let cards=s.boxes.card.map(|c|c.unwrap());
                assert_eq!(cards.map(Slide::name),["NOSE PRESS","TAIL PRESS","50-50","50-50"]);
                assert!(cards[2].pop && ticks[2]>95 && airs[2]>airs[3]+25);
                assert!(s.boxes.card.iter().all(Option::is_some));
                assert!(cards.iter().all(|c|c.points>0));
                assert_eq!(s.points,cards.iter().map(|c|c.points).sum::<u32>());
                let paid=105+(s.points/35).min(45);
                assert_eq!(s.job.wallet.cash,paid);
                for _ in 0..60 {s.tick(storm);}
                let action=DeviceInput{keys_pressed:key::SPACE,..Default::default()};
                s.read(action);assert_eq!(s.phase,Phase::Lift);
                s.read(action);assert_eq!(s.phase,Phase::Ready);
                assert!(s.boxes.active && s.boxes.card.iter().all(Option::is_none));
                assert_eq!(s.job.wallet.cash,paid);
            }
        }
    }
}

#[test]
fn split_run_transfers_the_load_and_scores_only_the_rider_still_on_top() {
    let mut party=Resort::new(&crate::land::Plain,3);
    let pad=|pressed,buttons,left|DeviceInput{device:Device::Pad as u32,pressed,buttons,left,..Default::default()};
    let click=|key|pad(key,key,[0.,0.]);
    party.seats[1].read(click(button::LEFT));
    for s in &mut party.seats {
        s.read(click(button::DOWN));
        s.read(click(button::A));
    }
    let (mut beats,mut skidding,mut landed)=([0;2],0,false);
    for _ in 0..2200 {
        for (k,s) in party.seats.iter_mut().enumerate() {
            let mut axes=[0.,0.];
            if s.boxes.support==Some(0) && s.boxes.on_deck(&s.rider) {
                let elapsed=beats[k];
                if k==0 {axes[0]=1.;}else{
                    axes[1]=if elapsed<60 {1.}else if elapsed<146 {-1.}else{0.};
                }
                if s.boxes.slide.lost {
                    assert_eq!(k,0);
                    assert_eq!(s.rider.y,top(0,s.rider.z));
                    skidding+=1;
                }
                assert_eq!(s.points,0);
                assert!(party.ticks>0);
                beats[k]+=1;
            }
            if s.boxes.slide.lost {axes=[1.,1.];}
            let action=if s.boxes.slide.lost {button::A|button::UP}else{0};
            s.read(pad(action,action,axes));
        }
        party.tick(2);
        let [a,b]=&party.seats;
        if a.boxes.on_deck(&a.rider) && b.boxes.on_deck(&b.rider) {
            assert!(party.feedback(1)[1]>0.35);
            let mut h=guns_audio::Heard::default();
            party.sound(2,&mut h);
            assert!(h.snow_grind>0.2);
            assert_eq!(h.snow_board+h.snow_skis,0.);
        }
        if a.boxes.card[0].is_some() && b.boxes.card[0].is_some() {
            assert_eq!((a.gear,b.gear),(1,0));
            assert_eq!(a.boxes.card[0].unwrap().name(),"SLIP");
            assert!(skidding>16 && a.rider.x-lane(a.offset)>HALF);
            assert_eq!(a.points,0);
            assert_eq!(a.phase,Phase::Riding);
            assert_eq!(a.falls,0);
            assert_eq!(b.boxes.card[0].unwrap().name(),"TRANSFER");
            assert!(b.points>=340 && b.rider.grounded);
            assert_eq!(b.boxes.card[0].unwrap().points,b.points);
            landed=true;
            break
        }
    }
    assert!(landed);
}

#[test]
fn pop_and_spin_go_switch_and_a_second_landing_cannot_repay() {
    for gear in 0..=1 {
        let mut s=Seat::new(gear,-1.6);
        s.run=PARK;s.ready();
        for key in [key::J,key::DOWN,key::DOWN,key::UP,key::SPACE] {
            s.read(DeviceInput{keys_pressed:key,..Default::default()});
        }
        assert!(s.boxes.active && s.stake()==0 && s.phase==Phase::Riding);
        let mut on=0;
        for _ in 0..1900 {
            let deck=s.boxes.on_deck(&s.rider);
            if deck {on+=1;}
            let action=deck && on==146;
            s.read(DeviceInput{
                keys_pressed:if action {key::SPACE}else{0},
                keys:if !deck && (1..=59).contains(&s.air) {key::RIGHT}else{0},
                ..Default::default()
            });
            s.tick(false);
            assert!(!(start(0)-14.0..end(0)+3.).contains(&s.safe[1]));
            if s.boxes.card[0].is_some() {break}
        }
        let card=s.boxes.card[0].unwrap();
        assert!(card.pop && card.exit.spin==1 && s.switch && s.points>=335);
        s.boxes.pending=Some(0);
        s.boxes.slide=card;
        assert!(s.boxes.bank(&s.rider,s.last).is_none());
        assert_eq!(s.boxes.card[0].unwrap().points,s.points);
        assert!(s.line.card.iter().all(Option::is_none));
    }
}

#[test]
fn late_side_entry_cannot_lift_a_rider_onto_the_plastic() {
    for side in [-1.,1.] {
        let mut boxes=Line{active:true,..Default::default()};
        let mut r=Rider::new(Sport::Board,lane(side),0.,start(1)+12.);
        r.x+=side*(HALF+0.03);
        r.y=surface(r.x,r.z,false).height;
        r.grounded=true;
        r.vx= -side*6.;r.vz=19.;
        let before=r;
        r.x+=r.vx*DT;
        boxes.arrive(&before,&mut r);
        assert!(boxes.support.is_none() && boxes.pending.is_none());
        assert!(side*(r.x-lane(side))>HALF && side*r.vx>0.);
    }
}

#[test]
fn sideways_remote_keeps_its_view_during_a_transfer() {
    use crate::remote::{sideways,End};
    let ring=|buttons,pressed|sideways(&DeviceInput{
        device:Device::Remote as u32,buttons,pressed,..Default::default()
    },End::Left);
    let mut s=Seat::new(1,-1.6);
    s.run=PARK;s.ready();
    for b in [button::LEFT,button::CLICK] {s.read(ring(b,b));}
    assert!(s.boxes.active && s.phase==Phase::Riding);
    let mut n=0;
    for _ in 0..1750 {
        let mut now=0;
        if s.boxes.on_deck(&s.rider) {
            n+=1;
            now=match n {1..=62=>button::RIGHT,63..=145=>button::LEFT,_=>0};
        }
        s.read(ring(now,if n==1 || n==63 {now}else{0}));
        assert!(!s.first_person);
        s.tick(false);
        if s.boxes.card[0].is_some() {break}
    }
    assert_eq!(s.boxes.card[0].unwrap().name(),"TRANSFER");
    s.read(ring(button::RIGHT,button::RIGHT));
    assert!(s.first_person);
}
