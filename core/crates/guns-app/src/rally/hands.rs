//! What each kind of hand asks of a rally car. A stick, keys and glass are as in the truck, with a handbrake. Triggers that are only on
//! or off will do, and so will a pad with no stick. A television remote has a ring and two buttons: see docs/game/remote.md.

use crate::course::tape::{Held, lever, round};
use crate::wheels;
use guns_core::math::{approach, smoothstep, sq};
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_flight::car::Pedals;

pub const HANDBRAKE: u8 = 1;
const REVERSE: u8 = 2;
/// Put me back on the road.
pub const HELP: u8 = 4;

/// One press of the middle is all of the engine for so long, seconds. Letting go of the ring to press it costs a fifth of one.
pub const FULL: f64 = 4.0;
/// With the brake on and the wheel further over than this, the handbrake comes on too, for those who have no hand for it.
const OVER: f64 = 0.85;
/// Not slower than this, or nobody could stop in a bend, m/s.
const ROLLS: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    pub wheel: wheels::hands::Hands,
    device: Device,
    /// Where a ring or a cross is pressed, or how far a thumb rests from the middle.
    ring: f64,
    cross: bool,
    steer: f64,
    brakes: bool,
    /// Seconds of all of the engine that are left.
    pub full: f64,
    help: bool,
    /// Accumulated throttle request while trying to pull away.
    launch_wait: f64,
    flick: Flick,
}

/// Remote and touch share the service brake with the handbrake.
/// Count physics ticks, not display frames. A held brake can start
/// one flick. Releasing the brake rearms it, unwinding ends it early.
#[derive(Clone, Copy, Debug, Default)]
struct Flick {
    ticks: u8,
    right: bool,
}

include!("flick_limits.rs");

// Automatic yaw in degrees only. Never limit the driver's own look.
pub(super) fn glance(request: f64, manual: bool) -> f64 {
    if manual { 0. } else { request.clamp(-12.,12.) }
}

// Hairpin.lean proves the total lock time stays bounded even when
// the driver slows down and more rotation would otherwise be allowed.
fn advance(ticks: u8, budget: u8, armed: bool, safe: bool) -> u8 {
    if ticks == 0 && !armed { 0 }
    else if safe && ticks < budget.min(FLICK_LIMIT) { ticks + 1 }
    else { FLICK_LIMIT + 1 }
}

impl Flick {
    fn apply(&mut self, p: &mut Pedals, speed: f64, load: f64, driver: bool) {
        if !driver || p.reverse || p.go >= -0.25 {
            self.ticks = 0;
            return;
        }
        let right = p.steer > 0.;
        let armed = p.go < -0.5 && p.steer.abs() > OVER;
        if self.ticks == 0 { self.right = right; }
        // Keep the front brakes on. As the car rotates or the driver
        // countersteers, the rear tyres must start rolling again.
        let safe = speed > ROLLS && speed < 22. && load < 0.85 &&
            p.steer.abs() > 0.70 && right == self.right && p.go < -0.40;
        let budget = (f64::from(FLICK_LIMIT) - (speed-13.).clamp(0.,9.)*2.) as u8;
        self.ticks = advance(self.ticks,budget,armed,safe);
        if (1..=FLICK_LIMIT).contains(&self.ticks) { p.handbrake = true; }
    }
}

/// How far to the right a remote's ring is asked to go, held sideways with the ring under the left thumb. What has been turned for him
/// already comes in the stick.
fn across(input: &DeviceInput) -> f64 {
    const RESTS: f64 = 0.70;
    const MIDDLE: f64 = 0.35;
    if input.left != [0.0; 2] || input.touching > 1 {
        return input.left[0].into();
    }
    let named = |b: u32| f64::from(u8::from(input.buttons & b != 0));
    let pressed = named(button::DOWN) - named(button::UP);
    if pressed != 0.0 || input.touching == 0 {
        return pressed;
    }
    let far = (sq(input.touch[0].into()) + sq(input.touch[1].into())).sqrt();
    if far > MIDDLE { -f64::from(input.touch[1]) / far * RESTS * ((far - MIDDLE) / (1.0 - MIDDLE)).min(1.0) } else { 0.0 }
}

