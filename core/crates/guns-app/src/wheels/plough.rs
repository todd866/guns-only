//! A ribbon follows the actual road survey. Each row has 64 lateral samples, from left to right.
//! Equal rows share one draw instance. Tyres and the steel edge read the same samples.
use super::{Land,Which,Solid,car_solid};
use guns_core::DT;
use guns_render::guns_life::Puff;
use guns_core::{Quat,V3,v3,math::sq};
use guns_flight::car::{Car,Footing};
use guns_render::guns_life::{Body,Shape};

const ROWS: usize = 16;
use guns_render::guns_world::roads::PLOUGH_WAYS as WAYS;
const DEPTH:f64 = 0.21;

// Find the same boundary in the next scan line. A new island or a junction
// stays put. Each pair of rows meets halfway between their two samples.
fn join(bits:u64,edge:u32,left:bool) -> f64 {
    let ends=if left { bits & !(bits<<1) } else { bits & !(bits>>1) };
    let mut best=edge;
    let mut distance=9;
    let mut rest=ends;
    while rest!=0 {
        let x=rest.trailing_zeros()+u32::from(!left);
        if x.abs_diff(edge)<distance { best=x; distance=x.abs_diff(edge); }
        rest&=rest-1;
    }
    f64::from(best+edge)*0.5
}

#[derive(Clone)]
struct Section {
    at: V3,
    turn: Quat,
    length: f64,
    width: f64,
    white: [u64;ROWS],
    ridge: [u64;ROWS],
}

#[derive(Clone,Default)]
pub(super) struct Snow {
    road: Vec<Section>,
    cleared: usize,
    pub star: bool,
    cones:super::yard::Cones,
    spray: [f64;2],
    posts: Vec<Body>,
    queue: Queue,
    down: [f64;2],
}

// A short convoy keeps to the first driver's swept line. Store one point per
// metre, dropping points as the last car passes. Neither view advances it.
#[derive(Clone,Default)]
struct Queue {
    line: std::collections::VecDeque<(V3,f64)>,
    seat: usize,
    distance: f64,
    speed: f64,
    shift: [V3;3],
    retreat: [f64;3],
    held: [u32;2],
    returning: bool,
    entering: bool,
    horn_until: f64,
}

impl Queue {
    fn follow(&mut self,seat:usize,car:&Car,cut:bool) {
        if self.line.is_empty() {
            if !cut || car.vel.dot(car.att.forward())<1. { return }
            self.seat=seat;
            self.entering=true;
            // Keep to the right of the swept strip. The car is 1.85 m
            // wide and the blade cuts 3.30 m, leaving the other lane open.
            self.line.push_back((car.place(0.65,0.,-33.),-33.));
            self.line.push_back((car.place(0.65,0.,0.),0.));
        }
        if seat!=self.seat { return }
        let &(last,mut end)=self.line.back().unwrap();
        let heading=last-self.line[self.line.len()-2].0;
        self.returning=heading.dot(car.att.forward())<=0. || car.speed() < -0.1;
        if self.returning { return }
        let next=car.place(0.65,0.,0.);
        let step=next-last;
        if cut && (1. ..5.).contains(&step.length()) && step.dot(car.att.forward())>0. {
            end+=step.length();
            self.line.push_back((next,end));
        }
    }

    fn location(&self,i:usize) -> (V3,Quat,f64) {
        let at=self.distance-12.-9.*i as f64;
        let k=self.line.partition_point(|p| p.1<at).clamp(1,self.line.len()-1);
        let ((a,start),(b,end))=(self.line[k-1],self.line[k]);
        (a+(b-a)*((at-start)/(end-start))+self.shift[i],Quat::look(b-a,V3::UP),at)
    }

    fn solid(&self,i:usize) -> Solid {
        let (p,turn,_)=self.location(i);
        Solid::parked([p.x,p.z],turn.forward().heading(),p.y)
    }

