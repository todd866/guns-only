//! The festival tow. Two taut spans, fixed at the towers. The visible
//! sleeve, support ski and contact solver sample the same loaded curve.
use super::{DT,Rider,V3,v3,skyline::{ON,OFF,X,cable,tangent}};
use guns_core::math::{lag,smoothstep};

pub(super) const N:usize=64;
pub(super) const SECOND:f64=2.6;
const STEP:f64=(OFF-ON)/N as f64;
const MID:f64=(ON+OFF)*0.5;

struct Span {
    delta:[V3;N+1],
    velocity:[V3;N+1],
}

#[derive(Default)]
pub(super) struct Tow {
    span:Option<Box<Span>>,
    pub lane:f64,
    ringing:u32,
    pub pulse:f64,
    pub sway:f64,
    pub trail:u32,
    pub bend:f64,
    pub reach:f64,
    pub entry:f64,
    pub roll_rate:f64,
}

fn cell(z:f64)->(usize,f64) {
    let u=((z-ON)/STEP).clamp(0.,N as f64);
    let i=(u as usize).min(N-1);
    (i,u-i as f64)
}

impl Tow {
    pub fn axis(&self)->f64 {X+self.lane}

    pub fn point(&self,z:f64)->V3 {
        let (i,f)=cell(z);
        let node=|n| {
            let at=ON+n as f64*STEP;
            let shift=self.span.as_ref().map_or(V3::ZERO,|s|s.delta[n]);
            v3(self.axis(),cable(at),at)+shift
        };
        node(i).lerp(node(i+1),f)
    }

    pub fn direction(&self,z:f64)->V3 {
        let a=self.point(z-0.85);
        let b=self.point(z+0.85);
        (b-a)/(b.z-a.z).max(0.01)
    }

    // Limited assistance within a ski length of the crossing. Fit the end
    // velocity as well as position so the ski arrives travelling down the
    // line. A bank away, a folded wing or a low pass cancels the reach.
    pub fn approach(&mut self,r:&Rider,next:&mut Rider,input:super::Input) {
        let dz=ON-r.z;
        let entering=self.reach==0.;
        if !(0.0..24.).contains(&dz) || r.vz<4. || r.fallen || r.grounded || r.wing<0.55
            || next.grounded || next.fallen || !next.canopy_requested() || input.lean< -0.15
            || r.edge.abs()>0.42 || input.turn.abs()>0.32 {
            self.reach=0.;self.entry=0.;
            return
        }
        let t=(dz/r.vz).max(DT);
        let x=self.axis()-r.x;
        let y=cable(ON)-r.y;
        let slope=tangent(ON)*r.vz;
        // A brief correction can return to trim, even in the last half
        // second, but only if the remaining flight can close the gap.
        let travel=0.5*6.5*t*t;
        if t>1.65 || (x-r.vx*t).abs()>(travel+0.09).min(2.15) || (y-r.vy*t).abs()>(travel+0.12).min(1.65) {
            self.reach=0.;self.entry=0.;
            return
        }
        if entering {self.entry=(r.vx*t-x).clamp(-2.,2.);}
        self.reach=1.-smoothstep(t,0.,1.65);
        let steer=|gap:f64,v:f64,end:f64| {
            let a=(6.*gap/t-4.*v-2.*end)/t;
            a.clamp(-6.5,6.5)*DT
        };
        // Blend the pilot's final trim into the free-flight step. The
        // downhill velocity still comes from the sail. A flare opts out.
        let w=smoothstep(self.reach,0.,0.16);
        next.vx+=w*(r.vx+steer(x,r.vx,0.)-next.vx);
        next.vy+=w*(r.vy+steer(y,r.vy,slope)-next.vy);
        next.x=r.x+next.vx*DT;
        next.y=r.y+next.vy*DT;
    }

    pub fn catch(&mut self,speed:f64) {
        self.reach=1.;
        self.pulse=(0.45+speed*0.045).min(1.);
        self.roll_rate=0.;
    }

    pub fn release(&mut self,jump:bool,lost:bool) {
        self.reach=0.;
        self.pulse=if lost {0.95}else if jump {0.56}else{0.39};
    }

    // Wave speed is 58 m/s. With 2.03 m spacing the Courant number is
    // below 0.24 at 120 Hz. The rider load goes to the two adjacent
    // nodes, including the reaction carried directly by a tower.
    pub fn advance(&mut self,load:Option<(f64,f64,f64)>) {
        self.pulse*=0.92;
        let load_pulse=if load.is_some() {self.pulse}else{0.};
        self.bend+=(load_pulse-self.bend)*lag(DT,0.081);
        if load.is_none() {
            self.roll_rate*=0.91;
            self.trail=self.trail.saturating_sub(1);
        }else{self.trail=37;}
        let mut thrust=V3::ZERO;
        let mut at=0;
        let mut f=0.;
        if let Some((z,balance,wing))=load {
            self.ringing=600;
            let handover=1.-wing*0.68;
            thrust=v3(9.*balance,-46.*handover*(1.+0.35*self.pulse),0.);
            (at,f)=cell(z);
            self.span.get_or_insert_with(||Box::new(Span{delta:[V3::ZERO;N+1],velocity:[V3::ZERO;N+1]}));
        }else if self.ringing==0 {
            self.span=None;
            return
        }else{self.ringing-=1;}
        let Some(s)=self.span.as_mut() else{return};
        let k=(58./STEP)*(58./STEP);
        for j in 1..N {
            if j==N/2 {continue}
            let spring=(s.delta[j-1]+s.delta[j+1]-s.delta[j]*2.)*k;
            let weight=if j==at {1.-f}else if j==at+1 {f}else{0.};
            s.velocity[j]+=(spring+thrust*weight-s.velocity[j]*2.5)*DT;
        }
        for j in 1..N {s.delta[j]+=s.velocity[j]*DT;}
    }

