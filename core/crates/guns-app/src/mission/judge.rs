//! What a photograph shows, and what it is worth to the person who took it.

use crate::land::Land;
use crate::mission::camera_work::{SHAPE, Snap};
use guns_core::frame::HEAD;
use guns_core::math::ramp;
use guns_core::units::deg;
use guns_core::{JetFrame, Quat, V3, v3};

/// Everything measured in one picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    /// Share of the aircraft inside the picture, and share of the picture's width that it fills.
    pub whole: f64,
    pub fill: f64,
    /// 1 looking straight down on it, -1 straight up at it.
    pub top: f64,
    /// 1 coming straight at the camera, -1 leaving.
    pub coming: f64,
    /// How far it moves while the shutter is open, as a share of the picture's width.
    pub blur: f64,
    pub away: f64,
    /// Angle above the camera, radians.
    pub above: f64,
    /// In sunlight, and how far the sun is behind the camera, -1..1.
    pub sunlit: bool,
    pub sun_behind: f64,
    /// There is land behind it, not sky.
    pub ground: bool,
    pub burner: bool,
    pub vapour: bool,
    pub look: bool,
    pub gear: bool,
}

/// Nose, tail, wingtips, fins and the middle of the jet, in body axes.
const OUTLINE: [V3; 7] =
    [v3(0.0, 0.2, 10.4), v3(0.0, 0.0, -8.9), v3(6.6, 0.25, -4.0), v3(-6.6, 0.25, -4.0), v3(1.7, 3.5, -8.0), v3(-1.7, 3.5, -8.0), v3(0.0, 0.3, 0.0)];

pub fn look_at(s: &Snap, eye: V3, sun: V3, land: &dyn Land) -> Sight {
    let jet = &s.jet;
    let camera = s.camera(eye);
    let back = eye - jet.pos;
    let away = back.length().max(1.0);
    let to_eye = back / away;
    let points = OUTLINE.map(|p| camera.project(SHAPE, jet.pos + jet.att.rotate(p)));
    let inside = points.iter().flatten().filter(|(x, y)| x.abs() < 0.99 && y.abs() < 0.99).count();
    let (low, high) = points.iter().flatten().fold((f64::MAX, f64::MIN), |r, (x, _)| (r.0.min(*x), r.1.max(*x)));
    let across = s.fov * SHAPE;
    let passing = (jet.pos - eye).cross(jet.vel) / (away * away);
    Sight {
        whole: inside as f64 / OUTLINE.len() as f64,
        fill: if inside > 0 { ((high - low) * 0.5).clamp(0.0, 1.5) } else { 0.0 },
        top: jet.att.up().dot(to_eye),
        coming: jet.att.forward().dot(to_eye),
        blur: (passing - s.spin).length() / 250.0 / across,
        away,
        above: (-to_eye).elevation(),
        sunlit: sunlit(jet.pos, sun, land),
        sun_behind: sun.dot(to_eye),
        ground: over_ground(jet.pos, -to_eye, land),
        burner: jet.burner > 0.35,
        vapour: jet.vapour > 0.22,
        look: looking(jet, to_eye),
        // From above the wing hides them.
        gear: jet.surfaces.gear > 0.4 && jet.att.up().dot(to_eye) < 0.35,
    }
}

fn sunlit(at: V3, sun: V3, land: &dyn Land) -> bool {
    (1..60).map(|i| at + sun * (f64::from(i * i) * 2.0)).all(|p| land.height(p.x, p.z) < p.y)
}

fn over_ground(from: V3, way: V3, land: &dyn Land) -> bool {
    (1..60).map(|i| from + way * (f64::from(i * i) * 3.0)).any(|p| land.height(p.x, p.z) > p.y)
}

/// Where the pilot is looking.
pub fn gaze(jet: &JetFrame) -> V3 {
    let [right, up] = [0, 1].map(|k| f64::from(jet.surfaces.head[k]) * HEAD[k]);
    jet.att.rotate(Quat::from_heading_pitch_bank(right, up, 0.0).forward())
}

fn looking(jet: &JetFrame, to_eye: V3) -> bool {
    // Over the side of the cockpit, with the visor toward the lens.
    jet.att.up().dot(to_eye) > -0.05 && gaze(jet).angle_to(to_eye) < deg(24.0)
}

impl Sight {
    /// Out of a hundred. Being whole, sharp and near enough are conditions. Showing the top, the light, a
    /// face and something going on are what it is for.
    pub fn score(&self) -> f64 {
        let size = ramp(self.fill, 0.10, 0.50);
        let light = if self.sunlit { 0.35 + 0.65 * ramp(self.sun_behind, -0.3, 0.5) } else { 0.0 };
        let spectacle = f64::from(u8::from(self.burner)) * 9.0 + f64::from(u8::from(self.vapour)) * 11.0;
        // Going away is only worth having for the fire.
        let face = if self.coming < -0.55 && !self.burner { 0.6 } else { 1.0 };
        let shown = 28.0 * ramp(self.top, 0.0, 0.72) * face + 14.0 * f64::from(u8::from(self.look)) + spectacle + 12.0 * light + 3.0 * f64::from(u8::from(self.ground)) + 5.0 * ramp(-self.away, -560.0, -330.0);
        let sharp = 1.0 - 0.75 * ramp(self.blur, 0.004, 0.022);
        let whole = ramp(self.whole, 0.3, 1.0);
        // Nobody prints a jet that has forgotten its wheels.
        let wheels = if self.gear { 0.5 } else { 1.0 };
        ((18.0 * size + shown * (0.25 + 0.75 * size)) * sharp * whole * wheels).clamp(0.0, 100.0)
    }

