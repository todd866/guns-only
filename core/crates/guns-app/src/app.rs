//! Ties the pieces together, once for each picture.

use crate::camera::{Chase, View, camera, no_narrower, showing};
use crate::circuit::rotate_speed;
use crate::clock::Clock;
use crate::demo::Demo;
use crate::flight::{Begin, Flight, Intent};
use crate::glass::{self, Buttons, Glass};
use crate::hands::{Gate, Hands, Order};
use crate::helo_hands;
use crate::helo_play::{HeloPlay, Trip};
use crate::helo_view;
use crate::hud::{self, Card, Shown, Wait};
use crate::land::{Land, Watered};
use crate::menu::{Choice, Menu, Page, Reader};
use crate::settings::{LOUDEST, Settings};
use crate::sound::Sound;
use crate::thumb::{SPEED_START, Thumb};
use crate::timing::{Cost, Timing};
use guns_audio::{Cue, Heard};
use guns_core::frame::Leg;
use guns_core::{Device, DeviceInput, EventKind, Frame, V3, button, math};
use guns_flight::{Handling, steady_wind};
use guns_render::guns_life::{Ask, Country, Life, Picture, Sight};
use guns_render::guns_world::maps::CANYON;
use guns_render::land::Visitor;
use guns_render::overlay::HEIGHT;
use guns_render::{Camera, Overlay, Renderer, Scene, Seat, TimeOfDay, Weather};
use std::sync::Arc;

/// The sky of every flight.
pub const SKY: TimeOfDay = TimeOfDay::Evening;

/// And its weather. It does not change, so the clouds are grown once, before the first picture.
pub fn weather() -> Weather {
    SKY.weather(1)
}

/// How long a crash is looked at before the next flight begins by itself.
const CRASH_SECONDS: f64 = 1.4;
/// The same, when there is a reason to read.
const FAULT_SECONDS: f64 = 2.6;
/// How long a passing message stays.
const NOTE_SECONDS: f64 = 2.5;

/// White-out, as if through a wisp of cloud, while something large changes behind it.
#[derive(Clone, Copy, Debug, Default)]
struct Veil {
    closing: bool,
    /// 0 clear .. 1 nothing can be seen.
    thick: f64,
}

/// The first thing said, except on a phone.
const WHERE_HELP_IS: &str = "CONTROLS ARE IN THE PAUSE MENU";
/// How long a thumb flies before it is offered a second thing to do.
const SPEED_AFTER: f64 = 6.0;

/// The jet is lifted to at least this far above land that appears under it.
const CLEAR_OF_NEW_LAND: f64 = 200.0;

/// What the shell should do in return for a picture's worth of controls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feedback {
    /// The top level: let the system have the Back button.
    pub system_back: bool,
    /// Hold off the screen saver.
    pub keep_awake: bool,
    /// The timing display is up, and the system's own may join it.
    pub timing: bool,
    /// Paused: nothing to hear but the menu.
    pub quiet: bool,
    /// Heavy and light motor, 0..1.
    pub rumble: [f32; 2],
}

/// The helicopter's own files, which nobody waits for who does not fly it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Files {
    Away,
    Wanted,
    Coming,
    Here,
}

pub struct App {
    land: Box<dyn Land>,
    /// The same with its lakes and rivers, once there is land to live on.
    country: Option<Arc<dyn Country>>,
    life: Option<Life>,
    settings: Settings,
    unsaved: bool,
    menu: Menu,
    reader: Reader,
    gate: Gate,
    hands: Hands,
    clock: Clock,
    demo: Option<Demo>,

    flight: Flight,
    /// While it is the helicopter that is flown. The jet waits.
    helo: Option<HeloPlay>,
    before: Frame,
    now: Frame,
    /// Blended to the moment of the picture.
    shown: Frame,
    chase: Chase,
    /// The camera has jumped since the last picture was drawn.
    cut: bool,
    veil: Veil,
    seconds: f64,
    seen_at: f64,

