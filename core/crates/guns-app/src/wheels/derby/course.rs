//! The surveyed Alaska property, level ground slab, five track parts, outer snowbanks,
//! open-ended barn (with bypass), big ramp, and roadside entrance/exit.
use crate::land::Land;
use crate::wheels::karting::Circuit;
use crate::wheels::navigation::Navigation;
use crate::wheels::under::Solid;
use guns_core::math::{atan2, sin, sin_cos, smoothstep, sq};
use guns_core::{Quat, V3, v3};
use guns_flight::car::{Car, Footing};
use guns_render::guns_life::leap;
use guns_render::guns_life::{Body, Puff, Shape};
use guns_render::guns_world::derby::{self as world_derby, TRACK_HALF, YARD_TRACK_HALF};
use guns_render::guns_world::roads::{self, Roads};

pub use guns_render::guns_world::derby::{HALF_WIDTH, SITE, Site, WAYPOINTS};

/// Half-width of the start/finish yard staging zone, metres (12 m ploughed track + 1.2 m verge).
pub const YARD_HALF_WIDTH: f64 = 7.2;
/// Clear inside half-width of the open-ended barn (5.5 m clear width).
pub const BARN_INNER_HALF: f64 = 2.75;
/// Wall thickness of the barn sides, metres.
pub const BARN_WALL_THICK: f64 = 0.35;
/// Half-length of the barn along the track, metres (matches `Shape::DerbyBarn` 10.4 m length).
pub const BARN_HALF_LENGTH: f64 = 5.2;
/// Interior roof clearance of the barn, metres (high enough for lifted pickup & snowball buggy).
pub const BARN_ROOF_HEIGHT: f64 = 4.15;
/// Scale of `Shape::DerbyStartArch` (built at real 1:1 world scale with telegraph-pole posts at +-6.55 m).
pub const START_ARCH_SCALE: f64 = 1.0;
/// Scale factors for the big ramp relative to `guns_life::leap` (roadside 1.60 m -> derby 2.32 m).
pub const RAMP_HEIGHT_SCALE: f64 = 1.45;
pub const RAMP_LENGTH_SCALE: f64 = 1.25;
/// Swept ice grip on the frozen pond: low enough to slide playfully, easy enough for a pickup at
/// 20 m/s steered by a child holding the throttle down. (judgement)
pub const ICE_GRIP: f64 = 0.56;

/// Which of the five distinct sections of the lap a point lies in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Yard,
    Pond,
    Barn,
    Trail,
    Ramp,
}

/// Pre-baked static prop placement so terrain heights are looked up once in `Course::lay`, never per frame.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub shape: Shape,
    pub at: V3,
    pub turn: Quat,
    pub scale: f32,
    pub tint: [f32; 3],
    pub seasonal_snow: bool,
    pub uses_lamps: bool,
}

/// Pre-baked spectator placement beside the yard and ramp.
#[derive(Clone, Copy, Debug)]
pub struct Spectator {
    pub shape: Shape,
    pub at: V3,
    pub heading: f64,
    pub scale: f32,
    pub tint: [f32; 3],
    pub phase: f64,
}

/// Pre-baked wheel-line rut sample along the track for lap-deepening tyre grooves.
#[derive(Clone, Copy, Debug)]
pub struct RutMark {
    pub at: V3,
    pub turn: Quat,
    pub half_len: f32,
    pub width: f32,
}

/// The laid-out derby property on a map.
#[derive(Clone, Debug)]
pub struct Course {
    pub site: Site,
    pub circuit: Circuit,
    /// Flat-across graded elevation at each `circuit.points` sample (including `roads::PAVING`),
    /// matching the rendered `made.rs` track sheet so tyres and visuals agree to the millimetre.
    pub bed_y: Vec<f64>,
    /// Level ground slab elevation, metres above sea level.
    pub base_y: f64,
    /// Ground elevation at the barn centre, metres above sea level.
    pub barn_y: f64,
    /// Ground elevation at the start/finish line.
    pub start_y: f64,
    /// Ground elevation at the big ramp centre.
    pub ramp_y: f64,
    /// Ground elevation at the starting light tree.
    pub tree_at: V3,
    pub tree_heading: f64,
    /// World positions of the paddock fire drum, pond bonfire, and soup trailer pot for smoke/steam.
    pub fire_at: V3,
    pub bonfire_at: V3,
    pub soup_at: V3,
    pub soup_heading: f64,
    /// Arc-length `s` of the start/finish line.
    pub grid_s: f64,
    /// Arc-length `s` of the barn centre.
    pub barn_s: f64,
    /// World centre and heading of the barn.
    pub barn_at: [f64; 2],
    pub barn_heading: f64,
    /// Arc-length `s` of the big ramp centre.
    pub ramp_s: f64,
    /// World centre and heading of the big ramp.
    pub ramp_at: [f64; 2],
    pub ramp_heading: f64,
    /// World centre of the site for broad culling.
    pub center: [f64; 2],
    /// Outer radius of the slab + margin for broad culling.
    pub reach: f64,
    /// Static solid walls (barn walls, posts, sign, starting tree, paddock walls, crowd trailer).
    pub solids: Vec<Solid>,
    /// Pre-baked static props (walls, chevron boards, tyre stacks, bonfire, trailer, lamps, chairs, sledges, fire, soup trailer, flags, sign).
    pub props: Vec<Prop>,
    /// Pre-baked crowd figures close beside the yard, on the trailer, and by the ramp.
    pub crowd: Vec<Spectator>,
    /// Pre-baked wheel-line rut segments that deepen across the three laps.
    pub rut_marks: Vec<RutMark>,
}

