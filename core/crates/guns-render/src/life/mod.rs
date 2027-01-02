//! Draws what [`guns_life`] says is there: vehicles, birds, animals and people, their shadows, and
//! dust, smoke and spray.

pub(crate) mod blaze;
pub use blaze::FireStats;
mod coachlight;
pub use coachlight::MirrorRoad;
mod folds;
mod road;
mod passing;
mod tracer;

use guns_core::V3;
use guns_life::picture::{BODIES, PUFFS, WAKES, WASH};
use guns_life::{Body, Picture, Puff, Shape, Sight, Wake};

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::upscale::MOTION_FORMAT;
use crate::wiring::{self, Slot};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL, Scene};
use guns_models::living::shape::Corner;
use guns_models::living::{self as models, Block};

#[test]
fn body_materials_match_the_vertex_bytes() {
    use guns_models::living::shape::Stuff::*;
    let shader = include_str!("../shaders/life/body.wgsl");
    for material in [
        Paint, Dull, Glass, Lamp, TailLamp, Feather, Inside, Tube, Shell, Enamel, Clearcoat,
        Brushed, StopLens, ReverseLens, AmberLens, Tread, BackupLamp, StopStrip, RunningStrip, HeadLens, SpotLens, StagePanel,
        Silvered, Suede, Fascia, Dial, RotorFace, Forging, StoneGuard, Spoke, Creek, Shingle, Mud, Puddle, Driftwood,
    ] {
        let mut name = String::new();
        for ch in format!("{material:?}").chars() {
            if ch.is_uppercase() && !name.is_empty() { name.push('_'); }
            name.push(ch.to_ascii_uppercase());
        }
        let declaration = format!("const {name} = {}u;", material as i8);
        assert!(shader.lines().any(|line| line.trim() == declaration), "expected {declaration}");
    }
}

#[derive(Default)]
struct Rival {
    parts: std::ops::Range<usize>,
    opacity: f32,
}

fn glazing(shape: Shape) -> bool {
    matches!(shape, Shape::PloughGlass | Shape::FireEngineGlass | Shape::TruckGlass | Shape::RallyGlass | Shape::NorthGlass | Shape::SaloonGlass | Shape::TourGlass | Shape::ScooperGlass)
}

impl Rival {
    // Reserve visible solid parts after traffic has chosen its final models.
    // Keep glass in its normal pass so the interior shows through the windows.
    fn separate(&self, chosen: &[u16], counts: &mut [u32; KINDS * TIERS]) {
        if self.opacity >= 1. { return; }
        for &k in &chosen[self.parts.clone()] {
            if k != u16::MAX && !glazing(Shape::ALL[k as usize / TIERS]) {
                counts[k as usize] -= 1;
            }
        }
    }

    fn visibility(&self, index: usize) -> f32 {
        if self.parts.contains(&index) { self.opacity } else { 1. }
    }
}

#[test]
fn overlap_separates_only_visible_rival_solids() {
    let shell = Shape::RallyCar as u16 * TIERS as u16;
    let glass = Shape::RallyGlass as u16 * TIERS as u16;
    let far = shell + (TIERS as u16 - 1);
    // Other traffic can use the very same model on either side of the rival.
    let chosen = [shell, shell, u16::MAX, glass, far, far, glass];
    let mut counts = [0; KINDS * TIERS];
    for &k in &chosen {
        if k != u16::MAX { counts[k as usize] += 1; }
    }
    let mut rival = Rival { parts: 1..5, opacity: 1. };
    let normal = counts;
    rival.separate(&chosen,&mut counts);
    assert_eq!(counts,normal);
    rival.opacity = 0.36;
    rival.separate(&chosen,&mut counts);
    assert_eq!(counts[shell as usize],1);
    assert_eq!(counts[far as usize],1);
    assert_eq!(counts[glass as usize],2);
    assert_eq!(rival.visibility(3),0.36);
    assert_eq!(rival.visibility(5),1.);
}

