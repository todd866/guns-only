//! Backing up a C-17. One drives and sees nothing; one stands on the open ramp and talks. Everybody looks at the same
//! picture, which is his, so the pilot's left is on the right of it.
//!
//! The rules are those of the public C-17 operating manual (docs/game/facts.md): he talks all the time; "stop" means
//! now; if he goes quiet, it stops; and nothing comes within twenty-five feet of anything.

pub mod body;
pub mod crew;
pub mod guest;
pub mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod spots;

use crate::glass::{Glass, under};
use crate::hands::Order;
use crate::land::Land;
use crate::menu::Reader;
use crate::scene::voice::Voice;
use crate::scene::words::Words;
use body::{Body, Drive, GENTLY, Part, Thing, room};
use crew::{Caller, Seen};
use guns_core::math::{lag, lerp};
use guns_core::units::{FT, deg};
use guns_core::{DT, Device, DeviceInput, Frame, button, key, JetFrame, JetId, JetKind, Quat, Side, v3};
use guns_render::Camera;
use guns_render::land::Visitor;
use spots::{GOES, ground};

/// Nearest to anything, metres, and how long it goes on after the last word, seconds.
pub const RULE: f64 = 25.0 * FT;
pub const SILENCE: f64 = 4.0;
/// After "stop" the pilot has this long to do something about it before it is done for him.
const REACTS: f64 = 1.6;
/// Close enough to the mark to be there, metres.
const THERE: f64 = 7.0;
/// What the first word of a turn asks for, and each one after it, degrees.
const TURN: f64 = 14.0;
const STEP: f64 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Back,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    One,
    Four,
    More,
    Less,
    Straight,
    Stop,
    /// How far, and nothing else.
    Feet,
    Count(u32),
    Cart,
}

/// What whoever is on the ramp does: where he looks, and what he says, for one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    pub look: Look,
    pub say: Option<Word>,
    /// To one side: which words that takes depends on what was said before. -1 is towards number one.
    pub toward: i8,
    /// How much room there is where he is looking.
    pub tell: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Orders {
    pub drive: Drive,
    pub ask: Ask,
}

/// Who does each job: a person, or the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crew {
    Drives,
    OnTheRamp,
    Both,
}

impl Crew {
    pub const ALL: [Crew; 3] = [Crew::Drives, Crew::OnTheRamp, Crew::Both];
    pub fn drives(self) -> bool {
        self != Crew::OnTheRamp
    }
    pub fn talks(self) -> bool {
        self != Crew::Drives
    }
}

/// How one go went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Went {
    pub go: usize,
    /// The nearest anything came, metres: what, and which part of it.
    pub nearest: (f64, &'static str, Part),
    /// The main wheels from the mark, short of it and right of it, metres.
    pub off: [f64; 2],
    /// How far it went on after "stop".
    pub ran_on: f64,
    /// Times it stopped because nobody was talking.
    pub silences: u32,
    /// The ramp touched the ground.
    pub sat: bool,
    pub cart: bool,
}

impl Went {
    pub fn touched(&self) -> bool {
        self.nearest.0 <= 0.0
    }
    pub fn kept_the_rule(&self) -> bool {
        self.nearest.0 >= RULE && !self.sat
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Who is who.
    Choosing,
    Backing,
    /// One go is over, and its numbers are up.
    Over,
    /// All three.
    Done,
}

pub struct Back {
    pub crew: Crew,
    pub stage: Stage,
    pub lit: usize,
    pub go: usize,
    pub body: Body,
    pub voice: Voice,
    pub went: Vec<Went>,
    pub time: f64,
    /// He has said that it may move, and has not said stop.
    pub cleared: bool,
    /// The pilot has his foot on the brake.
    pub braked: bool,
    /// The turn that was asked for, degrees, right of straight.
    pub told: f64,
    pub look: Look,
    /// Seconds since the last word was finished.
    pub silent: f64,
    talks_for: f64,
    /// It stopped by itself, because nobody was talking.
    pub nobody: bool,
    stop: Option<(f64, f64)>,
    now: Went,
    still: f64,
    /// Seconds since it touched something, while the picture still shakes.
    pub bump: Option<f64>,
    things: Vec<Thing>,
    pub visitors: Vec<Visitor>,
    caller: Caller,
    /// Where the eye is between the wings, for the picture alone.
    turned: f64,
    pub hands: hands::Hands,
    orders: Orders,
    reader: Reader,
    /// How far it has been this time.
    ran: f64,
}

fn fresh(go: usize) -> Went {
    Went { go, nearest: (f64::MAX, "", Part::Tail), off: [0.0; 2], ran_on: 0.0, silences: 0, sat: false, cart: false }
}

impl Default for Back {
    fn default() -> Back {
        Back::new(Crew::Drives, Stage::Choosing)
    }
}

impl Back {
    pub fn new(crew: Crew, stage: Stage) -> Back {
        let mut back = Back {
            crew,
            stage,
            lit: 0,
            go: 0,
            body: GOES[0].begin(),
            voice: Voice::with(Words::of(include_str!("words.txt"))),
            went: Vec::new(),
            time: 0.0,
            cleared: false,
            braked: true,
            told: 0.0,
            look: Look::Back,
            silent: 0.0,
            talks_for: 0.0,
            nobody: false,
            stop: None,
            now: fresh(0),
            still: 0.0,
            bump: None,
            things: Vec::new(),
            visitors: Vec::new(),
            caller: Caller::default(),
            turned: 0.0,
            hands: hands::Hands::default(),
            orders: Orders::default(),
            reader: Reader::default(),
            ran: 0.0,
        };
        back.begin(0);
        back
    }

