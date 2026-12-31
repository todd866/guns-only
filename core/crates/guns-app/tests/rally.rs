//! The rally stage on the real road, by script: every kind of hand, better and worse.

use guns_app::course::bends::{Note, What, degrees};
use guns_app::course::{self, Course, check};
use guns_app::rally::guest::{Guest, SKILLS, Skill};
use guns_app::rally::{CARE, Rally, Stage};
use guns_app::wheels::under::Near;
use guns_app::{Land, Terrain};
use guns_core::math::sq;
use guns_core::{Device, v3};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::cell::Cell;
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

/// Every kind of control: a pad with a stick, a pad with a cross and triggers that are only on or off, keys, the television's
/// remote held sideways, and a telephone.
const HANDS: [(&str, Device, bool); 5] = [("pad", Device::Pad, false), ("on or off", Device::Pad, true), ("keys", Device::Keyboard, false), ("remote", Device::Remote, false), ("phone", Device::Touch, false)];

/// Drives until it is over. Nothing if seven minutes are gone first.
fn drive(mut r: Rally, device: Device, digital: bool, skill: Skill, mut see: impl FnMut(&Rally)) -> Option<Rally> {
    let mut guest = Guest::new(device, skill);
    guest.digital = digital;
    for _ in 0..60 * 420 {
        let input = guest.input(&r);
        r.rest();
        assert!(r.read(&input, 1920.0, 1.0 / 60.0).is_empty(), "he asked for a menu");
        r.tick(&*LAND);
        r.tick(&*LAND);
        see(&r);
        if r.finish.is_some() {
            return Some(r);
        }
    }
    None
}

#[test]
fn the_notes_of_the_road() {
    let stage = Stage::new(Course::lay(&course::find("hatcher-pass").unwrap(), &*LAND).unwrap(), &*LAND);
    let line = &stage.course.line;
    println!("{:.0} m, {:.0} m up to {:.0}", line.length(), line.heights[0], line.heights.iter().copied().fold(0.0, f64::max));
    for n in &stage.notes {
        println!("{n}  {:.0} degrees", degrees(line, n));
    }
    assert!((3_000.0..6_000.0).contains(&line.length()));
    let mut told = check::all(&*LAND, None);
    told.retain(|(_, wrong, _)| !wrong.is_empty());
    assert!(told.is_empty(), "{told:#?}");
}

#[test]
fn every_hand_gets_there_and_the_better_the_sooner() {
    for (name, device, digital) in HANDS {
        let once = |skill: Skill| -> (f64, u32, u32, f64, f64, f64) {
            let (far, fast, most, air, slides, ticks) = (Cell::new(0.0f64), Cell::new(0.0f64), Cell::new(0.0f64), Cell::new(0i32), Cell::new(0.0f64), Cell::new(0.0f64));
            let r = drive(Rally::new(&*LAND).unwrap(), device, digital, skill, |r| {
                far.set(r.own.along.max(far.get()));
                let car = &r.own.wheels.car;
                let slide = guns_core::math::wrap_pi(car.att.forward().heading() - car.vel.heading()).abs().to_degrees();
                // A few mm of rollback on the start grade has no meaningful
                // course over ground. Still catch any reversal at road speed.
                assert!(car.vel.flat().length()<4. || slide<90., "reversal at {} m",r.own.along);
                let slide = if car.vel.flat().length()<1. { 0. } else { slide };
                slides.set(slides.get() + f64::from(u8::from(slide > 12.0)));
                most.set(most.get().max(slide));
                fast.set(fast.get().max(car.vel.length()));
                ticks.set(ticks.get() + 1.0);
                air.set(air.get() + i32::from(car.wheels.iter().all(|w| w.load == 0.0)));
            }).unwrap_or_else(|| panic!("{name}: {device:?} {} did not finish in seven minutes, furthest {:.0} m", skill.name, far.get()));
            println!("{name:<10} {:<12} {:>6.1} s, {} put back, {:.0} m/s at most, sliding {:.0} % of it, nose {:.0} deg off its way at most, {:.1} s in the air", skill.name, r.own.run.clock(), r.own.run.mistakes, fast.get(), 100.0 * slides.get() / ticks.get(), most.get(), f64::from(air.get()) / 60.0);
            (r.own.run.clock(), r.own.run.mistakes, r.own.run.splits.iter().copied().fold(0u32, u32::wrapping_add), fast.get(), most.get(), f64::from(air.get()))
        };
        let times = SKILLS.map(|skill| {
            let drive = once(skill);
            // The same hands give the same drive, to the tick.
            assert_eq!(drive, once(skill), "{name}: {}", skill.name);
            let (first, backs, ..) = drive;
            assert!((150.0..=240.0).contains(&first), "{name}: {} takes {first:.1} s", skill.name);
            assert_eq!(backs, 0, "{name}: {} needed recovery", skill.name);
            first
        });
        assert!(times[0] > times[1] && times[1] > times[2], "{name}: {times:?}");
    }
}

/// On a real drive, every bend that has to be slowed for is being read out before the slowing has to begin, and stays up until
/// the car is in it: by the pace of whoever reads them ([`CARE`]), for somebody careful.
#[test]
fn every_bend_is_called_before_it_has_to_be_braked_for() {
    let stage = Stage::new(Course::lay(&course::find("hatcher-pass").unwrap(), &*LAND).unwrap(), &*LAND);
    let bends: Vec<(f64, f64, f64, f64)> = stage.notes.iter().filter(|n| n.what != What::Crest).map(|n| (n.from, n.to, n.speed(CARE.sideways), 0.0)).collect();
    assert!(bends.len() >= 15, "{}", bends.len());
    let (mut braked, mut slowed) = (0, vec![false; bends.len()]);
    for (name, device, digital) in HANDS {
        for skill in SKILLS {
            let mut late = Vec::new();
            let r = drive(Rally::new(&*LAND).unwrap(), device, digital, skill, |r| {
                let (car, along, notes) = (&r.own.wheels.car, r.own.along, r.notes());
                // Standing still before the start, or just set back, nothing has to be slowed for yet.
                if car.speed() < 2.0 || r.own.run.since < 1.0 {
                    return;
                }
                for (k, (from, to, round, _)) in bends.iter().enumerate() {
                    let (from, to) = (*from, *to);
                    if along > from + 2.0 || from < along {
                        continue;
                    }
                    // From this place the foot has to be on the brake, allowing time to read the call first.
                    let must = (sq(car.speed()) - sq(*round)) / (2.0 * CARE.slows) + car.speed() * (CARE.reads - 0.15);
                    if from - along > must {
                        continue;
                    }
                    (braked, slowed[k]) = (braked + 1, true);
                    if !notes.iter().any(|n| n.from == from && n.to == to) && late.len() < 4 {
                        late.push(format!("{:.1} m and {:.0} m/s: a bend at {from:.0} m is {:.0} m ahead and not up; up are {:?}", along, car.speed(), from - along, notes.iter().map(Note::words).collect::<Vec<_>>()));
                    }
                }
            });
            let _ = r;
            assert!(late.is_empty(), "{name}, {}:\n  {}", skill.name, late.join("\n  "));
        }
    }
    assert!(slowed.iter().filter(|s| **s).count() >= 12, "{} of {} bends were ever slowed for", slowed.iter().filter(|s| **s).count(), slowed.len());
    println!("{} of {} bends are slowed for on these drives, and each was called before the slowing had to begin", slowed.iter().filter(|s| **s).count(), slowed.len());
}

