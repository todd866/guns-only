//! The dogfight: one aircraft against another with the gun, as the player's hands find it.
//!
//! The first part is about the hands. In the open air nothing may stop a roll or a pull but the jet's own limits and the late
//! ground pull-up, on a remote, a pad and keys. What each of them gets out of the jet is printed, beside what there was before.

use guns_app::dogfight::Phase;
use guns_app::{scripted, App};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{DT, Device, DeviceInput, V3, button, key, v3};
use guns_flight::f22;
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

/// Whose hands: the remote's ring, a pad, or keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Remote,
    Pad,
    Keys,
}
const HANDS: [Hand; 3] = [Hand::Remote, Hand::Pad, Hand::Keys];

impl std::fmt::Display for Hand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Hand::Remote => "REMOTE",
            Hand::Pad => "PAD",
            Hand::Keys => "KEYS",
        })
    }
}

/// Over the flats, with the mountains on three sides and room under him: where the practice fight begins.
fn high(ground: &Ground) -> V3 {
    v3(-5_000.0, 3_600.0f64.max(ground.height(-5_000.0, 22_000.0) + 2_500.0), 22_000.0)
}

/// In the river valley, at the narrows, going up it: a real valley with walls on both sides.
fn valley(ground: &Ground) -> (V3, f64) {
    (v3(12_000.0, ground.height(12_000.0, 21_000.0) + 300.0, 21_000.0), 112.0)
}

fn alaska() -> Arc<Ground> {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    })
    .clone()
}

/// What the settings say: whether the hands are helped ("easy") or the jet's own ("stick").
fn app(saved: &str) -> App {
    App::new(Box::new(alaska()), format!("begun yes\nview chase\nflying {saved}\n").as_bytes(), false)
}

/// A flight in the open air, from a place, with these hands.
struct Flying {
    app: App,
    time: f64,
    ground: Arc<Ground>,
}

fn in_the_open(saved: &str, at: V3, heading: f64, knots: f64) -> Flying {
    let mut app = app(saved);
    app.fly_from(at, heading, knots);
    let mut f = Flying { app, time: 1_000.0, ground: alaska() };
    f.settle(1.0);
    f
}

impl Flying {
    /// One picture with whatever is in the hands.
    fn step_input(&mut self, input: DeviceInput) {
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &input);
    }
}

/// The opening roll draws the pursuer into a nearly vertical dive.
/// A moment of matching stick used to end the pull and take it up
/// repeatedly, all the way to the ground.
#[test]
fn steep_dive_warns_then_recovers_in_one_pull() {
    for (device, seed) in [(Device::Pad, 1), (Device::Remote, 1), (Device::Keyboard, 3)] {
        let mut f = in_the_open("easy\nblackout on", high(&alaska()), 0.0, 370.0);
        f.app.fight_seeded(8, seed);
        let mut pilot = scripted::Player::new(device, scripted::Skill::First).another(seed);
        let (mut warned, mut taken, mut back) = (None, None, None);
        let (mut peak, mut low) = (0.0_f64, f64::INFINITY);
        for i in 1..=75 * 60 {
            let input = pilot.input(&f.app, 1.0 / 60.0);
            f.step_input(input);
            let frame = f.app.frame();
            let guard = frame.gcas;
            let jet = frame.player;
            assert!(jet.alive && !jet.on_ground, "{device:?} tick {i}");
            low = low.min(jet.agl);
            let t = f64::from(i) / 60.0;
            // Ten seconds after he has it back, what comes is another dive.
            if back.is_some_and(|back| t > back + 10.0) { break; }
            if guard.flying {
                assert!(guard.time_to_go.is_none() && back.is_none(), "{device:?} {t}");
                if taken.is_none() {
                    assert!(jet.vel.y < -150.0);
                    taken = Some(t);
                }
                peak = peak.max(jet.g);
            } else if taken.is_some() {
                if back.is_none() {
                    assert!(jet.vel.y >= -1.0, "{device:?} gave up while sinking at {}", jet.vel.y);
                    back = Some(t);
                }
            } else if guard.time_to_go.is_some() {
                warned.get_or_insert(t);
            } else {
                assert!(warned.is_none(), "{device:?} warning blinked out at {t}");
            }
        }
        let lead = taken.expect("no automatic pull") - warned.expect("no advance warning");
        println!("{device:?} warning {lead:.2} s, pull {taken:?} to {back:?}, {peak:.2} G, lowest {low:.1} m");
        assert!(lead > 0.4 && back.is_some() && low > 3.0 && peak <= f22::G_LIMIT + 0.25);
    }
}

/// A warning in a dive leaves time to act on it. With the key pulled four tenths of a second after it comes on the jet clears the
/// ground without help, and the warning goes. With nothing done about it the jet is taken, and clears it as well.
#[test]
fn a_dive_can_be_flown_out_of_on_the_keyboard_when_the_warning_comes() {
    for pulls in [true, false] {
        let mut f = in_the_open("easy\nblackout on", high(&alaska()), 0.0, 450.0);
        f.app.fight_seeded(0, 1);
        let (mut was, mut over, mut steep, mut warned, mut clear, mut taken) = (0, false, false, None, None, false);
        let mut low = f64::INFINITY;
        for i in 1..=60 * 60 {
            // On its back, a pull goes down. Then the wings are rolled level again.
            let up = f.app.frame().player.att.up().y;
            over |= up < -0.9;
            let held = if !over { key::RIGHT } else if !steep { key::DOWN } else if up < 0.3 { key::RIGHT } else if pulls && warned.is_some_and(|at| i >= at + 24) && f.app.frame().player.vel.y < 0.0 { key::DOWN } else { 0 };
            f.step_input(DeviceInput { device: Device::Keyboard as u32, keys: held, keys_pressed: held & !was, ..Default::default() });
            was = held;
            let frame = f.app.frame();
            let jet = frame.player;
            assert!(jet.alive && !jet.on_ground, "pulls {pulls} tick {i}");
            steep |= jet.vel.elevation() < -55f64.to_radians();
            low = low.min(jet.agl);
            taken |= frame.gcas.flying;
            if frame.gcas.time_to_go.is_some() { warned.get_or_insert(i); } else if warned.is_some() && jet.vel.y > 0.0 { clear.get_or_insert(i); }
            if clear.is_some_and(|at| i > at + 120) { break; }
        }
        println!("keys pull {pulls}: warned {warned:?}, clear {clear:?}, taken {taken}, lowest {low:.0} m");
        assert!(warned.is_some() && clear.is_some(), "pulls {pulls}: {warned:?} {clear:?}");
        assert_eq!(taken, !pulls);
        assert!(low > 7.0, "pulls {pulls}: {low}");
    }
}

/// One fight against one rung of the ladder.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Outcome {
    won: bool,
    lost: bool,
    /// He got away, or the player did.
    left: bool,
    /// Nothing was decided in the time.
    undecided: bool,
    seconds: f64,
    shots: u32,
    hits: u32,
    taken: f64,
    his: u32,
    nearest: f64,
    /// Smallest sight error seen in range, radians.
    best: f64,
    /// Longest continuous loss of contact in seconds.
    longest_blind: f64,
    end: Option<guns_app::dogfight::fight::End>,
    seconds_out: f64,
}

fn fly_a_fight(hand: Hand, skill: scripted::Skill, rung: usize, most: f64, seed: u64) -> Outcome {
    with_response(hand, skill, rung, most, seed, false)
}

fn with_response(hand: Hand, skill: scripted::Skill, rung: usize, most: f64, seed: u64, respond: bool) -> Outcome {
    // The menu resets position, heading and speed. Vary the two pilots and
    // turn blackout off for one run in four, as a player can do.
    let blackout = if seed % 4 == 3 { "off" } else { "on" };
    let mut f = in_the_open(&format!("easy\nblackout {blackout}"), high(&alaska()), (seed * 97 % 24) as f64 * 15.0, 370.0 + 30.0 * (seed % 3) as f64);
    f.app.fight_seeded(rung, seed);
    // Whoever is not there presses the same buttons as anybody else, on the device in his hands.
    let mut pilot = scripted::Player::new(match hand { Hand::Remote => Device::Remote, Hand::Pad => Device::Pad, Hand::Keys => Device::Keyboard }, skill).another(seed);
    let from = f.time;
    let (mut won, mut lost, mut left) = (false, false, false);
    let mut nearest = f64::INFINITY;
    let (mut best, mut longest_blind) = (f64::INFINITY, 0.0_f64);
    let (mut out, mut rest) = (0, 0);
    while f.time - from < most {
        let mut input = pilot.input(&f.app, 1.0 / 60.0);
        // Only this test pilot responds. Give him 0.4 s to notice the cue,
        // then release back pressure for 1.4 s without giving up the roll.
        if respond && rest == 0 && f.app.dogfight().unload(f.app.frame()) { rest = 108; }
        if rest > 0 {
            if rest <= 84 {
                input.keys &= !key::DOWN;
                input.keys_pressed &= !key::DOWN;
                input.left[1] = 0.0;
            }
            rest -= 1;
        }
        f.step_input(input);
        if f.app.frame().pilot.awake == 0.0 { out += 1; }
        // Both positions must come from the same interpolated picture.
        if let Some(other) = f.app.dogfight().seen() {
            let range = (other - f.app.frame().player.pos).length();
            nearest = nearest.min(range);
        }
        let phase = f.app.dogfight().phase;
        if phase == Phase::Fight && let Some(other) = f.app.dogfight().other() {
            longest_blind = longest_blind.max(other.blind);
            if let Some(off) = other.thinks { best = best.min(off); }
        }
        (won, lost, left) = (phase == Phase::Won, phase == Phase::Lost, phase == Phase::Left);
        if won || lost || left {
            break;
        }
    }
    let fight = f.app.dogfight();
    if won && fight.guns.hits == 0 {
        println!("{hand} {skill:?} rung {rung} seed {seed} won without a hit at {:.1}s", f.time - from);
    }
    Outcome {
        won, lost, left, best, longest_blind, end: fight.end, nearest, undecided: !(won || lost || left),
        seconds: f.time - from, shots: fight.guns.shots, hits: fight.guns.hits, taken: fight.beatings().0,
        his: fight.other().map_or(0, |o| 480 - o.gun.left),
        seconds_out: f64::from(out) / 60.0,
    }
}

impl Flying {
    fn jet(&self) -> guns_core::JetFrame {
        self.app.frame().player
    }

    /// `roll` is right and `pull` is back, each -1..1. So many seconds of it, with the gun held or not.
    fn fly(&mut self, hand: Hand, seconds: f64, roll: f32, pull: f32, fire: bool) -> Seen {
        let mut seen = Seen::new(self);
        for _ in 0..(seconds * 60.0) as u32 {
            seen.step(self, hand, roll, pull, fire, false);
        }
        seen
    }

    /// The same with what slows the aircraft held.
    fn slowed(&mut self, hand: Hand, seconds: f64) -> Seen {
        let mut seen = Seen::new(self);
        for _ in 0..(seconds * 60.0) as u32 {
            seen.step(self, hand, 0.0, 0.0, false, true);
        }
        seen
    }

    /// Roll the wings to this bank, right positive, pulling or not, and stop there.
    fn banked(&mut self, hand: Hand, wanted: f64, pull: f32) -> Seen {
        let mut seen = Seen::new(self);
        while seen.steps < 2 || (wanted - bank(&self.jet())).abs() > deg(5.0) {
            assert!(seen.steps < 60 * 20, "it did not roll to {wanted}");
            seen.step(self, hand, if wanted > bank(&self.jet()) { 1.0 } else { -1.0 }, pull, false, false);
        }
        seen
    }

    /// Pull or push until the way of the jet has turned this far from where it was, and stop.
    fn turned(&mut self, hand: Hand, round: f64, pull: f32) -> Seen {
        let mut seen = Seen::new(self);
        while seen.steps < 2 || seen.swept < round {
            assert!(seen.steps < 60 * 60, "it did not turn {round}");
            seen.step(self, hand, 0.0, pull, false, false);
        }
        seen
    }

    /// Let it settle, hands off.
    fn settle(&mut self, seconds: f64) {
        self.fly(Hand::Pad, seconds, 0.0, 0.0, false);
    }
}

