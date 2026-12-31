//! Rally stages as places in Free Drive: gone into through the arch, gone out of by turning off, timed per stage
//! and kind of car, found from the map, and each one drivable from end to end only by the controls a player has.

use guns_app::course::{self, check};
use guns_app::wheels::explore::MapView;
use guns_app::wheels::guest::{Guest, by_road};
use guns_app::wheels::save::DriveSave;
use guns_app::wheels::stages::{Heard, NAMES};
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go, Land, Terrain};
use guns_core::math::{sq, wrap_pi};
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_render::guns_life::{Country, Cover};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

struct Dry(&'static Ground);

impl Country for Dry {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.0.height(east, north)
    }
    fn cover(&self, east: f64, north: f64) -> Cover {
        if self.0.height(east, north) <= 0.3 {
            Cover { water: 1.0, ..Default::default() }
        } else {
            Cover { forest: 0.2, ..Default::default() }
        }
    }
}

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

const FIRST: &str = "potter-marsh";
/// Metres along a line where the start arch stands.
const ARCH: f64 = 16.0;
/// Each stage, and how fast a careful driver goes on it.
const PACE: [(&str, f64); 6] = [
    ("potter-marsh", 30.0),
    ("indian-valley", 19.0),
    ("bird-creek", 19.0),
    ("above-girdwood", 19.0),
    ("portage", 30.0),
    ("hatcher-pass", 17.0),
];

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

fn seconds(ticks: usize) -> f64 {
    ticks as f64 * DT
}

fn frame(w: &mut Wheels, guest: &mut Guest) {
    w.read(&guest.input(w), &*LAND);
    w.tick(&*LAND, None, &[]);
}

fn pad(steer: f32, go: f32) -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, left: [steer, 0.0], triggers: [(-go).max(0.0), go.max(0.0)], ..Default::default() }
}

fn raw(w: &mut Wheels, input: &DeviceInput) {
    w.read(input, &*LAND);
    w.tick(&*LAND, None, &[]);
}

fn press(w: &mut Wheels, button: u32) {
    raw(w, &DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button, pressed: button, ..Default::default() });
    raw(w, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
}

/// A car on a stage's line where the line begins, rolling towards the arch at `speed`, and the line to drive along.
fn rolling(name: &str, which: Which, speed: f64) -> (Wheels, Vec<[f64; 2]>) {
    let mut w = Wheels::free_drive(&*LAND, None);
    while w.which != which {
        w.change(&*LAND);
    }
    let line = w.stage_road(name).expect("the stage is laid").course.line.clone();
    let (at, heading) = line.at(0.0);
    w.stand(at, heading, &*LAND);
    w.car.vel = w.car.att.forward() * speed;
    (w, line.points.clone())
}

/// Brings the car to a standstill with the brake, and lets go.
fn stop(w: &mut Wheels) {
    for _ in 0..1200 {
        raw(w, &pad(0.0, -1.0));
        if w.car.vel.length() < 0.3 {
            break;
        }
    }
    raw(w, &pad(0.0, 0.0));
}

/// A line's places every eight metres, and twelve more past its end: whoever races drives on through the finish.
fn along(line: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let [ex, ez] = line[line.len() - 1];
    let [bx, bz] = line[line.len() - 2];
    line.iter().step_by(2).copied().chain((1..=12u32).map(|k| [ex + (ex - bx) * f64::from(k), ez + (ez - bz) * f64::from(k)])).collect()
}

/// Drives on along a stage's own line with a careful driver until the stage is over, or `most` ticks. Says how many ticks
/// went by before the arch, the time at the finish if there was one, and how far the car ever moved in one tick.
fn rolling_from(name: &str, which: Which, speed: f64, saved: &DriveSave) -> (Wheels, Vec<[f64; 2]>) {
    let mut w = Wheels::free_drive(&*LAND, Some(saved));
    while w.which != which {
        w.change(&*LAND);
    }
    let line = w.stage_road(name).expect("the stage is laid").course.line.clone();
    let (at, heading) = line.at(0.0);
    w.stand(at, heading, &*LAND);
    w.car.vel = w.car.att.forward() * speed;
    (w, line.points.clone())
}

