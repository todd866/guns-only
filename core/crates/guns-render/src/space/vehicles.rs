//! Cached body-space geometry. +Z is the nose, dimensions in metres.
use super::*;
use std::sync::OnceLock;
type Skin = ([f32; 3], [f32; 4]);
type Body = Mesh<PropVertex>;
const X: V3 = V3::RIGHT;
const Y: V3 = V3::UP;
const Z: V3 = V3::FORWARD;
const STEEL: Skin = ([0.19, 0.22, 0.24], [0., 0., 0., 7.]);
const FRAME: Skin = ([0.046, 0.059, 0.072], [0., 0., 0., 7.]);
const TILE: Skin = ([0.46, 0.47, 0.42], [0., 0., 0., 8.]);
const GLASS: Skin = ([0.009, 0.034, 0.049], [0., 0., 0., 9.]);
const RUBBER: Skin = ([0.014, 0.019, 0.024], [0., 0., 0., 10.]);
const LAMP: Skin = ([1., 0.91, 0.74], [0., 0.3, 4., 0.]);
// Private template markers resolved before upload.
const PAINT: Skin = ([0.; 3], [0., 0., 0., -1.]);
const BEACON: Skin = ([0.; 3], [0., 0., 0., -2.]);
const fn jet(i:usize) -> Skin { ([0.;3],[0.,0.,0.,-3. - i as f32]) }
const MOTOR: Skin = jet(4);

struct Yard {
    mesh: Body,
    fine: bool,
}
impl Yard {
    fn block(&mut self, c: V3, h: [f64; 3], mat: Skin) {
        add_dyn_box(&mut self.mesh, c, X, Y, Z, h, mat);
    }
    // Loft chamfered pressure shells. A section is [station, rise, beam/2, draft/2].
    fn shell(&mut self, x: f64, sections: &[[f64; 4]], mat: Skin) {
        let rim = |[z, y, w, h]: [f64; 4]| {
            let b = w.min(h) * 0.49;
            [
                (w, -h + b),
                (w, h - b),
                (w - b, h),
                (-w + b, h),
                (-w, h - b),
                (-w, -h + b),
                (-w + b, -h),
                (w - b, -h),
            ]
            .map(|(u, v)| v3(x + u, y + v, z))
        };
        for pair in sections.windows(2) {
            let (a, b) = (rim(pair[0]), rim(pair[1]));
            for i in 0..8 {
                let j = (i + 1) % 8;
                let n = (a[j] - a[i]).cross(b[i] - a[i]).unit();
                add_dyn_quad(&mut self.mesh, a[i], a[j], b[j], b[i], n, mat);
            }
        }
        for (k, n) in [(0, -Z), (sections.len() - 1, Z)] {
            let mut p = rim(sections[k]);
            if k == 0 {
                p.reverse();
            }
            for i in [1, 3, 5] {
                add_dyn_quad(&mut self.mesh, p[0], p[i], p[i + 1], p[i + 2], n, mat);
            }
        }
    }
    // Turned components, including the inner wall and recessed hot face of each nozzle.
    fn lathe(&mut self, c: V3, r: f64, profile: &[(f64, f64, Skin)]) {
        let count = if !self.fine || r < 0.10 { 8 } else if r < 0.45 { 10 } else { 16 };
        for i in 0..count {
            let radial = |j: i32| {
                let (s, t) = (f64::from(j) * std::f64::consts::TAU / f64::from(count)).sin_cos();
                X * t + Y * s
            };
            let (a, b) = (radial(i), radial(i + 1));
            for p in profile.windows(2) {
                let (z, w, _) = p[0];
                let (l, h, mat) = p[1];
                // A turned part is smooth around the axis with a hard
                // break at each change in the axial profile.
                let normal = |axis: V3| (axis*(l-z) - Z*(h-w)).unit().to_f32();
                let first = self.mesh.vertices.len();
                add_dyn_quad(&mut self.mesh,c+(Z*z+a*w)*r,c+(Z*z+b*w)*r,
                    c+(Z*l+b*h)*r,c+(Z*l+a*h)*r,Z,mat);
                for (vertex,axis) in self.mesh.vertices[first..].iter_mut().zip([a,b,b,a]) {
                    vertex.normal=normal(axis);
                }
            }
        }
    }
    fn engines(&mut self, x: f64, y: f64, z: f64, r: f64) {
        let c = v3(x, y, z);
        // Recessed annular discharge channel around a dark centre pole.
        // The throat stays dark when the drive is coasting.
        let nickel: Skin=([0.36,0.287,0.205],[0.,0.,0.,7.]);
        if self.fine {
            self.lathe(c,r,&[
                (-0.54,0.,FRAME),(-0.54,0.23,FRAME),(-0.48,0.3,nickel),
                (-0.32,0.34,RUBBER),(-0.32,0.48,MOTOR),(-0.46,0.55,FRAME),
                (-0.71,0.73,nickel),(-1.09,0.88,FRAME),(-1.09,0.957,STEEL),
                (-1.025,0.968,nickel),(-0.34,0.71,FRAME),(-0.23,0.86,nickel),
                (-0.08,0.87,FRAME),(0.,1.,STEEL),(0.36,1.,FRAME),
            ]);
        } else {
            self.lathe(c,r,&[
                (-0.44,0.,FRAME),(-0.44,0.29,FRAME),(-0.44,0.53,MOTOR),
                (-1.09,0.88,FRAME),(-1.09,0.957,STEEL),
                (-0.19,0.82,FRAME),(0.,1.,STEEL),(0.36,1.,FRAME),
            ]);
        }
    }
    // Flared four-sided reaction jets. Index is the direction the ship
    // accelerates, so the valve on the port flank produces starboard thrust.
    fn valve(&mut self, p:V3, n:V3, span:V3, radius:f64, index:usize) {
        let x=span*radius;
        let y=n.cross(x);
        let a=[p-x-y,p+x-y,p+x+y,p-x+y];
        let b=a.map(|pt| p+(pt-p)*0.56-n*(radius*0.31));
        for i in 0..4 {
            let j=(i+1)%4;
            add_dyn_quad(&mut self.mesh,a[i],a[j],b[j],b[i],n,FRAME);
        }
        add_dyn_quad(&mut self.mesh,b[0],b[1],b[2],b[3],n,jet(index));
    }
    // Paired pressure vessels in the shadow of the upper radiator, exposed
    // plumbing at the accessible end, triangulated cross-members to the drives.
    fn bus(&mut self, s:f64) {
        let foil:Skin=([0.44,0.255,0.082],[0.,0.,0.,7.]);
        let pipe:Skin=([0.47,0.39,0.27],[0.,0.,0.,7.]);
        let x=s*0.56;
        self.lathe(v3(x,0.68,-2.62),0.421,&[
            (-0.94,0.,FRAME),(-0.93,0.31,STEEL),(-0.819,0.591,TILE),
            (-0.48,0.892,TILE),(0.01,1.,TILE),(0.06,1.05,FRAME),
            (0.21,1.05,STEEL),(0.25,1.,FRAME),(0.94,1.,TILE),
        ]);
        self.strut(v3(x,0.68,-3.049),v3(x,0.21,-3.049),0.049,0.051,pipe);
        self.strut(v3(x,0.21,-3.049),v3(x,0.21,-2.215),0.049,0.051,pipe);
        self.block(v3(x,0.22,-2.618),[0.12,0.13,0.139],FRAME);
        self.strut(v3(x,1.176,-2.366),v3(1.97*s,0.624,-1.81),0.046,0.051,STEEL);
        self.strut(v3(x,0.14,-2.343),v3(1.97*s,0.624,-1.81),0.053,0.046,STEEL);
        self.strut(v3(s*1.24,0.52,-1.48),v3(s*1.854,0.412,1.52),0.068,0.04,foil);
        self.strut(v3(s*1.86,0.448,-1.52),v3(s*1.12,0.47,1.58),0.068,0.04,STEEL);
        self.block(v3(x,1.526,-0.412),[0.38,0.051,1.254],RUBBER);
        for i in 0..6 {
            let c=v3(x,1.583,-1.437+f64::from(i)*0.406);
            add_dyn_quad(&mut self.mesh,c-X*0.347-Z*0.189,c-X*0.347+Z*0.189,
                c+X*0.347+Z*0.189,c+X*0.347-Z*0.189,Y,FRAME);
        }
        self.strut(v3(s*0.976,1.482,-1.689),v3(s*0.976,1.482,0.917),0.043,0.031,pipe);
        self.block(v3(s*0.776,1.279,-1.834),[0.168,0.126,0.16],STEEL);
        self.block(v3(s*0.776,1.412,-1.834),[0.073,0.014,0.055],BEACON);
    }
    fn cassette(&mut self) {
        self.shell(
            0.,
            &[
                [-1.86, -0.84, 0.94, 0.63],
                [-1.71, -0.84, 1.13, 0.8],
                [1.71, -0.84, 1.13, 0.8],
                [1.86, -0.84, 0.94, 0.63],
            ],
            TILE,
        );
        for k in [-1., 1.] {
            self.block(v3(0., -0.84, k * 1.89), [0.68, 0.35, 0.055], FRAME);
            self.block(v3(0., -0.84, k * 1.96), [0.49, 0.06, 0.025], BEACON);
            for i in [-1., 1.] {
                self.block(v3(i * 1.12, -0.84, k * 1.13), [0.08, 0.71, 0.13], STEEL);
            }
            self.block(v3(0., -1.67, k * 1.13), [1.14, 0.07, 0.13], STEEL);
        }
    }

