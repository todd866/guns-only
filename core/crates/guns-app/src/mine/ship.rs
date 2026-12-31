//! A one-person pod: a ball with a thruster on each of six sides and a flight computer. A hand, a script and a computer pilot
//! all come down to one [`Input`] a tick, and the computer says what the thrusters do with it.
//!
//! In space nothing slows a pod down, so the computer keeps a speed for whoever is in it: the trigger adds to it and letting
//! go leaves it as it is. It wants that speed along the nose, and a share of a slower one along each side for the second stick.
//! Each thruster is asked for the difference between what there is and what is wanted along its own line, and never for more
//! than it has. So the way the pod goes swings round after the nose as fast as the side thrusters can bring it, a slide that is
//! let go settles, and the brake takes the kept speed down through a standstill to a slow walk backwards. A load makes every
//! one of these slower and none of them different.
//!
//! How fast it may go belongs to the place: [`Place`]. Narrow places are slower than open ones, and the computer will not let
//! it go faster than it could stop from before the first rock along its way, unless the trigger is held through that.

use crate::mine::table;
use guns_core::math::exp;
use guns_core::{DT, Quat, V3, v3};
use table::ship as n;

/// What is asked of a pod for one tick. The four sticks are -1..1: pitch, yaw and roll bring the nose up, take it right and
/// put its right side down; right and up slide it that way. The two triggers are 0..1: thrust adds to the kept speed ahead,
/// and the brake takes it down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub thrust: f64,
    pub brake: f64,
    /// Direct forward/backward velocity request (-1..1) when `direct` is true; letting go stops the pod.
    pub ahead: f64,
    /// When true, `ahead` commands forward/backward speed directly and releasing the stick stops the pod
    /// (3D-shooter handling) instead of keeping cruise speed like a drifting spacecraft.
    pub direct: bool,
    pub right: f64,
    pub up: f64,
    pub pitch: f64,
    pub yaw: f64,
    pub roll: f64,
    pub fire: bool,
    /// Change gun this tick.
    pub change: bool,
    /// The most a shot may be bent toward what it is pointed at, radians. The remote's scheme allows some.
    pub bend: f64,
}

impl Input {
    /// The sticks kept to their range (pitch/yaw allow up to 1.6 for pod look sensitivity > 100%).
    pub fn tidy(self) -> Input {
        let each = |v: V3| v3(v.x.clamp(-1.0, 1.0), v.y.clamp(-1.0, 1.0), v.z.clamp(-1.0, 1.0));
        let go = each(v3(self.right, self.up, 0.0));
        let turn = each(v3(0.0, self.roll, self.ahead));
        Input {
            right: go.x,
            up: go.y,
            pitch: self.pitch.clamp(-1.6, 1.6),
            yaw: self.yaw.clamp(-1.6, 1.6),
            roll: turn.y,
            ahead: turn.z,
            thrust: self.thrust.clamp(0.0, 1.0),
            brake: self.brake.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Whether nothing is asked of the thrusters.
    pub fn idle(&self) -> bool {
        self.thrust == 0.0 && self.brake == 0.0 && self.ahead == 0.0 && self.right == 0.0 && self.up == 0.0
    }
}

/// Where a pod is, as its computer needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The most it may go ahead here, m/s.
    pub top: f64,
    /// How far it is from its middle to the first rock along the way it is going, metres; nothing, if there is none within
    /// reach. The computer keeps it to a speed it could stop from in that distance.
    pub clear: Option<f64>,
    /// What the world alone gives it, m/s2: the pull of a rock, or nothing. It leans against that as against any other
    /// difference from the speed that is wanted.
    pub pull: V3,
}

impl Place {
    /// Open sky, with nothing to hit and nothing pulling.
    pub const OPEN: Place = Place { top: table::space::OPEN, clear: None, pull: V3::ZERO };