/// What the car did in the ten seconds before it is put back, for whoever wants to know why: where it is, how fast, what each
/// wheel stands on and what each tyre pushes. `RALLY_HANDS` and `RALLY_SKILL` choose one of each, counted from nought.
#[test]
#[ignore = "a survey, to be read"]
fn where_he_sticks() {
    let chosen = |what: &str| std::env::var(what).ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let (name, device, digital) = HANDS[chosen("RALLY_HANDS")];
    println!("{name}, {device:?}, digital {digital}, {}", SKILLS[chosen("RALLY_SKILL")].name);
    let say = |r: &Rally| {
        let (car, line, near) = (&r.own.wheels.car, &r.stage.course.line, &r.own.wheels.near);
        let (fwd, right, up) = (car.att.forward(), car.att.right(), car.att.up());
        let high = car.floor().y;
        let nose = guns_core::math::wrap_pi(fwd.heading() - line.at(r.own.along).1).to_degrees();
        let wheels: Vec<String> = car.wheels.iter().map(|w| {
            let under = near.footing([w.at.x, w.at.z], high, &*LAND, None);
            let lean = 100.0 * under.normal.dot(right) / under.normal.y;
            format!("{:>5.0}N {:+5.0}/{:+5.0} ask {:.2} slip {:>4.1} {} lean {:+.0}", w.load, w.push.dot(fwd), w.push.dot(right), w.asked, w.slips, if near.road([w.at.x, w.at.z]).is_some() { "on " } else { "OFF" }, lean)
        }).collect();
        format!("{:>6.2} s {:>6.1} m off {:+.2}/{:.1} v {:>4.1} side {:+.2} nose {:+.0} spin {:+.2} wheel {:+.2} foot {:.2} up {:.2} | {}", r.own.run.clock(), r.own.along, r.own.off, 0.5 * line.wide(r.own.along), car.speed(), car.vel.dot(right), nose, car.spin.dot(up), car.steer, car.push, up.y, wheels.join(" | "))
    };
    // The last ten seconds, a line for each picture.
    let mut lines: std::collections::VecDeque<(f64, String)> = Default::default();
    let (mut mistakes, mut farthest, mut told) = (0, 0.0f64, 0);
    let _ = drive(Rally::new(&*LAND).unwrap(), device, digital, SKILLS[chosen("RALLY_SKILL")], |r| {
        if r.own.run.mistakes != mistakes && lines.len() > 60 {
            mistakes = r.own.run.mistakes;
            let was = lines.back().map_or(0.0, |l| l.0);
            if was > farthest {
                (farthest, told) = (was, told + 1);
            }
            if told <= 4 || told <= 12 && r.own.along > farthest - 1.0 {
                println!("\nput back to {:.1} m, from {:.1} m (mistake {mistakes}):", r.own.along, was);
                for (k, l) in lines.iter().enumerate() {
                    if k % 15 == 0 || k + 12 >= lines.len() { println!("{}", l.1); }
                }
                println!("now: {}", say(r));
            }
            lines.clear();
        }
        lines.push_back((r.own.along, say(r)));
        while lines.len() > 600 { lines.pop_front(); }
    });
    println!("\nfinished: {mistakes} mistakes, furthest {:.0} m", farthest);
}

/// Every kind of hand and every driver on the stage, one line each, with where each was put back: a survey, to be read.
#[test]
#[ignore = "a survey, to be read"]
fn how_each_one_gets_on() {
    for (name, device, digital) in HANDS {
        for skill in SKILLS {
            let (mut far, mut backs, mut quick) = (0.0f64, Vec::new(), 0.0f64);
            let r = drive(Rally::new(&*LAND).unwrap(), device, digital, skill, |r| {
                let car = &r.own.wheels.car;
                if r.own.run.mistakes as usize != backs.len() && r.own.run.mistakes != 0 {
                    backs.push(format!("{:.0}", r.own.run.kept()));
                }
                far = far.max(r.own.along);
                if r.waits <= 0.0 { quick = quick.max(car.speed()); }
            });
            let said = format!("{name:<10} {:<12}", skill.name);
            match r {
                Some(r) => println!("{said} {:>6.1} s, {} put back {:?}, {:.0} m/s at most", r.own.run.clock(), r.own.run.mistakes, backs, quick),
                None => println!("{said} not in seven minutes, put back {:?}, furthest {:.0} m, {:.0} m/s at most", backs, far, quick),
            }
        }
    }
}

/// The surface that wheels find along the stage and across it, metre by metre: where it is not smooth, and how much it stands
/// over the ground. A survey, to be read.
#[test]
#[ignore = "a survey, to be read"]
fn the_surface_under_the_wheels() {
    let stage = Stage::new(Course::lay(&course::find("hatcher-pass").unwrap(), &*LAND).unwrap(), &*LAND);
    let line = &stage.course.line;
    let mut near = Near::default();
    let mut heights: Vec<[f64; 5]> = Vec::new();
    let mut on_road = Vec::new();
    let mut packed = 0;
    let mut loose = 0;
    for m in 0..=(line.length() as usize) {
        let ([x, z], h) = line.at(m as f64);
        let (s, c) = guns_core::math::sin_cos(h);
        near.look(v3(x, 0.0, z), &*LAND);
        on_road.push(near.road([x,z]).is_some());
        for i in -12..=12 {
            let r = i as f64 * 0.25;
            let foot = near.footing([x+c*r,z-s*r],line.height(m as f64),&*LAND,None);
            if (foot.grip-0.76).abs() < 1e-8 { packed += 1; }
            if (foot.grip-0.65).abs() < 1e-8 { loose += 1; }
        }
        heights.push([-4.0, -2.0, 0.0, 2.0, 4.0].map(|r| near.footing([x + c * r, z - s * r], line.height(m as f64), &*LAND, None).height));
    }
    println!("{packed} packed and {loose} loose gravel samples over {} metres", heights.len());
    let ground: Vec<f64> = (0..=line.length() as usize).map(|m| line.height(m as f64)).collect();
    let centre = heights.windows(3).map(|h| (h[0][2]-2.*h[1][2]+h[2][2]).abs());
    println!("{} centre kinks above 12 cm", centre.filter(|d| *d>0.12).count());
    let (mut kinks, mut leans) = (0, 0);
    let mut over = 0.0f64;
    for m in 30..heights.len() - 1 {
        for r in [0, 2, 4] {
            let step = heights[m - 1][r] - 2.0 * heights[m][r] + heights[m + 1][r];
            if step.abs() > 0.12 && kinks < 60 {
                kinks += 1;
                println!("{:>5} m, {:+.0} m out: surface turns {:+.2} m over a metre each way; {:.2} {:.2} {:.2} {:.2} {:.2}; ground {:.2}; {}", m, [-4.0, 0.0, 4.0][r / 2], step, heights[m][0], heights[m][1], heights[m][2], heights[m][3], heights[m][4], ground[m], if on_road[m] { "on a road" } else { "off the road" });
            }
        }
        let lean = heights[m][3] - heights[m][1];
        if lean.abs() > 0.03 && leans < 30 {
            leans += 1;
            println!("{:>5} m: not level, {lean:+.2} m between 2 m out each way", m);
        }
        over = over.max(heights[m][2] - ground[m]);
        if m % 200 == 0 {
            println!("{:>5} m: {:.2} m over the ground, ground {:.0}", m, heights[m][2] - ground[m], ground[m]);
        }
    }
    println!("{kinks} turns shown, {leans} not level shown, at most {:.2} m over the ground", over);
    for m in [200, 800, 1410, 1900, 2446, 3000].into_iter().filter(|&m| m < heights.len()) {
        // Ground across the road, and along it: what the land itself makes of the road.
        let ([x, z], h) = line.at(m as f64);
        let (s, c) = guns_core::math::sin_cos(h);
        println!("\n{m} m, across (east-north offsets from the middle; height above the middle's ground):");
        for r in [-36.0, -24.0, -15.0, -10.0, -6.0, -3.4, 0.0, 3.4, 6.0, 10.0, 15.0, 24.0, 36.0] {
            println!("  {r:+6.1}: {}", LAND.height(x + c * r, z - s * r) - line.height(m as f64));
        }
        print!("  along:");
        for d in [-30.0, -20.0, -14.0, -7.0, 0.0, 7.0, 14.0, 20.0, 30.0] {
            let (q, _) = line.at(m as f64 + d);
            print!(" {:+.2}", LAND.height(q[0], q[1]) - line.height(m as f64));
        }
        println!("\n  wheels' surface: {}", heights[m].iter().map(|h| format!("{:+.2}", h - line.height(m as f64))).collect::<Vec<_>>().join(" "));
    }
    println!("{kinks} kinks shown, at most {:.2} m over the ground", over);
}

