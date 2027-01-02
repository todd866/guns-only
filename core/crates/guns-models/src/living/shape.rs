//! Small models built from sums when the game starts, so that they cost nothing to download. Metres;
//! x right, y up, z forward.

/// Keep in step with life.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Corner {
    pub at: [f32; 3],
    /// And in the fourth place what it is made of.
    pub normal: [i8; 4],
    /// Square root of linear light, then openness to the sky.
    pub color: [u8; 4],
    /// The joint it turns about: see [`Joint`].
    pub pivot: [f32; 3],
    /// What moves it, how far it takes the body's own colour, where in the step it is, and how much it moves.
    pub joint: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(i8)]
pub enum Stuff {
    /// Shines a little.
    Paint = 0,
    Dull = 1,
    Glass = 2,
    /// Lamps at the front and at the back.
    Lamp = 3,
    TailLamp = 4,
    /// Thin, and lets some light through.
    Feather = 5,
    /// Under a roof, where only lamps and doors light it: `open` says how much.
    Inside = 6,
    /// Gives light of its own colour.
    Tube = 7,
    Shell = 8,
    Enamel = 9,
    Clearcoat = 10,
    Brushed = 11,
    StopLens = 12,
    ReverseLens = 13,
    AmberLens = 14,
    Tread = 15,
    BackupLamp = 16,
    /// A high stop light has no running filament.
    StopStrip = 17,
    /// A position light stays dim under braking.
    RunningStrip = 18,
    HeadLens = 19,
    SpotLens = 20,
    /// Stamped rally shell, with a clear finish over the vinyl.
    StagePanel = 21,
    /// Reflective insert aimed back along the road from the driver's seat.
    Silvered = 22,
    Suede = 23,
    Fascia = 24,
    Dial = 25,
    RotorFace = 26,
    Forging = 27,
    StoneGuard = 28,
    Spoke = 29,
    Gauntlet = 30,
    Cuff = 31,
    DoorPad = 32,
    Louvre = 33,
    Bezel = 34,
    Banner = 35,
    ArchFabric = 36,
    Chequers = 37,
    Creek = 38,
    Shingle = 39,
    Mud = 40,
    Puddle = 41,
    Driftwood = 42,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    Fixed,
    /// A wing from the shoulder, at this distance out and height.
    Wing { out: f32, up: f32 },
    /// The outer part, which turns about the elbow as well.
    Tip { out: f32, up: f32, elbow: f32 },
    /// A leg that swings from the hip, this share of a stride behind the first.
    Leg { hip: [f32; 3], late: f32 },
    /// A head and neck that go down from the shoulders.
    Head { from: [f32; 3] },
    /// An arm from the shoulder, the right one or the left.
    Arm { from: [f32; 3], right: bool },
    /// Washing, below its line.
    Cloth { line: f32 },
    /// Turns all the time about the way ahead.
    Propeller { hub: [f32; 3] },
    /// And about the way up.
    Rotor { hub: [f32; 3] },
    /// Folds away into this place.
    Folds { into: [f32; 3] },
    /// Lies on the ground, and is drawn over it however roughly the ground is drawn.
    Flat,
    SnowSection,
    /// A compliant casing around a rigid rotating wheel.
    Tyre,
    /// A rigid wheel and its freely hanging cabins, in the local XY plane.
    ObservationRim { hub: [f32;3] },
    ObservationCabin { pin: [f32;3] },
    /// A roadside banner held along local X = 0.
    Banner,
    /// Bolted edge of a rubber gravel guard.
    Flap { rail: [f32;3] },
    /// Derby animated part driven by pose[0] (0..1) or season in pose[1].
    /// mode: 0=extend +Z (chaser spring/glove), 1=tip around X (splatter bucket),
    /// 2=drop -Y (tow hook/cable), 3=umbrella open/fold, 4=blinking lamp,
    /// 5=winter snow cap (hidden when pose[1] > 0.5), 6=fast blurred rotor spin.
    DerbyAction { pivot: [f32; 3], mode: u8, weight: u8 },
    /// Articulated part of a red raider machine (machine 0..4 => joint kind 40..44, sub-part in `joint[2]`).
    Raider { machine: u8, part: u8, pivot: [f32; 3] },
}

#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub color: [f32; 3],
    pub stuff: Stuff,
    /// Share of the body's own colour, which `color` then darkens or lightens.
    pub own: f32,
    pub open: f32,
}

pub const fn ink(color: [f32; 3], stuff: Stuff) -> Ink {
    Ink { color, stuff, own: 0.0, open: 1.0 }
}
pub const fn own(shade: f32, stuff: Stuff) -> Ink {
    Ink { color: [shade; 3], stuff, own: 1.0, open: 1.0 }
}