/// Bank of the wings about the way of the jet, right positive, -pi..pi.
fn bank(jet: &guns_core::JetFrame) -> f64 {
    let along = jet.vel.unit_or(jet.att.forward());
    let lift = (V3::UP - along * V3::UP.dot(along)).unit_or(jet.att.up());
    let up = jet.att.up();
    guns_core::math::atan2(up.dot(lift.cross(along)), up.dot(lift))
}

/// What came of a stretch of flying.
struct Seen {
    steps: u32,
    /// How far the wings have come round since the first picture, either way.
    rolled: f64,
    /// How far the way of the jet has turned since the first picture.
    swept: f64,
    g_most: f64,
    /// Seconds into it that the most G was first reached.
    g_soon: f64,
    to_ninety: Option<f64>,
    over_the_top: Option<f64>,
    /// The fastest the way of the jet turned, degrees a second.
    rate: f64,
    lowest: f64,
    gcas: bool,
    last: guns_core::JetFrame,
    was: guns_core::JetFrame,
}

impl Seen {
    fn new(f: &Flying) -> Seen {
        let jet = f.jet();
        Seen { steps: 0, rolled: 0.0, swept: 0.0, g_most: 0.0, g_soon: 0.0, to_ninety: None, over_the_top: None, rate: 0.0, lowest: f64::MAX, gcas: false, last: jet, was: jet }
    }

    /// One picture. `slow` is what slows the aircraft: Play/Pause, the left trigger, S.
    /// On a pad the F-22 fires with RB and uses RT / LT for power.
    fn step(&mut self, f: &mut Flying, hand: Hand, roll: f32, pull: f32, fire: bool, slow: bool) {
        let first = self.steps == 0;
        self.steps += 1;
        let (roll, pull) = (roll as f64, pull as f64);
        let on = |bit: u32, want: bool| if want { bit } else { 0 };
        let mut input = match hand {
            Hand::Remote => DeviceInput { device: Device::Remote as u32, left: [roll as f32, -pull as f32], touching: 1, buttons: on(button::CLICK, fire) | on(button::PLAY_PAUSE, slow), ..Default::default() },
            Hand::Pad => DeviceInput { device: Device::Pad as u32, pads: 1, left: [roll as f32, -pull as f32], buttons: on(button::RB, fire), triggers: [if slow { 1.0 } else { 0.0 }, 0.0], ..Default::default() },
            Hand::Keys => DeviceInput {
                device: Device::Keyboard as u32,
                keys: on(key::RIGHT, roll > 0.5) | on(key::LEFT, roll < -0.5) | on(key::DOWN, pull > 0.5) | on(key::UP, pull < -0.5) | on(key::SPACE, fire) | on(key::S, slow),
                keys_pressed: if first { on(key::RIGHT, roll > 0.5) | on(key::LEFT, roll < -0.5) | on(key::DOWN, pull > 0.5) | on(key::UP, pull < -0.5) | on(key::SPACE, fire) } else { 0 },
                ..Default::default()
            },
        };
        input.pressed = if first { input.buttons } else { 0 };
        f.time += 1.0 / 60.0;
        f.app.advance(f.time, &input);
        let jet = f.jet();
        let along = |j: &guns_core::JetFrame| j.vel.unit_or(j.att.forward());
        // How far the wings have come round since the last picture, by the shortest way.
        let turn = |a: V3, b: V3, way: V3| a.reject(way).angle_to(b.reject(way)) * if a.reject(way).dot(b.reject(way).cross(way)) < 0.0 { -1.0 } else { 1.0 };
        self.rolled -= turn(self.was.att.up(), jet.att.up(), along(&jet));
        let swept = along(&self.was).angle_to(along(&jet));
        self.swept += swept;
        self.rate = self.rate.max(swept * 60.0);
        if jet.g > self.g_most {
            (self.g_most, self.g_soon) = (jet.g, f64::from(self.steps) / 60.0);
        }
        if self.to_ninety.is_none() && self.rolled.abs() >= deg(90.0) {
            self.to_ninety = Some(f64::from(self.steps) / 60.0);
        }
        if self.over_the_top.is_none() && jet.att.up().y < -0.5 && self.swept > deg(60.0) {
            self.over_the_top = Some(f64::from(self.steps) / 60.0);
        }
        self.lowest = self.lowest.min(jet.pos.y - f.ground.height(jet.pos.x, jet.pos.z));
        self.gcas |= f.app.frame().gcas.flying;
        (self.last, self.was) = (jet, jet);
    }
}

/// Level, at 400 knots: from there a full pull is the whole of what the jet has. In the tests of the hands the body's own limit is
/// switched off, as a player can switch it off: what a full pull held too long does to the pilot is a test of its own.
fn straight(saved: &str) -> Flying {
    in_the_open(&format!("{saved}\nblackout off"), high(&alaska()), 60.0, 400.0)
}

#[test]
fn what_the_hands_get_out_of_the_jet() {
    println!("\n what the hands get out of the jet, in the open air, at 400 knots");
    let again = |app: &mut App| app.fly_from(high(&alaska()), 60.0, 400.0);
    for hand in HANDS {
        // Easy or the jet's own stick makes no difference here, and must not: so it is the first that is flown.
        what_a_hand_gets(hand, "easy", again);
    }
    // What there was before is still in the practice with a camera, where the thumb leans and the jet is looked after.
    println!("\n and in the practice with a camera, as it was");
    what_a_hand_gets(Hand::Remote, "easy", |app| app.fly_to(guns_app::Go::Duel, &DeviceInput::default()));
}

/// One row: rolling, pulling, and a turn, each from a fresh flight over the flats.
fn what_a_hand_gets(hand: Hand, saved: &str, again: impl Fn(&mut App)) {
    let fresh = || {
        let mut f = in_the_open(saved, high(&alaska()), 60.0, 400.0);
        again(&mut f.app);
        f.time += 60.0;
        f.settle(3.0);
        f
    };
    // Rolling: hard to the right for four seconds, then let go for three.
    let mut f = fresh();
    let rolled = f.fly(hand, 4.0, 1.0, 0.0, false);
    f.settle(0.5);
    let held = to_deg(bank(&f.jet()));
    f.settle(3.0);
    let after = to_deg(bank(&f.jet()));
    // Pulling: straight back from level for six seconds.
    let mut f = fresh();
    let pulled = f.fly(hand, 6.0, 0.0, 1.0, false);
    // A turn, as a fight goes round: rolled to 60 degrees, then pulled for six without rolling.
    let mut f = fresh();
    let to = f.banked(hand, deg(60.0), 0.0);
    let (began, how_long) = (f.jet(), to.steps);
    let turned = f.fly(hand, 6.0, 0.0, 1.0, false);
    println!(
        "  {hand:<6} {saved:<5} | roll {:5.1} deg/s, 90 in {:4.2} s, {:5.0} in 4 s, let go at {held:+6.1}, 3 s later {after:+6.1} | pull {:4.1} G, from {:4.2} s, {:5.1} deg/s at most | 60 of bank in {:4.2} s, then {:4.1} deg/s, bank {:+6.1}, {:4.1} G, {:4.0} kt lost",
        to_deg(rolled.rolled / 4.0),
        rolled.to_ninety.unwrap_or(f64::NAN),
        to_deg(rolled.rolled),
        pulled.g_most,
        pulled.g_soon,
        to_deg(pulled.rate),
        f64::from(how_long) / 60.0,
        to_deg(turned.swept / 6.0),
        to_deg(bank(&turned.last)),
        turned.g_most,
        (began.cas - turned.last.cas) / KT,
    );
}

/// Everything that is asked of the open air, on one kind of hands.
fn nothing_stops_it(hand: Hand, saved: &str) {
    // It rolls all the way round, and as far again, and the bank stays where it was let go.
    let mut f = straight(saved);
    let rolled = f.fly(hand, 8.0, 1.0, 0.0, false);
    assert!(to_deg(rolled.rolled) > 700.0 && rolled.to_ninety.is_some_and(|t| t < 2.0), "{hand:?} {saved}: rolled {} degrees, 90 in {:?}", to_deg(rolled.rolled), rolled.to_ninety);
    assert!(!rolled.gcas, "{hand:?} {saved}: something pulled it up while it rolled");
    // The wings take a moment to stop, and then stay.
    f.settle(0.5);
    let held = bank(&f.jet());
    f.settle(3.0);
    assert!((bank(&f.jet()) - held).abs() < deg(6.0), "{hand:?} {saved}: the bank was {held} and is {}", bank(&f.jet()));

    // A pull goes over the top and round: a loop, out the right way up, and as hard as the jet goes at that speed.
    let mut f = straight(saved);
    let looped = f.turned(hand, deg(360.0), 1.0);
    assert!(looped.over_the_top.is_some(), "{hand:?} {saved}: over the top at {:?}", looped.over_the_top);
    // A key gives most of a pull and not all of it, so that a press is not a kick: the rest have the whole of what the jet has.
    let most = if hand == Hand::Keys { 6.0 } else { 8.0 };
    assert!(looped.g_most > most && looped.g_soon < 3.0, "{hand:?} {saved}: {} G, first at {} s", looped.g_most, looped.g_soon);
    assert!(looped.last.g <= f22::G_LIMIT + 0.2 && looped.lowest > 300.0 && !looped.gcas, "{hand:?} {saved}: {} G, {} m over the ground", looped.last.g, looped.lowest);
    assert!(f.jet().att.up().y > 0.9, "{hand:?} {saved}: not the right way up after a loop");

    // Upside down, and let go: it stays upside down, on the path it has.
    let mut f = straight(saved);
    f.banked(hand, deg(180.0), 0.0);
    f.settle(1.0);
    let kept = f.jet();
    assert!(kept.att.up().y < -0.9, "{hand:?} {saved}: it did not stay upside down: {:.2}", kept.att.up().y);
    // A split S: from upside down, down through the vertical and out the right way up, a long way down.
    let top = kept.pos.y;
    let fell = f.turned(hand, deg(178.0), 1.0);
    assert!(f.jet().att.up().y > 0.9 && f.jet().pos.y < top - 900.0, "{hand:?} {saved}: up {:.2}, {} m", f.jet().att.up().y, f.jet().pos.y - top);
    assert!(!fell.gcas && f.jet().alive, "{hand:?} {saved}: pulled up {}", fell.gcas);

    // Reverses hard: from a hard turn to the right, roll across with the pull still on, and out turning the other way.
    let mut f = straight(saved);
    f.banked(hand, deg(75.0), 0.0);
    let right = f.fly(hand, 3.0, 0.0, 1.0, false);
    assert!(bank(&right.last) > deg(30.0), "{hand:?} {saved}: bank {} before the reverse", to_deg(bank(&right.last)));
    let across = f.banked(hand, deg(-75.0), 1.0);
    assert!(across.g_most > 4.0 && across.last.g > 2.0, "{hand:?} {saved}: it unloaded in the reverse: {} G at most, {} at the end", across.g_most, across.last.g);
    let other = f.fly(hand, 4.0, 0.0, 1.0, false);
    assert!(bank(&other.last) < deg(-45.0) && other.g_most > 2.5, "{hand:?} {saved}: bank {} after the reverse", to_deg(bank(&other.last)));

    // A valley, upside down: rolled over in the narrows. A thumb lifts and the jet goes up the valley on its back; a stick and
    // keys hold the push that any jet needs upside down, as a hand would, a little more and a little less.
    let (at, heading) = valley(&alaska());
    let mut f = in_the_open(saved, V3 { y: at.y + 300.0, ..at }, heading, 330.0);
    f.banked(hand, deg(180.0), 0.0);
    let mut on_its_back = Seen::new(&f);
    let mut was = f.jet().vel.elevation();
    while on_its_back.steps < 60 * 10 {
        // Which way the way of it is going, in degrees a second: upside down a pull sends it down and a push up.
        let climb = f.jet().vel.elevation();
        let push = match hand {
            Hand::Remote => 0.0,
            // Half of it holds it up; the rest answers how far it has come off level and how fast.
            Hand::Pad => (-1.0 + (to_deg(climb) * 0.12 + to_deg(climb - was) * 60.0 * 0.04).clamp(-0.45, 0.45)) as f32,
            Hand::Keys => if to_deg(climb) + to_deg(climb - was) * 60.0 * 0.3 > 1.0 { 0.0 } else { -1.0 },
        };
        on_its_back.step(&mut f, hand, 0.0, push, false, false);
        was = climb;
    }
    assert!(f.jet().att.up().y < -0.9 && !on_its_back.gcas && f.jet().alive, "{hand:?} {saved}: up {:.2}, pulled up {}, alive {}", f.jet().att.up().y, on_its_back.gcas, f.jet().alive);
    assert!(on_its_back.lowest > 150.0, "{hand:?} {saved}: {} m over the ground", on_its_back.lowest);

    // Upside down with nothing held, a stick and keys are like any jet: the wings stay where they are and it sags, and nothing
    // steers it while there is room.
    let mut f = straight(saved);
    f.banked(hand, deg(180.0), 0.0);
    let sagged = f.fly(hand, 6.0, 0.0, 0.0, false);
    assert!(!sagged.gcas && f.jet().alive, "{hand:?} {saved}: pulled up {} with room under it", sagged.gcas);
}