impl Course {
    pub fn lay(site: Site, land: &dyn Land) -> Self {
        let circuit = Circuit::from_waypoints(&WAYPOINTS, |p| site.world(p));
        let (samples, _, _) = world_derby::loop_samples(site);
        let raw_bed = world_derby::bed_heights(&samples, &|x, z| land.height(x, z));
        let bed_y: Vec<f64> = raw_bed.into_iter().map(|y| y + roads::PAVING).collect();

        let (grid_s, _) = circuit.nearest(site.world([0.0, 0.0]), None);
        let (barn_s, _) = circuit.nearest(site.world([-10.0, 120.0]), None);
        let (barn_at, barn_heading) = circuit.at(barn_s);
        let (ramp_s, _) = circuit.nearest(site.world([-54.0, 0.0]), None);
        let (ramp_at, ramp_heading) = circuit.at(ramp_s);

        let bed_at = |s: f64| -> f64 {
            let s = circuit.wrap(s);
            let n = circuit.along.len();
            let idx = circuit.along.partition_point(|a| *a <= s).saturating_sub(1).min(n - 1);
            let next = (idx + 1) % n;
            let a0 = circuit.along[idx];
            let a1 = if next == 0 { circuit.length } else { circuit.along[next] };
            let t = ((s - a0) / (a1 - a0).max(1e-6)).clamp(0.0, 1.0);
            bed_y[idx] * (1.0 - t) + bed_y[next] * t
        };

        let base_y = bed_y.iter().sum::<f64>() / bed_y.len().max(1) as f64;
        let barn_y = bed_at(barn_s);
        let start_y = bed_at(grid_s);
        let ramp_y = bed_at(ramp_s);
        let center = site.world([4.0, 60.0]);
        let reach = 165.0;

        let ground = |p: [f64; 2]| v3(p[0], land.height(p[0], p[1]), p[1]);
        let face = |h: f64| Quat::from_heading_pitch_bank(h, 0.0, 0.0);

        let mut solids = Vec::new();
        let mut props = Vec::new();
        let mut crowd = Vec::new();

        // Barn side walls: 5.5 m clear inside (`BARN_INNER_HALF = 2.75`), 10.4 m long, open at both ends.
        let (bs, bc) = sin_cos(barn_heading);
        for side in [-1.0_f64, 1.0] {
            let off = side * (BARN_INNER_HALF + 0.5 * BARN_WALL_THICK);
            solids.push(Solid {
                at: [barn_at[0] + bc * off, barn_at[1] - bs * off],
                heading: barn_heading,
                half: [0.5 * BARN_WALL_THICK, BARN_HALF_LENGTH],
                top: barn_y + BARN_ROOF_HEIGHT,
                vel: V3::ZERO,
                who: 0,
            });
        }
        // Start arch telegraph poles (at +-6.55 m, cleanly outside the 12 m ploughed start straight).
        let arch_half_w = 6.55 * START_ARCH_SCALE;
        let arch_y = bed_at(grid_s + 1.0);
        for side in [-1.0_f64, 1.0] {
            let (p, h) = circuit.offset_at(grid_s + 1.0, side * arch_half_w);
            solids.push(Solid { heading: h, top: arch_y + 5.6, ..Solid::post(p, 0.18) });
        }
        // Starting light tree tucked right beside the start paddock edge (`v = 7.0 m`).
        let (tree_p, tree_heading) = circuit.offset_at(grid_s + 11.0, site.flip_v * (YARD_TRACK_HALF + 1.05));
        let tree_at = v3(tree_p[0], land.height(tree_p[0], tree_p[1]).max(bed_at(grid_s + 11.0) - 0.12), tree_p[1]);
        solids.push(Solid { heading: tree_heading, top: tree_at.y + 4.2, ..Solid::post(tree_p, 0.55) });
        // Roadside DRONE RACE board beside the road on the far side of the driveway mouth (clear of entry & exit).
        let sign_p = site.world([-12.0, -(site.road_dist - 0.5 * site.road_width - 0.8)]);
        solids.push(Solid {
            at: sign_p,
            heading: site.heading,
            half: [1.9, 0.18],
            top: land.height(sign_p[0], sign_p[1]) + 3.6,
            vel: V3::ZERO,
            who: 0,
        });

        let gold = [0.95, 0.72, 0.14];
        let cyan = [0.14, 0.68, 0.94];
        let orange = [0.94, 0.42, 0.06];

        // 1. Start/finish arch (telegraph poles, hand-painted banner, bulbs, tractor lamps, mascot drone).
        //    (The chequered line and start grid boxes lie directly on the flat ploughed track in `made.wgsl`!)
        let ([ax, az], ah) = circuit.offset_at(grid_s + 1.0, 0.0);
        props.push(Prop {
            shape: Shape::DerbyStartArch,
            at: v3(ax, arch_y, az),
            turn: face(ah),
            scale: START_ARCH_SCALE as f32,
            tint: [1.0; 3],
            seasonal_snow: false,
            uses_lamps: true,
        });

        // 2. Open-ended grey board barn sitting squarely on the graded track bed.
        props.push(Prop {
            shape: Shape::DerbyBarn,
            at: v3(barn_at[0], barn_y, barn_at[1]),
            turn: face(barn_heading),
            scale: 1.0,
            tint: [1.0; 3],
            seasonal_snow: true,
            uses_lamps: true,
        });

        // 3. Spectator paddock RIGHT CLOSE to the start straight behind golden hay bales (`v = 7.6 m`)!
        let wall_rot = site.heading + core::f64::consts::FRAC_PI_2;
        for (idx, &u) in [-20.0_f64, -14.5, -9.0, -3.5, 4.5, 10.0, 15.5, 21.0, 26.5].iter().enumerate() {
            let p = site.world([u, 7.6]);
            let shape = if idx % 3 == 2 { Shape::DerbyTyreWall } else { Shape::DerbyBaleWall };
            props.push(Prop {
                shape,
                at: ground(p),
                turn: face(wall_rot),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: true,
                uses_lamps: false,
            });
            solids.push(Solid {
                at: p,
                heading: site.heading,
                half: [0.5, 1.55],
                top: land.height(p[0], p[1]) + 1.1,
                vel: V3::ZERO,
                who: 0,
            });
        }
        // Ramp landing spectator bales close to the landing straight (`v = 7.6 m`).
        for u in [-42.0_f64, -36.0] {
            let p = site.world([u, 7.6]);
            props.push(Prop {
                shape: Shape::DerbyBaleWall,
                at: ground(p),
                turn: face(wall_rot),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: true,
                uses_lamps: false,
            });
        }

        // Oil-drum fire close to the start paddock + big Alaskan bonfire on the inner pond shore!
        let fire_p = site.world([15.5, 10.6]);
        let fire_at = ground(fire_p);
        props.push(Prop {
            shape: Shape::DerbyFireDrum,
            at: fire_at,
            turn: face(site.heading + 0.4),
            scale: 1.0,
            tint: [1.0; 3],
            seasonal_snow: false,
            uses_lamps: false,
        });
        let bonfire_p = site.world([74.0, 44.0]);
        let bonfire_at = ground(bonfire_p);
        props.push(Prop {
            shape: Shape::DerbyBonfire,
            at: bonfire_at,
            turn: face(site.heading),
            scale: 1.0,
            tint: [1.0; 3],
            seasonal_snow: false,
            uses_lamps: false,
        });

        // Soup trailer tucked right behind the paddock crowd facing the spectators.
        let soup_p = site.world([-10.0, 12.6]);
        let soup_at = ground(soup_p);
        let soup_heading = site.heading - 1.65;
        props.push(Prop {
            shape: Shape::DerbySoupTrailer,
            at: soup_at,
            turn: face(soup_heading),
            scale: 1.0,
            tint: [1.0; 3],
            seasonal_snow: false,
            uses_lamps: false,
        });
        solids.push(Solid {
            at: soup_p,
            heading: soup_heading,
            half: [1.1, 1.7],
            top: soup_at.y + 2.5,
            vel: V3::ZERO,
            who: 0,
        });

        // Flatbed spectator trailer parked outside the pond exit bend (visible across the pond!)
        // with cheering & filming crowd standing up on its 0.88 m timber deck!
        let (tr_p, tr_h) = circuit.offset_at(grid_s + 214.0, -(TRACK_HALF + 4.4));
        let tr_at = ground(tr_p);
        let tr_rot = tr_h;
        props.push(Prop {
            shape: Shape::DerbyCrowdTrailer,
            at: tr_at,
            turn: face(tr_rot),
            scale: 1.0,
            tint: [1.0; 3],
            seasonal_snow: false,
            uses_lamps: false,
        });
        solids.push(Solid {
            at: tr_p,
            heading: tr_rot,
            half: [1.2, 2.6],
            top: tr_at.y + 1.8,
            vel: V3::ZERO,
            who: 0,
        });

        // Glowing festoon lamp strings close along the start paddock and flanking the barn!
        for u in [-14.0_f64, 5.0, 22.0] {
            let p = site.world([u, 8.6]);
            props.push(Prop {
                shape: Shape::DerbyLampString,
                at: ground(p),
                turn: face(wall_rot),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: false,
                uses_lamps: true,
            });
        }
        for along in [-11.0_f64, 11.0] {
            let p = [barn_at[0] + bs * along - bc * 10.6, barn_at[1] + bc * along + bs * 10.6];
            props.push(Prop {
                shape: Shape::DerbyLampString,
                at: ground(p),
                turn: face(barn_heading + core::f64::consts::FRAC_PI_2),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: false,
                uses_lamps: true,
            });
        }

        // Camp chairs & winter sledges right behind the start paddock bales.
        for &(u, v, rot, tint) in &[
            (13.0, 12.2, 0.85_f64, [0.06, 0.26, 0.12]),
            (18.2, 12.0, -0.75, [0.08, 0.14, 0.36]),
            (-3.0, 11.0, -2.1, [0.46, 0.08, 0.06]),
        ] {
            props.push(Prop {
                shape: Shape::DerbyCampChair,
                at: ground(site.world([u, v])),
                turn: face(site.heading + rot),
                scale: 1.0,
                tint,
                seasonal_snow: false,
                uses_lamps: false,
            });
        }
        for &(u, v, rot) in &[(7.2, 10.2, 0.55_f64), (24.5, 10.4, -0.48)] {
            props.push(Prop {
                shape: Shape::DerbySledge,
                at: ground(site.world([u, v])),
                turn: face(site.heading + rot),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: false,
                uses_lamps: false,
            });
        }

        // Crowd figures: standing CLOSE behind the start bales (`v = 8.6..9.6`), warming hands by
        // the oil-drum fire, watching the ramp landing, AND 3 cheering up on the pond-exit trailer!
        type CrowdSpec = (Shape, f64, f64, f64, f32, [f32; 3]);
        let to_track = site.heading - core::f64::consts::FRAC_PI_2;
        let crowd_specs: &[CrowdSpec] = &[
            // Three warming hands around the oil-drum fire
            (Shape::DerbyCrowdWarm, 14.3, 10.0, site.heading + 0.65, 0.98, [0.58, 0.08, 0.06]),
            (Shape::DerbyCrowdWarm, 16.8, 10.1, site.heading - 0.85, 1.03, [0.05, 0.24, 0.34]),
            (Shape::DerbyCrowdWarm, 15.6, 11.8, to_track, 0.95, [0.16, 0.30, 0.10]),
            // Five cheering RIGHT behind the start-line hay bales!
            (Shape::DerbyCrowdCheer, -13.5, 8.9, to_track + 0.2, 1.02, [0.74, 0.36, 0.03]),
            (Shape::DerbyCrowdCheer, -7.2, 8.8, to_track + 0.1, 0.99, [0.68, 0.22, 0.06]),
            (Shape::DerbyCrowdCheer, 4.5, 8.8, to_track - 0.15, 0.96, [0.44, 0.06, 0.36]),
            (Shape::DerbyCrowdCheer, 9.8, 9.0, to_track + 0.1, 1.00, [0.08, 0.38, 0.28]),
            (Shape::DerbyCrowdCheer, 20.5, 8.9, to_track - 0.1, 1.01, [0.78, 0.44, 0.04]),
            // Three holding glowing telephones right behind the start/ramp bales
            (Shape::DerbyCrowdPhone, -1.8, 8.7, to_track, 0.99, [0.06, 0.12, 0.32]),
            (Shape::DerbyCrowdPhone, 24.8, 8.9, to_track - 0.2, 1.04, [0.64, 0.12, 0.08]),
            (Shape::DerbyCrowdPhone, -37.0, 8.9, to_track + 0.25, 1.01, [0.10, 0.28, 0.34]),
            // Two cheering fans right behind the ramp landing bales
            (Shape::DerbyCrowdCheer, -42.0, 8.9, to_track + 0.35, 1.02, [0.78, 0.44, 0.04]),
            (Shape::DerbyCrowdCheer, -39.5, 9.1, to_track + 0.1, 0.97, [0.52, 0.08, 0.26]),
        ];
        for (idx, &(shape, u, v, heading, scale, tint)) in crowd_specs.iter().enumerate() {
            crowd.push(Spectator {
                shape,
                at: ground(site.world([u, v])),
                heading,
                scale,
                tint,
                phase: idx as f64 * 0.91,
            });
        }
        // Three spectators standing elevated on the flatbed crowd trailer deck (`y + 0.88 m`)!
        let tr_turn = face(tr_rot);
        let tr_look = tr_rot + core::f64::consts::FRAC_PI_2;
        for (idx, &(shape, dz, tint)) in [
            (Shape::DerbyCrowdCheer, -1.4_f64, [0.80, 0.12, 0.08]),
            (Shape::DerbyCrowdPhone, 0.0, [0.06, 0.32, 0.64]),
            (Shape::DerbyCrowdCheer, 1.4, [0.88, 0.52, 0.04]),
        ]
        .iter()
        .enumerate()
        {
            crowd.push(Spectator {
                shape,
                at: tr_at + tr_turn.rotate(v3(0.25, 0.88, dz)),
                heading: tr_look,
                scale: 1.02,
                tint,
                phase: 4.1 + idx as f64 * 1.1,
            });
        }

        // 4. Tall, bright outer-bend markers on EVERY bend: red-and-white stacked tyres, rows of hay
        //    bales, and bold yellow chevron arrow boards pointing the way the bend turns!
        let hw_at_raw = |s: f64| world_derby::track_half_width(circuit.wrap(s - grid_s), circuit.length);
        let n_bends = (circuit.length / 13.0) as usize;
        for i in 0..n_bends {
            let s = i as f64 * 13.0;
            let curv = circuit.curvature(s);
            if curv.abs() <= 0.0065 {
                continue;
            }
            let hw = hw_at_raw(s);
            let outer = -curv.signum();
            let (bp, bh) = circuit.offset_at(s, outer * (hw + 2.3));
            let [bu, bv] = site.local(bp);
            if (-46.0..=50.0).contains(&bu) && bv < -4.0 {
                continue;
            }
            // Alternate bold chevron arrow boards (angled slightly inward for oncoming sightline),
            // tall red-and-white tyre stacks, and rows of hay bales along every outer bend!
            match i % 3 {
                0 => {
                    // Chevron board: face(bh) shows -Z face pointing RIGHT (curv > 0);
                    // face(bh + PI) shows +Z face pointing LEFT (curv < 0).
                    let turn_h = if curv > 0.0 {
                        bh - 0.24
                    } else {
                        bh + core::f64::consts::PI + 0.24
                    };
                    props.push(Prop {
                        shape: Shape::DerbyChevronBoard,
                        at: ground(bp),
                        turn: face(turn_h),
                        scale: 1.0,
                        tint: [1.0; 3],
                        seasonal_snow: true,
                        uses_lamps: false,
                    });
                }
                1 => {
                    props.push(Prop {
                        shape: Shape::DerbyTyreStack,
                        at: ground(bp),
                        turn: face(bh),
                        scale: 1.0,
                        tint: [1.0; 3],
                        seasonal_snow: true,
                        uses_lamps: false,
                    });
                }
                _ => {
                    props.push(Prop {
                        shape: Shape::DerbyBaleWall,
                        at: ground(bp),
                        turn: face(bh + core::f64::consts::FRAC_PI_2),
                        scale: 1.0,
                        tint: [1.0; 3],
                        seasonal_snow: true,
                        uses_lamps: false,
                    });
                }
            }
        }
        // Extra unmistakable red-and-white tyre stacks guarding the first bend entry right at the end of the start straight!
        for &(d_t1, side_extra) in &[(56.0_f64, 2.0_f64), (66.0, 2.0), (76.0, 2.1)] {
            let s = grid_s + d_t1;
            let hw = hw_at_raw(s);
            let (p, h) = circuit.offset_at(s, -(hw + side_extra));
            props.push(Prop {
                shape: if d_t1 == 66.0 { Shape::DerbyChevronBoard } else { Shape::DerbyTyreStack },
                at: ground(p),
                turn: face(if d_t1 == 66.0 { h - 0.28 } else { h }),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: true,
                uses_lamps: false,
            });
        }

        // 5. Two risky shortcut gateways + purposeful flags ONLY where there is something to say
        //    (roadside entrance, 2 shortcut mouths, big ramp takeoff)!
        for d_mark in [116.0_f64, 184.0] {
            let (p, h) = circuit.offset_at(grid_s + d_mark, HALF_WIDTH + 6.4);
            props.push(Prop {
                shape: Shape::DerbyTyreStack,
                at: ground(p),
                turn: face(h),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: true,
                uses_lamps: false,
            });
            let (fp, fh) = circuit.offset_at(grid_s + d_mark, TRACK_HALF + 2.2);
            props.push(Prop {
                shape: Shape::StageFlag,
                at: ground(fp),
                turn: face(fh),
                scale: 0.85,
                tint: cyan,
                seasonal_snow: false,
                uses_lamps: false,
            });
        }
        for &d_shed in &[418.0_f64, 442.0] {
            let (p_out, h) = circuit.offset_at(grid_s + d_shed, HALF_WIDTH + 6.4);
            props.push(Prop {
                shape: Shape::DerbyBaleWall,
                at: ground(p_out),
                turn: face(h + core::f64::consts::FRAC_PI_2),
                scale: 1.0,
                tint: [1.0; 3],
                seasonal_snow: true,
                uses_lamps: false,
            });
            let (fp, fh) = circuit.offset_at(grid_s + d_shed, TRACK_HALF + 2.2);
            props.push(Prop {
                shape: Shape::StageFlag,
                at: ground(fp),
                turn: face(fh),
                scale: 0.85,
                tint: orange,
                seasonal_snow: false,
                uses_lamps: false,
            });
        }
        // Two gold flags flanking the big ramp takeoff lip.
        for side in [-1.0_f64, 1.0] {
            let (fp, fh) = circuit.offset_at(ramp_s - 10.0, side * (TRACK_HALF + 1.6));
            props.push(Prop {
                shape: Shape::StageFlag,
                at: ground(fp),
                turn: face(fh),
                scale: 0.90,
                tint: gold,
                seasonal_snow: false,
                uses_lamps: false,
            });
        }

        // Roadside board & 2 entrance flags at the highway driveway mouth.
        props.push(Prop {
            shape: Shape::KartSign,
            at: ground(sign_p),
            turn: face(site.heading),
            scale: 1.0,
            tint: [1.0; 3],
            seasonal_snow: false,
            uses_lamps: false,
        });
        for u in [-36.0_f64, -18.0] {
            let p = site.world([u, -(site.road_dist - 0.5 * site.road_width - 2.0).max(YARD_HALF_WIDTH + 2.5)]);
            props.push(Prop {
                shape: Shape::StageFlag,
                at: ground(p),
                turn: face(site.heading),
                scale: 0.95,
                tint: gold,
                seasonal_snow: false,
                uses_lamps: false,
            });
        }

        // 6. Pre-baked wheel-line rut segments around the loop so ruts deepen over the 3 laps!
        let mut rut_marks = Vec::new();
        let step_s = 3.8;
        let n_ruts = (circuit.length / step_s) as usize;
        for i in 0..n_ruts {
            let s0 = i as f64 * step_s;
            let s1 = s0 + step_s;
            let d0 = circuit.wrap(s0 - grid_s);
            // Skip right across the chequered line and the big ramp deck.
            if d0 < 2.5 || d0 > circuit.length - 3.5 || (circuit.delta(s0 - ramp_s)).abs() < 24.0 {
                continue;
            }
            let (p0, h0) = circuit.at(s0);
            let (p1, _) = circuit.at(s1);
            let y0 = bed_at(s0);
            let y1 = bed_at(s1);
            let chord = v3(p1[0] - p0[0], y1 - y0, p1[1] - p0[1]);
            let len = chord.length().max(0.5);
            let dir = chord * (1.0 / len);
            let turn = Quat::look(dir, V3::UP);
            let (sn, cs) = sin_cos(h0);
            let right = v3(cs, 0.0, -sn);
            let mid = v3(0.5 * (p0[0] + p1[0]), 0.5 * (y0 + y1), 0.5 * (p0[1] + p1[1]));
            for wheel_off in [-1.55_f64, 1.55] {
                rut_marks.push(RutMark {
                    at: mid + right * wheel_off,
                    turn,
                    half_len: (0.5 * len + 0.08) as f32,
                    width: 0.34,
                });
            }
        }

        Self {
            site,
            circuit,
            bed_y,
            base_y,
            barn_y,
            start_y,
            ramp_y,
            tree_at,
            tree_heading,
            fire_at,
            bonfire_at,
            soup_at,
            soup_heading,
            grid_s,
            barn_s,
            barn_at,
            barn_heading,
            ramp_s,
            ramp_at,
            ramp_heading,
            center,
            reach,
            solids,
            props,
            crowd,
            rut_marks,
        }
    }

