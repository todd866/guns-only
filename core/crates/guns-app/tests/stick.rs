//! The jet's own controls, through the same door as a player's: across is how fast it rolls, back is how hard it
//! pulls, the lever stays, and letting go changes nothing.

use guns_app::{App, Go, Page, Plain};
use guns_core::units::{to_deg, to_ft, to_kt};
use guns_core::{Device, DeviceInput, key};

const DEVICES: [Device; 3] = [Device::Keyboard, Device::Pad, Device::Touch];

struct Flying {
    app: App,
    device: Device,
    time: f64,
}

impl Flying {
    fn new(device: Device) -> Flying {
        Flying::from(device, b"begun yes")
    }
    fn from(device: Device, saved: &[u8]) -> Flying {
        let mut app = App::new(Box::new(Plain), saved, false);
        app.fly_to(Go::About, &DeviceInput::default());
        let mut f = Flying { app, device, time: 1.0 };
        f.hold(0.5, [0.0; 2], 0.0);
        f
    }
    /// The stick, right and back, and the lever, -1..1. A key is all or nothing.
    fn hold(&mut self, seconds: f64, [right, back]: [f32; 2], power: f32) {
        let mut i = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        match self.device {
            Device::Keyboard => {
                for (on, k) in [(right > 0.0, key::RIGHT), (right < 0.0, key::LEFT), (back > 0.0, key::DOWN), (back < 0.0, key::UP), (power > 0.0, key::W), (power < 0.0, key::S)] {
                    i.keys |= if on { k } else { 0 };
                }
            }
            // Down the glass, and back on the stick, are less than nothing to a shell.
            _ => {
                (i.left, i.touching) = ([right, -back], u32::from(right != 0.0 || back != 0.0));
                i.triggers[usize::from(power > 0.0)] = power.abs();
            }
        }
        for _ in 0..(seconds * 60.0).round() as u32 {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &i);
        }
    }
    fn bank(&self) -> f64 {
        to_deg(self.app.frame().player.att.heading_pitch_bank().2)
    }
    fn climb(&self) -> f64 {
        to_deg(self.app.frame().player.vel.elevation())
    }
}

#[test]
fn across_is_how_fast_it_rolls_and_letting_go_keeps_the_bank() {
    for device in DEVICES {
        let mut rates = Vec::new();
        for x in [0.25, 0.5, 0.75, 1.0] {
            let mut f = Flying::new(device);
            f.hold(1.2, [x, 0.0], 0.0);
            rates.push(to_deg(f.app.frame().player.rates.x));
        }
        println!("{device:?}: roll rate at a quarter, half, three quarters and all of the stick: {:?}", rates.iter().map(|r| r.round()).collect::<Vec<_>>());
        if device != Device::Keyboard {
            assert!(rates.windows(2).all(|w| w[1] > 1.3 * w[0]) && rates[3] > 100.0, "{rates:?}");
        }
        // About sixty degrees, and then hands off for ten seconds.
        let mut f = Flying::new(device);
        while f.bank() < if device == Device::Keyboard { 54.0 } else { 57.0 } {
            f.hold(1.0 / 60.0, [0.6, 0.0], 0.0);
        }
        f.hold(0.5, [0.0; 2], 0.0);
        let (bank, climb, height, way) = (f.bank(), f.climb(), f.app.frame().player.pos.y, f.app.frame().player.vel.heading());
        let (mut most, mut least) = (bank, bank);
        for _ in 0..20 {
            f.hold(0.5, [0.0; 2], 0.0);
            (most, least) = (most.max(f.bank()), least.min(f.bank()));
        }
        let p = &f.app.frame().player;
        println!("{device:?}: hands off at {bank:.0} degrees of bank for ten seconds: bank {least:.0} to {most:.0}, {:.2} G, path {climb:.1} to {:.1} degrees, {:.0} feet lost, turned {:.0} degrees", p.g, f.climb(), to_ft(height - p.pos.y), to_deg(guns_core::math::wrap_pi(p.vel.heading() - way)));
        assert!((57.0..64.0).contains(&bank) && most - least < 6.0, "{device:?} {least} {most}");
        assert!((p.g - 1.0).abs() < 0.15, "{}", p.g);
    }
}

