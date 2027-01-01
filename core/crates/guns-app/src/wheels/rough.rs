//! An untimed drive down the coastal bluff and back up from the wet meadow.
use guns_flight::car::{Car, Pedals};
use crate::land::Land;
use guns_core::{V3, Quat, v3, math::{atan2, sq}};
use guns_render::guns_life::{Body, Shape};

pub use guns_render::guns_life::rough::LINE;

const BENCH:[f64;2]=[-44149.,-19376.];
const SIGN:[f64;2]=[-43969.,-19386.];

pub(super) fn summit(pos:V3) -> bool {
    sq(pos.x-LINE[23][0])+sq(pos.z-LINE[23][1])<sq(7.)
}

pub(super) fn furniture(pos:V3) -> impl Iterator<Item=super::under::Solid> {
    use super::under::Solid;
    [(BENCH,0.,[1.18,0.35]),(SIGN,0.,[1.9,0.12])].into_iter()
        .filter(move |(at,_,_)| sq(pos.x-at[0])+sq(pos.z-at[1])<sq(30.))
        .map(|(at,heading,half)| Solid { heading,half,..Solid::post(at,0.1) })
}

pub(super) fn draw(eye: V3, land: &dyn Land, snow: f32, out: &mut Vec<Body>) {
    if (eye.x+44100.).abs()>550. || (eye.z+19550.).abs()>550. { return }
    let mut put = |shape, x:f64,z:f64,h,scale,tint| {
        if sq(x-eye.x)+sq(z-eye.z)>sq(310.) { return }
        out.push(Body { shape, at:v3(x,base(shape,x,z,land),z), turn:Quat::from_heading_pitch_bank(h,0.,0.),
            scale,tint,pose:[0.;4],vel:V3::ZERO });
    };
    put(Shape::LookoutBench,BENCH[0],BENCH[1],core::f64::consts::PI,1.,[1.;3]);
    put(Shape::RoughSign,SIGN[0],SIGN[1],0.,1.,[1.;3]);
    let rocks = [Shape::TrailRock,Shape::TalusA,Shape::TalusB,Shape::TalusC,Shape::TalusD];
    let mut index = 0;
    obstacles(|shape,x,z,tint| {
        if shape==Shape::TrailRock {
            let grey = tint[0]*0.64;
            let lichen = [grey,grey*1.08,grey*0.92];
            let cap = core::array::from_fn(|i| lichen[i]+([0.71,0.76,0.83][i]-lichen[i])*snow);
            put(rocks[index%rocks.len()],x,z,0.,1.,cap);
            index+=1;
        } else {
            put(shape,x,z,0.,1.,tint);
        }
    });
    // Mark turns, the approach to the rocks and the choice of crossings.
    for (i,turn) in LINE.windows(3).enumerate() {
        let [x,z] = turn[1];
        let leg = |[a,b]:[f64;2]| v3(a-x,0.,b-z).unit();
        let (before,after) = (-leg(turn[0]),leg(turn[2]));
        if before.dot(after)>0.96 && !matches!(i+1,1|15|16|23) { continue }
        let axis = (before+after).unit();
        let h = atan2(axis.x,axis.z);
        for side in [-2.7,2.7] {
            let at = V3::UP.cross(axis)*side;
            put(Shape::StageFlag,x+at.x,z+at.z,h,0.32,[1.,0.19,0.015]);
        }
    }
    for dz in [-9.,9.] {
        for dx in [-2.6,2.5,7.5] {
            put(Shape::StageFlag,FORD[0]+dx,FORD[1]+dz,0.,0.32,[1.,0.19,0.015]);
        }
    }
}

