//! Model textures already packed for the graphics card.
//!
//! `guns bake` makes these from the PNG files: every size of the picture, largest first, each an
//! ordinary .astc image of 4 by 4 blocks, one after another. They take a quarter of the memory and
//! of the traffic to it, and load without being unpacked. Every Apple device of ours reads them. A
//! browser on a machine that cannot is given the PNG files instead.

use super::glb::{ModelError, fault};
use crate::gpu::Gpu;

/// Texels along each side of a block, and the bytes it takes.
pub const BLOCK: u32 = 4;
const BLOCK_BYTES: usize = 16;
const MAGIC: [u8; 4] = [0x13, 0xAB, 0xA1, 0x5C];
const HEADER: usize = 16;

/// One size of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level<'a> {
    pub width: u32,
    pub height: u32,
    pub blocks: &'a [u8],
}

pub fn is_packed(file: &[u8]) -> bool {
    file.starts_with(&MAGIC)
}

/// Bytes of blocks that a picture of this size takes.
pub fn size_of_blocks(width: u32, height: u32) -> usize {
    width.div_ceil(BLOCK) as usize * height.div_ceil(BLOCK) as usize * BLOCK_BYTES
}

pub fn write(levels: &[Level<'_>]) -> Vec<u8> {
    let mut file = Vec::new();
    for level in levels {
        let three = |n: u32| n.to_le_bytes().into_iter().take(3);
        file.extend(MAGIC);
        file.extend([BLOCK as u8, BLOCK as u8, 1]);
        file.extend(three(level.width).chain(three(level.height)).chain(three(1)));
        file.extend(level.blocks);
    }
    file
}

pub fn read(file: &[u8]) -> Result<Vec<Level<'_>>, ModelError> {
    let (mut levels, mut rest) = (Vec::<Level<'_>>::new(), file);
    while !rest.is_empty() {
        let Some((head, body)) = rest.split_at_checked(HEADER) else { return fault("a packed picture that ends early") };
        if !is_packed(head) || head[4..7] != [BLOCK as u8, BLOCK as u8, 1] {
            return fault("a packed picture of some other kind");
        }
        let three = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], 0]);
        let (width, height) = (three(7), three(10));
        if levels.last().is_some_and(|l| (width, height) != ((l.width / 2).max(1), (l.height / 2).max(1))) {
            return fault("a packed picture whose sizes do not halve");
        }
        let Some((blocks, after)) = body.split_at_checked(size_of_blocks(width, height)) else { return fault("a packed picture that ends early") };
        levels.push(Level { width, height, blocks });
        rest = after;
    }
    Ok(levels)
}

/// Put a packed picture on the graphics card, leaving out its `skip` largest sizes.
pub fn upload(gpu: &Gpu, label: &str, file: &[u8], in_color: bool, skip: usize) -> Result<wgpu::TextureView, ModelError> {
    if !gpu.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC) {
        return fault("this machine cannot read packed pictures; give it the PNG files");
    }
    let levels = read(file)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_can_be_read_back() {
        let blocks: Vec<u8> = (0..64).collect();
        let levels = [(8, 8, 64), (4, 4, 16), (2, 2, 16), (1, 1, 16)].map(|(width, height, n)| Level { width, height, blocks: &blocks[..n] });
        let file = write(&levels);
        assert!(is_packed(&file));
        assert_eq!(read(&file).unwrap(), levels);
        assert!(read(&file[..file.len() - 1]).is_err());
        assert!(read(&file[..file.len() - 20]).is_err());
    }

    #[test]
    fn sizes_that_do_not_halve_are_refused() {
        let blocks = [0; 64];
        let file = write(&[Level { width: 8, height: 8, blocks: &blocks }, Level { width: 8, height: 8, blocks: &blocks }]);
        assert!(read(&file).is_err());
    }
}
