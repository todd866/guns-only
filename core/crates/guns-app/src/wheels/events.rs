//! Short, two-way activities embedded in the highway. Never claim the driver's controls.
use super::*;
use highway::SPINE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Speed,
    Slide,
    Jump,
}
use Kind::{Slide, Speed};

// Each anchor sits between two points on a drivable tour. The first
// four are offered in the atlas. The rest reward exploring the coast.
pub(super) const SITES: [(usize, Kind); 8] = [
    (3, Speed),
    (10, Slide),
    (16, Speed),
    (26, Slide),
    (6, Slide),
    (13, Speed),
    (20, Speed),
    (23, Slide),
];
pub(super) fn tour(i: usize) -> ([f64; 2], [f64; 2]) {
    let n = SITES[i].0;
    (SPINE[n - 1].0, SPINE[n + 1].0)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Site {
    pub at: [f64; 2],
    pub heading: f64,
    pub kind: Kind,
    line: [[f64; 2]; 15],
}

impl Site {
    fn offset(&self, p: V3) -> (f64, f64) {
        if self.kind == Slide {
            // Chainage and distance from the nearest section, with 25 m of
            // run-in at each end so the first and last crossings are distinct.
            let mut best = (f64::INFINITY, 0.);
            for (i, pair) in self.line.windows(2).enumerate() {
                let [[a, b], [x, z]] = [pair[0], pair[1]];
                let (dx, dz) = (x - a, z - b);
                let t =
                    (((p.x - a) * dx + (p.z - b) * dz) / (sq(dx) + sq(dz)).max(0.01)).clamp(0., 1.);
                let d = sq(p.x - a - t * dx) + sq(p.z - b - t * dz);
                if d < best.0 {
                    best = (d, 25. * (i as f64 + t - 7.));
                }
            }
            return (best.1, best.0.sqrt());
        }
        let (s, c) = sin_cos(self.heading);
        let (x, z) = (p.x - self.at[0], p.z - self.at[1]);
        (x * s + z * c, x * c - z * s)
    }
    // Preview the next medal only on an approach to a gate. Looking at
    // the centre of a drift zone misses both entries on a winding road.
    pub(super) fn approach(&self, at: [f64;2], vel: V3, best: u32) -> Option<u32> {
        let target = *self.targets().get(self.stars(best))?;
        let speed = vel.flat().length();
        if speed < 3. { return None; }
        let toward = |gate: [f64;2]| {
            let (x,z) = (gate[0]-at[0],gate[1]-at[1]);
            let ahead = (x*vel.x+z*vel.z)/speed;
            let across = (x*vel.z-z*vel.x)/speed;
            (0.0..260.).contains(&ahead) && across.abs() < 14.+ahead*0.22
        };
        let close = if self.kind == Speed { toward(self.at) } else {
            let (first,last)=(toward(self.line[1]),toward(self.line[13]));
            if !first && !last { return None; }
            let along = self.offset(v3(at[0],0.,at[1])).0;
            (along < -150. && first) || (along > 150. && last)
        };
        close.then_some(target)
    }

    fn targets(&self) -> [u32;3] {
        if self.kind == Speed {
            [40, 65, 90]
        } else {
            [5, 20, 40]
        }
    }

    pub fn stars(&self, score: u32) -> usize {
        self.targets().into_iter().filter(|&t| score >= t).count()
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Pass {
    id: usize,
    direction: f64,
    furthest: f64,
    slide: f64,
    crossed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Driver {
    previous: Option<V3>,
    pass: Option<Pass>,
    pub result: Option<(usize, u32, f64)>,
}

impl Driver {
    fn tick(
        &mut self,
        sites: &[Option<Site>; 8],
        car: Option<&Car>,
        time: f64,
    ) -> Option<(usize, u32)> {
        let Some(car) = car else {
            *self = Self::default();
            return None;
        };
        let pos = car.pos;
        let last = self.previous.replace(pos)?;
        if (pos - last).length_sq() > sq(2.) {
            self.pass = None;
            self.result = None;
            return None;
        }
        if self.result.is_some_and(|(_, _, until)| time >= until) {
            self.result = None;
        }
        for (id, site) in sites.iter().enumerate() {
            let Some(site) = site else { continue };
            if (pos.x - site.at[0]).abs().max((pos.z - site.at[1]).abs()) > 225. {
                continue;
            }
            let (along, across) = site.offset(pos);
            let (from, _) = site.offset(last);
            let speed = car.vel.flat().length();
            let grounded = car.wheels.iter().filter(|w| w.load > 0.).count() >= 2;
            if site.kind == Speed {
                // Cross the line in either direction. Parked wheels, reversing
                // and circling back over the sensor cannot farm a result.
                if across.abs() < 13.
                    && ((from < 0. && along >= 0.) || (from > 0. && along <= 0.))
                    && car.speed() > 4.
                    && grounded
                    && self.result.is_none()
                    && (along - from).abs() > speed * DT * 0.60
                {
                    let score = (speed * 2.236_936).round() as u32;
                    self.result = Some((id, score, time + 4.));
                    return Some((id, score));
                }
                continue;
            }
            if across.abs() > 22. || along.abs() > 170. {
                self.pass = None;
                continue;
            }
            // Start at either end. Only new progress counts, never the same
            // patch twice when a driver doubles back or spins in place.
            if from.abs() > 150. && along.abs() <= 150. && across.abs() < 13. {
                self.pass = Some(Pass {
                    id,
                    direction: -from.signum(),
                    furthest: -150.,
                    ..Default::default()
                });
            }
            let Some(run) = self.pass.as_mut().filter(|p| p.id == id) else {
                continue;
            };
            let progress = along * run.direction;
            if progress <= run.furthest {
                continue;
            }
            let gain = (progress - run.furthest).min(speed * DT);
            run.furthest = progress;
            if along.abs() < 8. && across.abs() < 18. {
                run.crossed = true;
            }
            let lateral = car.vel.dot(car.att.right()).abs();
            if grounded && car.speed() > 6. && lateral > speed * 0.15 && lateral < speed * 0.82 {
                run.slide += gain;
            }
            if progress >= 150. {
                let score = run.slide.round() as u32;
                let valid = run.crossed && across.abs() < 13. && score > 0;
                self.pass = None;
                if valid {
                    self.result = Some((id, score, time + 4.));
                    return Some((id, score));
                }
            }
        }
        None
    }

    pub fn live(&self) -> Option<(usize, u32)> {
        self.pass.map(|p| (p.id, p.slide.round() as u32))
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Events {
    pub stamps: super::stamps::Stamps,
    pub sites: [Option<Site>; 8],
    pub drivers: [Driver; 2],
    pub records: [u32; 8],
    pub times: [u32; 4],
}

impl Events {
    pub fn survey(&mut self, land: &dyn Land) {
        self.sites = SITES.map(|(n, kind)| {
            let pin = SPINE[n].0;
            // A lookout or parking spur may be closer to the landmark than
            // the route. Keep a run-up and run-out on the actual through road.
            let nav = super::navigation::Navigation::plan(
                &land.built()?.roads,
                SPINE[n - 1].0,
                SPINE[n + 1].0,
            )?;
            let edge = (nav.path.len() / 8).max(1);
            let j = (edge..nav.path.len() - edge).min_by_key(|&j| {
                let [x, z] = nav.path[j];
                ((sq(x - pin[0]) + sq(z - pin[1])) * 100.) as u64
            })?;
            // Prefer a sustained bend over a straight beside the namesake
            // landmark. Compare two long chords so a kink in one lane does
            // not win over a curve. Reject tight junctions and switchbacks.
            let j = if kind == Slide && edge >= 18 {
                (edge..nav.path.len() - edge)
                    .filter_map(|i| {
                        let [x, z] = nav.path[i];
                        let [a, b] = nav.path[i - 11];
                        let [u, v] = nav.path[i + 11];
                        let first = (sq(x - a) + sq(z - b)).sqrt();
                        let last = (sq(u - x) + sq(v - z)).sqrt();
                        if first < 85. || last < 85. {
                            return None;
                        }
                        let cos = ((x - a) * (u - x) + (z - b) * (v - z)) / (first * last);
                        if cos < 0.62 {
                            return None;
                        }
                        let distance = (sq(x - pin[0]) + sq(z - pin[1])).sqrt();
                        let rank = (1. - cos) / (1. + distance / 2400.);
                        Some((i, rank))
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(j, |p| p.0)
            } else {
                j
            };
            let [a, b] = nav.path[j - 1];
            let [x, z] = nav.path[j + 1];
            self.stamps.place(n,&nav.path[j..]);
            let mut line = [nav.path[j]; 15];
            if kind == Slide {
                for forward in [false, true] {
                    let mut i = j;
                    let mut distance = 0.;
                    for step in 1..=7 {
                        let target = step as f64 * 25.;
                        loop {
                            let next = if forward { i + 1 } else { i.checked_sub(1)? };
                            let [a, b] = nav.path[i];
                            let &[x, z] = nav.path.get(next)?;
                            let len = (sq(x - a) + sq(z - b)).sqrt();
                            if distance + len >= target {
                                let t = (target - distance) / len;
                                line[if forward { 7 + step } else { 7 - step }] =
                                    [a + t * (x - a), b + t * (z - b)];
                                break;
                            }
                            distance += len;
                            i = next;
                        }
                    }
                }
            }
            Some(Site {
                line,
                at: nav.path[j],
                heading: guns_core::math::atan2(x - a, z - b),
                kind,
            })
        });
    }
    pub fn markers(&self, eye: V3, land: &dyn Land, out: &mut Vec<Body>) {
        self.stamps.markers(eye,land,out);
        for site in self.sites.iter().flatten() {
            let [x, z] = site.at;
            if sq(x - eye.x) + sq(z - eye.z) > sq(420.) {
                continue;
            }
            let speed = site.kind == Speed;
            let tint = if speed {
                [1., 0.26, 0.015]
            } else {
                [0.015, 0.76, 0.59]
            };
            for &i in if speed {
                &[7usize][..]
            } else {
                &[1, 4, 7, 10, 13][..]
            } {
                let [x, z] = site.line[i];
                let [a, b] = site.line[i - 1];
                let [u, v] = site.line[i + 1];
                let heading = if speed {
                    site.heading
                } else {
                    guns_core::math::atan2(u - a, v - b)
                };
                let (s, c) = sin_cos(heading);
                let gate = speed || i == 1 || i == 13;
                for side in [-1., 1.] {
                    let (x, z) = (x + side * 8.5 * c, z - side * 8.5 * s);
                    let yaw = heading + if side > 0. { 0. } else { core::f64::consts::PI };
                    out.push(Body {
                        shape: Shape::StageFlag,
                        at: v3(x, land.height(x, z), z),
                        scale: if gate { 1. } else { 0.48 },
                        turn: Quat::from_heading_pitch_bank(yaw, 0., 0.),
                        pose: [0.; 4],
                        tint,
                        vel: V3::ZERO,
                    });
                }
            }
        }
    }
}

impl Wheels {
    /// A live drift sector, including the approach before the first slide.
    pub fn drift_metres(&self, pane: usize) -> Option<u32> {
        self.explore
            .events
            .drivers
            .get(pane)?
            .live()
            .map(|(_, m)| m)
    }

    pub(super) fn events_tick(&mut self) {
        let lead = !self.is_walking()
            && self.craft().is_none()
            && self.jet_for(0).is_none()
            && self.explore.sprint.is_none();
        let guest = self.jet_for(1).is_none() && self.explore.rival.is_none();
        let Some(world) = &mut self.world else { return };
        let cars_with_which = [
            lead.then_some((&self.car, self.which)),
            world
                .companion
                .as_ref()
                .filter(|c| guest && c.person().is_none())
                .map(|c| (&c.car, c.which)),
        ];
        let events = &mut self.explore.events;
        for (seat, (d, car)) in events.drivers.iter_mut().zip(cars_with_which).enumerate() {
            let car_only = car.map(|(c, _)| c);
            if let Some(c) = car_only && events.stamps.collect(seat, c, self.time) { world.save_dirty = true; }
            if let Some((i, score)) = d.tick(&events.sites, car_only, self.time)
                && score > events.records[i]
            {
                events.records[i] = score;
                world.save_dirty = true;
            }
        }
        let jump_steps = self.jumps.tick(cars_with_which, self.time);
        if jump_steps[0].record || jump_steps[1].record {
            world.save_dirty = true;
        }
        let wind = self.sky.wind();
        let snow0 = f64::from(u8::from(self.sky.snowy()));
        if lead {
            if jump_steps[0].took_off {
                self.trail.jump_puff(&self.car, self.time, snow0, wind, false);
            }
            if let Some(down) = jump_steps[0].landed_down {
                self.trail.jump_puff(&self.car, self.time, snow0, wind, true);
                let thump = (down * 0.45).clamp(0.8, 2.4);
                if self.knock.1 > 0.25 || thump > self.knock.0 {
                    self.knock = (thump, 0.0);
                }
            }
        }
        if let Some(c) = world.companion.as_mut().filter(|c| guest && c.person().is_none()) {
            if jump_steps[1].took_off {
                c.trail.jump_puff(&c.car, self.time, snow0, wind, false);
            }
            if let Some(down) = jump_steps[1].landed_down {
                c.trail.jump_puff(&c.car, self.time, snow0, wind, true);
                let thump = (down * 0.45).clamp(0.8, 2.4);
                if c.knock.1 > 0.25 || thump > c.knock.0 {
                    c.knock = (thump, 0.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_guest_crosses_while_lead_walks() {
        let mut w = Wheels::free_drive(&crate::Plain, None);
        w.add_second_player(&crate::Plain);
        w.get_out(&crate::Plain);
        assert!(w.is_walking());
        let c = w.companion().unwrap();
        let heading = c.car.att.forward().heading();
        let mut site = Site {
            at: [c.car.pos.x, c.car.pos.z],
            heading,
            kind: Speed,
            line: [[0.; 2]; 15],
        };
        for _ in 0..120 {
            w.tick(&crate::Plain, None, &[]);
        }
        let car = &mut w.world.as_mut().unwrap().companion.as_mut().unwrap().car;
        car.vel = car.att.forward() * 20.;
        site.at = [car.pos.x + car.vel.x * 0.025, car.pos.z + car.vel.z * 0.025];
        w.explore.events.sites[0] = Some(site);
        for _ in 0..10 {
            w.tick(&crate::Plain, None, &[]);
        }
        assert!(w.explore.events.drivers[0].result.is_none());
        assert!(w.explore.events.drivers[1].result.is_some());
        assert!(w.snapshot().roadside[0] >= 40);
    }

    #[test]
    fn events_two_way_grounded_personal_passes() {
        for dir in [1., -1.] {
            let mut sites = [None; 8];
            sites[0] = Some(Site {
                at: [0., 0.],
                heading: 0.,
                kind: Speed,
                line: std::array::from_fn(|i| [0., 25. * (i as f64 - 7.)]),
            });
            let gate = sites[0].unwrap();
            let vel = v3(0.,0.,dir*12.);
            let from = [0.,-dir*170.];
            assert_eq!(gate.approach(from,vel,40),Some(65));
            assert_eq!(gate.approach(from,vel,90),None);
            assert_eq!(gate.approach(from,-vel,0),None);
            assert_eq!(gate.approach([100.,from[1]],vel,0),None);
            let zone = Site {kind:Slide,..gate};
            assert_eq!(zone.approach(from,vel,5),Some(20));
            assert_eq!(zone.approach([0.,0.],vel,0),None);
            let mut car = Car::new(
                &RALLY,
                [0., 0.],
                if dir > 0. { 0. } else { std::f64::consts::PI },
                0.,
            );
            car.vel = v3(0., 0., dir * 24.);
            let mut driver = Driver::default();
            for wheel in &mut car.wheels {
                wheel.load = 500.;
            }
            car.pos.z = -dir * 0.08;
            assert_eq!(driver.tick(&sites, Some(&car), 0.), None);
            car.pos.z = dir * 0.08;
            assert_eq!(driver.tick(&sites, Some(&car), DT), Some((0, 54)));
            assert_eq!(driver.tick(&sites, None, 2.), None);
            assert!(driver.result.is_none());
            car.pos.z = -dir * 10.;
            driver.tick(&sites, Some(&car), 3.);
            car.pos.z = dir * 10.;
            assert_eq!(driver.tick(&sites, Some(&car), 4.), None);
            sites[0].as_mut().unwrap().kind = Slide;
            car.vel.x = 6.;
            for j in -1510..=1500 {
                car.pos.z = dir * (j as f64) * 0.1;
                let score = driver.tick(&sites, Some(&car), 5. + (j + 1510) as f64 * DT);
                if j == 1500 {
                    assert_eq!(score, Some((0, 300)));
                } else {
                    assert!(score.is_none());
                }
            }
        }
    }
}
