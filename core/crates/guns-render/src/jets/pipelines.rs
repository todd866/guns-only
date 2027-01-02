//! How each kind of thing in this module is drawn: shaders, blending and depth rules.

use crate::bindings::{COMPARE, DEPTH, PICTURE, ROWS, SMOOTH, layout};
use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, Gpu, HDR_FORMAT, InAir};
use crate::jets::ground::{OUTLINE_FORMAT, ground_shadow_wgsl};
use crate::jets::hangar::{LOOK, PLACE};
use crate::models::material_constants;
use crate::{FRAME_WGSL, LIGHT_WGSL};
use guns_core::JetKind;
use wgpu::ShaderStages as Stages;

const JET_WGSL: &str = concat!(include_str!("../shaders/instruments.wgsl"),include_str!("../shaders/jet.wgsl"));
pub const SUN_MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

pub struct Pipelines {
    /// Group 0 of everything in the scene.
    frame_layout: wgpu::BindGroupLayout,
    /// Aircraft, their parts and the shadow map: group 1 for everything drawn with jet.wgsl.
    pub scene_layout: wgpu::BindGroupLayout,
    /// Traffic & parked workshop vehicles: group 1 for traffic.wgsl.
    pub traffic_layout: wgpu::BindGroupLayout,
    /// The same without the shadow map, while that map is being drawn.
    pub caster_layout: wgpu::BindGroupLayout,
    pub skin_layout: wgpu::BindGroupLayout,
    pub flame_layout: wgpu::BindGroupLayout,
    pub small_layout: wgpu::BindGroupLayout,
    /// What is solid and what is glass.
    pub lit: InAir<Lit>,
    pub flame: wgpu::RenderPipeline,
    /// The same flame when the eye is inside it.
    pub flame_around: wgpu::RenderPipeline,
    pub small: wgpu::RenderPipeline,
    pub caster: wgpu::RenderPipeline,
    pub lamp: wgpu::RenderPipeline,
    pub disc: wgpu::RenderPipeline,
    pub outline: wgpu::RenderPipeline,
    pub vapour: wgpu::RenderPipeline,
}

/// Aircraft, cockpits and ships themselves.
pub struct Lit {
    pub solid: wgpu::RenderPipeline,
    pub tint: wgpu::RenderPipeline,
    pub glint: wgpu::RenderPipeline,
    pub canopy: wgpu::RenderPipeline,
    /// The outside of a ship, on which aircraft throw shadows.
    pub deck: wgpu::RenderPipeline,
    /// Textured exterior vehicles (Kodiak pickup & workshop cars).
    pub car_solid: wgpu::RenderPipeline,
    pub car_tint: wgpu::RenderPipeline,
    pub car_glint: wgpu::RenderPipeline,
    /// Instanced workshop traffic & parked vehicles (6 kinds × 4 LODs).
    pub traffic_solid: wgpu::RenderPipeline,
    pub traffic_glass: wgpu::RenderPipeline,
}

/// The number jet.wgsl knows a cockpit by.
fn seat(kind: JetKind) -> f64 {
    match kind {
        JetKind::Gunship => 2.0,
        JetKind::Heron => 3.0,
        JetKind::Cub => 4.0,
        JetKind::Car => 5.0,
        _ => 1.0,
    }
}

/// Slices in one jet's vapour, on a small machine and on one with power to spare.
const SLICES: [u32; 2] = [14, 24];

pub fn slices(gpu: &Gpu) -> u32 {
    SLICES[usize::from(gpu.quality.detail > 0)]
}

/// Adds light to what is there and leaves alpha alone.
const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
};
/// Multiplies what is there by the colour, and covers up alpha by the same amount.
const FILTER: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
};

struct Recipe<'a> {
    label: &'a str,
    module: &'a wgpu::ShaderModule,
    groups: &'a [Option<&'a wgpu::BindGroupLayout>],
    vertex: &'a str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    fragment: &'a str,
    /// Set for things that let light through. They are hidden by what is in front but hide nothing.
    blend: Option<wgpu::BlendState>,
    /// How its depth must compare with what is there.
    depth: wgpu::CompareFunction,
    cull: Option<wgpu::Face>,
    topology: wgpu::PrimitiveTopology,
    constants: &'a [(&'a str, f64)],
}