/// How the road lies, for whoever chooses one: how steep it is along and across.
#[test]
#[ignore = "a survey, to be read"]
fn how_the_road_lies() {
    let stage = Stage::new(Course::lay(&course::find("hatcher-pass").unwrap(), &*LAND).unwrap(), &*LAND);
    let line = &stage.course.line;
    if std::env::var("RALLY_PLACES").is_ok() {
        for m in [530.0, 1_334.0, 2_446.0, 3_560.0, 3_575.0, 3_590.0, 3_630.0] {
            println!("{m:>6.0} m: through: {:.0} {:.0}", line.at(m).0[0], line.at(m).0[1]);
        }
        return;
    }
    for k in 0..(line.length() / 10.0) as usize {
        let m = 10.0 * k as f64;
        let ([x, z], h) = line.at(m);
        let (s, c) = guns_core::math::sin_cos(h);
        let side = |r: f64| LAND.height(x + c * r, z - s * r);
        let (climb, lean) = ((line.height(m + 5.0) - line.height((m - 5.0).max(0.0))) / 10.0, (side(3.0) - side(-3.0)) / 6.0);
        let bump = (line.height(m + 8.0) + line.height((m - 8.0).max(0.0)) - 2.0 * line.height(m)) / 64.0;
        if climb.abs() > 0.15 || lean.abs() > 0.12 || bump.abs() > 0.012 {
            println!("{m:>5.0} m: climbs {:>4.0} %, leans {:>4.0} % to the {}, bends {bump:.3}; 8 m right {:.1}, left {:.1}", 100.0 * climb, 100.0 * lean.abs(), if lean < 0.0 { "right" } else { "left" }, side(8.0) - side(0.0), side(-8.0) - side(0.0));
        }
    }
}

/// The novice remote driver used to respawn on this grade indefinitely.
#[test]
fn remote_pulls_away_from_a_standing_start_on_hatcher_pass() {
    use guns_app::rally::hands::{Hands, pedals};
    use guns_core::{DeviceInput, button};
    let mut r = Rally::new(&*LAND).unwrap();
    let input = DeviceInput { device: Device::Remote as u32, ..Default::default() };
    let mut hands = Hands::default();
    for start in [834.5,835.,835.31,835.5,836.,837.] {
        let line = &r.stage.course.line;
        let (at, heading) = line.at(start);
        let w = &mut r.own.wheels;
        w.stand(at, heading, &*LAND);
        hands = Hands::default();
        hands.read(&input);
        for _ in 0..360 {
            let p = pedals(hands.hold(w.car.speed(), 9.));
            w.go(&p, &*LAND, None, &[]);
        }
        let (along, off) = line.nearest([w.car.pos.x, w.car.pos.z], start, 30.);
        assert!(along > start + 2. && off.abs() < 3., "start {start} along {along} off {off}");
    }

    // A brake request cancels any pending launch help immediately.
    for _ in 0..150 {
        hands.hold(0., 9.);
    }
    assert!(pedals(hands.hold(0., 9.)).go > 0.55);
    hands.read(&DeviceInput { buttons: button::PLAY_PAUSE, ..input });
    assert!(pedals(hands.hold(0., 9.)).go < 0.);
    hands.read(&input);
    assert!(pedals(hands.hold(0., 9.)).go <= 0.33);
}

#[test]
fn remote_boost_yields_before_turn_in_while_thumb_is_off_the_ring() {
    use guns_app::rally::hands::{Hands, pedals};
    use guns_core::{DeviceInput, button};
    let mut hands = Hands::default();
    let input = DeviceInput { device: Device::Remote as u32, ..Default::default() };
    hands.read(&DeviceInput { pressed: button::CLICK, ..input });
    assert!(pedals(hands.hold(18., 24.)).go > 0.95);
    hands.read(&input);
    let slow = pedals(hands.hold(18., 15.));
    assert_eq!(slow.steer, 0.);
    assert!(slow.go < -0.5 && !slow.handbrake);
    assert_eq!(hands.full, 0.);
    assert!(pedals(hands.hold(15., 15.)).go.abs() < 0.01);
}

#[test]
fn remote_yields_boost_on_either_shoulder_or_a_sideways_slide() {
    use guns_core::{DeviceInput,button};
    for (edge,side) in [(0.,0.),(1.,0.),(-1.,0.),(0.,4.),(0.,-4.)] {
        let mut r=Rally::new(&*LAND).unwrap();
        r.waits=0.;
        let half=r.stage.course.line.wide(r.own.along)*0.5;
        assert!(half>1.);
        r.own.off=edge*half;
        let car=&mut r.own.wheels.car;
        car.vel=car.att.forward()*6.+car.att.right()*side;
        r.hands.read(&DeviceInput { device:Device::Remote as u32, pressed:button::CLICK, ..Default::default() });
        assert!(r.hands.full>0.);
        r.tick(&*LAND);
        assert_eq!(r.hands.full>0.,edge==0. && side==0.,"edge {edge} side {side}");
    }
}

#[test]
fn remote_reads_outward_drift_even_without_tyre_slip() {
    use guns_core::{DeviceInput,button,Quat};
    for side in [-1.,1.] {
        for leaving in [false,true] {
            let mut r=Rally::new(&*LAND).unwrap();
            r.waits=0.;
            let line=&r.stage.course.line;
            let half=0.5*line.wide(r.own.along);
            r.own.off=side*(half-1.);
            let heading=line.at(r.own.along).1 + side*if leaving { 0.35 } else { -0.35 };
            let car=&mut r.own.wheels.car;
            car.att=Quat::from_heading_pitch_bank(heading,0.,0.);
            car.vel=car.att.forward()*7.;
            r.hands.read(&DeviceInput { device:Device::Remote as u32, pressed:button::CLICK, ..Default::default() });
            r.tick(&*LAND);
            assert_eq!(r.hands.full==0.,leaving,"side {side}");
        }
    }
}

