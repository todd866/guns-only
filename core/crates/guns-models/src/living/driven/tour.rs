//! Turnagain Tourer. The two rows of seats, long roof, pillars and
//! window seals all use the same waist and roof stations.
use super::*;
use std::f32::consts::{PI, TAU};
type P = [f32; 3];
const MID: P = [0., 0.57, -0.1];
const SILL_TOP: f32 = 318. / 1000.;
const BLACK: Ink = ink([0.009, 0.011, 0.015], Stuff::Dull);
const SLATE: Ink = ink([0.067, 0.071, 0.083], Stuff::Brushed);
const ALLOY: Ink = ink([0.52, 0.49, 0.42], Stuff::Brushed);
const HIDE: Ink = ink([0.26, 0.101, 0.042], Stuff::Dull);
const END: [f32; 2] = [-2.137, 2.111];
const BASE: [f32; 2] = [-2.137, 0.856];
const TOP: [f32; 2] = [-1.838, 0.146];
const AXLES: [f32; 2] = [-1.44, 1.36];
fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}
fn waist(z: f32) -> f32 {
    0.954 - 0.016 * z - 0.082 * (z - 1.14).max(0.).powi(2)
}
fn width(z: f32) -> f32 {
    0.9 + 0.026 * (-5. * (z.abs() - 1.41).powi(2)).exp() - 0.136 * (z.abs() - 1.53).max(0.).powi(2)
}
fn pane(h: f32, u: f32, t: f32) -> P {
    let base = mix(BASE[0], BASE[1], u);
    let top = mix(TOP[0], TOP[1], u);
    let arc = u * (1. - u);
    [h * (mix(0.805, 0.709, t) + 0.052 * t * (1. - t)), mix(waist(base), 1.482 + 0.136 * arc, t), mix(base, top, t)]
}
fn screen(end: usize, u: f32, t: f32) -> P {
    let mut p = pane(u, end as f32, t);
    p[1] += (1. - u * u) * mix(0.016, 0.055, t);
    p
}
// Give both sides of each rolled seam the same tangent. Keep the trim,
// glass and shut lines sharp even where they meet the painted surface.
fn seam([x, y, z]: P) -> Option<P> {
    if !END.iter().any(|end| (end - z).abs() < 1e-5) {
        return None;
    }
    let side = x.signum();
    let end = z.signum();
    let drop = waist(z) - y;
    if x.abs() >= 0.805 - 1e-5 {
        let fall = (drop / 0.088).clamp(0., 1.);
        return Some([side * (0.19 + fall * 0.81), 0.92 * (1. - fall), end]);
    }
    if z > 0. && drop < 0.001 {
        return Some([0.045 * x, 0.92, 1.]);
    }
    None
}

// Wrap the outer panels, lamp inserts and window corners together. The bend
// starts beyond the tyres and has zero slope where it meets the straight wing.
fn form(mut s: Solid) -> Solid {
    for c in &mut s.corners {
        let [x, _, z] = c.at;
        let rolled = if c.normal[3] == Stuff::Clearcoat as i8 { seam(c.at) } else { None };
        let side = (x.abs() - 0.426).max(0.);
        let run = (z.abs() - 1.884).max(0.);
        if (side == 0. || run == 0.) && rolled.is_none() {
            continue;
        }
        let t = (run / 0.283).min(1.);
        let f = t * t * (3. - 2. * t);
        let slope = 6. * t * (1. - t) / 0.283;
        c.at[0] -= x.signum() * 0.87 * side * run * run;
        c.at[2] -= z.signum() * 0.438 * side * side * f;
        // Inverse transpose of the horizontal map, up to a common scale.
        let sign = x.signum() * z.signum();
        let xx = 1. - 0.87 * run * run;
        let xz = -sign * 1.74 * side * run;
        let zx = -sign * 0.876 * side * f;
        let zz = 1. - 0.438 * side * side * slope;
        let det = xx * zz - xz * zx;
        debug_assert!(det > 0.);
        let [u, v, w, _] = c.normal.map(f32::from);
        let [a, b, d] = rolled.unwrap_or([u, v, w]);
        let n = [zz * a - zx * d, det * b, xx * d - xz * a];
        let scale = 127. / n.iter().map(|v| v * v).sum::<f32>().sqrt();
        c.normal[..3].copy_from_slice(&n.map(|v| (v * scale) as i8));
    }
    s
}

