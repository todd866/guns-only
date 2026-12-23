//! The apps' own demo and a landing, flown without a display and faster or slower than life.

use crate::offscreen::Stage;
use guns_app::flight::Begin;
use guns_app::mission::rejoin::Part;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Assets, Go, Traveller};
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::math::{G0, atan2, cos, wrap_pi};
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, DeviceInput, V3, button};
use guns_render::Quality;

/// Seconds into the demo, and what is on the screen then.
const PICTURES: [(f64, &str); 7] = [
    (1.0, "1-cockpit"),
    (6.0, "2-turning"),
    (10.5, "3-chase"),
    (15.0, "4-corrected"),
    (18.0, "5-paused"),
    (22.0, "6-remote"),
    (26.0, "7-remote-turn"),
];

/// Exposure, clouds and eyesight carry over from one frame to the next, so a picture needs a few before it.
const LEAD: f64 = 12.0 / 60.0;

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

struct Print;
impl log::Log for Print {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("guns")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            println!("{}", r.args());
        }
    }
    fn flush(&self) {}
}

/// The game's files, loaded, and somewhere to draw. `args` are a folder to write, a size and the detail.
pub fn begin<'a>(args: &'a [String], demo: bool, saved: &[u8]) -> (Stage, App, (u32, u32), &'a str) {
    log::set_logger(&Print).expect("the only logger");
    log::set_max_level(log::LevelFilter::Info);
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let mut stage = Stage::open(size, if args.get(2).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV });
    let started = std::time::Instant::now();
    let assets = Assets::read_for(FILES.as_ref(), saved).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    println!("loaded in {:.1} s on {}", started.elapsed().as_secs_f64(), stage.device_name());
    let mut app = App::new(Box::new(ground), saved, demo);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    app.set_machine(&stage.device_name());
    (stage, app, size, folder)
}

pub fn keep(stage: &mut Stage, app: &App, size: (u32, u32), file: String) {
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&file);
    let jet = &app.frame().player;
    println!("{file}: {:.0} kt, {:.0} m, {:.1} G, alpha {:.1}", to_kt(jet.cas), jet.pos.y, jet.g, to_deg(jet.alpha));
}

pub fn fly(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, true, b"");
    let mut left = PICTURES.iter().peekable();
    for i in 0.. {
        let t = i as f64 / 60.0;
        app.advance(t, &DeviceInput::default());
        let Some((at, name)) = left.peek() else { break };
        stage.show_life(&mut app);
        if t < *at && t >= *at - LEAD {
            stage.draw(&app.scene());
        } else if t >= *at {
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            left.next();
        }
    }
}

/// `guns go DIRECTORY WHAT [WIDTHxHEIGHT] [detail] [WHEN]`: from the valley to something there is to fly in the
/// north, the way the apps go, by the words of `Go::read` and `When::ALL`. Then a picture from the cockpit and
/// one from outside, on arrival and as it flies on by itself, off the ground if it stands on it.
pub fn go(args: &[String]) {
    let word = |i: usize, usual: &str| args.get(i).cloned().unwrap_or_else(|| usual.into());
    let what = word(1, "alaska-knik");
    let when = word(4, "september");
    let args = [word(0, ""), word(2, "1280x720"), word(3, "1")];
    let (mut stage, mut app, size, folder) = begin(&args, false, format!("begun yes\nmet speed height ring compass power ground load runway ladder\nwhen {when}").as_bytes());
    let mut traveller = Traveller::new(FILES.as_ref());
    app.fly_to(Go::read(&what).expect("something to fly"), &DeviceInput::default());
    let set_off = std::time::Instant::now();
    let mut time = 0.0;
    let mut longest = 0.0f64;
    while app.bound_for().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput::default());
        let began = std::time::Instant::now();
        stage.travel(&mut traveller, &mut app);
        longest = longest.max(began.elapsed().as_secs_f64());
    }
    println!("there after {:.1} s, {:.0} ms of it with nothing moving", set_off.elapsed().as_secs_f64(), longest * 1e3);
    if let Some(life) = app.life() {
        println!("about: {} on the roads, {} flocks, {} people", life.traffic().count(), life.flocks().count(), life.folk().count());
    }
    for (i, seconds) in [4.0, 16.0, 40.0].into_iter().enumerate() {
        for view in ["cockpit", "chase"] {
            for frame in 0..(seconds * 30.0) as u32 {
                time += 1.0 / 60.0;
                let input = match app.frame().approach.leg {
                    Leg::LineUp if i > 0 => DeviceInput { pressed: button::UP, buttons: button::UP, ..slide(0.0) },
                    Leg::Rotate => slide(-0.5),
                    _ if app.frame().approach.flare => slide(-0.7),
                    _ => slide(0.0),
                };
                app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
                if frame + 14 > (seconds * 30.0) as u32 {
                    stage.show_life(&mut app);
                    stage.draw(&app.scene());
                }
            }
            keep(&mut stage, &app, size, format!("{folder}/{what}-{when}-{}-{view}.png", i + 1));
            app.advance(time, &DeviceInput { device: Device::Remote as u32, pressed: button::PLAY_PAUSE, buttons: button::PLAY_PAUSE, ..Default::default() });
        }
    }
}