/// Keep in step with `One` in pose.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct One {
    at: [f32; 4],
    turn: [f32; 4],
    tint: [f32; 4],
    pose: [f32; 4],
    moved: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shade {
    at: [f32; 4],
    turn: [f32; 4],
    blocks: [[f32; 8]; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ball {
    at: [f32; 4],
    color: [f32; 4],
    /// Height above the ground, seed, age, and the way it lies.
    more: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Glow {
    at: [f32; 4],
    light: [f32; 4],
}

/// The shade a vehicle drives through, and what its paintwork shows. Before body.wgsl and shade.wgsl.
pub(crate) const STREET_WGSL: &str = include_str!("../shaders/life/street.wgsl");

const SHADES: usize = 512;
// Two local cars. Marks share the multiply pass, never its shadow budget.
const MARKS: usize = 2*420;
const GLOWS: usize = 256;
/// Shadows of small things farther off than this are not seen.
const SHADE_SIGHT: f64 = 900.0;

/// One model, near or far.
#[derive(Clone, Copy, Default)]
struct Span {
    first: u32,
    count: u32,
}

const TIERS: usize = 3;

struct Kind {
    /// Near, middle, then far. Models without a separate middle form share `far`.
    spans: [Span; TIERS],
    has_mid: bool,
    reach: f32,
    shade: [Block; 2],
}

const KINDS: usize = Shape::ALL.len();

/// Headlamp reference, chassis orientation and the local rear lamp pair
/// (half separation, vertical offset, longitudinal offset, pressure).
// The last field selects the high work lights and rotating amber beam.
pub type RoadLight = (V3, guns_core::Quat, [f32;4], bool);

pub struct Life {
    rich: bool,
    pub cutaway: bool,
    /// None outside road scenes. Two empty seats still receive the night sky.
    pub road_lights: Option<[Option<RoadLight>; 2]>,
    pub road_water: f32,
    pub mirror_road: MirrorRoad,
    tracers: tracer::Tracers,
    blaze: blaze::BlazePass,
    kinds: Vec<Kind>,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    ones: wgpu::Buffer,
    shades: wgpu::Buffer,
    balls: wgpu::Buffer,
    glows: wgpu::Buffer,
    wakes: wgpu::Buffer,
    skyline: wgpu::Buffer,
    reflection: wgpu::BindGroup,
    reflection_layout: wgpu::BindGroupLayout,
    shadow_views: Vec<(wgpu::TextureView,wgpu::BindGroup)>,
    reflecting: bool,
    body: wgpu::RenderPipeline,
    glazing: wgpu::RenderPipeline,
    rival_depth: wgpu::RenderPipeline,
    rival_color: wgpu::RenderPipeline,
    rival_draws: Vec<(Span,u32,u32)>,
    shade: wgpu::RenderPipeline,
    puff: wgpu::RenderPipeline,
    blot: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    wake: wgpu::RenderPipeline,
    folds: wgpu::BindGroup,
    motion_layout: wgpu::BindGroupLayout,
    motion: Option<(wgpu::RenderPipeline, wgpu::BindGroup)>,

    /// What to draw next, as it was given.
    bodies: Vec<Body>,
    traffic_motion: Vec<guns_life::TrafficMotion>,
    marks: Vec<Body>,
    rival: Rival,
    ghost: Vec<(Body,f32)>,
    ghost_draws: Vec<(Span,u32,u32)>,
    reflected: Vec<Body>,
    puffs: Vec<Puff>,
    churned: Vec<Wake>,
    wash: Vec<(V3, f32, f32)>,
    /// Which model each body is drawn with, or none.
    chosen: Vec<u16>,
    passing: passing::Traffic,
    /// Those in the car parks: see land/parked.rs.
    pub(crate) parked: Vec<Body>,
    /// World floor origins of pickups rendered via `Jets::car_body`.
    textured_trucks: Vec<(V3, bool)>,
    /// True when `Jets::traffic_cars` draws road traffic & parked cars as workshop GLBs.
    pub(crate) traffic_workshop: bool,
    /// Rows of each model in `ones`.
    batches: [(u32, u32); KINDS * TIERS],
    rows: Vec<One>,
    shade_rows: Vec<Shade>,
    ball_rows: Vec<Ball>,
    glow_rows: Vec<Glow>,
    wake_rows: Vec<Glow>,
    last_time: f64,
}

/// Metres from the camera to the boot origin at the walking model change.
pub fn explorer_distance(rich: bool) -> f32 {
    if rich { 36.0 } else { 19.0 }
}

impl Life {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> Life {
        let mut corners: Vec<Corner> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let kinds = Shape::ALL
            .map(|shape| {
                let m = models::model_at(shape, gpu.quality.detail);
                let mut push_solid = |solid: &guns_models::living::shape::Solid| {
                    let (base, first) = (corners.len() as u32, indices.len() as u32);
                    corners.extend_from_slice(&solid.corners);
                    indices.extend(solid.indices.iter().map(|i| i + base));
                    Span { first, count: solid.indices.len() as u32 }
                };
                let near = push_solid(&m.near);
                let far = push_solid(&m.far);
                let (mid, has_mid) = match m.mid.as_ref() {
                    Some(mid) => (push_solid(mid), true),
                    None => (far, false),
                };
                Kind { spans: [near, mid, far], has_mid, reach: m.reach, shade: m.shade }
            })
            .into();
        let room = |label, size: usize| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let full = |label, usage, bytes: &[u8]| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let folds_layout = wiring::layout(&gpu.device, "folds", wgpu::ShaderStages::FRAGMENT, &[Slot::Flat, Slot::Sampler]);
        let again = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("folds"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let fallback = folds::texture(gpu);
        let folds = wiring::group(&gpu.device, "folds", &folds_layout, &[wiring::seen(&fallback), wgpu::BindingResource::Sampler(&again)]);
        let layout = wiring::layout(&gpu.device, "skyline", wgpu::ShaderStages::FRAGMENT, &[Slot::Uniform, Slot::Flat]);
        let skyline = full("skyline", wgpu::BufferUsages::UNIFORM, &[0; size_of::<coachlight::View>()]);
        let reflection = wiring::group(&gpu.device, "skyline", &layout, &[skyline.as_entire_binding(),wiring::seen(&fallback)]);
        let pipes = Pipes { gpu, frame };
        Life {
            rich: gpu.quality.detail > 0,
            skyline, reflection, reflecting: false, reflection_layout: layout.clone(), shadow_views: Vec::with_capacity(2),
            tracers: tracer::Tracers::new(&pipes),
            blaze: blaze::BlazePass::new(gpu, frame, &folds_layout),
            kinds,
            corners: full("life corners", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&corners)),
            indices: full("life indices", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)),
            ones: room("life", BODIES * size_of::<One>()),
            shades: room("life shadows", (SHADES+MARKS) * size_of::<Shade>()),
            balls: room("dust", PUFFS * size_of::<Ball>()),
            glows: room("headlamps", GLOWS * size_of::<Glow>()),
            cutaway:false,
            road_lights: None,
            road_water: 0.0,
            mirror_road: MirrorRoad::default(),
            wakes: room("wakes", WAKES * size_of::<Glow>()),
            body: pipes.body("fs", false, &layout),
            glazing: pipes.body("window", true, &layout),
            rival_depth: pipes.body("nearest", false, &layout),
            rival_color: pipes.body("fs", true, &layout),
            rival_draws: Vec::new(),
            shade: pipes.shade(&layout),
            puff: pipes.puff(&folds_layout, false),
            blot: pipes.puff(&folds_layout, true),
            glow: pipes.glow(),
            wake: pipes.wake(&folds_layout),
            folds,
            motion_layout: wiring::layout(&gpu.device, "motion of life", wgpu::ShaderStages::VERTEX, &[Slot::Uniform]),
            motion: None,
            bodies: Vec::with_capacity(BODIES),
            traffic_motion: Vec::with_capacity(128),
            marks: Vec::with_capacity(MARKS),
            rival: Rival::default(),
            ghost: Vec::new(),
            ghost_draws: Vec::new(),
            reflected: Vec::new(),
            puffs: Vec::with_capacity(PUFFS),
            churned: Vec::with_capacity(WAKES),
            wash: Vec::with_capacity(WASH),
            chosen: Vec::with_capacity(BODIES),
            passing: passing::Traffic::default(),
            parked: Vec::new(),
            textured_trucks: Vec::new(),
            traffic_workshop: false,
            batches: [(0, 0); KINDS * TIERS],
            rows: Vec::with_capacity(BODIES),
            shade_rows: Vec::with_capacity(SHADES+MARKS),
            ball_rows: Vec::with_capacity(PUFFS),
            glow_rows: Vec::with_capacity(GLOWS),
            wake_rows: Vec::with_capacity(WAKES),
            last_time: f64::MIN,
        }
    }

    /// Have this in the next pictures, until something else is shown.
    pub fn show(&mut self, picture: &Picture) {
        self.blaze.clear();
        self.cutaway=false;
        self.mirror_road = MirrorRoad::default();
        self.bodies.clear();
        self.marks.clear();
        self.rival = Rival::default();
        self.ghost.clear();
        self.reflected.clone_from(&picture.reflected);
        self.bodies.extend_from_slice(&picture.bodies);
        self.traffic_motion.clear();
        self.traffic_motion.extend_from_slice(&picture.traffic_motion);
        self.puffs.clear();
        self.puffs.extend_from_slice(&picture.puffs);
        self.churned.clear();
        self.churned.extend_from_slice(&picture.wakes);
        self.wash.clear();
        self.wash.extend_from_slice(&picture.wash);
    }

    pub fn flakes(&mut self, camera: crate::Camera, time: f64, wind: V3, velocity: V3, white: f64) {
        let room = PUFFS.saturating_sub(self.puffs.len());
        self.puffs.extend(flakes(camera, time, wind, velocity, white, self.rich).take(room));
    }

    pub fn vessel_wake(&mut self, wake: Option<Wake>) {
        if let Some(w) = wake && self.churned.len() < WAKES { self.churned.push(w); }
    }

    /// And these as well, the farthest puff first.
    pub fn show_also(&mut self, bodies: impl IntoIterator<Item = Body>, puffs: impl IntoIterator<Item = Puff>) {
        let left = PUFFS - self.puffs.len().min(PUFFS);
        self.puffs.extend(puffs.into_iter().take(left));
        for b in bodies {
            if b.shape == Shape::Skid && b.pose[0] > 0. {
                if self.marks.len() < MARKS { self.marks.push(b); }
            } else if self.bodies.len() < BODIES {
                self.bodies.push(b);
            }
        }
    }

    /// A live rival has paint, glass, a driver and tyre shadows. Fade the whole
    /// car together when the non-contact rules let the two cars overlap.
    pub fn show_rival(&mut self, parts: Vec<Body>, opacity: f32) {
        let first = self.bodies.len();
        if first + parts.len() > BODIES { return; }
        self.bodies.extend(parts);
        self.rival = Rival { parts: first..self.bodies.len(), opacity: opacity.clamp(0.,1.) };
    }

    /// Only the visible shell and wheels. A replay casts no shadows,
    /// contributes no reflected cars and leaves no marks on the road.
    pub fn show_ghost(&mut self, bodies: Vec<Body>, opacity: f32) {
        self.ghost.clear();
        self.ghost.extend(bodies.into_iter().filter(|b| matches!(b.shape,
            Shape::RallyCar | Shape::RallySkins | Shape::RallyKit | Shape::RallyGlass | Shape::GravelWheel
        )).map(|b| (b,opacity)));
    }

    /// Be able to say how it all moves, for a scaler. `before` is [`crate::upscale`]'s account of the last camera.
    pub(crate) fn follow(&mut self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, before: &wgpu::Buffer) {
        let group = wiring::group(&gpu.device, "motion of life", &self.motion_layout, &[before.as_entire_binding()]);
        self.motion = Some((Pipes { gpu, frame }.motion(&self.motion_layout), group));
    }

    /// For the land, which bends with it.
    pub(crate) fn wash(&self) -> &[(V3, f32, f32)] {
        &self.wash
    }

    pub(crate) fn reflect(&mut self, gpu: &Gpu, land: Option<&crate::land::Land>, eye: V3) {
        let strip = land.and_then(|l| {
            let at = coachlight::anchor(&self.bodies, eye, &self.rival)?;
            let (skyline,map) = l.skyline(at,eye)?;
            // Both panes can alternate paint maps every frame. Retain the
            // two most recent bindings without copying either texture.
            if let Some(i) = self.shadow_views.iter().position(|(v,_)| v == map) {
                self.shadow_views.swap(0,i);
            } else {
                let binding = wiring::group(&gpu.device,"road shadows",&self.reflection_layout,
                    &[self.skyline.as_entire_binding(),wiring::seen(map)]);
                self.shadow_views.truncate(1);
                self.shadow_views.insert(0,(map.clone(),binding));
            }
            Some(coachlight::View::new(skyline,self.bodies.iter().chain(&self.reflected),eye,at,&self.rival).road(&self.mirror_road))
        });
        if let Some(ref bins) = strip {
            gpu.queue.write_buffer(&self.skyline, 0, bytemuck::bytes_of(bins));
        } else if self.reflecting {
            self.shadow_views.clear();
            gpu.queue.write_buffer(&self.skyline, 0, &[0; 16]);
        }
        self.reflecting = strip.is_some();
    }

    /// Register world floor positions of pickups rendered via textured GLB `pickup_body*`, and whether each
    /// is its body alone, so that its plain wheels stay.
    pub fn set_textured_trucks(&mut self, floors: Vec<(V3, bool)>) {
        self.textured_trucks = floors;
    }

    fn replaced_by_traffic_workshop(shape: Shape) -> bool {
        matches!(
            shape,
            Shape::Car
                | Shape::Wagon
                | Shape::Pickup
                | Shape::Lorry
                | Shape::Bus
                | Shape::CarSnow
                | Shape::WagonSnow
                | Shape::PickupSnow
        )
    }

    /// Collect all road traffic and parked vehicles into instanced workshop [`crate::jets::TrafficPose`]s.
    pub(crate) fn collect_traffic(&self, winter: f32, out: &mut Vec<crate::jets::TrafficPose>) {
        use crate::jets::{TrafficKind, TrafficPose};
        let hash_pos = |at: V3| -> u32 {
            let x = (at.x * 2.0).round() as i32 as u32;
            let z = (at.z * 2.0).round() as i32 as u32;
            let mut h = x.wrapping_mul(374_761_393) ^ z.wrapping_mul(668_265_263) ^ 0x9e37_79b9;
            h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
            h ^ (h >> 16)
        };
        let pick_kind = |shape: Shape, id: u32, parked: bool| -> TrafficKind {
            let r = (id.wrapping_mul(2_654_435_761) >> 24) % 100;
            match shape {
                Shape::Bus => TrafficKind::Bus,
                Shape::Lorry => TrafficKind::Van,
                Shape::Pickup => if r < 70 { TrafficKind::WorkPickup } else { TrafficKind::Suv },
                Shape::Wagon => if r < 55 { TrafficKind::Estate } else { TrafficKind::Suv },
                _ if parked => {
                    if r < 45 {
                        TrafficKind::Saloon
                    } else if r < 70 {
                        TrafficKind::Estate
                    } else if r < 90 {
                        TrafficKind::Suv
                    } else {
                        TrafficKind::Van
                    }
                }
                _ => {
                    if r < 45 {
                        TrafficKind::Saloon
                    } else if r < 70 {
                        TrafficKind::Estate
                    } else if r < 85 {
                        TrafficKind::Suv
                    } else {
                        TrafficKind::Van
                    }
                }
            }
        };
        let snow_at = |list: &[Body], at: V3| -> bool {
            list.iter().any(|s| {
                matches!(s.shape, Shape::CarSnow | Shape::WagonSnow | Shape::PickupSnow)
                    && (s.at - at).length_sq() < 0.04
            })
        };
        let mut push_body = |b: &Body, motion: Option<&guns_life::TrafficMotion>, parked_list: Option<&[Body]>| {
            if !matches!(b.shape, Shape::Car | Shape::Wagon | Shape::Pickup | Shape::Lorry | Shape::Bus) {
                return;
            }
            if b.scale < 0.08 {
                return;
            }
            let is_live = motion.is_some();
            let occupied = is_live || b.pose[1] > 0.5 || b.vel.length_sq() > 0.04;
            let parked = parked_list.is_some() || !occupied;
            let car_number = motion.map_or_else(|| hash_pos(b.at), |m| m.seed);
            let kind = pick_kind(b.shape, car_number, parked);
            let metrics = kind.metrics();
            let back_off = match b.shape {
                Shape::Bus => 3.00,
                Shape::Lorry => 2.45,
                Shape::Pickup => if is_live { 1.80 } else { 1.60 },
                Shape::Wagon => 1.27,
                _ => if is_live { 1.35 } else { 1.27 },
            };
            let floor = b.at + b.turn.forward() * (back_off * f64::from(b.scale));
            // Parked Pickup bodies are scaled to 0.88 by `parked_pair`; restore to 0.96 so real-scale
            // workshop WorkPickup/SUV fills bays cleanly without protruding into neighbouring bays.
            let scale = if parked && b.shape == Shape::Pickup && (b.scale - 0.88).abs() < 0.03 {
                0.96
            } else {
                b.scale
            };
            let (wheel_spin, wheel_steer, pitch_dip, indicator, brake) = match motion {
                Some(m) => (
                    (m.along / metrics.tyre_radius).rem_euclid(core::f64::consts::TAU),
                    f64::from(m.steer),
                    f64::from(m.pitch_dip),
                    m.indicator,
                    if m.braking { 1.0 } else { 0.0 },
                ),
                None => (
                    f64::from(b.pose[0]),
                    0.0,
                    0.0,
                    0.0,
                    if b.pose[2] < -0.1 { 1.0 } else { 0.0 },
                ),
            };
            let h_frac = ((car_number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)) >> 16) as f32 / 65535.0;
            let has_snow = if winter > 0.25 && parked {
                parked_list.map_or_else(
                    || snow_at(&self.bodies, b.at) || h_frac > 0.42,
                    |list| snow_at(list, b.at),
                )
            } else {
                false
            };
            let dirt = if winter > 0.25 {
                if parked { 0.24 + 0.42 * h_frac } else { 0.34 + 0.48 * h_frac }
            } else {
                0.16 + 0.34 * h_frac
            };
            let frost = if winter > 0.25 && parked {
                if has_snow { 0.62 + 0.34 * h_frac } else { 0.16 + 0.28 * h_frac }
            } else {
                0.0
            };
            let scraped = if frost > 0.45 {
                match car_number % 6 {
                    0 | 3 => 0.92,
                    1 => 0.56,
                    _ => 0.0,
                }
            } else {
                0.0
            };
            // Preserve cream/white ski-resort shuttle paint when explicitly requested on a bus.
            let paint_override = if kind == TrafficKind::Bus && b.tint[0] > 0.55 && b.tint[2] > 0.45 {
                Some(([0.78, 0.76, 0.70], 0.08))
            } else {
                None
            };
            out.push(TrafficPose {
                kind,
                floor,
                att: b.turn,
                scale,
                car_number,
                paint_override,
                wheel_spin,
                wheel_steer,
                pitch_dip,
                occupied,
                parked,
                brake,
                indicator,
                dirt,
                frost,
                scraped,
                snow_cap: has_snow,
            });
        };

        for (i, b) in self.bodies.iter().enumerate() {
            let motion = self.traffic_motion.iter().find(|m| m.body_index == i);
            push_body(b, motion, None);
        }
        for b in &self.parked {
            push_body(b, None, Some(&self.parked));
        }
    }

    fn replaced_by_textured_truck(&self, b: &Body) -> bool {
        if self.textured_trucks.is_empty() {
            return false;
        }
        let max_d2 = match b.shape {
            Shape::OwnTruck | Shape::TruckFenders | Shape::TruckBed | Shape::TruckNose | Shape::TruckFittings => 0.25,
            // Preserve inside wet windscreen rain-wiper overlay (`pose[0] < -1.0`).
            Shape::TruckGlass if b.pose[0] >= -1.0 => 0.25,
            Shape::HandWheel => 3.0,
            Shape::TrailWheel => 12.0,
            _ => return false,
        };
        let wheel = b.shape == Shape::TrailWheel;
        self.textured_trucks.iter().any(|&(floor, bare)| !(bare && wheel) && (b.at - floor).length_sq() < max_d2)
    }

    pub fn prepare(&mut self, gpu: &Gpu, scene: &Scene<'_>, aspect: f64) {
        self.tracers.prepare(gpu, scene);
        self.blaze.prepare(gpu);
        let eye = scene.camera.eye;
        let gap = scene.time - self.last_time;
        self.last_time = scene.time;
        let gap = if (0.0..0.25).contains(&gap) { gap } else { 0.0 };
        let sight = Sight::new(eye, scene.camera.att, scene.camera.fov_y, aspect);
        let rich = gpu.quality.detail > 0;

        // Count the bodies of each model, then lay them out side by side.
        self.chosen.clear();
        let mut counts = [0u32; KINDS * TIERS];
        for b in &self.bodies {
            let kind = &self.kinds[b.shape as usize];
            let away = (b.at - eye).length() as f32;
            let tier = if kind.has_mid {
                let near_limit = (kind.reach * if rich { 14.0 } else { 8.0 }).max(if rich { 55.0 } else { 32.0 }) * b.scale;
                let mid_limit = (kind.reach * if rich { 45.0 } else { 30.0 }).max(if rich { 280.0 } else { 190.0 }) * b.scale;
                if away <= near_limit { 0 } else if away <= mid_limit { 1 } else { 2 }
            } else {
                let limit = if b.shape == Shape::TruckBed {
                    if rich { 52.0 } else { 28.0 }
                } else if b.shape == Shape::Person && b.pose[1]<=-4. && !rich {
                    // At driving height the cuff and face are subpixel by here.
                    22.
                } else if b.shape == Shape::Explorer {
                    explorer_distance(rich)
                } else {
                    kind.reach * if rich { 60.0 } else { 35.0 }
                };
                if away > limit * b.scale { 2 } else { 0 }
            };
            let which = b.shape as usize * TIERS + tier;
            let workshop_replaced = self.traffic_workshop && Self::replaced_by_traffic_workshop(b.shape);
            let seen = !workshop_replaced && !self.replaced_by_textured_truck(b) && sight.shows(b.at, (kind.reach * b.scale) as f64);
            self.chosen.push(if seen { which as u16 } else { u16::MAX });
            counts[which] += seen as u32;
        }
        let kinds = &self.kinds;
        let workshop = self.traffic_workshop;
        let parked = self.parked.iter().map(|b| {
            let kind = &kinds[b.shape as usize];
            let far = (b.at - eye).length() as f32 > if rich { 45.0 } else { 20.0 };
            let hide = workshop && Self::replaced_by_traffic_workshop(b.shape);
            (*b, if !hide && sight.shows(b.at, (kind.reach * b.scale) as f64) { b.shape as u16 * TIERS as u16 + if far { 2 } else { 0 } } else { u16::MAX })
        });
        self.passing.prepare(&self.bodies, &mut self.chosen, &mut counts, eye, rich, parked);
        self.rival.separate(&self.chosen, &mut counts);
        self.rival_draws.clear();
        let mut first = 0;
        for (batch, count) in self.batches.iter_mut().zip(counts) {
            *batch = (first, first);
            first += count;
        }
        self.rows.clear();
        self.rows.resize(first as usize, bytemuck::Zeroable::zeroed());
        self.shade_rows.clear();
        self.glow_rows.clear();
        // A shell precedes its trim and four wheels. Never carry the
        // supporting plane across a car boundary or into passing traffic.
        let mut support = None;
        for (index, (b, which)) in self.bodies.iter().chain(&self.passing.parts).zip(&self.chosen).enumerate() {
            let kind = &self.kinds[b.shape as usize];
            let from_eye = b.at - eye;
            let turn = [b.turn.x as f32, b.turn.y as f32, b.turn.z as f32, b.turn.w as f32];
            let [x, y, z] = from_eye.to_f32();
            let opacity = self.rival.visibility(index);
            if *which != u16::MAX {
                let batch = &mut self.batches[*which as usize];
                let moved = (b.vel * gap).to_f32();
                // Keep the shell finish separate from animation channels on other models.
                let dust = if b.shape.carries_road_film() { b.pose[1] } else { 0. };
                let row = One {
                    at: [x, y, z, b.scale],
                    turn,
                    tint: [b.tint[0].sqrt(), b.tint[1].sqrt(), b.tint[2].sqrt(), dust],
                    // Anchor the gust to the mast, independent of eye and split pane.
                    pose: if b.shape == Shape::StageFlag {
                        [((b.at.x*0.94+b.at.z*0.51) % std::f64::consts::TAU) as f32,0.,0.,0.]
                    } else { b.pose },
                    moved: [moved[0], moved[1], moved[2],
                        // Cars have no walking or wing cycle. Negative rates encode the overlap fade.
                        if opacity < 1. { opacity-1. } else { (18.0 * gap) as f32 }],
                };
                if opacity < 1. && !glazing(b.shape) {
                    let span = self.kinds[*which as usize / TIERS].spans[*which as usize % TIERS];
                    let start = self.rows.len() as u32;
                    self.rows.push(row);
                    if let Some((last,_,end)) = self.rival_draws.last_mut()
                        && last.first == span.first && last.count == span.count {
                        *end += 1;
                    } else {
                        self.rival_draws.push((span,start,start+1));
                    }
                } else {
                    self.rows[batch.1 as usize] = row;
                    batch.1 += 1;
                }
            }
            // Contact at the loaded tyre, independent of the body shadow.
            if index >= self.bodies.len() && !matches!(b.shape, Shape::SaloonWheel | Shape::Car | Shape::Pickup | Shape::Wagon) { continue; }
            if road::shell(b.shape) || b.shape == Shape::SaloonWheel { support = None; }
            if road::wheel(b.shape) || b.shape == Shape::SaloonWheel {
                if b.pose[1] > 0. && self.shade_rows.len() < SHADES && from_eye.length_sq() < 90. * 90. {
                    let (foot, q) = road::imprint(b,support);
                    let [u,v,w] = (foot - eye).to_f32();
                    let (width,length,kind) = if matches!(b.shape,Shape::TrailWheel | Shape::OdysseyWheel | Shape::GravelWheel | Shape::HareWheel | Shape::NorthWheel | Shape::TourWheel | Shape::SaloonWheel) {
                        (0.54,0.52 + 2.4*b.pose[2],3.)
                    } else { (0.68,0.89,2.) };
                    self.shade_rows.push(Shade {
                        at: [u,v,w,b.scale], turn: [q.x as f32,q.y as f32,q.z as f32,q.w as f32],
                        blocks: [[width,0.,length,0.,0.,b.pose[1]*opacity,0.,kind],[0.;8]],
                    });
                }
                continue;
            }
            // A bird is never on the ground, and an aircraft says when it is not.
            let on_ground = !b.is_aloft();
            // However many pieces a mast is in, its shadow is one, from its foot.
            let mast = b.shape == Shape::MastPiece;
            let (shade, reach, on_ground) = if mast { ([[0.42, 0.5 * b.pose[0], 0.42, 0.5 * b.pose[0], 0.0, 0.5], [0.0; 6]], b.pose[0], b.pose[0] > 0.0) } else { (kind.shade, kind.reach, on_ground) };
            let shade_sight = SHADE_SIGHT * f64::from(reach * b.scale / 6.0).max(1.0);
            let parked = index>=self.bodies.len() && index-self.bodies.len()<self.parked.len();
            let street = b.shape == Shape::Person && b.pose[1]<=-4.;
            let shade_sight = if rich { shade_sight } else if street { 38. } else if parked { 34. } else { shade_sight };
            // A shadow can be in view when what throws it is not.
            if on_ground && self.shade_rows.len() < SHADES && from_eye.length_sq() < shade_sight * shade_sight && sight.holds(b.at, 5.0 * (reach * b.scale) as f64) {
                let car = road::shell(b.shape);
                // Keep the shell and cab opaque inside the projection. Fade
                // their combined shadow, including the sky blocked by the floor.
                let mut strength = if car { 1. } else { opacity };
                if !rich && (street || parked) {
                    strength *= guns_core::math::smoothstep(shade_sight-from_eye.length(),0.,8.) as f32;
                }
                let mut row = Shade { at: [x,y,z,b.scale], turn,
                    blocks: shade.map(|[w,h,l,up,ahead,thick]| [w,h,l,up,ahead,thick*strength,
                        f32::from(u8::from(mast)),f32::from(u8::from(car))]) };
                if b.shape == Shape::StageFlag {
                    // Shadow blocks are offset along local Z. The cloth runs along +X.
                    let q = b.turn * guns_core::Quat::from_heading_pitch_bank(core::f64::consts::FRAC_PI_2,0.,0.);
                    row.turn = [q.x as f32,q.y as f32,q.z as f32,q.w as f32];
                    row.blocks[1][6] = 1.; // Narrow penumbra for the edge-on fabric.
                }
                let mut road_turn = b.turn;
                let mut receiver_weight = 1.;
                if car && from_eye.length_sq() < 90.*90.
                    && let Some((at,q,confidence)) = road::receiver(b, &self.bodies[index+1..]) {
                    let [u,v,w] = (at-eye).to_f32();
                    road_turn = q;
                    receiver_weight = confidence;
                    support = Some(q.up());
                    row.at = [u,v,w,b.scale];
                    row.turn = [q.x as f32,q.y as f32,q.z as f32,q.w as f32];
                    for block in &mut row.blocks {
                        let centre = b.at + (b.turn.up()*f64::from(block[3]) + b.turn.forward()*f64::from(block[4])) * f64::from(b.scale);
                        let local = q.unrotate(centre-at) * (1./f64::from(b.scale));
                        block[3] = local.y as f32;
                        block[4] = local.z as f32;
                    }
                }
                // The default foot plane is fine for a newly spawned
                // car. Never attach it to a jump with no reliable receiver.
                if car && support.is_none() && self.bodies[index+1..].iter().take(48)
                    .take_while(|part| !road::shell(part.shape))
                    .any(|part| road::wheel(part.shape) && part.pose[3] > 0.55) {
                    continue;
                }
                if car { row.blocks[0][7] = road::shadow_tag(opacity,receiver_weight); }
                // Spare pole flags carry body lean in the road frame.
                // A negative second tag selects the pickup cab. Values
                // above one still select the open Jackrabbit cage.
                if matches!(b.shape, Shape::Buggy | Shape::OwnTruck) && from_eye.length_sq() < 45.*45. {
                    let detail = ((45. - from_eye.length()) / 12.).clamp(0.,1.) as f32;
                    row.blocks[1][7] = if b.shape == Shape::OwnTruck { -detail } else { 1. + detail };
                    let lean = road_turn.unrotate(b.turn.up());
                    row.blocks[0][6] = lean.x as f32;
                    row.blocks[1][6] = lean.z as f32;
                }
                self.shade_rows.push(row);
            }
            if b.shape.has_lamps() && b.pose[3] > 0.0 && self.glow_rows.len() < GLOWS {
                self.glow_rows.extend(lamps(b, from_eye, kind.reach));
            }
        }
        // Append after the solid batches so the replay only reaches
        // the glass pass. Fade the entire car together near the camera.
        self.ghost_draws.clear();
        if let Some((shell,weight)) = self.ghost.iter().find(|(b,_)| b.shape == Shape::RallyCar) {
            let distance = (shell.at-eye).length();
            let fade = weight * guns_core::math::smoothstep(distance,4.,10.) as f32;
            if fade > 0. && sight.shows(shell.at,3.) && self.rows.len()+self.ghost.len() <= BODIES {
                for (b,_) in &self.ghost {
                    let kind = &self.kinds[b.shape as usize];
                    let span = kind.spans[if distance > 60. { 2 } else { 0 }];
                    let row = self.rows.len() as u32;
                    let [x,y,z] = (b.at-eye).to_f32();
                    let q = b.turn;
                    // Negative finish is reserved for replay opacity.
                    self.rows.push(One {
                        at:[x,y,z,b.scale], turn:[q.x as f32,q.y as f32,q.z as f32,q.w as f32],
                        tint:[1.,1.,1.,-fade], pose:b.pose, moved:[0.;4],
                    });
                    if let Some((last,_,end)) = self.ghost_draws.last_mut() && last.first == span.first && last.count == span.count {
                        *end += 1;
                    } else {
                        self.ghost_draws.push((span,row,row+1));
                    }
                }
            }
        }
        for m in &self.marks {
            let at = m.at-eye;
            let [width,half,depth,loose] = m.pose;
            if at.length_sq() > 55.*55. || !sight.shows(m.at,f64::from(half)+0.25) { continue; }
            let [x,y,z] = at.to_f32();
            let q = m.turn;
            self.shade_rows.push(Shade {
                at:[x,y,z,1.], turn:[q.x as f32,q.y as f32,q.z as f32,q.w as f32],
                blocks:[[width,0.,half,0.,0.,depth,loose,4.],[m.tint[0],m.tint[1],m.tint[2],0.,0.,0.,0.,0.]],
            });
        }
        self.blaze.shadows(eye, &mut self.shade_rows);
        self.ball_rows.clear();
        self.ball_rows.extend(self.puffs.iter().map(|p| {
            let [x, y, z] = (p.at - eye).to_f32();
            Ball { at: [x, y, z, p.radius], color: [p.color[0], p.color[1], p.color[2], p.thick], more: [p.above, p.seed, p.age, p.lies] }
        }));
        self.wake_rows.clear();
        self.wake_rows.extend(self.churned.iter().map(|w| {
            let [x, y, z] = (w.at - eye).to_f32();
            Glow { at: [x, y, z, w.long], light: [w.heading, w.strength, 0.0, 0.0] }
        }));
        gpu.queue.write_buffer(&self.wakes, 0, bytemuck::cast_slice(&self.wake_rows));
        gpu.queue.write_buffer(&self.ones, 0, bytemuck::cast_slice(&self.rows));
        gpu.queue.write_buffer(&self.shades, 0, bytemuck::cast_slice(&self.shade_rows));
        gpu.queue.write_buffer(&self.balls, 0, bytemuck::cast_slice(&self.ball_rows));
        gpu.queue.write_buffer(&self.glows, 0, bytemuck::cast_slice(&self.glow_rows));
    }

    /// Windows are blended once the land, sky and interior have been drawn.
    /// Triangles and draws in the current pane's body batches, counting each batch once.
    pub fn body_geometry(&self) -> (usize,usize) {
        let mut cost = (0,0);
        for (k,&(first,end)) in self.batches.iter().enumerate() {
            if end > first {
                cost.0 += self.kinds[k / TIERS].spans[k % TIERS].count as usize / 3 * (end-first) as usize;
                cost.1 += 1;
            }
        }
        cost
    }

    fn draw_bodies(&self, pass: &mut wgpu::RenderPass<'_>, flat: bool, glass: bool) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.ones.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (k, (first, end)) in self.batches.iter().enumerate().filter(|(k, _)| Shape::ALL[k / TIERS].is_flat() == flat && glazing(Shape::ALL[k / TIERS]) == glass) {
            let span = self.kinds[k / TIERS].spans[k % TIERS];
            if end > first {
                pass.draw_indexed(span.first..span.first + span.count, 0, *first..*end);
            }
        }
    }

    fn draw_rival(&self, pass: &mut wgpu::RenderPass<'_>) {
        for (span,start,end) in &self.rival_draws {
            pass.draw_indexed(span.first..span.first+span.count,0,*start..*end);
        }
    }

    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.rows.is_empty() {
            pass.set_pipeline(&self.body);
            pass.set_bind_group(1, self.shadow_views.first().map_or(&self.reflection, |(_,group)| group), &[]);
            self.draw_bodies(pass, false, false);
        }
        self.blaze.draw_solid(pass);
    }

    /// Shadows, dust and lamps, once the land and the sky are there.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>) {
        // Paving is laid over the ground after everything solid, so paint and rubber on it come later still.
        if !self.rows.is_empty() {
            pass.set_pipeline(&self.body);
            pass.set_bind_group(1, self.shadow_views.first().map_or(&self.reflection, |(_,group)| group), &[]);
            self.draw_bodies(pass, true, false);
        }
        if !self.wake_rows.is_empty() {
            pass.set_pipeline(&self.wake);
            pass.set_bind_group(1, &self.folds, &[]);
            pass.set_vertex_buffer(0, self.wakes.slice(..));
            pass.draw(0..4, 0..self.wake_rows.len() as u32);
        }
        if !self.shade_rows.is_empty() {
            pass.set_pipeline(&self.shade);
            pass.set_bind_group(1, self.shadow_views.first().map_or(&self.reflection, |(_,group)| group), &[]);
            pass.set_vertex_buffer(0, self.shades.slice(..));
            pass.draw(0..4, 0..self.shade_rows.len() as u32);
        }
        // Resolve the front surface of the entire overlapping car before
        // blending. Otherwise every layer of seats, wheels and trim accumulates.
        if !self.rival_draws.is_empty() {
            pass.set_bind_group(1, self.shadow_views.first().map_or(&self.reflection, |(_,group)| group), &[]);
            pass.set_vertex_buffer(0, self.corners.slice(..));
            pass.set_vertex_buffer(1, self.ones.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            for pipeline in [&self.rival_depth, &self.rival_color] {
                pass.set_pipeline(pipeline);
                self.draw_rival(pass);
            }
        }
        if !self.ghost_draws.is_empty() || [Shape::PloughGlass,Shape::FireEngineGlass,Shape::TruckGlass,Shape::RallyGlass,Shape::NorthGlass,Shape::SaloonGlass,Shape::TourGlass].iter().any(|shape| {
            let start = *shape as usize * TIERS;
            self.batches[start..start + TIERS].iter().any(|(first,end)| end > first)
        }) {
            pass.set_pipeline(&self.glazing);
            pass.set_bind_group(1, self.shadow_views.first().map_or(&self.reflection, |(_,group)| group), &[]);
            self.draw_bodies(pass, false, true);
            for (span,start,end) in &self.ghost_draws {
                pass.draw_indexed(span.first..span.first+span.count,0,*start..*end);
            }
        }
        self.tracers.draw(pass);
        self.blaze.draw_clear(pass, &self.folds);
        if !self.ball_rows.is_empty() {
            pass.set_bind_group(1, &self.folds, &[]);
            pass.set_vertex_buffer(0, self.balls.slice(..));
            for pipeline in [&self.blot, &self.puff] {
                pass.set_pipeline(pipeline);
                pass.draw(0..4, 0..self.ball_rows.len() as u32);
            }
        }
        if !self.glow_rows.is_empty() {
            pass.set_pipeline(&self.glow);
            pass.set_vertex_buffer(0, self.glows.slice(..));
            pass.draw(0..3, 0..self.glow_rows.len() as u32);
        }
    }

    pub(crate) fn draw_motion(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((pipeline, group)) = self.motion.as_ref().filter(|_| !self.rows.is_empty()) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, group, &[]);
            self.draw_bodies(pass, false, false);
            if self.rival.opacity >= 0.5 { self.draw_rival(pass); }
        }
    }

    /// Collect warm thermal emitters from living bodies (people, animals, running engines/vehicles, drones).
    pub fn warm_spots(&self, eye: V3, out: &mut Vec<crate::ThermalSpot>) {
        use Shape::*;
        for b in &self.bodies {
            let d = b.at - eye;
            let dist_sq = d.length_sq();
            if dist_sq > 260.0 * 260.0 || dist_sq < 0.04 {
                continue;
            }
            let spec: Option<(V3, f32, f32, f32)> = match b.shape {
                Person | Explorer | Driver | PickupDriver | Skier | Boarder | Marine
                | DerbyDriverBeard | DerbyDriverWelder | DerbyDriverGoggles | DerbyDriverHiVis
                | DerbyDriverSnowsuit | DerbyDriverGown | DerbyCrowdCheer | DerbyCrowdWarm | DerbyCrowdPhone => {
                    Some((V3::UP * 1.0, 0.55, 0.54, 1.85))
                }
                Moose | Horse | Cow | Bear => Some((V3::UP * 1.15, 0.95, 0.55, 1.15)),
                Sheep | Dog => Some((V3::UP * 0.55, 0.50, 0.52, 0.95)),
                Goose | SnowGoose | Gull | Crow | Eagle | Crane | Drake => Some((V3::ZERO, 0.35, 0.48, 0.85)),
                Car | Pickup | OwnTruck | Lorry | Bus | Tractor | FuelTruck | Tug | OwnTug | Engine
                | Plough | RallyCar | Buggy | Fastback | Estate | Saloon | TourSides | NorthSides
                | Odyssey | Kart | SledHull | DerbyQuad | Seiner | Launch | HarbourTug => {
                    // Warm engine bay and cab.
                    let fwd = b.turn.forward() * 1.35 + V3::UP * 0.95;
                    Some((fwd, 1.45, 0.52, 0.85))
                }
                FireDrone | Drone => Some((V3::ZERO, 0.55, 0.46, 0.85)),
                _ => None,
            };
            if let Some((off, radius, temp, stretch_y)) = spec {
                let rel = (d + off).to_f32();
                out.push(crate::ThermalSpot {
                    at: [rel[0], rel[1], rel[2], radius * b.scale.max(0.5)],
                    info: [temp, 0.0, stretch_y, 0.0],
                });
            }
        }
    }
}

