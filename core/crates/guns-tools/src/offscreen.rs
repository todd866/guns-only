//! Draw into memory instead of onto a display.

use crate::picture::Picture;
use guns_app::Assets;
use guns_render::guns_world::Ground;
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::land::{Land, LandError, LandFiles};
use guns_render::models::ModelError;
use guns_render::{Gpu, Overlay, OverlayPass, Quality, Renderer, Scene, wgpu};
use std::sync::Arc;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Stage {
    renderer: Renderer,
    overlay: OverlayPass,
    target: guns_render::Target,
    buffer: wgpu::Buffer,
    size: (u32, u32),
    row: u32,
}

impl Stage {
    pub fn open(size: (u32, u32), quality: Quality) -> Stage {
        let instance = wgpu::Instance::default();
        let gpu = pollster::block_on(Gpu::open(&instance, None, quality)).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        });
        let target = gpu.target("picture", size, FORMAT, 1);
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let row = (size.0 * 4).div_ceil(align) * align;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: row as u64 * size.1 as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let overlay = OverlayPass::new(&gpu, FORMAT);
        Stage { renderer: Renderer::new(gpu, FORMAT, size), overlay, target, buffer, size, row }
    }

    pub fn device_name(&self) -> String {
        self.renderer.gpu.adapter.get_info().name
    }

    pub fn load(&mut self, files: &AircraftFiles<'_>) -> Result<(), ModelError> {
        self.renderer.jets.load(&self.renderer.gpu, files)
    }

    pub fn load_cockpit(&mut self, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        self.renderer.jets.load_cockpit(&self.renderer.gpu, files)
    }

    /// Everything the apps load. Returns the ground.
    pub fn load_all(&mut self, assets: &Assets) -> Result<Arc<Ground>, String> {
        assets.load(&mut self.renderer)
    }

    /// Where the pilot's eye is, in body axes, once the jet is loaded.
    pub fn eye(&self, kind: guns_core::JetKind) -> Option<guns_core::V3> {
        self.renderer.jets.eye(kind)
    }

    /// Put a picture on the cockpit displays.
    pub fn show_on_displays(&mut self, picture: &Picture) {
        let gpu = &self.renderer.gpu;
        let size = wgpu::Extent3d { width: picture.size.0, height: picture.size.1, depth_or_array_layers: 1 };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("displays"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(picture.size.0 * 4), rows_per_image: None };
        gpu.queue.write_texture(texture.as_image_copy(), &picture.rgba, layout, size);
        self.renderer.jets.show_on_displays(gpu, &texture.create_view(&Default::default()));
    }

    /// Bring in the landscape. Without it there is only sky.
    pub fn load_land(&mut self, files: &LandFiles<'_>) -> Result<(), LandError> {
        self.renderer.land.load(&self.renderer.gpu, files)
    }

    pub fn land(&mut self) -> &mut Land {
        &mut self.renderer.land
    }

    /// Draw without looking at the result, for timing and for frames that only lead up to a picture.
    pub fn draw(&mut self, scene: &Scene<'_>) {
        self.renderer.draw(scene, &self.target.view);
        self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
    }

    pub fn picture(&mut self, scene: &Scene<'_>) -> Picture {
        self.picture_under(scene, &Overlay::new(self.size))
    }

    /// The scene with the instruments over it.
    pub fn picture_under(&mut self, scene: &Scene<'_>, overlay: &Overlay) -> Picture {
        self.renderer.draw(scene, &self.target.view);
        self.overlay.draw(&self.renderer.gpu, overlay, self.size, &self.target.view);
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
        let rgba = mapped.chunks(self.row as usize).flat_map(|r| &r[..line]).copied().collect();
        drop(mapped);
        self.buffer.unmap();
        Picture { size: self.size, rgba }
    }
}

pub fn save_png(path: &str, size: (u32, u32), rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("the picture file should be writable");
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(rgba)).expect("the picture should encode");
}
