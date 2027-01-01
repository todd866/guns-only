//! `guns time`: how long the whole picture takes on this machine, with no window.
//!
//!     guns time [--seconds N] [--view NAME] [--setting PART] [--metalfx] [--life] [--assets DIR] [--models DIR] [--baked DIR]
//!
//! `--write FILE` saves timings. `--compare BASE` checks a fresh run against them.
//! `guns time --compare BASE --read FILE` checks two saved runs without opening a graphics device.
//!
//! It flies the jet over the land for five seconds in each view, at each setting, twice over:
//!
//! - *Flowing*, as a game does, with one frame being drawn while the next is prepared. The time from
//!   one finished frame to the next is what decides how many frames a second there can be.
//! - *One at a time*, waiting for each frame before starting another. That splits a frame into the
//!   processor's part, up to handing the work over, and the graphics card's, until it is done. The
//!   second includes a little waiting, and needs no timers on the card.
//!
//! `--life` puts traffic, birds and the rest on the land, and counts the time it takes to work them out.
//!
//! `--panes` times one display shared by one, two, three and four people in one formation: each with a camera and a cockpit of
//! their own, close together and then a mile apart.
//!
//! `--metalfx` adds the Mac's two smaller settings again, enlarged by MetalFX.
//!
//! The first view is timed again at the end. If it has become slower, the machine has warmed up.

mod report;

use report::{Report, Spread, spread};
use std::path::PathBuf;
use std::time::Instant;

use guns_life::Life;
use guns_render::Quality;

use crate::offscreen::Stage;
use crate::world::{self, Shot};

struct Setting {
    name: &'static str,
    display: (u32, u32),
    quality: Quality,
}

const MAC: (u32, u32) = (2560, 1664);
const TV: (u32, u32) = (3840, 2160);

const SETTINGS: [Setting; 5] = [
    Setting { name: "mac-1.00", display: MAC, quality: Quality::MAC },
    Setting { name: "mac-0.77", display: MAC, quality: Quality { scale: 0.77, ..Quality::MAC } },
    Setting { name: "mac-0.60", display: MAC, quality: Quality { scale: 0.60, ..Quality::MAC } },
    // The Apple TV's own setting, then half of 4K each way.
    Setting { name: "tv", display: TV, quality: Quality::TV },
    Setting { name: "tv-0.50", display: TV, quality: Quality { scale: 0.50, ..Quality::TV } },
];

const METALFX: [Setting; 2] = [
    Setting { name: "fx-0.77", display: MAC, quality: Quality { scale: 0.77, upscaler: true, ..Quality::MAC } },
    Setting { name: "fx-0.60", display: MAC, quality: Quality { scale: 0.60, upscaler: true, ..Quality::MAC } },
];

const VIEWS: [&str; 6] = ["canyon", "forest", "final", "cockpit", "steady", "turning"];
/// Frames before the clock starts, for the clouds to settle and the card to wake up.
const LEAD: usize = 40;

struct Options {
    seconds: f64,
    view: Option<String>,
    setting: Option<String>,
    metalfx: bool,
    life: bool,
    panes: bool,
    files: world::Files,
    write: Option<PathBuf>,
    compare: Option<PathBuf>,
}

fn options(args: &[String]) -> Options {
    let mut o = Options { seconds: 5.0, view: None, setting: None, metalfx: false, life: false, panes: false, files: world::Files::default(), write: None, compare: None };
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        let mut value = || rest.next().unwrap_or_else(|| panic!("{a} needs a value")).clone();
        match a.as_str() {
            "--write" => o.write = Some(value().into()),
            "--compare" => o.compare = Some(value().into()),
            "--seconds" => o.seconds = value().parse().expect("a number of seconds"),
            "--view" => o.view = Some(value()),
            "--setting" => o.setting = Some(value()),
            "--metalfx" => o.metalfx = true,
            "--life" => o.life = true,
            "--panes" => o.panes = true,
            "--assets" => o.files.assets = value().into(),
            "--models" => o.files.models = value().into(),
            "--baked" => o.files.baked = Some(PathBuf::from(value())),
            _ => {
                eprintln!("usage: guns time [--write FILE] [--compare BASE] [--seconds N] [--view NAME] [--setting PART] [--metalfx] [--life] [--panes] [--assets DIR] [--models DIR] [--baked DIR]");
                eprintln!("views: {}\nsettings: {}", VIEWS.join(", "), SETTINGS.map(|s| s.name).join(", "));
                std::process::exit(2);
            }
        }
    }
    o
}

