//! One metre-scale course on the Alaska strip and the Vegas field.
use crate::land::Land;
use guns_core::{Quat, V3, v3};
use guns_render::{
    guns_life::{Body, Shape},
    guns_world::base::rc_start,
};

pub(super) use guns_render::guns_world::base::{RC_GATES as GATES, RC_START as START};

pub(super) fn point(start: [f64; 2], [x, z]: [f64; 2]) -> [f64; 2] {
    [start[0] + x, start[1] + z]
}

pub(super) fn course(eye: V3, land: &dyn Land, time: f64, out: &mut Vec<Body>) {
    let Some(start) = rc_start(land.map()) else { return };
    let (east, north) = (eye.x-start[0], eye.z-start[1]-55.);
    if east*east + north*north > 450. * 450.
        || (eye - v3(start[0], land.height(start[0], start[1]), start[1]+55.)).length_sq() > 450. * 450.
    {
        return;
    }
    let mut add = |shape, x, z, h, scale, tint| {
        let [x, z] = point(start, [x, z]);
        out.push(Body {
            shape,
            at: v3(x, land.height(x, z) + 0.105, z),
            turn: Quat::from_heading_pitch_bank(h, 0., 0.),
            scale,
            tint,
            pose: if shape == Shape::OdysseySkywheel {
                // Both cameras share simulation time, including after a pause.
                let period = if scale > 1. { 44. } else { 30. };
                let rate = core::f64::consts::TAU / period;
                [(time.rem_euclid(period) * rate) as f32, 5.4, rate as f32, 0.]
            } else { [0.; 4] },
            vel: V3::ZERO,
        });
    };
    let cyan = [0.016, 0.63, 0.78];
    let coral = [0.96, 0.10, 0.025];
    if *land.map() == guns_render::guns_world::maps::PACIFIC {
        // Like the rally flags these soft markers yield to a car. The
        // chevrons face in, with the cloth outside the driveway.
        for (offset, z, scale) in [(5.6, -78., 0.76), (5.6, -48., 0.91), (6.2, -26., 1.1)] {
            add(Shape::StageFlag, -offset, z, WEST, scale, cyan);
            add(Shape::StageFlag, offset, z, 0., scale, coral);
        }
        // The finish towers above the two timing gates. Stand outside
        // the guy ropes, then step down along the clear braking lane.
        let [x,z] = GATES[3];
        for (offset, along, scale) in [(8.15, 0., 1.56), (6.2, 5., 0.93), (5.8, 10., 0.63)] {
            add(Shape::StageFlag, x-offset, z+along, WEST, scale, cyan);
            add(Shape::StageFlag, x+offset, z+along, 0., scale, coral);
        }
        for [x,z] in PITS {
            let team = if x < 0. { cyan } else { coral };
            let tint = if x.abs() > 13. { team.map(|c| c*0.48) } else { team };
            add(Shape::OdysseyPit, x, z, 0., 1., tint);
        }
    }
    for (shape, x, z, h, scale, blue) in LANDMARKS {
        add(shape, x, z, h, scale, if blue { cyan } else { coral });
    }
}

// The two service aprons flank the approach to the grid. Keep the front
// open so that a buggy can nose in between the weighted feet.
const PITS: [[f64;2]; 4] = [[-11.,-4.],[-15.4,-4.],[11.,-4.],[15.4,-4.]];

const WEST: f64 = core::f64::consts::PI;
const LANDMARKS: [(Shape, f64, f64, f64, f32, bool); 5] = [
    (Shape::OdysseyStrip, -10., 14., 0., 1., true),
    (Shape::OdysseyPyramid, 12., 24., WEST, 1.3, false),
    (Shape::OdysseySkywheel, 18., 56., WEST, 1.35, false),
    (Shape::OdysseyPyramid, -12., 78., 0., 1.85, true),
    (Shape::OdysseySkywheel, 8., 119., WEST, 0.72, true),
];

pub(super) fn obstacles(
    here: [f64; 2],
    reach: f64,
    land: &dyn Land,
    out: &mut Vec<super::under::Solid>,
) {
    let Some(start) = rc_start(land.map()) else { return };
    if *land.map() == guns_render::guns_world::maps::PACIFIC {
        for pit in PITS {
            let [x,z] = point(start,pit);
            if (x-here[0]).abs() > reach+2. || (z-here[1]).abs() > reach+2. { continue; }
            let top = land.height(x,z) + 2.6;
            for dx in [-1.84,1.84] {
                for dz in [-1.84,1.84] {
                    out.push(super::under::Solid { top, ..super::under::Solid::post([x+dx,z+dz],0.14) });
                }
            }
            out.push(super::under::Solid {
                top, half: [1.82,0.67], ..super::under::Solid::post([x,z+1.16],0.)
            });
        }
    }
    for (shape, x, z, h, scale, _) in LANDMARKS {
        let [x, z] = point(start, [x, z]);
        if (x - here[0]).abs() > reach + 12. || (z - here[1]).abs() > reach + 12. {
            continue;
        }
        let k = f64::from(scale);
        let dir = if h == 0. { 1. } else { -1. };
        let ground = land.height(x, z);
        let mut footprint = |offset: f64, half: [f64; 2], height: f64| {
            let at = [x, z + dir * k * offset];
            out.push(super::under::Solid {
                half: half.map(|v| v * k),
                top: ground + k * height,
                ..super::under::Solid::post(at, 0.)
            });
        };
        if shape == Shape::OdysseyPyramid {
            footprint(0., [3.; 2], 5.36);
        } else if shape == Shape::OdysseySkywheel {
            footprint(0., [2.55, 0.98], 0.28);
        } else {
            footprint(-1.8, [1.03, 4.7], 4.76);
            footprint(4.8, [0.8, 0.13], 8.9);
        }
    }
}
