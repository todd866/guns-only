//! A phone in somebody's hands: the glass, the fingers on it and the controls its page has for thumbs. What any of it
//! means is decided in the game. This keeps hold of it between pictures and makes it into what the game reads, as the
//! page in apps/web does for a browser.

use crate::abi;
use guns_app::couch;
use guns_app::tilt::Reading;
use guns_app::{App, Buttons};
use guns_core::math::{asin, atan2};
use guns_core::units::to_deg;
use guns_core::{Device, DeviceInput, HANDS, Held, button};
use std::ffi::CStr;

/// The glass is number 1, as is whatever was touched last on a page. The app numbers controllers from 2.
pub const GLASS: u32 = 1;

/// A finger that has gone this far, in points, is flying. Before that it may be a tap.
const SLIDE: f32 = 4.0;
/// And this far is all the way over: about 12 mm, where a thumb still bends without the hand moving.
const REACH: f32 = 72.0;
/// A tap may wander this far, because fingers do, and take this long.
const TAP: f32 = 12.0;
const TAP_FOR: f64 = 0.45;

/// The page's controls, in points, and how far they keep from the edge of the glass.
const ROUND: f32 = 48.0;
const SMALL: [f32; 2] = [64.0, 46.0];
const LEVER: [f32; 2] = [60.0, 208.0];
const TRACK: [f32; 2] = [4.0, 168.0];
const HANDLE: [f32; 2] = [44.0, 26.0];
/// Where they stand, as a share of the way down a phone held sideways.
const BESIDE: f32 = 0.5;
const THUMBS: f32 = 0.58;

const SPEED: &CStr = c"SPEED";
const POWER: &CStr = c"POWER";
const GO_AROUND: &CStr = c"GO AROUND";
const HEIGHT: &CStr = c"HEIGHT";
const NOTHING: &CStr = c"";

/// Left, top, width and height, in points on the glass.
pub type Rect = [f32; 4];
/// Nothing is there.
pub const AWAY: Rect = [0.0; 4];

/// The glass in points, and what the notch, the round corners and the home bar need: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub wide: f32,
    pub tall: f32,
    pub edges: [f32; 4],
}

/// What a finger did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Any number that stays with one finger while it is down, and is given to none other meanwhile.
    pub finger: u32,
    pub phase: Phase,
    pub on: On,
    /// In points, from the left and the top of the glass.
    pub x: f32,
    pub y: f32,
    /// Seconds on any clock.
    pub time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    /// The system took the finger away, for a call or a gesture of its own. It lifts, and nothing comes of it.
    Lost,
}

/// What a finger is on: the picture, or one of the page's controls, where [`Phone::layout`] puts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Picture,
    Faster,
    Slower,
    View,
    Wheels,
    Centre,
    Lever,
    Brake,
}

impl Touch {
    /// What the app said, or nothing if any of it makes no sense.
    pub(crate) fn read(said: &abi::Touch) -> Option<Touch> {
        if ![said.x, said.y].iter().all(|v| v.is_finite()) || !said.time.is_finite() {
            return None;
        }
        Some(Touch { finger: said.finger, phase: Phase::read(said.phase)?, on: On::read(said.on)?, x: said.x, y: said.y, time: said.time })
    }
}

impl Phase {
    fn read(which: u32) -> Option<Phase> {
        match which {
            abi::touch::DOWN => Some(Phase::Down),
            abi::touch::MOVE => Some(Phase::Move),
            abi::touch::UP => Some(Phase::Up),
            abi::touch::LOST => Some(Phase::Lost),
            _ => None,
        }
    }
}

impl On {
    fn read(which: u32) -> Option<On> {
        match which {
            abi::on::PICTURE => Some(On::Picture),
            abi::on::FASTER => Some(On::Faster),
            abi::on::SLOWER => Some(On::Slower),
            abi::on::VIEW => Some(On::View),
            abi::on::WHEELS => Some(On::Wheels),
            abi::on::CENTRE => Some(On::Centre),
            abi::on::LEVER => Some(On::Lever),
            abi::on::BRAKE => Some(On::Brake),
            _ => None,
        }
    }
}