    // Open keel. The sealed cassette sits between two independent transfer rails.
    fn shuttle(&mut self, loaded: bool) {
        self.shell(
            0.,
            &[
                [-2.36, 0.5, 1.04, 0.66],
                [-1.68, 0.61, 1.29, 0.8],
                [1.85, 0.73, 1.04, 0.61],
                [2.87, 0.42, 0.71, 0.35],
            ],
            FRAME,
        );
        self.shell(
            0.,
            &[
                [-1.82, 1.12, 1.19, 0.31],
                [0.24, 1.15, 1.08, 0.37],
                [1.12, 1.12, 0.97, 0.34],
            ],
            PAINT,
        );
        self.lathe(
            v3(0., 0.42, 2.8),
            0.32,
            &[
                (0., 1., STEEL),
                (0.8, 1., STEEL),
                (0.8, 0.67, RUBBER),
                (0.66, 0.67, FRAME),
                (0.66, 0., GLASS),
            ],
        );
        if loaded {
            self.cassette();
        }
        for sign in [-1., 1.] {
            let x = sign * 2.48;
            if self.fine {
                self.bus(sign);
                self.valve(v3(x,0.025,2.571),Z,X,0.107,5);
                self.valve(v3(x,1.205,0.989),Y,X,0.116,3);
                self.valve(v3(x,-0.582,0.959),-Y,X,0.116,2);
                self.valve(v3(x+sign*0.921,0.28,1.06),X*sign,Z,0.126,usize::from(sign>0.));
            } else {
                self.lathe(v3(sign*0.56,0.68,-2.62),0.421,&[
                    (-0.94,0.,FRAME),(-0.81,0.57,TILE),(-0.46,0.92,TILE),
                    (0.,1.,TILE),(0.94,1.,TILE),
                ]);
            }
            for z in [-1.5, 1.5] {
                self.block(v3(1.62 * sign, 0.46, z), [0.7, 0.24, 0.24], STEEL);
                self.block(v3(1.42 * sign, -0.44, z), [0.18, 0.96, 0.25], FRAME);
                self.block(v3(1.4 * sign, -1.31, z), [0.24, 0.19, 0.31], PAINT);
            }
            self.block(v3(1.42 * sign, -0.29, 0.), [0.14, 0.13, 2.04], STEEL);
            self.shell(
                x,
                &[
                    [-2.45, 0.18, 0.73, 0.73],
                    [-1.61, 0.22, 0.92, 0.87],
                    [1.46, 0.34, 0.79, 0.74],
                    [2.51, 0.28, 0.57, 0.47],
                ],
                FRAME,
            );
            self.shell(
                x,
                &[
                    [-1.82, 0.22, 0.93, 0.92],
                    [-0.82, 0.22, 0.94, 0.93],
                    [-0.69, 0.22, 0.89, 0.9],
                ],
                PAINT,
            );
            self.shell(
                x,
                &[
                    [0.58, 0.29, 0.89, 0.88],
                    [1.49, 0.34, 0.84, 0.8],
                    [1.83, 0.32, 0.76, 0.72],
                ],
                TILE,
            );
            self.engines(x, 0.18, -2.58, 0.72);
            self.block(v3(x, 0.24, 2.53), [0.31, 0.056, 0.024], LAMP);
            if self.fine {
                for i in 0..6 {
                    let z = -0.56 + f64::from(i) * 0.18;
                    self.block(v3(x, 1.101, z), [0.48, 0.046, 0.054], STEEL);
                    self.block(v3(x + sign * 0.856, 0.23, z), [0.046, 0.39, 0.052], STEEL);
                }
                for z in [-1.663,-0.784,0.615,1.471] {
                    let c=v3(x+sign*0.473,0.939,z);
                    self.strut(c-Y*0.187,c+Y*0.09,0.034,0.029,STEEL);
                }
                self.strut(v3(x+sign*0.473,1.028,-1.697),v3(x+sign*0.473,1.028,1.51),0.04,0.036,STEEL);
            }
        }
    }

