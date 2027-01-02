//! What is written over the mine in space, for one pilot, a couch of up to four, or two screens that share a shift: for each
//! pilot one dial with the way to what is next, the shield and the tool; one goal over the whole picture; and the keys that
//! matter just now.

use crate::comfort::Comfort;
use crate::hud::{CARD, QUIET, WHITE};
use crate::remote_art;
#[cfg(not(target_arch = "wasm32"))]
use crate::sheet;
use guns_core::Device;
use guns_render::overlay::{Align, HEIGHT, Overlay};
#[cfg(not(target_arch = "wasm32"))]
use guns_render::overlay::Ink;

#[cfg(not(target_arch = "wasm32"))]
use crate::hud::{AMBER, EDGE, GREEN};
#[cfg(not(target_arch = "wasm32"))]
use crate::mine::space::{RaidStage, Space, SpaceKind};
#[cfg(not(target_arch = "wasm32"))]
use crate::timing::Second;
#[cfg(not(target_arch = "wasm32"))]
use guns_render::panes::Rect;
#[cfg(not(target_arch = "wasm32"))]
use guns_render::space::Cost;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Default)]
pub struct Facts {
    pub link: Option<(usize, bool, bool, Device)>,
    pub timing: Option<Second>,
    pub cost: Option<Cost>,
    pub scene: (u32, u32),
}

#[cfg(not(target_arch = "wasm32"))]
const BEZEL: Ink = [0.14, 0.17, 0.21, 0.95];
#[cfg(not(target_arch = "wasm32"))]
const SHIELD_INK: Ink = [0.24, 0.86, 1.0, 0.95];
#[cfg(not(target_arch = "wasm32"))]
const ALERT_RED: Ink = [1.0, 0.24, 0.16, 0.98];

/// Single-pane overlay (delegates to `draw_panes`).
#[cfg(not(target_arch = "wasm32"))]
pub fn draw(o: &mut Overlay, space: &Space, facts: Facts, display: (u32, u32)) {
    let rect = [0, 0, display.0, display.1];
    draw_panes(o, space, &[rect], facts, display);
}

/// Keep the objective and its direction together on a phone.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn phone(o: &mut Overlay, space: &Space, seat: usize, g: &crate::glass::Glass, rects: &[Rect], height: u32) {
    let mid = o.width * 0.5;
    let k = crate::glass::marks(Some(g));
    let [_, top, _, foot] = g.clear(o.width);
    let words = match space.stage {
        RaidStage::Escaped { .. } => "MINE CLEARED".into(),
        RaidStage::MatchWon { winner, .. } => format!("PLAYER {} WON", winner + 1),
        RaidStage::Lost => "MINE COLLAPSED".into(),
        _ => goal(space).0,
    };
    sheet::reading(o, [mid, top+30.*k], k, &words, false);
    for (i, rect) in rects.iter().enumerate() {
        let [x,y,w,h] = rect.map(|n| n as f32 * HEIGHT / height.max(1) as f32);
        let pod = &space.pods[seat+i];
        let centre = x+w*0.5;
        if pod.alive {
            aim_pip(o, centre, y+h*0.5, pod.hit_flash as f32, pod.kill_flash as f32, rects.len()>1);
        }
        instruments(o, space, seat+i, [x+8., w-16.], foot.min(y+h)-8.*k, 0.72*k, k);
    }
    if rects.len()>1 { return; }
    let hint = if space.time < 5. { "SLIDE TO MOVE" } else if space.time < 10. { "HOLD STILL TO FIRE" }
        else { "SLIDE A SECOND THUMB TO LOOK" };
    if space.time < 15. { sheet::cue(o, hint, false, k); }
}

/// The one line over the picture: what the visit is for, and whether it is urgent.
#[cfg(not(target_arch = "wasm32"))]
fn goal(space: &Space) -> (String, bool) {
    if let Some(job) = space.contract {
        return (format!("{} OF {} ORE DELIVERED", job.delivered, job.quota), false);
    }
    let bay = space.banked_ore;
    match space.kind {
        SpaceKind::Deathmatch => (space.pods.iter().enumerate().map(|(i,p)| format!("P{}  {}", i+1, p.kills)).collect::<Vec<_>>().join("    "), false),
        SpaceKind::CoopRaid => match space.stage {
            RaidStage::Escape { timer } => (format!("GET OUT   {timer:.0} S"), true),
            _ if space.has_blue_key && space.has_gold_key => (format!("BREAK THE REACTOR   MINERS {} OF {}", space.rescued, space.total_miners), false),
            _ => (format!("KEYS {} OF 2   MINERS {} OF {}", u8::from(space.has_blue_key)+u8::from(space.has_gold_key), space.rescued, space.total_miners), false),
        },
        SpaceKind::Explore => {
            if let Some((_, step)) = space.solo_ladder() { return (step.into(), false); }
            let next = [(space.wide_beam, 5, "A WIDE BEAM"), (space.team_quad, 12, "FOUR BARRELS"), (space.fast_thrusters, 20, "MORE THRUST"),
                (space.deep_hold, 35, "A DEEP DRILL"), (space.long_scoop, 50, "A LONG SCOOP")];
            (next.iter().find(|n| !n.0).map_or_else(|| format!("{bay} ORE IN THE BAY"), |(_, at, what)| format!("{bay} OF {at} ORE FOR {what}")), false)
        }
    }
}

