//! Working craft. The origin is amidships at the waterline.
use super::*;

const IVORY: Ink = ink([0.76, 0.73, 0.59], Stuff::Paint);
const SAFETY: Ink = ink([0.96, 0.22, 0.012], Stuff::Paint);
const OXIDE: Ink = ink([0.39, 0.052, 0.018], Stuff::Dull);

fn containers(s: &mut Solid, end: f32, rows: usize, columns: usize) {
    let paints = [OXIDE, ink([0.03, 0.21, 0.27], Stuff::Paint), IVORY, ink([0.62, 0.32, 0.04], Stuff::Paint)];
    for row in 0..rows {
        for col in 0..columns {
            let x = (col as f32 - (columns as f32 - 1.0) * 0.5) * 2.52;
            let z = end + 6.2 * row as f32;
            let high = if (row + col) % 3 == 0 { 2.5 } else { 5.1 };
            s.block([x - 1.2, 0.0, z], [x + 1.2, high, z + 6.0], &paints[(row * 3 + col) % 4]);
            s.block([x - 1.21, high, z - 0.01], [x + 1.21, high + 0.08, z + 6.02], &STEEL);
        }
    }
}

pub(super) fn barge() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-19.0, -1.0, 5.2], [-21.0, 1.5, 5.6], [21.0, 1.5, 5.6], [18.0, -1.0, 5.2]], &IRON, &BODY);
    s.block([-5.55, 1.5, -20.9], [5.55, 1.65, 20.9], &STEEL);
    s.shift[1] = 1.65;
    containers(&mut s, -15.5, 5, 4);
    s.shift[1] = 0.0;
    for x in [-5.45, 5.45] {
        s.block([x - 0.1, 1.65, -21.0], [x + 0.1, 1.95, 21.0], &SAFETY);
    }
    s
}

pub(super) fn freighter() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-32.0, -3.0, 5.4], [-34.0, 3.6, 6.9], [22.0, 3.6, 7.0], [37.0, 5.4, 0.35], [33.0, -3.0, 0.3]], &BODY, &BODY);
    s.block([-6.9, -0.6, -33.7], [6.9, 0.8, 21.4], &OXIDE);
    s.block([-6.92, 3.53, -33.9], [6.92, 3.76, 22.0], &IRON);
    s.shift[1] = 3.76;
    containers(&mut s, -12.0, 5, 4);
    s.shift[1] = 0.0;
    s.block([-5.3, 3.76, -28.0], [5.3, 12.2, -15.0], &IVORY);
    for y in [6.0, 9.0] {
        s.block([-5.4, y, -28.1], [5.4, y + 0.82, -14.95], &GLASS);
    }
    s.block([-6.6, 12.2, -21.0], [6.6, 13.2, -14.0], &IVORY);
    s.block([-6.5, 13.2, -20.9], [6.5, 14.8, -14.1], &GLASS);
    s.block([-6.7, 14.8, -21.1], [6.7, 15.2, -13.9], &IVORY);
    s.block([-1.6, 12.2, -27.6], [1.6, 17.8, -24.1], &SAFETY);
    s.block([-1.7, 16.9, -27.7], [1.7, 18.0, -24.0], &BLACK);
    s.block([-0.17, 15.2, -18.0], [0.17, 21.0, -17.6], &IVORY);
    s.block([-2.3, 19.0, -18.0], [2.3, 19.3, -17.6], &IVORY);
    s
}

