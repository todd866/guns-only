//! Deterministic scripted guest player for tests and automated stills:
//! plays with strictly ONE stick and ONE button on Pad, Keyboard, Remote, or Touch.

use crate::home::Home;
use crate::home::fishing::Phase as FishPhase;
use guns_core::math::{atan2, sin_cos, wrap_pi};
use guns_core::{Device, DeviceInput, V3, button, key};

/// Encode one stick (`[-1..1, -1..1]`) and one button (`down`, `pressed`) into a `DeviceInput`
/// for any supported controller!
pub fn one_stick_input(device: Device, stick: [f64; 2], down: bool, pressed: bool) -> DeviceInput {
    let mut input = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let sx = stick[0].clamp(-1.0, 1.0) as f32;
    let sy = stick[1].clamp(-1.0, 1.0) as f32;
    match device {
        Device::Pad => {
            input.left = [sx, sy];
            if down {
                input.buttons |= button::A;
            }
            if pressed {
                input.pressed |= button::A;
            }
        }
        Device::Remote => {
            input.left = [sx, sy];
            if down {
                input.buttons |= button::CLICK;
            }
            if pressed {
                input.pressed |= button::CLICK;
            }
        }
        Device::Touch => {
            input.left = [sx, sy];
            if down {
                input.buttons |= button::A;
            }
            if pressed {
                input.pressed |= button::A;
            }
        }
        _ => {
            if sx > 0.25 {
                input.keys |= key::D;
            } else if sx < -0.25 {
                input.keys |= key::A;
            }
            if sy > 0.25 {
                input.keys |= key::W;
            } else if sy < -0.25 {
                input.keys |= key::S;
            }
            if down {
                input.keys |= key::SPACE;
            }
            if pressed {
                input.keys_pressed |= key::SPACE;
            }
        }
    }
    input
}

/// Scripted one-stick, one-button angler that casts, hooks on bite, and reels smoothly to land a fish!
pub fn fish_input(home: &Home, device: Device) -> DeviceInput {
    let f = &home.fishing;
    match f.phase {
        FishPhase::Idle => one_stick_input(device, [0.0, 0.0], true, true),
        FishPhase::Aiming => {
            let press = f.phase_time > 0.15;
            one_stick_input(device, [0.0, 0.0], press, press)
        }
        FishPhase::Charging => {
            let hold = f.charge < 0.72;
            one_stick_input(device, [0.0, 0.0], hold, false)
        }
        FishPhase::Casting => one_stick_input(device, [0.0, 0.0], false, false),
        FishPhase::Waiting => {
            // Gently twitch stick to attract a fish!
            let twitch = if ((f.time * 2.0) as i32) % 2 == 0 { 0.4 } else { -0.4 };
            one_stick_input(device, [twitch, 0.0], false, false)
        }
        FishPhase::Biting => one_stick_input(device, [0.0, 0.0], true, true),
        FishPhase::Reeling => {
            // Gently ease off button only if tension gets very high, and steer stick smoothly with fish run.
            let reel = f.tension < 0.84;
            let steer = (-f.fish_pull).clamp(-1.0, 1.0);
            one_stick_input(device, [steer, 0.0], reel, false)
        }
        FishPhase::Landed => {
            let cont = f.phase_time > 0.5;
            one_stick_input(device, [0.0, 0.0], cont, cont)
        }
    }
}

/// Scripted one-stick steering for walking toward a world target on foot.
pub fn walk_toward(home: &Home, target: V3, device: Device) -> DeviceInput {
    let d = target - home.person.pos;
    let dist = d.flat().length();
    if dist < 0.35 {
        return one_stick_input(device, [0.0, 0.0], false, false);
    }
    let want = atan2(d.x, d.z);
    if device == Device::Pad || device == Device::Touch {
        let rel = wrap_pi(want - home.cam_yaw);
        let (s, c) = sin_cos(rel);
        one_stick_input(device, [s, c], false, false)
    } else {
        let err = wrap_pi(want - home.cam_yaw);
        let turn = (err * 2.5).clamp(-1.0, 1.0);
        let fwd = if err.abs() < 0.65 { 1.0 } else { 0.2 };
        one_stick_input(device, [turn, fwd], false, false)
    }
}

/// Scripted road-following steering for driving the pickup truck toward a target waypoint.
pub fn drive_toward(home: &Home, target: [f64; 2], stop_dist: f64) -> DeviceInput {
    let pos = home.truck.car.pos;
    let dx = target[0] - pos.x;
    let dz = target[1] - pos.z;
    let dist = (dx * dx + dz * dz).sqrt();
    let speed = home.truck.car.speed();
    let heading = home.truck.car.att.forward().heading();
    let err = wrap_pi(atan2(dx, dz) - heading);
    let steer = (err * 1.4).clamp(-1.0, 1.0) as f32;
    let want_speed = if dist < stop_dist {
        0.0
    } else if dist < 24.0 {
        4.5
    } else if err.abs() > 0.45 {
        5.5
    } else {
        11.0
    };
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    input.left[0] = steer;
    if speed < want_speed {
        input.triggers[1] = ((want_speed - speed) / 5.0).clamp(0.15, 0.75) as f32;
    } else if speed > want_speed + 0.6 {
        input.triggers[0] = ((speed - want_speed) / 4.0).clamp(0.2, 0.9) as f32;
    }
    input
}