/// A take-off, and then the overhead break to a landing, both by remote: a picture of every leg from the
/// cockpit and from behind.
pub fn landing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"");
    let mut time = 0.0;
    let mut frames = |app: &mut App, n: u32, input: DeviceInput| {
        for _ in 0..n {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        }
    };
    frames(&mut app, 5, DeviceInput::default());
    let (mut leg, mut since) = (Leg::None, 0);
    let mut taken = 0;
    for (flight, go) in [("1-take-off", Go::TakeOff), ("2-overhead", Go::Land)] {
        app.fly_to(go, &DeviceInput::default());
        for _ in 0..240 * 60 {
            let a = app.frame().approach;
            let now = if a.flare { Leg::RollOut } else { a.leg };
            (leg, since) = if now == leg { (leg, since + 1) } else { (now, 0) };
            let input = match a.leg {
                Leg::LineUp if since == 90 => DeviceInput { pressed: button::UP, buttons: button::UP, ..slide(0.0) },
                Leg::Rotate => slide(-0.5),
                _ if a.flare => slide(-0.7),
                // The thumb rests on the pad, because where it lands is the middle.
                _ => slide(0.0),
            };
            frames(&mut app, 1, input);
            // Some way into the leg, when it looks like itself.
            let look_at = match a.leg {
                Leg::None => u32::MAX,
                Leg::RollOut if a.grade.is_some() => since,
                Leg::Initial | Leg::Downwind | Leg::Base => 500,
                Leg::Final if a.flare => 30,
                Leg::Final => 700,
                Leg::Break => 240,
                Leg::Away => 150,
                _ => 60,
            };
            if since == look_at {
                taken += 1;
                for view in ["chase", "cockpit"] {
                    for _ in 0..(LEAD * 60.0) as u32 {
                        frames(&mut app, 1, input);
                        stage.draw(&app.scene());
                    }
                    let what = if a.flare { "Flare".into() } else { format!("{:?}", a.leg) };
                    keep(&mut stage, &app, size, format!("{folder}/{flight}-{taken:02}-{what}-{view}.png"));
                    // The thumb stays where it is.
                    frames(&mut app, 1, DeviceInput { pressed: button::PLAY_PAUSE, buttons: button::PLAY_PAUSE, ..input });
                }
            }
            if a.grade.is_some() || flight.starts_with('1') && a.leg == Leg::None && app.frame().player.pos.y > 700.0 {
                break;
            }
        }
    }
}

