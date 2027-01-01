//! The quarter mile on the closed runway in Free Drive.
use super::{Wheels, Which, navigation::Navigation, under::Solid};
use crate::land::Land;
use guns_core::{DT, Quat, V3, v3, math::sq};
use guns_render::guns_life::{Body, Shape};
use guns_render::guns_world::{maps, Paving, roads::Roads};

pub const LENGTH: f64 = 402.336;
// Beyond the RC course and its last observation wheel.
use guns_render::guns_world::base::{STRIP_START as START, strip_masts};
const LANES: [f64;2] = [-5.5,5.5];

fn runway() -> maps::Runway {
    *maps::ALASKA.runways.iter().find(|r| r.closed && r.paving == Paving::Paved).expect("closed runway")
}

pub fn lane(seat: usize, along: f64) -> ([f64;2],f64) {
    let r = runway();
    let p = r.point(START+along,LANES[seat]);
    ([p.x,p.z],r.heading())
}

fn project(pos: V3) -> (f64,f64) {
    let r = runway();
    let delta = pos-r.point(START,0.);
    let forward = V3::from_heading(r.heading(),0.);
    (delta.dot(forward),delta.dot(V3::UP.cross(forward)))
}

pub(super) fn guide(roads: &Roads, from: [f64;2]) -> Option<Navigation> {
    let mut path = Navigation::plan(roads,from,[-34560.,-7702.])?.path.to_vec();
    for k in (0..62).rev() {
        let d = 10.*k as f64;
        let p = runway().point(START-d,if (90. ..330.).contains(&d) { 0. } else { LANES[0] });
        path.push([p.x,p.z]);
    }
    Navigation::from_path(path)
}

#[derive(Default)]
pub(super) struct Strip {
    runs: [Option<Run>;2],
    rival: Option<Rival>,
    pub(super) guest: bool,
    cues: [bool;2],
    last: [f64;2],
    scene: Vec<Body>,
    solids: Vec<Solid>,
}

pub(super) fn body(shape: Shape, at: V3, h: f64, tint: [f32;3]) -> Body {
    Body { shape, at, turn: Quat::from_heading_pitch_bank(h,0.,0.), scale: 1., tint, pose: [0.;4], vel: V3::ZERO }
}

impl Strip {
    pub(super) fn lay(land: &dyn Land) -> Self {
        let mut strip = Self::default();
        let r = runway();
        let h = r.heading();
        // The rendered paving is lifted above the terrain by the same amount as the roads.
        let point = |along,side| r.point(START+along,side)+V3::UP*guns_render::guns_world::roads::PAVING;
        let mut stand = |shape, at: V3, heading, tint, half, high| {
            strip.scene.push(body(shape,at,heading,tint));
            strip.solids.push(Solid { at: [at.x,at.z], heading, half, top: at.y+high, vel: V3::ZERO, who: 0 });
        };
        stand(Shape::DragTree,point(12.,0.),h,[1.;3],[0.8,0.55],4.1);
        for side in [-1.,1.] {
            for k in 0..10 {
                stand(Shape::StripWall,point(-10.+4.*k as f64,side*11.),h,[0.84,0.07,0.02],[0.32,2.],0.78);
            }
        }
        for (along,across,angle,shape,paint) in [
            (-2.,-18.2_f64,0.12,Shape::Wagon,0.15),(3.,-18.7,-0.05,Shape::Pickup,0.22),
            (12.8,-18.,0.19,Shape::Car,0.72),(16.4,-18.3,0.05,Shape::Wagon,0.49),
            (6.2,18.1,0.07,Shape::Car,0.33),(19.,18.5,-0.18,Shape::Pickup,0.85),
        ] {
            let face = h-across.signum()*core::f64::consts::FRAC_PI_2+angle;
            stand(shape,point(along,across),face,guns_render::land::parked_paint(paint,0.4),[1.,2.3],1.7);
        }
        // Leave gaps between families, with room behind the wall for a second row.
        for (i,(along,across)) in [
            (0.,-12.7_f64),(1.2,-13.3),(2.1,-12.5),(3.4,-12.8),(14.,-12.6),(15.3,-13.),
            (5.,12.8),(6.1,12.5),(7.7,13.2),(18.,12.6),(19.,13.4),(20.5,12.7),
        ].into_iter().enumerate() {
            let face = h-across.signum()*core::f64::consts::FRAC_PI_2;
            stand(Shape::Person,point(along,across),face,[i as f32,0.,0.],[0.65;2],1.9);
        }
        stand(Shape::StripSign,point(30.-START,11.),h,[1.;3],[1.9,0.15],3.8);
        let ([x,z],heading) = road_sign();
        stand(Shape::StripTurn,v3(x,land.height(x,z),z),heading,[1.;3],[1.9,0.15],3.8);
        for p in strip_masts() {
            strip.solids.push(Solid { at: [p.x,p.z], heading: h, half: [0.35;2], top: p.y+25., vel: V3::ZERO, who: 0 });
        }
        for side in LANES {
            strip.scene.push(body(Shape::StripLine,point(0.,side),h,[1.;3]));
            strip.scene.push(body(Shape::StageArch,point(LENGTH,side),h,[0.6,0.02,0.01]));
            for offset in [-5.2,5.2] {
                let p = point(LENGTH,side+offset);
                strip.solids.push(Solid { at: [p.x,p.z], heading: h, half: [0.55;2], top: p.y+5., vel: V3::ZERO, who: 0 });
            }
        }
        strip
    }