pub fn glass() -> Solid {
    let mut s = Solid::default();
    both(|h| road_pane(&mut s,[16,5],6.,|i,j| pane(h,i as f32/16.,j as f32/5.),MID));
    for end in 0..2 {
        road_pane(&mut s,[14,5],[4.,5.][end],|i,j| screen(end,i as f32/7.-1.,j as f32/5.),[0.,1.,-0.5]);
    }
    form(s)
}
pub fn shell() -> Solid {
    let mut s = Solid::default();
    s.block([-0.64, 0.196, -2.09], [0.64, 0.31, 2.06], &BLACK);
    // Crown of the long roof, rising gently between the screen headers.
    s.skin(
        [14, 8],
        |i, j| {
            let u = i as f32 / 7. - 1.;
            let mut p = pane(u, j as f32 / 8., 1.);
            p[1] += (1. - u * u) * 0.055;
            p
        },
        MID,
        &PAINT,
    );
    s.skin(
        [14, 7],
        |i, j| {
            let u = i as f32 / 7. - 1.;
            let t = j as f32 / 7.;
            let z = mix(BASE[1], END[1], t);
            let rib = 0.039 * (-((u.abs() - 0.724) / 0.136).powi(2)).exp();
            [0.805 * u, waist(z) + 0.016 * (1. - u * u) + (0.026 * (1. - u * u) + rib) * (PI * t).sin(), z]
        },
        MID,
        &PAINT,
    );
    for end in 0..2 {
        let dir = if end == 0 { -1. } else { 1. };
        both(|h| {
            s.skin(
                [1, 5],
                |i, j| {
                    let mut p = screen(end, h * (1. - 0.079 * i as f32), j as f32 / 5.);
                    p[2] += dir * 0.007;
                    p
                },
                MID,
                &PAINT,
            );
            s.skin(
                [2, 5],
                |i, j| {
                    let t = j as f32 / 5.;
                    let u = if end == 0 { (0.119 - 0.064 * t) * i as f32 / 2. } else { 1. - 0.016 * i as f32 };
                    let mut p = pane(h, u, t);
                    p[0] += 0.008 * h;
                    p[2] += dir * 0.007 * (1. - i as f32 * 0.5);
                    p
                },
                MID,
                &PAINT,
            );
        });
    }
    // Follow the rear glass rather than drawing a flat black rectangle
    // across its curved corners. The wiper pivots in the lower seal.
    for (low,high) in [(0.,0.043),(0.943,1.)] {
        s.skin([10,1], |i,j| {
            let mut p = screen(0, (i as f32 / 5. - 1.) * 0.928, mix(low,high,j as f32));
            p[2] -= 0.006;
            p
        }, MID, &BLACK);
    }
    both(|h| s.skin([1,4], |i,j| {
        let mut p = screen(0,h*(0.891+0.035*i as f32),j as f32/4.);
        p[2] -= 0.005;
        p
    }, MID, &BLACK));
    s.block([-0.038,1.022,-2.151],[0.038,1.066,-2.098],&RUBBER);
    // Spoiler, including its underside and the high stop strip.
    s.skin(
        [12, 3],
        |i, j| {
            let u = i as f32 / 6. - 1.;
            let (y, z) = [(1.505, -1.72), (1.531, -1.994), (1.482, -2.019), (1.454, -1.816)][j as usize];
            [u * 0.73, y - 0.048 * u * u, z + 0.084 * u * u]
        },
        [0., 1.482, -1.90],
        &PAINT,
    );
    s.block([-0.298, 1.483, -2.025], [0.298, 1.502, -2.002], &ink(TAIL.color, Stuff::StopStrip));
    form(s)
}
fn shoulder(h: f32, z: f32, j: u32) -> P {
    let (x, d) = [(0.805, 0.), (width(z) - 0.041, 0.008), (width(z) - 0.009, 0.037), (width(z), 0.088)][j as usize];
    [h * x, waist(z) - d, z]
}
fn flank(h: f32, z: f32, y: f32) -> P {
    let t = (waist(z) - 0.088 - y) / (waist(z) - SILL_TOP);
    let middle = ((z + 1.02).min(0.94 - z) / 0.21).clamp(0., 1.);
    [h * (width(z) - 0.041 * t + middle * 0.019 * (TAU * t).sin()), y, z]
}
fn arch(h: f32, z: f32, i: u32, r: f32) -> P {
    let (sn, cs) = (PI * i as f32 / 14.).sin_cos();
    flank(h, z + r * cs, 0.35 + r * sn)
}
pub fn sides() -> Solid {
    let mut s = Solid::default();
    both(|h| {
        s.skin(
            [23, 3],
            |i, j| {
                let z = if i <= 16 { mix(BASE[0], BASE[1], i as f32 / 16.) } else { mix(BASE[1], END[1], (i - 16) as f32 / 7.) };
                shoulder(h, z, j)
            },
            MID,
            &PAINT,
        );
        for (a, b, n) in [(END[0], -1.86, 2), (-1.02, 0.94, 8), (1.78, END[1], 2)] {
            s.skin(
                [n, 6],
                |i, j| {
                    let z = mix(a, b, i as f32 / n as f32);
                    flank(h, z, mix(waist(z) - 0.088, 0.23, j as f32 / 6.))
                },
                MID,
                &PAINT,
            );
            s.skin(
                [n, 2],
                |i, j| {
                    let z = mix(a, b, i as f32 / n as f32);
                    let mut p = flank(h, z, [SILL_TOP, 0.259, 0.205][j as usize]);
                    p[0] += h * [0.012, 0.022, -0.012][j as usize];
                    p
                },
                MID,
                &RUBBER,
            );
        }
    });
    form(s)
}
pub fn arches() -> Solid {
    let mut s = Solid::default();
    both(|h| {
        for z in AXLES {
            s.skin(
                [14, 1],
                |i, j| {
                    let p = arch(h, z, i, 0.42);
                    if j == 0 { p } else { shoulder(h, p[2], 3) }
                },
                MID,
                &PAINT,
            );
            // Painted wing rolls into a black guard and a deep wheel well.
            s.skin(
                [14, 3],
                |i, j| {
                    let (r, lip) = [(0.443, 0.003), (0.418, 0.018), (0.393, 0.014), (0.393, 0.)][j as usize];
                    let mut p = arch(h, z, i, r);
                    p[0] = if j == 3 { 0.59 * h } else { p[0] + h * lip };
                    p
                },
                [0., 1., z],
                &RUBBER,
            );
            side(&mut s, h, [0.563, 0.59], [0.20, 0.81], [z - 0.42, z + 0.42], &BLACK);
            for sign in [-1., 1.] {
                side(&mut s, h, [0.655, 0.885], [0.211, 0.351], [z + sign * 0.415 - 0.025, z + sign * 0.415 + 0.025], &RUBBER);
            }
        }
        side(&mut s, h, [0.799, 0.888], [0.217, 0.259], [-1.01, 0.924], &SLATE);
        side(&mut s, h, [0.861, 0.891], [0.241, 0.253], [-0.977, 0.906], &ALLOY);
    });
    form(s)
}

