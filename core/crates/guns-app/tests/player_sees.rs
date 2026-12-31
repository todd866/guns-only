//! What the player sees while he plays, and not only that it runs: his head stays with the jet, what is written can be read, and
//! nobody in the air has a shadow at his boots. Each of these reached somebody's screen before there was a test.

use guns_app::dogfight::Phase;
use guns_app::{App, Craft, Go, Page, Terrain};
use guns_core::math::{asin, atan2};
use guns_core::units::to_deg;
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

fn country(name: &str) -> Terrain {
    let read = |end: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/world").join(format!("{name}.{end}"))).ok();
    let ground = Arc::new(Ground::read(&Pack::open(&read("gwp").unwrap()).unwrap()).unwrap());
    let towns = read("gwt").map(|b| Arc::new(Towns::read(&b).unwrap()));
    Terrain::new(ground, towns).with_roads(read("gwr").map(|b| Arc::new(Roads::read(&b).unwrap())))
}

fn alaska() -> Terrain {
    static LAND: OnceLock<Terrain> = OnceLock::new();
    LAND.get_or_init(|| country("alaska")).clone()
}

/// Rolls one way and the other, pulls and lets go, as somebody does who looks for the other jet.
fn hands(device: Device, t: f64) -> DeviceInput {
    let (roll, pull) = match t.rem_euclid(9.0) {
        x if x < 0.8 => (1.0, 0.0),
        x if x < 1.8 => (0.0, 0.0),
        x if x < 3.0 => (-1.0, 0.0),
        x if x < 3.6 => (0.0, 0.0),
        x if x < 5.0 => (0.0, 1.0),
        x if x < 5.8 => (1.0, 1.0),
        x if x < 7.0 => (0.0, 0.0),
        x if x < 7.5 => (-1.0, 0.0),
        _ => (0.0, 0.0),
    };
    let mut input = DeviceInput { device: device as u32, ..Default::default() };
    if device == Device::Pad {
        (input.pads, input.left) = (1, [roll, -pull]);
    } else {
        let mut held = 0;
        if roll > 0.0 { held |= key::RIGHT }
        if roll < 0.0 { held |= key::LEFT }
        if pull > 0.0 { held |= key::DOWN }
        input.keys = held;
    }
    input
}

/// Plays a fight for so long from the merge, and shows every picture to `look`.
fn fight(view: &str, device: Device, seconds: f64, mut look: impl FnMut(&App, f64)) {
    let mut app = App::new(Box::new(alaska()), format!("begun yes\nover alaska-knik\nview {view}\n").as_bytes(), false);
    app.set_shape((1920, 1080));
    app.advance(0.0, &hands(device, 8.0));
    app.fight_at(0);
    for frame in 1..(seconds * 60.0) as u32 {
        let t = f64::from(frame) / 60.0;
        app.advance(t, &hands(device, t));
        if !matches!(app.dogfight().phase, Phase::Merge | Phase::Fight) { break; }
        look(&app, t);
    }
}

/// Without a hand on the view or the padlock the nose stays where it is on the glass, whatever the other jet does.
#[test]
fn the_head_stays_with_the_jet() {
    for view in ["cockpit", "chase"] {
        let (mut most, mut quickest, mut last) = (0.0f64, 0.0f64, None::<(f64, f64)>);
        fight(view, Device::Keyboard, 45.0, |app, _| {
            let scene = app.scene();
            let jet = &scene.frame.player;
            // Where the nose is in the picture, degrees right and up of its middle.
            let nose = scene.camera.att.unrotate(jet.att.forward());
            let at = (to_deg(atan2(nose.x, nose.z)), to_deg(asin(nose.y)));
            most = most.max(at.0.abs());
            if let Some(was) = last { quickest = quickest.max((at.0 - was.0).abs() * 60.0); }
            last = Some(at);
        });
        println!("{view}: the nose goes {most:.1} degrees to a side, at most {quickest:.0} a second");
        let (far, fast) = if view == "cockpit" { (2.5, 25.0) } else { (12.0, 60.0) };
        assert!(most < far && quickest < fast, "{view}: the nose swings {most:.1} degrees, {quickest:.0} a second");
    }
}

