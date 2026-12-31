//! Stage Seven. A short two-door shell over the live rally suspension.
//! The front of the car is +Z. Each assembly shares the same sill and scuttle.
use super::*;

const PAINT: Ink = own(1., Stuff::StagePanel);
const COBALT: Ink = ink([0.009, 0.053, 0.199], Stuff::StagePanel);
const VERMILION: Ink = ink([0.87, 0.082, 0.019], Stuff::StagePanel);
const VOID: Ink = ink([0.006, 0.008, 0.011], Stuff::Dull);
const CHASSIS: [f32; 3] = [0., 0.63, 0.];
const AXLES: [f32; 2] = [-1.34, 1.20];

fn nose(x: f32, y: f32, d: f32) -> [f32; 3] {
    [x, y, 1.995 - 0.061 * x * x - 0.39 * (x.abs() - 0.58).max(0.).powi(2) + d]
}
// Match the centre stripe and the outer bonnet station. The thin
// red pinstripe ends on the chord between these two vertices.
fn brow(i: usize) -> [f32; 3] {
    let u = [-1., -0.74, -0.42, 0., 0.42, 0.74, 1.][i];
    nose(u * 0.769, LIP[8].0, LIP[8].1)
}
const LIP: [(f32, f32); 9] = [
    (0.198, -0.035),
    (0.228, 0.011),
    (0.252, 0.022),
    (0.296, -0.024),
    (0.482, -0.021),
    (0.528, -0.018),
    (0.668, -0.024),
    (0.726, -0.008),
    (0.761, -0.026),
];
fn back(x: f32, y: f32, d: f32) -> [f32; 3] {
    // Draw the ends in above the diffuser and roll the light clusters
    // away from the centre. Keep the plate pocket flat.
    let curl = ((x.abs() - 0.49) / 0.275).clamp(0., 1.);
    let lift = ((0.42 - y)/0.19).clamp(0., 1.) * curl;
    [x - x.signum()*0.042*lift, y + 0.049*lift, -1.963 + 0.031*x*x + 0.063*curl*curl - d]
}
const FASCIA: [(f32, f32); 11] = [
    (0.216, -0.111),
    (0.298, 0.009),
    (0.366, 0.047),
    (0.478, 0.052),
    (0.524, 0.008),
    (0.676, 0.004),
    (0.702, -0.049),
    (0.864, -0.049),
    (0.891, 0.015),
    (0.953, 0.012),
    (0.974, -0.014),
];

fn width(z: f32) -> f32 {
    let taper = if z < 0. { 0.056 } else { 0.10 };
    0.826 - taper * ((z.abs() - 1.5).max(0.) / 0.5).powi(2)
}
// Roll the wing into the bonnet, then carry the same edge across the grille.
fn shoulder(h: f32, z: f32, j: u32) -> [f32; 3] {
    let (inset, drop) = [(0., 0.057), (0.009, 0.025), (0.027, 0.006), (0.061, 0.)][j as usize];
    let sweep = if z > 1.96 { 0.088 - 0.024 * inset / 0.061 }
        else if z < -1.95 { -0.109 + 0.024 * inset / 0.061 } else { 0. };
    [h * (width(z - sweep) - inset), waist(z) - drop, z - sweep]
}
fn waist(z: f32) -> f32 {
    0.926 - 0.034 * z - 0.102 * (z - 1.26).max(0.)
}
fn crown(z: f32) -> f32 {
    1.412 - 0.12 * (z + 0.34).powi(2)
}
fn roof(u: f32, t: f32) -> [f32;3] {
    let z = -0.92 + 1.16*t;
    [u*0.612, crown(z) - 0.046*u.powi(4), z]
}
fn screen(u: f32, t: f32, front: bool) -> [f32; 3] {
    let (base, top) = if front { (0.83, 0.178) } else { (-1.408, -0.853) };
    let z = base + (top - base) * t;
    let w = 0.756 - 0.166 * t;
    let bend = (1. - u * u) * (0.076 - 0.05 * t + 0.075 * t * (1. - t));
    [u * w, waist(base) + (crown(top) - 0.047 - waist(base)) * t, z + if front { bend } else { -bend }]
}
fn window(h: f32, u: f32, t: f32) -> [f32; 3] {
    let a = screen(h, t, false);
    let b = screen(h, t, true);
    let mut p: [f32; 3] = core::array::from_fn(|i| a[i] + (b[i] - a[i]) * u);
    p[0] += h * ((0.078 + 0.32 * u * (1. - u)) * t * (1. - t) + 0.048 * u * (1. - u));
    p
}

/// Carry the inside trim all the way to the curved lower glass edge.
pub(super) fn window_sill(h: f32, z: f32) -> [f32;3] {
    let a = screen(h,0.,false)[2];
    let b = screen(h,0.,true)[2];
    window(h,(z-a)/(b-a),0.)
}

pub fn glass() -> Solid {
    let mut s = Solid::default();
    // Fixed glass has no moving joint. Carry the sheet coordinates in
    // its unused pivot so trim follows the actual curved pane at every angle.
    let mut pane = |columns: u32, kind: f32, surface: &dyn Fn(f32,f32) -> [f32;3]| {
        let first = s.corners.len();
        let uv = |i: u32, j: u32| [i as f32 / columns as f32, j as f32 / 4.];
        s.skin([columns,4], |i,j| {
            let [u,v] = uv(i,j);
            surface(u,v)
        }, CHASSIS, &GLASS);
        for (i,c) in s.corners[first..].iter_mut().enumerate() {
            let stride = columns+1;
            let [u,v] = uv(i as u32 % stride,i as u32 / stride);
            c.pivot = [u,v,kind];
        }
    };
    pane(12,1.,&|u,v| screen(2.*u-1.,v,false));
    pane(12,2.,&|u,v| screen(2.*u-1.,v,true));
    both(|h| pane(9,3.,&|u,v| window(h,u,v)));
    s
}

