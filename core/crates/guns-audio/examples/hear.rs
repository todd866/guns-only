//! What there is to hear, written to files and measured. Nothing is ever played.
//!
//!     cargo run --profile quick -p guns-audio --example hear -- FOLDER [PIECE]
//!
//! `--heard FILE OUT.wav [outside]` does the same for a flight that was really flown: see `replay`.
//!
//! With `MADE_ONLY=1` the recordings are left out, which shows how much of a sound is made on the spot.
//!
//! Renders each place, every moment of a standard flight in both views, a whole flight and every
//! cue, and prints how loud they are: LUFS over the whole range and through a flat television's speakers, the true peak,
//! how much the worst click stands out, the level in each octave, and what making it costs.
#![allow(clippy::disallowed_methods)]

use guns_audio::bank::{Clip, Take};
use guns_audio::measure::{BANDS, Sound, bands, loudness, on_a_television, true_peak, worst_click};
use guns_audio::{Bank, Cue, Heard, Place, Synth, Wearing};
use std::sync::{Arc, OnceLock};

const RATE: f32 = 48_000.0;
/// Pictures a second, for a story told in pictures.
const PICTURES: f64 = 60.0;

/// The real recordings, opened once.
fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    let open = || {
        let bank = Bank::default();
        // With no recordings, what is left is what the game makes itself: the difference is how much is real.
        if std::env::var_os("MADE_ONLY").is_some() {
            return Arc::new(bank);
        }
        for pack in ["flight", "helo", "ground", "anthem"] {
            let path = format!("{}/../../assets/sound/{pack}.gsn", env!("CARGO_MANIFEST_DIR"));
            bank.open(&std::fs::read(&path).expect("the sound packs")).expect("a sound pack that opens");
        }
        bank.give(Clip::Voice, mumble());
        Arc::new(bank)
    };
    BANK.get_or_init(open).clone()
}

/// Somebody saying nothing at all, to try the radio on: a buzz through two moving formants, in the rhythm of
/// speech. It has no words because there are no voices yet.
fn mumble() -> Take {
    let rate = 32_000.0f64;
    let vowels = [
        (730.0, 1_090.0),
        (270.0, 2_290.0),
        (530.0, 1_840.0),
        (570.0, 840.0),
        (440.0, 1_020.0),
        (300.0, 870.0),
        (640.0, 1_190.0),
    ];
    let (mut samples, mut turn, mut state) = (Vec::new(), 0.0, [[0.0f64; 2]; 3]);
    for phrase in [7, 4, 9] {
        for syllable in 0..phrase {
            let (a, b) = vowels[(syllable * 5 + phrase * 3) % vowels.len()];
            let long = if syllable == phrase - 1 { 0.26 } else { 0.13 + 0.05 * ((syllable * 7 % 5) as f64 / 5.0) };
            for i in 0..(long * rate) as usize {
                let t = i as f64 / (long * rate);
                let pitch = 118.0 - 3.0 * syllable as f64 + 9.0 * (syllable % 3) as f64 - 6.0 * t;
                turn = (turn + pitch / rate).fract();
                let buzz = (1.0 - 2.0 * turn).powi(3) * (std::f64::consts::PI * t).sin().powf(0.6);
                let mut y = 0.0;
                for (k, (hz, wide, level)) in [(a, 90.0, 1.0), (b, 130.0, 0.55), (2_600.0, 200.0, 0.2)].into_iter().enumerate() {
                    let r = (-std::f64::consts::PI * wide / rate).exp();
                    let z = (1.0 - r) * buzz + 2.0 * r * (std::f64::consts::TAU * hz / rate).cos() * state[k][0]
                        - r * r * state[k][1];
                    state[k] = [z, state[k][0]];
                    y += z * level;
                }
                samples.push((y * 5_200.0).clamp(-30_000.0, 30_000.0) as i16);
            }
        }
        samples.extend(std::iter::repeat_n(0i16, (0.42 * rate) as usize));
    }
    Take { rate: rate as f32, samples }
}

