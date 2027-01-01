//! What is written over each corner of the picture: health, shots, everybody's scores, who got whom, the count-in and the
//! board at the end. And one line at the foot of the display that says how the machine is keeping up.

use super::rules::{Grade, OfGun, Rule};
use super::show::Show;
use super::{Fighter, Shootout, Stage, colours};
use crate::couch::PLACES;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, WHITE};
use crate::timing::Second;
use guns_render::hall::Cost;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const DARK: Ink = [0.0, 0.01, 0.02, 1.0];
const ARMOUR: Ink = [0.72, 0.84, 1.0, 1.0];
/// Clear of the edges that a television may cut off.
const SIDE: f32 = 44.0;

/// How far off a shot goes, as a share of how much further it goes at a run.
fn loose(f: &Fighter) -> f32 {
    let (still, moving) = (Rule::Gun(f.gun, OfGun::Spread).radians(), Rule::Gun(f.gun, OfGun::Moving).radians());
    ((moving - still) * f.speed().min(1.0) / still) as f32
}

fn ink(colour: [f32; 3], solid: f32) -> Ink {
    [colour[0], colour[1], colour[2], solid]
}

/// One corner of the display, in the overlay's units.
struct Corner<'a> {
    left: f32,
    top: f32,
    wide: f32,
    high: f32,
    k: usize,
    f: &'a Fighter,
}

impl Corner<'_> {
    fn middle(&self) -> f32 {
        self.left + 0.5 * self.wide
    }
}

/// What the game outside knows of the last picture.
#[derive(Clone, Copy, Default)]
pub struct Facts {
    pub timing: Option<Second>,
    pub cost: Option<Cost>,
    /// The size the hangar was drawn at.
    pub scene: (u32, u32),
}

pub fn draw(o: &mut Overlay, game: &Shootout, show: &Show, facts: Facts, display: (u32, u32)) {
    let k = HEIGHT / display.1.max(1) as f32;
    if let Stage::Over(since) = game.stage {
        board(o, game, since);
    }
    for (p, &place) in show.panes.iter().enumerate() {
        let [x, y, w, h] = show.corners[p].map(|n| n as f32 * k);
        let c = Corner { left: x, top: y, wide: w, high: h, k: place, f: &game.fighters[place] };
        let from = o.mark();
        frame(o, &c);
        if !game.is_over() {
            health(o, &c);
            shots(o, &c);
            scores(o, &c, game);
            clock(o, &c, game);
            cross(o, &c);
            marks(o, &c);
            states(o, &c, game);
        }
        o.shade_since(from, EDGE);
    }
    let from = o.mark();
    feed(o, game, show, k);
    join(o, game, show);
    o.shade_since(from, EDGE);
    let from = o.mark();
    timing(o, facts, show.panes.len());
    o.shade_since(from, EDGE);
}

/// The edges of a corner in its own colour, so that everybody knows which is theirs.
fn frame(o: &mut Overlay, c: &Corner) {
    let colour = colours()[c.k];
    let (l, t, r, b) = (c.left + 2.0, c.top + 2.0, c.left + c.wide - 2.0, c.top + c.high - 2.0);
    let wide = if c.f.down.is_some() { 2.0 } else { 4.0 };
    for (a, d) in [([l, t], [r, t]), ([r, t], [r, b]), ([r, b], [l, b]), ([l, b], [l, t])] {
        o.line(a, d, wide, ink(colour, 0.9));
    }
}

fn cross(o: &mut Overlay, c: &Corner) {
    if !c.f.up() {
        return;
    }
    let (m, up) = (c.middle(), c.top + 0.5 * c.high);
    let gap = 7.0 + 9.0 * loose(c.f);
    for (a, d) in [([m - gap - 12.0, up], [m - gap, up]), ([m + gap, up], [m + gap + 12.0, up]), ([m, up - gap - 12.0], [m, up - gap]), ([m, up + gap], [m, up + gap + 12.0])] {
        o.line(a, d, 3.0, WHITE);
    }
}