    /// What can truthfully be said of it: the words of words.txt.
    pub fn facts(&self, score: f64) -> Vec<&'static str> {
        let nothing = self.whole == 0.0;
        if self.gear && !nothing {
            // There is only one thing to say.
            return vec!["gear"];
        }
        let bad = score < FAIR;
        [
            ("none", nothing),
            ("perfect", score >= PERFECT && self.look && self.top > 0.45),
            ("good", (GOOD..PERFECT).contains(&score) || score >= PERFECT && !(self.look && self.top > 0.45)),
            ("fair", (FAIR..GOOD).contains(&score)),
            ("top", !nothing && self.top >= 0.40),
            ("belly", !nothing && self.top <= -0.30),
            ("side", !nothing && self.top > -0.30 && self.top < 0.40),
            ("burner", !nothing && self.burner),
            ("vapour", !nothing && self.vapour),
            ("look", !nothing && self.look && self.fill > 0.2),
            ("dark", !nothing && !self.sunlit),
            ("against", !nothing && self.sun_behind < -0.88),
            ("ground", self.ground),
            ("sky", !self.ground),
            ("part", !nothing && self.whole < 0.8),
            ("tail", !nothing && self.coming < -0.6),
            ("small", !nothing && self.fill < 0.16),
            ("blur", !nothing && self.blur > 0.014),
            ("fast", self.away < 170.0),
            ("close", self.away < 130.0),
            ("near", self.away < 420.0 && self.fill > 0.4),
            ("high", self.above > deg(5.0) && (bad || nothing)),
            ("level", self.above.abs() < deg(1.6)),
        ]
        .into_iter()
        .filter_map(|(word, is)| is.then_some(word))
        .collect()
    }
}

pub const FAIR: f64 = 45.0;
pub const GOOD: f64 = 62.0;
pub const PERFECT: f64 = 86.0;

/// Turn of the head, in the units of `Surfaces::head`, that looks from the cockpit at a place.
pub fn head_toward(jet: &JetFrame, place: V3) -> [f32; 2] {
    let to = jet.att.unrotate(place - jet.pos).unit_or(V3::FORWARD);
    [(to.heading().clamp(-HEAD[0], HEAD[0]) / HEAD[0]) as f32, (to.elevation().clamp(-0.6, HEAD[1]) / HEAD[1]) as f32]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;

    const EYE: V3 = v3(0.0, 120.0, 0.0);
    const SUN: V3 = v3(-0.95, 0.3, 0.0);

    /// 400 m to the east, going north, in the middle of the picture.
    fn snap(bank: f64) -> Snap {
        let pos = v3(400.0, 75.0, 0.0);
        let vel = V3::FORWARD * 220.0;
        let jet = JetFrame { pos, vel, att: Quat::from_heading_pitch_bank(0.0, 0.05, deg(bank)), ..Default::default() };
        let aim = (pos - EYE).unit();
        Snap { jet, aim, spin: (pos - EYE).cross(vel) / (pos - EYE).length_sq(), fov: 0.05, taken: true, ..Default::default() }
    }
    fn score(s: &Snap) -> (f64, Vec<&'static str>) {
        let sight = look_at(s, EYE, SUN, &Plain);
        (sight.score(), sight.facts(sight.score()))
    }

    #[test]
    fn banking_toward_the_camera_is_worth_most() {
        let (toward, facts) = score(&snap(-75.0));
        let (level, _) = score(&snap(0.0));
        let (from, plumbing) = score(&snap(75.0));
        assert!(toward > level + 15.0 && level > from, "{toward} {level} {from}");
        assert!(facts.contains(&"top") && facts.contains(&"ground"), "{facts:?}");
        assert!(plumbing.contains(&"belly"));
    }

    #[test]
    fn everything_at_once_is_a_print() {
        let mut s = snap(-70.0);
        (s.jet.burner, s.jet.vapour) = (1.0, 0.8);
        s.jet.surfaces.head = head_toward(&s.jet, EYE);
        let (score, facts) = score(&s);
        assert!(score > PERFECT && facts.contains(&"perfect") && facts.contains(&"look"), "{score} {facts:?}");
    }

    #[test]
    fn a_wing_a_smear_and_nothing_are_what_they_are() {
        let mut off = snap(0.0);
        off.aim = (off.aim + V3::FORWARD * 0.036).unit();
        let (part, facts) = score(&off);
        assert!(facts.contains(&"part") && part < FAIR, "{part} {facts:?}");
        let mut still = snap(-70.0);
        still.spin = V3::ZERO;
        assert!(score(&still).1.contains(&"blur"));
        let mut away = snap(0.0);
        away.aim = V3::FORWARD;
        let (none, facts) = score(&away);
        assert!(none < 1e-9 && facts.contains(&"none") && !facts.contains(&"side"), "{none} {facts:?}");
    }

    #[test]
    fn wheels_are_held_against_the_pilot_only_where_they_show() {
        for (bank, seen) in [(-75.0, false), (30.0, true)] {
            let mut s = snap(bank);
            s.jet.surfaces.gear = 1.0;
            assert_eq!(score(&s).1 == ["gear"], seen, "{bank}");
        }
    }

    #[test]
    fn the_head_turns_to_the_camera_and_no_further_than_it_can() {
        let s = snap(-50.0);
        let mut jet = s.jet;
        jet.surfaces.head = head_toward(&jet, EYE);
        assert!(gaze(&jet).angle_to(EYE - jet.pos) < deg(12.0));
        assert!(head_toward(&jet, jet.pos - jet.att.forward() * 100.0).iter().all(|v| v.abs() <= 1.0));
    }
}