fn cruise() -> Heard {
    let steady = Heard { playing: 1.0, volume: 1.0, alive: 1.0, ahead: -1.0, ..Default::default() };
    let mut h = Heard { power: 0.6, q: 26_000.0, mach: 0.62, alpha: 2.0, ..steady };
    h.wear(Wearing::Helmet);
    h
}

fn at(place: Place, wearing: Wearing) -> Heard {
    let mut h = Heard { playing: 1.0, volume: 1.0, alive: 1.0, stopped: 1.0, stir: 0.35, ..Default::default() };
    h.set_place(place);
    h.wear(wearing);
    h
}

/// A place or a moment: how long it is, what is so at each moment, and what happens when.
type Piece = (&'static str, f64, fn(f64) -> Heard, Vec<(f64, Cue)>);

fn ramp(t: f64, from: f64, to: f64) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0) as f32
}

fn anthem(t: f64, near: bool) -> Heard {
    // How long she waits, and where.
    let waits: [(f64, f64); 5] = [(2.5, 2.0), (24.3, 3.0), (49.3, 4.0), (93.8, 2.5), (guns_audio::anthem::HELD, 6.5)];
    let (mut song, mut left) = (0.0, (t - 2.0).max(0.0));
    for (at, long) in waits {
        let go = (at - song).min(left);
        (song, left) = (song + go, left - go);
        if song < at {
            break;
        }
        left -= long.min(left);
    }
    let song = (song + left).min(guns_audio::anthem::LENGTH);
    // The noses go up in the middle of the last note.
    let cut = 2.0 + 102.0 + 11.5 + 2.0;
    let stand = if near || t > cut { 1.0 } else { 0.0 };
    let over = ramp(t, cut + 0.9, cut + 2.0) - ramp(t, cut + 5.0, cut + 9.0);
    let mut h = Heard { song: song as f32, crowd: 1.0, stand, over: over as f32, outside: 1.0, wearing: 0.0, power: 0.5, ..cruise() };
    if stand > 0.0 {
        h.far = 4_000.0;
        h.up = 600.0;
    }
    h
}

fn walk(from: f64, steps: usize, pace: f64) -> impl Iterator<Item = (f64, Cue)> {
    (0..steps).map(move |i| (from + pace * i as f64, Cue::Step))
}