pub(super) fn tug() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-7.1, -1.5, 2.4], [-7.8, 1.5, 3.1], [5.8, 1.5, 3.1], [8.5, 2.3, 1.5], [7.2, -1.5, 1.2]], &BODY, &BODY);
    s.block([-3.17, 1.18, -7.86], [3.17, 1.56, 5.8], &BLACK);
    s.block([-2.9, 1.56, -7.7], [2.9, 1.65, 5.75], &IRON);
    s.block([-2.1, 1.65, -2.4], [2.1, 4.3, 4.2], &IVORY);
    s.block([-2.5, 4.3, -1.6], [2.5, 4.56, 4.5], &SAFETY);
    s.slab(&[[-1.3, 4.56, 2.1], [-1.5, 6.0, 2.3], [4.2, 6.0, 2.3], [3.9, 4.56, 2.1]], &GLASS, &GLASS);
    s.block([-2.46, 6.0, -1.62], [2.46, 6.30, 4.4], &IVORY);
    for side in [-1.0, 1.0] {
        let x = side * 2.25;
        s.block([x - 0.32, 1.65, -3.4], [x + 0.32, 5.3, -2.6], &SAFETY);
        s.block([x - 0.34, 4.7, -3.44], [x + 0.34, 5.5, -2.58], &BLACK);
        for z in [-6.6, -3.8, -0.8, 2.2, 5.0] {
            s.block([side * 3.1 - 0.26, 0.47, z - 0.62], [side * 3.1 + 0.26, 1.68, z + 0.62], &BLACK);
        }
        s.limb([x, 4.5, -1.4], [x, 6.0, -1.5], [0.09; 2], &IVORY);
    }
    s.block([-0.08, 6.0, 1.0], [0.08, 9.1, 1.2], &STEEL);
    s.block([-1.1, 8.0, 1.0], [1.1, 8.16, 1.2], &IVORY);
    s.block([-1.2, 1.65, -6.8], [1.2, 2.4, -5.6], &SAFETY);
    s
}

pub(super) fn hawser() -> Solid {
    let mut s = Solid::default();
    s.block([-0.019, -0.019, 0.0], [0.019, 0.019, 1.0], &BODY);
    s
}

pub(super) fn seiner() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-3.5, -0.5, 1.1], [-3.8, 0.98, 1.36], [2.1, 1.12, 1.36], [4.3, 1.52, 0.16], [3.5, -0.5, 0.18]], &BODY, &BODY);
    s.block([-1.32, 0.98, -3.8], [1.32, 1.09, 2.12], &IRON);
    s.block([-1.0, 1.09, -0.54], [1.0, 1.98, 2.15], &IVORY);
    s.slab(&[[-0.54, 1.98, 1.0], [-0.52, 2.86, 0.94], [2.27, 2.86, 0.94], [2.1, 1.98, 1.0]], &GLASS, &GLASS);
    s.block([-1.14, 2.86, -0.78], [1.14, 3.02, 2.43], &IVORY);
    s.block([-0.05, 3.0, 0.7], [0.05, 4.65, 0.8], &STEEL);
    s.block([-0.66, 4.04, 0.7], [0.66, 4.18, 0.8], &IVORY);
    s.block([-0.6, 1.08, -2.2], [0.6, 1.65, -1.45], &IVORY);
    s.block([-0.65, 1.65, -2.21], [0.65, 1.71, -1.44], &SAFETY);
    for hand in [-1.0, 1.0] {
        let x = hand * 1.3;
        s.block([x - 0.04, 1.1, -3.7], [x + 0.04, 1.57, 2.0], &BODY);
        s.block([x - 0.055, 1.57, -3.7], [x + 0.055, 1.65, 2.0], &STEEL);
        s.limb([x, 1.54, -2.65], [x * 1.7, 3.8, -4.25], [0.026; 2], &BLACK);
        s.limb([x * 0.74, 1.95, -0.56], [x * 0.73, 2.9, -0.56], [0.05; 2], &IVORY);
        s.block([hand * 0.55 - 0.22, 0.22, -4.1], [hand * 0.55 + 0.22, 1.38, -3.72], &BLACK);
        s.block([hand * 0.55 - 0.22, 1.15, -4.11], [hand * 0.55 + 0.22, 1.23, -3.72], &STEEL);
    }
    for k in 0..12 {
        let p = |i: i32| {
            let (sn, cs) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            [0.5 + 0.32 * cs, 1.88 + 0.32 * sn, -0.65]
        };
        s.limb(p(k), p(k + 1), [0.078; 2], if k % 3 == 0 { &IVORY } else { &SAFETY });
    }
    s
}

