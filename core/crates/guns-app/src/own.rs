//! The jet's own controls in any hand, for whoever wants nothing between the hand and the jet: in a dogfight, and flying about
//! free. [`Intent::Own`] carries what the hand asks.
//!
//! The thumb says how fast to roll, how hard to pull and to push. Nothing levels the wings, caps the bank
//! or steers: let go, and the bank stays and the jet keeps the path it has, whichever way up it is. The late ground pull-up
//! (safety.rs) is all that is left of what the game does for anybody.

use crate::help::Lean;
use guns_core::math::{G0, cos, lag, smoothstep};
use guns_core::DT;
use guns_flight::{Jet, Power, Stick, f22};

/// What the hand asks of the jet's own controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    /// Right is positive: how fast to roll, as a share of all the ailerons have. Let go, and the bank stays.
    pub roll: f64,
    /// Back is positive: a pull, to the jet's own limit. Forward is a push.
    pub pull: f64,
    /// The lever, 0..`LEVER_MAX`, or a speed for the jet to hold.
    pub power: Power,
}

/// The least a thumb has to ask for before it counts.
const TOUCHED: f64 = 0.03;
/// The most that is spent on keeping the path, G. A push to keep it goes no further than the jet's own floor.
const KEEPS: f64 = 2.0;
const LEAST: f64 = -1.0;
/// It is not tried at all within this of the wingtips, as the cosine of the bank: there nothing would hold the path, and a pull
/// would only be a snatch as the jet rolls through.
const EDGE: f64 = 0.35;
/// How long the pull takes to come on, and to let go, seconds. A press of the ring is all or nothing, and the jet is not snatched.
const ON: f64 = 0.12;
const OFF: f64 = 0.06;
/// While the hand is off altogether, the path is taken to be whatever the jet is on, this slowly, seconds: what could not be kept is
/// forgotten, and not swung back to when the wings come level. While the thumb is still rolling, the path from before is kept.
const FORGETS: f64 = 4.0;

impl Own {
    /// What a thumb that leans asks for, as the jet's own stick: how far across, how hard back, and the power.
    pub fn of(lean: &Lean) -> Own {
        Own {
            roll: lean.right,
            pull: lean.pull,
            power: if lean.power > 0.5 {
                Power::Lever(f22::LEVER_MAX)
            } else if lean.power < -0.5 {
                Power::Lever(0.0)
            } else {
                Power::Speed(lean.speed)
            },
        }
    }

    /// Nothing is asked of the stick.
    pub fn rest() -> Own {
        Own { roll: 0.0, pull: 0.0, power: Power::Lever(f22::LEVER_MAX) }
    }
}

/// What the hand remembers from one tick to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// The pull as it has got to, G.
    g: f64,
    /// The climb being kept, radians.
    climb: f64,
}

impl Hand {
    pub fn new(jet: &Jet) -> Hand {
        Hand { g: 1.0, climb: jet.vel.elevation() }
    }

    /// The stick for this tick.
    pub fn stick(&mut self, own: &Own, jet: &Jet) -> Stick {
        let most = jet.pull_available();
        let asked = if own.pull > TOUCHED {
            1.0 + (most - 1.0) * own.pull.min(1.0)
        } else if own.pull < -TOUCHED {
            1.0 + (LEAST - 1.0) * (-own.pull).min(1.0)
        } else {
            let kept = self.keeps(jet, own.roll.abs() > TOUCHED);
            return self.stick_at(own, kept);
        };
        // Where it has got to is what is kept when the thumb lifts.
        self.climb = jet.vel.elevation();
        self.stick_at(own, asked.clamp(LEAST, most))
    }

    fn stick_at(&mut self, own: &Own, asked: f64) -> Stick {
        let ease = if (asked - 1.0).abs() > (self.g - 1.0).abs() { ON } else { OFF };
        self.g += (asked - self.g) * lag(DT, ease);
        Stick { g: Some(self.g), roll: own.roll, power: own.power, ..Default::default() }
    }

