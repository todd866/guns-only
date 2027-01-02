//! Three laps on the apron in Free Drive.
use crate::back::spots::on_the_apron;
use crate::land::Land;
use guns_core::math::{atan2, cos, sin, sq, wrap_pi};
use guns_core::{Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};

/// Half-width of the kart track between inner and outer cone lines, metres.
pub const HALF_WIDTH: f64 = 4.75;
/// Control vertices of the closed kart circuit in apron coordinates `[ahead, right]`, metres.
/// Flow (clockwise in apron coords):
/// - Main start/finish straight along `ahead = -42` (running right from -110 to +108)
/// - Fast Turn 1 sweep into the eastern end (`+118`)
/// - Technical S-bend chicane along the south side (`ahead = +34..+46`)
/// - Tight Hairpin in the middle (`ahead = -6`, `right = -18`) that rewards lifting the inside rear wheel cleanly
/// - Back straight and sweeping western double-apex corner (`right = -120`) back onto the main straight.
const WAYPOINTS: [[f64; 2]; 14] = [
    [-42.0, -92.0],  // Start/finish straight entry
    [-42.0,  20.0],  // Mid main straight
    [-42.0, 102.0],  // Braking zone into Turn 1
    [-22.0, 122.0],  // Turn 1 apex (wide right-hander)
    [ 22.0, 120.0],  // Turn 2 exit
    [ 44.0,  86.0],  // South straight into S-bends
    [ 26.0,  46.0],  // Chicane left
    [ 46.0,   6.0],  // Chicane right
    [  8.0, -14.0],  // Hairpin entry
    [ -8.0, -34.0],  // Tight Hairpin apex
    [ 38.0, -64.0],  // Hairpin exit toward west sweep
    [ 42.0, -112.0], // West double-apex entry
    [  4.0, -124.0], // West double-apex mid
    [-28.0, -118.0], // Final corner onto main straight
];

#[derive(Clone, Debug)]
pub struct Circuit {
    /// Dense closed centerline points `[east, north]`, world metres.
    pub points: Vec<[f64; 2]>,
    /// Cumulative arc length to each sample, metres (`0.0..length`).
    pub along: Vec<f64>,
    /// Signed heading at each sample, radians.
    pub headings: Vec<f64>,
    /// Signed curvature `d(heading)/ds` at each sample, rad/m (positive = turning right).
    pub curvatures: Vec<f64>,
    /// Total closed lap length, metres.
    pub length: f64,

}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(b[0] - a[0]) + sq(b[1] - a[1])).sqrt()
}

