//! What can be said about the sound without hearing it.

use guns_audio::measure::{Sound, bands, loudness, true_peak, worst_click};
use guns_audio::{Cue, Heard, Synth};

const CRUISE: Heard = Heard {
    clock: 0.0,
    playing: 1.0,
    volume: 1.0,
    outside: 0.0,
    ahead: -1.0,
    power: 0.6,
    burner: 0.0,
    q: 26_000.0,
    mach: 0.62,
    alpha: 2.0,
    buffet: 0.0,
    strain: 0.0,
    faint: 0.0,
    gear: 0.0,
    gear_moving: 0.0,
    brake: 0.0,
    rolling: 0.0,
    alive: 1.0,
    firmness: 0.0,
    counts: [0.0; Cue::ALL.len()],
};
const FULL: Heard = Heard { power: 1.0, burner: 1.0, buffet: 1.0, strain: 1.0, alpha: 25.0, q: 90_000.0, ..CRUISE };

/// Told once every `step` samples, in seconds.
fn render(rate: f32, seconds: f32, step: usize, mut story: impl FnMut(f32) -> Heard) -> Sound {
    let mut synth = Synth::new(rate);
    let all = (seconds * rate) as usize;
    let mut sound = [vec![0.0; all], vec![0.0; all]];
    let [left, right] = &mut sound;
    for (i, (l, r)) in left.chunks_mut(step).zip(right.chunks_mut(step)).enumerate() {
        let t = (i * step) as f32 / rate;
        synth.render(&Heard { clock: t, ..story(t) }, l, r);
    }
    sound
}

fn after(sound: &Sound, rate: f32, seconds: f32) -> Sound {
    [0, 1].map(|i| sound[i][(seconds * rate) as usize..].to_vec())
}

fn steady(heard: Heard) -> f64 {
    loudness(&after(&render(48_000.0, 4.0, 800, |_| heard), 48_000.0, 1.0), 48_000.0)
}

#[test]
fn it_makes_no_difference_how_much_is_asked_for_at_a_time() {
    let whole = render(48_000.0, 0.5, 24_000, |_| CRUISE);
    for step in [1, 7, 31, 32, 33, 128, 441, 1_024] {
        // The clock is the only thing that differs, and it is not heard.
        assert!(render(48_000.0, 0.5, step, |_| CRUISE) == whole, "{step} at a time");
    }
}

#[test]
fn every_number_jumping_at_once_does_not_click() {
    for rate in [44_100.0, 48_000.0] {
        for outside in [0.0, 1.0] {
            let calm = Heard { outside, ..CRUISE };
            let usual = worst_click(&render(rate, 4.0, 128, |_| calm), rate as f64);
            let jumps = [
                Heard { outside, ..FULL },
                Heard { power: 0.0, q: 0.0, mach: 0.0, ..calm },
                Heard { outside: 1.0 - outside, ..calm },
                Heard { playing: 0.0, ..calm },
                Heard { volume: 0.0, ..calm },
                Heard { alive: 0.0, ..calm },
                Heard { gear: 1.0, gear_moving: 1.0, rolling: 80.0, brake: 1.0, faint: 1.0, ..calm },
            ];
            for (i, jump) in jumps.into_iter().enumerate() {
                // There and back, four times a second.
                let sound = render(rate, 4.0, 128, |t| if (t * 4.0) as u32 % 2 == 1 { jump } else { calm });
                let worst = worst_click(&sound, rate as f64);
                assert!(worst < usual.max(5.0) + 1.5, "{rate} Hz, outside {outside}, jump {i}: {worst:.1}, usually {usual:.1}");
            }
        }
    }
}

#[test]
fn nothing_can_make_it_clip_or_break() {
    let mut seed = 77u32;
    let mut any = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for (rate, step) in [(44_100.0, 128), (48_000.0, 512), (96_000.0, 1_000)] {
        let mut counts = [0.0; Cue::ALL.len()];
        let sound = render(rate, 20.0, step, |_| {
            let mut numbers = [0.0; Heard::SIZE];
            for n in &mut numbers {
                *n = match any() % 12 {
                    0 => f32::NAN,
                    1 => f32::INFINITY,
                    2 => -1e30,
                    3 => 1e30,
                    _ => (any() % 1_000) as f32 / 999.0,
                };
            }
            let mut heard = Heard { playing: 1.0, volume: 1.0, counts, ..Heard::from_array(&numbers) };
            if any() % 4 == 0 {
                heard.cue(Cue::ALL[any() as usize % Cue::ALL.len()]);
                counts = heard.counts;
            }
            heard
        });
        assert!(sound.iter().flatten().all(|x| x.is_finite()));
        let peak = true_peak(&sound);
        assert!((-8.0..-1.0).contains(&peak), "{rate} Hz: {peak}");
        // And it still sounds the same afterwards as if none of that had happened.
        assert!(loudness(&after(&sound, rate, 1.0), rate as f64) > -30.0);
    }
}