// How far off a flake is still drawn, metres, how many there are in the box round the eye, and the most in view.
const SNOW_REACH: f64 = 7.;
const SNOW_THICK: u32 = 2400;
const SNOW_SEEN: usize = 480;

// A small repeating volume in world space gives each eye its own parallax.
// The negative age selects the flake in the spray shader. Its first
// two extra channels hold the projected displacement during a short exposure.
fn flakes(camera: crate::Camera, time: f64, wind: V3, velocity: V3, white: f64, rich: bool) -> impl Iterator<Item = Puff> {
    let (count, limit, size) = if rich { (SNOW_THICK, SNOW_SEEN, 1.) } else { (SNOW_THICK/2, SNOW_SEEN/2, 1.3) };
    let wrap = |x: f64| (x+SNOW_REACH).rem_euclid(2.*SNOW_REACH)-SNOW_REACH;
    let far = SNOW_REACH*SNOW_REACH;
    let strength = (white*1200.).clamp(0.,1.);
    (1..=count).filter_map(move |i| {
        let seed = f64::from(i);
        let weight = (seed*0.754877666).fract();
        let drift = wind*(0.8+0.35*weight) - V3::UP*(1.1+1.7*weight);
        let p = guns_core::v3(seed*12.283,seed*14.317,seed*7.421) + drift*time - camera.eye;
        let d = guns_core::v3(wrap(p.x),wrap(p.y),wrap(p.z));
        let depth = camera.att.forward().dot(d);
        let r = d.length_sq();
        if strength == 0. || depth <= 1.4 || depth*depth < 0.18*r || r > far { return None; }
        let fade = guns_core::math::smoothstep(depth,1.4,3.)*(1.-guns_core::math::smoothstep(r,0.45*far,far));
        let motion = (drift-velocity)*0.005;
        let slide = motion-d*(camera.att.forward().dot(motion)/depth);
        let offset = |axis: V3| slide.dot(axis).clamp(-0.09,0.09) as f32;
        Some(Puff { at: camera.eye+d, radius: (0.006+0.008*weight*weight) as f32 * size,
            thick: (0.8*fade*strength) as f32, color: [0.86,0.90,0.95],
            above: offset(camera.att.right()), seed: offset(camera.att.up()), age: -1., lies: 0. })
    }).take(limit)
}