#[test]
fn nothing_stops_a_thumb_on_the_remote() {
    nothing_stops_it(Hand::Remote, "easy");
}

#[test]
fn nothing_stops_a_stick_on_a_pad_whatever_help_says() {
    nothing_stops_it(Hand::Pad, "stick");
    nothing_stops_it(Hand::Pad, "easy");
}

#[test]
fn nothing_stops_keys_whatever_help_says() {
    nothing_stops_it(Hand::Keys, "stick");
    nothing_stops_it(Hand::Keys, "easy");
}

/// The practice fight with a camera keeps the help it had: a thumb leans, and when it lifts the jet comes back to level.
#[test]
fn the_practice_with_a_camera_keeps_its_help() {
    let mut a = app("easy");
    a.fly_to(guns_app::Go::Duel, &DeviceInput::default());
    let mut f = Flying { app: a, time: 1_000.0, ground: alaska() };
    f.settle(3.0);
    let rolled = f.fly(Hand::Remote, 6.0, 1.0, 0.0, false);
    assert!(rolled.to_ninety.is_none(), "a thumb leaned {} degrees: a practice fight is flown by leaning", to_deg(rolled.rolled));
    f.settle(3.0);
    assert!(bank(&f.jet()).abs() < deg(5.0), "it did not come back to level: {}", to_deg(bank(&f.jet())));
}

/// The late ground pull-up is all that is left, and it is there: pointed at the flats and kept there, the jet comes out.
#[test]
fn the_late_pull_up_is_all_that_is_left() {
    let mut f = straight("easy");
    let fell = f.fly(Hand::Pad, 3.0, 0.0, -1.0, false);
    assert!(!fell.gcas, "it came in while there was room");
    let out = f.fly(Hand::Pad, 25.0, 0.0, -1.0, false);
    assert!(out.gcas && f.jet().alive && out.lowest > 0.0, "pulled up {}, alive {}, {} m over the ground", out.gcas, f.jet().alive, out.lowest);
}


/// A fight from the door's first line: he is there at once, and the fight is on at the pass.
#[test]
fn a_fight_begins_head_on_and_is_on_at_the_pass() {
    let mut f = straight("easy");
    f.app.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
    let him = f.app.dogfight().other().expect("he is there at once");
    let to = him.jet().pos - f.jet().pos;
    let began = f.time;
    println!("he begins {:.0} m off, {:.0} m to the left, at {:.0} kt; the player is at {:.0} m and {:.0} kt", to.length(), to.x, him.jet().cas() / KT, f.jet().pos.y, f.jet().cas / KT);
    assert!((to.length() - 1_800.0).abs() < 100.0 && to.dot(f.jet().att.forward()) > 0.0, "{to:?}");
    let (mut on_at, mut nearest) = (f64::MAX, f64::MAX);
    let mut at = began;
    while at - began < 30.0 {
        at += 1.0 / 60.0;
        f.app.advance(at, &DeviceInput { device: Device::Keyboard as u32, ..Default::default() });
        let fight = f.app.dogfight();
        if let Some(him) = fight.other() {
            nearest = nearest.min((him.jet().pos - f.jet().pos).length());
        }
        if fight.phase == Phase::Fight {
            on_at = at - began;
            break;
        }
    }
    println!("the fight is on at {on_at:.1} s; they pass {nearest:.0} m apart");
    // Already close: going within three seconds of the press, and on at the pass. They pass clear of each other.
    assert!(on_at < 6.0 && nearest > 250.0, "{on_at:.1} s, {nearest:.0} m apart");
    assert_eq!(f.app.dogfight().who().0, "TURNER");
}

/// What the table says, for each kind of hands: of so many fights on each rung of the ladder, how many a pilot of each skill
/// wins, loses and leaves, and how long a fight that was decided lasted. Each fight is another of its kind.
const RUNGS: [usize; 6] = [0, 1, 2, 4, 6, 8];
/// Three of the scripted pilots, from the newest to an old hand.
const PILOTS: [scripted::Skill; 3] = [scripted::Skill::First, scripted::Skill::Regular, scripted::Skill::Expert];
const FIGHTS: u64 = 8;

fn pilot_name(skill: scripted::Skill) -> &'static str {
    match skill {
        scripted::Skill::First => "FIRST",
        scripted::Skill::Regular => "REGULAR",
        scripted::Skill::Expert => "EXPERT",
        scripted::Skill::Perfect => "PERFECT",
    }
}

/// One row for one pilot: the cells, and over all the rungs how many were won, lost, left and undecided.
fn row(hand: Hand, skill: scripted::Skill) -> (Vec<String>, [usize; 4]) {
    let mut all = [0; 4];
    let cells: Vec<String> = RUNGS
        .iter()
        .map(|rung| {
            let fought: Vec<Outcome> = (0..FIGHTS).map(|seed| fly_a_fight(hand, skill, *rung, 90.0, seed)).collect();
            if *rung == 0 {
                use guns_app::dogfight::fight::End;
                assert!(fought.iter().all(|o| o.end != Some(End::Collided)), "{hand} {skill:?} opening collision");
                if skill == scripted::Skill::First {
                    let fired = fought.iter().filter(|o| o.shots > 0).count();
                    assert!(fired >= 2 && fought.iter().any(|o| o.hits > 0), "{hand} no usable opening: {fought:?}");
                } else {
                    let decided = fought.iter().filter(|o| o.won && o.hits > 0 || o.end == Some(End::Shot)).count();
                    assert!(decided >= fought.len() / 2, "{hand} {skill:?} opening fights decided by hits: {decided}");
                }
            }
            if *rung + 1 == guns_app::dogfight::fight::LADDER.len() && skill == scripted::Skill::Expert {
                use guns_app::dogfight::fight::End;
                assert!(fought.iter().all(|o| o.end != Some(End::Collided)), "{hand} last roller collision");
            }
            // The last before the aces fires back at whoever lets him. An old hand has him in the sight at the first turn.
            if *rung + 1 == guns_app::dogfight::fight::LADDER.len() && skill == scripted::Skill::First {
                assert!(fought.iter().any(|o| o.his > 0 && o.taken > 0.0), "{hand} no return fire before the aces");
            }
            let count = |of: fn(&Outcome) -> bool| fought.iter().filter(|o| of(o)).count();
            let won = count(|o| o.won);
            let lost = count(|o| o.lost);
            // Whoever has never flown brings the very first one down, whatever is in his hands.
            assert!(*rung > 0 || won + 1 >= fought.len(), "{hand} {skill:?} won {won} of {} opening fights", fought.len());
            let left = count(|o| o.left);
            let mean = fought.iter().filter(|o| o.won || o.lost).map(|o| o.seconds).sum::<f64>() / (won + lost).max(1) as f64;
            println!("{hand} {} rung {rung}: he fired {:?} and hurt {:?}", pilot_name(skill), fought.iter().map(|o| o.his).collect::<Vec<_>>(), fought.iter().map(|o| (o.taken * 100.0) as u32).collect::<Vec<_>>());
            let cell = [won, lost, left, FIGHTS as usize - won - lost - left];
            all = std::array::from_fn(|k| all[k] + cell[k]);
            format!("{:2}/{:2}/{:2}/{:2} {:3.0}", cell[0], cell[1], cell[2], cell[3], mean)
        })
        .collect();
    (cells, all)
}

fn table(hand: Hand) -> Vec<[usize; 4]> {
    let ladder = guns_app::dogfight::fight::LADDER;
    println!("\n {hand}: of {FIGHTS} fights on each rung, won / lost / left / undecided, and the mean length of a fight that was decided, seconds");
    println!("  {:<8} | {}", "pilot", RUNGS.iter().map(|k| format!("{:<10}     ", format!("{} {}", ladder[*k].sort.name(), ladder[*k].skill + 1))).collect::<String>());
    let mut rows = Vec::new();
    for skill in PILOTS {
        let (cells, all) = row(hand, skill);
        println!("  {:<8} | {}   all {all:?}", pilot_name(skill), cells.join("| "));
        rows.push(all);
    }
    rows
}

/// What anybody should be able to do with these hands: the newest pilot wins some and loses some, and an old hand wins more than
/// the newest.
fn sensible(rows: &[[usize; 4]; 3], hand: Hand) {
    let [first, regular, expert] = rows;
    assert!(first[0] > 0 && first[1] > 0, "{hand}: the newest wins some and loses some: {first:?}");
    assert!(expert[0] > first[0], "{hand}: an old hand wins more than the newest: {expert:?} against {first:?}");
    let _ = regular;
}

#[test]
fn scripted_pilots_on_a_remote() {
    let rows = table(Hand::Remote);
    sensible(&rows.try_into().unwrap(), Hand::Remote);
}

#[test]
fn scripted_pilots_on_a_pad() {
    let rows = table(Hand::Pad);
    sensible(&rows.try_into().unwrap(), Hand::Pad);
}

#[test]
fn scripted_pilots_on_keys() {
    let rows = table(Hand::Keys);
    sensible(&rows.try_into().unwrap(), Hand::Keys);
}

/// In the open air on a remote and keys the engine is at full power, with the burner, by itself; the gun fires without
/// touching the speed; slowing puts out the brake; letting go returns to full power.
/// On a pad the F-22 keeps power on the triggers (RT more into afterburner, LT less and then the speed brake) and fires with RB.
#[test]
fn the_engine_is_at_full_power_by_itself_in_the_open_air() {
    for hand in [Hand::Remote, Hand::Keys] {
        let mut f = straight("easy");
        // Let the remote or keyboard take hold and spool the afterburner up by itself.
        f.fly(hand, 4.5, 0.0, 0.0, false);
        assert!(f.jet().throttle > 1.9 && f.jet().burner > 0.9, "{hand}: {} of the lever, burner {}", f.jet().throttle, f.jet().burner);
        let left = f.app.frame().player.ammo;
        f.fly(hand, 0.5, 0.0, 0.0, true);
        assert!(f.app.frame().player.ammo < left - 20 && f.jet().throttle > 1.9, "{hand}: {} rounds, {}", left - f.app.frame().player.ammo, f.jet().throttle);
        // The engines run down and the brake comes out, and then it loses speed: it does not matter that it was still gaining
        // for the first second.
        let first = f.slowed(hand, 1.5).last;
        let slowed = f.slowed(hand, 3.0).last;
        assert!(slowed.throttle < 0.1 && slowed.surfaces.brake > 0.5 && slowed.cas < first.cas - 10.0 * KT, "{hand}: {} of the lever, brake {}, {} kt after 1.5 s and {} after 4.5", slowed.throttle, slowed.surfaces.brake, first.cas / KT, slowed.cas / KT);
        f.fly(hand, 1.0, 0.0, 0.0, false);
        assert!(f.jet().surfaces.brake < 0.1 && f.jet().throttle > 1.9, "{hand}: let go, and everything is on again: {}", f.jet().throttle);
    }
    // On a pad the F-22 has power on RT/LT (with the lever staying where it is put) and the gun on RB.
    let mut f = straight("easy");
    let pad = |rt: f32, lt: f32, rb: bool| DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [lt, rt], buttons: if rb { button::RB } else { 0 }, ..Default::default() };
    (0..10).for_each(|_| f.step_input(pad(0.0, 0.0, false)));
    assert_eq!(f.app.speed_word(), "", "pad uses the power bar, not the auto-full-power banner");
    // Squeeze RT to military power (1.0), release and squeeze again into afterburner (2.0).
    (0..180).for_each(|_| f.step_input(pad(1.0, 0.0, false)));
    assert!((f.jet().throttle - 1.0).abs() < 0.05, "first RT push reaches military power: {}", f.jet().throttle);
    f.step_input(pad(0.0, 0.0, false));
    (0..180).for_each(|_| f.step_input(pad(1.0, 0.0, false)));
    assert!(f.jet().throttle > 1.9 && f.jet().burner > 0.5, "second RT push lights afterburner: throttle {} burner {}", f.jet().throttle, f.jet().burner);
    // Let go: afterburner stays where it was put.
    (0..30).for_each(|_| f.step_input(pad(0.0, 0.0, false)));
    assert!(f.jet().throttle > 1.9, "lever stays where it was put: {}", f.jet().throttle);
    // RB fires the gun without touching throttle.
    let before = f.app.frame().player.ammo;
    (0..30).for_each(|_| f.step_input(pad(0.0, 0.0, true)));
    assert!(f.app.frame().player.ammo < before - 20 && f.jet().throttle > 1.9, "RB fired {} rounds", before - f.app.frame().player.ammo);
    // Hold LT all the way back: power drops to idle and then the speed brake comes out.
    (0..240).for_each(|_| f.step_input(pad(0.0, 1.0, false)));
    assert!(f.jet().throttle < 0.05 && f.jet().surfaces.brake > 0.5, "LT reduces power and extends brake: throttle {} brake {}", f.jet().throttle, f.jet().surfaces.brake);

    // On a remote the screen says so by the number for the speed, where it said what the middle did to it.
    let mut f = straight("easy");
    f.settle(1.0);
    f.fly(Hand::Remote, 0.1, 0.0, 0.0, false);
    assert_eq!(f.app.speed_word(), "FULL POWER, BY ITSELF");
    f.slowed(Hand::Remote, 0.5);
    assert_eq!(f.app.speed_word(), "SLOWING, BRAKE AND ALL");
}