    /// Flat-across graded track bed height at arc-length `s` (metres above sea level, including `PAVING`).
    pub fn bed_y_at(&self, s: f64) -> f64 {
        let s = self.circuit.wrap(s);
        let n = self.circuit.along.len();
        let idx = self.circuit.along.partition_point(|a| *a <= s).saturating_sub(1).min(n - 1);
        let next = (idx + 1) % n;
        let a0 = self.circuit.along[idx];
        let a1 = if next == 0 { self.circuit.length } else { self.circuit.along[next] };
        let t = ((s - a0) / (a1 - a0).max(1e-6)).clamp(0.0, 1.0);
        self.bed_y[idx] * (1.0 - t) + self.bed_y[next] * t
    }

    /// Position `[east, north]` and heading at `d` metres from the start/finish line, `side` metres right.
    pub fn lane(&self, d: f64, side: f64) -> ([f64; 2], f64) {
        self.circuit.offset_at(self.grid_s + d, side)
    }

    /// Signed distance along the lap from the start/finish line, in `(-L/2, L/2]`.
    pub fn from_line(&self, s: f64) -> f64 {
        self.circuit.delta(s - self.grid_s)
    }

    /// Which of the five distinct track sections `s` belongs to.
    pub fn part_at(&self, s: f64) -> Part {
        let d = self.circuit.wrap(s - self.grid_s);
        let len = self.circuit.length;
        if d < 64.0 || d > len - 32.0 {
            Part::Yard
        } else if d < 245.0 {
            Part::Pond
        } else if d < 355.0 {
            Part::Barn
        } else if d < len - 90.0 {
            Part::Trail
        } else {
            Part::Ramp
        }
    }

