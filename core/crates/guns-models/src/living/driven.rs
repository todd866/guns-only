//! The vehicles that a player drives, and what is in and on them. They are seen from very near, so they have more in
//! them than the traffic has. The wheels are apart, because each turns by itself. The middle of each is on the ground
//! under its centre of weight: see guns-flight/src/car/makes.rs for where the axles are.

use super::shape::{Ink, Joint, Solid, Stuff, ink, own};

const PAINT: Ink = own(1.0, Stuff::Clearcoat);
const DARK: Ink = own(0.55, Stuff::Paint);
const RUBBER: Ink = ink([0.018, 0.018, 0.019], Stuff::Dull);
const IRON: Ink = ink([0.060, 0.058, 0.055], Stuff::Dull);
const STEEL: Ink = ink([0.46, 0.49, 0.50], Stuff::Brushed);
const SEAT: Ink = ink([0.030, 0.030, 0.034], Stuff::Dull);
const PLASTIC: Ink = ink([0.050, 0.050, 0.054], Stuff::Dull);
const GLASS: Ink = ink([0.018, 0.022, 0.026], Stuff::Glass);
const LAMP: Ink = ink([0.75, 0.75, 0.72], Stuff::Lamp);
const TAIL: Ink = ink([0.30, 0.012, 0.010], Stuff::TailLamp);
const AMBER: Ink = ink([0.80, 0.28, 0.010], Stuff::Paint);
const WHITE: Ink = ink([0.62, 0.62, 0.60], Stuff::Paint);
const FACE: Ink = ink([0.46, 0.46, 0.42], Stuff::Dull);

// Fixed panes use the otherwise idle joint pivot for sheet coordinates.
// The rear estate lamp lives in its spoiler. The coupe carries it on glass.
fn road_pane(s: &mut Solid, grid: [u32;2], kind: f32, at: impl Fn(u32,u32)->[f32;3], inside: [f32;3]) {
    let first = s.corners.len();
    s.skin(grid,at,inside,&GLASS);
    let [nx,ny] = grid;
    for (i,c) in s.corners[first..].iter_mut().enumerate() {
        let i = i as u32;
        c.pivot = [(i%(nx+1)) as f32/nx as f32,(i/(nx+1)) as f32/ny as f32,kind];
    }
}

#[test]
fn road_glass_has_a_separate_front_rear_and_two_sides() {
    for (glass,rear) in [(tour::glass(),4.),(north::glass(),7.)] {
        for (kind,count) in [(rear,1),(5.,1),(6.,2)] {
            for (u,v) in [(0.,0.),(0.,1.),(1.,0.),(1.,1.)] {
                assert_eq!(glass.corners.iter().filter(|c| c.pivot==[u,v,kind]).count(),count);
            }
        }
        for c in glass.corners {
            assert!((0.0..=1.).contains(&c.pivot[0]) && (0.0..=1.).contains(&c.pivot[1]));
            assert!([rear,5.,6.].contains(&c.pivot[2]));
        }
    }
}

// Fit the common stitched roll and defroster ducts to this car's dashboard.
// A fixed vertex has a spare pivot. It stores material space only, so the
// windscreen joint and the silhouette remain at the measured positions.
fn dash_skin(s: &mut Solid, grid: [u32;2], at: impl Fn(u32,u32)->[f32;3], inside: [f32;3],
             lip: f32, glass: f32, height: f32) {
    let first = s.corners.len();
    s.skin(grid,at,inside,&ink([0.049,0.056,0.068],Stuff::Fascia));
    for c in &mut s.corners[first..] {
        let [x,y,z] = c.at;
        let depth = (z-lip)/(glass-lip);
        c.pivot = [x,y-height+0.844,0.52+0.39*depth];
        c.color[3] = (255.*(0.57+0.36*depth).clamp(0.35,1.)) as u8;
    }
}

#[test]
fn both_road_dashboard_pads_span_the_demister_and_seam() {
    for cab in [tour::cab(),north::cab()] {
        let pad = cab.corners.iter().filter(|v| v.normal[3]==Stuff::Fascia as i8);
        for axis in [1,2] {
            let seam = if axis==1 {0.844} else {0.756};
            assert!(pad.clone().any(|v|v.pivot[axis]<seam));
            assert!(pad.clone().any(|v|v.pivot[axis]>seam));
        }
        assert!(pad.clone().all(|v|v.joint[0]==0));
    }
}

// The model's existing oval cap supplies the aperture. Aim its normals
// from the actual seat towards the rear quarter without another camera.
fn door_mirror(s: &mut Solid, rim: &[[f32;3]], back: [f32;3], radius: [f32;2], eye_y: f32) {
    use super::shape::unit;
    let first = s.corners.len();
    s.face(rim,back,&ink([1.;3],Stuff::Silvered));
    for c in &mut s.corners[first..] {
        let [x,y,z] = c.at;
        let u = (x-back[0])/radius[0];
        let v = (y-back[1])/radius[1];
        let eye = unit([-0.36-x,eye_y-y,-0.18-z]);
        let rear = unit([0.18*x.signum()+0.46*u,0.25*v-0.045,-1.]);
        let n = unit(core::array::from_fn(|i| eye[i]+rear[i]));
        c.normal[..3].copy_from_slice(&n.map(|a| (127.*a) as i8));
        c.pivot = [u,v,-1.];
    }
}

#[test]
fn road_mirrors_span_both_sides_of_the_horizon_and_the_lane() {
    for electric in [false,true] {
        for (trim,eye_y) in [(tour::trim(electric),1.16),(north::trim(electric),1.10)] {
            for side in [-1.,1.] {
                let mut span = [false;4];
                for c in trim.corners.iter().filter(|c| c.normal[3]==Stuff::Silvered as i8 && c.at[0]*side>0.) {
                    let [x,y,z] = c.at;
                    let [a,b,d,_] = c.normal.map(f32::from);
                    let k = 2.*((x+0.36)*a+(y-eye_y)*b+(z+0.18)*d)/(a*a+b*b+d*d);
                    let back = k*d-z-0.18;
                    assert!(back>0.5);
                    let u = side*(x+0.36-k*a)/back;
                    let v = (y-eye_y-k*b)/back;
                    assert_eq!(c.pivot[2],-1.);
                    span[0] |= u < -0.18;
                    span[1] |= u > 0.51;
                    span[2] |= v < -0.21;
                    span[3] |= v > 0.13;
                }
                assert_eq!(span,[true;4]);
            }
        }
    }
}

/// The same on both sides.
fn both(mut make: impl FnMut(f32)) {
    make(-1.0);
    make(1.0);
}
/// A block that leans on its side of the middle: from `a` out to `b`.
fn side(s: &mut Solid, hand: f32, [a, b]: [f32; 2], [low, high]: [f32; 2], [back, front]: [f32; 2], ink: &Ink) {
    let (a, b) = (a * hand, b * hand);
    s.block([a.min(b), low, back], [a.max(b), high, front], ink);
}
/// Half a ring over a wheel.
fn arch(s: &mut Solid, hand: f32, z: f32, radius: f32, [inner, outer]: [f32; 2], ink: &Ink) {
    const PARTS: usize = 7;
    let rim = |k: usize, r: f32| {
        let (sin, cos) = (core::f32::consts::PI * k as f32 / PARTS as f32).sin_cos();
        [radius * 0.86 + r * sin, z - r * cos]
    };
    for k in 0..PARTS {
        let ([y0, z0], [y1, z1]) = (rim(k, radius), rim(k + 1, radius));
        s.face(&[[inner * hand, y0, z0], [inner * hand, y1, z1], [outer * hand, y1, z1], [outer * hand, y0, z0]], [0.0, 0.0, z], ink);
        let ([y2, z2], [y3, z3]) = (rim(k, radius + 0.07), rim(k + 1, radius + 0.07));
        s.face(&[[outer * hand, y0, z0], [outer * hand, y1, z1], [outer * hand, y3, z3], [outer * hand, y2, z2]], [0.0, y0, z], ink);
    }
}

/// A slab of yellow iron with a seat in it. Everything on it is there to be stood on, tied to or bumped into.
pub fn tug() -> Solid {
    let mut s = Solid::default();
    // The hull between the wheels, the deck behind and the bonnet in front, which slopes so that he can see the hook.
    s.block([-0.66, 0.26, -1.80], [0.66, 0.80, 1.80], &IRON.open(0.5));
    s.slab(&[[-1.88, 0.42, 0.98], [-1.88, 0.92, 0.98], [-0.66, 0.96, 0.98]], &PAINT, &PAINT.open(0.9));
    s.slab(&[[0.52, 0.42, 0.98], [0.52, 1.13, 0.94], [1.30, 1.09, 0.94], [1.76, 0.98, 0.96], [1.88, 0.82, 0.98], [1.88, 0.42, 0.98]], &PAINT, &PAINT.open(0.9));
    // Sills to step on, and the floor.
    both(|h| {
        side(&mut s, h, [0.60, 0.98], [0.40, 0.56], [-0.66, 0.52], &IRON);
        side(&mut s, h, [0.62, 0.96], [0.56, 0.585], [-0.62, 0.48], &STEEL);
        for z in [-1.05, 1.05] {
            arch(&mut s, h, z, 0.52, [0.70, 1.02], &DARK);
        }
        // Black and yellow at the corners.
        for k in 0..4 {
            let x = 0.30 + 0.17 * k as f32;
            s.face(&[[x * h, 0.46, 1.892], [(x + 0.085) * h, 0.46, 1.892], [(x + 0.165) * h, 0.76, 1.892], [(x + 0.08) * h, 0.76, 1.892]], [0.0; 3], &RUBBER);
            s.face(&[[x * h, 0.46, -1.892], [(x + 0.085) * h, 0.46, -1.892], [(x + 0.165) * h, 0.80, -1.892], [(x + 0.08) * h, 0.80, -1.892]], [0.0; 3], &RUBBER);
        }
        // Lamps in cages, and rings to tie it down by.
        s.block([0.74 * h - 0.10, 0.86, 1.74], [0.74 * h + 0.10, 1.04, 1.90], &RUBBER);
        s.block([0.74 * h - 0.075, 0.885, 1.895], [0.74 * h + 0.075, 1.015, 1.91], &LAMP);
        s.block([0.80 * h - 0.09, 0.80, -1.915], [0.80 * h + 0.09, 0.89, -1.885], &TAIL);
        s.limb([0.52 * h, 0.94, -1.55], [0.52 * h, 1.04, -1.55], [0.035, 0.035], &STEEL);
        // Four posts and the rail behind the seat.
        s.limb([0.84 * h, 0.95, -0.74], [0.76 * h, 2.02, -0.70], [0.032, 0.032], &RUBBER);
        s.limb([0.84 * h, 1.10, 0.62], [0.76 * h, 2.02, 0.40], [0.032, 0.032], &RUBBER);
        s.limb([0.80 * h, 1.38, -0.73], [0.0, 1.38, -0.73], [0.022, 0.022], &RUBBER);
        // The seat for whoever comes along is the same as his.
        s.slab(&[[-0.62, 0.62, 0.0], [-0.62, 0.92, 0.0]], &SEAT, &SEAT);
        s.block([0.40 * h - 0.25, 0.74, -0.58], [0.40 * h + 0.25, 0.86, -0.08], &SEAT);
        s.block([0.40 * h - 0.24, 0.86, -0.66], [0.40 * h + 0.24, 1.36, -0.55], &SEAT);
    });
    // The roof, with its lamp.
    s.slab(&[[-0.82, 2.02, 0.84], [-0.80, 2.07, 0.84], [-0.10, 2.10, 0.84], [0.52, 2.07, 0.84], [0.54, 2.02, 0.84]], &PAINT, &PAINT);
    s.face(&[[-0.84, 2.018, -0.82], [0.84, 2.018, -0.82], [0.84, 2.018, 0.54], [-0.84, 2.018, 0.54]], [0.0, 3.0, 0.0], &DARK.open(0.6));
    s.block([-0.10, 2.10, -0.52], [0.10, 2.14, -0.32], &RUBBER);
    s.limb([0.0, 2.14, -0.42], [0.0, 2.29, -0.42], [0.075, 0.055], &AMBER);
    // Thick rubber at both ends, the hook, and the slots in its nose.
    for (z0, z1) in [(1.88, 1.97), (-1.97, -1.88)] {
        s.block([-0.94, 0.30, z0], [0.94, 0.44, z1], &RUBBER);
    }
    for (z0, z1) in [(1.88, 2.10), (-2.10, -1.88)] {
        s.block([-0.14, 0.44, z0], [0.14, 0.50, z1], &STEEL);
        s.block([-0.14, 0.60, z0], [0.14, 0.66, z1], &STEEL);
        s.limb([0.0, 0.42, (z0 + z1) * 0.5 + 0.03 * z0.signum()], [0.0, 0.74, (z0 + z1) * 0.5 + 0.03 * z0.signum()], [0.026, 0.026], &IRON);
    }
    for k in 0..5 {
        let z = 0.70 + 0.11 * k as f32;
        s.face(&[[-0.40, 1.126 - 0.045 * (z - 0.52), z], [0.40, 1.126 - 0.045 * (z - 0.52), z], [0.40, 1.124 - 0.045 * (z - 0.46), z + 0.05], [-0.40, 1.124 - 0.045 * (z - 0.46), z + 0.05]], [0.0; 3], &RUBBER);
    }
    // What is in front of him: a board, three dials and a lever.
    s.slab(&[[0.40, 0.60, 0.80], [0.36, 1.16, 0.78], [0.54, 1.20, 0.78]], &PLASTIC, &PLASTIC);
    for x in [-0.62, -0.40, -0.18] {
        s.face(&[[x - 0.05, 1.04, 0.366], [x + 0.05, 1.04, 0.366], [x + 0.05, 1.13, 0.358], [x - 0.05, 1.13, 0.358]], [0.0, 1.1, 0.6], &FACE);
    }
    s.limb([-0.40, 0.98, 0.37], [-0.40, 1.10, 0.20], [0.025, 0.02], &IRON);
    s.limb([-0.02, 0.60, 0.10], [-0.02, 0.92, 0.02], [0.014, 0.012], &STEEL);
    s.block([-0.05, 0.92, -0.01], [0.01, 0.98, 0.05], &RUBBER);
    s
}

// Die-cast towing mirror. The dark gasket stands proud of the silvered
// face and the shell rolls back into the painted cap. Metres in cab space.
fn towing_mirror(s: &mut Solid, h: f32) {
    let ring = |w:f32, height:f32, depth:f32| {
        [(-0.72,-1.),(0.68,-1.),(1.,-0.78),(1.,0.76),
         (0.68,1.),(-0.76,1.),(-1.,0.82),(-1.,-0.82)].map(|(u,v)| {
            [h*1.166 + u*w, 1.29 + v*height, 0.744 + depth - h*u*w*0.21]
        })
    };
    let glass = ring(0.089,0.119,0.);
    let lip = ring(0.103,0.134,-0.004);
    let seam = ring(0.107,0.137,0.039);
    let cap = ring(0.083,0.115,0.094);
    s.face(&glass,[h*1.166,1.29,0.81],&ink([1.;3],Stuff::Silvered));
    s.band(&glass,&lip,&RUBBER);
    s.band(&lip,&seam,&PLASTIC);
    s.band(&seam,&cap,&PAINT);
    s.face(&cap,[h*1.166,1.29,0.76],&PAINT);
    s.limb([h*1.085,1.231,0.751],[h*1.245,1.231,0.718],[0.005;2],&RUBBER);
}

#[test]
fn both_truck_mirrors_face_back_at_each_detail_level() {
    for close in [true,false] {
        let model = truck(close);
        for side in [-1.,1.] {
            let glass: Vec<_> = model.corners.iter().filter(|c| c.normal[3] == Stuff::Silvered as i8
                && c.at[0]*side > 1.).collect();
            assert!(glass.len() >= 4);
            assert!(glass.iter().all(|c| c.normal[2] < 0 && (1.16..1.42).contains(&c.at[1])));
        }
    }
}

// Sliding rear light, viewed past the two vertical bars of the bed guard.
// Follow the rake and bow of the glass rather than cutting through its centre.
fn rear_slider(s: &mut Solid) {
    let on_glass = |x:f32,t:f32| {
        let u = x / (0.86-0.17*t);
        [x,1.16+0.63*t,-0.738+0.1*t-0.025*(1.-u*u)]
    };
    for x in [-0.212,0.212] {
        s.limb(on_glass(x,0.046),on_glass(x,0.92),[0.012;2],&RUBBER);
    }
    for t in [0.056,0.91] {
        for (x,y) in [(-0.63,-0.21),(-0.21,0.21),(0.21,0.63)] {
            s.limb(on_glass(x,t),on_glass(y,t),[0.011;2],&IRON);
        }
    }
    s.block([0.142,1.395,-0.737],[0.218,1.487,-0.705],&RUBBER);
    s.block([0.151,1.416,-0.741],[0.168,1.471,-0.737],&STEEL);
}

