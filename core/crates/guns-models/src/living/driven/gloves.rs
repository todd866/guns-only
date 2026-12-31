//! Sleeves run one unit along local Z. Round ends overlap at the elbow.
use super::*;

const STRIPE: Ink = ink([0.86,0.083,0.014],Stuff::Inside);
const GRIP: Ink = ink([0.012,0.016,0.021],Stuff::Inside);

pub fn sleeve(lower:bool) -> Solid {
    let mut s = Solid::default();
    let cloth = own(1.,Stuff::Inside);
    if lower {
        s.tube(&[[-0.14,0.,0.08,0.08],[-0.05,0.,0.175,0.17],[0.19,0.,0.19,0.177],
            [0.48,0.,0.158,0.147],[0.54,0.,0.168,0.16],[0.61,0.,0.144,0.137],
            [0.69,0.,0.15,0.15],[0.72,0.,0.15,0.15],[0.75,0.,0.141,0.142],
            [0.79,0.,0.132,0.133],[0.82,0.,0.138,0.139],[0.91,0.,0.134,0.138],
            [0.94,0.,0.12,0.122],[1.04,0.,0.108,0.11]],16,|_,_| own(1.,Stuff::Cuff));
    } else {
        s.tube(&[[-0.18,0.,0.087,0.09],[-0.05,0.,0.227,0.23],[0.16,0.,0.237,0.23],
            [0.25,0.,0.23,0.225],[0.32,0.,0.215,0.212],[0.72,0.,0.187,0.18],
            [0.94,0.,0.183,0.183],[1.12,0.,0.107,0.105]],12,
            |t,_| if (0.28..0.45).contains(&t) { STRIPE } else { cloth });
    }
    s
}

// The local Y axis runs along the rim. Sweep a single skin along each
// digit, averaging the two tangents over the joints. Dimensions in mm.
fn digit(s: &mut Solid, h: f32, path: &[[f32;4]], sides: u32, cloth: Ink) {
    use super::super::shape::{cross,sub,unit};
    let at = |i:usize| {
        let [x,y,z,_] = path[i];
        [h*x,y,z]
    };
    for (i,p) in path.iter().enumerate() {
        let axis = unit(sub(at((i+1).min(path.len()-1)),at(i.saturating_sub(1))));
        let across = unit(cross(axis,[0.,1.,0.]));
        let up = cross(axis,across);
        let paint = if i<4 { cloth } else { GRIP };
        let start = s.corners.len() as u32;
        for k in 0..sides {
            let (a,b) = (core::f32::consts::TAU*k as f32/sides as f32).sin_cos();
            let n:[f32;3] = core::array::from_fn(|j| a*up[j]+b*across[j]);
            let point = core::array::from_fn(|j| (at(i)[j]+p[3]*n[j])*0.001);
            s.corner(point,n,&paint,Joint::Fixed);
        }
        if i>0 {
            for k in 0..sides {
                let (a,b) = (start+k,start+(k+1)%sides);
                s.indices.extend([a-sides,b-sides,b,a-sides,b,a]);
            }
        }
        if i+1==path.len() {
            for k in 1..sides-1 { s.indices.extend([start,start+k,start+k+1]); }
        }
    }
}

pub fn glove(h:f32) -> Solid {
    let mut s = Solid::default();
    let cloth = own(1.,Stuff::Gauntlet);
    // Taper at the gauntlet, then flare over the metacarpals. The palm
    // stops behind the wheel so there is space between curled fingers.
    s.tube(&[[-0.089,-0.004,0.029,0.030],[-0.082,-0.004,0.036,0.037],
        [-0.069,-0.003,0.037,0.039],[-0.061,-0.002,0.034,0.037],
        [-0.049,0.,0.036,0.042],[-0.036,0.002,0.039,0.047],
        [-0.026,0.003,0.037,0.046],[-0.016,0.002,0.028,0.039]],14,|_,_|cloth);
    for (y,r,reach) in [(32.,11.2,1.),(10.,11.6,3.),(-12.,10.8,1.),(-32.,9.4,-3.)] {
        // Slightly staggered knuckles and progressively shorter fingertips.
        let inset = y*y/370.;
        digit(&mut s,h,&[
            [20.-inset,y,-35.,r],[28.-inset,y,-19.,r*1.10],
            [29.-inset,y,4.,r],[21.-inset,y,21.,r],
            [3.-inset,y,28.+reach,r*0.95],[-15.-inset,y,23.+reach,r*0.86],
            [-22.-inset,y,12.-reach,r*0.54],
        ],6,cloth);
    }
    digit(&mut s,h,&[[-12.,-5.,-52.,15.],[-24.,6.,-42.,16.],
        [-32.,19.,-33.,15.],[-34.,30.,-19.,13.5],[-32.,36.,-3.,12.],
        [-29.,38.,9.,10.5],[-26.,37.,14.,6.]],10,cloth);
    s
}

#[test]
fn fingers_wrap_the_rim_and_match_on_both_hands() {
    let (a,b) = (glove(-1.),glove(1.));
    assert_eq!(a.corners.len(),b.corners.len());
    for (left,right) in a.corners.iter().zip(&b.corners) {
        let [x,y,z] = left.at;
        assert!(b.corners.iter().any(|p| (p.at[0]+x).abs()<1e-5 &&
            (p.at[1]-y).abs()<1e-5 && (p.at[2]-z).abs()<1e-5));
        assert!(right.normal[..3].iter().any(|v| v.abs()>60));
    }
    for y in [-0.032,-0.012,0.010,0.032] {
        assert!(b.corners.iter().any(|p| (p.at[1]-y).abs()<0.006 && p.at[2]>0.030));
    }
}
