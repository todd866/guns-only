//! Input, in two stages. A shell reports the raw hardware as [`DeviceInput`]. The core turns that
//! into [`Controls`], the pilot's intent, which is all the simulation ever sees and all a replay
//! needs to store.

/// Which kind of hardware the player last touched. The game has a different set of rules for each
/// of the first two, not just a different button map.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Device {
    #[default]
    None = 0,
    /// Any controller with two sticks and triggers.
    Pad = 1,
    /// Apple's Siri Remote: one thumb on a small touch pad, a click, and two spare buttons.
    Remote = 2,
    Keyboard = 3,
    /// Thumbs on the picture itself. `left` is the one that flies and `right` a second one, both measured from
    /// where they came down, right and up; `triggers` are the page's buttons for slower and faster.
    Touch = 4,
}

impl Device {
    pub fn from_u32(v: u32) -> Device {
        match v {
            1 => Device::Pad,
            2 => Device::Remote,
            3 => Device::Keyboard,
            4 => Device::Touch,
            _ => Device::None,
        }
    }
}

/// Button bits in [`DeviceInput::buttons`].
pub mod button {
    pub const A: u32 = 1 << 0;
    pub const B: u32 = 1 << 1;
    pub const X: u32 = 1 << 2;
    pub const Y: u32 = 1 << 3;
    pub const LB: u32 = 1 << 4;
    pub const RB: u32 = 1 << 5;
    pub const L3: u32 = 1 << 6;
    pub const R3: u32 = 1 << 7;
    pub const UP: u32 = 1 << 8;
    pub const DOWN: u32 = 1 << 9;
    pub const LEFT: u32 = 1 << 10;
    pub const RIGHT: u32 = 1 << 11;
    /// Start, or the remote's Back button. It pauses in flight and goes back in a menu.
    pub const MENU: u32 = 1 << 12;
    pub const OPTIONS: u32 = 1 << 13;
    /// The remote's pad pressed in the middle, or anywhere on a remote that has no ring.
    pub const CLICK: u32 = 1 << 14;
    pub const PLAY_PAUSE: u32 = 1 << 15;
    /// A second finger beside a steering thumb. Sent as edges only.
    pub const SECOND_DOWN: u32 = 1 << 16;
    pub const SECOND_TAP: u32 = 1 << 17;
}

/// Key bits in [`DeviceInput::keys`], named for what is printed on an American keyboard.
pub mod key {
    pub const UP: u32 = 1 << 0;
    pub const DOWN: u32 = 1 << 1;
    pub const LEFT: u32 = 1 << 2;
    pub const RIGHT: u32 = 1 << 3;
    pub const A: u32 = 1 << 4;
    pub const D: u32 = 1 << 5;
    pub const W: u32 = 1 << 6;
    pub const S: u32 = 1 << 7;
    pub const SPACE: u32 = 1 << 8;
    pub const G: u32 = 1 << 9;
    pub const H: u32 = 1 << 10;
    pub const R: u32 = 1 << 11;
    pub const T: u32 = 1 << 12;
    pub const C: u32 = 1 << 13;
    pub const P: u32 = 1 << 14;
    pub const I: u32 = 1 << 15;
    pub const J: u32 = 1 << 16;
    pub const K: u32 = 1 << 17;
    pub const L: u32 = 1 << 18;
    pub const ENTER: u32 = 1 << 19;
    pub const ESCAPE: u32 = 1 << 20;
    pub const X: u32 = 1 << 21;
    pub const TAB: u32 = 1 << 22;
    /// Either shift key.
    pub const SHIFT: u32 = 1 << 23;
    pub const ONE: u32 = 1 << 24;
    pub const TWO: u32 = 1 << 25;
    pub const THREE: u32 = 1 << 26;
    pub const B: u32 = 1 << 27;
    pub const DIM: u32 = 1 << 28;
    pub const BRIGHTEN: u32 = 1 << 29;
    pub const V: u32 = 1 << 30;
    pub const Z: u32 = 1 << 31;
}

/// Raw hardware state, sampled once per display frame. Plain data, so it can cross a C or
/// WebAssembly boundary unchanged.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeviceInput {
    /// A [`Device`] value.
    pub device: u32,
    /// Buttons held now: [`button`] bits. On the remote, the four directions are its ring.
    pub buttons: u32,
    /// Buttons that went down since the last sample, even if they are already up again: a click can be
    /// shorter than a frame.
    pub pressed: u32,
    /// The same for the keyboard: [`key`] bits.
    pub keys: u32,
    pub keys_pressed: u32,
    /// Sticks, -1..1, x to the right and y up (stick pushed away from the player).
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// Left and right triggers, 0..1.
    pub triggers: [f32; 2],
    /// Thumb position on the remote's pad, -1..1, x right and y up. Holds its last value when the
    /// thumb lifts; read [`DeviceInput::touching`] first.
    pub touch: [f32; 2],
    /// 1 while a thumb rests on the pad. On glass, 1 once it has begun to slide; until then it may be a tap,
    /// which is reported as a press of [`button::A`] where `touch` says.
    pub touching: u32,
    /// How many controllers are connected, so menus can offer the right mode.
    pub pads: u32,
}

/// One of the things that people hold, as a shell reports it. A shell gives each a number when it first sees it, never
/// uses a number twice, and leaves out what is no longer there.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub id: u32,
    /// The same for two of one model, so that a controller that comes back can be known again. 0 when nothing is known. With
    /// [`UNSURE`] in it the letters on its buttons may not lie where most makers put them.
    pub model: u32,
    pub input: DeviceInput,
}

pub const UNSURE: u32 = 1 << 31;

/// The most that a shell reports at once: four controllers, a remote or two, and a keyboard.
pub const HANDS: usize = 8;

/// What the pilot asks the jet to do this tick. Normalised, already filtered and shaped.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// -1 full push .. +1 full pull.
    pub pitch: f64,
    /// -1 left .. +1 right.
    pub roll: f64,
    /// -1 left pedal .. +1 right pedal.
    pub yaw: f64,
    /// 0 idle .. 1 military power .. 2 full afterburner.
    /// 0 is all the way back, and puts out the speed brake, or on the ground the wheel brakes. 1 is dry, 2 full
    /// afterburner. Idle without the brake is a little more than nothing: see `hands::SHORT`.
    pub throttle: f64,
    /// The separate, momentary speed brake. Leaves the power lever alone.
    pub speed_brake: bool,
    pub trigger: bool,
    /// On the runway nobody steers for him.
    pub unhelped: bool,
    /// Ask the flight controls for more than the comfortable limit, at the cost of energy.
    pub override_limit: bool,
    /// The pilot's hand is off the power, so the jet may set it where it knows best: on final approach.
    pub power_free: bool,
    /// The wheels are looked after, because there is nothing in the hand to work them with.
    pub wheels_free: bool,
    /// Bank the score and go home.
    pub go_home: bool,
    /// Change the padlocked target this tick.
    pub next_target: bool,
}