/// Catmull-Rom closed loop interpolation in apron coordinates.
fn catmull(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> [f64; 2] {
    let t2 = t * t;
    let t3 = t2 * t;
    let eval = |a: f64, b: f64, c: f64, d: f64| {
        0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    [eval(p0[0], p1[0], p2[0], p3[0]), eval(p0[1], p1[1], p2[1], p3[1])]
}

impl Circuit {
    pub fn survey() -> Circuit {
        Self::from_waypoints(&WAYPOINTS, |[a, r]| on_the_apron([30. + 0.64 * a, 0.9 * r]))
    }

    pub(super) fn from_waypoints(waypoints: &[[f64; 2]], map: impl Fn([f64; 2]) -> [f64; 2]) -> Circuit {
        let n = waypoints.len();
        let mut raw = Vec::with_capacity(n * 18);
        for i in 0..n {
            let p0 = waypoints[(i + n - 1) % n];
            let p1 = waypoints[i];
            let p2 = waypoints[(i + 1) % n];
            let p3 = waypoints[(i + 2) % n];
            let seg = dist2(p1, p2);
            let steps = (seg / 2.2).ceil().max(6.0) as usize;
            for k in 0..steps {
                let t = k as f64 / steps as f64;
                raw.push(map(catmull(p0, p1, p2, p3, t)));
            }
        }
        let m = raw.len();
        let mut along = Vec::with_capacity(m);
        let mut acc = 0.0;
        for i in 0..m {
            along.push(acc);
            acc += dist2(raw[i], raw[(i + 1) % m]);
        }
        let length = acc;

        let mut headings = Vec::with_capacity(m);
        for i in 0..m {
            let prev = raw[(i + m - 1) % m];
            let next = raw[(i + 1) % m];
            headings.push(atan2(next[0] - prev[0], next[1] - prev[1]));
        }
        let mut curvatures = Vec::with_capacity(m);
        for i in 0..m {
            let prev = (i + m - 1) % m;
            let next = (i + 1) % m;
            let ds = dist2(raw[prev], raw[i]) + dist2(raw[i], raw[next]);
            let dh = wrap_pi(headings[next] - headings[prev]);
            curvatures.push(dh / ds.max(1e-3));
        }

        Circuit { points: raw, along, headings, curvatures, length }
    }

    /// Wrap an arc-length distance into `[0, self.length)`.
    pub fn wrap(&self, s: f64) -> f64 {
        s.rem_euclid(self.length)
    }

    /// Position `[east, north]` and compass heading (radians) at arc length `s`.
    pub fn at(&self, s: f64) -> ([f64; 2], f64) {
        let s = self.wrap(s);
        let n = self.points.len();
        let idx = self.along.partition_point(|a| *a <= s).saturating_sub(1).min(n - 1);
        let next = (idx + 1) % n;
        let s0 = self.along[idx];
        let s1 = if next == 0 { self.length } else { self.along[next] };
        let t = ((s - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0);
        let a = self.points[idx];
        let b = self.points[next];
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let h = wrap_pi(self.headings[idx] + wrap_pi(self.headings[next] - self.headings[idx]) * t);
        (p, h)
    }

    /// Signed curvature (rad/m, positive = right turn) at arc length `s`.
    pub fn curvature(&self, s: f64) -> f64 {
        let s = self.wrap(s);
        let idx = self.along.partition_point(|a| *a <= s).saturating_sub(1).min(self.curvatures.len() - 1);
        self.curvatures[idx]
    }

    /// Nearest `(along, right_offset)` to world point `[east, north]`, searching locally around `hint` if provided.
    pub fn nearest(&self, p: [f64; 2], hint: Option<f64>) -> (f64, f64) {
        let n = self.points.len();
        let mut best_d2 = f64::MAX;
        let mut best_s = 0.0;
        let mut best_off = 0.0;

        let check = |i: usize, best_d2: &mut f64, best_s: &mut f64, best_off: &mut f64| {
            let j = (i + 1) % n;
            let (a, b) = (self.points[i], self.points[j]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l2 = (dx * dx + dz * dz).max(1e-9);
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0);
            let qx = a[0] + dx * t;
            let qz = a[1] + dz * t;
            let d2 = sq(p[0] - qx) + sq(p[1] - qz);
            if d2 < *best_d2 {
                let len = l2.sqrt();
                // Right-of-tangent in left-handed (X east, Z north): right = (dz, -dx) / len.
                let right = ((p[0] - qx) * dz - (p[1] - qz) * dx) / len;
                *best_d2 = d2;
                *best_s = self.wrap(self.along[i] + t * len);
                *best_off = right;
            }
        };

        if let Some(h) = hint {
            let h = self.wrap(h);
            let center = self.along.partition_point(|a| *a <= h).saturating_sub(1).min(n - 1);
            let window = 35usize.min(n / 2);
            for d in -(window as isize)..=(window as isize) {
                let i = (center as isize + d).rem_euclid(n as isize) as usize;
                check(i, &mut best_d2, &mut best_s, &mut best_off);
            }
        } else {
            for i in 0..n {
                check(i, &mut best_d2, &mut best_s, &mut best_off);
            }
        }
        (best_s, best_off)
    }
    pub(super) fn offset_at(&self, s: f64, side: f64) -> ([f64; 2], f64) {
        let ([x, z], h) = self.at(s);
        ([x + side * cos(h), z - side * sin(h)], h)
    }

    pub fn lane(&self, d: f64, side: f64) -> ([f64; 2], f64) {
        self.offset_at(GRID + d, side)
    }
}

use super::{Wheels,Which,guest::Guest,navigation::Navigation,under::Solid};
use guns_render::guns_world::roads::Roads;
use guns_core::{Device,DT};

const GRID: f64 = 64.;

pub(super) fn guide(roads: &Roads, from: [f64;2]) -> Option<Navigation> {
    let c = Circuit::survey();
    let mut path = Navigation::plan(roads,from,on_the_apron([60.,-135.]))?.path.to_vec();
    for at in [[38.,-133.],[14.,-126.],[5.,-108.]] { path.push(on_the_apron(at)); }
    path.extend((-60..0).step_by(3).map(|d| c.lane(d as f64,0.).0));
    Navigation::from_path(path)
}

use super::strip::body;

struct Cone {
    home: Body,
    flight: Option<(u32,V3)>,
}

pub(super) struct Track {
    circuit: Circuit,
    rivals: Vec<Rival>,
    race: [Option<Race>;2],
    // A finish still counts after its four seconds on screen.
    finished: [bool;2],
    armed: bool,
    scene: Vec<Body>,
    cones: Vec<Cone>,
    solids: Vec<Solid>,
}

impl Track {
    pub(super) fn lay(land: &dyn Land) -> Self {
        let c = Circuit::survey();
        let mut scene = Vec::new();
        let mut solids = Vec::new();
        let mut cones = Vec::new();
        let point = |d,side| {
            let ([x,z],h) = c.lane(d,side);
            (v3(x,land.height(x,z)+guns_render::guns_world::roads::PAVING,z),h)
        };
        let red = [0.72,0.055,0.021];
        let teal = [0.02,0.58,0.42];
        let (p,h) = point(0.,0.);
        scene.push(body(Shape::StageArch,p,h,red));
        scene.push(body(Shape::StripLine,p,h,[1.;3]));
        for side in [-1.,1.] {
            solids.push(Solid::post(c.lane(0.,side*5.2).0,0.55));
            for i in 1..(c.length/6.) as usize {
                let (p,h) = point(i as f64*6.,side*HALF_WIDTH);
                cones.push(Cone { home:body(Shape::Cone,p,h,[1.;3]), flight:None });
            }
            for i in 0..(c.length/2.) as usize {
                let d = 2.*i as f64;
                let bend = c.curvature(GRID+d);
                if bend*side > 0.012 {
                    let (p,h) = point(d,side*4.44);
                    scene.push(body(Shape::Kerb,p,h,if i%2==0 {red} else {[0.75;3]}));
                }
            }
            for d in [-61.,-51.,-41.,7.,23.,80.] {
                let (p,h) = point(d,side*6.6);
                scene.push(body(Shape::StageFlag,p,h,if side>0. {teal} else {red}));
                solids.push(Solid::post([p.x,p.z],0.28));
            }
        }
        for start in [111.,140.,c.length-108.,8.] {
            for i in 0..17 {
                let (p,h) = point(start+i as f64*0.76,6.);
                solids.push(Solid::post([p.x,p.z],0.38));
                for j in 0..3+i%2 {
                    let shift = v3(0.034*sin((i*j) as f64),0.235*j as f64,0.027*cos(j as f64));
                    scene.push(body(Shape::KartTyre,p+shift,h,[1.;3]));
                }
            }
        }
        for i in 0..3 {
            let (p,h) = point(10.+4.*i as f64,9.);
            scene.push(body(Shape::StripWall,p,h,teal));
            solids.push(Solid { at:[p.x,p.z],heading:h,half:[0.32,2.],top:p.y+0.78,vel:V3::ZERO,who:0 });
        }
        let (deck,face) = point(14.,10.7);
        scene.push(body(Shape::KartStand,deck,face,teal));
        solids.push(Solid { at:[deck.x,deck.z],heading:face,half:[1.25,6.],top:deck.y+2.,vel:V3::ZERO,who:0 });
        let forward = V3::from_heading(face,0.);
        for i in 0..14 {
            let back = i%2==1;
            let k = i as f64;
            let p = deck+forward*(0.78*k-5.1+0.12*sin(k))
                +V3::UP.cross(forward)*(if back { 0.52 } else { -0.62 }+0.14*cos(k))
                +V3::UP*if back { 0.92 } else { 0.46 };
            scene.push(body(Shape::Person,p,face-1.6+0.35*cos(k),[i as f32,0.,0.]));
        }
        let (p,h) = point(-52.,8.);
        scene.push(body(Shape::KartSign,p,h,[1.;3]));
        solids.push(Solid { at:[p.x,p.z],heading:h,half:[1.9,0.15],top:p.y+3.55,vel:V3::ZERO,who:0 });
        solids.push(Solid::post(c.lane(10.,-5.7).0,0.7));
        let rivals = (0..3).map(|i| Rival::new(&c,i,land)).collect();
        Self { circuit:c,scene,cones,solids,rivals,race:[None,None],finished:[false;2],armed:true }
    }

    fn draw(&self,w: &Wheels,eye: V3,out: &mut Vec<Body>) {
        if (eye-self.scene[0].at).length()>850. { return }
        out.extend(self.scene.iter().flat_map(|b| w.trackside(*b).into_iter().flatten()));
        for rival in &self.rivals {
            for mut b in rival.wheels.exterior() {
                if matches!(b.shape,Shape::Kart | Shape::KartTail) { b.tint = rival.paint; }
                out.push(b);
            }
        }
        let ([x,z],h) = self.circuit.lane(10.,-5.7);
        let at = v3(x,self.scene[0].at.y,z);
        out.push(body(Shape::DragTree,at,h,[1.;3]));
        for side in [-0.42,0.42] {
            for (row,y) in [3.72,3.44,2.98,2.54,2.10,1.66,1.24].into_iter().enumerate() {
                let p = at+V3::UP*y+V3::from_heading(h,0.)*(-0.15)+v3(cos(h),0.,-sin(h))*side;
                let lit = self.race.iter().flatten().any(|r| super::strip::lamp(r.ticks,row,false,r.ticks<GREEN));
                let tint = if !lit { [0.012;3] } else if row==5 { [0.06,1.,0.14] } else { [1.,0.48,0.02] };
                out.push(body(Shape::TreeBulb,p,h,tint));
            }
        }
        for cone in &self.cones {
            let mut b = cone.home;
            if let Some((ticks,v)) = cone.flight {
                let t = (ticks as f64*DT).min(1.);
                b.at += v*t + V3::UP*(4.905*t*(1.-t)+0.2*t);
                b.turn = Quat::from_heading_pitch_bank(v.heading(),-7.854*t,0.);
            }
            out.push(b);
        }
    }

    fn scatter(&mut self,cars: &[(Solid,V3)]) {
        for cone in &mut self.cones {
            let p = cone.home.at;
            if let Some((age,_)) = &mut cone.flight {
                *age = age.saturating_add(1);
                if cars.iter().all(|(s,_)| dist2(s.at,[p.x,p.z])>125.) { cone.flight = None; }
            } else if let Some((_,v)) = cars.iter().find(|(s,v)| v.length()>0.5 && s.holds(p).is_some()) {
                cone.flight = Some((0,v3(v.x,0.,v.z)*0.45));
            }
        }
    }
}

impl Wheels {
    pub fn kart_line(&self) -> Option<[f64;2]> { Some(self.track.as_ref()?.circuit.lane(0.,0.).0) }

    pub(super) fn kart_scene(&self,eye: V3,out: &mut Vec<Body>) {
        if let Some(t) = &self.track { t.draw(self,eye,out); }
    }

    pub(super) fn kart_step(&mut self,land:&dyn Land,country:Option<&dyn Country>) {
        let Some(t) = &self.track else { return };
        let guest = self.companion();
        if t.race.iter().all(Option::is_none) && t.rivals.iter().all(|r| !r.moving)
            && [Some(&self.car),guest.map(|c| &c.car)].into_iter().flatten()
                .all(|car| dist2([car.pos.x,car.pos.z],t.circuit.points[0])>400.) { return }
        let mut cars = vec![(self.car_box(),self.car.vel)];
        if let Some(c) = guest { cars.push((super::car_solid(&c.car),c.car.vel)); }
        let drivers = [self.can_guide_car().then_some((&self.car,self.which)),
            guest.filter(|c| c.person().is_none() && self.jet_for(1).is_none()).map(|c| (&c.car,c.which))];
        let states = drivers.map(|driver| driver.map(|(car,which)| {
            let (s,off) = t.circuit.nearest([car.pos.x,car.pos.z],None);
            let d = t.circuit.delta(s-GRID);
            let face = car.att.forward().dot(V3::from_heading(t.circuit.at(s).1,0.));
            (which,d,off.abs(),face,car.vel.length())
        }));
        let n = cars.len();
        let t = self.track.as_mut().unwrap();
        let c = &t.circuit;
        let wanted = if n==1 { 3 } else { 1 };
        if t.rivals.len()!=wanted {
            t.armed=true;
            t.race=[None,None];
            t.rivals.truncate(1);
            if n==1 { t.rivals.extend((1..3).map(|i| Rival::new(c,i,land))); }
        }
        let ready = states[..n].iter().all(|state| state.is_some_and(|(_,d,off,face,speed)|
            (-5.0..=0.15).contains(&d) && off<3.6 && face>0.94 && speed<0.18));
        if !ready { t.armed=true; }
        if t.armed && t.race.iter().all(Option::is_none) && ready && t.rivals.iter().all(|v| !v.moving) {
            t.armed=false;
            t.finished=[false;2];
            t.race = states.map(|state| state.map(|(which,d,..)| Race {
                ticks:0,distance:d,still:0,which,place:n+t.rivals.len(),result:None
            }));
        } else {
            for (slot,state) in t.race.iter_mut().zip(states) {
                let Some(r) = slot else { continue };
                r.ticks += 1;
                if let Some((elapsed,_))=r.result {
                    if r.ticks>=GREEN+elapsed+SHOWN { *slot=None; }
                    continue
                }
                let Some((which,d,off,face,speed))=state else { *slot=None; continue };
                let step = c.delta(d-r.distance);
                r.distance += step;
                if speed<0.2 && r.ticks>=GREEN { r.still+=1; } else { r.still=0; }
                if r.which!=which || off>HALF_WIDTH+1. || face<0. || step.abs()>1.
                    || r.still>=1800 || r.distance < -7. || (r.ticks<GREEN && d>0.3) { *slot=None; }
            }
            let distances = t.race.each_ref().map(|slot| slot.as_ref().map(|r| r.distance));
            for (seat,slot) in t.race.iter_mut().enumerate() {
                let Some(r) = slot.as_mut().filter(|r| r.result.is_none()) else { continue };
                let other = 1-seat;
                let ahead = t.finished[other] || distances[other].is_some_and(|d| d>r.distance);
                r.place = 1+usize::from(ahead)+t.rivals.iter().filter(|v| v.distance>r.distance).count();
                if r.distance>=3.*c.length {
                    let elapsed = r.ticks-GREEN;
                    let best = self.stages.records.keep(RECORD,r.which,elapsed,None);
                    if best { self.world.as_mut().unwrap().save_dirty = true; }
                    r.result = Some((elapsed,best));
                    t.finished[seat]=true;
                }
            }
        }
        let leader = t.race.iter().flatten().filter(|r| r.ticks>=GREEN && r.result.is_none())
            .map(|r| r.distance).max_by(f64::total_cmp);
        let mut traffic:Vec<_> = cars.iter().map(|&(s,v)| Solid { vel:v,..s }).collect();
        let first = traffic.len();
        traffic.extend(t.rivals.iter().map(Rival::solid));
        for (i,v) in t.rivals.iter_mut().enumerate() {
            if !v.moving && leader.is_none() { continue }
            let mut obstacles:Vec<_> = traffic.iter().enumerate().filter(|(j,_)| *j!=first+i).map(|(_,s)| *s).collect();
            obstacles.extend(t.solids.iter().copied());
            v.wheels.sky = self.sky;
            v.drive(c,leader,&obstacles,land,country);
            traffic[first+i] = v.solid();
            cars.push((v.solid(),v.wheels.car.vel));
        }
        t.scatter(&cars);
    }

    // Centre a released stick on the long straight only. Keep the chosen lane.
    pub(super) fn kart_steady(&self,seat:usize) -> f64 {
        let Some(t)=&self.track else { return 0. };
        let Some(r)=&t.race[seat] else { return 0. };
        if r.result.is_some() || !(-42. ..90.).contains(&t.circuit.delta(r.distance)) { return 0. }
        let car = if seat==0 { &self.car } else if let Some(c)=self.companion() { &c.car } else { return 0. };
        let h=t.circuit.at(GRID+r.distance+6.).1;
        (1.6*wrap_pi(h-car.att.forward().heading())).clamp(-0.4,0.4)
    }

    pub(super) fn kart_help(&self) -> [f64;2] {
        let Some(t) = &self.track else { return [0.;2] };
        let [Some(a),Some(b)] = &t.race else { return [0.;2] };
        if a.result.is_some() || b.result.is_some() { return [0.;2] }
        let gap = pace(b.distance-a.distance);
        [gap,-gap]
    }

    pub fn kart_distance(&self) -> Option<f64> { Some(self.track.as_ref()?.race[0].as_ref()?.distance) }

    pub(super) fn kart_card(&self,seat:usize,o:&mut guns_render::overlay::Overlay,at:[f32;2],k:f32) -> bool {
        let Some(t) = &self.track else { return false };
        let Some(r) = &t.race[seat] else { return false };
        if let Some((_,best)) = r.result {
            crate::sheet::kart_place(o,at,k,r.place,None,best || r.place==1);
        } else if r.ticks>=GREEN {
            crate::sheet::kart_place(o,at,k,r.place,Some((r.distance/t.circuit.length) as usize),false);
        }
        true
    }

    pub fn kart_result(&self) -> Option<(usize,f64,bool)> {
        let r = self.track.as_ref()?.race[0].as_ref()?;
        let (ticks,best) = r.result?;
        Some((r.place,ticks as f64*DT,best))
    }
}

use guns_render::guns_life::Country;
use super::strip::{GREEN,SHOWN};
pub(super) const RECORD: usize = 254;
pub(super) const ID: &str = "apron-karts";

pub(super) fn pace(gap: f64) -> f64 { (gap * 0.024).clamp(-1., 1.) }

struct Race {
    ticks: u32,
    distance: f64,
    still: u32,
    which: Which,
    place: usize,
    result: Option<(u32,bool)>,
}

struct Rival {
    wheels: Box<Wheels>,
    driver: Guest,
    distance: f64,
    home: f64,
    side: f64,
    moving: bool,
    paint: [f32;3],
}

impl Circuit {
    pub(super) fn delta(&self, d: f64) -> f64 { self.wrap(d + self.length * 0.5) - self.length * 0.5 }

    pub fn driver(&self,start:f64,side:f64,fast:f64) -> Guest {
        self.line(start,fast,|_| side)
    }

    fn rival_line(&self,start:f64,side:f64) -> Guest {
        self.line(start,11.,|d| {
            // Leave a clear lane down the middle for a passing truck.
            let grid = if side>1. { 2.6 } else { -2.6 };
            let blend = ((self.delta(d-8.).abs()-10.)/22.).clamp(0.,1.);
            grid+(side-grid)*blend
        })
    }

    fn line(&self,start:f64,fast:f64,side:impl Fn(f64)->f64) -> Guest {
        let line = (0..(2.1*self.length) as usize).map(|i| {
            let d=start+2.*i as f64;
            self.lane(d,side(d)).0
        }).collect();
        Guest::new(Device::Pad,line,fast)
    }
}

impl Rival {
    fn new(c:&Circuit,i:usize,land:&dyn Land) -> Self {
        let home = [4.,8.,12.][i];
        let side = [2.4,-1.9,0.2][i];
        let (at,h) = c.lane(home,if i==0 { 2.6 } else { -2.6 });
        let mut wheels = Box::new(Wheels::at(Which::Kart,at,h,land));
        wheels.hands.gentle = true;
        wheels.strip.guest = true;
        Self { wheels,home,side,distance:home,moving:false,driver:c.rival_line(home,side),
            paint:[[0.02,0.48,0.31],[0.65,0.025,0.05],[0.04,0.24,0.78]][i] }
    }

    fn solid(&self) -> Solid { Solid { vel:self.wheels.car.vel,..self.wheels.car_box() } }

    fn drive(&mut self,c:&Circuit,leader:Option<f64>,traffic:&[Solid],land:&dyn Land,country:Option<&dyn Country>) {
        self.moving=true;
        let w = &mut self.wheels;
        let remaining = c.wrap(self.home-self.distance);
        self.driver.fast = match leader {
            Some(d) => 11.5+pace(d-self.distance),
            None => (remaining*0.75).clamp(0.3,10.),
        };
        if self.driver.is_there() { self.driver=c.rival_line(self.distance,self.side); }
        let mut input = self.driver.input(w);
        let f = w.car.att.forward();
        for other in traffic {
            let delta = v3(other.at[0]-w.car.pos.x,0.,other.at[1]-w.car.pos.z);
            let gap = delta.dot(f);
            let closing = (w.car.vel-other.vel).dot(f).max(0.);
            if gap>0. && gap<1.6+other.half[1]+closing*closing/10.
                && delta.dot(V3::UP.cross(f)).abs()<0.68+other.half[0] {
                input.triggers=[if w.car.speed()>0.3 { 0.8 } else { 0. },0.];
            }
        }
        w.read(&input,land);
        w.tick(land,country,traffic);
        let (s,_) = c.nearest([w.car.pos.x,w.car.pos.z],Some(GRID+self.distance));
        self.distance += c.delta(s-GRID-self.distance);
        if leader.is_none() && c.delta(self.home-self.distance).abs()<0.7 && w.car.vel.length()<1.2 {
            self.moving=false;
            self.distance=self.home;
            w.put(w.car.clone());
            self.driver=c.rival_line(self.home,self.side);
        }
    }
}

impl Track {
    pub(super) fn follow(&mut self,blend:f64,dt:f64) {
        for v in &mut self.rivals { v.wheels.follow(blend,dt); }
    }
}

pub(super) fn nearby(track: &Option<Box<Track>>,pos: V3) -> impl Iterator<Item=Solid> + '_ {
    track.iter().flat_map(|t| t.solids.iter().copied().chain(t.rivals.iter().map(Rival::solid)))
        .filter(move |s| dist2(s.at,[pos.x,pos.z])<30.)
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
    fn the_same_start_moves_all_four_cars_identically() {
        let land=terrain();
        let (at,h)=Circuit::survey().lane(-3.,0.);
        let run = || {
            let mut w=Wheels::depart_from(&land,None,Which::Kart,at,h);
            for tick in 0..GREEN+360 {
                let input=guns_core::DeviceInput { device:Device::Pad as u32,pads:1,
                    triggers:[0.,if tick>GREEN { 0.9 } else { 0. }],..Default::default() };
                w.read(&input,&land);
                w.tick(&land,None,&[]);
            }
            assert!(w.kart_distance().unwrap()>0.);
            let t=w.track.unwrap();
            assert!(t.rivals.iter().all(|v| v.distance>v.home));
            (w.car,t.rivals.into_iter().map(|v| v.wheels.car).collect::<Vec<_>>())
        };
        assert_eq!(run(),run());
    }

    #[test]
    fn a_cone_stays_down_until_both_drivers_have_left() {
        let land=terrain();
        let mut t=Track::lay(&land);
        let p=t.cones[0].home.at;
        let hit=Solid::post([p.x,p.z],0.7);
        let far=Solid::post([p.x+200.,p.z],0.7);
        t.scatter(&[(hit,v3(0.,0.,12.))]);
        assert_eq!(t.cones[0].flight,Some((0,v3(0.,0.,5.4))));
        for _ in 0..240 { t.scatter(&[(far,V3::ZERO),(hit,V3::ZERO)]); }
        assert_eq!(t.cones[0].flight.unwrap().0,240);
        t.scatter(&[(far,V3::ZERO),(far,V3::ZERO)]);
        assert!(t.cones[0].flight.is_none());
    }

    #[test]
    fn approach() {
        let land = terrain();
        let mut w = Wheels::free_drive(&land,None);
        let path = guide(&land.built().unwrap().roads,[w.car.pos.x,w.car.pos.z]).unwrap().path;
        let mut driver = Guest::new(Device::Pad,path.to_vec(),12.);
        for t in 0..120*4200 {
            w.read(&driver.input(&w),&land);
            w.tick(&land,None,&[]);
            if driver.is_there() { eprintln!("arrival {}",t as f64*DT); break }
        }
        assert!(dist2([w.car.pos.x,w.car.pos.z],Circuit::survey().lane(0.,0.).0)<9.,"{:?}",w.car.pos);
    }

    #[test]
    fn leave_and_regroup() {
        let land=terrain();
        let c=Circuit::survey();
        let (at,h)=c.lane(-3.,0.);
        let mut w=Wheels::depart_from(&land,None,Which::Kart,at,h);
        w.hands.gentle=true;
        let mut driver=c.driver(-3.,0.,12.);
        for tick in 0..1400 {
            if tick>=320 { w.read(&driver.input(&w),&land); }
            w.tick(&land,None,&[]);
        }
        assert!(w.kart_distance().unwrap()>30.);
        w.pick_car(Which::Truck,&land);
        w.tick(&land,None,&[]);
        assert!(w.kart_distance().is_none());
        w.stand(c.lane(30.,25.).0,h,&land);
        for _ in 0..14400 {
            w.tick(&land,None,&[]);
            if w.track.as_ref().unwrap().rivals.iter().all(|v| !v.moving) { return }
        }
        for r in &w.track.as_ref().unwrap().rivals {
            eprintln!("{} {} {:?}",r.distance,r.wheels.car.speed(),r.wheels.car.pos);
        }
        panic!("grid not ready");
    }

    #[test]
    fn three_laps() {
        let land=terrain();
        let c=Circuit::survey();
        let (at,h)=c.lane(-3.,0.);
        let mut w=Wheels::depart_from(&land,None,Which::Kart,at,h);
        w.hands.gentle=true;
        let mut driver=c.driver(-3.,0.,12.);
        for tick in 0..36000 {
            let input=if tick<320 { guns_core::DeviceInput { device:Device::Pad as u32,pads:1,..Default::default() } }
                else { driver.input(&w) };
            w.read(&input,&land);
            w.tick(&land,None,&[]);
            let t=w.track.as_ref().unwrap();
            if let Some((place,time,best))=w.kart_result() {
                eprintln!("finish {place} {time}");
                assert!(best);
                let mut records=super::super::stages::Records::default();
                for line in w.stages.records.write().lines() { records.read_line(line); }
                assert_eq!(records.time(RECORD,Which::Kart),Some((time/DT).round() as u32));
                return
            }
            if tick>320 { assert!(t.race[0].is_some(),"{tick} {:?}",w.car.pos); }
        }
        panic!("no finish")
    }

    #[test]
    fn both_drive_to_the_finish_and_keep_their_places() {
        let land=terrain();
        let c=Circuit::survey();
        let (at,h)=c.lane(-3.,-1.8);
        let mut w=Wheels::depart_from(&land,None,Which::Kart,at,h);
        w.add_second_player(&land);
        let other=c.lane(-3.,1.8).0;
        w.stand_second(other,h,&land);
        let mut second=Wheels::at(w.companion().unwrap().which,other,h,&land);
        let mut a=c.driver(-3.,-1.5,12.);
        let mut b=c.driver(-3.,1.,9.);
        let mut results=[None;2];
        for tick in 0..36000 {
            // Guest reads the car and returns pad input. Both cars move only in the shared world.
            second.car=w.companion().unwrap().car.clone();
            let mut party=[None;crate::couch::PLACES];
            for seat in 0..2 {
                let mut input=if tick<320 || results[seat].is_some() {
                    guns_core::DeviceInput { device:Device::Pad as u32,..Default::default() }
                } else if seat==0 { a.input(&w) } else { b.input(&second) };
                input.pads=2;
                party[seat]=Some(input);
            }
            w.read_all(&party,1920.,None,&land,DT);
            w.tick(&land,None,&[]);
            let t=w.track.as_ref().unwrap();
            for (slot,result) in t.race.iter().zip(&mut results) {
                if let Some(r)=slot && let Some((ticks,_))=r.result { *result=Some((r.place,ticks)); }
                if tick>320 { assert!(slot.is_some() || result.is_some(),"lost a driver at {tick}"); }
            }
            if let [Some((first,ta)),Some((last,tb))]=results {
                assert!(ta<tb && first<last,"{results:?}");
                return
            }
        }
        panic!("incomplete race {results:?}");
    }

    #[test]
    fn both_ready_or_neither() {
        let land=terrain();
        let c=Circuit::survey();
        let (at,h)=c.lane(-3.,-1.8);
        let mut w=Wheels::depart_from(&land,None,Which::Kart,at,h);
        w.add_second_player(&land);
        w.tick(&land,None,&[]);
        assert!(w.kart_distance().is_none());
        w.stand_second(c.lane(-3.,1.8).0,h,&land);
        for _ in 0..300 { w.tick(&land,None,&[]); }
        let t=w.track.as_ref().unwrap();
        assert_eq!(t.rivals.len(),1);
        assert!(t.race.iter().all(|r| r.as_ref().unwrap().ticks==299));
        w.stand(c.lane(0.,15.).0,h,&land);
        w.tick(&land,None,&[]);
        assert!(w.kart_distance().is_none());
        for _ in 0..1800 { w.tick(&land,None,&[]); }
        assert!(w.track.as_ref().unwrap().race.iter().all(Option::is_none));
    }

    #[test]
    fn lap() {
        let land = terrain();
        let c = Circuit::survey();
        eprintln!("length {}",c.length);
        for &p in &c.points {
            for mark in [[-28.,114.],[-33.,2.6],[-33.,-15.5],[-33.,-111.9],[-28.,-70.],[-28.,45.]] {
                assert!(dist2(p,on_the_apron(mark))>26.);
            }
            for d in 0..=403 { assert!(dist2(p,super::super::strip::lane(0,d as f64).0)>30.); }
        }
        let (at,h) = c.lane(0.,0.);
        for car in [Which::Truck,Which::Kart,Which::Buggy,Which::Tug,Which::Rally,Which::Coupe,
            Which::Tourer,Which::Arc,Which::Jade,Which::Flux,Which::Odyssey,Which::Plough] {
            let mut w = Wheels::depart_from(&land,None,car,at,h);
            let mut driver = Guest::new(Device::Pad,(0..c.length as usize+6).map(|d| c.lane(d as f64,0.).0).collect(),9.);
            let mut worst = 0_f64;
            for t in 0..120*180 {
                w.read(&driver.input(&w),&land);
                w.tick(&land,None,&[]);
                worst = worst.max(c.nearest([w.car.pos.x,w.car.pos.z],None).1.abs());
                if driver.is_there() { eprintln!("{car:?} {} {worst}",t as f64*DT); break }
            }
            assert!(driver.is_there() && worst < HALF_WIDTH,"{car:?} {worst} {:?}",w.car.pos);
        }
    }
}