fn through(line: &[[f64; 2]], w: &mut Wheels, fast: f64, most: usize) -> (Option<usize>, Option<f64>, f64) {
    // The line begins again wherever the car has got to.
    let places = along(line);
    let here = [w.car.pos.x, w.car.pos.z];
    let first = (0..places.len()).min_by(|a, b| apart(places[*a], here).total_cmp(&apart(places[*b], here))).unwrap_or(0);
    let mut guest = Guest::new(Device::Pad, places[first..].to_vec(), fast);
    let mut seen = (None, None, 0.0_f64);
    let mut was = w.car.pos;
    for ticks in 1..=most {
        frame(w, &mut guest);
        seen.2 = seen.2.max((w.car.pos - was).length());
        was = w.car.pos;
        if let Some(s) = w.stage(0) {
            seen.0 = Some(seen.0.unwrap_or(ticks));
            seen.1 = seen.1.or(s.result.map(|(t, _)| t));
        } else if seen.0.is_some() {
            break;
        }
    }
    seen
}

#[test]
fn the_first_arch_is_on_the_way_out_of_the_beginning_and_the_stage_goes_right_through() {
    let roads = &LAND.built().unwrap().roads;
    let mut w = Wheels::free_drive(&*LAND, None);
    let begin = [w.car.pos.x, w.car.pos.z];
    assert_eq!(w.which, Which::Truck);
    let road = w.stage_road(FIRST).expect("laid");
    let line = road.course.line.clone();
    let ([ax, az], _) = line.at(ARCH);
    // Down the way out of the beginning to the trunk road, then along the stage's own line.
    let mut places = by_road(roads, begin, [-36_708.0, -25_713.0]);
    assert!(!places.is_empty(), "no way out of the beginning");
    places.extend(line.points.iter().copied());
    let [end, before] = [line.points[line.points.len() - 1], line.points[line.points.len() - 2]];
    places.extend((1..=12).map(|k| [end[0] + (end[0] - before[0]) * f64::from(k), end[1] + (end[1] - before[1]) * f64::from(k)]));
    let mut guest = Guest::new(Device::Pad, places, PACE[0].1);
    let (mut entered, mut ticks, mut jump, mut was, mut best) = (None, 0, 0.0_f64, w.car.pos, None);
    while ticks < 120 * 200 && !(entered.is_some() && w.stage(0).is_none()) {
        frame(&mut w, &mut guest);
        ticks += 1;
        jump = jump.max((w.car.pos - was).length());
        was = w.car.pos;
        if let Some(s) = w.stage(0) {
            if entered.is_none() {
                assert!(apart([was.x, was.z], [ax, az]) < 12.0, "the clock began away from the arch");
                entered = Some(ticks);
            }
            best = best.or(s.result.map(|(t, _)| t));
        }
    }
    let entered = entered.expect("the arch was never gone through");
    let best = best.expect("the stage was not finished");
    eprintln!("first arch after {:.1} s; stage {best:.1} s in the truck; the plate up for {:.1} s after the arch", seconds(entered), seconds(ticks - entered));
    assert!(seconds(entered) <= 90.0, "{} s to the first arch", seconds(entered));
    assert!((60.0..=150.0).contains(&best), "{best} s in the truck");
    assert!(jump < 1.0, "the car moved {jump} m in a tick: it was put back");
    assert_eq!((w.which, w.person().is_some()), (Which::Truck, false), "the car was changed or left");
    assert!(seconds(ticks - entered) < best + 5.5, "the plate stayed after its time");
    assert_eq!(w.stage_best(FIRST, Which::Truck), Some(best));
    assert!(w.stage_best(FIRST, Which::Rally).is_none(), "a time was kept for a car that did not go");
    assert_eq!(w.stage_quickest(FIRST), Some(best));
    assert!(w.take_stage_heard().iter().any(|h| matches!(h, Heard::Finish { best: true })));
}

