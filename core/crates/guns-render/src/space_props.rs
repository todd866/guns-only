//! Procedural world props for space mode: tunnel work lamps, large cavern mining rigs, and drifting rock & ice chips.
//!
//! All geometry is generated procedurally from the rock's geometry and seed.

use crate::space_mesh::{Mesh, PropVertex, RockField};
use guns_core::{Quat, Rng, V3, v3};
use std::f32::consts::TAU;

/// Maximum dynamic/work point lights uploaded to the shader each frame.
pub const MAX_LAMPS: usize = 24;

/// One world-space point light (tunnel work lamp or cavern machine flood/beacon).
#[derive(Clone, Copy, Debug)]
pub struct LampLight {
    pub pos: V3,
    /// Linear RGB intensity (scaled for PBR attenuation).
    pub color: [f32; 3],
    /// Reach radius in metres.
    pub range: f32,
    /// Moving light index: 0 = static, 1 = sweeping flood A, 2 = sweeping flood B, 3 = pulsing amber beacon.
    pub motion: u8,
    pub dir: V3,
}

/// One instanced drifting rock or ice chip.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ChipInstance {
    /// Base world position xyz, w = radius in metres.
    pub base_pos: [f32; 4],
    /// Slow drift velocity xyz (m/s), w = material (0.0 = dark rock, 1.0 = pale ice).
    pub drift: [f32; 4],
    /// Tumbling spin axis xyz (unit), w = spin rate (rad/s).
    pub spin: [f32; 4],
    /// Initial orientation quaternion xyzw.
    pub init_q: [f32; 4],
}

/// All procedural props derived once from a [`RockField`].
pub struct WorldProps {
    /// Static world-space prop mesh (tunnel work lamp fixtures + two cavern mining machines).
    pub mesh: Mesh<PropVertex>,
    /// Shared unit faceted chip mesh (20 triangles, instanced).
    pub chip_mesh: Mesh<PropVertex>,
    /// Drifting rock & ice chip instances near the mouth and in the cavern.
    pub chips: Vec<ChipInstance>,
    /// Tunnel work lamps and cavern machine lights.
    pub lamps: Vec<LampLight>,
}

const RIG_YELLOW: ([f32; 3], [f32; 4]) = ([0.78, 0.56, 0.12], [0.22, 0.52, 0.0, 0.0]);
const RIG_STEEL: ([f32; 3], [f32; 4]) = ([0.24, 0.26, 0.30], [0.90, 0.30, 0.0, 1.0]);
const RIG_DARK: ([f32; 3], [f32; 4]) = ([0.11, 0.12, 0.15], [0.80, 0.44, 0.0, 1.0]);
const RIG_CUTTER: ([f32; 3], [f32; 4]) = ([0.62, 0.66, 0.72], [0.95, 0.20, 0.0, 1.0]);
const LAMP_WARM: ([f32; 3], [f32; 4]) = ([1.0, 0.80, 0.46], [0.0, 0.2, 5.5, 0.0]);
const LAMP_COOL: ([f32; 3], [f32; 4]) = ([0.88, 0.95, 1.0], [0.0, 0.2, 6.2, 0.0]);
const BEACON_AMBER: ([f32; 3], [f32; 4]) = ([1.0, 0.48, 0.06], [0.0, 0.2, 5.2, 0.0]);
const STRIP_CYAN: ([f32; 3], [f32; 4]) = ([0.18, 0.85, 1.0], [0.0, 0.2, 4.2, 0.0]);
const STRIP_GOLD: ([f32; 3], [f32; 4]) = ([1.0, 0.72, 0.16], [0.0, 0.2, 4.0, 0.0]);

