//! Instanced exterior workshop vehicles for traffic and parked cars:
//! 6 body styles (saloon, estate, SUV with roof rack, work pickup with bed cap, delivery van,
//! school bus), 4 LODs each, one shared CC0 PBR texture atlas, and one instanced draw call per
//! active `(kind, lod)`.

use crate::affine::Affine;
use crate::bindings::group;
use crate::camera::Mat4;
use crate::gpu::Gpu;
use crate::jets::hangar::{Shape, Texture};
use crate::jets::{Jets, View};
use crate::models::{ModelError, Part, compose};
use crate::table::Table;
use guns_core::{Quat, V3, math, v3};
use std::ops::Range;

/// Number of distinct traffic vehicle body styles.
pub const TRAFFIC_KINDS: usize = 6;
/// Number of LOD levels per traffic vehicle (`lod0`..`lod3`).
pub const TRAFFIC_LODS: usize = 4;
/// Maximum simultaneous visible traffic + parked workshop cars per frame.
pub const MOST_TRAFFIC: usize = 256;
/// Maximum parts per traffic GLB (`body`, `bed_cap`, 4 wheels, `driver`, `passenger`, `snow_cap`).
const PARTS_PER_CAR: usize = 10;

/// The six workshop non-player vehicle styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(usize)]
pub enum TrafficKind {
    Saloon = 0,
    Estate = 1,
    Suv = 2,
    WorkPickup = 3,
    Van = 4,
    Bus = 5,
}

/// Real-world layout metrics matching `tools/workshop/layouts/traffic/*.toml`.
#[derive(Clone, Copy, Debug)]
pub struct TrafficMetrics {
    pub wheelbase: f64,
    pub tyre_radius: f64,
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub front_axle_z: f32,
    pub windscreen_top_z: f32,
    pub waist_y: f32,
    pub roof_y: f32,
    pub rocker_y: f32,
    pub handle_y: f32,
    pub tail_z: f32,
}

impl TrafficKind {
    pub const ALL: [TrafficKind; TRAFFIC_KINDS] = [
        TrafficKind::Saloon,
        TrafficKind::Estate,
        TrafficKind::Suv,
        TrafficKind::WorkPickup,
        TrafficKind::Van,
        TrafficKind::Bus,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            TrafficKind::Saloon => "saloon",
            TrafficKind::Estate => "estate",
            TrafficKind::Suv => "suv",
            TrafficKind::WorkPickup => "work_pickup",
            TrafficKind::Van => "van",
            TrafficKind::Bus => "bus",
        }
    }

    pub const fn metrics(self) -> TrafficMetrics {
        match self {
            TrafficKind::Saloon => TrafficMetrics {
                wheelbase: 2.66,
                tyre_radius: 0.325,
                length: 4.52,
                width: 1.78,
                height: 1.46,
                front_axle_z: 1.33,
                windscreen_top_z: 0.11,
                waist_y: 0.94,
                roof_y: 1.46,
                rocker_y: 0.205,
                handle_y: 0.82,
                tail_z: -2.28,
            },
            TrafficKind::Estate => TrafficMetrics {
                wheelbase: 2.68,
                tyre_radius: 0.345,
                length: 4.68,
                width: 1.80,
                height: 1.585,
                front_axle_z: 1.34,
                windscreen_top_z: 0.17,
                waist_y: 0.98,
                roof_y: 1.585,
                rocker_y: 0.245,
                handle_y: 0.86,
                tail_z: -2.42,
            },
            TrafficKind::Suv => TrafficMetrics {
                wheelbase: 2.88,
                tyre_radius: 0.400,
                length: 4.92,
                width: 1.96,
                height: 1.90,
                front_axle_z: 1.44,
                windscreen_top_z: 0.38,
                waist_y: 1.14,
                roof_y: 1.90,
                rocker_y: 0.355,
                handle_y: 1.005,
                tail_z: -2.56,
            },
            TrafficKind::WorkPickup => TrafficMetrics {
                wheelbase: 3.48,
                tyre_radius: 0.385,
                length: 5.56,
                width: 1.94,
                height: 1.92,
                front_axle_z: 1.74,
                windscreen_top_z: 0.60,
                waist_y: 1.16,
                roof_y: 1.92,
                rocker_y: 0.38,
                handle_y: 1.02,
                tail_z: -2.90,
            },
            TrafficKind::Van => TrafficMetrics {
                wheelbase: 3.60,
                tyre_radius: 0.365,
                length: 5.68,
                width: 2.02,
                height: 2.42,
                front_axle_z: 1.80,
                windscreen_top_z: 1.32,
                waist_y: 1.22,
                roof_y: 2.42,
                rocker_y: 0.30,
                handle_y: 1.04,
                tail_z: -2.92,
            },
            TrafficKind::Bus => TrafficMetrics {
                wheelbase: 6.50,
                tyre_radius: 0.500,
                length: 10.55,
                width: 2.44,
                height: 3.02,
                front_axle_z: 3.25,
                windscreen_top_z: 2.40,
                waist_y: 1.92,
                roof_y: 3.02,
                rocker_y: 0.66,
                handle_y: 1.48,
                tail_z: -6.20,
            },
        }
    }
}

