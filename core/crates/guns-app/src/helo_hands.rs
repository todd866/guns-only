//! What the controls mean in the helicopter.
//!
//! On a controller and on keys the cyclic goes to the blades, from a middle that the trim moves, with the aircraft's own
//! stabilisation adding no more than a tenth of a control: see `guns_flight::helo::hands`. The lever stays where it is put. On a
//! controller the pedals are the right stick across, where they spring back to the middle they were trimmed to: the layout is in
//! `hands.rs`. A lesson may have some of the controls: see [`HeloHands::holding`].
//!
//! On the Siri Remote held sideways the ring goes that way and letting go stops, and on glass a thumb slides the way to go:
//! there the aircraft is flown for the player, as it always has been.

use crate::hands::{Look, Order, Pad, pressed, round_dead_zone, soften};
use crate::helo::{Ask, HeloFlight};
use crate::remote;
use crate::scene::Push;
use guns_core::math::approach;
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, button, key};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::{self, Help, Holding};

/// A tap this near someone waiting works the hook, metres over the ground.
const NEAR_HOOK: f64 = 15.0;
/// And nearer to them than this a long push does not turn the nose.
const NEAR_TURN: f64 = 45.0;
/// What a tilt of the phone asks of the attitude: the top edge away by all of the stick is the nose down so many degrees, and
/// the right edge down by all of it a bank of so many.
const TILTED_NOSE: f64 = 22.0;
const TILTED_BANK: f64 = 40.0;

/// The attitude a tilt of the phone asks for, nose up and bank right, radians, from the stick it is made into: forward and
/// to the right positive.
fn attitude(forward: f64, right: f64) -> (f64, f64) {
    (-forward * deg(TILTED_NOSE), right * deg(TILTED_BANK))
}
/// The fastest that the lever on the glass asks to go up and down with the most help, m/s.
const CLIMB: f64 = 5.0;
const SINK: f64 = 2.8;
/// The lever on a controller: a share of its travel a second, with the right stick right out.
pub const LEVER: f64 = 0.30;
/// How fast the head turns to look at the boat or the landing spot, degrees a second, and how long a word about the
/// stabilisation stays up.
const TURNING: f64 = 540.0;
const SAID: f64 = 2.5;

/// Keys move a control that stays where it is put. A tap is this much of its travel, and a hold is [`SLOW`] of its travel a
/// second until [`FIRST`] of it has gone by, and then [`FAST`]. Space brings the cyclic and the pedals back to their middle,
/// a share of its travel a second at [`HOME`]; with Shift it moves the middle to where they are.
const TAP: f64 = 0.01;
const SLOW: f64 = 0.15;
const FIRST: f64 = 0.10;
const FAST: f64 = 0.55;
const HOME: f64 = 2.5;

/// Where the keys have the controls: cyclic fore and aft and across, pedals, then the lever; and where Space sends the first
/// three of them. Pulled back, to the right, right pedal and lever up are the positive ways.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub at: [f64; 4],
    pub middle: [f64; 3],
    /// How far each has moved since its key went down, and whether that key is down.
    run: [f64; 4],
    down: [bool; 4],
    /// Returning toward `middle` after Space was pressed.
    returning: [bool; 3],
}

impl Keys {
    /// One picture. `push` is which way each key is held, -1, 0 or 1.
    pub fn step(&mut self, push: [f64; 4], spring: bool, mark: bool, dt: f64) {
        // The middle moves first, so that going back to it is going nowhere.
        if mark {
            self.middle = self.at[..3].try_into().expect("three");
            self.returning = [false; 3];
        } else if spring {
            self.returning = [true; 3];
        }
        for (i, force) in push.into_iter().enumerate() {
            let held = force != 0.0;
            if held && i < 3 {
                self.returning[i] = false;
            }
            if held && !self.down[i] {
                // A tap is felt.
                self.run[i] = 0.0;
                self.moved(i, force.signum() * TAP);
            }
            self.down[i] = held;
            if held {
                let rate = if self.run[i] < FIRST { SLOW } else { FAST };
                self.moved(i, force * rate * dt);
            }
        }
        for i in 0..3 {
            if self.returning[i] {
                self.at[i] = approach(self.at[i], self.middle[i], HOME * dt);
                if (self.at[i] - self.middle[i]).abs() < 1e-9 {
                    self.at[i] = self.middle[i];
                    self.returning[i] = false;
                }
            }
        }
    }