pub fn build_world_props(rock: &dyn RockField) -> WorldProps {
    let mut mesh = Mesh::default();
    let mut lamps = Vec::new();

    // 1. Work lamps strung along the haulage tunnel wall.
    for (pos, inward) in rock.lamps() {
        let up = inward.unit();
        let ref_v = if up.y.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) };
        let right = up.cross(ref_v).unit();
        let fwd = right.cross(up).unit();
        // Steel mounting bracket anchored into the drilled wall + caged warm flood strip.
        add_world_box(&mut mesh, pos - up * 0.6, right, up, fwd, [0.55, 0.85, 0.32], RIG_STEEL);
        add_world_box(&mut mesh, pos + up * 0.25, right, up, fwd, [0.42, 0.18, 1.45], RIG_YELLOW);
        add_world_box(&mut mesh, pos + up * 0.46, right, up, fwd, [0.34, 0.12, 1.32], LAMP_WARM);
        lamps.push(LampLight {
            pos: pos + up * 1.4,
            color: [6.5, 4.3, 1.9],
            range: 92.0,
            motion: 0,
            dir: up,
        });
    }

    // 1b. Industrial bulkhead portal ring at the tunnel mouth collar and docking guide beacons.
    let (mouth_p, mouth_n) = rock.mouth();
    build_portal_arch(&mut mesh, mouth_p + mouth_n * 1.5, mouth_n, 25.5, 12, STRIP_GOLD, true);
    build_portal_arch(&mut mesh, mouth_p - mouth_n * 14.0, mouth_n, 24.5, 12, STRIP_CYAN, false);

    if let Some(a) = rock.works() {
        build_works(&mut mesh, &mut lamps, a, mouth_n);
    }

    // Portal arches framing the cavern transition bays along the shaft.
    for (ci, &(cav_p, cav_r)) in rock.caverns().iter().enumerate() {
        let dir = (mouth_p - cav_p).unit_or(v3(0.0, 0.0, 1.0));
        let strip = if ci == 2 { BEACON_AMBER } else if ci == 1 { STRIP_GOLD } else { STRIP_CYAN };
        build_portal_arch(&mut mesh, cav_p + dir * (cav_r * 0.78), dir, 27.0, 10, strip, false);
    }

    // 2. Two large mining machines anchored at the working face in the cavern.
    let (mouth, mouth_out) = rock.mouth();
    let (cavern, cavern_r) = rock.cavern();
    let there = (cavern - mouth).unit();
    let side = there.cross(mouth_out).unit_or(v3(0.0, 1.0, 0.0));
    let up_ref = side.cross(there).unit();

    // Place rig 1 on the far working face slightly right-of-centre, rig 2 to the left-lower face, both clearly in view.
    let rig_dirs = [
        (there * 0.94 + side * 0.24 - up_ref * 0.14).unit(),
        (there * 0.86 - side * 0.44 + up_ref * 0.18).unit(),
    ];
    for (idx, ray) in rig_dirs.into_iter().enumerate() {
        // March from cavern centre out to the actual cavern rock wall so the rig sits cleanly anchored to rock.
        let mut t = 0.0_f64;
        while t < cavern_r * 1.5 {
            let d = rock.field(cavern + ray * t, 0.0);
            if d <= 2.0 {
                break;
            }
            t += (d * 0.6).max(1.5);
        }
        let wall_pos = cavern + ray * (t - 16.0).max(40.0);
        let wall_n = rock.out(cavern + ray * t);
        build_mining_rig(&mut mesh, &mut lamps, wall_pos, -wall_n, up_ref, idx);
    }

    // 3. Seeded slow-drifting chips of rock and ice near the tunnel mouth and throughout the cavern.
    let mut rng = Rng::stream(rock.seed(), "space-chips", 0);
    let mut chips = Vec::with_capacity(160);

    // Near the mouth: 65 chips drifting slowly over the crater apron and just above the shaft collar.
    for _ in 0..65 {
        let off = v3(rng.signed(), rng.signed(), rng.signed());
        let p = mouth + mouth_out * rng.range(6.0, 72.0) + off * rng.range(10.0, 78.0);
        if rock.field(p, 0.0) < 3.0 {
            continue;
        }
        let is_ice = if rng.chance(0.45) { 1.0 } else { 0.0 };
        let rad = rng.range(0.08, 0.34) as f32;
        let axis = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(v3(0.0, 1.0, 0.0));
        let q = Quat::from_axis_angle(axis, rng.range(0.0, guns_core::math::TAU)).normalized();
        chips.push(ChipInstance {
            base_pos: [p.x as f32, p.y as f32, p.z as f32, rad],
            drift: [
                rng.signed() as f32 * 0.35,
                rng.signed() as f32 * 0.35,
                rng.signed() as f32 * 0.35,
                is_ice,
            ],
            spin: [axis.x as f32, axis.y as f32, axis.z as f32, rng.range(0.12, 0.65) as f32],
            init_q: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
        });
    }

    // Inside the 600 m cavern: 95 chips of cut rock and ice floating lazily across the vault.
    for _ in 0..95 {
        let dir = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(v3(1.0, 0.0, 0.0));
        let p = cavern + dir * rng.range(25.0, cavern_r * 0.80);
        if rock.field(p, 0.0) < 6.0 {
            continue;
        }
        let is_ice = if rng.chance(0.48) { 1.0 } else { 0.0 };
        let rad = rng.range(0.18, 0.85) as f32;
        let axis = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(v3(0.0, 1.0, 0.0));
        let q = Quat::from_axis_angle(axis, rng.range(0.0, guns_core::math::TAU)).normalized();
        chips.push(ChipInstance {
            base_pos: [p.x as f32, p.y as f32, p.z as f32, rad],
            drift: [
                rng.signed() as f32 * 0.25,
                rng.signed() as f32 * 0.25,
                rng.signed() as f32 * 0.25,
                is_ice,
            ],
            spin: [axis.x as f32, axis.y as f32, axis.z as f32, rng.range(0.08, 0.45) as f32],
            init_q: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
        });
    }

    WorldProps { mesh, chip_mesh: build_chip_mesh(), chips, lamps }
}