/// Eight Alaskan street paint colours (linear RGB + metallic flake share):
/// white, silver, grey, black, dark blue, dark red, forest green, sand.
pub const ALASKA_PAINTS: [([f32; 3], f32); 8] = [
    ([0.74, 0.76, 0.79], 0.08),   // 0: white
    ([0.41, 0.43, 0.46], 0.46),   // 1: silver
    ([0.135, 0.145, 0.160], 0.36), // 2: grey
    ([0.018, 0.020, 0.024], 0.24), // 3: black
    ([0.022, 0.064, 0.158], 0.38), // 4: dark blue
    ([0.185, 0.020, 0.018], 0.34), // 5: dark red
    ([0.020, 0.078, 0.042], 0.32), // 6: forest green
    ([0.33, 0.265, 0.168], 0.24),  // 7: sand
];

/// School bus amber-yellow paint (linear RGB + metallic flake share).
pub const SCHOOL_BUS_PAINT: ([f32; 3], f32) = ([0.72, 0.36, 0.010], 0.06);

/// Choose a realistic Alaskan street colour from the car's stable identifier number.
pub fn alaska_paint(kind: TrafficKind, car_number: u32) -> ([f32; 3], f32) {
    match kind {
        TrafficKind::Bus => SCHOOL_BUS_PAINT,
        TrafficKind::Van => {
            // Delivery vans lean toward commercial white, silver, grey, and dark blue.
            const VAN_PALETTE: [usize; 8] = [0, 0, 0, 1, 2, 4, 0, 7];
            ALASKA_PAINTS[VAN_PALETTE[(car_number as usize) % VAN_PALETTE.len()]]
        }
        _ => ALASKA_PAINTS[(car_number as usize) % ALASKA_PAINTS.len()],
    }
}

