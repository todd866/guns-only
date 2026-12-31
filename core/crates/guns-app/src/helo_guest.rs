//! People who are not there, in the helicopter: whoever flies with the help on, whoever listens to what they are told, and a
//! pilot on a controller or on keys who flies the aircraft themselves. For demonstrations, pictures and tests.

use crate::hands::Pad;
use crate::helo::{Ask, HeloFlight, Job};
use crate::helo_hands::Keys;
use crate::helo_play::HeloPlay;
use crate::land::Land;
use guns_core::math::wrap_pi;
use crate::scene::{Scene, auto};
use crate::scene::snow::{Part, Snow};
use guns_core::{Device, DeviceInput, Rng, V3, button, key, v3};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::winch::BOOM;
use guns_flight::helo::hands;
use guns_flight::helo::instructor::Feel;
use guns_flight::helo::{self, Aim, Hand, Holding, Sight, Sticks, STANDS};

#[derive(Clone, Copy, Debug, Default)]
pub struct Guest {
    /// Over the place, and going down or winching.
    near: bool,
}

impl Guest {
    pub fn ask(&mut self, flight: &HeloFlight, land: &dyn Land) -> Ask {
        let Some(goal) = flight.goal(land) else { return Ask::Sticks(helo::Ask { cruise: Some(38.0), ..Default::default() }, 0.0) };
        let h = &flight.helo;
        let winching = matches!(flight.sortie().job, Job::Winch { .. });
        if flight.stage() == Stage::Done {
            return Ask::Sticks(helo::Ask { climb: if winching { 0.0 } else { -1.0 }, ..Default::default() }, -1.0);
        }
        let boom = if winching { h.att.rotate(BOOM).flat() } else { V3::ZERO };
        let ship = flight.sortie().ship.filter(|_| !winching).map_or(V3::ZERO, |s| s.at(flight.time()).vel.flat());
        let off = (goal - boom - h.pos).flat();
        let away = off.length();
        // A hook has to be put into someone's hands; wheels only have to be on the circle.
        let (stay, come) = if winching { (1.6, 0.8) } else { (2.8, 1.3) };
        let slow = (h.vel.flat() - ship).length() < 0.7;
        self.near = if self.near { away < stay } else { away < come && slow };
        let heading = h.att.heading_pitch_bank().0;
        let nose = V3::from_heading(heading, 0.0);
        let (ahead, right) = (off.dot(nose), off.dot(V3::UP.cross(nose)));
        // Fast while it is far, and slower all the way in.
        let speed = |x: f64| x.signum() * (0.16 * x.abs()).max((0.45 * x.abs()).min(0.9)).min((1.1 * x.abs()).sqrt()).min(32.0);
        let push = |x: f64, full: f64| if x.abs() < 0.3 { 0.0 } else { (speed(x) / full).clamp(-1.0, 1.0) };
        let turn = if away > 35.0 { wrap_pi(off.heading() - heading) * 1.2 } else if ship.length() > 1.0 { wrap_pi(ship.heading() - heading) } else { 0.0 };
        let high = if winching { 13.0 } else { (6.0 + 0.10 * away).clamp(9.0, 45.0) };
        // Never below the trees or the hangar on the way in.
        let over = (0..8).map(|i| { let p = h.pos + off * (i as f64 / 7.0); land.height(p.x, p.z) }).fold(f64::MIN, f64::max);
        let ground = if flight.sortie().ship.is_some() { goal.y } else if away > 12.0 { over } else { goal.y };
        let up = ground + STANDS + high - h.pos.y;
        let working = flight.stage() == Stage::Working;
        let (pitch, roll) = if self.near || working { (0.0, 0.0) } else { (-push(ahead, if ahead > 0.0 { hands::EASY_AHEAD } else { 8.0 }), push(right, 11.0)) };
        let climb = if winching && working { 0.0 } else if !winching && (self.near || working) { -1.0 } else if up.abs() < 0.8 { 0.0 } else { (up * 0.12).clamp(-1.0, 1.0) };
        let run = if working { -1.0 } else if winching && away < 4.0 && h.vel.length() < 2.5 { 1.0 } else { 0.0 };
        Ask::Sticks(helo::Ask { pitch, roll, yaw: turn.clamp(-1.0, 1.0), climb, ..Default::default() }, run)
    }
}