/// Build one large (~34 m long) heavy asteroid mining machine anchored into the cavern rock face,
/// with rotary twin cutter drums, hydraulic grappling outriggers, floodlight mast and moving lights.
fn build_mining_rig(
    m: &mut Mesh<PropVertex>,
    lamps: &mut Vec<LampLight>,
    pos: V3,
    into_wall: V3,
    up_hint: V3,
    idx: usize,
) {
    let fwd = into_wall.unit();
    let right = fwd.cross(up_hint).unit_or(v3(1.0, 0.0, 0.0));
    let up = right.cross(fwd).unit();

    // Main armoured yellow-ochre & gunmetal frame (28 m long, 9 m wide, 7 m tall).
    add_world_box(m, pos, right, up, fwd, [4.2, 3.2, 11.5], RIG_STEEL);
    add_world_box(m, pos + up * 2.2 - fwd * 1.5, right, up, fwd, [3.6, 1.4, 7.5], RIG_YELLOW);
    // Aft power & radiator module.
    add_world_box(m, pos - fwd * 14.5, right, up, fwd, [3.4, 2.6, 3.8], RIG_DARK);
    for s in [-1.0_f64, 1.0] {
        add_world_box(m, pos - fwd * 15.0 + right * (s * 5.2), right, up, fwd, [1.6, 0.18, 4.2], RIG_STEEL);
    }

    // Forward telescopic cutting boom & huge twin rotary cutter drums pressed against the rock face.
    let head = pos + fwd * 15.0;
    add_world_box(m, pos + fwd * 11.8, right, up, fwd, [2.0, 1.9, 4.2], RIG_DARK);
    for s in [-1.0_f64, 1.0] {
        let drum_c = head + right * (s * 4.4);
        add_world_cylinder(m, drum_c, right, up, fwd, 3.8, 3.2, 14, RIG_CUTTER);
        // Dark steel yoke arm holding each cutter drum.
        add_world_box(m, head - fwd * 1.6 + right * (s * 3.0), right, up, fwd, [2.2, 1.1, 2.4], RIG_YELLOW);
    }

    // Four heavy hydraulic grappling outrigger legs extending outward and forward into the rock face.
    for (sx, sy) in [(-1.0_f64, -1.0_f64), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let leg_dir = (right * (sx * 0.72) + up * (sy * 0.58) + fwd * 0.38).unit();
        let leg_r = leg_dir.cross(fwd).unit_or(right);
        let leg_u = leg_r.cross(leg_dir).unit();
        add_world_box(m, pos + fwd * 4.5 + leg_dir * 7.5, leg_r, leg_u, leg_dir, [0.75, 0.75, 7.5], RIG_YELLOW);
        add_world_box(m, pos + fwd * 4.5 + leg_dir * 14.5, leg_r, leg_u, leg_dir, [1.45, 1.45, 1.1], RIG_DARK);
    }

    // High floodlight mast & glowing work light banks + rotating amber hazard beacons.
    let mast_top = pos + up * 9.5 + fwd * 3.5;
    add_world_box(m, pos + up * 6.2 + fwd * 3.5, right, up, fwd, [0.45, 3.4, 0.45], RIG_STEEL);
    add_world_box(m, mast_top, right, up, fwd, [3.2, 0.55, 0.65], RIG_YELLOW);
    add_world_box(m, mast_top + fwd * 0.55, right, up, fwd, [2.8, 0.38, 0.16], LAMP_COOL);
    add_world_box(m, mast_top - fwd * 0.55, right, up, fwd, [1.6, 0.34, 0.16], LAMP_WARM);

    // Amber hazard beacons on dorsal corners.
    for s in [-1.0_f64, 1.0] {
        let bpos = pos + up * 4.2 - fwd * 8.5 + right * (s * 3.4);
        add_world_box(m, bpos, right, up, fwd, [0.45, 0.55, 0.45], BEACON_AMBER);
    }

    // Real dynamic lights from the rig onto the cavern walls, cutter face and crystal seams!
    lamps.push(LampLight {
        pos: mast_top + up * 2.0 + fwd * 2.5,
        color: [22.0, 25.0, 29.0],
        range: 280.0,
        motion: if idx == 0 { 1 } else { 2 },
        dir: (fwd * 0.75 - up * 0.25).unit(),
    });
    lamps.push(LampLight {
        pos: pos - fwd * 12.0 + up * 6.0,
        color: [16.5, 7.8, 1.4],
        range: 190.0,
        motion: 3, // pulsing / rotating amber hazard beacon
        dir: -fwd,
    });
}