#[test]
fn back_is_how_hard_it_pulls_and_letting_go_keeps_the_path() {
    for device in DEVICES {
        let mut loads = Vec::new();
        for y in [0.25, 0.5, 0.75, 1.0] {
            let mut f = Flying::new(device);
            f.hold(1.3, [0.0, y], 0.0);
            loads.push(f.app.frame().player.g);
        }
        let mut f = Flying::new(device);
        f.hold(1.0, [0.0, -1.0], 0.0);
        println!("{device:?}: G at a quarter, half, three quarters and all of the stick: {:.1?}, and all the way forward {:.1}", loads, f.app.frame().player.g);
        let least = if device == Device::Keyboard { 3.0 } else { 1.15 };
        assert!(loads.iter().all(|g| *g > least) && loads[3] > 4.5 && f.app.frame().player.g < 0.5, "{device:?} {loads:?}");
        let mut f = Flying::new(device);
        f.hold(0.9, [0.0, 0.6], 0.0);
        f.hold(0.6, [0.0; 2], 0.0);
        let climb = f.climb();
        f.hold(5.0, [0.0; 2], 0.0);
        println!("{device:?}: pulled up to {climb:.1} degrees and let go: {:.1} five seconds later, {:.2} G", f.climb(), f.app.frame().player.g);
        assert!(climb > 4.0 && (f.climb() - climb).abs() < 4.0, "{device:?} {climb} {}", f.climb());
    }
}

#[test]
fn a_tap_is_a_little() {
    let mut rolls = Vec::new();
    for seconds in [0.05, 0.1, 0.2, 0.3, 0.6, 1.0] {
        let mut f = Flying::new(Device::Keyboard);
        f.hold(seconds, [1.0, 0.0], 0.0);
        let (then, rate) = (f.bank(), to_deg(f.app.frame().player.rates.x));
        f.hold(0.6, [0.0; 2], 0.0);
        println!("a key held for {seconds} s: rolling at {rate:.0} degrees a second and {then:.1} over when let go, stops at {:.1}", f.bank());
        rolls.push((f.bank(), f.bank() - then));
    }
    assert!((0.8..5.0).contains(&rolls[1].0), "{rolls:?}");
    // It stops within a few degrees.
    assert!(rolls.iter().all(|r| r.1 < 8.0), "{rolls:?}");
}

/// In the open air on keys (and the remote) the engine is at full power by itself and slows while held, brake and all.
/// On a phone (glass lever) and on a pad (F-22 power on triggers, gun on RB, since 25 December 2026) the lever stays where it is put.
#[test]
fn the_engine_is_at_full_power_by_itself_and_slows_while_it_is_told_to() {
    for device in DEVICES.into_iter().filter(|d| !matches!(d, Device::Touch | Device::Pad)) {
        let mut f = Flying::new(device);
        f.hold(3.0, [0.0; 2], 0.0);
        let (full, fast) = (f.app.frame().player.throttle, f.app.frame().player.cas);
        f.hold(4.0, [0.0; 2], -1.0);
        let p = f.app.frame().player;
        println!("{device:?}: {full:.2} by itself at {:.0} knots; held slow for four seconds, {:.2}, brake {:.2}, {:.0} knots", to_kt(fast), p.throttle, p.surfaces.brake, to_kt(p.cas));
        assert!(full > 1.9 && p.throttle < 0.1 && p.surfaces.brake > 0.5 && p.cas < fast - 5.0, "{device:?}");
        f.hold(1.5, [0.0; 2], 0.0);
        let p = f.app.frame().player;
        assert!(p.throttle > 1.9 && p.surfaces.brake < 0.1, "{device:?}: let go, {:.2} and brake {:.2}", p.throttle, p.surfaces.brake);
    }
}

#[test]
fn the_triggers_of_a_pad_move_the_lever_into_burner_and_brake() {
    let mut f = Flying::new(Device::Pad);
    let before = f.app.frame().player.throttle;
    f.hold(2.0, [0.0; 2], 1.0);
    let mil = f.app.frame().player.throttle;
    assert!(mil > before + 0.3 && (mil - 1.0).abs() < 0.05, "RT stops at military detent: before {before:.2}, mil {mil:.2}");
    // Release and squeeze RT again for afterburner; letting go keeps it there.
    f.hold(0.1, [0.0; 2], 0.0);
    f.hold(2.0, [0.0; 2], 1.0);
    let burner = f.app.frame().player.throttle;
    f.hold(3.0, [0.0; 2], 0.0);
    let held = f.app.frame().player.throttle;
    assert!(burner > 1.9 && (held - burner).abs() < 0.02, "burner {burner:.2}, held {held:.2}");
    // Holding LT brings power back down and opens the speed brake.
    f.hold(4.0, [0.0; 2], -1.0);
    let p = f.app.frame().player;
    assert!(p.throttle < 0.05 && p.surfaces.brake > 0.5, "LT throttle {:.2}, brake {:.2}", p.throttle, p.surfaces.brake);
}

