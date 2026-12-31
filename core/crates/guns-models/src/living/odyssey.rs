//! Scale Las Vegas skyline for the RC night sprint. A single batch for
//! each row of casinos, their marquees and the observation tower.
use super::shape::{Joint, Solid, Stuff, ink, own};

pub(super) fn skywheel() -> Solid {
    let mut s = Solid::default();
    let enamel = ink([0.84, 0.75, 0.60], Stuff::Enamel);
    let rim = own(1., Stuff::Tube);
    let light = ink([1., 0.74, 0.32], Stuff::Tube);
    let cabin = ink([0.025, 0.12, 0.18], Stuff::Glass);
    let hub = [0., 5.4, 0.];
    let seat = |i: i32| {
        let (x, y) = (i as f32 * core::f32::consts::TAU / 24.).sin_cos();
        [4.7 * x, 5.4 + 4.7 * y, 0.]
    };
    s.block([-2.55, -0.13, -0.98], [2.55, 0.28, 0.98], &enamel);
    for z in [-0.68, 0.68] {
        for x in [-2.3, 2.3] {
            s.limb([x, 0.28, z], [0., 5.4, z], [0.16, 0.09], &enamel);
        }
    }
    s.block([-0.28, 5.12, -0.82], [0.28, 5.68, 0.82], &rim);
    for i in 0..24 {
        let [x, y, _] = seat(i);
        s.moves(Joint::ObservationRim { hub });
        s.limb(seat(i), seat(i + 1), [0.084; 2], if i % 6 == 0 { &light } else { &rim });
        if i % 2 == 0 {
            s.limb(hub, seat(i), [0.045, 0.023], &enamel);
            s.moves(Joint::ObservationCabin { pin: seat(i) });
            // The buggy looks up through the bottom of an open-bottom block.
            let floor = y - 0.27;
            s.face(&[[x-0.31,floor,-0.39], [x+0.31,floor,-0.39],
                      [x+0.31,floor,0.39], [x-0.31,floor,0.39]], seat(i), &enamel);
            s.block(
                [x - 0.31, y - 0.27, -0.39],
                [x + 0.31, y + 0.22, 0.39],
                &cabin,
            );
            s.block(
                [x - 0.33, y + 0.22, -0.41],
                [x + 0.33, y + 0.3, 0.41],
                if i % 6 == 0 { &light } else { &enamel },
            );
        }
    }
    s.moves(Joint::Fixed);
    s
}

/// Recessed light bar between the wing stays. The vent ribs frame a
/// pair of stop lamps, sharing the packed shell's existing draw call.
pub(super) fn buggy(bytes: &[u8], close: bool) -> Solid {
    let mut s = super::kodiak::packed(bytes);
    let carbon = ink([0.012, 0.017, 0.021], Stuff::Dull);
    let red = ink([0.46, 0.005, 0.002], Stuff::StopStrip);
    let fin = ink([0.24, 0.27, 0.29], Stuff::Brushed);
    s.block([-0.102,0.215,-0.352], [0.102,0.259,-0.325], &carbon);
    // The lamp lenses and cooling fins share a backplate. Only their
    // outward faces show, leaving room for the wing on the TV mesh.
    let inside = [0.,0.23,-0.30];
    let mut panel = |x: f32, y: f32, z: f32, w: f32, h: f32, paint: &_| {
        s.face(&[[x-w,y,z],[x+w,y,z],[x+w,y+h,z],[x-w,y+h,z]],inside,paint);
    };
    for x in [-0.067, 0.067] {
        panel(x,0.228,-0.355,0.031,0.022,&red);
    }
    for y in [0.222,0.234,0.246] {
        panel(0.,y,-0.355,0.029,0.005,&fin);
    }
    // A louvred motor cover between the wing stays.
    panel(0.,0.256,-0.346,0.078,0.058,&carbon);
    for y in [0.267,0.284,0.301] {
        panel(0.,y,-0.348,0.063,0.005,&fin);
    }
    // Wrap a dark trailing lip over the bevel of the baked aerofoil.
    let ivory = ink([0.86,0.81,0.66], Stuff::Enamel);
    s.block([-0.188,0.354,-0.422],[0.188,0.370,-0.301],&carbon);
    for side in [-1.,1.] {
        s.block([side*0.082-0.008,0.248,-0.351],[side*0.082+0.008,0.357,-0.326],&fin);
        for (x,w,paint) in [(0.088,0.032,&ivory),(0.131,0.014,&own(1.,Stuff::Paint))] {
            let top = |u:f32, z:f32| [side*u,0.372,z];
            s.face(&[top(x,-0.421),top(x+w,-0.421),top(x+w+0.037,-0.302),top(x+0.037,-0.302)],inside,paint);
        }
        if close {
            for z in [-0.391,-0.329] {
                let x = side*0.061;
                s.block([x-0.009,0.369,z-0.009],[x+0.009,0.374,z+0.009],&fin);
                s.block([x-0.004,0.373,z-0.004],[x+0.004,0.377,z+0.004],&carbon);
            }
        }
    }
    s
}