impl Ink {
    pub const fn open(self, open: f32) -> Ink {
        Ink { open, ..self }
    }
}

type P = [f32; 3];

#[derive(Default)]
pub struct Solid {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    /// Added to every place.
    pub shift: P,
    /// What moves the faces, blocks and tubes that follow.
    pub joint: Option<Joint>,
}

pub(super) fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(super) fn unit(a: P) -> P {
    let long = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
    a.map(|v| v / long)
}

impl Solid {
    pub fn at(shift: P) -> Solid {
        Solid { shift, ..Default::default() }
    }

    pub(super) fn corner(&mut self, at: P, normal: P, ink: &Ink, joint: Joint) -> u32 {
        let s = self.shift;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let n = normal.map(|v| (v * 127.0) as i8);
        let joint = if joint == Joint::Fixed { self.joint.unwrap_or(joint) } else { joint };
        let moved = |p: P| [p[0] + s[0], p[1] + s[1], p[2] + s[2]];
        let mut late = 0;
        let mut strength = 255;
        let (pivot, kind) = match joint {
            Joint::Fixed => ([0.0; 3], 0),
            Joint::Leg { hip, late: share } => {
                late = byte(share);
                (moved(hip), 3)
            }
            Joint::Head { from } => (moved(from), 4),
            Joint::Arm { from, right } => (moved(from), if right { 5 } else { 6 }),
            Joint::Cloth { line } => ([0.0, line + s[1], 0.0], 7),
            Joint::Propeller { hub } => (moved(hub), 8),
            Joint::Rotor { hub } => (moved(hub), 9),
            Joint::Folds { into } => (moved(into), 10),
            Joint::SnowSection => ([0.;3],25),
            Joint::Flat => ([0.0; 3], 11),
            Joint::Tyre => ([0.0; 3], 16),
            Joint::ObservationRim { hub } => (moved(hub), 20),
            Joint::ObservationCabin { pin } => (moved(pin), 21),
            Joint::Banner => ([0.;3], 22),
            Joint::Flap { rail } => (moved(rail), 19),
            Joint::DerbyAction { pivot, mode, weight } => {
                late = mode;
                strength = weight;
                (moved(pivot), 26)
            }
            Joint::Raider { machine, part, pivot } => {
                late = part;
                (moved(pivot), 40 + machine)
            }
            Joint::Wing { out, up } => ([out, up + s[1], 0.0], 1),
            Joint::Tip { out, up, elbow } => ([out, up + s[1], elbow], 2),
        };
        self.corners.push(Corner {
            at: [at[0] + s[0], at[1] + s[1], at[2] + s[2]],
            normal: [n[0], n[1], n[2], ink.stuff as i8],
            color: [byte(ink.color[0].sqrt()), byte(ink.color[1].sqrt()), byte(ink.color[2].sqrt()), byte(ink.open)],
            pivot,
            joint: [kind, byte(ink.own), late, strength],
        });
        self.corners.len() as u32 - 1
    }

    /// Join two rings of cloth, sharing the normals around each curve. Separate
    /// bands can meet at a crease or change colour without bleeding across it.
    pub(super) fn band<const N: usize>(&mut self, a: &[P; N], b: &[P; N], ink: &Ink) {
        let first = self.corners.len() as u32;
        for ring in [a, b] {
            for i in 0..N {
                let across = sub(ring[(i + 1) % N], ring[(i + N - 1) % N]);
                let n = unit(cross(across, sub(b[i], a[i])));
                self.corner(ring[i], n, ink, Joint::Fixed);
            }
        }
        let n = N as u32;
        for i in 0..n {
            let j = (i + 1) % n;
            self.indices.extend([i, j, j+n, i, j+n, i+n].map(|k| first + k));
        }
    }