/// Everything there is to see of flying beside somebody, with a stick and a throttle that somebody works as the
/// marks say: `guns wing FOLDER [WxH] [detail] [pad|touch]`. Catching up, following, beside him, close, in a turn, under
/// him, past him, too near, blind and answered.
pub fn wing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"begun yes\njoined 9");
    let device = if args.get(3).is_some_and(|d| d == "touch") { Device::Touch } else { Device::Pad };
    crate::phone(&mut app, device, size);
    let mut time = 0.0;
    let mut fly = |app: &mut App, how: Hand, pressed: u32| {
        time += 1.0 / 60.0;
        let mut input = how.input(app, device);
        (input.device, input.pressed, input.buttons, input.pads) = (device as u32, pressed, pressed, 1);
        app.advance(time, &input);
    };
    for _ in 0..5 {
        fly(&mut app, Hand::Off, 0);
    }
    app.start(Begin::Join);
    let mut shoot = |app: &mut App, fly: &mut dyn FnMut(&mut App, Hand, u32), how: Hand, name: &str| {
        for view in ["chase", "cockpit"] {
            for _ in 0..(LEAD * 60.0) as u32 {
                fly(app, how, 0);
                stage.draw(&app.scene());
            }
            keep(&mut stage, app, size, format!("{folder}/{name}-{view}.png"));
            // On glass a second finger changes the view, and here it is the same button.
            fly(app, how, if device == Device::Touch { button::PLAY_PAUSE } else { button::R3 });
        }
    };
    let until = |app: &mut App, fly: &mut dyn FnMut(&mut App, Hand, u32), how: Hand, what: &str, is: &dyn Fn(&App) -> bool| {
        for _ in 0..240 * 60 {
            if is(app) {
                return;
            }
            fly(app, how, 0);
        }
        println!("never {what}: {:?}", app.frame().wing);
    };
    for (name, distance) in [("01-far", 1_350.0), ("02-nearer", 700.0), ("03-near", 260.0)] {
        until(&mut app, &mut fly, Hand::On, name, &|a| a.frame().wing.distance < distance);
        shoot(&mut app, &mut fly, Hand::On, name);
    }
    let in_place = |a: &App| a.frame().wing.settled > 3.0;
    until(&mut app, &mut fly, Hand::On, "following", &in_place);
    shoot(&mut app, &mut fly, Hand::On, "04-following");
    for name in ["05-beside", "06-close"] {
        app.closer();
        for _ in 0..60 {
            fly(&mut app, Hand::On, 0);
        }
        until(&mut app, &mut fly, Hand::On, name, &in_place);
        shoot(&mut app, &mut fly, Hand::On, name);
    }
    app.lead_turns(-25.0);
    for _ in 0..12 * 60 {
        fly(&mut app, Hand::On, 0);
    }
    shoot(&mut app, &mut fly, Hand::On, "07-turning");
    app.lead_turns(0.0);
    for _ in 0..12 * 60 {
        fly(&mut app, Hand::On, 0);
    }
    app.closer();
    for step in 1..=3u8 {
        until(&mut app, &mut fly, Hand::On, "crossing", &|a| a.frame().wing.crossing == step);
        for _ in 0..150 {
            fly(&mut app, Hand::On, 0);
        }
        shoot(&mut app, &mut fly, Hand::On, &format!("08-under-{step}"));
    }
    until(&mut app, &mut fly, Hand::On, "across", &|a| a.frame().wing.crossing == 0);
    until(&mut app, &mut fly, Hand::Fast, "past him", &|a| a.frame().wing.phase == WingPhase::Overshot);
    shoot(&mut app, &mut fly, Hand::On, "09-past");
    until(&mut app, &mut fly, Hand::On, "back", &in_place);
    until(&mut app, &mut fly, Hand::AtHim, "too near", &|a| a.frame().wing.avoiding);
    shoot(&mut app, &mut fly, Hand::On, "10-too-near");
    until(&mut app, &mut fly, Hand::Away, "blind", &|a| a.frame().wing.blind.is_some());
    shoot(&mut app, &mut fly, Hand::Off, "11-blind");
    until(&mut app, &mut fly, Hand::Off, "answered", &|a| a.frame().wing.blind.is_some_and(|t| t > 6.0));
    shoot(&mut app, &mut fly, Hand::On, "12-visual");
}

/// A rejoin in a turn, by a scripted player: `guns rejoin FOLDER [WxH] [detail] [pad|touch|remote] [go] [first|expert]`. On
/// the way in, too fast, going past, coming back, beside him, and the page at the end.
pub fn rejoin(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"begun yes\nview chase");
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let device = match word(3) {
        "touch" => Device::Touch,
        "remote" => Device::Remote,
        _ => Device::Pad,
    };
    crate::phone(&mut app, device, size);
    app.fly_to(Go::Follow, &DeviceInput::default());
    let go: u32 = word(4).parse().unwrap_or(0);
    for _ in 0..go {
        app.another_go();
    }
    let mut player = Player::new(device, if word(5) == "expert" { Skill::Expert } else { Skill::First });
    let (mut time, mut taken, mut waits) = (1.0, Vec::new(), 0);
    while time < 260.0 {
        time += 1.0 / 60.0;
        let input = player.input(&app, 1.0 / 60.0);
        app.advance(time, &input);
        let Some(run) = app.run() else { break };
        let r = run.rejoin().expect("a rejoin");
        let name = match r.part {
            _ if run.stage == guns_app::mission::Stage::Done => "7-end",
            Part::Coming if r.past.is_some() => "",
            Part::Coming if r.now > 4.0 && app.frame().wing.distance > 500.0 => "1-coming",
            Part::Coming if app.frame().wing.distance < 240.0 => "2-nearly",
            Part::Past if r.past.is_none() => "3-too-fast",
            Part::Past => "4-past",
            Part::Back => "5-back",
            Part::Beside => "6-beside",
            _ => "",
        };
        // Some way into each part, when it looks like itself.
        waits = if name.is_empty() || taken.contains(&name) { 0 } else { waits + 1 };
        if waits > 96 - (LEAD * 60.0) as u32 {
            stage.draw(&app.scene());
        }
        if waits >= 96 {
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            taken.push(name);
            if name == "7-end" {
                break;
            }
        }
    }
}

/// Hands on a stick and a throttle.
#[derive(Clone, Copy)]
enum Hand {
    Off,
    /// To the circle, with the power the display asks for.
    On,
    /// The same with all the power there is.
    Fast,
    AtHim,
    Away,
}