/// A mark that somebody was hit, and one that says where from.
fn marks(o: &mut Overlay, c: &Corner) {
    let (m, up) = (c.middle(), c.top + 0.5 * c.high);
    if let Some((left, head)) = c.f.hit {
        let colour = if head { AMBER } else { WHITE };
        let colour = [colour[0], colour[1], colour[2], (left / 0.3) as f32];
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            o.line([m + sx * 10.0, up + sy * 10.0], [m + sx * 19.0, up + sy * 19.0], 4.0, colour);
        }
    }
    if let Some((left, way)) = c.f.hurt {
        let (s, d) = (way.sin() as f32, way.cos() as f32);
        let from = [m + s * 84.0, up - d * 84.0];
        let to = [m + s * 112.0, up - d * 112.0];
        o.line(from, to, 8.0, [1.0, 1.0, 1.0, 0.9 * (left / 1.4) as f32]);
    }
}

fn health(o: &mut Overlay, c: &Corner) {
    let (left, foot) = (c.left + SIDE, c.top + c.high - SIDE);
    let (long, tall) = (190.0, 16.0);
    let most = Rule::Health.value() as f32;
    let left_health = c.f.health.clamp(0.0, most as f64) as f32;
    o.panel([left, foot - tall], [long, tall], 4.0, CARD);
    let colour = if left_health < 0.3 * most { AMBER } else { ink(colours()[c.k], 1.0) };
    o.panel([left, foot - tall], [(long * left_health / most).max(3.0), tall], 4.0, colour);
    o.text(&format!("{}", left_health.round()), [left + 6.0, foot - tall - 10.0], Align::Left, 34.0, WHITE);
    if c.f.armour > 0.0 {
        let share = (c.f.armour / Rule::Vest.value()) as f32;
        o.panel([left, foot - tall - 9.0], [long, 6.0], 3.0, CARD);
        o.panel([left, foot - tall - 9.0], [(long * share).max(3.0), 6.0], 3.0, ARMOUR);
    }
    // Nothing can hurt them yet: said, and for how long.
    if c.f.safe > 0.0 {
        let share = (c.f.safe / Rule::Safe.value()) as f32;
        o.text("SAFE", [left + 112.0, foot - tall - 10.0], Align::Left, 22.0, GREEN);
        o.panel([left, foot + 4.0], [long * share, 4.0], 2.0, GREEN);
    }
}

fn shots(o: &mut Overlay, c: &Corner) {
    let (right, foot) = (c.left + c.wide - SIDE, c.top + c.high - SIDE);
    let fill = Rule::Gun(c.f.gun, OfGun::Load).value();
    let (loading, share) = c.f.load.map_or((false, 0.0), |left| (true, 1.0 - left / fill));
    o.text(c.f.gun.name(), [right, foot - 82.0], Align::Right, 22.0, QUIET);
    let said = if loading { "FILLING".to_string() } else { c.f.shots.to_string() };
    o.text(&said, [right, foot - 18.0], Align::Right, 54.0, if loading || c.f.shots == 0 { QUIET } else { WHITE });
    let (long, tall) = (120.0, 6.0);
    o.panel([right - long, foot - tall], [long, tall], 3.0, CARD);
    o.panel([right - long, foot - tall], [(long * if loading { share } else { c.f.shots as f64 / Rule::Gun(c.f.gun, OfGun::Shots).value() } as f32).max(3.0), tall], 3.0, if loading { QUIET } else { WHITE });
}

/// All four scores, small: a chip in each colour with the place in it, and how many they have made fall.
fn scores(o: &mut Overlay, c: &Corner, game: &Shootout) {
    let (left, top) = (c.left + SIDE, c.top + SIDE);
    for (p, f) in game.fighters.iter().enumerate() {
        let at = left + 84.0 * p as f32;
        o.panel([at, top], [34.0, 34.0], 8.0, ink(colours()[p], 1.0));
        if p == c.k {
            for (a, d) in [([at, top], [at + 34.0, top]), ([at + 34.0, top], [at + 34.0, top + 34.0]), ([at + 34.0, top + 34.0], [at, top + 34.0]), ([at, top + 34.0], [at, top])] {
                o.line(a, d, 3.0, WHITE);
            }
        }
        o.text(&format!("{}", p + 1), [at + 17.0, top + 26.0], Align::Middle, 22.0, DARK);
        o.text(&format!("{}", f.stats.kills), [at + 44.0, top + 29.0], Align::Left, 30.0, if f.up() { WHITE } else { QUIET });
    }
}

fn clock(o: &mut Overlay, c: &Corner, game: &Shootout) {
    let top = c.top + SIDE + if c.wide < 760. { 58. } else { 0. };
    let left = (Rule::Minutes.value() * 60.0 - game.time).max(0.0);
    o.text(&format!("{}:{:02}", (left / 60.0).floor() as u32, (left % 60.0).floor() as u32), [c.middle(), top + 26.0], Align::Middle, 36.0, if left < 30.0 { AMBER } else { WHITE });
    o.text(&format!("FIRST TO {}", Rule::FirstTo.value() as u32), [c.middle(), top + 50.0], Align::Middle, 17.0, QUIET);
}