#[test]
fn every_stage_can_be_finished_in_the_truck_and_in_the_rally_car_on_clear_roads() {
    for (name, fast) in PACE {
        let (wrong, told) = check::course(&course::find(name).unwrap(), &*LAND, Some(&Dry(LAND.ground().unwrap())));
        assert!(wrong.is_empty(), "{name}: {wrong:?}");
        eprintln!("{name}: {told}");
        for which in [Which::Truck, Which::Rally] {
            let (mut w, line) = rolling(name, which, 6.0);
            let (entered, best, jump) = through(&line, &mut w, if which == Which::Truck && !name.starts_with("hatcher") { fast * 0.8 } else if which == Which::Truck { 13.5 } else { fast }, 120 * 330);
            assert!(seconds(entered.expect("the arch was never gone through")) < 8.0, "{name} {which:?}: the arch was not gone through from the line's beginning");
            let best = best.unwrap_or_else(|| panic!("{name} {which:?}: SHORT at {:.0} {:.0}, {:.0} m along, {:.0} m off", w.car.pos.x, w.car.pos.z, w.stage(0).map_or(-1.0, |s| s.along), w.stage(0).map_or(-1.0, |s| s.off)));
            eprintln!("  {which:?}: {best:.1} s");
            assert!(jump < 1.0, "{name} {which:?}: the car moved {jump} m in a tick: it was put back");
            assert_eq!(w.stage_best(name, which), Some(best), "{name} {which:?}");
            if !name.starts_with("hatcher") {
                assert!((60.0..=150.0).contains(&best), "{name} {which:?}: {best} s");
            }
        }
    }
}

#[test]
fn out_by_being_far_from_the_line_for_three_seconds_and_not_before() {
    let (mut w, line) = rolling("indian-valley", Which::Rally, 12.0);
    let road = w.stage_road("indian-valley").unwrap().course.line.clone();
    let across = road.at(ARCH + 60.0).1 + std::f64::consts::FRAC_PI_2;
    let mut guest = Guest::new(Device::Pad, line, 12.0);
    let (mut ticks, mut off_since, mut entered) = (0, None, false);
    while ticks < 120 * 30 && !(entered && w.stage(0).is_none()) {
        entered |= w.stage(0).is_some();
        // Once well past the arch, turn square off the road and go.
        let input = if w.stage(0).is_some_and(|s| s.along > 60.0) {
            let aim = wrap_pi(across - w.car.att.forward().heading());
            pad((4.0 * aim).clamp(-1.0, 1.0) as f32, if w.stage(0).is_some_and(|s| s.off > 45.0) { 0.25 } else { 0.6 })
        } else {
            guest.input(&w)
        };
        raw(&mut w, &input);
        ticks += 1;
        off_since = match w.stage(0) {
            Some(s) if s.off <= 40.0 => None,
            Some(_) => off_since.or(Some(ticks)),
            None => off_since,
        };
    }
    let began = off_since.unwrap_or_else(|| panic!("never forty metres from the line for good: at {:.0} {:.0}, {:?}, {:.0} m/s", w.car.pos.x, w.car.pos.z, w.stage(0), w.car.vel.length()));
    assert!(ticks - began >= 360, "out before three seconds off the line");
    assert!(ticks - began <= 360 + 70, "the plate stood on for {:.2} s after the three seconds", seconds(ticks - began - 360));
    assert!(w.stage_best("indian-valley", Which::Rally).is_none(), "a go that was left kept a time");
}

