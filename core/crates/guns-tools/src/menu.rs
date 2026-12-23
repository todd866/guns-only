//! `guns menu FOLDER [WIDTHxHEIGHT] [pad|keyboard|touch] [alaska]`: the page of things to fly, gone through by the names of its
//! lines, with a picture of every group and of one thing in each. Some of it has been flown before.

use crate::offscreen::Stage;
use guns_app::{App, Assets, Go, Told};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::Quality;
use guns_render::guns_world::maps;

struct Show {
    stage: Stage,
    app: App,
    time: f64,
    device: Device,
    size: (u32, u32),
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
        let all = self.app.told();
        if self.device == Device::Touch {
            let touch = Told::middle(&all, name, 1080.0 * self.size.0 as f32 / self.size.1 as f32);
            self.frames(1, DeviceInput { pressed: button::A, touch, ..Default::default() });
            return self.frames(6, DeviceInput::default());
        }
        let down = Told::down_to(&all, name);
        (0..down.abs()).for_each(|_| self.push(if down > 0 { key::DOWN } else { key::UP }, if down > 0 { button::DOWN } else { button::UP }));
        if choose {
            self.push(key::ENTER, button::A);
        }
    }
    fn keep(&mut self, path: &str) {
        self.stage.picture_under(&self.app.scene(), &self.app.overlay(self.size)).save(path);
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
    app.fly_to(if map.northern { Go::KnikArm } else { Go::About }, &DeviceInput::default());
    stage.clouds(&app.scene().weather);
    let mut s = Show { stage, app, time: 0.0, device, size };
    s.frames(30, DeviceInput::default());
    s.push(key::ESCAPE, button::MENU);
    if device == Device::Touch && s.app.told().is_empty() {
        s.frames(1, DeviceInput { pressed: button::A, ..Default::default() });
        s.frames(6, DeviceInput::default());
    }
    s.line("else", true);
    let mut n = 0;
    let mut keep = |s: &mut Show, name: &str| {
        n += 1;
        s.keep(&format!("{folder}/{n:02}-{name}.png"));
    };
    keep(&mut s, "open");
    for (group, line) in [("missions", "alaska-push"), ("fly about", "from"), ("for two", "alaska-back"), ("school", "canyon-school-loop"), ("helicopter", "alaska-heli-snow"), ("ground", "alaska-tow")] {
        let name = group.replace(' ', "-");
        s.line(group, false);
        keep(&mut s, &name);
        if device != Device::Touch {
            s.push(key::ENTER, button::A);
            s.line(line, group == "fly about");
            keep(&mut s, &format!("{name}-in"));
            s.push(key::ESCAPE, button::B);
        }
    }
}
