//! Two jets, one radio. Whoever has none talks with his hands, and so does whoever answers him.

pub mod guest;
pub mod hand;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod signs;
pub mod talk;

use guns_core::math::{asin, atan2};
use guns_core::units::deg;
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::Camera;
use signs::Sign;
use talk::{Role, Said, Talk};

/// The front seat, in body axes, and where whoever has no radio flies from his leader: beside him, near enough to be read.
const EYE: V3 = v3(0.0, 0.93, 3.62);
pub const BESIDE: V3 = v3(9.8, -0.35, -2.6);

/// Where the two of them are: the one with no radio, and his leader.
pub type Places = [(V3, Quat); 2];

fn eye((pos, att): (V3, Quat)) -> V3 {
    pos + att.rotate(EYE)
}

/// Which way one looks to see the other, right and up from ahead, radians.
fn towards(from: (V3, Quat), to: (V3, Quat)) -> [f64; 2] {
    let way = from.1.unrotate(eye(to) - eye(from)).unit_or(V3::FORWARD);
    [atan2(way.x, way.z), asin(way.y)]
}

/// Both jets and both pilots, as they look now. `out` is how far what each of them has put down has come, 0..1.
pub fn frame(talk: &Talk, places: &Places, out: f32) -> Frame {
    let both = talk.both();
    let jets = [0, 1].map(|who: Role| {
        let (pos, att) = places[who];
        let mut jet = JetFrame { id: JetId(60 + who as u32), kind: JetKind::Swift, livery: Livery::School, pos, att, vel: att.forward() * 130.0, tas: 130.0, cas: 130.0, agl: 900.0, power: 0.55, throttle: 0.55, ..Default::default() };
        jet.surfaces.signs.apart = true;
        match both.map(|b| b[who]) {
            Some(Said::Sign(Sign::Gear)) => jet.surfaces.gear = out,
            Some(Said::Sign(Sign::Flaps)) => jet.surfaces.flaperon = [out; 2],
            Some(Said::Sign(Sign::SpeedBrake)) => jet.surfaces.brake = out,
            _ => {}
        }
        jet
    });
    let pilots = [0, 1].map(|who: Role| {
        let mut pilot = JetFrame { id: JetId(62 + who as u32), kind: JetKind::Signer, livery: Livery::School, pos: eye(places[who]), att: places[who].1, ..Default::default() };
        pilot.surfaces.signs = talk.hands[who].pose(towards(places[who], places[1 - who]));
        pilot
    });
    let time = talk.time;
    if both.is_some() {
        return Frame { time, player: jets[0], others: vec![jets[1], pilots[0], pilots[1]], ..Default::default() };
    }
    // Whoever looks closely does not see his own canopy, his seat or himself.
    let who = talk.looked_at();
    let mine = JetFrame { ejected: true, ..jets[1 - who] };
    Frame { time, player: mine, others: vec![jets[who], pilots[who]], ..Default::default() }
}

/// Whoever has the turn, as the other one sees him when he looks closely; and both of them from outside when they do something
/// at once.
pub fn camera(talk: &Talk, places: &Places) -> Camera {
    if talk.both().is_some() {
        let [wing, lead] = *places;
        let middle = (wing.0 + lead.0) * 0.5;
        let from = middle + lead.1.rotate(v3(3.0, -3.5, 24.0));
        return Camera { eye: from, att: Quat::look(middle - from, V3::UP), fov_y: deg(40.0), near: 0.1 };
    }
    let who = talk.looked_at();
    let (from, him) = (eye(places[1 - who]), places[who]);
    let at = eye(him) + him.1.rotate(v3(0.0, -0.03, 0.10));
    Camera { eye: from, att: Quat::look(at - from, V3::UP), fov_y: deg(5.2), near: 0.1 }
}