/// Somebody in a scene that is flown by voice. They do what they hear, a little late, and let go when it says stop. They know
/// nothing else: not where it is, nor what comes next.
#[derive(Clone, Debug)]
pub struct Listener {
    device: Device,
    /// How hard they push, 0..1.
    pub strength: f32,
    /// What they heard a moment ago.
    heard: std::collections::VecDeque<[f32; 2]>,
    doing: [f32; 2],
}

impl Listener {
    /// `late` in sixtieths of a second.
    pub fn new(device: Device, strength: f32, late: usize) -> Listener {
        Listener { device, strength, heard: std::collections::VecDeque::from(vec![[0.0; 2]; late]), doing: [0.0; 2] }
    }

    pub fn input(&mut self, play: &HeloPlay) -> DeviceInput {
        let said = play.scene.as_ref().and_then(|s| s.voice().hers.last()).filter(|p| p.age < 0.02);
        if let Some(part) = said {
            let says = |w: &str| part.text.contains(w);
            if says("Stop") || says("Hold") {
                self.doing = [0.0; 2];
            }
            for (word, way) in [("Forward ", [0.0, 1.0]), ("Back ", [0.0, -1.0]), ("Left ", [-1.0, 0.0]), ("Right ", [1.0, 0.0])] {
                if says(word) {
                    self.doing = way;
                }
            }
        }
        self.heard.push_back(self.doing);
        let now = self.heard.pop_front().unwrap_or_default();
        if now == [0.0; 2] {
            return DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        }
        push(self.device, now.map(|v| v * self.strength))
    }
}

/// Somebody coming down without engines, who has the stick for his hands and the rotor's note for the rest: he pulls when
/// it has gone up and come half way back, a little late, as people are.
pub struct Faller {
    device: Device,
    /// Seconds between hearing it and doing something about it.
    late: f64,
    /// Pulls as soon as the note begins to climb.
    pub hasty: bool,
    /// Never pulls at all.
    pub frozen: bool,
    notes: std::collections::VecDeque<f64>,
    highest: f64,
    down: f64,
}

impl Faller {
    pub fn new(device: Device, late: f64) -> Faller {
        Faller { device, late, hasty: false, frozen: false, notes: Default::default(), highest: 0.0, down: 0.0 }
    }

    pub fn input(&mut self, play: &HeloPlay) -> DeviceInput {
        let nothing = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let Some(Scene::Auto(a)) = &play.scene else { return nothing };
        if matches!(a.part, auto::Part::Ready | auto::Part::Done) {
            (self.highest, self.down) = (0.0, self.down + 1.0 / 60.0);
            self.notes.clear();
        }
        // One control does for both: the first press puts the lever down, and the second pulls. On a controller it is the right
        // stick, pushed up.
        let lever = |out: DeviceInput| match self.device {
            Device::Keyboard => DeviceInput { keys: out.keys | key::W, ..out },
            Device::Remote => DeviceInput { buttons: button::CLICK, ..out },
            Device::Pad => DeviceInput { right: Pad::lever(1.0, 0.0), ..out },
            _ => DeviceInput { triggers: [0.0, 1.0], ..out },
        };
        match a.part {
            auto::Part::Ready => {
                let press = self.down > 2.3 && self.down < 2.6;
                self.down = if self.down > 3.4 { 0.0 } else { self.down };
                if press { lever(nothing) } else { nothing }
            }
            auto::Part::Done => {
                self.down = 0.0;
                nothing
            }
            _ => {
                self.notes.push_back(play.flight.helo.rotor_speed());
                let heard = if self.notes.len() as f64 > self.late * 60.0 { self.notes.pop_front().unwrap_or(1.0) } else { 1.0 };
                let mut steer = a.well();
                if a.part == auto::Part::Flare {
                    self.highest = self.highest.max(heard);
                    steer.ahead = -1.0;
                }
                // A turn lifts the note a little as well. The flare lifts it a lot.
                let up = self.highest > 1.09;
                let pulls = a.part == auto::Part::Pull || if self.hasty { self.highest > 1.03 } else { up && self.highest - heard > 0.45 * (self.highest - 1.02) };
                // Nobody corrects a degree or two, and with keys he would only overdo it.
                steer.right = if steer.right.abs() < 0.6 { 0.0 } else { steer.right };
                let out = push(self.device, [steer.right as f32, steer.ahead as f32]);
                if pulls && !self.frozen { lever(out) } else { out }
            }
        }
    }
}

