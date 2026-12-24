//! Ties the pieces together, once for each picture.

use crate::back::{self, Back, page::View as BackView};
use crate::bush::{self, Bush};
use crate::camera::{Chase, View, as_wide, camera, no_narrower, showing};
use crate::circuit::rotate_speed;
use crate::career::{ALBUM, Career};
use crate::clock::Clock;
use crate::couch::{Couch, News, PLACES, Party};
use crate::crew::{Banner, Crew};
use crate::comfort::{Desk, Moving, Reach, Row};
use crate::craft::Craft;
use crate::demo::Demo;
use crate::flight::{Begin, Flight, Intent};
use crate::glass::{self, Buttons, Glass};
use crate::hands::{Gate, Hands, Look, Order};
use crate::helo_hands;
use crate::helo_play::HeloPlay;
use crate::helo_view;
use crate::help::Ring;
use crate::teach::grip;
use crate::hud::{self, Card, Learn, Shown};
use crate::land::{Land, Watered};
use crate::inbox::Inbox;
use crate::props::Props;
use crate::inbox::office::{Did as Mailed, Office, Room};
use crate::choose::{Chooser, Line, Press};
use crate::menu::{Choice, Daily, Go, Menu, Page, Reader};
use crate::mission::camera_work::Snap;
use crate::mission::judge::head_toward;
use crate::mission::list::{self, Mission};
use crate::mission::page::{self, Button};
use crate::pair::Pair;
use crate::mission::trail::From;
use crate::mission::{Cue as Moment, Record, Run, Stage};
use crate::nordo::Nordo;
use crate::radio::{self, Radio};
use crate::runway::Runway;
use crate::scene::{Kind, Outcome, Scene};
use crate::settings::{LOUDEST, Settings, Steer};
use crate::struggle::Struggle;
use crate::when::{Conditions, SEPTEMBER_4, weather_over};
use crate::sound::Sound;
use crate::thumb::{SPEED_START, Thumb};
use crate::pads::{self, Pads};
use crate::remote::{self, End, Flags};
use crate::remote_art;
use crate::tilt::{Reading, Tilt};
use crate::tow::{self, Tow};
use crate::foot::day::{self, Step};
use crate::foot::errand::{self, Gives};
use crate::foot::{self, Foot};
use crate::quad::{self, Practice};
use crate::wheels::{self, Wheels, Which};
use crate::tower::{self, Tower, Waiting};
use crate::teach::caption::Hold;
use crate::teach::sofa::{self, Sofa};
use crate::teach::play::{self, Did, Seat as Sits};
use crate::teach::school::School;
use crate::teach::{Caption, Grip, Known};
use crate::timing::{Cost, Timing};
use crate::wing;
use guns_audio::{Cue, Heard};
use guns_core::frame::{WingPhase, HEAD, Leg};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{Device, DeviceInput, EventKind, Frame, Held, JetKind, V3, button, key, math, v3};
use guns_flight::{Handling, steady_wind};
use guns_render::guns_life::{Ask, Country, Life, Picture, Sight, Sky, What};
use guns_render::guns_world::{Map, maps};
use guns_render::overlay::HEIGHT;
use std::sync::Arc;
use guns_render::{Camera, Overlay, Renderer, Scene as Drawn, Seat, TimeOfDay, Weather};

/// The sky of every flight over the first map. The second has seasons: see [`crate::when`].
pub const SKY: TimeOfDay = TimeOfDay::Evening;

/// And its weather. It does not change, so the clouds are grown once, before the first picture.
pub fn weather() -> Weather {
    SKY.weather(1)
}

/// How long a crash is looked at before the next flight begins by itself.
const CRASH_SECONDS: f64 = 1.4;
/// The same, when there is a reason to read.
const FAULT_SECONDS: f64 = 2.6;
/// The same in a mission, where the next try is what matters.
const RETRY_SECONDS: f64 = 0.7;
/// How long a passing message stays.
const NOTE_SECONDS: f64 = 2.5;
/// How long the tower waits for somebody who has no button to answer with, seconds.
const ANSWERS: f64 = 1.6;

/// White-out, as if through a wisp of cloud, while something large changes behind it.
#[derive(Clone, Copy, Debug, Default)]
struct Veil {
    closing: bool,
    /// 0 clear .. 1 nothing can be seen.
    thick: f64,
}

/// After the first mission, while they fly on.
const MORE: &str = "MORE TO FLY IS IN THE MENU";
/// To somebody who joins while one person flies.
const TOGETHER: &str = "PLAYER 2 IS IN. Ⓐ: FLY THE HOIST TOGETHER";
/// The first thing said, except on a phone.
/// Pounds. Ours, for flying near home: a real pair comes with each day's briefing.
const JOKER: f64 = 5_000.0;
const BINGO: f64 = 3_000.0;
const WHERE_HELP_IS: &str = "CONTROLS ARE IN THE PAUSE MENU";
/// How long a thumb flies before it is offered a second thing to do.
const SPEED_AFTER: f64 = 6.0;

/// The jet is lifted to at least this far above land that appears under it.
const CLEAR_OF_NEW_LAND: f64 = 200.0;
/// Unless it is within this of the height of the land that was there before.
const SAME_LAND: f64 = 5.0;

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
    /// Heavy and light motor of the first person, 0..1, and of everybody else.
    pub rumble: [f32; 2],
    pub others: [[f32; 2]; PLACES - 1],
}

/// The files of an aircraft that not everybody flies: see [`Craft::files`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Files {
    Away,
    Wanted,
    Coming,
    Here,
}

/// A photograph to be developed: see [`guns_render::Darkroom`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposing {
    pub snap: Snap,
    /// Where it was taken from.
    pub eye: V3,
    /// Where it goes on the display.
    pub at: guns_render::darkroom::Rect,
}

/// A line of a menu, for a test: see [`App::told`].
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub name: String,
    /// What it stands at, if it is one that is turned.
    pub says: String,
    /// Where a finger finds it: left, top, right and bottom, on a picture 1080 high.
    pub area: Option<[f32; 4]>,
    pub lit: bool,
    /// The groups are 0 and what is in them 1.
    pub column: usize,
}

impl Told {
    /// How many lines down from the one that is lit, for keys and buttons.
    pub fn down_to(all: &[Told], name: &str) -> i32 {
        let to = all.iter().position(|t| t.name == name).unwrap_or_else(|| panic!("{name} is not there: {all:?}"));
        let from = all.iter().position(|t| t.lit && t.column == all[to].column).unwrap_or(to);
        to as i32 - from as i32
    }
    /// The middle of a line, on glass: across and up, -1..1.
    pub fn middle(all: &[Told], name: &str, wide: f32) -> [f32; 2] {
        let [l, t, r, b] = all.iter().find(|t| t.name == name).and_then(|t| t.area).unwrap_or_else(|| panic!("{name} is not there: {all:?}"));
        [(l + r) / wide - 1.0, 1.0 - (t + b) / guns_render::overlay::HEIGHT]
    }
}

/// Where somebody goes who leaves the mail: back to the menu, back to where he stood, or out of the door and on with the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterMail {
    Menu,
    Here,
    On,
}

pub struct App {
    land: Box<dyn Land>,
    /// Once there is land to live on.
    life: Option<Life>,
    /// Those in it who came with the mission.
    lodgers: Vec<u32>,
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
    /// While two people fly a jet each. The one jet waits.
    pair: Option<Pair>,
    /// What each of them has to try.
    sofa: Sofa,
    /// The same for the C-17, which never leaves the ground.
    back: Option<Box<Back>>,
    bush: Option<Box<Bush>>,
    /// And for two jets with one radio between them.
    nordo: Option<Box<Nordo>>,
    /// And for something on four wheels.
    wheels: Option<Box<Wheels>>,
    foot: Option<Box<Foot>>,
    quad: Option<Box<Practice>>,
    /// And for a jet that is towed.
    tow: Option<Box<Tow>>,
    /// By [`Craft`]. The jet's are always here.
    files: [Files; 4],
    /// What is flown when it is not the helicopter.
    craft: Craft,
    /// The land with its lakes and rivers, once there is any.
    country: Option<Arc<dyn Country>>,
    before: Frame,
    now: Frame,
    /// Blended to the moment of the picture.
    shown: Frame,
    chase: Chase,
    /// The camera has jumped since the last picture was drawn.
    cut: bool,
    veil: Veil,
    /// Seconds that the jet has flown on without a pull or a roll.
    steady: f64,
    seconds: f64,
    seen_at: f64,

    device: Device,
    couch: Couch,
    /// What everybody does in this picture, and what the rest of them do in a menu.
    party: [Option<DeviceInput>; PLACES],
    readers: [Reader; PLACES],
    /// Whoever last did something in the menu.
    chooser: usize,
    /// The phone it is on, if it is on one.
    glass: Option<Glass>,
    /// Width of the picture over its height.
    shape: f64,
    /// Seconds that a thumb on glass has flown.
    slid: f64,
    tilt: Tilt,
    /// Where a finger has the lever at the edge of the glass, 0..1, while it has it, and where it took it.
    slider: Option<(f64, f64)>,
    card: Option<Card>,
    /// The page of controls was asked for in the air, and the flight goes on when it is put away.
    peeking: bool,
    leaving: bool,
    pub career: Career,
    /// The mission going on. Without one the player just flies about.
    run: Option<Run>,
    /// A mission is waiting for the land to come.
    waiting: Option<&'static Mission>,
    /// Somebody is there. Until then the jet flies itself and the mission waits.
    touched: bool,
    /// Where the thumb has put the ring, for the picture.
    ring: Option<Ring>,
    /// Which of the buttons under a photograph is lit, and which page of the album is open.
    lit: usize,
    leaf: usize,
    /// The shell can keep a picture for the player.
    can_save: bool,
    save: bool,
    cues: Vec<Moment>,
    sound: Sound,
    /// Where a flight begins, and where this one did. They differ while the player is choosing.
    begin: Begin,
    /// How far round the pilot is looking of his own accord, at whoever he is flying beside.
    glance: f64,
    /// Shake of the last touchdown, dying away: 1 is a firm one.
    thump: f64,
    note: Option<(&'static str, f64)>,
    /// Whether a remote is held for play, and for how long it has been. And what is to be said of what happens by itself.
    held: (bool, f64),
    pads: Pads,
    flags: Flags,
    /// Seconds that the tower has waited for an answer.
    asked: f64,
    timing: Timing,
    machine: String,
    school: School,
    struggle: Struggle,
    /// How low the fuel was when anybody last said so: nothing, joker, bingo.
    told_fuel: u8,
    told_more: bool,
    desk: Option<Desk>,
    /// The page of things to fly, while it is open.
    /// The mail of a campaign, and the page it is read on while that is open.
    inbox: Inbox,
    /// What stands about today.
    props: Props,
    office: Option<Office>,
    /// What is flown or walked now is part of a day, and somebody has been told how it goes on.
    daily: bool,
    told_day: bool,
    after_mail: AfterMail,
    /// What is overheard in a truck.
    radio: Radio,
    elsewhere: Option<Chooser>,
    /// What was last flown, for that page to open at.
    flown: Option<Go>,
    /// Whoever is in the tower of the runway he is coming to, and a press of the button to talk to them.
    tower: Option<Tower>,
    talk: bool,
    /// The runway chosen to begin from, where that is not home.
    runway: Option<Runway>,
    /// What is to be flown as soon as there is land for it, which may be another country's.
    bound: Option<Go>,
    conditions: Conditions,
}

fn on_the_way(map: &Map) -> &'static str {
    if map.northern { "ALASKA IS ON ITS WAY" } else { "THE VALLEY IS ON ITS WAY" }
}

/// Who is about on the ground at home.
fn airfield(map: &Map) -> Ask {
    let home = map.home();
    if map.northern {
        // The taxiway south of the runway, and the long ramp beside it.
        return Ask::Airfield { taxiway: vec![[-34_760.0, -6_519.6], [-36_190.0, -6_541.3]], jets: 2, apron: [-36_320.0, -6_650.0], facing: home.heading() };
    }
    let point = |along: f64, across: f64| {
        let p = home.point(along, across);
        [p.x, p.z]
    };
    Ask::Airfield { taxiway: vec![point(760.0, 120.0), point(2_650.0, 120.0)], jets: 2, apron: point(720.0, 190.0), facing: home.heading() }
}

/// Degrees that a compass is off the map's north round Anchorage.
const COMPASS_OFF: f64 = 15.0;

/// The tower of this runway. Most small fields have nobody in one, Palmer among them.
fn tower_of(map: &Map, runway: &Runway) -> Option<Tower> {
    let strips = map.runways.iter().flat_map(|r| [*r, r.other_way()]);
    let strip = strips.into_iter().find(|r| ["Home", "Elmendorf"].contains(&r.field) && Runway::from(r) == *runway)?;
    let wind = steady_wind(runway.threshold);
    let from = to_deg(wind.heading()) + 180.0 - if map.northern { COMPASS_OFF } else { 0.0 };
    let from = (from / 10.0).round().rem_euclid(36.0) as u32 * 10;
    Some(Tower::new("Lodger One Two", strip.field, strip.names[0], tower::wind(from, (wind.length() / KT).round() as u32)))
}

fn asks_for_controls(input: &DeviceInput, device: Device) -> bool {
    input.keys_pressed & key::TAB != 0 || device == Device::Pad && input.pressed & button::OPTIONS != 0
}

/// Traffic stops short of somebody who drives about, and of whatever stands on a road round here. How near somebody is who hoots.
fn give_way(life: Option<&mut Life>, props: &Props, somebody: Option<V3>, here: V3) -> Option<f64> {
    let all: Vec<V3> = somebody.into_iter().chain(props.barred(here, 900.0)).collect();
    life.filter(|_| !all.is_empty()).and_then(|l| l.give_way(&all, guns_core::DT))
}

impl App {
    /// `saved` is what [`App::unsaved`] last gave, or nothing.
    pub fn new(land: Box<dyn Land>, saved: &[u8], demo: bool) -> App {
        let mut settings = Settings::read(saved);
        if saved.is_empty() {
            // The first thing anybody wants to see is the jet.
            settings.view = View::Chase;
        }
        let mut school = School::read(saved);
        let since = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
        school.teacher.known.plays_on(since.map_or(0, |t| (t.as_secs() / 86_400) as u32));
        // The demo shows an ordinary flight.
        // Lessons and missions are all over the first map.
        let north = land.map().northern;
        let conditions = settings.when.conditions(land.map());
        let bound = settings.over.filter(|go| !demo && go.map() == land.map());
        let first = if demo || north || bound.is_some() { None } else { school.begin(settings.handling, None, land.as_ref()) };
        let learning = first.is_some();
        let flight = first.unwrap_or_else(|| Flight::over(land.map(), settings.handling));
        if demo {
            school.teacher.known.pilot = true;
        }
        let mut now = flight.frame(land.as_ref());
        school.join(&mut now, land.as_ref());
        let mut app = App {
            land,
            life: None,
            lodgers: Vec::new(),
            settings,
            unsaved: false,
            menu: Menu::default(),
            reader: Reader::default(),
            gate: Gate::default(),
            hands: Hands::holding(now.player.throttle, settings.help, settings.easy),
            clock: Clock::default(),
            demo: demo.then(Demo::default),
            flight,
            helo: None,
            pair: None,
            sofa: Sofa::default(),
            back: None,
            bush: None,
            nordo: None,
            wheels: None,
            foot: None,
            quad: None,
            tow: None,
            files: [Files::Here, Files::Away, Files::Away, Files::Away],
            craft: Craft::Raptor,
            country: None,
            before: now.clone(),
            shown: now.clone(),
            now,
            chase: Chase::default(),
            cut: true,
            veil: Veil::default(),
            steady: 0.0,
            seconds: 0.0,
            seen_at: 0.0,
            device: Device::None,
            couch: Couch::default(),
            party: [None; PLACES],
            readers: Default::default(),
            chooser: 0,
            glass: None,
            shape: 16.0 / 9.0,
            slid: 0.0,
            tilt: Tilt::default(),
            slider: None,
            card: None,
            peeking: false,
            leaving: false,
            career: Career::read(saved),
            run: None,
            waiting: None,
            touched: false,
            ring: None,
            lit: 0,
            leaf: 0,
            can_save: false,
            save: false,
            cues: Vec::new(),
            sound: Sound::default(),
            begin: Begin::Air,
            glance: 0.0,
            thump: 0.0,
            // The first flight has better things to say.
            note: if learning { None } else { Some((WHERE_HELP_IS, 3.5)) },
            held: (false, f64::MAX),
            pads: Pads::default(),
            flags: Flags::default(),
            asked: 0.0,
            timing: Timing::default(),
            machine: String::new(),
            school,
            struggle: Struggle::default(),
            told_fuel: 0,
            told_more: false,
            desk: None,
            elsewhere: None,
            inbox: Inbox::read(saved, Vec::new(), true),
            props: Props::default(),
            office: None,
            radio: Radio::read(saved),
            daily: false,
            told_day: false,
            after_mail: AfterMail::Menu,
            flown: None,
            tower: None,
            talk: false,
            runway: None,
            bound: None,
            conditions,
        };
        #[cfg(not(target_arch = "wasm32"))]
        app.give_mail(crate::inbox::SAMPLE);
        if bound.is_some() {
            app.school.dismiss();
            app.bound = bound;
            app.set_out();
        } else if !demo && !learning {
            app.begin_mission(app.first_here());
        }
        app
    }

    /// Fly a mission from its beginning, as soon as there is land to fly it over. False when there is none
    /// by that name.
    pub fn begin_mission(&mut self, id: &str) -> bool {
        let Some(mission) = list::find(id) else { return false };
        if *self.land.map() != *mission.map {
            // The shell sees this in `bound_for`, and brings that country.
            (self.run, self.bound) = (None, None);
            self.waiting = Some(mission);
            self.settings.over = Go::of_mission(id);
            self.unsaved = true;
            self.note = Some((on_the_way(mission.map), 60.0));
            return true;
        }
        if !self.land.is_whole() {
            self.waiting = Some(mission);
            self.note = Some((on_the_way(mission.map), 20.0));
            return true;
        }
        if !self.is_here(mission.craft) {
            self.waiting = Some(mission);
            self.note = Some((mission.craft.on_its_way(), 60.0));
            return true;
        }
        (self.waiting, self.runway) = (None, None);
        self.note = None;
        self.craft = mission.craft;
        self.school.dismiss();
        self.bound = None;
        if let Some(go) = Go::of_mission(id) {
            self.is_flown(go);
        }
        self.conditions = mission.conditions();
        if !mission.light[0].is_empty() {
            self.career.light = mission.id;
        }
        self.run = Some(Run::new(mission, self.land.as_ref(), self.conditions.light(), &mut self.career));
        self.menu = Menu { page: Page::Flying, item: 0, ..self.menu };
        self.settle_in();
        self.begin_pass();
        true
    }

