//! One loose road against the clock, by yourself, in a car that slides. Somebody reads out the bends; off the road puts you back on
//! it; the best run is kept, and drives beside you the next time.
//!
//! Everything about the road is in [`crate::course`]. What is here is the car and what each kind of hand does with it.

mod boards;
pub mod guest;
pub mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod racer;

use std::sync::Arc;

use crate::course::bends::{Caller, Note};
use crate::course::page::{Choice, Finish};
use crate::course::tape::{Reel, Tape};
use crate::course::{self, Course};
use crate::hands::Order;
use crate::land::Land;
use guns_core::{DT, Device, DeviceInput, Frame, Quat, V3, button, key, v3};
use guns_render::Camera;
use guns_render::guns_life::{Body, Puff, Shape};
use hands::Hands;
pub use racer::{Event, Racer, Stage};
pub use racer::CARE;

/// Seconds from sitting down to "go".
pub const READY: f64 = 3.5;

/// What happened, for the ear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Three, two, one.
    Count,
    Go,
    Gate,
    PutBack,
    Finish { best: bool },
}

pub struct Rally {
    /// The second local time trial shares the course and the start signal, never the inputs or tape.
    pub rival: Option<Box<Rally>>,
    pub stage: Arc<Stage>,
    pub own: Racer,
    pub hands: Hands,
    pub device: Device,
    /// Seconds until he may go. It has begun when there are none.
    pub waits: f64,
    /// Seconds since he sat down.
    pub time: f64,
    tape: Tape,
    ghost: Option<Ghost>,
    pub caller: Caller,
    /// The shortest that it has taken, and when each gate was passed in that.
    pub best: Option<f64>,
    pub finish: Option<Finish>,
    pub inside: bool,
    heard: Vec<Heard>,
    /// Fastest replay for this road and car, independent of earlier records.
    kept: Option<Tape>,
    cut: bool,
}

struct Ghost {
    racer: Racer,
    reel: Reel,
}

fn projected_edge(off: f64, drift: f64) -> f64 {
    let stop = drift * drift.abs() / (2. * CARE.sideways);
    off.abs().max((off + 0.55 * drift + stop).abs())
}

// Begin easing off as the outside tyre leaves the road or the body
// slides more than about 12 degrees. A slow launch still needs power.
fn recovery(off: f64, half: f64, speed: f64, side: f64, yaw: f64) -> (f64, f64) {
    use guns_core::math::smoothstep;
    let edge = if half > 0. { smoothstep(off.abs(), half-0.75, half+0.5) } else { 0. };
    let slip = smoothstep(side.abs()/speed.abs().max(5.), 0.22, 0.52);
    // In a settled turn speed times yaw rate is lateral acceleration.
    // When that demand runs past the gravel budget, wait for the nose
    // to settle before giving the tyres more work.
    let turn = smoothstep((speed*yaw).abs(), 6., 10.);
    let load = slip.max(turn);
    // Beyond the edge, a cambered shoulder can carry the whole car
    // away with very little slip. Leave some grip to climb back, while
    // giving a slow car the full launch demand on a steep bank.
    let bank = if half > 0. {
        smoothstep(off.abs()-half,0.,0.8) * smoothstep(speed,3.,6.)
    } else { 0. };
    (edge.max(load), load.max(0.65*bank))
}

impl Rally {
    /// Nothing while the land has no roads yet.
    pub fn new(land: &dyn Land) -> Option<Rally> {
        Some(Self::on_stage(Self::survey(land)?, land))
    }

    pub(crate) fn survey(land: &dyn Land) -> Option<Arc<Stage>> {
        let course = Course::lay(&course::find("hatcher-pass")?, land).ok()?;
        Some(Arc::new(Stage::new(course, land)))
    }

    pub fn on(course: Course, land: &dyn Land) -> Rally {
        Self::on_stage(Arc::new(Stage::new(course, land)), land)
    }

    // Notes, roadside boards and arch footings are identical for both
    // drivers. Keep them across restarts, but reset each racer independently.
    pub(crate) fn on_stage(stage: Arc<Stage>, land: &dyn Land) -> Rally {
        let own = Racer::new(&stage, land);
        Rally { rival: None, own, stage, hands: Hands::default(), device: Device::None, waits: READY, time: 0.0, tape: Tape::default(), ghost: None, caller: Caller::default(), best: None, finish: None, inside: false, heard: Vec::new(), kept: None, cut: true }
    }