/// What pushing right and ahead is on each device.
pub fn push(device: Device, [right, ahead]: [f32; 2]) -> DeviceInput {
    let base = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    match device {
        Device::Keyboard => {
            let one = |v: f32, more: u32, less: u32| if v > 0.2 { more } else if v < -0.2 { less } else { 0 };
            DeviceInput { keys: one(right, key::RIGHT, key::LEFT) | one(ahead, key::UP, key::DOWN), ..base }
        }
        _ => DeviceInput { left: [right, ahead], touching: 1, ..base },
    }
}

/// Somebody who flies into a clearing by eye: he sees how far it is and how fast he is going, and slows down to suit.
pub struct Arriver {
    device: Device,
    /// How fast he thinks he ought to be, as a share of what is right: less than 1 slows down too soon.
    pub pace: f64,
    /// Goes round once, for no reason.
    pub thinks_again: bool,
    held: u32,
}

impl Arriver {
    pub fn new(device: Device, pace: f64) -> Arriver {
        Arriver { device, pace, thinks_again: false, held: 0 }
    }

    pub fn input(&mut self, play: &HeloPlay) -> DeviceInput {
        let nothing = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let Some(Scene::Snow(s)) = &play.scene else { return nothing };
        if s.part != Part::Final {
            return nothing;
        }
        if self.thinks_again && s.to_go < 120.0 {
            self.held += 1;
            self.thinks_again = self.held < 9;
            return match self.device {
                Device::Keyboard => DeviceInput { keys: key::W, ..nothing },
                Device::Remote => DeviceInput { buttons: button::CLICK, ..nothing },
                Device::Pad => DeviceInput { right: Pad::lever(1.0, 0.0), ..nothing },
                _ => DeviceInput { triggers: [0.0, 1.0], ..nothing },
            };
        }
        let speed = play.flight.helo.vel.flat().length();
        // He is a second or so ahead of it.
        let miss = Snow::well(s.to_go - 1.3 * speed) * self.pace - speed;
        let ahead = if miss.abs() < 1.2 { 0.0 } else { (miss / 3.0).clamp(-1.0, 1.0) };
        let right = if s.aside.abs() < 2.0 { 0.0 } else { (-s.aside / 10.0).clamp(-0.6, 0.6) };
        push(self.device, [right as f32, ahead as f32])
    }
}

/// How far short of where it should be a control on keys is left alone: most of a tap.
const NEARLY: f64 = 0.008;

/// The hand of the pilot who sees a quarter of a second late, and of anybody on keys, where the controls go where they are told
/// at their own pace and by steps. Gentle about where to be: a metre a second of drift asks for a metre a second squared of lean,
/// where the instructor's hand asks for two and a half. Firm about the attitude, with damping. A hand that is late, or whose
/// sticks answer late, and asks for a sharp swing gets it after it was wanted, and the aircraft swings. Set by what that pilot
/// makes of a hover in rough air: `tests/helo_pad.rs`.
const LATE_HAND: Feel = Feel { place: 0.5, fastest: 6.0, lean: 1.0, most: 2.0, fore: 2.0, pitching: 0.9, side: 2.4, rolling: 0.6, turn: 0.8, turning: 0.9, climb: 0.07, keep: [0.04, 0.35, 0.3, 0.18] };

/// The same hand with a long way to go, still late: faster and leaner, without dropping the damping a quarter-second delay needs.
const LATE_GOING: Feel = Feel { fastest: 24.0, most: 3.5, ..LATE_HAND };
/// On keys, where the cyclic moves at 0.55/s after a slow first tenth, missions are flown with firmer attitude damping and
/// gentler leans so keys never fall behind a reversal through translational lift or over a moving deck.
const KEY_GOING: Feel = Feel { place: 0.30, fastest: 14.0, lean: 0.80, most: 1.5, fore: 1.5, pitching: 1.2, side: 1.4, rolling: 1.0, ..LATE_HAND };
const LATE: usize = 15;
const FRAME: f64 = 1.0 / 60.0;
/// How far an unsteady thumb wanders, as a share of a control's travel.
const UNSTEADY: f64 = 0.03;
/// A long way to go: the pilot closes on it fast and leans hard.
const A_LONG_WAY: f64 = 150.0;

