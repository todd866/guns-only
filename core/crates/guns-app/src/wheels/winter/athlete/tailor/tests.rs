use super::*;
use super::super::super::{Seat, lift::Sway};

const LEGS: usize = 300;
const SLEEVE: usize = 134;
const GLOVE: usize = 97;
const ARMS: usize = 2 * (SLEEVE + GLOVE);

fn pt(xyz: [f32; 3]) -> P {
    P(f64::from(xyz[0]), f64::from(xyz[1]), f64::from(xyz[2]))
}

fn check_mesh_finite_and_valid(m: &Mesh, expected_tris: usize, label: &str) {
    let verts = m.streams()[0];
    assert_eq!(verts.len(), expected_tris * 3, "{label}: vertex count");
    let (tris, rem) = verts.as_chunks::<3>();
    assert!(rem.is_empty(), "{label}: trailing vertices");
    for (ti, tri) in tris.iter().enumerate() {
        for [pos, norm, col] in tri {
            assert!(pos.iter().all(|v| v.is_finite()), "{label} tri {ti} non-finite pos");
            assert!(norm.iter().all(|v| v.is_finite()), "{label} tri {ti} non-finite norm");
            assert!(col.iter().all(|v| v.is_finite()), "{label} tri {ti} non-finite col");
        }
        let a = pt(tri[0][0]);
        let b = pt(tri[1][0]);
        let c = pt(tri[2][0]);
        let area2 = b.sub(a).cross(c.sub(a)).len();
        assert!(area2 > 1e-6, "{label} tri {ti} degenerate area2={area2}");
    }
}

fn check_band_outward<const N: usize>(a: &[P; N], b: &[P; N], ca: P, cb: P, t_band: P, label: &str) {
    let cm = ca.lerp(cb, 0.5);
    for i in 0..N {
        let progress = b[i].sub(a[i]).dot(t_band);
        assert!(progress > 0.002, "{label} ring vertex {i} pinched/inverted: {progress}");
        let j = (i + 1) % N;
        for (p0, p1, p2) in [(a[i], a[j], b[j]), (a[i], b[j], b[i])] {
            let cross = p1.sub(p0).cross(p2.sub(p0));
            assert!(cross.len() > 1e-6, "{label} face {i} degenerate");
            let n = cross.norm();
            let tri_c = p0.add(p1).add(p2).mul(1.0 / 3.0);
            let off = tri_c.sub(cm);
            let rad = off.sub(t_band.mul(off.dot(t_band))).norm();
            assert!(n.dot(rad) > 0.15, "{label} face {i} inward normal {}", n.dot(rad));
        }
    }
}

// Compare both sides of the emitted seam, including the closing edge.
// The cinch must stay inside the cuff radius and advance towards the palm.
fn check_wrist_geometry(m: &Mesh, start: usize, cuff: Cuff, wrist: P, label: &str) {
    let vs = m.streams()[0];
    let split = start + 3 * SLEEVE;
    let sleeve = &vs[start..split];
    let glove = &vs[split..split + 3 * GLOVE];
    let mut cinch = [P(0., 0., 0.); 8];
    let mut rim_centre = P(0., 0., 0.);
    let mut cinch_centre = P(0., 0., 0.);
    for (i, &p) in cuff.ring.iter().enumerate() {
        let pos = p.v().to_f32();
        assert!(sleeve.iter().any(|v| v[0] == pos), "{label} sleeve misses cuff vertex {i}");
        assert_eq!(glove[6*i][0], pos, "{label} glove misses cuff vertex {i}");
        assert_eq!(glove[6*i + 1][0], cuff.ring[(i+1)%8].v().to_f32());
        assert_eq!(&glove[6*i + 2][..2], &glove[6*((i+1)%8) + 5][..2]);
        cinch[i] = pt(glove[6*i + 5][0]);
        rim_centre = rim_centre.add(p.mul(0.125));
        cinch_centre = cinch_centre.add(cinch[i].mul(0.125));
    }
    assert!(cinch_centre.sub(wrist).len() < 0.006, "{label} displaced cinch at wrist");
    for (i, &v) in cinch.iter().enumerate() {
        let size = v.sub(cinch_centre).len();
        assert!((0.032..0.034).contains(&size), "{label} cinch radius at {i} was {size}");
        assert!(size < cuff.ring[i].sub(rim_centre).len(), "{label} cinch outside cuff");
    }
    check_band_outward(&cuff.ring, &cinch, rim_centre, cinch_centre, cuff.tangent, label);
}

fn check_chase_arms(m: &Mesh, p: &Pose, pal: &Palette, label: &str) {
    check_mesh_finite_and_valid(m, ARMS, label);
    for si in 0..2 {
        let mut sleeve = Mesh::default();
        let cuff = draw_sleeve(&mut sleeve, p, pal, si);
        let start = si * (SLEEVE + GLOVE) * 3;
        assert_eq!(sleeve.streams()[0], &m.streams()[0][start..start + SLEEVE*3]);
        check_wrist_geometry(m, start, cuff, p.hand[si], label);
    }
}