#[test]
fn a_first_rally_starts_with_lights_and_controls_on_request() {
    use guns_app::{App, Page};
    use guns_core::{DeviceInput, button};
    let mut app = App::new(Box::new((*LAND).clone()), b"begun yes\nover alaska-rally\nabout cockpit\n", false);
    let screen = (1920,1080);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.set_shape(screen);
    app.advance(0., &pad);
    app.start_old_rally(&pad);
    for i in 1..=60 { app.advance(f64::from(i)/60.,&pad); }
    assert!(app.rally().unwrap().inside);
    let start = app.overlay(screen);
    assert!(!start.is_empty());
    assert!(start.bounds()[3] < 170., "countdown must clear the rear-view mirror");
    assert_eq!(start.text_bounds(),[0.;4], "the cockpit start has no instructions over the road");
    assert_eq!(app.diagram_view().alpha, 0.);
    let press = |b| DeviceInput { buttons:b, pressed:b, ..pad };
    app.advance(1.02,&press(button::L3));
    assert_eq!(app.diagram_view().alpha,1.);
    assert!(app.overlay(screen).mark() > start.mark());
    assert_eq!(app.overlay(screen).text_bounds(),[0.;4]);
    use guns_app::diagram::PadSlot;
    let shown = app.diagram_mapped();
    for (slot, action) in [(PadSlot::Rt,"GO"), (PadSlot::Lt,"BRAKE"), (PadSlot::A,"HANDBRAKE"),
        (PadSlot::Y,"RESET"), (PadSlot::R3,"VIEW"), (PadSlot::RightStick,"LOOK"), (PadSlot::LeftStick,"STEER")] {
        assert_eq!(shown.pad[slot as usize].as_deref(),Some(action));
    }
    app.advance(1.04,&pad);
    app.advance(1.06,&press(button::L3));
    assert_eq!(app.diagram_view().alpha,0.);
    app.advance(1.08,&pad);
    app.advance(1.10,&press(button::OPTIONS));
    assert_eq!(app.page(),Page::Paused);
    // Nothing is on the road now: each control has its word beside it.
    let page = app.overlay(screen);
    for word in ["GO", "BRAKE", "STEER", "HANDBRAKE", "RESET", "VIEW", "LOOK"] {
        assert!(page.labels().iter().any(|(label, _)| label.as_str() == guns_app::words::shown(word)), "{word}: {:?}", page.labels());
    }
    app.advance(1.12,&pad);
    app.advance(1.14,&press(button::OPTIONS));
    assert_eq!(app.page(),Page::Flying);
    assert_eq!(app.overlay(screen).text_bounds(),[0.;4]);
    app.advance(1.16,&pad);
    app.advance(1.18,&press(button::MENU));
    assert_eq!(app.page(),Page::Paused);
    assert_eq!(app.diagram_view().alpha,1.);
}

#[test]
fn free_drive_keeps_the_guide_available_without_starting_with_it() {
    use guns_app::{App, Go};
    use guns_core::{DeviceInput, button};
    let mut app = App::new(Box::new((*LAND).clone()), b"begun yes\nover alaska-drive\n", false);
    let screen = (1920,1080);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.set_shape(screen);
    app.advance(0., &pad);
    app.fly_to(Go::Drive,&pad);
    for i in 1..=60 { app.advance(f64::from(i)/60.,&pad); }
    assert!(app.driving().unwrap().is_open_world());
    let clear = app.overlay(screen).mark();
    assert_eq!(app.diagram_view().alpha,0.);
    app.advance(1.02,&DeviceInput { buttons:button::L3, pressed:button::L3, ..pad });
    assert_eq!(app.diagram_view().alpha,1.);
    assert!(app.overlay(screen).mark() > clear + 100);
}

#[test]
fn handbrake_locks_the_rear_wheels_without_a_banner() {
    use guns_app::App;
    use guns_core::{DeviceInput, button};
    let mut app = App::new(Box::new((*LAND).clone()), b"begun yes\nover alaska-rally\nabout cockpit\n", false);
    let screen = (1920,1080);
    let mut pad = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.,1.], ..Default::default() };
    app.set_shape(screen);
    app.advance(0., &pad);
    app.start_old_rally(&pad);
    // Drive through both of the old 4.5 second tutorial slots.
    for frame in 1..=600 {
        pad.pressed = if frame == 390 { button::A } else { 0 };
        pad.buttons = if (390..410).contains(&frame) { button::A } else { 0 };
        app.advance(f64::from(frame)/60., &pad);
        if frame == 400 {
            let car = &app.rally().unwrap().own.wheels.car;
            assert!(car.speed() > 4.);
            assert!(car.wheels[2..].iter().all(|w| w.rim_speed == 0.));
        }
        if frame % 10 == 0 {
            let text = app.overlay(screen).text_bounds();
            assert!(text[3] < 360., "text over the road at frame {frame}: {text:?}");
        }
    }
}

#[test]
fn the_chase_camera_keeps_the_car_below_the_road_on_hatcher_pass() {
    let mut r = Rally::new(&*LAND).unwrap();
    r.inside = false;
    let mut guest = Guest::new(Device::Pad, guns_app::rally::guest::GOOD);
    let dt = 1. / 60.;
    let mut band = [1_f64, 0_f64];
    for frame in 1..=60 * 240 {
        let input = guest.input(&r);
        r.rest();
        assert!(r.read(&input, 1920., dt).is_empty());
        r.tick(&*LAND);
        r.tick(&*LAND);
        r.follow(1., dt);
        let camera = r.camera(&*LAND);
        let car = &r.own.wheels.car;
        // Project the centre of the cabin into the rendered frame.
        let cabin = car.floor() + car.att.up() * 0.85;
        let local = camera.att.unrotate(cabin - camera.eye);
        assert!(local.z > camera.near);
        let y = 0.5 - 0.5 * local.y / (local.z * guns_core::math::tan(0.5 * camera.fov_y));
        assert!((0.50..0.80).contains(&y), "frame {frame} at {} m, cabin {y}", r.own.along);
        band = [band[0].min(y), band[1].max(y)];
        if r.finish.is_some() {
            println!("{frame} frames, cabin height from top {band:?}");
            return;
        }
    }
    panic!("the driver did not reach the finish");
}

#[test]
fn remote_leaves_room_to_arrest_lateral_motion_before_the_verge() {
    use guns_core::{DeviceInput, button, Quat};
    for side in [-1., 1.] {
        for leaving in [false, true] {
            let mut r = Rally::new(&*LAND).unwrap();
            r.waits = 0.;
            let line = &r.stage.course.line;
            let half = 0.5 * line.wide(r.own.along);
            r.own.off = side * (half - 1.9);
            let heading = line.at(r.own.along).1 + side * if leaving { 0.20 } else { -0.20 };
            let car = &mut r.own.wheels.car;
            car.att = Quat::from_heading_pitch_bank(heading, 0., 0.);
            car.vel = car.att.forward() * 10.;
            r.hands.read(&DeviceInput { device: Device::Remote as u32, pressed: button::CLICK, ..Default::default() });
            r.tick(&*LAND);
            assert_eq!(r.hands.full == 0., leaving);
        }
    }
}

#[test]
fn a_pad_can_release_the_rear_axle_and_drive_out_of_the_pass_hairpin() {
    use guns_core::button;
    let mut stage = Rally::new(&*LAND).unwrap();
    let mut driver = Guest::new(Device::Pad, guns_app::rally::guest::GOOD);
    let mut start = None;
    let mut recovered = None;
    for frame in 0..60*100 {
        let mut input = driver.input(&stage);
        if stage.own.along >= 810. { start.get_or_insert(frame); }
        let age = start.map(|t|frame-t);
        if let Some(age) = age {
            if age < 15 {
                input.buttons |= button::A;
                input.triggers = [0.;2];
                input.left[0] = -0.68;
            } else {
                input.buttons &= !button::A;
            }
        }
        stage.rest();
        assert!(stage.read(&input,1920.,1./60.).is_empty());
        stage.tick(&*LAND);
        stage.tick(&*LAND);
        let car = &stage.own.wheels.car;
        let rear = &car.wheels[2..];
        if age == Some(14) {
            println!("locked {:.2} m/s yaw {:.2}",car.speed(),car.spin.y);
            assert!(car.speed() > 6. && rear.iter().all(|w|w.landing && w.rim_speed == 0.));
        }
        if let Some(t) = age.filter(|t|*t >= 15) {
            if t == 15 {
                assert!(rear.iter().all(|w| w.rim_speed > 0. && w.rim_speed < car.speed()));
            }
            if rear.iter().all(|w| !w.landing && w.rim_speed > 0. && w.load > 0.) {
                recovered.get_or_insert(t-14);
            }
            if stage.own.along > 910. {
                println!("recovered after {recovered:?} frames with {} resets",stage.own.run.mistakes);
                assert!(matches!(recovered,Some(1..=60)));
                assert_eq!(stage.own.run.mistakes,0);
                return;
            }
        }
    }
    panic!("failed to exit the hairpin");
}

