//! Visual assembly of the six derby machines, their drivers, the barn-roof RC operator,
//! and the player's side race number plates.
use super::RivalKind;
use crate::wheels::Which;
use guns_core::math::{atan2, sq};
use guns_core::units::deg;
use guns_core::{Quat, V3, v3};
use guns_flight::car::Car;
use guns_render::guns_life::{Body, Shape};
use guns_render::models::living::derby_machines::{
    PICKUP_LIFT, PICKUP_WHEEL_RADIUS, QUAD_BARS_AT, QUAD_FRONT_AXLE, QUAD_HALF_TRACK, QUAD_REAR_AXLE,
    QUAD_WHEEL_RADIUS,
};

/// Live animation state for a derby rival's driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriverAnim {
    /// Head yaw toward a passing racer, radians (`-0.95..=0.95`).
    pub look_yaw: f64,
    /// True right after being knocked or bumped hard: driver grabs their hat.
    pub hold_hat: bool,
    /// True when this driver won the race: raises a fist.
    pub winner: bool,
    /// Subtle fore-aft lean from braking/accelerating (`-0.5..=0.5`).
    pub fore_lean: f64,
}

fn driver_pose(steer_norm: f64, astride: bool, anim: DriverAnim) -> [f32; 4] {
    let posture = if anim.winner {
        if astride { -8.5 } else { -7.5 }
    } else if anim.hold_hat {
        if astride { -6.5 } else { -5.5 }
    } else if astride {
        -3.5
    } else {
        -2.5
    };
    [
        steer_norm.clamp(-1.0, 1.0) as f32,
        posture,
        anim.fore_lean.clamp(-0.6, 0.6) as f32,
        anim.look_yaw.clamp(-1.0, 1.0) as f32,
    ]
}

/// Shape of the cast driver belonging to each rival machine (used on the hay-bale podium).
pub fn rival_driver_shape(kind: RivalKind) -> Shape {
    match kind {
        RivalKind::Pickup => Shape::DerbyDriverBeard,
        RivalKind::Snowmobile => Shape::DerbyDriverGoggles,
        RivalKind::QuadBike => Shape::DerbyDriverSnowsuit,
        RivalKind::GoKart => Shape::DerbyDriverHiVis,
        RivalKind::Buggy => Shape::DerbyDriverWelder,
        RivalKind::TinyRc => Shape::DerbyDriverGown,
    }
}

/// Assemble one derby rival machine with its real cast kit, moving wheels/bars/skis, and animated driver.
pub fn rival_bodies(
    kind: RivalKind,
    car: &Car,
    anim: DriverAnim,
    lamps: f32,
    eye: V3,
) -> Vec<Body> {
    rival_bodies_with_driver(kind, car, anim, lamps, eye, true)
}

