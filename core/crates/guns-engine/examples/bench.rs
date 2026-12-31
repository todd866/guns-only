//! Measures CPU cost and memory footprint of 1 engine and 4 engines running simultaneously
//! at 48 kHz audio output (both 96 kHz 2x oversampled and 48 kHz 1x modes).
//!
//! Run with:
//!   cargo run --locked --profile quick -p guns-engine --example bench
//!   cargo run --locked --release -p guns-engine --example bench
//!
//! Plays no audio and needs no display. For Apple TV 4K evidence, run this binary on Apple silicon / Apple TV;
//! Linux numbers below are reference measurements on this worker only.

use guns_engine::{DriveState, EngineSpec, EngineSynth};
use std::hint::black_box;
use std::time::Instant;

const OUT_RATE: f32 = 48_000.0;
const BLOCK: usize = 128; // 2.667 ms audio callback at 48 kHz
const SECONDS: usize = 20;

fn drive_at(block_idx: usize, offset: usize) -> DriveState {
    // Cycle across idle, full-throttle pull, and overrun so branch predictors see real load variety.
    let t = ((block_idx + offset * 73) * BLOCK) as f32 / OUT_RATE;
    let phase = t % 12.0;
    if phase < 3.0 {
        DriveState { rpm: 690.0, throttle: 0.0, load: 0.08, gear: 1, speed_mps: 0.0, cabin: 0.0 }
    } else if phase < 8.5 {
        let u = (phase - 3.0) / 5.5;
        DriveState { rpm: 1_200.0 + 3_400.0 * u, throttle: 1.0, load: 0.92, gear: (1 + (u * 4.0) as u8).min(5), speed_mps: 5.0 + 35.0 * u, cabin: 0.0 }
    } else {
        let u = (phase - 8.5) / 3.5;
        DriveState { rpm: 4_200.0 - 2_800.0 * u, throttle: 0.0, load: -0.75 * (1.0 - 0.5 * u), gear: 3, speed_mps: 32.0 - 20.0 * u, cabin: 0.0 }
    }
}

fn measure(count: usize, oversample: usize) {
    let spec = EngineSpec::pickup_v8();
    let mut engines: Vec<Box<EngineSynth>> =
        (0..count).map(|_| Box::new(EngineSynth::with_spec_and_oversample(spec, OUT_RATE, oversample))).collect();
    let mut left = [0.0f32; BLOCK];
    let mut right = [0.0f32; BLOCK];
    let mut mix_l = [0.0f32; BLOCK];
    let mut mix_r = [0.0f32; BLOCK];

    // Warmup 1 second.
    let warmup_blocks = (OUT_RATE as usize) / BLOCK;
    for b in 0..warmup_blocks {
        for (i, eng) in engines.iter_mut().enumerate() {
            eng.render(drive_at(b, i), &mut left, &mut right);
        }
    }

    let total_blocks = (SECONDS * OUT_RATE as usize) / BLOCK;
    let mut block_us = Vec::with_capacity(total_blocks);
    let mut sink = 0.0f32;
    let start_all = Instant::now();
    for b in 0..total_blocks {
        let t0 = Instant::now();
        mix_l.fill(0.0);
        mix_r.fill(0.0);
        for (i, eng) in engines.iter_mut().enumerate() {
            eng.render(black_box(drive_at(b, i)), &mut left, &mut right);
            for k in 0..BLOCK {
                mix_l[k] += left[k];
                mix_r[k] += right[k];
            }
        }
        sink += black_box(mix_l[0] + mix_r[BLOCK - 1]);
        block_us.push(t0.elapsed().as_secs_f64() * 1.0e6);
    }
    let elapsed_s = start_all.elapsed().as_secs_f64();
    black_box(sink);

    block_us.sort_by(f64::total_cmp);
    let ms_per_audio_s = (elapsed_s / SECONDS as f64) * 1.0e3;
    let core_pct = (elapsed_s / SECONDS as f64) * 100.0;
    let p50_us = block_us[block_us.len() / 2];
    let p99_us = block_us[(block_us.len() * 99) / 100];
    let max_us = *block_us.last().unwrap_or(&0.0);
    let callback_budget_us = (BLOCK as f64 / f64::from(OUT_RATE)) * 1.0e6;
    let sim_khz = (OUT_RATE * oversample as f32) / 1_000.0;

    println!(
        "{count}x V8 @ {sim_khz:4.0} kHz ({oversample}x OS): {ms_per_audio_s:6.2} ms/s ({core_pct:5.2}% of 1 core) | \
         128-smp cb p50={p50_us:5.1} us p99={p99_us:5.1} us max={max_us:6.1} us (budget {callback_budget_us:.0} us)"
    );
}

fn main() {
    let bytes_one = std::mem::size_of::<EngineSynth>();
    println!("EngineSynth footprint: {:.1} KiB each, {:.1} KiB for 4 engines", bytes_one as f64 / 1024.0, (4 * bytes_one) as f64 / 1024.0);
    println!("Workload: {SECONDS} s of 48 kHz stereo in {BLOCK}-sample blocks (idle -> WOT pull -> overrun)");
    println!("---");
    measure(1, 2);
    measure(4, 2);
    measure(1, 1);
    measure(4, 1);
}
