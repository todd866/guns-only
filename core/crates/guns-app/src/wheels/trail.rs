//! What the tyres leave: smoke, dust, thrown snow or water, and tyre tracks.

use guns_core::math::sq;
use guns_core::{Quat, Rng, V3};
use guns_flight::car::Car;
use guns_render::guns_life::{Body, Puff, Shape};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Cloud {
    at: V3,
    // Capture the local plane and air at release. A weather change
    // must not teleport a plume that is already behind the car.
    up: V3,
    air: V3,
    spray: bool,
    powder: bool,
    vel: V3,
    born: f64,
    big: f32,
    thick: f32,
    color: [f32; 3],
    lasts: f64,
    seed: f32,
}

/// Gravel and packed snow share one bounded ballistic debris pool.
#[derive(Clone, Copy)]
struct Stone {
    snow: bool,
    at: V3,
    vel: V3,
    born: f64,
    lands: f64,
    big: f32,
    turn: f64,
}

const CLOUDS: usize = 160;
const STONES: usize = 70;
const LINES: usize = 420;
// Distance between samples. Use the actual chord for each piece.
const PIECE: f64 = 0.38;
const HOPS: usize = 60;
/// The longest gap in a rut that is still a hop, m. (judgement)
const HOP: f64 = 2.6;

/// How plain a rut in the snow is, by how hard the wheel digs. (judgement)
fn rut(drag: f64) -> f32 {
    (0.62 + 0.38*drag.clamp(0.,1.).sqrt()) as f32
}

struct Mark {
    at: V3,
    along: V3,
    packing: f64,
    previous: u64,
    runner: Option<(usize,V3,f64)>,
    turn: Quat,
    half: f64,
    width: f64,
    depth: f32,
    print: [f32;3],
    loose: bool,
    /// A rut in snow rather than stones pressed down.
    snow: bool,
    born: f64,
}

// A chord extends at most 0.55 m from its centre. The tread and
// shoulder add at most 0.285 m, so two adjacent 2 m cells per axis
// always cover a contact. Hash collisions only add candidate checks.
fn cell(x: i64,z: i64) -> usize {
    (x.wrapping_mul(47) ^ z.wrapping_mul(109)) as usize & 255
}

impl Mark {
    fn cover(&self, point: V3, time: f64, room: usize) -> f64 {
        let d = point-self.at;
        if d.length_sq() > 0.81 { return 0.; }
        let end = self.half;
        let near = d-self.along*d.dot(self.along).clamp(-end,end);
        let width = self.width+0.10;
        let cover = 1.-guns_core::math::smoothstep(near.length_sq(),0.0025,sq(width));
        let age = guns_core::math::smoothstep(time-self.born,0.015,0.045);
        cover*age*self.packing*self.fade(time,room)
    }

    fn fade(&self, time: f64, room: usize) -> f64 {
        ((24.-(time-self.born))/6.).clamp(0.,1.) * (room as f64/32.).min(1.)
    }
}

pub struct Trail {
    clouds: VecDeque<Cloud>,
    lines: VecDeque<Mark>,
    // Absolute sequence numbers let an evicted chain expire without
    // repairing pointers or mistaking a reused slot for an old mark.
    latest: u64,
    cells: Box<[u64;256]>,
    /// Snow reaches up to a wheel that hops, so its rut goes on where the tread hardly touched. Only seen: these pack nothing.
    hops: VecDeque<Mark>,
    /// Where each wheel last pressed snow.
    left: [Option<V3>; 4],
    stones: VecDeque<Stone>,
    /// Where each wheel last left a piece, and how much is owed in clouds.
    last: [Option<(V3,bool,f64)>; 4],
    owed: [f64; 4],
    thrown: [f64; 4],
    luck: Rng,
}

impl Default for Trail {
    fn default() -> Trail {
        Trail { latest:0, cells:Box::new([0;256]), clouds: VecDeque::new(), lines: VecDeque::new(), hops: VecDeque::new(), left: [None; 4], stones: VecDeque::new(), thrown: [0.; 4], last: [None; 4], owed: [0.0; 4], luck: Rng::stream(11, "tyres", 0) }
    }
}

impl Trail {
    /// It has been lifted off the ground and set down somewhere else.
    pub fn lift(&mut self) {
        self.last = [None; 4];
        self.left = [None; 4];
        self.owed = [0.; 4];
        self.thrown = [0.; 4];
    }

    /// Burst of snow or dust from the wheels at a jump lip (`landing = false`) or on touchdown (`landing = true`).
    pub(super) fn jump_puff(&mut self, car: &Car, time: f64, snow: f64, wind: V3, landing: bool) {
        let scale = if std::ptr::eq(car.make, &guns_flight::car::makes::ODYSSEY) { 0.42 } else { 1.0 };
        let powder = snow > 0.25;
        let color = if powder { [0.84, 0.90, 0.98] } else { [0.36, 0.29, 0.20] };
        let up = car.att.up().unit_or(V3::UP);
        let forward = car.att.forward();
        let right = car.att.right();
        let copies = if landing { 2 } else { 1 };
        for (i, w) in car.wheels.iter().enumerate() {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            for _ in 0..copies {
                let any = [(); 4].map(|()| self.luck.unit());
                let out = right * (side * (if landing { 1.6 + 1.8 * any[0] } else { 0.8 + 0.9 * any[0] }));
                let lift = up * (if landing { 0.8 + 1.2 * any[1] } else { 0.6 + 0.9 * any[1] });
                let drag = forward * (if landing { (any[2] - 0.5) * 1.5 } else { -1.8 - 1.4 * any[2] });
                let vel = car.vel * (if landing { 0.14 } else { 0.22 }) + out + lift + drag;
                self.clouds.push_back(Cloud {
                    at: w.at,
                    up,
                    air: wind.reject(up) * (0.32 + 0.16 * any[3]),
                    spray: false,
                    powder,
                    vel,
                    born: time,
                    big: (scale * if landing { 0.34 + 0.14 * any[1] } else { 0.28 + 0.10 * any[1] }) as f32,
                    thick: (scale * if landing { 0.32 } else { 0.24 }) as f32,
                    color,
                    lasts: if powder { 1.15 + 0.40 * any[2] } else { 1.9 + 0.5 * any[2] },
                    seed: any[3] as f32,
                });
            }
        }
        while self.clouds.len() > CLOUDS {
            self.clouds.pop_front();
        }
    }