    /// The most it may go ahead in a place this clear, m/s: a narrow passage, a haulage tunnel, a cavern and the open, each
    /// fading into the next. `clear` is metres from the pod's middle to the nearest wall.
    pub fn top(clear: f64) -> f64 {
        use table::space as s;
        let between = |(from, slow): (f64, f64), (to, fast): (f64, f64)| {
            let share = ((clear - from) / (to - from)).clamp(0.0, 1.0);
            slow + (fast - slow) * share * share * (3.0 - 2.0 * share)
        };
        between((s::PASSAGE_CLEAR, s::PASSAGE), (s::HAULAGE_CLEAR, s::HAULAGE)) + between((s::HAULAGE_CLEAR, 0.0), (s::CAVERN_CLEAR, s::CAVERN - s::HAULAGE))
            + between((s::CAVERN_CLEAR, 0.0), (s::OPEN_CLEAR, s::OPEN - s::CAVERN))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    pub pos: V3,
    /// Metres a second, in the world.
    pub vel: V3,
    /// Which way is ahead, up and right.
    pub att: Quat,
    /// How fast the nose is coming up, going right, and the right side going down: radians a second.
    pub spin: V3,
    /// Kilograms, with all that is aboard.
    pub mass: f64,
    /// How hard each thruster fired this tick, 0..1: right, left, up, down, ahead, back. It is for the picture.
    pub jets: [f64; 6],
    /// The speed the computer is keeping along the nose, m/s: negative while it walks backwards.
    pub hold: f64,
    /// Seconds the trigger has been held all the way while the computer was holding it back.
    held: f64,
}

impl Ship {
    /// Standing still here, this way round, with somebody in it and nothing aboard.
    pub fn new(pos: V3, att: Quat) -> Ship {
        Ship { pos, vel: V3::ZERO, att: att.normalized(), spin: V3::ZERO, mass: n::MASS, jets: [0.0; 6], hold: 0.0, held: 0.0 }
    }

    /// How fast it goes along each of its own lines: right, up and ahead.
    pub fn own(&self) -> V3 {
        self.att.unrotate(self.vel)
    }

    /// The speed it keeps, after the rock has taken some: a wall costs speed, and what is left is what is kept.
    pub fn struck(&mut self) {
        self.hold = self.own().z;
    }

    /// One tick.
    pub fn step(&mut self, input: &Input, place: &Place) {
        let input = input.tidy();
        let heft = self.mass / n::MASS;
        let push = [n::SIDE_PUSH, n::SIDE_PUSH, n::AHEAD_PUSH].map(|a| a / heft);
        self.turn(&input, heft);
        self.keep(&input, place, push[2]);
        // What is wanted along its own three lines, and how far off each is. The frame is the pod's at the end of the tick, so
        // that a nose that has turned finds its old way of going now lying sideways, and sets the side thrusters on it.
        let side = place.top * n::SIDE / n::AHEAD;
        let want = [input.right * side, input.up * side, self.hold];
        let was = self.vel;
        let old = rows(self.att.unrotate(was));
        let (mut now, mut asked) = ([0.0; 3], [0.0; 3]);
        for k in 0..3 {
            let most = push[k] * DT;
            let by = (want[k] - old[k]).clamp(-most, most);
            (now[k], asked[k]) = (old[k] + by, by / most);
        }
        self.vel = self.att.rotate(v3(now[0], now[1], now[2])) + place.pull * DT;
        self.pos += (was + self.vel) * (0.5 * DT);
        self.show_thrust(asked);
    }

    pub(super) fn show_thrust(&mut self, asked:[f64;3]) {
        self.jets = [asked[0].max(0.0), (-asked[0]).max(0.0), asked[1].max(0.0), (-asked[1]).max(0.0), asked[2].max(0.0), (-asked[2]).max(0.0)];
    }

