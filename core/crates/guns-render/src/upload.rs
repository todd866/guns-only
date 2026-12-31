//! Pictures of models, from memory to the graphics card.

use crate::gpu::Gpu;
use guns_models::packed::{BLOCK, BLOCK_BYTES};
use guns_models::textures::Size;
use guns_models::{ModelError, fault, flat, packed};

/// Put a picture and its smaller copies on the graphics card.
pub fn picture(gpu: &Gpu, label: &str, levels: &[Size<'_>], format: wgpu::TextureFormat) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: levels[0].0, height: levels[0].1, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let stride = format.block_copy_size(None).expect("uncompressed picture format");
    for (level, (width, height, texels)) in levels.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..texture.as_image_copy() },
            texels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * stride), rows_per_image: None },
            wgpu::Extent3d { width: *width, height: *height, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&Default::default())
}

/// Put it on the graphics card, leaving out its `skip` largest sizes.
pub fn flat(gpu: &Gpu, label: &str, file: &[u8], format: wgpu::TextureFormat, skip: usize) -> Result<wgpu::TextureView, ModelError> {
    let levels = flat::read(file)?;
    Ok(picture(gpu, label, &levels[skip.min(levels.len() - 1)..], format))
}

/// Put a packed picture on the graphics card, leaving out its `skip` largest sizes.
pub fn packed(gpu: &Gpu, label: &str, file: &[u8], in_color: bool, skip: usize) -> Result<wgpu::TextureView, ModelError> {
    if !gpu.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC) {
        return fault("this machine cannot read packed pictures; give it the PNG files");
    }
    let levels = packed::read(file)?;
    let levels = &levels[skip.min(levels.len() - 1)..];
    let (width, height) = (levels[0].width, levels[0].height);
    if width % BLOCK != 0 || height % BLOCK != 0 {
        return fault("a packed picture whose sides are not a multiple of four");
    }
    let channel = if in_color { wgpu::AstcChannel::UnormSrgb } else { wgpu::AstcChannel::Unorm };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Astc { block: wgpu::AstcBlock::B4x4, channel },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, l) in levels.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..texture.as_image_copy() },
            l.blocks,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(l.width.div_ceil(BLOCK) * BLOCK_BYTES as u32), rows_per_image: None },
            // The smallest sizes still take a whole block.
            wgpu::Extent3d { width: l.width.next_multiple_of(BLOCK), height: l.height.next_multiple_of(BLOCK), depth_or_array_layers: 1 },
        );
    }
    Ok(texture.create_view(&Default::default()))
}
