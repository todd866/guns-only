//! Rally stages as places in Free Drive. A stage is a name, a line along roads that are on the map, its bends, and the best
//! time for each kind of car. Nobody chooses it from a page: one drives up to the arch in whatever car one has and goes
//! through it, and the clock starts there. One turns off, and that is all.
//!
//! Everything about the road, the bends and the arches is [`crate::course`] and [`crate::rally`]'s `Stage`; a best run is
//! played again, as the rally plays it, by a `Racer` and a tape.
//!
//! - [`survey`] lays every stage on the map once, and stands the scenery at its start.
//! - [`Stages::step`] is the rule for one tick of one driver: in, along, out, and through the finish.
//! - [`Wheels::guide_to_rally`], [`Wheels::rally_drive`] and `marks` are how a stage is found.

use std::sync::{Arc, LazyLock, Mutex};

use super::explore::MapView;
use super::navigation::Navigation;
use super::save::DriveSave;
use super::under::{Near, Solid};
use super::{Wheels, Which};
use crate::course::bends::Caller;
use crate::course::lay::STEP;
use crate::course::page::clock;
use crate::course::tape::{Held, Reel, Tape};
use crate::course::{Gate, Plan};
use crate::glass::Glass;
use crate::hud::{CARD, EDGE, GREEN, WHITE};
use crate::land::Land;
use crate::rally::page::strip;
use crate::rally::{CARE, Racer, Stage as Road};
use crate::scene::page::faded;
use guns_core::math::{sin_cos, sq, wrap_pi};
use guns_core::{DT, Quat, V3, v3};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};
use guns_render::guns_life::{Body, Shape};
use guns_render::guns_world::roads::Roads;

/// The stages, by the name of their file in `course/all`. Hatcher Pass is last: its time was kept before any of the others.
pub const NAMES: [&str; 6] = ["potter-marsh", "indian-valley", "bird-creek", "above-girdwood", "portage", "hatcher-pass"];
/// Where Hatcher Pass is among them.
pub const HATCHER: usize = 5;

// How a driver leaves: so far from the line for so long, or that far back, or standing that long.
const AWAY: f64 = 40.0;
const LONG: f64 = 3.0;
const BACK: f64 = 100.0;
const STILL: f64 = 15.0;
/// Seconds the time stands on the plate at the finish, and the plate's fading.
const SHOWN: f64 = 4.0;
const FADE: f64 = 0.5;
/// How far along the line the nearest point is looked for: a hairpin's other leg is not nearer.
const NEAR: f64 = 30.0;
/// A replay that comes to a gate this far from when it did is not the run that was kept.
const DRIFT: u32 = 240;

/// What happened on a stage, for the ear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Through a gate that is not the last.
    Gate,
    Finish { best: bool },
}

/// A stage laid on the map, with what stands at its start.
pub struct Placed {
    pub name: &'static str,
    pub title: String,
    pub road: Arc<Road>,
    /// Whether it follows roads that nobody has paved.
    pub loose: bool,
    /// The line of the arch over the start, gone through forwards.
    pub start: Gate,
    /// The arches, the cars and people at the start, the marks and the sign before it.
    scene: Vec<Body>,
    /// Flags along the first bend, and the rally's own chevrons and flags: scenery, which only matters from near.
    boards: Vec<Body>,
    /// Signs on the paved road at the junction before the stage, facing whoever comes along it.
    signs: Vec<Body>,
    /// The feet of the arches, and the parked cars and people: what a car runs into.
    solids: Vec<Solid>,
    /// The middle of its start, for the map and for finding the way.
    pub at: [f64; 2],
}

impl Placed {
    pub fn length(&self) -> f64 {
        self.road.course.line.length()
    }
}

const SPAN: f64 = 5.2;
const ARCH_GREEN: [f32; 3] = [0.02, 0.24, 0.07];
const ARCH_RED: [f32; 3] = [0.42, 0.030, 0.018];
const RUBBER: [f32; 3] = [0.050, 0.047, 0.044];
const TEAL: [f32; 3] = [0.012, 0.65, 0.43];
const CORAL: [f32; 3] = [0.95, 0.105, 0.024];
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;

/// To the right of a place on a line, looking the way the line goes: `side` is -1 or 1.
fn beside(line: &crate::course::Line, along: f64, side: f64, out: f64) -> ([f64; 2], f64) {
    let ([x, z], heading) = line.at(along);
    let (s, c) = sin_cos(heading);
    ([x + c * side * out, z - s * side * out], heading)
}

fn body(shape: Shape, at: [f64; 2], y: f64, heading: f64, tint: [f32; 3]) -> Body {
    Body { shape, at: v3(at[0], y, at[1]), turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0), scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO }
}

/// A place on the shoulder: dry, not a road, and with nothing built on it. Its height above the sea comes with it.
fn shoulder(land: &dyn Land, near: &mut Near, at: [f64; 2]) -> Option<f64> {
    if land.wet(at[0], at[1]) || land.struck(v3(at[0], land.height(at[0], at[1]) + 1.5, at[1]), 0.6) {
        return None;
    }
    near.look(v3(at[0], land.height(at[0], at[1]), at[1]), land);
    if near.road(at).is_some() || near.solids.iter().any(|solid| solid.holds(v3(at[0], land.height(at[0], at[1]) + 1.0, at[1])).is_some()) {
        return None;
    }
    Some(near.footing(at, land.height(at[0], at[1]), land, None).height)
}