/// Assemble one derby rival machine, optionally omitting the seated driver (for the hay-bale podium).
pub fn rival_bodies_with_driver(
    kind: RivalKind,
    car: &Car,
    anim: DriverAnim,
    lamps: f32,
    eye: V3,
    include_driver: bool,
) -> Vec<Body> {
    let far = (car.pos - eye).length_sq() > sq(95.0);
    let floor = car.floor();
    let att = car.att;
    let vel = car.vel;
    let up = att.up();
    let steer_norm = (car.steer / car.make.most_turn.max(0.1)).clamp(-1.0, 1.0);
    let mut out = Vec::with_capacity(18);
    let put = |out: &mut Vec<Body>, shape: Shape, local: V3, rot: Quat, scale: f32, tint: [f32; 3], pose: [f32; 4]| {
        out.push(Body {
            shape,
            at: floor + att.rotate(local),
            turn: att * rot,
            scale,
            tint,
            pose,
            vel,
        });
    };

    match kind {
        // 1. Lifted Kodiak pickup on giant mud tyres + chrome stacks + toothed plough + bed sofa + bearded driver
        RivalKind::Pickup => {
            let paint = [0.19, 0.022, 0.012];
            let lift = v3(0.0, PICKUP_LIFT, 0.0);
            for shape in [Shape::OwnTruck, Shape::TruckFenders, Shape::TruckBed, Shape::TruckNose, Shape::DerbyPickupKit] {
                put(&mut out, shape, lift, Quat::IDENTITY, 1.0, paint, [0.0, 0.6, 0.0, lamps]);
            }
            if !far {
                put(&mut out, Shape::TruckFittings, lift, Quat::IDENTITY, 1.0, [0.6; 3], [0.0; 4]);
                put(&mut out, Shape::TruckGlass, lift, Quat::IDENTITY, 1.0, [0.6; 3], [0.0; 4]);
                let wheel_rot = Quat::from_axis_angle(V3::RIGHT, deg(24.0))
                    * Quat::from_axis_angle(V3::FORWARD, -9.0 * car.steer);
                put(&mut out, Shape::HandWheel, lift + v3(-0.40, 1.122, 0.34), wheel_rot, 1.0, [0.6; 3], [0.0; 4]);
            }
            // Four giant 0.54 m mud tyres driven by real suspension, steer and spin (`w.at` is contact patch).
            let r_scale = car.make.radius / PICKUP_WHEEL_RADIUS;
            for (i, w) in car.wheels.iter().enumerate() {
                let left = i.is_multiple_of(2);
                let hub = att * Quat::from_axis_angle(V3::UP, w.turned);
                let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
                let spin = w.rolled * r_scale;
                let unroll = if left { spin } else { -spin };
                let squash = (w.load / (275_000.0 * PICKUP_WHEEL_RADIUS)).clamp(0.0, 0.085);
                let centre = w.at + up * (PICKUP_WHEEL_RADIUS * (1.0 - squash));
                let turn = outer * Quat::from_axis_angle(V3::RIGHT, -unroll);
                let weight = (w.load / 450.0).clamp(0.0, 1.0);
                out.push(Body {
                    shape: Shape::DerbyMonsterWheel,
                    at: centre,
                    turn,
                    scale: PICKUP_WHEEL_RADIUS as f32,
                    tint: [1.0; 3],
                    pose: [unroll as f32, weight as f32, squash as f32, 0.0],
                    vel,
                });
            }
            if include_driver {
                put(
                    &mut out,
                    Shape::DerbyDriverBeard,
                    lift + v3(-0.40, 0.70, -0.36),
                    Quat::IDENTITY,
                    0.94,
                    [1.0; 3],
                    driver_pose(steer_norm, false, anim),
                );
            }
        }

        // 2. Mountain snowmobile + plywood shark fin & nose flames + milk crate + tall goggles rider
        RivalKind::Snowmobile => {
            let paint = [0.68, 0.06, 0.04];
            put(&mut out, Shape::SledHull, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, lamps]);
            put(&mut out, Shape::DerbySledKit, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            let belt = (car.wheels[2].at + car.wheels[3].at) * 0.5
                + att.forward() * car.make.back;
            out.push(Body {
                shape: Shape::SledTrack,
                at: belt,
                turn: att,
                scale: 1.0,
                tint: paint,
                pose: [0.0; 4],
                vel,
            });
            for w in &car.wheels[..2] {
                out.push(Body {
                    shape: Shape::SledSki,
                    at: w.at,
                    turn: att * Quat::from_axis_angle(V3::UP, w.turned),
                    scale: 1.0,
                    tint: paint,
                    pose: [0.0; 4],
                    vel,
                });
            }
            put(&mut out, Shape::SledBars, v3(0.0, 0.99, 0.055), Quat::from_axis_angle(V3::UP, car.steer), 1.0, paint, [0.0; 4]);
            if !far {
                put(&mut out, Shape::SledDial, v3(0.0, 1.053, 0.319), Quat::from_axis_angle(V3::RIGHT, 0.76), 1.0, paint, [0.0; 4]);
            }
            if include_driver {
                let lean_x = 0.11 * car.lean;
                put(
                    &mut out,
                    Shape::DerbyDriverGoggles,
                    v3(lean_x, 0.62, -0.44),
                    Quat::IDENTITY,
                    0.98,
                    [1.0; 3],
                    driver_pose(steer_norm, true, DriverAnim { fore_lean: 0.1 + anim.fore_lean, ..anim }),
                );
            }
        }

        // 3. Quad bike with racks & bull horns + fat balloon tyres + pink-snowsuit rider astride
        RivalKind::QuadBike => {
            let paint = [0.10, 0.24, 0.08];
            put(&mut out, Shape::DerbyQuad, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, lamps]);
            put(
                &mut out,
                Shape::DerbyQuadBars,
                v3(QUAD_BARS_AT[0], QUAD_BARS_AT[1], QUAD_BARS_AT[2]),
                Quat::from_axis_angle(V3::UP, car.steer),
                1.0,
                paint,
                [0.0; 4],
            );
            let mounts = [
                (-QUAD_HALF_TRACK, QUAD_FRONT_AXLE),
                (QUAD_HALF_TRACK, QUAD_FRONT_AXLE),
                (-QUAD_HALF_TRACK, QUAD_REAR_AXLE),
                (QUAD_HALF_TRACK, QUAD_REAR_AXLE),
            ];
            let r_scale = car.make.radius / QUAD_WHEEL_RADIUS;
            for (i, (&(mx, mz), w)) in mounts.iter().zip(car.wheels.iter()).enumerate() {
                let left = i.is_multiple_of(2);
                let base_contact = car.pos + att.rotate(car.make.mount(i)) - up * (car.make.hangs() + car.make.radius);
                let bump = (w.at - base_contact).dot(up).clamp(-0.14, 0.14);
                let hub = att * Quat::from_axis_angle(V3::UP, w.turned);
                let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
                let spin = w.rolled * r_scale;
                let unroll = if left { spin } else { -spin };
                let squash = (w.load / (126_000.0 * QUAD_WHEEL_RADIUS)).clamp(0.0, 0.09);
                let local_at = v3(mx, QUAD_WHEEL_RADIUS + bump - QUAD_WHEEL_RADIUS * squash, mz);
                let turn = outer * Quat::from_axis_angle(V3::RIGHT, -unroll);
                let weight = (w.load / 450.0).clamp(0.0, 1.0);
                out.push(Body {
                    shape: Shape::DerbyQuadWheel,
                    at: floor + att.rotate(local_at),
                    turn,
                    scale: QUAD_WHEEL_RADIUS as f32,
                    tint: [1.0; 3],
                    pose: [unroll as f32, weight as f32, squash as f32, 0.0],
                    vel,
                });
            }
            if include_driver {
                put(
                    &mut out,
                    Shape::DerbyDriverSnowsuit,
                    v3(0.0, 0.68, -0.24),
                    Quat::IDENTITY,
                    0.98,
                    [1.0; 3],
                    driver_pose(steer_norm, true, anim),
                );
            }
        }

        // 4. Kart with white slatted garden chair & red lawnmower engine + round hi-vis driver
        RivalKind::GoKart => {
            let paint = [0.04, 0.22, 0.48];
            put(&mut out, Shape::Kart, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            put(&mut out, Shape::KartTail, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            put(&mut out, Shape::DerbyKartKit, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            if !far {
                let wheel_rot = Quat::from_axis_angle(V3::RIGHT, deg(29.0))
                    * Quat::from_axis_angle(V3::FORWARD, -3.4 * car.steer);
                put(&mut out, Shape::HandWheel, v3(0.0, 0.51, 0.21), wheel_rot, 0.72, [0.6; 3], [0.0; 4]);
            }
            for (i, w) in car.wheels.iter().enumerate() {
                let left = i.is_multiple_of(2);
                let hub = att * Quat::from_axis_angle(V3::UP, w.turned);
                let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
                let unroll = if left { w.rolled } else { -w.rolled };
                out.push(Body {
                    shape: Shape::RoadWheel,
                    at: w.at + up * car.make.radius,
                    turn: outer * Quat::from_axis_angle(V3::RIGHT, -unroll),
                    scale: car.make.radius as f32,
                    tint: [1.0; 3],
                    pose: [unroll as f32, (w.load / 450.0).clamp(0.0, 1.0) as f32, 0.0, 0.0],
                    vel,
                });
            }
            if include_driver {
                put(
                    &mut out,
                    Shape::DerbyDriverHiVis,
                    v3(0.0, 0.24, -0.28),
                    Quat::IDENTITY,
                    0.92,
                    [1.0; 3],
                    driver_pose(steer_norm, false, DriverAnim { fore_lean: 0.1 + anim.fore_lean, ..anim }),
                );
            }
        }

        // 5. Buggy with external scaffold cage & snowball bath tub + welding-apron driver
        RivalKind::Buggy => {
            let paint = [0.06, 0.34, 0.36];
            for shape in [Shape::Buggy, Shape::HarePanels, Shape::HareCooler, Shape::DerbyBuggyKit] {
                put(&mut out, shape, V3::ZERO, Quat::IDENTITY, 1.0, paint, [1.0, 0.5, 0.0, lamps]);
            }
            if !far {
                let wheel_rot = Quat::from_axis_angle(V3::RIGHT, deg(20.0))
                    * Quat::from_axis_angle(V3::FORWARD, -3.4 * car.steer);
                put(&mut out, Shape::HandWheel, v3(-0.36, 1.17, 0.21), wheel_rot, 1.0, [0.6; 3], [0.0; 4]);
            }
            let r = car.make.radius;
            for (i, w) in car.wheels.iter().enumerate() {
                let left = i.is_multiple_of(2);
                let hub = att * Quat::from_axis_angle(V3::UP, w.turned);
                let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
                let squash = (w.load / (126_000.0 * r)).clamp(0.0, 0.11);
                let centre = w.at + up * (r * (1.0 - squash));
                if !far {
                    let axle = if i < 2 { car.make.front } else { -car.make.back };
                    let root = floor + att.rotate(v3(0.0, 0.0, axle));
                    let frame = if left { att * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { att };
                    let pin = centre - outer.right() * 0.105;
                    let [x, y, z] = (frame.unrotate(pin - root) - v3(0.765, 0.40, 0.0)).to_f32();
                    out.push(Body {
                        shape: Shape::HareCorner,
                        at: root,
                        turn: frame,
                        scale: 1.0,
                        tint: [1.0; 3],
                        pose: [x, y, z, 0.0],
                        vel,
                    });
                }
                let unroll = if left { w.rolled } else { -w.rolled };
                out.push(Body {
                    shape: Shape::HareWheel,
                    at: centre,
                    turn: outer * Quat::from_axis_angle(V3::RIGHT, -unroll),
                    scale: r as f32,
                    tint: [1.0; 3],
                    pose: [unroll as f32, (w.load / 450.0).clamp(0.0, 1.0) as f32, squash as f32, 0.0],
                    vel,
                });
            }
            if include_driver {
                put(
                    &mut out,
                    Shape::DerbyDriverWelder,
                    v3(-0.36, 0.74, -0.32),
                    Quat::IDENTITY,
                    0.94,
                    [1.0; 3],
                    driver_pose(steer_norm, false, anim),
                );
            }
        }

        // 6. True-size RC car (~0.9 m) with 1.9 m whip flag, toy driver & overly bright LED bar
        RivalKind::TinyRc => {
            let paint = [0.78, 0.14, 0.03];
            put(&mut out, Shape::Odyssey, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, 1.0]);
            put(&mut out, Shape::DerbyRcKit, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, 1.0]);
            const RC_RADIUS: f64 = 0.116;
            let mounts = [(-0.23, 0.28), (0.23, 0.28), (-0.23, -0.28), (0.23, -0.28)];
            let r_scale = car.make.radius / RC_RADIUS;
            for (i, (&(mx, mz), w)) in mounts.iter().zip(car.wheels.iter()).enumerate() {
                let left = i.is_multiple_of(2);
                let hub = att * Quat::from_axis_angle(V3::UP, w.turned);
                let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
                let spin = w.rolled * r_scale;
                let unroll = if left { spin } else { -spin };
                out.push(Body {
                    shape: Shape::OdysseyWheel,
                    at: floor + att.rotate(v3(mx, RC_RADIUS, mz)),
                    turn: outer * Quat::from_axis_angle(V3::RIGHT, -unroll),
                    scale: RC_RADIUS as f32,
                    tint: [1.0; 3],
                    pose: [unroll as f32, (w.load / 28.0).clamp(0.0, 1.0) as f32, 0.0, 0.0],
                    vel,
                });
            }
        }
    }
    out
}

/// The old man in the dressing gown standing on the barn roof lookout deck, holding his radio
/// transmitter and turning smoothly to watch his tiny RC car wherever it goes on the track.
pub fn rc_owner_bodies(
    barn_at: [f64; 2],
    barn_y: f64,
    barn_heading: f64,
    rc_pos: V3,
    winner: bool,
) -> [Body; 2] {
    let barn_turn = Quat::from_heading_pitch_bank(barn_heading, 0.0, 0.0);
    let roof_spot = v3(barn_at[0], barn_y, barn_at[1]) + barn_turn.rotate(v3(0.0, 6.01, 3.15));
    let yaw = atan2(rc_pos.x - roof_spot.x, rc_pos.z - roof_spot.z);
    let turn = Quat::from_heading_pitch_bank(yaw, 0.0, 0.0);
    let posture = if winner { -9.5 } else { -4.5 };
    [
        Body {
            shape: Shape::DerbyDriverGown,
            at: roof_spot,
            turn,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0, posture, 0.0, 0.0],
            vel: V3::ZERO,
        },
        Body {
            shape: Shape::DerbyTransmitter,
            at: roof_spot + turn.rotate(v3(0.0, 1.08, 0.34)),
            turn,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel: V3::ZERO,
        },
    ]
}

