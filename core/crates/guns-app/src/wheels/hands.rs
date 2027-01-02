//! One stick or two keys steer. One lever goes: forward is more, back is the brake, and held back from standing still it
//! goes backwards.

use crate::remote;
use guns_core::math::{approach, smoothstep};
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_flight::car::{Car, Pedals};

const STANDS: f64 = 0.6;

#[cfg(test)]
include!("pedal_vectors.rs");

#[test]
fn changing_drivers_clears_overlap_and_towing_keeps_one_lever() {
    let mut hands = Hands::default();
    let pad = DeviceInput { device:Device::Pad as u32, triggers:[0.5,0.5], ..Default::default() };
    hands.read_car(&pad);
    assert_eq!(hands.pedals(10.).brake,0.5);
    hands.read(&pad);
    let tug = hands.pedals(10.);
    assert_eq!((tug.go,tug.brake),(0.,0.));
    hands.read_car(&pad);
    hands.read_car(&DeviceInput { device:Device::Keyboard as u32, keys:key::W, ..Default::default() });
    let keyboard = hands.pedals(10.);
    assert_eq!((keyboard.go,keyboard.brake),(1.,0.));
    hands.back = true;
    hands.read_car(&pad);
    let backing = hands.pedals(-2.);
    assert!(backing.reverse && backing.go == 0. && backing.brake == 0.);
}

// Preserve centre and both stops. Even with full support, the slope
// of the command curve stays between one half and one and a half.
fn stick_curve(turn: f64, support: f64) -> f64 {
    turn + 0.5*support*turn*(1.-turn.abs())
}

/// Only help a driver already steering into a slide. Measure lateral
/// motion in the car frame, so the same input works on a bank or a hill.
pub(crate) fn catch_slide(car: &Car, p: &mut Pedals) {
    if p.handbrake || p.reverse || p.steer == 0. { return; }
    let speed = car.speed();
    let side = car.vel.dot(car.att.right());
    // The steering rack already gives enough lock in a slow hairpin.
    if speed <= 14. || side*p.steer <= 0. { return; }
    // Avoid a step in leverage at the edge of the road or over a crest.
    let loose = car.wheels.iter().map(|w| w.loose*smoothstep(w.load,0.,700.)).fold(1.,f64::min);
    let coast = 1.-smoothstep(p.brake.max(-p.go),0.,0.15);
    let support = loose*coast*smoothstep(speed,14.,18.)*smoothstep(side.abs()/speed,0.12,0.26);
    p.steer = stick_curve(p.steer,support);
}

/// One tick of keyboard steering, shared with the rally driver's prediction.
pub(crate) fn key_steer(wheel: f64, target: f64, speed: f64) -> f64 {
    digital_step(wheel,target,speed,true)
}

fn digital_step(wheel:f64,target:f64,speed:f64,car:bool) -> f64 {
    const RETURN: f64 = 0.11;
    if target == 0. { return approach(wheel, 0., DT / RETURN); }
    let seconds = 0.24 + 0.18 * smoothstep(speed.abs(), 10., 28.);
    if car && target * wheel < 0. {
        // Opposite lock must never unwind more slowly than letting go.
        // Only the time left after centre may build lock the other way.
        let left = DT - wheel.abs() * RETURN;
        if left <= 0. { return approach(wheel, 0., DT / RETURN); }
        return approach(0., target, left / seconds);
    }
    approach(wheel, target, DT / seconds)
}

/// The button can go down and up between two pictures. Keep the edge
/// until a simulation tick, then give a deliberate turn a short pull.
/// A held lever remains entirely manual. The tape records the result.
#[derive(Clone, Copy, Debug, Default)]
struct Tap {
    device: Device,
    pending: bool,
    awaiting_input: bool,
    previous: f64,
    entering: bool,
    left: u8,
    right: bool,
}

