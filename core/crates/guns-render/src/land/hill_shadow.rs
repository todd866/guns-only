//! Which hills stand between a place and the sun. The sun keeps still through a sortie, so one
//! sweep across the map answers for every height at once: anything lower than the answer is in shade.

use guns_core::V3;
use guns_world::{FAR_HALF, FAR_NODES, FAR_SPACING, HEIGHT_STEP, NEAR_NODES, NEAR_SPACING};

/// Height below which the sun is hidden, metres, and how far off the hill that hides it is, kilometres.
type Shade = [f32; 2];

/// Lower than any land, but within reach of the 16-bit numbers this ends up in.
const OPEN: f32 = -9000.0;

pub const NEAR: usize = NEAR_NODES / 2;

/// For the near square every 60 m, and the far one every 480 m.
pub fn sweep(near: &[u16], far: &[u16], sun: V3) -> (Vec<Shade>, Vec<Shade>) {
    let far = one(far, FAR_NODES, FAR_SPACING as f32, sun, |_, _| [OPEN, 0.0]);
    let near = one(near, NEAR, 2.0 * NEAR_SPACING as f32, sun, |east, north| {
        let cell = |v: f32| (((v as f64 + FAR_HALF) / FAR_SPACING).max(0.0) as usize).min(FAR_NODES - 1);
        far[cell(north) * FAR_NODES + cell(east)]
    });
    (near, far)
}

/// Walk away from the sun row by row. Each place looks one step toward the sun, at a place that has
/// already been answered.
fn one(heights: &[u16], side: usize, spacing: f32, sun: V3, beyond: impl Fn(f32, f32) -> Shade) -> Vec<Shade> {
    let flat = (sun.x * sun.x + sun.z * sun.z).sqrt().max(1e-6);
    let (east, north) = ((sun.x / flat) as f32, (sun.z / flat) as f32);
    let fall = (sun.y.max(0.01) / flat) as f32;
    let columns = east.abs() >= north.abs();
    let (main, other) = if columns { (east, north) } else { (north, east) };
    let slant = other / main.abs();
    let step = spacing * (1.0 + slant * slant).sqrt();
    let place = |a: usize, b: usize| if columns { b * side + a } else { a * side + b };
    let metres = |v: usize| v as f32 * spacing - side as f32 * spacing * 0.5;
    let mut out = vec![[OPEN, 0.0]; side * side];
    for walked in 0..side {
        let a = if main > 0.0 { side - 1 - walked } else { walked };
        let sunward = if main > 0.0 { a + 1 } else { a.wrapping_sub(1) };
        for b in 0..side {
            let from = b as f32 + slant;
            let first = from.floor();
            out[place(a, b)] = if walked == 0 || first < 0.0 || first as usize + 1 >= side {
                if columns { beyond(metres(a), metres(b)) } else { beyond(metres(b), metres(a)) }
            } else {
                let (p, q) = (place(sunward, first as usize), place(sunward, first as usize + 1));
                let part = from - first;
                let mix = |x: f32, y: f32| x * (1.0 - part) + y * part;
                let hill = mix(heights[p] as f32, heights[q] as f32) * HEIGHT_STEP as f32;
                let shade = mix(out[p][0], out[q][0]);
                let km = step * 1e-3;
                if hill >= shade { [hill - step * fall, km] } else { [(shade - step * fall).max(OPEN), mix(out[p][1], out[q][1]) + km] }
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::deg;

    #[test]
    fn a_hill_shades_what_lies_behind_it() {
        // One peak of 500 m on a plain, sun due west at 10 degrees.
        let side = 128;
        let mut h = vec![0u16; side * side];
        h[64 * side + 64] = (500.0 / HEIGHT_STEP) as u16;
        let sun = V3::from_heading(deg(270.0), deg(10.0));
        let shade = one(&h, side, 60.0, sun, |_, _| [OPEN, 0.0]);
        let east_of = |cells: usize| shade[64 * side + 64 + cells];
        let expected = 500.0 - 10.0 * 60.0 * (10f32).to_radians().tan();
        assert!((east_of(10)[0] - expected).abs() < 1.0, "{} {expected}", east_of(10)[0]);
        assert!((east_of(10)[1] - 0.6).abs() < 0.01);
        // Toward the sun, and far enough behind, the plain is lit.
        assert!(shade[64 * side + 54][0] < 0.0 && east_of(55)[0] < 0.0);
    }
}