/// The count-in, a fall and coming back, and what the hands do until everybody has moved.
fn states(o: &mut Overlay, c: &Corner, game: &Shootout) {
    let (m, up) = (c.middle(), c.top + 0.5 * c.high);
    if let Stage::CountIn(count) = game.stage {
        o.panel([c.left, c.top], [c.wide, c.high], 0.0, [0.0, 0.0, 0.0, 0.35]);
        o.text(&format!("{}", count.ceil().max(1.0) as u32), [m, up + 44.0], Align::Middle, 110.0, WHITE);
        let (a, b): (&str, &str) = match c.f.device {
            guns_core::Device::Remote => ("RING: WALK AHEAD AND BACK, TURN", "MIDDLE: FIRE"),
            guns_core::Device::Keyboard => ("W A S D: WALK. I J K L: LOOK", "SPACE: FIRE"),
            guns_core::Device::Touch => return,
            _ => ("LEFT STICK: WALK. RIGHT STICK: LOOK", "EITHER TRIGGER: FIRE"),
        };
        o.text(a, [m, up + 124.0], Align::Middle, 24.0, WHITE);
        o.text(b, [m, up + 158.0], Align::Middle, 24.0, QUIET);
    } else if game.time < 0.7 {
        o.text("GO", [m, up + 40.0], Align::Middle, 96.0, GREEN);
    }
    if let Some(left) = c.f.down {
        o.panel([c.left, c.top], [c.wide, c.high], 0.0, [0.0, 0.0, 0.0, 0.55]);
        let who = game.feed.iter().rev().find(|fell| fell.whom == c.k).map(|fell| fell.who);
        match who {
            Some(k) => {
                o.panel([m - 150.0, up - 68.0], [46.0, 46.0], 10.0, ink(colours()[k], 1.0));
                o.text(&format!("{}", k + 1), [m - 127.0, up - 34.0], Align::Middle, 30.0, DARK);
                o.text("GOT YOU", [m - 88.0, up - 30.0], Align::Left, 44.0, WHITE);
            }
            None => o.text("DOWN", [m, up - 30.0], Align::Middle, 44.0, WHITE),
        }
        o.text(&format!("BACK IN {:.1}", left.max(0.0)), [m, up + 22.0], Align::Middle, 28.0, QUIET);
    }
}

/// Who got whom, the latest on top.
fn feed(o: &mut Overlay, game: &Shootout, show: &Show, k: f32) {
    let Some(&[_, _, w, _]) = show.corners.first() else { return };
    let right = (w as f32 * k).min(o.width) - SIDE;
    for (row, fell) in game.feed.iter().rev().take(4).enumerate() {
        let top = 96.0 + 44.0 * row as f32;
        let faint = (1.0 - fell.age / 6.0) as f32;
        let (a, b) = (ink(colours()[fell.who], faint), ink(colours()[fell.whom], faint));
        o.panel([right - 26.0, top], [26.0, 26.0], 6.0, b);
        o.text(&format!("{}", fell.whom + 1), [right - 13.0, top + 20.0], Align::Middle, 17.0, ink([0.0, 0.01, 0.02], faint));
        o.text("GOT", [right - 70.0, top + 20.0], Align::Middle, 20.0, [0.92, 0.95, 1.0, faint]);
        o.panel([right - 128.0, top], [26.0, 26.0], 6.0, a);
        o.text(&format!("{}", fell.who + 1), [right - 115.0, top + 20.0], Align::Middle, 17.0, ink([0.0, 0.01, 0.02], faint));
    }
}

/// On a corner that nobody has: how to join in.
fn join(o: &mut Overlay, game: &Shootout, show: &Show) {
    if show.panes.len() != 3 || game.is_over() {
        return;
    }
    // The fourth quarter of a display 1080 high, as the overlay measures it.
    let [x, y, w, h] = guns_render::hall::cut((o.width as u32, HEIGHT as u32), 4)[3];
    let (m, up) = (x as f32 + 0.5 * w as f32, y as f32 + 0.5 * h as f32);
    o.text("PRESS A TO JOIN", [m, up - 10.0], Align::Middle, 40.0, QUIET);
    o.text("OR THE MIDDLE OF THE REMOTE", [m, up + 30.0], Align::Middle, 22.0, QUIET);
}

