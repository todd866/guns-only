//! Pure controller-to-[`Input`] mappers for a zero-gravity pod: 3D-shooter dual-stick pad and touch glass (left stick/thumb
//! moves & stops when let go, right stick/thumb looks with up-is-up, right trigger fires, A up, B down, LB/RB roll),
//! sideways television remote (constant speed, up-is-up ring, nearest-wall roll and gentle wall avoidance), and keyboard.

use crate::mine::ship::Input;
use crate::mine::table::{hands as n, ship as sn};
use guns_core::math::atan2;
use guns_core::{Device, DeviceInput, V3, button, key};

/// Tool actions emitted by buttons/keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    pub fire: bool,
    pub switch_tool: bool,
    pub decoy: bool,
    pub pause: bool,
}

fn stick([x, y]: [f32; 2], dead: f64) -> [f64; 2] {
    let (x, y) = (f64::from(x), f64::from(y));
    let long = (x * x + y * y).sqrt();
    if long <= dead {
        return [0.0; 2];
    }
    let by = ((long.min(1.0) - dead) / (1.0 - dead)) / long;
    [x * by, y * by]
}

fn expo_stick(raw: [f32; 2], dead: f64) -> [f64; 2] {
    let s = stick(raw, dead);
    let m = (s[0] * s[0] + s[1] * s[1]).sqrt();
    if m <= 0.0 {
        return [0.0; 2];
    }
    let scale = (1.0 - n::LOOK_EXPO) + n::LOOK_EXPO * m * m;
    [s[0] * scale, s[1] * scale]
}

/// Pure roll command that gently aligns the pod's underside toward whichever wall normal (`wall_out` points from wall
/// into open space) is nearest, never toward a fixed world "up".
pub fn roll_to_wall(att: guns_core::Quat, wall_out: V3) -> f64 {
    let fwd = att.forward();
    let want = wall_out.reject(fwd);
    if want.length_sq() < 1e-6 {
        return 0.0;
    }
    let up = att.up();
    let by = atan2(up.cross(want).dot(fwd), up.dot(want));
    -(by * 1.5).clamp(-1.0, 1.0) * n::SETTLE_ROLL / sn::ROLL
}

/// Map a [`DeviceInput`] into a pod [`Input`] and discrete [`Actions`].
///
/// Sign convention (proven by `tests/stick.rs` and `remote.rs`): `stick[1] > 0` is UP / forward, `stick[1] < 0` is DOWN /
/// back; in [`crate::mine::ship::Ship`], `pitch > 0` raises the nose (looks up). Every non-aircraft controller uses
/// up-is-up (`pitch = +look[1]`).
pub fn read(input: &DeviceInput, att: guns_core::Quat, wall_out: V3, wall_gap: f64) -> (Input, Actions) {
    read_with_sensitivity(input, att, wall_out, wall_gap, 1.0)
}