    device: Device,
    /// The phone it is on, if it is on one.
    glass: Option<Glass>,
    /// Width of the picture over its height.
    shape: f64,
    /// Seconds that a thumb on glass has flown.
    slid: f64,
    card: Option<Card>,
    leaving: bool,
    sound: Sound,
    /// Where a flight begins, and where this one did. They differ while the player is choosing.
    begin: Begin,
    begun: Begin,
    /// The same for the helicopter. Nothing is the jet.
    trip: Option<Trip>,
    tripped: Option<Trip>,
    files: Files,
    wait: Option<Wait>,
    /// Shake of the last touchdown, dying away: 1 is a firm one.
    thump: f64,
    note: Option<(&'static str, f64)>,
    timing: Timing,
    machine: String,
}

impl App {
    /// `saved` is what [`App::unsaved`] last gave, or nothing.
    pub fn new(land: Box<dyn Land>, saved: &[u8], demo: bool) -> App {
        let settings = Settings::read(saved);
        let flight = Flight::new(settings.handling);
        let now = flight.frame(land.as_ref());
        App {
            land,
            country: None,
            life: None,
            settings,
            unsaved: false,
            menu: Menu::default(),
            reader: Reader::default(),
            gate: Gate::default(),
            hands: Hands::holding(now.player.throttle, settings.help),
            clock: Clock::default(),
            demo: demo.then(Demo::default),
            flight,
            helo: None,
            before: now.clone(),
            shown: now.clone(),
            now,
            chase: Chase::default(),
            cut: true,
            veil: Veil::default(),
            seconds: 0.0,
            seen_at: 0.0,
            device: Device::None,
            glass: None,
            shape: 16.0 / 9.0,
            slid: 0.0,
            card: None,
            leaving: false,
            sound: Sound::default(),
            begin: Begin::Air,
            begun: Begin::Air,
            trip: None,
            tripped: None,
            files: Files::Away,
            wait: None,
            thump: 0.0,
            note: Some((WHERE_HELP_IS, 3.5)),
            timing: Timing::default(),
            machine: String::new(),
        }
    }

    /// Offer the old game in the pause menu.
    pub fn offer_classic(&mut self) {
        self.menu.classic = true;
    }
    /// The player has asked for it.
    pub fn wants_classic(&self) -> bool {
        self.leaving
    }

    /// Look on from outside, for a first visit that has no cockpit to sit in yet. Not remembered.
    pub fn begin_outside(&mut self) {
        self.settings.view = View::Chase;
    }

    /// Name the graphics card, for the timing display.
    pub fn set_machine(&mut self, name: &str) {
        self.machine = name.to_owned();
    }

    /// It is played on glass, and this is how much there is.
    pub fn set_glass(&mut self, glass: Option<Glass>) {
        self.glass = glass;
    }

    /// The size of the picture, in anything.
    pub fn set_shape(&mut self, (width, height): (u32, u32)) {
        self.shape = f64::from(width.max(1)) / f64::from(height.max(1));
    }

    /// What the page's round buttons are for just now.
    pub fn buttons(&self) -> Buttons {
        if self.device != Device::Touch || self.menu.page != Page::Flying || self.crashed().is_some() {
            return Buttons::None;
        }
        if self.helo.is_some() {
            return Buttons::Height;
        }
        match self.now.approach.leg {
            _ if self.now.player.on_ground => Buttons::Power,
            Leg::Final => Buttons::GoAround,
            Leg::None if self.slid > SPEED_AFTER => Buttons::Speed,
            // Round the circuit the jet holds the speed each part is flown at.
            _ => Buttons::None,
        }
    }

    /// Width of the picture in the overlay's units.
    fn wide(&self) -> f32 {
        self.shape as f32 * HEIGHT
    }

    pub fn page(&self) -> Page {
        self.menu.page
    }
    pub fn frame(&self) -> &Frame {
        &self.shown
    }