    /// One tick. `loose` is what each wheel is on: 0 for concrete, 1 for gravel or grass.
    pub fn tick(&mut self, car: &Car, loose: [f64; 4], time: f64, wet: f64) {
        self.raise(car,loose,time,wet,0.,V3::ZERO);
    }

    pub(super) fn raise(&mut self, car: &Car, loose: [f64; 4], time: f64, wet: f64, snow: f64, wind: V3) {
        let wet = wet.clamp(0., 1.);
        // Size impressions and debris at release. A change of vehicle
        // must leave the old marks at their original width.
        let scale = if std::ptr::eq(car.make,&guns_flight::car::makes::ODYSSEY) { 0.42 } else { 1. };
        let sled=std::ptr::eq(car.make,&guns_flight::car::makes::SNOWMOBILE);
        let corner = car.make.weight * guns_core::math::G0 * 0.25;
        for (i, w) in car.wheels.iter().enumerate() {
            if w.load <= 0.0 {
                self.last[i] = None;
                self.owed[i] = 0.;
                self.thrown[i] = 0.;
                continue;
            }
            // Resolve the tread at the road, including yaw at each axle.
            // A locked tyre sweeps material forwards. A spinning one digs
            // backwards, and both throw outwards across the bank in a drift.
            let up = w.support.unit_or(car.att.up());
            let velocity = (car.vel + car.spin.cross(w.at - car.pos)).reject(up);
            let speed = velocity.length();
            let hub = car.att * Quat::from_axis_angle(V3::UP, w.turned);
            let along = hub.forward().reject(up).unit_or(car.att.forward());
            let across = up.cross(along);
            let scrub = (velocity - along * w.rim_speed).clamp_length(12.);
            let weight = (w.load / corner).clamp(0., 1.);
            let side = if i % 2 == 0 { -1. } else { 1. };
            let dust = loose[i] >= 0.5;
            if dust && snow < 1. {
                let spin = (w.slips - 1.2).clamp(0., 6.);
                self.thrown[i] += 2.6 * spin * weight * (1.-snow) * guns_core::DT;
                if self.thrown[i] >= 1. {
                    self.thrown[i] -= 1.;
                    let [kick, lift, fan, size] = [(); 4].map(|()| self.luck.unit());
                    let rise = (1.3 + 2.8 * lift) * (1. - 0.35 * wet);
                    let vel = velocity * 0.16 + scrub * (0.36 + 0.42 * kick)
                        + across * (side * 0.65 + 1.8 * fan - 0.9) + up * rise;
                    // Solve the ballistic arc back to this contact plane.
                    let gravity = guns_core::math::G0 * up.y.max(0.3);
                    let lands = (rise + (sq(rise) + 0.16 * gravity).sqrt()) / gravity;
                    self.stones.push_back(Stone { snow: false, at: w.at + up * 0.08, vel, born: time, lands,
                        big: scale as f32 * (0.016 + 0.027 * size as f32), turn: 9. * size });
                }
            } else {
                self.thrown[i] = 0.;
            }
            let slides = (w.slips - 1.8).max(0.0);
            // Loose material is displaced before rubber would smear on tar.
            // Anchor both ends on loaded contact samples, even in reverse.
            // Rolling tyres compact a faint strip too, even after a
            // handbrake release. A stationary wheel leaves no trail.
            let cut = if dust { (w.slips/5.).max((speed/8.).min(1.)*0.06) } else { (slides-0.6)/3. };
            let deep = dust && snow > 0.5;
            if !deep {
                self.left[i] = None;
            } else if weight >= 0.06 {
                if let (None, Some(from)) = (self.last[i], self.left[i]) {
                    if !sled { self.hop(from,w.at,up,scale,time); }
                    else if i!=3 {
                        let shift=if i==2 {car.att.right()*0.46}else{V3::ZERO}
                            + V3::UP*guns_flight::car::sled::sink(car.speed());
                        self.hop(from+shift,w.at+shift,up,if i==2 {1.8}else{0.51},time);
                    }
                }
                self.left[i] = Some(w.at);
            }
            if cut <= 0. || weight < 0.06 {
                self.last[i] = None;
            } else if let Some((from,was_loose,rotation)) = self.last[i] {
                let chord = w.at-from;
                let length = chord.length();
                if was_loose != dust || length > 1.1 || chord.dot(up).abs() > 0.22 {
                    self.last[i] = Some((w.at,dust,w.rolled));
                } else if length >= PIECE {
                    let drag = cut.min(1.)*weight;
                    let width = scale * if dust { 0.13 + 0.055*drag } else { 0.115 };
                    let depth = if dust { (0.06+0.48*drag.sqrt())*weight } else { 0.67*drag.sqrt()*(1.-0.65*wet) };
                    let at = (from+w.at)*0.5;
                    let bucket = cell((at.x*0.5).floor() as i64,(at.z*0.5).floor() as i64);
                    self.latest += 1;
                    let previous = std::mem::replace(&mut self.cells[bucket],self.latest);
                    // Match the forty blocks around the tyre in body.wgsl.
                    // Use both ends of the chord so the imprint survives a
                    // change of speed, a reverse and a wrap through zero.
                    let print = if dust {
                        let blocks = 40./core::f64::consts::TAU;
                        let delta = guns_core::math::wrap_pi(w.rolled-rotation);
                        let middle = (rotation+0.5*delta)*blocks;
                        let travel = chord/length;
                        let sideways = velocity.dot(across)*across.dot(up.cross(travel));
                        let bank = (sideways/4.).clamp(-1.,1.)*weight;
                        let rate = if w.slips<3.5 && w.rim_speed.abs()>0.5 { delta*blocks/length } else { 0. };
                        [(middle-middle.floor()) as f32,rate as f32,bank as f32]
                    } else { [0.;3] };
                    self.lines.push_back(Mark {
                        print,
                        runner:(sled && deep).then(|| (i,car.att.right(),guns_flight::car::sled::sink(car.speed()))),
                        at, previous, turn: Quat::look(chord.unit(),up), born:time,
                        along: chord/length,
                        // A locked rim ploughs loose stones rather than compressing them.
                        packing: if dust { weight*(1.-guns_core::math::smoothstep(w.slips,0.8,4.)) } else { 0. },
                        half:0.5*length, width, loose:dust, snow:deep,
                        depth: if deep { rut(drag) } else { depth as f32 },
                    });
                    self.last[i] = Some((w.at,dust,w.rolled));
                }
            } else {
                self.last[i] = Some((w.at,dust,w.rolled));
            }
            let rate = if dust { 0.9 * (speed - 2.0).max(0.0) + 5.0 * slides } else { 7.0 * (slides - 1.2).max(0.0) };
            // Fan water out of each contact patch. Saturated gravel makes less dust.
            let spray = wet * (speed - 5.0).clamp(0.0, 22.0) * if dust { 0.32 } else { 1. };
            // Compacted highway lanes shed little powder. A loaded tyre
            // scrubbing sideways digs into the snow even on a paved road.
            let depth = if dust { 1. } else { (1.-w.surface_grip).clamp(0.,0.4)*2. };
            let throw=if sled && dust {
                if i>=2 {1.5} else {1.3-side*car.lean*1.1}
            } else {1.};
            let powder = throw * snow * (depth * (speed-3.).clamp(0.,18.) + 4.*slides);
            let total = rate * (1.0 - 0.88 * wet) * (1.-snow) + spray + powder;
            self.owed[i] += total.min(26.0) * weight * guns_core::DT;
            if self.owed[i] >= 1.0 {
                self.owed[i] -= 1.0;
                let any = [(); 4].map(|()| self.luck.unit());
                let pick = if spray + powder > 0. { self.luck.unit() * total } else { total };
                if pick < spray {
                    self.clouds.push_back(Cloud {
                        at: w.at, up, air: wind.reject(up)*0.18, spray:true, powder:false,
                        vel: velocity * 0.085 + across * (side * (0.9 + any[0])) + up * (0.5 + any[1]),
                        born: time, big: 0.14, thick: (scale * 0.11 * wet) as f32,
                        color: [0.58, 0.66, 0.73], lasts: 0.48 + any[2] * 0.23, seed: any[3] as f32,
                    });
                    continue;
                }
                let snow_fan = pick < spray + powder;
                let fan = across * (any[0] - 0.5 + side * 0.65);
                // A loaded rear tyre sweeping loose material sideways
                // throws a wider, rising plume. Keep the same particle cap.
                let sweep = if (dust || snow_fan) && i>=2 {
                    guns_core::math::smoothstep(scrub.dot(across).abs(),1.2,5.5)*weight*(1.-wet)
                } else { 0. };
                // A wing off each ski, tall on the outside of a turn, and a tail off the belt that stays below the rider.
                let fast = guns_core::math::smoothstep(speed,4.,17.);
                let kick=if sled && snow_fan && dust {
                    if i>=2 { up*(1.5+1.9*fast)+across*side*(0.6+1.5*fast*any[2])-along*3.1 }
                    else { (up*(1.1+2.3*fast)+across*side*(1.3+2.2*fast))*throw }
                } else {V3::ZERO};
                let drift = kick + if dust || snow_fan { scrub * (0.32+0.33*sweep) + fan*(1.+0.6*sweep) } else { fan * 0.5 };
                // Pieces of crust leave the tread with the powder but fall
                // independently. Reuse its samples so replay and the dust
                // sequence are unchanged. A ploughed lane has no loose crust.
                if snow_fan && dust && weight > 0.15 {
                    let rise = (0.72 + 1.24 * any[1] + 0.84 * sweep) * (1. - 0.35 * wet);
                    let kick = across * (side * (0.65 + any[0])) - along * (w.rim_speed * 0.12);
                    let vel = velocity * 0.12 + drift + kick + up * rise;
                    let gravity = guns_core::math::G0 * up.y.max(0.3);
                    let lands = (rise + (sq(rise) + 0.16 * gravity).sqrt()) / gravity;
                    self.stones.push_back(Stone {
                        snow: true, at: w.at + up * 0.08, vel, born: time, lands,
                        big: (scale * (0.021 + 0.034 * any[2] + 0.012 * sweep)) as f32, turn: 9. * any[3],
                    });
                }
                self.clouds.push_back(Cloud {
                    at: w.at, up, air: wind.reject(up)*(0.32+0.16*any[3]), spray:false, powder:snow_fan,
                    vel: velocity * 0.18 + drift + up * (0.45 + 0.75 * any[1] + sweep*(0.6+any[1])) + along * (any[2] - 0.5),
                    born: time,
                    big: if sled && snow_fan {0.26+0.2*any[1] as f32}else{0.28 + 0.12*sweep as f32},
                    thick: scale as f32 * if sled && snow_fan {(0.44+0.2*fast) as f32} else if snow_fan { (0.14 + 0.16*sweep + 0.02*slides.min(5.)) as f32 } else if dust { (0.26 + 0.025 * slides.min(5.) + 0.14*sweep) as f32 } else { 0.26 },
                    color: if snow_fan { [0.84,0.90,0.98] } else if dust { [0.36, 0.29, 0.20] } else { [0.62, 0.62, 0.63] },
                    lasts: if snow_fan { 1.05 + 0.45*any[2] } else if dust { 2.6 } else { 1.7 },
                    seed: any[3] as f32,
                });
            }
        }
        // A low stone lands before an earlier high one. Spray clears
        // faster than dust. Neither should evict a still-visible particle.
        self.stones.retain(|s| time - s.born < s.lands);
        self.clouds.retain(|c| time - c.born < c.lasts);
        while self.stones.len() > STONES { self.stones.pop_front(); }
        while self.clouds.len() > CLOUDS { self.clouds.pop_front(); }
        while self.lines.len() > LINES || self.lines.front().is_some_and(|m| time-m.born > 24.) {
            self.lines.pop_front();
        }
        while self.hops.len() > HOPS || self.hops.front().is_some_and(|m| time-m.born > 24.) {
            self.hops.pop_front();
        }
    }