    /// The load that keeps the path the jet has: what holds its climb at the bank it has, whichever way up it is. Upright, a
    /// banked jet goes on round in a level turn; upside down, it stays upside down.
    fn keeps(&mut self, jet: &Jet, rolling: bool) -> f64 {
        let now = jet.vel.elevation();
        if !rolling {
            self.climb += (now - self.climb) * lag(DT, FORGETS);
        }
        let fix = (1.2 * jet.tas() / G0 * (self.climb - now)).clamp(-1.0, 3.0);
        let up = cos(jet.lift_bank());
        let wanted = (cos(now) + fix).max(0.0);
        let side = if up >= 0.0 { 1.0 } else { -1.0 };
        side * (wanted / up.abs().max(EDGE)).min(KEEPS) * smoothstep(up.abs(), 0.0, EDGE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{Flight, Intent};
    use crate::land::Plain;
    use guns_core::math::{atan2, wrap_pi};
    use guns_core::units::{KT, deg, to_deg};
    use guns_core::{V3, v3};

    const SPEED: f64 = 400.0 * KT;

    fn fly(flight: &mut Flight, seconds: f64, own: Own) {
        (0..(seconds * 120.0) as u32).for_each(|_| flight.step(&Intent::Own(own), &Plain));
    }
    fn rest() -> Own {
        Own { power: Power::Speed(SPEED), ..Own::rest() }
    }
    /// How far the way of the jet has turned, over a flight: the angle between where its way pointed at each step.
    fn sweep(flight: &mut Flight, seconds: f64, own: Own) -> (f64, f64) {
        let (mut swept, mut was) = (0.0, flight.jet.vel);
        let bank = flight.jet.lift_bank();
        for _ in 0..(seconds * 120.0) as u32 {
            flight.step(&Intent::Own(own), &Plain);
            swept += flight.jet.vel.angle_to(was);
            was = flight.jet.vel;
        }
        (to_deg(swept), to_deg(bank))
    }

    /// Bank of the wings about the way of the jet, right positive, -pi..pi. Not the compass way of saying it, which jumps.
    fn bank(flight: &Flight) -> f64 {
        let jet = &flight.jet;
        let along = jet.vel.unit_or(jet.att.forward());
        let lift = (V3::UP - along * V3::UP.dot(along)).unit_or(jet.att.up());
        let up = jet.att.up();
        atan2(up.dot(lift.cross(along)), up.dot(lift))
    }

    /// How far the wings have turned since the last look, by the shortest way.
    fn turned(was: &mut f64, flight: &Flight) -> f64 {
        let now = bank(flight);
        let by = wrap_pi(now - *was);
        *was = now;
        by
    }

    /// Roll hard until the wings have come this far round, and let go. Says how far they had gone when they stopped.
    fn roll_to(flight: &mut Flight, wanted: f64) -> f64 {
        let mut was = bank(flight);
        let (mut total, mut ticks) = (0.0, 0);
        while total < deg(wanted - 2.0) {
            flight.step(&Intent::Own(Own { roll: 1.0, ..rest() }), &Plain);
            total += turned(&mut was, flight);
            ticks += 1;
            assert!(ticks < 1200, "it did not roll");
        }
        assert!(f64::from(ticks) / 120.0 < deg(wanted) / deg(150.0) + 0.6, "{} degrees took {} s", wanted, f64::from(ticks) / 120.0);
        for _ in 0..120 {
            flight.step(&Intent::Own(rest()), &Plain);
            total += turned(&mut was, flight);
        }
        total
    }

    #[test]
    fn the_stick_rolls_all_the_way_round_and_the_bank_stays() {
        let mut f = Flight::new(guns_flight::Handling::Corrected);
        // A quarter, a half, and the whole way round: the wings stop within a few degrees of where the roll was let go, and
        // stay there.
        for wanted in [90.0, 180.0, 360.0] {
            let got = roll_to(&mut f, wanted);
            assert!((to_deg(got) - wanted).abs() < 14.0, "{wanted}: {}", to_deg(got));
            let kept = bank(&f);
            fly(&mut f, 2.0, rest());
            assert!((bank(&f) - kept).abs() < deg(10.0), "{wanted}: let go and it moved {} degrees", to_deg(bank(&f) - kept));
        }
    }

    #[test]
    fn upside_down_it_stays_upside_down_and_keeps_the_path() {
        let mut f = Flight::new(guns_flight::Handling::Corrected);
        roll_to(&mut f, 180.0);
        fly(&mut f, 1.0, rest());
        // Rolling through the wingtips the lift is sideways, so the way of it dips a few degrees: no jet can help that. Upside
        // down, that is the path it keeps.
        let (kept, climb) = (bank(&f), f.jet.vel.elevation());
        assert!(climb > deg(-6.0), "sank {} degrees in a roll", to_deg(climb));
        fly(&mut f, 6.0, rest());
        assert!((bank(&f) - kept).abs() < deg(15.0) && f.jet.att.up().y < -0.9, "it did not stay upside down: {}", to_deg(bank(&f)));
        assert!((f.jet.vel.elevation() - climb).abs() < deg(1.5), "climbing {} then {}", to_deg(climb), to_deg(f.jet.vel.elevation()));
    }

    /// A flight with room under it: over the plain, high enough for a loop or a split S.
    fn high() -> Flight {
        Flight::begin(guns_flight::Handling::Corrected, v3(0.0, 6_000.0, 0.0), V3::FORWARD, SPEED)
    }

    /// Pull as hard as the jet allows until its way has gone this far round: how long that took, the most G, the slowest it
    /// came and the highest it got. Seconds, G, knots and metres above the sea.
    fn pull_until(flight: &mut Flight, round: f64) -> (f64, f64, f64, f64) {
        let (mut swept, mut was, mut most, mut ticks, mut slowest, mut highest) = (0.0, flight.jet.vel, 0.0f64, 0u32, f64::MAX, f64::MIN);
        while to_deg(swept) < round {
            flight.step(&Intent::Own(Own { pull: 1.0, ..rest() }), &Plain);
            swept += flight.jet.vel.angle_to(was);
            was = flight.jet.vel;
            most = most.max(flight.jet.g);
            slowest = slowest.min(flight.jet.cas());
            highest = highest.max(flight.jet.pos.y);
            // To the jet's own limit, and never past it.
            assert!(flight.jet.g <= f22::G_LIMIT + 0.2, "{} G", flight.jet.g);
            ticks += 1;
            assert!(ticks < 120 * 60, "{} degrees: it did not go round", to_deg(swept));
        }
        (f64::from(ticks) / 120.0, most, slowest, highest)
    }

    #[test]
    fn a_pull_goes_over_the_top_and_from_upside_down_goes_down_and_round() {
        // A loop: from level, over the top, and out the right way up.
        let mut f = high();
        // What the wing has at this speed and height, or the limit.
        let there = f.jet.pull_available().min(f22::G_LIMIT);
        let (took, most, slowest, highest) = pull_until(&mut f, 360.0);
        println!("a loop by the jet's own stick: {took:.1} s, {most:.1} G at most of {there:.1}, down to {} kt, {:.0} m over the top", slowest / KT, highest - 6_000.0);
        assert!(took < 40.0 && most > 0.95 * there && f.jet.att.up().y > 0.9, "{took:.1} s, {most:.1} G, up {:.2}", f.jet.att.up().y);
        // A split S: upside down, and pull. Half a turn of it is down through the vertical and out the right way up, and a
        // long way down. The whole turn would be back where it started, upside down.
        let mut f = high();
        roll_to(&mut f, 180.0);
        let top = f.jet.pos.y;
        let (took, _, _, _) = pull_until(&mut f, 180.0);
        assert!(f.jet.att.up().y > 0.9 && f.jet.pos.y < top - 1_200.0, "{} s: up {:.2}, {} m", took, f.jet.att.up().y, f.jet.pos.y - top);
    }

    #[test]
    fn a_push_goes_down_and_a_gentle_pull_goes_round() {
        let mut f = Flight::new(guns_flight::Handling::Corrected);
        let (swept, _) = sweep(&mut f, 2.0, Own { pull: -1.0, ..rest() });
        assert!(swept > 6.0 && f.jet.g < -0.9, "a push: {swept} degrees, {} G", f.jet.g);
        // And a gentle pull goes on round: half as hard again as level flight, and the way of it turns all the while.
        let (swept, _) = sweep(&mut f, 20.0, Own { pull: 0.12, ..rest() });
        assert!(swept > 50.0 && f.jet.g < 2.4, "{swept} in 20 s, {} G", f.jet.g);
    }

    #[test]
    fn let_go_in_a_turn_it_flies_level_and_straight_it_keeps_the_climb() {
        let mut f = Flight::new(guns_flight::Handling::Corrected);
        roll_to(&mut f, 45.0);
        fly(&mut f, 6.0, rest());
        let wings = to_deg(bank(&f));
        assert!(wings > 28.0 && wings < 62.0, "{wings}");
        let (turned_by, height) = (f.jet.vel.heading(), f.jet.pos.y);
        fly(&mut f, 4.0, rest());
        assert!((to_deg(bank(&f)) - wings).abs() < 12.0, "bank {wings} then {}", to_deg(bank(&f)));
        // At 45 degrees that is a turn of about three degrees a second: it goes on round, and gently.
        let went = to_deg(wrap_pi(f.jet.vel.heading() - turned_by));
        assert!(went > 6.0 && went < 16.0, "a banked jet goes on round: {went}");
        assert!((f.jet.pos.y - height).abs() < 250.0, "and holds its height: {}", f.jet.pos.y - height);
        // Straight, a climb it was left in is the climb it keeps: it does not come back to level.
        let mut f = Flight::new(guns_flight::Handling::Corrected);
        fly(&mut f, 2.0, Own { pull: 0.3, ..rest() });
        let climb = f.jet.vel.elevation();
        fly(&mut f, 5.0, rest());
        assert!(climb > deg(8.0) && (f.jet.vel.elevation() - climb).abs() < deg(5.0), "{} then {}", to_deg(climb), to_deg(f.jet.vel.elevation()));
        assert!(bank(&f).abs() < deg(2.0) && f.jet.g < 1.6, "{} G", f.jet.g);
    }
}