// Both fascias use the same section as the ends of the wings.
fn fascia(s: &mut Solid, end: usize) {
    let z = END[end];
    let f = if end == 0 { -1. } else { 1. };
    let top = waist(z);
    s.skin(
        [16, 6],
        |i, j| {
            let u = i as f32 / 8. - 1.;
            if i == 0 || i == 16 {
                return flank(u, z, mix(top - 0.088, 0.23, j as f32 / 6.));
            }
            if j == 0 {
                let x = u * 8. / 7.;
                return [0.805 * x, top + 0.016 * (1. - x * x), z];
            }
            let y = mix(top - 0.088, 0.23, j as f32 / 6.);
            let mut p = flank(u, z, y);
            p[2] += f * (1. - u.powi(6)) * [0., 0.021, 0.027, 0.022, 0.043, 0.032, -0.028][j as usize];
            p
        },
        MID,
        &PAINT,
    );
    both(|h| s.face(&[shoulder(h, z, 0), shoulder(h, z, 1), shoulder(h, z, 2), shoulder(h, z, 3)], MID, &PAINT));
    s.skin(
        [16, 3],
        |i, j| {
            let u = i as f32 / 8. - 1.;
            let (y, d) = [(0.377, 0.003), (0.323, 0.071), (0.239, 0.066), (0.20, -0.096)][j as usize];
            [u * 0.83, y + 0.041 * u * u, z + f * (d - 0.093 * u.powi(6))]
        },
        [0., 0.27, z - f * 0.06],
        &RUBBER,
    );
    s.skin(
        [10, 2],
        |i, j| {
            let u = i as f32 / 5. - 1.;
            let (y, d) = [(0.306, 0.078), (0.237, 0.081), (0.194, -0.107)][j as usize];
            [0.592 * u, y + 0.052 * u.powi(4), z + f * (d - 0.008 * u * u)]
        },
        [0., 0.29, z - f * 0.08],
        &STEEL,
    );
}
fn band(s: &mut Solid, end: usize, x: [f32; 2], y: [f32; 2], rise: f32, d: f32, paint: Ink) {
    let f = if end == 0 { -1. } else { 1. };
    // Subdivide long inserts so the chrome and lenses follow the bumper.
    let span = (x[1] - x[0]).abs();
    let slices = if x[0].abs().max(x[1].abs()) < 0.45 { 1 } else { (span / 0.118).ceil() as u32 };
    s.skin(
        [slices, 1],
        |i, j| {
            let u = mix(x[0], x[1], i as f32 / slices as f32);
            [u, y[j as usize] + rise * u.abs(), END[end] + f * (d - 0.018 * u * u)]
        },
        MID,
        &paint,
    );
}
pub fn nose() -> Solid {
    let mut s = Solid::default();
    fascia(&mut s, 1);
    let grille = |h: f32, j: usize, d: f32| {
        let (w, y) = [(0.342, 0.432), (0.408, 0.476), (0.472, 0.721), (0.444, 0.759)][j];
        [h * w, y, END[1] + d]
    };
    s.face(
        &[-1., 1.].into_iter().flat_map(|h| (0..4).map(move |i| grille(h, if h < 0. { i } else { 3 - i }, 0.052))).collect::<Vec<_>>(),
        MID,
        &BLACK,
    );
    both(|h| {
        for i in 0..3 {
            s.face(&[grille(h, i, 0.061), grille(h, i + 1, 0.061), grille(0.962 * h, i + 1, 0.068), grille(0.962 * h, i, 0.068)], MID, &ALLOY);
        }
        for i in 0..9 {
            let x = (i as f32 + 0.5) * 0.044;
            let p = |a: f32, b: f32| [h * (x * (0.83 + 0.17 * b) + a), 0.463 + b * 0.274, 2.177 - 0.031 * x * x];
            s.face(&[p(0., 0.), p(0.012, 0.), p(0.012, 1.), p(0., 1.)], MID, &SLATE);
        }
        let light = |s: &mut Solid, a, b, c, d, depth, paint| band(s, 1, [h * a, h * b], [c, d], 0.131, depth, paint);
        light(&mut s, 0.424, 0.809, 0.481, 0.638, 0.044, BLACK);
        light(&mut s, 0.464, 0.798, 0.591, 0.618, 0.058, LAMP);
        light(&mut s, 0.451, 0.712, 0.51, 0.534, 0.057, LAMP);
        // Two separate projector bowls behind the running light.
        for x in [0.531, 0.662] {
            let centre = [h * x, 0.562 + 0.131 * x, END[1]];
            let lens = |i: u32, j: u32| {
                let (sn, cs) = (TAU * i as f32 / 10.).sin_cos();
                let (r, d) = [(0.039, 0.048), (0.033, 0.064), (0.025, 0.057)][j as usize];
                [h * (x + r * cs), centre[1] + r * sn, END[1] + d - 0.018 * x * x]
            };
            s.skin([10, 2], lens, centre, &ALLOY);
            s.face(&(0..10).map(|i| lens(i, 2)).collect::<Vec<_>>(), centre, &ink([0.09, 0.15, 0.22], Stuff::Brushed));
        }
        light(&mut s, 0.75, 0.79, 0.504, 0.578, 0.058, AMBER);
        band(&mut s, 1, [h * 0.481, h * 0.759], [0.368, 0.495], 0.044, 0.052, IRON);
        for i in 0..3 {
            let y = 0.384 + 0.036 * i as f32;
            band(&mut s, 1, [h * 0.494, h * 0.751], [y, y + 0.012], 0.044, 0.059, BLACK);
        }
        let badge = |x: f32, y: f32| [h * x, y, 2.192];
        s.face(&[badge(0., 0.672), badge(0.092, 0.591), badge(0.049, 0.591), badge(0., 0.628)], MID, &ALLOY);
    });
    band(&mut s, 1, [-0.446, 0.446], [0.736, 0.758], 0., 0.073, ALLOY);
    band(&mut s, 1, [-0.383, 0.383], [0.352, 0.421], 0., 0.06, BLACK);
    form(s)
}