    // Two open lattice towers and an underslung cable tray. Keep the receiving bore empty.
    fn rack(&mut self) {
        for side in [-1., 1.] {
            let x = side * 6.;
            for z in [-0.71, 0.71] {
                self.block(v3(x, 0., z), [0.39, 5.12, 0.135], STEEL);
                self.block(v3(x, 0., z * 1.21), [0.24, 4.29, 0.038], FRAME);
                for y in [-4.49, 4.49] {
                    self.block(v3(x, y, z * 1.54), [0.39, 0.074, 0.035], BEACON);
                }
            }
            for y in [-4.49, 4.49] {
                self.block(v3(x, y, 0.), [0.62, 0.54, 1.06], PAINT);
            }
            for i in -3..=3 {
                let y = f64::from(i) * 1.23;
                let along = (Y + Z * if i % 2 == 0 { 1. } else { -1. }).unit();
                add_dyn_box(
                    &mut self.mesh,
                    v3(x, y, 0.),
                    X,
                    along,
                    X.cross(along),
                    [0.24, 0.86, 0.09],
                    FRAME,
                );
                if self.fine {
                    for sign in [-1., 1.] {
                        self.block(v3(x, y, 0.93 * sign), [0.28, 0.052, 0.04], STEEL);
                    }
                }
            }
            for y in [-2., 2.] {
                self.block(v3(x - 0.45 * side, y, 0.), [0.37, 0.39, 1.03], FRAME);
                self.block(v3(x - 0.89 * side, y, 0.), [0.19, 0.27, 0.86], PAINT);
                self.block(v3(x - 0.89 * side, y, 0.9), [0.16, 0.08, 0.045], BEACON);
            }
            self.block(v3(0., -5.72, 0.67 * side), [6.49, 0.42, 0.12], FRAME);
            self.block(v3(0., -5.72 + side * 0.51, 0.), [6.53, 0.095, 0.9], STEEL);
            for i in -5..=5 {
                let k = f64::from(i);
                self.block(
                    v3(k, -5.72, 0.83 * side),
                    [0.445, 0.34, 0.069],
                    if i % 3 == 0 { PAINT } else { STEEL },
                );
                if self.fine {
                    self.block(v3(k, -5.72, 0.92 * side), [0.31, 0.21, 0.03], FRAME);
                    self.block(
                        v3(k, -5.72, 0.96 * side),
                        [0.19, 0.036, 0.017],
                        if i % 3 == 0 { BEACON } else { STEEL },
                    );
                }
            }
        }
    }
    // Cutter flight deck, rotary feed tube and wide capture skirt. The
    // outriggers are spaced at 120 degrees around the local working axis.
    fn cutter(&mut self) {
        self.lathe(
            V3::ZERO,
            1.,
            &[
                (-1.37, 0., FRAME),
                (-1.37, 0.73, FRAME),
                (-1.25, 0.85, STEEL),
                (-0.94, 0.85, FRAME),
                (-0.86, 1.69, STEEL),
                (-0.34, 1.69, PAINT),
                (-0.29, 1.37, FRAME),
                (0.44, 1.37, FRAME),
                (0.57, 0.69, STEEL),
                (3.9, 0.69, STEEL),
                (4.1, 1.34, FRAME),
                (5.1, 1.35, PAINT),
                (5.16, 1.16, STEEL),
                (6.46, 2.4, RUBBER),
                (6.59, 2.4, STEEL),
                (6.59, 2.24, FRAME),
                (5.66, 1.24, FRAME),
            ],
        );
        for k in 0..3 {
            let (sn, cs) = (f64::from(k) * std::f64::consts::TAU / 3.).sin_cos();
            let x = X * cs + Y * sn;
            let y = Z.cross(x);
            let leg = (Z * 5.9 + x * 2.46).unit();
            let cross = y.cross(leg);
            add_dyn_box(
                &mut self.mesh,
                x * 1.83 - Z * 0.28,
                x,
                y,
                Z,
                [0.82, 0.44, 0.51],
                FRAME,
            );
            add_dyn_box(
                &mut self.mesh,
                x * 2.19 - Z * 0.37,
                x,
                y,
                Z,
                [0.37, 0.47, 0.53],
                PAINT,
            );
            add_dyn_box(
                &mut self.mesh,
                x * 2.18 - Z * 0.92,
                x,
                y,
                Z,
                [0.23, 0.06, 0.03],
                BEACON,
            );
            add_dyn_box(
                &mut self.mesh,
                x * 2.16 + leg * 3.04,
                cross,
                y,
                leg,
                [0.16, 0.15, 3.25],
                STEEL,
            );
            add_dyn_box(
                &mut self.mesh,
                x * 2.16 + leg * 1.22,
                cross,
                y,
                leg,
                [0.27, 0.22, 1.26],
                FRAME,
            );
            add_dyn_box(
                &mut self.mesh,
                x * 4.58 + Z * 6.36,
                x,
                y,
                Z,
                [0.35, 0.38, 0.69],
                PAINT,
            );
            add_dyn_box(
                &mut self.mesh,
                x * 4.58 + Z * 7.,
                x,
                y,
                Z,
                [0.52, 0.55, 0.18],
                FRAME,
            );
            if self.fine {
                for side in [-1., 1.] {
                    add_dyn_box(
                        &mut self.mesh,
                        x * 2.16 + leg * 1.37 + y * (0.27 * side),
                        cross,
                        y,
                        leg,
                        [0.07, 0.06, 1.47],
                        STEEL,
                    );
                }
                for j in 0..5 {
                    add_dyn_box(
                        &mut self.mesh,
                        x * 2.16 + leg * (0.54 + 0.38 * f64::from(j)),
                        cross,
                        y,
                        leg,
                        [0.29, 0.27, 0.059],
                        PAINT,
                    );
                }
                add_dyn_box(
                    &mut self.mesh,
                    x * 2.91 + leg * 1.55,
                    cross,
                    y,
                    leg,
                    [0.24, 0.27, 0.16],
                    FRAME,
                );
                add_dyn_box(
                    &mut self.mesh,
                    x * 2.91 + leg * 1.72,
                    cross,
                    y,
                    leg,
                    [0.176, 0.19, 0.019],
                    LAMP,
                );
                add_dyn_box(
                    &mut self.mesh,
                    x * 2.53 + leg * 1.54,
                    x,
                    y,
                    Z,
                    [0.43, 0.10, 0.1],
                    FRAME,
                );
            }
        }
        if self.fine {
            for j in 0..4 {
                self.lathe(
                    Z * (0.87 + 0.8 * f64::from(j)),
                    1.,
                    &[
                        (0., 0.69, FRAME),
                        (0.03, 0.83, STEEL),
                        (0.19, 0.83, FRAME),
                        (0.22, 0.69, STEEL),
                    ],
                );
            }
        }
    }

