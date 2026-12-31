//! Coherent terrain wind for all wing runs. Evaluate the same field at future
//! simulation ticks for the landing instrument. No random or wall clock input.
use super::*;
use guns_core::math::{sin,cos,lerp,smoothstep};

pub(super) fn wind(x:f64,y:f64,z:f64,ticks:u32,storm:bool)->[f64;3] {
    Air{ticks,storm,skyline:true}.at(x,y,z)
}

#[derive(Clone,Copy,PartialEq)]
pub(super) struct Air {
    pub ticks:u32,
    pub storm:bool,
    pub skyline:bool,
}

// Pendulum and incidence are shared by the flying model and the visible
// ribs. The glider can pitch back under brake before either tip folds.
pub(super) struct Rig {
    pub bank:f64,
    pub lag:f64,
    pub boom:f64,
    pub glide:f64,
}

pub(super) fn rig(edge:f64,w:f64,shape:[f64;5],pull:f64,luff:Luff)->Rig {
    let active=smoothstep(w,0.30,0.80);
    let sway=shape[0].clamp(-0.26,0.26);
    let pitch=shape[1].clamp(-0.28,0.28);
    let pressure=shape[2].clamp(-0.45,0.20);
    Rig{
        bank:edge.clamp(-1.,1.)*(0.24+0.24*w)+sway*(0.35+0.65*w),
        lag: -0.14-(1.-w)*1.02-pitch*w-0.10*pull*w+luff.pitch()*active,
        boom:1.65+1.85*w+0.14*pressure*w-luff.shorten()*active,
        glide:0.10*w-0.35*(1.-w)-0.65*pitch*w-0.14*pull*w+0.16*(luff.surge-luff.swing)*active,
    }
}

// Both wind and gate clearance use the quarter chord of the banked arch.
// Three stations follow the mean skin. Individual cell ripples and the
// helmet camera's hand offsets never feed back into the flight path.
pub(super) fn arch(r:&Rider,sail:&Sail)->[V3;3] {
    let w=r.wing.clamp(0.,1.);
    let luff=sail.luff;
    let f=V3::from_heading(r.yaw,0.);
    let right=V3::UP.cross(f);
    let Rig{bank,lag,boom,glide}=rig(r.edge,w,sail.shape,sail.pull,luff);
    let (s,c)=(sin(bank),cos(bank));
    let up=V3::UP*c+right*s;
    let along=right*c-V3::UP*s;
    let normal=up*cos(glide)+f*sin(glide);
    let chord=f*cos(glide)-up*sin(glide);
    // Harness height and setback in the suspended pose. Grow the
    // envelope from the boots during deployment, just as the lines load.
    let origin=v3(r.x,r.y,r.z);
    let anchor=V3::UP*(1.18-0.065*luff.depth())-f*0.09;
    let apex=anchor+up*(boom*cos(lag))+f*(boom*sin(lag));
    let centre=origin+(apex+chord*0.315+normal*(0.21-0.06*luff.depth()))*w;
    let active=smoothstep(w,0.30,0.80);
    let radius=2.98*(0.30+0.70*w)*(1.+0.06*sail.shape[2]);
    let [left,right]=[0,1].map(|i|{
        let side=if i==0 {-1.}else{1.};
        let tuck=Fold(luff.fold[i]*active);
        let phi=side*(0.60+0.18*w+0.05*sail.shape[2])+sail.shape[3]*0.85*w;
        let across=radius*sin(phi)*tuck.width();
        let rise=0.46*sail.load[i]-radius*(1.-cos(phi))-tuck.drop()+0.07*(1.-tuck.0);
        origin+(apex+along*across+normal*rise-chord*(0.332+tuck.sweep()))*w
    });
    [centre,left,right]
}

impl Air {
    pub fn later(self,n:u32)->Self {Self{ticks:self.ticks.wrapping_add(n),..self}}
    #[cfg(test)]
    pub fn rider(self,r:&Rider)->[f64;3] {self.section(r,&Sail::default()).mean}

