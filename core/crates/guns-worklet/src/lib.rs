//! The synthesiser alone, small enough to hand to a browser's audio thread, which has a memory of its own.
//! See apps/web/sound.js and apps/web/worklet.js.
//!
//! The page posts a [`Heard`] as an array of numbers. The worklet writes it where [`guns_sound_heard`]
//! says, asks for samples, and reads them where [`guns_sound_left`] says, the right side straight after.

use guns_audio::{Heard, Synth};

/// Most samples that can be asked for at once.
const MOST: usize = 1024;

pub struct Voice {
    synth: Synth,
    heard: [f32; Heard::SIZE],
    out: [[f32; MOST]; 2],
}

#[unsafe(no_mangle)]
pub extern "C" fn guns_sound_new(rate: f32) -> *mut Voice {
    Box::into_raw(Box::new(Voice { synth: Synth::new(rate), heard: [0.0; Heard::SIZE], out: [[0.0; MOST]; 2] }))
}

/// How many numbers a `Heard` is.
#[unsafe(no_mangle)]
pub extern "C" fn guns_sound_size() -> usize {
    Heard::SIZE
}

/// # Safety
/// `voice` must come from [`guns_sound_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_heard(voice: *mut Voice) -> *mut f32 {
    // SAFETY: promised by the caller.
    unsafe { (&raw mut (*voice).heard).cast() }
}

/// # Safety
/// `voice` must come from [`guns_sound_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_left(voice: *mut Voice) -> *mut f32 {
    // SAFETY: promised by the caller.
    unsafe { (&raw mut (*voice).out).cast() }
}

/// Makes `frames` samples and returns how far after the left side the right one begins, in samples.
///
/// # Safety
/// `voice` must come from [`guns_sound_new`] and be used by one thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_render(voice: *mut Voice, frames: usize) -> usize {
    // SAFETY: promised by the caller.
    let Voice { synth, heard, out: [left, right] } = unsafe { &mut *voice };
    let frames = frames.min(MOST);
    synth.render(&Heard::from_array(heard), &mut left[..frames], &mut right[..frames]);
    MOST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sounds_like_the_synthesiser() {
        let heard = Heard { playing: 1.0, volume: 1.0, alive: 1.0, q: 26_000.0, power: 0.5, ..Default::default() };
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        let mut synth = Synth::new(48_000.0);
        let voice = guns_sound_new(48_000.0);
        // SAFETY: a live voice on one thread, read within its bounds, and given back once.
        unsafe {
            guns_sound_heard(voice).cast::<[f32; Heard::SIZE]>().write(heard.to_array());
            for _ in 0..100 {
                let gap = guns_sound_render(voice, 128);
                synth.render(&heard, &mut left, &mut right);
                let out = guns_sound_left(voice);
                assert_eq!(std::slice::from_raw_parts(out, 128), left);
                assert_eq!(std::slice::from_raw_parts(out.add(gap), 128), right);
            }
            drop(Box::from_raw(voice));
        }
        assert!(left.iter().any(|x| *x != 0.0));
    }
}