// A fictional mountain registration, in millimetres. Keep the dark
// stamping broad enough to read at normal chase-camera distance.
fn registration(s: &mut Solid, jade: bool) {
    let blue = ink([0.008,0.029,0.083], Stuff::Dull);
    let enamel = if jade { WHITE } else { ink([0.99,0.54,0.071],Stuff::Paint) };
    let mut stamp = |points:&[[i16;2]], depth:f32, colour:Ink| {
        let face = points.iter().map(|&[x,y]| [x as f32*0.001,y as f32*0.001,END[0]-depth]).collect::<Vec<_>>();
        s.face(&face,MID,&colour);
    };
    stamp(&[[-193,459],[193,459],[193,631],[-193,631]],0.054,BLACK);
    stamp(&[[-181,469],[181,469],[181,621],[-181,621]],0.057,enamel);
    stamp(&[[-181,603],[181,603],[181,621],[-181,621]],0.060,blue);
    stamp(&[[-160,488],[-110,573],[-58,488]],0.060,blue);
    stamp(&[[-128,488],[-71,589],[-14,488]],0.062,blue);
    stamp(&[[-88,559],[-71,589],[-71,568]],0.064,WHITE);
    stamp(&[[-71,568],[-71,589],[-53,557]],0.064,WHITE);
    // Read from behind, left to right. One stamping per powertrain.
    let bars: &[[i16;4]] = if jade {
        &[[5,575,46,590],[26,486,43,575],[67,575,146,590]]
    } else {
        &[[0,520,67,535],[3,535,19,590],[39,487,56,590],[83,575,147,590],
          [131,535,147,575],[83,528,147,542],[83,500,99,528],[83,486,147,501]]
    };
    if jade { stamp(&[[83,486],[103,486],[145,576],[125,576]],0.061,blue); }
    for &[x,y,r,t] in bars {
        stamp(&[[x,y],[r,y],[r,t],[x,t]],0.061,blue);
    }
    both(|h| {
        let x = (168.*h) as i16;
        stamp(&[[x-6,548],[x,541],[x+6,548],[x,555]],0.061,STEEL);
    });
}

