//! The game on a phone: thumbs on the glass as the app reports them, through what guns_frame does with them and no further,
//! since there is no display here. From opening it to a finished fight.

use guns::abi::Axes;
use guns::glass::{AWAY, On, Phase, Phone as Glass, Sheet, Touch};
use guns_app::duel::End;
use guns_app::mission::Stage;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Buttons, Land, Page, Plain, Terrain};
use guns_core::math::{cos, sin};
use guns_core::units::{deg, to_deg};
use guns_core::{Device, DeviceInput, Held, button};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

/// Phones held sideways, in points: across, down, and what the notch takes off one end. The home bar takes 21 along the bottom.
const PHONES: [(f32, f32, f32); 3] = [(844.0, 390.0, 47.0), (874.0, 402.0, 59.0), (956.0, 440.0, 62.0)];
/// The least a finger can take for certain, in points.
const FINGER: f32 = 44.0;
/// The least that words to choose by are written in on a phone, in points.
const READ: f32 = 11.0;
const STEP: f64 = 1.0 / 60.0;
/// Pixels in a point of the picture.
const PIXELS: f32 = 3.0;
const EVERY: [Buttons; 9] = [Buttons::None, Buttons::Speed, Buttons::Power, Buttons::GoAround, Buttons::Height, Buttons::Lever, Buttons::Tilted, Buttons::TiltedHelicopter, Buttons::Fight];

/// Every phone, the notch at each end and as a browser says it (kept clear at both).
fn sheets() -> Vec<Sheet> {
    PHONES.iter().flat_map(|&(wide, tall, notch)| [[notch, 0.0, 0.0, 21.0], [0.0, 0.0, notch, 21.0], [notch, 0.0, notch, 21.0]].map(|edges| Sheet { wide, tall, edges })).collect()
}

/// The least and the most of what has been on every picture so far.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// The least height of a line of any list, in points.
    line: f32,
    /// Of anything to press that the page draws for a thumb.
    press: f32,
    /// Of the letters in any list.
    text: f32,
    /// How far a line, a word or one of the page's controls has reached into what the notch and the home bar need, in points.
    beyond: f32,
    lists: u32,
}

/// One phone in somebody's hands, and the thumbs on it.
struct Thumbs {
    app: App,
    glass: Glass,
    sheet: Sheet,
    time: f64,
    /// Another clock, for when a finger moved.
    felt: f64,
    flying: Option<u32>,
    looking: Option<u32>,
    round: [Option<u32>; 2],
    next: u32,
    /// Controllers that are connected, as the app reports them.
    pads: Vec<Held>,
    seen: Seen,
}

impl Thumbs {
    /// Opens it over some land, as the app does, with what was kept from the last visit.
    fn open(land: Box<dyn Land>, sheet: Sheet, saved: &str, front: bool) -> Thumbs {
        let mut app = App::new(land, saved.as_bytes(), false);
        app.set_shape(((sheet.wide * PIXELS) as u32, (sheet.tall * PIXELS) as u32));
        app.set_far(false);
        if front {
            app.open_front();
        }
        let mut glass = Glass::default();
        glass.is_a_phone();
        glass.lay(sheet);
        Thumbs {
            app,
            glass,
            sheet,
            time: 1_000.0,
            felt: 1_000.0,
            flying: None,
            looking: None,
            round: [None; 2],
            next: 0,
            pads: Vec::new(),
            seen: Seen { line: f32::MAX, press: f32::MAX, text: f32::MAX, beyond: 0.0, lists: 0 },
        }
    }

    /// Somebody who has had the first flight, where the game opens.
    fn player(sheet: Sheet) -> Thumbs {
        Thumbs::open(Box::new(LAND.clone()), sheet, "over alaska-day\nbegun yes\nlandings 5\n", true)
    }

    /// The same, flying about with what else was kept.
    fn about(sheet: Sheet, kept: &str) -> Thumbs {
        let mut t = Thumbs::open(Box::new(LAND.clone()), sheet, &format!("over alaska-day\nbegun yes\nlandings 5\n{kept}"), false);
        t.app.fly_free();
        t
    }

    fn pixels(&self) -> (u32, u32) {
        ((self.sheet.wide * PIXELS) as u32, (self.sheet.tall * PIXELS) as u32)
    }

    /// Overlay units in a point of this glass.
    fn unit(&self) -> f32 {
        1080.0 / self.sheet.tall
    }

    fn touch(&mut self, finger: u32, phase: Phase, on: On, x: f32, y: f32) {
        self.glass.touch(&mut self.app, Touch { finger, phase, on, x, y, time: self.felt });
    }

    fn down(&mut self, on: On, x: f32, y: f32) -> u32 {
        self.next += 1;
        self.touch(self.next, Phase::Down, on, x, y);
        self.next
    }

    /// A finger came down and went up in one place, in under a tenth of a second.
    fn tap(&mut self, x: f32, y: f32) {
        let finger = self.down(On::Picture, x, y);
        self.felt += 0.08;
        self.touch(finger, Phase::Up, On::Picture, x, y);
        self.pictures(3);
    }

    /// The same where -1..1 across the glass and up it says.
    fn tap_at(&mut self, across: f32, up: f32) {
        self.tap((across + 1.0) * 0.5 * self.sheet.wide, (1.0 - up) * 0.5 * self.sheet.tall);
    }

    /// The phone opens in the fight. Return through the pause menu
    /// before exercising the front page's dogfight button.
    fn start_fight(&mut self) {
        self.tap_at(0.,0.);
        assert_eq!(self.app.page(), Page::Paused);
        self.line("end");
        self.pictures(2);
        assert_eq!(self.app.page(), Page::Front);
        self.line("dogfight");
    }

    /// Out of settings to the pause page: a tap beside the page, as often as there is a page behind the one that is open.
    fn out(&mut self) {
        for _ in 0..3 {
            if self.names().iter().any(|n| n == "comfort") {
                return;
            }
            let [across, up] = guns_app::App::BESIDE;
            self.tap_at(across, up);
        }
        panic!("no pause page behind: {:?}", self.names());
    }
    /// Chooses a line of whatever list is open: see `App::told`.
    fn line(&mut self, name: &str) {
        // A tap on each page on the way: some lines are in settings now.
        let taps = self.app.taps(name);
        for [across, up] in taps {
            self.tap_at(across, up);
        }
    }

    fn names(&self) -> Vec<String> {
        self.app.told().iter().map(|t| t.name.clone()).collect()
    }

    fn pictures(&mut self, n: u32) {
        for _ in 0..n {
            self.picture();
        }
    }

    /// One picture, through what guns_frame does with the glass and the controllers, and a look at what is on it.
    fn picture(&mut self) {
        self.time += STEP;
        self.felt = self.felt.max(self.time);
        let (held, _) = self.glass.held(&mut self.app, &self.pads);
        self.app.advance_all(self.time, &held);
        self.look();
    }

    fn look(&mut self) {
        let (u, edges) = (self.unit(), self.sheet.edges);
        let Sheet { wide, tall, .. } = self.sheet;
        // A box, as left, top, right and bottom in points.
        let points = |[l, t, r, b]: [f32; 4]| [l / u, t / u, r / u, b / u];
        let beyond = |[l, t, r, b]: [f32; 4], seen: &mut Seen| {
            seen.beyond = seen.beyond.max(edges[0] - l).max(edges[1] - t).max(r - (wide - edges[2])).max(b - (tall - edges[3]));
        };
        // No word is drawn under the notch or over the home bar.
        let overlay = self.app.overlay(self.pixels());
        if !overlay.is_empty() {
            beyond(overlay.text_bounds().map(|v| v / PIXELS), &mut self.seen);
        }
        let told = self.app.told();
        if !told.is_empty() {
            self.seen.lists += 1;
            if overlay.smallest_text() > 0.0 {
                self.seen.text = self.seen.text.min(overlay.smallest_text() / PIXELS);
            }
        }
        for told in told.iter().filter_map(|t| t.area) {
            let rect = points(told);
            self.seen.line = self.seen.line.min(rect[3] - rect[1]);
            beyond(rect, &mut self.seen);
        }
        let said = self.glass.layout(&self.app);
        for rect in [said.slower, said.faster, said.view, said.wheels, said.centre, said.lever, said.brake] {
            if rect != AWAY {
                self.seen.press = self.seen.press.min(rect[2]).min(rect[3]);
                beyond(rect, &mut self.seen);
            }
        }
    }