#[test]
fn out_by_a_hundred_metres_back_by_standing_by_the_map_and_by_another_place() {
    // A hundred metres back the way they came: not before.
    let (mut w, line) = rolling(FIRST, Which::Rally, 14.0);
    let mut guest = Guest::new(Device::Pad, line, 20.0);
    while w.stage(0).is_none_or(|s| s.along < 260.0) {
        frame(&mut w, &mut guest);
    }
    stop(&mut w);
    let was = w.stage(0).expect("out of the stage by stopping").along;
    let mut least = was;
    for _ in 0..120 * 40 {
        raw(&mut w, &pad(0.0, -1.0));
        let Some(s) = w.stage(0) else { break };
        least = least.min(s.along);
        assert!(was - s.along < 100.5, "out after {:.0} m back", was - s.along);
    }
    assert!(was - least > 80.0, "out after {:.0} m back", was - least);
    assert!(w.stage(0).is_none() && w.car.speed() < -0.5, "still in the stage after 40 s of backing");

    // Standing still for fifteen seconds.
    let (mut w, line) = rolling(FIRST, Which::Rally, 14.0);
    let mut guest = Guest::new(Device::Pad, line, 20.0);
    while w.stage(0).is_none_or(|s| s.along < 120.0) {
        frame(&mut w, &mut guest);
    }
    stop(&mut w);
    let mut ticks = 0;
    while ticks < 120 * 16 && w.stage(0).is_some() {
        raw(&mut w, &pad(0.0, 0.0));
        ticks += 1;
    }
    assert!((1800..=1870).contains(&ticks), "out after {:.2} s standing", seconds(ticks));
    assert!(w.car.vel.length() < 0.6, "it did not stand still");

    // The full map.
    let (mut w, line) = rolling(FIRST, Which::Rally, 14.0);
    let mut guest = Guest::new(Device::Pad, line, 20.0);
    while w.stage(0).is_none_or(|s| s.along < 120.0) {
        frame(&mut w, &mut guest);
    }
    press(&mut w, button::UP);
    assert_eq!(w.explore.map_view, MapView::Full);
    press(&mut w, button::UP);
    for _ in 0..70 {
        w.tick(&*LAND, None, &[]);
    }
    assert!(w.stage(0).is_none(), "the map did not end the stage");

    // Another place chosen on the map.
    let (mut w, line) = rolling("indian-valley", Which::Rally, 14.0);
    let mut guest = Guest::new(Device::Pad, line, 12.0);
    while w.stage(0).is_none_or(|s| s.along < 60.0) {
        frame(&mut w, &mut guest);
    }
    stop(&mut w);
    let before = w.car.pos;
    press(&mut w, button::UP);
    for _ in 0..4 {
        press(&mut w, button::RIGHT);
    }
    press(&mut w, button::A);
    assert!((w.car.pos - before).length() > 100.0, "the place was not chosen: {:?}", w.explore.notice);
    assert!(w.stage(0).is_none(), "another place was chosen and the stage went on");
}

