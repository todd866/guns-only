//! The game in a browser page. The page loads files and reports controls; see apps/web/main.js.
//!
//! A page has one thread to draw on, so everything slow is done by the functions in [`prepare`] on
//! another, and brought in a little with each picture.
#![cfg(target_arch = "wasm32")]
#![forbid(unsafe_code)]

mod prepare;

use guns_app::guns_audio::Place;
use guns_app::quad::guest::Guest;
use guns_app::scripted::{Player, Skill};
use guns_app::teach::Move;
use guns_app::tilt::Reading;
use guns_app::{App, Craft, CraftAssets, Floor, Glass, Outcome, Page, RUNWAY_LAMPS, Screen, Terrain, load_heavies_from, when::weather_over};
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, DeviceInput, Held, JetKind, Livery, key};
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::guns_world::Map;
use guns_render::land::arrive::Arrival;
use guns_render::{CloudField, Quality, wgpu};
use js_sys::{Array, Uint8Array};
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;
use web_time::Instant;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = log)]
    fn console_log(text: &str);
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(text: &str);
}

struct Console;
impl log::Log for Console {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn || m.target().starts_with("guns")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            let line = format!("[guns] {}", r.args());
            if r.level() <= log::Level::Error { console_error(&line) } else { console_log(&line) }
        }
    }
    fn flush(&self) {}
}

#[wasm_bindgen(start)]
fn start() {
    if log::set_logger(&Console).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|info| console_error(&format!("[guns] {info}"))));
}

fn failed(why: impl core::fmt::Display) -> JsError {
    JsError::new(&why.to_string())
}

fn quality(large: bool) -> Quality {
    if large { Quality::MAC } else { Quality::TV }
}

/// Bytes of the land brought in with one picture. A few milliseconds' work.
const BITE: usize = 4 << 20;

/// Seconds of each picture that go to growing trees on land that waits.
const GROWING: f64 = 0.005;

/// Land that has been prepared and is on its way to the graphics card.
struct Coming {
    arrival: Arrival,
    /// Parts that are here and not yet on the graphics card, each with its place in the land.
    parts: VecDeque<(usize, Uint8Array)>,
    /// How many are still to come after those.
    missing: usize,
    scenery: Vec<u8>,
    /// The files of the map's roads and towns, if it has them.
    built: Option<[Vec<u8>; 2]>,
    draft: bool,
    /// Rows of the first part that have gone.
    row: usize,
}

#[wasm_bindgen]
pub struct Game {
    map: &'static Map,
    app: App,
    screen: Screen,
    coming: Option<Coming>,
    /// Land that is here and grows its trees before it is shown, whether it is a draft, and since when it has had enough of them.
    ready: Option<(bool, Option<Instant>)>,
    /// New land has yet to have anybody live on it.
    empty: bool,
    /// Tenths of a second flown unseen before each picture, and how far that has brought it.
    hurry: u32,
    ahead: f64,
    /// When the last picture was seen, seconds.
    shown_at: f64,
    /// Who shows the page's test how a mission is flown.
    player: Player,
    /// And who flies the middle of one, that the test has no time to watch.
    pilot: Player,
    /// Who flies the drone round.
    lent: Guest,
}

/// Bits in what [`Game::frame`] returns.
const FLYING: u32 = 1 << 0;
const LOST: u32 = 1 << 1;
const CLASSIC: u32 = 1 << 2;
const QUIET: u32 = 1 << 3;
/// The story is on the ground, and wants the sounds of it.
const GROUND: u32 = 1 << 4;
/// Low three bits of [`guns_app::Buttons`]. Bit 12 holds the high bit.
const BUTTONS: u32 = 5;
/// The player waits for an aircraft: fetch its files and give them to [`Game::craft`]. Said once.
const HELICOPTER: u32 = 1 << 8;
/// There is somebody who sings: fetch her.
const ANTHEM: u32 = 1 << 9;
const TRAINER: u32 = 1 << 10;
const AEROPLANE: u32 = 1 << 11;
const GUNSHIP: u32 = 1 << 14;
const PICKUP: u32 = 1 << 15;
/// The player wants the kart race, which is a page of its own. Bit 12 is the buttons'.
const KARTS: u32 = 1 << 13;