    /// Move on to the moment the next picture will be seen. `shown_at` is in seconds, from any start.
    pub fn advance(&mut self, shown_at: f64, input: &DeviceInput) -> Feedback {
        let step = self.clock.advance(shown_at);
        let raw = match &mut self.demo {
            Some(demo) => demo.input(step.elapsed),
            None => *input,
        };
        self.see_device(&raw);
        let input = self.gate.pass(&raw, step.elapsed);
        let intent = self.obey(&input, &raw, step.elapsed);
        let at_sea = self.helo.as_ref().is_some_and(|h| h.sea().is_some());
        if self.menu.page != Page::Paused {
            for _ in 0..step.steps {
                let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                let next = match &mut self.helo {
                    Some(helo) => {
                        helo.step(&land);
                        helo.frame(&land)
                    }
                    None => {
                        self.flight.step(&intent, self.land.as_ref());
                        self.flight.frame(self.land.as_ref())
                    }
                };
                self.before = std::mem::replace(&mut self.now, next);
                if let Some(life) = self.life.as_mut().filter(|_| !at_sea) {
                    life.step(&self.now.player, self.now.time);
                    if self.helo.is_some() {
                        self.sound.stirred(life.happenings(), self.now.player.pos);
                    }
                }
                self.notice_events();
                match &self.helo {
                    Some(play) => self.sound.tick_helo(&self.now, &play.flight.helo),
                    None => self.sound.tick(&self.now),
                }
            }
            self.shown = Frame::blend(&self.before, &self.now, step.blend);
            match &mut self.helo {
                Some(helo) => helo.chase.follow(&self.shown.player, step.elapsed),
                None => self.chase.follow(&self.shown.player, step.elapsed),
            }
            if let Some(life) = self.life.as_ref().filter(|_| !at_sea) {
                self.shown.others.extend(life.taxiing(self.shown.time));
            }
            self.seconds += step.elapsed;
            let look = if self.flight.fault.is_some() || self.helo.is_some() { FAULT_SECONDS } else { CRASH_SECONDS };
            self.thump = (self.thump - 3.0 * step.elapsed).max(0.0);
            if self.crashed().is_some_and(|t| t > look) {
                self.restart();
            }
        }
        self.veil.thick =
            (self.veil.thick + if self.veil.closing { step.elapsed / 0.4 } else { -step.elapsed / 0.9 }).clamp(0.0, 1.0);
        self.hint(&input, step.elapsed);
        let waits = self.device == Device::Touch && self.slid == 0.0;
        self.note = self
            .note
            .map(|(words, left)| (words, if waits { left } else { left - step.elapsed }))
            .filter(|(_, left)| *left > 0.0);
        self.seen_at = shown_at;
        self.listen(self.menu.page != Page::Paused);
        self.feedback()
    }

    /// On glass the first words wait for a thumb, and then say what to do with it next.
    fn hint(&mut self, input: &DeviceInput, dt: f64) {
        if self.device == Device::Touch && self.now.approach.leg != Leg::None {
            // There is something more useful to say.
            self.note = self.note.filter(|(words, _)| ![WHERE_HELP_IS, glass::NEXT_HINT].contains(words));
        }
        if self.device != Device::Touch || self.menu.page != Page::Flying || input.touching == 0 {
            return;
        }
        if self.slid == 0.0 && self.note.is_some_and(|(words, _)| words == WHERE_HELP_IS) {
            self.note = Some((glass::NEXT_HINT, 5.0));
        }
        self.slid += dt;
    }

    /// What there is to hear now, for the synthesiser. Ask after every picture, and after [`App::suspend`].
    pub fn heard(&self) -> Heard {
        self.sound.heard()
    }

    /// Have something heard once.
    pub fn play(&mut self, cue: Cue) {
        self.sound.play(cue);
    }

    /// For a page of the story: be heard to be there, and not in the flight. See `guns_audio::Heard`.
    pub fn set_sound_scene(&mut self, scene: Option<Heard>) {
        self.sound.set_scene(scene);
    }

    fn listen(&mut self, playing: bool) {
        let ear = Some(self.camera()).filter(|(_, seat)| *seat == Seat::Outside).map(|(camera, _)| camera.eye);
        match &self.helo {
            Some(play) => {
                let flight = &play.flight;
                self.sound.listen_helo(self.seen_at, &self.shown, &flight.helo, flight.winch.running(), ear, playing, &self.settings);
            }
            None => self.sound.listen(self.seen_at, &self.shown, &self.flight.jet, ear, playing, &self.settings),
        }
    }