impl Tap {
    fn apply(&mut self, p: &mut Pedals, speed: f64, request:f64, car:Option<&Car>) {
        let right = p.steer > 0.;
        let previous = std::mem::replace(&mut self.previous,p.steer);
        // A locked tyre also sets landing while the rim speed differs
        // from road speed. Normal load distinguishes loss of contact.
        let grounded = |c:&Car| c.wheels.iter().all(|w| w.loose>0.5 && w.load>0.);
        if std::mem::take(&mut self.pending) {
            // A simultaneous flick needs time to load the front tyres. Only
            // extend it from straight running on loose ground. Keep all yaw
            // in the tyre model and record the actual brake ticks for ghosts.
            self.entering = previous.abs()<0.08 && request.abs()>=0.42 && (10.0..27.0).contains(&speed)
                && car.is_some_and(|c| grounded(c) && c.vel.dot(c.att.right()).abs()<0.06*speed
                    && c.spin.dot(c.att.up()).abs()<0.18);
            // In a tight gravel hairpin the loaded outer tyre takes
            // longer than eight ticks to wind down against road torque.
            let hairpin = (8.0..14.0).contains(&speed) && p.steer.abs()>0.32
                && request.abs()>0.32 && car.is_some_and(grounded);
            self.left = if self.entering { 26 }
                else if hairpin { 12 }
                else if p.steer.abs() > 0.18 { 8 }
                else if request.abs() >= 0.32 { 14 } else { 0 };
            self.right = right;
        }
        if self.left == 0 { return; }
        if speed <= 6. || p.reverse || p.brake > 0. || p.go < 0. || right != self.right
            || request*p.steer <= 0. || request.abs() < 0.08
            || (p.steer.abs() < 0.08 && request.abs() < 0.32)
            || (self.entering && (request.abs()<0.20 || !car.is_some_and(grounded))) {
            self.left = 0;
            return;
        }
        p.handbrake = true;
        self.left -= 1;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    pub(super) strip_lane: Option<usize>,
    pub(super) kart_help: f64,
    pub(super) kart_steady: f64,
    /// Where the wheel is asked to be. Keys are all or nothing, so they take a moment to get there.
    pub(super) cruise: bool,
    steer: f64,
    wants: f64,
    lever: f64,
    service: f64,
    invite_brake: bool,
    handbrake: bool,
    tap: Tap,
    pub(super) stopping: bool,
    keys: bool,
    car_keys: bool,
    /// Backwards, until it is asked to go forwards.
    pub back: bool,
    /// Seconds that it has stood with the brake on.
    stood: f64,
    /// A remote has no lever, so it goes by itself: see [`Rolls`].
    rolls: Option<Rolls>,
    pub look: [f64; 2],
    /// There is something heavy behind, so the lever is moved with care, whatever it is made of.
    pub gentle: bool,
    foot: f64,
}

/// How fast it goes by itself, m/s: along a street and along a highway. With something heavy behind it is a walk and a brisk one.
const LIKES: [f64; 3] = [11.0, 20.0, 29.0];
const TOWING: [f64; 2] = [1.1, 1.9];
/// Seconds before it sets off, for whoever has only just sat down.
const SITS: f64 = 1.0;

/// Somebody with a ring and two buttons: the middle is faster, and Play/Pause the brake.
#[derive(Clone, Copy, Debug, Default)]
struct Rolls {
    /// Standing because it was stopped, until the middle is pressed.
    stands: bool,
    brakes: bool,
    faster: bool,
    likes: Option<f64>,
    sat: f64,
    /// Nobody has the wheel.
    idle: bool,
}

impl Rolls {
    /// Where the lever would be.
    fn lever(&mut self, speed: f64, back: bool, steers: f64, gentle: bool) -> f64 {
        let all: &[f64] = if gentle { &TOWING } else { &LIKES };
        if self.idle {
            return 0.0;
        }
        self.sat += DT;
        // With something on the hook it waits to be told to go.
        self.stands |= gentle && self.likes.is_none();
        let likes = *self.likes.get_or_insert(all[0]);
        if std::mem::take(&mut self.faster) {
            if self.stands || back {
                (self.stands, self.likes) = (false, Some(all[0]));
            } else {
                self.likes = Some(all.iter().copied().find(|v| *v > likes + 0.5).unwrap_or(all[all.len() - 1]));
            }
            self.sat = SITS;
            return 0.2;
        }
        if self.brakes {
            self.stands |= speed.abs() < 0.3;
            // Let go, it keeps what is left.
            self.likes = Some(speed.max(all[0]));
            return if back { -0.5 } else { -1.0 };
        }
        if back && speed < -0.3 {
            // It has been let go going backwards: stop there.
            return 0.6;
        }
        if self.stands || self.sat < SITS {
            return 0.0;
        }
        let round = if gentle { 0.3 } else { (0.6 * smoothstep(speed, 6.0, 16.0)).max(0.2) };
        ((likes * (1.0 - round * steers.abs()) - speed) * if gentle { 0.8 } else { 0.4 }).clamp(-0.3, 1.0)
    }
}

/// Take up the clutch progressively at low speed. Full service braking
/// overrides throttle even on a controller with digital triggers.
pub(crate) fn balance_pedals(p: &mut Pedals, speed: f64) {
    if p.brake > 0. {
        let coupled = smoothstep(speed, 0.5, 4.);
        let ceiling = 1. - smoothstep(p.brake, 0.6, 1.);
        p.go = (p.go - p.brake * (1. - coupled)).clamp(0., ceiling);
    }
}

impl Hands {
    /// Keep the pedal that stopped an invited driver on the service brake
    /// through the decision, even if the host withdraws. A new press at rest
    /// can still change direction.
    pub(super) fn read_road(&mut self, input: &DeviceInput, invited: bool, speed: f64) {
        self.read_car(input);
        let pedals = match Device::from_u32(input.device) {
            Device::Pad => input.triggers,
            Device::Keyboard => [key::DOWN | key::S, key::UP | key::W].map(|keys| f32::from(u8::from(input.keys & keys != 0))),
            _ => [0.; 2],
        };
        // Play is the remote's only brake, whichever way the car is rolling.
        let brake = if remote::slows(input) && input.device == Device::Remote as u32 { 1. }
            else { pedals[usize::from(self.back)] };
        let power = pedals[usize::from(!self.back)];
        self.invite_brake = super::together::keep_braking(self.invite_brake,invited,speed.abs() >= 0.25,brake > 0.05);
        if self.invite_brake && power <= 0.05 {
            self.lever = 0.;
            self.service = f64::from(brake);
        }
    }

