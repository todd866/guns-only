//! Ground avoidance leaves people alone who know what they are doing, however low and hard they fly. Each of these is flown twice:
//! with nothing to save him, which shows that he needs no saving, and then with it on, where every take-over is a false one.

use guns_app::flight::{Flight, Intent, PullUp};
use guns_app::{Land, Plain, Terrain};
use guns_core::math::{G0, atan2, cos, sin, wrap_pi};
use guns_core::units::deg;
use guns_core::{Controls, DT, Quat, Rng, V3, v3};
use guns_flight::{Handling, Jet};
use guns_render::guns_world::towns::Towns;
use guns_render::guns_world::{Ground, Pack, maps};
use std::sync::{Arc, OnceLock};

fn country(map: usize) -> &'static Terrain {
    static LANDS: [OnceLock<Terrain>; 2] = [OnceLock::new(), OnceLock::new()];
    LANDS[map].get_or_init(|| {
        let map = [&maps::CANYON, &maps::ALASKA][map];
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Arc::new(Ground::read(&Pack::open(&read(map.world)).unwrap()).unwrap());
        Terrain::new(ground, map.towns.map(|t| Arc::new(Towns::read(&read(t)).unwrap())))
    })
}

/// What a scripted pilot does: a bank to have, a pull to make, and a speed.
#[derive(Clone, Copy, Debug)]
struct Wish {
    bank: f64,
    g: f64,
    speed: f64,
}

/// The stick that does it, as a hand would move it.
fn hands(jet: &Jet, w: &Wish) -> Intent {
    let off = wrap_pi(w.bank - jet.lift_bank());
    let roll = (1.4 * off - 0.22 * jet.rates.x).clamp(-1.0, 1.0);
    let most = jet.pull_available();
    // He does not pull until he has nearly rolled.
    let g = if off.abs() > 1.0 { w.g.min(1.0) } else { w.g };
    let pitch = if g >= 1.0 { (g - 1.0) / (most - 1.0).max(0.5) } else { (g - 1.0) / 2.0 };
    let throttle = if jet.tas() > w.speed + 6.0 { 0.15 } else if jet.tas() < w.speed - 12.0 { 2.0 } else { 0.9 };
    Intent::Hands(Controls { pitch: pitch.clamp(-1.0, 1.0), roll, throttle, ..Default::default() })
}

fn above(f: &Flight, land: &dyn Land) -> f64 {
    f.jet.pos.y - land.height(f.jet.pos.x, f.jet.pos.z)
}

fn at(pos: V3, along: V3, speed: f64) -> Flight {
    let mut f = Flight::begin(Handling::Corrected, pos, along, 200.0);
    let jet = &mut f.jet;
    (jet.vel, jet.velocity_in_air) = (along * speed, along * speed);
    (jet.att, jet.lift_up, jet.lift_g) = (Quat::look(along, V3::UP), V3::UP.reject(along).unit(), 1.0);
    f
}

/// How it went: seconds flown, take-overs, seconds taken, the hardest pull while it was, and the lowest he was.
#[derive(Clone, Copy, Debug, Default)]
struct Count {
    time: f64,
    taken: u32,
    held: f64,
    g: f64,
    lowest: f64,
    crashed: bool,
}

impl Count {
    fn and(self, o: Count) -> Count {
        Count { time: self.time + o.time, taken: self.taken + o.taken, held: self.held + o.held, g: self.g.max(o.g), lowest: self.lowest.min(o.lowest), crashed: self.crashed || o.crashed }
    }
}

fn flown(mut f: Flight, land: &dyn Land, seconds: f64, how: PullUp, mut pilot: impl FnMut(&Jet, f64) -> Wish) -> Count {
    f.pull_up = how;
    let mut last = -9.0;
    let (mut c, mut was, mut wish) = (Count { lowest: f64::MAX, ..Default::default() }, false, Wish { bank: 0.0, g: 1.0, speed: 215.0 });
    for tick in 0..(seconds / DT) as u32 {
        let t = f64::from(tick) * DT;
        if tick % 6 == 0 {
            wish = pilot(&f.jet, t);
        }
        f.step(&hands(&f.jet, &wish), land);
        if f.crashed.is_some() {
            c.crashed = true;
            break;
        }
        let is = f.frame(land).gcas.flying;
        c.time += DT;
        // One that comes back at once is the same one.
        c.taken += u32::from(is && t - last > 1.0);
        last = if is { t } else { last };
        c.held += if is { DT } else { 0.0 };
        c.g = c.g.max(if is { f.jet.lift_g } else { 0.0 });
        c.lowest = c.lowest.min(above(&f, land));
        was = is;
    }
    c
}