#[test]
fn the_lever_of_a_phone_stays_where_it_is_put() {
    let mut f = Flying::new(Device::Touch);
    let before = f.app.frame().player.throttle;
    f.hold(0.8, [0.0; 2], 1.0);
    let (put, speed) = (f.app.frame().player.throttle, f.app.frame().player.cas);
    f.hold(12.0, [0.0; 2], 0.0);
    let p = &f.app.frame().player;
    assert!(put > before + 0.15 && (p.throttle - put).abs() < 0.02 && p.cas > speed + 5.0, "{before:.2}, put {put:.2}, then {:.2}", p.throttle);
}

/// Nobody chose help, so an old record that says it was on says nothing.
#[test]
fn everybody_meets_the_stick_and_may_ask_for_something_easier() {
    let mut f = Flying::from(Device::Pad, b"begun yes\nhelp on");
    f.hold(0.5, [0.8, 0.0], 0.0);
    f.hold(2.0, [0.0; 2], 0.0);
    assert!(f.bank() > 25.0, "{}", f.bank());
    // But in the open air help does not touch the stick, whichever is set: let go and the bank stays (owner, 24 December 2026).
    let mut f = Flying::from(Device::Pad, b"begun yes\nhelp on\nflying easy");
    f.hold(0.5, [0.8, 0.0], 0.0);
    f.hold(3.0, [0.0; 2], 0.0);
    assert!(f.bank() > 25.0, "{}", f.bank());
}

#[test]
fn up_may_be_up_on_everything() {
    for device in DEVICES {
        let mut f = Flying::from(device, b"begun yes\nclimb up");
        f.hold(0.8, [0.0, -1.0], 0.0);
        assert!(f.climb() > 1.0, "{device:?} {}", f.climb());
    }
}

/// A controller that is picked up is the stick at once: nothing to choose, and the lever is where it was.
#[test]
fn a_controller_is_the_stick_as_soon_as_it_is_moved() {
    let mut f = Flying::new(Device::Keyboard);
    f.hold(0.4, [0.0; 2], 1.0);
    let lever = f.app.frame().player.throttle;
    f.device = Device::Pad;
    f.hold(0.5, [1.0, 0.0], 0.0);
    assert!(f.bank() > 25.0 && f.app.page() == Page::Flying, "{}", f.bank());
    assert!((f.app.frame().player.throttle - lever).abs() < 0.02);
    f.hold(1.0, [0.0; 2], 0.0);
    let bank = f.bank();
    f.hold(2.0, [0.0; 2], 0.0);
    assert!((f.bank() - bank).abs() < 2.0);
    f.hold(1.2, [0.0, 1.0], 0.0);
    assert!(f.app.frame().player.g > 6.0);
}

/// Somebody at the keyboard who looks a few times a second and has two fingers. Counts what he presses.
struct Pilot {
    f: Flying,
    keys: u32,
    presses: [u32; 2],
}