    /// In forward gear, keep both feet independent. Reverse still uses
    /// the original single lever, as do boats and towing.
    pub(crate) fn read_car(&mut self, input: &DeviceInput) {
        let device = Device::from_u32(input.device);
        if self.tap.device != device {
            self.tap = Tap { device, ..Default::default() };
        }
        self.tap.awaiting_input = false;
        self.tap.pending |= match device {
            Device::Pad => input.pressed & (button::A | button::RB) != 0,
            Device::Keyboard => input.keys_pressed & key::SPACE != 0,
            _ => false,
        };
        let [left, right] = input.triggers;
        if Device::from_u32(input.device) == Device::Pad && !self.back && left >= 0.01 && right >= 0.01 {
            self.read_axes(&DeviceInput { triggers: [0., right], ..*input });
            self.service = f64::from(left);
        } else {
            self.read_axes(input);
        }
        self.car_keys = self.keys;
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput) {
        self.tap = Tap::default();
        self.read_axes(input);
    }

    fn read_axes(&mut self, input: &DeviceInput) {
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let dead = |x: f32| f64::from(x.signum() * (x.abs() - 0.10).max(0.0) / 0.90);
        self.service = 0.;
        self.keys = false;
        self.car_keys = false;
        if Device::from_u32(input.device) != Device::Remote {
            self.rolls = None;
        }
        (self.wants, self.lever, self.handbrake) = match Device::from_u32(input.device) {
            Device::Pad => {
                let x = dead(input.left[0]);
                self.look = [dead(input.right[0]), dead(input.right[1])];
                (x * (0.35 + 0.65 * x.abs()), f64::from(input.triggers[1] - input.triggers[0]), input.buttons & (button::A | button::RB) != 0)
            }
            Device::Remote => {
                let rolls = self.rolls.get_or_insert_default();
                (rolls.brakes, rolls.idle) = (remote::slows(input), false);
                rolls.faster |= input.pressed & button::CLICK != 0;
                let x = f64::from(input.left[0]);
                (x * (0.35 + 0.65 * x.abs()), self.lever, false)
            }
            Device::Touch => (dead(input.left[0]), f64::from(input.triggers[1] - input.triggers[0]), false),
            _ => {
                self.keys = true;
                self.look = [pair(key::L, key::J), pair(key::I, key::K)];
                (pair(key::RIGHT | key::D, key::LEFT | key::A), pair(key::UP | key::W, key::DOWN | key::S), input.keys & key::SPACE != 0)
            }
        };
    }

    /// Read-only snapshot `(throttle, steer_request, handbrake)` for active derby mechanics.
    pub(super) fn derby_inputs(&self) -> (f64, f64, bool) {
        (self.lever.max(0.0), self.wants, self.handbrake)
    }

    /// Which way the wheel is asked to turn, -1 to 1.
    pub(super) fn turning(&self) -> f64 {
        self.wants
    }

    /// Somebody wants to go, one way or the other.
    pub fn goes(&self) -> bool {
        self.lever > 0.05 || self.back && self.lever < -0.05
    }

    pub fn rest(&mut self) {
        self.tap = Tap::default();
        self.clear_axes();
    }