/// Faceted irregular icosahedral shard mesh (radius ~1.0, scaled per instance).
fn build_chip_mesh() -> Mesh<PropVertex> {
    let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let raw: [[f32; 3]; 12] = [
        [-1., t, 0.], [1., t, 0.], [-1., -t, 0.], [1., -t, 0.],
        [0., -1., t], [0., 1., t], [0., -1., -t], [0., 1., -t],
        [t, 0., -1.], [t, 0., 1.], [-t, 0., -1.], [-t, 0., 1.],
    ];
    // Deterministic slight elongation/irregularity so chips read as broken rock & ice flakes, not soccer balls.
    let scale = [1.22_f32, 0.68, 0.94];
    let verts: Vec<[f32; 3]> = raw
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let jitter = 0.82 + 0.34 * (((i * 37 + 13) % 11) as f32 / 10.0);
            [v[0] / l * scale[0] * jitter, v[1] / l * scale[1] * jitter, v[2] / l * scale[2] * jitter]
        })
        .collect();
    let faces: [[usize; 3]; 20] = [
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    let mut m = Mesh::default();
    for [a, b, c] in faces {
        let (pa, pb, pc) = (verts[a], verts[b], verts[c]);
        let e1 = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let e2 = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-5);
        let n = [n[0] / nl, n[1] / nl, n[2] / nl];
        let base = m.vertices.len() as u32;
        for p in [pa, pb, pc] {
            m.vertices.push(PropVertex { pos: p, normal: n, color: [1.0; 3], pbr: [0.0; 4] });
        }
        m.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
    m
}