    /// Whoever the mission has living there comes, and whoever the last one had goes.
    fn settle_in(&mut self) {
        let Some(life) = &mut self.life else { return };
        life.send_home(&std::mem::take(&mut self.lodgers));
        if let Some(sky) = &mut life.sky {
            sky.closed = self.run.as_ref().map_or_else(Vec::new, |r| r.mission.quiet());
        }
        if let Some(run) = &self.run {
            self.lodgers = (run.mission.life)().iter().map(|ask| life.ask(ask)).collect();
        }
    }

    /// Three miles out, with somebody to say what to do. Whoever has learned it all begins again.
    pub fn learn_to_land(&mut self) {
        let known = &mut self.school.teacher.known;
        (known.pilot, known.landings) = (false, known.landings % crate::teach::landing::LESSONS);
        self.settings.help = true;
        self.begin = Begin::Overhead;
        self.fly_free();
    }

    /// Fly about in the jet with nothing to do.
    pub fn fly_free(&mut self) {
        self.craft = Craft::Raptor;
        self.fly_about();
    }

    fn fly_about(&mut self) {
        (self.run, self.waiting, self.runway, self.helo) = (None, None, None, None);
        self.nothing_beside();
        self.conditions = self.settings.when.conditions(self.land.map());
        self.restart();
    }

    /// Put the jet where the mission begins.
    fn begin_pass(&mut self) {
        let Some(run) = &mut self.run else { return };
        let start = run.mission.start;
        let clear = self.land.height(start.at[0], start.at[1]) + 30.0;
        let pos = v3(start.at[0], start.height.max(clear), start.at[1]);
        let mut flight = Flight::begin(self.settings.handling, pos, V3::from_heading(deg(start.heading), 0.0), start.knots * KT);
        flight.damp = start.damp;
        if self.craft == Craft::Swift {
            flight = flight.in_the_trainer();
        }
        run.begin(&mut flight);
        self.fly_on(flight);
    }