pub(super) fn launch() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-2.45, -0.36, 0.7], [-2.55, 0.65, 1.03], [1.5, 0.77, 1.02], [3.1, 0.92, 0.1], [2.45, -0.14, 0.08]], &IVORY, &BODY);
    s.block([-0.93, 0.65, -2.4], [0.93, 0.79, 1.52], &BLACK);
    s.slab(&[[0.45, 0.8, 0.86], [0.19, 1.3, 0.77], [0.37, 1.3, 0.77], [1.05, 0.8, 0.92]], &GLASS, &GLASS);
    for h in [-1.0, 1.0] {
        let x = h * 0.47;
        s.block([x - 0.29, 0.77, -0.85], [x + 0.29, 1.08, -0.22], &IVORY);
        s.block([x - 0.29, 1.08, -0.9], [x + 0.29, 1.52, -0.76], &BODY);
        s.block([h - 0.065, 0.65, -2.55], [h + 0.065, 0.88, 1.4], &BODY);
        s.block([h - 0.08, 0.57, -2.56], [h + 0.08, 0.64, 1.41], &BLACK);
        s.block([x - 0.2, 0.13, -2.96], [x + 0.2, 1.04, -2.5], &IRON);
        s.block([x - 0.2, 0.85, -2.98], [x + 0.2, 0.96, -2.5], &IVORY);
    }
    s.block([-0.65, 1.1, -0.73], [-0.29, 1.61, -0.4], &SAFETY);
    s.block([-0.6, 1.6, -0.73], [-0.34, 1.88, -0.45], &BLACK);
    s
}

pub(super) fn buoy() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-0.7, -0.15, 0.7], [-0.9, 0.55, 0.9], [0.9, 0.55, 0.9], [0.7, -0.15, 0.7]], &BODY, &BODY);
    s.block([-0.34, 0.55, -0.34], [0.34, 3.0, 0.34], &BODY);
    s.block([-0.36, 1.65, -0.36], [0.36, 2.08, 0.36], &IVORY);
    s.block([-0.19, 3.0, -0.19], [0.19, 3.38, 0.19], &LAMP);
    s
}

pub(super) fn scout() -> Solid {
    let mut s = Solid::default();
    s.tube(
        &[
            [-4.6, 0., 0.3, 0.3],
            [-2.2, 0., 1.35, 1.35],
            [1.5, 0., 1.35, 1.35],
            [2.4, 0., 1.2, 1.2],
            [3.3, 0., 0.8, 0.8],
            [3.6, 0., 0.12, 0.12],
        ],
        16,
        |z, _| if z > 0.53 { GLASS } else { BODY },
    );
    for h in [-1., 1.] {
        s.limb([h * 0.86, -0.7, -2.], [h * 1.3, -1.6, 1.6], [0.1; 2], &IRON);
        s.block([h * 1.35 - 0.14, -1.69, -2.6], [h * 1.35 + 0.14, -1.5, 2.6], &IVORY);
        s.shift = [h * 1.6, 0., -1.];
        s.tube(&[[-1.4, 0., 0.46, 0.46], [-1., 0., 0.5, 0.5], [0.9, 0., 0.5, 0.5], [1.2, 0., 0.35, 0.35]], 10, |z, _| {
            if z < 0.15 { IRON } else { BODY }
        });
        s.block([-0.2, -0.2, 1.2], [0.2, 0.2, 1.3], &LAMP);
    }
    s.shift = [0.; 3];
    s.block([-0.6, 1., -1.], [0.6, 1.62, 0.35], &IVORY);
    s.limb([0., 1.6, -0.6], [0., 2.44, -0.6], [0.09; 2], &SAFETY);
    s.block([-2., -0.09, -4.], [2., 0.09, -3.2], &IRON);
    s
}