    fn crew(&mut self) {
        // Removable pressure bulkhead and the central docking collar.
        self.lathe(
            v3(0., -0.08, -2.32),
            0.62,
            &[
                (-0.04, 0., FRAME),
                (-0.04, 0.6, FRAME),
                (-0.16, 0.62, RUBBER),
                (-0.16, 0.81, STEEL),
                (-0.11, 0.86, FRAME),
                (0.05, 1., FRAME),
            ],
        );
        if self.fine {
            for j in 0..8 {
                let (a, b) = (f64::from(j) * std::f64::consts::FRAC_PI_4).sin_cos();
                self.block(
                    v3(a * 0.45, b * 0.45 - 0.08, -2.49),
                    [0.047, 0.047, 0.021],
                    if j % 2 == 0 { PAINT } else { FRAME },
                );
            }
            self.block(v3(0., -0.09, -2.38), [0.28, 0.038, 0.034], STEEL);
        }
        self.shell(
            0.,
            &[
                [-2.32, -0.08, 0.68, 0.68],
                [-1.74, 0., 1.04, 1.01],
                [-0.481, -0.13, 1.025, 0.86],
                [-0.21, -0.453, 0.967, 0.53],
                [1.62, -0.483, 0.796, 0.49],
                [2.46, -0.53, 0.53, 0.33],
            ],
            TILE,
        );
        self.cabin();
        self.block(v3(0., -0.45, 2.47), [0.34, 0.11, 0.035], FRAME);
        self.block(v3(0., -0.45, 2.51), [0.23, 0.035, 0.015], LAMP);
        for s in [-1., 1.] {
            let x = s * 1.86;
            self.block(v3(s * 1.33, -0.22, -0.48), [0.54, 0.32, 1.04], FRAME);
            self.shell(
                x,
                &[
                    [-2.27, -0.09, 0.53, 0.62],
                    [-1.18, -0.06, 0.64, 0.81],
                    [0.52, -0.11, 0.52, 0.63],
                    [1.17, -0.18, 0.33, 0.36],
                ],
                FRAME,
            );
            self.shell(
                x,
                &[
                    [-1.82, 0., 0.61, 0.71],
                    [-1.31, 0., 0.67, 0.79],
                    [-1.11, 0., 0.66, 0.79],
                ],
                PAINT,
            );
            self.shell(
                x,
                &[
                    [-1.07, 0., 0.67, 0.78],
                    [0.31, 0., 0.56, 0.61],
                    [0.63, -0.04, 0.51, 0.56],
                ],
                TILE,
            );
            self.block(v3(s * 0.48, -0.43, 2.456), [0.096, 0.17, 0.019], FRAME);
            self.block(v3(s * 0.48, -0.43, 2.479), [0.044, 0.062, 0.009], PAINT);
            self.engines(x, -0.09, -2.41, 0.56);
            self.block(v3(x, -0.11, 1.19), [0.2, 0.05, 0.04], LAMP);
            self.block(v3(s * 0.99, -0.36, 0.62), [0.11, 0.14, 1.18], PAINT);
            self.block(v3(s * 1.32, -0.5, 1.24), [0.16, 0.15, 0.96], STEEL);
            if !self.fine { continue; }
            self.lathe(
                v3(s * 1.32, -0.5, 2.18),
                0.12,
                &[
                    (0., 1., FRAME),
                    (4., 1., FRAME),
                    (4., 0.57, STEEL),
                    (3.6, 0.57, RUBBER),
                    (3.6, 0., RUBBER),
                ],
            );
            // Flush thermal slots follow the changing nacelle taper.
            for j in 0..7 {
                let z = -0.952 + f64::from(j) * 0.139;
                let upper = |d:f64, w:f64| v3(x+w,0.787-(d+1.07)*(0.17/1.38),d);
                let flank = |d:f64, h:f64| v3(x+s*(0.678-(d+1.07)*(0.11/1.38)),h,d);
                for (f,normal,w) in [(&upper as &dyn Fn(f64,f64)->V3,Y,0.261),(&flank,X*s,0.232)] {
                    let a=z-0.042;
                    let b=z+0.042;
                    add_dyn_quad(&mut self.mesh,f(a,-w),f(a,w),f(b,w),f(b,-w),normal,RUBBER);
                }
            }
            self.strut(v3(x+s*0.39,0.41,-2.04),v3(x+s*0.48,0.65,-1.25),0.032,0.032,STEEL);
            self.strut(v3(x+s*0.48,0.65,-1.25),v3(x+s*0.403,0.53,0.28),0.032,0.032,STEEL);
            self.valve(v3(x,-0.267,1.207),Z,X,0.076,5);
            self.valve(v3(x,-0.683,0.317),-Y,X,0.091,2);
            self.valve(v3(x+s*0.609,0.026,0.129),X*s,Z,0.096,usize::from(s>0.));
            self.block(v3(x, 0.48, 0.46), [0.19, 0.13, 0.19], FRAME);
            for k in [-1., 1.] {
                self.valve(v3(x+0.091*k,0.639,0.46),Y,X,0.067,3);
            }
            self.block(v3(s * 0.49, 1.35, -0.94), [0.024, 0.39, 0.024], STEEL);
            self.block(v3(s * 0.49, 1.74, -0.94), [0.033, 0.035, 0.033], BEACON);
        }
    }
    // A strut follows the line between its two mounting pins.
    fn strut(&mut self, a: V3, b: V3, w: f64, h: f64, skin: Skin) {
        let axis = (b - a).unit();
        let side = axis.cross(if axis.y.abs() < 0.92 { Y } else { Z }).unit();
        let up = axis.cross(side);
        // Both ends terminate inside the fittings.
        for sign in [-1.,1.] {
            let u = side*(w*sign);
            let v = up*(h*sign);
            add_dyn_quad(&mut self.mesh,a+u-v,a+u+v,b+u+v,b+u-v,side*sign,skin);
            add_dyn_quad(&mut self.mesh,a+v+u,a+v-u,b+v-u,b+v+u,up*sign,skin);
        }
    }
    // The top of the restraint is 0.94 m above the seat pan. A helmet and
    // two shoulders give the glazing, rails and manipulator heads a scale.
    fn pilot(&mut self) {
        let suit: Skin = ([0.66,0.159,0.032],[0.,0.,0.,8.]);
        let rim: Skin = ([0.8,0.77,0.62],[0.,0.,0.,8.]);
        let display: Skin = ([0.12,0.71,0.86],[0.,0.35,1.15,0.]);
        self.block(v3(0.,0.36,0.08),[0.33,0.57,0.11],RUBBER);
        self.block(v3(0.,0.13,0.33),[0.21,0.33,0.16],suit);
        self.block(v3(0.,0.446,0.35),[0.172,0.058,0.15],FRAME);
        // Helmet, turned visor with a pale pressure seal, and comms ear cups.
        self.lathe(v3(0.,0.666,0.364),0.209,&[
            (-0.87,0.45,rim),(-0.39,0.95,rim),(0.29,1.,rim),
            (0.51,0.92,FRAME),(0.56,0.84,rim),(0.81,0.69,GLASS),(0.96,0.,GLASS),
        ]);
        for s in [-1.,1.] {
            self.block(v3(s*0.207,0.66,0.35),[0.027,0.086,0.082],FRAME);
            self.strut(v3(s*0.145,0.43,0.49),v3(s*0.068,0.058,0.531),0.036,0.018,FRAME);
            self.strut(v3(s*0.229,0.354,0.35),v3(s*0.306,0.044,0.492),0.086,0.078,suit);
            self.strut(v3(s*0.305,0.044,0.492),v3(s*0.305,0.213,0.771),0.071,0.068,rim);
            self.block(v3(s*0.305,0.213,0.789),[0.068,0.065,0.081],RUBBER);
            self.strut(v3(s*0.45,0.16,0.74),v3(s*0.32,0.31,1.13),0.084,0.041,FRAME);
            self.block(v3(s*0.443,0.207,0.81),[0.048,0.016,0.058],display);
        }
        self.block(v3(0.,0.196,1.24),[0.41,0.084,0.142],FRAME);
        self.block(v3(0.,0.278,1.20),[0.159,0.012,0.061],STEEL);
    }
    fn cabin(&mut self) {
        self.shell(0., &[
            [-1.66,0.36,0.74,0.58],[-1.04,0.51,0.87,0.65],[-0.24,0.48,0.919,0.731],
        ],FRAME);
        self.shell(0., &[[-1.39,0.91,0.594,0.194],[-0.33,1.05,0.617,0.207],
            [0.566,1.161,0.483,0.085]],TILE);
        if self.fine {
            self.pilot();
            // Dark footwell above the lower hull. The instrument binnacle seals
            // the front, with a shoulder-height panel under each side window.
            add_dyn_quad(&mut self.mesh,v3(-0.863,0.096,-0.276),v3(-0.597,-0.012,1.991),
                v3(0.597,-0.012,1.991),v3(0.863,0.096,-0.276),Y,RUBBER);
            self.block(v3(0.,0.063,1.528),[0.51,0.131,0.267],FRAME);
            for s in [-1.,1.] {
                self.strut(v3(s*0.706,0.144,-0.145),v3(s*0.585,0.113,1.523),0.092,0.106,FRAME);
            }
        }
        for s in [-1.,1.] {
            let ribs = canopy(s);
            for (k, rib) in ribs.iter().enumerate() {
                if (k == 2 || k==0) && !self.fine { continue; }
                for segment in rib.windows(2).take(if k==0 || k==3 {3} else {2}) {
                    self.strut(segment[0],segment[1],0.037,0.036,FRAME);
                }
            }
            for pair in ribs.windows(2) {
                for i in 0..3 {
                    if i==1 && !self.fine {continue;}
                    let w = [0.066,0.029,0.042][i];
                    self.strut(pair[0][i],pair[1][i],w,w,if i==0 { STEEL } else { FRAME });
                }
            }
            if self.fine {
                self.strut(v3(s*0.82,0.044,0.46),v3(s*0.63,0.002,1.62),0.034,0.058,PAINT);
                self.block(v3(s*0.792,0.144,0.542),[0.089,0.058,0.09],STEEL);
            }
        }
        if !self.fine {return;}
        let ribs = canopy(1.);
        for pair in ribs.windows(2) {
            self.strut(pair[0][3],pair[1][3],0.022,0.025,STEEL);
        }
    }
    fn drone(&mut self, heavy: bool) {
        let scale = if heavy { 1.65 } else { 1. };
        self.shell(
            0.,
            &[
                [-1.59, 0., 0.32, 0.36],
                [-0.48, 0., 0.56, 0.59],
                [1.26, 0., 0.36, 0.4],
                [1.65, 0., 0.26, 0.29],
            ],
            FRAME,
        );
        self.shell(
            0.,
            &[
                [-1.14, 0.35, 0.33, 0.15],
                [-0.4, 0.43, 0.48, 0.23],
                [0.68, 0.37, 0.38, 0.13],
                [1.38, 0.32, 0.21, 0.08],
            ],
            PAINT,
        );
        self.lathe(
            Z * 1.63,
            0.25,
            &[
                (0., 1., FRAME),
                (0.71, 1., STEEL),
                (0.71, 0.79, FRAME),
                (0.62, 0.79, RUBBER),
                (0.62, 0., BEACON),
            ],
        );
        for side in [-1., 1.] {
            let x = side * 1.39;
            self.block(v3(side * 0.85, 0., -0.48), [0.48, 0.12, 0.54], STEEL);
            self.block(v3(side * 0.84, 0., -0.22), [0.47, 0.17, 0.065], FRAME);
            let width = if heavy { 0.57 } else { 0.31 };
            let nose = if heavy { 1.49 } else { 0.42 };
            self.shell(
                x,
                &[
                    [-1.35, 0., width, 0.41],
                    [-0.64, 0., width * 1.09, 0.54],
                    [nose, 0., width * 0.88, 0.35],
                ],
                FRAME,
            );
            self.engines(x, 0., -1.47, 0.39);
            self.block(v3(x, 0., nose), [0.73 * width, 0.052, 0.028], BEACON);
            self.block(v3(x, -0.32, nose), [0.087, 0.09, 0.59], STEEL);
            if self.fine {
                // Suspension links span the open gap between reactor and drives.
                for h in [-1.,1.] {
                    self.strut(v3(side*0.31,h*0.32,-0.91),v3(x,h*0.255,0.04),0.035,0.033,STEEL);
                    self.strut(v3(side*0.32,h*0.26,0.62),v3(x,h*0.255,-0.59),0.035,0.033,STEEL);
                }
                self.strut(v3(x+side*(width-0.067),0.017,nose),v3(x+side*0.123,-0.346,nose+0.412),
                    0.028,0.035,STEEL);
                // Telescoping barrel jackets and recessed muzzle.
                let barrel = v3(x, -0.32, nose + 0.59);
                self.lathe(
                    barrel,
                    0.093,
                    &[
                        (0., 1., FRAME),
                        (0.8, 1., FRAME),
                        (0.9, 0.67, STEEL),
                        (2.7, 0.67, FRAME),
                        (2.7, 0.39, STEEL),
                        (2.5, 0.39, RUBBER),
                        (2.5, 0., RUBBER),
                    ],
                );
                self.block(v3(side * 0.128, 0.627, -0.26), [0.04, 0.052, 0.29], FRAME);
            }
            if heavy {
                self.shell(
                    x,
                    &[
                        [-0.69, 0.78, 0.43, 0.19],
                        [-0.29, 0.79, 0.47, 0.22],
                        [0.34, 0.79, 0.47, 0.22],
                        [0.54, 0.78, 0.43, 0.19],
                    ],
                    FRAME,
                );
                if self.fine {
                    for i in -2..=2 {
                        let c=v3(x,1.015,0.12*f64::from(i));
                        add_dyn_quad(&mut self.mesh,c-X*0.31-Z*0.032,c-X*0.31+Z*0.032,
                            c+X*0.31+Z*0.032,c+X*0.31-Z*0.032,Y,STEEL);
                    }
                }
                for sign in [-1., 1.] {
                    self.shell(
                        x,
                        &[
                            [-1.26, sign * 0.52, 0.49, 0.28],
                            [-0.55, sign * 0.51, 0.62, 0.44],
                            [0.73, sign * 0.51, 0.61, 0.42],
                            [1.32, sign * 0.45, 0.48, 0.28],
                        ],
                        if sign > 0. { FRAME } else { STEEL },
                    );
                    if sign>0. {
                        self.shell(x,&[
                            [-0.64,0.51,0.629,0.459],[-0.31,0.51,0.629,0.459],
                            [-0.24,0.51,0.615,0.443],
                        ],PAINT);
                    }
                    // Recess the forward sensor block behind an impact hoop.
                    self.block(v3(x, sign * 0.53, 1.32), [0.39, 0.143, 0.033], FRAME);
                    self.strut(v3(x+side*0.477,sign*0.47,1.135),
                        v3(x+side*0.507,sign*0.47,1.566),0.045,0.043,STEEL);
                    self.strut(v3(x+side*0.506,sign*0.47,1.566),
                        v3(x+side*0.506,0.,1.584),0.045,0.043,STEEL);
                    if self.fine {
                        for k in -1..=1 {
                            let c=v3(x+f64::from(k)*0.236, sign*0.53,1.345);
                            self.lathe(c,0.092,&[(0.,1.,STEEL),(0.48,1.,STEEL),(0.48,0.79,FRAME),
                                (0.34,0.79,RUBBER),(0.34,0.,if k==0 && sign>0. {BEACON} else {GLASS})]);
                        }
                    }
                }
            } else {
                self.shell(
                    x,
                    &[
                        [-1.53, 0.51, 0.074, 0.62],
                        [-0.75, 0.38, 0.11, 0.52],
                        [0.18, 0.32, 0.076, 0.12],
                    ],
                    PAINT,
                );
            }
            if self.fine {
                for j in 0..7 {
                    let t = f64::from(j);
                    let c = if heavy {
                        v3(x + side * 0.61, 0.52, -0.47 + t * 0.16)
                    } else {
                        v3(x + side * 0.102, 0.68 - t * 0.016, -1.41 + t * 0.133)
                    };
                    self.block(c, [0.024, 0.17, 0.043], FRAME);
                }
                self.block(v3(side * 0.24, 0., 1.46), [0.032, 0.04, 0.72], STEEL);
                self.block(v3(x, 0.06, -1.4), [0.12, 0.38, 0.046], BEACON);
            }
        }
        for v in &mut self.mesh.vertices {
            v.pos = v.pos.map(|a| a * scale);
        }
    }
}
// Four transverse frames, from the pressure bulkhead to the foredeck.
// Each runs from the sill through the shoulder to the centre roof beam.
fn canopy(s: f64) -> [[V3;4];4] {
    [
        [v3(s*0.88,0.13,-0.28),v3(s*0.877,0.837,-0.28),v3(s*0.59,1.191,-0.28),v3(0.,1.191,-0.28)],
        [v3(s*0.829,0.11,0.676),v3(s*0.795,0.83,0.547),v3(s*0.471,1.16,0.526),v3(0.,1.16,0.526)],
        [v3(s*0.722,0.061,1.506),v3(s*0.651,0.577,1.348),v3(s*0.359,0.863,1.24),v3(0.,0.863,1.24)],
        [v3(s*0.59,-0.139,2.111),v3(s*0.526,0.019,2.165),v3(s*0.323,0.097,2.226),v3(0.,0.097,2.226)],
    ]
}

