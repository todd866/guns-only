//! The pilot and the wreck part company on the same tick.
use super::fight::{End, Fight};
use crate::land::Land;
use guns_core::{DT, DeviceInput, JetFrame, Quat, V3, button, key};
use guns_render::camera::Camera;
use guns_render::guns_life::{Body, Shape};

/// Down, and along through the air, metres a second, under a round canopy; seconds from the cloud to the ground, nobody braking.
const SINK: f64 = 5.6;
const DRIVE: f64 = 3.0;
const HANGS: f64 = 37.5;
/// From the shoulders, where the lines come together, down to the boots.
const TALL: f64 = 1.4;

#[derive(Clone, Debug, Default)]
pub struct Out {
    pub age: f64,
    at: V3,
    vel: V3,
    facing: V3,
    pub site: Option<super::site::Site>,
    pub at_ground: bool,
    bank: f64,
    wind: V3,
}

impl Fight {
    pub(crate) fn escape(&mut self, jet: &JetFrame, input: &DeviceInput, land: &dyn Land) {
        let elapsed = self.settled();
        let out = self.out.get_or_insert_with(Out::default);
        if out.age == 0.0 {
            let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::SPACE != 0;
            let ahead = jet.pos + jet.vel * 0.8;
            let safe = ahead.y > land.ceiling(ahead.x, ahead.z, 80.0) + 35.0;
            if !press && safe && self.end == Some(End::Shot) && elapsed < 6.0 {
                return;
            }
            out.at = jet.pos + jet.att.up() * 1.5;
            out.vel = jet.vel + jet.att.up() * 24.0 + V3::UP * 14.0;
            out.facing = jet.vel.flat().unit_or(V3::FORWARD);
        }
        out.age += DT;
        if let Some(site) = &out.site {
            let turn = f64::from(input.left[0]) + f64::from(input.keys & (key::RIGHT | key::D) != 0)
                - f64::from(input.keys & (key::LEFT | key::A) != 0);
            let brake = input.keys & (key::DOWN | key::S) != 0 || input.left[1] < -0.5;
            out.bank += (turn.clamp(-1.0, 1.0) * 0.30 - out.bank) * DT * 3.0;
            out.facing = V3::from_heading(out.facing.heading() + out.bank * DT * 1.6, 0.0);
            // A round canopy with two lines let go creeps along: the wind does most of it.
            let speed = if brake { 0.5 } else { DRIVE };
            out.vel = out.facing * speed + out.wind - V3::UP * SINK;
            out.at += out.vel * DT;
            // Left alone he comes down where the pickup stops. Whoever holds one line all the way down still
            // lands in the open field beside it, a short walk away.
            let offset = (out.at - site.field).flat();
            let remaining = (out.at.y - site.field.y).max(0.0);
            let reach = (site.door - site.field).flat().length() + 8.0 + remaining * 2.0;
            if offset.length() > reach {
                out.at -= offset * (1.0 - reach / offset.length());
            }
            let ground = land.height(out.at.x, out.at.z);
            if out.at.y <= ground {
                out.at.y = ground;
                out.at_ground = true;
            }
            if ((out.age * 120.0) as u64).is_multiple_of(8) {
                self.smoke.flare(site.field, out.wind);
            }
            return;
        }
        if out.age < 0.45 {
            self.smoke.exhaust(out.at, out.vel - V3::UP * 12.0);
        }
        out.vel -= V3::UP * (9.81 * DT);
        out.vel *= 1.0 - DT * if out.age < 0.75 { 0.5 } else { 2.5 };
        out.at += out.vel * DT;
        out.at.y = out.at.y.max(land.height(out.at.x, out.at.z) + 4.0);
    }
}

impl Out {
    pub fn camera(&self, jet: &JetFrame) -> Camera {
        if self.site.is_some() {
            // The canopy at the top of the picture, his boots, and the ground he comes down on ahead of them.
            let eye = self.at - self.facing * 9.5 + V3::UP * 2.6;
            return Camera { eye, att: Quat::look(self.facing - V3::UP * 0.23, V3::UP), fov_y: 1.35, near: 0.1 };
        }
        let eye = self.at - self.facing * 6.0 + V3::UP * 3.5;
        let look = (jet.pos - eye).unit_or(self.facing);
        let direction = (self.facing - V3::UP * 0.9).lerp(look, (self.age * 0.65).min(1.0));
        Camera { eye, att: Quat::look(direction, V3::UP), fov_y: 1.12, near: 0.1 }
    }

    pub fn bodies(&self) -> Vec<Body> {
        if self.age == 0.0 { return Vec::new(); }
        // The same clothes as he walks away in. Less than no gait is somebody who hangs, and sways with the first number.
        let sway = guns_core::math::sin(self.age * 1.7) * 0.05 + self.bank * 0.4;
        let turn = Quat::from_heading_pitch_bank(self.facing.heading(), 0.0, -self.bank - sway * 0.5);
        let pilot = Body { shape: Shape::Explorer, at: self.at + V3::UP * TALL - turn.up() * TALL, turn,
            scale: 1.0, tint: [0.012, 0.19, 0.45], pose: [sway as f32, -1.0, 0.0, 0.0], vel: self.vel };
        if self.age < 1.6 {
            // Strapped in, arms down, with his pack in front of the back of the seat. Less than minus one hangs from nothing.
            let seat = Body { shape: Shape::RescueSeat, at: self.at + V3::UP * 0.36 - self.facing * 0.24, ..pilot };
            return vec![Body { pose: [0.0, -2.0, 0.0, 0.0], ..pilot }, seat];
        }
        // It streams out behind him first, and then the air gets into it.
        let full = guns_core::math::smoothstep(self.age, 1.5, 2.3);
        vec![pilot, Body { shape: Shape::RescueChute, at: self.at + V3::UP * TALL, turn, scale: (0.3 + 0.7 * full) as f32, ..pilot }]
    }

    /// Out of the cloud over open ground, up the wind from where the pickup will stop.
    pub(crate) fn descend(&mut self, site: super::site::Site, wind: V3) {
        let way = wind.flat().unit_or(-site.right);
        self.wind = way * wind.flat().length().clamp(3.5, 6.0);
        self.facing = way;
        self.at = site.door + V3::UP * (SINK * HANGS) - (way * DRIVE + self.wind) * HANGS;
        self.site = Some(site);
    }

    pub fn position(&self) -> V3 {
        self.at
    }
}

#[test]
fn automatic_escape() {
    let mut fight = Fight::new(&Default::default());
    fight.phase = super::fight::Phase::Lost;
    fight.end = Some(End::Shot);
    let jet = JetFrame { pos: V3::UP * 3000.0, ..Default::default() };
    for _ in 0..721 {
        fight.over += DT;
        fight.escape(&jet, &DeviceInput::default(), &crate::land::Plain);
    }
    assert!(fight.out.unwrap().age > 0.0);
}
