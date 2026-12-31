//! Optical look is presentation only. Both camera adapters send radians, positive right and up.
//! Keep the last neutral through a short dropout, then ease home without taking the stick.
use crate::hands::Look;
use guns_core::math::lag;
use guns_core::units::deg;

#[derive(Default)]
pub(crate) struct HeadPose {
    neutral: Option<Look>,
    target: Look,
    now: Look,
    age: f64,
    candidate: Option<(Look, f64)>,
    recovering: bool,
    steady: bool,
}

const LOST: f64 = 0.25;
// A missed picture at low rates need not move a settled view. A different
// direction still needs two observations after the normal loss deadline.
const GRACE: f64 = 0.10;

fn axis(angle: f64, limit: f64) -> f64 {
    let beyond = (angle.abs() - deg(1.5)).max(0.0);
    angle.signum() * (beyond * (2.0 + 10.0 * beyond)).min(deg(limit))
}

impl HeadPose {
    pub fn sample(&mut self, right: f64, up: f64) {
        if !right.is_finite() || !up.is_finite() || right.abs() > 1.6 || up.abs() > 1.6 {
            return;
        }
        let pose = Look { right, up };
        let zero = self.neutral.unwrap_or(pose);
        let target = Look { right: axis(right - zero.right, 165.0), up: axis(up - zero.up, 85.0) };
        let (dx, dy) = (target.right - self.target.right, target.up - self.target.up);
        let same = dx * dx + dy * dy < deg(3.0) * deg(3.0);
        if self.neutral.is_some() && self.age >= LOST && !(self.steady && self.age < LOST + GRACE && same) {
            // After a gap a single bad detection can point the camera aft.
            // Compare unamplified angles and keep easing home until confirmed.
            let previous = self.candidate.replace((pose, self.age));
            let Some((last, at)) = previous else { return };
            if self.age - at >= LOST || (right - last.right).abs() > deg(12.0) || (up - last.up).abs() > deg(12.0) {
                return;
            }
            self.recovering = true;
        }
        self.candidate = None;
        self.steady = self.neutral.is_some() && same && self.fresh();
        self.neutral = Some(zero);
        self.target = target;
        self.age = 0.0;
    }

    /// A missed face is not permission to turn the camera toward the runway.
    /// Both camera adapters and mouse look reset the reference on release.
    pub fn engaged(&self) -> bool { self.neutral.is_some() }

    fn fresh(&self) -> bool {
        self.age < LOST || self.steady && self.age < LOST + GRACE
    }

    pub fn advance(&mut self, dt: f64) {
        self.age += dt;
        let fresh = self.fresh();
        let goal = if fresh { self.target } else { Look::default() };
        let mut mix = lag(dt, if fresh { 0.065 } else { 0.15 });
        if self.recovering && fresh && dt > 0.0 {
            // Limit the first sweep back to the pilot's gaze. Use one gain
            // for both axes so a diagonal look follows the same path.
            let gap = (goal.right - self.now.right).abs().max((goal.up - self.now.up).abs());
            let step = deg(540.0) * dt;
            if gap * mix > step { mix = step / gap; } else { self.recovering = false; }
        }
        self.now.right += (goal.right - self.now.right) * mix;
        self.now.up += (goal.up - self.now.up) * mix;
    }

    pub fn view(&self, other: Look, locked: bool) -> Option<Look> {
        (self.neutral.is_some()
            && !locked
            && other == Look::default()
            && (self.fresh() || self.now.right.abs() + self.now.up.abs() > 0.001))
            .then_some(self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_recent_matching_samples_end_a_dropout() {
        for hz in [30, 60, 120] {
            let mut pose = HeadPose::default();
            let ahead = Look::default();
            pose.advance(3.0);
            pose.sample(0.1, 0.1);
            pose.advance(0.3);
            pose.sample(0.6, 0.3);
            pose.advance(0.3);
            pose.sample(0.6, 0.3);
            pose.advance(0.03);
            assert_eq!(pose.view(ahead, false), None);
            pose.sample(0.61, 0.3);
            let dt = 1.0 / f64::from(hz);
            pose.advance(dt);
            let first = pose.view(ahead, false).unwrap();
            assert!((first.right - deg(540.0) * dt).abs() < 1e-8 && first.up > 0.0);
            for _ in 0..hz / 2 {
                pose.sample(0.61, 0.3);
                pose.advance(dt);
            }
            assert!(pose.now.right > deg(160.0));
            assert!(!pose.recovering);
            assert_eq!(pose.neutral, Some(Look { right: 0.1, up: 0.1 }));
        }
    }

    #[test]
    fn a_steady_look_bridges_one_slow_frame_but_never_confirms_a_stray_turn() {
        let mut pose = HeadPose::default();
        pose.sample(0.0, 0.0);
        for _ in 0..12 {
            pose.sample(0.32, 0.0);
            pose.advance(0.05);
        }
        let held = pose.now.right;
        assert!(held > deg(80.0));
        for gap in [0.259, 0.286, 0.30] {
            for _ in 0..20 { pose.advance(gap / 20.0); }
            assert!((pose.now.right - held).abs() < deg(0.1));
            pose.sample(0.32, 0.0);
        }
        pose.advance(0.27);
        pose.sample(-0.4, 0.0);
        pose.advance(0.04);
        assert!((pose.now.right - held).abs() < deg(0.1));
        pose.advance(0.1);
        assert!(pose.now.right > 0.0 && pose.now.right < held * 0.7);
        pose.advance(2.0);
        assert_eq!(pose.view(Look::default(), false), None);
    }

    #[test]
    fn centre_turn_override_and_loss() {
        let mut pose = HeadPose::default();
        let ahead = Look::default();
        pose.sample(0.12, -0.1);
        pose.sample(0.13, -0.11);
        pose.advance(0.1);
        assert_eq!(pose.view(ahead, false), Some(ahead));
        pose.sample(0.65, 0.2);
        pose.advance(0.2);
        let turn = pose.view(ahead, false).unwrap();
        assert!(turn.right > deg(145.0) && turn.right <= deg(165.0) && turn.up > 0.0);
        assert_eq!(pose.view(ahead, true), None);
        let hand = Look { right: -1.0, up: 0.0 };
        assert_eq!(pose.view(hand, false), None);
        pose.sample(f64::NAN, 0.0);
        pose.advance(2.0);
        assert_eq!(pose.view(ahead, false), None);
    }
}
