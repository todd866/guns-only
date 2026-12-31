//! Summit to the village. All scores are crossings in the live simulation.
//! The suspended tow is a separate stunt span, away from passenger chairs.
use super::*;
use guns_core::math::{atan2,lerp,sin,smoothstep,wrap_pi};

pub(super) const RIM:f64=0.95;
pub(super) const START:f64=120.;
pub(super) const X:f64= -205.;
pub(super) const ON:f64=1090.;
pub(super) const OFF:f64=1220.;
pub(super) const KICK:f64=1815.;
// Distance down course, lateral offset, altitude above sea level, radius.
// Zero altitude marks snow gates. The pilot and canopy must clear each rim.
pub(super) const GATES:[[f64;4];9]=[
    [320.,0.,781.,15.],[520.,-11.,699.,14.],[720.,12.,614.,14.],[920.,0.,529.,15.],
    [1340.,0.,0.,8.],[1470.,-5.,0.,7.],[1590.,5.,0.,7.],
    [2020.,0.,195.,15.],[2240.,0.,139.,14.],
];

// A level platform bridges the cross-slope under the two start lanes.
pub(super) fn deck_height()->f64 {height(X,START)+4.}

pub(super) fn cable(z:f64)->f64 {
    let u=((z-ON)/(OFF-ON)).clamp(0.,1.);
    // The first saddle sits at the height of the final glide. Each
    // span has its own unloaded sag between the fixed sheaves.
    let q=if u<0.5 {u*2.}else{2.*u-1.};
    313.+(1580.-z)*0.279+4.85-3.25*u-1.04*q*(1.-q)
}

pub(super) fn tangent(z:f64)->f64 {
    let z=z.clamp(ON+0.5,OFF-0.5);
    cable(z+0.5)-cable(z-0.5)
}

// A single yielding contact per gate. The normal locates the hit on the
// obstacle. Side is relative to the rider, including outside brushes.
#[derive(Clone,Copy,Debug)]
pub(super) struct Brush {
    pub gate:usize,
    pub normal:[f64;2],
    pub outward:f64,
    pub side:f64,
    pub force:f64,
    pub tick:u32,
    pub cloth:bool,
}

impl Brush {
    pub fn deflect(self,r:&mut Rider) {
        // Rotate a fraction of forward speed into sideslip. The soft
        // hardware takes energy out, without kicking a ski off the snow.
        let drag=self.force*if self.cloth {0.048}else{0.072};
        let slip=drag*if r.grounded {0.22}else{0.044};
        r.vx-=self.side*slip*r.vz;
        r.vz*=1.-drag;
        if r.grounded {
            let grade=surface(r.x,r.z,false);
            r.vy=r.vx*grade.dx+r.vz*grade.dz;
        }
    }
}

