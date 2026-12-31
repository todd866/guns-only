//! Decides how each jet is drawn from how big it looks, and does the arithmetic for drawing small
//! ones well.
//!
//! A jet two kilometres away is a few pixels wide and its wings are thinner than one. Four samples
//! a pixel then either hit the wing or miss it, and it flickers as it moves. So a jet that looks
//! small is first drawn into a little picture of its own at [`FINE`] times the resolution, and that
//! picture is averaged down onto the screen. Every pixel then holds the right share of jet and sky.

use crate::camera::{Camera, Mat4};
use guns_core::{V3, math};

/// Jets that look wider than this many pixels are drawn straight into the scene.
pub const SMALL: f64 = 60.0;
/// Extra resolution, each way, of the little pictures.
pub const FINE: u32 = 4;
/// Side of a little picture in its own pixels. It covers `TILE / FINE` screen pixels.
pub const TILE: u32 = 256;
/// Screen pixels under a little picture.
pub const SPAN: u32 = TILE / FINE;
/// Nothing is drawn smaller than this many pixels across. Smaller things are drawn this big and
/// proportionally fainter, which keeps them steady as they cross from pixel to pixel.
const SMALLEST: f64 = 1.5;

/// How one jet looks from the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// Straight-line distance from the eye, metres.
    pub away: f64,
    /// Distance from the eye along the view, metres.
    pub depth: f64,
    /// Where its middle is, in pixels from the top left.
    pub at: (f64, f64),
    /// Its greatest width, pixels.
    pub width: f64,
    /// Side of the square that a square metre facing the eye covers, pixels.
    pub per_metre: f64,
    /// Any of it may be on the screen.
    pub visible: bool,
}

/// `radius` is that of a ball around the jet's middle that holds all of it.
pub fn seen(camera: &Camera, size: (u32, u32), middle: V3, radius: f64) -> Seen {
    let (w, h) = (size.0 as f64, size.1 as f64);
    let v = camera.att.unrotate(middle - camera.eye);
    let ty = math::tan(camera.fov_y * 0.5);
    let tx = ty * w / h;
    // Distance outside each side of the view, which is zero or less when it is inside.
    let beyond = |across: f64, t: f64| (across.abs() - v.z * t) / (1.0 + t * t).sqrt();
    let visible = v.z > -radius && beyond(v.x, tx) < radius && beyond(v.y, ty) < radius;
    let depth = v.z.max(camera.near);
    let per_metre = 0.5 * h / (ty * depth);
    // A flat screen stretches things toward its edges, along the line from the middle: by a
    // fifth at the side of an ordinary view, and more in the corners.
    let stretch = (1.0 + (v.x * v.x + v.y * v.y) / (depth * depth)).sqrt();
    Seen {
        away: v.length(),
        depth,
        at: (0.5 * w + v.x * per_metre, 0.5 * h - v.y * per_metre),
        width: 2.0 * radius * per_metre * stretch,
        per_metre: per_metre * stretch.sqrt(),
        visible,
    }
}

/// Which level of detail, 0 the finest. The coarsest looks different enough to notice at twenty
/// pixels, and the middle one is cheap, so the change waits until the whole jet is a few pixels.
pub fn level(width: f64) -> usize {
    match width {
        w if w > 300.0 => 0,
        w if w > 8.0 => 1,
        _ => 2,
    }
}

/// A little picture of one far jet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    /// Screen pixel under the picture's top left corner.
    pub corner: (i32, i32),
    /// Drawn this many times larger than life.
    pub grown: f64,
    /// How far to spread each pixel into its neighbours: 0 for a jet about to be drawn directly,
    /// so that nothing changes at the change-over, and 1 for the smallest.
    pub soft: f64,
}