/// What stands round the start: the cars of the people who have come to watch, the people, the marks their tyres have left,
/// the flags along the first bend, and a sign before the arch. Each on the shoulder, never on the road.
fn crowd(road: &Road, land: &dyn Land, near: &mut Near) -> (Vec<Body>, Vec<Solid>, Vec<Body>) {
    let line = &road.course.line;
    let arch = road.begins();
    let edge = |along: f64| 0.5 * line.wide(along);
    let (mut cars, mut people, mut marks, mut solids, mut flags) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Cars parked past the start, each facing the road. The first driver passes them as the clock begins.
    for (on, side, shape, paint, angle) in [
        (14.0, 1.0, Shape::Pickup, 0.21, 0.13),
        (23.0, 1.0, Shape::Wagon, 0.08, -0.07),
        (33.0, -1.0, Shape::Car, 0.83, 0.05),
        (43.0, -1.0, Shape::Wagon, 0.56, -0.21),
    ] {
        let (at, heading) = beside(line, arch + on, side, edge(arch + on) + 8.5);
        let Some(y) = shoulder(land, near, at) else { continue };
        let facing = heading - side * HALF_PI + angle;
        cars.push(body(shape, at, y, facing, guns_render::land::parked_paint(paint,0.5)));
        solids.push(Solid { at, heading: facing, half: [1.0, 2.2], top: y + 1.7, vel: V3::ZERO, who: 0 });
    }
    // Survey a whole group together. Leave the shoulder empty if even the barrier cannot stand here.
    for (on,side,first,count) in [(4.,1.,0,3),(11.,1.,3,2),(7.,-1.,5,3),(15.,-1.,8,4)] {
        let along = arch-on;
        let (at,heading) = beside(line,along,side,edge(along)+1.8);
        let Some(y) = shoulder(land,near,at) else { continue };
        let mut group = Vec::new();
        for (i,(step,back)) in [(-1.5,3.2),(-0.4,3.7),(0.5,3.1),(1.6,3.4)].into_iter().take(count).enumerate() {
            let (spot,way) = beside(line,along+step,side,edge(along+step)+back);
            let Some(top) = shoulder(land,near,spot) else { continue };
            group.push(body(Shape::Person,spot,top,way-side*HALF_PI,[(first+i) as f32,0.,0.]));
        }
        if group.len()<2 { continue }
        people.push(body(Shape::StripWall,at,y,heading,[0.84,0.07,0.02]));
        solids.push(Solid { at,heading,half:[0.32,2.],top:y+0.78,vel:V3::ZERO,who:0 });
        for person in group {
            let p = person.at;
            solids.push(Solid { at:[p.x,p.z],heading,half:[0.65;2],top:p.y+1.9,vel:V3::ZERO,who:0 });
            people.push(person);
        }
    }
    // Tyre marks: two wheels' worth, swinging across the road as a car does that carries too much speed in.
    for k in 0..12 {
        let along = arch + 6.0 + 3.4 * f64::from(k);
        let swing = 1.7 * (1.0 - 2.0 * f64::from(k) / 11.0);
        for side in [-0.8, 0.8] {
            let (at, heading) = beside(line, along, 1.0, swing + side);
            near.look(v3(at[0], land.height(at[0], at[1]), at[1]), land);
            if near.road(at).is_none() {
                continue;
            }
            let y = near.footing(at, land.height(at[0], at[1]), land, None).height + 0.02;
            let mut mark = body(Shape::Skid, at, y, heading, RUBBER);
            mark.pose = [0.24, 1.7, 0.55, 0.0];
            marks.push(mark);
        }
    }
    // A flag on the left shoulder just before the arch, opposite the first pair that leads in.
    let sign = arch - 11.0;
    let (at, heading) = beside(line, sign, -1.0, edge(sign) + 2.2);
    if let Some(y) = shoulder(land, near, at) {
        let mut flag = body(Shape::StageFlag, at, y, heading + core::f64::consts::PI, TEAL);
        flag.scale = 0.72;
        marks.push(flag);
    }
    // Flags leading in to the arch along the road it is on, both verges, so that from far off it is the thing to drive to.
    if let Some(lead) = Lead::of(road, land) && let Some(built) = land.built() {
        for (k, back) in [30.0, 58.0, 86.0, 114.0, 142.0, 170.0].into_iter().enumerate() {
            let (at, heading) = lead.before(&built.roads, arch, back);
            for side in [-1.0, 1.0] {
                let (s, c) = sin_cos(heading);
                let reach = (0.5 * lead.wide(&built.roads) + 1.6).max(4.8);
                let at = [at[0] + c * side * reach, at[1] - s * side * reach];
                let Some(y) = shoulder(land, near, at) else { continue };
                let mut flag = body(Shape::StageFlag, at, y, heading + if side > 0.0 { 0.0 } else { core::f64::consts::PI }, if k % 2 == 0 { TEAL } else { CORAL });
                flag.scale = 0.72;
                flags.push(flag);
            }
        }
    }
    // Flags along the first bend, both verges, each pointing inwards. Where there is no bend soon, along the first stretch.
    let notes = &road.notes;
    let first = notes.iter().find(|n| n.what != crate::course::bends::What::Crest && n.to > arch + 20.0);
    let (from, to) = match first {
        Some(n) => (n.from.max(arch + 16.0), n.to.min(arch + 260.0)),
        None => (arch + 18.0, arch + 110.0),
    };
    if to > from + 8.0 {
        let count = (((to - from) / 13.0).ceil() as usize).clamp(2, 12);
        for k in 0..count {
            let along = from + (to - from) * f64::from(k as u32) / f64::from(count as u32 - 1);
            for side in [-1.0, 1.0] {
                let (at, heading) = beside(line, along, side, (edge(along) + 1.6).max(4.8));
                let Some(y) = shoulder(land, near, at) else { continue };
                let mut flag = body(Shape::StageFlag, at, y, heading + if side > 0.0 { 0.0 } else { core::f64::consts::PI }, if k % 2 == 0 { TEAL } else { CORAL });
                flag.scale = 0.72;
                flags.push(flag);
            }
        }
    }
    (people.into_iter().chain(cars).chain(marks).collect(), solids, flags)
}

type Survey = Arc<[Arc<Placed>]>;
/// Each map's stages, held for as long as the map is.
type Laid = (Arc<Roads>, Survey);
static SURVEYS: LazyLock<Mutex<Vec<Laid>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Every stage laid on this map, once for everybody who drives on it. Nothing while the land has no roads.
pub fn survey(land: &dyn Land) -> Survey {
    let Some(built) = land.built() else { return Arc::from(Vec::new()) };
    let roads = Arc::clone(&built.roads);
    let mut all = SURVEYS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(held, _)| Arc::strong_count(held) > 1);
    if let Some((_, found)) = all.iter().find(|(held, _)| Arc::ptr_eq(held, &roads)) {
        return Arc::clone(found);
    }
    let found: Survey = NAMES.iter().filter_map(|name| place(name, land)).collect();
    all.push((roads, Arc::clone(&found)));
    found
}

fn place(name: &'static str, land: &dyn Land) -> Option<Arc<Placed>> {
    let plan: Plan = crate::course::find(name)?;
    let course = crate::course::Course::lay(&plan, land).ok()?;
    let (title, loose) = (course.title.clone(), plan.follows == crate::course::read::Follows::Loose);
    let road = Arc::new(Road::new(course, land));
    let line = &road.course.line;
    let along = road.begins();
    let end = line.length() - 0.5;
    let ([x, z], heading) = line.at(along);
    // However wide the road, the arch is a little wider than it, and its feet are off the road.
    let reach = |at: f64| ((0.5 * line.wide(at) + 2.4) / SPAN).clamp(1.0, 1.5);
    let start = Gate { at: v3(x, line.height(along) - 3.0, z), heading, half: reach(along) * SPAN, high: 30.0, both: false, along };
    let mut near = Near::default();
    let (mut scene, mut solids, flags) = crowd(&road, land, &mut near);
    for ((([x, y, z], heading), tint), reach) in road.arches().into_iter().zip([ARCH_GREEN, ARCH_RED]).zip([reach(along), reach(end)]) {
        let mut arch = body(Shape::StageArch, [x, z], y, heading, tint);
        arch.at = v3(x, y, z);
        arch.scale = reach as f32;
        scene.push(arch);
        let (s, c) = sin_cos(heading);
        for r in [-SPAN * reach, SPAN * reach] {
            solids.push(Solid { heading, ..Solid::post([x + c * r, z - s * r], 0.55) });
        }
    }
    let (signs, mut boards) = (junction(&road, land, &mut near), road.boards().to_vec());
    boards.extend(flags);
    Some(Arc::new(Placed { name, title, road, loose, start, scene, boards, signs, solids, at: [x, z] }))
}