    /// Indexed patch with shared normals along both section lines. Separate
    /// patches at folds and parting lines so only rolled edges catch a gradient.
    pub fn skin(&mut self, [nx, ny]: [u32; 2], at: impl Fn(u32, u32) -> P, inside: P, ink: &Ink) {
        let start = self.corners.len() as u32;
        // Choose winding once. At a concave fold an individual vertex can
        // face back towards the centre without turning the sheet inside out.
        let (cx, cy) = (nx / 2, ny / 2);
        let along = sub(at(cx + 1,cy), at(cx,cy));
        let across = sub(at(cx,cy + 1), at(cx,cy));
        let outward = sub(at(cx,cy), inside);
        let flip = cross(along, across).iter().zip(outward).map(|(a,b)| a*b).sum::<f32>() < 0.;
        for y in 0..=ny {
            for x in 0..=nx {
                let p = at(x, y);
                let dx = sub(at((x + 1).min(nx), y), at(x.saturating_sub(1), y));
                let dy = sub(at(x, (y + 1).min(ny)), at(x, y.saturating_sub(1)));
                let mut normal = unit(cross(dx, dy));
                if flip {
                    normal = normal.map(|a| -a);
                }
                self.corner(p, normal, ink, Joint::Fixed);
                if x > 0 && y > 0 {
                    let d = start + y * (nx + 1) + x;
                    let a = d - nx - 2;
                    self.indices.extend([a, a + 1, d, a, d, d - 1]);
                }
            }
        }
    }

