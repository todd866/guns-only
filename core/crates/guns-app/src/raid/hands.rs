//! Controls and one-time teaching lines for the attack helicopter raid.
//!
//! Keeps every existing helicopter flight control intact while adding the gun, rockets,
//! closer look, remote/glass terrain-following height hold (25 m / 8 m duck), and two-seat
//! pilot/gunner split.

use crate::helo::HeloFlight;
use crate::land::Land;
use guns_core::{Device, DeviceInput, button, key};

/// Target height above ground/water on Remote and one-thumb Touch, metres. (judgement)
pub const CRUISE_AGL: f64 = 25.0;
/// Ducked height while Play/Pause or a second finger is held, metres. (judgement)
pub const DUCK_AGL: f64 = 8.0;
/// Press shorter than this on the Remote middle button fires a pair of rockets; longer fires the gun. (judgement)
const TAP_SECONDS: f64 = 0.22;
/// Seconds a one-time control line stays up if not used, and quiet gap between lines.
const LESSON_SHOW: f64 = 6.0;
const LESSON_GAP: f64 = 4.0;

/// What the crew asks of the raid weapons and optics on this frame/tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub gun_down: bool,
    pub rocket_down: bool,
    pub rocket_pressed: bool,
    pub zoom: bool,
    pub duck: bool,
    pub swap_seats: bool,
    /// When Some, overrides the climb stick (-1..1) for Remote/Touch auto-height hold.
    pub auto_climb: Option<f64>,
}

/// Which one-time raid control line is being taught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Gun = 0,
    Rockets = 1,
    Closer = 2,
    Duck = 3,
}

impl Lesson {
    pub const fn bit(self) -> u8 {
        1 << (self as u8)
    }

    /// Cap label and action word — every word is already in `tests/words-read.txt` / `words::KEPT`.
    pub fn line(self, device: Device) -> (&'static str, &'static str) {
        match (self, device) {
            (Lesson::Gun, Device::Pad) => ("RT", "GUN"),
            (Lesson::Gun, Device::Remote) => ("MIDDLE", "HOLD GUN"),
            (Lesson::Gun, Device::Touch) => ("HOLD", "GUN"),
            (Lesson::Gun, _) => ("SPACE", "GUN"),
            (Lesson::Rockets, Device::Pad) => ("RB", "ROCKETS"),
            (Lesson::Rockets, Device::Remote) => ("MIDDLE", "TAP ROCKETS"),
            (Lesson::Rockets, Device::Touch) => ("TAP", "ROCKETS"),
            (Lesson::Rockets, _) => ("X", "ROCKETS"),
            (Lesson::Closer, Device::Pad) => ("LT", "LOOK CLOSER"),
            (Lesson::Closer, _) => ("Z", "LOOK CLOSER"),
            (Lesson::Duck, Device::Remote) => ("PLAY", "DROP LOW"),
            (Lesson::Duck, _) => ("SECOND FINGER", "DROP LOW"),
        }
    }

    pub fn applies(self, device: Device) -> bool {
        match self {
            Lesson::Gun | Lesson::Rockets => true,
            Lesson::Closer => matches!(device, Device::Pad | Device::Keyboard | Device::None),
            Lesson::Duck => matches!(device, Device::Remote | Device::Touch),
        }
    }
}

/// What the raid situation needs right now, so each control is told only when wanted.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    pub foe_in_range: bool,
    pub heavy_ahead: bool,
    pub distant_foe: bool,
    pub lit_by_foe: bool,
}

/// Tracks one-time control hints (persisted in save) and Remote/Touch tap-vs-hold fire timing.
#[derive(Clone, Copy, Debug, Default)]
pub struct RaidHands {
    /// Bitmask of learned [`Lesson`]s, kept in `Career`.
    pub known: u8,
    /// Currently shown lesson and seconds it has been visible.
    pub shown: Option<(Lesson, f64)>,
    wait: f64,
    /// Remote / Touch middle-button hold duration.
    middle_down: bool,
    middle_time: f64,
    /// Whether the helicopter has left the ground (so parked remote aircraft stays parked until nudged).
    airborne: bool,
    /// Previous-frame buttons for clean edge detection when called at 60 Hz.
    rocket_edge: bool,
    swap_edge: bool,
}