/// Octagonal/12-sided structural steel bulkhead rib ring framing the tunnel mouth and cavern throats.
// The rust hoist and split ceramic stacks can be recognised from either direction, even with the HUD off.
fn build_works(mesh: &mut Mesh<PropVertex>, lights: &mut Vec<LampLight>, a: [V3; 8], n: V3) {
    let x = (a[6] - a[0]).unit();
    let y = x.cross(n);
    let rust = ([0.36, 0.098, 0.036], [0.51, 0.58, 0., 1.]);
    let enamel = ([0.65, 0.79, 0.82], [0.55, 0.32, 0., 0.]);
    let west = a[0] - n * 45.;
    let east = a[6] - n * 45.;
    let bar = |m: &mut Mesh<PropVertex>, p: V3, q: V3, size: f64, mat| {
        let z = (q-p).unit();
        let u = y.cross(z).unit_or(x);
        add_world_box(m, (p+q)*0.5, u, z.cross(u), z, [size,size,(q-p).length()*0.5], mat);
    };
    // Counterweights, service platform and lift ropes. Keep the landing axis unobstructed.
    for s in [-1.,1.] {
        let tower = west + x*(s*39.);
        for k in 0..4 {
            let h = 10.+f64::from(k)*12.;
            let deck = tower + n*h;
            add_world_box(mesh,deck,x,y,n,[4.9,14.8,0.38],RIG_DARK);
            for b in [-1.,1.] {
                let corner = deck + x*(b*4.8);
                bar(mesh,corner-y*14.+n*1.4,corner+y*14.+n*1.4,0.11,RIG_STEEL);
                for step in -3..=3 {
                    let post = corner + y*(step as f64*4.6);
                    bar(mesh,post,post+n*1.5,0.095,RIG_STEEL);
                }
            }
            add_world_box(mesh,deck-y*14.8-n*0.4,x,y,n,[1.7,0.13,0.14],LAMP_WARM);
        }
        for i in 0..3 {
            let rope = west+x*(s*(28.+i as f64*0.72));
            bar(mesh,rope-n*9.,rope+n*60.,0.12,RIG_CUTTER);
        }
        let car = west+x*(s*29.)+n*(if s>0. { 18. } else { 42. });
        add_world_box(mesh,car,x,y,n,[2.5,4.1,5.5],RIG_DARK);
        for i in -2..=2 {
            add_world_box(mesh,car+n*(i as f64*1.9),x,y,n,[2.7,4.4,0.56],RIG_STEEL);
        }
        add_world_box(mesh,car-y*4.5,x,y,n,[1.2,0.16,0.5],BEACON_AMBER);
    }
    // Paired tram rails curve around the shaft. The inset lamps lead to the matching portal.
    let origin = a[7]+n*208.;
    // Survey stakes stand clear of the openings. The wide approach has
    // pairs of amber boards, the narrow one a single strip of ice blue.
    let forward = (a[3]-origin).reject(n).unit();
    let lateral = n.cross(forward);
    for (sign,span,strip,color) in [(-1.,27.,STRIP_GOLD,[4.8,2.2,0.6]),(1.,19.,STRIP_CYAN,[0.75,2.6,3.7])] {
        let near = if sign < 0. { 66. } else { 74. };
        for hand in [-1.,1.] {
            let foot = origin+lateral*(sign*near+hand*span)+forward*18.;
            let mast = foot+n*18.;
            bar(mesh,foot-n*4.,mast,0.74,RIG_DARK);
            for s in [-1.,1.] {
                let peg = foot+lateral*(s*2.3)-n*1.5;
                bar(mesh,peg,foot+n*6.,0.36,RIG_STEEL);
            }
            for k in 0..3 {
                let p = mast-n*(k as f64*4.);
                add_world_box(mesh,p,lateral,forward,n,[1.35,0.92,1.48],RIG_STEEL);
                for face in [-1.,1.] {
                    let edge = p+forward*face;
                    if sign < 0. {
                        for t in [-1.,1.] {
                            add_world_box(mesh,edge+n*(t*0.48),lateral,forward,n,[1.1,0.16,0.24],strip);
                        }
                    } else {
                        add_world_box(mesh,edge,lateral,forward,n,[0.49,0.16,1.12],strip);
                    }
                }
            }
            lights.push(LampLight { pos:mast+forward*2.+n*2., color, range:29., motion:0, dir:forward });
            // Light the roof for loaded pilots looking back toward home.
            let centre = if sign<0. { 82. } else { 92. };
            let root = origin+lateral*(sign*centre+hand*(span-3.))+forward*54.;
            let lamp = root+n*29.;
            bar(mesh,root-n*5.,lamp,0.58,RIG_DARK);
            for level in [5.,15.,25.] {
                add_world_box(mesh,root+n*level,lateral,forward,n,[0.74,0.74,0.49],strip);
            }
            let arm = lamp-lateral*(hand*3.2);
            bar(mesh,lamp,arm,0.41,RIG_STEEL);
            bar(mesh,lamp-n*3.5,arm,0.18,RIG_STEEL);
            add_world_box(mesh,arm,lateral,forward,n,[0.86,1.8,0.63],RIG_DARK);
            add_world_box(mesh,arm+n*0.68,lateral,forward,n,[0.72,1.6,0.15],LAMP_WARM);
            lights.push(LampLight { pos:arm+n*2., color:color.map(|v| v*1.7+2.8),
                                    range:55., motion:0, dir:n });
        }
    }

    for (end, sign, mat) in [(west,-1.,STRIP_GOLD),(east,1.,STRIP_CYAN)] {
        let p = origin + x*(sign*63.) - y*103.;
        let q = end - y*44.;
        let dir = (q-p).unit();
        let lat = n.cross(dir);
        for side in [-1.,1.] {
            let shift = lat*(side*3.4)+n*0.7;
            bar(mesh,p+shift,q+shift,0.55,RIG_DARK);
            bar(mesh,p+shift+n*0.6,q+shift+n*0.6,0.21,RIG_CUTTER);
        }
        for k in 0..30 {
            let at = p + (q-p)*(k as f64/30.) + n*0.25;
            bar(mesh,at-lat*4.4,at+lat*4.4,0.4,RIG_STEEL);
            if k%3==0 {
                let lamp = at+lat*(sign*5.)+n*0.7;
                bar(mesh,lamp-dir*1.3,lamp+dir*1.3,0.33,mat);
            }
        }
    }
    for sign in [-1., 1.] {
        let base = west + x * (sign * 39.);
        for b in [-1., 1.] {
            let foot = base + y * (b * 15.) - n * 14.;
            let head = base + y * (b * 5.) + n * 62.;
            bar(mesh, foot, head, 2.2, rust);
            bar(mesh, head - n * 32., head, 0.55, STRIP_GOLD);
        }
        for i in 0..5 {
            let z = i as f64 * 12.;
            let span = 13. - i as f64 * 1.6;
            let p = base + n*z;
            bar(mesh, p - y*span, p + y*span, 1.2, RIG_DARK);
            bar(mesh, p - y*span, p + y*(span-1.6) + n*12., 0.9, RIG_STEEL);
            bar(mesh, p + y*span, p - y*(span-1.6) + n*12., 0.9, RIG_STEEL);
        }
        let mast = east + x * (sign * 30.) + y * 9.;
        let height = if sign > 0. { 54. } else { 34. };
        for i in 0..3 {
            let p = mast + y*(i as f64*8.);
            let h = height - i as f64 * 7.;
            add_world_box(mesh, p + n*(h*0.5-6.), x,y,n,[3.,3.,h*0.5+6.],enamel);
            for j in 0..4 {
                add_world_box(mesh,p+n*(h-j as f64*3.),x,y,n,[3.7,3.7,1.],RIG_DARK);
            }
            add_world_box(mesh,p+n*(h+1.),x,y,n,[3.2,3.2,0.65],STRIP_CYAN);
            add_world_box(mesh,p+n*(h*0.42)-y*3.,x,y,n,[0.65,0.3,h*0.4],STRIP_CYAN);
        }
    }
    for b in [-1., 1.] {
        let p = west + y*(b*6.) + n*61.;
        add_world_box(mesh,p,x,y,n,[46.,2.7,3.],rust);
        add_world_box(mesh,p-y*2.8,x,y,n,[36.,0.35,0.45],STRIP_GOLD);
        for i in -4..=4 {
            let q = p + x*(i as f64*9.);
            bar(mesh,q-n*3.,q+x*5.+n*4.,0.75,RIG_DARK);
        }
    }
    add_world_box(mesh,west+n*67.,x,y,n,[10.,9.,4.],RIG_YELLOW);
    add_world_box(mesh,west+n*67.-y*9.,x,y,n,[8.,0.4,2.],RIG_DARK);
    build_portal_arch(mesh,west+n*3.,n,35.,18,STRIP_GOLD,true);
    build_portal_arch(mesh,east+n*2.,n,25.,8,STRIP_CYAN,false);
    for (i,j,rad,mat,col) in [(1,2,29.,STRIP_GOLD,[9.,3.,0.6]),(2,3,26.,STRIP_GOLD,[9.,3.,0.6]),
        (5,4,16.,STRIP_CYAN,[0.5,6.,10.]),(4,3,18.,STRIP_CYAN,[0.5,6.,10.]),(7,3,22.,enamel,[4.,6.,8.])] {
        let axis = (a[j]-a[i]).unit();
        for t in [0.2,0.5,0.8] {
            let p = a[i] + (a[j]-a[i])*t;
            build_portal_arch(mesh,p,axis,rad,if i<3 { 12 } else { 8 },mat,false);
        }
        lights.push(LampLight {pos:a[i],color:col,range:85.,motion:0,dir:axis});
    }
}