/// What the pilot wants of the controls: see [`Pilot::wants`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wants {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
    /// On a controller, how hard the lever is pushed, -1..1; on keys, where it should be, 0..1.
    pub lever: f64,
    /// Winch: 1 down, -1 up, 0 still.
    pub hook: i8,
}

/// A pilot who is not there, on a controller or on keys, flying the aircraft themselves: the cyclic goes to the blades, with the
/// stabilisation on or off as the hands have it. They see a quarter of a second late, and their thumb is never still. They work
/// out where the controls should be and push them, as a player does. For tests: of the law, and of whether a sortie can be flown.
pub struct Pilot {
    device: Device,
    seen: std::collections::VecDeque<Sight>,
    thumb: [f64; 3],
    random: Rng,
    hand: Option<Hand>,
    /// Where it means to hover when there is nowhere to go: the place, and which way the nose pointed.
    began: Option<(V3, f64)>,
    near: bool,
    /// How far it has come down toward a landing spot, metres.
    down: f64,
    keys: Keys,
    /// The keys' lever has been taken from where the aircraft has it.
    mirrored: bool,
    /// Taking off from the ground, with both sticks forward: until the wheels are this high.
    taking_off: bool,
    /// Where the hand had the lever a picture ago.
    last: Option<f64>,
    /// The instructor's own hand, which sees everything as it happens and holds the controls still: for a lesson, and for
    /// measuring the controls and not the pilot.
    instant: bool,
    /// What was wanted on the last picture: see [`Pilot::wanted`].
    wanted: Wants,
}

/// Taking off from the ground, both sticks go forward together: this much cyclic, and the lever brought up toward the collective
/// that hovers, a little more for every metre of height, no harder than this.
const TAKE_OFF: f64 = 0.15;
const TO_HOVER: f64 = 0.56;
const TO_LEVER: f64 = 0.6;
const OFF: f64 = 2.5;

impl Pilot {
    pub fn new(device: Device) -> Pilot {
        Pilot { device, seen: Default::default(), thumb: [0.0; 3], random: Rng::stream(23, "pilot", 0), hand: None, began: None, near: false, down: 0.0, keys: Keys::default(), mirrored: false, taking_off: false, last: None, instant: false, wanted: Wants::default() }
    }

    /// The same who sees everything as it happens, and whose thumb is still: the instructor's hand at the controls.
    pub fn seeing(device: Device) -> Pilot {
        Pilot { instant: true, ..Pilot::new(device) }
    }

    /// What the pilot pushes for the next picture.
    pub fn input(&mut self, play: &HeloPlay, land: &dyn Land) -> DeviceInput {
        let nothing = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if !matches!(self.device, Device::Pad | Device::Keyboard | Device::None) {
            return nothing;
        }
        let Wants { pitch, roll, yaw, lever, hook } = self.wants(play, land);
        self.wanted = Wants { pitch, roll, yaw, lever, hook };
        let buttons = if hook > 0 { button::DOWN } else if hook < 0 { button::UP } else { 0 };
        if self.device == Device::Pad {
            // The pedals are the right stick across, past their dead band and with the softening taken out.
            return DeviceInput { left: Pad::cyclic(pitch, roll), right: Pad::lever(lever, Pad::pedals(yaw)), buttons, ..nothing };
        }
        // Keys move controls that stay where they are put: pushed until they are where they should be. A press is a tap of a
        // hundredth and then more, so nothing is pressed for less than most of a tap.
        let mut push = [0.0; 4];
        for (i, to) in [pitch, roll, yaw, lever].into_iter().enumerate() {
            push[i] = match to - self.keys.at[i] {
                d if d > NEARLY => 1.0,
                d if d < -NEARLY => -1.0,
                _ => 0.0,
            };
        }
        self.keys.step(push, false, false, FRAME);
        let held = |more: u32, less: u32, by: f64| if by > 0.5 { more } else if by < -0.5 { less } else { 0 };
        let winch = if hook > 0 { key::G } else if hook < 0 { key::H } else { 0 };
        DeviceInput {
            keys: held(key::DOWN, key::UP, push[0]) | held(key::RIGHT, key::LEFT, push[1]) | held(key::D, key::A, push[2]) | held(key::W, key::S, push[3]) | winch,
            ..nothing
        }
    }

