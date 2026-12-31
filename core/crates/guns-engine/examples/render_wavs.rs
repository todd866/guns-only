//! Renders 10-15 s WAV clips of the finished physical engines driven directly by the game's real
//! `guns_flight::car::Car` simulation, and prints broadcast loudness, TV loudness, true peak,
//! click score, and 9-band octave levels. Never plays audio aloud.
//!
//! Usage:
//!   cargo run --locked --profile quick -p guns-engine --example render_wavs -- OUT_DIR

use guns_audio::measure::{BANDS, Sound, bands, loudness, on_a_television, true_peak, worst_click};
use guns_core::math::{lag, lerp};
use guns_core::{DT, V3};
use guns_engine::{DriveState, EngineId, EngineSynth};
use guns_flight::car::makes::PICKUP;
use guns_flight::car::{Car, Footing, Pedals};
use std::path::Path;

const RATE: f32 = 48_000.0;
/// Exact samples per 1/120 s physics tick (`48_000 / 120 = 400`).
const SAMPLES_PER_TICK: usize = 400;

/// Exact mirror of `guns_app::wheels::motor::Motor` for `TRUCKS`.
struct TruckGearbox {
    gears: [f64; 5],
    idle: f64,
    most: f64,
    gear: usize,
    revs: f64,
    work: f64,
    load: f64,
    since: f64,
}

impl TruckGearbox {
    fn new() -> TruckGearbox {
        TruckGearbox { gears: [7.0, 12.5, 19.0, 28.0, 46.0], idle: 11.5, most: 78.0, gear: 0, revs: 11.5, work: 0.0, load: 0.08, since: 9.0 }
    }

    fn follow(&mut self, car: &Car, dt: f64) -> DriveState {
        self.since += dt;
        self.work += (car.push - self.work) * lag(dt, 0.08);
        let speed = car.speed().abs();
        let share = speed / self.gears[self.gear];
        if self.since > 0.7 {
            if share > 0.55 + 0.38 * self.work && self.gear + 1 < self.gears.len() {
                (self.gear, self.since) = (self.gear + 1, 0.0);
            } else if share < 0.30 + 0.12 * self.work && self.gear > 0 {
                (self.gear, self.since) = (self.gear - 1, 0.0);
            }
        }
        let spins = car.wheels[2..].iter().map(|w| (w.asked - 1.0).clamp(0.0, 1.0)).fold(0.0, f64::max) * self.work;
        let share = (speed / self.gears[self.gear]).max(0.32 * self.work).max(0.75 * spins).min(1.05);
        self.revs += (lerp(self.idle, self.most, share) - self.revs) * lag(dt, 0.10);
        let target_load = if car.push > 0.01 {
            let most_pull = car.make.pull.min(car.make.power / speed.max(0.5));
            let forward = car.att.forward();
            let push = car.wheels.iter().map(|w| w.push.dot(forward)).sum::<f64>().abs();
            let traction = (push / most_pull.max(1.0)).clamp(0.0, 1.0);
            (0.20 * self.work + 0.80 * traction.max(0.55 * self.work) * (1.0 - 0.30 * spins)).clamp(0.05, 1.0)
        } else if speed > 1.5 && self.revs > self.idle * 1.10 {
            let over = ((self.revs - self.idle) / (self.most - self.idle).max(1.0)).clamp(0.0, 1.0);
            -(0.25 + 0.75 * over)
        } else {
            0.08
        };
        self.load += (target_load - self.load) * lag(dt, 0.06);
        DriveState::from_heard(self.revs as f32, self.work as f32, self.load as f32, (self.gear + 1) as f32, speed as f32, 0.0)
    }
}