impl Hand {
    fn input(self, app: &App, device: Device) -> DeviceInput {
        let f = app.frame();
        let (jet, w) = (&f.player, &f.wing);
        let lead = w.lead.and_then(|id| f.jet(id));
        let to = match self {
            Hand::Off => return DeviceInput::default(),
            Hand::On | Hand::Fast => w.cue,
            Hand::AtHim => lead.map_or(w.cue, |l| l.pos + l.vel * 0.3 - jet.pos),
            Hand::Away => V3::from_heading(lead.map_or(0.0, |l| l.vel.heading()) + 2.4, 0.0),
        };
        let close = w.distance < 120.0;
        let aside = wrap_pi(to.heading() - jet.vel.heading());
        let (_, _, now) = jet.att.heading_pitch_bank();
        let his = lead.filter(|_| w.distance < 600.0).map_or(0.0, |l| l.att.heading_pitch_bank().2);
        let bank = (his + atan2(jet.tas * if close { 0.65 } else { 0.5 } * aside, G0)).clamp(-1.0, 1.0);
        let roll = 0.55 * wrap_pi(bank - now) - 0.1 * jet.rates.x;
        let g = (1.0 + jet.tas / G0 * 0.5 * (to.elevation() - jet.vel.elevation())) / cos(now).max(0.4);
        let pitch = if g > 1.0 { (g - 1.0) / 7.0 } else { (g - 1.0) / 2.0 };
        // The stick is softened in the middle: go round that, and past the part where it does nothing.
        let dead = if device == Device::Pad { 0.14 } else { 0.0 };
        let stick = |x: f64| if x.abs() < 0.003 { 0.0 } else { (dead + (1.0 - dead) * (x.abs() / 0.68).min(1.0)).copysign(x) as f32 };
        let power = if matches!(self, Hand::Fast | Hand::AtHim | Hand::Away) { 0.4 } else { w.power };
        let push = if power.abs() > 0.03 { (3.0 * power).clamp(-1.0, 1.0) as f32 } else { 0.0 };
        DeviceInput { left: [stick(roll), -stick(pitch)], triggers: [(-push).max(0.0), push.max(0.0)], touching: 1, ..Default::default() }
    }
}

/// From cold on the ramp out to the runway behind a leader, by remote, with a picture of each part.
pub fn ramp(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"");
    app.start(Begin::Ramp);
    let (mut time, mut taken) = (0.0, Vec::new());
    for i in 0..340 * 60 {
        let f = app.frame();
        let (step, t) = (f.start.step, f.taxi);
        let click = matches!(step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && i % 90 == 89;
        let y = if t.on { 0.62 } else { 0.0 };
        // The first touch is the middle, so the thumb lands there and then slides.
        let thumb = slide(if i % 600 < 2 { 0.0 } else { y });
        let input = if click { DeviceInput { pressed: button::CLICK, buttons: button::CLICK, ..thumb } } else { thumb };
        let name = match step {
            StartStep::Cold => "1-cold",
            StartStep::Dark => "2-dark",
            StartStep::Counting if f.start.count == 5 => "3-counting",
            StartStep::Turning if f.start.turning > 0.8 => "4-waking",
            StartStep::Running if t.on && t.left < 830.0 => "5-out",
            _ => "",
        };
        let name = match name {
            "5-out" if t.left < 60.0 => "8-onto-the-runway",
            "5-out" if t.left < 230.0 => "7-near-the-end",
            "5-out" if t.left < 520.0 => "6-along",
            _ if !t.on && f.approach.leg == Leg::LineUp && f.wing.since.is_some_and(|s| s > 6.0) => "9-he-goes",
            other => other,
        };
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        if !name.is_empty() && !taken.contains(&name) {
            taken.push(name);
            for _ in 0..(LEAD * 60.0) as u32 {
                time += 1.0 / 60.0;
                app.advance(time, &DeviceInput { device: Device::Remote as u32, ..thumb });
                stage.draw(&app.scene());
            }
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            // Every other one from the cockpit.
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Remote as u32, pressed: button::PLAY_PAUSE, buttons: button::PLAY_PAUSE, ..thumb });
        }
        if taken.contains(&"9-he-goes") {
            break;
        }
    }
}

/// Ninety aircraft waiting in layers, all turning the same way, seen by somebody among them.
pub fn crowd(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false, b"");
    app.start(Begin::Join);
    app.fill_the_sky(90);
    let mut time = 0.0;
    for i in 0..15 * 60 {
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, ..slide(0.0) });
        if i >= 15 * 60 - 12 {
            stage.draw(&app.scene());
        }
    }
    keep(&mut stage, &app, size, format!("{folder}/crowd.png"));
}

/// A thumb slid up or down the pad.
fn slide(y: f32) -> DeviceInput {
    DeviceInput { touching: 1, touch: [0.0, y], ..Default::default() }
}