    /// A lifetime record and the fastest run that can still be replayed.
    pub fn against(mut self, best: Option<f64>, tape: Option<Tape>, land: &dyn Land) -> Rally {
        self.best = best;
        let gates = self.stage.course.gates.len();
        self.ghost = tape.filter(|t| t.splits.len() == gates && t.splits.first().is_some_and(|&n| n > 0)
            && t.splits.last() == Some(&t.ticks()) && t.splits.windows(2).all(|w| w[0] < w[1]))
            .map(|tape| Ghost { racer: Racer::new(&self.stage, land), reel: Reel::new(tape) });
        self
    }
    pub fn paired(mut self, land: &dyn Land) -> Rally {
        self.join(land);
        self
    }

    /// Join on the same red lights or get a fresh countdown if the leader is already away.
    pub(crate) fn join(&mut self, land: &dyn Land) {
        if self.rival.is_some() { return; }
        let mut other = Self::on_stage(Arc::clone(&self.stage), land);
        if self.waits > 0. { other.waits = self.waits; }
        self.rival = Some(Box::new(other));
        self.ghost = None;
        self.cut = true;
    }

    pub fn again(self, best: Option<f64>, tape: Option<Tape>, land: &dyn Land) -> Rally {
        if let Some(other) = self.rival {
            let mut race = Self::on_stage(self.stage, land).paired(land);
            race.inside = self.inside;
            race.rival.as_mut().unwrap().inside = other.inside;
            return race;
        }
        let new = Rally { hands: self.hands, device: self.device, inside: self.inside, ..Self::on_stage(self.stage, land) };
        // Whoever goes again knows what is coming.
        Rally { waits: READY - 1.0, ..new }.against(best, tape, land)
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput, wide: f32, dt: f64) -> Vec<Order> {
        if input.device != 0 {
            self.device = Device::from_u32(input.device);
        }
        if let Some(finish) = &mut self.finish {
            return match finish.read(input, wide, dt) {
                Some(Choice::Again) => vec![Order::Restart],
                Some(Choice::Menu) => vec![Order::Pause],
                None => Vec::new(),
            };
        }
        let corner = self.device == Device::Touch && input.pressed & button::A != 0 && input.touch[0] < -0.72 && input.touch[1] > 0.70;
        if corner || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if input.keys_pressed & key::R != 0 {
            return vec![Order::Restart];
        }
        self.hands.read(input);
        if self.device == Device::Pad && input.pressed & (button::R3 | button::UP) != 0 || input.keys_pressed & key::C != 0 {
            return vec![Order::ChangeView];
        }
        Vec::new()
    }
    pub(crate) fn begin_frame(&mut self) {
        self.hands.begin_frame();
        if let Some(other) = &mut self.rival { other.begin_frame(); }
    }

    pub fn rest(&mut self) {
        self.hands.rest();
        if let Some(other) = &mut self.rival { other.rest(); }
    }

    /// How fast somebody careful would go here, m/s, and never very fast.
    fn fair(&self) -> f64 {
        const MOST: f64 = 24.0;
        CARE.fastest(&self.stage.course.line, self.own.along, self.own.wheels.car.speed()).min(MOST)
    }

