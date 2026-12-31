//! What the player's hands are doing, drawn: the keys, the controller or the thumb with the lever beside it. It is in a
//! corner while they are new, lights as they press, and goes by itself. And the thing the first mission asks for, large.

use super::caption::{self, Hold};
use super::play::{Deed, Play};
use super::Move;
use guns_core::{Device, DeviceInput};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const WHITE: Ink = [0.95, 0.97, 1.0, 1.0];
const QUIET: Ink = [0.80, 0.86, 0.93, 0.62];
const LIVE: Ink = [1.0, 0.72, 0.16, 1.0];
const DONE: Ink = [0.30, 0.95, 0.45, 1.0];
const BACK: Ink = [0.012, 0.018, 0.03, 0.62];

/// Where the hands have everything, each -1..1 and 0 in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grip {
    pub right: f64,
    pub pull: f64,
    /// The lever pushed or drawn, and where it is, 0..1.
    pub push: f64,
    pub lever: Option<f64>,
    pub turn: f64,
    /// The lever is all the way back.
    pub brake: bool,
    /// On a controller the right stick is looking round, and the lever is left alone.
    pub looking: bool,
    /// Anything that flies by a stick: its lever on a controller is the right stick, as [`Grip::of`] reads it.
    pub flying: bool,
}

impl Grip {
    /// From controls that have been fitted to the player: see comfort.rs. `flying` is true of anything that flies by a stick,
    /// whose lever on a controller is the right stick and whose pedals are the triggers. A truck, a drone and a ramp keep the
    /// lever on the triggers, and a winch its calls on the right stick.
    pub fn of(input: &DeviceInput, flying: bool, rotor: bool) -> Grip {
        use guns_core::{button, key};
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let held = |more: u32, less: u32| f64::from(u8::from(input.buttons & more != 0)) - f64::from(u8::from(input.buttons & less != 0));
        let [x, y] = input.left.map(f64::from);
        let lever = f64::from(input.triggers[1] - input.triggers[0]);
        let looking = input.buttons & if rotor { button::RB } else { button::LB } != 0;
        match Device::from_u32(input.device) {
            Device::Keyboard | Device::None => Grip { right: pair(key::RIGHT, key::LEFT), pull: pair(key::DOWN, key::UP), push: pair(key::W, key::S), turn: pair(key::D, key::A), ..Default::default() },
            // As the layout has it: the left stick flies, the right stick up and down is the lever unless the left bumper is held
            // and it looks round, and the triggers are the rudder. In a helicopter the rudder is the right stick across, and the
            // right bumper has the stick looking round.
            Device::Pad if flying => Grip {
                flying,
                right: x,
                pull: -y,
                push: if looking { 0.0 } else { crate::hands::round_dead_zone(input.right, crate::hands::DEAD).1 },
                turn: if rotor { if looking { 0.0 } else { f64::from(input.right[0]) } } else { lever },
                looking,
                ..Default::default()
            },
            Device::Pad => Grip { right: x, pull: -y, push: lever, turn: (held(button::RB, button::LB) + f64::from(input.right[0])).clamp(-1.0, 1.0), ..Default::default() },
            Device::Touch => Grip { right: x, pull: -y, push: lever, turn: input.right[0].into(), ..Default::default() },
            Device::Remote => {
                Grip { right: x, pull: -y, push: held(button::CLICK, button::PLAY_PAUSE), ..Default::default() }
            }
        }
    }
}

/// How large it all is, and its left and top.
fn corner(hold: &Hold) -> (f32, [f32; 2]) {
    let k = hold.scale.min(1.6);
    (k, hold.corner())
}