impl Hands {
    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput) {
        let device = Device::from_u32(input.device);
        if self.device != device {
            self.flick = Flick::default();
            self.full = 0.;
            self.launch_wait = 0.;
            self.brakes = false;
        }
        self.device = device;
        self.wheel.look = [0.;2];
        self.wheel.read_car(input);
        self.help |= input.pressed & button::Y != 0 && self.device == Device::Pad || input.keys_pressed & key::T != 0;
        let named = |b: u32| f64::from(u8::from(input.buttons & b != 0));
        self.ring = match self.device {
            Device::Remote => across(input),
            Device::Pad => named(button::RIGHT) - named(button::LEFT),
            _ => 0.0,
        };
        if self.device != Device::Pad || (self.ring == 0. && input.left[0].abs() > 0.1) {
            self.cross = false;
        } else if self.ring != 0. {
            self.cross = true;
        }
        if self.device == Device::Remote {
            self.brakes = input.buttons & button::PLAY_PAUSE != 0;
            if input.pressed & button::CLICK != 0 {
                self.full = FULL;
            }
        }
    }
    pub fn rest(&mut self) {
        self.wheel.rest();
        self.clear_axes();
    }
    pub(super) fn begin_frame(&mut self) {
        self.wheel.begin_frame();
        self.clear_axes();
    }
    fn clear_axes(&mut self) {
        self.wheel.look = [0.;2];
        (self.ring, self.brakes) = (0.0, false);
    }
    /// It goes by itself, and he only says faster and slower.
    pub fn is_paced(&self) -> bool {
        self.device == Device::Remote
    }

    pub(super) fn digital(&self) -> bool {
        self.cross || self.device == Device::Keyboard
    }

    /// Once for each tick. `speed` is along its nose, and `fair` how fast somebody careful would go here.
    pub fn hold(&mut self, speed: f64, fair: f64) -> Held {
        self.under_load(speed, fair, 0.)
    }

    pub(super) fn under_load(&mut self, speed: f64, fair: f64, load: f64) -> Held {
        self.command(speed,fair,load,None)
    }

    pub(super) fn driving(&mut self, car:&guns_flight::car::Car, fair:f64, load:f64) -> Held {
        self.command(car.speed(),fair,load,Some(car))
    }

    fn command(&mut self, speed:f64, fair:f64, load:f64, car:Option<&guns_flight::car::Car>) -> Held {
        let mut p = self.wheel.raw_pedals(speed);
        let digital = self.digital();
        if self.cross {
            // Like keys, the cross must unwind when released rather than
            // snapping to the idle stick in one tick.
            self.steer = wheels::hands::key_steer(self.steer,self.ring,speed);
            p.steer = self.steer;
            if self.steer == 0. && self.ring == 0. { self.cross = false; }
        } else if self.is_paced() {
            let travel = if self.steer * self.ring <= 0. { 0.065 } else { 0.14 };
            self.steer = approach(self.steer, self.ring, DT / travel);
            p.steer = self.steer;
        } else {
            self.steer = p.steer;
        }
        if !self.is_paced() || self.brakes || fair <= speed + 1. || speed >= 3. {
            self.launch_wait = 0.;
        } else if speed < 1. {
            self.launch_wait = (self.launch_wait + DT).min(1.5);
        }
        if self.is_paced() {
            // A long boost must yield to a tightening bend. The pace controller
            // may use the service brake but only the driver can lock the rear.
            // The thumb leaves the ring to press boost. Cancel on the
            // approach to a tight bend even before the driver steers.
            let bend = fair < 20. && speed + 0.6 >= fair;
            self.full = if self.brakes || bend || (speed > fair && p.steer.abs() > 0.35) { 0.0 } else { (self.full - DT).max(0.0) };
            let go = if self.brakes { -1.0 } else if self.full > 0.0 { 1.0 } else { ((fair - speed) * 0.45).clamp(-0.6, 0.85) };
            // Feed power in gently when pulling away on loose hairpins.
            // Leave headroom for steering until the tyres are rolling.
            // If the gentle launch cannot overcome a bank, feed in more
            // throttle until rolling. Taper the extra demand out by 3 m/s.
            let uphill = (self.launch_wait - 0.45).max(0.) * 0.42 * (1. - speed.clamp(0., 3.) / 3.);
            // On a tight bend the remote can be accelerating before
            // the thumb reaches the ring. Preserve hill-start torque,
            // then build speed gently until there is room to open up.
            let tight = (1.-smoothstep(fair,9.,14.))*(1.-smoothstep(speed,4.,6.));
            let launch = (0.32 + (0.075-0.065*tight)*speed.max(0.0) + uphill).min(1.0);
            // Forward speed falls in a slide. Limit positive drive directly
            // so that the pace controller does not chase that lost speed.
            let drive = 1. - 0.80*load;
            p = Pedals { steer: p.steer, go: go.min(launch).min(drive), ..Default::default() };
        }
        let driver = self.device == Device::Touch || (self.is_paced() && self.brakes);
        self.flick.apply(&mut p, speed, load, driver);
        self.wheel.apply_tap(&mut p, speed, self.cross.then_some(self.ring), car);
        // A button cannot feather full throttle as the car slides off
        // the crown. Keep steering grip without adding any brake.
        if digital && !p.reverse && !p.handbrake {
            p.go = p.go.min(1. - 0.80*load);
        }
        wheels::hands::balance_pedals(&mut p, speed);
        // Record the final steering request. Ghosts replay this command
        // directly, including during a change of surface.
        if self.device == Device::Pad && !digital && let Some(car) = car {
            wheels::hands::catch_slide(car,&mut p);
        }
        let switches = if p.handbrake { HANDBRAKE } else { 0 } | if p.reverse { REVERSE } else { 0 } | if std::mem::take(&mut self.help) { HELP } else { 0 };
        Held { levers: [round(p.steer), round(p.go), round(p.brake)], switches }
    }
}

