use crate::offscreen::Stage;
use guns_app::{App, Assets};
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
    let land = stage.load_all(&files).expect("land");
    let mut app = App::new(Box::new(land), b"begun yes\nover alaska-knik", false);
    app.set_shape(size);
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &input);
    app.fight_at(0);
    app.bring_to_life(stage.land());
    let mut tick = 0;
    for _ in 0..1800 {
        tick += 1;
        app.advance(tick as f64 / 60.0, &input);
        if app.dogfight().phase == guns_app::dogfight::fight::Phase::Fight { break; }
    }
    app.last_hit();
    let mut boarded = None;
    for frame in 0..3800 {
        let ready = app.driving().is_some_and(|w| w.pickup_ready());
        if ready && boarded.is_none() { boarded = Some(frame); }
        input.pressed = if frame == 60 || boarded == Some(frame - 1) { button::A } else { 0 };
        if boarded.is_some() { input.triggers[1] = 1.0; }
        tick += 1;
        app.advance(tick as f64 / 60.0, &input);
        let name = match frame { 30 => "prompt", 90 => "seat", 185 => "below", 360 => "canopy", 2100 => "flare", 2560 => "landed", 3010 => "pickup",
            _ if boarded == Some(frame) => "door",
            _ if boarded == Some(frame - 180) => "driving",
            _ => continue };
        stage.clouds(&app.scene().weather);
        stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
        println!("{name} {:.2}", frame as f64 / 60.0);
        if name == "driving" { return; }
    }
    panic!("pickup did not board: {:?}", app.driving().map(|w| (w.person(), w.car.pos)));
}