/// The road a stage leaves from, and where on it the line begins.
struct Lead {
    way: usize,
    metres: f64,
    /// Whether the stage goes the way the road is numbered.
    forwards: bool,
}

impl Lead {
    fn of(road: &Road, land: &dyn Land) -> Option<Lead> {
        let roads = &land.built()?.roads;
        let first = road.course.line.points[0];
        let way = roads.near(first, 40.0).into_iter().min_by(|a, b| roads.away(*a, first).total_cmp(&roads.away(*b, first)))?;
        let long = roads.ways[way].length;
        let metres = (0..=long as u32).map(f64::from).min_by(|a, b| apart(roads.along(way, *a).0, first).total_cmp(&apart(roads.along(way, *b).0, first)))?;
        let forwards = wrap_pi(roads.along(way, (metres + 4.0).min(long)).1 - road.course.line.at(STEP).1).abs() < HALF_PI;
        Some(Lead { way, metres, forwards })
    }
    /// A point `back` metres before the arch along the road, on its middle, and the way the stage goes there.
    /// How far back along the road there is before the arch runs out of road.
    fn room(&self, roads: &Roads, to_arch: f64) -> f64 {
        let long = roads.ways[self.way].length;
        if self.forwards { self.metres + to_arch } else { long - self.metres + to_arch }
    }
    fn before(&self, roads: &Roads, to_arch: f64, back: f64) -> ([f64; 2], f64) {
        let long = roads.ways[self.way].length;
        let along = (self.metres + if self.forwards { 1.0 } else { -1.0 } * (to_arch - back)).clamp(0.0, long);
        let (at, mut facing) = roads.along(self.way, along);
        if !self.forwards {
            facing += core::f64::consts::PI;
        }
        (at, facing)
    }
    /// How wide the road is there.
    fn wide(&self, roads: &Roads) -> f64 {
        roads.ways[self.way].width
    }
}

/// Signs on the paved road where the stage's road leaves it. Walking back from where the stage begins, along loose roads
/// only, to the first paved one: there, on the shoulder, facing each way that traffic comes from. A stage that begins on a
/// paved road has none: its sign stands before its arch.
fn junction(road: &Road, land: &dyn Land, near: &mut Near) -> Vec<Body> {
    use guns_render::guns_world::roads::Kind;
    const PI: f64 = core::f64::consts::PI;
    let Some(built) = land.built() else { return Vec::new() };
    let roads = &built.roads;
    let line = &road.course.line;
    let first = line.points[0];
    let open = |w: usize| !roads.ways[w].tunnel && !matches!(roads.ways[w].kind, Kind::Rail | Kind::Taxiway);
    let paved = |w: usize| open(w) && !roads.ways[w].surface.dusty() && roads.ways[w].length > 60.0;
    let loose = |w: usize| open(w) && roads.ways[w].surface.dusty() && roads.ways[w].length > 60.0;
    let Some(way) = roads.near(first, 40.0).into_iter().filter(|w| loose(*w)).min_by(|a, b| roads.away(*a, first).total_cmp(&roads.away(*b, first))) else { return Vec::new() };
    let long = roads.ways[way].length;
    let Some(metres) = (0..=long as u32).map(f64::from).min_by(|a, b| apart(roads.along(way, *a).0, first).total_cmp(&apart(roads.along(way, *b).0, first))) else { return Vec::new() };
    let forwards = wrap_pi(roads.along(way, (metres + 4.0).min(long)).1 - line.at(STEP).1).abs() < HALF_PI;
    let (mut node, mut came, mut back) = if forwards { (roads.ways[way].from, way, metres) } else { (roads.ways[way].to, way, long - metres) };
    let (first, own) = (node, way);
    let mut mains: Vec<usize> = Vec::new();
    for _ in 0..14 {
        mains = roads.at(node).iter().map(|w| *w as usize).filter(|w| *w != came && paved(*w)).collect();
        if !mains.is_empty() || back > 6_000.0 {
            break;
        }
        // Still on loose roads: on back along the longest of them.
        let Some(next) = roads.at(node).iter().map(|w| *w as usize).filter(|w| *w != came && loose(*w)).max_by(|a, b| roads.ways[*a].length.total_cmp(&roads.ways[*b].length)) else { break };
        back += roads.ways[came].length;
        node = if roads.ways[next].to == node { roads.ways[next].from } else { roads.ways[next].to };
        came = next;
    }
    let mut signs = |node: usize, came: usize, mains: &[usize]| {
        // Which way the stage's road leaves the junction: to the right or the left of whoever comes along the main road.
        let out_of = if roads.ways[came].from == node { roads.along(came, 6.0).1 } else { roads.along(came, roads.ways[came].length - 6.0).1 + PI };
        let mut out = Vec::new();
        for &main in mains {
            // Whoever comes to the junction along this way is forty-five metres short of it.
            let (at, heading, turned) = if node == roads.ways[main].from {
                if roads.ways[main].one_way {
                    continue;
                }
                let (at, heading) = roads.along(main, roads.ways[main].length - 45.0);
                (at, heading, PI)
            } else {
                let (at, heading) = roads.along(main, 45.0);
                (at, heading, 0.0)
            };
            let travel = heading + turned;
            let right = wrap_pi(out_of - travel) > 0.0;
            // The way they go, and their right-hand shoulder.
            let (s, c) = sin_cos(travel);
            let reach = 0.5 * roads.ways[main].width + 2.2;
            let sign_at = [at[0] + c * reach, at[1] - s * reach];
            // A bend-warning chevron, as at any sharp turn, pointing the way the stage goes.
            let mut found = Vec::new();
            if let Some(y) = shoulder(land, near, sign_at) {
                found.push(body(Shape::Chevron, sign_at, y, travel + if right { 0.0 } else { PI }, [1.0; 3]));
            }
            let (next, _) = roads.along(main, 45.0 + if turned == 0.0 { -6.0 } else { 6.0 });
            let flag_at = [next[0] + c * (reach + 0.8), next[1] - s * (reach + 0.8)];
            if let Some(y) = shoulder(land, near, flag_at) {
                let mut flag = body(Shape::StageFlag, flag_at, y, travel, TEAL);
                flag.scale = 0.72;
                found.push(flag);
            }
            out.extend(found);
        }
        out
    };
    let mut out = signs(node, came, &mains);
    if out.is_empty() {
        // No paved road for a long way back, as on the gravel roads above a valley, or nowhere to stand a sign there: the
        // junction is where the stage leaves a road that goes on, and it is where the stage begins.
        let through: Vec<usize> = roads.at(first).iter().map(|w| *w as usize).filter(|w| *w != own && open(*w) && roads.ways[*w].length >= 1_500.0).collect();
        out = signs(first, own, &through);
    }
    out
}

