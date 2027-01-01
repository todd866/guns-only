//! Two ways of drawing the same drive, timed in turn. What else the machine is doing falls on both alike.
use super::{App, Quality, Stage};

/// What A is compared with: `same`, `scale=0.67`, `metalfx=0.6` (a Mac only), `without=NAME,NAME` (see winter.wgsl)
/// or `shaders=FOLDER`, a folder of shaders laid out like the one the game was built from.
pub fn open(size: (u32,u32), mut quality: Quality, change: &str) -> Stage {
    if let Some(folder) = change.strip_prefix("shaders=") {
        return Stage::with_shaders(size, quality, folder).expect("a second stage");
    } else if let Some(value) = change.strip_prefix("scale=") {
        quality.scale = value.parse().expect("a numeric scale");
        assert!(quality.scale > 0. && quality.scale <= 1., "scale must be in (0, 1]");
    } else if let Some(value) = change.strip_prefix("metalfx=") {
        quality = Quality { scale: value.parse().expect("a numeric scale"), upscaler: true, ..quality };
        let stage = Stage::open(size, quality);
        assert!(stage.has_metalfx(), "MetalFX is not available here");
        return stage;
    } else if change != "same" {
        let names = change.strip_prefix("without=").expect("same, scale=, metalfx=, shaders= or without=");
        return Stage::with_winter(size, quality, Some(names)).expect("a second stage");
    }
    Stage::open(size, quality)
}

/// `drive` goes on by one picture. The timing is of a scene that stands still; the pictures are taken after a second of driving.
pub fn compare(a: &mut Stage, b: &mut Stage, app: &mut App, mut drive: impl FnMut(&mut App), path: &str, setting: &str, change: &str) {
    let mut frame = |stage: &mut Stage| {
        let start = std::time::Instant::now();
        stage.draw_app(app);
        stage.wait_all();
        start.elapsed().as_secs_f64()*1000.
    };
    let mut pairs = Vec::with_capacity(300);
    for i in 0..340 {
        let pair = if i%2 == 0 {
            (frame(a), frame(b))
        } else {
            let second = frame(b);
            (frame(a), second)
        };
        if i >= 40 { pairs.push(pair); }
    }
    let [first, second, delta, low, high] = statistics(&pairs);
    let verdict = if low <= 0. && high >= 0. { " cannot tell" } else { "" };
    println!("{path} {setting} against {change}: A {first:.3} ms, B {second:.3} ms, B-A {delta:+.3} ms, 5th–95th [{low:+.3}, {high:+.3}] ms{verdict}");
    for _ in 0..60 {
        drive(app);
        a.draw_app(app);
        b.draw_app(app);
    }
    a.picture_of(app).save(&format!("{path}-A.png"));
    b.picture_of(app).save(&format!("{path}-B.png"));
}

fn statistics(pairs: &[(f64,f64)]) -> [f64;5] {
    fn median(values: &mut [f64]) -> f64 {
        values.sort_by(f64::total_cmp);
        let mid = values.len()/2;
        (values[(values.len()-1)/2] + values[mid])/2.
    }
    let mut a: Vec<_> = pairs.iter().map(|p| p.0).collect();
    let mut b: Vec<_> = pairs.iter().map(|p| p.1).collect();
    let mut differences: Vec<_> = pairs.iter().map(|(a,b)| b-a).collect();
    let delta = median(&mut differences);
    let mut seed = 42u64;
    let mut sample = differences.clone();
    let mut medians = [0.;1000];
    for result in &mut medians {
        for value in &mut sample {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            *value = differences[(seed >> 32) as usize % differences.len()];
        }
        *result = median(&mut sample);
    }
    medians.sort_by(f64::total_cmp);
    [median(&mut a), median(&mut b), delta, medians[49], medians[949]]
}

#[test]
fn shared_noise_cancels_before_taking_the_median() {
    let pairs = [(1., 1.25), (100., 100.25), (2., 2.25), (3., 20.), (4., 4.25)];
    let [a,b,delta,low,high] = statistics(&pairs);
    assert_eq!((a,b), (3.,4.25));
    assert_eq!((delta,low,high), (0.25,0.25,17.));
}