    // Three stations along the loaded quarter chord. As the wing opens the
    // aerodynamic centre rises from ski level to the loaded arch. Use
    // only state available to both the live rider and the forecast.
    pub fn section(self,r:&Rider,sail:&Sail)->Section {
        let w=r.wing.clamp(0.,1.);
        if w<0.02 {
            let mean=self.at(r.x,r.y,r.z);
            return Section{mean,tips:[mean;2]}
        }
        let [centre,left,right]=arch(r,sail);
        let crown=self.at(centre.x,centre.y,centre.z);
        let tips=[left,right].map(|p|self.at(p.x,p.y,p.z));
        let mean=std::array::from_fn(|i|(tips[0][i]+4.*crown[i]+tips[1][i])/6.);
        Section{mean,tips}
    }
    pub fn at(self,x:f64,y:f64,z:f64)->[f64;3] {
        let Self{ticks,storm,skyline}=self;
        let prevailing=if skyline {
            let high=1.-smoothstep(z,1140.,1550.);
            [if storm {3.4}else{0.},lerp(if storm {-2.0}else{-2.87},if storm {-6.5}else{-6.75},high)]
        }else{[if storm {4.}else{1.1},-2.5]};
        field(x,y,z,ticks,storm,prevailing)
    }
}

fn field(x:f64,y:f64,z:f64,ticks:u32,storm:bool,[wx,wz]:[f64;2])->[f64;3] {
    let t=f64::from(ticks)*DT;
    let speed=(wx*wx+wz*wz).sqrt();
    let (a,b)=(wx/speed,wz/speed);
    let ground=height(x,z);
    let clearance=(y-ground).max(0.);
    // Broad ridge lift, sheltered lee pockets and a ground boundary layer.
    // Sample along the prevailing flow, not along the pilot's heading.
    let upwind=height(x-44.*a,z-44.*b);
    let downwind=height(x+44.*a,z+44.*b);
    let slope=((downwind-upwind)/88.).clamp(-0.7,0.7);
    let near=1.-smoothstep(clearance,2.,110.);
    let lee=smoothstep(upwind-ground,2.,21.)*near;
    let ridge=((ground-(upwind+downwind)*0.5)/14.).clamp(-0.6,1.);
    let shear=smoothstep(clearance,0.,18.);
    let exposure=1.+near*(0.12*ridge-0.42*lee)-0.13*(1.-shear);
    // Two travelling eddies. Their phase advects with the wind, so adjacent
    // wings and streamers see the same gust crossing the course.
    // Open runs have one prevailing flow. Keep their eddies coherent
    // across the whole valley, including where the surface is sheltered.
    let phase=((x*a+z*b)-t*speed)*0.052;
    let lateral=(x*b-z*a)*0.075;
    let eddy=sin(phase+y*0.031)*cos(lateral+t*0.28);
    let pulse=sin(phase*0.43+lateral*0.32)*0.7+eddy*0.3;
    let rough=if storm {1.25+lee*1.6}else{0.23+lee*0.5};
    let cross=eddy*rough;
    let flow=speed*exposure+rough*pulse*0.52;
    let vertical=(speed*slope*near*0.17+rough*pulse*0.52)*(0.22+0.78*shear);
    [a*flow+b*cross,vertical,b*flow-a*cross]
}

#[derive(Default,Clone,Copy,Debug,PartialEq)]
pub(super) struct Section {
    pub mean:[f64;3],
    tips:[[f64;3];2],
}

impl Section {
    // Relative dynamic pressure and change in incidence on each side.
    // Subtract the shared flow so a uniform gust cannot twist the wing.
    fn load(self,r:&Rider)->[f64;2] {
        let relative=|[x,y,z]:[f64;3]|v3(r.vx-x,r.vy-y,r.vz-z);
        let centre=relative(self.mean);
        let q=centre.length_sq().max(36.);
        let n=V3::UP*cos(r.edge)+V3::UP.cross(V3::from_heading(r.yaw,0.))*sin(r.edge);
        self.tips.map(|tip|{
            let local=relative(tip);
            let pressure=(local.length_sq()-centre.length_sq())/q;
            let incidence=(centre-local).dot(n)/q.sqrt();
            (pressure*1.8+incidence*6.).clamp(-0.38,0.28)
        })
    }
}

// Loss of section pressure is distinct from packing the wing away. Each
// half empties and refills at its own rate, but the harness carries both.
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(super) struct Luff {
    pub fold:[f64;2],
    // Positive with the canopy behind the pilot, negative on the overshoot.
    pub swing:f64,
    pub surge:f64,
}