    /// Seconds since the end of whatever is being flown.
    fn crashed(&self) -> Option<f64> {
        self.helo.as_ref().map_or(self.flight.crashed, |h| h.flight.crashed)
    }

    fn picture_now(&self) -> Frame {
        match &self.helo {
            Some(helo) => helo.frame(self.land.as_ref()),
            None => self.flight.frame(self.land.as_ref()),
        }
    }

    /// The player waits for the helicopter's files. True once for each time they are asked for.
    pub fn wants_helicopter(&mut self) -> bool {
        let wanted = self.files == Files::Wanted;
        if wanted {
            self.files = Files::Coming;
        }
        wanted
    }

    /// The words that say so are on the screen, and a pause would not be noticed.
    pub fn waits_for_helicopter(&self) -> bool {
        self.wait == Some(Wait::Coming)
    }

    /// They are on the graphics card, or could not be had.
    pub fn helicopter_arrives(&mut self, came: bool) {
        self.files = if came { Files::Here } else { Files::Away };
        if self.wait.is_none() {
            return;
        }
        self.wait = (!came).then_some(Wait::Failed);
        if came {
            self.restart();
            self.go(Page::Flying, &DeviceInput::default());
        }
    }

    /// What is different about the place this flight is in. Give it to the renderer at each cut.
    pub fn set_the_scene(&self, renderer: &mut Renderer) {
        let helo = self.helo.as_ref();
        renderer.sea.level = helo.and_then(HeloPlay::sea);
        // Changing who is there replants the trees, which takes a moment. The same list again costs nothing.
        if let Err(e) = renderer.land.receive(&self.company()) {
            log::error!("nobody waits on the ground: {e}");
        }
    }

    /// Everybody who waits on the ground for this flight.
    pub fn company(&self) -> Vec<Visitor> {
        self.helo.as_ref().map(|h| h.flight.sortie().visitors()).unwrap_or_default()
    }

    /// Hide the picture, for [`App::land_arrives`]. True once nothing can be seen.
    pub fn veil(&mut self) -> bool {
        self.veil.closing = true;
        self.veil.thick >= 1.0
    }

    /// The land has come, and is drawn from now on. The flight goes on over it.
    pub fn land_arrives(&mut self, land: Box<dyn Land>) {
        self.land = land;
        self.veil.closing = false;
        let jet = &mut self.flight.jet;
        jet.pos.y = jet.pos.y.max(self.land.height(jet.pos.x, jet.pos.z) + CLEAR_OF_NEW_LAND);
        self.now = self.picture_now();
        self.before = self.now.clone();
        self.cut = true;
    }

    /// Let there be traffic, birds and the rest on the land that is there now.
    pub fn bring_to_life(&mut self, land: &guns_render::land::Land) {
        let Some(country) = land.country() else { return };
        let jet = self.now.player.pos;
        let near_ground = steady_wind(V3 { y: country.height(jet.x, jet.z) + 10.0, ..jet }) * 0.6;
        let mut life = Life::new(1, country.clone(), near_ground);
        // Some have their lamps on in the evening. Nobody needs them at noon.
        life.lamps = (1.6 - 5.0 * SKY.light().sun.y).clamp(0.0, 1.0) as f32;
        // No bird comes near anything that is landing or taking off.
        let [from, to] = [-9_000.0, CANYON.home().length + 6_000.0].map(|d| CANYON.home().point(d, 0.0));
        life.keep_birds_from([from.x, from.z], [to.x, to.z], 1_500.0);
        life.add_homes(land.homes());
        let home = CANYON.home();
        let point = |along: f64, across: f64| {
            let p = home.point(along, across);
            [p.x, p.z]
        };
        life.ask(&Ask::Airfield { taxiway: vec![point(760.0, 120.0), point(2_650.0, 120.0)], jets: 2, apron: point(720.0, 190.0), facing: home.heading() });
        life.people_round(jet);
        self.life = Some(life);
        self.country = Some(country);
    }