/// The board at the end, with Again already lit.
fn board(o: &mut Overlay, game: &Shootout, since: f64) {
    let m = 0.5 * o.width;
    o.panel([0.0, 0.0], [o.width, HEIGHT], 0.0, [0.0, 0.01, 0.02, 0.80]);
    let (title, colour) = match game.won {
        Some(Some(k)) => (format!("PLAYER {} WINS", k + 1), ink(colours()[k], 1.0)),
        _ => ("DRAWN".to_string(), WHITE),
    };
    o.text(&title, [m, 200.0], Align::Middle, 68.0, colour);
    let by_time = game.fighters.iter().all(|f| f.stats.kills < Rule::FirstTo.value() as u32);
    let how = if by_time { "TIME".to_string() } else { format!("FIRST TO {}", Rule::FirstTo.value() as u32) };
    o.text(&how, [m, 240.0], Align::Middle, 24.0, QUIET);
    let mut order: Vec<usize> = (0..PLACES).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(game.fighters[k].stats.kills));
    o.text("FELL", [m + 250.0, 316.0], Align::Middle, 18.0, QUIET);
    o.text("HIT", [m + 410.0, 316.0], Align::Middle, 18.0, QUIET);
    for (row, &k) in order.iter().enumerate() {
        let f = &game.fighters[k];
        let top = 340.0 + 84.0 * row as f32;
        o.panel([m - 430.0, top], [56.0, 56.0], 12.0, ink(colours()[k], 1.0));
        o.text(&format!("{}", k + 1), [m - 402.0, top + 42.0], Align::Middle, 36.0, DARK);
        let who = if game.people[k] { format!("PLAYER {}", k + 1) } else { format!("COMPUTER, {}", grade(k).name()) };
        o.text(&who, [m - 350.0, top + 42.0], Align::Left, 32.0, WHITE);
        o.text(&format!("{}", f.stats.kills), [m + 150.0, top + 46.0], Align::Right, 46.0, WHITE);
        o.text(&format!("{}", f.stats.fell), [m + 250.0, top + 44.0], Align::Middle, 30.0, QUIET);
        let hit = if f.stats.shots == 0 { 0.0 } else { 100.0 * f.stats.hits as f32 / f.stats.shots as f32 };
        o.text(&format!("{}%", hit.round()), [m + 410.0, top + 44.0], Align::Middle, 30.0, QUIET);
    }
    // Again: lit from the first, and taking a press once the last shot has had time to go.
    let ready = since >= Rule::AgainAfter.value();
    let (top, size) = (HEIGHT - 176.0, [320.0, 80.0]);
    o.panel([m - 0.5 * size[0], top], size, 14.0, if ready { WHITE } else { CARD });
    o.text("AGAIN", [m, top + 56.0], Align::Middle, 42.0, if ready { DARK } else { WHITE });
    o.text("A, OR THE MIDDLE OF THE REMOTE", [m, top + 116.0], Align::Middle, 22.0, QUIET);
    o.text("MENU: BACK TO WHAT THERE IS TO FLY", [m, top + 148.0], Align::Middle, 22.0, QUIET);
}

fn grade(k: usize) -> Grade {
    super::SEATS[k]
}

/// How the machine is keeping up, read on the television itself: the processor's own times from the game, and what was
/// asked of the card, counted. How long the card took is not known here.
fn timing(o: &mut Overlay, facts: Facts, panes: usize) {
    let mut words = Vec::new();
    if let Some(t) = facts.timing {
        words.push(format!("{:5.1} PICTURES/S", t.pictures_per_second));
        words.push(format!("LONGEST GAP {:5.1} MS", t.worst_gap));
        words.push(format!("THINK {:.2} MS", t.cost.think));
        words.push(format!("DRAW {:.2} MS", t.cost.draw));
    }
    if let Some(c) = facts.cost {
        words.push(format!("TRIANGLES {} ({} A VIEW)", c.triangles, c.triangles / panes.max(1) as u32));
        words.push(format!("DRAW CALLS {}", c.calls));
        words.push(format!("PASSES {}", c.passes + 1));
        words.push(format!("DRAWN {}X{}", facts.scene.0, facts.scene.1));
    }
    o.text(&words.join("   "), [24.0, HEIGHT - 10.0], Align::Left, 15.0, QUIET);
}