/// The white shell, rolled roof edges and face of the hatch.
pub fn shell() -> Solid {
    let mut s = Solid::default();
    s.block([-0.615, 0.206, -1.89], [0.615, 0.4, 1.91], &VOID);
    for front in [false, true] {
        let (start, end) = if front { (0.795, 1.973) } else { (-1.37, -1.956) };
        let hood = |u: f32, v: f32| {
            let z = start + (end - start) * v;
            let rise = if front { 0.045 - 0.036 * v * v } else { 0.037 };
            let sweep = if front { 0.064 * u * u * v.powi(4) } else { -0.085 * u * u * v.powi(4) };
            [u * (width(z - sweep) - 0.061), waist(z) + rise * (1. - u * u), z - sweep]
        };
        for (left, right, paint) in
            [(-1., -0.48, PAINT), (-0.48, -0.42, VERMILION), (-0.42, 0.42, COBALT), (0.42, 0.48, VERMILION), (0.48, 1., PAINT)]
        {
            let rows = if front { 4 } else { 2 };
            s.skin([2, rows], |i, j| hood(left + (right - left) * i as f32 / 2., j as f32 / rows as f32), CHASSIS, &paint);
            if front {
                // Carry the full bonnet edge and its paint around the fold.
                // Land on the straight chords of the six-piece brow.
                s.skin([2, 1], |i,j| {
                    let u = left + (right-left) * i as f32 * 0.5;
                    if j == 0 { return hood(u,1.); }
                    let x = u.abs();
                    if !(0.42..0.74).contains(&x) {
                        return nose(u*0.769, LIP[8].0, LIP[8].1);
                    }
                    let (a,b) = if u < 0. { (brow(2),brow(1)) } else { (brow(4),brow(5)) };
                    let t = (x-0.42)/0.32;
                    std::array::from_fn(|axis| a[axis]+(b[axis]-a[axis])*t)
                }, CHASSIS, &paint);
            } else {
                // Fold the boot lid down to meet the recessed panel across its full width.
                s.skin([2, 1], |i,j| {
                    let u = left + (right-left) * i as f32 * 0.5;
                    let x = u * 0.765;
                    if j == 0 { hood(u,1.) } else { back(x, FASCIA[10].0, FASCIA[10].1) }
                }, CHASSIS, &paint);
            }
        }
        // Seal and pillars track the actual edges of the glass.
        both(|h| {
            let post = if front { 0.031 } else { 0.053 };
            let mut foot = screen(h, 0., front);
            foot[1] -= post;
            s.limb(foot, screen(h, 1., front), [post, post * 0.82], &PAINT);
            s.limb(screen(h * 0.938, 0., front), screen(h * 0.938, 1., front), [0.014; 2], &RUBBER);
        });
        // Follow every glass vertex into the rolled roof edge. The
        // centre of the roof is higher than the top of either window.
        s.skin([12,1], |i,j| {
            let u = i as f32/6. - 1.;
            if j == 0 { screen(u,1.,front) } else { roof(u,if front { 1. } else { 0. }) }
        }, CHASSIS, &RUBBER);
    }
    s.skin([12,4], |i,j| roof(i as f32/6. - 1.,j as f32/4.), CHASSIS, &COBALT);
    // The intake narrows into the crown. Sink both side returns
    // through the roof skin and keep the leading lip over the throat.
    let vent = |i: u32, j: u32| {
        let (z,half,rise) = [(-0.53,0.134,-0.008),(-0.31,0.182,0.058),
            (0.078,0.211,0.128),(0.113,0.207,0.108)][j as usize];
        let u = [-1., -0.72, 0.72, 1.][i as usize];
        [u*half,crown(z)+rise-0.024*u*u,z]
    };
    let inside = [0.,1.419,-0.12];
    // Carry the deck colours over the intake, with a sharp crease
    // on each vermilion shoulder and a dark return below it.
    for (i, paint) in [(0,VERMILION),(1,COBALT),(2,VERMILION)] {
        s.skin([1,3], |u,j| vent(i+u,j), CHASSIS, &paint);
    }
    for i in [0,3] {
        s.skin([3,1], |j,k| {
            let [x,y,z] = vent(i,j);
            if k == 0 { [x,y,z] } else { [x*1.09,crown(z)-0.039,z] }
        }, inside, &COBALT);
    }
    let [l,a,b,r] = [0,1,2,3].map(|i| vent(i,3));
    let foot = |[x,_,z]: [f32;3]| [x*1.09,crown(z)-0.039,z];
    s.face(&[foot(l),l,a,b,r,foot(r)], inside, &VOID);
    both(|h| {
        let corner = nose(h * 0.769, LIP[8].0, LIP[8].1);
        for j in 0..3 {
            s.face(&[shoulder(h, 1.973, j), shoulder(h, 1.973, j+1), corner], CHASSIS, &PAINT);
        }
        s.limb(window(h, 0., 1.), window(h, 1., 1.), [0.028; 2], &COBALT);
        s.limb(window(h, 0., 0.), window(h, 1., 0.), [0.024; 2], &RUBBER);
        s.limb(window(h, 0.404, 0.), window(h, 0.298, 1.), [0.038; 2], &RUBBER);
    });
    both(|h| {
        let corner = back(h * 0.765, FASCIA[10].0, FASCIA[10].1);
        for j in 0..3 {
            s.face(&[shoulder(h,-1.956,j), shoulder(h,-1.956,j+1), corner], CHASSIS, &PAINT);
        }
    });
    tail_panel(&mut s, 4, 2, PAINT);
    tail_panel(&mut s, 7, 3, PAINT);
    both(|h| {
        // Three bowed covers per side, with a dark gasket between colours.
        for (a,b,cuts,paint) in [
            (0.214,0.287,1,ink([0.48,0.51,0.55],Stuff::ReverseLens)),
            (0.298,0.637,3,ink([0.43,0.006,0.003],Stuff::StopLens)),
            (0.646,0.749,1,ink([0.84,0.205,0.005],Stuff::AmberLens)),
        ] {
            s.skin([cuts,3], |i,j| {
                let (y,d) = [(0.713,-0.043),(0.723,-0.021),(0.838,-0.021),(0.848,-0.043)][j as usize];
                back(h * (a + (b-a)*i as f32/cuts as f32), y, d)
            },CHASSIS,&paint);
        }
    });
    s
}

// Sample the fascia more closely where it sweeps around each corner.
// The last row follows the five colour panels in the boot stamping.
fn tail_panel(s: &mut Solid, start: usize, rows: u32, paint: Ink) {
    let first = s.corners.len();
    s.skin([10,rows], |i,j| {
        let k = start + j as usize;
        let (y,d) = FASCIA[k];
        let r = (i as i32 - 5).unsigned_abs() as usize;
        let x = if k == 10 { [0.,0.42,0.45,0.48,0.74,1.][r] * 0.765 }
                else { [0.,0.213,0.448,0.59,0.695,0.765][r] };
        back(if i < 5 { -x } else { x }, y, d)
    }, CHASSIS, &paint);
    // Keep reflections continuous past the last facet. At the boot lid
    // the stripes have different spacing from the bumper below.
    for c in &mut s.corners[first..] {
        rear_normal(c.at[0], &mut c.normal);
    }
}