/// What the car gets, his own and the ghost's alike.
pub fn pedals(held: Held) -> Pedals {
    Pedals {
        steer: lever(held.levers[0]), go: lever(held.levers[1]), brake: lever(held.levers[2]).max(0.),
        handbrake: held.switches & HANDBRAKE != 0, reverse: held.switches & REVERSE != 0,
    }
}

/// What the car was given, as a tape keeps it. So a drive that began on the open road can be played again.
pub fn held(p: Pedals) -> Held {
    Held { levers: [round(p.steer), round(p.go), round(p.brake)], switches: if p.handbrake { HANDBRAKE } else { 0 } | if p.reverse { REVERSE } else { 0 } }
}

#[test]
fn cross_unwinds_and_yields_to_the_stick() {
    for (button,side) in [(button::LEFT,-1.),(button::RIGHT,1.)] {
        let mut hands = Hands::default();
        let mut input = DeviceInput { device: Device::Pad as u32, buttons: button,
            triggers: [0.,1.], ..Default::default() };
        input.left[0] = -side as f32 * 0.12; // A drifting stick cannot override a held direction.
        hands.read(&input);
        for _ in 0..48 { hands.hold(18.,20.); }
        let lock = pedals(hands.hold(18.,20.));
        assert!(lock.steer*side > 0.99 && lock.go == 1.);
        input.buttons = 0;
        input.left[0] = 0.;
        hands.read(&input);
        let release = pedals(hands.under_load(18.,20.,1.));
        assert!((0.89..0.96).contains(&(release.steer*side)));
        assert!((0.18..0.22).contains(&release.go));
        let mut unwind = hands;
        for _ in 0..14 { unwind.hold(18.,20.); }
        assert!(!unwind.digital() && pedals(unwind.hold(18.,20.)).steer == 0.);
        input.buttons = button::A;
        hands.read(&input);
        let slide = pedals(hands.under_load(18.,20.,1.));
        assert!(slide.handbrake && slide.go == 1.);
        input.buttons = 0;
        input.triggers = [1.,0.];
        hands.read(&input);
        assert_eq!(pedals(hands.under_load(18.,20.,1.)).go,-1.);
        input.left[0] = -side as f32;
        input.triggers = [0.,1.];
        hands.read(&input);
        let stick = pedals(hands.under_load(18.,20.,1.));
        assert!(!hands.digital() && stick.steer*side < -0.99 && stick.go == 1.);
    }
}

