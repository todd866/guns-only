//! `guns nordo talk FOLDER [WIDTHxHEIGHT] [EVERY] [hurried|clear|unsure|slips] [the same for the leader]`: two people by
//! script hold a conversation, with a picture every so many seconds and what they said.
//!
//! `guns nordo signs FOLDER [WIDTHxHEIGHT] [detail] [ONLY]`: every sign as the pilot of the next jet sees it, looking closely.

use crate::jets::models;
use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::nordo::guest::{Guest, Manner};
use guns_app::nordo::page::{self, Seats, means, told};
use guns_app::nordo::talk::{Said, Talk, Turn};
use guns_app::nordo::{BESIDE, camera, frame};
use guns_app::nordo::signs::{Sign, signer as hold};
use guns_core::units::deg;
use guns_core::{Device, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::{Camera, Overlay, Light, Quality, Scene, Seat, Weather};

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
    let every: f64 = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(1.0);
    let manner = |i: usize| match args.get(i).map_or("", String::as_str) {
        "hurried" => Manner::Hurried,
        "slips" => Manner::Slips,
        "unsure" => Manner::Unsure,
        _ => Manner::Clear,
    };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    crate::trainer::load(&mut stage, &models());
    stage.signer();
    stage.clouds(&Weather::default());
    let mut talk = Talk::new(7);
    let mut two = [
        Guest::new(0, manner(3), &[Said::Sign(Sign::Gear), Said::Number(6, 3)]),
        Guest::new(1, manner(4), &[Said::Number(2, 4), Said::Sign(Sign::Gear)]),
    ];
    let seats = Seats { place: [Some(0), Some(1)], device: [Device::Pad; 2] };
    let att = Quat::from_heading_pitch_bank(deg(80.0), deg(2.0), 0.0);
    let (mut next, mut kept, mut out, mut over) = (0.6, 0, 0.0f32, 0.0);
    while over < 1.5 && talk.time < 240.0 {
        let keys = [two[0].keys(&talk), two[1].keys(&talk)];
        let before = talk.turn.clone();
        talk.step(&keys);
        if std::mem::discriminant(&before) != std::mem::discriminant(&talk.turn) {
            next = f64::min(next, talk.time + 0.7);
        }
        out = if talk.both().is_some() { (out + 0.006).min(1.0) } else { 0.0 };
        over += if talk.turn == Turn::Over { guns_core::DT } else { 0.0 };
        if talk.time < next {
            continue;
        }
        next = talk.time + every;
        kept += 1;
        let lead = v3(0.0, 2_400.0, 0.0) + att.forward() * (130.0 * talk.time);
        let places = [(lead + att.rotate(BESIDE), att), (lead, att)];
        let frame = frame(&talk, &places, out);
        let scene = Scene { camera: camera(&talk, &places), seat: Seat::Outside, light: Light { sun: V3::from_heading(deg(255.0), deg(42.0)) }, weather: Weather::default(), time: 4.0 + talk.time, exposure: 1.0, frame: &frame };
        (0..3).for_each(|_| stage.draw(&scene));
        let mut o = Overlay::new(size);
        page::draw(&mut o, &talk, &seats);
        let path = format!("{dir}/talk-{kept:02}.png");
        stage.picture_under(&scene, &o).save(&path);
        println!("{path} {:.1} s {}", talk.time, match &talk.turn { Turn::Signs(said) => format!("signs {}", said.map_or(String::new(), |s| means(s, talk.about()))), other => format!("{other:?}") });
    }
    talk.lines.iter().for_each(|l| println!("{}", told(l, &seats).join(". ")));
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
