//! Instanced Alaskan yard props built from `Making` primitives: stacked woodpile under a small roof,
//! low front-yard split-rail and board fences, a winter-only snowman with a scarf, a child's sled,
//! a winter-only snow shovel stuck in the bank, and a birdhouse on a cedar post.

use super::company::{Color, Making, METAL, WOOL};

/// Matches `made_of == 18u` in `scenery.wgsl`: drawn as matte `WOOL` in winter and culled in summer.
const WINTER_ONLY: i8 = 18;

const CEDAR: Color = [0.24, 0.155, 0.092];
const WEATHERED: Color = [0.21, 0.18, 0.145];
const BARK: Color = [0.105, 0.072, 0.048];
const SPLIT_WOOD: Color = [0.46, 0.33, 0.19];
const TIN_ROOF: Color = [0.18, 0.22, 0.20];
const WHITE_PAINT: Color = [0.74, 0.73, 0.69];
const SNOW_WHITE: Color = [0.80, 0.86, 0.94];
const SCARF_RED: Color = [0.56, 0.045, 0.035];
const COAL: Color = [0.025, 0.025, 0.028];
const CARROT: Color = [0.72, 0.24, 0.025];
const SLED_RED: Color = [0.48, 0.038, 0.028];
const SHOVEL_BLUE: Color = [0.045, 0.16, 0.38];
const BIRD_GREEN: Color = [0.065, 0.18, 0.11];

type Maker<'a> = (&'a str, &'a dyn Fn(&mut Making<'_>));

pub const MODELS: [Maker<'static>; 7] = [
    ("yard_woodpile", &woodpile),
    ("yard_fence_rail", &fence_rail),
    ("yard_fence_board", &fence_board),
    ("yard_snowman", &snowman),
    ("yard_sled", &sled),
    ("yard_shovel", &shovel),
    ("yard_birdhouse", &birdhouse),
];

/// Stacked cordwood under a low pitched timber roof (1.6 m wide along X, 0.75 m deep along Z, 1.5 m tall).
fn woodpile(m: &mut Making<'_>) {
    // Four corner posts sunk into the ground so sloped yards never leave a gap.
    for x in [-0.76_f32, 0.76] {
        m.slab([x - 0.045, -0.15, -0.34], [x + 0.045, 1.38, -0.25], CEDAR, WOOL);
        m.slab([x - 0.045, -0.15, 0.25], [x + 0.045, 1.24, 0.34], CEDAR, WOOL);
        // Side cross-brace holding the stack.
        m.slab([x - 0.035, 0.45, -0.30], [x + 0.035, 0.54, 0.30], CEDAR, WOOL);
    }
    // Bottom runners keeping logs off the snow.
    for z in [-0.20_f32, 0.20] {
        m.slab([-0.74, 0.0, z - 0.04], [0.74, 0.08, z + 0.04], BARK, WOOL);
    }
    // Stacked firewood core with bright split-end faces front & back and individual top logs.
    m.slab([-0.70, 0.08, -0.26], [0.70, 0.94, 0.26], BARK, WOOL);
    for row in 0..4_u32 {
        let y0 = 0.12 + row as f32 * 0.20;
        for col in 0..5_u32 {
            let x0 = -0.64 + col as f32 * 0.265 + if row % 2 == 1 { 0.06 } else { 0.0 };
            let shade = if (row + col).is_multiple_of(2) { SPLIT_WOOD } else { SPLIT_WOOD.map(|v| v * 0.84) };
            for z in [-0.272_f32, 0.272] {
                m.sheet(
                    [[x0, y0, z], [x0 + 0.21, y0, z], [x0 + 0.21, y0 + 0.15, z], [x0, y0 + 0.15, z]],
                    shade,
                    WOOL,
                );
            }
        }
    }
    // Sloped lean-to roof shedding snow forward.
    m.sheet([[-0.92, 1.44, -0.46], [0.92, 1.44, -0.46], [0.92, 1.24, 0.46], [-0.92, 1.24, 0.46]], TIN_ROOF, METAL);
    m.sheet([[-0.92, 1.49, -0.46], [0.92, 1.49, -0.46], [0.92, 1.29, 0.46], [-0.92, 1.29, 0.46]], TIN_ROOF, METAL);
}