    pub fn ride(&mut self,r:&mut Rider,dz:f64) {
        let last=self.point(r.z);
        let p=self.point(r.z+dz);
        let along=self.direction(p.z);
        if r.z<MID && p.z>=MID {self.pulse=0.84;}
        r.z=p.z;
        r.vx=(last.x-r.x)/DT+along.x*r.vz;
        r.vy=(last.y-r.y)/DT+along.y*r.vz;
        r.x=p.x;
        r.y=p.y;
        self.sway=p.x-self.axis();
    }
}

#[test]
fn load_moves_the_wire_but_not_a_tower_or_the_next_span() {
    let mut tow=Tow::default();
    let pins=[ON,MID,OFF].map(|z|tow.point(z));
    let z=(ON+MID)*0.5;
    let rest=tow.point(z);
    let beyond=tow.point(z+MID-ON);
    let mut peak=0_f64;
    for _ in 0..360 {
        tow.advance(Some((z,0.8,0.)));
        assert_eq!(pins,[ON,MID,OFF].map(|z|tow.point(z)));
        assert_eq!(beyond,tow.point(z+MID-ON));
        peak=peak.max((tow.point(z)-rest).length());
    }
    let p=tow.point(z);
    assert!(p.x>rest.x+0.04 && p.y<rest.y-0.34 && peak<0.95);
    let mut rebound=false;
    for _ in 0..599 {
        tow.advance(None);
        rebound|=tow.point(z).y>rest.y+0.02;
    }
    assert!(rebound && (tow.point(z)-rest).length()<0.003);
    for _ in 0..2 {tow.advance(None);}
    assert_eq!(tow.point(z),rest);
    assert!(tow.span.is_none());
}

#[test]
fn the_support_ski_tracks_both_spans_and_the_tower_pulse() {
    use super::skyline::Event;
    use super::{Input,Sport,height};
    let mut e=Event::default();
    e.riding=true;
    let mut r=Rider::new(Sport::Wing,X,cable(ON),ON);
    r.vz=10.;
    let mut loaded=[false;2];
    let mut saddle=false;
    for _ in 0..1600 {
        let last=r.z;
        if !e.grind(&mut r,Input::default()) {break}
        let p=e.tow.point(r.z);
        let under=cable(r.z)-r.y;
        loaded[usize::from(r.z>MID)]|=under>0.2;
        if last<MID && r.z>=MID {saddle=e.tow.pulse>0.75;}
        assert_eq!(p,v3(r.x,r.y,r.z));
        assert!(r.y-height(r.x,r.z)>1.1 && r.vy.abs()<9. && r.grounded);
    }
    assert!(saddle && loaded==[true,true]);
    assert_eq!(r.z,OFF);
    assert!(!r.grounded && !e.riding && (e.cable_metres-(OFF-ON)).abs()<1e-8);
}

#[test]
fn ski_cannot_snap_up_from_below_or_latch_after_a_missed_entry() {
    use super::{Sport,skyline::Event};
    for (offset,rise,edge) in [(0.,-0.55,0.),(0.,0.6,0.),(0.55,0.,0.),(0.,0.,0.77)] {
        let mut e=Event::default();
        let mut before=Rider::new(Sport::Wing,X+offset,cable(ON)+rise,ON-0.04);
        before.grounded=false;before.vz=10.;before.vy= -3.;before.edge=edge;
        let mut r=before;r.z+=0.08;
        e.cross(&before,&mut r,1,&Default::default());
        assert!(!e.riding && r.x==before.x && r.y==before.y);
        before.x=X;before.y=cable(ON);before.edge=0.;
        r=before;r.z+=0.08;
        e.cross(&before,&mut r,2,&Default::default());
        assert!(!e.riding && e.cable_metres==0.);
    }
}

#[test]
fn lean_out_and_pop_off_are_distinct_and_neither_earns_extra_distance() {
    use super::{Sport,Input,skyline::Event};
    for jump in [false,true] {
        let mut e=Event::default();
        e.riding=true;
        let mut r=Rider::new(Sport::Wing,X,cable(ON),ON);
        r.vz=10.;
        for i in 0..420 {
            let vy=r.vy;
            let input=Input{turn:if jump {0.}else{1.},jump:jump && i==185,lean:0.};
            if e.grind(&mut r,input) {continue}
            if jump {assert!(r.vy-vy>3.4 && r.vx.abs()<0.1);}
            else {assert!(r.vx>=3.2 && r.vy==vy);}
            break
        }
        assert!(!e.riding && !r.grounded && e.cable_metres>3. && e.cable_metres<25.);
        let banked=e.score();
        assert_eq!(banked,(2.*e.cable_metres).round() as u32);
        for _ in 0..45 {assert!(!e.grind(&mut r,Input::default()));}
        assert_eq!(banked,e.score());
    }
}
