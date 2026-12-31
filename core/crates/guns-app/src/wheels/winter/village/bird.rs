#![allow(clippy::too_many_arguments)] // local mesh primitives take bounds on three axes
use super::{Mesh, Frame, quad, beam, fbox};

type P3 = (f64, f64, f64);

const TAU: f64 = core::f64::consts::TAU;
const PI: f64 = core::f64::consts::PI;

const RED: [f32; 3] = [0.76, 0.032, 0.025];
const RED_DK: [f32; 3] = [0.42, 0.018, 0.015];
const WHITE: [f32; 3] = [0.85, 0.86, 0.88];
const DARK: [f32; 3] = [0.045, 0.050, 0.058];
const CHARCOAL: [f32; 3] = [0.020, 0.024, 0.030];
const STEEL: [f32; 3] = [0.30, 0.32, 0.36];
const GLASS: [f32; 3] = [0.012, 0.026, 0.044];
const GLASS_HI: [f32; 3] = [0.028, 0.054, 0.084];
const AMBER: [f32; 3] = [0.88, 0.54, 0.02];
const NAVY: [f32; 3] = [0.032, 0.085, 0.22];
const CYAN: [f32; 3] = [0.05, 0.42, 0.56];
const GREEN: [f32; 3] = [0.04, 0.62, 0.10];

const FOIL: [(f64, f64); 6] = [
    (0.55, 0.10), (0.16, 0.38), (-0.14, 0.38), (-0.35, 0.08), (-0.10, -0.62), (0.14, -0.62),
];

#[inline]
fn add(a: P3, b: P3) -> P3 { (a.0 + b.0, a.1 + b.1, a.2 + b.2) }

#[inline]
fn mul(a: P3, s: f64) -> P3 { (a.0 * s, a.1 * s, a.2 * s) }

fn loft(
    m: &mut Mesh, f: &Frame, rings: &[Vec<P3>], rev: bool,
    col: impl Fn(usize, usize) -> Option<[f32; 3]>,
    cap0: Option<[f32; 3]>, cap1: Option<[f32; 3]>,
) {
    let n = rings[0].len();
    for s in 0..rings.len() - 1 {
        let (r0, r1) = (&rings[s], &rings[s + 1]);
        for i in 0..n {
            if let Some(c) = col(s, i) {
                let j = (i + 1) % n;
                let (a, b, d, e) = (f.p(r0[i].0, r0[i].1, r0[i].2), f.p(r0[j].0, r0[j].1, r0[j].2),
                                    f.p(r1[j].0, r1[j].1, r1[j].2), f.p(r1[i].0, r1[i].1, r1[i].2));
                if rev { quad(m, a, e, d, b, c); } else { quad(m, a, b, d, e, c); }
            }
        }
    }
    let cap = |m: &mut Mesh, r: &[P3], c: [f32; 3], flip: bool| {
        let inv = 1.0 / n as f64;
        let ctr = r.iter().fold((0.0, 0.0, 0.0), |acc, &p| add(acc, mul(p, inv)));
        let cp = f.p(ctr.0, ctr.1, ctr.2);
        for i in 0..n {
            let j = (i + 1) % n;
            let (p0, p1) = (f.p(r[i].0, r[i].1, r[i].2), f.p(r[j].0, r[j].1, r[j].2));
            if flip { m.tri(cp, p1, p0, c); } else { m.tri(cp, p0, p1, c); }
        }
    };
    if let Some(c) = cap0 { cap(m, &rings[0], c, !rev); }
    if let Some(c) = cap1 { cap(m, &rings[rings.len() - 1], c, rev); }
}