#[test]
fn triangle_budget_and_first_person_path() {
    let r = Rider::new(Sport::Ski, 0.0, 0.0, 0.0);
    let p = compute_pose(&r, false, [0.0, -0.28], 0.0, Motion::default());
    let pal = palette(false);

    let mut legs = Mesh::default();
    draw_legs(&mut legs, &p, &pal);
    check_mesh_finite_and_valid(&legs, LEGS, "legs");

    let mut arms = Mesh::default();
    draw_arms_and_gloves(&mut arms, &p, &pal, Some((&r, Motion::default())));
    check_chase_arms(&arms, &p, &pal, "third-person arms");

    // Previous third-person outfit had 236 leg and 288 arm triangles.
    let added = legs.streams()[0].len() + arms.streams()[0].len() - 524 * 3;
    assert_eq!(added, 238 * 3);
    assert!(added * std::mem::size_of_val(&arms.streams()[0][0]) <= 26 * 1024);

    // Only the helmet camera should select the close shell and individual fingers.
    let camera = Seat::new(0, 0.).camera(1.78);
    let motion = Motion { helmet: Some((camera, 1.78)), ..Default::default() };
    let mut fp = Mesh::default();
    draw_arms_and_gloves(&mut fp, &p, &pal, Some((&r, motion)));
    let mut g0 = Mesh::default();
    let mut g1 = Mesh::default();
    glove::draw(&mut g0, &p, &pal, 0, &r, motion);
    glove::draw(&mut g1, &p, &pal, 1, &r, motion);
    // Only the first-person sleeve gets a 12-sided shell, bias folds and
    // a turned-back cuff. Cap the additional upload at 40 KiB for both arms.
    let close_tris=10+(7+4)*24;
    let old_tris=4+7*12;
    let expected_fp_verts=2*close_tris*3+g0.streams()[0].len()+g1.streams()[0].len();
    assert_eq!(fp.streams()[0].len(),expected_fp_verts);
    let added_bytes=(close_tris-old_tris)*2*3*std::mem::size_of_val(&fp.streams()[0][0]);
    assert!(added_bytes<=40*1024);
    for side in 0..2 {
        let mut shell_mesh=Mesh::default();
        shell(&mut shell_mesh,&p,&pal,side,p.torso_b.f);
        check_mesh_finite_and_valid(&shell_mesh,close_tris,"close sleeve");
    }
}

#[test]
fn sections_meet_unchanged_ends_and_preserve_palette_details() {
    let pal = palette(false);
    let hip = P(0.0, 0.87, 0.0);
    let knee = P(0.0, 0.43, 0.0);
    let t_thigh = knee.sub(hip).norm();
    let hint = P(1.0, 0.0, 0.0);

    for deg in [0.0_f64, 45.0, 90.0, 130.0] {
        let rad = deg.to_radians();
        let t_shin = P(0.0, -rad.cos(), -rad.sin()).norm();
        let ankle = knee.add(t_shin.mul(0.43));
        let bend = Bend::new(t_thigh, t_shin, hint);

        // Original ortho_frame chain must match the unchanged end frames exactly.
        let (rx0, ry0) = ortho_frame(t_thigh, hint);
        let (rxk, _) = ortho_frame(t_thigh.add(t_shin).norm(), rx0);
        let (rx1, ry1) = ortho_frame(t_shin, rxk);
        assert!(bend.rx0.sub(rx0).len() < 1e-12);
        assert!(bend.ry0.sub(ry0).len() < 1e-12);
        assert!(bend.rx1.sub(rx1).len() < 1e-12);
        assert!(bend.ry1.sub(ry1).len() < 1e-12);

        // Section frames at s = -1 and s = +1 match the unchanged bone frames with zero twist jump.
        let (ts0, _, rxs0, rys0) = bend.frame(-1.0);
        let (ts1, _, rxs1, rys1) = bend.frame(1.0);
        assert!(ts0.sub(t_thigh).len() < 1e-12);
        assert!(ts1.sub(t_shin).len() < 1e-12);
        assert!(rxs0.sub(rx0).len() < 1e-12 && rys0.sub(ry0).len() < 1e-12);
        assert!(rxs1.sub(rx1).len() < 1e-12 && rys1.sub(ry1).len() < 1e-12);

        // Fillet end centres lie cleanly on both bones at +/-span.
        let c_start = bend.center(knee, KNEE_SPAN, -1.0);
        let c_end = bend.center(knee, KNEE_SPAN, 1.0);
        assert!(c_start.sub(knee.sub(t_thigh.mul(KNEE_SPAN))).len() < 1e-12);
        assert!(c_end.sub(knee.add(t_shin.mul(KNEE_SPAN))).len() < 1e-12);

        // End rings r1 and r4 remain outside the fillet span along their bones.
        assert!(hip.lerp(knee, 0.50).sub(knee).len() > KNEE_SPAN + 0.05);
        assert!(knee.lerp(ankle, 0.45).sub(knee).len() > KNEE_SPAN + 0.05);

        // Straight limb keeps exact palette colours; 90 deg darkens inner fold and lifts outer cap.
        if deg == 0.0 {
            for face in 0..8 {
                assert_eq!(bend.shade(pal.pants_main, 0.0, 1.0, face, 8), pal.pants_main);
            }
        } else if deg == 90.0 {
            // In this bend plane +ry is forward (outside) -> faces 1..=2; -ry is back (inside) -> faces 5..=6.
            let outer = bend.shade(pal.pants_main, 0.0, 1.0, 1, 8);
            let inner = bend.shade(pal.pants_main, 0.0, 1.0, 5, 8);
            assert!(outer[2] > pal.pants_main[2] * 1.01, "outer cap should brighten slightly");
            assert!(inner[2] < pal.pants_main[2] * 0.85, "inner fold should darken");
        }
    }

    // Verify kneepad and arm stripes are preserved in the emitted triangles.
    let r = Rider::new(Sport::Ski, 0.0, 0.0, 0.0);
    let p = compute_pose(&r, false, [0.0, -0.30], 0.0, Motion { compression: 0.7, ..Default::default() });
    let mut legs = Mesh::default();
    draw_legs(&mut legs, &p, &pal);
    let leg_tris = legs.streams()[0].as_chunks::<3>().0;
    // Leg 0: bands are r0-r1 (0..16), r1-k0 (16..32), k0-k1 (32..48), k1-k2 (48..64).
    // Faces 1 and 2 of k1-k2 carry pants_patch (darker than pants_main).
    let patch_col = study::pigment(leg_tris[48 + 2][0][2]);
    let main_col = study::pigment(leg_tris[48][0][2]);
    assert!(patch_col[2] < main_col[2] * 0.65, "kneepad patch preserved");

    let mut arms = Mesh::default();
    draw_arms_and_gloves(&mut arms, &p, &pal, Some((&r, Motion::default())));
    let arm_tris = arms.streams()[0].as_chunks::<3>().0;
    // Six cap triangles and three eight-panel bands precede the sleeve stripe.
    // The reflected pattern keeps the accent and stitching together.
    for band_start in [54usize, 70] {
        for face in [0usize, 4] {
            let c = study::pigment(arm_tris[band_start + face * 2][0][2]);
            assert!(c[0] > 0.5 && c[0] > c[2] * 5.0, "arm stripe preserved at {band_start} face {face}");
        }
        for i in 0..8 {
            let a=arm_tris[band_start+2*i];
            let b=arm_tris[SLEEVE+GLOVE+band_start+2*(7-i)];
            let u=|v:[f32;3]|v[1].fract()*2.;
            assert_eq!(u(a[0][2]),u(b[1][2]));
            assert_eq!(u(a[1][2]),u(b[0][2]));
            let colour=study::pigment(b[0][2]);
            assert_eq!(colour[0]>colour[2]*5.,matches!(i,0|4));
        }
        let c_main = study::pigment(arm_tris[band_start + 2][0][2]);
        assert!(c_main[2] > c_main[0] * 5.0, "jacket main preserved at {band_start}");
    }
}

