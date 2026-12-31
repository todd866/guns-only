//! What the game opens with: two jets in a wide turn over the country, until somebody takes the stick of one of them. Then his
//! partner peels away, the picture swings in behind the player, and the fight begins from where he is.
use guns_core::frame::{Frame, JetFrame, JetId, Livery};
use guns_core::math::{ramp, sin, smoothstep, tan};
use guns_core::{DeviceInput, Quat, V3, v3};
use guns_render::Camera;

/// How far they lean, radians. How fast they turn follows from that and from their speed.
const LEAN: f64 = 0.62;
/// Seconds for the picture to come round to where he flies from, and until his partner is out of sight.
const SWING: f64 = 1.1;
const GONE: f64 = 9.0;

#[derive(Clone, Debug)]
pub struct Opening {
    /// As the jet stood when the turn began.
    start: JetFrame,
    seconds: f64,
    /// Seconds since somebody took the stick, and his partner since then.
    taken: Option<f64>,
    partner: JetFrame,
}

/// Somebody has hold of it: more than a stick that does not come back to its middle.
pub fn is_touched(raw: &DeviceInput) -> bool {
    let far = |stick: [f32; 2]| stick[0].hypot(stick[1]) > 0.3;
    raw.keys | raw.keys_pressed | raw.buttons | raw.pressed | raw.touching != 0 || far(raw.left) || far(raw.right) || raw.triggers.iter().any(|t| *t > 0.2)
}

impl Opening {
    pub fn new(start: &JetFrame) -> Self {
        let mut open = Opening { start: *start, seconds: 0.0, taken: None, partner: *start };
        open.partner = open.beside(&open.jet());
        open
    }

    pub fn waits(&self) -> bool {
        self.taken.is_none()
    }

    /// The player's jet now, in the turn.
    pub fn jet(&self) -> JetFrame {
        let mut jet = self.start;
        let speed = jet.vel.length();
        let rate = 9.81 * tan(LEAN) / speed;
        let (along, heading) = (jet.vel.flat().unit_or(V3::FORWARD), jet.vel.heading());
        let turned = rate * self.seconds;
        let right = V3::UP.cross(along);
        jet.pos += (along * sin(turned) + right * (1.0 - guns_core::math::cos(turned))) * (speed / rate);
        jet.att = Quat::from_heading_pitch_bank(heading + turned, 0.02, LEAN);
        jet.vel = V3::from_heading(heading + turned, 0.0) * speed;
        jet
    }

    fn beside(&self, jet: &JetFrame) -> JetFrame {
        let (along, right) = (jet.vel.unit(), V3::UP.cross(jet.vel.unit()));
        // Never quite still beside one another.
        let drift = v3(sin(self.seconds * 0.43) * 0.7, sin(self.seconds * 0.61) * 0.5, sin(self.seconds * 0.29) * 1.1);
        JetFrame { id: JetId(90), livery: Livery::Regular, pos: jet.pos + right * 27.0 - along * 5.0 - V3::UP * 4.0 + drift, ..*jet }
    }

    pub fn wait(&mut self, dt: f64, shown: &mut Frame) {
        self.seconds += dt;
        shown.player = self.jet();
        self.partner = self.beside(&shown.player);
        shown.others = vec![self.partner];
    }

    pub fn take(&mut self) {
        self.taken = Some(0.0);
    }

    /// The turn comes off the player's wings.
    pub fn level(&mut self, dt: f64, jet: &mut JetFrame) {
        let Some(taken) = &mut self.taken else { return };
        *taken += dt;
        let lean = LEAN * (1.0 - smoothstep(*taken, 0.0, SWING));
        jet.att = jet.att * Quat::from_heading_pitch_bank(0.0, 0.0, lean);
    }

    /// His partner rolls, pulls and is gone. False once he is.
    pub fn peel(&mut self, dt: f64, shown: &mut Frame) -> bool {
        let Some(taken) = self.taken else { return true };
        let pull = smoothstep(taken, 0.15, 0.9);
        let jet = &mut self.partner;
        let (speed, heading) = (jet.vel.length(), jet.vel.heading() + 0.24 * pull * dt);
        let climb = 0.22 * smoothstep(taken, 0.4, 3.0);
        jet.vel = V3::from_heading(heading, climb) * speed;
        jet.pos += jet.vel * dt;
        jet.att = Quat::from_heading_pitch_bank(heading, climb + 0.10 * pull, LEAN + (1.33 - LEAN) * pull);
        jet.burner = ramp(taken, 0.1, 0.5) as f32;
        (jet.g, jet.vapour) = (1.0 + 4.0 * pull, 0.5 * pull as f32);
        shown.others.push(*jet);
        taken < GONE
    }

    /// Both of them, from outside, slowly round; and from there to wherever he flies from.
    pub fn camera(&self, jet: &JetFrame, his: Camera) -> Camera {
        let round = 0.42 + 0.34 * sin(self.seconds * 0.11 - 0.6);
        let away = V3::from_heading(jet.vel.heading() + std::f64::consts::PI + round, 0.13);
        let along = jet.vel.unit_or(V3::FORWARD);
        let eye = jet.pos + away * 46.0;
        let between = jet.pos + along * 6.0 + V3::UP.cross(along) * 12.0 + V3::UP * 1.0;
        let here = Camera { eye, att: Quat::look(between - eye, V3::UP), fov_y: 0.92, near: 0.5 };
        let come = self.taken.map_or(0.0, |t| smoothstep(t, 0.0, SWING));
        // In over the jet's own back and between its fins, however it rolls meanwhile: no wing comes across the picture.
        let over = jet.pos + jet.att.up() * 12.0 - jet.att.forward() * 18.0;
        let near = |from: V3, to: V3| from + (to - from) * come;
        Camera { eye: near(near(here.eye, over), near(over, his.eye)), att: here.att.nlerp(his.att, come), fov_y: here.fov_y + (his.fov_y - here.fov_y) * come, near: here.near.min(his.near) }
    }

    pub fn swings(&self) -> bool {
        self.taken.is_none_or(|t| t < SWING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever takes the stick rolls at once, either way and as fast as it goes, and never sees the jet from close underneath.
    #[test]
    fn the_picture_comes_in_over_the_back_of_a_rolling_jet() {
        for rate in [-4.0, -2.0, 0.0, 2.0, 4.0] {
            let start = JetFrame { pos: V3::UP * 3_000.0, vel: V3::FORWARD * 180.0, ..Default::default() };
            let mut open = Opening::new(&start);
            let mut jet = open.jet();
            open.take();
            let level = jet.att;
            for i in 0..=66 {
                let t = f64::from(i) / 60.0;
                open.taken = Some(t);
                jet.att = level * Quat::from_heading_pitch_bank(0.0, 0.0, rate * t);
                let (up, along) = (jet.att.up(), jet.att.forward());
                let his = Camera { eye: jet.pos + along * 5.5 + up * 1.4, att: jet.att, fov_y: 1.0, near: 0.1 };
                let at = open.camera(&jet, his).eye - jet.pos;
                let (ahead, above) = (at.dot(along), at.dot(up));
                // The fins stand 3.7 m over the middle of the jet and end 10 m behind it; the wing is 13 m wide.
                assert!(ahead < -11.0 || above > 1.3 && (ahead > -4.0 || above > 4.0), "{rate} {t:.2}: {ahead:.1} ahead, {above:.1} above");
            }
        }
    }
}