/// `shape` is the area the jet covers seen from ahead, from the side and from above, and `eye` the
/// unit vector to the eye, in body axes.
pub fn small(seen: &Seen, shape: V3, eye: V3) -> Small {
    let area = shape.z * eye.z.abs() + shape.x * eye.x.abs() + shape.y * eye.y.abs();
    let across = area.sqrt() * seen.per_metre;
    let half = SPAN as f64 * 0.5;
    Small {
        // Whole pixels, so that each screen pixel is the average of the same square of fine ones.
        corner: ((seen.at.0 - half).round() as i32, (seen.at.1 - half).round() as i32),
        grown: (SMALLEST / across).max(1.0),
        soft: 1.0 - math::smoothstep(seen.width, 0.35 * SMALL, SMALL),
    }
}

/// A visual aid for the dogfight views. A distant wing can occupy
/// less than one scene pixel. Return smoothly to true size before a
/// close pass, when zoomed in, or when the mesh can be drawn directly.
/// Use the plane's position rather than its changing aspect or exhaust.
pub fn fighter_scale(centre: &Seen, height: u32, display: u32) -> f64 {
    // Judge angular size on the final display. A change of render scale
    // under load must not look like an abrupt change in closing speed.
    let visible = centre.per_metre * (0.75 * f64::from(display)).max(460.0) / f64::from(height.max(1));
    let approach = (400.0 / centre.away).max(visible);
    1.0 + 0.85 * (1.0 - math::smoothstep(approach, 0.15, 1.0))
}

/// A small fighter loses contrast twice, first to the coverage filter and
/// then to the display scaler. Deepen the shaded paint before haze is added.
/// Return to ordinary lighting well before the switch back to the full mesh.
pub fn fighter_light(width: f64) -> f32 {
    (0.34 + 0.66 * math::smoothstep(width, 10.0, 0.8 * SMALL)) as f32
}

