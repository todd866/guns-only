//! What the controls mean in the helicopter.
//!
//! On a controller: the left stick goes where it is pushed, letting go stops, the triggers go up and down,
//! and the right stick looks. With less help the same stick is the cyclic and the triggers move the
//! collective lever, which stays where it is put. On the Siri Remote the thumb drags the place to go to.

use crate::hands::{Look, round_dead_zone, soften};
use crate::helo::{Ask, HeloFlight, Job};
use guns_core::math::smoothstep;
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_flight::helo::{self, Errand, Help, Slide};

/// Things asked for once, by a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orders {
    pub pause: bool,
    pub restart: bool,
    pub change_view: bool,
    /// The help was changed, to this.
    pub help: Option<Help>,
}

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
    before: Option<Help>,
}

impl HeloHands {
    /// The wish until the next picture. The remote's movement is spread over the picture's ticks.
    pub fn fly(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Orders) {
        match Device::from_u32(input.device) {
            Device::Remote => self.remote(input, flight, dt),
            Device::Pad => self.pad(input, flight, dt),
            _ => self.keyboard(input, flight, dt),
        }
    }

    fn pad(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Orders) {
        let pressed = |b: u32| input.pressed & b != 0;
        let (x, y) = round_dead_zone(input.left, 0.14);
        let (turn, look_up) = round_dead_zone(input.right, 0.18);
        let climb = input.triggers[1] as f64 - input.triggers[0] as f64;
        let bumper = (input.buttons & button::RB != 0) as i32 as f64 - (input.buttons & button::LB != 0) as i32 as f64;
        let run = (input.buttons & button::DOWN != 0) as i32 as f64 - (input.buttons & button::UP != 0) as i32 as f64;
        // With the most help the right stick turns the nose as well as tipping the view, as in most games.
        let (yaw, look) = if self.help == Help::Easy { ((turn + bumper).clamp(-1.0, 1.0), (0.0, look_up)) } else { (bumper, (turn, look_up)) };
        self.look.turn(look, dt);
        let ask = self.sticks((soften(x), -soften(y)), yaw, climb, pressed(button::A), flight, dt);
        let orders = Orders { pause: pressed(button::MENU), change_view: pressed(button::R3), help: self.change(pressed(button::LEFT)), restart: false };
        (Ask::Sticks(ask, run), orders)
    }

    fn keyboard(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Orders) {
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        let pressed = |k: u32| input.keys_pressed & k != 0;
        self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
        // Arrows point the way to go: up is forward. A key is all or nothing, so with less help it is gentler.
        let strong = if self.help == Help::Easy { 1.0 } else { 0.45 };
        let stick = (pair(key::RIGHT, key::LEFT) * strong, pair(key::DOWN, key::UP) * strong);
        let ask = self.sticks(stick, pair(key::D, key::A) * strong.max(0.6), pair(key::W, key::S), pressed(key::SPACE), flight, dt);
        let orders = Orders { pause: pressed(key::ESCAPE), change_view: pressed(key::C), restart: pressed(key::R), help: self.change(pressed(key::T)) };
        (Ask::Sticks(ask, pair(key::G, key::H)), orders)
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

    fn change(&mut self, press: bool) -> Option<Help> {
        if !press {
            return None;
        }
        self.help = match self.help {
            Help::Easy => Help::Steady,
            Help::Steady => Help::None,
            Help::None => Help::Easy,
        };
        Some(self.help)
    }

    fn remote(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Orders) {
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
            Job::Winch { .. } if flight.pickup.is_some_and(|p| p.stage != helo::jobs::Stage::Done) => Errand::Winch,
            _ => Errand::Wheels,
        };
        self.look.turn((0.0, 0.0), dt);
        let slide = Slide { touching: input.touching != 0, x: moved.0 * meant / ticks, y: moved.1 * meant / ticks, press, errand, ..Default::default() };
        (Ask::Thumb(slide), Orders { pause: input.pressed & button::MENU != 0, change_view: input.pressed & button::PLAY_PAUSE != 0, ..Default::default() })
    }

    /// A press lasts one tick; everything else lasts until the next picture.
    pub fn after_first_tick(ask: &mut Ask) {
        match ask {
            Ask::Thumb(slide) => slide.press = false,
            Ask::Sticks(ask, _) => ask.trim = false,
        }
    }
}
