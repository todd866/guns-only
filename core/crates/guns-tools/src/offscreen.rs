//! Draw into memory instead of onto a display.

use crate::picture::Picture;
use guns_app::{Assets, Terrain};
use guns_metalfx::Scaler;
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::land::{Land, LandError, LandFiles};
use guns_render::models::ModelError;
use guns_render::{CloudField, Darkroom, Gpu, GpuError, Overlay, OverlayPass, Quality, Renderer, Scene, Weather, wgpu};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Stage {
    renderer: Renderer,
    overlay: OverlayPass,
    /// Used when the stage was opened for a scaler and this is a Mac that has one.
    pub scaler: Scaler,
    target: guns_render::Target,
    /// What the clouds in hand were grown for.
    weather: Option<Weather>,
    size: (u32, u32),
    room: Option<Darkroom>,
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
        let overlay = OverlayPass::new(&gpu, FORMAT);
        Ok(Stage { renderer: Renderer::new(gpu, FORMAT, size), scaler: Scaler::default(), overlay, target, weather: None, size, room: None })
    }

    /// Grow the clouds of a scene to come. Without this the sky has only cirrus.
    pub fn clouds(&mut self, weather: &Weather) {
        if self.weather.replace(*weather) != Some(*weather) {
            let field = CloudField::grow(weather, self.renderer.cloud_grid());
            self.renderer.give_clouds(&field);
        }
    }

    pub fn device_name(&self) -> String {
        self.renderer.gpu.adapter.get_info().name
    }

    pub fn load(&mut self, files: &AircraftFiles<'_>) -> Result<(), ModelError> {
        self.renderer.jets.load(&self.renderer.gpu, files)
    }

    pub fn signer(&mut self) {
        self.renderer.jets.make_signer(&self.renderer.gpu).expect("a pilot made of sums");
    }

    pub fn load_cockpit(&mut self, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        self.renderer.jets.load_cockpit(&self.renderer.gpu, files)
    }

    pub fn load_cockpit_of(&mut self, kind: guns_core::JetKind, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        self.renderer.jets.load_cockpit_of(&self.renderer.gpu, kind, files)
    }

    /// Everything the apps load. Returns the land.
    pub fn load_all(&mut self, assets: &Assets) -> Result<Terrain, String> {
        assets.load(&mut self.renderer)
    }

    /// The jet alone, for a picture of a place.
    pub fn load_jets(&mut self, assets: &Assets) {
        assets.load_jet(&mut self.renderer).expect("the jet");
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

    /// Draw the open sea instead of the land.
    pub fn sea(&mut self, level: Option<f64>) {
        self.renderer.sea.level = level;
    }

    pub fn land(&mut self) -> &mut Land {
        &mut self.renderer.land
    }

    /// What [`guns_app::Screen`] does when the player has chosen an aircraft that is not here.
    pub fn bring(&mut self, app: &mut guns_app::App, files: &guns_app::CraftAssets) {
        files.load(&mut self.renderer).unwrap_or_else(|e| panic!("{e}"));
        app.arrives(files.of, true);
    }

    /// An aircraft's files and nobody to tell.
    pub fn fit_out(&mut self, files: &guns_app::CraftAssets) -> Result<(), String> {
        files.load(&mut self.renderer)
    }

    /// And at each cut.
    pub fn cut(&mut self, app: &mut guns_app::App) {
        if app.take_cut() {
            self.renderer.sea.level = app.sea();
            self.renderer.cut();
        }
        self.renderer.land.receive(app.company()).expect("company that can come");
    }

    pub fn torch(&mut self, torch: Option<(guns_core::V3, [f32; 3])>) {
        self.renderer.land.torch = torch;
    }

    /// Put what lives in view of the game's camera into the next picture.
    pub fn show_life(&mut self, app: &mut guns_app::App) {
        app.show_life(self.size, &mut self.renderer);
    }

    pub fn travel(&mut self, traveller: &mut guns_app::Traveller, app: &mut guns_app::App) {
        traveller.go_on(app, &mut self.renderer);
    }

    pub fn life(&mut self) -> &mut guns_render::life::Life {
        &mut self.renderer.life
    }

    /// Draw without waiting for the card to finish.
    pub fn start(&mut self, scene: &Scene<'_>) {
        guns_metalfx::draw(&mut self.renderer, &mut self.scaler, scene, &self.target.view);
    }

    /// Cut the picture into so many, for as many cameras.
    pub fn split(&mut self, many: usize) {
        self.renderer.split(&guns_render::panes::cut(self.size, many));
    }
    /// One scene in each, handed over and not waited for. `show` puts in what only that one sees.
    pub fn start_panes(&mut self, scenes: &[Scene<'_>], show: impl FnMut(&mut Renderer, usize)) {
        self.renderer.draw_panes(scenes, &self.target.view, show);
    }
    pub fn panes_under(&mut self, scenes: &[Scene<'_>], overlay: &Overlay) -> Picture {
        self.renderer.draw_panes(scenes, &self.target.view, |_, _| {});
        self.overlay.draw(&self.renderer.gpu, overlay, self.size, &self.target.view);
        Picture { size: self.size, rgba: read_back(&self.renderer.gpu, &self.target.texture) }
    }

    /// A name for everything handed over so far, to wait for later.
    pub fn mark(&self) -> Option<wgpu::SubmissionIndex> {
        self.renderer.gpu.queue.submit([])
    }

    pub fn wait(&self, mark: Option<wgpu::SubmissionIndex>) {
        let until = wgpu::PollType::Wait { submission_index: mark, timeout: None };
        self.renderer.gpu.device.poll(until).expect("the device should finish");
    }

    pub fn wait_all(&self) {
        self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
    }

    pub fn has_metalfx(&self) -> bool {
        guns_metalfx::supported(&self.renderer.gpu)
    }

    /// Size the scene is drawn at, before it is enlarged.
    pub fn scene_size(&self) -> (u32, u32) {
        self.renderer.scene_size()
    }

    /// Milliseconds the processor takes to choose what of the land to draw.
    pub fn choose_land(&mut self, scene: &Scene<'_>) -> f64 {
        let r = &mut self.renderer;
        let mut encoder = r.gpu.device.create_command_encoder(&Default::default());
        let start = std::time::Instant::now();
        r.land.prepare(&r.gpu, &mut encoder, &scene.camera, &scene.light, self.size);
        let took = start.elapsed().as_secs_f64() * 1e3;
        r.gpu.queue.submit([encoder.finish()]);
        took
    }

    /// Draw without looking at the result, for timing and for frames that only lead up to a picture.
    pub fn draw(&mut self, scene: &Scene<'_>) {
        guns_metalfx::draw(&mut self.renderer, &mut self.scaler, scene, &self.target.view);
        self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
    }

    pub fn picture(&mut self, scene: &Scene<'_>) -> Picture {
        self.picture_under(scene, &Overlay::new(self.size))
    }

    /// The scene with the instruments over it.
    pub fn picture_under(&mut self, scene: &Scene<'_>, overlay: &Overlay) -> Picture {
        guns_metalfx::draw(&mut self.renderer, &mut self.scaler, scene, &self.target.view);
        self.overlay.draw(&self.renderer.gpu, overlay, self.size, &self.target.view);
        Picture { size: self.size, rgba: read_back(&self.renderer.gpu, &self.target.texture) }
    }

    /// What the game draws now, with everything over it, however many share the display.
    pub fn picture_of(&mut self, app: &mut guns_app::App) -> Picture {
        self.draw_app(app);
        self.overlay.draw(&self.renderer.gpu, &app.overlay(self.size), self.size, &self.target.view);
        Picture { size: self.size, rgba: read_back(&self.renderer.gpu, &self.target.texture) }
    }
    pub fn draw_app(&mut self, app: &mut guns_app::App) {
        if app.panes() > 1 {
            app.draw_panes(&mut self.renderer, self.size, &self.target.view);
            return self.wait_all();
        }
        self.split(1);
        self.show_life(app);
        self.draw(&app.scene());
    }

    pub fn load_heavies(&mut self) {
        guns_app::load_heavies(&mut self.renderer).expect("the big aircraft");
    }

    pub fn trails(&mut self, points: Vec<guns_render::TrailPoint>) {
        self.renderer.trails.show(points.into_iter());
    }

    /// Who and what stands on the ground.
    pub fn receive(&mut self, visitors: &[guns_render::land::Visitor]) {
        self.renderer.land.receive(visitors).expect("visitors that exist");
    }

    /// One picture of the app as a player sees it, photographs included. `exposures` is how many to give a
    /// photograph.
    pub fn play(&mut self, app: &mut guns_app::App, exposures: u32) -> Picture {
        self.receive(app.company());
        self.renderer.land.noise = app.noise();
        self.trails(app.trails().collect());
        app.show_life(self.size, &mut self.renderer);
        if app.take_cut() {
            self.renderer.cut();
        }
        let Some(photo) = app.exposing(self.size) else { return self.picture_under(&app.scene(), &app.overlay(self.size)) };
        let room = self.room.get_or_insert_with(|| Darkroom::new(&self.renderer.gpu, FORMAT, self.size));
        room.clear();
        self.renderer.cut();
        let mut settling = 6;
        while room.taken() < exposures {
            guns_app::develop_one(&mut self.renderer, &mut self.scaler, app, &photo, room, &mut settling, self.size);
            self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
        }
        room.show(&self.renderer.gpu, photo.at, &self.target.view);
        self.overlay.draw(&self.renderer.gpu, &app.overlay(self.size), self.size, &self.target.view);
        Picture { size: self.size, rgba: read_back(&self.renderer.gpu, &self.target.texture) }
    }

    /// The photograph last made, by itself, as a PNG file: what the player saves.
    pub fn saved(&self) -> Option<Vec<u8>> {
        let copying = self.room.as_ref()?.copy(&self.renderer.gpu);
        self.renderer.gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let print = copying.take(&self.renderer.gpu)?.ok()?;
        guns_app::png(&print).ok()
    }

    /// How far each pixel's subject has to go to get back to where it was one picture ago, in pixels
    /// right and down. The stage must have been opened for a scaler.
    pub fn motion(&mut self, scene: &Scene<'_>) -> Vec<[f32; 2]> {
        let texture = self.renderer.draw_scene(scene).expect("a stage with a scaler").motion.clone();
        let halves: Vec<[half::f16; 2]> = bytemuck::pod_collect_to_vec(&read_back(&self.renderer.gpu, &texture));
        halves.iter().map(|m| m.map(half::f16::to_f32)).collect()
    }
}

/// The contents of a texture of four bytes to a texel, tightly packed, top row first.
fn read_back(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    let size = texture.size();
    let line = size.width * 4;
    let row = line.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture"),
        size: row as u64 * size.height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
    encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, size);
    gpu.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("the picture should be readable"));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device should finish");
    let mapped = slice.get_mapped_range().expect("mapped");
    mapped.chunks(row as usize).flat_map(|r| &r[..line as usize]).copied().collect()
}

pub fn save_png(path: &str, size: (u32, u32), rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("the picture file should be writable");
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(rgba)).expect("the picture should encode");
}