pub fn tail() -> Solid {
    let mut s = Solid::default();
    fascia(&mut s, 0);
    band(&mut s, 0, [-0.777, 0.777], [0.754, 0.899], 0., 0.044, BLACK);
    band(&mut s, 0, [-0.596, 0.596], [0.813, 0.836], 0., 0.05, ink(TAIL.color, Stuff::RunningStrip));
    registration(&mut s,false);
    // A sheltered pull with a brushed lip and a reversing camera.
    band(&mut s,0,[-0.238,0.238],[0.636,0.678],0.,0.057,BLACK);
    band(&mut s,0,[-0.245,0.245],[0.658,0.678],0.,0.067,ALLOY);
    band(&mut s,0,[-0.016,0.016],[0.636,0.655],0.,0.069,SLATE);
    both(|h| {
        // Twin peaks echo the bonnet crest.
        let p = |x:f32,y:f32| [h*x,y,END[0]-0.054];
        s.face(&[p(0.,0.699),p(0.076,0.754),p(0.07,0.727),p(0.,0.68)],MID,&STEEL);
        s.face(&[p(0.076,0.754),p(0.115,0.695),p(0.092,0.695),p(0.07,0.727)],MID,&ALLOY);
    });
    both(|h| {
        let lens = |s: &mut Solid, a, b, c, d, depth, paint| band(s, 0, [h * a, h * b], [c, d], 0., depth, paint);
        // A tapered return on the quarter panel carries the blade past the hatch.
        for (a, b, c, d, depth, paint) in
            [(0.66, 0.907, 0.814, 0.884, 0.006, BLACK), (0.847, 0.891, 0.843, 0.874, 0.014, TAIL), (0.698, 0.726, 0.824, 0.83, 0.014, TAIL)]
        {
            s.skin(
                [5, 1],
                |i, j| {
                    let t = i as f32 / 5.;
                    let y = mix(mix(a, b, j as f32), mix(c, d, j as f32), t);
                    let (x, z) = match i {
                        0 => (0.789, END[0] - 0.034 - depth),
                        1 => (0.843 + depth, END[0] - 0.026 - depth),
                        _ => {
                            let z = END[0] + 0.322 * (i - 2) as f32 / 3.;
                            (width(z) + depth, z)
                        }
                    };
                    [h * x, y, z]
                },
                MID,
                &paint,
            );
        }
        lens(&mut s, 0.583, 0.811, 0.592, 0.938, 0.048, BLACK);
        lens(&mut s, 0.44, 0.799, 0.851, 0.902, 0.063, TAIL);
        lens(&mut s, 0.746, 0.799, 0.631, 0.854, 0.063, TAIL);
        lens(&mut s, 0.625, 0.762, 0.631, 0.661, 0.064, TAIL);
        lens(&mut s, 0.614, 0.71, 0.711, 0.748, 0.06, ink([0.46, 0.49, 0.52], Stuff::BackupLamp));
        lens(&mut s, 0.612, 0.731, 0.769, 0.803, 0.062, AMBER);
        lens(&mut s, 0.627, 0.773, 0.398, 0.427, 0.052, ink([0.24,0.007,0.004],Stuff::Paint));
        for i in 0..3 {
            let x = 0.126 + i as f32 * 0.136;
            lens(&mut s, x, x + 0.031, 0.243, 0.303, 0.083, SLATE);
        }
        // A pair of oval stainless outlets.
        let pipe = |i: u32, j: u32| {
            let (sn, cs) = (TAU * i as f32 / 12.).sin_cos();
            let (r, z) = [(1., -2.065), (1., -2.218), (0.78, -2.218)][j as usize];
            [h * (0.692 + 0.081 * r * cs), 0.292 + 0.043 * r * sn, z]
        };
        s.skin([12, 2], pipe, [0.692 * h, 0.292, -2.115], &ALLOY);
        s.face(&(0..12).map(|i| pipe(i, 2)).collect::<Vec<_>>(), MID, &BLACK);
    });
    rear_wiper(&mut s);
    form(s)
}

fn rear_wiper(s: &mut Solid) {
    // Wiper follows the rake of the rear window.
    s.limb([0., 1.046, -2.134], [0.307, 1.096, -2.102], [0.014, 0.011], &BLACK);
    s.limb([0.069, 1.096, -2.105], [0.551, 1.096, -2.105], [0.011, 0.009], &BLACK);
}

// Recessed matrix pods beneath a single swept daylight blade.
pub fn jade_nose() -> Solid {
    let mut s = Solid::default();
    fascia(&mut s, 1);
    both(|h| {
        let mut strip = |a, b, y, top, slope, d, paint| band(&mut s, 1, [h*a,h*b], [y,top], slope,d,paint);
        strip(0.,0.815,0.617,0.706,0.065,0.046,BLACK);
        strip(0.066,0.804,0.669,0.69,0.065,0.056,LAMP);
        strip(0.464,0.81,0.521,0.628,0.065,0.048,BLACK);
        for i in 0..4 {
            let x = 0.486 + i as f32 * 0.071;
            strip(x,x+0.058,0.546,0.613,0.065,0.055,SLATE);
            strip(x+0.007,x+0.051,0.562,0.601,0.065,0.061,LAMP);
        }
        strip(0.78,0.8,0.553,0.659,0.065,0.058,AMBER);
        strip(0.,0.532,0.337,0.479,-0.043,0.054,BLACK);
        for i in 0..3 {
            let y=0.353+i as f32*0.037;
            strip(0.,0.514,y,y+0.009,-0.043,0.063,SLATE);
        }
        // A folded intake surround and a small split diamond in the visor.
        let mut facet=|points:[(f32,f32);4],d:f32,paint| {
            s.face(&points.map(|(x,y)|[h*x,y,END[1]+d-0.018*x*x]),MID,&paint);
        };
        facet([(0.53,0.315),(0.706,0.389),(0.782,0.559),(0.639,0.531)],0.055,BLACK);
        facet([(0.719,0.374),(0.789,0.56),(0.682,0.397),(0.516,0.309)],0.065,ALLOY);
        facet([(0.064,0.668),(0.008,0.613),(0.034,0.668),(0.008,0.714)],0.069,ALLOY);
    });
    form(s)
}

pub fn jade_tail() -> Solid {
    let mut s=Solid::default();
    fascia(&mut s,0);
    registration(&mut s,true);
    both(|h| {
        let mut strip=|a,b,y,top,slope,d,paint| band(&mut s,0,[h*a,h*b],[y,top],slope,d,paint);
        strip(0.,0.824,0.68,0.866,0.061,0.047,BLACK);
        strip(0.,0.812,0.812,0.84,0.061,0.056,ink(TAIL.color,Stuff::RunningStrip));
        strip(0.247,0.416,0.714,0.741,0.061,0.054,ink([0.46,0.49,0.52],Stuff::BackupLamp));
        strip(0.603,0.77,0.38,0.404,0.049,0.057,ink([0.24,0.007,0.004],Stuff::Paint));
        strip(0.,0.58,0.242,0.309,0.018,0.087,BLACK);
        for x in [0.15,0.313,0.476] {
            strip(x,x+0.02,0.234,0.314,0.018,0.092,SLATE);
        }
        for i in 0..6 {
            let x=0.438+i as f32*0.061;
            let bottom=0.773-i as f32*0.006;
            let p=|x:f32,y:f32|[h*x,y+0.061*x,END[0]-0.061+0.018*x*x];
            s.face(&[p(x,bottom),p(x+0.041,bottom),p(x+0.074,0.795),p(x+0.033,0.795)],MID,&TAIL);
        }
    });
    rear_wiper(&mut s);
    form(s)
}

