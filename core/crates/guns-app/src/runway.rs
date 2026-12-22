//! The runway: finding it, following the glide path down to it, judging the touchdown, and rolling out.
//!
//! The limits and the braking come from the browser game, with one fault put right. There a light jet was
//! destroyed for touching down at exactly the speed its own guidance asked for. Here speed is judged
//! against the jet's own approach speed.

use guns_core::frame::ApproachFrame;
use guns_core::math::{G0, TAU, asin, cos, exp, remainder, sin, sq, tan};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3};
use guns_flight::{Jet, Power, Stick, f22, steady_wind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runway {
    /// Middle of the end that is landed over.
    pub threshold: V3,
    pub heading: f64,
    pub length: f64,
    pub width: f64,
}

/// A place in runway terms: metres past the threshold and right of the centre line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub along: f64,
    pub cross: f64,
}

impl Runway {
    pub fn forward(&self) -> V3 {
        V3::from_heading(self.heading, 0.0)
    }
    pub fn right(&self) -> V3 {
        V3::UP.cross(self.forward())
    }
    pub fn place(&self, p: V3) -> Place {
        let from = p - self.threshold;
        Place { along: from.dot(self.forward()), cross: from.dot(self.right()) }
    }
    pub fn point(&self, along: f64, cross: f64) -> V3 {
        self.threshold + self.forward() * along + self.right() * cross
    }
    fn paved(&self, at: Place) -> bool {
        (0.0..=self.length).contains(&at.along) && at.cross.abs() <= self.width * 0.5
    }
    /// How far a heading lies right of the runway's, -PI..PI.
    pub fn off_heading(&self, heading: f64) -> f64 {
        remainder(heading - self.heading, TAU)
    }
}

/// Metres past the threshold where the wheels should touch.
pub const AIM: f64 = 300.0;
const GLIDE: f64 = 3.0;

/// From the middle of the jet to its wheels, from the model: down, and back to the main ones.
const WHEELS_DOWN: f64 = 1.98;
const WHEELS_BACK: f64 = 0.82;

/// Height of the jet's middle over the ground when its main wheels touch, nose up by `pitch`.
pub fn standing(pitch: f64) -> f64 {
    WHEELS_DOWN * cos(pitch) + WHEELS_BACK * sin(pitch)
}

fn pitch_of(jet: &Jet) -> f64 {
    asin(jet.att.forward().y)
}

/// Height of the main wheels over ground that is `ground` metres up.
pub fn wheels_over(jet: &Jet, ground: f64) -> f64 {
    jet.pos.y - ground - standing(pitch_of(jet))
}

/// What to fly to reach the runway. Nothing unless the jet is coming in to land with its wheels down.
pub fn approach(jet: &Jet, runway: &Runway) -> ApproachFrame {
    let at = runway.place(jet.pos);
    let to_go = AIM - at.along;
    let height = wheels_over(jet, runway.threshold.y);
    let coming = runway.off_heading(jet.vel.heading()).abs() < deg(60.0);
    let near = (-1_500.0..14_000.0).contains(&to_go) && at.cross.abs() < 400.0 + 0.4 * to_go.max(0.0) && height < 1_500.0;
    let aim = runway.point(AIM.max(at.along + 650.0), 0.0);
    ApproachFrame {
        active: jet.gear.down && coming && near,
        threshold: runway.threshold,
        heading: runway.heading,
        steer: (aim - jet.pos).flat().unit(),
        distance: to_go,
        lateral: at.cross,
        vertical: height - to_go.max(0.0) * tan(deg(GLIDE)),
        fast: jet.cas() - jet.approach_speed(),
        flare: to_go < FLARE_FROM * jet.tas() || height < FLARE_BELOW,
        grade: None,
    }
}

/// Where the nose comes up to break the descent: seconds before the aim, or metres above the ground.
const FLARE_FROM: f64 = 3.2;
const FLARE_BELOW: f64 = 9.0;
/// Sink at the wheels, m/s, with no help from the player and with a full pull.
const FIRM: f64 = 2.3;
const SOFT: f64 = 1.0;
/// How much faster it may sink for each metre of height, 1/s.
const EASE: f64 = 0.32;