impl Recipe<'_> {
    /// A pipeline for the scene, or for the little pictures of far jets, which are set up alike.
    fn build(&self, gpu: &Gpu) -> wgpu::RenderPipeline {
        self.for_target(gpu, HDR_FORMAT)
    }

    fn for_target(&self, gpu: &Gpu, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let compilation_options = || wgpu::PipelineCompilationOptions { constants: self.constants, ..Default::default() };
        gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&pipeline_layout(gpu, self.label, self.groups)),
            vertex: wgpu::VertexState { module: self.module, entry_point: Some(self.vertex), compilation_options: compilation_options(), buffers: self.buffers },
            // Corners run clockwise seen from outside in our left-handed axes.
            primitive: wgpu::PrimitiveState { front_face: wgpu::FrontFace::Cw, cull_mode: self.cull, topology: self.topology, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(self.blend.is_none()),
                depth_compare: Some(self.depth),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: self.module,
                entry_point: Some(self.fragment),
                compilation_options: compilation_options(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: self.blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn pipeline_layout(gpu: &Gpu, label: &str, groups: &[Option<&wgpu::BindGroupLayout>]) -> wgpu::PipelineLayout {
    gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 })
}

impl Pipelines {
    /// `ground` is the layout of [`crate::jets::GroundShadows`].
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, ground: &wgpu::BindGroupLayout) -> Pipelines {
        let both = Stages::VERTEX_FRAGMENT;
        let scene_layout = layout(gpu, "jets", &[(both, ROWS), (Stages::VERTEX, ROWS), (Stages::FRAGMENT, DEPTH), (Stages::FRAGMENT, COMPARE), (Stages::FRAGMENT, PICTURE)]);
        let traffic_layout = layout(gpu, "traffic cars", &[(both, ROWS), (Stages::VERTEX, ROWS)]);
        let caster_layout = layout(gpu, "jets as the sun sees them", &[(Stages::VERTEX, ROWS), (Stages::VERTEX, ROWS)]);
        let skin_layout = layout(gpu, "skin", &[(Stages::FRAGMENT, PICTURE), (Stages::FRAGMENT, PICTURE), (Stages::FRAGMENT, SMOOTH)]);
        let flame_layout = layout(gpu, "flames", &[(both, ROWS)]);
        let small_layout = layout(gpu, "far jets", &[(both, ROWS), (Stages::FRAGMENT, PICTURE), (Stages::FRAGMENT, SMOOTH)]);

        let materials = material_constants();
        let (near_air, shine, jet) = (include_str!("../shaders/near_air.wgsl"), include_str!("../shaders/shine.wgsl"), JET_WGSL);
        let casters = gpu.shader("jet shadows", &[FRAME_WGSL, LIGHT_WGSL, near_air, shine, &materials, jet, include_str!("../shaders/sun_map.wgsl"), include_str!("../shaders/outline.wgsl")]);
        let lamps = gpu.shader("lamps", &[FRAME_WGSL, LIGHT_WGSL, near_air, include_str!("../shaders/lamp.wgsl")]);
        let rotors = gpu.shader("rotors", &[FRAME_WGSL, LIGHT_WGSL, near_air, include_str!("../shaders/rotor.wgsl")]);
        let flames = gpu.shader("flames", &[FRAME_WGSL, LIGHT_WGSL, near_air, include_str!("../shaders/flame.wgsl")]);
        let smalls = gpu.shader("far jets", &[FRAME_WGSL, include_str!("../shaders/small.wgsl")]);

        let lit = InAir::open(|thick| lit(gpu, [frame, &scene_layout, &traffic_layout, &skin_layout, ground], thick));
        let rich = gpu.quality.detail > 0;
        let without_model = |label, module, group, blend, depth, cull, topology, constants| {
            Recipe { label, module, groups: &[Some(frame), Some(group)], vertex: "vs", buffers: &[], fragment: "fs", blend: Some(blend), depth, cull, topology, constants }.build(gpu)
        };
        let flame_constants = [("STEPS", if rich { 20.0 } else { 10.0 })];
        let triangles = wgpu::PrimitiveTopology::TriangleList;
        let flame = |depth, cull| without_model("flames", &flames, &flame_layout, ADD, depth, Some(cull), triangles, &flame_constants);
        // From inside only the back of the flame's box is in view, and it may lie behind the jet. The
        // flame itself is all nearer than the nozzle, so nothing can hide it.
        let flame_around = flame(wgpu::CompareFunction::Always, wgpu::Face::Front);
        let flame = flame(DEPTH_COMPARE, wgpu::Face::Back);
        let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let small = without_model("far jets", &smalls, &small_layout, over, DEPTH_COMPARE, None, wgpu::PrimitiveTopology::TriangleStrip, &[]);
        let lamp = without_model("lamps", &lamps, &flame_layout, ADD, DEPTH_COMPARE, None, wgpu::PrimitiveTopology::TriangleStrip, &[]);
        let disc = without_model("rotors", &rotors, &flame_layout, over, DEPTH_COMPARE, None, triangles, &[]);
        let mists = gpu.shader("vapour", &[FRAME_WGSL, LIGHT_WGSL, near_air, include_str!("../shaders/vapour.wgsl")]);
        let vapour = without_model("vapour", &mists, &flame_layout, over, DEPTH_COMPARE, None, wgpu::PrimitiveTopology::TriangleStrip, &[("SLICES", f64::from(slices(gpu)))]);
        let sun_groups = [Some(frame), Some(&caster_layout)];
        let outline = outline(gpu, &casters, &sun_groups);
        let caster = caster(gpu, &casters, &sun_groups);
        Pipelines { frame_layout: frame.clone(), scene_layout, traffic_layout, caster_layout, skin_layout, flame_layout, small_layout, lit, flame, flame_around, small, caster, lamp, disc, outline, vapour }
    }

    /// What draws the inside of this kind of aircraft, and nothing else.
    pub fn cockpit(&self, gpu: &Gpu, kind: JetKind, thick: bool) -> wgpu::RenderPipeline {
        self.inside(gpu, kind, thick, "fs_solid")
    }

    /// The same for a cockpit that a sharper picture of itself will cover.
    pub fn cockpit_under(&self, gpu: &Gpu, kind: JetKind, thick: bool) -> wgpu::RenderPipeline {
        self.inside(gpu, kind, thick, "fs_under")
    }

    fn inside(&self, gpu: &Gpu, kind: JetKind, thick: bool, fragment: &str) -> wgpu::RenderPipeline {
        let module = gpu.shader_in(thick, "cockpit", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/near_air.wgsl"),
            include_str!("../shaders/shine.wgsl"), &material_constants(), JET_WGSL]);
        Recipe {
            label: "cockpit",
            module: &module,
            groups: &[Some(&self.frame_layout), Some(&self.scene_layout), Some(&self.skin_layout)],
            vertex: "vs",
            buffers: &[Some(PLACE), Some(LOOK)],
            fragment,
            blend: None,
            depth: DEPTH_COMPARE,
            cull: Some(wgpu::Face::Back),
            topology: wgpu::PrimitiveTopology::TriangleList,
            constants: &[("RICH", f64::from(u8::from(gpu.quality.detail > 0))), ("WHOSE", seat(kind))],
        }
        .build(gpu)
    }

    /// See [`InAir`].
    pub fn suit(&mut self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, ground: &wgpu::BindGroupLayout, thick: bool) {
        let groups = [frame, &self.scene_layout, &self.traffic_layout, &self.skin_layout, ground];
        self.lit.suit(thick, |thick| lit(gpu, groups, thick));
    }
}