/// A finger on the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Finger {
    id: u32,
    /// Where it came down, dragged along behind it, and where it is.
    from: [f32; 2],
    at: [f32; 2],
    began: f64,
    /// The first down. It flies, and goes on flying while another is beside it: one that came down beside it looks round.
    flies: bool,
    sliding: bool,
    /// May still be a tap.
    tap: bool,
}

/// What was used last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Using {
    Glass,
    Controller(u32),
    /// The controller that was in use has gone. Nothing is, until the glass is touched or another is.
    Nothing,
}

/// Where the page's controls are, in points on the glass, and what they are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub buttons: Buttons,
    /// Round button caption, or the power setting on the handle in a fight.
    pub title: &'static CStr,
    pub slower: Rect,
    pub faster: Rect,
    pub view: Rect,
    pub wheels: Rect,
    pub brake: Rect,
    pub centre: Rect,
    /// The lever, as a finger finds it.
    pub lever: Rect,
    /// The line inside it that its handle moves along, from its bottom to its top.
    pub track: Rect,
    /// Where the handle is on that line.
    pub handle: Rect,
}

/// Where the page's controls are for `buttons` on this glass, with the lever at `at`, 0 to 1: where a thumb falls on a
/// phone held sideways. Anything that is not there has no width.
pub fn layout(sheet: Sheet, buttons: Buttons, at: f64) -> Layout {
    let Sheet { wide, tall, edges: [left, _, right, _] } = sheet;
    let tilted = matches!(buttons, Buttons::Tilted | Buttons::TiltedHelicopter);
    let (title, both) = match buttons {
        Buttons::Speed => (SPEED, true),
        Buttons::Fight => (guns_app::hands::lever_mark(at), true),
        Buttons::Power | Buttons::Lever => (POWER, true),
        Buttons::GoAround => (GO_AROUND, false),
        Buttons::Height => (HEIGHT, true),
        _ => (NOTHING, false),
    };
    let mut out = Layout {
        buttons,
        title,
        slower: AWAY,
        faster: AWAY,
        view: AWAY,
        wheels: AWAY,
        brake: AWAY,
        centre: AWAY,
        lever: AWAY,
        track: AWAY,
        handle: AWAY,
    };
    if title != NOTHING {
        // At the right edge, half way down: one above the other with a line of words between, or with it under the only one.
        let under = ROUND + 10.0 + 15.0 + 10.0;
        let stack = if both { under + ROUND } else { ROUND + 10.0 + 15.0 };
        let x = wide - right - 10.0 - ROUND;
        out.faster = [x, tall * BESIDE - stack * 0.5, ROUND, ROUND];
        out.slower = if both { [x, out.faster[1] + under, ROUND, ROUND] } else { AWAY };
    }
    if tilted || buttons == Buttons::Fight {
        // Under the left thumb, a lever that stays where it is put; under the right, three small buttons, or two in the helicopter.
        out.lever = [left + 4.0, tall * THUMBS - LEVER[1] * 0.5, LEVER[0], LEVER[1]];
        out.track = [out.lever[0] + (LEVER[0] - TRACK[0]) * 0.5, out.lever[1] + HANDLE[1] * 0.5, TRACK[0], TRACK[1]];
        let along = TRACK[1] * (1.0 - at.clamp(0.0, 1.0) as f32) - HANDLE[1] * 0.5;
        out.handle = [out.track[0] + (TRACK[0] - HANDLE[0]) * 0.5, out.track[1] + along, HANDLE[0], HANDLE[1]];
        if buttons == Buttons::Fight {
            // Keep gun and lock where the thumb expects them. A separate
            // hold below lock leaves the entire left side for the stick.
            out.brake = [out.slower[0], out.slower[1] + ROUND + 18.0, ROUND, ROUND];
            return out;
        }
        let few = buttons == Buttons::TiltedHelicopter;
        let count = if few { 2 } else { 3 };
        let x = wide - right - 10.0 - SMALL[0];
        let top = tall * THUMBS - (SMALL[1] * count as f32 + 8.0 * (count - 1) as f32) * 0.5;
        let small = |i: f32| [x, top + i * (SMALL[1] + 8.0), SMALL[0], SMALL[1]];
        out.view = small(0.0);
        (out.wheels, out.centre) = if few { (AWAY, small(1.0)) } else { (small(1.0), small(2.0)) };
    }
    out
}