/// Whatever is written is inside the picture, and nothing is written over anything else.
fn read(app: &App, at: &str, found: &mut BTreeMap<String, u32>) {
    for display in [(1920, 1080), (2940, 1842), (1366, 768)] {
        let o = app.overlay(display);
        let labels = o.labels();
        let kind = |t: &str| if t.trim().is_empty() { "a picture".into() } else { t.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>() };
        for (i, (text, a)) in labels.iter().enumerate() {
            if !text.trim().is_empty() && (a[0] < 0.0 || a[2] > o.width || a[1] < 0.0 || a[3] > 1080.0) {
                *found.entry(format!("{at}: {} is cut off", kind(text))).or_default() += 1;
            }
            for (other, b) in &labels[i + 1..] {
                let over = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
                let small = ((a[2] - a[0]) * (a[3] - a[1])).min((b[2] - b[0]) * (b[3] - b[1]));
                if over > 0.12 * small {
                    *found.entry(format!("{at}: {} over {}", kind(other), kind(text))).or_default() += 1;
                }
            }
        }
    }
}

#[test]
fn everything_written_can_be_read() {
    let mut found = BTreeMap::new();
    for (view, device) in [("cockpit", Device::Keyboard), ("cockpit", Device::Pad), ("chase", Device::Remote), ("chase", Device::Keyboard)] {
        let mut n = 0;
        fight(view, device, 45.0, |app, _| {
            n += 1;
            if n % 15 == 0 { read(app, &format!("{view} {device:?}"), &mut found); }
        });
    }
    for (what, times) in &found { println!("{times:5} {what}"); }
    assert!(found.is_empty(), "{} things cannot be read", found.len());
}

/// From the seat to the snow: whatever is far over the ground throws no shadow at its own feet.
#[test]
fn nobody_in_the_air_stands_on_a_shadow() {
    let land = alaska();
    let mut app = App::new(Box::new(land.clone()), b"begun yes\nover alaska-knik", false);
    let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &input);
    app.fight_at(0);
    let mut frame = 0;
    while app.dogfight().phase == Phase::Merge && frame < 1800 {
        frame += 1;
        app.advance(f64::from(frame) / 60.0, &input);
    }
    app.last_hit();
    let mut seen = 0;
    for n in 0..3000 {
        frame += 1;
        input.pressed = if n == 60 { button::A } else { 0 };
        app.advance(f64::from(frame) / 60.0, &input);
        let Some(out) = &app.dogfight().out else { break };
        for body in out.bodies() {
            let over = body.at.y - guns_app::Land::height(&land, body.at.x, body.at.z);
            if over > 3.0 {
                seen += 1;
                assert!(body.is_aloft(), "{:?} is {over:.0} m up and has a shadow at its feet", body.shape);
            }
        }
    }
    assert!(seen > 1000, "{seen} seen");
}