/// Map a [`DeviceInput`] into a pod [`Input`] and discrete [`Actions`] with an expo look curve and sensitivity scale.
pub fn read_with_sensitivity(
    input: &DeviceInput,
    att: guns_core::Quat,
    wall_out: V3,
    wall_gap: f64,
    look_scale: f64,
) -> (Input, Actions) {
    let held = |b: u32| input.buttons & b != 0;
    let pressed = |b: u32| input.pressed & b != 0;
    let down = |k: u32| input.keys & k != 0;
    let kpress = |k: u32| input.keys_pressed & k != 0;
    let hf = |b: u32| f64::from(u8::from(held(b)));
    let df = |k: u32| f64::from(u8::from(down(k)));
    let look_scale = look_scale.clamp(0.5, 1.6);

    let pause = pressed(button::MENU) || kpress(key::ESCAPE);
    match Device::from_u32(input.device) {
        Device::Pad => {
            let go = stick(input.left, n::DEAD);
            let look = expo_stick(input.right, n::DEAD);
            let fire = input.triggers[1] > 0.5;
            let wish = Input {
                thrust: 0.0,
                brake: f64::from(input.triggers[0]).clamp(0.0, 1.0),
                ahead: go[1],
                direct: true,
                right: go[0],
                up: hf(button::A) - hf(button::B),
                pitch: look[1] * look_scale,
                yaw: look[0] * look_scale,
                roll: hf(button::RB) - hf(button::LB),
                fire,
                change: pressed(button::Y),
                bend: 0.0,
            };
            let act = Actions { fire, switch_tool: pressed(button::Y), decoy: pressed(button::X), pause };
            (wish, act)
        }
        Device::Touch => {
            let go = stick([ (input.left[0] * 1.25).clamp(-1.0, 1.0), (input.left[1] * 1.25).clamp(-1.0, 1.0) ], n::DEAD);
            let look = expo_stick([ (input.right[0] * 1.25).clamp(-1.0, 1.0), (input.right[1] * 1.25).clamp(-1.0, 1.0) ], n::DEAD);
            let fire = input.triggers[1] > 0.5 || held(button::A);
            let wish = Input {
                thrust: 0.0,
                brake: f64::from(input.triggers[0]).clamp(0.0, 1.0),
                ahead: go[1],
                direct: true,
                right: go[0],
                up: 0.0,
                pitch: look[1] * look_scale,
                yaw: look[0] * look_scale,
                roll: 0.0,
                fire,
                change: pressed(button::Y),
                bend: 0.0,
            };
            let act = Actions { fire, switch_tool: pressed(button::Y), decoy: pressed(button::X), pause };
            (wish, act)
        }
        Device::Remote => {
            let look = expo_stick(input.left, 0.0);
            let fire = held(button::A) || held(button::CLICK);
            let mut avoid_r = 0.0;
            let mut avoid_u = 0.0;
            if wall_gap < n::NEAR_WALL {
                let strength = ((n::NEAR_WALL - wall_gap) / (n::NEAR_WALL - n::OFF_WALL)).clamp(0.0, 1.0);
                let local = att.unrotate(wall_out);
                avoid_r = local.x * strength;
                avoid_u = local.y * strength;
            }
            let wish = Input {
                thrust: n::REMOTE_SPEED / sn::AHEAD,
                brake: hf(button::PLAY_PAUSE),
                ahead: 0.0,
                direct: false,
                right: avoid_r.clamp(-1.0, 1.0),
                up: avoid_u.clamp(-1.0, 1.0),
                pitch: look[1] * n::RING_TURN / sn::PITCH * look_scale,
                yaw: look[0] * n::RING_TURN / sn::YAW * look_scale,
                roll: roll_to_wall(att, wall_out),
                fire,
                change: pressed(button::OPTIONS),
                bend: n::BEND,
            };
            let act = Actions { fire, switch_tool: pressed(button::OPTIONS), decoy: false, pause };
            (wish, act)
        }
        _ => {
            let fire = down(key::SPACE);
            let switch_tool = kpress(key::TAB);
            let wish = Input {
                thrust: 0.0,
                brake: 0.0,
                ahead: df(key::W) - df(key::S),
                direct: true,
                right: df(key::D) - df(key::A),
                up: df(key::T) - df(key::R),
                pitch: df(key::UP | key::I) - df(key::DOWN | key::K),
                yaw: df(key::RIGHT | key::L) - df(key::LEFT | key::J),
                roll: df(key::C) - df(key::X),
                fire,
                change: switch_tool,
                bend: 0.0,
            };
            let act = Actions { fire, switch_tool, decoy: kpress(key::G), pause };
            (wish, act)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Quat, V3};

    #[test]
    fn remote_rolls_toward_nearest_wall_not_fixed_up() {
        let roll_right = roll_to_wall(Quat::IDENTITY, V3::RIGHT);
        let roll_left = roll_to_wall(Quat::IDENTITY, -V3::RIGHT);
        assert!(roll_right.abs() > 0.01 && (roll_right + roll_left).abs() < 1e-9);
        assert!(roll_to_wall(Quat::IDENTITY, V3::UP).abs() < 1e-9);
    }

    #[test]
    fn pad_maps_shooter_sticks_triggers_and_buttons() {
        let raw = DeviceInput {
            device: Device::Pad as u32,
            left: [0.6, 0.8],
            right: [0.5, 0.7],
            triggers: [0.0, 1.0],
            buttons: button::A | button::RB,
            pressed: button::Y | button::X,
            ..Default::default()
        };
        let (wish, act) = read(&raw, Quat::IDENTITY, V3::UP, 10.0);
        assert!(wish.direct && wish.ahead > 0.5 && wish.right > 0.4);
        assert!(wish.pitch > 0.5 && wish.yaw > 0.3, "right stick pushed up looks up: {wish:?}");
        assert_eq!(wish.up, 1.0);
        assert_eq!(wish.roll, 1.0);
        assert!(wish.fire && act.fire && act.switch_tool && act.decoy && !act.pause);
        let down = DeviceInput { device: Device::Pad as u32, buttons: button::B | button::LB, ..Default::default() };
        let (wish_down, _) = read(&down, Quat::IDENTITY, V3::UP, 10.0);
        assert_eq!(wish_down.up, -1.0);
        assert_eq!(wish_down.roll, -1.0);
    }

    #[test]
    fn touch_maps_dual_thumb_shooter_controls_with_up_is_up() {
        let raw = DeviceInput {
            device: Device::Touch as u32,
            left: [0.4, 0.7],
            right: [0.3, 0.6],
            triggers: [0.0, 1.0],
            ..Default::default()
        };
        let (wish, act) = read(&raw, Quat::IDENTITY, V3::UP, 10.0);
        assert!(wish.direct && wish.ahead > 0.5 && wish.right > 0.3, "{wish:?}");
        assert!(wish.pitch > 0.5 && wish.yaw > 0.2, "touch right thumb up looks up: {wish:?}");
        assert!(wish.fire && act.fire);
    }

    #[test]
    fn expo_curve_softens_center_and_sensitivity_scales_look() {
        let half = DeviceInput { device: Device::Pad as u32, right: [0.0, 0.5], ..Default::default() };
        let (mid, _) = read(&half, Quat::IDENTITY, V3::UP, 10.0);
        let lin = (0.5 - n::DEAD) / (1.0 - n::DEAD);
        assert!(mid.pitch > 0.0 && mid.pitch < lin, "expo should soften mid-stick: {} < {lin}", mid.pitch);
        let full = DeviceInput { device: Device::Pad as u32, right: [0.0, 1.0], ..Default::default() };
        let (base, _) = read_with_sensitivity(&full, Quat::IDENTITY, V3::UP, 10.0, 1.0);
        let (fast, _) = read_with_sensitivity(&full, Quat::IDENTITY, V3::UP, 10.0, 1.48);
        let (slow, _) = read_with_sensitivity(&full, Quat::IDENTITY, V3::UP, 10.0, 0.65);
        assert!((base.pitch - 1.0).abs() < 1e-9);
        assert!((fast.pitch - 1.48).abs() < 1e-9 && (slow.pitch - 0.65).abs() < 1e-9);
    }
}