#[test]
fn observation_cabins_stay_clear_of_the_pad_and_share_the_spoke_radius() {
    let s = skywheel();
    let mut pins = Vec::new();
    for c in &s.corners {
        if c.joint[0] != 21 { continue; }
        let [x, y, _] = c.pivot;
        let radius = x.hypot(y - 5.4);
        assert!((radius - 4.7).abs() < 0.001);
        assert!(5.4 - radius + (c.at[1] - y) > 0.28);
        if !pins.contains(&c.pivot) { pins.push(c.pivot); }
    }
    assert_eq!(pins.len(), 12);
    assert!(s.corners.iter().any(|c| c.joint[0] == 20));
    assert!(s.corners.iter().filter(|c| c.at[1] <= 0.28).all(|c| c.joint[0] == 0));
}

pub(super) fn strip(near: bool) -> Solid {
    let mut s = Solid::default();
    let brass = ink([0.78, 0.38, 0.09], Stuff::Brushed);
    let dark = ink([0.036, 0.064, 0.11], Stuff::Glass);
    let pearl = ink([0.77, 0.65, 0.54], Stuff::Paint);
    let neon = own(1., Stuff::Tube);
    let gold = ink([1., 0.40, 0.06], Stuff::Tube);
    let bronze = ink([0.19, 0.085, 0.039], Stuff::Brushed);
    let suite = ink([0.65, 0.32, 0.095], Stuff::Tube);
    let shade = ink([0.012, 0.022, 0.036], Stuff::Paint);
    for (wing, (z, h)) in [(-5., 2.8), (-1.8, 4.6), (1.4, 3.6)].into_iter().enumerate() {
        s.block([-1., -0.12, z - 1.41], [1., h, z + 1.41], &dark);
        for end in [-1.5, 1.4] {
            s.block(
                [-1.03, -0.12, z + end],
                [1.04, h + 0.08, z + end + 0.1],
                &pearl,
            );
        }
        for j in 1..6 {
            let y = h * j as f32 / 6.;
            if j % 2 == 0 {
                s.face(&[[1.025,y,z-1.4],[1.025,y,z+1.4],[1.025,y+0.065,z+1.4],[1.025,y+0.065,z-1.4]],
                    [0.,y,z], &brass);
                continue;
            }
            s.block(
                [1., y, z - 1.4],
                [1.03, y + 0.065, z + 1.4],
                &gold,
            );
        }
        // The glass bays wrap past the marquee. Keep each window a single
        // quad, with dark reveals between rooms and a few lamps left on.
        if near {
            for floor in 2..6 {
                let low = h * floor as f32 / 6. + 0.085;
                let high = h * (floor+1) as f32 / 6. - 0.045;
                for bay in 0..6 {
                    let a = z - 1.35 + bay as f32 * 0.46;
                    let b = a + 0.393;
                    let pane = match (wing * 19 + floor * 7 + bay * 13 + floor * bay) % 17 {
                        0 | 4 => &suite,
                        3 | 8 | 9 => &shade,
                        _ => continue,
                    };
                    s.face(&[[1.012,low,a],[1.012,low,b],[1.012,high,b],[1.012,high,a]], [0.,0.,z], pane);
                }
            }
            for post in [-1.31, 1.31] {
                s.block([1.39,-0.12,z+post-0.045], [1.48,0.69,z+post+0.045], &bronze);
            }
            s.face(&[[1.566,0.69,z-1.46],[1.566,0.69,z+1.46],[1.566,0.76,z+1.46],[1.566,0.76,z-1.46]], [0.,0.,z], &neon);
        }
        s.block([-1.05, h, z - 1.56], [1.06, h + 0.16, z + 1.56], &neon);
        s.block([1., 0.67, z - 1.48], [1.56, 0.79, z + 1.48], &brass);
    }
    // Deco sunburst at both ends of the row. An inset lobby, fluted
    // piers and a projecting canopy break up the silhouette from the grid.
    for (z, sign, h) in [(-6.5,-1.,2.8),(2.9,1.,3.6)] {
        let mut panel = |x: f32, y: f32, r: f32, top: f32, depth: f32, color| {
            let at = z + sign * depth;
            s.face(&[[x-r,y,at],[x+r,y,at],[x+r,top,at],[x-r,top,at]], [0.,1.,0.], color);
        };
        panel(0., 0., 0.85, h-0.14, 0.012, &dark);
        for i in -3i32..=3 {
            let y = h - 0.13 - i.abs() as f32 * 0.24;
            panel(i as f32 * 0.214, 0.78, 0.078, y, 0.024, if i == 0 { &neon } else { &brass });
        }
        if near {
            for x in [-0.64,-0.32,0.,0.32,0.64] {
                panel(x, 0., 0.022, 0.7, 0.027, &brass);
            }
            for i in -4i32..=4 {
                let x = i as f32 * 0.18;
                let at = z + sign * 0.048;
                s.face(&[[x*0.16-0.024,0.78,at],[x*0.16+0.024,0.78,at],
                    [x+0.042,1.64-x.abs(),at],[x-0.042,1.64-x.abs(),at]], [0.,1.,0.], &gold);
            }
        }
        let edge = z + sign * 0.34;
        s.block([-0.93,0.65,z.min(edge)], [0.93,0.78,z.max(edge)], &bronze);
        s.block([-0.91,0.68,edge-0.015], [0.91,0.735,edge+0.015], &gold);
    }
    for side in [-1., 1.] {
        s.limb(
            [side * 0.71, 0., 4.8],
            [side * 0.12, 5.7, 4.8],
            [0.1, 0.1],
            &pearl,
        );
    }
    s.block([-0.13, 0., 4.67], [0.13, 8.7, 4.93], &pearl);
    for (i, r) in [0.55, 0.82, 0.94, 0.81, 0.62].into_iter().enumerate() {
        let y = 5.68 + i as f32 * 0.15;
        s.block(
            [-r, y, 4.8 - r],
            [r, y + 0.15, 4.8 + r],
            if i % 2 == 0 { &neon } else { &dark },
        );
    }
    s.block([-0.07, 8.7, 4.73], [0.07, 8.9, 4.87], &gold);
    s
}