#[test]
fn snow_is_local_bounded_and_moves_with_wind_and_the_driver() {
    let camera = crate::Camera { eye: V3::UP, att: guns_core::Quat::IDENTITY, fov_y: 1., near: 0.1 };
    let sample = |eye, time, speed, white| flakes(crate::Camera { eye, ..camera }, time, V3::RIGHT*5., speed, white, true)
        .collect::<Vec<_>>();
    let still = sample(camera.eye,0.,V3::ZERO,0.001);
    let tv = flakes(camera, 0., V3::RIGHT*5., V3::ZERO, 0.001, false).collect::<Vec<_>>();
    assert!(!tv.is_empty() && tv.len() <= SNOW_SEEN/2 && tv.len() < still.len());
    assert_eq!(tv[0].at, still[0].at);
    assert!(tv[0].radius > still[0].radius);
    assert!(!still.is_empty() && still.len() <= SNOW_SEEN && still.len() > 100);
    assert!(sample(camera.eye,0.,V3::ZERO,0.).is_empty());
    assert!(still.iter().all(|p| (p.at-camera.eye).length() <= SNOW_REACH && p.age < 0.));
    assert_ne!(still[0].at, sample(camera.eye,0.01,V3::ZERO,0.001)[0].at);
    assert_ne!(still[0].above, sample(camera.eye,0.,V3::RIGHT*12.,0.001)[0].above);
    let other = sample(V3::RIGHT*100.,0.,V3::ZERO,0.001);
    assert!(other.iter().all(|p| (p.at-V3::RIGHT*100.).length() <= SNOW_REACH));
}

