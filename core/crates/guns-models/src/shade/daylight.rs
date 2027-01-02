//! Daylight inside a cockpit, worked out beforehand so that it can be right at any hour.
//!
//! A corner gets light from outside straight, and a second time off everything around it that the light has reached. Both
//! depend on where the light comes from, and the aircraft turns under it. So nothing here is a brightness. It is how much
//! light would arrive for light from each side, kept as its average over all sides and the way it leans. The shader puts in
//! the sky and the sun of the moment.

use super::*;

/// How far light is followed, metres: past the end of any aircraft.
const FAR: f32 = 40.0;
/// The largest second-hand share that can be kept. A white box hardly gets there.
const MOST: f32 = 0.25;

/// A share of the light from each side: for light from the unit direction `d` it is `all + from . d`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Share {
    pub from: [f32; 3],
    pub all: f32,
}

impl Share {
    fn add(&mut self, other: Share, times: f32) {
        self.from = add3(self.from, scale3(other.from, times));
        self.all += other.all * times;
    }

    /// Of light from this direction.
    pub fn of(&self, d: [f32; 3]) -> f32 {
        (self.all + dot3(self.from, d)).max(0.0)
    }
}

/// What one place gets.
#[derive(Clone, Copy, Default, Debug)]
pub struct Daylight {
    /// The middle of what it sees of outside, as a direction.
    pub toward: [f32; 3],
    /// How much of its half of the world is outside, 0..1, each part counted by how squarely it faces.
    pub open: f32,
    /// What it gets second-hand.
    pub second: Share,
}

impl Daylight {
    /// As the files and the graphics card hold it.
    pub fn packed(&self) -> [[i8; 4]; 2] {
        let whole = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
        // Shade is mostly a few hundredths, and the eye wants those told apart.
        let fine = |x: f32| whole((x.abs() / MOST).sqrt().copysign(x));
        let ([x, y, z], s) = (self.toward, self.second);
        [[whole(x), whole(y), whole(z), whole(self.open).max(1)], [fine(s.from[0]), fine(s.from[1]), fine(s.from[2]), fine(s.all)]]
    }
}

/// Everything that stands in the light, and what each side of it hands on.
pub struct Lit {
    bvh: Bvh,
    gives: Vec<[Share; 2]>,
}

impl Lit {
    /// `rounds` is how often light is followed from one surface to the next before it reaches the corner asked about.
    pub fn new(bvh: Bvh, rays: usize, rounds: usize) -> Lit {
        let rays = hemisphere_rays(rays);
        let mut lit = Lit { gives: vec![[Share::default(); 2]; bvh.tris.len()], bvh };
        for _ in 0..rounds {
            lit.gives = spread(lit.bvh.tris.len(), 128, |i| {
                let tri = &lit.bvh.tris[i];
                [tri.normal, neg3(tri.normal)].map(|n| lit.arrives(tri.centroid(), n, &rays, None))
            });
        }
        lit
    }

    /// The tree alone, with each side's view of the sky noted for the older, direction-less shade.
    pub fn into_bvh(self) -> Bvh {
        let mut bvh = self.bvh;
        bvh.sky_vis = self.gives.iter().map(|g| g.map(|s| (s.all * 4.0).clamp(0.0, 1.0))).collect();
        bvh
    }

    /// All the light that falls on a place, straight and second-hand.
    fn arrives(&self, pos: [f32; 3], normal: [f32; 3], rays: &[[f32; 3]], own: Option<&Lit>) -> Share {
        let (straight, mut all) = self.gather(pos, normal, rays, own);
        all.add(straight, 1.0);
        all
    }

    /// At a corner that faces `normal`. `own` is the moving part it belongs to, which the rest of the cockpit takes no notice of.
    pub fn at(&self, pos: [f32; 3], normal: [f32; 3], rays: &[[f32; 3]], own: Option<&Lit>) -> Daylight {
        let (straight, second) = self.gather(pos, normal, rays, own);
        let open = (straight.all * 4.0).clamp(0.0, 1.0);
        let toward = if len3(straight.from) > 1e-4 { unit3(straight.from) } else { normal };
        Daylight { toward, open, second }
    }

    fn gather(&self, pos: [f32; 3], normal: [f32; 3], rays: &[[f32; 3]], own: Option<&Lit>) -> (Share, Share) {
        let (t_ax, b_ax, n_ax) = basis(normal);
        let origin = add3(pos, scale3(n_ax, ORIGIN_LIFT));
        let (mut straight, mut second) = (Share::default(), Share::default());
        for &[lx, ly, lz] in rays {
            let dir = add3(add3(scale3(t_ax, lx), scale3(b_ax, ly)), scale3(n_ax, lz));
            let (mut through, mut from) = (1.0_f32, T_MIN);
            for _ in 0..MAX_GLASS_STEPS {
                let mut best = self.bvh.closest_hit(origin, dir, from, FAR).map(|h| (h, self));
                if let Some(other) = own
                    && let Some(h) = other.bvh.closest_hit(origin, dir, from, best.as_ref().map_or(FAR, |(h, _)| h.t))
                {
                    best = Some((h, other));
                }
                let Some((hit, owner)) = best else { break };
                let tri = &owner.bvh.tris[hit.index];
                if tri.opacity >= 0.99 {
                    second.add(owner.gives[hit.index][usize::from(!hit.front)], through * tri.albedo);
                    through = 0.0;
                    break;
                }
                through *= 1.0 - tri.opacity;
                from = hit.t + 1e-4;
            }
            // Light from `dir` alone falls on the place with the cosine the rays are spread by: a quarter of it all round, and
            // three times that along the way it comes from.
            straight.add(Share { from: scale3(dir, 3.0), all: 1.0 }, 0.25 * through);
        }
        let n = 1.0 / rays.len() as f32;
        let mut shares = (Share::default(), Share::default());
        shares.0.add(straight, n);
        shares.1.add(second, n);
        shares
    }
}