#[test]
fn bent_joints_never_pinch_or_invert_through_deep_crouch() {
    let leg_sections=KNEE_SECTIONS;
    let arm_sections=ELBOW_SECTIONS;
    let hip = P(0.0, 0.44, 0.0);
    let joint = P(0.0, 0.0, 0.0);
    let t0 = P(0.0, -1.0, 0.0);

    for roll_deg in [0.0_f64, 37.0, 90.0, 143.0] {
        let rr = roll_deg.to_radians();
        let hint = P(rr.cos(), 0.0, rr.sin());
        let mut prev_leg: Option<[[P; 8]; 4]> = None;
        let mut prev_arm: Option<[[P; 8]; 3]> = None;

        for deg in 0..=155 {
            let rad = f64::from(deg).to_radians();
            let t1 = P(0.0, -rad.cos(), -rad.sin()).norm();
            let bend = Bend::new(t0, t1, hint);

            // Check 4-section knee + transitions from r1 and to r4.
            let r1_c = hip.lerp(joint, 0.50);
            let r4_c = joint.add(t1.mul(0.43 * 0.45));
            let r1 = make_ring::<8>(r1_c, bend.rx0, bend.ry0, 0.098, 0.101, 0.06);
            let r4 = make_ring::<8>(r4_c, bend.rx1, bend.ry1, 0.086, 0.092, -0.05);
            let ks = leg_sections.map(|sec| bend.ring::<8>(joint, KNEE_SPAN, 0.66, sec));
            let kc = leg_sections.map(|sec| bend.center(joint, KNEE_SPAN, sec.s));
            check_band_outward(&r1, &ks[0], r1_c, kc[0], t0, "leg r1->k0");
            for i in 0..3 {
                let s_mid = 0.5 * (leg_sections[i].s + leg_sections[i + 1].s);
                let (t_band, _, _, _) = bend.frame(s_mid);
                check_band_outward(&ks[i], &ks[i + 1], kc[i], kc[i + 1], t_band, "leg knee");
            }
            check_band_outward(&ks[3], &r4, kc[3], r4_c, t1, "leg k3->r4");
            if let Some(last) = prev_leg {
                for (ring, old) in ks.iter().zip(last.iter()) {
                    for (a, b) in ring.iter().zip(old.iter()) {
                        assert!(a.sub(*b).len() < 0.009, "leg discontinuity at roll={roll_deg} deg={deg}");
                    }
                }
            }
            prev_leg = Some(ks);

            // Check 3-section elbow + transitions from r1 and to r3.
            let sh = P(0.0, UPPER_ARM, 0.0);
            let ar1_c = sh.lerp(joint, 0.48);
            let ar3_c = joint.add(t1.mul(FOREARM * 0.58));
            let ar1 = make_ring::<8>(ar1_c, bend.rx0, bend.ry0, 0.068, 0.070, 0.0);
            let ar3 = make_ring::<8>(ar3_c, bend.rx1, bend.ry1, 0.059, 0.060, 0.0);
            let es = arm_sections.map(|sec| bend.ring::<8>(joint, ELBOW_SPAN, 0.56, sec));
            let ec = arm_sections.map(|sec| bend.center(joint, ELBOW_SPAN, sec.s));
            check_band_outward(&ar1, &es[0], ar1_c, ec[0], t0, "arm r1->e0");
            for i in 0..2 {
                let s_mid = 0.5 * (arm_sections[i].s + arm_sections[i + 1].s);
                let (t_band, _, _, _) = bend.frame(s_mid);
                check_band_outward(&es[i], &es[i + 1], ec[i], ec[i + 1], t_band, "arm elbow");
            }
            check_band_outward(&es[2], &ar3, ec[2], ar3_c, t1, "arm e2->r3");
            if let Some(last) = prev_arm {
                for (ring, old) in es.iter().zip(last.iter()) {
                    for (a, b) in ring.iter().zip(old.iter()) {
                        assert!(a.sub(*b).len() < 0.008, "arm discontinuity at roll={roll_deg} deg={deg}");
                    }
                }
            }
            prev_arm = Some(es);
        }
    }
}