/// Fly the approach: down the glide path, along the centre line, and gently onto the wheels. `lean` and
/// `climb` are the player's own wishes on top, -1..1.
pub fn fly_approach(jet: &Jet, a: &ApproachFrame, lean: f64, climb: f64) -> Stick {
    let height = a.vertical + a.distance.max(0.0) * tan(deg(GLIDE));
    // `round_out` is the extra G it takes for the sink to die away as the ground comes up.
    let (path, round_out) = if a.flare {
        // Sink more slowly the nearer the ground is, and never quite stop. In metres a second, not degrees,
        // so that a heavy jet, which has to come in faster, lands no harder. Left to itself this is safe and
        // firm; a pull makes it soft.
        let sink = (FIRM - (FIRM - SOFT) * climb.max(0.0) + EASE * height.max(0.0)).min(jet.tas() * sin(deg(GLIDE + 0.5)));
        (-asin(sink / jet.tas()), EASE * (-jet.vel.y).max(0.0) / G0)
    } else {
        (-deg(GLIDE) - (a.vertical / 250.0).clamp(-0.08, 0.08) + climb * deg(4.0), 0.0)
    };
    let now = jet.vel.elevation();
    let turn = remainder(a.steer.heading() - jet.vel.heading(), TAU);
    // Close to the ground the wings stay nearly level.
    let most = if a.flare { deg(5.0) } else { deg(30.0) };
    let bank = (1.6 * turn).clamp(-most, most) + lean * deg(if a.flare { 5.0 } else { 25.0 });
    let g = (cos(now) + round_out + jet.tas() / G0 * 0.9 * (path - now)) / cos(jet.lift_bank()).max(0.3);
    Stick {
        g: Some(g.clamp(0.2, 2.5)),
        roll: crate::safety::roll_to(jet, bank).clamp(-0.4, 0.4),
        power: approach_power(jet, a),
        ..Default::default()
    }
}

/// Hold the approach speed, and let it go in the flare.
pub fn approach_power(jet: &Jet, a: &ApproachFrame) -> Power {
    if a.flare { Power::Lever(0.0) } else { Power::Speed(jet.approach_speed()) }
}

/// What was wrong with a landing. All but the last lose the jet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    TooHard,
    TooFast,
    Sideways,
    NotLevel,
    NoseWrong,
    /// Beside it, short of it, or off the end.
    OffTheRunway,
    /// Between a firm landing and a broken one: the jet lives, and scores nothing.
    Heavy,
}

impl Fault {
    pub fn fatal(self) -> bool {
        self != Fault::Heavy
    }
    pub fn words(self) -> &'static str {
        match self {
            Fault::TooHard => "TOO HARD",
            Fault::TooFast => "TOO FAST",
            Fault::Sideways => "GOING SIDEWAYS",
            Fault::NotLevel => "WINGS NOT LEVEL",
            Fault::NoseWrong => "NOSE TOO HIGH OR LOW",
            Fault::OffTheRunway => "OFF THE RUNWAY",
            Fault::Heavy => "HEAVY LANDING",
        }
    }
}

/// How the wheels met the runway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touchdown {
    /// Metres a second, downward.
    pub sink: f64,
    pub place: Place,
    pub fault: Option<Fault>,
}

impl Touchdown {
    pub fn judge(jet: &Jet, runway: &Runway) -> Option<Touchdown> {
        let place = runway.place(jet.pos);
        if !jet.gear_locked() || !runway.paved(place) {
            return None;
        }
        let sink = (-jet.vel.y).max(0.0);
        let (_, pitch, bank) = jet.att.heading_pitch_bank();
        let fault = if sink > 6.0 {
            Some(Fault::TooHard)
        } else if jet.cas() > 1.4 * jet.approach_speed() {
            Some(Fault::TooFast)
        } else if jet.vel.dot(runway.right()).abs() > 7.0 || runway.off_heading(jet.att.forward().heading()).abs() > deg(12.0) {
            Some(Fault::Sideways)
        } else if bank.abs() > deg(15.0) {
            Some(Fault::NotLevel)
        } else if !(deg(-5.0)..=deg(20.0)).contains(&pitch) {
            Some(Fault::NoseWrong)
        } else {
            (sink > 4.0).then_some(Fault::Heavy)
        };
        Some(Touchdown { sink, place, fault })
    }

    pub fn grade(&self) -> u32 {
        if self.fault.is_some() {
            return 0;
        }
        let whole = |x: f64| x.max(0.0) as u32;
        let outside = (250.0 - self.place.along).max(self.place.along - 600.0);
        grade(whole(self.sink * 100.0), whole(self.place.cross.abs() * 100.0), whole(outside))
    }
}

/// 0..100 from the sink in cm/s, centimetres off the centre line, and metres outside the touchdown zone.
/// `spec/sortie-rules/SortieRules.lean` proves that it stays in range, that a softer, straighter or better
/// placed landing never scores less, and that full marks can be had.
fn grade(sink: u32, cross: u32, wide: u32) -> u32 {
    60 * 400u32.saturating_sub(sink).min(250) / 250 + (20 - cross.saturating_sub(200).min(1600) / 80) + (20 - wide.min(300) / 15)
}

/// The jet on its wheels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rollout {
    pub touchdown: Touchdown,
    /// Along the nose, over the ground, and to the right of it.
    speed: f64,
    sideways: f64,
    heading: f64,
    pitch: f64,
    bank: f64,
    pub seconds: f64,
    pub stopped: bool,
}

/// What came of one tick on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rolling {
    On,
    Stopped,
    Airborne,
    OffTheRunway,
}