    /// Clear the sampled controls before dispatch. A tap lives in physics
    /// ticks, but only while this seat keeps receiving driving input.
    pub(crate) fn begin_frame(&mut self) {
        if self.tap.awaiting_input { self.tap = Tap::default(); }
        self.tap.awaiting_input = true;
        self.clear_axes();
    }

    fn clear_axes(&mut self) {
        self.service = 0.;
        if let Some(rolls) = &mut self.rolls {
            (rolls.brakes, rolls.idle) = (false, true);
        }
        (self.wants, self.lever, self.handbrake) = (0.0, 0.0, false);
    }

    pub(crate) fn apply_tap(&mut self, p: &mut Pedals, speed: f64, cross: Option<f64>, car: Option<&Car>) {
        if self.tap.awaiting_input { self.tap = Tap::default(); return; }
        self.tap.apply(p, speed, cross.unwrap_or(self.wants),car);
    }

    pub(super) fn driving(&mut self, car:&Car, device:Device, which:super::Which) -> Pedals {
        let mut p = self.pedals(car.speed());
        if self.gentle && self.kart_steady!=0. && p.steer.abs()<0.05 { p.steer=self.kart_steady; }
        if self.kart_help != 0. && p.go>0. && !p.reverse { p.go=(p.go*(1.+0.045*self.kart_help)).min(1.); }
        if self.gentle && let Some(lane) = self.strip_lane && p.steer.abs() < 0.05 {
            p.steer = super::strip::steady(car,lane);
        }
        // Free drive smooths the rack. Cancel on the driver's actual
        // countersteer request, even while the rack is still crossing centre.
        if self.cruise && which == super::Which::Rally && self.tap.device == device
            && self.wants*p.steer > 0. && self.wants.abs() >= 0.08 {
            self.apply_tap(&mut p,car.speed(),None,Some(car));
        } else {
            self.tap = Tap::default();
        }
        // The rack can still point into the slide for several ticks after
        // release. Never amplify steering the driver has already cancelled.
        if which == super::Which::Rally && device == Device::Pad && self.wants*p.steer > 0. {
            catch_slide(car,&mut p);
        }
        p
    }

    /// Once for each tick. `speed` is along its nose.
    pub fn pedals(&mut self, speed: f64) -> Pedals {
        let mut p = self.raw_pedals(speed);
        balance_pedals(&mut p, speed);
        // In free drive, finish parking with the foot brake as the car
        // slows to walking pace. Keep rear-only slides at speed and
        // leave the pedals alone while the driver is applying power.
        if self.cruise && p.handbrake && p.go == 0. {
            p.brake = p.brake.max(1. - smoothstep(speed.abs(), 1.5, 3.));
        }
        p
    }