#[test]
fn gloves_join_the_sleeve_through_bent_wrists_and_full_grips() {
    let r = Rider::new(Sport::Ski, 0., 0., 0.);
    let mut p = compute_pose(&r, false, [0., -0.28], 0., Motion::default());
    let pal = palette(false);
    let wrist = P(1., 2., 3.);
    let fore = P(0., -1., 0.);
    for si in 0..2 {
        p.hand[si] = wrist;
        p.elbow[si] = wrist.sub(fore.mul(FOREARM));
        p.shoulder[si] = p.elbow[si].sub(P(0., 0., UPPER_ARM));
        for az_deg in [0.0_f64, 45., 90., 135., 180., 270.] {
            let az = az_deg.to_radians();
            let axis = P(az.sin(), 0., az.cos());
            for bend_deg in [0.0_f64, 30., 60., 90., 115., 135.] {
                let angle = bend_deg.to_radians();
                let f = fore.mul(angle.cos()).add(axis.mul(angle.sin())).norm();
                let (r,u) = transport(fore, f, P(1., 0., 0.));
                p.hand_b[si] = Basis { r, u, f };
                for wrap in [0., 0.5, 1.] {
                    let mut m = Mesh::default();
                    let cuff = draw_sleeve(&mut m, &p, &pal, si);
                    mitten::draw(&mut m, &p, &pal, si, cuff, wrap);
                    check_mesh_finite_and_valid(&m, SLEEVE + GLOVE, "synthetic wrist mesh");
                    check_wrist_geometry(&m, 0, cuff, wrist, "synthetic wrist");
                }
            }
        }
    }
}

#[test]
fn sleeve_reaches_from_the_yoke_to_the_elbow_through_the_whole_arm_sweep() {
    let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)}.rot_f(-0.48).rot_r(0.72);
    let sh=P(2.,4.,8.);
    for out in [b.r,b.r.mul(-1.)] {
        for sweep in [b.u,b.u.mul(-1.),b.f,b.f.mul(-1.),b.f.add(b.u).norm()] {
            let mut last:Option<[[P;8];4]>=None;
            for degrees in 0..=135 {
                let (sin,cos)=f64::from(degrees).to_radians().sin_cos();
                let upper=out.mul(cos).add(sweep.mul(sin));
                let (arc,rows)=sleeve_head(sh,upper,out,b);
                let c=|s|arc.center(sh,SHOULDER_SPAN,s);
                for (i,pair) in shell_fit::CAP.windows(2).enumerate() {
                    let (s,t)=(pair[0],pair[1]);
                    check_band_outward(&rows[i],&rows[i+1],c(s),c(t),arc.frame((s+t)*0.5).0,"sleeve head");
                }
                let elbow=sh.add(upper.mul(UPPER_ARM));
                let (across,_)=transport(out,upper,b.f);
                let fore=upper.mul(-0.62).add(sweep.mul(cos*0.78)).sub(out.mul(sin*0.78)).norm();
                let bend=Bend::new(upper,fore,across);
                let rings=elbow_folds(&bend,elbow,shell_fit::hand(out,b));
                let e=|s|bend.center(elbow,ELBOW_SPAN,s);
                check_band_outward(&rows[3],&rings[0],c(1.),e(-1.),upper,"bicep");
                for (i,s) in [-1.,0.].into_iter().enumerate() {
                    check_band_outward(&rings[i],&rings[i+1],e(s),e(s+1.),bend.frame(s+0.5).0,"elbow pad");
                }
                if let Some(previous)=last {
                    for (a,z) in rows.iter().flatten().zip(previous.iter().flatten()) {
                        assert!(a.sub(*z).len()<0.005,"jump at {degrees} degrees");
                    }
                }
                last=Some(rows);
            }
        }
    }
}

#[test]
fn only_the_loaded_side_pulls_the_yoke_up_from_the_collar() {
    let r=Rider::new(Sport::Board,0.,0.,0.);
    for side in 0..2 {
        let mut p=compute_pose(&r,side==1,[0.12,-0.34],0.,Motion::default());
        let b=p.torso_b;
        p.elbow[side]=p.shoulder[side].sub(b.u.mul(UPPER_ARM));
        let [_,low]=yoke(&p);
        p.shoulder[side]=p.shoulder[side].add(b.f.mul(0.021));
        p.elbow[side]=p.shoulder[side].add(b.u.mul(UPPER_ARM));
        let [_,high]=yoke(&p);
        let moving=if side==0 {5}else{0};
        let change=high[moving].sub(low[moving]);
        assert!(change.dot(b.u)>0.012 && change.dot(b.f)>0.009);
        for i in [2,3,7,8,5-moving] {assert!(high[i].sub(low[i]).len()<1e-8)}
    }
}