    // A second driver can already be following the plough when the
    // first snow moves. Join behind them, clear of the whole queue.
    fn enter(&mut self,obstacles:&[Solid]) {
        if !self.entering { return }
        self.entering=false;
        for &s in obstacles {
            let at=self.line.back().unwrap().0;
            let f=(at-self.line.front().unwrap().0).flat().unit_or(V3::FORWARD);
            let d=v3(s.at[0]-at.x,0.,s.at[1]-at.z);
            let along=d.dot(f);
            if along>=self.distance-42. && along< -1. && d.cross(f).y.abs()<1.+s.half[0]+s.half[1] {
                self.distance=self.distance.min(along);
            }
        }
    }

    fn contact(&mut self,seat:usize,car:&mut Car) {
        let mut blocked=false;
        for i in 0..3 {
            let solid=self.solid(i);
            let before=car.pos;
            super::run_into(car,&solid);
            // Give under a shove, leaving the same collision response as a town car.
            self.shift[i]+=(before-car.pos)*0.45;
            let mut margin=solid;
            margin.half=margin.half.map(|x|x+0.25);
            let mut mine=car_solid(car);
            mine.half=mine.half.map(|x|x+0.25);
            blocked|=car.corners().iter().any(|&p|margin.holds(p).is_some())
                || solid.corners().iter().any(|&p|mine.holds(p).is_some());
        }
        let held=&mut self.held[seat];
        *held=if blocked && car.vel.length()<0.45 { *held+1 } else {0};
        if *held==2400 {
            *held=0;
            for i in 0..3 {
                let (p,turn,_)=self.location(i);
                self.retreat[i]=10.*(p-car.pos).dot(turn.forward()).signum();
            }
        }
    }

    // Project the obstacle onto the lane and measure bumper clearance.
    fn room(&self,i:usize,sign:f64,obstacle:Solid) -> f64 {
        let (p,turn,_)=self.location(i);
        let f=turn.forward().flat().unit_or(V3::FORWARD);
        let d=v3(obstacle.at[0]-p.x,0.,obstacle.at[1]-p.z);
        let along=d.dot(f)*sign;
        let axis=V3::from_heading(obstacle.heading,0.);
        let c=f.dot(axis).abs();
        let s=f.cross(axis).y.abs();
        let [w,l]=obstacle.half;
        let [width,length]=self.solid(i).half;
        if along<0. || d.cross(f).y.abs()>width+w*c+l*s { return f64::INFINITY }
        along-length-l*c-w*s-4.
    }

    fn advance(&mut self,obstacles:&[Solid],time:f64) {
        if self.retreat.iter().any(|d| d.abs()>0.001) {
            self.speed=0.;
            for i in 0..3 {
                let sign=self.retreat[i].signum();
                let mut step=self.retreat[i].abs().min(2.*DT);
                for &s in obstacles { step=step.min(self.room(i,sign,s).max(0.)); }
                let delta=self.location(i).1.forward()*(sign*step);
                self.shift[i]+=delta;
                self.retreat[i]-=sign*step;
            }
            return
        }
        let end=self.line.back().unwrap().1;
        let mut room=if self.returning {0.} else {(end-self.distance).max(0.)};
        for i in 0..3 {
            for &s in obstacles { room=room.min(self.room(i,1.,s).max(0.)); }
        }
        let wanted=if end<12. {0.} else { (room*0.68).min(12.) };
        self.speed+= (wanted-self.speed).clamp(-5.*DT,2.4*DT);
        let before=self.distance;
        self.speed=self.speed.min(room/DT);
        self.distance+=self.speed*DT;
        if before<3. && self.distance>=3. { self.horn_until=time+0.28; }
        while self.line.len()>2 && self.line[1].1<self.distance-30. { self.line.pop_front(); }
    }

    fn draw(&self,eye:V3,drivers:&[V3],out:&mut Vec<Body>) {
        if self.line.is_empty() { return }
        for (i,tint) in [[0.56,0.07,0.02],[0.064,0.17,0.33],[0.43,0.48,0.41]].into_iter().enumerate() {
            let (p,turn,at)=self.location(i);
            // Keep the chase boom clear, but show an obstacle ahead even at contact.
            let ahead=drivers.iter().any(|d| (*d-eye).dot(p-*d)>0. && (*d-eye).length_sq()<sq(11.));
            let near=if ahead {2.6} else {11.};
            if !(sq(near)..sq(150.)).contains(&(eye-p).length_sq()) { continue }
            out.push(Body {shape:Shape::Car,at:p,turn,scale:1.,tint,
                pose:[(at/0.33) as f32,1.,if self.speed<0.2 {-1.} else {0.},0.08],vel:turn.forward()*self.speed});
        }
    }
}