// Nearest leg and fraction. Keep the public street clear of the crawl assist.
pub(super) fn leg(x:f64,z:f64, radius:f64) -> Option<(usize,f64)> {
    if (x+44120.).abs()>170. || (z+19550.).abs()>220. { return None }
    let mut best = sq(radius);
    let mut found = None;
    for (i,pair) in LINE.windows(2).enumerate() {
        let [a,b] = pair[0];
        let (u,v) = (pair[1][0]-a,pair[1][1]-b);
        let t = (((x-a)*u+(z-b)*v)/(sq(u)+sq(v))).clamp(0.,1.);
        let d = sq(x-a-t*u)+sq(z-b-t*v);
        if d<best {
            best=d;
            found=Some((i,t));
        }
    }
    found.filter(|&(i,t)| (i>0 || t>0.45) && i+2<LINE.len())
}

pub(super) fn assist(car:&Car, p:&mut Pedals, easy:bool) {
    let Some((i,t)) = leg(car.pos.x,car.pos.z,5.) else { return };
    let speed = car.speed();
    let limit = if local(car.pos.x,car.pos.z) { 5.5 } else { 11. };
    if speed>limit && !p.reverse {
        p.go = p.go.min(((limit-speed)*0.45).max(-0.65));
    }
    if easy && p.steer.abs()<0.05 && !p.reverse {
        let f = car.att.forward();
        let delta = |j:usize| v3(LINE[j][0]-car.pos.x,0.,LINE[j][1]-car.pos.z);
        let d = delta(i+1)-delta(i);
        let ahead = d.unit()*7.*f.dot(d.unit()).signum()+delta(i)+d*t;
        if ahead.dot(f)>3. {
            p.steer = (ahead.dot(V3::UP.cross(f))*0.16).clamp(-0.55,0.55);
        }
    }
}

use guns_render::guns_life::{Puff,rough::{BRIDGE_X,FORD,WATER,channel,surface}};
use guns_flight::car::Footing;

// All heights are measured above the same patch of ground as the mesh.
fn obstacles(mut place:impl FnMut(Shape,f64,f64,[f32;3])) {
    let [x,z] = FORD;
    place(Shape::Ford,x,z,[1.;3]);
    place(Shape::TimberBridge,x+BRIDGE_X,z,[1.;3]);
    for i in -13..=13 {
        let u=i as f64;
        if u.abs()<2.4 || (u-BRIDGE_X).abs()<2.8 { continue }
        for side in [-1.,1.] {
            let v=side*(4.4-0.014*sq(u)+0.4*guns_core::math::sin(u*3.1+side));
            place(Shape::TrailRock,x+u,z+v,[0.25,0.22,0.19]);
        }
    }
    for i in 0..3 {
        place(Shape::Ruts,x,z+14.+6.*i as f64,[1.;3]);
    }
    for i in 0..18 {
        let x = -44002.-i as f64*2.7;
        let z = if x>=-44040. { -19399.+(x+44040.)*11./48. } else { -19399.-(x+44040.)*11./47. };
        for j in 0..2 {
            let offset = ((i*7+j*11)%19) as f64*0.32-2.9;
            let shade = 0.13+0.048*((i+j)%4) as f32;
            place(Shape::TrailRock,x,z+offset,[shade,shade*0.93,shade*0.86]);
        }
    }
}

fn base(shape:Shape,x:f64,z:f64,land:&dyn Land) -> f64 {
    if shape==Shape::TimberBridge { land.height(FORD[0],FORD[1]) } else { land.height(x,z) }
}

fn local(x:f64,z:f64) -> bool {
    ((x-FORD[0]).abs()<17. && (z-FORD[1]).abs()<31.) || ((x+44025.).abs()<26. && (z+19395.).abs()<11.)
}

pub(super) fn patch(x:f64,z:f64,land:&dyn Land,foot:&mut Footing) {
    if !local(x,z) { return }
    let mut depth = 0.;
    obstacles(|shape,a,b,_| {
        let (u,v) = (x-a,z-b);
        match shape {
            Shape::TimberBridge if u.abs()<=2. && v.abs()<=8. => (),
            Shape::Ford if channel(u,v)<=1.32 => {
                if channel(u,v)<1. { depth = land.height(a,b)+WATER; }
            }
            Shape::Ruts if u.abs()<2.1 && v.abs()<3. => (),
            Shape::TrailRock if u.abs()<0.72 && v.abs()<0.96 => (),
            _ => return,
        }
        let h = base(shape,a,b,land)+surface(shape,u,v);
        if h<=foot.height { return }
        let y = |i,j| surface(shape,u+i,v+j);
        foot.height=h;
        foot.normal=v3(y(-0.06,0.)-y(0.06,0.),0.12,y(0.,-0.06)-y(0.,0.06)).unit();
        foot.rough=0.002;
    });
    let submerged = (depth-foot.height).clamp(0.,0.3);
    foot.soft+=0.62*submerged;
    foot.grip*=1.-submerged;
}