/// The best times, for each stage and kind of car, and the best run in the rally car that is played beside the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    pub lookout: Vec<Which>,
    /// Stage, car, and ticks.
    pub times: Vec<(u8, u8, u32)>,
    /// Stage, car, and the tape as one word.
    pub ghosts: Vec<(u8, u8, String)>,
}

impl Records {
    pub fn time(&self, stage: usize, car: Which) -> Option<u32> {
        self.times.iter().find(|t| t.0 == stage as u8 && t.1 == car as u8).map(|t| t.2)
    }
    /// The best time over every kind of car, in ticks.
    pub fn quickest(&self, stage: usize) -> Option<u32> {
        self.times.iter().filter(|t| t.0 == stage as u8).map(|t| t.2).min()
    }
    /// A time for a stage and a kind of car, kept if it is quicker than the one there, with the run that made it when there is
    /// one. Says whether it is the best so far.
    pub fn keep(&mut self, stage: usize, car: Which, ticks: u32, tape: Option<Tape>) -> bool {
        if self.time(stage, car).is_some_and(|t| t <= ticks) {
            return false;
        }
        self.times.retain(|t| !(t.0 == stage as u8 && t.1 == car as u8));
        self.times.push((stage as u8, car as u8, ticks));
        self.ghosts.retain(|g| !(g.0 == stage as u8 && g.1 == car as u8));
        if car == Which::Rally && let Some(word) = tape.map(|t| t.write()).filter(|w| Tape::read(w).is_some()) {
            self.ghosts.push((stage as u8, car as u8, word));
        }
        true
    }
    /// One line of a record. Says whether it is one of these.
    pub fn read_line(&mut self, line: &str) -> bool {
        let mut words = line.split_ascii_whitespace();
        if words.clone().next()==Some("drive-lookout") {
            if let Some(car)=words.nth(1).and_then(Which::from_id)
                && words.next().is_none() && !self.lookout.contains(&car) {
                self.lookout.push(car);
            }
            return true;
        }
        let Some(kind @ ("drive-stage" | "drive-ghost")) = words.next() else { return false };
        let (Some(stage), Some(car)) = (words.next().and_then(|w| {
            if w == super::strip::ID && kind == "drive-stage" { Some(super::strip::RECORD) }
            else if w == super::karting::ID && kind == "drive-stage" { Some(super::karting::RECORD) }
            else { NAMES.iter().position(|n| *n == w) }
        }), words.next().and_then(Which::from_id)) else { return true };
        let Some(last) = words.next() else { return true };
        if words.next().is_some() || !last.bytes().all(|b| b.is_ascii_graphic()) || last.len() > 24_000 {
            return true;
        }
        if kind == "drive-stage" {
            if let Ok(ticks) = last.parse::<u32>() {
                self.times.retain(|t| !(t.0 == stage as u8 && t.1 == car as u8));
                self.times.push((stage as u8, car as u8, ticks.max(1)));
            }
        } else if car == Which::Rally && Tape::read(last).is_some() {
            self.ghosts.retain(|g| !(g.0 == stage as u8 && g.1 == car as u8));
            self.ghosts.push((stage as u8, car as u8, last.to_string()));
        }
        true
    }
    /// Its lines, for a record that a player keeps.
    pub fn write(&self) -> String {
        let mut out = String::new();
        for car in &self.lookout {
            out.push_str(&format!("drive-lookout {}\n",car.id()));
        }
        for &(stage, car, ticks) in &self.times {
            let name = if usize::from(stage) == super::strip::RECORD { Some(&super::strip::ID) }
                else if usize::from(stage) == super::karting::RECORD { Some(&super::karting::ID) } else { NAMES.get(usize::from(stage)) };
            if let (Some(name), Some(car)) = (name, Which::from_id(which_id(car))) {
                out.push_str(&format!("drive-stage {name} {} {ticks}\n", car.id()));
            }
        }
        for &(stage, car, ref word) in &self.ghosts {
            if let (Some(name), Some(car)) = (NAMES.get(usize::from(stage)), Which::from_id(which_id(car))) {
                out.push_str(&format!("drive-ghost {name} {} {word}\n", car.id()));
            }
        }
        out
    }
}

fn which_id(car: u8) -> &'static str {
    ["tug", "truck", "rally", "tourer", "buggy", "coupe", "kart", "arc", "flux", "jade", "odyssey", "plough"][usize::from(car.min(11))]
}

/// One driver's go at a stage.
pub struct Run {
    pub stage: Arc<Placed>,
    /// Which of [`NAMES`].
    pub index: usize,
    pub car: Which,
    /// How far along it the car is, and how far to the right of its middle.
    pub along: f64,
    pub off: f64,
    furthest: f64,
    /// Ticks since the arch.
    ticks: u32,
    next: usize,
    splits: Vec<u32>,
    caller: Caller,
    tape: Tape,
    away: f64,
    still: f64,
    /// Whether it was the best, and seconds the time still stands at the finish.
    result: Option<(bool, f64)>,
    /// Seconds of the plate's fading, once the driver is out.
    leaving: Option<f64>,
    ghost: Option<Box<Ghost>>,
}

struct Ghost {
    racer: Racer,
    reel: Reel,
}

/// What one tick of a run said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Step {
    gate: bool,
    best: bool,
    over: bool,
}

/// What the plate of one driver shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnStage {
    pub name: &'static str,
    /// Metres from the start arch, the whole length, and how far the car is from the line.
    pub along: f64,
    pub length: f64,
    pub off: f64,
    pub seconds: f64,
    /// The time at the finish, and whether it was the best.
    pub result: Option<(f64, bool)>,
}

impl Run {
    fn enter(stage: Arc<Placed>, index: usize, car: Which, pos: V3, speed: f64, records: &Records, land: &dyn Land) -> Run {
        let begins = stage.road.begins();
        let (along, off) = stage.road.course.line.nearest([pos.x, pos.z], begins, NEAR);
        // Only a run made in the rally car is played again: that is the car a replay is drawn as.
        let ghost = (car == Which::Rally)
            .then(|| records.ghosts.iter().find(|g| g.0 == index as u8 && g.1 == car as u8))
            .flatten()
            .and_then(|g| Tape::read(&g.2))
            .map(|tape| {
                let mut racer = Racer::new(&stage.road, land);
                // It sets off from the arch as the driver does, rolling.
                racer.wheels.car.vel = racer.wheels.car.att.forward() * speed.max(0.0);
                Box::new(Ghost { racer, reel: Reel::new(tape) })
            });
        Run { stage, index, car, along, off, furthest: along, ticks: 0, next: 0, splits: Vec::new(), caller: Caller::default(), tape: Tape::default(), away: 0.0, still: 0.0, result: None, leaving: None, ghost }
    }

