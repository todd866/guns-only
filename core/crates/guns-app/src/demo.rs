//! A player who needs no hands, for screenshots and for checking a new machine. It goes through the
//! same controls as a person: a controller first, then a thumb on a remote.

use guns_core::{Device, DeviceInput, button};

/// When each part starts, what the log calls it, and the button that begins it.
const PARTS: [(f64, &str, u32); 7] = [
    (0.0, "cockpit", 0),
    (4.0, "turning", 0),
    (9.0, "chase", button::R3),
    (13.0, "corrected handling", button::LEFT),
    (17.0, "paused", button::MENU),
    (20.0, "remote", button::MENU),
    (27.0, "done", 0),
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Demo {
    time: f64,
    part: usize,
}

impl Demo {
    pub fn input(&mut self, dt: f64) -> DeviceInput {
        self.time += dt;
        let t = self.time;
        let mut press = 0;
        if self.part < PARTS.len() && t >= PARTS[self.part].0 {
            log::info!("demo: {}", PARTS[self.part].1);
            press = PARTS[self.part].2;
            self.part += 1;
        }
        let input = DeviceInput { pressed: press, buttons: press, pads: 1, ..Default::default() };
        if t < 20.0 {
            let turning = (4.0..17.0).contains(&t);
            // Lean into a turn, hold it, and swap to the other side for the chase camera.
            let roll = if (4.0..4.5).contains(&t) {
                0.75
            } else if (11.0..11.9).contains(&t) {
                -0.8
            } else {
                0.0
            };
            let pull = if turning && !(11.0..11.9).contains(&t) { 0.55 } else { 0.0 };
            DeviceInput {
                device: Device::Pad as u32,
                left: [roll, -pull],
                triggers: [0.0, if turning { 0.6 } else { 0.0 }],
                ..input
            }
        } else {
            let slide = ((t - 20.5) * 0.8).clamp(0.0, 0.5) as f32;
            DeviceInput { device: Device::Remote as u32, touching: 1, touch: [slide, -0.3 * slide], ..input }
        }
    }
}
