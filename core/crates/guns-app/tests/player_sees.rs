//! What the player sees while he plays, and not only that it runs: his head stays with the jet, what is written can be read, and
//! nobody in the air has a shadow at his boots. Each of these reached somebody's screen before there was a test.

use guns_app::dogfight::Phase;
use guns_app::{App, Craft, Go, Page, Terrain};
use guns_core::math::{asin, atan2};
use guns_core::units::to_deg;
use guns_core::frame::StartStep;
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
fn read(app: &App, at: &str, found: &mut BTreeMap<String, u32>) { read_on(app, &[(1920, 1080), (2940, 1842), (1366, 768)], at, found) }

fn read_on(app: &App, displays: &[(u32, u32)], at: &str, found: &mut BTreeMap<String, u32>) {
    for &display in displays {
        inspect(&app.overlay(display), at, found);
    }
}

fn inspect(o: &guns_render::overlay::Overlay, at: &str, found: &mut BTreeMap<String, u32>) {
    let labels = o.labels();
    if o.projected_cards() > 0 { *found.entry(format!("{at}: a card shines on the glass")).or_default() += 1; }
    let kind = |t: &str| if t.trim().is_empty() { "a picture".into() } else { t.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>() };
    for (i, (text, a)) in labels.iter().enumerate() {
        if !text.trim().is_empty() && (a[0] < 0.0 || a[2] > o.width || a[1] < 0.0 || a[3] > 1080.0) {
            *found.entry(format!("{at}: {} is cut off", kind(text))).or_default() += 1;
        }
        for (other, b) in &labels[i + 1..] {
            // What is set on a card comes after the card, and lies on it from edge to edge. What sticks out is under it.
            if text.trim().is_empty() && a[0] <= b[0] && a[1] <= b[1] && a[2] >= b[2] && a[3] >= b[3] {
                continue;
            }
            let over = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
            let small = ((a[2] - a[0]) * (a[3] - a[1])).min((b[2] - b[0]) * (b[3] - b[1]));
            if over > 0.12 * small {
                *found.entry(format!("{at}: {} over {}", kind(other), kind(text))).or_default() += 1;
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

/// A call that names a speed is no use to somebody who cannot see how fast they go, whatever they have been taught so far.
#[test]
fn whoever_is_told_a_speed_to_lift_at_sees_their_own() {
    let call = guns_app::words::shown("ROTATE AT").into_owned();
    for view in ["cockpit", "chase"] {
        for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
            let size = if device == Device::Touch { (844, 390) } else { (1920, 1080) };
            let mut input = DeviceInput { device: device as u32, ..Default::default() };
            match device {
                Device::Keyboard => input.keys = key::W,
                Device::Pad => (input.pads, input.triggers) = (1, [0.0, 1.0]),
                _ => {}
            }
            let mut app = App::new(Box::new(country("world")), format!("begun yes\nview {view}\n").as_bytes(), false);
            app.set_shape(size);
            app.advance(0.0, &DeviceInput { device: device as u32, ..Default::default() });
            app.fly_to(Go::TakeOff, &DeviceInput { device: device as u32, ..Default::default() });
            let mut told = 0;
            for i in 1..30 * 60 {
                app.advance(f64::from(i) / 60.0, &input);
                if i % 30 != 0 { continue; }
                let seen = words_of(&app.overlay(size));
                if !seen.iter().any(|w| w.starts_with(&call)) { continue; }
                let speed = format!("{:.0}", guns_core::units::to_kt(app.scene().frame.player.cas));
                assert!(seen.contains(&speed), "{view} {device:?}: told when to lift, and not that it goes {speed}: {seen:?}");
                told += 1;
            }
            assert!(told > 2 || matches!(device, Device::Remote | Device::Touch), "{view} {device:?}: told {told} times");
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
            for craft in Craft::LATER { app.arrives(craft, true); }
            for frame in 1..1500 {
                let t = f64::from(frame) / 60.0;
                app.advance(t, &hands(device, t));
                if frame % 60 == 0 { read(&app, &format!("{word} {device:?}"), &mut found); }
                if frame == 600 {
                    let o = app.overlay((1920, 1080));
                    assert!(!o.labels().iter().any(|(words, _)| words.contains(guns_app::words::shown("DRAW CALLS").as_ref()) || words.contains(guns_app::words::shown("PICTURES/S").as_ref())), "{word}: it says how fast the machine is");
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

/// Whoever has played before is not told how to move, look, go or stop, in anything there is to do, until they ask for it or the
/// flight is a lesson. A button may still stand beside what it does here and now: a door, a hook, a sign to the crew.
#[test]
fn whoever_knows_the_controls_is_not_told_them() {
    let lands = [country("world"), alaska()];
    let known = format!("begun yes\nsat jet trainer helicopter pilot hoist lead two back ramp wheels wing\ndrive-lessons 127 127\nknows {0} {0} {0} {0}\n", u32::MAX);
    let moves = ["L STICK", "R STICK", "STICK", "RING", "WASD", "W A S D", "W", "S", "A D", "ARROWS", "RT", "LT", "SELECT: CONTROLS",
        "TAB: CONTROLS", "BACK: MENU", "HOLD TO FOLLOW ARROW"].map(guns_app::words::shown);
    let mut found = BTreeMap::<String, u32>::new();
    for device in [Device::Pad, Device::Keyboard, Device::Remote] {
        for go in Go::all().filter(|go| *go != Go::Day) {
            let word = go.word().unwrap_or("?");
            if word.contains("-school-") || matches!(go, Go::First | Go::Still) { continue; }
            let land = lands.iter().find(|l| guns_app::Land::map(*l) == go.map()).unwrap().clone();
            let mut app = App::new(Box::new(land), known.as_bytes(), false);
            app.set_shape((1920, 1080));
            app.advance(0.0, &hands(device, 8.0));
            app.fly_to(go, &hands(device, 8.0));
            for craft in Craft::LATER { app.arrives(craft, true); }
            for frame in 1..1500 {
                let t = f64::from(frame) / 60.0;
                // A foot on the pedal: whoever pushes at everything else is told where it is.
                let mut input = hands(device, t);
                if device == Device::Pad { input.triggers[1] = 0.7 }
                app.advance(t, &input);
                if frame % 60 != 0 || app.page() != Page::Flying { continue; }
                let o = app.overlay((1920, 1080));
                for (n, (text, _)) in o.labels().iter().enumerate().filter(|(_, (text, _))| moves.iter().any(|m| m == text)) {
                    let what = o.labels().get(n + 1).map_or("", |(t, _)| t.as_str());
                    *found.entry(format!("{word} {device:?}: {text} {what}")).or_default() += 1;
                }
            }
        }
    }
    for (what, times) in &found { println!("{times:5} {what}"); }
    assert!(found.is_empty(), "{} controls are said to somebody who knows them", found.len());
}

/// From the cold jet to the runway behind somebody else: whatever is written on the way can be read.
#[test]
fn the_way_to_the_runway_can_be_read() {
    let thumb = DeviceInput { device: Device::Remote as u32, ..Default::default() };
    let mut app = App::new(Box::new(country("world")), b"begun yes", false);
    app.set_shape((1920, 1080));
    app.advance(0.0, &thumb);
    app.start(guns_app::flight::Begin::Ramp);
    let (mut found, mut behind) = (BTreeMap::new(), 0);
    for i in 0..240 * 60 {
        let (step, rolls) = (app.frame().start.step, app.frame().taxi.on);
        let wakes = matches!(step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && i % 90 == 89;
        let goes = rolls && step == StartStep::Running && i % 300 == 0;
        let click = if wakes || goes { button::CLICK } else { 0 };
        app.advance(f64::from(i + 1) / 60.0, &DeviceInput { pressed: click, buttons: click, ..thumb });
        if i % 30 != 0 { continue; }
        read(&app, "the way to the runway", &mut found);
        behind += u32::from(app.overlay((1920, 1080)).labels().iter().any(|(words, _)| words.contains("to him")));
        if behind > 40 { break; }
    }
    assert!(behind > 10, "nobody was ahead: {behind}");
    assert!(found.is_empty(), "{found:?}");
}

/// A touch screen has no key caps. Check the finished words, including prompts inside longer lines.
fn hardware_hint(text: &str) -> bool {
    let upper = text.to_uppercase();
    upper.contains(['Ⓐ','Ⓑ','Ⓧ','Ⓨ']) ||
        upper.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| matches!(word,
            "RT" | "LT" | "RB" | "LB" | "L3" | "R3" | "WASD" | "ESC" | "ENTER" | "SHIFT" | "TAB" | "SPACEBAR")) ||
        matches!(upper.trim(), "A" | "B" | "X" | "Y" | "SPACE" | "ARROWS" | "W A S D" | "STICK") ||
        ["LEFT STICK", "RIGHT STICK", "D-PAD", "PRESS A", "PRESS B", "PRESS X", "PRESS Y", "HOLD X", "HOLD Y",
         "TRIGGER", "KEYBOARD", "GAMEPAD", "PRESS SPACE", "ARROW KEYS"].iter().any(|key| upper.contains(key))
}

/// The page begins before every aircraft has come over the line, and says so on the way.
#[test]
fn what_is_still_on_its_way_can_be_read_on_a_phone() {
    let lands = [country("world"), alaska()];
    let (mut found, mut said) = (BTreeMap::new(), 0);
    for (shape, edges) in [((390, 844), [0.0, 47.0, 0.0, 34.0]), ((844, 390), [47.0, 0.0, 47.0, 21.0])] {
        for go in Go::all().filter(|go| Craft::LATER.contains(&go.craft())) {
            let word = go.word().unwrap_or("?");
            let land = lands.iter().find(|l| guns_app::Land::map(*l) == go.map()).unwrap().clone();
            let mut app = App::new(Box::new(land), b"begun yes", false);
            app.set_glass(Some(guns_app::Glass { tall: shape.1 as f32, edges }));
            app.set_shape(shape);
            let still = DeviceInput { device: Device::Touch as u32, ..Default::default() };
            app.advance(0.0, &still);
            app.fly_to(go, &still);
            for frame in 1..900 {
                app.advance(f64::from(frame) / 60.0, &still);
                if frame % 30 != 0 { continue; }
                let overlay = app.overlay(shape);
                said += u32::from(overlay.labels().iter().any(|(words, _)| words.to_uppercase().contains("ON ITS WAY")));
                inspect(&overlay, &format!("{word} {}", if shape.0 < shape.1 { "upright" } else { "lying" }), &mut found);
            }
        }
    }
    assert!(said > 100, "said {said} times");
    for (what, times) in &found { println!("{times:5} {what}"); }
    assert!(found.is_empty(), "{} things cannot be read", found.len());
}

/// Every activity on glass in both orientations.
#[test]
fn every_activity_can_be_read_on_a_phone() {
    let lands = [country("world"), alaska()];
    let mut found = BTreeMap::new();
    for (shape, edges) in [((390, 844), [0.0, 47.0, 0.0, 34.0]), ((844, 390), [47.0, 0.0, 47.0, 21.0])] {
        for go in Go::all().filter(|go| *go != Go::Day) {
            let word = go.word().unwrap_or("?");
            let land = lands.iter().find(|l| guns_app::Land::map(*l) == go.map()).unwrap().clone();
            let mut app = App::new(Box::new(land), b"begun yes", false);
            app.set_glass(Some(guns_app::Glass { tall: shape.1 as f32, edges }));
            app.set_shape(shape);
            let still = DeviceInput { device: Device::Touch as u32, ..Default::default() };
            app.advance(0.0, &still);
            app.fly_to(go, &still);
            for craft in Craft::LATER { app.arrives(craft, true); }
            for frame in 1..1800 {
                app.advance(f64::from(frame) / 60.0, &still);
                if frame % 30 != 0 { continue; }
                let at = format!("{word} {}", if shape.0 < shape.1 { "upright" } else { "lying" });
                let overlay = app.overlay(shape);
                inspect(&overlay, &at, &mut found);
                for (text, _) in overlay.labels() {
                    if hardware_hint(text) {
                        *found.entry(format!("{at}: hardware prompt {text}")).or_default() += 1;
                    }
                }
            }
        }
    }
    for (what, times) in &found { println!("{times:5} {what}"); }
    assert!(found.is_empty(), "{} things cannot be read", found.len());
}

/// On a phone the word MENU is a button, wherever it stands: a thumb on it opens the menu.
#[test]
fn a_thumb_on_the_word_menu_opens_it() {
    let lands = [country("world"), alaska()];
    let (mut dead, mut tried) = (Vec::new(), 0);
    for (shape, edges) in [((390, 844), [0.0, 47.0, 0.0, 34.0]), ((390, 844), [0.0; 4]), ((844, 390), [47.0, 0.0, 47.0, 21.0]), ((844, 390), [0.0; 4])] {
        for go in Go::all().filter(|go| *go != Go::Day) {
            let land = lands.iter().find(|l| guns_app::Land::map(*l) == go.map()).unwrap().clone();
            let mut app = App::new(Box::new(land), b"begun yes", false);
            app.set_glass(Some(guns_app::Glass { tall: shape.1 as f32, edges }));
            app.set_shape(shape);
            let still = DeviceInput { device: Device::Touch as u32, ..Default::default() };
            app.advance(0.0, &still);
            app.fly_to(go, &still);
            for craft in Craft::LATER { app.arrives(craft, true); }
            for frame in 1..240 { app.advance(f64::from(frame) / 60.0, &still); }
            if app.page() != Page::Flying { continue; }
            let o = app.overlay(shape);
            let Some((_, at)) = o.labels().iter().find(|(words, _)| words.eq_ignore_ascii_case("menu")) else { continue };
            tried += 1;
            let touch = [(at[0] + at[2]) / o.width - 1.0, 1.0 - (at[1] + at[3]) / 1080.0];
            app.advance(4.0, &DeviceInput { pressed: button::A, buttons: button::A, touch, ..still });
            app.advance(4.1, &still);
            if app.page() == Page::Flying { dead.push(format!("{} {shape:?} {edges:?}", go.word().unwrap_or("?"))); }
        }
    }
    assert!(tried > 20, "only {tried} pages have the word");
    assert!(dead.is_empty(), "{} of {tried} do nothing:\n{}", dead.len(), dead.join("\n"));
}

/// Words stand in the middle of their row, everywhere: on every page that is paused, on a television, in a small window and on a
/// phone held either way, a line set in a box no taller than a row has the middle of its letters within one unit of the row's.
#[test]
fn words_stand_in_the_middle_of_their_row_on_every_paused_page() {
    let lands = [country("world"), alaska()];
    let (mut off, mut pages): (BTreeMap<String, u32>, (usize, usize)) = (BTreeMap::new(), (0, 0));
    let seats = [
        (Device::Pad, (1920, 1080), None),
        (Device::Pad, (1280, 720), None),
        (Device::Touch, (390, 844), Some(([0.0, 47.0, 0.0, 34.0], 844.0))),
        (Device::Touch, (844, 390), Some(([47.0, 0.0, 47.0, 21.0], 390.0))),
    ];
    for (device, shape, phone) in seats {
        for go in Go::all().filter(|go| *go != Go::Day) {
            let land = lands.iter().find(|l| guns_app::Land::map(*l) == go.map()).unwrap().clone();
            let mut app = App::new(Box::new(land), b"begun yes", false);
            if let Some((edges, tall)) = phone {
                app.set_glass(Some(guns_app::Glass { tall, edges }));
            }
            app.set_shape(shape);
            app.advance(0.0, &hands(device, 8.0));
            app.fly_to(go, &hands(device, 8.0));
            for frame in 1..90 {
                app.advance(f64::from(frame) / 60.0, &hands(device, 8.0));
            }
            // A pad and keys press their button; a thumb taps the glass for the menu.
            let menu = if device == Device::Touch {
                DeviceInput { device: device as u32, pressed: button::A, touch: [0.9, 0.9], ..Default::default() }
            } else {
                DeviceInput { pressed: button::MENU, buttons: button::MENU, ..hands(device, 8.0) }
            };
            app.advance(1.6, &menu);
            app.advance(1.7, &hands(device, 8.0));
            if app.page() != Page::Paused {
                if device != Device::Touch {
                    *off.entry(format!("{go:?} {device:?} {shape:?}: the menu did not open: {:?} -> {:?}", app.page(), app.bound_for())).or_default() += 1;
                }
                continue;
            }
            pages.0 += 1;
            let o = app.overlay(shape);
            for (text, at) in o.labels() {
                let by = guns_app::sheet::off_middle(&o, at);
                pages.1 += usize::from(guns_app::sheet::in_row(&o, at));
                if !text.trim().is_empty() && by > 1.0 {
                    *off.entry(format!("{go:?} {device:?} {shape:?}: \"{text}\" stands {by:.1} from the middle of its row")).or_default() += 1;
                }
            }
        }
    }
    assert!(pages.0 >= 4 * 40, "{:?} pages were paused", pages.0);
    assert!(pages.1 >= 4 * 120, "only {:?} lines stand in a row", pages.1);
    assert!(off.is_empty(), "{} lines do not stand in the middle of their row:\n{}", off.len(), off.keys().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// The tower speaks to one flight. Whatever is begun while its words stand there, they do not stand over that as well.
#[test]
fn the_tower_does_not_speak_to_the_next_flight() {
    let land = country("world");
    let map = guns_app::Land::map(&land);
    let mut app = App::new(Box::new(land.clone()), b"begun yes", false);
    app.set_shape((1920, 1080));
    for craft in Craft::LATER { app.arrives(craft, true); }
    let still = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    let mut t = 0.0;
    for go in Go::all().filter(|go| go.map() == map && *go != Go::Day) {
        app.learn_to_land();
        let begun = t;
        while app.on_the_radio().0.is_none() {
            t += 1.0 / 60.0;
            app.advance(t, &still);
            assert!(t < begun + 60.0, "nobody spoke before {go:?}");
        }
        app.fly_to(go, &still);
        t += 1.0 / 60.0;
        app.advance(t, &still);
        assert!(app.on_the_radio().0.is_none(), "{go:?}: {:?}", app.on_the_radio().0);
    }
}

/// What somebody new to Free Drive is shown on the way: the two caps in the corner, GO when they sit there, the strip
/// of cars and BACK ON THE ROAD. All of it can be read, nothing of it is cut off or over anything else that is written, and none of
/// it is over the car. The telephone's sizes, a laptop's and a phone's, on keys, a pad, the remote and a thumb.
#[test]
fn the_first_drive_can_be_read() {
    use guns_app::wheels::{Wheels, cars};
    use guns_core::Held;
    let phone = guns_app::Glass { tall: 393.0, edges: [47.0, 0.0, 47.0, 21.0] };
    let land = alaska();
    let mut found = BTreeMap::new();
    for (device, size, glass) in [
        (Device::Keyboard, (1920, 1080), false), (Device::Pad, (1920, 1080), false), (Device::Remote, (1920, 1080), false),
        (Device::Pad, (2940, 1842), false), (Device::Keyboard, (1366, 768), false), (Device::Touch, (844, 390), true),
    ] {
        let at = format!("{device:?} {size:?}");
        let wide = 1080.0 * size.0 as f32 / size.1 as f32;
        let mut app = App::new(Box::new(land.clone()), b"begun yes\nover alaska-drive\n", false);
        app.set_shape(size);
        if glass {
            app.set_glass(Some(phone));
        }
        let input = DeviceInput { device: device as u32, pads: 2, touching: u32::from(device == Device::Remote) * guns_app::remote::TURNED, ..Default::default() };
        let mut time = 0.0;
        // What the hand holds to go, and the one press that is the car.
        let go = |input: &DeviceInput| {
            let mut go = *input;
            match device {
                Device::Keyboard => go.keys = key::UP,
                Device::Pad => go.triggers = [0.0, 0.8],
                Device::Remote => go.pressed = button::CLICK,
                _ => go.triggers = [0.0, 0.8],
            }
            go
        };
        let frames = |app: &mut App, time: &mut f64, held: DeviceInput, n: usize, look: &mut dyn FnMut(&App)| {
            for _ in 0..n {
                *time += 1.0 / 60.0;
                app.advance_all(*time, &[Held { id: 1, model: 1, input: held }]);
                look(app);
            }
        };
        // The first picture has the two caps in the corner and no lesson. After three seconds of nothing it says GO.
        frames(&mut app, &mut time, input, 8, &mut |_| {});
        assert!(!words_of(&app.overlay(size)).contains(&guns_app::words::shown("GO").to_string()), "{at}: a lesson on the first picture");
        frames(&mut app, &mut time, input, 200, &mut |_| {});
        let o = app.overlay(size);
        read_labels(&o, &at, &mut found);
        // With the remote the car goes by itself, and there is nothing to say.
        for &word in if device == Device::Remote { &["CAR", "MAP"][..] } else { &["GO", "CAR", "MAP"] } {
            assert!(o.labels().iter().any(|(t, _)| t.as_str() == guns_app::words::shown(word).as_ref() || t.as_str() == word), "{at}: {word} is not shown: {:?}", words_of(&o));
        }
        assert_eq!(o.labels().iter().filter(|(t, _)| t == &guns_app::words::shown("CAR")).count(), 1, "{at}: CAR is said twice");
        frames(&mut app, &mut time, go(&input), 240, &mut |_| {});
        // The car: one press, and the strip of cars names the one in hand and what it is good at.
        let mut press = input;
        match device {
            Device::Keyboard => press.keys_pressed = key::X,
            Device::Pad => press.pressed = button::Y,
            Device::Remote => press.pressed = button::LEFT,
            _ => press = thumb(app.driving().unwrap().car_cap(), wide),
        }
        let next = cars::step(app.driving().unwrap().which, cars::Way::On);
        // A press is new for one picture.
        frames(&mut app, &mut time, press, 1, &mut |_| {});
        frames(&mut app, &mut time, input, 14, &mut |_| {});
        assert_eq!(app.driving().unwrap().which, next, "{at}: the press did not change the car");
        let o = app.overlay(size);
        read_labels(&o, &at, &mut found);
        assert!([cars::name(next), cars::good(next)].iter().all(|w| words_of(&o).iter().any(|o| o.as_str() == guns_app::words::shown(w).as_ref())), "{at}: the strip does not name the car: {:?}", words_of(&o));
        // BACK ON THE ROAD: on its roof for three seconds.
        let mut w = Wheels::free_drive(&land, None);
        w.car.att = guns_core::Quat::from_heading_pitch_bank(w.car.att.forward().heading(), 0.0, std::f64::consts::PI);
        w.car.pos.y += 1.0;
        app.drive(w);
        let (mut shot, mut seen) = (false, false);
        frames(&mut app, &mut time, go(&input), 660, &mut |app: &App| {
            if app.driving().unwrap().stuck.line() {
                seen = true;
                if !shot {
                    shot = true;
                    let o = app.overlay(size);
                    read_labels(&o, &at, &mut found);
                    assert!(words_of(&o).contains(&guns_app::words::shown("BACK ON THE ROAD").to_string()), "{at}: BACK ON THE ROAD is not written");
                }
            }
        });
        assert!(seen, "{at}: never stuck on its roof");
    }
    for (what, times) in &found {
        println!("{times:5} {what}");
    }
    assert!(found.is_empty(), "{} things cannot be read", found.len());
}

fn words_of(o: &guns_render::overlay::Overlay) -> Vec<String> {
    o.labels().iter().map(|(t, _)| t.clone()).filter(|t| !t.trim().is_empty()).collect()
}

/// A thumb coming down in the middle of a box of the picture, 1080 high.
fn thumb(box_: [f32; 4], wide: f32) -> DeviceInput {
    let [x, y] = [0.5 * (box_[0] + box_[2]), 0.5 * (box_[1] + box_[3])];
    DeviceInput { device: Device::Touch as u32, pads: 2, pressed: button::A, touch: [2.0 * x / wide - 1.0, 1.0 - 2.0 * y / 1080.0], ..Default::default() }
}

/// Everything new on the first drive that is written: inside the picture, large enough for a couch, and over nothing else.
fn read_labels(o: &guns_render::overlay::Overlay, at: &str, found: &mut BTreeMap<String, u32>) {
    let new = ["GO", "BRAKE", "STEER", "CAR", "MAP", "VIEW", "HORN", "BACK ON THE ROAD", "PICKUP", "BUGGY", "KART", "V8", "JADE", "RALLY", "FLUX", "ARC", "TOURER", "RC CAR", "TUG", "FAST", "SNOW", "DIRT", "SMALL"];
    for (n, (text, a)) in o.labels().iter().enumerate() {
        // Each is looked for as it is shown: in sentence case, with its names kept.
        if !new.iter().any(|w| text.as_str() == guns_app::words::shown(w).as_ref()) {
            continue;
        }
        if a[0] < 0.0 || a[2] > o.width || a[1] < 0.0 || a[3] > 1080.0 {
            *found.entry(format!("{at}: {text} is cut off")).or_default() += 1;
        }
        // Twenty-four of these units on a television: a child across the room.
        if a[3] - a[1] < 17.5 {
            *found.entry(format!("{at}: {text} is too small")).or_default() += 1;
        }
        for (_, (other, b)) in o.labels().iter().enumerate().filter(|(m, _)| *m != n) {
            let over = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
            let small = ((a[2] - a[0]) * (a[3] - a[1])).min((b[2] - b[0]) * (b[3] - b[1]));
            if over > 0.12 * small {
                *found.entry(format!("{at}: {text} over {other}")).or_default() += 1;
            }
        }
    }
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

/// A rally stage in Free Drive shows the rally's own plate at the top: the clock and the bends that are coming while the
/// clock runs, and the time with BEST for four seconds at the finish, and then nothing. Whatever is written can be read.
#[test]
fn a_stage_plate_can_be_read_and_goes_after_the_finish() {
    use guns_app::wheels::guest::Guest;
    use guns_app::wheels::{Wheels, Which};
    fn clock(text: &str) -> bool {
        let Some((minutes, rest)) = text.split_once(':') else { return false };
        minutes.len() == 1 && minutes.bytes().all(|b| b.is_ascii_digit()) && rest.len() == 4 && rest.ends_with(|c: char| c.is_ascii_digit())
    }
    let land = alaska();
    let mut w = Wheels::free_drive(&land, None);
    while w.which != Which::Rally {
        w.change(&land);
    }
    let line = w.stage_road("indian-valley").expect("the stage is laid").course.line.clone();
    let (at, heading) = line.at(0.0);
    w.stand(at, heading, &land);
    w.car.vel = w.car.att.forward() * 6.0;
    // Past the finish too: whoever races drives on through it.
    let [ex, ez] = line.points[line.points.len() - 1];
    let [bx, bz] = line.points[line.points.len() - 2];
    let places = line.points.iter().step_by(2).copied().chain((1..=12u32).map(|k| [ex + (ex - bx) * f64::from(k), ez + (ez - bz) * f64::from(k)])).collect();
    let mut app = App::new(Box::new(land), b"begun yes\nover alaska-drive\n", false);
    app.set_shape((1920, 1080));
    app.advance(0.0, &hands(Device::Pad, 8.0));
    app.fly_to(Go::Drive, &hands(Device::Pad, 8.0));
    app.drive(w);
    let mut guest = Guest::new(Device::Pad, places, 19.0);
    let (mut found, mut seen, mut best_at, mut gone) = (BTreeMap::new(), 0usize, None, None);
    for frame in 1..60 * 150usize {
        let t = frame as f64 / 60.0;
        app.advance(t, &guest.input(app.driving().unwrap()));
        let on = app.driving().unwrap().stage(0);
        let overlay = app.overlay((1920, 1080));
        let labels = overlay.labels();
        let top = labels.iter().filter(|(text, a)| a[3] < 400.0 && (clock(text) || text.as_str() == guns_app::words::shown("BEST"))).collect::<Vec<_>>();
        match (on, best_at) {
            (Some(on), None) if on.result.is_none() => {
                assert!(!top.is_empty(), "{t:.1} s into the stage and no clock at the top: {:?}", labels.iter().map(|l| l.0.clone()).collect::<Vec<_>>());
                let foot = top.iter().map(|l| l.1[3]).fold(0.0_f32, f32::max);
                assert!(foot > 60.0 && foot < 330.0, "{t:.1} s: the plate's foot is at {foot}");
                seen += 1;
                if frame % 15 == 0 { read(&app, "rally stage", &mut found); }
            }
            (Some(_), None) => {
                assert!(top.iter().any(|(text, _)| text.as_str() == guns_app::words::shown("BEST")), "no BEST at the finish: {top:?}");
                best_at = Some(frame);
            }
            (Some(_), Some(_)) => {}
            (None, Some(at)) => {
                assert!(top.is_empty(), "{:.1} s after the finish and the plate is still there: {top:?}", t);
                gone = Some(frame - at);
                break;
            }
            (None, None) => {}
        }
    }
    for (what, times) in &found { println!("{times:5} {what}"); }
    assert!(found.is_empty(), "{} things cannot be read", found.len());
    assert!(best_at.is_some(), "the stage was not finished");
    assert!(seen > 300, "the clock was up for {seen} pictures");
    let gone = gone.expect("the plate never went");
    assert!((60 * 4..=60 * 5).contains(&gone), "the time stood for {:.1} s after the finish", gone as f64 / 60.0);
}