    fn seconds(&self) -> f64 {
        f64::from(self.ticks) * DT
    }
    /// The bends that are up now.
    fn notes(&self) -> &[crate::course::bends::Note] {
        if self.leaving.is_some() { &[] } else { self.caller.up(&self.stage.road.notes) }
    }
    /// How far ahead of the best run's clock the driver is at the last gate they have both passed, in seconds.
    fn against(&self) -> Option<f64> {
        let then = self.ghost.as_ref()?.reel.tape.splits.get(self.splits.len().checked_sub(1)?)?;
        Some((f64::from(*self.splits.last()?) - f64::from(*then)) * DT)
    }
    /// How much of the plate is there.
    fn show(&self) -> f32 {
        self.leaving.map_or(1.0, |left| (left / FADE) as f32)
    }

    /// One tick. `before` and `pos` are where the car was and is, `held` what it was given, `speed` how fast it goes.
    fn step(&mut self, pos: V3, before: V3, held: Held, speed: f64, land: &dyn Land, records: &mut Records) -> Step {
        if let Some(left) = &mut self.leaving {
            *left -= DT;
            return Step { over: *left <= 0.0, ..Default::default() };
        }
        if let Some((_, left)) = &mut self.result {
            *left -= DT;
            if *left <= 0.0 {
                self.leaving = Some(FADE);
            }
            return Step::default();
        }
        self.ticks = self.ticks.saturating_add(1);
        // Only a run in the rally car can be played again.
        if self.car == Which::Rally {
            self.tape.push(held);
        }
        let line = &self.stage.road.course.line;
        (self.along, self.off) = line.nearest([pos.x, pos.z], self.along, NEAR);
        self.furthest = self.furthest.max(self.along);
        if let Some(ghost) = &mut self.ghost {
            let held = ghost.reel.next().unwrap_or_default();
            ghost.racer.tick(held, &self.stage.road, land);
            // It goes as it went, or it does not go at all: a tape from before the car or the road was changed, or a run
            // made on a wet day and played on a dry one.
            let (now, then) = (&ghost.racer.run.splits, &ghost.reel.tape.splits);
            if now.last().is_some_and(|t| then.get(now.len() - 1).is_none_or(|&due| t.abs_diff(due) > DRIFT)) {
                self.ghost = None;
            }
        }
        self.caller.follow(&self.stage.road.notes, &CARE, self.along, speed);
        let gates = &self.stage.road.course.gates;
        let gate = gates.get(self.next).copied();
        if gate.is_some_and(|g| g.passed(before, pos)) {
            self.next += 1;
            self.splits.push(self.ticks);
            if self.next == gates.len() {
                let tape = (self.car == Which::Rally).then(|| {
                    let mut tape = std::mem::take(&mut self.tape);
                    tape.splits.clone_from(&self.splits);
                    tape
                });
                let best = records.keep(self.index, self.car, self.ticks, tape);
                self.result = Some((best, SHOWN));
                self.ghost = None;
                return Step { best, ..Default::default() };
            }
            return Step { gate: true, ..Default::default() };
        }
        // A gate gone round, not through: nothing is kept of this go, and nothing is said.
        let arch = self.stage.road.begins();
        let round = gate.is_some_and(|g| self.along > g.along + 40.0);
        self.away = if self.off.abs() > AWAY { self.away + DT } else { 0.0 };
        self.still = if speed < 0.6 { self.still + DT } else { 0.0 };
        if round || self.away >= LONG || self.still >= STILL || self.along < self.furthest - BACK || self.along < arch - 8.0 {
            self.leaving = Some(FADE);
            self.ghost = None;
        }
        Step::default()
    }
}

/// The stages as one Free Drive has them.
#[derive(Default)]
pub struct Stages {
    /// Every stage laid on the map, once the drive begins on a map that has roads.
    pub(crate) survey: Option<Survey>,
    /// What each driver is in. Either can be in a stage while the other is elsewhere.
    pub runs: [Option<Run>; 2],
    pub records: Records,
    /// The one a driver has just left, so that the way is not laid back to it.
    recent: Option<Arc<Placed>>,
    /// Where each car was on the tick before.
    was: [V3; 2],
    pub(super) heard: Vec<Heard>,
    pub(super) star: [u16;2],
    /// A best time on Hatcher Pass in the rally car, for the record the rally kept before stages were places.
    hatcher: Option<(f64, Tape)>,
}