#[test]
fn a_slide_a_spin_and_a_cut_bend_are_not_leaving_and_the_usual_button_puts_back_on_the_line() {
    // A slide wide on the causeway: out to twenty-five metres and back.
    let (mut w, line) = rolling(FIRST, Which::Rally, 14.0);
    let road = w.stage_road(FIRST).unwrap().course.line.clone();
    let mut guest = Guest::new(Device::Pad, line, 24.0);
    while w.stage(0).is_none_or(|s| s.along < 150.0) {
        frame(&mut w, &mut guest);
    }
    let heading = road.at(ARCH + 150.0).1;
    let (mut wide, mut clock) = (0.0_f64, 0.0_f64);
    for k in 0..360 {
        let want = if (120..240).contains(&k) { -25.0 } else { 0.0 };
        let s = w.stage(0).expect("out of the stage by a slide");
        let aim = wrap_pi(heading + (0.14 * (want - s.off)).clamp(-0.6, 0.6) - w.car.att.forward().heading());
        raw(&mut w, &pad((3.0 * aim).clamp(-1.0, 1.0) as f32, 0.3));
        wide = wide.max(w.stage(0).map_or(40.0, |s| s.off));
        clock = clock.max(w.stage(0).map_or(0.0, |s| s.seconds));
    }
    eprintln!("slide: out to {wide:.0} m, {clock:.1} s on the clock");
    assert!((12.0..40.0).contains(&wide), "the slide went {wide:.0} m from the line");
    assert!(clock >= 3.0, "out of the stage by a slide {wide:.0} m wide");

    // A spin with the handbrake: round it goes, and the clock runs on.
    let (mut w, line) = rolling(FIRST, Which::Rally, 16.0);
    let mut guest = Guest::new(Device::Pad, line, 26.0);
    while w.stage(0).is_none_or(|s| s.along < 200.0) {
        frame(&mut w, &mut guest);
    }
    let facing = road.at(ARCH + 200.0).1;
    let mut turned = 0.0_f64;
    for k in 0..240 {
        let (steer, brake, go) = if k < 96 { (1.0, button::RB, 0.2) } else { (0.0, 0, 0.0) };
        raw(&mut w, &DeviceInput { buttons: brake, ..pad(steer, go) });
        assert!(w.stage(0).is_some(), "out of the stage by a spin");
        turned = turned.max(wrap_pi(facing - w.car.att.forward().heading()).abs());
    }
    let spun = w.stage(0).unwrap();
    eprintln!("spin: turned {:.0} degrees, {:.0} m off", turned.to_degrees(), spun.off);
    assert!(turned > 1.0 && spun.off < 40.0 && spun.seconds >= 4.0, "{spun:?}");

    // The usual button: back on the stage's own line, as far along, with the clock running on.
    let (clock, along) = (spun.seconds, spun.along);
    raw(&mut w, &DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::R, ..Default::default() });
    let back = w.stage(0).expect("the button ended the stage");
    assert!(back.off < 1.5 && back.along > along - 20.0 && back.seconds >= clock, "{back:?}");

    // A bend cut: straight on where the road turns back on itself, and then on to the finish.
    let (mut w, line) = rolling("hatcher-pass", Which::Rally, 6.0);
    let notes = w.stage_road("hatcher-pass").unwrap().notes.clone();
    let hairpin = notes.iter().find(|n| n.radius < 14.0 && n.from > 150.0).expect("a hairpin");
    let mut guest = Guest::new(Device::Pad, line, 13.0);
    let mut ticks = 0;
    while ticks < 120 * 90 && w.stage(0).is_none_or(|s| s.along + ARCH < hairpin.from - 14.0) {
        frame(&mut w, &mut guest);
        ticks += 1;
    }
    let reached = w.stage(0).map_or(0.0, |s| s.along + ARCH);
    assert!(reached >= hairpin.from - 20.0, "the hairpin was not reached: {reached}");
    for _ in 0..300 {
        raw(&mut w, &pad(0.0, 0.8));
        assert!(w.stage(0).is_some(), "out of the stage by driving straight on at a bend");
    }
    let cut = w.stage(0).unwrap();
    eprintln!("cut: {:.0} m past where the hairpin begins, {:.0} m off the line", cut.along + ARCH - hairpin.from, cut.off);
    assert!(cut.off > 4.0, "the car was never off the line: {cut:?}");
    let line = w.stage_road("hatcher-pass").unwrap().course.line.clone();
    let (_, best, _) = through(&line.points, &mut w, 17.0, 120 * 330);
    assert!(best.is_some(), "the stage did not go on after the cut bend");
}