// Score at the crossing plane, before any deflection. Test the inflated
// rim, not a solid disc: it must still be possible to go around a gate.
pub(super) fn strike(gate:usize,before:&Rider,r:&Rider,tick:u32,sail:&breeze::Sail)->Option<Brush> {
    let [z,dx,y,radius]=GATES[gate];
    if before.z>=z || r.z<z || r.fallen {return None}
    let t=(z-before.z)/(r.z-before.z);
    let x=lerp(before.x,r.x,t)-X-dx;
    let foot=lerp(before.y,r.y,t);
    let mut best=None;
    let mut depth=0.;
    let speed=(r.vz/8.).clamp(0.,1.);
    if y==0. {
        let side=x.signum();
        let gap=radius-x.abs();
        if gap.abs()>=0.55 || foot>height(X+dx+side*radius,z)+4. {return None}
        return Some(Brush{gate,normal:[side,0.],outward:gap.signum(),side:side*gap.signum(),tick,cloth:false,
            force:speed*(1.-0.76*gap.abs()/0.55)})
    }
    let high=foot+1.-y;
    let outward=(radius*radius-x*x-high*high).signum();
    let mut check=|px:f64,py:f64,pad:f64,span:Option<f64>|{
        let d=(px*px+py*py).sqrt();
        let overlap=(d+pad-radius).min(radius+RIM+pad-d);
        if overlap<=depth+1e-9 {return}
        depth=overlap;
        let normal=[px/d,py/d];
        // Use span for the brake hand and cloth. A banked crown can
        // sit farther to one side than the opposite tip is from the pilot.
        let side=span.unwrap_or(normal[0]*outward);
        let force=speed*(0.25+0.75*(depth/0.8).min(1.));
        best=Some(Brush{gate,normal,side,tick,cloth:span.is_some(),force,outward});
    };
    for (h,pad) in [(0.12,0.32),(0.55,0.36),(1.,0.47),(1.48,0.32)] {
        check(x,foot+h-y,pad,None);
    }
    if r.wing>0.02 {
        // For each half of the arch the deepest contact is at an
        // endpoint, the nearest point to the centre or an intersection
        // with the middle of the tube. Keep the actual span coordinate.
        let [crown,left,right]=breeze::arch(r,sail);
        let (cx,cy)=(x+(crown.x-r.x),foot-y+(crown.y-r.y));
        check(cx,cy,0.25,Some(0.));
        for (side,tip) in [(-1.,left),(1.,right)] {
            let (dx,dy)=(tip.x-crown.x,tip.y-crown.y);
            let length2=dx*dx+dy*dy;
            if length2<1e-12 {continue}
            let closest=-(cx*dx+cy*dy)/length2;
            let h=radius+RIM*0.5;
            let spread=(closest*closest+(h*h-cx*cx-cy*cy)/length2).max(0.).sqrt();
            for u in [closest-spread,closest+spread] {
                let u=u.clamp(0.,1.);
                check(cx+dx*u,cy+dy*u,0.25,Some(side*u));
            }
        }
    }
    best
}

#[derive(Default)]
pub(super) struct Event {
    pub active:bool,
    pub next:usize,
    pub hits:u32,
    pub cable_metres:f64,
    pub riding:bool,
    pub tow:tow::Tow,
    pub balance:f64,
    pub relaunch:bool,
    skied:bool,
    pub applause:f64,
    pub celebration:u32,
    // Independent of the score and the first five seconds of celebration.
    pub wave:u32,
    pub wind:[f64;3],
    pub brush:Option<Brush>,
    pub last:Option<(u32,bool)>,
    pub best:u32,
    caught:bool,
    pub landing:u32,
}

impl Event {
    pub fn reset(&mut self) {
        *self=Self{active:self.active,best:self.best,..Default::default()};
    }

    pub fn score(&self)->u32 {
        self.hits*100+(self.cable_metres*2.).round() as u32+if self.relaunch {150}else{0}+self.landing
    }

    pub fn finish(&mut self,miss:Option<f64>,falls:u32) -> u32 {
        self.landing=miss.map_or(0,|d|{let quality=(1.-d/25.).max(0.);(1000.*quality*quality).round() as u32});
        let points=self.score().saturating_sub(falls*100);
        self.best=self.best.max(points);
        self.applause=0.40+0.6*f64::from(self.landing)/1000.;
        points
    }

    pub fn wave_motion(&self,side:f64)->[f64;3] {
        let t=f64::from(self.wave);
        let pulse=|a,b,c,d|smoothstep(t,a,b)*(1.-smoothstep(t,c,d));
        // Look, turn the shoulder, then move the hand in two arcs. Let
        // the hand drop before the skier turns back to the run.
        let look=side*pulse(1.,40.,181.,237.);
        let raise=side*pulse(13.,61.,155.,210.);
        let sweep=sin((t-59.)*0.125)*pulse(48.,64.,147.,168.);
        [look,raise,sweep]
    }

    pub fn response(&self)->f64 {
        let tick=f64::from(self.wave);
        if tick<35. {0.}else{0.52*(1.-smoothstep(tick,105.,346.))}
    }

    pub fn launch(&mut self,r:&mut Rider) {
        r.y=deck_height();
        r.vz=12.;
        r.grounded=false;
        r.wing=0.32;
    }

