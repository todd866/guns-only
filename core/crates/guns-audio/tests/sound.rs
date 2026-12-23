//! What can be said about the sound without hearing it.
#![allow(clippy::disallowed_methods)] // the ruler, not the sound

use guns_audio::measure::{Sound, bands, loudness, true_peak, worst_click};
use guns_audio::{Bank, Cue, Heard, Place, Synth, Wearing};
use std::sync::{Arc, OnceLock};

fn cruise() -> Heard {
    let steady = Heard { playing: 1.0, volume: 1.0, alive: 1.0, ahead: -1.0, ..Default::default() };
    Heard { power: 0.6, q: 26_000.0, mach: 0.62, alpha: 2.0, ..steady }
}
fn full() -> Heard {
    Heard { power: 1.0, burner: 1.0, buffet: 1.0, strain: 1.0, alpha: 25.0, q: 90_000.0, ..cruise() }
}

/// The real recordings, or none: the first pictures on the web are drawn before they come.
fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    let open = || {
        let bank = Bank::default();
        for pack in ["flight", "helo", "ground", "anthem"] {
            let path = format!("{}/../../assets/sound/{pack}.gsn", env!("CARGO_MANIFEST_DIR"));
            bank.open(&std::fs::read(path).unwrap()).unwrap();
        }
        Arc::new(bank)
    };
    BANK.get_or_init(open).clone()
}

/// Told once every `step` samples, in seconds.
fn render(rate: f32, seconds: f32, step: usize, mut story: impl FnMut(f32) -> Heard) -> Sound {
    let mut synth = Synth::new(rate, bank());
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
    let whole = render(48_000.0, 0.5, 24_000, |_| cruise());
    for step in [1, 7, 31, 32, 33, 128, 441, 1_024] {
        // The clock is the only thing that differs, and it is not heard.
        assert!(render(48_000.0, 0.5, step, |_| cruise()) == whole, "{step} at a time");
    }
}