/// Narrow a scene projection to the pixels under a little picture, enlarging about the jet's middle.
pub fn narrowed(clip: &Mat4, seen: &Seen, small: &Small, size: (u32, u32)) -> Mat4 {
    let (w, h, n) = (size.0 as f64, size.1 as f64, SPAN as f64);
    let (cx, cy) = (seen.at.0 / w * 2.0 - 1.0, 1.0 - seen.at.1 / h * 2.0);
    let g = small.grown;
    let (ax, bx) = (w / n, (w - 2.0 * small.corner.0 as f64) / n - 1.0);
    let (ay, by) = (h / n, 1.0 - (h - 2.0 * small.corner.1 as f64) / n);
    core::array::from_fn(|c| {
        let [x, y, z, w] = clip[c].map(f64::from);
        let (x, y) = (g * x + (1.0 - g) * cx * w, g * y + (1.0 - g) * cy * w);
        [(ax * x + bx * w) as f32, (ay * y + by * w) as f32, z as f32, w as f32]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Quat, v3};

    const SIZE: (u32, u32) = (1920, 1080);

    fn camera() -> Camera {
        Camera { eye: v3(100.0, 3000.0, 20.0), att: Quat::from_heading_pitch_bank(0.5, 0.1, 0.8), fov_y: 1.0, near: 0.1 }
    }

    /// Pixel position of an eye-relative point under a projection onto `w` by `h` pixels.
    fn pixel(m: &Mat4, r: V3, w: f64, h: f64) -> (f64, f64) {
        let row = |i: usize| m[0][i] as f64 * r.x + m[1][i] as f64 * r.y + m[2][i] as f64 * r.z + m[3][i] as f64;
        ((row(0) / row(3) * 0.5 + 0.5) * w, (0.5 - row(1) / row(3) * 0.5) * h)
    }

    #[test]
    fn a_little_picture_lines_up_with_the_screen() {
        let c = camera();
        let clip = c.view_proj(SIZE.0 as f64 / SIZE.1 as f64);
        let middle = c.eye + c.att.rotate(v3(420.0, -130.0, 1500.0));
        let s = seen(&c, SIZE, middle, 10.0);
        let little = Small { corner: ((s.at.0 - 32.0).round() as i32, (s.at.1 - 32.0).round() as i32), grown: 1.0, soft: 1.0 };
        let near = narrowed(&clip, &s, &little, SIZE);
        let wingtip = middle + c.att.rotate(v3(7.0, 1.0, 2.0)) - c.eye;
        let on_screen = pixel(&clip, wingtip, 1920.0, 1080.0);
        let in_tile = pixel(&near, wingtip, TILE as f64, TILE as f64);
        let mapped = (in_tile.0 / FINE as f64 + little.corner.0 as f64, in_tile.1 / FINE as f64 + little.corner.1 as f64);
        assert!((on_screen.0 - mapped.0).abs() < 1e-2 && (on_screen.1 - mapped.1).abs() < 1e-2, "{on_screen:?} {mapped:?}");
    }

    #[test]
    fn a_jet_in_the_corner_of_the_view_fits_its_little_picture() {
        // The far points of a fighter, measured from its middle.
        let points = [v3(0.0, 0.0, 9.5), v3(6.8, -0.5, -2.0), v3(-6.8, -0.5, -2.0), v3(4.4, -0.3, -9.4), v3(-4.4, -0.3, -9.4), v3(2.9, 2.4, -6.0), v3(-2.9, 2.4, -6.0)];
        let radius = points.iter().map(|p| p.length()).fold(0.0, f64::max);
        let c = camera();
        for size in [SIZE, (960, 540), (2560, 1080)] {
            let aspect = size.0 as f64 / size.1 as f64;
            let clip = c.view_proj(aspect);
            for (x, y) in [(0.0, 0.0), (0.9, 0.0), (0.97, 0.95), (-0.97, 0.95), (0.0, -1.0)] {
                let ty = math::tan(c.fov_y * 0.5);
                let ray = c.att.rotate(v3(x * ty * aspect, y * ty, 1.0));
                // Come nearer until it is as large as it may be and still go into a little picture.
                let mut away = 5000.0;
                while seen(&c, size, c.eye + ray * (away * 0.99), radius).width < SMALL {
                    away *= 0.99;
                }
                let middle = c.eye + ray * away;
                let s = seen(&c, size, middle, radius);
                let little = small(&s, v3(30.0, 110.0, 9.0), V3::FORWARD);
                let near = narrowed(&clip, &s, &little, size);
                for turn in 0..200 {
                    let t = turn as f64;
                    let att = Quat::from_heading_pitch_bank(t * 0.7, math::sin(t * 1.3) * 1.5, t * 2.1);
                    for p in points {
                        let (px, py) = pixel(&near, middle + att.rotate(p) - c.eye, SPAN as f64, SPAN as f64);
                        let inside = |v: f64| (1.0..SPAN as f64 - 1.0).contains(&v);
                        assert!(inside(px) && inside(py), "{size:?} {x} {y}: {px} {py}");
                    }
                }
            }
        }
    }

    #[test]
    fn growing_keeps_the_middle_still() {
        let c = camera();
        let clip = c.view_proj(SIZE.0 as f64 / SIZE.1 as f64);
        let middle = c.eye + c.att.rotate(v3(-900.0, 200.0, 5000.0));
        let s = seen(&c, SIZE, middle, 10.0);
        let still = Small { corner: (300, 400), grown: 1.0, soft: 1.0 };
        let grown = Small { grown: 3.0, ..still };
        let at = |k: &Small, p: V3| pixel(&narrowed(&clip, &s, k, SIZE), p - c.eye, 256.0, 256.0);
        let (a, b) = (at(&still, middle), at(&grown, middle));
        assert!((a.0 - b.0).abs() < 1e-1 && (a.1 - b.1).abs() < 1e-1);
        let tip = middle + c.att.rotate(v3(6.0, 0.0, 0.0));
        assert!(((at(&grown, tip).0 - b.0) / (at(&still, tip).0 - a.0) - 3.0).abs() < 0.05);
    }

    #[test]
    fn changing_scene_resolution_preserves_apparent_span() {
        for fov in [39.,42.,64.,78.] {
            let c = Camera { fov_y: guns_core::units::deg(fov), ..camera() };
            for h in [393,768,1179] {
                for range in [400.,650.,900.,1200.,1600.,2400.,4000.] {
                    let p = c.eye + c.att.forward() * range;
                    let span = |rows| {
                        let at = seen(&c, (2*rows,rows), p, 10.5);
                        at.width * fighter_scale(&at, rows, h) * f64::from(h) / f64::from(rows)
                    };
                    for rows in [h/2,3*h/5,3*h/4] {
                        assert!((span(h)-span(rows)).abs() < 1e-6);
                    }
                }
            }
        }
    }

    #[test]
    fn a_closing_fighter_never_gets_smaller_or_grows_when_zooming_out() {
        let c = camera();
        for size in [(852,393), (1366,768), (1917,884), (3840,2160)] {
            let mut previous = 0.0;
            for range in (150..=6000).rev() {
                let p = c.eye + c.att.forward() * f64::from(range);
                let at = seen(&c, size, p, 10.5);
                let scale = fighter_scale(&at, size.1, size.1);
                let width = at.width * scale;
                assert!(width > previous, "{size:?} {range} m {previous} to {width}");
                assert!((1.0..=1.85).contains(&scale));
                if range <= 400 || at.width >= SMALL { assert_eq!(scale, 1.0); }
                if at.width < SMALL { assert!(width < SMALL); }
                let zoom = seen(&Camera { fov_y: 0.60, ..c }, size, p, 10.5);
                assert!(zoom.width * fighter_scale(&zoom, size.1, size.1) > width);
                previous = width;
            }
        }
    }

    #[test]
    fn a_distant_fighter_remains_centred_under_the_sight() {
        let c = camera();
        let size = (512,236);
        let h = size.1 as f64;
        let w = size.0 as f64;
        let clip = c.view_proj(w/h);
        for ray in [v3(0.0,0.0,1.0), v3(0.7,-0.3,1.0), v3(-1.0,0.51,1.0)] {
            let p = c.eye + c.att.rotate(ray * 1500.0);
            let mut picture = seen(&c, size, p, 10.5);
            let mag = fighter_scale(&picture, size.1, size.1);
            assert!(mag > 1.1);
            picture.per_metre *= mag;
            let mut tile = small(&picture, v3(30.0,110.0,9.0), V3::FORWARD);
            tile.grown *= mag;
            let lens = narrowed(&clip, &picture, &tile, size);
            let (x,y) = pixel(&lens, p - c.eye, SPAN as f64, SPAN as f64);
            assert!((x + tile.corner.0 as f64 - picture.at.0).abs() < 0.01);
            assert!((y + tile.corner.1 as f64 - picture.at.1).abs() < 0.01);
        }
    }

    #[test]
    fn distant_paint_recovers_before_the_mesh_change() {
        assert_eq!(fighter_light(0.0), fighter_light(8.0));
        assert!(fighter_light(8.0) > 0.0);
        for width in 10..48 {
            assert!(fighter_light(width as f64) < fighter_light((width + 1) as f64));
        }
        for width in [48.0, SMALL, 300.0] { assert_eq!(fighter_light(width), 1.0); }
    }

    #[test]
    fn only_jets_too_small_to_see_are_enlarged() {
        let ahead = v3(0.0, 0.0, 1.0);
        let shape = v3(30.0, 110.0, 9.0);
        let at = |distance: f64| {
            let per_metre = 540.0 / (0.577 * distance);
            let s = Seen { away: distance, depth: distance, at: (900.0, 500.0), width: 20.0 * per_metre, per_metre, visible: true };
            small(&s, shape, ahead).grown
        };
        assert_eq!(at(600.0), 1.0);
        assert!(at(3000.0) > 1.3 && at(3000.0) < 2.0);
    }

    #[test]
    fn a_jet_off_the_side_of_the_view_is_not_drawn() {
        let c = camera();
        let see = |v: V3| seen(&c, SIZE, c.eye + c.att.rotate(v), 10.0).visible;
        assert!(see(v3(0.0, 0.0, 300.0)) && see(v3(0.0, 0.0, -5.0)));
        assert!(!see(v3(0.0, 0.0, -50.0)) && !see(v3(400.0, 0.0, 300.0)) && !see(v3(0.0, 200.0, 300.0)));
        // Its middle is outside but a wing still shows.
        let edge = 300.0 * math::tan(0.5) * 16.0 / 9.0;
        assert!(see(v3(edge + 5.0, 0.0, 300.0)));
    }
}