fn rear_normal(x: f32, normal: &mut [i8;4]) {
    let slope = 0.062*x + 2.*0.063*(x.abs()-0.49).max(0.)*x.signum()/(0.275*0.275);
    let y = f32::from(normal[1])/127.;
    let r = 127.*((1.-y*y)/(1.+slope*slope)).sqrt();
    normal[0] = (slope*r) as i8;
    normal[2] = -r as i8;
}

// Fixed fittings share the cabin batch. The powered lenses stay on
// the shell, which carries the driver's brake and reverse signals.
pub(super) fn fittings(s: &mut Solid) {
    tail_panel(s,0,2,RUBBER);
    tail_panel(s,2,2,COBALT);
    tail_panel(s,6,1,VOID);
    both(|h| {
        let reflector = |x,y| back(h*x,y,0.022);
        s.face(&[reflector(0.48,0.55), reflector(0.642,0.55), reflector(0.642,0.577), reflector(0.48,0.577)],
               CHASSIS, &ink([0.25,0.008,0.004],Stuff::StagePanel));
        for pair in [0.226,0.448,0.59,0.695].windows(2) {
            s.face(&[back(h*pair[0],0.411,0.058),back(h*pair[1],0.411,0.058),
                     back(h*pair[1],0.428,0.058),back(h*pair[0],0.428,0.058)], CHASSIS, &VERMILION);
        }
        // Brushed chevron with a low return, repeated on the steering wheel.
        s.limb(back(0.,0.751,-0.026),back(h*0.078,0.803,-0.026),[0.01;2],&STEEL);
    });
    // Enamel competition plate on the rubber mount. Raised marks stay on the
    // plate as the suspension moves. Coordinates on the stamping are millimetres.
    let mut stamp = |points: &[[i16;2]], layer: i16, paint: Ink| {
        let face = points.iter().map(|&[x,y]| [x as f32*0.001,y as f32*0.001,-1.99-0.002*layer as f32]).collect::<Vec<_>>();
        s.face(&face,CHASSIS,&paint);
    };
    stamp(&[[-185,542],[185,542],[185,652],[-185,652]],1,WHITE);
    stamp(&[[-185,637],[185,637],[185,652],[-185,652]],2,COBALT);
    stamp(&[[-158,555],[-112,607],[-54,555]],2,COBALT);
    stamp(&[[-116,555],[-72,625],[-19,555]],3,COBALT);
    stamp(&[[-87,601],[-72,625],[-72,609]],4,WHITE);
    stamp(&[[-72,609],[-72,625],[-54,601]],4,WHITE);
    let type_ink = ink([0.008,0.015,0.042],Stuff::Dull);
    for (a,b,y,t) in [(10,63,553,566),(10,63,613,626),(10,24,566,613),(49,63,566,613),(82,139,613,626)] {
        stamp(&[[a,y],[b,y],[b,t],[a,t]],2,type_ink);
    }
    stamp(&[[95,553],[111,553],[139,613],[123,613]],2,type_ink);
    both(|h| {
        let x = (169.*h) as i16;
        stamp(&[[x-6,590],[x,584],[x+6,590],[x,596]],2,STEEL);
    });
    s.block([-0.194,0.534,-1.99], [0.194,0.66,-1.948], &RUBBER);
    tail_hardware(s);
    // Folded strakes return into the skid pan. The short fabric recovery
    // loop on the right stays well away from the hot metal.
    for x in [-0.183, 0.183] {
        let fin = |side: f32| [[x+side,0.293,-1.968], [x+side,0.178,-1.942],
                              [x+side,0.168,-1.80], [x+side,0.254,-1.67]];
        let (a,b) = (fin(-0.009),fin(0.009));
        s.face(&a, [x,0.22,-1.85], &RUBBER.open(0.48));
        s.face(&b, [x,0.22,-1.85], &RUBBER.open(0.48));
        s.face(&[a[0],b[0],b[1],a[1]], CHASSIS, &RUBBER.open(0.48));
    }
}

// Rolled stainless, slightly down and out. Join the rings across
// the seam so a reflected horizon travels all the way round the tip.
fn tail_hardware(s: &mut Solid) {
    let ring = |x,y,z,r:f32| -> [[f32;3];10] {
        std::array::from_fn(|i| {
            let (a,b) = (i as f32*std::f32::consts::TAU/10.).sin_cos();
            [x+r*a,y+r*b,z-r*(0.19*a+0.12*b)]
        })
    };
    let neck = ring(-0.441,0.246,-1.833,0.049);
    let lip = ring(-0.475,0.222,-2.021,0.061);
    let throat = ring(-0.476,0.221,-2.026,0.054);
    s.band(&neck,&lip,&STEEL.open(0.68));
    s.band(&lip,&throat,&ink([0.70,0.68,0.61],Stuff::Brushed));
    // A tapered soot lining. Keep the hot edge a little lighter and
    // let the far end vanish inside the pan, well behind the lip.
    let end = [-0.452,0.237,-1.888];
    let centre = s.corner(end,[0.,0.,-1.],&VOID,Joint::Fixed);
    for [x,y,z] in throat {
        let normal = super::super::shape::unit([-0.476-x,0.221-y,-0.020]);
        s.corner([x,y,z],normal,&ink([0.033,0.029,0.025],Stuff::Dull),Joint::Fixed);
    }
    for i in 0..10 {
        s.indices.extend([centre,centre+1+i,centre+1+(i+1)%10]);
    }

    // A continuous ribbon returns through the bumper. Widen the
    // opening at the fold and twist the free end away from the pan.
    let path = [
        [0.409,0.328,-1.973],[0.411,0.278,-1.997],[0.409,0.219,-2.042],
        [0.412,0.194,-2.048],[0.421,0.178,-2.030],[0.436,0.174,-1.998],
        [0.449,0.180,-1.968],[0.453,0.201,-1.945],[0.437,0.264,-1.939],
        [0.409,0.326,-1.947],
    ];
    let selvage = |side:f32| path.map(|[x,y,z]| [x+side*0.026,y,z+side*(0.31-y)*0.066]);
    s.band(&selvage(1.),&selvage(-1.),&ink([0.85,0.041,0.007],Stuff::Dull));
}