fn story() -> Vec<Piece> {
    use Cue::*;
    let with = |mut a: Vec<(f64, Cue)>, b: &[(f64, Cue)]| {
        a.extend_from_slice(b);
        a.sort_by(|x, y| x.0.total_cmp(&y.0));
        a
    };
    vec![
        ("dawn", 12.0, |_| at(Place::CarPark, Wearing::Nothing), with(walk(1.5, 14, 0.36).collect(), &[(1.0, DoorShuts)])),
        (
            "corridor",
            12.0,
            |t| at(if t < 1.2 { Place::CarPark } else { Place::Corridor }, Wearing::Nothing),
            with(walk(2.0, 12, 0.52).collect(), &[(0.8, DoorOpens), (2.6, DoorShuts)]),
        ),
        (
            "hall",
            16.0,
            |t| Heard { stir: 0.25 + 0.75 * (ramp(t, 5.0, 5.4) - ramp(t, 6.2, 7.6)), ..at(Place::MassBrief, Wearing::Nothing) },
            vec![(1.2, Cup), (2.4, Chair), (3.9, Cup), (12.4, Chair), (13.6, Cup)],
        ),
        ("briefing-room", 8.0, |_| at(Place::BriefingRoom, Wearing::Nothing), vec![(1.5, Chair), (3.2, Cup), (5.0, BagDown)]),
        (
            "life-support",
            14.0,
            |t| at(Place::LifeSupport, if t < 8.0 { Wearing::Nothing } else { Wearing::Helmet }),
            vec![(2.0, Buckle), (4.4, Buckle), (7.6, HelmetOn), (11.0, Visor)],
        ),
        (
            "door-to-the-line",
            20.0,
            |t| {
                let wearing = if t < 9.0 {
                    Wearing::Nothing
                } else if t < 14.5 {
                    Wearing::Plugs
                } else {
                    Wearing::HelmetOverPlugs
                };
                at(if t < 3.0 { Place::Corridor } else { Place::FlightLine }, wearing)
            },
            with(
                walk(0.4, 5, 0.52).chain(walk(3.6, 26, 0.55)).collect(),
                &[(2.8, DoorOpens), (5.2, DoorShuts), (14.2, HelmetOn)],
            ),
        ),
        (
            "strap-in",
            16.0,
            |t| Heard { open: 1.0 - ramp(t, 8.0, 12.0), ..at(Place::InTheJet, Wearing::HelmetOverPlugs) },
            vec![
                (0.5, StairStep),
                (1.1, StairStep),
                (1.7, StairStep),
                (3.2, Buckle),
                (4.3, Buckle),
                (5.6, Buckle),
                (12.0, CanopySealed),
            ],
        ),
        (
            "start",
            26.0,
            |t| {
                let apu = ramp(t, 1.0, 7.0) - ramp(t, 20.0, 23.0);
                let turning = ramp(t, 9.0, 19.0);
                Heard { apu, stopped: 1.0 - turning, open: 1.0, ..at(Place::InTheJet, Wearing::Helmet) }
            },
            vec![(10.0, Bing), (11.0, Bing)],
        ),
        (
            "canopy",
            20.0,
            |t| Heard { stopped: 0.0, open: 1.0 - ramp(t, 4.0, 9.0), ..at(Place::InTheJet, Wearing::Helmet) },
            vec![(9.0, CanopySealed)],
        ),
        (
            "taxi-queue",
            16.0,
            |t| {
                let push = |at: f64| ramp(t, at, at + 0.6) - ramp(t, at + 1.2, at + 2.4);
                let power = 0.03 + 0.16 * (push(2.0) + push(8.0) + push(12.5));
                Heard { outside: 1.0, ahead: 0.2, power, rolling: 6.0, stopped: 0.0, wearing: 0.0, ..cruise_on_the_ground() }
            },
            vec![],
        ),
        (
            "bar",
            14.0,
            |t| Heard { stir: 0.6 + 0.4 * ramp(t, 6.0, 6.5) - 0.5 * ramp(t, 7.5, 9.0), ..at(Place::Bar, Wearing::Nothing) },
            vec![(2.0, Cup), (4.6, Chair), (9.5, Phone), (11.5, Cup)],
        ),
        (
            "old-jet",
            40.0,
            |t| {
                let place = if t < 6.4 { Place::FlightLine } else { Place::OldJet };
                let wearing = if t < 6.6 { Wearing::Plugs } else { Wearing::Nothing };
                Heard { mains: ramp(t, 17.0, 28.0), q: if t > 33.0 { 9_000.0 } else { 0.0 }, ..at(place, wearing) }
            },
            with(
                (0..11).map(|i| (0.6 + 0.52 * i as f64, StairStep)).chain(walk(6.8, 10, 0.62)).collect(),
                &[(13.6, BagDown), (15.2, Buckle), (17.0, PowerOn), (31.0, Toaster)],
            ),
        ),
        // Turning on the ground, up to a hover, away, and back down on to the wheels: beside it, and from the seat.
        ("helo-outside", 40.0, |t| Heard { outside: 1.0, ..helicopter(t) }, vec![(36.0, Touchdown)]),
        ("helo-inside", 40.0, |t| headset(helicopter(t)), vec![(36.0, Touchdown)]),
        (
            "helo-past",
            26.0,
            |t| {
                // 45 m/s, 60 metres up and 40 to the side, sinking a little: heard long before it is over you.
                let along = 45.0 * (t - 14.0);
                let far = (along * along + 40.0 * 40.0 + 60.0 * 60.0f64).sqrt();
                let slap = 0.75 * (1.0 - ramp(t, 13.0, 16.0)) + 0.1;
                Heard { outside: 1.0, ahead: (-along / far) as f32, far: far as f32, up: 60.0, q: 1_200.0, slap, ..hovering() }
            },
            vec![],
        ),
        // Ninety jets, as the mission has them: a while among them in the turn, somebody breathes in, and they all
        // go. The picture is outside by then.
        (
            "push",
            18.0,
            |t| {
                let many = (ramp(t, 5.1, 5.6) - ramp(t, 9.6, 13.1)).max(0.15);
                let wearing = if t < 4.0 { cruise().wearing } else { 0.0 };
                Heard { many, burner: ramp(t, 5.1, 5.8), outside: if t < 4.0 { 0.0 } else { 1.0 }, wearing, ..cruise() }
            },
            vec![(4.0, Breath)],
        ),
        // The anthem as the flypast has it: on the radio from behind the jet, waiting where she waits, and then among the
        // crowd for the last note and two jets.
        ("anthem", 134.0, |t| anthem(t, false), vec![]),
        ("anthem-stand", 134.0, |t| anthem(t, true), vec![]),
        // The same half minute twice: as a camera on the shelf hears it, and as the pilot does.
        ("cockpit-bare", 24.0, |t| Heard { wearing: 0.0, ..working(t) }, vec![]),
        ("cockpit-helmet", 24.0, working, vec![]),
        // Each small thing by itself, five times over, in a quiet room: for judging them one by one.
        (
            "foley",
            96.0,
            |_| Heard { stir: 0.0, ..at(Place::LifeSupport, Wearing::Nothing) },
            [Step, StairStep, DoorOpens, DoorShuts, Cup, Chair, BagDown, Buckle, HelmetOn, CanopySealed, Toaster, PowerOn]
                .into_iter()
                .enumerate()
                .flat_map(|(k, cue)| {
                    let (n, gap) = if k < 2 { (13, 0.54) } else { (4, 1.8) };
                    (0..n).map(move |i| (8.0 * k as f64 + 0.3 + gap * i as f64 + 0.03 * ((i * 7 % 5) as f64 - 2.0), cue))
                })
                .collect(),
        ),
        (
            "radio",
            26.0,
            |t| {
                // Near and clear, then far and weak, then one's own turn to speak.
                let radio = if (2.0..8.0).contains(&t) {
                    0.95
                } else if (10.0..16.0).contains(&t) {
                    0.25
                } else {
                    0.0
                };
                Heard { radio, key: if (18.0..24.0).contains(&t) { 1.0 } else { 0.0 }, ..cruise() }
            },
            vec![(2.2, Voice), (10.2, Voice)],
        ),
        (
            "low-pass",
            22.0,
            |t| {
                // 420 knots, 150 metres up, passing 60 metres to one side after 11 seconds.
                let along = 216.0 * (t - 11.0);
                let far = (along * along + 60.0 * 60.0 + 150.0 * 150.0f64).sqrt();
                Heard {
                    outside: 1.0,
                    ahead: (-along / far) as f32,
                    far: far as f32,
                    up: 150.0,
                    power: 0.9,
                    wearing: 0.0,
                    ..cruise()
                }
            },
            vec![],
        ),
        (
            "take-off-watched",
            24.0,
            |t| {
                // Rolls from 700 metres off, and lifts away past the listener.
                let along = -700.0 + if t < 4.0 { 0.0 } else { 4.5 * (t - 4.0) * (t - 4.0) };
                let up = 3.0 + if along > 250.0 { 0.32 * (along - 250.0) } else { 0.0 };
                let far = (along * along + 80.0 * 80.0 + up * up).sqrt();
                let burner = ramp(t, 3.4, 4.6);
                Heard {
                    outside: 1.0,
                    ahead: (-along / far) as f32,
                    far: far as f32,
                    up: up as f32,
                    power: ramp(t, 0.5, 3.5),
                    burner,
                    q: 0.0,
                    wearing: 0.0,
                    ..cruise()
                }
            },
            vec![],
        ),
    ]
}