fn sphere(
    m: &mut Mesh, f: &Frame, c: P3, r: P3, stacks: usize, slices: usize,
    col: impl Fn(usize, usize) -> [f32; 3],
) {
    let mut rings = Vec::with_capacity(stacks - 1);
    for k in 1..stacks {
        let phi = -PI * 0.5 + PI * k as f64 / stacks as f64;
        let (sp, cp) = (phi.sin(), phi.cos());
        rings.push((0..slices).map(|i| {
            let a = i as f64 * TAU / slices as f64;
            (c.0 + r.0 * cp * a.cos(), c.1 + r.1 * sp, c.2 - r.2 * cp * a.sin())
        }).collect::<Vec<_>>());
    }
    loft(m, f, &rings, false, |s, i| Some(col(s + 1, i)), None, None);
    let (p0, p1) = (f.p(c.0, c.1 - r.1, c.2), f.p(c.0, c.1 + r.1, c.2));
    for i in 0..slices {
        let j = (i + 1) % slices;
        let (b0, b1) = (&rings[0][i], &rings[0][j]);
        m.tri(p0, f.p(b0.0, b0.1, b0.2), f.p(b1.0, b1.1, b1.2), col(0, i));
        let (t0, t1) = (&rings[rings.len() - 1][i], &rings[rings.len() - 1][j]);
        m.tri(p1, f.p(t1.0, t1.1, t1.2), f.p(t0.0, t0.1, t0.2), col(stacks - 1, i));
    }
}

fn cyl_y(m: &mut Mesh, f: &Frame, cx: f64, cz: f64, st: &[(f64, f64)], n: usize, rgb: [f32; 3], caps: bool) {
    let rings: Vec<Vec<P3>> = st.iter().map(|&(y, r)| {
        (0..n).map(|i| {
            let a = i as f64 * TAU / n as f64;
            (cx + r * a.cos(), y, cz - r * a.sin())
        }).collect()
    }).collect();
    let c = if caps { Some(rgb) } else { None };
    loft(m, f, &rings, false, |_, _| Some(rgb), c, c);
}

fn tube_along(m: &mut Mesh, f: &Frame, pts: &[P3], rad: &[f64], n: usize, rgb: [f32; 3]) {
    let rings: Vec<Vec<P3>> = (0..pts.len()).map(|k| {
        let p = pts[k];
        let (p0, p1) = (pts[k.saturating_sub(1)], pts[(k + 1).min(pts.len() - 1)]);
        let (dx, dy, dz) = (p1.0 - p0.0, p1.1 - p0.1, p1.2 - p0.2);
        let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
        let d = (dx / len, dy / len, dz / len);
        let up = if d.1.abs() < 0.9 { (0.0, 1.0, 0.0) } else { (1.0, 0.0, 0.0) };
        let ux = up.1 * d.2 - up.2 * d.1;
        let uy = up.2 * d.0 - up.0 * d.2;
        let uz = up.0 * d.1 - up.1 * d.0;
        let ul = (ux * ux + uy * uy + uz * uz).sqrt().max(1e-6);
        let u = (ux / ul, uy / ul, uz / ul);
        let v = (d.1 * u.2 - d.2 * u.1, d.2 * u.0 - d.0 * u.2, d.0 * u.1 - d.1 * u.0);
        (0..n).map(|i| {
            let a = i as f64 * TAU / n as f64;
            add(p, add(mul(u, rad[k] * a.cos()), mul(v, rad[k] * a.sin())))
        }).collect()
    }).collect();
    loft(m, f, &rings, false, |_, _| Some(rgb), Some(rgb), Some(rgb));
}

// Rounded skins keep a common normal across the paint stripes. Take
// both derivatives in world space so the reflected ridge follows a bank.
fn skin(
    m:&mut Mesh,f:&Frame,rings:&[Vec<P3>],
    colour:impl Fn(usize,usize)->Option<[f32;3]>,
    ends:[Option<[f32;3]>;2],
) {
    let n=rings[0].len();
    let at=|row:usize,i:usize| {
        let (x,y,z)=rings[row][i];
        f.p(x,y,z)
    };
    let strip=|row:usize| {
        (0..n).map(|i|{
            let across=at(row,(i+1)%n)-at(row,(i+n-1)%n);
            let along=at((row+1).min(rings.len()-1),i)-at(row.saturating_sub(1),i);
            (at(row,i),across.cross(along).unit_or(f.ry))
        }).collect::<Vec<_>>()
    };
    let mut a=strip(0);
    for row in 0..rings.len()-1 {
        let b=strip(row+1);
        for i in 0..n {
            let Some(tint)=colour(row,i) else {continue};
            let j=(i+1)%n;
            for face in [[a[i],a[j],b[j]],[a[i],b[j],b[i]]] {
                if tint==GLASS || tint==GLASS_HI {m.lens(face,tint);}
                else if tint==STEEL {m.alloy(face,tint);}
                else {m.outerwear(face,tint,true);}
            }
        }
        a=b;
    }
    for (row,paint) in [0,rings.len()-1].into_iter().zip(ends) {
        let Some(tint)=paint else {continue};
        let centre=(0..n).fold(super::V3::ZERO,|p,i|p+at(row,i))*(1./n as f64);
        for i in 0..n {
            let (a,b)=(at(row,i),at(row,(i+1)%n));
            if row==0 {m.tri(centre,b,a,tint);}else{m.tri(centre,a,b,tint);}
        }
    }
}