// Extruded rail with a dark underside, a bright chamfer and swept feet.
// Heights are offsets from the same crown used by the roof skin.
fn roof_rail(s: &mut Solid, h: f32) {
    let stations: [(f32, f32, f32, f32); 9] = [
        (0.029, -0.010, -0.006, 0.012), (0.071, -0.010, 0.033, 0.027),
        (0.122, -0.010, 0.053, 0.030), (0.173, 0.026, 0.058, 0.026),
        (0.500, 0.029, 0.061, 0.026), (0.812, 0.026, 0.058, 0.026),
        (0.867, -0.010, 0.050, 0.030), (0.918, -0.010, 0.027, 0.026),
        (0.959, -0.010, -0.006, 0.012),
    ];
    let section = |i: usize| {
        let (u, bottom, top, w) = stations[i];
        let x = 0.568 - 0.035 * (u - 0.5).powi(2);
        let [_, y, z] = pane(h, u, 1.);
        let base = y + 0.055 * (1. - (x / 0.709).powi(2));
        let bevel = (top - bottom).min(0.032);
        let ring = [(-w, bottom), (w, bottom), (w, top - bevel * 0.63),
                    (w * 0.52, top), (-w * 0.74, top)];
        (ring.map(|(dx, dy)| [h * (x + dx), base + dy, z]), [h * x, base + (bottom + top) * 0.5, z])
    };
    for i in 0..stations.len() - 1 {
        let (a, inside) = section(i);
        let (b, _) = section(i + 1);
        for (j, paint) in [BLACK, SLATE, ALLOY, ALLOY, SLATE].iter().enumerate() {
            let k = (j + 1) % a.len();
            s.face(&[a[j], a[k], b[k], b[j]], inside, paint);
        }
    }
}

pub fn trim(jade: bool) -> Solid {
    let mut s = Solid::default();
    // Four sloping returns tie the registration recess to the hatch.
    let rim = [[-1.,-1.],[1.,-1.],[1.,1.],[-1.,1.]];
    for i in 0..4 {
        let point = |n:usize,outer:bool| {
            let [x,y] = rim[n%4];
            let (w,h,d) = if outer { (0.221,0.101,0.029) } else { (0.193,0.086,0.054) };
            [x*w,0.545+y*h,END[0]-d]
        };
        s.face(&[point(i,true),point(i+1,true),point(i+1,false),point(i,false)],MID,&PAINT);
    }
    both(|h| {
        // Tapered hatch cut, continuing below the light clusters into
        // the loading sill. Put the reveal on the rolled outer panel.
        let path = [(0.564,0.754,0.037),(0.564,0.555,0.041),
                    (0.546,0.473,0.049),(0.492,0.439,0.050),(0.,0.439,0.050)];
        s.skin([4,1],|i,j| {
            let (x,y,d) = path[i as usize];
            let offset = j as f32*0.009;
            [h*(x+if i<3 {offset} else {0.}),y-if i>=2 {offset} else {0.},END[0]-d]
        }, MID, &BLACK);
        // Reflector pockets and stainless scuff strip on the bumper.
        let (height,rise) = if jade { ([0.366,0.418],0.049) } else { ([0.38,0.441],0.) };
        band(&mut s,0,[h*0.596,h*0.792],height,rise,0.046,BLACK);
        band(&mut s,0,[0.,h*0.437],[0.356,0.369],0.018,0.054,ALLOY);
        for (u, v, w, paint) in [(0., 0., 0.034, PAINT), (0.297, 0.302, 0.018, BLACK), (0.605, 0.734, 0.022, BLACK), (1., 1., 0.017, PAINT)] {
            s.skin(
                [1, 5],
                |i, j| {
                    let t = j as f32 / 5.;
                    let mut p = pane(h, (mix(u, v, t) + w * (i as f32 * 2. - 1.)).clamp(0., 1.), t);
                    p[0] += h * 0.012;
                    p
                },
                MID,
                &paint,
            );
        }
        for (a, b, paint) in [(0., 0.027, ALLOY), (0.942, 0.98, BLACK), (0.98, 1., ALLOY)] {
            s.skin(
                [8, 1],
                |i, j| {
                    let mut p = pane(h, i as f32 / 8., mix(a, b, j as f32));
                    p[0] += h * 0.018;
                    p
                },
                MID,
                &paint,
            );
        }
        for z in [-1.006, -0.326, 0.781] {
            s.skin(
                [1, 6],
                |i, j| {
                    let mut p = flank(h, z + i as f32 * 0.009, mix(waist(z) - 0.088, 0.32, j as f32 / 6.));
                    p[0] += h * 0.009;
                    p
                },
                MID,
                &BLACK,
            );
        }
        for z in [-0.9, -0.21] {
            side(&mut s, h, [0.895, 0.937], [0.785, 0.82], [z - 0.088, z + 0.076], &SLATE);
            side(&mut s, h, [0.935, 0.943], [0.802, 0.82], [z - 0.077, z + 0.069], &ALLOY);
        }
        if !jade {
            roof_rail(&mut s, h);
        }
        s.limb([h * 0.738, 0.999, 0.564], [h * 0.944, 1.065, 0.503], [0.027, 0.024], &BLACK);
        let pod = |i: u32, j: u32| {
            let (sn, cs) = (TAU * i as f32 / 12.).sin_cos();
            let (r, z) = [(0.85, 0.434), (1., 0.472), (0.66, 0.577)][j as usize];
            [h * (0.968 + r * 0.116 * cs), 1.081 + r * 0.062 * sn, z]
        };
        s.skin([12, 2], pod, [h * 0.968, 1.081, 0.501], &PAINT);
        let back = [h * 0.968, 1.081, 0.501];
        door_mirror(&mut s,&(0..12).map(|i|pod(i,0)).collect::<Vec<_>>(),back,[0.116*0.85,0.062*0.85],1.16);
        s.face(&(0..12).map(|i|pod(i,2)).collect::<Vec<_>>(),back,&PAINT);
    });
    form(s)
}

