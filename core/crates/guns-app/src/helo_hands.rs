//! What the controls mean in the helicopter.
//!
//! On a controller: the left stick goes where it is pushed, letting go stops, the triggers go up and down,
//! and the right stick looks. With less help the same stick is the cyclic and the triggers move the
//! collective lever, which stays where it is put. On the Siri Remote the thumb drags the place to go to.

use crate::hands::{Look, Order, pressed, round_dead_zone, soften};
use crate::helo::{Ask, HeloFlight, Job};
use crate::scene::Push;
use guns_core::math::smoothstep;
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::{self, Errand, Help, Slide};

/// A tap this near someone waiting works the hook, metres over the ground.
const NEAR_HOOK: f64 = 15.0;
/// The fastest that the lever on the glass asks to go up and down with the most help, m/s.
const CLIMB: f64 = 5.0;
const SINK: f64 = 2.8;

#[derive(Clone, Copy, Debug, Default)]
pub struct HeloHands {
    pub look: Look,
    pub help: Help,
    /// The collective lever.
    lever: f64,
    /// Speed that is kept with the stick let go, m/s.
    pub cruise: Option<f64>,
    /// Where the thumb was in the last picture.
    thumb: Option<(f64, f64)>,
    /// A tap on glass has sent the hook down. The winchman brings it up again by himself.
    hook_down: bool,
    /// The phone itself is the stick, and where a finger has the lever at the edge of the glass: see hands.rs.
    pub tilted: bool,
    pub slider: Option<f64>,
    /// Height that is kept with that lever let go, metres above the sea, and the collective that has turned out to
    /// hold it.
    height: Option<f64>,
    found: Option<f64>,
    before: Option<Help>,
}

impl HeloHands {
    pub fn with(help: Help) -> HeloHands {
        HeloHands { help, ..Default::default() }
    }

    /// The wish until the next picture. The remote's movement is spread over the picture's ticks.
    /// `offered` is when a press begins the job again instead of what it does in the air.
    pub fn fly(&mut self, input: &DeviceInput, flight: &HeloFlight, offered: bool, dt: f64) -> (Ask, Vec<Order>) {
        let again = offered && (input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::ENTER != 0);
        if again {
            return (Ask::default(), vec![Order::Again]);
        }
        match Device::from_u32(input.device) {
            Device::Touch if self.tilted => self.tilt(input, flight, dt),
            Device::Touch => self.glass(input, flight, dt),
            Device::Remote => self.remote(input, flight, dt),
            Device::Pad => self.pad(input, flight, dt),
            _ => self.keyboard(input, flight, dt),
        }
    }

    /// What the hands do and no more, for a scene that decides what it means. One thumb is enough: a slide on the
    /// remote's pad or on glass is a stick whose middle is where the thumb came down, and lifting it lets go.
    pub fn push(&mut self, input: &DeviceInput, dt: f64) -> (Push, Vec<Order>) {
        let device = Device::from_u32(input.device);
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        let climb = f64::from(input.triggers[1] - input.triggers[0]);
        let (push, look, orders) = match device {
            Device::Remote => {
                let at = (input.touch[0] as f64, input.touch[1] as f64);
                let from = if input.touching != 0 { Some(self.thumb.unwrap_or(at)) } else { None };
                self.thumb = from;
                let (x, y) = from.map_or((0.0, 0.0), |f| ((at.0 - f.0) / 0.7, (at.1 - f.1) / 0.7));
                let (x, y) = round_dead_zone([x as f32, y as f32], 0.10);
                let press = f64::from(u8::from(input.buttons & (button::CLICK | button::UP) != 0));
                (Push { right: x, ahead: y, climb: press, turn: 0.0 }, (0.0, 0.0), vec![(button::MENU, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)])
            }
            Device::Touch if self.tilted => {
                let climb = self.slider.map_or(0.0, |at| 2.0 * at - 1.0);
                let push = Push { right: input.left[0].into(), ahead: input.left[1].into(), climb, turn: 0.0 };
                (push, round_dead_zone(input.right, 0.1), vec![(button::MENU | button::A, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)])
            }
            Device::Touch => {
                let (x, y) = round_dead_zone(input.left, 0.08);
                (Push { right: x, ahead: y, climb, turn: 0.0 }, (0.0, 0.0), vec![(button::MENU | button::A, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)])
            }
            Device::Pad => {
                let (x, y) = round_dead_zone(input.left, 0.14);
                let (turn, up) = round_dead_zone(input.right, 0.18);
                let bumper = (input.buttons & button::RB != 0) as i32 as f64 - (input.buttons & button::LB != 0) as i32 as f64;
                (Push { right: x, ahead: y, climb, turn: bumper }, (turn, up), vec![(button::MENU, Order::Pause), (button::R3, Order::ChangeView), (button::OPTIONS, Order::Card)])
            }
            _ => {
                let push = Push { right: pair(key::RIGHT, key::LEFT), ahead: pair(key::UP, key::DOWN), turn: pair(key::D, key::A), climb: pair(key::W, key::S) };
                (push, (pair(key::L, key::J), pair(key::I, key::K)), vec![])
            }
        };
        self.look.turn(look, dt);
        let orders = match device {
            Device::Keyboard | Device::None => pressed(input.keys_pressed, &[(key::ESCAPE, Order::Pause), (key::R, Order::Restart), (key::C, Order::ChangeView), (key::P, Order::Timing)]),
            _ => pressed(input.pressed, &orders),
        };
        (push, orders)
    }