    /// Service pressure while driving forward must not prime reverse.
    /// Releasing just the throttle at rest starts the normal delay.
    pub(crate) fn raw_pedals(&mut self, speed: f64) -> Pedals {
        let brake = self.service;
        if self.stopping {
            // Apply service pressure against either direction of travel.
            // Simulating a held trigger would engage reverse after stopping.
            return Pedals { go: -1., ..Pedals::default() };
        }
        self.steer = if self.keys {
            digital_step(self.steer, self.wants, speed, self.car_keys)
        } else if self.cruise && self.rolls.is_none() {
            // Keep full lock for parking. At speed soften small stick corrections and
            // limit how quickly the driver can throw the wheel from lock to lock.
            let fast = smoothstep(speed.abs(), 8.0, 30.0);
            let target = self.wants * (1.0 - 0.36 * fast * (1.0 - self.wants.abs()));
            let unwinding = target.abs() < self.steer.abs() || target * self.steer < 0.0;
            let seconds = if unwinding { 0.075 } else { 0.065 + 0.10 * fast };
            approach(self.steer, target, DT / seconds)
        } else { self.wants };
        if let Some(rolls) = &mut self.rolls {
            // Update the remote's stop memory, but do not let its automatic
            // lever shift into reverse while the invitation brake is held.
            let lever = rolls.lever(speed, self.back, self.wants, self.gentle);
            self.lever = if brake > 0. { 0. } else { lever };
        }
        self.foot = if self.gentle && self.lever > self.foot.max(0.0) { approach(self.foot.max(0.0), self.lever, DT / 3.0) } else { self.lever };
        let still = speed.abs() < 0.25;
        // A press from standing still is meant. One that has just stopped it may be, and takes a moment longer.
        // With something behind it has to be let go first: whoever is told to stop holds the brake.
        let backs = if self.rolls.is_some() && self.gentle { false } else { self.lever < -0.1 };
        self.stood = if !still || brake > 0. { 0.0 } else if self.lever > -0.1 { STANDS } else if self.gentle { self.stood } else { self.stood + DT };
        if self.lever > 0.1 && speed > -0.5 {
            self.back = false;
        } else if backs && still && self.stood >= STANDS {
            self.back = true;
        }
        // Backwards the lever has changed ends: back is more, and forward is the brake.
        let go = if self.back { -self.lever } else { self.foot };
        Pedals { brake, steer: self.steer, go, reverse: self.back, handbrake: self.handbrake }
    }
}

#[test]
fn withdrawing_an_invitation_cannot_shift_a_held_brake_into_gear() {
    for back in [false,true] {
        let mut hands = Hands { back, cruise: true, ..Default::default() };
        let mut input = DeviceInput { device: Device::Pad as u32, ..Default::default() };
        let brake = usize::from(back);
        input.triggers[brake] = 1.;
        hands.read_road(&input,true,if back { -3. } else { 3. });
        for _ in 0..120 {
            hands.rest();
            hands.read_road(&input,false,0.);
            let p = hands.pedals(0.);
            assert_eq!((p.go,p.brake,p.reverse),(0.,1.,back));
        }
        input.triggers[brake] = 0.;
        hands.read_road(&input,false,0.);
        hands.pedals(0.);
        input.triggers[brake] = 1.;
        hands.read_road(&input,false,0.);
        let p = hands.pedals(0.);
        assert_eq!((p.go,p.brake,p.reverse),(1.,0.,!back));
    }
}

#[test]
fn invited_keyboard_and_remote_brakes_hold_until_a_fresh_press() {
    for back in [false, true] {
        let keys = if back { [key::W, key::UP] } else { [key::S, key::DOWN] };
        for key in keys.into_iter().chain([0]) {
            let mut hands = Hands { back, cruise: true, ..Default::default() };
            let device = if key == 0 { Device::Remote } else { Device::Keyboard };
            let idle = DeviceInput { device: device as u32, ..Default::default() };
            let held = DeviceInput { keys: key, buttons: if key == 0 { button::PLAY_PAUSE } else { 0 }, ..idle };
            hands.read_road(&held, true, if back { -4. } else { 4. });
            for _ in 0..150 {
                hands.read_road(&held, false, 0.);
                let p = hands.pedals(0.);
                assert_eq!((p.go,p.brake,p.reverse), (0.,1.,back));
            }
            hands.read_road(&idle, false, 0.);
            let p = hands.pedals(0.);
            assert_eq!((p.go,p.brake), (0.,0.));
            hands.read_road(&held, false, 0.);
            let p = hands.pedals(0.);
            assert!(p.go > 0. && p.reverse == (key == 0 || !back));
        }
    }
}

#[test]
fn parking_assist_only_finishes_an_unpowered_free_drive_stop() {
    let mut hands = Hands { cruise: true, ..Default::default() };
    let mut pad = DeviceInput { device: Device::Pad as u32, buttons: button::RB, ..Default::default() };
    hands.read_car(&pad);
    for sign in [-1., 1.] {
        assert_eq!(hands.pedals(sign * 8.).brake, 0.);
        assert!((hands.pedals(sign * 2.25).brake - 0.5).abs() < 1e-6);
        for _ in 0..120 {
            let p = hands.pedals(sign * 0.1);
            assert!(p.handbrake && p.brake == 1. && !p.reverse);
        }
    }
    pad.triggers[1] = 0.5;
    hands.read_car(&pad);
    assert_eq!(hands.pedals(1.).brake, 0.);
    hands.rest();
    assert_eq!(hands.pedals(0.), Pedals::default());
    hands.cruise = false;
    pad.triggers[1] = 0.;
    hands.read_car(&pad);
    assert_eq!(hands.pedals(1.).brake, 0.);
}

#[test]
fn changing_from_car_to_helm_restores_slow_reversal() {
    let mut driver = Hands::default();
    let mut keys = DeviceInput { device:Device::Keyboard as u32,keys:key::A,..Default::default() };
    driver.read_car(&keys);
    for _ in 0..60 { driver.pedals(28.); }
    let mut helm = driver;
    keys.keys = key::D;
    driver.read_car(&keys);
    helm.read(&keys);
    for _ in 0..14 { driver.pedals(28.); helm.pedals(28.); }
    assert!(driver.pedals(28.).steer>0.);
    assert!(helm.pedals(28.).steer < -0.65);
}

#[test]
fn only_a_loaded_rally_car_on_gravel_changes_stick_response() {
    use guns_flight::car::makes::RALLY;
    use super::Which;
    for side in [-1.,1.] {
        let mut car = Car::new(&RALLY,[0.;2],0.,0.);
        car.vel = car.att.forward()*20. + car.att.right()*(6.*side);
        for w in &mut car.wheels { w.load=2000.; w.loose=1.; }
        let mut driver = Hands { cruise:true,..Default::default() };
        driver.read_car(&DeviceInput { device:Device::Pad as u32,left:[side as f32*0.5,0.],..Default::default() });
        for _ in 0..50 { driver.pedals(20.); }
        let plain = driver.pedals(20.);
        let caught = driver.driving(&car,Device::Pad,Which::Rally);
        assert!(caught.steer*side > plain.steer*side+0.06);
        assert_eq!(driver.driving(&car,Device::Touch,Which::Rally),plain);
        assert_eq!(driver.driving(&car,Device::Pad,Which::Truck),plain);
        for mut p in [Pedals {steer:-plain.steer,..plain},Pedals {handbrake:true,..plain},
            Pedals {brake:0.25,..plain},Pedals {reverse:true,..plain},Pedals {steer:side,..plain}] {
            let before = p;
            catch_slide(&car,&mut p);
            assert_eq!(p,before);
        }
        for wheel in 0..4 {
            let mut lip=car.clone();
            lip.wheels[wheel].loose=0.;
            assert_eq!(driver.driving(&lip,Device::Pad,Which::Rally),plain);
            lip.wheels[wheel].loose=1.;
            lip.wheels[wheel].load=0.;
            assert_eq!(driver.driving(&lip,Device::Pad,Which::Rally),plain);
        }
    }
}

#[test]
fn gravel_catch_yields_before_the_rack_crosses_centre() {
    use guns_flight::car::makes::RALLY;
    for side in [-1.,1.] {
        let mut car = Car::new(&RALLY,[0.;2],0.,0.);
        car.vel = car.att.forward()*20. + car.att.right()*(6.*side);
        for w in &mut car.wheels { w.load=2000.; w.loose=1.; }
        let pad = |x:f32| DeviceInput { device:Device::Pad as u32,
            left:[side as f32*x,0.], triggers:[0.,0.55], ..Default::default() };
        let mut hands = Hands { cruise:true,..Default::default() };
        hands.read_car(&pad(0.85));
        for _ in 0..40 { hands.pedals(20.); }
        for request in [0.,0.09,-0.85] {
            let mut driver = hands;
            driver.read_car(&pad(request));
            let mut rack = driver;
            for tick in 0..12 {
                let plain = rack.pedals(20.);
                if tick == 0 { assert!(plain.steer*side > 0.3); }
                assert_eq!(driver.driving(&car,Device::Pad,super::Which::Rally),plain);
            }
        }
    }
}

#[test]
fn free_drive_tap_matches_a_manual_pull_on_gravel() {
    use guns_core::{V3, math::wrap_pi, units::to_deg};
    use guns_flight::car::{Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68, soft:0.03, rough:0.010, ..Footing::paved(0.,V3::UP) },1.);
    for side in [-1.,1.] {
        let run = |edge: u32, held: i32| {
            let mut car = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { car.step_on(&Pedals::default(),&road); }
            car.vel = car.att.forward()*17.;
            let mut hands = Hands { cruise:true,..Default::default() };
            let mut ticks = 0;
            let mut arc = 0.;
            for t in 0..360 {
                let (power,stick) = match t {
                    0..30 => (0.3,0.68),
                    30..60 => (0.,0.68),
                    60..120 => (0.74,0.35),
                    120..145 => (0.4,-0.50),
                    _ => (0.5,0.),
                };
                let pad = DeviceInput { device:Device::Pad as u32,left:[stick*side,0.],
                    triggers:[0.,power],buttons:if (30..30+held).contains(&t) { button::A } else { 0 },
                    ..Default::default() };
                if t==30 { hands.read_car(&DeviceInput { pressed:edge,..pad }); }
                hands.read_car(&pad);
                let p = hands.driving(&car,Device::Pad,super::Which::Rally);
                ticks += i32::from(p.handbrake);
                car.step_on(&p,&road);
                if t==119 { arc = to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()))*f64::from(side); }
            }
            println!("free drive {side} button {edge} held {held} lock {ticks} arc {arc:.2}");
            assert_eq!(ticks,if edge==0 {held} else {held.max(8)});
            assert!(to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading())).abs()<1.);
            arc
        };
        let coast = run(0,0);
        let tap = run(button::A,0);
        assert_eq!(tap,run(button::RB,0));
        assert_eq!(tap,run(0,8));
        assert!(tap > coast+4. && tap < run(button::A,12));
    }
}