    /// Join the rut over a hop. Anything longer was a jump, and the snow under it is untouched.
    fn hop(&mut self, from: V3, to: V3, up: V3, scale: f64, time: f64) {
        let chord = to-from;
        let length = chord.length();
        if !(0.05..HOP).contains(&length) || chord.dot(up).abs() > 0.25*length + 0.05 { return; }
        self.hops.push_back(Mark {
            runner:None, print: [0.;3], at: (from+to)*0.5, previous: 0, turn: Quat::look(chord.unit(),up), born: time, along: chord/length,
            packing: 0., half: 0.5*length, width: scale*0.13, loose: true, snow: true, depth: rut(0.),
        });
    }

    // Sample at the road height, so a bridge cannot pack the road beneath it.
    // The strongest pass wins. Adjacent pieces and crossing tracks never stack.
    pub(super) fn packed(&self, point: V3, time: f64) -> f64 {
        let mut best = 0.0_f64;
        if self.lines.is_empty() { return 0.; }
        let first = self.latest-self.lines.len() as u64;
        let low = |x:f64| ((x-1.)*0.5).floor() as i64;
        let (x,z) = (low(point.x),low(point.z));
        for bucket in [cell(x,z),cell(x+1,z),cell(x,z+1),cell(x+1,z+1)] {
            let mut id = self.cells[bucket];
            while id > first {
                let i = (id-first-1) as usize;
                let m = &self.lines[i];
                id = m.previous;
                if m.packing > best {
                    best = best.max(m.cover(point,time,LINES-self.lines.len()+i));
                }
            }
        }
        best
    }