    pub fn tick(&mut self, land: &dyn Land) {
        if let Some(other) = &mut self.rival {
            other.tick(land);
            for cue in other.heard.drain(..) {
                match cue {
                    Heard::Count | Heard::Go if self.waits > 0. => {}
                    Heard::Finish { .. } => self.heard.push(Heard::Finish { best: false }),
                    _ => self.heard.push(cue),
                }
            }
            other.kept = None;
        }
        self.time += DT;
        if self.waits > 0.0 {
            let was = self.waits.ceil();
            self.waits -= DT;
            if self.waits <= 0.0 {
                self.heard.push(Heard::Go);
            } else if self.waits.ceil() < was {
                self.heard.push(Heard::Count);
            }
            return;
        }
        let over = self.own.run.is_over();
        let car = &self.own.wheels.car;
        let mut fair = self.fair();
        let load = if self.hands.digital() || self.device == Device::Touch {
            let half = self.stage.course.line.wide(self.own.along)*0.5;
            recovery(self.own.off,half,car.speed(),car.vel.dot(car.att.right()),car.spin.dot(car.att.up())).1
        } else if self.hands.is_paced() {
            // The remote drives the throttle. Reserve grip for steering back
            // onto the road, even if a boost was pressed on the straight.
            let half = self.stage.course.line.wide(self.own.along)*0.5;
            let side = car.vel.dot(car.att.right());
            // Look through the throttle response and the next steering
            // stroke. A car can leave the road while tracking straight
            // relative to its own nose. Measure drift in the road frame.
            let (s,c) = guns_core::math::sin_cos(self.stage.course.line.at(self.own.along).1);
            let drift = car.vel.x*c-car.vel.z*s;
            let off = self.own.off;
            // A tyre moving outwards needs room to arrest its lateral
            // speed as well as time for the driver to unwind the wheel.
            let ahead = projected_edge(off, drift);
            let (risk, demand) = recovery(ahead, half, car.speed(), side, car.spin.dot(car.att.up()));
            // A projected crossing calls for a lift. Save the slowest
            // recovery pace for a tyre already over the edge or a slide.
            if risk > 0. {
                self.hands.full = 0.;
                let actual = recovery(off,half,car.speed(),side,car.spin.dot(car.att.up())).0;
                fair -= risk * (fair - (12.-3.*actual)).max(0.);
            }
            demand
        } else { 0. };
        if over { self.hands.rest(); }
        let held = self.hands.driving(car, fair, load);
        if !over {
            self.tape.push(held);
        }
        let event = self.own.tick(held, &self.stage, land);
        if let Some(ghost) = &mut self.ghost {
            let held = ghost.reel.next().unwrap_or_default();
            ghost.racer.tick(held, &self.stage, land);
            // It goes as it went, or it does not go at all: a tape from before the car or the road was changed.
            let (now, then) = (&ghost.racer.run.splits, &ghost.reel.tape.splits);
            // Reject a missed gate on its recorded tick, even if the
            // replay never reaches it. A completed ghost can coast.
            if now.last().is_some_and(|t| then.get(now.len() - 1) != Some(t))
                || then.get(now.len()).is_some_and(|&due| ghost.racer.run.ticks() >= due) {
                self.ghost = None;
            }
        }
        self.caller.follow(&self.stage.notes, &CARE, self.own.along, self.own.wheels.car.speed());
        match event {
            Some(Event::Gate) => self.heard.push(Heard::Gate),
            Some(Event::PutBack) => {
                self.heard.push(Heard::PutBack);
                self.cut = true;
            }
            Some(Event::Finish) => {
                let seconds = self.own.run.clock();
                let best = self.best.is_none_or(|b| seconds < b);
                self.finish = Some(Finish::new(seconds, self.best));
                if best { self.best = Some(seconds); }
                if self.ghost.as_ref().is_none_or(|g| self.tape.ticks() < g.reel.tape.ticks()) {
                    self.tape.splits.clone_from(&self.own.run.splits);
                    self.kept = Some(std::mem::take(&mut self.tape)).filter(|t| !t.is_too_long());
                }
                self.heard.push(Heard::Finish { best });
            }
            None => {}
        }
    }