/// What a browser would be told of how the phone is held, from where its edges point in the frame its motion sensors
/// use. That frame is whatever lies horizontal, as the sensors choose it, and what is straight up; a browser's is east,
/// north and up. The two differ by a turn about what is straight up, which the game does not mind.
fn reading(axes: &abi::Axes) -> [f64; 3] {
    // Its third axis is up, and its first two lie the other way round from a compass: the second is the first turned to the left.
    let place = |v: [f32; 3]| [-f64::from(v[1]), f64::from(v[0]), f64::from(v[2])];
    let (x, y, z) = (place(axes.right), place(axes.top), place(axes.out));
    [to_deg(atan2(-y[0], y[1])), to_deg(asin(y[2])), to_deg(atan2(-x[2], z[2]))]
}

/// A phone in somebody's hands. On anything else it is never given a glass, and lets controllers through as they came.
#[derive(Debug)]
pub struct Phone {
    sheet: Option<Sheet>,
    using: Using,
    /// Everything on the glass now, and where: what came down last is alone in being able to be a tap.
    down: Vec<(u32, On)>,
    fingers: Vec<Finger>,
    /// Where a finger was last, -1..1 across the glass and up it.
    last: [f32; 2],
    /// Taps and presses of the page's buttons that no picture has read yet.
    taps: u32,
    /// Slower and faster: held now, and touched since the last picture, however shortly.
    speed: [bool; 2],
    speed_taps: [bool; 2],
    /// Current power and drag origin. Keep the final value until a picture reads it.
    lever: Option<(f64, f64)>,
    lever_down: Option<Touch>,
    lever_tap: bool,
}

impl Default for Phone {
    fn default() -> Phone {
        Phone {
            sheet: None,
            using: Using::Nothing,
            down: Vec::new(),
            fingers: Vec::new(),
            last: [0.0; 2],
            taps: 0,
            speed: [false; 2],
            speed_taps: [false; 2],
            lever: None,
            lever_down: None,
            lever_tap: false,
        }
    }
}

impl Phone {
    /// It is a phone. Nothing has been touched yet, and the words are for a thumb until a controller is used.
    pub fn is_a_phone(&mut self) {
        self.using = Using::Glass;
    }

    pub fn lay(&mut self, sheet: Sheet) {
        self.sheet = Some(sheet);
    }

