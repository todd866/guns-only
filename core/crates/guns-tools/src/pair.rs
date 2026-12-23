//! `guns pair DIRECTORY [WIDTHxHEIGHT] [detail] [01,05,...|all] [remote|keys]`: the rejoin for two on one display, with a scripted person on
//! each of two controllers, or the second on a remote or the keyboard, and a picture at each part of it. Then they change about, and one of them loses a controller.

use crate::land::assets;
use crate::offscreen::Stage;
use guns_app::mission::rejoin::Part;
use guns_app::pair::Pair;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Go, Page};
use guns_core::{Device, DeviceInput, Held, button};
use guns_render::Quality;

struct Show<'a> {
    stage: Stage,
    app: App,
    time: f64,
    people: [Player; 2],
    connected: [bool; 2],
    pressing: [u32; 2],
    dir: &'a str,
    only: Option<&'a String>,
    second: Device,
}

impl Show<'_> {
    fn frames(&mut self, n: u32, keep: Option<&str>) {
        let keep = keep.filter(|name| self.only.is_none_or(|o| o.split(',').any(|k| name.starts_with(k))));
        for i in 0..n {
            self.time += 1.0 / 60.0;
            let mut held = Vec::new();
            for who in (0..2).filter(|w| self.connected[*w]) {
                let id = 1 + who as u32;
                let mut input = DeviceInput { device: if who == 1 { self.second } else { Device::Pad } as u32, pads: 1, ..Default::default() };
                if let (Some(pair), Some(place), Page::Flying) = (self.app.pair(), self.app.place_of(id), self.app.page())
                    && let Some(ship) = pair.ship_of(place)
                    && !pair.is_done()
                {
                    input = self.people[who].of_two(pair, ship, 1.0 / 60.0);
                }
                let b = std::mem::take(&mut self.pressing[who]);
                (input.pressed, input.buttons) = (input.pressed | b, input.buttons | b);
                held.push(Held { id, model: 3, input });
            }
            self.app.advance_all(self.time, &held);
            self.stage.cut(&mut self.app);
            if keep.is_some() && i + 9 >= n {
                self.stage.draw_app(&mut self.app);
            }
        }
        if let Some(name) = keep {
            let path = format!("{}/{name}.png", self.dir);
            self.stage.picture_of(&mut self.app).save(&path);
            println!("{path} at {:.0} s, {:?}", self.time, self.app.pair().map(|p| p.rules().part));
        }
    }
    fn until(&mut self, is: impl Fn(&Pair) -> bool) {
        for _ in 0..60 * 200 {
            if self.app.pair().is_none_or(&is) {
                return;
            }
            self.frames(1, None);
        }
    }
    fn press(&mut self, who: usize, b: u32) {
        self.pressing[who] = b;
        self.frames(2, None);
    }
    fn fresh(&mut self) {
        // Whoever leads now has done it before, and says what he sees.
        self.people = hands([Skill::Expert; 2], self.second);
    }
}

fn hands(skills: [Skill; 2], second: Device) -> [Player; 2] {
    [(skills[0], Device::Pad), (skills[1], second)].map(|(s, device)| {
        let mut p = Player::new(device, s);
        p.easy = true;
        p
    })
}

pub fn run(args: &[String]) {
    let [dir, rest @ ..] = args else { panic!("a folder") };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV } };
    let mut stage = Stage::open(size, quality);
    let files = guns_app::Assets::read_for(&assets(), b"").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let second = match rest.get(3).map(String::as_str) {
        Some("remote") => Device::Remote,
        Some("keys") => Device::Keyboard,
        _ => Device::Pad,
    };
    let app = App::new(Box::new(ground), b"begun yes\nflying easy\nview chase", false);
    std::fs::create_dir_all(dir).expect("a folder to write in");
    let mut s = Show { stage, app, time: 0.0, people: hands([Skill::Expert, Skill::First], second), connected: [true; 2], pressing: [0; 2], dir, only: rest.get(2).filter(|o| *o != "all"), second };
    s.app.fly_free();
    s.frames(5, None);
    s.press(0, button::UP);
    s.app.fly_to(Go::Pair, &DeviceInput::default());
    s.stage.clouds(&s.app.scene().weather);
    s.frames(60, Some("01-alone"));
    s.press(1, button::A | button::CLICK);
    s.frames(40, Some("02-joined"));
    s.until(|p| p.is_turning());
    s.frames(120, Some("03-turning"));
    s.frames(60 * 11, Some("04-cutting"));
    s.until(|p| p.ships[1].shown.wing.distance < 220.0);
    s.frames(1, Some("05-near"));
    s.until(|p| matches!(p.rules().part, Part::Beside | Part::In));
    s.frames(200, Some("06-beside"));
    s.until(Pair::is_done);
    s.frames(80, Some("07-done"));
    s.press(1, button::A);
    s.fresh();
    s.frames(60, Some("08-changed"));
    s.until(|p| p.ships[1].shown.wing.distance < 960.0);
    s.frames(1, Some("08b-seen"));
    s.until(|p| p.rules().part == Part::Past);
    s.frames(150, Some("09-too-fast"));
    s.until(|p| p.rules().past.is_some());
    s.frames(60, Some("10-past"));
    s.press(0, button::R3);
    s.frames(20, Some("11-cockpit"));
    s.connected[1] = false;
    s.frames(90, Some("12-lost"));
    s.connected[1] = true;
    s.frames(5, None);
    s.press(1, button::MENU);
    s.frames(20, Some("13-menu"));
}