#[test]
fn sleeve_frame_stays_continuous_through_forward_extension() {
    let r = Rider::new(Sport::Board, 0., 0., 0.);
    let mut p = compute_pose(&r, false, [0., -0.28], 0., Motion::default());
    let pal = palette(false);
    // Projecting the torso's forward axis onto the upper arm used to flip
    // the stripe through 180 degrees as the elbow passed directly ahead.
    for si in 0..2 {
        for lateral in [false, true] {
            let mut prev: Option<Mesh> = None;
            for step in -5..=5 {
                let angle = (0.1 * f64::from(step)).to_radians();
                let b = if lateral { p.torso_b.rot_u(angle) } else { p.torso_b.rot_r(angle) };
                p.elbow[si] = p.shoulder[si].add(b.f.mul(UPPER_ARM));
                p.hand[si] = p.elbow[si].add(p.torso_b.rot_r(0.47).f.mul(FOREARM));
                let mut sleeve = Mesh::default();
                draw_sleeve(&mut sleeve, &p, &pal, si);
                check_mesh_finite_and_valid(&sleeve, SLEEVE, "extended arm");
                if let Some(last) = &prev {
                    for (a, b) in sleeve.streams()[0].iter().zip(last.streams()[0]) {
                        assert!(pt(a[0]).sub(pt(b[0])).len() < 0.002, "sleeve vertex jump at {step}");
                        assert!(pt(a[1]).dot(pt(b[1])) > 0.995, "sleeve normal flip at {step}");
                    }
                }
                prev = Some(sleeve);
            }
        }
    }
}

#[test]
fn elbow_gathers_build_up_on_the_inside_and_pull_flat_at_extension() {
    let joint=P(0.,0.,0.);
    let upper=P(0.,-1.,0.);
    for degree in [0_f64,35.,71.,96.,120.,138.] {
        let (s,c)=degree.to_radians().sin_cos();
        let bend=Bend::new(upper,P(0.,-c,s),P(1.,0.,0.));
        let rows=elbow_folds(&bend,joint,1.);
        for (i,pair) in rows.windows(2).enumerate() {
            let t=i as f64-1.;
            let centre=|s|bend.center(joint,ELBOW_SPAN,s);
            check_band_outward(&pair[0],&pair[1],centre(t),centre(t+1.),bend.frame(t+0.5).0,"gather");
        }
        for (index,row) in rows.into_iter().enumerate() {
            let flat=bend.garment(joint,4+index,1.);
            let changes=std::array::from_fn::<_,8,_>(|i|flat[i].sub(row[i]).len());
            if degree==0. {assert!(changes.iter().all(|v|*v<1e-9));}
            if degree>=71. {
                assert!(changes.iter().any(|v|*v>0.001));
                assert!(changes.iter().any(|v|*v<1e-9));
            }
        }
    }
}

#[test]
fn getup_sweep_all_sports_seats_and_sides_stays_stable_and_continuous() {
    for sport in [Sport::Ski, Sport::Board] {
        for second in [false, true] {
            let pal = palette(second);
            for side in [-1.0_f64, 1.0] {
                let mut r = Rider::new(sport, 4.0, 72.0, 190.0);
                r.vz = 12.0;
                r.yaw = 0.41;
                let mut prev_legs: Option<[[f32; 3]; LEGS * 3]> = None;
                let mut prev_arms: Option<[[f32; 3]; ARMS * 3]> = None;

                for tick in 0..=145_u32 {
                    r.fallen = tick <= 144;
                    r.edge = side * 0.49 * (1.0 - smooth01(f64::from(tick), 0.0, 75.0));
                    let hit = Catch { side, ticks: tick, ..Default::default() };
                    let rise = f64::from(tick.saturating_sub(62).min(82)) / 82.0;
                    let m = Motion { catch: r.fallen.then_some(hit), rise, ..Default::default() };
                    let mut p = compute_pose(&r, second, [0.17, -0.37], 4.0, m);
                    if r.fallen {
                        impact::support(&mut p, &r, V3::UP, 0.0);
                    }

                    let mut legs = Mesh::default();
                    draw_legs(&mut legs, &p, &pal);
                    check_mesh_finite_and_valid(&legs, LEGS, "getup legs");

                    let mut arms = Mesh::default();
                    draw_arms_and_gloves(&mut arms, &p, &pal, Some((&r, m)));
                    check_chase_arms(&arms, &p, &pal, "getup arms");

                    // Check both loaded knees through the fall and push-up.
                    for si in 0..2 {
                        let t_thigh = p.knee[si].sub(p.hip[si]).norm();
                        let t_shin = p.ankle[si].sub(p.knee[si]).norm();
                        let lb = Bend::knee(t_thigh, t_shin, p.foot_b[si].r);
                        let k1=lb.ring::<8>(p.knee[si],KNEE_SPAN,0.66,KNEE_SECTIONS[1]);
                        let k2=lb.ring::<8>(p.knee[si],KNEE_SPAN,0.66,KNEE_SECTIONS[2]);
                        check_band_outward(&k1, &k2, lb.center(p.knee[si], KNEE_SPAN, -1.0 / 3.0),
                            lb.center(p.knee[si], KNEE_SPAN, 1.0 / 3.0), lb.t_mid, "getup knee");
                    }

                    // Frame-to-frame vertex stability across the whole fall and push-up.
                    let cur_legs: [[f32; 3]; LEGS * 3] = std::array::from_fn(|i| legs.streams()[0][i][0]);
                    let cur_arms: [[f32; 3]; ARMS * 3] = std::array::from_fn(|i| arms.streams()[0][i][0]);
                    let limit = if tick == 145 { 1e-4 } else { 0.16 };
                    if let Some(old) = prev_legs {
                        for (a, b) in cur_legs.iter().zip(old.iter()) {
                            let d = pt(*a).sub(pt(*b)).len();
                            assert!(d < limit, "getup legs jump {sport:?} {second} {side} t={tick}: {d}");
                        }
                    }
                    if let Some(old) = prev_arms {
                        for (a, b) in cur_arms.iter().zip(old.iter()) {
                            let d = pt(*a).sub(pt(*b)).len();
                            assert!(d < limit, "getup arms jump {sport:?} {second} {side} t={tick}: {d}");
                        }
                    }
                    prev_legs = Some(cur_legs);
                    prev_arms = Some(cur_arms);
                }
            }
        }
    }
}

