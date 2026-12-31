//! The audio thread must never ask for memory.

use guns_audio::{Bank, Board, Cue, Heard, Place, Synth, Wearing};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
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
    let bank = Bank::default();
    for pack in ["flight", "helo", "ground", "anthem"] {
        bank.open(&std::fs::read(format!("{}/../../assets/sound/{pack}.gsn", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    }
    let (board, mut synth) = (Board::default(), Synth::new(48_000.0, Arc::new(bank)));
    let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
    let mut heard = Heard { playing: 1.0, volume: 1.0, alive: 1.0, power: 1.0, burner: 1.0, q: 3e4, ..Default::default() };
    let before = ASKED.load(Ordering::Relaxed);
    for i in 0..900 {
        heard.clock = i as f32 * 0.01;
        heard.outside = (i / 50 % 2) as f32;
        (heard.craft, heard.rotor, heard.lift, heard.slap) = ((i / 70 % 3) as f32, 1.0, 1.0, 1.0);
        (heard.many, heard.ship, heard.winch, heard.near) = ((i / 110 % 2) as f32, 1.0, 1.0, 1.0);
        (heard.song, heard.crowd, heard.stand, heard.over) = (i as f32 * 0.12, (i / 90 % 2) as f32, 0.5, (i / 60 % 2) as f32);
        heard.set_place(Place::ALL[i / 40 % Place::ALL.len()]);
        heard.wear(Wearing::ALL[i / 7 % Wearing::ALL.len()]);
        heard.far = if i < 40 { 0.0 } else { (i % 90) as f32 * 9.0 };
        heard.clearance = 61.0;
        heard.ridge = (i % 20) as f32 / 20.0;
        heard.bank_left = 0.8;
        heard.cue(Cue::ALL[i % Cue::ALL.len()]);
        board.write(&heard);
        synth.render(&board.read(), &mut left, &mut right);
    }
    assert_eq!(ASKED.load(Ordering::Relaxed), before);
    assert!(left.iter().any(|x| *x != 0.0));
}
