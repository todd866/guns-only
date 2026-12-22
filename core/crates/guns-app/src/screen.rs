//! A display to draw on: a layer in a native window, or a canvas in a page.

use crate::app::{App, Exposing, Feedback, sky, weather};
use crate::assets::Assets;
use crate::camera::as_wide;
use crate::mission::camera_work::EXPOSURES;
use crate::pace::Pace;
use crate::timing::Cost;
use guns_core::{DeviceInput, Frame};
use guns_metalfx::Scaler;
use guns_render::darkroom::{Copying, Print, kept};
use guns_render::guns_world::{Ground, Map};
use guns_render::land::Laid;
use guns_render::land::arrive::{Arrival, Prepared};
use guns_render::{CloudField, Darkroom, Gpu, GpuError, OverlayPass, Quality, Renderer, Scene, Seat, wgpu};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Shown,
    /// The display had nothing to draw on this time; try again at the next.
    Skipped,
    /// The graphics card is gone.
    Lost,
}

/// A photograph being made, one exposure to a picture on the display.
#[derive(Default)]
struct Developing {
    /// Made when the first photograph is.
    room: Option<Darkroom>,
    of: Option<Exposing>,
    /// Pictures still to be drawn before the light and the clouds have settled for a new camera.
    settling: u32,
    /// The player wants to keep this one.
    wanted: bool,
    copying: Option<Copying>,
}

/// Pictures drawn after a jump of the camera before one is worth keeping.
const SETTLE: u32 = 6;

pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    scaler: Scaler,
    overlay: OverlayPass,
    developing: Developing,
    /// A finished picture as a PNG file, for the shell to put somewhere.
    saved: Option<Vec<u8>>,
    last: Option<f64>,
    pace: Pace,
    /// Share of the display's size that the scene was first drawn at.
    first_scale: f32,
    /// The graphics card has stopped, and nothing drawn is seen any more.
    gone: Arc<AtomicBool>,
    shown: u64,
    journey: Option<Journey>,
}

/// Another country being worked out, on a thread that no picture waits for.
struct Journey {
    to: &'static Map,
    ready: std::thread::JoinHandle<Result<Country, String>>,
}

struct Country {
    assets: Assets,
    prepared: Prepared,
    laid: Option<Laid>,
    clouds: CloudField,
}

impl Screen {
    /// `metalfx` enlarges the scene with MetalFX where there is one, in place of our own way.
    pub async fn open(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
        quality: Quality,
        metalfx: bool,
    ) -> Result<Screen, GpuError> {
        let mut gpu = Gpu::open(instance, Some(&surface), quality).await?;
        gpu.device.on_uncaptured_error(std::sync::Arc::new(|e| log::error!("graphics: {e}")));
        let gone = Arc::new(AtomicBool::new(false));
        let tell = gone.clone();
        gpu.device.set_device_lost_callback(move |why, words| {
            // Closing the game ends the device too, and is no surprise.
            if why != wgpu::DeviceLostReason::Destroyed {
                log::error!("the graphics card stopped: {words}");
                tell.store(true, Ordering::Relaxed);
            }
        });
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
        if metalfx && guns_metalfx::supported(&gpu) {
            gpu.expect_scaler();
            log::info!("enlarging with MetalFX");
        }
        log::info!("graphics: {}, {} x {}, {stored:?}", gpu.adapter.get_info().name, config.width, config.height);
        let overlay = OverlayPass::new(&gpu, seen);
        let renderer = Renderer::new(gpu, seen, (config.width, config.height));
        Ok(Screen {
            surface,
            config,
            renderer,
            scaler: Scaler::default(),
            overlay,
            developing: Developing::default(),
            saved: None,
            last: None,
            pace: Pace::default(),
            first_scale: quality.scale,
            gone,
            shown: 0,
            journey: None,
        })
    }

    /// Bring in the world, the jet, the cockpit and the clouds. Returns the ground.
    pub fn load(&mut self, assets: &Assets) -> Result<Arc<Ground>, String> {
        let start = Instant::now();
        // The clouds take as long to grow as everything else does to load, and need nothing from it.
        let grid = self.renderer.cloud_grid();
        let weather = weather(assets.map);
        let growing = std::thread::spawn(move || CloudField::grow(&weather, grid));
        let ground = assets.load(&mut self.renderer)?;
        self.renderer.give_clouds(&growing.join().map_err(|_| "the clouds did not grow")?);
        log::info!("loaded in {:.0} ms", milliseconds(start));
        Ok(ground)
    }