#[test]
fn rear_hardware_has_a_recessed_bore_and_an_open_fold() {
    let mut s = Solid::default();
    tail_hardware(&mut s);
    assert!(s.indices.len()/3 <= 70);
    let mut lining = Vec::new();
    let mut fold = Vec::new();
    for v in s.corners {
        let [x,y,z] = v.at;
        if x < 0. && v.normal[3] == Stuff::Dull as i8 { lining.push(z); }
        if x > 0. && y < 0.225 { fold.push(z); }
    }
    let depth = |points:Vec<f32>| points.iter().copied().reduce(f32::max).unwrap()
        - points.iter().copied().reduce(f32::min).unwrap();
    assert!(depth(lining)>0.12);
    assert!(depth(fold)>0.09);
}

// Rounded mirror shell, canted in toward the driver's eye.
pub(super) fn mirror(h:f32, i:u32, front:bool) -> [f32;3] {
    let (a,b) = ((i as f32+0.5)*std::f32::consts::TAU/8.).sin_cos();
    let x = 0.083*a.signum()*a.abs().sqrt();
    let y = 0.047*b.signum()*b.abs().sqrt();
    let scale = if front { 0.66 } else { 1. };
    [h*(0.925+x*scale),1.013+y*scale,if front { 0.581 } else { 0.486-0.27*x+0.17*y }]
}

/// Leave the tyre openings clear all the way in to the dark inner tub.
pub fn sides() -> Solid {
    let mut s = Solid::default();
    both(|h| {
        for front in [true,false] {
            let points: Vec<_> = (0..8).map(|i| mirror(h,i,front)).collect();
            s.face(&points,[0.925*h,1.013,0.54],if front { &COBALT } else { &GLASS });
        }
        let flank = s.corners.len();
        const STEPS: u32 = 13;
        for axle in AXLES {
            let arch = |i: u32, j: u32| {
                let (sn, cs) = (i as f32 * std::f32::consts::PI / STEPS as f32).sin_cos();
                let (r, w) = [(0.396, 0.58), (0.396, 0.903), (0.417, 0.91), (0.49, 0.826)][j as usize];
                let z = axle - r * cs;
                [h * if j == 0 { w } else { w + width(z) - 0.826 }, 0.33 + sn * r, z]
            };
            let inside = [0., 0.33, axle];
            // Only the opening exposes the backing sheet. Spend the sections on the lip.
            let wall = |y,z| [h*0.58,y,axle+z];
            s.face(&[wall(0.33,-0.4),wall(0.33,0.4),wall(0.73,0.4),wall(0.73,-0.4)],inside,&VOID);
            s.skin([STEPS, 1], arch, [0., 1.1, axle], &VOID);
            s.skin([STEPS, 1], |i, j| arch(i, j + 1), inside, &COBALT);
            let flare = s.corners.len();
            s.skin([STEPS, 1], |i, j| arch(i, j + 2), inside, &PAINT);
            // A pressed flare rolls from the proud lip into the vertical wing.
            // Set the tangent at each edge instead of shading it like a flat bevel.
            for (n,v) in s.corners[flare..].iter_mut().enumerate() {
                let theta = (n as u32 % (STEPS+1)) as f32 * std::f32::consts::PI / STEPS as f32;
                let (sin,cos) = theta.sin_cos();
                let slope: f32 = if n <= STEPS as usize { 1.94 } else { 0.18 };
                let scale = 127. / (1.+slope*slope).sqrt();
                v.normal[..3].copy_from_slice(&[h,sin*slope,-cos*slope].map(|x| (scale*x) as i8));
            }
            s.skin(
                [STEPS, 1],
                |i, j| {
                    let mut p = arch(i, 3);
                    if j > 0 {
                        p[1] = waist(p[2]) - 0.057;
                    }
                    p
                },
                inside,
                &PAINT,
            );
            let flap = [
                [h * 0.676, 0.126, axle - 0.544],
                [h * 0.942, 0.099, axle - 0.544],
                [h * 0.902, 0.385, axle - 0.449],
                [h * 0.65, 0.385, axle - 0.449],
            ];
            // A replaceable lower strip, with the top bolted to the arch.
            s.moves(Joint::Flap { rail: [0.,0.385,axle-0.449] });
            let [a,b,c,d] = flap;
            let edge = |p:[f32;3],q:[f32;3]| std::array::from_fn(|i| p[i]+0.13*(q[i]-p[i]));
            let (u,v) = (edge(a,d),edge(b,c));
            s.face(&[u,v,c,d],inside,&RUBBER);
            s.face(&[a,b,v,u],inside,&ink([0.56,0.043,0.012],Stuff::Dull));
            let backing = flap.map(|[x,y,z]| [x,y,z+0.005]);
            s.face(&backing, [0.,0.3,axle-0.65], &RUBBER);
            s.moves(Joint::Fixed);
        }
        // Roll the shoulder into the scuttle and rear deck.
        s.skin(
            [7, 3],
            |i, j| {
                let z = [-1.956, -1.83, -1.56, -0.85, 0.71, 1.26, 1.69, 1.973][i as usize];
                shoulder(h, z, j)
            },
            CHASSIS,
            &PAINT,
        );
        // Sweep the side sheet back behind the outside indicator. The
        // shoulder above it still meets the original bonnet station.
        let wing = |z: f32, y: f32| {
            let inset = 0.043 * ((0.33 - y) / 0.083).clamp(0., 1.);
            let [x, _, end] = shoulder(h, z, 0);
            [x - h * inset, y, end]
        };
        let panel = |s: &mut Solid, a: f32, b: f32| {
            s.skin(
                [1, 2],
                |i, j| {
                    let z = if i == 0 { a } else { b };
                    let top = waist(z) - 0.057;
                    let y = match j {
                        0 => 0.247,
                        1 => 0.33,
                        _ => top,
                    };
                    wing(z, y)
                },
                CHASSIS,
                &PAINT,
            );
        };
        panel(&mut s, -1.956, -1.83);
        panel(&mut s, 1.69, 1.973);
        // Turn the front and rear corners into the valances.
        for (z, profile, front) in [(1.973, LIP.as_slice(), true), (-1.956, FASCIA.as_slice(), false)] {
            let point = |j: usize, outer: bool| {
                let (y, d) = profile[j];
                if outer {
                    wing(z, y.clamp(0.247, waist(z) - 0.057))
                } else if front {
                    nose(h * 0.769, y, d)
                } else {
                    back(h * 0.765, y, d)
                }
            };
            // Individual folds can face downwards. Wind each strip from the side.
            for (j, &(y, _)) in profile.iter().enumerate().take(profile.len() - 1) {
                let paint = match j {
                    0..=1 => RUBBER,
                    2..=3 => COBALT,
                    _ => PAINT,
                };
                let (a, b) = (point(j, true), point(j + 1, true));
                let strip = [a, point(j, false), point(j + 1, false), b];
                let first = s.corners.len();
                s.face(&strip[..if a == b { 3 } else { 4 }], [0., y, z], &paint);
                if !front {
                    for c in &mut s.corners[first..] {
                        if c.at == a || c.at == b {
                            c.normal[..3].copy_from_slice(&[(h*125.) as i8,0,-21]);
                        } else {
                            rear_normal(c.at[0], &mut c.normal);
                        }
                    }
                }
            }
        }
        // Match the tangent across each door return and quarter panel.
        let rolled = |y:f32,z:f32| {
            let slope = (y - 0.603) * 0.84;
            let turn = (z + 0.07) * 0.105;
            let r = 127. / (1. + slope*slope + turn*turn).sqrt();
            [h,slope,turn].map(|x| (r*x) as i8)
        };
        for v in &mut s.corners[flank..] {
            if v.at[2] < -1.83 || v.normal[0].abs() < 123 || v.at[0].abs() > 0.84 { continue; }
            v.normal[..3].copy_from_slice(&rolled(v.at[1],v.at[2]));
        }
        // Carry the waist and sill between the two arch returns. The
        // vinyl follows the pressing in the paint shader, freeing the
        // old offset sheets for a tucked lower door and proud belt.
        let door = s.corners.len();
        s.skin([2,4], |i,j| {
            let z = [-0.85,-0.07,0.71][i as usize];
            let y = [0.247,0.33,0.528,0.761,waist(z)-0.057][j as usize];
            let mut p = wing(z,y);
            if i == 1 { p[0] += h*[0.,0.,-0.024,0.028,0.][j as usize]; }
            p
        }, CHASSIS, &PAINT);
        for row in s.corners[door..].as_chunks_mut::<3>().0 {
            for i in [0,2] {
                let [_,y,z] = row[i].at;
                row[i].normal[..3].copy_from_slice(&rolled(y,z));
            }
        }
        // The pull stands above the finger pocket. Return its top into
        // the sheet so it catches light from a high chase camera.
        let handle = |x,y,z| [h*x,y,z];
        s.skin([1,2],|i,j| {
            let (x,y) = [(0.851,0.790),(0.857,0.814),(0.827,0.821)][j as usize];
            handle(x,y,if i == 0 { -0.447 } else { -0.293 })
        },[h*0.78,0.75,-0.37],&IRON);
        side(&mut s, h, [0.745, 0.863], [0.224, 0.319], [-0.898, 0.754], &COBALT);
    });
    s
}

