//! A block belongs to its way, even when two cameras approach it from opposite ends.
//! Only the survey is cached. People have no update loop or picture history.

use crate::chance::{hash, pick};
use crate::picture::{Body, Moment, Picture, Shape};
use crate::streets::{self, DOWNTOWN_CORE, Zone};
use crate::Country;
use guns_core::math::{TAU, sin, smoothstep};
use guns_core::{Quat, V3, v3};
use guns_world::{roads::{self, Kind, Roads}, towns::{Build,Towns}};
use std::collections::BTreeMap;
use std::sync::Arc;

const CITY: Zone = Zone::new(-42_000., -34_000., -26_500., -7_700.);
const STEP_BACK: f64 = 3.6;
const LIMIT: usize = if cfg!(target_os = "macos") { 24 } else { 12 };
const COATS: [[f32;3];12] = [
    [0.07,0.12,0.22], [0.37,0.035,0.02], [0.24,0.18,0.11], [0.65,0.23,0.022],
    [0.02,0.14,0.10], [0.045,0.04,0.055], [0.38,0.37,0.34], [0.035,0.21,0.33],
    [0.21,0.04,0.14], [0.18,0.19,0.075], [0.55,0.37,0.055], [0.08,0.065,0.16],
];

/// A neighbour watching the road. Both panes see the same gestures, independent of the camera.
pub fn spectator(at: V3, heading: f64, index: usize, time: f64, winter: bool, passing: f64) -> Body {
    let phase = index as f64 * 2.37;
    let glance = 0.21*sin(phase+time*0.83);
    let shift = 0.032*sin(phase+time*1.6);
    let wave = if index%3 == 1 { passing*(2.45+0.29*sin(phase+time*9.)) } else { 0. };
    let hood = winter && index%3 != 2;
    Body { shape: Shape::Person, at, turn: Quat::from_heading_pitch_bank(heading+glance,0.,shift),
        scale: 0.92+0.025*((index*3)%5) as f32, tint: COATS[index*5%COATS.len()],
        pose: [0.,if hood { -6. } else { -4. },(0.13+wave) as f32,(0.17+0.12*sin(phase+time)) as f32],
        vel: V3::ZERO }
}

fn flat(p: [f64;2]) -> V3 { v3(p[0],0.,p[1]) }
fn point(p: V3) -> [f64;2] { [p.x,p.z] }

#[derive(Clone, Copy, Default)]
struct Driver {
    at: V3,
    vel: V3,
    tracked: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Errand { Walk, Wait, Talk, Clear, Window }

struct Group {
    seed: u32,
    start: V3,
    along: V3,
    back: V3,
    length: f64,
    count: i32,
    errand: Errand,
    // Interpolated height of the raised pavement each metre. Empty on the verge.
    top: Vec<f64>,
    edge: f64,
    // Minimum room throughout the walk and the surveyed recess, if needed.
    room: f64,
    refuge: Option<(f64,f64)>,
}

#[derive(Default)]
pub(crate) struct Street {
    towns: Option<Arc<Towns>>,
    pub kerb: crate::trips::Parking,
    parked: BTreeMap<[i32;2], Vec<V3>>,
    // Minimum distance from a camera cell, way and group within it.
    views: BTreeMap<[i32;2], Vec<(f64,usize,usize)>>,
    blocks: BTreeMap<usize, Vec<Group>>,
    drivers: [Option<Driver>;2],
    traffic: Vec<Driver>,
    pub winter: bool,
    pub falling: bool,
    pub late: bool,
    pub jet: Option<V3>,
}

fn cell(p: V3) -> [i32;2] { point(p).map(|x| (x / 32.).floor() as i32) }

impl Street {
    pub fn plan(&mut self, towns: Arc<Towns>, roads: &Roads) {
        self.blocks.clear();
        self.views.clear();
        self.parked.clear();
        self.kerb.clear();
        for lot in towns.lots.iter().filter(|l| streets::has_cars(l)) {
            for triangle in lot.corners.as_chunks::<3>().0 {
                streets::parked_cars(triangle, roads, |at,_| {
                    let p = flat(at);
                    self.parked.entry(cell(p)).or_default().push(p);
                });
            }
        }
        streets::kerb_cars(roads,&towns,|w,d,offset,at,_| {
            self.kerb.entry(w).or_default().push((d,offset));
            let p = flat(at);
            self.parked.entry(cell(p)).or_default().push(p);
        });
        self.towns = Some(towns);
    }