/// Which way `to` is as the pilot sits, as a turn to the right and up of length one: nothing while it is near the middle of
/// the view.
#[cfg(not(target_arch = "wasm32"))]
fn bearing(ship: &super::ship::Ship, to: guns_core::V3) -> Option<[f32; 2]> {
    let to = ship.att.unrotate(to - ship.pos);
    let aside = (to.x * to.x + to.y * to.y).sqrt();
    if to.z > 0. && aside < 0.16 * to.z { return None; }
    if aside < 1e-4 { return Some([1., 0.]); }
    Some([(to.x / aside) as f32, -(to.y / aside) as f32])
}

/// A bar on the card's glass: what it is, and how much of it is left.
#[cfg(not(target_arch = "wasm32"))]
fn gauge(o: &mut Overlay, [x, y]: [f32; 2], wide: f32, t: f32, share: f64, word: &str, ink: Ink) {
    o.keep([x, y, x + wide, y + 64. * t]);
    sheet::card(o, [x, y], [wide, 64. * t]);
    let size = (24. * t).min((wide - 28. * t) / Overlay::text_width(word, 1.).max(1.));
    o.text(word, [x + 14. * t, y + 32. * t], Align::Left, size, WHITE);
    let long = wide - 28. * t;
    o.panel([x + 14. * t, y + 42. * t], [long, 10. * t], 5. * t, [0.85, 0.9, 0.93, 0.24]);
    let share = share.clamp(0., 1.) as f32;
    if share > 0.01 { o.panel([x + 14. * t, y + 42. * t], [(long * share).max(10. * t), 10. * t], 5. * t, ink); }
}

/// What one pilot reads at the foot of their picture, which begins at `x` and is `w` wide: how fast, which way to what is next and
/// how far it is, and what is left of the shield and of the tool's charge. `k` sizes the dial and `t` the words.
#[cfg(not(target_arch = "wasm32"))]
fn instruments(o: &mut Overlay, space: &Space, i: usize, [x, w]: [f32; 2], foot: f32, k: f32, t: f32) {
    use crate::mine::rules::Tool;
    let pod = &space.pods[i];
    let ship = space.remote_ship(i).unwrap_or(&pod.ship);
    let (at, name) = space.objective_for_pod(i);
    let mid = x + w * 0.5;
    let y = foot - 103. * k;
    let speed = ship.vel.length();
    let gap = space.rock.field(ship.pos, 0.).max(0.);
    let close = (gap < 14. && speed > 6.).then(|| format!("ROCK {gap:.0} M"));
    o.keep([mid - 103. * k, y - 103. * k, mid + 103. * k, foot]);
    sheet::dial(o, [mid, y], k, &sheet::Dial { number: &format!("{speed:.0}"), unit: "M/S", small: 17. * k.max(0.8 * t), above: close.as_deref(), share: speed / 55. });
    let hand = |o: &mut Overlay, [u, v]: [f32; 2], r: f32, size: f32, ink: Ink| {
        let tip = [mid + u * (r + size), y + v * (r + size)];
        for side in [-1., 1.] {
            o.line([mid + u * r - v * side * size, y + v * r + u * side * size], tip, 0.42 * size, ink);
        }
    };
    if pod.alive {
        for (n, other) in space.pods.iter().enumerate() {
            if n != i && other.alive && let Some([u, v]) = bearing(ship, other.ship.pos) {
                let (at, r) = ([mid + 80. * k * u, y + 80. * k * v], 6. * k.max(0.7));
                o.panel([at[0] - r, at[1] - r], [2. * r, 2. * r], r, [other.color[0], other.color[1], other.color[2], 1.]);
            }
        }
        if let Some(way) = bearing(ship, at) { hand(o, way, 71. * k, 17. * k, sheet::GOLD); }
    }
    let over = y - 112. * k - 24. * t;
    sheet::reading(o, [mid, over], t, &format!("{name}   {}", dist_text((at - ship.pos).length())), false);
    let tool = match pod.tool {
        _ if space.remote_ship(i).is_some() => "HAULER".into(),
        Tool::Rivet if pod.quad => "FOUR BARRELS".into(),
        Tool::Rivet => "RIVETS".into(),
        Tool::Beam if space.wide_beam => "WIDE BEAM".into(),
        Tool::Beam => "BEAM".to_string(),
        Tool::Charge => format!("CHARGES {}", pod.charges),
    };
    let shield = if pod.spawn_safe > 0. { "SAFE" } else { "SHIELD" };
    let wide = (176. * t).min(w * 0.5 - 8.);
    // Beside the dial, or in a row over it on a picture too narrow for that.
    let (left, right, high) = if w * 0.5 - 103. * k > wide + 20. * t {
        (mid - 103. * k - 14. * t - wide, mid + 103. * k + 14. * t, foot - 64. * t)
    } else {
        (mid - wide - 4., mid + 4., over - 102. * t)
    };
    gauge(o, [left, high], wide, t, pod.shields / 100., shield, SHIELD_INK);
    gauge(o, [right, high], wide, t, pod.energy / 100., &tool, sheet::GOLD);
}

