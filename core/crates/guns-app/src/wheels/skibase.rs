//! Both ski bus stops. The invitation and the reach still belong to doors.
use super::under::Solid;
use crate::land::Land;
use guns_core::V3;
use guns_render::models::skibase::{BASES, Line, RADIUS, HANGER};
use guns_render::guns_life::{Body, Shape};
use guns_core::math::PI;
use super::{Wheels,strip::body};

pub(super) struct Stop {
    line:Line,
    lodge:guns_render::models::lodge::Frame,
    run:guns_render::models::lodge::Frame,
    length:f64,
}

pub(super) fn furniture(land:&dyn Land, out:&mut Vec<Solid>) -> Vec<Stop> {
    BASES.into_iter().map(|base| {
        let f = base.frame(|x,z| land.height(x,z));
        let mut stand = |x,z,half,high| {
            let at = f.p(x,0.,z);
            out.push(Solid { at:[at.x,at.z], heading:-base.yaw, half, top:at.y+high, vel:V3::ZERO, who:0 });
        };
        stand(0.,0.25,[base.width,6.25],base.height);
        for sign in [-1.,1.] {
            stand(sign*base.width,8.2,[0.1,1.8],1.1);
            stand(sign*(base.width+2.)*0.5,9.9,[(base.width-2.)*0.5,0.12],1.1);
        }
        for (z,half,who) in [(8.,[base.width,2.01],DECK),(11.8,[2.,1.81],STAIRS)] {
            let at = f.p(0.,0.,z);
            out.push(Solid { at:[at.x,at.z], heading:-base.yaw, half, top:at.y, vel:V3::ZERO, who });
        }
        let gate = base.gate(|x,z| land.height(x,z));
        for sign in [-1.,1.] {
            for z in [7.,17.] {
                let at = gate.p(sign*23.,0.,z);
                out.push(Solid { at:[at.x,at.z], heading:gate.rz.heading(), half:[0.85,5.],
                    top:land.height(at.x,at.z)+0.85, vel:V3::ZERO, who:0 });
            }
            let at = gate.p(sign*9.,0.,0.);
            out.push(Solid { at:[at.x,at.z], heading:gate.rz.heading(), half:[0.51,0.5], top:at.y+6.6, vel:V3::ZERO, who:0 });
            let at = f.p(sign*5.7,0.,11.82);
            out.push(Solid { at:[at.x,at.z], heading:-base.yaw, half:[1.7,0.31],
                top:land.height(at.x,at.z)+1.2, vel:V3::ZERO, who:0 });
        }
        let line = base.line(|x,z| land.height(x,z));
        let mut block = |p:V3,half,top| out.push(Solid {
            at:[p.x,p.z],heading:line.frame.rz.heading(),half,top,vel:V3::ZERO,who:0,
        });
        for x in [-5.4,5.4] {
            block(line.frame.p(x,0.,0.),[0.5,0.56],line.frame.o.y+6.);
        }
        block(line.hut,[1.72,1.82],line.hut.y+3.);
        for p in &line.heads[1..] { block(*p,[0.55;2],p.y); }
        let length = line.heads.windows(2).map(|p| (p[1]-p[0]).length()).sum::<f64>()+PI*RADIUS/2.;
        let run = base.run();
        let mut fence = |x,z,half| {
            let at = run.p(x,0.,z);
            out.push(Solid { at:[at.x,at.z],heading:run.rz.heading(),half,
                top:land.height(at.x,at.z)+2.4,vel:V3::ZERO,who:0 });
        };
        for i in 0..5 { fence(-5.4,2.+4.*f64::from(i),[0.1,2.]); }
        for i in 0..4 { fence(5.4,6.+9.*f64::from(i),[0.1;2]); }
        Stop { line,length,run,lodge:f }
    }).collect()
}

// A car stops at the foot of the stairs. Walkers use the same two footprints as floors.
pub(crate) const DECK: u32 = u32::MAX-10;
pub(crate) const STAIRS: u32 = u32::MAX-11;

pub(crate) fn floor(solids:&[Solid], at:V3, ground:f64) -> f64 {
    for s in solids.iter().filter(|s| matches!(s.who,DECK|STAIRS)) {
        if s.holds(at).is_none() { continue; }
        if s.who==DECK { return s.top; }
        let along = V3::from_heading(s.heading,0.).dot(at-guns_core::v3(s.at[0],0.,s.at[1]));
        return s.top-0.17*((along+1.8)/0.36).floor().clamp(0.,9.);
    }
    ground
}