    pub fn towns(&self) -> Option<&Arc<Towns>> {
        self.towns.as_ref()
    }

    pub fn drivers(&mut self, to: &[V3], dt: f64) {
        for (i, slot) in self.drivers.iter_mut().enumerate() {
            *slot = to.get(i).map(|&at| {
                let vel = slot.map_or(V3::ZERO, |d| (at-d.at).flat()/dt.max(1e-6));
                if vel.length_sq() >= 100.*100. { return Driver { at, ..Default::default() }; }
                Driver { at, vel, tracked: slot.map_or(0.,|d| d.tracked+dt) }
            });
        }
    }

    pub fn passing(&mut self, cars: impl Iterator<Item=(Shape,V3,V3)>) {
        self.traffic.clear();
        self.traffic.extend(cars.filter(|(shape,_,_)| matches!(shape,
            Shape::Car | Shape::Pickup | Shape::Bus | Shape::Lorry | Shape::Tractor))
            .map(|(_,at,vel)| Driver { at, vel: vel.flat(), tracked: 1. }));
    }

    fn cars(&self) -> impl Iterator<Item=&Driver> {
        self.drivers.iter().flatten().chain(&self.traffic)
    }

    // Only reject if a solid building contains the whole projected section.
    // Leave the foreground alone, including nearby cars used by reflections.
    pub fn hidden(&self, now: &Moment<'_>, body: &Body) -> bool {
        let eye = now.sight.eye;
        let delta = body.at-eye;
        if !CITY.holds(point(eye)) || delta.flat().length_sq()<60.*60. { return false; }
        let distance = delta.flat().length();
        let Some(towns) = &self.towns else { return false };
        let radius = match body.shape {
            Shape::Person => 2.2,
            Shape::Car | Shape::Pickup => 5.,
            Shape::Bus | Shape::Lorry | Shape::Tractor | Shape::Trailer => 13.,
            _ => return false,
        };
        (1..=12).any(|k| {
            let t = f64::from(k)*10./distance;
            if t>=0.95 { return false; }
            let p = eye+delta*t;
            let r = radius*t+0.4;
            towns.over(point(p),0.).any(|b| {
                if !matches!(b.build,Build::Block | Build::Tower | Build::House) || !b.covers(point(p),-r) {
                    return false;
                }
                let base = now.land.height(p.x,p.z);
                p.y>base-0.1 && p.y+r+2.<base+f64::from(b.height)
            })
        })
    }

    fn parked_near(&self, p: V3) -> bool {
        let [x,z] = cell(p);
        (x-1..=x+1).any(|i| (z-1..=z+1).any(|j| self.parked.get(&[i,j])
            .is_some_and(|cars| cars.iter().any(|q| (*q-p).flat().length_sq() < 3.6*3.6))))
    }

