//! The audio thread must never ask for memory.

use guns_audio::{Board, Cue, Heard, Synth};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static ASKED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: everything is passed on to the system.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.fetch_add(1, Ordering::Relaxed);
        // SAFETY: promised by the caller.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        ASKED.fetch_add(1, Ordering::Relaxed);
        // SAFETY: promised by the caller.
        unsafe { System.dealloc(at, layout) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn sound_is_made_without_asking_for_memory() {
    let (board, mut synth) = (Board::default(), Synth::new(48_000.0));
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    let mut heard = Heard { playing: 1.0, volume: 1.0, alive: 1.0, power: 1.0, burner: 1.0, q: 3e4, ..Default::default() };
    let before = ASKED.load(Ordering::Relaxed);
    for i in 0..400 {
        heard.clock = i as f32 * 0.01;
        heard.outside = (i / 50 % 2) as f32;
        heard.cue(Cue::ALL[i % Cue::ALL.len()]);
        board.write(&heard);
        synth.render(&board.read(), &mut left, &mut right);
    }
    assert_eq!(ASKED.load(Ordering::Relaxed), before);
    assert!(left.iter().any(|x| *x != 0.0));
}