/// The cab, chassis and tailgate of the long-bed pickup.
pub fn truck(close: bool) -> Solid {
    let mut s = Solid::default();
    // Leave the arches open all the way back to the dark wheel wells.
    s.block([-0.64, 0.34, -3.0], [0.64, 0.52, 2.5], &IRON.open(0.35));
    s.block([-0.62, 0.51, 0.96], [0.62, 1.02, 2.59], &DARK);
    both(|h| {
        side(&mut s, h, [0.84, 0.97], [1.14, 1.17], [-3.05, -0.79], &RUBBER);
        // An open-bottom tub. A solid box here puts its underside and
        // the bed wall through the tyre when seen from road level.
        let inner = 0.58*h;
        let wall = 0.84*h;
        let centre = [0.71*h,0.80,-1.98];
        for z in [-2.55,-1.41] {
            s.face(&[[inner,0.70,z],[wall,0.70,z],[wall,0.95,z],[inner,0.95,z]],centre,&IRON);
        }
        s.face(&[[inner,0.70,-2.55],[inner,0.95,-2.55],[inner,0.95,-1.41],[inner,0.70,-1.41]],centre,&IRON);
        s.face(&[[inner,0.95,-2.55],[wall,0.95,-2.55],[wall,0.95,-1.41],[inner,0.95,-1.41]],centre,&IRON);
        for (a,b,y) in [(-3.0,-2.55,0.70),(-2.55,-1.41,0.95),(-1.41,-0.80,0.70)] {
            s.face(&[[wall,y,a],[wall,1.14,a],[wall,1.14,b],[wall,y,b]],[h,0.9,a],&DARK);
        }
        // Flush trim only exposes its outer face. Keep the step and handle in relief.
        let mut strip = |x:f32, lo:f32, hi:f32, a:f32, b:f32, finish:&Ink| {
            let x = h*x;
            s.face(&[[x,lo,a],[x,hi,a],[x,hi,b],[x,lo,b]], [0.,lo,a], finish);
        };
        for z in [-0.705, 0.935] { strip(0.986,0.50,1.095,z,z+0.012,&RUBBER); }
        strip(0.991,0.966,1.022,-0.46,-0.21,&RUBBER);
        strip(1.047,0.372,0.39,-1.31,0.99,&STEEL);
        side(&mut s, h, [0.985, 1.012], [0.99, 1.015], [-0.45, -0.23], &STEEL);
        side(&mut s, h, [0.82, 1.044], [0.355, 0.401], [-1.31, 0.99], &IRON);
        s.limb([0.93 * h, 1.18, 0.84], [1.12 * h, 1.26, 0.80], [0.022, 0.022], &RUBBER);
        if close {
            towing_mirror(&mut s, h);
        } else {
            s.block([1.17 * h - 0.10, 1.16, 0.74], [1.17 * h + 0.10, 1.42, 0.84], &RUBBER);
            s.face(&[[1.17 * h - 0.08, 1.18, 0.735], [1.17 * h + 0.08, 1.18, 0.735], [1.17 * h + 0.08, 1.40, 0.735], [1.17 * h - 0.08, 1.40, 0.735]], [1.17 * h, 1.3, 0.8], &ink([1.;3],Stuff::Silvered));
        }
        // The posts of the cab.
        s.limb([0.88 * h, 1.14, 1.02], [0.70 * h, 1.80, 0.36], [0.040, 0.034], &PAINT);
        s.limb([0.90 * h, 1.14, -0.02], [0.72 * h, 1.80, -0.02], [0.040, 0.034], &RUBBER);
        s.limb([0.89 * h, 1.14, -0.72], [0.71 * h, 1.80, -0.60], [0.060, 0.050], &PAINT);
    });
    // Recess between the cab and the bed. Close the footwell behind
    // the moving front wheels and roll the roof over both side windows.
    s.block([-0.94,0.44,-0.804],[0.94,1.122,-0.69],&RUBBER);
    both(|h| {
        s.limb([h*0.698,1.794,-0.637],[h*0.698,1.794,0.378],[0.026;2],&DARK);
        s.limb([h*0.70,1.81,-0.61],[h*0.70,1.81,0.37],[0.017;2],&PAINT);
    });
    // Roof, back of the cab, tailgate, bed.
    if close {
        // The roof skin curls into the gutters at the sides. Crown the
        // trailing edge to meet the bowed rear glass above the bed guard.
        let stations = [
            (-0.66,1.78,0.70), (-0.649,1.816,0.705), (-0.604,1.843,0.706),
            (-0.43,1.854,0.71), (0.19,1.85,0.71), (0.34,1.829,0.705), (0.403,1.786,0.70),
        ];
        let roof = |i:u32,j:u32| {
            let (z,y,w) = stations[j as usize];
            let u:f32 = [-1.,-0.967,-0.87,-0.57,0.,0.57,0.87,0.967,1.][i as usize];
            let crown = 1.-u*u;
            [u*w, y+0.034*crown-0.026*u.powi(14), z+0.049*z*crown]
        };
        s.skin([8,6],roof,[0.,1.35,0.],&PAINT);
        for i in [0,8] {
            let edge: Vec<_> = (0..7).map(|j|roof(i,j)).collect();
            s.face(&edge,[0.,1.35,0.],&DARK);
        }
    } else {
        s.slab(&[[-0.66, 1.78, 0.70], [-0.62, 1.845, 0.69], [-0.10, 1.875, 0.69], [0.32, 1.84, 0.69], [0.40, 1.79, 0.70]], &PAINT, &PAINT);
    }
    s.block([-0.90, 0.52, -0.80], [0.90, 1.16, -0.72], &PAINT.open(0.8));
    for (a,b,w) in [(-2.98,-2.55,0.84),(-2.55,-1.41,0.58),(-1.41,-0.80,0.84)] {
        s.face(&[[-w,0.70,a],[w,0.70,a],[w,0.70,b],[-w,0.70,b]],[0.;3],&IRON.open(0.55));
    }
    s.block([-0.217,1.695,-0.856],[0.217,1.763,-0.85],&ink([0.30,0.012,0.010], Stuff::StopStrip));
    s
}

pub fn bed(close: bool) -> Solid {
    let mut s = Solid::default();
    // Swap the complete tail at once, including both lamp stacks.
    if close {
        super::kodiak::tail(&mut s);
    } else {
        super::kodiak::distant_tail(&mut s);
        // Give the flat pressings depth for passing and overhead views.
        // Keep these supports behind the face planes in tools/art/kodiak.py.
        let graphite = ink([0.035,0.042,0.052],Stuff::Paint);
        s.block([-0.98,0.57,-3.049],[0.98,1.14,-2.959],&DARK);
        s.block([-0.817,0.61,-3.076],[0.817,1.14,-3.045],&PAINT);
        s.block([-0.975,1.13,-3.088],[0.975,1.174,-2.971],&graphite);
        s.slab(&[[-2.974,0.363,0.74],[-3.144,0.363,0.74],[-3.144,0.431,0.946],
            [-3.144,0.591,0.985],[-2.974,0.591,0.985]],&graphite,&graphite);
        s.block([-0.41,0.337,-3.155],[0.41,0.43,-3.08],&STEEL);
        s.block([-0.065,0.284,-3.197],[0.065,0.398,-2.982],&graphite);
        for h in [-1.,1.] {
            side(&mut s,h,[0.525,0.649],[0.364,0.47],[-3.173,-3.092],&ink([0.86,0.065,0.009],Stuff::Paint));
            side(&mut s,h,[0.64,0.98],[0.188,0.476],[-2.578,-2.552],&RUBBER);
            side(&mut s,h,[0.835,0.987],[0.664,1.116],[-3.095,-2.943],&ink([0.13,0.004,0.007],Stuff::Paint));
        }
    }
    rear_slider(&mut s);
    // A raked bed guard with triangulated braces and a high stop strip.
    for h in [-1.,1.] {
        let elbow = [h*0.65,1.73,-0.798];
        s.limb([h*0.903,1.15,-0.91],elbow,[0.045;2],&IRON);
        s.limb([h*0.899,1.16,-1.66],[h*0.694,1.63,-0.834],[0.035;2],&IRON);
        s.limb([h*0.903,1.161,-1.75],[h*0.903,1.161,-0.85],[0.038;2],&IRON);
        s.limb([h*0.246,1.16,-0.879],[h*0.246,1.727,-0.797],[0.014;2],&RUBBER);
    }
    s.limb([-0.677,1.73,-0.798],[0.677,1.73,-0.798],[0.044;2],&IRON);
    s.block([-0.235,1.68,-0.85],[0.235,1.78,-0.78],&RUBBER);
    // Ribbed liner and a narrow cross-bed toolbox.
    for rib in -5..=5 {
        let x = rib as f32 * 0.112;
        s.face(&[[x-0.017,0.708,-2.97],[x+0.017,0.708,-2.97],[x+0.017,0.708,-1.19],[x-0.017,0.708,-1.19]],[x,0.,0.],&RUBBER);
    }
    s.block([-0.81, 0.70, -1.19], [0.81, 1.07, -0.86], &IRON);
    s.block([-0.82, 1.07, -1.20], [0.82, 1.10, -0.85], &STEEL);
    s.block([-0.09, 0.99, -1.21], [0.09, 1.05, -1.18], &RUBBER);
    s
}

/// Its windows, which somebody inside looks through.
fn truck_screen(u: f32, t: f32) -> [f32; 3] {
    let bow = 1. - u*u;
    [u*(0.86-0.17*t), 1.15+0.64*t, 1.-0.62*t+bow*(0.084-0.051*t)]
}

fn truck_side(h: f32, front: bool, u: f32, t: f32) -> [f32; 3] {
    let (rear, end, top_rear, top_end) = if front { (-0.018,1.,-0.018,0.374) } else { (-0.705,-0.018,-0.61,-0.018) };
    let width = 0.9 - t*0.19 + 0.04*t*(1.-t);
    let z = (rear + (end-rear)*u)*(1.-t) + (top_rear+(top_end-top_rear)*u)*t;
    [width*h,1.148+0.64*t,z]
}

// Keep the curved windscreen continuous through the tinted header. Pane 8
// carries the pickup's wider wiper spacing. Its roof already has a stop light.
pub fn truck_glass() -> Solid {
    let mut s = Solid::default();
    road_pane(&mut s,[12,6],8.,|i,j| truck_screen(i as f32/6.-1.,j as f32/6.),[0.,1.2,0.]);
    road_pane(&mut s,[8,3],4.,|i,j| {
        let (x,t) = (i as f32/4.-1.,j as f32/3.);
        [x*(0.86-0.17*t),1.16+0.63*t,-0.73+0.1*t-0.025*(1.-x*x)]
    },[0.,1.2,0.]);
    both(|h| {
        for front in [false,true] {
            road_pane(&mut s,[1,6],6.,|i,j| truck_side(h,front,i as f32,j as f32/6.),[0.,1.2,0.]);
        }
    });
    s
}

#[test]
fn pickup_fittings_never_enter_the_translucent_pass() {
    let pane = truck_glass();
    assert!(pane.corners.iter().all(|c| c.normal[3] == Stuff::Glass as i8));
    for (kind,count) in [(8.,1),(4.,1),(6.,4)] {
        for uv in [[0.,0.],[0.,1.],[1.,0.],[1.,1.]] {
            assert_eq!(pane.corners.iter().filter(|c| c.pivot == [uv[0],uv[1],kind]).count(),count);
        }
    }
    for close in [false,true] {
        assert!(fittings(close).corners.iter().all(|c| c.normal[3] != Stuff::Glass as i8));
    }
}

pub fn fittings(close: bool) -> Solid {
    let mut s = Solid::default();
    for u in [-0.92,0.025] {
        let blade = |x,t| { let mut pt = truck_screen(x,t); pt[2]+=0.012; pt };
        s.limb(blade(u,0.079),blade(u+0.76,0.104),[0.012;2],&RUBBER);
        s.limb(blade(u+0.74,0.018),blade(u+0.38,0.092),[0.009;2],&IRON);
    }
    both(|h| {
        for front in [false,true] {
            let edge = |x,y| { let mut p=truck_side(h,front,x,y); p[0]+=h*0.006; p };
            for (u,v) in [(0.,0.),(1.,0.),(0.,1.),(1.,1.)] {
                s.limb(edge(u,v), edge(if u==v {1.-u} else {u},if u==v {v} else {1.-v}),[0.013;2],&RUBBER);
            }
        }
        // Seat backs and saddle head restraints visible through the slider.
        s.block([0.40*h-0.19,1.04,-0.65],[0.40*h+0.19,1.335,-0.54],&SEAT);
        s.block([0.40*h-0.145,1.335,-0.663],[0.40*h+0.145,1.546,-0.53],&ink([0.19,0.078,0.035],Stuff::Dull));
    });
    // Exterior fittings are behind the driver or outside the window seals.
    // As with the glass, skip them when drawing the view from the driver's seat.
    both(|h| {
        for z in [-2.72,-1.37] {
            side(&mut s,h,[0.71,0.848],[1.15,1.194],[z,z+0.052],&IRON);
        }
        s.limb([h*0.78,1.177,-2.70],[h*0.78,1.177,-1.35],[0.022;2],&STEEL);
        // A narrow polished window surround and a black lower gasket.
        s.limb([0.89*h, 1.147, -0.70], [0.90*h, 1.147, 0.99], [0.018;2], &RUBBER);
        s.limb([0.903*h, 1.136, -0.70], [0.91*h, 1.136, 0.99], [0.006;2], &STEEL);
    });
    // Keep the airfield rescue case behind the toolbox, clear of the brake strip.
    let orange = ink([0.78, 0.118, 0.018], Stuff::Paint);
    if close {
        rescue_case(&mut s, &orange);
        return s;
    }
    s.block([-0.49,0.71,-2.39],[0.49,1.05,-1.59],&orange);
    s.block([-0.50,1.05,-2.40],[0.50,1.10,-1.58],&RUBBER);
    s.block([-0.49,1.10,-2.39],[0.49,1.15,-1.59],&orange);
    for x in [-0.42,-0.19,0.,0.19,0.42] {
        s.block([x-0.018,1.15,-2.36],[x+0.018,1.175,-1.62],&orange);
    }
    for x in [-0.31,0.31] {
        s.block([x-0.03,0.71,-2.413],[x+0.03,1.165,-1.566],&RUBBER);
        s.block([x-0.047,1.165,-2.26],[x+0.047,1.185,-2.17],&STEEL);
    }
    s
}

// The chase camera sees the lid and the rear of the case. The webbing
// follows the bevel and disappears under the bed liner at either end.
fn rescue_case(s: &mut Solid, orange: &Ink) {
    let inside = [0.,0.91,-1.99];
    let ring = |y, x:f32, z:f32| {
        let (a,b) = (x-0.055,z-0.055);
        [[-a,-z],[a,-z],[x,-b],[x,b],[a,z],[-a,z],[-x,b],[-x,-b]]
            .map(|[u,v]| [u,y,v-1.99])
    };
    let shell = [ring(0.708,0.465,0.365), ring(1.027,0.5,0.4),
                 ring(1.058,0.5,0.4), ring(1.112,0.5,0.4), ring(1.15,0.462,0.362)];
    for (band, finish) in shell.windows(2).zip([&orange.open(0.66),&RUBBER,orange,orange]) {
        for i in 0..8 {
            let j = (i+1)%8;
            s.face(&[band[0][i],band[0][j],band[1][j],band[1][i]],inside,finish);
        }
    }
    s.face(&shell[4],inside,orange);
    for h in [-1.,1.] {
        for x in [0.212*h,0.397*h] {
            // Rounded lid flutes slope into the skin, tapering at the ends.
            let a = [x-0.026,1.15,-2.32];
            let b = [x+0.026,1.15,-2.32];
            let c = [x+0.026,1.15,-1.66];
            let d = [x-0.026,1.15,-1.66];
            let u = [x,1.174,-2.285];
            let v = [x,1.174,-1.695];
            for face in [&[a,b,u][..], &[b,c,v,u], &[c,d,v], &[d,a,u,v]] {
                s.face(face,[x,1.,-1.99],orange);
            }
        }
        let x = 0.305*h;
        let path = [(-2.366,0.705),(-2.398,1.115),(-2.355,1.158),
                    (-1.625,1.158),(-1.582,1.115),(-1.614,0.705)];
        for pair in path.windows(2) {
            let [(a,y),(b,z)] = [pair[0],pair[1]];
            s.face(&[[x-0.034,y,a],[x+0.034,y,a],[x+0.034,z,b],[x-0.034,z,b]],inside,&RUBBER);
        }
        // Brushed cam buckles with a dark bite across the webbing.
        s.block([x-0.048,1.158,-2.246],[x+0.048,1.179,-2.133],&STEEL);
        s.face(&[[x-0.033,1.182,-2.216],[x+0.033,1.182,-2.216],
                  [x+0.033,1.182,-2.169],[x-0.033,1.182,-2.169]],inside,&IRON);
    }
    // Latches bridge the seal. The handle folds flat against a dark recess.
    let mut rear = |x:f32, half:f32, lo, hi, z, finish:&Ink| {
        s.face(&[[x-half,lo,z],[x+half,lo,z],[x+half,hi,z],[x-half,hi,z]],inside,finish);
    };
    for x in [-0.19,0.19] {
        rear(x,0.042,0.962,1.099,-2.395,&RUBBER);
        rear(x,0.027,0.992,1.072,-2.399,&STEEL);
    }
    rear(0.,0.124,0.921,1.023,-2.392,&RUBBER);
    rear(0.,0.092,0.955,0.987,-2.398,&STEEL);
    // A green first-aid panel and a white cross, legible from above.
    let mut label = |x:f32,z:f32,y,finish:&Ink| {
        s.face(&[[-x,y,-1.99-z],[x,y,-1.99-z],[x,y,-1.99+z],[-x,y,-1.99+z]],inside,finish);
    };
    label(0.142,0.184,1.153,&ink([0.012,0.19,0.112],Stuff::Dull));
    label(0.106,0.045,1.156,&WHITE);
    label(0.036,0.139,1.158,&WHITE);
}

#[test]
fn rescue_kit_fits_between_the_wheel_wells_and_below_the_guard() {
    let mut kit = Solid::default();
    rescue_case(&mut kit,&AMBER);
    assert!(!kit.indices.is_empty() && kit.indices.len() <= 160*3);
    let mut buckles = [false;2];
    for c in kit.corners {
        let [x,y,z] = c.at;
        assert!(x.abs()<=0.51 && (0.70..1.19).contains(&y) && (-2.42..-1.56).contains(&z));
        if c.normal[3]==Stuff::Brushed as i8 && y>1.15 {
            buckles[usize::from(x>0.)] = true;
        }
    }
    assert_eq!(buckles,[true;2]);
}

/// Silver bezels and inset vents on the near dashboard. Leave the middle of
/// each dial open for the two live needles positioned by car_bodies.
fn trim(s: &mut Solid) {
    let (mid, y, z) = (-0.36, 0.80, 0.5602);
    for x in [mid - 0.10, mid + 0.10] {
        let point = |k: i32, r: f32| {
            let (a, b) = (k as f32 * core::f32::consts::TAU / 48.0).sin_cos();
            [x + r * a, y + r * b, z]
        };
        for k in 0..48 {
            s.face(&[point(k, 0.056), point(k, 0.063), point(k+1, 0.063), point(k+1, 0.056)], [x, y, 1.0], if !(12..36).contains(&k) { &STEEL } else { &IRON });
        }
    }
    let h = 0.80;
    for x in [-0.675, -0.05, 0.12, 0.58] {
        let x = if x < -0.6 { -0.645 } else { x };
        s.block([x - 0.074, h - 0.042, 0.545], [x + 0.074, h + 0.042, 0.625], &IRON);
        s.block([x - 0.068, h - 0.036, 0.540], [x + 0.068, h + 0.036, 0.546], &RUBBER);
        for j in -2..=2 {
            let y = h + j as f32 * 0.013;
            s.block([x - 0.066, y, 0.535], [x + 0.066, y + 0.004, 0.542], &PLASTIC);
        }
        s.block([x - 0.016, h, 0.531], [x + 0.016, h + 0.006, 0.537], &STEEL);
    }
    // Two strips sandwich a satin insert across the passenger side.
    let y = h + 0.045;
    s.block([0.21, y - 0.06, 0.562], [0.49, y, 0.63], &IRON);
    s.block([0.21, y - 0.008, 0.558], [0.49, y, 0.563], &STEEL);
}


