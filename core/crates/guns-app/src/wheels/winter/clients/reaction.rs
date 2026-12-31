//! A question, its answer and an unexpected change in footing can
//! overlap. Advance them on the guide's clock, once for both views.
use super::*;
use guns_core::math::{lag,sin,smoothstep};

#[derive(Clone,Copy,Default,Debug,PartialEq)]
pub(in super::super) struct Reaction {
    pub id:usize,
    pub side:f64,
    pub pitch:f64,
    pub answer:f64,
    pub glance:f64,
    pub nerves:f64,
    pub beat:f64,
    pub air:f64,
    pub alarm:f64,
}

impl Guest {
    pub(super) fn respond(&mut self,id:usize,sign:f64,tick:u32,until:u32,reply:Option<(u32,bool)>,hazard:f64) {
        let r=self.rider.as_mut().unwrap();
        let skill=f64::from(CLIENTS[id].skill);
        let c=&mut self.reaction;
        c.id=id;
        c.side= -sign;
        let dt=|start:u32|f64::from(tick.saturating_sub(start));
        let pulse=|t:f64|smoothstep(t,0.,32.)*(1.-smoothstep(t,85.,156.));
        // The lead skier looks across first. The other takes a moment to
        // register the pitch, then checks the guide's answer.
        let delay=if sign>0. {0.}else{27.+(5.-skill)*5.};
        let ask=if until==0 {-1.}else{dt(until.saturating_sub(480))-delay};
        let (heard,yes)=reply.map_or((-1.,false),|(at,yes)|(dt(at)-delay,yes));
        let release=1.-smoothstep(heard,0.,31.);
        c.glance=pulse(ask).max(pulse(heard))*(1.-smoothstep(hazard,0.,1.));
        c.pitch=if sign>0. {pulse(ask-14.)*release}else{0.};
        c.answer=pulse(heard-8.)*if yes {1.}else{-1.};
        let rate=0.072+0.003*skill;
        c.beat=sin(f64::from(tick)*rate+sign);
        let tense=smoothstep(r.speed(),5.+1.5*skill,13.+1.5*skill)*(5.-skill)*0.25;
        c.nerves+=(tense-c.nerves)*lag(DT,0.31);
        // At the cliff the skis are still supported metres above the
        // normal snow surface. Release them gradually after leaving it.
        c.air=smoothstep(self.clearance,0.,1.18);
        c.alarm=smoothstep(hazard,1.,1.27);
        if hazard>0. {
            self.compression=if r.fallen {1.}else{0.};
            r.lateral_g=0.;
        }
        r.normal_g=if r.grounded {1.+self.compression}else{0.};
        self.balance.step(r,self.compression);
    }

    // Fit across the length of the runners. A point sample snaps from
    // the uphill to the downhill face in one step at the park crest.
    pub(in super::super) fn grade(&self,r:&Rider,shelf:Option<V3>)->[f64;2] {
        let h=|x,z|height(x,z)+shelf.map_or(0.,|edge|rise(edge,x,z));
        let (x,z)=(r.x,r.z);
        [(h(x+0.86,z)-h(x-0.86,z))/1.72,(h(x,z+0.86)-h(x,z-0.86))/1.72]
    }

    pub(in super::super) fn motion(&self)->athlete::Motion {
        let mut c=self.reaction;
        let r=self.rider.as_ref().unwrap();
        let catch=r.fallen.then_some(athlete::Catch{side:1.,ticks:self.skid,..Default::default()});
        c.alarm*=1.-smoothstep(f64::from(self.skid),0.,46.);
        let pace=smoothstep(self.balance.speed,4.,15.);
        let skill=f64::from(CLIENTS[c.id].skill);
        let tuck=pace*smoothstep(skill,2.,5.)*0.76*(1.-c.pitch.max(c.answer.abs()));
        athlete::Motion{guest:Some(c),kit:self.balance.kit.sample,balance:Some(self.balance.pose),
            speed:Some(self.balance.speed),tuck,catch,posture:Some((c.air,0.)),..Default::default()}
    }

    pub(in super::super) fn impact(&self)->f32 {
        if !self.rider.is_some_and(|r|r.fallen) {return 0.}
        let pulse=(1.-self.skid as f32/40.).max(0.);
        pulse*pulse*pulse
    }

    // The bill is settled at first contact. Only the guest's remaining
    // momentum, the clothing and the powder carry on behind the result.
    pub(in super::super) fn slide(&mut self,wake:&mut spray::Wake,storm:bool) {
        if self.skid>=120 {return}
        let Some(r)=&mut self.rider else{return};
        if !r.fallen {return}
        self.skid+=1;
        let friction=if self.skid>=90 {0.}else{1.-lag(DT,0.155)};
        r.vx*=friction;
        r.vz*=friction;
        r.x+=r.vx*DT;
        r.z+=r.vz*DT;
        let y=height(r.x,r.z);
        r.vy=(y-r.y)/DT;
        r.y=y;
        r.edge*=0.92;
        self.compression=1.-smoothstep(f64::from(self.skid),5.,46.);
        self.balance.step(r,self.compression);
        wake.slide(r,hill::depth(r.x,r.z,storm),storm,self.skid,1.);
    }
}

#[test]
fn the_guide_feels_the_guest_land_once_in_the_correct_seat() {
    let mut resort=Resort::new(&crate::land::Plain,3);
    let s=&mut resort.seats[1];
    s.gear=GUIDE;
    s.ready();
    s.begin();
    let mut silent=0;
    let mut hits=0;
    let mut stopped=0;
    for _ in 0..5200 {
        let s=&mut resort.seats[1];
        if s.job.offer>0 {s.answer(true);}
        resort.tick(2);
        if resort.seats[1].job.hazard==0. {continue}
        let mut out=guns_audio::Heard::default();
        resort.sound(2,&mut out);
        assert_eq!(resort.feedback(0),[0.;2]);
        let [low,high]=resort.feedback(1);
        assert_eq!(out.snow_landing,high);
        if !resort.seats[1].job.failed {
            assert_eq!((low,high,out.snow_powder),(0.,0.,0.));
            silent+=1;
        }else if high==1. {
            hits+=1;
            assert_eq!(out.snow_powder,1.);
        }else if out.snow_powder==0. {
            assert_eq!([low,high],[0.;2]);
            stopped+=1;
        }
    }
    assert!(silent>30 && hits==1 && stopped>200,"flight {silent}, hits {hits}, stopped {stopped}");
}