#[test]
fn a_pause_is_silence_and_its_menu_can_still_be_heard() {
    let mut heard = CRUISE;
    let sound = render(48_000.0, 3.0, 800, |t| {
        heard.playing = if t < 1.0 { 1.0 } else { 0.0 };
        if t >= 2.0 && heard.counts[Cue::Move as usize] == 0.0 {
            heard.cue(Cue::Move);
        }
        heard
    });
    let at = |t: f32| (t * 48_000.0) as usize;
    let most = |from: f32, to: f32| sound[0][at(from)..at(to)].iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(most(0.5, 1.0) > 0.02);
    assert_eq!(most(1.5, 2.0), 0.0);
    assert!(most(2.0, 2.1) > 0.03);
    assert_eq!(most(2.5, 3.0), 0.0);
}

#[test]
fn switched_off_is_silence() {
    let sound = render(48_000.0, 1.5, 800, |t| Heard { volume: if t < 0.5 { 1.0 } else { 0.0 }, ..FULL });
    assert!(after(&sound, 48_000.0, 1.2)[0].iter().all(|x| x.abs() < 1e-6));
}

#[test]
fn the_parts_of_a_flight_stand_apart() {
    let slow = Heard { power: 0.25, q: 3_000.0, mach: 0.2, gear: 1.0, ..CRUISE };
    let full = Heard { power: 1.0, q: 34_000.0, ..CRUISE };
    let burner = Heard { burner: 1.0, ..full };
    for outside in [0.0, 1.0] {
        let [slow, cruise, full, burner] = [slow, CRUISE, full, burner].map(|h| steady(Heard { outside, ..h }));
        assert!(cruise > slow + 4.0 && full > cruise + 1.5 && burner > full + 2.0, "{slow:.1} {cruise:.1} {full:.1} {burner:.1}");
        assert!((-24.0..-18.0).contains(&burner), "{burner:.1}");
    }
}

/// The same flight, whatever the machine's sample rate.
#[test]
fn it_is_as_loud_at_any_sample_rate() {
    for outside in [0.0, 1.0] {
        let heard = Heard { outside, ..CRUISE };
        let at = |rate: f32| loudness(&after(&render(rate, 5.0, 512, |_| heard), rate, 1.0), rate as f64);
        let usual = at(48_000.0);
        for rate in [44_100.0, 96_000.0] {
            assert!((at(rate) - usual).abs() < 1.0, "{rate}: {:.1}, {usual:.1}", at(rate));
        }
    }
}

/// Under a helmet the top is gone; outside it is not.
#[test]
fn the_cockpit_is_muffled() {
    let tilt = |outside: f32| {
        let b = bands(&after(&render(48_000.0, 4.0, 800, |_| Heard { outside, power: 1.0, ..CRUISE }), 48_000.0, 1.0), 48_000.0);
        b[4] - b[7]
    };
    assert!(tilt(0.0) > tilt(1.0) + 8.0, "{:.1} {:.1}", tilt(0.0), tilt(1.0));
}

#[test]
fn cues_from_a_time_nobody_was_listening_are_dropped() {
    let tick = |gap: f32| {
        let mut synth = Synth::new(48_000.0);
        let (mut left, mut right) = (vec![0.0; 4_800], vec![0.0; 4_800]);
        let mut heard = Heard { volume: 1.0, ..Default::default() };
        synth.render(&heard, &mut left, &mut right);
        heard.cue(Cue::Choose);
        heard.clock = gap;
        synth.render(&heard, &mut left, &mut right);
        left.iter().any(|x| *x != 0.0)
    };
    assert!(tick(0.1) && !tick(5.0));
}
