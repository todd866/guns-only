//! A four-door saloon for passing traffic. The route follows the front
//! axle. The picture origin is the rear axle, 2.70 metres behind it.
use super::*;
use std::f32::consts::{PI, TAU};
type P = [f32; 3];
const PAINT: Ink = own(1., Stuff::Clearcoat);
const SATIN: Ink = ink([0.39, 0.41, 0.43], Stuff::Brushed);
const RUBBER: Ink = ink([0.012, 0.014, 0.018], Stuff::Dull);
const MID: P = [0., 0.55, 0.];
const AXLES: [f32; 2] = [-1.30, 1.40];
const ENDS: [f32; 2] = [-2.21, 2.16];
const BASE: [f32; 2] = [-1.69, 0.87];
const TOP: [f32; 2] = [-1.04, 0.06];

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn belt(z: f32) -> f32 {
    0.965 - 0.024 * z - 0.102 * (z - 0.98).max(0.).powi(2)
}
fn width(z: f32) -> f32 {
    0.891 - 0.106 * (z.abs() - 1.53).max(0.).powi(2)
}
fn pane(h: f32, u: f32, t: f32) -> P {
    let z = mix(mix(BASE[0], BASE[1], u), mix(TOP[0], TOP[1], u), t);
    [h * mix(0.776, 0.625, t), mix(belt(mix(BASE[0], BASE[1], u)), 1.391 + 0.088 * u * (1. - u), t), z]
}
fn screen(end: usize, u: f32, t: f32) -> P {
    let mut p = pane(u, end as f32, t);
    p[1] += (1. - u * u) * mix(0.027, 0.048, t);
    p
}

pub fn glass() -> Solid {
    let mut s = Solid::at([0., 0., 1.30]);
    for h in [-1., 1.] {
        s.skin([8, 2], |i, j| pane(h, i as f32 / 8., j as f32 / 2.), MID, &GLASS);
    }
    for end in 0..2 {
        s.skin([10, 2], |i, j| screen(end, i as f32 / 5. - 1., j as f32 / 2.), [0., 1., -0.3], &GLASS);
    }
    s
}

fn flank(h: f32, z: f32, y: f32) -> P {
    [h * (width(z) - 0.083 * (belt(z) - 0.076 - y)), y, z]
}
fn shoulder(h: f32, z: f32, j: u32) -> P {
    let (x, y) = [(0.776, 0.), (width(z) - 0.025, 0.016), (width(z), 0.076)][j as usize];
    [h * x, belt(z) - y, z]
}