/// Competition fittings are removable as a unit. Keep the four lamps
/// below the bonnet sightline, behind the leading edge of the splitter.
pub fn kit() -> Solid {
    let mut s = Solid::default();
    for (start, n, ink) in [(0, 2, IRON), (2, 2, COBALT), (4, 1, PAINT), (5, 1, VOID), (6, 2, PAINT)] {
        s.skin(
            [6, n],
            |i, j| {
                if start + j == 8 { return brow(i as usize); }
                let (y, d) = LIP[(start + j) as usize];
                nose((i as f32 / 3. - 1.) * 0.769, y, d)
            },
            CHASSIS,
            &ink,
        );
    }
    both(|h| {
        // Each duct has its own rolled lip, throat and dark backing. The
        // centre opening continues across the centreline without a divider.
        for (a, b, y, t, paint) in [(0., 0.438, 0.282, 0.476, COBALT), (0.51, 0.727, 0.304, 0.454, PAINT)] {
            // The centre duct runs under the spot lamps. Tuck its
            // lower corners inboard and carry the bevel into the throat.
            let centre = a == 0.;
            let rim = |j: usize| {
                let (inset, d) = [(0., 0.012), (0.013, 0.035), (0.026, 0.002)][j];
                let left = if centre { 0. } else { a + inset };
                let right = b - inset;
                let low = y + inset;
                let high = t - inset;
                let at = |x, y| nose(h * x, y, d);
                let bevel = if centre { 0.046 - inset * 0.6 } else { 0. };
                [
                    at(left, low),
                    at(right - bevel * 1.7, low),
                    at(right, low + bevel),
                    at(right, high - bevel * 0.62),
                    at(right - bevel * 0.75, high),
                    at(left, high),
                ]
            };
            let rings = [rim(0), rim(1), rim(2)];
            // With zero bevel the two corner pairs coincide. Skip
            // those edges and close the inboard side of each brake duct.
            let order: &[usize] = if centre { &[0,1,2,3,4,5] } else { &[0,2,3,5,0] };
            for pair in order.windows(2) {
                let (i,k) = (pair[0], pair[1]);
                for (j, material) in [(0, paint), (1, IRON)] {
                    let (outer, inner) = (&rings[j], &rings[j+1]);
                    s.face(&[outer[i], outer[k], inner[k], inner[i]], CHASSIS, &material);
                }
            }
            let guard = ink([0.075,0.084,0.096], Stuff::StoneGuard);
            let inner = rings[2];
            if centre {
                s.face(&inner, CHASSIS, &guard);
            } else {
                s.face(&[inner[0],inner[2],inner[3],inner[5]], CHASSIS, &guard);
            }
        }
        for k in 0..3 {
            let y = 0.553 + k as f32 * 0.041;
            let x = 0.398 * h;
            s.face(
                &[nose(0., y, 0.016), nose(x, y, 0.016), nose(x, y + 0.009, 0.009), nose(0., y + 0.009, 0.009)],
                CHASSIS,
                &IRON,
            );
        }
        // Wrap the indicator around the outboard corner of the headlight.
        for (a, b, columns, paint) in [
            (0.41, 0.669, 2, ink([0.41, 0.47, 0.51], Stuff::HeadLens)), (0.677, 0.752, 1, AMBER),
        ] {
            s.skin(
                [columns, 3],
                |i, j| {
                    let (y, d) = [(0.532, -0.013), (0.547, 0.009), (0.65, 0.013), (0.664, -0.012)][j as usize];
                    nose(h * (a + (b - a) * i as f32 / columns as f32), y, d)
                },
                CHASSIS,
                &paint,
            );
        }
        for cx in [0.104, 0.302] {
            let sample = |i: u32, r: f32, d: f32| {
                let (sn, cs) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                nose(h * (cx + r * cs), 0.598 + r * sn, d)
            };
            s.skin([10, 1], |i, j| if j == 0 { sample(i, 0.057, -0.03) } else { sample(i, 0.069, 0.018) }, [h * cx, 0.598, 1.973], &COBALT);
            s.skin([10, 1], |i, j| if j == 0 { sample(i, 0.069, 0.018) } else { sample(i, 0.056, 0.020) }, CHASSIS, &IRON);
            let lens = ink([0.38, 0.42, 0.46], Stuff::SpotLens);
            s.face(&(0..10).map(|i| sample(i, 0.056, 0.021)).collect::<Vec<_>>(), CHASSIS, &lens);
        }
        // Thin wing stanchions, end fins, stalks, mirror pods and bonnet vents.
        s.limb([0.55 * h, 0.96, -1.675], [0.55 * h, 1.196, -1.85], [0.029, 0.022], &IRON);
        // Sweep the leading edge into the blade and clip the lower rear
        // corner. The end fence follows the rise at the tip of the foil.
        let outline = [(-1.984,1.237),(-1.958,1.283),(-1.79,1.245),
                       (-1.625,1.173),(-1.673,1.138),(-1.915,1.163)];
        let fence = |x| outline.map(|(z,y)| [h*x,y,z]);
        let inside = [h*0.823,1.209,-1.83];
        let (inner,outer) = (fence(0.814),fence(0.832));
        s.face(&outer,inside,&VERMILION);
        s.face(&inner,inside,&IRON);
        for k in 0..outline.len() {
            let n = (k+1)%outline.len();
            s.face(&[outer[k],inner[k],inner[n],outer[n]],inside,&VERMILION);
        }
        s.limb(screen(h, 0.36, true), [0.91 * h, 0.999, 0.548], [0.024, 0.019], &RUBBER);
        s.skin([8, 1], |i, j| mirror(h, i, j == 1), [0.925 * h, 1.013, 0.54], &COBALT);
        for j in 0..3 {
            let z = 1.039 + j as f32 * 0.074;
            // Follow the crown of the bonnet and tuck the leading edge into it.
            let slot = |x: f32, dz: f32, lift: f32| {
                let z = z + dz;
                let u = x / (width(z) - 0.061);
                let v = (z - 0.795) / 1.178;
                [x * h, waist(z) + (0.045 - 0.036 * v * v) * (1. - u * u) + lift, z]
            };
            let vane = |x| [slot(x, 0., 0.016), slot(x, 0.049, -0.005), slot(x, 0., -0.005)];
            let [a, b, c] = vane(0.402);
            let [d, e, f] = vane(0.591);
            s.face(&[a, b, e, d], CHASSIS, &COBALT);
            s.face(&[a, d, f, c], [0., 0.8, 1.6], &VOID);
            s.face(&[a, b, c], [h * 0.5, 0.9, z], &IRON);
            s.face(&[d, e, f], [h * 0.5, 0.9, z], &IRON);
        }
    });
    let foil = |i: u32, j: u32| {
        let x = i as f32 / 3. - 1.;
        let (z, y) = [(-1.983, 1.243), (-1.955, 1.228), (-1.754, 1.187), (-1.684, 1.158), (-1.72, 1.144), (-1.979, 1.187), (-1.983, 1.243)]
            [j as usize];
        [x * 0.824, y + 0.018 * x * x, z + 0.032 * x * x]
    };
    s.skin([6, 3], foil, [0., 1.16, -1.85], &COBALT);
    s.skin([6, 2], |i, j| foil(i, j + 3), [0., 1.19, -1.84], &IRON);
    s.skin([6, 1], |i, j| foil(i, j + 5), CHASSIS, &COBALT);
    s.skin([6, 1], |i,j| {
        let [x,y,z] = foil(i,0);
        [x,y+0.011*j as f32,z-0.006*j as f32]
    }, CHASSIS, &IRON);
    s
}