    fn moved(&mut self, i: usize, by: f64) {
        self.run[i] += by.abs();
        self.at[i] = (self.at[i] + by).clamp(if i == 3 { 0.0 } else { -1.0 }, 1.0);
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeloHands {
    pub look: Look,
    /// On a controller and on keys the aircraft's own stabilisation is on ([`Help::Steady`]) or off ([`Help::None`]). On glass it
    /// is the one-thumb law. Whether it is on is kept from flight to flight.
    pub help: Help,
    /// The stabilisation as the pad last switched it, for the settings to keep. `None` until it is switched.
    pub switched: Option<Help>,
    /// A lesson has the stabilisation, on or off: the cross does not switch it.
    pub fixed: bool,
    /// Flown for the player on a controller as well, as on glass: the pilot's seat when two fly a rescue together. The one-thumb
    /// law, until that is made over for two.
    pub eased: bool,
    /// The collective lever, 0..1.
    lever: f64,
    /// The hands have taken the controls from where the aircraft has them: the lever, and on keys in the air the rest too. A
    /// lesson that takes the lever away puts this back.
    picked: bool,
    /// Speed that is kept with the stick let go, m/s, on glass.
    pub cruise: Option<f64>,
    /// A tap on glass has sent the hook down. The winchman brings it up again by himself.
    hook_down: bool,
    /// The phone itself is the stick, and where a finger has the lever at the edge of the glass: see hands.rs.
    pub tilted: bool,
    pub slider: Option<f64>,
    /// Height that is kept with that lever let go, metres above the sea, and the collective that has turned out to hold it.
    height: Option<f64>,
    found: Option<f64>,
    before: Option<Help>,
    /// Seconds that a remote's ring has been held to one side.
    aside: f64,
    pad: Pad,
    keys: Keys,
    /// Which controls the player has: all of them, until a lesson that has the rest says otherwise.
    pub holding: Holding,
    /// The head is turned toward the boat or the landing spot until it is asked to look ahead again, and how far round that is
    /// from the nose, radians: set each tick by whoever knows where the place is.
    glance: bool,
    pub glance_at: Option<f64>,
    /// What was said of the stabilisation as it was switched, and for how long it stays up.
    pub said: Option<(&'static str, f64)>,
}

/// The law a device flies the helicopter with. A controller and keys have the pilot's own; glass and the remote have the
/// one-thumb law, however the old help setting was set.
fn law(device: Device, help: Help, eased: bool) -> Help {
    match device {
        // Flown for the player, as on glass: the sticks only say which way to go.
        Device::Pad | Device::Keyboard | Device::None if eased => Help::Easy,
        Device::Pad => if help == Help::None { Help::None } else { Help::Steady },
        // The stabilisation stays on for keys: nothing on a keyboard switches it.
        Device::Keyboard | Device::None => Help::Steady,
        _ => Help::Easy,
    }
}

impl HeloHands {
    pub fn with(help: Help) -> HeloHands {
        HeloHands { help, holding: Holding::ALL, ..Default::default() }
    }

    /// The pilot's seat of a rescue flown by two: the aircraft is flown for them on a controller too, as it is on glass.
    pub fn eased(help: Help) -> HeloHands {
        HeloHands { help, eased: true, holding: Holding::ALL, ..Default::default() }
    }

    /// The stabilisation as the settings keep it: on unless they say off. A controller reads nothing else into it.
    pub fn kept(help: Help) -> Help {
        if help == Help::None { Help::None } else { Help::Steady }
    }

    /// Which controls the player has, cyclic, lever and pedals: a lesson has the rest, and says so.
    pub fn holds(&mut self, holding: Holding) {
        self.holding = holding;
    }

    /// The hands begin with the controls where the aircraft has them, as a pilot would: the lever, when the player first has it,
    /// and on keys, in the air, the cyclic and the pedals too. On the ground the keys begin from the middle, and the lever down.
    fn take(&mut self, servos: &helo::Sticks, device: Device, on_ground: bool) {
        if !self.holding.lever {
            self.picked = false;
            return;
        }
        if self.picked {
            return;
        }
        self.lever = servos.collective;
        if device != Device::Pad && !on_ground {
            self.keys.at = [servos.pitch, servos.roll, servos.yaw, servos.collective];
            self.keys.middle = [servos.pitch, servos.roll, servos.yaw];
        }
        self.picked = true;
    }

    /// Where the keys would send the cyclic and the pedals.
    pub fn middle(&self) -> [f64; 3] {
        self.keys.middle
    }

    /// The wish until the next picture. `offered` is when a press begins the job again instead of what it does in the air.
    pub fn fly(&mut self, input: &DeviceInput, flight: &HeloFlight, offered: bool, dt: f64) -> (Ask, Vec<Order>) {
        let again = offered && (input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::ENTER != 0);
        if again {
            return (Ask::default(), vec![Order::Again]);
        }
        self.said = self.said.map(|(words, left)| (words, left - dt)).filter(|(_, left)| *left > 0.0);
        let device = Device::from_u32(input.device);
        self.help = law(device, self.help, self.eased);
        if device == Device::Pad || self.help != Help::Easy {
            self.take(&flight.helo.servos, device, flight.helo.on_ground());
        }
        match device {
            Device::Touch if self.tilted => self.tilt(input, flight, dt),
            Device::Touch => self.glass(input, flight, dt),
            Device::Remote => self.remote(input, flight, dt),
            Device::Pad => self.pad(input, dt),
            _ => self.keyboard(input, flight, dt),
        }
    }

    /// What the hands do and no more, for a scene that decides what it means. One thumb is enough: a slide on the remote's pad
    /// or on glass is a stick whose middle is where the thumb came down, and lifting it lets go. On a controller the controls are
    /// where the layout in hands.rs has them: the left stick, the right stick up and down for the lever and across for the
    /// pedals.
    pub fn push(&mut self, input: &DeviceInput, dt: f64) -> (Push, Vec<Order>) {
        let device = Device::from_u32(input.device);
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        let climb = f64::from(input.triggers[1] - input.triggers[0]);
        let (push, look, orders) = match device {
            Device::Remote => {
                let [x, y] = input.left.map(f64::from);
                let climb = f64::from(u8::from(remote::middle(input))) - f64::from(u8::from(remote::slows(input)));
                (Push { right: x, ahead: y, climb, turn: 0.0 }, (0.0, 0.0), vec![(button::MENU, Order::Pause)])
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
                let held = self.pad.helo(input, dt);
                (Push { right: held.across, ahead: held.ahead, climb: held.lever, turn: held.yaw }, held.look, vec![(button::MENU, Order::Pause), (button::R3, Order::ChangeView)])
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

    /// The left stick is the cyclic. The right stick up and down is the lever, which stays where it is put, and across the
    /// pedals, which spring back to where they were trimmed. The left bumper trims: a tap, and where the cyclic and the pedals are
    /// becomes their middle. The right bumper held has the right stick looking round, and leaves the lever and the pedals where
    /// they were. The left trigger holds the wheel brakes. Y looks at the boat or the landing spot, the cross up and down works
    /// the hook, and left on it switches the stabilisation.
    fn pad(&mut self, input: &DeviceInput, dt: f64) -> (Ask, Vec<Order>) {
        let held = self.pad.helo(input, dt);
        if held.pressed & button::LEFT != 0 && !self.fixed && !self.eased {
            self.help = if self.help == Help::None { Help::Steady } else { Help::None };
            self.switched = Some(self.help);
            self.said = Some((if self.help == Help::None { "STABILISATION OFF" } else { "STABILISATION ON: IT ONLY STEADIES THE TURNING" }, SAID));
        }
        if held.pressed & button::Y != 0 {
            self.glance = !self.glance;
        }
        if self.help == Help::Easy {
            if self.eased { self.look.turn(held.look, dt); }
            // Flown for the player: the left stick says which way to go (the stick forward is ahead, which to the law of one thumb
            // is the cyclic forward), the right stick up and down asks to climb, and across turns. Nothing of it stays, and nobody
            // has to trim it.
            let ask = helo::Ask { help: Help::Easy, pitch: -held.ahead, roll: held.across, yaw: held.yaw, climb: held.lever, brakes: held.brakes, ..Default::default() };
            let orders = [(button::MENU, Order::Pause), (button::R3, Order::ChangeView)];
            return (Ask::Sticks(ask, self.winch(&held)), pressed(held.pressed, &orders));
        }
        // The lever is the player's, and the lesson's otherwise: the lesson moves it itself.
        if self.holding.lever {
            self.lever = (self.lever + held.lever * LEVER * dt).clamp(0.0, 1.0);
        }
        let looking = held.held & button::RB != 0;
        if looking {
            self.look.turn(held.look, dt);
        } else if let (true, Some(spot)) = (self.glance, self.glance_at) {
            // Round as far as a head turns, and never so far that the horizon is lost.
            self.look.right = approach(self.look.right, spot.clamp(-deg(165.0), deg(165.0)), deg(TURNING) * dt);
            self.look.up = approach(self.look.up, 0.0, deg(TURNING) * dt);
        } else {
            self.look.turn((0.0, 0.0), dt);
        }
        let ask = self.sticks(-held.ahead, held.across, held.yaw, held.brakes, held.held & button::LB != 0);
        let orders = [
            (button::MENU, Order::Pause),
            (button::R3, Order::ChangeView),
            (button::RIGHT, Order::Timing),
        ];
        (Ask::Sticks(ask, self.winch(&held)), pressed(held.pressed, &orders))
    }

    /// The cross up and down works the hook: down is the bottom of it.
    fn winch(&self, held: &crate::hands::Held) -> f64 {
        f64::from(u8::from(held.held & button::DOWN != 0)) - f64::from(u8::from(held.held & button::UP != 0))
    }

    fn sticks(&self, ahead: f64, across: f64, pedals: f64, brakes: f64, trim: bool) -> helo::Ask {
        helo::Ask {
            help: self.help,
            pitch: if self.holding.cyclic { ahead } else { 0.0 },
            roll: if self.holding.cyclic { across } else { 0.0 },
            yaw: if self.holding.pedals { pedals } else { 0.0 },
            lever: self.lever,
            brakes,
            // The trim is for the controls the player has.
            trim: trim && self.holding.cyclic && self.holding.pedals,
            ..Default::default()
        }
    }

    /// On glass the first thumb slides the way to go and the second turns it, two buttons go up and down, and a tap works the
    /// hook when there is someone to bring up.
    fn glass(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let [x, y] = input.left.map(f64::from);
        let (turn, _) = round_dead_zone(input.right, 0.1);
        let climb = f64::from(input.triggers[1] - input.triggers[0]);
        self.look.turn((0.0, 0.0), dt);
        let ask = self.easy((soften(x), -soften(y)), soften(turn), climb, false, flight);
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

    /// Tilting the phone is the cyclic, and it asks for an attitude: the top edge toward the player is the nose up, so many
    /// degrees, the right edge down a bank. Let go, it is level. A finger on the lever at the edge of the glass has the
    /// collective, which stays where it is put; let go, the height is kept. A thumb elsewhere turns the nose.
    fn tilt(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let helo = &flight.helo;
        let (turn, _) = round_dead_zone(input.right, 0.1);
        self.look.turn((0.0, 0.0), dt);
        let [x, y] = input.left.map(|v| soften(f64::from(v)));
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
                return self.with_hook(input, flight, helo::Ask { help: Help::Steady, attitude: Some(attitude(y, x)), yaw: soften(turn), ..Default::default() });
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
        let ask = helo::Ask { help: Help::Steady, attitude: Some(attitude(y, x)), yaw: soften(turn), lever: (found + 0.05 * missing).clamp(0.0, 1.0), climb: self.slider.map_or(0.0, |_| climb), ..Default::default() };
        self.with_hook(input, flight, ask)
    }

    /// Where the lever is, 0..1, for whoever draws it.
    pub fn shown_lever(&self) -> f64 {
        self.slider.unwrap_or(if self.help == Help::Easy { 0.5 } else { self.lever })
    }

    /// Arrows move a cyclic that stays where it is put, W and S the lever, A and D the pedals. Space brings the cyclic and the
    /// pedals back to their middle; with Shift it moves the middle to where they are. Where the aircraft is flown for the player
    /// the keys only point the way, as they do on glass, and spring back.
    fn keyboard(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
        if self.help == Help::Easy {
            let ask = self.easy((pair(key::RIGHT, key::LEFT), pair(key::DOWN, key::UP)), pair(key::D, key::A), pair(key::W, key::S), input.keys_pressed & key::SPACE != 0, flight);
            let orders = [(key::ESCAPE, Order::Pause), (key::C, Order::ChangeView)];
            return (Ask::Sticks(ask, pair(key::G, key::H)), pressed(input.keys_pressed, &orders));
        }
        // Pulled back, to the right, right pedal and lever up are the positive ways.
        let push = [pair(key::DOWN, key::UP), pair(key::RIGHT, key::LEFT), pair(key::D, key::A), pair(key::W, key::S)];
        let space = input.keys_pressed & key::SPACE != 0;
        let shift = input.keys & key::SHIFT != 0;
        self.keys.step(push, space && !shift, space && shift, dt);
        // A lesson that has a control keeps it: the keys follow the aircraft there so handover never jumps.
        let s = flight.helo.servos;
        if !self.holding.cyclic {
            self.keys.at[..2].copy_from_slice(&[s.pitch, s.roll]);
            self.keys.middle[..2].copy_from_slice(&[s.pitch, s.roll]);
        }
        if !self.holding.pedals {
            self.keys.at[2] = s.yaw;
            self.keys.middle[2] = s.yaw;
        }
        if self.holding.lever {
            self.lever = self.keys.at[3];
        } else {
            self.lever = s.collective;
            self.keys.at[3] = s.collective;
        }
        let at = self.keys.at;
        let ask = helo::Ask { help: Help::Steady, pitch: at[0], roll: at[1], yaw: at[2], lever: self.lever, ..Default::default() };
        let orders = [
            (key::ESCAPE, Order::Pause),
            (key::R, Order::Restart),
            (key::C, Order::ChangeView),
            (key::P, Order::Timing),
        ];
        (Ask::Sticks(ask, pair(key::G, key::H)), pressed(input.keys_pressed, &orders))
    }

    /// The one-thumb law, on glass: the first thumb asks for a way to go and a speed, and letting go is a hover.
    fn easy(&mut self, (roll, pitch): (f64, f64), yaw: f64, climb: f64, keep: bool, flight: &HeloFlight) -> helo::Ask {
        let helo = &flight.helo;
        if self.before != Some(self.help) {
            self.lever = helo.servos.collective;
            self.before = Some(self.help);
        }
        self.lever = helo.servos.collective;
        if keep {
            let ahead = helo.vel.dot(helo.att.forward());
            self.cruise = if self.cruise.is_none() && ahead > 6.0 { Some(ahead) } else { None };
        }
        // Pulling back while cruising means stop.
        if pitch > 0.3 {
            self.cruise = None;
        }
        helo::Ask { help: Help::Easy, pitch, roll, yaw, lever: self.lever, climb, cruise: self.cruise, ..Default::default() }
    }

    /// The ring is the stick, as in the jet, and the two buttons are up and down. There is nothing left to turn with, so a push to
    /// the side that goes on turns the nose after a moment. Over somebody in the water down is the hook.
    fn remote(&mut self, input: &DeviceInput, flight: &HeloFlight, dt: f64) -> (Ask, Vec<Order>) {
        let [x, y] = input.left.map(|v| soften(f64::from(v)));
        self.look.turn((0.0, 0.0), dt);
        let waiting = flight.pickup.filter(|p| p.stage == Stage::Going);
        let away = waiting.map_or(f64::MAX, |p| (p.at - flight.helo.pos).flat().length());
        self.aside = if x.abs() > 0.3 && away > NEAR_TURN { self.aside + dt } else { 0.0 };
        let turn = x * ((self.aside - 0.7) / 0.8).clamp(0.0, 1.0);
        let (up, down) = (remote::middle(input), remote::slows(input));
        let hooks = away < NEAR_HOOK && flight.winchman.is_none();
        self.hook_down = waiting.is_some() && !up && (self.hook_down ^ (hooks && input.pressed & button::PLAY_PAUSE != 0));
        let climb = f64::from(u8::from(up)) - f64::from(u8::from(down && !hooks));
        let ask = self.easy((x, -y), turn, climb, false, flight);
        (Ask::Sticks(ask, if self.hook_down { 1.0 } else { -1.0 }), pressed(input.pressed, &[(button::MENU, Order::Pause)]))
    }

    /// A press lasts one tick; everything else, the trim held included, lasts until the next picture.
    pub fn after_first_tick(ask: &mut Ask) {
        if let Ask::Thumb(slide) = ask {
            slide.press = false;
        }
    }
}

/// From no stabilisation to some, and back, for a pilot who flies the aircraft themselves: the old most-help setting is the
/// stabilisation, to them, so it goes the same way.
pub fn next(help: Help) -> Help {
    if help == Help::None { Help::Steady } else { Help::None }
}

/// On a couch, where each player's own help still has the three settings, round again: the most help, the stabilisation, none.
pub fn again(help: Help) -> Help {
    match help {
        Help::Easy => Help::Steady,
        Help::Steady => Help::None,
        Help::None => Help::Easy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    #[test]
    fn keys_tap_hold_trim_and_return_to_the_mark() {
        let mut keys = Keys::default();
        // A tap moves 1% plus one frame of the slow rate, and stays put when let go.
        keys.step([1.0, 0.0, 0.0, 0.0], false, false, FRAME);
        let tapped = keys.at[0];
        assert!(tapped > TAP && tapped < TAP + 0.005, "{tapped}");
        keys.step([0.0; 4], false, false, FRAME);
        assert_eq!(keys.at[0], tapped, "keys stay where they are put");

        // Holding starts slow for the first tenth, then moves at 55% a second.
        let mut held = Keys::default();
        for _ in 0..45 {
            held.step([1.0, 0.0, 0.0, 0.0], false, false, FRAME);
        }
        let early = held.at[0];
        assert!(early > FIRST && early < 0.20, "past the slower first tenth: {early}");
        for _ in 0..60 {
            held.step([1.0, 0.0, 0.0, 0.0], false, false, FRAME);
        }
        let rate = held.at[0] - early;
        assert!((rate - FAST).abs() < 1e-9, "held rate 0.55/s: {rate}");

        // Shift+Space moves the trim mark to where cyclic and pedals are without moving them.
        held.step([0.0, 0.0, -1.0, 1.0], false, false, FRAME);
        let before = held.at;
        held.step([0.0; 4], false, true, FRAME);
        assert_eq!(held.at, before);
        assert_eq!(held.middle, [before[0], before[1], before[2]]);

        // Move away from the mark, then a single tap of Space brings cyclic and pedals all the way back (lever stays).
        for _ in 0..30 {
            held.step([-1.0, 1.0, 1.0, 1.0], false, false, FRAME);
        }
        let lever = held.at[3];
        assert!((held.at[0] - held.middle[0]).abs() > 0.05);
        held.step([0.0; 4], true, false, FRAME);
        for _ in 0..40 {
            held.step([0.0; 4], false, false, FRAME);
        }
        assert_eq!(held.at[..3], held.middle);
        assert_eq!(held.at[3], lever, "Space leaves the lever alone");
    }
}