    /// One thing a finger did, as the system reported it. Anything in it that is not known is ignored.
    pub fn touch(&mut self, app: &mut App, touch: Touch) {
        let Some(sheet) = self.sheet else { return };
        self.using = Using::Glass;
        match touch.phase {
            Phase::Down => {
                let alone = self.down.is_empty();
                self.down.push((touch.finger, touch.on));
                match touch.on {
                    On::Picture => {
                        let flies = !self.fingers.iter().any(|f| f.flies);
                        // A second finger means the first was not a tap.
                        if !alone {
                            self.fingers.iter_mut().for_each(|f| f.tap = false);
                        }
                        self.fingers.push(Finger { id: touch.finger, from: [touch.x, touch.y], at: [touch.x, touch.y], began: touch.time, flies, sliding: false, tap: alone });
                    }
                    On::Faster | On::Slower => {
                        let way = usize::from(touch.on == On::Faster);
                        (self.speed[way], self.speed_taps[way]) = (true, true);
                    }
                    On::View => self.taps |= button::PLAY_PAUSE,
                    On::Wheels => self.taps |= button::DOWN,
                    On::Centre => app.centre(),
                    On::Brake => {} // Held in down. There is no tap to latch.
                    On::Lever => {
                        // One finger has it, from wherever the lever is.
                        if self.lever_down.is_none() {
                            self.lever_down = Some(touch);
                            self.lever_tap = app.buttons() == Buttons::Fight;
                            let at = self.lever.map_or_else(|| app.lever(), |(at, _)| at);
                            self.lever = Some((at, at));
                        }
                    }
                }
                if touch.on != On::Picture {
                    self.fingers.iter_mut().for_each(|f| f.tap = false);
                }
            }
            Phase::Move => match touch.on {
                On::Picture => {
                    let Some(f) = self.fingers.iter_mut().find(|f| f.id == touch.finger) else { return };
                    f.at = [touch.x, touch.y];
                    let (across, down) = (touch.x - f.from[0], touch.y - f.from[1]);
                    let far = (across * across + down * down).sqrt();
                    f.sliding |= far >= SLIDE;
                    f.tap &= far <= TAP;
                    // A rolling pull can reach both stops. Move only the
                    // centre of the axis that ran out of travel, or
                    // easing the roll also pushes the nose down.
                    if f.flies && app.buttons() == Buttons::Fight && !app.is_tilted() {
                        f.from[0] = f.from[0].clamp(touch.x - REACH, touch.x + REACH);
                        f.from[1] = f.from[1].clamp(touch.y - REACH, touch.y + REACH);
                    } else if far > REACH {
                        f.from = [touch.x - across * REACH / far, touch.y - down * REACH / far];
                    }
                }
                On::Lever => {
                    let Some(down) = self.lever_down.filter(|d| d.finger == touch.finger) else { return };
                    self.lever_tap &= (down.x-touch.x).hypot(down.y-touch.y) < SLIDE;
                    if let Some((at, from)) = &mut self.lever {
                        *at = (*from + f64::from((down.y-touch.y) / TRACK[1])).clamp(0.0, 1.0);
                        // A drag begun away from the handle keeps its grab offset inside
                        // the rail. Once both thumb and handle pass a stop, discard the
                        // excess travel so the first movement back changes power.
                        if !self.lever_tap && app.buttons() == Buttons::Fight && (*at == 1.0 || *at == 0.0) {
                            let top = layout(sheet, Buttons::Fight, *at).track[1];
                            if (*at == 1.0 && touch.y < top) || (*at == 0.0 && touch.y > top+TRACK[1]) {
                                self.lever_down = Some(touch);
                                *from = *at;
                            }
                        }
                    }
                }
                _ => {}
            },
            Phase::Up | Phase::Lost => {
                self.down.retain(|(id, _)| *id != touch.finger);
                match touch.on {
                    On::Picture => {
                        // Taken away, it is no tap and it is not where a finger was last.
                        let Some(i) = self.fingers.iter().position(|f| f.id == touch.finger) else { return };
                        let f = self.fingers.remove(i);
                        if touch.phase == Phase::Up {
                            self.last = Self::share(sheet, [touch.x, touch.y]);
                            // UIKit can deliver the last motion with the lift. A stick
                            // correction must not also open the pause menu.
                            let steered = f.sliding || (touch.x - f.from[0]).hypot(touch.y - f.from[1]) >= SLIDE;
                            if f.tap && !(steered && app.buttons() == Buttons::Fight) && touch.time - f.began < TAP_FOR {
                                self.taps |= button::A;
                            }
                        }
                    }
                    On::Faster | On::Slower => {
                        let way = usize::from(touch.on == On::Faster);
                        self.speed[way] = self.down.iter().any(|&(_, on)| on == touch.on);
                        if !self.speed[way] && touch.phase == Phase::Lost {
                            self.speed_taps[way] = false;
                        }
                    }
                    // Another finger's lifting leaves it with the one that has it.
                    On::Lever => {
                        let Some(down) = self.lever_down.filter(|d| d.finger == touch.finger) else { return };
                        self.lever_down = None;
                        if touch.phase == Phase::Up && app.buttons() == Buttons::Fight {
                            // A flick may begin and end between two pictures.
                            if let Some((at, from)) = &mut self.lever {
                                let moved = (down.x-touch.x).hypot(down.y-touch.y) >= SLIDE;
                                *at = if self.lever_tap && !moved && touch.time-down.time < TAP_FOR {
                                    let top = layout(sheet, Buttons::Fight, *from).track[1];
                                    guns_app::hands::lever_tap(*from, f64::from(down.y-top), f64::from(TRACK[1]))
                                } else {
                                    (*from + f64::from((down.y-touch.y) / TRACK[1])).clamp(0.0, 1.0)
                                };
                            }
                        } else {
                            self.lever = None;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Lets go of everything, for when the app goes away in the middle of a touch. Nothing comes of any of it, and the lever
    /// stays where it was put.
    pub fn let_go(&mut self) {
        (self.down, self.fingers) = (Vec::new(), Vec::new());
        self.taps = 0;
        self.speed = [false; 2];
        self.speed_taps = [false; 2];
        (self.lever, self.lever_down) = (None, None);
    }

    /// How the phone is held, as soon as it says so: see `guns_feel`.
    pub fn feel(&mut self, app: &mut App, time: f64, axes: &abi::Axes, turned: f64) {
        let [alpha, beta, gamma] = reading(axes);
        app.feel(&Reading { time, alpha, beta, gamma, turned });
    }

    fn share(sheet: Sheet, [x, y]: [f32; 2]) -> [f32; 2] {
        [2.0 * x / sheet.wide - 1.0, 1.0 - 2.0 * y / sheet.tall]
    }

    /// What the glass has to say for this picture: the first finger flies, the second looks round, and a tap is a press where it was.
    fn read(&mut self, sheet: Sheet, pads: usize) -> DeviceInput {
        let first = self.fingers.iter().position(|f| f.flies);
        let second = self.fingers.iter().position(|f| !f.flies);
        let sliding = |i: Option<usize>| {
            i.and_then(|i| self.fingers.get(i)).filter(|f| f.sliding).map(|f| [(f.at[0] - f.from[0]) / REACH, (f.from[1] - f.at[1]) / REACH]).unwrap_or([0.0; 2])
        };
        let (left, right) = (sliding(first), sliding(second));
        let on = |i: Option<usize>| i.and_then(|i| self.fingers.get(i));
        if let Some(f) = on(first) {
            self.last = Self::share(sheet, f.at);
        }
        let triggers = [self.speed[0] || self.speed_taps[0], self.speed[1] || self.speed_taps[1]].map(|held| f32::from(u8::from(held)));
        self.speed_taps = [false; 2];
        // Until it has begun to slide, a finger may be a tap, which is a press of A where it is.
        let touching = on(first).is_some_and(|f| f.sliding);
        DeviceInput {
            device: Device::Touch as u32,
            buttons: if on(first).is_some_and(|f| !f.sliding) { button::A } else { 0 },
            pressed: std::mem::take(&mut self.taps),
            left,
            right,
            triggers,
            touch: self.last,
            touching: u32::from(touching),
            pads: pads as u32,
            ..Default::default()
        }
    }

    /// Everything that is held, for this picture, and which each was as the app numbers it (0 for the glass). Whatever was used
    /// last is number 1, as it is on a page, so that the glass and one controller are one person to the game. A controller in
    /// use takes the glass's place; when it has gone, one picture says that nothing is held, and the game pauses.
    pub fn held(&mut self, app: &mut App, controllers: &[Held]) -> (Vec<Held>, [u32; HANDS]) {
        let (mut all, mut owners) = (Vec::with_capacity(controllers.len() + 1), Vec::with_capacity(controllers.len() + 1));
        // The controller that stands as number 1, if one does.
        let mut standing = None;
        if let Some(sheet) = self.sheet {
            if let Some(c) = controllers.iter().find(|c| couch::in_use(&c.input)) {
                self.using = Using::Controller(c.id);
            }
            match self.using {
                Using::Glass => {
                    let mut input = self.read(sheet, controllers.len());
                    if app.buttons() == Buttons::Fight {
                        if self.down.iter().any(|&(_, on)| on == On::Brake) { input.buttons |= button::LB; }
                        // A complete tap is one press, even on a slow picture.
                        if input.triggers[1] > 0.5 && !self.speed[1] {
                            input.triggers[1] = 0.0;
                            input.pressed |= button::RB;
                        }
                    }
                    all.push(Held { id: GLASS, model: GLASS, input });
                    owners.push(0);
                }
                Using::Controller(id) => match controllers.iter().find(|c| c.id == id) {
                    Some(c) => {
                        all.push(Held { id: GLASS, ..*c });
                        owners.push(id);
                        standing = Some(id);
                    }
                    None => self.using = Using::Nothing,
                },
                Using::Nothing => {}
            }
            // The game lays its words out for a phone only while the glass is what is played with, and draws the lever where a
            // finger has it.
            app.set_glass((self.using == Using::Glass).then_some(guns_app::Glass { tall: sheet.tall, edges: sheet.edges }));
            let lever = if self.lever_down.is_some() { self.lever } else { self.lever.take() };
            app.slide(lever.filter(|_| self.using == Using::Glass).map(|(at, _)| at));
        }
        for c in controllers.iter().filter(|c| Some(c.id) != standing) {
            all.push(*c);
            owners.push(c.id);
        }
        all.truncate(HANDS);
        owners.truncate(HANDS);
        let mut ids = [0; HANDS];
        ids[..owners.len()].copy_from_slice(&owners);
        (all, ids)
    }

    /// Where the page's controls are now, and what they are for.
    pub fn layout(&self, app: &App) -> Layout {
        layout(self.sheet.unwrap_or(Sheet { wide: 0.0, tall: 0.0, edges: [0.0; 4] }), app.buttons(), app.lever())
    }
}

impl Layout {
    /// The same for the app. Only what is there is said: the rest is [`AWAY`].
    pub(crate) fn said(&self) -> abi::Controls {
        abi::Controls {
            buttons: self.buttons as u32,
            reserved: 0,
            title: self.title.as_ptr(),
            slower: self.slower,
            faster: self.faster,
            view: self.view,
            // Reuse the empty wheels slot without changing the C layout.
            wheels: if self.buttons == Buttons::Fight { self.brake } else { self.wheels },
            centre: self.centre,
            lever: self.lever,
            track: self.track,
            handle: self.handle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::math::{cos, sin};
    use guns_core::units::deg;

    /// Where the phone's edges point for three angles, as guns_app::tilt makes of them: rows east, north and up; columns
    /// right, top and out of the glass.
    fn held(alpha: f64, beta: f64, gamma: f64) -> [[f64; 3]; 3] {
        let [(sa, ca), (sb, cb), (sg, cg)] = [alpha, beta, gamma].map(|a| (sin(deg(a)), cos(deg(a))));
        [[ca * cg - sa * sb * sg, -sa * cb, ca * sg + sa * sb * cg], [sa * cg + ca * sb * sg, ca * cb, sa * sg - ca * sb * cg], [-cb * sg, sb, cb * cg]]
    }

    /// The same three angles come back, from wherever the sensors' own north lies.
    #[test]
    fn what_the_sensors_say_is_what_a_browser_would_be_told() {
        for (alpha, beta, gamma) in [(0.0, 0.0, 0.0), (0.0, 90.0, 0.0), (213.0, 41.0, -18.0), (95.0, -66.0, 112.0), (300.0, 12.0, 170.0)] {
            let m = held(alpha, beta, gamma);
            for heading in [0.0, 137.0] {
                // The sensors' x lies `heading` round from north, clockwise, and their y is at a right angle to it.
                let (s, c) = (sin(deg(heading)), cos(deg(heading)));
                let at = |[e, n, u]: [f64; 3]| [e * s + n * c, n * s - e * c, u].map(|v| v as f32);
                let axes = abi::Axes { right: at([m[0][0], m[1][0], m[2][0]]), top: at([m[0][1], m[1][1], m[2][1]]), out: at([m[0][2], m[1][2], m[2][2]]) };
                let [a, b, g] = reading(&axes);
                let same = |x: f64, y: f64| ((x - y + 180.0).rem_euclid(360.0) - 180.0).abs() < 1e-3;
                let said = format!("{alpha} {beta} {gamma} turned {heading}: {a} {b} {g}");
                // Alpha is counted anticlockwise from north, so it gains what the sensors' north has turned clockwise.
                // Standing on its bottom edge, alpha and gamma turn over together, and only all three say the same hold.
                let turned = alpha + heading;
                if (beta.abs() - 90.0).abs() < 1e-9 {
                    assert!(same(b, beta) && (same(a, turned) && same(g, gamma) || same(a, turned + 180.0) && same(g, gamma + 180.0)), "{said}");
                } else {
                    assert!(same(a, turned) && same(b, beta) && same(g, gamma), "{said}");
                }
            }
        }
    }
}
