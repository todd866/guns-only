//! The trail crew. Rings meet at the same knees and elbows as the walking rig.
use super::*;

// Each row gives height, centre, elliptical radii and the cloth up to the next row.
fn sew<const N: usize>(s: &mut Solid, rows: &[(f32, f32, f32, f32, f32, Ink)]) {
    let rings: Vec<[_; N]> = rows.iter().map(|&(y, x, z, w, d, _)| {
        core::array::from_fn(|i| {
            let (a, b) = (core::f32::consts::TAU * i as f32 / N as f32).sin_cos();
            [x + w * a, y, z + d * b]
        })
    }).collect();
    for (pair, row) in rings.windows(2).zip(rows) {
        s.band(&pair[0], &pair[1], &row.5);
    }
    let middle = rows[rows.len() / 2];
    for i in [0, rows.len() - 1] {
        s.face(&rings[i], [middle.1, middle.0, middle.2], &rows[i].5);
    }
}

// Give both distances the same waist, knee and shoulder motion. The town
// pedestrians and animals keep their original joint numbers.
pub(super) fn rig(mut s: Solid) -> Solid {
    for v in &mut s.corners {
        v.joint[0] = match v.joint[0] {
            0 => 12, 3 => 13, 5 => 14, 6 => 15,
            _ => unreachable!("unexpected trail crew joint"),
        };
    }
    s
}

const COAT: Ink = own(0.96, Stuff::Shell);
const TRIM: Ink = own(0.34, Stuff::Shell);
const NAVY: Ink = ink([0.014,0.033,0.061],Stuff::Dull);
const CANVAS: Ink = ink([0.047,0.081,0.108],Stuff::Dull);
const WOOL: Ink = ink([0.68,0.59,0.42],Stuff::Dull);

// Keep the same silhouette and limb pivots across the TV and Mac distance
// switches. Six points around each section leave room for the visor and pack.
pub(super) fn distant() -> Solid {
    let mut s = Solid::default();
    for h in [-1.,1.] {
        let x = h*0.103;
        s.moves(Joint::Leg { hip: [x,0.86,0.], late: if h>0. {0.5} else {0.} });
        sew::<6>(&mut s,&[
            (0.,x,0.06,0.084,0.154,BLACK), (0.06,x,0.056,0.09,0.163,BLACK),
            (0.18,x,0.,0.086,0.09,NAVY), (0.24,x,0.,0.093,0.1,CANVAS),
            (0.48,x,0.01,0.086,0.092,NAVY), (0.65,x,0.,0.115,0.11,CANVAS),
            (0.87,x,0.,0.096,0.101,NAVY),
        ]);
        s.moves(Joint::Arm { from: [h*0.211,1.40,0.], right:h>0. });
        sew::<6>(&mut s,&[
            (0.79,h*0.31,0.02,0.05,0.07,NAVY), (0.95,h*0.31,0.,0.075,0.078,COAT),
            (1.15,h*0.296,-0.035,0.085,0.089,COAT), (1.34,h*0.25,0.,0.108,0.113,NAVY),
            (1.45,h*0.21,0.,0.065,0.074,NAVY),
        ]);
    }
    s.moves(Joint::Fixed);
    sew::<6>(&mut s,&[
        (0.752,0.,0.,0.265,0.186,COAT), (1.04,0.,0.,0.23,0.151,COAT),
        (1.34,0.,0.,0.28,0.17,NAVY), (1.44,0.,-0.05,0.245,0.2,COAT),
        (1.515,0.,-0.045,0.163,0.146,NAVY),
    ]);
    sew::<6>(&mut s,&[
        (1.48,0.,0.04,0.128,0.135,NAVY), (1.59,0.,0.031,0.157,0.151,NAVY),
        (1.69,0.,0.02,0.167,0.158,COAT), (1.78,0.,0.,0.16,0.154,COAT),
        (1.865,0.,-0.025,0.065,0.072,COAT),
    ]);
    s.skin([6,1], |i,j| {
        let (sn,cs) = ((i as f32-3.)*0.48).sin_cos();
        [0.158*sn,1.591+0.094*j as f32,0.031+0.18*cs]
    },[0.,1.62,0.],&GLASS);
    sew::<6>(&mut s,&[
        (0.87,0.,-0.18,0.15,0.105,NAVY), (0.96,0.,-0.211,0.211,0.153,CANVAS),
        (1.29,0.,-0.21,0.198,0.156,TRIM), (1.38,0.,-0.18,0.146,0.109,NAVY),
    ]);
    s
}

