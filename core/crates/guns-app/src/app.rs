//! Ties the pieces together, once for each picture.

use crate::back::{self, Back, page::View as BackView};
use crate::bush::{self, Bush};
use crate::camera::{Chase, Eyes, View, as_wide, camera, no_narrower, showing};
use crate::circuit::rotate_speed;
use crate::career::{ALBUM, Career};
use crate::clock::Clock;
use crate::couch::{Couch, News, PLACES, Party};
use crate::crew::{Banner, Crew};
use crate::comfort::{Desk, Moving, Reach, Row};
use crate::craft::Craft;
use crate::demo::Demo;
use crate::diagram;
use crate::dogfight::gun::Help as AimHelp;
use crate::dogfight::{self, Fight, Phase};
use crate::flight::{Begin, Flight, Intent};
use crate::front::{self, Front, Next};
use crate::gaze::{At, Gaze, Into, usual_width, wider};
use crate::glass::{self, Buttons, Glass};
use crate::hands::{Gate, Hands, Look, Order, pressed, soften};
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
use crate::opening::{self, Opening};
use crate::own::Own;
use crate::nordo::Nordo;
use crate::radio::{self, Radio};
use crate::runway::Runway;
use crate::scene::{Kind, Outcome, Scene};
use crate::safety::PullUp;
use crate::settings::{LOUDEST, Settings, Steer};
use crate::struggle::Struggle;
use crate::when::{AUGUST_14, Conditions, SEPTEMBER_4, weather_over};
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
use crate::race::{self, AirRace, Ghost as RaceGhost};
use crate::rally::{self, Rally};
#[cfg(not(target_arch = "wasm32"))]
use crate::shootout::Shootout;
#[cfg(not(target_arch = "wasm32"))]
use crate::mine::space::Space;
use crate::wheels::save::DriveSave;
use crate::wheels::stages as wheels_stage;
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
use guns_core::{Controls, Device, DeviceInput, EventKind, Frame, Held, JetKind, V3, button, key, math, v3};
use guns_flight::{Handling, Power, f22, steady_wind};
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
pub(crate) const FAULT_SECONDS: f64 = 2.6;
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

/// How much of the stick keys give when pushed or pulled: the same number as `KEY_MOST` in hands.rs.
const KEYED: f64 = 0.72;
/// After the first mission, while they fly on.
/// Seconds that somebody has with a landing, or whatever it was, before he is asked what next.
const SETTLES: f64 = 3.0;
const MORE: &str = "MORE TO FLY IS IN THE MENU";
/// To somebody who joins while one person flies.
const TOGETHER: &str = "PLAYER 2 IS IN. Ⓐ: FLY IN FORMATION";
const HOIST: &str = "PLAYER 2 IS IN. Ⓐ: WORK THE HOIST";
const REMOTE_PAIR: &str = "PLAYER 2 IS IN. CLICK TO FLY IN FORMATION";
const REMOTE_HOIST: &str = "PLAYER 2 IS IN. CLICK TO WORK THE HOIST";
/// The first thing said, except on a phone.
/// Pounds. Ours, for flying near home: a real pair comes with each day's briefing.
const JOKER: f64 = 5_000.0;
const BINGO: f64 = dogfight::fight::ENOUGH[0];
const GO_HOME: &str = "GO HOME";
const PARK: &str = "PARK";
/// Nobody who is still firing answers by accident, seconds.
const ASKS_AFTER: f64 = 1.5;
/// As slow as this after a landing the jet is as good as parked, metres a second.
const ROLLS: f64 = 20.0;
const LOW_FUEL: &str = "MIN FUEL: GO HOME AND LAND";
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
    /// What else it leads to, by name: the other near duplicates of a line that turns, and what is behind it.
    pub rest: Vec<String>,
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

/// A press of the ring and the middle of a remote, for whoever finds a line by name: see [`App::way`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Down,
    Up,
    Choose,
    /// The line that is turned: on a pad and keys, right.
    Right,
    /// Out of the page that is open, to the one behind it: B, Escape, or the remote's Back.
    Back,
}

impl Way {
    /// The button of a pad for this press. The middle of a remote is a click where a pad has A.
    pub fn button(self) -> u32 {
        match self {
            Way::Down => guns_core::button::DOWN,
            Way::Up => guns_core::button::UP,
            Way::Right => guns_core::button::RIGHT,
            Way::Back => guns_core::button::B,
            Way::Choose => guns_core::button::A,
        }
    }
    /// The same for the keys.
    pub fn key(self) -> u32 {
        match self {
            Way::Down => key::DOWN,
            Way::Up => key::UP,
            Way::Right => key::RIGHT,
            Way::Back => key::ESCAPE,
            Way::Choose => key::ENTER,
        }
    }
    pub fn is_choose(self) -> bool {
        self == Way::Choose
    }
}

/// Where somebody goes who leaves the mail: back to the menu, back to where he stood, or out of the door and on with the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterMail {
    Menu,
    Front,
    Here,
    On,
}

/// A picture can arrive between flight steps. Save a new press until
/// one step has seen it. Only a held button can fire on later steps.
#[derive(Default)]
struct GunButton {
    held: bool,
    pending: bool,
}

impl GunButton {
    fn sample(&mut self, held: bool, pressed: bool) {
        self.pending |= pressed || (held && !self.held);
        self.held = held;
    }

    fn step(&mut self) -> bool {
        std::mem::take(&mut self.pending) || self.held
    }
}

pub struct App {
    land: Box<dyn Land>,
    /// Once there is land to live on.
    life: Option<Life>,
    /// Those in it who came with the mission.
    lodgers: Vec<u32>,
    settings: Settings,
    unsaved: bool,
    mine_bank: u32,
    mine_log: crate::mine::space::record::Log,
    menu: Menu,
    reader: Reader,
    gate: Gate,
    hands: Hands,
    clock: Clock,
    demo: Option<Demo>,