#[test]
fn one_flick_per_press_even_when_the_wheel_or_grip_changes() {
    for side in [-1.,1.] {
        let mut hands = Hands::default();
        let mut press = |steer, brake, speed, load| {
            hands.rest();
            hands.read(&DeviceInput { device: Device::Touch as u32, left: [steer,0.],
                triggers: [brake,0.], ..Default::default() });
            pedals(hands.under_load(speed,16.,load))
        };
        assert!(!press(side,1.,24.,0.).handbrake);
        assert!(!press(side,1.,12.,0.).handbrake);
        assert!(!press(side,0.,12.,0.).handbrake);
        assert!(press(side,1.,12.,0.).handbrake);
        assert!(!press(-side,1.,12.,0.).handbrake);
        assert!(!press(side,1.,12.,0.).handbrake);
        assert!(!press(side,0.,12.,0.).handbrake);
        assert!(press(side,1.,12.,0.).handbrake);
        assert!(!press(side,1.,12.,0.9).handbrake);
        for i in 0..100 {
            let p = press(side,if i%2==0 { 0.47 } else { 0.55 },12.,0.);
            assert!(!p.handbrake && p.go < -0.4);
        }
    }
}

#[test]
fn manual_lock_is_not_timed_and_automatic_pace_cannot_lock_the_rear() {
    for device in [Device::Pad,Device::Keyboard,Device::Remote] {
        let mut hands = Hands::default();
        for _ in 0..90 {
            hands.rest();
            hands.read(&DeviceInput { device: device as u32, left: [1.,0.],
                buttons: if device == Device::Pad { button::A } else { 0 },
                keys: if device == Device::Keyboard { key::SPACE } else { 0 }, ..Default::default() });
            let p = pedals(hands.under_load(15.,9.,1.));
            if device == Device::Remote { assert!(!p.handbrake && p.go < -0.5); }
            else { assert!(p.handbrake); }
        }
    }
}

#[test]
fn both_triggers_survive_the_tape_and_cannot_select_reverse_at_a_stop() {
    use crate::course::tape::{Reel,Tape};
    let mut hands = Hands::default();
    let pad = |triggers| DeviceInput { device: Device::Pad as u32, triggers, ..Default::default() };
    let mut tape = Tape::default();
    let mut frames = Vec::new();
    for (triggers,speed,expected) in [
        ([0.,0.6],17.,[60,0]), ([0.4,0.6],17.,[60,40]), ([0.6,0.6],17.,[60,60]),
        ([0.6,0.],17.,[-60,0]), ([1.,1.],17.,[0,100]), ([1.,0.4],0.,[0,100]), ([1.,1.],0.,[0,100]),
    ] {
        hands.read(&pad(triggers));
        for _ in 0..96 {
            let held = hands.hold(speed,20.);
            assert_eq!(held.levers[1..],expected);
            assert!(!pedals(held).reverse);
            tape.push(held);
            frames.push(pedals(held));
        }
    }
    let replay = Reel::new(Tape::read(&tape.write()).unwrap());
    assert!(replay.map(pedals).eq(frames));
    let mut stopped = hands;
    stopped.read(&pad([1.,0.]));
    for _ in 0..60 {
        let hold = pedals(stopped.hold(0.,20.));
        assert!(hold.go == -1. && !hold.reverse);
    }
    for _ in 0..20 { stopped.hold(0.,20.); }
    assert!(pedals(stopped.hold(0.,20.)).reverse);
    hands.rest();
    assert_eq!(pedals(hands.hold(0.,20.)),Pedals::default());
    hands.read(&pad([1.,0.]));
    for _ in 0..100 { hands.hold(0.,20.); }
    assert!(pedals(hands.hold(0.,20.)).reverse);
    hands.read(&pad([0.4,0.4]));
    let backing = pedals(hands.hold(-4.,20.));
    assert!(backing.reverse && backing.go == 0. && backing.brake == 0.);
}

