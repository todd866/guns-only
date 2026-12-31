use guns_app::{App, Land, Terrain};
use guns_app::dogfight::{fight::Phase, site};
use guns_core::{Device, DeviceInput, button, v3};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::Arc;

fn alaska() -> Terrain {
    let read = |name: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/world").join(name)).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
}

#[test]
fn roadside_sites() {
    let land = alaska();
    for i in 0..50 {
        let start = v3((i % 10) as f64 * 12000.0 - 54000.0, 3000.0, (i / 10) as f64 * 24000.0 - 48000.0);
        let site = site::nearest(&land, None, start).unwrap();
        assert!(!land.wet(site.field.x, site.field.z));
        let roads = &land.built().unwrap().roads;
        assert!(roads.away(site.way, [site.field.x,site.field.z]) < 45.0);
        assert!(site.along >= 200.0);
    }
}

#[test]
fn escape_and_drive() {
    let land = alaska();
    let mut app = App::new(Box::new(land.clone()), b"begun yes\nover alaska-knik", false);
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &input);
    app.fight_at(0);
    let mut frame = 0;
    while app.dogfight().phase == Phase::Merge && frame < 1800 {
        frame += 1;
        app.advance(frame as f64 / 60.0, &input);
    }
    app.last_hit();
    let mut landed = None;
    for _ in 0..4200 {
        frame += 1;
        app.advance(frame as f64 / 60.0, &input);
        if let Some(w) = app.driving() {
            landed.get_or_insert(frame);
            let person = w.person().unwrap();
            assert!((person.pos - w.car.pos).flat().length() > 2.0);
            if w.pickup_ready() { break; }
        }
    }
    assert!(frame - landed.unwrap() <= 900, "{:?}", app.driving().map(|w| (w.person().map(|p| p.pos), w.car.pos)));
    assert!(app.driving().unwrap().pickup_ready());
    let before = app.driving().unwrap().car.pos;
    let save = app.unsaved().unwrap();
    let mut restored = App::new(Box::new(land), save.as_bytes(), false);
    restored.start_drive_panes(1);
    assert!(restored.driving().unwrap().car.pos.y.is_finite());
    input.pressed = button::A;
    for i in 1..=240 {
        app.advance((frame + i) as f64 / 60.0, &input);
        input.pressed = 0;
        input.triggers[1] = 1.0;
    }
    assert!(!app.driving().unwrap().is_walking());
    assert!((app.driving().unwrap().car.pos - before).length() > 1.0);
    app.fight_at(0);
    assert_eq!(app.dogfight().phase, Phase::Merge);
    assert!(app.dogfight().out.is_none());
    assert_eq!(app.dogfight().beatings().0, 0.0);
}

/// A line held from the cloud to the snow: he still comes down in the open field, and the pickup is a short walk away.
#[test]
fn a_line_held_all_the_way_lands_near_the_road() {
    let land = alaska();
    for side in [-1.0, 1.0] {
        let mut app = App::new(Box::new(land.clone()), b"begun yes\nover alaska-knik", false);
        let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        app.advance(0.0, &input);
        app.fight_at(0);
        let mut frame = 0;
        while app.dogfight().phase == Phase::Merge && frame < 1800 {
            frame += 1;
            app.advance(frame as f64 / 60.0, &input);
        }
        app.last_hit();
        let until = frame + 3600;
        while app.driving().is_none() && frame < until {
            frame += 1;
            // He pulls when he is asked to, and steers once he hangs.
            input.pressed = if frame + 3540 == until { button::A } else { 0 };
            input.left = if app.dogfight().out.as_ref().is_some_and(|o| o.age > 5.0) { [side, 0.0] } else { [0.0; 2] };
            app.advance(frame as f64 / 60.0, &input);
        }
        let wheels = app.driving().expect("he has landed");
        let at = wheels.person().unwrap().pos;
        assert!(!land.wet(at.x, at.z));
        input.left = [0.0; 2];
        for _ in 0..900 {
            frame += 1;
            app.advance(frame as f64 / 60.0, &input);
        }
        let away = (app.driving().unwrap().car.pos - at).flat().length();
        println!("a line held {side}: {away:.0} m from the pickup");
        assert!(away < 60.0, "{away:.0} m to walk");
    }
}