    fn survey(&self, roads: &Roads, towns: &Towns, land: &dyn Country, w: usize, seed: u32) -> Vec<Group> {
        let mut groups = Vec::new();
        let way = &roads.ways[w];
        if way.bridge || way.tunnel || way.length < 12.
            || !matches!(way.kind, Kind::Street | Kind::Tertiary | Kind::Secondary | Kind::Primary | Kind::Trunk | Kind::Service) {
            return groups;
        }
        let half = way.width * 0.5;
        let (mid, heading) = roads.along(w, way.length*0.5);
        let downtown = DOWNTOWN_CORE.holds(mid);
        let alley = way.kind==Kind::Service;
        if alley && (!downtown || way.width<5.) { return groups; }
        if way.kind==Kind::Trunk && !streets::DOWNTOWN.holds(mid) { return groups; }
        let [_,outer,rise] = streets::pavement(way.kind,half,false,downtown);
        let own = hash(w as i32, 73, seed);
        let shelter = streets::shelter(roads,towns,w).filter(|(p,_)| streets::in_neighbourhood(*p));
        let along = V3::from_heading(heading,0.);
        let right = V3::UP.cross(along);
        // Only the alleys lined with shops, not service drives through car parks.
        if alley && ![-1.,1.].iter().all(|&h| towns.over(point(flat(mid)+right*((half+3.)*h)),1.2)
            .any(|b| b.height>3.)) { return groups; }
        // A sample covers half a metre either way along the walk and half
        // a depth interval on each side, plus room for a winter coat.
        let depth = |p: V3, back: V3, near: &[usize]| {
            let mut room = -1.;
            let samples = if alley { 18 } else { 8 };
            for k in 0..=samples {
                let step = STEP_BACK*k as f64/samples as f64;
                let q = p+back*step;
                let at = point(q);
                let wall = if alley {
                    [-0.25,0.25].iter().any(|&d| towns.over(point(q+V3::UP.cross(back)*d),0.58).next().is_some())
                } else { towns.over(at,0.89).next().is_some() };
                if wall || self.parked_near(q)
                    || near.iter().any(|&o| !roads.ways[o].tunnel &&
                        roads.away(o,at) <= roads.ways[o].width*0.5 + if o == w { 0.35 } else { 1.25 }) {
                    break;
                }
                room = step;
            }
            room
        };
        let clear = |p,back,near: &[usize]| depth(p,back,near) == STEP_BACK;
        let [first,last] = roads.paint_limits(w);
        let sections = roads.way_cuts(w,&[first,last]);
        let bed = (downtown && !alley).then(|| roads::way_bed(&sections,0..sections.places.len(),way,&|x,z| land.height(x,z)));
        let cuts = sections.places;
        // As in rails_of, the slab sits above the lifted paving, not the bare roadbed.
        let top = |d: f64, hand: f64| {
            let bed = bed.as_ref()?;
            let j = cuts.partition_point(|c| c.along < d).clamp(1,cuts.len()-1);
            let edge = usize::from(hand > 0.);
            let t = (d-cuts[j-1].along)/(cuts[j].along-cuts[j-1].along);
            let a = bed[j-1].high[edge];
            Some(a+(bed[j].high[edge]-a)*t+rise+roads::PAVING)
        };
        if let Some((pos,_)) = shelter {
            // Queue just beyond the open end. Nobody backs through glass or the bench.
            let out = if downtown { -0.95 } else { 1. };
            let start = flat(pos) + right*out - along*2.35;
            let near = roads.near(pos,25.);
            let count = (pick(own,0,9)*4.) as i32 % 4;
            if count > 0 && (0..count).all(|i| clear(start-along*(1.17*i as f64),right,&near)) {
                groups.push(Group { seed: own, start, along: -along, back: right, length: 0., count,
                    errand: Errand::Wait, room: STEP_BACK, refuge: None, edge: outer-half-streets::pole_offset(way.kind,0.)-1.15-out,
                    top: (0..=3).filter_map(|k| top(way.length*0.5-2.35-k as f64,1.)).collect() });
            }
        }
        // Split each straight piece at corners, drives and side streets.
        for hand in [-1.,1.] {
            let id = hash(w as i32,hand as i32,seed);
            if !downtown && pick(id,0,1)>0.82 { continue; }

            for ends in roads.walked(w).windows(2) {
                let lo = f64::from(ends[0])+1.;
                let hi = f64::from(ends[1])-1.;
                if hi-lo < 5. { continue; }
                let (p,hdg) = roads.along(w,lo);
                let along = V3::from_heading(hdg,0.);
                let back = V3::UP.cross(along)*hand;
                // The winter bank outside the core extends up to 3.31 m from its foot.
                let bank = if way.kind == Kind::Street && streets::in_neighbourhood(mid) { 2.45 } else { 3.65 };
                let offset = if alley { half+0.4 } else if downtown { half+0.65 } else { half+bank };
                let start = flat(p)+back*offset;
                let near = roads.near(point(start+along*((hi-lo)*0.5)),(hi-lo)*0.5+28.);
                let depths: Vec<_> = (0..=(hi-lo) as usize).map(|k| {
                    let at = start+along*k as f64;
                    if !CITY.holds(point(at)) || downtown != DOWNTOWN_CORE.holds(point(at))
                        || shelter.is_some_and(|(p,_)| (at-flat(p)).length_sq() < 25.) { return -1.; }
                    depth(at,back,&near)
                }).collect();
                let mut from = 0;
                while from+5 < depths.len() {
                    if depths[from]<0. { from+=1; continue; }
                    let id = hash(id as i32,(lo+from as f64) as i32,seed);
                    let span = if alley { 6+(pick(id,0,8)*3.) as usize }
                        else if downtown && way.kind!=Kind::Street { 22+(pick(id,0,8)*8.) as usize }
                        else { 23+(pick(id,0,8)*5.) as usize };
                    let run = depths[from..].iter().take(span).take_while(|r| **r>=0.).count();
                    let begin = from;
                    from += run+1;
                    if run<6 { continue; }
                    let strip = &depths[begin..begin+run];
                    let room = strip.iter().copied().fold(STEP_BACK,f64::min);
                    // Both drivers can arrive together. Only use a narrow walk
                    // within a short dash of a recess clear of both kerb tracks.
                    let refuge = if room<1.9 {
                        let Some((k,&r)) = strip.iter().enumerate().filter(|(_,r)| **r>=2.25)
                            .min_by_key(|(k,_)| k.abs_diff(run/2)) else { continue };
                        if k.max(run-1-k)>8 { continue; }
                        Some((k as f64,r))
                    } else { None };
                    let start = start+along*begin as f64;
                    let lo = lo+begin as f64;
                    let length = (run-1) as f64;
                    let mut group = Group { seed: id, start, along, back, length, count: 1, room, refuge,
                        errand: Errand::Walk, top: Vec::new(), edge: outer-offset };
                    let pair = pick(id,0,3)<if downtown { 0.20 } else { 0.42 };
                    if pair && room>=2.7 && (!downtown || outer-offset>1.1) { group.count = 2; }
                    group.top = (0..run).filter_map(|k| top(lo+k as f64,hand)).collect();
                    if downtown && pick(id,0,4)<0.26 && room>=0.9 {
                        group.errand = Errand::Window;
                        group.count = 1;
                    }
                    if alley && room>=2. && refuge.is_none() {
                        group.count = 2;
                    }
                    // Prefer a doorstep near this run for a conversation or a shovel.
                    if !downtown && room==STEP_BACK && pick(id,0,4) < 0.38 {
                        let middle = start+along*(length*0.5);
                        let door = towns.near(point(middle),32.).filter_map(|b| {
                            if !matches!(b.build, Build::House | Build::Block) || b.length < 5. || b.height < 3. { return None; }
                            let face = V3::from_heading(f64::from(b.heading),0.);
                            let normal = V3::UP.cross(face);
                            let sign = if b.build == Build::House {
                                if b.house_front(|x,z| land.height(x,z), roads).2 { 1. } else { -1. }
                            } else if normal.dot(back)>0. { -1. } else { 1. };
                            if sign*normal.dot(back)> -0.7 { return None; }
                            let bays = (b.length/3.2).round();
                            let bay = ((0.5*bays).floor()+0.5)/bays-0.5;
                            let at = flat(b.at.map(f64::from))+normal*(sign*f64::from(b.width)*0.5)
                                -face*(sign*f64::from(bay*b.length));
                            let d = (at-start).dot(along);
                            let across = (at-start).dot(back);
                            (d > 2. && d < length-2. && (5.0..12.).contains(&across)).then_some((d,across))
                        }).min_by(|a,b| a.1.total_cmp(&b.1));
                        if let Some((d,across)) = door {
                            let place = start+along*(d-0.65)+back*(across-5.).min(2.);
                            let near = roads.near(point(place),26.);
                            if !(0..=2).all(|k| clear(place+along*(k as f64*0.59),back,&near)) {
                                groups.push(group);
                                continue;
                            }
                            group.errand = if pick(id,0,5)<0.5 { Errand::Talk } else { Errand::Clear };
                            group.count = if group.errand == Errand::Talk { 2 } else { 1 };
                            group.start = place;
                            group.edge -= (across-5.).min(2.);
                            group.top = (0..=2).filter_map(|k| top(lo+d-0.65+k as f64,hand)).collect();
                        }
                    }
                    groups.push(group);
                }
            }
        }
        groups
    }
}

impl Street {
    pub fn show(&mut self, now: &Moment<'_>, roads: &Roads, seed: u32, out: &mut Picture) {
        let eye = now.sight.eye;
        if !CITY.holds(point(eye)) || eye.y-now.land.height(eye.x,eye.z) > 250. { return; }
        let Some(towns) = &self.towns else { return };
        let key = point(eye).map(|v| (v/48.).round() as i32);
        if !self.views.contains_key(&key) {
            let centre = flat(key.map(|v| v as f64*48.));
            let mut view = Vec::new();
            for w in roads.near(point(centre),280.) {
                if !self.blocks.contains_key(&w) {
                    let groups = self.survey(roads,towns,now.land,w,seed);
                    self.blocks.insert(w,groups);
                }
                for (i,g) in self.blocks[&w].iter().enumerate() {
                    let middle = g.start+g.along*(g.length*0.5);
                    let least = (middle-centre).length()-g.length*0.5-7.-34.;
                    if least<=220. { view.push((least,w,i)); }
                }
            }
            view.sort_by(|a,b| a.0.total_cmp(&b.0));
            self.views.insert(key,view);
        }
        let first = out.bodies.len();
        let limit = if self.late { 3 } else { LIMIT };
        let mut far = 220.;
        for &(least,w,index) in &self.views[&key] {
            if least>far { break; }
            let group = &self.blocks[&w][index];
            let reach = group.length*0.5+7.;
            let middle = group.start+group.along*(group.length*0.5);
            if (middle-eye).flat().length_sq() > (far+reach)*(far+reach) { continue; }
            if !now.sight.holds(middle+V3::UP*eye.y,reach+15.) { continue; }
            if self.late && pick(group.seed,0,17)>0.18 { continue; }
            if group.errand == Errand::Clear && (!self.winter || self.late || now.lamps >= 0.9) { continue; }
            for i in 0..group.count {
                let Some(body) = group.person(i,now,self) else { continue };
                let distance = |b: &Body| (b.at-eye).length_sq();
                if distance(&body) > 220.*220. || !now.sight.holds(body.at+V3::UP,1.3) { continue; }
                // Keep the closest visible people in the existing instance list.
                let at = first+out.bodies[first..].partition_point(|b| distance(b) <= distance(&body));
                if at >= first+limit || (distance(&body)>90.*90. && self.hidden(now,&body)) { continue; }
                if out.bodies.len() == first+limit { out.bodies.pop(); }
                if out.bodies.len() < crate::picture::BODIES { out.bodies.insert(at,body); }
                if out.bodies.len()==first+limit { far = (out.bodies.last().unwrap().at-eye).length(); }
            }
        }
        // Leave the last places for a busy foreground. A pair coming round a
        // corner should not displace a neighbour already close to the car.
        while out.bodies.len() > first+10 && (out.bodies.last().unwrap().at-eye).length_sq()>90.*90. {
            out.bodies.pop();
        }
    }
}

impl Group {
    fn person(&self, i: i32, now: &Moment<'_>, street: &Street) -> Option<Body> {
        let me = |n| pick(self.seed,i,n);
        let t = now.time;
        let walk = self.errand == Errand::Walk;
        let speed = 1.2+0.3*pick(self.seed,0,10);
        let distance = (t*speed+pick(self.seed,0,11)*2.*self.length).rem_euclid(2.*self.length.max(1.));
        let sign = if distance < self.length { 1. } else { -1. };
        let mut d = if walk { self.length-(self.length-distance).abs() } else { i as f64*1.17 };
        let window = self.errand==Errand::Window;
        if window { d = self.length*0.5; }
        let tandem = self.count==2 && (window || (walk && self.room<2.7));
        if tandem {
            d = d*(1.-1.25/self.length)+1.25*i as f64;
        }
        let mut waiting = false;
        let mut room = self.room;
        if let Some((gap,depth)) = self.refuge {
            let mut hurry = 0_f64;
            let mut inside = 0_f64;
            for car in street.cars() {
                let q = (self.start+self.along*gap-car.at).flat();
                let speed = car.vel.dot(self.along);
                let side = -q.dot(self.back);
                if side<self.room-2. || side>4.2 { continue; }
                let seconds = q.dot(self.along)*speed.signum()/speed.abs().max(1.);
                let lead = 1.+self.length/4.;
                // Reach the entrance first, then step into it. Reverse that
                // order after the last tail clears, including slow traffic.
                let approach = (1.-smoothstep(seconds,1.,lead))*smoothstep(seconds,-3.,-1.);
                let close = 1.-smoothstep(q.length(),12.,24.);
                hurry = hurry.max(approach.max(close));
                let pass = (1.-smoothstep(seconds,0.3,1.))*smoothstep(seconds,-1.,-0.3);
                inside = inside.max(pass.max(1.-smoothstep(q.length(),6.,12.)));
            }
            d += (gap-d)*hurry;
            room += (depth-room)*inside;
            waiting = hurry==1.;
        }
        // A stopped car across the entire escape strip closes the walk. Hold on
        // the longer clear side until it leaves. The same choice in both panes.
        if walk && self.refuge.is_none() {
            for car in street.cars().filter(|c| c.vel.length_sq()<0.25) {
                let rel = car.at-self.start;
                let x = rel.dot(self.along);
                let side = rel.dot(self.back);
                if !(STEP_BACK-3.5..3.5).contains(&side) || x < -3.6 || x > self.length+3.6 { continue; }
                let p = self.start+self.along*x;
                if (car.at.y-now.land.height(p.x,p.z)).abs()>=5. { continue; }
                let stop = if x < self.length*0.5 { d.max(x+3.6) } else { d.min(x-3.6) };
                waiting |= d != stop;
                d = stop.clamp(0.,self.length);
            }
        }
        let lateral = if walk { i as f64*if tandem { 0.35 } else { 0.82 } } else if window {
            room.min((self.edge-0.35).max(0.))
        } else { 0. };
        let mut base = self.start+self.along*d;
        let mut at = base+self.back*lateral;
        let ground = |p: V3| now.land.height(p.x,p.z);
        let mut way = match self.errand {
            Errand::Window => self.back,
            Errand::Walk => self.along*sign,
            Errand::Talk => self.along*(1.-2.*i as f64),
            Errand::Wait if i == 1 => (-self.back+self.along*(0.6+0.5*sin(t))).unit(),
            _ => -self.back,
        };
        let mut retreat = room;
        let mut step = 0_f64;
        let mut gesture = 0.;
        let mut look = way;
        let y = ground(at);
        for driver in street.cars().filter(|p| (p.at.y-y).abs()<5.) {
            let delta = (at-driver.at).flat();
            let speed = driver.vel.length();
            let (danger, passed) = if speed > 0.5 {
                let axis = driver.vel/speed;
                let seconds = delta.dot(axis)/speed;
                let miss = delta.reject(axis);
                let across = miss.length();
                // When a car has already climbed past the walk, backing towards the
                // wall would put us in its path. Stop short on the pavement side.
                let outward = self.back.reject(axis);
                let behind = -miss.dot(outward.unit_or(self.back));
                if behind >= 2. && (-2.5..3.5).contains(&seconds) {
                    let room = (behind-2.1).max(0.)/outward.length().max(0.01);
                    retreat = retreat.min(lateral+room);
                }
                let ahead = smoothstep(seconds,-2.,-0.65)*(1.-smoothstep(seconds,1.,3.));
                // At a camera cut the first velocity sample can arrive mid-warning.
                let danger = ahead*(1.-smoothstep(across,2.1,4.2))*smoothstep(driver.tracked,0.,0.45);
                (danger, smoothstep(-seconds,0.,0.4))
            } else { (0.,0.) };
            // A stopped car still has a nose and tail. Walk around it even when the
            // velocity estimate goes to zero between braking and pulling away.
            let need = danger.max(1.-smoothstep(delta.length(),3.9,7.));
            if need > step {
                step = need;
                if self.room==STEP_BACK { gesture = passed*need; }
                look = (-delta).unit_or(way);
            }
        }
        let gap = if walk && !tandem { 0.8*f64::from(self.count-1-i) } else { 0. };
        let mut offset = lateral+step*((room-gap).min(retreat)-lateral);
        let safe = |p: V3| street.cars().all(|car| {
            let q = (p-car.at).flat();
            if (car.at.y-y).abs()>5. { return true; }
            if car.vel.length_sq()<0.25 { return q.length_sq() >= 3.5*3.5; }
            let axis = car.vel.unit();
            q.dot(axis).abs()>3.6 || q.reject(axis).length_sq()>=2.*2.
        });
        if !safe(base+self.back*offset) {
            // A second car can close the side the first left free. Search
            // the surveyed strip from here outwards, never beyond its ends.
            let escape = |x: f64, depth: f64| {
                let p = self.start+self.along*x;
                (0..=18).rev().map(|k| depth*k as f64/18.).find(|&v| safe(p+self.back*v)).map(|v| (x,p,v))
            };
            (d,base,offset) = escape(d,room).or_else(|| {
                if !walk && !window { return None; }
                (1..=self.length as usize*2).flat_map(|k| [d+k as f64*0.5,d-k as f64*0.5])
                    .find_map(|x| escape(x.clamp(0.,self.length),self.room))
            })?;
            waiting = true;
        }
        at = base+self.back*offset;
        at.y = ground(at);
        if offset < self.edge && !self.top.is_empty() {
            let k = (d.floor() as usize).min(self.top.len()-2);
            at.y = at.y.max(self.top[k]+(self.top[k+1]-self.top[k])*(d-k as f64));
        }
        let jet = street.jet.filter(|p| p.y>at.y+4. && (*p-at).length_sq()<550.*550.);
        if let Some(p) = jet { way = (p-at).flat().unit_or(way); }
        way = way.lerp(look,step).unit_or(look);
        let bag = walk && me(12)<0.28;
        let shovel = self.errand == Errand::Clear && step<0.1;
        let moving = walk && !waiting && step<0.92;
        let scale = 0.97;
        // trail_pose plants each foot for half a cycle, travelling two steps per cycle.
        let mut phase = (distance*TAU/(4.*0.88*sin(0.38)*scale)+i as f64*2.7).rem_euclid(TAU);
        let mut right = if self.errand == Errand::Talk { 0.4+0.3*sin(t*2.+i as f64*3.) } else { 0.08 };
        let mut left = 0.06;
        if shovel {
            phase = 0.5+0.5*sin(2.4*t);
            right = 0.84+0.35*phase;
            left = 1.28+0.2*phase;
        }
        if jet.is_some() || gesture>0. {
            right = if me(13)<0.5 { 2.75+0.28*sin(t*9.) } else { 2.2+0.42*sin(t*15.) };
        }
        let shift = if self.errand == Errand::Wait && i == 0 { 0.045*sin(t*2.) } else { 0. };
        let flags = moving as u8 + 2*street.falling as u8 + 4*bag as u8 + 8*shovel as u8 + 16*jet.is_some() as u8;
        // Five steps along the twelve coats: no two who stand together wear the same.
        Some(Body { shape: Shape::Person, at, turn: Quat::from_heading_pitch_bank(way.heading(),0.,shift),
            scale: scale as f32, tint: COATS[((pick(self.seed,0,14)*12.) as usize+i as usize*5) % 12],
            pose: [phase as f32,-4.-f32::from(flags),right as f32,left as f32],
            vel: if moving { self.along*(speed*sign) } else { V3::ZERO } })
    }
}

#[cfg(test)]
mod tests;
