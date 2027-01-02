//! The pilot who talks with his hands, made from sums when he is first needed: helmet, visor, mask and hose, a harness over a
//! vest over a flying suit, and two gloves with every finger joint a part of its own, because the signs are the whole of what
//! he is for. Sizes are an ordinary man's. Each part is modelled about the joint it turns on; jets/signs.rs puts them where
//! they go. What it is all made of is in cloth.rs.

use super::cloth::{self, Stuff, lumps};
use super::{Affine, Corner, Model, ModelError, Part};
use guns_core::math::{FRAC_PI_2, PI, TAU, cos, exp, lerp, pow, sin, smoothstep, sq, wrap_pi};
use guns_core::{V3, v3};
use std::collections::HashMap;

/// Where each finger starts in the hand, from the thumb, how long its three pieces are, and how thick at each end. The thumb
/// of a right hand is at -x, the fingers point up y, and the palm faces z.
pub const FINGERS: [([f64; 3], [f64; 3], [f64; 2]); 5] = [
    ([-0.034, 0.030, 0.006], [0.050, 0.036, 0.0], [0.0145, 0.0128]),
    ([-0.036, 0.104, 0.0], [0.044, 0.028, 0.021], [0.0118, 0.0100]),
    ([-0.0125, 0.109, 0.0], [0.049, 0.032, 0.022], [0.0121, 0.0102]),
    ([0.0125, 0.106, 0.0], [0.045, 0.030, 0.021], [0.0116, 0.0098]),
    ([0.036, 0.097, 0.0], [0.035, 0.023, 0.019], [0.0108, 0.0092]),
];

/// A share of the sky that a place sees, and what is there.
type Look = (Stuff, f64);

struct Making {
    parts: Vec<Part>,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    /// Share of the finest number of pieces round and along everything.
    fine: f64,
}

/// A bump at `at` that is `wide` across, 0..1.
fn bump(x: f64, at: f64, wide: f64) -> f64 {
    exp(-sq((x - at) / wide))
}

fn on_ball(down: f64, round: f64) -> V3 {
    v3(sin(down) * sin(round), cos(down), sin(down) * cos(round))
}

/// A smooth line through these places.
fn curve(through: &[V3], many: usize) -> Vec<V3> {
    let last = through.len() - 1;
    (0..=many)
        .map(|i| {
            let t = i as f64 / many as f64 * last as f64;
            let k = (t as usize).min(last - 1);
            let [a, b, c, d] = [k.saturating_sub(1), k, k + 1, (k + 2).min(last)].map(|i| through[i]);
            let t = t - k as f64;
            (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t) + (b * 3.0 - a - c * 3.0 + d) * (t * t * t)) * 0.5
        })
        .collect()
}

/// The outline of a rounded box, `p` 2 for an ellipse and more for squarer.
fn squared(turn: f64, [wide, deep]: [f64; 2], p: f64) -> [f64; 2] {
    let bow = |x: f64| pow(x.abs(), 2.0 / p).copysign(x);
    [wide * bow(cos(turn)), deep * bow(sin(turn))]
}

impl Making {
    fn part(&mut self, name: String) {
        self.parts.push(Part { name, parent: None, rest: Affine::IDENTITY, hinge: None, second_hinge: None, middle: V3::ZERO });
    }

    fn many(&self, finest: usize) -> usize {
        ((finest as f64 * self.fine) as usize).max(4)
    }