/// Everybody's picture, and what each of them adds.
fn shared(o: &Options, report: &mut Report) {
    let frames = (o.seconds * 60.0).max(10.0) as usize;
    println!("milliseconds: middle, 95th and 99th in a hundred, worst");
    println!("{:9} {:8} {:5} {:>6} {:>10} | {:^27} | {:^27} | {:^27}", "setting", "view", "panes", "apart", "scene", "frame to frame", "processor", "graphics card");
    for s in SETTINGS.iter().filter(|s| o.setting.as_ref().map_or(s.name == "tv" || s.name == "mac-0.60", |w| s.name.contains(w.as_str()))) {
        let mut stage = world::open(s.display, s.quality, &o.files);
        identify(report, &stage);
        for view in ["cockpit", "canyon", "forest"].into_iter().filter(|v| o.view.as_ref().is_none_or(|w| w == v)) {
            for (i, (many, apart)) in [(1, 14.0), (2, 14.0), (3, 14.0), (4, 14.0), (2, 1_600.0), (4, 800.0), (1, 14.0)].into_iter().enumerate() {
                stage.split(many);
                let flight: Vec<_> = (0..LEAD + frames).rev().map(|i| world::shot(&mut stage, view, i as f64 / 60.0)).map(|shot| (shot.formation(many, apart), shot)).collect();
                let mut done = Vec::with_capacity(flight.len());
                let mut waiting = None;
                for (all, shot) in &flight {
                    let scenes: Vec<_> = all.iter().map(|one| shot.scene(one)).collect();
                    stage.start_panes(&scenes, |_, _| {});
                    if let Some(before) = waiting.replace(stage.mark()) {
                        stage.wait(before);
                        done.push(Instant::now());
                    }
                }
                stage.wait_all();
                let flowing: Vec<f64> = done.windows(2).skip(LEAD).map(|w| (w[1] - w[0]).as_secs_f64() * 1e3).collect();
                let (mut processor, mut card) = (Vec::new(), Vec::new());
                for (all, shot) in &flight {
                    let scenes: Vec<_> = all.iter().map(|one| shot.scene(one)).collect();
                    let start = Instant::now();
                    stage.start_panes(&scenes, |_, _| {});
                    let handed_over = Instant::now();
                    stage.wait_all();
                    processor.push((handed_over - start).as_secs_f64() * 1e3);
                    card.push(handed_over.elapsed().as_secs_f64() * 1e3);
                }
                let (w, h) = stage.scene_size();
                let row = [spread(flowing), spread(processor.split_off(LEAD)), spread(card.split_off(LEAD))];
                let [flow, cpu, gpu] = row;
                println!("{:9} {view:8} {many:5} {apart:6} {:>10} | {flow} | {cpu} | {gpu}", s.name, format!("{w}x{h}"));
                let key = format!("{} {view} {w}x{h} {many} panes {apart}m", s.name);
                report.record(key, row, i > 0 && many == 1);
            }
        }
    }
}

fn identify(report: &mut Report, stage: &Stage) {
    use guns_render::wgpu::DeviceType;
    let a = stage.adapter_info();
    let hardware = matches!(a.device_type, DeviceType::IntegratedGpu | DeviceType::DiscreteGpu);
    report.device(hardware, format!("{:?} {:?} {}:{} {:?} {:?} {:?} {} {}",
        a.backend, a.device_type, a.vendor, a.device, a.name, a.driver, a.driver_info,
        std::env::consts::OS, std::env::consts::ARCH)).unwrap_or_else(fail);
}

fn fail<T>(message: String) -> T {
    eprintln!("guns time: {message}");
    std::process::exit(2)
}

pub fn run(args: &[String]) {
    let (base, current) = match args {
        [c, base, r, file] if c == "--compare" && r == "--read" => (base, file),
        [r, file, c, base] if c == "--compare" && r == "--read" => (base, file),
        _ => return measure(&options(args)),
    };
    judge(&Report::read(base.as_ref()).unwrap_or_else(fail), &Report::read(current.as_ref()).unwrap_or_else(fail));
}

fn judge(base: &Report, current: &Report) {
    let slower = current.slower_than(base).unwrap_or_else(fail);
    for line in &slower {
        println!("slower: {line}");
    }
    if !slower.is_empty() {
        std::process::exit(1);
    }
    println!("No view more than 5% slower.");
}

fn measure(o: &Options) {
    let base = o.compare.as_deref().map(|path| Report::read(path).unwrap_or_else(fail));
    if !o.seconds.is_finite() || o.seconds <= 0.0 {
        fail::<()>("seconds must be positive and finite".into());
    }
    let frames = (o.seconds * 60.0).max(10.0) as usize;
    let mut report = Report::new(frames, o.life, o.panes, o.files.baked.is_some());
    if o.panes {
        shared(o, &mut report);
    } else {
        single(o, &mut report);
    }
    if let Some(file) = &o.write {
        report.write(file).unwrap_or_else(fail);
    }
    if let Some(base) = base {
        judge(&base, &report);
    }
}

