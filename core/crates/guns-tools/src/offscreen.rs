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
        Self::with_winter(size, quality, None)
    }

    /// Drawn with the shaders in `other`, a folder laid out like the one this was built from.
    pub fn with_shaders(size: (u32, u32), quality: Quality, other: &str) -> Result<Stage, GpuError> {
        let mut gpu = pollster::block_on(Gpu::open(&wgpu::Instance::default(), None, quality))?;
        gpu.swap = Some([concat!(env!("CARGO_MANIFEST_DIR"), "/../guns-render/src/shaders").into(), other.into()]);
        let target = gpu.target("picture", size, FORMAT, 1);
        let overlay = OverlayPass::new(&gpu, FORMAT);
        Ok(Stage { renderer: Renderer::new(gpu, FORMAT, size), scaler: Scaler::default(), overlay, target, size, room: None })
    }

    pub fn with_winter(size: (u32, u32), quality: Quality, without: Option<&str>) -> Result<Stage, GpuError> {
        let mut gpu = pollster::block_on(Gpu::open(&wgpu::Instance::default(), None, quality))?;
        if let Some(names) = without { gpu.without_winter_effects(names); }
        let target = gpu.target("picture", size, FORMAT, 1);
        let overlay = OverlayPass::new(&gpu, FORMAT);
        Ok(Stage { renderer: Renderer::new(gpu, FORMAT, size), scaler: Scaler::default(), overlay, target, size, room: None })
    }

    /// Grow the clouds of a scene to come. Without this the sky has only cirrus.
    pub fn clouds(&mut self, weather: &Weather) {
        if !self.renderer.clouds_ready(weather) {
            let field = CloudField::grow(weather, self.renderer.cloud_grid());
            self.renderer.give_clouds(&field);
        }
    }

    pub fn clouds_ready(&self, weather: &Weather) -> bool {
        self.renderer.clouds_ready(weather)
    }

    pub fn adapter_info(&self) -> wgpu::AdapterInfo {
        self.renderer.gpu.adapter.get_info()
    }

    pub fn device_name(&self) -> String {
        self.adapter_info().name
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

    /// Load the textured pickup cab and exterior (`Craft::Pickup`) when present on disk.
    pub fn load_pickup(&mut self, folder: &std::path::Path) {
        if let Ok(files) = guns_app::CraftAssets::read(guns_app::Craft::Pickup, folder)
            && let Ok(prepared) = files.prepared()
        {
            let _ = prepared.load(&mut self.renderer);
        }
    }

    /// The jet alone, for a picture of a place.
    pub fn load_jets(&mut self, assets: &Assets) {
        assets.load_jet(&mut self.renderer).expect("the jet");
    }

    /// Where the pilot's eye is, in body axes, once the jet is loaded.
    pub fn eye(&self, kind: guns_core::JetKind) -> Option<guns_core::V3> {
        self.renderer.jets.eye(kind)
    }

    /// Let the cockpit displays show what they show in the game.
    pub fn show_own_displays(&mut self) {
        self.show_on_displays(&Picture::blank((1, 1)));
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

    pub fn ensure_coast(&mut self) {
        self.renderer.land.ensure_coast(&self.renderer.gpu);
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
        self.cut_pair(app, None);
    }

    pub fn cut_pair(&mut self, app: &mut guns_app::App, other: Option<&mut Stage>) {
        let cut = app.take_cut();
        for stage in std::iter::once(self).chain(other) {
            if cut {
                stage.renderer.sea.level = app.sea();
                stage.renderer.cut();
            }
            stage.renderer.land.receive(app.company()).expect("company that can come");
        }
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

    pub fn jets(&mut self) -> &mut guns_render::jets::Jets {
        &mut self.renderer.jets
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn set_thermal(&mut self, active: bool, smoke_blind: f32, spots: &[guns_render::ThermalSpot]) {
        self.renderer.set_thermal(active, smoke_blind, spots);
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

    /// Record one instrument sheet without changing exposure, camera or replay time.
    pub fn panel_sheet(&self, frame: &guns_core::Frame, stem: &str) {
        use std::fmt::Write;
        let gpu = &self.renderer.gpu;
        let size = (1024,1024);
        let sheet = gpu.target("six cockpit screens",size,FORMAT,1);
        guns_render::jets::instrument_sheet(gpu,frame,self.renderer.land.variation(),FORMAT,&sheet.view);
        save_png(&format!("{stem}-panel.png"),size,&read_back(gpu,&sheet.texture));
        let mut faces = String::new();
        for (name,[x,y,w,h]) in guns_render::models::SCREENS {
            writeln!(faces,"{name} {x} {y} {w} {h}").unwrap();
        }
        std::fs::write(format!("{stem}.screens"),faces).expect("write the screen rectangles");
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

    /// Whatever a caller draws into the picture with the renderer, with `overlay` over it.
    pub fn picture_by(&mut self, draw: impl FnOnce(&mut Renderer, &wgpu::TextureView), overlay: &Overlay) -> Picture {
        draw(&mut self.renderer, &self.target.view);
        self.overlay.draw(&self.renderer.gpu, overlay, self.size, &self.target.view);
        self.wait_all();
        Picture { size: self.size, rgba: read_back(&self.renderer.gpu, &self.target.texture) }
    }

    /// What the game draws now, with everything over it, however many share the display. As in the game, a cut is taken first: it brings
    /// the sea or the land, and whoever is there.
    pub fn picture_of(&mut self, app: &mut guns_app::App) -> Picture {
        self.cut(app);
        self.submit_picture(app);
        self.capture_output()
    }

    pub fn capture_output(&self) -> Picture {
        Picture { size: self.size, rgba: read_back(&self.renderer.gpu, &self.target.texture) }
    }

    pub fn renderer_space_cost(&self) -> guns_render::space::Cost {
        self.renderer.space.cost()
    }

    pub fn renderer_space_timing(&self) -> guns_render::space::FrameTiming {
        self.renderer.space.timing()
    }

    pub fn settle_space(&mut self, app: &mut guns_app::App) {
        if let Some(space) = app.space_mut() {
            if !space.furnished {
                self.renderer.space.furnish(&self.renderer.gpu, std::sync::Arc::clone(&space.rock) as std::sync::Arc<dyn guns_render::space::Field>);
                space.furnished = true;
            }
            let eyes: Vec<_> = space.pods.iter().map(|p| p.ship.pos).collect();
            self.renderer.space.settle_lod_many(&self.renderer.gpu, &eyes);
        }
    }
    /// Split host frame submission from the remaining GPU completion wait.
    /// The GPU can start before submission returns, so this is not GPU time.
    pub fn timed_space_frame(&mut self, app: &mut guns_app::App) -> (f64,f64) {
        let start = std::time::Instant::now();
        app.draw_panes(&mut self.renderer,self.size,&self.target.view);
        let submitted = std::time::Instant::now();
        self.wait_all();
        ((submitted-start).as_secs_f64()*1000.,submitted.elapsed().as_secs_f64()*1000.)
    }

    pub fn draw_app(&mut self, app: &mut guns_app::App) {
        self.submit_app(app);
        self.wait_all();
    }

    /// Start the same work as draw_app. Call wait_all before reusing the output.
    pub(crate) fn submit_app(&mut self, app: &mut guns_app::App) {
        if app.panes() > 1 || app.in_hall() || app.in_resort() || app.in_space() {
            app.draw_panes(&mut self.renderer, self.size, &self.target.view);
        } else {
            self.split(1);
            self.show_life(app);
            guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &app.scene(), &self.target.view);
        }
    }

    /// Mirror the native startup rehearsal before timing a controller join.
    pub fn rehearse(&mut self, app: &mut guns_app::App, prepare_roads: bool) {
        self.show_life(app);
        if app.driving().is_some() {
            // Install the same clearings as the first live frame before
            // growing its woods. A late change invalidates the entire planting.
            if prepare_roads { self.receive(app.company()); }
            let base = app.conditions();
            self.renderer.prime_clouds(&base.weather, base.light().sun);
        }
        for scene in app.rehearsal() {
            guns_metalfx::draw(&mut self.renderer, &mut self.scaler, &scene, &self.target.view);
        }
        self.overlay.draw(&self.renderer.gpu, &app.overlay(self.size), self.size, &self.target.view);
        if prepare_roads && app.driving().is_some() { app.prepare_hatcher(); }
        self.renderer.cut();
        self.wait_all();
    }

    pub fn join_at_scale(&mut self, scale: f32, panes: usize) {
        self.renderer.rescale_for(scale,&guns_render::panes::cut(self.size,panes));
    }

    pub fn submit_live(&mut self, app: &mut guns_app::App) {
        app.prepare_live_frame(&mut self.renderer);
        self.submit_picture(app);
    }

    /// Same scene and overlay as picture_of, without a texture readback.
    pub(crate) fn submit_picture(&mut self, app: &mut guns_app::App) {
        self.submit_app(app);
        self.overlay.draw(&self.renderer.gpu, &app.overlay(self.size), self.size, &self.target.view);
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

/// What the card draws for the letters, through the pass the game draws them with, on 720, 1080 and 2160 lines,
/// and what a full page costs in strokes. Run with a software device as well as on a television.
#[test]
#[ignore = "needs a graphics device"]
fn letters_of_the_typeface_on_the_card() {
    use guns_render::overlay::Align;
    let gpu = pollster::block_on(Gpu::open(&wgpu::Instance::default(), None, Quality::TV)).unwrap();
    let mut pass = OverlayPass::new(&gpu, FORMAT);
    let face = guns_render::typeface::face().expect("the typeface as it was baked");
    println!("{} {:?}", gpu.adapter.get_info().name, gpu.adapter.get_info().backend);
    let texel = |pixels: f32| pixels / f32::from(face.cap) * 1024.0 / f32::from(face.em);
    let h = face.glyph('H').unwrap();
    let cell = &face.glyphs[h as usize];
    let stems = (0..(f32::from(cell.wide) * texel(200.0)).ceil() as usize)
        .map(|i| face.cover(h, i as f32 + 0.5, f32::from(cell.high) * texel(200.0) * 0.2 + 0.5, texel(200.0)))
        .sum::<f32>() * 0.5 / texel(200.0);
    let (ground, ink) = ([0.18f32; 3], [1.0f32; 3]);
    let linear = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    for size in [(1280, 720), (1920, 1080), (3840, 2160)] {
        let target = gpu.target("letters", size, FORMAT, 1);
        let mut o = Overlay::new(size);
        o.panel([0.0, 0.0], [o.width, 1080.0], 0.0, [ground[0], ground[1], ground[2], 1.0]);
        let pixels = [if size.1 == 720 { 14.0 } else { 9.0 }, 14.0, 24.0, 60.0, 200.0];
        for (i, px) in pixels.into_iter().enumerate() {
            let height = px * 1080.0 / size.1 as f32;
            o.text("HAMBURGEFONTSIV", [60.0, height + 20.0 + i as f32 * 260.0], Align::Left, height, [ink[0], ink[1], ink[2], 1.0]);
        }
        pass.draw(&gpu, &o, size, &target.view);
        let rgba = read_back(&gpu, &target.texture);
        let pixel = |x: usize, y: usize| [0, 1, 2].map(|c| linear(rgba[(size.0 as usize * y + x) * 4 + c]));
        let [left, top, _, bottom] = o.labels()[0].1;
        // The cell of `H`, the first letter, begins the spread outside its ink; the row is a fifth of the way down.
        let (x0, row) = (left - face.spread * texel(pixels[0]), top + (bottom - top) * 0.2);
        // White words on grey: every pixel is a mix of the two and nothing else, so there is no halo.
        let mut least = [1.0f32; 3];
        for y in (0..size.1 as usize).step_by(7) {
            for x in (0..size.0 as usize).step_by(5) {
                let at = pixel(x, y);
                assert!((0..3).all(|c| (ground[c] - 0.004..=ink[c] + 0.004).contains(&at[c])), "{size:?}: a halo at {x},{y}: {at:?}");
                for c in 0..3 {
                    least[c] = least[c].min(at[c]);
                }
            }
        }
        assert!((least[0] - ground[0]).abs() < 0.004, "{size:?}: the ground is {least:?}");
        // The row through the two stems of H covers what they are wide, and the gap between them stays bare.
        // Places on the overlay are in units of which 1080 fill the height; the picture has `size.1` rows.
        let scale = size.1 as f32 / 1080.0;
        let row: Vec<f32> = (0..(f32::from(cell.wide) * texel(pixels[0])).ceil() as usize)
            .map(|i| (pixel((x0 * scale + 0.5) as usize + i, (row * scale) as usize)[0] - ground[0]) / (ink[0] - ground[0])).collect();
        let half = row.len() / 2;
        let (left, right) = (row[..half].iter().sum::<f32>(), row[half..].iter().sum::<f32>());
        let wanted = stems * texel(pixels[0]);
        println!("{size:?}: stems of {wanted:.2} pixels are {left:.2} and {right:.2}: {row:?}");
        assert!((left - wanted).abs() <= 0.34 && (right - wanted).abs() <= 0.34, "{size:?}: {row:?}");
        if pixels[0] >= 9.0 {
            assert!(row[half - 2..half + 2].iter().any(|c| *c <= 0.25), "{size:?}: {row:?}");
        }
        // The credits, the fullest page: one stroke a letter, and fewer than the lines the lettering took.
        let (mut page, mut lines, mut y) = (Overlay::new(size), Overlay::new(size), 40.0);
        let size_of = 16.5;
        for line in guns_app::hud::words::credits(size_of, 1060.0) {
            page.text(&line, [100.0, y], Align::Left, size_of, [1.0; 4]);
            lines.figures(&line, [100.0, y], Align::Left, size_of, [1.0; 4]);
            y += 29.0;
        }
        let (was, is) = (lines.counted().0, page.counted());
        println!("{size:?}: the credits page is {is:?} strokes against {was} in the line lettering");
        assert_eq!(is.0, is.1);
        assert!(is.0 * 3 < was * 2, "{is:?} against {was}");
    }
}

/// Run on the target GPU. A crossing is one luminous mark, even at the
/// join. A control drawn after the projection must retain its own colour.
#[test]
#[ignore = "needs a graphics device"]
fn hud_light_on_dark_ground_and_bright_cloud() {
    let gpu = pollster::block_on(Gpu::open(&wgpu::Instance::default(), None, Quality::TV)).unwrap();
    let mut pass = OverlayPass::new(&gpu, FORMAT);
    let size = (1920,1080);
    let target = gpu.target("HUD check", size, FORMAT, 1);
    println!("{} {:?}", gpu.adapter.get_info().name, gpu.adapter.get_info().backend);
    let (mut last, mut separation) = (0, 0);
    for tenth in 1..=10 {
        let drive = tenth as f32 / 10.0;
        let mut o = Overlay::new(size);
        let white = [1.0; 4];
        o.panel([0.0, 0.0], [1920.0, 1080.0], 0.0, [0.02, 0.02, 0.02, 1.0]);
        o.panel([960.0, 0.0], [960.0, 1080.0], 0.0, white);
        let first = o.mark();
        o.line([300.0,540.0], [1620.0,540.0], 5.0, white);
        o.line([400.0,400.0], [400.0,680.0], 5.0, white);
        // A fine graduation moves across pixel centres as the tape scrolls.
        for i in 0..8 {
            let y = 600.0 + i as f32 * 8.125;
            o.line([1360.0, y], [1440.0, y], 1.0, white);
        }
        o.project_since(first, drive, |_| 0.54);
        o.line([700.0,400.0], [700.0,680.0], 5.0, [1.0, 0.0, 0.0, 1.0]);
        pass.draw(&gpu, &o, size, &target.view);
        let rgba = read_back(&gpu, &target.texture);
        let pixel = |x: usize, y: usize| &rgba[(1920*y+x)*4..][..3];
        let (ground, cloud) = (pixel(500,540), pixel(1400,540));
        println!("{drive:.1} ground {ground:?} cloud {cloud:?}");
        assert_eq!(ground, pixel(400,540));
        assert_eq!(pixel(700,540), [255,0,0]);
        assert_eq!(pixel(1400,544), [255;3]);
        assert!(ground[1] > last && ground[1] > pixel(500,544)[1]);
        assert!(cloud[1] > cloud[0] && ground[0] > 0);
        // On white the green primary is already full. Check chromatic
        // separation, including subpixel phases, rather than luminance alone.
        let contrast = cloud[1] - cloud[0];
        assert!(contrast > separation);
        separation = contrast;
        if tenth == 1 { assert!(contrast <= 5); }
        let ticks = (0..8).map(|i| {
            let p = pixel(1400,600 + 8*i);
            assert_eq!(pixel(1400,604 + 8*i), [255;3]);
            p[1] - p[0]
        });
        let weakest = ticks.clone().min().unwrap();
        let strongest = ticks.max().unwrap();
        println!("one-pixel graduation on white, green minus red {weakest} to {strongest}");
        if tenth == 6 {
            assert!(contrast >= 64 && (189..=195).contains(&ground[1]));
            assert!(weakest >= 52 && strongest - weakest <= 14);
        }
        last = ground[1];
    }
    let mut instruments = Overlay::new(size);
    for x in [420.0, 1500.0] {
        instruments.text("10370 FT", [x,400.0], guns_render::overlay::Align::Middle, 30.0, [1.0;4]);
        instruments.text("6.2 G", [x,450.0], guns_render::overlay::Align::Middle, 22.0, [1.0;4]);
    }
    instruments.ring([960.0,520.0], 16.0, 3.0, [1.0;4]);
    let mut edge = instruments.clone();
    edge.shade_since(0, [0.0,0.0,0.0,0.8]);
    instruments.project_since(0, 0.6, |_| 0.54);
    let mut times = [Vec::new(), Vec::new()];
    for block in 0..12 {
        for i in [block%2, 1-block%2] {
            let o = [&edge, &instruments][i];
            let start = std::time::Instant::now();
            for _ in 0..60 { pass.draw(&gpu, o, size, &target.view); }
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if block > 0 { times[i].push(start.elapsed().as_secs_f64()*1000.0/60.0); }
        }
    }
    for (name, mut samples) in ["outlined", "projected"].into_iter().zip(times) {
        samples.sort_by(f64::total_cmp);
        println!("{name} 1080p median batch {:.3} ms per draw including submission", samples[5]);
    }
}
