//! The places, attitudes and light of each named picture.

use crate::jets::Shot;
use crate::offscreen::Stage;
use guns_core::frame::Surfaces;
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, Side, V3, units::deg, v3};
use guns_render::{Camera, Seat, head};

pub fn jet(id: u32, kind: JetKind, livery: Livery, pos: V3, att: Quat) -> JetFrame {
    let side = if kind == JetKind::F22 { Side::Player } else { Side::Bandit };
    JetFrame { id: JetId(id), side, kind, livery, pos, att, vel: att.forward() * 180.0, tas: 180.0, power: 1.0, throttle: 1.0, ..Default::default() }
}

fn raptor(pos: V3, att: Quat) -> JetFrame {
    jet(1, JetKind::F22, Livery::Raptor, pos, att)
}

/// From the pilot's seat in a hard left turn, looking `side` degrees right and `up` degrees up,
/// with the turn `round` degrees further on.
pub fn cockpit(stage: &Stage, side: f64, up: f64, round: f64) -> Shot {
    let bank = if round == 0.0 && up > -20.0 { -52.0 } else { -20.0 };
    let mut player = raptor(v3(0.0, 1800.0, 0.0), Quat::from_heading_pitch_bank(deg(20.0 + round), deg(4.0), deg(bank)));
    player.g = 4.0;
    player.surfaces = Surfaces { tail: [-0.3, -0.3], leading_flap: 0.4, ..Default::default() };
    let head = head::motion(&player);
    // Looking behind, a pilot twists and leans toward that side.
    let lean = v3(0.17 * side.signum(), 0.03, 0.07) * (side.abs() / 60.0 - 1.0).clamp(0.0, 1.0);
    let eye = head.eye(&player, stage.eye(JetKind::F22).unwrap_or(v3(0.0, 1.2, 5.0)) + lean);
    let others = vec![jet(2, JetKind::Su27, Livery::Regular, player.pos + player.att.rotate(v3(-30.0, 60.0, 260.0)), player.att)];
    Shot {
        camera: Camera { eye, att: player.att * head.applied(Quat::from_heading_pitch_bank(deg(side), deg(up), 0.0)), fov_y: deg(60.0), near: 0.1 },
        frame: Frame { player, others, ..Default::default() },
        seat: Seat::Cockpit,
        sun: V3::from_heading(deg(150.0), deg(34.0)),
        time: 5.0,
    }
}

/// A camera at `from`, looking at `to`, level with the horizon.
pub fn looking(from: V3, to: V3, fov_deg: f64) -> Camera {
    Camera { eye: from, att: Quat::look(to - from, V3::UP), fov_y: deg(fov_deg), near: 0.1 }
}

/// Where the outside camera rides in play: behind and a little above, rolling half as far as the jet.
pub fn chase() -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(6.0), deg(30.0));
    let mut player = raptor(v3(0.0, 1500.0, 0.0), att);
    player.power = 2.0;
    player.burner = 1.0;
    player.surfaces = Surfaces { leading_flap: 0.25, tail: [-0.25, -0.1], flaperon: [0.1, -0.1], nozzle: [0.35, 0.35], ..Default::default() };
    let view = Quat::from_heading_pitch_bank(deg(20.0), deg(-5.0), deg(12.0));
    let eye = player.pos + view.rotate(v3(0.0, 3.5, -16.0));
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: Camera { eye, att: view, fov_y: deg(60.0), near: 0.1 },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(72.0), deg(11.0)),
        time: 3.0,
    }
}

/// Slow and nose-high, 20 m above the ground, seen from beside its path.
pub fn pass() -> Shot {
    let mut player = raptor(v3(0.0, 20.0, 0.0), Quat::from_heading_pitch_bank(deg(90.0), deg(17.0), deg(-4.0)));
    player.agl = 20.0;
    player.surfaces = Surfaces { leading_flap: 0.8, tail: [-0.45, -0.45], flaperon: [0.6, 0.6], gear: 1.0, ..Default::default() };
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: looking(v3(12.0, 15.0, -30.0), v3(1.0, 13.0, 0.0), 58.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(215.0), deg(24.0)),
        time: 1.0,
    }
}

/// Overhead in a turn, seen from the ground side against the sky.
pub fn below() -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(75.0), deg(8.0), deg(-38.0));
    let mut player = raptor(v3(0.0, 600.0, 0.0), att);
    player.power = 2.0;
    player.burner = 0.7;
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: looking(v3(4.0, 578.0, -16.0), v3(0.0, 600.0, 0.0), 50.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(235.0), deg(16.0)),
        time: 2.0,
    }
}