/// Average one-sided end tangents so the mould seam never flashes
/// across a rotating tyre. Keep the crease between separate rings.
fn close_ring(s: &mut Solid, n: u32, rows: usize) {
    let stride = n as usize+1;
    let start = s.corners.len()-stride*rows;
    for row in s.corners[start..].chunks_exact_mut(stride) {
        let (a,b) = (row[0].normal,row[stride-1].normal);
        let normal = std::array::from_fn(|k| ((i16::from(a[k])+i16::from(b[k]))/2) as i8);
        row[0].normal = normal;
        row[stride-1].normal = normal;
    }
}

/// Unit radius, axle on X. Dish and hub are separate from the brake rotor.
/// Gaps between the paired spokes expose the rotor and the fixed caliper.
pub fn wheel() -> Solid {
    use std::f32::consts::TAU;
    const ALLOY: Ink = ink([0.72,0.68,0.57],Stuff::Forging);
    const EDGE: Ink = ink([0.92,0.85,0.67],Stuff::Brushed);
    const WEB: Ink = ink([0.135,0.104,0.073],Stuff::Forging);
    const N: u32 = 32;
    let mut s = Solid::default();
    let point = |a: f32, r: f32, x: f32| {
        let (sn, cs) = a.sin_cos();
        [x, r * cs, r * sn]
    };
    let step = std::f32::consts::TAU / N as f32;
    let ring = |i: u32, r, x| point(i as f32 * step, r, x);
    s.moves(Joint::Tyre);
    let tyre = [(0.92, -0.313), (1., -0.242), (1., 0.24), (0.94, 0.312), (0.802, 0.343), (0.625, 0.306)];
    s.skin(
        [N, 5],
        |i, j| {
            let (r, x) = tyre[j as usize];
            ring(i, r, x)
        },
        [0.; 3],
        &ink([0.029,0.028,0.027],Stuff::Tread).open(0.93),
    );
    close_ring(&mut s,N,6);
    s.moves(Joint::Fixed);
    // The lip faces out. The barrel wall faces the axle.
    s.skin([N,1],|i,j| if j == 0 { ring(i,0.632,0.310) } else { ring(i,0.583,0.346) }, [0.;3],&EDGE);
    close_ring(&mut s,N,2);
    s.skin([20,1],|i,j| {
        let a = i as f32*TAU/20.;
        if j == 0 { point(a,0.587,0.346) } else { point(a,0.557,0.018) }
    },[1.,0.,0.],&IRON);
    close_ring(&mut s,20,2);
    let disc = ink([0.28,0.29,0.30],Stuff::RotorFace);
    for (n,r,x,paint) in [(32,0.515,0.064,disc),(16,0.93,-0.313,VOID)] {
        s.face(&(0..n).map(|i| point(i as f32*TAU/n as f32,r,x)).collect::<Vec<_>>(),[0.;3],&paint);
    }
    // A split forging. The two narrow lands catch light independently
    // of the broad satin face. Keep both returns clear of the caliper.
    for bolt in 0..5 {
        let a = bolt as f32*TAU/5.;
        for h in [-1.,1.] {
            let root = |t:f32,x| point(a+h*(0.014+0.52*t),0.174,x);
            let tip = |t:f32,x| point(a+h*(0.112+0.166*t),0.594,x);
            let inside = point(a+h*0.245,0.36,0.246);
            let section = [
                (root(0.,0.209),tip(0.,0.244)),(root(0.,0.252),tip(0.,0.316)),
                (root(0.18,0.272),tip(0.18,0.344)),(root(0.80,0.272),tip(0.80,0.344)),
                (root(1.,0.252),tip(1.,0.316)),(root(1.,0.209),tip(1.,0.244)),
            ];
            for (pair,paint) in section.windows(2).zip([WEB,EDGE,ALLOY,EDGE,WEB]) {
                let [(a,b),(c,d)] = [pair[0],pair[1]];
                s.face(&[a,b,d,c],inside,&paint);
            }
        }
    }
    // The mounting bell extends back to the plane of the disc.
    s.skin([10,1],|i,j| {
        let a = TAU*i as f32/10.;
        if j == 0 { point(a,0.205,0.064) } else { point(a,0.198,0.276) }
    },[0.;3],&IRON);
    close_ring(&mut s,10,2);
    s.face(&(0..18).map(|i| point(i as f32*TAU/18.,0.203,0.276)).collect::<Vec<_>>(),[0.;3],&ALLOY);
    s
}