mod garment;
use garment::winter_shell;

/// Articulated snow pants. The cuff lies over the boot, the knee is cut
/// forward, and the folds run from the inside seam towards the outer hip.
fn field_trousers(s: &mut Solid, side: f32) {
    let x = side * 0.103;
    let twill = ink([0.036,0.057,0.076], Stuff::Dull);
    let canvas = ink([0.025,0.039,0.056], Stuff::Dull);
    // Height, depth, half width, half depth and two slopes of the seam.
    let rows = [
        (0.154,-0.005,0.093,0.104, 0.006, 0.012),
        (0.188,-0.004,0.098,0.107, 0.008, 0.010),
        (0.226,-0.012,0.086,0.089,-0.019, 0.013),
        (0.265,-0.008,0.096,0.095,-0.018, 0.022),
        (0.378,-0.008,0.090,0.099, 0.016,-0.014),
        (0.446, 0.012,0.086,0.095, 0.018,-0.023),
        (0.487, 0.023,0.093,0.102,-0.008,-0.018),
        (0.542, 0.014,0.091,0.103,-0.024, 0.021),
        (0.687, 0.000,0.110,0.122, 0.012, 0.015),
        (0.853,-0.009,0.114,0.141, 0.000, 0.000),
    ];
    let rings: [[[f32; 3]; 10]; 10] = rows.map(|(y,z,w,d,slope,rise)| {
        core::array::from_fn(|i| {
            let (u,v) = (core::f32::consts::TAU*i as f32/10.).sin_cos();
            [x+w*u, y+slope*side*u+rise*v, z+d*v]
        })
    });
    for (j,pair) in rings.windows(2).enumerate() {
        let cloth = match j { 0 => &NAVY, 4..=6 => &canvas, _ => &twill };
        s.band(&pair[0], &pair[1], cloth);
    }
    // The pocket follows the flare of the thigh. A folded storm flap
    // overlaps the opening, leaving a narrow shaded lip below it.
    let inside = [x,0.64,0.];
    for (bottom,top,depth,paint) in [(0.552,0.698,0.021,canvas),(0.673,0.72,0.029,NAVY)] {
        let point = |i: u32, j: u32| {
            let t = i as f32 - 1.;
            let y = if j == 0 { bottom+0.012*t*t } else { top };
            let w = 0.091 + 0.122*(y-0.55) - 0.031*t*t;
            [x+side*(w+depth),y-0.01*t,0.069*t-0.012]
        };
        s.skin([2,1],point,inside,&paint);
        for i in [0,2] {
            let a = point(i,0);
            let b = point(i,1);
            let tuck = |[u,v,w]: [f32; 3]| [u-side*(depth+0.012),v,w];
            s.face(&[a,b,tuck(b),tuck(a)],inside,&paint);
        }
    }
    s.face(&rings[0],inside,&NAVY);
    s.face(&rings[9],inside,&twill);
}

