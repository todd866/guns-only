//! The sight for the gun, where he is, how much is left, and a word or two.
//! The renderer draws the rounds in the scene before the flight instruments.

use guns_core::Device;
use super::fight::{Fight, Phase};
use super::gun::{self, Aim, M61};
use crate::glass::marks;
use crate::hud::{AMBER, EDGE, QUIET, SAFE, Shown, WHITE, shows_at};
use crate::hud::combiner::{fight_glass, navigation};
use crate::mission::words::Line;
use crate::shape::HALF_SPAN;
use guns_core::math::tan;
use guns_core::units::to_ft;
use guns_core::V3;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// The one colour that is neither land nor sky.
const BRIGHT: Ink = [1.0, 0.86, 0.10, 1.0];
/// How tall the funnel is drawn when the rounds go straight away from the eye, and where its ticks are, metres.
const FUNNEL: (f32, [f64; 2]) = (74.0, [300.0, 600.0]);
/// Nearer than this he is large enough to need no mark, metres.
const NEAR: f64 = 260.0;
/// Radius of the combat sight in overlay units before touch scaling.
const RING: f32 = 16.0;
const EDGE_WIDTH: f32 = 3.0;
const ARROW: f32 = 30.0;

/// Half the space needed for the arrow at any bearing, including its outline.
pub(crate) fn arrow_room(g: &crate::Glass) -> f32 {
    1.15*ARROW*marks(Some(g))
}

/// Keep the funnel up through the last tracer of a practice burst.
pub(crate) fn practice(s: &Shown) -> bool {
    let jet = &s.frame.player;
    s.own && s.fight.0.phase == Phase::Free && s.padlock.is_none() && jet.ammo > 0 &&
        (s.settings.practice_sight || jet.firing || s.frame.rounds.iter().any(|r| r.owner == jet.id))
}

/// The one thing to do now, and what does it on what he holds. On a panel, low in the middle, so that neither smoke nor snow hides it.
pub(crate) fn ask(o: &mut Overlay, what: &str, device: Device) {
    let with = match device { Device::Pad => "Ⓐ", Device::Remote => "MIDDLE", Device::Touch => "TAP", _ => "SPACE" };
    crate::sheet::keys(o, o.width*0.5, HEIGHT*0.86, o.width-48., 1.6, &[(with,what)]);
}

/// Where a finger answers it: a little more than the words.
pub(crate) fn ask_box(wide: f32) -> [f32; 4] {
    [wide * 0.5 - 300.0, HEIGHT * 0.86 - 90.0, wide * 0.5 + 300.0, HEIGHT * 0.86 + 80.0]
}

/// How to steer and how to fire with what he holds, until he has done each.
pub(crate) fn how(o: &mut Overlay, fight: &Fight, device: Device, y: f32) {
    let (steer, fire) = match device {
        Device::Pad => ("STICK", "RB"),
        Device::Remote => ("RING", "MIDDLE"),
        Device::Touch => ("DRAG", "FIRE"),
        _ => ("ARROWS", "SPACE"),
    };
    let mut actions = Vec::new();
    if !fight.steered { actions.push((steer,"STEER")); }
    if !fight.fired { actions.push((fire,"FIRE")); }
    if device == Device::Touch {
        for (on,word) in &mut actions {
            if *on == "DRAG" { *word = "DRAG TO STEER"; }
            *on = "";
        }
    }
    crate::sheet::keys(o, o.width*0.5, y, o.width-48., 1.3, &actions);
}

pub fn draw(o: &mut Overlay, s: &Shown, ink: Ink) {
    let (fight, word) = s.fight;
    if s.menu.page != crate::menu::Page::Flying {
        return;
    }
    let mut from = o.mark();
    if let Some(out) = &fight.out {
        if (3.5..4.5).contains(&out.age) {
            let white = (1.0 - (out.age - 4.0).abs() * 2.0).clamp(0.0, 1.0);
            o.panel([0.0, 0.0], [o.width, guns_render::overlay::HEIGHT], 0.0, [1.0, 1.0, 1.0, white as f32]);
        } else if (4.5..7.5).contains(&out.age) {
            if fight.won > 0 { o.text(&fight.score(), [o.width * 0.5, 80.0], Align::Middle, 26.0, WHITE); }
        } else if out.age == 0.0 {
            ask(o, "EJECT", s.device);
        }
        return;
    }

    let jet = &s.frame.player;
    if jet.alive && !jet.on_ground {
        // The sight is for whoever holds the jet's own stick, and the gun with it.
        if s.own && (fight.phase != Phase::Free || jet.kind != guns_core::JetKind::F22 || practice(s)) {
            let start = o.mark();
            sight(o, s, ink);
            crate::hud::combiner::mask(o, s, start);
            if s.padlock.is_some() {
                // Only the sight is projected. Keep the brackets and strip
                // independent of the dimmer, including their dark outlines.
                crate::hud::project(o,s,start);
                from = o.mark();
            }
        }
        if fight.phase.has_him() {
            if !fight_glass(s) { words(o, s, fight, word); }
            if fight.phase.is_on() && !fight_glass(s) && !fight.show_ammo() && s.padlock.is_none() {
                let name = fight.who().0;
                let range = crate::hud::awareness::range((fight.seen().unwrap_or(jet.pos)-jet.pos).length(), s.settings.comfort.metric);
                let label = format!("{name}  {range}");
                let at = [o.width*0.5, 96.0];
                let width = Overlay::text_width(&label, 22.0)*0.5;
                if o.is_clear([at[0]-width,at[1]-22.0,at[0]+width,at[1]]) {
                    o.text(&label, at, Align::Middle, 22.0, WHITE);
                }
            }
            if !fight.phase.is_on() { count(o, s, fight, ink); }
            // Last, because he is anywhere and his name keeps clear of what is there.
            him(o, s, fight);
        } else if s.settings.help && fight.hint == super::fight::Hint::Faint && let Some((words, _)) = fight.hint.words() {
            // The one thing worth saying when nobody is fought.
            let k = marks(s.glass.as_ref());
            let size = 27.0 * k;
            let top = s.glass.as_ref().map_or(60.0, |g| g.clear(o.width)[1]);
            o.text(words, [o.width * 0.5, top + UNDER * k], Align::Middle, size.min((o.width - 2.0 * SAFE) / Overlay::text_width(words, 1.0)), AMBER);
        }
    }
    if crate::hud::combiner::projected(s) { return; }
    if fight.phase.is_on() {
        o.outline_since(from, [0.0, 0.012, 0.018, 0.85], o.edge_width(EDGE_WIDTH));
    } else {
        o.shade_since(from, EDGE);
    }
}

/// Half the projected span of a broadside target at the same camera depth.
/// The projection already divides by depth, even when the pilot looks to one side.
fn wings(o: &Overlay, s: &Shown, point: V3) -> Option<([f32; 2], f32)> {
    let centre = shows_at(s, o.width, point)?;
    let tip = shows_at(s, o.width, point + s.camera.att.right() * HALF_SPAN)?;
    Some((centre, tip[0] - centre[0]))
}

fn in_view(o: &Overlay, [x,y]: [f32; 2], margin: f32) -> bool {
    (margin..o.width-margin).contains(&x) && (margin..HEIGHT-margin).contains(&y)
}

/// Keep the gun axis fixed under head translation. In chase view the camera
/// is behind the aircraft, so project from the aircraft instead.
pub(crate) fn gun_cross(o: &Overlay, s: &Shown) -> Option<[f32; 2]> {
    let jet = &s.frame.player;
    let origin = if s.view == crate::camera::View::Cockpit { s.camera.eye } else { jet.pos };
    shows_at(s, o.width, origin + jet.att.forward() * 3000.0)
}

/// Use the same visibility decision for the sight and for clearing the
/// velocity marker behind it. Never make a hole for an off-screen solution.
pub(crate) fn solution(o: &Overlay, s: &Shown) -> Option<(Aim, [f32; 2])> {
    let a = s.fight.0.aim?;
    if !s.own || !s.fight.0.phase.has_him() || a.far >= 4.0 * gun::FAR || s.frame.player.ammo == 0 {
        return None;
    }
    let locked = s.padlock.is_some();
    if locked && (s.fight.0.phase != Phase::Fight || !crate::hud::combiner::fitted(s) || !a.seen) {
        return None;
    }
    let at = impact_on_screen(o, s, a)?;
    if s.fight.0.phase.is_on() {
        // The physical glass has a fixed angular limit. On an unobstructed
        // view a crossing target can remain visible well past that limit.
        let target = s.fight.0.seen()?;
        let jet = &s.frame.player;
        let k = navigation::sight_size(o,s);
        let him = shows_at(s,o.width,target)?;
        if (target-jet.pos).dot(jet.att.forward()) <= 0.0 || !in_view(o, him, 0.0)
            || !in_view(o, at, 19.0*k) || !navigation::fits_sight(o,s,at,19.0*k) {
            return None;
        }
        // Padlock turns the eye, never the projector. Both the contact
        // and the full ring must be back in the real forward aperture.
        if locked {
            let (l,r) = s.glass.map_or((0.0,o.width),|g| g.combat_sides(o.width));
            let clear = |p: [f32;2]| p[0] > l+21.0*k && p[0] < r-21.0*k
                && crate::hud::awareness::clear_of_strip(o,s,p,21.0*k);
            if !navigation::fits_sight(o,s,him,0.0) || !clear(at) || !clear(him) { return None; }
        }
    } else if !a.seen { return None; }
    Some((a, at))
}

/// Only used without a gun solution. Keep the aircraft and flight path clear.
pub(crate) fn fallback_cross(o: &Overlay, s: &Shown) -> Option<[f32; 2]> {
    let cross = gun_cross(o, s)?;
    if !s.fight.0.phase.is_on() { return Some(cross); }
    let k = navigation::sight_size(o,s);
    if s.frame.player.ammo == 0 || !in_view(o,cross,16.0*k) || !navigation::fits_sight(o,s,cross,16.0*k) { return None; }
    let clear = |p| crate::hud::combiner::separated(p, cross, k);
    if s.view == crate::camera::View::Cockpit && !crate::hud::combiner::velocity(o, s).is_none_or(clear) {
        return None;
    }
    s.fight.0.seen().and_then(|p| shows_at(s, o.width, p)).is_none_or(clear).then_some(cross)
}