pub(super) fn splash(car:&Car,time:f64,land:&dyn Land,out:&mut Vec<Puff>) {
    if !local(car.pos.x,car.pos.z) { return }
    let speed = car.speed().abs().min(14.);
    if speed<0.7 { return }
    for side in [-1.,1.] {
        let at = car.floor()+car.att.rotate(v3(side*0.9,0.,1.3));
        let (x,z) = (at.x-FORD[0],at.z-FORD[1]);
        let level=land.height(FORD[0],FORD[1])+WATER;
        // Reconstruct recent contact, so the last droplets can fall behind a wheel leaving the ford.
        for i in 0..22 {
            let seed = (i*13%23) as f64/23.;
            let lift = (1.45+speed*0.19)*(0.57+0.72*seed);
            let age = (time*4.905/lift+i as f64/22.+side*0.13).rem_euclid(1.);
            let t = age*lift/4.905;
            let (u,v) = (x-car.vel.x*t,z-car.vel.z*t);
            if channel(u,v)>0.92 || (u-BRIDGE_X).abs()<2. { continue }
            let across = side*(0.8+speed*0.28)*(0.45+(i*7%13) as f64/10.);
            let wake = car.att.rotate(v3(across,0.,0.))*t;
            let above = t*(lift-4.905*t);
            let spot = v3(FORD[0]+u+wake.x,level+above,FORD[1]+v+wake.z);
            out.push(Puff { at:spot,radius:(0.047+0.084*(1.-seed)+0.045*age) as f32,thick:(0.78*(1.-age*age)) as f32,
                color:[0.69,0.82,0.91],above:above as f32,seed:seed as f32,age:t as f32,lies:0. });
        }
    }
}

pub(super) fn stalled(car:&Car,stuck:&super::stuck::Stuck,land:&dyn Land) -> bool {
    stuck.way!=super::stuck::Way::Free && stuck.for_>=5. && reset(car,land).is_some()
}