    /// Fly like this until it is so, or for this long.
    fn until(&mut self, what: &str, seconds: f64, mut done: impl FnMut(&Thumbs) -> bool) {
        for _ in 0..(seconds / STEP) as u32 {
            if done(self) {
                return;
            }
            self.picture();
        }
        panic!("{what}: {:?} {:?}", self.app.page(), self.app.frame().approach);
    }

    /// Every scripted finger lifts, as the system would take them: nothing comes of it.
    fn rest(&mut self) {
        for (on, finger) in [(On::Picture, self.flying.take()), (On::Picture, self.looking.take()), (On::Slower, self.round[0].take()), (On::Faster, self.round[1].take())] {
            if let Some(finger) = finger {
                self.touch(finger, Phase::Lost, on, 0.0, 0.0);
            }
        }
    }

    /// The stick is a thumb that comes down where nothing is and slides: 72 points is all the way. One that only rests has slid
    /// and come back, as a resting thumb has.
    fn slide(&mut self, finger: Option<u32>, [x, y]: [f32; 2], at: [f32; 2]) -> Option<u32> {
        if let Some(finger) = finger {
            self.touch(finger, Phase::Lost, On::Picture, at[0], at[1]);
        }
        // Down again where it began, so that it is never more than all the way from there.
        let finger = self.down(On::Picture, at[0], at[1]);
        let far = (x * x + y * y).sqrt();
        if far == 0.0 {
            self.touch(finger, Phase::Move, On::Picture, at[0] + 5.0, at[1]);
            self.touch(finger, Phase::Move, On::Picture, at[0], at[1]);
        } else {
            let most = far.min(1.0);
            self.touch(finger, Phase::Move, On::Picture, at[0] + x / far * most * 70.0, at[1] - y / far * most * 70.0);
        }
        Some(finger)
    }

    /// Does what a scripted player asks of its hands with real thumbs on the glass.
    fn play(&mut self, wants: &DeviceInput) {
        let (wide, tall) = (self.sheet.wide, self.sheet.tall);
        self.flying = if wants.touching != 0 { self.slide(self.flying, wants.left, [wide * 0.25, tall * 0.6]) } else { self.flying.take() };
        self.looking = if wants.right[0] != 0.0 { self.slide(self.looking, [wants.right[0], 0.0], [wide * 0.6, tall * 0.35]) } else { self.looking.take() };
        for (way, on) in [On::Slower, On::Faster].into_iter().enumerate() {
            let held = wants.triggers[way] > 0.5;
            if held != self.round[way].is_some() {
                self.round[way] = if held {
                    Some(self.down(on, 0.0, 0.0))
                } else {
                    let finger = self.round[way].take().unwrap();
                    self.touch(finger, Phase::Up, on, 0.0, 0.0);
                    None
                };
            }
        }
        if wants.pressed & button::A != 0 {
            self.tap_at(wants.touch[0], wants.touch[1]);
        }
    }

    /// What the phone's motion sensors say, as often as they say it.
    fn lean(&mut self, time: f64, held: &Axes, turned: f64) {
        self.glass.feel(&mut self.app, time, held, turned);
    }

    fn bank(&self) -> f64 {
        let (_, _, bank) = self.app.frame().player.att.heading_pitch_bank();
        to_deg(bank)
    }

    fn climb(&self) -> f64 {
        to_deg(self.app.frame().player.vel.elevation())
    }

    /// One fight, flown by a scripted player with its thumbs on the glass, until it is over. How its last round ended, or nothing if
    /// the jet did not last.
    fn fight(&mut self, skill: Skill) -> Option<End> {
        let mut player = Player::new(Device::Touch, skill);
        for _ in 0..(125.0 / STEP) as u32 {
            if self.app.run().is_none_or(|r| r.stage == Stage::Done) {
                self.rest();
                return self.app.run().and_then(|r| r.duel()).and_then(|d| d.round.ended);
            }
            let wants = player.input(&self.app, STEP);
            self.play(&wants);
            self.picture();
            if !self.app.frame().player.alive {
                self.rest();
                return None;
            }
        }
        panic!("the fight is not over: {:?}", self.app.run().and_then(|r| r.duel()).map(|d| d.round));
    }

    /// The press after the result: on the button the game has there for another go.
    fn again(&mut self) {
        let [across, up] = self.app.pressed_at(0).expect("a button under the result");
        self.pictures(45);
        self.tap_at(across, up);
    }
}

/// How a phone is held, as its motion sensors say it, for a picture whose edges point as the rows of `picture` say
/// (east, north and up; columns right, top and out of the glass), turned `turned` degrees anticlockwise from the phone's
/// upright axes, when the sensors' own north lies `heading` round from the true one.
fn axes(picture: [[f64; 3]; 3], turned: f64, heading: f64) -> Axes {
    let (st, ct) = (sin(deg(turned)), cos(deg(turned)));
    let m = picture.map(|[x, y, z]| [ct * x + st * y, ct * y - st * x, z]);
    // Their x is their north, and their y is at a right angle to it, anticlockwise.
    let (s, c) = (sin(deg(heading)), cos(deg(heading)));
    let at = |[e, n, u]: [f64; 3]| [e * s + n * c, n * s - e * c, u].map(|v| v as f32);
    Axes { right: at([m[0][0], m[1][0], m[2][0]]), top: at([m[0][1], m[1][1], m[2][1]]), out: at([m[0][2], m[1][2], m[2][2]]) }
}

/// A phone turned from how `held` has it, about its own edges: right edge down by `right`, top edge toward whoever holds it by
/// `back`, and round like a wheel to the right.
fn tipped(held: [[f64; 3]; 3], right: f64, back: f64, wheel: f64) -> [[f64; 3]; 3] {
    // Column i goes toward column j.
    let turn = |m: [[f64; 3]; 3], i: usize, j: usize, a: f64| {
        m.map(|row| {
            let mut out = row;
            out[i] = row[i] * cos(a) + row[j] * sin(a);
            out[j] = row[j] * cos(a) - row[i] * sin(a);
            out
        })
    };
    // Right goes into the glass, top comes out of it, and right goes down the picture.
    let m = turn(held, 0, 2, -deg(right));
    let m = turn(m, 1, 2, deg(back));
    turn(m, 0, 1, -deg(wheel))
}

/// The dogfight, from where the game opens to a fight that is finished, on every phone both ways up: every line a finger's worth,
/// and no word, line or control under the notch or over the home bar.
#[test]
fn a_thumb_opens_the_dogfight_and_flies_it_to_the_end() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        assert_eq!(t.app.page(), Page::Flying, "{sheet:?}");
        assert!(t.app.dogfight().phase.is_on());
        t.tap_at(0.0, 0.0);
        assert_eq!(t.app.page(), Page::Paused);
        t.line("end");
        t.pictures(2);
        assert_eq!(t.app.page(), Page::Front);
        assert_eq!(t.names()[0], "dogfight");
        let Seen { line, text, beyond, lists, .. } = t.seen;
        assert!(line >= FINGER && text >= READ && beyond <= 0.0 && lists > 0, "{sheet:?}: lines {line}, letters {text}, into the edges {beyond}");
        let door = (line, text);
        assert_eq!(t.names()[0], "dogfight");
        // Verify the front door opens cleanly; then fly the no-guns camera duel from LEARN by thumb.
        t.line("else");
        for name in ["learn", "alaska-halo"] {
            t.pictures(2);
            t.line(name);
        }
        assert!(t.app.run().is_some_and(|r| r.duel().is_some()), "{sheet:?} {:?}", t.app.page());
        t.pictures(5);
        assert_eq!((t.app.page(), t.app.device()), (Page::Flying, Device::Touch));
        assert!(t.app.buttons() != Buttons::None, "{sheet:?}: the page has something under its thumbs in the fight");
        // Flown by thumb until it is over, and however many rounds it takes, the player's by the third.
        let mut ends = Vec::new();
        let mut won = 0;
        for round in 0..4 {
            let end = t.fight(Skill::Regular);
            ends.push(end);
            assert!(t.app.page() == Page::Viewing && t.app.run().is_some_and(|r| r.stage == Stage::Done), "{sheet:?}: {ends:?}");
            // Under the results there are buttons to press: each a finger's worth, and clear of the edges.
            let u = t.unit();
            let boxes = (0..8).filter_map(|i| t.app.pressed_box(i)).collect::<Vec<_>>();
            assert!(boxes.len() >= 2, "{sheet:?}");
            for [l, top, r, b] in boxes {
                let (l, top, r, b) = (l / u, top / u, r / u, b / u);
                assert!(r - l >= FINGER && b - top >= FINGER && l >= sheet.edges[0] && r <= sheet.wide - sheet.edges[2] && b <= sheet.tall - sheet.edges[3], "{sheet:?}: {l} {top} {r} {b}");
            }
            won += usize::from(end == Some(End::Held(0)));
            if won > 2 || round == 3 {
                break;
            }
            t.again();
            assert!(t.app.page() == Page::Flying && t.app.run().is_some_and(|r| r.stage == Stage::Fly), "{sheet:?}: one press and it is on again");
        }
        println!("{sheet:?}: the door's lines and letters {door:?}; {ends:?}; the least to press {:?}; the least letters in flight {:.1}", t.seen.press, 16.0 * sheet.tall / 1080.0);
        assert!(won > 2 && t.app.run().is_some_and(|r| r.duel().is_some_and(|d| d.won > 2)), "{sheet:?}: {ends:?}");
        let Seen { line, press, beyond, .. } = t.seen;
        assert!(line >= FINGER && press >= FINGER && beyond <= 0.0, "{sheet:?}: lines {line}, to press {press}, into the edges {beyond}");
    }
}