#[test]
fn chevrons_face_the_approach_and_point_back_onto_the_road() {
    use guns_render::guns_life::Shape;
    let mut r = Rally::new(&*LAND).unwrap();
    let line = &r.stage.course.line;
    let mut seen = Vec::<guns_core::V3>::new();
    let mut busiest = 0;
    for m in (0..line.length() as usize).step_by(100) {
        let ([x,z],_) = line.at(m as f64);
        r.own.wheels.car.pos = v3(x,line.height(m as f64),z);
        let bodies = r.bodies();
        let mut count = 0;
        for b in bodies.iter().filter(|b| b.shape == Shape::Chevron) {
            count += 1;
            if seen.contains(&b.at) { continue; }
            let (along,off) = line.nearest([b.at.x,b.at.z],0.,line.length());
            let ([cx,cz],_) = line.at(along);
            let ([ax,az],_) = line.at(along-18.);
            let back = v3(ax-b.at.x,0.,az-b.at.z).unit();
            let inward = v3(cx-b.at.x,0.,cz-b.at.z).unit();
            println!("board {along:.1} offset {off:.1} inward {:.2}",b.turn.right().dot(inward));
            assert!(off.abs() >= line.wide(along)*0.5+1.);
            assert!(b.turn.forward().dot(back).abs() > 0.93);
            assert!(b.turn.right().dot(inward) > 0.3);
            assert!(seen.iter().all(|p| (b.at-*p).length() >= 7.));
            seen.push(b.at);
        }
        busiest = busiest.max(count);
    }
    println!("{} boards, at most {busiest} nearby",seen.len());
    assert!(busiest <= 48);
    for n in &r.stage.notes {
        if let What::Bend { right, sharp: course::bends::Sharp::Hairpin, .. } = n.what {
            let outside = seen.iter().filter(|p| {
                let (m,off) = line.nearest([p.x,p.z],0.,line.length());
                m >= n.from && m <= n.to && (off < 0.) == right
            }).count();
            assert!(outside >= 2,"{n} has {outside} markers");
        }
    }
}

#[test]
fn hard_braking_turn_on_gravel() {
    use guns_app::rally::hands::{Hands, pedals};
    use guns_core::{DeviceInput, button, V3};
    use guns_flight::car::{Car, Footing, Pedals, makes::RALLY};
    let gravel = |_,_| (Footing { grip: 0.66, soft: 0.03, ..Footing::paved(0.,V3::UP) },1.);
    for device in [Device::Remote,Device::Touch] {
        for side in [-1.,1.] {
            for speed in [12.,18.,26.] {
                let mut car = Car::new(&RALLY,[0.;2],0.,0.);
                for _ in 0..120 { car.step_on(&Pedals::default(),&gravel); }
                car.vel = V3::FORWARD * speed;
                let mut hands = Hands::default();
                let mut locked = 0;
                let mut slow = 0.;
                let mut peak = 0_f64;
                for i in 0..180 {
                    let mut input = DeviceInput { device: device as u32, ..Default::default() };
                    if i < 90 {
                        input.left[0] = side;
                        if device == Device::Remote { input.buttons = button::PLAY_PAUSE; }
                        else { input.triggers[0] = 1.; }
                    }
                    hands.rest();
                    hands.read(&input);
                    let p = pedals(hands.hold(car.speed(),speed));
                    if i < 90 { assert_eq!(p.go,-1., "lost service brake on tick {i}"); }
                    else { assert!(!p.handbrake); }
                    locked += usize::from(p.handbrake);
                    car.step_on(&p,&gravel);
                    peak = peak.max(car.spin.y.abs());
                    if i == 89 { slow = speed - car.vel.flat().length(); }
                }
                println!("{device:?} {side} {speed} locked {locked} slowed {slow:.2} peak {peak:.2} end yaw {:.2} forward {:.2}",car.spin.y,car.speed());
                if speed > 22. { assert_eq!(locked,0); } else { assert!((1..=24).contains(&locked)); }
                assert!(slow > 5. && (0.22..0.65).contains(&peak));
                assert!(car.spin.y.abs() < 0.2 && car.speed() > 4.);
                assert!(car.pos.x * f64::from(side) > 0.5);
            }
        }
    }
}

#[test]
fn hold_the_brake_into_the_pass_hairpin_and_drive_out() {
    use guns_core::{button, DeviceInput};
    for device in [Device::Remote,Device::Touch] {
        let mut r = Rally::new(&*LAND).unwrap();
        let mut driver = Guest::new(device, guns_app::rally::guest::GOOD);
        let mut start = None;
        let mut locks = 0;
        let mut recovered = false;
        let mut peak = 0_f64;
        let mut side = 0_f64;
        let mut tilt = 1_f64;
        for frame in 0..60*100 {
            let mut input = driver.input(&r);
            if r.own.along >= 810. { start.get_or_insert(frame); }
            let age = start.map(|t| frame-t);
            if age.is_some_and(|t| t < 25) {
                input = DeviceInput { device: device as u32, ..Default::default() };
                if device == Device::Remote { input.buttons = button::UP | button::PLAY_PAUSE; }
                else { input.left[0] = -1.; input.triggers[0] = 1.; }
            }
            r.rest();
            assert!(r.read(&input,1920.,1./60.).is_empty());
            for _ in 0..2 {
                r.tick(&*LAND);
                let car = &r.own.wheels.car;
                if let Some(t) = age {
                    peak = peak.max(car.spin.y.abs());
                    side = side.max(car.vel.dot(car.att.right()).abs());
                    tilt = tilt.min(car.att.up().y);
                    if t < 25 {
                        assert!(car.pressure > 0.);
                        if car.wheels[2..].iter().all(|w| w.rim_speed == 0.) { locks += 1; }
                    }
                    if t >= 25 && car.wheels[2..].iter().all(|w| !w.landing && w.rim_speed > 0. && w.load > 0.) {
                        recovered = true;
                    }
                }
            }
            if r.own.along > 910. { break; }
        }
        println!("{device:?} at {} m side {side:.2} upright {tilt:.2} peak yaw {peak:.2} locked {locks} ticks recovered {recovered} resets {}",r.own.along,r.own.run.mistakes);
        assert!(r.own.along > 910. && recovered && r.own.run.mistakes == 0);
        assert!((1..=24).contains(&locks));
        // Full lock at 6 m/s allows 6 * tan(0.60) / 2.54 ≈ 1.62 rad/s.
        // Also bound lateral motion and tilt so a slide or tip cannot pass.
        assert!(peak < 1.62 && side < 2.5 && tilt > 0.90);
        assert!(r.own.wheels.car.speed() > 15. && r.own.off.abs() < 2.);
    }
}