    /// Hand the renderer what lives in view of a display of this size.
    pub fn show_life(&mut self, display: (u32, u32), renderer: &mut Renderer) {
        let camera = self.camera().0;
        if self.helo.as_ref().is_some_and(|h| h.sea().is_some()) {
            return renderer.life.show(&Picture::default());
        }
        if let Some(life) = &mut self.life {
            let sight = Sight::new(camera.eye, camera.att, camera.fov_y, display.0 as f64 / display.1.max(1) as f64);
            renderer.life.show(life.picture(&sight, self.shown.time));
        }
    }

    /// Losing the controller in the air pauses the flight.
    fn see_device(&mut self, input: &DeviceInput) {
        let device = Device::from_u32(input.device);
        if device == self.device {
            return;
        }
        if device == Device::None {
            self.pause();
        } else {
            log::info!("now using {device:?}");
        }
        self.device = device;
    }

    fn obey(&mut self, input: &DeviceInput, raw: &DeviceInput, dt: f64) -> Intent {
        let rest = Intent::Thumb(Thumb { speed: SPEED_START, ..Default::default() });
        if let Some(helo) = &mut self.helo {
            helo.rest();
        }
        match self.menu.page {
            Page::Title => {
                if self.reader.read(input).choose {
                    self.restart();
                    self.go(Page::Flying, raw);
                }
                rest
            }
            // Nobody has touched anything yet: the jet flies itself.
            Page::Flying if self.device == Device::None => rest,
            Page::Flying if let Some(helo) = &mut self.helo => {
                for order in helo.read(input, dt) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying => {
                let (intent, orders) = self.hands.fly(input, &self.now, dt);
                for order in orders {
                    // After a landing a tap on that button is another, and anywhere else the menu as always.
                    let again = order == Order::Pause
                        && self.device == Device::Touch
                        && self.now.approach.grade.is_some()
                        && self.glass.is_some_and(|g| g.lands_again(self.wide(), input));
                    self.order(if again { Order::Again } else { order }, raw);
                }
                intent
            }
            Page::Paused if self.wait.is_some() => {
                let p = self.reader.read(input);
                // Back returns to the menu. So does a tap, or any press once there is nothing to wait for.
                if p.back || p.choose && (self.wait == Some(Wait::Failed) || self.device == Device::Touch) {
                    self.wait = None;
                    self.trip = self.tripped;
                }
                rest
            }
            Page::Paused
                if self.device == Device::Touch && self.card == Some(Card::Begin) && input.pressed & button::A != 0 =>
            {
                match self.glass.and_then(|g| g.line_at(self.wide(), glass::PLACES.len(), input)) {
                    Some(i) => {
                        self.play(Cue::Choose);
                        self.begin = glass::PLACES[i];
                        self.restart();
                        self.go(Page::Flying, raw);
                    }
                    None => {
                        self.play(Cue::Back);
                        self.card = None;
                    }
                }
                rest
            }
            Page::Paused if self.device == Device::Touch && self.card.is_none() && input.pressed & button::A != 0 => {
                let choices = self.menu.choices();
                let on = self.glass.and_then(|g| {
                    let i = g.line_at(self.wide(), choices.len(), input)?;
                    Some((choices[i], g.volume(&g.lines(self.wide(), choices.len())[i], self.wide(), input)))
                });
                match on {
                    Some((Choice::Sound, way)) if way != 0 => self.turn_volume(way > 0),
                    Some((choice, _)) => {
                        self.play(Cue::Choose);
                        self.choose(choice, raw);
                    }
                    // Beside the menu is the picture behind it, and a tap there goes back to it.
                    None => {
                        self.play(Cue::Back);
                        self.choose(Choice::Resume, raw);
                    }
                }
                rest
            }
            Page::Paused => {
                if input.keys_pressed & guns_core::key::R != 0 {
                    self.choose(Choice::Restart, raw);
                } else if self.card.is_some() {
                    // Any press puts the card away.
                    let p = self.reader.read(input);
                    if p.choose || p.back {
                        self.card = None;
                        self.play(Cue::Back);
                    }
                } else {
                    let p = self.reader.read(input);
                    let lit = self.menu.item;
                    if self.menu.lit() == Choice::Sound && p.left != p.right {
                        self.turn_volume(p.right);
                    } else if let Some(choice) = self.menu.press(p) {
                        self.play(if p.back { Cue::Back } else { Cue::Choose });
                        self.choose(choice, raw);
                    } else if self.menu.item != lit {
                        self.play(Cue::Move);
                    }
                }
                rest
            }
        }
    }

    fn order(&mut self, order: Order, raw: &DeviceInput) {
        match order {
            Order::Pause => {
                self.pause();
                self.play(Cue::Back);
                self.gate.close(raw);
            }
            Order::Restart => self.restart(),
            Order::Again if self.helo.is_some() => self.restart(),
            Order::Again if self.now.approach.grade.is_some() => {
                self.begin = if self.begin == Begin::Overhead { Begin::Overhead } else { Begin::StraightIn };
                self.restart();
            }
            Order::Again => {}
            Order::ChangeView => self.change_view(),
            Order::ChangeHandling => self.change_handling(),
            // The wheels are holding it up.
            Order::Gear if self.flight.rollout.is_some() => {}
            Order::Gear => {
                let down = !self.flight.jet.gear.down;
                self.flight.jet.gear.down = down;
                self.say(if down { "GEAR DOWN" } else { "GEAR UP" });
            }
            Order::Card => self.turn_card(Card::Controls),
            Order::Timing => {
                self.settings.timing = !self.settings.timing;
                self.unsaved = true;
            }
        }
    }

    fn choose(&mut self, choice: Choice, raw: &DeviceInput) {
        match choice {
            Choice::Resume => {
                // Choosing another place to begin and closing the menu is asking to begin there.
                if (self.begin, self.trip) != (self.begun, self.tripped) {
                    self.restart();
                }
                self.fly_on(raw);
            }
            Choice::Restart => {
                self.restart();
                self.fly_on(raw);
            }
            // From the helicopter it leads back to the jet, where it was left.
            Choice::Begin if self.trip.is_some() => self.trip = None,
            Choice::Helicopter if self.land.runway().is_some() => self.trip = Trip::after(self.trip),
            // A finger is shown all of them, and begins where it lands.
            Choice::Begin if self.land.runway().is_some() && self.device == Device::Touch && self.glass.is_some() => {
                self.card = Some(Card::Begin);
            }
            Choice::Begin if self.land.runway().is_some() => {
                self.begin = match self.begin {
                    Begin::Air => Begin::Runway,
                    Begin::Runway => Begin::Overhead,
                    Begin::Overhead => Begin::StraightIn,
                    Begin::StraightIn => Begin::Air,
                }
            }
            Choice::Begin | Choice::Helicopter => {
                // On a first visit to the web page the land comes after the flight has begun.
                self.say("THE LAND IS STILL ON ITS WAY");
                self.go(Page::Flying, raw);
            }
            Choice::Help if self.helo.is_some() => self.change_handling(),
            Choice::Help => {
                self.settings.help = !self.settings.help;
                self.hands.help = self.settings.help;
                self.unsaved = true;
            }
            Choice::Handling => self.change_handling(),
            Choice::View => self.change_view(),
            Choice::Sound => {
                // Turned right down and then switched on again, it has to be heard.
                self.settings.sound = self.settings.gain() == 0.0;
                self.settings.volume = self.settings.volume.max(1);
                self.unsaved = true;
            }
            Choice::Controls => self.turn_card(Card::Controls),
            Choice::Credits => self.turn_card(Card::Credits),
            Choice::Classic => self.leaving = true,
            Choice::End => {
                (self.begin, self.trip) = (Begin::Air, None);
                self.restart();
                self.go(Page::Title, raw);
            }
        }
    }

    /// Into the air, unless there is something to wait for first.
    fn fly_on(&mut self, raw: &DeviceInput) {
        if self.wait.is_none() {
            self.go(Page::Flying, raw);
        }
    }

    fn go(&mut self, page: Page, raw: &DeviceInput) {
        log::info!("{page:?}");
        // The title is seen from outside, and every other page from where the player left the camera.
        self.cut |= (page == Page::Title) != (self.menu.page == Page::Title);
        self.menu = Menu { page, item: 0, ..self.menu };
        self.gate.close(raw);
        self.reader = Reader::default();
        self.card = None;
    }

    fn turn_card(&mut self, card: Card) {
        self.card = if self.card == Some(card) { None } else { Some(card) };
    }

    /// Stop the flight where it is. The player starts it again.
    pub fn pause(&mut self) {
        self.menu.pause();
        self.reader = Reader::default();
    }

    /// The app is leaving the screen.
    pub fn suspend(&mut self) {
        self.pause();
        self.clock.forget();
        self.listen(false);
    }

    /// Begin what the player has chosen, or wait for it with the last flight standing still behind.
    fn restart(&mut self) {
        if self.trip.is_some() && self.files != Files::Here {
            self.wait = Some(Wait::Coming);
            if self.files == Files::Away {
                self.files = Files::Wanted;
            }
            return;
        }
        if let Some(life) = &mut self.life {
            life.restart();
        }
        self.flight = match self.land.runway() {
            Some(runway) => Flight::from(self.begin, self.settings.handling, &runway),
            None => Flight::new(self.settings.handling),
        };
        self.helo = self.trip.map(|trip| HeloPlay::new(trip.sortie(), self.settings.helicopter, self.land.as_ref()));
        self.menu.helicopter = self.helo.is_some();
        if self.helo.is_some() {
            // It has words of its own to begin with.
            self.note = None;
        }
        (self.begun, self.tripped) = (self.begin, self.trip);
        self.thump = 0.0;
        self.now = self.picture_now();
        self.before = self.now.clone();
        self.shown = self.now.clone();
        self.hands = Hands::holding(self.now.player.throttle, self.settings.help);
        self.chase = Chase::default();
        self.cut = true;
    }

    fn turn_volume(&mut self, up: bool) {
        let s = &mut self.settings;
        let now = if s.sound { s.volume } else { 0 };
        s.volume = if up { (now + 1).min(LOUDEST) } else { now.saturating_sub(1) };
        s.sound = true;
        self.unsaved = true;
        // As loud as the new volume.
        self.play(Cue::Move);
    }

    fn change_view(&mut self) {
        self.settings.view = match self.settings.view {
            View::Cockpit => View::Chase,
            View::Chase => View::Cockpit,
        };
        self.unsaved = true;
        self.cut = true;
    }

    fn change_handling(&mut self) {
        if let Some(helo) = &mut self.helo {
            helo.hands.help = helo_hands::next(helo.hands.help);
            self.settings.helicopter = helo.hands.help;
            self.unsaved = true;
            return self.say(hud::words::helicopter_help(self.settings.helicopter).1);
        }
        let (law, words) = match self.settings.handling {
            Handling::Original => (Handling::Corrected, "CORRECTED HANDLING"),
            Handling::Corrected => (Handling::Original, "ORIGINAL HANDLING"),
        };
        self.settings.handling = law;
        self.flight.jet.law = law;
        self.unsaved = true;
        self.say(words);
        log::info!("{law:?} handling");
    }

    fn say(&mut self, words: &'static str) {
        self.note = Some((words, NOTE_SECONDS));
    }

    fn notice_events(&mut self) {
        for event in &self.now.events {
            match event.kind {
                EventKind::CrashedGround | EventKind::CrashedWater if let Some(helo) = &self.helo => {
                    log::info!("the helicopter: {}", helo.fault().unwrap_or("lost"));
                }
                EventKind::CrashedGround => match self.flight.fault {
                    Some(fault) => log::info!("broke up on the runway: {}", fault.words()),
                    None => log::info!("hit the ground"),
                },
                EventKind::Touchdown => {
                    self.thump = event.strength as f64;
                    if let Some(t) = self.flight.rollout.and_then(|on| on.touchdown) {
                        let l = t.landing();
                        log::info!(
                            "down at {:.1} m/s, {:.0} m along, {:.0} m off the middle: {}, {}",
                            t.sink,
                            t.place.along,
                            t.place.cross,
                            l.grade,
                            l.reason
                        );
                    }
                }
                EventKind::Stopped => log::info!("stopped"),
                EventKind::GcasOn => log::info!("ground avoidance took the jet"),
                _ => {}
            }
        }
    }

    fn feedback(&self) -> Feedback {
        let flying = self.menu.page == Page::Flying;
        let jet = &self.shown.player;
        let shake = if self.helo.is_none() && self.flight.jet.buffet { 0.35 } else { 0.0 };
        let rumble = match self.crashed() {
            _ if !flying => [0.0; 2],
            Some(t) => [(1.0 - 2.0 * t).max(0.0) as f32; 2],
            None if self.thump > 0.0 => [self.thump.min(1.0) as f32; 2],
            None => [0.12 * jet.burner, shake * math::ramp(jet.g.abs(), 3.0, 8.0) as f32],
        };
        Feedback { system_back: self.menu.page == Page::Title, keep_awake: flying, timing: self.settings.timing, quiet: self.menu.page == Page::Paused, rumble }
    }

    /// Settings to keep, once after each change.
    pub fn unsaved(&mut self) -> Option<String> {
        std::mem::take(&mut self.unsaved).then(|| self.settings.write())
    }

    fn camera(&self) -> (Camera, Seat) {
        let (camera, seat) = match self.menu.page {
            Page::Title => showing(&self.shown.player, self.seconds),
            _ => self.camera_from(self.settings.view),
        };
        (no_narrower(camera, self.shape), seat)
    }

    fn camera_from(&self, view: View) -> (Camera, Seat) {
        match (&self.helo, view) {
            (Some(helo), View::Cockpit) => helo_view::cockpit(&self.shown.player, helo.hands.look),
            (Some(helo), View::Chase) => {
                (helo.chase.camera(&self.shown.player, helo.hands.look, &|at| helo.floor(self.land.as_ref(), at)), Seat::Outside)
            }
            (None, _) => camera(view, &self.shown.player, &self.chase, self.hands.look),
        }
    }

    /// One scene from each place the player can sit, to be drawn once while loading.
    pub fn rehearsal(&self) -> [Scene<'_>; 2] {
        [View::Cockpit, View::Chase].map(|view| self.scene_from(self.camera_from(view)))
    }

    /// Whether the picture about to be drawn is a cut from the last, once.
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    pub fn scene(&self) -> Scene<'_> {
        self.scene_from(self.camera())
    }