pub(super) fn make(detail: u32) -> Solid {
    let mut s = Solid::default();
    let leather = ink([0.17,0.080,0.034],Stuff::Dull);
    let ochre = ink([0.77,0.30,0.035],Stuff::Paint);
    let nickel = ink([0.54,0.57,0.58],Stuff::Paint);
    let web = ink([0.023,0.025,0.027],Stuff::Dull);
    for h in [-1.,1.] {
        let x = h*0.103;
        s.moves(Joint::Leg { hip: [x,0.86,0.], late: if h > 0. { 0.5 } else { 0. } });
        // Raised toe, heel counter, stacked midsole and a fitted gaiter.
        sew::<12>(&mut s,&[
            (0.,x,0.056,0.074,0.145,BLACK),(0.028,x,0.057,0.085,0.165,BLACK),
            (0.039,x,0.057,0.085,0.166,leather),(0.051,x,0.057,0.084,0.162,BLACK),
            (0.082,x,0.052,0.083,0.156,leather),(0.109,x,0.032,0.078,0.126,leather),
            (0.155,x,-0.005,0.073,0.082,web),(0.196,x,-0.009,0.082,0.084,web),
        ]);
        // Lace across the tongue, alternating the side that passes over.
        for i in 0..3 {
            let y = 0.101+0.017*i as f32;
            let z = 0.166-0.024*i as f32;
            let w = if i % 2 == 0 { 0.036 } else { -0.036 };
            s.limb([x-w,y,z],[x+w,y+0.017,z-0.024],[0.004;2],&WOOL);
        }
        field_trousers(&mut s, h);
        s.moves(Joint::Arm { from: [h*0.211,1.40,0.],right:h>0. });
        sew::<10>(&mut s,&[
            (0.778,0.309*h,0.024,0.032,0.039,NAVY),(0.81,0.311*h,0.021,0.052,0.076,NAVY),
            (0.884,0.31*h,0.,0.059,0.073,web),(0.919,0.306*h,-0.003,0.056,0.059,NAVY),
        ]);
        sew::<7>(&mut s,&[
            (0.836,0.269*h,0.081,0.013,0.016,NAVY),
            (0.853,0.271*h,0.08,0.024,0.028,NAVY),
            (0.889,0.289*h,0.053,0.028,0.032,NAVY),
            (0.903,0.301*h,0.036,0.019,0.023,web),
        ]);
        let cuff_tab_mm = [318., 340.];
        let [inner, outer] = cuff_tab_mm.map(|x| (x / 1000.) * h);
        s.limb([inner,0.941,-0.075],[outer,0.942,-0.067],[0.013;2],&ochre);
    }
    s.moves(Joint::Fixed);
    winter_shell(&mut s, detail);
    sew::<16>(&mut s,&[
        (1.446,0.,0.034,0.104,0.113,NAVY),(1.492,0.,0.046,0.121,0.131,CANVAS),
        (1.526,0.,0.053,0.113,0.133,NAVY),(1.578,0.,0.045,0.123,0.145,NAVY),
        (1.635,0.,0.02,0.13,0.149,web),(1.682,0.,0.013,0.136,0.149,NAVY),
        (1.699,0.,0.01,0.148,0.156,COAT),(1.757,0.,0.,0.148,0.153,TRIM),
        (1.77,0.,0.,0.141,0.147,COAT),(1.815,0.,-0.012,0.125,0.127,COAT),
        (1.853,0.,-0.026,0.078,0.086,COAT),(1.867,0.,-0.031,0.034,0.042,COAT),
    ]);
    // The elastic runs downhill from the goggle temples to a double slider
    // at the nape. A turned-up rim catches light above the band.
    let band = |i:u32, y:f32, r:f32| {
        let angle = 1.316 + (core::f32::consts::TAU-2.632) * i as f32 / 20.;
        let (sn,cs)=angle.sin_cos();
        [sn*r,y+0.021*cs,0.011+cs*(r+0.014)]
    };
    let centre = [0.,1.645,0.];
    for (y,h,r,mat) in [(1.631,0.055,0.143,web),(1.646,0.017,0.146,WOOL)] {
        s.skin([20,1], |i,j|band(i,y+j as f32*h,r),centre,&mat);
    }
    for h in [-1.,1.] {
        let x = h*0.038;
        s.block([x-0.014,1.602,-0.155],[x+0.014,1.669,-0.137],&web);
        s.block([x-0.006,1.609,-0.158],[x+0.006,1.66,-0.155],&nickel);
    }
    sew::<16>(&mut s,&[
        (1.689,0.,0.009,0.145,0.164,TRIM),(1.696,0.,0.008,0.157,0.168,COAT),
        (1.745,0.,0.,0.155,0.163,TRIM),(1.759,0.,0.,0.146,0.152,TRIM),
    ]);
    // Continuous curved lens over a wider gasket. Crown the middle so the
    // reflected horizon bends over the eyes rather than jumping at each facet.
    let lens = ink([0.036,0.15,0.21],Stuff::Glass);
    for (rim,finish) in [(true,web),(false,lens)] {
        let steps = if detail > 0 { 32 } else { 18 };
        let rows = if rim { 1 } else if detail > 0 { 6 } else { 3 };
        s.skin([steps,rows], |i,j| {
            let a = (2.*i as f32/steps as f32-1.)*if rim {1.43} else {1.32};
            let (sn,cs) = a.sin_cos();
            let lip = if rim {0.} else {0.007};
            let bottom = 1.568 + 0.036*(1.-sn.abs()*3.6).max(0.) + 0.02*sn*sn + lip;
            let top = 1.691-0.024*sn*sn-lip;
            let t = j as f32/rows as f32;
            let bulge = lip*(1.+5.*t*(1.-t));
            [sn*(0.15+bulge*0.45),bottom+(top-bottom)*t,0.033+cs*(0.174+bulge)]
        },centre,&finish);
    }
    for h in [-1.,1.] {
        // Insulated ear cups sit behind the visor hinge.
        sew::<8>(&mut s,&[
            (1.538,h*0.124,-0.012,0.019,0.035,NAVY),
            (1.556,h*0.13,-0.012,0.033,0.065,TRIM),
            (1.619,h*0.13,-0.006,0.034,0.07,web),
            (1.643,h*0.126,0.,0.025,0.053,web),
        ]);
        // Shoulder harness follows the rounded chest instead of cutting through it.
        let strap = [[0.144,1.041,0.119],[0.15,1.217,0.154],[0.145,1.349,0.153],
                     [0.151,1.442,0.108],[0.154,1.466,0.],[0.149,1.422,-0.159],[0.127,1.34,-0.293]];
        s.skin([3,6], |i,j| {
            let [x,y,z]=strap[j as usize];
            let across=i as f32/3.-0.5;
            let round=0.008*(1.-4.*across*across);
            [(x+0.045*across)*h,y+if j==4 {round} else {0.},
             z+z.signum()*(round-0.018*across)]
        },[0.,1.21,0.],&web);
        s.block([h*0.148-0.025,1.17,0.15],[h*0.148+0.025,1.204,0.17],&nickel);
        s.limb([h*0.045,0.915,0.163],[h*0.149,1.015,0.109],[0.009;2],&NAVY);
    }
    let zip = [(0.788,0.175),(0.85,0.174),(0.994,0.155),(1.045,0.146),
               (1.072,0.152),(1.223,0.184),(1.32,0.172),(1.368,0.153),(1.46,0.126)];
    s.skin([1,8], |i,j| {
        let (y,z)=zip[j as usize];
        [i as f32*0.016-0.008,y,z]
    },[0.,1.1,0.],&web);
    s.block([-0.016,1.276,0.18],[0.016,1.345,0.194],&ochre);
    // A roll-top rescue pack. The compression straps follow the back panel
    // at each station so the buckles stay on the cloth through torso twist.
    // Rounded outer stash pocket with a bound mouth and a pale mountain patch.
    const POCKET_DEPTH: f32 = 318. / 1000.;
    sew::<10>(&mut s,&[
        (0.934,0.,-0.308,0.086,0.035,NAVY),(0.966,0.,-0.325,0.127,0.058,CANVAS),
        (1.083,0.,-0.328,0.131,0.063,CANVAS),(1.134,0.,-0.319,0.128,0.063,web),
        (1.149,0.,-POCKET_DEPTH,0.126,0.059,TRIM),
    ]);
    let back = [0.,1.1,-0.25];
    let panel = |x:f32,y:f32| [x,y,-0.394+0.94*x*x+0.28*(y-1.083).abs()*0.4];
    for (left,peak,right,height,mat) in [(-0.079,-0.018,0.032,1.107,WOOL),(0.008,0.041,0.08,1.08,COAT)] {
        s.face(&[panel(left,1.022),panel(peak,height),panel(right,1.022)],back,&mat);
    }
    for h in [-1.,1.] {
        let path = [[0.147,0.932,-0.294],[0.126,1.052,-0.354],[0.106,1.141,-0.369],
                    [0.093,1.211,-0.34],[0.108,1.301,-0.322],[0.111,1.363,-0.253]];
        for edge in path.windows(2) {
            let [a,b]=[edge[0],edge[1]].map(|[x,y,z]|[h*x,y,z]);
            s.limb(a,b,[0.014;2],&web);
        }
        let x = h*0.1;
        s.block([x-0.024,1.139,-0.382],[x+0.024,1.195,-0.353],&nickel);
        s.block([x-0.015,1.15,-0.385],[x+0.015,1.185,-0.379],&web);
        s.limb([x,1.143,-0.378],[x+h*0.026,1.056,-0.363],[0.009;2],&ochre);
    }
    // Flask on the left, clipped radio on the right. The aerial stays
    // outside the folded hood. Both travel with the pack, never the arms.
    sew::<10>(&mut s,&[
        (0.967,-0.169,-0.237,0.047,0.049,web),(1.067,-0.172,-0.238,0.048,0.053,TRIM),
        (1.088,-0.172,-0.238,0.049,0.054,nickel),(1.176,-0.172,-0.238,0.042,0.045,nickel),
        (1.201,-0.172,-0.238,0.026,0.028,web),(1.232,-0.172,-0.238,0.03,0.03,web),
    ]);
    s.block([0.141,1.045,-0.286],[0.207,1.209,-0.196],&web);
    s.block([0.143,1.085,-0.289],[0.208,1.115,-0.195],&TRIM);
    s.limb([0.186,1.206,-0.246],[0.198,1.394,-0.242],[0.008,0.004],&web);
    s.block([0.156,1.173,-0.29],[0.193,1.188,-0.286],&ochre);
    if detail > 0 {
        for i in 0..6 {
            let y=1.128+0.006*i as f32;
            s.block([0.15,y,-0.289],[0.198,y+0.003,-0.285],&CANVAS);
        }
        for h in [-1.,1.] {
            for i in 0..12 {
                let x=h*(0.004+i as f32*0.007);
                s.limb(panel(x,1.116),panel(x+h*0.004,1.116),[0.0013;2],&WOOL);
            }
        }
    }
    s
}