/// What a full pull held too long does: the body is the jet's own limit as much as its wing is. Upside down over the flats, with
/// everything on, a full pull keeps 9 G all the way down: the sight closes in from the edges, and then for a quarter of a minute
/// there is nobody there. The stick does nothing and the gun stops with him, trigger or no trigger. On the remote every press of
/// the near side is the whole of a pull.
#[test]
fn a_full_pull_held_too_long_puts_the_pilot_out_and_the_gun_with_him() {
    for hand in HANDS {
        let at = high(&alaska());
        let mut f = in_the_open("easy", V3 { y: at.y + 3_000.0, ..at }, 60.0, 540.0);
        // Bring the engine to full afterburner first: automatic on remote/keys, via RT on a pad.
        if hand == Hand::Pad {
            let pad = |rt: f32| DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, rt], ..Default::default() };
            (0..150).for_each(|_| f.step_input(pad(1.0)));
            f.step_input(pad(0.0));
            (0..180).for_each(|_| f.step_input(pad(1.0)));
        } else {
            f.fly(hand, 2.5, 0.0, 0.0, false);
        }
        f.banked(hand, deg(180.0), 0.0);
        let began = f.time;
        let (mut warned, mut out, mut still, mut back) = (false, None, true, None);
        while f.time - began < 50.0 && f.jet().alive && back.is_none() {
            f.fly(hand, 1.0 / 60.0, 0.0, 1.0, true);
            warned |= f.app.dogfight().hint_word() == "GREYING OUT";
            let gone = f.app.frame().pilot.awake == 0.0;
            if gone && out.is_none() {
                out = Some((f.time - began, f.app.frame().player.ammo));
            }
            if let Some((at_out, rounds)) = out {
                // For two seconds after he went, with the trigger still held in his hand.
                still &= f.time - began > at_out + 2.0 || f.app.frame().player.ammo == rounds;
            }
            if let Some((at, ..)) = out
                && !gone
                && f.jet().g > 5.0
            {
                back = Some(f.time - began - at);
            }
        }
        println!(" {hand}: out after {:.1} s; himself again after {back:.1?} s; warned {warned}", out.map_or(f64::NAN, |o| o.0));
        let out = out.expect("a full pull held for long puts him out");
        // The edges go first, and there is time to let go; then nobody is there for a quarter of a minute, and the trigger in
        // his hand does nothing.
        assert!(out.0 > 4.0 && out.0 < 13.0, "{hand}: out after {:.1} s", out.0);
        assert!(warned && still, "{hand}: warned {warned}, and the gun kept still while he was out: {still}");
        let back = back.unwrap_or(f64::NAN);
        // Then he is himself again, slow for a while, and pulls.
        assert!((14.0..17.0).contains(&back) && f.jet().alive, "{hand}: he was out for {back:.1} s, alive {}", f.jet().alive);
    }
}

/// He can leave. Hands off, the other one falls behind, and past six kilometres for ten seconds the fight is over quietly: no
/// page, no wall, no countdown, a word on the radio, and the same flight going on. Turn back towards him and he comes.
#[test]
fn flying_away_ends_the_fight_quietly_and_he_comes_back_when_he_is_turned_to() {
    let mut f = straight("easy");
    f.app.fight_at(0);
    let began = f.time;
    let (mut left_at, mut word) = (None, None);
    while f.time - began < 90.0 && left_at.is_none() {
        // Hands off: on and on the way he was going.
        f.fly(Hand::Pad, 0.5, 0.0, 0.0, false);
        if f.app.dogfight().phase == Phase::Left {
            (left_at, word) = (Some(f.time - began), f.app.last_word());
        }
    }
    let left_at = left_at.expect("he gets away");
    println!(" left after {left_at:.1} s; the word was {word:?}");
    // Nothing ended but the fight: the same flight, the same jet where it was going, the same gun, and he is still about.
    let (me, him) = (f.jet(), f.app.dogfight().other().expect("he is still about").jet().pos);
    assert!(f.app.page() == guns_app::Page::Flying && f.app.run().is_none() && f.app.frame().player.ammo == 480, "the same flight, with the gun still in it");
    assert!((him - me.pos).length() > 4_000.0 && me.alive, "{} m apart", (him - me.pos).length());
    assert_eq!(word.map(|w| (w.who, w.text)), Some(("TURNER", "Knock it off.")));
    // For as long as he likes, nothing happens.
    f.fly(Hand::Pad, 10.0, 0.0, 0.0, false);
    assert!(f.app.page() == guns_app::Page::Flying && f.app.dogfight().phase == Phase::Left && f.jet().alive);
    // Turn back towards him: he takes it up again.
    let mut pilot = scripted::Player::new(Device::Pad, scripted::Skill::Regular);
    let turned = f.time;
    while f.time - turned < 60.0 && f.app.dogfight().phase == Phase::Left {
        let input = pilot.input(&f.app, 1.0 / 60.0);
        f.step_input(input);
    }
    println!(" back on after {:.1} s, {:.0} m apart", f.time - turned, (f.app.dogfight().other().unwrap().jet().pos - f.jet().pos).length());
    assert_eq!(f.app.dogfight().phase, Phase::Fight, "he comes back");
}

/// While there is a fight the pause menu has KNOCK IT OFF: the fight is over, and he carries on in the same jet from the same
/// place at the same speed, with nothing loaded again. Without a fight there is no such line.
#[test]
fn knock_it_off_from_the_menu_and_the_run_can_be_begun_again() {
    for hand in HANDS {
        let mut f = straight("easy");
        // With no fight on there is no line for it.
        f.app.pause();
        // The fight can be knocked off from settings, in the part for it: only while there is a fight.
        assert!(!f.app.menu_kept().iter().any(|n| n == "knockitoff"), "{hand:?}");
        f.app.resume();
        f.app.fight_at(0);
        let mut pilot = scripted::Player::new(match hand { Hand::Remote => Device::Remote, Hand::Pad => Device::Pad, Hand::Keys => Device::Keyboard }, scripted::Skill::Regular);
        while f.time < 1_003.5 {
            let input = pilot.input(&f.app, 1.0 / 60.0);
            f.step_input(input);
        }
        f.app.pause();
        assert!(f.app.menu_kept().iter().any(|n| n == "knockitoff"), "{hand:?}: {:?}", f.app.menu_kept());
        let (was, him, rounds) = (f.jet(), f.app.dogfight().other().unwrap().jet().pos, f.app.frame().player.ammo);
        f.app.knock_it_off();
        let now = f.jet();
        assert!(f.app.page() == guns_app::Page::Flying && f.app.dogfight().phase == Phase::Left, "{hand:?}");
        // The same place, the same speed: a tick or two on, hands off.
        assert!((now.pos - was.pos).length() < 60.0 * DT * 2.0 && (now.vel - was.vel).length() < 1.0, "{hand:?}: moved {} m", (now.pos - was.pos).length());
        assert_eq!((f.app.frame().player.ammo, f.app.dogfight().other().unwrap().jet().pos), (rounds, him));
    }
}

/// What the other one does with somebody who does nothing about him: straight on, and round and round at an easy pull. He
/// fires at whoever goes round and round, and most of them are brought down within a minute and a half.
#[test]
fn whoever_does_nothing_about_him_is_shot() {
    let (mut fired, mut down) = (0, 0);
    for (name, roll, pull) in [("straight on", 0.0_f32, 0.0_f32), ("round and round", 0.62, 0.35)] {
        for rung in RUNGS {
            let mut row = String::new();
            for seed in 0..4 {
                let mut f = in_the_open("easy", high(&alaska()), seed as f64 * 90.0, 370.0);
                f.app.fight_seeded(rung, seed);
                let from = f.time;
                let mut shots = 0;
                while f.time - from < 90.0 && matches!(f.app.dogfight().phase, Phase::Merge | Phase::Fight) {
                    // Over to begin with, and then the pull alone.
                    let first = f.time - from < 0.5;
                    f.step_input(DeviceInput { device: Device::Pad as u32, left: [if first { roll } else { 0.0 }, -pull], ..Default::default() });
                    shots = f.app.dogfight().other().map_or(shots, |o| 480 - o.gun.left);
                }
                if pull > 0.0 {
                    if f.app.dogfight().phase == Phase::Lost {
                        // A collision or a ground impact is not a successful shot.
                        assert_eq!(f.app.dogfight().end, Some(guns_app::dogfight::fight::End::Shot), "rung {rung}, seed {seed}");
                    }
                    (fired, down) = (fired + usize::from(shots > 0), down + usize::from(f.app.dogfight().phase == Phase::Lost));
                }
                row += &format!(" {:?} {:.0} s, {shots} fired, {:.0}% hurt |", f.app.dogfight().phase, f.time - from, 100.0 * f.app.dogfight().beatings().0);
            }
            println!("{name:<16} rung {rung}:{row}");
        }
    }
    let all = RUNGS.len() * 4;
    assert!(fired == all && down > all / 2, "of {all} who went round and round he fired at {fired} and brought down {down}");
}
/// A fight second by second against whoever goes round and round, to be read: RUNG=0 for the first on the ladder.
#[test]
#[ignore = "a survey, to be read"]
fn trace_him() {
    let mut f = in_the_open("easy", high(&alaska()), 0.0, 370.0);
    f.app.fight_seeded(std::env::var("RUNG").ok().and_then(|r| r.parse().ok()).unwrap_or(0), 0);
    let from = f.time;
    let mut n = 0;
    while f.time - from < 90.0 && matches!(f.app.dogfight().phase, Phase::Merge | Phase::Fight) {
        let first = f.time - from < 0.5;
        f.step_input(DeviceInput { device: Device::Pad as u32, left: [if first { 0.62 } else { 0.0 }, -0.35], ..Default::default() });
        n += 1;
        if n % 90 == 0 {
            let me = f.jet();
            let o = f.app.dogfight().other().unwrap();
            let h = o.jet();
            let to = me.pos - h.pos;
            println!("{:5.1} far {:5.0} his nose off {:4.0} mine off {:4.0} | me {:3.0} kt {:3.1} g bank {:4.0} alt {:5.0} | him {:3.0} kt {:3.1} g alt {:5.0} blind {:.1}", f.time - from, to.length(), to_deg(h.att.forward().angle_to(to)), to_deg(me.att.forward().angle_to(-to)), me.cas / KT, me.g, to_deg(bank(&me)), me.pos.y, h.cas() / KT, h.g, h.pos.y, o.blind);
        }
    }
}