/// The live drawing, with what is still to be done under it. `helicopter` has no lever that stays.
pub fn live(o: &mut Overlay, grip: &Grip, hold: &Hold, waits: Option<Deed>, helicopter: bool, wheels: bool, easy: bool) {
    let (k, [left, top]) = corner(hold);
    let (wide, tall) = (236.0 * k, 112.0 * k);
    o.panel([left, top], [wide, tall + if waits.is_some() { 30.0 * k } else { 0.0 }], 10.0 * k, BACK);
    let (middle, right) = ([left + 74.0 * k, top + 56.0 * k], left + 186.0 * k);
    let lit = |on: bool| if on { LIVE } else { QUIET };
    let small = 12.5 * k;
    match hold.device {
        Device::Keyboard | Device::None => {
            // The arrows as they lie, and the lever's two keys above and below it.
            let (w, gap) = (33.0 * k, 37.0 * k);
            let up = if hold.comfort.up { -grip.pull } else { grip.pull };
            for (at, on, name) in [([0.0, -0.5], up < 0.0, guns_core::key::UP), ([0.0, 0.5], up > 0.0, guns_core::key::DOWN), ([-1.0, 0.5], grip.right < 0.0, guns_core::key::LEFT), ([1.0, 0.5], grip.right > 0.0, guns_core::key::RIGHT)] {
                caption::key(o, [middle[0] + at[0] * gap, middle[1] + at[1] * gap - 5.0 * k], w, name, on, hold);
            }
            for (y, on, name) in [(-1.0, grip.push > 0.0, guns_core::key::W), (1.0, grip.push < 0.0, guns_core::key::S)] {
                caption::key(o, [right + 26.0 * k, middle[1] + y * 27.0 * k], w, name, on, hold);
            }
        }
        Device::Pad | Device::Touch | Device::Remote => {
            // Back on a stick is down in the picture. A thumb that points up goes up.
            let up = if hold.device == Device::Touch && !hold.comfort.pulls { grip.pull } else { -grip.pull };
            let up = if hold.comfort.up { -up } else { up };
            let r = 36.0 * k;
            o.ring(middle, r, 2.0 * k, QUIET);
            let on = grip.right != 0.0 || grip.pull != 0.0;
            let to = [middle[0] + (grip.right as f32).clamp(-1.0, 1.0) * r * 0.75, middle[1] - (up as f32).clamp(-1.0, 1.0) * r * 0.75];
            o.line(middle, to, 3.0 * k, lit(on));
            o.panel([to[0] - 9.0 * k, to[1] - 9.0 * k], [18.0 * k; 2], 9.0 * k, lit(on));
            if hold.device == Device::Pad && grip.flying {
                // In the helicopter and the small aeroplane the lever on a controller is the right stick: a small one, its knob up for more.
                let at = [right + 26.0 * k, middle[1]];
                let r = 16.0 * k;
                let on = grip.push != 0.0;
                o.ring(at, r, 2.0 * k, QUIET);
                let to = [at[0], at[1] - (grip.push as f32).clamp(-1.0, 1.0) * r * 0.8];
                o.line(at, to, 3.0 * k, lit(on));
                o.panel([to[0] - 5.5 * k, to[1] - 5.5 * k], [11.0 * k; 2], 5.5 * k, lit(on));
            } else {
                let [more, less] = match hold.device {
                    Device::Pad => ["RT", "LT"],
                    _ => ["+", "-"],
                };
                for (y, on, name) in [(-1.0, grip.push > 0.0, more), (1.0, grip.push < 0.0, less)] {
                    o.text(name, [right + 26.0 * k, middle[1] + y * 27.0 * k + 6.0 * k], Align::Middle, 16.0 * k, lit(on));
                }
            }
        }
    }
    let words = if easy || helicopter { ["LEAN", "CLIMB"] } else { ["ROLL", "PULL"] };
    let words = if helicopter { ["GO", "GO"] } else { words };
    let word = if grip.right != 0.0 && grip.pull == 0.0 { words[0] } else if grip.pull > 0.0 { words[1] } else if grip.pull < 0.0 { "PUSH" } else { "" };
    let word = if helicopter && grip.pull < 0.0 { words[0] } else { word };
    let word = if !wheels { word } else if grip.push > 0.0 { "GO" } else if grip.push < 0.0 { "BRAKE" } else if grip.right != 0.0 { "STEER" } else { "" };
    o.text(word, [middle[0], top + tall - 7.0 * k], Align::Middle, small, LIVE);

    // The lever.
    let (low, high) = (middle[1] + 40.0 * k, middle[1] - 40.0 * k);
    let x = right - 14.0 * k;
    o.line([x, high], [x, low], 2.0 * k, QUIET);
    if let Some(at) = grip.lever {
        o.line([x - 6.0 * k, (low + high) * 0.5], [x + 6.0 * k, (low + high) * 0.5], 1.5 * k, QUIET);
        let y = low + (high - low) * (at as f32).clamp(0.0, 1.0);
        let ink = if grip.brake { LIVE } else { WHITE };
        o.line([x - 11.0 * k, y], [x + 11.0 * k, y], 6.0 * k, ink);
        o.text(if grip.brake { "BRAKE" } else { "" }, [x, top + tall - 1.0 * k], Align::Middle, small, LIVE);
    } else if grip.push != 0.0 {
        let y = (low + high) * 0.5 - grip.push as f32 * 30.0 * k;
        o.line([x, (low + high) * 0.5], [x, y], 6.0 * k, LIVE);
    }
    if let Some(deed) = waits {
        o.text(deed.word(easy), [left + wide * 0.5, top + tall + 18.0 * k], Align::Middle, 16.0 * k, LIVE);
    }
}

/// The way to the page of controls, always in the same place: under the drawing, or where it was.
pub fn way_to_controls(o: &mut Overlay, hold: &Hold, under: f32) {
    let words = match hold.device {
        Device::Pad => "SELECT: CONTROLS",
        Device::Remote => "BACK: MENU",
        Device::Touch => "? CONTROLS",
        _ => "TAB: CONTROLS",
    };
    let (k, [left, top]) = corner(hold);
    let from = o.mark();
    o.text(words, [left + 2.0 * k, top + (under + 16.0) * k], Align::Left, 13.0 * k, QUIET);
    o.shade_since(from, [0.0, 0.0, 0.0, 0.45]);
}

/// How far down the drawing reaches, in its own units.
pub fn reach(drawn: bool, waits: bool) -> f32 {
    if !drawn { 0.0 } else if waits { 150.0 } else { 120.0 }
}