#[test]
fn a_press_between_pictures_turns_the_car_and_leaves_the_catch_to_the_driver() {
    use guns_core::{V3, math::wrap_pi, units::to_deg};
    use guns_flight::car::{Car, Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68, soft:0.03, rough:0.010, ..Footing::paved(0.,V3::UP) },1.);
    for hand in [-1.,1.] {
        for (edge,held) in [(0,0),(button::A,0),(button::RB,0),(button::A,12)] {
            let mut car = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { car.step_on(&Pedals::default(),&road); }
            car.vel = car.att.forward()*17.;
            let mut hands = Hands::default();
            let mut ticks = 0;
            let mut arc = 0.;
            for t in 0..360 {
                let (power,stick) = match t {
                    0..30 => (0.3,0.645),
                    30..60 => (0.,0.645),
                    60..120 => (0.74,0.327),
                    120..145 => (0.4,-0.476),
                    _ => (0.5,0.),
                };
                let mut pad = DeviceInput { device:Device::Pad as u32, left:[stick*hand,0.],
                    triggers:[0.,power], buttons:if (30..30+held).contains(&t) { edge } else { 0 },
                    ..Default::default() };
                if t == 30 {
                    pad.pressed = edge;
                    hands.read(&pad);
                    pad.pressed = 0;
                }
                if t%3 == 0 { hands.read(&pad); }
                let p = pedals(hands.hold(car.speed(),20.));
                ticks += i32::from(p.handbrake);
                car.step_on(&p,&road);
                if t == 119 { arc = to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()))*f64::from(hand); }
            }
            println!("turn {hand} button {edge} held {held} lock {ticks} arc {arc:.2}");
            assert_eq!(ticks,if edge == 0 { 0 } else { held.max(8) });
            let expected = if edge == 0 { 0.0..9.0 } else if held == 0 { 12.0..18.0 } else { 18.0..23.0 };
            assert!(expected.contains(&arc));
            assert!(to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading())).abs()<1.);
        }
    }
}

#[test]
fn a_tap_cannot_lock_the_rear_after_unwinding_or_changing_hands() {
    let turn = DeviceInput { device:Device::Pad as u32, left:[0.8,0.], ..Default::default() };
    for stop in 0..6 {
        let mut hands = Hands::default();
        hands.read(&DeviceInput { pressed:button::RB, ..turn });
        assert!(pedals(hands.hold(17.,20.)).handbrake);
        match stop {
            0 => hands.rest(),
            1 => hands.read(&DeviceInput { left:[-0.8,0.], ..turn }),
            2 => hands.read(&DeviceInput { left:[0.;2], ..turn }),
            3 => hands.read(&DeviceInput { device:Device::Touch as u32, ..turn }),
            4 => hands.read(&DeviceInput { triggers:[0.7,0.], ..turn }),
            _ => {}
        }
        assert!(!pedals(hands.hold(if stop==5 { 4. } else { 17. },20.)).handbrake);
        hands.read(&turn);
        assert!(!pedals(hands.hold(17.,20.)).handbrake);
    }
}

#[test]
fn a_tap_and_an_equal_pull_deliver_the_same_power_on_digital_controls() {
    for device in [Device::Keyboard,Device::Pad] {
        let turn = if device == Device::Keyboard {
            DeviceInput { device:device as u32, keys:key::D | key::W, ..Default::default() }
        } else {
            DeviceInput { device:device as u32, buttons:button::RIGHT, triggers:[0.,1.], ..Default::default() }
        };
        let mut hands = Hands::default();
        hands.read(&turn);
        for _ in 0..20 { hands.hold(17.,20.); }
        let mut held = hands;
        hands.read(&DeviceInput { keys_pressed:key::SPACE, pressed:button::A, ..turn });
        held.read(&DeviceInput { keys:turn.keys | key::SPACE, buttons:turn.buttons | button::A, ..turn });
        for tick in 0..9 {
            if tick > 0 { hands.read(&turn); }
            if tick == 8 { held.read(&turn); }
            let brief = hands.under_load(17.,20.,1.);
            let long = held.under_load(17.,20.,1.);
            assert_eq!(brief.switches,long.switches);
            assert_eq!(brief.levers,long.levers);
            assert_eq!(pedals(brief).go > 0.9,tick < 8);
        }
    }
}

