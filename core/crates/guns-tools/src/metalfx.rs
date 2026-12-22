//! `guns metalfx DIRECTORY`: whether MetalFX works on this Mac, and which way round it counts.
//!
//! The same second of flight is drawn at full size, stretched from 0.6 of it, and
//! enlarged by MetalFX with each way of counting. The right one is closest to the picture at full
//! size, and should be closer than the stretched one.

use guns_metalfx::Signs;
use guns_render::Quality;

use crate::picture::Picture;
use crate::world::{self, Files};

const SIZE: (u32, u32) = (2560, 1664);
/// Enough for the scaler to have gathered all it can.
const FRAMES: usize = 60;

/// `signs` is `None` for a picture without MetalFX.
fn picture(scale: f32, signs: Option<Signs>) -> Picture {
    let quality = Quality { scale, upscaler: signs.is_some(), ..Quality::MAC };
    let mut stage = world::open(SIZE, quality, &Files::default());
    if let Some(signs) = signs {
        if !stage.has_metalfx() {
            eprintln!("MetalFX is not available here");
            std::process::exit(1);
        }
        stage.scaler.signs = signs;
    }
    for i in (1..FRAMES).rev() {
        world::shot(&mut stage, "canyon", i as f64 / 60.0).with(|scene| stage.draw(scene));
    }
    world::shot(&mut stage, "canyon", 0.0).with(|scene| stage.picture(scene))
}

fn difference(a: &Picture, b: &Picture) -> f64 {
    a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / a.rgba.len() as f64
}

pub fn run(args: &[String]) {
    let [dir] = args else {
        eprintln!("usage: guns metalfx DIRECTORY");
        std::process::exit(2);
    };
    let full = picture(1.0, None);
    let save = |name: &str, p: &Picture| {
        p.save(&format!("{dir}/{name}.png"));
        println!("{name:32} differs by {:.3}", difference(p, &full));
    };
    save("full", &full);
    save("stretched", &picture(0.6, None));
    let mut best = (f64::MAX, Signs::default());
    for (offset, motion) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let signs = Signs { offset, motion };
        let p = picture(0.6, Some(signs));
        save(&format!("metalfx-offset{offset:+}-motion{motion:+}"), &p);
        best = if difference(&p, &full) < best.0 { (difference(&p, &full), signs) } else { best };
    }
    if best.1 == Signs::default() {
        println!("Signs::default() in guns-metalfx is right.");
    } else {
        println!("Signs::default() in guns-metalfx should be {:?}.", best.1);
    }
}