#[test]
fn left_foot_ghost_repeats_the_stage_through_the_hairpin() {
    use guns_app::course::tape::{Reel,Tape};
    use guns_app::rally::{Racer,guest::GOOD};
    let mut stage = Rally::new(&*LAND).unwrap();
    let mut guest = Guest::new(Device::Pad,GOOD);
    let mut overlap = 0;
    for _ in 0..60*300 {
        let mut input = guest.input(&stage);
        let car = &stage.own.wheels.car;
        if (720.0..880.0).contains(&stage.own.along) && car.speed() > 10. && input.triggers[0] > 0.12 {
            input.triggers[1] = 0.16;
        }
        stage.rest();
        stage.read(&input,1920.,1./60.);
        for _ in 0..2 {
            stage.tick(&*LAND);
            if input.triggers[0] > 0. && input.triggers[1] > 0. {
                let car = &stage.own.wheels.car;
                if car.pressure > 0.1 && car.push > 0.1 { overlap += 1; }
            }
            if stage.finish.is_some() { break; }
        }
        if stage.finish.is_some() { break; }
    }
    println!("simultaneous drive and braking for {overlap} ticks, {} resets, {:.2} s",stage.own.run.mistakes,stage.own.run.clock());
    assert!(overlap >= 12 && stage.own.run.mistakes == 0);
    let saved = stage.take_best().unwrap().write();
    let mut ghost = Racer::new(&stage.stage,&*LAND);
    let mut dual = 0;
    for held in Reel::new(Tape::read(&saved).unwrap()) {
        if held.levers[2] > 0 { dual += 1; }
        ghost.tick(held,&stage.stage,&*LAND);
    }
    assert!(dual >= overlap);
    assert_eq!(ghost.run.splits,stage.own.run.splits);
    assert_eq!(ghost.wheels.car,stage.own.wheels.car);
}

#[test]
fn left_foot_can_hold_the_car_still_and_release_cleanly() {
    use guns_app::rally::hands::{Hands,pedals};
    use guns_core::{DeviceInput,V3};
    use guns_flight::car::{Car,Footing,makes::RALLY};
    let flat = |_,_| Footing::paved(0.,V3::UP);
    let mut car = Car::new(&RALLY,[0.;2],0.,0.);
    let mut hands = Hands::default();
    let pad = |triggers| DeviceInput { device: Device::Pad as u32, triggers, ..Default::default() };
    hands.read(&pad([0.,1.]));
    for _ in 0..360 { car.step(&pedals(hands.hold(car.speed(),20.)),&flat); }
    assert!(car.speed()>10.);
    let entry = car.speed();
    let at = car.pos;
    hands.read(&pad([1.,1.]));
    let mut stopped = None;
    for i in 0..1200 {
        let p = pedals(hands.hold(car.speed(),20.));
        assert!(!p.reverse && p.brake == 1.);
        car.step(&p,&flat);
        if car.speed().abs() < 0.05 { stopped.get_or_insert(i); }
        if i > 600 { assert!(car.speed().abs()<0.05,"{}",car.speed()); }
    }
    println!("from {entry:.2} m/s stopped after {stopped:?} ticks in {:.2} m",(car.pos-at).length());
    assert!(stopped.is_some_and(|tick| tick<600));
    hands.read(&pad([0.,1.]));
    for _ in 0..120 { car.step(&pedals(hands.hold(car.speed(),20.)),&flat); }
    assert!(car.speed()>3. && car.pressure==0.);
}

#[test]
fn a_new_gearbox_keeps_the_record_and_earns_a_ghost_even_on_a_slower_run() {
    use guns_app::{App,Go,course::tape::{Held,Tape},rally::guest::GOOD};
    use guns_core::DeviceInput;
    let pad = DeviceInput { device:Device::Pad as u32, pads:1, ..Default::default() };
    let open = |bytes: &[u8]| {
        let mut app = App::new(Box::new((*LAND).clone()),bytes,false);
        app.set_shape((1920,1080));
        app.advance(0.,&pad);
        app.start_old_rally(&pad);
        app
    };
    let mut old = Tape::default();
    old.push(Held::default());
    let legacy = format!("begun yes\nover alaska-rally\nquickest alaska-rally 145.00\nrun alaska-rally {}\n",old.write());
    let mut app = open(legacy.as_bytes());
    assert!(app.career.run_of(Go::Rally).is_none());
    assert!(app.rally().unwrap().ghost().is_none());
    assert!(app.career.write().contains(&format!("run alaska-rally {}\n",old.write())));
    let mut driver = Guest::new(Device::Pad,GOOD);
    let saved = (1..60*260).find_map(|i| {
        let input = driver.input(app.rally().unwrap());
        app.advance(f64::from(i)/60.,&input);
        let change = app.unsaved();
        if app.rally().unwrap().finish.is_some() {
            Some(change.expect("the replacement ghost needs its own save"))
        } else { None }
    }).expect("finish");
    let first = app.rally().unwrap();
    assert!(first.own.run.clock() > 145.);
    let tape = app.career.run_of(Go::Rally).unwrap();
    assert_eq!(tape.splits,first.own.run.splits);
    assert_eq!(tape.ticks(),first.own.run.ticks());
    let mut second = open(saved.as_bytes());
    assert_eq!(second.career.quickest(Go::Rally),Some(145.));
    let mut driver = Guest::new(Device::Pad,GOOD);
    for i in 1..60*260 {
        let input = driver.input(second.rally().unwrap());
        second.advance(f64::from(i)/60.,&input);
        let r = second.rally().unwrap();
        let ghost = r.ghost().expect("the same inputs must replay");
        // After crossing, live steering continues while the tape ends.
        if !r.own.run.is_over() { assert_eq!(r.own.wheels.car,ghost.wheels.car); }
        if r.finish.is_some() {
            assert!(ghost.run.is_over());
            assert_eq!(ghost.run.splits,r.own.run.splits);
            assert_eq!(r.against_best(),Some(0.));
            assert_eq!(r.own.run.splits,tape.splits);
            assert_eq!(second.career.run_of(Go::Rally),Some(tape));
            return;
        }
    }
    panic!("replay did not finish");
}

#[test]
fn an_incomplete_ghost_never_starts_and_a_late_one_leaves_on_the_due_tick() {
    use guns_app::course::tape::{Held,Tape};
    let stage = Rally::new(&*LAND).unwrap();
    let n = stage.stage.course.gates.len();
    let mut tape = Tape::default();
    for _ in 0..n {
        for _ in 0..15 { tape.push(Held::default()); }
        tape.splits.push(tape.ticks());
    }
    let mut short = tape.clone();
    short.splits.pop();
    let stage = stage.against(Some(165.),Some(short),&*LAND);
    assert!(stage.ghost().is_none());
    let mut late = stage.against(Some(165.),Some(tape),&*LAND);
    late.waits = 0.;
    for _ in 0..14 {
        late.tick(&*LAND);
        assert!(late.ghost().is_some());
    }
    late.tick(&*LAND);
    assert!(late.ghost().is_none());
    assert_eq!(late.best,Some(165.));
}

#[test]
fn stage_look_moves_the_camera_without_changing_the_drive() {
    use guns_core::{DeviceInput,key};
    let pad = DeviceInput { device:Device::Pad as u32, pads:1, right:[0.52,0.34], ..Default::default() };
    let keys = DeviceInput { device:Device::Keyboard as u32, keys:key::J|key::K, ..Default::default() };
    for inside in [false,true] {
        let mut r = Rally::new(&*LAND).unwrap();
        r.inside = inside;
        let dt = 1./60.;
        let mut see = |input: DeviceInput,frames| {
            for _ in 0..frames {
                r.rest();
                assert!(r.read(&input,1920.,dt).is_empty());
                r.follow(1.,dt);
            }
            r.camera(&*LAND)
        };
        // Let the chase boom settle on the grade before comparing its return.
        let base = see(DeviceInput::default(),180);
        let up = see(DeviceInput { right:[0.,pad.right[1]], ..pad },30);
        assert!(base.att.unrotate(up.att.forward()).y > 0.09);
        let right = see(pad,30);
        let look = base.att.unrotate(right.att.forward());
        assert!(look.x > 0.6,"{inside} {look:?}");
        assert_eq!(right.eye == base.eye,inside);
        let down = see(DeviceInput { keys:key::K, ..keys },60);
        assert!(base.att.unrotate(down.att.forward()).y < -0.3);
        let left = see(keys,30);
        assert!(base.att.unrotate(left.att.forward()).x < -0.22);
        let remote = see(DeviceInput { device:Device::Remote as u32, ..Default::default() },70);
        assert!(base.att.forward().dot(remote.att.forward()) > 0.9999, "{inside} {:?} to {:?}",base.att.forward(),remote.att.forward());
    }
}