#[test]
fn digital_countersteer_after_a_gravel_pull() {
    use guns_core::{V3, math::wrap_pi, units::to_deg};
    use guns_flight::car::{Car, Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68, soft:0.03, rough:0.010, ..Footing::paved(0.,V3::UP) },1.);
    for speed in [13.,17.,21.,25.] {
        for side in [-1.,1.] {
            for device in [Device::Pad,Device::Keyboard] {
                let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
                for _ in 0..60 { entry.step_on(&Pedals::default(),&road); }
                entry.vel = entry.att.forward()*speed;
                let input = |turn:f64,pull:bool| {
                    let mut pad = DeviceInput { device:device as u32, ..Default::default() };
                    if device == Device::Keyboard {
                        pad.keys = if turn>0. {key::D} else if turn<0. {key::A} else {0};
                        if pull { pad.keys |= key::SPACE; pad.keys_pressed = key::SPACE; }
                    } else {
                        pad.buttons = if turn>0. {button::RIGHT} else if turn<0. {button::LEFT} else {0};
                        if pull { pad.buttons |= button::A; pad.pressed = button::A; }
                    }
                    pad
                };
                let mut hands = Hands::default();
                for tick in 0..49 {
                    hands.read(&input(side,tick==27));
                    entry.step_on(&pedals(hands.hold(entry.speed(),20.)),&road);
                }
                let angle = |c:&Car| to_deg(wrap_pi(c.att.forward().heading()-c.vel.heading()))*side;
                let trace = |direction:f64| {
                    let mut car = entry.clone();
                    let mut driver = hands;
                    let mut zero = None;
                    let mut sample = [angle(&car);5];
                    for tick in 0..240 {
                        driver.read(&input(if tick<25 {direction} else {0.},false));
                        let p = pedals(driver.hold(car.speed(),20.));
                        if p.steer*side<=0. { zero.get_or_insert(tick+1); }
                        car.step_on(&p,&road);
                        if let Some(i) = [13,29,59,239].iter().position(|&t| t==tick) {
                            sample[i+1] = angle(&car);
                        }
                    }
                    (zero.unwrap(),sample)
                };
                let (release,free) = trace(0.);
                let (cross,catch) = trace(-side);
                println!("{device:?} {speed} {side} centre {release}/{cross} free {free:.2?} catch {catch:.2?}");
                assert_eq!((cross,release),(14,14));
                // Both inputs return at the same rate, then opposite lock
                // must tighten the catch by half a second without a spin.
                assert_eq!(catch[0],free[0]);
                assert!(catch[2]>7. && catch[3]>0. && catch[3]+0.5<free[3]);
                assert!(catch[4].abs()<1.);
            }
        }
    }
}

#[test]
fn stick_catches_a_gravel_slide_and_replays_the_same_arc() {
    use crate::course::tape::{Tape, Reel};
    use guns_core::{V3, math::wrap_pi, units::to_deg};
    use guns_flight::car::{Car, Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68,soft:0.03,rough:0.010,..Footing::paved(0.,V3::UP) },1.);
    for speed in [13.,17.,21.,25.] {
        for hand in [-1.,1.] {
            let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { entry.step_on(&Pedals::default(),&road); }
            entry.vel = entry.att.forward()*speed;
            let mut hands = Hands::default();
            let pad = |stick:f32,gas,pull| DeviceInput {
                device:Device::Pad as u32, left:[stick*hand,0.],triggers:[0.,gas],
                pressed:if pull { button::A } else { 0 },..Default::default()
            };
            for t in 0..120 {
                let (x,gas) = match t { 0..30 => (0.645,0.3),30..60 => (0.645,0.),_ => (0.327,0.74) };
                hands.read(&pad(x,gas,t==30));
                entry.step_on(&pedals(hands.driving(&entry,20.,0.)),&road);
            }
            let angle = |c:&Car| to_deg(wrap_pi(c.att.forward().heading()-c.vel.heading()))*f64::from(hand);
            let exit = |active:bool| {
                let mut car = entry.clone();
                let mut driver = hands;
                let mut tape = Tape::default();
                let mut trace = [angle(&car),0.,0.,0.,0.];
                for t in 0..240 {
                    driver.read(&pad(if t<24 {-0.5} else {0.},0.45,false));
                    let held = if active { driver.driving(&car,20.,0.) } else { driver.hold(car.speed(),20.) };
                    tape.push(held);
                    if t==0 { trace[1] = pedals(held).steer.abs(); }
                    car.step_on(&pedals(held),&road);
                    if t==29 { trace[2]=angle(&car); }
                    if t==59 { trace[3]=angle(&car); }
                    if t==239 { trace[4]=angle(&car); }
                }
                let mut ghost = entry.clone();
                for held in Reel::new(Tape::read(&tape.write()).unwrap()) {
                    ghost.step_on(&pedals(held),&road);
                }
                assert_eq!(car,ghost);
                trace
            };
            let old = exit(false);
            let new = exit(true);
            println!("stick catch {speed} {hand} old {old:.3?} new {new:.3?}");
            assert_eq!(old[0],new[0]);
            assert!(new[4].abs()<0.4 && new[3]>-2.);
            if speed >= 21. {
                assert!(new[1] > old[1]+0.06 && new[3].abs()+0.75<old[3].abs());
            } else if speed == 13. {
                assert_eq!(old,new,"retain the ordinary hairpin response");
            }
        }
    }
}