// Black glass with stepped gold mullions and a beacon at the apex.
pub(super) fn pyramid(near: bool) -> Solid {
    let mut s = Solid::default();
    let glass = ink([0.026, 0.052, 0.08], Stuff::Glass);
    let gold = ink([0.88, 0.41, 0.09], Stuff::Brushed);
    let neon = own(1., Stuff::Tube);
    let plinth = ink([0.17, 0.125, 0.093], Stuff::Paint);
    s.block([-3.,-0.14,-3.], [3.,0.13,3.], &plinth);
    let corners = [[-3., 0., -3.], [3., 0., -3.], [3., 0., 3.], [-3., 0., 3.]];
    let apex = [0., 5.2, 0.];
    for (i, a) in corners.into_iter().enumerate() {
        let b = corners[(i + 1) % 4];
        s.face(&[a, b, apex], [0., 1., 0.], &glass);
        s.limb(a, apex, [0.046; 2], &gold);
        if near {
            // Slim bronze ribs taper towards the cap. Stop them before
            // they coalesce into a bright spot against the sky.
            let rib = ink([0.16,0.094,0.048], Stuff::Brushed);
            for k in 1..8 {
                let from = |t: f32, h: f32| {
                    let project = |axis: usize| (a[axis] + (b[axis]-a[axis])*t)*(1.005-h);
                    [project(0),5.2*h,project(2)]
                };
                let t = k as f32 / 8.;
                s.face(&[from(t-0.005,0.),from(t+0.005,0.),from(t+0.005,0.776),from(t-0.005,0.776)],
                    [0.,1.,0.], &rib);
            }
        }
        for j in 1..9 {
            let t = j as f32 / 9.;
            let edge = |p: [f32; 3]| [p[0] * (1. - t), 5.2 * t, p[2] * (1. - t)];
            s.limb(
                edge(a),
                edge(b),
                [0.024; 2],
                if j == 1 || j == 7 { &neon } else { &gold },
            );
        }
    }
    s.block([-0.09, 5.11, -0.09], [0.09, 5.36, 0.09], &neon);
    s
}

