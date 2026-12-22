//! The two pictures wrapped round each aircraft, and their smaller copies.
//!
//! `NAME_color.png` holds base colour and, in alpha, roughness. `NAME_detail.png` holds the normal
//! map's x and y, ambient occlusion, and how metallic the surface is. Either may be a WebP instead.

use super::glb::{ModelError, fault};
use crate::gpu::Gpu;

/// Eight-bit RGBA, top row first.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub texels: Vec<[u8; 4]>,
}

impl Picture {
    pub fn read(bytes: &[u8]) -> Result<Picture, ModelError> {
        if bytes.starts_with(b"RIFF") {
            return Picture::read_webp(bytes);
        }
        let bad = |e: png::DecodingError| ModelError(format!("bad picture: {e}"));
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().map_err(bad)?;
        let Some(size) = reader.output_buffer_size() else { return fault("a picture too large to read") };
        let mut data = vec![0; size];
        let info = reader.next_frame(&mut data).map_err(bad)?;
        if info.color_type != png::ColorType::Rgba {
            return fault("a model texture should have colour and alpha");
        }
        Ok(Picture { width: info.width, height: info.height, texels: bytemuck::cast_slice(&data[..info.buffer_size()]).to_vec() })
    }

    fn read_webp(bytes: &[u8]) -> Result<Picture, ModelError> {
        let bad = |e: image_webp::DecodingError| ModelError(format!("bad picture: {e}"));
        let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(bad)?;
        let (width, height) = decoder.dimensions();
        let Some(size) = decoder.output_buffer_size() else { return fault("a picture too large to read") };
        let mut data = vec![0; size];
        decoder.read_image(&mut data).map_err(bad)?;
        // One whose alpha is full everywhere is stored without it.
        let texels = if decoder.has_alpha() { bytemuck::cast_slice(&data).to_vec() } else { data.as_chunks::<3>().0.iter().map(|&[r, g, b]| [r, g, b, 255]).collect() };
        Ok(Picture { width, height, texels })
    }
}

/// Every halving of a detail picture, largest first.
pub fn shrink_detail(detail: Picture) -> Vec<Picture> {
    let mut levels = vec![detail];
    while let Some(d) = levels.last().filter(|p| p.width > 1 && p.height > 1) {
        let next = halve(d, |four| {
            let [nx, ny, nz] = mean_normal(d, four);
            let length = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-3);
            let plain = |k: usize| byte(mean(four, |i| d.texels[i][k] as f32) / 255.0);
            [byte(nx / length * 0.5 + 0.5), byte(ny / length * 0.5 + 0.5), plain(2), plain(3)]
        });
        levels.push(next);
    }
    levels
}

/// Every halving of a colour picture, to go with the levels of its detail picture.
///
/// Shrinking a normal map averages its bumps away, and a surface that was dull because it was bumpy
/// would turn into a sparkling mirror in the distance. So whatever bumpiness each halving loses is
/// added to the roughness instead (Toksvig, "Mipmapping Normal Maps").
pub fn shrink_color(color: Picture, detail: &[Picture]) -> Result<Vec<Picture>, ModelError> {
    if detail.is_empty() {
        return fault("a PNG colour picture needs a PNG detail picture");
    }
    if (color.width, color.height) != (detail[0].width, detail[0].height) || !color.width.is_power_of_two() || !color.height.is_power_of_two() {
        return fault("the colour and detail pictures should be the same size, with sides a power of two");
    }
    let tone = Tone::new();
    // Roughness to the fourth is the spread of the surface's slopes, and spreads simply add.
    let mut spread: Vec<f32> = color.texels.iter().map(|t| (t[3] as f32 / 255.0).powi(4)).collect();
    let mut levels = vec![color];
    for d in &detail[..detail.len() - 1] {
        let c = &levels[levels.len() - 1];
        let mut coarse = Vec::with_capacity(spread.len() / 4);
        let next = halve(c, |four| {
            let light = [0, 1, 2].map(|k| tone.encode(mean(four, |i| tone.light[c.texels[i][k] as usize])));
            let [nx, ny, nz] = mean_normal(d, four);
            let lost = 2.0 * (1.0 - (nx * nx + ny * ny + nz * nz).sqrt());
            let rough = (mean(four, |i| spread[i]) + lost).min(1.0);
            coarse.push(rough);
            [light[0], light[1], light[2], byte(rough.sqrt().sqrt())]
        });
        levels.push(next);
        spread = coarse;
    }
    Ok(levels)
}