#[test]
fn first_break_needs_no_override() {
    for (device, roll, back) in [
        (Device::Keyboard, 0.0, 0.0),
        (Device::Pad, 0.0, -1.0),
        (Device::Touch, 0.0, -1.0),
        (Device::Remote, 0.0, -1.0),
        (Device::Pad, 0.707, -0.707),
        (Device::Touch, 0.707, -0.707),
    ] {
        let mut game = app("easy");
        game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
        let mut loads = Vec::new();
        for i in 0..=270 {
            let held = (30..210).contains(&i);
            game.advance(1000.0 + i as f64 / 60.0, &DeviceInput {
                device: device as u32,
                keys: if held && device == Device::Keyboard { key::DOWN } else { 0 },
                left: if held { [roll, back] } else { [0.0; 2] },
                ..Default::default()
            });
            let j = &game.frame().player;
            if [29, 60, 90, 209, 270].contains(&i) {
                println!("{device:?} roll {roll} frame {i}: {:.0} kt, {:.2} G, power {:.2}", j.cas / KT, j.g, j.power);
                loads.push(j.g);
            }
            assert!(j.g <= f22::G_LIMIT + 0.25, "{device:?} {i} {}", j.g);
        }
        assert!(loads[1] > 5.0 && loads[2] > 8.0, "{device:?} {loads:?}");
        assert!(loads[3] > 5.0 && loads[4] < 2.0, "{device:?} {loads:?}");
    }
}

/// A press can fall entirely between two flight steps. It belongs to the next step alone,
/// even if that picture catches up several steps at once.
#[test]
fn short_trigger_taps_survive_a_picture_with_no_step() {
    for (setup, device, tap) in [
        ("stick", Device::Keyboard, DeviceInput { keys_pressed: key::SPACE, ..Default::default() }),
        ("stick\nhands left", Device::Keyboard, DeviceInput { keys_pressed: key::SHIFT, ..Default::default() }),
        ("stick", Device::Pad, DeviceInput { pressed: button::RB, ..Default::default() }),
        ("stick", Device::Remote, DeviceInput { pressed: button::CLICK, ..Default::default() }),
        ("stick", Device::Touch, DeviceInput { triggers: [0.0, 1.0], ..Default::default() }),
    ] {
        let mut game = app(setup);
        game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
        let rest = DeviceInput { device: device as u32, ..Default::default() };
        for i in 0..=30 { game.advance(1000.0 + f64::from(i) / 60.0, &rest); }
        let before = game.frame().player.ammo;
        let sounds = |game: &App| game.heard().counts[guns_app::guns_audio::Cue::Shot as usize];
        let heard = sounds(&game);
        assert!(!game.dogfight().show_ammo());
        let tap = DeviceInput { device: device as u32, ..tap };
        game.advance(1000.5 + DT * 0.5, &tap);
        assert_eq!(game.frame().player.ammo, before);
        game.advance(1000.5 + DT * 4.0, &rest);
        assert_eq!(game.frame().player.ammo, before - 1, "{setup} {device:?}");
        assert_eq!(sounds(&game), heard + 1.0);
        assert!(!game.frame().player.firing && game.dogfight().show_ammo());
        for i in 1..=66 {
            game.advance(1000.5 + DT * 4.0 + f64::from(i) / 60.0, &rest);
            if i == 54 { assert!(game.dogfight().show_ammo()); }
        }
        assert!(!game.dogfight().show_ammo());
        assert_eq!(game.frame().player.ammo, before - 1);
        assert_eq!(sounds(&game), heard + 1.0);
    }
}

/// Release just after the last tick. Seeing a held button between
/// steps must not queue another shot at the end of a burst.
#[test]
fn short_trigger_samples_keep_a_held_burst_at_its_normal_rate() {
    for hz in [30, 60, 120, 240] {
        let mut game = app("stick");
        game.fight_at(0);
        let rest = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
        for i in 0..=30 { game.advance(1000.0 + f64::from(i) / 60.0, &rest); }
        let before = game.frame().player.ammo;
        let sounds = |game: &App| game.heard().counts[guns_app::guns_audio::Cue::Shot as usize];
        let heard = sounds(&game);
        for i in 1..=hz/10 {
            let press = if i == 1 { key::SPACE } else { 0 };
            game.advance(1000.5 + f64::from(i)/f64::from(hz),
                &DeviceInput { keys: key::SPACE, keys_pressed: press, ..rest });
        }
        assert_eq!(game.frame().player.ammo, before - 10, "{hz} Hz");
        assert_eq!(sounds(&game), heard + 2.0, "{hz} Hz burst");
        game.advance(1000.6 + DT * 0.5, &DeviceInput { keys: key::SPACE, ..rest });
        game.advance(1000.6 + DT * 4.0, &rest);
        assert_eq!(game.frame().player.ammo, before - 10, "{hz} Hz after release");
        game.advance(1000.6 + DT * 8.0, &DeviceInput { keys_pressed: key::SPACE, ..rest });
        assert_eq!(game.frame().player.ammo, before - 11, "{hz} Hz press and release in one frame");
        assert_eq!(sounds(&game), heard + 3.0);
    }
}

#[test]
fn short_trigger_taps_do_not_follow_a_pause_or_change_of_hands() {
    for pause in [true, false] {
        let mut game = app("stick");
        game.fight_at(0);
        let mut rest = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
        for i in 0..=30 { game.advance(1000.0 + f64::from(i) / 60.0, &rest); }
        let before = game.frame().player.ammo;
        game.advance(1000.5 + DT * 0.5, &DeviceInput { keys: key::SPACE, ..rest });
        if pause {
            game.pause();
            game.resume();
        } else {
            rest.device = Device::Pad as u32;
        }
        game.advance(1000.5 + DT * 4.0, &rest);
        assert_eq!(game.page(), guns_app::Page::Flying);
        assert_eq!(game.frame().player.ammo, before);
    }
}

#[test]
fn first_break_touch_gun_lock_and_lever_are_independent() {
    for mode in ["easy", "stick"] {
        let mut game = app(mode);
        game.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [59.0, 0.0, 59.0, 21.0] }));
        game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
        let step = |game: &mut App, i: u32, triggers| {
            game.advance(1000.0 + f64::from(i) / 60.0, &DeviceInput {
                device: Device::Touch as u32, triggers, ..Default::default()
            });
        };
        for i in 0..30 { step(&mut game, i, [0.0, 0.0]); }
        assert_eq!(game.buttons(), guns_app::Buttons::Fight);
        let rounds = game.frame().player.ammo;
        for i in 30..54 { step(&mut game, i, [0.0, 1.0]); }
        assert!(game.frame().player.ammo < rounds - 10);
        assert!((game.frame().player.throttle - 1.0).abs() < 0.01);
        for i in 54..66 { step(&mut game, i, [1.0, 0.0]); }
        assert!(game.padlocked());
        let remaining = game.frame().player.ammo;
        game.slide(Some(1.0));
        for i in 66..86 { step(&mut game, i, [0.0, 0.0]); }
        game.slide(None);
        assert_eq!(game.frame().player.ammo, remaining);
        assert!(game.frame().player.throttle > 1.95);
        step(&mut game, 86, [1.0, 0.0]);
        assert!(!game.padlocked());
    }
}

/// A short correction, a sustained bank and a reversal under load through
/// the same keyboard path as the fight. Times below are seconds, angles degrees.
#[test]
fn keyboard_roll_in_a_break() {
    for hz in [30, 60, 120] {
        for tap in [true, false] {
            let mut game = app("stick");
            game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
            let mut reversed = None;
            let mut peak = 0.0_f64;
            let mut start = 0.0;
            let mut previous = 0;
            for i in 0..=2*hz {
                let t = f64::from(i) / f64::from(hz);
                let keys = if tap {
                    if (0.5..0.6).contains(&t) { key::RIGHT } else { 0 }
                } else if t < 0.5 { 0 } else if t < 1.2 { key::RIGHT | key::DOWN } else { key::LEFT | key::DOWN };
                game.advance(1000.0 + t, &DeviceInput { device: Device::Keyboard as u32, keys, keys_pressed: keys & !previous, ..Default::default() });
                previous = keys;
                let j = &game.frame().player;
                let rate = to_deg(j.rates.x);
                if t < 0.5 { start = to_deg(bank(j)); }
                if t < 1.2 { peak = peak.max(rate); }
                if !tap && t >= 1.2 && rate < 0.0 { reversed.get_or_insert(t-1.2); }
            }
            let j = &game.frame().player;
            let moved = to_deg(bank(j)) - start;
            if tap {
                assert!((1.1..1.4).contains(&moved), "{hz} Hz tap moved {moved} degrees");
                assert!(to_deg(j.rates.x).abs() < 0.1);
            } else {
                // The F-16 commands 160 degrees per second. The keys
                // must reach the same authority as a fully held stick.
                let mut reference = app("stick");
                reference.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
                let mut pad_peak = 0.0_f64;
                let mut pad_reversal = None;
                for i in 0..=2*hz {
                    let time = f64::from(i)/f64::from(hz);
                    let left = if time < 0.5 { [0.0;2] } else if time < 1.2 { [0.707,0.707] } else { [-0.707,0.707] };
                    reference.advance(1000.0+time, &DeviceInput { device:Device::Pad as u32, left, ..Default::default() });
                    let rate = to_deg(reference.frame().player.rates.x);
                    if time < 1.2 { pad_peak = pad_peak.max(rate); }
                    if time >= 1.2 && rate < 0.0 { pad_reversal.get_or_insert(time-1.2); }
                }
                assert!(peak >= pad_peak && peak > 140.0, "{hz} Hz peak roll {peak}, pad {pad_peak}");
                let limit = pad_reversal.expect("the pad stick reverses") + 1.0/f64::from(hz);
                assert!(reversed.is_some_and(|dt| dt <= limit), "{hz} Hz reversal {reversed:?}, pad {pad_reversal:?}");
                assert!(to_deg(j.rates.x) < -140.0 && j.g > 4.0, "{hz} Hz: {} G", j.g);
            }
            println!("{hz} Hz tap={tap}: bank {moved:.2}, peak {peak:.1}, reversal {reversed:?}, end {:.1} deg/s, {:.2} G", to_deg(j.rates.x), j.g);
        }
    }
}

/// Replay the same opening twice. The warning has to allow time for a
/// person to act on it, with full pull still available if they ignore it.
#[test]
fn a_brief_release_on_the_warning_keeps_the_pilot_in_control() {
    for (hand, seed) in [(Hand::Pad, 1), (Hand::Keys, 0), (Hand::Remote, 1)] {
        // Against an ace, whom nobody gets behind without a long pull.
        let flight = |respond| with_response(hand, scripted::Skill::Regular, 10, 45.0, seed, respond);
        let (held, eased) = (flight(false), flight(true));
        // On a remote he brings even that one down before he tires. What a long pull does to him on it is in
        // `a_full_pull_held_too_long_puts_the_pilot_out_and_the_gun_with_him`.
        assert!(held.seconds_out >= 14.9 || hand == Hand::Remote && held.won, "{hand} {held:?}");
        assert_eq!(eased.seconds_out, 0.0, "{hand} {eased:?}");
        assert!(eased.nearest > 30.0 && !eased.lost, "{hand} {eased:?}");
    }
}

#[test]
#[ignore = "compare the same fights with and without reacting to the warning"]
fn responding_to_the_load_warning() {
    use guns_app::dogfight::fight::End;
    for skill in PILOTS {
        for respond in [false, true] {
            let mut tally = [0u32; 6];
            for hand in HANDS {
                for seed in 0..FIGHTS {
                    let o = with_response(hand, skill, 8, 90.0, seed, respond);
                    assert!(!matches!(o.end, Some(End::Collided | End::Ground)), "{skill:?} {hand} {seed} {o:?}");
                    for (n, yes) in tally.iter_mut().zip([o.won, o.lost, o.left, o.undecided, o.seconds_out > 0.0, o.shots > 0]) {
                        *n += u32::from(yes);
                    }
                }
            }
            println!("{skill:?} respond {respond} win loss left timeout blackout fired {tally:?}");
        }
    }
}