// Aim the convex insert at the following lane from the pickup driver's
// eye. The housing sits inboard so both ends fit a vertical split pane.
fn pickup_mirror(s: &mut Solid) {
    let back = [-0.21,1.605,0.52];
    let face = |u:f32,v:f32,d:f32| {
        [-0.21+0.102*u,1.605+0.029*v,0.434-0.016*u-0.004*v+0.005*u*u+d]
    };
    s.limb([-0.21,1.76,0.37],[-0.21,1.67,0.47],[0.014;2],&IRON);
    s.limb([-0.21,1.67,0.47],[-0.21,1.61,0.449],[0.011;2],&RUBBER);
    for (w,h,z,finish) in [(1.10,1.30,0.009,RUBBER),(1.04,1.12,0.004,IRON)] {
        let rim = [(-1.,-0.71),(-0.93,-1.),(0.93,-1.),(1.,-0.71),
                   (1.,0.71),(0.93,1.),(-0.93,1.),(-1.,0.71)];
        s.face(&rim.map(|(u,v)|face(u*w,v*h,z)),back,&finish);
    }
    let start = s.corners.len();
    s.skin([5,2],|i,j| {
        let (u,v) = (i as f32/2.5-1.,j as f32-1.);
        face(u*(1.-0.036*v.powi(4)),v*(1.-0.12*u.powi(4)),0.)
    },back,&ink([1.;3],Stuff::Silvered));
    look_back(s,start);
}

/// Turns a mirror's corners so that the pickup's driver sees the lane behind.
fn look_back(s: &mut Solid, start: usize) {
    use super::shape::{sub,unit};
    for c in &mut s.corners[start..] {
        let eye = unit(sub([-0.40,1.46,-0.22],c.at));
        let rear = unit([0.55*(c.at[0]+0.21)/0.102,0.20*(c.at[1]-1.605)/0.029-0.045,-1.]);
        let normal = unit(core::array::from_fn(|k|eye[k]+rear[k]));
        c.normal[..3].copy_from_slice(&normal.map(|a|(127.*a).round() as i8));
    }
}

#[test]
fn pickup_mirror_spans_the_horizon_from_the_drivers_seat() {
    let mut s = Solid::default();
    pickup_mirror(&mut s);
    let mut corners = 0;
    for c in s.corners.iter().filter(|c| c.normal[3]==Stuff::Silvered as i8) {
        let [x,y,z] = c.at;
        let [a,b,d,_] = c.normal.map(f32::from);
        let dot = ((x+0.40)*a+(y-1.46)*b+(z+0.22)*d)/(a*a+b*b+d*d);
        let back = 2.*dot*d-(z+0.22);
        assert!(back>0.48);
        assert!(((x+0.40-2.*dot*a)/back-0.55*(x+0.21)/0.102).abs()<0.025);
        assert!(((y-1.46-2.*dot*b)/back+0.045-0.20*(y-1.605)/0.029).abs()<0.025);
        corners+=1;
    }
    assert_eq!(corners,18);
}

/// The silver of the rear mirror alone, for the cab that comes with its own frame. The frame stands as the workshop's
/// layout has it: turned 8 degrees to the driver and 5 down.
pub fn mirror_glass() -> Solid {
    let mut s = Solid::default();
    let ([down,level],[aside,ahead]) = ([0.0872_f32,0.9962],[0.1392_f32,0.9903]);
    let out = [-aside*level,-down,-ahead*level];
    let up = [0,1,2].map(|k| ([0.,1.,0.][k]+down*out[k])/level);
    let at = |x: f32,y: f32,z: f32| [-0.21+x*ahead+y*up[0]+z*out[0], 1.605+y*up[1]+z*out[1], 0.434-x*aside+y*up[2]+z*out[2]];
    s.skin([5,2],|i,j| at(0.0945*(i as f32/2.5-1.),0.0252*(j as f32-1.),0.005),at(0.,0.,-0.09),&ink([1.;3],Stuff::Silvered));
    look_back(&mut s,0);
    // The two panes of each door mirror, a hair in front of the glass in parts/body/trim_chassis.py.
    both(|h| for (y,[wide,high],z,turn) in [(1.329,[0.075,0.076],0.7585,0.14),(1.216,[0.073,0.025],0.759,0.16)] {
        let at = |u: f32,v: f32| [h*(1.185+u*wide),y+v*high,z-turn*u*wide];
        s.face(&[at(-1.,-1.),at(1.,-1.),at(1.,1.),at(-1.,1.)],[h*1.185,y,0.9],&ink([1.;3],Stuff::Silvered));
    });
    s
}

#[test]
fn the_door_mirrors_lie_on_the_glass_of_the_trucks_body() {
    let glass = mirror_glass();
    let model = crate::Model::read(include_bytes!("../../../../assets/models/pickup_body_lod0.glb")).unwrap();
    let visor = crate::MATERIALS.iter().position(|m| *m == "visor").unwrap() as u8;
    let mut met = 0;
    for c in glass.corners.iter().filter(|c| c.at[0].abs() > 1.) {
        let near = |p: &&crate::Place| p.owner[1] == visor && (p.pos[0]-c.at[0]).abs() < 0.012 && (p.pos[1]-c.at[1]).abs() < 0.012;
        let gap = model.places.iter().filter(near).map(|p| p.pos[2]-c.at[2]).fold(f32::MAX, f32::min);
        assert!((0.0005..0.012).contains(&gap), "{:?} stands {gap} m before the glass", c.at);
        met += 1;
    }
    assert_eq!(met, 16);
}

/// What somebody in the truck sees of it.
pub fn cab(detail: bool) -> Solid {
    let mut s = Solid::default();
    // Padded brow with a contrasting saddle insert and a brushed lower edge.
    let leather = ink([0.19, 0.078, 0.035], Stuff::Dull);
    s.block([0.135,0.93,0.557], [0.81,1.07,0.625], &leather);
    s.block([0.13,1.066,0.55], [0.81,1.08,0.63], &IRON);
    s.block([0.13,0.92,0.55], [0.81,0.936,0.63], &STEEL);
    s.block([0.24,0.84,0.565], [0.58,0.918,0.65], &SEAT);
    s.block([0.35,0.893,0.561], [0.46,0.91,0.57], &FACE);
    both(|h| {
        let x = 0.704*h;
        s.block([x-0.082,0.948,0.535],[x+0.082,1.058,0.62], &FACE);
        s.block([x-0.075,0.953,0.531],[x+0.075,1.053,0.537], &RUBBER);
        for j in 0..5 {
            let y = 0.964 + j as f32 * 0.018;
            s.face(&[[x-0.068,y,0.526],[x+0.068,y,0.526],[x+0.068,y+0.005,0.526],[x-0.068,y+0.005,0.526]],[x,1.,0.6],&FACE);
        }
        side(&mut s,h,[0.835,0.89],[0.87,1.065],[-0.48,0.55],&leather);
        side(&mut s,h,[0.823,0.89],[1.05,1.062],[-0.51,0.56],&STEEL);
        side(&mut s,h,[0.801,0.835],[0.96,1.035],[0.15,0.39],&RUBBER);
        s.limb([0.796*h,1.013,0.18],[0.777*h,0.986,0.355],[0.012,0.018],&FACE);
        s.limb([0.804*h,0.855,0.11],[0.807*h,0.969,0.23],[0.024;2],&IRON);
        side(&mut s,h,[0.786,0.878],[1.143,1.159],[-0.61,0.93],&RUBBER);
        s.block([0.40*h-0.145,1.337,-0.663],[0.40*h+0.145,1.546,-0.53],&leather);
        s.limb([0.68*h,1.738,0.33],[0.69*h,1.739,-0.58],[0.027;2],&SEAT);
        s.limb([0.62*h,1.70,0.11],[0.62*h,1.70,-0.15],[0.016;2],&FACE);
        for z in [-0.15,0.11] {
            s.limb([0.62*h,1.70,z],[0.63*h,1.78,z],[0.017;2],&PLASTIC);
        }
    });
    pickup_mirror(&mut s);
    // The scuttle comes up to the bowed glass under both wiper spindles.
    s.skin([12,1],|i,j| {
        let u = i as f32/6.-1.;
        if j == 0 { [u*0.88,1.115,0.76] } else {
            let mut p = truck_screen(u,0.082);
            p[2] -= 0.080;
            p
        }
    },[0.,0.,1.],&RUBBER);
    // The board in front, with a hood over the dials, and a radio with a wire.
    s.slab(&[[0.70, 0.60, 0.88], [0.60, 0.98, 0.88], [0.62, 1.09, 0.88], [1.02, 1.145, 0.88]], &PLASTIC, &PLASTIC);
    // Inset centre vents, satin adjusters and a raised hazard switch.
    for x in [-0.062,0.065] {
        s.block([x-0.060,0.99,0.542],[x+0.060,1.086,0.63],&IRON);
        s.block([x-0.054,0.996,0.536],[x+0.054,1.08,0.544],&RUBBER);
        for j in 0..5 {
            let y = 1.004 + j as f32 * 0.016;
            s.face(&[[x-0.052,y,0.532],[x+0.052,y,0.532],[x+0.052,y+0.004,0.532],[x-0.052,y+0.004,0.532]],
                [x,y,0.58],&PLASTIC);
            if detail { s.block([x-0.052,y,0.533],[x+0.052,y+0.004,0.54],&PLASTIC); }
        }
        s.block([x-0.014,1.035,0.526],[x+0.014,1.044,0.534],&STEEL);
    }
    s.block([-0.119,0.956,0.537],[0.121,0.99,0.606],&RUBBER);
    s.face(&[[-0.012,0.962,0.535],[0.012,0.962,0.535],[0.,0.983,0.535]],[0.,0.97,0.55],&ink([0.34,0.026,0.01],Stuff::Tube));
    s.block([-0.10, 0.84, 0.56], [0.12, 0.98, 0.62], &RUBBER);
    s.block([-0.08, 0.90, 0.555], [0.06, 0.95, 0.562], &ink([0.05, 0.20, 0.10], Stuff::Paint));
    both(|h| {
        s.block([0.60 * h - 0.09, 0.98, 0.585], [0.60 * h + 0.09, 1.05, 0.60], &RUBBER);
        // Doors from inside, with a ledge for an elbow.
        s.face(&[[0.89 * h, 0.56, -0.72], [0.89 * h, 0.56, 0.98], [0.89 * h, 1.15, 0.98], [0.89 * h, 1.15, -0.72]], [2.0 * h, 1.0, 0.0], &PLASTIC);
        side(&mut s, h, [0.80, 0.90], [1.12, 1.155], [-0.70, 0.95], &PLASTIC);
        side(&mut s, h, [0.80, 0.90], [0.82, 0.88], [-0.40, 0.30], &SEAT);
        // Posts and the edge of the roof, darker inside.
        s.limb([0.865 * h, 1.14, 0.985], [0.685 * h, 1.79, 0.345], [0.038, 0.032], &PLASTIC);
        s.block([0.40 * h - 0.26, 0.60, -0.58], [0.40 * h + 0.26, 0.78, -0.04], &SEAT);
        s.block([0.40 * h - 0.24, 0.78, -0.70], [0.40 * h + 0.24, 1.34, -0.58], &SEAT);
        s.block([0.38 * h - 0.16, 1.70, 0.20], [0.38 * h + 0.16, 1.73, 0.36], &PLASTIC);
    });
    s.face(&[[-0.69, 1.775, -0.62], [0.69, 1.775, -0.62], [0.69, 1.775, 0.37], [-0.69, 1.775, 0.37]], [0.0, 3.0, 0.0], &ink([0.20, 0.20, 0.19], Stuff::Dull));
    s.block([-0.70, 1.74, 0.33], [0.70, 1.79, 0.38], &PLASTIC);
    s.face(&[[-0.88, 0.56, -0.72], [0.88, 0.56, -0.72], [0.88, 0.56, 0.98], [-0.88, 0.56, 0.98]], [0.0; 3], &RUBBER);
    s.limb([-0.40, 0.92, 0.62], [-0.40, 1.122, 0.36], [0.03, 0.022], &RUBBER);

    s
}

pub(super) mod seven;
pub(super) mod hare;
pub(super) mod gloves;
pub(super) mod north;
pub(super) mod works;

// The windscreen hoop is close enough to see the rounded foam and the
// two binding straps. Keep its centreline and the sightline through it.
fn padded_bar(s: &mut Solid, a: [f32;3], b: [f32;3]) {
    use super::shape::{cross, sub, unit};
    let axis = unit(sub(b,a));
    let u = unit(cross(axis,[0.,0.,1.]));
    let v = cross(axis,u);
    let ring = |t: f32, r: f32| -> [[f32;3]; 8] {
        core::array::from_fn(|i| {
            let (sin,cos) = (i as f32 * core::f32::consts::FRAC_PI_4).sin_cos();
            core::array::from_fn(|k| a[k] + (b[k]-a[k])*t + r*(cos*u[k]+sin*v[k]))
        })
    };
    let mut last = ring(0.,0.019);
    for (t,r,finish) in [
        (0.06,0.019,IRON), (0.07,0.025,SEAT), (0.13,0.025,SEAT),
        (0.134,0.026,IRON), (0.153,0.026,IRON), (0.157,0.025,RUBBER),
        (0.84,0.025,SEAT), (0.844,0.026,IRON), (0.863,0.026,IRON),
        (0.867,0.025,RUBBER), (0.98,0.025,SEAT), (1.,0.019,RUBBER),
    ] {
        let next = ring(t,r);
        s.band(&last,&next,&finish);
        last = next;
    }
    s.face(&last,a,&RUBBER);
}

/// What somebody in it sees of it: a bare board, two dials and a cage.
pub fn rally_cab(detail: bool) -> Solid {
    let mut s = Solid::default();
    seven::fittings(&mut s);
    s.slab(&[[0.62, 0.45, 0.70], [0.56, 0.74, 0.70], [0.58, 0.855, 0.70], [0.84, 0.875, 0.70]], &SEAT, &SEAT);
    s.block([-0.58, 0.72, 0.565], [-0.14, 0.875, 0.60], &RUBBER);
    // Keep the exterior dial shelf below the driver's curved cowl.
    s.block([-0.535, 0.863, 0.56], [-0.185, 0.876, 0.60], &RUBBER);
    for x in [-0.46, -0.26] {
        let ring = |r: f32, z: f32| (0..14).map(|k| { let (a, b) = (k as f32 / 14.0 * core::f32::consts::TAU).sin_cos(); [x + a * r, 0.80 + b * r, z] }).collect::<Vec<_>>();
        s.face(&ring(0.062, 0.564), [x, 0.8, 1.0], &FACE);
        s.face(&ring(0.055, 0.562), [x, 0.8, 1.0], &RUBBER);
        for k in 0..11 {
            let (sin, cos) = (-125.0 + 25.0 * k as f32).to_radians().sin_cos();
            let at = |r: f32, d: f32| [x + sin * r + cos * d, 0.80 + cos * r - sin * d, 0.5605];
            s.face(&[at(0.042, -0.002), at(0.042, 0.002), at(0.053, 0.002), at(0.053, -0.002)], [x, 0.8, 1.0], &WHITE);
        }
    }
    both(|h| {
        s.face(&[[0.71 * h, 0.40, -0.96], [0.71 * h, 0.40, 0.80], [0.71 * h, 0.885, 0.80], [0.71 * h, 0.885, -0.96]], [2.0 * h, 0.6, 0.0], &SEAT);
        // Rear stays and a diagonal harness brace behind the seats.
        s.limb([0.54*h,1.286,-0.5],[0.624*h,0.854,-1.27],[0.021;2],&WHITE);
        s.limb([0.53*h,1.258,-0.575],[-0.532*h,0.594,-0.718],[0.018;2],&WHITE);
        // The cage: down beside the screen, over the head and across the door.
        if detail { padded_bar(&mut s, [0.68 * h, 0.84, 0.72], [0.53 * h, 1.29, 0.20]); }
        else { s.limb([0.68 * h, 0.84, 0.72], [0.53 * h, 1.29, 0.20], [0.016, 0.016], &ink([0.038,0.048,0.061],Stuff::Inside)); }
        s.limb([0.53 * h, 1.29, 0.20], [0.54 * h, 1.31, -0.50], [0.018, 0.018], &SEAT);
        s.limb([0.66 * h, 0.50, 0.55], [0.66 * h, 0.82, -0.45], [0.020, 0.020], &WHITE);
        s.block([0.36 * h - 0.24, 0.30, -0.52], [0.36 * h + 0.24, 0.44, -0.02], &SEAT);
        s.block([0.36 * h - 0.23, 0.44, -0.62], [0.36 * h + 0.23, 1.10, -0.50], &SEAT);
    });
    if detail { padded_bar(&mut s, [-0.53, 1.29, 0.20], [0.53, 1.29, 0.20]); }
    else { s.limb([-0.53, 1.29, 0.20], [0.53, 1.29, 0.20], [0.016, 0.016], &ink([0.038,0.048,0.061],Stuff::Inside)); }
    s.face(&[[-0.57, 1.315, -0.90], [0.57, 1.315, -0.90], [0.57, 1.315, 0.22], [-0.57, 1.315, 0.22]], [0.0, 3.0, 0.0], &SEAT);
    s.face(&[[-0.72, 0.36, -0.96], [0.72, 0.36, -0.96], [0.72, 0.36, 0.80], [-0.72, 0.36, 0.80]], [0.0; 3], &RUBBER);
    s.limb([-0.36, 0.72, 0.58], [-0.36, 0.79, 0.32], [0.026, 0.020], &RUBBER);
    // The handbrake stands up where a hand falls on it.
    s.limb([0.0, 0.40, 0.18], [0.0, 0.76, 0.10], [0.014, 0.018], &STEEL);
    if detail { trim(&mut s); }
    s
}