/// Along the way of an errand with the arrows, for the page's test. It stops short of a line and of the end of a drive.
fn along(f: &guns_app::foot::Foot) -> DeviceInput {
    // Past the nose of the truck before he turns: it may be in between.
    let beside = f.offered().is_some_and(|p| p.outcome == guns_app::foot::Outcome::GetIn);
    let aside = if beside { 0.0 } else { f.aside() };
    let (turns, fast, speed) = if f.drives {
        let left = f.line_ahead().unwrap_or(f.left()) - 16.0;
        (0.05, (0.3 * left).clamp(0.0, if aside.abs() > 0.25 { 6.0 } else { 12.0 }), f.truck.car.speed())
    } else {
        (0.3, if f.offered().is_some_and(|p| p.outcome == guns_app::foot::Outcome::Arrive) { 0.0 } else { 99.0 }, 0.0)
    };
    let turn = if aside > turns { key::RIGHT } else if aside < -turns { key::LEFT } else { 0 };
    // On foot the arrows point where he goes, as he sees it.
    let go = if !f.drives && speed < fast && aside.abs() > 1.2 { if aside.abs() > 2.0 { key::DOWN } else { 0 } } else if speed < fast { key::UP } else if f.drives && speed > fast + 0.5 && speed > 0.3 { key::DOWN } else { 0 };
    DeviceInput { device: Device::Keyboard as u32, keys: turn | go, ..Default::default() }
}

#[wasm_bindgen]
impl Game {
    /// Begin with the little that a first flight needs: the floor map, and a light copy of the jet.
    #[wasm_bindgen(js_name = open)]
    #[allow(clippy::too_many_arguments)]
    pub async fn open(
        canvas: web_sys::HtmlCanvasElement,
        large: bool,
        map: u32,
        demo: bool,
        saved: String,
        floor: Vec<u8>,
        near: Vec<u8>,
        color: Vec<u8>,
        planes: Vec<u8>,
    ) -> Result<Game, JsError> {
        let size = (canvas.width(), canvas.height());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(failed)?;
        let mut screen = Screen::open(&instance, surface, size, quality(large), false).await.map_err(failed)?;
        let map = Map::numbered(map).ok_or_else(|| failed("there is no such map"))?;
        let floor = Floor::read(floor, map).ok_or_else(|| failed("the floor map is damaged"))?;
        let mut app = App::new(Box::new(floor), saved.as_bytes(), demo);
        if saved.is_empty() {
            app.begin_outside();
        }
        app.offer_classic();
        app.offer_saving();
        app.set_machine(&screen.machine());
        let [color, detail] = prepare::skin(&color, &planes)?;
        load_jet(&mut screen, [&near, &near, &near], &[(Livery::Raptor, &color)], &detail)?;
        // Its shaders are made now, behind the title, and not when the land comes.
        let renderer = screen.renderer();
        renderer.land.expect(&renderer.gpu, map);
        Ok(Game { map, app, screen, coming: None, ready: None, empty: false, hurry: 0, ahead: 0.0, shown_at: 0.0, player: Player::new(Device::Touch, Skill::Expert), pilot: Player::new(Device::Keyboard, Skill::Expert), lent: Guest::new(Device::Keyboard) })
    }

    /// The typeface, `lettering/overpass.bin` as the page has it: the apps have it built in. Until it comes, and if it never
    /// does, words are drawn in the line lettering.
    pub fn lettering(&self, bytes: Vec<u8>) -> bool {
        guns_render::typeface::install(&bytes)
    }