/// Power above this is for leaving, not for slowing down.
const GO: f64 = 0.6;

impl Rollout {
    pub fn new(jet: &Jet, touchdown: Touchdown) -> Rollout {
        let (heading, pitch, bank) = jet.att.heading_pitch_bank();
        let nose = V3::from_heading(heading, 0.0);
        let (speed, sideways) = (jet.vel.dot(nose), jet.vel.dot(V3::UP.cross(nose)));
        Rollout { touchdown, speed, sideways, heading, pitch, bank, seconds: 0.0, stopped: false }
    }

    /// The grade, once it is sure. From a touchdown in the first part of the runway the jet always stops
    /// with the power off, so nobody has to wait for it to.
    pub fn grade(&self, runway: &Runway, lever: f64) -> Option<u32> {
        let sure = self.seconds > 3.0 && lever < 0.1 && self.touchdown.place.along < 0.58 * runway.length;
        (self.stopped || sure).then(|| self.touchdown.grade())
    }

    /// `ground` is the height under the wheels.
    pub fn step(&mut self, jet: &mut Jet, stick: &Stick, lever: f64, runway: &Runway, ground: f64) -> Rolling {
        self.seconds += DT;
        jet.run_engines(lever);
        // Brakes come on by themselves at idle, as in the browser game.
        let brakes = ((0.22 - lever) / 0.22).clamp(0.0, 1.0);
        let push = jet.thrust * cos(self.pitch) / jet.mass;
        let drag = 0.22 + 0.00022 * sq(self.speed) + 3.4 * brakes;
        self.speed = (self.speed + (push - drag) * DT).max(0.0);
        self.sideways *= exp(-1.8 * DT);

        let was_stopped = self.stopped;
        self.stopped = self.speed < 1.0 && lever < GO;
        if self.stopped {
            (self.speed, self.sideways) = (0.0, 0.0);
        }

        // Pedals or stick steer the nose wheel, less the faster it goes. Left alone it finds the middle.
        let at = runway.place(jet.pos);
        let wish = (stick.yaw + stick.roll).clamp(-1.0, 1.0);
        // The tyres hold about a third of a G.
        let most = (3.5 / self.speed.max(5.0)).min(0.35);
        let turn = if wish.abs() > 0.02 {
            0.7 * wish * most
        } else {
            let wanted = (-0.008 * at.cross).clamp(-0.05, 0.05);
            (1.2 * (wanted - runway.off_heading(self.heading))).clamp(-most, most)
        };
        if self.speed > 0.0 {
            self.heading += turn * DT;
        }

        // The nose comes down by itself, or up with the stick once there is air enough to lift it.
        let flying_speed = jet.cas() > 0.8 * jet.approach_speed();
        let nose = if flying_speed && lever > GO { stick.pitch.max(0.0) * deg(14.0) } else { 0.0 };
        self.pitch += (nose - self.pitch).clamp(-deg(4.0) * DT, deg(7.0) * DT);
        self.bank *= exp(-6.0 * DT);

        let along = V3::from_heading(self.heading, 0.0);
        jet.vel = along * self.speed + V3::UP.cross(along) * self.sideways;
        jet.pos += jet.vel * DT;
        jet.pos.y = ground + standing(self.pitch);
        jet.att = Quat::from_heading_pitch_bank(self.heading, self.pitch, self.bank);
        jet.settle(steady_wind(jet.pos));

        let at = runway.place(jet.pos);
        if !runway.paved(at) && self.speed > 0.0 {
            return Rolling::OffTheRunway;
        }
        let lift = jet.dynamic_pressure() * f22::WING_AREA * jet.law.cl(self.pitch, 0.0) + jet.thrust * sin(self.pitch);
        if lever > GO && stick.pitch > 0.05 && lift > jet.mass * G0 {
            return Rolling::Airborne;
        }
        if self.stopped && !was_stopped { Rolling::Stopped } else { Rolling::On }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_marks_are_for_a_soft_straight_landing_in_the_zone() {
        assert_eq!(grade(150, 200, 0), 100);
        assert_eq!(grade(400, 0, 0), 40);
        assert_eq!(grade(600, 3000, 900), 0);
        // Softer, straighter and nearer never cost anything.
        for s in (0..700).step_by(7) {
            for c in (0..2500).step_by(50) {
                assert!(grade(s, c, 40) >= grade(s + 7, c, 40) && grade(s, c, 40) >= grade(s, c + 50, 40));
            }
        }
    }

    #[test]
    fn right_of_the_runway_is_right() {
        let r = Runway { threshold: V3::ZERO, heading: deg(340.0), length: 2800.0, width: 45.0 };
        let p = r.place(r.point(500.0, 12.0));
        assert!((p.along - 500.0).abs() < 1e-9 && (p.cross - 12.0).abs() < 1e-9);
        // Landing a little west of north, right is east.
        assert!(r.right().x > 0.9);
    }
}