// Shared displacement of a tucked cell. The visible ribs interpolate
// from zero at the crown to the full amount at each sampled tip.
#[derive(Clone,Copy)]
pub(super) struct Fold(pub f64);
impl Fold {
    pub fn width(self)->f64 {1.-0.24*self.0}
    pub fn drop(self)->f64 {0.72*self.0}
    pub fn sweep(self)->f64 {0.34*self.0}
}

impl Luff {
    pub fn pitch(self)->f64 {-0.285*self.swing+0.24*self.surge}
    pub fn shorten(self)->f64 {0.34*self.depth()}
    pub fn depth(self)->f64 {0.5*(self.fold[0]+self.fold[1])}

    fn advance(&mut self,rate:&mut f64,r:&Rider,load:[f64;2],air:u32) {
        // Avoid reading the first low-speed instant above a lip as a collapse.
        let stall=r.wing_stall*smoothstep(f64::from(air),6.,34.)*smoothstep(r.wing,0.3,0.85);
        // A well-fed tip goes soft last and takes up its lines first.
        for (v,local) in self.fold.iter_mut().zip(load) {
            let target=(stall*(1.-0.78*local)).clamp(0.,1.);
            let k=if target>*v {9.-4.*local}else{4.8+5.*local};
            *v+=(target-*v)*(k*DT).clamp(0.,1.);
        }
        // The canopy falls behind the pilot, then swings past on release.
        *rate+=DT*(33.*(stall-self.swing)-5.9 * *rate);
        self.swing+=DT * *rate;
        self.surge=(-*rate/3.1).clamp(0.,1.);
        if stall==0. && self.depth()<0.0001 && self.swing.abs()+rate.abs()<0.0001 {
            *self=Self::default();
            *rate=0.;
        }
    }
}

#[derive(Clone,Copy,Default)]
pub(super) struct Sail {
    pub luff:Luff,
    pub pull:f64,
    swing_rate:f64,
    airborne:u32,
    pub shape:[f64;5],
    pub load:[f64;2],
    flex_rate:[f64;2],
    velocity:[f64;2],
    last_bank:f64,
}

impl Sail {
    // A pulled tip briefly unloads before filling back out. The same
    // spring drives the rendered cloth and the stereo flutter sound.
    pub fn brush(&mut self,side:f64,force:f64) {
        for (i,rate) in self.flex_rate.iter_mut().enumerate() {
            let near=if i==0 {-side}else{side};
            *rate-=force*2.9*(0.5+0.5*near);
        }
    }

    pub fn flutter(&self)->[f64;2] {
        let soft=(-self.shape[2]).max(0.);
        std::array::from_fn(|i|{
            (0.54*soft+0.28*self.shape[4]+3.6*(-self.load[i]).max(0.)
                +0.34*self.flex_rate[i].abs()+0.71*self.luff.fold[i]+0.24*self.luff.surge).min(1.)
        })
    }

    pub fn advance(&mut self,r:&Rider,section:Section,pull:f64) {
        if r.wing<0.02 {*self=Self{last_bank:r.edge,..Default::default()};return}
        let [x,y,z]=section.mean;
        // A lightly damped fabric response. A soft tip takes longer to
        // refill than to lose tension. Advance once per simulation tick.
        self.pull=pull;
        for (i,target) in section.load(r).into_iter().enumerate() {
            let omega=if target<self.load[i] {21.}else{13.};
            self.flex_rate[i]+=DT*omega*(omega*(target-self.load[i])-1.48*self.flex_rate[i]);
            self.load[i]+=DT*self.flex_rate[i];
        }
        self.airborne=if r.grounded || r.fallen || !r.canopy_requested() {0}else{self.airborne.saturating_add(1)};
        self.luff.advance(&mut self.swing_rate,r,self.load,self.airborne);
        let air=v3(r.vx-x,r.vy-y,r.vz-z);
        let cross=V3::UP.cross(V3::from_heading(r.yaw,0.)).dot(air);
        let rate=((r.edge-self.last_bank)/DT).clamp(-4.,4.);
        self.last_bank=r.edge;
        // Damped motion about the carabiners. The canopy initially lags a
        // bank, surges after brake release and settles under line tension.
        let target=[(0.16*r.edge-0.047*rate-0.018*cross).clamp(-0.22,0.22),
            (0.19*pull+0.022*(air.y+2.6)).clamp(-0.23,0.23)];
        for (i,value) in target.into_iter().enumerate() {
            self.velocity[i]+=DT*(21.*(value-self.shape[i])-6.6*self.velocity[i]);
            self.shape[i]+=DT*self.velocity[i];
        }
        let pressure=((air.length_sq()-155.)/630.).clamp(-0.36,0.14)-0.20*(1.-r.wing);
        let flex=(-0.032*cross-0.03*rate+0.08*(self.load[0]-self.load[1])).clamp(-0.16,0.16);
        let turbulence=(0.28*y.abs()+0.12*rate.abs()+0.08*cross.abs()).min(1.);
        for (v,target) in self.shape[2..].iter_mut().zip([pressure,flex,turbulence]) {
            *v+=(target-*v)*0.055;
        }
    }
}