fn build_portal_arch(
    m: &mut Mesh<PropVertex>,
    center: V3,
    axis: V3,
    radius: f64,
    segs: usize,
    strip: ([f32; 3], [f32; 4]),
    collar: bool,
) {
    let fwd = axis.unit();
    let hint = if fwd.y.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) };
    let u = fwd.cross(hint).unit();
    let v = fwd.cross(u).unit();
    let beam_len = std::f64::consts::PI * radius / segs as f64 * 1.08;
    for i in 0..segs {
        let a = f64::from(TAU) * (i as f64 / segs as f64);
        let radial = u * a.cos() + v * a.sin();
        let tangent = -u * a.sin() + v * a.cos();
        let p = center + radial * radius;
        // Heavy steel arch girder.
        add_world_box(m, p, tangent, radial, fwd, [beam_len, if collar { 2.4 } else { 1.7 }, if collar { 2.6 } else { 1.6 }], RIG_STEEL);
        if collar {
            // Wear plates, clamp blocks, fasteners and recessed service lights.
            add_world_box(m,p+fwd*2.7,tangent,radial,fwd,[beam_len*0.88,1.84,0.18],RIG_DARK);
            add_world_box(m,p+fwd*2.92,tangent,radial,fwd,[beam_len*0.72,1.5,0.12],RIG_STEEL);
            for sign in [-1.,1.] {
                let block = p+tangent*(sign*beam_len*0.78);
                add_world_box(m,block+fwd*2.86,tangent,radial,fwd,[0.32,2.14,0.36],RIG_CUTTER);
                for dy in [-1.46,1.46] {
                    add_world_box(m,block+fwd*3.26+radial*dy,tangent,radial,fwd,[0.18,0.18,0.16],RIG_DARK);
                }
            }
            for j in -3..=3 {
                add_world_box(m,p+fwd*3.06+tangent*(j as f64*0.68),tangent,radial,fwd,[0.16,0.99,0.09],RIG_DARK);
            }
        }
        // Inner emissive guidance strip every segment (alternating dark truss bumper on collar).
        if i % 2 == 0 || !collar {
            add_world_box(m, center + radial * (radius - if collar { 2.25 } else { 1.55 }), tangent, radial, fwd, [beam_len * 0.52, 0.24, 0.42], strip);
        }
        if collar && i % 3 == 0 {
            // Vertical docking pylon rising from the crater apron around the shaft mouth.
            let pylon = center + radial * (radius + 3.2) + fwd * 4.8;
            add_world_box(m,pylon,tangent,radial,fwd,[0.91,1.14,5.2],RIG_STEEL);
            for h in [-4.4,2.6,4.15] {
                add_world_box(m,pylon+fwd*h,tangent,radial,fwd,[0.97,1.19,0.37],RIG_YELLOW);
            }
            add_world_box(m,pylon+fwd*5.3,tangent,radial,fwd,[1.09,1.25,0.34],RIG_DARK);
            add_world_box(m, pylon + fwd * 5.6, tangent, radial, fwd, [0.70, 0.70, 0.75], BEACON_AMBER);
        }
    }
}