    /// The beginning of a go.
    pub fn begin(&mut self, go: usize) {
        self.go = go;
        self.body = GOES[go].begin();
        self.things = GOES[go].things();
        self.visitors = GOES[go].visitors();
        (self.cleared, self.braked, self.nobody) = (false, true, false);
        (self.told, self.silent, self.talks_for, self.still, self.ran) = (0.0, 0.0, 0.0, 0.0, 0.0);
        (self.look, self.stop, self.bump, self.now) = (Look::Back, None, None, fresh(go));
        self.caller = Caller::default();
        self.voice.hush();
    }

    pub fn start(&mut self, crew: Crew) {
        self.crew = crew;
        self.stage = Stage::Backing;
        self.went.clear();
        self.begin(0);
    }

    /// Go on from the numbers: the next one, or the same again.
    pub fn go_on(&mut self, again: bool) {
        match self.stage {
            Stage::Over => {
                if again {
                    self.went.pop();
                }
                let next = self.go + usize::from(!again);
                if next < GOES.len() {
                    self.stage = Stage::Backing;
                    self.begin(next);
                } else {
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => self.start(self.crew),
            _ => {}
        }
    }

    /// The controls, once for each picture. `other` is the second person's; two on one keyboard have none.
    pub fn read(&mut self, input: &DeviceInput, other: Option<&DeviceInput>, wide: f32, glass: Option<Glass>) -> Vec<Order> {
        let device = Device::from_u32(input.device);
        let touch = device == Device::Touch && input.pressed & button::A != 0;
        // Fingers have the corner for the menu, and everything else is for the job.
        let corner = touch && input.touch[0] < -0.72 && input.touch[1] > 0.70;
        let on = |areas: &[[f32; 4]]| areas.iter().position(|a| touch && under(a, wide, input));
        if corner || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if self.stage != Stage::Backing {
            let again = input.pressed & (button::X | button::PLAY_PAUSE) != 0 || input.keys_pressed & key::R != 0;
            let p = self.reader.read(&DeviceInput { pressed: input.pressed & !button::PLAY_PAUSE, ..*input });
            if self.stage == Stage::Choosing {
                self.lit = if p.down { (self.lit + 1).min(2) } else if p.up { self.lit.saturating_sub(1) } else { self.lit };
                let finger = on(&page::choices(wide, glass));
                self.lit = finger.unwrap_or(self.lit);
                if p.choose && (device != Device::Touch || finger.is_some()) {
                    self.start(Crew::ALL[self.lit]);
                }
            } else if p.choose || again {
                // The button that comes to hand repeats a bad one and leaves a good one.
                let good = self.stage == Stage::Done || self.last().is_some_and(Went::kept_the_rule);
                self.go_on(good == again && self.stage == Stage::Over);
            }
            return Vec::new();
        }
        let both = self.crew == Crew::Both;
        let driver = self.hands.drive(0, input);
        let mut asker = self.hands.ask(usize::from(both), if both { other.unwrap_or(input) } else { input });
        if touch {
            asker.say = None;
            (asker.say, asker.toward) = match on(&page::pads(wide, glass)) {
                Some(0) => (None, 1),
                Some(1) => (Some(Word::Straight), 0),
                Some(2) => (Some(Word::Stop), 0),
                Some(3) => (None, -1),
                _ => (None, 0),
            };
        }
        // A press lasts until a tick has seen it.
        let before = self.orders;
        self.orders = Orders {
            drive: if self.crew.drives() { Drive { press: driver.press || before.drive.press, ..driver } } else { Drive::default() },
            ask: if asker.say.is_some() || asker.toward != 0 { asker } else { Ask { look: asker.look, ..before.ask } },
        };
        Vec::new()
    }

    /// Nobody has the controls. Whatever was held is let go.
    pub fn rest(&mut self) {
        self.orders = Orders { drive: Drive { press: self.orders.drive.press, ..Default::default() }, ask: Ask { look: Look::Back, ..self.orders.ask } };
    }

    pub fn tick(&mut self) {
        let orders = self.orders;
        self.step(&orders);
        self.orders.drive.press = false;
        (self.orders.ask.say, self.orders.ask.toward) = (None, 0);
    }

    /// How far the nose wheel is from there, in tenths of what it can turn: nothing when it is near enough.
    pub(crate) fn wheel_off(&self, wanted: f64) -> f64 {
        (wanted - self.body.wheel) / 4.0
    }

    pub fn room(&self, part: Part) -> f64 {
        room(&self.body, part, &self.things).map_or(f64::MAX, |r| r.0)
    }

    /// Say it, now. It is true, and it counts as talking.
    fn say(&mut self, word: Word) {
        let count;
        let mark = GOES[self.go].off(&self.body).0[0].max(0.0);
        let (moment, n) = match word {
            Word::Straight if !self.cleared && self.stop.is_none() && self.told == 0.0 && !self.nobody => ("clear", None),
            Word::Straight => ("straight", Some(mark)),
            Word::One => ("one", None),
            Word::Four => ("four", None),
            Word::More => ("more", None),
            Word::Less => ("less", None),
            Word::Stop => ("stop", None),
            Word::Feet => ("feet", Some(mark)),
            Word::Cart => ("cart", None),
            Word::Count(n) => {
                count = page::feet_in_words(n);
                self.talks_for = self.voice.now("feet", &[], &count, n < 5);
                self.silent = 0.0;
                return;
            }
        };
        self.talks_for = self.voice.now(moment, &[], &n.map(|m| page::feet_in_words(page::spoken(m))).unwrap_or_default(), false);
        self.silent = 0.0;
        match word {
            Word::Stop => {
                if !self.body.stopped() {
                    self.stop = Some((0.0, 0.0));
                }
                self.cleared = false;
            }
            Word::Cart => {}
            _ => {
                self.cleared = true;
                self.nobody = false;
                self.stop = None;
            }
        }
    }

    /// What he sees on that side, said when he turns to look.
    fn report(&mut self, look: Look) {
        let (part, moment) = match look {
            Look::Left => (Part::Left, "left"),
            Look::Right => (Part::Right, "right"),
            Look::Back => (Part::Tail, "tail"),
        };
        let room = self.room(part);
        let facts: &[&str] = if room > 45.0 { &["clear"] } else if room < 40.0 * FT { &["near"] } else { &[] };
        self.talks_for = self.voice.now(moment, facts, &page::feet_in_words(page::spoken(room)), false);
        self.silent = 0.0;
    }

    fn talk(&mut self, ask: &Ask) {
        if ask.look != self.look {
            self.look = ask.look;
            if ask.look != Look::Back || self.crew.talks() {
                self.report(ask.look);
            }
        }
        if ask.tell {
            self.report(self.look);
        }
        // The same button again is more of the same, and the other one is less of it.
        let side = f64::from(ask.toward);
        let word = ask.say.or(match ask.toward {
            0 => None,
            _ if self.told * side > 0.0 => Some(Word::More),
            _ if self.told * side < 0.0 => Some(Word::Less),
            -1 => Some(Word::One),
            _ => Some(Word::Four),
        });
        let Some(word) = word else { return };
        let way = self.told.signum();
        let turn = match word {
            Word::One => -TURN,
            Word::Four => TURN,
            Word::More if self.told != 0.0 => way * (self.told.abs() + STEP).min(38.0),
            Word::Less if self.told != 0.0 => way * (self.told.abs() - STEP).max(0.0),
            Word::More | Word::Less => return,
            Word::Straight => 0.0,
            _ => self.told,
        };
        self.say(word);
        self.told = turn;
    }

    /// One tick. Same orders, same ticks, same bump.
    pub fn step(&mut self, orders: &Orders) {
        self.time += DT;
        self.voice.step(DT);
        if let Some(t) = &mut self.bump {
            *t += DT;
        }
        if self.stage != Stage::Backing {
            // It rocks to a rest behind the numbers.
            self.body.step(self.body.wheel, 0.0, 1.0);
            return;
        }
        self.silent += DT;
        let rooms = [Part::Left, Part::Tail, Part::Right].map(|p| room(&self.body, p, &self.things));
        let off = GOES[self.go].off(&self.body);
        let ask = if self.crew.talks() {
            orders.ask
        } else {
            let seen = Seen { body: &self.body, off, told: self.told, held: !self.cleared, room: rooms.map(|r| r.map_or(f64::MAX, |r| r.0)), cart: GOES[self.go].cart };
            self.caller.step(&seen)
        };
        self.talk(&ask);
        self.drive(&orders.drive);
        self.watch(rooms, off);
    }

    fn drive(&mut self, by_hand: &Drive) {
        let moving = !self.body.stopped();
        // The two rules. Nobody is asked.
        if moving && self.cleared && self.silent > self.talks_for + SILENCE {
            (self.cleared, self.nobody) = (false, true);
            self.now.silences += 1;
            self.brakes();
        }
        if let Some((since, far)) = &mut self.stop {
            *since += DT;
            *far -= self.body.speed * DT;
            self.now.ran_on = self.now.ran_on.max(*far);
            if *since > REACTS && moving && !self.braked {
                self.brakes();
            }
        }
        let mut drive = *by_hand;
        if !self.crew.drives() {
            // He does exactly what he is told.
            drive = Drive { steer: self.told / body::MOST_TURN, press: self.braked == self.cleared, ..Default::default() };
        }
        // A foot that has stopped it stays on, and a push on the lever takes it off.
        self.braked |= drive.brake > 0.3 && !moving;
        drive.press |= self.braked && self.cleared && drive.more > 0.3;
        if drive.press {
            if !self.braked {
                self.brakes();
            } else if self.cleared {
                self.braked = false;
                self.voice.now("backing", &[], "", false);
            }
        }
        let brake = drive.brake.max(if self.braked { GENTLY } else { 0.0 });
        self.body.step(drive.steer * body::MOST_TURN, drive.more, brake);
    }

    fn brakes(&mut self) {
        if !self.braked && !self.body.stopped() {
            self.voice.now("stopping", &[], "", false);
        }
        self.braked = true;
    }

    fn watch(&mut self, rooms: [Option<(f64, &'static str)>; 3], off: ([f64; 2], f64)) {
        for (part, room) in [Part::Left, Part::Tail, Part::Right].into_iter().zip(rooms) {
            if let Some((far, what)) = room.filter(|r| r.0 < self.now.nearest.0) {
                self.now.nearest = (far, what, part);
            }
        }
        self.now.sat |= self.body.tip > body::TOUCHES;
        self.now.cart = rooms.iter().flatten().any(|r| r.1 == "the light cart" && r.0 < 16.0);
        self.now.off = off.0;
        let touched = self.now.touched() && self.bump.is_none();
        if touched {
            self.body.jolt();
            self.bump = Some(0.0);
        }
        self.still = if self.body.stopped() && self.braked { self.still + DT } else { 0.0 };
        // Stopped because somebody said so, where there is nothing more to be done.
        let there = off.0[0] < THERE || self.now.cart;
        if touched || self.still > 1.8 && there && !self.cleared && self.ran > 1.0 || self.now.sat && self.body.stopped() && self.still > 1.2 {
            self.went.push(self.now);
            self.stage = Stage::Over;
        }
        self.ran -= self.body.speed * DT;
    }

    pub fn last(&self) -> Option<&Went> {
        self.went.last()
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        let floor = ground(land, self.body.at).y;
        let (pos, att) = self.body.pose(floor);
        let mut player = JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::OpenAirlifter,
            pos,
            vel: att.forward() * self.body.speed,
            att,
            agl: body::STANDS,
            tas: self.body.speed.abs(),
            power: 0.12 + 0.2 * self.body.push,
            on_ground: true,
            ..Default::default()
        };
        player.surfaces.gear = 1.0;
        Frame { time: self.time, player, others: GOES[self.go].others(land), ..Default::default() }
    }

    /// The eye goes over in its own time, once for each picture.
    pub fn follow(&mut self, dt: f64) {
        let to = match self.look {
            Look::Back => 0.0,
            Look::Left => -1.0,
            Look::Right => 1.0,
        };
        self.turned += (to - self.turned) * lag(dt, 0.28);
    }

    /// Standing on the ramp. To see a wing he goes to the side and leans out.
    pub fn camera(&self, aircraft: &JetFrame) -> Camera {
        let (t, side) = (self.turned.abs(), self.turned.signum());
        let shake = self.bump.map_or(0.0, |t| 0.05 * guns_core::math::exp(-4.0 * t) * guns_core::math::sin(38.0 * t));
        let eye = v3(side * lerp(0.0, 2.95, t), lerp(-1.05, -1.0, t) + shake, lerp(-11.6, -15.9, t));
        let att = aircraft.att * Quat::from_heading_pitch_bank(deg(180.0 - 98.0 * self.turned), deg(lerp(-6.0, -2.0, t)), shake * 0.4);
        Camera { eye: aircraft.pos + aircraft.att.rotate(eye), att, fov_y: deg(58.0), near: 0.05 }
    }
}