/// Cover the runner skipped in the short survey. The blind interval and
/// closest sight error distinguish losing contact from losing the shot.
#[test]
#[ignore = "survey the last three opponents before the aces"]
fn last_three_before_the_aces() {
    use guns_app::dogfight::fight::{End, LADDER};
    for skill in PILOTS {
        for hand in HANDS {
            for rung in LADDER.len() - 3..LADDER.len() {
                let flights: Vec<_> = (0..FIGHTS).map(|seed| fly_a_fight(hand, skill, rung, 90.0, seed)).collect();
                let count = |of: fn(&Outcome) -> bool| flights.iter().filter(|o| of(o)).count();
                let mean = |of: fn(&Outcome) -> f64| flights.iter().map(of).sum::<f64>() / flights.len() as f64;
                println!(concat!("DUEL {:?} {} {} win {} lose {} timeout {} fired {} hurt {} near {} ",
                    "blind {:.1} time {:.1} gap {:.1} ground {} collided {}"),
                    skill, hand, rung, count(|o| o.won), count(|o| o.lost), count(|o| o.undecided),
                    count(|o| o.his > 0), count(|o| o.taken > 0.0), count(|o| o.best < deg(5.0)),
                    mean(|o| o.longest_blind), mean(|o| o.seconds),
                    flights.iter().map(|o| o.nearest).fold(f64::INFINITY, f64::min),
                    count(|o| o.end == Some(End::Ground)), count(|o| o.end == Some(End::Collided)));
                assert!(flights.iter().all(|o| o.end != Some(End::Collided)), "{skill:?} {hand} rung {rung}");
            }
        }
    }
}

#[test]
#[ignore = "survey the repeating top of the ladder"]
fn expert_against_aces() {
    use guns_app::dogfight::fight::End;
    let first = guns_app::dogfight::fight::LADDER.len();
    for rung in first..first + 3 {
        for hand in HANDS {
            let flights: Vec<_> = (0..FIGHTS).map(|seed| fly_a_fight(hand, scripted::Skill::Expert, rung, 90.0, seed)).collect();
            assert!(flights.iter().all(|f| f.end != Some(End::Collided)), "{hand} rung {rung}");
            println!("ACE {rung} {hand} won {} lost {} fired {} hurt {} mean {:.1} nearest {:.1} shot {} ground {} collision {}",
                flights.iter().filter(|f| f.won).count(), flights.iter().filter(|f| f.lost).count(),
                flights.iter().filter(|f| f.his > 0).count(), flights.iter().filter(|f| f.taken > 0.0).count(),
                flights.iter().map(|f| f.seconds).sum::<f64>() / flights.len() as f64,
                flights.iter().map(|f| f.nearest).fold(f64::INFINITY, f64::min),
                flights.iter().filter(|f| f.end == Some(End::Shot)).count(),
                flights.iter().filter(|f| f.end == Some(End::Ground)).count(),
                flights.iter().filter(|f| f.end == Some(End::Collided)).count());
        }
    }
}

/// A shot down counts here only if the opponent actually hit the pilot.
/// Ground impacts and timeouts cannot hide a passive opponent.
#[test]
fn the_top_turner_can_hit_an_expert_after_the_pass() {
    use guns_app::dogfight::fight::{End, LADDER};
    let mut hit = false;
    for seed in 0..4 {
        let fight = fly_a_fight(Hand::Pad, scripted::Skill::Expert, LADDER.len(), 60.0, seed);
        assert_ne!(fight.end, Some(End::Collided));
        hit |= fight.his > 0 && fight.taken > 0.0 && fight.end == Some(End::Shot);
    }
    assert!(hit, "the top turner never got a decisive shot");
}

/// Let go for one thirtieth of a second between pulls. Full stick and
/// a held key should recover to nearly the same load after a short lift.
#[test]
fn a_brief_lift_between_pulls_keeps_the_keyboard_in_the_turn() {
    for hz in [30, 60, 120] {
        let fly = |device: Device| {
            let mut game = app("stick");
            game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
            let mut last = 0;
            let mut loads = Vec::new();
            for i in 0..=2*hz {
                let elapsed = i-hz/2;
                let pull = elapsed > 0 && (elapsed-1) % (7*hz/30) < hz/5;
                let keys = if device == Device::Keyboard && pull { key::DOWN } else { 0 };
                let left = if device == Device::Pad && pull { [0.0, -1.0] } else { [0.0, 0.0] };
                game.advance(1000.0 + f64::from(i)/f64::from(hz), &DeviceInput {
                    device: device as u32, left, keys, keys_pressed: keys & !last, ..Default::default()
                });
                last = keys;
                if elapsed > 0 && elapsed % (7*hz/30) == 0 { loads.push(game.frame().player.g); }
            }
            loads
        };
        let (keys, pad) = (fly(Device::Keyboard), fly(Device::Pad));
        println!("{hz} Hz repeated pull, keys {keys:.2?}, pad {pad:.2?}");
        assert!((keys[3]-pad[3]).abs() < 0.75 && keys[3] > 7.0);
    }
}

/// Measure a sight correction against the same uncommanded flight.
#[test]
fn a_complete_arrow_tap_between_frames_moves_the_aircraft_once() {
    for key in [key::DOWN, key::UP, key::LEFT, key::RIGHT, key::DOWN | key::LEFT] {
        let mut flights = [();3].map(|_| {
            let mut a = app("stick");
            a.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
            a
        });
        for i in 0..=60 {
            for (j, game) in flights.iter_mut().enumerate() {
                let tap = if i == 20 && j != 2 { key } else { 0 };
                let input = DeviceInput { device: Device::Keyboard as u32,
                    keys: if j == 0 { tap } else { 0 }, keys_pressed: tap, ..Default::default() };
                game.advance(1000.0 + f64::from(i)/30.0, &input);
            }
            assert_eq!(flights[0].frame().player, flights[1].frame().player, "key {key} picture {i}");
        }
        assert_ne!(flights[0].frame().player.att, flights[2].frame().player.att);
    }
}

#[test]
fn keyboard_pitch_corrections() {
    for hz in [30, 60, 120] {
        for key in [key::DOWN, key::UP] {
            let mut game = app("stick");
            game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
            let mut level = app("stick");
            level.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
            let (mut peak, mut last, mut previous) = (0.0_f64, 0.0, 0);
            for i in 0..=2*hz {
                let time = 1000.0 + f64::from(i) / f64::from(hz);
                let keys = if (hz/2..3*hz/5).contains(&i) { key } else { 0 };
                let neutral = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
                game.advance(time, &DeviceInput { keys, keys_pressed: keys & !previous, ..neutral });
                level.advance(time, &neutral);
                previous = keys;
                let nose = |g: &App| to_deg(g.frame().player.att.forward().elevation());
                last = (nose(&game) - nose(&level)) * if key == key::DOWN { 1.0 } else { -1.0 };
                peak = peak.max(last);
            }
            println!("{hz} Hz key {key} peak {peak:.3} settled {last:.3}");
            assert!((0.80..1.0).contains(&peak), "{hz} Hz key {key} peak {peak}");
            assert!((0.40..0.49).contains(&last), "{hz} Hz key {key} settled {last}");
        }
    }
}

/// Two closing passes from below with blackout off. The jets were still
/// converging when the runner rolled back towards the low aircraft.
#[test]
fn the_runner_climbs_clear_of_a_slow_crossing_near_the_floor() {
    use guns_app::dogfight::fight::{End, LADDER};
    for seed in [3, 7] {
        let fight = fly_a_fight(Hand::Keys, scripted::Skill::Expert, LADDER.len() + 1, 90.0, seed);
        println!("crossing {seed}: nearest {:.1} m", fight.nearest);
        assert!(fight.nearest > 50.0 && fight.nearest.is_finite(), "seed {seed}: {fight:?}");
        assert!(!matches!(fight.end, Some(End::Collided | End::Ground)));
    }
}

fn keyboard() -> impl FnMut(&mut Flying, u32, usize) -> guns_core::JetFrame {
    let mut previous = 0;
    move |f, keys, frames| {
        for _ in 0..frames {
            f.step_input(DeviceInput {
                device: Device::Keyboard as u32, keys, keys_pressed: keys & !previous, ..Default::default()
            });
            previous = keys;
        }
        f.jet()
    }
}

#[test]
fn keyboard_power_stays_set_through_gun_brake_and_separation() {
    let mut f = in_the_open("stick", high(&alaska()), 0.0, 420.0);
    f.app.fight_seeded(0, 0);
    let mut hold = keyboard();
    assert_eq!(hold(&mut f, 0, 8).throttle, 1.0);
    assert_eq!(f.app.speed_word(), "");
    hold(&mut f, key::S, 24);
    let set = hold(&mut f, 0, 5);
    assert!((0.65..0.8).contains(&set.throttle), "partial power {}", set.throttle);
    let firing = hold(&mut f, key::SPACE, 18);
    assert!(firing.ammo < set.ammo - 10);
    assert_eq!(firing.throttle, set.throttle);
    hold(&mut f, key::S, 120);
    let slowed = hold(&mut f, 0, 50);
    assert!(slowed.throttle == 0.0 && slowed.surfaces.brake > 0.5);
    hold(&mut f, key::W, 120);
    let dry = hold(&mut f, 0, 5);
    assert!(dry.throttle == 1.0 && dry.surfaces.brake < 0.1);
    hold(&mut f, key::W, 42);
    assert_eq!(hold(&mut f, 0, 5).throttle, 2.0);
    hold(&mut f, key::S, 20);
    let set = hold(&mut f, 0, 5);
    assert!(set.throttle < 1.9);
    f.app.knock_it_off();
    assert_eq!(hold(&mut f, 0, 10).throttle, set.throttle);
}

#[test]
fn one_hand_can_look_change_power_and_track_without_firing() {
    for (layout, power, look, lock, gun) in [
        ("left", key::T, key::SPACE, key::X, key::SHIFT),
        ("right", key::P, key::ENTER, key::J, key::SPACE),
    ] {
        let mut f = in_the_open(&format!("stick\nhands {layout}"), high(&alaska()), 0.0, 420.0);
        f.app.fight_seeded(0, 0);
        let mut hold = keyboard();
        let first = hold(&mut f, 0, 5);
        assert!(hold(&mut f, power, 12).throttle > 1.1, "{layout} power");
        assert!(!f.app.padlocked());
        hold(&mut f, look, 8);
        hold(&mut f, lock, 2);
        assert!(f.app.padlocked(), "{layout} lock");
        assert_eq!(hold(&mut f, 0, 3).ammo, first.ammo);
        assert!(hold(&mut f, gun, 15).ammo < first.ammo - 10);
    }
}

/// Sample the player's actual firing windows separately from the other
/// pilot's shots. A brief flash of the sight can be too short to act on.
#[test]
#[ignore = "measure the opening fight and sight dwell by device"]
fn opening_windows() {
    for hand in [Hand::Keys, Hand::Pad, Hand::Remote] {
        for seed in 0..8 {
            let blackout = if seed % 4 == 3 { "off" } else { "on" };
            let mut f = in_the_open(&format!("easy\nblackout {blackout}"), high(&alaska()), 0.0, 370.0);
            f.app.fight_seeded(0, seed);
            let device = match hand { Hand::Remote => Device::Remote, Hand::Pad => Device::Pad, Hand::Keys => Device::Keyboard };
            let mut pilot = scripted::Player::new(device, scripted::Skill::First).another(seed);
            let (mut near, mut tracking, mut ready, mut longest, mut dwell) = (0, 0, 0, 0, 0);
            let mut closest = 180.0_f64;
            for _ in 1..=90*60 {
                let input = pilot.input(&f.app, 1.0/60.0);
                f.step_input(input);
                let fight = f.app.dogfight();
                if !fight.phase.is_on() { break; }
                let Some(a) = fight.aim.filter(|_| fight.phase == Phase::Fight) else { dwell = 0; continue };
                if a.in_range() {
                    near += 1;
                    closest = closest.min(to_deg(a.off));
                    if a.seen { tracking += 1; }
                }
                if a.ready() { ready += 1; dwell += 1; } else { dwell = 0; }
                longest = longest.max(dwell);
            }
            let fight = f.app.dogfight();
            println!("window {hand} {seed} near {near} track {tracking} closest {closest:.1} ready {ready} longest {longest} fired {} hits {} {:?}",
                fight.guns.shots, fight.guns.hits, fight.phase);
        }
    }
}