#[test]
fn the_seat_follows_both_pass_bends_and_yields_to_the_driver() {
    use guns_core::{DeviceInput,math::wrap_pi,units::to_deg};
    let mut r = Rally::new(&*LAND).unwrap();
    let mut guest = Guest::new(Device::Pad, guns_app::rally::guest::GOOD);
    r.inside = true;
    let dt = 1./60.;
    let mut peaks = [0_f64;2];
    let mut previous = 0.;
    let mut error = [0.;2];
    let mut count = 0;
    let mut checked = false;
    for _ in 0..60*240 {
        let input = guest.input(&r);
        r.rest();
        assert!(r.read(&input,1920.,dt).is_empty());
        r.tick(&*LAND);
        r.tick(&*LAND);
        r.follow(1.,dt);
        let car = &r.own.wheels.car;
        let camera = r.camera(&*LAND);
        let yaw = to_deg(car.att.unrotate(camera.att.forward()).heading());
        assert!(yaw.abs() <= 12.01 && (yaw-previous).abs() < 1.85,"{} m {previous} to {yaw}",r.own.along);
        previous = yaw;
        let index = usize::from(yaw > 0.);
        peaks[index] = peaks[index].max(yaw.abs());
        if car.speed() > 8. && r.own.along+18. < r.stage.course.line.length() {
            let ([x,z],_) = r.stage.course.line.at(r.own.along+18.);
            let exit = v3(x-car.pos.x,0.,z-car.pos.z).heading();
            let miss = |heading| to_deg(wrap_pi(exit-heading)).abs();
            let straight = miss(car.att.forward().heading());
            if (10.0..55.0).contains(&straight) {
                error[0] += straight;
                error[1] += miss(camera.att.forward().heading());
                count += 1;
            }
        }
        if !checked && yaw.abs() > 8. {
            let before = car.clone();
            let sign = yaw.signum();
            let scan = DeviceInput { right:[-0.45*sign as f32,0.], ..input };
            for _ in 0..36 {
                r.read(&scan,1920.,dt);
                r.follow(1.,dt);
            }
            let turned = before.att.unrotate(r.camera(&*LAND).att.forward()).heading();
            assert!(to_deg(turned)*sign < -47.);
            assert_eq!(before,r.own.wheels.car);
            r.rest();
            r.inside = false;
            for _ in 0..75 { r.follow(1.,dt); }
            r.inside = true;
            r.follow(1.,0.);
            assert!(before.att.unrotate(r.camera(&*LAND).att.forward()).heading().abs() < 0.001);
            r.read(&input,1920.,dt);
            for _ in 0..75 { r.follow(1.,dt); }
            previous = to_deg(before.att.unrotate(r.camera(&*LAND).att.forward()).heading());
            checked = true;
        }
        if r.finish.is_some() { break; }
    }
    println!("pass {count} frames, mean error {:?}, peak glance {peaks:?}",error.map(|v| v/f64::from(count)));
    assert!(r.finish.is_some() && checked && peaks.iter().all(|&p| p > 8.));
    assert!(count > 100 && error[1] < error[0]*0.8);
    let (at,heading) = r.stage.course.line.at(835.);
    r.own.wheels.stand(at,heading,&*LAND);
    r.rest();
    r.follow(1.,dt);
    let forward = r.camera(&*LAND).att.forward();
    assert!(wrap_pi(forward.heading()-heading).abs() < 0.001);
}

#[test]
fn tv_trial_runs_two_moving_cars_on_the_display_clock() {
    let mut app = guns_app::App::new(Box::new(LAND.clone()), b"", false);
    app.set_far(true);
    app.open_base();
    let mut trial = guns_app::rally::guest::Trial::default();
    for tick in 0..750 {
        let pads = trial.pads(&mut app);
        app.advance_all(f64::from(tick)/50., &pads);
        if tick == 0 {
            assert!(app.driving().is_some());
            assert_eq!(app.panes(),1);
        }
        if (3..7).contains(&tick) {
            assert!(app.driving().is_some() && app.rally().is_none());
            assert_eq!(app.panes(),2);
        }
    }
    let r = app.rally().unwrap();
    let second = r.rival.as_deref().unwrap();
    assert_eq!(app.panes(),2);
    use guns_render::guns_life::Shape;
    let outside = second.own.wheels.exterior();
    assert!(outside.iter().any(|b| b.shape == Shape::RallyGlass));
    assert!(outside.iter().any(|b| b.shape == Shape::Racer));
    assert!(!outside.iter().any(|b| b.shape == Shape::WorksBinnacle));
    assert!(!second.own.wheels.bodies().iter().any(|b| b.shape == Shape::RallyGlass));
    assert!(!r.inside && second.inside);
    assert!(r.own.along>60. && second.own.along>60.);
    for (me,other) in [(r,second),(second,r)] {
        let mut camera = me.camera(&*LAND);
        let eye = camera.eye;
        let towards = (other.own.wheels.car.pos-eye).unit();
        camera.att = guns_core::Quat::look(towards,guns_core::V3::UP);
        let mine = me.puffs(eye,&*LAND);
        let theirs = other.puffs(eye,&*LAND);
        let (bodies,clouds) = me.shared_road(other,camera,&*LAND);
        assert!(!mine.is_empty() && !theirs.is_empty());
        assert!(clouds.len()>mine.len() && clouds.len()<=mine.len()+theirs.len());
        let distance = |at:guns_core::V3| (at-eye).length_sq();
        assert!(clouds.windows(2).all(|p| distance(p[0].at)>=distance(p[1].at)));
        let visible = theirs.iter().find(|p| (p.at-eye).dot(towards)>0. && (81.0..21025.0).contains(&distance(p.at))).unwrap();
        assert!(clouds.iter().any(|p| p.at==visible.at && p.thick<=visible.thick*0.125 && p.thick>0. && p.age==visible.age));
        let density = |list:&[guns_render::guns_life::Puff]| list.iter().map(|p| p.thick).sum::<f32>();
        let added = density(&clouds)-density(&mine);
        assert!(added>0. && added<=1.251,"rival cloud depth {added}");
        camera.att = guns_core::Quat::look(-towards,guns_core::V3::UP);
        let (_,behind) = me.shared_road(other,camera,&*LAND);
        assert!(!behind.iter().any(|p| p.at==visible.at));
        camera.eye = visible.at;
        let (_,close) = me.shared_road(other,camera,&*LAND);
        assert!(!close.iter().any(|p| p.at==visible.at));
        let extra = &bodies[me.bodies().len()..];
        assert!(extra.iter().all(|b| matches!(b.shape,Shape::Skid|Shape::Stone)));
        assert!(extra.iter().any(|b| b.shape==Shape::Skid && b.pose[2]>0.));
        // No rival tracks remain in the solo view after drawing either pane.
        assert_eq!(me.puffs(eye,&*LAND).len(),mine.len());
    }
}

