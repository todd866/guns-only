//! Short spellings for what every pass needs: bind groups numbered in the order they are listed,
//! compute pipelines, and pipelines that cover a target with one triangle.

use wgpu::{BindGroup, BindGroupLayout, BindingResource, Device, ShaderStages, TextureFormat, TextureView, TextureViewDimension};

/// What a shader finds at one binding.
#[derive(Clone, Copy)]
pub enum Slot {
    Uniform,
    /// A buffer the shader writes, or reads back what it wrote last frame.
    Storage,
    Sampler,
    /// Filtered textures, flat and solid.
    Flat,
    Unfiltered,
    Solid,
    /// The depth of a scene, read one pixel at a time: of `many` samples, or of one.
    Depth { many: bool },
    WriteFlat(TextureFormat),
    WriteSolid(TextureFormat),
}

impl Slot {
    fn ty(self) -> wgpu::BindingType {
        let sampled = |view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        };
        let written = |format, view_dimension| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        match self {
            Slot::Uniform => buffer(wgpu::BufferBindingType::Uniform),
            Slot::Storage => buffer(wgpu::BufferBindingType::Storage { read_only: false }),
            Slot::Sampler => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            Slot::Unfiltered => wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            Slot::Flat => sampled(TextureViewDimension::D2),
            Slot::Solid => sampled(TextureViewDimension::D3),
            Slot::Depth { many } => {
                wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: many }
            }
            Slot::WriteFlat(f) => written(f, TextureViewDimension::D2),
            Slot::WriteSolid(f) => written(f, TextureViewDimension::D3),
        }
    }
}

pub fn layout(device: &Device, label: &str, visibility: ShaderStages, slots: &[Slot]) -> BindGroupLayout {
    let entries: Vec<_> = (0..)
        .zip(slots)
        .map(|(binding, slot)| wgpu::BindGroupLayoutEntry { binding, visibility, ty: slot.ty(), count: None })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
}

pub fn group(device: &Device, label: &str, layout: &BindGroupLayout, resources: &[BindingResource<'_>]) -> BindGroup {
    let entries: Vec<_> =
        (0..).zip(resources).map(|(binding, r)| wgpu::BindGroupEntry { binding, resource: r.clone() }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries: &entries })
}

pub fn seen(view: &TextureView) -> BindingResource<'_> {
    BindingResource::TextureView(view)
}

fn pipeline_layout(device: &Device, label: &str, groups: &[&BindGroupLayout]) -> wgpu::PipelineLayout {
    let groups: Vec<_> = groups.iter().map(|g| Some(*g)).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

pub fn compute(
    device: &Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    groups: &[&BindGroupLayout],
) -> wgpu::ComputePipeline {
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout(device, label, groups)),
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// A pipeline that covers its targets with one triangle. `scene` is set for passes drawn inside the
/// scene, behind everything already there, and gives its depth test and sample count.
pub fn full_screen(
    device: &Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    groups: &[&BindGroupLayout],
    formats: &[TextureFormat],
    scene: Option<(wgpu::DepthStencilState, u32)>,
) -> wgpu::RenderPipeline {
    full_screen_over(device, label, module, entry, groups, formats, scene, None)
}

/// The same, mixed with what is there already.
#[allow(clippy::too_many_arguments)]
pub fn full_screen_over(
    device: &Device,
    label: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
    groups: &[&BindGroupLayout],
    formats: &[TextureFormat],
    scene: Option<(wgpu::DepthStencilState, u32)>,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let targets: Vec<_> = formats.iter().map(|f| Some(wgpu::ColorTargetState { blend, ..(*f).into() })).collect();
    let (depth_stencil, count) = scene.map_or((None, 1), |(d, n)| (Some(d), n));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout(device, label, groups)),
        vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil,
        multisample: wgpu::MultisampleState { count, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Draw one full-screen triangle into `views`, replacing whatever they held.
pub fn cover(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&BindGroup],
    views: &[&TextureView],
) {
    cover_part(encoder, label, pipeline, groups, views, None);
}

/// The same in one part of them: left, top, width and height. The first part makes the rest dark, and the others leave it.
pub fn cover_part(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&BindGroup],
    views: &[&TextureView],
    at: Option<([u32; 4], bool)>,
) {
    let load = if at.is_none_or(|a| a.1) { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
    let attachments: Vec<_> = views
        .iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                // Clearing costs nothing on a tiled card, and saves loading what is about to be covered.
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })
        })
        .collect();
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        ..Default::default()
    });
    if let Some(([x, y, w, h], _)) = at {
        pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
        pass.set_scissor_rect(x, y, w, h);
    }
    pass.set_pipeline(pipeline);
    for (i, g) in (0..).zip(groups) {
        pass.set_bind_group(i, *g, &[]);
    }
    pass.draw(0..3, 0..1);
}