/// The keys that matter to this pilot just now: how to fly for the first moments, then only what the tool in hand cannot do.
#[cfg(not(target_arch = "wasm32"))]
fn hands(space: &Space, i: usize) -> Vec<(&'static str, &'static str)> {
    let pod = &space.pods[i];
    let device = space.devices[i];
    if !pod.human || !pod.alive || space.pad_hint(i).is_some() { return Vec::new(); }
    if space.time < 12. && !space.taught {
        return match device {
            Device::Keyboard => vec![("WASD", "MOVE"), ("ARROWS", "LOOK"), ("SPACE", "FIRE")],
            Device::Remote => vec![("RING", "STEER"), ("CLICK", "FIRE"), ("PLAY", "BRAKE")],
            _ => vec![("L STICK", "MOVE"), ("R STICK", "LOOK"), ("RT", "FIRE")],
        };
    }
    let vein = space.veins.iter().any(|v| v.alive && (v.pos - pod.ship.pos).length() < 85.);
    if vein && pod.tool != crate::mine::rules::Tool::Beam {
        return vec![(match device { Device::Keyboard => "TAB", Device::Remote => "OPTIONS", _ => "Y" }, "MINING BEAM")];
    }
    Vec::new()
}

/// Four corners round what is next, where it is in the picture.
#[cfg(not(target_arch = "wasm32"))]
fn brackets(o: &mut Overlay, [x, y]: [f32; 2], r: f32, ink: Ink) {
    for (u, v) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        o.line([x + u * r, y + v * r], [x + u * r * 0.45, y + v * r], 3., ink);
        o.line([x + u * r, y + v * r], [x + u * r, y + v * r * 0.45], 3., ink);
    }
}

