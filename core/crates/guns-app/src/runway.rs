//! The runway: following the glide path down to it, judging the touchdown, and rolling along it.
//!
//! The limits come from the browser game, with one fault put right. There a jet with 5,000 lb of fuel or
//! less was destroyed for touching down at exactly the speed its own guidance asked for. Here speed is
//! judged against what the jet weighs, and slow is never fatal: a jet too slow to fly sinks, and it is the
//! sink that breaks it.

use crate::circuit::Guide;
use guns_core::frame::{ApproachFrame, Leg};
use guns_core::math::{G0, PI, TAU, asin, atan2, cos, exp, remainder, sin, tan, wrap_tau};
use guns_core::units::{FT, deg, to_deg};
use guns_core::{DT, Quat, V3};
use guns_flight::{Jet, Power, Stick, steady_wind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runway {
    /// Middle of the end that is landed over.
    pub threshold: V3,
    pub heading: f64,
    pub length: f64,
    pub width: f64,
    /// Which way the circuit turns, and its height above the runway.
    pub break_left: bool,
    pub circuit: f64,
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
    /// The same tarmac used the other way, with the circuit kept on the same side of it.
    pub fn other_end(&self) -> Runway {
        Runway {
            threshold: self.point(self.length, 0.0),
            heading: wrap_tau(self.heading + PI),
            break_left: !self.break_left,
            ..*self
        }
    }
    fn paved(&self, at: Place) -> bool {
        (0.0..=self.length).contains(&at.along) && at.cross.abs() <= self.width * 0.5
    }
    /// Close enough that the jet must have been meant for it.
    pub fn beside(&self, at: Place) -> bool {
        (-1_500.0..self.length + 500.0).contains(&at.along) && at.cross.abs() < 300.0
    }
    /// How far a heading lies right of the runway's, -PI..PI.
    pub fn off_heading(&self, heading: f64) -> f64 {
        remainder(heading - self.heading, TAU)
    }
}

/// Metres past the threshold that the glide path leads to. The flare carries the jet on a little, to touch
/// inside the first 1,500 feet, as F-22 rules ask.
pub const AIM: f64 = 180.0;
/// Degrees. The F-22's rule is wings level a mile out at 250 feet, which is this.
pub const GLIDE: f64 = 2.5;
/// Sink that breaks the jet, m/s.
pub const BREAKS: f64 = 6.0;
const ZONE: (f64, f64) = (100.0, 1_500.0 * FT);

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
    let pitch = pitch_of(jet);
    let stands = jet.worn.map_or_else(|| standing(pitch), |w| w.stands[0] * cos(pitch) + w.stands[1] * sin(pitch));
    jet.pos.y - ground - stands
}

/// Metres short of the runway that an airfield keeps clear of trees and buildings.
const CLEARED: f64 = 350.0;

/// Whether the jet is nearly there, and the way it is going now ends on the runway, gently enough for the
/// wheels.
pub fn landing(jet: &Jet, runway: &Runway) -> bool {
    let (at, sink) = (runway.place(jet.pos), -jet.vel.y);
    let seconds = wheels_over(jet, runway.threshold.y).max(0.0) / sink.max(0.1);
    let meets = at.along + jet.vel.dot(runway.forward()) * seconds;
    sink < BREAKS && (-CLEARED..runway.length).contains(&at.along) && meets > 0.0 && at.cross.abs() < runway.width
}

/// How to reach the runway, for a jet that is coming in to land with its wheels down.
pub fn approach(jet: &Jet, runway: &Runway) -> ApproachFrame {
    let at = runway.place(jet.pos);
    let mut out = along_final(jet, runway);
    let coming = runway.off_heading(jet.vel.heading()).abs() < deg(60.0);
    let near = (-1_500.0..14_000.0).contains(&out.distance)
        && at.cross.abs() < 400.0 + 0.4 * out.distance.max(0.0)
        && wheels_over(jet, runway.threshold.y) < 1_500.0;
    out.active = jet.gear.down && coming && near;
    out
}

