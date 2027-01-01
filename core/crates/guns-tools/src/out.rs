//! Both ways out of a dogfight: shot down, or out of fuel. Each ends at the wheel. With `phone` only the second, on glass.
use crate::offscreen::Stage;
use guns_app::{App, Assets};
use guns_core::math::{cos, sin};
use guns_core::{Device, DeviceInput, button, v3};
use guns_render::Quality;
use guns_render::guns_world::base;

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
    let mut tick = 0u32;
    if args.get(3).is_some_and(|s| s == "phone") {
        crate::phone(&mut app, Device::Touch, size);
        return home(&mut stage, app, tick, dir, Device::Touch);
    }
    for _ in 0..1800 {
        tick += 1;
        app.advance(f64::from(tick) / 60.0, &input);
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
        app.advance(f64::from(tick) / 60.0, &input);
        let name = match frame { 30 => "prompt", 90 => "seat", 185 => "below", 360 => "canopy", 2100 => "flare", 2560 => "landed", 3010 => "pickup",
            _ if boarded == Some(frame) => "door",
            _ if boarded == Some(frame - 180) => "driving",
            _ => continue };
        stage.clouds(&app.scene().weather);
        stage.picture_of(&mut app).save(&format!("{dir}/{name}.png"));
        println!("{name} {:.2}", frame as f64 / 60.0);
        if name == "driving" { return home(&mut stage, app, tick, dir, Device::Pad); }
    }
    panic!("pickup did not board: {:?}", app.driving().map(|w| (w.person(), w.car.pos)));
}

/// The other way out of a fight: the fuel ends it, and he lands, parks and drives off. Then back to the jet on foot.
fn home(stage: &mut Stage, mut app: App, mut tick: u32, dir: &str, device: Device) {
    let mut input = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    app.fight_at(2);
    let keep = |stage: &mut Stage, app: &mut App, name: &str| {
        stage.clouds(&app.scene().weather);
        stage.picture_of(app).save(&format!("{dir}/{name}.png"));
        println!("{name}");
    };
    let mut fly = |app: &mut App, input: &DeviceInput, seconds: f64, until: &dyn Fn(&App) -> bool| {
        for _ in 0..(seconds * 60.0) as u32 {
            if until(app) { return; }
            tick += 1;
            app.advance(f64::from(tick) / 60.0, input);
        }
    };
    // A finger goes to the words.
    let press = DeviceInput { pressed: button::A, touch: [0.0, 1.0 - 2.0 * 0.86], ..input };
    fly(&mut app, &input, 30.0, &|a| a.dogfight().phase == guns_app::dogfight::fight::Phase::Fight);
    app.nearly_dry();
    fly(&mut app, &input, 20.0, &|a| a.asks().is_some());
    fly(&mut app, &input, 1.0, &|_| false);
    keep(stage, &mut app, "home-asked");
    fly(&mut app, &press, 1.0 / 60.0, &|_| false);
    fly(&mut app, &input, 4.0, &|_| false);
    keep(stage, &mut app, "home-final");
    fly(&mut app, &input, 100.0, &|a| a.frame().player.agl < 45.0);
    keep(stage, &mut app, "home-over-the-end");
    fly(&mut app, &input, 100.0, &|a| a.frame().player.on_ground);
    fly(&mut app, &input, 6.0, &|_| false);
    keep(stage, &mut app, "home-rolling");
    fly(&mut app, &input, 60.0, &|a| a.asks().is_some());
    fly(&mut app, &input, 1.0, &|_| false);
    keep(stage, &mut app, "home-stopped");
    fly(&mut app, &press, 1.0 / 60.0, &|_| false);
    fly(&mut app, &input, 1.5, &|_| false);
    keep(stage, &mut app, "home-parked");
    let ([east, north], _) = base::OWN;
    if device == Device::Pad {
        for at in [[east - 17.0, north - 9.0], [east - 5.0, north - 3.6]] { walk(&mut fly, &mut app, at); }
        keep(stage, &mut app, "home-back-at-the-jet");
        for at in [[east - 17.0, north - 9.0], [east - 19.0, north - 2.4]] { walk(&mut fly, &mut app, at); }
    }
    fly(&mut app, &press, 1.0 / 60.0, &|_| false);
    input = DeviceInput { triggers: [0.0, 1.0], left: [0.0; 2], ..input };
    fly(&mut app, &input, 3.0, &|_| false);
    keep(stage, &mut app, "home-driving");
}

/// On foot to this place, the way the camera looks being ahead on the stick.
fn walk(fly: &mut impl FnMut(&mut App, &DeviceInput, f64, &dyn Fn(&App) -> bool), app: &mut App, [east, north]: [f64; 2]) {
    for _ in 0..60 * 20 {
        let to = v3(east, 0.0, north) - app.driving().unwrap().person().unwrap().pos.flat();
        if to.length() < 1.0 { break; }
        let turn = to.heading() - app.scene().camera.att.forward().heading();
        let input = DeviceInput { device: Device::Pad as u32, pads: 1, left: [sin(turn) as f32, cos(turn) as f32], ..Default::default() };
        fly(app, &input, 1.0 / 60.0, &|_| false);
    }
}