/// Draw overlays across the panes with a shared goal and end cards.
#[cfg(not(target_arch = "wasm32"))]
pub fn draw_panes(o: &mut Overlay, space: &Space, rects: &[Rect], facts: Facts, display: (u32, u32)) {
    let u = HEIGHT / display.1.max(1) as f32;
    let split = rects.len() > 1;
    for (i, r) in rects.iter().enumerate().take(space.pods.len()) {
        let i = facts.link.map_or(i, |l| l.0);
        if space.watching(i) { continue; }
        let (at, name) = space.objective_for(i);
        let ship = space.remote_ship(i).unwrap_or(&space.pods[i].ship);
        let [px, py, pw, ph] = r.map(|v| v as f32 * u);
        let pod = &space.pods[i];
        let pc = [pod.color[0], pod.color[1], pod.color[2], 0.92];
        let (k, t): (f32, f32) = match rects.len() { 1 => (0.92, 1.), 2 => (0.80, 0.9), _ => (0.58, 0.72) };
        let (mid, middle) = (px + pw * 0.5, py + ph * 0.5);
        if split {
            o.line([px + 2., py + 2.], [px + pw - 2., py + 2.], 3., pc);
            // The line between two upper views starts below what both are told, or it would cut the words in half.
            let wide = o.width;
            let top = |x: f32| if py < 1. && x > 8. && x < wide - 8. { told(space) } else { py + 2. };
            o.line([px + pw - 2., top(px + pw)], [px + pw - 2., py + ph - 2.], 3., pc);
            o.line([px + pw - 2., py + ph - 2.], [px + 2., py + ph - 2.], 3., pc);
            o.line([px + 2., py + ph - 2.], [px + 2., top(px)], 3., pc);
            let hold = if space.is_gold_run() { format!("P{}   {} OF {} ORE", i + 1, pod.cargo_ore, super::contract::HOLD) }
                else if pod.cargo_ore > 0 { format!("P{}   {} ORE", i + 1, pod.cargo_ore) } else { format!("P{}", i + 1) };
            let from = o.mark();
            // In the outer corner: the goal and the score have the middle.
            let (x, align) = if px + pw * 0.5 > o.width * 0.5 { (px + pw - 22., Align::Right) } else { (px + 22., Align::Left) };
            o.text(&hold, [x, py + 42.], align, 28. * t, pc);
            o.shade_since(from, EDGE);
        }
        if let Some(hint) = space.pad_hint(i) {
            let size = (26. * t).min((pw - 76.) / Overlay::text_width(hint, 1.).max(1.));
            let half = Overlay::text_width(hint, size) * 0.5 + 16.;
            sheet::cue_at(o, [mid - half, py + ph * 0.2 - 22., mid + half, py + ph * 0.2 + 22.], hint, size, true);
        }
        if pod.alive {
            aim_pip(o, mid, middle, pod.hit_flash as f32, pod.kill_flash as f32, split);
        } else {
            let back = format!("BACK IN {:.0}", pod.respawn.max(0.).ceil());
            let half = Overlay::text_width(&back, 30. * t) * 0.5 + 18.;
            sheet::cue_at(o, [mid - half, py + ph * 0.3 - 28. * t, mid + half, py + ph * 0.3 + 28. * t], &back, 30. * t, false);
        }
        if pod.damage_flash > 0. {
            // Where it came from, round the sight.
            let ink = [1., 0.30, 0.16, (pod.damage_flash as f32 / 0.3).min(1.)];
            let [x, y] = pod.damage_dir;
            let r = 62. * t.max(0.8);
            let tip = [mid + x * (r + 22.), middle + y * (r + 22.)];
            for side in [-1., 1.] {
                o.line([mid + x * r - y * side * 18., middle + y * r + x * side * 18.], tip, 6., ink);
            }
        }
        // What keeps its distance below the top's line on a shared screen, and above the instruments.
        let foot = py + ph - if split { 10. } else { 18. };
        let ceiling = foot - 218. * k - 92. * t;
        let confirmed = space.guard.escort[i] && space.guard.confirmed();
        let blocked = if confirmed { space.obstruction(i, at) } else { None };
        let ink = if matches!(name, "RAIDER" | "CUTTER" | "BREAK LOCK" | "TARGET") { [1., 0.42, 0.16, 1.] } else { sheet::GOLD };
        let camera = guns_render::Camera { eye: ship.pos, att: ship.att, fov_y: super::table::space::VIEW, near: 0.15 };
        if pod.alive && (!space.drill.active() || space.pods[1 - i].alive)
            && let Some((x, y)) = camera.project(f64::from(pw / ph), at) && x.abs() < 0.94
            && (py + 90. ..ceiling).contains(&(py + (1. - y as f32) * ph * 0.5))
        {
            let at = [px + (1. + x as f32) * pw * 0.5, py + (1. - y as f32) * ph * 0.5];
            brackets(o, at, 24. * t, if blocked.is_some() { AMBER } else { ink });
        }
        instruments(o, space, i, [px + 6., pw - 12.], foot, k, t);
        if let Some(unit) = blocked {
            sheet::reading(o, [mid, middle + 84.], t, &format!("{unit} IN LINE"), true);
        }
        if facts.link.is_none() {
            let keys = if space.is_gold_run() { gold_keys(space, i) } else { hands(space, i) };
            sheet::keys(o, mid, ceiling, pw - 40., t, &keys);
        }
    }

    if let Some((seat, ready, paused, device)) = facts.link {
        link_page(o, space, seat, ready, paused, device);
    } else {
        top(o, space);
    }

    if space.coop && space.pods.len() >= 2 && !space.pods[1].human && matches!(space.stage, RaidStage::Raid) {
        let [px, py, pw, _] = rects[1].map(|v| v as f32 * u);
        sheet::keys(o, px + pw * 0.5, py + 150., pw - 40., 0.9, &[("A", "SECOND PAD JOINS")]);
    }

    let again = match space.devices[0] { Device::Keyboard => "ENTER", Device::Remote => "CLICK", _ => "A" };
    match space.stage {
        RaidStage::Escaped { elapsed, kills, rescued } => finish(o, "MINE CLEARED", &[
            (format!("{elapsed:.0} SECONDS"), WHITE), (format!("{rescued} OF {} MINERS OUT", space.total_miners), WHITE), (format!("{kills} DRONES DOWN"), WHITE),
        ], &[(again, "NEXT ROCK")]),
        RaidStage::MatchWon { winner, .. } => {
            let mut ranked: Vec<usize> = (0..space.pods.len()).collect();
            ranked.sort_by(|&a, &b| space.pods[b].kills.cmp(&space.pods[a].kills).then(space.pods[a].deaths.cmp(&space.pods[b].deaths)).then(a.cmp(&b)));
            let rows: Vec<_> = ranked.iter().map(|&i| {
                let p = &space.pods[i];
                (format!("P{}   {}", i + 1, p.kills), [p.color[0], p.color[1], p.color[2], 1.])
            }).collect();
            let keys = if space.devices[0] == Device::Keyboard { [("ENTER", "AGAIN"), ("TAB", "NEXT ARENA"), ("ESC", "LEAVE")] } else { [(again, "AGAIN"), ("Y", "NEXT ARENA"), ("B", "LEAVE")] };
            finish(o, &format!("PLAYER {} WINS", winner + 1), &rows, if space.devices[0] == Device::Remote { &keys[..1] } else { &keys });
        }
        RaidStage::Lost => finish(o, "MINE COLLAPSED", &[], &[(again, "NEXT ROCK")]),
        _ => {}
    }

    let Some(second) = facts.timing else { return };
    let from = o.mark();
    let size = facts.cost.map_or(display, |_| facts.scene);
    let drawn = facts.cost.map(|c| format!("  {}K TRI  {} CALLS  {} PASS", (c.triangles + 500) / 1000, c.calls, c.passes)).unwrap_or_default();
    let line = format!("{:.1} FPS  GAP {:.1}MS  THINK {:.2}  DRAW {:.2}  WAIT {:.2}  {}X{}{drawn}",
        second.pictures_per_second, second.worst_gap, second.cost.think, second.cost.draw, second.cost.wait, size.0, size.1);
    o.text(&line, [o.width * 0.5, 96.], Align::Middle, 16., QUIET);
    o.shade_since(from, EDGE);
}

