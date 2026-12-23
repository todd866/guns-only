//! The Rust side of `include/guns.h`. `tests/header.rs` compiles the header and compares the two.

use guns_core::{HANDS, Held};
use std::ffi::{c_char, c_void};

pub const VERSION: u32 = 2;

pub mod start {
    pub const DEMO: u32 = 1 << 0;
    pub const MAC: u32 = 1 << 1;
    pub const METALFX: u32 = 1 << 2;
    pub const PICTURES: u32 = 1 << 3;
}

pub mod feedback {
    pub const SYSTEM_BACK: u32 = 1 << 0;
    pub const KEEP_AWAKE: u32 = 1 << 1;
    pub const TIMING: u32 = 1 << 2;
    pub const SAVE: u32 = 1 << 3;
    pub const PICTURE: u32 = 1 << 5;
    pub const QUIET: u32 = 1 << 4;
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
    pub reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Feedback {
    pub flags: u32,
    /// In the order of the frame's `held`.
    pub hands: [Hand; HANDS],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Hand {
    /// 1 to 4, or 0 for nobody.
    pub player: u32,
    pub rumble_low: f32,
    pub rumble_high: f32,
}