    pub(super) fn present(&self) -> bool { !self.scene.is_empty() }

    pub(super) fn nearby(&self, pos: V3) -> impl Iterator<Item=Solid> + '_ {
        self.solids.iter().copied().filter(move |s| sq(s.at[0]-pos.x)+sq(s.at[1]-pos.z) < sq(30.))
    }

    pub(super) fn draw(&self, wheels: &Wheels, eye: V3, out: &mut Vec<Body>) {
        if !self.present() { return }
        out.extend(self.scene.iter().filter(|b| sq(b.at.x-eye.x)+sq(b.at.z-eye.z) < sq(750.)).flat_map(|b| wheels.trackside(*b).into_iter().flatten()));
        if let Some(rival) = &self.rival { out.extend(rival.wheels.bodies()); }
        let r = runway();
        let post = r.point(START+12.,0.);
        if (eye-post).length() > 200. { return }
        for (lane,side) in [-0.42,0.42].into_iter().enumerate() {
            let run = self.runs.iter().flatten().find(|r| r.lane == lane);
            let rival = self.rival.as_ref().and_then(|other| {
                let mut run = self.runs[0]?;
                run.left = other.left;
                Some(run)
            });
            let run = run.or(rival.as_ref());
            for (row,y) in [3.72,3.44,2.98,2.54,2.10,1.66,1.24].into_iter().enumerate() {
                let at = r.point(START+11.85,side)+V3::UP*(y+guns_render::guns_world::roads::PAVING);
                let lit = match row {
                    0 | 1 => [1.,0.88,0.45],
                    5 => [0.06,1.,0.14],
                    6 => [1.,0.04,0.03],
                    _ => [1.,0.48,0.02],
                };
                let tint = if run.is_some_and(|r| r.lamp(row)) { lit } else { [0.012;3] };
                out.push(body(Shape::TreeBulb,at,r.heading(),tint));
            }
        }
    }
}

pub fn road_sign() -> ([f64;2],f64) {
    ([-34582.,-7711.],core::f64::consts::FRAC_PI_2)
}

pub(super) const AMBER: u32 = 66;
pub(super) const GREEN: u32 = AMBER+180;
pub(super) const SHOWN: u32 = 480;
pub(super) const RECORD: usize = 255;
pub(super) const ID: &str = "quarter-mile";

#[derive(Clone,Copy)]
struct Run {
    which: Which,
    lane: usize,
    staged: f64,
    ticks: u32,
    left: Option<u32>,
    result: Option<(u32,bool)>,
    splits: [Option<u32>;4],
}

pub(super) fn lamp(ticks:u32,row:usize,early:bool,staged:bool) -> bool {
    match row {
        0 | 1 => staged,
        2..=4 => !early && (AMBER..GREEN).contains(&ticks) && (ticks-AMBER)/60 == row as u32-2,
        5 => !early && ticks >= GREEN,
        _ => early,
    }
}

impl Run {
    fn reaction(&self) -> Option<i64> {
        self.left.map(|tick| i64::from(tick)-i64::from(GREEN))
    }

    fn lamp(&self, row: usize) -> bool {
        let early = self.reaction().is_some_and(|t| t < 0);
        lamp(self.ticks,row,early,self.left.is_none())
    }