/// What the two pods of a gold run press next: the beam, the way to it, or nothing while the pointer says it all.
#[cfg(not(target_arch = "wasm32"))]
fn gold_keys(space: &Space, i: usize) -> Vec<(&'static str, &'static str)> {
    let first = hands(space, i);
    let (pod, device) = (&space.pods[i], space.devices[i]);
    if !first.is_empty() || !pod.human || !pod.alive || space.pad_hint(i).is_some() { return first; }
    let (at, name) = space.objective_for(i);
    let to = at - pod.ship.pos;
    if name == "HOME" && device == Device::Pad && to.dot(pod.ship.att.forward()) < -0.9 * to.length() {
        return vec![("L STICK", "BACK TO THE DOCK")];
    }
    let ore = !matches!(name, "HOME" | "RIG" | "SHIP BAY" | "FREIGHT" | "SCOOP");
    if ore && to.length() < 94. && bearing(&pod.ship, at).is_none() {
        return vec![(match device { Device::Keyboard => "SPACE", Device::Remote => "CLICK", _ => "RT" }, "MINE")];
    }
    Vec::new()
}

/// What has just happened, for a moment under the goal.
#[cfg(not(target_arch = "wasm32"))]
fn happened(space: &Space) -> String {
    if space.kind == SpaceKind::Deathmatch && space.time < 6. { format!("FIRST TO {}", space.target_kills) }
    else if space.last_delivery_flash > 0. { "ORE DELIVERED. SHIELD FULL.".into() }
    else if space.feed_timer > 0. { space.feed_text.clone() } else { String::new() }
}

/// Somebody is near enough to the reactor for both to see how much of it is left.
#[cfg(not(target_arch = "wasm32"))]
fn at_reactor(space: &Space) -> bool {
    space.kind == SpaceKind::CoopRaid && space.reactor.alive && space.pods.iter().any(|p| (p.ship.pos - space.reactor.pos).length() < 340.)
}

/// How far down the middle of the picture the lines for everybody reach.
#[cfg(not(target_arch = "wasm32"))]
fn told(space: &Space) -> f32 {
    if at_reactor(space) { 200. } else if happened(space).is_empty() { 88. } else { 142. }
}

/// Over the whole picture: the goal, or the score in the players' own colours, and for a moment what has just happened.
#[cfg(not(target_arch = "wasm32"))]
fn top(o: &mut Overlay, space: &Space) {
    let mid = o.width * 0.5;
    if space.kind == SpaceKind::Deathmatch {
        let each = 128.;
        let wide = each * space.pods.len() as f32 + 24.;
        sheet::card(o, [mid - wide * 0.5, 16.], [wide, 64.]);
        o.keep([mid - wide * 0.5, 16., mid + wide * 0.5, 80.]);
        for (i, p) in space.pods.iter().enumerate() {
            let x = mid - wide * 0.5 + 12. + each * (i as f32 + 0.5);
            o.text(&format!("P{}", i + 1), [x - 10., 58.], Align::Right, 24., [p.color[0], p.color[1], p.color[2], 1.]);
            o.text(&p.kills.to_string(), [x + 8., 61.], Align::Left, 36., WHITE);
        }
    } else {
        let (words, danger) = goal(space);
        sheet::reading(o, [mid, 46.], 1.1, &words, danger);
    }
    let news = happened(space);
    if !news.is_empty() { sheet::reading(o, [mid, 112.], 1., &news, false); }
    if at_reactor(space) {
        let locked = !(space.has_blue_key && space.has_gold_key);
        gauge(o, [mid - 150., 148.], 300., 1., space.reactor.health / space.reactor.max_health, if locked { "REACTOR SHIELDED" } else { "REACTOR" },
            if locked { SHIELD_INK } else { ALERT_RED });
    }
}

/// The card at the end of a visit: who or what, the facts, and the one or three keys that go on from here.
#[cfg(not(target_arch = "wasm32"))]
fn finish(o: &mut Overlay, title: &str, rows: &[(String, Ink)], keys: &[(&str, &str)]) {
    sheet::dim(o);
    let mid = o.width * 0.5;
    let (wide, tall) = (720_f32.min(o.width - 40.), 120. + 56. * rows.len() as f32);
    let y = HEIGHT * 0.44 - tall * 0.5;
    sheet::card(o, [mid - wide * 0.5, y], [wide, tall]);
    o.text(title, [mid, y + 74.], Align::Middle, 44., sheet::GOLD);
    for (i, (row, ink)) in rows.iter().enumerate() {
        o.text(row, [mid, y + 138. + 56. * i as f32], Align::Middle, 32., *ink);
    }
    sheet::keys(o, mid, y + tall + 52., wide, 1.1, keys);
}