/// Low Alaskan split-rail front-yard fence section (3.6 m wide along X, 0.95 m tall).
fn fence_rail(m: &mut Making<'_>) {
    for x in [-1.72_f32, 0.0, 1.72] {
        m.slab([x - 0.065, -0.20, -0.065], [x + 0.065, 0.96, 0.065], WEATHERED, WOOL);
    }
    for y in [0.42_f32, 0.78] {
        m.slab([-1.78, y - 0.045, 0.02], [1.78, y + 0.045, 0.09], CEDAR, WOOL);
    }
}

/// Low painted/cedar front-yard board fence section (3.6 m wide along X, 0.95 m tall).
fn fence_board(m: &mut Making<'_>) {
    for x in [-1.72_f32, 0.0, 1.72] {
        m.slab([x - 0.055, -0.20, -0.075], [x + 0.055, 0.96, 0.015], WEATHERED, WOOL);
    }
    for y in [0.30_f32, 0.74] {
        m.slab([-1.76, y - 0.035, 0.0], [1.76, y + 0.035, 0.045], WEATHERED, WOOL);
    }
    // Ten wide low fence boards with narrow gaps.
    for i in 0..10 {
        let x = -1.60 + i as f32 * 0.355;
        m.slab([x - 0.145, 0.04, 0.04], [x + 0.145, 0.94, 0.075], WHITE_PAINT, WOOL);
    }
}

/// A snow-only snowman with a red wool scarf, stick arms, coal eyes, and carrot nose.
fn snowman(m: &mut Making<'_>) {
    // Low-poly snowballs (built with frustums/octagons to stay lean on Apple TV while reading round).
    let snow_ball = |m: &mut Making<'_>, cy: f32, r: f32| {
        let h = r * 0.88;
        m.frustum([-r * 0.72, -r * 0.72], [r * 0.72, r * 0.72], cy - h, [-r, -r], [r, r], cy - h * 0.25, SNOW_WHITE, WINTER_ONLY);
        m.frustum([-r, -r], [r, r], cy - h * 0.25, [-r, -r], [r, r], cy + h * 0.25, SNOW_WHITE, WINTER_ONLY);
        m.frustum([-r, -r], [r, r], cy + h * 0.25, [-r * 0.65, -r * 0.65], [r * 0.65, r * 0.65], cy + h, SNOW_WHITE, WINTER_ONLY);
    };
    snow_ball(m, 0.34, 0.42);
    snow_ball(m, 0.86, 0.31);
    snow_ball(m, 1.28, 0.21);
    // Red wool scarf around neck and hanging down the front (+Z).
    m.slab([-0.24, 1.07, -0.24], [0.24, 1.16, 0.24], SCARF_RED, WINTER_ONLY);
    m.slab([0.08, 0.74, 0.24], [0.18, 1.12, 0.32], SCARF_RED, WINTER_ONLY);
    // Carrot nose (+Z) and coal eyes + buttons.
    m.stick([0.0, 1.29, 0.19], [0.0, 1.27, 0.36], [0.032, 0.008], CARROT, WINTER_ONLY);
    for x in [-0.07_f32, 0.07] {
        m.slab([x - 0.022, 1.33, 0.19], [x + 0.022, 1.375, 0.235], COAL, WINTER_ONLY);
    }
    for y in [0.76_f32, 0.90] {
        m.slab([-0.024, y - 0.024, 0.29], [0.024, y + 0.024, 0.335], COAL, WINTER_ONLY);
    }
    // Two twig arms.
    for side in [-1.0_f32, 1.0] {
        m.stick([side * 0.26, 0.92, 0.02], [side * 0.68, 1.12, 0.10], [0.022, 0.014], BARK, WINTER_ONLY);
    }
}

