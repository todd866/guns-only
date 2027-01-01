//! A single release shared by both panes. The crown crosses the contour
//! above the last flag. The runout bends south into the gully.
use super::*;
use guns_core::math::sin;

const CROWN:f64=-10250.;
const END:u16=1260;
const SIT:u16=96;

#[derive(Default)]
pub(super) struct Slab {
    age:u16,
    ridge:f64,
    rest:[u16;2],
}

impl Slab {
    fn front(&self)->f64 {
        let t=self.age.saturating_sub(60) as f64/120.;
        CROWN+27.*t*t/(t+0.38)
    }

    fn middle(&self,x:f64)->f64 { self.ridge-(x-CROWN)*0.22 }

    pub(super) fn step(&mut self,seat:usize,car:&mut Car,rides:bool) {
        if !rides {self.rest[seat]=0;return}
        let p=car.pos;
        if self.age==0 && (p.x+10220.).abs()<9. && (p.z-51860.).abs()<44.
            && car.vel.z.abs()>4. && car.vel.z.abs()>car.vel.x.abs() {
            self.age=1;
            self.ridge=p.z+6.;
        }
        let left=&mut self.rest[seat];
        *left=left.saturating_sub(1);
        let x=self.front();
        if self.age>60 && self.age<END && self.rest[seat]==0 && (p.x-x).abs()<2.
            && (p.z-self.middle(x)).abs()<44. {
            self.rest[seat]=240+SIT;
        }
        if self.rest[seat]>0 {
            car.vel.x*=0.75;
            car.vel.z*=0.75;
        }
    }

    pub(super) fn tick(&mut self,near:bool) {
        if !near {*self=Self::default();}
        else if self.age>0 && self.age<END {self.age+=1;}
    }

    pub(super) fn draw(&self,eye:V3,land:&dyn Land,out:&mut Vec<Body>) {
        if self.age==0 {return}
        let point=|x,z|v3(x,land.height(x,z),z);
        if distance(eye,[CROWN,self.ridge])<sq(170.) {
            let path=|i:f64|point(CROWN+0.65*sin(i*1.6)+0.4*sin(i*4.3),self.ridge+i*2.);
            let extent=(self.age.min(60) as i32*24/60).max(1);
            for i in -extent..extent {
                let (a,b)=(path(i as f64),path(i as f64+1.));
                out.push(Body{shape:Shape::Skid,at:(a+b)*0.5+V3::UP*0.04,turn:Quat::look((b-a).unit(),V3::UP),
                    scale:1.,pose:[0.17,(b-a).length() as f32*0.55,0.71,0.],tint:[0.;3],vel:V3::ZERO});
            }
        }
        if self.age<=60 {return}
        for i in 0..270 {
            let n=i as f64;
            let x=CROWN+n;
            if x>self.front() {break}
            let z=self.middle(x)+41.*sin(n*3.86)*sin(n*0.51);
            if distance(eye,[x,z])>sq(165.) {continue}
            out.push(Body{shape:Shape::Stone,at:point(x,z),turn:Quat::from_axis_angle(V3::UP,n),
                scale:(0.69+0.44*sin(n*5.)) as f32,pose:[0.;4],tint:[0.74,0.83,0.94],vel:V3::ZERO});
        }
    }
}

impl Wheels {
    /// Centre of the moving front for the offscreen camera.
    pub fn slab_front(&self,land:&dyn Land)->Option<V3> {
        let s=&self.world.as_ref()?.bowl.slab;
        let x=s.front();
        let z=s.middle(x);
        (s.age>0).then(||v3(x,land.height(x,z),z))
    }

    fn slab_rest(&self,seat:usize)->u16 {self.world.as_ref().map_or(0,|w|w.bowl.slab.rest[seat])}

    pub(in crate::wheels) fn seated(&self,seat:usize)->bool {(1..=SIT).contains(&self.slab_rest(seat))}
    pub(crate) fn whiteout(&self,seat:usize)->bool { self.slab_rest(seat)>SIT }

