//! Leaving the runway and coming back to it as a crew would: which leg of the circuit the jet is on, and
//! where it should be going on that leg.
//!
//! The take-off speeds of the browser game's F-22 are those on the line-up card printed in the US Air Force's report
//! on one that settled back onto the runway at Fallon in 2018: rotate at 136 knots, fly at 163, on full dry power. The
//! overhead break is the one in the F-22's operating rules: initial at 300 knots, a level turn over the
//! touchdown point, 200 to 250 knots downwind, wheels down before base, and wings level a mile out at 250
//! feet. Which side it is flown on, and how high, belongs to the runway. How far out the downwind leg is belongs to the
//! jet: one that lands faster needs more room for the last turn.
//!
//! Nothing here touches the jet. It says what to do; hands, or the pilot who helps a single thumb, do it.

use crate::runway::{self, AIM, Runway};
use guns_core::V3;
use guns_core::frame::{ApproachFrame, Leg};
use guns_core::math::{G0, PI, TAU, atan2, cos, remainder, sin, smoothstep, tan};
use guns_core::units::{FT, KT, NM, deg};
use guns_flight::{Handling, Jet, Power, Stick};

pub const INITIAL_SPEED: f64 = 300.0 * KT;
pub const INITIAL_FROM: f64 = 3.0 * NM;
/// Metres past the threshold where the break begins.
const BREAK_AT: f64 = 400.0;
const BREAK_BANK: f64 = 72.0;
const DOWNWIND_SPEED: f64 = 200.0 * KT;
/// How far to the side the way home passes the runway: two turns' radius.
const HOME_ASIDE: f64 = 4_000.0;
/// How far to the side the downwind leg is flown, by a jet that lands at this speed or slower. The room for a turn grows with
/// the square of it.
const ASIDE: f64 = 1_900.0;
const ASIDE_AT: f64 = 150.0 * KT;
/// The wheels may not travel faster than this. The F-22's own limit is not public.
pub const GEAR_LIMIT: f64 = 250.0 * KT;
/// Height at which a climbing jet will not settle back, and the wheels may come up.
pub const CLEAR: f64 = 15.0;
/// How steeply it climbs away.
const CLIMB_OUT: f64 = 10.0;
/// The nose is lowered to the runway at this speed after landing.
const NOSE_DOWN: f64 = 90.0 * KT;

/// Calibrated airspeed to raise the nose at: the card's, for this weight.
pub fn rotate_speed(jet: &Jet) -> f64 {
    if let Some(w) = &jet.worn {
        return w.rotate;
    }
    jet.frame.rotate * (jet.mass / jet.frame.fighting_kg()).sqrt()
}

/// How far to the side this jet flies its downwind leg.
fn aside(jet: &Jet) -> f64 {
    if jet.worn.is_some() || jet.law == Handling::Original { return ASIDE; }
    let faster = jet.approach_speed() / ASIDE_AT;
    ASIDE * (faster * faster).clamp(1.0, 1.4)
}

/// Whether, after landing, the nose should still be held up for the wing to do the slowing.
pub fn aerobrake(cas: f64, runway: &Runway, at: V3) -> bool {
    cas > NOSE_DOWN && runway.place(at).along < 0.45 * runway.length
}

/// Where the jet should be going now.
#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub bank: f64,
    pub climb: f64,
    /// Calibrated airspeed.
    pub speed: f64,
}

impl Guide {
    /// A point in the sky for the flight-path marker: where the jet will be going in a moment, if it is
    /// flown as asked.
    pub fn cue(&self, jet: &Jet) -> V3 {
        const AHEAD: f64 = 2.5;
        let turn = G0 * tan(self.bank) / jet.tas().max(50.0) * AHEAD;
        V3::from_heading(jet.vel.heading() + turn, self.climb)
    }

    /// Fly it. `lean` and `climb` are the player's own wishes on top, -1..1.
    pub fn stick(&self, jet: &Jet, lean: f64, climb: f64) -> Stick {
        let bank = self.bank + lean * deg(25.0);
        let now = jet.vel.elevation();
        let g = (cos(now) + jet.tas() / G0 * 0.9 * (self.climb + climb * deg(4.0) - now)) / cos(jet.lift_bank()).max(0.3);
        Stick {
            g: Some(g.clamp(0.2, 3.5)),
            roll: crate::safety::roll_to(jet, bank).clamp(-0.6, 0.6),
            power: Power::Speed(self.speed),
            ..Default::default()
        }
    }
}

