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
/// A pull is a turn once it has been held: until the first of these he looks where the nose does, and by the second he looks all the way
/// into it, seconds. A tap moves the nose and nothing else.
const HELD: (f64, f64) = (0.25, 1.6);
/// The stick is let go when less than this is asked of it, and how much sooner a turn is forgotten than it was believed.
const LET_GO: (f64, f64) = (0.12, 1.5);
/// How quick a head is, going and coming back, for each second.
const QUICK: (f64, f64) = (5.0, 2.8);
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
    /// As above, keeping the lower rim of the combiner in the given field of view, degrees.
    ThroughGlass(Into, f64),
    /// Something that is watched, this far from straight ahead.
    Him(Look),
    /// Explicit lock responds faster than a glance. Yaw can pass through the tail.
    Lock(Look),
    Ahead,
}

#[derive(Clone, Copy, Debug)]
pub struct Gaze {
    now: Look,
    moves: Look,
    /// Last locked direction and elapsed time since release.
    returning: Option<(Look, f64)>,
    /// Extra focal length as a fraction of the usual focal length.
    focus: f64,
    /// Last cockpit projection and whether a lock, instrument check or return owns the zoom.
    lens: Option<(f64, bool)>,
    /// How long the load has been held, seconds.
    held: f64,
    /// How much of it is his and not the player's.
    his: f64,
}

impl Default for Gaze {
    fn default() -> Gaze {
        Gaze { now: Look::default(), moves: Look::default(), returning: None, focus: 0.0, lens: None, held: 0.0, his: 1.0 }
    }
}