/// Small white race number plates (`88`) placed flush on both sides of the player's own car during a derby.
pub fn player_plates(which: Which, floor: V3, att: Quat, vel: V3) -> Vec<Body> {
    let Some((x, y, z, scale)) = (match which {
        Which::Truck => Some((0.97, 0.96, 0.08, 1.0_f32)),
        Which::Rally | Which::Coupe | Which::Arc => Some((0.93, 0.68, 0.05, 0.92)),
        Which::Tourer | Which::Jade => Some((0.93, 0.72, 0.05, 0.92)),
        Which::Buggy | Which::Flux => Some((0.81, 0.70, -0.14, 0.85)),
        Which::Kart => Some((0.52, 0.34, 0.05, 0.55)),
        Which::Plough => Some((1.26, 1.48, 1.40, 1.05)),
        Which::FireEngine => Some((1.27, 1.50, 1.85, 1.05)),
        Which::Tug => Some((0.94, 0.88, 0.05, 0.95)),
        Which::Snowmobile => Some((0.40, 0.62, 0.08, 0.55)),
        Which::Odyssey => None,
    }) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(2);
    for side in [-1.0_f64, 1.0] {
        let rot = if side < 0.0 {
            Quat::from_axis_angle(V3::UP, deg(180.0))
        } else {
            Quat::IDENTITY
        };
        out.push(Body {
            shape: Shape::DerbyPlate,
            at: floor + att.rotate(v3(side * x, y, z)),
            turn: att * rot,
            scale,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel,
        });
    }
    out
}