#[test]
fn digital_turn_in_tap_releases_on_command_even_before_the_rack_unwinds() {
    for side in [-1,1] {
        for keyboard in [true,false] {
            let turn = |direction:i32| {
                if keyboard {
                    DeviceInput { device:Device::Keyboard as u32, keys:match direction {
                        -1=>key::A,1=>key::D,_=>0 },..Default::default() }
                } else {
                    DeviceInput { device:Device::Pad as u32, buttons:match direction {
                        -1=>button::LEFT,1=>button::RIGHT,_=>0 },..Default::default() }
                }
            };
            let mut hands=Hands::default();
            hands.read(&DeviceInput{pressed:button::RB,keys_pressed:key::SPACE,..turn(side)});
            for t in 0..16 {
                if t==5 {
                    for stop in [0,-side] {
                        let mut cancel=hands;
                        cancel.read(&turn(stop));
                        assert!(!pedals(cancel.hold(25.,20.)).handbrake);
                        cancel.read(&turn(side));
                        assert!(!pedals(cancel.hold(25.,20.)).handbrake);
                    }
                }
                let held=hands.hold(25.,20.);
                assert_eq!(pedals(held).handbrake,t<14);
                hands.read(&turn(side));
            }
        }
    }
}

#[test]
fn gravel_turn_in_tape_matches_a_manual_pull_and_yields_at_the_verge() {
    use guns_core::V3;
    use guns_flight::car::{Car, Footing, makes::RALLY};
    let road = |_,_| (Footing { grip:0.68, soft:0.03, rough:0.010, ..Footing::paved(0.,V3::UP) },1.);
    for side in [-1.,1.] {
        let mut car=Car::new(&RALLY,[0.;2],0.,0.);
        for _ in 0..60 { car.step_on(&Pedals::default(),&road); }
        car.vel=car.att.forward()*17.;
        let mut replay=car.clone();
        let mut tap=Hands::default();
        let mut manual=tap;
        let turn=DeviceInput { device:Device::Pad as u32,left:[0.72*side,0.],..Default::default() };
        for t in 0..180 {
            let pad=if t<35 {turn} else {DeviceInput {left:[0.;2],..turn}};
            tap.read(&DeviceInput{pressed:if t==0 {button::A} else {0},..pad});
            manual.read(&DeviceInput{buttons:if t<26 {button::A} else {0},..pad});
            let a=tap.driving(&car,20.,0.);
            let b=manual.driving(&replay,20.,0.);
            assert_eq!((a.switches,a.levers),(b.switches,b.levers));
            assert_eq!(pedals(a).handbrake,t<26);
            if t==4 {
                for wheel in 0..4 {
                    let mut verge=car.clone();
                    verge.wheels[wheel].loose=0.;
                    let mut exit=tap;
                    assert!(!pedals(exit.driving(&verge,20.,0.)).handbrake);
                    assert!(!pedals(exit.driving(&car,20.,0.)).handbrake);
                }
            }
            car.step_on(&pedals(a),&road);
            replay.step_on(&pedals(b),&road);
        }
        assert_eq!(car.pos,replay.pos);
    }
}