/// Follows the jet round the circuit.
#[derive(Clone, Copy, Debug, Default)]
pub struct Circuit {
    pub leg: Leg,
    /// On the way home, the lowest to be now and still go over the hills ahead, metres above the sea.
    pub floor: f64,
    /// Somebody is still too near ahead to turn in behind him.
    pub wait: bool,
    /// Round and round: off the runway again, and straight into another one.
    pub closed: bool,
    /// Whoever flies round and round wants to turn: up and round after the runway, or in to land.
    pub turns: bool,
    /// Has had the wings level on the way back.
    settled: bool,
    /// Has been over the runway's line and pointed along it since he left it, or since he gave up a landing half way round.
    lined_up: bool,
    /// How far out he was then, metres. Whatever he has made of it he keeps, and it is there again in the last turn.
    gap: f64,
}

/// The closed pattern as it is taught for a T-38: AETCMAN 11-251, *T-38C Flying Fundamentals*, 10 September 2024, 4.5.
/// Knots at least to pull up with, and never less than while turning; what to have on the way back; how far from the runway
/// to be there (1.1 to 1.3 miles); and the bank to climb round at.
pub const PULL_UP: f64 = guns_core::frame::swift_card::PULL_UP_KT * KT;
pub const SLOWEST: f64 = 200.0 * KT;
pub const BACK: f64 = 220.0 * KT;
pub const SPACING: f64 = 1.2 * NM;
/// A downwind leg a little too near or too wide is put right on the way. One far out is the pilot's own, and he pays for it.
const PUTS_RIGHT: f64 = 0.1 * NM;
/// Metres over the runway to speed up at.
const LOW: f64 = 45.0;

/// Room to leave behind another F-22 that lands first, metres: 6,000 ft is what AFMAN 11-2F-22A volume 3 (3.20) asks
/// for, 3,000 the least there may be, and 9,000 on a still day, for the air he leaves behind him.
const BEHIND_HIM: f64 = 6_000.0 * FT;

/// How far somebody has to fly to the place where he touches down, metres. Whoever is still going downwind is
/// reckoned as if he turned in now, and whoever has landed has less than nothing left.
pub fn left_to_run(pos: V3, vel: V3, leg: Leg, runway: &Runway) -> Option<f64> {
    let at = runway.place(pos);
    let round = 0.5 * PI * at.cross.abs();
    match leg {
        Leg::Downwind => Some(round + (AIM - at.along).max(0.0)),
        Leg::Base => {
            let off = runway.off_heading(vel.heading()).abs();
            let radius = (at.cross.abs() / (1.0 - cos(off)).max(0.02)).min(3_000.0);
            Some(radius * off + AIM - at.along - radius * sin(off))
        }
        Leg::Final | Leg::RollOut => Some(AIM - at.along),
        _ => None,
    }
}

/// Whether somebody going downwind has to go on for a while, given everybody else in the circuit: where he is, how he
/// moves, his leg, and seconds since he broke.
pub fn has_to_wait(me: (V3, V3, Option<f64>), others: impl Iterator<Item = (V3, V3, Leg, Option<f64>)>, runway: &Runway) -> bool {
    let Some(mine) = left_to_run(me.0, me.1, Leg::Downwind, runway) else { return false };
    others.filter_map(|(pos, vel, leg, since)| Some((left_to_run(pos, vel, leg, runway)?, leg, since))).any(|(his, leg, since)| {
        // Whoever broke first lands first. Somebody who came straight in is ahead if he is nearer.
        let first = match (since, me.2) {
            (Some(his), Some(mine)) => his > mine,
            _ => his < mine,
        };
        first && his > -1.2 * runway.length && (leg == Leg::Downwind || mine - his < BEHIND_HIM)
    })
}

impl Circuit {
    /// Move on to the next leg when this one is done. Not for a jet on its wheels.
    pub fn watch(&mut self, jet: &Jet, runway: &Runway) {
        let was = self.leg;
        self.move_on(jet, runway);
        self.turns &= self.leg == was;
        let settled = self.leg == Leg::Downwind && (self.settled || jet.lift_bank().abs() < deg(10.0));
        if settled && !self.settled {
            // As far out as his pull left him, give or take what anybody would put right on the way down.
            let left = runway.place(jet.pos).cross.abs();
            let off = SPACING - left;
            self.gap = left + off.clamp(-PUTS_RIGHT, PUTS_RIGHT) * (1.0 - smoothstep(off.abs(), 1.5 * PUTS_RIGHT, 3.0 * PUTS_RIGHT));
        }
        self.settled = settled;
        let along = runway.off_heading(jet.vel.heading()).abs() < deg(8.0) && runway.place(jet.pos).cross.abs() < 400.0;
        self.lined_up = self.leg == Leg::Away && (self.lined_up || along);
    }