/// A child's wooden sled leaning back against the house wall (-Z).
fn sled(m: &mut Making<'_>) {
    // Lean back ~16 degrees from base (z = +0.18, y = 0) to top (z = -0.14, y = 1.10).
    let rail = |m: &mut Making<'_>, x: f32| {
        m.stick([x, 0.0, 0.18], [x, 1.08, -0.13], [0.018, 0.018], SLED_RED, METAL);
        m.stick([x, 0.02, 0.08], [x, 1.05, -0.22], [0.016, 0.016], SLED_RED, METAL);
    };
    rail(m, -0.22);
    rail(m, 0.22);
    // Wooden deck slats facing outward (+Z).
    for x in [-0.15_f32, 0.0, 0.15] {
        m.stick([x, 0.06, 0.17], [x, 1.06, -0.12], [0.048, 0.045], SPLIT_WOOD, WOOL);
    }
    // Front steering bar near the top.
    m.stick([-0.26, 1.04, -0.11], [0.26, 1.04, -0.11], [0.020, 0.020], SLED_RED, METAL);
}

/// A snow shovel stuck upright/slightly tilted in a snowbank (winter only).
fn shovel(m: &mut Making<'_>) {
    // Wide snow scoop buried slightly into the snowbank at y = -0.08..0.34.
    m.slab([-0.23, -0.08, -0.04], [0.23, 0.34, 0.04], SHOVEL_BLUE, WINTER_ONLY);
    // Slightly tilted wooden handle rising to D-grip at y = 1.24.
    m.stick([0.0, 0.26, 0.0], [0.08, 1.16, 0.06], [0.020, 0.018], SPLIT_WOOD, WINTER_ONLY);
    m.slab([0.02, 1.16, 0.03], [0.16, 1.25, 0.09], COAL, WINTER_ONLY);
}

/// A wooden birdhouse atop a cedar post (2.05 m tall).
fn birdhouse(m: &mut Making<'_>) {
    m.slab([-0.045, -0.15, -0.045], [0.045, 1.72, 0.045], CEDAR, WOOL);
    m.slab([-0.14, 1.70, -0.14], [0.14, 1.96, 0.14], BIRD_GREEN, WOOL);
    m.frustum([-0.19, -0.19], [0.19, 0.19], 1.95, [-0.03, -0.19], [0.03, 0.19], 2.12, CEDAR, WOOL);
    // Dark round-ish entry hole and tiny perch facing +Z.
    m.slab([-0.035, 1.83, 0.135], [0.035, 1.90, 0.152], COAL, WOOL);
    m.stick([0.0, 1.79, 0.14], [0.0, 1.79, 0.21], [0.010, 0.008], SPLIT_WOOD, WOOL);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::kit::Kit;

    #[test]
    fn yard_models_are_lean_grounded_and_seasonal_where_snow_only() {
        let mut kit = Kit { items: vec![], corners: vec![], indices: vec![], sheets: crate::land::kit::TreeSheets::fallback() };
        for (name, make) in MODELS {
            let first = kit.indices.len() as u32;
            make(&mut Making { kit: &mut kit });
            let span = (first, kit.indices.len() as u32 - first);
            kit.file(name, span);
            let tris = span.1 / 3;
            println!("{name:18}: {tris:3} tris");
            assert!(tris > 10 && tris <= 360, "{name} has {tris} tris");
            let item = kit.items.last().unwrap();
            assert!(item.low[1] <= 0.02, "{name} floats at y={}", item.low[1]);
            if matches!(name, "yard_snowman" | "yard_shovel") {
                for &idx in &kit.indices[span.0 as usize..(span.0 + span.1) as usize] {
                    assert_eq!(kit.corners[idx as usize].normal[3], WINTER_ONLY, "{name} has non-seasonal vertex");
                }
            }
        }
    }
}