fn hovering() -> Heard {
    Heard { craft: 1.0, rotor: 1.0, lift: 1.0, torque: 0.75, power: 0.0, q: 0.0, mach: 0.0, wearing: 0.0, ..cruise() }
}

fn headset(mut h: Heard) -> Heard {
    h.wear(Wearing::Headset);
    h
}

fn helicopter(t: f64) -> Heard {
    let up = ramp(t, 4.0, 7.0) - ramp(t, 35.5, 36.5);
    let fast = ramp(t, 11.0, 18.0) - ramp(t, 24.0, 33.0);
    Heard {
        lift: 0.12 + 0.88 * up,
        torque: 0.28 + 0.45 * up - 0.20 * (ramp(t, 23.0, 25.0) - ramp(t, 31.0, 34.0)) + 0.1 * fast,
        q: 1_500.0 * fast,
        slap: 0.9 * (ramp(t, 24.0, 26.5) - ramp(t, 32.0, 34.0)),
        stall: 0.25 * (ramp(t, 32.0, 33.5) - ramp(t, 34.5, 35.5)),
        firmness: 0.3,
        ..hovering()
    }
}

/// Cruise, full power, burner, a hard pull, and ease off.
fn working(t: f64) -> Heard {
    let pull = ramp(t, 14.0, 14.8) - ramp(t, 19.0, 20.0);
    Heard {
        power: 0.6 + 0.4 * ramp(t, 4.0, 6.0) - 0.4 * ramp(t, 20.0, 22.0),
        burner: ramp(t, 8.0, 8.8) - ramp(t, 20.0, 20.8),
        q: 26_000.0 + 20_000.0 * ramp(t, 5.0, 14.0) - 14_000.0 * ramp(t, 14.0, 20.0),
        alpha: 2.0 + 17.0 * pull,
        buffet: 0.7 * pull,
        strain: 0.9 * pull,
        ..cruise()
    }
}