#[test]
fn both_trail_distances_keep_the_same_gear_and_joint_centres() {
    let model = super::model(Shape::Explorer);
    for mesh in [&model.near, &model.far] {
        let gear = |joint, low: f32, high: f32| mesh.corners.iter()
            .filter(move |c| c.joint[0] == joint && (low..=high).contains(&c.at[1]));
        println!("{} trail triangles",mesh.indices.len()/3);
        for side in [-1.,1.] {
            let foot = gear(13,0.,0.06).find(|c| c.at[0]*side > 0.06 && c.at[2] > 0.18).expect("boot toe");
            assert_eq!(foot.pivot,[0.103*side,0.86,0.]);
            let sleeve = gear(if side>0. {14} else {15},0.9,1.4).next().unwrap();
            assert_eq!(sleeve.pivot,[0.211*side,1.4,0.]);
        }
        assert!(gear(12,0.93,1.37).any(|c| c.at[2] < -0.34), "pack");
        assert!(gear(12,1.74,1.88).any(|c| c.joint[1] == 255), "team colour on head");
        assert!(gear(12,1.57,1.7).any(|c| c.at[2] > 0.19), "goggles");
        assert!(mesh.corners.iter().all(|c| (12..=15).contains(&c.joint[0])));
    }
}

#[test]
fn reconstructed_shell_keeps_each_sleeve_on_its_own_shoulder() {
    let mut s = Solid::default();
    winter_shell(&mut s, 0);
    let mut seen = [false; 3];
    for triangle in s.indices.as_chunks::<3>().0 {
        let a = s.corners[triangle[0] as usize].joint[0];
        for &index in triangle {
            let v = &s.corners[index as usize];
            assert_eq!(v.joint[0], a);
            let [x,y,z] = v.at;
            assert!(x.abs() < 0.43 && (0.71..1.55).contains(&y) && (-0.4..0.2).contains(&z));
            let n = v.normal[..3].iter().map(|&x| i32::from(x).pow(2)).sum::<i32>();
            assert!((15_500..16_600).contains(&n));
            match a {
                0 => seen[0] = true,
                5 | 6 => {
                    let side = if a == 5 { 1. } else { -1. };
                    assert!(side*x > 0.1);
                    assert_eq!(v.pivot, [side*0.211,1.4,0.]);
                    seen[usize::from(a-4)] = true;
                }
                _ => panic!("unexpected garment joint"),
            }
        }
    }
    assert_eq!(seen, [true; 3]);
}
