//! `guns opening OUT [WIDTHxHEIGHT] [mac|tv]`: what somebody sees who has just come, touches the stick after a while, and opens the menu.
use crate::offscreen::Stage;
use guns_app::{App, Assets, Land};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = &args[0];
    std::fs::create_dir_all(dir).expect("picture directory");
    let size = crate::size(args.get(1));
    let quality = if args.get(2).is_some_and(|s| s == "mac") { Quality::MAC } else { Quality::TV };
    let mut stage = Stage::open(size, quality);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = Assets::read_for(&assets, b"over alaska-knik").expect("assets");
    let low = stage.load_all(&files).expect("land");
    let land = stage.load_all(&files).expect("land");
    let mut app = App::new(Box::new(land), b"begun yes\nover alaska-knik\ndrive-at -27500 12500 0.4", false);
    app.set_shape(size);
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &input);
    app.open_front();
    app.bring_to_life(stage.land());
    let mut least = f64::MAX;
    let touch = 60 * 16;
    for tick in 1..touch + 60 * 12 {
        input.left = if tick >= touch && tick < touch + 90 { [0.6, 0.1] } else { [0.0; 2] };
        input.pressed = if tick == touch + 60 * 10 { button::MENU } else { 0 };
        app.advance(tick as f64 / 60.0, &input);
        let jet = app.scene().frame.player;
        least = least.min(jet.pos.y - low.height(jet.pos.x, jet.pos.z));
        let name = match tick - touch {
            -900 => "a-first", -480 => "b-waits", -60 => "c-waits", 3 => "d-touch", 24 => "e-swing", 45 => "f-swing", 75 => "g-peel", 150 => "h-merge", 660 => "i-menu",
            _ => continue,
        };
        stage.clouds(&app.scene().weather);
        stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
        println!("{name}");
    }
    println!("never less than {least:.0} m over the ground");
}