impl super::Wheels {
    pub(super) fn convoy(&mut self) {
        if self.snow_job.queue.line.is_empty() { return }
        let mut obstacles=vec![car_solid(&self.car)];
        if let Some(p)=self.person() { obstacles.push(Solid::post([p.pos.x,p.pos.z],0.4)); }
        if let Some(c)=self.companion() {
            obstacles.push(car_solid(&c.car));
            if let Some(p)=c.person() { obstacles.push(Solid::post([p.pos.x,p.pos.z],0.4)); }
        }
        self.snow_job.queue.enter(&obstacles);
        if self.person().is_none() { self.snow_job.queue.contact(0,&mut self.car); }
        if let Some(c)=self.world.as_mut().and_then(|w| w.companion.as_mut()) && c.person().is_none() {
            self.snow_job.queue.contact(1,&mut c.car);
        }
        self.snow_job.queue.advance(&obstacles,self.time);
    }
}

fn local(x:f64,z:f64) -> bool { (x+36500.).abs()<400. && (z+24750.).abs()<340. }

impl Snow {
    pub fn lay(land:&dyn Land) -> Self {
        let mut out=Self::default();
        let Some(built)=land.built() else { return out };
        out.cones=super::yard::Cones::lay(land);
        let roads=&built.roads;
        let mut near=super::Near::default();
        let mut next=25.;
        for &id in WAYS {
            let Some(way)=roads.ways.get(id) else { continue };
            let n=(way.length/5.).ceil() as usize;
            let mut last=None;
            for k in 0..=n {
                let ([x,z],_)=roads.along(id,way.length*k as f64/n as f64);
                if !local(x,z) { break }
                let y=land.height(x,z);
                near.look(v3(x,y,z),land);
                let b=v3(x,near.footing([x,z],y,land,None).height,z);
                if let Some(a)=last {
                    let delta:V3=b-a;
                    if next<=delta.length() {
                        let turn=Quat::look(delta,V3::UP);
                        for side in [-1.,1.] {
                            let at=a+delta*(next/delta.length())+turn.right()*(side*(way.width*0.5+0.65));
                            out.posts.push(Body {at,turn,shape:Shape::SnowPost,scale:1.,pose:[0.;4],tint:[1.;3],vel:V3::ZERO});
                        }
                        next+=50.;
                    }
                    next-=delta.length();
                    out.road.push(Section { at:(a+b)*0.5,turn:Quat::look(delta,near.footing([x,z],y,land,None).normal),length:delta.length(),
                        width:way.width-0.4,white:[u64::MAX;ROWS],ridge:[0;ROWS] });
                }
                last=Some(b);
            }
        }
        out
    }