// Each rear window rides on a sliding door. Keep the aisle and sill at
// the same height as the cabin floor. The first pair of boots uses the
// step on the right, the second the one on the left.
fn doors(m:&mut Mesh,f:&Frame,outer:&[Vec<P3>],age:f64) {
    for (guest,side) in [1.,-1.].into_iter().enumerate() {
        // Two rollers in each guide hold the door clear of the taper.
        for (y,x) in [(1.08,0.801),(2.11,0.78)] {
            beam(m,f.p(side*x,y,-1.35),f.p(side*x,y,-0.10),0.022,STEEL);
            for z in [-1.23,-0.72,-0.19] {
                beam(m,f.p(side*x,y,z),f.p(side*0.40,1.74+(y-1.74)*0.58,z),0.027,DARK);
            }
        }
        let elapsed=super::fans::charter::exit_age(age,guest);
        let slide=guns_core::math::smoothstep(elapsed,-1.21,-0.47);
        let mut panel=*f;
        panel.o=f.p(side*(0.024+0.070*slide),0.,-1.13*slide);
        let base=if guest==0 {0}else{16};
        skin(m,&panel,&outer[3..=5],|s,i|{
            let j=(i+32-base+4)%32;
            if j>=8 {return None}
            let top=if guest==0 {j>=4}else{j<4};
            if top {return Some(GLASS)}
            Some(if j==3 || j==4 {WHITE}else if s==0 {RED_DK}else{RED})
        },[None,None]);
        // The inside of the door faces the skier and the rear camera.
        // The reflective outer pane must not shine through the lining.
        let mut lining=panel;
        lining.o-=f.rx*(side*0.016);
        loft(m,&lining,&outer[3..=5],true,|_,i|(((i+32-base+4)%32)<8).then_some(CHARCOAL),None,None);
        let point=|s:usize,j:usize| {
            let (x,y,z)=outer[s][(base+j+28)%32];
            panel.p(x+side*0.009,y,z)
        };
        for i in 0..8 {
            for s in [3,5] {beam(m,point(s,i),point(s,i+1),0.016,CHARCOAL);}
        }
        for j in [0,4,8] {
            for s in [3,4] {beam(m,point(s,j),point(s+1,j),0.016,DARK);}
        }
        beam(m,panel.p(side*0.953,1.39,0.46),panel.p(side*0.963,1.39,0.71),0.034,DARK);
        beam(m,panel.p(side*0.982,1.40,0.50),panel.p(side*0.990,1.40,0.68),0.017,STEEL);
        // A fixed floor return, grab post, recessed latch and tread.
        let x=side*0.824;
        fbox(m,f,x-0.132,x+0.132,0.922,0.98,-0.20,0.88,DARK,true);
        beam(m,f.p(side*0.951,0.979,-0.2),f.p(side*0.951,0.979,0.88),0.021,AMBER);
        beam(m,f.p(side*0.933,1.11,0.90),f.p(side*0.928,1.88,0.90),0.021,STEEL);
        for y in [1.11,1.88] {
            beam(m,f.p(side*0.76,y,0.90),f.p(side*0.933,y,0.90),0.024,DARK);
        }
        let x=side*1.159;
        fbox(m,f,x-0.148,x+0.148,0.397,0.445,-0.04,1.18,CHARCOAL,true);
        for j in 0..9 {
            let z=0.035+j as f64*0.133;
            fbox(m,f,x-0.139,x+0.139,0.445,0.456,z,z+0.042,STEEL,false);
        }
        for z in [0.01,1.13] {
            beam(m,f.p(x,0.412,z),f.p(side*0.70,0.943,z),0.033,DARK);
        }
    }
}