    fn pad(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let (x, y) = round_dead_zone(input.left, 0.14);
        let (turn, look_up) = round_dead_zone(input.right, 0.18);
        let climb = input.triggers[1] as f64 - input.triggers[0] as f64;
        let bumper = (input.buttons & button::RB != 0) as i32 as f64 - (input.buttons & button::LB != 0) as i32 as f64;
        let run = (input.buttons & button::DOWN != 0) as i32 as f64 - (input.buttons & button::UP != 0) as i32 as f64;
        // With the most help the right stick turns the nose as well as tipping the view, as in most games.
        let (yaw, look) = if self.help == Help::Easy { ((turn + bumper).clamp(-1.0, 1.0), (0.0, look_up)) } else { (bumper, (turn, look_up)) };
        self.look.turn(look, dt);
        let ask = self.sticks((soften(x), -soften(y)), yaw, climb, input.pressed & button::A != 0, flight, dt);
        let orders = [
            (button::MENU, Order::Pause),
            (button::R3, Order::ChangeView),
            (button::LEFT, Order::ChangeHandling),
            (button::RIGHT, Order::Timing),
            (button::OPTIONS, Order::Card),
        ];
        (Ask::Sticks(ask, run), pressed(input.pressed, &orders))
    }

    /// On glass the first thumb slides the way to go and the second turns it, two buttons go up and down, and a
    /// tap works the hook when there is someone to bring up.
    fn glass(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let [x, y] = input.left.map(f64::from);
        let (turn, _) = round_dead_zone(input.right, 0.1);
        let climb = f64::from(input.triggers[1] - input.triggers[0]);
        self.look.turn((0.0, 0.0), dt);
        let ask = self.sticks((soften(x), -soften(y)), soften(turn), climb, false, flight, dt);
        self.with_hook(input, flight, ask)
    }

    /// A tap works the hook when there is someone to bring up. Anywhere else it opens the menu, as in the jet.
    fn with_hook(&mut self, input: &DeviceInput, flight: &HeloFlight, ask: helo::Ask) -> (Ask, Vec<Order>) {
        let waiting = flight.pickup.filter(|p| p.stage == Stage::Going);
        let mut orders = pressed(input.pressed, &[(button::MENU, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)]);
        if input.pressed & button::A != 0 {
            if waiting.is_some_and(|p| (p.at - flight.helo.pos).flat().length() < NEAR_HOOK) {
                self.hook_down = !self.hook_down;
            } else {
                orders.push(Order::Pause);
            }
        }
        self.hook_down &= waiting.is_some();
        (Ask::Sticks(ask, if self.hook_down { 1.0 } else { -1.0 }), orders)
    }

    /// Tilting the phone is the cyclic: it asks for an attitude, and level is let go. The lever is the collective, and
    /// stays where it is put. With the most help it asks for a climb instead, and let go it keeps the height. A thumb
    /// elsewhere turns the nose.
    fn tilt(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let helo = &flight.helo;
        let (turn, _) = round_dead_zone(input.right, 0.1);
        self.look.turn((0.0, 0.0), dt);
        let [x, y] = input.left.map(|v| soften(f64::from(v)));
        let mut ask = self.sticks((x, -y), soften(turn), 0.0, false, flight, dt);
        if self.help != Help::Easy {
            self.lever = self.slider.unwrap_or(self.lever);
            ask.lever = self.lever;
            return self.with_hook(input, flight, ask);
        }
        ask.help = Help::Steady;
        if self.slider.is_some() {
            self.height = None;
        }
        let climb = match self.slider {
            Some(at) => {
                let push = 2.0 * at - 1.0;
                push * if push > 0.0 { CLIMB } else { SINK }
            }
            None if helo.on_ground() => {
                self.found = None;
                ask.lever = 0.0;
                return self.with_hook(input, flight, ask);
            }
            None => {
                let keep = *self.height.get_or_insert(helo.pos.y + helo.vel.y);
                (0.6 * (keep - helo.pos.y)).clamp(-SINK, CLIMB)
            }
        };
        // Rate of climb to collective: how much is missing now, and what has turned out to be needed.
        let missing = climb - helo.vel.y;
        let found = (self.found.unwrap_or(helo.servos.collective) + 0.05 * missing * dt).clamp(0.0, 1.0);
        self.found = Some(found);
        ask.lever = (found + 0.05 * missing).clamp(0.0, 1.0);
        ask.climb = self.slider.map_or(0.0, |_| climb);
        self.with_hook(input, flight, ask)
    }