/// Asset bytes for all 6 traffic vehicles (4 LOD GLBs each) + one shared PBR texture pair.
pub struct TrafficFiles<'a> {
    pub models: [[&'a [u8]; TRAFFIC_LODS]; TRAFFIC_KINDS],
    pub color: &'a [u8],
    pub detail: &'a [u8],
}

/// Per-vehicle live state submitted each frame for a traffic or parked workshop car.
#[derive(Clone, Copy, Debug)]
pub struct TrafficPose {
    pub kind: TrafficKind,
    /// Midpoint between front and rear axles at ground contact (`y = 0` in GLB axes).
    pub floor: V3,
    pub att: Quat,
    /// Uniform scale (1.0 for standard real-scale traffic & parked cars).
    pub scale: f32,
    /// Stable integer id choosing paint colour and per-car dirt/frost seed.
    pub car_number: u32,
    /// Optional paint override (None -> `alaska_paint(kind, car_number)`).
    pub paint_override: Option<([f32; 3], f32)>,
    /// Wheel spin angle in radians (`along / tyre_radius`).
    pub wheel_spin: f64,
    /// Front wheel steering angle in radians (`+` right, `-` left).
    pub wheel_steer: f64,
    /// Body braking pitch dip in radians (`+` nose down).
    pub pitch_dip: f64,
    /// True when driven (driver visible, DRLs / night headlamps & tail lamps active).
    pub occupied: bool,
    /// True when parked at kerb / bay / driveway.
    pub parked: bool,
    /// Brake lamp brightness (`0..1`).
    pub brake: f32,
    /// Turn indicator (`-1` left, `0` off, `+1` right).
    pub indicator: f32,
    /// Road salt/slush (winter) or dust (summer) coating (`0..1`).
    pub dirt: f32,
    /// Window frost intensity (`0..1`, parked cars in winter).
    pub frost: f32,
    /// Scraped windscreen clear patch (`0..1`, some parked cars in winter).
    pub scraped: f32,
    /// Sculpted snow cap on roof & bonnet (`true` on snowed parked cars in winter).
    pub snow_cap: bool,
}

/// Keep in step with `Traffic` in shaders/traffic.wgsl (208 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct TrafficUniforms {
    clip: Mat4,
    world: [[f32; 4]; 3],
    paint: [f32; 4],
    geom: [f32; 4],
    bounds: [f32; 4],
    lamps: [f32; 4],
    wear: [f32; 4],
    info: [u32; 4],
}

/// One contiguous instanced batch for a single `(kind, lod)` pair.
#[derive(Clone, Debug)]
pub(crate) struct TrafficBatch {
    pub(crate) kind: usize,
    pub(crate) lod: usize,
    pub(crate) instances: Range<u32>,
}

/// Distance LOD selector:
/// - Mac (`rich = true`): `<25 m` LOD0, `<70 m` LOD1, `<200 m` LOD2, `>=200 m` LOD3.
/// - TV (`rich = false`): one step lower (`<25 m` LOD1, `<70 m` LOD2, `>=70 m` LOD3).
pub fn lod_for_distance(dist: f64, rich: bool) -> usize {
    let base = if dist < 25.0 {
        0
    } else if dist < 70.0 {
        1
    } else if dist < 200.0 {
        2
    } else {
        3
    };
    if rich { base } else { (base + 1).min(3) }
}

/// Loaded 6×4 traffic vehicle meshes + shared skin + instanced GPU tables.
pub(crate) struct TrafficCars {
    pub(crate) shapes: [[Shape; TRAFFIC_LODS]; TRAFFIC_KINDS],
    pub(crate) skin: wgpu::BindGroup,
    pub(crate) instances: Table<TrafficUniforms>,
    pub(crate) parts: Table<[[f32; 4]; 3]>,
    pub(crate) group: wgpu::BindGroup,
    pub(crate) batches: Vec<TrafficBatch>,
}

/// Animate every part of a traffic vehicle (`body` & `bed_cap` braking pitch dip, 4 spinning/steered
/// wheels, `driver` toggle, `passenger` toggle on ~40% of driven cars & ~75% of buses, `snow_cap` toggle).
pub fn pose_traffic(parts: &[Part], pose: &TrafficPose, metrics: &TrafficMetrics) -> Vec<Affine> {
    let zero = Affine { x: V3::ZERO, y: V3::ZERO, z: V3::ZERO, origin: V3::ZERO };
    // Pitch the sprung body (plus bed_cap, driver, passenger & snow cap) nose-down around axle height under braking.
    let pivot = v3(0.0, metrics.tyre_radius, 0.0);
    let dip = if pose.pitch_dip.abs() > 1e-4 {
        let q = Quat::from_axis_angle(V3::RIGHT, pose.pitch_dip);
        Affine::new(q, pivot - q.rotate(pivot))
    } else {
        Affine::IDENTITY
    };
    let spin_q = Quat::from_axis_angle(V3::RIGHT, pose.wheel_spin);
    let front_q = Quat::from_axis_angle(V3::UP, pose.wheel_steer) * spin_q;
    let has_passenger = if pose.kind == TrafficKind::Bus {
        !pose.car_number.is_multiple_of(4)
    } else {
        (pose.car_number % 5) < 2
    };

    compose(parts, |i| {
        let p = &parts[i];
        match p.name.as_str() {
            "body" | "bed_cap" => dip,
            "driver" => if pose.occupied { dip } else { zero },
            "passenger" => if pose.occupied && has_passenger { dip } else { zero },
            "snow_cap" => if pose.snow_cap { dip } else { zero },
            "wheel_fl" | "wheel_fr" => Affine::new(front_q, V3::ZERO),
            "wheel_rl" | "wheel_rr" => Affine::new(spin_q, V3::ZERO),
            _ => Affine::IDENTITY,
        }
    })
}