/// Fast and low over whatever comes, looking four seconds ahead at a few things he might do, and doing the best of them.
struct Ace<'a> {
    land: &'a dyn Land,
    height: f64,
    speed: f64,
    random: Rng,
    way: f64,
    since: f64,
}

impl Ace<'_> {
    fn wish(&mut self, jet: &Jet, t: f64) -> Wish {
        if t >= self.since {
            // Somewhere else to be, and he is in a hurry.
            self.since = t + self.random.range(7.0, 13.0);
            self.way = wrap_pi(jet.vel.heading() + self.random.range(-2.2, 2.2));
        }
        let mut best = (f64::MAX, Wish { bank: 0.0, g: 2.0, speed: self.speed });
        for bank in [0.0, 35.0, 62.0, 80.0].into_iter().flat_map(|b| [b, -b]) {
            for pull in [-0.3, 0.6, 1.0, 1.5, 2.5, 4.0, 5.5, 6.8] {
                let w = Wish { bank: deg(bank), g: f64::min(pull, 0.92 * jet.pull_available()), speed: self.speed };
                let cost = self.cost(jet, &w);
                if cost < best.0 {
                    best = (cost, w);
                }
            }
        }
        best.1
    }

    fn cost(&self, jet: &Jet, w: &Wish) -> f64 {
        const STEP: f64 = 0.12;
        let (mut pos, mut vel, mut bank, mut g) = (jet.pos, jet.vel, jet.lift_bank(), jet.lift_g);
        let mut cost = 0.0;
        for i in 0..34 {
            let t = f64::from(i) * STEP;
            // He does this for a second or so, and then holds the height and looks again.
            let (to, pull) = if t < 1.3 { (w.bank, w.g) } else { (0.0, if vel.y < 0.0 { 5.0 } else { 1.0 }) };
            bank += (to - bank).clamp(-2.4 * STEP, 2.4 * STEP);
            g += (pull - g).clamp(-9.0 * STEP, 9.0 * STEP);
            let along = vel.unit();
            let up = V3::UP.reject(along).unit();
            vel += ((up * cos(bank) + up.cross(along) * sin(bank)) * (g * G0) - V3::UP * G0) * STEP;
            pos += vel * STEP;
            let over = pos.y - self.land.height(pos.x, pos.z).max(self.land.roof(pos.x, pos.z, 16.0));
            cost += if over < 14.0 { 400.0 + 40.0 * (14.0 - over) } else { 0.02 * (over - self.height).abs() };
        }
        cost + 6.0 * wrap_pi(vel.heading() - self.way).abs() + 0.25 * w.bank.abs() + 0.1 * (w.g - 1.0).abs()
    }
}

