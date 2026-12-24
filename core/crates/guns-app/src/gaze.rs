//! Where a pilot looks by himself: toward where the jet is going to be.
//!
//! In a pull that is up, along the lift. In a loop it is over the top, for the horizon, and in a turn across the circle. It
//! follows the way the jet will be pointing in a moment, and not a fixed angle, so it is as much as the turn is and no more.
//! It only turns the picture: nothing here reaches the flying.

use crate::hands::Look;
use guns_core::math::{G0, asin, atan2, lag, lerp, smoothstep};
use guns_core::{JetFrame, Quat, V3};

/// How far ahead in time he looks, seconds.
const AHEAD: f64 = 2.0;
/// The load at which his head begins to go, and by which it has all gone.
const LOADS: (f64, f64) = (1.4, 3.2);
/// The most that a load takes of him, up and to a side, radians.
const MOST: Look = Look { right: 0.42, up: 0.75 };
/// How far he looks into a roll with a load on, radians for each radian a second.
const ROLLS: f64 = 0.10;
/// How much of what the stick asks for counts before the jet does it, and what a whole pull asks for.
const ASKED: (f64, f64) = (0.25, 9.0);
/// How quick a head is, going and coming back, for each second.
const QUICK: (f64, f64) = (6.5, 2.8);
/// How soon the player's own hand has it, and how soon after that he has it back, seconds.
const HAND: (f64, f64) = (0.10, 0.6);

/// How much of it there is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Into {
    Off,
    Some,
    #[default]
    Full,
}

impl Into {
    pub const ALL: [(&str, Into); 3] = [("off", Into::Off), ("some", Into::Some), ("full", Into::Full)];

    fn share(self) -> f64 {
        match self {
            Into::Off => 0.0,
            Into::Some => 0.5,
            Into::Full => 1.0,
        }
    }
    pub fn next(self) -> Into {
        match self {
            Into::Off => Into::Some,
            Into::Some => Into::Full,
            Into::Full => Into::Off,
        }
    }
}

/// What there is to look at.
#[derive(Clone, Copy, Debug)]
pub enum At {
    /// Wherever the turn goes.
    Turn(Into),
    /// Something that is watched, this far from straight ahead.
    Him(Look),
    Ahead,
}

#[derive(Clone, Copy, Debug)]
pub struct Gaze {
    now: Look,
    moves: Look,
    /// How much of it is his and not the player's.
    his: f64,
}

impl Default for Gaze {
    fn default() -> Gaze {
        Gaze { now: Look::default(), moves: Look::default(), his: 1.0 }
    }
}

/// Where the turn goes, from the way the jet goes now. `pull` is the stick, -1..1, where there is one.
fn into_the_turn(jet: &JetFrame, pull: Option<f64>) -> Look {
    let speed = jet.vel.length();
    if speed < 30.0 || jet.g <= 1.0 {
        return Look::default();
    }
    let asks = pull.map_or(jet.g, |pull| lerp(1.0, ASKED.1, pull.max(0.0)));
    let g = jet.g + ASKED.0 * (asks - jet.g);
    // What bends the way it goes: the lift, and the weight that is taken from it.
    let along = jet.vel / speed;
    let bends = jet.att.up() * (g * G0) - V3::UP * G0;
    let across = bends - along * bends.dot(along);
    let Some(angle) = Some(across.length() / speed * AHEAD).filter(|a| *a > 1e-4) else { return Look::default() };
    let then = Quat::from_axis_angle(along.cross(across).unit_or(jet.att.right()), angle).rotate(along);
    let seen = |way: V3| {
        let b = jet.att.unrotate(way);
        Look { right: atan2(b.x, b.z), up: asin(b.y.clamp(-1.0, 1.0)) }
    };
    let (from, to) = (seen(along), seen(then));
    let gone = smoothstep(g, LOADS.0, LOADS.1);
    Look {
        right: ((to.right - from.right + ROLLS * jet.rates.x) * gone).clamp(-MOST.right, MOST.right),
        up: ((to.up - from.up) * gone).clamp(0.0, MOST.up),
    }
}

/// One step of a head on a neck: it takes a moment to go and never stops dead.
fn turned(now: &mut f64, moves: &mut f64, to: f64, dt: f64) {
    let quick = if to.abs() > now.abs() || to * *now < 0.0 { QUICK.0 } else { QUICK.1 };
    *moves += (quick * quick * (to - *now) - 2.0 * quick * *moves) * dt;
    *now += *moves * dt;
}

