//! `guns shootout FOLDER [WIDTHxHEIGHT] [PEOPLE] [FROM TO EVERY] [mac|tv]` plays the game in the hangar with so many people at it, on
//! pads and the last on the remote, and the computer in the other seats and behind each of them, and keeps a picture every so
//! many seconds. The hangar needs no files: nothing is loaded. With no people it keeps one still picture of the hangar by
//! itself, from the doorway.

use crate::offscreen::Stage;
use guns_app::shootout::arena::Arena;
use guns_app::shootout::guest::Guest;
use guns_app::shootout::rules::Grade;
use guns_app::couch::PLACES;
use guns_app::{App, Plain};
use guns_core::units::deg;
use guns_core::{Device, Held, Quat, V3, v3};
use guns_render::hall::{One, Things, View};
use guns_render::{Camera, Overlay, Quality};

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let number = |i: usize| args.get(i).and_then(|n| n.parse::<f64>().ok());
    let people = number(2).unwrap_or(4.0).clamp(0.0, 4.0) as usize;
    let (from, to, every) = (number(3).unwrap_or(0.5), number(4).unwrap_or(40.0), number(5).unwrap_or(2.5));
    let quality = if args.get(6).is_some_and(|s| s == "mac") { Quality::MAC } else { Quality::TV };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..quality });
    if people == 0 {
        return still(&mut stage, dir, size);
    }
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.set_shape(size);
    app.advance(0.0, &Default::default());
    app.start_shootout();
    const GRADES: [Grade; PLACES] = [Grade::Ace, Grade::Hand, Grade::Hand, Grade::Rookie];
    const DEVICES: [Device; PLACES] = [Device::Pad, Device::Pad, Device::Pad, Device::Remote];
    let mut guests: Vec<Guest> = (0..people).map(|k| Guest::new(DEVICES[k], GRADES[k], k as u64 + 1)).collect();
    let (mut next, mut over) = (from, 0.0);
    for i in 1..60 * 60 * 8 {
        let time = f64::from(i) / 60.0;
        // A moment to read what it says before anybody moves, and the others sit down with a press.
        let sat = (1.0..1.1).contains(&time);
        let held: Vec<Held> = guests
            .iter_mut()
            .enumerate()
            .filter(|_| time >= 1.0)
            .map(|(k, g)| {
                let id = k as u32 + 1;
                let Some(game) = app.shootout() else { return Guest::idle(g.device, id) };
                match app.place_of(id) {
                    Some(seat) if !sat || k == 0 => g.held(id, seat, game, true, k > 0 && sat),
                    _ => Guest::joins(g.device, id),
                }
            })
            .collect();
        app.advance_all(time, &held);
        over += if app.shootout().is_some_and(|s| s.is_over()) { 1.0 / 60.0 } else { 0.0 };
        if time >= next {
            next += every;
            let path = format!("{dir}/{time:05.1}.png");
            stage.picture_of(&mut app).save(&path);
            let s = app.shootout().expect("the game");
            println!("{path} {:?} at {:.1?}", s.scores(), s.fighters.each_ref().map(|f| f.feet.to_f32()));
        }
        if time > to || over > every {
            break;
        }
    }
}

/// Five bright boxes round where the eye looks, in the eye's own right, up and ahead: so that a picture can be checked
/// against the camera's own sums.
const PROBES: [(&str, V3, [f32; 3]); 5] = [
    ("up", v3(0.0, 1.0, 3.5), [1.0, 0.0, 0.0]),
    ("down", v3(0.0, -1.0, 3.5), [0.0, 1.0, 0.0]),
    ("right", v3(1.0, 0.0, 3.5), [0.0, 0.0, 1.0]),
    ("left", v3(-1.0, 0.0, 3.5), [1.0, 1.0, 0.0]),
    ("ahead", v3(0.0, 0.0, 2.5), [1.0, 0.0, 1.0]),
];

/// The hangar by itself, with the probes in front of the eye, and where each of them was found against where the camera
/// says it should be.
fn still(stage: &mut Stage, dir: &str, size: (u32, u32)) {
    let parts = Arena::new().parts;
    // In the front of the hangar, looking along the doors' wall: nothing stands in the way there.
    let camera = Camera { eye: v3(-10.5, 1.62, 12.3), att: Quat::from_heading_pitch_bank(std::f64::consts::FRAC_PI_2, 0.0, 0.0), fov_y: deg(75.0), near: 0.05 };
    let rect: Vec<u32> = std::env::var("GUNS_RECT").unwrap_or_default().split(',').map(|n| n.parse().unwrap_or(0)).collect();
    let at = if rect.len() == 4 { [rect[0], rect[1], rect[2], rect[3]] } else { [0, 0, size.0, size.1] };
    println!("view at {at:?}");
    let view = View { camera, at };
    let (ahead, right) = (camera.att.forward(), camera.att.right());
    let mut things = Things::default();
    let placed: Vec<(&str, V3, [f32; 3])> = PROBES
        .iter()
        .map(|(name, at, tint)| {
            let at = camera.eye + ahead * at.z + right * at.x + V3::UP * at.y;
            things.seen.push(One::new(at, Quat::IDENTITY, v3(0.2, 0.2, 0.2), *tint).shining(4.0));
            (*name, at, *tint)
        })
        .collect();
    let picture = stage.picture_by(
        |r, out| {
            r.hall.furnish(&r.gpu, &parts);
            r.hall.draw(&r.gpu, &[view], &things, size, out);
        },
        &Overlay::new(size),
    );
    picture.save(&format!("{dir}/still.png"));
    let aspect = f64::from(size.0) / f64::from(size.1);
    for (name, at, tint) in placed {
        let (x, y) = camera.project(aspect, at).unwrap();
        // The pixel where this probe's colour is strongest: its own channels against the others.
        let mut most = (f32::MIN, (0, 0));
        for row in 0..size.1 {
            for col in 0..size.0 {
                let i = ((row * size.0 + col) * 4) as usize;
                let px = [f32::from(picture.rgba[i]), f32::from(picture.rgba[i + 1]), f32::from(picture.rgba[i + 2])];
                let mine = px[0] * tint[0] + px[1] * tint[1] + px[2] * tint[2];
                let theirs = px[0] * (1.0 - tint[0]) + px[1] * (1.0 - tint[1]) + px[2] * (1.0 - tint[2]);
                if mine - theirs > most.0 {
                    most = (mine - theirs, (col, row));
                }
            }
        }
        println!("{name:6} expected ({:.0}, {:.0}), found {:?}", (x + 1.0) * 0.5 * f64::from(size.0), (1.0 - y) * 0.5 * f64::from(size.1), most.1);
    }
}
