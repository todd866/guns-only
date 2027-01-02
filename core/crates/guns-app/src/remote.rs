//! The television remote, the same way in every game we make: docs/game/remote.md says what and why.
//!
//! In play it is held sideways and has four controls: the ring steers, the middle goes, Play/Pause slows and Back pauses. In
//! menus it is held upright, as everywhere else on the television. A shell reports the pad as the remote has it, with the ring at the
//! top; this turns it for whoever holds it, so that everything else in the game gets a stick and two buttons.

use guns_core::units::KT;
use guns_core::{Device, DeviceInput, button};

/// Which hand has the ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum End {
    #[default]
    Left,
    Right,
}

/// A thumb that rests nearer to the middle than this asks for nothing. The button there is 17.5 mm across and the ring 31
/// (Apple's drawing of the third remote), so a thumb on the button is inside it.
const MIDDLE: f32 = 0.35;
/// How far a thumb that only rests on the ring's edge steers. Pressing it down is all of it.
const RESTS: f32 = 0.70;
/// The ring's four, by name.
const RING: [(u32, [f32; 2]); 4] = [(button::UP, [0.0, 1.0]), (button::DOWN, [0.0, -1.0]), (button::LEFT, [-1.0, 0.0]), (button::RIGHT, [1.0, 0.0])];
/// In `touching`, once the ring's names are the player's own and not the remote's. A player by script begins with it.
pub const TURNED: u32 = 2;
const ALL_ROUND: u32 = button::UP | button::DOWN | button::LEFT | button::RIGHT;

/// From the remote's own right and up to the picture's.
fn turn([x, y]: [f32; 2], end: End) -> [f32; 2] {
    match end {
        End::Left => [-y, x],
        End::Right => [y, -x],
    }
}

fn turned_bits(bits: u32, end: End) -> u32 {
    let ring = RING.iter().filter(|(b, _)| bits & b != 0).fold(0, |all, (_, way)| {
        let to = turn(*way, end);
        all | RING.iter().find(|(_, w)| *w == to).map_or(0, |(b, _)| *b)
    });
    bits & !ALL_ROUND | ring
}

/// Held sideways: the thumb and the ring as whoever looks at the television sees them, and what they ask for as a stick in `left`.
/// Anything that is not a remote, or has been through here, is left as it is.
pub fn sideways(input: &DeviceInput, end: End) -> DeviceInput {
    if Device::from_u32(input.device) != Device::Remote {
        return *input;
    }
    if input.touching & TURNED != 0 || input.left != [0.0; 2] {
        return DeviceInput { touching: TURNED, ..*input };
    }
    let (buttons, pressed) = (turned_bits(input.buttons, end), turned_bits(input.pressed, end));
    let thumb = if input.touching != 0 { turn(input.touch, end) } else { [0.0; 2] };
    let far = (sq32(thumb[0]) + sq32(thumb[1])).sqrt();
    let down = buttons & ALL_ROUND;
    let left = if down != 0 {
        // Pressed it is all the way, and the thumb says which way more finely than four names do.
        let named = RING.iter().filter(|(b, _)| down & b != 0).fold([0.0; 2], |a, (_, w)| [a[0] + w[0], a[1] + w[1]]);
        let way = if far > MIDDLE { thumb } else { named };
        let long = (sq32(way[0]) + sq32(way[1])).sqrt().max(1e-3);
        way.map(|v| v / long)
    } else if far > MIDDLE {
        thumb.map(|v| v / far * RESTS * ((far - MIDDLE) / (1.0 - MIDDLE)).min(1.0))
    } else {
        [0.0; 2]
    };
    let used = left != [0.0; 2] || (buttons | pressed) & ALL_ROUND != 0;
    DeviceInput { buttons, pressed, touch: thumb, touching: if used { TURNED } else { 0 }, left, ..*input }
}

fn sq32(v: f32) -> f32 {
    v * v
}