/// Where the jet is from the glide path and the runway's line, whatever it is doing.
pub fn along_final(jet: &Jet, runway: &Runway) -> ApproachFrame {
    let at = runway.place(jet.pos);
    let to_go = AIM - at.along;
    let height = wheels_over(jet, runway.threshold.y);
    ApproachFrame {
        threshold: runway.threshold,
        heading: runway.heading,
        distance: to_go,
        lateral: at.cross,
        vertical: height - to_go.max(0.0) * tan(deg(GLIDE)),
        speed: jet.approach_speed(),
        fast: jet.cas() - jet.approach_speed(),
        // Lower than the runway a mile out is over a valley, where he needs his power, and not nearly down.
        flare: to_go < FLARE_FROM * jet.tas() || height < FLARE_BELOW && to_go < AIM + CLEARED,
        ..Default::default()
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

/// Climb to hold on final, and the extra G it takes for the sink to die away as the ground comes up. `climb`
/// is the player's own wish on top, -1..1.
fn final_path(jet: &Jet, a: &ApproachFrame, climb: f64) -> (f64, f64) {
    if !a.flare {
        return (-deg(GLIDE) - (a.vertical / 250.0).clamp(-0.08, 0.08) + climb * deg(4.0), 0.0);
    }
    // Sink more slowly the nearer the ground is, and never quite stop. In metres a second, not degrees, so
    // that a heavy jet, which has to come in faster, lands no harder. Left to itself this is safe and firm; a
    // pull makes it soft.
    let height = a.vertical + a.distance.max(0.0) * tan(deg(GLIDE));
    let sink = (FIRM - (FIRM - SOFT) * climb.max(0.0) + EASE * height.max(0.0)).min(jet.tas() * sin(deg(GLIDE + 0.5)));
    (-asin(sink / jet.tas()), EASE * (-jet.vel.y).max(0.0) / G0)
}

/// Bank to come onto the runway's line and stay there. Close to the ground the wings stay nearly level.
fn final_bank(jet: &Jet, a: &ApproachFrame) -> f64 {
    let most = if a.flare { deg(5.0) } else { deg(30.0) };
    // Aim at the line some way ahead: 9 seconds, and never nearer than the runway itself is short.
    let ahead = (9.0 * jet.tas()).clamp(500.0, a.distance.max(650.0));
    let track = a.heading - atan2(a.lateral, ahead);
    (1.6 * remainder(track - jet.vel.heading(), TAU)).clamp(-most, most)
}

pub fn final_guide(jet: &Jet, a: &ApproachFrame) -> Guide {
    Guide { bank: final_bank(jet, a), climb: final_path(jet, a, 0.0).0, speed: jet.approach_speed() }
}

/// Fly the approach: down the glide path, along the centre line, and gently onto the wheels. `lean` and
/// `climb` are the player's own wishes on top, -1..1.
pub fn fly_approach(jet: &Jet, a: &ApproachFrame, lean: f64, climb: f64) -> Stick {
    let (path, round_out) = final_path(jet, a, climb);
    let now = jet.vel.elevation();
    let bank = final_bank(jet, a) + lean * deg(if a.flare { 5.0 } else { 25.0 });
    let g = (cos(now) + round_out + jet.tas() / G0 * 0.9 * (path - now)) / cos(jet.lift_bank()).max(0.3);
    Stick {
        g: Some(g.clamp(0.2, 2.5)),
        roll: crate::safety::roll_to(jet, bank).clamp(-0.4, 0.4),
        power: approach_power(jet, a),
        ..Default::default()
    }
}

/// Hold the angle of attack to land at, and take the power off for the last of the flare. In a turn the wing
/// has more to carry, and the same angle needs more speed.
pub fn approach_power(jet: &Jet, a: &ApproachFrame) -> Power {
    const OFF_BELOW: f64 = 4.0;
    let height = a.vertical + a.distance.max(0.0) * tan(deg(GLIDE));
    if height < OFF_BELOW { Power::Lever(0.0) } else { Power::Speed(jet.approach_speed() / cos(jet.lift_bank()).max(0.5).sqrt()) }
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
    WheelsUp,
    /// Between a firm landing and a broken one: the jet lives, and scores nothing.
    Heavy,
    /// Into somebody else, in the air.
    Collided,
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
            Fault::WheelsUp => "WHEELS NOT DOWN",
            Fault::Heavy => "HEAVY LANDING",
            Fault::Collided => "HIT ANOTHER AIRCRAFT",
        }
    }
}