/// A newcomer can fly immediately and still reach the camera duel.
#[test]
fn a_newcomer_gets_to_the_dogfight_by_thumb() {
    for sheet in sheets() {
        let mut t = Thumbs::open(Box::new(Plain), sheet, "", true);
        t.pictures(60);
        assert_eq!(t.app.page(), Page::Flying);
        assert!(t.app.dogfight().phase.is_on());
        assert_eq!(t.app.dogfight().time, 0.0);
        assert!(!t.app.first_flight(), "{sheet:?}");
        // The menu by a tap, and by way of the main menu, from FLY AND MORE, the fight with Halo, which is over the other country.
        t.tap_at(0.0, 0.0);
        assert_eq!(t.app.page(), Page::Paused, "{sheet:?}");
        t.pictures(2);
        let Seen { line, text, beyond, .. } = t.seen;
        assert!(line >= FINGER && text >= READ && beyond <= 0.0, "{sheet:?}: the menu's lines {line}, letters {text}, into the edges {beyond}");
        for name in ["end", "else", "learn", "alaska-halo"] {
            t.pictures(2);
            t.line(name);
        }
        assert_eq!(t.app.page(), Page::Flying, "{sheet:?}");
        assert!(t.app.bound_for().is_some() && t.app.run().is_none_or(|r| r.duel().is_none()), "{sheet:?}: on the way, and flying on here");
        // The land has come, as the app brings it while the player flies on.
        t.pictures(5);
        t.app.land_arrives(Box::new(LAND.clone()));
        assert!(t.app.page() == Page::Flying && t.app.run().is_some_and(|r| r.duel().is_some()), "{sheet:?}");
        let end = t.fight(Skill::Regular);
        assert!(t.app.run().is_some_and(|r| r.stage == Stage::Done), "{sheet:?}: {end:?}");
        let Seen { line, press, beyond, .. } = t.seen;
        println!("{sheet:?}: {end:?}; the least line on the way {line}, the least to press {press}, into the edges {beyond}");
        assert!(line >= FINGER && press >= FINGER && beyond <= 0.0, "{sheet:?}: lines {line}, to press {press}, into the edges {beyond}");
    }
}

/// The page's controls: where a thumb falls with the phone held sideways, never less than a finger and never under the notch or the
/// home bar, none upon another. The game keeps the landing card clear of a round pair that stands within 66 points of half way
/// down at the right.
#[test]
fn the_controls_are_a_finger_full_and_clear_of_the_edges() {
    for sheet in sheets() {
        let Sheet { wide, tall, edges: [left, top, right, bottom] } = sheet;
        for buttons in EVERY {
            for at in [0.0, 0.3, 1.0] {
                let said = guns::glass::layout(sheet, buttons, at);
                assert_eq!(said.buttons, buttons);
                let there: Vec<_> = [said.slower, said.faster, said.view, said.wheels, said.centre, said.lever, said.brake].into_iter().filter(|r| *r != AWAY).collect();
                let count = match buttons {
                    Buttons::None => 0,
                    Buttons::GoAround => 1,
                    Buttons::Speed | Buttons::Power | Buttons::Height | Buttons::Lever => 2,
                    Buttons::TiltedHelicopter => 3,
                    Buttons::Tilted | Buttons::Fight => 4,
                };
                assert_eq!(there.len(), count, "{buttons:?}");
                assert_eq!(said.brake != AWAY, buttons == Buttons::Fight);
                for &[x, y, w, h] in &there {
                    assert!(w >= FINGER && h >= FINGER, "{sheet:?} {buttons:?}: {said:?}");
                    assert!(x >= left && y >= top && x + w <= wide - right && y + h <= tall - bottom, "{sheet:?} {buttons:?}: {said:?}");
                }
                for (i, a) in there.iter().enumerate() {
                    for b in &there[i + 1..] {
                        assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1], "{sheet:?} {said:?}");
                    }
                }
                if matches!(buttons, Buttons::Tilted | Buttons::TiltedHelicopter | Buttons::Fight) {
                    // The handle is on the line inside the lever: at its foot for 0, at its top for 1.
                    let [lx, ly, lw, lh] = said.lever;
                    let [tx, ty, tw, th] = said.track;
                    assert!(tx >= lx && tx + tw <= lx + lw && ty >= ly && ty + th <= ly + lh, "{said:?}");
                    let (across, middle) = (said.handle[0] + said.handle[2] * 0.5, said.handle[1] + said.handle[3] * 0.5);
                    assert!((middle - (ty + th * (1.0 - at as f32))).abs() < 0.01 && (across - (tx + tw * 0.5)).abs() < 0.01, "{said:?}");
                } else {
                    assert_eq!((said.lever, said.track, said.handle), (AWAY, AWAY, AWAY));
                }
                if said.faster != AWAY {
                    assert!((said.faster[0] + said.faster[2] - (wide - right - 10.0)).abs() < 0.01, "{said:?}");
                    let foot = if said.slower == AWAY { said.faster[1] + said.faster[3] } else { said.slower[1] + said.slower[3] };
                    assert!(said.faster[1] >= tall * 0.5 - 66.0 && foot <= tall * 0.5 + 66.0, "{sheet:?} {said:?}");
                }
            }
        }
    }
    let sheet = sheets()[0];
    let none = guns::glass::layout(sheet, Buttons::None, 0.5);
    assert!([none.slower, none.faster, none.view, none.wheels, none.centre, none.lever, none.track, none.handle, none.brake].iter().all(|r| *r == AWAY));
    for (buttons, word) in [(Buttons::None, ""), (Buttons::Speed, "SPEED"), (Buttons::Power, "POWER"), (Buttons::GoAround, "GO AROUND"), (Buttons::Height, "HEIGHT"), (Buttons::Lever, "POWER")] {
        assert_eq!(guns::glass::layout(sheet, buttons, 0.5).title.to_bytes(), word.as_bytes());
    }
}