fn add_world_quad(m: &mut Mesh<PropVertex>, a: V3, b: V3, c: V3, d: V3, n: V3, mat: ([f32; 3], [f32; 4])) {
    let base = m.vertices.len() as u32;
    let nf = n.to_f32();
    for p in [a, b, c, d] {
        m.vertices.push(PropVertex { pos: p.to_f32(), normal: nf, color: mat.0, pbr: mat.1 });
    }
    m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn add_world_box(m: &mut Mesh<PropVertex>, c: V3, ax: V3, ay: V3, az: V3, h: [f64; 3], mat: ([f32; 3], [f32; 4])) {
    let pt = |sx: f64, sy: f64, sz: f64| c + ax * (sx * h[0]) + ay * (sy * h[1]) + az * (sz * h[2]);
    add_world_quad(m, pt(1., -1., -1.), pt(1., 1., -1.), pt(1., 1., 1.), pt(1., -1., 1.), ax, mat);
    add_world_quad(m, pt(-1., -1., 1.), pt(-1., 1., 1.), pt(-1., 1., -1.), pt(-1., -1., -1.), -ax, mat);
    add_world_quad(m, pt(-1., 1., -1.), pt(-1., 1., 1.), pt(1., 1., 1.), pt(1., 1., -1.), ay, mat);
    add_world_quad(m, pt(-1., -1., 1.), pt(-1., -1., -1.), pt(1., -1., -1.), pt(1., -1., 1.), -ay, mat);
    add_world_quad(m, pt(-1., -1., 1.), pt(1., -1., 1.), pt(1., 1., 1.), pt(-1., 1., 1.), az, mat);
    add_world_quad(m, pt(1., -1., -1.), pt(-1., -1., -1.), pt(-1., 1., -1.), pt(1., 1., -1.), -az, mat);
}

#[allow(clippy::too_many_arguments)]
fn add_world_cylinder(
    m: &mut Mesh<PropVertex>,
    c: V3,
    axis: V3,
    u: V3,
    v: V3,
    radius: f64,
    half_len: f64,
    segs: usize,
    mat: ([f32; 3], [f32; 4]),
) {
    for i in 0..segs {
        let a0 = f64::from(TAU) * (i as f64 / segs as f64);
        let a1 = f64::from(TAU) * ((i + 1) as f64 / segs as f64);
        let d0 = u * a0.cos() + v * a0.sin();
        let d1 = u * a1.cos() + v * a1.sin();
        let nm = (d0 + d1).unit();
        let p0 = c - axis * half_len + d0 * radius;
        let p1 = c - axis * half_len + d1 * radius;
        let p2 = c + axis * half_len + d1 * radius;
        let p3 = c + axis * half_len + d0 * radius;
        add_world_quad(m, p0, p1, p2, p3, nm, mat);
        // End caps.
        let end_p = c + axis * half_len;
        let end_n = c - axis * half_len;
        let base = m.vertices.len() as u32;
        for (p, n) in [(end_p, axis), (p3, axis), (p2, axis), (end_n, -axis), (p1, -axis), (p0, -axis)] {
            m.vertices.push(PropVertex { pos: p.to_f32(), normal: n.to_f32(), color: mat.0, pbr: mat.1 });
        }
        m.indices.extend_from_slice(&[base, base + 1, base + 2, base + 3, base + 4, base + 5]);
    }
}