    /// A sheet through rows of places, `inner` being somewhere behind each row. Normals follow from the places themselves.
    /// `look` is asked with how far along and round it is, 0..1, and the way it faces.
    fn sheet(&mut self, rows: &[Vec<V3>], inner: &[V3], look: impl Fn(f64, f64, V3) -> Look) {
        self.sheet_of(rows, inner, &look);
    }
    // Once in the program and not once for each caller, because the web page is waited for. The same for the two below.
    #[inline(never)]
    fn sheet_of(&mut self, rows: &[Vec<V3>], inner: &[V3], look: &dyn Fn(f64, f64, V3) -> Look) {
        let (high, wide) = (rows.len(), rows[0].len());
        let closed = (rows[high / 2][0] - rows[high / 2][wide - 1]).length() < 1e-7;
        let normal = |i: usize, j: usize| {
            let (before, after) = match j {
                0 if closed => (wide - 2, 1),
                j if j == wide - 1 && closed => (wide - 2, 1),
                _ => (j.saturating_sub(1), (j + 1).min(wide - 1)),
            };
            let along = rows[(i + 1).min(high - 1)][j] - rows[i.saturating_sub(1)][j];
            let out = rows[i][j] - inner[i];
            let n = along.cross(rows[i][after] - rows[i][before]).unit_or(out.unit_or(V3::UP));
            if n.dot(out) < 0.0 { -n } else { n }
        };
        let normals: Vec<Vec<V3>> = (0..high).map(|i| (0..wide).map(|j| normal(i, j)).collect()).collect();
        // How far each is along and across, for the picture on it.
        let mut along = vec![0.0; high];
        (1..high).for_each(|i| along[i] = along[i - 1] + (rows[i][wide / 3] - rows[i - 1][wide / 3]).length());
        let mut made: HashMap<(usize, usize, u32), u32> = HashMap::new();
        let owner = self.parts.len() as u8 - 1;
        let share = |k: f64, of: usize| k / (of - 1) as f64;
        let mut across = vec![vec![0.0; wide]; high];
        for i in 0..high {
            (1..wide).for_each(|j| across[i][j] = across[i][j - 1] + (rows[i][j] - rows[i][j - 1]).length());
        }
        for i in 0..high - 1 {
            for j in 0..wide - 1 {
                let four = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
                let faces = four.iter().fold(V3::ZERO, |sum, (i, j)| sum + normals[*i][*j]).unit_or(V3::UP);
                let (stuff, _) = look(share(i as f64 + 0.5, high), share(j as f64 + 0.5, wide), faces);
                let [a, b, c, d] = four.map(|(i, j)| {
                    *made.entry((i, j, stuff as u32)).or_insert_with(|| {
                        let (_, sky) = look(share(i as f64, high), share(j as f64, wide), normals[i][j]);
                        let hidden = ((1.0 - sky).clamp(0.0, 1.0) * 255.0) as u8;
                        self.corners.push(Corner { pos: rows[i][j], normal: normals[i][j], uv: cloth::lies(stuff, along[i], across[i][j]), owner: [owner, 0, 0, hidden], seen: [0; 4], second: [0; 4] });
                        self.corners.len() as u32 - 1
                    })
                });
                for t in [[a, b, c], [c, b, d]] {
                    let [p, q, r] = t.map(|i| self.corners[i as usize].pos);
                    let out = (q - p).cross(r - p);
                    if out.length_sq() > 1e-18 {
                        self.indices.extend(if out.dot(faces) >= 0.0 { t } else { [t[0], t[2], t[1]] });
                    }
                }
            }
        }
    }