/// What a thumb does, as on a page: the first slides and flies, a second looks round, a tap is a press where it was, the round pair
/// moves a lever that stays, and while the phone steers by being tilted a finger has the lever at the edge of the glass.
#[test]
fn a_thumb_is_the_stick_and_a_tap_is_a_press() {
    let sheet = sheets()[0];
    let mut t = Thumbs::about(sheet, "");
    t.pictures(30);
    assert_eq!(t.app.buttons(), Buttons::Lever);
    // Twelve points roll it slowly, fifty roll it further, and lifting lets go.
    let finger = t.down(On::Picture, 200.0, 250.0);
    t.touch(finger, Phase::Move, On::Picture, 212.0, 250.0);
    t.until("twelve points roll the jet", 6.0, |t| t.bank() > 3.0);
    t.touch(finger, Phase::Move, On::Picture, 250.0, 250.0);
    t.until("fifty roll it further", 4.0, |t| t.bank() > 35.0);
    t.touch(finger, Phase::Up, On::Picture, 250.0, 250.0);
    t.pictures(8);
    let banked = t.bank();
    t.pictures(15);
    assert!(banked > 30.0 && (t.bank() - banked).abs() < 6.0, "{banked} {}", t.bank());
    // And back the other way; down the glass is back, and it climbs; up is forward.
    let finger = t.down(On::Picture, 300.0, 250.0);
    t.touch(finger, Phase::Move, On::Picture, 255.0, 250.0);
    t.until("back the other way", 8.0, |t| t.bank() < 4.0);
    t.touch(finger, Phase::Up, On::Picture, 255.0, 250.0);
    t.pictures(40);
    let finger = t.down(On::Picture, 600.0, 250.0);
    t.touch(finger, Phase::Move, On::Picture, 600.0, 290.0);
    t.until("down the glass is back, and it climbs", 5.0, |t| t.climb() > deg(5.0));
    t.touch(finger, Phase::Move, On::Picture, 600.0, 205.0);
    t.until("up the glass is forward", 8.0, |t| t.climb() < 0.0);
    // A second thumb looks round, and neither opens the menu; it does not take over when the first lifts.
    let second = t.down(On::Picture, 300.0, 200.0);
    t.touch(second, Phase::Move, On::Picture, 360.0, 200.0);
    t.pictures(40);
    assert_eq!(t.app.page(), Page::Flying);
    t.touch(finger, Phase::Lost, On::Picture, 600.0, 205.0);
    t.pictures(5);
    assert_eq!(t.app.page(), Page::Flying);
    t.touch(second, Phase::Up, On::Picture, 360.0, 200.0);
    t.pictures(5);
    assert_eq!(t.app.page(), Page::Flying);

    // A finger that wanders is no tap, one held too long is none, and one taken away is none.
    for (moves, held) in [(true, 0.0), (false, 0.6), (false, 0.0)] {
        let finger = t.down(On::Picture, 400.0, 200.0);
        t.felt += held;
        if moves {
            t.touch(finger, Phase::Move, On::Picture, 414.0, 200.0);
        }
        t.touch(finger, if held > 0.0 || moves { Phase::Up } else { Phase::Lost }, On::Picture, if moves { 414.0 } else { 400.0 }, 200.0);
        t.pictures(3);
    }
    assert_eq!(t.app.page(), Page::Flying, "none of those was a tap");
    // A second finger coming down means the first was not a tap either.
    let finger = t.down(On::Picture, 400.0, 200.0);
    let second = t.down(On::Picture, 500.0, 100.0);
    t.touch(finger, Phase::Up, On::Picture, 400.0, 200.0);
    t.touch(second, Phase::Lost, On::Picture, 500.0, 100.0);
    t.pictures(3);
    assert_eq!(t.app.page(), Page::Flying);
    // A tap is the menu, where it was; beside the list is back out of it, and the page's controls go with the flight.
    t.tap(400.0, 200.0);
    assert_eq!(t.app.page(), Page::Paused);
    assert_eq!((t.app.buttons(), t.glass.layout(&t.app).faster), (Buttons::None, AWAY));
    t.tap(20.0, 20.0);
    assert_eq!(t.app.page(), Page::Flying);
    assert_eq!(t.app.buttons(), Buttons::Lever);

    // The round pair moves the lever, in steps, and it stays.
    let faster = t.glass.layout(&t.app).faster;
    let was = t.app.lever();
    for _ in 0..2 {
        let (x, y) = (faster[0] + faster[2] * 0.5, faster[1] + faster[3] * 0.5);
        let finger = t.down(On::Faster, x, y);
        t.pictures(3);
        t.touch(finger, Phase::Up, On::Faster, x, y);
        t.pictures(2);
    }
    let put = t.app.lever();
    t.pictures(10);
    assert!(put > was + 0.08 && t.app.lever() == put, "{was} {put} {}", t.app.lever());

    // While the phone steers by being tilted, a finger has the lever at the edge of the glass, from wherever it is, and moves it
    // up the track; it stays where it is put when the finger lifts.
    let mut t = Thumbs::about(sheet, "steer tilt\n");
    t.app.can_tilt();
    t.pictures(30);
    assert_eq!(t.app.buttons(), Buttons::Lever, "until the phone has said how it is held, a thumb is the stick");
    t.lean(30.0, &axes(tipped([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], 0.0, 30.0, 0.0), 90.0, 0.0), 90.0);
    t.pictures(40);
    assert_eq!(t.app.buttons(), Buttons::Tilted);
    let said = t.glass.layout(&t.app);
    assert_eq!([said.view, said.wheels, said.centre, said.track].iter().filter(|r| **r != AWAY).count(), 4);
    let was = t.app.lever();
    let (x, y) = (said.lever[0] + said.lever[2] * 0.5, said.lever[1] + 150.0);
    let finger = t.down(On::Lever, x, y);
    t.pictures(2);
    assert_eq!(t.app.lever(), was, "nothing has moved yet");
    let up = said.track[3] * 0.25;
    t.touch(finger, Phase::Move, On::Lever, x, y - up);
    t.pictures(3);
    let put = t.app.lever();
    assert!((put - (was + 0.25)).abs() < 0.01, "{was} {put}");
    t.touch(finger, Phase::Up, On::Lever, x, y - up);
    t.pictures(10);
    assert_eq!(t.app.lever(), put, "and it stays");
}

/// The view and the wheels are a press of what they are on a controller; a round button touched and let go in between two pictures is
/// felt by the next one; and when the app goes away every finger lets go, and nothing comes of it.
#[test]
fn buttons_are_presses_and_nothing_is_left_held_when_the_app_goes_away() {
    let sheet = sheets()[0];
    let mut t = Thumbs::about(sheet, "view cockpit\nsteer tilt\n");
    t.app.can_tilt();
    t.pictures(30);
    assert_eq!(t.app.buttons(), Buttons::Lever);
    let said = t.glass.layout(&t.app);
    // Down and up before any picture: one picture holds it.
    let (x, y) = (said.faster[0] + 24.0, said.faster[1] + 24.0);
    let finger = t.down(On::Faster, x, y);
    t.touch(finger, Phase::Up, On::Faster, x, y);
    let (held, ids) = t.glass.held(&mut t.app, &[]);
    assert_eq!((held.len(), ids[0], held[0].input.device, held[0].input.triggers), (1, 0, Device::Touch as u32, [0.0, 1.0]));
    let (held, _) = t.glass.held(&mut t.app, &[]);
    assert_eq!(held[0].input.triggers, [0.0, 0.0], "and no longer");
    // The phone says how it is held, and the small buttons come.
    t.lean(30.0, &axes([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], 90.0, 0.0), 90.0);
    t.pictures(40);
    assert_eq!(t.app.buttons(), Buttons::Tilted);
    while t.app.unsaved().is_some() {}
    let said = t.glass.layout(&t.app);
    let (x, y) = (said.view[0] + 30.0, said.view[1] + 20.0);
    let finger = t.down(On::View, x, y);
    let (held, _) = t.glass.held(&mut t.app, &[]);
    assert_eq!((held[0].input.pressed, held[0].input.buttons), (button::PLAY_PAUSE, 0));
    t.time += STEP;
    t.app.advance_all(t.time, &held);
    t.touch(finger, Phase::Up, On::View, x, y);
    t.pictures(3);
    assert_eq!((t.app.page(), t.app.unsaved().is_some_and(|s| s.contains("\nview chase\n"))), (Page::Flying, true), "the view has changed, and it was no tap");
    let (x, y) = (said.wheels[0] + 30.0, said.wheels[1] + 20.0);
    let finger = t.down(On::Wheels, x, y);
    let (held, _) = t.glass.held(&mut t.app, &[]);
    assert_eq!(held[0].input.pressed, button::DOWN);
    t.touch(finger, Phase::Up, On::Wheels, x, y);
    // Going away in the middle of a slide and of a press: everything lets go.
    let finger = t.down(On::Picture, 300.0, 250.0);
    t.touch(finger, Phase::Move, On::Picture, 340.0, 250.0);
    let _ = t.down(On::View, x, y);
    t.glass.let_go();
    t.app.suspend();
    let (held, _) = t.glass.held(&mut t.app, &[]);
    assert_eq!((held.len(), held[0].input), (1, DeviceInput { device: Device::Touch as u32, ..Default::default() }));
    t.pictures(3);
    assert_eq!(t.app.page(), Page::Paused);
}