#[test]
fn free_drive_tap_cancels_before_the_rack_unwinds() {
    use guns_flight::car::makes::RALLY;
    let mut car = Car::new(&RALLY,[0.;2],0.,0.);
    car.vel = car.att.forward()*17.;
    let turn = DeviceInput { device:Device::Pad as u32,left:[0.8,0.],..Default::default() };
    let mut hands = Hands { cruise:true,..Default::default() };
    hands.read_car(&turn);
    for _ in 0..40 { hands.pedals(17.); }
    for stop in 0..6 {
        let mut h = hands;
        h.read_car(&DeviceInput { pressed:button::RB,..turn });
        let drive = |h:&mut Hands| h.driving(&car,Device::Pad,super::Which::Rally);
        assert!(drive(&mut h).handbrake);
        match stop {
            0 => h.rest(),
            1 => h.read_car(&DeviceInput { left:[-0.8,0.],..turn }),
            2 => h.read_car(&DeviceInput { left:[0.;2],..turn }),
            3 => h.read_car(&DeviceInput { device:Device::Keyboard as u32,..turn }),
            4 => h.read_car(&DeviceInput { triggers:[0.7,0.],..turn }),
            _ => assert!(!h.driving(&car,Device::Pad,super::Which::Truck).handbrake),
        }
        assert!(!drive(&mut h).handbrake);
        h.read_car(&turn);
        assert!(!drive(&mut h).handbrake);
    }
}