impl TrafficCars {
    pub(crate) fn load(
        gpu: &Gpu,
        traffic_layout: &wgpu::BindGroupLayout,
        skin_layout: &wgpu::BindGroupLayout,
        sheen: &wgpu::Sampler,
        files: &TrafficFiles<'_>,
    ) -> Result<TrafficCars, ModelError> {
        let mut kind_vec: Vec<[Shape; TRAFFIC_LODS]> = Vec::with_capacity(TRAFFIC_KINDS);
        for (k, kind) in TrafficKind::ALL.iter().enumerate() {
            let mut lod_vec: Vec<Shape> = Vec::with_capacity(TRAFFIC_LODS);
            for (l, bytes) in files.models[k].iter().enumerate() {
                let label = format!("traffic {} lod{l}", kind.name());
                lod_vec.push(Shape::load(gpu, &label, bytes)?);
            }
            let arr: [Shape; TRAFFIC_LODS] = lod_vec.try_into().ok().expect("4 traffic LODs");
            kind_vec.push(arr);
        }
        let shapes: [[Shape; TRAFFIC_LODS]; TRAFFIC_KINDS] = kind_vec.try_into().ok().expect("6 traffic kinds");

        let skip = usize::from(gpu.quality.detail == 0);
        let tex = Texture::new(gpu, files.detail, skip)?;
        let skin = tex.skin(gpu, skin_layout, sheen, files.color, false)?;

        let instances = Table::new(gpu, "traffic cars", MOST_TRAFFIC);
        let parts = Table::new(gpu, "traffic car parts", MOST_TRAFFIC * PARTS_PER_CAR);
        let group = group(
            gpu,
            "traffic cars",
            traffic_layout,
            &[instances.buffer.as_entire_binding(), parts.buffer.as_entire_binding()],
        );
        Ok(TrafficCars { shapes, skin, instances, parts, group, batches: Vec::new() })
    }

    /// Triangles and instanced draw calls across all active traffic batches (solid + glass).
    pub(crate) fn geometry(&self) -> (usize, usize) {
        let mut tris = 0usize;
        let mut calls = 0usize;
        for b in &self.batches {
            let n = (b.instances.end - b.instances.start) as usize;
            if n == 0 {
                continue;
            }
            let shape = &self.shapes[b.kind][b.lod];
            let solid_idx = (shape.model.solid.end - shape.model.solid.start) as usize;
            if solid_idx > 0 {
                tris += (solid_idx / 3) * n;
                calls += 1;
            }
            let glass_idx = (shape.model.glass.end - shape.model.glass.start) as usize;
            if glass_idx > 0 {
                tris += (glass_idx / 3) * n;
                calls += 1;
            }
        }
        (tris, calls)
    }
}

impl Jets {
    /// Load all 6 workshop traffic vehicles (4 LODs each) and their shared PBR texture atlas.
    pub fn load_traffic(&mut self, gpu: &Gpu, files: &TrafficFiles<'_>) -> Result<(), ModelError> {
        let cars = TrafficCars::load(
            gpu,
            &self.pipelines.traffic_layout,
            &self.pipelines.skin_layout,
            &self.sheen,
            files,
        )?;
        self.traffic_cars = Some(cars);
        Ok(())
    }

    /// Whether the workshop traffic vehicle set is loaded on the graphics card.
    pub fn has_traffic(&self) -> bool {
        self.traffic_cars.is_some()
    }

    /// Clear queued traffic & parked workshop vehicles before collecting the next pane.
    pub fn clear_traffic(&mut self) {
        self.traffic_poses.clear();
    }