pub fn shell() -> Solid {
    let mut s = Solid::at([0., 0., 1.30]);
    s.block([-0.65, 0.165, -2.08], [0.65, 0.32, 2.09], &RUBBER);
    for h in [-1., 1.] {
        s.skin([14, 2], |i, j| shoulder(h, mix(ENDS[0], ENDS[1], i as f32 / 14.), j), MID, &PAINT);
        for (a, b) in [(ENDS[0], -1.69), (-0.91, 1.01), (1.79, ENDS[1])] {
            let middle = a < 0. && b > 0.;
            let steps = if middle { 3 } else { 1 };
            s.skin(
                [steps, if middle { 4 } else { 3 }],
                |i, j| {
                    let z = mix(a, b, i as f32 / steps as f32);
                    let y = if middle {
                        [0.19, 0.294, 0.416, 0.782, belt(z) - 0.076][j as usize]
                    } else {
                        [0.19, 0.35, 0.52, belt(z) - 0.076][j as usize]
                    };
                    let mut p = flank(h, z, y);
                    let edge = if middle { i == 0 || i == steps } else { z.abs() < 2. };
                    if !edge && middle {
                        p[0] += h * [-0.052, 0.012, -0.017, 0.016, 0.][j as usize];
                    }
                    if !edge && !middle && j == 0 {
                        p[0] *= 0.935;
                    }
                    p
                },
                MID,
                &PAINT,
            );
        }
        for z in AXLES {
            let arc = |i: u32| {
                let (sn, cs) = (PI * i as f32 / 12.).sin_cos();
                flank(h, z + 0.39 * cs, 0.33 + 0.39 * sn)
            };
            s.skin(
                [12, 1],
                |i, j| {
                    let p = arc(i);
                    if j == 0 { p } else { flank(h, p[2], belt(p[2]) - 0.076) }
                },
                MID,
                &PAINT,
            );
            s.skin(
                [12, 1],
                |i, j| {
                    let mut p = arc(i);
                    if j == 1 {
                        p[0] = h * 0.61;
                    }
                    p
                },
                [0., 1., z],
                &BLACK,
            );
            s.face(&[[0.61 * h, 0.18, z - 0.40], [0.61 * h, 0.74, z - 0.40], [0.61 * h, 0.74, z + 0.40], [0.61 * h, 0.18, z + 0.40]], MID, &BLACK);
        }
        for (a, b) in [(0., 0.127), (0.96, 1.)] {
            s.skin(
                [1, 2],
                |i, j| {
                    let mut p = pane(h, mix(a, b, i as f32), j as f32 / 2.);
                    p[0] += h * 0.009;
                    p
                },
                MID,
                &PAINT,
            );
        }
    }
    for end in 0..2 {
        let z = ENDS[end];
        let f = if end == 0 { -1. } else { 1. };
        s.skin(
            [10, 2],
            |i, j| {
                let u = i as f32 / 5. - 1.;
                let t = j as f32 / 2.;
                let z = mix(BASE[end], z, t);
                let crease = if end == 1 && i.abs_diff(5) == 3 { 0.029 } else { 0. };
                [u * 0.776, belt(z) + (1. - u * u) * (0.027 + 0.041 * (PI * t).sin()) + crease * (PI * t).sin(), z]
            },
            MID,
            &PAINT,
        );
        s.skin(
            [10, 3],
            |i, j| {
                let u = i as f32 / 5. - 1.;
                let y = [belt(z) - 0.076, 0.52, 0.35, 0.19][j as usize];
                let mut p = flank(u, z, y);
                if j == 3 {
                    p[0] *= 0.935;
                }
                if j == 0 && i > 0 && i < 10 {
                    p = [0.776 * u * 1.25, belt(z) + 0.027 * (1. - (u * 1.25).powi(2)), z];
                }
                p[2] += f * (1. - u.powi(4)) * [0., 0.049, 0.07, -0.026][j as usize];
                p
            },
            MID,
            &PAINT,
        );
        for h in [-1., 1.] {
            s.face(&[shoulder(h, z, 0), shoulder(h, z, 1), shoulder(h, z, 2)], MID, &PAINT);
            s.skin(
                [1, 2],
                |i, j| {
                    let mut p = screen(end, h * (1. - 0.068 * i as f32), j as f32 / 2.);
                    p[2] += f * 0.009;
                    p
                },
                MID,
                &PAINT,
            );
        }
    }
    s.skin(
        [8, 4],
        |i, j| {
            let u = i as f32 / 4. - 1.;
            let mut p = pane(u, j as f32 / 4., 1.);
            p[1] += 0.048 * (1. - u * u);
            p
        },
        MID,
        &PAINT,
    );
    s
}