#[test]
fn free_drive_tap_is_local_to_each_seat() {
    use guns_flight::car::makes::RALLY;
    let mut car = Car::new(&RALLY,[0.;2],0.,0.);
    car.vel = car.att.forward()*17.;
    let mut pair = [Hands { cruise:true,..Default::default() };2];
    let pad = DeviceInput { device:Device::Pad as u32,left:[-0.8,0.],..Default::default() };
    let keys = DeviceInput { device:Device::Keyboard as u32,keys:key::D,..Default::default() };
    for tick in 0..70 {
        pair[0].read_car(&DeviceInput { keys_pressed:if tick==40 { key::SPACE } else { 0 },..keys });
        pair[1].read_car(&DeviceInput { pressed:if tick==45 { button::RB } else { 0 },..pad });
        let a = pair[0].driving(&car,Device::Keyboard,super::Which::Rally);
        let b = pair[1].driving(&car,Device::Pad,super::Which::Rally);
        assert_eq!(a.handbrake,(40..48).contains(&tick));
        assert_eq!(b.handbrake,(45..53).contains(&tick));
    }
}

#[test]
fn simultaneous_gravel_turn_and_tap() {
    use guns_core::{V3, math::wrap_pi, units::to_deg};
    use guns_flight::car::{Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68, soft:0.03, rough:0.010, ..Footing::paved(0.,V3::UP) },1.);
    for speed in [13.,17.,21.,25.] {
        for side in [-1.,1.] {
            let run = |edge:bool, held:i32| {
                let mut car = Car::new(&RALLY,[0.;2],0.,0.);
                for _ in 0..60 { car.step_on(&Pedals::default(),&road); }
                car.vel = car.att.forward()*speed;
                // Spin the wheels up before asking for the turn.
                for _ in 0..60 { car.step_on(&Pedals::default(),&road); }
                let entry=car.speed();
                let mut hands = Hands { cruise:true,..Default::default() };
                let mut ticks = 0;
                let mut peak = 0_f64;
                let mut exit = 0.;
                let mut arc = 0.;
                let slip = |c:&Car| to_deg(wrap_pi(c.att.forward().heading()-c.vel.heading()))*f64::from(side);
                for t in 0..360 {
                    let (power,stick) = match t {
                        0..35 => (0.15,0.72),
                        35..95 => (0.74,0.35),
                        95..120 => (0.4,-0.5),
                        _ => (0.5,0.),
                    };
                    hands.read_car(&DeviceInput { device:Device::Pad as u32,left:[stick*side,0.],triggers:[0.,power],
                        pressed:if edge && t==0 {button::A} else {0},
                        buttons:if t<held {button::A} else {0},..Default::default() });
                    let p = hands.driving(&car,Device::Pad,super::Which::Rally);
                    ticks += i32::from(p.handbrake);
                    car.step_on(&p,&road);
                    peak = peak.max(slip(&car));
                    if t==94 { arc=slip(&car); exit=car.vel.length(); }
                }
                (ticks,peak,arc,slip(&car),exit,entry)
            };
            let coast=run(false,0);
            let tap=run(true,0);
            let manual=run(false,26);
            let brief=run(true,3);
            println!("turn-in {speed} {side} coast {coast:.2?} tap {tap:.2?} pull {manual:.2?} brief {brief:.2?}");
            assert_eq!(tap,manual);
            assert_eq!(brief,manual);
            assert_eq!(tap.0,26);
            let gain=if speed<15. {0.35} else {2.};
            assert!(tap.1>coast.1+gain && tap.2>coast.2+gain && tap.4>coast.4-2.);
            assert!(tap.1<25. && tap.3.abs()<1.);
        }
    }
}