/// The glare of headlamps, seen from in front, and of tail lamps from behind.
fn lamps(b: &Body, from_eye: V3, reach: f32) -> Option<Glow> {
    let ahead = b.turn.forward();
    let facing = -ahead.dot(from_eye) / from_eye.length().max(1.0);
    if b.shape.is_aircraft() {
        // Landing lights, in the wings and as bright as anything there is. From behind there is nothing to see.
        let share = ((facing - 0.35) / 0.65).max(0.0) as f32;
        let [x, y, z] = (from_eye + ahead * (0.15 * reach) as f64 + b.turn.up() * (0.09 * reach) as f64).to_f32();
        return (share > 0.0).then_some(Glow { at: [x, y, z, 0.20 + 0.025 * reach], light: [1.0, 0.95, 0.86, b.pose[3] * (20.0 + 6.0 * reach) * share * share] });
    }
    if facing.abs() < 0.25 {
        return None;
    }
    let share = ((facing.abs() - 0.25) / 0.75) as f32;
    let (along, light) = if facing > 0.0 { (reach * 0.92, [1.0, 0.93, 0.78, 34.0 * share * share * share]) } else { (-reach * 0.35, [1.0, 0.05, 0.03, 3.5 * share]) };
    let [x, y, z] = (from_eye + ahead * along as f64 + b.turn.up() * 0.8).to_f32();
    Some(Glow { at: [x, y, z, 0.42], light })
}

