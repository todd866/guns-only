//! The synthesiser alone, small enough to hand to a browser's audio thread, which has a memory of its own.
//! See apps/web/sound.js and apps/web/worklet.js.
//!
//! The page posts a [`Heard`] as an array of numbers. The worklet writes it where [`guns_sound_heard`]
//! says, asks for samples, and reads them where [`guns_sound_left`] says, the right side straight after.
//!
//! The same program opens packs of recordings, on another thread again: see apps/web/opener.js. Their samples
//! come to the worklet one clip at a time through [`guns_sound_room`] and [`guns_sound_clip`].

use guns_audio::bank::{Clip, Take, clips_in, unsqueeze};
use guns_audio::{Bank, Heard, Synth};
use std::sync::Arc;

/// Most samples that can be asked for at once.
const MOST: usize = 1024;

pub struct Voice {
    synth: Synth,
    bank: Arc<Bank>,
    /// Where the next clip is written.
    coming: Vec<i16>,
    heard: [f32; Heard::SIZE],
    out: [[f32; MOST]; 2],
}

#[unsafe(no_mangle)]
pub extern "C" fn guns_sound_new(rate: f32) -> *mut Voice {
    let bank = Arc::<Bank>::default();
    let synth = Synth::new(rate, bank.clone());
    Box::into_raw(Box::new(Voice { synth, bank, coming: Vec::new(), heard: [0.0; Heard::SIZE], out: [[0.0; MOST]; 2] }))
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
    let Voice { synth, heard, out: [left, right], .. } = unsafe { &mut *voice };
    let frames = frames.min(MOST);
    synth.render(&Heard::from_array(heard), &mut left[..frames], &mut right[..frames]);
    MOST
}

/// Room for a clip of so many samples. The program's memory may have moved afterwards.
///
/// # Safety
/// As [`guns_sound_render`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_room(voice: *mut Voice, samples: usize) -> *mut i16 {
    // SAFETY: promised by the caller.
    let voice = unsafe { &mut *voice };
    voice.coming = vec![0; samples];
    voice.coming.as_mut_ptr()
}

/// The clip that was written there is this one.
///
/// # Safety
/// As [`guns_sound_render`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_sound_clip(voice: *mut Voice, clip: usize, rate: f32) {
    // SAFETY: promised by the caller.
    let voice = unsafe { &mut *voice };
    let samples = std::mem::take(&mut voice.coming);
    if let Some(clip) = Clip::ALL.get(clip) {
        voice.bank.give(*clip, Take { rate, samples });
    }
}

/// A pack being opened, clip by clip.
pub struct Opening {
    pack: Vec<u8>,
    next: usize,
    take: Take,
}

#[unsafe(no_mangle)]
pub extern "C" fn guns_pack_new(bytes: usize) -> *mut Opening {
    Box::into_raw(Box::new(Opening { pack: vec![0; bytes], next: 0, take: Take { rate: 0.0, samples: Vec::new() } }))
}

/// Where to write the pack.
///
/// # Safety
/// `opening` must come from [`guns_pack_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_pack_bytes(opening: *mut Opening) -> *mut u8 {
    // SAFETY: promised by the caller.
    unsafe { &mut *opening }.pack.as_mut_ptr()
}

/// Opens the next clip and says which it is, or -1 after the last and -2 if the pack is damaged.
///
/// # Safety
/// `opening` must come from [`guns_pack_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_pack_next(opening: *mut Opening) -> i32 {
    // SAFETY: promised by the caller.
    let o = unsafe { &mut *opening };
    let Ok(clips) = clips_in(&o.pack) else { return -2 };
    let Some((clip, bytes)) = clips.get(o.next) else { return -1 };
    match unsqueeze(bytes) {
        Ok(take) => o.take = take,
        Err(_) => return -2,
    }
    o.next += 1;
    *clip as i32
}

/// # Safety
/// `opening` must come from [`guns_pack_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_pack_samples(opening: *const Opening) -> *const i16 {
    // SAFETY: promised by the caller.
    unsafe { &*opening }.take.samples.as_ptr()
}

/// # Safety
/// `opening` must come from [`guns_pack_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_pack_count(opening: *const Opening) -> usize {
    // SAFETY: promised by the caller.
    unsafe { &*opening }.take.samples.len()
}

/// # Safety
/// `opening` must come from [`guns_pack_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guns_pack_rate(opening: *const Opening) -> f32 {
    // SAFETY: promised by the caller.
    unsafe { &*opening }.take.rate
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opened on one side and played on the other, it is the synthesiser with its recordings.
    #[test]
    fn it_sounds_like_the_synthesiser() {
        let pack = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sound/flight.gsn")).unwrap();
        let bank = Arc::<Bank>::default();
        bank.open(&pack).unwrap();
        let heard = Heard { playing: 1.0, volume: 1.0, alive: 1.0, q: 26_000.0, power: 0.5, ..Default::default() };
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        let mut synth = Synth::new(48_000.0, bank);
        let voice = guns_sound_new(48_000.0);
        let opening = guns_pack_new(pack.len());
        // SAFETY: a live voice and pack on one thread, read within their bounds, and given back once.
        unsafe {
            std::ptr::copy_nonoverlapping(pack.as_ptr(), guns_pack_bytes(opening), pack.len());
            let mut clips = 0;
            loop {
                let clip = guns_pack_next(opening);
                if clip < 0 {
                    assert_eq!(clip, -1);
                    break;
                }
                let n = guns_pack_count(opening);
                std::ptr::copy_nonoverlapping(guns_pack_samples(opening), guns_sound_room(voice, n), n);
                guns_sound_clip(voice, clip as usize, guns_pack_rate(opening));
                clips += 1;
            }
            assert!(clips > 8);
            drop(Box::from_raw(opening));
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