#[test]
fn weather_loads_a_moving_wing_across_the_span_and_decays_after_release() {
    let mut r=Rider::new(Sport::Wing,-205.,0.,120.);
    r.grounded=false;
    r.vz=11.;
    r.vy= -2.;
    let air=Air{ticks:810,storm:true,skyline:true};
    assert_eq!(air.section(&r,&Sail::default()).mean,air.at(r.x,r.y,r.z));
    r.wing=1.;
    let mut sail=Sail::default();
    let mut high=0_f64;
    let mut low=0_f64;
    for tick in 0..3600 {
        r.z+=r.vz*DT;
        r.y=height(r.x,r.z)+14.;
        let at=air.later(tick);
        let section=at.section(&r,&Sail::default());
        assert_eq!(section.mean,at.rider(&r));
        assert_ne!(section.mean,at.at(r.x,r.y,r.z));
        sail.advance(&r,section,0.);
        let diff=sail.load[0]-sail.load[1];
        high=high.max(diff);
        low=low.min(diff);
        assert!(sail.load.iter().all(|x|x.is_finite() && x.abs()<0.44));
    }
    println!("spanwise load {low:.4} to {high:.4}");
    assert!(low< -0.01 && high>0.01);
    let split=Section{mean:[0.;3],tips:[[0.,-1.,0.],[0.,1.,0.]]};
    for _ in 0..90 {sail.advance(&r,split,0.);}
    assert!(sail.load[0]< -0.3 && sail.load[1]>0.24);
    for _ in 0..150 {sail.advance(&r,Section::default(),0.);}
    assert!(sail.load.iter().all(|v|v.abs()<0.001));
    r.wing=0.;
    sail.advance(&r,split,0.);
    assert_eq!(sail.load,[0.;2]);
}

#[test]
fn low_speed_launch_and_asymmetric_refill() {
    let mut r=Rider::new(Sport::Wing,0.,1000.,0.);
    r.grounded=false;
    r.wing=1.;
    r.vz=5.;
    let mut sail=Sail::default();
    for _ in 0..12 {
        r.step(Input::default(),|_,_|Surface::default());
        sail.advance(&r,Section::default(),0.);
    }
    assert!(r.wing_stall>0.5 && sail.luff.depth()<0.08);

    // Keep the mean wind fixed while one tip meets the downdraft first.
    r.vz=12.;
    r.vy= -2.;
    let shear=Section{mean:[0.;3],tips:[[0.,-1.,0.],[0.,1.,0.]]};
    for _ in 0..180 {
        r.step(Input{lean:-1.,..Default::default()},|_,_|Surface::default());
        sail.advance(&r,shear,1.);
    }
    let [left,right]=sail.luff.fold;
    assert!(left>right+0.1 && right>0.6);
    for _ in 0..24 {
        r.step(Input::default(),|_,_|Surface::default());
        sail.advance(&r,shear,0.);
    }
    assert!(sail.luff.fold[0]>sail.luff.fold[1]+0.16);
    assert!(sail.flutter()[0]>sail.flutter()[1]);
    r.wing=0.;
    sail.advance(&r,shear,0.);
    assert_eq!(sail.luff,Luff::default());
    assert_eq!(sail.flutter(),[0.;2]);
}