pub fn trim() -> Solid {
    let mut s = Solid::at([0., 0., 1.30]);
    let cloth = ink([0.053, 0.043, 0.039], Stuff::Dull);
    s.block([-0.747, 0.31, -1.65], [0.747, 0.933, -0.99], &cloth);
    s.block([-0.743, 0.31, 0.58], [0.743, 0.929, 0.88], &BLACK);
    let rim = |i: u32, r: f32| {
        let (sn, cs) = (i as f32 * TAU / 14.).sin_cos();
        [-0.372 + r * cs, 0.878 + r * sn, 0.249 + 0.37 * r * sn]
    };
    s.skin([14, 1], |i, j| rim(i, 0.176 - 0.029 * j as f32), [0., 0.70, 0.53], &RUBBER);
    s.block([-0.418, 0.824, 0.244], [-0.326, 0.903, 0.62], &BLACK);
    s.face(&[rim(0, 0.15), rim(7, 0.15), rim(8, 0.15), rim(13, 0.15)], [0., 0.7, 0.5], &BLACK);
    for h in [-1., 1.] {
        let x = 0.372 * h;
        s.block([x - 0.241, 0.39, -0.51], [x + 0.241, 1.037, -0.37], &cloth);
        s.block([x - 0.137, 1.03, -0.52], [x + 0.137, 1.225, -0.41], &cloth);
        s.block([x - 0.148, 0.929, -1.21], [x + 0.148, 1.087, -1.057], &cloth);
        s.block([0.71 * h - 0.033, 0.29, -1.26], [0.71 * h + 0.033, 0.93, 0.75], &BLACK);
        // Door gaps, handles, chrome sill and rubber window dividers.
        for z in [-0.894, -0.353, 0.742] {
            s.skin(
                [1, 2],
                |i, j| {
                    let t = j as f32 / 2.;
                    let mut p = flank(h, z + 0.011 * i as f32 + 0.044 * t, mix(belt(z) - 0.076, 0.235, t));
                    p[0] += 0.021 * h;
                    p
                },
                MID,
                &BLACK,
            );
        }
        for z in [-0.845, -0.286] {
            s.block([0.887 * h - 0.019, 0.79, z], [0.887 * h + 0.019, 0.814, z + 0.145], &SATIN);
        }
        s.block([0.838 * h - 0.022, 0.173, -0.909], [0.838 * h + 0.022, 0.223, 1.008], &BLACK);
        s.skin(
            [1, 2],
            |i, j| {
                let t = j as f32 / 2.;
                let mut p = pane(h, 0.503 + 0.038 * i as f32 + 0.083 * t, t);
                p[0] += 0.012 * h;
                p
            },
            MID,
            &RUBBER,
        );
        for (a, b) in [(0., 0.043), (0.961, 1.)] {
            s.skin(
                [8, 1],
                |i, j| {
                    let mut p = pane(h, i as f32 / 8., mix(a, b, j as f32));
                    p[0] += 0.013 * h;
                    p
                },
                MID,
                &SATIN,
            );
        }
        s.skin(
            [6, 1],
            |i, j| {
                let z = mix(-0.90, 1., i as f32 / 6.);
                let mut p = flank(h, z, 0.309 + 0.017 * j as f32);
                p[0] += 0.017 * h;
                p
            },
            MID,
            &SATIN,
        );
        // The pod's stalk sits on the leading edge of the side window.
        s.block([0.817 * h - 0.079, 0.959, 0.518], [0.817 * h + 0.079, 1.047, 0.568], &BLACK);
        let pod = |i: u32, j: u32| {
            let (sn, cs) = (i as f32 * TAU / 8.).sin_cos();
            let (r, z) = [(1., 0.472), (0.98, 0.545), (0.41, 0.613)][j as usize];
            [h * (0.948 + 0.112 * r * cs), 1.052 + 0.059 * r * sn, z]
        };
        let inside = [0.948 * h, 1.052, 0.545];
        s.skin([8, 2], pod, inside, &PAINT);
        for j in [0, 2] {
            s.face(&(0..8).map(|i| pod(i, j)).collect::<Vec<_>>(), inside, if j == 0 { &SATIN } else { &PAINT });
        }
        for axle in AXLES {
            s.skin(
                [12, 1],
                |i, j| {
                    let (sn, cs) = (PI * i as f32 / 12.).sin_cos();
                    let r = 0.39 + 0.022 * j as f32;
                    let mut p = flank(h, axle + r * cs, 0.33 + r * sn);
                    p[0] += 0.008 * h;
                    p
                },
                MID,
                &RUBBER,
            );
        }
    }
    for (end, &nose) in ENDS.iter().enumerate() {
        let f = if end == 1 { 1. } else { -1. };
        let strip = |s: &mut Solid, a: f32, b: f32, y: f32, t: f32, d: f32, tilt: f32, paint: Ink| {
            let p = |x: f32, k: f32| [x, y + k + tilt * x.abs(), nose + f * (d - 0.026 * x * x)];
            s.face(&[p(a, 0.), p(b, 0.), p(b, t), p(a, t)], MID, &paint);
        };
        s.skin(
            [10, 3],
            |i, j| {
                let u = i as f32 / 5. - 1.;
                let (y, d) = [(0.17, -0.12), (0.18, 0.046), (0.271, 0.094), (0.30, -0.067)][j as usize];
                [0.757 * u, y + 0.028 * u * u, nose + f * (d - 0.075 * u.powi(6))]
            },
            [0., 0.231, nose - f * 0.11],
            &RUBBER,
        );
        if end == 1 {
            strip(&mut s, -0.455, 0.455, 0.386, 0.24, 0.072, 0., RUBBER);
            for i in 0..5 {
                strip(&mut s, -0.433, 0.433, 0.406 + 0.046 * i as f32, 0.009, 0.08, 0., SATIN);
            }
            strip(&mut s, -0.65, 0.65, 0.235, 0.087, 0.082, 0., RUBBER);
            strip(&mut s, -0.058, 0.058, 0.465, 0.086, 0.089, 0., SATIN);
        } else {
            strip(&mut s, -0.74, 0.74, 0.683, 0.152, 0.057, 0., RUBBER);
            strip(&mut s, -0.205, 0.205, 0.414, 0.183, 0.074, 0., BLACK);
            strip(&mut s, -0.178, 0.178, 0.435, 0.138, 0.079, 0., ink([0.53, 0.51, 0.41], Stuff::Dull));
            strip(&mut s, -0.739, 0.739, 0.322, 0.026, 0.091, 0., SATIN);
            strip(&mut s, -0.393, 0.393, 0.729, 0.023, 0.068, 0., TAIL);
        }
        for h in [-1., 1.] {
            if end == 1 {
                strip(&mut s, 0.439 * h, 0.791 * h, 0.435, 0.141, 0.067, 0.093, BLACK);
                strip(&mut s, 0.46 * h, 0.764 * h, 0.477, 0.077, 0.074, 0.093, LAMP);
                strip(&mut s, 0.44 * h, 0.785 * h, 0.574, 0.012, 0.076, 0.093, SATIN);
            } else {
                strip(&mut s, 0.412 * h, 0.787 * h, 0.675, 0.135, 0.069, 0.043, TAIL);
                strip(&mut s, 0.433 * h, 0.788 * h, 0.72, 0.017, 0.073, 0.043, BLACK);
                strip(&mut s, 0.65 * h, 0.78 * h, 0.269, 0.023, 0.078, 0., TAIL);
            }
        }
    }
    s
}