/// A road wheel of a radius of one, with its outside to the right.
pub fn trail_wheel() -> Solid {
    let mut s = wheel_casing(true);
    s.moves(Joint::Tyre);
    // Alternating chevron blocks bite with the outer shoulder.
    for k in 0..24 {
        let angle = k as f32 * core::f32::consts::TAU/24.0;
        let (sn,cs) = angle.sin_cos();
        let (next,up) = (angle+0.085).sin_cos();
        let h = if k%2 == 0 { 1.0 } else { -1.0 };
        s.limb([h*0.285,cs*0.964,sn*0.964],[-h*0.065,up*0.984,next*0.984],[0.042,0.043],&TRAIL_RUBBER);
    }
    s
}

const TRAIL_RUBBER: Ink = ink([0.028,0.027,0.026], Stuff::Tread);

#[test]
fn pickup_tyre_flexes_out_to_the_shoulder_blocks_only() {
    let wheel = trail_wheel();
    let mut blocks = 0;
    for v in wheel.corners {
        let flex = v.joint[0] == 16;
        assert_eq!(flex, v.normal[3] == Stuff::Tread as i8);
        let [_,y,z] = v.at;
        let rr = y*y+z*z;
        if rr > 1.01 { assert!(flex); blocks += 1; }
        if rr < 0.60*0.60 { assert!(!flex); }
    }
    assert!(blocks >= 24);
    assert!(road_wheel().corners.iter().all(|v| v.joint[0] == 0));
}

pub fn road_wheel() -> Solid {
    wheel_casing(false)
}

fn wheel_casing(trail: bool) -> Solid {
    let mut s = Solid::default();
    const SIDES: u32 = 24;
    let rim = |k: u32, r: f32, x: f32| {
        let (sin, cos) = (k as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos();
        [x, cos * r, sin * r]
    };
    let band = |s: &mut Solid, [r0, x0]: [f32; 2], [r1, x1]: [f32; 2], inside: [f32; 3], ink: &Ink| {
        for k in 0..SIDES {
            s.face(&[rim(k, r0, x0), rim(k + 1, r0, x0), rim(k + 1, r1, x1), rim(k, r1, x1)], inside, ink);
        }
    };
    let middle = [0.0; 3];
    let sidewall = [(0.94,-0.30),(1.,-0.22),(1.,0.22),(0.92,0.31),(0.62,0.30)];
    let casing = if trail {
        s.moves(Joint::Tyre);
        TRAIL_RUBBER.open(0.85)
    } else { RUBBER.open(0.69) };
    s.skin([SIDES,4], |i,j| {
        let (r,x) = sidewall[j as usize];
        rim(i,r,x)
    }, middle, &casing);
    s.moves(Joint::Fixed);
    // Weld the two sample normals where the tread meets itself.
    for row in s.corners.as_chunks_mut::<{ SIDES as usize + 1 }>().0 {
        for axis in 0..3 {
            let mean = ((i16::from(row[0].normal[axis]) + i16::from(row[SIDES as usize].normal[axis])) / 2) as i8;
            row[0].normal[axis] = mean;
            row[SIDES as usize].normal[axis] = mean;
        }
    }
    band(&mut s, [0.62, 0.30], [0.56, 0.20], [2.0, 0.0, 0.0], &STEEL.open(0.7));
    s.face(&(0..SIDES).map(|k| rim(k, 0.56, 0.20)).collect::<Vec<_>>(), middle, &IRON.open(0.6));
    s.face(&(0..SIDES).map(|k| rim(k, 0.94, -0.30)).collect::<Vec<_>>(), middle, &IRON.open(0.4));
    // The pickup has modelled lugs and filtered grooves instead of flat decals.
    if !trail {
        for k in 0..SIDES {
            let a = k as f32 + 0.5;
            let place = |r: f32, x: f32, d: f32| { let (sin, cos) = ((a + d) / SIDES as f32 * core::f32::consts::TAU).sin_cos(); [x, cos * r, sin * r] };
            s.face(&[place(1.004, -0.20, -0.2), place(1.004, 0.20, -0.05), place(1.004, 0.20, 0.15), place(1.004, -0.20, 0.0)], middle, &ink([0.006; 3], Stuff::Dull));
        }
    }
    for k in 0..6 {
        let a = k as f32 / 6.0 * core::f32::consts::TAU;
        let at = |r: f32, d: f32, x: f32| { let (sin, cos) = (a + d).sin_cos(); [x, cos * r, sin * r] };
        s.face(&[at(0.36, -0.22, 0.206), at(0.50, -0.18, 0.206), at(0.50, 0.18, 0.206), at(0.36, 0.22, 0.206)], middle, &RUBBER);
        for offset in [-0.11, 0.11] {
            s.face(&[at(0.15, 0.37+offset, 0.258), at(0.56, 0.405+offset, 0.29),
                     at(0.56, 0.52+offset, 0.29), at(0.15, 0.55+offset, 0.258)], middle, &STEEL);
        }
        s.limb(at(0.20, 0.5, 0.20), at(0.20, 0.5, 0.28), [0.030, 0.026], &FACE);
    }
    s.limb([0.19, 0.0, 0.0], [0.30, 0.0, 0.0], [0.14, 0.115], &STEEL);
    s
}

/// A bar with a fork at the wheel, an eye at the hook, and two small wheels to walk it about on.
pub fn tow_bar() -> Solid {
    let mut s = Solid::default();
    s.limb([0.0, 0.0, 0.45], [0.0, 0.06, 4.25], [0.055, 0.050], &PAINT);
    both(|h| s.limb([0.0, 0.0, 0.55], [0.19 * h, 0.0, 0.0], [0.040, 0.034], &PAINT));
    s.limb([-0.24, 0.0, 0.0], [0.24, 0.0, 0.0], [0.030, 0.030], &STEEL);
    s.limb([0.0, 0.06, 4.20], [0.0, 0.08, 4.42], [0.075, 0.060], &STEEL);
    both(|h| {
        s.limb([0.0, 0.0, 1.5], [0.30 * h, -0.20, 1.5], [0.025, 0.022], &STEEL);
        s.limb([0.27 * h, -0.24, 1.5], [0.36 * h, -0.24, 1.5], [0.13, 0.13], &RUBBER);
    });
    for z in [2.2, 2.7, 3.2] {
        s.block([-0.062, -0.03, z], [0.062, 0.095, z + 0.22], &RUBBER);
    }
    s
}

/// A block with a slope to it, facing back along z.
pub fn chock() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-0.12, 0.0, 0.26], [0.10, 0.19, 0.26], [0.13, 0.0, 0.26]], &PAINT, &PAINT);
    s
}

/// The arm of a gate, red and white, with a weight behind its post.
pub fn barrier() -> Solid {
    let mut s = Solid::default();
    const RED: Ink = ink([0.42, 0.020, 0.014], Stuff::Paint);
    for k in 0..9 {
        let (z, thin) = (0.10 + 0.58 * k as f32, 0.062 - 0.003 * k as f32);
        s.block([-0.028, -thin, z], [0.028, thin, z + 0.58], if k % 2 == 0 { &WHITE } else { &RED });
    }
    s.block([-0.10, -0.16, -0.62], [0.10, 0.12, -0.12], &IRON);
    s
}
/// What it turns on.
pub fn booth() -> Solid {
    let mut s = Solid::default();
    s.block([-0.20, 0.0, -0.22], [0.20, 1.02, 0.22], &STEEL);
    s.block([-0.23, 1.02, -0.25], [0.23, 1.10, 0.25], &AMBER);
    s
}

/// Paint on the ground, a metre of it along z.
pub fn line() -> Solid {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    s.sheet(&[[-0.09, 0.0, -0.02], [0.09, 0.0, -0.02], [0.09, 0.0, 1.02], [-0.09, 0.0, 1.02]], &own(1.0, Stuff::Dull));
    s
}

/// The hand of a dial.
pub fn needle() -> Solid {
    let mut s = Solid::default();
    s.face(&[[-0.0035, -0.010, 0.0], [0.0035, -0.010, 0.0], [0.0012, 0.047, 0.0], [-0.0012, 0.047, 0.0]], [0.0, 0.0, 1.0], &ink([0.66,0.215,0.021], Stuff::Tube));
    s.block([-0.006, -0.006, -0.002], [0.006, 0.006, 0.001], &RUBBER);
    s
}

/// Rubber on the road, lengthwise.
pub fn skid() -> Solid {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    s.sheet(&[[-0.10, 0.0, -0.27], [0.10, 0.0, -0.27], [0.10, 0.0, 0.27], [-0.10, 0.0, 0.27]], &ink([0.030, 0.029, 0.028], Stuff::Dull));
    s
}

/// Six corners are enough for something that goes by so fast.
pub fn stone() -> Solid {
    let mut s = Solid::default();
    let (top, foot, round) = ([0.1, 0.8, 0.0], [0.0, -0.7, 0.1], [[1.0, 0.0, 0.1], [0.1, 0.1, 1.0], [-0.9, -0.1, 0.0], [0.0, 0.0, -1.1]]);
    for k in 0..4 {
        for end in [top, foot] {
            s.face(&[round[k], round[(k + 1) % 4], end], [0.0; 3], &own(1.0, Stuff::Dull));
        }
    }
    s
}

const ARCH_LIGHT: Ink = ink([0.62, 0.62, 0.60], Stuff::Lamp);

/// A tube full of air, up on one side of the road, over it and down on the other, tied down at its feet. The body's colour, with
/// chequers along the top.
pub fn stage_arch() -> Solid {
    const OUT: f32 = 5.2;
    const HIGH: f32 = 4.5;
    let mut s = arch_fabric(OUT, HIGH);
    both(|h| {
        s.block([OUT*h-0.55,-0.6,-0.55], [OUT*h+0.55,0.14,0.55], &RUBBER);
        for end in [-1., 1.] {
            s.limb([OUT*h,3.02,0.38*end], [(OUT+0.6)*h,-0.4,2.2*end], [0.016,0.016], &RUBBER);
        }
    });
    // Both faces and their reflections share the filtered print in body.wgsl.
    // Suspend the bound edge below the tube on doubled webbing.
    s.block([-4.1, HIGH - 1.0, -0.04], [4.1, HIGH - 0.44, 0.04], &ink([0.62,0.62,0.60], Stuff::Chequers));
    for x in [-3.78, -1.26, 1.26, 3.78] {
        for h in [-1.,1.] {
            s.limb([x,4.032,0.043*h], [x,4.24,0.255*h], [0.033,0.039], &RUBBER);
        }
    }
    s
}