    /// Whether a world position is sheltered under the barn roof.
    pub fn under_barn(&self, pos: V3) -> bool {
        let (s, c) = sin_cos(self.barn_heading);
        let (dx, dz) = (pos.x - self.barn_at[0], pos.z - self.barn_at[1]);
        let along = dx * s + dz * c;
        let across = dx * c - dz * s;
        along.abs() <= BARN_HALF_LENGTH + 1.5
            && across.abs() <= BARN_INNER_HALF + 0.35
            && pos.y <= self.barn_y + BARN_ROOF_HEIGHT + 1.2
    }

    /// Half-width of the ploughed drivable track at arc-length `s` (10.8 m main loop, 12.0 m yard,
    /// 16.0 m barn bypass — matching `made.rs` to the millimetre).
    pub fn half_width_at(&self, s: f64) -> f64 {
        let d = self.circuit.wrap(s - self.grid_s);
        world_derby::track_half_width(d, self.circuit.length)
    }

    /// Signed drivable limit on the side of `off` (opens the two risky inside shortcuts without
    /// widening the outer snowbank that catches wide slides).
    pub fn side_limit(&self, s: f64, off: f64) -> f64 {
        let d = self.circuit.wrap(s - self.grid_s);
        let base = self.half_width_at(s);
        if off > 0.0 {
            let pond_cut = smoothstep(d, 98.0, 118.0) * (1.0 - smoothstep(d, 190.0, 210.0));
            let shed_cut = smoothstep(d, 385.0, 405.0) * (1.0 - smoothstep(d, 455.0, 475.0));
            base + pond_cut * 8.6 + shed_cut * 7.8
        } else {
            base
        }
    }