/// A picture half the size, each texel made from the four it covers.
fn halve(p: &Picture, mut texel: impl FnMut([usize; 4]) -> [u8; 4]) -> Picture {
    let (width, height, row) = (p.width / 2, p.height / 2, p.width as usize);
    let mut texels = Vec::with_capacity((width * height) as usize);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let at = 2 * y * row + 2 * x;
            texels.push(texel([at, at + 1, at + row, at + row + 1]));
        }
    }
    Picture { width, height, texels }
}

fn mean(four: [usize; 4], f: impl Fn(usize) -> f32) -> f32 {
    four.iter().map(|&i| f(i)).sum::<f32>() * 0.25
}

fn mean_normal(p: &Picture, four: [usize; 4]) -> [f32; 3] {
    let n = four.map(|i| normal(p.texels[i]));
    [0, 1, 2].map(|k| (n[0][k] + n[1][k] + n[2][k] + n[3][k]) * 0.25)
}

/// Width, height and texels of one size of a picture.
pub type Size<'a> = (u32, u32, &'a [u8]);

/// Each size of a picture, leaving out the first `skip`.
pub fn sizes(levels: &[Picture], skip: usize) -> Vec<Size<'_>> {
    levels[skip.min(levels.len() - 1)..].iter().map(|p| (p.width, p.height, bytemuck::cast_slice(&p.texels))).collect()
}

/// Put a picture and its smaller copies on the graphics card.
pub fn upload(gpu: &Gpu, label: &str, levels: &[Size<'_>], format: wgpu::TextureFormat) -> wgpu::TextureView {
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
    for (level, (width, height, texels)) in levels.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..texture.as_image_copy() },
            texels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            wgpu::Extent3d { width: *width, height: *height, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&Default::default())
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn normal(t: [u8; 4]) -> [f32; 3] {
    let [x, y] = [t[0], t[1]].map(|v| (v as f32 - 127.5) / 127.5);
    [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
}

/// Display colour to light and back, by table.
struct Tone {
    light: [f32; 256],
    code: Vec<u8>,
}

impl Tone {
    fn new() -> Tone {
        let light = core::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        let code = (0..=4095)
            .map(|i| {
                // Indexed by the square root of light, which spreads the steps evenly to the eye.
                let l = (i as f32 / 4095.0).powi(2);
                byte(if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 })
            })
            .collect();
        Tone { light, code }
    }
    fn encode(&self, light: f32) -> u8 {
        self.code[(light.max(0.0).sqrt() * 4095.0 + 0.5) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(n: u32, texel: [u8; 4]) -> Picture {
        Picture { width: n, height: n, texels: vec![texel; (n * n) as usize] }
    }

    #[test]
    fn a_plain_surface_stays_the_same_when_shrunk() {
        let detail = shrink_detail(flat(8, [128, 127, 200, 40]));
        let color = shrink_color(flat(8, [120, 60, 200, 102]), &detail).unwrap();
        assert_eq!((color.len(), detail.len()), (4, 4));
        for (c, d) in color.iter().zip(&detail) {
            let (c, d) = (c.texels[0], d.texels[0]);
            assert!(c.iter().zip([120, 60, 200, 102]).all(|(a, b)| a.abs_diff(b) <= 1), "{c:?}");
            assert!(d.iter().zip([128, 127, 200, 40]).all(|(a, b)| a.abs_diff(b) <= 1), "{d:?}");
        }
    }

    #[test]
    fn bumps_lost_in_the_distance_become_roughness() {
        let mut bumpy = flat(8, [0, 0, 255, 0]);
        for (i, t) in bumpy.texels.iter_mut().enumerate() {
            *t = if (i + i / 8) % 2 == 0 { [170, 128, 255, 0] } else { [85, 128, 255, 0] };
        }
        let detail = shrink_detail(bumpy);
        let color = shrink_color(flat(8, [128, 128, 128, 77]), &detail).unwrap();
        let (near, far) = (color[0].texels[0][3], color[1].texels[0][3]);
        assert!(far > near + 40, "roughness went from {near} to {far}");
        // The slopes themselves cancel out.
        assert!(detail[1].texels[0][0].abs_diff(128) <= 1);
    }

    #[test]
    fn light_is_averaged_not_display_colour() {
        let mut check = flat(2, [0, 0, 0, 128]);
        check.texels[0] = [255, 255, 255, 128];
        check.texels[3] = [255, 255, 255, 128];
        let color = shrink_color(check, &shrink_detail(flat(2, [128, 128, 255, 0]))).unwrap();
        // Half the light of white is display value 188, not 128.
        assert!(color[1].texels[0][0].abs_diff(188) <= 1);
    }
}