/// `make(0..n)`, side by side where there is more than one processor to do it.
pub fn spread<T: Send>(n: usize, least: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = worker_count(n, least);
        if threads > 1 {
            let each = n.div_ceil(threads);
            return std::thread::scope(|s| {
                let make = &make;
                let jobs: Vec<_> = (0..threads).map(|t| s.spawn(move || (t * each..((t + 1) * each).min(n)).map(make).collect::<Vec<T>>())).collect();
                jobs.into_iter().flat_map(|j| j.join().expect("a share of the work")).collect()
            });
        }
    }
    let _ = least;
    (0..n).map(make).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box open at the top, 1 m each way, its floor at 0.
    fn open_box(albedo: f32) -> Bvh {
        let p = |x: f32, y: f32, z: f32| [x, y, z];
        let quads = [
            [p(0., 0., 0.), p(1., 0., 0.), p(1., 0., 1.), p(0., 0., 1.)],
            [p(0., 0., 0.), p(1., 0., 0.), p(1., 1., 0.), p(0., 1., 0.)],
            [p(0., 0., 1.), p(1., 0., 1.), p(1., 1., 1.), p(0., 1., 1.)],
            [p(0., 0., 0.), p(0., 0., 1.), p(0., 1., 1.), p(0., 1., 0.)],
            [p(1., 0., 0.), p(1., 0., 1.), p(1., 1., 1.), p(1., 1., 0.)],
        ];
        let mut tris = Vec::new();
        for [a, b, c, d] in quads {
            // Fine enough that light on a wall is not the same all over it.
            let at = |u: f32, v: f32| {
                let (x, y) = (add3(a, scale3(sub3(b, a), u)), add3(d, scale3(sub3(c, d), u)));
                add3(x, scale3(sub3(y, x), v))
            };
            let k = 8;
            for i in 0..k {
                for j in 0..k {
                    let (u, v, s) = (i as f32 / k as f32, j as f32 / k as f32, 1.0 / k as f32);
                    tris.extend(Tri::new(at(u, v), at(u + s, v), at(u + s, v + s), 1.0, albedo));
                    tris.extend(Tri::new(at(u, v), at(u + s, v + s), at(u, v + s), 1.0, albedo));
                }
            }
        }
        Bvh::build(tris)
    }

    #[test]
    fn a_place_in_the_open_sees_half_the_world_and_gets_nothing_second_hand() {
        let d = Lit::new(Bvh::build(Vec::new()), 64, 2).at([0.0; 3], [0.0, 1.0, 0.0], &hemisphere_rays(256), None);
        assert!((d.open - 1.0).abs() < 1e-3 && d.toward[1] > 0.999 && d.second.of([0.0, 1.0, 0.0]) < 1e-6, "{d:?}");
    }

    #[test]
    fn the_floor_of_a_box_sees_as_much_sky_as_geometry_says() {
        // The share of light from a unit square one metre above the middle of a floor: 0.2394 (view factor of a point facing
        // the middle of a parallel square, 4 corners of 0.5 by 0.5 at 1).
        let d = Lit::new(open_box(0.5), 128, 3).at([0.5, 0.0, 0.5], [0.0, 1.0, 0.0], &hemisphere_rays(4096), None);
        assert!((d.open - 0.2394).abs() < 0.01, "{d:?}");
    }

    #[test]
    fn a_wall_out_of_the_sun_is_lit_by_the_wall_that_is_in_it() {
        let lit = Lit::new(open_box(0.5), 128, 3);
        let (rays, sun) = (hemisphere_rays(2048), unit3([1.0, 1.0, 0.0]));
        // The sun stands over the wall at x = 1 and shines on the one at x = 0.
        let dark = lit.at([1.0, 0.6, 0.5], [-1.0, 0.0, 0.0], &rays, None).second;
        let (toward, away) = (dark.of(sun), dark.of([-sun[0], sun[1], sun[2]]));
        assert!(toward > 1.1 * away && toward > 0.05, "with the sun on the other wall {toward}, with the sun on it {away}");
        let black = Lit::new(open_box(0.0), 128, 3).at([1.0, 0.6, 0.5], [-1.0, 0.0, 0.0], &rays, None).second;
        assert!(black.of(sun) < 0.2 * toward, "black walls send {} back", black.of(sun));
    }

    #[test]
    fn what_is_kept_is_what_was_found() {
        let d = Daylight { toward: unit3([0.3, 0.9, -0.2]), open: 0.42, second: Share { from: [0.01, 0.06, -0.003], all: 0.02 } };
        let [seen, second] = d.packed();
        let back = |x: i8| { let v = f32::from(x) / 127.0; v * v.abs() * MOST };
        assert!((f32::from(seen[3]) / 127.0 - 0.42).abs() < 0.005);
        for (a, b) in [(second[0], 0.01), (second[1], 0.06), (second[2], -0.003), (second[3], 0.02)] {
            assert!((back(a) - b).abs() < 0.0012, "{} against {b}", back(a));
        }
    }
}