impl super::Jets {
    pub(crate) fn deck_pipeline(&self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, develop: &wgpu::BindGroupLayout,
                               format: wgpu::TextureFormat, thick: bool) -> wgpu::RenderPipeline {
        let p = &self.pipelines;
        let film = crate::finish::RESPONSE_WGSL.replace("@group(0)", "@group(3)");
        let shader = gpu.shader_in(thick, "cockpit at display resolution", &[
            FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/near_air.wgsl"), include_str!("../shaders/shine.wgsl"),
            &material_constants(), JET_WGSL, crate::EYES_WGSL,
            crate::finish::DISPLAY_WGSL, &film, include_str!("../shaders/cockpit.wgsl"),
        ]);
        Recipe {
            label: "cockpit at display resolution",
            module: &shader,
            groups: &[Some(frame), Some(&p.scene_layout), Some(&p.skin_layout), Some(develop)],
            vertex: "vs",
            buffers: &[Some(PLACE), Some(LOOK)],
            fragment: "fs_cockpit",
            blend: None,
            depth: DEPTH_COMPARE,
            cull: Some(wgpu::Face::Back),
            topology: wgpu::PrimitiveTopology::TriangleList,
            constants: &[("RICH", f64::from(u8::from(gpu.quality.detail > 0))), ("WHOSE", seat(JetKind::F22))],
        }.for_target(gpu,format)
    }
}

