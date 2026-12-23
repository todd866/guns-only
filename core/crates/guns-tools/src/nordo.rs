//! `guns nordo talk FOLDER [WIDTHxHEIGHT] [EVERY] [pad|remote|touch|keyboard] [ROUND] [two|alone] [FROM]`: ordinary people by
//! script play a round in the game itself, with a picture every so many seconds and at the end what was said.
//!
//! `guns nordo signs FOLDER [WIDTHxHEIGHT] [detail] [ONLY]`: every sign as the pilot of the next jet sees it, looking closely.

use crate::jets::models;
use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::nordo::guest::Hands;
use guns_app::nordo::page::told;
use guns_app::nordo::talk::Turn;
use guns_app::{App, Craft, CraftAssets, Go};
use guns_app::nordo::signs::{Sign, signer as hold};
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, Frame, Held, JetFrame, JetId, JetKind, Livery, Quat, V3, button, v3};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

const EYE: V3 = v3(0.0, 0.93, 3.62);

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "talk") {
        return talk(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "still") {
        return still(&args[1..]);
    }
    let [_, dir, rest @ ..] = args else { panic!("signs and a folder") };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV } };
    let mut stage = Stage::open(size, quality);
    crate::trainer::load(&mut stage, &models());
    stage.signer();
    stage.clouds(&Weather::default());
    let att = Quat::from_heading_pitch_bank(deg(80.0), deg(2.0), 0.0);
    let pos = v3(0.0, 2_400.0, 0.0);
    let digits = (0..10).map(Sign::Digit);
    let all: Vec<Sign> = digits.chain(Sign::ALL.into_iter().skip(1)).collect();
    for (side, name) in [(1.0, "right"), (-1.0, "left")] {
        // Beside him and a little behind, as somebody on his wing is.
        let from = pos + att.rotate(EYE + v3(9.5 * side, 0.1, -3.0));
        let mut sheet = Vec::new();
        for (i, sign) in all.iter().enumerate() {
            if rest.get(2).is_some_and(|only| only.parse() != Ok(i)) {
                continue;
            }
            let eye = pos + att.rotate(EYE);
            let to = att.unrotate(from - eye).unit();
            // One by itself is a film: twelve moments of a second and a half.
            let film: Vec<f64> = (0..12).map(|k| f64::from(k) * 0.125).collect();
            let still: &[f64] = if matches!(sign, Sign::Digit(_)) { &[0.0] } else { &[0.17, 0.62, if *sign == Sign::Cleared { 1.9 } else { 1.05 }] };
            let times = if rest.get(2).is_some() { &film } else { still };
            for t in times {
                let mut signer = JetFrame { id: JetId(3), kind: JetKind::Signer, livery: Livery::School, pos: eye, att, ..Default::default() };
                signer.surfaces.signs = hold(sign.at(*t), 1.0, [guns_core::math::atan2(to.x, to.z), guns_core::math::asin(to.y)], 0.0);
                let mut leader = JetFrame { id: JetId(2), kind: JetKind::Swift, livery: Livery::School, pos, att, power: 0.6, ..Default::default() };
                leader.surfaces.signs.apart = true;
                let frame = Frame { player: JetFrame { id: JetId(1), kind: JetKind::Swift, livery: Livery::School, pos: from - att.rotate(EYE), att, ..Default::default() }, others: vec![leader, signer], ..Default::default() };
                let camera = Camera { eye: from, att: Quat::look(eye + att.rotate(v3(0.0, -0.02, 0.09)) - from, V3::UP), fov_y: deg(4.7), near: 0.1 };
                let scene = Scene { camera, seat: Seat::Outside, light: Light { sun: V3::from_heading(deg(255.0), deg(42.0)) }, weather: Weather::default(), time: 4.0, exposure: 1.0, frame: &frame };
                (0..3).for_each(|_| stage.draw(&scene));
                sheet.push(stage.picture(&scene));
            }
        }
        let across = if sheet.len() < 6 { sheet.len() as u32 } else { 6 };
        Picture::grid(&sheet, across).save(&format!("{dir}/signs-{name}.png"));
        println!("{dir}/signs-{name}.png");
    }
}