/// The cross shows the gun axis. Put the moving circle on the aircraft.
fn sight(o: &mut Overlay, s: &Shown, ink: Ink) {
    let k = navigation::sight_size(o,s);
    if s.frame.player.ammo == 0 { return; }
    let cue = solution(o, s);
    if s.padlock.is_none() && let Some(cross) = fallback_cross(o, s) {
        let (a, b) = (4.0 * k, 14.0 * k);
        // The fixed cross is a fallback, never a second aim point.
        if !s.fight.0.phase.is_on() || cue.is_none() {
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                o.line([cross[0] + dx * a, cross[1] + dy * a], [cross[0] + dx * b, cross[1] + dy * b], 2.2 * k, ink);
            }
        }
        if !s.fight.0.phase.is_on() && cue.is_none_or(|(a, _)| a.far <= gun::FAR) {
            funnel(o, s, cross, ink);
        }
    }
    if let Some((a, at)) = cue {
        pipper(o, s, a, at, ink);
    }
}

fn impact_on_screen(o: &Overlay, s: &Shown, a: Aim) -> Option<[f32; 2]> {
    shows_at(s, o.width, a.mark?)
}

/// Keep the centre on the ballistic solution even when aim help is active.
/// Outside effective range the broken circle still gives lead. Close it at
/// the game's gun range and highlight only an immediately available shot.
fn pipper(o: &mut Overlay, s: &Shown, a: Aim, at: [f32; 2], ink: Ink) {
    let k = navigation::sight_size(o,s);
    let combat = s.fight.0.phase.is_on();
    let distant = combat && !a.in_range();
    let ready = if combat { a.ready() } else { a.shoot };
    let r = if combat { RING } else { 6.5 } * k;
    let ink = if ready { BRIGHT } else { ink };
    let thick = match (combat, ready) {
        (true, true) => 4.6,
        (true, false) | (false, true) => 3.0,
        (false, false) => 2.0,
    } * k;
    let start = o.mark();
    if distant {
        // Leave room for the rounded ends and dark outline on a small screen.
        let edge = |i: usize| {
            let (sin, cos) = (i as f32 * core::f32::consts::TAU / 48.0).sin_cos();
            [at[0] + r*sin, at[1] + r*cos]
        };
        for i in (0..48).step_by(6) {
            o.line(edge(i), edge(i+1), thick, ink);
            o.line(edge(i+1), edge(i+2), thick, ink);
        }
    } else {
        o.ring(at, r, thick, ink);
    }
    if combat {
        // Never displace the solution. Let the aircraft show through the
        // rim as it crosses, and through the dot at long range. At very
        // close quarters keep enough of the circle to judge its centre.
        let dot = o.mark();
        if !ready { centre_dot(o, at, k, thick, ink); }
        if let Some((target, half)) = s.fight.0.seen().and_then(|p| wings(o, s, p)) {
            let gap = (0.7 * half).clamp(2.5*k, 6.0*k);
            let edge = o.edge_width(EDGE_WIDTH);
            if !ready { o.clear_disc_since(dot, target, gap, edge, 2); }
            o.clear_disc_since(start, target, gap, edge, if distant { 2 } else { 1 });
        }
        return;
    }
    // In the fight the winged circle is reserved for velocity.
    o.line([at[0] - 3.0 * r, at[1]], [at[0] - 1.6 * r, at[1]], thick, ink);
    o.line([at[0] + 1.6 * r, at[1]], [at[0] + 3.0 * r, at[1]], thick, ink);
    o.line([at[0], at[1] - r], [at[0], at[1] - 2.2 * r], thick, ink);
    centre_dot(o, at, k, thick, ink);
    // Fixed range is already on the glass or on the canopy reference. A moving
    // number here would cover the target and cut through the speed readout.
    if crate::hud::combiner::fitted(s) { return; }
    let feet = to_ft(a.far);
    let said = if feet < 1_000.0 { format!("{:.0}", (feet / 10.0).round() * 10.0) } else { format!("{:.0}", (feet / 100.0).round() * 100.0) };
    let size = 19.0 * k;
    o.text(&said, [at[0], at[1] + 2.6 * r + size], Align::Middle, size, ink);
}

fn centre_dot(o: &mut Overlay, at: [f32; 2], k: f32, thick: f32, ink: Ink) {
    o.line([at[0] - 0.9 * k, at[1]], [at[0] + 0.9 * k, at[1]], thick, ink);
    o.line([at[0], at[1] - 0.9 * k], [at[0], at[1] + 0.9 * k], thick, ink);
}

/// The rounds' own way, from near to far, with a fighter's wings either side of it at each range: put him between the rails
/// where his wings touch, and a burst meets him. In a turn it is where the rounds really go; straight and level they go away
/// from the eye, and it is laid out below the gun cross instead, far end up.
fn funnel(o: &mut Overlay, s: &Shown, cross: [f32; 2], ink: Ink) {
    let k = marks(s.glass.as_ref());
    let jet = &s.frame.player;
    let (vel, nose) = (jet.vel, jet.att.forward());
    let turn = gun::turn(jet.att, jet.rates);
    // The locus is relative to the aircraft now. Its forward travel is
    // already subtracted, so adding airspeed again would shorten the rails.
    let locus = |age| gun::locus(vel, nose, turn, M61, age);
    // Fifty-metre steps put both range marks on their exact samples.
    const STEPS: usize = 15;
    let mut path: Vec<([f32; 2], f64, f32)> = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let far = gun::NEAR + (gun::FAR - gun::NEAR) * i as f64 / STEPS as f64;
        let mut age = (far - gun::MUZZLE) / M61.speed;
        for _ in 0..2 {
            age += (far - locus(age).length()) / M61.speed;
        }
        let Some((at, half)) = wings(o, s, jet.pos + locus(age)) else { return };
        path.push((at, far, half));
    }
    let (near, far) = (path[0], path[path.len() - 1]);
    let laid = ((near.0[0] - far.0[0]).powi(2) + (near.0[1] - far.0[1]).powi(2)).sqrt() < 0.8 * near.2;
    let thick = 2.2 * k;
    let rails: Vec<([f32; 2], [f32; 2])> = path
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if !laid {
                let (before, after) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
                let (dx, dy) = (after.0[0] - before.0[0], after.0[1] - before.0[1]);
                let long = (dx * dx + dy * dy).sqrt();
                return if long > 1e-3 { ([p.0[0] - dy / long * p.2, p.0[1] + dx / long * p.2], [p.0[0] + dy / long * p.2, p.0[1] - dx / long * p.2]) } else { (p.0, p.0) };
            }
            // Far end up by the gun cross, near end wide below it.
            let up = ((p.1 - gun::NEAR) / (gun::FAR - gun::NEAR)) as f32;
            ([cross[0] - p.2, cross[1] + 1.6 * FUNNEL.0 * k * (1.0 - up)], [cross[0] + p.2, cross[1] + 1.6 * FUNNEL.0 * k * (1.0 - up)])
        })
        .collect();
    for w in rails.windows(2) {
        o.line(w[0].0, w[1].0, thick, ink);
        o.line(w[0].1, w[1].1, thick, ink);
    }
    for &range in &FUNNEL.1 {
        let Some(i) = (0..path.len()).find(|&i| path[i].1 >= range) else { continue };
        o.line(rails[i].0, rails[i].1, thick, ink);
    }
}

/// The camera projects from the middle of the picture. The safe edges
/// constrain where the pointer stops, never the bearing it flies along.
pub(crate) enum Contact {
    Visible([f32; 2]),
    Outside { at: [f32; 2], way: [f32; 2] },
}

pub(crate) fn contact(o: &Overlay, s: &Shown, him: V3, solution: bool) -> Contact {
    let [l,t,r,b] = s.glass.as_ref().map_or([SAFE,60.0,o.width-SAFE,HEIGHT-60.0], |g| g.clear(o.width));
    if let Some(p) = shows_at(s, o.width, him)
        && (solution || p[0] > l && p[0] < r && p[1] > t && p[1] < b)
    {
        return Contact::Visible(p);
    }
    let side = s.camera.att.unrotate(him - s.camera.eye);
    let (x, y) = (side.x as f32, -side.y as f32);
    let length = x.hypot(y);
    let way = if length > 1e-4 { [x/length, y/length] } else { [0.0, 1.0] };
    let (cx, cy) = (o.width*0.5, HEIGHT*0.5);
    let k = marks(s.glass.as_ref());
    let big = if fight_glass(s) { 18.0*k } else { ARROW*k };
    let combat = s.fight.0.phase.is_on();
    let (left,right) = match s.glass.filter(|_| combat) {
        Some(g) => {
            let (left,right) = g.combat_sides(o.width);
            (left+arrow_room(&g), right-arrow_room(&g))
        }
        None => (l+3.0*big, r-3.0*big),
    };
    let mut top = t+3.0*big;
    if combat && (s.padlock.is_none() || terrain(s)) {
        top = top.max(crate::hud::combiner::tape_bottom(t,k.min(1.65))+big);
    }
    let across = if way[0] < 0.0 { cx-left } else { right-cx };
    let down = if way[1] < 0.0 { cy-top } else { b-3.0*big-cy };
    let distance = 1.0 / (way[0].abs()/across.max(1.0)).max(way[1].abs()/down.max(1.0));
    Contact::Outside { at: [cx+way[0]*distance,cy+way[1]*distance], way }
}