impl Stop {
    fn chairs(&self,time:f64,winter:bool) -> impl Iterator<Item=Body> + '_ {
        let n = (self.length/14.).ceil() as i32;
        let spacing = 2.*self.length/f64::from(n);
        let phase = if winter { time*1.65 } else { 0. };
        (0..n).map(move |i| {
            let d = (phase+spacing*f64::from(i)+self.length).rem_euclid(2.*self.length)-self.length;
            let (at,dir) = self.line.chair(d);
            let shape = if winter && d>0. && i%3!=2 { Shape::SkiPair } else { Shape::SkiChair };
            body(shape,at-V3::UP*(HANGER+1.08),dir.heading(),[1.;3])
        })
    }

    pub(super) fn draw(&self,w:&Wheels,eye:V3,land:&dyn Land,out:&mut Vec<Body>) {
        if (eye-self.line.frame.o).length()>600. { return; }
        out.extend(self.chairs(w.time,w.sky.snowy()).filter(|b| (b.at-eye).length()<240.));

        if !w.sky.snowy() || (eye-self.line.frame.o).length()>150. { return; }
        let coats = [[0.98,0.12,0.02],[0.01,0.52,0.74],[1.,0.65,0.015],[0.4,0.055,0.52]];
        let phase = w.time*0.16;
        let (s,c) = guns_core::math::sin_cos(phase);
        let mut walker = self.lodge.p(7.*s,0.,16.+1.4*c);
        walker.y = land.height(walker.x,walker.z);
        let direction = self.lodge.rx*(7.*c)-self.lodge.rz*(1.4*s);
        let mut guest = body(Shape::SkiWalk,walker,direction.heading(),coats[0]);
        guest.vel = direction*0.16;
        guest.pose = [(w.time*0.82).fract() as f32,-6.,0.12,0.23];
        out.push(guest);
        for (i,tint) in coats.into_iter().enumerate() {
            let board = i%2==1;
            let shape = if board { Shape::Boarder } else { Shape::Skier };
            let n = i as f64;
            let mut queue = self.line.frame.p(3.2+0.45*(n%2.),0.,-5.-n*1.95);
            queue.y = land.height(queue.x,queue.z);
            out.push(body(shape,queue,self.line.frame.rz.heading(),coats[(i+2)%4]));

            // Stagger the descents. Progress eases to zero as the edges swing across the fall line.
            let t = (w.time/14.+n*0.25).fract();
            let turn = guns_core::math::smoothstep(t,0.64,0.86);
            let d = 38.*(1.-(t/0.85).min(1.));
            let z = 1.+d*(1.-turn*0.85);
            let side = if board { 1. } else { -1. };
            let phase = z*0.29+n;
            let x = side*(1.55+guns_core::math::sin(phase)+1.55*turn);
            let mut p = self.run.p(x,0.,z);
            p.y = land.height(p.x,p.z)+0.09;
            let heading = (-self.run.rz).heading()+side*(0.29*guns_core::math::cos(phase)*(1.-turn)-turn*1.5);
            let mut guest = body(shape,p,heading+if board { PI/2. } else { 0. },tint);
            let dir = guest.turn.forward();
            let rise = land.height(p.x+dir.x*0.5,p.z+dir.z*0.5)-land.height(p.x-dir.x*0.5,p.z-dir.z*0.5);
            guest.turn = guns_core::Quat::look(dir+V3::UP*rise,V3::UP);
            if turn>0. && turn<1. {
                let mut fan = body(Shape::PowderTurn,p,heading,[1.;3]);
                fan.scale = (4.*turn*(1.-turn)) as f32;
                out.push(fan);
            }
            out.push(guest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::{cars,doors,together::Walk};
    use guns_core::{DT,v3};
    use guns_flight::car::Car;

    #[test]
    fn chairs_follow_ticks_at_every_display_rate_and_rest_in_summer() {
        for stop in furniture(&crate::Plain,&mut Vec::new()) {
            let at = |t,winter| stop.chairs(t,winter).map(|b| (b.at,b.shape)).collect::<Vec<_>>();
            assert_eq!(at(0.,false),at(720.,false));
            let reference = at(12.,true);
            assert!(reference.iter().any(|b| b.1==Shape::SkiPair));
            for hz in [24,30,60,120] {
                let mut tick = 0;
                for _ in 0..12*hz {
                    tick += 120/hz;
                    let _ = at(f64::from(tick)*DT,true);
                }
                assert_eq!(reference,at(f64::from(tick)*DT,true));
            }
            let a = at(0.,true)[0].0;
            assert!(((at(DT,true)[0].0-a).length()/DT-1.65).abs()<0.0001);
        }
    }

    #[test]
    fn both_lanes_and_the_doors_are_free_for_the_whole_ring() {
        use guns_render::guns_world::{Ground,Pack,roads::Roads,towns::Towns};
        let read = |ext:&str| std::fs::read(format!("{}/../../assets/world/alaska.gw{ext}",env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Ground::read(&Pack::open(&read("p")).unwrap()).unwrap();
        let land = crate::land::Terrain::new(ground.into(),Some(Towns::read(&read("t")).unwrap().into()))
            .with_roads(Some(Roads::read(&read("r")).unwrap().into()));
        let mut w = Wheels::free_drive(&land,None);
        for (door,base) in doors::DOORS.iter().zip(BASES) {
            let frame = base.gate(|x,z| land.height(x,z));
            let (gate,heading) = (frame.o.flat(),frame.rz.heading());
            w.near.look(frame.o,&land);
            let free = |p| w.stands().iter().chain(&w.near.solids).all(|s| s.holds(p).is_none());
            let forward = V3::from_heading(heading,0.);
            let right = V3::UP.cross(forward);
            for which in cars::RING {
                for sign in [-1.,1.] {
                    for i in -20..=30 {
                        let p = gate+right*(3.*sign)+forward*(0.5*f64::from(i));
                        let car = Car::new(which.make(),[p.x,p.z],heading+if sign<0. { PI } else { 0. },
                            land.height(p.x,p.z)+0.1);
                        for corner in car.corners() {
                            assert!(free(corner),"{which:?} {corner:?}");
                        }
                        if i==30 {
                            assert!((p-v3(door.at[0],0.,door.at[1])).length()<door.reach);
                            let mut walk = Walk::default();
                            walk.leave(&car,&w.near,w.stands(),&land);
                            let person = walk.person.unwrap();
                            assert!(free(person.pos));
                        }
                    }
                }
            }
        }
    }
}