impl RaidHands {
    pub fn saved(known: u8) -> Self {
        Self { known: known & 0x0f, ..Default::default() }
    }

    /// Filter raw pilot input before handing it to `HeloHands` so raid weapon keys/buttons
    /// never conflict with existing helicopter bindings (RB look-lock, Space cruise-hold,
    /// Remote middle/play climb/descend).
    pub fn filter_flight(input: &DeviceInput) -> DeviceInput {
        let mut out = *input;
        match Device::from_u32(input.device) {
            Device::Pad => {
                out.buttons &= !button::RB;
                out.pressed &= !button::RB;
                out.triggers = [0.0, 0.0];
            }
            Device::Keyboard | Device::None => {
                out.keys &= !(key::SPACE | key::X | key::Z);
                out.keys_pressed &= !(key::SPACE | key::X | key::Z);
            }
            Device::Remote => {
                // Middle fires and Play/Pause ducks; height is held automatically.
                out.buttons &= !(button::CLICK | button::PLAY_PAUSE);
                out.pressed &= !(button::CLICK | button::PLAY_PAUSE);
            }
            Device::Touch => {
                out.buttons &= !(button::CLICK | button::PLAY_PAUSE | button::SECOND_DOWN | button::SECOND_TAP);
                out.pressed &= !(button::CLICK | button::PLAY_PAUSE | button::SECOND_DOWN | button::SECOND_TAP);
                out.triggers = [0.0, 0.0];
            }
        }
        out
    }

    /// Read single-player or two-player controls and advance one-time lesson state.
    ///
    /// In two-player mode (`gunner.is_some()`): pilot flies & fires rockets; front-seat gunner
    /// fires the gun & holds look-closer. Either player may press Y (pad) to request a seat swap.
    pub fn read(
        &mut self,
        pilot: &DeviceInput,
        gunner: Option<&DeviceInput>,
        flight: &HeloFlight,
        moment: Moment,
        land: &dyn Land,
        dt: f64,
    ) -> Intent {
        let device = Device::from_u32(pilot.device);
        let mut intent = Intent::default();

        if flight.helo.height > 2.5 {
            self.airborne = true;
        } else if flight.helo.standing() && pilot.left[0].abs() < 0.15 && pilot.left[1].abs() < 0.15 {
            self.airborne = false;
        }

        match device {
            Device::Pad => {
                if gunner.is_none() {
                    intent.gun_down = pilot.triggers[1] > 0.25;
                    intent.zoom = pilot.triggers[0] > 0.25;
                }
                let rb = pilot.buttons & button::RB != 0;
                let rb_press = pilot.pressed & button::RB != 0 || (rb && !self.rocket_edge);
                self.rocket_edge = rb;
                intent.rocket_down = rb;
                intent.rocket_pressed = rb_press;
                let y_press = pilot.pressed & button::Y != 0;
                intent.swap_seats = y_press && !self.swap_edge;
                self.swap_edge = pilot.buttons & button::Y != 0;
            }
            Device::Remote => {
                let fire_down = pilot.buttons & button::CLICK != 0;
                let fire_press = pilot.pressed & button::CLICK != 0;
                self.read_one_button(fire_down, fire_press, gunner.is_some(), dt, &mut intent);
                intent.duck = pilot.buttons & button::PLAY_PAUSE != 0;
                let nudged = pilot.left[0].abs() > 0.15 || pilot.left[1].abs() > 0.15;
                if self.airborne || nudged {
                    self.airborne = true;
                    intent.auto_climb = Some(auto_height_climb(flight, land, intent.duck));
                }
            }
            Device::Touch => {
                let fire_down = pilot.buttons & button::CLICK != 0 || pilot.triggers[1] > 0.25;
                let fire_press = pilot.pressed & button::CLICK != 0;
                self.read_one_button(fire_down, fire_press, gunner.is_some(), dt, &mut intent);
                intent.duck = pilot.buttons & (button::SECOND_DOWN | button::PLAY_PAUSE) != 0;
                let nudged = pilot.left[0].abs() > 0.15 || pilot.left[1].abs() > 0.15;
                if self.airborne || nudged {
                    self.airborne = true;
                    intent.auto_climb = Some(auto_height_climb(flight, land, intent.duck));
                }
            }
            _ => {
                // Keyboard / None
                if gunner.is_none() {
                    intent.gun_down = pilot.keys & key::SPACE != 0;
                    intent.zoom = pilot.keys & key::Z != 0;
                }
                let x = pilot.keys & key::X != 0;
                let x_press = pilot.keys_pressed & key::X != 0 || (x && !self.rocket_edge);
                self.rocket_edge = x;
                intent.rocket_down = x;
                intent.rocket_pressed = x_press;
            }
        }

        // Second player in front seat owns the gun and closer look; may also request seat swap with Y.
        if let Some(g) = gunner {
            let g_dev = Device::from_u32(g.device);
            match g_dev {
                Device::Pad => {
                    intent.gun_down = g.triggers[1] > 0.25 || g.buttons & button::RB != 0;
                    intent.zoom = g.triggers[0] > 0.25 || g.buttons & button::LB != 0;
                    if g.pressed & button::Y != 0 {
                        intent.swap_seats = true;
                    }
                }
                Device::Remote => {
                    intent.gun_down = g.buttons & button::CLICK != 0;
                    intent.zoom = g.buttons & button::PLAY_PAUSE != 0;
                }
                _ => {
                    intent.gun_down = g.keys & key::SPACE != 0;
                    intent.zoom = g.keys & key::Z != 0;
                }
            }
        }

        self.watch_lessons(device, intent, moment, dt);
        intent
    }