    /// True if world `(x, z)` lies inside one of the two risky shortcut lanes (inner pond edge or
    /// between the S-trail sheds), where grip is slightly looser but the line is shorter.
    pub fn in_shortcut(&self, x: f64, z: f64) -> bool {
        let (s, off) = self.circuit.nearest([x, z], None);
        let d = self.circuit.wrap(s - self.grid_s);
        let pond_short = (105.0..=200.0).contains(&d) && off > (HALF_WIDTH - 0.5);
        let shed_short = (392.0..=462.0).contains(&d) && off > (HALF_WIDTH - 0.5);
        pond_short || shed_short
    }

    /// Big ramp height above `base_y` at world `(x, z)`, using `guns_life::leap::height` scaled higher.
    pub fn ramp_height(&self, x: f64, z: f64) -> f64 {
        let (s, c) = sin_cos(self.ramp_heading);
        let (dx, dz) = (x - self.ramp_at[0], z - self.ramp_at[1]);
        let along = (dx * s + dz * c) / RAMP_LENGTH_SCALE;
        let across = dx * c - dz * s;
        leap::height(along, across) * RAMP_HEIGHT_SCALE
    }

    /// Local `(along, across)` coordinates relative to the big ramp.
    pub fn ramp_local(&self, x: f64, z: f64) -> (f64, f64) {
        let (s, c) = sin_cos(self.ramp_heading);
        let (dx, dz) = (x - self.ramp_at[0], z - self.ramp_at[1]);
        (dx * s + dz * c, dx * c - dz * s)
    }

    /// Soft-edged level slab elevation + snowbanks + big ramp + surface grip at world `(x, z)`.
    pub fn patch(&self, x: f64, z: f64, land: &dyn Land, snow: f64, patch: (Footing, f64)) -> (Footing, f64) {
        self.patch_hint(x, z, None, land, snow, patch)
    }

    /// Same as `patch`, taking an optional arc-length hint `hint_s` so per-wheel lookups during
    /// rival physics avoid scanning the whole loop.
    pub fn patch_hint(
        &self,
        x: f64,
        z: f64,
        hint_s: Option<f64>,
        land: &dyn Land,
        snow: f64,
        mut patch: (Footing, f64),
    ) -> (Footing, f64) {
        if sq(x - self.center[0]) + sq(z - self.center[1]) > sq(self.reach) {
            return patch;
        }
        let (s, off) = self.circuit.nearest([x, z], hint_s);
        let hw = self.side_limit(s, off);
        let [u, v] = self.site.local([x, z]);
        // Also cover the roadside entrance/exit apron along the yard so cars steer off/on smoothly.
        let in_driveway = (-48.0..=56.0).contains(&u) && v < 0.0 && v > -(self.site.road_dist + 4.0);
        let edge_dist = if in_driveway {
            let side_d = (u - 4.0).abs() - 48.0;
            let road_d = (-v) - (self.site.road_dist - 0.5 * self.site.road_width);
            side_d.max(road_d).max(0.0)
        } else {
            (off.abs() - hw).max(0.0)
        };
        if edge_dist > 22.0 {
            return patch;
        }

        // Flat-across graded track bed matching `made.rs` (field bumps stop at the track edge!),
        // blending smoothly down to natural terrain outside the ploughed surface, with raised
        // snowbanks on both edges and the big ramp back into the yard.
        let blend = 1.0 - smoothstep(edge_dist, 4.0, 22.0);
        let track_hw = self.half_width_at(s);
        let bed = self.bed_y_at(s);
        let on_bed = 1.0 - smoothstep(off.abs(), track_hw, track_hw + 3.2);
        let mut height = if on_bed >= 1.0 {
            bed
        } else {
            let natural = land.height(x, z);
            natural + on_bed * (bed - natural)
        };

        // Thrown-up snowbank (winter) or low grassy verge (summer): smooth C1 cushion starting at
        // the visible windrow foot so wide slides lean gently against the bank without an invisible
        // snow wall in summer.
        let bank_start = hw + 0.6;
        let bank_peak = if snow > 0.5 { 0.68 } else { 0.22 };
        let bank_h = if !in_driveway && off.abs() > bank_start && off.abs() < bank_start + 5.5 {
            let t = smoothstep(off.abs(), bank_start, bank_start + 2.4)
                * (1.0 - smoothstep(off.abs(), bank_start + 2.4, bank_start + 5.5));
            bank_peak * t
        } else {
            0.0
        };
        height += bank_h;

        // Big ramp back into the yard.
        let ramp_dh = self.ramp_height(x, z);
        height += ramp_dh;

        // Flat-across track normal (only longitudinal grade along the track, zero cross-slope bump);
        // use 4-point central differences where the big ramp or raised snowbank slopes sharply.
        let normal = if ramp_dh > 0.01 || bank_h > 0.01 {
            let eval_h = |px: f64, pz: f64| {
                let (ps, poff) = self.circuit.nearest([px, pz], Some(s));
                let phw = self.side_limit(ps, poff);
                let p_track_hw = self.half_width_at(ps);
                let [pu, pv] = self.site.local([px, pz]);
                let p_nat = land.height(px, pz);
                let p_bed = self.bed_y_at(ps);
                let p_on = 1.0 - smoothstep(poff.abs(), p_track_hw, p_track_hw + 3.2);
                let mut h = p_nat + p_on * (p_bed - p_nat);
                let bs = phw + 0.6;
                let pa = poff.abs();
                if !((-48.0..=56.0).contains(&pu) && pv < 0.0) && pa > bs && pa < bs + 5.5 {
                    let t = smoothstep(pa, bs, bs + 2.4) * (1.0 - smoothstep(pa, bs + 2.4, bs + 5.5));
                    h += bank_peak * t;
                }
                h + self.ramp_height(px, pz)
            };
            let eps = 0.35;
            let hx = (eval_h(x + eps, z) - eval_h(x - eps, z)) / (2.0 * eps);
            let hz = (eval_h(x, z + eps) - eval_h(x, z - eps)) / (2.0 * eps);
            v3(-hx, 1.0, -hz).unit()
        } else if on_bed > 0.99 {
            let (_, h) = self.circuit.at(s);
            let (sn, cs) = sin_cos(h);
            let slope = (self.bed_y_at(s + 1.5) - self.bed_y_at(s - 1.5)) / 3.0;
            v3(-slope * sn, 1.0, -slope * cs).unit()
        } else {
            patch.0.normal
        };

        let snowy = snow > 0.5;
        let d_lap = self.circuit.wrap(s - self.grid_s);
        let pond_mix = smoothstep(d_lap, 56.0, 74.0) * (1.0 - smoothstep(d_lap, 235.0, 255.0));
        let part = self.part_at(s);
        let (grip, soft, rough, loose) = if ramp_dh > 0.05 {
            if snowy { (0.86, 0.018, 0.004, 1.0) } else { (0.84, 0.022, 0.005, 1.0) }
        } else if bank_h > 0.15 {
            if snowy { (0.64, 0.06, 0.018, 1.0) } else { (0.62, 0.07, 0.020, 1.0) }
        } else {
            let (base_grip, base_soft, base_rough, base_loose) = match part {
                Part::Yard => if snowy { (0.82, 0.020, 0.006, 0.4) } else { (0.80, 0.024, 0.008, 0.6) },
                Part::Pond => if snowy { (0.76, 0.020, 0.006, 0.6) } else { (0.72, 0.028, 0.010, 0.9) },
                Part::Barn => {
                    if self.under_barn(v3(x, height, z)) {
                        (0.92, 0.014, 0.004, 0.0)
                    } else if snowy {
                        (0.76, 0.024, 0.010, 0.8)
                    } else {
                        (0.72, 0.032, 0.012, 1.0)
                    }
                }
                Part::Trail => if snowy { (0.66, 0.024, 0.010, 0.9) } else { (0.64, 0.036, 0.014, 1.0) },
                Part::Ramp => if snowy { (0.84, 0.020, 0.006, 0.7) } else { (0.82, 0.024, 0.008, 0.8) },
            };
            if pond_mix > 0.0 {
                let (pg, ps, pr, pl) = if snowy { (ICE_GRIP, 0.010, 0.002, 0.15) } else { (0.60, 0.048, 0.012, 1.0) };
                (
                    base_grip + pond_mix * (pg - base_grip),
                    base_soft + pond_mix * (ps - base_soft),
                    base_rough + pond_mix * (pr - base_rough),
                    base_loose + pond_mix * (pl - base_loose),
                )
            } else {
                (base_grip, base_soft, base_rough, base_loose)
            }
        };

        let mat = 1.0 - smoothstep(edge_dist, 0.0, 5.0);
        patch.0.height = if height > patch.0.height || edge_dist < 4.0 { height } else { patch.0.height };
        patch.0.normal = (patch.0.normal * (1.0 - blend) + normal * blend).unit();
        patch.0.grip += mat * (grip - patch.0.grip);
        patch.0.soft += mat * (soft - patch.0.soft);
        patch.0.rough += mat * (rough - patch.0.rough);
        patch.1 += mat * (loose - patch.1);
        patch
    }