impl Gaze {
    /// Once for each picture. `hand` says that the player looks about himself.
    pub fn follow(&mut self, jet: &JetFrame, pull: Option<f64>, at: At, hand: bool, dt: f64) {
        let to = match at {
            At::Ahead => Look::default(),
            At::Him(look) => look,
            At::Turn(into) => {
                let look = into_the_turn(jet, pull);
                Look { right: look.right * into.share(), up: look.up * into.share() }
            }
        };
        let steps = (dt * 60.0).ceil().clamp(1.0, 12.0);
        for _ in 0..steps as u32 {
            turned(&mut self.now.right, &mut self.moves.right, to.right, dt.min(0.2) / steps);
            turned(&mut self.now.up, &mut self.moves.up, to.up, dt.min(0.2) / steps);
        }
        let (his, soon) = if hand { (0.0, HAND.0) } else { (1.0, HAND.1) };
        self.his = lerp(self.his, his, lag(dt, soon));
    }

    pub fn look(&self) -> Look {
        Look { right: self.now.right * self.his, up: self.now.up * self.his }
    }
    /// How far his head has gone up, 0..1.
    pub fn is_up(&self) -> f64 {
        (self.look().up / MOST.up).clamp(0.0, 1.0)
    }
}

/// How high and low the cockpit's picture sees when nobody has said, degrees: near a screen there is room for more of it than
/// across a room, and a phone is small.
pub fn usual_width(far: bool, glass: bool) -> u8 {
    if glass || far { 66 } else { 78 }
}
/// What it can be set to, in degrees.
pub const WIDTHS: (u8, u8, u8) = (60, 90, 3);

/// How it is written.
pub fn degrees(width: u8) -> &'static str {
    const WORDS: [&str; 11] = ["60 DEGREES", "63 DEGREES", "66 DEGREES", "69 DEGREES", "72 DEGREES", "75 DEGREES", "78 DEGREES", "81 DEGREES", "84 DEGREES", "87 DEGREES", "90 DEGREES"];
    WORDS[usize::from(width.saturating_sub(WIDTHS.0) / WIDTHS.2).min(WORDS.len() - 1)]
}