pub fn wheel() -> Solid {
    let mut s = Solid::default();
    let point = |a: f32, r: f32, x: f32| [x, r * a.cos(), r * a.sin()];
    let ring = |i: u32, r: f32, x: f32| point(TAU * i as f32 / 20., r, x);
    let profile = [(0.98, -0.31), (1., 0.23), (0.908, 0.325), (0.67, 0.339)];
    s.skin(
        [20, 3],
        |i, j| {
            let (r, x) = profile[j as usize];
            ring(i, r, x)
        },
        [0.; 3],
        &RUBBER,
    );
    s.skin([20, 1], |i, j| if j == 0 { ring(i, 0.67, 0.339) } else { ring(i, 0.582, 0.315) }, [0.; 3], &SATIN);
    for (x, r, paint) in [(-0.31, 0.98, BLACK), (0.286, 0.593, IRON), (0.356, 0.161, SATIN)] {
        s.face(&(0..20).map(|i| ring(i, r, x)).collect::<Vec<_>>(), [0.; 3], &paint);
    }
    for i in 0..7 {
        let a = TAU * i as f32 / 7.;
        s.face(
            &[point(a - 0.27, 0.135, 0.35), point(a + 0.27, 0.135, 0.35), point(a + 0.196, 0.612, 0.329), point(a - 0.072, 0.612, 0.329)],
            [0.; 3],
            &SATIN,
        );
    }
    s
}