/// A bright mark round him while he is small, or an arrow at the edge of the glass when he is out of it, and how far he is.
fn him(o: &mut Overlay, s: &Shown, fight: &Fight) {
    let Some(him) = fight.seen() else { return };
    let (jet, camera) = (&s.frame.player, &s.camera);
    let far = (him - jet.pos).length();
    let locked = s.padlock.is_some();
    // Reserve peak brightness for the computed firing ring.
    let colour = if fight.phase.is_on() { WHITE } else { BRIGHT };
    let cue = solution(o, s).filter(|_| fight.phase.is_on());
    let brackets_only = locked && cue.is_none();
    let k = if brackets_only { marks(s.glass.as_ref()) } else { navigation::sight_size(o,s) };
    let marker = if fight_glass(s) {
        let Some(marker) = navigation::contact(o,s,him) else { return };
        marker
    } else { contact(o, s, him, cue.is_some()) };
    let at = match marker {
        Contact::Visible(at) => {
            let centred = cue.is_some_and(|(a, mark)| {
                a.ready() && (mark[0]-at[0]).hypot(mark[1]-at[1]) < 12.0*k
            });
            if brackets_only || far > NEAR && !centred {
                // Keep the aircraft in brackets until the ring takes over.
                let span = (9.0 / far / tan(0.5 * camera.fov_y)) as f32 * HEIGHT * 0.5;
                // Leave two complete corners even when the ring crosses
                // diagonally. With no ring the tracking box can stay small.
                let clearance = if brackets_only { 13.0 } else if fight.phase.is_on() { RING + 7.0 } else { 21.0 };
                let half = (span + 7.0*k).max(clearance*k);
                let corners = o.mark();
                for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let c = [at[0] + a * half, at[1] + b * half];
                    o.line(c, [c[0] - a * half * 0.42, c[1]], 3.0 * k, colour);
                    o.line(c, [c[0], c[1] - b * half * 0.42], 3.0 * k, colour);
                }
                if let Some((_, mark)) = cue {
                    // A corner is one symbol. Drop both arms together when
                    // either reaches the rim, leaving the other corners up.
                    o.clear_disc_since(corners, mark, (RING + 5.0)*k, o.edge_width(EDGE_WIDTH), 2);
                    if !in_view(o, at, half + 4.0*k) {
                        o.clip_lines_since(corners, [0.0, 0.0, o.width, HEIGHT]);
                    }
                }
            }
            [at[0], at[1] + (9.0 / far / tan(0.5 * camera.fov_y)) as f32 * HEIGHT * 0.5 + 64.0 * k]
        }
        Contact::Outside { at: middle, way: [dx,dy] } => {
            let big = if fight_glass(s) { 18.0*k } else { ARROW*k };
            let tip = [middle[0]+dx*0.6*big, middle[1]+dy*0.6*big];
            for turn in [1.0, -1.0] {
                let end = [tip[0]-(dx+dy*turn*0.8)*big, tip[1]-(dy-dx*turn*0.8)*big];
                o.line(tip, end, big*0.2, colour);
            }
            [middle[0], middle[1] + 2.2 * big]
        }
    };
    // In the Raptor the combiner or the canopy reference already carries range.
    // Only the direction cue follows a target outside the glass.
    if fight.phase.is_on() || crate::hud::combiner::fitted(s) && (locked || crate::hud::combiner::aperture(s, o.width).is_some()) {
        return;
    }
    let (who, how_good) = fight.who();
    let way = crate::hud::awareness::range(far, s.settings.comfort.metric);
    let label = if crate::hud::combiner::fitted(s) || o.width < HEIGHT { way } else if locked { format!("PADLOCK  {who} {how_good}  {way}") } else { format!("{who} {how_good}  {way}") };
    let letters = if s.glass.is_none() { 22.0 } else { 17.0 * k };
    let glass = s.glass.map_or([SAFE,60.0,o.width-SAFE,HEIGHT-60.0], |g| g.clear(o.width));
    let letters = letters.min((glass[2] - glass[0]) / Overlay::text_width(&label, 1.0));
    let size = Overlay::text_width(&label, letters);
    let x = at[0].clamp(glass[0] + size * 0.5, (glass[2] - size * 0.5).max(glass[0] + size * 0.5));
    let y = at[1];
    o.text(&label, [x, y.clamp(glass[1] + letters, glass[3] - letters)], Align::Middle, letters, BRIGHT);
}

/// Terrain has priority over both the heading and the range, even looking aft.
pub(crate) fn terrain(s: &Shown) -> bool {
    s.fight.0.phase.is_on() && (s.frame.gcas.flying || s.frame.gcas.time_to_go.is_some())
}

/// An urgent message takes the heading's place.
pub(crate) fn warning(s: &Shown) -> Option<&'static str> {
    use super::fight::Hint;
    if s.frame.gcas.flying { return Some("AUTO GCAS"); }
    if s.frame.pilot.blackout_left > 0.0 { return Some("BLACKOUT"); }
    if s.frame.gcas.time_to_go.is_some() { return Some("PULL UP"); }
    if !s.settings.help { return None; }
    if s.fight.0.unload(s.frame) { return Some("UNLOAD"); }
    match s.fight.0.hint {
        Hint::Wounded => Some("ENGINE HIT"),
        Hint::Hit => Some("HIT"),
        _ => None,
    }
}

/// Game results are outside the projector. A warning also stays available
/// when the pilot is looking away from the glass.
pub(crate) fn annunciation(o: &mut Overlay, s: &Shown, on_glass: bool) {
    let (fight, word) = s.fight;
    if fight.phase.is_on() && (on_glass || warning(s).is_none()) { return; }
    let start = o.mark();
    words(o,s,fight,word);
    o.outline_since(start, [0.0,0.012,0.018,0.85], o.edge_width(EDGE_WIDTH));
}

/// What is happening, in a word or four; and the big words when the fight is decided.
fn words(o: &mut Overlay, s: &Shown, fight: &Fight, word: Option<(Line, f64)>) {
    let k = marks(s.glass.as_ref());
    let (centre, wide) = (o.width * 0.5, o.width);
    let top = s.glass.as_ref().map_or(60.0, |g| g.clear(wide)[1]);
    let fitted = crate::hud::combiner::fitted(s);
    let radio = if fitted && wide < HEIGHT && s.glass.is_none() { 166.0 } else if fitted { 58.0 } else { UNDER * k };
    let size = |words: &str, want: f32| want.min((wide - 2.0 * SAFE) / Overlay::text_width(words, 1.0));
    let say = |o: &mut Overlay, words: &str, y: f32, want: f32, ink: Ink| o.text(words, [centre, y], Align::Middle, size(words, want), ink);
    match fight.phase {
        Phase::Merge | Phase::Fight => {
            if let Some(alert) = warning(s) {
                say(o, alert, top + 50.0*k, 27.0*k, AMBER);
            }
        }
        Phase::Won => say(o, if fight.got_out { "HE'S OUT" } else { "SPLASH" }, top.max(76.0) + 40.0 * k, 30.0 * k, BRIGHT),
        Phase::Lost => say(o, fight.line().trim_end_matches('.'), top.max(76.0) + 40.0 * k, 30.0 * k, AMBER),
        Phase::Free | Phase::Left => {
            if let Some((line, _)) = word.filter(|(_, age)| *age < 2.2) {
                say(o, &line.text.to_uppercase(), top + radio, if fitted { 23.0 } else { 40.0 * k }, WHITE);
            }
        }
    }
}

/// The words of a fight stand under the ribbon of the heading and what is written there: so far down from the top of the glass.
const UNDER: f32 = 205.0;