// Only the outside face reflects. Drawing after the sky avoids dark panels
// wherever the far window has a clear line of sight to space.
pub(super) fn glazing(m: &mut Body, pod: &SpacePod, eye: V3) {
    for s in [-1.,1.] {
        let ribs = canopy(s).map(|rib| rib.map(|p| pod.pos+pod.att.rotate(p)));
        for pair in ribs.windows(2) {
            for i in 0..3 {
                let [a,b,c,d] = [pair[0][i],pair[0][i+1],pair[1][i+1],pair[1][i]];
                let n = (c-a).cross(d-b).unit()*s;
                if (eye-a).dot(n)>0. {
                    add_dyn_quad(m,a,b,c,d,n,GLASS);
                }
            }
        }
        let p = ribs[3];
        for i in 0..3 {
            let (a,b) = (p[i],p[i+1]);
            let c = pod.pos+pod.att.rotate(v3(0.,-0.246,2.211));
            if (eye-a).dot(pod.att.forward())>0. {
                add_dyn_quad(m,a,b,c,c,pod.att.forward(),GLASS);
            }
        }
    }
}

pub(super) struct Craft {
    pub kind: usize,
    pub pos: V3,
    pub att: Quat,
    pub paint: [f32; 3],
    pub flash: f32,
    pub jets: [f32;6],
}
impl Craft {
    pub fn draw(&self, m: &mut Body, eye: V3, high: bool) {
        let close = (self.pos - eye).length_sq();
        let fine = (high && close < 100. * 100.) || (self.kind == 0 && close < 34. * 34.);
        let src = template(self.kind, fine);
        let axes = [self.att.right(), self.att.up(), self.att.forward()].map(V3::to_f32);
        let rotate = |[a, b, c]: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|i| a * axes[0][i] + b * axes[1][i] + c * axes[2][i])
        };
        let offset = m.vertices.len() as u32;
        let centre = self.pos.to_f32();
        let hot = self.paint[0] > self.paint[2] && matches!(self.kind, 1 | 2);
        let light = if self.kind == 5 {
            self.paint
        } else if hot {
            [1., 0.054, 0.009]
        } else {
            [0.07, 0.69, 1.]
        };
        m.vertices.extend(src.vertices.iter().map(|p| {
            let local = rotate(p.pos);
            let mut tag = p.pbr[3];
            let mut color = p.color;
            let mut pbr = p.pbr;
            if tag == -1. {
                color = if self.kind == 5 {
                    [0.56, 0.18, 0.022]
                } else {
                    self.paint
                };
                tag = 8.;
            }
            if tag == -2. {
                color = light;
                pbr = [0., 0.24, 4., 0.];
            }
            if tag <= -3. {
                let valve = (-tag-3.) as usize;
                let thrust = self.jets[valve].clamp(0.,1.);
                color = if hot {
                    [1., 0.31, 0.044]
                } else {
                    [0.23, 0.71, 1.]
                };
                // Thermal output only. A reflected headlamp must not turn a
                // coasting discharge ring cyan.
                pbr = [0., 0.23, 0.005 + 8. * thrust, -5.];
            }
            if tag > 6.5 {
                // Pack contact occlusion into the unused fraction of the material tag.
                pbr = [p.pos[0], p.pos[1], p.pos[2], tag + 0.375*p.pbr[0]];
                if self.flash > 0.05 {
                    color = [0.69, 0.19, 0.042];
                    pbr = [0.32, 0.36, self.flash * 1.6, 0.];
                }
            }
            PropVertex {
                pos: std::array::from_fn(|i| centre[i] + local[i]),
                normal: rotate(p.normal),
                color,
                pbr,
            }
        }));
        m.indices.extend(src.indices.iter().map(|i| i + offset));
    }
}