pub(super) fn nuclear() -> Solid {
    let mut s = Solid::default();
    s.tube(
        &[
            [-47., 0., 0.8, 0.8],
            [-40., 0., 2.4, 2.4],
            [-31., 0., 4.3, 4.3],
            [-19., 0., 5.4, 5.4],
            [26., 0., 5.4, 5.4],
            [37., 0., 4.9, 4.9],
            [43., 0., 3.4, 3.4],
            [46., 0., 1., 1.],
            [46.2, 0., 0.1, 0.1],
        ],
        20,
        |_, y| if y < -0.25 { OXIDE } else { BODY },
    );
    s.slab(&[[5., 4., 1.6], [7., 11.2, 1.1], [14., 11.2, 1.1], [17., 4., 1.6]], &IRON, &BODY);
    s.block([-1.14, 9.6, 11.], [1.14, 10.5, 14.3], &GLASS);
    s.block([-8., 7.8, 10.], [8., 8.2, 12.], &STEEL);
    for z in [8., 10.5, 12.] {
        s.limb([0., 11., z], [0., 18. - z * 0.35, z], [0.14; 2], &BLACK);
    }
    s.block([-0.48, -7., -42.], [0.48, 8., -37.], &BODY);
    s.block([-10., -0.34, -42.], [10., 0.34, -37.], &STEEL);
    for h in [-1., 1.] {
        s.limb([h * 1.6, 5.16, -20.], [h * 1.6, 5.16, 24.], [0.08; 2], &IVORY);
        s.limb([h * 0.6, 0., -47.], [h * 2., h * 1.8, -47.], [0.48; 2], &SAFETY);
    }
    s
}

pub(super) fn head() -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-2., 0., 1., 1.], [-0.5, 0., 2.1, 1.9], [1., 0., 1.6, 1.5], [2., -0.3, 1.4, 0.9], [4., -0.3, 1., 0.6]], 12, |_, y| {
        if y < -0.35 { IVORY } else { BODY }
    });
    for h in [-1., 1.] {
        s.limb([h * 1.2, 1., 0.], [h * 2.4, 3.6, -3.], [0.32, 0.07], &IVORY);
        s.limb([h * 1.58, 0.64, 0.5], [h * 1.32, 0.42, 1.8], [0.32, 0.22], &SAFETY);
        s.sheet(&[[h, 0., 0.], [h * 4., 2., -3.], [h * 2., -1., -2.]], &OXIDE);
    }
    s
}
pub(super) fn coil() -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-0.78, 0., 0.42, 0.44], [0., 0., 0.52, 0.54], [0.78, 0., 0.42, 0.44]], 10, |_, y| if y < -0.3 { IVORY } else { BODY });
    s.sheet(&[[0., 0.36, 0.38], [0., 1.15, -0.53], [0., 0.32, -0.48]], &SAFETY);
    s
}
pub(super) fn reef() -> Solid {
    let mut s = Solid::default();
    for j in 0..10 {
        for i in 0..24 {
            let p = |a: i32, b: i32| {
                let t = a as f32 * std::f32::consts::TAU / 24.;
                let r = guns_life::picture::reef_radius(t as f64, b as f64 * 0.1) as f32;
                [r * t.cos(), 100. - 10. * b as f32, r * t.sin()]
            };
            let band = ink([0.065 + 0.004 * j as f32, 0.235 - 0.013 * j as f32, 0.21 - 0.01 * j as f32], Stuff::Dull);
            let points = [p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)];
            s.face(&points[..if j == 0 { 3 } else { 4 }], [0., -1., 0.], &band);
        }
    }
    s
}
pub(super) fn stream() -> Solid {
    let mut s = Solid::default();
    for h in [-1., 1.] {
        s.limb([h * 1.4, 0., -1.], [0., 0., 1.7], [0.16; 2], &BODY);
    }
    s.limb([0., 0., -5.], [0., 0., 1.6], [0.09; 2], &BODY);
    s
}
pub(super) fn pulse() -> Solid {
    let mut s = Solid::default();
    let p = |i: i32| {
        let a = i as f32 * std::f32::consts::TAU / 32.;
        [a.cos(), a.sin(), 0.]
    };
    for i in 0..32 {
        s.limb(p(i), p(i + 1), [0.028; 2], &BODY);
    }
    s
}