fn cruise_on_the_ground() -> Heard {
    Heard { q: 0.0, mach: 0.0, alpha: 0.0, ..cruise() }
}

fn tell((name, seconds, story, cues): Piece, folder: &str) {
    let mut counts = [0.0; Cue::ALL.len()];
    let mut next = 0;
    let sound = render(seconds, |t| {
        let mut h = Heard { clock: t as f32, counts, ..story(t) };
        while cues.get(next).is_some_and(|(when, _)| t >= *when) {
            h.cue(cues[next].1);
            next += 1;
        }
        counts = h.counts;
        h
    });
    say(name, &sound);
    save(&sound, &format!("{folder}/{name}.wav"));
}

/// The moments of a flight, each steady.
fn moments() -> Vec<(&'static str, Heard)> {
    let full = Heard { power: 1.0, q: 34_000.0, mach: 0.72, ..cruise() };
    vec![
        ("idle", Heard { power: 0.0, q: 14_000.0, mach: 0.46, alpha: 4.0, brake: 1.0, ..cruise() }),
        ("cruise", cruise()),
        ("full power", full),
        ("burner", Heard { burner: 1.0, ..full }),
        ("fast and low", Heard { burner: 1.0, q: 80_000.0, mach: 1.08, alpha: 1.0, ..full }),
        ("hard turn", Heard { burner: 0.5, q: 30_000.0, alpha: 19.0, buffet: 0.7, strain: 0.9, ..full }),
        ("approach", Heard { power: 0.25, q: 3_000.0, mach: 0.21, alpha: 10.0, gear: 1.0, ..cruise() }),
        ("rollout", Heard { power: 0.0, q: 1_800.0, mach: 0.16, alpha: 4.0, gear: 1.0, rolling: 55.0, ..cruise() }),
        ("stopped", Heard { power: 0.0, q: 0.0, mach: 0.0, alpha: 0.0, gear: 1.0, ..cruise() }),
    ]
}