fn fuse_and_cockpit(m: &mut Mesh, f: &Frame, outside:[bool;2], age:f64) {
    let st: [(f64, f64, f64, f64, f64, f64); 13] = [
        (-1.68, 1.56, 2.26, 0.40, 0.85, 0.08), (-1.25, 1.38, 2.34, 0.56, 0.80, 0.10),
        (-0.75, 1.10, 2.38, 0.74, 0.72, 0.12), (-0.20, 0.90, 2.40, 0.88, 0.64, 0.13),
        ( 0.35, 0.88, 2.40, 0.93, 0.62, 0.14), ( 0.88, 0.88, 2.38, 0.94, 0.62, 0.14),
        ( 1.48, 0.88, 2.33, 0.91, 0.64, 0.16), ( 1.98, 0.89, 2.20, 0.83, 0.66, 0.18),
        ( 2.42, 0.91, 1.92, 0.70, 0.70, 0.16), ( 2.82, 0.94, 1.60, 0.54, 0.74, 0.12),
        ( 3.10, 1.00, 1.40, 0.36, 0.80, 0.08), ( 3.28, 1.09, 1.29, 0.18, 0.88, 0.04),
        ( 3.35, 1.16, 1.22, 0.04, 1.00, 0.00),
    ];
    let mk_rings = |sc: f64| -> Vec<Vec<P3>> {
        st.iter().map(|&(z, yb, yt, rx, bf, tb)| {
            let h = yt - yb;
            let mid = yb + 0.42 * h;
            let (hu, hd) = (yt - mid, mid - yb);
            (0..32).map(|i| {
                let a = i as f64 * TAU / 32.0;
                let (ca, sa) = (a.cos(), a.sin());
                let x = rx * sc * ca * (1.0 - tb * sa.max(0.0));
                let dy = if sa >= 0.0 { hu * sa.powf(0.86) } else { -hd * (-sa).powf(bf) };
                (x, mid + dy * sc, z)
            }).collect()
        }).collect()
    };
    let rear=|s:usize,i:usize| (3..=4).contains(&s) && matches!(i,0|1|6|7|8|9|14|15);
    let window=|s:usize,i:usize| ((s==5 || s==6) && matches!(i,0|1|6|7)) || (s==7 && (1..=6).contains(&i));
    let outer=mk_rings(1.);
    skin(m,f,&outer,|s,j| {
        let i=j/2;
        if rear(s,i) {return None}
        if window(s,i) {
            // The side opening keeps the pilot visible under the brow.
            return if s==5 || s==6 {None}else{Some(GLASS_HI)}
        }
        if s == 6 && (i == 2 || i == 5) { return Some(GLASS_HI); }
        if s == 6 && (i == 8 || i == 15) { return Some(GLASS); }
        if s == 7 && (i == 0 || i == 7) { return Some(GLASS); }
        if s == 8 && (1..=6).contains(&i) { return Some(GLASS); }
        if (s == 8 || s == 9) && (i == 8 || i == 15) { return Some(GLASS_HI); }
        if i == 11 || i == 12 { return Some(DARK); }
        if (s <= 2 && (i == 0 || i == 1 || i == 6 || i == 7)) || ((1..=7).contains(&s) && (i == 8 || i == 15))
            || (s <= 6 && (i == 3 || i == 4)) { return Some(WHITE); }
        Some(RED)
    }, [Some(RED),Some(RED)]);
    doors(m,f,&outer,age);

    let inner = mk_rings(0.94);
    loft(m, f, &inner[3..=8], true, |s, i| (!rear(s+3,i/2) && !window(s+3,i/2)).then_some(CHARCOAL), None, None);

    let mb = |m: &mut Mesh, a: P3, b: P3, r: f64| beam(m, f.p(a.0, a.1, a.2), f.p(b.0, b.1, b.2), r, DARK);
    for &i in &[4usize, 12] {
        for s in 4..8 { mb(m, outer[s][i], outer[s + 1][i], 0.024); }
        mb(m, outer[8][i], outer[9][i], 0.022);
    }
    mb(m, outer[7][8], outer[8][8], 0.022);
    mb(m, outer[8][8], outer[9][8], 0.020);
    for &s in &[5usize, 7] {
        for &i in &[0usize,1,2,3,12,13,14,15] { mb(m, outer[s][i], outer[s][(i + 1) % 32], 0.022); }
    }

    fbox(m, f, -0.78, 0.78, 0.92, 0.98, -0.18, 2.38, CHARCOAL, true);
    fbox(m, f, -0.78, 0.78, 0.98, 2.28, -0.22, -0.14, CHARCOAL, true);
    fbox(m, f, -0.56, 0.56, 0.98, 1.48, 2.02, 2.40, CHARCOAL, true);
    fbox(m, f, -0.60, 0.60, 1.46, 1.53, 1.94, 2.42, DARK, true);
    fbox(m, f, -0.13, 0.13, 0.98, 1.36, 1.38, 2.04, DARK, true);
    fbox(m, f, -0.44, -0.12, 1.24, 1.43, 1.98, 2.03, CYAN, true);
    fbox(m, f,  0.12,  0.44, 1.24, 1.43, 1.98, 2.03, CYAN, true);

    type Crew = (f64, f64, [f32; 3], [f32; 3], bool);
    let crew: [Crew; 4] = [
        ( 0.36, 1.44, RED, WHITE, true),  (-0.36, 1.44, NAVY, RED, true),
        ( 0.38, 0.48, AMBER, DARK, false), (-0.38, 0.48, CYAN, WHITE, false),
    ];
    for &(ox, oz, jkt, hlm, pilot) in &crew {
        fbox(m, f, ox - 0.21, ox + 0.21, 0.98, 1.10, oz - 0.14, oz + 0.24, DARK, true);
        fbox(m, f, ox - 0.20, ox + 0.20, 1.10, 1.72, oz - 0.16, oz - 0.08, DARK, true);
        let guest=usize::from(ox<0.);
        if !pilot && (outside[guest] || super::fans::charter::exit_age(age,guest)>=super::fans::charter::STAND) {continue}
        let tr: Vec<Vec<P3>> = [(1.10, 0.16, 0.10), (1.36, 0.19, 0.12), (1.56, 0.15, 0.10)].iter().map(|&(y, rx, rz)| {
            (0..6).map(|i| { let a = i as f64 * TAU / 6.0; (ox + rx * a.cos(), y, oz + 0.02 - rz * a.sin()) }).collect()
        }).collect();
        loft(m, f, &tr, false, |_, _| Some(jkt), Some(jkt), Some(jkt));
        sphere(m, f, (ox, 1.72, oz + 0.03), (0.115, 0.125, 0.130), 4, 8, |st_i, sl_i| {
            if (st_i == 1 || st_i == 2) && (sl_i == 5 || sl_i == 6) { GLASS } else { hlm }
        });
        if pilot {
            beam(m, f.p(ox, 0.98, oz + 0.36), f.p(ox, 1.38, oz + 0.24), 0.015, STEEL);
            beam(m, f.p(ox + 0.16, 1.48, oz + 0.04), f.p(ox + 0.02, 1.36, oz + 0.24), 0.042, jkt);
            beam(m, f.p(ox - 0.16, 1.48, oz + 0.04), f.p(ox - 0.16, 1.24, oz + 0.22), 0.042, jkt);
        } else {
            beam(m, f.p(ox - 0.15, 1.42, oz + 0.06), f.p(ox + 0.15, 1.22, oz + 0.18), 0.040, jkt);
        }
    }
}