fn index_of(placed: &Placed) -> usize {
    NAMES.iter().position(|n| *n == placed.name).unwrap_or(0)
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

impl Wheels {
    /// Whether this driver is in a stage, and how it stands.
    pub fn stage(&self, seat: usize) -> Option<OnStage> {
        let run = self.stages.runs[seat].as_ref()?;
        Some(OnStage {
            name: run.stage.name,
            along: run.along - run.stage.road.begins(),
            length: run.stage.length(),
            off: run.off.abs(),
            seconds: run.seconds(),
            result: run.result.map(|(best, _)| (run.seconds(), best)),
        })
    }
    /// The best time kept for a stage and a kind of car, in seconds.
    pub fn stage_best(&self, name: &str, which: Which) -> Option<f64> {
        let index = NAMES.iter().position(|n| *n == name)?;
        self.stages.records.time(index, which).map(|t| f64::from(t) * DT)
    }
    /// Every stage with where its start is and the best time over every car, in seconds.
    pub fn stage_starts(&self) -> Vec<(&'static str, [f64; 2], Option<f64>)> {
        self.stages.survey.iter().flat_map(|s| s.iter()).map(|p| (p.name, p.at, self.stages.quickest(p))).collect()
    }
    /// A stage's road, its bends and where its arches stand: for tests and for pictures.
    pub fn stage_road(&self, name: &str) -> Option<&Road> {
        self.stages.survey.iter().flat_map(|s| s.iter()).find(|p| p.name == name).map(|p| p.road.as_ref())
    }
    /// Whether a stage follows roads that nobody has paved.
    pub fn stage_loose(&self, name: &str) -> Option<bool> {
        self.stages.survey.iter().flat_map(|s| s.iter()).find(|p| p.name == name).map(|p| p.loose)
    }
    /// What stands at every stage near a place: for tests and for pictures.
    pub fn stage_scenery(&self, eye: V3) -> Vec<Body> {
        scene(self, eye)
    }

    /// The best time kept for a stage over every kind of car, in seconds.
    pub fn stage_quickest(&self, name: &str) -> Option<f64> {
        let index = NAMES.iter().position(|n| *n == name)?;
        self.stages.records.quickest(index).map(|t| f64::from(t) * DT)
    }

    /// Lay the guide line to the nearest start that is not the one just driven. Says whether there is one.
    pub fn guide_to_rally(&mut self, land: &dyn Land) -> bool {
        let Some(survey) = self.stages.survey.clone() else { return false };
        if self.is_walking() || self.craft().is_some() || self.jet_for(0).is_some() {
            return false;
        }
        let at = [self.car.pos.x, self.car.pos.z];
        let near = |p: &Arc<Placed>| sq(p.at[0] - at[0]) + sq(p.at[1] - at[1]);
        let just = self.stages.recent.clone().or_else(|| self.stages.runs[0].as_ref().map(|r| Arc::clone(&r.stage)));
        let Some(placed) = survey.iter().filter(|p| just.as_ref().is_none_or(|j| !Arc::ptr_eq(j, p))).min_by(|a, b| near(a).total_cmp(&near(b))) else { return false };
        let Some(built) = land.built() else { return false };
        match Navigation::plan(&built.roads, at, placed.at) {
            Some(route) => {
                self.explore.navigation = Some(route);
                true
            }
            None => false,
        }
    }

    /// Free Drive for Hatcher Pass from the menu: in the rally car, rolling up to its start arch, in the world and the season
    /// that Free Drive has, with what the player has found so far.
    pub fn rally_drive(land: &dyn Land, saved: Option<&DriveSave>, paired: bool) -> Option<Wheels> {
        let hatcher = Arc::clone(survey(land).get(HATCHER)?);
        // As far back as the road allows, and never less than forty metres.
        let (at, heading) = [150.0, 110.0, 70.0, 40.0].into_iter().find_map(|back| hatcher.approach(land, back))?;
        let mut save = saved.cloned().unwrap_or_default();
        (save.has_saved, save.pacific, save.level, save.at, save.heading, save.which, save.wear) = (true, false, None, at, heading, Which::Rally, 0.0);
        let mut w = Wheels::free_drive(land, Some(&save));
        w.car.vel = w.car.att.forward() * 9.0;
        w.explore.map_view = MapView::Mini;
        if let Some(world) = &mut w.world {
            world.save_dirty = true;
            if paired {
                world.joined = true;
                world.parked_choice = Some(Which::Rally);
                w.add_second_player(land);
            }
        }
        Some(w)
    }

    /// A time for a stage that was kept somewhere else, with the run that made it, if it is quicker than the one here.
    pub fn keep_stage_time(&mut self, name: &str, which: Which, seconds: f64, tape: Option<Tape>) -> bool {
        let Some(index) = NAMES.iter().position(|n| *n == name) else { return false };
        let ticks = (seconds / DT).round() as u32;
        self.stages.records.keep(index, which, ticks, tape)
    }

    /// What has happened on a stage since this was last asked.
    pub fn take_stage_heard(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.stages.heard)
    }
    /// The run that has just set the record for Hatcher Pass in the rally car, for the record the rally kept before.
    pub fn take_hatcher_best(&mut self) -> Option<(f64, Tape)> {
        self.stages.hatcher.take()
    }

    /// Out of a stage, as chosen: the plate fades, and that is all.
    pub(crate) fn leave_stage(&mut self, seat: usize) {
        if let Some(run) = &mut self.stages.runs[seat] {
            run.leaving.get_or_insert(FADE);
            run.ghost = None;
        }
    }

    /// Out of a stage at once, with nothing shown: the driver has gone somewhere else, on foot or in the air.
    pub(crate) fn drop_stage(&mut self, seat: usize) {
        if let Some(run) = self.stages.runs[seat].take() {
            self.stages.recent = Some(run.stage);
        }
    }

    /// Where a driver who asks to be put back on the road while in a stage is put: on the stage's own line, as far along as
    /// they were, facing its way. The clock runs on.
    pub(crate) fn stage_place(&self, seat: usize) -> Option<([f64; 2], f64)> {
        let run = self.stages.runs[seat].as_ref()?;
        let line = &run.stage.road.course.line;
        let (at, heading) = line.at(run.along.clamp(0.0, line.length() - 1.0));
        Some((at, heading))
    }

    /// What a car runs into near a stage's start: the feet of the arches, and the cars and people there. Nothing far from one.
    pub(crate) fn stage_solids(&self, pos: V3) -> Vec<Solid> {
        let mut out = Vec::new();
        for placed in self.stages.survey.iter().flat_map(|s| s.iter()) {
            if placed.road.arches().iter().any(|([x, _, z], _)| sq(x - pos.x) + sq(z - pos.z) < sq(150.0)) {
                out.extend_from_slice(&placed.solids);
            }
        }
        out
    }

    /// One tick of the stages for one driver, after the car has gone from where it was with `held`.
    pub(crate) fn stage_step(&mut self, seat: usize, held: Held, land: &dyn Land) {
        let Some(survey) = self.stages.survey.clone() else { return };
        let (pos, which, speed) = match seat {
            0 if !self.is_walking() && self.craft().is_none() && self.jet_for(0).is_none() => (self.car.pos, self.which, self.car.speed()),
            1 if self.companion().is_some_and(|c| c.person().is_none()) && self.jet_for(1).is_none() => {
                let c = self.companion().expect("there is one");
                (c.car.pos, c.which, c.car.speed())
            }
            _ => {
                self.drop_stage(seat);
                return;
            }
        };
        let before = std::mem::replace(&mut self.stages.was[seat], pos);
        self.stages.star[seat]=self.stages.star[seat].saturating_sub(1);
        if self.strip.present() && super::rough::summit(pos) && !self.stages.records.lookout.contains(&which) {
            self.stages.records.lookout.push(which);
            if let Some(world)=&mut self.world { world.save_dirty=true; }
            self.stages.star[seat]=360;
            self.stages.heard.push(Heard::Finish { best:true });
        }
        // Another car is another go: what is kept is kept for the kind of car.
        if self.stages.runs[seat].as_ref().is_some_and(|run| run.car != which) {
            self.drop_stage(seat);
        }
        if self.stages.runs[seat].is_none() {
            // Through the arch, forwards, having come to it: not set down past it.
            let Some(placed) = survey.iter().find(|p| {
                sq(p.start.at.x - pos.x) + sq(p.start.at.z - pos.z) < sq(80.0) && sq(p.start.at.x - before.x) + sq(p.start.at.z - before.z) < sq(80.0) && p.start.passed(before, pos)
            }) else { return };
            self.stages.recent = None;
            self.stages.runs[seat] = Some(Run::enter(Arc::clone(placed), index_of(placed), which, pos, speed, &self.stages.records, land));
            return;
        }
        let (step, hatcher) = {
            let stages = &mut self.stages;
            let run = stages.runs[seat].as_mut().expect("it is in one");
            let step = run.step(pos, before, held, speed, land, &mut stages.records);
            // The rally kept its own record of this stage before stages were places: it goes on counting.
            let hatcher = (step.best && run.index == HATCHER && run.car == Which::Rally)
                .then(|| stages.records.ghosts.iter().find(|g| g.0 == HATCHER as u8).and_then(|g| Tape::read(&g.2)).map(|tape| (run.seconds(), tape)))
                .flatten();
            (step, hatcher)
        };
        if step.gate {
            self.stages.heard.push(Heard::Gate);
        }
        if step.best {
            self.stages.heard.push(Heard::Finish { best: true });
            self.stages.hatcher = hatcher.or_else(|| self.stages.hatcher.take());
            if let Some(world) = &mut self.world {
                world.save_dirty = true;
            }
        }
        if step.over {
            self.drop_stage(seat);
        }
    }

    /// The best run, driving along beside this driver: what is drawn of it, and how much of it. It fades when it is close and
    /// when it is far, as the rally's does.
    pub(crate) fn stage_ghost(&self, pane: usize) -> Option<(Vec<Body>, f32)> {
        use guns_core::math::smoothstep;
        let ghost = self.stages.runs[pane].as_ref()?.ghost.as_ref()?;
        let gap = (ghost.racer.wheels.car.pos - self.frame_for(pane).player.pos).length();
        let fade = smoothstep(gap, 3.5, 11.0) * (1.0 - smoothstep(gap, 85.0, 135.0));
        (gap < 140.0 && fade > 0.01).then(|| (ghost.racer.wheels.bodies(), fade as f32))
    }

    /// Sets the second driver down somewhere, standing and facing that way: for tests and for pictures.
    pub fn stand_second(&mut self, at: [f64; 2], heading: f64, land: &dyn Land) {
        self.reset_driver(1, at, heading, land);
    }

    /// Where a car stands that rolls up to a stage's arch from `back` metres before it: for the menu, for tests and for
    /// pictures. Nothing when the stage begins on a road too short to stand back on.
    pub fn stage_approach(&self, name: &str, back: f64, land: &dyn Land) -> Option<([f64; 2], f64)> {
        self.stages.survey.iter().flat_map(|s| s.iter()).find(|p| p.name == name)?.approach(land, back)
    }
    /// Where the flag at the junction before a stage stands, and which way the traffic that the sign there faces is
    /// going: for pictures, from a car that is coming to the junction.
    pub fn stage_junction(&self, name: &str) -> Option<([f64; 2], f64)> {
        let placed = self.stages.survey.iter().flat_map(|s| s.iter()).find(|p| p.name == name)?;
        placed.signs.iter().find(|b| b.shape == Shape::StageFlag).map(|b| ([b.at.x, b.at.z], b.turn.forward().heading()))
    }
    /// Whether this driver's plate is on its way out.
    pub fn stage_leaving(&self, seat: usize) -> bool {
        self.stages.runs[seat].as_ref().is_some_and(|r| r.leaving.is_some())
    }
    /// Where the guide line that was laid ends, if one is laid.
    pub fn guide_end(&self) -> Option<[f64; 2]> {
        self.explore.navigation.as_ref().and_then(|nav| nav.path.last().copied())
    }
    /// Whether the best run is driving beside this driver now.
    pub fn stage_has_ghost(&self, seat: usize) -> bool {
        self.stages.runs[seat].as_ref().is_some_and(|r| r.ghost.is_some())
    }

    /// Whether this driver is in a stage.
    pub fn in_stage(&self, seat: usize) -> bool {
        self.stages.runs[seat].is_some()
    }

    /// Once for each picture: the best run is drawn where it is between one tick and the next.
    pub(crate) fn stages_follow(&mut self, blend: f64, dt: f64) {
        for ghost in self.stages.runs.iter_mut().flatten().filter_map(|r| r.ghost.as_deref_mut()) {
            ghost.racer.wheels.follow(blend, dt);
        }
    }
}