fn single(o: &Options, report: &mut Report) {
    let views: Vec<&str> = VIEWS.into_iter().filter(|v| o.view.as_ref().is_none_or(|w| w == v)).collect();
    let settings: Vec<&Setting> = SETTINGS.iter().chain(METALFX.iter().filter(|_| o.metalfx)).filter(|s| o.setting.as_ref().is_none_or(|w| s.name.contains(w.as_str()))).collect();
    let (Some(first), Some(last)) = (views.first(), settings.last()) else { panic!("no such view or setting") };
    let frames = (o.seconds * 60.0).max(10.0) as usize;
    println!("milliseconds: middle, 95th and 99th in a hundred, worst");
    println!("{:9} {:8} {:>11} | {:^27} | {:^27} | {:^27}", "setting", "view", "scene", "frame to frame", "processor", "graphics card");
    for s in &settings {
        let mut stage = world::open(s.display, s.quality, &o.files);
        identify(report, &stage);
        if s.quality.upscaler && !stage.has_metalfx() {
            println!("{:9} MetalFX is not available here", s.name);
            continue;
        }
        let mut life = o.life.then(|| crate::life::peopled(&mut stage));
        for view in &views {
            let (key, row) = time::<1>(&mut stage, &mut life, s, view, frames);
            report.record(key, row, false);
        }
        if core::ptr::eq(*s, *last) && views.len() > 1 {
            println!("again, to see whether the machine has slowed down:");
            let (key, row) = time::<1>(&mut stage, &mut life, s, first, frames);
            report.record(key, row, true);
        }
    }
}

fn time<const DRAWS: usize>(stage: &mut Stage, life: &mut Option<Life>, setting: &Setting, view: &str, frames: usize) -> (String, [Spread; 3]) {
    // Everything about the flight is worked out beforehand, so that only drawing is timed.
    let flight: Vec<Shot> = (0..LEAD + frames).rev().map(|i| world::shot(stage, view, i as f64 / 60.0)).collect();

    if let Some(life) = life {
        life.people_round(flight[0].place());
    }
    let mut done = Vec::with_capacity(flight.len());
    let mut waiting = None;
    for shot in &flight {
        shot.live(life, stage);
        shot.with(|scene| {
            for _ in 0..DRAWS {
                stage.start(scene);
            }
        });
        let this = stage.mark();
        // The frame before has to be finished before the one after may start.
        if let Some(before) = waiting.replace(this) {
            stage.wait(before);
            done.push(Instant::now());
        }
    }
    stage.wait_all();
    let flowing: Vec<f64> = done.windows(2).skip(LEAD).map(|w| (w[1] - w[0]).as_secs_f64() * 1e3).collect();

    let (mut processor, mut card) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    for shot in &flight {
        let start = Instant::now();
        shot.live(life, stage);
        shot.with(|scene| {
            for _ in 0..DRAWS {
                stage.start(scene);
            }
        });
        let handed_over = Instant::now();
        stage.wait_all();
        processor.push((handed_over - start).as_secs_f64() * 1e3);
        card.push(handed_over.elapsed().as_secs_f64() * 1e3);
    }

    let (w, h) = stage.scene_size();
    let row = [spread(flowing), spread(processor.split_off(LEAD)), spread(card.split_off(LEAD))];
    let [flow, cpu, gpu] = row;
    println!("{:9} {view:8} {:>11} | {flow} | {cpu} | {gpu}", setting.name, format!("{w}x{h}"));
    (format!("{} {view} {w}x{h}", setting.name), row)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run explicitly on a cool hardware graphics device. The ordinary gate may have only software.
    #[test]
    #[ignore = "needs a hardware graphics device"]
    fn drawing_the_scene_twice_is_reported() {
        let s = &SETTINGS[2];
        let mut stage = world::open(s.display, s.quality, &world::Files::default());
        let mut measure = |twice| {
            let mut r = Report::new(120, false, false, false);
            identify(&mut r, &stage);
            let (key, row) = if twice {
                time::<2>(&mut stage, &mut None, s, "canyon", 120)
            } else {
                time::<1>(&mut stage, &mut None, s, "canyon", 120)
            };
            r.record(key, row, false);
            r
        };
        let once = measure(false);
        assert!(once.slower_than(&once).unwrap().is_empty());
        let slower = measure(true).slower_than(&once).unwrap();
        assert_eq!(slower.len(), 1);
        assert!(slower[0].contains("canyon"));
        println!("{}", slower[0]);
    }
}