fn turbine_and_tail(m: &mut Mesh, f: &Frame) {
    let dog: [(f64, f64, f64, f64); 8] = [
        (-1.72, 2.20, 2.48, 0.26), (-1.20, 2.22, 2.66, 0.40), (-0.55, 2.24, 2.74, 0.50),
        ( 0.08, 2.24, 2.76, 0.52), ( 0.48, 2.24, 2.70, 0.48), ( 0.80, 2.24, 2.56, 0.38),
        ( 1.00, 2.22, 2.42, 0.24), ( 1.12, 2.20, 2.34, 0.10),
    ];
    let dr: Vec<Vec<P3>> = dog.iter().map(|&(z, yb, yt, rx)| {
        let (cy, hy) = (0.5 * (yb + yt), 0.5 * (yt - yb));
        (0..10).map(|i| {
            let a = i as f64 * TAU / 10.0;
            (rx * a.cos(), cy + hy * a.sin(), z)
        }).collect()
    }).collect();
    skin(m, f, &dr, |s, i| {
        if (s == 1 || s == 2) && (i == 0 || i == 4) { Some(DARK) }
        else if i == 9 || i == 5 { Some(WHITE) } else { Some(RED) }
    }, [Some(DARK),Some(RED)]);

    for &sx in &[-1.0f64, 1.0] {
        let ir: Vec<Vec<P3>> = [(0.10, 0.12), (0.58, 0.13), (0.86, 0.11)].iter().map(|&(z, r)| {
            (0..8).map(|i| {
                let a = i as f64 * TAU / 8.0;
                (sx * 0.42 + r * 0.85 * a.cos(), 2.48 + r * a.sin(), z)
            }).collect()
        }).collect();
        loft(m, f, &ir, false, |s, _| Some(if s == 1 { STEEL } else { RED }), Some(RED), Some(CHARCOAL));
    }

    let ex: Vec<Vec<P3>> = [(-2.18, 2.44, 0.145), (-1.92, 2.41, 0.155), (-1.58, 2.38, 0.165)].iter().map(|&(z, y, r)| {
        (0..10).map(|i| { let a = i as f64 * TAU / 10.0; (r * a.cos(), y + r * a.sin(), z) }).collect()
    }).collect();
    loft(m, f, &ex, false, |s, _| Some(if s == 0 { STEEL } else { DARK }), Some(CHARCOAL), None);

    let boom: [(f64, f64, f64, f64); 7] = [
        (-6.58, 2.02, 0.13, 0.15), (-5.90, 2.01, 0.16, 0.18), (-5.00, 1.99, 0.20, 0.22),
        (-4.00, 1.97, 0.25, 0.26), (-3.00, 1.95, 0.30, 0.31), (-2.15, 1.93, 0.36, 0.35),
        (-1.52, 1.92, 0.40, 0.36),
    ];
    let br: Vec<Vec<P3>> = boom.iter().map(|&(z, cy, rx, ry)| {
        (0..10).map(|i| { let a = i as f64 * TAU / 10.0; (rx * a.cos(), cy + ry * a.sin(), z) }).collect()
    }).collect();
    skin(m, f, &br, |s, i| {
        if s == 0 { Some(WHITE) } else if s == 1 { Some(AMBER) }
        else if i == 0 || i == 4 || i == 5 || i == 9 { Some(WHITE) } else { Some(RED) }
    }, [Some(RED),None]);

    let df: Vec<Vec<P3>> = [(-6.45, 2.15, 0.07), (-4.00, 2.21, 0.11), (-1.62, 2.27, 0.16)].iter().map(|&(z, y, w)| {
        vec![(w, y, z), (w * 0.6, y + 0.09, z), (-w * 0.6, y + 0.09, z), (-w, y, z)]
    }).collect();
    loft(m, f, &df, false, |_, _| Some(WHITE), Some(DARK), Some(DARK));

    let hs: Vec<Vec<P3>> = [-1.14_f64, -0.55, 0.0, 0.55, 1.14].iter().map(|&x| {
        let c = 0.52 - 0.10 * (x.abs() / 1.14);
        let t = 0.065;
        FOIL.iter().map(|&(tu, tv)| (x, 1.98 + tu * t, -4.85 + tv * c)).collect()
    }).collect();
    loft(m, f, &hs, false, |_, i| Some(if i == 4 || i == 5 { WHITE } else { RED }), Some(RED), Some(RED));
    for &(sx, nav) in &[(-1.0f64, RED), (1.0, GREEN)] {
        fbox(m, f, sx * 1.12 - 0.025, sx * 1.12 + 0.025, 1.76, 2.24, -5.18, -4.64, WHITE, true);
        fbox(m, f, sx * 1.12 - 0.032, sx * 1.12 + 0.032, 1.96, 2.04, -4.68, -4.58, nav, true);
    }

    let vf: Vec<Vec<P3>> = [(0.92, -6.72, 0.42), (1.72, -6.54, 0.66), (2.06, -6.48, 0.78),
                            (2.58, -6.72, 0.66), (2.94, -6.92, 0.52)].iter().map(|&(y, zc, c)| {
        FOIL.iter().map(|&(tu, tv)| (tu * 0.11, y, zc + tv * c)).collect()
    }).collect();
    loft(m, f, &vf, false, |s, _| Some(if s == 2 { WHITE } else { RED }), Some(DARK), Some(WHITE));
    cyl_y(m, f, 0.0, -6.90, &[(2.93, 0.045), (3.02, 0.030)], 8, RED, true);
    beam(m, f.p(0.0, 0.94, -6.62), f.p(0.0, 0.62, -6.88), 0.022, STEEL);
    beam(m, f.p(0.0, 0.62, -6.88), f.p(0.0, 1.24, -6.36), 0.020, STEEL);
}