/// Every paint scheme, in a loose line abreast stepped down the slope of the picture.
pub fn formation() -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(4.0), deg(8.0));
    let lead = v3(0.0, 2500.0, 0.0);
    let line = [
        (JetKind::Su27, Livery::Regular, v3(-17.0, 2.0, -9.0)),
        (JetKind::Su27, Livery::Veteran, v3(-33.0, 5.0, -20.0)),
        (JetKind::Su35, Livery::Duellist, v3(17.0, -2.0, -9.0)),
        (JetKind::Su35, Livery::Ace, v3(33.0, -4.0, -20.0)),
    ];
    let others = line.iter().enumerate().map(|(i, (kind, livery, at))| jet(i as u32 + 2, *kind, *livery, lead + att.rotate(*at), att)).collect();
    Shot {
        frame: Frame { player: raptor(lead, att), others, ..Default::default() },
        camera: looking(lead + att.rotate(v3(-10.0, 9.0, 31.0)), lead + att.rotate(v3(-3.0, 0.5, -10.0)), 56.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(-62.0), deg(15.0)),
        time: 4.0,
    }
}

/// A bandit turning away at `distance`, just above the horizon.
pub fn bandit_at(distance: f64, time: f64) -> Shot {
    let eye = v3(0.0, 2000.0, 0.0);
    let to = V3::from_heading(deg(24.0), deg(2.5));
    let att = Quat::from_heading_pitch_bank(deg(80.0) + time * 0.2, deg(5.0), deg(-65.0));
    let mut other = jet(2, JetKind::Su27, Livery::Regular, eye + to * distance, att);
    other.surfaces.tail = [-0.4, -0.4];
    Shot {
        frame: Frame { player: raptor(eye - to * 500.0, Quat::IDENTITY), others: vec![other], ..Default::default() },
        camera: looking(eye, eye + V3::from_heading(deg(22.0), deg(1.0)) * 100.0, 60.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(250.0), deg(20.0)),
        time,
    }
}

/// One twelfth of a turn each, seen from the chase position with the camera level.
pub fn roll(turn: f64) -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(4.0), deg(360.0 * turn));
    let mut player = raptor(v3(0.0, 1500.0, 0.0), att);
    player.surfaces = Surfaces { aileron: [0.5, -0.5], tail: [0.2, -0.2], ..Default::default() };
    let view = Quat::from_heading_pitch_bank(deg(20.0), deg(1.0), 0.0);
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: Camera { eye: player.pos + view.rotate(v3(0.0, 3.0, -17.0)), att: view, fov_y: deg(52.0), near: 0.1 },
        seat: Seat::Outside,
        // Ahead and to the right, where a shiny surface throws it back at the camera.
        sun: V3::from_heading(deg(72.0), deg(14.0)),
        time: turn * 2.0,
    }
}

/// A jet flying past with its burners lit, seen from beside it, with the sun `height` degrees up.
pub fn flame(height: f64) -> Shot {
    let mut player = raptor(v3(0.0, 1500.0, 0.0), Quat::from_heading_pitch_bank(deg(90.0), deg(4.0), deg(-8.0)));
    player.power = 2.0;
    player.burner = 1.0;
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: looking(v3(-13.0, 1501.5, -17.0), v3(-6.0, 1499.8, 0.0), 50.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(200.0), deg(height)),
        time: 3.0,
    }
}

/// The same light and airframe from aft, with the brake in and out.
pub fn brake(travel: f32) -> Shot {
    let mut shot = engines(1.0, 0.0);
    shot.frame.player.surfaces.brake = travel;
    shot.camera = looking(v3(3.5, 1505.0, -21.0), v3(0.0, 1500.0, -2.5), 29.0);
    shot.sun = V3::from_heading(deg(140.0), deg(29.0));
    shot
}

/// Into both nozzles from behind and a little above, away from the sun.
pub fn engines(power: f64, burner: f64) -> Shot {
    let mut player = raptor(v3(0.0, 1500.0, 0.0), Quat::IDENTITY);
    (player.power, player.burner) = (power as _, burner as _);
    Shot {
        camera: looking(v3(1.6, 1501.0, -13.0), v3(0.0, 1500.0, -5.0), 32.0),
        frame: Frame { player, ..Default::default() },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(60.0), deg(25.0)),
        time: 3.0,
    }
}

/// Three and a half metres behind the right nozzle, inside the flame.
pub fn exhaust() -> Shot {
    let mut player = raptor(v3(0.0, 1500.0, 0.0), Quat::IDENTITY);
    player.power = 2.0;
    player.burner = 1.0;
    Shot {
        camera: looking(v3(0.65, 1500.05, -9.3), v3(0.2, 1500.3, 0.0), 60.0),
        frame: Frame { player, ..Default::default() },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(118.0), deg(15.0)),
        time: 3.0,
    }
}