/// One mark per unopened cassette site. Both seats see the same commitments.
#[cfg(not(target_arch = "wasm32"))]
fn watch_panel(o:&mut Overlay,space:&Space,device:Device) {
    use super::site::{Machine,Run};
    let (Some(cell),Some(shift))=(&space.cell,&space.shift) else {return};
    let (west,east)=match device {
        Device::Keyboard=>("J","L"),Device::Remote=>("PLAY + LEFT","PLAY + RIGHT"),_=>("LEFT","RIGHT"),
    };
    let cx=o.width*0.5;
    let width=(o.width-96.).min(1512.);
    let y=HEIGHT-266.;
    let operator=shift.watch.operator(Machine::Hauler(0)).map_or("AUTO".to_owned(),|i|format!("P{} MANUAL",i+1));
    let kg=cell.payload(shift.loaded());
    let cooling=if shift.radiator {"TWIN RAD"} else {"RAD 1"};
    let line=format!("LEASE {:02}  /  {operator}  {kg} KG  /  {} KG HAULED  /  {:.1} OF 96 KG PRODUCT  /  {cooling}  {} KJ",
        space.lease,cell.delivered,shift.plant.concentrate_g as f64/1000.,shift.plant.charge_kj);
    o.panel([cx-width*0.5,y],[width,194.],6.,[0.009,0.019,0.024,0.95]);
    o.text(&line,[cx,y+31.],Align::Middle,18.,WHITE);
    o.line([cx-width*0.5+20.,y+46.],[cx+width*0.5-20.,y+46.],1.5,BEZEL);
    for (i,(run,key)) in [(Run::Apron,"AUTO"),(Run::West,west),(Run::East,east)].into_iter().enumerate() {
        let pitch=width/3.;
        let x=cx+(i as f32-1.)*pitch;
        if i>0 {o.line([x-pitch*0.5,y+57.],[x-pitch*0.5,y+177.],1.5,BEZEL);}
        let left=cell.left(run);
        let active=run==cell.active && left!=0;
        let queued=cell.pending==Some(run);
        let (label,ink)=if left==0 {("SPENT",QUIET)} else if queued {("NEXT",AMBER)}
            else if active {("WORKING",GREEN)} else {(key,SHIELD_INK)};
        let span=pitch-76.;
        o.text(run.name(),[x-span*0.5,y+80.],Align::Left,21.,ink);
        o.text(label,[x+span*0.5,y+80.],Align::Right,17.,ink);
        let assay=format!("{}  {} S CUT  {} KG OUT",run.source().1.name(),run.dwell(),run.kg_out());
        o.text(&assay,[x,y+112.],Align::Middle,16.,WHITE);
        let sites=cell.sites(run);
        let mass=left.saturating_sub(usize::from(active && shift.loaded()));
        let step=(span+6.)/sites as f32;
        for j in 0..sites {
            let color=if j<mass {ink} else {[0.14,0.18,0.2,1.]};
            o.panel([x-0.5*span+j as f32*step,y+130.],[step-6.,9.],1.,color);
        }
        o.text(&format!("{} KG UNCUT",mass*super::site::KG_PER_UNIT as usize),[x,y+171.],Align::Middle,16.,WHITE);
    }
}

/// The two pods of a shared shift: each pilot's hold as twelve notches, and the job between them.
#[cfg(not(target_arch = "wasm32"))]
fn crew_row(o: &mut Overlay, space: &Space, seat: usize) {
    use crate::mine::contract::HOLD;
    let Some(job) = space.contract else { return };
    let (mid, half) = (o.width * 0.5, 470.);
    sheet::card(o, [mid - half, 18.], [2. * half, 72.]);
    o.keep([mid - half, 18., mid + half, 90.]);
    let words = if space.drill.active() { "TRAINING".into() } else { format!("{} OF {} ORE", job.delivered, job.quota) };
    o.text(&words, [mid, 64.], Align::Middle, 28., WHITE);
    for (i, pod) in space.pods.iter().take(2).enumerate() {
        let ink = [pod.color[0], pod.color[1], pod.color[2], 1.];
        let left = if i == 0 { mid - half + 24. } else { mid + half - 24. - 252. };
        let name = if space.drill.active() { format!("P{}   {} POINTS", i + 1, space.drill.points[i]) }
            else if i == seat { format!("P{}   YOU", i + 1) } else { format!("P{}", i + 1) };
        o.text(&name, [left, 52.], Align::Left, 24., ink);
        let (many, full) = if space.drill.active() { (4, (pod.shields / 25.).ceil() as usize) } else { (HOLD as usize, pod.cargo_ore as usize) };
        let step = 252. / many as f32;
        for n in 0..many {
            o.panel([left + step * n as f32, 64.], [step - 5., 12.], 3., if n < full { ink } else { [0.85, 0.9, 0.93, 0.22] });
        }
    }
}

