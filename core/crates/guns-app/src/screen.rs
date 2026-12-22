//! A display to draw on: a layer in a native window, or a canvas in a page.

use crate::app::{App, Feedback};
use crate::assets::Assets;
use crate::timing::Cost;
use guns_core::DeviceInput;
use guns_render::guns_world::Ground;
use guns_render::{Gpu, GpuError, OverlayPass, Quality, Renderer, wgpu};
use std::sync::Arc;
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Shown,
    /// The display had nothing to draw on this time; try again at the next.
    Skipped,
    /// The graphics card is gone.
    Lost,
}

pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    overlay: OverlayPass,
    last: Option<f64>,
    shown: u64,
}

impl Screen {
    pub async fn open(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
        quality: Quality,
    ) -> Result<Screen, GpuError> {
        let gpu = Gpu::open(instance, Some(&surface), quality).await?;
        gpu.device.on_uncaptured_error(std::sync::Arc::new(|e| log::error!("graphics: {e}")));
        let able = surface.get_capabilities(&gpu.adapter);
        // The finished picture is written as linear light and stored as sRGB. A browser's canvas cannot
        // store sRGB itself, so there the texture is seen through a view that can.
        let stored = *able.formats.first().ok_or_else(|| GpuError::NoDevice("the display accepts no format".into()))?;
        let stored = able.formats.iter().copied().find(|f| f.remove_srgb_suffix() != *f).unwrap_or(stored);
        let seen = stored.add_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: stored,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: if seen == stored { Vec::new() } else { vec![seen] },
        };
        surface.configure(&gpu.device, &config);
        log::info!("graphics: {}, {} x {}, {stored:?}", gpu.adapter.get_info().name, config.width, config.height);
        let overlay = OverlayPass::new(&gpu, seen);
        let renderer = Renderer::new(gpu, seen, (config.width, config.height));
        Ok(Screen { surface, config, renderer, overlay, last: None, shown: 0 })
    }

    /// Bring in the world, the jet and the cockpit. Returns the ground.
    pub fn load(&mut self, assets: &Assets) -> Result<Arc<Ground>, String> {
        let start = Instant::now();
        let ground = assets.load(&mut self.renderer)?;
        log::info!("loaded in {:.0} ms", milliseconds(start));
        Ok(ground)
    }

    pub fn machine(&self) -> String {
        self.renderer.gpu.adapter.get_info().name
    }

    /// One picture: move the game on to the moment it will be seen, and draw that.
    pub fn show(&mut self, app: &mut App, shown_at: f64, size: (u32, u32), input: &DeviceInput) -> (Outcome, Feedback) {
        let start = Instant::now();
        let feedback = app.advance(shown_at, input);
        let think = milliseconds(start);
        if app.take_cut() {
            self.renderer.cut();
        }
        let (outcome, wait, draw) = self.draw(app, size);
        if outcome == Outcome::Shown {
            let gap = self.last.map_or(0.0, |last| shown_at - last);
            app.count(gap, Cost { think, draw, wait });
        }
        self.last = Some(shown_at);
        (outcome, feedback)
    }

    /// Draw the game as it stands. Returns the milliseconds spent waiting and drawing too.
    fn draw(&mut self, app: &App, size: (u32, u32)) -> (Outcome, f32, f32) {
        self.resize(size);
        let start = Instant::now();
        let picture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.renderer.gpu.device, &self.config);
                return (Outcome::Skipped, 0.0, 0.0);
            }
            wgpu::CurrentSurfaceTexture::Lost => return (Outcome::Lost, 0.0, 0.0),
            other => {
                log::warn!("nothing to draw on: {other:?}");
                return (Outcome::Skipped, 0.0, 0.0);
            }
        };
        let wait = milliseconds(start);
        let start = Instant::now();
        let format = self.config.view_formats.first().copied();
        let view = picture.texture.create_view(&wgpu::TextureViewDescriptor { format, ..Default::default() });
        let display = (self.config.width, self.config.height);
        self.renderer.draw(&app.scene(), &view);
        self.overlay.draw(&self.renderer.gpu, &app.overlay(display), display, &view);
        self.renderer.gpu.queue.present(picture);
        let draw = milliseconds(start);
        if self.shown == 0 {
            log::info!("first picture shown");
        }
        self.shown += 1;
        (Outcome::Shown, wait, draw)
    }

    /// The same picture again, for the moment the app leaves the screen.
    pub fn redraw(&mut self, app: &App) {
        self.draw(app, (self.config.width, self.config.height));
    }

    fn resize(&mut self, size: (u32, u32)) {
        if size != (self.config.width, self.config.height) && size.0 > 0 && size.1 > 0 {
            log::info!("the display is now {} x {}", size.0, size.1);
            (self.config.width, self.config.height) = size;
            self.surface.configure(&self.renderer.gpu.device, &self.config);
            self.renderer.resize(size);
        }
    }

    /// Wait until the graphics card has nothing left to do. An app that draws while it is off the
    /// screen is stopped by the system.
    pub fn finish(&self) {
        if let Err(e) = self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::warn!("the graphics card did not finish: {e}");
        }
    }
}

fn milliseconds(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1e3
}