// Bake short-range occlusion once per cached template. Sample the actual
// assembled surfaces, so the cargo cassette shadows its rails only when fitted.
// The grid is discarded before the first frame and never follows a moving ship.
fn bake_contacts(body: &mut Body) {
    const N: usize = 52;
    let mut occupied = vec![false;N*N*N];
    let extent=body.vertices.iter().flat_map(|v|v.pos).map(f32::abs).fold(0.,f32::max);
    let scale=(N/2-3) as f64 / f64::from(extent);
    let index=|p:V3| {
        let cell=|k:f64| (k+N as f64*0.5).clamp(0.,(N-1) as f64) as usize;
        cell(p.x)+N*(cell(p.y)+N*cell(p.z))
    };
    let vector=|[x,y,z]:[f32;3]| v3(f64::from(x),f64::from(y),f64::from(z));
    for tri in body.indices.as_chunks::<3>().0 {
        let [a,b,c]=tri.map(|i|vector(body.vertices[i as usize].pos)*scale);
        let rows=(a-b).length().max((a-c).length()).ceil().max(1.) as usize;
        for i in 0..=rows {
            let t=i as f64/rows as f64;
            let (p,q)=(a.lerp(b,t),a.lerp(c,t));
            let cols=(p-q).length().ceil().max(1.) as usize;
            for j in 0..=cols {
                occupied[index(p.lerp(q,j as f64/cols as f64))]=true;
            }
        }
    }
    let directions=[X,-X,Y,-Y,Z,-Z,
        v3(1.,1.,1.),v3(-1.,1.,1.),v3(1.,-1.,1.),v3(-1.,-1.,1.),
        v3(1.,1.,-1.),v3(-1.,1.,-1.),v3(1.,-1.,-1.),v3(-1.,-1.,-1.)].map(V3::unit);
    for vertex in &mut body.vertices {
        let tag=vertex.pbr[3];
        if tag < 6.5 && tag != -1. { continue; }
        let n=vector(vertex.normal);
        let p=vector(vertex.pos)*scale+n*0.79;
        let mut total=0.;
        let mut blocked=0.;
        for d in directions {
            let cosine=n.dot(d);
            if cosine<0.08 {continue;}
            total+=cosine;
            for (step,weight) in [(1.,1.),(1.91,0.84),(2.94,0.62),(4.15,0.43),(5.6,0.21)] {
                if occupied[index(p+d*step)] {blocked+=cosine*weight;break;}
            }
        }
        vertex.pbr[0]=(blocked/total) as f32;
    }
}

