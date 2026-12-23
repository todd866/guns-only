//! Steering by tilting the phone: what its sensors say, made into a stick.
//!
//! The phone is the stick. Its right edge down is right, and its top edge toward the player is back. Where it is held
//! when the player begins is the middle. All of it is worked out in the screen's own axes from which way is up, so
//! it does not matter which way round the picture is, whether that is locked, or whether the player sits, stands or
//! lies on their back with the phone overhead. Turning round in a chair does nothing.
//!
//! Lying on one's side is the exception. There, bringing the top edge nearer turns the phone round the very line
//! that up lies along, and up says nothing about it. So from there it goes by how far the phone has turned since the
//! middle was taken, which its gyroscope knows. That may creep over many minutes; CENTRE puts it right.

use guns_core::math::{PI, asin, atan2, cos, exp, remainder, sin, sq, TAU};
use guns_core::units::{deg, to_deg};

/// What the browser says, as it says it: seconds on any clock, the three angles of its `deviceorientation` in degrees,
/// and how far the picture is turned from the way the phone was made to be held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub time: f64,
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
    pub turned: f64,
}

/// Tilt from the middle that does nothing, and tilt that is all of the stick, degrees.
pub const DEAD: f64 = 1.5;
pub const FULL: f64 = 25.0;
/// Seconds to hold still while the middle is taken. The press that began it has jogged the phone.
const SETTLE: f64 = 0.25;
/// Beyond this, the player lies on their side.
const ON_ITS_SIDE: f64 = 0.87;

/// The phone's own axes, right, up the screen and out of it, as they lie in the world: rows are east, north and up.
type Axes = [[f64; 3]; 3];

fn axes(r: &Reading) -> Axes {
    let [(sa, ca), (sb, cb), (sg, cg)] = [r.alpha, r.beta, r.gamma].map(|a| (sin(deg(a)), cos(deg(a))));
    let phone = [
        [ca * cg - sa * sb * sg, -sa * cb, ca * sg + sa * sb * cg],
        [sa * cg + ca * sb * sg, ca * cb, sa * sg - ca * sb * cg],
        [-cb * sg, sb, cb * cg],
    ];
    // And the picture's, which is turned on the glass.
    let (s, c) = (sin(deg(r.turned)), cos(deg(r.turned)));
    phone.map(|[x, y, z]| [c * x - s * y, s * x + c * y, z])
}

/// Right and back from the middle, radians.
fn from_middle(middle: &Axes, now: &Axes) -> [f64; 2] {
    let ([x0, y0, z0], [x, y, z]) = (middle[2], now[2]);
    if x0.abs() < ON_ITS_SIDE {
        // Up leans the same way for a wheel to the right as for a right edge that goes away from the player, but not when
        // the phone looks down at them. There the edge counts, which is how it is done with the arms in the air.
        let way = if y0.abs() > z0.abs() { y0 } else { z0 }.signum();
        return [way * (asin(-x.clamp(-1.0, 1.0)) - asin(-x0)), remainder(atan2(z0, y0) - atan2(z, y), TAU)];
    }
    // The turn from the one to the other, in the picture's axes.
    let turn = |i: usize, j: usize| (0..3).map(|k| middle[k][i] * now[k][j] - middle[k][j] * now[k][i]).sum::<f64>() * 0.5;
    [asin(turn(0, 1).clamp(-1.0, 1.0)), asin(turn(2, 1).clamp(-1.0, 1.0))]
}

/// Takes the shake of a hand out of an angle and little else. The faster the hand means to move, the less it does.
#[derive(Clone, Copy, Debug, Default)]
struct Steady {
    value: f64,
    last: f64,
    rate: f64,
}

/// What gets through, in hertz: at rest, and what is added for a phone turning at [`MEANT`] degrees a second. A shake
/// turns it as fast but there and back, and what is noticed in [`NOTICES`] hertz of that is little.
const AT_REST: f64 = 2.0;
const MOVING: f64 = 16.0;
const MEANT: f64 = 20.0;
const MOST: f64 = 40.0;
const NOTICES: f64 = 3.0;