/// The one line of news on a shared shift, and whether it is urgent.
#[cfg(not(target_arch = "wasm32"))]
fn news(space: &Space, seat: usize, ready: bool) -> (String, bool) {
    if !ready { return ("OPEN MINE LINK ON THE OTHER SCREEN".into(), false); }
    if space.guard.active() {
        if !space.guard.confirmed() { return (format!("SOMEBODY IS COMING   {} S", space.guard.countdown()), true); }
        if let Some((count, seconds)) = space.guard.warning() {
            return (format!("{} AT THE RACK IN {seconds} S", if count == 1 { "A CUTTER" } else { "TWO CUTTERS" }), true);
        }
        return (format!("{} RAIDERS   {}", space.guard.count(), if space.guard.repair > 0 { "RACK HIT" } else { "RACK SAFE" }), true);
    }
    if space.guard.repair > 0 { return (format!("RACK MENDED IN {} S", space.guard.repair.div_ceil(guns_core::TICK_HZ)), true); }
    if space.feed_timer > 0. { return (space.feed_text.clone(), false); }
    if let (Some(cell), Some(shift)) = (&space.cell, &space.shift) && !space.drill.active() {
        let loaded = shift.loaded();
        let (at, label) = cell.goal(loaded);
        if space.watching(seat) && cell.state(loaded) == "CUTTING" { return (format!("SHUTTLE   CUTTING {} S", cell.seconds_left()), cell.blocked); }
        if space.watching(seat) { return (format!("SHUTTLE   {label}   {}", dist_text((at - cell.shuttle.pos).length())), cell.blocked); }
        if space.remote_ship(seat).is_some() { return (format!("HAULER   {} KG   DOCK SLOWLY", cell.payload(loaded)), cell.blocked); }
        if let Some(i) = shift.watch.operator(super::site::Machine::Hauler(0)) && i != seat { return (format!("P{} FLIES THE HAULER", i + 1), false); }
    }
    if space.drill.votes[1 - seat] { return (format!("P{} ASKS FOR TARGET PRACTICE", 2 - seat), false); }
    if space.renew[1 - seat] { return (format!("P{} WANTS TO SHIP AND MOVE ON", 2 - seat), false); }
    (String::new(), false)
}