    /// What the pilot wants of the controls for the next picture: the cyclic and the pedals from the middle they are trimmed
    /// to, where the lever should be going and, on keys, where it should be, and whether the hook goes down.
    pub fn wants(&mut self, play: &HeloPlay, land: &dyn Land) -> Wants {
        self.seen.push_back(Sight::of(&play.flight.helo));
        if self.seen.len() > LATE {
            self.seen.pop_front();
        }
        // What was seen a quarter of a second ago. On keys, where the controls will be late again in answering, it is carried
        // forward by its own motion to now: the pilot knows they have gone on since.
        let seen = *self.seen.back().unwrap_or(&Sight::of(&play.flight.helo));
        let late = if self.instant { seen } else if self.device == Device::Pad { self.seen[0] } else { self.seen[0].ahead(LATE as f64 * FRAME) };
        let (aim, going, lower) = self.plan(play, late, land);
        // From the ground, both sticks forward together until the wheels are well off it. The hand is started again from where
        // the controls are as it comes off: it knew the aircraft only standing.
        let up = late.pos.y - play.floor(land, late.pos) - STANDS;
        if !self.taking_off && late.on_ground && !aim.down {
            self.taking_off = true;
        }
        if self.taking_off && (aim.down || !late.on_ground && up > OFF) {
            (self.taking_off, self.hand, self.last) = (false, None, None);
        }
        if !self.mirrored {
            // On keys every control is a place. In the air the pilot begins with them where the aircraft has them, as the hands
            // do: what is seen now, not a quarter of a second ago.
            let s = play.flight.helo.servos;
            self.keys.at = if play.flight.helo.on_ground() { [0.0; 4] } else { [s.pitch, s.roll, s.yaw, s.collective] };
            self.mirrored = true;
        }
        let hand = self.hand.get_or_insert_with(|| Hand::at(&late));
        let key_mission = self.device != Device::Pad && !self.instant && play.flight.sortie().job != Job::None;
        hand.reweight(if key_mission {
            KEY_GOING
        } else if going {
            if self.instant { Feel::GOING } else { LATE_GOING }
        } else if self.device == Device::Pad && self.instant {
            Feel::INSTRUCTOR
        } else {
            LATE_HAND
        });
        let mut want = Sticks::default();
        if self.device == Device::Pad {
            // A hand moves in ticks, and this is a picture.
            for _ in 0..2 {
                want = hand.sticks(&late, &aim, Holding::ALL, [0.0; 4]);
            }
        } else {
            // On keys each control goes where it is told at its own pace, so the hand says where, and does not wait for an arm.
            [want.collective, want.pitch, want.roll, want.yaw] = hand.wants(&late, &aim, Holding::ALL);
        }
        for wander in &mut self.thumb {
            *wander += (self.random.signed() * 1.7 * UNSTEADY - *wander) * guns_core::math::lag(FRAME, 0.35) * f64::from(u8::from(!self.instant));
        }
        let [pitch, roll, yaw] = [want.pitch + self.thumb[0], want.roll + self.thumb[1], want.yaw + self.thumb[2]];
        // From the middle the controls are trimmed to, as a pilot has them.
        let mark = play.flight.trim();
        // On a controller the lever is pushed, as hard as how far it still has to come; on keys it is put where it has to go.
        let lever = if self.taking_off && self.device == Device::Pad {
            (3.0 * (TO_HOVER + 0.04 * up.max(0.0) - late.servos.collective)).clamp(-1.0, TO_LEVER)
        } else if self.taking_off {
            (TO_HOVER + 0.04 * up.max(0.0)).clamp(0.0, 1.0)
        } else if self.device == Device::Pad {
            // The hand moves its lever no faster than an arm: follow its rate, with gentle pull-in when closing or landing.
            let rate = (want.collective - self.last.replace(want.collective).unwrap_or(want.collective)) * 60.0;
            let miss = if going || aim.down { (want.collective - late.servos.collective) * 2.5 } else { 0.0 };
            ((rate + miss) / crate::helo_hands::LEVER).clamp(-1.0, 1.0)
        } else {
            want.collective
        };
        Wants { pitch: if self.taking_off { -TAKE_OFF } else { pitch - mark[0] }, roll: if self.taking_off { 0.0 } else { roll - mark[1] }, yaw: yaw - mark[2], lever, hook: lower }
    }