    /// Clouds from `prepare_clouds`, grown for the same size of machine.
    pub fn clouds(&mut self, hull: Vec<u8>, room: Vec<u8>, top: &[u8]) -> Result<(), JsError> {
        let top = f32::from_le_bytes(top.try_into().map_err(failed)?);
        let renderer = self.screen.renderer();
        let field = CloudField { weather: weather_over(self.map), grid: renderer.cloud_grid(), hull, room, top };
        renderer.give_clouds(&field);
        Ok(())
    }

    /// The days of a campaign and its stations, or the sample of them.
    pub fn mail(&mut self, pack: &[u8]) {
        self.app.give_mail(&String::from_utf8_lossy(pack));
    }
    /// The game opens, now that it has them.
    pub fn front(&mut self) {
        self.app.open_front();
    }
    /// Depart from the apron through the same aircraft request as the flight menu.
    pub fn storm_wings(&mut self) {
        self.app.fly_to(guns_app::Go::Storm, &DeviceInput::default());
    }
    /// Whether letters from a keyboard are words to look for, and one of them.
    pub fn writes(&self) -> bool {
        self.app.writes()
    }
    pub fn write(&mut self, letter: char) {
        self.app.write(letter);
    }

    /// Once, before the first picture.
    pub fn rehearse(&mut self) {
        self.screen.rehearse(&mut self.app);
    }

    /// Draw for a phone this many points high, with these edges kept clear, or for no phone when it is 0.
    pub fn glass(&mut self, tall: f32, left: f32, top: f32, right: f32, bottom: f32) {
        self.app.set_glass((tall > 0.0).then_some(Glass { tall, edges: [left, top, right, bottom] }));
    }

    /// This phone may be able to say how it is held.
    pub fn can_tilt(&mut self) {
        self.app.can_tilt();
    }

    pub fn map_click(&mut self, x: f32, y: f32) -> bool {
        self.app.map_click(x,y)
    }

    pub fn head_pose(&mut self, right: f64, up: f64, reset: bool) {
        self.app.head_pose(right, up, reset);
    }

    /// How it is held, from a `deviceorientation` event: seconds, its three angles, and how far the picture is turned.
    pub fn feel(&mut self, time: f64, alpha: f64, beta: f64, gamma: f64, turned: f64) {
        self.app.feel(&Reading { time, alpha, beta, gamma, turned });
    }
    pub fn stop_feeling(&mut self) {
        self.app.stop_feeling();
    }

    /// Whether to ask for the sensors, now that a finger has been lifted here, -1..1. `tap` when it had not slid.
    pub fn needs_the_sensors(&self, x: f32, y: f32, tap: bool) -> bool {
        self.app.needs_the_sensors([x, y], tap)
    }
    pub fn no_sensors(&mut self) {
        self.app.no_sensors();
    }

    /// However the phone is held now is the middle.
    pub fn centre(&mut self) {
        self.app.centre();
    }

    /// With tilt steering the first finger moves the view, too.
    pub fn is_tilted(&self) -> bool {
        self.app.is_tilted()
    }

    /// Where a finger has the lever at the edge of the glass, 0..1, or less than nothing.
    pub fn slide(&mut self, lever: f64) {
        self.app.slide((lever >= 0.0).then_some(lever));
    }

    /// Where that lever is.
    pub fn lever(&self) -> f64 {
        self.app.lever()
    }

    /// A tap on the same three throttle stops as on the phone.
    pub fn lever_tap(&self, from: f64, down: f64, height: f64) -> f64 {
        guns_app::hands::lever_tap(from, down, height)
    }

    /// Current position on the dogfight throttle.
    pub fn lever_mark(&self) -> String {
        guns_app::hands::lever_mark(self.app.lever()).to_str().expect("ASCII throttle setting").into()
    }

    /// Sit outside, where nothing is missing, because this visit will have no cockpit.
    pub fn outside(&mut self) {
        self.app.begin_outside();
    }

