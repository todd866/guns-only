//! `guns menu FOLDER [WIDTHxHEIGHT] [pad|keyboard|touch] [alaska]`: the pause page, the page of things to fly and the
//! settings, gone through by the names of their lines, with a picture of every group, of one thing in each, of the list
//! behind a line, of the settings and of the part of them for the flight. Some of it has been flown before.

use crate::offscreen::Stage;
use guns_app::{App, Assets, Go};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::Quality;
use guns_render::guns_world::maps;

struct Show {
    stage: Stage,
    app: App,
    time: f64,
    device: Device,
}

impl Show {
    fn frames(&mut self, n: u32, input: DeviceInput) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &DeviceInput { device: self.device as u32, pads: 1, ..input });
        }
    }
    fn push(&mut self, k: u32, b: u32) {
        let input = if self.device == Device::Keyboard { DeviceInput { keys: k, keys_pressed: k, ..Default::default() } } else { DeviceInput { buttons: b, pressed: b, ..Default::default() } };
        self.frames(1, input);
        self.frames(6, DeviceInput::default());
    }
    /// Go to a line, and choose it if so.
    fn line(&mut self, name: &str, choose: bool) {
        // A line may be on a page behind this one, in settings: the way is by the ring and the middle, or by a tap on each page.
        if self.device == Device::Touch {
            // A finger lights nothing first: a group is opened by a tap as well.
            if choose || ["fly", "learn", "two players"].contains(&name) {
                for touch in self.app.taps(name) {
                    self.frames(1, DeviceInput { pressed: button::A, touch, ..Default::default() });
                    self.frames(6, DeviceInput::default());
                }
            }
            return;
        }
        let way = self.app.way(name);
        for step in &way[..if choose { way.len() } else { way.len() - 1 }] {
            self.push(if step.is_choose() { key::ENTER } else { step.key() }, if step.is_choose() { button::A } else { step.button() });
        }
    }
    fn keep(&mut self, path: &str) {
        // As the apps draw it, in the season of the day that is flown.
        self.stage.picture_of(&mut self.app).save(path);
        println!("{path}");
    }
}

pub fn run(args: &[String]) {
    let folder = args.first().expect("a folder to write in");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let device = match args.get(2).map(String::as_str) {
        Some("pad") => Device::Pad,
        Some("touch") => Device::Touch,
        _ => Device::Keyboard,
    };
    let map = if args.get(3).is_some_and(|a| a == "alaska") { &maps::ALASKA } else { &maps::CANYON };
    let mut stage = Stage::open(size, Quality { scale: 0.6, ..Quality::TV });
    let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), map).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes\nview chase\nlandings 1\ntried alaska-low canyon-heli-clearing canyon-pair", false);
    crate::phone(&mut app, device, size);
    // As the apps open it, so that the pages are the ones a player gets.
    app.open_front();
    app.fly_to(if map.northern { Go::KnikArm } else { Go::About }, &DeviceInput::default());
    stage.clouds(&app.scene().weather);
    let mut s = Show { stage, app, time: 0.0, device };
    s.frames(30, DeviceInput::default());
    s.push(key::ESCAPE, button::MENU);
    if device == Device::Touch && s.app.told().is_empty() {
        s.frames(1, DeviceInput { pressed: button::A, ..Default::default() });
        s.frames(6, DeviceInput::default());
    }
    let mut n = 0;
    let mut keep = |s: &mut Show, name: &str| {
        n += 1;
        s.keep(&format!("{folder}/{n:02}-{name}.png"));
    };
    // The pause page: five lines.
    keep(&mut s, "pause");
    // Out of a page by whatever goes back: a key, the line at its top, or a tap beside it.
    let back = |s: &mut Show| {
        if device != Device::Touch {
            return s.push(key::ESCAPE, button::B);
        }
        if s.app.told().iter().any(|t| t.name == "back") {
            return s.line("back", true);
        }
        s.frames(1, DeviceInput { pressed: button::A, touch: guns_app::App::BESIDE, ..Default::default() });
        s.frames(6, DeviceInput::default());
    };
    // Into the settings: what is used, the part for the flight, and MORE.
    assert!(s.app.told().iter().any(|t| t.name == "comfort"), "the pause page: {:?}", s.app.told());
    s.line("comfort", true);
    keep(&mut s, "settings");
    // What stood on the pause page for this flight, behind IN THIS GAME.
    if s.app.told().iter().any(|t| t.name == "in this game") {
        s.line("in this game", true);
        keep(&mut s, "settings-in-this-game");
        back(&mut s);
        assert!(s.app.told().iter().any(|t| t.name == "more"), "back out of it: {:?}", s.app.told());
    }
    s.line("more", true);
    keep(&mut s, "settings-more");
    for _ in 0..4 {
        if !s.app.told().iter().any(|t| t.name == "resume") {
            back(&mut s);
        }
    }
    // The main menu, and the settings from there.
    s.line("end", true);
    keep(&mut s, "main-menu");
    s.line("settings", true);
    keep(&mut s, "main-menu-settings");
    back(&mut s);
    assert!(s.app.told().iter().any(|t| t.name == "dogfight"), "and there again: {:?}", s.app.told());
    s.line("else", true);
    for (group, line) in [("fly", "alaska-race"), ("learn", "canyon-school-loop"), ("two players", "alaska-back")] {
        let name = group.replace(' ', "-");
        s.line(group, false);
        keep(&mut s, &name);
        if device != Device::Touch {
            s.push(key::ENTER, button::A);
            s.line(line, false);
            keep(&mut s, &format!("{name}-in"));
            s.push(key::ESCAPE, button::B);
        }
    }
    // A shorter list behind a line of FLY, and the first thing in it.
    s.line("fly", false);
    if device != Device::Touch {
        s.push(key::ENTER, button::A);
    }
    s.line("free flight", true);
    keep(&mut s, "fly-free");
    back(&mut s);
    s.line("helicopter", true);
    keep(&mut s, "fly-helicopter");
    if device != Device::Touch {
        s.line("canyon-heli-clearing", false);
        keep(&mut s, "fly-helicopter-in");
    }
}