const CORNER: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Float32x3, 4 => Uint8x4];
const ONE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];

const BOTH: [&str; 2] = ["vs", "fs"];

const LIGHT: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add,
};
const ADD: wgpu::BlendState = wgpu::BlendState { color: LIGHT, alpha: LIGHT };

/// What is there times what is drawn.
const DARKEN: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
};

/// Makes the pipelines.
struct Pipes<'a> {
    gpu: &'a Gpu,
    frame: &'a wgpu::BindGroupLayout,
}

struct Plan<'a> {
    constants: &'a [(&'a str, f64)],
    label: &'a str,
    module: wgpu::ShaderModule,
    entries: [&'a str; 2],
    group: Option<&'a wgpu::BindGroupLayout>,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    blend: Option<wgpu::BlendState>,
    strip: bool,
    motion: bool,
}

impl Pipes<'_> {
    fn make(&self, plan: &Plan<'_>) -> wgpu::RenderPipeline {
        let groups: Vec<_> = core::iter::once(Some(self.frame)).chain(plan.group.map(Some)).collect();
        let layout = self.gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(plan.label), bind_group_layouts: &groups, immediate_size: 0 });
        let options = || wgpu::PipelineCompilationOptions { constants: plan.constants, ..Default::default() };
        self.gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(plan.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &plan.module, entry_point: Some(plan.entries[0]), compilation_options: options(), buffers: plan.buffers },
            primitive: wgpu::PrimitiveState { topology: if plan.strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(plan.blend.is_none() && !plan.motion),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: if plan.motion { 1 } else { self.gpu.quality.samples }, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &plan.module,
                entry_point: Some(plan.entries[1]),
                compilation_options: options(),
                targets: &[Some(wgpu::ColorTargetState { format: if plan.motion { MOTION_FORMAT } else { HDR_FORMAT }, blend: plan.blend, write_mask:
                    if plan.entries[1] == "nearest" { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL } })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    fn body(&self, fragment: &str, blend: bool, layout: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        let module = self.gpu.shader("life", &[FRAME_WGSL, LIGHT_WGSL, &guns_world::gravel::wgsl(), include_str!("../shaders/life/pose.wgsl"), STREET_WGSL, include_str!("../shaders/life/body.wgsl")]);
        let constants = [("RICH", f64::from(self.gpu.quality.detail > 0)),
            ("ULTRA", f64::from(self.gpu.quality.detail >= 2))];
        self.make(&Plan { constants: &constants, label: "life", module, entries: ["vs",fragment], group: Some(layout),
            buffers: &bodies(), blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING), strip: false, motion: false })
    }

    fn motion(&self, before: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        let module = self.gpu.shader("motion of life", &[FRAME_WGSL, include_str!("../shaders/life/pose.wgsl"), include_str!("../shaders/life/moved.wgsl")]);
        self.make(&Plan { constants: &[], label: "motion of life", module, entries: BOTH, group: Some(before), buffers: &bodies(), blend: None, strip: false, motion: true })
    }

    fn shade(&self, street: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
        let module = self.gpu.shader("life shadows", &[FRAME_WGSL, LIGHT_WGSL, STREET_WGSL, include_str!("../shaders/life/shade.wgsl")]);
        self.make(&Plan { constants: &[], label: "life shadows", module, entries: BOTH, group: Some(street), buffers: &[each::<Shade>(&ROW)], blend: Some(DARKEN), strip: true, motion: false })
    }

    /// Dust itself, or the shade it throws.
    fn puff(&self, folds: &wgpu::BindGroupLayout, blot: bool) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let module = self.gpu.shader("dust", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/puff.wgsl")]);
        let (entries, blend) = if blot { (["vs_blot", "fs_blot"], DARKEN) } else { (["vs", "fs"], wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) };
        self.make(&Plan { constants: &[], label: "dust", module, entries, group: Some(folds), buffers: &[each::<Ball>(&ROW)], blend: Some(blend), strip: true, motion: false })
    }

    fn wake(&self, folds: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let module = self.gpu.shader("wakes", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/wake.wgsl")]);
        self.make(&Plan { constants: &[], label: "wakes", module, entries: BOTH, group: Some(folds), buffers: &[each::<Glow>(&ROW)], blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), strip: true, motion: false })
    }

    fn glow(&self) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let module = self.gpu.shader("headlamps", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/land/lamps.wgsl")]);
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        self.make(&Plan { constants: &[], label: "headlamps", module, entries: BOTH, group: None, buffers: &[each::<Glow>(&ROW)], blend: Some(wgpu::BlendState { color: add, alpha: add }), strip: false, motion: false })
    }
}

fn each<T>(attributes: &[wgpu::VertexAttribute]) -> Option<wgpu::VertexBufferLayout<'_>> {
    Some(wgpu::VertexBufferLayout { array_stride: size_of::<T>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes })
}

fn bodies() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    [Some(wgpu::VertexBufferLayout { array_stride: size_of::<Corner>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &CORNER }), each::<One>(&ONE)]
}