    pub fn brace(&self,tick:u32)->[f64;2] {
        let Some(b)=self.brush else{return [0.;2]};
        let age=f64::from(tick.saturating_sub(b.tick));
        let load=b.force*guns_core::math::smoothstep(age,0.,11.)*(1.-guns_core::math::smoothstep(age,15.,82.));
        [load*b.side,load]
    }

    pub fn pulse(&self,tick:u32)->f64 {
        self.brush.map_or(0.,|b|b.force*(1.-f64::from(tick.saturating_sub(b.tick))/24.).max(0.))
    }

    pub fn trim(&mut self,before:&Rider,r:&mut Rider,input:Input) {
        if !self.caught {self.tow.approach(before,r,input);}
    }

    pub fn cross(&mut self,before:&Rider,r:&mut Rider,tick:u32,sail:&breeze::Sail) {
        if !self.caught && before.z<ON && r.z>=ON {
            self.caught=true;
            let u=(ON-before.z)/(r.z-before.z);
            let dx=lerp(before.x,r.x,u)-self.tow.axis();
            let dy=lerp(before.y,r.y,u)-cable(ON);
            self.riding = !r.fallen && !r.grounded && dx.abs()<0.09 && dy.abs()<0.12 &&
                r.vz>4. && r.edge.abs()<0.55 && r.vy-r.vz*tangent(ON)<0.6;
            if self.riding {
                self.balance=(self.tow.entry*0.16+r.edge*0.48+r.vx*0.17).clamp(-0.84,0.84);
                self.tow.catch(r.vz);
                self.cable_metres+=r.z-ON;
                r.grounded=true;
                let p=self.tow.point(r.z);
                r.x=p.x;r.y=p.y;
                r.vy=tangent(r.z)*r.vz;
                r.vx=0.;
                r.stow_on_wire();
            }else{self.tow.reach=0.;}
        }
        if r.grounded && (1760.0..KICK).contains(&r.z) {self.skied = !r.fallen;}
        if !r.fallen && self.skied && r.z>=KICK && r.z<2080. && !r.grounded && r.wing>0.6 && r.y-height(r.x,r.z)>3. {
            self.relaunch=true;
        }
        let Some(&[z,dx,y,radius])=GATES.get(self.next) else{return};
        if r.z<z {return}
        if r.fallen || before.z>=z {
            self.last=Some((tick,false));
            self.next+=1;
            return
        }
        let f=(z-before.z)/(r.z-before.z);
        let off=lerp(before.x,r.x,f)-X-dx;
        let high=lerp(before.y,r.y,f)+1.-y;
        let inside=if y==0. {r.grounded && off.abs()<=radius}
            else {!r.grounded && r.wing>0.5 && off*off+high*high<=radius*radius};
        let brush=strike(self.next,before,r,tick,sail);
        if let Some(b)=brush {
            self.brush=brush;
            b.deflect(r);
        }
        let hit=inside && brush.is_none();
        self.next+=1;
        self.hits+=u32::from(hit);
        self.last=Some((tick,hit));
    }

    // Momentum down a sagging span. Steering moves the centre of gravity.
    // A jump or a lost balance breaks contact and immediately returns the
    // rider to the flight solver, which can catch the wing again.
    pub fn grind(&mut self,r:&mut Rider,input:Input)->bool {
        if !self.riding {
            self.tow.advance(None);
            return false
        }
        // A correction takes a moment to reach the hips. Keep a little
        // roll velocity when the player lets go of the stick.
        let rate=input.turn*2.6+self.wind[0]*0.064+self.balance*0.055-self.tow.sway*0.42;
        self.tow.roll_rate+=(rate-self.tow.roll_rate)*guns_core::math::lag(DT,0.095);
        self.balance+=DT*self.tow.roll_rate;
        let lost=self.balance.abs()>1.;
        if input.jump || lost || r.z>=OFF {
            self.riding=false;
            self.tow.advance(None);
            self.tow.release(input.jump,lost);
            r.grounded=false;
            r.vy+=if input.jump {3.5}else if lost {0.}else{1.};
            r.vx+=self.balance*if lost {3.2}else{1.8};
            return false
        }
        self.tow.advance(Some((r.z,self.balance,r.wing)));
        let slope=self.tow.direction(r.z).y;
        r.vz=(r.vz+DT*(-9.81*slope-0.28+input.lean*0.85)).clamp(6.,18.);
        let dz=(r.vz*DT).min(OFF-r.z);
        self.tow.ride(r,dz);
        self.cable_metres+=dz;
        r.yaw*=0.92;
        r.edge=guns_core::math::approach(r.edge,self.balance*0.65,DT*6.);
        r.stow_on_wire();
        r.grounded=true;
        r.skid=0.;
        true
    }