    pub(crate) fn slab_sound(&self)->[f32;2] {
        let Some(w)=&self.world else{return [0.;2]};
        let s=&w.bowl.slab;
        if s.age==0 || s.age==END {return [0.;2]}
        let x=s.front();
        let mut mix=[0f32;2];
        for (seat,c) in [Some(&self.car),self.companion().map(|c|&c.car)].into_iter().enumerate() {
            let Some(car)=c else {continue};
            if self.whiteout(seat) {continue}
            let d=v3(x-car.pos.x,0.,s.middle(x)-car.pos.z);
            let pan=d.dot(car.att.right())/(1.+d.length());
            let hit=(1.-s.age as f64/14.).max(0.);
            let roll=(s.age.saturating_sub(60) as f64/360.).min(1.)*((END-s.age) as f64/90.).min(1.);
            let gain=(hit+roll)*55./(55.+d.length());
            for (v,k) in mix.iter_mut().zip([1.-pan,1.+pan]) {*v=v.max((gain*k*0.65) as f32);}
        }
        mix
    }

    pub(in crate::wheels) fn front_cloud(&self,eye:V3,land:&dyn Land,out:&mut Vec<Puff>) {
        let Some(w)=&self.world else{return};
        let s=&w.bowl.slab;
        if s.age<=60 || s.age==END {return}
        let lead=s.front();
        if distance(eye,[lead,s.middle(lead)])>sq(440.) {return}
        let t=(s.age-60) as f64/120.;
        let fade=(t*2.).min(1.)*(10.-t).min(1.);
        for i in 0..132 {
            let n=i as f64;
            let phase=(n*0.37+t*0.82).fract();
            let across=(i%44) as f64*2.-43.;
            let nose=3.5*sin(across*0.41+t)+1.4*sin(across*1.14)-0.007*sq(across);
            let x=lead-14.*phase+nose+1.6*sin(n*2.);
            let z=s.middle(x)+across+sin(n*5.+t);
            let swell=0.85+0.29*sin(across*0.3-t)+0.13*sin(3.*n);
            let above=0.45+phase*6.*swell;
            out.push(Puff{at:v3(x,land.height(x,z)+above,z),radius:((3.7+phase*3.+sin(n))*swell) as f32,
                thick:(fade*(1.-phase)*0.94) as f32,color:[0.78,0.86,0.96],above:above as f32,
                seed:(n*0.726).fract() as f32,age:phase as f32,lies:0.});
        }
        trail::Trail::sort(out,eye);
    }
}

#[test]
fn transverse_release_escape_recovery_and_next_visit() {
    let mut slab=Slab::default();
    let mut car=Car::new(Which::Snowmobile.make(),[-10220.,51860.],0.,0.);
    car.vel=V3::RIGHT*9.;
    slab.step(0,&mut car,true);
    assert_eq!(slab.age,0);
    car.vel=V3::FORWARD*8.;
    slab.step(0,&mut car,false);
    assert_eq!(slab.age,0);
    slab.step(0,&mut car,true);
    assert_eq!(slab.age,1);
    let mut quick=car.clone();
    let mut white=0;
    let mut sat=0;
    for _ in 1..END {
        slab.tick(true);
        if slab.age<=60 {assert_eq!(slab.front(),CROWN);}
        quick.pos.x+=31./120.;
        quick.pos.z-=6./120.;
        car.pos.x+=12./120.;
        car.pos.z-=2./120.;
        slab.step(0,&mut car,true);
        slab.step(1,&mut quick,true);
        assert_eq!(slab.rest[1],0);
        if slab.rest[0]>SIT {white+=1;}else if slab.rest[0]>0 {sat+=1;}
    }
    assert_eq!((white,sat),(240,SIT));
    assert_eq!(slab.age,END);
    slab.tick(false);
    assert_eq!(slab.age,0);
}