    /// Take the player to the country a mission is waiting for, if it is waiting for one. Call before each
    /// picture. A shell whose files are not in a folder has its own way.
    pub fn travel(&mut self, app: &mut App, folder: &std::path::Path) -> Result<(), String> {
        let Some(map) = app.bound_for() else {
            // He has changed his mind.
            self.journey = None;
            return Ok(());
        };
        if self.journey.as_ref().is_none_or(|j| j.to != map) {
            let (folder, grid) = (folder.to_path_buf(), self.renderer.cloud_grid());
            let ready = std::thread::spawn(move || {
                let growing = std::thread::spawn(move || CloudField::grow(&weather(map), grid));
                let assets = Assets::read_land(&folder, map)?;
                let failed = |e: guns_render::land::LandError| e.to_string();
                let prepared = Prepared::new(&assets.world, sky(map).light().sun).map_err(failed)?;
                let laid = assets.built.as_ref().map(|[r, t]| prepared.lay([r, t])).transpose().map_err(failed)?;
                let clouds = growing.join().map_err(|_| "the clouds did not grow")?;
                Ok(Country { assets, prepared, laid, clouds })
            });
            self.journey = Some(Journey { to: map, ready });
        }
        // Change over behind the veil.
        if !self.journey.as_ref().is_some_and(|j| j.ready.is_finished()) || !app.veil() {
            return Ok(());
        }
        let Some(journey) = self.journey.take() else { return Ok(()) };
        let arrived = journey.ready.join().map_err(|_| "it could not be worked out".to_string()).and_then(|c| c).and_then(|c| self.arrive(c));
        match arrived {
            Ok(ground) => {
                app.land_arrives(Box::new(ground));
                app.bring_to_life(&self.renderer.land);
                Ok(())
            }
            Err(why) => {
                app.stay();
                Err(why)
            }
        }
    }

    fn arrive(&mut self, c: Country) -> Result<Arc<Ground>, String> {
        let r = &mut self.renderer;
        let built = c.assets.built.as_ref().map(|[r, t]| [&r[..], &t[..]]).zip(c.laid);
        r.land.settle(&r.gpu, Arrival::whole(&r.gpu, c.prepared), c.assets.scenery(), built).map_err(|e| e.to_string())?;
        r.give_clouds(&c.clouds);
        r.land.ground().cloned().ok_or_else(|| "the land has no ground".into())
    }