    fn move_on(&mut self, jet: &Jet, runway: &Runway) {
        let at = runway.place(jet.pos);
        let height = runway::wheels_over(jet, runway.threshold.y);
        let off = runway.off_heading(jet.vel.heading());
        let far = at.along.abs().max(at.cross.abs()) > 25_000.0;
        self.leg = match self.leg {
            Leg::Away if !self.closed && (jet.gear.leg <= 0.0 || height > 500.0 || far) => Leg::None,
            Leg::Home => self.leg,
            Leg::Away if !self.closed => self.leg,
            // By hand it is the turn itself that says so.
            Leg::Away if self.closed && height > CLEAR && self.lined_up && (self.turns || off.abs() > deg(12.0)) => Leg::Break,
            Leg::Downwind if self.closed => {
                let (out, turning) = (AIM - at.along, off.abs() < deg(165.0) && self.settled);
                if self.turns || turning || out > 1.7 * at.cross.abs() { Leg::Base } else { Leg::Downwind }
            }
            leg if leg != Leg::None && (far || height > 1_500.0) => Leg::None,
            Leg::Initial if at.along > BREAK_AT => Leg::Break,
            Leg::Break if off.abs() > deg(150.0) => Leg::Downwind,
            // As far as a man can wait and still see the runway.
            Leg::Downwind if AIM - at.along >= 0.95 * at.cross.abs() && (!self.wait || at.along < -9_000.0) => Leg::Base,
            Leg::Base if off.abs() < deg(20.0) && at.cross.abs() < 150.0 => Leg::Final,
            // Past the runway: it did not land.
            Leg::Final if !self.closed && at.along > AIM + 1_500.0 => Leg::None,
            Leg::None if runway::approach(jet, runway).active => Leg::Final,
            leg => leg,
        };
        if self.leg == Leg::Home && at.along.abs() < INITIAL_FROM + 1_500.0 && at.along < -INITIAL_FROM + 500.0 {
            let lined_up = at.cross.abs() < 500.0 && off.abs() < deg(25.0);
            self.leg = if lined_up { Leg::Initial } else { Leg::Home };
        }
    }