/// Whether the ring is being pressed and not only touched.
pub fn on_the_ring(input: &DeviceInput) -> bool {
    input.buttons & ALL_ROUND != 0
}
/// The stick, for those jobs where a press on the ring is a word and not a direction.
pub fn resting(input: &DeviceInput) -> [f64; 2] {
    if on_the_ring(input) { [0.0; 2] } else { input.left.map(|v| (f64::from(v) / f64::from(RESTS)).clamp(-1.0, 1.0)) }
}

pub fn middle(input: &DeviceInput) -> bool {
    input.buttons & button::CLICK != 0
}
pub fn slows(input: &DeviceInput) -> bool {
    input.buttons & button::PLAY_PAUSE != 0
}

/// Held this long it is more than a tap, seconds.
const HELD: f64 = 0.35;
/// And this long the middle means all of it, when it would otherwise be a little: going round again from the last mile.
const MEANT: f64 = 0.7;
/// After it is free again a press is still a small step for so long, because it was on its way before that.
const LATE: f64 = 1.5;
/// How much a tap changes the speed when little is wanted, and when it is not, m/s.
pub const LITTLE: f64 = 5.0 * KT;
const MUCH: f64 = 50.0 * KT;
/// Seconds that a small step lasts for whoever counts it by time: 5 knots for a rejoin.
const NUDGE: f64 = 0.7;

/// What the power is set to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Set {
    /// Whatever suits what is being flown.
    Offered,
    /// So much faster than that, which goes with it when it changes from one leg to the next.
    By(f64),
    Hold(f64),
    All,
}

/// The middle and Play/Pause as power. It depends on what is being done: a fight wants everything at one press and the way
/// back from there; somebody about to land wants a little. It never changes from the one to the other under a thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boost {
    set: Set,
    /// A tap is a little.
    pub little: bool,
    since: f64,
    middle: f64,
    slows: f64,
    nudge: f64,
}

/// What comes of it for this picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asks {
    /// 1 is all there is, -1 none and the brake. Otherwise `speed` is held.
    pub power: f64,
    pub speed: f64,
    /// The middle has been held for longer than a tap, where a tap is a little.
    pub holds: bool,
    /// A small step up or down was just asked for.
    pub step: f64,
    /// Seconds' worth of a step, for whoever changes a speed by time.
    pub nudge: f64,
    /// All of it, by holding on where a tap is a little.
    pub around: bool,
}

impl Default for Boost {
    fn default() -> Boost {
        Boost { set: Set::Offered, little: false, since: LATE, middle: 0.0, slows: 0.0, nudge: 0.0 }
    }
}

impl Boost {
    /// For whoever begins where a tap is a little.
    pub fn little() -> Boost {
        Boost { little: true, ..Default::default() }
    }

    /// `little` is what suits the moment, `offered` the speed for it, and `range` what this aircraft can hold.
    pub fn read(&mut self, input: &DeviceInput, little: bool, offered: f64, cas: f64, range: (f64, f64), dt: f64) -> Asks {
        let (up, down) = (middle(input), slows(input));
        let pressed = |b: u32| input.pressed & b != 0;
        if !up && !down && input.pressed & (button::CLICK | button::PLAY_PAUSE) == 0 {
            self.since += dt;
            if little != self.little {
                (self.little, self.since) = (little, 0.0);
                // Nobody arrives over the runway in burner because it was left on.
                self.set = if little { Set::Offered } else { Set::Hold(cas.clamp(range.0, range.1)) };
            }
        }
        let small = self.little || self.since < LATE;
        let now = match self.set {
            Set::Offered => offered,
            Set::By(more) => offered + more,
            Set::Hold(v) => v,
            Set::All => cas,
        };
        let mut out = Asks::default();
        let keeps = self.little;
        let hold = |v: f64| { let v = v.clamp(range.0, range.1); if keeps { Set::By(v - offered) } else { Set::Hold(v) } };
        if pressed(button::CLICK) {
            (out.step, self.nudge) = (1.0, NUDGE);
            self.set = if small { hold(now + LITTLE) } else { Set::All };
        } else if pressed(button::PLAY_PAUSE) {
            (out.step, self.nudge) = (-1.0, -NUDGE);
            self.set = match self.set {
                // The first tap keeps the speed there is.
                Set::All => hold(cas),
                _ if small => hold(now - LITTLE),
                _ => hold(now.min(cas + 0.5 * MUCH) - MUCH),
            };
        }
        self.middle = if up { self.middle + dt } else { 0.0 };
        self.slows = if down { self.slows + dt } else { 0.0 };
        if self.slows > HELD {
            // All the way back, for as long as it is held, and then the speed that is left.
            (out.power, self.nudge) = (-1.0, 0.0);
            self.set = hold(cas);
        } else if self.set == Set::All {
            out.power = 1.0;
        }
        out.around = self.little && self.middle > MEANT;
        out.holds = self.little && self.middle > HELD;
        self.nudge = if self.nudge > 0.0 { (self.nudge - dt).max(0.0) } else { (self.nudge + dt).min(0.0) };
        out.nudge = if self.nudge == 0.0 { 0.0 } else { self.nudge.signum() };
        out.speed = match self.set {
            Set::Offered => offered,
            Set::By(more) => offered + more,
            Set::Hold(v) => v,
            Set::All => range.1,
        };
        out
    }