    pub fn take_heard(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.heard)
    }
    pub fn take_best(&mut self) -> Option<Tape> {
        self.kept.take()
    }
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// Difference from the compatible replay at the latest gate.
    pub fn against_best(&self) -> Option<f64> {
        let mine = &self.own.run.splits;
        let then = self.ghost.as_ref()?.reel.tape.splits.get(mine.len().checked_sub(1)?)?;
        Some((f64::from(*mine.last()?) - f64::from(*then)) * DT)
    }
    pub fn ghost(&self) -> Option<&Racer> {
        self.ghost.as_ref().map(|g| &g.racer)
    }
    /// What is being read out.
    pub fn notes(&self) -> &[Note] {
        if self.own.run.is_over() { &[] } else { self.caller.up(&self.stage.notes) }
    }

    // Follow the next stretch of road rather than the steering rack.
    // In a slide the front tyres can point away from the exit.
    fn bend(&self, manual: bool) -> f64 {
        use guns_core::math::{atan2, smoothstep, wrap_pi};
        use guns_core::units::{deg,to_deg};
        let car = &self.own.wheels.car;
        let speed = car.speed();
        if !self.inside || speed <= 3. || self.waits > 0. || self.finish.is_some() { return 0.; }
        let line = &self.stage.course.line;
        let here = self.own.along;
        // Keep the exit in sight as speed falls through a hairpin. A
        // centreline chord can look into the bank when the car cuts
        // inside, so sight from the car to the surveyed road ahead.
        let reach = (12. + 0.48*speed).clamp(18.,26.).min(line.length()-here);
        if reach < 1. { return 0.; }
        let ([u,v],_) = line.at(here+reach);
        let angle = to_deg(wrap_pi(atan2(u-car.pos.x,v-car.pos.z)-car.att.forward().heading()));
        // Ignore small corrections on the straight and ease out
        // when stopped, off the course or facing back up the stage.
        let trust = smoothstep(angle.abs(),1.5,5.) * smoothstep(speed,3.,6.) * smoothstep(reach,1.,8.)
            * smoothstep(angle.abs(),90.,48.) * smoothstep(self.own.off.abs(),9.,3.);
        deg(hands::glance(0.78*angle,manual)*trust)
    }

    pub fn follow(&mut self, blend: f64, dt: f64) {
        if let Some(other) = &mut self.rival {
            other.follow(blend, dt);
            self.cut |= other.take_cut();
        }
        self.own.wheels.inside = self.inside;
        let look = self.hands.wheel.look;
        let bend = self.bend(look != [0.;2]);
        self.own.wheels.follow_stage(blend,dt,look,bend);
        if let Some(ghost) = &mut self.ghost {
            ghost.racer.wheels.follow(blend, dt);
        }
    }
    pub fn camera(&self, land: &dyn Land) -> Camera {
        self.own.wheels.camera(land)
    }
    pub fn frame(&self) -> Frame {
        let mut frame = self.own.wheels.frame();
        frame.time = self.time;
        frame
    }
    pub fn rumble(&self) -> [f32; 2] {
        self.own.wheels.rumble()
    }
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        self.own.wheels.puffs(eye, land)
    }

    /// Live cars leave their own tracks. A replay never raises dust.
    pub fn shared_road(&self, other: &Self, camera: Camera, land: &dyn Land) -> (Vec<Body>,Vec<Puff>) {
        let mut bodies = self.bodies();
        let clouds = self.own.wheels.stage_trails(&other.own.wheels,camera,land,&mut bodies);
        (bodies,clouds)
    }

    pub fn bodies(&self) -> Vec<Body> {
        let mut all = self.own.wheels.bodies();
        const GREEN: [f32; 3] = [0.02, 0.24, 0.07];
        const RED: [f32; 3] = [0.42, 0.030, 0.018];
        for (([x, y, z], heading), tint) in self.stage.arches().into_iter().zip([GREEN, RED]) {
            all.push(Body { shape: Shape::StageArch, at: v3(x, y, z), turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0), scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO });
        }
        let car = self.own.wheels.car.pos;
        all.extend(self.stage.boards.iter().filter(|b| (b.at-car).length_sq() < 260.*260.).copied());
        all
    }
}

#[cfg(test)]
mod tests {
    use super::{hands::{Hands, pedals}, recovery};
    use guns_core::{Device, DeviceInput, button};

    #[test]
    fn paced_car_keeps_traction_to_return_from_either_bank() {
        for side in [-1.,1.] {
            let (_,bank) = recovery(side*4.2,3.4,8.,0.,0.);
            let (_,launch) = recovery(side*4.2,3.4,2.,0.,0.);
            assert!((0.64..0.66).contains(&bank));
            assert_eq!(launch,0.);
        }
    }

    #[test]
    fn a_slide_releases_power_but_keeps_the_brake_and_steering() {
        for sign in [-1.,1.] {
            let mut hands = Hands::default();
            let mut input = DeviceInput { device: Device::Remote as u32, left:[0.4*sign as f32,0.], ..Default::default() };
            hands.read(&input);
            let speed = 6.4;
            // Isolate lateral slip and yaw from the same hairpin approach.
            for (side, yaw) in [(3.49,0.),(0.,1.67)] {
                let (_,load) = recovery(0.,3.4,speed,sign*side,sign*yaw);
                let p = pedals(hands.under_load(speed,9.,load));
                assert!((0.15..0.21).contains(&p.go) && p.steer*sign>0. && !p.handbrake);
            }
            let (_,straight) = recovery(3.4,3.4,speed,0.,0.);
            assert!(pedals(hands.under_load(speed,9.,straight)).go>0.75);
            input.buttons = button::PLAY_PAUSE;
            hands.read(&input);
            assert!(pedals(hands.under_load(speed,9.,1.)).go < -0.95);
        }
    }
}