impl Pilot {
    fn new() -> Pilot {
        let mut f = Flying::new(Device::Keyboard);
        // Cruising power, on the lever.
        f.hold(0.2, [0.0; 2], 0.0);
        Pilot { f, keys: 0, presses: [0; 2] }
    }
    /// Hold these for so long.
    fn press(&mut self, seconds: f64, keys: u32) {
        for (n, both) in self.presses.iter_mut().zip([key::LEFT | key::RIGHT, key::UP | key::DOWN]) {
            *n += (keys & both & !self.keys).count_ones();
        }
        self.keys = keys;
        for _ in 0..(seconds * 60.0).round().max(1.0) as u32 {
            self.f.time += 1.0 / 60.0;
            self.f.app.advance(self.f.time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        }
    }
    fn heading(&self) -> f64 {
        to_deg(self.f.app.frame().player.vel.heading())
    }
}

#[test]
fn a_level_turn_and_out_on_a_heading() {
    let mut p = Pilot::new();
    // Over to sixty: hold, and let go a little before.
    while p.f.bank() < 53.0 {
        p.press(1.0 / 60.0, key::RIGHT);
    }
    p.press(0.2, 0);
    let (height, start) = (p.f.app.frame().player.pos.y, p.heading());
    let (mut worst, mut most, mut least) = (0.0f64, 0.0f64, 90.0f64);
    // A look twice a second, and as long a tap as it seems to need.
    for _ in 0..20 {
        let (climb, up) = (p.f.climb(), p.f.app.frame().player.pos.y - height);
        let low = -climb - 0.02 * up;
        let long = (0.21 + 0.07 * low).clamp(0.0, 0.4);
        if long > 0.05 { p.press(long, key::DOWN) }
        p.press(0.5 - long, 0);
        worst = worst.max((p.f.app.frame().player.pos.y - height).abs());
        (most, least) = (most.max(p.f.bank()), least.min(p.f.bank()));
    }
    let turned = guns_core::math::wrap_pi((p.heading() - start).to_radians()).to_degrees();
    let level = p.presses;
    println!("level turn: {} taps of an arrow to roll in and {} of DOWN in ten seconds; within {:.0} feet, bank {least:.0} to {most:.0}, turned {turned:.0} degrees", level[0], level[1], to_ft(worst));
    assert!(to_ft(worst) < 200.0 && least > 50.0 && most < 70.0, "{worst} {least} {most}");
    // Out on a heading: keep it level until it is time, and roll the other way.
    let wanted = p.heading() + 25.0;
    let off = |p: &Pilot| guns_core::math::wrap_pi((wanted - p.heading()).to_radians()).to_degrees();
    while off(&p) > 2.0 {
        p.press(0.1, key::DOWN);
        p.press(0.13, 0);
    }
    while p.f.bank() > 6.0 {
        p.press(1.0 / 60.0, key::LEFT);
    }
    p.press(0.4, 0);
    for _ in 0..6 {
        let bank = p.f.bank();
        if bank.abs() > 2.0 { p.press(0.07, if bank > 0.0 { key::LEFT } else { key::RIGHT }) }
        p.press(0.35, 0);
    }
    println!("rolled out {:.1} degrees from the heading, {:.1} of bank, with {} more taps", off(&p), p.f.bank(), p.presses[0] - level[0]);
    assert!(off(&p).abs() < 3.0 && p.f.bank().abs() < 3.0, "{} {}", off(&p), p.f.bank());
}

#[test]
fn an_aileron_roll_and_a_loop() {
    let mut p = Pilot::new();
    // Nose up a little first, as anybody is taught.
    p.press(0.5, key::DOWN);
    p.press(0.3, 0);
    let height = p.f.app.frame().player.pos.y;
    let (mut round, mut was, mut time) = (0.0, p.f.bank(), 0.0);
    while round < 352.0 && time < 10.0 {
        p.press(1.0 / 60.0, key::RIGHT);
        time += 1.0 / 60.0;
        let now = p.f.bank();
        round += guns_core::math::wrap_pi((now - was).to_radians()).to_degrees();
        was = now;
    }
    p.press(0.5, 0);
    let rolled = p.presses;
    println!("aileron roll: {time:.1} s, {} presses, out at {:.0} degrees of bank and {:.0} feet from where it began", rolled[0] + rolled[1], p.f.bank(), to_ft(p.f.app.frame().player.pos.y - height));
    assert!(p.f.bank().abs() < 10.0 && time < 6.0, "{} {time}", p.f.bank());

    let mut p = Pilot::new();
    p.press(1.2, key::W);
    p.press(0.1, 0);
    p.press(3.0, key::W);
    let (from, height, mut top, mut time) = (p.f.app.frame().player.cas, p.f.app.frame().player.pos.y, 0.0f64, 0.0);
    let (mut slow, mut turned, mut was) = (f64::MAX, 0.0, p.f.app.frame().player.vel);
    while turned < 352.0 && time < 60.0 {
        p.press(1.0 / 60.0, key::DOWN | key::W);
        let now = &p.f.app.frame().player;
        time += 1.0 / 60.0;
        turned += now.vel.angle_to(was).to_degrees();
        (was, top, slow) = (now.vel, top.max(now.pos.y - height), slow.min(now.cas));
    }
    p.press(0.5, 0);
    println!("loop: {time:.0} s, {} press of DOWN, from {:.0} knots, {:.0} feet high, {:.0} knots at the slowest, back within {:.0} feet, bank {:.0}, path {:.0}", p.presses[1], to_kt(from), to_ft(top), to_kt(slow), to_ft((p.f.app.frame().player.pos.y - height).abs()), p.f.bank(), p.f.climb());
    assert!(turned >= 352.0 && p.f.app.frame().player.alive && p.f.bank().abs() < 15.0);
}