    /// Everything is on.
    pub fn all(&self) -> bool {
        self.set == Set::All
    }
    /// What the middle is, in a word or two for the screen.
    pub fn word(&self) -> &'static str {
        if self.all() { ALL_ON } else if self.little || self.since < LATE { SMALL_NOW } else { FREE_NOW }
    }
}

/// What the aircraft does by itself for somebody with four controls, said as it happens and never two at once.
#[derive(Clone, Debug, Default)]
pub struct Flags {
    waits: std::collections::VecDeque<&'static str>,
    /// Seconds that the last one has still to itself.
    left: f64,
    was: Option<Did>,
}

/// What it has done, for [`Flags`] to see the changes in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Did {
    pub wheels: bool,
    pub brake: bool,
    pub stopping: bool,
    /// A tap is a little.
    pub little: bool,
    /// The middle is the gun, and the engine is at full power by itself.
    pub gun: bool,
}

/// How long each is there, seconds.
pub const FLAG: f64 = 1.8;
pub const FREE: &str = "THE MIDDLE IS FULL POWER";
pub const SMALL: &str = "THE MIDDLE IS 5 KNOTS";
/// The same by the number for the speed, for as long as it is so; and when it is on.
pub const FREE_NOW: &str = "MIDDLE: FULL";
pub const SMALL_NOW: &str = "MIDDLE: +5";
pub const ALL_ON: &str = "FULL POWER";
pub const GUN_IS: &str = "THE MIDDLE IS THE GUN";
/// The same in the open air and in a dogfight, where the engine is at full power by itself: by the number for the speed, and
/// while it is being slowed.
pub const OWN_NOW: &str = "FULL POWER, BY ITSELF";
pub const SLOW_NOW: &str = "SLOWING, BRAKE AND ALL";

impl Flags {
    /// Once for each picture. `room` when nothing else is being said there.
    pub fn watch(&mut self, did: Did, room: bool, dt: f64) -> Option<&'static str> {
        let was = self.was.replace(did).unwrap_or(did);
        let mut say = |changed: bool, words: &'static str| {
            if changed && !self.waits.contains(&words) {
                self.waits.push_back(words);
            }
        };
        say(did.wheels != was.wheels, if did.wheels { "GEAR DOWN" } else { "GEAR UP" });
        say(did.brake && !was.brake, "SPEED BRAKE OUT");
        say(did.stopping && !was.stopping, "WHEEL BRAKES");
        say(did.little != was.little, if did.little { SMALL } else { FREE });
        say(did.gun != was.gun, if did.gun { GUN_IS } else { FREE });
        self.left -= dt;
        if self.left > 0.0 || !room {
            return None;
        }
        let words = self.waits.pop_front()?;
        self.left = FLAG;
        Some(words)
    }
    /// Another flight, and nothing in it has changed yet.
    pub fn forget(&mut self) {
        *self = Flags::default();
    }
}