fn render_clip(seconds: f64, warmup_s: f64, mut pedals_at: impl FnMut(f64) -> Pedals) -> Sound {
    let flat = |_: f64, _: f64| Footing::paved(0.0, V3::UP);
    let mut car = Car::new(&PICKUP, [0.0, 0.0], 0.0, 0.0);
    let mut gbox = TruckGearbox::new();
    let mut eng = EngineSynth::new(EngineId::PickupV8, RATE);

    let mut tmp_l = [0.0f32; SAMPLES_PER_TICK];
    let mut tmp_r = [0.0f32; SAMPLES_PER_TICK];

    // Warm up the car and exhaust pipes before recording starts so there is no cold start pop.
    let warmup_ticks = (warmup_s * 120.0) as usize;
    for k in 0..warmup_ticks {
        let t = -(warmup_s - k as f64 * DT);
        car.step(&pedals_at(t), &flat);
        let state = gbox.follow(&car, DT);
        eng.render(state, &mut tmp_l, &mut tmp_r);
    }

    let ticks = (seconds * 120.0) as usize;
    let total = ticks * SAMPLES_PER_TICK;
    let mut left = Vec::with_capacity(total);
    let mut right = Vec::with_capacity(total);

    let total_f = total as f32;
    let fade_in_samples = 0.05 * RATE;
    let fade_out_samples = 0.08 * RATE;
    for k in 0..ticks {
        let t = k as f64 * DT;
        car.step(&pedals_at(t), &flat);
        let state = gbox.follow(&car, DT);
        eng.render(state, &mut tmp_l, &mut tmp_r);
        let base = k * SAMPLES_PER_TICK;
        for i in 0..SAMPLES_PER_TICK {
            let s = (base + i) as f32;
            let fade_in = (s / fade_in_samples).clamp(0.0, 1.0);
            let fade_out = ((total_f - 1.0 - s) / fade_out_samples).clamp(0.0, 1.0);
            let gain = 0.55 * fade_in * fade_out;
            left.push((tmp_l[i] * gain).clamp(-0.98, 0.98));
            right.push((tmp_r[i] * gain).clamp(-0.98, 0.98));
        }
    }
    [left, right]
}

/// Write a standard 24-bit PCM 48 kHz stereo WAV file.
fn save_wav(sound: &Sound, path: &Path) {
    let mut data = Vec::with_capacity(sound[0].len() * 6);
    for (l, r) in sound[0].iter().zip(&sound[1]) {
        for x in [l, r] {
            let s = (x.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
            data.extend_from_slice(&s.to_le_bytes()[..3]);
        }
    }
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 6).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes()); // block align
    out.extend_from_slice(&24u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out).expect("write WAV file");
}

fn report(name: &str, sound: &Sound) {
    let rate = f64::from(RATE);
    let oct: Vec<String> = bands(sound, rate).iter().map(|b| format!("{b:5.0}")).collect();
    println!(
        "{name:<22}{:7.1}{:7.1}{:7.1}{:7.1}  {}",
        loudness(sound, rate),
        loudness(&on_a_television(sound, rate), rate),
        true_peak(sound),
        worst_click(sound, rate),
        oct.join("")
    );
}

fn main() {
    let out_dir = std::env::args().nth(1).expect("pass output directory for WAV files");
    let dir = Path::new(&out_dir);
    std::fs::create_dir_all(dir).expect("create WAV output directory");

    let heads: Vec<String> = BANDS.iter().map(|b| format!("{b:5.0}")).collect();
    println!("{:<22}{:>7}{:>7}{:>7}{:>7}  {}", "clip", "LUFS", "TV", "peak", "click", heads.join(""));

    // 1. Warm idle (12 s): pure steady cross-plane V8 lope at 690 rpm.
    let idle = render_clip(12.0, 2.0, |_| Pedals::default());
    report("pickup_v8_idle", &idle);
    save_wav(&idle, &dir.join("pickup_v8_idle.wav"));

    // 2. Pull through the rev range (14 s): 1.5 s idle -> WOT pull through gears 1..5 -> brief lift.
    let pull = render_clip(14.0, 2.0, |t| {
        if (1.5..13.0).contains(&t) {
            Pedals { go: 1.0, ..Default::default() }
        } else {
            Pedals::default()
        }
    });
    report("pickup_v8_pull", &pull);
    save_wav(&pull, &dir.join("pickup_v8_pull.wav"));

    // 3. Overrun (12 s): pre-accelerate during warmup + first 2.5 s up to ~4,200 rpm in 3rd/4th, then
    //    complete throttle lift-off into engine-braking overrun & downshifts for 9.5 s.
    let overrun = render_clip(12.0, 6.0, |t| {
        if t < 2.5 {
            Pedals { go: 1.0, ..Default::default() }
        } else {
            Pedals::default()
        }
    });
    report("pickup_v8_overrun", &overrun);
    save_wav(&overrun, &dir.join("pickup_v8_overrun.wav"));
}
