//! Pictures of far jets with their pixels enlarged, and a check that they hold still.

use crate::jets::Shot;
use crate::jets::scenes::{bandit_at, jet, looking};
use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_core::{Frame, JetKind, Livery, Quat, V3, units::deg, v3};
use guns_render::Seat;

/// Four distances, each as a whole picture, and a sheet of close-ups with every pixel enlarged.
pub fn far(stage: &mut Stage, out: &str, size: (u32, u32)) {
    let stem = out.strip_suffix(".png").unwrap_or(out);
    let close: Vec<Picture> = [200.0, 600.0, 1500.0, 3000.0]
        .iter()
        .map(|&distance| {
            let shot = bandit_at(distance, 0.0);
            let whole = shot.draw(stage);
            whole.save(&format!("{stem}-{distance:.0}m.png"));
            let (x, y) = shot.camera.project(size.0 as f64 / size.1 as f64, shot.frame.others[0].pos).expect("the bandit is ahead");
            let at = ((x * 0.5 + 0.5) * size.0 as f64, (0.5 - y * 0.5) * size.1 as f64);
            let span = if distance < 400.0 { 120 } else { 60 };
            whole.close_up(at, (span, span), 720 / span)
        })
        .collect();
    Picture::grid(&close, 4).save(out);
}

/// Whether a far jet holds still to the eye. Prints how much light it takes from the sky, and how
/// dark its darkest pixel is, as it creeps across one pixel in eighths, nose-on where the wings are
/// thinnest. Then how much the picture changes where one way of drawing takes over from another.
pub fn steady(stage: &mut Stage, out: &str, size: (u32, u32)) {
    let look = |stage: &mut Stage, distance: f64, creep: f64| {
        let eye = v3(0.0, 2000.0, 0.0);
        let pixel = 2.0 * (deg(30.0)).tan() / size.1 as f64;
        let to = V3::from_heading(0.0, deg(6.0));
        let att = Quat::look(-to, V3::UP) * Quat::from_heading_pitch_bank(deg(6.0), 0.0, deg(20.0));
        let other = jet(2, JetKind::Su27, Livery::Veteran, eye + to * distance + V3::RIGHT * (creep * pixel * distance), att);
        let shot = Shot {
            frame: Frame { player: jet(1, JetKind::F22, Livery::Raptor, eye - to * 500.0, Quat::IDENTITY), others: vec![other], ..Default::default() },
            camera: looking(eye, eye + to, 60.0),
            seat: Seat::Outside,
            sun: V3::from_heading(deg(200.0), deg(35.0)),
            time: 0.0,
        };
        shot.draw(stage).close_up((size.0 as f64 * 0.5, size.1 as f64 * 0.5), (100, 100), 1)
    };
    // The same sky with the jet too far away to see.
    let empty = look(stage, 4.0e6, 0.0);
    let dark = |p: &Picture| {
        let brightness = |t: &[u8; 4]| (t[0] as f64 + t[1] as f64 + t[2] as f64) / 3.0;
        let pairs = empty.rgba.as_chunks::<4>().0.iter().zip(p.rgba.as_chunks::<4>().0);
        // One step of difference is only the noise that hides banding.
        let taken = pairs.map(|(sky, t)| brightness(sky) - brightness(t)).filter(|d| *d > 1.0);
        taken.fold((0.0, 0.0f64), |(sum, most), d| (sum + d, most.max(d)))
    };
    let mut close = Vec::new();
    for distance in [1500.0, 3000.0, 6000.0] {
        println!("{distance:.0} m: total and deepest darkening at each eighth of a pixel");
        for i in 0..8 {
            let p = look(stage, distance, i as f64 / 8.0);
            let (sum, most) = dark(&p);
            assert!(sum > 0.0 && sum < 100_000.0, "expected one small jet, but found {sum}");
            println!("  {i}/8  {sum:7.0} {most:5.1}");
            if i % 2 == 0 {
                close.push(p.close_up((50.0, 50.0), (24, 24), 16));
            }
        }
    }
    Picture::grid(&close, 4).save(out);
    // Same jet a hair nearer and further than each change-over, found from its width in pixels.
    let per_metre = size.1 as f64 / (2.0 * (deg(30.0)).tan());
    for width in [300.0, 60.0, 8.0] {
        let there = |w: f64| 2.0 * 11.6 * per_metre / w;
        let (a, b) = (look(stage, there(width * 1.02), 0.0), look(stage, there(width * 0.98), 0.0));
        let (c, d) = (look(stage, there(width * 1.10), 0.0), look(stage, there(width * 1.06), 0.0));
        let differ = |a: &Picture, b: &Picture| a.rgba.iter().zip(&b.rgba).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / dark(a).0.max(1.0);
        println!("{width:3.0} pixels wide: change across the change-over {:.3}, for the same step beside it {:.3}", differ(&a, &b), differ(&c, &d));
    }
}