    flight: Flight,
    /// The dogfight, beside the jet in the game as the helicopter is. With nobody to fight it is only the gun.
    fight: Fight,
    /// Two jets in the air, until somebody takes one, and the moments after.
    opening: Option<Opening>,
    /// He came with a drive that he had left.
    return_drive: bool,
    /// The button for the gun is down, as the hands have it for this picture.
    trigger: GunButton,
    /// What slows the aircraft is held, as the hands have it for this picture.
    slowing: bool,
    /// A word on the radio in the fight, and seconds since it was said.
    word: Option<(crate::mission::words::Line, f64)>,
    /// Watch the current reference until released or the reference goes away.
    padlock: bool,
    head_pose: crate::head_pose::HeadPose,
    /// Seconds Play/Pause has been held continuously on a remote, so a quick tap toggles padlock while holding slows.
    remote_play_held: Option<f64>,
    /// Rising edge of the phone lock button.
    lock_held: bool,
    /// A second press goes straight to the nose. If held, return to this
    /// reference on release. Never carry the gesture across input devices.
    check_ahead: Option<(Device, f64)>,
    /// Nearest incoming round relative to the pilot, until the camera settles.
    gun_pass: Option<V3>,
    /// Position in the six-round sound cycle of each burst.
    gun_heard: [u32; 2],
    /// While it is the helicopter that is flown. The jet waits.
    helo: Option<HeloPlay>,
    /// While two people fly a jet each. The one jet waits.
    pair: Option<Pair>,
    /// What each of them has to try.
    sofa: Sofa,
    /// The same for the C-17, which never leaves the ground.
    back: Option<Box<Back>>,
    bush: Option<Box<Bush>>,
    /// Low-level pylon air race over Alaskan water, solo against a ghost or 2-4 players on one screen.
    race: Option<Box<AirRace>>,
    /// Best lap's ghost kept across restarts and retries in this session.
    race_ghost: Option<RaceGhost>,
    /// And for two jets with one radio between them.
    nordo: Option<Box<Nordo>>,
    /// And for something on four wheels.
    wheels: Option<Box<Wheels>>,
    boarding: Option<usize>,
    // A runway heat may start at the base or on the pass. Preserve both
    // places, including when the remaining driver chooses to play solo.
    trip_origin: Option<Box<Wheels>>,
    kart_origin: Option<Box<Wheels>>,
    // The return to base and the next visit to the pass are different places.
    on_pass: bool,
    parked_pass: Option<Box<Wheels>>,
    parked_drive: Option<Box<Wheels>>,
    excursion: Option<Box<Wheels>>,
    walk_on_arrival: bool,
    foot: Option<Box<Foot>>,
    quad: Option<Box<Practice>>,
    /// What burns somewhere, whoever fights it and with what.
    pub blaze: Option<Box<crate::blaze::Blaze>>,
    /// Preview flag to switch on the thermal heat pass over town or wildlife even without an active blaze.
    pub thermal_preview: bool,
    /// Aerial firefighting over the summer Alaskan hillside (helicopter + bucket and scooping aeroplane).
    air_fire: Option<Box<crate::blaze::air::AirFire>>,
    /// Remember once the player has learnt the water-drop control so the one-line hint is never shown again.
    air_fire_drop_known: bool,
    /// Persisted once the player has seen or used each one-time drone control hint.
    drone_hints: crate::blaze::drones::SeenHints,
    /// Whether charred-tree state has been sent to the landscape renderer.
    burnt_shown: bool,
    /// While it is the game on foot in the hangar. The jet waits.
    #[cfg(not(target_arch = "wasm32"))]
    shootout: Option<Box<Shootout>>,
    /// The last picture of it: what it asked of the graphics card, at what size, and how far between two steps it was.
    #[cfg(not(target_arch = "wasm32"))]
    hall: crate::shootout::Drawn,
    /// While it is the asteroid in open space. The jet waits.
    #[cfg(not(target_arch = "wasm32"))]
    moon: Option<Box<crate::lunar::Trip>>,
    #[cfg(not(target_arch = "wasm32"))]
    space: Option<Box<Space>>,
    #[cfg(not(target_arch = "wasm32"))]
    link: Option<crate::mine::link::Link>,
    #[cfg(not(target_arch = "wasm32"))]
    link_id: u32,
    #[cfg(not(target_arch = "wasm32"))]
    space_drawn: crate::mine::space::Drawn,
    #[cfg(not(target_arch = "wasm32"))]
    space_bench: Option<crate::mine::bench::SpaceBench>,
    /// The rally stage, against the clock.
    rally: Option<Box<Rally>>,
    // Only the surveyed road and scenery survive a return to Free Drive.
    hatcher: Option<Arc<rally::Stage>>,
    /// And for a jet that is towed.
    tow: Option<Box<Tow>>,
    /// By [`Craft`]. The jet's are always here.
    files: [Files; 6],
    /// Ask for the pickup's textured inside at most once once driving begins.
    pickup_asked: bool,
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
    /// The sensors have only now begun to speak, so the tap that asked for them may still be on its way here.
    tilt_woke: bool,
    /// Where a finger has the lever at the edge of the glass, 0..1, while it has it, and where it took it.
    slider: Option<(f64, f64)>,
    card: Option<Card>,
    /// The page of controls was asked for in the air, and the flight goes on when it is put away.
    peeking: bool,
    leaving: bool,
    /// He wants the kart race, which is another page of the website.
    karting: bool,
    /// Outside only for want of a cockpit, and whether that has come by now.
    outside: Option<bool>,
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
    /// And into his turns, or after somebody he fights. The stick as it was last held goes a little before the jet.
    gaze: Gaze,
    pull: Option<f64>,
    /// The screen is across a room.
    far: bool,
    /// Shake of the last touchdown, dying away: 1 is a firm one.
    thump: f64,
    advice_time: hud::Advice,
    note: Option<(&'static str, f64)>,
    /// Only the second seat can accept the flight it was offered.
    invitation: Option<(Go, &'static str, f64)>,
    /// Whether a remote is held for play, and for how long it has been. And what is to be said of what happens by itself.
    held: (bool, f64),
    pads: Pads,
    flags: Flags,
    diagram: diagram::Tracker,
    /// Seconds that the tower has waited for an answer.
    asked: f64,
    timing: Timing,
    machine: String,
    school: School,
    struggle: Struggle,
    /// How low the fuel was when anybody last said so: nothing, joker, bingo.
    told_fuel: u8,
    /// The fuel has ended a run, and the jet is on its way home for good.
    homeward: bool,
    /// Seconds since there was too little fuel for anything but going home.
    low_for: f64,
    /// Brought back to land: the jet holds the line down to the runway, and he leans on it.
    came_home: bool,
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
    /// What comes next, while that is asked. Only a shell has it, and tests that say so.
    front: Option<Front>,
    fronted: bool,
    /// The page before this one was left for what is flown now, and it is flown without being asked again.
    comes: bool,
    /// He is landing at the end of his first flight, and seconds since whatever is flown was over.
    first_day: bool,
    settled: f64,
    /// What is overheard in a truck.
    radio: Radio,
    wallets: [wheels::winter::Wallet;2],
    drive_save: DriveSave,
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

/// Every pickup in the picture wears the modelled body: those the driving knows all about, and any other whose
/// plain shell is among the bodies, such as a racer on giant tyres or one in the filmed clip.
fn show_trucks(jets: &mut guns_render::jets::Jets, life: &mut guns_render::life::Life, mut poses: Vec<guns_render::jets::CarBodyPose>,
    bodies: &[guns_render::guns_life::Body], snow: bool, time: f64) {
    for b in bodies.iter().filter(|b| b.shape == guns_render::guns_life::Shape::OwnTruck && (b.scale - 1.0).abs() < 0.01) {
        if poses.iter().all(|p| (p.floor - b.at).length_sq() > 0.25) {
            let occupied = b.vel.length_sq() > 0.01;
            poses.push(guns_render::jets::CarBodyPose::bare(b.at, b.turn, b.tint, occupied, snow, time));
        }
    }
    life.set_textured_trucks(poses.iter().map(|p| (p.floor, p.bare)).collect());
    for p in poses { jets.add_car_body(p); }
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
fn tower_of(map: &Map, runway: &Runway, calm: bool) -> Option<Tower> {
    let strips = map.runways.iter().flat_map(|r| [*r, r.other_way()]);
    let strip = strips.into_iter().find(|r| ["Home", "Elmendorf"].contains(&r.field) && Runway::from(r) == *runway)?;
    if calm { return Some(Tower::new("Lodger One Two",strip.field,strip.names[0],"calm".into())); }
    let wind = steady_wind(runway.threshold);
    let from = to_deg(wind.heading()) + 180.0 - if map.northern { COMPASS_OFF } else { 0.0 };
    let from = (from / 10.0).round().rem_euclid(36.0) as u32 * 10;
    Some(Tower::new("Lodger One Two", strip.field, strip.names[0], tower::wind(from, (wind.length() / KT).round() as u32)))
}

fn asks_for_controls(input: &DeviceInput, device: Device) -> bool {
    input.keys_pressed & key::TAB != 0 || device == Device::Pad && input.pressed & button::OPTIONS != 0
}

/// A secondary hand's guide-opening press must not also reach the aircraft.
fn guide_press(input: DeviceInput) -> DeviceInput {
    let mut out = DeviceInput { device: input.device, pads: input.pads, ..Default::default() };
    match Device::from_u32(input.device) {
        Device::Pad => {
            out.buttons = input.buttons & (button::OPTIONS | button::MENU);
            out.pressed = input.pressed & (button::OPTIONS | button::MENU);
        }
        Device::Keyboard => {
            out.keys = input.keys & (key::H | key::TAB | key::ESCAPE);
            out.keys_pressed = input.keys_pressed & (key::H | key::TAB | key::ESCAPE);
        }
        _ => {}
    }
    out
}

/// Traffic stops short of somebody who drives about, and of whatever stands on a road round here. How near somebody is who hoots.
fn give_way(life: Option<&mut Life>, props: &Props, somebody: Option<V3>, here: V3) -> Option<f64> {
    let all: Vec<V3> = somebody.into_iter().chain(props.barred(here, 900.0)).collect();
    life.filter(|_| !all.is_empty()).and_then(|l| l.give_way(&all, guns_core::DT))
}

fn next_return<T>(game: Option<T>, karts: Option<T>, pass: Option<T>) -> Option<T> {
    game.or(karts).or(pass)
}

#[test]
fn return_priority_matches_lean() {
    let mut rows = String::new();
    for mask in 0..8 {
        let [game,karts,pass] = [4,2,1].map(|bit| mask & bit != 0);
        let label = next_return(game.then_some("Game"),karts.then_some("Karts"),pass.then_some("Pass"));
        rows.push_str(label.unwrap_or("None"));
        rows.push('\n');
    }
    assert_eq!(rows,include_str!("../../../lean/vectors/return_trip.txt"));
}

/// What a hand on a stick, or on the arrows, asks of a jet that lands itself.
fn leaning(input: &DeviceInput) -> Thumb {
    let held = |keys: u32| f64::from(u8::from(input.keys & keys != 0));
    let x = soften(f64::from(input.left[0])) + held(key::RIGHT | key::D) - held(key::LEFT | key::A);
    let y = soften(f64::from(input.left[1])) + held(key::UP | key::W) - held(key::DOWN | key::S);
    Thumb { touching: x != 0.0 || y != 0.0, x: x.clamp(-1.0, 1.0), y: y.clamp(-1.0, 1.0), ..Default::default() }
}

impl App {
    /// `saved` is what [`App::unsaved`] last gave, or nothing.
    pub fn new(land: Box<dyn Land>, saved: &[u8], demo: bool) -> App {
        crate::words::install();
        let settings = Settings::read(saved);
        let mut school = School::read(saved);
        // The demo shows an ordinary flight.
        // Lessons and missions are all over the first map.
        let pacific = *land.map() == maps::PACIFIC;
        let north = land.map().northern;
        let conditions = settings.when.conditions(land.map());
        let bound = settings.over.filter(|go| !demo && go.map() == land.map());
        let first = if demo || north || pacific || bound.is_some() { None } else { school.begin(settings.handling, None, land.as_ref()) };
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
            mine_bank: crate::mine::contract::Contract::saved(saved),
            mine_log: crate::mine::space::record::Log::read(saved),
            menu: Menu::default(),
            reader: Reader::default(),
            gate: Gate::default(),
            // Nothing here changes how anything flies: coaching is marks, advice and lessons.
            hands: Hands::holding(now.player.throttle, true, settings.easy),
            clock: Clock::default(),
            demo: demo.then(Demo::default),
            flight,
            fight: Fight::new(&Career::default()),
            opening: None,
            return_drive: false,
            trigger: GunButton::default(),
            slowing: false,
            word: None,
            padlock: false,
            head_pose: Default::default(),
            remote_play_held: None,
            lock_held: false,
            check_ahead: None,
            gun_pass: None,
            gun_heard: [0; 2],
            helo: None,
            pair: None,
            sofa: Sofa::default(),
            back: None,
            bush: None,
            race: None,
            race_ghost: None,
            nordo: None,
            wheels: None,
            trip_origin: None,
            kart_origin: None,
            on_pass: false,
            parked_pass: None,
            boarding: None,
            parked_drive: None,
            excursion: None,
            walk_on_arrival: false,
            foot: None,
            quad: None,
            blaze: None,
            thermal_preview: false,
            air_fire: None,
            air_fire_drop_known: false,
            drone_hints: crate::blaze::drones::SeenHints::default(),
            burnt_shown: false,
            #[cfg(not(target_arch = "wasm32"))]
            shootout: None,
            #[cfg(not(target_arch = "wasm32"))]
            hall: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            moon: None,
            #[cfg(not(target_arch = "wasm32"))]
            space: None,
            #[cfg(not(target_arch = "wasm32"))]
            link: None,
            #[cfg(not(target_arch = "wasm32"))]
            link_id: 0,
            #[cfg(not(target_arch = "wasm32"))]
            space_drawn: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            space_bench: None,
            rally: None,
            hatcher: None,
            tow: None,
            files: [Files::Here, Files::Away, Files::Away, Files::Away, Files::Away, Files::Away],
            pickup_asked: false,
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
            tilt_woke: false,
            slider: None,
            card: None,
            peeking: false,
            leaving: false,
            karting: false,
            outside: None,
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
            gaze: Gaze::default(),
            pull: None,
            far: false,
            thump: 0.0,
            invitation: None,
            // The first flight has better things to say.
            advice_time: hud::Advice::default(),
            note: if learning { None } else { Some((WHERE_HELP_IS, 3.5)) },
            held: (false, f64::MAX),
            pads: Pads::default(),
            flags: Flags::default(),
            diagram: diagram::Tracker::default(),
            asked: 0.0,
            timing: Timing::default(),
            machine: String::new(),
            school,
            struggle: Struggle::default(),
            told_fuel: 0,
            homeward: false,
            low_for: 0.0,
            came_home: false,
            told_more: false,
            desk: None,
            elsewhere: None,
            inbox: Inbox::read(saved, Vec::new(), true),
            props: Props::default(),
            office: None,
            radio: Radio::read(saved),
            wallets: wheels::winter::Wallet::load(&String::from_utf8_lossy(saved)),
            drive_save: DriveSave::read(saved),
            daily: false,
            told_day: false,
            after_mail: AfterMail::Menu,
            front: None,
            fronted: false,
            comes: settings.going && bound.is_some(),
            first_day: false,
            settled: 0.0,
            flown: None,
            tower: None,
            talk: false,
            runway: None,
            bound: None,
            conditions,
        };
        app.fight = Fight::new(&app.career);
        #[cfg(not(target_arch = "wasm32"))]
        app.give_mail(crate::inbox::WEEK);
        if pacific && !demo {
            app.school.dismiss();
            app.note = None;
            app.menu.page = Page::Flying;
            app.start_drive_panes(1);
        } else if bound.is_some() {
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
        (self.waiting, self.runway, self.tower) = (None, None, None);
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
        self.bound = None;
        self.flown = None;
        self.craft = Craft::Raptor;
        self.fly_about();
    }

    fn fly_about(&mut self) {
        (self.run, self.waiting, self.runway, self.helo) = (None, None, None, None);
        self.nothing_beside();
        self.conditions = self.settings.when.conditions(self.land.map());
        self.restart();
    }

    /// A dogfight, over the land that is here: one aircraft against another with the gun, one after another. Nothing is fetched
    /// for it, so it begins with the press.
    fn start_a_fight(&mut self) {
        let sky = self.wheels.as_ref().map_or(self.drive_save.sky, |w| w.sky);
        (self.run, self.waiting, self.runway, self.helo, self.bound, self.tower) = (None, None, None, None, None, None);
        self.nothing_beside();
        self.school.dismiss();
        // Nor does he wait for what was on its way.
        self.note = None;
        self.craft = Craft::Raptor;
        // Over the flats where the fight with a camera begins, with room under him; anywhere else, where flights begin.
        let practice = list::find("halo").expect("it is in the list");
        let map = self.land.map();
        let mut flight = if map.northern {
            let [east, north] = practice.start.at;
            let clear = self.land.height(east, north) + 2_500.0;
            Flight::begin(self.settings.handling, v3(east, practice.start.height.max(clear), north), V3::from_heading(deg(practice.start.heading), 0.0), 420.0 * KT)
        } else {
            let start = Flight::over(map, self.settings.handling);
            let mut at = start.jet.pos;
            at.y = at.y.max(3600.0);
            Flight::begin(self.settings.handling, at, start.jet.vel.flat().unit(), 420.0 * KT)
        };
        flight.ready_to_fight();
        self.fly_on(flight);
        if map.northern {
            let pos = self.flight.jet.pos;
            self.conditions = sky.conditions(map, pos.y, 0.0);
            self.conditions.weather.blanket = None;
            self.conditions.weather.cumulus = self.conditions.weather.cumulus.min(0.06);
            self.drive_save.sky = sky;
        }
        self.fight.begin(&mut self.flight, self.land.as_ref());
    }

    /// Fly about from here: where, which way in degrees, and how fast in knots. For whoever keeps pictures of a place and for
    /// hands that are played by script.
    pub fn fly_from(&mut self, at: V3, heading: f64, knots: f64) {
        (self.run, self.waiting, self.runway, self.bound, self.helo) = (None, None, None, None, None);
        self.nothing_beside();
        self.school.dismiss();
        self.conditions = self.settings.when.conditions(self.land.map());
        self.fly_on(Flight::begin(self.settings.handling, at, V3::from_heading(deg(heading), 0.0), knots * KT));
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
        if self.wheels.as_deref().is_some_and(Wheels::is_open_world) && *self.land.map() == maps::ALASKA {
            return wheels::supplies::clearings();
        }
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
    /// The player has asked for the website's kart race.
    pub fn wants_karts(&self) -> bool {
        self.karting
    }
    /// The player has asked for it.
    pub fn wants_classic(&self) -> bool {
        self.leaving
    }

    /// Look on from outside, for a first visit that has no cockpit to sit in yet. Not remembered.
    pub fn begin_outside(&mut self) {
        (self.settings.view, self.outside) = (View::Chase, Some(false));
    }
    /// The cockpit has come. The next flight begins in it.
    pub fn cockpit_is_here(&mut self) {
        self.outside = self.outside.map(|_| true);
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

    /// Mouse coordinates use the same signed display space as a tap on glass.
    pub fn map_click(&mut self, x: f32, y: f32) -> bool {
        if self.page() != Page::Flying { return false }
        let wide = self.wide();
        let Some(w) = &mut self.wheels else { return false };
        if w.explore.places.is_none() { return false }
        let tap = DeviceInput { device: Device::Touch as u32, touch: [x,y], pressed: guns_core::button::A, ..Default::default() };
        w.place_input([Some(tap),None],wide,self.land.as_ref());
        true
    }

    /// Angles only. No camera images enter the game. Reset establishes neutral on the next sample.
    pub fn head_pose(&mut self, right: f64, up: f64, reset: bool) {
        if reset { self.head_pose = Default::default(); } else { self.head_pose.sample(right, up); }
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
        if let Some(r)=self.wheels.as_ref().and_then(|w|w.winter.as_ref()) {
            return r.ride_buttons();
        }
        if self.wheels.as_ref().is_some_and(|w| w.is_open_world() && w.explore.map_view == wheels::explore::MapView::Full) {
            return Buttons::None;
        }
        if self.wheels.as_ref().is_some_and(|w| !w.is_walking()) || self.rally.as_ref().is_some_and(|r| r.finish.is_none()) || self.tow.as_ref().is_some_and(|t| t.drives() && t.stage == tow::Stage::Towing) {
            return Buttons::Speed;
        }
        if self.wheels.is_some() {
            return Buttons::None;
        }
        if let Some(back) = &self.back {
            return if back.drives() && back.stage == back::Stage::Backing { Buttons::Speed } else { Buttons::None };
        }
        if self.race.is_some() {
            return Buttons::Speed;
        }
        if let Some(air) = &self.air_fire {
            return if air.panes().first().copied() == Some(crate::blaze::air::CRAFT_SCOOPER) { Buttons::Speed } else { Buttons::Height };
        }
        if let Some(bush) = &self.bush {
            // While the watch is what matters, a tap is all there is.
            return if (bush::Stage::Wheel..=bush::Stage::Away).contains(&bush.stage) && bush.stage != bush::Stage::Decide { Buttons::Speed } else { Buttons::None };
        }
        if self.fight.phase.combat_controls() && self.flies_own_mode() {
            return Buttons::Fight;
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
        // Trips started directly from Fly have no parked return world.
        // They still have exactly two playable seats, including on desktop.
        #[cfg(not(target_arch = "wasm32"))]
        let expedition = self.moon.is_some();
        #[cfg(target_arch = "wasm32")]
        let expedition = false;
        let mut party = if self.far || expedition {
            let exploring = expedition || self.wheels.as_deref().is_some_and(Wheels::is_open_world) || self.return_world().is_some();
            self.couch.sort_tv(&held, self.takes_two(), exploring, self.menu.page != Page::Flying, dt)
        } else {
            self.couch.sort(&held, self.takes_two(), dt)
        };
        for hand in party.hands.iter_mut().flatten() {
            *hand = self.as_held(hand);
        }
        let first = self.meet(party);
        self.settings.comfort.turned = self.settings.comfort.faces.contains(&Some(self.couch.model(self.diagram_seat())));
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
    /// In the open air with nowhere in particular to go: off the runway, out of the circuit and still flying.
    fn flying_free(&self) -> bool {
        let f = &self.now;
        !f.player.on_ground && self.flight.rollout.is_none() && self.flight.taxi.is_none() && f.approach.leg == Leg::None && self.flight.leg() == Leg::None && self.flight.crashed.is_none()
    }
    /// The last word said on the radio in the dogfight.
    pub fn last_word(&self) -> Option<crate::mission::words::Line> {
        self.word.map(|(line, _)| line)
    }

    /// As choosing KNOCK IT OFF in the menu: the fight is over for now, and he flies on where he is.
    pub fn knock_it_off(&mut self) {
        self.choose(Choice::KnockItOff, &DeviceInput::default());
    }

    pub fn fight_low(&mut self) {
        self.go(Page::Flying, &DeviceInput::default());
        let map = self.land.map();
        let [east, height, north] = map.start;
        self.merge_at(v3(east, height, north), map.start_heading_deg);
    }

    fn merge_at(&mut self, at: V3, heading: f64) {
        (self.run, self.waiting, self.runway, self.helo, self.bound, self.tower) = (None, None, None, None, None, None);
        self.nothing_beside();
        self.school.dismiss();
        self.craft = Craft::Raptor;
        let flight = Flight::begin(self.settings.handling, at, V3::from_heading(deg(heading), 0.0), 420.0 * KT);
        self.fly_on(flight.merge_power());
        self.fight.begin(&mut self.flight, self.land.as_ref());
    }

    /// A dogfight from this far up the ladder: for whoever keeps pictures, and for hands that are played by script.
    pub fn fight_at(&mut self, won: usize) {
        self.fight_seeded(won, 0);
    }

    /// The same, and another fight of the kind: `seed` makes the other one's aim wander another way.
    pub fn fight_seeded(&mut self, won: usize, seed: u64) {
        self.go(Page::Flying, &DeviceInput::default());
        self.start_a_fight();
        self.fight.begin_at(won, seed, &mut self.flight, self.land.as_ref());
    }

    /// A keyboard keeps its throttle setting through the pass, a win and
    /// separation. Resuming free flight after a break must not light the burners.
    fn fight_lever(&self) -> bool {
        self.fight.phase != Phase::Free && matches!(self.device, Device::Keyboard | Device::None)
    }

    /// Whether the automatic power is cut: Play/Pause on a remote, S in free flight.
    /// On a pad the triggers move the F-22's throttle lever directly instead.
    fn slowing(&self, input: &DeviceInput) -> bool {
        match Device::from_u32(input.device) {
            Device::Remote => remote::slows(input),
            Device::Touch => f64::from(input.triggers[0]) > 0.5,
            Device::Pad => false,
            _ => !self.fight_lever() && input.keys & key::S != 0,
        }
    }
    fn sample_trigger(&mut self, input: &DeviceInput) {
        let button = |b| (input.buttons & b != 0, input.pressed & b != 0);
        let (held, pressed) = match Device::from_u32(input.device) {
            Device::Remote => button(button::CLICK),
            Device::Pad => button(button::RB),
            Device::Touch => (input.triggers[1] > 0.5, input.pressed & button::RB != 0),
            _ => {
                let fire = if self.fight_lever() && self.settings.comfort.reach == Reach::Left { key::SHIFT } else { key::SPACE };
                (input.keys & fire != 0, input.keys_pressed & fire != 0)
            }
        };
        self.trigger.sample(held, pressed);
    }
    /// Whether the current mode uses the jet's own stick (open air and dogfight), even while paused.
    fn flies_own_mode(&self) -> bool {
        if self.run.is_some() || (self.device == Device::Touch && !self.fight.phase.combat_controls()) || self.school.listens() || self.is_aside() || self.helo.is_some() || self.flight.wing.with.is_some() {
            return false;
        }
        self.flying_free()
    }
    /// The jet's own stick is in the player's hands: in the open air, and in a dogfight. Nothing levels the wings, caps the bank
    /// or steers, whichever help is set. The lessons, landing and ordinary phone free flight keep their own controls.
    fn flies_own(&self) -> bool {
        self.menu.page == Page::Flying && self.flies_own_mode()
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
        let own = self.flies_own();
        let did = remote::Did {
            wheels: self.flight.jet.gear.down,
            brake: !jet.on_ground && jet.surfaces.brake > 0.3,
            stopping: self.now.approach.leg == Leg::RollOut && self.flight.rollout.is_some(),
            little: !own && self.hands.boost.little,
            gun: own,
        };
        if let Some(words) = self.flags.watch(did, self.note.is_none(), dt) {
            self.note = Some((words, remote::FLAG));
            if [remote::FREE, remote::SMALL].contains(&words) {
                // The wheels and the brake can be heard by themselves.
                self.play(Cue::Bing);
            }
        }
    }

    /// The same device disconnected and returned between two pictures.
    pub fn controller_returned(&mut self, id: u32) {
        self.couch.controller_returned(id);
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
        #[cfg(not(target_arch = "wasm32"))]
        if self.shootout.is_some() || self.space_is_coop() {
            return true;
        }
        self.helo.as_ref().is_some_and(HeloPlay::takes_two) || self.is_shared() || self.pair.is_some() || self.race.is_some() || self.air_fire.is_some() || self.rally.is_some() || self.wheels.as_deref().is_some_and(Wheels::is_open_world) || self.bound.is_some_and(Go::takes_two)
    }
    /// One picture for two people, beside the jet, which waits.
    fn is_shared(&self) -> bool {
        self.back.is_some() || self.nordo.is_some() || self.tow.is_some()
    }
    /// Something with rules of its own is on, and the jet waits.
    fn is_aside(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.shootout.is_some() || self.in_space() {
            return true;
        }
        self.is_shared() || self.wheels.is_some() || self.foot.is_some() || self.quad.is_some() || self.rally.is_some() || self.bush.is_some() || self.race.is_some() || self.air_fire.is_some() || self.pair.is_some()
    }
    fn nothing_beside(&mut self) {
        (self.back, self.nordo, self.bush, self.race, self.pair, self.wheels, self.foot, self.quad, self.tow) = (None, None, None, None, None, None, None, None, None);
        if self.air_fire.take().is_some() {
            self.blaze = None;
        }
        self.rally = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.shootout = None;
            self.moon = None;
            self.space = None;
            self.link = None;
        }
    }

    fn guards_local_controls(&self) -> bool {
        self.couch.people() > 1 && (self.wheels.as_deref().is_some_and(Wheels::is_open_world)
            || self.return_world().is_some() || self.space_is_coop())
    }

    /// Let the others in, and work out what the first person does. In a menu that is what anybody does.
    fn meet(&mut self, mut party: Party) -> DeviceInput {
        let pads = if self.guards_local_controls() {
            self.couch.guard_controls(&mut party)
        } else { Default::default() };
        if party.hands[0].is_none() || party.hands[1].is_none() || self.note.is_some() || self.menu.page != Page::Flying {
            self.invitation = None;
        }
        for news in &party.news {
            log::info!("{news:?}");
            if let News::Joined(seat) = news {
                self.play(Cue::Choose);
                if *seat == 1 && let Some(rally) = &mut self.rally { rally.join(self.land.as_ref()); }
                let waits = self.is_shared() || self.pair.is_some() || self.race.is_some() || self.air_fire.is_some() || self.rally.is_some() || self.wheels.as_deref().is_some_and(Wheels::is_open_world) || self.bound.is_some_and(Go::takes_two);
                #[cfg(not(target_arch = "wasm32"))]
                let waits = waits || self.shootout.is_some() || self.space_is_coop();
                match &mut self.helo {
                    Some(helo) if helo.takes_two() => {
                        helo.becomes_a_crew();
                        self.menu.crew = true;
                    }
                    _ if waits => {}
                    _ if *seat == 1 && party.hands[0].is_some() && self.menu.page == Page::Flying => {
                        let (flight, words) = match (self.helo.is_some(), self.couch.device(*seat)) {
                            (true, Device::Remote) => (Go::Crew, REMOTE_HOIST),
                            (true, _) => (Go::Crew, HOIST),
                            (false, Device::Remote) => (Go::Pair, REMOTE_PAIR),
                            (false, _) => (Go::Pair, TOGETHER),
                        };
                        self.note = None;
                        self.invitation = Some((flight, words, 9.0));
                    }
                    _ => {}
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
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(shootout) = &mut self.shootout {
            shootout.meet(people);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(moon) = &mut self.moon { moon.crew(people[1],[pads[0],pads[1]]); }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(space) = &mut self.space {
            space.meet(people);
            if self.link.is_none() { space.set_pads(pads); }
        }
        if let Some(race) = &mut self.race {
            race.meet(people, self.land.as_ref());
        }
        if let Some(air) = &mut self.air_fire {
            air.meet(people);
        }
        if let Some(wheels) = &mut self.wheels {
            wheels.meet(people, self.land.as_ref());
            wheels.set_pads([pads[0], pads[1]]);
        }
        if let Some(nordo) = &mut self.nordo {
            nordo.meet(people, party.hands.map(|h| h.is_some()));
        }
        let old = self.menu.several;
        self.mind_the_wheel();
        self.menu.several = self.couch.people() > 1;
        #[cfg(not(target_arch = "wasm32"))]
        { self.menu.rover_pair = self.moon.as_ref().is_some_and(|trip| trip.panes() == 2); }
        if self.menu.page == Page::Paused && old != self.menu.several { self.menu.item = 0; }
        let crewed = self.tandem_pair().is_some() || self.helo.as_ref().is_some_and(|h| h.crew.is_some()) || self.is_shared() || self.pair.is_some() || self.race.is_some() || self.air_fire.is_some() || self.rally.as_ref().is_some_and(|r| r.rival.is_some()) || self.wheels.as_ref().is_some_and(|w| w.panes() > 1) || self.space_is_coop();
        let anybody = party.hands.iter().any(Option::is_some);
        let mut first = match party.hands[0] {
            Some(input) => input,
            // The others play on, and the computer does what the first one did.
            None if anybody && crewed => {
                // After a double disconnect see_device has cleared the device.
                // P2 can resume first. Keep P1 neutral while the world reads P2.
                let device = if self.device == Device::None { self.couch.device(0) } else { self.device };
                DeviceInput { device: device as u32, ..Default::default() }
            }
            None => DeviceInput::default(),
        };
        if self.menu.page == Page::Flying {
            if party.menu {
                // What it says about a person is about whoever opened it.
                let opened = |i: &DeviceInput| i.pressed & button::MENU != 0 || i.keys_pressed & guns_core::key::ESCAPE != 0;
                self.chooser = party.hands.iter().position(|h| h.as_ref().is_some_and(opened)).unwrap_or(0);
                self.pause();
                self.play(Cue::Back);
                // A different hand opened Pause. The driver's last gameplay input
                // must not choose Resume or move the highlight on this frame.
                first = DeviceInput { device: first.device, pads: first.pads, ..Default::default() };
            } else if let Some((flight, _, _)) = self.invitation
                && party.hands[1].is_some_and(|i| i.pressed & (button::A | button::CLICK) != 0 || i.keys_pressed & guns_core::key::ENTER != 0)
            {
                self.fly_to(flight, &first);
            }
        } else {
            // Preview the primary reader without consuming its edge. A held
            // stick must not silence another player's fresh menu press.
            let mut preview = self.reader;
            let mut claimed = preview.read(&first) != Default::default();
            if claimed {
                self.chooser = 0;
            }
            for i in 1..PLACES {
                let Some(input) = party.hands[i] else { continue };
                let p = self.readers[i].read(&input);
                let bits = [(p.up, button::UP), (p.down, button::DOWN), (p.left, button::LEFT), (p.right, button::RIGHT), (p.choose, button::A), (p.back, button::MENU)];
                let pressed = bits.iter().filter(|(on, _)| *on).fold(0, |all, (_, b)| all | b);
                if crate::couch::menu_winner(claimed, pressed != 0) == 2 {
                    self.chooser = i;
                    first.pressed = pressed;
                    claimed = true;
                }
            }
        }
        self.party = party.hands;
        for news in &party.news {
            // The press that sits somebody down does nothing else.
            if let News::Joined(i) = *news && let Some(input) = &mut self.party[i] {
                input.pressed &= !button::OPTIONS;
            }
        }
        // A second hand can open the controls card while the flight is still shared. The
        // normal flight input remains seat zero's, but the card must be driven by the hand
        // that opened it; otherwise its resume press never reaches `advance`. Do this after
        // the join mask above, so the button that joins a seat cannot also open the guide.
        if self.menu.page == Page::Flying && self.demo.is_none() && !party.menu {
            if let Some(i) = self.another_asks() {
                first = guide_press(self.party[i].expect("guide opener has a hand"));
            }
        } else if self.menu.page == Page::Paused && self.card == Some(Card::Controls)
            && let Some(input) = self.party[self.guide_seat()] {
            // Keep held controls visible to the release gate when resuming.
            first = input;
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
        if !self.pickup_asked && (self.wheels.is_some() || self.foot.is_some()) {
            self.pickup_asked = true;
            self.is_here(Craft::Pickup);
        }
        let step = self.clock.advance(shown_at);
        self.head_pose.advance(step.elapsed);
        let raw = match &mut self.demo {
            Some(demo) => demo.input(step.elapsed),
            None => *input,
        };
        let raw = self.as_held(&raw);
        self.see_device(&raw);
        if self.opening.as_ref().is_some_and(Opening::waits) {
            if opening::is_touched(&raw) {
                self.take_the_stick();
            } else if self.menu.page == Page::Flying && let Some(open) = &mut self.opening {
                open.wait(step.elapsed, &mut self.shown);
                self.seconds += step.elapsed;
                self.seen_at = shown_at;
                return self.feedback();
            }
        }
        self.mind_the_remote(step.elapsed);
        self.lay_out();
        self.ask_how_to_steer();
        let mut raw = self.tilted(raw);
        if (std::mem::take(&mut self.tilt_woke) || self.wakes_tilt()) && self.menu.page == Page::Flying {
            // This tap lets the page ask for the sensors. It is not for the menu as well, and a phone that allows them at once
            // has often spoken before the next picture.
            raw.pressed &= !button::A;
        }

        let source = if self.menu.page == Page::Flying { 0 } else { self.chooser };
        let input = self.gate.pass_from(&self.settings.comfort.settle(&raw), step.elapsed, source);
        if self.fight.phase.is_on() {
            self.fight.steered |= input.left != [0.0; 2] || input.touching != 0
                || input.keys & (key::UP | key::DOWN | key::LEFT | key::RIGHT | key::W | key::A | key::S | key::D) != 0
                || input.buttons & (button::UP | button::DOWN | button::LEFT | button::RIGHT) != 0;

        }
        self.watch_hands(&input);
        if self.menu.page == Page::Flying && self.device == Device::Pad && self.settings.comfort.reach == Reach::Both && raw.pressed & button::L3 != 0 {
            self.diagram.toggle_visible(self.auto_guide());
        }
        self.mind_the_diagram(&input, step.elapsed);
        self.mind_the_padlock(&input, step.elapsed);
        if input.keys_pressed & key::V != 0 && self.menu.page == Page::Flying && self.can_choose_cockpit() {
            self.pilot_view(self.settings.view == View::Chase || !self.settings.fight_cockpit);
        }
        let light = input.keys_pressed & (key::DIM | key::BRIGHTEN);
        if matches!(light, key::DIM | key::BRIGHTEN) && self.menu.page == Page::Flying
            && self.now.player.kind == JetKind::F22 && !self.is_aside() && self.helo.is_none()
        {
            self.settings.turn_hud(light == key::BRIGHTEN);
            self.unsaved = true;
        }
        let intent = if self.asks_for_controls(&raw) { self.show_controls(&raw); Intent::Thumb(Thumb { speed: SPEED_START, ..Default::default() }) } else { self.obey(&input, &raw, step) };
        self.offer_easy(&intent, step.elapsed);
        self.pull = match &intent {
            Intent::Hands(c) => Some(c.pitch),
            Intent::Lean(l) => Some(l.pull),
            Intent::Own(o) => Some(o.pull),
            _ => None,
        };
        let jet = &self.now.player;
        self.steady = if (0.7..1.4).contains(&jet.g) && jet.rates.length() < deg(6.0) { self.steady + step.elapsed } else { 0.0 };
        self.mind_the_fuel(step.elapsed);
        self.speak_to_tower(step.elapsed);
        let at_sea = self.at_sea();
        let helped = self.settings.easy || self.device == Device::Remote;
        if self.bound.is_none() && matches!(self.menu.page, Page::Flying | Page::Viewing) && self.settings.over.is_none_or(|go| go.map() == self.land.map()) {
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
        } else if !matches!(self.menu.page, Page::Paused | Page::Album) && !self.stands_still() {
            let hurry = self.run.as_ref().map_or(1, |r| r.hurry());
            let mut heard: Option<dogfight::fight::Noise> = None;
            for _ in 0..step.steps * hurry {
                // Whether the traffic has been told of somebody already.
                let mut who = false;
                let next = if let Some(helo) = &mut self.helo {
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    let advance = if let Some(raid) = &mut helo.raid {
                        raid.reduced_motion = matches!(self.settings.look, Some(crate::gaze::Into::Off | crate::gaze::Into::Some));
                        raid.advance_slow_mo()
                    } else {
                        true
                    };
                    if advance {
                        helo.step(&land);
                    }
                    // The stabilisation, as the cross on a controller last switched it.
                    if let Some(help) = helo.switched() {
                        (self.settings.helicopter, self.unsaved) = (help, true);
                    }
                    if let Some(raid) = &mut helo.raid {
                        for cue in raid.take_cues() {
                            self.sound.play(cue);
                        }
                        if raid.hands.known != self.career.raid_lessons {
                            self.career.raid_lessons = raid.hands.known;
                            self.unsaved = true;
                        }
                        if let Some(rec) = raid.completed.take() {
                            if self.career.record_raid(rec.seed, rec.score) {
                                self.sound.play(Cue::NewBest);
                            }
                            self.unsaved = true;
                        }
                        if let Some(stage) = raid.solo_stage
                            && let Some(secs) = raid.solo_done
                            && raid.solo_new_best
                        {
                            raid.solo_new_best = false;
                            if self.career.record_raid_part(stage as usize, secs) {
                                self.sound.play(Cue::NewBest);
                            }
                            self.unsaved = true;
                        }
                    }
                    helo.frame(&land)
                } else if let Some(pair) = &mut self.pair {
                    pair.ships.iter_mut().for_each(|s| s.flight.pull_up = self.settings.pull_up);
                    pair.step(self.land.as_ref());
                    pair.first().frame().clone()
                } else if let Some(back) = &mut self.back {
                    back.tick();
                    back.frame(self.land.as_ref())
                } else if let Some(bush) = &mut self.bush {
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    bush.step(&land);
                    bush.frame(&land)
                } else if let Some(race) = &mut self.race {
                    race.pull_up_mode = self.settings.pull_up;
                    race.help = self.settings.help;
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    race.step(&land);
                    race.frame()
                } else if let Some(air) = &mut self.air_fire {
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    if let Some(blaze) = &mut self.blaze {
                        air.step(blaze, &land);
                    }
                    let first = air.panes().first().copied().unwrap_or(crate::blaze::air::CRAFT_HELO);
                    air.frame(first)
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
                } else if let Some(rally) = &mut self.rally {
                    // The road is closed for it.
                    who = true;
                    rally.tick(self.land.as_ref());
                    rally.frame()
                } else if let Some(foot) = &mut self.foot {
                    let others = self.life.as_ref().map(|l| wheels::going_by(l, self.now.time)).unwrap_or_default();
                    (who, foot.truck.hooted) = (true, give_way(self.life.as_mut(), &self.props, Some(foot.here()), foot.here()));
                    foot.tick(self.land.as_ref(), self.country.as_deref(), &others);
                    foot.frame()
                } else if let Some(wheels) = &mut self.wheels {
                    let others = self.life.as_ref().map(|l| wheels.moving_obstacles(l, self.now.time)).unwrap_or_default();
                    let pos_all: Vec<V3> = wheels.positions().into_iter().chain(self.props.barred(wheels.car.pos, 900.0)).collect();
                    let sirens = wheels.siren_positions();
                    (who, wheels.hooted) = (true, self.life.as_mut().and_then(|l| l.give_way_siren(&pos_all, &sirens, guns_core::DT)));
                    wheels.tick(self.land.as_ref(), self.country.as_deref(), &others);
                    crate::blaze::engine::step(wheels, &mut self.blaze, self.land.as_ref(), self.settings.easy);
                    // In summer near the hillside, drivers on the road see the smoke rising above the trees.
                    if self.blaze.is_none()
                        && wheels.is_open_world()
                        && self.land.map().northern
                        && wheels.conditions(self.land.as_ref()).is_some_and(|c| c.winter < 0.2)
                    {
                        let r = crate::blaze::hillside::ROAD_AT;
                        if (wheels.car.pos - v3(r[0], 0.0, r[1])).flat().length() < 4_500.0 {
                            self.blaze = Some(Box::new(crate::blaze::Blaze::begin_with_country(
                                crate::blaze::Site::Hillside,
                                7,
                                self.land.as_ref(),
                                self.country.as_deref(),
                                crate::blaze::hillside::air(),
                                guns_render::guns_life::fire::Tuning::default(),
                            )));
                        }
                    }
                    wheels.frame()
                } else if let Some(frame) = self.hall_step(step.blend) {
                    frame
                } else if let Some(frame) = self.space_step(step.blend) {
                    frame
                } else {
                    let intent = match self.run.as_mut().filter(|r| self.touched || r.closed().is_some()) {
                        Some(run) => run.hands(intent, helped, &self.flight, guns_core::DT),
                        None => intent,
                    };
                    // Against somebody nothing steers the jet out of his way: the two of them may touch, and both go down.
                    self.flight.wing.help = if self.fight.phase.has_him() { wing::Help::None } else { wing::Help::All };
                    self.flight.pull_up = self.settings.pull_up;
                    self.flight.mind_a_learner(self.school.first() || self.craft == Craft::Swift);
                    self.flight.step_with(&intent, self.land.as_ref(), self.fight.phase.combat_controls());
                    self.school.step(&self.flight.jet, self.land.as_ref());
                    let firing = self.trigger.step() && !self.flight.body.is_out();
                    self.fight.fired |= firing;
                    let done = self.fight.step(&mut self.flight, firing, AimHelp::on(self.device), self.land.as_ref());
                    heard = Some(heard.map_or(done, |heard| heard.and(done)));
                    let mut next = self.flight.frame(self.land.as_ref());
                    self.school.join(&mut next, self.land.as_ref());
                    if self.fight.is_over() && (self.land.built().is_some() || self.land.map().northern && self.land.map().towns.is_some()) && self.couch.people() <= 1 {
                        self.fight.escape(&next.player, &raw, self.land.as_ref());
                        if let Some(out) = &mut self.fight.out && out.age >= 4.0 && out.site.is_none() && self.land.built().is_some() {
                            if let Some(site) = dogfight::site::nearest(self.land.as_ref(), self.country.as_deref(), out.position()) {
                                out.descend(site, self.conditions.weather.wind);
                                self.fight.smoke.clear();
                            } else {
                                self.fight.out = None;
                            }
                        }
                    }
                    self.fight.show(&mut next);
                    if let Some(out) = &self.fight.out && out.site.is_some() {
                        next.player.pos = out.position() - V3::UP * 10000.0;
                        next.player.vel = V3::ZERO;
                    }
                    next
                };
                if self.flight.is_viper() && self.flown == Some(Go::Viper) && !self.is_aside() && self.flight.out_of_range() {
                    self.note = Some(("OUTSIDE F-16 MODEL    R  RESTART", 2.0));
                }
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
                if let Some(blaze) = &mut self.blaze {
                    blaze.step(self.land.as_ref());
                }
                match &self.helo {
                    Some(play) => self.sound.tick_helo(&self.now, &play.flight.helo),
                    None if self.is_shared() => {}
                    None if let Some(bush) = &self.bush => self.sound.tick_bush(&self.now, bush),
                    None if self.race.is_some() || self.air_fire.is_some() => {}
                    None => self.sound.tick(&self.now),
                }
            }
            if self.run.as_mut().is_some_and(|r| r.take_jump()) {
                self.now = self.flight.frame(self.land.as_ref());
                self.before = self.now.clone();
                (self.chase, self.gaze, self.cut) = (Chase::default(), Gaze::default(), true);
            }
            self.hear_a_fight(heard.take());
            if let Some(helo) = &mut self.helo && let Some(raid) = &mut helo.raid && raid.wants_car {
                raid.wants_car = false;
                let pos = helo.flight.helo.pos;
                if let Some(site) = dogfight::site::nearest(self.land.as_ref(), self.country.as_deref(), pos) {
                    let wheels = Wheels::rescue(self.land.as_ref(), &self.drive_save, site, pos);
                    self.helo = None;
                    self.drive(wheels);
                    self.unsaved = true;
                }
            }
            if let Some(out) = &self.fight.out && out.at_ground && let Some(site) = out.site.clone() {
                let wheels = Wheels::rescue(self.land.as_ref(), &self.drive_save, site, out.position());
                self.fight.stand_down();
                self.drive(wheels);
                self.unsaved = true;
            }
            self.shown = Frame::blend(&self.before, &self.now, step.blend);
            // Keep the helicopter in the picture while the landing is reviewed.
            if self.helo.as_ref().is_some_and(|h| h.flight.crashed.is_some()) {
                self.shown.player.alive = true;
            }
            if let Some(life) = self.life.as_ref().filter(|_| !at_sea) {
                // They drive along the same line as anybody who starts from the ramp.
                if self.flight.wing.friends.is_empty() && (!self.is_aside() || self.wheels.is_some() || self.foot.is_some() || self.quad.is_some() || self.rally.is_some()) {
                    self.shown.others.extend(life.taxiing(self.shown.time));
                }
            }
            if let Some(bush) = &mut self.bush {
                self.cut |= bush.take_cut();
                bush.follow(&self.shown.player, step.elapsed);
            }
            if let Some(race) = &mut self.race {
                race.follow(step.blend, step.elapsed);
                self.cut |= race.take_cut();
                let cues = race.take_cues();
                let best = race.best;
                if let Some(g) = &race.ghost && self.race_ghost.as_ref().is_none_or(|old| g.total < old.total) {
                    self.race_ghost = Some(g.clone());
                }
                for cue in cues {
                    self.play(cue);
                }
                if let Some(b) = best {
                    self.unsaved |= self.career.quicker(Go::AirRace, b);
                }
            }
            if let Some(air) = &mut self.air_fire {
                air.follow(step.blend, step.elapsed);
                self.cut |= air.take_cut();
                if air.drop_known {
                    self.air_fire_drop_known = true;
                }
            }
            if let Some(back) = &mut self.back {
                back.follow(step.elapsed);
            }
            if let Some(tow) = &mut self.tow {
                tow.wheels.inside = self.settings.about == View::Cockpit;
                tow.follow(step.blend, step.elapsed);
            }
            if let Some(blaze) = &mut self.blaze && let Some(flock) = &mut blaze.drones {
                if let Some(wheels) = &self.wheels {
                    let roof = v3(wheels.car.pos.x, self.land.height(wheels.car.pos.x, wheels.car.pos.z) + 1.85, wheels.car.pos.z) + wheels.car.att.rotate(v3(0.0, 0.0, -0.15));
                    flock.anchor(roof, wheels.car.att.forward().flat().heading());
                }
                flock.follow(step.blend, step.elapsed);
                self.cut |= flock.take_cut();
            }
            if let Some(quad) = &mut self.quad {
                quad.inside = self.settings.about == View::Cockpit;
                let events = quad.take_events();
                quad.follow(step.blend, step.elapsed);
                self.cut |= quad.take_cut();
                let (best, clock) = (quad.is_best, quad.own.run.clock());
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
            #[cfg(not(target_arch = "wasm32"))]
            if self.shootout.is_some() {
                for cue in self.shootout.as_mut().expect("it is there").take_cues(self.now.player.pos) {
                    self.play(cue);
                }
            }
            if let Some(rally) = &mut self.rally {
                rally.inside = self.settings.about == View::Cockpit;
                rally.follow(step.blend, step.elapsed);
                self.cut |= rally.take_cut();
                let solo = rally.rival.is_none();
                let (heard, best, seconds) = (rally.take_heard(), rally.take_best(), rally.own.run.clock());
                for heard in heard {
                    match heard {
                        rally::Heard::Count => self.play(Cue::Move),
                        rally::Heard::Go => self.play(Cue::GatePassed),
                        rally::Heard::Gate => self.play(Cue::Bing),
                        rally::Heard::PutBack => self.play(Cue::GateMissed),
                        rally::Heard::Finish { best } => {
                            if solo { self.unsaved |= self.career.quicker(Go::Rally, seconds); }
                            self.play(if solo && best { Cue::NewBest } else { Cue::Medal });
                        }
                    }
                }
                if solo && let Some(tape) = best {
                    self.career.keep_run(Go::Rally, &tape);
                    self.unsaved = true;
                }
            }
            if let Some(foot) = &mut self.foot {
                foot.inside = self.settings.about == View::Cockpit;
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
            // A rally stage: a gate, and the finish; and a best time on Hatcher Pass that the rally kept before stages were
            // places goes on counting there.
            let (stage_heard, hatcher) = self.wheels.as_mut().map_or_else(|| (Vec::new(), None), |w| (w.take_stage_heard(), w.take_hatcher_best()));
            if let Some([tick,green]) = self.wheels.as_mut().map(|w| w.strip_cues()) {
                if tick { self.play(Cue::Back); }
                if green { self.play(Cue::GatePassed); }
            }
            if let Some([tick,green]) = self.wheels.as_mut().map(|w| w.derby_cues()) {
                if tick { self.play(Cue::Back); }
                if green { self.play(Cue::GatePassed); }
            }
            if let Some(thump) = self.wheels.as_mut().map(|w| w.derby_thump()).filter(|&t| t > 0.0) {
                self.sound.thump(thump);
            }
            for heard in stage_heard {
                match heard {
                    wheels_stage::Heard::Gate => self.play(Cue::Bing),
                    wheels_stage::Heard::Finish { best } => self.play(if best { Cue::NewBest } else { Cue::Medal }),
                }
            }
            if let Some((seconds, tape)) = hatcher {
                self.unsaved |= self.career.quicker(Go::Rally, seconds);
                self.career.keep_run(Go::Rally, &tape);
            }
            if let Some(wheels) = &mut self.wheels {
                wheels.inside = self.settings.about == View::Cockpit;
                wheels.follow(step.blend, step.elapsed);
                if let Some(snow)=&mut wheels.winter {self.unsaved |= snow.sync(&mut self.wallets); }
                self.cut |= wheels.take_cut();
                let [step_sound, door] = wheels.take_step();
                let saved = wheels.take_save();
                if let Some(saved) = saved && self.trip_origin.is_none() && self.kart_origin.is_none() {
                    self.drive_save = saved;
                    self.unsaved = true;
                }
                if step_sound {
                    self.play(Cue::Step);
                }
                if door {
                    self.play(Cue::DoorShuts);
                }
            }
            if self.nordo.as_mut().is_some_and(|n| n.take_cut()) {
                // Two ticks that belong to different pictures are not blended.
                (self.before, self.shown, self.cut) = (self.now.clone(), self.now.clone(), true);
            }
            self.cut |= self.helo.as_mut().and_then(|h| h.crew.as_mut()).is_some_and(Crew::take_cut);
            if !at_sea {
                self.shown.others.extend(crate::land::parked(self.land.map(), self.shown.player.pos, self.props.missing()));
                self.shown.others.extend(self.wheels.as_ref().and_then(|w| w.own_jet().cloned()));
            }
            if let Some(pair) = &mut self.pair {
                pair.show(step.blend, step.elapsed, &mut self.career);
                self.cut |= pair.take_cut();
            }
            if let Some(open) = &mut self.opening {
                open.level(step.elapsed, &mut self.shown.player);
                self.fight.waits = open.swings();
            }
            match &mut self.helo {
                Some(helo) => helo.follow(&self.shown.player, step.elapsed),
                None => self.chase.follow(&self.shown.player, step.elapsed),
            }
            let at = self.looks_at();
            let manual = self.check_ahead.is_none() && self.hands.look != Look::default();
            self.gaze.follow(&self.shown.player, self.pull, at, manual, step.elapsed);
            let focus = if matches!(at, At::Lock(_)) && self.view() == View::Cockpit
                && self.fight.phase.is_on() && self.hands.look == Look::default()
            {
                let jet = &self.shown.player;
                self.padlock_target().map(|pos| jet.att.unrotate(pos - jet.pos))
            } else { None };
            self.gaze.focus_on(focus, step.elapsed);
            let mut limit_scale = self.padlocked();
            let field = if self.view() == View::Cockpit && self.helo.is_none() && !self.is_aside() {
                let (_, eyes, panel) = self.pilot_eyes(View::Cockpit);
                limit_scale |= panel;
                let field = eyes.field(&self.shown.player);
                let zoom = self.gaze.magnification();
                Some(if self.padlock && zoom > 1.0 { 2.0 * math::atan2(math::tan(field * 0.5), zoom) } else { field })
            } else { None };
            self.gaze.set_field(field, limit_scale, step.elapsed);
            let glances = self.settings.help && self.helo.is_none() && !self.is_aside() && self.hands.look == Look::default();
            let glance = if glances { wing::glance(&self.shown, self.shape < 1.0) } else { 0.0 };
            self.glance += (glance - self.glance) * math::lag(step.elapsed, 0.8);
            if self.opening.as_mut().is_some_and(|o| !o.peel(step.elapsed, &mut self.shown)) {
                self.opening = None;
            }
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
            if self.crashed().is_some_and(|t| t > look) && !self.fight.is_over() {
                if self.is_led() { self.flight_is_over(&raw) } else { self.restart() }
            }
            self.mind_the_end(step.elapsed, &raw);
            self.mind_the_fight(step.elapsed, &raw);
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
        self.invitation = self.invitation
            .map(|(flight, words, left)| (flight, words, left - step.elapsed))
            .filter(|(_, _, left)| *left > 0.0 && self.note.is_none() && self.menu.page == Page::Flying);
        self.seen_at = shown_at;
        self.listen(self.menu.page != Page::Paused && !self.stands_still());
        self.feedback()
    }

    /// This phone can feel how it is held, so offer to steer by it.
    pub fn can_tilt(&mut self) {
        self.menu.tilts = true;
    }

    /// How the phone is held, as soon as it says so.
    pub fn feel(&mut self, reading: &Reading) {
        let waited = self.wakes_tilt();
        self.tilt.feel(reading);
        self.tilt_woke |= waited && !self.wakes_tilt();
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
        if self.device == Device::Touch && self.fight.phase.combat_controls() {
            return self.hands.fight_handle();
        }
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
        // How it is steered is a line of settings, in the part for what is being played.
        let Some(desk) = self.desk.filter(|d| d.game && self.card.is_none()) else { return false };
        let rows = desk.rows(&self.settings.comfort, self.device).len();
        g.line_at(self.wide(), rows, &input).and_then(|i| desk.kept_at(i)) == Some(Choice::Steer)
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
        let slider = self.slider.filter(|_| tilted || self.fight.phase.combat_controls() && self.device == Device::Touch);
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
        let triggers = if self.fight.phase.combat_controls() { raw.triggers } else { [moved < -0.03, moved > 0.03].map(|on| f32::from(u8::from(on))) };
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

    /// What is said by the number for the speed: on a remote, what the middle does to it. In the open air, where the middle is
    /// the gun, that the engine is at full power by itself, or is being slowed. On a pad the triggers move the F-22's lever directly
    /// and the power bar shows it instead.
    pub fn speed_word(&self) -> &'static str {
        if self.flies_own() && !self.fight_lever() && !matches!(self.device, Device::Pad | Device::Touch) {
            if self.slowing { remote::SLOW_NOW } else { remote::OWN_NOW }
        } else if self.speaks_of_boost() {
            self.hands.boost.word()
        } else {
            ""
        }
    }

    /// The player's jet has had enough: for whoever keeps pictures.
    pub fn last_hit(&mut self) {
        self.flight.hurt.done = dogfight::hurt::DOWN;
    }

    /// He flies about alone over the country that is driven in, on nobody's business: what he does next is his own affair.
    fn is_at_large(&self) -> bool {
        self.menu.page == Page::Flying && self.demo.is_none() && self.run.is_none() && self.helo.is_none() && !self.is_aside() && self.begin == Begin::Air
            && self.flight.circuit_cues.is_none() && self.couch.people() <= 1 && !self.is_led() && !self.school.speaking()
            && self.flight.crashed.is_none() && self.now.player.alive && *self.land.map() == maps::ALASKA && self.land.built().is_some()
    }

    /// The one thing that the next press does: see [`hud::Shown::asks`].
    pub fn asks(&self) -> Option<&'static str> {
        if !self.is_at_large() {
            return None;
        }
        let jet = &self.now.player;
        if !jet.on_ground {
            return (self.low_for > ASKS_AFTER && !self.came_home).then_some(GO_HOME);
        }
        let down = self.flight.rollout.is_some_and(|on| on.touchdown.is_some()) || self.flight.taxi.is_some();
        (down && jet.vel.length() < ROLLS).then_some(PARK)
    }

    /// The press that answers it.
    fn answer(&mut self, input: &DeviceInput) -> bool {
        let pressed = if self.device == Device::Touch {
            // Only on the words: the menu and the rest of the glass are still there.
            input.pressed & button::A != 0 && crate::glass::under(&dogfight::page::ask_box(self.wide()), self.wide(), input)
        } else {
            input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::SPACE | key::ENTER) != 0
        };
        match self.asks().filter(|_| pressed) {
            Some(GO_HOME) => self.bring_home(),
            Some(_) => self.park(),
            None => return false,
        }
        self.play(Cue::Choose);
        true
    }

    /// Out of a run that the fuel has ended, and on the way down to home's runway a minute before the wheels touch. Whoever would
    /// rather fly there leaves it alone.
    fn bring_home(&mut self) {
        let Some(runway) = self.land.runway() else { return };
        let fuel = self.flight.jet.fuel.unwrap_or(0.0);
        self.fly_on(Flight::brought_home(self.settings.handling, &runway));
        self.flight.fill(fuel.max(1_500.0));
        (self.told_fuel, self.cut, self.came_home, self.note) = (2, true, true, None);
    }

    /// The jet stands in its place in the row, and he beside it, with a truck to hand.
    fn park(&mut self) {
        let wheels = Wheels::beside_the_jet(self.land.as_ref(), &self.drive_save, &self.now.player);
        self.fight.stand_down();
        self.drive(wheels);
        (self.cut, self.unsaved) = (true, true);
    }

    /// Hardly enough left to go on with.
    pub fn nearly_dry(&mut self) {
        self.flight.fill(dogfight::fight::ENOUGH[0] + 20.0);
    }

    /// The dogfight: the other one, the rounds in the air, and how the run is going. There is one in every flight, if only for the gun.
    pub fn dogfight(&self) -> &Fight {
        &self.fight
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
        let craft = Craft::LATER.into_iter().find(|c| *c != Craft::Pickup && self.files[*c as usize] == Files::Wanted)?;
        self.files[craft as usize] = Files::Coming;
        Some(craft)
    }

    /// A vehicle interior to fetch quietly in the background without holding up play.
    pub fn wants_cab(&mut self) -> Option<Craft> {
        if self.files[Craft::Pickup as usize] == Files::Wanted {
            self.files[Craft::Pickup as usize] = Files::Coming;
            Some(Craft::Pickup)
        } else {
            None
        }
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
            self.boarding = None;
            self.say(craft.did_not_come());
        }
    }

    /// What the guns and the strikes of this picture sound like.
    fn hear_a_fight(&mut self, heard: Option<dogfight::fight::Noise>) {
        let Some(heard) = heard else { return };
        self.gun_pass = heard.nearest_pass;
        for _ in 0..heard.past { self.play(Cue::JetPass); }
        let held = [self.fight.firing, self.fight.he_is_firing()];
        for (gun, rounds) in heard.left.into_iter().enumerate() {
            // Sound the first round, then every sixth. A held trigger can go
            // a tick without a round at 120 Hz. Only release ends the burst.
            for _ in 0..rounds {
                if self.gun_heard[gun] == 0 {
                    let near = gun == 0 || self.fight.other().is_some_and(|foe| (foe.flight.jet.pos - self.now.player.pos).length() < 400.0);
                    self.play(if near { Cue::Shot } else { Cue::ShotFar });
                }
                self.gun_heard[gun] = (self.gun_heard[gun] + 1) % 6;
            }
            if !held[gun] { self.gun_heard[gun] = 0; }
        }
        if heard.struck[0] > 0 {
            self.play(Cue::GotThem);
        }
        if heard.struck[1] > 0 {
            // A thump through the airframe, for every few that came in.
            self.play(Cue::GotMe);
            self.thump = (self.thump + 0.3 * heard.struck[1] as f64).min(1.0);
        }
        match heard.down {
            Some(dogfight::fight::Down::Him | dogfight::fight::Down::Out) => self.play(Cue::Won),
            Some(dogfight::fight::Down::Me(_)) => self.play(Cue::Fell),
            None => {}
        }
        if let Some(line) = heard.said {
            self.word = Some((line, 0.0));
            self.cues.push(Moment::Said(line));
        }
    }

    /// Once for each picture: what the dogfight shows of itself, what it keeps, and the door when the run is over.
    fn mind_the_fight(&mut self, dt: f64, raw: &DeviceInput) {
        self.word = self.word.map(|(line, age)| (line, age + dt)).filter(|(_, age)| *age < 2.6);
        if self.fight.phase == Phase::Free {
            return;
        }
        self.fight.watch(&self.shown, AimHelp::on(self.device));
        if self.fight.was_a_new_best() {
            self.unsaved |= self.career.better(dogfight::fight::KEPT, usize::from(self.device == Device::Remote), self.fight.won as f64);
            self.play(Cue::NewBest);
        }
        if self.menu.page == Page::Flying && self.fight.is_seen_out() {
            // The run is over and enough has been seen of it. AGAIN is lit.
            self.unsaved = true;
            let line = self.fight.line();
            self.go(Page::Front, raw);
            self.front = Some(Front { line, all: vec![Next::Again, Next::Else], lit: 0, over: true });
        }
    }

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
            if !self.fronted {
                all.insert(1, Button::Day);
                return all;
            }
            all.retain(|b| !matches!(b, Button::Free | Button::Album | Button::Save));
            all.insert(0, if self.next_step() == Some(Next::Home) { Button::Home } else { Button::Day });
            all.push(Button::NextDay);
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

    /// The same as the whole of one of them: left, top, right and bottom on a picture 1080 high, for whoever checks that a
    /// finger finds it.
    pub fn pressed_box(&self, which: usize) -> Option<[f32; 4]> {
        let wide = self.wide();
        page::pressed(&self.glass?, wide, &self.picture_buttons()).get(which).copied()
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
        self.check_ahead = None;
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
            Button::Day | Button::Home => self.after_the_flight(Next::On, raw),
            Button::NextDay => self.after_the_flight(Next::NextDay, raw),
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
    /// The light to draw by: that of the photograph in the album, the open-world drive sky, or the flight's own.
    fn light_now(&self) -> Conditions {
        if let Some(c) = self.kept().filter(|_| self.menu.page == Page::Album && self.kept_here()).map(Mission::conditions) {
            return c;
        }
        if let Some(c) = self.wheels.as_ref().and_then(|w| w.conditions(self.land.as_ref())) {
            return c;
        }
        self.conditions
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
        let (camera, seat) = self.camera();
        let ear = (seat == Seat::Outside).then_some(camera.eye);
        if let Some(near) = self.gun_pass.take() { self.sound.passing_round(near, camera.att.right()); }
        match &self.helo {
            Some(play) => self.sound.listen_helo(self.seen_at, &self.shown, &play.flight, ear, playing, &self.settings),
            None if let Some(tow) = &self.tow => self.sound.listen_drive(self.seen_at, &tow.wheels, playing, &self.settings),
            None if let Some(quad) = &self.quad => self.sound.listen_quad(self.seen_at, quad, playing, &self.settings),
            #[cfg(not(target_arch = "wasm32"))]
            None if self.shootout.is_some() => self.sound.listen_hall(self.seen_at, playing, &self.settings),
            #[cfg(not(target_arch = "wasm32"))]
            None if let Some(space) = &self.space => self.sound.listen_space(
                self.seen_at, space, self.link.as_ref().map(|link| link.seat),
                playing && self.link.as_ref().is_none_or(|link| link.ready && !link.paused), &self.settings,
            ),
            None if let Some(rally) = &self.rally => self.sound.listen_drive(self.seen_at, &rally.own.wheels, playing, &self.settings),
            None if let Some(foot) = &self.foot => {
                if foot.drives { self.sound.listen_drive(self.seen_at, &foot.truck, playing, &self.settings) } else { self.sound.listen_walk(self.seen_at, playing, &self.settings) }
            }
            None if let Some(wheels) = &self.wheels => {
                if wheels.is_walking() { self.sound.listen_walk(self.seen_at, playing, &self.settings) } else { self.sound.listen_drive(self.seen_at, wheels, playing, &self.settings) }
            }
            None if let Some(bush) = &self.bush => self.sound.listen_bush(self.seen_at, &self.shown, bush, ear, playing, &self.settings),
            None if let Some(race) = &self.race => self.sound.listen_race(self.seen_at, &self.shown, race, ear, playing, &self.settings),
            None if let Some(air) = &self.air_fire => self.sound.listen_air_fire(self.seen_at, air, ear, playing, &self.settings),
            None if self.nordo.is_some() => self.sound.listen_beside(self.seen_at, &self.shown, playing, &self.settings),
            None if self.back.is_some() => self.sound.listen_back(self.seen_at, &self.shown, playing, &self.settings),
            None => {
                // One pair of loudspeakers: whoever has the upper half is heard.
                let jet = self.pair.as_ref().map_or(&self.flight.jet, |p| &p.first().flight.jet);
                self.sound.listen(self.seen_at, &self.shown, jet, ear, playing, &self.settings);
                self.sound.terrain(&self.shown.player, self.country.as_deref());
            }
        }
        let run = self.run.as_ref();
        self.sound.shake(run.and_then(|r| r.push()).map_or(0.0, |p| p.rumble()));
        self.sound.anthem(run.and_then(|r| r.flypast()).map(|f| (f.song(), f.stands_near(), f.rumble())));
        let dial = if let Some(w) = self.wheels.as_ref().filter(|w| w.is_open_world() && !w.is_walking()) {
            w.radio.sound()
        } else {
            self.radio.sound()
        };
        self.sound.dial(if self.menu.page == Page::Flying && !self.in_resort() { dial } else { 0.0 });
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
        // Even a finer version of the same map can move the gate footings.
        self.hatcher = None;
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
        if self.menu.page == Page::Front {
            // What he left is seen as soon as there is a place for it to stand.
            if self.front.as_ref().is_some_and(|f| !f.over) {
                self.stand_by();
            }
            return;
        }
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
        if self.foot.is_some() && self.waiting.is_none() {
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
            Go::Eagle | Go::Viper | Go::Land | Go::SchoolOverhead | Go::Break06 | Go::Break24 => Begin::Overhead,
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
        if go == Go::Rally && self.land.built().is_none() {
            self.note = Some(("THE ROAD IS STILL ON ITS WAY", 20.0));
            return false;
        }
        // The jet flies on until it comes. It works so near the ground that it waits for the land too, all of it: on the
        // web page a map of it is there first, and that can be a house too high or too low.
        let craft = go.craft();
        if !self.is_here(craft) || matches!(craft, Craft::Heron | Craft::Gunship) && self.land.runway().is_none() {
            self.note = Some((craft.on_its_way(), 60.0));
            return true;
        }
        self.bound = None;
        self.settings.going = false;
        self.note = None;
        // The fight that was going on is left behind, whatever page this was chosen on.
        self.fight.stand_down();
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
            let mut pair = Pair::new(self.land.as_ref(), self.conditions.light(), &mut self.career, self.settings.easy, self.settings.view);
            if self.far { pair.easy.fill(self.settings.easy); }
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
            self.fly_bush(Bush::new(0, self.land.as_ref()));
            return true;
        }
        if go == Go::AirRace {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.craft = craft;
            let mut race = AirRace::new(self.land.as_ref(), self.career.quickest(Go::AirRace), self.race_ghost.clone());
            race.meet(std::array::from_fn(|i| i == 0 || self.couch.has(i)), self.land.as_ref());
            self.fly_race(race);
            return true;
        }
        if go == Go::HillFire {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.craft = craft;
            self.fly_hillfire(self.settings.easy);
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
        if go == Go::Day && self.menu.page == Page::Front {
            self.stand_by();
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
        if go == Go::Rally {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.settings.view = View::Chase;
            // Hatcher Pass is a place in Free Drive now: the rally car rolls up to its arch, and the clock begins there.
            let saved = self.drive_save.has_saved.then_some(&self.drive_save);
            if let Some(mut wheels) = Wheels::rally_drive(self.land.as_ref(), saved, self.couch.has(1)) {
                let (best, tape) = (self.career.quickest(Go::Rally), self.career.run_of(Go::Rally));
                if let Some(seconds) = best {
                    wheels.keep_stage_time(wheels_stage::NAMES[wheels_stage::HATCHER], Which::Rally, seconds, tape);
                }
                self.drive(wheels);
            }
            return true;
        }
        if go == Go::Derby {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            self.settings.view = View::Chase;
            let saved = self.drive_save.has_saved.then_some(&self.drive_save);
            let wheels = Wheels::derby_drive(self.land.as_ref(), saved, self.couch.has(1));
            self.drive(wheels);
            return true;
        }
        if go == Go::Drive {
            (self.run, self.waiting, self.runway) = (None, None, None);
            self.school.dismiss();
            let saved = self.drive_save.has_saved.then_some(&self.drive_save);
            let wheels = if std::mem::take(&mut self.walk_on_arrival) {
                self.parked_drive = None;
                Wheels::explore(self.land.as_ref())
            } else if let Some(parked) = self.parked_drive.take() {
                *parked
            } else {
                Wheels::free_drive(self.land.as_ref(), saved)
            };
            self.drive(wheels);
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
            let boarding = self.boarding.take().filter(|_| go == Go::TandemRamp);
            let sortie = boarding.and_then(|_| self.wheels.as_ref()?.parked_tandem()).unwrap_or(sortie);
            if boarding.is_some() {
                self.excursion = self.wheels.take();
                self.menu.return_to = self.return_world().map(Wheels::return_label);
            }
            let play = match go.scene() {
                Some(kind) => HeloPlay::scene(kind, None, 0.0, help, self.land.as_ref()),
                None if go == Go::Storm => HeloPlay::storm(sortie, help, self.land.as_ref()),
                None if go == Go::Crew => HeloPlay::crew(help, self.land.as_ref()),
                None if go == Go::Turnagain => {
                    self.career.raid_runs = self.career.raid_runs.wrapping_add(1);
                    self.unsaved = true;
                    HeloPlay::raid(sortie, self.career.raid_runs, self.settings.easy, self.career.raid_lessons, true, help, self.land.as_ref())
                }
                None if go == Go::TandemRamp && self.land.map().northern => {
                    let mut play = HeloPlay::raid(sortie, self.career.raid_runs.wrapping_add(1), self.settings.easy, self.career.raid_lessons, false, help, self.land.as_ref());
                    play.pilot = boarding.unwrap_or(0);
                    play
                }
                None => {
                    let mut play = HeloPlay::new(sortie, help, self.land.as_ref());
                    play.pilot = boarding.unwrap_or(0);
                    play
                }
            };
            self.fly_helicopter(play);
            return true;
        }
        self.craft = craft;
        if matches!(go, Go::Eagle | Go::Viper) {
            self.school.dismiss();
            self.settings.view = View::Cockpit;
            self.outside = None;
            self.runway = runway;
            (self.run,self.waiting,self.helo) = (None,None,None);
            self.nothing_beside();
            self.restart();
            return true;
        }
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
            if *self.land.map() == maps::ALASKA && let Some(towns) = land.towns() {
                life.use_towns(towns.clone());
            }
        }
        // No bird comes near anything that is landing or taking off.
        for runway in self.land.runways().iter().filter(|r| r.length > 1_500.0) {
            let [from, to] = [-9_000.0, runway.length + if self.land.map().northern { 0.0 } else { 6_000.0 }].map(|d| runway.point(d, 0.0));
            life.keep_birds_from([from.x, from.z], [to.x, to.z], 1_500.0);
        }
        life.add_homes(land.homes());
        // Only one of the maps has anybody else in the air.
        life.sky = self.land.map().northern.then(|| Sky::alaska(self.country.as_deref().expect("it has just come"), 5));
        if !self.land.map().runways.is_empty() {
            life.ask(&airfield(self.land.map()));
        }
        life.people_round(jet);
        self.life = Some(life);
        self.lodgers.clear();
        self.settle_in();
    }

    /// Put the land in the season of what is about to be drawn.
    pub fn dress(&self, renderer: &mut Renderer) {
        // Start with the lead car. Each split-screen pane samples its own weather below.
        renderer.life.road_lights = self.wheels.as_ref().map(|w| w.road_lights());
        renderer.life.road_water = self.wheels.as_deref().filter(|w| w.is_open_world())
            .map_or(0.0, |w| w.sky.road_weather(w.car.pos).1 as f32);
        renderer.land.season = self.light_now().season(renderer.land.season);
        renderer.land.clearing(self.wheels.as_deref().and_then(Wheels::settlement));
        let kept: Vec<_> = self.wheels.as_deref().and_then(|w| w.fire_station.kept()).into_iter().collect();
        renderer.land.keep_clear(&kept);
        renderer.land.leave_out(self.props.missing());
        renderer.land.taken.clear();
        if let Some(w) = &self.wheels { renderer.land.taken.extend_from_slice(w.taken()); }
    }

    // Both seats share one sky and the same closed stage, even on the first frame.
    fn prepare_life(&mut self) {
        if let Some(life) = &mut self.life {
            if let Some(sky) = &mut life.sky {
                let c = &self.conditions;
                (sky.winter, sky.dark) = (c.winter > 0.5, c.sun.y < -0.10);
                sky.ceiling = c.weather.blanket.map_or(f64::MAX, |b| f64::from(b[0]));
            }
            life.roads_closed = self.rally.is_some();
            let c = self.wheels.as_ref().and_then(|w| w.conditions(self.land.as_ref())).unwrap_or(self.conditions);
            life.street_weather(c.winter > 0.5, c.white > 0., c.sun.y < -0.10);
        }
    }

    /// Hand the renderer what lives in view of a display of this size.
    pub fn show_life(&mut self, display: (u32, u32), renderer: &mut Renderer) {
        renderer.jets.set_cab(None);
        renderer.jets.clear_car_bodies();
        renderer.life.set_textured_trucks(Vec::new());
        self.prepare_life();
        let camera = self.camera().0;
        if self.at_sea() {
            renderer.life.show(&Picture::default());
        } else if let Some(life) = &mut self.life {
            let sight = Sight::new(camera.eye, camera.att, camera.fov_y, display.0 as f64 / display.1.max(1) as f64);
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
        if self.fight.phase != Phase::Free {
            let smoke = &self.fight.smoke;
            if let Some(out) = &self.fight.out { renderer.life.show_also(out.bodies(), []); }
            let mut puffs = smoke.puffs(camera.eye, self.land.as_ref());
            for puff in &mut puffs {
                if puff.age > 0.06 || puff.thick < 0.1 { continue; }
                for jet in std::iter::once(&self.shown.player).chain(&self.shown.others) {
                    if jet.kind != JetKind::F15EX { continue; }
                    let offset = jet.att.unrotate(puff.at - jet.pos);
                    if (offset - V3::FORWARD * 4.0).length() < 1.0 {
                        puff.at += jet.att.rotate(v3(1.58, 0.65, -1.18));
                        break;
                    }
                }
            }
            renderer.life.show_also(smoke.bodies(), puffs);
        }
        if let Some(quad) = &self.quad {
            renderer.life.show_also(quad.bodies(), []);
        }
        if let Some(race) = &self.race {
            renderer.life.show_also(race.bodies(0, self.land.as_ref()), race.puffs(0, camera.eye, self.land.as_ref()));
        }
        if let Some(air) = &mut self.air_fire && let Some(blaze) = &self.blaze {
            if let Some(burnt) = air.take_burnt_update(blaze) {
                renderer.land.set_burnt(Some(burnt));
                self.burnt_shown = true;
            }
            let first = air.panes().first().copied().unwrap_or(crate::blaze::air::CRAFT_HELO);
            renderer.life.show_also(air.bodies(first, blaze, self.land.as_ref()), air.puffs(camera.eye, self.land.as_ref()));
        } else if self.burnt_shown {
            renderer.land.set_burnt(None);
            self.burnt_shown = false;
        }
        if let Some(rally) = &self.rally {
            renderer.life.show_also(rally.bodies(), rally.puffs(camera.eye, self.land.as_ref()));
            if rally.inside {
                rally.own.wheels.near.mirror(&mut renderer.life.mirror_road,camera.eye,camera.att.forward());
            }
            if let Some(other) = rally.ghost() {
                let gap = (other.wheels.car.pos-rally.own.wheels.car.pos).length();
                let fade = guns_core::math::smoothstep(gap,3.5,11.) * (1.-guns_core::math::smoothstep(gap,85.,135.));
                if fade > 0. { renderer.life.show_ghost(other.wheels.bodies(),fade as f32); }
            }
        }
        if let Some(foot) = &self.foot {
            let cab = if renderer.jets.has_cab() {
                foot.truck.cab_pose(0, !foot.drives, 985.0, 0.0, self.conditions.white > 0.0)
            } else { None };
            renderer.jets.set_cab(cab);
            if renderer.jets.has_car_body() {
                let poses = foot.truck.car_body_poses(0, !foot.drives, 0.0, self.conditions.white > 0.0);
                show_trucks(&mut renderer.jets, &mut renderer.life, poses, &[], false, 0.0);
            }
            renderer.life.show_also(foot.bodies_with_cab(cab.is_some()), foot.puffs(camera.eye, self.land.as_ref()));
        }
        if let Some(wheels) = &self.wheels {
            if let Some(life) = &mut self.life && wheels.is_open_world() {
                life.lamps = wheels.sky.lamps(self.land.map());
            }
            if let Some((ghost, fade)) = wheels.stage_ghost(0) {
                renderer.life.show_ghost(ghost, fade);
            }
            let rain = if wheels.is_open_world() { wheels.sky.road_weather(wheels.car.pos).1 } else { 0.0 };
            let snow = wheels.is_open_world() && wheels.sky.snowy() && self.light_now().white > 0.0;
            let cab = if renderer.jets.has_cab() {
                wheels.cab_pose(0, wheels.is_walking(), 985.0, rain, snow)
            } else { None };
            renderer.jets.set_cab(cab);
            let mut bodies = wheels.bodies_for_cab(0, cab.is_some());
            bodies.extend(wheels.corridor_bodies(camera.eye, self.land.as_ref()));
            if renderer.jets.has_car_body() {
                let poses = wheels.car_body_poses(0, wheels.is_walking(), rain, snow);
                show_trucks(&mut renderer.jets, &mut renderer.life, poses, &bodies, snow, wheels.time);
            }
            renderer.life.cutaway=wheels.cutaway();
            renderer.life.vessel_wake(wheels.wake());
            renderer.life.vessel_wake(wheels.barge_wake());
            renderer.life.vessel_wake(wheels.serpent_wake());
            renderer.life.show_also(bodies, wheels.puffs(camera.eye, self.land.as_ref()));
            wheels.road_view(&mut renderer.life, 0, camera, self.light_now());
        }
        if let Some(blaze) = &self.blaze {
            let land = self.land.as_ref();
            renderer.life.show_fire(&blaze.fire, &blaze.spray, camera.eye, |e, n| land.height(e, n));
            if let Some(flock) = &blaze.drones {
                renderer.life.show_also(flock.bodies(1.0), []);
            }
            let thermal_on = self.thermal_preview || blaze.drones.as_ref().is_some_and(|f| f.flying && f.thermal);
            let smoke_blind = blaze.drones.as_ref().filter(|f| f.flying && !f.thermal).map_or(0.0, |f| f.smoke_blind);
            let spots = if thermal_on { crate::blaze::drones::thermal_spots(blaze, camera.eye) } else { Vec::new() };
            renderer.set_thermal(thermal_on, smoke_blind, &spots);
        } else {
            renderer.set_thermal(self.thermal_preview, 0.0, &[]);
        }
        if let Some(h) = &self.helo && let Some(storm) = &h.storm {
            renderer.life.show_also(storm.bodies(&h.flight), []);
        }
        if let Some(h) = &self.helo && let Some(raid) = &h.raid && raid.engaged {
            renderer.life.show_also(raid.bodies(), raid.puffs(camera.eye, self.land.as_ref()));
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
        self.trigger = GunButton::default();
        if self.fight.phase.combat_controls() { self.hands.let_go(); }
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

    fn obey(&mut self, input: &DeviceInput, raw: &DeviceInput, step: crate::clock::Advance) -> Intent {
        let dt = step.elapsed;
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
        let transmit = input.keys_pressed & key::T != 0 && (input.keys | input.keys_pressed) & key::SHIFT == 0;
        self.talk |= self.tower.is_some() && self.menu.page == Page::Flying
            && (transmit || self.device != Device::Remote && input.pressed & button::LEFT != 0);
        if let Some(back) = &mut self.back {
            back.rest();
        }
        if let Some(bush) = &mut self.bush {
            bush.rest();
        }
        if let Some(race) = &mut self.race {
            race.rest();
        }
        if let Some(air) = &mut self.air_fire {
            air.rest();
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
            if self.menu.page == Page::Flying { wheels.begin_frame(); } else { wheels.rest(); }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(shootout) = &mut self.shootout {
            shootout.rest();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.menu.page!=Page::Flying && let Some(moon)=&mut self.moon {moon.rest();}
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(space) = &mut self.space && self.link.is_none() { space.rest(); }
        if let Some(rally) = &mut self.rally {
            if self.menu.page == Page::Flying { rally.begin_frame(); } else { rally.rest(); }
        }
        match self.menu.page {
            Page::Front => {
                self.at_the_front(input, raw);
                rest
            }
            Page::Title => {
                if self.reader.read(input).choose {
                    self.begin_mission(self.first_here());
                    self.go(Page::Flying, raw);
                }
                rest
            }
            #[cfg(not(target_arch = "wasm32"))]
            Page::Flying if self.in_hall() => {
                self.hall_read(input, raw);
                rest
            }
            #[cfg(not(target_arch = "wasm32"))]
            Page::Flying if self.in_space() => {
                self.space_read(input, raw);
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
                let idle = DeviceInput::default();
                if self.now.player.kind == JetKind::Gunship {
                    helo.observe(self.party[1-helo.pilot].as_ref(), dt);
                }
                let input = if helo.pilot == 1 { self.party[1].as_ref().unwrap_or(&idle) } else { input };
                if self.now.player.kind == JetKind::Gunship && helo.flight.helo.standing()
                    && helo.flight.helo.vel.length() < 0.6 && helo.flight.helo.broken.is_none()
                    && (input.pressed & (button::A | button::UP) != 0 || input.keys_pressed & key::ENTER != 0)
                    && let Some(wheels) = &mut self.excursion
                {
                    wheels.disembark(helo.pilot,&self.now.player,self.land.as_ref());
                    self.return_to_world(raw);
                    return rest;
                }
                let orders = if let Some(raid) = &mut helo.raid {
                    raid.easy = self.settings.easy;
                    let gunner = self.party[1 - helo.pilot].as_ref();
                    let land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
                    helo.read_raid(input, gunner, &land, dt)
                } else {
                    helo.read(input, dt)
                };
                for order in orders {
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
            Page::Flying if self.race.is_some() => {
                let mut all = self.party;
                if all[0].is_some() || self.couch.people() == 0 {
                    all[0] = Some(*input);
                }
                // The race itself knows a stick and two levers on glass. The word in the corner is the page's.
                let orders = if self.glass.is_some() && crate::wheels::menu_tapped(input, self.shape as f32 * HEIGHT, self.glass) { vec![Order::Pause] }
                    else { self.race.as_mut().expect("it is there").read(&all, self.land.as_ref(), dt) };
                for order in orders {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if self.air_fire.is_some() => {
                let mut all = self.party;
                if all[0].is_some() || self.couch.people() == 0 {
                    all[0] = Some(*input);
                }
                let orders = if self.glass.is_some() && crate::wheels::menu_tapped(input, self.shape as f32 * HEIGHT, self.glass) { vec![(0, Order::Pause)] }
                    else { self.air_fire.as_mut().expect("it is there").read(&all, self.land.as_ref(), dt) };
                let (again, leave) = self.air_fire.as_mut().map_or((false, false), |a| {
                    (std::mem::take(&mut a.wants_again), std::mem::take(&mut a.wants_leave))
                });
                if again {
                    self.restart();
                    return rest;
                }
                if leave {
                    self.front_door(raw);
                    return rest;
                }
                for (who, order) in orders {
                    self.chooser = who;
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
            Page::Flying if let Some(rally) = &mut self.rally => {
                let wide = self.shape as f32 * HEIGHT;
                let orders = if let Some(other) = &mut rally.rival {
                    let mut orders = Vec::new();
                    if other.finish.is_none() {
                        if let Some(hand) = self.party[1] {
                            for order in other.read(&hand, wide, dt) {
                                match order {
                                    Order::ChangeView => { other.inside = !other.inside; self.cut = true; }
                                    Order::Pause => orders.push(order),
                                    _ => {}
                                }
                            }
                        } else { other.rest(); }
                    }
                    if input.pressed & button::MENU != 0 || input.keys_pressed & guns_core::key::ESCAPE != 0 {
                        orders.clear();
                        orders.push(Order::Pause);
                    } else if orders.is_empty() {
                        if rally.finish.is_none() {
                            orders.extend(rally.read(input, wide, dt));
                        } else if other.finish.is_some() {
                            let again = |i: &DeviceInput| i.pressed & (button::A | button::CLICK) != 0
                                || i.keys_pressed & guns_core::key::ENTER != 0;
                            if again(input) || self.party[1].as_ref().is_some_and(again) { orders.push(Order::Restart); }
                        }
                    }
                    orders
                } else { rally.read(input, wide, dt) };
                for order in orders {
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
            Page::Flying if self.wheels.is_some() => {
                let (wide, glass) = (self.wide(), self.glass);
                // If flying firefighting drones off the parked truck, route input to the flock while the truck waits.
                if self.blaze.as_ref().and_then(|b| b.drones.as_ref()).is_some_and(|f| f.flying) {
                    if let Some(wheels) = &mut self.wheels {
                        wheels.rest();
                    }
                    let mut orders = Vec::new();
                    if let Some(blaze) = &mut self.blaze && let Some(mut flock) = blaze.drones.take() {
                        orders = flock.read(input, blaze, wide, dt);
                        self.drone_hints.drop |= flock.hints.drop;
                        self.drone_hints.heat |= flock.hints.heat;
                        self.drone_hints.hose |= flock.hints.hose;
                        self.drone_hints.back |= flock.hints.back;
                        blaze.drones = Some(flock);
                    }
                    for order in orders {
                        self.order(order, raw);
                    }
                    return rest;
                }
                if let Some(wheels) = &mut self.wheels && let Some(blaze) = &mut self.blaze
                    && crate::blaze::drones::Flock::can_launch(wheels.car.pos, wheels.car.vel.length(), blaze)
                {
                    let roof_h = if wheels.which == crate::wheels::Which::FireEngine { 3.00 } else { 1.85 };
                    let roof = v3(wheels.car.pos.x, self.land.height(wheels.car.pos.x, wheels.car.pos.z) + roof_h, wheels.car.pos.z) + wheels.car.att.rotate(v3(0.0, 0.0, -0.15));
                    let heading = wheels.car.att.forward().flat().heading();
                    if let Some(flock) = &mut blaze.drones {
                        flock.anchor(roof, heading);
                    }
                    if crate::blaze::drones::wants_launch(input, self.device) {
                        wheels.rest();
                        match &mut blaze.drones {
                            Some(flock) => flock.take_control(),
                            None => {
                                let mut flock = crate::blaze::drones::Flock::launch(roof, heading);
                                flock.hints.drop |= self.drone_hints.drop;
                                flock.hints.heat |= self.drone_hints.heat;
                                flock.hints.hose |= self.drone_hints.hose;
                                flock.hints.back |= self.drone_hints.back;
                                blaze.drones = Some(flock);
                            }
                        }
                        self.cut = true;
                        return rest;
                    }
                }
                let mut all = self.party;
                if all[0].is_some() || self.couch.people() == 0 {
                    all[0] = Some(*input);
                }
                let wheels = self.wheels.as_mut().expect("checked");
                if self.bound.is_none() && self.excursion.is_none() && wheels.invitation().is_none()
                    && let Some(seat) = (0..2).find(|&i| all[i].is_some_and(|h| wheels.boards_tandem(i,&h,wide,glass)))
                {
                    wheels.rest();
                    self.boarding = Some(seat);
                    self.fly_to(Go::TandemRamp, raw);
                    return rest;
                }
                wheels.jet_help(self.settings.easy);
                for (seat, input) in all.iter_mut().take(2).enumerate() {
                    if wheels.jet_for(seat).is_some() && let Some(hand) = input {
                        *hand = self.settings.comfort.for_flying(hand, self.settings.easy);
                    }
                }
                let offer = wheels.invitation();
                wheels.regroup(&mut all,self.land.as_ref(),self.life.as_ref(),self.now.time);
                if let Some(game) = wheels.games(&mut all) {
                    wheels.rest();
                    if game == Go::Alyeska {
                        let host = offer.map_or(0, |(from, _)| from);
                        wheels.begin_snow(self.land.as_ref(), wheels.door_gear(host));
                        self.cut = true;
                    } else if matches!(game, Go::Drive | Go::KartSprint | Go::Marines) {
                        let (trip, unavailable) = if game == Go::Marines {
                            (Some(Wheels::landing(self.land.as_ref(),wheels.panes()>1)), "LANDING UNAVAILABLE")
                        } else if game == Go::KartSprint {
                            (wheels.kart_sprint(self.land.as_ref()), "RUNWAY KARTS UNAVAILABLE")
                        } else {
                            (self.parked_pass.take().map(|mut pass| {
                                if pass.panes() > wheels.panes() { pass.play_solo(0); }
                                if pass.panes() < wheels.panes() { pass.add_second_player(self.land.as_ref()); }
                                *pass
                            }).or_else(|| wheels.mountain_drive(self.land.as_ref(),0.)), "HATCHER PASS IS UNAVAILABLE")
                        };
                        let Some(trip) = trip else {
                            self.note = Some((unavailable, 4.0));
                            return rest;
                        };
                        if self.trip_origin.is_none() { self.drive_save = wheels.snapshot(); }
                        if game == Go::KartSprint {
                            self.kart_origin = self.wheels.take();
                        } else {
                            // A held brake must not become reverse in the new buggy.
                            self.couch.handoff(&self.party);
                            // Each turn around on the pass keeps the original parking places.
                            if self.trip_origin.is_none() {
                                self.on_pass = game == Go::Drive;
                                self.trip_origin = self.wheels.take();
                            }
                        }
                        self.go(Page::Flying, raw);
                        self.drive(trip);
                        self.cut = true;
                    } else {
                        self.excursion = self.wheels.take();
                        self.fly_to(game, raw);
                    }
                    self.menu.return_to = self.return_world().map(Wheels::return_label);
                    self.play(Cue::Choose);
                    return rest;
                }
                let changed = wheels.invitation() != offer;
                let skiing = wheels.winter.is_some();
                let flying = [0,1].map(|seat| wheels.jet_for(seat).is_some());
                if let Some(snow)=&mut wheels.winter {self.unsaved |= snow.sync(&mut self.wallets);}
                wheels.explore.raid_unlocked = self.career.raid_best.is_some();
                wheels.explore.raid_part_best = self.career.raid_part_best;
                let orders = wheels.read_all(&all, wide, glass, self.land.as_ref(), dt);
                // One pilot can return while the other player is still driving or flying.
                for (seat,was_flying) in flying.into_iter().enumerate() {
                    if was_flying && wheels.jet_for(seat).is_none() {
                        self.couch.handoff_seat(seat,self.party[seat].as_ref());
                    }
                }
                if skiing && wheels.winter.is_none() { self.couch.handoff(&self.party); }
                if changed { self.play(Cue::Move); }
                if let Some(w) = &mut self.wheels
                    && let Some(part) = w.explore.launch_raid_part.take()
                    && let Some(stage) = crate::raid::Stage::from_index(part)
                {
                    if self.trip_origin.is_none() && self.kart_origin.is_none() { self.drive_save = w.snapshot(); }
                    self.excursion = self.wheels.take();
                    self.menu.return_to = self.return_world().map(Wheels::return_label);
                    self.career.raid_runs = self.career.raid_runs.wrapping_add(1);
                    self.unsaved = true;
                    let best = self.career.raid_part_best[part];
                    let play = HeloPlay::raid_part(
                        stage,
                        self.career.raid_runs,
                        self.settings.easy,
                        self.career.raid_lessons,
                        best,
                        self.settings.helicopter,
                        self.land.as_ref(),
                    );
                    self.play(Cue::Choose);
                    self.fly_helicopter(play);
                    return rest;
                }
                if let Some(w) = &self.wheels && w.explore.launch_rally {
                    if self.trip_origin.is_none() && self.kart_origin.is_none() { self.drive_save = w.snapshot(); }
                    self.unsaved = true;
                    self.fly_to(Go::Rally, raw);
                    return rest;
                }
                if let Some(w) = &mut self.wheels && w.take_jet() {
                    if self.trip_origin.is_none() && self.kart_origin.is_none() { self.drive_save = w.left_for_the_jet(); }
                    self.unsaved = true;
                    self.play(Cue::Choose);
                    self.fly_to(Go::Dogfight, raw);
                    return rest;
                }
                for order in orders {
                    self.order(order, raw);
                }
                rest
            }
            Page::Flying if self.run.is_some() => {
                let fitted = self.settings.comfort.for_flying(input, self.settings.easy);
                self.fly_mission(&fitted, raw, dt)
            }
            Page::Flying if self.offered(input) => {
                // Coaching off: the marks, the advice and the lessons. How it flies is the same as it was.
                self.settings.help = false;
                self.school.skip();
                self.school.teacher.known.pilot = true;
                self.unsaved = true;
                self.gate.close(raw);
                self.fly_free();
                self.note = Some(("ALL YOURS. COACHING IS OFF: IT IS IN THE MENU, UNDER SETTINGS", 6.0));
                rest
            }
            Page::Flying => {
                if self.answer(input) {
                    return rest;
                }
                // In the open air the jet's own stick is in whoever's hands, whatever help is set.
                let own = self.flies_own();
                if own && !self.flight.body.is_out() {
                    self.sample_trigger(input);
                } else {
                    self.trigger = GunButton::default();
                }
                self.slowing = own && self.slowing(input);
                let helped = !own && self.school.suits(&self.settings, self.device, &self.now);
                let tapped = self.on_the_words(input);
                let mut fitted = self.settings.comfort.for_flying(input, helped && self.settings.easy);
                if own && self.device == Device::Keyboard && self.fight.phase.combat_controls() {
                    self.hands.arrows(&mut fitted, step.steps > 0);
                }
                let (intent, orders) = if self.flight.circuit_cues.is_some() {
                    let (mut intent, orders) = self.hands.fly(&fitted, &self.now, dt);
                    if let Intent::Hands(c) = &mut intent && self.device == Device::Keyboard {
                        c.power_free = false;
                        c.wheels_free = false;
                        c.unhelped = true;
                        c.pitch = (c.pitch/KEYED).clamp(-1.,1.);
                    }
                    (intent,orders)
                } else if self.came_home && !matches!(self.now.approach.leg, Leg::None) {
                    // Brought home, he leans on a jet that lands itself, whatever is in his hands.
                    let (_, orders) = self.hands.fly(&fitted, &self.now, dt);
                    (Intent::Thumb(leaning(&fitted)), orders)
                } else if helped && !self.now.taxi.on {
                    self.school.fly(&mut self.hands, input, &fitted, &self.now, dt, tapped, self.settings.easy)
                } else if own {
                    self.own_hands(&fitted, dt)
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
                self.front_again(raw);
                rest
            }
            Page::Paused if self.elsewhere.is_some() => {
                self.choose_a_flight(input, raw);
                self.front_again(raw);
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
                if input.keys_pressed & guns_core::key::R != 0 && self.front.is_none() {
                    self.choose(Choice::Restart, raw);
                } else if self.card.is_some() {
                    // Any press puts the card away.
                    let p = self.reader.read(input);
                    let again = input.keys_pressed & (key::TAB | key::H) != 0 || input.pressed & button::OPTIONS != 0;
                    if p.choose || p.back || again {
                        self.card = None;
                        self.play(Cue::Back);
                        if std::mem::take(&mut self.peeking) {
                            self.diagram.refresh();
                            self.go(Page::Flying, raw);
                        }
                        self.front_again(raw);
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
        // Free Drive owns Tab for the trip planner and returning from the snow.
        if raw.keys_pressed & key::TAB != 0 && self.wheels.as_ref().is_some_and(|w| w.is_open_world() && !w.is_walking()) {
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
        grip::reach(self.school.draws_hands() && self.settings.help && !crewed)
    }

    /// Whether the current guide owner holds a positional controller (e.g. 8BitDo / Nintendo face layout).
    fn active_by_place(&self) -> bool {
        self.device == Device::Pad && pads::is_unsure(self.couch.model(self.diagram_seat()))
    }

    fn guide_seat(&self) -> usize {
        if self.menu.page == Page::Paused && self.card == Some(Card::Controls) && self.party.get(self.chooser).is_some_and(Option::is_some) {
            self.chooser
        } else {
            0
        }
    }

    fn diagram_seat(&self) -> usize {
        if self.menu.page == Page::Paused && self.card == Some(Card::Controls) {
            self.guide_seat()
        } else if self.menu.page == Page::Flying {
            0
        } else {
            self.chooser
        }
    }

    /// Current visibility and state of the corner controller picture.
    pub fn diagram_view(&self) -> diagram::DiagramView {
        let mut d = self.diagram.view(self.menu.page == Page::Paused, self.active_by_place());
        if (!self.auto_guide() || self.bush.is_some() && !self.settings.help) && !self.diagram.pinned()
            && self.menu.page == Page::Flying
        {
            d.alpha = 0.0;
        }
        d
    }

    // In the jet the pilot can still call up the controller with L3 or pause.
    // Keep automatic guidance for lessons, other vehicles and external views.
    fn auto_guide(&self) -> bool {
        self.flown == Some(Go::About) || self.menu.page != Page::Flying || self.view() != View::Cockpit || self.shown.player.kind != JetKind::F22
            || self.run.is_some() || self.fight.phase.has_him() || self.school.speaking() || self.school.play().is_some()
            || self.is_aside() || self.helo.is_some()
            // Touchdown is still part of the approach. Leave the runway clear
            // until the pilot asks for the diagram or enters a ground activity.
            || (self.shown.player.on_ground && (self.shown.player.surfaces.viper_panel || self.shown.approach.leg != Leg::RollOut))
    }

    /// The exact physical-control bindings the corner picture draws right now.
    pub fn diagram_mapped(&self) -> diagram::Mapped {
        let (_, rows, role) = self.diagram_mode();
        diagram::map_rows(self.device, rows, role)
    }

    /// Update the corner controller picture's usage-based fade and mode/controller tracking.
    fn mind_the_diagram(&mut self, input: &DeviceInput, dt: f64) {
        let (mode_id, rows, role) = self.diagram_mode();
        let mapped = diagram::map_rows(self.device, rows, role);
        let key = (mode_id, self.device, self.active_by_place());
        let playing = self.menu.page == Page::Flying && self.demo.is_none() && self.crashed().is_none();
        self.diagram.on_request = self.fight.phase.is_on() || self.rally.is_some() || self.wheels.as_ref().is_some_and(|w| !w.is_walking() && w.winter.is_none());
        self.diagram.known = self.career.knows;
        self.diagram.step(key, mapped.core_mask, input, playing, dt);
        // While something is asked for, that is the one thing.
        let asked = self.school.play().is_some() || self.helo.as_ref().and_then(|h| h.scene.as_ref()).is_some_and(|scene| scene.lesson().is_some());
        if playing && !asked { self.diagram.tell(diagram::told(self.device, rows, role), dt); }
        if self.career.knows != self.diagram.known {
            self.career.knows = self.diagram.known;
            self.unsaved = true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let taught = self.diagram.knows();
            if let Some(moon) = &mut self.moon { moon.taught = taught; }
            if let Some(space) = &mut self.space { space.taught = taught; }
        }
    }

    /// Mode identifier, real binding rows (read directly from `hud::words` / `remote::card`), and active seat role.
    fn diagram_mode(&self) -> (u8, &'static [(&'static str, &'static str)], diagram::Role) {
        use diagram::Role;
        let d = self.device;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(trip)=&self.moon {return (23,trip.diagram(d,self.diagram_seat()),Role::All)}
        if self.in_space() {
            return (16, crate::mine::space_page::bindings(d), Role::All);
        }
        if let Some(snow) = self.wheels.as_ref().and_then(|w| w.winter.as_ref()) {
            return (17, snow.bindings(self.diagram_seat(), d), Role::All);
        }
        if self.rally.is_some() {
            return (18, hud::words::rally(d), Role::Driving);
        }
        if let Some(tow) = &self.tow {
            let role = if tow.by_the_wing == Some(0) { Role::Wing } else { Role::Driving };
            return (1, hud::words::on_tow(d), role);
        }
        if self.quad.is_some() {
            return (2, hud::words::drone(d), Role::All);
        }
        if let Some(foot) = &self.foot {
            return if foot.drives { (4, hud::words::at_the_wheel(d), Role::All) } else { (3, hud::words::walking(d), Role::All) };
        }
        if let Some(w) = self.wheels.as_ref().filter(|w| w.is_walking()) {
            return (3, hud::words::exploring(d,w.at_base() && w.panes()==1), Role::All);
        }
        if self.wheels.is_some() {
            return (4, hud::words::at_the_wheel(d), Role::All);
        }
        if self.nordo.is_some() {
            return (5, hud::words::by_hand(d), Role::All);
        }
        if let Some(back) = &self.back {
            let role = if back.master == Some(0) && back.pilot != Some(0) { Role::Ramp } else { Role::Driving };
            return (6, hud::words::behind(d), role);
        }
        if self.bush.is_some() {
            return (7, if d == Device::Remote { remote::card(remote::Part::Bush) } else { hud::words::in_bush(d) }, Role::All);
        }
        if self.race.is_some() {
            return (8, if d == Device::Remote { remote::card(remote::Part::Race) } else { hud::words::controls(d, self.settings.easy) }, Role::All);
        }
        if self.air_fire.is_some() {
            return (21, hud::words::in_tandem(d), Role::All);
        }
        if self.pair.is_some() {
            return (9, if d == Device::Remote { remote::card(remote::Part::Pair) } else { hud::words::controls(d, self.settings.easy) }, Role::All);
        }
        if let Some(helo) = &self.helo {
            if let Some(crew) = &helo.crew {
                let role = if crew.winch == Some(0) && crew.pilot != Some(0) { Role::Hoist } else { Role::Flying };
                return (10, hud::words::in_crew(d), role);
            }
            if helo.raid.as_ref().is_some_and(|r| r.engaged) {
                return (21, hud::words::in_raid(d), Role::All);
            }
            return if helo.hands.eased { (20, hud::words::in_tandem(d), Role::All) } else { (11, hud::words::in_helicopter(d), Role::All) };
        }
        if self.flies_own_mode() {
            let rows = hud::stick_rows(d, self.fight.phase.combat_controls(), self.settings.comfort.reach);
            return (12, rows, Role::All);
        }
        if d == Device::Remote && self.school.landing().is_some() {
            return (13, remote::card(remote::Part::Landing), Role::All);
        }
        let role = if d == Device::Remote {
            if !matches!(self.now.approach.leg, Leg::None | Leg::Away) { Role::Landing } else { Role::Cruise }
        } else {
            Role::All
        };
        (if self.settings.easy { 14 } else { 15 }, hud::words::controls(d, self.settings.easy), role)
    }

    /// The point to keep in sight changes with the procedure, never the controls or the flight path.
    fn reference(&self) -> Option<(&'static str, V3)> {
        let frame = &self.shown;
        let jet = &frame.player;
        if self.helo.is_some() || self.is_aside() || self.nordo.is_some() || jet.on_ground || !jet.alive
            || self.fight.phase.combat_view()
        {
            return None;
        }
        if let Some(run) = &self.run {
            if run.stage != Stage::Fly || run.is_watching() || run.duel().is_some() { return None; }
            if let Some(trail) = run.trail() {
                // Don't give away the lead through cloud before visual or radar contact.
                return trail.is_tied().then_some(("LEAD", trail.lead));
            }
            if let Some(low) = run.low() {
                let (_, mut point) = low.goal();
                point.y = self.land.height(point.x, point.z);
                return Some(("ROUTE", point));
            }
            if let Some(eye) = run.eye() { return Some(("CAMERA", eye)); }
            if let Some(show) = run.flypast() { return Some(("FAIR", show.fair())); }
            if let Some(lead) = run.lead() {
                return lead.wingman(frame).map(|at| ("WING", at));
            }
        }
        let a = &frame.approach;
        match a.leg {
            Leg::Home => Some(("RUNWAY", a.threshold)),
            Leg::Initial => self.flight.runway().map(|r| ("RUNWAY", r.point(r.length, 0.0))),
            Leg::Break | Leg::Downwind | Leg::Base | Leg::Final if !a.flare && (a.leg != Leg::Final || a.distance > 0.0) => {
                let axis = V3::from_heading(a.heading, 0.0);
                Some(("RUNWAY", a.threshold + axis * crate::runway::AIM))
            }
            Leg::None => frame.wing.lead.and_then(|id| frame.jet(id)).map(|j| ("LEAD", j.pos)),
            _ => None,
        }
    }

    // This is a camera request, never a control input. Keep the forward
    // sight until the pilot has actually committed to the break.
    fn runway_look(&self) -> bool {
        if self.is_aside() || !self.flight.guided() || self.flight.out_of_range()
            || self.view() != View::Cockpit || self.menu.page != Page::Flying
            || self.check_ahead.is_some() || self.hands.look != Look::default()
            || self.head_pose.engaged() { return false; }
        let a = &self.shown.approach;
        let jet = &self.shown.player;
        let turning = match a.leg {
            Leg::Break => self.flight.runway().is_some_and(|r| r.off_heading(jet.vel.heading()).abs() > deg(95.)),
            Leg::Downwind | Leg::Base => true,
            _ => false,
        };
        turning && self.reference().is_some()
    }

    pub fn padlocked(&self) -> bool {
        self.padlock || self.runway_look()
    }

    /// Combat and the camera duel own their targets even between passes.
    fn padlock_target(&self) -> Option<V3> {
        if self.helo.is_some() || self.is_aside() || self.now.player.on_ground || !self.now.player.alive {
            return None;
        }
        if let Some(foe) = self.fight.other().filter(|_| self.fight.phase.has_him()) {
            return Some(foe.jet().pos);
        }
        if let Some(duel) = self.run.as_ref().and_then(|r| r.duel()) {
            return duel.seen();
        }
        self.reference().map(|(_, at)| at)
    }

    /// Tap to lock or let go. From a lock, hold for the forward sight
    /// and release to look back at the current reference. A remote uses its hold to slow.
    fn mind_the_padlock(&mut self, input: &DeviceInput, dt: f64) {
        const TAP: f64 = 0.28;
        let touch = self.device == Device::Touch && self.fight.phase.combat_controls() && input.triggers[0] > 0.5;
        let tapped = touch && !self.lock_held;
        self.lock_held = touch;
        if self.menu.page != Page::Flying || self.demo.is_some() {
            self.remote_play_held = None;
            self.check_ahead = None;
            return;
        }
        if self.padlock_target().is_none() {
            self.padlock = false;
            self.remote_play_held = None;
            self.check_ahead = None;
            return;
        }
        let procedure = !self.fight.phase.combat_view() && !self.run.as_ref().is_some_and(|r| r.duel().is_some());
        // An early gear call must not toggle the view while the legs are extending.
        let can_tap_a = self.now.approach.grade.is_none() && !self.run.as_ref().is_some_and(|r|
            r.talks() || r.eye().is_some() || r.closed().is_some_and(|c| c.leg == Leg::Base)
        );
        let remote_lock = self.device == Device::Remote &&
            (self.flies_own() || self.run.as_ref().is_some_and(|r| r.duel().is_some()));
        if !remote_lock { self.remote_play_held = None; }
        let (pressed, down) = match self.device {
            Device::Touch => (tapped, touch),
            Device::Pad if procedure && (input.pressed | input.buttons) & button::B != 0 => {
                (input.pressed & button::B != 0, input.buttons & button::B != 0)
            }
            Device::Pad if can_tap_a => (input.pressed & button::A != 0, input.buttons & button::A != 0),
            Device::Remote if remote_lock => {
                if input.pressed & button::PLAY_PAUSE != 0 {
                    self.remote_play_held = Some(0.0);
                }
                let tap = if remote::slows(input) {
                    if let Some(held) = &mut self.remote_play_held { *held += dt; }
                    false
                } else { self.remote_play_held.take().is_some_and(|held| held < TAP) };
                (tap, false)
            }
            Device::Keyboard | Device::None if self.tower.is_none() || procedure &&
                ((input.keys | input.keys_pressed) & key::SHIFT != 0 || self.check_ahead.is_some()) => {
                // T advances the throttle on the left-hand layout.
                let lock = if self.fight_lever() {
                    match self.settings.comfort.reach {
                        Reach::Left => key::X,
                        Reach::Right => key::J | key::T,
                        Reach::Both => key::T,
                    }
                } else { key::T };
                (input.keys_pressed & lock != 0, input.keys & lock != 0)
            }
            _ => (false, false),
        };
        if pressed && !self.padlock && self.runway_look() {
            self.check_ahead = Some((self.device,0.0));
            return;
        }
        if pressed {
            // Start the return immediately, even for a tap. A press that
            // fitted between pictures cannot turn into a held glance.
            self.check_ahead = (self.padlock && down && (self.fight.phase.is_on() || procedure)).then_some((self.device, 0.0));
            self.padlock = !self.padlock;
            self.play(if self.padlock { Cue::Move } else { Cue::Back });
        } else if let Some((device, elapsed)) = self.check_ahead.take()
            && device == self.device && (self.fight.phase.is_on() || procedure)
        {
            if down {
                self.check_ahead = Some((device, elapsed + dt));
            } else if elapsed + dt >= TAP && !self.runway_look() {
                self.padlock = true;
                self.play(Cue::Move);
            }
        }
    }

    /// What the hands are doing, for the drawing of it and to know who still needs one.
    fn watch_hands(&mut self, input: &DeviceInput) {
        if self.menu.page != Page::Flying || self.demo.is_some() {
            return;
        }
        let jet = &self.now.player;
        let flies = self.helo.is_none() && !self.is_aside();
        // In the helicopter and the small aeroplane the lever on a controller is the right stick; the jet keeps the triggers.
        let flying = self.helo.is_some() || self.bush.is_some();
        let grip = Grip { lever: flies.then_some(0.5 * jet.throttle), brake: flies && hud::braking(jet), ..Grip::of(input, flying, self.helo.is_some()) };
        self.school.hold(grip);
    }

    /// The seat that somebody is in now, if there is a list of things to try in it.
    fn seat(&self) -> Option<(Sits, &'static [play::Deed])> {
        if self.run.is_some() || self.demo.is_some() || self.is_aside() || self.fight.phase.has_him() {
            return None;
        }
        match &self.helo {
            Some(helo) if helo.scene.is_none() && helo.crew.is_none() => Some((
                Sits::Helicopter,
                match self.device {
                    Device::Remote => play::HELICOPTER_BY_THUMB,
                    Device::Pad | Device::Keyboard | Device::None if !helo.hands.eased => play::HELICOPTER_OWN,
                    _ => play::HELICOPTER,
                },
            )),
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
                    let grip = self.party[place].as_ref().filter(|_| place > 0).map_or(first, |i| Grip::of(i, false, false));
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
    fn mind_the_fuel(&mut self, dt: f64) {
        let left = self.now.sortie.fuel;
        let low = if self.helo.is_some() || self.now.player.on_ground || self.flight.jet.fuel.is_none() { 0 } else if left < BINGO { 2 } else { u8::from(left < JOKER) };
        if low > self.told_fuel && !self.is_aside() {
            self.told_fuel = low;
            // In a fight the fight says when it is over, and until then there is enough else to look at.
            if !self.fight.phase.has_him() {
                self.note = Some((if low > 1 { LOW_FUEL } else { "JOKER FUEL: TIME TO THINK OF HOME" }, 8.0));
            }
        }
        if self.fight.is_spent() && !std::mem::replace(&mut self.homeward, true) {
            self.told_fuel = 2;
            self.flight.go_home();
            self.note = Some((LOW_FUEL, 8.0));
        }
        self.homeward &= self.fight.is_spent();
        self.low_for = if self.told_fuel > 1 && !self.fight.phase.is_on() { self.low_for + dt } else { 0.0 };
    }

    /// The tower at a field that has one, for somebody who has come to land and is on nobody else's business.
    fn speak_to_tower(&mut self, dt: f64) {
        if self.bound.is_some() { return; }
        let ours = self.run.is_none() && self.demo.is_none() && !self.came_home && self.helo.is_none() && self.pair.is_none() && !self.school.first() && self.flight.crashed.is_none();
        if !ours || self.menu.page != Page::Flying {
            return;
        }
        if self.tower.is_none() && matches!(self.now.approach.leg, Leg::Initial | Leg::Break | Leg::Final) {
            self.tower = self.flight.runway().and_then(|r| tower_of(self.land.map(), &r, self.flight.is_viper()));
        }
        // Nobody with a remote has a button to spare for it, so it is answered for him once he has had time to read it.
        self.asked = if self.told_and_waiting() { self.asked + dt } else { 0.0 };
        self.talk |= (self.device == Device::Remote || self.flight.circuit_cues.is_some()) && self.asked > ANSWERS;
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
        for (i, hand) in all.iter_mut().enumerate() {
            let Some(hand) = hand else { pair.looking[i] = false; continue };
            let mut fit = self.settings.comfort;
            fit.looking = pair.looking[i];
            *hand = fit.for_flying(hand, pair.easy[i]);
            pair.looking[i] = fit.looking;
        }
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
        if self.fight.phase.combat_view() { return; }
        if known.offered || known.pilot || self.settings.easy || self.menu.page != Page::Flying || self.helo.is_some() || aside {
            return;
        }
        if self.struggle.watch(c.roll, self.now.gcas.flying, self.flight.crashed.is_some(), dt) {
            known.offered = true;
            self.unsaved = true;
            self.note = Some(("TOO MUCH? EASY FLYING IS IN THE MENU", 6.0));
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
        // In a dogfight the thumb is the jet's own stick on a remote: see `Fight::hands`, which says so there.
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

    /// The jet's own stick, whatever is in the hands and whatever help is set.
    /// On a remote the engine stays at full power by itself, because the middle is the gun and Play/Pause
    /// slows it. On a pad the F-22 keeps power on the triggers (RT more into afterburner, LT less and then the speed brake) and
    /// fires the gun with RB; the jet sorts out its own rudder.
    fn own_hands(&mut self, input: &DeviceInput, dt: f64) -> (Intent, Vec<Order>) {
        let device = Device::from_u32(input.device);
        let slowed = self.slowing(input);
        let fighting = self.fight.phase.combat_controls();
        if device == Device::Remote {
            self.hands.look.turn((0.0, 0.0), dt);
            let [x, y] = input.left.map(|v| soften(f64::from(v)));
            self.hands.leave_lever(if slowed { 0.0 } else { 2.0 });
            let power = if slowed { Power::Lever(0.0) } else { Power::Lever(f22::LEVER_MAX) };
            let intent = if fighting {
                Intent::Hands(Controls { pitch: crate::hands::round_pull(-y, x), roll: x, throttle: if slowed { 0.0 } else { 2.0 }, unhelped: true, ..Default::default() })
            } else {
                Intent::Own(Own { roll: x, pull: -y, power })
            };
            return (intent, pressed(input.pressed, &[(button::MENU, Order::Pause)]));
        }
        let (intent, orders) = if fighting && device == Device::Touch {
            self.hands.fight_touch(input, dt)
        } else {
            self.hands.fly_with(input, &self.now, dt, fighting)
        };
        // Read the brake after one-handed mapping. LB can be a power
        // control there. A released button must never latch the brake.
        let speed_brake = fighting && match device {
            Device::Keyboard | Device::None => input.keys & key::B != 0,
            Device::Pad | Device::Touch => input.buttons & button::LB != 0,
            Device::Remote => false,
        };
        let intent = match intent {
            // On a pad the F-22 uses the triggers directly for power and RB for the gun; the lever stays where it is put.
            Intent::Hands(c) if device == Device::Pad => Intent::Hands(Controls { speed_brake, power_free: false, ..c }),
            Intent::Hands(c) if device == Device::Touch => {
                let pitch = if !fighting {
                    (c.pitch / KEYED).clamp(-1.0, 1.0)
                } else if self.hands.tilted {
                    crate::hands::round_pull(c.pitch, c.roll)
                } else {
                    // The two axes on glass have independent stops. Keep the
                    // first quarter of thumb travel for fine aim. A 45 degree
                    // drag of one thumb radius gives most of the pull, with
                    // room to tighten the turn. Rolling alone adds no pitch.
                    c.pitch + (1.0 - c.pitch) * 0.84 * math::smoothstep(c.pitch, 0.17, 0.60)
                };
                Intent::Hands(Controls { pitch, speed_brake, ..c })
            }
            Intent::Hands(c) => {
                // Use the same lever and dry stop as the pad. Free flight
                // keeps its momentary slowdown and automatic full power.
                let throttle = if self.fight_lever() { c.throttle } else if slowed { 0.0 } else { 2.0 };
                self.hands.leave_lever(throttle);
                Intent::Hands(Controls {
                    // Easing a held pull sets a ceiling without cancelling a fine tap.
                    pitch: if fighting {
                        c.pitch.min(self.hands.break_pitch(input, self.flight.jet.pull_available()))
                    } else { (c.pitch / KEYED).clamp(-1.0, 1.0) },
                    throttle,
                    speed_brake,
                    power_free: false,
                    override_limit: input.keys & key::X != 0,
                    ..c
                })
            }
            other => other,
        };
        (intent, orders)
    }

    fn order(&mut self, order: Order, raw: &DeviceInput) {
        match order {
            Order::Pause => {
                // Other hands pause directly in meet. This order came from the primary reader.
                self.chooser = 0;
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
                self.say(if down { "GEAR DOWN SELECTED" } else { "GEAR UP SELECTED" });
            }
            Order::Press => self.flight.press(),
            Order::Closer | Order::Looser => self.flight.wing.close_up(order == Order::Closer),
            // The first press brings him in close, where there is something to go under.
            Order::CrossUnder if self.flight.circuit_cues.is_some() && self.flight.leg() != Leg::None => {
                let on = !self.flight.guided();
                self.flight.guide_circuit(on);
                self.say(if on { "CIRCUIT CUES ON" } else { "CIRCUIT CUES OFF" });
            }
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
            Choice::Restart if self.in_resort() => {
                self.couch.handoff(&self.party);
                if let Some(w) = &mut self.wheels {
                    w.winter = None;
                    w.rest();
                }
                self.go(Page::Flying, raw);
            }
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
            // To the road, in the car that was last driven, where it was left.
            Choice::SavedDrive => self.fly_to(Go::Drive, raw),
            // A mission that is a fight begins again as it was; a dogfight begins at once, wherever he is.
            Choice::NewFight if self.run.is_none() => self.fly_to(Go::Dogfight, raw),
            Choice::NewFight if self.run.as_ref().is_some_and(|r| r.stage != Stage::Fly) => self.go(Page::Viewing, raw),
            Choice::NewFight => {
                if let Some(run) = &mut self.run {
                    run.restart();
                }
                self.begin_pass();
                self.go(Page::Flying, raw);
            }
            Choice::Resume => {
                self.go(Page::Flying, raw);
            }
            // At the wheel: left and right on the line of the car change it behind the page, and the page stays.
            Choice::Car if self.menu.driving => {
                let way = if self.menu.turned < 0 { wheels::cars::Way::Back } else { wheels::cars::Way::On };
                if let Some(w) = &mut self.wheels {
                    w.step_car_at(self.chooser, way, self.land.as_ref());
                }
            }
            Choice::Map if self.menu.driving => {
                if let Some(w) = &mut self.wheels {
                    w.explore.raid_unlocked = self.career.raid_best.is_some();
                    w.explore.raid_part_best = self.career.raid_part_best;
                    w.open_map(self.land.as_ref());
                }
                self.go(Page::Flying, raw);
            }
            Choice::Rally if self.menu.driving => {
                if let Some(w) = &mut self.wheels {
                    w.guide_to_rally(self.land.as_ref());
                }
                self.go(Page::Flying, raw);
            }
            Choice::Weather if self.menu.driving => {
                if let Some(w) = &mut self.wheels {
                    w.next_weather();
                }
            }
            Choice::Car | Choice::Map | Choice::Rally | Choice::Weather => {}
            Choice::Restart => {
                self.restart();
                self.go(Page::Flying, raw);
            }
            Choice::Padlock => {
                self.padlock = !self.padlock && self.reference().is_some();
                self.go(Page::Flying, raw);
            }
            Choice::PracticeSight => {
                self.settings.practice_sight = !self.settings.practice_sight;
                self.unsaved = true;
            }
            Choice::HudScales => {
                self.settings.scales = !self.settings.scales;
                self.unsaved = true;
            }
            // The fight is over and he flies on: the same jet, where it is, as fast as it is going.
            Choice::KnockItOff => {
                if let Some(line) = self.fight.knock_off() {
                    self.word = Some((line, 0.0));
                    self.cues.push(Moment::Said(line));
                }
                self.go(Page::Flying, raw);
            }
            Choice::Else => {
                // From settings, or from the page: the list stands on its own.
                self.desk = None;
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
            Choice::Seats if self.menu.driving => {
                self.couch.handoff(&self.party);
                self.couch.swap_drivers();
                self.party.swap(0, 1);
                if self.chooser < 2 { self.chooser ^= 1; }
                self.go(Page::Flying, raw);
            }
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
                    crew.asks_to_change(self.chooser, &self.party);
                }
                if let Some(pair) = &mut self.pair {
                    // In somebody else's jet it begins again.
                    pair.change_seats();
                    pair.again(self.land.as_ref());
                }
                self.go(Page::Flying, raw);
            }
            Choice::Leave if self.menu.driving || self.menu.rover_pair => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(trip) = &mut self.moon {
                    trip.keep_driver(self.chooser);
                    self.menu.rover_pair = false;
                }
                self.couch.keep_only(self.chooser);
                let kept = self.party[self.chooser];
                self.party.fill(None);
                self.party[0] = kept;
                self.keep_traveller(self.chooser);
                self.chooser = 0;
                self.go(Page::Flying, raw);
            }
            // Two players, one line in settings: what it says. Left and right on the line said which.
            Choice::Players => {
                if self.desk.is_none_or(|d| d.players) {
                    self.choose(Choice::Seats, raw);
                } else {
                    self.choose(Choice::Leave, raw);
                }
            }
            Choice::Leave => {
                // In a shared job the chooser leaves. In the driving menu the chooser stays.
                if self.excursion.is_some() && self.couch.people() == 2 && self.chooser < 2 && self.couch.has(1) {
                    self.keep_traveller(1 - self.chooser);
                }
                self.couch.leave(self.chooser);
                self.go(Page::Flying, raw);
            }
            Choice::HelicopterControls => self.turn_card(Card::Controls),
            Choice::View if let Some(pair) = &mut self.pair => {
                pair.change_view(self.chooser);
                self.go(Page::Flying, raw);
            }
            Choice::View => self.next_view(),
            Choice::Home => {
                self.flight.go_home();
                self.go(Page::Flying, raw);
            }
            Choice::Radio if self.menu.driving => {
                if let Some(w) = &mut self.wheels {
                    w.turn_radio();
                }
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
                // It stays on the page, and says what it is now.
                self.desk = self.desk.map(|d| Desk { item: d.item, ..d });
            }
            Choice::Credits => self.turn_card(Card::Credits),
            Choice::Comfort => {
                self.desk = Some(self.settings_page());
                self.reader = Reader::default();
            }
            Choice::Skip => {
                self.school.skip();
                self.unsaved = true;
                self.go(Page::Flying, raw);
                self.fly_free();
            }
            Choice::Classic => self.leaving = true,
            Choice::End if self.return_world().is_some() => self.return_to_world(raw),
            Choice::End if self.fronted => self.front_door(raw),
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
        self.trigger = GunButton::default();
        log::info!("{page:?}");
        if page == Page::Flying {
            self.tilt.centre();
            if self.fight.phase.combat_controls() { self.hands.let_go(); }
        }
        // The title is seen from outside, and every other page from where the player left the camera.
        let outside = |p: Page| matches!(p, Page::Title | Page::Front);
        self.cut |= outside(page) != outside(self.menu.page);
        if page != Page::Front {
            self.front = None;
        }
        self.menu.saved_drive = false;
        if !matches!(page, Page::Flying | Page::Paused) {
            self.opening = None;
        }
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

    /// A journey requested by the player takes precedence over the cold start.
    pub fn open_front(&mut self) {
        if self.demo.is_some() { return; }
        (self.fronted, self.menu.fronted) = (true, true);
        self.settings.going = false;
        if std::mem::take(&mut self.comes) { return; }
        self.return_drive = self.drive_save.has_saved;
        self.fly_to(Go::Dogfight, &DeviceInput::default());
        self.opening = Some(Opening::new(&self.flight.frame(self.land.as_ref()).player));
        self.fight.waits = true;
        self.shown.others.clear();
    }

    /// The fight begins from wherever the turn has brought him, head on, as every fight does.
    fn take_the_stick(&mut self) {
        let Some(mut open) = self.opening.take() else { return };
        // Who has fought is not sent back to a first lesson by the next thing that is chosen. It is in the menu.
        self.school.teacher.known.begun = true;
        self.unsaved = true;
        let jet = open.jet();
        let (conditions, knots) = (self.conditions, list::find("halo").expect("it is in the list").start.knots);
        self.fly_on(Flight::begin(self.settings.handling, jet.pos, jet.vel.unit(), knots * KT));
        self.conditions = conditions;
        self.fight.begin(&mut self.flight, self.land.as_ref());
        self.now = self.flight.frame(self.land.as_ref());
        self.fight.show(&mut self.now);
        (self.before, self.shown) = (self.now.clone(), self.now.clone());
        open.take();
        // The picture goes on from where it was.
        (self.opening, self.cut, self.fight.waits) = (Some(open), false, true);
    }

    /// A new TV player starts on the ramp. Keep the flight lesson available for later.
    pub fn open_base(&mut self) {
        (self.fronted, self.menu.fronted) = (true, true);
        self.walk_on_arrival = true;
        self.fly_to(Go::Drive, &DeviceInput::default());
    }

    /// Collapse the active drive and every suspended return to the same person.
    /// Only the outermost world is persisted, even during a game on a trip.
    fn keep_traveller(&mut self, seat: usize) {
        if seat == 1 { self.wallets.swap(0, 1); }
        if let Some(rally) = &mut self.rally && let Some(other) = rally.rival.take() && seat == 1 {
            *rally = other;
            self.settings.about = if rally.inside { View::Cockpit } else { View::Chase };
        }
        for wheels in [&mut self.wheels, &mut self.excursion, &mut self.kart_origin, &mut self.trip_origin, &mut self.parked_pass, &mut self.parked_drive].into_iter().flatten() {
            wheels.play_solo(seat);
        }
        if let Some(base) = self.trip_origin.as_ref().or(self.kart_origin.as_ref()).or(self.excursion.as_ref()).or(self.wheels.as_ref()) {
            self.drive_save = base.snapshot();
        }
        self.unsaved = true;
        self.cut = true;
    }

    fn return_world(&self) -> Option<&Wheels> {
        next_return(self.excursion.as_deref(), self.kart_origin.as_deref(), self.trip_origin.as_deref())
    }

    fn return_to_world(&mut self, raw: &DeviceInput) {
        if self.excursion.is_none() && self.kart_origin.is_none() && self.trip_origin.is_some() && self.on_pass {
            self.parked_pass = self.wheels.take();
            if let Some(w) = &mut self.parked_pass { w.rest(); }
            self.on_pass = false;
        }
        let Some(slot) = next_return(
            self.excursion.is_some().then_some(&mut self.excursion),
            self.kart_origin.is_some().then_some(&mut self.kart_origin),
            self.trip_origin.is_some().then_some(&mut self.trip_origin),
        ) else { return };
        let wheels = slot.take().unwrap();
        self.couch.handoff(&self.party);
        self.menu.return_to = self.return_world().map(Wheels::return_label);
        self.bound = None;
        self.settings.over = Some(Go::Drive);
        self.settings.going = false;
        self.unsaved = true;
        self.note = None;
        self.settled = 0.0;
        self.go(Page::Flying, raw);
        self.drive(*wheels);
    }

    /// Where the game opens: a short list of things to do, one press each, straight into play.
    fn front_door(&mut self, raw: &DeviceInput) {
        // Snapshot the last few metres too. A two-seat drive cannot be rebuilt
        // from the first driver's disk save without moving the second car.
        if self.trip_origin.is_none() && self.kart_origin.is_none() && let Some(w) = &mut self.wheels && w.is_open_world() {
            self.drive_save = w.snapshot();
            if !w.is_walking() && w.wingman().is_none() && w.winter.is_none() && w.pilot_seat().is_none() {
                w.rest();
                self.parked_drive = self.wheels.take();
            }
        }
        self.walk_on_arrival = false;
        self.trip_origin = None;
        self.kart_origin = None;
        self.excursion = None;
        self.menu.return_to = None;
        (self.daily, self.first_day, self.unsaved) = (false, false, true);
        self.inbox.turn_back();
        let mut all = vec![Next::Dogfight, Next::Drive, Next::Free];
        // On foot at the base, for two on one couch.
        #[cfg(not(target_arch = "wasm32"))]
        if self.far && self.glass.is_none() { all.push(Next::Explore); }
        all.extend([Next::Else, Next::Settings]);
        self.go(Page::Front, raw);
        self.front = Some(Front { line: "GUNS ONLY".into(), all, lit: 0, over: false });
        self.stand_by();
    }

    /// The step that is offered, if he is in the middle of the day: the way home is called that.
    fn next_step(&self) -> Option<Next> {
        let steps = self.inbox.steps();
        match steps.get(self.step_to_come()?)? {
            Step::Drive(to) if to.last().is_some_and(|p| p == "home") => Some(Next::Home),
            // By the jet, with the flight still to come, is where FLY is for.
            Step::Fly(_) => None,
            _ => Some(Next::On),
        }
    }
    fn step_to_come(&self) -> Option<usize> {
        let step = self.inbox.step?;
        let flown = self.inbox.is_flown() || self.is_led() && self.foot.is_none();
        Some(step + usize::from(flown && matches!(self.inbox.steps().get(step), Some(Step::Fly(_)))))
    }

    /// The live picture behind the front screen: the jet standing on the ramp.
    fn stand_by(&mut self) {
        (self.run, self.waiting, self.runway, self.bound, self.helo) = (None, None, None, None, None);
        // Nobody is fought while the door is up.
        self.fight.stand_down();
        self.craft = Craft::Raptor;
        self.nothing_beside();
        self.school.dismiss();
        self.note = None;
        self.begin = Begin::Ramp;
        // The usual day, and not that of the mission he comes from.
        self.conditions = self.settings.when.conditions(self.land.map());
        self.restart();
        self.cut = true;
    }

    /// Nothing moves behind the front page after a flight.
    pub(crate) fn stands_still(&self) -> bool {
        self.menu.page == Page::Front && self.front.as_ref().is_some_and(|f| f.over)
    }
    /// What is flown now leads to something: it is the day's flight, or the landing after the first one.
    fn is_led(&self) -> bool {
        self.fronted && (self.daily && self.foot.is_none() || self.first_day)
    }

    /// How a flight went that has no page of its own for that, once it is over.
    fn outcome(&self) -> Option<String> {
        if let Some(helo) = &self.helo {
            let (words, grade) = helo.result()?;
            return Some(grade.map_or(format!("{words}."), |g| format!("{words}: {g}.")));
        }
        if let Some(bush) = &self.bush {
            return (bush.stage == bush::Stage::Over).then(|| if bush.fallen.is_some() { "THE AEROPLANE IS BROKEN.".into() } else { "DOWN ON THE BAR, AND AWAY AGAIN.".into() });
        }
        if let Some(quad) = &self.quad {
            return quad.own.is_over().then(|| format!("ROUND IN {:.1} SECONDS.", quad.own.run.clock()));
        }
        if self.tow.as_ref().is_some_and(|t| t.stage == tow::Stage::Over) {
            return Some("IT IS IN LINE WITH THE OTHERS.".into());
        }
        if self.is_aside() || self.run.is_some() {
            return None;
        }
        let landing = self.flight.landing()?;
        (self.now.player.on_ground && self.now.player.vel.length() < 4.0).then(|| format!("DOWN, WITH {} OUT OF 100. {}.", landing.grade, landing.reason))
    }

    /// Once for each picture that is flown: whatever ends leads to the next thing.
    fn mind_the_end(&mut self, dt: f64, raw: &DeviceInput) {
        if !self.fronted || self.menu.page != Page::Flying {
            return;
        }
        if self.school.finished() && !std::mem::replace(&mut self.first_day, true) {
            self.go(Page::Front, raw);
            self.front = Some(Front { line: "THAT IS THE FIRST FLIGHT DONE.".into(), all: vec![Next::Dogfight, Next::Land, Next::Ramp, Next::Stay, Next::Else], lit: 0, over: true });
            return;
        }
        let over = self.is_led() && self.crashed().is_none() && self.outcome().is_some();
        self.settled = if over { self.settled + dt } else { 0.0 };
        if self.settled > SETTLES {
            self.flight_is_over(raw);
        }
    }

    fn flight_is_over(&mut self, raw: &DeviceInput) {
        self.settled = 0.0;
        let crashed = self.crashed().is_some();
        let fault = match &self.helo {
            Some(helo) => helo.fault(),
            None => self.flight.fault.map(|f| f.words()),
        };
        let line = if crashed { fault.map_or("THAT ONE ENDED ON THE GROUND.".into(), |f| format!("{f}.")) } else { self.outcome().unwrap_or_default() };
        let mut all = if self.first_day { vec![Next::Ramp, Next::Again] } else { vec![self.next_step().unwrap_or(Next::NextDay), Next::Again, Next::NextDay] };
        if self.excursion.is_some() { all = vec![Next::Return, Next::Again]; }
        all.dedup();
        if all[0] == Next::NextDay {
            all.truncate(2);
        }
        all.push(Next::Else);
        if self.daily {
            self.inbox.has_flown();
        }
        let first = self.first_day;
        self.unsaved = true;
        self.go(Page::Front, raw);
        self.first_day = first;
        self.front = Some(Front { line, all, lit: usize::from(crashed), over: true });
    }

    /// Out of whatever was opened from the front page, and there again.
    fn front_again(&mut self, raw: &DeviceInput) {
        let open = self.desk.is_some() || self.elsewhere.is_some() || self.card.is_some() || self.office.is_some();
        if self.menu.page == Page::Paused && self.front.is_some() && !open {
            self.menu.page = Page::Front;
            self.gate.close(raw);
        }
    }

    fn at_the_front(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let wide = self.wide();
        let mut p = self.reader.read(input);
        let Some(front) = &mut self.front else { return };
        let was = front.lit;
        if self.device == Device::Touch && p.choose {
            match front::touched(front, wide, self.glass, input) {
                Some(i) => front.lit = i,
                None => p.choose = false,
            }
        } else {
            front.lit = if p.up { was.saturating_sub(1) } else { (was + usize::from(p.down)).min(front.all.len() - 1) };
        }
        if p.choose {
            let next = front.all[front.lit];
            self.play(Cue::Choose);
            self.after_the_flight(next, raw);
        } else if front.lit != was {
            self.play(Cue::Move);
        }
    }

    /// What was chosen there, or under the results of a mission.
    fn after_the_flight(&mut self, next: Next, raw: &DeviceInput) {
        self.unsaved = true;
        if self.daily && self.foot.is_none() && !matches!(next, Next::Again | Next::Else) {
            self.inbox.has_flown();
        }
        match next {
            Next::Dogfight => self.fly_to(Go::Dogfight, raw),
            Next::Drive => self.fly_to(Go::Drive, raw),
            Next::Explore => {
                self.walk_on_arrival = true;
                self.fly_to(Go::Drive, raw);
            }
            Next::Return => self.return_to_world(raw),
            // Over the country that is here, so nothing is fetched for it.
            Next::Free => self.fly_to(if self.land.map().northern { Go::KnikArm } else { Go::About }, raw),
            Next::On | Next::Home => self.begin_at(self.step_to_come().unwrap_or(0), raw),
            Next::NextDay => self.end_the_day(raw),
            Next::Again => {
                self.restart();
                self.go(Page::Flying, raw);
            }
            Next::Else => {
                self.menu.page = Page::Paused;
                self.gate.close(raw);
                self.open_chooser();
            }
            Next::Settings => {
                self.menu.page = Page::Paused;
                self.gate.close(raw);
                // Nothing is being played, so there is no part for it.
                self.desk = Some(self.settings_page().keep([]));
                self.reader = Reader::default();
            }
            Next::Land => {
                self.fly_to(Go::Land, raw);
                self.first_day = true;
            }
            Next::Ramp => self.front_door(raw),
            Next::Stay => self.go(Page::Flying, raw),
        }
    }
    /// A step of the day from its beginning, whatever stands behind the page now.
    fn begin_at(&mut self, step: usize, raw: &DeviceInput) {
        self.daily = false;
        self.nothing_beside();
        self.go_to_step(step, raw);
    }

    /// What the menu says of the day. It can change while somebody is in it, and what is lit stays lit.
    /// Anybody at the wheel of the open world has the driver's page, on a television, a Mac or a page. Inside a game
    /// begun from the drive, its fourth line is the way out of the game.
    fn mind_the_wheel(&mut self) {
        self.menu.driving = self.wheels.as_deref().is_some_and(Wheels::is_open_world);
        self.menu.game = self.menu.driving && self.wheels.as_deref().is_some_and(Wheels::in_a_game);
    }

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
        // A day without steps is its mail and a flight.
        if self.inbox.steps().is_empty() {
            return self.straight_to_the_flight(raw);
        }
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
        let front = self.front.is_some();
        self.pause_from(raw);
        self.after_mail = if front { AfterMail::Front } else { AfterMail::Here };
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
        if self.fronted {
            return self.front_door(raw);
        }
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
                    AfterMail::Front => self.front_door(raw),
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
            Press::Close => {
                self.play(Cue::Back);
            }
            Press::Moved => self.play(Cue::Move),
            Press::Did(line) => {
                self.play(Cue::Choose);
                match (at.flies(line), line) {
                    (Some(Go::Day), _) if !self.inbox.days.is_empty() => self.on_with_the_day(raw),
                    (Some(go), _) => self.fly_to(go, raw),
                    (_, Line::Day) => self.turn_day(),
                    (_, Line::Karts) => self.karting = true,
                    (_, Line::Classic) => self.leaving = true,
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
        if let (Page::Front, Some(f)) = (self.menu.page, &self.front) {
            let lines = f.all.iter().zip(front::places(f, self.wide(), self.glass)).enumerate();
            return lines.map(|(i, (next, area))| Told { name: format!("{next:?}").to_lowercase(), says: f.line.clone(), area: self.glass.is_some().then_some(area), lit: i == f.lit, column: 0, rest: Vec::new() }).collect();
        }
        if self.menu.page != Page::Paused || self.card.is_some() {
            return Vec::new();
        }
        let (glass, wide) = (self.glass.as_ref(), self.wide());
        if let Some(office) = &self.office {
            let lines = office.told(&self.inbox, &Room { glass: self.glass, wide });
            return lines.into_iter().map(|(name, area)| Told { name, says: String::new(), area: Some(area), lit: false, column: 0, rest: Vec::new() }).collect();
        }
        if let Some(at) = &self.elsewhere {
            return at.told(glass, wide, self.school.learn(&self.now).learner, self.settings.when, &self.career);
        }
        if let Some(d) = &self.desk {
            return self.told_desk(d);
        }
        self.told_paused()
    }

    /// The lines of the pause page, open or behind the settings.
    fn told_paused(&self) -> Vec<Told> {
        let choices = self.menu.choices();
        let areas = self.glass.map(|g| g.lines(self.wide(), choices.len()));
        choices.iter().enumerate().map(|(i, c)| {
            let says = if *c == Choice::End { self.menu.return_to.unwrap_or_default() } else { "" };
            Told { name: format!("{c:?}").to_lowercase(), says: says.to_owned(), area: areas.as_ref().map(|a| a[i]), lit: i == self.menu.item, column: 0, rest: Vec::new() }
        }).collect()
    }

    /// How many times Back is pressed from settings to the pause page, when a line by name is there and not here.
    fn back_to(&self, name: &str) -> Option<usize> {
        let desk = self.desk.filter(|_| !self.told().iter().any(|t| t.name == name) && self.told_paused().iter().any(|t| t.name == name))?;
        Some(if desk.game || desk.more { 2 } else { 1 })
    }

    /// The lines of a page of settings, open or only in mind.
    fn told_desk(&self, d: &Desk) -> Vec<Told> {
        let (glass, wide) = (self.glass.as_ref(), self.wide());
        let rows = crate::desk::page(d, &self.settings, self.device, &|c| format!("{c:?}"));
        let areas = glass.map(|g| g.lines(wide, rows.len()));
        rows.iter().enumerate().map(|(i, (name, value))| {
            Told { name: name.to_lowercase(), says: value.clone(), area: areas.as_ref().map(|a| a[i]), lit: i == d.item, column: 0, rest: Vec::new() }
        }).collect()
    }

    /// The first page of settings, as choosing SETTINGS opens it.
    fn settings_page(&self) -> Desk {
        // What stood on the pause page for what is being played is here, behind IN THIS GAME.
        Desk { trips: self.menu.driving && self.wheels.as_ref().is_some_and(|w| w.is_open_world() && !w.is_walking()),
            item: 1, usual: (Into::Full, self.forward_width()), fight: self.can_choose_cockpit(), ..Default::default() }.keep(self.menu.kept())
    }

    /// The pages that are open and behind it, each reached from the one before by its line: the pause page, then the first
    /// page of settings, then its part for what is being played. For whoever finds a line by name: see [`App::way`].
    fn pages(&self) -> Vec<Vec<Told>> {
        let open = self.told();
        // Only the pause page and the first page of settings lead further by a line.
        let leads = |t: &Told| matches!(t.name.as_str(), "comfort" | "in this game" | "back to the settings");
        if self.menu.page != Page::Paused || self.card.is_some() || self.office.is_some() || self.elsewhere.is_some() || !open.iter().any(leads) {
            return vec![open];
        }
        let desk = match &self.desk { Some(d) => *d, None => self.settings_page() };
        let game = || self.told_desk(&Desk { game: false, ..desk }.into_game());
        // What Back opens out of the rest, or of the part for what is being played: the first page, with IN THIS GAME lit.
        let out_of = || {
            let at = Desk { game: false, more: false, ..desk }.rows(&self.settings.comfort, self.device).iter().position(|r| *r == Row::Game).unwrap_or(0);
            self.told_desk(&Desk { game: false, more: false, item: at, ..desk })
        };
        match &self.desk {
            // The pause page: then the first page of settings, then its part for what is being played.
            None => vec![open, self.told_desk(&Desk { game: false, more: false, ..desk })].into_iter().chain(desk.has_game().then(game)).collect(),
            // The first page of settings: then its part for what is being played.
            Some(d) if !d.game && !d.more => vec![open].into_iter().chain(d.has_game().then(game)).collect(),
            // The rest, or the part for what is being played: Back is the first page, and then the part again.
            Some(_) => vec![open, out_of()].into_iter().chain(desk.has_game().then(game)).collect(),
        }
    }

    /// The pages behind the one that is open, and where a line by name is among them: the page, and its place on it.
    fn line_named(&self, name: &str) -> (Vec<Vec<Told>>, usize, usize) {
        let pages = self.pages();
        let found = pages.iter().enumerate().find_map(|(p, lines)| lines.iter().position(|t| t.name == name).map(|to| (p, to)));
        let Some((page, to)) = found else { panic!("{name} is not on any page behind this one: {pages:?}") };
        (pages, page, to)
    }

    /// On each page on the way: the line to reach, which is the way into the next page or the one asked for. SETTINGS is the
    /// way in from the pause page, and IN THIS GAME from the first page of settings.
    fn asked<'a>(&self, name: &'a str, page: usize, p: usize) -> &'a str {
        if p == page {
            name
        } else if p == 0 && self.desk.is_none() {
            "comfort"
        } else {
            "in this game"
        }
    }

    /// The way to a line by name, from the page that is open, with the ring and the middle of a remote alone: down the
    /// page, into SETTINGS, down to IN THIS GAME, in, and down to the line. A line that is not there is a panic, as it was
    /// when every line was on the page. The old names still find their lines: SEATS and LEAVE are one line in settings now.
    pub fn way(&self, name: &str) -> Vec<Way> {
        let (name, turned) = match name {
            "seats" => ("players", None),
            "leave" => ("players", Some(Way::Right)),
            other => (other, None),
        };
        if let Some(backs) = self.back_to(name) {
            let lines = self.told_paused();
            let [to, from] = [lines.iter().position(|t| t.name == name), lines.iter().position(|t| t.lit)].map(Option::unwrap_or_default);
            let moves = std::iter::repeat_n(if to > from { Way::Down } else { Way::Up }, to.abs_diff(from));
            return std::iter::repeat_n(Way::Back, backs).chain(moves).chain([Way::Choose]).collect();
        }
        let (pages, page, _) = self.line_named(name);
        let mut way = Vec::new();
        for (p, lines) in pages.iter().take(page + 1).enumerate() {
            // Out of the rest, or of the part for what is being played, Back comes first, and moves nothing.
            if p == 0 && p < page && self.desk.is_some_and(|d| d.game || d.more) {
                way.push(Way::Back);
                continue;
            }
            let asked = self.asked(name, page, p);
            let to = lines.iter().position(|t| t.name == asked).unwrap_or_else(|| panic!("{asked} is not on the page: {lines:?}"));
            // From the line that is lit in the column of the one asked for, as on the list of things to fly, which has two.
            let column = lines[to].column;
            let from = lines.iter().position(|t| t.lit && t.column == column).unwrap_or(to);
            // A page of settings opens with a line lit, which is never below the line asked for.
            way.extend(std::iter::repeat_n(Way::Down, to.saturating_sub(from)));
            way.extend(std::iter::repeat_n(Way::Up, from.saturating_sub(to)));
            if p < page {
                way.push(Way::Choose);
            }
        }
        way.extend(turned);
        way.push(Way::Choose);
        way
    }

    /// Where a tap is beside the page, as a finger goes back: across and up from -1 to 1. Over the top of the card, on a phone
    /// held either way.
    pub const BESIDE: [f32; 2] = [0.0, 0.97];

    /// The same for a finger: where to tap, in order, one for every press of [`App::way`] that is a page's own. A line is tapped
    /// in its middle; the line of two players at its far end when the other player is to leave, as the loud end of the sound is;
    /// and beside the page, over its card, where the way says Back.
    pub fn taps(&self, name: &str) -> Vec<[f32; 2]> {
        let leaves = name == "leave";
        let name = if matches!(name, "seats" | "leave") { "players" } else { name };
        let wide = self.wide();
        let middle = |lines: &[Told], asked: &str, end: bool| {
            let line = lines.iter().find(|t| t.name == asked).and_then(|t| t.area).unwrap_or_else(|| panic!("{asked} is not on the page: {lines:?}"));
            let [l, t, r, b] = line;
            let across = if end { r - (r - l) * 0.17 } else { (l + r) * 0.5 };
            // As a finger says it: across and up from -1 to 1, as `Told::middle` gives them.
            [across * 2.0 / wide - 1.0, 1.0 - (t + b) / guns_render::overlay::HEIGHT]
        };
        if let Some(backs) = self.back_to(name) {
            return std::iter::repeat_n(Self::BESIDE, backs).chain([middle(&self.told_paused(), name, false)]).collect();
        }
        let way = self.way(name);
        let (pages, page, _) = self.line_named(name);
        let mut out = Vec::new();
        let mut at = 0;
        for step in way {
            match step {
                Way::Down | Way::Up | Way::Right => {}
                Way::Back => {
                    out.push(Self::BESIDE);
                    at += 1;
                }
                Way::Choose => {
                    let lines = &pages[at.min(page)];
                    if at < page {
                        // Into the next page: SETTINGS from the pause page, IN THIS GAME from the first page of settings.
                        let into = self.asked(name, page, at);
                        let into = if into == name { ["comfort", "in this game"].into_iter().find(|n| lines.iter().any(|t| t.name == *n)).unwrap_or(into) } else { into };
                        out.push(middle(lines, into, false));
                        at += 1;
                    } else {
                        out.push(middle(lines, name, leaves));
                    }
                }
            }
        }
        out
    }

    /// What stood on the pause page for what is being played and stands in settings now, by the names tests and tools know
    /// them by: see [`Menu::kept`].
    pub fn menu_kept(&self) -> Vec<String> {
        self.menu.kept().iter().map(|c| format!("{c:?}").to_lowercase()).collect()
    }

    /// The pause page as it was, with everything that stood on it, by the same names: see [`Menu::before`]. Nothing is drawn
    /// from it. A test goes through every activity with it.
    pub fn menu_before(&self) -> Vec<String> {
        self.menu.before().iter().map(|c| format!("{c:?}").to_lowercase()).collect()
    }

    /// Fly something else, from its beginning.
    pub fn fly_to(&mut self, what: Go, raw: &DeviceInput) {
        // Nothing waits for the first press any more, and the words that ask for it go with the opening.
        (self.opening, self.fight.waits) = (None, false);
        self.invitation = None;
        if what != Go::Drive { self.walk_on_arrival = false; }
        if what.map() != self.land.map() && !matches!(what, Go::SpaceCoop | Go::GoldRun | Go::Lunar | Go::Mars | Go::Venus | Go::Astronaut) {
            self.trip_origin = None;
            self.kart_origin = None;
            self.excursion = None;
            self.menu.return_to = None;
        }
        // The hangar and open space are in no country, so there is nothing to fetch and nowhere to be bound for.
        #[cfg(not(target_arch = "wasm32"))]
        if what == Go::Hangar {
            (self.daily, self.first_day) = (false, false);
            self.go(Page::Flying, raw);
            return self.start_shootout();
        }
        if what == Go::Dogfight {
            // Wherever he is: nothing is fetched, and it is going at once.
            self.inbox.turn_back();
            (self.daily, self.first_day) = (false, false);
            self.is_flown(what);
            self.go(Page::Flying, raw);
            return self.start_a_fight();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(what, Go::Space | Go::SpaceCoop | Go::SpaceMatch | Go::MineLink | Go::GoldRun | Go::Lunar | Go::Mars | Go::Venus | Go::Astronaut) {
            (self.daily, self.first_day) = (false, false);
            self.fight.stand_down();
            self.go(Page::Flying, raw);
            return match what {
                Go::Lunar | Go::Mars | Go::Venus | Go::Astronaut => {
                    (self.run,self.waiting,self.runway,self.tower)=(None,None,None,None);
                    self.school.dismiss();
                    self.nothing_beside();
                    let moon=Box::new(crate::lunar::Trip::new(self.couch.people(),what));
                    self.now=moon.frame();
                    self.moon=Some(moon);
                    self.first_moment();
                }
                Go::MineLink => self.start_link(),
                Go::SpaceCoop => self.start_space_coop(),
                Go::GoldRun => self.start_local_pods(Space::gold_run(1)),
                Go::SpaceMatch => self.start_space_deathmatch(),
                _ => self.start_space(),
            };
        }
        self.inbox.turn_back();
        (self.daily, self.first_day) = (false, false);
        self.settings.going = what.map() != self.land.map();
        self.bound = Some(what);
        // The aircraft can take time to arrive. Leave the old frequency at selection.
        self.tower = None;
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

    /// The page of settings: what is used, and the rest behind more.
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
        let rows = desk.rows(comfort, self.device);
        let mut p = self.reader.read(input);
        // A finger on the ends of the sound's line makes it quieter or louder, as in the menu.
        let mut way = 0;
        if Device::from_u32(input.device) == Device::Touch && p.choose {
            match self.glass.and_then(|g| g.line_at(wide, rows.len(), input)) {
                Some(row) => {
                    desk.item = row;
                    if (matches!(rows[row], Row::Sound | Row::Hud) || desk.kept_at(row) == Some(Choice::Players)) && let Some(g) = &self.glass {
                        way = g.volume(&g.lines(wide, rows.len())[row], wide, input);
                        p.choose = way == 0;
                    }
                }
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
        // Out of the part for what is being played, back to the first page with IN THIS GAME lit; out of the rest of it, to
        // the first page with MORE lit; and out of that, to the menu.
        if p.back {
            self.desk = if desk.game {
                let at = Desk { more: false, game: false, ..desk }.rows(comfort, self.device).iter().position(|r| *r == Row::Game).unwrap_or(0);
                Some(Desk { game: false, more: false, item: at, ..desk })
            } else {
                desk.more.then_some(desk.shut())
            };
            return;
        }
        self.desk = Some(desk);
        let row = rows[desk.item];
        // A line of that part is a line of the pause page.
        if let Some(choice) = desk.kept_at(desk.item) {
            // The one about two players: left and right, or on glass the ends of the line, say whether a press changes
            // seats or the other player leaves. On glass the tap at an end does it at once.
            if choice == Choice::Players && (p.left || p.right || way != 0) {
                desk.players = !(p.right || way > 0);
                self.desk = Some(desk);
                if p.choose && way != 0 {
                    self.play(Cue::Choose);
                    self.choose(choice, raw);
                } else {
                    self.play(Cue::Move);
                }
                return;
            }
            // Nothing is chosen until the middle is pressed.
            if !p.choose {
                return;
            }
            self.play(Cue::Choose);
            self.choose(choice, raw);
            return;
        }
        // The view's width, the pod look speed and the sound's loudness are turned: left and right, or the ends of a line.
        let turned = matches!(row, Row::View | Row::Sound | Row::PodLook | Row::Hud) && (p.left || p.right || way != 0);
        if !(p.choose || turned) {
            return;
        }
        let over = p.right || way > 0;
        self.unsaved = true;
        match row {
            Row::Done => self.desk = None,
            Row::Back => self.desk = Some(desk.shut()),
            Row::More => self.desk = Some(desk.open()),
            Row::Game => self.desk = Some(desk.into_game()),
            Row::Credits => {
                self.desk = None;
                self.turn_card(Card::Credits);
            }
            Row::Trips => {
                self.desk = None;
                if let Some(w) = &mut self.wheels { w.all_trips(self.land.as_ref()); }
                self.go(Page::Flying, raw);
            }
            Row::Kept => {}
            Row::View if turned && self.settings.view == View::Cockpit => {
                let width = wider(self.settings.width.unwrap_or(desk.usual.1), if over { 1 } else { -1 }, p.choose);
                self.settings.width = (width != desk.usual.1).then_some(width);
            }
            Row::View if turned => {}
            Row::View => self.next_view(),
            Row::Hud if turned => self.settings.turn_hud(over),
            Row::Hud => self.settings.hud = crate::settings::HUD_NORMAL,
            Row::Sound if turned => self.turn_volume(over),
            Row::Sound => {
                // Turned right down and then switched on again, it has to be heard.
                self.settings.sound = self.settings.gain() == 0.0;
                self.settings.volume = self.settings.volume.max(1);
            }
            // Marks, advice and lessons. Nothing here is how anything flies.
            Row::Coach => self.settings.help = !self.settings.help,
            Row::Easy => self.settings.easy = !self.settings.easy,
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
                self.flight.body.enable(self.settings.sight);
            }
            Row::Look => self.settings.look = Some(self.settings.look.unwrap_or(desk.usual.0).next()),
            Row::PodLook if turned => {
                self.settings.pod_look = if over {
                    (self.settings.pod_look + 1).min(5)
                } else {
                    self.settings.pod_look.saturating_sub(1).max(1)
                };
            }
            Row::PodLook => {
                self.settings.pod_look = if self.settings.pod_look >= 5 { 1 } else { self.settings.pod_look + 1 };
            }
            Row::PullUp => self.settings.pull_up = if self.settings.pull_up == PullUp::Late { PullUp::Off } else { PullUp::Late },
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
        if let Some(rally) = &mut self.rally { rally.rest(); }
        if let Some(wheels) = &mut self.wheels { wheels.rest(); }
        self.trigger = GunButton::default();
        self.check_ahead = None;
        self.mind_the_wheel();
        self.menu.first = self.school.first();
        self.menu.fight = self.fight.phase.is_on();
        self.menu.reference = self.reference().map(|(name, _)| name);
        self.menu.practice = self.fight.phase == Phase::Free && self.flies_own_mode()
            && self.now.player.kind == guns_core::JetKind::F22;
        self.menu.album = !self.land.map().northern && !self.career.album.is_empty();
        // What other hands have a button for.
        self.menu.home = self.device == Device::Remote && self.may_go_home();
        // And that a controller may have a stick to click for, or may not.
        let few = matches!(self.device, Device::Remote | Device::Pad);
        let ground = self.wheels.is_some() || self.foot.is_some();
        self.menu.radio = !self.in_resort() && few && self.by_a_radio() && self.radio.is_here();
        self.menu.views = self.glass.is_some() || (few && self.pair.is_some()) || (self.device == Device::Remote && ground && !self.in_resort());
        if let Some(wheels) = &self.wheels && wheels.is_open_world() && self.trip_origin.is_none() && self.kart_origin.is_none() {
            self.drive_save = wheels.snapshot();
            self.unsaved = true;
        }
        self.menu.saved_drive = self.return_drive && self.fight.phase.has_him();
        self.menu.pause();
        self.reader = Reader::default();
    }

    /// The app is leaving the screen.
    pub fn suspend(&mut self) {
        if self.guards_local_controls() {
            self.couch.wait_for_neutral();
        }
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
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(shootout) = &mut self.shootout {
            shootout.begin();
            return self.cut = true;
        }
        if self.fight.phase.combat_view() {
            // The dogfight from its beginning, wherever the player is.
            return self.start_a_fight();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(trip)=&self.moon {return self.fly_to(trip.destination(),&DeviceInput::default())}
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(space) = &mut self.space {
            if self.link.is_some() { return self.start_link(); }
            space.begin();
            return self.cut = true;
        }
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
        if let Some(mut race) = self.race.take() {
            race.again(self.land.as_ref());
            return self.fly_race(*race);
        }
        if self.air_fire.is_some() {
            return self.fly_hillfire(self.settings.easy);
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
        if let Some(rally) = self.rally.take() {
            let (best, tape) = (self.career.quickest(Go::Rally), self.career.run_of(Go::Rally));
            return self.go_rallying(rally.again(best, tape, self.land.as_ref()));
        }
        if self.daily && self.foot.is_some() && self.begin_step() {
            return;
        }
        if let Some(foot) = self.foot.take() {
            return self.go_on_foot(foot.again(self.land.as_ref()));
        }
        if let Some(wheels) = self.wheels.take() {
            if wheels.is_open_world() {
                self.couch.handoff(&self.party);
            }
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
        if let Some(go @ (Go::Eagle | Go::Viper)) = self.flown && self.begin == Begin::Overhead && let Some(strip) = runway {
            // Legacy handling selects the F-22. Keep the Eagle independent of that saved preference.
            self.fly_on(if go == Go::Eagle {
                Flight::eagle_initial(&strip)
            } else {
                Flight::viper_initial(self.settings.handling, &strip)
            });
            self.note = None;
            return;
        }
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
        self.conditions = self.settings.when.conditions(self.land.map());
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

    /// Survey once while the GPU finishes the loading pictures. If roads
    /// arrive later, entering the event retries against the new terrain.
    pub fn prepare_hatcher(&mut self) {
        if self.hatcher.is_none() && *self.land.map() == maps::ALASKA && self.land.built().is_some() {
            self.hatcher = Rally::survey(self.land.as_ref());
        }
    }

    /// The rally as it was before its stage became a place in Free Drive: started for its own sake, with its lights and its page
    /// at the end. No menu leads here now, and nothing in play calls it: its code stays until it is taken out, and this is the
    /// door that its own tests and pictures go in by.
    pub fn start_old_rally(&mut self, raw: &DeviceInput) {
        (self.run, self.waiting, self.runway) = (None, None, None);
        self.school.dismiss();
        self.settings.view = View::Chase;
        self.go(Page::Flying, raw);
        self.prepare_hatcher();
        if let Some(stage) = &self.hatcher {
            let rally = Rally::on_stage(Arc::clone(stage), self.land.as_ref());
            let (best, tape) = (self.career.quickest(Go::Rally), self.career.run_of(Go::Rally));
            self.go_rallying(if self.couch.has(1) { rally.paired(self.land.as_ref()) } else { rally.against(best, tape, self.land.as_ref()) });
        }
    }

    /// Drive the stage.
    pub fn go_rallying(&mut self, rally: Rally) {
        self.now = rally.frame();
        self.helo = None;
        self.nothing_beside();
        self.rally = Some(Box::new(rally));
        self.first_moment();
    }
    pub fn rally(&self) -> Option<&Rally> {
        self.rally.as_deref()
    }

    /// Drive something about on the ground.
    pub fn drive(&mut self, mut wheels: Wheels) {
        // Wherever it begins, and on whichever map, what is known at the wheel is known.
        wheels.lessons = wheels::lessons::Lessons::saved(wheels.lessons.done | self.drive_save.lessons);
        wheels.second_knows |= self.drive_save.second_lessons;
        wheels.explore.raid_unlocked = self.career.raid_best.is_some();
        wheels.explore.raid_part_best = self.career.raid_part_best;
        let second = wheels.second_knows;
        if let Some(c) = wheels.companion_mut() { c.lessons = wheels::lessons::Lessons::saved(c.lessons.done | second); }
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
        self.conditions = self.settings.when.conditions(self.land.map());
    }
    pub fn towing(&self) -> Option<&Tow> {
        self.tow.as_deref()
    }
    /// Advance a scripted drive between pictures.
    #[cfg(not(target_arch="wasm32"))]
    pub fn driving_mut(&mut self) -> Option<&mut Wheels> { self.wheels.as_deref_mut() }
    pub fn driving(&self) -> Option<&Wheels> {
        self.wheels.as_deref()
    }
    /// The small aeroplane, which is beside the jet in the game too. It begins in the seat, unless there is no cockpit to sit
    /// in yet.
    pub fn fly_bush(&mut self, mut bush: Bush) {
        bush.inside &= self.outside.is_none();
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
        self.fly_bush(Bush::new(which, self.land.as_ref()));
    }
    /// Whether the small aeroplane is seen from the seat or from outside.
    pub fn bar_inside(&self) -> Option<bool> {
        self.bush.as_deref().map(Bush::inside)
    }
    /// How high its wheels are.
    pub fn bar_height(&self) -> f64 {
        self.bush.as_ref().map_or(0.0, |b| b.wheels_up(self.land.as_ref()))
    }
    pub fn bushed(&self) -> Option<&Bush> {
        self.bush.as_deref()
    }
    /// Begin an air race over Alaskan water.
    pub fn fly_race(&mut self, race: AirRace) {
        self.craft = Craft::Cub;
        self.now = race.frame();
        self.helo = None;
        self.nothing_beside();
        self.race = Some(Box::new(race));
        self.first_moment();
        self.conditions = self.settings.when.conditions(self.land.map());
    }
    pub fn race(&self) -> Option<&AirRace> {
        self.race.as_deref()
    }
    pub fn race_mut(&mut self) -> Option<&mut AirRace> {
        self.race.as_deref_mut()
    }
    /// Launch a 1-4 player split-screen air race directly (for split-screen tests and pictures).
    pub fn start_race_panes(&mut self, pictures: usize) {
        let mut race = AirRace::new(self.land.as_ref(), self.career.quickest(Go::AirRace), self.race_ghost.clone());
        race.set_panes(pictures, self.land.as_ref());
        self.fly_race(race);
    }
    /// Begin fighting the summer Alaskan hillside fire from the air (helicopter + bucket and scooping aeroplane).
    pub fn fly_hillfire(&mut self, easy: bool) {
        use crate::blaze::{Blaze, Site, air::{AirFire, CRAFT_HELO}, hillside};
        let tuning = if easy { hillside::easy_tuning() } else { guns_render::guns_life::fire::Tuning::default() };
        let water_land = Watered { land: self.land.as_ref(), country: self.country.as_deref() };
        let blaze = Blaze::begin_with_country(Site::Hillside, 7, &water_land, self.country.as_deref(), hillside::air(), tuning);
        let mut air = AirFire::new(&water_land, easy, self.air_fire_drop_known);
        air.meet(std::array::from_fn(|i| i == 0 || self.couch.has(i)));
        let first = air.panes().first().copied().unwrap_or(CRAFT_HELO);
        self.craft = Craft::Heron;
        self.now = air.frame(first);
        self.helo = None;
        self.nothing_beside();
        self.blaze = Some(Box::new(blaze));
        self.air_fire = Some(Box::new(air));
        self.first_moment();
        self.conditions = Conditions::north(self.land.map(), AUGUST_14, 15.5, weather_over(self.land.map()));
    }
    pub fn air_fire(&self) -> Option<&crate::blaze::air::AirFire> {
        self.air_fire.as_deref()
    }
    pub fn air_fire_mut(&mut self) -> Option<&mut crate::blaze::air::AirFire> {
        self.air_fire.as_deref_mut()
    }
    /// Launch 1- or 2-player hillside fire directly (for split-screen tests and `guns hillfire`).
    pub fn start_hillfire_panes(&mut self, panes: usize, easy: bool) {
        self.fly_hillfire(easy);
        if let Some(air) = &mut self.air_fire {
            air.set_panes(panes);
        }
    }
    /// Match the thaw-slide camera survey without consulting a player's saved trip.
    pub fn start_pass(&mut self, raw: &DeviceInput) -> Result<(), String> {
        use crate::course::{Course, find};
        use crate::wheels::{Which, highway::snap_to_road};
        self.fly_to(Go::Drive, raw);
        let land = self.land.as_ref();
        let plan = find("hatcher-pass").ok_or("missing Hatcher Pass")?;
        let line = Course::lay(&plan,land)?.line;
        let (p,h) = line.at(line.length()*0.85);
        let (at,heading,_) = snap_to_road(p,h,land).ok_or("missing pass road")?;
        let mut w = Wheels::free_drive(land,None);
        for _ in 0..2 { w.change(land); }
        w.stand(at,heading,land);
        if w.which != Which::Rally || w.car.pos.y < 500. { return Err("wrong car or altitude".into()); }
        w.sky.hour = 14.;
        w.sky.phase = 3.35;
        log::info!("Hatcher Pass trial elevation={:.0}m",w.car.pos.y);
        self.drive(w);
        Ok(())
    }

    /// Same road, daylight and tree cover as the offscreen forest benchmark.
    pub fn start_woods(&mut self, raw: &DeviceInput) {
        self.start_road_trial(raw,crate::wheels::highway::SPINE[14].0);
    }

    /// Start at the same downtown intersection as the daylight town picture.
    pub fn start_city(&mut self, raw: &DeviceInput) {
        self.start_road_trial(raw,crate::wheels::highway::SPINE[0].0);
    }

    fn start_road_trial(&mut self, raw: &DeviceInput, p: [f64;2]) {
        use crate::wheels::highway::{milepost, snap_to_road};
        self.fly_to(Go::Drive, raw);
        let land = self.land.as_ref();
        if let Some((at,heading,_)) = snap_to_road(p,milepost(p).heading,land) {
            let mut w = Wheels::free_drive(land,None);
            w.stand(at,heading,land);
            w.sky.phase = 0.15;
            w.sky.hour = 14.;
            self.drive(w);
        }
    }

    /// Launch a 1-2 player split-screen Free Drive directly (for split-screen tests and pictures).
    pub fn start_drive_panes(&mut self, pictures: usize) {
        let saved = self.drive_save.has_saved.then_some(&self.drive_save);
        let mut w = Wheels::free_drive(self.land.as_ref(), saved);
        if pictures >= 2 {
            w.add_second_player(self.land.as_ref());
        }
        self.drive(w);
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
        // Another flight: nobody is fought in it until somebody asks.
        self.fight = Fight::new(&self.career);
        self.opening = None;
        self.trigger = GunButton::default();
        (self.slowing, self.gun_heard, self.word) = (false, [0; 2], None);
        self.flight = flight;
        if self.demo.is_none() {
            if self.flight.circuit_cues.is_none() { self.flight.fill(self.settings.handling.frame().fuel_lb); }
            self.flight.body.enable(self.settings.sight);
        }
        (self.told_fuel, self.low_for, self.came_home) = (0, 0.0, false);
        self.helo = None;
        self.nothing_beside();
        self.now = self.flight.frame(self.land.as_ref());
        self.school.join(&mut self.now, self.land.as_ref());
        self.first_moment();
    }

    /// The first moment of a flight is in `now`.
    fn first_moment(&mut self) {
        self.advice_time = hud::Advice::default();
        // Whoever was in the tower spoke to the last flight.
        self.tower = None;
        if self.outside == Some(true) {
            (self.settings.view, self.outside) = (View::Cockpit, None);
        }
        self.stand_among();
        self.menu.helicopter = self.helo.is_some();
        self.menu.backs = self.is_shared();
        self.menu.crew = self.pair.is_some() || self.helo.as_ref().is_some_and(|h| h.crew.is_some());
        // A mission has its own.
        if self.run.is_none() && self.pair.is_none() {
            self.conditions = match self.helo.as_ref().and_then(|h| h.scene.as_ref()) {
                Some(scene) => scene.conditions(self.land.map()),
                None if self.flown == Some(Go::Turnagain) => Conditions::march(self.land.map(), 13.0, weather_over(self.land.map())),
                None => self.settings.when.conditions(self.land.map()),
            };
        }
        self.thump = 0.0;
        self.ring = None;
        self.flags.forget();
        self.diagram.refresh();
        (self.padlock, self.remote_play_held, self.check_ahead) = (false, None, None);
        self.before = self.now.clone();
        self.shown = self.now.clone();
        self.hands = Hands::holding(self.now.player.throttle, true, self.settings.easy);
        (self.chase, self.gaze) = (Chase::default(), Gaze::default());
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

    /// From the seat or from outside. The small aeroplane has a view of its own: every go begins in the seat.
    fn view(&self) -> View {
        match (&self.bush, &self.race) {
            (Some(bush), _) if bush.inside() => View::Cockpit,
            (Some(_), _) => View::Chase,
            (_, Some(race)) if race.first().inside => View::Cockpit,
            (_, Some(_)) => View::Chase,
            (None, None) => self.settings.view,
        }
    }

    fn can_choose_cockpit(&self) -> bool {
        self.fight.phase.combat_view() && self.now.player.kind == JetKind::F22
    }

    fn pilot_view(&mut self, cockpit: bool) {
        self.settings.view = View::Cockpit;
        self.settings.fight_cockpit = cockpit;
        let width = self.forward_width();
        if let Some(desk) = &mut self.desk { desk.usual.1 = width; }
        self.outside = None;
        self.unsaved = true;
        self.cut = true;
    }

    /// The menu visits all three views. The chase button still works in
    /// two presses from either pilot view, even in the middle of a pass.
    fn next_view(&mut self) {
        match self.settings.view {
            View::Cockpit if self.can_choose_cockpit() && !self.settings.fight_cockpit => self.pilot_view(true),
            View::Chase if self.can_choose_cockpit() => self.pilot_view(false),
            _ => self.change_view(),
        }
    }

    fn change_view(&mut self) {
        if let Some(helo) = &mut self.helo && self.now.player.kind == JetKind::Gunship && self.settings.view == View::Cockpit {
            helo.front = !helo.front;
            if helo.front {
                self.cut = true;
                return;
            }
        }
        if let Some(bush) = &mut self.bush {
            bush.turn_view();
            self.unsaved = true;
            self.cut = true;
            return;
        }
        if let Some(race) = &mut self.race {
            race.turn_view(self.chooser);
            self.cut = true;
            return;
        }
        if let Some(air) = &mut self.air_fire {
            air.change_view(self.chooser);
            self.cut = true;
            return;
        }
        let grounded = self.rally.is_some() || self.tow.is_some() || self.quad.is_some() || self.foot.is_some() || self.wheels.is_some();
        let view = if grounded { &mut self.settings.about } else { &mut self.settings.view };
        *view = if *view == View::Cockpit { View::Chase } else { View::Cockpit };
        if !grounded {
            self.outside = None;
        }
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
            // Everybody has their own, and here there are still three of them: the aircraft can be flown for them.
            let help = &mut crew.hands[self.chooser].help;
            *help = helo_hands::again(*help);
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
        if self.flight.circuit_cues.is_none() { self.flight.jet.fly_by(law); }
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
            None if let Some(rally) = &self.rally => rally.rumble(),
            None if let Some(foot) = &self.foot => if foot.drives { foot.truck.rumble() } else { [0.0; 2] },
            None if let Some(wheels) = &self.wheels => wheels.rumble(),
            None if let Some(bush) = &self.bush => [bush.rough() as f32 * 0.8, bush.rough() as f32],
            None if let Some(race) = &self.race => race.rumble(0),
            None if let Some(air) = &self.air_fire => air.rumble(0),
            None if self.is_shared() => self.back.as_ref().and_then(|b| b.bump).map_or([0.0; 2], |t| [(1.0 - 2.0 * t).max(0.0) as f32; 2]),
            None if self.thump > 0.0 => [self.thump.min(1.0) as f32; 2],
            None => {
                let everyone = self.run.as_ref().map_or(0.0, |r| r.rumble());
                // The gun shakes the airframe while it is firing.
                let gun = if self.fight.firing { 0.18 } else { 0.0 };
                // The trainer's wing says by itself how near it is to its limit.
                let wing = if jet.kind == JetKind::Swift { 0.5 * jet.dials.shake } else { shake * math::ramp(jet.g.abs(), 3.0, 8.0) as f32 };
                [(0.12 * jet.burner).max(0.8 * everyone).max(0.4 * wing).max(gun), wing.max(0.3 * everyone).max(gun)]
            }
        };
        let crew = self.helo.as_ref().and_then(|h| Some((h.crew.as_ref()?, &h.flight))).filter(|_| flying && self.crashed().is_none());
        let others = std::array::from_fn(|i| crew.map_or([0.0; 2], |(c, flight)| c.rumble(i + 1, flight)));
        let others = if self.is_shared() { [rumble; PLACES - 1] } else { others };
        let rumble = crew.map_or(rumble, |(c, flight)| std::array::from_fn(|k| rumble[k].max(c.rumble(0, flight)[k])));
        let pair = self.pair.as_ref().filter(|_| flying);
        let rumble = pair.map_or(rumble, |p| p.rumble(0));
        let others = pair.map_or(others, |p| std::array::from_fn(|i| p.rumble(i + 1)));
        let others = self.race.as_ref().filter(|_| flying).map_or(others, |r| std::array::from_fn(|i| r.rumble(i + 1)));
        let others = self.air_fire.as_ref().filter(|_| flying).map_or(others, |a| std::array::from_fn(|i| a.rumble(i + 1)));
        let mut others = others;
        if flying && let Some(other) = self.rally.as_ref().and_then(|r| r.rival.as_ref()) {
            others[0] = other.rumble();
        }
        let others = self.wheels.as_ref().filter(|_| flying).map_or(others, |w| {
            let mut o = others;
            o[0] = w.rumble_for(1);
            o
        });
        Feedback { system_back: matches!(self.menu.page, Page::Title | Page::Front), keep_awake: busy, timing: self.settings.timing, quiet: self.menu.page == Page::Paused, rumble, others }
    }

    /// Settings to keep, once after each change.
    pub fn unsaved(&mut self) -> Option<String> {
        if let Some(wheels) = &self.wheels && wheels.is_open_world() && self.unsaved && self.trip_origin.is_none() && self.kart_origin.is_none() {
            self.drive_save = wheels.snapshot();
        }
        std::mem::take(&mut self.unsaved).then(|| Settings { view: if self.outside.is_some() { View::Cockpit } else { self.settings.view }, ..self.settings }.write() + &self.radio.write() + &self.inbox.write() + &self.career.write() + &self.school.teacher.known.write() + &self.drive_save.write() + &format!("\nmine-bank {}\n", self.mine_bank) + &self.mine_log.line() + &wheels::winter::Wallet::save(self.wallets))
    }

    fn camera(&self) -> (Camera, Seat) {
        if let Some(open) = self.opening.as_ref().filter(|o| o.swings()) {
            return (open.camera(&self.shown.player, self.camera_from(self.view()).0), Seat::Outside);
        }
        if let Some(out) = &self.fight.out && out.age > 0.0 {
            return (out.camera(&self.shown.player), Seat::Outside);
        }
        let (camera, seat) = match self.menu.page {
            Page::Title => showing(&self.shown.player, self.seconds),
            Page::Front if self.foot.is_none() && !self.stands_still() => showing(&self.shown.player, self.seconds),
            _ => match self.viewed() {
                // A photograph is the shape of a photograph.
                Some((eye, snap)) => return (as_wide(snap.camera(eye), self.shape), Seat::Outside),
                None => match self.run.as_ref().filter(|r| r.is_watching()) {
                    Some(run) => (run.camera(&self.shown.player, self.camera_from(View::Chase).0), Seat::Outside),
                    None => {
                        // A run that is over is looked at from outside, wherever the player sits.
                        let (camera, seat) = self.camera_from(if self.fight.is_over() { View::Chase } else { self.view() });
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
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(shootout) = &self.shootout {
            return (shootout.first_eye(), Seat::Cockpit);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(moon) = &self.moon {return (moon.camera(0,1.),Seat::Outside);}
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(space) = &self.space {
            return (space.eye(), Seat::Cockpit);
        }
        if let Some(bush) = &self.bush {
            let at = self.shown.player.pos;
            let inside = view == View::Cockpit;
            return (bush.camera(&self.shown.player, inside, self.land.height(at.x, at.z)), if inside { Seat::Cockpit } else { Seat::Outside });
        }
        if let Some(race) = &self.race {
            let inside = race.first().inside;
            return (race.camera(0, self.land.as_ref()), if inside { Seat::Cockpit } else { Seat::Outside });
        }
        if let Some(air) = &self.air_fire {
            let first = air.panes().first().copied().unwrap_or(crate::blaze::air::CRAFT_HELO);
            return air.camera(first, self.land.as_ref());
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
        if let Some(rally) = &self.rally {
            return (rally.camera(self.land.as_ref()), Seat::Outside);
        }
        if let Some(foot) = &self.foot {
            return (foot.camera(self.land.as_ref()), Seat::Outside);
        }
        if let Some(flock) = self.blaze.as_deref().and_then(|b| b.drones.as_ref()).filter(|f| f.flying) {
            return (flock.camera(), Seat::Outside);
        }
        if let Some(wheels) = &self.wheels {
            return (wheels.camera(self.land.as_ref()), Seat::Outside);
        }
        if let Some(nordo) = &self.nordo {
            return (nordo.camera(&self.shown), Seat::Outside);
        }
        match (&self.helo, view) {
            (Some(helo), _) if helo.flight.crashed.is_some() =>
                helo_view::beside(&self.shown.player, Default::default(), &|at| helo.floor(self.land.as_ref(), at)),
            // Nothing outside the aircraft can see what this pilot sees.
            (Some(helo), _) if matches!(helo.scene, Some(Scene::Lift(_))) => helo_view::leaning(&self.shown.player, helo.hands.look),
            (Some(HeloPlay { crew: Some(crew), .. }), _) if crew.door => crew.camera(&self.shown.player),
            (Some(helo), View::Cockpit) if matches!(helo.scene, Some(Scene::Snow(_))) => helo_view::leaning(&self.shown.player, helo.hands.look),
            (Some(helo), View::Chase) if matches!(helo.scene, Some(Scene::Snow(_))) => helo_view::beside(&self.shown.player, helo.hands.look, &|at| helo.floor(self.land.as_ref(), at)),
            (Some(helo), _) if helo.crew.is_some() || view == View::Chase => {
                (helo.chase.camera(&self.shown.player, helo.hands.look, &|at| helo.floor(self.land.as_ref(), at)), Seat::Outside)
            }
            (Some(helo), _) if helo.front => {
                let (mut cam, seat) = helo_view::tandem(&self.shown.player, helo.hands.look, true);
                if let Some(raid) = helo.raid.as_ref().filter(|r| r.engaged) {
                    let (sp, sr) = raid.camera_shake();
                    cam.att = cam.att * guns_core::Quat::from_heading_pitch_bank(0.0, sp, sr);
                    if raid.intent.zoom { cam.fov_y = deg(26.0); }
                }
                (cam, seat)
            }
            (Some(helo), _) => {
                let (mut cam, seat) = helo_view::cockpit(&self.shown.player, helo.hands.look);
                if let Some(raid) = helo.raid.as_ref().filter(|r| r.engaged) {
                    let (sp, sr) = raid.camera_shake();
                    cam.att = cam.att * guns_core::Quat::from_heading_pitch_bank(0.0, sp, sr);
                    if raid.intent.zoom { cam.fov_y = deg(26.0); }
                }
                (cam, seat)
            }
            (None, _) if let Some(pair) = &self.pair => pair.camera(pair.panes()[0], self.shape),
            (None, _) => {
                let (look, eyes, _) = self.pilot_eyes(view);
                let (mut camera, seat) = camera(view, &self.shown.player, &self.chase, look, &eyes);
                if view == View::Cockpit && let Some(field) = self.gaze.field() {
                    camera.fov_y = field;
                }
                (camera, seat)
            }
        }
    }

    fn pilot_eyes(&self, view: View) -> (Look, Eyes, bool) {
        let checking = self.check_ahead.is_some();
        let tracked = if view == View::Cockpit && self.demo.is_none() && !checking {
            self.head_pose.view(self.hands.look, self.padlock)
        } else { None };
        let mut look = if checking { Look::default() } else { tracked.unwrap_or(self.hands.look) };
        let gaze = if tracked.is_some() { Look::default() } else { self.gaze.look() };
        let wide = self.usual_eyes().1;
        // The camera lesson follows its subject and draws scoring
        // marks at the edge of the wide field, as does padlock.
        let watching = self.padlocked() || self.run.as_ref().is_some_and(|r| r.duel().is_some());
        let scan = if watching { f64::from(self.settings.width.unwrap_or(wide).max(60)) }
            else if let Some(width) = self.settings.width { f64::from(width) }
            else { crate::gaze::scan_width(self.forward_width(), wide, look, gaze) };
        // Keep the lens rate limit through the entire return to the glass,
        // including the wide view between the dials and straight ahead.
        let panel = view == View::Cockpit && !watching && self.settings.width.is_none()
            && self.shown.player.kind == JetKind::F22 && (!self.fight.phase.combat_view() || self.settings.fight_cockpit)
            && look.up < -deg(10.0) && look.right.abs() < deg(36.0);
        let width = if panel {
            crate::gaze::read_panel(&mut look, scan, self.shown.player.surfaces.viper_panel, self.shape)
        } else { scan };
        let eyes = Eyes {
            gaze,
            up: if tracked.is_some() { 0.0 } else { self.gaze.is_up() },
            watches: watching,
            width,
        };
        let glance = if checking || tracked.is_some() || self.padlocked() { 0.0 } else { self.glance };
        let look = Look { right: look.right + glance, ..look };
        (look, eyes, panel)
    }

    fn forward_width(&self) -> u8 {
        if self.shown.player.kind == JetKind::F22 && self.helo.is_none() && self.run.as_ref().is_none_or(|r| r.duel().is_none())
            && (!self.fight.phase.combat_view() || self.settings.fight_cockpit) {
            if self.far || self.glass.is_some() { 39 } else { 42 }
        } else { self.usual_eyes().1 }
    }

    /// The wide field is also the limit for the automatic look into a turn.
    fn usual_eyes(&self) -> (Into, u8) {
        (Into::Full, usual_width(self.far, self.glass.is_some()))
    }
    /// The screen is a television's, and not on a desk.
    pub fn set_far(&mut self, far: bool) {
        self.far = far;
    }

    /// What the pilot looks at by himself. Near the ground with the wheels down, beside somebody or in front of a camera that is
    /// straight ahead.
    fn looks_at(&self) -> At {
        let (jet, a, wing) = (&self.shown.player, &self.shown.approach, &self.shown.wing);
        if self.check_ahead.is_some() || self.helo.is_some() || self.is_aside() || !jet.alive {
            return At::Ahead;
        }
        if self.padlocked() && let Some(target) = self.padlock_target() {
            let (line, panel) = crate::camera::sight_line(jet, target, self.view());
            let mut b = line.unit_or(V3::FORWARD);
            // At the start of a closed pull the runway is behind the back seat.
            // Look across the horizon into the turn until the aim point clears
            // the shoulder. The canopy strip still shows the real runway bearing.
            if a.leg == Leg::Break && b.z < 0.0 && let Some(r) = self.flight.runway() {
                let side = if r.break_left { -1.0 } else { 1.0 };
                let across = V3::from_heading(jet.vel.heading() + side * deg(70.0), 0.0);
                let open = math::smoothstep(b.z, -0.65, 0.0);
                b = jet.att.unrotate(across).lerp(b, open).unit_or(b);
            }
            let (min_up, max_up) = if self.view() == View::Cockpit { (-deg(35.0), deg(85.0)) } else { (-deg(60.0), deg(85.0)) };
            // Gaze follows the short arc and the eye rises over the headrest.
            // Holding the old shoulder here pinned the target off centre at six.
            let right = math::atan2(b.x, b.z);
            return At::Lock(Look {
                right,
                up: math::asin(b.y.clamp(-1.0, 1.0)).clamp(min_up, max_up) + panel,
            });
        }
        if let Some(duel) = self.run.as_ref().and_then(|r| r.duel()) {
            return At::Him(duel.look(self.shape));
        }
        // In a fight his head stays with the jet. Turned toward the other one by itself it swung the whole cockpit across the
        // picture with every roll. The mark at the edge says where he is, and the padlock looks.
        if self.fight.phase.combat_view() {
            return At::Ahead;
        }
        let lands = jet.on_ground || jet.surfaces.gear > 0.1 || a.active || matches!(a.leg, Leg::LineUp | Leg::Roll | Leg::Rotate | Leg::Base | Leg::Final | Leg::RollOut);
        let joins = wing.lead.is_some() && wing.distance < 1_500.0;
        if lands || joins || self.run.as_ref().is_some_and(|r| r.looks_ahead(jet)) {
            return At::Ahead;
        }
        let (usual, width) = self.usual_eyes();
        let into = self.settings.look.unwrap_or(usual);
        if jet.kind == JetKind::F22 && self.view() == View::Cockpit {
            At::ThroughGlass(into, f64::from(self.settings.width.unwrap_or(width)))
        } else {
            At::Turn(into)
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
        // Keep the headrest out of the centre while returning from a rear lock.
        // Ordinary manual shoulder checks still show the cockpit and wings.
        let seat = if seat == Seat::Cockpit && self.fight.phase.combat_view() && self.shown.player.kind == JetKind::F22
            && (!self.settings.fight_cockpit || self.padlock && self.padlock_target().is_some()
                || self.gaze.returning_from_behind())
        {
            Seat::Hud
        } else { seat };
        let conditions = self.light_now();
        let exposure = self.helo.as_ref().and_then(|h| h.scene.as_ref()).map_or(1.0, |s| s.exposure());
        // Straight down the sea is nearly black, and there is somebody in it.
        let door = self.helo.as_ref().and_then(|h| h.crew.as_ref()).is_some_and(|c| c.door);
        let exposure = if door { 1.7 } else { exposure };
        Drawn { camera, seat, light: conditions.light(), weather: conditions.weather, time: self.seconds, exposure, frame: &self.shown }
    }

    /// How many pictures share the display.
    pub fn panes(&self) -> usize {
        if self.tandem_pair().is_some() { return 2; }
        if self.menu.page == Page::Title {
            return 1;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(moon) = &self.moon {return moon.panes();}
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(space) = &self.space {
            return if self.link.is_some() { 1 } else { space.pods.len() };
        }
        if let Some(race) = &self.race {
            return race.panes().len();
        }
        if let Some(air) = &self.air_fire {
            return air.panes().len();
        }
        if self.rally.as_ref().is_some_and(|r| r.rival.is_some()) {
            return 2;
        }
        if let Some(wheels) = &self.wheels {
            return wheels.panes();
        }
        self.pair.as_ref().map_or(1, |p| p.panes().len())
    }
    fn tandem_pair(&self) -> Option<&HeloPlay> {
        self.helo.as_ref().filter(|h| self.couch.has(1) && h.flight.sortie().job == crate::helo::Job::Gunship)
    }

    /// The place of whoever has the menu.
    pub fn chooser(&self) -> usize {
        self.chooser
    }
    /// The message across the middle of the screen.
    pub fn note(&self) -> Option<&'static str> {
        self.note.map(|(words, _)| words).or_else(|| self.invitation.map(|(_, words, _)| words))
    }
    pub fn pair(&self) -> Option<&Pair> {
        self.pair.as_ref()
    }

    pub fn in_resort(&self) -> bool {
        self.wheels.as_ref().is_some_and(|w| w.in_resort())
    }

    /// Draw everybody's picture in their part of the display. For when there is more than one of them.
    pub fn draw_panes(&mut self, renderer: &mut Renderer, display: (u32, u32), output: &guns_render::wgpu::TextureView) {
        if let Some(w) = &self.wheels && let Some(snow) = &w.winter {
            return snow.draw(renderer,display,output,w.panes());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.shootout.is_some() {
            return self.hall_draw(renderer, display, output);
        }
        self.prepare_life();
        if self.tandem_pair().is_some() {
            let panes = guns_render::panes::cut(display, 2);
            renderer.split(&panes);
            self.dress(renderer);
            let conditions = self.light_now();
            let (light, weather, seconds) = (conditions.light(), conditions.weather, self.seconds);
            let (shown, helo, land, life) = (&self.shown, self.helo.as_ref().expect("checked"), self.land.as_ref(), &mut self.life);
            let views = [0, 1].map(|i| {
                let (camera, seat) = helo.tandem_view(&shown.player, i);
                Drawn { camera, seat, light, weather, time: seconds, exposure: 1.0, frame: shown }
            });
            let raid = helo.raid.as_ref().filter(|r| r.engaged);
            renderer.draw_panes(&views, output, |r, i| {
                let ([_, _, w, h], camera) = (panes[i], views[i].camera);
                if let Some(life) = life {
                    r.life.show(life.picture(&Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(w) / f64::from(h.max(1))), shown.time));
                } else {
                    r.life.show(&Picture::default());
                }
                if let Some(raid) = raid {
                    r.life.show_also(raid.bodies(), raid.puffs(camera.eye, land));
                }
            });
            return;
        }
        if let Some(first) = self.rally.as_deref() && let Some(second) = first.rival.as_deref() {
            let panes = guns_render::panes::cut(display, 2);
            renderer.split(&panes);
            self.dress(renderer);
            let conditions = self.light_now();
            let land = self.land.as_ref();
            let drivers = [first, second];
            let mut frames = drivers.map(Rally::frame);
            // Each driver owns a simulation. Both cameras see the same impacts.
            let [a,b] = &mut frames;
            a.fallen_fences.append(&mut b.fallen_fences);
            b.fallen_fences.clone_from(&a.fallen_fences);
            let scenes = [0,1].map(|i| Drawn {
                camera: drivers[i].camera(land), seat: Seat::Outside, light: conditions.light(),
                weather: conditions.weather, time: self.seconds, exposure: 1.0, frame: &frames[i],
            });
            let (life, time) = (&mut self.life, self.shown.time);
            renderer.draw_panes(&scenes, output, |r, i| {
                let ([_, _, w, h], camera) = (panes[i], scenes[i].camera);
                if let Some(life) = life {
                    r.life.show(life.picture(&Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(w) / f64::from(h.max(1))), time));
                } else { r.life.show(&Picture::default()); }
                let (me, other) = (drivers[i], drivers[1-i]);
                let (bodies,clouds) = me.shared_road(other,camera,land);
                r.life.show_also(bodies,clouds);
                if me.inside { me.own.wheels.near.mirror(&mut r.life.mirror_road,camera.eye,camera.att.forward()); }
                let gap = (other.own.wheels.car.pos-me.own.wheels.car.pos).length();
                let fade = guns_core::math::smoothstep(gap,3.5,10.) * (1.-guns_core::math::smoothstep(gap,145.,200.));
                // Keep the chase camera clear when one driver runs through the other.
                let eye_gap = (other.own.wheels.car.pos-camera.eye).length();
                let opacity = fade * guns_core::math::smoothstep(eye_gap,4.,10.);
                if opacity > 0. { r.life.show_rival(other.own.wheels.exterior(),opacity as f32); }
            });
            return;
        }
        if self.air_fire.is_some() && self.blaze.is_some() {
            if let Some(air) = &mut self.air_fire && let Some(blaze) = &self.blaze && let Some(burnt) = air.take_burnt_update(blaze) {
                renderer.land.set_burnt(Some(burnt));
                self.burnt_shown = true;
            }
            let panes = guns_render::panes::cut(display, self.panes());
            renderer.split(&panes);
            self.dress(renderer);
            let conditions = self.light_now();
            let land = self.land.as_ref();
            let air = self.air_fire.as_deref().expect("checked");
            let blaze = self.blaze.as_deref().expect("checked");
            let crafts = air.panes();
            let frames: Vec<Frame> = crafts.iter().map(|&c| air.frame(c)).collect();
            let scenes: Vec<Drawn> = crafts
                .iter()
                .zip(&frames)
                .map(|(&c, frame)| {
                    let (camera, seat) = air.camera(c, land);
                    Drawn { camera, seat, light: conditions.light(), weather: conditions.weather, time: self.seconds, exposure: 1.0, frame }
                })
                .collect();
            let (life, time) = (&mut self.life, self.shown.time);
            renderer.draw_panes(&scenes, output, |r, i| {
                let ([_, _, w, h], camera) = (panes[i], scenes[i].camera);
                if let Some(life) = life {
                    r.life.show(life.picture(&Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(w) / f64::from(h.max(1))), time));
                } else {
                    r.life.show(&Picture::default());
                }
                r.life.show_also(air.bodies(crafts[i], blaze, land), air.puffs(camera.eye, land));
                r.life.show_fire(&blaze.fire, &blaze.spray, camera.eye, |e, n| land.height(e, n));
            });
            return;
        }
        if let Some(race) = &self.race {
            let panes = guns_render::panes::cut(display, self.panes());
            renderer.split(&panes);
            self.dress(renderer);
            let conditions = self.light_now();
            let land = self.land.as_ref();
            let scenes: Vec<Drawn> = (race.panes().into_iter().zip(&panes))
                .map(|(pane, _)| {
                    let camera = race.camera(pane, land);
                    let seat = if race.racers[pane].inside { Seat::Cockpit } else { Seat::Outside };
                    Drawn { camera, seat, light: conditions.light(), weather: conditions.weather, time: self.seconds, exposure: 1.0, frame: &race.racers[pane].shown }
                })
                .collect();
            let (life, time) = (&mut self.life, self.shown.time);
            renderer.draw_panes(&scenes, output, |r, i| {
                let ([_, _, w, h], camera) = (panes[i], scenes[i].camera);
                if let Some(life) = life {
                    r.life.show(life.picture(&Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(w) / f64::from(h.max(1))), time));
                } else {
                    r.life.show(&Picture::default());
                }
                r.life.show_also(race.bodies(i, land), race.puffs(i, camera.eye, land));
            });
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(moon)=&self.moon {return moon.draw(renderer,display,output)}
        #[cfg(not(target_arch = "wasm32"))]
        if self.space.is_some() {
            return self.space_draw(renderer, display, output);
        }
        if let Some(wheels) = &self.wheels && wheels.panes() > 1 {
            let panes = guns_render::panes::cut(display, wheels.panes());
            renderer.split(&panes);
            self.dress(renderer);
            let conditions = self.light_now();
            let land = self.land.as_ref();
            let frames: Vec<Frame> = (0..wheels.panes())
                .map(|i| {
                    let mut frame = wheels.scene_for(i, land.map(), self.props.missing());
                    if let Some(life) = &self.life {
                        frame.others.extend(life.taxiing(self.shown.time));
                    }
                    frame
                }).collect();
            let mut local = [conditions; 2];
            if self.menu.page != Page::Album {
                local[1] = wheels.conditions_at(land, frames[1].player.pos).unwrap_or(conditions);
                if wheels.jet_for(0).is_some() {
                    local[0] = wheels.conditions_at(land, frames[0].player.pos).unwrap_or(conditions);
                }
            }
            let scenes: Vec<Drawn> = frames
                .iter()
                .enumerate()
                .map(|(i, frame)| {
                    let camera = wheels.camera_for(i, land);
                    let conditions = local[i];
                    let seat = if wheels.jet_inside(i) { Seat::Cockpit } else { Seat::Outside };
                    Drawn { camera, seat, light: conditions.light(), weather: conditions.weather, time: self.seconds, exposure: 1.0, frame }
                })
                .collect();
            let (life, time) = (&mut self.life, self.shown.time);
            if let Some(life) = life && wheels.is_open_world() {
                life.lamps = wheels.sky.lamps(land.map());
            }
            // Visibility lives on the scene, but mist and flurries use the land uniforms.
            let season = renderer.land.season;
            let road_water = renderer.life.road_water;
            renderer.draw_panes(&scenes, output, |r, i| {
                r.jets.set_cab(None);
                r.jets.clear_car_bodies();
                r.life.set_textured_trucks(Vec::new());
                r.land.season = local[i].season(season);
                let mut rain = 0.0;
                if wheels.is_open_world() {
                    rain = wheels.sky.road_weather(frames[i].player.pos).1;
                    r.life.road_water = rain as f32;
                }
                let ([_, _, w, h], camera) = (panes[i], scenes[i].camera);
                if let Some(life) = life {
                    r.life.show(life.picture(&Sight::new(camera.eye, camera.att, camera.fov_y, f64::from(w) / f64::from(h.max(1))), time));
                } else {
                    r.life.show(&Picture::default());
                }
                let snow = wheels.is_open_world() && wheels.sky.snowy() && local[i].white > 0.0;
                let cab = if r.jets.has_cab() {
                    wheels.cab_pose(i, i == 0 && wheels.is_walking(), 985.0, rain, snow)
                } else { None };
                r.jets.set_cab(cab);
                let (mut bodies, partner) = wheels.split_cars_cab(i, camera.eye, cab.is_some());
                bodies.extend(wheels.corridor_bodies(camera.eye, land));
                if r.jets.has_car_body() {
                    let poses = wheels.car_body_poses(i, i == 0 && wheels.is_walking(), rain, snow);
                    show_trucks(&mut r.jets, &mut r.life, poses, &bodies, snow, wheels.time);
                }
                r.life.cutaway=i==0 && wheels.cutaway();
                r.life.vessel_wake(wheels.wake());
                r.life.vessel_wake(wheels.barge_wake());
                r.life.vessel_wake(wheels.serpent_wake());
                r.life.show_also(bodies, wheels.puffs(camera.eye, land));
                if let Some((car, opacity)) = partner { r.life.show_rival(car, opacity); }
                if let Some((ghost, fade)) = wheels.stage_ghost(i) { r.life.show_ghost(ghost, fade); }
                wheels.road_view(&mut r.life, i, camera, local[i]);
            });
            renderer.jets.set_cab(None);
            renderer.jets.clear_car_bodies();
            renderer.life.set_textured_trucks(Vec::new());
            renderer.land.season = season;
            renderer.life.road_water = road_water;
            return;
        }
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
        if self.menu.page == Page::Flying && let Some(helo) = self.tandem_pair() {
            let mut o = Overlay::new(display);
            let panes = guns_render::panes::cut((o.width as u32, HEIGHT as u32), 2);
            for (i, pane) in panes.into_iter().enumerate() {
                let (camera, seat) = helo.tandem_view(&self.shown.player, i);
                let inside = matches!(seat, guns_render::Seat::Cockpit);
                let rect = pane.map(|v| v as f32);
                let mark = o.mark();
                helo_view::helmet_in(&mut o, &self.shown.player, &camera, rect);
                o.shade_since(mark, [0.02, 0.08, 0.04, 0.72]);
                if let Some(raid) = helo.raid.as_ref().filter(|r| r.engaged) {
                    let dev = self.party[i].map_or(self.device, |d| Device::from_u32(d.device));
                    crate::raid::page::draw_in(&mut o, raid, &self.shown.player, &camera, rect, dev, inside, i != helo.pilot, true);
                }
            }
            return o;
        }
        if self.menu.page == Page::Flying && let Some(w) = &self.wheels && let Some(snow) = &w.winter {
            return snow.page(display,w.panes(),self.glass);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.menu.page == Page::Flying && self.shootout.is_some() {
            return self.hall_overlay(display);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(moon)=&self.moon {
            if self.card==Some(Card::Controls) {return moon.controls(display,self.device)}
            if self.menu.page==Page::Flying {return moon.overlay(display,self.glass.as_ref())}
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.space.is_some() {
            if self.card == Some(Card::Controls) {
                return self.space_controls_overlay(display);
            }
            if self.menu.page == Page::Flying {
                return self.space_overlay(display);
            }
        }
        let buttons = self.picture_buttons();
        let camera = self.camera().0;
        let view = self.view();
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
            note: self.note(),
            glass: self.glass,
            comfort: &self.settings.comfort,
            inside: self.settings.view == View::Cockpit,
            dials: hud::has_dials(view, &self.shown.player),
            wing: &self.shown.wing,
            helped: self.settings.help,
        });
        let mut o = hud::picture(
            &Shown {
                circuit: self.flight.circuit_cues.filter(|_| !self.is_aside()),
                menu: &self.menu,
                frame: &self.shown,
                camera: self.camera().0,
                view,
                settings: &self.settings,
                device: self.device,
                card: self.card,
                // Before anything else, because until then a thumb is all there is.
                note: if self.wakes_tilt() && self.menu.page == Page::Flying { Some(glass::WAKE_TILT) } else {
                    self.note.filter(|(line,_)| *line != WHERE_HELP_IS || self.device == Device::Touch || self.auto_guide())
                    .map(|(words, _)| match self.device {
                    Device::Touch if words == WHERE_HELP_IS => glass::FIRST_HINT,
                    Device::Touch if words == glass::NEXT_HINT && self.is_tilted() => glass::TILT_HINT,
                    Device::Touch if words == glass::NEXT_HINT && !self.settings.easy => glass::STICK_HINT,
                    _ => words,
                }) },
                crashed: self.crashed().filter(|_| self.menu.page != Page::Front && !self.fight.is_over()),
                fault: match &self.helo {
                    Some(helo) => helo.fault(),
                    None => self.flight.fault.map(|f| f.words()),
                }
                .filter(|_| !self.fight.is_over()),
                bush: self.bush.as_deref().map(|bush| (bush, bush::page::View { camera: &camera, land: self.land.as_ref(), glass: self.glass, inside: bush.inside(), coach: self.settings.help })),
                race: self.race.as_deref().map(|race| (race, race::page::View { camera: &camera, land: self.land.as_ref(), glass: self.glass })),
                air_fire: self.air_fire.as_deref().and_then(|air| {
                    Some((air, self.blaze.as_deref()?, crate::blaze::air::page::View { feet: !self.settings.comfort.metric, glass: self.glass }))
                }),
                back: self.back.as_deref().map(|back| (back, BackView { camera: &camera, glass: self.glass, sofa: &self.sofa, time: self.seconds, floor: self.shown.player.pos.y - back::body::STANDS })),
                nordo: self.nordo.as_deref(),
                tow: self.tow.as_deref().map(|t| (t, tow::page::View { camera: &camera, glass: self.glass, sofa: &self.sofa, time: self.seconds, land: self.land.as_ref() })),
                quad: self.quad.as_deref().map(|q| (q, quad::page::View { camera: &camera, glass: self.glass })),
                fire_drones: self.blaze.as_deref().and_then(|b| b.drones.as_ref().filter(|f| f.flying).map(|f| (f, crate::blaze::drones::page::View { glass: self.glass, burning: crate::blaze::journey::still_burning(b) }))),
                rally: self.rally.as_deref().map(|r| (r, self.glass)),
                foot: self.foot.as_deref().map(|f| (f, foot::page::View { camera: &camera, glass: self.glass, floor: self.land.height(f.ahead()[0], f.ahead()[1]) })),
                wheels: self.wheels.as_deref().map(|w| (w, wheels::page::View { land: self.land.as_ref(), glass: self.glass, sofa: &self.sofa, time: self.seconds })),
                helo: self.helo.as_ref(),
                pair: self.pair.as_ref(),
                fight: (&self.fight, self.word),
                padlock: self.padlocked().then(|| self.padlock_target()).flatten(),
                sofa: &self.sofa,
                chooser: self.chooser,
                recovery: self.couch.pause_recovery(),
                land: self.land.as_ref(),
                own: self.flies_own() || self.menu.page == Page::Paused && self.flies_own_mode(),
                runway: self.flight.runway().or_else(|| self.land.runway()),
                // A jet that landed itself is not marked for it.
                landed: self.flight.rollout.and_then(|on| on.touchdown).filter(|_| !self.came_home && !self.is_aside()).and_then(|t| Some((self.flight.landing()?, t))),
                way_back: self.flight.can_drive_off(self.land.as_ref()),
                asks: self.asks(),
                brought: self.came_home && !self.is_aside(),
                rotate: rotate_speed(&self.flight.jet),
                mission,
                album: (&self.career, self.leaf, self.kept_here()),
                north: self.land.map().northern,
                veil: self.veil.thick.max(self.helo.as_ref().and_then(|h| h.scene.as_ref()).map_or(0.0, Scene::veil)) as f32,
                timing: self.settings.timing.then_some(&self.timing.last),
                machine: &self.machine,
                radio: self.radio.name(),
                by_place: (0..PLACES).any(|i| self.couch.device(i) == Device::Pad && pads::is_unsure(self.couch.model(i))),
                space_rows: self.in_space().then(|| self.diagram_mode().1),
                diagram: self.diagram_view(),
                boost: self.speed_word(),
                learn: Learn {
                    desk: self.desk,
                    office: self.office.as_ref().map(|o| (o, &self.inbox)),
                    elsewhere: self.elsewhere,
                    radio: self.on_the_radio(),
                    ..self.school.learn(&self.now)
                },
                glass: self.glass,
            },
            display,
            &self.advice_time,
        );
        if let (Page::Front, Some(f)) = (self.menu.page, &self.front) {
            front::draw(&mut o, f, self.glass, self.device);
        }
        let thermal = self.thermal_preview
            || self.blaze.as_deref().and_then(|b| b.drones.as_ref()).is_some_and(|f| f.flying && f.thermal);
        if self.thermal_preview && !self.blaze.as_deref().and_then(|b| b.drones.as_ref()).is_some_and(|f| f.flying) {
            let mut clean = guns_render::overlay::Overlay::new(display);
            let mid = [0.5 * clean.width, 0.5 * HEIGHT];
            for (w, c) in [(4.0, [0.02, 0.02, 0.03, 0.65]), (2.0, [0.96, 0.97, 0.98, 0.88])] {
                clean.line([mid[0] - 13.0, mid[1]], [mid[0] - 4.0, mid[1]], w, c);
                clean.line([mid[0] + 4.0, mid[1]], [mid[0] + 13.0, mid[1]], w, c);
                clean.line([mid[0], mid[1] - 13.0], [mid[0], mid[1] - 4.0], w, c);
                clean.line([mid[0], mid[1] + 4.0], [mid[0], mid[1] + 13.0], w, c);
            }
            return clean;
        }
        if self.menu.page == Page::Flying && !thermal && !self.wheels.as_deref().is_some_and(Wheels::is_open_world) {
            let driving = self.wheels.is_some() || self.rally.is_some();
            radio::page::draw(&mut o, &self.radio, self.glass, self.device, self.settings.captions, driving);
        }
        if self.device == Device::Remote && !thermal && (self.menu.page != Page::Flying || !self.fight.phase.combat_view()) {
            o.where_clear(|o| remote_art::turn(o, self.settings.comfort.ring, self.held));
        }
        o
    }

    /// What the radio says.
    pub fn overheard(&self) -> Option<&radio::programme::Said> {
        self.radio.says()
    }

    /// Whether somebody sits in a vehicle with a radio in it. Nobody talks over the first words of an errand.
    fn by_a_radio(&self) -> bool {
        // The car stays parked. Its hold-to-tune control would consume the rider's camera key.
        if self.in_resort() { return false; }
        match (&self.foot, &self.wheels) {
            (Some(f), _) => f.drives && (f.leg > 0 || f.age > f.told_for()),
            (_, Some(w)) => w.landing_stage().is_none() && !w.is_walking() && matches!(w.which, Which::Truck | Which::Rally | Which::Tourer | Which::Buggy | Which::Coupe | Which::Kart | Which::Arc | Which::Flux | Which::Jade | Which::Odyssey),
            _ => false,
        }
    }

    /// Report what the last picture cost, for the timing display and the log.
    pub(crate) fn count(&mut self, gap: f64, cost: Cost, hz: u32, percent: u32) {
        let activity = if self.menu.page == Page::Paused {
            "pause"
        } else if self.menu.page == Page::Title {
            "title"
        } else if self.rally.is_some() {
            "rally"
        } else if let Some(wheels) = &self.wheels {
            wheels.timing_activity()
        } else if self.back.is_some() {
            "parking"
        } else if self.tow.is_some() {
            "tow"
        } else if self.race.is_some() {
            "race"
        } else if self.air_fire.is_some() {
            "hillfire"
        } else if self.in_space() {
            #[cfg(not(target_arch = "wasm32"))]
            let gold = self.space().is_some_and(|s| s.is_gold_run());
            #[cfg(target_arch = "wasm32")]
            let gold = false;
            if gold { "gold" } else { "space" }
        } else if self.helo.is_some() {
            "helicopter"
        } else {
            "other"
        };
        let panes = self.panes();
        let view = crate::timing::View { activity, panes, hz, percent };
        let rolled = self.timing.count(gap, cost, view).then_some(self.timing.last);
        if let Some(s) = rolled {
            log::info!(
                "{:.1} pictures a second, longest gap {:.1} ms, work {:.2} ms (most {:.2}): think {:.2}, draw {:.2}; waited {:.2} activity={activity} panes={panes} hz={hz} scale={percent} late={} missed={} before_gap_think={:.2} before_gap_draw={:.2} before_gap_wait={:.2}",
                s.pictures_per_second,
                s.worst_gap,
                s.cost.think + s.cost.draw,
                s.worst_work,
                s.cost.think,
                s.cost.draw,
                s.cost.wait,
                s.late,
                s.missed,
                s.before_gap.think,
                s.before_gap.draw,
                s.before_gap.wait
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(bench), Some(space)) = (&mut self.space_bench, &self.space) {
            bench.record(gap, cost, rolled, space.time, space.zone(), space.path_finished());
        }
    }
}

/// In a browser there is no such game.
#[cfg(target_arch = "wasm32")]
impl App {
    pub fn in_hall(&self) -> bool {
        false
    }
    pub fn in_space(&self) -> bool {
        false
    }
    fn space_is_coop(&self) -> bool {
        false
    }
    fn hall_step(&mut self, _: f64) -> Option<Frame> {
        None
    }
    fn space_step(&mut self, _: f64) -> Option<Frame> {
        None
    }
}

/// The game on foot in the hangar: see [`crate::shootout`]. While it is on, the jet waits.
#[cfg(not(target_arch = "wasm32"))]
impl App {
    pub fn shootout(&self) -> Option<&Shootout> {
        self.shootout.as_deref()
    }

    /// Whether it is on, whoever is in it.
    pub fn in_hall(&self) -> bool {
        self.shootout.is_some()
    }

    /// Begin it with whoever is there. The computer fills the other seats until somebody presses a button.
    pub fn start_shootout(&mut self) {
        (self.run, self.waiting, self.runway, self.tower) = (None, None, None, None);
        self.school.dismiss();
        let shootout = Box::new(Shootout::new(1));
        self.now = shootout.frame();
        self.nothing_beside();
        self.shootout = Some(shootout);
        self.first_moment();
    }

    /// The computer plays all of it, in so many pictures at once: for timing a machine that nobody is at.
    pub fn time_shootout(&mut self, pictures: usize) {
        self.fly_to(Go::Hangar, &DeviceInput::default());
        if let Some(shootout) = &mut self.shootout {
            shootout.shown = Some(pictures.clamp(1, PLACES));
            shootout.meet([false; PLACES]);
        }
        log::info!("hangar: timing {pictures} pictures at once");
    }

    /// One step of it, and what comes of it: the frame for whatever asks where the player is.
    fn hall_step(&mut self, blend: f64) -> Option<Frame> {
        let shootout = self.shootout.as_deref_mut()?;
        shootout.tick();
        (self.hall.blend, self.cut) = (blend, self.cut | shootout.take_cut());
        Some(shootout.frame())
    }

    /// What everybody asks for, each through their own controller.
    fn hall_read(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        let mut all = self.party;
        if all[0].is_some() || self.couch.people() == 0 {
            all[0] = Some(*input);
        }
        let Some(shootout) = &mut self.shootout else { return };
        let orders = shootout.read(&all);
        for order in orders {
            self.order(order, raw);
        }
    }

    /// Everybody's picture in its own corner of the display.
    fn hall_draw(&mut self, renderer: &mut Renderer, display: (u32, u32), output: &guns_render::wgpu::TextureView) {
        let Some(shootout) = &mut self.shootout else { return };
        if !shootout.furnished {
            let parts = shootout.arena.parts.clone();
            renderer.hall.furnish(&renderer.gpu, &parts);
            shootout.furnished = true;
        }
        let show = shootout.show(self.hall.blend, display);
        renderer.hall.draw(&renderer.gpu, &show.views, &show.things, display, output);
        (self.hall.cost, self.hall.scene) = (Some(renderer.hall.cost()), renderer.hall.scene());
    }

    /// What is written over everybody's picture, and the one line that says how the machine is keeping up.
    fn hall_overlay(&self, display: (u32, u32)) -> Overlay {
        let mut o = Overlay::new(display);
        let Some(shootout) = &self.shootout else { return o };
        let show = shootout.show(self.hall.blend, display);
        crate::shootout::page::draw(
            &mut o,
            shootout,
            &show,
            crate::shootout::page::Facts { timing: self.settings.timing.then_some(self.timing.last), cost: self.hall.cost.filter(|_| self.settings.timing), scene: self.hall.scene },
            display,
        );
        o
    }

    /// Open space around the asteroid: see [`crate::mine::space`].
    pub fn space(&self) -> Option<&Space> {
        self.space.as_deref()
    }

    pub fn space_mut(&mut self) -> Option<&mut Space> {
        self.space.as_deref_mut()
    }

    pub fn in_space(&self) -> bool {
        self.space.is_some() || self.moon.is_some()
    }

    pub fn moon(&self)->Option<&crate::lunar::Trip> {self.moon.as_deref()}

    fn space_is_coop(&self) -> bool {
        self.moon.is_some() || self.space.as_ref().is_some_and(|s| s.is_coop())
    }

    fn start_link(&mut self) {
        (self.run, self.waiting, self.runway, self.tower) = (None, None, None, None);
        self.school.dismiss();
        self.nothing_beside();
        self.link_id = self.link_id.wrapping_add(1).max(1);
        self.link = Some(Default::default());
        let space = Box::new(Space::new_link(1));
        self.now = space.frame();
        self.space = Some(space);
        self.first_moment();
    }

    /// Silent two-machine acceptance flight. Each pilot steers only their own pod.
    /// The caller supplies a disposable profile and never persists this session.
    pub fn link_trial(&mut self, host: bool) -> u32 {
        if self.link.is_none() { self.fly_to(Go::MineLink, &DeviceInput::default()); }
        let (Some(link), Some(space)) = (&mut self.link, &self.space) else { return 0 };
        let pod = &space.pods[usize::from(!host)];
        let fire = (0.5..1.1).contains(&space.time);
        let returning = pod.cargo_ore >= 6;
        let done = space.banked_ore >= 12 || (space.banked_ore >= 6 && pod.cargo_ore == 0 && space.time > 6.0);
        let hands = if space.banked_ore>=12 {
            // Leave both controls at rest, including after a cold start with the trial receipt.
            DeviceInput::default()
        } else if host {
            let keys = if done { 0 } else if fire { key::SPACE } else if returning { key::S }
                else if space.time >= 1.1 { key::W } else { 0 };
            DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() }
        } else {
            let buttons = if fire { button::CLICK } else if returning { button::PLAY_PAUSE } else { 0 };
            DeviceInput { device: Device::Remote as u32, buttons, ..Default::default() }
        };
        link.sample(hands);
        space.banked_ore
    }

    pub fn link_id(&self) -> u32 { if self.link.is_some() { self.link_id } else { 0 } }

    pub fn link_receive(&mut self, host: bool, bytes: &[u8]) -> bool {
        let (Some(link), Some(space)) = (&mut self.link, &mut self.space) else { return false };
        link.receive(space, &mut self.sound, host, bytes)
    }

    pub fn link_packet(&mut self, host: bool, time: f64) -> Vec<u8> {
        let (Some(link), Some(space)) = (&mut self.link, &mut self.space) else { return Vec::new() };
        if host && let Some(chunk)=link.opening(space,self.mine_bank,&mut self.mine_log) {return chunk;}
        let before=if host {space.stamp()} else {None};
        let packet = link.packet(space, &mut self.sound, host, time, self.menu.page != Page::Flying);
        if host && (space.banked_ore!=self.mine_bank || before!=space.stamp()) && let Some(data)=space.record() {
            self.mine_log.0=data;
            self.mine_bank=space.banked_ore;
            self.unsaved=true;
        }
        packet
    }

    pub fn reset_link(&mut self) {
        if let Some(link) = &mut self.link {
            *link = Default::default();
            let space = Box::new(Space::new_link(1));
            self.now = space.frame();
            self.space = Some(space);
        }
    }

    pub fn start_space(&mut self) {
        (self.run, self.waiting, self.runway, self.tower) = (None, None, None, None);
        self.school.dismiss();
        let mut space = Box::new(Space::new(1));
        space.set_look_sensitivity(self.settings.pod_look_scale());
        self.now = space.frame();
        self.nothing_beside();
        self.space = Some(space);
        self.first_moment();
    }

    pub fn start_space_coop(&mut self) {
        self.start_local_pods(Space::new_coop(1, self.couch.people().max(2)));
    }

    fn start_local_pods(&mut self, pods: Space) {
        (self.run, self.waiting, self.runway, self.tower) = (None, None, None, None);
        self.school.dismiss();
        let mut space = Box::new(pods);
        space.set_look_sensitivity(self.settings.pod_look_scale());
        self.now = space.frame();
        self.nothing_beside();
        self.space = Some(space);
        self.first_moment();
    }

    pub fn start_space_deathmatch(&mut self) {
        (self.run, self.waiting, self.runway, self.tower) = (None, None, None, None);
        self.school.dismiss();
        let people = self.couch.people().max(2);
        let arena = crate::mine::space::Arena::from_u8(self.settings.arena);
        let mut space = Box::new(Space::new_deathmatch_in(1, people, arena));
        space.set_look_sensitivity(self.settings.pod_look_scale());
        self.now = space.frame();
        self.nothing_beside();
        self.space = Some(space);
        self.first_moment();
    }

    /// Fly the set path in space by itself, for timing a machine nobody is at (`--space`).
    pub fn time_space(&mut self) {
        self.fly_to(Go::Space, &DeviceInput::default());
        if let Some(space) = &mut self.space {
            space.fly_by_itself();
        }
        self.space_bench = Some(crate::mine::bench::SpaceBench::new());
        self.settings.timing = true;
        log::info!("space: flying the set path by itself");
    }

    /// Fly the set path in 2-player split-screen co-op (pod 0 on autopilot, pod 1 AI wingman) for timing (`GUNS_SPACE_PANES=2`).
    pub fn time_space_coop(&mut self) {
        self.fly_to(Go::SpaceCoop, &DeviceInput::default());
        if let Some(space) = &mut self.space {
            space.fly_by_itself();
        }
        self.space_bench = Some(crate::mine::bench::SpaceBench::new());
        self.settings.timing = true;
        log::info!("space: flying 2-pane co-op set path by itself");
    }

    pub fn has_space_bench(&self) -> bool {
        self.space_bench.is_some()
    }

    fn space_step(&mut self, blend: f64) -> Option<Frame> {
        if let Some(moon)=&mut self.moon {moon.tick();return Some(moon.frame())}
        let space = self.space.as_deref_mut()?;
        if self.link.is_none() {
            space.tick();
            self.sound.tick_space(space, None);
        }
        self.space_drawn.blend = blend;
        Some(space.frame())
    }

    fn space_read(&mut self, input: &DeviceInput, raw: &DeviceInput) {
        // Non-aircraft mode: up is always up (no inverted Y).
        let mut all = self.party;
        if all[0].is_some() || self.couch.people() == 0 {
            all[0] = Some(*input);
        }
        if let Some(moon)=&mut self.moon {
            if moon.finished() {self.choose(Choice::End,raw);}
            else if moon.read(&all) {self.order(Order::Pause,raw);}
            return
        }
        let look_scale = self.settings.pod_look_scale();
        let Some(space) = &mut self.space else { return };
        space.set_look_sensitivity(look_scale);
        if let Some(link) = &mut self.link {
            link.sample(*input);
            if raw.pressed & button::MENU != 0 || raw.keys_pressed & key::ESCAPE != 0 { self.order(Order::Pause, raw); }
            return;
        }
        let orders = space.read_all(&all);
        let next_arena = space.arena as u8;
        if space.kind == crate::mine::space::SpaceKind::Deathmatch && self.settings.arena != next_arena {
            self.settings.arena = next_arena;
            self.unsaved = true;
        }
        for order in orders {
            match order {
                crate::mine::space::Order::Pause => self.order(Order::Pause, raw),
                crate::mine::space::Order::Exit => self.choose(Choice::End, raw),
            }
        }
    }

    fn space_draw(&mut self, renderer: &mut Renderer, display: (u32, u32), output: &guns_render::wgpu::TextureView) {
        let Some(space) = &mut self.space else { return };
        if !space.furnished {
            renderer.space.furnish(&renderer.gpu, Arc::clone(&space.rock) as Arc<dyn guns_render::space::Field>);
            space.furnished = true;
        }
        let views = match &self.link {
            Some(link) => vec![space.show_for_pod(link.seat, 1.0)],
            None => space.show_panes(self.space_drawn.blend),
        };
        renderer.space.draw_panes(&renderer.gpu, &views, display, output);
        let cost = renderer.space.cost();
        let timing = renderer.space.timing();
        let scene = renderer.space.scene();
        (self.space_drawn.cost, self.space_drawn.timing, self.space_drawn.scene) = (Some(cost), timing, scene);
        if let Some(bench) = &mut self.space_bench {
            bench.note_draw(cost, timing, scene);
        }
    }

    fn space_overlay(&self, display: (u32, u32)) -> Overlay {
        let mut o = Overlay::new(display);
        let Some(space) = &self.space else { return o };
        let rects = guns_render::panes::cut(display, self.panes());
        if let Some(g) = &self.glass {
            let seat = self.link.as_ref().map_or(0, |link| link.seat);
            crate::mine::space_page::phone(&mut o, space, seat, g, &rects, display.1);
            return o;
        }
        crate::mine::space_page::draw_panes(
            &mut o,
            space,
            &rects,
            crate::mine::space_page::Facts {
                link: self.link.as_ref().map(|l| (l.seat, l.ready, l.paused, self.device)),
                timing: self.settings.timing.then_some(self.timing.last),
                cost: self.space_drawn.cost,
                scene: self.space_drawn.scene,
            },
            display,
        );
        o
    }

    fn space_controls_overlay(&self, display: (u32, u32)) -> Overlay {
        let mut o = Overlay::new(display);
        crate::mine::space_page::controls(&mut o, self.device, &self.settings.comfort);
        o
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;

    #[test]
    fn a_hard_landing_keeps_the_helicopter_in_the_picture() {
        use guns_flight::helo::Broken;
        struct Field;
        impl Land for Field {
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
            fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 { 0. }
            fn runways(&self) -> &[Runway] { crate::land::runways(self.map()) }
        }
        let mut app = App::new(Box::new(Field), b"begun yes\n", false);
        let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        app.fly_free();
        app.advance(0., &pad);
        app.fly_to(Go::Hover, &pad);
        assert_eq!(app.wants(),Some(Craft::Heron));
        app.arrives(Craft::Heron,true);
        for tick in 1..=15 { app.advance(tick as f64/60., &pad); }
        assert_eq!(app.page(),Page::Flying);
        let flight = &mut app.helo.as_mut().unwrap().flight;
        flight.helo.broken = Some(Broken::Landing);
        flight.crashed = Some(0.);
        for tick in 16..=105 { app.advance(tick as f64/60., &pad); }
        assert!(app.crashed().is_some());
        let picture = app.scene();
        assert_eq!(picture.seat, Seat::Outside);
        assert!(picture.frame.player.alive);
        assert!(picture.camera.project(16./9.,picture.frame.player.pos).is_some());
        let o = app.overlay((1920,1080));
        assert!(o.labels().iter().any(|(words,area)| words.to_uppercase().contains("TOO HARD") && area[2] < o.width*0.5));
    }

    #[test]
    fn pacific_boot_needs_no_airfield_and_restores_its_own_drive() {
        struct Basin;
        impl Land for Basin {
            fn map(&self) -> &'static Map { &maps::PACIFIC }
            fn height(&self, _:f64, _:f64) -> f64 { 920. }
            fn ceiling(&self, _:f64, _:f64, _:f64) -> f64 { 921. }
        }
        assert!(crate::land::runways(&maps::PACIFIC).is_empty());
        assert!(!crate::land::runways(&maps::CANYON).is_empty());
        assert_eq!(crate::land::parked(&maps::PACIFIC, V3::ZERO, &[]).count(), 0);
        let mut app = App::new(Box::new(Basin), b"drive-pacific-at 51000 -22123 0.4", false);
        assert!(app.bound_for().is_none());
        assert_eq!(app.driving().unwrap().snapshot().at, [51000.,-22123.]);
        assert_eq!(app.panes(), 1);
        let input = DeviceInput { device: guns_core::Device::Pad as u32, pads: 1,
            triggers: [0.,0.85], ..Default::default() };
        for n in 0..120 { app.advance(n as f64 / 60., &input); }
        let now = app.driving().unwrap().snapshot();
        assert!(now.at[1] > -22122. && now.pacific);
        let restored = App::new(Box::new(Basin), now.write().as_bytes(), false);
        assert!((restored.driving().unwrap().car.pos.z-now.at[1]).abs() < 0.01);
    }

    #[test]
    fn opening_waits_and_returns_to_a_saved_drive() {
        let saved = b"drive-at 1200 -2300 0.4";
        struct North;
        impl Land for North {
            fn map(&self) -> &'static Map { &maps::ALASKA }
            fn height(&self, _: f64, _: f64) -> f64 { 100.0 }
            fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 { 100.0 }
        }
        let mut app = App::new(Box::new(North), saved, false);
        app.open_front();
        let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        for n in 0..180 { app.advance(n as f64 / 60., &pad); }
        assert_eq!(app.page(), Page::Flying);
        assert_eq!(app.fight.time, 0.0);
        assert_eq!(app.shown.others.len(), 1);
        app.advance(3.0, &DeviceInput { left: [0.5, 0.0], ..pad });
        assert!(app.fight.time > 0.0);
        app.pause();
        // In a fight the page is RESUME, NEW FIGHT, DRIVE, MAIN MENU, SETTINGS, and opens on RESUME. Two presses down reach DRIVE:
        // the road, in the car that was last driven, where it was left.
        assert_eq!((app.menu.lit(), app.menu.choices(), app.menu.kept()), (Choice::Resume, vec![Choice::Resume, Choice::NewFight, Choice::SavedDrive, Choice::End, Choice::Comfort], vec![Choice::KnockItOff, Choice::HudScales]));
        for t in [3.01, 3.03] {
            app.advance(t, &DeviceInput { pressed: button::DOWN, buttons: button::DOWN, ..pad });
            app.advance(t + 0.01, &pad);
        }
        assert_eq!(app.menu.lit(), Choice::SavedDrive);
        app.advance(3.1, &DeviceInput { pressed: button::A, buttons: button::A, ..pad });
        let [east, north] = app.driving().unwrap().snapshot().at;
        assert!((east - 1200.).abs() < 0.01 && (north + 2300.).abs() < 0.01);
    }

    #[test]
    fn parked_radio_leaves_the_resort_camera_alone() {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.drive(Wheels::free_drive(&Plain, None));
        assert!(app.by_a_radio());
        app.wheels.as_mut().unwrap().begin_snow(&Plain, 3);
        assert!(!app.by_a_radio());
        app.wheels.as_mut().unwrap().winter = None;
        assert!(app.by_a_radio());
    }

    #[test]
    fn pad_pull_holds_the_requested_load_through_a_rolling_arc() {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.fly_to(Go::Dogfight, &DeviceInput::default());
        let mut command = |radius: f64, angle: f64| {
            let (s,c) = math::sin_cos(guns_core::units::deg(angle));
            let left = [(radius*s) as f32, (-radius*c) as f32];
            let input = DeviceInput { device: Device::Pad as u32, pads: 1, left, ..Default::default() };
            let Intent::Hands(stick) = app.own_hands(&input, 1.0/60.0).0 else { panic!("no stick") };
            assert!(!stick.override_limit);
            let (x,y) = crate::hands::round_dead_zone(left,crate::hands::DEAD);
            assert_eq!(stick.roll,soften(x));
            if radius <= 0.48 || c <= 0.0 || angle.abs() >= 61.0 {
                assert!((stick.pitch-crate::hands::round_pull(-soften(y),soften(x))).abs()<1e-6);
            }
            stick.pitch
        };
        for angle in -90..=90 {
            let mut last = 0.0;
            for i in 0..=100 {
                let radius = f64::from(i)/100.;
                let pitch = command(radius,f64::from(angle));
                assert!(pitch+1e-6>=last && pitch<=1., "{angle} {radius}: {last} to {pitch}");
                if i>=70 && (-45..=45).contains(&angle) {
                    assert!((pitch-command(radius,0.)).abs()<1e-6, "{angle} {radius}");
                }
                last=pitch;
            }
        }
        for angle in [100.,135.,180.] { command(0.95,angle); }
    }

    #[test]
    fn touch_pitch_is_independent_of_roll_through_the_entire_throw() {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.fly_to(Go::Dogfight, &DeviceInput::default());
        let mut command = |x, back: f32| {
            let input = DeviceInput { device: Device::Touch as u32, left: [x, -back], ..Default::default() };
            let Intent::Hands(stick) = app.own_hands(&input, 1.0/60.0).0 else { panic!("no stick") };
            assert_eq!(stick.roll, soften(f64::from(x)));
            stick.pitch
        };
        let mut last = -2.0;
        for point in -72..=72 {
            let back = point as f32 / 72.0;
            let pitch = command(0.0, back);
            assert!(pitch > last && (-1.0..=1.0).contains(&pitch));
            if point <= 18 { assert_eq!(pitch, soften(f64::from(back))); }
            for x in [-1.0, -0.7, -0.2, 0.2, 0.7, 1.0] {
                assert_eq!(command(x, back), pitch);
            }
            last = pitch;
        }
        assert_eq!(last, 1.0);
        assert!(command(0.707, 0.707) > 0.9);
        // With tilt steering the finger looks around and the sensor
        // supplies the stick. Keep the original straight pull there.
        app.hands.tilted = true;
        let input = DeviceInput { device: Device::Touch as u32, left: [0.0, -0.5], ..DeviceInput::default() };
        let Intent::Hands(stick) = app.own_hands(&input, 1.0/60.0).0 else { panic!("no tilt stick") };
        assert_eq!(stick.pitch, soften(0.5));
    }

    /// A win can arrive halfway through a loaded reversal. The other jet's
    /// state must not change the pilot's inputs or the control law.
    #[test]
    fn a_win_does_not_interrupt_a_loaded_reversal() {
        for device in [Device::Touch, Device::Keyboard, Device::Pad, Device::Remote] {
            let fly = |won: bool| {
                let mut app = App::new(Box::new(Plain), b"begun yes\nflying easy\nview cockpit\n", false);
                app.set_shape((852, 393));
                app.fly_to(Go::Dogfight, &DeviceInput::default());
                let mut track = Vec::new();
                let mut previous = 0;
                for i in 0..150 {
                    if won && i == 60 { app.fight.phase = Phase::Won; }
                    let roll = match i { 30..60 => 1, 60..108 => -1, _ => 0 };
                    let pull = (30..130).contains(&i);
                    let keys = if device == Device::Keyboard && pull {
                        key::DOWN | match roll { 1 => key::RIGHT, -1 => key::LEFT, _ => 0 }
                    } else { 0 };
                    if device == Device::Touch && i == 70 { app.slide(Some(0.85)); }
                    if device == Device::Touch && i == 90 { app.slide(None); }
                    app.advance(1000.0 + f64::from(i) / 60.0, &DeviceInput {
                        device: device as u32, keys, keys_pressed: keys & !previous,
                        left: [roll as f32 * 0.707, if pull { -0.707 } else { 0.0 }],
                        ..Default::default()
                    });
                    previous = keys;
                    if i >= 60 && device == Device::Touch { assert_eq!(app.buttons(), Buttons::Fight); }
                    let jet = &app.frame().player;
                    track.push((jet.att, jet.g, jet.throttle));
                }
                if device == Device::Touch { assert!((track[100].2 - 1.7).abs() < 0.01); }
                track
            };
            let normal = fly(false);
            let won = fly(true);
            for (i, (a, b)) in normal.iter().zip(&won).enumerate() {
                assert_eq!(a, b, "{device:?} frame {i}");
            }
        }
    }

    #[test]
    fn the_fight_view_row_visits_all_three_seats_and_the_choice_survives_the_merge() {
        let raw = DeviceInput { device:Device::Touch as u32, ..Default::default() };
        let mut app = App::new(Box::new(Plain), b"begun yes\nview cockpit\n", false);
        app.set_shape((852,393));
        app.fly_to(Go::Dogfight,&raw);
        app.advance(1.0,&raw);
        assert_eq!(app.scene().seat,Seat::Hud);
        app.choose(Choice::View,&raw);
        for phase in [Phase::Fight,Phase::Won,Phase::Merge,Phase::Lost,Phase::Fight] {
            app.fight.phase = phase;
            // Losing cuts to an outside shot without changing the saved seat.
            let seat = if phase == Phase::Lost { Seat::Outside } else { Seat::Cockpit };
            assert_eq!(app.scene().seat,seat,"{phase:?}");
            assert_eq!(app.rehearsal()[0].seat,Seat::Cockpit);
        }
        app.choose(Choice::View,&raw);
        assert_eq!(app.scene().seat,Seat::Outside);
        app.choose(Choice::View,&raw);
        assert_eq!(app.scene().seat,Seat::Hud);
    }

    #[test]
    fn combat_view_stays_up_between_opponents() {
        let mut app = App::new(Box::new(Plain), b"begun yes\nview cockpit\n", false);
        app.set_shape((1920, 1080));
        app.fly_to(Go::Dogfight, &DeviceInput::default());
        app.advance(1.0, &DeviceInput::default());
        for phase in [Phase::Fight, Phase::Won, Phase::Merge, Phase::Lost] {
            app.fight.phase = phase;
            let [pilot, chase] = app.rehearsal();
            assert_eq!(pilot.seat, Seat::Hud, "{phase:?}");
            assert_eq!(chase.seat, Seat::Outside);
        }
        app.fight.phase = Phase::Free;
        assert_eq!(app.rehearsal()[0].seat, Seat::Cockpit);
    }

    #[test]
    fn closest_pass_follows_the_padlocked_head() {
        let mut app = App::new(Box::new(Plain), b"begun yes\nview cockpit\n", false);
        app.fly_to(Go::Dogfight, &DeviceInput::default());
        app.advance(1.0, &DeviceInput::default());
        let jet = app.shown.player;
        app.fight.foe.as_mut().unwrap().flight.jet.pos = jet.pos - jet.att.forward() * 600.0;
        let pass = |offset| dogfight::fight::Noise {
            past: 1, nearest_pass: Some(jet.att.right() * offset), ..Default::default()
        };
        app.hear_a_fight(Some(pass(12.0).and(pass(-28.0))));
        app.listen(true);
        let ahead = app.heard();
        assert!(ahead.pass_side > 0.99 && ahead.pass_gain > 0.6);
        app.padlock = true;
        let aft = app.looks_at();
        for _ in 0..6 { app.gaze.follow(&jet, None, aft, false, 0.2); }
        app.hear_a_fight(Some(pass(-28.0).and(pass(12.0))));
        app.listen(true);
        let behind = app.heard();
        assert!(behind.pass_side < -0.99);
        assert_eq!(behind.pass_gain, ahead.pass_gain);
    }

    #[test]
    fn incoming_rounds_sound_once_on_the_side_they_pass() {
        use dogfight::gun::{M61, Round, SPREAD};
        for fps in [30, 60, 120] {
            for side in [-1.0, 1.0] {
                let mut app = App::new(Box::new(Plain), b"begun yes\nview cockpit\n", false);
                app.fly_to(Go::Dogfight, &DeviceInput::default());
                app.advance(1.0, &DeviceInput::default());
                let jet = app.now.player;
                let before = app.heard().counts;
                for (id, offset) in [12.0, 32.0].into_iter().enumerate() {
                    let pos = jet.pos + jet.att.right() * (side * offset) + jet.att.forward() * 36.0;
                    let vel = jet.vel - jet.att.forward() * M61.speed;
                    app.fight.guns.sky.all.push(Round { id: id as u32, mine: false, pos, vel, age: 0.0, reach: SPREAD[1] });
                }
                for i in 1..=fps / 3 {
                    app.advance(1.0 + f64::from(i) / f64::from(fps), &DeviceInput::default());
                }
                let h = app.heard();
                assert_eq!(h.counts[Cue::JetPass as usize], before[Cue::JetPass as usize] + 1.0);
                assert!(f64::from(h.pass_side) * side > 0.95 && h.pass_gain > 0.6);
                for cue in [Cue::GotMe, Cue::Shot, Cue::ShotFar] {
                    assert_eq!(h.counts[cue as usize], before[cue as usize]);
                }
            }
        }
    }

    /// A crash is the end of a flight like any other: he is asked what next, and what is lit is to try again. Nobody is asked who only
    /// flies about.
    #[test]
    fn a_crash_leads_somewhere() {
        let open = || {
            let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
            app.set_shape((1_920, 1_080));
            app.open_front();
            app
        };
        let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        let mut time = 0.0;
        let mut wait = |app: &mut App, seconds: f64, input: DeviceInput| {
            for i in 0..(seconds * 60.0) as usize {
                time += 1.0 / 60.0;
                app.advance(time, &if i == 0 { input } else { pad });
            }
        };
        let fall = |app: &mut App| app.flight.crashed = Some(0.0);
        let mut app = open();
        wait(&mut app, 0.1, pad);
        // The day's flight, over whatever land there is.
        app.fly_to(Go::About, &pad);
        app.daily = true;
        wait(&mut app, 1.0, pad);
        fall(&mut app);
        wait(&mut app, 6.0, pad);
        let lines = |app: &App| app.told().into_iter().map(|t| (t.name, t.lit)).collect::<Vec<_>>();
        assert_eq!(app.page(), Page::Front);
        assert!(lines(&app).contains(&("again".into(), true)) && lines(&app).len() >= 3, "{:?}", lines(&app));
        wait(&mut app, 0.5, DeviceInput { buttons: button::A, pressed: button::A, ..pad });
        assert!(app.page() == Page::Flying && app.flight.crashed.is_none());
        let mut app = open();
        app.fly_to(Go::About, &pad);
        wait(&mut app, 1.0, pad);
        fall(&mut app);
        wait(&mut app, 6.0, pad);
        assert!(app.page() == Page::Flying && app.flight.crashed.is_none(), "he flies on");
    }
}