fn lit(gpu: &Gpu, [frame, scene, traffic_layout, skin, ground]: [&wgpu::BindGroupLayout; 5], thick: bool) -> Lit {
    let materials = material_constants();
    let (near_air, shine, jet) = (include_str!("../shaders/near_air.wgsl"), include_str!("../shaders/shine.wgsl"), JET_WGSL);
    let jets = gpu.shader_in(thick, "jets", &[FRAME_WGSL, LIGHT_WGSL, near_air, shine, &materials, jet,
        include_str!("../shaders/hud-optics.wgsl"), include_str!("../shaders/glass.wgsl")]);
    let decks = gpu.shader_in(thick, "decks", &[FRAME_WGSL, LIGHT_WGSL, near_air, shine, &materials, jet, &ground_shadow_wgsl(3), include_str!("../shaders/deck.wgsl")]);
    let car_grime = include_str!("../shaders/car_grime.wgsl");
    let cars = gpu.shader_in(thick, "cars", &[FRAME_WGSL, LIGHT_WGSL, near_air, shine, &materials, jet, car_grime, include_str!("../shaders/car.wgsl")]);
    let traffic = gpu.shader_in(thick, "traffic cars", &[FRAME_WGSL, LIGHT_WGSL, near_air, shine, &materials, car_grime, include_str!("../shaders/traffic.wgsl")]);
    let jet_constants = [("RICH", f64::from(u8::from(gpu.quality.detail > 0)))];
    let on_jets = |label, fragment, blend, cull| {
        Recipe {
            label,
            module: &jets,
            groups: &[Some(frame), Some(scene), Some(skin)],
            vertex: "vs",
            buffers: &[Some(PLACE), Some(LOOK)],
            fragment,
            blend,
            depth: DEPTH_COMPARE,
            cull,
            topology: wgpu::PrimitiveTopology::TriangleList,
            constants: &jet_constants,
        }
        .build(gpu)
    };
    let on_cars = |label, fragment, blend, cull| {
        Recipe {
            label,
            module: &cars,
            groups: &[Some(frame), Some(scene), Some(skin)],
            vertex: "vs_car",
            buffers: &[Some(PLACE), Some(LOOK)],
            fragment,
            blend,
            depth: DEPTH_COMPARE,
            cull,
            topology: wgpu::PrimitiveTopology::TriangleList,
            constants: &jet_constants,
        }
        .build(gpu)
    };
    let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
    let solid = on_jets("jets", "fs_solid", None, Some(wgpu::Face::Back));
    let tint = on_jets("glass tint", "fs_tint", Some(FILTER), None);
    let glint = on_jets("glass glint", "fs_glint", Some(ADD), None);
    let canopy = on_jets("canopy from inside", "fs_canopy", Some(over), None);
    let car_solid = on_cars("car body", "fs_car_solid", None, Some(wgpu::Face::Back));
    let car_tint = on_cars("car glass tint", "fs_car_tint", Some(FILTER), None);
    let car_glint = on_cars("car glass glint", "fs_car_glint", Some(ADD), None);
    let on_traffic = |label, fragment, blend, cull| {
        Recipe {
            label,
            module: &traffic,
            groups: &[Some(frame), Some(traffic_layout), Some(skin)],
            vertex: "vs_traffic",
            buffers: &[Some(PLACE), Some(LOOK)],
            fragment,
            blend,
            depth: DEPTH_COMPARE,
            cull,
            topology: wgpu::PrimitiveTopology::TriangleList,
            constants: &jet_constants,
        }
        .build(gpu)
    };
    let traffic_solid = on_traffic("traffic solid", "fs_traffic_solid", None, Some(wgpu::Face::Back));
    let traffic_glass = on_traffic("traffic glass", "fs_traffic_glass", Some(over), Some(wgpu::Face::Back));
    let deck = Recipe {
        label: "decks",
        module: &decks,
        groups: &[Some(frame), Some(scene), Some(skin), Some(ground)],
        vertex: "vs",
        buffers: &[Some(PLACE), Some(LOOK)],
        fragment: "fs_deck",
        blend: None,
        depth: DEPTH_COMPARE,
        cull: Some(wgpu::Face::Back),
        topology: wgpu::PrimitiveTopology::TriangleList,
        constants: &jet_constants,
    }
    .build(gpu);
    Lit { solid, tint, glint, canopy, deck, car_solid, car_tint, car_glint, traffic_solid, traffic_glass }
}

/// Draws only depth, as the sun sees it: 0 nearest the sun.
fn caster(gpu: &Gpu, module: &wgpu::ShaderModule, groups: &[Option<&wgpu::BindGroupLayout>]) -> wgpu::RenderPipeline {
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("jet shadows"),
        layout: Some(&pipeline_layout(gpu, "jet shadows", groups)),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_depth"), compilation_options: Default::default(), buffers: &[Some(PLACE)] },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SUN_MAP_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            // A surface at a shallow angle to the sun spans several depths within one texel.
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
        }),
        multisample: Default::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

/// Fills in outlines as the sun sees them. Where jets overlap themselves the larger value stays.
fn outline(gpu: &Gpu, module: &wgpu::ShaderModule, groups: &[Option<&wgpu::BindGroupLayout>]) -> wgpu::RenderPipeline {
    let larger = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("jet outlines"),
        layout: Some(&pipeline_layout(gpu, "jet outlines", groups)),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_outline"), compilation_options: Default::default(), buffers: &[Some(PLACE)] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_outline"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: OUTLINE_FORMAT,
                blend: Some(wgpu::BlendState { color: larger, alpha: larger }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