    fn advance(&mut self, along: f64, records: &mut super::stages::Records) -> bool {
        self.ticks = self.ticks.saturating_add(1);
        if let Some((elapsed,_)) = self.result {
            return self.ticks-self.left.unwrap()-elapsed < SHOWN;
        }
        // The beam, not green, starts elapsed time. The same beam applies to a red light.
        if along >= self.staged+0.22 {
            let elapsed = self.ticks-*self.left.get_or_insert(self.ticks);
            for (split,mark) in self.splits.iter_mut().zip([18.288,100.584,201.168,304.8]) {
                if along >= mark { split.get_or_insert(elapsed); }
            }
            if along >= LENGTH {
                let best = self.reaction().unwrap() >= 0 && records.keep(RECORD,self.which,elapsed,None);
                self.result = Some((elapsed,best));
            }
        }
        true
    }
}

impl Wheels {
    pub(crate) fn strip_cues(&mut self) -> [bool;2] {
        std::mem::take(&mut self.strip.cues)
    }

    pub fn strip_time(&self, seat: usize) -> Option<(f64,bool)> {
        self.strip.runs[seat]?.result.map(|(ticks,best)| (f64::from(ticks)*DT,best))
    }

    pub(super) fn strip_step(&mut self) {
        if !self.strip.present() { return }
        for seat in 0..2 {
            let driver = match seat {
                0 if self.can_guide_car() => Some((&self.car,self.which)),
                1 if self.jet_for(1).is_none() => self.companion().filter(|c| c.person().is_none()).map(|c| (&c.car,c.which)),
                _ => None,
            };
            let mut active = None;
            if let Some((car,which)) = driver {
                let (along,across) = project(car.pos);
                let lane = usize::from(across > 0.);
                let off = (across-LANES[lane]).abs();
                let facing = car.att.forward().dot(V3::from_heading(runway().heading(),0.));
                if let Some(mut run) = self.strip.runs[seat] {
                    if which == run.which && lane == run.lane && off < 5. && facing > 0.5 && along >= -6.
                        && along >= self.strip.last[seat]-0.05 && along-self.strip.last[seat] < 2. {
                        let finished = run.result.is_some();
                        if run.advance(along,&mut self.stages.records) {
                            if !finished && matches!(run.result,Some((_,true))) {
                                self.world.as_mut().unwrap().save_dirty = true;
                            }
                            active = Some(run);
                        }
                    }
                } else if (-5.0..=0.15).contains(&along) && off < 3. && facing > 0.94 && car.vel.length() < 0.18 {
                    active = Some(Run { lane, which, staged: along, ticks: 0, left: None, result: None, splits: [None;4] });
                }
                self.strip.last[seat] = along;
            }
            if let Some(run) = active && run.reaction().is_none_or(|t| t >= 0) {
                self.strip.cues[0] |= matches!(run.ticks,0 | AMBER | 126 | 186);
                self.strip.cues[1] |= run.ticks == GREEN;
            }
            self.strip.runs[seat] = active;
        }
        // Both children see the same countdown when the second arrives before launch.
        if let [Some(a),Some(b)] = self.strip.runs && a.lane != b.lane && a.left.is_none() && b.left.is_none()
            && a.ticks.min(b.ticks) == 0 {
            for run in self.strip.runs.iter_mut().flatten() { run.ticks = 0; }
        }
    }
}


struct Rival {
    wheels: Box<Wheels>,
    driver: super::guest::Guest,
    target: Option<u32>,
    left: Option<u32>,
}

impl Rival {
    fn new(run: Run, target: Option<u32>, land: &dyn Land) -> Self {
        let other = 1-run.lane;
        let (at,h) = lane(other,run.staged);
        let mut wheels = Box::new(Wheels::at(run.which,at,h,land));
        wheels.hands.gentle = true;
        wheels.strip.guest = true;
        let path = vec![at,lane(other,LENGTH+350.).0];
        let driver = super::guest::Guest::new(guns_core::Device::Pad,path,95.);
        Self { wheels, driver, target, left: None }
    }

    fn step(&mut self, run: Run, land: &dyn Land, country: Option<&dyn guns_render::guns_life::Country>) {
        let ticks = run.ticks;
        let w = &mut self.wheels;
        let (along,_) = project(w.car.pos);
        let mut input = self.driver.input(w);
        if along > LENGTH+10. {
            input.triggers = [if w.car.speed() > 0.5 { 0.55 } else { 0. },0.];
        } else if ticks < GREEN+30 {
            input.triggers = [0.,0.];
        } else if along >= run.staged+0.22 {
            let elapsed = ticks-*self.left.get_or_insert(ticks);
            if let Some(best) = self.target {
                // Aim a quarter second under the record. A flat-out driver can still beat us.
                let remaining = f64::from(best.saturating_sub(30+elapsed).max(1))*DT;
                let wanted = (LENGTH-along)/remaining;
                input.triggers[1] = ((wanted-w.car.speed())*0.65+0.32).clamp(0.,1.) as f32;
            }
        } else if self.target.is_none() {
            input.triggers[1] = 0.8;
        }
        w.read(&input,land);
        w.tick(land,country,&[]);
    }
}