impl Steady {
    fn feel(&mut self, angle: f64, dt: f64) {
        let share = |hertz: f64| 1.0 - exp(-2.0 * PI * hertz * dt);
        self.rate += ((angle - self.last) / dt - self.rate) * share(NOTICES);
        self.last = angle;
        let hertz = (AT_REST + MOVING * sq(to_deg(self.rate) / MEANT)).min(MOST);
        self.value += (angle - self.value) * share(hertz);
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tilt {
    middle: Option<Axes>,
    turned: f64,
    /// Seconds of holding still that are left.
    settling: f64,
    time: Option<f64>,
    right: Steady,
    back: Steady,
}

impl Tilt {
    /// One reading, as soon as it comes.
    pub fn feel(&mut self, reading: &Reading) {
        if [reading.time, reading.alpha, reading.beta, reading.gamma, reading.turned].iter().any(|v| !v.is_finite()) {
            return;
        }
        let dt = self.time.map_or(0.0, |t| reading.time - t);
        self.time = Some(reading.time);
        if self.middle.is_some() && self.turned != reading.turned {
            // The picture has turned over, and with it the way the phone is held.
            self.centre();
        }
        self.turned = reading.turned;
        let now = axes(reading);
        // After a gap, what was known is of no use.
        if self.middle.is_none() || self.settling > 0.0 || dt > 1.0 {
            self.settling -= dt.clamp(0.0, 0.1);
            self.middle = Some(now);
            (self.right, self.back) = (Steady::default(), Steady::default());
            return;
        }
        if dt <= 0.0 {
            return;
        }
        let [right, back] = from_middle(self.middle.as_ref().unwrap_or(&now), &now);
        self.right.feel(right, dt);
        self.back.feel(back, dt);
    }

    /// However it is held in a moment is the middle.
    pub fn centre(&mut self) {
        self.settling = SETTLE;
        (self.right, self.back) = (Steady::default(), Steady::default());
    }

    /// Nothing has come for a while, or it has been switched off.
    pub fn forget(&mut self) {
        *self = Tilt::default();
    }

    /// Whether there is anything to steer by.
    pub fn is_felt(&self) -> bool {
        self.middle.is_some()
    }

    /// Tilt from the middle, right and back, degrees.
    pub fn angles(&self) -> [f64; 2] {
        [to_deg(self.right.value), to_deg(self.back.value)]
    }

    /// The same as a stick, -1..1: right, and away from the player, as [`guns_core::DeviceInput::left`] has it.
    pub fn stick(&self) -> [f32; 2] {
        let [right, back] = self.angles();
        let far = (sq(right) + sq(back)).sqrt();
        if far <= DEAD {
            return [0.0; 2];
        }
        let share = ((far - DEAD) / (FULL - DEAD)).min(1.0) / far;
        [(right * share) as f32, (-back * share) as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 1.0 / 60.0;

    /// Turn a phone about its own picture's axes: right edge down, top edge nearer, and as a wheel to the right.
    fn tilted(held: &Axes, right: f64, back: f64, wheel: f64) -> Axes {
        let turn = |m: &Axes, i: usize, j: usize, a: f64| {
            // Column i goes toward column j.
            m.map(|row| {
                let mut out = row;
                out[i] = row[i] * cos(a) + row[j] * sin(a);
                out[j] = row[j] * cos(a) - row[i] * sin(a);
                out
            })
        };
        // x goes into the glass, y comes out of it, and x goes down the picture.
        let m = turn(held, 0, 2, -deg(right));
        let m = turn(&m, 1, 2, deg(back));
        turn(&m, 0, 1, -deg(wheel))
    }

    /// The angles a browser would give for it.
    fn reading(picture: &Axes, turned: f64, time: f64) -> Reading {
        let (s, c) = (sin(deg(turned)), cos(deg(turned)));
        let m = picture.map(|[x, y, z]| [c * x + s * y, c * y - s * x, z]);
        let beta = asin(m[2][1].clamp(-1.0, 1.0));
        Reading {
            time,
            alpha: to_deg(atan2(-m[0][1], m[1][1])),
            beta: to_deg(beta),
            gamma: to_deg(atan2(-m[2][0], m[2][2])),
            turned,
        }
    }

    /// Ways to hold it, by the picture: right, up it, and out of it, in the world.
    fn holds() -> [(&'static str, Axes); 6] {
        let flat = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        [
            ("flat on a table", flat),
            ("in the lap", tilted(&flat, 0.0, 35.0, 0.0)),
            ("sitting up", tilted(&flat, 0.0, 70.0, 0.0)),
            ("overhead, on one's back", tilted(&flat, 0.0, 150.0, 0.0)),
            ("a little askew", tilted(&flat, 12.0, 50.0, -10.0)),
            ("lying on one's side", tilted(&flat, 0.0, 90.0, 90.0)),
        ]
    }

    fn hold(tilt: &mut Tilt, time: &mut f64, seconds: f64, turned: f64, held: impl Fn(f64) -> Axes) {
        let from = *time;
        for _ in 0..(seconds / RATE).round() as u32 {
            *time += RATE;
            tilt.feel(&reading(&held(*time - from), turned, *time));
        }
    }

    #[test]
    fn right_is_right_and_near_is_back_however_it_is_held_and_whichever_way_round_the_picture_is() {
        for (what, held) in holds() {
            for turned in [0.0, 90.0, 180.0, 270.0] {
                let (mut tilt, mut time) = (Tilt::default(), 5.0);
                hold(&mut tilt, &mut time, 0.6, turned, |_| held);
                assert_eq!(tilt.stick(), [0.0; 2], "{what} {turned}");
                // Upright it is turned like a wheel, and flat it is tipped. Overhead and in the lap, both will do.
                let up = held[2];
                let on_its_side = up[0].abs() > ON_ITS_SIDE;
                let wheel = on_its_side || up[1].abs() > up[2].abs();
                let (tip, spin) = if wheel { (0.0, 14.0) } else { (14.0, 0.0) };
                hold(&mut tilt, &mut time, 0.6, turned, |_| tilted(&held, tip, 0.0, spin));
                let [right, back] = tilt.angles();
                assert!((6.0..15.0).contains(&right) && back.abs() < 5.0, "{what} {turned}: right {right:.1} back {back:.1}");
                hold(&mut tilt, &mut time, 0.6, turned, |_| tilted(&held, 0.0, 14.0, 0.0));
                let [right, back] = tilt.angles();
                assert!((12.0..15.5).contains(&back) && right.abs() < 3.0, "{what} {turned}: right {right:.1} back {back:.1}");
                hold(&mut tilt, &mut time, 0.6, turned, |_| tilted(&held, 0.0, -30.0, 0.0));
                assert!(tilt.stick()[1] > 0.99, "{what} {turned}: away is forward: {:?}", tilt.stick());
            }
        }
    }

    #[test]
    fn turning_round_in_a_chair_does_nothing() {
        for (what, held) in &holds()[..5] {
            let (mut tilt, mut time) = (Tilt::default(), 0.0);
            hold(&mut tilt, &mut time, 4.0, 90.0, |t| {
                let a = 0.8 * t;
                let [e, n, u] = *held;
                let row = |p: f64, q: f64| std::array::from_fn(|i| p * e[i] + q * n[i]);
                [row(cos(a), -sin(a)), row(sin(a), cos(a)), u]
            });
            assert_eq!(tilt.stick(), [0.0; 2], "{what}: {:?}", tilt.angles());
        }
    }

    #[test]
    fn a_new_middle_is_taken_when_asked_and_when_the_picture_turns_over() {
        let held = holds()[1].1;
        let (mut tilt, mut time) = (Tilt::default(), 0.0);
        hold(&mut tilt, &mut time, 0.5, 90.0, |_| held);
        let leaning = tilted(&held, 10.0, 8.0, 0.0);
        hold(&mut tilt, &mut time, 0.5, 90.0, |_| leaning);
        assert!(tilt.stick()[0] > 0.2);
        tilt.centre();
        assert_eq!(tilt.stick(), [0.0; 2], "at once");
        hold(&mut tilt, &mut time, 0.5, 90.0, |_| leaning);
        assert_eq!(tilt.stick(), [0.0; 2], "and it stays");
        hold(&mut tilt, &mut time, 0.5, 90.0, |_| held);
        assert!(tilt.stick()[0] < -0.2 && tilt.stick()[1] > 0.1);
        hold(&mut tilt, &mut time, 0.5, 270.0, |_| held);
        assert_eq!(tilt.stick(), [0.0; 2]);
    }

    #[test]
    fn it_is_fine_near_the_middle_and_all_there_at_twenty_five_degrees() {
        let held = holds()[1].1;
        let at = |angle: f64| {
            let (mut tilt, mut time) = (Tilt::default(), 0.0);
            hold(&mut tilt, &mut time, 0.5, 90.0, |_| held);
            hold(&mut tilt, &mut time, 1.0, 90.0, |_| tilted(&held, 0.0, angle, 0.0));
            -tilt.stick()[1]
        };
        assert_eq!(at(1.4), 0.0);
        assert!((0.0..0.05).contains(&at(2.0)) && (0.4..0.55).contains(&at(12.5)) && at(24.0) < 0.99 && at(26.0) > 0.99);
    }

    /// What a hand does to it: a shake of a quarter of a degree at nine a second. Then a quick, meant tilt, and how
    /// long after the phone the stick arrives.
    #[test]
    fn the_shake_goes_and_the_lag_is_small() {
        let held = holds()[1].1;
        let shake = |t: f64| 0.25 * sin(TAU * 9.0 * t);
        let (mut tilt, mut time) = (Tilt::default(), 0.0);
        hold(&mut tilt, &mut time, 0.5, 90.0, |_| held);
        hold(&mut tilt, &mut time, 0.7, 90.0, |t| tilted(&held, 0.0, 10.0 + shake(t), 0.0));
        let (mut most, mut least) = (f64::MIN, f64::MAX);
        for i in 0..120 {
            hold(&mut tilt, &mut time, RATE, 90.0, |_| tilted(&held, 0.0, 10.0 + shake(f64::from(i) * RATE), 0.0));
            (most, least) = (most.max(tilt.angles()[1]), least.min(tilt.angles()[1]));
        }
        println!("a shake of 0.50 degrees from end to end leaves {:.2}", most - least);
        assert!(most - least < 0.2, "{}", most - least);

        for (far, takes) in [(15.0, 0.15), (15.0, 0.30), (6.0, 0.25), (3.0, 0.30), (2.0, 0.40)] {
            let (mut tilt, mut time) = (Tilt::default(), 0.0);
            hold(&mut tilt, &mut time, 0.5, 90.0, |_| held);
            // As a hand moves: gently away and gently there.
            let place = |t: f64| {
                let x = (t / takes).clamp(0.0, 1.0);
                far * x * x * x * (10.0 - 15.0 * x + 6.0 * x * x)
            };
            let passes = |angle: &dyn Fn(f64) -> f64| (0..2_000).map(|i| f64::from(i) * 0.0005).find(|t| angle(*t) >= far * 0.5);
            let phone = passes(&place).unwrap();
            let mut seen = vec![(0.0, 0.0)];
            for i in 1..60 {
                let t = f64::from(i) * RATE;
                hold(&mut tilt, &mut time, RATE, 90.0, |_| tilted(&held, 0.0, place(t), 0.0));
                seen.push((t, tilt.angles()[1]));
            }
            let stick = seen.windows(2).find(|w| w[1].1 >= far * 0.5).map(|w| w[0].0 + (w[1].0 - w[0].0) * (far * 0.5 - w[0].1) / (w[1].1 - w[0].1)).unwrap();
            println!("{far} degrees in {takes} s: the stick is half way there {:.0} ms after the phone", (stick - phone) * 1e3);
            assert!(stick - phone < 0.035, "{}", stick - phone);
        }
    }

    #[test]
    fn nonsense_and_silence_are_survived() {
        let mut tilt = Tilt::default();
        assert!(!tilt.is_felt());
        tilt.feel(&Reading { alpha: f64::NAN, ..Default::default() });
        assert!(!tilt.is_felt() && tilt.stick() == [0.0; 2]);
        tilt.feel(&Reading { time: 1.0, beta: 40.0, ..Default::default() });
        tilt.feel(&Reading { time: 1.0, beta: 40.0, ..Default::default() });
        // A minute later it is held in quite another way.
        tilt.feel(&Reading { time: 60.0, beta: 80.0, ..Default::default() });
        assert!(tilt.is_felt() && tilt.stick() == [0.0; 2]);
    }
}
