//! `guns nordo signs FOLDER [WIDTHxHEIGHT] [detail] [ONLY]`: every sign as the pilot of the next jet sees it, looking closely.

use crate::jets::models;
use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::nordo::signs::{Sign, held};
use guns_core::units::deg;
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::jets::AircraftFiles;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

const EYE: V3 = v3(0.0, 0.93, 3.62);

pub fn run(args: &[String]) {
    let [_, dir, rest @ ..] = args else { panic!("signs and a folder") };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV } };
    let mut stage = Stage::open(size, quality);
    crate::trainer::load(&mut stage, &models());
    let file = |name: &str| std::fs::read(models().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (model, color, detail) = (file("signer.glb"), file("signer_color.png"), file("signer_detail.png"));
    stage.load(&AircraftFiles { kinds: &[(JetKind::Signer, [&model; 3])], detail: &detail, colors: &[(Livery::School, &color)] }).expect("the signer");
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
            let times: &[f64] = if matches!(sign, Sign::Digit(_)) { &[0.0] } else { &[0.17, 0.62, if *sign == Sign::Cleared { 1.9 } else { 1.05 }] };
            for t in times {
                let mut signer = JetFrame { id: JetId(3), kind: JetKind::Signer, livery: Livery::School, pos: eye, att, ..Default::default() };
                signer.surfaces.signs = held(*sign, *t, 1.0, [guns_core::math::atan2(to.x, to.z), guns_core::math::asin(to.y)], 0.0);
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