pub fn cab() -> Solid {
    let mut s = Solid::default();
    both(|h| {
        // Upholstered inner return between the windscreen and side window.
        s.skin(
            [1, 5],
            |i, j| {
                let t = j as f32 / 5.;
                let mut p = if i == 0 { screen(1, h * 0.922, t) } else { pane(h, 0.968, t) };
                p[0] -= 0.009 * h;
                p[2] -= 0.009;
                p
            },
            [h, 1.2, 1.],
            &SLATE,
        );
        s.face(&[[h * 0.744, 0.93, 0.383], [h * 0.744, 0.934, 0.844], [h * 0.741, 1.151, 0.519]], [h, 1., 0.5], &BLACK);
        for z in [-0.54, -1.416] {
            side(&mut s, h, [0.094, 0.625], [0.379, 0.496], [z, z + 0.48], &HIDE);
            // Wrap the bolsters around a broad back with a recessed centre.
            // The lower ring sits inside the cushion.
            let back = |i: u32, j: u32| {
                let (y, w, rake) = [(0.46, 0.253, 0.), (0.90, 0.267, 0.08), (1.048, 0.189, 0.107)][j as usize];
                let (x, d) = [(-0.76, -0.067), (0.76, -0.067), (1., -0.019), (1., 0.092),
                              (0.80, 0.132), (0.61, 0.053), (-0.61, 0.053), (-0.80, 0.132),
                              (-1., 0.092), (-1., -0.019)][i as usize % 10];
                [h * (0.36 + x * w), y, z - rake + d * if j == 2 { 0.62 } else { 1. }]
            };
            let inside = [h * 0.36, 0.8, z - 0.068];
            for i in 0..10 {
                let paint = if i == 0 { SLATE } else { HIDE };
                for j in 0..2 {
                    let quad = [back(i, j), back(i + 1, j), back(i + 1, j + 1), back(i, j + 1)];
                    // The inside edges of the bolsters face the occupant.
                    let mut core = inside;
                    if i == 4 || i == 6 {
                        core[0] += h * if i == 4 { 0.174 } else { -0.174 };
                    }
                    s.face(&quad, core, &paint);
                }
            }
            // Cap the two raised wings separately so the central panel
            // cannot bridge the recess or overlap the bolster triangles.
            for indices in [[2, 3, 4, 5], [6, 7, 8, 9]] {
                s.face(&indices.map(|i| back(i, 2)), inside, &HIDE);
            }
            s.face(&[0, 1, 2, 5, 6, 9].map(|i| back(i, 2)), inside, &HIDE);
            let pad = |i: u32, j: u32| {
                let (sn, cs) = (TAU * (i as f32 + 0.5) / 8.).sin_cos();
                let (y, w, d) = [(1.022, 0.129, 0.029), (1.168, 0.151, 0.079), (1.221, 0.116, 0.053)][j as usize];
                [h * (0.36 + w * cs), y, z - 0.098 + d * sn]
            };
            let centre = [h * 0.36, 1.13, z - 0.098];
            s.skin([8, 2], pad, centre, &HIDE);
            // The lower ring is buried in the shoulder padding.
            s.face(&(0..8).map(|i| pad(i, 2)).collect::<Vec<_>>(), centre, &HIDE);
        }
        side(&mut s, h, [0.749, 0.816], [0.359, 0.943], [-1.967, 0.778], &BLACK);
        side(&mut s, h, [0.721, 0.751], [0.779, 0.909], [-1.406, 0.596], &HIDE);
    });
    s.block([-0.746, 0.865, -2.122], [0.746, 0.914, -1.543], &BLACK);
    s.block([-0.146, 0.31, -0.6], [0.146, 0.59, 0.568], &SLATE);
    s.block([-0.795, 0.502, 0.537], [0.795, 0.856, 0.876], &BLACK);
    dash_skin(&mut s,
        [8, 2],
        |i, j| {
            let u = i as f32 / 4. - 1.;
            let (y, z) = [(0.843, 0.532), (0.927, 0.611), (0.964, 0.863)][j as usize];
            [u * 0.794, y - 0.016 * u * u, z]
        },
        [0., 0.55, 0.77],
        0.532, 0.863, 0.888,
    );
    s.block([-0.129, 0.623, 0.513], [0.762, 0.809, 0.542], &HIDE);
    s.block([-0.129, 0.804, 0.508], [0.762, 0.815, 0.542], &ALLOY);
    for (x, w) in [(-0.676, 0.065), (0.011, 0.118), (0.654, 0.069)] {
        s.block([x - w, 0.72, 0.482], [x + w, 0.796, 0.54], &BLACK);
        for y in [0.738, 0.757, 0.776] {
            // Only the folded leading edge projects from the vent housing.
            let edge = |x: f32| [[x, y, 0.483], [x, y + 0.002, 0.478], [x, y + 0.006, 0.483]];
            let (a, b) = (edge(x - w), edge(x + w));
            for i in 0..2 {
                s.face(&[a[i], b[i], b[i + 1], a[i + 1]], [x, y + 0.002, 0.484], &SLATE);
            }
        }
    }
    for x in [-0.066, 0.011, 0.088] {
        let knob = |i: u32, j: u32| {
            let (sn, cs) = (TAU * i as f32 / 10.).sin_cos();
            [x + 0.028 * cs, 0.664 + 0.028 * sn, 0.463 + 0.051 * j as f32]
        };
        s.skin([10, 1], knob, [x, 0.664, 0.49], &ALLOY);
        s.face(&(0..10).map(|i| knob(i, 0)).collect::<Vec<_>>(), MID, &BLACK);
    }
    form(s)
}