    /// The kept speed: either direct 3D-shooter stick velocity (stops when let go) or cruise-hold trigger/brake.
    fn keep(&mut self, input: &Input, place: &Place, push: f64) {
        // A speed it could stop from in the distance to what is ahead: four fifths of the thrust squared into it.
        let stop = place.clear.map_or(place.top, |clear| (2.0 * push * (clear - n::ROUND).max(0.0)).sqrt()).min(place.top);
        if input.direct {
            let binding = input.ahead > 0.0 && stop < self.hold + 1e-9;
            self.held = if binding && input.ahead >= n::HELD && input.brake == 0.0 { self.held + DT } else { 0.0 };
            let cap = if self.held >= n::HOLD { place.top } else { stop };
            let side = place.top * n::SIDE / n::AHEAD;
            self.hold = if input.brake > 0.0 || input.ahead == 0.0 {
                0.0
            } else if input.ahead > 0.0 {
                (input.ahead * place.top).min(cap)
            } else {
                input.ahead * side
            };
            return;
        }
        let binding = stop < self.hold + 1e-9;
        self.held = if binding && input.thrust >= n::HELD && input.brake == 0.0 { self.held + DT } else { 0.0 };
        let cap = if self.held >= n::HOLD { place.top } else { stop };
        if input.brake > 0.0 {
            // To a standstill at all the thrusters have; held past that, backwards and slowly.
            self.hold = if self.hold > 0.0 { (self.hold - input.brake * push * DT).max(0.0) } else { (self.hold - input.brake * n::BACK_PUSH * DT * n::MASS / self.mass).max(-n::BACK * input.brake) };
        } else if self.hold < cap {
            // The trigger only ever adds: a speed already kept above what it asks for is left alone.
            let to = (input.thrust * place.top).min(cap).max(self.hold);
            self.hold = if self.hold < 0.0 { (self.hold + input.thrust * push * DT).min(0.0) } else { (self.hold + input.thrust * push * DT).min(to) };
        } else {
            self.hold = (self.hold - push * DT).max(cap);
        }
    }

    fn turn(&mut self, input: &Input, heft: f64) {
        let want = [input.pitch * n::PITCH, input.yaw * n::YAW, input.roll * n::ROLL];
        let tau = n::SETTLE / n::SETTLED * heft;
        let (mut after, mut mean) = ([0.0; 3], [0.0; 3]);
        for (k, old) in rows(self.spin).into_iter().enumerate() {
            let e = exp(-DT / tau);
            after[k] = want[k] + (old - want[k]) * e;
            mean[k] = want[k] + (old - want[k]) * (tau / DT) * (1.0 - e);
        }
        self.spin = v3(after[0], after[1], after[2]);
        // A turn about the pod's own lines. Nose up is forwards about its right, nose right about its up, and right side
        // down backwards about its nose.
        let by = v3(-mean[0], mean[1], -mean[2]) * DT;
        let far = by.length();
        if far > 1e-15 {
            self.att = (self.att * Quat::from_axis_angle(by * (1.0 / far), far)).normalized();
        }
    }
}

fn rows(v: V3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::Rng;
    use guns_core::units::to_deg;
    use table::space as s;

    /// A figure of the design, and what was measured.
    fn near(design: f64, measured: f64, what: &str) {
        let off = (measured - design).abs() / design;
        assert!(off <= 0.03, "{what}: {measured:.3} against {design:.3}, {:+.2}%", 100.0 * (measured - design) / design);
        println!("{what:<38} {:9.3}  design {:8.3}  {:+.2}%", measured, design, 100.0 * (measured - design) / design);
    }

    /// A narrow passage, with no rock ahead within reach.
    fn passage(clear: Option<f64>) -> Place {
        Place { top: s::PASSAGE, clear, pull: V3::ZERO }
    }

    fn go(thrust: f64, brake: f64, right: f64, up: f64) -> Input {
        Input { thrust, brake, right, up, ..Default::default() }
    }
    fn fly(ship: &mut Ship, input: &Input, seconds: f64, place: &Place) -> V3 {
        let from = ship.pos;
        for _ in 0..(seconds / DT).round() as usize {
            ship.step(input, place);
        }
        ship.pos - from
    }
    /// Up to speed, then held: the speed it settles at along a line of the pod.
    fn settled(ship: &mut Ship, input: &Input) -> V3 {
        fly(ship, input, 9.0, &passage(None));
        ship.own()
    }
    /// How far it goes after the sticks change, until its speed along `line` is under `till`.
    fn until(ship: &mut Ship, input: &Input, line: V3, till: f64) -> (f64, f64) {
        let (from, mut seconds) = (ship.pos, 0.0);
        loop {
            ship.step(input, &passage(None));
            seconds += DT;
            if ship.own().dot(line) <= till || seconds > 30.0 {
                return ((ship.pos - from).length(), seconds);
            }
        }
    }
    fn still() -> Ship {
        Ship::new(V3::ZERO, Quat::IDENTITY)
    }

    #[test]
    fn the_trigger_adds_speed_and_letting_go_keeps_it() {
        let mut ship = still();
        // Forty metres a second squared: 22 in 0.55 seconds.
        let went = fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 0.3, &passage(None));
        near(0.5 * n::AHEAD_PUSH * 0.09, went.z, "thrust from rest, in 0.3 s");
        near(n::AHEAD, settled(&mut ship, &go(1.0, 0.0, 0.0, 0.0)).z, "top speed ahead");
        // Let go: nothing in space takes the speed away. Ten seconds, and it has gone 220 metres further on.
        let (was, way) = (ship.pos, ship.vel);
        fly(&mut ship, &Input::default(), 10.0, &passage(None));
        near(220.0, (ship.pos - was).z, "let go, in ten seconds");
        assert!((ship.vel - way).length() < 1e-9 && ship.jets == [0.0; 6], "{:?} {:?}", ship.vel, ship.jets);
        // Half a trigger is half the speed.
        let mut half = still();
        near(0.5 * n::AHEAD, settled(&mut half, &go(0.5, 0.0, 0.0, 0.0)).z, "half a trigger");
        // Slides: each has its own top speed, and all three at once add up.
        for (input, line) in [(go(0.0, 0.0, 1.0, 0.0), V3::RIGHT), (go(0.0, 0.0, -1.0, 0.0), V3::RIGHT), (go(0.0, 0.0, 0.0, 1.0), V3::UP), (go(0.0, 0.0, 0.0, -1.0), V3::UP)] {
            let mut ship = still();
            near(n::SIDE, settled(&mut ship, &input).dot(line).abs(), &format!("top speed sliding {:?}", line));
        }
        let mut all = still();
        let every = settled(&mut all, &go(1.0, 0.0, 1.0, 1.0));
        near(32.0, every.length(), "all three at once");
        near(n::AHEAD, every.z, "all three, ahead");
        near(n::SIDE, every.x, "all three, right");
        // A slide let go settles, and drifts no more than twelve metres: its own speed squared over twice its thrust.
        let mut ship = Ship::new(V3::ZERO, Quat::from_heading_pitch_bank(2.3, -0.7, 1.1));
        settled(&mut ship, &go(1.0, 0.0, 1.0, 0.0));
        let (from, right) = (ship.pos, ship.att.right());
        let (_, seconds) = until(&mut ship, &Input::default(), V3::RIGHT, 0.1);
        near(n::SIDE * n::SIDE / (2.0 * n::SIDE_PUSH), (ship.pos - from).dot(right) * n::SIDE / (n::SIDE - 0.1), "slide let go, drift");
        println!("{:<38} {:9.3}  seconds", "slide let go, to under 0.1 m/s", seconds);
        assert!((ship.pos - from).dot(right) <= 12.0);
        near(n::AHEAD, ship.own().z, "and the speed ahead is kept");
    }