fn menu_pass(mut game: App, device: Device, hz: i32, seed: u64) -> f64 {
    use guns_app::dogfight::fight::End;
    if device == Device::Touch {
        game.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [59.0, 0.0, 59.0, 21.0] }));
    }
    game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
    let mut pilot = scripted::Player::new(device, scripted::Skill::First).another(seed);
    let dt = 1.0 / f64::from(hz);
    let delay = (seed % 4) as f64 * 0.25;
    let (mut nearest, mut when) = (f64::INFINITY, 0.0);
    let mut first_shot = None;
    for frame in 0..90*hz {
        let time = f64::from(frame)*dt;
        let input = if time < delay {
            DeviceInput { device: device as u32, ..Default::default() }
        } else {
            pilot.input(&game, dt)
        };
        game.advance(1_000.0 + time, &input);
        let fight = game.dogfight();
        if fight.guns.shots > 0 { first_shot.get_or_insert(time); }
        if let Some(p) = fight.seen() {
            let range = (p-game.frame().player.pos).length();
            if range < nearest { (nearest, when) = (range, time); }
        }
        if !fight.phase.is_on() { break; }
    }
    let fight = game.dogfight();
    println!("opening {device:?} {hz} {seed} {:.2} {} {} {:.1} {:?} {:?} nearest at {when:.2}",
        first_shot.unwrap_or(-1.0), fight.guns.shots, fight.guns.hits, nearest, fight.phase, fight.end);
    assert_ne!(fight.end, Some(End::Collided), "{device:?} {hz} Hz {seed}");
    nearest
}

/// Start from the menu at full dry power. Vary the first input time and
/// frame rate independently of the pilot's aim. The other pilot is the
/// same one a player meets in an unseeded fight.
#[test]
#[ignore = "compare opening passes at phone and laptop frame rates"]
fn opening_from_the_menu() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch, Device::Remote] {
        for hz in [30, 60, 120] {
            // The first eight were used for comparing manoeuvres. The
            // second eight have different aiming errors and reaction phases.
            for seed in 8..24 {
                menu_pass(app("easy"), device, hz, seed);
            }
        }
    }
}

fn canyon() -> Arc<Ground> {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    }).clone()
}

/// The menu must give the first opponent room to complete the turn on
/// either map, even if the browser still has only the coarse terrain.
#[test]
fn both_jets_start_above_the_training_floor_on_both_maps() {
    use guns_app::{Floor, Land};
    use guns_app::dogfight::fight::FLOOR;
    for ground in [alaska(), canyon()] {
        let map = ground.map();
        let draft = Floor::read(vec![0; Floor::SIDE * Floor::SIDE], map).unwrap();
        let mut heights = Vec::new();
        for land in [Box::new(ground.clone()) as Box<dyn Land>, Box::new(draft)] {
            let mut game = App::new(land, b"begun yes\n", false);
            game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
            assert!(game.bound_for().is_none());
            let player = game.frame().player;
            let other = game.dogfight().other().unwrap().jet();
            for at in [player.pos, other.pos] {
                assert!(at.y - ground.height(at.x, at.z) > FLOOR, "{} at {at:?}", map.name);
            }
            assert_eq!(player.pos.y, other.pos.y);
            assert!((player.cas / KT - 420.0).abs() < 0.1);
            heights.push(player.pos.y);
        }
        assert_eq!(heights[0], heights[1], "entry height depended on loading time");
    }
}

/// Use the same pilot delays and trigger as the low pass. The touch pilot
/// pushes the lever up during the approach, as in the phone journey.
#[test]
fn the_first_canyon_turn_gives_each_control_a_shot() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch, Device::Remote] {
        let mut game = App::new(Box::new(canyon()), b"begun yes\n", false);
        if device == Device::Touch {
            game.set_glass(Some(guns_app::Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
            game.set_shape((852, 393));
        }
        game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
        let mut pilot = scripted::Player::new(device, scripted::Skill::First);
        let mut time = 0.0;
        for frame in 1..=90*60 {
            time += 1.0 / 60.0;
            if device == Device::Touch {
                if frame == 60 { game.slide(Some(1.0)); }
                if frame == 65 { game.slide(None); }
            }
            game.advance(time, &pilot.input(&game, 1.0 / 60.0));
            assert!(!game.frame().gcas.flying, "{device:?} ground recovery after {time:.1} s");
            if !game.dogfight().phase.is_on() { break; }
        }
        let fight = game.dogfight();
        println!("Canyon {device:?} {:?} in {time:.1} s, {} hits", fight.phase, fight.guns.hits);
        assert!(fight.guns.hits > 0, "{device:?} {:?}", fight.phase);
        assert_eq!(fight.phase, Phase::Won, "{device:?}");
    }
}

/// Replay the original low opening as well. The first remote pilot
/// used to meet the other jet head-on again after 55 seconds.
#[test]
fn a_second_pass_in_the_valley_stays_clear() {
    use guns_app::dogfight::fight::End;
    for device in [Device::Remote, Device::Keyboard, Device::Pad, Device::Touch] {
        let mut game = App::new(Box::new(canyon()), b"begun yes\n", false);
        game.fight_low();
        assert!(game.frame().player.agl < guns_app::dogfight::fight::FLOOR);
        let mut pilot = scripted::Player::new(device, scripted::Skill::First);
        let (mut time, mut nearest) = (0.0, f64::INFINITY);
        for _ in 0..120*60 {
            time += 1.0/60.0;
            game.advance(time, &pilot.input(&game, 1.0/60.0));
            let fight = game.dogfight();
            if let Some(p) = fight.seen() {
                nearest = nearest.min((p-game.frame().player.pos).length());
            }
            if !fight.phase.is_on() { break; }
        }
        let fight = game.dogfight();
        println!("valley {device:?} {:?} nearest {nearest:.1} m, {} hits", fight.phase, fight.guns.hits);
        assert!(nearest.is_finite());
        assert_ne!(fight.end, Some(End::Collided), "{device:?} after {time:.1} s");
    }
}

/// At 120 Hz the first turner regained sight of the player just aft
/// of his right wing. Banking back across him led to a collision at 83 s.
#[test]
fn a_slow_crossing_behind_the_wing_stays_clear_at_height() {
    use guns_app::dogfight::fight::End;
    let mut game = App::new(Box::new(canyon()), b"begun yes\n", false);
    game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
    let mut pilot = scripted::Player::new(Device::Keyboard, scripted::Skill::First).another(23);
    let (mut time, mut nearest) = (0.0, f64::INFINITY);
    for _ in 0..120*120 {
        time += DT;
        let input = if time <= 0.75 {
            DeviceInput { device: Device::Keyboard as u32, ..Default::default() }
        } else {
            pilot.input(&game, DT)
        };
        game.advance(time, &input);
        let fight = game.dogfight();
        if let Some(p) = fight.seen() {
            nearest = nearest.min((p-game.frame().player.pos).length());
        }
        if !fight.phase.is_on() { break; }
    }
    println!("Canyon crossing at height: nearest {nearest:.1} m");
    assert!(nearest.is_finite() && nearest > 20.0, "{nearest:.1} m");
    assert_ne!(game.dogfight().end, Some(End::Collided));
}

/// Read a gain, a loss through a hard pull and a gain after releasing
/// the stick. Padlock must not restart the instrument or change power.
#[test]
fn airspeed_trend_follows_the_break_and_resets_on_a_new_flight() {
    for hz in [30,60,120] {
        let mut game = app("stick");
        game.fly_to(guns_app::Go::Dogfight,&DeviceInput::default());
        assert_eq!(game.dogfight().speed_trend(), 0.0);
        let mut sample = 0.0;
        for i in 0..=10*hz {
            // A straight pull leaves the jet climbing even with the stick centred.
            // Wait three seconds after the pull, then lower the nose and tap full burner.
            if i == 6*hz+1 { game.slide(Some(1.0)); }
            if i == 6*hz+2 { game.slide(None); }
            let pitch = match i {
                _ if (hz..3*hz).contains(&i) => -1.0,
                _ if (6*hz+1..8*hz).contains(&i) => 1.0,
                _ => 0.0,
            };
            let lock = i == 2*hz;
            game.advance(1_000.0 + f64::from(i)/f64::from(hz), &DeviceInput {
                device: Device::Touch as u32,
                triggers: [if lock { 1.0 } else { 0.0 },0.0],
                left: [0.0,pitch], ..Default::default()
            });
            let trend = game.dogfight().speed_trend() / KT;
            if i % hz == hz/2 { sample = game.frame().player.cas; }
            if i == hz || i == 3*hz || i == 6*hz || i == 10*hz {
                let j = game.frame().player;
                println!("trend {hz} Hz at {} s, {:.0} kt, {:.1} G, {trend:+.1} kt in six seconds",i/hz,j.cas/KT,j.g);
                let measured = (j.cas-sample)/KT;
                assert_eq!(trend.signum(),measured.signum());
                assert_eq!(j.throttle, if i > 6*hz { 2.0 } else { 1.0 });
                assert_eq!(game.padlocked(), i > 2*hz);
                match i/hz {
                    3 => assert!(trend < -60.0),
                    // The F-16 is still climbing after the pull. Compare the
                    // six-second indication to the actual loss of speed.
                    6 => {
                        assert!(trend < -6.0);
                        assert!((trend - 12.0 * measured).abs() < 5.0, "{trend} kt, measured {measured} kt in half a second");
                    }
                    _ => {
                        assert!(trend > 0.0 && (trend - 12.0 * measured).abs() < 5.0);
                    }
                }
            }
        }
        game.fly_to(guns_app::Go::Dogfight,&DeviceInput::default());
        assert_eq!(game.dogfight().speed_trend(),0.0);
    }
}

/// Leave the lever at full dry power. After missing the first shot the
/// slow pursuer used to follow a weaving jet for the rest of the flight.
#[test]
fn the_opening_opponent_finds_a_slow_pursuer_again() {
    let mut game = App::new(Box::new(alaska()), b"begun yes\n", false);
    game.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [59.0, 0.0, 59.0, 21.0] }));
    game.set_shape((852, 393));
    game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
    let mut pilot = scripted::Player::new(Device::Touch, scripted::Skill::First).another(0);
    let mut lost = false;
    let mut longest = 0.0_f64;
    for frame in 0..90*60 {
        let input = pilot.input(&game, 1.0/60.0);
        game.advance(1_000.0 + f64::from(frame)/60.0, &input);
        let fight = game.dogfight();
        if fight.phase == Phase::Won { return; }
        assert!(fight.phase.is_on());
        let blind = fight.other().unwrap().blind;
        longest = longest.max(blind);
        assert!(longest < 30.0, "still searching after {longest:.1} s");
        lost |= blind > 13.0;
        if lost && blind == 0.0 && fight.aim.is_some_and(|a| a.in_range()) {
            assert_eq!(game.frame().player.throttle, 1.0);
            println!("back in range at {:.1} s, longest search {longest:.1} s", f64::from(frame)/60.0);
            return;
        }
    }
    panic!("no return pass in 90 seconds, longest search {longest:.1} s");
}

/// Staying in one bank indefinitely let a faster jet close unseen to
/// within a wingspan. Replay both approaches through the end of the search.
#[test]
fn a_pursuer_outside_the_search_turn_has_room_to_pass() {
    for (ground, seed, hz) in [(alaska(), 22, 30), (canyon(), 15, 60)] {
        let game = App::new(Box::new(ground), b"begun yes\nview chase\nflying easy\n", false);
        let nearest = menu_pass(game, Device::Keyboard, hz, seed);
        assert!(nearest.is_finite() && nearest > 20.0, "{seed} at {hz} Hz, closest {nearest:.1} m");
    }
}

