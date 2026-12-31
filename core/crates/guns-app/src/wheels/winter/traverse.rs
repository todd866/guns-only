//! Low-speed locomotion and turn reading. The player supplies all steering.
use super::*;
use guns_core::math::{atan2,cos,sin,smoothstep,wrap_pi,PI};

#[derive(Default)]
pub(super) struct Stroke {
    tick:u32,
    pub gate:Option<(u32,bool)>,
    pub press:f64,
    pub skate:Option<Skate>,
    pub plant:Option<Plant>,
    edge:i8,
    pub tuck:f64,
}

// A push uses both points. On a change of edge only the downhill
// wrist swings forward. Compute the point once for both cameras.
#[derive(Clone,Copy)]
pub(super) enum Plant {
    Push([V3;2],f64),
    Touch {hand:usize,point:V3,weight:f64,age:u8},
}
impl Plant {
    pub fn at(self,index:usize)->Option<(V3,f64)> {
        match self {
            Self::Push(points,w)=>Some((points[index],w)),
            Self::Touch{hand,point,weight,..}=>(index==hand).then_some((point,weight)),
        }
    }
}

// Stance belongs to the view, so remember both possible toe-side
// contacts. Neither camera advances the stroke or resamples the hill.
#[derive(Clone,Copy)]
pub(super) struct Skate {
    pub feet:[(V3,V3);2],
    pub yaw:f64,
    pub weight:f64,
}

impl Skate {
    fn start(r:&Rider,snow:impl Fn(f64,f64)->Surface)->Self {
        let (x,z)=(sin(r.yaw),cos(r.yaw));
        let feet=[0.35,-0.35].map(|side|{
            let a=r.x+side*z+0.04*x;
            let b=r.z-side*x+0.04*z;
            let s=snow(a,b);
            (v3(a,s.height,b),v3(-s.dx,1.,-s.dz))
        });
        Self{feet,yaw:r.yaw,weight:0.}
    }
}

impl Stroke {
    // Offer a new touch only after loading a real edge. The swing lasts
    // about as long as it takes to roll from the old edge onto flat skis.
    fn touch(&mut self,r:&Rider,input:Input,snow:impl Fn(f64,f64)->Surface)->Option<Plant> {
        if !r.grounded || r.fallen || input.jump || r.sport!=Sport::Ski || r.speed()<5. || input.lean< -0.4
            || self.tuck>0.65 || r.support_delta< -0.45 {
            self.edge=0;
            return None
        }
        let (x,z)=(sin(r.yaw),cos(r.yaw));
        let (hand,age)=if let Some(Plant::Touch{hand,point,weight,age})=self.plant {
            let side=if hand==0 {-1.}else{1.};
            // A short S can load the new edge while the previous pole
            // still trails. Keep that edge for the next swing.
            if r.edge*side>0.4 {self.edge=if hand==0 {-1}else{1};}
            let reversing=input.turn*side< -0.3;
            if age>=12 {
                let travel=0.36+(r.x-point.x)*x+(r.z-point.z)*z;
                // Hold until the boots pass, then trail again before
                // the elbow would have to straighten.
                let release=if reversing {weight-0.18}else{weight};
                let weight=release.min(1.-smoothstep(travel,0.32,1.10));
                return (weight>0. && age<42).then_some(Plant::Touch{hand,point,weight,age:age+1})
            }
            // A short correction can start the swing without rolling
            // onto the other edge. Bring the basket back up in that case.
            if reversing || (r.edge*side< -0.08 && input.turn*side<0.1) {
                (hand,age.checked_sub(1)?)
            }else if age>=8 && r.edge*side< -0.08 {
                (hand,age)
            }else{
                (hand,age+1)
            }
        }else{
            if r.edge.abs()>0.4 {self.edge=if r.edge<0. {-1}else{1};}
            if r.edge.abs()<0.015 && input.turn.abs()<0.1 {self.edge=0;}
            if input.turn*f64::from(self.edge)>= -0.3 {return None}
            let hand=usize::from(self.edge<0);
            self.edge=0;
            (hand,0)
        };
        let side=if hand==0 {-1.}else{1.};
        let a=r.x+z*side*0.61+x*0.36;
        let b=r.z-x*side*0.61+z*0.36;
        let point=v3(a,snow(a,b).height,b);
        Some(Plant::Touch{hand,point,weight:smoothstep(f64::from(age),0.,12.),age})
    }

