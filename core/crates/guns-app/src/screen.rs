//! A display to draw on: a layer in a native window, or a canvas in a page.

use crate::app::{App, Exposing, Feedback};
use crate::assets::Assets;
use crate::craft::{Craft, CraftAssets};
use crate::camera::as_wide;
use crate::mission::camera_work::EXPOSURES;
use crate::land::Terrain;
use crate::menu::Page;
use crate::pace::Pace;
use crate::timing::Cost;
use crate::when::weather_over;
use guns_core::math::smoothstep;
use guns_core::{Frame, Held};
use guns_metalfx::Scaler;
use guns_render::darkroom::{Copying, Dissolve, Print, kept};
use guns_render::{Camera, CloudField, Darkroom, Gpu, GpuError, Light, Overlay, OverlayPass, Quality, Renderer, Scene, Seat, Weather, wgpu};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Shown,
    /// The last picture still fits, or the display had nothing to draw on. Keep taking input.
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

/// Seconds that one picture takes to give way to another.
const DISSOLVE: f64 = 0.6;

/// The simulation is frozen on these pages. Compare the actual lettering and strokes so
/// a change of focus, a notice fading out or a controller arriving still wakes the display.
#[derive(PartialEq)]
struct Still {
    page: Page,
    size: (u32, u32),
    camera: Camera,
    light: Light,
    seat: Seat,
    weather: Weather,
    exposure: f32,
    time: f64,
    photo: Option<Exposing>,
    overlay: Overlay,
}

impl Still {
    fn picture(app: &App, size: (u32, u32), developing: &Developing) -> Option<Self> {
        let page = app.page();
        if !(matches!(page, Page::Paused | Page::Album) || app.stands_still())
            || app.panes() != 1 || app.in_hall() || app.in_resort() || app.in_space() || app.bound_for().is_some() {
            return None;
        }
        let photo = app.exposing(size);
        if photo.is_some() && (developing.of != photo || developing.room.as_ref().is_none_or(|r| r.taken() < EXPOSURES)) {
            return None;
        }
        let Scene { camera, light, seat, weather, exposure, time, .. } = app.scene();
        Some(Self { page, size, camera, light, seat, weather, exposure, time, photo, overlay: app.overlay(size) })
    }
}

pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    scaler: Scaler,
    overlay: OverlayPass,
    developing: Developing,
    /// The last picture of what is no longer there, and how much of it has gone: see [`Screen::hold`].
    held: Option<(Dissolve, f64)>,
    /// A finished picture as a PNG file, for the shell to put somewhere.
    saved: Option<Vec<u8>>,
    last: Option<f64>,
    pace: Pace,
    /// The pace of one picture while several share the display.
    alone: Option<Pace>,
    /// Share of the display's size that the scene was first drawn at.
    first_scale: f32,
    /// The graphics card has stopped, and nothing drawn is seen any more.
    gone: Arc<AtomicBool>,
    shown: u64,
    changed_at: Option<u64>,
    still: Option<Still>,
    /// Where the files are, if they are on a disk, for those that are read only when they are wanted.
    folder: Option<PathBuf>,
    reading: Vec<(Craft, JoinHandle<Result<CraftAssets, String>>)>,
    /// Files that have come, for aircraft that nobody has flown yet.
    waiting: Vec<(Craft, Result<CraftAssets, String>)>,
}

impl App {
    /// Shared by the native screen and moving offscreen controller checks.
    /// Still photographs keep the exact, synchronous terrain shadow path.
    pub fn prepare_live_frame(&self, renderer: &mut guns_render::Renderer) {
        renderer.land.next = self.next_eye();
        // Somebody is watching from here on.
        renderer.land.next_sun = self.next_sun();
        renderer.land.at_once = false;
        renderer.land.torch = self.torch();
        renderer.land.noise = self.noise();
        renderer.trails.show(self.trails());
    }
}

impl Screen {
    /// Remember heat before a second player joins and across view changes.
    pub fn thermal_pressure(&mut self, hot: bool) {
        let was = self.pace.share();
        self.pace.thermal_pressure(hot);
        if let Some(alone) = &mut self.alone {
            alone.thermal_pressure(hot);
        }
        if self.pace.share() != was {
            self.renderer.rescale(self.first_scale * self.pace.share());
        }
    }