    pub fn lines(&self, time: f64) -> impl Iterator<Item = Body> + '_ {
        let joined = self.hops.iter().enumerate().map(|(i,m)| (HOPS-self.hops.len()+i,m));
        self.lines.iter().enumerate().map(|(i,m)| (LINES-self.lines.len()+i,m)).chain(joined).filter_map(move |(room,m)| {
            // Keep the packing samples above untouched. Draw a single track
            // between the two rear contacts and two thin steel lines in front.
            if let Some((i,right,sink))=m.runner {
                if i==3 { return None }
                let belt=i==2;
                let at=m.at+V3::UP*sink+if belt { right*0.46 }else{ V3::ZERO };
                let width=if belt {0.32}else{0.089};
                let print=if belt {[m.print[0],8.,sink as f32]}else{[0.;3]};
                let pose=[width,m.half as f32,m.fade(time,room) as f32,if belt {3.}else{2.}];
                return Some(Body {shape:Shape::Skid,at,turn:m.turn,scale:1.,tint:print,pose,vel:V3::ZERO})
            }
            // Snow is pushed up beside the tread as well.
            let width = if m.snow { 1.4*m.width } else { m.width };
            let pose = [width as f32,m.half as f32,m.depth*m.fade(time,room) as f32,if m.snow { 2. } else if m.loose { 1. } else { 0. }];
            Some(Body { shape:Shape::Skid, at:m.at, turn:m.turn, scale:1., tint:m.print, pose, vel:V3::ZERO })
        })
    }

    pub fn stones(&self, time: f64) -> impl Iterator<Item = Body> + '_ {
        self.stones.iter().filter(move |s| time - s.born < s.lands).map(move |s| {
            let t = time - s.born;
            let at = s.at + s.vel * t - V3::UP * (0.5 * guns_core::math::G0 * sq(t));
            let tint = if s.snow { [0.79, 0.85, 0.94] } else { [0.21, 0.185, 0.155] };
            let vel = s.vel - V3::UP * (guns_core::math::G0 * t);
            Body { shape: Shape::Stone, at, turn: Quat::from_axis_angle(V3::RIGHT, s.turn + 14.0 * t),
                scale: s.big, tint, pose: [0.0; 4], vel }
        })
    }

    /// The farthest first, which is the order they are drawn in.
    pub fn puffs(&self, eye: V3, time: f64, height: &dyn Fn(f64, f64) -> f64) -> Vec<Puff> {
        self.together(None, eye, time, height)
    }

    // Alpha blending needs one depth order per eye across both cars.
    pub(super) fn together(&self, other: Option<&Trail>, eye: V3, time: f64, height: &dyn Fn(f64, f64) -> f64) -> Vec<Puff> {
        let mut all = Vec::with_capacity(self.clouds.len() + other.map_or(0, |t| t.clouds.len()));
        self.append(&mut all, time, height, None);
        if let Some(t) = other { t.append(&mut all, time, height, None); }
        Self::sort(&mut all, eye);
        all
    }

    pub(super) fn sort(all: &mut [Puff], eye: V3) {
        all.sort_unstable_by(|a,b| (b.at-eye).length_sq().total_cmp(&(a.at-eye).length_sq()));
    }

    pub(super) fn append(&self, all: &mut Vec<Puff>, time: f64, height: &dyn Fn(f64, f64) -> f64, view: Option<(V3,V3)>) {
        all.reserve(self.clouds.len());
        for c in &self.clouds {
            let age = (time - c.born).max(0.0);
            if age >= c.lasts { continue; }
            let share = (age / c.lasts).min(1.0);
            // Integrate drag relative to the moving air. Droplets settle
            // back to the road sooner than powder. Keep the launch fan
            // at the contact, then align the billows with the crosswind.
            let tau = if c.spray { 0.24 } else { 0.45 };
            let decay = guns_core::math::exp(-age/tau);
            let travel = tau*(1.-decay);
            let air = c.air + V3::UP * if c.spray { -0.85 } else if c.powder { -0.38 } else { 0.31 };
            let motion = c.vel*travel + air*(age-travel);
            let offset = if c.spray { 0.08 } else { 0.12 };
            let mut at = c.at + c.up*offset + motion;
            // The road deck can be metres above the terrain. Use its
            // tangent close to the tyre, then follow the surrounding hill
            // where it is continuous with the road.
            if let Some((eye,forward)) = view {
                // Leave room for a stretched billboard and the road bank.
                let delta = at-eye;
                if delta.length_sq() > sq(205.) || delta.dot(forward) < -6. { continue; }
            }
            let ground = height(at.x,at.z);
            let floor = if c.up.y >= 0.3 {
                let plane = at.y - (at-c.at).dot(c.up)/c.up.y;
                let blend = guns_core::math::smoothstep(motion.length_sq(),1.,16.);
                // A drop beneath a bridge is not a descending slope.
                let connected = 1.-guns_core::math::smoothstep(plane-ground,0.35,1.);
                plane + (ground-plane)*connected*blend
            } else { ground };
            at.y = at.y.max(floor+0.035);
            let heading = c.vel*decay + c.air*(1.-decay);
            let growth = if c.spray { 0.69 } else { 1.5 };
            let puff = Puff { at, radius: c.big + (growth * share.sqrt()) as f32, thick: c.thick * sq(1.0 - share) as f32,
                color: c.color, above: (at.y-floor) as f32, seed: c.seed, age: age as f32, lies: heading.heading() as f32 };
            all.push(puff);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_flight::car::makes::RALLY;

    fn sliding() -> Car {
        let mut car = Car::new(&RALLY, [0.; 2], 0., 0.);
        for w in &mut car.wheels {
            w.load = RALLY.weight * guns_core::math::G0 * 0.25;
            w.support = V3::UP;
            w.slips = 9.;
            w.rim_speed = 9.;
        }
        car
    }

    #[test]
    fn a_rut_in_snow_goes_on_under_a_hop_but_not_under_a_jump() {
        // One wheel runs straight at 12 m/s and is off the ground for so many steps of half a metre.
        let ran = |air: usize, snow: f64| {
            let mut car = sliding();
            for w in &mut car.wheels { w.load = 0.; }
            car.vel = V3::FORWARD*12.;
            let mut trail = Trail::default();
            for k in 0..20 + air {
                let up = (10..10 + air).contains(&k);
                let w = &mut car.wheels[2];
                (w.slips, w.rim_speed) = (0., 12.);
                w.load = if up { 0. } else { RALLY.weight*guns_core::math::G0*0.25 };
                trail.raise(&car, [1.;4], k as f64*0.04, 0., snow, V3::ZERO);
                car.wheels[2].at += car.vel*0.04;
            }
            let hops = trail.hops.len();
            let mut pieces: Vec<Body> = trail.lines(1.).collect();
            pieces.sort_by(|a, b| a.at.dot(V3::FORWARD).total_cmp(&b.at.dot(V3::FORWARD)));
            let gap = pieces.windows(2).map(|p| (p[1].at - p[0].at).length() - f64::from(p[0].pose[1] + p[1].pose[1])).fold(0., f64::max);
            (hops, gap, pieces)
        };
        let (hops, gap, pieces) = ran(3, 1.);
        assert!(hops == 1 && gap < 0.02, "{hops} joined, {gap} m open");
        assert!(pieces.iter().all(|m| m.pose[3] == 2. && m.pose[2] > 0.5), "a plain rut all along");
        let (hops, gap, _) = ran(9, 1.);
        assert!(hops == 0 && gap > 3., "that was a jump: {hops} joined, {gap} m open");
        let (hops, gap, pieces) = ran(3, 0.);
        assert!(hops == 0 && gap > 1. && pieces.iter().all(|m| m.pose[3] == 1.), "stones do not reach up");
    }

    #[test]
    fn tread_joins_across_wrap_and_smears_when_the_rim_locks() {
        for direction in [-1.,1.] {
            let mut car=sliding();
            for w in &mut car.wheels { w.load=0.; }
            let w=&mut car.wheels[2];
            w.load=4000.;
            w.rim_speed=direction*12.;
            w.slips=0.;
            w.rolled=direction*6.;
            car.vel=V3::FORWARD*w.rim_speed;
            let mut trail=Trail::default();
            for k in 0..3 {
                trail.tick(&car,[1.;4],f64::from(k)*0.04,0.);
                let w=&mut car.wheels[2];
                w.at+=car.vel*0.04;
                w.rolled=(w.rolled+0.04*w.rim_speed/RALLY.radius)%core::f64::consts::TAU;
            }
            let marks=trail.lines(0.08).collect::<Vec<_>>();
            assert_eq!(marks.len(),2);
            let phase=|m:&Body,sign:f32| m.tint[0]+sign*m.pose[1]*m.tint[1];
            let gap=phase(&marks[0],1.)-phase(&marks[1],-1.);
            assert!((gap-gap.round()).abs()<0.00001);
            assert!((f64::from(marks[0].tint[1])*RALLY.radius*core::f64::consts::TAU-40.*direction).abs()<0.001);
            car.vel=V3::FORWARD*12.+V3::RIGHT*(direction*5.);
            car.wheels[2].rim_speed=0.;
            car.wheels[2].slips=12.;
            trail.tick(&car,[1.;4],0.12,0.);
            car.wheels[2].at+=car.vel*0.04;
            trail.tick(&car,[1.;4],0.16,0.);
            let locked=trail.lines(0.16).last().unwrap();
            assert_eq!(locked.tint[1],0.);
            assert!(f64::from(locked.tint[2])*direction>0.8);
        }
    }

    #[test]
    fn marks_follow_loaded_contacts_across_a_bank_and_break_on_lift() {
        let mut car = sliding();
        let mut trail = Trail::default();
        let up = (V3::UP + V3::RIGHT*0.18).unit();
        let step = up.cross(V3::FORWARD)*0.46;
        for w in &mut car.wheels { w.support = up; }
        car.wheels[1].load *= 0.2;
        car.wheels[2].slips = 0.;
        car.wheels[3].load = 0.;
        let start = car.wheels[0].at;
        trail.tick(&car,[1.;4],0.,0.);
        for w in &mut car.wheels { w.at -= step; }
        trail.tick(&car,[1.;4],0.02,0.);
        let marks: Vec<_> = trail.lines(0.02).collect();
        assert_eq!(marks.len(),2);
        let m = marks[0];
        assert!((m.at-(start-step*0.5)).length() < 1e-8);
        assert!(m.turn.up().dot(up)>0.99999);
        assert!((m.turn.forward()*f64::from(2.*m.pose[1])+step).length()<1e-6);
        assert!(m.pose[2] > marks[1].pose[2] && m.pose[3] == 1.);
        car.wheels[0].load = 0.;
        car.wheels[1].load = 0.;
        trail.tick(&car,[1.;4],0.03,0.);
        car.wheels[0].load = car.make.weight*guns_core::math::G0/4.;
        car.wheels[0].at -= step;
        trail.tick(&car,[1.;4],0.04,0.);
        car.wheels[0].at -= step;
        trail.tick(&car,[0.;4],0.05,0.);
        trail.lift();
        car.wheels[0].at -= step;
        trail.tick(&car,[0.;4],0.06,0.);
        assert_eq!(trail.lines.len(),2);
        car.wheels[0].at -= step;
        trail.tick(&car,[0.;4],0.07,0.);
        assert_eq!(trail.lines.len(),3);
        assert!(!trail.lines.back().unwrap().loose);
    }

    #[test]
    fn compaction_matches_full_history_across_cells_and_eviction() {
        let mut car = sliding();
        car.vel = V3::FORWARD*12.;
        let mut t = Trail::default();
        for j in 0..460 {
            let time = f64::from(j)*0.04;
            for (k,w) in car.wheels.iter_mut().enumerate() {
                w.slips = if k == 3 { 7. } else { 0. };
                w.at = guns_core::v3(-51.+0.325*f64::from(j)+1.5*(k%2) as f64,3.,
                    -85.+0.44*f64::from(j)+2.5*(k/2) as f64);
            }
            t.tick(&car,[1.;4],time,0.);
            if j%7 == 0 {
                for (i,m) in t.lines.iter().enumerate().step_by(11) {
                    for offset in [-0.20,0.,0.18,1.] {
                        let p = m.at+V3::RIGHT*offset;
                        let full = t.lines.iter().enumerate().map(|(k,n)|
                            n.cover(p,time,LINES-t.lines.len()+k)).fold(0.,f64::max);
                        assert_eq!(t.packed(p,time),full,"tick {j} mark {i}");
                    }
                    assert_eq!(t.packed(m.at+V3::UP*3.,time),0.);
                }
            }
        }
        let m = &t.lines[t.lines.len()-4];
        assert_eq!(t.packed(m.at,m.born),0.);
        assert_eq!(t.packed(m.at,m.born+0.1),1.);
        assert_eq!(t.packed(m.at,m.born+24.),0.);
        assert_eq!(t.packed(t.lines.back().unwrap().at,m.born+0.1),0.);
    }

    #[test]
    fn old_tracks_fade_before_eviction_and_expire_while_parked() {
        let mut car = sliding();
        let mut trail = Trail::default();
        for i in 0..150 {
            for w in &mut car.wheels { w.at += V3::FORWARD*0.42; }
            trail.tick(&car,[1.;4],i as f64*0.02,0.);
        }
        assert_eq!(trail.lines.len(),LINES);
        assert_eq!(trail.lines(3.).next().unwrap().pose[2],0.);
        assert!(trail.lines(23.).last().unwrap().pose[2] < trail.lines(3.).last().unwrap().pose[2]);
        trail.tick(&car,[1.;4],28.,0.);
        assert!(trail.lines.is_empty());
    }

    #[test]
    fn only_the_loaded_gravel_corner_throws_and_keeps_its_own_credit() {
        let mut car = sliding();
        car.wheels[3].load = 0.;
        let mut trail = Trail::default();
        for i in 0..120 {
            trail.tick(&car, [0.5,0.,0.,1.], i as f64 * guns_core::DT, 0.);
        }
        assert!(trail.stones.len() > 3);
        for s in &trail.stones {
            assert!((s.at - car.wheels[0].at - V3::UP * 0.08).length() < 1e-8);
            assert!(s.vel.z < 0.);
        }
        assert!(trail.thrown[0] > 0.);
        assert_eq!(trail.thrown[1..], [0.; 3]);
        car.wheels[0].load = 0.;
        trail.tick(&car, [1.;4], 1., 0.);
        assert_eq!(trail.thrown[0], 0.);
        trail.lift();
        assert_eq!(trail.owed, [0.;4]);
        assert_eq!(trail.thrown, [0.;4]);
    }

    #[test]
    fn reverse_spin_and_locked_slides_sweep_the_bank_in_the_direction_of_scrub() {
        let normal = (V3::UP + V3::RIGHT * 0.28).unit();
        for (rim, movement, direction) in [
            (-9., V3::ZERO, V3::FORWARD),
            (0., V3::FORWARD * 12., V3::FORWARD),
            (0., V3::RIGHT * -12., -V3::RIGHT),
        ] {
            let mut car = sliding();
            car.vel = movement;
            car.wheels[0].support = normal;
            car.wheels[0].rim_speed = rim;
            let mut trail = Trail::default();
            for i in 0..30 { trail.tick(&car, [1.,0.,0.,0.], i as f64 * guns_core::DT, 0.); }
            assert!(!trail.stones.is_empty());
            for s in &trail.stones {
                assert!(s.vel.reject(normal).dot(direction) > 1.);
                let end = s.at + s.vel * s.lands - V3::UP * (0.5 * guns_core::math::G0 * sq(s.lands));
                assert!((end-car.wheels[0].at).dot(normal).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn steering_turns_the_fan_and_a_lightly_loaded_wheel_digs_less() {
        let mut car = sliding();
        car.wheels[0].turned = 0.48;
        car.wheels[1].load *= 0.1;
        let mut trail = Trail::default();
        for i in 0..45 { trail.tick(&car, [1.,1.,0.,0.], i as f64 * guns_core::DT, 0.); }
        assert!(trail.thrown[1] > 0. && trail.thrown[1] < 1.);
        assert!(trail.stones.len() >= 3);
        for s in &trail.stones {
            assert!(s.at.x < 0. && s.vel.x < -1. && s.vel.z < 0.);
        }
    }

    #[test]
    fn gravel_slide_lifts_a_rear_plume_without_more_particles() {
        let cloud = |side| {
            let mut car=sliding();
            car.vel=V3::FORWARD*12.+V3::RIGHT*side;
            for w in &mut car.wheels { w.load=0.; }
            car.wheels[2].load=RALLY.weight*guns_core::math::G0*0.25;
            let mut trail=Trail::default();
            for i in 0..60 { trail.tick(&car,[1.;4],f64::from(i)*guns_core::DT,0.); }
            (trail.clouds.len(),trail.clouds[0])
        };
        let (count,straight)=cloud(0.);
        for side in [-6.,6.] {
            let (n,puff)=cloud(side);
            assert_eq!(n,count);
            assert!(puff.big>straight.big && puff.thick>straight.thick);
            assert!(puff.vel.y>straight.vel.y && puff.vel.x*side>0.);
        }
    }

    #[test]
    fn wind_takes_the_dust_gradually_without_moving_stones_or_tracks() {
        let mut car = sliding();
        for w in &mut car.wheels[1..] { w.load = 0.; }
        let mut calm = Trail::default();
        let mut gust = Trail::default();
        for i in 0..18 {
            let time = f64::from(i)*guns_core::DT;
            car.wheels[0].at.z += 0.12;
            calm.tick(&car,[1.;4],time,0.);
            gust.raise(&car,[1.;4],time,0.,0.,V3::RIGHT*8.);
        }
        assert_eq!(gust.clouds.len(),calm.clouds.len());
        let c = *gust.clouds.front().unwrap();
        let delta = |age:f64| {
            let x = |t:&Trail| t.puffs(V3::ZERO,c.born+age,&|_,_|0.).into_iter()
                .find(|p|p.seed == c.seed).unwrap().at.x;
            x(&gust)-x(&calm)
        };
        assert_eq!(delta(0.),0.);
        assert!(delta(0.1)>0. && delta(0.1)<0.05);
        assert!(delta(1.)>1.4 && delta(1.)<2.5);
        assert!(!gust.stones.is_empty() && !gust.lines.is_empty());
        assert!(gust.stones(0.15).map(|b| b.at).eq(calm.stones(0.15).map(|b| b.at)));
        assert!(gust.lines(0.15).map(|b| b.at).eq(calm.lines(0.15).map(|b| b.at)));
    }

    #[test]
    fn winter_drift_fans_powder_without_gravel_and_a_ploughed_lane_raises_less() {
        let run = |loose,grip,slip| {
            let mut car = sliding();
            car.vel = V3::FORWARD*15. + V3::RIGHT*slip;
            for w in &mut car.wheels {
                w.surface_grip = grip;
                w.slips = slip;
            }
            let mut t = Trail::default();
            for i in 0..100 {
                t.raise(&car,[loose;4],f64::from(i)*guns_core::DT,0.,1.,V3::ZERO);
            }
            assert!(t.stones.iter().all(|s| s.snow));
            assert!(t.clouds.iter().all(|c| c.powder && !c.spray && c.color[2]>c.color[0]));
            t
        };
        let highway = run(0.,0.95,0.);
        let street = run(0.,0.74,0.);
        let drift = run(1.,0.65,7.);
        assert!(highway.stones.is_empty() && street.stones.is_empty());
        assert!(!drift.stones.is_empty() && drift.stones.len() <= STONES);
        assert!(highway.clouds.len()<street.clouds.len() && street.clouds.len()<drift.clouds.len());
        assert!(drift.clouds.iter().any(|c| c.vel.x>4. && c.vel.y>1.5));
        assert!(drift.puffs(V3::ZERO,3.,&|_,_|0.).is_empty());
    }

    #[test]
    fn snow_clumps_leave_only_the_loaded_tyre_and_land_on_its_bank() {
        let mut car = sliding();
        let up = (V3::UP + V3::RIGHT * 0.22).unit();
        for w in &mut car.wheels { w.load = 0.; }
        let w = &mut car.wheels[2];
        w.at = V3::RIGHT * 3.;
        w.load = RALLY.weight * guns_core::math::G0 * 0.25;
        w.support = up;
        let foot = w.at;
        let mut trail = Trail::default();
        for i in 0..100 {
            trail.raise(&car,[1.;4],f64::from(i)*guns_core::DT,0.,1.,V3::ZERO);
        }
        let s = trail.stones.back().unwrap();
        assert!(trail.stones.iter().all(|c| c.snow && (c.at-foot-up*0.08).length()<1e-8));
        let at = |t| trail.stones(s.born+t).last().unwrap();
        let top = at(s.lands*0.5);
        assert!((top.at-foot).dot(up)>0.08 && top.tint[2]>top.tint[0]);
        let end = at(s.lands-1e-6);
        assert!((end.at-foot).dot(up).abs()<1e-5 && end.vel.dot(up)<0.);
        assert!(trail.stones(s.born+1.).next().is_none());
    }

    #[test]
    fn spray_settles_against_the_banked_deck_above_the_river() {
        let mut car = sliding();
        let normal = (V3::UP + V3::RIGHT*0.24).unit();
        car.vel = V3::FORWARD*20.;
        for w in &mut car.wheels {
            w.support = normal;
            w.slips = 0.;
            w.at = V3::UP*16.;
        }
        let mut t = Trail::default();
        for i in 0..9 {
            t.raise(&car,[0.;4],f64::from(i)*guns_core::DT,1.,0.,V3::RIGHT*6.);
        }
        assert!(!t.clouds.is_empty());
        for c in &t.clouds {
            assert!(c.spray && c.air.dot(normal).abs()<1e-9);
            let sample = |age:f64| t.puffs(V3::ZERO,c.born+age,&|_,_|0.).into_iter()
                .find(|p|p.seed == c.seed).unwrap();
            let fresh = sample(0.);
            assert!((fresh.above-0.08/normal.y as f32).abs()<1e-5);
            let late = sample(0.45);
            assert!((0.03..0.38).contains(&late.above));
            assert!(late.radius < 0.84 && late.at.y > 15.);
            let gap = (late.at-c.at).dot(normal)/normal.y;
            assert!((gap-f64::from(late.above)).abs()<1e-6);
        }
    }

    #[test]
    fn spray_clears_before_dust_and_both_cameras_sort_both_trails() {
        let mut car = sliding();
        car.vel = V3::FORWARD * 22.;
        let mut a = Trail::default();
        let mut b = Trail::default();
        for i in 0..480 {
            let now = i as f64 * guns_core::DT;
            a.tick(&car, [1.;4], now, 0.);
            b.tick(&car, [1.;4], now, 0.8);
            for trail in [&a, &b] {
                assert!(trail.stones.len() <= STONES && trail.clouds.len() <= CLOUDS);
                assert!(trail.clouds.iter().all(|c| now - c.born < c.lasts));
            }
        }
        assert!(b.clouds.iter().any(|c| c.lasts < 1.));
        assert!(b.clouds.iter().any(|c| c.lasts > 1.));
        for eye in [V3::RIGHT * 5., V3::RIGHT * -5.] {
            let clouds = a.together(Some(&b),eye,479. * guns_core::DT,&|_,_| 0.);
            assert_eq!(clouds.len(), a.clouds.len() + b.clouds.len());
            assert!(clouds.windows(2).all(|p| (p[0].at-eye).length_sq() >= (p[1].at-eye).length_sq()));
        }
        assert!(b.puffs(V3::ZERO, 8., &|_,_| 0.).is_empty());
    }
}

#[test]
fn the_belt_and_two_runners_leave_three_visible_cuts() {
    let mut trail=Trail::default();
    let mut car=Car::new(&guns_flight::car::makes::SNOWMOBILE,[0.,0.],0.,0.);
    car.vel=V3::FORWARD*8.;
    for i in 0..2 {
        for w in &mut car.wheels { w.at.z+=0.42; w.load=740.; }
        trail.raise(&car,[1.;4],f64::from(i)*0.05,0.,1.,V3::ZERO);
    }
    let marks=trail.lines(0.1).collect::<Vec<_>>();
    assert_eq!(marks.len(),3);
    assert_eq!(trail.lines.len(),4);
    assert!(marks[2].at.x.abs()<0.01 && marks[2].pose[0]>3.*marks[0].pose[0]);
}