/// Where the turn goes, from the way the jet goes now.
fn into_the_turn(jet: &JetFrame) -> Look {
    let speed = jet.vel.length();
    if speed < 30.0 || jet.g <= 1.0 {
        return Look::default();
    }
    let g = jet.g;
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
    /// Once for each picture. `pull` is the stick, -1..1, where there is one: it says that a pull is over, and never that one has begun.
    /// `hand` says that the player looks about himself.
    pub fn follow(&mut self, jet: &JetFrame, pull: Option<f64>, at: At, hand: bool, dt: f64) {
        let turns = jet.g > LOADS.0 && pull.is_none_or(|pull| pull > LET_GO.0);
        self.held = (self.held + if turns { dt } else { -LET_GO.1 * dt }).clamp(0.0, HELD.1);
        let to = match at {
            At::Ahead => Look::default(),
            At::Him(look) | At::Lock(look) => look,
            At::Turn(into) | At::ThroughGlass(into, _) => {
                let look = into_the_turn(jet);
                // From the forward eye the lower rim is 129 mm down at 499 mm.
                // Reserve 18 degrees below the nose, including room for buffet.
                // Only bound the spring target. A manual look, lock or release
                // can still travel the full arc without a jump at the rim.
                let mut up = look.up * into.share();
                if let At::ThroughGlass(_, width) = at {
                    use guns_core::units::deg;
                    // The view opens as the head rises. Solve for the angle
                    // where half that widened field just contains the rim.
                    let opening = deg(0.5 * crate::camera::PULLED) / MOST.up;
                    let limit = deg(0.5 * width - 18.0) / (1.0 - opening);
                    // The gentler setting keeps part of the panel in view too.
                    up = up.min(if into == Into::Some { limit * 2.0 / 3.0 } else { limit });
                }
                let rise = smoothstep(self.held, HELD.0, HELD.1);
                Look { right: look.right * into.share() * rise, up: up * rise }
            }
        };
        // A manual unlock is a command to face forward. The ordinary spring
        // for looking out of a turn takes over two seconds from six o'clock.
        if !matches!(at, At::Lock(_) | At::Ahead) { self.returning = None; }
        let steps = (dt * 60.0).ceil().clamp(1.0, 12.0);
        let tick = dt.min(0.2) / steps;
        for _ in 0..steps as u32 {
            if matches!(at, At::Lock(_)) {
                // Follow the short arc at ±180°. Limit the initial catch-up speed when
                // locking an aircraft already behind us, but keep up with a close pass.
                let yaw = guns_core::math::wrap_pi(to.right - self.now.right);
                let pitch = to.up - self.now.up;
                let distance = yaw.hypot(pitch);
                let share = lag(tick, 0.066).min(5.5 * tick / distance.max(1e-8));
                self.now.right = guns_core::math::wrap_pi(self.now.right + share * yaw);
                self.now.up += share * pitch;
                self.moves = Look::default();
                continue;
            }
            if let Some((from, elapsed)) = self.returning {
                let elapsed = elapsed + tick;
                let duration = 0.16 + 0.18 * from.right.hypot(from.up);
                let left = 1.0 - smoothstep(elapsed, 0.0, duration);
                self.now = Look { right: from.right * left, up: from.up * left };
                self.returning = (elapsed < duration).then_some((from, elapsed));
                continue;
            }
            turned(&mut self.now.right, &mut self.moves.right, to.right, dt.min(0.2) / steps);
            turned(&mut self.now.up, &mut self.moves.up, to.up, dt.min(0.2) / steps);
        }
        if matches!(at, At::Lock(_)) { self.returning = Some((self.now, 0.0)); }
        let (his, soon) = if hand { (0.0, HAND.0) } else { (1.0, HAND.1) };
        self.his = lerp(self.his, his, lag(dt, soon));
    }

    /// Only close in once the eye has caught up. Widen before the pass, when
    /// the pilot looks away or when a target goes below the head travel limit.
    pub(crate) fn focus_on(&mut self, relative: Option<V3>, dt: f64) {
        if relative.is_none() && self.focus == 0.0 { return; }
        let want = relative.map_or(0.0, |to| {
            let look = self.look();
            let axis = V3::from_heading(look.right, look.up);
            let error = axis.angle_to(to.unit_or(V3::FORWARD));
            0.8 * smoothstep(to.length(), 510.0, 960.0) * (1.0 - smoothstep(error, 0.06, 0.24))
        });
        let tau = if want > self.focus { 0.32 } else { 0.11 };
        self.focus = lerp(self.focus, want, lag(dt.min(0.2), tau));
        if self.focus < 0.001 { self.focus = 0.0; }
    }

    pub(crate) fn magnification(&self) -> f64 { 1.0 + self.focus }

    /// Limit changes to the image scale, including the switch between the
    /// narrow glass and wide search fields. One update per picture, no matter
    /// how many times the scene and the projected instruments read the lens.
    pub(crate) fn set_field(&mut self, requested: Option<f64>, limit_scale: bool, dt: f64) {
        use guns_core::math::{exp, tan};
        self.lens = requested.map(|field| {
            if let Some((old, moving)) = self.lens && (limit_scale || moving) {
                let extent = tan(old * 0.5);
                let ratio = exp(3.5 * dt.clamp(0.0, 0.1));
                let limit = field.clamp(2.0 * atan2(extent / ratio, 1.0), 2.0 * atan2(extent * ratio, 1.0));
                (limit, limit_scale || self.returning.is_some() || limit != field)
            } else { (field, limit_scale) }
        });
    }

    pub(crate) fn field(&self) -> Option<f64> {
        self.lens.and_then(|(field, moving)| moving.then_some(field))
    }

    pub(crate) fn returning_from_behind(&self) -> bool {
        self.returning.is_some() && self.look().right.abs() > guns_core::math::FRAC_PI_2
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
pub const WIDTHS: (u8, u8, u8) = (39, 90, 3);

/// How it is written.
pub fn degrees(width: u8) -> String {
    format!("{width} DEGREES")
}

/// Looking through the combiner and scanning over a shoulder share the same
/// eye. Change the lens for the entire scene, never the HUD alone.
pub(crate) fn scan_width(forward: u8, wide: u8, hand: Look, gaze: Look) -> f64 {
    use guns_core::units::deg;
    let scan = smoothstep(hand.right.abs().max(hand.up.abs()), deg(10.0), deg(58.0));
    // During automatic look into a pull, open early enough to keep the sill.
    let pull = smoothstep(gaze.up, 0.0, deg(20.0));
    let turn = smoothstep(gaze.right.abs(), deg(10.0), deg(58.0));
    lerp(f64::from(forward), f64::from(wide), scan.max(pull).max(turn))
}

/// Settle on the fitted panel at full downward travel. The Eagle display centre
/// is 397 mm below and 478 mm ahead of the nominal eye. The pilot leans
/// forward a little while looking down. Keep the wings free to either side.
pub(crate) fn read_panel(look: &mut Look, width: f64, viper: bool, aspect: f64) -> f64 {
    use guns_core::units::deg;
    let down = -look.up;
    let side = 1.0 - smoothstep(look.right.abs(), deg(12.0), deg(36.0));
    let start = deg(if viper { 41.0 } else { 34.0 });
    if down <= start || side == 0.0 { return width; }
    // Unit slope at entry, zero at the stop. The pilot can hold the key
    // or the stick against its stop without balancing at an exact angle.
    let travel = ((down - deg(41.0)) / deg(22.0)).min(1.0);
    let nod = ((down - start) / deg(16.0)).min(1.0);
    let centre = start + deg(8.0) * nod * (2.0 - nod);
    look.up = lerp(look.up, -centre, side);
    // Include the outboard repeaters at desktop aspect ratios.
    let field = if viper { 34.0 } else { (2.0*atan2(0.64,aspect)).to_degrees().clamp(40.,78.) };
    lerp(width, field, side * smoothstep(travel, 0.0, 1.0))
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
    use guns_core::units::{deg, to_deg};
    use guns_core::v3;

    const DT: f64 = 1.0 / 60.0;

    #[test]
    fn panel_stop_matches_the_fitted_instruments() {
        for (viper, aspect, pitch, field) in [
            (true, 16./9., 49., 34.),
            (false, 16./9., 42., 40.),
            (false, 4./3., 42., 51.),
        ] {
            let mut look = Look { right: 0., up: -deg(85.) };
            let width = read_panel(&mut look, 70., viper, aspect);
            assert!((to_deg(look.up) + pitch).abs() < 0.01);
            assert_eq!(width.round(), field);
        }
    }

    #[test]
    fn lock_follows_the_short_arc_across_the_tail() {
        let plane = jet(0.0, 1.0, 240.0);
        for hz in [30, 60, 120] {
            for side in [-1.0, 1.0] {
                let mut gaze = Gaze::default();
                let aim = |angle| At::Lock(Look { right: deg(angle * side), up: 0.0 });
                for _ in 0..hz {
                    gaze.follow(&plane, None, aim(165.0), false, 1.0 / hz as f64);
                }
                for _ in 0..hz / 2 {
                    let last = gaze.look().right;
                    gaze.follow(&plane, None, aim(-165.0), false, 1.0 / hz as f64);
                    assert!(gaze.look().right.abs() > deg(160.0));
                    let delta = guns_core::math::wrap_pi(gaze.look().right - last);
                    assert!(delta.abs() * hz as f64 <= 5.501);
                }
                assert!((gaze.look().right + side * deg(165.0)).abs() < deg(1.0));
            }
        }
    }

    #[test]
    fn focus_waits_for_the_target_and_yields_to_a_close_pass() {
        let mut gaze = Gaze::default();
        for _ in 0..120 { gaze.focus_on(Some(V3::RIGHT * 1500.0), DT); }
        assert_eq!(gaze.magnification(), 1.0);
        for _ in 0..120 { gaze.focus_on(Some(V3::FORWARD * 1500.0), DT); }
        assert!((1.75..=1.8).contains(&gaze.magnification()));
        for _ in 0..60 { gaze.focus_on(Some(V3::FORWARD * 350.0), DT); }
        assert!(gaze.magnification() < 1.01);
        for _ in 0..60 { gaze.focus_on(None, DT); }
        assert_eq!(gaze.magnification(), 1.0);
    }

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
        assert!(out.0 < 2.0 && back.0 > 0.7 && back.0 < 2.0 && out.1 < deg(50.0));
    }

    /// The load alone turns his head, however hard the stick is held; and when the stick is let go a load that lasts a moment longer does not.
    #[test]
    fn the_stick_does_not_turn_his_head() {
        let look = |pull: Option<f64>, load: f64| {
            let mut gaze = Gaze::default();
            (0..120).for_each(|_| gaze.follow(&jet(60.0, load, 200.0), pull, At::Turn(Into::Full), false, DT));
            gaze.look().up
        };
        assert_eq!((look(Some(1.0), 5.0), look(Some(1.0), 1.0)), (look(None, 5.0), 0.0));
        assert!(look(Some(0.4), 5.0) > deg(15.0) && look(Some(0.0), 5.0) == 0.0);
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
        assert_eq!(seen, (39..=90).step_by(3).collect::<Vec<u8>>());
        assert!([true, false].iter().all(|f| seen.contains(&usual_width(*f, !*f)) && seen.contains(&usual_width(false, false))));
        assert!(seen.iter().all(|w| degrees(*w).starts_with(&format!("{w} "))));
        assert_eq!((wider(39, -1, false), wider(90, 1, false)), (39, 90));
    }
}