    #[test]
    fn the_brake_stops_it_in_six_metres_and_then_walks_it_back() {
        let mut ship = Ship::new(V3::ZERO, Quat::from_heading_pitch_bank(-0.4, 0.3, 0.9));
        settled(&mut ship, &go(1.0, 0.0, 0.0, 0.0));
        // 22 squared over twice 40.
        let (drift, seconds) = until(&mut ship, &go(0.0, 1.0, 0.0, 0.0), V3::FORWARD, 0.0);
        near(n::AHEAD * n::AHEAD / (2.0 * n::AHEAD_PUSH), drift, "brake, stops in");
        assert!(drift < 6.3, "the brake stops him from 22 in six metres: {drift}");
        println!("{:<38} {:9.3}  seconds", "brake, to a standstill", seconds);
        // Held on: slowly backwards, and no faster than that.
        fly(&mut ship, &go(0.0, 1.0, 0.0, 0.0), 4.0, &passage(None));
        near(n::BACK, -ship.own().z, "brake held, backs up");
        // Let go while backing up: that speed is kept too.
        fly(&mut ship, &Input::default(), 3.0, &passage(None));
        near(n::BACK, -ship.own().z, "backing up, let go");
        // The trigger brings it back through a standstill and on ahead.
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 9.0, &passage(None));
        near(n::AHEAD, ship.own().z, "ahead again");
    }