fn aces(land: &'static Terrain, places: [[f64; 4]; 2], how: PullUp, seeds: std::ops::Range<u64>) -> Vec<Count> {
    let one = move |seed| {
        let mut random = Rng::stream(seed, "ace", 0);
        let [west, east, south, north] = places[(seed % 2) as usize];
        let (x, z) = (random.range(west, east), random.range(south, north));
        let way = random.range(-3.1, 3.1);
        let speed = random.range(200.0, 245.0);
        let mut ace = Ace { land, height: random.range(28.0, 60.0), speed, random, way, since: 0.0 };
        flown(at(v3(x, land.height(x, z) + 260.0, z), V3::from_heading(way, 0.0), speed), land, 60.0, how, |j, t| ace.wish(j, t))
    };
    std::thread::scope(|s| seeds.map(|seed| s.spawn(move || one(seed))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect())
}

/// Down at something on the ground, and a pull at an ordinary height. Then round again.
fn dive(land: &dyn Land, place: [f64; 2], steep: f64, bottom: f64, pull: f64, how: PullUp) -> Count {
    let along = V3::from_heading(0.7, -deg(steep));
    let base = land.height(place[0], place[1]);
    let back = 1_700.0;
    let from = v3(place[0], base, place[1]) - along * back;
    let mut out = false;
    flown(at(from, along, 220.0), land, 16.0, how, |jet, _| {
        let down = -jet.vel.elevation();
        let turn = jet.vel.length_sq() / (G0 * (pull - 1.0)) * (1.0 - cos(down.max(0.0)));
        let high = jet.pos.y - land.height(jet.pos.x + jet.vel.x * 2.0, jet.pos.z + jet.vel.z * 2.0).max(land.height(jet.pos.x, jet.pos.z));
        out |= high - jet.vel.length() * 0.45 * sin(down.max(0.0)) < turn + bottom;
        if !out {
            Wish { bank: 0.0, g: 1.0 - 3.0 * (jet.vel.elevation() + deg(steep)), speed: 220.0 }
        } else if jet.vel.elevation() < deg(12.0) {
            Wish { bank: 0.0, g: pull, speed: 220.0 }
        } else {
            Wish { bank: 0.0, g: 1.0, speed: 220.0 }
        }
    })
}

/// Up from the treetops, over on a side, down again, and out low.
fn pop_up(climb: f64, pull: f64, bottom: f64, how: PullUp) -> Count {
    let mut part = 0;
    flown(at(v3(0.0, 40.0, 0.0), V3::FORWARD, 225.0), &Plain, 34.0, how, |jet, t| {
        let e = jet.vel.elevation();
        let turn = jet.vel.length_sq() / (G0 * (pull - 1.0)) * (1.0 - cos(e));
        part = match part {
            0 if t > 1.0 => 1,
            1 if e > deg(climb) => 2,
            2 if jet.pos.y > 420.0 => 3,
            3 if e < -deg(20.0) => 4,
            4 if jet.pos.y + jet.vel.y * 0.5 < turn + bottom => 5,
            5 if e > 0.0 => 6,
            p => p,
        };
        let (bank, g) = match part {
            0 => (0.0, 1.0),
            1 => (0.0, pull),
            2 => (0.0, 1.0),
            3 => (deg(125.0), 4.0),
            4 => (0.0, 1.0),
            5 => (0.0, pull),
            _ => (deg(70.0), 1.0 / cos(deg(70.0)) - 1.0 * (e * 6.0)),
        };
        Wish { bank, g, speed: 225.0 }
    })
}

/// A ridge to go over: up its face, and pulled down the other side with the canopy toward the ground.
struct Ridge(f64);
impl Land for Ridge {
    fn height(&self, _: f64, north: f64) -> f64 {
        let x = (north - 2_600.0) / self.0;
        if x.abs() < 1.0 { 150.0 * (1.0 + cos(core::f64::consts::PI * x)) } else { 0.0 }
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        300.0
    }
}
fn over_the_ridge(wide: f64, clear: f64, how: PullUp) -> Count {
    let land = Ridge(wide);
    flown(at(v3(0.0, 50.0, 0.0), V3::FORWARD, 225.0), &land, 26.0, how, |jet, _| {
        let to = |s: f64| {
            let p = jet.pos + jet.vel.flat() * s;
            atan2(land.height(p.x, p.z) + clear - jet.pos.y, jet.vel.flat().length() * s)
        };
        let climb = [0.5, 1.0, 1.8, 2.6, 3.4, 4.2].map(to).into_iter().fold(f64::MIN, f64::max);
        let off = climb - jet.vel.elevation();
        // Down the back of it on his side, until it goes down as steeply as the ground does.
        let high = jet.pos.y - land.height(jet.pos.x, jet.pos.z);
        if off < -deg(9.0) && high > 0.7 * clear && jet.vel.y > -40.0 {
            return Wish { bank: deg(115.0), g: 3.0, speed: 225.0 };
        }
        Wish { bank: 0.0, g: (1.0 + 16.0 * off).clamp(-0.5, 6.5), speed: 225.0 }
    })
}

/// A gorge that winds, with walls four hundred metres high, and no way out of it with the wings level.
struct Gorge {
    winds: f64,
    turn: f64,
}
impl Gorge {
    fn middle(&self, north: f64) -> f64 {
        self.winds * sin(north / self.turn)
    }
}
impl Land for Gorge {
    fn height(&self, east: f64, north: f64) -> f64 {
        let out = ((east - self.middle(north)).abs() - 130.0).max(0.0);
        (1.3 * out).min(400.0)
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        400.0
    }
}
fn up_the_gorge(winds: f64, turn: f64, how: PullUp) -> Count {
    let land = Gorge { winds, turn };
    let along = V3 { x: winds / turn, y: 0.0, z: 1.0 }.unit();
    flown(at(v3(0.0, 70.0, 0.0), along, 215.0), &land, 60.0, how, |jet, _| {
        // Toward the middle of it a second and a half ahead, leaning until that is ahead.
        let speed = jet.vel.flat().length();
        let north = jet.pos.z + jet.vel.z * 1.5;
        let to = v3(land.middle(north) - jet.pos.x, 0.0, north - jet.pos.z);
        let round = 2.0 * wrap_pi(to.heading() - jet.vel.heading()) / 1.5;
        let bank = atan2(round * speed, G0).clamp(-deg(82.0), deg(82.0));
        let hold = 1.0 + 0.5 * ((70.0 - jet.pos.y) / 200.0 - jet.vel.elevation()) * speed / G0;
        Wish { bank, g: (hold / cos(jet.lift_bank()).max(0.14)).clamp(0.0, 7.5), speed: 215.0 }
    })
}

fn only_the_good(off: Vec<Count>, on: Vec<Count>) -> (Count, usize) {
    let good: Vec<_> = off.iter().zip(on).filter(|(o, _)| !o.crashed).map(|(_, c)| c).collect();
    let many = good.len();
    (good.into_iter().fold(Count { lowest: f64::MAX, ..Default::default() }, Count::and), many)
}

fn everything(how: PullUp) -> Vec<(String, Vec<Count>)> {
    let mut all = Vec::new();
    // Where the land is steep, and where it only rolls.
    let canyon = [[-46_000.0, -34_000.0, -30_000.0, -12_000.0], [-30_000.0, 25_000.0, -30_000.0, 35_000.0]];
    let alaska = [[14_000.0, 44_000.0, 4_000.0, 24_000.0], [-20_000.0, 40_000.0, 25_000.0, 50_000.0]];
    all.push(("ace, canyon".to_string(), aces(country(0), canyon, how, 0..96)));
    all.push(("ace, alaska".to_string(), aces(country(1), alaska, how, 0..96)));
    let dives: Vec<(f64, f64, f64)> = [10.0, 20.0, 30.0, 45.0].into_iter().flat_map(|s| [(s, 45.0, 5.0), (s, 70.0, 5.5), (s, 40.0, 6.5)]).collect();
    all.push(("dives, plain".into(), dives.iter().map(|(s, b, g)| dive(&Plain, [0.0; 2], *s, *b, *g, how)).collect()));
    all.push(("dives, alaska".into(), dives.iter().map(|(s, b, g)| dive(country(1), [-3_000.0, 22_000.0], *s, *b, *g, how)).collect()));
    all.push(("pop-ups".into(), [(18.0, 4.0, 40.0), (25.0, 4.5, 45.0), (32.0, 5.5, 35.0)].iter().map(|(c, g, b)| pop_up(*c, *g, *b, how)).collect()));
    all.push(("ridges".into(), [(1_500.0, 25.0), (2_000.0, 20.0), (2_500.0, 15.0)].iter().map(|(w, c)| over_the_ridge(*w, *c, how)).collect()));
    all.push(("gorges".into(), [(500.0, 1_100.0), (400.0, 900.0), (700.0, 1_350.0), (900.0, 1_700.0)].iter().map(|(w, t)| up_the_gorge(*w, *t, how)).collect()));
    all
}

#[test]
fn somebody_who_flies_low_and_well_is_left_alone() {
    let (off, on) = (everything(PullUp::Off), everything(PullUp::Late));
    let mut sum = Count { lowest: f64::MAX, ..Default::default() };
    for ((name, off), (_, on)) in off.into_iter().zip(on) {
        let of = off.len();
        let (c, many) = only_the_good(off, on);
        println!("{name:14} {many:2} of {of:2} good, {:5.0} s: {} false, {:.2} a minute, held {:.1} s, {:.1} G, lowest {:.0} m{}", c.time, c.taken, 60.0 * f64::from(c.taken) / c.time, c.held, c.g, c.lowest, if c.crashed { ", AND CRASHED" } else { "" });
        sum = sum.and(c);
    }
    println!("all: {:.1} minutes, {} false, {:.2} in ten minutes, held {:.1} s, {:.1} G", sum.time / 60.0, sum.taken, 600.0 * f64::from(sum.taken) / sum.time, sum.held, sum.g);
    assert!(sum.time > 11_000.0 && 600.0 * f64::from(sum.taken) <= sum.time, "at most one in ten minutes");
    assert!(sum.held < 0.0005 * sum.time && !sum.crashed, "{sum:?}");
}

/// Somebody who has stopped flying: the stick let go or held over, from wherever that leaves him.
#[test]
fn a_stick_held_into_the_ground_is_saved() {
    let lands: [(&str, &'static Terrain, [f64; 4]); 2] = [("canyon", country(0), [-30_000.0, 25_000.0, -30_000.0, 35_000.0]), ("alaska", country(1), [-20_000.0, 44_000.0, 4_000.0, 50_000.0])];
    for (name, land, [west, east, south, north]) in lands {
        let one = |seed: u64| {
            let mut random = Rng::stream(seed, "held", 0);
            let (x, z) = (random.range(west, east), random.range(south, north));
            let steep = random.range(2.0, 50.0);
            let speed = random.range(150.0, 270.0);
            // High enough that there was time to think: three seconds and more before a pull would have to begin.
            let turn = speed * speed / (G0 * 5.0) * (1.0 - cos(deg(steep)));
            let pos = v3(x, land.ceiling(x, z, 1_500.0) + turn + speed * sin(deg(steep)) * 3.0 + 60.0, z);
            let mut f = at(pos, V3::from_heading(random.range(-3.1, 3.1), -deg(steep)), speed);
            f.jet.att = f.jet.att * Quat::from_heading_pitch_bank(0.0, 0.0, random.range(-1.6, 1.6));
            let c = Controls { pitch: if seed % 3 == 0 { 0.0 } else { random.range(-0.6, 0.15) }, roll: if seed % 4 == 0 { random.range(-0.4, 0.4) } else { 0.0 }, throttle: random.range(0.4, 1.2), ..Default::default() };
            let (mut lowest, mut hard, mut took, mut since) = (f64::MAX, 0.0f64, 0, 0);
            for _ in 0..25 * 120 {
                f.step(&Intent::Hands(c), land);
                let is = f.frame(land).gcas.flying;
                took += u32::from(is);
                since = if is { 0 } else { since + u32::from(took > 0) };
                if since > 240 {
                    break;
                }
                hard = hard.max(if is { f.jet.lift_g } else { 0.0 });
                lowest = lowest.min(above(&f, land));
                if f.crashed.is_some() {
                            return (true, lowest, hard, took);
                }
            }
            (false, lowest, hard, took)
        };
        let all: Vec<_> = (0..300).map(one).collect();
        let crashed = all.iter().filter(|a| a.0).count();
        let mut lowest: Vec<_> = all.iter().filter(|a| !a.0).map(|a| a.1).collect();
        lowest.sort_by(f64::total_cmp);
        let hard = all.iter().map(|a| a.2).fold(0.0, f64::max);
        println!("{name}: {crashed} of {} hit the ground; lowest of the rest {:.1} m, middle {:.0}; {hard:.1} G at most", all.len(), lowest[0], lowest[lowest.len() / 2]);
        assert!(crashed <= 9 && lowest[lowest.len() / 2] < 25.0, "{name}: {crashed}");
    }
}

/// Somebody who moves the stick about without looking, for a minute at a time.
#[test]
fn whoever_only_moves_the_stick_about_is_mostly_saved() {
    let (mut crashed, mut time) = (0, 0.0);
    for seed in 0..120u64 {
        let mut random = Rng::stream(seed, "wild", 0);
        let land = country((seed % 2) as usize);
        let (x, z) = (random.range(-20_000.0, 30_000.0), random.range(-20_000.0, 40_000.0));
        let mut f = at(v3(x, land.height(x, z) + 800.0, z), V3::from_heading(random.range(-3.1, 3.1), 0.0), 205.0);
        let mut c = Controls::default();
        for tick in 0..60 * 120 {
            if tick % 180 == 0 {
                c = Controls { pitch: random.range(-1.0, 0.7), roll: random.range(-1.0, 1.0), throttle: random.range(0.3, 2.0), ..Default::default() };
            }
            f.step(&Intent::Hands(c), land);
            time += DT;
            if f.crashed.is_some() {
                crashed += 1;
                break;
            }
        }
    }
    assert!(crashed <= 12, "{crashed}");
    println!("wild: {crashed} hit the ground in {:.0} minutes", time / 60.0);
}

/// Off is off: nothing is done at all. And it is remembered.
#[test]
fn off_is_off() {
    let mut f = at(v3(0.0, 1_500.0, 0.0), V3::from_heading(0.0, -deg(30.0)), 220.0);
    f.pull_up = PullUp::Off;
    while f.crashed.is_none() {
        f.step(&Intent::Hands(Controls::default()), &Plain);
        assert!(!f.frame(&Plain).gcas.flying && f.jet.lift_g < 1.2);
    }
}