/// Whatever was used last is one person to the game: a controller in use takes the glass's place and its controls go away; a touch
/// brings them back; and when the controller that was in use has gone, one picture says that nothing is, and the flight pauses.
#[test]
fn a_controller_and_the_glass_are_one_person() {
    let sheet = sheets()[0];
    let mut t = Thumbs::about(sheet, "");
    t.pictures(30);
    assert_eq!(t.app.buttons(), Buttons::Lever);
    let pad = |id: u32| Held { id, model: 7, input: DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() } };
    let stick = Held { input: DeviceInput { left: [0.5, 0.0], ..pad(2).input }, ..pad(2) };
    // A controller lying there changes nothing.
    t.pads = vec![pad(2)];
    t.pictures(3);
    let (held, ids) = t.glass.held(&mut t.app, &t.pads);
    assert_eq!((held.len(), &ids[..2], held[0].input.device), (2, &[0, 2][..], Device::Touch as u32));
    assert_eq!((t.app.device(), t.app.buttons()), (Device::Touch, Buttons::Lever));
    // In use, it is number 1 to the game, and it is the app's number 2.
    t.pads = vec![stick, pad(3)];
    t.pictures(3);
    let (held, ids) = t.glass.held(&mut t.app, &t.pads);
    assert_eq!((held.len(), held[0].id, &ids[..3], held[0].model, held[0].input.left), (2, 1, &[2, 3, 0][..], 7, [0.5, 0.0]));
    assert_eq!((t.app.device(), t.app.buttons(), t.app.glass()), (Device::Pad, Buttons::None, None));
    // However still it lies after that, it stays the one in use.
    t.pads = vec![pad(2)];
    t.pictures(3);
    let (held, ids) = t.glass.held(&mut t.app, &t.pads);
    assert_eq!((held.len(), ids[0], t.app.device()), (1, 2, Device::Pad));
    // A touch takes its place.
    let finger = t.down(On::Picture, 400.0, 200.0);
    t.touch(finger, Phase::Lost, On::Picture, 400.0, 200.0);
    t.pictures(3);
    let (held, ids) = t.glass.held(&mut t.app, &t.pads);
    assert_eq!((held.len(), &ids[..2], t.app.device(), t.app.buttons()), (2, &[0, 2][..], Device::Touch, Buttons::Lever));
    assert!(t.app.glass().is_some());
    // Taken away in the air: the flight pauses, and stays so until a thumb or another controller is used.
    let mut t = Thumbs::about(sheet, "");
    t.pictures(30);
    t.pads = vec![stick];
    t.pictures(3);
    assert_eq!((t.app.device(), t.app.page()), (Device::Pad, Page::Flying));
    t.pads = Vec::new();
    t.picture();
    assert_eq!(t.app.page(), Page::Paused, "one picture with nothing in use pauses the flight");
    let (held, ids) = t.glass.held(&mut t.app, &t.pads);
    assert!(held.is_empty() && ids == [0; guns_core::HANDS]);
    // The first touch brings the glass back without acting on the menu; the next beside it resumes.
    t.tap(20.0, 20.0);
    assert_eq!((t.app.page(), t.app.device()), (Page::Paused, Device::Touch));
    t.tap(20.0, 20.0);
    assert_eq!((t.app.page(), t.app.device()), (Page::Flying, Device::Touch));
    // Without a glass none of this happens: controllers pass as they came.
    let mut plain = Glass::default();
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    let (held, ids) = plain.held(&mut app, &[pad(2)]);
    assert_eq!((held.len(), ids[0], held[0].id), (1, 2, 2));
}

/// The hangar is a match for four in a room, and a phone is held by one.
#[test]
fn the_hangar_is_not_offered_on_a_phone() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    assert_eq!(t.app.page(), Page::Flying);
    t.tap_at(0.0, 0.0);
    t.line("end");
    t.pictures(2);
    assert_eq!(t.app.page(), Page::Front);
    t.line("else");
    assert_eq!(&t.names()[..3], ["fly", "learn", "two players"]);
    t.line("two players");
    let names = t.names();
    assert_eq!(&names[3..], ["alaska-back", "canyon-school-no-radio"], "what there is for two on a phone");
    for group in ["fly", "learn"] {
        t.line(group);
        assert!(t.names().iter().all(|n| !n.contains("hangar")), "{group}: {:?}", t.names());
    }
    assert!(t.app.shootout().is_none());
    // On a television it is the first of them, where a controller takes somebody.
    let mut app = App::new(Box::new(LAND.clone()), b"over alaska-day\nbegun yes\nview chase\n", false);
    app.set_shape((1_920, 1_080));
    app.open_front();
    app.pause();
    let press = |app: &mut App, b: u32| {
        for i in 0..6 {
            let input = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: b, pressed: if i == 0 { b } else { 0 }, ..Default::default() };
            app.advance(2_000.0 + i as f64 * STEP, &input);
        }
    };
    for name in ["end", "else", "two players"] {
        // With the ring and the middle alone: through settings where the line is now.
        for step in app.way(name) {
            press(&mut app, if step.is_choose() { button::A } else { step.button() });
        }
    }
    let names = app.told().iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    assert!(names.iter().any(|n| n == "canyon-hangar"), "{names:?}");
}

/// However far round to the right it has turned since, in degrees from -180 to 180.
fn way(now: f64, was: f64) -> f64 {
    (now - was + 540.0) % 360.0 - 180.0
}

/// How the phone is held, as its motion sensors say it, steers as a browser's angles do: the right edge down, or a wheel to the
/// right, steers right; the top edge coming toward whoever holds it is back, and going away is forward: however it is held, whichever
/// way round the picture is, and wherever the sensors' own north lies. Turning round on the spot does nothing.
#[test]
fn the_lean_of_the_phone_is_the_stick() {
    const SIDE: f64 = 0.87;
    let flat = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let holds: [(&str, [[f64; 3]; 3]); 6] = [
        ("flat on a table", flat),
        ("in the lap", tipped(flat, 0.0, 35.0, 0.0)),
        ("held upright", tipped(flat, 0.0, 80.0, 0.0)),
        ("overhead, on one's back", tipped(flat, 0.0, 150.0, 0.0)),
        ("a little askew", tipped(flat, 12.0, 50.0, -10.0)),
        ("lying on one's side", tipped(flat, 0.0, 90.0, 90.0)),
    ];
    let sheet = sheets()[0];
    // Flying along with the phone held as it was when the middle was taken: the phone, and how its bank and climb stand.
    let middle = |held: [[f64; 3]; 3], heading: f64, turned: f64| {
        let mut t = Thumbs::about(sheet, "steer tilt\n");
        t.app.can_tilt();
        t.pictures(10);
        for i in 0..45 {
            t.lean(i as f64 * STEP, &axes(held, turned, heading), turned);
            t.picture();
        }
        assert_eq!(t.app.buttons(), Buttons::Tilted);
        let (bank, climb) = (t.bank(), t.climb());
        (t, bank, climb)
    };
    for (what, held) in holds {
        let up = held[2];
        // Upright it is turned like a wheel, and flat it is tipped.
        let wheel = up[0].abs() > SIDE || up[1].abs() > up[2].abs();
        let (tip, spin) = if wheel { (0.0, 14.0) } else { (14.0, 0.0) };
        for turned in [90.0, 270.0] {
            for heading in [0.0, 137.0] {
                let where_ = format!("{what}, the picture turned {turned}, the sensors' north {heading}");
                // Tipped to the right, it turns right.
                let (mut t, bank, _) = middle(held, heading, turned);
                for i in 0..50 {
                    t.lean(1.0 + i as f64 * STEP, &axes(tipped(held, tip, 0.0, spin), turned, heading), turned);
                    t.picture();
                }
                let right = way(t.bank(), bank);
                // The top edge coming toward whoever holds it is back, and it climbs.
                let (mut t, _, climb) = middle(held, heading, turned);
                for i in 0..110 {
                    t.lean(1.0 + i as f64 * STEP, &axes(tipped(held, 0.0, 14.0, 0.0), turned, heading), turned);
                    t.picture();
                }
                let up = t.climb() - climb;
                // Going away from them is forward, and it descends.
                let (mut t, _, climb) = middle(held, heading, turned);
                for i in 0..110 {
                    t.lean(1.0 + i as f64 * STEP, &axes(tipped(held, 0.0, -30.0, 0.0), turned, heading), turned);
                    t.picture();
                }
                let down = climb - t.climb();
                println!("{where_}: {spin} like a wheel or {tip} by its right edge takes it {right:.1} degrees; back raises the climb {up:.1}; away lowers it {down:.1}");
                assert!(right > 5.0 && up > 3.0 && down > 3.0, "{where_}: {right} {up} {down}");
            }
        }
    }
    // Turning round on the spot, as on a swivel chair, is nothing: the phone turns about what is straight up.
    let [e, n, u] = holds[1].1;
    let (mut t, bank, climb) = middle(holds[1].1, 0.0, 90.0);
    for i in 0..90 {
        let a = deg(i as f64);
        let row = |p: f64, q: f64| std::array::from_fn(|k| p * e[k] + q * n[k]);
        let round = [row(cos(a), -sin(a)), row(sin(a), cos(a)), u];
        t.lean(1.0 + f64::from(i) * STEP, &axes(round, 90.0, 0.0), 90.0);
        t.picture();
    }
    println!("turned a degree a picture for a second and a half: the bank moves {:.1} and the climb {:.1}", way(t.bank(), bank), t.climb() - climb);
    assert!(way(t.bank(), bank).abs() < 5.0 && (t.climb() - climb).abs() < 5.0);
}