    /// Soft containment cushion on outer snowbanks so a wide-sliding car leans on the bank and
    /// goes on rather than escaping off the property.
    pub fn contain(&self, car: &mut Car) {
        if sq(car.pos.x - self.center[0]) + sq(car.pos.z - self.center[1]) > sq(self.reach) {
            return;
        }
        let [u, v] = self.site.local([car.pos.x, car.pos.z]);
        // Never block the road-facing yard apron or highway approach so cars steer cleanly in and out.
        if (-82.0..=60.0).contains(&u) && v < 1.0 {
            return;
        }
        let (s, off) = self.circuit.nearest([car.pos.x, car.pos.z], None);
        let limit = self.side_limit(s, off) + 2.4;
        if off.abs() <= limit || off.abs() > limit + 10.0 {
            return;
        }
        let ([_, _], h) = self.circuit.at(s);
        let (sn, cs) = sin_cos(h);
        // Unit vector pointing inward toward track centreline.
        let inward = v3(-cs, 0.0, sn) * off.signum();
        let deep = off.abs() - limit;
        car.pos += inward * deep.min(1.5);
        let outward_v = -car.vel.dot(inward);
        if outward_v > 0.0 {
            // Elastic cushion: redirect velocity cleanly along the track instead of stopping dead.
            car.vel += inward * (outward_v * 1.18);
            car.vel.x *= 0.96;
            car.vel.z *= 0.96;
        }
    }

    /// Mud spray puffs thrown up by wheels crossing the summer pond mud hole.
    pub fn mud_splash(&self, car: &Car, time: f64, snowy: bool, out: &mut Vec<Puff>) {
        if snowy || sq(car.pos.x - self.center[0]) + sq(car.pos.z - self.center[1]) > sq(self.reach) {
            return;
        }
        let (s, off) = self.circuit.nearest([car.pos.x, car.pos.z], None);
        if self.part_at(s) != Part::Pond || off.abs() > HALF_WIDTH + 1.5 {
            return;
        }
        let speed = car.vel.flat().length().min(22.0);
        if speed < 1.2 {
            return;
        }
        for side in [-1.0_f64, 1.0] {
            let wheel = car.floor() + car.att.rotate(v3(side * 0.45 * car.make.wide, 0.0, -0.5 * car.make.tail));
            for i in 0..8 {
                let seed = ((i * 11 + 3) % 17) as f64 / 17.0;
                let lift = (1.6 + speed * 0.16) * (0.55 + 0.7 * seed);
                let age = (time * 4.2 / lift + i as f64 / 8.0 + side * 0.17).rem_euclid(1.0);
                let t = age * lift / 4.905;
                let above = (t * (lift - 4.905 * t)).max(0.0);
                let spread = car.att.right() * (side * (0.5 + 0.12 * speed) * t) - car.att.forward() * (0.25 * speed * t);
                let at = wheel + spread + V3::UP * (above + 0.12);
                out.push(Puff {
                    at,
                    radius: (0.14 + 0.22 * age) as f32,
                    thick: (0.72 * (1.0 - age * age)) as f32,
                    color: [0.22, 0.15, 0.09],
                    above: above as f32,
                    seed: seed as f32,
                    age: t as f32,
                    lies: 0.0,
                });
            }
        }
    }

    /// Guide route from anywhere on the Alaska road network to the derby start line.
    pub(in crate::wheels) fn guide(&self, roads: &Roads, from: [f64; 2]) -> Option<Navigation> {
        let road_entry = self.site.world([-28.0, -self.site.road_dist]);
        let mut path = Navigation::plan(roads, from, road_entry)?.path.to_vec();
        for p in [
            self.site.world([-32.0, -self.site.road_dist * 0.5]),
            self.site.world([-24.0, -6.0]),
            self.site.world([-10.0, 0.0]),
            self.site.world([-3.0, 0.0]),
        ] {
            path.push(p);
        }
        Navigation::from_path(path)
    }