fn template(kind: usize, fine: bool) -> &'static Body {
    static HULLS: [OnceLock<Body>; 16] = [const { OnceLock::new() }; 16];
    HULLS[2 * kind + usize::from(fine)].get_or_init(|| {
        let mut yard = Yard {
            mesh: Body::default(),
            fine,
        };
        if kind == 7 {
            yard.cassette();
        } else if kind == 6 {
            yard.cutter();
        } else if kind == 5 {
            yard.rack();
        } else if kind >= 3 {
            yard.shuttle(kind == 4);
        } else if kind == 0 {
            yard.crew();
        } else {
            yard.drone(kind == 2);
        }
        if kind<=4 { bake_contacts(&mut yard.mesh); }
        yard.mesh
    })
}

#[test]
fn fleet_mesh_budget_and_normals() {
    for kind in 0..8 {
        for fine in [false, true] {
            let hull = template(kind, fine);
            let triangles = hull.indices.len() / 3;
            assert!(triangles < if fine { 3000 } else { 1200 }, "kind {kind}, fine {fine}: {triangles}");
            for v in &hull.vertices {
                if v.pbr[3]>6.5 || v.pbr[3]==-1. {
                    assert!((0.0..=1.0).contains(&v.pbr[0]));
                }
                assert!((v.normal.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 0.001);
            }
        }
    }
}

#[test]
fn pressure_glass_faces_the_observer_through_a_roll() {
    for att in [Quat::IDENTITY, Quat::look(X, -Z)] {
        let pod=SpacePod {pos:v3(11.,-3.,4.),att,jets:[0.;6],color:[1.;3],shield_flash:0.};
        for axis in [X,-X,Y,Z] {
            let eye=pod.pos+att.rotate(axis)*8.;
            let mut m=Body::default();
            glazing(&mut m,&pod,eye);
            assert!(!m.vertices.is_empty());
            for v in m.vertices {
                let [x,y,z]=v.normal.map(f64::from);
                let [a,b,c]=v.pos.map(f64::from);
                assert!((eye-v3(a,b,c)).dot(v3(x,y,z)) > -0.00001);
            }
        }
    }
}

#[test]
fn reaction_ports_follow_only_their_own_valve() {
    for kind in [0,3,4] {
        for axis in 0..6 {
            let mut jets=[0.;6];
            jets[axis]=1.;
            let craft=Craft {kind,pos:V3::ZERO,att:Quat::IDENTITY,paint:[0.5;3],flash:0.,jets};
            let mut m=Body::default();
            craft.draw(&mut m,X*10.,true);
            let mut lit=false;
            for (v,src) in m.vertices.iter().zip(&template(kind,true).vertices) {
                if src.pbr[3] <= -3. {
                    let open=src.pbr[3]==jet(axis).1[3];
                    assert_eq!(v.pbr[2]>1.,open);
                    lit|=open;
                }
            }
            assert!(lit);
        }
    }
}