    #[test]
    fn the_way_it_goes_swings_round_after_the_nose_within_the_thrust() {
        // Straight ahead at the top speed; the nose swings 90 degrees to the right in under a second, and is let go.
        let mut ship = still();
        settled(&mut ship, &go(1.0, 0.0, 0.0, 0.0));
        let (mut most, mut sideways) = (0.0_f64, 0.0_f64);
        for tick in 0..6 * 120 {
            let was = ship.vel;
            ship.step(&Input { yaw: if tick < 60 { 1.0 } else { 0.0 }, ..Default::default() }, &passage(None));
            // What the thrusters gave it along the pod's own lines, in the frame it ended in.
            let gave = (ship.att.unrotate(ship.vel) - ship.att.unrotate(was)) / DT;
            most = most.max(gave.length());
            if tick == 80 {
                // A sixth of a second after the nose was let go: the way it goes is still a long way sideways.
                sideways = (ship.att.unrotate(ship.vel).x).abs();
            }
        }
        assert!(most <= (n::SIDE_PUSH * n::SIDE_PUSH * 2.0 + n::AHEAD_PUSH * n::AHEAD_PUSH).sqrt() + 1e-9, "{most}");
        println!("nose swung 70 degrees and let go: a sixth of a second on, {sideways:.1} m/s sideways; six seconds in, {:?}", ship.own());
        assert!(sideways > 8.0, "it followed the nose at once: nothing was asked of the side thrusters");
        // At last it goes the way the nose points, at the speed that was kept.
        near(n::AHEAD, ship.own().z, "swung round: ahead at last");
        assert!(ship.own().x.abs() < 0.01 && ship.own().y.abs() < 0.01, "{:?}", ship.own());
    }

    #[test]
    fn it_turns_as_fast_and_settles_as_quickly_as_the_design_says() {
        for (input, line, top, name) in [(Input { pitch: 1.0, ..Default::default() }, V3::RIGHT, n::PITCH, "pitch"), (Input { yaw: 1.0, ..Default::default() }, V3::UP, n::YAW, "yaw"), (Input { roll: 1.0, ..Default::default() }, V3::FORWARD, n::ROLL, "roll")] {
            let mut ship = Ship::new(V3::ZERO, Quat::from_heading_pitch_bank(0.9, 0.4, -2.2));
            fly(&mut ship, &input, n::SETTLE, &passage(None));
            let settled = ship.spin.dot(line);
            near(top, settled, &format!("{name} rate, once settled"));
            assert!(settled >= 0.97 * top, "{name} has not settled in {} s: {}", n::SETTLE, to_deg(settled));
            let was = ship.att;
            fly(&mut ship, &input, 1.0, &passage(None));
            let angle = ship.att.forward().angle_to(was.forward());
            near(top, if name == "roll" { ship.att.right().angle_to(was.right()) } else { angle }, &format!("{name} rate over a second"));
            assert!((ship.att.length_sq() - 1.0).abs() < 1e-12);
        }
        // All three at once: each keeps its own rate.
        let mut ship = still();
        fly(&mut ship, &Input { pitch: 1.0, yaw: 1.0, roll: 1.0, ..Default::default() }, 0.5, &passage(None));
        near((n::PITCH * n::PITCH + n::YAW * n::YAW + n::ROLL * n::ROLL).sqrt(), ship.spin.length(), "all three");
        near(278.2, to_deg(ship.spin.length()), "all three in degrees");
        // Nose up is forwards about its right, over the top and round: a whole turn is a whole turn.
        let mut ship = still();
        fly(&mut ship, &Input { pitch: 1.0, ..Default::default() }, 2.425, &passage(None));
        assert!(ship.att.forward().angle_to(V3::FORWARD) < 1e-6, "a whole loop is round again");
        assert!((ship.att.up().angle_to(V3::UP)).max(ship.att.right().angle_to(V3::RIGHT)) < 0.2, "{:?}", ship.att);
    }