    /// Ambient puffs from the oil-drum fire, pond bonfire (smoke/embers) and soup trailer pot (steam).
    pub fn ambient_puffs(&self, eye: V3, time: f64, out: &mut Vec<Puff>) {
        if sq(eye.x - self.fire_at.x) + sq(eye.z - self.fire_at.z) < sq(140.0) {
            for k in 0..5 {
                let age = (time * 0.48 + k as f64 / 5.0).rem_euclid(1.0);
                let t = age as f32;
                let up = 1.05 + t * 3.4;
                let drift = 0.25 * sin(time * 1.4 + k as f64);
                out.push(Puff {
                    at: self.fire_at + v3(drift + 0.16 * f64::from(t), f64::from(up), -0.10 * f64::from(t)),
                    radius: 0.24 + 0.46 * t,
                    thick: (0.38 * (1.0 - t * 0.78)).max(0.05),
                    color: if age < 0.22 { [0.95, 0.45, 0.14] } else { [0.58, 0.56, 0.55] },
                    above: up + 3.0,
                    seed: k as f32 * 0.19,
                    age: 0.8 + t * 4.0,
                    lies: 0.35,
                });
            }
        }
        if sq(eye.x - self.bonfire_at.x) + sq(eye.z - self.bonfire_at.z) < sq(260.0) {
            for k in 0..6 {
                let age = (time * 0.38 + k as f64 / 6.0).rem_euclid(1.0);
                let t = age as f32;
                let up = 1.8 + t * 8.5;
                let drift = 0.45 * sin(time * 1.1 + k as f64 * 1.2);
                out.push(Puff {
                    at: self.bonfire_at + v3(drift + 0.65 * f64::from(t), f64::from(up), -0.35 * f64::from(t)),
                    radius: 0.55 + 1.15 * t,
                    thick: (0.44 * (1.0 - t * 0.74)).max(0.06),
                    color: if age < 0.20 { [0.98, 0.48, 0.12] } else { [0.64, 0.62, 0.60] },
                    above: up + 3.0,
                    seed: 0.11 + k as f32 * 0.16,
                    age: 0.8 + t * 5.0,
                    lies: 0.4,
                });
            }
        }
        if sq(eye.x - self.soup_at.x) + sq(eye.z - self.soup_at.z) < sq(120.0) {
            let pot = self.soup_at + Quat::from_heading_pitch_bank(self.soup_heading, 0.0, 0.0).rotate(v3(0.88, 1.72, 0.0));
            for k in 0..4 {
                let age = (time * 0.55 + k as f64 / 4.0).rem_euclid(1.0);
                let t = age as f32;
                let up = 0.15 + t * 1.8;
                out.push(Puff {
                    at: pot + v3(-0.08 * f64::from(t), f64::from(up), 0.06 * f64::from(t)),
                    radius: 0.16 + 0.28 * t,
                    thick: (0.32 * (1.0 - t * 0.75)).max(0.04),
                    color: [0.90, 0.92, 0.95],
                    above: up + 3.0,
                    seed: 0.41 + k as f32 * 0.13,
                    age: 0.6 + t * 2.8,
                    lies: 0.2,
                });
            }
        }
    }

    /// Draw static course scenery (barn, start arch, ramp, walls, fire, lamps, chairs, soup trailer,
    /// cheering/phone crowd, pond surface) using pre-baked heights from `Course::lay`.
    pub fn draw_static(
        &self,
        eye: V3,
        snowy: bool,
        lamps: f32,
        clock: f64,
        flying_at: Option<V3>,
        out: &mut Vec<Body>,
    ) {
        if sq(eye.x - self.center[0]) + sq(eye.z - self.center[1]) > sq(850.0) {
            return;
        }
        let snow_hide = if snowy { 0.0_f32 } else { 1.0_f32 };

        // Big ramp back into the yard.
        out.push(Body {
            shape: if snowy { Shape::JumpSnow } else { Shape::JumpEarth },
            at: v3(self.ramp_at[0], self.ramp_y, self.ramp_at[1]),
            turn: Quat::from_heading_pitch_bank(self.ramp_heading, 0.0, 0.0),
            scale: RAMP_LENGTH_SCALE as f32,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel: V3::ZERO,
        });

        // Pre-baked barn, start arch, tyre/bale walls, fire drum, lamp strings, chairs, sledges, soup trailer, flags.
        // Cull small distant clutter cleanly to keep TV/Mac body draw calls light without cutting landmarks or trees.
        for prop in &self.props {
            let max_d2 = match prop.shape {
                Shape::DerbyBarn | Shape::DerbyStartArch | Shape::KartSign => sq(750.0),
                Shape::DerbyBonfire | Shape::DerbyCrowdTrailer | Shape::DerbySoupTrailer => sq(420.0),
                Shape::DerbyCampChair | Shape::DerbySledge | Shape::DerbyFireDrum => sq(130.0),
                Shape::DerbyTyreStack | Shape::DerbyChevronBoard | Shape::DerbyBaleWall | Shape::DerbyTyreWall => sq(250.0),
                _ => sq(320.0),
            };
            if (prop.at - eye).length_sq() > max_d2 {
                continue;
            }
            let pose = [
                0.0,
                if prop.seasonal_snow { snow_hide } else { 0.0 },
                0.0,
                if prop.uses_lamps { lamps } else { 0.0 },
            ];
            out.push(Body {
                shape: prop.shape,
                at: prop.at,
                turn: prop.turn,
                scale: prop.scale,
                tint: prop.tint,
                pose,
                vel: V3::ZERO,
            });
        }

        // Crowd spectators: cheer & bounce excitedly when somebody flies; ALL phone-holders pivot to follow crashes!
        for fan in &self.crowd {
            if (fan.at - eye).length_sq() > sq(185.0) {
                continue;
            }
            let range = if fan.shape == Shape::DerbyCrowdPhone { sq(240.0) } else { sq(135.0) };
            let sees_flight = flying_at.filter(|&p| (p - fan.at).length_sq() < range);
            let (shape, heading, bounce) = if let Some(target) = sees_flight {
                let look = atan2(target.x - fan.at.x, target.z - fan.at.z);
                if fan.shape == Shape::DerbyCrowdPhone {
                    (Shape::DerbyCrowdPhone, look, 0.0)
                } else {
                    let hop = 0.16 * sin(clock * 13.0 + fan.phase).abs();
                    (Shape::DerbyCrowdCheer, look, hop)
                }
            } else {
                let gentle_hop = if fan.shape == Shape::DerbyCrowdCheer {
                    0.04 * sin(clock * 5.0 + fan.phase).abs()
                } else {
                    0.0
                };
                (fan.shape, fan.heading, gentle_hop)
            };
            out.push(Body {
                shape,
                at: fan.at + V3::UP * bounce,
                turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0),
                scale: fan.scale,
                tint: fan.tint,
                pose: [0.0; 4],
                vel: V3::ZERO,
            });
        }

