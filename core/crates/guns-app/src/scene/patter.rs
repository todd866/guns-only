//! What the operator in the door says to move the aircraft: one direction at a time, counted down as the gap really
//! closes, and ended aloud. Nothing here knows the words; those are in words.txt.
//!
//! The rules are those of public hoist manuals (docs/game/facts.md): every movement called is stopped, one correction
//! is finished before the next begins, and each is given time to work. American crews count in feet.

use guns_core::units::FT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Forward,
    Back,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// Go that way, this many feet.
    Go(Way, u32),
    /// So many left.
    Count(u32),
    Stop(Way),
    /// It is over the place.
    Hold,
}

/// Where the place is from the hook, by the aircraft's nose, metres; and how fast the aircraft goes that way.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gap {
    pub ahead: f64,
    pub right: f64,
    pub closing_ahead: f64,
    pub closing_right: f64,
}

impl Gap {
    /// Feet to go that way, and feet a second.
    fn along(&self, way: Way) -> (f64, f64) {
        let (left, closing) = match way {
            Way::Forward => (self.ahead, self.closing_ahead),
            Way::Back => (-self.ahead, -self.closing_ahead),
            Way::Right => (self.right, self.closing_right),
            Way::Left => (-self.right, -self.closing_right),
        };
        (left / FT, closing / FT)
    }
    pub fn away(&self) -> f64 {
        guns_core::v3(self.ahead, 0.0, self.right).length()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Patter {
    /// The movement being called, and the last number said of it.
    now: Option<(Way, u32)>,
    /// Seconds until the next call may be made, and since the last.
    wait: f64,
    since: f64,
    held: bool,
    /// A count that ran out while a person still pointed that way.
    ran_out: Option<Way>,
    /// Longest movement asked for at once, feet. Less for somebody who overdoes them.
    pub longest: u32,
    /// How near is near enough, metres.
    pub near: f64,
    /// A long way in is counted too: a hundred, fifty, forty.
    far: bool,
}

/// One breath: numbers never come faster than this.
const BREATH: f64 = 0.55;
/// After "stop" the aircraft is given this long to do it.
const WORKS: f64 = 1.5;
/// Said again to somebody who has not moved.
const AGAIN: f64 = 5.5;
/// How far ahead of the aircraft the voice is: it takes about this long to stop.
const LEAD: f64 = 0.55;

impl Default for Patter {
    fn default() -> Patter {
        Patter { now: None, wait: 0.0, since: 0.0, held: false, ran_out: None, longest: 60, near: 1.1, far: false }
    }
}

impl Patter {
    pub fn new(longest: u32) -> Patter {
        Patter { longest, ..Default::default() }
    }

    /// For somebody who is called in from far off.
    pub fn from_afar() -> Patter {
        Patter { longest: 300, far: true, ..Default::default() }
    }

    /// Nothing is being called, and the last thing said was to hold.
    pub fn is_holding(&self) -> bool {
        self.held && self.now.is_none()
    }
    pub fn is_calling(&self) -> bool {
        self.now.is_some()
    }
    /// Drop whatever was being said.
    pub fn hush(&mut self, wait: f64) {
        *self = Patter { wait, longest: self.longest, near: self.near, far: self.far, ..Default::default() };
    }

    pub fn step(&mut self, gap: &Gap, dt: f64) -> Option<Call> {
        self.wait -= dt;
        self.since += dt;
        if self.wait > 0.0 {
            return None;
        }
        let call = match self.now {
            Some((way, told)) => self.count(way, told, gap)?,
            None => self.begin(gap)?,
        };
        self.since = 0.0;
        self.wait = match call {
            Call::Stop(_) => WORKS,
            Call::Hold => 0.8,
            // The last few run together.
            Call::Count(n) if n <= 5 => 0.3,
            _ => BREATH,
        };
        Some(call)
    }

    /// The same for a person who says which way, and when to stop: the numbers stay true whatever they choose. A count that
    /// has run out ends by itself. It begins again for another way, or once there is some way to go.
    pub fn follow(&mut self, way: Option<Way>, gap: &Gap, dt: f64) -> Option<Call> {
        self.wait -= dt;
        self.since += dt;
        self.ran_out = self.ran_out.filter(|w| way == Some(*w) && gap.along(*w).0 < 6.0);
        let call = match (self.now, way) {
            // Stopping never waits for a breath.
            (Some((now, _)), way) if way != Some(now) => {
                self.now = None;
                Call::Stop(now)
            }
            _ if self.wait > 0.0 => return None,
            (Some((now, told)), _) => {
                let call = self.count(now, told, gap)?;
                self.ran_out = matches!(call, Call::Stop(_)).then_some(now);
                call
            }
            (None, Some(way)) if self.ran_out.is_none() => {
                let n = self.spoken(gap.along(way).0).min(self.longest).max(1);
                self.now = Some((way, n));
                Call::Go(way, n)
            }
            _ => return None,
        };
        self.since = 0.0;
        self.wait = if matches!(call, Call::Stop(_)) { 0.3 } else { BREATH };
        Some(call)
    }

    fn begin(&mut self, gap: &Gap) -> Option<Call> {
        // Once it is there a little drift is let go, or she would never be quiet.
        let near = if self.held { self.near * 1.7 } else { self.near };
        if gap.ahead.abs() <= near && gap.right.abs() <= near {
            return (!std::mem::replace(&mut self.held, true)).then_some(Call::Hold);
        }
        self.held = false;
        let way = match (gap.ahead.abs() >= gap.right.abs(), gap.ahead > 0.0, gap.right > 0.0) {
            (true, true, _) => Way::Forward,
            (true, false, _) => Way::Back,
            (false, _, true) => Way::Right,
            (false, _, false) => Way::Left,
        };
        let n = self.spoken(gap.along(way).0).min(self.longest).max(1);
        self.now = Some((way, n));
        Some(Call::Go(way, n))
    }

    fn count(&mut self, way: Way, told: u32, gap: &Gap) -> Option<Call> {
        let (left, closing) = gap.along(way);
        let soon = left - closing.max(0.0) * LEAD;
        // A long way is called in parts: the count of one part runs out before the place is reached.
        let done = if told == 1 && left > 8.0 {
            true
        } else {
            // In from far off it is fast, and takes a good way to stop: a third of a g.
            let brakes = if self.far { closing.max(0.0) * closing / 21.0 } else { 0.0 };
            soon - brakes <= 1.5
        };
        if done {
            self.now = None;
            return Some(Call::Stop(way));
        }
        let next = self.below(told);
        if next >= 1 && soon <= f64::from(next) + if self.far { 0.2 } else { 0.6 } {
            // If it went fast, say where it is and not where it was.
            let n = (soon.ceil().max(1.0) as u32).min(next);
            let n = if n > 5 { self.spoken(f64::from(n)).min(next) } else { n };
            self.now = Some((way, n));
            return Some(Call::Count(n));
        }
        if left > f64::from(told) + 8.0 + if self.far { 0.5 * f64::from(told) } else { 0.0 } && told < self.longest || self.since > AGAIN {
            let n = self.spoken(left).min(self.longest).max(1);
            self.now = Some((way, n));
            return Some(Call::Go(way, n));
        }
        None
    }
}

/// What is counted from far off.
const FEET: [u32; 13] = [300, 200, 100, 50, 40, 30, 20, 10, 5, 4, 3, 2, 1];

impl Patter {
    fn spoken(&self, far: f64) -> u32 {
        // The nearest of them.
        let off = |n: &u32| (f64::from(*n) - far).abs();
        if self.far { FEET.into_iter().min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(1) } else { spoken(far) }
    }
    fn below(&self, n: u32) -> u32 {
        if self.far { FEET.into_iter().find(|f| *f < n).unwrap_or(0) } else { below(n) }
    }
}

/// The number somebody says for a distance.
fn spoken(feet: f64) -> u32 {
    if feet > 32.5 { (feet / 10.0).round() as u32 * 10 } else if feet > 12.5 { (feet / 5.0).round() as u32 * 5 } else if feet > 7.5 { 10 } else { feet.round().max(1.0) as u32 }
}

/// And the next one down.
fn below(n: u32) -> u32 {
    if n > 30 { ((n - 1) / 10) * 10 } else if n > 5 { ((n - 1) / 5) * 5 } else { n - 1 }
}

/// Up to sixty, in words.
pub fn number(n: u32) -> &'static str {
    const ONES: [&str; 21] = [
        "nothing", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
    ];
    ONES.get(n as usize).copied().unwrap_or(match n {
        0..=27 => "twenty-five",
        28..=34 => "thirty",
        35..=44 => "forty",
        45..=54 => "fifty",
        55..=74 => "sixty",
        75..=149 => "one hundred",
        150..=249 => "two hundred",
        _ => "three hundred",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody who does as they are told, a third of a second late, at a walking pace.
    fn listened(mut ahead: f64, mut right: f64, longest: u32) -> Vec<Call> {
        let mut patter = Patter { longest, ..Default::default() };
        let (mut out, mut doing, mut speed) = (Vec::new(), None, [0.0f64; 2]);
        for _ in 0..120 * 90 {
            let gap = Gap { ahead, right, closing_ahead: speed[0], closing_right: speed[1] };
            if let Some(call) = patter.step(&gap, 1.0 / 120.0) {
                match call {
                    Call::Go(way, _) => doing = Some(way),
                    Call::Stop(_) | Call::Hold => doing = None,
                    Call::Count(_) => {}
                }
                out.push(call);
            }
            let want = match doing {
                Some(Way::Forward) => [1.2, 0.0],
                Some(Way::Back) => [-1.2, 0.0],
                Some(Way::Right) => [0.0, 1.2],
                Some(Way::Left) => [0.0, -1.2],
                None => [0.0, 0.0],
            };
            for k in 0..2 {
                speed[k] += (want[k] - speed[k]) * (1.0 / 120.0 / 0.4);
            }
            ahead -= speed[0] / 120.0;
            right -= speed[1] / 120.0;
        }
        out
    }

    #[test]
    fn it_is_counted_down_and_ended_aloud() {
        let calls = listened(5.0, 0.0, 60);
        println!("{calls:?}");
        let [Call::Go(Way::Forward, 15), counts @ .., Call::Stop(Way::Forward), Call::Hold] = calls.as_slice() else { panic!("{calls:?}") };
        let numbers: Vec<u32> = counts.iter().map(|c| if let Call::Count(n) = c { *n } else { panic!("{calls:?}") }).collect();
        assert!(numbers.len() >= 4 && numbers[0] == 10 && *numbers.last().unwrap() <= 2 && numbers.windows(2).all(|w| w[1] < w[0]), "{numbers:?}");
    }

    #[test]
    fn every_movement_is_stopped_before_the_next() {
        for (ahead, right) in [(20.0, -6.0), (-3.0, 9.0), (14.0, 14.0), (0.4, -2.0)] {
            for longest in [10, 15, 60] {
                let calls = listened(ahead, right, longest);
                let mut going = None;
                for call in &calls {
                    match call {
                        Call::Go(way, n) => {
                            assert!(going.is_none() || going == Some(*way), "{calls:?}");
                            assert!(*n <= longest);
                            going = Some(*way);
                        }
                        Call::Stop(way) => assert_eq!(going.take(), Some(*way), "{calls:?}"),
                        Call::Count(_) => assert!(going.is_some()),
                        Call::Hold => assert!(going.is_none()),
                    }
                }
                assert_eq!(calls.last(), Some(&Call::Hold), "{ahead} {right} {longest}: {calls:?}");
            }
        }
    }

    #[test]
    fn numbers_only_go_down_and_one_who_does_nothing_is_told_again() {
        let mut patter = Patter::default();
        let gap = Gap { ahead: 8.0, ..Default::default() };
        let calls: Vec<Call> = (0..120 * 14).filter_map(|_| patter.step(&gap, 1.0 / 120.0)).collect();
        assert!(calls.len() >= 2 && calls.iter().all(|c| *c == Call::Go(Way::Forward, 25)), "{calls:?}");
        let counted: Vec<u32> = listened(18.0, 0.0, 60).iter().filter_map(|c| if let Call::Count(n) | Call::Go(_, n) = c { Some(*n) } else { None }).collect();
        assert!(counted.windows(2).all(|w| w[1] < w[0]), "{counted:?}");
    }

    #[test]
    fn a_person_says_which_way_and_the_numbers_are_true() {
        let mut patter = Patter::default();
        let gap = |right: f64, ahead: f64| Gap { right: right * FT, ahead: ahead * FT, ..Default::default() };
        let mut after = |way, gap: Gap| (0..60).find_map(|_| patter.follow(way, &gap, 1.0 / 60.0));
        assert_eq!(after(Some(Way::Right), gap(4.0, 0.0)), Some(Call::Go(Way::Right, 4)));
        assert_eq!(after(Some(Way::Right), gap(2.1, 0.0)), Some(Call::Count(3)));
        assert_eq!(after(Some(Way::Right), gap(0.3, 0.0)), Some(Call::Stop(Way::Right)), "it ends by itself");
        assert_eq!(after(Some(Way::Right), gap(0.3, 0.0)), None);
        // Straight to another way, with the stick never let go.
        assert_eq!(after(Some(Way::Forward), gap(0.3, 5.0)), Some(Call::Go(Way::Forward, 5)));
        assert_eq!(after(None, gap(0.3, 5.0)), Some(Call::Stop(Way::Forward)), "and it ends when they stop pointing");
        assert_eq!(after(None, gap(0.3, 5.0)), None);
    }
}