/// The whole of it: idle, full power, burner, hard turn, slow approach, touchdown, stop.
fn standard(t: f64) -> (Heard, Option<Cue>) {
    let between = |from: f64, to: f64| (((t - from) / (to - from)).clamp(0.0, 1.0)) as f32;
    // Up from the first time and down from the second.
    let swell = |a: f64, b: f64, c: f64, d: f64| between(a, b) - between(c, d);
    let mix = |a: f32, b: f32, x: f32| a + (b - a) * x;
    let slowing = between(36.0, 48.0);
    let landed = between(58.0, 58.02);
    let speed =
        mix(mix(mix(14_000.0, 34_000.0, between(6.0, 16.0)), 62_000.0, between(14.0, 24.0)), 24_000.0, between(25.0, 33.0));
    let stopping = between(58.0, 74.0);
    let q = mix(mix(speed, 3_000.0, slowing), 0.0, stopping);
    let pull = swell(26.0, 27.0, 33.0, 34.0);
    let gear = between(43.0, 48.0);
    let h = Heard {
        clock: t as f32,
        power: mix(between(5.0, 8.0), 0.25, between(35.0, 37.0)) - 0.25 * between(57.0, 58.0),
        burner: swell(14.0, 15.0, 34.0, 35.0),
        q,
        mach: 0.0037 * q.sqrt(),
        alpha: 3.0 + 16.0 * pull + 7.0 * slowing - 9.0 * landed,
        buffet: 0.7 * swell(26.6, 27.0, 33.0, 33.4),
        strain: 0.9 * pull,
        gear,
        gear_moving: if gear > 0.0 && gear < 1.0 { 1.0 } else { 0.0 },
        rolling: if t >= 58.0 { 70.0 * (1.0 - stopping) } else { 0.0 },
        firmness: 0.4,
        ..cruise()
    };
    let at = |when: f64| t < when && t + 1.0 / PICTURES >= when;
    let cues = [
        (20.0, Cue::GatePassed),
        (23.0, Cue::GateMissed),
        (43.0, Cue::GearUnlocked),
        (48.0, Cue::GearLocked),
        (58.0, Cue::Touchdown),
        (75.0, Cue::Medal),
        (78.0, Cue::NewBest),
    ];
    (h, cues.into_iter().find(|(when, _)| at(*when)).map(|(_, cue)| cue))
}

/// Tell a story to a new synthesiser, a picture at a time.
fn render(seconds: f64, mut story: impl FnMut(f64) -> Heard) -> Sound {
    let mut synth = Synth::new(RATE, bank());
    let all = (seconds * RATE as f64) as usize;
    let mut sound = [vec![0.0; all], vec![0.0; all]];
    let step = (RATE as f64 / PICTURES) as usize;
    let [left, right] = &mut sound;
    for (i, (l, r)) in left.chunks_mut(step).zip(right.chunks_mut(step)).enumerate() {
        synth.render(&story(i as f64 / PICTURES), l, r);
    }
    sound
}

/// 24-bit samples in the plainest of files.
fn save(sound: &Sound, path: &str) {
    let mut data = Vec::new();
    for (l, r) in sound[0].iter().zip(&sound[1]) {
        for x in [l, r] {
            data.extend_from_slice(&((x.clamp(-1.0, 1.0) * 8_388_607.0) as i32).to_le_bytes()[..3]);
        }
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    for half in [1u16, 2] {
        out.extend_from_slice(&half.to_le_bytes());
    }
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 6).to_le_bytes());
    for half in [6u16, 24] {
        out.extend_from_slice(&half.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out).expect("the folder should be writable");
}

fn part(sound: &Sound, from: f64, to: f64) -> Sound {
    let at = |t: f64| ((t * RATE as f64) as usize).min(sound[0].len());
    [0, 1].map(|i| sound[i][at(from)..at(to)].to_vec())
}