    /// Where the lever is, 0..1, for whoever draws it.
    pub fn shown_lever(&self) -> f64 {
        self.slider.unwrap_or(if self.help == Help::Easy { 0.5 } else { self.lever })
    }

    fn keyboard(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
        // Arrows point the way to go: up is forward. A key is all or nothing, so with less help it is gentler.
        let strong = if self.help == Help::Easy { 1.0 } else { 0.45 };
        let stick = (pair(key::RIGHT, key::LEFT) * strong, pair(key::DOWN, key::UP) * strong);
        let ask = self.sticks(stick, pair(key::D, key::A) * strong.max(0.6), pair(key::W, key::S), input.keys_pressed & key::SPACE != 0, flight, dt);
        let orders = [
            (key::ESCAPE, Order::Pause),
            (key::R, Order::Restart),
            (key::C, Order::ChangeView),
            (key::T, Order::ChangeHandling),
            (key::P, Order::Timing),
        ];
        (Ask::Sticks(ask, pair(key::G, key::H)), pressed(input.keys_pressed, &orders))
    }

    /// One press keeps the speed, or takes the attitude as the stick's middle when flying with less help.
    fn sticks(&mut self, (roll, pitch): (f64, f64), yaw: f64, climb: f64, keep: bool, flight: &HeloFlight, dt: f64) -> helo::Ask {
        let helo = &flight.helo;
        if self.before != Some(self.help) {
            self.lever = helo.servos.collective;
            self.before = Some(self.help);
        }
        if self.help == Help::Easy {
            self.lever = helo.servos.collective;
            if keep {
                let ahead = helo.vel.dot(helo.att.forward());
                self.cruise = if self.cruise.is_none() && ahead > 6.0 { Some(ahead) } else { None };
            }
            // Pulling back while cruising means stop.
            if pitch > 0.3 {
                self.cruise = None;
            }
        } else {
            self.cruise = None;
            self.lever = (self.lever + climb * 0.30 * dt).clamp(0.0, 1.0);
        }
        helo::Ask { help: self.help, pitch, roll, yaw, lever: self.lever, climb, trim: keep && self.help == Help::Steady, cruise: self.cruise, ..Default::default() }
    }

    fn remote(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let press = input.pressed & (button::CLICK | button::A) != 0;
        // Only movement counts, so the thumb may land anywhere and lift at any time.
        let at = (input.touch[0] as f64, input.touch[1] as f64);
        let moved = match self.thumb {
            Some(was) if input.touching != 0 => (at.0 - was.0, at.1 - was.1),
            _ => (0.0, 0.0),
        };
        self.thumb = (input.touching != 0).then_some(at);
        // The press itself pushes the thumb a little, and a resting thumb creeps. Neither is meant.
        let far = (moved.0 * moved.0 + moved.1 * moved.1).sqrt();
        let meant = if input.buttons & (button::CLICK | button::A) != 0 { 0.0 } else { smoothstep(far / dt.max(DT), 0.05, 0.20) };
        let ticks = (dt / DT).max(1.0);
        let errand = match flight.sortie().job {
            Job::Winch { .. } if flight.pickup.is_some_and(|p| p.stage != Stage::Done) => Errand::Winch,
            _ => Errand::Wheels,
        };
        self.look.turn((0.0, 0.0), dt);
        let slide = Slide { touching: input.touching != 0, x: moved.0 * meant / ticks, y: moved.1 * meant / ticks, press, errand, ..Default::default() };
        (Ask::Thumb(slide), pressed(input.pressed, &[(button::MENU, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)]))
    }

    /// A press lasts one tick; everything else lasts until the next picture.
    pub fn after_first_tick(ask: &mut Ask) {
        match ask {
            Ask::Thumb(slide) => slide.press = false,
            Ask::Sticks(ask, _) => ask.trim = false,
        }
    }
}

/// From the most help to none, and round again.
pub fn next(help: Help) -> Help {
    match help {
        Help::Easy => Help::Steady,
        Help::Steady => Help::None,
        Help::None => Help::Easy,
    }
}