impl Stages {
    fn quickest(&self, placed: &Placed) -> Option<f64> {
        self.records.quickest(index_of(placed)).map(|t| f64::from(t) * DT)
    }
}

impl Placed {
    /// Where a car stands that rolls up to the arch: `back` metres before it, on the road that the stage leaves, facing its way.
    fn approach(&self, land: &dyn Land, back: f64) -> Option<([f64; 2], f64)> {
        let lead = Lead::of(&self.road, land)?;
        let roads = &land.built()?.roads;
        (back <= lead.room(roads, self.road.begins())).then(|| lead.before(roads, self.road.begins(), back))
    }
}

/// What stands at the stages near `eye`: the arches from far off, so that one is the thing to drive to, and everything else
/// from nearer. What is far costs nothing.
pub(crate) fn scene(w: &Wheels, eye: V3) -> Vec<Body> {
    let mut out = Vec::new();
    for placed in w.stages.survey.iter().flat_map(|s| s.iter()) {
        let near = |b: &Body, reach: f64| sq(b.at.x - eye.x) + sq(b.at.z - eye.z) < sq(reach);
        if placed.scene.iter().chain(&placed.signs).any(|b| near(b, 760.0)) {
            out.extend(placed.scene.iter().filter(|b| near(b, if b.shape == Shape::StageArch { 750.0 } else { 450.0 })).flat_map(|b| w.trackside(*b).into_iter().flatten()));
            out.extend(placed.signs.iter().filter(|b| near(b, 450.0)));
        }
        if placed.boards.iter().any(|b| near(b, 300.0)) {
            out.extend(placed.boards.iter().filter(|b| near(b, 270.0)));
        }
    }
    out
}

/// Paper at the arch for a driver who has just come through the finish, for as long as the time stands there.
pub(crate) fn confetti(w: &Wheels, eye: V3) -> Vec<Body> {
    const PAPER: [[f32; 3]; 4] = [[1.0, 0.22, 0.05], [1.0, 0.86, 0.2], [0.25, 0.75, 1.0], [0.95, 0.95, 0.95]];
    let mut out = Vec::new();
    for run in w.stages.runs.iter().flatten() {
        let Some((_, left)) = run.result else { continue };
        let ([x, y, z], heading) = run.stage.road.arches()[1];
        if sq(x - eye.x) + sq(z - eye.z) > sq(320.0) {
            continue;
        }
        let since = SHOWN - left;
        let (s, c) = sin_cos(heading);
        for k in 0..48usize {
            // Each piece leaves the board over the road at its own angle, flutters down, and is gone.
            let turn = k as f64 * 2.399_963_229_728_653;
            let (lean, fall) = (0.25 + 0.75 * ((k * 7 % 11) as f64 / 11.0), 0.55 + 0.45 * ((k * 5 % 13) as f64 / 13.0));
            let reach = 1.5 + 5.5 * since * lean;
            let (swing, side) = sin_cos(turn);
            let (along, across) = (reach * swing * 1.8, reach * side);
            let spin = since * (3.0 + 2.0 * fall) + turn;
            out.push(Body {
                shape: Shape::Stone,
                at: v3(x + s * along + c * across, y + 5.6 - 1.2 * fall * since * since - 0.4 * since, z + c * along - s * across),
                turn: Quat::from_heading_pitch_bank(spin, spin * 0.7, spin * 1.3),
                scale: 0.16,
                tint: PAPER[k % 4],
                pose: [0.0; 4],
                vel: V3::ZERO,
            });
        }
    }
    out
}