    /// Somewhere to hover, when the sortie has nowhere to go: over `place`, which way the nose points.
    pub fn over(&mut self, place: V3, heading: f64) {
        self.began = Some((place, heading));
    }

    /// What was wanted for the last picture that [`Pilot::input`] gave: the sticks as the pilot had them, from the trim.
    pub fn wanted(&self) -> Wants {
        self.wanted
    }

    /// Where to be and how fast to be going, from what was seen: a hover where it began, or the sortie's landing spot or
    /// swimmer, coming down to the first and keeping still over the second. Says whether it is a long way off, and which way the
    /// hook should run: 1 down, -1 up, 0 still.
    fn plan(&mut self, play: &HeloPlay, late: Sight, land: &dyn Land) -> (Aim, bool, i8) {
        let flight = &play.flight;
        let winching = matches!(flight.sortie().job, Job::Winch { .. });
        let aboard = flight.sortie().ship.is_some();
        let carried = flight.sortie().ship.map_or(V3::ZERO, |s| s.at(flight.time()).vel.flat());
        let Some(goal) = flight.goal(land) else {
            let (place, heading) = self.began.get_or_insert((late.pos, late.heading));
            return (Aim { place: *place, velocity: V3::ZERO, heading: *heading, down: false }, false, 0);
        };
        let nose = V3::from_heading(late.heading, 0.0);
        // The hook hangs from beside the door, so it is the door that goes over somebody.
        let boom = if winching { V3::UP.cross(nose) * BOOM.x + nose * BOOM.z } else { V3::ZERO };
        let ship = if winching { V3::ZERO } else { carried };
        let off = (goal - boom - late.pos).flat();
        let away = off.length();
        if flight.stage() == Stage::Done {
            // Aboard, or down and safe: nothing more to do.
            return (Aim { place: late.pos, velocity: ship, heading: late.heading, down: !winching }, false, -1);
        }
        // A hook has to be put into someone's hands; wheels only have to be on the circle.
        let (stay, come) = if winching { (1.6, 0.8) } else { (2.8, 1.3) };
        let slow = (late.vel.flat() - ship).length() < 0.7;
        self.near = if self.near { away < stay } else { away < come && slow };
        // Never below what stands on the way in, until stopped over the clearing.
        let over = (0..8).map(|i| play.floor(land, late.pos + off * (i as f64 / 7.0))).fold(f64::MIN, f64::max);
        let floor = if flight.sortie().ship.is_some() || self.near { goal.y } else { over };
        // The height above it to work at, and, once over the place, the way down. Stay above the hangar until stopped over the circle.
        let high = if winching { 13.0 } else if aboard { (10.0 + 0.10 * away).clamp(14.0, 45.0) } else { (6.0 + 0.10 * away).clamp(9.0, 45.0) };
        self.down = if !winching && self.near { (self.down + 0.9 * FRAME).min(high) } else { 0.0 };
        let hook = if !winching {
            0
        } else if flight.pickup.is_some_and(|p| p.stage == Stage::Working) {
            -1
        } else if flight.pickup.is_some_and(|p| p.stage == Stage::Going) && self.near && late.vel.length() < 2.5 {
            1
        } else {
            0
        };
        let heading = if away > 35.0 {
            off.heading()
        } else if aboard {
            ship.heading()
        } else {
            self.began.get_or_insert((late.pos, late.heading)).1
        };
        (Aim { place: v3(goal.x, floor + STANDS + high - self.down, goal.z), velocity: ship, heading, down: !winching && late.on_ground && (self.down >= high || self.near && self.down > high - 3.0) }, away > A_LONG_WAY, hook)
    }
}