    pub fn cue(&self,r:&Rider,ticks:u32,action:&str)->String {
        if self.riding {
            let tip=if self.balance>0.3 {"LEAN LEFT"}else if self.balance< -0.3 {"LEAN RIGHT"}else{"BALANCED"};
            return format!("CABLE  {:.0} M   /   {tip}   /   {action}  POP",self.cable_metres)
        }
        if let Some((t,hit))=self.last && ticks.saturating_sub(t)<110 {
            if let Some(b)=self.brush.filter(|b|b.tick==t) {
                let part=if b.cloth {"WINGTIP"}else if GATES[b.gate][2]==0. {"POLE"}else{"RIM"};
                return format!("{part} CLIP   /   NO SCORE")
            }
            return if hit {"CLEAR   +100".into()}else{"MISSED   /   KEEP GOING".into()}
        }
        if !self.riding && !r.canopy_requested() && r.z<915. {
            return format!("{action}  RAISE WING")
        }
        if (925.0..ON).contains(&r.z) {
            let dx=self.tow.axis()-r.x;
            let side=if dx>1.95 {"RIGHT"}else if dx< -1.95 {"LEFT"}else{"HOLD"};
            return format!("TOW CABLE  {:.0} M   /   {side}   /   LEVEL SKIS",ON-r.z)
        }
        if (1620.0..KICK).contains(&r.z) && !r.canopy_requested() {
            return format!("SECOND LIP  {:.0} M   /   {action}  OPEN AT LIP",KICK-r.z)
        }
        if let Some(&[z,dx,y,_])=GATES.get(self.next) {
            let yaw=atan2(r.vx,r.vz);
            let angle=wrap_pi(atan2(X+dx-r.x,(z-r.z).max(1.))-yaw);
            let side=if angle>0.045 {"RIGHT"}else if angle< -0.045 {"LEFT"}else{"ON LINE"};
            let kind=if y==0. {"SKI"}else{"RING"};
            return format!("{kind}  {}   /   {:.0} M   /   {side}",self.next+1,z-r.z)
        }
        "TOWN GREEN   /   AIM FOR GOLD".into()
    }
}

#[test]
fn a_tucked_tip_clears_the_ring_before_the_lines_pull_tight() {
    let [z,_,y,rad]=GATES[0];
    for side in [-1.,1.] {
        let mut r=Rider::new(Sport::Wing,X+side*(rad-2.),y-3.7,z-0.06);
        r.grounded=false;r.wing=1.;r.vz=9.;
        let before=r;
        r.z=z+0.04;
        let hit=strike(0,&before,&r,1,&Default::default()).unwrap();
        assert!(hit.cloth && hit.side*side>0.9);
        let mut fold=[0.;2];
        fold[usize::from(side>0.)]=1.;
        let mut sail=breeze::Sail::default();
        sail.luff=breeze::Luff{fold,swing:1.,surge:0.};
        let mut e=Event::default();
        e.cross(&before,&mut r,1,&sail);
        assert_eq!((e.hits,e.next),(1,1));
        assert!(e.brush.is_none());
        // The opposite loose tip cannot save a strike on the loaded side.
        fold.reverse();
        sail.luff.fold=fold;
        assert!(strike(0,&before,&r,1,&sail).is_some());
    }
}