#[test]
fn early_gravel_pull_requires_a_straight_loaded_approach() {
    use guns_flight::car::makes::RALLY;
    let mut car=Car::new(&RALLY,[0.;2],0.,0.);
    car.vel=car.att.forward()*18.;
    for w in &mut car.wheels { w.load=3000.; w.loose=1.; }
    let duration=|c:&Car,stick:f32| {
        let mut hands=Hands {cruise:true,..Default::default()};
        (0..30).filter(|&tick| {
            hands.read_car(&DeviceInput{device:Device::Pad as u32,left:[stick,0.],
                pressed:if tick==0 {button::RB} else {0},..Default::default()});
            hands.driving(c,Device::Pad,super::Which::Rally).handbrake
        }).count()
    };
    assert_eq!(duration(&car,0.),0);
    assert_eq!(duration(&car,0.3),0);
    assert_eq!(duration(&car,0.8),26);
    for i in 0..4 {
        let mut crest=car.clone();
        crest.wheels[i].load=0.;
        assert_eq!(duration(&crest,0.8),14);
        let mut verge=car.clone();
        verge.wheels[i].loose=0.;
        assert_eq!(duration(&verge,0.8),14);
    }
    car.vel+=car.att.right()*3.;
    assert_eq!(duration(&car,0.8),14);
    car.vel=car.att.forward()*31.;
    assert_eq!(duration(&car,0.8),14);
}

#[test]
fn missing_input_cancels_a_tap_even_between_physics_ticks() {
    let turn=DeviceInput{device:Device::Pad as u32,left:[0.8,0.],..Default::default()};
    for missed in [false,true] {
        let mut hands=Hands::default();
        hands.begin_frame();
        hands.read_car(&DeviceInput{pressed:button::A,..turn});
        if missed { hands.begin_frame(); }
        hands.begin_frame();
        hands.read_car(&turn);
        let mut pedals=hands.pedals(17.);
        hands.apply_tap(&mut pedals,17.,None,None);
        assert_eq!(pedals.handbrake,!missed);
    }
}

#[test]
fn gravel_opposite_lock_catches_free_drive_slide() {
    use guns_core::{V3, math::wrap_pi, units::to_deg};
    use guns_flight::car::{Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68, soft:0.03, rough:0.010, ..Footing::paved(0.,V3::UP) },1.);
    for speed in [13.,17.,21.,25.] {
        for side in [-1.,1.] {
            let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { entry.step_on(&Pedals::default(),&road); }
            entry.vel = entry.att.forward()*speed;
            let mut hands = Hands { cruise:true,..Default::default() };
            let pad = |stick:f32,gas| DeviceInput { device:Device::Pad as u32,
                left:[stick*side,0.], triggers:[0.,gas], ..Default::default() };
            let angle = |c:&Car| to_deg(wrap_pi(c.att.forward().heading()-c.vel.heading()))*f64::from(side);
            for tick in 0..120 {
                let input = match tick {
                    0..30 => pad(0.68,0.3),
                    30..60 => pad(0.68,0.),
                    _ => pad(0.35,0.74),
                };
                hands.read_car(&DeviceInput { pressed:if tick==30 {button::A} else {0}, ..input });
                entry.step_on(&hands.driving(&entry,Device::Pad,super::Which::Rally),&road);
            }
            assert!((12.0..18.0).contains(&angle(&entry)));
            for tick in 0..240 {
                hands.read_car(&pad(if tick<24 {-0.50} else {0.},0.45));
                let p = hands.driving(&entry,Device::Pad,super::Which::Rally);
                assert!(!p.handbrake);
                entry.step_on(&p,&road);
                if tick==29 { assert!((7.0..14.0).contains(&angle(&entry))); }
                if tick==59 {
                    let slip = angle(&entry);
                    assert!((-1.6..1.4).contains(&slip), "speed {speed} side {side} slip {slip}");
                }
            }
            assert!(angle(&entry).abs()<0.25 && entry.speed()>speed);
        }
    }
}