    fn read_one_button(&mut self, down: bool, pressed: bool, pilot_only_rockets: bool, dt: f64, intent: &mut Intent) {
        if pilot_only_rockets {
            intent.rocket_down = down;
            intent.rocket_pressed = pressed || (down && !self.middle_down);
            self.middle_down = down;
            return;
        }
        if pressed && !down {
            // Completed a sub-frame tap: fire a pair of rockets immediately.
            intent.rocket_pressed = true;
            self.middle_down = false;
            self.middle_time = 0.0;
            return;
        }
        if down {
            if !self.middle_down {
                self.middle_time = 0.0;
            }
            self.middle_time += dt;
            if self.middle_time >= TAP_SECONDS {
                intent.gun_down = true;
            }
        } else if self.middle_down && self.middle_time > 0.0 && self.middle_time < TAP_SECONDS {
            // Released quickly: tap -> one pair of rockets.
            intent.rocket_pressed = true;
            self.middle_time = 0.0;
        }
        self.middle_down = down;
    }

    fn watch_lessons(&mut self, device: Device, intent: Intent, moment: Moment, dt: f64) {
        let used = [
            (Lesson::Gun, intent.gun_down),
            (Lesson::Rockets, intent.rocket_down || intent.rocket_pressed),
            (Lesson::Closer, intent.zoom),
            (Lesson::Duck, intent.duck),
        ];
        for (lesson, did) in used {
            if did {
                self.known |= lesson.bit();
                if self.shown.is_some_and(|(l, _)| l == lesson) {
                    self.shown = None;
                    self.wait = LESSON_GAP;
                }
            }
        }
        if let Some((lesson, age)) = &mut self.shown {
            *age += dt;
            if *age >= LESSON_SHOW {
                self.known |= lesson.bit();
                self.shown = None;
                self.wait = LESSON_GAP;
            }
            return;
        }
        self.wait = (self.wait - dt).max(0.0);
        if self.wait > 0.0 || device == Device::None {
            return;
        }
        let wanted = [
            (Lesson::Duck, moment.lit_by_foe),
            (Lesson::Gun, moment.foe_in_range),
            (Lesson::Rockets, moment.heavy_ahead),
            (Lesson::Closer, moment.distant_foe),
        ];
        for (lesson, needed) in wanted {
            if needed && lesson.applies(device) && (self.known & lesson.bit()) == 0 {
                self.shown = Some((lesson, 0.0));
                break;
            }
        }
    }

    /// Clear transient button states (for pause / restart). Keeps learned bits!
    pub fn rest(&mut self) {
        self.middle_down = false;
        self.middle_time = 0.0;
        self.rocket_edge = false;
        self.swap_edge = false;
    }
}