// In a straight T, the surface emitted on either side must recover every
// rest vertex, including the axial offset along the biased seam.
#[test]
fn rest_vertices_survive_the_rig_and_reverse_on_the_second_arm() {
    let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
    for side in [-1.,1.] {
        let out=b.r.mul(side);
        let hand=shell_fit::hand(out,b);
        let sh=P(0.205*side,0.470,0.);
        let el=sh.add(out.mul(UPPER_ARM));
        let ha=el.add(out.mul(FOREARM));
        let bend=Bend::new(out,out,b.f);
        let (_,cap)=sleeve_head(sh,out,out,b);
        let elbow=elbow_folds(&bend,el,hand);
        let wrist=shell_fit::forearm(&bend,el,ha,hand);
        let rings=cap.into_iter().chain(elbow).chain([wrist]);
        for (row,ring) in rings.enumerate() {
            for (i,pt) in ring.into_iter().enumerate() {
                let j=if side>0. {(8-i)%8}else{i};
                let [x,y,z]=local(pattern::SLEEVE[row][j]);
                assert!(pt.sub(P(side*x,z,y)).len()<1e-9,"side {side} row {row} point {i}");
            }
        }
    }
}

#[test]
fn the_standing_jacket_preserves_every_body_dart() {
    let b=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
    let rider=Rider::new(Sport::Board,0.,0.,0.);
    let mut p=compute_pose(&rider,false,[0.,0.],0.,Motion::default());
    p.pelvis_pos=P(0.,0.,0.);
    p.pelvis_b=b;
    p.torso_b=b;
    p.shoulder_c=P(0.,0.49,0.);
    for (i,side) in [-1.,1.].into_iter().enumerate() {
        p.knee[i]=p.hip[i].sub(b.u.mul(0.45));
        p.shoulder[i]=P(0.205*side,0.47,0.);
        p.elbow[i]=p.shoulder[i].add(b.r.mul(UPPER_ARM*side));
    }
    let rows=skirt(&p).into_iter().chain([body_row(&p,4)]).chain(yoke(&p)).chain([body_row(&p,7)]);
    for (row,ring) in rows.enumerate() {
        for (i,pt) in ring.into_iter().enumerate() {
            let [x,y,z]=local(pattern::BODY[row][i]);
            assert!(pt.sub(P(x,z,y)).len()<1e-9,"body row {row} point {i}");
        }
    }
}

// Cast slightly off the local vertical through the stitched shell. A
// positive hit on the jacket above the root keeps the cap under cloth.
// Check all eight points rather than testing only the shoulder socket.
fn sleeve_under_yoke(p:&Pose,pal:&Palette) {
    let mut shell=Mesh::default();
    draw_torso_and_hood(&mut shell,p,pal,None);
    let jacket=&shell.streams()[0][..(7*10*2+8)*3];
    let ray=p.torso_b.vec(0.011,1.,0.027);
    for side in 0..2 {
        let mut arm=Mesh::default();
        draw_sleeve(&mut arm,p,pal,side);
        for i in 0..8 {
            let q=pt(arm.streams()[0][18+6*i][0]);
            let below=jacket.as_chunks::<3>().0.iter().any(|tri|{
                let a=pt(tri[0][0]);
                let e=pt(tri[1][0]).sub(a);
                let f=pt(tri[2][0]).sub(a);
                let h=ray.cross(f);
                let det=e.dot(h);
                if det.abs()<1e-12 {return false}
                let d=q.sub(a);
                let u=d.dot(h)/det;
                let v=ray.dot(d.cross(e))/det;
                u>=0. && v>=0. && u+v<=1. && f.dot(d.cross(e))/det>0.0005
            });
            assert!(below,"exposed sleeve root, side {side} point {i}");
        }
    }
}

#[test]
fn turns_grabs_and_passengers_keep_clean_mesh_and_sealed_wrists() {
    for sport in [Sport::Ski, Sport::Board, Sport::Wing] {
        for second in [false, true] {
            let pal = palette(second);
            let check = |p: Pose, ride: Option<(&Rider, Motion)>| {
                let mut legs = Mesh::default();
                draw_legs(&mut legs, &p, &pal);
                check_mesh_finite_and_valid(&legs, LEGS, "external legs");
                let mut arms = Mesh::default();
                draw_arms_and_gloves(&mut arms, &p, &pal, ride);
                check_chase_arms(&arms, &p, &pal, "external arms");
                sleeve_under_yoke(&p,&pal);
            };

            let mut r = Rider::new(sport, 0., 0., 0.);
            r.vz = 22.;
            r.edge = if second { -0.9 } else { 0.9 };
            let turn = Motion { compression: 0.8, ..Default::default() };
            check(compute_pose(&r, second, [0.12, -0.34], 1.2, turn), Some((&r, turn)));

            let mut r = Rider::new(sport, 0., 4., 0.);
            r.grounded = false;
            r.vz = 19.;
            r.wing = if sport == Sport::Wing { 1. } else { 0. };
            for grip in [Grip::Standard, Grip::Front, Grip::Back] {
                let grab = Motion { reach: 1., grip, ..Default::default() };
                check(compute_pose(&r, second, [0., -0.34], 0.5, grab), Some((&r, grab)));
            }

            let r = Rider::new(sport, 0., 20., 0.);
            let sway = Sway { seat: 0.08, torso: 0.04, shin: -0.06, boot: 0.05 };
            check(chair::pose(&r, second, false, 2., sway), None);
        }
    }
}