fn rotors(m: &mut Mesh, f: &Frame, time: f64) {
    let (mx, mz) = (0.0, 0.08);
    cyl_y(m, f, mx, mz, &[(2.62, 0.25), (2.88, 0.14), (2.94, 0.065), (3.22, 0.055)], 10, DARK, true);
    cyl_y(m, f, mx, mz, &[(2.95, 0.19), (2.99, 0.19)], 10, STEEL, true);
    cyl_y(m, f, mx, mz, &[(3.01, 0.19), (3.05, 0.19)], 10, DARK, true);
    cyl_y(m, f, mx, mz, &[(3.18, 0.24), (3.27, 0.22), (3.35, 0.12), (3.38, 0.02)], 10, RED, true);

    let main_ang = time * 26.0;
    for k in 0..3 {
        let a = main_ang + k as f64 * TAU / 3.0;
        let (ca, sa) = (a.cos(), a.sin());
        let d = (ca, 0.042, sa);
        let pitch = 0.14_f64;
        let (pc, ps) = (pitch.cos(), pitch.sin());
        let v = (-sa * pc, ps, ca * pc);
        let u = (sa * ps, pc, -ca * ps);
        let hub = (mx, 3.24, mz);
        beam(m, f.p(mx + 0.08 * ca, 3.24, mz + 0.08 * sa), f.p(mx + 0.56 * ca, 3.26, mz + 0.56 * sa), 0.046, DARK);
        let la = a + 0.34;
        beam(m, f.p(mx + 0.16 * la.cos(), 3.03, mz + 0.16 * la.sin()),
             f.p(mx + 0.34 * ca - 0.11 * sa, 3.22, mz + 0.34 * sa + 0.11 * ca), 0.015, STEEL);
        let st = [(0.52, 0.18, 0.065), (0.95, 0.35, 0.055), (3.95, 0.35, 0.048),
                  (4.55, 0.35, 0.044), (4.96, 0.33, 0.038), (5.34, 0.24, 0.026)];
        let rings: Vec<Vec<P3>> = st.iter().map(|&(r, ch, th)| {
            let ctr = add(hub, mul(d, r));
            FOIL.iter().map(|&(tu, tv)| add(ctr, add(mul(u, tu * th), mul(v, tv * ch)))).collect()
        }).collect();
        loft(m, f, &rings, false, |s, _| {
            Some(match s { 3 => WHITE, 4 => RED, _ => DARK })
        }, Some(DARK), Some(RED));
    }

    let tb: Vec<Vec<P3>> = [(-0.26, 0.095), (-0.12, 0.13), (0.12, 0.11)].iter().map(|&(x, r)| {
        (0..8).map(|i| { let a = i as f64 * TAU / 8.0; (x, 2.02 + r * a.cos(), -6.58 + r * a.sin()) }).collect()
    }).collect();
    loft(m, f, &tb, false, |_, _| Some(DARK), Some(STEEL), Some(RED));
    let tail_ang = time * 56.0;
    for k in 0..2 {
        let a = tail_ang + k as f64 * PI;
        let (ca, sa) = (a.cos(), a.sin());
        let d = (0.0, ca, sa);
        let (u, v) = ((-1.0, 0.0, 0.0), (0.0, -sa, ca));
        let ctr0 = (-0.28, 2.02, -6.58);
        let st = [(0.08, 0.10, 0.028), (0.58, 0.15, 0.024), (0.74, 0.15, 0.020), (0.90, 0.12, 0.014)];
        let rings: Vec<Vec<P3>> = st.iter().map(|&(r, ch, th)| {
            let ctr = add(ctr0, mul(d, r));
            FOIL.iter().map(|&(tu, tv)| add(ctr, add(mul(u, tu * th), mul(v, tv * ch)))).collect()
        }).collect();
        loft(m, f, &rings, false, |s, _| Some(match s { 1 => WHITE, 2 => RED, _ => DARK }), Some(STEEL), Some(RED));
    }
}