    /// Queue one traffic or parked workshop vehicle for the upcoming pane.
    pub fn add_traffic(&mut self, pose: TrafficPose) {
        self.traffic_poses.push(pose);
    }

    /// Enable or disable manual traffic override (for showcase / test renders).
    pub fn set_traffic_override(&mut self, on: bool) {
        self.traffic_override = on;
    }

    pub(crate) fn is_traffic_override(&self) -> bool {
        self.traffic_override
    }

    pub(crate) fn traffic_poses_mut(&mut self) -> &mut Vec<TrafficPose> {
        &mut self.traffic_poses
    }

    /// Triangles and instanced draw calls spent on workshop traffic & parked vehicles in the last pane.
    pub fn traffic_geometry(&self) -> (usize, usize) {
        self.traffic_cars.as_ref().map_or((0, 0), TrafficCars::geometry)
    }

    /// Cull, pick LODs, sort by `(kind, lod)`, and upload all traffic instances for single-call batching.
    pub(super) fn place_traffic(&mut self, gpu: &Gpu, view: &View<'_>) {
        let Some(tc) = &mut self.traffic_cars else { return };
        tc.instances.clear();
        tc.parts.clear();
        tc.batches.clear();
        if self.traffic_poses.is_empty() {
            return;
        }
        let rich = gpu.quality.detail > 0;
        let max_dist = if rich { 420.0 } else { 300.0 };
        let sight = guns_life::Sight::new(
            view.camera.eye,
            view.camera.att,
            view.camera.fov_y,
            view.size.0 as f64 / view.size.1.max(1) as f64,
        );

        // Keep visible cars within draw distance, closest first if over MOST_TRAFFIC, then group by (kind, lod).
        let mut visible: Vec<(usize, usize, usize, f64)> = self
            .traffic_poses
            .iter()
            .enumerate()
            .filter_map(|(idx, p)| {
                let metrics = p.kind.metrics();
                let dist = (p.floor - view.camera.eye).length();
                if dist > max_dist {
                    return None;
                }
                let reach = (metrics.length * 0.55 + metrics.height * 0.35) * f64::from(p.scale);
                if !sight.shows(p.floor + p.att.up() * (metrics.height * 0.45 * f64::from(p.scale)), reach) {
                    return None;
                }
                let lod = lod_for_distance(dist, rich);
                Some((p.kind as usize, lod, idx, dist))
            })
            .collect();

        if visible.len() > MOST_TRAFFIC {
            visible.sort_unstable_by(|a, b| a.3.total_cmp(&b.3));
            visible.truncate(MOST_TRAFFIC);
        }
        // Sort by (kind, lod) so every car sharing a mesh is contiguous and drawn in ONE instanced call!
        visible.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.3.total_cmp(&b.3)));

        let night = math::smoothstep(view.sun.y, 0.14, -0.02) as f32;
        let blink_base = view.time * 1.5;

        let mut cur_key: Option<(usize, usize)> = None;
        let mut batch_start = 0u32;

        for (kind_i, lod, pose_idx, _dist) in visible {
            let pose = self.traffic_poses[pose_idx];
            let metrics = pose.kind.metrics();
            let shape = &tc.shapes[kind_i][lod];
            let s = f64::from(pose.scale);
            let mut world = Affine::new(pose.att, pose.floor - view.camera.eye);
            if (s - 1.0).abs() > 1e-4 {
                world.x *= s;
                world.y *= s;
                world.z *= s;
            }
            let posed = pose_traffic(&shape.model.parts, &pose, &metrics);
            let Some(first_part) = tc.parts.add(posed.iter().map(Affine::rows)) else { break };

            let (rgb, metal_share) = pose.paint_override.unwrap_or_else(|| alaska_paint(pose.kind, pose.car_number));
            // Per-car deterministic phase offset so turn indicators don't all blink in lockstep.
            let seed = ((pose.car_number.wrapping_mul(2654435761)) & 0xffff) as f32 / 65535.0;
            let blink = if (blink_base + f64::from(seed)).fract() < 0.52 { 1.0_f32 } else { 0.0_f32 };
            let turn_signed = if pose.indicator.abs() > 0.1 { pose.indicator.signum() * blink } else { 0.0 };

            let head_glow = if pose.occupied { 0.18 + 0.82 * night } else { 0.0 };
            let tail_glow = if pose.occupied { (0.12 + 0.88 * night) * night.max(0.0) } else { 0.0 };
            let flags = u32::from(pose.kind == TrafficKind::Bus)
                | (u32::from(pose.snow_cap) << 1)
                | (u32::from(pose.parked) << 2)
                | (u32::from(lod >= 2) << 3);

            let row_u = TrafficUniforms {
                clip: world.projected(&view.clip),
                world: world.rows(),
                paint: [rgb[0], rgb[1], rgb[2], metal_share],
                geom: [metrics.front_axle_z, metrics.windscreen_top_z, metrics.waist_y, metrics.roof_y],
                bounds: [metrics.rocker_y, metrics.handle_y, metrics.tail_z, -metrics.front_axle_z],
                lamps: [head_glow, tail_glow, pose.brake.clamp(0.0, 1.0), turn_signed],
                wear: [pose.dirt.clamp(0.0, 1.0), pose.frost.clamp(0.0, 1.0), pose.scraped.clamp(0.0, 1.0), seed],
                info: [first_part, flags, kind_i as u32, 0],
            };
            let Some(row_idx) = tc.instances.add(core::iter::once(row_u)) else { break };

            let key = (kind_i, lod);
            match cur_key {
                Some(prev) if prev == key => {}
                Some((pk, pl)) => {
                    tc.batches.push(TrafficBatch { kind: pk, lod: pl, instances: batch_start..row_idx });
                    batch_start = row_idx;
                    cur_key = Some(key);
                }
                None => {
                    batch_start = row_idx;
                    cur_key = Some(key);
                }
            }
        }
        if let Some((pk, pl)) = cur_key {
            let end = tc.instances.len();
            if end > batch_start {
                tc.batches.push(TrafficBatch { kind: pk, lod: pl, instances: batch_start..end });
            }
        }

        tc.instances.send(gpu);
        tc.parts.send(gpu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_thresholds_step_tv_one_level_lower() {
        // Mac (rich = true): <25 LOD0, 25..70 LOD1, 70..200 LOD2, >=200 LOD3.
        assert_eq!(lod_for_distance(4.0, true), 0);
        assert_eq!(lod_for_distance(24.9, true), 0);
        assert_eq!(lod_for_distance(25.0, true), 1);
        assert_eq!(lod_for_distance(69.9, true), 1);
        assert_eq!(lod_for_distance(70.0, true), 2);
        assert_eq!(lod_for_distance(199.9, true), 2);
        assert_eq!(lod_for_distance(200.0, true), 3);

        // TV (rich = false): strictly one step lower, clamped to 3.
        assert_eq!(lod_for_distance(4.0, false), 1);
        assert_eq!(lod_for_distance(24.9, false), 1);
        assert_eq!(lod_for_distance(25.0, false), 2);
        assert_eq!(lod_for_distance(69.9, false), 2);
        assert_eq!(lod_for_distance(70.0, false), 3);
        assert_eq!(lod_for_distance(200.0, false), 3);
    }

    #[test]
    fn alaska_paints_cover_all_eight_colours_and_yellow_bus() {
        for i in 0..8u32 {
            let (rgb, _) = alaska_paint(TrafficKind::Saloon, i);
            assert_eq!(rgb, ALASKA_PAINTS[i as usize].0);
        }
        assert_eq!(alaska_paint(TrafficKind::Bus, 3), SCHOOL_BUS_PAINT);
    }

    #[test]
    fn traffic_uniforms_size_and_alignment_match_wgsl() {
        assert_eq!(core::mem::size_of::<TrafficUniforms>(), 208);
        assert_eq!(core::mem::align_of::<TrafficUniforms>(), 4);
    }

    #[test]
    fn all_six_traffic_models_meet_lod_budgets_atlas_cap_and_tyre_ground_contact() {
        use crate::models::Model;
        let models_dir = format!("{}/../../assets/models", env!("CARGO_MANIFEST_DIR"));
        let color = std::fs::read(format!("{models_dir}/traffic_color.webp")).unwrap();
        let detail = std::fs::read(format!("{models_dir}/traffic_detail.webp")).unwrap();
        let mut total_bytes = color.len() + detail.len();
        assert!(
            total_bytes <= 1_500_000,
            "shared traffic atlas exceeds 1.5 MB: {} bytes",
            total_bytes
        );

        let caps = [6_000usize, 1_500, 400, 90];
        let required_parts = ["body", "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr", "driver", "passenger", "snow_cap"];

        for kind in TrafficKind::ALL {
            let m = kind.metrics();
            for (lod, &cap) in caps.iter().enumerate() {
                let path = format!("{models_dir}/traffic_{}_lod{lod}.glb", kind.name());
                let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
                total_bytes += bytes.len();
                let model = Model::read(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
                let tris = model.indices.len() / 3;
                assert!(tris <= cap && tris > 0, "{path}: {tris} tris (budget <= {cap})");
                if lod >= 2 {
                    assert!(model.glass.is_empty(), "{path}: LOD2/LOD3 must have zero separate glass draw");
                }
                for req in required_parts {
                    assert!(model.parts.iter().any(|p| p.name == req), "{path}: missing part {req}");
                }
                if kind == TrafficKind::WorkPickup && lod < 3 {
                    assert!(model.parts.iter().any(|p| p.name == "bed_cap"), "{path}: work_pickup missing separate bed_cap part");
                }
                // Check every wheel hub sits at y == tyre_radius and tyre bottom touches y == 0.
                for wname in ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"] {
                    let wi = model.parts.iter().position(|p| p.name == wname).unwrap();
                    let rest_y = model.parts[wi].rest.origin.y;
                    assert!(
                        (rest_y - m.tyre_radius).abs() < 0.015,
                        "{path} {wname}: hub y={rest_y:.3} expected tyre_radius={:.3}",
                        m.tyre_radius
                    );
                    let min_y = model
                        .places
                        .iter()
                        .filter(|pl| usize::from(pl.owner[0]) == wi)
                        .map(|pl| rest_y + f64::from(pl.pos[1]))
                        .fold(f64::MAX, f64::min);
                    assert!(min_y.abs() < 0.02, "{path} {wname}: bottom y={min_y:.4} expected 0.0");
                }

                // Exercise pose_traffic: braking dip pitches body while wheels stay on hubs, driver/snow toggle cleanly.
                let pose = TrafficPose {
                    kind,
                    floor: V3::ZERO,
                    att: Quat::IDENTITY,
                    scale: 1.0,
                    car_number: 5,
                    paint_override: None,
                    wheel_spin: 1.2,
                    wheel_steer: 0.25,
                    pitch_dip: 0.03,
                    occupied: false,
                    parked: true,
                    brake: 1.0,
                    indicator: -1.0,
                    dirt: 0.5,
                    frost: 0.7,
                    scraped: 0.8,
                    snow_cap: false,
                };
                let posed = pose_traffic(&model.parts, &pose, &m);
                let drv_i = model.parts.iter().position(|p| p.name == "driver").unwrap();
                let pax_i = model.parts.iter().position(|p| p.name == "passenger").unwrap();
                let snow_i = model.parts.iter().position(|p| p.name == "snow_cap").unwrap();
                let body_i = model.parts.iter().position(|p| p.name == "body").unwrap();
                assert_eq!(posed[drv_i].x.length_sq(), 0.0, "{path}: parked driver must collapse");
                assert_eq!(posed[pax_i].x.length_sq(), 0.0, "{path}: parked passenger must collapse");
                assert_eq!(posed[snow_i].x.length_sq(), 0.0, "{path}: clear snow_cap must collapse");
                assert!(posed[body_i].z.y < -0.02, "{path}: braking pitch_dip must dip nose down");
            }
        }
        assert!(
            total_bytes <= 2_500_000,
            "combined traffic models + atlas exceed 2.5 MB: {} bytes",
            total_bytes
        );
    }
}