    pub fn step(&mut self,r:&mut Rider,input:Input,snow:impl Fn(f64,f64)->Surface) {
        let speed=r.speed();
        let drive=input.lean.max(0.);
        let target=if r.grounded {drive*smoothstep(speed,3.,7.)}else{0.};
        self.tuck+=(target-self.tuck)*0.056;
        let board=r.sport==Sport::Board;
        let cycle=if board {92}else{108};
        if self.tick==0 && drive>0.1 && speed<4. && r.grounded && !input.jump {
            self.tick=cycle;
        }
        // Step out only during the approach. A late tap cannot teleport
        // a boot to a new contact in the middle of the power stroke.
        if board {
            let t=1.-self.tick as f64/cycle as f64;
            let active=drive>0.1 && r.grounded && !input.jump && speed<5.;
            let mut weight=self.skate.map_or(0.,|s|s.weight);
            if active && t<0.18 {self.skate=Some(Skate::start(r,&snow));}
            let target=if active {
                smoothstep(t,0.,0.20)*(1.-smoothstep(t,0.60,0.94))
            }else{0.};
            weight+=(target-weight).clamp(-0.065,0.09);
            if let Some(step)=&mut self.skate {step.weight=weight;}
            if weight<=0. {self.skate=None;}
        }
        self.press=0.;
        // Ease out even when the push is interrupted by coasting or a jump.
        let previous=if let Some(Plant::Push(tips,w))=self.plant {
            self.plant=(w>0.06).then_some(Plant::Push(tips,w-0.06));
            Some((tips,w))
        }else{
            self.plant=self.touch(r,input,&snow);
            None
        };
        if self.tick==0 {return}
        let t=1.-self.tick as f64/cycle as f64;
        self.tick-=1;
        if !r.grounded || input.jump || drive==0. || speed>=5. {return}
        // A compression and recovery cycle. Repeated taps cannot restart
        // the power phase. Both the force and the pose fade into gliding.
        let effort=drive*(1.-smoothstep(speed,2.8,5.));
        self.press=effort*guns_core::math::sq(sin(PI*t));
        if !board && t<0.73 && (t<0.18 || previous.is_some()) {
            // Carry the baskets forward during recovery, then leave both
            // points fixed on the mountain for the loaded part of the stroke.
            let tips=if let Some((tips,_))=previous.filter(|_|t>=0.18) {tips}else{
                let (x,z)=(sin(r.yaw),cos(r.yaw));
                [-0.46,0.46].map(|side|{
                    let a=r.x+z*side+x*0.12;
                    let b=r.z-x*side+z*0.12;
                    v3(a,snow(a,b).height,b)
                })
            };
            let weight=smoothstep(t,0.,0.18)*(1.-smoothstep(t,0.53,0.73));
            self.plant=Some(Plant::Push(tips,weight.min(previous.map_or(0.,|(_,w)|w)+0.09)));
        }
        let power=sin(PI*((t-0.18)/0.55).clamp(0.,1.));
        if power<=0. {return}
        let ground=snow(r.x,r.z);
        let (x,z)=(sin(r.yaw),cos(r.yaw));
        let grade=x*ground.dx+z*ground.dz;
        let force=if board {5.2}else{6.1};
        let dv=effort*power*force*(1.-0.35*ground.powder)*DT/(1.+grade*grade).sqrt();
        r.vx+=x*dv;
        r.vy+=grade*dv;
        r.vz+=z*dv;
    }
}

// Interpolate the alternating gate offsets along the bend. Carry the
// line through each opening so crossing the plane never snaps the cue.
// A short lookahead at walking pace avoids cutting across a switchback.
impl Seat {
    pub fn bearing(&self)->f64 {
        self.gate_bearing(30.)
    }
    fn gate_bearing(&self,limit:f64)->f64 {
        let r=&self.rider;
        let look=(r.speed()*1.6).clamp(12.,limit);
        let z=r.z+look;
        let first=RUNS[self.run].2+45.;
        let weave=3.6*cos(PI*(z-first)/72.)*smoothstep(z,first-42.,first-12.)
            *(1.-smoothstep(z,ENDS[self.run]-18.,ENDS[self.run]+12.));
        let yaw=atan2(line(self.run,z)+weave-r.x,look);
        // A loaded edge continues to turn after the stick returns to centre.
        let gate_angle=wrap_pi(yaw-r.yaw-r.edge*0.13);
        // Banjo doubles back across the fall line. Follow its contour
        // first, with a smaller lateral correction for the gate.
        if self.run==4 {
            let centre=wrap_pi(atan2(line(self.run,z)-r.x,look)-r.yaw);
            wrap_pi(centre+0.4*wrap_pi(gate_angle-centre))
        }else{gate_angle}
    }
}

// Steer to the same gate cue that is shown to the player. Ease off for a
// loaded turn and use a push on the flatter traverses.
impl Seat {
    pub(super) fn race_input(&mut self,local:usize) {
        // A long sight line on Banjo points across the inside of its hairpins.
        let angle=self.gate_bearing(if self.run==4 {17.}else{30.});
        let r=&self.rider;
        let pace=if self.run==4 {[0.,9.,12.,15.]}else{[0.,9.,13.,17.]}[local];
        let speed=pace-(angle.abs()*5.).min(4.);
        self.input=Input {
            turn:if r.grounded {(angle*2.4).clamp(-1.,1.)}else{0.},
            lean:((speed-r.speed())*0.38).clamp(-0.95,1.),
            jump:false,
        };
    }
}

pub(super) const MISS_SECONDS:u32=2;
impl Seat {
    pub(super) fn penalty(&self)->u32 {
        if self.gear==2 {return 0}
        (self.next as u32).saturating_sub(self.gates)*MISS_SECONDS
    }
    pub(super) fn race_time(&self)->u32 {
        self.ticks+120*self.penalty()
    }
    pub(super) fn split(&self,peer:&Seat)->Option<(usize,i64)> {
        let common=self.job.splits.len().min(peer.job.splits.len());
        let i=common.checked_sub(1)?;
        Some((common,i64::from(self.job.splits[i])-i64::from(peer.job.splits[i])))
    }
}