/// How the wheels met the runway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touchdown {
    /// Metres a second, downward.
    pub sink: f64,
    /// Angle of attack, and how much of that was too much.
    pub alpha: f64,
    pub slow: f64,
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
        let fault = if sink > BREAKS {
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
        Some(Touchdown { sink, alpha: jet.alpha(), slow: jet.alpha() - jet.on_speed(), place, fault })
    }

    /// What the landing was worth, and the one thing about it most worth knowing.
    pub fn landing(&self) -> Landing {
        if let Some(fault) = self.fault {
            return Landing { grade: 0, reason: fault.words() };
        }
        // Points out of each, and what losing them means. An arrival is judged by where it was and how hard,
        // and the angle says whether the speed was right for the weight.
        let wide = (self.place.cross.abs() - 2.0) / 16.0;
        let long = (ZONE.0 - self.place.along).max(self.place.along - ZONE.1) / 300.0;
        let off = to_deg(self.slow);
        let parts = [
            (40.0, (self.sink - 1.5) / 2.5, "FIRM"),
            (20.0, wide, if self.place.cross < 0.0 { "LEFT OF THE LINE" } else { "RIGHT OF THE LINE" }),
            (20.0, long, if self.place.along < ZONE.0 { "SHORT" } else { "LONG" }),
            // The flare itself adds a degree or two.
            (20.0, (-1.0 - off).max(off - 3.0) / 5.0, if off < 0.0 { "FAST" } else { "SLOW" }),
        ];
        let lost = parts.map(|(most, share, words)| (most * share.clamp(0.0, 1.0), words));
        let total: f64 = lost.iter().map(|l| l.0).sum();
        let worst = lost.iter().fold((0.0, ""), |a, b| if b.0 > a.0 { *b } else { a });
        Landing { grade: (100.0 - total).round() as u32, reason: if worst.0 < 5.0 { "ON SPEED, ON THE LINE" } else { worst.1 } }
    }
}

/// How a flight ended, for whoever set it going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    /// 0..100. Nothing for a landing that broke the jet, or very nearly did.
    pub grade: u32,
    /// The worst thing about it, or that there was none, in words for the screen.
    pub reason: &'static str,
}

/// The jet on its wheels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rollout {
    /// Nothing for a jet that has yet to take off.
    pub touchdown: Option<Touchdown>,
    /// Along the nose, over the ground, and to the right of it.
    speed: f64,
    sideways: f64,
    heading: f64,
    pitch: f64,
    bank: f64,
    pub seconds: f64,
    pub stopped: bool,
    /// The wheel brakes are on, whoever put them on.
    braking: bool,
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
/// Shares of the weight on the wheels that they hold back: rolling free, and with the brakes on.
const FREE: f64 = 0.02;
const BRAKES: f64 = 0.36;
/// Highest the nose is held while rolling. Higher, and the tail would touch.
const NOSE_UP: f64 = 13.0;
/// How fast it comes up, degrees a second.
const ROTATION: f64 = 7.0;
/// Slowing down that can be counted on with the brakes, m/s2.
const STOPPING: f64 = 2.8;

impl Rollout {
    pub fn new(jet: &Jet, touchdown: Option<Touchdown>) -> Rollout {
        let (heading, pitch, bank) = jet.att.heading_pitch_bank();
        let nose = V3::from_heading(heading, 0.0);
        let (speed, sideways) = (jet.vel.dot(nose), jet.vel.dot(V3::UP.cross(nose)));
        Rollout { touchdown, speed, sideways, heading, pitch, bank, seconds: 0.0, stopped: speed < 1.0, braking: false }
    }

    /// The same for an aircraft that rolls on wheels of its own. True when it has just come to a stop.
    pub fn follow(&mut self, jet: &Jet, lever: f64) -> bool {
        self.seconds += DT;
        let was = self.stopped;
        let now = Rollout::new(jet, None);
        (self.speed, self.sideways, self.heading, self.pitch, self.bank) = (now.speed, now.sideways, now.heading, now.pitch, now.bank);
        self.stopped = self.speed < 1.0 && lever < GO;
        self.stopped && !was
    }