#[test]
fn nose_grab_keeps_the_sleeve_closed_as_the_wrist_rolls_over_the_tip() {
    use super::super::super::PARK;
    for second in [false,true] {
        let pal=palette(second);
        let front=usize::from(second);
        for switch in [false,true] {
            for duration in [35,36,159] {
                let mut s=Seat::new(1,if second {1.6}else{-1.6});
                s.run=PARK;s.ready();s.begin();s.switch=switch;
                s.line.grip=Grip::Front;
                let mut prev:Option<[P;2]>=None;
                let mut peak=[0_f64;2];
                for tick in 0..1370 {
                    s.grab=(1186..1186+duration).contains(&tick);
                    s.tick(false);
                    if tick<1185 {continue}
                    let mut p=spin::pose(&s,second);
                    let motion=Motion{grip:s.line.grip,reach:s.line.reach,posture:s.snow_posture(&mut [0.;2]),
                        ..Default::default()};
                    if motion.reach>0. {glove::outside_nose(&mut p,motion);}
                    let mut arms=Mesh::default();
                    draw_arms_and_gloves(&mut arms,&p,&pal,Some((&s.rider,motion)));
                    check_chase_arms(&arms,&p,&pal,"nose grab");
                    let rel=|v:P|v.sub(p.ankle[front]);
                    let now=[rel(p.hand[front]),rel(p.elbow[front])];
                    if let Some(last)=prev {
                        for i in 0..2 {peak[i]=peak[i].max(now[i].sub(last[i]).len());}
                    }
                    prev=Some(now);
                }
                eprintln!("nose steps {second} {switch} {duration} {peak:.4?}");
                assert!(peak[0]<0.115 && peak[1]<0.125);
                assert_eq!((s.falls,s.last.grab,s.last.spin,s.points),(0,duration>=36,0,if duration>=36 {150}else{0}));
            }
        }
    }
}

#[test]
fn the_jacket_covers_the_seat_and_the_front_gathers_above_the_knees() {
    for sport in [Sport::Ski,Sport::Board,Sport::Wing] {
        for second in [false,true] {
            let check=|p:Pose|{
                let pb=p.pelvis_b;
                let rows=skirt(&p);
                let rear=rows[0][7].lerp(rows[0][8],0.5).sub(p.pelvis_pos);
                // The back of the trousers at the widest part of the seat.
                assert!(rear.dot(pb.f)< -0.008-0.133*1.04-0.012);
                assert!(rear.dot(pb.u)< -0.104);
                for i in 0..10 {
                    let point=rows[0][i].sub(p.pelvis_pos);
                    if i==2 || i==3 {assert!(point.dot(pb.u)>rear.dot(pb.u)+0.044);}
                    for (j,pair) in rows.windows(2).enumerate() {
                        let axis=pb.u.lerp(p.torso_b.u,[0.,0.17,0.58][j]).norm();
                        let along=pair[1][i].sub(pair[0][i]).dot(axis);
                        assert!(along>0.005,"{sport:?} {second} row {j} corner {i}: {along}");
                    }
                }
            };
            let mut r=Rider::new(sport,0.,0.,0.);
            r.vz=21.;
            for step in 0..=20 {
                let t=step as f64/20.;
                r.edge=2.*t-1.;
                r.lateral_g=1.15*r.edge;
                for airborne in [true,false] {
                    r.grounded = !airborne;
                    r.wing=if sport==Sport::Wing && airborne {t}else{0.};
                    let motion=Motion{compression:1.-t,reach:if airborne {t}else{0.},tuck:t,..Default::default()};
                    check(compute_pose(&r,second,[0.12,-0.34],0.5,motion));
                }
            }
            let sway=Sway{seat:0.08,torso:0.04,shin:-0.06,boot:0.05};
            check(chair::pose(&r,second,false,2.,sway));
        }
    }
}

#[test]
fn boot_fold_has_room_for_the_shell_and_never_turns_inside_out() {
    let foot=Basis{r:P(1.,0.,0.),u:P(0.,1.,0.),f:P(0.,0.,1.)};
    let ankle=P(0.,0.,0.);
    for degrees in -55..=95 {
        let shin=foot.rot_r(f64::from(degrees).to_radians()).u.mul(-1.);
        for roll in [0.,0.74,1.6,2.44] {
            let across=foot.rot_r(f64::from(degrees).to_radians()).rot_u(roll).r;
            let rows=trouser_cuff(ankle,foot,shin,across);
            for pair in rows.windows(2) {
                let centre=|row:&[P;8]|row.iter().copied().fold(ankle,P::add).mul(0.125);
                let a=centre(&pair[0]);
                let b=centre(&pair[1]);
                check_band_outward(&pair[0],&pair[1],a,b,b.sub(a).norm(),"trouser cuff");
            }
            if (4..=15).contains(&degrees) {
                for (j,row) in rows.iter().enumerate() {
                    for &pt in row {
                        let radial=pt.sub(shin.mul(pt.dot(shin))).len();
                        assert!(radial>[0.073,0.088,0.082][j]);
                    }
                }
            }
        }
    }
}