fn talk(args: &[String]) {
    let dir = args.first().expect("a folder");
    let size = crate::size(args.get(1));
    let which = |i: usize| args.get(i).map_or("", String::as_str);
    let every: f64 = which(2).parse().unwrap_or(2.0);
    let device = match which(3) {
        "remote" => Device::Remote,
        "touch" => Device::Touch,
        "keyboard" => Device::Keyboard,
        _ => Device::Pad,
    };
    let round: u64 = which(4).parse().unwrap_or(1);
    // One person, or two; the game is the other, and an ordinary sort of person.
    let two = which(5) != "alone";
    let from: f64 = which(6).parse().unwrap_or(0.5);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let files = guns_app::Assets::read_for(&assets, b"begun yes").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes", false);
    crate::phone(&mut app, device, size);
    app.set_shape(size);
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::NoRadio, &none);
    if app.wants().is_some() {
        let swift = CraftAssets::read(Craft::Swift, &assets).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
        stage.bring(&mut app, &swift);
    }
    app.talk_with_hands(round, [Some(0), two.then_some(1)]);
    stage.clouds(&app.scene().weather);
    let wide = size.0 as f32 / size.1 as f32 * 1080.0;
    let glass = (device == Device::Touch).then(|| guns_app::Glass { tall: 390.0 * size.1 as f32 / size.0.min(size.1) as f32, edges: if size.0 > size.1 { [47.0, 0.0, 47.0, 21.0] } else { [0.0, 47.0, 0.0, 34.0] } });
    let mut people: Vec<Hands> = (0..1 + usize::from(two)).map(|i| Hands::new(i, device, round, wide, glass)).collect();
    let (mut next, mut kept) = (from, 0);
    for i in 1..60 * 400 {
        let time = i as f64 / 60.0;
        let n = app.nordo().expect("two jets");
        let turn = n.talk.turn.clone();
        // The first one is there, and then the second presses something.
        let hello = |i: usize| DeviceInput { pressed: if i == 1 && (0.1..0.12).contains(&time) { button::A } else if i == 0 && time < 0.05 { button::UP } else { 0 }, ..none };
        let held: Vec<Held> = people.iter_mut().enumerate().map(|(i, p)| Held { id: i as u32 + 1, model: 7, input: if two && time < 0.3 { hello(i) } else { p.input(n) } }).collect();
        app.advance_all(time, &held);
        stage.cut(&mut app);
        let n = app.nordo().expect("two jets");
        if std::mem::discriminant(&turn) != std::mem::discriminant(&n.talk.turn) && time > from {
            next = next.min(time + 0.7);
        }
        if time > next - 0.09 {
            stage.show_life(&mut app);
            stage.draw(&app.scene());
        }
        if time >= next {
            next = time + every;
            kept += 1;
            let path = format!("{dir}/talk-{kept:02}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let n = app.nordo().expect("two jets");
            println!("talk-{kept:02} {time:.1} s {:?} {:?}", n.home.leg, n.talk.turn);
        }
        let n = app.nordo().expect("two jets");
        if n.talk.turn == Turn::Over && turn == Turn::Over && next > time + every - 0.5 {
            break;
        }
    }
    let n = app.nordo().expect("two jets");
    n.talk.lines.iter().for_each(|l| println!("{}", told(l, &n.shown_seats()).join(". ")));
}

/// `guns nordo still OUT.png SIGN [WIDTHxHEIGHT] [left]`: one of them, as large as a television has him, at the detail of a Mac.
fn still(args: &[String]) {
    let [out, which, rest @ ..] = args else { panic!("a file and a sign") };
    let size = crate::size(rest.first());
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::MAC });
    crate::trainer::load(&mut stage, &models());
    stage.signer();
    stage.clouds(&Weather::default());
    let side = if rest.get(1).is_some_and(|s| s == "left") { -1.0 } else { 1.0 };
    let sign = (0..10).map(Sign::Digit).chain(Sign::ALL.into_iter().skip(1)).nth(which.parse().expect("a number")).expect("a sign");
    let att = Quat::from_heading_pitch_bank(deg(80.0), deg(2.0), 0.0);
    let (pos, eye) = (v3(0.0, 2_400.0, 0.0), v3(0.0, 2_400.0, 0.0) + att.rotate(EYE));
    let from = pos + att.rotate(EYE + v3(9.5 * side, 0.1, -3.0));
    let to = att.unrotate(from - eye).unit();
    let mut signer = JetFrame { id: JetId(3), kind: JetKind::Signer, livery: Livery::School, pos: eye, att, ..Default::default() };
    signer.surfaces.signs = hold(sign.at(0.17), 1.0, [guns_core::math::atan2(to.x, to.z), guns_core::math::asin(to.y)], 0.0);
    let mut leader = JetFrame { id: JetId(2), kind: JetKind::Swift, livery: Livery::School, pos, att, power: 0.6, ..Default::default() };
    leader.surfaces.signs.apart = true;
    let frame = Frame { player: JetFrame { id: JetId(1), kind: JetKind::Swift, livery: Livery::School, pos: from - att.rotate(EYE), att, ejected: true, ..Default::default() }, others: vec![leader, signer], ..Default::default() };
    let camera = Camera { eye: from, att: Quat::look(eye + att.rotate(v3(0.0, -0.03, 0.10)) - from, V3::UP), fov_y: deg(5.2), near: 0.1 };
    let scene = Scene { camera, seat: Seat::Outside, light: Light { sun: V3::from_heading(deg(200.0), deg(38.0)) }, weather: Weather::default(), time: 4.0, exposure: 1.0, frame: &frame };
    (0..6).for_each(|_| stage.draw(&scene));
    stage.picture(&scene).save(out);
}
