//! Draw into memory instead of onto a display.

use guns_render::{CloudField, Gpu, GpuError, Quality, Renderer, Scene, Weather, wgpu};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Stage {
    renderer: Renderer,
    target: guns_render::Target,
    buffer: wgpu::Buffer,
    size: (u32, u32),
    row: u32,
}

impl Stage {
    pub fn open(size: (u32, u32), quality: Quality) -> Stage {
        Stage::try_open(size, quality).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        })
    }

    pub fn try_open(size: (u32, u32), quality: Quality) -> Result<Stage, GpuError> {
        let gpu = pollster::block_on(Gpu::open(&wgpu::Instance::default(), None, quality))?;
        let target = gpu.target("picture", size, FORMAT, 1);
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let row = (size.0 * 4).div_ceil(align) * align;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: row as u64 * size.1 as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Stage { renderer: Renderer::new(gpu, FORMAT, size), target, buffer, size, row })
    }

    /// Grow the clouds of a scene to come. Without this the sky has only cirrus.
    pub fn clouds(&mut self, weather: &Weather) {
        let field = CloudField::grow(weather, self.renderer.cloud_grid());
        self.renderer.give_clouds(&field);
    }

    pub fn device_name(&self) -> String {
        self.renderer.gpu.adapter.get_info().name
    }

    /// Draw without looking at the result, for frames that only lead up to a picture.
    pub fn draw(&mut self, scene: &Scene<'_>) {
        self.renderer.draw(scene, &self.target.view);
        self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
    }

    /// Tightly packed RGBA, top row first.
    pub fn picture(&mut self, scene: &Scene<'_>) -> Vec<u8> {
        self.renderer.draw(scene, &self.target.view);
        let gpu = &self.renderer.gpu;
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.target.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.row), rows_per_image: None },
            },
            self.target.texture.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        let slice = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("the picture should be readable"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
        let mapped = slice.get_mapped_range().expect("mapped");
        let line = self.size.0 as usize * 4;
        let out = mapped.chunks(self.row as usize).flat_map(|r| &r[..line]).copied().collect();
        drop(mapped);
        self.buffer.unmap();
        out
    }
}

pub fn save_png(path: &str, size: (u32, u32), rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("the picture file should be writable");
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(rgba)).expect("the picture should encode");
}
