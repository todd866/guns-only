//! The dispenser is readable from either side. Measurements are in metres.
use super::props::{BLACK, ORANGE, STEEL, WHITE};
use super::shape::{Ink, Solid, Stuff, ink};

const LCD: Ink = ink([0.32, 0.95, 0.68], Stuff::Tube);
const BOOT: Ink = ink([0.012, 0.014, 0.016], Stuff::Dull);
const GREEN: Ink = ink([0.013, 0.29, 0.14], Stuff::Paint);

pub(super) fn dispenser(s: &mut Solid, side: f32, z: f32) {
    // u is right as seen by the customer, regardless of island orientation.
    let p = |u, y, out| [side * out, y, z + side * u];
    let panel = |s: &mut Solid, u: f32, y: f32, w: f32, h: f32, depth, color: &Ink| {
        s.face(
            &[
                p(u, y, depth),
                p(u + w, y, depth),
                p(u + w, y + h, depth),
                p(u, y + h, depth),
            ],
            [0., y, z],
            color,
        );
    };
    // A seven-segment display with separate decimal points.
    let digit = |s: &mut Solid, n: usize, x: f32, y: f32, k: f32, depth, paint: &Ink| {
        let mask = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f][n];
        for (i, (u, v, w, h)) in [
            (1., 10., 4., 1.),
            (5., 6., 1., 4.),
            (5., 1., 1., 4.),
            (1., 0., 4., 1.),
            (0., 1., 1., 4.),
            (0., 6., 1., 4.),
            (1., 5., 4., 1.),
        ]
        .into_iter()
        .enumerate()
        {
            if mask & (1 << i) != 0 {
                panel(s, x + u * k, y + v * k, w * k, h * k, depth, paint);
            }
        }
    };
    let first = z < 0.;
    // Number plaques above the pumps have a bright rim and a dark enamel inset.
    panel(s, -0.165, 2.63, 0.33, 0.44, 0.174, &STEEL);
    panel(s, -0.15, 2.645, 0.30, 0.41, 0.177, &BOOT);
    digit(
        s,
        if first { 1 } else { 2 },
        if first { -0.137 } else { -0.075 },
        2.71,
        0.025,
        0.181,
        &WHITE,
    );
    panel(s, -0.315, 1.418, 0.63, 0.26, 0.464, &STEEL);
    panel(s, -0.302, 1.429, 0.604, 0.238, 0.467, &BOOT);
    // The last sale stays on the meter when the handle returns to its hook.
    let digits = if first { [3, 7, 4, 1] } else { [5, 1, 7, 2] };
    for (j, n) in digits.into_iter().enumerate() {
        digit(s, n, -0.08 + j as f32 * 0.094, 1.49, 0.011, 0.47, &LCD);
    }
    panel(s, 0.091, 1.49, 0.014, 0.014, 0.47, &LCD);
    // Twin peaks, repeated from the fascia, above the card reader.
    for (x, h) in [(-0.272, 0.092), (-0.211, 0.061)] {
        s.face(
            &[
                p(x, 1.54, 0.47),
                p(x + 0.052, 1.54 + h, 0.47),
                p(x + 0.104, 1.54, 0.47),
            ],
            [0., 1.5, z],
            &WHITE,
        );
    }
    panel(s, -0.27, 1.201, 0.29, 0.17, 0.454, &BOOT);
    for (i, color) in [&STEEL, &GREEN, &ORANGE].into_iter().enumerate() {
        panel(
            s,
            -0.25 + i as f32 * 0.085,
            1.24,
            0.071,
            0.086,
            0.459,
            color,
        );
    }
    panel(s, 0.066, 1.265, 0.19, 0.072, 0.454, &STEEL);
    panel(s, 0.077, 1.29, 0.168, 0.02, 0.46, &BOOT);
    // A sunken toe kick and the narrow wear strip above it.
    panel(s, -0.43, 0.18, 0.86, 0.086, 0.434, &BOOT);
    panel(s, -0.43, 0.266, 0.86, 0.019, 0.434, &STEEL);
    // The feed drops in a loose U below the holster and stays inside the kerb.
    // Share triangular rings at bends. End caps are inside the socket and grip.
    let rings = [
        (-0.44, 1.74, 0.43, 0.02, 0.),
        (-0.51, 1.55, 0.62, 0.02, 0.),
        (-0.54, 0.57, 0.68, 0.020, 0.004),
        (-0.50, 0.37, 0.66, 0.016, 0.014),
        (-0.40, 0.32, 0.63, 0., 0.022),
        (-0.30, 0.38, 0.59, -0.017, 0.014),
        (-0.33, 0.86, 0.54, -0.02, -0.003),
    ]
    .map(|(u, y, out, du, dy)| {
        (
            p(u, y, out),
            [
                p(u + du, y + dy, out - 0.012),
                p(u - du, y - dy, out - 0.012),
                p(u, y, out + 0.024),
            ],
        )
    });
    for pair in rings.windows(2) {
        let (middle, a) = pair[0];
        let (_, b) = pair[1];
        for i in 0..3 {
            let j = (i + 1) % 3;
            s.face(&[a[i], a[j], b[j], b[i]], middle, &BOOT);
        }
    }
    panel(s, -0.42, 0.73, 0.20, 0.44, 0.435, &BLACK);
    s.limb(
        p(-0.33, 0.81, 0.54),
        p(-0.38, 1.07, 0.58),
        [0.043; 2],
        if first { &GREEN } else { &ORANGE },
    );
    s.limb(
        p(-0.38, 1.07, 0.58),
        p(-0.38, 1.15, 0.43),
        [0.027; 2],
        &STEEL,
    );
}

#[test]
fn pump_fittings_stay_inside_the_kerb_and_face_both_bays() {
    for side in [-1., 1.] {
        let mut s = Solid::default();
        dispenser(&mut s, side, 2.);
        assert!(
            s.corners.iter().all(|v| v.at.iter().all(|x| x.is_finite())
                && v.at[0].abs() < 0.84
                && v.at[1] > 0.17)
        );
        let digits: Vec<_> = s
            .corners
            .iter()
            .filter(|c| (c.at[0].abs() - 0.47).abs() < 0.0001)
            .collect();
        assert!(digits.len() >= 56 && digits.iter().all(|c| f32::from(c.normal[0]) * side > 120.));
        assert!(s.indices.len() / 3 <= 126);
    }
}