    /// Draw every kind of picture once where nobody sees it. The first use of anything costs the graphics
    /// card far more than the second: better now than in the first seconds of a flight.
    pub fn rehearse(&mut self, app: &mut App) {
        let start = Instant::now();
        let display = (self.config.width, self.config.height);
        let format = self.config.view_formats.first().copied().unwrap_or(self.config.format);
        let aside = self.renderer.gpu.target("rehearsal", display, format, 1);
        app.show_life(display, &mut self.renderer);
        for scene in app.rehearsal() {
            guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &scene, &aside.view);
        }
        self.overlay.draw(&self.renderer.gpu, &app.overlay(display), display, &aside.view);
        self.renderer.cut();
        self.finish();
        log::info!("rehearsed in {:.0} ms", milliseconds(start));
    }

    /// For a shell that brings the world in piece by piece.
    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    pub fn machine(&self) -> String {
        self.renderer.gpu.adapter.get_info().name
    }

    /// One picture: move the game on to the moment it will be seen, and draw that.
    pub fn show(&mut self, app: &mut App, shown_at: f64, size: (u32, u32), input: &DeviceInput) -> (Outcome, Feedback) {
        let start = Instant::now();
        app.set_shape(size);
        let feedback = app.advance(shown_at, input);
        let think = milliseconds(start);
        if app.take_cut() {
            self.renderer.cut();
        }
        if let Err(e) = self.renderer.land.receive(app.company()) {
            log::error!("nobody came: {e}");
        }
        self.renderer.land.next = app.next_eye();
        self.renderer.trails.show(app.trails());
        self.save_picture(app);
        let (outcome, wait, draw) = self.draw(app, size);
        if outcome == Outcome::Shown {
            let gap = self.last.map_or(0.0, |last| shown_at - last);
            app.count(gap, Cost { think, draw, wait });
            if let Some(share) = self.pace.count(gap) {
                log::info!("to keep up the pace, the scene is now drawn at {:.0}% of its first size", share * 100.0);
                self.renderer.rescale(self.first_scale * share);
            }
        }
        self.last = Some(shown_at);
        (outcome, feedback)
    }

    /// Draw the game as it stands. Returns the milliseconds spent waiting and drawing too.
    fn draw(&mut self, app: &mut App, size: (u32, u32)) -> (Outcome, f32, f32) {
        if self.gone.load(Ordering::Relaxed) {
            return (Outcome::Lost, 0.0, 0.0);
        }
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
        match app.exposing(display) {
            Some(photo) => self.develop(app, &photo, &view),
            None => {
                self.developing.of = None;
                app.show_life(display, &mut self.renderer);
                guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &app.scene(), &view);
            }
        }
        self.overlay.draw(&self.renderer.gpu, &app.overlay(display), display, &view);
        self.renderer.gpu.queue.present(picture);
        let draw = milliseconds(start);
        if self.shown == 0 {
            log::info!("first picture shown");
        }
        self.shown += 1;
        (Outcome::Shown, wait, draw)
    }

    /// Add one exposure to the photograph and show what there is of it.
    fn develop(&mut self, app: &App, photo: &Exposing, view: &wgpu::TextureView) {
        let display = (self.config.width, self.config.height);
        let format = self.config.view_formats.first().copied().unwrap_or(self.config.format);
        let d = &mut self.developing;
        let room = d.room.get_or_insert_with(|| Darkroom::new(&self.renderer.gpu, format, display));
        room.resize(&self.renderer.gpu, format, display);
        // Moved to another place on the display it is still the same photograph.
        if d.of.as_ref().is_none_or(|of| of.snap != photo.snap) {
            room.clear();
            d.settling = SETTLE;
            self.renderer.cut();
        }
        d.of = Some(*photo);
        if room.taken() < EXPOSURES {
            develop_one(&mut self.renderer, &mut self.scaler, app, photo, room, &mut d.settling, display);
        }
        if room.taken() == 0 { room.show_film(&self.renderer.gpu, photo.at, view) } else { room.show(&self.renderer.gpu, photo.at, view) }
    }

    /// Carry a photograph the player wants out of the graphics card, a step with each picture.
    fn save_picture(&mut self, app: &mut App) {
        let d = &mut self.developing;
        d.wanted |= app.take_save();
        if d.wanted
            && d.copying.is_none()
            && let Some(room) = d.room.as_ref().filter(|r| r.taken() >= EXPOSURES)
        {
            d.wanted = false;
            d.copying = Some(room.copy(&self.renderer.gpu));
        }
        let Some(done) = d.copying.as_ref().and_then(|c| c.take(&self.renderer.gpu)) else { return };
        d.copying = None;
        match done.and_then(|print| png(&print)) {
            Ok(file) => self.saved = Some(file),
            Err(why) => {
                log::error!("a photograph was lost: {why}");
                app.picture_saved(false);
            }
        }
    }

    /// A photograph the player asked for, as a PNG file, once.
    pub fn take_saved(&mut self) -> Option<Vec<u8>> {
        self.saved.take()
    }

    /// The same picture again, for the moment the app leaves the screen.
    pub fn redraw(&mut self, app: &mut App) {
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
        // A page may not wait for the graphics card, and never has to: the browser sees to it.
        if cfg!(target_arch = "wasm32") {
            return;
        }
        if let Err(e) = self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::warn!("the graphics card did not finish: {e}");
        }
    }
}

fn milliseconds(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1e3
}

/// Draw one of the many instants that a photograph is made of, or while the light settles just one more
/// picture of its middle.
pub fn develop_one(renderer: &mut Renderer, scaler: &mut Scaler, app: &App, photo: &Exposing, room: &mut Darkroom, settling: &mut u32, size: (u32, u32)) {
    let (camera, jet, time) = photo.snap.exposure(photo.eye, room.taken(), kept(size));
    let camera = as_wide(camera, f64::from(size.0) / f64::from(size.1.max(1)));
    let frame = Frame { player: jet, ..Frame::default() };
    let scene = Scene { camera, seat: Seat::Outside, time, frame: &frame, ..app.scene() };
    guns_metalfx::draw(renderer, scaler, &scene, room.film());
    if *settling > 0 {
        *settling -= 1;
    } else {
        room.keep(&renderer.gpu);
    }
}

pub fn png((width, height, rgba): &Print) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, *width, *height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
    encoder.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(|e| e.to_string())?;
    Ok(file)
}