/// What a pilot on a shared shift can press now, three at the most. What can be done beside the mining is offered when the
/// pod stands still.
#[cfg(not(target_arch = "wasm32"))]
fn link_keys(space: &Space, seat: usize, device: Device) -> Vec<(&'static str, &'static str)> {
    use super::space::record::Departure;
    let by = |keyboard, remote, pad| match device { Device::Keyboard => keyboard, Device::Remote => remote, _ => pad };
    let fire = by("SPACE", "CLICK", "RT");
    let command = by("ENTER", "PLAY + CLICK", "LB + Y");
    let hauler = by("H", "PLAY + DOWN", "RB + Y");
    let look = by("I", "PLAY + UP", "UP");
    if space.watching(seat) {
        if space.offer() {
            let vote = if space.renew[seat] { "TAKE IT BACK" } else if space.renew[1 - seat] { "YES, SHIP AND MOVE" } else { "SHIP AND MOVE ON" };
            return vec![(by("SPACE", "CLICK", "A"), vote), (look, "BACK TO THE POD")];
        }
        return vec![(hauler, "FLY THE HAULER"), (look, "BACK TO THE POD")];
    }
    if space.remote_ship(seat).is_some() { return vec![(hauler, "BACK TO THE POD")]; }
    match space.departure[seat] {
        Departure::Flying => {}
        Departure::Release => return vec![("", "LET GO OF THE CONTROLS")],
        _ => return vec![(by("WASD", "RING", "L STICK"), "LEAVE"), (look, "WATCH THE SHUTTLE")],
    }
    if space.drill.active() { return vec![(fire, "FIRE"), (command, "END PRACTICE")]; }
    if space.guard.active() {
        return if space.guard.escort[seat] { vec![(fire, "FIRE ON LOCK"), (command, "BACK TO MINING")] } else { vec![(command, "GUARD THE RACK")] };
    }
    if space.drill.votes[1 - seat] { return vec![(command, "JOIN")]; }
    if space.drill.votes[seat] { return vec![(command, "CANCEL")]; }
    if space.renew[1 - seat] || space.offer() { return vec![(look, "SEE THE SHIPMENT")]; }
    if space.time < 12. && !space.taught {
        return match device {
            Device::Keyboard => vec![("WASD", "MOVE"), ("ARROWS", "LOOK"), ("SPACE", "MINE")],
            Device::Remote => vec![("RING", "STEER"), ("CLICK", "MINE"), ("PLAY", "BRAKE")],
            _ => vec![("L STICK", "MOVE"), ("R STICK", "LOOK"), ("RT", "MINE")],
        };
    }
    let pod = &space.pods[seat];
    if pod.ship.vel.length() < 0.6 { return vec![(hauler, "FLY THE HAULER"), (look, "WATCH THE SHUTTLE"), (command, "PRACTICE")]; }
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
fn link_page(o: &mut Overlay, space: &Space, seat: usize, ready: bool, paused: bool, device: Device) {
    let mid = o.width * 0.5;
    crew_row(o, space, seat);
    if ready && paused {
        let wide = 620.;
        sheet::card(o, [mid - wide * 0.5, 392.], [wide, 138.]);
        o.text("PAUSED", [mid, 452.], Align::Middle, 40., sheet::GOLD);
        o.text("WAITING FOR THE OTHER PILOT", [mid, 502.], Align::Middle, 26., WHITE);
        return;
    }
    let (words, danger) = news(space, seat, ready);
    if !words.is_empty() { sheet::reading(o, [mid, 122.], 1., &words, danger); }
    if space.watching(seat) { watch_panel(o, space, device); }
    let y = if space.watching(seat) { HEIGHT - 44. } else { HEIGHT - 304. };
    let keys = if ready || space.time < 12. { link_keys(space, seat, device) } else { Vec::new() };
    sheet::keys(o, mid, y, o.width - 60., 1., &keys);
}

#[cfg(not(target_arch = "wasm32"))]
fn aim_pip(o: &mut Overlay, cx: f32, cy: f32, hit_flash: f32, kill_flash: f32, split: bool) {
    let s = if split { 0.85 } else { 1.0 };
    let hit = hit_flash > 0.0;
    let kill = kill_flash > 0.0;
    let ink = if kill { ALERT_RED } else if hit { AMBER } else { [0.68, 0.90, 1.0, 0.78] };
    o.line([cx - 10.0 * s, cy], [cx - 4.0 * s, cy], 1.6, ink);
    o.line([cx + 4.0 * s, cy], [cx + 10.0 * s, cy], 1.6, ink);
    o.line([cx, cy - 10.0 * s], [cx, cy - 4.0 * s], 1.6, ink);
    o.line([cx, cy + 4.0 * s], [cx, cy + 10.0 * s], 1.6, ink);
    if hit || kill {
        let a = ((hit_flash / 0.22).max(kill_flash / 0.35)).clamp(0.35, 1.0);
        let tick_ink = if kill { [1.0, 0.32, 0.16, a] } else { [1.0, 0.88, 0.42, a] };
        let r0 = (3.5 + (1.0 - a) * 2.5) * s;
        let r1 = (9.5 + (1.0 - a) * 4.5) * s;
        let w = if kill { 2.6 } else { 2.0 };
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            o.line([cx + sx * r0, cy + sy * r0], [cx + sx * r1, cy + sy * r1], w, tick_ink);
        }
        if kill {
            let k0 = 12.0 * s;
            let k1 = 16.5 * s;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                o.line([cx + sx * k0, cy + sy * k0], [cx + sx * k1, cy + sy * k1], 2.0, [1.0, 0.78, 0.20, a]);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn dist_text(metres: f64) -> String {
    if metres >= 1_000.0 {
        format!("{:.1} KM", metres / 1_000.0)
    } else {
        format!("{:.0} M", metres.round())
    }
}

/// One binding table for the full controls card and the pause diagram.
pub(crate) fn bindings(device: Device) -> &'static [(&'static str, &'static str)] {
    match device {
        Device::Pad => &[
            ("LEFT STICK", "MOVE. LET GO TO STOP"),
            ("RIGHT STICK", "LOOK. UP IS UP"),
            ("RT", "FIRE TOOL"),
            ("Ⓐ / Ⓑ", "UP / DOWN"),
            ("LB / RB", "ROLL LEFT / ROLL RIGHT"),
            ("LT", "BRAKE"),
            ("Ⓨ", "SWITCH TOOL"),
            ("Ⓧ", "STICKY FLARE"),
            ("MENU", "PAUSE"),
        ],
        Device::Remote => &[
            ("", "HOLD SIDEWAYS. UP LOOKS UP"),
            ("RING", "STEER"),
            ("", "CRUISES AHEAD AND ROLLS TO WALL"),
            ("MIDDLE", "FIRE TOOL"),
            ("HOLD PLAY / PAUSE", "BRAKE"),
            ("BACK", "PAUSE"),
        ],
        Device::Touch => &[
            ("LEFT THUMB", "MOVE AHEAD, BACK, SIDEWAYS (LIFT: STOP)"),
            ("RIGHT THUMB", "LOOK. UP IS UP"),
            ("HOLD STILL", "FIRE TOOL"),
        ],
        _ => &[
            ("W / S / A / D", "MOVE AHEAD, BACK, LEFT, RIGHT (LET GO: STOP)"),
            ("ARROWS / I J K L", "LOOK. UP IS UP"),
            ("T / R", "UP / DOWN"),
            ("X / C", "ROLL LEFT / RIGHT"),
            ("SPACE", "FIRE TOOL"),
            ("TAB / G", "SWITCH TOOL / STICKY FLARE"),
            ("ESC", "PAUSE"),
        ],
    }
}

/// The page of controls for the pod, for whichever controller is held.
pub fn controls(o: &mut Overlay, device: Device, comfort: &Comfort) {
    let centre = o.width * 0.5;
    let rows = bindings(device);
    let pad = 34.0;
    let row_h = 42.0;
    let tall = 90.0 + rows.len() as f32 * row_h + if device == Device::Remote { 180.0 } else { 20.0 };
    let wide = 820.0_f32.min(o.width - 80.0);
    let top = (HEIGHT - tall) * 0.5;
    let left = centre - wide * 0.5;
    o.panel([left, top], [wide, tall], 18.0, CARD);
    o.text("POD CONTROLS", [centre, top + 46.0], Align::Middle, 30.0, WHITE);
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = top + 100.0 + i as f32 * row_h;
        o.text(k, [left + pad, y], Align::Left, 22.0, WHITE);
        o.text(v, [left + wide - pad, y], Align::Right, 22.0, QUIET);
    }
    if device == Device::Remote {
        let at = [centre, top + 100.0 + rows.len() as f32 * row_h + 90.0];
        remote_art::draw(o, at, 3.0, comfort.ring, 1.0, &remote_art::Lit::default(), 0.0);
    }
}