    /// One picture, to be seen at `now` seconds. `axes` are both sticks, right and up positive, then the
    /// two triggers, then where a finger is or was, and 1 while it slides. On glass the first stick is a
    /// thumb and the second is another. Returns [`FLYING`], [`LOST`], [`CLASSIC`], [`QUIET`],
    /// [`GROUND`], [`BUTTONS`], [`HELICOPTER`] and [`ANTHEM`]. `more` is any other controllers, nine numbers each: which
    /// it is, buttons held and gone down, and its sticks and triggers.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        now: f64,
        width: u32,
        height: u32,
        device: u32,
        buttons: u32,
        pressed: u32,
        keys: u32,
        keys_pressed: u32,
        axes: &[f32],
        pads: u32,
        more: &[f32],
    ) -> Result<u32, JsError> {
        self.bring_in_land(false)?;
        let axis = |i: usize| axes.get(i).copied().unwrap_or(0.0);
        let input = DeviceInput {
            device,
            buttons,
            pressed,
            keys,
            keys_pressed,
            left: [axis(0), axis(1)],
            right: [axis(2), axis(3)],
            triggers: [axis(4), axis(5)],
            touch: [axis(6), axis(7)],
            touching: u32::from(axis(8) > 0.0),
            pads,
        };
        // The first is whatever was touched last, and never changes its number.
        let first = (device != 0).then_some(Held { id: 1, model: 1, input });
        let more = more.as_chunks::<9>().0.iter().map(|c| {
            let input = DeviceInput { device: 1, buttons: c[1] as u32, pressed: c[2] as u32, left: [c[3], c[4]], right: [c[5], c[6]], triggers: [c[7], c[8]], pads, ..Default::default() };
            Held { id: 2 + c[0] as u32, model: 0, input }
        });
        let held: Vec<Held> = first.into_iter().chain(more).collect();
        for _ in 0..self.hurry {
            // The longest step the game's clock takes at once.
            self.ahead += 0.1;
            let still: Vec<Held> = held.iter().map(|h| Held { input: DeviceInput { pressed: 0, keys_pressed: 0, ..h.input }, ..*h }).collect();
            self.app.advance_all(now + self.ahead, &still);
        }
        self.shown_at = now;
        let (outcome, feedback) = self.screen.show(&mut self.app, now + self.ahead, (width, height), &held);
        let wanted = self.app.wants();
        let said = [
            (feedback.keep_awake, FLYING),
            (outcome == Outcome::Lost, LOST),
            (self.app.wants_classic(), CLASSIC),
            (self.app.wants_karts(), KARTS),
            (feedback.quiet, QUIET),
            (self.app.heard().place() != Place::Flight, GROUND),
            (wanted == Some(Craft::Heron), HELICOPTER),
            (wanted == Some(Craft::Swift), TRAINER),
            (wanted == Some(Craft::Cub), AEROPLANE),
            (wanted == Some(Craft::Gunship), GUNSHIP),
            (self.app.wants_cab() == Some(Craft::Pickup), PICKUP),
            (self.app.heard().crowd > 0.0, ANTHEM),
        ];
        // Bits 8..11 are aircraft and sound flags. Keep the fourth button bit clear of them.
        let kind = self.app.buttons() as u32;
        let controls = ((kind & 7) << BUTTONS) | ((kind & 8) << 9);
        Ok(said.iter().filter(|(is, _)| *is).fold(controls, |all, (_, bit)| all | bit))
    }

    /// For the page's test, where a picture can take seconds: fly on this many tenths of a second between them.
    pub fn hurry(&mut self, tenths: u32) {
        self.hurry = tenths;
    }

    /// For the page's test: so many seconds flown unseen by somebody with keys who does as he is told, or as many as it
    /// takes to the results. On an errand, along the way and no farther than where something is to be done.
    pub fn fly_on(&mut self, seconds: f64) {
        const STEP: f64 = 1.0 / 60.0;
        let clock = self.shown_at;
        for _ in 0..(seconds / STEP) as u32 {
            let input = match self.app.on_foot() {
                Some(f) => along(f),
                None if self.app.drone().is_some_and(|p| p.own.part().is_none()) => break,
                None if let Some(p) = self.app.drone() => self.lent.input(p),
                None if self.app.run().is_none_or(|r| r.stage != guns_app::mission::Stage::Fly) => break,
                None => self.pilot.input(&self.app, STEP),
            };
            self.ahead += STEP;
            self.app.advance(clock + self.ahead, &input);
        }
    }

    /// How it is flying, for the page's test: heading, bank and climb in degrees, knots; 1 in the air, 2 in the menu,
    /// 3 at a photograph, 4 in the album 0 on the title or 5 where it opens; the leg of the circuit, the grade of the landing or -1, how far the wheels are down, and
    /// 1 when it is time to raise the nose to land. Last, the lever, delivered power and speed brake travel.
    pub fn state(&self) -> Vec<f64> {
        let (jet, approach) = (&self.app.frame().player, &self.app.frame().approach);
        let page = match self.app.page() {
            Page::Title => 0.0,
            Page::Flying => 1.0,
            Page::Paused => 2.0,
            Page::Viewing => 3.0,
            Page::Album => 4.0,
            Page::Front => 5.0,
        };
        let (_, _, bank) = jet.att.heading_pitch_bank();
        let ways = [to_deg(jet.vel.heading()), to_deg(bank), to_deg(jet.vel.elevation()), to_kt(jet.cas), page];
        let grade = approach.grade.map_or(-1.0, f64::from);
        let landing = [approach.leg as u32 as f64, grade, jet.surfaces.gear as f64, f64::from(u8::from(approach.flare))];
        let power = [jet.throttle, jet.power, f64::from(jet.surfaces.brake)];
        [&ways[..], &landing[..], &power[..]].concat()
    }

    /// What a player who does as they are told would do now, for the page's test: right, up, power, a look round and
    /// the wheels, each -1 to 1. Then 1 in the first flight or 2 in a mission, how far through a mission it is
    /// (0 flying, 1 the film, 2 a photograph, 3 the results), the pass, and photographs in the album.
    pub fn wish(&mut self) -> Vec<f64> {
        let (mut hands, mut place) = ([0.0; 5], [0.0, -1.0, 0.0, 0.0]);
        if self.app.first_flight() {
            place[0] = 1.0;
            match self.app.caption().control {
                Some(Move::Fly([x, y])) => (hands[0], hands[1]) = (x.into(), y.into()),
                Some(Move::Power(p)) => hands[2] = p.into(),
                Some(Move::Look(x) | Move::Turn(x)) => hands[3] = x.into(),
                Some(Move::Wheels) => hands[4] = 1.0,
                Some(Move::LetGo | Move::Press | Move::Named(_) | Move::Clicks(_)) | None => {}
            }
        } else if let Some(run) = self.app.run() {
            place = [2.0, run.stage as u32 as f64, run.photographs().map_or(0, |p| p.pass) as f64, 0.0];
            let does = self.player.input(&self.app, 0.1);
            // Down the glass is back on the stick, and back is up.
            hands = [does.left[0], -does.left[1], does.triggers[1] - does.triggers[0], does.right[0], 0.0].map(f64::from);
        }
        place[3] = self.app.career.album.len() as f64;
        [&hands[..], &place[..]].concat()
    }

    /// Every line of the menu that is open, for the page's test, as JSON: its name, what it says, whether it is lit, which column
    /// it is in, on a phone the middle of it as shares of the picture across and down, and what else it leads to, by name.
    pub fn menu(&self) -> String {
        let wide = self.app.wide() as f64;
        let line = |t: &guns_app::Told| {
            let at = t.area.map_or("null".into(), |[l, top, r, b]| format!("[{:.5},{:.5}]", f64::from(l + r) * 0.5 / wide, f64::from(top + b) * 0.5 / 1080.0));
            format!("{{\"name\":{:?},\"says\":{:?},\"lit\":{},\"column\":{},\"at\":{at},\"rest\":{:?}}}", t.name, t.says, t.lit, t.column, t.rest)
        };
        format!("[{}]", self.app.told().iter().map(line).collect::<Vec<_>>().join(","))
    }

    /// What is being said, or asked for in the first mission, for the page's test. In a truck it is the radio.
    pub fn said(&self) -> String {
        if let Some(said) = self.app.overheard() {
            return said.words.clone();
        }
        let caption = self.app.caption();
        caption.line.map(|l| l.text).unwrap_or_else(|| if self.app.tries().is_some() { caption.label.into() } else { String::new() })
    }

    /// Where a low route goes next, what a flypast has gone over, who has the aircraft in a lesson, how far a rejoin has got, or what there is to say
    /// in a departure, for the page's test.
    pub fn goal(&self) -> String {
        // On the ground: how far each thing that is driven has gone, metres.
        if let Some(w) = self.app.driving().or(self.app.towing().map(|t| &t.wheels)) {
            return format!("{:.1} m", w.gone);
        }
        // On an errand: which leg, what the button does, metres to the end of the leg and to where he is to stop, how far to the
        // right the way goes, how fast he is, and how many pieces of anything stand about today.
        if let Some(f) = self.app.on_foot() {
            let line = f.line_ahead().unwrap_or(-1.0);
            return format!("{}|{}|{:.1}|{line:.1}|{:.2}|{:.1}|{}", f.leg, f.offered().map_or("", |p| p.prompt), f.left(), f.aside(), if f.drives { f.truck.car.speed() } else { f.person.vel.length() }, self.app.props().count());
        }
        // The drone: how many parts are done, how often it broke, metres over the floor, seconds on its clock, and metres to the
        // right, ahead and up to where it goes next.
        if let Some(p) = self.app.drone() {
            let to = p.toward();
            return format!("{}|{}|{:.2}|{:.1}|{:.2}|{:.2}|{:.2}", p.own.run.next, p.own.run.mistakes, p.own.quad.pos.y - p.room.at.y, p.own.run.clock(), to.x, to.z, to.y);
        }
        if let Some(t) = self.app.run().and_then(|r| r.trail()) {
            return t.due().map_or("", |call| call.name()).into();
        }
        if let Some(r) = self.app.run().and_then(|r| r.rejoin()) {
            return format!("{:?}", r.part);
        }
        if let Some(d) = self.app.run().and_then(|r| r.duel()) {
            return d.round.ended.map_or(format!("fight {}", d.won), |end| format!("{end:?}"));
        }
        if let Some(c) = self.app.run().and_then(|r| r.closed()) {
            return format!("{:?} {}", c.leg, c.laps.len());
        }
        if let Some(r) = self.app.run().and_then(|r| r.ride()) {
            return format!("{:?} {}", r.part, r.marks.len());
        }
        if let Some(f) = self.app.run().and_then(|r| r.flypast()) {
            return f.over.map_or("the fair", |(over, ..)| over.word()).into();
        }
        self.app.run().and_then(|r| r.low()).map_or(String::new(), |l| l.goal().0.into())
    }

    /// The page was hidden or lost the keyboard.
    pub fn pause(&mut self) {
        self.app.suspend();
    }

    /// Fly on, if that is what was going on when the page was paused.
    pub fn resume(&mut self) {
        self.app.resume();
    }

    /// What there is to hear, for the worklet. Ask after every picture, and after [`Game::pause`].
    pub fn heard(&self) -> Vec<f32> {
        self.app.heard().to_array().to_vec()
    }

    /// Settings to keep, once after each change.
    pub fn unsaved(&mut self) -> Option<String> {
        self.app.unsaved()
    }

    /// A photograph the player wants to keep, as a PNG file, once.
    pub fn picture(&mut self) -> Option<Vec<u8>> {
        let picture = self.screen.take_saved();
        if picture.is_some() {
            self.app.picture_saved(true);
        }
        picture
    }

    /// The jet at its best, in his own paint and the other pilot's. The pictures come from `prepare_pair`.
    pub fn jet(&mut self, near: &[u8], middle: &[u8], far: &[u8], color: &[u8], blue: &[u8], detail: &[u8]) -> Result<(), JsError> {
        load_jet(&mut self.screen, [near, middle, far], &[(Livery::Raptor, color), (Livery::Regular, blue)], detail)
    }

    /// The big aircraft, which are nobody's to fly: four models, then their colour and detail.
    pub fn heavies(&mut self, airlifter: &[u8], open: &[u8], tanker: &[u8], radar: &[u8], color: &[u8], detail: &[u8]) -> Result<(), JsError> {
        load_heavies_from(self.screen.renderer(), [airlifter, open, tanker, radar, color, detail]).map_err(failed)
    }

    pub fn cockpit(&mut self, model: &[u8], color: &[u8], detail: &[u8]) -> Result<(), JsError> {
        let renderer = self.screen.renderer();
        renderer.jets.load_cockpit(&renderer.gpu, &CockpitFiles { model, color, detail }).map_err(failed)?;
        self.app.cockpit_is_here();
        Ok(())
    }

    /// The files of an aircraft in the order of `craft_files`, its pictures from `prepare_pair`; or an empty list when
    /// they could not be fetched.
    pub fn craft(&mut self, which: usize, files: &Array) {
        let of = Craft::LATER[which];
        let came = files.length() as usize == of.files().len();
        let all = files.iter().map(|file| file.unchecked_into::<Uint8Array>().to_vec()).collect();
        self.screen.give(of, if came { Ok(CraftAssets { of, files: all }) } else { Err("its files did not come".into()) });
    }

    /// Make room for the land, a `draft` of the map or all of it. It is shown some seconds after the last of its
    /// parts, when all of it is on the graphics card, in place of any that came before. `roads` and `towns` may be
    /// empty. Returns where the sun is, for `prepare_land`.
    pub fn land(&mut self, draft: bool, scenery: Vec<u8>, roads: Vec<u8>, towns: Vec<u8>) -> Vec<f64> {
        let sun = self.app.conditions().sun;
        let arrival = Arrival::new(&self.screen.renderer().gpu, self.map, draft, !roads.is_empty(), sun);
        let built = (!roads.is_empty()).then_some([roads, towns]);
        let missing = arrival.count();
        self.coming = Some(Coming { missing, arrival, parts: VecDeque::new(), scenery, built, row: 0, draft });
        vec![sun.x, sun.y, sun.z]
    }

    /// One part of the land from `prepare_land`, in any order.
    #[wasm_bindgen(js_name = landPart)]
    pub fn land_part(&mut self, which: usize, bytes: Uint8Array) {
        if let Some(c) = &mut self.coming {
            c.missing -= 1;
            c.parts.push_back((which, bytes));
        }
    }

    /// The player has chosen to fly in another country. The settings to keep say where, and the page begins again.
    pub fn journey(&self) -> bool {
        self.app.bound_for().is_some()
    }

    /// Some of the land is still on its way.
    pub fn arriving(&self) -> bool {
        self.coming.is_some() || self.ready.is_some()
    }

    /// Before the first picture there is no previous view to hold or flight to wait for.
    /// Use the same upload and planting steps without advancing the simulation.
    #[wasm_bindgen(js_name = prepareDraft)]
    pub fn prepare_draft(&mut self) -> Result<(), JsError> {
        self.bring_in_land(true)
    }

    fn bring_in_land(&mut self, opening: bool) -> Result<(), JsError> {
        if std::mem::take(&mut self.empty) {
            self.app.bring_to_life(&self.screen.renderer().land);
        }
        if let Some((draft, grown)) = self.ready {
            return self.show_land(draft, grown, opening);
        }
        let Some(c) = &mut self.coming else { return Ok(()) };
        let gpu = &self.screen.renderer().gpu;
        // Nothing moves yet before the first picture, and all of it may come at once.
        let mut room = if opening { usize::MAX } else { BITE };
        while let Some((which, part)) = c.parts.front() {
            let row_bytes = c.arrival.row_bytes(*which).ok_or_else(|| failed("the land has a part too many"))?;
            let rows = part.length() as usize / row_bytes;
            let take = (room / row_bytes).min(rows - c.row);
            if take == 0 && rows > 0 {
                return Ok(());
            }
            if c.row == 0 {
                c.arrival.begin(gpu, *which, part.length() as usize);
            }
            let piece = part.subarray((c.row * row_bytes) as u32, ((c.row + take) * row_bytes) as u32).to_vec();
            c.arrival.give(gpu, *which, c.row, &piece);
            room -= piece.len();
            c.row += take;
            if c.row == rows {
                // On the graphics card, or in the program, and the page can have the room back.
                c.parts.pop_front();
                c.row = 0;
            }
        }
        if c.missing > 0 {
            return Ok(());
        }
        // It is all there.
        if let Some(c) = self.coming.take() {
            let renderer = self.screen.renderer();
            let built = c.built.as_ref().map(|[roads, towns]| [&roads[..], &towns[..]]);
            renderer.land.wait(&renderer.gpu, c.arrival, &c.scenery, built).map_err(failed)?;
            self.ready = Some((c.draft, None));
            log::info!("the land is all here");
        }
        Ok(())
    }

    /// Grow its trees where nobody sees it, a few with each picture, and then change over at a quiet moment: the last
    /// picture of what was there gives way to it.
    fn show_land(&mut self, draft: bool, grown: Option<Instant>, opening: bool) -> Result<(), JsError> {
        let (start, scene) = (Instant::now(), self.app.scene());
        let (eye, sun) = (scene.camera.eye, scene.light.sun);
        let renderer = self.screen.renderer();
        while renderer.land.grow(&renderer.gpu, eye, sun) {
            if !opening && start.elapsed().as_secs_f64() > GROWING {
                return Ok(());
            }
        }
        let grown = grown.unwrap_or(start);
        if self.ready == Some((draft, None)) {
            log::info!("the land has its trees");
        }
        self.ready = Some((draft, Some(grown)));
        if !opening && !self.app.calm(grown.elapsed().as_secs_f64()) {
            return Ok(());
        }
        self.ready = None;
        if !opening {
            self.screen.hold(&mut self.app);
        }
        let renderer = self.screen.renderer();
        renderer.land.change(&renderer.gpu);
        renderer.land.season.lamps = RUNWAY_LAMPS;
        let ground = Terrain::of(&renderer.land).ok_or_else(|| failed("the land has no ground"))?;
        self.app.land_arrives(Box::new(ground));
        // Nobody lives on a draft.
        self.empty = !draft;
        log::info!("the land has arrived");
        Ok(())
    }
}

/// The files that [`Game::craft`] takes for the helicopter, 0, the trainer, 1, or the small aeroplane, 2, by their names in the assets folder,
/// and which of them are the pictures of one skin: colour, detail, colour, detail.
#[wasm_bindgen]
pub fn craft_files(which: usize) -> Array {
    let of = Craft::LATER[which];
    let names: Array = of.files().iter().map(|f| JsValue::from_str(f.trim_start_matches("models/"))).collect();
    let skins: Array = of.skins().iter().flat_map(|(c, d)| [*c, *d]).map(|i| JsValue::from(i as u32)).collect();
    [names, skins].iter().collect()
}

fn load_jet(screen: &mut Screen, models: [&[u8]; 3], colors: &[(Livery, &[u8])], detail: &[u8]) -> Result<(), JsError> {
    let renderer = screen.renderer();
    let files = AircraftFiles { kinds: &[(JetKind::F22, models)], detail, colors };
    renderer.jets.load(&renderer.gpu, &files).map_err(failed)
}