impl Wheels {
    pub(super) fn strip_rival(&mut self, land: &dyn Land, country: Option<&dyn guns_render::guns_life::Country>) {
        let Some(run) = self.strip.runs[0].filter(|_| self.companion().is_none()) else {
            self.strip.rival = None;
            return
        };
        if run.ticks == 0 {
            self.strip.rival = Some(Rival::new(run,self.stages.records.time(RECORD,run.which),land));
        }
        if let Some(rival) = &mut self.strip.rival {
            rival.wheels.sky = self.sky;
            rival.step(run,land,country);
        }
    }
}

impl Strip {
    pub(super) fn follow(&mut self, blend: f64, dt: f64) {
        if let Some(r) = &mut self.rival { r.wheels.follow(blend,dt); }
    }

    pub(super) fn steering(&self, seat: usize) -> Option<usize> {
        self.runs[seat].map(|r| r.lane)
    }
}

pub(super) fn steady(car: &guns_flight::car::Car, lane: usize) -> f64 {
    let (_,across) = project(car.pos);
    let look = (car.speed()*0.65).max(8.);
    let heading = guns_core::math::wrap_pi(runway().heading()-car.att.forward().heading());
    ((heading+(LANES[lane]-across)/look)*1.6).clamp(-0.45,0.45)
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;

    fn terrain() -> crate::Terrain {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        crate::Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    }

    #[test]
    fn neighbours_watch_from_behind_the_walls() {
        let land = terrain();
        let wheels = Wheels::free_drive(&land,None);
        let mut coats = Vec::new();
        for b in wheels.strip.scene.iter().filter(|b| b.shape == Shape::Person) {
            let person = wheels.trackside(*b)[0].unwrap();
            let (along,side) = project(person.at);
            assert!(person.pose[1] <= -4. && !coats.contains(&person.tint));
            coats.push(person.tint);
            assert!(wheels.strip.scene.iter().any(|wall| {
                let (d,x) = project(wall.at);
                wall.shape == Shape::StripWall && (along-d).abs() <= 2.000001 && side*x > 0. && side.abs()>x.abs()+1.
            }));
        }
        assert_eq!(coats.len(),12);
        for name in super::super::stages::NAMES {
            let ([x,z],_) = wheels.stage_approach(name,0.,&land).unwrap();
            let scene = wheels.stage_scenery(v3(x,0.,z));
            assert!(scene.iter().filter(|b| b.shape==Shape::Person && b.pose[1]<=-4.).count()>=2,"{name}");
        }
    }

    #[test]
    fn city_to_line() {
        let land = terrain();
        let roads = &land.built().unwrap().roads;
        let route = guide(roads,[-36000.,-11500.]).unwrap();
        let mut w = Wheels::free_drive(&land,None);
        w.stand(route.path[0],route.heading(),&land);
        let mut driver = super::super::guest::Guest::new(guns_core::Device::Pad,route.path.to_vec(),11.);
        for _ in 0..120*750 {
            w.read(&driver.input(&w), &land);
            w.tick(&land,None,&[]);
            if driver.is_there() { break }
        }
        assert!(w.frame().fallen_fences.iter().all(|p| (p[0]+34561.).abs() > 15. || (p[1]+7692.).abs() > 10.));
        let (along,across) = project(w.car.pos);
        assert!(along.abs() < 5. && (across+5.5).abs() < 2., "{along} {across} {:?}",w.car.pos);
    }

    #[test]
    fn green_reaction_splits_red_and_old_save() {
        use super::super::save::DriveSave;
        let mut save = DriveSave::read(b"drive-at 1 2 3\ndrive-car truck 1 0\n");
        assert_eq!(save.stages.time(RECORD,Which::Truck),None);
        for reaction in [-12,24] {
            let mut r = Run { lane: 0, which: Which::Truck, staged: 0., ticks: 0, left: None, result: None, splits: [None;4] };
            for _ in 1..(GREEN as i32+reaction) {
                r.advance(-1.,&mut save.stages);
                if r.ticks == AMBER { assert!(r.lamp(2)); }
                if r.ticks == GREEN { assert!(r.lamp(5)); }
            }
            r.advance(0.22,&mut save.stages);
            assert_eq!(r.reaction(),Some(i64::from(reaction)));
            assert_eq!(r.lamp(6),reaction<0);
            for k in 1..=2012 { r.advance(k as f64*0.2,&mut save.stages); }
            assert_eq!(r.splits,[Some(92),Some(503),Some(1006),Some(1524)]);
            assert_eq!(r.result,Some((2012,reaction>0)));
            assert_eq!(save.stages.time(RECORD,Which::Truck),(reaction>0).then_some(2012));
            for t in 1..=SHOWN { assert_eq!(r.advance(410.,&mut save.stages),t<SHOWN); }
        }
        assert!(save.stages.keep(RECORD,Which::Rally,1560,None));
        assert!(!save.stages.keep(RECORD,Which::Rally,1670,None));
        assert_eq!(DriveSave::read(save.write().as_bytes()).stages,save.stages);
    }

    #[test]
    fn one_thumb_races_a_driver_or_a_friend() {
        use guns_core::{Device,DeviceInput};
        let land = terrain();
        for pair in [false,true] {
            let mut w = Wheels::free_drive(&land,None);
            let (at,h) = lane(0,-1.);
            w.stand(at,h,&land);
            w.hands.gentle = true;
            if pair {
                w.add_second_player(&land);
                w.stand_second(lane(1,-1.).0,h,&land);
                w.world.as_mut().unwrap().companion.as_mut().unwrap().hands.gentle = true;
            }
            let mut times = [None,None];
            for tick in 0..5000 {
                let go = if tick > 340 { 1. } else { 0. };
                let input = DeviceInput { device: Device::Pad as u32, pads: 1+pair as u32,
                    triggers: [0.,go], ..Default::default() };
                let mut party = [None;crate::couch::PLACES];
                party[0] = Some(input);
                party[1] = pair.then_some(input);
                w.read_all(&party,1920.,None,&land,DT);
                w.tick(&land,None,&[]);
                if tick == 300 {
                    assert_eq!(w.strip.rival.is_none(),pair);
                    if let Some(r) = &w.strip.rival {
                        assert_eq!(r.wheels.which,w.which);
                        assert!(project(r.wheels.car.pos).0 < 0.);
                    }
                }
                for (i,t) in times.iter_mut().enumerate() { *t = t.or(w.strip_time(i)); }
                if times[0].is_some() && (!pair || times[1].is_some()) { break }
            }
            assert!(times[0].is_some(),"{pair} {:?}",project(w.car.pos));
            if pair { assert!(times[1].is_some(),"{:?}",project(w.companion().unwrap().car.pos)); }
            else { assert!(project(w.strip.rival.unwrap().wheels.car.pos).0 > 300.); }
        }
    }

    #[test]
    fn passing_does_not_stage_and_turning_away_clears_the_lamps() {
        let land = terrain();
        let mut w = Wheels::free_drive(&land,None);
        let (at,h) = lane(1,-4.);
        w.stand(at,h,&land);
        w.car.vel = w.car.att.forward()*4.;
        w.strip_step();
        assert!(w.strip.runs[0].is_none());
        w.car.vel = V3::ZERO;
        w.strip_step();
        assert_eq!(w.strip_cues(),[true,false]);
        for tick in 1..=GREEN {
            w.strip_step();
            assert_eq!(w.strip_cues(),[matches!(tick,66|126|186),tick==GREEN]);
        }
        w.stand(at,h+core::f64::consts::PI,&land);
        w.strip_step();
        assert!(w.strip.runs[0].is_none());
        w.stand(at,h,&land);
        w.strip_step();
        w.car.pos += w.car.att.forward()*0.3;
        w.strip_step();
        assert!(w.strip.runs[0].unwrap().lamp(6));
        w.change(&land);
        w.strip_step();
        assert!(w.strip.runs[0].is_none());
    }

    #[test]
    fn guest_reacts_after_green_and_paces_a_beatable_record() {
        let land = terrain();
        let best = 120*24;
        let mut run = Run { lane: 0, which: Which::Truck, staged: -2., ticks: 0,
            left: None, result: None, splits: [None;4] };
        let mut rival = Rival::new(run,Some(best),&land);
        for tick in 0..best+GREEN+240 {
            run.ticks = tick;
            rival.step(run,&land,None);
            if project(rival.wheels.car.pos).0 >= LENGTH {
                let left = rival.left.unwrap();
                assert!(left > GREEN);
                let elapsed = tick-left;
                assert!((best-120..best).contains(&elapsed),"{elapsed} ticks");
                return;
            }
        }
        panic!("the guest never reached the finish");
    }
}
