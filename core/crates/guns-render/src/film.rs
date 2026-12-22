//! How exposed light becomes display colour, worked out here once and baked into a small colour cube
//! that the graphics card looks up. The curve follows AgX by Troy Sobotka: bright colours lose
//! strength before they lose light, so the sun goes to white and a clear sky never turns to neon.

/// Texels along each edge of the cube.
pub const SIZE: u32 = 32;
/// The cube spans this many stops of exposed light either side of 1. Keep in step with develop.wgsl.
pub const DARKEST: f32 = -10.0;
pub const BRIGHTEST: f32 = 6.0;

type Rgb = [f32; 3];

/// Middle grey, in and out.
const GREY: f32 = 0.18;
/// How steeply tones rise through middle grey, and how gently they roll off at each end.
const CONTRAST: f32 = 2.55;
const TOE: f32 = 1.6;
const SHOULDER: f32 = 3.0;
/// Stops of light the curve spans below and above middle grey.
const BELOW: f32 = 9.5;
const ABOVE: f32 = 6.0;
/// Colour strength put back after the curve has taken some away.
const COLOUR: f32 = 1.24;

/// Mixes a little of every primary into the others, so that no display colour starts out pure.
const INSET: [Rgb; 3] = [
    [0.842_479, 0.078_433_6, 0.079_223_745],
    [0.042_328_242, 0.878_468_6, 0.079_166_13],
    [0.042_375_655, 0.078_433_6, 0.879_143],
];
/// Undoes `INSET`.
const OUTSET: [Rgb; 3] = [
    [1.196_879, -0.098_020_88, -0.099_029_745],
    [-0.052_896_85, 1.151_903_2, -0.098_961_18],
    [-0.052_971_635, -0.098_043_45, 1.151_073_7],
];

fn mix(m: &[Rgb; 3], c: Rgb) -> Rgb {
    m.map(|row| row[0] * c[0] + row[1] * c[1] + row[2] * c[2])
}

fn brightness(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Smooth S through (`pivot_x`, `pivot_y`) that starts at (0, 0) and ends at (1, 1).
fn s_curve(x: f32, pivot_x: f32, pivot_y: f32) -> f32 {
    let half = |x: f32, pivot_x: f32, pivot_y: f32, power: f32| {
        let reach = ((CONTRAST * pivot_x).powf(-power) * ((CONTRAST * pivot_x / pivot_y).powf(power) - 1.0)).powf(-1.0 / power);
        let t = CONTRAST * (pivot_x - x) / reach;
        pivot_y - reach * t / (1.0 + t.powf(power)).powf(1.0 / power)
    };
    if x < pivot_x { half(x, pivot_x, pivot_y, TOE) } else { 1.0 - half(1.0 - x, 1.0 - pivot_x, 1.0 - pivot_y, SHOULDER) }
}

/// Display light, 0..1 and linear, for exposed scene light where 0.18 is middle grey.
pub fn develop(light: Rgb) -> Rgb {
    let pivot_x = BELOW / (BELOW + ABOVE);
    let pivot_y = GREY.powf(1.0 / 2.2);
    let toned = mix(&INSET, light).map(|c| {
        let stops = (c.max(1e-6) / GREY).log2();
        s_curve(((stops + BELOW) / (BELOW + ABOVE)).clamp(0.0, 1.0), pivot_x, pivot_y).max(0.0).powf(2.2)
    });
    let out = mix(&OUTSET, toned);
    let grey = brightness(out);
    out.map(|c| (grey + (c - grey) * COLOUR).clamp(0.0, 1.0))
}

/// The cube, red fastest, as square roots of display light in half floats: roughly even steps to the
/// eye, and cheap to undo.
pub fn cube() -> Vec<[u16; 4]> {
    let at = |i: u32| (DARKEST + (BRIGHTEST - DARKEST) * i as f32 / (SIZE - 1) as f32).exp2();
    let mut out = Vec::with_capacity((SIZE * SIZE * SIZE) as usize);
    for b in 0..SIZE {
        for g in 0..SIZE {
            for r in 0..SIZE {
                let c = develop([at(r), at(g), at(b)]).map(|c| half(c.sqrt()));
                out.push([c[0], c[1], c[2], half(1.0)]);
            }
        }
    }
    out
}

/// Nearest half float to a number from 0 to 1.
fn half(x: f32) -> u16 {
    let bits = (x + f32::from_bits(0x1000)).to_bits();
    if x < 6.2e-5 { return (x * 16_777_216.0).round() as u16; }
    ((bits >> 13) - (112 << 10)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(x: f32) -> f32 {
        develop([x; 3])[1]
    }

    #[test]
    fn grey_stays_grey_and_keeps_its_order() {
        let mut before = -1.0;
        for i in 0..200 {
            let c = develop([(i as f32 * 0.08 - 9.0).exp2(); 3]);
            assert!((c[0] - c[1]).abs() < 2e-3 && (c[2] - c[1]).abs() < 2e-3, "{c:?}");
            assert!(c[1] >= before);
            before = c[1];
        }
    }

    #[test]
    fn middle_grey_is_kept_and_the_ends_are_black_and_white() {
        assert!((grey(GREY) - GREY).abs() < 2e-3, "{}", grey(GREY));
        assert!(grey(2e-4) < 0.002);
        assert!(grey(12.0) > 0.98);
    }

    #[test]
    fn bright_colour_turns_white_rather_than_neon() {
        let dim = develop([0.02, 0.06, 0.2]);
        let blinding = develop([1.0, 3.0, 10.0]);
        let strength = |c: Rgb| 1.0 - c[0] / c[2];
        assert!(strength(dim) > 0.6, "{dim:?}");
        assert!(strength(blinding) < 0.25, "{blinding:?}");
    }

    #[test]
    fn half_floats_are_right() {
        for (x, bits) in [(0.0, 0), (1.0, 0x3c00), (0.5, 0x3800), (0.75, 0x3a00)] {
            assert_eq!(half(x), bits, "{x}");
        }
    }
}
