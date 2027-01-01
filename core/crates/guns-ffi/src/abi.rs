//! The Rust side of `include/guns.h`. `tests/header.rs` compiles the header and compares the two.

use guns_core::{HANDS, Held};
use std::ffi::{c_char, c_void};

pub const VERSION: u32 = 3;

pub mod start {
    pub const DEMO: u32 = 1 << 0;
    pub const MAC: u32 = 1 << 1;
    pub const METALFX: u32 = 1 << 2;
    pub const PICTURES: u32 = 1 << 3;
    pub const PHONE: u32 = 1 << 4;
    pub const HANGAR: u32 = 1 << 8;
    pub const SPACE: u32 = 1 << 11;
    pub const RALLY: u32 = 1 << 12;
    pub const MARINES: u32 = 1 << 14;
    pub const PASS: u32 = 1 << 15;
    pub const WOODS: u32 = 1 << 13;
    pub const CITY: u32 = 1 << 17;
    pub const PACIFIC: u32 = 1 << 16;
    pub const BASE: u32 = 1 << 18;
    /// The ones that begin on foot at the base: a check of the couch or a timing run, never a player.
    pub const CHECKS: u32 = BASE | RALLY | MARINES | PASS | WOODS | CITY;
}

pub mod feedback {
    pub const SYSTEM_BACK: u32 = 1 << 0;
    pub const KEEP_AWAKE: u32 = 1 << 1;
    pub const TIMING: u32 = 1 << 2;
    pub const SAVE: u32 = 1 << 3;
    pub const PICTURE: u32 = 1 << 5;
    pub const QUIET: u32 = 1 << 4;
}

/// `GunsFeedback.buttons`: what a phone's page has under its thumbs. The numbers are `guns_app::Buttons`.
pub mod buttons {
    pub const NONE: u32 = 0;
    pub const SPEED: u32 = 1;
    pub const POWER: u32 = 2;
    pub const GO_AROUND: u32 = 3;
    pub const HEIGHT: u32 = 4;
    pub const LEVER: u32 = 5;
    pub const TILTED: u32 = 6;
    pub const TILTED_HELICOPTER: u32 = 7;
    pub const FIGHT: u32 = 8;
}

/// `GunsTouch.phase`.
pub mod touch {
    pub const DOWN: u32 = 1;
    pub const MOVE: u32 = 2;
    pub const UP: u32 = 3;
    /// The system took the finger away: a call, or a gesture of its own. It lifts, and nothing comes of it.
    pub const LOST: u32 = 4;
}

/// `GunsTouch.on`: what a finger is on.
pub mod on {
    pub const PICTURE: u32 = 0;
    pub const FASTER: u32 = 1;
    pub const SLOWER: u32 = 2;
    pub const VIEW: u32 = 3;
    pub const WHEELS: u32 = 4;
    pub const CENTRE: u32 = 5;
    pub const LEVER: u32 = 6;
    pub const BRAKE: u32 = 7;
}

pub type Log = Option<unsafe extern "C" fn(level: u32, text: *const c_char, len: u32)>;

#[repr(C)]
pub struct Config {
    pub version: u32,
    pub flags: u32,
    pub layer: *mut c_void,
    pub width: u32,
    pub height: u32,
    pub log: Log,
    pub saved: *const u8,
    pub assets: *const c_char,
    pub saved_len: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Frame {
    pub shown_at: f64,
    pub width: u32,
    pub height: u32,
    /// Everything that is held, and how many of these there are.
    pub held: [Held; HANDS],
    pub count: u32,
    pub reconnected: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Feedback {
    pub flags: u32,
    /// A `buttons` value: what a phone's page has under its thumbs.
    pub buttons: u32,
    /// One for each of the frame's `held`, in its order.
    pub hands: [Hand; HANDS],
    /// And which each was, as the app numbers them: 0 for the glass of a phone.
    pub ids: [u32; HANDS],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Hand {
    /// 1 to 4, or 0 for nobody.
    pub player: u32,
    pub rumble_low: f32,
    pub rumble_high: f32,
}

/// A finger coming down, moving or lifting on the glass of a phone.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub finger: u32,
    pub phase: u32,
    pub on: u32,
    /// In points, from the left and the top of the glass.
    pub x: f32,
    pub y: f32,
    /// Seconds on any clock, when it happened.
    pub time: f64,
}

/// How a phone is held: where three of its edges point.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Axes {
    /// Its right-hand edge, as it is when the phone is held upright.
    pub right: [f32; 3],
    /// Its top edge.
    pub top: [f32; 3],
    /// Out of the glass, at whoever holds it.
    pub out: [f32; 3],
}

/// What a phone's page has under its thumbs, in points on the glass.
#[repr(C)]
pub struct Controls {
    /// A `buttons` value.
    pub buttons: u32,
    pub reserved: u32,
    /// Round button caption or dogfight throttle setting. Zero-terminated UTF-8, good until the engine is destroyed.
    pub title: *const c_char,
    /// Left, top, width and height. Nothing there has a width of 0.
    pub slower: [f32; 4],
    pub faster: [f32; 4],
    pub view: [f32; 4],
    pub wheels: [f32; 4],
    pub centre: [f32; 4],
    /// The lever as a finger finds it, the line inside it that its handle moves along, and where the handle is on it.
    pub lever: [f32; 4],
    pub track: [f32; 4],
    pub handle: [f32; 4],
}