/// What is asked for, large in the middle at the bottom: the control, a word, and a mark for each thing there is.
pub fn asks(o: &mut Overlay, play: &Play, control: Option<(Move, &'static str)>, hold: &Hold) {
    let shown = control.map(|(control, words)| {
        let easy = words != play.now().map_or("", |d| d.word(false));
        let note = match (play.now(), control) {
            (Some(Deed::Round | Deed::Low), Move::Power(p)) if p < 0.0 => "TOO FAST FOR IT",
            (Some(Deed::Pull | Deed::Round | Deed::Low | Deed::Over), Move::Power(_)) => "SPEED FIRST",
            // Its two buttons are not a lever.
            (Some(Deed::Faster), _) if hold.device == Device::Remote => "ONE PRESS, AND IT STAYS ON",
            (Some(Deed::Brake), _) if hold.device == Device::Remote => "KEEP HOLDING IT",
            (deed, _) => deed.map_or("", |d| if play.own() { d.note_own() } else { d.note(easy) }),
        };
        (control, [words, note])
    });
    let (tall, middle) = hold.large(o.width);
    // Beside the dials the edge of the picture is near on one side.
    let most = 2.0 * middle[0].min(o.width - middle[0]) - 40.0;
    asks_at(o, play, shown, play.ticked().map_or("", |(d, _)| d.word(false)), hold, Place { tall, middle, most });
}

/// How tall it is, where its middle is, and the most that it may be across.
pub(super) struct Place {
    pub tall: f32,
    pub middle: [f32; 2],
    pub most: f32,
}

/// The same in another place, for people who share a screen, and with other words for what has just been ticked.
pub(super) fn asks_at(o: &mut Overlay, play: &Play, shown: Option<(Move, [&str; 2])>, ticked: &str, hold: &Hold, Place { tall, middle, most }: Place) {
    if let Some((_, t)) = play.ticked() {
        // It flashes, and is ticked.
        let words = ticked;
        let size = tall * 0.30;
        let size = size.min(size * (0.6 * (most + 40.0)).min(most - 2.1 * tall) / Overlay::text_width(words, size).max(1.0));
        let wide = Overlay::text_width(words, size) + 2.1 * tall;
        let grow = 1.0 + 0.10 * (1.0 - t);
        let (w, h) = (wide * grow, tall * grow);
        o.panel([middle[0] - w * 0.5, middle[1] - h * 0.5], [w, h], 14.0, [DONE[0] * 0.5, DONE[1] * 0.5, DONE[2] * 0.5, 0.75 - 0.25 * t]);
        let at = [middle[0] - wide * 0.5 + 0.75 * tall, middle[1]];
        let d = tall * 0.2;
        o.line([at[0] - d, at[1]], [at[0] - 0.25 * d, at[1] + 0.75 * d], 8.0, WHITE);
        o.line([at[0] - 0.25 * d, at[1] + 0.75 * d], [at[0] + 1.2 * d, at[1] - 0.9 * d], 8.0, WHITE);
        o.text(words, [at[0] + 0.55 * tall, middle[1] + size * 0.5], Align::Left, size, WHITE);
    } else if let Some((control, words)) = shown {
        let both = play.now().is_some_and(Deed::both_ways);
        caption::large(o, control, words, both, hold, middle, tall, most);
    }
    let n = play.marks().len() as f32;
    let step = 24.0 * hold.scale.min(1.4);
    let y = middle[1] - tall * 0.5 - 0.7 * step;
    for (i, done) in play.marks().iter().enumerate() {
        let x = middle[0] + (i as f32 - (n - 1.0) * 0.5) * step;
        let r = 0.27 * step;
        if *done { o.panel([x - r, y - r], [2.0 * r; 2], r, DONE) } else { o.ring([x, y], r, 2.0, QUIET) }
    }
}

/// Whether a finger here is on the way to the controls: -1..1 right and up.
pub fn on_controls(hold: &Hold, wide: f32, under: f32, at: [f32; 2]) -> bool {
    let (k, [left, top]) = corner(hold);
    let (x, y) = ((at[0] + 1.0) * 0.5 * wide, (1.0 - at[1]) * 0.5 * HEIGHT);
    (left - 20.0 * k..left + 170.0 * k).contains(&x) && (top + (under - 14.0) * k..top + (under + 34.0) * k).contains(&y)
}

/// Seconds of flying with something in each hand before the drawing goes, and that it takes to have been away.
#[derive(Clone, Copy, Debug, Default)]
pub struct Practice {
    /// How long ago each was last begun, and whether it is on now: right, pull, more and less.
    on: [bool; 4],
    since: [f64; 4],
}

impl Practice {
    /// Which of the four have just been used again, after a while without.
    pub fn uses(&mut self, grip: &Grip, dt: f64) -> [bool; 4] {
        let now = [grip.right.abs() > 0.2, grip.pull > 0.2, grip.push > 0.2, grip.push < -0.2];
        std::array::from_fn(|i| {
            self.since[i] += dt;
            let began = now[i] && !self.on[i] && self.since[i] > 3.0;
            if began {
                self.since[i] = 0.0;
            }
            self.on[i] = now[i];
            began
        })
    }
}