pub(super) fn reset(car:&Car,land:&dyn Land) -> Option<([f64;2],f64,f64)> {
    if *land.map()!=guns_render::guns_world::maps::ALASKA { return None }
    let (i,t)=leg(car.pos.x,car.pos.z,12.)?;
    let [x,z] = LINE[i];
    let (u,v) = (LINE[i+1][0]-x,LINE[i+1][1]-z);
    let len = (sq(u)+sq(v)).sqrt();
    let (s,c) = (u/len,v/len);
    let reverse = car.att.forward().dot(v3(s,0.,c))<0.;
    let back = if reverse { 1. } else { -1. };
    let mut d = (t*len+back*10.).clamp(0.,len);
    if i==15 { d=if reverse { len } else { 4. }; }
    let [a,b] = if (1..=2).contains(&i) { LINE[if reverse { 3 } else { 1 }] } else { [x+s*d,z+c*d] };
    Some(([a,b],atan2(-s*back,-c*back),land.height(a,b)+0.12))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Wheels, Which, guest::Guest, navigation::Navigation, highway};
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;

    fn terrain() -> crate::Terrain {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        crate::Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    }
    #[test]
    fn wet_wheels_dry_planks_and_a_short_recovery() {
        let land=terrain();
        let [x,z]=FORD;
        let mut w=Wheels::depart_from(&land,None,Which::Truck,FORD,0.);
        let at = |a| w.near.footing([a,z],land.height(a,z),&land,None);
        let bed=at(x);
        let deck=at(x+BRIDGE_X);
        assert!(bed.soft>deck.soft && deck.height>bed.height+WATER);
        w.car.vel=v3(0.,0.,5.);
        let mut spray=Vec::new();
        splash(&w.car,1.,&land,&mut spray);
        assert!(!spray.is_empty());
        w.stuck.way=super::super::stuck::Way::Wheels;
        w.stuck.for_=5.;
        assert!(stalled(&w.car,&w.stuck,&land));
        w.recover_to_road(&land);
        assert!((z-30. ..z-10.).contains(&w.car.pos.z) && (w.car.pos.x-x).abs()<1.);
    }

    #[test]
    fn push_a_friend_and_share_the_lookout() {
        let land=terrain();
        let [x,z]=FORD;
        let mut w=Wheels::depart_from(&land,None,Which::Truck,[x,z-16.],0.);
        w.add_second_player(&land);
        let c=w.world.as_mut().unwrap().companion.as_mut().unwrap();
        **c=super::super::Companion::at(Which::Truck,[x,z-11.],0.,&land);
        w.car.vel=v3(0.,0.,6.);
        for _ in 0..60 { w.tick(&land,None,&[]); }
        assert!(w.companion().unwrap().car.pos.z>z-10.5);
        assert!(w.car.speed()<5.);
        let c=w.world.as_mut().unwrap().companion.as_mut().unwrap();
        **c=super::super::Companion::at(Which::Truck,LINE[23],0.,&land);
        w.tick(&land,None,&[]);
        assert_eq!(w.take_stage_heard().len(),1);
        w.stand([LINE[23][0]+5.,LINE[23][1]],0.,&land);
        w.tick(&land,None,&[]);
        assert!(w.take_stage_heard().is_empty());
        assert_eq!(w.stages.records.lookout,[Which::Truck]);
    }

    #[test]
    fn road_to_road() {
        let land = terrain();
        let roads = &land.built().unwrap().roads;
        let start = highway::departure_pose(&land).0;
        assert!(Navigation::plan(roads,start,LINE[0]).is_some());
        let mut length = 0.;
        let mut grade = 0_f64;
        for pair in LINE.windows(2) {
            let [[x,z],[a,b]] = [pair[0],pair[1]];
            let d = (sq(x-a)+sq(z-b)).sqrt();
            length += d;
            grade = grade.max((land.height(x,z)-land.height(a,b))/d);
        }
        assert!((700. ..=1200.).contains(&length) && (0.212..0.365).contains(&grade),"{length} {grade}");
        for day in [180.,20.] {
            for which in [Which::Truck, Which::Buggy, Which::Rally] {
                let mut w = Wheels::depart_from(&land,None,which,LINE[0],atan2(-20.,-10.));
                w.sky.day = day;
                let mut driver = Guest::new(guns_core::Device::Pad,LINE.to_vec(),10.5);
                for tick in 0..120*180 {
                    w.read(&driver.input(&w), &land);
                    let before=w.car.pos;
                    w.tick(&land,None,&[]);
                    assert!((w.car.pos-before).length_sq()<1.,"unexpected recovery");
                    assert!(w.car.att.up().y > 0. && (w.stuck.way == super::super::stuck::Way::Free || w.stuck.for_ < 5.), "{which:?} {day} {:?}",w.car.pos);
                    if driver.is_there() { println!("{which:?} {day} {}",tick/120); break }
                }
                assert_eq!(w.stages.records.lookout,[which]);
                assert_eq!(w.take_stage_heard(),[super::super::stages::Heard::Finish { best:true }]);
                let saved=w.snapshot().write();
                let old=saved.lines().filter(|l| !l.starts_with("drive-lookout")).collect::<Vec<_>>().join("\n");
                let prev=super::super::save::DriveSave::read(old.as_bytes());
                assert!(prev.has_saved && prev.which==which && prev.stages.lookout.is_empty());
                assert_eq!(super::super::save::DriveSave::read(saved.as_bytes()).stages.lookout,[which]);
                assert!(driver.is_there(),"{which:?} {day} {:?}",w.car.pos);
            }
        }
    }
}