#[test]
fn back_through_the_start_arch_and_through_it_again_the_clock_begins_again() {
    let (mut w, line) = rolling(FIRST, Which::Rally, 14.0);
    let mut guest = Guest::new(Device::Pad, line, 20.0);
    while w.stage(0).is_none_or(|s| s.along < 40.0) {
        frame(&mut w, &mut guest);
    }
    stop(&mut w);
    for _ in 0..120 * 20 {
        raw(&mut w, &pad(0.0, -1.0));
        if w.stage(0).is_none() {
            break;
        }
    }
    assert!(w.stage(0).is_none(), "back through the arch, and still in it");
    // On back a little further, still facing up the road, and then through the arch again.
    for _ in 0..120 * 2 {
        raw(&mut w, &pad(0.0, -1.0));
    }
    stop(&mut w);
    assert!(w.stage(0).is_none());
    for k in 0..120 * 14 {
        raw(&mut w, &if k < 60 { pad(0.0, 0.3) } else { pad(0.0, 0.6) });
        if let Some(s) = w.stage(0) {
            assert!(s.seconds < 0.5, "the clock did not begin again: {:.1} s", s.seconds);
            assert_eq!(s.name, FIRST);
            return;
        }
    }
    panic!("the arch was not gone through again at {:.0} {:.0}", w.car.pos.x, w.car.pos.z);
}

#[test]
fn times_are_kept_for_each_stage_and_car_old_records_are_read_and_the_map_shows_the_way() {
    let (mut w, line) = rolling(FIRST, Which::Rally, 6.0);
    let (_, first, _) = through(&line, &mut w, 30.0, 120 * 200);
    let first = first.expect("finished once");
    let saved = w.take_save().expect("a record is kept after a best time");
    assert_eq!(saved.stages.time(0, Which::Rally), Some((first / DT).round() as u32));
    assert!(saved.stages.ghosts.iter().any(|g| g.0 == 0), "the rally car's run is kept to be played again");
    // A record from before any stage was in it still reads, and so does one with a damaged line.
    let old = DriveSave::read(b"drive-at -36000 -27000 1.2\ndrive-car truck 0.9 0.1\n");
    assert!(old.has_saved && old.stages == Default::default());
    let text = format!("{}drive-stage potter-marsh rally notanumber\ndrive-ghost bird-creek truck AAAA\n", saved.write());
    let again = DriveSave::read(text.as_bytes());
    assert_eq!(again.stages, saved.stages);

    // From where the drive begins, the way is laid to the nearest start, with its best time on the map.
    let mut w = Wheels::free_drive(&*LAND, Some(&again));
    assert_eq!(w.stage_best(FIRST, Which::Rally), Some(first));
    let starts = w.stage_starts();
    assert_eq!(starts.len(), NAMES.len(), "every stage is on the map with its best time");
    assert_eq!(starts.iter().find(|(name, _, _)| *name == FIRST).unwrap().2, Some(first));
    assert!(w.guide_to_rally(&*LAND), "no stage to guide to");
    let potter = starts.iter().find(|(name, _, _)| *name == FIRST).unwrap().1;
    let end = w.guide_end().expect("the way is laid");
    assert!(apart(end, potter) < 60.0, "the way was laid to {end:?}, not to {potter:?}");

    // A slower go does not take its place, and the best run is not still driving after the finish.
    let (mut slow, line) = rolling_from(FIRST, Which::Rally, 6.0, &again);
    let (_, second, _) = through(&line, &mut slow, 20.0, 120 * 260);
    let second = second.expect("finished again");
    eprintln!("first {first:.1} s, then with the best run beside, a slower go at {second:.1} s");
    assert!(second > first && slow.stage_best(FIRST, Which::Rally) == Some(first), "{second} replaced {first}");
    assert!(!slow.stage_has_ghost(0));

    // Once it has been driven, the way is laid to the next nearest, not back to it.
    let (mut driven, line) = rolling(FIRST, Which::Truck, 6.0);
    through(&line, &mut driven, 30.0, 120 * 200);
    let here = [driven.car.pos.x, driven.car.pos.z];
    assert!(driven.guide_to_rally(&*LAND));
    let end = driven.guide_end().expect("the way is laid");
    let next = starts.iter().filter(|(name, _, _)| *name != FIRST).min_by(|a, b| apart(a.1, here).total_cmp(&apart(b.1, here))).unwrap().1;
    assert!(apart(end, next) < 60.0, "the way was laid to {end:?}: not the next nearest start {next:?}, {:.0} m from the one just driven", apart(end, potter));
}