/// What somebody has in front of them: a line for each control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Jet,
    /// In the open air and in a dogfight: the thumb is the jet's own stick.
    Own,
    Landing,
    Bush,
    Race,
    Helicopter,
    /// The attack helicopter in normal flight: no hook, no weapons.
    Tandem,
    /// The attack helicopter during the Turnagain Arm raid.
    Raid,
    Crew,
    Drone,
    Foot,
    Wheels,
    Tow,
    Signs,
    Back,
    Pair,
}

pub const PARTS: [Part; 16] =
    [Part::Jet, Part::Own, Part::Landing, Part::Bush, Part::Race, Part::Helicopter, Part::Tandem, Part::Raid, Part::Crew, Part::Drone, Part::Foot, Part::Wheels, Part::Tow, Part::Signs, Part::Back, Part::Pair];

/// One row: the control, and what it does.
pub type Row = (&'static str, &'static str);
pub const STEER: &str = "RING";
pub const GO: &str = "MIDDLE";
pub const SLOW: &str = "PLAY / PAUSE";
pub const BACK: &str = "BACK";
const PAUSE: Row = (BACK, "MENU, VIEW, RADIO");

/// The one place that says what the remote does. The page of controls is drawn from it.
pub fn card(part: Part) -> &'static [Row] {
    match part {
        Part::Jet => &[
            (STEER, "LEAN. LET GO: LEVEL"),
            ("RING, NEAR SIDE / FAR", "CLIMB / DIVE"),
            (GO, "ALL THE POWER"),
            (SLOW, "LESS. HELD: BRAKE"),
            ("LANDING: MIDDLE", "5 KNOTS FASTER"),
            (SLOW, "5 KNOTS SLOWER"),
            ("LANDING: HOLD MIDDLE", "GO AROUND"),
            PAUSE,
        ],
        Part::Own => &[
            (STEER, "ROLL. THE BANK STAYS"),
            ("RING, NEAR SIDE / FAR", "PULL / PUSH"),
            (GO, "THE GUN. HELD: IT FIRES"),
            ("THE ENGINE", "FULL POWER, BY ITSELF"),
            (SLOW, "HELD: SLOW, BRAKE TOO"),
            ("TAP PLAY / PAUSE", "PADLOCK"),
            PAUSE,
        ],
        Part::Landing => &[(STEER, "LEAN ON WHAT IT DOES"), (GO, "5 KNOTS FASTER"), (SLOW, "5 KNOTS SLOWER"), ("HOLD THE MIDDLE", "GO AROUND"), PAUSE],
        Part::Bush => &[(STEER, "LEAN, CLIMB, DIVE"), (GO, "THE WATCH, THEN POWER"), (SLOW, "LESS, AND BRAKES"), PAUSE],
        Part::Race => &[(STEER, "ROLL AND PITCH"), (GO, "FASTER, FULL POWER"), (SLOW, "SLOWER, OR HOLD"), PAUSE],
        Part::Helicopter => &[(STEER, "GO. LET GO: STOP"), ("HELD TO ONE SIDE", "TURN"), (GO, "UP"), (SLOW, "DOWN, OR THE HOOK"), PAUSE],
        Part::Tandem => &[(STEER, "GO. LET GO: STOP"), ("HELD TO ONE SIDE", "TURN"), (GO, "UP"), (SLOW, "DOWN"), PAUSE],
        Part::Raid => &[(STEER, "GO. LET GO: STOP"), ("HELD TO ONE SIDE", "TURN"), (GO, "HOLD GUN. TAP ROCKETS"), (SLOW, "HOLD: DROP LOW"), PAUSE],
        Part::Crew => &[
            ("FLYING: RING", "GO. LET GO: STOP"),
            ("MIDDLE, PLAY / PAUSE", "UP, DOWN"),
            ("HOIST: PLAY / PAUSE", "HOOK DOWN"),
            (GO, "HOOK UP, OR A CALL"),
            ("PRESS THE RING", "TELL THE PILOT"),
            ("REST ON THE RING", "PUSH THE CABLE"),
            (BACK, "MENU: CHANGE SEATS"),
        ],
        Part::Drone => &[(STEER, "GO. LET GO: STOP"), (GO, "UP"), (SLOW, "DOWN"), PAUSE],
        Part::Foot => &[(STEER, "WALK. PRESSED: RUN"), (GO, "WHAT THE SCREEN SAYS"), (SLOW, "THE OTHER VIEW"), PAUSE],
        Part::Wheels => &[(STEER, "STEER"), ("", "IT GOES BY ITSELF"), (GO, "FASTER"), (SLOW, "BRAKE. HELD: BACK"), PAUSE],
        Part::Tow => &[
            ("DRIVING: RING", "STEER"),
            (GO, "GO, AND FASTER"),
            (SLOW, "BRAKE"),
            ("STANDING: THE SAME", "TEN FEET BACK"),
            ("AT THE WING: RING", "THE OTHER WING"),
            (GO, "STOP"),
            PAUSE,
        ],
        Part::Signs => &[
            (GO, "ONE MORE EACH TIME"),
            ("HOLD THE MIDDLE", "A FIST"),
            ("PRESS THE RING: RIGHT", "THUMB DOWN"),
            ("LEFT", "ON ITS SIDE: 5 MORE"),
            ("FAR SIDE", "FLAT HAND"),
            ("NEAR SIDE", "NOD: THAT'S IT"),
            (SLOW, "SHOW ME THAT AGAIN"),
            ("REST ON THE RING", "STAY ON HIS WING"),
        ],
        Part::Back => &[
            ("DRIVING: RING", "STEER"),
            (GO, "ROLL, AND STOP"),
            (SLOW, "BRAKE"),
            ("ON THE RAMP: MIDDLE", "STOP"),
            ("PRESS THE FAR SIDE", "STRAIGHT BACK"),
            ("LEFT OR RIGHT", "TURN THAT WAY"),
            ("NEAR SIDE", "HOW FAR"),
            ("REST ON THE RING", "LOOK AT A WING"),
        ],
        Part::Pair => &[
            (STEER, "LEAN. LET GO: LEVEL"),
            (GO, "5 KNOTS FASTER"),
            (SLOW, "SLOWER. HELD: BRAKE"),
            ("HOLD THE MIDDLE", "LOOK AT THE OTHER"),
            PAUSE,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(touch: Option<[f32; 2]>, buttons: u32) -> DeviceInput {
        DeviceInput { device: Device::Remote as u32, touch: touch.unwrap_or_default(), touching: u32::from(touch.is_some()), buttons, pressed: buttons, ..Default::default() }
    }

    #[test]
    fn the_ring_under_the_left_thumb_steers_as_it_looks_from_there() {
        // The top of the remote is on the left. Its own right is away from the player.
        for (own, seen) in [(button::UP, [-1.0, 0.0]), (button::DOWN, [1.0, 0.0]), (button::RIGHT, [0.0, 1.0]), (button::LEFT, [0.0, -1.0])] {
            assert_eq!(sideways(&remote(None, own), End::Left).left, seen);
            let [x, y] = seen;
            assert_eq!(sideways(&remote(None, own), End::Right).left, [-x, -y].map(|v| v + 0.0));
        }
        assert_eq!(sideways(&remote(None, button::UP), End::Left).pressed, button::LEFT);
    }

    #[test]
    fn a_thumb_that_rests_is_gentle_one_that_presses_is_not_and_one_on_the_middle_does_nothing() {
        let left = |touch, buttons| sideways(&remote(Some(touch), buttons), End::Left).left;
        assert_eq!(left([0.2, -0.2], 0), [0.0; 2]);
        assert_eq!(left([0.3, 0.1], button::CLICK), [0.0; 2]);
        let edge = left([0.0, -1.0], 0);
        assert!((edge[0] - RESTS).abs() < 1e-5 && edge[1].abs() < 1e-5);
        assert!((0.1..0.5).contains(&left([0.0, -0.7], 0)[0]));
        // Between two of its names a press goes between them.
        let both = left([0.6, -0.6], button::DOWN);
        assert!((both[0] - both[1]).abs() < 1e-5 && (both[0] - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "{both:?}");
        let again = sideways(&sideways(&remote(Some([0.6, -0.6]), button::DOWN), End::Left), End::Left);
        assert_eq!(again.left, both, "it is turned once");
    }

    const DT: f64 = 1.0 / 60.0;
    const RANGE: (f64, f64) = (180.0 * KT, 650.0 * KT);

    struct Thumb {
        boost: Boost,
        cas: f64,
        little: bool,
    }
    impl Thumb {
        fn for_seconds(&mut self, buttons: u32, seconds: f64) -> Vec<Asks> {
            (0..(seconds / DT).round() as u32)
                .map(|i| {
                    let input = DeviceInput { pressed: if i == 0 { buttons } else { 0 }, ..remote(None, buttons) };
                    self.boost.read(&input, self.little, 400.0 * KT, self.cas, RANGE, DT)
                })
                .collect()
        }
        fn tap(&mut self, b: u32) -> Asks {
            self.for_seconds(b, 0.08);
            *self.for_seconds(0, 0.1).last().unwrap()
        }
    }

    #[test]
    fn in_a_fight_one_press_is_everything_and_the_other_thumb_brings_it_back() {
        let mut t = Thumb { boost: Boost::default(), cas: 400.0 * KT, little: false };
        assert_eq!(t.for_seconds(0, 0.1)[0].speed, 400.0 * KT);
        assert_eq!(t.tap(button::CLICK).power, 1.0);
        t.cas = 520.0 * KT;
        let one = t.tap(button::PLAY_PAUSE);
        assert!(one.power == 0.0 && (one.speed - 520.0 * KT).abs() < 1.0, "the speed there is");
        assert!((t.tap(button::PLAY_PAUSE).speed - 470.0 * KT).abs() < 1.0);
        assert_eq!(t.for_seconds(button::PLAY_PAUSE, 0.8).last().unwrap().power, -1.0);
        t.cas = 300.0 * KT;
        t.for_seconds(button::PLAY_PAUSE, 0.6);
        let left = *t.for_seconds(0, 0.1).last().unwrap();
        assert!(left.power == 0.0 && (left.speed - 300.0 * KT).abs() < 1.0);
    }

    /// Tapping all the way through the change and back, whenever it comes: never the burner by surprise.
    #[test]
    fn there_is_never_a_surprise_at_the_change() {
        for offset in 0..90 {
            let mut t = Thumb { boost: Boost::default(), cas: 200.0 * KT, little: true };
            t.for_seconds(0, 0.5);
            // Taps every 0.4 s while landing, which stops being that somewhere among them.
            for i in 0..240 {
                t.little = i < offset;
                let on = i % 24 < 6;
                let input = DeviceInput { pressed: if i % 24 == 0 { button::CLICK } else { 0 }, ..remote(None, if on { button::CLICK } else { 0 }) };
                let asks = t.boost.read(&input, t.little, 150.0 * KT, t.cas, RANGE, DT);
                assert!(i > offset + 85 || asks.power == 0.0, "{offset} {i}: {asks:?}");
            }
            // And whoever has it on when it becomes a landing has it taken off, but not under his thumb.
            let mut t = Thumb { boost: Boost::default(), cas: 300.0 * KT, little: false };
            t.for_seconds(button::CLICK, 0.3);
            t.little = true;
            assert!(t.for_seconds(button::CLICK, 0.5).iter().all(|a| !a.around && (a.power == 1.0 || a.step == 1.0)));
            assert_eq!(t.for_seconds(0, 0.1).last().unwrap().power, 0.0);
        }
    }

    #[test]
    fn landing_a_tap_is_five_knots_and_holding_on_goes_around() {
        let mut t = Thumb { boost: Boost::default(), cas: 150.0 * KT, little: true };
        t.for_seconds(0, 0.1);
        let before = t.for_seconds(0, 0.1)[0].speed;
        let after = t.tap(button::CLICK);
        assert!(after.power == 0.0 && (after.speed - before - LITTLE).abs() < 1e-9);
        assert!((t.tap(button::PLAY_PAUSE).speed - before).abs() < 1e-9);
        assert!(t.for_seconds(button::CLICK, 0.6).iter().all(|a| !a.around));
        assert!(t.for_seconds(button::CLICK, 0.8).last().unwrap().around);
    }
}