/// The next width, round again past the end when `round` says so.
pub fn wider(now: u8, by: i8, round: bool) -> u8 {
    let (least, most, step) = WIDTHS;
    let to = i16::from(now) + i16::from(by) * i16::from(step);
    if to > i16::from(most) && round { least } else { to.clamp(i16::from(least), i16::from(most)) as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::math::PI;
    use guns_core::units::{deg, to_deg};
    use guns_core::v3;

    const DT: f64 = 1.0 / 60.0;

    fn jet(bank: f64, g: f64, speed: f64) -> JetFrame {
        let att = Quat::from_heading_pitch_bank(0.0, 0.0, deg(bank));
        JetFrame { att, vel: V3::FORWARD * speed, g, tas: speed, ..Default::default() }
    }
    fn after(seconds: f64, jet: &JetFrame, at: At) -> Look {
        let mut gaze = Gaze::default();
        (0..(seconds / DT) as u32).for_each(|_| gaze.follow(jet, None, at, false, DT));
        gaze.look()
    }

    #[test]
    fn nothing_in_level_flight_and_a_little_at_two() {
        let full = At::Turn(Into::Full);
        for jet in [jet(0.0, 1.0, 200.0), jet(20.0, 1.06, 200.0), jet(0.0, -2.0, 200.0), jet(0.0, 0.0, 200.0)] {
            assert_eq!(after(4.0, &jet, full), Look::default(), "{}", jet.g);
        }
        let two = to_deg(after(4.0, &jet(60.0, 2.0, 200.0), full).up);
        assert!((0.5..6.0).contains(&two), "{two}");
    }

    /// Thirty-five to forty-five degrees in a hard pull, up along the lift whichever way that is.
    #[test]
    fn a_hard_pull_looks_a_long_way_up() {
        for (bank, speed) in [(0.0, 200.0), (82.0, 200.0), (180.0, 190.0), (82.0, 250.0)] {
            let look = after(4.0, &jet(bank, 8.5, speed), At::Turn(Into::Full));
            assert!((33.0..45.0).contains(&to_deg(look.up)) && to_deg(look.right).abs() < 8.0, "{bank} {look:?}");
            let half = after(4.0, &jet(bank, 8.5, speed), At::Turn(Into::Some));
            assert!((half.up * 2.0 - look.up).abs() < 0.01);
            assert_eq!(after(4.0, &jet(bank, 8.5, speed), At::Turn(Into::Off)), Look::default());
        }
    }

    #[test]
    fn it_looks_into_a_roll_only_with_a_load_on() {
        let rolls = |g: f64, rate: f64| after(3.0, &JetFrame { rates: v3(rate, 0.0, 0.0), ..jet(0.0, g, 200.0) }, At::Turn(Into::Full)).right;
        assert!(rolls(4.0, 1.5) > deg(5.0) && rolls(4.0, -1.5) < -deg(5.0) && rolls(1.0, 3.0) == 0.0);
    }

    /// Quick to go, slower to come back, and never a jump or a swing past.
    #[test]
    fn it_moves_like_a_head() {
        let mut gaze = Gaze::default();
        let (hard, level) = (jet(82.0, 8.0, 210.0), jet(0.0, 1.0, 210.0));
        let goes = |gaze: &mut Gaze, jet: &JetFrame, until: &dyn Fn(f64) -> bool| {
            let (mut n, mut fastest, mut was) = (0, 0.0f64, gaze.look().up);
            while !until(gaze.look().up) {
                gaze.follow(jet, None, At::Turn(Into::Full), false, DT);
                fastest = fastest.max((gaze.look().up - was).abs() / DT);
                was = gaze.look().up;
                n += 1;
                assert!(n < 600);
            }
            (f64::from(n) * DT, fastest)
        };
        let most = after(5.0, &hard, At::Turn(Into::Full)).up;
        let out = goes(&mut gaze, &hard, &|up| up > 0.9 * most);
        let mut highest = 0.0f64;
        (0..200).for_each(|_| {
            gaze.follow(&hard, None, At::Turn(Into::Full), false, DT);
            highest = highest.max(gaze.look().up);
        });
        assert!(highest < most * 1.002, "it does not swing past");
        let back = goes(&mut gaze, &level, &|up| up < 0.1 * most);
        println!("out in {:.2} s at up to {:.0} degrees a second, back in {:.2} s at {:.0}", out.0, to_deg(out.1), back.0, to_deg(back.1));
        assert!(out.0 < 0.8 && back.0 > 1.8 * out.0 && back.0 < 2.0 && out.1 < 2.2 * PI / 2.0);
    }

    #[test]
    fn the_stick_is_a_little_ahead_of_the_jet() {
        let look = |pull: f64| {
            let mut gaze = Gaze::default();
            (0..60).for_each(|_| gaze.follow(&jet(60.0, 2.0, 200.0), Some(pull), At::Turn(Into::Full), false, DT));
            gaze.look().up
        };
        assert!(look(1.0) > look(0.0) + deg(4.0));
    }

    #[test]
    fn a_hand_has_it_at_once_and_gives_it_back_slowly() {
        let mut gaze = Gaze::default();
        let hard = jet(82.0, 8.0, 210.0);
        let mut run = |hand: bool, seconds: f64| {
            (0..(seconds / DT) as u32).for_each(|_| gaze.follow(&hard, None, At::Turn(Into::Full), hand, DT));
            gaze.look().up
        };
        let most = run(false, 4.0);
        assert!(run(true, 0.4) < 0.05 * most);
        assert!(run(false, 0.3) < 0.6 * most);
        assert!(run(false, 4.0) > 0.98 * most);
    }

    #[test]
    fn widths_go_round() {
        let mut seen = vec![WIDTHS.0];
        while seen.len() < 40 {
            let next = wider(*seen.last().unwrap(), 1, true);
            if next == WIDTHS.0 {
                break;
            }
            seen.push(next);
        }
        assert!(seen.len() == 11 && *seen.last().unwrap() == WIDTHS.1 && [true, false].iter().all(|f| seen.contains(&usual_width(*f, !*f)) && seen.contains(&usual_width(false, false))));
        assert!(seen.iter().all(|w| degrees(*w).starts_with(&format!("{w} "))));
        assert_eq!((wider(60, -1, false), wider(90, 1, false)), (60, 90));
    }
}