#[test]
fn cuffs_follow_the_boot_through_the_grab_switch_absorption_and_chair_swing() {
    for second in [false,true] {
        for sport in [Sport::Board,Sport::Ski] {
            for phase in 0..3 {
                let mut r=Rider::new(sport,0.,0.,0.);
                r.vz=18.;
                r.edge=if second {-0.56}else{0.56};
                r.grounded=phase!=0;
                r.yaw=if phase==1 {PI}else{0.};
                let mut prev:Option<[[(V3,V3);8];2]>=None;
                for tick in 0..=120 {
                    let t=f64::from(tick)/120.;
                    let pulse=(t*PI).sin();
                    let p=if phase==2 {
                        let sway=(t*2.*PI).sin();
                        chair::pose(&r,second,false,t,Sway{
                            seat:0.08*sway,torso:0.04*sway,shin:-0.06*sway,boot:0.05*sway,
                        })
                    }else{
                        let m=if phase==0 {Motion{reach:pulse,tuck:pulse,..Default::default()}}
                            else {Motion{reverse:reverse(PI),compression:pulse,..Default::default()}};
                        compute_pose(&r,second,[0.07,-0.34],t,m)
                    };
                    let now=[0,1].map(|i|{
                        let shin=p.ankle[i].sub(p.knee[i]).norm();
                        let thigh=p.knee[i].sub(p.hip[i]).norm();
                        let axis=Bend::knee(thigh,shin,p.foot_b[i].r).rx1;
                        let rows=trouser_cuff(p.ankle[i],p.foot_b[i],shin,axis);
                        let end=surface::station(&rows.each_ref(),2);
                        let mut centre=P(0.,0.,0.);
                        for &v in &rows[2] {centre=centre.add(v.sub(p.ankle[i]).mul(0.125));}
                        assert!((0.040..0.043).contains(&centre.len()));
                        end.map(|(v,n)|(v-p.ankle[i].v(),n))
                    });
                    if let Some(last)=prev {
                        for (a,b) in now.into_iter().zip(last) {
                            for ((p,n),(q,m)) in a.into_iter().zip(b) {
                                assert!((p-q).length()<0.018 && n.dot(m)>0.95,
                                    "{sport:?} stance {second} phase {phase} tick {tick}");
                            }
                        }
                    }
                    prev=Some(now);
                }
            }
        }
    }
}

// Cast a spoke from inside the liner through the *drawn* panels. A radial
// bound on the cloth alone misses a wedge coming through a slanted facet.
fn cloth_distance(origin:P,dir:P,panels:&[[[f32;3];3]])->Option<f64> {
    let mut distance=None;
    for tri in panels.as_chunks::<3>().0 {
        let a=pt(tri[0][0]);
        let e=pt(tri[1][0]).sub(a);
        let f=pt(tri[2][0]).sub(a);
        let n=e.cross(f);
        let dot=n.dot(dir);
        if dot.abs()<1e-11 {continue}
        let rel=origin.sub(a);
        let t= -n.dot(rel)/dot;
        if t<=0. {continue}
        let w=dir.cross(rel);
        let u=f.dot(w)/dot;
        let v= -e.dot(w)/dot;
        if u>= -1e-6 && v>= -1e-6 && u+v<=1.000001 {
            distance=Some(t.min(distance.unwrap_or(t)));
        }
    }
    distance
}

#[test]
fn the_liner_stays_under_the_drawn_cuff_on_both_feet() {
    for sport in [Sport::Board,Sport::Ski,Sport::Wing] {
        let board=sport==Sport::Board;
        let mut least=f64::INFINITY;
        let mut open=0;
        let mut samples=0;
        let mut steep=1_f64;
        let mut worst=(0,0,0,0);
        for second in [false,true] {
            let pal=palette(second);
            for phase in 0..4 {
                for tick in 0..=60 {
                    let t=f64::from(tick)/60.;
                    let edge=0.94*(2.*PI*t).sin();
                    let mut r=Rider::new(sport,0.,0.,0.);
                    r.vz=21.;
                    r.edge=edge;
                    r.lateral_g=1.18*edge;
                    r.yaw=if phase==1 {PI}else{0.};
                    r.grounded=phase!=2;
                    let pulse=(t*PI).sin();
                    let p=if phase==3 {
                        let s=(t*2.*PI).sin();
                        chair::pose(&r,second,false,t,Sway{seat:0.08*s,torso:0.04*s,shin:-0.06*s,boot:0.05*s})
                    }else{
                        let mut m=Motion{reverse:reverse(r.yaw),compression:pulse,..Default::default()};
                        if phase==2 {m.reach=pulse;m.tuck=pulse;}
                        compute_pose(&r,second,[0.07,-0.34],t,m)
                    };
                    let (mut trousers,mut boots)=(Mesh::default(),Mesh::default());
                    draw_legs(&mut trousers,&p,&pal);
                    draw_boots(&mut boots,&p,&pal,board);
                    let legs=trousers.streams()[0];
                    let feet=boots.streams()[0];
                    for i in 0..2 {
                        let up=p.knee[i].sub(p.ankle[i]).norm();
                        steep=steep.min(p.foot_b[i].u.dot(up));
                        let panels=&legs[i*legs.len()/2+6*48..i*legs.len()/2+9*48];
                        // Six sole triangles, sixteen welt triangles, five
                        // sewn bands. Visit the top and just under its lip.
                        let top=i*feet.len()/2+22*3+4*48;
                        let row=|part:f64|-> [P;8] {std::array::from_fn(|j|{
                            let start=top+6*j;
                            pt(feet[start][0]).lerp(pt(feet[start+5][0]),part)
                        })};
                        for fraction in [0.45,1.] {
                            let rim=row(fraction);
                            let c=rim.iter().copied().fold(P(0.,0.,0.),P::add).mul(0.125);
                            for j in 0..16_usize {
                                let point=rim[j/2].lerp(rim[j.div_ceil(2)%8],if j%2==0 {0.}else{0.5});
                                let delta=point.sub(c);
                                if let Some(d)=cloth_distance(c,delta.norm(),panels) {
                                    let gap=d-delta.len();
                                    if gap<least {least=gap;worst=(phase,tick,i,j);}
                                }else{open+=1;}
                                samples+=1;
                            }
                        }
                    }
                }
            }
        }
        eprintln!("{sport:?} liner {samples} spokes, gap {least:.5} m at {worst:?}, missed {open}, shin cosine {steep:.3}");
        assert!(least>0.002 && open==0);
    }
}