    pub fn leg(&self, jet: &Jet, lever: f64) -> Leg {
        if self.touchdown.is_some() && lever < GO {
            Leg::RollOut
        } else if lever < GO && self.speed < 10.0 {
            Leg::LineUp
        } else if jet.cas() < crate::circuit::rotate_speed(jet) {
            Leg::Roll
        } else {
            Leg::Rotate
        }
    }

    /// The landing, once it is sure: it has stopped, or it is braking with room to stop, so that nobody has
    /// to wait for it to.
    pub fn landing(&self, runway: &Runway, at: V3, lever: f64) -> Option<Landing> {
        let touchdown = self.touchdown?;
        let room = runway.length - runway.place(at).along - self.speed * self.speed / (2.0 * STOPPING);
        let sure = self.seconds > 3.0 && self.braking && lever < 0.1 && self.pitch < deg(3.0) && room > 100.0;
        (self.stopped || sure).then(|| touchdown.landing())
    }

    /// `ground` is the height under the wheels, `back` whether his own lever is all the way
    /// back, which is the brakes, and `alone` that nobody steers for him.
    pub fn step(&mut self, jet: &mut Jet, stick: &Stick, lever: f64, alone: Option<bool>, runway: &Runway, ground: f64) -> Rolling {
        self.roll(jet,stick,lever,alone,(runway,ground),None)
    }