/// The stage's plate: the rally's own, at the top of a pane, with the time at the finish and BEST when it is.
pub(crate) fn plate(o: &mut Overlay, w: &Wheels, pane: usize, glass: Option<Glass>) {
    if w.stages.star[pane]==0 && w.stages.runs[pane].is_none() { return }
    let rect = if w.panes() == 2 {
        let [x, y, width, height] = guns_render::panes::cut((o.width as u32, HEIGHT as u32), 2)[pane].map(|n| n as f32);
        let k = (width / 650.).min(height / 720.).min(1.) * 0.85;
        [y + 100.0 * k, k, x, width]
    } else {
        let room = crate::course::page::Room::new(o.width, glass);
        [room.top, room.k, 0., o.width]
    };
    if w.stages.star[pane]>0 {
        let [top,k,left,wide]=rect;
        let points:[_;10]=std::array::from_fn(|i| {
            let (s,c)=sin_cos(i as f64*core::f64::consts::TAU/10.);
            let r=k*if i%2==0 { 41. } else { 19. };
            [left+wide*0.5+r*s as f32,top+46.*k-r*c as f32]
        });
        o.polygon(&points,[1.,0.66,0.015,1.]);
        for i in 0..10 { o.line(points[i],points[(i+1)%10],2.*k,[0.36,0.13,0.,1.]); }
    }
    let Some(run) = w.stages.runs[pane].as_ref() else { return };
    let show = run.show();
    let from = o.mark();
    if let Some((best, _)) = run.result {
        let [top, k, left, wide] = rect;
        let words = clock(run.seconds());
        let span = 300.0 * k;
        let x = left + (wide - span) * 0.5;
        o.lens([x, top], [span, 112.0 * k], 48.0 * k, faded(CARD, show));
        o.text(&words, [x + 0.5 * span, top + (if best { 2.0 } else { 16.0 }) * k], Align::Middle, 32.0 * k, faded(WHITE, show));
        if best {
            o.text("BEST", [x + 0.5 * span, top + 52.0 * k], Align::Middle, 21.0 * k, faded(GREEN, show));
        }
    } else {
        strip(o, run.notes(), rect, run.seconds(), run.against(), None, show);
    }
    o.shade_since(from, EDGE);
}

/// A map as it is being drawn: where a place is on it, which part of the land is on it, and how big it is.
pub(crate) struct Map<'a> {
    pub to_px: &'a dyn Fn([f64; 2]) -> [f32; 2],
    pub range: &'a dyn Fn(f64) -> bool,
    pub origin: [f32; 2],
    pub side: f32,
    pub r: f32,
    pub full: bool,
}

/// Rally signs on the round map and on the big one, each with the best time there.
pub(crate) fn marks(o: &mut Overlay, w: &Wheels, map: &Map) {
    let Map { to_px, range, origin, side, r, full } = *map;
    const FLAG: Ink = [0.78, 0.045, 0.020, 0.95];
    if w.strip.present() {
        if let Some(at) = w.kart_line().filter(|at| range(at[1])) {
            let [x,y] = to_px(at);
            crate::sheet::icon(o,crate::sheet::Icon::Kart,[x-2.*r,y-2.*r],4.*r,WHITE);
        }
        for start in [super::rough::LINE[0], super::strip::lane(0,0.).0] {
            if range(start[1]) {
                let [x,y] = to_px(start);
                for (a,b,ink) in [(-1.,-1.,FLAG),(0.,-1.,WHITE),(-1.,0.,WHITE),(0.,0.,FLAG)] {
                    o.panel([x+a*r,y+b*r],[r+0.4,r+0.4],0.,ink);
                }
            }
        }
    }
    let mut row = 0;
    for placed in w.stages.survey.iter().flat_map(|s| s.iter()) {
        if !range(placed.at[1]) {
            continue;
        }
        let [x, y] = to_px(placed.at);
        let s = if full { 1.5 * r } else { 1.2 * r };
        // A chequered flag the size of a map mark.
        for (a, b, ink) in [(-1., -1., FLAG), (0., -1., WHITE), (-1., 0., WHITE), (0., 0., FLAG)] {
            o.panel([x + a as f32 * s, y + b as f32 * s], [s + 0.4, s + 0.4], 0.0, ink);
        }
        if !full {
            continue;
        }
        // The line itself, so that one can see where a stage goes before driving to it.
        let line = &placed.road.course.line;
        let mut a = line.points[0];
        for b in line.points.iter().step_by(8).skip(1).chain(line.points.last()) {
            o.line(to_px(a), to_px(*b), 2.0, [FLAG[0], FLAG[1], FLAG[2], 0.7]);
            a = *b;
        }
        let Some(best) = w.stages.quickest(placed) else { continue };
        let size = 13.5_f32.min(side * 0.018);
        let end = origin[0] + side * 0.97;
        let top = origin[1] + side * (0.70 + row as f32 * 0.036);
        let words = format!("{}  {}", placed.title, clock(best));
        let start = end - Overlay::text_width(&words, size) - 5.0;
        o.line([x, y], [start, top - size * 0.5], 1.3, [FLAG[0], FLAG[1], FLAG[2], 0.56]);
        o.text(&words, [end, top], Align::Right, size, FLAG);
        row += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quicker_time_is_kept_and_a_slower_one_is_not() {
        let mut records = Records::default();
        assert!(records.keep(0, Which::Truck, 9_000, None));
        assert!(!records.keep(0, Which::Truck, 9_600, None));
        assert!(records.keep(0, Which::Truck, 8_000, None));
        assert_eq!(records.times, [(0, Which::Truck as u8, 8_000)]);
        assert_eq!(records.quickest(0), Some(8_000));
        assert!(records.ghosts.is_empty(), "only the rally car's run is kept to be played");
        // Another kind of car has its own time.
        assert!(records.keep(0, Which::Rally, 7_000, None));
        assert_eq!((records.time(0, Which::Truck), records.time(0, Which::Rally), records.quickest(0)), (Some(8_000), Some(7_000), Some(7_000)));
    }

    #[test]
    fn what_is_kept_comes_back_and_what_is_spoiled_costs_its_own_line() {
        let mut records = Records::default();
        let mut tape = Tape::default();
        for k in 0..900u32 {
            tape.push(Held { levers: [crate::course::tape::round(f64::from(k % 7) / 7.0), 50, 0], switches: 0 });
        }
        tape.splits = vec![40, 900];
        assert!(records.keep(HATCHER, Which::Rally, 900, Some(tape)));
        assert!(records.keep(0, Which::Tourer, 12_000, None));
        let text = records.write();
        let mut back = Records::default();
        for line in ["drive-at 1 2 3", "drive-stage nowhere rally 5", "drive-stage potter-marsh spaceship 5", "drive-stage bird-creek truck", "drive-ghost bird-creek truck AAAA"]
            .into_iter().chain(text.lines()) {
            let ours = line.starts_with("drive-stage") || line.starts_with("drive-ghost");
            assert_eq!(back.read_line(line), ours, "{line}");
        }
        assert_eq!(back, records);
        // A record with these in it is read back whole.
        let mut drive = crate::wheels::save::DriveSave::read(b"drive-at 1 2 3\ndrive-car truck 1 0\n");
        drive.stages = records.clone();
        let again = crate::wheels::save::DriveSave::read(drive.write().as_bytes());
        assert_eq!(again.stages, records);
    }
}