    #[test]
    fn how_fast_it_may_go_belongs_to_the_place() {
        // Each kind of place, read at how clear it is.
        for (clear, top, name) in [(s::PASSAGE_CLEAR, s::PASSAGE, "passage"), (s::HAULAGE_CLEAR, s::HAULAGE, "haulage tunnel"), (s::CAVERN_CLEAR, s::CAVERN, "cavern"), (s::OPEN_CLEAR, s::OPEN, "open")] {
            near(top, Place::top(clear), &format!("top speed in a {name}"));
        }
        // In the open, from rest: 200 at five seconds and 400 at ten.
        let mut ship = still();
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 5.0, &Place::OPEN);
        near(200.0, ship.own().z, "open, five seconds");
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 5.0, &Place::OPEN);
        near(400.0, ship.own().z, "open, ten seconds");
        // A wall 800 metres ahead, with the trigger short of all the way: it settles at the speed it could stop from, which
        // is four fifths of 40 into 800 less the pod.
        let wall = Place { top: s::OPEN, clear: Some(800.0), pull: V3::ZERO };
        let mut ship = still();
        fly(&mut ship, &go(0.9, 0.0, 0.0, 0.0), 20.0, &wall);
        near((2.0 * n::AHEAD_PUSH * (800.0 - n::ROUND)).sqrt(), ship.own().z, "held to what it could stop from");
        // Going faster than that when the place closes: the kept speed comes down to it at all the thrusters have.
        fly(&mut ship, &Input::default(), 1.0, &Place::OPEN);
        let was = ship.own().z;
        fly(&mut ship, &Input::default(), 1.0, &Place { clear: Some(500.0), ..wall });
        near(n::AHEAD_PUSH, was - ship.own().z, "a wall ahead, let go: brakes");
    }

    #[test]
    fn holding_the_trigger_through_it_is_his_own_look_out() {
        // The same wall, with the trigger held all the way: the computer holds it back for a moment, and then lets it go on.
        let wall = Place { top: s::OPEN, clear: Some(800.0), pull: V3::ZERO };
        let stop = (2.0 * n::AHEAD_PUSH * (800.0 - n::ROUND)).sqrt();
        let mut ship = still();
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), stop / n::AHEAD_PUSH + 0.5 * n::HOLD, &wall);
        near(stop, ship.own().z, "held back, half way through the hold");
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), n::HOLD, &wall);
        assert!(ship.own().z > stop + 20.0, "{}", ship.own().z);
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 9.0, &wall);
        near(s::OPEN, ship.own().z, "and on to the open's top speed");
        // Easing off puts the brake back on: a second of it costs all the thrusters have.
        fly(&mut ship, &go(0.5, 0.0, 0.0, 0.0), 1.0, &wall);
        near(s::OPEN - n::AHEAD_PUSH, ship.own().z, "eased off: braking again");
    }

    #[test]
    fn it_never_asks_more_than_the_thrusters_have() {
        let mut rng = Rng::stream(5, "mine-ship", 0);
        let most = v3(n::SIDE_PUSH, n::SIDE_PUSH, n::AHEAD_PUSH);
        for mass in [n::MASS, n::MASS + n::LOAD, 3.0 * n::MASS] {
            let mut ship = Ship::new(V3::ZERO, Quat::IDENTITY);
            ship.mass = mass;
            for tick in 0..72_000 {
                let (b, c) = (rng.signed(), rng.signed());
                let (p, q, r) = (rng.signed(), rng.signed(), rng.signed());
                let input = Input { thrust: rng.unit(), brake: if rng.chance(0.8) { 0.0 } else { rng.unit() }, right: b, up: c, pitch: p, yaw: q, roll: r, fire: rng.chance(0.5), change: rng.chance(0.01), ..Default::default() };
                let place = Place { top: if tick % 4_000 < 2_000 { s::PASSAGE } else { s::OPEN }, clear: (tick % 7 == 0).then_some(rng.range(5.0, 900.0)), pull: v3(0.0, 0.0, -0.07) };
                let before = ship.vel;
                ship.step(&input, &place);
                let gave = (ship.att.unrotate(ship.vel) - ship.att.unrotate(before + place.pull * DT)) / DT;
                assert!(gave.x.abs() <= most.x / (mass / n::MASS) * (1.0 + 1e-9) && gave.y.abs() <= most.y / (mass / n::MASS) * (1.0 + 1e-9) && gave.z.abs() <= most.z / (mass / n::MASS) * (1.0 + 1e-9), "{gave:?} at mass {mass}");
                assert!(ship.jets.iter().all(|j| (0.0..=1.0).contains(j)), "{:?}", ship.jets);
                assert!(ship.spin.x.abs() <= n::PITCH && ship.spin.y.abs() <= n::YAW && ship.spin.z.abs() <= n::ROLL, "{:?}", ship.spin);
            }
            println!("a minute of full random stick, mass {mass}: nothing above its thruster's most");
        }
    }

    #[test]
    fn the_same_inputs_give_the_same_flight_bit_for_bit() {
        let fly_all = |seed: u64| {
            let mut rng = Rng::stream(seed, "mine-ship-same", 0);
            let mut ship = Ship::new(v3(3.0, -2.0, 11.0), Quat::from_heading_pitch_bank(1.3, 0.2, 0.9));
            let mut bits = 0u64;
            for _ in 0..36_000 {
                let input = Input { thrust: rng.unit(), brake: if rng.chance(0.9) { 0.0 } else { rng.unit() }, right: rng.signed(), up: rng.signed(), pitch: rng.signed(), yaw: rng.signed(), roll: rng.signed(), ..Default::default() };
                ship.step(&input, &Place { top: 200.0, clear: (rng.chance(0.1)).then_some(rng.range(20.0, 900.0)), pull: v3(0.0, 0.0, -0.07) });
                for v in [ship.pos, ship.vel, ship.spin, ship.att.forward(), ship.att.up()] {
                    for x in [v.x, v.y, v.z] {
                        bits = bits.rotate_left(7) ^ x.to_bits();
                    }
                }
            }
            (bits, ship)
        };
        for seed in 1..8 {
            let (a, one) = fly_all(seed);
            let (b, two) = fly_all(seed);
            assert_eq!((a, one.pos, one.vel, one.att, one.hold), (b, two.pos, two.vel, two.att, two.hold), "seed {seed}");
            assert_ne!(a, fly_all(seed + 100).0);
        }
    }

    #[test]
    fn a_load_slows_it_and_changes_no_top_speed() {
        let mut bare = still();
        let mut laden = still();
        laden.mass += n::LOAD;
        // A fifth of a second is before either stops giving all it has, so each has its own thrust times the time.
        fly(&mut bare, &go(1.0, 0.0, 0.0, 0.0), 0.2, &Place::OPEN);
        fly(&mut laden, &go(1.0, 0.0, 0.0, 0.0), 0.2, &Place::OPEN);
        near(0.5 * bare.own().z, laden.own().z, "twice the mass, half the push");
        // Twice the mass takes twice as long to get there.
        fly(&mut laden, &go(1.0, 0.0, 0.0, 0.0), 21.0, &Place::OPEN);
        near(s::OPEN, laden.own().z, "laden top speed");
        fly(&mut laden, &go(0.0, 1.0, 0.0, 0.0), 1.0, &Place::OPEN);
        near(s::OPEN - n::AHEAD_PUSH * 0.5, laden.own().z, "laden brake: half as hard");
        fly(&mut laden, &Input { yaw: 1.0, ..Default::default() }, n::SETTLE, &passage(None));
        // Twice the mass settles twice as slowly: two time constants in the time, so 86 in 100 instead of 98.
        let share = laden.spin.y / n::YAW;
        assert!((share - (1.0 - exp(-2.0))).abs() < 0.01, "{share}");
        fly(&mut laden, &Input { yaw: 1.0, ..Default::default() }, 1.0, &passage(None));
        near(n::YAW, laden.spin.y, "laden turn, settled");
    }

    #[test]
    fn an_outside_push_is_felt_and_the_computer_leans_against_it() {
        let pull = v3(0.0, -9.8, 0.0);
        let falling = Place { top: s::PASSAGE, clear: None, pull };
        // Nothing asked and no computer worth the name: it would fall. With the computer, it only sinks by what one tick of
        // the pull gives: the next tick takes that back.
        let mut ship = still();
        fly(&mut ship, &Input::default(), 6.0, &falling);
        near(9.8 * DT, ship.vel.y.abs(), "sink under a pull, with the computer on");
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 6.0, &falling);
        near(n::AHEAD, ship.own().z, "ahead under a pull");
        near(9.8 * DT, ship.vel.y.abs(), "sink under a pull, going ahead");
        // More than the side thrusters have, and it goes down by the difference.
        let hard = Place { pull: v3(0.0, -50.0, 0.0), ..passage(None) };
        fly(&mut ship, &Input::default(), 6.0, &hard);
        near(6.0 * (50.0 - n::SIDE_PUSH), ship.vel.y.abs(), "a pull beyond the thrusters");
        // What the world gives reaches the place whole: pushed hard for a tick, it is a tick's worth of fall further on.
        let mut pushed = still();
        pushed.step(&Input::default(), &Place { pull: pull * 1_000.0, ..Place::OPEN });
        assert!((pushed.pos.y + 0.5 * 9_800.0 * DT * DT).abs() < 1e-9, "{:?}", pushed.pos);
    }

    #[test]
    fn the_signs_are_a_pilot_s() {
        let mut ship;
        for (input, way) in [(go(1.0, 0.0, 0.0, 0.0), V3::FORWARD), (go(0.0, 0.0, 1.0, 0.0), V3::RIGHT), (go(0.0, 0.0, 0.0, 1.0), V3::UP)] {
            ship = Ship::new(V3::ZERO, Quat::from_heading_pitch_bank(-1.7, 0.6, 0.8));
            fly(&mut ship, &input, 0.3, &passage(None));
            let along = ship.vel.dot(ship.att.rotate(way));
            assert!(along > 5.0 && (ship.vel - ship.att.rotate(way) * along).length() < 1e-9, "{way:?}: {:?}", ship.own());
        }
        ship = still();
        fly(&mut ship, &Input { pitch: 1.0, ..Default::default() }, 0.2, &passage(None));
        assert!(ship.att.forward().y > 0.3 && ship.att.up().y > 0.3, "nose up: {:?}", ship.att.forward());
        ship = still();
        fly(&mut ship, &Input { yaw: 1.0, ..Default::default() }, 0.2, &passage(None));
        assert!(ship.att.forward().x > 0.3, "nose right: {:?}", ship.att.forward());
        ship = still();
        fly(&mut ship, &Input { roll: 1.0, ..Default::default() }, 0.2, &passage(None));
        assert!(ship.att.right().y < -0.3 && ship.att.forward().z > 0.9, "right side down: {:?}", ship.att.right());
        // A touch that takes speed away leaves what is left as the kept speed.
        ship = still();
        fly(&mut ship, &go(1.0, 0.0, 0.0, 0.0), 3.0, &passage(None));
        ship.vel = v3(0.0, 0.0, 3.0);
        ship.struck();
        near(3.0, ship.hold, "kept speed after a knock");
        // Over the limit is cut off, and nothing asked is nothing done.
        let mut wild = still();
        let mut tame = still();
        fly(&mut wild, &go(1.0, 0.0, 40.0, -40.0), 1.0, &passage(None));
        fly(&mut tame, &go(1.0, 0.0, 1.0, -1.0), 1.0, &passage(None));
        assert_eq!((wild.pos, wild.vel), (tame.pos, tame.vel));
        assert!(Input::default().idle() && !go(0.0, 0.0, 0.2, 0.0).idle() && !go(0.0, 0.5, 0.0, 0.0).idle());
    }

    #[test]
    fn shooter_mode_moves_and_stops_when_the_stick_is_let_go() {
        let mut ship = still();
        let fwd = Input { direct: true, ahead: 1.0, right: 0.5, up: 0.5, ..Default::default() };
        fly(&mut ship, &fwd, 2.0, &passage(None));
        near(n::AHEAD, ship.own().z, "shooter forward top speed");
        near(0.5 * n::SIDE, ship.own().x, "shooter strafe right");
        near(0.5 * n::SIDE, ship.own().y, "shooter climb");
        // Release the stick: counter-thrusters bring the pod to a dead stop on all three axes.
        let stop_in = Input { direct: true, ..Default::default() };
        fly(&mut ship, &stop_in, 1.0, &passage(None));
        assert!(ship.vel.length() < 0.05, "pod should stop when stick is let go: {:?}", ship.vel);
        // Pull back: reverses cleanly at lateral speed and stops again when released.
        fly(&mut ship, &Input { direct: true, ahead: -1.0, ..Default::default() }, 2.0, &passage(None));
        near(-n::SIDE, ship.own().z, "shooter reverse speed");
        fly(&mut ship, &stop_in, 1.0, &passage(None));
        assert!(ship.vel.length() < 0.05, "pod should stop from reverse when let go: {:?}", ship.vel);
    }
}