    pub fn guide(&self, jet: &Jet, runway: &Runway) -> Option<Guide> {
        let at = runway.place(jet.pos);
        let height = runway::wheels_over(jet, runway.threshold.y);
        let speed_now = jet.vel.length().max(50.0);
        let heading = jet.vel.heading();
        // Bank that turns to a track, and climb that comes to a height.
        let toward = |track: f64, most: f64| (1.6 * remainder(track - heading, TAU)).clamp(-deg(most), deg(most));
        let level_at = |h: f64| ((h - height) / (6.0 * speed_now)).clamp(-deg(8.0), deg(10.0));
        // Toward a line beside the runway's, flown at an angle that closes as the line does.
        let onto = |track: f64, right_of_it: f64| track - (right_of_it / 2_000.0).clamp(-1.0, 1.0) * deg(50.0);
        let side = if runway.break_left { -1.0 } else { 1.0 };
        let aside = if self.closed { SPACING } else { aside(jet) };
        Some(match self.leg {
            // Low and level until it is fast enough, and then up and round.
            Leg::Away if self.closed => {
                // Whoever gave up half way round is over the woods, and stays 500 feet under the others.
                let low = if at.along < 0.0 { runway.circuit - 700.0 * FT } else { LOW };
                Guide { bank: toward(onto(runway.heading, at.cross), 52.0), climb: ((low - height) / (4.0 * speed_now)).clamp(deg(0.3), deg(6.0)), speed: PULL_UP + 10.0 * KT }
            }
            Leg::Break if self.closed => {
                let bank = atan2(speed_now * speed_now, G0 * 0.5 * aside);
                let climb = ((runway.circuit - height) / (5.0 * speed_now)).clamp(-deg(8.0), deg(15.0));
                Guide { bank: side * bank, climb, speed: BACK }
            }
            Leg::None | Leg::LineUp | Leg::Roll | Leg::Rotate | Leg::RollOut => return None,
            Leg::Away => Guide { bank: toward(runway.heading, 20.0), climb: deg(CLIMB_OUT), speed: INITIAL_SPEED },
            Leg::Home => {
                // Out past the start of the circuit, well to one side, and then one turn onto the runway's line.
                let off = runway.off_heading(heading);
                let outside = at.along < -INITIAL_FROM - 3_500.0;
                let closing = at.cross * sin(off) < 0.0;
                let bank = if !outside && (at.cross.abs() > 600.0 || off.abs() > deg(40.0) || at.along > -INITIAL_FROM) {
                    let aside = if at.cross < 0.0 { -HOME_ASIDE } else { HOME_ASIDE };
                    toward((runway.point(-INITIAL_FROM - 6_000.0, aside) - jet.pos).heading(), 60.0)
                } else if closing && off.abs() > deg(15.0) {
                    let radius = at.cross.abs() / (1.0 - cos(off));
                    let bank = atan2(speed_now * speed_now, G0 * radius);
                    if bank > deg(38.0) { -off.signum() * bank.min(deg(60.0)) } else { 0.0 }
                } else {
                    toward(onto(runway.heading, at.cross), 45.0)
                };
                let high = runway.circuit.max(self.floor - runway.threshold.y);
                Guide { bank, climb: level_at(high), speed: if outside { INITIAL_SPEED } else { 350.0 * KT } }
            }
            Leg::Initial => Guide {
                bank: toward(onto(runway.heading, at.cross), 30.0),
                climb: level_at(runway.circuit),
                speed: INITIAL_SPEED,
            },
            Leg::Break => {
                // About 3 G to begin with, eased as the speed comes off, so that the turn ends the right
                // distance from the runway.
                let bank = atan2(speed_now * speed_now, G0 * 0.5 * aside).min(deg(BREAK_BANK));
                Guide { bank: side * bank, climb: level_at(runway.circuit), speed: DOWNWIND_SPEED }
            }
            Leg::Downwind => {
                let back = runway.heading + PI;
                // Right of the runway's line is left of the way it is now going.
                let track = match self.closed {
                    true if self.settled => onto(back, side * self.gap - at.cross),
                    true => back,
                    false => onto(back, side * aside - at.cross),
                };
                // Down to the speed of the last turn by the time it begins, when somebody means to keep to 45 degrees in it.
                let slow = DOWNWIND_SPEED.min(if self.closed { 1.15 } else { 1.35 } * jet.approach_speed());
                let speed = if jet.gear.down { slow } else { DOWNWIND_SPEED };
                Guide { bank: toward(track, 45.0), climb: level_at(runway.circuit), speed }
            }
            // Gone through the runway's line: turn back to it.
            Leg::Base if at.cross * side < 0.0 && runway.off_heading(heading).abs() < deg(120.0) => Guide {
                bank: toward(onto(runway.heading, 2.0 * at.cross), 45.0),
                climb: -deg(runway::GLIDE),
                speed: jet.approach_speed() * 1.1,
            },
            Leg::Base => {
                // The circle that meets the runway's line exactly, turning the way it is already going.
                let off = runway.off_heading(heading);
                let left_to_turn = if off * side > 0.0 && off.abs() > deg(90.0) { TAU - off.abs() } else { off.abs() };
                let radius = (at.cross.abs() / (1.0 - cos(left_to_turn)).max(0.02)).clamp(500.0, 6_000.0);
                let bank = atan2(speed_now * speed_now, G0 * radius).min(deg(if self.closed { 56.0 } else { 52.0 }));
                // Down to the glide path by the time it gets there.
                let met = at.along + radius * sin(left_to_turn);
                let there = (AIM - met).max(600.0) * tan(deg(runway::GLIDE));
                let climb = -((height - there) / (radius * left_to_turn).max(300.0)).clamp(0.0, 0.17);
                // The trainer's card says twenty knots over the final speed.
                let more = if jet.worn.is_some() { 1.12 } else { (1.0 / cos(bank)).sqrt() };
                Guide { bank: side * bank, climb, speed: jet.approach_speed() * more }
            }
            Leg::Final => runway::final_guide(jet, &runway::along_final(jet, runway)),
        })
    }

    /// For the picture and the pilot: the leg, the marks to fly toward, and how far off they are.
    pub fn frame(&self, jet: &Jet, runway: &Runway) -> ApproachFrame {
        let mut out = runway::approach(jet, runway);
        out.active &= self.leg == Leg::Final;
        out.flare &= self.leg == Leg::Final;
        out.leg = self.leg;
        out.wait = self.leg == Leg::Downwind && self.wait;
        // Away from the runway there is no speed to fly.
        out.speed = 0.0;
        if let Some(guide) = self.guide(jet, runway) {
            out.steer = guide.cue(jet);
            out.speed = guide.speed;
        }
        out
    }
}