    pub(crate) fn roll(&mut self, jet: &mut Jet, stick: &Stick, lever: f64, alone: Option<bool>,
                       (runway, ground): (&Runway, f64), viper: Option<(&mut f64, guns_flight::f16::Controls)>) -> Rolling {
        self.seconds += DT;
        let still_air = viper.is_some();
        let (lift,drag) = if let Some((power,surfaces)) = viper {
            guns_flight::f16::on_wheels(jet,self.pitch,power,surfaces)
        } else {
            jet.run_engines(lever);
            jet.lift_and_drag_on_wheels(self.pitch)
        };
        let weight = jet.mass * G0;
        let lift = lift + jet.thrust * sin(self.pitch);
        let on_wheels = (weight - lift).max(0.0);
        // At idle the brakes come on by themselves once the nose is down. Before that the raised wing does
        // the slowing, and there is little weight on the wheels to brake with.
        let pressed = alone.map_or(((0.22 - lever) / 0.22).clamp(0.0, 1.0), |b| f64::from(u8::from(b)));
        self.braking = pressed > 0.1;
        let brakes = pressed * (1.0 - self.pitch / deg(4.0)).clamp(0.0, 1.0);
        let held_back = (drag + on_wheels * (FREE + BRAKES * brakes)) / jet.mass;
        let push = jet.thrust * cos(self.pitch) / jet.mass;
        self.speed = (self.speed + (push - held_back) * DT).max(0.0);
        // Landed with the nose into the wind, the wheels behind it pull it round to the way it is going.
        let caster = 1.8 * atan2(self.sideways, self.speed.max(5.0));
        self.sideways *= exp(-1.8 * DT);

        let was_stopped = self.stopped;
        self.stopped = self.speed < 1.0 && lever < GO && (brakes > 0.0 || push < held_back || was_stopped && lever < 0.06);
        if self.stopped {
            (self.speed, self.sideways) = (0.0, 0.0);
        }

        // Pedals or stick steer the nose wheel, less the faster it goes. Left alone it finds the middle.
        let at = runway.place(jet.pos);
        let wish = (stick.yaw + stick.roll).clamp(-1.0, 1.0);
        // The tyres hold about a third of a G.
        let most = (3.5 / self.speed.max(5.0)).min(0.35);
        let turn = if wish.abs() > 0.02 {
            0.7 * wish * most + if alone.is_some() { caster } else { 0.0 }
        } else if alone.is_some() {
            caster
        } else {
            let wanted = (-0.008 * at.cross).clamp(-0.05, 0.05);
            (1.2 * (wanted - runway.off_heading(self.heading))).clamp(-most, most)
        };
        if self.speed > 0.0 {
            self.heading += turn * DT;
        }

        // The tail holds the nose up while there is air enough over it, and then the nose comes down.
        let authority = ((jet.cas() / jet.approach_speed() - 0.45) / 0.2).clamp(0.0, 1.0);
        let nose = stick.pitch.max(0.0) * deg(NOSE_UP) * authority;
        self.pitch += (nose - self.pitch).clamp(-deg(4.0) * DT, deg(ROTATION) * DT);
        self.bank *= exp(-6.0 * DT);

        let along = V3::from_heading(self.heading, 0.0);
        jet.vel = along * self.speed + V3::UP.cross(along) * self.sideways;
        jet.pos += jet.vel * DT;
        jet.pos.y = ground + standing(self.pitch);
        jet.att = Quat::from_heading_pitch_bank(self.heading, self.pitch, self.bank);
        jet.settle(if still_air { V3::ZERO } else { steady_wind(jet.pos) });

        let at = runway.place(jet.pos);
        if !runway.paved(at) && self.speed > 0.0 {
            return Rolling::OffTheRunway;
        }
        if lever > GO && lift > weight {
            return Rolling::Airborne;
        }
        if self.stopped && !was_stopped { Rolling::Stopped } else { Rolling::On }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(sink: f64, along: f64, cross: f64, off_angle: f64) -> Landing {
        Touchdown { sink, alpha: 0.2, slow: deg(off_angle), place: Place { along, cross }, fault: None }.landing()
    }

    #[test]
    fn full_marks_are_for_a_soft_straight_landing_in_the_zone_at_the_right_angle() {
        assert_eq!(touch(1.4, 300.0, 1.0, 1.0), Landing { grade: 100, reason: "ON SPEED, ON THE LINE" });
        assert_eq!(touch(4.0, 300.0, 1.0, 1.0), Landing { grade: 60, reason: "FIRM" });
        assert_eq!(touch(1.0, 900.0, 0.0, 1.0), Landing { grade: 80, reason: "LONG" });
        assert_eq!(touch(1.0, 300.0, -10.0, 1.0), Landing { grade: 90, reason: "LEFT OF THE LINE" });
        assert_eq!(touch(1.0, 300.0, 0.0, -6.0), Landing { grade: 80, reason: "FAST" });
        assert_eq!(touch(6.0, 2_000.0, 30.0, 9.0).grade, 0);
        // Softer, straighter, nearer and closer to the angle never cost anything.
        for i in 0..50 {
            let (a, b) = (i as f64, i as f64 + 1.0);
            assert!(touch(a * 0.1, 700.0, 5.0, 0.0).grade >= touch(b * 0.1, 700.0, 5.0, 0.0).grade);
            assert!(touch(2.0, 400.0 + a * 9.0, 5.0, 0.0).grade >= touch(2.0, 400.0 + b * 9.0, 5.0, 0.0).grade);
            assert!(touch(2.0, 700.0, a * 0.5, 0.0).grade >= touch(2.0, 700.0, b * 0.5, 0.0).grade);
            assert!(touch(2.0, 700.0, 5.0, 3.0 + a * 0.2).grade >= touch(2.0, 700.0, 5.0, 3.0 + b * 0.2).grade);
        }
    }

    #[test]
    fn right_of_the_runway_is_right() {
        let r =
            Runway { threshold: V3::ZERO, heading: deg(340.0), length: 2800.0, width: 45.0, break_left: true, circuit: 457.0 };
        let p = r.place(r.point(500.0, 12.0));
        assert!((p.along - 500.0).abs() < 1e-9 && (p.cross - 12.0).abs() < 1e-9);
        // Landing a little west of north, right is east.
        assert!(r.right().x > 0.9);
        // From the other end the same place is on the other side, and the circuit is where it was.
        let back = r.other_end();
        let q = back.place(r.point(500.0, 12.0));
        assert!((q.along - 2_300.0).abs() < 1e-6 && (q.cross + 12.0).abs() < 1e-6 && !back.break_left);
        assert!((back.other_end().threshold - r.threshold).length() < 1e-6);
    }
}