pub fn wheel() -> Solid {
    let mut s = super::north::barrel();
    let point = |a: f32, r: f32, x: f32| [x, a.cos() * r, a.sin() * r];
    for i in 0..5 {
        let a = TAU * i as f32 / 5.;
        for h in [-1., 1.] {
            let root = point(a, 0.112, 0.299);
            let edge = point(a + h * 0.295, 0.18, 0.258);
            let tip = point(a + h * 0.299, 0.622, 0.345);
            let fork = point(a + h * 0.174, 0.619, 0.332);
            let elbow = point(a, 0.305, 0.315);
            s.face(&[root, edge, tip, fork, elbow], [0.; 3], &ALLOY);
            s.face(&[tip, edge, point(a + h * 0.323, 0.604, 0.244)], [0.; 3], &SLATE);
        }
        let [_, y, z] = point(a + PI / 5., 0.146, 0.);
        s.face(
            &(0..6)
                .map(|j| {
                    let [x, u, v] = point(TAU * j as f32 / 6., 0.028, 0.27);
                    [x, y + u, z + v]
                })
                .collect::<Vec<_>>(),
            [0.; 3],
            &ALLOY,
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_registration_has_raised_numerals_clear_of_the_enamel_and_no_lamp_material() {
        for jade in [false,true] {
            let mut s = Solid::default();
            registration(&mut s,jade);
            let digits: Vec<_> = s.corners.iter().filter(|c| c.at[0]>=0. && c.at[0]<0.16
                && (c.at[2] - (END[0]-0.061)).abs()<0.0001).collect();
            assert_eq!(digits.len(), if jade {16} else {32});
            assert!(digits.iter().all(|c| c.normal[3]==Stuff::Dull as i8 && c.normal[2] < -120
                && (0.48..0.60).contains(&c.at[1])));
            assert!(s.corners.iter().all(|c| c.at[2] < END[0]-0.05 && c.at[2] > END[0]-0.07));
        }
    }

    #[test]
    fn paint_meets_across_the_bonnet_and_both_wings() {
        let sides = sides();
        let bonnet = shell();
        for (end, face) in [(0, tail()), (1, nose())] {
            let shared = |part: &Solid| {
                part.corners
                    .iter()
                    .filter(|a| {
                        a.normal[3] == Stuff::Clearcoat as i8
                            && face.corners.iter().any(|b| a.normal == b.normal && (0..3).all(|k| (a.at[k] - b.at[k]).abs() < 1e-5))
                    })
                    .count()
            };
            assert!(shared(&sides) >= 14, "{end}");
            if end == 1 {
                assert!(shared(&bonnet) >= 15);
            }
        }
    }

    #[test]
    fn rolled_corners_keep_the_highlight_normal_to_the_panel() {
        // Sample a sloping patch either side of the point of interest.
        for h in [-1., 1.] {
            for end in END {
                for z in [end, end.signum() * 1.79] {
                    let mut patch = Solid::default();
                    patch.skin(
                        [2, 2],
                        |i, j| {
                            let u = (i as f32 - 1.) * 0.002;
                            let v = (j as f32 - 1.) * 0.002;
                            [h * (0.79 + u), 0.68 + v, z + end.signum() * (0.21 * v - 0.13 * u)]
                        },
                        MID,
                        &PAINT,
                    );
                    let original = patch.corners[4];
                    let bent = form(patch);
                    let middle = bent.corners[4];
                    if z == end {
                        assert!(middle.at[2].abs() < end.abs() - 0.04);
                        assert!(middle.at[0].abs() < original.at[0].abs());
                    } else {
                        assert_eq!(middle, original);
                    }
                    for (a, b) in [(3, 5), (1, 7)] {
                        let dot = (0..3).map(|k| (bent.corners[b].at[k] - bent.corners[a].at[k]) * f32::from(middle.normal[k])).sum::<f32>();
                        assert!(dot.abs() < 0.012, "{h} {z} {dot}");
                    }
                }
            }
        }
    }
}
