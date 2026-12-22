//! Ties the pieces together, once for each picture.

use crate::camera::{Chase, View, camera, showing};
use crate::clock::Clock;
use crate::demo::Demo;
use crate::flight::{Flight, Intent};
use crate::hands::{Gate, Hands, Order};
use crate::hud::{self, Shown};
use crate::land::Land;
use crate::menu::{Choice, Menu, Page, Reader};
use crate::settings::Settings;
use crate::thumb::{SPEED_START, Thumb};
use crate::timing::{Cost, Timing};
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, EventKind, Frame, V3, math};
use guns_flight::Handling;
use guns_render::{Camera, Light, Overlay, Scene, Seat};

/// How long a crash is looked at before the next flight begins by itself.
const CRASH_SECONDS: f64 = 1.4;
/// How long a passing message stays.
const NOTE_SECONDS: f64 = 2.5;

/// What the shell should do in return for a picture's worth of controls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feedback {
    /// The top level: let the system have the Back button.
    pub system_back: bool,
    /// Hold off the screen saver.
    pub keep_awake: bool,
    /// The timing display is up, and the system's own may join it.
    pub timing: bool,
    /// Heavy and light motor, 0..1.
    pub rumble: [f32; 2],
}

pub struct App {
    land: Box<dyn Land>,
    settings: Settings,
    unsaved: bool,
    menu: Menu,
    reader: Reader,
    gate: Gate,
    hands: Hands,
    clock: Clock,
    demo: Option<Demo>,

    flight: Flight,
    before: Frame,
    now: Frame,
    /// Blended to the moment of the picture.
    shown: Frame,
    chase: Chase,
    seconds: f64,

    device: Device,
    card: bool,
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
            settings,
            unsaved: false,
            menu: Menu::default(),
            reader: Reader::default(),
            gate: Gate::default(),
            hands: Hands::default(),
            clock: Clock::default(),
            demo: demo.then(Demo::default),
            flight,
            before: now.clone(),
            shown: now.clone(),
            now,
            chase: Chase::default(),
            seconds: 0.0,
            device: Device::None,
            card: false,
            note: None,
            timing: Timing::default(),
            machine: String::new(),
        }
    }

    /// Name the graphics card, for the timing display.
    pub fn set_machine(&mut self, name: &str) {
        self.machine = name.to_owned();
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
        if self.menu.page != Page::Paused {
            for _ in 0..step.steps {
                self.flight.step(&intent, self.land.as_ref());
                self.before = std::mem::replace(&mut self.now, self.flight.frame(self.land.as_ref()));
                self.notice_events();
            }
            self.shown = Frame::blend(&self.before, &self.now, step.blend);
            self.chase.follow(&self.shown.player, step.elapsed);
            self.seconds += step.elapsed;
            if self.flight.crashed.is_some_and(|t| t > CRASH_SECONDS) {
                self.restart();
            }
        }
        self.note = self.note.map(|(words, left)| (words, left - step.elapsed)).filter(|(_, left)| *left > 0.0);
        self.feedback()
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
        match self.menu.page {
            Page::Title => {
                if self.reader.read(input).choose {
                    self.restart();
                    self.go(Page::Flying, raw);
                }
                rest
            }
            Page::Flying => {
                let (intent, orders) = self.hands.fly(input, &self.now.player, dt);
                for order in orders {
                    self.order(order, raw);
                }
                intent
            }
            Page::Paused => {
                if input.keys_pressed & guns_core::key::R != 0 {
                    self.choose(Choice::Restart, raw);
                } else if let Some(choice) = self.menu.press(self.reader.read(input)) {
                    self.choose(choice, raw);
                }
                rest
            }
        }
    }

    fn order(&mut self, order: Order, raw: &DeviceInput) {
        match order {
            Order::Pause => {
                self.pause();
                self.gate.close(raw);
            }
            Order::Restart => self.restart(),
            Order::ChangeView => self.change_view(),
            Order::ChangeHandling => self.change_handling(),
            Order::Gear => {
                let down = !self.flight.jet.gear.down;
                self.flight.jet.gear.down = down;
                self.say(if down { "GEAR DOWN" } else { "GEAR UP" });
            }
            Order::Card => self.card = !self.card,
            Order::Timing => {
                self.settings.timing = !self.settings.timing;
                self.unsaved = true;
            }
        }
    }

    fn choose(&mut self, choice: Choice, raw: &DeviceInput) {
        match choice {
            Choice::Resume => self.go(Page::Flying, raw),
            Choice::Restart => {
                self.restart();
                self.go(Page::Flying, raw);
            }
            Choice::Handling => self.change_handling(),
            Choice::View => self.change_view(),
            Choice::Controls => self.card = !self.card,
            Choice::End => {
                self.restart();
                self.go(Page::Title, raw);
            }
        }
    }

    fn go(&mut self, page: Page, raw: &DeviceInput) {
        log::info!("{page:?}");
        self.menu = Menu { page, item: 0 };
        self.gate.close(raw);
        self.reader = Reader::default();
        self.card = false;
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
    }

    fn restart(&mut self) {
        self.flight = Flight::new(self.settings.handling);
        self.now = self.flight.frame(self.land.as_ref());
        self.before = self.now.clone();
        self.shown = self.now.clone();
        self.hands = Hands::default();
        self.chase = Chase::default();
    }

    fn change_view(&mut self) {
        self.settings.view = match self.settings.view {
            View::Cockpit => View::Chase,
            View::Chase => View::Cockpit,
        };
        self.unsaved = true;
    }

    fn change_handling(&mut self) {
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
                EventKind::CrashedGround => log::info!("hit the ground"),
                EventKind::GcasOn => log::info!("ground avoidance took the jet"),
                _ => {}
            }
        }
    }

    fn feedback(&self) -> Feedback {
        let flying = self.menu.page == Page::Flying;
        let jet = &self.shown.player;
        let shake = if self.flight.jet.buffet { 0.35 } else { 0.0 };
        let rumble = match self.flight.crashed {
            _ if !flying => [0.0; 2],
            Some(t) => [(1.0 - 2.0 * t).max(0.0) as f32; 2],
            None => [0.12 * jet.burner, shake * math::ramp(jet.g.abs(), 3.0, 8.0) as f32],
        };
        Feedback { system_back: self.menu.page == Page::Title, keep_awake: flying, timing: self.settings.timing, rumble }
    }

    /// Settings to keep, once after each change.
    pub fn unsaved(&mut self) -> Option<String> {
        std::mem::take(&mut self.unsaved).then(|| self.settings.write())
    }

    fn camera(&self) -> (Camera, Seat) {
        match self.menu.page {
            Page::Title => showing(&self.shown.player, self.seconds),
            _ => camera(self.settings.view, &self.shown.player, &self.chase, self.hands.look),
        }
    }

    pub fn scene(&self) -> Scene<'_> {
        let (camera, seat) = self.camera();
        Scene {
            camera,
            seat,
            light: Light { sun: V3::from_heading(deg(245.0), deg(12.0)) },
            time: self.seconds,
            exposure: 1.0,
            frame: &self.shown,
        }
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
                card: self.card || self.menu.page == Page::Title,
                note: self.note.map(|(words, _)| words),
                crashed: self.flight.crashed,
                timing: self.settings.timing.then_some(&self.timing.last),
                machine: &self.machine,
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