        // Deepening wheel-line ruts over the three laps (`max_lap`: 0, 1, 2 -> depth 0.38, 0.70, 1.0).
        // Culled at 55 m by `Life` so only the stretch right around the camera is drawn.
    }

    /// Emit wheel-line ruts along the racing line near `eye` that deepen across laps 1..=3.
    pub fn draw_lap_ruts(&self, eye: V3, snowy: bool, max_lap: usize, out: &mut Vec<Body>) {
        let depth = match max_lap {
            0 => 0.38_f32,
            1 => 0.70_f32,
            _ => 1.00_f32,
        };
        let mode = if snowy { 2.0_f32 } else { 1.0_f32 };
        let width_scale = 1.0 + 0.18 * (max_lap.min(2) as f32);
        for mark in &self.rut_marks {
            if (mark.at - eye).length_sq() > sq(56.0) {
                continue;
            }
            out.push(Body {
                shape: Shape::Skid,
                at: mark.at,
                turn: mark.turn,
                scale: 1.0,
                tint: [0.0, 0.0, 0.0],
                pose: [mark.width * width_scale, mark.half_len, depth, mode],
                vel: V3::ZERO,
            });
        }
    }
}

/// Apply the fixed Alaska derby course slab/ramp to a footing patch (used by `Near::driven_patch`
/// for spawns, car swaps, and walkers). Fast bounding check keeps cost zero away from the site.
pub(in crate::wheels) fn alaska_patch(x: f64, z: f64, land: &dyn Land, snow: f64, patch: &mut (Footing, f64)) {
    if land.built().is_none() {
        return;
    }
    let center = SITE.world([4.0, 60.0]);
    if (x - center[0]).abs() > 170.0 || (z - center[1]).abs() > 170.0 {
        return;
    }
    let course = Course::lay(SITE, land);
    *patch = course.patch(x, z, land, snow, *patch);
}

#[cfg(test)]
pub(crate) mod search {
    use super::*;
    use crate::wheels::{bowl, doors, highway, jumps, karting, rough, stages, strip, supplies};
    use guns_render::guns_world::pack::cover;
    use guns_render::guns_world::roads::Kind;

    /// Search helper: scans open, nearly level ground beside driven roads within 4 minutes' drive
    /// of Free Drive departure for a valid derby property site.
    pub fn find_candidates(land: &crate::Terrain, cover_grid: &[u8]) -> Vec<(f64, f64, f64, Site)> {
        let built = land.built().expect("Alaska built data");
        let roads = &built.roads;
        let towns = &built.towns;
        let start = highway::departure_pose(land).0;

        let cover_at = |x: f64, z: f64| -> u8 {
            let ix = ((x + 61_440.0) / 15.0).floor();
            let iz = ((z + 61_440.0) / 15.0).floor();
            if !(0.0..8192.0).contains(&ix) || !(0.0..8192.0).contains(&iz) {
                return cover::WATER;
            }
            cover_grid[iz as usize * 8192 + ix as usize]
        };

        let mut forbidden: Vec<[f64; 2]> = Vec::new();
        for s in jumps::SITES { forbidden.push(s.at); }
        forbidden.push(strip::lane(0, 0.0).0);
        forbidden.push(karting::Circuit::survey().lane(0.0, 0.0).0);
        forbidden.push(bowl::ROAD);
        forbidden.push([-36_709.0, -24_668.5]); // plough
        forbidden.push(rough::LINE[0]);
        for d in doors::DOORS { forbidden.push(d.at); }
        for s in supplies::clearings() { forbidden.push(s.at); }
        for st in stages::survey(land).iter() { forbidden.push(st.at); }

        let mut results = Vec::new();

        for (way_idx, w) in roads.ways.iter().enumerate() {
            if w.tunnel || w.bridge || matches!(w.kind, Kind::Rail | Kind::Taxiway) || w.length < 120.0 {
                continue;
            }
            let mid = roads.along(way_idx, w.length * 0.5).0;
            if sq(mid[0] - start[0]) + sq(mid[1] - start[1]) > sq(5_500.0) {
                continue;
            }
            let mut d = 60.0;
            while d < w.length - 60.0 {
                let (road_pt, road_h) = roads.along(way_idx, d);
                d += 60.0;
                if sq(road_pt[0] - start[0]) + sq(road_pt[1] - start[1]) > sq(5_500.0) {
                    continue;
                }
                for flip_v in [-1.0_f64, 1.0] {
                    let road_dist = (0.5 * w.width + 20.0).max(24.0);
                    let (s, c) = sin_cos(road_h);
                    let origin = [road_pt[0] + c * flip_v * road_dist, road_pt[1] - s * flip_v * road_dist];
                    let site = Site { origin, heading: road_h, flip_v, road_dist, road_width: w.width };
                    let center = site.world([4.0, 60.0]);

                    if forbidden.iter().any(|p| sq(p[0] - center[0]) + sq(p[1] - center[1]) < sq(240.0)) {
                        continue;
                    }

                    let circuit = Circuit::from_waypoints(&WAYPOINTS, |p| site.world(p));
                    if !(550.0..=750.0).contains(&circuit.length) {
                        continue;
                    }
                    let near_ways = roads.near(center, 180.0);
                    let near_builds: Vec<_> = towns.near(center, 190.0).collect();

                    let mut ok = true;
                    let mut min_y = f64::MAX;
                    let mut max_y = f64::MIN;
                    let mut trees_near = 0u32;

                    for i in (0..circuit.points.len()).step_by(3) {
                        let s_at = circuit.along[i];
                        for off in [-10.0_f64, 0.0, 10.0] {
                            let (p, _) = circuit.offset_at(s_at, off);
                            if land.wet(p[0], p[1]) { ok = false; break; }
                            let cov = cover_at(p[0], p[1]);
                            if cov == cover::WATER || cov == cover::FOREST { ok = false; break; }
                            let y = land.height(p[0], p[1]);
                            min_y = min_y.min(y);
                            max_y = max_y.max(y);
                            for &nw in &near_ways {
                                let rw = &roads.ways[nw];
                                if rw.tunnel { continue; }
                                if roads.away(nw, p) < 0.5 * rw.width + 6.0 {
                                    ok = false;
                                    break;
                                }
                            }
                            if !ok { break; }
                            for b in &near_builds {
                                let r = f64::from(b.width.max(b.length)) * 0.5 + 10.0;
                                if sq(f64::from(b.at[0]) - p[0]) + sq(f64::from(b.at[1]) - p[1]) < sq(r) {
                                    ok = false;
                                    break;
                                }
                            }
                            if !ok { break; }
                        }
                        if !ok { break; }
                        let (outer_p, _) = circuit.offset_at(s_at, 18.0);
                        if cover_at(outer_p[0], outer_p[1]) == cover::FOREST {
                            trees_near += 1;
                        }
                    }
                    if !ok { continue; }

                    for step in 1..=4 {
                        let frac = step as f64 / 5.0;
                        let p = site.world([-28.0, -road_dist * frac]);
                        if land.wet(p[0], p[1]) || matches!(cover_at(p[0], p[1]), cover::WATER | cover::FOREST) {
                            ok = false;
                            break;
                        }
                    }
                    if !ok { continue; }

                    let spread = max_y - min_y;
                    if spread > 16.0 { continue; }

                    let Some(nav) = Navigation::plan(roads, start, road_pt) else { continue };
                    let drive_dist: f64 = nav.path.windows(2)
                        .map(|pair| (sq(pair[1][0] - pair[0][0]) + sq(pair[1][1] - pair[0][1])).sqrt())
                        .sum();
                    if drive_dist > 5_800.0 { continue; }

                    let score = spread * 3.0 + drive_dist / 1000.0 - f64::from(trees_near.min(10)) * 0.2;
                    results.push((score, spread, drive_dist, site));
                }
            }
        }
        results.sort_by(|a, b| a.0.total_cmp(&b.0));
        results
    }
}