    fn scene_from(&self, (camera, seat): (Camera, Seat)) -> Scene<'_> {
        Scene { camera, seat, light: SKY.light(), weather: weather(), time: self.seconds, exposure: 1.0, frame: &self.shown }
    }

    pub fn overlay(&self, display: (u32, u32)) -> Overlay {
        hud::draw(
            &Shown {
                menu: &self.menu,
                frame: &self.shown,
                camera: self.camera().0,
                view: self.settings.view,
                settings: &self.settings,
                device: self.device,
                card: self.card,
                note: self.note.map(|(words, _)| match self.device {
                    Device::Touch if words == WHERE_HELP_IS => glass::FIRST_HINT,
                    _ => words,
                }),
                crashed: self.crashed(),
                fault: match &self.helo {
                    Some(helo) => helo.fault(),
                    None => self.flight.fault.map(|f| f.words()),
                },
                helo: self.helo.as_ref(),
                land: self.land.as_ref(),
                trip: self.trip,
                wait: self.wait,
                runway: self.land.runway(),
                landed: self.flight.rollout.and_then(|on| on.touchdown).and_then(|t| Some((self.flight.landing()?, t))),
                rotate: rotate_speed(&self.flight.jet),
                begin: self.begin,
                veil: self.veil.thick as f32,
                timing: self.settings.timing.then_some(&self.timing.last),
                machine: &self.machine,
                glass: self.glass,
            },
            display,
        )
    }

    /// Report what the last picture cost, for the timing display and the log.
    pub fn count(&mut self, gap: f64, cost: Cost) {
        if self.timing.count(gap, cost) {
            let s = self.timing.last;
            log::info!(
                "{:.1} pictures a second, longest gap {:.1} ms, work {:.2} ms (most {:.2}): think {:.2}, draw {:.2}; waited {:.2}",
                s.pictures_per_second,
                s.worst_gap,
                s.cost.think + s.cost.draw,
                s.worst_work,
                s.cost.think,
                s.cost.draw,
                s.cost.wait
            );
        }
    }
}