#[test]
fn a_thumb_opens_the_guns_fight_and_fires_without_moving_the_lever() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    t.start_fight();
    t.pictures(30);
    let layout = t.glass.layout(&t.app);
    assert_eq!(layout.buttons, Buttons::Fight);
    assert_ne!(layout.lever, AWAY);
    assert_eq!(layout.title, c"MIL");
    for (at, mark) in [(0.0, c"BRAKE"), (0.25, c"IDLE"), (0.38, c"DRY"), (0.48, c"MIL"), (0.52, c"MIL"), (0.55, c"AB")] {
        assert_eq!(guns::glass::layout(sheets()[0], Buttons::Fight, at).title, mark);
    }
    let before = t.app.frame().player.ammo;
    let power = t.app.lever();
    for (on, [x, y, w, h]) in [(On::Faster, layout.faster), (On::Slower, layout.slower)] {
        let (x, y) = (x + w * 0.5, y + h * 0.5);
        let finger = t.down(on, x, y);
        t.pictures(18);
        t.touch(finger, Phase::Up, on, x, y);
        t.pictures(2);
    }
    assert!(t.app.frame().player.ammo < before - 10);
    assert!(t.app.padlocked());
    assert_eq!(t.app.lever(), power);
}

#[test]
fn the_idle_stop_keeps_the_speed_brake_in_and_the_bottom_stop_puts_it_out() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        let [left, top, width, height] = t.glass.layout(&t.app).track;
        let x = left+width*0.5;
        for (position, title, braking) in [(0.25,c"IDLE",false), (0.0,c"BRAKE",true), (0.25,c"IDLE",false)] {
            let y = top+(1.0-position)*height;
            let thumb = t.down(On::Lever,x,y);
            t.touch(thumb,Phase::Up,On::Lever,x,y);
            t.pictures(90);
            let j = t.app.frame().player;
            assert_eq!(t.glass.layout(&t.app).title,title);
            assert_eq!(t.app.lever(), f64::from(position));
            assert!(j.throttle <= 0.031, "{title:?} at {}",j.throttle);
            assert!(if braking { j.surfaces.brake > 0.9 } else { j.surfaces.brake < 0.02 },
                "{sheet:?} {title:?} brake {}", j.surfaces.brake);
            assert_eq!(t.app.page(),Page::Flying);
        }
    }
}

#[test]
fn reversing_past_either_power_stop_moves_the_lever_on_the_first_motion() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        let [left, top, width, h] = t.glass.layout(&t.app).track;
        let (x, mid) = (left+width*0.5, top+h*0.5);
        let stick = t.down(On::Picture,205.0,mid);
        t.touch(stick,Phase::Move,On::Picture,245.0,mid+28.0);
        let ammo = t.app.frame().player.ammo;
        for (sign,stop,back,label) in [(-1.0,1.0,0.75,c"AB"), (1.0,0.0,0.25,c"IDLE")] {
            let finger = t.down(On::Lever,x,mid);
            let end = mid+sign*h*0.5;
            // Go beyond the rail in two moves and reverse without regripping.
            for beyond in [12.0,36.0] {
                t.touch(finger,Phase::Move,On::Lever,x,end+sign*beyond);
                t.pictures(2);
                assert_eq!(t.app.lever(),stop);
            }
            let back_at = end+sign*(36.0-h*0.25);
            t.touch(finger,Phase::Move,On::Lever,x,back_at);
            t.pictures(2);
            assert_eq!(t.app.lever(),back,"{sheet:?} sign {sign}");
            assert_eq!(t.glass.layout(&t.app).title,label);
            // The second quarter of travel arrives on the lift itself.
            t.touch(finger,Phase::Up,On::Lever,x,back_at-sign*h*0.25);
            t.pictures(3);
            assert_eq!(t.app.lever(),0.5);
            assert_eq!(t.app.frame().player.throttle,1.0);
            let [roll,pitch] = t.glass.held(&mut t.app,&[]).0[0].input.left;
            assert!((roll-40.0/72.0).abs()<0.0001 && (pitch+28.0/72.0).abs()<0.0001);
            assert!(t.app.frame().player.rates.x>0.1);
            assert_eq!(t.app.frame().player.ammo,ammo);
            assert!(!t.app.padlocked());
        }
        t.touch(stick,Phase::Up,On::Picture,245.0,mid+28.0);
        t.pictures(2);
        assert_eq!(t.app.page(),Page::Flying);
    }
}

#[test]
fn a_power_stop_or_a_flick_between_frames_keeps_the_stick_live() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        let [left, top, width, height] = t.glass.layout(&t.app).track;
        let (x, mid, end) = (left + width*0.5, top + height*0.5, top + height);
        let stick = t.down(On::Picture, 205.0, mid);
        t.touch(stick, Phase::Move, On::Picture, 248.0, mid+25.0);
        let ammo = t.app.frame().player.ammo;
        let mut stroke = |a, b, how, expected| {
            let finger = t.down(On::Lever, x, a);
            t.touch(finger, how, On::Lever, x, b);
            t.pictures(3);
            assert_eq!(t.app.lever(), expected, "{sheet:?} {a} to {b}");
            assert_eq!(t.app.page(), Page::Flying);
            assert_eq!(t.app.frame().player.ammo, ammo);
            assert!(!t.app.padlocked());
        };
        stroke(top, top, Phase::Lost, 0.5);
        stroke(top+12.0, top+13.0, Phase::Up, 1.0);
        stroke(mid, mid, Phase::Up, 0.5);
        stroke(mid, top, Phase::Up, 1.0);
        stroke(top, top+height*0.25, Phase::Up, 0.75);
        stroke(top+height*0.25, top+height*0.25, Phase::Up, 0.75);
        stroke(end-10.0, end-10.0, Phase::Up, 0.0);
        stroke(end-height*0.25, end-height*0.25, Phase::Up, 0.25);
        stroke(mid-8.0, mid-8.0, Phase::Up, 0.5);
        // Moving away and coming back is a drag, even if it ends on a stop.
        let finger = t.down(On::Lever, x, top);
        t.touch(finger, Phase::Move, On::Lever, x, top+40.0);
        t.picture();
        t.touch(finger, Phase::Up, On::Lever, x, top);
        t.pictures(3);
        assert_eq!(t.app.lever(), 0.5);
        // The F-16 rolls about body X. The old jet used Z for roll.
        assert!(t.app.frame().player.rates.x.abs() > 0.1);
        t.touch(stick, Phase::Up, On::Picture, 248.0, mid+25.0);
        t.pictures(3);
        assert_eq!(t.app.page(), Page::Flying);
    }
}

/// Steer round the corner of a hard pull, then bring the thumb
/// straight back across. There should be no opposite roll or push.
#[test]
fn rolling_a_full_pull_keeps_the_other_axis_and_the_centre() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        t.pictures(5);
        let (x, y) = (sheet.wide * 0.5, sheet.tall * 0.5);
        let stick = t.down(On::Picture, x, y);
        let mut at = |across, down| {
            t.touch(stick, Phase::Move, On::Picture, x+across, y+down);
            t.glass.held(&mut t.app, &[]).0[0].input.left
        };
        assert_eq!(at(0.0, 72.0), [0.0, -1.0]);
        for side in [1.0, -1.0] {
            let corner = at(side*72.0, 72.0);
            let centre = at(0.0, 72.0);
            let released = at(0.0, 0.0);
            println!("corner {corner:?}, back across {centre:?}, centre {released:?}");
            assert_eq!(centre, [0.0, -1.0]);
            assert_eq!(corner, [side, -1.0]);
            assert_eq!(released, [0.0; 2]);
        }
        // Rolling further than the stop must not leave the stick stuck
        // there when the thumb comes back a little.
        assert_eq!(at(96.0, 36.0), [1.0, -0.5]);
        assert_eq!(at(78.0, 36.0), [0.75, -0.5]);
        t.touch(stick, Phase::Up, On::Picture, x+78.0, y+36.0);
        t.picture();
        assert_eq!(t.app.page(), Page::Flying);
        assert_eq!(t.app.lever(), 0.5);
    }
}