/// Proportional-derivative climb command (-1..1) that keeps the helicopter at ~25 m over
/// whatever is below (or ~8 m while ducking), looking slightly ahead to climb smoothly over ridges.
pub fn auto_height_climb(flight: &HeloFlight, land: &dyn Land, duck: bool) -> f64 {
    let target_agl = if duck { DUCK_AGL } else { CRUISE_AGL };
    let pos = flight.helo.pos;
    let ahead = flight.helo.vel.flat() * 1.4;
    let ground_here = land.height(pos.x, pos.z);
    let ground_ahead = land.height(pos.x + ahead.x, pos.z + ahead.z);
    let floor = ground_here.max(ground_ahead);
    let want_y = floor + target_agl + guns_flight::helo::STANDS;
    let err = want_y - pos.y;
    (err * 0.14 - flight.helo.vel.y * 0.09).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helo::Sortie;
    use crate::land::Plain;

    #[test]
    fn remote_tap_fires_rockets_hold_fires_gun_and_play_ducks_to_8m() {
        let flight = HeloFlight::new(Sortie::gunship((0.0, 0.0), 0.0, 25.0), &Plain);
        let mut h = RaidHands::default();
        let dt = 1.0 / 60.0;
        // Quick tap (4 frames = 0.067 s) -> releases -> rockets pair, never gun.
        let mut tapped_rockets = false;
        let mut fired_gun = false;
        for f in 0..8 {
            let down = f < 4;
            let input = DeviceInput {
                device: Device::Remote as u32,
                buttons: if down { button::CLICK } else { 0 },
                pressed: if f == 0 { button::CLICK } else { 0 },
                ..Default::default()
            };
            let intent = h.read(&input, None, &flight, Moment::default(), &Plain, dt);
            tapped_rockets |= intent.rocket_pressed;
            fired_gun |= intent.gun_down;
        }
        assert!(tapped_rockets && !fired_gun, "tap fires rockets only");

        // Hold for 0.4 s -> fires gun.
        let mut held_gun = false;
        for f in 0..24 {
            let input = DeviceInput {
                device: Device::Remote as u32,
                buttons: button::CLICK,
                pressed: if f == 0 { button::CLICK } else { 0 },
                ..Default::default()
            };
            let intent = h.read(&input, None, &flight, Moment::default(), &Plain, dt);
            held_gun |= intent.gun_down;
        }
        assert!(held_gun, "hold fires gun");

        // Holding Play/Pause commands descent from 25 m toward 8 m; releasing climbs back up from 8 m.
        let duck_in = DeviceInput { device: Device::Remote as u32, buttons: button::PLAY_PAUSE, ..Default::default() };
        let intent = h.read(&duck_in, None, &flight, Moment::default(), &Plain, dt);
        assert!(intent.duck && intent.auto_climb.unwrap() < -0.5, "ducks down from 25 m");

        let low = HeloFlight::new(Sortie::gunship((0.0, 0.0), 0.0, 8.0), &Plain);
        let release_in = DeviceInput { device: Device::Remote as u32, ..Default::default() };
        let up = h.read(&release_in, None, &low, Moment::default(), &Plain, dt);
        assert!(!up.duck && up.auto_climb.unwrap() > 0.5, "climbs back up to 25 m");
    }

    #[test]
    fn lessons_are_told_once_when_needed_and_remembered() {
        let flight = HeloFlight::new(Sortie::gunship((0.0, 0.0), 0.0, 25.0), &Plain);
        let mut h = RaidHands::default();
        let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        // Nothing needed -> nothing shown.
        h.read(&pad, None, &flight, Moment::default(), &Plain, 0.1);
        assert!(h.shown.is_none());
        // First foe appears -> tells GUN.
        h.read(&pad, None, &flight, Moment { foe_in_range: true, ..Default::default() }, &Plain, 0.1);
        assert_eq!(h.shown.map(|(l, _)| l), Some(Lesson::Gun));
        // Player pulls RT -> lesson clears and is marked known.
        let fire = DeviceInput { triggers: [0.0, 1.0], ..pad };
        h.read(&fire, None, &flight, Moment { foe_in_range: true, ..Default::default() }, &Plain, 0.1);
        assert!(h.shown.is_none());
        assert_ne!(h.known & Lesson::Gun.bit(), 0);
        // Saved & restored -> never told again.
        let mut h2 = RaidHands::saved(h.known);
        h2.read(&pad, None, &flight, Moment { foe_in_range: true, ..Default::default() }, &Plain, 0.1);
        assert!(h2.shown.is_none(), "known lesson is never repeated");
    }
}