/// The bridge wraps over the outer edge of the rotating disc.
/// X is measured outboard. Leave clearance for all three wheel designs.
pub fn caliper() -> Solid {
    let mut s = Solid::default();
    let red = ink([0.78,0.035,0.012],Stuff::Enamel);
    let dark = ink([0.31,0.012,0.005],Stuff::Paint);
    let arc = |x,r,a:f32| [x,r*a.cos(),r*a.sin()];
    let inside = [0.11,0.41,0.];
    let section = [(0.071,0.339),(0.153,0.339),(0.186,0.37),(0.186,0.483),
        (0.151,0.531),(0.026,0.531),(0.026,0.522),(0.071,0.522)];
    for (j,paint) in [dark,red,red,red,dark,IRON,IRON].iter().enumerate() {
        s.skin([4,1],|i,k| {
            let (x,r) = section[j+k as usize];
            arc(x,r,i as f32*0.2-0.4)
        },inside,paint);
    }
    for h in [-1.,1.] {
        let end = |i:usize| arc(section[i].0,section[i].1,h*0.4);
        s.face(&[end(0),end(1),end(2),end(3),end(4),end(7)],inside,&dark);
        s.face(&[end(4),end(5),end(6),end(7)],inside,&IRON);
        s.face(&(0..6).map(|i| {
            let a = i as f32*std::f32::consts::TAU/6.;
            [0.188,0.408+0.018*a.cos(),h*0.118+0.018*a.sin()]
        }).collect::<Vec<_>>(),inside,&STEEL);
    }
    for i in -1..=1 {
        let y = 0.413+0.022*i as f32;
        s.face(&[[0.188,y-0.005,-0.065],[0.188,y-0.005,0.065],[0.188,y+0.005,0.065],
            [0.188,y+0.005,-0.065]],inside,&dark);
    }
    s
}

#[test]
fn both_doors_meet_the_wings_and_have_a_recess_below_the_belt() {
    let skin = sides();
    for h in [-1.,1.] {
        for z in [-0.85,0.71] {
            let p = shoulder(h,z,0);
            let ends: Vec<_> = skin.corners.iter().filter(|v| (0..3).all(|i|(v.at[i]-p[i]).abs()<1e-5)).collect();
            assert!(ends.len() >= 3);
            assert!(ends.iter().filter(|v|v.normal[..3]==ends.last().unwrap().normal[..3]).count() >= 2);
        }
        for (y,x) in [(0.528,0.802),(0.761,0.854)] {
            assert!(skin.corners.iter().any(|v| (v.at[0]*h-x).abs()<1e-5 && v.at[1]==y && v.at[2]==-0.07
                && f32::from(v.normal[0])*h>110.));
        }
    }
}

#[test]
fn all_four_spots_clear_the_grille_but_stay_below_the_bonnet() {
    let front = kit();
    for x in [-0.302_f32,-0.104,0.104,0.302] {
        let mut count = 0;
        for c in &front.corners {
            let [u,y,v] = c.at;
            if c.normal[3] != Stuff::SpotLens as i8 || (u-x).abs() > 0.07 { continue; }
            assert!((0.528..0.668).contains(&y));
            assert!(v > nose(u,y,0.016)[2] && v < nose(u,y,0.022)[2]);
            assert!(((u-x).hypot(y-0.598)-0.056).abs() < 1e-5);
            count += 1;
        }
        assert_eq!(count,10);
    }
}

#[test]
fn bonnet_return_lands_on_every_brow_station() {
    let body = shell();
    for i in 0..=6 {
        let p = brow(i);
        assert!(body.corners.iter().any(|c| {
            (0..3).all(|axis| (c.at[axis]-p[axis]).abs() < 0.00001)
        }), "gap above grille at {p:?}");
    }
}

#[test]
fn stone_guards_meet_the_recesses_without_a_centre_bar() {
    let front = kit();
    let guard = |c: &super::super::shape::Corner| c.normal[3] == Stuff::StoneGuard as i8;
    let mut seam = Vec::new();
    let mut sides = [0; 2];
    for c in front.corners.iter().filter(|c| guard(c)) {
        let [x,y,_] = c.at;
        assert!(c.normal[2] > 120);
        sides[usize::from(x.abs() > 0.48)] += 1;
        if x == 0. {
            seam.push(y);
        } else {
            assert!(front.corners.iter().any(|p| p.at == c.at && !guard(p)));
            assert!(front.corners.iter().any(|p| p.at == [-x,y,c.at[2]] && guard(p)));
        }
    }
    assert_eq!(sides, [12,8]);
    assert_eq!(seam.len(), 4);
    assert_eq!(seam[..2], seam[2..]);
    assert!(seam[1] - seam[0] > 0.14);
}