    /// A flat face. The normal is turned to point away from `inside`.
    pub fn face(&mut self, points: &[P], inside: P, ink: &Ink) {
        let mut n = [0.0; 3];
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            // Summed round the edge, because the points need not lie quite level.
            let part = cross(sub(*a, points[0]), sub(*b, points[0]));
            n = core::array::from_fn(|k| n[k] + part[k]);
        }
        let mut n = unit(n);
        let out = sub(points[0], inside);
        if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] < 0.0 {
            n = n.map(|v| -v);
        }
        let first = self.corners.len() as u32;
        for p in points {
            self.corner(*p, n, ink, Joint::Fixed);
        }
        for k in 1..points.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// A face in `n` pieces each way, whose corners may differ in paint.
    pub fn graded(&mut self, n: [u32; 2], at: impl Fn(u32, u32) -> P, inside: P, paint: impl Fn(P) -> Ink) {
        let (from, a, b) = (at(0, 0), at(n[0], 0), at(0, n[1]));
        let mut normal = unit(cross(sub(a, from), sub(b, from)));
        // Here the face looks toward `inside`.
        let to = sub(inside, from);
        if normal[0] * to[0] + normal[1] * to[1] + normal[2] * to[2] < 0.0 {
            normal = normal.map(|v| -v);
        }
        let first = self.corners.len() as u32;
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let p = at(i, j);
                self.corner(p, normal, &paint(p), Joint::Fixed);
            }
        }
        let wide = n[0] + 1;
        for (i, j) in (0..n[1]).flat_map(|j| (0..n[0]).map(move |i| (i, j))) {
            let k = first + j * wide + i;
            self.indices.extend([k, k + 1, k + wide, k + 1, k + wide + 1, k + wide]);
        }
    }

    pub fn block(&mut self, low: P, high: P, ink: &Ink) {
        let middle: P = core::array::from_fn(|k| (low[k] + high[k]) * 0.5);
        let c = |i: usize| -> P { core::array::from_fn(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }) };
        // Nobody looks up from the road.
        for f in [[1, 3, 7, 5], [0, 2, 6, 4], [2, 3, 7, 6], [4, 5, 7, 6], [0, 1, 3, 2]] {
            self.face(&f.map(c), middle, ink);
        }
    }

    /// A shape seen from the side, `[z, y, half width]` at each point, stretched across. The last side,
    /// back to the first point, is left open.
    pub fn slab(&mut self, side: &[[f32; 3]], top: &Ink, sides: &Ink) {
        let n = side.len() as f32;
        let inside = [0.0, side.iter().map(|p| p[1]).sum::<f32>() / n, side.iter().map(|p| p[0]).sum::<f32>() / n];
        for w in side.windows(2) {
            let [[z0, y0, w0], [z1, y1, w1]] = [w[0], w[1]];
            self.face(&[[-w0, y0, z0], [w0, y0, z0], [w1, y1, z1], [-w1, y1, z1]], inside, top);
        }
        for hand in [-1.0, 1.0] {
            let points: Vec<P> = side.iter().map(|p| [p[2] * hand, p[1], p[0]]).collect();
            self.face(&points, inside, sides);
        }
    }

    pub fn wheels(&mut self, axles: &[f32], radius: f32, half_track: f32, wide: f32, sides: u32) {
        const TYRE: Ink = ink([0.022, 0.021, 0.020], Stuff::Dull);
        const HUB: Ink = ink([0.22, 0.22, 0.22], Stuff::Paint);
        for z in axles {
            for hand in [-1.0, 1.0] {
                let (inner, outer) = ((half_track - wide) * hand, half_track * hand);
                let rim = |k: u32, r: f32, x: f32| {
                    let (s, c) = (k as f32 / sides as f32 * core::f32::consts::TAU).sin_cos();
                    [x, radius + c * r, z + s * r]
                };
                for k in 0..sides {
                    self.face(&[rim(k, radius, inner), rim(k + 1, radius, inner), rim(k + 1, radius, outer), rim(k, radius, outer)], [inner, radius, *z], &TYRE.open(0.5));
                }
                let disc = |r: f32, x: f32| (0..sides).map(|k| rim(k, r, x)).collect::<Vec<P>>();
                self.face(&disc(radius, outer), [inner, radius, *z], &TYRE.open(0.8));
                if sides > 6 {
                    self.face(&disc(radius * 0.55, outer + 0.012 * hand), [inner, radius, *z], &HUB);
                }
            }
        }
    }

    /// Rings of `sides` points one behind the other: `[z, y, half width, half height]`, back to front.
    /// Smooth, and closed at both ends.
    pub fn tube(&mut self, rings: &[[f32; 4]], sides: u32, paint: impl Fn(f32, f32) -> Ink) {
        let first = self.corners.len() as u32;
        for (i, [z, y, w, h]) in rings.iter().enumerate() {
            let (a, b) = (rings[i.saturating_sub(1)], rings[(i + 1).min(rings.len() - 1)]);
            // How fast it widens, for the way its skin faces.
            let slope = ((b[2] + b[3]) - (a[2] + a[3])) * 0.5 / (b[0] - a[0]).abs().max(1e-3);
            for k in 0..sides {
                let (s, c) = ((k as f32 + 0.5) / sides as f32 * core::f32::consts::TAU).sin_cos();
                let n = unit([s / w.max(0.01) * h.max(0.01), c, -slope * (b[0] - a[0]).signum()]);
                self.corner([s * w, y + c * h, *z], n, &paint(i as f32 / (rings.len() - 1) as f32, c), Joint::Fixed);
            }
        }
        for i in 0..rings.len() as u32 - 1 {
            for k in 0..sides {
                let (a, b) = (first + i * sides + k, first + i * sides + (k + 1) % sides);
                self.indices.extend([a, b, a + sides, b, b + sides, a + sides]);
            }
        }
        for end in [first, first + (rings.len() as u32 - 1) * sides] {
            for k in 1..sides - 1 {
                self.indices.extend([end, end + k, end + k + 1]);
            }
        }
    }

    /// Both wings. `lines` run from the shoulder out: `[x, z in front, z behind]`; the elbow is the one
    /// numbered `elbow`.
    pub fn wings(&mut self, up: f32, lines: &[[f32; 3]], elbow: usize, paint: impl Fn(f32, bool) -> Ink) {
        let (out, bend) = (lines[0][0], lines[elbow][0]);
        for hand in [-1.0f32, 1.0] {
            let first = self.corners.len() as u32;
            for (i, [x, front, behind]) in lines.iter().enumerate() {
                let joint = if i <= elbow { Joint::Wing { out, up } } else { Joint::Tip { out, up, elbow: bend } };
                let share = i as f32 / (lines.len() - 1) as f32;
                // The front edge is thick and the wing falls away behind it.
                self.corner([x * hand, up, *front], [0.0, 0.95, 0.31], &paint(share, true), joint);
                self.corner([x * hand, up - 0.02 * (front - behind), *behind], [0.0, 0.99, -0.12], &paint(share, false), joint);
            }
            for i in 0..lines.len() as u32 - 1 {
                let a = first + i * 2;
                self.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
    }

    /// Everything from here on moves like this, until told otherwise.
    pub fn moves(&mut self, joint: Joint) {
        self.joint = Some(joint).filter(|j| *j != Joint::Fixed);
    }

    /// A limb with a square section, from one place to another: half widths at its two ends.
    pub fn limb(&mut self, from: P, to: P, half: [f32; 2], ink: &Ink) {
        let along = unit(sub(to, from));
        let u = unit(cross(along, if along[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
        let v = cross(along, u);
        let ring = |p: P, r: f32| [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, b): (f32, f32)| core::array::from_fn(|k| p[k] + (u[k] * a + v[k] * b) * r));
        let (a, b): ([P; 4], [P; 4]) = (ring(from, half[0]), ring(to, half[1]));
        let middle: P = core::array::from_fn(|k| (from[k] + to[k]) * 0.5);
        for k in 0..4 {
            self.face(&[a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]], middle, ink);
        }
        self.face(&b, from, ink);
    }

    /// One thin flat piece, seen from both sides.
    pub fn sheet(&mut self, points: &[P], ink: &Ink) {
        self.face(points, [points[0][0], points[0][1] - 1.0, points[0][2]], ink);
    }
}
