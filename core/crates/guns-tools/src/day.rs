//! `guns day FOLDER [WIDTHxHEIGHT] [pad|keyboard|remote|touch]` goes through the first day of the sample by script, from door to door
//! with most of the flight left out, and keeps a picture at each thing that is done.
//! `guns front FOLDER [WIDTHxHEIGHT] [DEVICE]` keeps a picture of where the game opens: on Monday morning, by the jet, when Monday is
//! flown, on Wednesday, and when the drone has been round.

use crate::offscreen::Stage;
use guns_app::foot::guest::Guest;
use guns_app::App;
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;
use std::path::Path;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

struct Show {
    stage: Stage,
    app: App,
    device: Device,
    size: (u32, u32),
    folder: String,
    time: f64,
    kept: u32,
}

impl Show {
    fn go(&mut self, input: DeviceInput) {
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &input);
        self.stage.cut(&mut self.app);
    }
    /// Each of these, by a controller whatever else there is, and a moment after it.
    fn push(&mut self, buttons: &[u32]) {
        for b in buttons {
            let none = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
            self.go(if *b == 0 { none } else { DeviceInput { device: Device::Pad as u32, buttons: *b, pressed: *b, ..none } });
            (0..20).for_each(|_| self.go(none));
        }
    }
    fn keep(&mut self, name: &str) {
        self.kept += 1;
        self.stage.show_life(&mut self.app);
        self.stage.draw(&self.app.scene());
        let path = format!("{}/{:02}-{name}.png", self.folder, self.kept);
        self.stage.picture_under(&self.app.scene(), &self.app.overlay(self.size)).save(&path);
        println!("{path}");
    }
}

pub fn run(args: &[String]) {
    let folder = args.first().expect("a folder to write in").clone();
    std::fs::create_dir_all(&folder).expect("a folder");
    let size = crate::size(args.get(1));
    let device = match args.get(2).map(String::as_str) {
        Some("keyboard") => Device::Keyboard,
        Some("remote") => Device::Remote,
        Some("touch") => Device::Touch,
        _ => Device::Pad,
    };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let saved = b"begun yes\nview chase\nover alaska-knik";
    let ground = stage.load_all(&guns_app::Assets::read_for(Path::new(ASSETS), saved).expect("the game's files")).expect("files that load");
    let mut app = App::new(Box::new(ground.clone()), saved, false);
    app.set_shape(size);
    crate::phone(&mut app, device, size);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    let mut s = Show { stage, app, device, size, folder, time: 0.0, kept: 0 };
    let mut guest = Guest::new(Device::Pad);
    s.push(&[0, button::MENU]);
    s.keep("menu");
    s.push(&[button::DOWN, button::A]);
    s.keep("home");
    let (mut was, mut read) = (String::new(), 0);
    for _ in 0..60 * 1_200 {
        let Some(f) = s.app.on_foot() else { break };
        let (goal, near) = (f.goal().name.clone(), f.left() < if f.drives { 60.0 } else { 12.0 });
        let input = guest.input(f, &ground, None);
        if near && was != goal {
            s.keep(&format!("near-{goal}"));
            was = goal;
        }
        s.go(input);
        if s.app.told().iter().any(|t| t.name == "search") {
            read += 1;
            s.keep("mail");
            match read {
                1 => s.push(&[button::B]),
                // The chore, and away; and after a little of the flight, on with the day.
                2 => {
                    s.push(&[button::A, 0, 0, 0]);
                    s.keep("flight");
                    s.push(&[button::MENU]);
                    s.keep("menu-in-flight");
                    s.push(&[button::DOWN, button::A]);
                }
                _ => break,
            }
            s.keep("on");
        }
    }
    s.keep("end");
}

pub fn front(args: &[String]) {
    let folder = args.first().expect("a folder to write in").clone();
    std::fs::create_dir_all(&folder).expect("a folder");
    let size = crate::size(args.get(1));
    let device = match args.get(2).map(String::as_str) {
        Some("remote") => Device::Remote,
        Some("touch") => Device::Touch,
        _ => Device::Pad,
    };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let ground = stage.load_all(&guns_app::Assets::read_for(Path::new(ASSETS), b"over alaska-day").expect("the game's files")).expect("files that load");
    for (name, saved) in [("monday", ""), ("by-the-jet", "sample 1 step 3\n"), ("flown", "sample 1 step 3\nsample-did 1 flew:1\n"), ("wednesday", "sample 3 step 1\n"), ("raced", "sample 5\n")] {
        let mut app = App::new(Box::new(ground.clone()), format!("begun yes\nview chase\nover alaska-day\n{saved}").as_bytes(), false);
        app.set_shape(size);
        crate::phone(&mut app, device, size);
        app.open_front();
        app.bring_to_life(stage.land());
        stage.clouds(&app.scene().weather);
        let mut s = Show { stage, app, device, size, folder: folder.clone(), time: 0.0, kept: 0 };
        s.push(&[0, 0, 0]);
        if name == "raced" {
            s.push(&[button::A]);
            let mut guest = guns_app::quad::guest::Guest::new(Device::Pad);
            while let Some(d) = s.app.drone().filter(|_| s.app.page() == guns_app::Page::Flying) {
                let input = guest.input(d);
                s.go(input);
            }
            s.push(&[0]);
        }
        s.keep(name);
        stage = s.stage;
    }
}