#[test]
fn a_pad_can_power_through_the_pass_without_the_lever() {
    use guns_core::{button,math::wrap_pi,units::to_deg};
    let mut stage=Rally::new(&*LAND).unwrap();
    let mut driver=Guest::new(Device::Pad,guns_app::rally::guest::GOOD);
    let mut start=None;
    stage.inside=true;
    let mut sight=[0.;2];
    let mut peak=0_f64;
    let mut held=0;
    let mut gap=0_f64;
    let mut hops=0;
    for frame in 0..60*100 {
        let mut input=driver.input(&stage);
        guns_app::rally::guest::power_entry(&mut input,stage.own.along,frame,&mut start);
        assert_eq!(input.buttons & button::A,0);
        let age=start.map(|at|frame-at);
        stage.rest();
        stage.read(&input,1920.,1./60.);
        for _ in 0..2 {
            stage.tick(&*LAND);
            if age.is_some_and(|tick| (120..=210).contains(&tick)) {
                let tyres=&stage.own.wheels.car.wheels;
                for w in tyres { gap=gap.max(w.clearance); }
                if tyres.iter().filter(|w|w.clearance>0.001).count()>1 { hops+=1; }
            }
        }
        stage.follow(1.,1./60.);
        if let Some(tick)=age {
            let car=&stage.own.wheels.car;
            let angle=to_deg(wrap_pi(car.vel.heading()-car.att.forward().heading()));
            if tick%10==0 { println!("pad arc {tick} at {:.1} slip {angle:.1} speed {:.1} offset {:.1} mistakes {}",stage.own.along,car.speed(),stage.own.off,stage.own.run.mistakes); }
            // On the inside shoulder the visible road crosses the
            // windscreen before the car has finished rotating.
            if (25..60).contains(&tick) {
                let ([x,z],_)=stage.stage.course.line.at(stage.own.along+18.);
                let exit=v3(x-car.pos.x,0.,z-car.pos.z).heading();
                let miss=|yaw| to_deg(wrap_pi(exit-yaw)).abs();
                sight[0]+=miss(car.att.forward().heading());
                sight[1]+=miss(stage.camera(&*LAND).att.forward().heading());
            }
            if tick<116 {
                peak=peak.max(angle);
                held+=i32::from(angle>10.);
            }
            if stage.own.along>910. {
                println!("inside shoulder gap {gap:.3} double lifts {hops}");
                assert!(gap<0.10 && hops==0);
                assert_eq!(stage.own.run.mistakes,0);
                println!("inside shoulder, mean miss {:?}",sight.map(|v|v/35.));
                assert!(sight[0]>100. && sight[1]<0.65*sight[0]);
                assert!((12.0..35.).contains(&peak) && held>=20 && angle.abs()<8. && car.speed()>14.);
                return;
            }
        }
    }
    panic!("did not clear the hairpin");
}

#[test]
fn hatcher_inside_wheel_crosses_the_survey_joins_without_a_step() {
    // Three observed wheel paths at the first uphill hairpin. Check the
    // sub-centimetre profile independently of changes in the driver.
    let mut near = Near::default();
    near.look(v3(-9395.,1083.,50865.),&*LAND);
    for ([x,z],[u,v]) in [
        ([-9394.90107,50864.88782],[-9394.85587,50864.87777]),
        ([-9392.98120,50865.72193],[-9392.92804,50865.76239]),
        ([-9395.21364,50865.15652],[-9395.14878,50865.16950]),
    ] {
        let height = |t:f64| near.footing([x+(u-x)*t,z+(v-z)*t],1084.,&*LAND,None).height;
        let step = (1..=16).map(|i| {
            let t = f64::from(i)/16.;
            (height(t)-height(t-1./16.)).abs()
        }).fold(0.,f64::max);
        println!("at {x} {z} max step {step:.5}");
        assert!(step<0.005);
    }
}

#[test]
fn split_hairpin_tap_runs_on_the_physics_clock() {
    use guns_core::button;
    for hz in [50,60,120] {
        let mut app=guns_app::App::new(Box::new(LAND.clone()),b"",false);
        app.set_far(true);
        app.open_base();
        let mut trial=guns_app::rally::guest::Trial::default();
        let mut start=[None;2];
        let mut frames=[0;2];
        let mut out=[false;2];
        for frame in 0..hz*115 {
            let mut pads=trial.pads(&mut app);
            if let Some(r)=app.rally() && let Some(other)=r.rival.as_deref() {
                for (i,seat) in [r,other].into_iter().enumerate() {
                    let pad=&mut pads[i].input;
                    if seat.own.along>=806. && start[i].is_none() { start[i]=Some(frame); }
                    if let Some(first)=start[i] {
                        let age=frame-first;
                        if age<hz/4 {
                            pad.left[0] = -0.68;
                            pad.triggers=[0.;2];
                            pad.buttons &= !(button::A|button::RB);
                            if age==hz/10 {
                                pad.pressed|=[button::A,button::RB][i];
                            }
                        }
                        if age>hz/10 && age<=hz/4 && seat.own.wheels.car.wheels[2..].iter().all(|w|w.rim_speed==0.) {
                            frames[i]+=1;
                        }
                        if seat.own.along>910. {
                            assert_eq!(seat.own.run.mistakes,0);
                            assert!(seat.own.wheels.car.wheels[2..].iter().all(|w|w.rim_speed>0.));
                            out[i]=true;
                        }
                    }
                }
            }
            if out==[true;2] {break;}
            app.advance_all(f64::from(frame)/f64::from(hz),&pads);
        }
        println!("hairpin {hz} Hz entrants {start:?}, locked frames {frames:?}, exits {out:?}");
        assert!(frames.iter().all(|&n| n>0 && n<=hz/10));
        assert_eq!(out,[true;2]);
    }
}

#[test]
fn both_drivers_reuse_the_survey_on_join_and_restart() {
    let race = guns_app::rally::Rally::new(&*LAND).unwrap();
    let survey = std::sync::Arc::clone(&race.stage);
    let mut race = race.paired(&*LAND);
    let guest = race.rival.as_mut().unwrap();
    assert!(std::sync::Arc::ptr_eq(&survey,&guest.stage));
    guest.inside = true;
    guest.time = 8.;
    assert_eq!(race.time,0.);
    let next = race.again(None,None,&*LAND);
    let guest = next.rival.as_ref().unwrap();
    assert!(std::sync::Arc::ptr_eq(&survey,&next.stage));
    assert!(std::sync::Arc::ptr_eq(&survey,&guest.stage));
    assert!(guest.inside && !next.inside);
    assert_eq!((next.time,guest.time),(0.,0.));
    assert_eq!(next.waits,guest.waits);
}

#[test]
fn loading_survey_survives_a_drive_but_never_a_terrain_replacement() {
    use guns_app::{App, Go};
    use guns_core::DeviceInput;
    let mut app = App::new(Box::new((*LAND).clone()), b"", false);
    let pad = DeviceInput::default();
    app.open_base();
    app.start_old_rally(&pad);
    let stage = Arc::clone(&app.rally().unwrap().stage);
    app.fly_to(Go::Drive, &pad);
    app.prepare_hatcher();
    app.start_old_rally(&pad);
    let race = app.rally().unwrap();
    assert!(Arc::ptr_eq(&stage, &race.stage));
    assert_eq!(race.time, 0.);
    app.fly_to(Go::Drive, &pad);
    app.land_arrives(Box::new((*LAND).clone()));
    app.start_old_rally(&pad);
    let fresh = &app.rally().unwrap().stage;
    assert!(!Arc::ptr_eq(&stage, fresh));
    assert_eq!(stage.arches(), fresh.arches());
}