    /// Something of any outline swept along a line. `outline` is asked with metres along, the whole length and an angle, and
    /// answers across and up from the line; `up` is which way up is to begin with. Its ends are closed.
    fn sweep(&mut self, line: &[V3], up: V3, round: usize, outline: impl Fn(f64, f64, f64) -> [f64; 2], look: impl Fn(f64, f64, V3) -> Look) {
        self.sweep_of(line, up, round, &outline, &look);
    }
    #[inline(never)]
    fn sweep_of(&mut self, line: &[V3], up: V3, round: usize, outline: &dyn Fn(f64, f64, f64) -> [f64; 2], look: &dyn Fn(f64, f64, V3) -> Look) {
        let mut far = vec![0.0; line.len()];
        (1..line.len()).for_each(|i| far[i] = far[i - 1] + (line[i] - line[i - 1]).length());
        let long = far[line.len() - 1];
        let (mut rows, mut inner, mut up) = (Vec::new(), Vec::new(), up);
        for (i, at) in line.iter().enumerate() {
            let way = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).unit_or(V3::UP);
            up = up.reject(way).unit_or(V3::RIGHT.reject(way).unit_or(V3::FORWARD));
            let side = up.cross(way);
            let ring = |shut: f64| -> Vec<V3> {
                (0..=round)
                    .map(|k| {
                        let [x, y] = outline(far[i], long, TAU * (k % round) as f64 / round as f64);
                        *at + (side * x + up * y) * shut
                    })
                    .collect()
            };
            let end = i == 0 || i == line.len() - 1;
            if i == 0 {
                rows.push(ring(0.0));
                inner.push(*at + way * 0.01);
            }
            rows.push(ring(1.0));
            inner.push(if end { *at + way * if i == 0 { 0.004 } else { -0.004 } } else { *at });
            if end && i > 0 {
                rows.push(ring(0.0));
                inner.push(*at - way * 0.01);
            }
        }
        self.sheet(&rows, &inner, look);
    }

    fn tube(&mut self, line: &[V3], r: f64, round: usize, stuff: Stuff, sky: f64) {
        self.sweep(line, v3(0.13, 0.31, 0.94), round, |_, _, a| [r * cos(a), r * sin(a)], |_, _, _| (stuff, sky));
    }

    /// A flat band, facing `out` where it begins.
    fn strap(&mut self, line: &[V3], out: V3, [wide, thick]: [f64; 2], stuff: Stuff) {
        self.sweep(line, out, 10, |_, _, a| squared(a, [wide * 0.5, thick * 0.5], 5.0), |_, v, _| (stuff, if (0.5..1.0).contains(&v) { 0.5 } else { 1.0 }));
    }

    /// Rounded boxes one above another: height, half width, half depth, and how far ahead.
    fn block(&mut self, at: V3, rings: &[[f64; 4]], p: f64, stuff: Stuff, sky: f64) {
        // No step so long that what it is made of would be stretched.
        let mut close = vec![rings[0]];
        for pair in rings.windows(2) {
            let steps = ((pair[1][0] - pair[0][0]).abs() / 0.025).ceil().max(1.0) as usize;
            close.extend((1..=steps).map(|k| std::array::from_fn(|n| lerp(pair[0][n], pair[1][n], k as f64 / steps as f64))));
        }
        let rings = &close;
        let round = self.many(28);
        let rows: Vec<Vec<V3>> = rings
            .iter()
            .map(|[y, w, d, z]| {
                (0..=round)
                    .map(|k| {
                        let [x, deep] = squared(TAU * (k % round) as f64 / round as f64, [*w, *d], p);
                        at + v3(x, *y, z + deep)
                    })
                    .collect()
            })
            .collect();
        let (low, high) = (rings[0][0], rings[rings.len() - 1][0]);
        let inner: Vec<V3> = rings.iter().map(|[y, _, _, z]| at + v3(0.0, lerp(*y, (low + high) * 0.5, 0.3), *z)).collect();
        self.sheet(&rows, &inner, |_, _, _| (stuff, sky));
    }

    /// One box with soft edges.
    fn boxed(&mut self, at: V3, [w, h, d]: [f64; 3], stuff: Stuff, sky: f64) {
        let soft = 0.18 * w.min(h).min(d) * 2.0;
        let rings = [[-h, 0.001, 0.001, 0.0], [-h, w - soft, d - soft, 0.0], [-h + soft * 0.3, w - soft * 0.3, d - soft * 0.3, 0.0], [-h + soft, w, d, 0.0], [h - soft, w, d, 0.0], [h - soft * 0.3, w - soft * 0.3, d - soft * 0.3, 0.0], [h, w - soft, d - soft, 0.0], [h, 0.001, 0.001, 0.0]];
        self.block(at, &rings, 6.0, stuff, sky);
    }

    fn ball(&mut self, at: V3, r: V3, stuff: Stuff, sky: f64) {
        let (high, round) = (self.many(14), self.many(20));
        let rows: Vec<Vec<V3>> = (0..=high)
            .map(|i| {
                (0..=round)
                    .map(|k| {
                        let n = on_ball(PI * i as f64 / high as f64, TAU * (k % round) as f64 / round as f64);
                        at + v3(n.x * r.x, n.y * r.y, n.z * r.z)
                    })
                    .collect()
            })
            .collect();
        self.sheet(&rows, &vec![at; high + 1], |_, _, _| (stuff, sky));
    }

    /// A round thing along y from one joint to the next, with round ends, as wide as `r` says at each height. `shape` moves
    /// its skin in or out by height and angle, 0 being straight ahead.
    fn limb(&mut self, long: f64, r: impl Fn(f64) -> f64, size: [usize; 2], shape: impl Fn(f64, f64) -> f64, look: impl Fn(f64, f64, V3) -> Look) {
        self.limb_of(long, &r, size, &shape, &look);
    }
    #[inline(never)]
    fn limb_of(&mut self, long: f64, r: &dyn Fn(f64) -> f64, [high, round]: [usize; 2], shape: &dyn Fn(f64, f64) -> f64, look: &dyn Fn(f64, f64, V3) -> Look) {
        let (high, round) = (self.many(high), self.many(round));
        let (r0, r1) = (r(0.0), r(long));
        let caps = 5;
        let mut rows = Vec::new();
        let mut heights = Vec::new();
        for i in 0..=high + 2 * caps {
            // Round at both ends.
            let (y, thin) = if i < caps {
                let t = FRAC_PI_2 * i as f64 / caps as f64;
                (-r0 * cos(t), sin(t))
            } else if i > high + caps {
                let t = FRAC_PI_2 * (i - high - caps) as f64 / caps as f64;
                (long + r1 * sin(t), cos(t))
            } else {
                (long * (i - caps) as f64 / high as f64, 1.0)
            };
            let wide = r(y.clamp(0.0, long));
            heights.push(y);
            rows.push(
                (0..=round)
                    .map(|k| {
                        let a = TAU * (k % round) as f64 / round as f64;
                        let r = (wide + shape(y, a)) * thin;
                        v3(r * sin(a), y, r * cos(a))
                    })
                    .collect::<Vec<_>>(),
            );
        }
        let inner: Vec<V3> = heights.iter().map(|y| V3::UP * y.clamp(0.0, long)).collect();
        let last = heights.len() - 1;
        self.sheet(&rows, &inner, |u, v, n| look(heights[((u * last as f64) as usize).min(last)], v * TAU, n));
    }

    fn arm(&mut self) {
        // Cloth gathers at the elbow and at the cuff, in rolls that go most of the way round.
        let folds = |y: f64, a: f64, at: f64, wide: f64, seed: f64| {
            let slant = y * 58.0 + 1.1 * sin(a + seed) + 0.9 * lumps(v3(1.4 * cos(a), 1.4 * sin(a), seed));
            let roll = lumps(v3(slant, 0.9 * cos(a) + seed, 0.9 * sin(a)));
            0.0085 * bump(y, at, wide) * roll + 0.0045 * lumps(v3(y * 14.0, 1.2 * cos(a), 1.2 * sin(a) + seed))
        };
        let dark = |d: f64| (1.0 + d / 0.010 * 0.6).clamp(0.45, 1.0);
        self.part("signer_upper_r".into());
        let upper = move |y: f64, a: f64| folds(y, a, 0.27, 0.10, 3.0);
        self.limb(0.28, |y| lerp(0.064, 0.050, smoothstep(y, 0.0, 0.24)), [40, 30], upper, |y, a, _| (Stuff::Suit, dark(upper(y, a))));
        self.part("signer_fore_r".into());
        let fore = move |y: f64, a: f64| folds(y, a, 0.01, 0.09, 8.0) + folds(y, a, 0.185, 0.03, 11.0) * 0.7;
        self.limb(0.200, |y| lerp(0.051, 0.0395, smoothstep(y, 0.02, 0.18)), [40, 30], fore, |y, a, _| (Stuff::Suit, dark(fore(y, a))));
        // The cuff is drawn in with a tab.
        let ring: Vec<V3> = (0..=28).map(|k| f64::from(k) / 28.0 * TAU).map(|a| v3(0.0405 * sin(a), 0.196, 0.0405 * cos(a))).collect();
        self.sweep(&ring, V3::UP, 8, |_, _, a| squared(a, [0.0035, 0.012], 4.0), |_, _, _| (Stuff::Suit, 0.9));
        self.boxed(v3(0.030, 0.196, 0.032), [0.012, 0.010, 0.010], Stuff::Vest, 1.0);
        // The gauntlet of his glove goes with the arm, and the hand turns in it at the wrist.
        let from = self.corners.len();
        let long = 0.092;
        let gather = |y: f64, a: f64| 0.0024 * lumps(v3(y * 95.0, 1.3 * cos(a), 1.3 * sin(a))) * bump(y, 0.078, 0.030) + 0.0012 * lumps(v3(y * 30.0, 1.5 * cos(a), 1.5 * sin(a)));
        self.limb(long, |y| lerp(0.0385, 0.0290, smoothstep(y, 0.015, 0.080)), [26, 34], gather, |y, _, _| (Stuff::Glove, 1.0 - 0.35 * bump(y, 0.080, 0.018)));
        let hoop = |y: f64, r: f64| -> Vec<V3> { (0..=30).map(|k| TAU * f64::from(k % 30) / 30.0).map(|a| v3(r * sin(a), y, r * cos(a))).collect() };
        self.tube(&hoop(0.066, 0.0312), 0.0030, 6, Stuff::Webbing, 0.9);
        self.corners[from..].iter_mut().for_each(|c| c.pos += V3::UP * 0.194);
    }

    /// Half of a glove is leather and half is cloth, sewn together down both sides.
    fn hand(&mut self) {
        let glove = |n: V3| if n.z > 0.12 { Stuff::Leather } else { Stuff::Glove };
        self.part("signer_palm_r".into());
        // Height, half width, half depth: from the wrist to the knuckles.
        let rings = [
            [-0.030, 0.0290, 0.0265],
            [-0.004, 0.0320, 0.0225],
            [0.020, 0.0385, 0.0190],
            [0.050, 0.0450, 0.0170],
            [0.080, 0.0480, 0.0155],
            [0.100, 0.0470, 0.0135],
            [0.110, 0.0420, 0.0100],
        ];
        let at = |y: f64| {
            let k = rings.partition_point(|r| r[0] < y).clamp(1, rings.len() - 1);
            let (a, b) = (rings[k - 1], rings[k]);
            let t = smoothstep(y, a[0], b[0]) * 0.5 + ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) * 0.5;
            [lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
        };
        let (high, round) = (self.many(54), self.many(40));
        let knuckles = [-0.036, -0.0125, 0.0125, 0.034];
        let mut rows = vec![vec![v3(0.0, -0.034, 0.0); round + 1]];
        let mut inner = vec![v3(0.0, -0.01, 0.0)];
        for i in 0..=high {
            let y = lerp(-0.030, 0.112, i as f64 / high as f64);
            let [w, d] = at(y);
            // The far end closes round between the fingers.
            let shut = (1.0 - sq(((y - 0.098) / 0.0145).max(0.0))).max(0.0).sqrt();
            rows.push(
                (0..=round)
                    .map(|k| {
                        let [x, z] = squared(TAU * (k % round) as f64 / round as f64, [w, d], lerp(2.2, 3.0, smoothstep(y, -0.02, 0.05)));
                        let front = smoothstep(z, 0.0, 0.010);
                        let back = smoothstep(-z, 0.0, 0.010);
                        // The ball of the thumb, the heel of the hand, and the hollow between them.
                        let mut out = front * (0.0115 * bump(x, -0.024, 0.017) * bump(y, 0.030, 0.026) + 0.0065 * bump(x, 0.027, 0.014) * bump(y, 0.028, 0.032) - 0.0035 * bump(x, 0.004, 0.012) * bump(y, 0.050, 0.022));
                        out += front * 0.0035 * bump(y, 0.092, 0.010);
                        // Knuckles, and the cloth drawn over them.
                        out -= back * knuckles.iter().map(|k| 0.0046 * bump(x, *k, 0.0065) * bump(y, 0.098, 0.011)).sum::<f64>();
                        out -= back * 0.0016 * lumps(v3(x * 60.0, y * 110.0, 3.0)) * bump(y, 0.05, 0.05);
                        // Creases round the wrist.
                        let gather = 0.0022 * lumps(v3(y * 95.0, x * 22.0, z * 22.0)) * bump(y, -0.018, 0.022);
                        v3((x + gather * x / w.max(1e-6)) * shut.max(0.02), y, (z + out + gather * z / d.max(1e-6)) * shut.max(0.02))
                    })
                    .collect(),
            );
            inner.push(v3(0.0, y.min(0.09), 0.0));
        }
        self.sheet(&rows, &inner, |u, _, n| {
            let y = lerp(-0.030, 0.112, u);
            (if y < -0.012 { Stuff::Glove } else { glove(n) }, 1.0 - 0.45 * bump(y, 0.112, 0.012) - 0.25 * bump(y, -0.018, 0.012))
        });
        for side in [-1.0, 1.0] {
            let seam: Vec<V3> = (0..=16).map(|i| lerp(-0.008, 0.094, f64::from(i) / 16.0)).map(|y| v3(side * (at(y)[0] + 0.0002), y, 0.0015)).collect();
            self.tube(&seam, 0.0011, 5, Stuff::Seam, 0.8);
        }
        for (i, (_, long, [r0, r1])) in FINGERS.iter().enumerate() {
            let pieces = long.iter().filter(|p| **p > 0.0).count();
            for (j, piece) in long.iter().enumerate().take(pieces) {
                self.part(format!("signer_finger{i}{j}_r"));
                let (a, b) = (r0 + (r1 - r0) * j as f64 / pieces as f64, r0 + (r1 - r0) * (j + 1) as f64 / pieces as f64);
                let (piece, tip) = (*piece, j + 1 == pieces);
                // Thicker at the joints, with creases across the inside of them and wrinkles over the back.
                let r = move |y: f64| lerp(a, b, y / piece) - 0.0006 * bump(y, piece * 0.5, piece * 0.3) - if tip { 0.0012 * smoothstep(y, piece * 0.4, piece) } else { 0.0 };
                let shape = move |y: f64, turn: f64| {
                    let inside = smoothstep(cos(turn), 0.1, 0.7);
                    let outside = smoothstep(-cos(turn), 0.1, 0.7);
                    let joint = bump(y, 0.002, 0.0022) + bump(y, piece - 0.002, 0.0022) + 0.7 * bump(y, piece * 0.5, 0.0016);
                    -0.0010 * inside * joint - 0.0006 * outside * sin(y * 900.0) * bump(y, 0.0, 0.007) + 0.0005 * inside * bump(y, piece * 0.5, piece * 0.3) - 0.0006 * cos(turn).abs()
                };
                self.limb(piece, r, [14, 18], shape, move |y, _, n| (glove(n), if j == 0 { 0.62 + 0.38 * smoothstep(y, 0.0, 0.016) } else { 1.0 }));
                for side in [-1.0, 1.0] {
                    let line: Vec<V3> = (0..=6).map(|k| piece * f64::from(k) / 6.0).map(|y| v3(side * (r(y) + 0.0001), y, 0.12 * r(y))).collect();
                    self.tube(&line, 0.0010, 5, Stuff::Seam, 0.8);
                }
            }
        }
    }

    /// The other hand and arm, from the parts and corners that begin here.
    fn mirror(&mut self, [part, corner, index]: [usize; 3]) {
        let more = (self.parts.len() - part) as u8;
        for k in part..self.parts.len() {
            let name = self.parts[k].name.replace("_r", "_l");
            self.part(name);
        }
        let (corners, indices) = (self.corners[corner..].to_vec(), self.indices[index..].to_vec());
        let flip = |v: V3| V3 { x: -v.x, ..v };
        let shift = corners.len() as u32;
        self.corners.extend(corners.iter().map(|c| Corner { pos: flip(c.pos), normal: flip(c.normal), owner: [c.owner[0] + more, c.owner[1], 0, c.owner[3]], ..*c }));
        self.indices.extend(indices.as_chunks::<3>().0.iter().flat_map(|t| [t[0], t[2], t[1]].map(|i| i + shift)));
    }

    /// About the neck.
    fn head(&mut self) {
        self.part("signer_head".into());
        let at = v3(0.0, 0.165, 0.0);
        // Down from the crown and round from the front. Below its widest it goes nearly straight down, over the ears.
        let shell = |down: f64, round: f64, more: f64| {
            let round = wrap_pi(round);
            let across = if down < FRAC_PI_2 { sin(down) } else { 1.0 - 0.26 * sq((down - FRAC_PI_2) / 0.9) };
            let ear = 0.0115 * bump(down, 1.95, 0.36) * bump(round.abs(), 1.52, 0.42);
            let deep = if cos(round) > 0.0 { 0.150 } else { 0.168 };
            at + v3(sin(round) * (0.127 * across + ear + more), cos(down) * (0.148 + more), cos(round) * (deep * across + more))
        };
        // It is cut away in front from the brow to the jaw, and is shorter at the back than at the sides.
        let foot = |round: f64| {
            let aside = wrap_pi(round).abs();
            lerp(1.04, 2.24 + 0.26 * bump(aside, 1.55, 0.55), smoothstep(aside, 0.80, 1.16))
        };
        let (high, round) = (self.many(40), self.many(110));
        let turn = |k: usize| TAU * (k % round) as f64 / round as f64;
        let rows: Vec<Vec<V3>> = (0..=high).map(|i| (0..=round).map(|k| shell(foot(turn(k)) * i as f64 / high as f64, turn(k), 0.0)).collect()).collect();
        self.sheet(&rows, &vec![at; high + 1], |u, _, _| (Stuff::Shell, 1.0 - 0.35 * smoothstep(u, 0.86, 1.0)));
        let rim: Vec<V3> = (0..=140).map(|k| TAU * f64::from(k % 140) / 140.0).map(|a| shell(foot(a), a, -0.001)).collect();
        self.tube(&rim, 0.0052, 8, Stuff::Rubber, 0.8);
        // A line of tape over the top, front to back.
        let tape: Vec<V3> = (0..=30).map(|k| lerp(-2.1, 0.98, f64::from(k) / 30.0)).map(|d| shell(d.abs(), if d < 0.0 { PI } else { 0.0 }, 0.0012)).collect();
        self.strap(&tape, V3::UP, [0.026, 0.0016], Stuff::Cushion);

        // The visor is down: a dark mirror that stands off the shell, cut out for the nose.
        let edge = |round: f64| {
            let low = 1.86 - 0.20 * bump(round, 0.0, 0.24);
            let half = 0.5 * (low - 1.06) * (1.0 - pow((round / 1.22).abs(), 7.0)).max(0.0).sqrt();
            [0.5 * (low + 1.06) - half, 0.5 * (low + 1.06) + half]
        };
        let (high, wide) = (self.many(22), self.many(56));
        let way = |k: usize| lerp(-1.22, 1.22, k as f64 / wide as f64);
        let glass: Vec<Vec<V3>> = (0..=high)
            .map(|i| {
                (0..=wide)
                    .map(|k| {
                        let [top, low] = edge(way(k));
                        shell(lerp(top, low, i as f64 / high as f64), way(k), 0.0105)
                    })
                    .collect()
            })
            .collect();
        self.sheet(&glass, &vec![at; high + 1], |_, _, _| (Stuff::Visor, 1.0));
        let around: Vec<V3> = (0..=60).map(|k| lerp(-1.22, 1.22, f64::from(k) / 60.0)).map(|a| shell(edge(a)[0], a, 0.0105)).chain((0..=60).rev().map(|k| lerp(-1.22, 1.22, f64::from(k) / 60.0)).map(|a| shell(edge(a)[1], a, 0.0105))).collect();
        self.tube(&around, 0.0024, 6, Stuff::Rubber, 0.9);
        for side in [-1.0, 1.0] {
            self.ball(shell(1.36, side * 1.27, 0.010), v3(0.006, 0.013, 0.013), Stuff::Metal, 1.0);
        }

        // What little of his face there is to see, in the shade of it all.
        self.ball(at + v3(0.0, -0.035, 0.022), v3(0.080, 0.112, 0.112), Stuff::Face, 0.45);
        self.mask(&shell);
        // The collar of his suit, up round his neck.
        let neck = |y: f64, a: f64| 0.0040 * lumps(v3(y * 60.0 + cos(a), 1.3 * cos(a), 1.3 * sin(a)));
        let from = self.corners.len();
        self.limb(0.085, |y| lerp(0.070, 0.056, smoothstep(y, 0.0, 0.06)), [12, 26], neck, |y, _, _| (Stuff::Suit, 0.35 + 0.35 * smoothstep(0.07 - y, 0.0, 0.06)));
        self.corners[from..].iter_mut().for_each(|c| c.pos += v3(0.0, -0.045, -0.016));
    }

    fn mask(&mut self, shell: &dyn Fn(f64, f64, f64) -> V3) {
        // Narrow over the nose, wide at the mouth, and drawn out in front to where the hose is.
        let middle = v3(0.0, 0.076, 0.0);
        let outline = |a: f64| {
            let (s, c) = (sin(a), cos(a));
            let wide = 0.054 - 0.021 * smoothstep(c, 0.0, 1.0) - 0.008 * smoothstep(-c, 0.3, 1.0);
            [wide * s, if c > 0.0 { 0.064 * c } else { 0.052 * c }]
        };
        // How far ahead, how wide, and how far down it has gone.
        let rings = [[0.088, 1.10, 0.0], [0.100, 1.15, 0.0], [0.104, 1.10, 0.0], [0.108, 0.98, 0.0], [0.124, 0.93, 0.001], [0.142, 0.80, 0.004], [0.154, 0.62, 0.008], [0.160, 0.44, 0.011], [0.162, 0.25, 0.012], [0.162, 0.0, 0.012]];
        let round = self.many(44);
        let rows: Vec<Vec<V3>> = rings
            .iter()
            .map(|[ahead, wide, down]| {
                (0..=round)
                    .map(|k| {
                        let [x, y] = outline(TAU * (k % round) as f64 / round as f64);
                        // Its edge follows the face back.
                        middle + v3(x * wide, y * wide - down, ahead - 5.0 * sq(x) * (1.0 - smoothstep(*ahead, 0.11, 0.15)))
                    })
                    .collect()
            })
            .collect();
        let inner: Vec<V3> = rings.iter().map(|[ahead, _, down]| middle + v3(0.0, -down, ahead - 0.03)).collect();
        self.sheet(&rows, &inner, |u, _, _| (if u < 0.28 { Stuff::Rubber } else { Stuff::Mask }, 0.6 + 0.4 * smoothstep(u, 0.1, 0.5)));
        // The valve in front, with its ring.
        self.sweep(&[v3(0.0, 0.066, 0.150), v3(0.0, 0.065, 0.172), v3(0.0, 0.0648, 0.176)], V3::UP, 24, |far, _, a| [cos(a), sin(a)].map(|x| x * if far > 0.024 { 0.017 } else { 0.0205 }), |_, _, _| (Stuff::Rubber, 1.0));
        self.sweep(&[v3(0.0, 0.0655, 0.166), v3(0.0, 0.0653, 0.170)], V3::UP, 24, |_, _, a| [0.0222 * cos(a), 0.0222 * sin(a)], |_, _, _| (Stuff::Metal, 1.0));
        // Straps to the catches on the helmet.
        for side in [-1.0, 1.0] {
            let catch = shell(2.02, side * 1.12, 0.010);
            for up in [0.012, -0.014] {
                let from = v3(side * 0.047, 0.078 + up, 0.108);
                self.strap(&curve(&[from, (from + catch) * 0.5 + v3(side * 0.012, up * 0.3, 0.010), catch + v3(0.0, up * 0.4, 0.004)], 10), v3(side, 0.0, 0.4), [0.013, 0.0028], Stuff::Webbing);
            }
            self.boxed(catch, [0.0055, 0.013, 0.011], Stuff::Metal, 1.0);
        }
        // The hose, ribbed all the way, over his chest.
        let line = curve(&[v3(0.0, 0.040, 0.138), v3(0.0, 0.016, 0.158), v3(0.002, -0.030, 0.160), v3(0.010, -0.085, 0.135), v3(0.020, -0.135, 0.100)], self.many(170));
        self.sweep(&line, V3::FORWARD, self.many(16), |far, _, a| [cos(a), sin(a)].map(|x| x * (0.0172 + 0.0020 * sin(far / 0.0062 * TAU))), |_, _, _| (Stuff::Rubber, 0.9));
    }

    /// About the eye.
    fn body(&mut self) {
        self.part("signer_body".into());
        // Height, half width, half depth, and how far ahead: from his lap to his collar.
        let trunk = [[-0.80, 0.170, 0.130, -0.05], [-0.62, 0.172, 0.128, -0.055], [-0.46, 0.186, 0.130, -0.06], [-0.34, 0.194, 0.124, -0.068], [-0.285, 0.186, 0.112, -0.072], [-0.245, 0.150, 0.096, -0.076], [-0.215, 0.104, 0.080, -0.080], [-0.190, 0.072, 0.068, -0.082]];
        let at = |y: f64| -> [f64; 3] {
            let k = trunk.partition_point(|r| r[0] < y).clamp(1, trunk.len() - 1);
            let (a, b) = (trunk[k - 1], trunk[k]);
            let t = ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
            [lerp(a[1], b[1], t), lerp(a[2], b[2], t), lerp(a[3], b[3], t)]
        };
        let skin = |y: f64, a: f64, more: f64| {
            let [w, d, z] = at(y);
            let [x, deep] = squared(a, [w + more, d + more], 2.5);
            let crease = 0.006 * lumps(v3(x * 13.0, y * 30.0, 2.0 + more * 90.0));
            v3(x, y, z + deep + crease * sin(a))
        };
        let round = self.many(52);
        let coat = |m: &mut Making, [low, top]: [f64; 2], more: f64, narrow: f64, stuff: Stuff| {
            let high = m.many(34);
            let height = |i: usize| lerp(low, top, i as f64 / high as f64);
            let rows: Vec<Vec<V3>> = (0..=high)
                .map(|i| (0..=round).map(|k| skin(height(i), TAU * (k % round) as f64 / round as f64, more)).map(|p| v3(p.x.clamp(-narrow, narrow), p.y, p.z)).collect())
                .collect();
            let inner: Vec<V3> = (0..=high).map(|i| v3(0.0, height(i).min(-0.27), -0.07)).collect();
            m.sheet(&rows, &inner, |u, _, _| (stuff, 1.0 - 0.55 * smoothstep(lerp(low, top, u), -0.27, -0.19)));
        };
        coat(self, [-0.80, -0.190], 0.0, 1.0, Stuff::Suit);
        coat(self, [-0.76, -0.262], 0.013, 0.158, Stuff::Vest);
        for s in [1.0, -1.0] {
            self.ball(v3(s * 0.19, -0.325, -0.07), v3(0.0635, 0.0635, 0.0635), Stuff::Suit, 0.9);
            let front = |x: f64, y: f64, off: f64| {
                let [w, d, z] = at(y);
                v3(s * x, y, z + (d + 0.013) * pow((1.0 - pow(x / (w + 0.013), 2.5)).max(0.0), 1.0 / 2.5) + off)
            };
            // Up over the shoulder to the seat, and down his chest.
            let line = [v3(s * 0.070, -0.250, -0.235), v3(s * 0.076, -0.222, -0.140), v3(s * 0.082, -0.214, -0.060), front(0.084, -0.255, 0.008), front(0.082, -0.33, 0.006), front(0.074, -0.45, 0.006), front(0.060, -0.62, 0.006)];
            self.strap(&curve(&line, self.many(40)), v3(0.0, 1.0, 0.2), [0.044, 0.0055], Stuff::Webbing);
            // The catch that lets him go.
            let catch = front(0.0835, -0.292, 0.013);
            self.boxed(catch, [0.026, 0.030, 0.0075], Stuff::Metal, 1.0);
            self.boxed(catch + v3(0.0, 0.004, 0.009), [0.012, 0.014, 0.005], Stuff::Rubber, 1.0);
            self.boxed(front(0.098, -0.475, 0.012), [0.040, 0.046, 0.017], Stuff::Vest, 0.95);
            self.boxed(front(0.098, -0.440, 0.022), [0.042, 0.014, 0.012], Stuff::Vest, 1.0);
            self.boxed(front(0.092, -0.600, 0.012), [0.044, 0.052, 0.019], Stuff::Vest, 0.9);
        }
        let middle = |y: f64| at(y)[2] + at(y)[1] + 0.013;
        self.strap(&curve(&[v3(-0.082, -0.395, middle(-0.395) - 0.010), v3(0.0, -0.398, middle(-0.398) + 0.006), v3(0.082, -0.395, middle(-0.395) - 0.010)], 12), V3::FORWARD, [0.040, 0.005], Stuff::Webbing);
        self.boxed(v3(0.0, -0.398, middle(-0.398) + 0.011), [0.021, 0.024, 0.006], Stuff::Metal, 1.0);
        // His name, and a pull with beads.
        self.boxed(v3(-0.045, -0.335, middle(-0.335) + 0.003), [0.027, 0.0105, 0.003], Stuff::PatchBlue, 1.0);
        let zip: Vec<V3> = (0..=14).map(|k| lerp(-0.70, -0.27, f64::from(k) / 14.0)).map(|y| v3(0.0, y, middle(y) + 0.001)).collect();
        self.strap(&zip, V3::FORWARD, [0.010, 0.0035], Stuff::Metal);

    }

    /// The seat: a frame, a cushion for his head and one for his back, and the box the straps come out of.
    fn seat(&mut self) {
        self.part("signer_seat".into());
        let slope = [[-0.92, -0.225], [-0.10, -0.300]];
        for (half, off, stuff) in [(0.225, 0.0, Stuff::Mask), (0.165, 0.032, Stuff::Cushion)] {
            let [a, b] = slope;
            let deep = if off > 0.0 { 0.030 } else { 0.040 };
            let rings = [[a[0], 0.001, 0.001, a[1] + off], [a[0], half - 0.01, deep - 0.008, a[1] + off], [a[0] + 0.012, half, deep, a[1] + off], [b[0] - 0.014, half, deep, b[1] + off], [b[0] - 0.003, half - 0.006, deep - 0.006, b[1] + off], [b[0], half - 0.016, deep - 0.014, b[1] + off], [b[0], 0.001, 0.001, b[1] + off]];
            self.block(V3::ZERO, &rings, 7.0, stuff, 0.9);
        }
        self.boxed(v3(0.0, 0.005, -0.319), [0.150, 0.118, 0.036], Stuff::Mask, 0.95);
        self.boxed(v3(0.0, 0.010, -0.282), [0.112, 0.085, 0.030], Stuff::Cushion, 0.9);
    }
}