#[test]
fn odyssey_landmarks_keep_their_silhouette_and_mesh_budget() {
    for build in [strip, pyramid] {
        let (near, far) = (build(true), build(false));
        let limits = |s: &Solid| std::array::from_fn::<_, 3, _>(|axis| {
            s.corners.iter().map(|c| c.at[axis].abs()).fold(0.0, f32::max)
        });
        assert!(limits(&near).into_iter().zip(limits(&far)).all(|(a,b)| (a-b).abs() < 0.01));
        assert!(near.indices.len() > far.indices.len());
        assert!(near.indices.len() <= 700*3 && far.indices.len() <= 440*3,
            "{} near, {} far", near.indices.len()/3, far.indices.len()/3);
    }
}

/// Folding service tent. Keep the roof, worktop and tool chest in both
/// silhouettes. Even the low buggy camera can see the fabric underside.
pub(super) fn pit(close: bool) -> Solid {
    let mut s = Solid::default();
    let cloth = own(0.54, Stuff::Dull);
    let canvas = ink([0.78,0.75,0.65], Stuff::Dull);
    let frame = ink([0.46,0.49,0.50], Stuff::Brushed);
    let dark = ink([0.021,0.027,0.035], Stuff::Dull);
    let chest = own(0.32, Stuff::Enamel);
    let corners = [[-2.,2.5,-2.],[2.,2.5,-2.],[2.,2.5,2.],[-2.,2.5,2.]];
    for (i, &[x,y,z]) in corners.iter().enumerate() {
        let a = [x,y,z];
        let b = corners[(i+1)%4];
        // The fabric is two-sided. A second coincident face would hide the
        // outside panels. Recess the lining below the seams instead.
        let edge = |t: f32| [x+(b[0]-x)*t,y,z+(b[2]-z)*t];
        for (lo,hi,paint) in [(0.,0.09,&canvas),(0.09,0.91,&cloth),(0.91,1.,&canvas)] {
            s.face(&[edge(lo),edge(hi),[0.,3.55,0.]],[0.,2.,0.],paint);
        }
        let hem = |p: [f32;3]| [p[0]*0.985,2.46,p[2]*0.985];
        s.face(&[hem(a),hem(b),[0.,3.47,0.]],[0.,4.,0.],&canvas);
        s.face(&[a,b,[b[0],2.22,b[2]],[x,2.22,z]],[0.,2.,0.],&cloth);
        let (px,pz) = (x*0.92,z*0.92);
        s.limb([px,-0.13,pz],[px,2.5,pz],[0.043;2],&frame);
        s.block([px-0.14,-0.12,pz-0.14],[px+0.14,0.19,pz+0.14],&dark);
        if close {
            s.limb([px,1.80,pz],[px*0.63,2.42,pz],[0.022;2],&frame);
            s.limb([px,1.80,pz],[px,2.42,pz*0.63],[0.022;2],&frame);
        }
    }
    // Windbreak, bench and a wheeled drawer unit.
    let liner = ink([0.041,0.060,0.071], Stuff::Dull);
    s.block([-1.82,0.,1.78],[1.82,2.38,1.83],&liner);
    s.block([-1.82,1.93,1.76],[1.82,2.08,1.84],&cloth);
    s.block([-1.82,1.86,1.76],[1.82,1.90,1.84],&canvas);
    s.block([-1.62,0.85,0.49],[1.62,0.94,1.48],&frame);
    s.block([-1.52,-0.12,0.58],[-0.58,0.85,1.39],&dark);
    s.block([0.55,-0.12,0.56],[1.52,0.85,1.39],&chest);
    if close {
        for y in [0.21,0.40,0.59,0.78] {
            s.block([0.61,y,0.524],[1.46,y+0.029,0.57],&frame);
        }
        // Charger, two spare battery packs, and a raised timing screen.
        s.block([-1.26,0.94,0.79],[-0.62,1.08,1.23],&dark);
        for x in [-1.19,-0.94] {
            s.block([x,1.08,0.86],[x+0.17,1.18,1.15],&chest);
        }
        s.block([0.71,0.94,1.07],[0.78,1.52,1.15],&dark);
        s.block([0.25,1.19,1.],[1.24,1.81,1.08],&dark);
        s.block([0.30,1.24,0.99],[1.19,1.76,1.],&ink([0.03,0.10,0.14],Stuff::Glass));
        for i in 0..4 {
            let y = 1.30 + i as f32*0.12;
            s.block([0.36,y,0.98],[0.65+0.11*i as f32,y+0.035,0.99],&own(0.8,Stuff::Tube));
        }
    }
    s
}