fn skids_and_basket(m: &mut Mesh, f: &Frame) {
    for &sx in &[-1.0f64, 1.0] {
        let x = sx * 1.14;
        let pts = [
            (x, 0.052, -1.72), (x, 0.052, -0.58), (x, 0.052, 0.50), (x, 0.052, 1.55),
            (x, 0.052, 2.42), (x, 0.095, 2.72), (x, 0.20, 2.94), (x, 0.37, 3.10),
        ];
        tube_along(m, f, &pts, &[0.052; 8], 6, DARK);
        fbox(m, f, x - 0.22, x + 0.22, 0.008, 0.048, -1.55, -0.45, CHARCOAL, true);
        fbox(m, f, x - 0.23, x + 0.23, 0.036, 0.056, -1.56, -1.46, RED, true);
    }
    for &(z, ytop) in &[(1.36, 0.92), (-0.58, 1.04)] {
        let arch = [
            (-1.14, 0.06, z), (-1.04, 0.42, z), (-0.74, ytop, z),
            ( 0.74, ytop, z), ( 1.04, 0.42, z), ( 1.14, 0.06, z),
        ];
        for w in arch.windows(2) {
            beam(m, f.p(w[0].0, w[0].1, w[0].2), f.p(w[1].0, w[1].1, w[1].2), 0.044, DARK);
        }
    }

    // One rack per door, aft of the step. Each pair comes out on
    // its owner's side. The outer lip sits below the sliding door.
    for side in [-1.,1.] {
        let x=side*1.17;
        fbox(m,f,x-0.169,x+0.169,0.523,0.577,-1.99,-0.16,DARK,true);
        for dz in [-1.85,-0.58,-0.22] {
            beam(m,f.p(x,0.55,dz),f.p(side*1.14,0.08,dz.max(-1.68)),0.026,STEEL);
            for d in [-1.,1.] {
                let a=x+d*0.156;
                beam(m,f.p(a,0.55,dz),f.p(a,0.759,dz),0.018,STEEL);
            }
        }
        for d in [-1.,1.] {
            let a=x+d*0.156;
            beam(m,f.p(a,0.754,-1.97),f.p(a,0.754,-0.20),0.022,WHITE);
            fbox(m,f,a-0.012,a+0.012,0.563,0.67,-1.95,-0.19,RED_DK,true);
        }
    }

    cyl_y(m, f, 0.0, 2.86, &[(0.66, 0.11), (0.82, 0.12), (0.92, 0.08)], 8, DARK, true);
    fbox(m, f, -0.07, 0.07, 0.70, 0.80, 2.94, 2.99, GLASS_HI, true);
    fbox(m, f, -0.012, 0.012, 2.26, 2.48, 1.88, 2.04, DARK, true);
    fbox(m, f, -0.012, 0.012, 0.72, 0.92, 2.52, 2.70, DARK, true);
    beam(m, f.p(0.24, 1.24, 3.22), f.p(0.24, 1.24, 3.60), 0.010, STEEL);
    beam(m, f.p(0.0, 2.26, -3.20), f.p(0.0, 2.74, -3.45), 0.009, DARK);
    beam(m, f.p(0.0, 0.88, 0.10), f.p(0.0, 0.58, -0.02), 0.010, DARK);
}

pub(super) fn helicopter(m: &mut Mesh, f: &Frame, time: f64, age:f64, outside:[bool;2]) {
    fuse_and_cockpit(m, f, outside,age);
    turbine_and_tail(m, f);
    // Park one blade over the tail, clear of both doors. Ease the
    // correction into the run-down so the blades stay continuous.
    let t=age.min(1.4);
    let offset=(-PI*0.5-(time-age+0.7)*26.+PI/3.).rem_euclid(TAU/3.)-PI/3.;
    let trim=offset*guns_core::math::smoothstep(t,0.,1.4)/26.;
    rotors(m,f,time-age+t*(1.-t/2.8)+trim);
    skids_and_basket(m, f);
}