#[test]
fn two_players_each_on_their_own_clock_in_different_stages() {
    let (mut w, line) = rolling("indian-valley", Which::Rally, 6.0);
    let other = w.stage_road("bird-creek").unwrap().course.line.clone();
    let (at, heading) = other.at(0.0);
    w.add_second_player(&*LAND);
    w.stand_second(at, heading, &*LAND);
    let mut mine = Guest::new(Device::Pad, along(&line), 17.0);
    let mut theirs = Guest::new(Device::Pad, along(&other.points), 17.0);
    let mut proxy = Wheels::free_drive(&*LAND, None);
    let (mut ticks, mut mixed, mut own, mut entered) = (0, false, false, false);
    let mut party: [Option<DeviceInput>; 4] = Default::default();
    while ticks < 120 * 240 && !(entered && w.stage(0).is_none()) {
        entered |= w.stage(0).is_some();
        proxy.car = w.companion().unwrap().car.clone();
        party[0] = Some(mine.input(&w));
        party[1] = Some(theirs.input(&proxy));
        w.read_all(&party, 1920.0, None, &*LAND, DT);
        w.tick(&*LAND, None, &[]);
        ticks += 1;
        let (a, b) = (w.stage(0), w.stage(1));
        mixed |= a.is_some() != b.is_some();
        own |= match (a, b) {
            (Some(a), Some(b)) => a.name == "indian-valley" && b.name == "bird-creek" && (a.seconds - b.seconds).abs() > 0.5,
            _ => false,
        };
    }
    assert!(mixed && own, "the two drivers were not each on their own clock in their own stage: {mixed} {own}");
    assert!(w.stage_best("indian-valley", Which::Rally).is_some(), "the first driver's time was not kept");
    assert!(w.stage_best("indian-valley", Which::Tourer).is_none() && w.stage_best("bird-creek", Which::Rally).is_none(), "a time was kept for the wrong driver's car");
}

#[test]
fn the_menus_rally_is_free_drive_rolling_up_to_hatcher_pass_with_the_times_that_were_kept() {
    let mut kept = guns_app::career::Career::default();
    kept.quicker(Go::Rally, 123.4);
    let career = format!("begun yes\nover alaska-drive\n{}", kept.write());
    let mut app = App::new(Box::new(LAND.clone()), career.as_bytes(), false);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &pad);
    app.fly_to(Go::Rally, &pad);
    let w = app.driving().expect("driving in Free Drive");
    assert!(app.rally().is_none(), "the old rally was started");
    assert_eq!(w.which, Which::Rally);
    let ([x, _, z], heading) = w.stage_road("hatcher-pass").unwrap().arches()[0];
    let short = apart([w.car.pos.x, w.car.pos.z], [x, z]);

    assert!((short - 150.0).abs() < 20.0, "{short:.0} m before the arch");
    assert!(w.car.speed() > 5.0, "not rolling");
    assert!(wrap_pi(w.car.att.forward().heading() - heading).abs() < 0.6, "facing {:?}, not up the road", w.car.att.forward().heading());
    assert!((w.stage_best("hatcher-pass", Which::Rally).unwrap_or(0.0) - 123.4).abs() < 0.05);
    let places = along(&w.stage_road("hatcher-pass").unwrap().course.line.points[..80]);
    let mut guest = Guest::new(Device::Pad, places, 12.0);
    let mut frames = 0;
    for i in 1..60 * 45 {
        let input = guest.input(app.driving().unwrap());
        app.advance(i as f64 / 60.0, &input);
        frames = i;
        if app.driving().unwrap().stage(0).is_some() {
            break;
        }
    }
    eprintln!("the menu's rally: through the arch after {:.1} s of rolling", frames as f64 / 60.0);
    let w = app.driving().unwrap();
    assert!(w.stage(0).is_some(), "the arch was not gone through: {:.0} m short", apart([w.car.pos.x, w.car.pos.z], [x, z]));
    assert!(app.rally().is_none());
}