#[test]
fn a_sideways_correction_does_not_change_a_part_pull() {
    // Start both manoeuvres at the same speed. A small bank has a
    // physical cost, but the pilot has not asked for another G.
    let pull = |down: f32, across: f32| {
        let mut t = Thumbs::player(sheets()[0]);
        t.pictures(30);
        t.start_fight();
        t.pictures(30);
        let finger = t.down(On::Picture, 220.0, 180.0);
        t.touch(finger, Phase::Move, On::Picture, 220.0, 180.0 + down);
        t.pictures(42);
        t.touch(finger, Phase::Move, On::Picture, 220.0 + across, 180.0 + down);
        t.pictures(24);
        let jet = t.app.frame().player;
        (jet.g, to_deg(jet.rates.x))
    };
    for down in [24.0, 36.0, 45.0] {
        let (straight, _) = pull(down, 0.0);
        let (left, l) = pull(down, -54.0);
        let (right, r) = pull(down, 54.0);
        println!("{down} points back, straight {straight:.2} G, rolling left {left:.2} G, right {right:.2} G");
        assert!(l < -40.0 && r > 40.0);
        assert!((straight-left).abs() < 0.25 && (straight-right).abs() < 0.25);
    }
}

#[test]
fn a_thumb_stops_the_roll_without_losing_the_pull() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    t.start_fight();
    t.pictures(30);
    let finger = t.down(On::Picture, 220.0, 180.0);
    t.touch(finger, Phase::Move, On::Picture, 292.0, 252.0);
    t.pictures(12);
    let rolling = to_deg(t.app.frame().player.rates.x);
    t.touch(finger, Phase::Move, On::Picture, 220.0, 252.0);
    t.pictures(60);
    let jet = t.app.frame().player;
    let held = to_deg(jet.rates.x);
    println!("Roll {rolling:.1} to {held:.1} degrees/s, still pulling {:.2} G", jet.g);
    assert!(rolling > 40.0 && held.abs() < 5.0 && jet.g > 7.5);
    t.touch(finger, Phase::Move, On::Picture, 220.0, 180.0);
    t.pictures(60);
    assert!(t.app.frame().player.g > 0.0 && t.app.frame().player.g < 2.0);
    t.touch(finger, Phase::Up, On::Picture, 220.0, 180.0);
    t.picture();
    assert_eq!(t.app.page(), Page::Flying);
    assert_eq!(t.app.lever(), 0.5);
}

/// Use the length of the stroke on the glass to decide when to move the
/// lever. No access to the flight model's acceleration or rate filter.
#[test]
fn a_touch_pilot_can_read_the_speed_loss_before_reaching_for_burner() {
    let sheet = sheets()[2];
    let saved = "over alaska-day\nbegun yes\nlandings 5\nview cockpit\nfight-cockpit on\nscales on\n";
    let mut t = Thumbs::open(Box::new(LAND.clone()),sheet,saved,true);
    t.pictures(30);
    t.start_fight();
    let (cx,cy) = (238.0,201.0);
    let stick = t.down(On::Picture,cx,cy);
    let mut pilot = Player::new(Device::Touch,Skill::First);
    let start = t.time;
    let mut falling = 0;
    let mut selected = None;
    let mut trigger = None;
    let [left,top,width,_] = t.glass.layout(&t.app).track;
    let [l,y,w,h] = t.glass.layout(&t.app).faster;
    let gun = (l+w*0.5,y+h*0.5);
    while t.time-start<90.0 && t.app.dogfight().phase.is_on() {
        let wants = pilot.input(&t.app,STEP);
        let [roll,pitch] = wants.left;
        t.touch(stick,Phase::Move,On::Picture,cx+72.0*roll,cy-72.0*pitch);
        if selected.is_none() {
            let o = t.app.overlay(t.pixels());
            // The vector starts at the point of the inward-facing speed
            // index. Its chamfer spans ten units. A tick interval is 12.5.
            let loss = o.projected_lines().find_map(|([x,y,u,v],_,_)| {
                let (dx,dy) = (u-x,v-y);
                if x>t.pixels().0 as f32*0.5 || dx.abs()>0.2*dy || dy<20.0 { return None; }
                // Measure perpendicular to the stem as the pilot banks his
                // head. The projected tape need not be a column of pixels.
                let length = dx.hypot(dy);
                o.projected_lines().find_map(|([a,b,c,d],_,_)| {
                    let span = ((x-c)*dy-(y-d)*dx)/length;
                    ((a-x).abs()<0.01 && (b-y).abs()<0.01 && span>5.0 && b-d>5.0)
                        .then(|| length/span*8.0)
                })
            }).unwrap_or(0.0);
            falling = if loss>60.0 { falling+1 } else { 0 };
            if falling>=54 {
                assert_eq!(t.app.lever(),0.5);
                let x = left+width*0.5;
                let lever = t.down(On::Lever,x,top);
                t.touch(lever,Phase::Up,On::Lever,x,top);
                selected = Some(t.time-start);
            }
            assert!(t.time-start<8.0,"no sustained loss visible during the break");
        }
        if wants.triggers[1]>0.5 {
            trigger.get_or_insert_with(|| t.down(On::Faster,gun.0,gun.1));
        } else if let Some(finger) = trigger.take() {
            t.touch(finger,Phase::Up,On::Faster,gun.0,gun.1);
        }
        t.picture();
        if selected.is_some() { assert_eq!(t.app.lever(),1.0); }
        if t.app.dogfight().guns.hits>0 { break; }
    }
    let when = selected.expect("the vector signalled the loss of speed");
    println!("read the tape at {when:.2} seconds, first hit at {:.2}",t.time-start);
    assert!(t.app.dogfight().guns.hits>0);
}

/// Keep a thumb on the same centre throughout the turn. The other thumb
/// advances the lever into afterburner and then uses the gun button.
#[test]
fn a_thumb_tracks_and_hits_in_the_opening_guns_fight() {
    track_and_fire(Thumbs::player);
}

#[test]
fn a_thumb_tracks_and_hits_in_the_canyon_guns_fight() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
    track_and_fire(|sheet| Thumbs::open(Box::new(ground.clone()), sheet, "begun yes\n", true));
}

fn track_and_fire(start: impl Fn(Sheet) -> Thumbs) {
    use guns_app::dogfight::Phase as Fight;
    for sheet in sheets() {
        let mut t = start(sheet);
        t.pictures(30);
        t.start_fight();
        assert_eq!(t.app.dogfight().phase, Fight::Merge);
        let layout = t.glass.layout(&t.app);
        assert_eq!(layout.buttons, Buttons::Fight);
        let [l, top, w, h] = layout.faster;
        let (x, y) = (l + w * 0.5, top + h * 0.5);
        let [left, top, width, height] = layout.lever;
        let (lx, ly) = (left + width * 0.5, top + height * 0.5);
        let lever = t.down(On::Lever, lx, ly);
        let stop = ly - layout.track[3] * 0.5;
        t.touch(lever, Phase::Move, On::Lever, lx, stop);
        t.picture();
        t.touch(lever, Phase::Up, On::Lever, lx, stop);
        t.picture();
        assert!(t.app.lever() > 0.99);
        assert_eq!(t.glass.layout(&t.app).title, c"AB");
        let (cx, cy) = (sheet.wide * 0.28, sheet.tall * 0.55);
        let stick = t.down(On::Picture, cx, cy);
        let mut trigger = None;
        let mut pilot = Player::new(Device::Touch, Skill::Regular);
        let power = t.app.lever();
        let start = t.time;
        while t.time - start < 90.0 && t.app.dogfight().phase.is_on() {
            let wants = pilot.input(&t.app, STEP);
            let [roll, pitch] = wants.left;
            let scale = 70.0 / roll.hypot(pitch).max(1.0);
            t.touch(stick, Phase::Move, On::Picture, cx + scale * roll, cy - scale * pitch);
            if wants.triggers[1] > 0.5 {
                trigger.get_or_insert_with(|| t.down(On::Faster, x, y));
            } else if let Some(finger) = trigger.take() {
                t.touch(finger, Phase::Up, On::Faster, x, y);
            }
            t.picture();
            assert_eq!(t.app.page(), Page::Flying);
            assert!(!t.app.padlocked());
            assert_eq!(t.app.lever(), power);
        }
        t.touch(stick, Phase::Up, On::Picture, cx, cy);
        if let Some(finger) = trigger { t.touch(finger, Phase::Up, On::Faster, x, y); }
        let f = t.app.dogfight();
        println!("{sheet:?} {:?} after {:.2} s, {} shots, {} hits", f.phase, t.time-start, f.guns.shots, f.guns.hits);
        assert!(f.phase == Fight::Won && f.guns.shots > 0 && f.guns.hits > 0, "{sheet:?} {:?}", f.phase);
        t.pictures(145);
        assert_eq!(t.app.dogfight().phase, Fight::Merge);
        assert_eq!(t.app.frame().player.ammo, 480);
        assert_eq!(t.app.buttons(), Buttons::Fight);
        assert_eq!(t.seen.beyond, 0.0);
    }
}

