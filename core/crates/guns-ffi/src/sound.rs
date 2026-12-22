//! The game's sound, for an audio thread.

use crate::Engine;
use guns_app::guns_audio::{Board, Synth};
use std::sync::Arc;

pub struct Sound {
    board: Arc<Board>,
    synth: Synth,
}

/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_create(engine: *const Engine, rate: f64) -> *mut Sound {
    // SAFETY: promised by the caller.
    let Some(engine) = (unsafe { engine.as_ref() }) else { return std::ptr::null_mut() };
    log::info!("sound at {rate} samples a second");
    Box::into_raw(Box::new(Sound { board: engine.board.clone(), synth: Synth::new(rate as f32, engine.bank.clone()) }))
}

/// # Safety
/// `sound` must be live and used by no other thread meanwhile, and `left` and `right` must each have room
/// for `frames` and not overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_render(sound: *mut Sound, left: *mut f32, right: *mut f32, frames: u32) {
    // SAFETY: promised by the caller.
    let Some(sound) = (unsafe { sound.as_mut() }) else { return };
    if left.is_null() || right.is_null() {
        return;
    }
    let frames = frames as usize;
    // SAFETY: promised by the caller. The memory is cleared first, because it may never have been written.
    let (left, right) = unsafe {
        left.write_bytes(0, frames);
        right.write_bytes(0, frames);
        (std::slice::from_raw_parts_mut(left, frames), std::slice::from_raw_parts_mut(right, frames))
    };
    sound.synth.render(&sound.board.read(), left, right);
}

/// # Safety
/// `sound` must come from [`guns_sound_create`] and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_destroy(sound: *mut Sound) {
    if !sound.is_null() {
        // SAFETY: it was made by `Box::into_raw`, and the caller gives it up.
        drop(unsafe { Box::from_raw(sound) });
    }
}
