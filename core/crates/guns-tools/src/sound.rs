//! The sound of a flight, written to files and measured. Nothing is ever played.
//!
//! `guns sound FOLDER` renders each moment of a standard flight in both views, a whole flight, and the
//! apps' own demo, and prints how loud they are: LUFS over the whole range and through a flat television's
//! speakers, the true peak, the level in each octave, and what making it costs.

use guns_app::{App, Plain};
use guns_audio::measure::{BANDS, Sound, bands, loudness, on_a_television, true_peak, worst_click};
use guns_audio::{Cue, Heard, Synth};
use guns_core::DeviceInput;

const RATE: f32 = 48_000.0;
/// Pictures a second, for a story told in pictures.
const PICTURES: f64 = 60.0;

const CRUISE: Heard = Heard {
    playing: 1.0,
    volume: 1.0,
    alive: 1.0,
    ahead: -1.0,
    power: 0.6,
    q: 26_000.0,
    mach: 0.62,
    alpha: 2.0,
    clock: 0.0,
    outside: 0.0,
    burner: 0.0,
    buffet: 0.0,
    strain: 0.0,
    faint: 0.0,
    gear: 0.0,
    gear_moving: 0.0,
    brake: 0.0,
    rolling: 0.0,
    firmness: 0.0,
    counts: [0.0; Cue::ALL.len()],
};

/// The moments of a flight, each steady.
fn moments() -> Vec<(&'static str, Heard)> {
    let full = Heard { power: 1.0, q: 34_000.0, mach: 0.72, ..CRUISE };
    vec![
        ("idle", Heard { power: 0.0, q: 14_000.0, mach: 0.46, alpha: 4.0, brake: 1.0, ..CRUISE }),
        ("cruise", CRUISE),
        ("full power", full),
        ("burner", Heard { burner: 1.0, ..full }),
        ("fast and low", Heard { burner: 1.0, q: 80_000.0, mach: 1.08, alpha: 1.0, ..full }),
        ("hard turn", Heard { burner: 0.5, q: 30_000.0, alpha: 19.0, buffet: 0.7, strain: 0.9, ..full }),
        ("approach", Heard { power: 0.25, q: 3_000.0, mach: 0.21, alpha: 10.0, gear: 1.0, ..CRUISE }),
        ("rollout", Heard { power: 0.0, q: 1_800.0, mach: 0.16, alpha: 4.0, gear: 1.0, rolling: 55.0, ..CRUISE }),
        ("stopped", Heard { power: 0.0, q: 0.0, mach: 0.0, alpha: 0.0, gear: 1.0, ..CRUISE }),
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
        ..CRUISE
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
    let mut synth = Synth::new(RATE);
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

pub fn run(args: &[String]) {
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let heads: Vec<String> = BANDS.iter().map(|b| format!("{b:5.0}")).collect();
    println!("{:<24}{:>7}{:>7}{:>7}{:>7}  {}", "", "LUFS", "TV", "peak", "click", heads.join(""));

    for (view, outside) in [("cockpit", 0.0), ("outside", 1.0)] {
        for (name, heard) in moments() {
            let sound = render(6.0, |t| Heard { clock: t as f32, outside, ..heard });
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
            Heard { outside, ..heard }
        });
        say(&format!("{view}: whole flight"), &sound);
        for (what, from, to) in [("burner lights", 14.0, 15.0), ("gear locks", 47.98, 48.3), ("touchdown", 58.0, 58.4)] {
            say(&format!("{view}:   {what}"), &part(&sound, from, to));
        }
        save(&sound, &format!("{folder}/flight-{view}.wav"));
    }
    // From in front, where the fans are.
    let sound = render(6.0, |t| Heard { clock: t as f32, outside: 1.0, ahead: 1.0, power: 0.1, ..CRUISE });
    say("in front: near idle", &part(&sound, 1.5, 6.0));

    // Each cue alone over a quiet cruise, and in a file together.
    let mut all: Sound = Default::default();
    for cue in Cue::ALL {
        let mut told = false;
        let mut heard = CRUISE;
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

    let mut app = App::new(Box::new(Plain), b"", true);
    let sound = render(28.0, |t| {
        app.advance(t, &DeviceInput::default());
        app.heard()
    });
    say("the demo", &sound);
    save(&sound, &format!("{folder}/demo.wav"));

    for (view, outside) in [("cockpit", 0.0), ("outside", 1.0)] {
        let start = std::time::Instant::now();
        render(60.0, |t| Heard { clock: t as f32, outside, burner: 1.0, power: 1.0, ..CRUISE });
        println!("{view}: {:.2} ms for a second of sound", start.elapsed().as_secs_f64() * 1e3 / 60.0);
    }
}