/// A thumb can wait for a sustained loss of speed before asking for
/// burner. Only this test pilot reacts to the instrument.
#[test]
fn an_airspeed_trend_can_prompt_a_power_change_during_the_opening_turn() {
    for ground in [alaska(), canyon()] {
        let mut game = App::new(Box::new(ground), b"begun yes\n", false);
        game.set_glass(Some(guns_app::Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
        game.set_shape((852, 393));
        game.fly_to(guns_app::Go::Dogfight, &DeviceInput::default());
        let mut pilot = scripted::Player::new(Device::Touch, scripted::Skill::First).another(0);
        let dt = 1.0 / 60.0;
        let (mut time, mut losing) = (0.0, 0.0);
        let mut tapped = None;
        for _ in 0..60*60 {
            time += dt;
            let input = pilot.input(&game, dt);
            losing = if game.dogfight().speed_trend() < -60.0*KT { losing + dt } else { 0.0 };
            if tapped.is_none() && losing > 0.9 {
                assert_eq!(game.frame().player.throttle, 1.0);
                game.slide(Some(1.0));
                tapped = Some(time);
            } else {
                game.slide(None);
            }
            game.advance(time, &input);
            if game.dogfight().guns.hits > 0 || !game.dogfight().phase.is_on() { break; }
        }
        let when = tapped.expect("sustained speed loss in the first turn");
        assert!(when < time && when < 6.0);
        assert_eq!(game.frame().player.throttle, 2.0);
        assert!(game.dogfight().guns.hits > 0);
        println!("trend prompted power at {when:.2} s, hit at {time:.2} s");
    }
}

/// The test pilot can see the projected strokes, but the trigger has
/// no access to Aim. Look back through the turn and fire on the return
/// without letting go of the lock or adding any steering assistance.
#[test]
fn a_locked_pilot_can_fire_from_the_ring_alone() {
    let size = (852,393);
    for framed in [false,true] {
        let save = if framed { "begun yes\nfight-cockpit on\n" } else { "begun yes\n" };
        let mut game = App::new(Box::new(alaska()), save.as_bytes(), false);
        game.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [59.0,0.0,59.0,21.0] }));
        game.set_shape(size);
        game.fly_to(guns_app::Go::Dogfight,&DeviceInput::default());
        let mut pilot = scripted::Player::new(Device::Touch, scripted::Skill::First);
        let dt = 1.0/60.0;
        let (mut time, mut aft, mut lead, mut bright, mut fired) = (0.0,0,0,0,None);
        for i in 1..=60*60 {
            let mut input = pilot.input(&game,dt);
            if i == 30 { input.triggers[0] = 1.0; }
            if i == 60 { game.slide(Some(1.0)); }
            if i == 61 { game.slide(None); }
            input.triggers[1] = 0.0;
            if i > 30 {
                assert!(game.padlocked());
                let picture = game.overlay(size);
                let level = picture.projected_lines().map(|(_,_,l)| l).fold(0.0,f32::max);
                let eye = game.scene().camera.att.forward();
                if eye.dot(game.frame().player.att.forward()) < 0.0 {
                    assert_eq!(level,0.0,"never project the ring behind the pilot");
                    aft += 1;
                }
                if game.dogfight().phase == Phase::Merge { assert_eq!(level,0.0); }
                if level > 0.0 && level < 0.9 { lead += 1; }
                bright = if level > 0.9 { bright+1 } else { 0 };
                if bright >= 7 {
                    fired.get_or_insert(time);
                    input.triggers[1] = 1.0;
                }
            }
            time += dt;
            game.advance(time,&input);
            if game.dogfight().guns.hits > 0 || !game.dogfight().phase.is_on() { break; }
        }
        assert!(aft > 30 && lead > 30, "aft {aft} frames, tracking {lead} frames");
        let trigger = fired.expect("a steady bright ring after the turn");
        assert!(game.dogfight().guns.hits > 0 && time > trigger && game.padlocked());
        println!("locked, framed {framed}, aft {aft}, tracking {lead}, trigger {trigger:.2} s, hit {time:.2} s");
    }
}

#[test]
fn power_stops_move_the_lever_even_between_frames_and_the_engine_follows() {
    for reach in ["both", "left", "right"] {
        let mut game = app(&format!("stick\nhands {reach}"));
        let board = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
        game.fly_to(guns_app::Go::Dogfight, &board);
        let mut time = 0.0;
        for _ in 0..6 {
            time += 1.0/60.0;
            game.advance(time, &board);
        }
        for (key, wanted) in [(key::ONE,0.03), (key::THREE,2.0), (key::TWO,1.0)] {
            let was = game.frame().player.power;
            for tick in 0..42 {
                time += 1.0/60.0;
                let keys_pressed = if tick == 0 { key } else { 0 };
                game.advance(time, &DeviceInput { keys_pressed, ..board });
                let jet = game.frame().player;
                assert_eq!(jet.throttle, wanted, "{reach} on tick {tick}");
                if tick == 0 { assert!((jet.power-was).abs() < 0.1); }
                assert!(jet.surfaces.brake < 0.01);
            }
            assert!((game.frame().player.power-wanted).abs() < (was-wanted).abs());
        }
    }
}

#[test]
fn a_speed_brake_hold_adds_drag_without_touching_the_engine() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let pass = |brake: bool| {
            let mut game = app("stick");
            let hands = DeviceInput { device: device as u32, ..Default::default() };
            game.fly_to(guns_app::Go::Dogfight, &hands);
            let mut at_release = None;
            for i in 0..=210 {
                let mut input = hands;
                if brake && (12..120).contains(&i) {
                    if device == Device::Keyboard { input.keys = key::B; }
                    else { input.buttons = button::LB; }
                }
                game.advance(100.0+f64::from(i)/60.0, &input);
                let jet = game.frame().player;
                assert_eq!(jet.throttle, 1.0);
                assert!(!game.padlocked() && !jet.firing && !jet.on_ground);
                if i == 119 { at_release = Some(jet); }
            }
            assert!(game.frame().player.surfaces.brake < 0.02);
            at_release.unwrap()
        };
        let (clear, held) = (pass(false), pass(true));
        let difference = (clear.cas-held.cas)/KT;
        println!("{device:?} held brake at MIL, travel {:.2}, difference {difference:.2} kt", held.surfaces.brake);
        assert!(held.surfaces.brake > 0.95 && clear.surfaces.brake < 0.01);
        assert_eq!(clear.power, held.power);
        assert!(difference > 1.0);
    }
}

#[test]
fn the_speed_brake_keeps_working_across_presets_and_releases_to_the_selected_power() {
    let mut f = in_the_open("stick", high(&alaska()), 0.0, 420.0);
    f.app.fight_seeded(0, 0);
    let mut hold = keyboard();
    hold(&mut f, 0, 8);
    let partial = hold(&mut f, key::S, 20).throttle;
    let out = hold(&mut f, key::B, 90);
    assert_eq!(out.throttle, partial);
    assert!(out.surfaces.brake > 0.9);
    let shot = hold(&mut f, key::B | key::THREE | key::SPACE, 10);
    assert!(shot.ammo < out.ammo && shot.surfaces.brake > 0.9);
    assert_eq!(shot.throttle, 2.0);
    let dry = hold(&mut f, key::B | key::TWO, 3);
    assert_eq!(dry.throttle, 1.0);
    let in_again = hold(&mut f, 0, 90);
    assert_eq!(in_again.throttle, 1.0);
    assert!(in_again.surfaces.brake < 0.02);
    let trimmed = hold(&mut f, key::S, 20);
    assert!((0.65..0.85).contains(&trimmed.throttle));
    // The bottom of the lever still commands the brake with B up.
    hold(&mut f, key::S, 120);
    assert!(hold(&mut f, 0, 60).surfaces.brake > 0.9);
    assert!(hold(&mut f, key::TWO, 90).surfaces.brake < 0.02);
}

/// On the left layout T is power, Shift fires and X looks ahead. On the
/// right J looks ahead. Neither glance can cut power or take the gun away.
#[test]
fn one_hand_can_fire_from_a_forward_glance_and_reacquire() {
    for (layout, lock, gun) in [("left", key::X, key::SHIFT), ("right", key::J, key::SPACE)] {
        let mut f = in_the_open(&format!("stick\nhands {layout}"), high(&alaska()), 0.0, 420.0);
        f.app.fight_seeded(0, 0);
        let mut hold = keyboard();
        hold(&mut f, 0, 5);
        hold(&mut f, lock, 2);
        let before = hold(&mut f, 0, 15);
        assert!(f.app.padlocked());
        let checking = hold(&mut f, lock, 42);
        assert!(!f.app.padlocked());
        assert_eq!((checking.throttle, checking.ammo), (before.throttle, before.ammo));
        let firing = hold(&mut f, lock | gun, 12);
        assert!(firing.ammo < before.ammo && !f.app.padlocked());
        let back = hold(&mut f, 0, 3);
        assert!(f.app.padlocked());
        assert_eq!(back.throttle, before.throttle);
    }
}

/// In this pass the opponent starts pulling away at the edge of gun range.
/// Before tracking his turn the ring lit, but even a centred round missed.
#[test]
fn one_shot_at_the_turn() {
    let mut game = App::new(Box::new(alaska()), b"begun yes\nflying stick\n", false);
    game.fight_seeded(4, 2);
    let mut pilot = scripted::Player::new(Device::Pad, scripted::Skill::First).another(2);
    let mut fired = false;
    for tick in 0..60*120 {
        let mut input = pilot.input(&game, DT);
        input.buttons &= !button::RB;
        let fight = game.dogfight();
        if !fired && fight.aim.is_some_and(|a| a.ready() && a.far > 850.0)
            && game.frame().others.iter().any(|jet| Some(jet.pos) == fight.seen() && jet.g > 6.0)
        {
            input.buttons |= button::RB;
            fired = true;
        }
        game.advance(1000.0 + f64::from(tick)*DT, &input);
        if game.dogfight().guns.hits > 0 { break; }
    }
    let gun = &game.dogfight().guns;
    assert!(fired);
    assert_eq!((gun.shots, gun.hits), (1, 1));
}

#[test]
fn hud_light_changes_without_moving_the_controls_and_is_kept() {
    use guns_app::Settings;
    let mut game = app("stick");
    game.fight_seeded(0, 1);
    let mut tick = 0;
    let mut press = |key| {
        let mut input = DeviceInput { device: Device::Keyboard as u32, ..DeviceInput::default() };
        for held in [key, 0] {
            tick += 1;
            input.keys = held;
            input.keys_pressed = held;
            game.advance(f64::from(tick)/60.0, &input);
        }
        assert_eq!(game.frame().player.ammo, 480);
        assert!(!game.padlocked());
        game.unsaved().map(|bytes| Settings::read(bytes.as_bytes()).hud)
    };
    press(0);
    for step in (1..6).rev() { assert_eq!(press(key::DIM), Some(step)); }
    assert_eq!(press(key::DIM), Some(1));
    for step in 2..=10 { assert_eq!(press(key::BRIGHTEN), Some(step)); }
    assert_eq!(press(key::BRIGHTEN), Some(10));
    for bad in ["hud 0", "hud 11", "hud -1", "hud broken"] {
        assert_eq!(Settings::read(bad.as_bytes()).hud, Settings::default().hud);
    }
}

#[test]
#[ignore = "five-seed fight table for manual review"]
fn survey_five() {
    for hand in HANDS {
        for skill in PILOTS {
            for rung in RUNGS {
                let mut results = Vec::new();
                for seed in 0..5 {
                    let o = fly_a_fight(hand, skill, rung, 90., seed);
                    let result = if o.won { "W" } else if o.lost { "L" } else if o.left { "X" } else { "-" };
                    results.push(format!("{:.1}{result}", o.seconds));
                }
                println!("{hand} {skill:?} {rung} {}", results.join(" "));
            }
        }
    }
}

/// The newest pilot chases the last roller down to the ground, forty times on each of the three. Whatever he does with it, the
/// automatic pull never flies the jet into the ground, and it does not come and go.
#[test]
fn the_automatic_pull_never_meets_the_ground() {
    std::thread::scope(|scope| {
        for device in [Device::Pad, Device::Remote, Device::Keyboard] {
            for part in 0..4u64 {
                scope.spawn(move || for seed in (part..40).step_by(4) {
                    let mut f = in_the_open("easy\nblackout on", high(&alaska()), 0.0, 370.0);
                    f.app.fight_seeded(8, seed);
                    let mut pilot = scripted::Player::new(device, scripted::Skill::First).another(seed);
                    let (mut flying, mut began) = (false, Vec::new());
                    for i in 1..=75 * 60 {
                        let input = pilot.input(&f.app, 1.0 / 60.0);
                        f.step_input(input);
                        let frame = f.app.frame();
                        let t = f64::from(i) / 60.0;
                        if !frame.player.alive {
                            assert!(!flying || f.app.dogfight().end != Some(guns_app::dogfight::fight::End::Ground), "{device:?} {seed}: flown into the ground at {t:.1} s");
                            break;
                        }
                        if frame.gcas.flying && !flying { began.push(t); }
                        flying = frame.gcas.flying;
                    }
                    println!("{device:?} {seed}: taken at {began:.1?}");
                    assert!(began.windows(2).all(|two| two[1] - two[0] > 0.5), "{device:?} {seed}: it came and went, {began:.1?}");
                });
            }
        }
    });
}