#[test]
fn the_forward_glass_and_air_data_fit_through_a_roll_and_pull() {
    use guns_core::{math::v3, units::{to_ft, to_kt}};
    for size in [(1920,1080), (1366,768), (844,390)] {
        let mut app = App::new(Box::new(alaska()), b"begun yes\nview cockpit\nfight-cockpit on\nflying stick\n", false);
        app.set_shape(size);
        app.advance(0.0, &hands(Device::Keyboard, 8.0));
        app.fight_at(0);
        for tick in 1..=270 {
            let time = f64::from(tick)/60.0;
            app.advance(time, &hands(Device::Keyboard, time-0.5));
            if ![20, 54, 270].contains(&tick) { continue; }
            let scene = app.scene();
            let jet = &scene.frame.player;
            let camera = scene.camera;
            let overlay = app.overlay(size);
            for (x,y,z) in [(-0.164,0.078,0.538), (0.164,0.078,0.538),
                            (-0.139,-0.155,0.604), (0.139,-0.155,0.604)] {
                let point = jet.pos + jet.att.rotate(v3(0.0,1.16,3.05) + v3(x,y,z));
                let ray = camera.att.unrotate(point-camera.eye);
                let half = guns_core::math::tan(camera.fov_y*0.5)*ray.z;
                assert!(ray.y.abs() < half && ray.x.abs() < half*f64::from(size.0)/f64::from(size.1),
                    "{size:?} at {time}: {ray:?}");
            }
            for value in [to_kt(jet.cas), (to_ft(jet.pos.y)/10.0).round()*10.0] {
                let digits = format!("{value:.0}");
                assert!(overlay.labels().iter().any(|(label,b)| label == &digits && b[0]>=0.0
                    && b[2]<=overlay.width && b[1]>=0.0 && b[3]<=1080.0), "{size:?} at {time}: {digits} {:?}", overlay.labels());
            }
        }
    }
}
/// Every other thing there is to do, for its first half minute with somebody's hands on it, and the pause over it.
#[test]
fn every_activity_can_be_read() {
    let lands = [country("world"), alaska()];
    let mut found = BTreeMap::new();
    for device in [Device::Pad, Device::Keyboard, Device::Remote] {
        for go in Go::all().filter(|go| *go != Go::Day) {
            let word = go.word().unwrap_or("?");
            let land = lands.iter().find(|l| guns_app::Land::map(*l) == go.map()).unwrap().clone();
            let mut app = App::new(Box::new(land), b"begun yes", false);
            app.set_shape((1920, 1080));
            app.advance(0.0, &hands(device, 8.0));
            app.fly_to(go, &hands(device, 8.0));
            for craft in [Craft::Heron, Craft::Swift, Craft::Cub] { app.arrives(craft, true); }
            for frame in 1..1500 {
                let t = f64::from(frame) / 60.0;
                app.advance(t, &hands(device, t));
                if frame % 60 == 0 { read(&app, &format!("{word} {device:?}"), &mut found); }
                if frame == 600 {
                    let o = app.overlay((1920, 1080));
                    assert!(!o.labels().iter().any(|(words, _)| words.contains("DRAW CALLS") || words.contains("PICTURES/S")), "{word}: it says how fast the machine is");
                }
            }
            let menu = DeviceInput { pressed: button::MENU, buttons: button::MENU, ..hands(device, 8.0) };
            app.advance(25.1, &menu);
            app.advance(25.2, &hands(device, 8.0));
            if app.page() == Page::Paused { read(&app, &format!("{word} paused {device:?}"), &mut found); }
        }
    }
    for (what, times) in &found { println!("{times:5} {what}"); }
    assert!(found.is_empty(), "{} things cannot be read", found.len());
}

#[test]
fn sight_digits_contrast_with_cloud_and_forest() {
    for view in ["cockpit", "chase"] {
        let saved = format!("begun yes\nview {view}\nfight-cockpit on\nflying stick\n");
        for (name, background, pitch) in [("cloud",0.95,-1.0),("forest",0.025,1.0)] {
            let mut app = App::new(Box::new(alaska()), saved.as_bytes(), false);
            let size = (1920,1080);
            app.set_shape(size);
            app.fight_at(0);
            let input = DeviceInput { device: Device::Pad as u32, left: [0.0,pitch], ..Default::default() };
            for tick in 0..180 {
                app.advance(f64::from(tick)/60., &input);
            }
            let camera = app.scene().camera;
            let elevation = camera.att.forward().y;
            assert!(elevation * f64::from(pitch) < 0.0, "{view} {name} elevation {elevation}");
            let overlay = app.overlay(size);
            assert_eq!(overlay.projected_lines().next().is_some(), view == "cockpit");
            let digits = overlay.labels().iter().filter(|(s,_)| s.len() >= 3 && s.bytes().all(|b| b.is_ascii_digit()));
            let mut count = 0;
            for (text, bounds) in digits {
                let ratio = overlay.digit_contrast(*bounds, background).expect("outlined sight digits");
                println!("{view} {name} {text} {ratio:.2}");
                assert!(ratio >= 3.0, "{view} {name} {text} {ratio:.2}");
                count += 1;
            }
            assert!(count >= 2, "{view} {name} {:?}",overlay.labels());
        }
    }
}