#[test]
fn the_dogfight_hud_switch_keeps_the_flight_and_survives_a_save() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        t.pictures(30);
        let digital = t.app.overlay(t.pixels()).mark();
        let pos = t.app.frame().player.pos;
        let ammo = t.app.frame().player.ammo;
        t.tap(300.0, 200.0);
        assert_eq!(t.app.page(), Page::Paused);
        assert!(!t.names().iter().any(|name| name == "practicesight"));
        let paused = t.app.frame().player.pos;
        t.line("hudscales");
        assert_eq!(t.app.page(), Page::Paused);
        assert_eq!(t.app.frame().player.pos, paused);
        assert!(t.app.unsaved().unwrap().lines().any(|line| line == "scales on"));
        // The switch is in settings now: out of them to the pause page, and on.
        t.out();
        t.line("resume");
        assert_eq!(t.app.page(), Page::Flying);
        assert!(t.app.overlay(t.pixels()).mark() > digital);
        assert!((pos - t.app.frame().player.pos).length() < 90.0);
        assert_eq!(t.app.frame().player.ammo, ammo);
        assert_eq!(t.seen.beyond, 0.0);
        t.tap(300.0, 200.0);
        t.line("hudscales");
        assert!(!t.app.unsaved().unwrap().lines().any(|line| line == "scales on"));
        t.out();
        t.line("resume");
        assert_eq!(t.app.buttons(), Buttons::Fight);
    }
}

#[test]
fn dogfight_corrections_are_not_pause_taps() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    t.start_fight();
    t.pictures(30);
    assert_eq!(t.app.buttons(), Buttons::Fight);
    for dx in [4.0, 8.0, 12.0] {
        let finger = t.down(On::Picture, 300.0, 200.0);
        t.touch(finger, Phase::Move, On::Picture, 300.0 + dx, 200.0);
        t.pictures(3);
        t.touch(finger, Phase::Move, On::Picture, 300.0, 200.0);
        t.touch(finger, Phase::Up, On::Picture, 300.0, 200.0);
        t.pictures(2);
        assert_eq!(t.app.page(), Page::Flying, "returned to centre after {dx} points");
    }
    let finger = t.down(On::Picture, 300.0, 200.0);
    t.touch(finger, Phase::Up, On::Picture, 300.0, 208.0);
    t.pictures(2);
    assert_eq!(t.app.page(), Page::Flying);
    t.tap(300.0, 200.0);
    assert_eq!(t.app.page(), Page::Paused);
}

#[test]
fn a_complete_gun_tap_between_phone_pictures_fires_once() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    t.start_fight();
    t.pictures(30);
    let before = t.app.frame().player.ammo;
    let lever = t.app.lever();
    let [x, y, w, h] = t.glass.layout(&t.app).faster;
    let (x, y) = (x + w*0.5, y + h*0.5);
    let finger = t.down(On::Faster, x, y);
    t.touch(finger, Phase::Up, On::Faster, x, y);
    t.time += STEP; // One missed picture, four flight steps to catch up.
    t.picture();
    assert_eq!(t.app.frame().player.ammo, before - 1);
    assert!(!t.app.frame().player.firing && t.app.dogfight().show_ammo());
    t.pictures(64);
    assert_eq!(t.app.frame().player.ammo, before - 1);
    assert!(!t.app.dogfight().show_ammo());
    assert_eq!(t.app.lever(), lever);
}

#[test]
fn dogfight_buttons_follow_the_last_finger_and_ignore_cancellations() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    t.start_fight();
    t.pictures(30);
    let ammo = t.app.frame().player.ammo;
    for on in [On::Faster, On::Slower] {
        let finger = t.down(on, 800.0, 190.0);
        t.touch(finger, Phase::Lost, on, 800.0, 190.0);
    }
    t.pictures(6);
    assert_eq!(t.app.frame().player.ammo, ammo);
    assert!(!t.app.padlocked());
    let firing = t.down(On::Faster, 800.0, 190.0);
    let other = t.down(On::Faster, 802.0, 190.0);
    t.pictures(4);
    t.touch(other, Phase::Up, On::Faster, 802.0, 190.0);
    t.pictures(2);
    let before = t.app.frame().player.ammo;
    t.pictures(8);
    assert!(t.app.frame().player.ammo < before - 5);
    t.touch(firing, Phase::Up, On::Faster, 800.0, 190.0);
    t.pictures(3);
    assert!(!t.app.frame().player.firing);
}

#[test]
fn the_speed_brake_is_held_only_by_live_fingers_and_keeps_the_selected_power() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        let layout = t.glass.layout(&t.app);
        let [x, y, w, h] = layout.brake;
        let (x, y) = (x+w/2.0,y+h/2.0);
        let first = t.down(On::Brake,x,y);
        t.pictures(30);
        let second = t.down(On::Brake,x,y);
        t.touch(first,Phase::Up,On::Brake,x,y);
        t.pictures(60);
        let jet = t.app.frame().player;
        assert!(jet.surfaces.brake > 0.9 && !jet.firing);
        assert_eq!(jet.throttle,1.0);
        assert!(!t.app.padlocked());
        let [left, top, width, _] = layout.track;
        let lever = t.down(On::Lever,left+width*0.5,top);
        t.touch(lever,Phase::Up,On::Lever,left+width*0.5,top);
        t.pictures(5);
        assert_eq!(t.app.frame().player.throttle,2.0);
        assert!(t.app.frame().player.surfaces.brake > 0.9);
        t.touch(second,Phase::Lost,On::Brake,x,y);
        t.pictures(90);
        let jet = t.app.frame().player;
        assert!(jet.surfaces.brake < 0.02);
        assert_eq!((jet.throttle,t.app.lever()), (2.0,1.0));
        assert_eq!(t.app.page(),Page::Flying);
    }
}

#[test]
fn holding_lock_checks_ahead_and_release_restores_tracking() {
    let mut t = Thumbs::player(sheets()[0]);
    t.pictures(30);
    t.start_fight();
    t.pictures(30);
    let [x,y,w,h] = t.glass.layout(&t.app).slower;
    let (x,y) = (x+w/2.0,y+h/2.0);
    let before = t.app.frame().player;
    let tap = t.down(On::Slower,x,y);
    t.pictures(3);
    t.touch(tap,Phase::Up,On::Slower,x,y);
    t.pictures(15);
    assert!(t.app.padlocked());
    let finger = t.down(On::Slower,x,y);
    t.pictures(45);
    assert!(!t.app.padlocked());
    t.touch(finger,Phase::Up,On::Slower,x,y);
    t.pictures(3);
    assert!(t.app.padlocked());
    assert_eq!(t.app.frame().player.throttle,before.throttle);
    assert_eq!(t.app.frame().player.ammo,before.ammo);
}

#[test]
fn hud_light_can_be_dimmed_and_reset_while_the_phone_flight_is_paused() {
    for sheet in sheets() {
        let mut t = Thumbs::player(sheet);
        t.pictures(30);
        t.start_fight();
        t.pictures(30);
        t.tap(300.0, 200.0);
        let paused = t.app.frame().player.pos;
        t.line("comfort");
        t.line("more");
        let [_, top, right, bottom] = t.app.told().iter().find(|v| v.name == "hud light").unwrap().area.unwrap();
        let y = (top + bottom) / (2.0 * t.unit());
        for (inset, expected) in [(78.0, 5), (78.0, 4), (26.0, 5)] {
            t.tap(right / t.unit() - inset, y);
            let saved = t.app.unsaved().unwrap();
            assert_eq!(guns_app::Settings::read(saved.as_bytes()).hud, expected);
            assert_eq!(t.app.frame().player.pos, paused);
        }
        t.line("hud light");
        assert_eq!(guns_app::Settings::read(t.app.unsaved().unwrap().as_bytes()).hud, guns_app::Settings::default().hud);
        t.line("back");
        t.line("back to the menu");
        t.line("resume");
        assert_eq!(t.app.buttons(), Buttons::Fight);
        assert_eq!(t.seen.beyond, 0.0);
    }
}