#[test]
fn both_valances_join_the_wings_and_all_six_lights_face_forward() {
    let front = kit();
    let mut body = shell();
    fittings(&mut body);
    let wings = sides();
    for h in [-1., 1.] {
        for j in 0..=3 {
            for z in [-1.956, 1.973] {
                let p = shoulder(h, z, j);
                assert!(wings.corners.iter().any(|c| c.at == p) && body.corners.iter().any(|c| c.at == p));
            }
        }
        for (profile, panel, x, point) in
            [(LIP.as_slice(), &front, 0.769, nose as fn(f32, f32, f32) -> [f32; 3]), (FASCIA.as_slice(), &body, 0.765, back)]
        {
            for &(y, d) in profile {
                let seam = point(h * x, y, d);
                for part in [panel, &wings] {
                    assert!(part.corners.iter().any(|c| c.at == seam), "unmatched corner at {seam:?}");
                }
            }
        }
        for (x, kind) in [(0.104, Stuff::SpotLens), (0.302, Stuff::SpotLens), (0.5395, Stuff::HeadLens)] {
            let spans = |side: f32| {
                front.corners.iter().any(|c| {
                    c.normal[3] == kind as i8 && c.normal[2] > 80 && (h * c.at[0] - x) * side > 0.03 && (h * c.at[0] - x).abs() < 0.14
                })
            };
            assert!(spans(-1.) && spans(1.), "missing reflector at {}", h * x);
        }
    }
}

#[test]
fn rear_lamps_stay_inside_the_lip_but_ahead_of_the_backing() {
    let body = shell();
    let mut hardware = Solid::default();
    fittings(&mut hardware);
    for kind in [Stuff::StopLens, Stuff::ReverseLens, Stuff::AmberLens] {
        let material = kind as i8;
        assert!(!hardware.corners.iter().any(|c| c.normal[3] == material));
        for h in [-1., 1.] {
            let mut count = 0;
            for c in body.corners.iter().filter(|c| c.normal[3] == material && h*c.at[0] > 0.) {
                let [x,y,z] = c.at;
                let lip = back(x,y,FASCIA[8].1)[2];
                let backing = back(x,y,FASCIA[6].1)[2];
                assert!(z > lip + 0.03 && z < backing - 0.004);
                assert!(c.normal[2] < 0);
                count += 1;
            }
            assert!(count >= 8);
        }
    }
}

#[test]
fn fixed_glass_coordinates_follow_the_four_panes() {
    let windows = glass();
    let mut counts = [0;4];
    for c in windows.corners {
        let [u,v,pane] = c.pivot;
        assert_eq!(c.joint[0],0);
        assert!((0.0..=1.).contains(&u) && (0.0..=1.).contains(&v));
        let slot = match pane {
            1. => 0, 2. => 1, 3. => 2+usize::from(c.at[0]>0.), _ => panic!("unknown pane"),
        };
        counts[slot] += 1;
        let expected = if slot < 2 { screen(2.*u-1.,v,slot==1) } else { window(c.at[0].signum(),u,v) };
        assert_eq!(c.at,expected);
    }
    assert_eq!(counts,[65,65,50,50]);
    assert_eq!(windows.indices.len(),(12+9)*2*4*6);
}

#[test]
fn roof_seals_share_the_full_screen_and_roof_edges() {
    let body = shell();
    let windows = glass();
    for front in [false, true] {
        for i in 0..=12 {
            let u = i as f32/6. - 1.;
            let top = screen(u, 1., front);
            let lip = roof(u, if front { 1. } else { 0. });
            assert!(windows.corners.iter().any(|v| v.at == top));
            for p in [top, lip] {
                assert!(body.corners.iter().any(|v| v.at == p && v.normal[3] == Stuff::Dull as i8));
            }
            assert!(body.corners.iter().any(|v| v.at == lip && v.normal[3] == Stuff::StagePanel as i8));
        }
    }
}

#[test]
fn the_rotor_and_spokes_can_pass_the_fixed_bridge() {
    let wheel = wheel();
    let brake = caliper();
    assert!((wheel.indices.len()+brake.indices.len())/3 <= 700);
    let rotor = Stuff::RotorFace as i8;
    let metal = Stuff::Brushed as i8;
    let radius = |[_,y,z]:[f32;3]| y.hypot(z);
    let mut outer = 0_f32;
    let mut lip = 0;
    for v in &wheel.corners {
        let r = radius(v.at);
        if v.normal[3] == rotor {
            outer = outer.max(r);
            assert_eq!(v.at[0],0.064);
            assert!(v.normal[0] > 120);
        }
        if v.normal[3] == metal && ((r-0.583).abs()<0.001 || (r-0.632).abs()<0.001) {
            lip += 1;
            assert!(v.normal[0] > 75);
            assert!(v.at[1]*f32::from(v.normal[1])+v.at[2]*f32::from(v.normal[2]) > 0.);
        }
        if v.normal[3] == Stuff::Forging as i8 && r > 0.16 {
            assert!(v.at[0] > 0.2);
        }
        // A bulging sidewall must never deform the metal.
        assert_eq!(v.joint[0] == 16,v.normal[3] == Stuff::Tread as i8);
    }
    assert_eq!(lip,66);
    assert!(outer > 0.51);
    for v in &brake.corners {
        assert!(v.at[0] < 0.2 && radius(v.at) < 0.55);
        if v.at[0] < 0.07 { assert!(radius(v.at) > outer); }
    }
}

#[test]
fn gravel_guards_are_hung_from_four_fixed_rails() {
    let skins = sides();
    let moving:Vec<_> = skins.corners.iter().filter(|v| v.joint[0]==19).collect();
    assert_eq!(moving.len(),48);
    for axle in AXLES {
        for hand in [-1.,1.] {
            let panel: Vec<_> = moving.iter().filter(|v| v.at[0]*hand>0. && v.pivot[2]==axle-0.449).collect();
            assert_eq!(panel.len(),12);
            for v in panel {
                assert_eq!(v.pivot[1],0.385);
                let [_,y,z] = v.at;
                assert!(y<=v.pivot[1] && z<axle-0.44);
                // Even full deflection must not pull the lower edge below its rest height.
                let lift = v.pivot[1]+(y-v.pivot[1])*0.8253356-(z-v.pivot[2])*0.5646425;
                assert!(lift >= y-0.003);
            }
        }
    }
}