/// `fine` is 1 for somebody who fills the picture, and less for somebody far off.
pub fn model(fine: f64) -> Result<Model, ModelError> {
    let mut m = Making { parts: Vec::new(), corners: Vec::new(), indices: Vec::new(), fine };
    m.seat();
    m.body();
    m.head();
    let from = [m.parts.len(), m.corners.len(), m.indices.len()];
    m.arm();
    m.hand();
    m.mirror(from);
    Model::finish(m.parts, m.corners, m.indices, Vec::new(), Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_is_a_man_with_ten_fingers() {
        for (fine, most) in [(1.0, 110_000), (0.5, 48_000), (0.4, 40_000)] {
            let started = std::time::Instant::now();
            let m = model(fine).unwrap();
            println!("{} triangles, {} corners, {:.0} ms", m.indices.len() / 3, m.places.len(), started.elapsed().as_secs_f64() * 1e3);
            let named = |end: &str| m.parts.iter().filter(|p| p.name.starts_with("signer_finger") && p.name.ends_with(end)).count();
            assert_eq!((named("_l"), named("_r"), m.parts.len()), (14, 14, 37));
            assert!(m.indices.len() / 3 < most && m.places.iter().all(|p| p.pos.iter().all(|x| x.is_finite() && x.abs() < 1.0)));
        }
        let started = std::time::Instant::now();
        assert!(cloth::pictures().is_ok());
        println!("cloth {:.0} ms", started.elapsed().as_secs_f64() * 1e3);
    }
}
