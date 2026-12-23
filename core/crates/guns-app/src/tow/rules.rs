//! The figures it is judged by, all in one place, because some of them may be put right.

use guns_core::units::FT;

/// Metres a second in a mile an hour.
const MPH: f64 = 0.447_04;

/// Nothing comes nearer than this to an aircraft that is moved, metres: 25 feet. (AFMAN 11-218, 3.7.)
pub const ROOM: f64 = 25.0 * FT;
/// And this where somebody walks at the wing and watches it: 10 feet. (The same.)
pub const WATCHED: f64 = 10.0 * FT;
/// No faster than those who walk with it. (FAA AC 00-65, 8m.) As a number it is the rule of other bases, seen only in extracts,
/// and is to be compared with the Air Force's own driving book: 5 mph.
pub const WALK: f64 = 5.0 * MPH;
/// Everybody on the ramp: the same, 15 mph.
pub const RAMP: f64 = 15.0 * MPH;
/// How far the nose wheel may be turned. The real figure is not public. (invented)
pub const TURN: f64 = 60.0;
/// A bang in the bar that people look round at, m/s, and how near the mark is near enough, metres and degrees. (invented)
pub const BANG: f64 = 0.35;
pub const NEAR: f64 = 1.6;
pub const STRAIGHT: f64 = 9.0;
/// Seconds to do something about "stop" before it is done by whoever sits in the cockpit on the brakes. (invented)
pub const REACTS: f64 = 1.8;
/// How far back it is put after something went wrong: ten feet. (invented)
pub const BACK: f64 = 10.0 * FT;