fn arch_fabric(out: f32, high: f32) -> Solid {
    let mut s = Solid::default();
    // Each ring is shared geometrically with its neighbour. Rotate the
    // cross-section through the shoulder so the inner seam stays closed.
    const R: f32 = 1.05;
    const SIDES: u32 = 10;
    const CLOTH: Ink = own(1., Stuff::ArchFabric);
    let mut band = |a: [f32; 5], b: [f32; 5], cloth: &Ink| {
        let start = s.corners.len() as u32;
        for [x, y, nx, ny, radius] in [a, b] {
            for i in 0..SIDES {
                let (sin, cos) = (i as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
                let n = [nx*cos, ny*cos, sin];
                let p = [x + radius*n[0], y + radius*n[1], radius*n[2]];
                s.corner(p, n, cloth, Joint::Fixed);
            }
        }
        for i in 0..SIDES {
            let mut c = start + i;
            let mut d = start + (i+1)%SIDES;
            if a[2] > 0. { std::mem::swap(&mut c, &mut d); }
            s.indices.extend([c,d,d+SIDES, c,d+SIDES,c+SIDES]);
        }
    };
    for h in [-1., 1.] {
        let mut prev = [out*h, -0.60, h, 0., 0.43];
        // Weighted sleeve, two reflective cuffs and the coloured air bag.
        for (top, radius, cloth) in [
            (0.57, 0.45, &RUBBER), (0.63, 0.43, &ARCH_LIGHT), (0.82, 0.42, &DARK),
            (0.90, 0.42, &ARCH_LIGHT), (2.96, 0.42, &CLOTH), (3.07, 0.43, &RUBBER),
            (high-R, 0.42, &CLOTH),
        ] {
            let next = [out*h, top, h, 0., radius];
            band(prev, next, cloth);
            prev = next;
        }
        for k in 1..=4 {
            let (sin, cos) = if k == 4 { (1.,0.) } else { (k as f32 * std::f32::consts::FRAC_PI_8).sin_cos() };
            let next = [(out-R+R*cos)*h, high-R+R*sin, h*cos, sin, 0.42];
            band(prev, next, &CLOTH);
            prev = next;
        }
    }
    band([R-out,high,0.,1.,0.42], [out-R,high,0.,1.,0.42], &CLOTH);
    s
}

#[test]
fn stage_print_faces_both_approaches_and_keeps_the_road_clear() {
    let arch = stage_arch();
    let mut faces = [0;2];
    for v in &arch.corners {
        if v.normal[3] == Stuff::Chequers as i8 {
            assert!(v.at[0].abs() <= 4.1 && (3.5..=4.06).contains(&v.at[1]));
            if v.normal[2].abs() > 100 { faces[usize::from(v.normal[2] > 0)] += 1; }
        }
        if v.at[0].abs() < 4. { assert!(v.at[1] >= 3.5); }
    }
    assert_eq!(faces, [4,4]);
    assert!(arch.indices.len()/3 <= 620);
}

#[test]
fn only_the_buried_feet_of_the_stage_arch_have_open_edges() {
    let s = arch_fabric(5.2, 4.5);
    let mut edges = std::collections::BTreeMap::new();
    for tri in s.indices.as_chunks::<3>().0 {
        for i in 0..3 {
            let key = |index: usize| s.corners[tri[index] as usize].at.map(|x| (x*10000.).round() as i32);
            let (a,b) = (key(i),key((i+1)%3));
            assert_ne!(a,b);
            if a[1] < 0 && b[1] < 0 { continue; }
            let (count, winding) = edges.entry((a.min(b),a.max(b))).or_insert((0,0));
            *count += 1;
            *winding += if a < b { 1 } else { -1 };
        }
    }
    assert!(!edges.is_empty());
    for (edge, uses) in edges {
        assert_eq!(uses, (2,0), "unmatched seam at {edge:?}");
    }
}

/// A steering wheel, facing back along z, of a radius of 0.19.
pub fn hand_wheel(detail: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if detail { 48 } else { 32 };
    let sections = if detail { 8 } else { 5 };
    let leather = ink([0.035,0.039,0.044], Stuff::Inside);
    let satin = ink([0.24,0.25,0.26], Stuff::Inside);
    let hub = ink([0.057,0.060,0.065], Stuff::Inside);
    let ring = |i: u32, j: u32| {
        let (a,b) = (core::f32::consts::TAU * i as f32 / sides as f32).sin_cos();
        let (c,d) = (core::f32::consts::TAU * j as f32 / sections as f32).sin_cos();
        let r = 0.19 + 0.015*d;
        [a*r,b*r,0.017*c]
    };
    s.skin([sides, sections],ring,[0.,-0.19,0.],&leather);
    for v in &mut s.corners {
        v.color[3] = (150. + 0.78*f32::from(v.normal[1])) as u8;
    }
    // Low swept spokes leave the lower part of each dial clear.
    both(|h| {
        let p = |x,y,z| [x*h,y,z];
        s.face(&[p(0.035,0.021,-0.006),p(0.182,0.001,-0.006),p(0.177,-0.045,-0.006),
            p(0.047,-0.051,-0.006)],[0.,0.,0.02],&hub);
        s.face(&[p(0.06,0.017,-0.007),p(0.173,0.001,-0.007),p(0.172,-0.004,-0.007),
            p(0.06,0.012,-0.007)],[0.,0.,0.02],&satin);
        s.limb(p(0.03,-0.03,0.),p(0.056,-0.179,0.),[0.019,0.012],&leather);
    });
    for (r,z,paint) in [(0.068,0.002,leather),(0.065,-0.008,satin),(0.061,-0.011,hub)] {
        let edge: Vec<_> = (0..20).map(|i| {
            let (a,b) = (core::f32::consts::TAU * i as f32 / 20.).sin_cos();
            [a*r,b*r*0.74-0.014,z]
        }).collect();
        s.face(&edge,[0.,0.,0.06],&paint);
    }
    both(|h| s.limb([0.,-0.021,-0.015],[h*0.021,-0.007,-0.015],[0.0025;2],&satin));
    if detail {
        for sign in [-1.0, 1.0] {
            let x = sign * 0.101;
            s.block([x - 0.047, -0.019, -0.010], [x + 0.047, 0.018, 0.016], &IRON);
            for j in -1..=1 {
                let x = x + 0.027 * j as f32;
                s.block([x - 0.011, -0.010, -0.015], [x + 0.011, 0.011, -0.011], &RUBBER);
            }
        }
        s.block([-0.009, 0.175, -0.016], [0.009, 0.204, 0.016], &AMBER);
    }
    s
}

/// Somebody who sits and holds a wheel, seen from outside. His seat is at the middle.
/// Sculpted face and peaked winter work cap matching the warmth and detail of `derby_people.rs`.
pub fn driver(fixed_arms: bool) -> Solid {
    let mut s = Solid::default();
    let coat = own(1.0, Stuff::Dull);
    let cloth = ink([0.085, 0.095, 0.070], Stuff::Dull);
    let skin = ink([0.46, 0.25, 0.16], Stuff::Dull);
    let rosy = ink([0.48, 0.20, 0.14], Stuff::Dull);
    let hair = ink([0.075, 0.048, 0.028], Stuff::Dull);
    let brow = ink([0.065, 0.042, 0.025], Stuff::Dull);
    let lip = ink([0.32, 0.11, 0.08], Stuff::Dull);
    let eye_white = ink([0.74, 0.72, 0.68], Stuff::Dull);
    let eye = ink([0.015, 0.018, 0.024], Stuff::Dull);
    let cap_navy = ink([0.026, 0.058, 0.115], Stuff::Dull);
    let cap_trim = ink([0.58, 0.48, 0.34], Stuff::Dull);
    let cap_brim = ink([0.018, 0.036, 0.072], Stuff::Dull);

    let sew = |s: &mut Solid, rows: &[(f32, f32, f32, f32, f32, Ink)]| {
        const N: usize = 10;
        let rings: Vec<[[f32; 3]; N]> = rows.iter().map(|&(y, x, z, w, d, _)| {
            core::array::from_fn(|i| {
                let (sn, cs) = (core::f32::consts::TAU * i as f32 / N as f32).sin_cos();
                [x + w * sn, y, z + d * cs]
            })
        }).collect();
        for (pair, row) in rings.windows(2).zip(rows) {
            s.band(&pair[0], &pair[1], &row.5);
        }
        let mid = rows[rows.len() / 2];
        for i in [0, rows.len() - 1] {
            s.face(&rings[i], [mid.1, mid.0, mid.2], &rows[i].5);
        }
    };

    both(|h| {
        s.limb([0.11 * h, 0.10, 0.02], [0.13 * h, 0.12, 0.46], [0.085, 0.066], &cloth);
        s.limb([0.13 * h, 0.14, 0.46], [0.13 * h, -0.24, 0.54], [0.060, 0.050], &cloth);
        s.block([0.13 * h - 0.05, -0.28, 0.48], [0.13 * h + 0.05, -0.20, 0.72], &RUBBER);
        if fixed_arms {
            s.limb([0.23 * h, 0.56, 0.0], [0.27 * h, 0.32, 0.16], [0.062, 0.050], &coat);
            s.limb([0.27 * h, 0.32, 0.16], [0.15 * h, 0.38, 0.46], [0.048, 0.036], &coat);
            s.limb([0.15 * h, 0.38, 0.46], [0.13 * h, 0.41, 0.53], [0.040, 0.034], &skin);
        }
    });
    s.slab(&[[-0.13, 0.02, 0.16], [-0.15, 0.40, 0.21], [-0.10, 0.62, 0.17], [-0.03, 0.665, 0.09], [0.05, 0.655, 0.09], [0.10, 0.58, 0.17], [0.13, 0.36, 0.20], [0.14, 0.02, 0.17]], &coat, &coat);
    // Two bright bands over the coat + collar.
    for y in [0.22, 0.44] {
        s.slab(&[[-0.152, y, 0.212], [-0.156, y + 0.05, 0.214]], &WHITE, &WHITE);
        s.slab(&[[0.142, y + 0.05, 0.206], [0.146, y, 0.204]], &WHITE, &WHITE);
    }
    // Neck & collar
    sew(&mut s, &[
        (0.615, 0.0, 0.005, 0.072, 0.070, cap_navy),
        (0.655, 0.0, 0.012, 0.056, 0.056, skin),
        (0.715, 0.0, 0.018, 0.052, 0.052, skin),
    ]);
    // Sculpted head oval (chin at y = 0.685, crown at y = 0.895 -> natural seated height!)
    let y0 = 0.685_f32;
    let hh = 0.210_f32;
    let hw = 0.092_f32;
    let hd = 0.102_f32;
    sew(&mut s, &[
        (y0, 0.0, 0.024, hw * 0.58, hd * 0.62, skin),
        (y0 + hh * 0.22, 0.0, 0.022, hw * 0.90, hd * 0.94, skin),
        (y0 + hh * 0.52, 0.0, 0.016, hw, hd, skin),
        (y0 + hh * 0.78, 0.0, 0.008, hw * 0.94, hd * 0.96, hair),
        (y0 + hh, 0.0, 0.0, hw * 0.48, hd * 0.50, hair),
    ]);
    // Back-of-head hair / sideburns (reads cleanly through the rear sliding window!)
    sew(&mut s, &[
        (y0 + 0.035, 0.0, -0.026, hw * 0.82, hd * 0.72, hair),
        (y0 + 0.100, 0.0, -0.018, hw * 0.96, hd * 0.88, hair),
        (y0 + 0.160, 0.0, -0.006, hw * 0.98, hd * 0.94, hair),
    ]);
    // Expressive face: prominent nose, brows, eyes with whites, rosy cheeks, warm smile, ears
    let front_z = 0.016 + hd;
    let y_eye = y0 + hh * 0.54;
    let y_brow = y0 + hh * 0.65;
    let y_nose = y0 + hh * 0.44;
    let y_mouth = y0 + hh * 0.23;
    s.limb([0.0, y_nose + 0.018, front_z - 0.010], [0.0, y_nose - 0.008, front_z + 0.028], [0.012, 0.016], &skin);
    both(|h| {
        let ex = h * hw * 0.38;
        s.limb([ex - h * 0.018, y_brow - 0.002, front_z - 0.004], [ex + h * 0.020, y_brow + 0.005, front_z - 0.010], [0.008; 2], &brow);
        let z_eye = front_z - 0.004;
        s.face(&[
            [ex - 0.012, y_eye - 0.008, z_eye],
            [ex + 0.012, y_eye - 0.008, z_eye],
            [ex + 0.012, y_eye + 0.009, z_eye],
            [ex - 0.012, y_eye + 0.009, z_eye],
        ], [0.0, y_eye, 0.0], &eye_white);
        s.face(&[
            [ex - 0.007, y_eye - 0.006, z_eye + 0.003],
            [ex + 0.007, y_eye - 0.006, z_eye + 0.003],
            [ex + 0.007, y_eye + 0.007, z_eye + 0.003],
            [ex - 0.007, y_eye + 0.007, z_eye + 0.003],
        ], [0.0, y_eye, 0.0], &eye);
        // Ears & warm rosy cheek pads
        s.limb([h * (hw + 0.004), y_nose - 0.010, 0.006], [h * (hw + 0.006), y_nose + 0.024, 0.004], [0.013, 0.015], &skin);
        s.limb([h * hw * 0.50, y_nose - 0.012, front_z - 0.020], [h * hw * 0.54, y_nose - 0.010, front_z - 0.014], [0.015; 2], &rosy);
    });
    let zm = front_z - 0.005;
    s.limb([-0.024, y_mouth + 0.005, zm - 0.003], [0.0, y_mouth - 0.002, zm + 0.004], [0.005; 2], &lip);
    s.limb([0.0, y_mouth - 0.002, zm + 0.004], [0.024, y_mouth + 0.005, zm - 0.003], [0.005; 2], &lip);

    // Alaska winter peaked cap: snug navy dome with warm wool cuff band & curved front peak!
    sew(&mut s, &[
        (y0 + 0.145, 0.0, 0.008, hw * 1.07, hd * 1.08, cap_trim),
        (y0 + 0.174, 0.0, 0.005, hw * 1.09, hd * 1.10, cap_navy),
        (y0 + 0.215, 0.0, 0.000, hw * 1.02, hd * 1.04, cap_navy),
        (y0 + 0.242, 0.0, -0.004, hw * 0.62, hd * 0.66, cap_navy),
        (y0 + 0.252, 0.0, -0.006, hw * 0.22, hd * 0.24, cap_trim),
    ]);
    // Curved cap peak / visor shielding the brow while keeping eyes clearly visible from front 3/4
    let p_y0 = y0 + 0.158;
    let p_z0 = 0.016 + hd * 0.90;
    s.skin([6, 2], |i, j| {
        let u = i as f32 / 3.0 - 1.0;
        let t = j as f32 / 2.0;
        let arch = (1.0 - u * u) * 0.016;
        let w = hw * (0.84 - 0.14 * t);
        let z = p_z0 + t * (0.078 + 0.020 * (1.0 - u * u));
        let y = p_y0 - t * 0.008 + arch * (0.5 + 0.5 * t);
        [u * w, y, z]
    }, [0.0, p_y0 - 0.06, p_z0], &cap_brim);
    s.skin([6, 2], |i, j| {
        let u = i as f32 / 3.0 - 1.0;
        let t = j as f32 / 2.0;
        let arch = (1.0 - u * u) * 0.016;
        let w = hw * (0.84 - 0.14 * t);
        let z = p_z0 + t * (0.078 + 0.020 * (1.0 - u * u));
        let y = p_y0 - 0.007 - t * 0.008 + arch * (0.5 + 0.5 * t);
        [u * w, y, z]
    }, [0.0, p_y0 + 0.06, p_z0], &cap_brim);
    s
}

/// An open two-seat dune buggy stripped to its frame: long-travel springs, a steel belly, a tube cage, spot lamps and an open
/// engine hung out the back.
pub fn buggy() -> Solid {
    const EXHAUST: Ink = ink([0.34, 0.22, 0.14], Stuff::Paint);
    const FRAME_TUBE: Ink = ink([0.085,0.088,0.091],Stuff::Brushed);

    /// A high-backed racing bucket centred at `x = 0.36 * h`, `z = -0.30`.
    fn bucket(s: &mut Solid, h: f32) {
        let cx = 0.36 * h;
        s.block([cx - 0.21, 0.64, -0.50], [cx + 0.21, 0.82, -0.06], &SEAT);
        let (fl, fr, bl, br) = ([cx - 0.21, 0.80, -0.44], [cx + 0.21, 0.80, -0.44], [cx - 0.21, 0.80, -0.54], [cx + 0.21, 0.80, -0.54]);
        let (tfl, tfr, tbl, tbr) = ([cx - 0.15, 1.48, -0.57], [cx + 0.15, 1.48, -0.57], [cx - 0.15, 1.48, -0.66], [cx + 0.15, 1.48, -0.66]);
        let mid = [cx, 1.14, -0.55];
        for quad in [[fl, fr, tfr, tfl], [bl, br, tbr, tbl], [bl, fl, tfl, tbl], [fr, br, tbr, tfr], [tfl, tfr, tbr, tbl]] {
            s.face(&quad, mid, &SEAT);
        }
        s.face(&[[cx - 0.12, 1.24, -0.520], [cx + 0.12, 1.24, -0.520], [cx + 0.10, 1.40, -0.550], [cx - 0.10, 1.40, -0.550]], [cx, 1.32, -0.70], &PAINT);
    }

    let mut s = Solid::default();
    // Steel skid plate under the open cockpit.
    s.slab(&[[-1.72, 0.54, 0.42], [-1.44, 0.30, 0.44], [0.92, 0.28, 0.44], [1.48, 0.40, 0.38], [1.75, 0.68, 0.34], [1.68, 0.72, 0.34]], &STEEL, &STEEL.open(0.75));
    // Open cockpit floor, centre tunnel, shifter, firewall, compact dash and steering column.
    s.face(&[[-0.66, 0.44, -0.78], [0.66, 0.44, -0.78], [0.66, 0.44, 0.64], [-0.66, 0.44, 0.64]], [0.0; 3], &IRON.open(0.45));
    s.face(&[[-0.10, 0.72, -0.76], [0.10, 0.72, -0.76], [0.10, 0.72, 0.50], [-0.10, 0.72, 0.50]], [0.0, 0.50, -0.10], &PLASTIC);
    hare::tube(&mut s, [0.0, 0.70, 0.04], [0.0, 0.92, -0.02], 0.015, STEEL, None);
    s.face(&[[-0.64, 0.44, -0.74], [0.64, 0.44, -0.74], [0.64, 1.04, -0.74], [-0.64, 1.04, -0.74]], [0.0, 0.74, -0.76], &IRON.open(0.6));
    s.face(&[[-0.64, 0.44, -0.78], [0.64, 0.44, -0.78], [0.64, 1.04, -0.78], [-0.64, 1.04, -0.78]], [0.0, 0.74, -0.76], &IRON.open(0.6));
    s.face(&[[-0.64, 1.04, -0.78], [0.64, 1.04, -0.78], [0.64, 1.04, -0.74], [-0.64, 1.04, -0.74]], [0.0, 0.74, -0.76], &IRON.open(0.6));
    s.face(&[[-0.56, 0.96, 0.42], [0.56, 0.96, 0.42], [0.56, 1.14, 0.42], [-0.56, 1.14, 0.42]], [0.0, 1.05, 0.60], &PLASTIC);
    s.face(&[[-0.56, 1.14, 0.42], [0.56, 1.14, 0.42], [0.56, 1.14, 0.56], [-0.56, 1.14, 0.56]], [0.0, 0.90, 0.49], &PLASTIC);
    s.face(&[[-0.48, 1.00, 0.415], [-0.24, 1.00, 0.415], [-0.24, 1.11, 0.415], [-0.48, 1.11, 0.415]], [-0.36, 1.05, 0.60], &FACE);
    hare::tube(&mut s, [-0.36, 1.06, 0.48], [-0.36, 1.17, 0.21], 0.022, RUBBER, None);

    // Roll-cage crossbars, bull-bar (to z = 1.80) and rear bumper (to z = -1.76).
    hare::tube(&mut s, [-0.52, 1.82, 0.08], [0.52, 1.82, 0.08], 0.026, FRAME_TUBE, None);
    hare::tube(&mut s, [-0.54, 1.86, -0.62], [0.54, 1.86, -0.62], 0.028, FRAME_TUBE, None);
    hare::tube(&mut s, [0.0, 1.82, 0.08], [0.0, 1.86, -0.62], 0.020, FRAME_TUBE, None);
    hare::tube(&mut s, [-0.60, 1.24, -0.66], [0.60, 1.24, -0.66], 0.022, FRAME_TUBE, None);
    hare::tube(&mut s, [-0.42, 0.74, 1.77], [0.42, 0.74, 1.77], 0.030, FRAME_TUBE, None);
    hare::tube(&mut s, [-0.46, 0.96, -1.64], [0.46, 0.96, -1.64], 0.024, FRAME_TUBE, None);
    hare::tube(&mut s, [-0.50, 0.56, -1.734], [0.50, 0.56, -1.734], 0.026, FRAME_TUBE, None);

    // Lamp mounting channel on the brow and inner cheeks behind the front shocks.
    s.block([-0.435,1.838,0.047],[0.435,1.861,0.117],&FRAME_TUBE);
    both(|h| {
        let vent=|x,y,z|[h*x,y,z];
        let centre=[0.,0.70,1.0];
        s.face(&[vent(0.498,0.505,0.56),vent(0.355,0.445,1.44),vent(0.345,0.75,1.44),
            vent(0.441,0.865,1.02),vent(0.503,0.967,0.56)],centre,&RUBBER);
        for y in [0.709,0.768] {
            s.face(&[vent(0.488,y,0.743),vent(0.432,y,1.081),vent(0.432,y+0.014,1.081),
                vent(0.488,y+0.014,0.743)],centre,&FRAME_TUBE);
        }
    });

    // Open rear engine core: iron crankcase, dark intake plenum and rear cooling fan shroud.
    s.block([-0.24, 0.42, -1.46], [0.24, 0.82, -0.86], &IRON);
    s.block([-0.22, 0.82, -1.36], [0.22, 1.00, -0.92], &DARK);
    // Vented transaxle cover and contrasting lower guard.
    s.slab(&[[-1.46,0.435,0.236],[-1.57,0.533,0.18],[-1.57,0.78,0.18],[-1.46,0.825,0.236]],&RUBBER,&IRON);
    for i in 0..5 {
        let y=0.59+i as f32*0.034;
        s.face(&[[-0.13,y,-1.573],[0.13,y,-1.573],[0.13,y+0.013,-1.573],[-0.13,y+0.013,-1.573]], [0.,0.67,-1.4],&STEEL);
    }
    both(|h| {
        hare::tube(&mut s,[0.46*h,0.56,-1.73],[0.10*h,0.423,-1.61],0.024,PAINT,None);
    });
    s.face(&[[-0.20, 1.835, -0.652], [0.20, 1.835, -0.652], [0.20, 1.885, -0.652], [-0.20, 1.885, -0.652]], [0.0, 1.86, -0.40], &TAIL);

    both(|h| {
        // Tunnel wall, painted side pods (width 1.55), lower rock-guard stripe and rear intake cheeks.
        s.face(&[[0.10 * h, 0.44, -0.76], [0.10 * h, 0.44, 0.50], [0.10 * h, 0.72, 0.50], [0.10 * h, 0.72, -0.76]], [0.0, 0.58, -0.10], &PLASTIC);
        // Tubular spaceframe: A-pillar, roof rail, B-hoop, fastback engine stay, rear frame, door rail and nose stay.
        hare::tube(&mut s, [0.58 * h, 1.10, 0.60], [0.52 * h, 1.82, 0.08], 0.026, FRAME_TUBE, None);
        hare::tube(&mut s, [0.52 * h, 1.82, 0.08], [0.54 * h, 1.86, -0.62], 0.026, FRAME_TUBE, None);
        hare::tube(&mut s, [0.64 * h, 0.84, -0.68], [0.54 * h, 1.86, -0.62], 0.028, FRAME_TUBE, None);
        hare::tube(&mut s, [0.54 * h, 1.86, -0.62], [0.46 * h, 0.96, -1.64], 0.026, FRAME_TUBE, None);
        hare::tube(&mut s, [0.46 * h, 0.96, -1.64], [0.48 * h, 0.56, -1.734], 0.024, FRAME_TUBE, None);
        hare::tube(&mut s, [0.52 * h, 0.54, -0.76], [0.48 * h, 0.56, -1.734], 0.024, FRAME_TUBE, None);
        hare::tube(&mut s, [0.64 * h, 0.86, 0.54], [0.66 * h, 0.96, -0.66], 0.022, FRAME_TUBE, None);
        hare::tube(&mut s, [0.54 * h, 0.94, 0.62], [0.40 * h, 0.74, 1.77], 0.024, FRAME_TUBE, None);

        // Bucket seats, cylinder banks, exhaust headers, upswept stinger pipes, bull-bar spot lamps and brake lights.
        bucket(&mut s, h);
        side(&mut s, h, [0.22, 0.38], [0.66, 0.88], [-1.40, -0.92], &STEEL);
        hare::tube(&mut s, [0.30 * h, 0.70, -1.18], [0.15 * h, 0.74, -1.48], 0.024, EXHAUST, None);
        hare::tube(&mut s, [0.15 * h, 0.74, -1.46], [0.17 * h, 0.88, -1.74], 0.042, STEEL, Some(&RUBBER));

        s.block([0.36 * h - 0.10, 0.93, -1.69], [0.36 * h + 0.10, 1.00, -1.63], &TAIL);
    });
    s
}

pub(super) mod tour;

/// Open single-seater. Axles meet the four independently animated slicks.
pub fn kart() -> Solid {
    let mut s = Solid::default();
    s.block([-0.31, 0.09, -0.47], [0.31, 0.125, 0.76], &IRON);
    for z in [-0.46, 0.61] {
        s.limb([-0.52, 0.15, z], [0.52, 0.15, z], [0.035; 2], &STEEL);
    }
    both(|h| {
        let x = 0.29 * h;
        s.limb([x, 0.16, -0.61], [x, 0.16, 0.88], [0.031; 2], &PAINT);
        s.limb([x, 0.15, 0.48], [0., 0.44, 0.25], [0.019; 2], &STEEL);
        side(&mut s, h, [0.33, 0.57], [0.11, 0.29], [-0.22, 0.38], &PAINT);
        side(&mut s, h, [0.34, 0.575], [0.16, 0.21], [-0.23, 0.39], &WHITE);

    });
    // Swept, rolled nose with an undertray. Front tyres remain exposed.
    let nose = |i: i32, y: f32, dz: f32| {
        let t = i as f32 / 8.;
        [0.559*t,y,0.971-0.117*t*t+dz]
    };
    for i in -8..8 {
        let section = [(0.09,-0.074),(0.096,0.),(0.13,0.),(0.224,-0.01),(0.25,-0.041),(0.249,-0.096),(0.11,-0.12)];
        for (j,pair) in section.windows(2).enumerate() {
            let [(y,z),(v,w)] = [pair[0],pair[1]];
            let finish = match j { 0|1 => &RUBBER, 3 if (-2..2).contains(&i) => &WHITE, _ => &PAINT };
            s.face(&[nose(i,y,z),nose(i+1,y,z),nose(i+1,v,w),nose(i,v,w)],nose(i,0.16,-0.055),finish);
        }
    }
    both(|h| {
        s.limb([0.045*h,0.255,0.54],[0.44*h,0.185,0.61],[0.011;2], &STEEL);
        side(&mut s,h,[0.335,0.574],[0.09,0.128],[-0.24,0.4],&RUBBER);
        side(&mut s,h,[0.364,0.51],[0.285,0.297],[-0.159,0.254],&IRON);
        for i in 0..6 {
            let z = -0.128+i as f32*0.061;
            side(&mut s,h,[0.374,0.50],[0.296,0.305],[z,z+0.012],&STEEL);
        }
    });
    s.block([-0.21, 0.13, -0.39], [0.21, 0.22, 0.04], &SEAT);
    // Bucket curves around the ribs and kicks back under the shoulders.
    let back = |i:u32,j:u32| {
        let x = i as f32/5.-1.;
        let (y,w,z) = [(0.17,0.19,-0.35),(0.32,0.21,-0.395),(0.54,0.224,-0.427),(0.644,0.197,-0.438),
            (0.674,0.177,-0.448)][j as usize];
        [w*x,y-0.038*x*x,z+0.137*x*x]
    };
    s.skin([10,3],back,[0.,0.42,-0.2],&SEAT);
    s.skin([10,1],|i,j|back(i,j+3),[0.,0.42,-0.2],&PAINT);
    both(|h|{
        s.limb([h*0.13,0.18,-0.48],[h*0.163,0.51,-0.366],[0.015;2],&STEEL);
    });
    s.limb([0., 0.15, 0.58], [0., 0.51, 0.21], [0.023; 2], &STEEL);
    s.block([-0.13, 0.34, 0.39], [0.13, 0.51, 0.455], &PAINT);
    for x in [-0.059, 0.059] {
        s.block([x-0.048, 0.377, 0.38], [x+0.048, 0.473, 0.39], &RUBBER);
    }
    s
}

/// A bent rear impact guard, finned single cylinder and expansion pipe.
/// Keep these in one draw on both views, including the parked kart.
pub fn kart_tail() -> Solid {
    let mut s = Solid::default();
    let guard = |i:u32,j:u32| {
        let x:f32 = [-0.55,-0.53,-0.47,-0.35,-0.22,0.,0.22,0.35,0.47,0.53,0.55][i as usize];
        let (y,z) = [(0.099,0.044),(0.109,0.),(0.146,-0.009),(0.207,-0.009),(0.228,0.006),
            (0.231,0.054),(0.182,0.069),(0.099,0.044)][j as usize];
        let curl = ((x.abs()-0.4).max(0.)/0.15).powi(2);
        [x,y+0.03*curl,-0.765+z+0.078*curl]
    };
    for (j,finish) in [RUBBER,RUBBER,PAINT,WHITE,PAINT,IRON,RUBBER].iter().enumerate() {
        s.skin([10,1],|i,k|guard(i,j as u32+k),[0.,0.16,-0.739],finish);
    }
    for i in [0,10] {
        s.face(&(0..7).map(|j|guard(i,j)).collect::<Vec<_>>(),[0.,0.17,-0.7],&RUBBER);
    }
    // The outer lamps mark the width of an occupied kart after dusk and
    // brighten under braking. Only the centre strip is brake-only, so the
    // signal changes shape even when the driver can't distinguish reds.
    both(|h| {
        s.limb([0.2*h,0.15,-0.49],[0.31*h,0.17,-0.72],[0.022;2],&IRON);
        side(&mut s,h,[0.287,0.463],[0.137,0.209],[-0.782,-0.748],&RUBBER);
        side(&mut s,h,[0.298,0.452],[0.148,0.198],[-0.789,-0.781],&TAIL);
    });
    s.block([-0.143,0.15,-0.782],[0.143,0.202,-0.761],&RUBBER);
    s.block([-0.133,0.159,-0.789],[0.133,0.193,-0.781],&ink(TAIL.color,Stuff::StopStrip));
    hare::tube(&mut s,[0.306,0.18,-0.394],[0.306,0.465,-0.394],0.091,IRON,Some(&PAINT));
    for i in 0..5 {
        let y = 0.307 + i as f32*0.028;
        hare::tube(&mut s,[0.306,y,-0.394],[0.306,y+0.01,-0.394],0.108,STEEL,Some(&IRON));
    }
    hare::tube(&mut s,[0.306,0.46,-0.394],[0.306,0.508,-0.394],0.024,RUBBER,Some(&RUBBER));
    let bronze = ink([0.33,0.166,0.072],Stuff::Brushed);
    hare::tube(&mut s,[0.306,0.345,-0.43],[0.267,0.322,-0.599],0.033,bronze,None);
    hare::tube(&mut s,[0.293,0.322,-0.593],[-0.285,0.322,-0.593],0.069,IRON,Some(&STEEL));
    for x in [-0.248,0.087,0.238] {
        hare::tube(&mut s,[x,0.322,-0.593],[x+0.023,0.322,-0.593],0.072,STEEL,None);
    }
    hare::tube(&mut s,[-0.25,0.322,-0.593],[-0.326,0.327,-0.732],0.037,STEEL,Some(&RUBBER));
    // Separate induction bell on the driver's left.
    hare::tube(&mut s,[-0.296,0.215,-0.32],[-0.296,0.37,-0.49],0.071,RUBBER,Some(&DARK));
    hare::tube(&mut s,[-0.296,0.37,-0.49],[-0.296,0.391,-0.514],0.048,PAINT,Some(&RUBBER));
    s
}

#[test]
fn pickup_rear_wells_clear_the_tread_and_close_against_the_chassis() {
    // Sample the interiors too. The old bed floor had all four corners
    // outside the tyre, but the sheet cut right through both crowns.
    for close in [false,true] {
        for mesh in [truck(close),bed(close)] {
            for tri in mesh.indices.as_chunks::<3>().0 {
                let [a,b,c] = [0,1,2].map(|i| mesh.corners[tri[i] as usize].at);
                for u in 0..=16 {
                    for v in 0..=16-u {
                        let [x,y,z]: [f32;3] = core::array::from_fn(|k| {
                            a[k]+((b[k]-a[k])*u as f32+(c[k]-a[k])*v as f32)/16.
                        });
                        if (0.67..=1.0).contains(&x.abs()) && y > 0.405 {
                            let (dy,dz) = (y-0.405,z+1.98);
                            assert!(dy*dy+dz*dz > 0.46*0.46,"bed in wheel opening at {x} {y} {z}");
                        }
                    }
                }
            }
        }
    }
    let wells = fenders();
    for hand in [-1.,1.] {
        let back = wells.corners.iter().filter(|v| (v.at[0]-hand*0.62).abs()<0.001 &&
            v.at[2]< -1.4 && f32::from(v.normal[0])*hand>125.).count();
        assert_eq!(back,15);
    }
}

/// Stamped flanks. Form the wheel openings from the axle locations, keeping
/// the inner liner behind the tyre even with the suspension compressed.
pub fn fenders() -> Solid {
    let mut s = Solid::default();
    both(|h| {
        let outer = |z: f32, y: f32| [h * (0.982 - (z-2.26).max(0.) * 0.22), y, z];
        for axle in [-1.98, 1.62] {
            let rim = |i: i32, r: f32, x: f32| {
                let (sn,cs) = (i as f32 * std::f32::consts::PI / 14.).sin_cos();
                [x*h, 0.405 + r*sn, axle - r*cs]
            };
            s.skin([14, 1], |i, band| if band == 0 { rim(i as i32,0.517,1.036) }
                else { rim(i as i32,0.588,0.982) }, [0.,0.405,axle], &PAINT);
            // Use a continuous inward-facing lining. The engine bay closes
            // the front arches. At the rear the tub needs its own back.
            s.skin([14,1],|i,j| rim(i as i32,0.475,[0.62,1.028][j as usize]),
                [0.,1.3,axle],&RUBBER.open(0.23));
            if axle < 0. {
                let back: Vec<_> = (0..=14).map(|i| rim(i,0.475,0.62)).collect();
                s.face(&back,[0.,0.405,axle],&RUBBER.open(0.16));
            }
            for i in 0..14 {
                let j = i+1;
                let inside = [0.,0.4,axle];
                s.face(&[rim(i,0.475,1.028),rim(j,0.475,1.028),rim(j,0.517,1.036),rim(i,0.517,1.036)], inside,&IRON);

                let a = rim(i,0.588,0.982);
                let b = rim(j,0.588,0.982);
                s.face(&[a,b,outer(b[2],1.01),outer(a[2],1.01)],inside,&PAINT);
            }
        }
        for (a,b) in [(-3.04,-2.568),(-1.392,-0.795),(-0.724,1.032),(2.208,2.61)] {
            let profile = [(0.405,-0.056),(0.555,-0.009),(0.625,0.),(0.663,-0.012),(0.968,0.),(1.01,0.)];
            for (start, rows) in [(0,2),(2,1),(3,2)] {
                s.skin([1,rows],|i,j| {
                    let (y,x) = profile[(start+j) as usize];
                    let mut p = outer(if i == 0 {a} else {b},y);
                    p[0] += x*h;
                    p
                },[0.,0.62,a],&PAINT.open(if start == 0 {0.65} else {1.}));
            }
        }
        for (a,b) in [(-3.04,-0.795),(-0.724,0.96),(0.96,1.30),(1.30,2.26),(2.26,2.61)] {
            let point = |z: f32, i: usize| {
                let fall = (z-1.30).max(0.) * 0.095;
                let (x,y) = [(0.,1.01),(-0.007,1.054-fall*0.28),(-0.034,1.103-fall*0.6),(-0.082,1.14-fall)][i];
                let mut p = outer(z,y);
                p[0]+=h*x;
                p
            };
            s.skin([1,3], |i,j| point(if i == 0 { a } else { b }, j as usize), [0.,0.62,a], &PAINT);
            if a >= 0.96 {
                let hood = |z,i| {
                    let mut p=point(z,3);
                    let (width,rise)=[(1.,0.),(0.86,0.034),(0.71,0.033),(0.66,0.017),(0.,0.037)][i];
                    p[0]*=width; p[1]+=rise; p
                };
                for (start,rows) in [(0,2),(2,1),(3,1)] {
                    s.skin([1,rows],|i,j|hood(if i == 0 {a} else {b},(j+start) as usize),[0.,0.52,a],&PAINT);
                }
            }
        }
    });
    s
}

/// Low seating position, bent knees and a closed visor. Arms move with the wheel.
pub fn racer() -> Solid {
    let mut s = Solid::default();
    let suit = ink([0.021,0.037,0.065], Stuff::Dull);
    let trim = own(1.,Stuff::Paint);
    let chest = |i:u32,j:u32| {
        let (y,w,d,z) = [(0.057,0.158,0.093,0.015),(0.24,0.145,0.119,0.004),
            (0.415,0.186,0.126,-0.008),(0.487,0.211,0.123,-0.008),
            (0.513,0.203,0.116,-0.01),(0.544,0.178,0.099,-0.009),(0.574,0.087,0.074,0.)][j as usize];
        let (sn,cs) = (i as f32*core::f32::consts::TAU/12.).sin_cos();
        [sn*w,y,cs*d+z]
    };
    s.skin([12,3],chest,[0.,0.32,0.],&suit);
    s.skin([12,1],|i,j|chest(i,j+3),[0.,0.32,0.],&WHITE);
    s.skin([12,2],|i,j|chest(i,j+4),[0.,0.32,0.],&trim);
    both(|h| {
        // Share rings across the knee so the fabric
        // stays closed at the bend. Angles are section tilts around X.
        let section = |i:u32,(x,y,z,r,tilt):(f32,f32,f32,f32,f32)| {
            let (sn,cs) = (i as f32*core::f32::consts::TAU/6.).sin_cos();
            let (sy,cy) = tilt.sin_cos();
            [h*(x+sn*r),y+cs*r*cy,z+cs*r*sy]
        };
        let leg = [(0.103,0.08,0.026,0.094,-0.24),(0.124,0.19,0.38,0.079,0.14),
            (0.151,-0.04,0.734,0.048,0.59)];
        s.skin([6,2],|i,j|section(i,leg[j as usize]),[h*0.124,0.19,0.38],&suit);
        s.limb([h*0.151,-0.04,0.73],[h*0.151,0.083,0.79],[0.05;2],&RUBBER);
        s.limb([h*0.11,0.13,0.132],[h*0.125,0.536,0.084],[0.022;2],&trim);
    });
    hare::tube(&mut s,[0.,0.52,0.],[0.,0.64,0.015],0.081,RUBBER,None);
    // Full-face shell with a swept chin, smoked eye port and a continuous brow stripe.
    let lid = |i:u32,j:u32| {
        let (y,w,d,z) = [(0.574,0.104,0.118,0.024),(0.596,0.124,0.151,0.034),
            (0.667,0.143,0.164,0.027),(0.754,0.143,0.153,0.016),
            (0.781,0.136,0.147,0.011),(0.824,0.112,0.124,0.006),
            (0.861,0.061,0.071,0.),(0.87,0.012,0.014,0.)][j as usize];
        let (sn,cs) = (i as f32*core::f32::consts::TAU/16.).sin_cos();
        [sn*w,y-0.022*cs.max(0.)*if j<3 {1.} else {0.},cs*d+z]
    };
    let centre = [0.,0.72,0.];
    for (j,finish) in [RUBBER,trim,WHITE,trim,WHITE,trim,trim].iter().enumerate() {
        let ring = |i,k|lid(i,j as u32+k);
        if j==2 {
            s.skin([8,1],|i,k|ring(i+4,k),centre,finish);
            s.skin([8,1],|i,k|ring((i+12)%16,k),centre,&GLASS);
        } else {
            s.skin([16,1],ring,centre,finish);
        }
    }
    for j in [0,7] {
        s.face(&(0..16).map(|i|lid(i,j)).collect::<Vec<_>>(),centre,if j==0 {&RUBBER} else {&trim});
    }
    s
}

/// A shallow V in plan. The chrome surround stands proud of the dark
/// cooling fins. Each outboard lens sits in a separate stepped reflector.
pub fn nose() -> Solid {
    let mut s = Solid::default();
    let shadow = RUBBER.open(0.28);
    let centre = [0., 0.74, 2.15];
    let front = |x:f32| 2.67 - 0.068*x*x - 0.32*(x.abs()-0.75).max(0.);
    let p = |x:f32,y:f32,d:f32| [x,y,front(x)+d];
    // Rolled bumper with turned-back corners, a chin and a narrow top ledge.
    let cross = [(0.31,-0.125),(0.352,-0.028),(0.393,0.018),(0.528,0.043),(0.57,0.027),(0.602,-0.046),(0.61,-0.17)];
    let shell = |i:u32,j:u32| {
        let x:f32 = [-0.973,-0.947,-0.881,-0.71,-0.47,0.,0.47,0.71,0.881,0.947,0.973][i as usize];
        let (y,d) = cross[j as usize];
        let tip = (x.abs()-0.88).max(0.)/0.093;
        p(x,y+0.039*tip,d-0.145*tip*tip)
    };
    s.skin([10,2],shell,centre,&IRON);
    s.skin([10,4],|i,j|shell(i,j+2),centre,&STEEL);
    for i in [0,10] {
        let rim: Vec<_> = (0..7).map(|j|shell(i,j)).collect();
        s.face(&rim,centre,&IRON);
    }
    // Recesses and pressed grille surround. Change depths at the lip.
    let outline = [(0.,0.609),(0.446,0.61),(0.523,0.668),(0.546,0.944),(0.507,1.004),(0.,1.012)];
    both(|h| {
        let ring = |i:usize,scale:f32,d:f32| {
            let (x,y)=outline[i];
            p(h*x*scale,0.81+(y-0.81)*scale,d)
        };
        for (outer,inner,ink) in [((1.0,-0.067),(1.0,0.012),DARK),((1.0,0.012),(0.93,0.026),STEEL),((0.93,0.026),(0.90,-0.021),IRON)] {
            for i in 0..5 {
                let at = |k,(scale,d)| ring(k,scale,d);
                s.face(&[at(i,outer),at(i+1,outer),at(i+1,inner),at(i,inner)],centre,&ink);
            }
        }
        s.face(&(0..6).map(|i|ring(i,0.91,-0.022)).collect::<Vec<_>>(),centre,&shadow);
        for row in 0..7 {
            let y = 0.672+0.045*row as f32;
            let x = h*if row == 0 {0.401} else {0.461};
            s.face(&[p(0.,y,0.),p(x,y,0.),p(x,y+0.014,-0.008),p(0.,y+0.014,-0.008)],centre,
                   if row == 3 {&STEEL} else {&IRON});
        }
        // The aperture wraps from the upper grille to the side marker.
        let strip = |s:&mut Solid, a:f32,b:f32,lo:f32,hi:f32,d:f32,ink:&Ink| {
            s.face(&[p(h*a,lo,d),p(h*b,lo,d),p(h*b,hi,d),p(h*a,hi,d)],centre,ink);
        };
        strip(&mut s,0.45,0.913,0.561,1.016,-0.036,&PAINT);
        strip(&mut s,0.538,0.906,0.697,0.98,-0.008,&shadow);
        strip(&mut s,0.55,0.889,0.939,0.962,0.012,&LAMP);
        strip(&mut s,0.86,0.897,0.746,0.938,0.01,&AMBER);
        strip(&mut s,0.552,0.853,0.708,0.724,0.01,&STEEL);
        for cx in [0.633,0.779] {
            let lens = |i:u32,r:f32,d:f32| {
                let (sn,cs) = (i as f32*std::f32::consts::TAU/10.).sin_cos();
                p(h*(cx+cs*r),0.83+sn*r,d)
            };
            for i in 0..10 {
                s.face(&[lens(i,0.071,0.011),lens(i+1,0.071,0.011),lens(i+1,0.05,0.003),lens(i,0.05,0.003)],centre,&STEEL);
            }
            s.face(&(0..10).map(|i|lens(i,0.051,0.004)).collect::<Vec<_>>(),centre,&GLASS);
            s.face(&(0..8).map(|i|p(h*(cx+0.029*(i as f32*std::f32::consts::FRAC_PI_4).cos()),0.83+0.029*(i as f32*std::f32::consts::FRAC_PI_4).sin(),0.009)).collect::<Vec<_>>(),centre,&LAMP);
        }
        // Bumper inserts and two small recovery eyes.
        strip(&mut s,0.24,0.676,0.416,0.52,0.055,&RUBBER);
        strip(&mut s,0.501,0.613,0.438,0.493,0.059,&LAMP);
        side(&mut s,h,[0.37,0.446],[0.286,0.362],[2.55,2.66],&IRON);
        strip(&mut s,0.,0.161,0.414,0.531,0.056,&WHITE);
        s.face(&[p(0.,0.748,0.034),p(h*0.11,0.816,0.034),p(0.,0.87,0.034)],centre,&STEEL);
        s.face(&[p(0.,0.771,0.037),p(h*0.074,0.816,0.037),p(0.,0.846,0.037)],centre,&DARK);
    });
    s
}

pub fn drag_tree() -> Solid {
    let mut s = Solid::default();
    // Weighted concrete/steel base and vertical mast.
    s.block([-0.55, 0.0, -0.55], [0.55, 0.16, 0.55], &IRON);
    s.limb([0.0, 0.16, 0.0], [0.0, 4.10, 0.0], [0.085, 0.075], &STEEL);
    // Main dual-lane black backing board (pre-stage, stage, 3 ambers, green, red per lane).
    s.block([-0.78, 1.15, -0.06], [0.78, 3.98, 0.12], &RUBBER);
    // Top cross-bar holding the left and right pre-stage / stage stage-beam housings.
    s.block([-0.92, 3.35, -0.10], [0.92, 3.95, 0.10], &IRON);
    // Sun hoods over each row so the bulbs pop cleanly in daylight.
    for y in [3.72, 3.44, 2.98, 2.54, 2.10, 1.66, 1.24] {
        both(|h| {
            let cx = 0.42 * h;
            s.block([cx - 0.17, y + 0.13, -0.26], [cx + 0.17, y + 0.17, -0.04], &RUBBER);
        });
    }
    // High-visibility white/amber hazard stripe on the lower mast.
    s.block([-0.10, 0.25, -0.10], [0.10, 0.55, 0.10], &AMBER);
    s.block([-0.10, 0.55, -0.10], [0.10, 0.85, 0.10], &WHITE);
    s
}

/// One emissive round bulb for the drag strip Christmas tree (radius 0.12 m, tinted by `Body::tint`).
pub fn tree_bulb() -> Solid {
    let mut s = Solid::default();
    let glow = own(1.0, Stuff::Tube);
    const SIDES: usize = 12;
    let ring = |k: usize, r: f32, z: f32| {
        let (sn, cs) = guns_core::math::sin_cos(k as f64 * core::f64::consts::TAU / SIDES as f64);
        [r * sn as f32, r * cs as f32, z]
    };
    let face: Vec<[f32; 3]> = (0..SIDES).map(|k| ring(k, 0.12, -0.06)).collect();
    s.face(&face, [0.0, 0.0, 1.0], &glow);
    for k in 0..SIDES {
        s.face(&[ring(k, 0.12, -0.06), ring(k + 1, 0.12, -0.06), ring(k + 1, 0.10, 0.04), ring(k, 0.10, 0.04)], [0.0; 3], &glow);
    }
    s
}

pub fn strip_wall() -> Solid {
    let mut s = Solid::default();
    s.block([-0.32, -0.10, -2.0], [0.32, 0.21, 2.0], &FACE);
    s.block([-0.20, 0.20, -2.0], [0.20, 0.78, 2.0], &WHITE);
    s.block([-0.21, 0.45, -1.96], [0.21, 0.74, 1.96], &PAINT);
    s
}

pub fn strip_line() -> Solid {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    // Two rows of chequers, painted on and driven over: the edges have crept and some of the white has gone.
    let (white, black) = (ink([0.46,0.46,0.44], Stuff::Dull), ink([0.036,0.036,0.038], Stuff::Dull));
    for row in 0..2 {
        for i in 0..22 {
            let worn = ((i * 7 + row * 5) % 9) as f32 / 9.;
            let (x, z, in_) = (-4.84 + 0.44 * i as f32, -0.44 + 0.44 * row as f32, 0.022 * worn);
            s.sheet(&[[x+in_,0.,z+0.012],[x+0.44,0.,z+in_],[x+0.43,0.,z+0.43-in_],[x+0.008,0.,z+0.44]], if (i + row) % 2 == 0 { &white } else { &black });
        }
    }
    s
}

/// A backlit chequer and an arrow. Turn the whole sign to face the approach.
pub fn strip_sign(left: bool) -> Solid {
    let mut s = Solid::default();
    let lit = ink([0.85, 0.90, 0.96], Stuff::Tube);
    let gold = ink([1., 0.55, 0.025], Stuff::Tube);
    both(|h| s.limb([h,-0.2,0.],[h,2.4,0.],[0.085;2],&STEEL));
    s.block([-1.9,1.8,-0.09],[1.9,3.8,0.09],&RUBBER);
    for i in 0..4 {
        for j in 0..4 {
            if (i+j)%2 == 0 {
                let (x,y) = (-1.68 + i as f32 * 0.39, 2.02 + j as f32 * 0.39);
                s.block([x,y,-0.11],[x+0.39,y+0.39,-0.09],&lit);
            }
        }
    }
    if left {
        s.block([0.56,2.65,-0.12],[1.68,2.95,-0.09],&gold);
        s.face(&[[0.76,2.05,-0.13],[0.06,2.8,-0.13],[0.76,3.55,-0.13]],[0.,0.,1.],&gold);
        return s;
    }
    s.block([0.72,2.05,-0.12],[1.02,3.12,-0.09],&gold);
    s.face(&[[0.12,2.9,-0.13],[0.87,3.62,-0.13],[1.62,2.9,-0.13]],[0.,0.,1.],&gold);
    s
}

pub fn rough_sign() -> Solid {
    let mut s = Solid::default();
    let lit = ink([0.95,0.96,1.], Stuff::Tube);
    let gold = ink([1.,0.46,0.015], Stuff::Tube);
    both(|x| s.limb([x,-0.22,0.],[x,2.,0.],[0.085;2],&STEEL));
    s.block([-1.9,1.35,-0.09],[1.9,3.55,0.09],&RUBBER);
    both(|side| {
        let z = side*0.12;
        let mut bar = |x,y,w,h,paint| s.block([x,y,z-0.01],[x+w,y+h,z+0.01],paint);
        bar(-1.78,1.45,3.56,0.055,&gold);
        bar(-1.78,3.4,3.56,0.055,&gold);
        bar(-1.42,2.4,2.84,0.33,&lit);
        bar(-0.41,2.73,1.22,0.52,&lit);
        bar(-1.42,2.73,0.92,0.13,&lit);
        for x in [-0.9,0.9] {
            let ring:Vec<_> = (0..12).map(|k| {
                let (sn,cs) = guns_core::math::sin_cos(k as f64 * core::f64::consts::TAU/12.);
                [x+0.27*sn as f32,2.24+0.27*cs as f32,z+side*0.04]
            }).collect();
            s.face(&ring,[0.,0.,0.],&gold);
        }
        for x in [-1.12,0.,1.12] {
            s.face(&[[x-0.53,1.59,z],[x,1.96,z],[x+0.53,1.59,z]],[0.,0.,0.],&lit);
        }
    });
    s
}

pub fn rough(shape:guns_life::Shape) -> Solid {
    use guns_life::{Shape,rough::{WATER,surface}};
    let mut s = Solid::default();
    let below = [0.,-3.,0.];
    let point = |x,z| [x as f32,surface(shape,x,z).max(-0.2) as f32,z as f32];
    match shape {
        Shape::TimberBridge => {
            let bark = ink([0.081,0.071,0.056],Stuff::Dull);
            let sill = ink([0.155,0.142,0.119],Stuff::Driftwood);
            let fill = ink([0.115,0.093,0.069],Stuff::Shingle);
            both(|side| {
                let x = 0.96*side;
                let start = s.corners.len();
                s.tube(&[[-5.25,0.19,0.18,0.16],[5.25,0.19,0.17,0.16]],9,|_,_| bark);
                for corner in &mut s.corners[start..] { corner.at[0]+=x; }
                let x = 1.43*side;
                s.block([x-0.065,0.425,-4.97],[x+0.065,0.555,4.97],&sill);
                // Packed abutments follow the existing tyre ramp and taper into the verge.
                for j in 0..2 {
                    let end = |k:i32,u:f64| {
                        let z = (5.+k as f64*1.5)*side as f64;
                        let mut p = point(u*(1.55+0.36*k as f64),z);
                        if u.abs()>1. { p[1] = -0.19; }
                        if k==2 { p[2]+=0.31*guns_core::math::sin(7.*u+z) as f32; }
                        p
                    };
                    for [l,r] in [[-1.42,-1.],[-1.,1.],[1.,1.42]] {
                        s.face(&[end(j,l),end(j,r),end(j+1,r),end(j+1,l)],below,&fill);
                    }
                }
            });
            for j in -16..16 {
                let z = j as f32*0.3125;
                let grey = 0.20+0.008*((j+20)*7%9) as f32;
                let wood = ink([grey,grey*0.93,grey*0.81],Stuff::Driftwood);
                let offset = 0.013*(j%4) as f32;
                s.block([-1.55+offset,0.35,z],[1.55+offset,0.43,z+0.299],&wood);
            }
        }
        Shape::Ford => {
            let bank = ink([0.126,0.118,0.103],Stuff::Shingle);
            let water = ink([0.025,0.053,0.058],Stuff::Creek);
            let edge = |i:u32,r:f64| {
                let (sn,cs) = guns_core::math::sin_cos((i%32) as f64*core::f64::consts::TAU/32.);
                let roughness = 0.045*guns_core::math::sin(7.*sn+19.*cs);
                let r = r+roughness;
                let x = 12.*cs*r;
                point(x,3.5*sn*r+0.65*guns_core::math::sin(x*0.52))
            };
            let wet = |k| {
                let (sn,cs) = guns_core::math::sin_cos(k as f64*core::f64::consts::TAU/32.);
                let x = 11.6*cs;
                [x as f32,WATER as f32,(3.4*sn+0.65*guns_core::math::sin(x*0.52)) as f32]
            };
            for i in 0..32 {
                for [r,t] in [[0.73,0.91],[0.91,1.],[1.,1.14],[1.14,1.32]] {
                    s.face(&[edge(i,r),edge(i+1,r),edge(i+1,t),edge(i,t)],below,&bank);
                }
                // Loose gravel and clumps of sedge stand outside the swept approaches.
                let [x,y,z] = edge(i,1.09);
                if x.abs()<2.3 || (x-5.).abs()<2.3 { continue }
                if i%2==0 {
                    let [a,_,b] = edge(i,0.82);
                    for k in 0..5 {
                        let rim = |m| {
                            let (sn,cs) = guns_core::math::sin_cos(m as f64*core::f64::consts::TAU/5.);
                            [a+0.29*cs as f32,0.095,b+0.21*sn as f32]
                        };
                        s.face(&[rim(k),rim(k+1),[a+0.05,0.31,b]],[a,0.08,b],&bank);
                    }
                }
                for j in -1i32..=1 {
                    let u = j as f32*0.053;
                    let h = 0.19+((i*3+j.unsigned_abs())%6) as f32*0.043;
                    s.face(&[[x+u,y-0.085,z],[x+u+0.034,y-0.085,z],[x+2.1*u,y+h,z+u]],below,
                        &ink([0.19,0.167,0.062],Stuff::Shingle));
                }
            }
            for i in 0..16 {
                let (a,b,c,d) = (wet(i),wet(i+1),wet(31-i),wet(32-i));
                if i<15 { s.face(&[a,b,c],below,&water); }
                if i>0 { s.face(&[c,d,a],below,&water); }
            }
        }
        Shape::TrailRock | Shape::TalusA | Shape::TalusB | Shape::TalusC | Shape::TalusD => {
            // Rotate the fracture pattern inside the tyre ellipse. All upper vertices sample the patch.
            let seed = match shape { Shape::TalusA=>1, Shape::TalusB=>2, Shape::TalusC=>3, Shape::TalusD=>4, _=>0 };
            let sides = 6+seed%3;
            let peak = [0.,surface(Shape::TrailRock,0.,0.) as f32,0.];
            let ring = |i:i32,r:f64| {
                let (sn,cs) = guns_core::math::sin_cos(i as f64*core::f64::consts::TAU/sides as f64+seed as f64*1.35);
                let radius = r*(0.89+0.026*((i*7+seed*3)%9) as f64);
                let (x,z) = (0.61*radius*cs,0.83*radius*sn);
                [x as f32,surface(Shape::TrailRock,x,z).max(-0.2) as f32,z as f32]
            };
            for i in 0..sides {
                let j = (i+1)%sides;
                let grey = 0.073+0.022*((i*7+seed)%5) as f32;
                let stone = ink([grey,grey*1.03,grey*1.09],Stuff::Dull);
                let (a,b) = (ring(i,0.48),ring(j,0.48));
                let (c,d) = (ring(i,0.78),ring(j,0.78));
                s.face(&[peak,a,b],below,&own(0.82+grey,Stuff::Dull));
                s.face(&[a,b,d],below,&own(0.63+grey,Stuff::Dull));
                s.face(&[a,c,d],below,&stone);
                s.face(&[c,d,ring(j,1.22),ring(i,1.22)],[0.,-0.1,0.],&stone);
            }
            for i in 0..5 {
                let (sn,cs) = guns_core::math::sin_cos((i*5+seed) as f64);
                let (x,z) = (0.83*cs as f32,1.01*sn as f32);
                let r = 0.054+0.019*((seed+i)%5) as f32;
                let rim = [[x-r,-0.09,z],[x,-0.09,z+r],[x+r,-0.09,z],[x,-0.09,z-r]];
                for k in 0..4 {
                    s.face(&[rim[k],rim[(k+1)%4],[x+0.02,r*0.61,z]],[x,-0.1,z],&IRON);
                }
            }
        }
        _ => {
            // Concentrate the mesh where the tyres cut down through the wet ridge.
            let lane = |z:f64| -0.15*guns_core::math::sin(1.6*z);
            let across = [-2.,-1.42,-1.13,-0.82,-0.54,0.,0.54,0.82,1.13,1.42,2.];
            s.skin([10,16],|i,j| {
                let z = j as f64*0.375-3.;
                point(across[i as usize]+lane(z),z)
            },below,&ink([0.062,0.047,0.035],Stuff::Mud));
            for side in [-0.82,0.82] {
                let pool = |i:i32,sign:f64| {
                    let z = i as f64*0.375;
                    let w = 0.17*(1.-(z/3.)*(z/3.));
                    [(side+lane(z)+sign*w) as f32,0.044,z as f32]
                };
                for i in -8..8 {
                    let (a,b,c,d) = (pool(i,-1.),pool(i,1.),pool(i+1,1.),pool(i+1,-1.));
                    let puddle = ink([0.043,0.037,0.03],Stuff::Puddle);
                    if i > -8 { s.face(&[a,b,c],below,&puddle); }
                    if i < 7 { s.face(&[c,d,a],below,&puddle); }
                }
            }
        }
    }
    s
}

pub fn bench() -> Solid {
    let mut s=Solid::default();
    let timber=ink([0.21,0.192,0.157],Stuff::Driftwood);
    both(|side| {
        let x=side*0.88;
        for z in [-0.22,0.22] {
            s.limb([x,-0.23,z],[x,0.48,z],[0.064;2],&IRON);
        }
        s.limb([x,0.32,-0.22],[x,1.12,-0.36],[0.054;2],&IRON);
    });
    for i in 0..3 {
        let z=i as f32*0.2-0.28;
        s.block([-1.18,0.45,z],[1.18,0.54,z+0.18],&timber);
        let y=0.66+i as f32*0.16;
        s.block([-1.18,y,-0.32],[1.18,y+0.14,-0.24],&timber);
    }
    for i in 0..5 {
        let w = 0.39-0.06*i as f32;
        let y = 0.14*i as f32;
        let grey = 0.12+0.05*(i*3%4) as f32;
        let rock = ink([grey,grey*1.04,grey*1.08],Stuff::Dull);
        let x = 1.82+0.03*(i%2) as f32;
        let rim = |k| {
            let (sn,cs) = guns_core::math::sin_cos(k as f64*1.047+i as f64);
            [x+w*sn as f32,y,0.8*w*cs as f32]
        };
        let crown = [x+0.035,y+0.18,0.01];
        for k in 0..6 {
            let (a,b) = (rim(k),rim((k+1)%6));
            let inside = [x,y,0.];
            s.face(&[a,b,crown],inside,&rock);
            s.face(&[a,b,[x,y-0.22,0.]],inside,&rock);
        }
    }
    s
}

// Short cab over the front axle. The grit hopper narrows to a conveyor between the frame rails.
pub fn plough_glass() -> Solid {
    let mut s=Solid::default();
    road_pane(&mut s,[8,3],8.,|i,j| {
        let t=j as f32/3.;
        let x=i as f32/4.-1.;
        [1.125*x,1.88+t*0.91,2.495-0.19*t-0.023*x*x]
    },[0.,2.2,1.2]);
    for h in [-1.,1.] {
        road_pane(&mut s,[1,3],6.,|i,j| {
            let t=j as f32/3.;
            [h*1.14,1.88+t*0.91,0.57+i as f32*(1.9-0.19*t)]
        },[0.,2.2,1.2]);
    }
    s
}

fn cab_band(s:&mut Solid,low:f32,high:f32,back:f32,front:f32) {
    let ring=|i:u32,j:u32| {
        let (x,z)=[(1.18,front-0.12),(1.15,front-0.04),(1.07,front),(-1.07,front),
            (-1.15,front-0.04),(-1.18,front-0.12),(-1.18,back+0.10),(-1.10,back),
            (1.10,back),(1.18,back+0.10)][i as usize%10];
        let (y,k)=[(low,0.975),(low+0.035,1.),(high-0.035,1.),(high,0.975)][j as usize];
        [x*k,y,1.4+(z-1.4)*k]
    };
    let centre=[0.,(low+high)*0.5,1.4];
    s.skin([10,3],ring,centre,&PAINT);
    for j in [0,3] { s.face(&(0..10).map(|i|ring(i,j)).collect::<Vec<_>>(),centre,&PAINT); }
}

pub fn plough(near: bool) -> [Solid;4] {
    let mut s = Solid::default();
    let mut hopper=Solid::default();
    let mut trim=Solid::default();
    let mut gear=Solid::default();
    let mud = ink([0.105,0.072,0.048],Stuff::Dull);
    s.block([-0.68,0.58,-3.15],[0.68,1.14,2.77],&IRON);
    cab_band(&mut s,1.15,1.88,0.42,2.52);
    // Black gasket under the windscreen and the stitched brow of the instrument panel.
    s.block([-1.13,1.875,2.425],[1.13,1.92,2.49],&RUBBER);
    dash_skin(&mut s,[10,4],|i,j| {
        let x=i as f32*0.21-1.05;
        let t=j as f32/4.;
        [x,1.965+0.048*t-0.022*x*x,2.06+0.37*t]
    },[0.,1.7,2.27],2.06,2.43,1.97);
    s.block([-1.18,1.88,0.42],[1.18,2.79,0.52],&DARK);
    cab_band(&mut s,2.77,2.91,0.39,2.36);
    s.block([-1.06,1.81,2.10],[1.06,1.93,2.49],&PLASTIC);
    s.block([-0.69,1.16,2.51],[0.69,1.77,2.56],&RUBBER);
    s.block([-1.21,0.72,2.55],[1.21,1.02,2.79],&IRON);
    hopper.block([-1.18,0.67,-3.18],[1.18,1.02,-2.97],&IRON);
    hopper.block([-0.41,1.09,-2.98],[0.41,1.55,0.20],&DARK);
    for z in [-2.97,0.14] {
        hopper.block([-1.18,1.43,z],[1.18,2.37,z+0.07],&PAINT);
    }
    // The hopper is full to the lip at its centre, falling away to all four sides.
    let grit=ink([0.235,0.156,0.096],Stuff::Dull);
    let load=if near { 12 } else { 4 };
    hopper.skin([load,load],|i,j| {
        let x=2.*i as f32/load as f32-1.;
        let z=2.*j as f32/load as f32-1.;
        let chips=((i*43+j*31+i*j*7)%17) as f32*0.005;
        [1.09*x,2.30+0.47*(1.-x.abs())*(1.-z*z)+chips,1.49*z-1.38]
    },[0.,1.5,-1.38],&grit);
    hopper.block([-0.37,0.59,-3.32],[0.37,1.64,-3.15],&IRON);
    hopper.block([-0.48,0.51,-3.53],[0.48,0.60,-3.04],&STEEL);
    s.block([-1.15,1.72,2.83],[1.15,1.79,2.92],&IRON);
    for h in [-1_f32,1.] {
        let mut panel = |x:f32,y:f32,z:f32,w:f32,r:f32,d:f32,i:&Ink| {
            s.block([h*x-w,y-r,z-d],[h*x+w,y+r,z+d],i);
        };
        panel(0.52,1.55,1.14,0.24,0.07,0.27,&SEAT);
        panel(0.52,1.91,0.87,0.24,0.41,0.07,&SEAT);
        panel(1.13,2.31,1.07,0.05,0.46,0.04,&DARK);
        let mut panel = |x:f32,y:f32,z:f32,w:f32,r:f32,d:f32,i:&Ink| {
            trim.block([h*x-w,y-r,z-d],[h*x+w,y+r,z+d],i);
        };
        panel(1.34,2.27,2.23,0.12,0.24,0.055,&RUBBER);
        panel(1.34,2.27,2.17,0.103,0.212,0.01,&ink([1.;3],Stuff::Silvered));
        panel(0.94,1.89,2.87,0.17,0.13,0.09,&RUBBER);
        panel(0.94,1.89,2.97,0.146,0.108,0.015,&LAMP);
        panel(0.71,1.29,2.85,0.037,0.5,0.04,&IRON);
        panel(1.14,2.31,0.58,0.04,0.46,0.074,&PAINT);
        panel(1.15,2.32,2.34,0.022,0.44,0.033,&RUBBER);
        panel(1.19,1.74,0.79,0.027,0.036,0.133,&RUBBER);
        panel(1.22,1.75,0.79,0.017,0.018,0.113,&STEEL);
        panel(1.214,1.43,0.57,0.019,0.29,0.024,&STEEL);
        panel(0.96,1.36,2.54,0.17,0.11,0.04,&LAMP);
        panel(0.96,0.86,-3.18,0.14,0.07,0.025,&TAIL);
        panel(1.16,2.39,-1.38,0.073,0.052,1.61,&PAINT);
        let mut panel = |x:f32,y:f32,z:f32,w:f32,r:f32,d:f32,i:&Ink| {
            gear.block([h*x-w,y-r,z-d],[h*x+w,y+r,z+d],i);
        };
        panel(1.01,0.78,-0.27,0.21,0.24,0.51,&STEEL);
        for z in [-1.95,1.65] {
            panel(0.99,1.13,z,0.27,0.043,0.64,&IRON);
            panel(0.99,0.71,z-0.64,0.24,0.4,0.032,&RUBBER);
        }
        if near {
            panel(1.18,1.8,0.71,0.022,0.035,0.12,&IRON);
            panel(1.19,1.63,1.46,0.012,0.04,0.93,&WHITE);
            for j in 0..18 {
                let r = 0.008*((j*7)%11+1) as f32;
                let z=0.51+j as f32*0.11;
                let x=h*1.184;
                s.face(&[[x,1.16,z-0.056],[x,1.16,z+0.056],[x,1.16+2.*r,z+0.031],
                    [x,1.16+r,z-0.049]],[0.,1.24,z],&mud);
            }
            for z in [-0.65,0.10] { panel(1.02,0.78,z,0.22,0.26,0.03,&IRON); }
            for y in [0.46,0.77,1.06] { panel(1.,y,0.69,0.24,0.027,0.22,&STEEL); }
        }
        s.limb([h*1.14,1.83,2.48],[h*1.11,2.81,2.29],[0.05,0.054],&PAINT);
        for y in [2.09,2.45] { s.limb([h*1.12,y,2.38],[h*1.35,y,2.24],[0.019;2],&IRON); }
        hopper.sheet(&[[h*0.61,1.19,-2.97],[h*1.15,2.39,-2.97],[h*1.15,2.39,0.2],[h*0.61,1.19,0.2]],&DARK);
        for i in 0..6 {
            let z = -2.91+i as f32*0.61;
            hopper.limb([h*0.66,1.18,z],[h*1.20,2.39,z],[0.05;2],&PAINT);
        }
        s.limb([h*0.42,0.81,2.71],[h*0.42,0.68,3.54-h*0.13],[0.09;2],&IRON);
        if near {
            for j in 0..12 {
                let y = 1.19+j as f32*0.05;
                let x=0.34*h;
                s.face(&[[x-0.34,y,2.58],[x+0.34,y,2.58],[x+0.34,y+0.016,2.58],
                    [x-0.34,y+0.016,2.58]],[0.,y,2.4],&STEEL);
            }
            s.limb([h*0.87,1.92,2.55],[h*0.48,2.03,2.50],[0.013;2],&IRON);
            s.limb([h*0.93,2.,2.51],[h*0.09,2.06,2.50],[0.014;2],&RUBBER);
            gear.limb([h*0.52,1.23,2.75],[h*0.61,1.03,3.04],[0.077;2],&DARK);
            gear.limb([h*0.61,1.03,3.04],[h*0.68,0.74,3.49-h*0.19],[0.039;2],&STEEL);
            let hose=[[h*0.27,1.06,2.72],[h*0.38,1.28,3.02],[h*0.56,1.26,3.17],
                [h*0.67,1.14,3.19],[h*0.61,1.02,3.04]];
            for pair in hose.windows(2) { gear.limb(pair[0],pair[1],[0.021;2],&RUBBER); }
            for j in 0..7 {
                let x=h*(0.74+j as f32*0.075);
                let r=((j*19)%7) as f32*0.009;
                trim.block([x-0.037,1.17,1.17],[x+0.037,1.19+r,2.23],&WHITE);
            }
        }
    }
    [s,hopper,trim,gear]
}

pub fn blade() -> Solid {
    let mut s = Solid::default();
    for i in 0..12 {
        let edge = |j:i32| {
            let y = j as f32*0.09;
            [y,3.56+0.82*(y-0.58)*(y-0.58)]
        };
        let [a,b] = edge(i);
        let [c,d] = edge(i+1);
        let paint = match i {0=>STEEL,1=>IRON,11=>RUBBER,_=>PAINT};
        for r in [-0.04,0.04] {
            s.face(&[[-1.65,a,b+0.46+r],[1.65,a,b-0.46+r],[1.65,c,d-0.46+r],[-1.65,c,d+0.46+r]],
                   [0.,(a+c)*0.5,(b+d)*0.5],&paint);
        }
        if (2..9).contains(&i) {
            let x=(i*17%11) as f32*0.25-1.28;
            let at=|x:f32,t:f32| [x,a+(c-a)*t,b+(d-b)*t-x*0.279+0.045];
            s.face(&[at(x,0.1),at(x+0.36,0.53),at(x+0.05,0.32)],[0.,0.4,3.],&STEEL);
        }
        if i%2!=0 { continue }
        let (c,d)={ let [y,z]=edge(i+2); (y,z) };
        for j in -2..=2 {
            let x = j as f32*0.81;
            s.limb([x,a,b-x*0.279-0.06],[x,c,d-x*0.279-0.06],[0.031;2],&IRON);
        }
    }
    for h in [-1.,1.] {
        // The flexible flap turns the crest forward below the windscreen.
        s.face(&[[0.,1.06,3.76],[h*1.64,1.06,3.76-h*0.46],[h*1.64,1.79,4.05-h*0.46],
            [0.,1.79,4.05]],[0.,1.,3.2],&DARK);
        s.face(&[[0.,1.06,3.75],[h*1.64,1.06,3.75-h*0.46],[h*1.64,1.79,4.04-h*0.46],
            [0.,1.79,4.04]],[0.,1.,4.7],&PAINT);
        s.limb([0.,1.79,4.05],[h*1.64,1.79,4.05-h*0.46],[0.024;2],&RUBBER);
        s.limb([h*1.61,0.94,3.2-h*0.45+0.45],[h*1.61,1.96,3.65-h*0.45],[0.025;2],&AMBER);
    }
    s
}

pub fn beacon() -> Solid {
    let mut s = Solid::default();
    s.block([-0.16,-0.08,-0.16],[0.16,0.,0.16],&RUBBER);
    s.block([-0.13,0.,-0.13],[0.13,0.19,0.13],&AMBER);
    s.block([-0.10,0.02,0.13],[0.10,0.17,0.15],&LAMP);
    s
}

pub fn chains() -> Solid {
    let mut s = Solid::default();
    for i in 0..20 {
        let at = |j:f64,x:f32,r:f32| {
            let (a,b) = guns_core::math::sin_cos(j*core::f64::consts::PI/10.);
            [x,r*a as f32,r*b as f32]
        };
        let j = i as f64;
        s.limb(at(j,0.39,0.83),at(j+1.,0.39,0.83),[0.018;2],&STEEL);
        s.limb(at(j,0.39,0.83),at(j,0.28,1.),[0.017;2],&STEEL);
        s.limb(at(j,0.28,1.),at(j+0.5,-0.27,1.),[0.017;2],&STEEL);
    }
    s
}

pub fn service_star() -> Solid {
    let mut s=Solid::default();
    for h in [-1.,1.] {
        for (x,r,paint) in [(1.21,0.22,IRON),(1.215,0.18,ink([1.,0.66,0.04],Stuff::Tube))] {
            let tip=|i:i32| {
                let (a,b)=guns_core::math::sin_cos(i as f64*core::f64::consts::PI/5.);
                let d=if i%2==0 { r } else { 0.46*r };
                [h*x,1.55+d*b as f32,1.52+d*a as f32]
            };
            for i in 0..10 { s.sheet(&[[h*x,1.55,1.52],tip(i),tip(i+1)],&paint); }
        }
    }
    s
}

pub fn yard(lit:bool) -> Solid {
    let mut s=Solid::default();
    let bulb=if lit {ink([1.,0.76,0.39],Stuff::Tube)} else {GLASS};
    s.block([-0.07,-0.25,-0.07],[0.07,4.1,0.07],&STEEL);
    s.limb([0.,4.,0.],[0.,4.18,-0.86],[0.055;2],&IRON);
    s.block([-0.32,4.08,-1.23],[0.32,4.22,-0.55],&IRON);
    s.block([-0.28,4.02,-1.2],[0.28,4.08,-0.6],&bulb);
    s.block([-0.81,1.26,-0.18],[0.81,2.52,-0.08],&IRON);
    s.block([-0.76,1.31,-0.19],[0.76,2.47,-0.18],&AMBER);
    s.block([-0.27,1.72,-0.2],[0.64,2.04,-0.19],&RUBBER);
    s.block([-0.32,2.,-0.2],[0.07,2.31,-0.19],&RUBBER);
    for x in [-0.14,0.44] {
        s.block([x-0.12,1.5,-0.2],[x+0.12,1.78,-0.19],&RUBBER);
    }
    s.limb([-0.48,1.98,-0.21],[-0.64,1.5,-0.21],[0.06;2],&RUBBER);
    s.limb([-0.59,1.71,-0.21],[-0.18,1.8,-0.21],[0.045;2],&RUBBER);
    s
}

/// Open bead, rounded shoulders and two grooves around the tread.
pub fn kart_tyre(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 18 } else { 10 };
    let section = [[0.19,0.01],[0.33,0.],[0.37,0.035],[0.37,0.08],[0.36,0.09],[0.37,0.10],
        [0.37,0.14],[0.36,0.15],[0.37,0.16],[0.37,0.20],[0.33,0.235],[0.19,0.225],[0.19,0.01]];
    let simple = [section[0],section[2],section[9],section[11],section[0]];
    let profile = if near { &section[..] } else { &simple[..] };
    for edge in profile.windows(2) {
        s.skin([sides,1], |i,j| {
            let (x,z) = guns_core::math::sin_cos(core::f64::consts::TAU*i as f64/sides as f64);
            let [r,y] = edge[j as usize];
            [r*x as f32,y,r*z as f32]
        },[0.,0.12,-0.27],&RUBBER);
    }
    s
}