#[test]
fn every_number_jumping_at_once_does_not_click() {
    for rate in [44_100.0, 48_000.0] {
        for outside in [0.0, 1.0] {
            let calm = Heard { outside, ..cruise() };
            let usual = worst_click(&render(rate, 4.0, 128, |_| calm), rate as f64);
            let jumps = [
                Heard { outside, ..full() },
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
                // A burner crackles by itself.
                let usual = usual.max(worst_click(&render(rate, 4.0, 128, |_| jump), rate as f64));
                assert!(worst < usual.max(5.0) + 2.0, "{rate} Hz, outside {outside}, jump {i}: {worst:.1}, usually {usual:.1}");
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
    let mut heard = cruise();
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
    let sound = render(48_000.0, 1.5, 800, |t| Heard { volume: if t < 0.5 { 1.0 } else { 0.0 }, ..full() });
    assert!(after(&sound, 48_000.0, 1.2)[0].iter().all(|x| x.abs() < 1e-6));
}

#[test]
fn the_parts_of_a_flight_stand_apart() {
    let slow = Heard { power: 0.25, q: 3_000.0, mach: 0.2, gear: 1.0, ..cruise() };
    let dry = Heard { power: 1.0, q: 34_000.0, ..cruise() };
    let burner = Heard { burner: 1.0, ..dry };
    for outside in [0.0, 1.0] {
        let [slow, cruise, full, burner] = [slow, cruise(), dry, burner].map(|h| {
            let mut h = Heard { outside, ..h };
            h.wear(if outside > 0.5 { Wearing::Nothing } else { Wearing::Helmet });
            steady(h)
        });
        assert!(cruise > slow + 4.0 && full > cruise + 1.5 && burner > full + 2.0, "{slow:.1} {cruise:.1} {full:.1} {burner:.1}");
        assert!((-24.0..-18.0).contains(&burner), "{burner:.1}");
    }
}

/// The same flight, whatever the machine's sample rate.
#[test]
fn it_is_as_loud_at_any_sample_rate() {
    for outside in [0.0, 1.0] {
        let heard = Heard { outside, ..cruise() };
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
        let b =
            bands(&after(&render(48_000.0, 4.0, 800, |_| Heard { outside, power: 1.0, ..cruise() }), 48_000.0, 1.0), 48_000.0);
        b[4] - b[7]
    };
    assert!(tilt(0.0) > tilt(1.0) + 6.0, "{:.1} {:.1}", tilt(0.0), tilt(1.0));
}

#[test]
fn cues_from_a_time_nobody_was_listening_are_dropped() {
    let tick = |gap: f32| {
        let mut synth = Synth::new(48_000.0, bank());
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

fn at(place: Place, wearing: Wearing) -> Heard {
    let mut h = Heard { playing: 1.0, volume: 1.0, alive: 1.0, stopped: 1.0, ..Default::default() };
    h.set_place(place);
    h.wear(wearing);
    h
}

/// Each thing on the head takes more away, and most of it from the top.
#[test]
fn the_world_goes_away_as_more_is_put_on() {
    let hear = |wearing| after(&render(48_000.0, 6.0, 800, |_| at(Place::FlightLine, wearing)), 48_000.0, 2.0);
    let [bare, plugs, both] = [Wearing::Nothing, Wearing::Plugs, Wearing::HelmetOverPlugs].map(hear);
    let loud = |s: &Sound| loudness(s, 48_000.0);
    assert!(
        loud(&bare) > loud(&plugs) + 9.0 && loud(&bare) > loud(&both) + 12.0,
        "{:.1} {:.1} {:.1}",
        loud(&bare),
        loud(&plugs),
        loud(&both)
    );
    let tilt = |s: &Sound| bands(s, 48_000.0)[3] - bands(s, 48_000.0)[7];
    // Foam alone: under a helmet there is also a breath, which is bright.
    assert!(tilt(&plugs) > tilt(&bare) + 10.0, "{:.1} {:.1}", tilt(&plugs), tilt(&bare));
}

/// The canopy comes down on a running flight line, and then it is quiet.
#[test]
fn a_sealed_canopy_shuts_the_world_out() {
    let story = |t: f32| Heard { stopped: 0.0, open: if t < 3.0 { 1.0 } else { 0.0 }, ..at(Place::InTheJet, Wearing::Helmet) };
    let sound = render(48_000.0, 9.0, 800, story);
    let part = |a: f32, b: f32| [0, 1].map(|i| sound[i][(a * 48_000.0) as usize..(b * 48_000.0) as usize].to_vec());
    let (open, shut) = (loudness(&part(1.0, 3.0), 48_000.0), loudness(&part(6.0, 9.0), 48_000.0));
    assert!(open > shut + 7.0, "{open:.1} {shut:.1}");
    assert!(shut > -50.0, "but not silent: {shut:.1}");
}

#[test]
fn a_story_can_be_told_before_the_recordings_have_come() {
    let mut synth = Synth::new(48_000.0, Arc::default());
    let (mut left, mut right) = (vec![0.0; 48_000], vec![0.0; 48_000]);
    synth.render(&cruise(), &mut left, &mut right);
    let level = loudness(&[left[24_000..].to_vec(), right[24_000..].to_vec()], 48_000.0);
    assert!((-50.0..-20.0).contains(&level), "{level}");
}

fn helicopter() -> Heard {
    Heard { craft: 1.0, rotor: 1.0, lift: 1.0, torque: 0.7, outside: 1.0, q: 300.0, ..at(Place::Flight, Wearing::Nothing) }
}

/// How strongly a sound beats, and where in the beat it is loudest against its mean, at so many beats a second.
fn beat(sound: &Sound, hz: f64) -> f64 {
    let mut shape = [(0.0f64, 0usize); 24];
    // The slope of the wave, which leaves the edge of a blow and not the push under it.
    let edge = sound[0].windows(2).map(|w| w[1] - w[0]);
    for (i, x) in edge.enumerate() {
        let part = &mut shape[((i as f64 / 48_000.0 * hz).fract() * 24.0) as usize];
        *part = (part.0 + x.abs() as f64, part.1 + 1);
    }
    let each = shape.map(|(sum, n)| sum / n as f64);
    each.iter().fold(0.0f64, |m, x| m.max(*x)) / (each.iter().sum::<f64>() / 24.0)
}

/// The blades pass four times for each turn of the rotor, for as long as one cares to listen, whatever the scraps it is
/// made of: this fails if a single join slips.
#[test]
fn the_rotor_keeps_its_beat() {
    let blades = 4.0 * 27.0 / std::f64::consts::TAU;
    for speed in [1.0, 0.94] {
        let sound = after(&render(48_000.0, 41.0, 800, |_| Heard { rotor: speed, ..helicopter() }), 48_000.0, 1.0);
        let (own, other) = (beat(&sound, blades * speed as f64), beat(&sound, blades * speed as f64 * 1.013));
        assert!(own > 1.18 && other < 1.06, "at {speed}: {own:.2} on the beat, {other:.2} off it");
    }
}

#[test]
fn the_slap_is_sharp_and_only_there_when_asked_for() {
    let blades = 4.0 * 27.0 / std::f64::consts::TAU;
    let [calm, slapping] =
        [0.0, 1.0].map(|slap| after(&render(48_000.0, 11.0, 800, |_| Heard { slap, ..helicopter() }), 48_000.0, 1.0));
    assert!(beat(&slapping, blades) > beat(&calm, blades) + 0.5, "{:.2} {:.2}", beat(&slapping, blades), beat(&calm, blades));
    assert!(loudness(&slapping, 48_000.0) > loudness(&calm, 48_000.0) + 2.0);
}

/// How much of one pitch there is in a piece of sound.
fn pitch(sound: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        let turn = std::f64::consts::TAU * hz * i as f64 / 48_000.0;
        // Fading in and out, or the ends are heard as well.
        let edge = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / sound.len() as f64).cos();
        (re, im) = (re + *x as f64 * turn.cos() * edge, im + *x as f64 * turn.sin() * edge);
    }
    (re * re + im * im).sqrt() / sound.len() as f64
}

/// Falling with the air alone turning the rotor, the flare, and what comes after it: with eyes shut there is one clear
/// note, steady and then up and then down again, and it is not there while the engines are.
#[test]
fn the_rotors_note_tells_when_to_pull() {
    // As the flight model has it: steady, wound up in two seconds and a half, and let down over four.
    let rotor = |t: f32| if t < 5.0 { 1.02 } else if t < 7.5 { 1.02 + 0.13 * ((t - 5.0) / 2.5) } else { (1.15 - 0.13 * (t - 7.5) / 4.0).max(0.99) };
    for outside in [0.0, 1.0] {
        let place = if outside == 1.0 { at(Place::Flight, Wearing::Nothing) } else { at(Place::Flight, Wearing::Headset) };
        let fall = |t: f32| Heard { craft: 1.0, rotor: rotor(t), lift: 1.0, torque: 0.0, free: 1.0, outside, q: 900.0, slap: 0.2, ..place };
        let sound = render(48_000.0, 12.0, 800, fall);
        let notes: Vec<f64> = (0..40).map(|i| 380.0 * 1.0145f64.powi(i)).collect();
        let mut heard = Vec::new();
        for t in [3.0, 4.5, 7.4, 9.5, 11.4] {
            let from = (t * 48_000.0) as usize;
            let piece = &sound[0][from..from + 9_600];
            let loud: Vec<f64> = notes.iter().map(|hz| pitch(piece, *hz)).collect();
            let best = (0..notes.len()).max_by(|a, b| loud[*a].total_cmp(&loud[*b])).unwrap();
            let mut others: Vec<f64> = (0..notes.len()).filter(|i| i.abs_diff(best) > 3).map(|i| loud[i]).collect();
            others.sort_by(f64::total_cmp);
            let stands_out = 20.0 * (loud[best] / others[others.len() / 2]).log10();
            assert!(stands_out > 12.0, "at {t} s it stands out by {stands_out:.0} dB");
            heard.push(12.0 * (notes[best] / 415.0).log2());
        }
        println!("outside {outside}: semitones from the steady note {heard:.1?}");
        assert!(heard[0].abs() < 0.6 && heard[1].abs() < 0.6 && heard[2] > 5.0 && (1.5..4.5).contains(&heard[3]) && heard[4] < 1.0);
        let engines = render(48_000.0, 4.0, 800, |_| Heard { torque: 0.6, free: 0.0, ..fall(0.0) });
        let piece = &engines[0][3 * 48_000..3 * 48_000 + 9_600];
        assert!(pitch(piece, 415.0) < 0.35 * pitch(&sound[0][3 * 48_000..3 * 48_000 + 9_600], 415.0), "it is only there without them");
        assert!(loudness(&sound, 48_000.0) < loudness(&engines, 48_000.0) + 2.0);
    }
}

/// Ninety jets: the floor has them first, and foam in the ears keeps the roar out but not the floor.
#[test]
fn a_great_many_jets_are_felt_before_they_are_heard() {
    let hear = |many: f32| {
        let mut h = Heard { many, ..at(Place::InTheJet, Wearing::HelmetOverPlugs) };
        h.volume = 1.0;
        bands(&after(&render(48_000.0, 7.0, 800, |_| h), 48_000.0, 3.0), 48_000.0)
    };
    let [none, some, all] = [0.0, 0.3, 1.0].map(hear);
    assert!(some[0] > none[0] + 15.0 && some[4] < none[4] + 3.0, "at first: {some:.0?} after {none:.0?}");
    assert!(all[4] > none[4] + 3.0, "all of them: {all:.0?}");
}

/// The breath before the word needs no radio opened for it, and the radio shuts after it.
#[test]
fn a_breath_opens_the_radio_for_itself() {
    let [without, with] = [0.0, 1.0].map(|breaths| {
        render(48_000.0, 4.0, 800, |t| {
            let mut h = at(Place::InTheJet, Wearing::Nothing);
            h.counts[Cue::Breath as usize] = if t > 1.0 { breaths } else { 0.0 };
            h
        })
    });
    let level = |sound: &Sound, from: f64, to: f64| {
        let part = &sound[0][(from * 48_000.0) as usize..(to * 48_000.0) as usize];
        10.0 * (part.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / part.len() as f64 + 1e-12).log10()
    };
    let (quiet, breathing, after) = (level(&without, 1.0, 1.9), level(&with, 1.0, 1.9), level(&with, 2.6, 4.0));
    assert!(breathing > quiet + 6.0 && breathing > after + 6.0, "{quiet:.0} {breathing:.0} {after:.0}");
}

fn truck() -> Heard {
    Heard { playing: 1.0, volume: 1.0, alive: 1.0, outside: 1.0, stopped: 1.0, revs: 13.0, work: 0.1, ..Default::default() }
}

/// An engine beats four times in every turn, is louder with a foot on it, and does not drown a jet.
#[test]
fn an_engine_turns_and_pulls_and_tyres_sing() {
    let idle = truck();
    let sound = after(&render(48_000.0, 4.0, 800, |_| idle), 48_000.0, 1.0);
    assert!(beat(&sound, 52.0) > 2.0 * beat(&sound, 44.0), "{} {}", beat(&sound, 52.0), beat(&sound, 44.0));
    let pulling = Heard { revs: 48.0, work: 1.0, rolling: 15.0, ..idle };
    let coasting = Heard { work: 0.0, ..pulling };
    let sliding = Heard { skid: 1.0, ..coasting };
    let gravel = Heard { loose: 1.0, ..coasting };
    let shut = Heard { shut: 1.0, ..pulling };
    let hoots = Heard { horn: 1.0, ..idle };
    let tug = Heard { diesel: 1.0, ..idle };
    let all = [idle, tug, pulling, coasting, sliding, gravel, shut, hoots, helicopter(), cruise()].map(steady);
    println!("idle, tug, pulling, coasting, sliding, gravel, shut in, horn; helicopter, jet: {all:.1?}");
    let [idle, _, pulling, coasting, sliding, gravel, shut, hoots, helicopter, _] = all;
    assert!((-44.0..-26.0).contains(&idle) && pulling > coasting + 1.5 && pulling > idle + 4.0);
    assert!(sliding > coasting + 1.5 && gravel > coasting && shut < pulling - 1.5 && hoots > idle + 5.0);
    assert!(pulling < helicopter + 3.0);
}

/// The small aeroplane: as loud as the helicopter to within a little, a knock for each cylinder, brighter with the door
/// open, and the gravel is heard over the engine at idle.
#[test]
fn the_propeller_sounds_like_one() {
    let seat = |h: Heard| Heard { craft: 2.0, q: 450.0, ..Heard { wearing: at(Place::Flight, Wearing::Headset).wearing, ..h } };
    let quiet = at(Place::Flight, Wearing::Headset);
    let cruising = seat(Heard { rotor: 0.75, torque: 0.5, ..quiet });
    let helicopter = steady(Heard { craft: 1.0, rotor: 1.0, lift: 1.0, torque: 0.7, q: 900.0, ..quiet });
    let level = steady(cruising);
    let full = steady(Heard { rotor: 0.93, torque: 1.0, ..cruising });
    let beside = steady(Heard { outside: 1.0, ..Heard { craft: 2.0, rotor: 0.9, torque: 1.0, q: 300.0, ..at(Place::Flight, Wearing::Nothing) } });
    let idle = Heard { rotor: 0.27, torque: 0.0, q: 20.0, ..cruising };
    let rolling = steady(Heard { rolling: 14.0, ..idle });
    println!("LUFS: helicopter {helicopter:.1}, cruising {level:.1}, full {full:.1}, beside it {beside:.1}, idle {:.1}, rolling {rolling:.1}", steady(idle));
    assert!((level - helicopter).abs() < 5.0);
    assert!(full > level + 1.0 && beside < -12.0 && rolling > steady(idle) + 2.0);
    let sound = after(&render(48_000.0, 11.0, 800, |_| idle), 48_000.0, 1.0);
    let knocks = 90.0 * 0.27;
    let (own, other) = (beat(&sound, knocks), beat(&sound, knocks * 1.013));
    println!("idle: {own:.2} on the knock, {other:.2} off it");
    assert!(own > 1.2 && other < 1.1);
    let open = |winch: f32| bands(&after(&render(48_000.0, 4.0, 800, |_| Heard { winch, ..cruising }), 48_000.0, 1.0), 48_000.0);
    let [shut, wide] = [open(0.0), open(1.0)];
    println!("door shut {shut:.0?}\ndoor open {wide:.0?}");
    assert!(wide[5] > shut[5] + 3.0);
}

/// A radio with nobody talking is there when the truck stands, and gone when it goes; between two stations it hisses, and no more
/// than an engine makes.
#[test]
fn a_radio_hums_and_never_shouts() {
    let shut = Heard { shut: 1.0, ..truck() };
    let fast = Heard { revs: 48.0, work: 1.0, rolling: 20.0, ..shut };
    // Heard without the truck round it.
    let bare = |dial: f32| steady(Heard { revs: 0.0, dial, ..shut });
    let [none, on, lost] = [0.0, 1.0, 2.0].map(bare);
    println!("no radio, a station, between two; idle, fast: {none:.1} {on:.1} {lost:.1}; {:.1} {:.1}", steady(shut), steady(fast));
    assert!(none < on - 15.0 && (-58.0..-38.0).contains(&on) && lost > on + 6.0);
    assert!(on < steady(shut) - 3.0 && lost < steady(fast));
}

/// The drone: its note is that of its blades, it snarls when it is thrown about, a roof sends it back, and it is no louder
/// than a truck.
#[test]
fn four_small_propellers_part_and_come_together() {
    let hover = Heard { playing: 1.0, volume: 1.0, alive: 1.0, outside: 1.0, stopped: 1.0, whirr: 0.5, ..Default::default() };
    let [climbs, turns, inside, fast, slow] =
        [Heard { whirr: 0.8, ..hover }, Heard { uneven: 1.0, ..hover }, Heard { roof: 1.0, ..hover }, Heard { rush: 1.0, whirr: 0.6, ..hover }, Heard { whirr: 0.1, ..hover }];
    let all = [hover, climbs, turns, inside, fast, slow, Heard { revs: 48.0, work: 1.0, rolling: 15.0, ..truck() }].map(steady);
    println!("LUFS: hovers, climbs, thrown, under a roof, fast, slow; the truck: {all:.1?}");
    let [level, up, thrown, under, _, idle, truck] = all;
    assert!((-36.0..-20.0).contains(&level) && up > level + 3.0 && thrown > level && under > level + 0.5 && idle < level - 6.0 && up < truck + 4.0);
    let part = |h: Heard| after(&render(48_000.0, 3.0, 800, |_| h), 48_000.0, 1.0)[0].clone();
    // Six hundred blades a second.
    let near = |sound: &[f32], hz: f64| (-12..=12).map(|k| pitch(sound, hz * (1.0 + 0.002 * f64::from(k)))).fold(0.0, f64::max);
    let sound = part(hover);
    let (own, other) = (near(&sound, 600.0), near(&sound, 830.0));
    println!("{own:.5} at its blades, {other:.5} beside them");
    assert!(own > 6.0 * other);
    println!("octaves: hovers {:.0?}\n         climbs {:.0?}", bands(&after(&render(48_000.0, 3.0, 800, |_| hover), 48_000.0, 1.0), 48_000.0), bands(&after(&render(48_000.0, 3.0, 800, |_| climbs), 48_000.0, 1.0), 48_000.0));
}