/// A jet at the very side of the view, small enough to go through a little picture, where the flat
/// screen stretches it most.
pub fn edge() -> Shot {
    let eye = v3(0.0, 2000.0, 0.0);
    let att = Quat::from_heading_pitch_bank(deg(-48.0), deg(5.0), deg(-50.0));
    let other = jet(2, JetKind::F22, Livery::Raptor, eye + V3::from_heading(deg(42.0), deg(2.0)) * 215.0, att);
    Shot {
        frame: Frame { player: raptor(eye - V3::FORWARD * 500.0, Quat::IDENTITY), others: vec![other], ..Default::default() },
        camera: Camera { eye, att: Quat::IDENTITY, fov_y: deg(60.0), near: 0.1 },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(200.0), deg(35.0)),
        time: 0.0,
    }
}

/// A bandit beside the player low over the ground, with `behind` more of them behind the camera. The
/// picture should be the same however many there are.
pub fn crowd(behind: u32) -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(3.0), deg(15.0));
    let mut player = raptor(v3(0.0, 300.0, 0.0), att);
    player.agl = 300.0;
    let low = |id: u32, at: V3| JetFrame { agl: at.y, ..jet(id, JetKind::Su27, Livery::Veteran, at, att) };
    let mut others = vec![low(2, player.pos + att.rotate(v3(-17.0, 1.0, 2.0)))];
    others.extend((0..behind).map(|i| low(3 + i, player.pos + att.rotate(v3(i as f64 * 25.0 - 75.0, 0.0, -150.0)))));
    Shot {
        camera: looking(player.pos + att.rotate(v3(-8.0, 9.0, -26.0)), player.pos + att.rotate(v3(-8.0, 0.0, 0.0)), 60.0),
        frame: Frame { player, others, ..Default::default() },
        seat: Seat::Outside,
        sun: V3::from_heading(deg(150.0), deg(28.0)),
        time: 2.0,
    }
}

/// The chase position at 12 km, above nearly all weather.
pub fn high() -> Shot {
    let mut shot = chase();
    shot.frame.player.pos.y += 10_500.0;
    shot.camera.eye.y += 10_500.0;
    shot
}

/// A hard pull in damp air, through a long lens. `view` 0 the top and the pilot looking up at the camera,
/// 1 from the side, 2 from behind, 3 from below.
pub fn vapour(view: usize, how: f32) -> Shot {
    let bank = [68.0, 20.0, 40.0, -60.0][view];
    let mut player = raptor(v3(0.0, 700.0, 0.0), Quat::from_heading_pitch_bank(deg(150.0), deg(7.0), deg(bank)));
    let along = player.att.rotate(V3::FORWARD * 0.985 - V3::UP * 0.17);
    (player.vel, player.tas) = (along * 220.0, 220.0);
    (player.vapour, player.vortex, player.power, player.burner) = (how, how, 2.0, 1.0);
    player.surfaces = Surfaces { leading_flap: 0.4, tail: [-0.35, -0.35], head: [0.75, 0.45], ..Default::default() };
    let from = [v3(-470.0, 75.0, -260.0), v3(-500.0, 40.0, -220.0), v3(-160.0, 60.0, 420.0), v3(-470.0, -60.0, -260.0)][view];
    let eye = player.pos + from;
    Shot {
        frame: Frame { player, ..Default::default() },
        camera: looking(eye, player.pos, 2.4),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(245.0), deg(12.0)),
        time: 3.0,
    }
}

/// The big ones beside an F-22, with trails, from two sides.
pub fn heavies(view: usize) -> Shot {
    let att = Quat::from_heading_pitch_bank(deg(20.0), deg(2.0), 0.0);
    let place = |x: f64, y: f64, z: f64| v3(0.0, 9_000.0, 0.0) + att.rotate(v3(x, y, z));
    let big = |id: u32, kind: JetKind, at: V3| jet(id, kind, Livery::Raptor, at, att);
    let others = vec![big(2, JetKind::Airlifter, place(-62.0, 0.0, 10.0)), big(3, JetKind::Tanker, place(0.0, -4.0, 62.0)), big(4, JetKind::Radar, place(60.0, 6.0, 5.0))];
    let from = [v3(20.0, 38.0, -120.0), v3(110.0, -8.0, 90.0)][view];
    Shot {
        frame: Frame { player: raptor(place(0.0, 0.0, 0.0), att), others, ..Default::default() },
        camera: looking(place(from.x, from.y, from.z), place(0.0, 0.0, 15.0), 58.0),
        seat: Seat::Outside,
        sun: V3::from_heading(deg(150.0), deg(38.0)),
        time: 3.0,
    }
}