    /// Keep both the solo and shared budgets in step with the display.
    pub fn display_period(&mut self, period: f64) {
        let was = self.pace.share();
        self.pace.display_period(period);
        if let Some(alone) = &mut self.alone {
            alone.display_period(period);
        }
        if self.pace.share() != was {
            self.renderer.rescale(self.first_scale * self.pace.share());
        }
    }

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
            held: None,
            saved: None,
            last: None,
            pace: Pace::default(),
            alone: None,
            first_scale: quality.scale,
            gone,
            shown: 0,
            changed_at: None,
            still: None,
            folder: None,
            reading: Vec::new(),
            waiting: Vec::new(),
        })
    }

    /// Bring in the world, the jet, the cockpit and the clouds. Returns the land.
    pub fn load(&mut self, assets: &Assets) -> Result<Terrain, String> {
        let start = Instant::now();
        // The clouds take as long to grow as everything else does to load, and need nothing from it.
        self.still = None;
        let grid = self.renderer.cloud_grid();
        let weather = weather_over(assets.world.map);
        let growing = std::thread::spawn(move || CloudField::grow(&weather, grid));
        let ground = assets.load(&mut self.renderer)?;
        self.renderer.give_clouds(&growing.join().map_err(|_| "the clouds did not grow")?);
        log::info!("loaded in {:.0} ms", milliseconds(start));
        Ok(ground)
    }

    /// The rest of the files are here too, and are read when the player asks for what they show.
    pub fn read_later(&mut self, folder: &Path) {
        self.folder = Some(folder.to_owned());
    }

    /// The files of an aircraft, read on another thread when they are asked for.
    fn fetch(&mut self, app: &mut App) {
        if let Some(folder) = self.folder.clone() {
            for of in [app.wants(), app.wants_cab()].into_iter().flatten() {
                let folder = folder.clone();
                self.reading.push((of, std::thread::spawn(move || CraftAssets::read(of, &folder)?.prepared())));
            }
        }
        if let Some(i) = self.reading.iter().position(|(_, r)| r.is_finished()) {
            let (of, reading) = self.reading.swap_remove(i);
            self.waiting.push((of, reading.join().unwrap_or_else(|_| Err("reading them failed".into()))));
        }
        if let Some(i) = self.waiting.iter().position(|(of, _)| app.waits_for(*of) || *of == Craft::Pickup) {
            let (of, files) = self.waiting.swap_remove(i);
            self.bring(app, of, files);
        }
    }

    /// The files have come, prepared, or could not be had. They wait until the player does: somebody who has gone
    /// back to the jet should not see it stop for a moment.
    pub fn give(&mut self, of: Craft, files: Result<CraftAssets, String>) {
        self.waiting.push((of, files));
    }

    /// Put an aircraft on the graphics card, draw it once where nobody sees it, and tell the game.
    fn bring(&mut self, app: &mut App, of: Craft, files: Result<CraftAssets, String>) {
        let start = Instant::now();
        self.still = None;
        let came = files.and_then(|f| f.load(&mut self.renderer));
        app.arrives(of, came.is_ok());
        match came {
            Ok(()) => {
                if of != Craft::Pickup {
                    self.renderer.sea.level = app.sea();
                    self.rehearse(app);
                }
                log::info!("the {of:?} is ready after {:.0} ms", milliseconds(start));
            }
            Err(why) => log::error!("no {of:?}: {why}"),
        }
        // The time this took says nothing about how long a picture takes.
        self.last = None;
    }

    /// Draw every kind of picture once where nobody sees it. The first use of anything costs the graphics
    /// card far more than the second: better now than in the first seconds of a flight.
    pub fn rehearse(&mut self, app: &mut App) {
        let start = Instant::now();
        let display = (self.config.width, self.config.height);
        let format = self.config.view_formats.first().copied().unwrap_or(self.config.format);
        let aside = self.renderer.gpu.target("rehearsal", display, format, 1);
        app.show_life(display, &mut self.renderer);
        if app.driving().is_some() {
            // Install the same clearings as the first live frame before
            // growing its woods. A late change invalidates the entire planting.
            if let Err(e) = self.renderer.land.receive(app.company()) {
                log::error!("could not prepare roadside scenery: {e}");
            }
            let base = app.conditions();
            self.renderer.prime_clouds(&base.weather, base.light().sun);
        }
        for scene in app.rehearsal() {
            guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &scene, &aside.view);
        }
        self.overlay.draw(&self.renderer.gpu, &app.overlay(display), display, &aside.view);
        if app.driving().is_some() { app.prepare_hatcher(); }
        self.renderer.cut();
        self.finish();
        log::info!("rehearsed in {:.0} ms", milliseconds(start));
    }

    /// Keep the picture as it is now, and let whatever comes next show through it little by little. Then change what
    /// there is to be seen.
    pub fn hold(&mut self, app: &mut App) {
        let display = (self.config.width, self.config.height);
        let format = self.config.view_formats.first().copied().unwrap_or(self.config.format);
        let held = Dissolve::new(&self.renderer.gpu, format, display);
        if app.exposing(display).is_none() && self.shown > 0 {
            guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &app.scene(), held.still());
            self.held = Some((held, 0.0));
        }
    }

    /// For a shell that brings the world in piece by piece.
    pub fn renderer(&mut self) -> &mut Renderer {
        // The browser installs clouds, aircraft and land piecemeal. Native map changes
        // set the camera cut flag, and the native shell borrows this on every tick.
        #[cfg(target_arch = "wasm32")]
        { self.still = None; }
        &mut self.renderer
    }

    pub fn machine(&self) -> String {
        self.renderer.gpu.adapter.get_info().name
    }

    /// One picture: move the game on to the moment it will be seen, and draw that.
    pub fn show(&mut self, app: &mut App, shown_at: f64, size: (u32, u32), held: &[Held]) -> (Outcome, Feedback) {
        self.fetch(app);
        let start = Instant::now();
        app.set_shape(size);
        let feedback = app.advance_all(shown_at, held);
        let think = milliseconds(start);
        if app.take_cut() {
            self.still = None;
            self.renderer.sea.level = app.sea();
            self.renderer.cut();
            // Behind the cut, and not in the first seconds of what follows it.
            if self.renderer.must_make_ready(&app.scene()) {
                self.rehearse(app);
                self.last = None;
            }
        }
        self.save_picture(app);
        if self.gone.load(Ordering::Relaxed) {
            return (Outcome::Lost, feedback);
        }
        let still = if self.held.is_none() && size.0 > 0 && size.1 > 0 {
            Still::picture(app, size, &self.developing)
        } else {
            None
        };
        if still.is_some() && self.still == still {
            self.last = None;
            self.pace.pause();
            return (Outcome::Skipped, feedback);
        }
        // A failed acquisition must retry, even if the page changes back before the next tick.
        self.still = None;
        if let Err(e) = self.renderer.land.receive(app.company()) {
            log::error!("nobody came: {e}");
        }
        app.prepare_live_frame(&mut self.renderer);
        let was = self.pace.share();
        let switching = (app.panes() > 1) != self.alone.is_some();
        let transition = switching.then(Instant::now);
        if switching {
            self.last = None;
            self.pace.pause();
            self.pace = match self.alone.take() {
                Some(alone) => alone,
                None => {
                    self.alone = Some(self.pace);
                    self.pace.for_more()
                }
            };
        }
        // A drive can start after the opening or after the second player leaves.
        if app.panes() == 1 && app.driving().is_some() {
            self.pace.start_drive(cfg!(target_os = "tvos"),size);
        }
        if self.alone.is_some() && size.0 > 0 && size.1 > 0 {
            self.pace.shared_display(cfg!(target_os = "tvos"), size, app.rally().is_some());
            if switching && app.driving().is_some() {
                self.pace.driver_joined();
            }
        }
        if self.pace.share() != was {
            let scale = self.first_scale * self.pace.share();
            if switching && size == (self.config.width,self.config.height) && size.0 >= 4 && size.1 >= 4 {
                self.renderer.rescale_for(scale,&guns_render::panes::cut(size,app.panes()));
            } else {
                self.renderer.rescale(scale);
            }
        }
        let setup = transition.map(milliseconds);
        let gap = self.last.map_or(0.0, |last| shown_at - last);
        let shade = self.renderer.land.hills.generation;
        let (outcome, wait, draw) = self.draw(app, size, gap, still.as_ref());
        if cfg!(target_os = "tvos") && shade != self.renderer.land.hills.generation {
            log::info!("hill shadows frame={} panes={} draw={draw:.2} wait={wait:.2} ms", self.shown, app.panes());
        }
        if let Some(ms) = setup {
            self.changed_at = Some(self.shown);
            log::info!("view change panes={} share={:.0} before_draw={ms:.2} wait={wait:.2} draw={draw:.2} ms {outcome:?}",
                app.panes(),self.pace.share()*100.);
        } else if let Some(first) = self.changed_at && outcome == Outcome::Shown {
            let since = self.shown - first;
            if gap*f64::from(self.pace.target()) >= 1.5 {
                log::info!("view change panes={} frame={since} gap={:.2} think={think:.2} wait={wait:.2} draw={draw:.2} ms",
                    app.panes(),gap*1000.);
            }
            if since >= 12 { self.changed_at = None; }
        }
        if outcome == Outcome::Shown {
            self.still = still;
            // A failed acquisition leaves the previous submitted timestamp
            // in place. Its missed interval belongs to the next picture.
            self.last = Some(shown_at);
            app.count(gap, Cost { think, draw, wait }, self.pace.target(), (self.pace.share()*100.).round() as u32);
            if let Some(share) = self.pace.count(gap) {
                log::info!("to keep up the pace, the scene is now drawn at {:.0}% of its first size", share * 100.0);
                self.renderer.rescale(self.first_scale * share);
            }
        }
        (outcome, feedback)
    }

    /// Draw the game as it stands. Returns the milliseconds spent waiting and drawing too.
    fn draw(&mut self, app: &mut App, size: (u32, u32), gap: f64, still: Option<&Still>) -> (Outcome, f32, f32) {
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
            Some(photo) => {
                self.renderer.split(&guns_render::panes::cut(display, 1));
                app.dress(&mut self.renderer);
                self.develop(app, &photo, &view);
            }
            None if app.panes() > 1 || app.in_hall() || app.in_resort() || app.in_space() => {
                self.developing.of = None;
                app.draw_panes(&mut self.renderer, display, &view);
            }
            None => {
                self.renderer.split(&guns_render::panes::cut(display, 1));
                self.developing.of = None;
                app.show_life(display, &mut self.renderer);
                guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &app.scene(), &view);
                if let Some((held, gone)) = &mut self.held {
                    held.over(&self.renderer.gpu, &view, 1.0 - smoothstep(*gone, 0.0, 1.0));
                    // The first pictures of something new may be late, and are not to be jumped over.
                    *gone += gap.clamp(0.0, 1.0 / 30.0) / DISSOLVE;
                }
                self.held.take_if(|(_, gone)| *gone >= 1.0);
            }
        }
        let fresh;
        let overlay = match still {
            Some(page) => &page.overlay,
            None => {
                fresh = app.overlay(display);
                &fresh
            }
        };
        self.overlay.draw(&self.renderer.gpu, overlay, display, &view);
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
        // The suspended interval is not a missed frame on the next active display.
        self.last = None;
        self.pace.pause();
        self.still = None;
        self.draw(app, (self.config.width, self.config.height), 0.0, None);
    }

    fn resize(&mut self, size: (u32, u32)) {
        if size != (self.config.width, self.config.height) && size.0 > 0 && size.1 > 0 {
            log::info!("the display is now {} x {}", size.0, size.1);
            (self.config.width, self.config.height) = size;
            self.held = None;
            self.surface.configure(&self.renderer.gpu.device, &self.config);
            self.renderer.split(&guns_render::panes::cut(size, 1));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Plain;
    use guns_core::{Device, DeviceInput, button};

    #[test]
    fn one_picture_for_a_minute_of_reading_and_a_new_one_on_the_press() {
        let mut app = App::new(Box::new(Plain), b"begun yes", false);
        app.fly_free();
        let size = (1366, 768);
        app.set_shape(size);
        let developing = Developing::default();
        let mut time = 5.0;
        let mut tick = |pressed| {
            time += 1.0 / 60.0;
            let input = DeviceInput { device: Device::Pad as u32, pads: 1, pressed, buttons: pressed, ..Default::default() };
            app.advance_all(time, &[Held { id: 1, model: 1, input }]);
            Still::picture(&app, size, &developing)
        };
        for _ in 0..30 {
            assert!(tick(0).is_none());
        }
        assert!(tick(button::MENU).is_some());
        for _ in 0..120 {
            tick(0);
        }
        let page = tick(0).unwrap();
        for frame in 1..3600 {
            assert!(tick(0).as_ref() == Some(&page), "page changed on frame {frame}");
        }
        assert!(tick(button::DOWN).unwrap() != page);
        tick(0);
        assert!(tick(button::MENU).is_none());
    }
}