/// Hatcher Pass has road behind its arch for the menu's rally to roll up along, and a stage that begins where its road leaves
/// another has a sign on that road at the junction before it. How much road there is behind each arch is printed: a stage may begin at its junction.
#[test]
fn hatcher_has_road_behind_its_arch_and_every_loose_stage_a_sign_at_its_junction() {
    let w = Wheels::free_drive(&*LAND, None);
    for (name, _, _) in w.stage_starts() {
        let room = [300.0, 150.0, 60.0, 30.0].into_iter().filter(|back| w.stage_approach(name, *back, &*LAND).is_some()).max_by(|a, b| a.total_cmp(b));
        let sign = w.stage_junction(name);
        eprintln!("{name:14} before the arch at least {room:?} m of road; sign at the junction {sign:?}");
        if name == "hatcher-pass" {
            assert!(room.is_some_and(|r| r >= 150.0), "{name}: nowhere to stand before the arch");
        }
        // A stage that begins where its road leaves another has a sign there. One that begins midway along a long road,
        // as Hatcher Pass does, has only the flags that lead in.
        if matches!(name, "indian-valley" | "bird-creek" | "above-girdwood") {
            assert!(sign.is_some(), "{name}: no sign at the junction");
        }
    }
}

/// NEAR="east north": the ways near a place.
#[test]
#[ignore]
fn near() {
    let roads = &LAND.built().unwrap().roads;
    let v: Vec<f64> = std::env::var("NEAR").unwrap().split_whitespace().map(|w| w.parse().unwrap()).collect();
    for w in roads.near([v[0], v[1]], 45.0) {
        let way = &roads.ways[w];
        let (a, _) = roads.along(w, 0.0);
        let (c, _) = roads.along(w, way.length);
        eprintln!("{} {:?} w{:.0} {:?} {}m one-way {} {:?} -> {:?}", w, way.kind, way.width, way.surface, way.length as i32, way.one_way, a.map(|x| x as i32), c.map(|x| x as i32));
        for node in [way.from, way.to] {
            for other in roads.at(node) {
                let o = &roads.ways[*other as usize];
                eprintln!("    at node {node}: {} {:?} {:?} {}m {}", other, o.kind, o.surface, o.length as i32, if o.tunnel { "tunnel" } else { "" });
            }
        }
    }
}

/// ROUTE="e n e n ...": the ways a line through these places goes along.
#[test]
#[ignore]
fn route() {
    let roads = &LAND.built().unwrap().roads;
    let v: Vec<f64> = std::env::var("ROUTE").unwrap().split_whitespace().map(|w| w.parse().unwrap()).collect();
    let through: Vec<[f64; 2]> = v.chunks(2).map(|c| [c[0], c[1]]).collect();
    let text = format!("title: TRY\nfor: rally\nline: gravel\n{}gates: 300\nwide: 24\npar: 90\n", through.iter().map(|p| format!("through: {} {}\n", p[0], p[1])).collect::<String>());
    let line = guns_app::course::Course::lay(&guns_app::course::Plan::read(&text).unwrap(), &*LAND).unwrap_or_else(|e| panic!("{e}")).line;
    let (mut last, mut seen) = (usize::MAX, Vec::new());
    for (k, p) in line.points.iter().enumerate() {
        if let Some(w) = roads.near(*p, 8.0).into_iter().min_by(|a, b| roads.away(*a, *p).total_cmp(&roads.away(*b, *p))) && w != last && !seen.contains(&(w, k)) {
            seen.push((w, k));
            last = w;
            let way = &roads.ways[w];
            eprintln!("  {:5} m: way {w} {:?} w{:.0} {:?} {}m", k * 4, way.kind, way.width, way.surface, way.length as i32);
        }
    }
    eprintln!("  {:.0} m in all", line.length());
}