    /// When it is, and what the weather does. A mission may set its own.
    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }
    pub fn set_conditions(&mut self, conditions: Conditions) {
        self.conditions = conditions;
    }

    /// What happened in the mission so far, or at its end.
    pub fn record(&self) -> Option<&Record> {
        self.run.as_ref().map(|r| &r.record)
    }
    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }
    /// Where a thumb has put the ring: compass heading and climb.
    pub fn ring(&self) -> Option<(f64, f64)> {
        self.ring.map(|r| (r.heading, r.climb))
    }
    /// What has happened since this was last asked.
    pub fn take_cues(&mut self) -> Vec<Moment> {
        std::mem::take(&mut self.cues)
    }

    /// The shell can put a picture where the player will find it: offer that.
    pub fn offer_saving(&mut self) {
        self.can_save = true;
    }
    /// Whether the player has just asked for that.
    pub fn take_save(&mut self) -> bool {
        std::mem::take(&mut self.save)
    }
    pub fn picture_saved(&mut self, well: bool) {
        self.say(if well { "SAVED" } else { "IT WOULD NOT SAVE" });
    }

    /// Where the camera will jump to next, as far as anybody can tell, and how hurriedly to get that place
    /// ready: while flying, the photographer's hill, and while looking at a photograph the beginning of the
    /// next pass.
    pub fn next_eye(&self) -> Option<(V3, usize)> {
        if let Some(Scene::Snow(s)) = self.helo.as_ref().and_then(|h| h.scene.as_ref()) {
            return Some((s.next(), 1));
        }
        let run = self.run.as_ref()?;
        match run.stage {
            Stage::Fly => Some((run.eye().or_else(|| run.next_stand())?, 1)),
            _ if run.is_live() => None,
            _ => {
                let start = run.mission.start;
                Some((v3(start.at[0], start.height, start.at[1]), 5))
            }
        }
    }

    /// Where the sun will stand if the player goes on to what is offered: under a photograph or in the menu there
    /// is time to get the hills' shadows ready for it.
    pub fn next_sun(&self) -> Option<V3> {
        let next = match self.menu.page {
            Page::Viewing => self.next_light(),
            Page::Paused if self.elsewhere.is_some() => self.mission_of(Go::Photographs).and_then(list::find),
            _ => None,
        };
        next.filter(|m| m.map == self.land.map()).map(|m| m.conditions().sun)
    }

    /// Trails high up, for the renderer.
    pub fn trails(&self) -> impl Iterator<Item = guns_render::TrailPoint> {
        self.run.as_ref().into_iter().flat_map(|r| r.trails())
    }

    /// Who and what should be standing on the ground.
    pub fn company(&self) -> &[guns_render::land::Visitor] {
        if let Some(helo) = &self.helo {
            return &helo.visitors;
        }
        if let Some(back) = &self.back {
            return &back.visitors;
        }
        if let Some(tow) = &self.tow {
            return &tow.visitors;
        }
        if let Some(nordo) = &self.nordo {
            return &nordo.visitors;
        }
        match self.menu.page {
            Page::Album => self.career.album.get(self.leaf).and_then(|k| list::find(&k.mission)).map_or(&[], |m| m.company),
            _ => self.run.as_ref().map_or(&[], |r| r.company()),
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

    pub fn glass(&self) -> Option<Glass> {
        self.glass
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
        if self.nordo.is_some() {
            return Buttons::None;
        }
        if self.quad.is_some() {
            return Buttons::Height;
        }
        if let Some(foot) = &self.foot {
            return if foot.drives { Buttons::Speed } else { Buttons::None };
        }
        if self.wheels.is_some() || self.tow.as_ref().is_some_and(|t| t.drives() && t.stage == tow::Stage::Towing) {
            return Buttons::Speed;
        }
        if let Some(back) = &self.back {
            return if back.drives() && back.stage == back::Stage::Backing { Buttons::Speed } else { Buttons::None };
        }
        if let Some(bush) = &self.bush {
            // While the watch is what matters, a tap is all there is.
            return if (bush::Stage::Wheel..=bush::Stage::Away).contains(&bush.stage) && bush.stage != bush::Stage::Decide { Buttons::Speed } else { Buttons::None };
        }
        if self.is_tilted() {
            return if self.helo.is_some() { Buttons::TiltedHelicopter } else { Buttons::Tilted };
        }
        if self.helo.is_some() {
            return Buttons::Height;
        }
        if !self.settings.easy {
            // A lesson offers it when it asks for it.
            return if self.school.listens() && !self.school.wants_speed() { Buttons::None } else { Buttons::Lever };
        }
        match self.now.approach.leg {
            // A lesson offers them when it asks for them.
            _ if self.school.listens() => if self.school.wants_speed() { Buttons::Speed } else { Buttons::None },
            _ if self.run.is_some() => Buttons::Speed,
            _ if self.now.player.on_ground => Buttons::Power,
            Leg::Final => Buttons::GoAround,
            Leg::None if self.slid > SPEED_AFTER => Buttons::Speed,
            // Round the circuit the jet holds the speed each part is flown at.
            _ => Buttons::None,
        }
    }

    /// Width of the picture in the overlay's units.
    pub fn wide(&self) -> f32 {
        self.shape as f32 * HEIGHT
    }

    pub fn page(&self) -> Page {
        self.menu.page
    }
    pub fn frame(&self) -> &Frame {
        &self.shown
    }

    /// Everything that is held in front of the screen, for everybody who plays: see [`Couch`].
    pub fn advance_all(&mut self, shown_at: f64, held: &[Held]) -> Feedback {
        let dt = (shown_at - self.seen_at).clamp(0.0, 0.1);
        let held = self.pads.tidy(held, &self.settings.comfort.faces, self.menu.page == Page::Flying, dt);
        self.settings.comfort.turned = self.settings.comfort.faces.contains(&Some(self.couch.model(self.chooser)));
        let party = self.couch.sort(&held, self.takes_two(), dt);
        let mut party = party;
        for hand in party.hands.iter_mut().flatten() {
            *hand = self.as_held(hand);
        }
        let first = self.meet(party);
        self.advance(shown_at, &first)
    }

    /// Upright in a menu and sideways in play, which is where a remote has to be turned for whoever holds it.
    fn as_held(&self, input: &DeviceInput) -> DeviceInput {
        if self.in_play() { remote::sideways(input, self.settings.comfort.ring) } else { *input }
    }
    fn in_play(&self) -> bool {
        matches!(self.menu.page, Page::Flying | Page::Viewing)
    }
    /// What the remote's middle and Play/Pause mean now: a little for somebody about to land or beside somebody else.
    fn wants_little(&self) -> bool {
        let f = &self.now;
        let beside = matches!(f.wing.phase, WingPhase::Settled | WingPhase::Overshot) || f.wing.phase == WingPhase::Closing && f.wing.distance < 1_500.0;
        let round = !matches!(f.approach.leg, Leg::None | Leg::Away | Leg::LineUp | Leg::Roll | Leg::Rotate);
        let run = self.run.as_ref().is_some_and(|r| r.rejoin().is_some() || r.trail().is_some() || r.closed().is_some());
        !f.player.on_ground && (beside || round || run)
    }
    /// He flies about by himself, and there is a runway.
    fn may_go_home(&self) -> bool {
        let f = &self.now;
        self.run.is_none() && self.helo.is_none() && !self.is_aside() && !self.school.speaking() && !f.player.on_ground && f.player.alive && f.approach.leg == Leg::None && self.flight.runway().is_some()
    }
    /// Whether what the middle does to the speed is worth a word by the number.
    fn speaks_of_boost(&self) -> bool {
        self.device == Device::Remote && !self.is_aside() && self.helo.is_none() && !self.now.player.on_ground && self.crashed().is_none()
    }
    /// Turn the remote when a menu opens or closes, and say what the aircraft has done by itself.
    fn mind_the_remote(&mut self, dt: f64) {
        let play = self.in_play();
        self.held.1 += dt;
        if self.device != Device::Remote {
            self.held = (play, f64::MAX);
            return;
        }
        if self.held.0 != play || self.held.1 == f64::MAX {
            self.held = (play, 0.0);
        }
        if self.is_aside() || self.helo.is_some() || self.menu.page != Page::Flying || self.crashed().is_some() {
            return self.flags.forget();
        }
        self.hands.little = self.wants_little();
        let jet = &self.now.player;
        let did = remote::Did {
            wheels: self.flight.jet.gear.down,
            brake: !jet.on_ground && jet.surfaces.brake > 0.3,
            stopping: self.now.approach.leg == Leg::RollOut && self.flight.rollout.is_some(),
            little: self.hands.boost.little,
        };
        if let Some(words) = self.flags.watch(did, self.note.is_none(), dt) {
            self.note = Some((words, remote::FLAG));
            if [remote::FREE, remote::SMALL].contains(&words) {
                // The wheels and the brake can be heard by themselves.
                self.play(Cue::Bing);
            }
        }
    }

    /// The controller's place on the couch, if it has one.
    pub fn place_of(&self, id: u32) -> Option<usize> {
        self.couch.place_of(id)
    }
    /// What the first person holds, which the words on the screen go by.
    pub fn device(&self) -> Device {
        self.device
    }
    pub fn couch(&self) -> &Couch {
        &self.couch
    }

    /// What is being flown, or waited for, has something for a second person to do. A scene for two says so here; what each
    /// person does is then in `party`, by place, for as long as their controller works.
    fn takes_two(&self) -> bool {
        self.helo.as_ref().is_some_and(HeloPlay::takes_two) || self.is_shared() || self.pair.is_some() || self.bound.is_some_and(Go::takes_two)
    }
    /// One picture for two people, beside the jet, which waits.
    fn is_shared(&self) -> bool {
        self.back.is_some() || self.nordo.is_some() || self.tow.is_some()
    }
    /// Something with rules of its own is on, and the jet waits.
    fn is_aside(&self) -> bool {
        self.is_shared() || self.wheels.is_some() || self.foot.is_some() || self.quad.is_some() || self.bush.is_some() || self.pair.is_some()
    }
    fn nothing_beside(&mut self) {
        (self.back, self.nordo, self.bush, self.pair, self.wheels, self.foot, self.quad, self.tow) = (None, None, None, None, None, None, None, None);
    }

    /// Let the others in, and work out what the first person does. In a menu that is what anybody does.
    fn meet(&mut self, party: Party) -> DeviceInput {
        for news in &party.news {
            log::info!("{news:?}");
            if let News::Joined(_) = news {
                self.play(Cue::Choose);
                let waits = self.is_shared() || self.pair.is_some() || self.bound.is_some_and(Go::takes_two);
                match &mut self.helo {
                    Some(helo) if helo.takes_two() => {
                        helo.becomes_a_crew();
                        self.menu.crew = true;
                    }
                    _ if waits => {}
                    _ => self.note = Some((TOGETHER, 9.0)),
                }
            }
        }
        let people = std::array::from_fn(|i| i == 0 || self.couch.has(i));
        if let Some(crew) = self.helo.as_mut().and_then(|h| h.crew.as_mut()) {
            crew.meet(people);
            for news in &party.news {
                match *news {
                    News::Lost(i) => crew.tell(Banner::Lost(i)),
                    News::Back(i) => crew.tell(Banner::Back(i)),
                    News::Joined(_) => {}
                }
            }
        }
        if let Some(pair) = &mut self.pair {
            pair.meet(people);
            for news in &party.news {
                match *news {
                    News::Lost(_) => self.note = Some(("CONTROLLER LOST. THE COMPUTER FLIES THAT ONE", 5.0)),
                    News::Back(_) | News::Joined(_) => self.note = None,
                }
            }
        }
        if let Some(back) = &mut self.back {
            back.meet(people, party.hands.map(|h| h.is_some()));
        }
        if let Some(tow) = &mut self.tow {
            tow.meet(people, party.hands.map(|h| h.is_some()));
        }
        if let Some(nordo) = &mut self.nordo {
            nordo.meet(people, party.hands.map(|h| h.is_some()));
        }
        self.menu.several = self.couch.people() > 1;
        let crewed = self.helo.as_ref().is_some_and(|h| h.crew.is_some()) || self.is_shared() || self.pair.is_some();
        let anybody = party.hands.iter().any(Option::is_some);
        let mut first = match party.hands[0] {
            Some(input) => input,
            // The others play on, and the computer does what the first one did.
            None if anybody && crewed => DeviceInput { device: self.device as u32, ..Default::default() },
            None => DeviceInput::default(),
        };
        if self.menu.page == Page::Flying {
            if party.menu {
                // What it says about a person is about whoever opened it.
                let opened = |i: &DeviceInput| i.pressed & button::MENU != 0 || i.keys_pressed & guns_core::key::ESCAPE != 0;
                self.chooser = party.hands.iter().position(|h| h.as_ref().is_some_and(opened)).unwrap_or(0);
                self.pause();
                self.play(Cue::Back);
            } else if self.note.is_some_and(|(words, _)| words == TOGETHER) && party.hands[1..].iter().flatten().any(|i| i.pressed & (button::A | button::CLICK) != 0 || i.keys_pressed & guns_core::key::ENTER != 0) {
                self.note = None;
                self.fly_to(if self.helo.is_some() { Go::Crew } else { Go::Pair }, &first);
            }
        } else {
            if in_menu(&first) {
                self.chooser = 0;
            }
            for i in 1..PLACES {
                let Some(input) = party.hands[i] else { continue };
                let p = self.readers[i].read(&input);
                let bits = [(p.up, button::UP), (p.down, button::DOWN), (p.left, button::LEFT), (p.right, button::RIGHT), (p.choose, button::A), (p.back, button::MENU)];
                let pressed = bits.iter().filter(|(on, _)| *on).fold(0, |all, (_, b)| all | b);
                if pressed != 0 {
                    self.chooser = i;
                }
                first.pressed |= pressed;
            }
        }
        self.party = party.hands;
        for news in &party.news {
            // The press that sits somebody down does nothing else.
            if let News::Joined(i) = *news && let Some(input) = &mut self.party[i] {
                input.pressed &= !button::OPTIONS;
            }
        }
        first
    }

    /// Put out what stands about today, if the day or what has been done in it is another than it was.
    fn lay_out(&mut self) {
        if *self.land.map() == maps::ALASKA && self.props.lay_out(&self.inbox, self.land.as_ref()) {
            self.land.stand(self.props.tall());
            self.stand_among();
        }
    }
    /// Tell whoever could run into it.
    fn stand_among(&mut self) {
        if *self.land.map() != maps::ALASKA {
            return;
        }
        let all = || wheels::parked_without(self.props.missing()).into_iter().chain(self.props.solids()).collect();
        if let Some(wheels) = &mut self.wheels {
            wheels.stand_among(all());
        } else if let Some(foot) = &mut self.foot {
            foot.stand_among(all());
        } else if let Some(quad) = &mut self.quad {
            let at = quad.room.at;
            quad.room.stand_among(self.props.blocks(at, 450.0));
        }
    }

    /// Move on to the moment the next picture will be seen. `shown_at` is in seconds, from any start. For one person with
    /// one thing in their hands; [`App::advance_all`] is for everybody.
    pub fn advance(&mut self, shown_at: f64, input: &DeviceInput) -> Feedback {
        let step = self.clock.advance(shown_at);
        let raw = match &mut self.demo {
            Some(demo) => demo.input(step.elapsed),
            None => *input,
        };
        let raw = self.as_held(&raw);
        self.see_device(&raw);
        self.mind_the_remote(step.elapsed);
        self.lay_out();
        self.ask_how_to_steer();
        let mut raw = self.tilted(raw);
        if self.wakes_tilt() && self.menu.page == Page::Flying {
            // This tap lets the page ask for the sensors. It is not for the menu as well.
            raw.pressed &= !button::A;
        }

        let input = self.gate.pass(&self.settings.comfort.settle(&raw), step.elapsed);
        self.watch_hands(&input, step.elapsed);
        let intent = if self.asks_for_controls(&raw) { self.show_controls(&raw); Intent::Thumb(Thumb { speed: SPEED_START, ..Default::default() }) } else { self.obey(&input, &raw, step.elapsed) };
        self.offer_easy(&intent, step.elapsed);
        let jet = &self.now.player;
        self.steady = if (0.7..1.4).contains(&jet.g) && jet.rates.length() < deg(6.0) { self.steady + step.elapsed } else { 0.0 };
        self.mind_the_fuel();
        self.speak_to_tower(step.elapsed);
        let at_sea = self.at_sea();
        let helped = self.settings.easy || self.device == Device::Remote;
        if matches!(self.menu.page, Page::Flying | Page::Viewing) && self.settings.over.is_none_or(|go| go.map() == self.land.map()) {
            self.unsaved |= self.inbox.passes(step.elapsed);
        }
        self.mind_the_menu();
        if self.menu.day == Daily::Flies && self.run.is_none() && !self.told_day && self.now.player.on_ground && self.now.player.vel.length() < 1.0 && self.flight.landing().is_some() {
            self.told_day = true;
            self.note = Some(("ON WITH THE DAY: IN THE MENU", 8.0));
        }
        if self.menu.page == Page::Flying {
            let listens = self.by_a_radio();
            self.unsaved |= self.radio.passes(step.elapsed, listens, &mut self.inbox);
        }
        let live = self.run.as_ref().is_some_and(|r| r.is_live());
        if self.menu.page == Page::Viewing && !live {
            self.seconds += step.elapsed;
        } else if !matches!(self.menu.page, Page::Paused | Page::Album) {
            let hurry = self.run.as_ref().map_or(1, |r| r.hurry());
            for _ in 0..step.steps * hurry {
                // Whether the traffic has been told of somebody already.
                let mut who = false;
                let next = if let Some(helo) = &mut self.helo {
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    helo.step(&land);
                    helo.frame(&land)
                } else if let Some(pair) = &mut self.pair {
                    pair.step(self.land.as_ref());
                    pair.first().frame().clone()
                } else if let Some(back) = &mut self.back {
                    back.tick();
                    back.frame(self.land.as_ref())
                } else if let Some(bush) = &mut self.bush {
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    bush.step(&land);
                    bush.frame(&land)
                } else if let Some(nordo) = &mut self.nordo {
                    nordo.tick();
                    nordo.frame()
                } else if let Some(tow) = &mut self.tow {
                    tow.tick(self.land.as_ref(), self.country.as_deref());
                    tow.frame(self.land.as_ref())
                } else if let Some(quad) = &mut self.quad {
                    // Low down and among buildings there is little of it.
                    quad.tick(steady_wind(quad.own.quad.pos) * 0.35);
                    quad.frame()
                } else if let Some(foot) = &mut self.foot {
                    let others = self.life.as_ref().map(|l| wheels::going_by(l, self.now.time)).unwrap_or_default();
                    (who, foot.truck.hooted) = (true, give_way(self.life.as_mut(), &self.props, Some(foot.here()), foot.here()));
                    foot.tick(self.land.as_ref(), self.country.as_deref(), &others);
                    foot.frame()
                } else if let Some(wheels) = &mut self.wheels {
                    let others = self.life.as_ref().map(|l| wheels::going_by(l, self.now.time)).unwrap_or_default();
                    (who, wheels.hooted) = (true, give_way(self.life.as_mut(), &self.props, Some(wheels.car.pos), wheels.car.pos));
                    wheels.tick(self.land.as_ref(), self.country.as_deref(), &others);
                    wheels.frame()
                } else {
                    let intent = match self.run.as_mut().filter(|r| self.touched || r.closed().is_some()) {
                        Some(run) => run.hands(intent, helped, &self.flight, guns_core::DT),
                        None => intent,
                    };
                    self.flight.wing.help = if self.settings.help { wing::Help::All } else { wing::Help::None };
                self.flight.step(&intent, self.land.as_ref());
                    self.school.step(&self.flight.jet, self.land.as_ref());
                    let mut next = self.flight.frame(self.land.as_ref());
                    self.school.join(&mut next, self.land.as_ref());
                    next
                };
                self.before = std::mem::replace(&mut self.now, next);
                if !who {
                    give_way(self.life.as_mut(), &self.props, None, self.now.player.pos);
                }
                if let Some(life) = self.life.as_mut().filter(|_| !at_sea) {
                    life.step(&self.now.player, self.now.time);
                    if self.helo.is_some() {
                        self.sound.stirred(life.happenings(), self.now.player.pos);
                    } else if life.happenings().iter().any(|h| h.what == What::HayBlown)
                        && let Some(run) = &mut self.run
                    {
                        run.blow_hay();
                    }
                }
                self.notice_events();
                // A runway comes up whether anybody has touched anything or not.
                if let Some(run) = self.run.as_mut().filter(|r| self.touched || r.closed().is_some()) {
                    run.step(&mut self.flight, &self.now, self.land.as_ref());
                }
                match &self.helo {
                    Some(play) => self.sound.tick_helo(&self.now, &play.flight.helo),
                    None if self.is_shared() => {}
                    None if let Some(bush) = &self.bush => self.sound.tick_bush(&self.now, bush),
                    None => self.sound.tick(&self.now),
                }
            }
            if self.run.as_mut().is_some_and(|r| r.take_jump()) {
                self.now = self.flight.frame(self.land.as_ref());
                self.before = self.now.clone();
                (self.chase, self.cut) = (Chase::default(), true);
            }
            self.shown = Frame::blend(&self.before, &self.now, step.blend);
            if let Some(life) = self.life.as_ref().filter(|_| !at_sea) {
                // They drive along the same line as anybody who starts from the ramp.
                if self.flight.wing.friends.is_empty() && (!self.is_aside() || self.wheels.is_some() || self.foot.is_some() || self.quad.is_some()) {
                    self.shown.others.extend(life.taxiing(self.shown.time));
                }
            }
            if let Some(bush) = &mut self.bush {
                self.cut |= bush.take_cut();
                bush.follow(&self.shown.player, step.elapsed);
            }
            if let Some(back) = &mut self.back {
                back.follow(step.elapsed);
            }
            if let Some(tow) = &mut self.tow {
                tow.wheels.inside = self.settings.view == View::Cockpit;
                tow.follow(step.blend, step.elapsed);
            }
            if let Some(quad) = &mut self.quad {
                quad.inside = self.settings.view == View::Cockpit;
                let events = quad.take_events();
                quad.follow(step.blend, step.elapsed);
                self.cut |= quad.take_cut();
                let (best, clock) = (quad.is_best, quad.own.clock);
                for event in events {
                    match event {
                        quad::Event::Passed => self.play(Cue::GatePassed),
                        quad::Event::Down => {
                            self.unsaved |= self.career.quicker(Go::Drone, clock);
                            self.play(if best { Cue::NewBest } else { Cue::Medal });
                        }
                        quad::Event::Broke => self.play(Cue::BagDown),
                        quad::Event::Bumped(_) => self.play(Cue::Cup),
                    }
                }
            }
            if let Some(foot) = &mut self.foot {
                foot.inside = self.settings.view == View::Cockpit;
                foot.follow(step.blend, step.elapsed);
                self.cut |= foot.take_cut();
                let [step, door] = foot.take_step();
                if step {
                    self.play(Cue::Step);
                }
                if door {
                    self.play(Cue::DoorShuts);
                }
            }
            if let Some(wheels) = &mut self.wheels {
                wheels.inside = self.settings.view == View::Cockpit;
                wheels.follow(step.blend, step.elapsed);
            }
            if self.nordo.as_mut().is_some_and(|n| n.take_cut()) {
                // Two ticks that belong to different pictures are not blended.
                (self.before, self.shown, self.cut) = (self.now.clone(), self.now.clone(), true);
            }
            self.cut |= self.helo.as_mut().and_then(|h| h.crew.as_mut()).is_some_and(Crew::take_cut);
            if !at_sea {
                self.shown.others.extend(crate::land::parked(self.land.map(), self.shown.player.pos, self.props.missing()));
            }
            if let Some(pair) = &mut self.pair {
                pair.show(step.blend, step.elapsed, &mut self.career);
                self.cut |= pair.take_cut();
            }
            match &mut self.helo {
                Some(helo) => helo.follow(&self.shown.player, step.elapsed),
                None => self.chase.follow(&self.shown.player, step.elapsed),
            }
            let glances = self.settings.help && self.helo.is_none() && !self.is_aside() && self.hands.look == Look::default();
            let glance = if glances { wing::glance(&self.shown, self.shape < 1.0) } else { 0.0 };
            self.glance += (glance - self.glance) * math::lag(step.elapsed, 0.8);
            self.seconds += step.elapsed;
            if self.menu.page == Page::Flying && self.flight.crashed.is_none() && self.run.is_none() && self.helo.is_none() && !self.is_aside() {
                self.school.think(&self.now, self.device, step.elapsed);
                self.unsaved |= self.school.teacher.unsaved();
                if self.school.finished() && !std::mem::replace(&mut self.told_more, true) {
                    // They may stay up as long as they like. This is for whoever wants something else.
                    self.note = Some((MORE, 12.0));
                }
            }
            self.try_things(step.elapsed);
            let look = if self.run.is_some() { RETRY_SECONDS } else if self.flight.fault.is_some() || self.helo.is_some() { FAULT_SECONDS } else { CRASH_SECONDS };
            self.thump = (self.thump - 3.0 * step.elapsed).max(0.0);
            if self.crashed().is_some_and(|t| t > look) {
                self.restart();
            }
        }
        if let Some(scene) = self.helo.as_ref().and_then(|h| h.scene.as_ref()) {
            self.conditions = scene.conditions(self.land.map());
        }
        self.follow_run(step.elapsed, &raw);
        let closing = self.veil.closing || self.run.as_ref().is_some_and(|r| r.is_veiled());
        self.veil.thick =
            (self.veil.thick + if closing { step.elapsed / 0.4 } else { -step.elapsed / 0.9 }).clamp(0.0, 1.0);
        self.hint(&input, step.elapsed);
        let waits = self.device == Device::Touch && self.slid == 0.0 && self.note.is_some_and(|(words, _)| words == WHERE_HELP_IS);
        self.note = self
            .note
            .map(|(words, left)| (words, if waits { left } else { left - step.elapsed }))
            .filter(|(_, left)| *left > 0.0);
        self.seen_at = shown_at;
        self.listen(self.menu.page != Page::Paused);
        self.feedback()
    }

    /// This phone can feel how it is held, so offer to steer by it.
    pub fn can_tilt(&mut self) {
        self.menu.tilts = true;
    }

    /// How the phone is held, as soon as it says so.
    pub fn feel(&mut self, reading: &Reading) {
        self.tilt.feel(reading);
    }

    /// It has stopped saying so. A thumb flies until it does again.
    pub fn stop_feeling(&mut self) {
        self.tilt.forget();
    }

    /// However it is held now is the middle.
    pub fn centre(&mut self) {
        self.tilt.centre();
    }

    /// A finger has the lever at the edge of the glass, 0..1, or none has.
    pub fn slide(&mut self, lever: Option<f64>) {
        self.slider = lever.map(|l| l.clamp(0.0, 1.0)).map(|l| (l, self.slider.map_or(l, |(_, from)| from)));
    }

    /// Where that lever is, for the page to draw.
    pub fn lever(&self) -> f64 {
        self.helo.as_ref().map_or_else(|| self.hands.lever(&self.now.player), |h| h.hands.shown_lever())
    }

    /// The phone steers by being tilted.
    pub fn is_tilted(&self) -> bool {
        self.device == Device::Touch && self.settings.steer == Some(Steer::Tilt) && self.tilt.is_felt()
    }

    /// Tilting is what the player chose, and the browser has not been asked for the sensors yet.
    fn wakes_tilt(&self) -> bool {
        self.menu.tilts && self.settings.steer == Some(Steer::Tilt) && !self.tilt.is_felt()
    }

    /// Whether the browser has to be asked for the sensors now, because it lets nobody ask but from the lifting of a
    /// finger: this one, whose place is as in [`DeviceInput::touch`]. `tap` when it came down and up in one place.
    pub fn needs_the_sensors(&self, touch: [f32; 2], tap: bool) -> bool {
        if self.wakes_tilt() {
            return true;
        }
        let input = DeviceInput { touch, ..Default::default() };
        let can = self.menu.tilts && !self.tilt.is_felt() && tap && self.menu.page == Page::Paused;
        let Some(g) = self.glass.filter(|_| can) else { return false };
        if self.card == Some(Card::Steer) {
            return g.steer_at(self.wide(), &input) == Some(Steer::Tilt);
        }
        if self.card.is_some() || self.desk.is_some() || self.elsewhere.is_some() || self.office.is_some() {
            return false;
        }
        let choices = self.menu.choices();
        g.line_at(self.wide(), choices.len(), &input).is_some_and(|i| choices[i] == Choice::Steer)
    }

    /// The player or the phone would not have it.
    pub fn no_sensors(&mut self) {
        self.tilt.forget();
        if self.settings.steer == Some(Steer::Tilt) {
            self.steer(Steer::Thumb);
            self.note = Some((glass::NO_TILT, 6.0));
        }
    }

    fn steer(&mut self, steer: Steer) {
        self.settings.steer = Some(steer);
        self.unsaved = true;
        self.tilt.centre();
    }

    /// Before the first flight, once, on a phone that can.
    fn ask_how_to_steer(&mut self) {
        let asks = self.settings.steer.is_none() && self.menu.tilts && self.glass.is_some() && self.device == Device::Touch;
        if asks && self.menu.page == Page::Flying && self.school.first() {
            self.pause();
            self.card = Some(Card::Steer);
        }
    }

    /// A phone that is tilted is the stick, and the fingers on its glass look round.
    fn tilted(&mut self, raw: DeviceInput) -> DeviceInput {
        let tilted = self.is_tilted();
        (self.settings.comfort.tilted, self.settings.comfort.pulls) = (tilted, !self.settings.easy);
        let slider = self.slider.filter(|_| tilted);
        let at = slider.map(|(at, _)| at);
        (self.hands.tilted, self.hands.slider) = (tilted, at);
        if let Some(helo) = &mut self.helo {
            (helo.hands.tilted, helo.hands.slider) = (tilted, at);
        }
        if !tilted {
            return raw;
        }
        let left = if self.menu.page == Page::Flying { self.tilt.stick() } else { [0.0; 2] };
        let right = if raw.right == [0.0; 2] { raw.left } else { raw.right };
        // For whoever wants to know which way the lever is being pushed.
        let moved = slider.map_or(0.0, |(at, from)| at - from);
        let triggers = [moved < -0.03, moved > 0.03].map(|on| f32::from(u8::from(on)));
        DeviceInput { left, right, triggers, touching: u32::from(left != [0.0; 2]), ..raw }
    }

    /// Seconds since the end of whatever is being flown.
    fn crashed(&self) -> Option<f64> {
        if self.is_aside() {
            return None;
        }
        self.helo.as_ref().map_or(self.flight.crashed, |h| h.flight.crashed)
    }

    /// Out where there is no land.
    fn at_sea(&self) -> bool {
        self.helo.as_ref().is_some_and(|h| h.sea().is_some())
    }

    pub fn helicopter(&self) -> Option<&HeloPlay> {
        self.helo.as_ref()
    }

    /// Fly a scene now, for a page that comes to it: with what came of the hover before, and the minutes of daylight
    /// already gone. False when the helicopter or its land is not here.
    pub fn begin_scene(&mut self, kind: Kind, before: Option<Outcome>, minutes: f64) -> bool {
        if self.files[Craft::Heron as usize] != Files::Here || *self.land.map() != maps::ALASKA {
            return false;
        }
        (self.run, self.waiting, self.runway) = (None, None, None);
        self.school.dismiss();
        self.fly_helicopter(HeloPlay::scene(kind, before, minutes, self.settings.helicopter, self.land.as_ref()));
        true
    }

    /// What came of the scene, once it is over.
    pub fn scene_outcome(&self) -> Option<Outcome> {
        self.helo.as_ref()?.scene.as_ref()?.outcome()
    }

    /// A light left on the ground, and its colour.
    pub fn torch(&self) -> Option<(V3, [f32; 3])> {
        let (at, color) = self.helo.as_ref()?.scene.as_ref()?.torch()?;
        Some((V3 { y: self.land.height(at.x, at.z) + at.y, ..at }, color))
    }

    /// Whether it can be flown now. When it cannot, its files are asked for.
    fn is_here(&mut self, craft: Craft) -> bool {
        let files = &mut self.files[craft as usize];
        if *files == Files::Away {
            *files = Files::Wanted;
        }
        *files == Files::Here
    }

    /// The aircraft whose files the player waits for. Said once each time they are asked for.
    pub fn wants(&mut self) -> Option<Craft> {
        let craft = Craft::LATER.into_iter().find(|c| self.files[*c as usize] == Files::Wanted)?;
        self.files[craft as usize] = Files::Coming;
        Some(craft)
    }

    /// The flight is to begin as soon as they are here, and is over a land that is.
    pub fn waits_for(&self, craft: Craft) -> bool {
        let bound = self.bound.is_some_and(|go| go.craft() == craft && go.map() == self.land.map());
        let waiting = self.waiting.is_some_and(|m| m.craft == craft && m.map == self.land.map());
        self.files[craft as usize] != Files::Here && (bound || waiting)
    }

    /// They are on the graphics card, or could not be had.
    pub fn arrives(&mut self, craft: Craft, came: bool) {
        let waited = self.waits_for(craft);
        self.files[craft as usize] = if came { Files::Here } else { Files::Away };
        if came {
            if !self.set_out() && let Some(mission) = self.waiting.filter(|_| waited) {
                self.begin_mission(mission.id);
            }
        } else if waited {
            (self.bound, self.waiting) = (None, None);
            self.settings.over = None;
            self.unsaved = true;
            self.say(craft.did_not_come());
        }
    }

    /// Let people talk, and go from one part of the mission to the next.
    fn follow_run(&mut self, dt: f64, raw: &DeviceInput) {
        let Some(run) = &mut self.run else { return };
        let live = run.is_live();
        if matches!(self.menu.page, Page::Paused | Page::Album) {
            return;
        }
        if !self.touched {
            return;
        }
        let back = run.low().is_some_and(|l| l.is_looking_back());
        let shot = run.flypast().map(|f| f.shot());
        run.pass_time(dt, &self.now, &mut self.career);
        self.cut |= back != run.low().is_some_and(|l| l.is_looking_back()) || shot != run.flypast().map(|f| f.shot());
        let cues = run.take_cues();
        for cue in &cues {
            match cue {
                Moment::Medal(medal) if *medal > 0 => self.sound.play(Cue::Medal),
                Moment::NewBest => self.sound.play(Cue::NewBest),
                Moment::Overhead => self.cut = true,
                // Whoever sits inside is taken outside to see it.
                Moment::Breath => {
                    self.sound.play(Cue::Breath);
                    self.cut |= self.settings.view == View::Cockpit;
                }
                _ => {}
            }
        }
        self.cues.extend(cues);
        if run.stage != Stage::Fly && self.menu.page == Page::Flying {
            run.caption(&mut self.career);
            self.unsaved = true;
            self.lit = 0;
            self.go(Page::Viewing, raw);
            self.cut |= !live;
        }
        if let Some((_, snap)) = self.viewed() {
            self.shown.player = snap.jet;
        }
    }

    /// The moment being looked at through the photographer's camera, and where that is.
    fn viewed(&self) -> Option<(V3, Snap)> {
        self.run.as_ref().and_then(|r| Some((r.eye()?, r.snap()?)))
    }

    /// What can be pressed now, under a photograph or the results.
    fn picture_buttons(&self) -> Vec<Button> {
        let mut all = self.buttons_of_it();
        // After the flight of a day there is the rest of it.
        if self.menu.day == Daily::Flies && self.run.as_ref().is_some_and(|r| r.stage == Stage::Done) {
            all.insert(1, Button::Day);
        }
        all
    }
    fn buttons_of_it(&self) -> Vec<Button> {
        let save = self.can_save.then_some(Button::Save);
        match self.run.as_ref().map(|r| r.stage) {
            Some(Stage::Print) => {
                let menu = (self.device == Device::Touch).then_some(Button::Menu);
                [Button::Next, Button::Again].into_iter().chain(save).chain(menu).collect()
            }
            Some(Stage::Done) if self.run.as_ref().is_some_and(|r| r.trail().is_some()) => vec![Button::FromTheTurn, Button::FromTheRunway, Button::Free],
            Some(Stage::Done) if self.run.as_ref().is_some_and(|r| r.is_live()) => vec![Button::Again, Button::Free],
            Some(Stage::Done) => [Button::Again].into_iter().chain(self.next_light().map(|m| Button::Another(m.id))).chain([Button::Free]).chain(save).chain([Button::Album]).collect(),
            _ => Vec::new(),
        }
    }

    /// The mission a line of the menu stands for. Photographs are taken in the light that is set.
    fn mission_of(&self, go: Go) -> Option<&'static str> {
        let light = list::find(self.career.light).filter(|m| self.career.is_open(m)).map(|m| m.id);
        if go == Go::Photographs { light.or(go.mission()) } else { go.mission() }
    }

    /// What the game opens with over this land: the photographs in the light they were last taken in, where
    /// they are taken.
    fn first_here(&self) -> &'static str {
        let first = list::first(self.land.map());
        if first.light[0].is_empty() { first.id } else { self.mission_of(Go::Photographs).unwrap_or(first.id) }
    }

    /// The light after this one, once it is open.
    fn next_light(&self) -> Option<&'static Mission> {
        list::opened_by(self.run.as_ref()?.mission.id).filter(|m| self.career.is_open(m))
    }

    /// Where a finger presses one of the buttons under a photograph, as in [`DeviceInput::touch`].
    pub fn pressed_at(&self, which: usize) -> Option<[f32; 2]> {
        let wide = self.wide();
        let [l, t, r, b] = *page::pressed(&self.glass?, wide, &self.picture_buttons()).get(which)?;
        Some([(l + r) / wide - 1.0, 1.0 - (t + b) / HEIGHT])
    }

    fn look_at_run(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let p = self.reader.read(input);
        let buttons = self.picture_buttons();
        let Some(run) = &mut self.run else { return };
        if run.stage == Stage::Film {
            if p.choose || p.back {
                run.skip();
            }
            return;
        }
        // A press that was meant for the jet should not throw the picture away.
        if run.age < 0.5 {
            return;
        }
        if p.up || p.down {
            run.leaf(if p.up { 1 } else { -1 });
        }
        if p.left {
            self.lit = self.lit.saturating_sub(1);
        }
        if p.right {
            self.lit = (self.lit + 1).min(buttons.len().saturating_sub(1));
        }
        if input.keys_pressed & guns_core::key::R != 0 {
            return self.press(Button::Again, raw);
        }
        if p.back {
            return self.pause_from(raw);
        }
        if self.device == Device::Touch && p.choose {
            // A finger presses the button that it is on, and between them nothing.
            let wide = self.wide();
            let on = self.glass.and_then(|g| page::pressed(&g, wide, &buttons).iter().position(|area| glass::under(area, wide, input)));
            let Some(on) = on else { return };
            self.lit = on;
        }
        if p.choose
            && let Some(button) = buttons.get(self.lit)
        {
            self.press(*button, raw);
        }
    }

    fn pause_from(&mut self, raw: &DeviceInput) {
        self.menu = Menu { page: Page::Paused, item: 0, first: self.school.first(), ..self.menu };
        self.gate.close(raw);
        self.reader = Reader::default();
    }

    fn press(&mut self, button: Button, raw: &DeviceInput) {
        let Some(run) = &mut self.run else { return };
        match button {
            Button::Next | Button::Again | Button::FromTheTurn | Button::FromTheRunway => {
                match button {
                    Button::FromTheTurn => run.restart_from(From::HisTurn),
                    Button::FromTheRunway => run.restart_from(From::Runway),
                    Button::Next => run.next(&mut self.career),
                    _ if run.stage == Stage::Done => run.restart(),
                    _ => run.again(),
                }
                self.unsaved = true;
                self.lit = 0;
                if run.stage == Stage::Fly {
                    self.go(Page::Flying, raw);
                    self.begin_pass();
                } else {
                    // The results are the same picture in another place.
                    self.gate.close(raw);
                    self.reader = Reader::default();
                }
            }
            Button::Save => {
                self.save = true;
                run.treasure(&mut self.career);
                self.unsaved = true;
            }
            Button::Album => self.open_album(raw),
            Button::Free => {
                self.pause_from(raw);
                self.open_chooser();
            }
            Button::Close => {}
            Button::Day => self.on_with_the_day(raw),
            Button::Menu => self.pause_from(raw),
            Button::Another(id) => {
                self.lit = 0;
                self.begin_mission(id);
                self.go(Page::Flying, raw);
            }
        }
    }

    fn open_album(&mut self, raw: &DeviceInput) {
        self.leaf = 0;
        self.go(Page::Album, raw);
        self.cut = true;
    }

    fn leaf_through(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let mut p = self.reader.read(input);
        if self.device == Device::Touch && p.choose {
            (p.left, p.right) = (input.touch[0] < -0.4, input.touch[0] > 0.4);
            p.choose = !p.left && !p.right;
        }
        let last = self.career.album.len().min(ALBUM).saturating_sub(1);
        let leaf = if p.left || p.up { self.leaf.saturating_sub(1) } else if p.right || p.down { (self.leaf + 1).min(last) } else { self.leaf };
        self.cut |= leaf != self.leaf;
        self.leaf = leaf;
        if p.back || p.choose {
            let page = if self.run.as_ref().is_some_and(|r| r.stage != Stage::Fly) { Page::Viewing } else { Page::Paused };
            self.go(page, raw);
            self.cut = true;
        }
    }

    /// The photograph to be shown, when one is.
    pub fn exposing(&self, display: (u32, u32)) -> Option<Exposing> {
        match (self.menu.page, &self.run) {
            (Page::Viewing, Some(run)) if matches!(run.stage, Stage::Print | Stage::Done) => {
                Some(Exposing { snap: run.snap()?, eye: run.eye()?, at: page::print_place(display, run.stage == Stage::Done, self.glass.as_ref()) })
            }
            (Page::Album, _) => {
                let kept = self.career.album.get(self.leaf).filter(|_| self.kept_here())?;
                let spotter = list::find(&kept.mission)?.task.spotter()?;
                let [east, north] = spotter.at;
                let eye = v3(east, self.land.height(east, north) + spotter.eye, north);
                Some(Exposing { snap: kept.snap, eye, at: page::print_place(display, false, self.glass.as_ref()) })
            }
            _ => None,
        }
    }

    /// The mission whose photograph is open in the album.
    fn kept(&self) -> Option<&'static Mission> {
        list::find(&self.career.album.get(self.leaf)?.mission)
    }
    /// It was taken over the land that is here now, and can be printed again.
    fn kept_here(&self) -> bool {
        self.kept().is_some_and(|m| m.map == self.land.map())
    }
    /// The light to draw by: that of the photograph in the album, or the flight's own.
    fn light_now(&self) -> Conditions {
        self.kept().filter(|_| self.menu.page == Page::Album && self.kept_here()).map_or(self.conditions, Mission::conditions)
    }

    /// On glass the first words wait for a thumb, and then say what to do with it next.
    fn hint(&mut self, input: &DeviceInput, dt: f64) {
        if self.device == Device::Touch && self.now.approach.leg != Leg::None || self.school.speaking() || self.run.is_some() {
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
            Some(play) => self.sound.listen_helo(self.seen_at, &self.shown, &play.flight, ear, playing, &self.settings),
            None if let Some(tow) = &self.tow => self.sound.listen_drive(self.seen_at, &tow.wheels, playing, &self.settings),
            None if let Some(quad) = &self.quad => self.sound.listen_quad(self.seen_at, quad, playing, &self.settings),
            None if let Some(foot) = &self.foot => {
                if foot.drives { self.sound.listen_drive(self.seen_at, &foot.truck, playing, &self.settings) } else { self.sound.listen_walk(self.seen_at, playing, &self.settings) }
            }
            None if let Some(wheels) = &self.wheels => self.sound.listen_drive(self.seen_at, wheels, playing, &self.settings),
            None if let Some(bush) = &self.bush => self.sound.listen_bush(self.seen_at, &self.shown, bush, ear, playing, &self.settings),
            None if self.nordo.is_some() => self.sound.listen_beside(self.seen_at, &self.shown, playing, &self.settings),
            None if self.back.is_some() => self.sound.listen_back(self.seen_at, &self.shown, playing, &self.settings),
            None => {
                // One pair of loudspeakers: whoever has the upper half is heard.
                let jet = self.pair.as_ref().map_or(&self.flight.jet, |p| &p.first().flight.jet);
                self.sound.listen(self.seen_at, &self.shown, jet, ear, playing, &self.settings);
            }
        }
        let run = self.run.as_ref();
        self.sound.shake(run.and_then(|r| r.push()).map_or(0.0, |p| p.rumble()));
        self.sound.anthem(run.and_then(|r| r.flypast()).map(|f| (f.song(), f.stands_near(), f.rumble())));
        self.sound.dial(if self.menu.page == Page::Flying { self.radio.sound() } else { 0.0 });
    }

    /// Hide the picture, for [`App::land_arrives`]. True once nothing can be seen.
    pub fn veil(&mut self) -> bool {
        self.veil.closing = true;
        self.veil.thick >= 1.0
    }

    /// Whether this is a moment to change the same country for a finer copy of it, or for the first of it: not in the
    /// middle of a roll or a pull. Somebody who is waiting for it, or not flying, has it at once. Once it has been `waited` for some seconds a
    /// gentle turn will do.
    pub fn calm(&self, waited: f64) -> bool {
        let jet = &self.now.player;
        let gentle = jet.g < 1.8 && jet.rates.length() < deg(20.0);
        self.steady > 0.4 || waited > 6.0 && gentle || self.menu.page != Page::Flying || self.helo.is_some() || self.bound.is_some() || self.waiting.is_some() || self.flight.crashed.is_some()
    }

    /// The shell could not get the land it was asked for.
    pub fn stay(&mut self) {
        (self.bound, self.waiting) = (None, None);
        self.settings.over = self.settings.over.filter(|go| go.map() == self.land.map());
        (self.veil.closing, self.unsaved) = (false, true);
        self.say("IT WOULD NOT LOAD. STAYING HERE");
    }

    /// Where the sun will be in another country, for whatever takes the player there.
    pub fn sun_over(&self, map: &Map) -> V3 {
        let mission = self.waiting.or(self.bound.and_then(|go| self.mission_of(go)).and_then(list::find));
        mission.filter(|m| m.map == map).map_or_else(|| self.settings.when.conditions(map), Mission::conditions).sun
    }

    /// The country whose land the shell should fetch, when the player has chosen to go to another.
    pub fn bound_for(&self) -> Option<&'static Map> {
        self.bound.map(Go::map).or(self.waiting.map(|m| m.map)).filter(|map| *map != self.land.map())
    }

    /// The land has come, and is drawn from now on. The flight goes on over it, unless it is another country.
    pub fn land_arrives(&mut self, land: Box<dyn Land>) {
        self.veil.closing = false;
        self.cut = true;
        let moved = land.map() != self.land.map();
        let had_land = self.land.is_whole() && !moved;
        if moved {
            self.land = land;
            self.props.forget();
            self.life = None;
            if let Some(id) = self.waiting.filter(|m| m.map == self.land.map()).map(|m| m.id) {
                self.settings.over = self.settings.over.filter(|go| go.map().northern);
                self.unsaved = true;
                self.begin_mission(id);
            } else if !self.set_out() {
                self.fly_free();
            }
            return;
        }
        let jet = &mut self.flight.jet;
        let height = |land: &dyn Land| land.height(jet.pos.x, jet.pos.z);
        // Finer land in place of a draft of it is the same land here, and a low flight may go on.
        let risen = height(land.as_ref()) - height(self.land.as_ref());
        let same = had_land && risen.abs() < SAME_LAND;
        let clear = if same { jet.pos.y - height(self.land.as_ref()) } else { CLEAR_OF_NEW_LAND };
        jet.pos.y = jet.pos.y.max(height(land.as_ref()) + clear);
        // The houses come with the finer land, and may have come where the jet is.
        jet.pos.y = jet.pos.y.max(land.roof(jet.pos.x, jet.pos.z, 30.0) + 30.0);
        let roads = self.land.built().is_none() && land.built().is_some();
        self.land = land;
        self.props.forget();
        if !same {
            self.school.lift(self.land.as_ref(), CLEAR_OF_NEW_LAND);
        }
        self.now = self.flight.frame(self.land.as_ref());
        self.school.join(&mut self.now, self.land.as_ref());
        self.before = self.now.clone();
        if self.set_out() {
            return;
        }
        if self.foot.is_some() {
            // Without roads he had only a straight line to go by, and what was begun is begun again with them.
            if roads {
                self.restart();
            }
            return;
        }
        // Whoever was waiting for the valley, or was flying over a map of it, starts again over the real one.
        let over_a_map = self.run.as_ref().map(|r| r.mission).filter(|_| !had_land);
        if let Some(id) = self.waiting.or(over_a_map).map(|m| m.id) {
            let menu = self.menu;
            self.begin_mission(id);
            // Whoever is reading the menu goes on reading it.
            if menu.page == Page::Paused {
                self.menu = menu;
            }
        } else if let Some(run) = &mut self.run {
            run.stand(self.land.as_ref());
        }
    }

    /// Begin what the player is bound for, if the land for it is here. True when it has begun.
    fn set_out(&mut self) -> bool {
        let Some(go) = self.bound.filter(|go| go.map() == self.land.map()) else { return false };
        let runway = go.runway().and_then(|[field, end]| {
            let strips = go.map().runways.iter().flat_map(|r| [*r, r.other_way()]);
            strips.into_iter().find(|r| r.field == field && r.names[0] == end).map(|r| Runway::from(&r))
        });
        self.begin = match go {
            Go::TakeOff | Go::SchoolOff | Go::TakeOff24 | Go::TakeOff06 => Begin::Runway,
            Go::Land | Go::SchoolOverhead | Go::Break06 | Go::Break24 => Begin::Overhead,
            Go::StraightIn | Go::SchoolStraightIn | Go::Palmer => Begin::StraightIn,
            Go::Ramp | Go::Ramp06 => Begin::Ramp,
            _ => Begin::Air,
        };
        if self.begin != Begin::Air && self.land.runway().is_none() {
            // On the web page the runway comes after the flight has begun.
            self.begin = Begin::Air;
            self.note = Some(("THE RUNWAY IS STILL ON ITS WAY", 20.0));
            return false;
        }
        // The jet flies on until it comes. It works so near the ground that it waits for the land too, all of it: on the
        // web page a map of it is there first, and that can be a house too high or too low.
        let craft = go.craft();
        if !self.is_here(craft) || craft == Craft::Heron && self.land.runway().is_none() {
            self.note = Some((craft.on_its_way(), 60.0));
            return true;
        }
        self.bound = None;
        self.note = None;
        self.is_flown(go);
        // The game opens over the first map unless they left it over the other.
        self.settings.over = self.settings.over.filter(|go| go.map().northern);
        self.unsaved = true;
        if let Some(id) = self.mission_of(go) {
            return self.begin_mission(id);
        }
        if go == Go::Pair {
            (self.run, self.waiting, self.runway, self.tower) = (None, None, None, None);
            self.school.dismiss();
            let mission = list::find("pair").expect("it is in the list");
            self.conditions = mission.conditions();
            let pair = Pair::new(self.land.as_ref(), self.conditions.light(), &mut self.career, self.settings.easy, self.settings.view);
            self.now = pair.first().frame().clone();
            (self.helo, self.craft) = (None, craft);
            self.nothing_beside();
            self.pair = Some(pair);
            self.first_moment();
            return true;
        }
        if go == Go::First {
            self.school.enrol();
            self.settings.help = true;
        }
        if go == Go::Gravel {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.fly_bush(Bush::new(0, self.settings.help, self.land.as_ref()));
            return true;
        }
        if go == Go::NoRadio {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.craft = craft;
            let round = (self.seen_at * 60.0) as u64;
            self.talk_with_hands(round, [Some(0), None]);
            return true;
        }
        if go == Go::Tow {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.settings.view = View::Chase;
            self.pull(Tow::new(self.land.as_ref()));
            return true;
        }
        if go == Go::Errand {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            if let Some(errand) = errand::find("to-the-jet") {
                self.set_an_errand(errand);
            }
            return true;
        }
        if go == Go::Day {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            if self.inbox.days.is_empty() {
                // The page has yet to fetch them: see `set_mail`.
                self.bound = Some(go);
                return true;
            }
            if !self.begin_step() {
                self.fly_free();
            }
            return true;
        }
        if go == Go::Drone {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.fly_the_drone(Practice::new(self.land.as_ref()).with_best(self.career.quickest(Go::Drone)));
            return true;
        }
        if go == Go::Drive {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.drive(Wheels::new(Which::Tug, self.land.as_ref()));
            return true;
        }
        if go == Go::Back {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.back_up(Back::default());
            return true;
        }
        if let Some(sortie) = go.sortie() {
            (self.run, self.waiting, self.runway, self.bush) = (None, None, None, None);
            self.school.dismiss();
            let help = self.settings.helicopter;
            self.fly_helicopter(match go.scene() {
                Some(kind) => HeloPlay::scene(kind, None, 0.0, help, self.land.as_ref()),
                None if go == Go::Crew => HeloPlay::crew(help, self.land.as_ref()),
                None => HeloPlay::new(sortie, help, self.land.as_ref()),
            });
            return true;
        }
        self.craft = craft;
        self.fly_about();
        if runway.is_some() {
            self.runway = runway;
            self.restart();
        }
        true
    }

    /// Let there be traffic, birds and the rest on the land that is there now.
    pub fn bring_to_life(&mut self, land: &guns_render::land::Land) {
        let Some(country) = land.country() else { return };
        self.country = Some(country.clone());
        let jet = self.now.player.pos;
        let near_ground = steady_wind(V3 { y: country.height(jet.x, jet.z) + 10.0, ..jet }) * 0.6;
        let mut life = Life::new(1, country, near_ground);
        // Some have their lamps on in the evening. Nobody needs them at noon.
        life.lamps = (1.6 - 5.0 * self.conditions.sun.y).clamp(0.0, 1.0) as f32;
        if let Some(roads) = land.roads() {
            life.use_roads(roads.clone());
        }
        // No bird comes near anything that is landing or taking off.
        for runway in self.land.runways().iter().filter(|r| r.length > 1_500.0) {
            let [from, to] = [-9_000.0, runway.length + if self.land.map().northern { 0.0 } else { 6_000.0 }].map(|d| runway.point(d, 0.0));
            life.keep_birds_from([from.x, from.z], [to.x, to.z], 1_500.0);
        }
        life.add_homes(land.homes());
        // Only one of the maps has anybody else in the air.
        life.sky = self.land.map().northern.then(|| Sky::alaska(self.country.as_deref().expect("it has just come"), 5));
        life.ask(&airfield(self.land.map()));
        life.people_round(jet);
        self.life = Some(life);
        self.lodgers.clear();
        self.settle_in();
    }

    /// Put the land in the season of what is about to be drawn.
    pub fn dress(&self, renderer: &mut Renderer) {
        renderer.land.season = self.light_now().season(renderer.land.season);
        renderer.land.leave_out(self.props.missing());
    }

    /// Hand the renderer what lives in view of a display of this size.
    pub fn show_life(&mut self, display: (u32, u32), renderer: &mut Renderer) {
        let camera = self.camera().0;
        if self.at_sea() {
            renderer.life.show(&Picture::default());
        } else if let Some(life) = &mut self.life {
            let sight = Sight::new(camera.eye, camera.att, camera.fov_y, display.0 as f64 / display.1.max(1) as f64);
            if let Some(sky) = &mut life.sky {
                let c = &self.conditions;
                (sky.winter, sky.dark) = (c.winter > 0.5, c.sun.y < -0.10);
                sky.ceiling = c.weather.blanket.map_or(f64::MAX, |b| f64::from(b[0]));
            }
            renderer.life.show(life.picture(&sight, self.shown.time));
        } else {
            renderer.life.show(&Picture::default());
        }
        if !self.at_sea() && *self.land.map() == maps::ALASKA {
            renderer.life.show_also(self.props.bodies(camera.eye), []);
        }
        if let Some(tow) = &self.tow {
            renderer.life.show_also(tow.bodies(self.land.as_ref()), []);
        }
        if let Some(quad) = &self.quad {
            renderer.life.show_also(quad.bodies(), []);
        }
        if let Some(foot) = &self.foot {
            renderer.life.show_also(foot.bodies(), foot.puffs(camera.eye, self.land.as_ref()));
        }
        if let Some(wheels) = &self.wheels {
            renderer.life.show_also(wheels.bodies(), wheels.puffs(camera.eye, self.land.as_ref()));
        }
        self.dress(renderer);
    }

    /// A finger has just come down and up on what somebody is saying, or on the control drawn with it.
    fn on_the_words(&self, input: &DeviceInput) -> bool {
        if self.device != Device::Touch || input.pressed & button::A == 0 || !self.school.listens() {
            return false;
        }
        let learn = self.school.learn(&self.now);
        let hold = Hold::new(self.device, &self.settings.comfort, self.glass, self.wide(), 0.0, learn.above());
        hold.touched(&learn.caption, self.wide(), hud::words_go_up(self.settings.view, &self.shown.player), input.touch)
    }

    /// The way past the first flight has just been taken.
    fn offered(&self, input: &DeviceInput) -> bool {
        let tap = self.device == Device::Touch && input.pressed & button::A != 0;
        let tapped = tap && self.glass.is_some_and(|g| g.on_note(self.wide(), input));
        self.school.declares(input, tapped)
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
            if !std::mem::replace(&mut self.touched, true) {
                self.begin_pass();
            }
        }
        if self.device != Device::None && self.menu.page == Page::Flying && [device, self.device].contains(&Device::Remote) {
            // The press that takes it up, or puts it down, does nothing else in the air: on a remote it could be the burner.
            self.gate.close(input);
        }
        self.device = device;
    }

    fn obey(&mut self, input: &DeviceInput, raw: &DeviceInput, dt: f64) -> Intent {
        let rest = Intent::Thumb(Thumb { speed: SPEED_START, ..Default::default() });
        let mut held = *input;
        if self.menu.page == Page::Flying && self.by_a_radio() {
            let tapped = self.device == Device::Touch && input.pressed & button::A != 0 && radio::page::on_the_set(self.wide(), self.glass, input);
            if tapped {
                held.pressed &= !button::A;
                self.radio.turn();
            }
            // A remote has no button left for it: it is in the menu.
            if self.device != Device::Remote && self.radio.hands(&mut held, dt) || tapped {
                self.play(Cue::Move);
                self.unsaved = true;
            }
        } else {
            self.radio.let_go();
        }
        let input = &held;
        if let Some(helo) = &mut self.helo {
            helo.rest();
        }
        self.talk |= self.tower.is_some() && self.menu.page == Page::Flying && (input.keys_pressed & key::T != 0 || self.device != Device::Remote && input.pressed & button::LEFT != 0);
        if let Some(back) = &mut self.back {
            back.rest();
        }
        if let Some(bush) = &mut self.bush {
            bush.rest();
        }
        if let Some(nordo) = &mut self.nordo {
            nordo.rest();
        }
        if let Some(tow) = &mut self.tow {
            tow.rest();
        }
        if let Some(foot) = &mut self.foot {
            foot.rest();
        }
        if let Some(quad) = &mut self.quad {
            quad.rest();
        }
        if let Some(wheels) = &mut self.wheels {
            wheels.rest();
        }
        match self.menu.page {
            Page::Title => {
                if self.reader.read(input).choose {
                    self.begin_mission(self.first_here());
                    self.go(Page::Flying, raw);
                }
                rest
            }
            // Nobody has touched anything yet: the jet flies itself.
            Page::Flying if self.device == Device::None => rest,
            Page::Viewing => {
                self.look_at_run(input, raw);
                rest
            }
            Page::Album => {
                self.leaf_through(input, raw);
                rest
            }
            Page::Flying if self.helo.as_ref().is_some_and(|h| h.crew.is_some()) => {
                self.fly_as_a_crew(input, raw, dt);
                rest
            }
            Page::Flying if let Some(helo) = &mut self.helo => {
                for order in helo.read(input, dt) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if let Some(bush) = &mut self.bush => {
                let wide = self.shape as f32 * HEIGHT;
                for order in bush.read(input, wide, self.glass, self.land.as_ref(), dt) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if self.pair.is_some() => {
                self.fly_as_a_pair(input, raw, dt);
                rest
            }
            Page::Flying if let Some(back) = &mut self.back => {
                let wide = self.shape as f32 * HEIGHT;
                let mut all = self.party;
                if all[0].is_some() || self.couch.people() == 0 {
                    all[0] = Some(*input);
                }
                for order in back.read(&all, wide, self.glass) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if let Some(nordo) = &mut self.nordo => {
                let wide = self.shape as f32 * HEIGHT;
                let mut all = self.party;
                if all[0].is_some() || self.couch.people() == 0 {
                    all[0] = Some(*input);
                }
                for order in nordo.read(&all, wide, self.glass, dt, self.land.as_ref()) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if let Some(tow) = &mut self.tow => {
                let mut all = self.party;
                if all[0].is_some() || self.couch.people() == 0 {
                    all[0] = Some(*input);
                }
                for order in tow.read(&all, self.land.as_ref()) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if let Some(quad) = &mut self.quad => {
                for order in quad.read(input, dt) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if let Some(foot) = &mut self.foot => {
                let orders = foot.read(input, self.shape as f32 * HEIGHT, self.glass, self.land.as_ref(), dt);
                let over = foot.take_over();
                for order in orders {
                    self.order(order, raw);
                }
                match over {
                    Some(Gives::Flight(go)) => self.fly_to(go, raw),
                    Some(Gives::Nothing) => self.fly_free(),
                    Some(Gives::Straight) => self.straight_to_the_flight(raw),
                    Some(Gives::Step) => self.done_a_step(raw),
                    None => {}
                }
                rest
            }
            Page::Flying if let Some(wheels) = &mut self.wheels => {
                for order in wheels.read(input, self.land.as_ref()) {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if self.run.is_some() => {
                let fitted = self.settings.comfort.for_flying(input, self.settings.easy);
                self.fly_mission(&fitted, raw, dt)
            }
            Page::Flying if self.offered(input) => {
                self.settings.help = false;
                self.hands.help = false;
                self.school.skip();
                self.school.teacher.known.pilot = true;
                self.unsaved = true;
                self.gate.close(raw);
                self.begin_mission(self.first_here());
                self.note = Some(("ALL YOURS. HELP IS IN THE MENU", 5.0));
                rest
            }
            Page::Flying => {
                let helped = self.school.suits(&self.settings, self.device, &self.now);
                let tapped = self.on_the_words(input);
                let fitted = self.settings.comfort.for_flying(input, helped && self.settings.easy);
                let (intent, orders) = if helped && !self.now.taxi.on {
                    self.school.fly(&mut self.hands, input, &fitted, &self.now, dt, tapped, self.settings.easy)
                } else {
                    self.hands.fly(&fitted, &self.now, dt)
                };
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
            Page::Paused if self.card == Some(Card::Steer) => {
                let p = self.reader.read(input);
                let steer = self.glass.filter(|_| p.choose).and_then(|g| g.steer_at(self.wide(), input));
                if let Some(steer) = steer.or(if p.back || self.glass.is_none() { Some(Steer::Thumb) } else { None }) {
                    self.play(Cue::Choose);
                    self.steer(steer);
                    self.go(Page::Flying, raw);
                }
                rest
            }
            Page::Paused if self.office.is_some() => {
                self.at_the_mail(input, raw);
                rest
            }
            Page::Paused if self.desk.is_some() => {
                self.at_the_desk(input, raw);
                rest
            }
            Page::Paused if self.elsewhere.is_some() => {
                self.choose_a_flight(input, raw);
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
                    let again = input.keys_pressed & (key::TAB | key::H) != 0 || input.pressed & button::OPTIONS != 0;
                    if p.choose || p.back || again {
                        self.card = None;
                        self.play(Cue::Back);
                        if std::mem::take(&mut self.peeking) {
                            self.go(Page::Flying, raw);
                        }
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

    /// The one press that brings the controls up, whatever is flown and whatever is in the hands.
    fn asks_for_controls(&self, raw: &DeviceInput) -> bool {
        if self.menu.page != Page::Flying || self.demo.is_some() {
            return false;
        }
        let finger = self.device == Device::Touch && raw.pressed & button::A != 0 && self.glass.is_some_and(|g| {
            let hold = Hold::new(self.device, &self.settings.comfort, Some(g), self.wide(), 0.0, false);
            grip::on_controls(&hold, self.wide(), self.hands_reach(), raw.touch)
        });
        finger || asks_for_controls(raw, self.device) || self.another_asks().is_some()
    }
    /// Somebody else on the couch has pressed it.
    fn another_asks(&self) -> Option<usize> {
        (1..PLACES).find(|i| self.party[*i].is_some_and(|p| asks_for_controls(&p, Device::from_u32(p.device))))
    }
    fn show_controls(&mut self, raw: &DeviceInput) {
        self.chooser = self.another_asks().unwrap_or(0);
        self.go(Page::Paused, raw);
        (self.card, self.peeking) = (Some(Card::Controls), true);
        self.play(Cue::Back);
    }
    /// How far down the live drawing of the hands reaches: see grip.rs.
    fn hands_reach(&self) -> f32 {
        let crewed = self.is_aside() || self.helo.as_ref().is_some_and(|h| h.crew.is_some());
        grip::reach(self.school.draws_hands() && self.settings.help && !crewed, self.school.play().is_some_and(|p| p.waits()))
    }

    /// What the hands are doing, for the drawing of it and to know who still needs one.
    fn watch_hands(&mut self, input: &DeviceInput, dt: f64) {
        if self.menu.page != Page::Flying || self.demo.is_some() {
            return;
        }
        let jet = &self.now.player;
        let flies = self.helo.is_none() && !self.is_aside();
        let grip = Grip { lever: flies.then_some(0.5 * jet.throttle), brake: flies && hud::braking(jet), ..Grip::of(input) };
        self.school.hold(grip, dt);
    }

    /// The seat that somebody is in now, if there is a list of things to try in it.
    fn seat(&self) -> Option<(Sits, &'static [play::Deed])> {
        if self.run.is_some() || self.demo.is_some() || self.is_aside() {
            return None;
        }
        match &self.helo {
            Some(helo) if helo.scene.is_none() && helo.crew.is_none() => Some((Sits::Helicopter, if self.device == Device::Remote { play::HELICOPTER_BY_THUMB } else { play::HELICOPTER })),
            Some(_) => None,
            None if self.now.player.kind == JetKind::Swift && !self.school.speaking() && !self.now.player.on_ground => Some((Sits::Trainer, play::TRAINER)),
            None => Some((Sits::Jet, self.school.deeds())),
        }
    }
    /// The same for each of two people who share the screen.
    fn try_together(&mut self, dt: f64) {
        let crew = self.helo.as_ref().and_then(|h| h.crew.as_ref());
        let back = self.back.as_deref();
        if let Some(wheels) = &self.wheels {
            let doing = (self.settings.help && self.device != Device::None).then(|| sofa::driving(wheels));
            let known = &mut self.school.teacher.known;
            let was = known.clone();
            let news = self.sofa.step(0, doing, known, dt);
            self.unsaved |= was != *known;
            if news {
                self.play(Cue::GatePassed);
            }
            return;
        }
        let tow = self.tow.as_deref();
        if crew.is_none() && back.is_none() && tow.is_none() && self.pair.is_none() {
            if self.couch.people() < 2 {
                self.sofa.leave();
            }
            return;
        }
        let mut news = false;
        let first = self.school.grip;
        let known = &mut self.school.teacher.known;
        let was = known.clone();
        for place in 0..PLACES {
            // Whoever has no controller that works has nothing to try it with.
            let here = self.party[place].is_some() || place == 0 && self.couch.people() == 0;
            let doing = match (crew, back, &self.pair) {
                _ if !here || place == 0 && !self.settings.help => None,
                (Some(crew), ..) => sofa::crewed(crew, place),
                (_, Some(back), _) => sofa::backed(back, &self.sofa, known, place),
                (.., Some(pair)) => {
                    let grip = self.party[place].as_ref().filter(|_| place > 0).map_or(first, Grip::of);
                    sofa::paired(pair, place, &grip)
                }
                _ => tow.and_then(|t| sofa::towing(t, place)),
            };
            news |= self.sofa.step(place, doing, known, dt);
            // A go that went well needed nothing more.
            if back.is_some_and(|b| b.stage == back::Stage::Over && b.last().is_some_and(back::Went::kept_the_rule)) {
                self.sofa.enough(place, known);
            }
        }
        self.unsaved |= was != *known;
        if news {
            self.play(Cue::GatePassed);
        }
    }
    /// What somebody at a place on the couch has still to try.
    pub fn tries_together(&self, place: usize) -> Option<&play::Play> {
        self.sofa.play(place)
    }
    /// Tick whatever has just been done of it.
    fn try_things(&mut self, dt: f64) {
        if self.menu.page != Page::Flying || self.crashed().is_some() {
            return;
        }
        let seat = self.seat();
        if self.school.play().is_some_and(|p| seat.is_none_or(|(s, _)| s != p.seat)) {
            self.school.sit_out();
        }
        self.try_together(dt);
        let Some((seat, deeds)) = seat else { return };
        if self.school.play().is_none() && seat != Sits::Jet && self.settings.help && self.device != Device::None {
            self.school.sit(seat, deeds);
        }
        let grip = self.school.grip;
        // In the first mission the ring of a thumb and easy hands are told apart from a stick: see school.rs.
        let did = if seat != Sits::Jet { Did { right: grip.right, pull: grip.pull, push: grip.push, turn: grip.turn, jet: &self.now.player, lead: None } } else { self.school.did(&self.now) };
        if self.school.practise(&did, Some(deeds), dt) {
            self.play(Cue::GatePassed);
        }
    }

    /// Enough left to think about going home, and then enough only to go home.
    fn mind_the_fuel(&mut self) {
        let left = self.now.sortie.fuel;
        let low = if self.helo.is_some() || self.now.player.on_ground || self.flight.jet.fuel.is_none() { 0 } else if left < BINGO { 2 } else { u8::from(left < JOKER) };
        if low > self.told_fuel && !self.is_aside() {
            self.told_fuel = low;
            self.note = Some((if low > 1 { "BINGO FUEL: GO HOME AND LAND" } else { "JOKER FUEL: TIME TO THINK OF HOME" }, 8.0));
        }
    }

    /// The tower at a field that has one, for somebody who has come to land and is on nobody else's business.
    fn speak_to_tower(&mut self, dt: f64) {
        let ours = self.run.is_none() && self.demo.is_none() && self.helo.is_none() && self.pair.is_none() && !self.school.first() && self.flight.crashed.is_none();
        if !ours || self.menu.page != Page::Flying {
            return;
        }
        if self.tower.is_none() && matches!(self.now.approach.leg, Leg::Initial | Leg::Break | Leg::Final) {
            self.tower = self.flight.runway().and_then(|r| tower_of(self.land.map(), &r));
        }
        // Nobody with a remote has a button to spare for it, so it is answered for him once he has had time to read it.
        self.asked = if self.told_and_waiting() { self.asked + dt } else { 0.0 };
        self.talk |= self.device == Device::Remote && self.asked > ANSWERS;
        let heard = self.told_to_tower();
        self.talk = false;
        // Whoever teaches is not talked over.
        let teaching = self.school.learn(&self.now).caption.line.is_some();
        if let Some(tower) = &mut self.tower
            && (!teaching || tower.said().is_some())
        {
            tower.step(&heard, dt);
        }
    }
    fn told_and_waiting(&self) -> bool {
        self.tower.as_ref().is_some_and(|t| t.waiting(&self.told_to_tower()) != Waiting::Nothing)
    }
    fn told_to_tower(&self) -> tower::Heard {
        tower::Heard { leg: self.now.approach.leg, wheels: self.flight.jet.gear_locked(), on_ground: self.now.player.on_ground, talk: self.talk }
    }
    /// What is being said on the radio, and whether it is the player's turn.
    pub fn on_the_radio(&self) -> (Option<&tower::Said>, bool) {
        self.tower.as_ref().map_or((None, false), |t| (t.said(), t.waiting(&self.told_to_tower()) != Waiting::Nothing))
    }

    fn fly_as_a_crew(&mut self, input: &DeviceInput, raw: &DeviceInput, dt: f64) {
        // The first person's controls have been through the gate and fitted to them.
        let mut all = self.party;
        // Without a couch there is one person, who is always there.
        if all[0].is_some() || self.couch.people() == 0 {
            all[0] = Some(*input);
        }
        let Some(helo) = &mut self.helo else { return };
        for (who, order) in helo.read_crew(&all, dt) {
            match order {
                // Their menu is everybody's, and has been opened already.
                Order::Pause if who > 0 => {}
                Order::ChangeHandling => {
                    self.chooser = who;
                    self.change_handling();
                }
                _ => self.order(order, raw),
            }
        }
    }

    fn fly_as_a_pair(&mut self, input: &DeviceInput, raw: &DeviceInput, dt: f64) {
        let mut all = self.party;
        if all[0].is_some() || self.couch.people() == 0 {
            all[0] = Some(*input);
        }
        let Some(pair) = &mut self.pair else { return };
        for (who, order) in pair.read(&all, self.land.as_ref(), dt) {
            if who == 0 {
                self.order(order, raw);
            }
        }
    }

    /// Once, and in one line, to somebody for whom the stick is too much.
    fn offer_easy(&mut self, intent: &Intent, dt: f64) {
        let aside = self.is_aside();
        let known = &mut self.school.teacher.known;
        let Intent::Hands(c) = intent else { return };
        if known.offered || known.pilot || self.settings.easy || self.menu.page != Page::Flying || self.helo.is_some() || aside {
            return;
        }
        if self.struggle.watch(c.roll, self.now.gcas.flying, self.flight.crashed.is_some(), dt) {
            // And the drawing of the controls is there again for a while.
            known.forgets();
            known.offered = true;
            self.unsaved = true;
            self.note = Some(("TOO MUCH? EASY FLYING IS IN THE MENU, UNDER HELP", 9.0));
        }
    }

    fn fly_mission(&mut self, input: &DeviceInput, raw: &DeviceInput, dt: f64) -> Intent {
        let Some(run) = &mut self.run else { return Intent::Thumb(Thumb::default()) };
        let remote = self.device == Device::Remote;
        run.remote &= remote;
        let (eye, knots) = (run.eye(), run.mission.start.knots);
        // The remote has no other way to fly.
        let talks = run.talks()
            && match self.device {
                Device::Pad => raw.pressed & button::A != 0,
                Device::Remote => raw.pressed & button::CLICK != 0,
                // In the lower part of the glass, where it says so. Anywhere else a tap is the menu.
                Device::Touch => raw.pressed & button::A != 0 && raw.touch[1] < -0.2,
                _ => raw.keys_pressed & guns_core::key::SPACE != 0,
            };
        if talks {
            run.talk();
        }
        let (intent, look, orders) = if run.closed().is_some() {
            let glass = self.device == Device::Touch;
            if remote && self.hands.around || glass && self.settings.easy && raw.triggers[1] > 0.5 {
                run.go_around();
            }
            // One thumb leans on what the jet does. A stick or keys with help lean on it as well.
            let (intent, mut orders) = if self.settings.easy && !remote && !glass {
                let eased = self.hands.easy(input, &self.now.player, dt, knots * KT);
                (eased.intent, eased.orders)
            } else {
                self.hands.fly(input, &self.now, dt)
            };
            orders.retain(|o| !(talks && *o == Order::Pause || *o == Order::Again || *o == Order::Gear && (self.settings.easy || self.now.player.on_ground)));
            (intent, false, orders)
        } else if run.trail().is_some() {
            let (intent, mut orders) = self.hands.stick(input, &self.now, dt);
            orders.retain(|o| !talks || *o != Order::Pause);
            (intent, false, orders)
        } else if run.ride().is_some() {
            // Nothing but the aircraft's own controls will take it over the top.
            let (intent, orders) = self.hands.stick(input, &self.now, dt);
            (intent, false, orders)
        } else if self.settings.easy || remote {
            let eased = self.hands.easy(input, &self.now.player, dt, knots * KT);
            let glass = self.device == Device::Touch;
            // On glass a second thumb looks round, and any look at all is one at whoever is watching.
            // With a remote there is no button for it, so the pilot looks round by himself when he has been asked to.
            let look = eased.look || glass && raw.right.iter().any(|v| v.abs() > 0.2) || remote && run.wants_a_look(&self.now.player);
            let mut orders = eased.orders;
            if glass && raw.pressed & button::A != 0 {
                orders.push(Order::Pause);
            }
            (eased.intent, look, orders)
        } else {
            let (intent, orders) = self.hands.fly(input, &self.now, dt);
            let glass = self.device == Device::Touch && raw.right.iter().any(|v| v.abs() > 0.2);
            (intent, glass || Hands::wants_look(input), orders)
        };
        self.ring = if let Intent::Ring(ring) = &intent { Some(*ring) } else { None };
        // A head turns in about a quarter of a second.
        let wanted = eye.filter(|_| look).map_or([0.0; 2], |eye| head_toward(&self.now.player, eye));
        for (now, wanted) in self.flight.head.iter_mut().zip(wanted) {
            *now = math::approach(f64::from(*now), f64::from(wanted), 4.0 * dt) as f32;
        }
        if look && eye.is_some() {
            let [right, up] = [0, 1].map(|k| f64::from(self.flight.head[k]) * HEAD[k]);
            self.hands.look = crate::hands::Look { right, up };
        }
        for order in orders {
            self.order(order, raw);
        }
        intent
    }

    fn order(&mut self, order: Order, raw: &DeviceInput) {
        match order {
            Order::Pause => {
                self.pause();
                self.play(Cue::Back);
                self.gate.close(raw);
            }
            Order::Restart => {
                if let Some(run) = &mut self.run {
                    run.again();
                }
                self.restart();
            }
            Order::Again if self.helo.is_some() => self.restart(),
            Order::Again if self.now.approach.grade.is_some() => {
                self.begin = if self.begin == Begin::Overhead { Begin::Overhead } else { Begin::StraightIn };
                // The one it has just landed on.
                self.runway = self.flight.runway();
                self.restart();
            }
            Order::Again => {}
            Order::ChangeView => self.change_view(),
            // That button is for talking now.
            Order::ChangeHandling if self.tower.is_some() => {}
            Order::ChangeHandling => self.change_handling(),
            // The wheels are holding it up, so the button is free for something else.
            Order::ToTheRamp => self.flight.drive_off(self.land.as_ref()),
            Order::Gear if self.flight.rollout.is_some() => self.flight.drive_off(self.land.as_ref()),
            Order::Gear => {
                let down = !self.flight.jet.gear.down;
                self.flight.jet.gear.down = down;
                self.say(if down { "GEAR DOWN" } else { "GEAR UP" });
            }
            Order::Press => self.flight.press(),
            Order::Closer | Order::Looser => self.flight.wing.close_up(order == Order::Closer),
            // The first press brings him in close, where there is something to go under.
            Order::CrossUnder => self.flight.wing.closer_or_across(),
            Order::Card => self.show_controls(raw),
            Order::Timing => {
                self.settings.timing = !self.settings.timing;
                self.unsaved = true;
            }
        }
    }

    fn choose(&mut self, choice: Choice, raw: &DeviceInput) {
        match choice {
            Choice::Resume if self.run.as_ref().is_some_and(|r| r.stage != Stage::Fly) => self.go(Page::Viewing, raw),
            Choice::Restart if self.run.is_some() => {
                if let Some(run) = &mut self.run {
                    run.restart();
                }
                self.begin_pass();
                self.go(Page::Flying, raw);
            }
            // Its photographs are developed over the land they were taken over.
            Choice::Album if self.land.map().northern => {}
            Choice::Album => self.open_album(raw),
            Choice::Resume => {
                self.go(Page::Flying, raw);
            }
            Choice::Restart => {
                self.restart();
                self.go(Page::Flying, raw);
            }
            Choice::Else => {
                self.open_chooser();
                self.reader = Reader::default();
            }
            Choice::Mail => {
                self.after_mail = AfterMail::Menu;
                self.office = Some(Office::new(&mut self.inbox));
                self.reader = Reader::default();
                self.unsaved = true;
            }
            Choice::Day => self.on_with_the_day(raw),
            Choice::Flight => self.straight_to_the_flight(raw),
            Choice::EndDay => self.end_the_day(raw),
            Choice::HelicopterHelp => self.change_handling(),
            Choice::Seats if let Some(back) = &mut self.back => {
                back.swap();
                self.go(Page::Flying, raw);
            }
            Choice::Seats if let Some(tow) = &mut self.tow => {
                tow.swap();
                self.go(Page::Flying, raw);
            }
            Choice::Seats if let Some(nordo) = &mut self.nordo => {
                nordo.swap(self.land.as_ref());
                self.go(Page::Flying, raw);
            }
            Choice::Seats => {
                if let Some(crew) = self.helo.as_mut().and_then(|h| h.crew.as_mut()) {
                    crew.change_seats();
                }
                if let Some(pair) = &mut self.pair {
                    // In somebody else's jet it begins again.
                    pair.change_seats();
                    pair.again(self.land.as_ref());
                }
                self.go(Page::Flying, raw);
            }
            Choice::Leave => {
                self.couch.leave(self.chooser);
                self.go(Page::Flying, raw);
            }
            Choice::HelicopterControls => self.turn_card(Card::Controls),
            Choice::View if let Some(pair) = &mut self.pair => {
                pair.change_view(self.chooser);
                self.go(Page::Flying, raw);
            }
            Choice::View => self.change_view(),
            Choice::Home => {
                self.flight.go_home();
                self.go(Page::Flying, raw);
            }
            Choice::Radio => {
                self.radio.turn();
                self.unsaved = true;
            }
            Choice::Sound => {
                // Turned right down and then switched on again, it has to be heard.
                self.settings.sound = self.settings.gain() == 0.0;
                self.settings.volume = self.settings.volume.max(1);
                self.unsaved = true;
            }
            Choice::Steer => {
                let tilts = self.settings.steer == Some(Steer::Tilt);
                self.steer(if tilts { Steer::Thumb } else { Steer::Tilt });
            }
            Choice::Credits => self.turn_card(Card::Credits),
            Choice::Comfort => {
                self.desk = Some(Desk { item: 1, ..Default::default() });
                self.reader = Reader::default();
            }
            Choice::Skip => {
                self.school.skip();
                self.unsaved = true;
                self.go(Page::Flying, raw);
                self.begin_mission(self.first_here());
            }
            Choice::Classic => self.leaving = true,
            Choice::End => {
                self.inbox.turn_back();
                self.daily = false;
                (self.run, self.runway, self.helo, self.craft) = (None, None, None, Craft::Raptor);
                self.nothing_beside();
                self.begin = Begin::Air;
                self.restart();
                self.go(Page::Title, raw);
            }
        }
    }

    fn go(&mut self, page: Page, raw: &DeviceInput) {
        log::info!("{page:?}");
        if page == Page::Flying {
            self.tilt.centre();
        }
        // The title is seen from outside, and every other page from where the player left the camera.
        self.cut |= (page == Page::Title) != (self.menu.page == Page::Title);
        self.menu = Menu { page, item: 0, ..self.menu };
        self.desk = None;
        self.elsewhere = None;
        self.office = None;
        self.gate.close(raw);
        self.reader = Reader::default();
        self.card = None;
    }

    fn turn_card(&mut self, card: Card) {
        self.card = if self.card == Some(card) { None } else { Some(card) };
    }

    /// The days of a campaign, as a pack: see inbox/mail.rs. They take the place of the sample the game has built in, each with a record of its own.
    pub fn give_mail(&mut self, pack: &str) {
        match crate::inbox::mail::pack(pack) {
            Ok(p) if p.days.is_empty() => {}
            Ok(p) => {
                self.inbox = Inbox::read(self.inbox.write().as_bytes(), p.days, p.sample);
                self.radio.give(p.stations);
                self.props = Props::new(p.props);
            }
            Err(faults) => faults.iter().for_each(|f| log::error!("mail: line {}: {}", f.line, f.what)),
        }
        self.office = None;
        // A page that begins in the middle of a day has it only now.
        self.daily = self.inbox.step.is_some() && (self.settings.over == Some(Go::Day) || self.inbox.is_away());
        if self.settings.over == Some(Go::Day) && self.foot.is_none() && self.land.map().northern {
            self.bound = Some(Go::Day);
            self.set_out();
        }
        self.mind_the_menu();
    }

    /// What the menu says of the day. It can change while somebody is in it, and what is lit stays lit.
    fn mind_the_menu(&mut self) {
        let day = match (self.inbox.steps().is_empty(), self.daily, &self.foot) {
            (false, true, Some(_)) => Daily::Walks,
            (false, true, None) => Daily::Flies,
            (false, false, _) if self.inbox.step.is_some() => Daily::Begun,
            (false, ..) => Daily::Offered,
            _ => Daily::None,
        };
        let mail = !self.inbox.days.is_empty();
        if (day, mail) != (self.menu.day, self.menu.mail) {
            let had = self.menu.choices().get(self.menu.item).copied();
            (self.menu.day, self.menu.mail) = (day, mail);
            self.menu.item = self.menu.choices().iter().position(|c| Some(*c) == had).unwrap_or(0);
        }
    }

    /// Begin the day, or go on with it: after its flight, with whatever comes next.
    fn on_with_the_day(&mut self, raw: &DeviceInput) {
        let flown = self.daily && self.foot.is_none();
        self.inbox.sit_down();
        let step = self.inbox.step.map_or(0, |s| s + usize::from(flown));
        self.go_to_step(step, raw);
    }

    /// The step that comes now, from wherever he is.
    fn go_to_step(&mut self, step: usize, raw: &DeviceInput) {
        self.unsaved = true;
        let steps = self.inbox.steps();
        match steps.get(step) {
            None => return self.end_the_day(raw),
            Some(Step::Fly(_)) => return self.straight_to_the_flight(raw),
            Some(_) => {}
        }
        // He walks on from where he is, if he is on foot in it now.
        let next = self.foot.as_mut().filter(|_| self.daily).zip(day::errand(self.inbox.day(), steps, step).ok().flatten());
        self.inbox.step = Some(step);
        if let Some((foot, errand)) = next {
            foot.goes_on(errand, self.land.as_ref());
            return self.go(Page::Flying, raw);
        }
        self.fly_to(Go::Day, raw);
        self.daily = true;
    }

    /// From any step of it, with one press more if there is a chore.
    fn straight_to_the_flight(&mut self, raw: &DeviceInput) {
        let (office, did) = Office::straight(&mut self.inbox);
        if let Mailed::Fly(go) = did {
            return self.fly_the_day(go, raw);
        }
        self.pause_from(raw);
        self.after_mail = AfterMail::Here;
        self.office = Some(office);
    }

    /// He has got there. Behind a door there is the mail.
    fn done_a_step(&mut self, raw: &DeviceInput) {
        let step = self.inbox.step.unwrap_or(0);
        if !matches!(self.inbox.steps().get(step), Some(Step::Mail(_))) {
            return self.go_to_step(step + 1, raw);
        }
        self.pause_from(raw);
        self.after_mail = AfterMail::On;
        self.office = Some(Office::new(&mut self.inbox));
    }

    fn fly_the_day(&mut self, go: Go, raw: &DeviceInput) {
        self.fly_to(go, raw);
        self.inbox.set_off();
        self.daily = !self.inbox.steps().is_empty();
        self.told_day = false;
    }

    /// Have done with it, wherever he is in it. The next begins at home, or at the mail.
    fn end_the_day(&mut self, raw: &DeviceInput) {
        let more = self.inbox.end_the_day();
        (self.daily, self.unsaved) = (false, true);
        self.foot = None;
        if more && !self.inbox.steps().is_empty() {
            return self.go_to_step(0, raw);
        }
        self.settings.over = self.settings.over.filter(|go| *go != Go::Day);
        self.choose(Choice::End, raw);
        if more {
            self.pause_from(raw);
            self.after_mail = AfterMail::Menu;
            self.office = Some(Office::new(&mut self.inbox));
        }
    }

    /// The step he is at, where it begins. False when there is none, and he is to fly.
    fn begin_step(&mut self) -> bool {
        let (day, steps, step) = (self.inbox.day(), self.inbox.steps(), self.inbox.step.unwrap_or(0));
        let (Ok(Some(errand)), Ok(stands)) = (day::errand(day, steps, step), day::stands(steps, step)) else { return false };
        self.set_an_errand(errand);
        if let Some(foot) = &mut self.foot {
            foot.leave_the_truck(&stands.truck, self.land.as_ref());
        }
        self.daily = true;
        true
    }

    fn at_the_mail(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let p = self.reader.read(input);
        let room = Room { glass: self.glass, wide: self.wide() };
        let tap = (self.device == Device::Touch && p.choose).then(|| [(input.touch[0] + 1.0) * 0.5 * room.wide, (1.0 - input.touch[1]) * 0.5 * HEIGHT]);
        let Some(office) = &mut self.office else { return };
        match office.obey(&mut self.inbox, p, tap, &room) {
            Mailed::Nothing => {}
            Mailed::Moved => self.play(Cue::Move),
            Mailed::Leave => {
                self.office = None;
                self.play(Cue::Back);
                // Out of the door again, and on.
                match self.after_mail {
                    AfterMail::Menu => {}
                    AfterMail::Here => self.go(Page::Flying, raw),
                    AfterMail::On => self.go_to_step(self.inbox.step.map_or(0, |s| s + 1), raw),
                }
            }
            Mailed::Chose => {
                self.unsaved = true;
                self.play(Cue::Choose);
            }
            Mailed::Fly(go) => {
                self.play(Cue::Choose);
                self.fly_the_day(go, raw);
            }
        }
    }
    /// Whether letters are for the mail, and a letter of them.
    pub fn writes(&self) -> bool {
        self.office.as_ref().is_some_and(Office::writes)
    }
    pub fn write(&mut self, letter: char) {
        if let Some(office) = &mut self.office {
            office.write(letter, &self.inbox);
        }
    }

    fn open_chooser(&mut self) {
        self.elsewhere = Some(Chooser::new(self.flown, self.land.map(), self.glass.is_some(), self.couch.people()));
        self.reader = Reader::default();
    }

    /// The page of things to fly.
    fn choose_a_flight(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let Some(mut at) = self.elsewhere else { return };
        let p = self.reader.read(input);
        let did = match self.glass {
            Some(g) if self.device == Device::Touch && p.choose => at.touch(&g, self.wide(), input),
            _ => at.press(p),
        };
        self.elsewhere = (did != Press::Close).then_some(at);
        match did {
            Press::Nothing => {}
            Press::Close => self.play(Cue::Back),
            Press::Moved => self.play(Cue::Move),
            Press::Did(line) => {
                self.play(Cue::Choose);
                match (at.flies(line), line) {
                    (Some(go), _) => self.fly_to(go, raw),
                    (_, Line::Light) => {
                        self.career.turn_light();
                        self.unsaved = true;
                    }
                    (_, Line::Day) => self.turn_day(),
                    _ => {}
                }
            }
        }
    }

    /// Another day over Alaska, or another hour of it.
    pub fn turn_day(&mut self) {
        self.settings.when = self.settings.when.next();
        self.unsaved |= self.settings.over.is_some();
        // A mission has its own.
        if self.run.is_none() {
            self.conditions = self.settings.when.conditions(self.land.map());
        }
    }

    /// Something has begun: it is not new any more, and the page opens there next time.
    fn is_flown(&mut self, go: Go) {
        self.flown = Some(go);
        // What the game opens with is nobody's choice, and nothing to write down by itself.
        self.unsaved |= self.career.tries(go) && self.touched;
    }

    /// Every line of the menu that is open, by a plain name: for whoever tests the game by pressing on it.
    pub fn told(&self) -> Vec<Told> {
        if self.menu.page != Page::Paused || self.card.is_some() {
            return Vec::new();
        }
        let (glass, wide) = (self.glass.as_ref(), self.wide());
        let column = |names: Vec<(String, String)>, lit: usize| -> Vec<Told> {
            let areas = glass.map(|g| g.lines(wide, names.len()));
            let area = |i: usize| areas.as_ref().map(|a| a[i]);
            names.into_iter().enumerate().map(|(i, (name, says))| Told { name, says, area: area(i), lit: i == lit, column: 0 }).collect()
        };
        if let Some(office) = &self.office {
            let lines = office.told(&self.inbox, &Room { glass: self.glass, wide });
            return lines.into_iter().map(|(name, area)| Told { name, says: String::new(), area: Some(area), lit: false, column: 0 }).collect();
        }
        if let Some(at) = &self.elsewhere {
            return at.told(glass, wide, self.school.learn(&self.now).learner, self.settings.when, &self.career);
        }
        if let Some(d) = &self.desk {
            let rows = crate::desk::lines(d, &self.settings, &self.school.teacher.known, self.device);
            return column(rows.iter().map(|(name, value, _)| (name.to_lowercase(), value.to_string())).collect(), d.item);
        }
        column(self.menu.choices().iter().map(|c| (format!("{c:?}").to_lowercase(), String::new())).collect(), self.menu.item)
    }

    /// Fly something else, from its beginning.
    pub fn fly_to(&mut self, what: Go, raw: &DeviceInput) {
        self.inbox.turn_back();
        self.daily = false;
        self.bound = Some(what);
        self.settings.over = Some(what);
        self.unsaved = true;
        self.go(Page::Flying, raw);
        if what.map() != self.land.map() {
            // It is fetched while the player flies on here.
            self.waiting = None;
            return self.note = Some((on_the_way(what.map()), 60.0));
        }
        self.set_out();
    }

    /// The page of help, text, units and buttons.
    fn at_the_desk(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let Some(mut desk) = self.desk else { return };
        let wide = self.wide();
        let comfort = &mut self.settings.comfort;
        if desk.moving != Moving::No {
            desk.listen(comfort, raw);
            self.desk = Some(desk);
            self.unsaved = true;
            // The press that ended it is not a press here.
            self.gate.close(&comfort.settle(raw));
            return;
        }
        let rows = Desk::rows(comfort, self.device, self.settings.help);
        let mut p = self.reader.read(input);
        if Device::from_u32(input.device) == Device::Touch && p.choose {
            match self.glass.and_then(|g| g.line_at(wide, rows.len(), input)) {
                Some(row) => desk.item = row,
                // Beside the page is a way out of it.
                None => (p.choose, p.back) = (false, true),
            }
        }
        if p.up {
            desk.item = desk.item.saturating_sub(1);
        }
        if p.down {
            desk.item = (desk.item + 1).min(rows.len() - 1);
        }
        desk.item = desk.item.min(rows.len() - 1);
        self.desk = if p.back { None } else { Some(desk) };
        if !p.choose || p.back {
            return;
        }
        self.unsaved = true;
        match rows[desk.item] {
            Row::Done => self.desk = None,
            Row::Pilot => {
                let known = &mut self.school.teacher.known;
                known.pilot = !known.pilot;
                self.settings.help = !known.pilot;
                self.hands.help = self.settings.help;
                self.school.skip();
            }
            Row::Easy => {
                self.settings.easy = !self.settings.easy;
                self.hands = Hands::holding(self.now.player.throttle, self.settings.help, self.settings.easy);
            }
            Row::Help => {
                self.settings.help = !self.settings.help;
                self.hands.help = self.settings.help;
            }
            Row::Handling => self.change_handling(),
            Row::Controls => {
                self.desk = None;
                self.turn_card(Card::Controls);
            }
            Row::Text => comfort.large = !comfort.large,
            Row::Units => comfort.metric = !comfort.metric,
            Row::Radio => self.settings.captions = !self.settings.captions,
            Row::Sight => {
                self.settings.sight = !self.settings.sight;
                self.flight.body.on = self.settings.sight;
            }
            Row::Climb => comfort.up = !comfort.up,
            Row::Ring => comfort.ring = if comfort.ring == End::Left { End::Right } else { End::Left },
            Row::Faces => comfort.change_faces(self.couch.model(self.chooser)),
            Row::Hands => {
                comfort.reach = match comfort.reach {
                    Reach::Both => Reach::Left,
                    Reach::Left => Reach::Right,
                    Reach::Right => Reach::Both,
                }
            }
            Row::Move => {
                desk.moving = Moving::Which;
                self.desk = Some(desk);
            }
            Row::PutBack => comfort.put_back(),
        }
    }

    /// Stop the flight where it is. The player starts it again.
    pub fn pause(&mut self) {
        self.menu.first = self.school.first();
        // What other hands have a button for.
        self.menu.home = self.device == Device::Remote && self.may_go_home();
        // And that a controller may have a stick to click for, or may not.
        let few = matches!(self.device, Device::Remote | Device::Pad);
        (self.menu.radio, self.menu.views) = (few && self.by_a_radio() && self.radio.is_here(), few && self.pair.is_some());
        self.menu.pause();
        self.reader = Reader::default();
    }

    /// The app is leaving the screen.
    pub fn suspend(&mut self) {
        self.pause();
        self.clock.forget();
        self.listen(false);
    }

    /// Fly on as if the player had chosen to.
    pub fn resume(&mut self) {
        if self.menu.page == Page::Paused {
            self.choose(Choice::Resume, &DeviceInput::default());
        }
    }

    /// Begin a flight there now, whatever is going on.
    pub fn start(&mut self, begin: Begin) {
        self.touched = true;
        (self.begin, self.menu.page) = (begin, Page::Flying);
        self.fly_free();
    }

    /// The mission from the beginning, as from the button at its end.
    pub fn another_go(&mut self) {
        if let Some(run) = &mut self.run {
            run.restart();
            self.begin_pass();
        }
    }

    /// In to his wing, and from there under him: what X does.
    pub fn closer(&mut self) {
        self.flight.wing.closer_or_across();
    }

    /// Have whoever the player is flying beside go round in a turn, at this bank in degrees.
    pub fn lead_turns(&mut self, bank: f64) {
        if let Some((id, _)) = self.flight.wing.with {
            let knots = self.flight.jet.cas() / KT;
            self.flight.wing.order(id, wing::Order::Turn { bank, knots });
        }
    }

    /// So many others in the sky ahead, stacked in layers a thousand feet apart, all going round the same way.
    pub fn fill_the_sky(&mut self, many: u32) {
        let jet = &self.flight.jet;
        let ahead = jet.vel.flat().unit_or(V3::FORWARD);
        self.flight.wing.friends.extend(wing::stack(many, jet.pos + ahead * 3_600.0 - V3::UP * 300.0, 100));
    }

    fn restart(&mut self) {
        if let Some(pair) = &mut self.pair {
            return pair.again(self.land.as_ref());
        }
        if let Some(life) = &mut self.life {
            life.restart();
        }
        if let Some(run) = &mut self.run {
            if self.flight.crashed.is_some() {
                run.retry();
            }
            return self.begin_pass();
        }
        if let Some(mut bush) = self.bush.take() {
            bush.again(self.land.as_ref());
            return self.fly_bush(*bush);
        }
        if let Some(back) = self.back.take() {
            return self.back_up(back.again());
        }
        if let Some(tow) = self.tow.take() {
            return self.pull(tow.again(self.land.as_ref()));
        }
        if let Some(quad) = self.quad.take() {
            return self.fly_the_drone(quad.again(self.land.as_ref()));
        }
        if self.daily && self.foot.is_some() && self.begin_step() {
            return;
        }
        if let Some(foot) = self.foot.take() {
            return self.go_on_foot(foot.again(self.land.as_ref()));
        }
        if let Some(wheels) = self.wheels.take() {
            return self.drive(wheels.again(self.land.as_ref()));
        }
        if let Some(mut nordo) = self.nordo.take() {
            nordo.again(self.land.as_ref());
            return self.beside_the_jet(*nordo);
        }
        if let Some(helo) = &self.helo {
            let again = helo.again(self.settings.helicopter, self.land.as_ref());
            return self.fly_helicopter(again);
        }
        let fallen = self.flight.crashed.is_some().then_some(&self.flight.jet);
        let jet = self.craft == Craft::Raptor;
        let first = if jet && self.begin == Begin::Air && !self.land.map().northern { self.school.begin(self.settings.handling, fallen, self.land.as_ref()) } else { None };
        let map = self.land.map();
        let runway = self.runway.or_else(|| self.land.runway());
        let flight = match runway {
            _ if first.is_some() => first.unwrap_or_else(|| Flight::over(map, self.settings.handling)),
            Some(runway) if self.begin == Begin::Ramp && self.land.ways().is_some() => {
                let ways = self.land.ways().expect("asked above");
                Flight::on_the_ramp(self.settings.handling, &runway, &ways, self.land.as_ref(), true)
            }
            _ if self.begin == Begin::Join => Flight::behind_a_leader(map, self.settings.handling),
            Some(runway) => Flight::from(self.begin, self.settings.handling, &runway, map),
            None => Flight::over(map, self.settings.handling),
        };
        self.fly_on(if jet { flight } else { flight.in_the_trainer() });
        // The lessons in landing are about the jet.
        if let (true, Begin::Overhead, Some(runway)) = (jet, self.begin, runway) {
            self.school.begin_landing(&self.settings, &runway);
        } else if matches!(self.begin, Begin::Join | Begin::Ramp) {
            self.school.begin_behind(&self.settings);
        } else if !jet || self.begin != Begin::Air {
            self.school.dismiss();
        }
    }

    /// Back a C-17 up. It is beside the jet in the game as the helicopter is.
    pub fn back_up(&mut self, back: Back) {
        self.now = back.frame(self.land.as_ref());
        self.helo = None;
        self.nothing_beside();
        self.back = Some(Box::new(back));
        self.first_moment();
        self.conditions = Conditions::north(self.land.map(), SEPTEMBER_4, 17.0, weather_over(self.land.map()));
    }
    /// Something to be done, by truck and on foot. The aircraft that the flight at its end begins with stand there already.
    pub fn set_an_errand(&mut self, errand: errand::Errand) {
        let stands = match errand.gives {
            Gives::Flight(Go::Ramp06) | Gives::Step => self.land.ways().zip(self.land.runway()).map(|(ways, runway)| {
                let flight = Flight::on_the_ramp(self.settings.handling, &runway, &ways, self.land.as_ref(), true).frame(self.land.as_ref());
                let mut all = flight.others;
                // His own has another number than he has himself, and nobody in it yet.
                let mut own = guns_core::JetFrame { id: guns_core::JetId(8_900), running: 0.0, ..flight.player };
                own.surfaces.signs.apart = true;
                all.push(own);
                all
            }),
            _ => None,
        };
        self.go_on_foot(Foot::new(errand, stands.unwrap_or_default(), self.land.as_ref()));
    }
    fn go_on_foot(&mut self, foot: Foot) {
        self.now = foot.frame();
        self.helo = None;
        self.nothing_beside();
        self.foot = Some(Box::new(foot));
        self.first_moment();
    }
    pub fn props(&self) -> &Props {
        &self.props
    }
    pub fn on_foot(&self) -> Option<&Foot> {
        self.foot.as_deref()
    }

    /// Fly the small drone.
    pub fn fly_the_drone(&mut self, quad: Practice) {
        self.now = quad.frame();
        self.helo = None;
        self.nothing_beside();
        self.quad = Some(Box::new(quad));
        self.first_moment();
    }
    pub fn drone(&self) -> Option<&Practice> {
        self.quad.as_deref()
    }

    /// Drive something about on the ground.
    pub fn drive(&mut self, wheels: Wheels) {
        self.now = wheels.frame();
        self.helo = None;
        self.nothing_beside();
        self.wheels = Some(Box::new(wheels));
        self.first_moment();
    }
    /// Tow a jet.
    pub fn pull(&mut self, tow: Tow) {
        self.now = tow.frame(self.land.as_ref());
        self.helo = None;
        self.nothing_beside();
        self.tow = Some(Box::new(tow));
        self.first_moment();
        self.conditions = Conditions::north(self.land.map(), SEPTEMBER_4, 16.0, weather_over(self.land.map()));
    }
    pub fn towing(&self) -> Option<&Tow> {
        self.tow.as_deref()
    }
    pub fn driving(&self) -> Option<&Wheels> {
        self.wheels.as_deref()
    }
    /// The small aeroplane, which is beside the jet in the game too.
    pub fn fly_bush(&mut self, bush: Bush) {
        self.now = bush.frame(self.land.as_ref());
        self.helo = None;
        self.nothing_beside();
        self.bush = Some(Box::new(bush));
        self.first_moment();
        // Late enough for the stones to have shadows.
        self.conditions = Conditions::north(self.land.map(), SEPTEMBER_4, 17.6, weather_over(self.land.map()));
    }
    /// One of the bars by its number, for tests and pictures.
    pub fn begin_bar(&mut self, which: usize) {
        self.fly_bush(Bush::new(which, self.settings.help, self.land.as_ref()));
    }
    /// How high its wheels are.
    pub fn bar_height(&self) -> f64 {
        self.bush.as_ref().map_or(0.0, |b| b.wheels_up(self.land.as_ref()))
    }
    pub fn bushed(&self) -> Option<&Bush> {
        self.bush.as_deref()
    }
    /// Two jets with one radio between them.
    pub fn talk_with_hands(&mut self, round: u64, seats: [Option<usize>; 2]) {
        self.beside_the_jet(Nordo::new(self.land.as_ref(), round, seats));
    }
    fn beside_the_jet(&mut self, nordo: Nordo) {
        self.now = nordo.frame();
        self.helo = None;
        self.nothing_beside();
        self.nordo = Some(Box::new(nordo));
        self.first_moment();
    }
    pub fn nordo(&self) -> Option<&Nordo> {
        self.nordo.as_deref()
    }
    /// On from the numbers at the end of a go, as a press does.
    pub fn back_on(&mut self) {
        if let Some(back) = &mut self.back {
            back.go_on(false);
        }
    }
    pub fn backing(&self) -> Option<&Back> {
        self.back.as_deref()
    }

    fn fly_helicopter(&mut self, helo: HeloPlay) {
        self.nothing_beside();
        self.now = helo.frame(self.land.as_ref());
        self.helo = Some(helo);
        self.first_moment();
    }

    fn fly_on(&mut self, flight: Flight) {
        self.flight = flight;
        if self.demo.is_none() {
            self.flight.fill(guns_flight::f22::FUEL_LB);
            self.flight.body.on = self.settings.sight;
        }
        self.told_fuel = 0;
        self.tower = None;
        self.helo = None;
        self.nothing_beside();
        self.now = self.flight.frame(self.land.as_ref());
        self.school.join(&mut self.now, self.land.as_ref());
        self.first_moment();
    }

    /// The first moment of a flight is in `now`.
    fn first_moment(&mut self) {
        self.stand_among();
        self.menu.helicopter = self.helo.is_some();
        self.menu.backs = self.is_shared();
        self.menu.crew = self.pair.is_some() || self.helo.as_ref().is_some_and(|h| h.crew.is_some());
        // A mission has its own.
        if self.run.is_none() && self.pair.is_none() {
            self.conditions = match self.helo.as_ref().and_then(|h| h.scene.as_ref()) {
                Some(scene) => scene.conditions(self.land.map()),
                None => self.settings.when.conditions(self.land.map()),
            };
        }
        self.thump = 0.0;
        self.ring = None;
        self.flags.forget();
        self.before = self.now.clone();
        self.shown = self.now.clone();
        self.hands = Hands::holding(self.now.player.throttle, self.settings.help, self.settings.easy);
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
        if let Some(pair) = &mut self.pair {
            let easy = &mut pair.easy[self.chooser];
            *easy = !*easy;
            let words = if *easy { "EASY: LEAN, AND LET GO TO FLY LEVEL" } else { "THE JET'S OWN CONTROLS" };
            return self.say(words);
        }
        if let Some(crew) = self.helo.as_mut().and_then(|h| h.crew.as_mut()) {
            // Everybody has their own.
            let help = &mut crew.hands[self.chooser].help;
            *help = helo_hands::next(*help);
            if self.chooser == 0 {
                self.settings.helicopter = *help;
                self.unsaved = true;
            }
            let words = hud::words::helicopter_help(*help).1;
            return self.say(words);
        }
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
                    Some(fault) => log::info!("lost: {}", fault.words()),
                    None => {
                        log::info!("hit the ground");
                        if let Some(run) = &mut self.run {
                            run.crashed(&mut self.career);
                            self.unsaved = true;
                        }
                    }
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
                EventKind::AvoidOn => log::info!("the jet got out of somebody's way"),
                EventKind::Collided => log::info!("hit another aircraft"),
                _ => {}
            }
        }
    }

    fn feedback(&self) -> Feedback {
        let flying = self.menu.page == Page::Flying;
        let busy = flying || self.menu.page == Page::Viewing;
        let jet = &self.shown.player;
        let shake = if self.helo.is_none() && !self.is_aside() && self.flight.jet.buffet { 0.35 } else { 0.0 };
        let rumble = match self.crashed() {
            _ if !flying => [0.0; 2],
            Some(t) => [(1.0 - 2.0 * t).max(0.0) as f32; 2],
            None if let Some(tow) = &self.tow => tow.wheels.rumble(),
            None if let Some(quad) = &self.quad => quad.rumble(),
            None if let Some(foot) = &self.foot => if foot.drives { foot.truck.rumble() } else { [0.0; 2] },
            None if let Some(wheels) = &self.wheels => wheels.rumble(),
            None if let Some(bush) = &self.bush => [bush.rough() as f32 * 0.8, bush.rough() as f32],
            None if self.is_shared() => self.back.as_ref().and_then(|b| b.bump).map_or([0.0; 2], |t| [(1.0 - 2.0 * t).max(0.0) as f32; 2]),
            None if self.thump > 0.0 => [self.thump.min(1.0) as f32; 2],
            None => {
                let everyone = self.run.as_ref().map_or(0.0, |r| r.rumble());
                // The trainer's wing says by itself how near it is to its limit.
                let wing = if jet.kind == JetKind::Swift { 0.5 * jet.dials.shake } else { shake * math::ramp(jet.g.abs(), 3.0, 8.0) as f32 };
                [(0.12 * jet.burner).max(0.8 * everyone).max(0.4 * wing), wing.max(0.3 * everyone)]
            }
        };
        let crew = self.helo.as_ref().and_then(|h| Some((h.crew.as_ref()?, &h.flight))).filter(|_| flying && self.crashed().is_none());
        let others = std::array::from_fn(|i| crew.map_or([0.0; 2], |(c, flight)| c.rumble(i + 1, flight)));
        let others = if self.is_shared() { [rumble; PLACES - 1] } else { others };
        let rumble = crew.map_or(rumble, |(c, flight)| std::array::from_fn(|k| rumble[k].max(c.rumble(0, flight)[k])));
        let pair = self.pair.as_ref().filter(|_| flying);
        let rumble = pair.map_or(rumble, |p| p.rumble(0));
        let others = pair.map_or(others, |p| std::array::from_fn(|i| p.rumble(i + 1)));
        Feedback { system_back: self.menu.page == Page::Title, keep_awake: busy, timing: self.settings.timing, quiet: self.menu.page == Page::Paused, rumble, others }
    }

    /// Settings to keep, once after each change.
    pub fn unsaved(&mut self) -> Option<String> {
        std::mem::take(&mut self.unsaved).then(|| self.settings.write() + &self.radio.write() + &self.inbox.write() + &self.career.write() + &self.school.teacher.known.write())
    }

    fn camera(&self) -> (Camera, Seat) {
        let (camera, seat) = match self.menu.page {
            Page::Title => showing(&self.shown.player, self.seconds),
            _ => match self.viewed() {
                // A photograph is the shape of a photograph.
                Some((eye, snap)) => return (as_wide(snap.camera(eye), self.shape), Seat::Outside),
                None => match self.run.as_ref().filter(|r| r.is_watching()) {
                    Some(run) => (run.camera(&self.shown.player, self.camera_from(View::Chase).0), Seat::Outside),
                    None => {
                        let (camera, seat) = self.camera_from(self.settings.view);
                        match &self.run {
                            Some(run) if run.low().is_some_and(|l| l.is_looking_back()) => (run.chase(&self.shown.player, camera), Seat::Outside),
                            Some(run) if self.settings.view == View::Chase => (run.chase(&self.shown.player, camera), seat),
                            _ => (camera, seat),
                        }
                    }
                },
            },
        };
        // Somebody on the ground may look as closely as they like.
        if self.run.as_ref().and_then(|r| r.flypast()).is_some_and(|f| f.is_watched()) {
            return (camera, seat);
        }
        // And one pilot at another, across from his own cockpit.
        if self.nordo.is_some() {
            return (as_wide(camera, self.shape), seat);
        }
        (no_narrower(camera, self.shape), seat)
    }

    fn camera_from(&self, view: View) -> (Camera, Seat) {
        if let Some(bush) = &self.bush {
            let at = self.shown.player.pos;
            let inside = view == View::Cockpit;
            return (bush.camera(&self.shown.player, inside, self.land.height(at.x, at.z)), if inside { Seat::Cockpit } else { Seat::Outside });
        }
        if let Some(back) = &self.back {
            return (back.camera(&self.shown.player), Seat::Outside);
        }
        if let Some(tow) = &self.tow {
            return (tow.camera(self.land.as_ref()), Seat::Outside);
        }
        if let Some(quad) = &self.quad {
            return (quad.camera(), Seat::Outside);
        }
        if let Some(foot) = &self.foot {
            return (foot.camera(self.land.as_ref()), Seat::Outside);
        }
        if let Some(wheels) = &self.wheels {
            return (wheels.camera(self.land.as_ref()), Seat::Outside);
        }
        if let Some(nordo) = &self.nordo {
            return (nordo.camera(&self.shown), Seat::Outside);
        }
        match (&self.helo, view) {
            // Nothing outside the aircraft can see what this pilot sees.
            (Some(helo), _) if matches!(helo.scene, Some(Scene::Lift(_))) => helo_view::leaning(&self.shown.player, helo.hands.look),
            (Some(HeloPlay { crew: Some(crew), .. }), _) if crew.door => crew.camera(&self.shown.player),
            (Some(helo), View::Cockpit) if matches!(helo.scene, Some(Scene::Snow(_))) => helo_view::leaning(&self.shown.player, helo.hands.look),
            (Some(helo), View::Chase) if matches!(helo.scene, Some(Scene::Snow(_))) => helo_view::beside(&self.shown.player, helo.hands.look, &|at| helo.floor(self.land.as_ref(), at)),
            (Some(helo), _) if helo.crew.is_some() || view == View::Chase => {
                (helo.chase.camera(&self.shown.player, helo.hands.look, &|at| helo.floor(self.land.as_ref(), at)), Seat::Outside)
            }
            (Some(helo), _) => helo_view::cockpit(&self.shown.player, helo.hands.look),
            (None, _) if let Some(pair) = &self.pair => pair.camera(pair.panes()[0], self.shape),
            (None, _) => {
                let look = self.hands.look;
                // Whoever looks about by himself is left to it.
                let toward = self.run.as_ref().and_then(|r| r.duel()).filter(|_| look == Look::default()).map_or(Look::default(), |d| d.look(self.shape));
                camera(view, &self.shown.player, &self.chase, Look { right: look.right + self.glance + toward.right, up: look.up + toward.up })
            }
        }
    }

    /// One scene from each place the player can sit, to be drawn once while loading.
    pub fn rehearsal(&self) -> [Drawn<'_>; 2] {
        [View::Cockpit, View::Chase].map(|view| self.scene_from(self.camera_from(view)))
    }

    /// Height of the open sea, where that is flown over and not the land.
    pub fn sea(&self) -> Option<f64> {
        self.helo.as_ref().and_then(HeloPlay::sea)
    }

    /// Whether the picture about to be drawn is a cut from the last, once.
    /// How hard canvas and flags on the ground are shaken by the noise, 0 to 1.
    pub fn noise(&self) -> f32 {
        self.run.as_ref().and_then(|r| r.flypast()).map_or(0.0, |f| f.rumble())
    }

    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    pub fn scene(&self) -> Drawn<'_> {
        self.scene_from(self.camera())
    }

    fn scene_from(&self, (camera, seat): (Camera, Seat)) -> Drawn<'_> {
        let conditions = self.light_now();
        let exposure = self.helo.as_ref().and_then(|h| h.scene.as_ref()).map_or(1.0, |s| s.exposure());
        // Straight down the sea is nearly black, and there is somebody in it.
        let door = self.helo.as_ref().and_then(|h| h.crew.as_ref()).is_some_and(|c| c.door);
        let exposure = if door { 1.7 } else { exposure };
        Drawn { camera, seat, light: conditions.light(), weather: conditions.weather, time: self.seconds, exposure, frame: &self.shown }
    }

    /// How many pictures share the display.
    pub fn panes(&self) -> usize {
        self.pair.as_ref().filter(|_| self.menu.page != Page::Title).map_or(1, |p| p.panes().len())
    }
    /// The place of whoever has the menu.
    pub fn chooser(&self) -> usize {
        self.chooser
    }
    /// The message across the middle of the screen.
    pub fn note(&self) -> Option<&'static str> {
        self.note.map(|(words, _)| words)
    }
    pub fn pair(&self) -> Option<&Pair> {
        self.pair.as_ref()
    }

    /// Draw everybody's picture in their part of the display. For when there is more than one of them.
    pub fn draw_panes(&mut self, renderer: &mut Renderer, display: (u32, u32), output: &guns_render::wgpu::TextureView) {
        let Some(pair) = &self.pair else { return };
        let panes = guns_render::panes::cut(display, self.panes());
        renderer.split(&panes);
        self.dress(renderer);
        let conditions = self.light_now();
        let scenes: Vec<Drawn> = (pair.panes().into_iter().zip(&panes))
            .map(|(ship, [_, _, w, h])| {
                let (camera, seat) = pair.camera(ship, f64::from(*w) / f64::from((*h).max(1)));
                Drawn { camera, seat, light: conditions.light(), weather: conditions.weather, time: self.seconds, exposure: 1.0, frame: &pair.ships[ship].shown }
            })
            .collect();
        let (life, time) = (&mut self.life, self.shown.time);
        renderer.draw_panes(&scenes, output, |r, i| {
            let ([_, _, w, h], camera) = (panes[i], scenes[i].camera);
            if let Some(life) = life {
                r.life.show(life.picture(&Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(w) / f64::from(h.max(1))), time));
            }
        });
    }

    pub fn overlay(&self, display: (u32, u32)) -> Overlay {
        let buttons = self.picture_buttons();
        let camera = self.camera().0;
        let mission = self.run.as_ref().map(|run| page::View {
            run,
            career: &self.career,
            camera: self.camera().0,
            jet: &self.shown.player,
            time: self.shown.time,
            device: self.device,
            waiting: !self.touched,
            easy: self.settings.easy || self.device == Device::Remote,
            ring: self.ring,
            buttons: &buttons,
            lit: self.lit,
            note: self.note.map(|(words, _)| words),
            glass: self.glass,
            comfort: &self.settings.comfort,
            inside: self.settings.view == View::Cockpit,
            dials: hud::has_dials(self.settings.view, &self.shown.player),
            wing: &self.shown.wing,
            helped: self.settings.help,
        });
        let mut o = hud::draw(
            &Shown {
                menu: &self.menu,
                frame: &self.shown,
                camera: self.camera().0,
                view: self.settings.view,
                settings: &self.settings,
                device: self.device,
                card: self.card,
                // Before anything else, because until then a thumb is all there is.
                note: if self.wakes_tilt() && self.menu.page == Page::Flying { Some(glass::WAKE_TILT) } else { self.note.map(|(words, _)| match self.device {
                    Device::Touch if words == WHERE_HELP_IS => glass::FIRST_HINT,
                    Device::Touch if words == glass::NEXT_HINT && self.is_tilted() => glass::TILT_HINT,
                    Device::Touch if words == glass::NEXT_HINT && !self.settings.easy => glass::STICK_HINT,
                    _ => words,
                }) },
                crashed: self.crashed(),
                fault: match &self.helo {
                    Some(helo) => helo.fault(),
                    None => self.flight.fault.map(|f| f.words()),
                },
                bush: self.bush.as_deref().map(|bush| (bush, bush::page::View { camera: &camera, land: self.land.as_ref(), glass: self.glass, inside: self.settings.view == View::Cockpit })),
                back: self.back.as_deref().map(|back| (back, BackView { camera: &camera, glass: self.glass, sofa: &self.sofa, time: self.seconds, floor: self.shown.player.pos.y - back::body::STANDS })),
                nordo: self.nordo.as_deref(),
                tow: self.tow.as_deref().map(|t| (t, tow::page::View { camera: &camera, glass: self.glass, sofa: &self.sofa, time: self.seconds, land: self.land.as_ref() })),
                quad: self.quad.as_deref().map(|q| (q, quad::page::View { camera: &camera, glass: self.glass })),
                foot: self.foot.as_deref().map(|f| (f, foot::page::View { camera: &camera, glass: self.glass, floor: self.land.height(f.ahead()[0], f.ahead()[1]) })),
                wheels: self.wheels.as_deref().map(|w| (w, wheels::page::View { glass: self.glass, sofa: &self.sofa, time: self.seconds })),
                helo: self.helo.as_ref(),
                pair: self.pair.as_ref(),
                sofa: &self.sofa,
                chooser: self.chooser,
                land: self.land.as_ref(),
                runway: self.flight.runway().or_else(|| self.land.runway()),
                landed: self.flight.rollout.and_then(|on| on.touchdown).and_then(|t| Some((self.flight.landing()?, t))),
                way_back: self.flight.can_drive_off(self.land.as_ref()),
                rotate: rotate_speed(&self.flight.jet),
                mission,
                album: (&self.career, self.leaf, self.kept_here()),
                north: self.land.map().northern,
                veil: self.veil.thick.max(self.helo.as_ref().and_then(|h| h.scene.as_ref()).map_or(0.0, Scene::veil)) as f32,
                timing: self.settings.timing.then_some(&self.timing.last),
                machine: &self.machine,
                radio: self.radio.name(),
                by_place: (0..PLACES).any(|i| self.couch.device(i) == Device::Pad && pads::is_unsure(self.couch.model(i))),
                boost: if self.speaks_of_boost() { self.hands.boost.word() } else { "" },
                learn: Learn { desk: self.desk, office: self.office.as_ref().map(|o| (o, &self.inbox)), elsewhere: self.elsewhere, radio: self.on_the_radio(), ..self.school.learn(&self.now) },
                glass: self.glass,
            },
            display,
        );
        if self.menu.page == Page::Flying {
            radio::page::draw(&mut o, &self.radio, self.glass, self.device, self.settings.captions);
        }
        if self.device == Device::Remote {
            remote_art::turn(&mut o, self.settings.comfort.ring, self.held);
        }
        o
    }

    /// What the radio says.
    pub fn overheard(&self) -> Option<&radio::programme::Said> {
        self.radio.says()
    }

    /// Whether somebody sits in a truck with a radio in it. Nobody talks over the first words of an errand.
    fn by_a_radio(&self) -> bool {
        match (&self.foot, &self.wheels) {
            (Some(f), _) => f.drives && (f.leg > 0 || f.age > f.told_for()),
            (_, Some(w)) => w.which == Which::Truck,
            _ => false,
        }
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

/// What a playtest may ask, which nobody who plays can see.
impl App {
    /// Who else is about.
    pub fn life(&self) -> Option<&Life> {
        self.life.as_ref()
    }
    /// The first flight is still going on.
    pub fn first_flight(&self) -> bool {
        self.school.first()
    }
    /// What is asked for in the first mission, or in a new seat.
    pub fn lesson(&self) -> Option<play::Deed> {
        self.school.play().and_then(|p| p.now())
    }
    /// The list of things to try, while there is one.
    pub fn tries(&self) -> Option<&play::Play> {
        self.school.play()
    }
    /// What is said and drawn on the screen now.
    pub fn caption(&self) -> Caption {
        self.school.learn(&self.now).caption
    }
    /// Hang nothing on this: what a landing lesson marks now, if there is one.
    pub fn landing_lesson(&self) -> bool {
        self.school.landing().is_some()
    }
    pub fn known(&self) -> &Known {
        &self.school.teacher.known
    }
}

/// Something that moves through a menu.
fn in_menu(input: &DeviceInput) -> bool {
    input.pressed | input.keys_pressed != 0 || input.left.iter().any(|v| v.abs() > 0.6)
}
