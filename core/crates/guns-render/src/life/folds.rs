//! The folds of dust and smoke: a picture of heaped round billows that repeats without a seam. Red is
//! how far each stands out, green and blue which way it leans.

use crate::Gpu;

const SIDE: usize = 256;

fn mix(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// Round heaps, `cells` of them across the picture.
fn heaps(x: f32, y: f32, cells: i32, seed: u32) -> f32 {
    let (x, y) = (x * cells as f32, y * cells as f32);
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let mut nearest = 4.0f32;
    for (i, j) in (0..9).map(|k| (cx + k % 3 - 1, cy + k / 3 - 1)) {
        let h = mix(i.rem_euclid(cells), j.rem_euclid(cells), seed);
        let (dx, dy) = (i as f32 + (h & 0xffff) as f32 / 65535.0 - x, j as f32 + (h >> 16) as f32 / 65535.0 - y);
        nearest = nearest.min(dx * dx + dy * dy);
    }
    (1.0 - nearest * 0.95).max(0.0)
}

fn heights() -> Vec<f32> {
    let mut all: Vec<f32> = (0..SIDE * SIDE)
        .map(|k| {
            let (x, y) = ((k % SIDE) as f32 / SIDE as f32, (k / SIDE) as f32 / SIDE as f32);
            heaps(x, y, 5, 1) * 0.5 + heaps(x, y, 11, 2) * 0.28 + heaps(x, y, 23, 3) * 0.15 + heaps(x, y, 47, 4) * 0.07
        })
        .collect();
    let (low, high) = all.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    all.iter_mut().for_each(|v| *v = (*v - low) / (high - low));
    all
}

pub fn texture(gpu: &Gpu) -> wgpu::TextureView {
    let h = heights();
    let at = |x: usize, y: usize| h[(y % SIDE) * SIDE + x % SIDE];
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    let mut level: Vec<[u8; 4]> = (0..SIDE * SIDE)
        .map(|k| {
            let (x, y) = (k % SIDE, k / SIDE);
            let lean = |a: f32, b: f32| 0.5 + (a - b) * 6.0;
            [byte(at(x, y)), byte(lean(at(x + SIDE - 2, y), at(x + 2, y))), byte(lean(at(x, y + SIDE - 2), at(x, y + 2))), 255]
        })
        .collect();
    let sizes = SIDE.ilog2();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("folds"),
        size: wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 },
        mip_level_count: sizes,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut side = SIDE;
    for mip in 0..sizes {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: mip, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&level),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 4), rows_per_image: None },
            wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
        );
        let half = side / 2;
        level = (0..half * half)
            .map(|k| {
                let (x, y) = (k % half * 2, k / half * 2);
                core::array::from_fn(|c| {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(i, j)| level[(y + j) * side + x + i][c] as u32).sum();
                    ((sum + 2) / 4) as u8
                })
            })
            .collect();
        side = half;
    }
    texture.create_view(&Default::default())
}