/// What is left in the gun, and how the run is going.
fn count(o: &mut Overlay, s: &Shown, fight: &Fight, ink: Ink) {
    let k = marks(s.glass.as_ref());
    let left = s.frame.player.ammo;
    let said = if left == 0 { "GUN EMPTY".to_string() } else { format!("GUN {left}") };
    let size = 20.0 * k;
    let glass = s.glass.as_ref().map_or([SAFE, 60.0, o.width - SAFE, HEIGHT - 60.0], |g| g.clear(o.width));
    let compact = s.glass.is_none() && s.view == crate::camera::View::Chase && o.width < HEIGHT;
    let y = if compact { HEIGHT - 24.0 } else { glass[3] - size };
    // In chase view on TV/desktop the speed, power bar, and boost word sit in the bottom-left corner, so lift the gun count clear above them.
    let gun_y = if s.glass.is_none() && s.view == crate::camera::View::Chase { HEIGHT - 208.0 } else { y };
    if crate::hud::combiner::fitted(s) { return; }
    o.text(&said, [glass[0], gun_y], Align::Left, size, if left == 0 { AMBER } else { ink });
    if fight.phase.has_him() && (fight.won, fight.best) != (0, 0) {
        let score = fight.score();
        let score = score.trim_end_matches('.');
        o.text(score, [glass[2], y], Align::Right, size, QUIET);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::View;
    use crate::career::Career;
    use crate::dogfight::gun::Help;
    use crate::hud::{GREEN, Learn};
    use crate::land::Plain;
    use crate::menu::{Menu, Page};
    use crate::mission::rejoin::LEADER;
    use crate::settings::Settings;
    use crate::teach::{Caption, Teacher};
    use guns_core::units::deg;
    use guns_core::{Device, Frame, JetFrame, Quat, v3};
    use guns_render::Camera;

    fn fight_at(him_pos: V3) -> (Frame, Fight, Camera) {
        let pos = v3(0.0, 2_000.0, 0.0);
        let frame = Frame {
            player: JetFrame { pos, ammo: M61.rounds, vel: V3::FORWARD * 220.0, att: Quat::IDENTITY, alive: true, ..Default::default() },
            others: vec![JetFrame { id: LEADER, pos: pos + him_pos, vel: V3::FORWARD * 200.0, att: Quat::IDENTITY, alive: true, ..Default::default() }],
            ..Default::default()
        };
        let mut fight = Fight::new(&Career::default());
        fight.phase = Phase::Fight;
        fight.watch(&frame, Help::NONE);
        let camera = Camera { eye: frame.player.pos, att: Quat::IDENTITY, fov_y: deg(70.0), near: 0.1 };
        (frame, fight, camera)
    }

    fn with_shown(frame: &Frame, fight: &Fight, camera: Camera, f: impl FnOnce(&mut Shown)) {
        with_settings(frame, fight, camera, &Settings::default(), f);
    }

    fn with_settings(frame: &Frame, fight: &Fight, camera: Camera, settings: &Settings, f: impl FnOnce(&mut Shown)) {
        let menu = Menu { page: Page::Flying, ..Default::default() };
        let career = Career::default();
        let teacher = Teacher::default();
        let sofa = Default::default();
        let mut shown = Shown {
            circuit: None,
            menu: &menu,
            frame,
            camera,
            view: View::Cockpit,
            settings,
            device: Device::Pad,
            card: None,
            note: None,
            crashed: None,
            fault: None,
            helo: None,
            wheels: None,
            foot: None,
            quad: None,
            fire_drones: None,
            tow: None,
            pair: None,
            nordo: None,
            back: None,
            bush: None,
            race: None,
            air_fire: None,
            sofa: &sofa,
            chooser: 0,
            recovery: [None; 2],
            land: &Plain,
            own: true,
            fight: (fight, None),
            runway: None,
            landed: None,
            way_back: false,
            asks: None,
            brought: false,
            rotate: 70.0,
            mission: None,
            album: (&career, 0, false),
            north: false,
            veil: 0.0,
            timing: None,
            machine: "",
            radio: "",
            boost: "",
            by_place: false,
            learn: Learn {
                teacher: &teacher,
                caption: Caption::default(),
                play: None,
                grip: Default::default(),
                hands: false,
                desk: None,
                office: None,
                elsewhere: None,
                radio: (None, false),
                ring: None,
                no_runway: false,
                learner: false,
                way_out: false,
                landing: None,
                time: 0.0,
            },
            glass: None,
            space_rows: None,
            diagram: Default::default(),
            padlock: None,
            rally: None,
        };
        f(&mut shown);
    }

    #[test]
    fn blackout_replaces_advice_until_the_stick_works_again() {
        let (mut frame, mut fight, camera) = fight_at(V3::FORWARD * 800.0);
        fight.hint = super::super::fight::Hint::Faint;
        frame.pilot.grey = 0.4;
        frame.player.g = 8.0;
        with_shown(&frame, &fight, camera, |s| assert_eq!(warning(s), Some("UNLOAD")));
        frame.player.g = 1.0;
        with_shown(&frame, &fight, camera, |s| assert_eq!(warning(s), None));
        let settings = Settings { help: false, ..Settings::default() };
        for seconds in [15.0, 9.4, 0.01] {
            frame.pilot.blackout_left = seconds;
            for (active, soon, expected) in [(false, None, "BLACKOUT"), (false, Some(0.2), "BLACKOUT"),
                                             (true, None, "AUTO GCAS")] {
                frame.gcas = guns_core::frame::GcasFrame { flying: active, time_to_go: soon };
                with_settings(&frame, &fight, camera, &settings, |s| {
                    assert_eq!(warning(s), Some(expected));
                    for (w,h) in [(1366,768), (852,393), (393,852), (320,568)] {
                        s.glass = (w != 1366).then_some(crate::Glass { tall: h as f32, edges: [0.0;4] });
                        let mut o = Overlay::new((w,h));
                        words(&mut o, s, &fight, None);
                        let [l,t,r,b] = o.bounds();
                        assert!(l > 0.0 && r < w as f32 && t > 0.0 && b < h as f32 * 0.2,
                                "{w}x{h} {seconds} {expected} {:?}", o.bounds());
                    }
                });
            }
        }
    }

    #[test]
    fn terrain_takes_the_heading_slot_even_with_hints_off_or_looking_back() {
        let (mut frame, fight, camera) = fight_at(-V3::FORWARD * 950.0);
        let settings = Settings { help: false, ..Settings::default() };
        for (flying, left, label) in [(false, None, None), (false, Some(0.8), Some("PULL UP")),
                                      (true, None, Some("AUTO GCAS"))] {
            frame.gcas = guns_core::frame::GcasFrame { flying, time_to_go: left };
            with_settings(&frame, &fight, camera, &settings, |s| {
                assert_eq!(warning(s), label);
                for size in [(1366,768), (852,393), (393,852), (320,568)] {
                    s.glass = (size.0 != 1366).then_some(crate::Glass { tall: size.1 as f32, edges: [0.0;4] });
                    for locked in [false,true] {
                        s.padlock = locked.then_some(frame.others[0].pos);
                        let mut o = Overlay::new(size);
                        words(&mut o, s, &fight, None);
                        if label.is_none() {
                            assert!(o.is_empty());
                        } else {
                            let [l,t,r,b] = o.bounds();
                            let top = s.glass.as_ref().map_or(60.0, |g| g.clear(o.width)[1]);
                            let floor = crate::hud::combiner::tape_bottom(top, marks(s.glass.as_ref()));
                            assert!(l > 0.0 && r < size.0 as f32 && t > 0.0 && b < floor * size.1 as f32 / HEIGHT,
                                "{size:?} {label:?} {:?}", o.bounds());
                        }
                    }
                }
            });
        }
    }

    /// An off-screen target draws its edge arrow on the side the target actually lies: above at the top, below at the
    /// bottom, left on the left, right on the right, and dead six cleanly on the bottom edge.
    #[test]
    fn off_screen_arrow_points_toward_target_in_every_direction() {
        let measure = |offset: V3| {
            let (frame, fight, camera) = fight_at(offset);
            let mut o = Overlay::new((1920, 1080));
            with_shown(&frame, &fight, camera, |s| him(&mut o, s, &fight));
            assert!(!o.is_empty(), "{offset:?}");
            o.bounds()
        };
        let above = measure(v3(0.0, 600.0, 0.0));
        let below = measure(v3(0.0, -600.0, 0.0));
        let right = measure(v3(600.0, 0.0, 0.0));
        let left = measure(v3(-600.0, 0.0, 0.0));
        let behind = measure(v3(0.0, 0.0, -600.0));

        assert!(above[1] > crate::hud::combiner::tape_bottom(60.0, 1.0), "arrow crossed heading: {above:?}");
        assert!(above[1] < 220.0 && above[3] < 360.0, "above should sit at top edge: {above:?}");
        assert!(below[1] > 760.0 && below[3] <= 1080.0, "below should sit at bottom edge: {below:?}");
        assert!(right[0] > 1400.0 && right[2] <= 1920.0, "right should sit at right edge: {right:?}");
        assert!(left[0] >= 0.0 && left[2] < 520.0, "left should sit at left edge: {left:?}");
        assert!(behind[1] > 760.0 && behind[3] <= 1080.0, "dead six should sit cleanly at bottom edge: {behind:?}");
    }

    #[test]
    fn a_pointer_keeps_its_bearing_between_the_thumbs_and_air_data() {
        for (w,h,edges) in [
            (852,393,[59.0,0.0,59.0,21.0]), (667,350,[59.0,0.0,59.0,21.0]),
            (844,390,[47.0,0.0,0.0,21.0]), (393,852,[0.0,59.0,0.0,34.0]),
        ] {
            let g = crate::Glass { tall: h as f32, edges };
            for x in [-1.0, 1.0] {
                for y in [-1.0, -0.08, 0.0, 0.08, 1.0, 1.4] {
                    let (frame, fight, camera) = fight_at(v3(x, y, -1.0)*700.0);
                    with_shown(&frame, &fight, camera, |s| {
                        s.glass = Some(g);
                        s.device = Device::Touch;
                        let mut o = Overlay::new((w,h));
                        let Contact::Outside { at, .. } = contact(&o, s, fight.seen().unwrap(), false)
                            else { panic!("a target behind needs a pointer") };
                        let (dx,dy) = (at[0]-o.width*0.5, HEIGHT*0.5-at[1]);
                        assert!((dx*y as f32-dy*x as f32).abs() < 0.01 && dx*x as f32 > 0.0);
                        him(&mut o, s, &fight);
                        let [l,_,r,_] = o.bounds();
                        assert!(l > edges[0]+64.0 && r < w as f32-edges[2]-58.0, "{w} {l} {r}");
                        if y == 0.0 || w < h && y == 1.4 {
                            let mut data = Overlay::new((w,h));
                            crate::hud::combiner::combat(&mut data, s, GREEN);
                            let [left,_,right,bottom] = data.text_bounds();
                            assert!(right > left && left < w as f32*0.5 && right > w as f32*0.5);
                            if w > h {
                                assert!(r < left || l > right, "{w} {l} {r} against {left} {right}");
                            } else {
                                assert!(bottom < h as f32*0.45, "data crossed the controls: {h} {bottom}");
                            }
                        }
                    });
                }
            }
        }
    }

    #[test]
    fn crossing_sight_tracks_the_target_when_aligned_even_with_head_motion() {
        let (mut frame, mut fight, mut camera) = fight_at(v3(-85.0, 10.0, 650.0));
        frame.others[0].vel = v3(190.0, 32.0, 125.0);
        fight.watch(&frame, Help::NONE);
        let way = fight.aim.unwrap().point.unwrap().0;
        frame.player.att = Quat::look(way, V3::UP);
        camera.att = frame.player.att;
        fight.watch(&frame, Help::NONE);
        let a = fight.aim.unwrap();
        assert!(a.shoot);
        for offset in [V3::ZERO, crate::camera::RAPTOR_EYE, v3(-0.2, 1.3, 2.0)] {
            camera.eye = frame.player.pos + offset;
            with_shown(&frame, &fight, camera, |s| {
                let o = Overlay::new((1920,1080));
                let cross = gun_cross(&o, s).unwrap();
                let mark = impact_on_screen(&o, s, a).unwrap();
                let target = shows_at(s, o.width, frame.others[0].pos).unwrap();
                assert!((cross[0]-960.0).hypot(cross[1]-540.0) < 0.01);
                assert!((mark[0]-target[0]).hypot(mark[1]-target[1]) < 0.1);
                assert!((cross[0]-mark[0]).abs() > 50.0, "crossing needs lead");
            });
        }
        frame.player.ammo = 0;
        with_shown(&frame, &fight, camera, |s| {
            let mut o = Overlay::new((1920,1080));
            sight(&mut o, s, GREEN);
            assert!(o.is_empty(), "neither cross nor firing cue on an empty gun");
        });
    }

    #[test]
    fn a_long_range_intercept_is_not_a_fire_cue() {
        let (_, fight, _) = fight_at(V3::FORWARD * 500.0);
        let on = fight.aim.unwrap();
        assert!(on.ready());
        assert!(!Aim { shoot: false, ..on }.ready());
        assert!(Aim { far: gun::FAR, ..on }.ready());
        assert!(!Aim { far: gun::FAR + 0.1, ..on }.ready());
    }

    #[test]
    fn a_visible_crossing_keeps_the_sight_until_the_target_leaves_the_picture() {
        let (frame, fight, camera) = fight_at(v3(400.0, 0.0, 500.0));
        assert!(!fight.aim.unwrap().seen, "beyond the physical glass");
        with_shown(&frame, &fight, camera, |s| {
            let wide = Overlay::new((1920, 1080));
            let narrow = Overlay::new((960, 1080));
            let (a, at) = solution(&wide, s).unwrap();
            assert!(!a.ready());
            assert_eq!(at, impact_on_screen(&wide, s, a).unwrap());
            assert!(solution(&narrow, s).is_none());
        });
        let (frame, fight, camera) = fight_at(v3(0.0, 0.0, -500.0));
        with_shown(&frame, &fight, camera, |s| {
            assert!(solution(&Overlay::new((1920, 1080)), s).is_none());
        });
    }

    #[test]
    fn the_jet_crosses_the_rim_without_losing_the_sight_or_covering_the_contact() {
        for (size, device) in [((1366,768),Device::Keyboard), ((852,393),Device::Touch)] {
            let phone = (device == Device::Touch).then_some(crate::Glass { tall: 393.0, edges: [59.0,0.0,59.0,21.0] });
            let k = marks(phone.as_ref());
            let mut passing = [0; 3];
            for depth in [350.0,800.0,1500.0] {
                let step = depth * 2.0 * tan(deg(35.0)) * f64::from(k / HEIGHT);
                for i in -60..=60 {
                    for j in [-i,0,i] {
                        let (frame, mut fight, camera) = fight_at(v3(f64::from(i)*step,f64::from(j)*step,depth));
                        fight.watch(&frame, Help::on(device));
                        with_shown(&frame, &fight, camera, |s| {
                            s.glass = phone;
                            let mut ring = Overlay::new(size);
                            let (a, mark) = solution(&ring, s).unwrap();
                            let target = shows_at(s, ring.width, frame.others[0].pos).unwrap();
                            sight(&mut ring, s, GREEN);
                            let lines = ring.mark();
                            assert!(lines >= if a.in_range() { 14 } else { 10 }, "lost the sight at {i} {j} {depth}");
                            let edge = ring.edge_width(EDGE_WIDTH);
                            ring.outline_since(0, WHITE, edge);
                            ring.clear_disc_since(0,target,2.4*k,0.0,1);
                            assert_eq!(ring.mark(), 2*lines, "covered the aircraft at {i} {j} {depth}");

                            let mut contact = Overlay::new(size);
                            him(&mut contact, s, &fight);
                            let arms = contact.mark();
                            assert_eq!(arms % 2, 0, "half a corner");
                            if !a.ready() { assert!(arms >= 4, "lost the contact at {i} {j} {depth}"); }
                            contact.outline_since(0, WHITE, edge);
                            contact.clear_disc_since(0,mark,(RING+4.8)*k,0.0,1);
                            assert_eq!(contact.mark(), 2*arms, "crossed the sight at {i} {j} {depth}");
                            if arms > 0 && arms < 8 { passing[0] += 1; }
                            if a.ready() && lines < 20 { passing[1] += 1; }
                            if !a.in_range() && lines < 16 { passing[2] += 1; }
                        });
                    }
                }
            }
            assert!(passing.iter().all(|&n| n > 0), "{device:?} {passing:?}");
        }
    }

    #[test]
    fn no_edge_arrow_while_the_target_and_sight_are_both_in_the_picture() {
        let (frame, fight, mut camera) = fight_at(v3(0.0,0.0,600.0));
        camera.att = Quat::from_heading_pitch_bank(0.0,deg(-33.0),0.0);
        with_shown(&frame,&fight,camera,|s| {
            let mut o = Overlay::new((1366,768));
            let at = shows_at(s, o.width, frame.others[0].pos).unwrap();
            assert!(at[1] > 0.0 && at[1] < 60.0);
            assert!(solution(&o,s).unwrap().0.ready());
            him(&mut o,s,&fight);
            assert!(o.is_empty(), "a centred target needs no direction arrow");
            sight(&mut o,s,GREEN);
            assert_eq!(o.mark(),20);
        });
    }

    #[test]
    fn crossing_has_one_aim_point_and_padlock_has_none() {
        let (mut frame, mut fight, camera) = fight_at(v3(0.0, 0.0, 650.0));
        frame.others[0].vel = v3(175.0, 0.0, 120.0);
        fight.watch(&frame, Help::NONE);
        with_shown(&frame, &fight, camera, |s| {
            let mut o = Overlay::new((1920, 1080));
            let (a, p) = solution(&o, s).unwrap();
            assert!(!a.shoot && (p[0] - gun_cross(&o, s).unwrap()[0]).abs() > 50.0);
            sight(&mut o, s, GREEN);
            assert_eq!(o.mark(), 22, "no competing fixed cross");
            s.padlock = Some(frame.others[0].pos);
            assert!(solution(&o, s).is_none());
            let mut locked = Overlay::new((1920, 1080));
            sight(&mut locked, s, GREEN);
            assert!(locked.is_empty());
        });
    }

    #[test]
    fn looking_back_through_the_glass_recovers_the_same_ring_and_only_the_ring() {
        let (mut frame, mut fight, mut camera) = fight_at(v3(0.0,0.0,650.0));
        frame.player.kind = guns_core::JetKind::F22;
        camera.eye = frame.player.pos + crate::camera::RAPTOR_EYE + v3(0.0,-0.026,0.185);
        let settings = Settings { fight_cockpit:true, ..Default::default() };
        for crossing in [0.0,65.0,-65.0] {
            frame.others[0].vel.x = crossing;
            fight.watch(&frame, Help::NONE);
            assert_eq!(fight.aim.unwrap().ready(),crossing == 0.0);
            for (size,touch) in [((1440,900),false),((852,393),true),((393,852),true)] {
                with_settings(&frame,&fight,camera,&settings,|s| {
                    if touch { s.glass = Some(crate::Glass { tall:size.1 as f32,edges:[0.0;4] }); }
                    let mut forward = Overlay::new(size);
                    sight(&mut forward,s,GREEN);
                    crate::hud::project(&mut forward,s,0);
                    let ring = forward.projected_lines().collect::<Vec<_>>();
                    assert!(!ring.is_empty());
                    s.padlock = Some(frame.others[0].pos);
                    let mut locked = Overlay::new(size);
                    draw(&mut locked,s,GREEN);
                    assert_eq!(locked.projected_lines().collect::<Vec<_>>(),ring);
                    if crossing == 0.0 {
                        assert_eq!(locked.mark(),ring.len(),"no duplicate brackets on a centred shot");
                    } else {
                        assert!(locked.mark() > ring.len(),"keep the displaced contact visible");
                    }
                });
            }
        }
    }

    #[test]
    fn padlock_does_not_put_a_ring_on_the_strip_or_beyond_the_projector() {
        let settings = Settings { fight_cockpit:true, ..Default::default() };
        for (x,pitch) in [(0.0,0.0),(0.0,21.0),(290.0,0.0)] {
            let (mut frame, mut fight, mut camera) = fight_at(v3(x,0.0,600.0));
            frame.player.kind = guns_core::JetKind::F22;
            camera.eye = frame.player.pos + crate::camera::RAPTOR_EYE + v3(0.0,-0.026,0.185);
            camera.att = Quat::look(V3::from_heading((frame.others[0].pos-camera.eye).heading(),deg(pitch)),V3::UP);
            for phase in [Phase::Merge,Phase::Fight,Phase::Won,Phase::Left] {
                fight.phase = phase;
                with_settings(&frame,&fight,camera,&settings,|s| {
                    s.padlock = Some(frame.others[0].pos);
                    let mut o = Overlay::new((1440,900));
                    let a = fight.aim.unwrap();
                    let p = impact_on_screen(&o,s,a).unwrap();
                    assert!(in_view(&o,p,30.0) && a.seen);
                    // The lower centre used to be covered. Protect the side column instead.
                    assert!(crate::hud::awareness::clear_of_strip(&o,s,p,20.0));
                    assert!(!crate::hud::awareness::clear_of_strip(&o,s,[180.0,810.0],20.0));
                    draw(&mut o,s,GREEN);
                    let lit = phase == Phase::Fight && x == 0.0;
                    assert_eq!(o.projected_lines().next().is_some(),lit,"{phase:?} {x} {pitch}");
                });
            }
        }
    }

    #[test]
    fn navigation_is_clear_until_the_pilot_calls_for_the_training_sight() {
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD * 600.0);
        frame.player.kind = guns_core::JetKind::F22;
        frame.others.clear();
        camera.eye = frame.player.pos + crate::camera::RAPTOR_EYE;
        fight.phase = Phase::Free;
        fight.watch(&frame, Help::NONE);
        for (selected, firing) in [(false,false), (true,false), (false,true)] {
            frame.player.firing = firing;
            let settings = Settings { practice_sight: selected, ..Default::default() };
            with_settings(&frame, &fight, camera, &settings, |shown| {
                let mut o = Overlay::new((1920,1080));
                draw(&mut o, shown, GREEN);
                assert_eq!(!o.is_empty(), selected || firing);
                if !o.is_empty() {
                    let [l, t, r, b] = crate::hud::combiner::aperture(shown,o.width).unwrap();
                    let [x,y,u,v] = o.bounds();
                    assert!(x >= l-2.0 && y >= t-2.0 && u <= r+2.0 && v <= b+2.0);
                }
            });
        }
    }

    #[test]
    fn five_degree_elbows_are_measured_from_level_across_the_rendered_glass() {
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD*900.0);
        frame.player.kind = guns_core::JetKind::F22;
        frame.player.cas = 225.0;
        frame.player.agl = 3600.0;
        frame.others.clear();
        fight.phase = Phase::Free;
        let size = (1280,720);
        for pitch in [0.0,1.9,-1.9] {
            frame.player.att = Quat::from_heading_pitch_bank(0.0,deg(pitch),0.0);
            frame.player.vel = V3::FORWARD*225.0;
            fight.watch(&frame,Help::NONE);
            camera.eye = frame.player.pos + frame.player.att.rotate(crate::camera::RAPTOR_EYE+v3(0.0,-0.026,0.185));
            camera.att = frame.player.att;
            camera.fov_y = deg(42.0);
            with_shown(&frame,&fight,camera,|s| {
                let o = crate::hud::draw(s,size);
                let focal = 360.0/tan(camera.fov_y*0.5);
                let row = |angle| 360.0+focal*tan(deg(pitch-angle));
                for angle in [-5.0, 5.0] {
                    let x = if angle < 0.0 { 2.7 } else { 5.5 };
                    let dx = focal*tan(deg(x))/guns_core::math::cos(deg(pitch-angle));
                    for side in [-1.0,1.0] {
                        let found = o.projected_lines().any(|([x,y,u,v],_,_)|
                            (f64::from(x)-640.0-side*dx).abs()<0.1 && (f64::from(y)-row(angle)).abs()<0.1
                            && (u-x).abs()<1.0 && (v-y)*angle as f32 > 50.0);
                        assert!(found, "missing {angle} elbow at pitch {pitch} on side {side}");
                    }
                }
                assert!(o.projected_lines().any(|([_,y,_,v],_,_)|
                    (f64::from(y)-row(0.0)).abs()<0.1 && (y-v).abs()<0.01));
                println!("pitch {pitch}: +5 {:.2}, level {:.2}, -5 {:.2}",row(5.0),row(0.0),row(-5.0));
            });
        }
    }

    #[test]
    fn moving_the_eye_does_not_drag_the_tapes_across_the_sky() {
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD*900.0);
        frame.player.kind = guns_core::JetKind::F22;
        frame.player.cas = 215.0;
        frame.player.agl = 3000.0;
        frame.player.att = Quat::from_heading_pitch_bank(deg(135.0),deg(12.0),deg(67.0));
        frame.player.vel = frame.player.att.forward()*215.0;
        frame.others.clear();
        fight.phase = Phase::Free;
        fight.watch(&frame,Help::NONE);
        let att = frame.player.att;
        let mut worst = 0.0f64;
        for size in [(1440,900),(1704,786)] {
            let mut reference = None;
            for (yaw,pitch,roll) in [(0.0,0.0,0.0),(9.0,-6.0,1.5),(-12.0,7.0,-1.0)] {
                camera.att = att*Quat::from_heading_pitch_bank(deg(yaw),deg(pitch),deg(roll));
                for fov in [78.0,60.0,90.0] {
                    camera.fov_y = deg(fov);
                    let f = size.1 as f64*0.5/tan(camera.fov_y*0.5);
                    let direction = |x:f32,y:f32| {
                        let v = v3(x as f64-size.0 as f64*0.5,size.1 as f64*0.5-y as f64,f);
                        let a = att.unrotate(camera.att.rotate(v));
                        a*(1.0/a.z)
                    };
                    for lean in [v3(0.0,-0.026,0.185),v3(0.018,-0.049,0.192),v3(-0.021,-0.007,0.170)] {
                        camera.eye = frame.player.pos + att.rotate(crate::camera::RAPTOR_EYE+lean);
                        with_shown(&frame,&fight,camera,|s| {
                            let o = crate::hud::draw(s,size);
                            // Each index has a chamfer, two long horizontal edges and
                            // an outer vertical edge. Read the actual tip and corner
                            // back as aircraft-relative rays independent of the camera.
                            let mut points = Vec::new();
                            let strokes = o.projected_lines().map(|(ends,_,_)| ends).collect::<Vec<_>>();
                            for edges in strokes.windows(5) {
                                let [x,y,u,v] = edges[0];
                                if edges[4][2..]!=[x,y] || edges.windows(2).any(|p| p[0][2..]!=p[1][..2]) { continue; }
                                let (a,b) = (direction(x,y),direction(u,v));
                                if a.x.abs()>0.075 && (b.x-a.x)*a.x.signum()>0.006 && b.y-a.y>0.01 {
                                    points.push((a,b));
                                }
                            }
                            assert_eq!(points.len(),2,"{size:?} {yaw} {fov} {lean:?} {points:?}");
                            assert!(points[0].0.x<0.0 && points[1].0.x>0.0);
                            assert!(points.iter().all(|(tip,_)| tip.y.abs() < 0.000005), "tips off waterline");
                            let basis = reference.get_or_insert([points[0],points[1]]);
                            for (&(a,b),&(c,d)) in points.iter().zip(basis.iter()) {
                                worst = worst.max((a-c).length()).max((b-d).length());
                            }
                        });
                    }
                }
            }
        }
        println!("largest index displacement {:.6} milliradians",worst*1000.0);
        assert!(worst<0.000005);
    }

    #[test]
    fn the_framed_fight_keeps_every_projected_stroke_inside_the_glass_as_the_eye_moves() {
        use crate::hud::combiner::aperture;
        for side in [-950.0,0.0,130.0,950.0] {
            let (mut frame, fight, mut camera) = fight_at(v3(side,38.0,650.0));
            frame.player.kind = guns_core::JetKind::F22;
            frame.player.cas = 215.0;
            frame.player.agl = 2000.0;
            for size in [(1440,900),(852,393),(393,852)] {
                for (yaw,pitch,lean) in [(0.0,0.0,0.0),(12.0,-6.0,0.04),(-20.0,12.0,-0.05),(100.0,0.0,0.0)] {
                    camera.eye = frame.player.pos+crate::camera::RAPTOR_EYE+v3(lean,-0.026,0.185);
                    camera.att = Quat::from_heading_pitch_bank(deg(yaw),deg(pitch),0.0);
                    for scales in [false,true] {
                        let settings = Settings { fight_cockpit:true, scales, ..Default::default() };
                        with_settings(&frame,&fight,camera,&settings,|s| {
                            if size.0 < 1000 {
                                s.glass = Some(crate::Glass { tall:size.1 as f32, edges:[59.0,0.0,59.0,21.0] });
                            }
                            let o = crate::hud::draw(s,size);
                            let count = o.projected_lines().count();
                            if yaw == 0.0 { assert!(count>160,"{size:?} {count}"); }
                            if yaw > 90.0 { assert_eq!(count,0); }
                            let Some(rect) = aperture(s,o.width) else { assert_eq!(count,0); return };
                            let [l,t,r,b] = rect.map(|x| x*size.1 as f32/HEIGHT);
                            for ([x,y,u,v],width,_) in o.projected_lines() {
                                let cap = width*0.5-0.01;
                                assert!(x.min(u)>=l+cap && x.max(u)<=r-cap && y.min(v)>=t+cap && y.max(v)<=b-cap,
                                        "{size:?} {yaw} {side} {x} {y} {u} {v} {width} in {rect:?}");
                            }
                        });
                    }
                }
            }
        }
    }

    #[test]
    fn a_lead_ring_leaving_the_window_never_slides_along_the_frame() {
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD*700.0);
        frame.player.kind = guns_core::JetKind::F22;
        camera.eye = frame.player.pos+crate::camera::RAPTOR_EYE+v3(0.0,-0.026,0.185);
        let settings = Settings { fight_cockpit:true, ..Default::default() };
        for x in [-350.0,-240.0,-160.0,0.0,160.0,240.0,350.0] {
            let point = camera.eye+v3(x,0.0,700.0);
            fight.aim.as_mut().unwrap().mark = Some(point);
            with_settings(&frame,&fight,camera,&settings,|s| {
                let o = Overlay::new((1366,768));
                let actual = solution(&o,s).map(|(_,at)| at);
                assert_eq!(actual, if x.abs()<=160.0 { shows_at(s,o.width,point) } else { None });
            });
        }
    }

    #[test]
    fn terrain_alert_survives_looking_away_from_the_combiner() {
        let (mut frame, fight, mut camera) = fight_at(V3::FORWARD*700.0);
        frame.player.kind = guns_core::JetKind::F22;
        frame.gcas = guns_core::frame::GcasFrame { flying:false, time_to_go:Some(1.5) };
        camera.eye = frame.player.pos+crate::camera::RAPTOR_EYE+v3(0.0,-0.026,0.185);
        let settings = Settings { fight_cockpit:true, ..Default::default() };
        for yaw in [0.0,100.0] {
            camera.att = Quat::from_heading_pitch_bank(deg(yaw),0.0,0.0);
            with_settings(&frame,&fight,camera,&settings,|s| {
                let mut o = Overlay::new((1440,900));
                let shown = navigation::draw(&mut o,s,GREEN,900);
                assert_eq!(shown,yaw==0.0);
                let mut alerts = Overlay::new((1440,900));
                annunciation(&mut alerts,s,shown);
                assert_eq!(alerts.is_empty(),shown);
                assert!(!crate::hud::draw(s,(1440,900)).is_empty());
            });
        }
    }

    #[test]
    fn the_ladder_survives_a_high_alpha_recovery_with_the_path_below_the_glass() {
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD*600.0);
        frame.others.clear();
        frame.player.kind = guns_core::JetKind::F22;
        frame.player.att = Quat::from_heading_pitch_bank(0.0,deg(45.0),0.0);
        frame.player.vel = V3::from_heading(0.0,deg(28.0))*200.0;
        camera.att = Quat::from_heading_pitch_bank(0.0,deg(65.0),0.0);
        camera.eye = frame.player.pos+frame.player.att.rotate(crate::camera::RAPTOR_EYE + v3(0.0,-0.053,0.185));
        camera.fov_y = deg(80.0);
        fight.phase = Phase::Free;
        fight.watch(&frame,Help::NONE);
        for size in [(1440,900),(852,393)] {
            with_shown(&frame,&fight,camera,|s| {
                let o = crate::hud::draw(s,size);
                let [_,_,_,bottom] = crate::hud::combiner::aperture(s,o.width).unwrap();
                assert!(crate::hud::combiner::velocity(&o,s).unwrap()[1]>bottom);
                // Both halves of the 50 degree bar must be on the real rays.
                let height = size.1 as f32;
                let y = height*0.5*(1.0+(tan(deg(15.0))/tan(deg(40.0))) as f32);
                for sign in [-1.0,1.0] {
                    let x = 0.5*size.0 as f32 + sign*height*0.044;
                    assert!(o.projected_lines().any(|([a,b,c,d],_,_)|
                        (b-y).abs()<0.1 && (d-y).abs()<0.1 && (a-x)*(c-x)<0.0),"{size:?} x {x} y {y}");
                }
            });
        }
    }

    #[test]
    fn in_the_cockpit_the_vector_can_use_the_empty_space_below_the_ladder() {
        use crate::hud::combiner::{aperture, velocity};
        let (mut frame,mut fight,mut camera) = fight_at(v3(-60.0,0.0,600.0));
        frame.player.kind = guns_core::JetKind::F22;
        frame.player.agl = 2000.0;
        let settings = Settings { fight_cockpit:true, scales:true, ..Default::default() };
        camera.eye = frame.player.pos + crate::camera::RAPTOR_EYE + v3(0.0,-0.026,0.185);
        for (sink,gear,rounds,limited) in [(54.0,0.0,200,false),(54.0,0.5,200,true),(54.0,0.0,40,true),(76.0,0.0,200,true)] {
            frame.player.vel = v3(0.0,-sink,220.0);
            frame.player.surfaces.gear = gear;
            frame.player.ammo = rounds;
            fight.guns.gun.left = rounds;
            fight.watch(&frame,Help::NONE);
            for display in [(1440,900),(852,393)] {
                with_settings(&frame,&fight,camera,&settings,|s| {
                    if display.1 == 393 { s.glass = Some(crate::Glass { tall:393.0, edges:[59.0,0.0,59.0,21.0] }); }
                    let o = crate::hud::draw(s,display);
                    let [_,t,_,b] = aperture(s,o.width).unwrap();
                    let k = navigation::sight_size(&o,s);
                    let (scale,cy) = (display.1 as f32/HEIGHT,(t+b)*0.5);
                    let [x,y] = velocity(&o,s).unwrap();
                    assert!(y>cy+136.0*k);
                    // Below one pixel, the renderer trades width for light.
                    // Check both parts of the stroke and its actual position.
                    let stroke = |w:f32,light:f32,nominal:f32| {
                        let px = nominal*k*scale;
                        (w-px.max(1.0)).abs()<0.01 && (light-0.54*GREEN[3]*px.min(1.0)).abs()<0.001
                    };
                    let wing = o.projected_lines().find(|([a,b,c,d],w,light)| stroke(*w,*light,2.4)
                        && (a/scale-x+24.0*k).abs()<0.01 && (c/scale-x+9.0*k).abs()<0.01 && (b-d).abs()<0.01);
                    let marker = wing.expect("velocity wing").0[1]/scale;
                    assert_eq!((marker-y).abs()>0.01,limited,"{sink} {gear} {rounds} {marker} {y}");
                    assert!(marker+11.0*k < b);
                    if gear>0.0 || rounds<60 { assert!(marker+11.0*k < cy+136.0*k); }
                    let crosses = o.projected_lines().filter(|([a,b,c,d],w,light)| stroke(*w,*light,2.3)
                        && ((a+c)*0.5/scale-x).abs()<0.01 && ((b+d)*0.5/scale-marker).abs()<0.01).count();
                    assert_eq!(crosses,if limited {2} else {0});
                });
            }
        }
    }

    #[test]
    fn the_velocity_marker_can_descend_between_the_air_data_readouts() {
        use crate::hud::combiner::{aperture, through_glass, velocity};
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD * 600.0);
        frame.player.kind = guns_core::JetKind::F22;
        frame.others.clear();
        fight.phase = Phase::Free;
        fight.watch(&frame, Help::NONE);
        for bank in [-55.0, 0.0, 55.0] {
            let att = Quat::from_heading_pitch_bank(0.0, 0.0, deg(bank));
            frame.player.att = att;
            frame.player.vel = att.rotate(v3(0.0,-31.0,220.0));
            camera.att = att;
            camera.eye = frame.player.pos + att.rotate(crate::camera::RAPTOR_EYE + v3(0.0,-0.026,0.185));
            for display in [(1366,768), (852,393)] {
                with_shown(&frame, &fight, camera, |s| {
                    let mut o = Overlay::new(display);
                    let [l,t,r,b] = aperture(s,o.width).unwrap();
                    let k = ((r-l)/420.0).min((b-t)/360.0).min(1.35);
                    let [x,y] = velocity(&o,s).unwrap();
                    assert!(y > b-140.0*k && x > l && x < r);
                    through_glass(&mut o, s, GREEN);
                    let bottom = o.bounds()[3]*HEIGHT/display.1 as f32;
                    assert!(bottom > y+8.0*k && bottom < y+12.0*k, "{bank} {display:?} bottom {bottom}, centre {y}");
                });
            }
        }
    }

    #[test]
    fn the_training_rails_fit_a_projected_wingspan_at_each_range() {
        let (frame, fight, mut camera) = fight_at(V3::FORWARD * 500.0);
        for fov in [50.0, 70.0, 90.0] {
            camera.fov_y = deg(fov);
            for yaw in [-20.0, 0.0, 20.0] {
                camera.att = Quat::from_heading_pitch_bank(deg(yaw), 0.0, 0.0);
                with_shown(&frame, &fight, camera, |s| {
                    let o = Overlay::new((1920,1080));
                    for range in [gun::NEAR, 300.0, 600.0, gun::FAR] {
                        let p = camera.eye + V3::FORWARD * range;
                        let (centre, half) = wings(&o, s, p).unwrap();
                        let depth = range * guns_core::math::cos(deg(yaw));
                        let expected = 540.0 * HALF_SPAN / (depth * tan(camera.fov_y * 0.5));
                        assert!((half as f64 - expected).abs() < 0.001);
                        let left = shows_at(s, o.width, p - camera.att.right()*HALF_SPAN).unwrap();
                        assert!((left[0] + half - centre[0]).abs() < 0.001);
                    }
                });
            }
        }
    }

    /// Keep the training funnel in free flight. Combat uses a single computed sight at either range.
    #[test]
    fn combat_uses_one_pipper_and_free_flight_keeps_the_funnel() {
        let strokes = |offset: Option<V3>| {
            let (mut frame, mut fight, camera) = fight_at(offset.unwrap_or(V3::FORWARD * 500.0));
            if offset.is_none() {
                frame.others.clear();
                fight.phase = Phase::Free;
                fight.watch(&frame, Help::NONE);
            }
            let mut o = Overlay::new((1920, 1080));
            with_shown(&frame, &fight, camera, |s| sight(&mut o, s, GREEN));
            o.mark()
        };
        let no_lock = strokes(None);
        let in_range = strokes(Some(V3::FORWARD * 500.0));
        let beyond_range = strokes(Some(V3::FORWARD * 1_500.0));
        // Training keeps its two rails. On axis the centre dot would hide the aircraft.
        assert!(no_lock >= 30, "funnel without lock: {no_lock}");
        assert_eq!(beyond_range, 16, "eight dashes with the aircraft in the centre");
        assert_eq!(strokes(Some(v3(120.0,0.0,1500.0))), 18, "eight dashes and a dot when clear");
        assert_eq!(in_range, 20, "clear centre on a firing solution");
        assert_eq!(strokes(Some(v3(0.0, 0.0, gun::FAR))), in_range);
        assert_eq!(strokes(Some(v3(0.0, 0.0, gun::FAR + 0.1))), beyond_range);
        let (frame, mut fight, camera) = fight_at(V3::FORWARD * 500.0);
        fight.aim = None;
        let mut o = Overlay::new((1920, 1080));
        with_shown(&frame, &fight, camera, |s| sight(&mut o, s, GREEN));
        assert!(o.is_empty(), "no cross over the aircraft or velocity marker");
        let (mut frame, mut fight, camera) = fight_at(v3(400.0, 0.0, 500.0));
        fight.aim = None;
        with_shown(&frame, &fight, camera, |s| sight(&mut o, s, GREEN));
        assert!(o.is_empty(), "level flight keeps the velocity marker clear even with the target abeam");
        frame.player.vel = v3(0.0, -40.0, 220.0);
        with_shown(&frame, &fight, camera, |s| sight(&mut o, s, GREEN));
        assert_eq!(o.mark(), 4, "only the cross once clear of the flight path");
    }

    #[test]
    fn free_flight_sight_stays_inside_the_physical_glass() {
        use crate::hud::combiner::{aperture, mask};
        let (mut frame, mut fight, mut camera) = fight_at(V3::FORWARD * 500.0);
        frame.player.kind = guns_core::JetKind::F22;
        fight.phase = Phase::Free;
        camera.eye = frame.player.pos + crate::camera::RAPTOR_EYE;
        for yaw in [-9.0, 0.0, 12.0, 120.0] {
            camera.att = Quat::from_heading_pitch_bank(deg(yaw), deg(-3.0), 0.0);
            with_shown(&frame, &fight, camera, |s| {
                let mut o = Overlay::new((1920, 1080));
                sight(&mut o, s, GREEN);
                mask(&mut o, s, 0);
                if yaw > 90.0 {
                    assert!(o.is_empty());
                    return;
                }
                let [l,t,r,b] = aperture(s, o.width).unwrap();
                let [x,y,u,v] = o.bounds();
                assert!(!o.is_empty() && x >= l-0.01 && y >= t-0.01 && u <= r+0.01 && v <= b+0.01);
            });
        }
    }

    #[test]
    fn a_firing_pass_keeps_the_visible_part_of_level_when_the_centre_leaves_the_glass() {
        use crate::hud::combiner::aperture;
        let (mut frame,mut fight,mut camera) = fight_at(V3::FORWARD*600.0);
        frame.player.kind = guns_core::JetKind::F22;
        frame.player.cas = 220.0;
        frame.player.agl = 2000.0;
        let settings = Settings { fight_cockpit:true, scales:true, ..Default::default() };
        let (mut useful,mut missing) = (0,0);
        for bank in (-180..=180).step_by(15) {
            for pitch in (-20..=20).step_by(2) {
                let att = Quat::from_heading_pitch_bank(0.0,deg(pitch as f64),deg(bank as f64));
                camera.att = att;
                camera.eye = frame.player.pos + att.rotate(crate::camera::RAPTOR_EYE + v3(0.0,-0.026,0.185));
                frame.player.att = att;
                frame.player.vel = att.rotate(v3(0.0,-38.0,215.0));
                frame.others[0].pos = camera.eye + att.forward()*600.0;
                frame.others[0].vel = frame.player.vel - att.forward()*20.0;
                fight.watch(&frame,Help::NONE);
                for size in [(1440,900),(852,393)] {
                    with_settings(&frame,&fight,camera,&settings,|s| {
                        if size.1 == 393 { s.glass = Some(crate::Glass { tall:393.0, edges:[59.0,0.0,59.0,21.0] }); }
                        let o = crate::hud::draw(s,size);
                        let (aim,mark) = solution(&o,s).unwrap();
                        assert!(aim.in_range());
                        let [l,t,r,b] = aperture(s,o.width).unwrap();
                        let k = navigation::sight_size(&o,s);
                        let (cx,cy) = ((l+r)*0.5,(t+b)*0.5);
                        let on_glass = |[x,y]: [f32;2]| (x-cx).abs()<101.0*k && y>cy-101.0*k && y<cy+133.0*k;
                        let track = frame.player.vel.heading();
                        let ray = |angle| shows_at(s,o.width,camera.eye+V3::from_heading(track+deg(angle),0.0)*1000.0).unwrap();
                        if on_glass(ray(0.0)) { return; }
                        // Sample independent rays at zero world elevation. Only ask
                        // for level if a substantial clear piece fits on one side.
                        let path = crate::hud::combiner::velocity(&o,s).unwrap();
                        let distance = |[x,y]: [f32;2],[u,v]: [f32;2]| (x-u).hypot(y-v);
                        let enough = [-1.0,1.0].into_iter().any(|side| {
                            let mut start = None;
                            (12..=112).any(|i| {
                                let p = ray(side*f64::from(i)*0.25);
                                if !on_glass(p) || distance(p,mark)<46.0*k || distance(p,path)<34.0*k {
                                    start=None;
                                    return false;
                                }
                                distance(*start.get_or_insert(p),p)>30.0*k
                            })
                        });
                        if !enough { return; }
                        useful+=1;
                        let scale = size.1 as f32/HEIGHT;
                        let f = size.1 as f64*0.5/tan(0.5*camera.fov_y);
                        let level = |x:f32,y:f32| {
                            let ray = v3(x as f64-size.0 as f64*0.5,size.1 as f64*0.5-y as f64,f);
                            att.rotate(ray).y.abs()<0.005
                        };
                        if !o.projected_lines().any(|([x,y,u,v],w,_)| (w-3.2*k*scale).abs()<0.01
                            && (u-x).hypot(v-y)>18.0*k*scale && level(x,y) && level(u,v)) { missing+=1; }
                    });
                }
            }
        }
        println!("{missing} missing horizon segments in {useful} banked firing views");
        assert!(useful>60);
        assert_eq!(missing,0);
    }

    #[test]
    fn a_close_shot_keeps_a_pitch_bar_when_the_horizon_leaves_the_screen() {
        for pitch in [-50.0, 0.0, 50.0] {
            let nose = V3::from_heading(0.0, deg(pitch));
            let (mut frame, mut fight, mut camera) = fight_at(nose * 600.0);
            camera.att = Quat::look(nose, V3::UP);
            frame.player.att = camera.att;
            frame.player.vel = nose * 220.0;
            frame.others[0].vel = nose * 200.0;
            fight.watch(&frame, Help::NONE);
            for size in [(852,393), (1366,768)] {
                with_shown(&frame, &fight, camera, |s| {
                    if size.1 == 393 {
                        s.glass = Some(crate::Glass { tall: 393.0, edges: [59.0,0.0,59.0,21.0] });
                    }
                    let mut flight = Overlay::new(size);
                    assert!(solution(&flight,s).is_some_and(|(a,_)| a.in_range()));
                    crate::hud::combiner::combat(&mut flight, s, GREEN);
                    // The target and the velocity vector coincide. With the
                    // card up only the ladder disappears from this layer.
                    s.card = Some(crate::hud::Card::Controls);
                    let mut data = Overlay::new(size);
                    crate::hud::combiner::combat(&mut data, s, GREEN);
                    assert!(flight.mark() >= data.mark() + 2, "{size:?} pitch {pitch}");
                });
            }
        }
    }

    #[test]
    fn an_in_range_pass_clears_secondary_marks_and_the_phone_card_matches_the_gun() {
        let marks = |far| {
            let (mut frame, fight, camera) = fight_at(V3::FORWARD * far);
            frame.player.cas = 220.0;
            frame.player.agl = 2_000.0;
            let mut o = Overlay::new((1366, 768));
            with_shown(&frame, &fight, camera, |s| {
                crate::hud::combiner::combat(&mut o, s, GREEN);
                s.device = Device::Touch;
                let card = crate::hud::words::card(s);
                assert!(card.contains(&("MIL", "FULL DRY POWER")));
                assert!(card.contains(&("AB", "AFTERBURNER")));
                assert!(card.contains(&("HOLD GUN", "FIRE")));
                assert!(card.contains(&("TAP LOCK", "TRACK / RELEASE")));
                assert!(!card.iter().any(|(key, _)| *key == "SPACE"));
            });
            o.mark()
        };
        let (near, far) = (marks(gun::FAR - 1.0), marks(gun::FAR + 1.0));
        assert!(near > 0 && near < far, "close {near} strokes, outside {far}");
    }

    #[test]
    fn a_crossing_readout_clears_both_the_aircraft_and_its_moving_sight() {
        use crate::hud::combiner::combat;
        for (size,phone,side,k) in [((1920,1080),None,556.0,1.0),
            ((852,393),Some(crate::Glass { tall: 393.0, edges: [59.0,0.0,59.0,21.0] }),526.0,1.42)] {
            let radius = marks(phone.as_ref());
            for direction in [-1.0,1.0] {
                for scales in [false,true] {
                    let settings = Settings { scales, ..Default::default() };
                    for i in -10..=10 {
                        for offset in [-150.0,0.0,150.0] {
                            // Project a contact crossing the usual index, placing the circle
                            // independently where the number would go on a single crossing.
                            let at = |step: f32| {
                                let y = 0.46*HEIGHT+step*k;
                                let metre = 700.0*2.0*tan(deg(35.0))/f64::from(HEIGHT);
                                v3(direction*side*metre,f64::from(0.5*HEIGHT-y)*metre,700.0)
                            };
                            let shift = i as f32*14.0;
                            let (mut frame, mut fight, camera) = fight_at(at(shift));
                            frame.player.cas = 230.0;
                            fight.aim.as_mut().unwrap().mark = Some(camera.eye+at(shift+offset));
                            for height in [1600.0, 110.0] {
                                frame.player.agl = height;
                                with_settings(&frame,&fight,camera,&settings,|s| {
                                    s.glass = phone;
                                    let mut o = Overlay::new(size);
                                    let (_,sight) = solution(&o,s).expect("in the field of view");
                                    let target = shows_at(s,o.width,frame.others[0].pos).unwrap();
                                    combat(&mut o,s,GREEN);
                                    let [l,_,r,_] = o.text_bounds();
                                    assert!(l<0.35*size.0 as f32 && r>0.65*size.0 as f32,"both air data columns");
                                    let before = o.mark();
                                    o.clear_disc_since(0,target,34.0*radius,0.0,1);
                                    assert_eq!(o.mark(),before,"covered target {size:?} {direction} {scales} {shift} {offset}");
                                    o.clear_disc_since(0,sight,20.0*radius,0.0,1);
                                    assert_eq!(o.mark(),before,"covered sight {size:?} {direction} {scales} {shift} {offset}");
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn combat_readouts_fit_the_screen_and_keep_only_air_data_looking_aft() {
        use crate::hud::combiner::{combat, mask};
        let (mut frame, fight, mut camera) = fight_at(V3::FORWARD * 500.0);
        frame.player.cas = 255.0;
        frame.player.power = 1.7;
        frame.player.throttle = 2.0;
        camera.eye = frame.player.pos + crate::camera::RAPTOR_EYE + v3(0.0,-0.026,0.185);
        for display in [(1920,1080),(844,390),(390,844)] {
            for fov in [50.0,70.0,90.0] {
                camera.fov_y = deg(fov);
                for yaw in [-9.0,0.0,12.0,120.0] {
                    camera.att = Quat::from_heading_pitch_bank(deg(yaw),deg(-3.0),0.0);
                    with_shown(&frame,&fight,camera,|s| {
                        let mut o = Overlay::new(display);
                        sight(&mut o,s,GREEN);
                        mask(&mut o,s,0);
                        combat(&mut o,s,GREEN);
                        let [left,top,right,bottom] = o.text_bounds();
                        assert!(left>=0.0 && top>=0.0 && right<=display.0 as f32 && bottom<=display.1 as f32,
                                "{display:?} {fov} {yaw}: clipped lettering {:?}",o.text_bounds());
                        if yaw > 90.0 {
                            let width = display.0 as f32;
                            assert!(left < width*0.4 && right > width*0.6 && top > 0.0);
                            assert!(o.bounds()[3] < display.1 as f32*0.5, "no forward ladder looking aft");
                        }
                        assert!(!o.is_empty());
                        let scale = display.1 as f32/HEIGHT;
                        let [l,t,r,b] = [0.0,0.0,o.width*scale,HEIGHT*scale];
                        let [x,y,u,v] = o.bounds();
                        assert!(x>=l-0.01 && y>=t-0.01 && u<=r+0.01 && v<=b+0.01,
                                "{display:?} {fov} {yaw}: {:?} outside {:?}",o.bounds(),[l,t,r,b]);
                    });
                }
            }
        }
    }
}