    pub fn patch(&self,x:f64,z:f64,mut patch:(Footing,f64)) -> (Footing,f64) {
        if !local(x,z) { return patch }
        for r in &self.road {
            if (r.at.x-x).abs()>7. || (r.at.z-z).abs()>7. { continue }
            let p=r.turn.unrotate(v3(x,patch.0.height,z)-r.at);
            let u=p.x/r.width+0.5;
            let v=p.z/r.length+0.5;
            if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) || p.y.abs()>0.6 { continue }
            let mask=1u64<<((u*64.) as usize);
            let row=(v*ROWS as f64) as usize;
            let bank=r.ridge[row]&mask!=0;
            if bank || r.white[row]&mask!=0 {
                patch.0.height+=if bank {0.17} else {0.065};
                patch.0.soft+=0.069;
                patch.0.grip*=0.76;
                patch.1=1.;
                break
            }
        }
        patch
    }

    pub fn sweep(&mut self,which:Which,car:&Car) {
        if which!=Which::Plough || !local(car.pos.x,car.pos.z) || car.speed()<0.1 { return }
        let blade=car.floor()+car.att.forward()*3.84;
        for r in &mut self.road {
            if (blade.x-r.at.x).abs()>8. || (blade.z-r.at.z).abs()>8. { continue }
            let across=car.att.unrotate(r.turn.right())*(r.width/64.);
            let step=car.att.unrotate(r.turn.forward())*(r.length/ROWS as f64);
            let origin=car.att.unrotate(r.at-blade)-across*31.5-step*7.5;
            for j in 0..ROWS {
                let mut p=origin+step*j as f64;
                let mut cut=0;
                let mut bank=0;
                for i in 0..64 {
                    if (p.z+0.279*p.x).abs()<0.16 && p.y.abs()<0.32 {
                        if p.x.abs()<1.65 { cut|=1u64<<i; }
                        else if (1.65..2.02).contains(&p.x) { bank|=1u64<<i; }
                    }
                    p+=across;
                }
                self.cleared+=(r.white[j]&cut).count_ones() as usize;
                r.white[j]&=!cut;
                r.ridge[j]=(r.ridge[j]&!cut)|bank;
            }
        }
    }

    pub fn pass(&mut self,seat:usize,which:Which,car:&Car,time:f64) {
        if which==Which::Plough { self.cones.push(car); }
        let before=self.cleared;
        self.sweep(which,car);
        if self.cleared!=before { self.spray[seat]=time+0.12; }
        if which==Which::Plough {
            if car.speed()<0.1 { self.down[seat]=time; }
            if local(car.pos.x,car.pos.z) {
                self.queue.follow(seat,car,self.spray[seat]>time);
            }
        }
    }

    pub fn traffic(&self) -> impl Iterator<Item=Solid> + '_ {
        (0..if self.queue.line.is_empty() {0} else {3}).map(|i|self.queue.solid(i))
    }

    pub fn horn(&self,time:f64) -> bool { time>=0. && time<self.queue.horn_until }
    pub fn load(&self,seat:usize,time:f64) -> f64 {
        ((self.spray[seat]-time)/0.12).clamp(0.,1.)
    }
    pub fn lowered(&self,seat:usize,time:f64) -> f64 { (time-self.down[seat]).max(0.) }

    // Fine powder blows back over the right lip above the heavy wave.
    pub fn spindrift(&self,seat:usize,car:&Car,time:f64,out:&mut Vec<Puff>) {
        if time>=self.spray[seat] { return }
        let strength=(car.speed()/12.).clamp(0.,1.);
        for i in 0..14 {
            let age=(time*2.9+f64::from(i)/14.).fract();
            let seed=f64::from(i*7%13)/13.;
            let t=age*0.36;
            let y=1.69+(3.8+seed)*strength*t-4.905*t*t;
            let x=0.93+seed*0.68+t*2.3;
            out.push(Puff {at:car.place(x,y,4.07-0.279*x-1.6*t),radius:(0.09+0.2*age) as f32,
                thick:(0.55*(1.-age)*strength) as f32,color:[0.84,0.89,0.96],above:y as f32,
                age:t as f32,seed:seed as f32,lies:car.att.right().heading() as f32});
        }
    }

    pub fn wave(&self,seat:usize,car:&Car,time:f64,out:&mut Vec<Puff>) {
        let speed=car.speed().clamp(0.,20.);
        if time>=self.spray[seat] || speed<0.7 { return }
        let strength=(speed/11.).min(1.3);
        for i in 0..68 {
            let seed=f64::from(i*29%71)/71.;
            let age=(time*2.7+f64::from(i)/68.).fract();
            let lift=(1.1+strength*2.3)*(0.64+0.55*seed);
            let t=age*lift/4.905;
            let x=0.52+seed*1.14+t*(2.5+strength*2.6);
            let y=0.2+t*(lift-4.905*t);
            let z=4.05-0.279*x-speed*t*0.52;
            out.push(Puff {at:car.place(x,y,z),radius:((0.105+0.24*seed+0.16*age)*strength) as f32,
                thick:(0.88*(1.-age*age)) as f32,color:[0.84,0.89,0.96],above:y as f32,
                age:t as f32,seed:seed as f32,lies:car.att.right().heading() as f32});
        }
    }

    pub fn cuts(&self) -> Vec<[[u64;ROWS];2]> {
        if self.cleared==0 { return Vec::new() }
        self.road.iter().map(|r| [r.white,r.ridge]).collect()
    }

    pub fn resume(&mut self,cuts:&[[[u64;ROWS];2]]) {
        if self.road.len()!=cuts.len() { return }
        self.cleared=0;
        for (r,&[white,ridge]) in self.road.iter_mut().zip(cuts) {
            (r.white,r.ridge)=(white,ridge);
            self.cleared+=white.into_iter().map(|m| m.count_zeros() as usize).sum::<usize>();
        }
    }

    pub fn finished(&self) -> bool {
        !self.road.is_empty() && self.cleared*10>=self.road.len()*ROWS*64*9
    }

    pub fn progress(&self,at:[f64;2],mut line:impl FnMut([f64;2],[f64;2],bool)) {
        if (at[0]+36500.).abs()>1200. || (at[1]+24750.).abs()>1200. { return }
        for r in &self.road {
            let done=r.white.iter().map(|m| m.count_ones()).sum::<u32>()<103;
            let d=r.turn.forward()*(r.length*0.5);
            line([r.at.x-d.x,r.at.z-d.z],[r.at.x+d.x,r.at.z+d.z],done);
        }
    }

    pub fn draw(&self,eye:V3,land:&dyn Land,drivers:&[V3],out:&mut Vec<Body>) {
        if (eye.x+36500.).abs()>550. || (eye.z+24750.).abs()>500. { return }
        self.cones.draw(eye,land,out);
        self.queue.draw(eye,drivers,out);
        for x in [-36717.,-36701.] {
            let at=v3(x,land.height(x,-24655.),-24655.);
            if (at-eye).length_sq()<sq(220.) {
                out.push(Body {shape:if self.star {Shape::YardLit} else {Shape::Yard},at,
                    turn:Quat::from_heading_pitch_bank(0.,0.,0.),scale:1.,pose:[0.;4],tint:[1.;3],vel:V3::ZERO});
            }
        }
        out.extend(self.posts.iter().filter(|b| (b.at-eye).length_sq()<sq(150.)).copied());
        // Each open-bottom section costs ten triangles. Spend the extra
        // samples on nearby edges, including the verge seen from the cab.
        let mut extra=200;
        for (index,r) in self.road.iter().enumerate() {
            if (r.at-eye).length_sq()>sq(150.) { continue }
            let mut j=0;
            while j<ROWS {
                let start=j;
                j+=1;
                while j<ROWS && r.white[j]==r.white[start] && r.ridge[j]==r.ridge[start] { j+=1; }
                let dz=r.length/ROWS as f64;
                // When the tip travels outside the sampled carriageway the
                // windrow lies on the verge. Break its crest into short chunks.
                for (bit,hand) in [(1,-1.),(1<<63,1.)] {
                    if r.white[start]&bit!=0 || r.ridge[start]&bit!=0 { continue }
                    let mut row=start;
                    while row<j {
                        let end=(row+3).min(j);
                        let z=((row+end) as f64*0.5-8.)*dz;
                        let at=r.at+r.turn.rotate(v3(hand*(r.width*0.5+0.16),0.,z));
                        out.push(Body {shape:Shape::RoadSnow,at,turn:r.turn,scale:1.,
                            pose:[0.39,0.37,((end-row) as f64*dz+0.09) as f32,0.],
                            tint:[0.39,0.,0.],vel:V3::ZERO});
                        row=end;
                    }
                }
                for (bank,h) in [(false,DEPTH),(true,0.36)] {
                    let bits=|s:&Section,k:usize| if bank { s.ridge[k] } else { s.white[k] & !s.ridge[k] };
                    let mut mask=bits(r,start);
                    if mask==0 { continue }
                    let meets=|s:&&Section| (s.at-r.at).length_sq()<sq(5.1) && s.turn.forward().dot(r.turn.forward())>0.97;
                    let before=if start>0 { bits(r,start-1) } else {
                        self.road.get(index.wrapping_sub(1)).filter(meets).map_or(mask,|s| bits(s,ROWS-1))
                    };
                    let after=if j<ROWS { bits(r,j) } else {
                        self.road.get(index+1).filter(meets).map_or(mask,|s| bits(s,0))
                    };
                    while mask!=0 {
                        let a=mask.trailing_zeros();
                        let b=a+(mask>>a).trailing_ones();
                        mask=if b==64 {0} else {mask & (u64::MAX<<b)};
                        let ends=|row| {
                            let x=|i:f64| (i/64.-0.5)*r.width;
                            let left=x(join(row,a,true));
                            let right=x(join(row,b,false));
                            ((left+right)*0.5,(right-left).max(0.02))
                        };
                        let (x0,w0)=ends(before);
                        let (x1,w1)=ends(after);
                        let length=(j-start) as f64*dz;
                        let n=if (r.at-eye).length_sq()<sq(28.) {
                            ((length/0.55).ceil() as usize).min(extra+1)
                        } else {1};
                        extra-=n-1;
                        let span=length/n as f64;
                        let drift=(x1-x0)/n as f64;
                        let taper=(w1-w0)/n as f64;
                        for k in 0..n {
                            let t=k as f64+0.5;
                            let centre=v3(x0+drift*t,0.,(start as f64-8.)*dz+span*t);
                            let width=w0+taper*k as f64;
                            out.push(Body {shape:Shape::RoadSnow,at:r.at+r.turn.rotate(centre),turn:r.turn,scale:1.,
                                pose:[width as f32,h as f32,(span+0.025) as f32,drift as f32],
                                tint:[(width+taper) as f32,f32::from(a==0),f32::from(b==64)],vel:V3::ZERO});
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_blade_only_removes_snow_it_touches() {
    let at=v3(-36673.,25.,-24664.);
    let mut snow=Snow { road:vec![Section {at,turn:Quat::from_heading_pitch_bank(0.,0.,0.),length:4.,width:8.,
        white:[u64::MAX;ROWS],ridge:[0;ROWS]}],..Default::default() };
    let patch=(Footing::paved(25.,V3::UP),0.);
    let mut car=Car::new(Which::Plough.make(),[at.x,at.z-7.],0.,25.);
    car.vel=V3::FORWARD*8.;
    assert!(snow.patch(at.x,at.z,patch).0.soft>patch.0.soft);
    snow.sweep(Which::Truck,&car);
    assert_eq!(snow.cleared,0);
    for _ in 0..100 {
        car.pos.z+=8.*guns_core::DT;
        snow.sweep(Which::Plough,&car);
    }
    assert_eq!(snow.patch(at.x,at.z,patch),patch);
    assert!(snow.patch(at.x+1.8,at.z,patch).0.height>snow.patch(at.x-1.8,at.z,patch).0.height);
    assert_eq!(snow.cleared,26*ROWS);
    let mut spray=Vec::new();
    snow.wave(0,&car,1.,&mut spray);
    assert!(spray.is_empty());
    snow.spray[0]=1.1;
    snow.wave(0,&car,1.,&mut spray);
    assert_eq!(spray.len(),68);
    assert!(spray.iter().all(|p| (p.at-car.floor()).dot(car.att.right())>0.5));
}

#[test]
fn winter_yard_and_car_strip_survive_a_round_trip() {
    use super::{Wheels,DriveSave,cars::Way};
    use guns_render::guns_world::{Ground,Pack,roads::Roads,towns::Towns};
    use std::sync::Arc;
    let read=|name:&str| std::fs::read(format!("{}/../../assets/world/{name}",env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground=Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns=Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    let land=crate::Terrain::new(ground,Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())));
    let mut w=Wheels::free_drive(&land,None);
    let distance=w.snow_job.road.iter().map(|r| r.length).sum::<f64>();
    assert!((1300. ..1700.).contains(&distance),"{distance}");
    assert_eq!(w.cars.next(Which::Truck,Way::Back),Which::Snowmobile);
    let fleet=&w.world.as_ref().unwrap().fleet;
    assert_eq!(fleet.iter().filter(|p| p.which==Which::Plough).count(),2);
    w.stand([-36712.,-24660.],0.,&land);
    assert!(w.take_plough(0,&land,&Default::default()));
    w.add_second_player(&land);
    let index=w.world.as_ref().unwrap().fleet.iter().position(|p| p.which==Which::Plough).unwrap();
    w.board(1,super::Target::Fleet(index),&land,&Default::default());
    assert_eq!(w.companion().unwrap().which,Which::Plough);
    w.tick(&land,None,&[]);
    w.snow_job.road[0].white[0]=0;
    w.snow_job.cleared=64;
    let trip=w.snapshot();
    assert!(DriveSave::read(trip.write().as_bytes()).snow_cuts.is_empty());
    let returned=Wheels::free_drive(&land,Some(&trip));
    assert_eq!(returned.snow_job.cleared,64);
    assert_eq!(returned.snow_job.road[0].white[0],0);
    assert!(!w.snow_job.finished());
    w.snow_job.cleared=(w.snow_job.road.len()*ROWS*64*9).div_ceil(10);
    for _ in 0..2 { w.tick(&land,None,&[]); }
    assert_eq!(w.take_stage_heard(),[super::stages::Heard::Finish {best:true}]);
    let save=DriveSave::read(w.snapshot().write().as_bytes());
    assert!(save.plough && save.plough_star);
    let w=Wheels::free_drive(&land,Some(&save));
    assert_eq!(w.which,Which::Plough);
    assert_eq!(w.cars.next(Which::Truck,Way::Back),Which::Snowmobile);
    assert_eq!(w.cars.next(Which::Snowmobile,Way::Back),Which::Plough);
}

#[test]
fn guest_clears_the_winter_routes() {
    use guns_render::guns_world::{Ground,Pack,roads::Roads,towns::Towns};
    use std::sync::Arc;
    let read=|name:&str| std::fs::read(format!("{}/../../assets/world/{name}",env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground=Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns=Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    let land=crate::Terrain::new(ground,Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())));

    let mut w=super::Wheels::free_drive(&land,None);
    w.sky.day=60.;
    w.pick_car(Which::Plough,&land);
    w.cars.left=0.;
    let roads=&land.built().unwrap().roads;
    let mut frames=0;
    let mut honks=0;
    let mut sounding=false;
    for (ids,lanes) in [(&WAYS[..6],2),(&WAYS[6..10],3),(&WAYS[10..12],3),(&WAYS[12..],3)] {
        for lane in 0..lanes {
            let mut path=Vec::new();
            for &id in ids {
                let way=&roads.ways[id];
                let n=(way.length/5.).ceil() as usize;
                for i in 0..=n {
                    let ([x,z],h)=roads.along(id,way.length*i as f64/n as f64);
                    let off=(way.width-0.4)*((lane as f64+0.5)/lanes as f64-0.5);
                    let p=v3(x,0.,z)+V3::from_heading(h,0.).cross(V3::UP)*off;
                    path.push([p.x,p.z]);
                }
            }
            if lane%2==1 { path.reverse(); }
            let heading=guns_core::math::atan2(path[1][0]-path[0][0],path[1][1]-path[0][1]);
            w.stand(path[0],heading,&land);
            let mut driver=super::guest::Guest::new(guns_core::Device::Pad,path,20.);
            for _ in 0..3600 {
                let input=driver.input(&w);
                w.read(&input,&land);
                for _ in 0..2 { w.tick(&land,None,&[]); }
                let now=w.snow_job.horn(w.time);
                if now && !sounding { honks+=1; }
                sounding=now;
                frames+=1;
                if w.snow_job.star || driver.is_there() { break }
            }
            eprintln!("{} {lane} {} {} {:?}",ids[0],frames/60,w.snow_job.cleared*100/(w.snow_job.road.len()*1024),w.car.pos);
            if w.snow_job.star { break }
        }
        if w.snow_job.star { break }
    }
    assert!(w.snow_job.star && w.snow_job.finished());
    assert!(frames<=300*60);
    assert_eq!(honks,1);
    assert!(w.snow_job.queue.distance>45.);
    let mut cars=Vec::new();
    let eye=w.snow_job.queue.line.front().unwrap().0+V3::UP*25.;
    w.snow_job.queue.draw(eye,&[],&mut cars);
    assert_eq!(cars.len(),3);
    let at=cars[0].at;
    cars.clear();
    w.snow_job.queue.draw(at,&[],&mut cars);
    assert!(cars.iter().all(|car| (at-car.at).length()>10.));
}

#[cfg(test)]
mod convoy {
    use super::*;

    fn straight() -> Queue {
        Queue { line:[(V3::FORWARD*(-33.),-33.),(V3::FORWARD*60.,60.)].into(),..Default::default() }
    }

    #[test]
    fn join_behind_a_second_driver_already_in_the_lane() {
        let mut q=Queue::default();
        let mut lead=Car::new(Which::Plough.make(),[0.,0.],0.,0.);
        lead.vel=V3::FORWARD*8.;
        let second=Car::new(Which::Tourer.make(),[0.,-16.],0.,0.);
        q.follow(0,&lead,true);
        q.enter(&[car_solid(&lead),car_solid(&second)]);
        assert!(q.location(0).0.z<second.pos.z && q.room(0,1.,car_solid(&second))>=0.);
    }

    #[test]
    fn drive_into_last_and_reverse_into_first() {
        for (seat,i,sign) in [(1,2,1.),(0,0,-1.)] {
            let mut q=straight();
            let z=q.location(i).0.z;
            let mut car=Car::new(Which::Plough.make(),[0.,z-8.*sign],0.,0.);
            car.vel=V3::FORWARD*(sign*6.);
            for _ in 0..120 {
                car.pos+=car.vel*DT;
                q.contact(seat,&mut car);
            }
            assert!(car.hit>0. && car.speed()*sign<1.);
            assert!((q.location(i).0.z-z)*sign>0.);
            assert!((z-car.pos.z)*sign>5.);
        }
    }

    #[test]
    fn return_in_the_other_lane_leaves_the_queue_at_rest() {
        let mut q=straight();
        let mut car=Car::new(Which::Plough.make(),[3.,60.],guns_core::math::PI,0.);
        car.vel=car.att.forward()*10.;
        for _ in 0..1200 {
            car.pos+=car.vel*DT;
            q.follow(0,&car,true);
            q.contact(0,&mut car);
            q.advance(&[car_solid(&car)],1.);
        }
        assert_eq!(q.distance,0.);
        assert!(car.pos.z< -39. && car.hit==0.);
    }

    #[test]
    fn wait_four_metres_short_of_the_second_walker_then_restart() {
        let mut w=super::super::Wheels::explore(&crate::Plain);
        w.add_second_player(&crate::Plain);
        w.snow_job.queue=straight();
        let stand=|w:&mut super::super::Wheels,x| {
            let world=w.world.as_mut().unwrap();
            world.companion.as_mut().unwrap().walk.person.as_mut().unwrap().pos=v3(x,0.,12.);
        };
        stand(&mut w,0.);
        for _ in 0..1800 { w.convoy(); }
        let q=&w.snow_job.queue;
        let gap=12.-0.4-q.location(0).0.z-q.solid(0).half[1];
        assert!((4. ..4.01).contains(&gap));
        let stopped=q.distance;
        stand(&mut w,5.);
        for _ in 0..240 { w.convoy(); }
        assert!(w.snow_job.queue.distance>stopped+3.);
    }

    #[test]
    fn give_a_blocked_driver_ten_metres_after_twenty_seconds() {
        let mut q=straight();
        let mut car=Car::new(Which::Plough.make(),[0.,-6.4],0.,0.);
        for _ in 0..2399 { q.contact(0,&mut car); }
        assert_eq!(q.retreat,[0.;3]);
        q.contact(0,&mut car);
        for _ in 0..600 { q.advance(&[car_solid(&car)],1.); }
        assert!((q.location(0).0.z+22.).abs()<0.01);
    }
}