fn say(name: &str, sound: &Sound) {
    let rate = RATE as f64;
    let octaves: Vec<String> = bands(sound, rate).iter().map(|b| format!("{b:5.0}")).collect();
    println!(
        "{name:<24}{:7.1}{:7.1}{:7.1}{:7.1}  {}",
        loudness(sound, rate),
        loudness(&on_a_television(sound, rate), rate),
        true_peak(sound),
        worst_click(sound, rate),
        octaves.join("")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--heard") {
        return replay(&args[1..]);
    }
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let only = args.get(1);
    let heads: Vec<String> = BANDS.iter().map(|b| format!("{b:5.0}")).collect();
    println!("{:<24}{:>7}{:>7}{:>7}{:>7}  {}", "", "LUFS", "TV", "peak", "click", heads.join(""));

    for piece in story() {
        if only.is_none_or(|o| o == piece.0) {
            tell(piece, folder);
        }
    }
    if only.is_some_and(|o| o != "flight") {
        return;
    }
    for (view, outside) in [("cockpit", 0.0), ("outside", 1.0)] {
        for (name, heard) in moments() {
            if only.is_some() {
                break;
            }
            let sound = render(6.0, |t| seen(Heard { clock: t as f32, outside, ..heard }));
            say(&format!("{view}: {name}"), &part(&sound, 1.5, 6.0));
        }
        let mut counts = [0.0; Cue::ALL.len()];
        let sound = render(81.0, |t| {
            let (mut heard, cue) = standard(t);
            heard.counts = counts;
            if let Some(cue) = cue {
                heard.cue(cue);
                counts = heard.counts;
            }
            seen(Heard { outside, ..heard })
        });
        say(&format!("{view}: whole flight"), &sound);
        for (what, from, to) in [("burner lights", 14.0, 15.0), ("gear locks", 47.98, 48.3), ("touchdown", 58.0, 58.4)] {
            say(&format!("{view}:   {what}"), &part(&sound, from, to));
        }
        save(&sound, &format!("{folder}/flight-{view}.wav"));
    }
    if only.is_some() {
        return;
    }
    // From in front, where the fans are.
    let sound = render(6.0, |t| seen(Heard { clock: t as f32, outside: 1.0, ahead: 1.0, power: 0.1, ..cruise() }));
    say("in front: near idle", &part(&sound, 1.5, 6.0));

    // Each cue alone over a quiet cruise, and in a file together.
    let mut all: Sound = Default::default();
    for cue in Cue::ALL {
        let mut told = false;
        let mut heard = cruise();
        let sound = render(3.0, |t| {
            if t >= 1.0 && !told {
                told = true;
                heard.cue(cue);
            }
            Heard { clock: t as f32, firmness: 0.4, ..heard }
        });
        say(&format!("cue: {cue:?}"), &part(&sound, 1.0, 1.4));
        for (all, one) in all.iter_mut().zip(&sound) {
            all.extend_from_slice(one);
        }
    }
    save(&all, &format!("{folder}/cues.wav"));

    for (view, outside) in [("cockpit", 0.0), ("outside", 1.0)] {
        let start = std::time::Instant::now();
        render(60.0, |t| seen(Heard { clock: t as f32, outside, burner: 1.0, power: 1.0, ..cruise() }));
        println!("{view}: {:.2} ms for a second of sound", start.elapsed().as_secs_f64() * 1e3 / 60.0);
    }
}

/// Nobody outside wears the pilot's helmet.
fn seen(mut h: Heard) -> Heard {
    if h.outside > 0.5 {
        h.wear(Wearing::Nothing);
    }
    h
}

/// `--heard FILE OUT.wav [outside]`: a real flight, as a test in guns-app wrote it down with `GUNS_HEARD=FILE`, sixty
/// `Heard`s to the second.
fn replay(args: &[String]) {
    let [file, out, rest @ ..] = args else { panic!("a file to read and one to write") };
    let numbers: Vec<f32> =
        std::fs::read(file).expect("what was heard").as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let all: Vec<Heard> = numbers.as_chunks().0.iter().map(Heard::from_array).collect();
    let outside = !rest.is_empty();
    let sound = render(all.len() as f64 / PICTURES, |t| {
        let h = all[((t * PICTURES).round() as usize).min(all.len() - 1)];
        if outside { seen(Heard { outside: 1.0, ahead: -1.0, ..h }) } else { h }
    });
    say(out, &sound);
    save(&sound, out);
}