pub fn kerb() -> Solid {
    let mut s = Solid::default();
    let paint = own(0.82,Stuff::Dull);
    s.block([-0.32,-0.04,-0.98],[0.32,0.035,0.98],&FACE);
    s.face(&[[-0.31,0.037,-0.96],[0.29,0.037,-0.94],[0.30,0.037,0.94],[-0.26,0.037,0.95]],
        [0.;3],&paint);
    for (x,z) in [(-0.2,-0.46),(0.06,0.31),(0.18,0.66),(-0.24,0.12)] {
        s.face(&[[x,0.039,z],[x+0.07,0.039,z+0.17],[x+0.03,0.039,z-0.18]],[0.;3],&FACE);
    }
    s
}

/// Both approaches see the same little kart as on the map.
pub fn kart_sign() -> Solid {
    let mut s = Solid::default();
    let gold = ink([1.,0.46,0.015], Stuff::Tube);
    let lit = ink([0.85,0.90,0.96],Stuff::Tube);
    both(|x| s.limb([x,-0.22,0.],[x,2.,0.],[0.085;2],&STEEL));
    s.block([-1.9,1.35,-0.09],[1.9,3.55,0.09],&RUBBER);
    both(|side| {
        let z=side*0.12;
        for y in [1.45,3.39] { s.block([-1.78,y,z-0.01],[1.78,y+0.055,z+0.01],&gold); }
        s.block([-1.38,2.14,z-0.01],[1.38,2.31,z+0.01],&lit);
        s.limb([-0.42,2.68,z],[0.,2.26,z],[0.14;2],&lit);
        s.limb([0.26,2.29,z],[0.68,2.65,z],[0.08;2],&lit);
        for (x,y,r) in [(-0.88,1.98,0.29),(0.88,1.98,0.29),(-0.55,2.94,0.23)] {
            let ring:Vec<_> = (0..16).map(|k| {
                let (sn,cs) = guns_core::math::sin_cos(k as f64 * core::f64::consts::TAU/16.);
                [x+r*sn as f32,y+r*cs as f32,z+side*0.04]
            }).collect();
            s.face(&ring,[x,y,0.],&gold);
        }
    });
    s
}

/// Two steps of timber decking, with a steel rail along the back.
pub fn kart_stand(near: bool) -> Solid {
    let mut s = Solid::default();
    let timber = ink([0.24,0.15,0.084],Stuff::Dull);
    let faded = ink([0.33,0.23,0.15],Stuff::Dull);
    for (x,y) in [(-1.25,0.46),(0.,0.92)] {
        let n = if near { 6 } else { 1 };
        let wide = 1.25/n as f32;
        for i in 0..n {
            let left = x+i as f32*wide;
            s.block([left,y-0.09,-6.],[left+wide-0.008,y,6.],if i%3==0 { &faded } else { &timber });
        }
        s.block([x,y-0.43,-6.],[x+0.07,y-0.09,6.],&DARK);
    }
    for z in [-5.9,-3.,0.,3.,5.9] {
        s.block([1.13,-0.05,z-0.04],[1.21,1.92,z+0.04],&STEEL);
        s.block([-1.18,0.,z-0.06],[1.14,0.37,z+0.06],&IRON);
        s.block([0.12,0.37,z-0.06],[1.13,0.83,z+0.06],&IRON);
    }
    for y in [1.38,1.86] { s.block([1.14,y,-5.95],[1.2,y+0.06,5.95],&STEEL); }
    s
}
