//! Minimal overlay for the attack helicopter raid.
//!
//! What stays on the picture: small red marks showing how many machines are left, and nothing else.
//! Plus world-projected sight/reticle, thin red targeting lights, front-seat AI spotter edge mark,
//! temporary plain radio sentences, one-time control hints, and one-press retry after gliding down.
//!
//! IMPORTANT: Never draw a `sheet::card` inside `o.project_since(...)` — projected dark cards
//! become solid green bars on the combiner glass!

use super::{Raid, foes::Kind};
use crate::sheet;
use guns_core::{Device, JetFrame, V3};
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const RED: Ink = [0.96, 0.16, 0.10, 0.96];
const RED_DIM: Ink = [0.85, 0.22, 0.16, 0.35];
const BEAM_RED: Ink = [1.0, 0.12, 0.08, 0.88];
const GREEN: Ink = [0.24, 1.0, 0.44, 0.94];
const AMBER: Ink = [1.0, 0.60, 0.12, 0.96];
const WHITE: Ink = [0.96, 0.98, 1.0, 0.95];

/// Draw the raid overlay inside a single pane `[left, top, width, height]` in overlay units.
#[allow(clippy::too_many_arguments)]
pub fn draw_in(
    o: &mut Overlay,
    raid: &Raid,
    jet: &JetFrame,
    camera: &Camera,
    pane: [f32; 4],
    device: Device,
    inside: bool,
    is_gunner_pane: bool,
    is_two_player: bool,
) {
    let [left, top, w, h] = pane;
    let aspect = (w / h.max(1.0)) as f64;
    let cx = left + w * 0.5;
    let cy = top + h * 0.5;
    let project = |p: V3| -> Option<[f32; 2]> {
        let (u, v) = camera.project(aspect, p)?;
        Some([cx + w * 0.5 * u as f32, cy - h * 0.5 * v as f32])
    };
    let in_pane = |p: [f32; 2]| p[0] > left + 12.0 && p[0] < left + w - 12.0 && p[1] > top + 12.0 && p[1] < top + h - 12.0;

    // In cockpit view, keep thin red targeting beams and tracers clipped to the glass window
    // (ending cleanly at the glare shield, side canopy posts, and above the front helmet in the rear seat).
    let beam_clip = if inside && !is_gunner_pane {
        [left + w * 0.14, top + h * 0.04, w * 0.72, h * 0.40]
    } else if inside {
        [left + w * 0.11, top + h * 0.04, w * 0.78, h * 0.58]
    } else {
        [left, top, w, h]
    };
    let near = if inside { 0.45 } else { 1.5 };

    // 1. World-space thin red targeting lights from machines locking on (never drawing past the glass).
    for beam in &raid.foes.beams {
        // In zoomed nose optics, draw a crisp laser ray out from the enemy's muzzle toward the helicopter
        // instead of extending back to `helo.pos` behind/above the zoomed lens (which projects vertically).
        let to_end = if !inside && is_gunner_pane {
            let span = (beam.to - beam.from).length();
            let dir = (beam.to - beam.from).unit_or(V3::FORWARD);
            beam.from + dir * (span * 0.35).clamp(18.0, 48.0)
        } else {
            beam.to
        };
        if let Some((a, b)) = clip_segment(camera, aspect, beam.from, to_end, [left, top, w, h], beam_clip, near) {
            // A hair while it looks, a bright line in the moment before it shoots: with six of them about, the one that
            // matters must stand out.
            let alpha = 0.16 + 0.76 * beam.warns;
            let width = 1.3 + 1.9 * beam.warns;
            // Bright at the machine, gone before it reaches us: the eye goes to where it comes from.
            const PARTS: u8 = 5;
            for part in 0..PARTS {
                let at = |k: u8| {
                    let s = f32::from(k) / f32::from(PARTS) * 0.86;
                    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]
                };
                let stays = 1.0 - f32::from(part) / f32::from(PARTS);
                o.line(at(part), at(part + 1), width * 2.4, [BEAM_RED[0], BEAM_RED[1], BEAM_RED[2], alpha * 0.26 * beam.warns * stays]);
                o.line(at(part), at(part + 1), width, [1.0, 0.24, 0.16, alpha * stays]);
            }
            if in_pane(a)
                && a[0] >= beam_clip[0]
                && a[0] <= beam_clip[0] + beam_clip[2]
                && a[1] >= beam_clip[1]
                && a[1] <= beam_clip[1] + beam_clip[3]
            {
                o.ring(a, 5.0 + 3.5 * beam.warns, 1.6 + 1.2 * beam.warns, [1.0, 0.25, 0.12, alpha.max(0.55)]);
            }
        }
    }

    // 1b. Bright short gun tracers & slow visible incoming enemy bolts so both read crisply against bright snow.
    for s in &raid.arms.shells {
        if s.age < 0.015 { continue; }
        let tail = s.pos - s.vel * s.age.min(0.020);
        if let Some((a, b)) = clip_segment(camera, aspect, tail, s.pos, [left, top, w, h], beam_clip, near) {
            o.line(a, b, 5.2, [1.0, 0.58, 0.12, 0.42]);
            o.line(a, b, 2.4, [1.0, 0.94, 0.65, 0.96]);
        }
    }
    for s in &raid.foes.shots {
        if s.age < 0.02 { continue; }
        let tail = s.pos - s.vel * s.age.min(0.055);
        if let Some((a, b)) = clip_segment(camera, aspect, tail, s.pos, [left, top, w, h], beam_clip, near) {
            o.line(a, b, 7.5, [1.0, 0.14, 0.08, 0.45]);
            o.line(a, b, 3.2, [1.0, 0.72, 0.32, 0.98]);
        }
    }

    // 2. Soft feathered edge darkening on the side the hit came from, gone in 0.4 s (no hard-edged bars).
    if raid.hit_flash > 0.01 {
        let strength = raid.hit_flash * raid.hit_flash;
        let (wl, wr, wt, wb) = if let Some(dir) = raid.hit_from {
            let loc = camera.att.unrotate(dir).unit_or(V3::FORWARD);
            let lx = loc.x as f32;
            let ly = loc.y as f32;
            let behind = (-loc.z as f32).max(0.0);
            (
                (-lx).max(0.0) + behind * 0.35,
                lx.max(0.0) + behind * 0.35,
                ly.max(0.0) * 0.75,
                (-ly).max(0.0) + behind * 0.65,
            )
        } else {
            (0.45, 0.45, 0.25, 0.55)
        };
        const STEPS: usize = 7;
        for i in 0..STEPS {
            let t = i as f32 / STEPS as f32;
            let falloff = (1.0 - t) * (1.0 - t);
            let base_a = strength * 0.14 * falloff;
            let col = [0.22, 0.03, 0.02, base_a];
            let dx = w * 0.14 * (t + 1.0 / STEPS as f32);
            let dy = h * 0.14 * (t + 1.0 / STEPS as f32);
            if wl > 0.08 {
                o.panel([left, top], [dx, h], 0.0, [col[0], col[1], col[2], col[3] * wl.min(1.0)]);
            }
            if wr > 0.08 {
                o.panel([left + w - dx, top], [dx, h], 0.0, [col[0], col[1], col[2], col[3] * wr.min(1.0)]);
            }
            if wt > 0.08 {
                o.panel([left, top], [w, dy], 0.0, [col[0], col[1], col[2], col[3] * wt.min(1.0)]);
            }
            if wb > 0.08 {
                o.panel([left, top + h - dy], [w, dy], 0.0, [col[0], col[1], col[2], col[3] * wb.min(1.0)]);
            }
        }
    }

    // 3. Sight symbols: chin turret reticle, Easy target bracket, rocket boresight, heat arc.
    // Hide weapons reticles once quiet/home, solo-finished, or gliding down with engines stopped.
    let weapons_up = !raid.gliding && !raid.downed && raid.solo_done.is_none() && raid.stage != super::Stage::Home;
    let sight_ink = if inside || is_gunner_pane { GREEN } else { WHITE };
    let gun_dir = raid.arms.gun_dir(jet.att);
    let aim_world = raid.arms.muzzle_pos(jet.pos, jet.att) + gun_dir * 450.0;
    if weapons_up
        && (!is_two_player || is_gunner_pane)
        && let Some(p) = project(aim_world)
        && in_pane(p)
    {
        let heat = (raid.arms.heat as f32).clamp(0.0, 1.0);
        let r = if raid.intent.zoom { 18.0 } else { 13.0 };
        let ink = if raid.arms.is_hot() { AMBER } else { sight_ink };
        for s in [-1.0, 1.0] {
            o.line([p[0] + s * r, p[1]], [p[0] + s * (r + 10.0), p[1]], 2.2, ink);
            o.line([p[0], p[1] + s * r], [p[0], p[1] + s * (r + 10.0)], 2.2, ink);
        }
        // Small heat-blooming ring at the sight (opens cleanly as barrel heats up).
        let bloom_r = 4.5 + heat * 11.5;
        let bloom_ink = if raid.arms.is_hot() { RED } else if heat > 0.55 { AMBER } else { ink };
        o.ring(p, bloom_r, 1.8, [bloom_ink[0], bloom_ink[1], bloom_ink[2], 0.72]);

        // Hit confirmation mark: short crisp white diagonal ticks right at the sight.
        if raid.hit_mark > 0.02 {
            let a = raid.hit_mark;
            let hit_col = [1.0, 1.0, 1.0, a * 0.96];
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                o.line([p[0] + sx * 5.0, p[1] + sy * 5.0], [p[0] + sx * 12.0, p[1] + sy * 12.0], 2.4, hit_col);
            }
        }
        // Destroy confirmation mark: distinct bold crimson-white outer cross at the sight.
        if raid.kill_mark > 0.02 {
            let a = raid.kill_mark;
            let grow = (1.0 - a) * 6.0;
            let kill_red = [1.0, 0.22, 0.14, a * 0.96];
            let kill_core = [1.0, 0.96, 0.92, a * 0.92];
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                o.line([p[0] + sx * (8.0 + grow), p[1] + sy * (8.0 + grow)], [p[0] + sx * (21.0 + grow), p[1] + sy * (21.0 + grow)], 4.0, kill_red);
                o.line([p[0] + sx * (9.0 + grow), p[1] + sy * (9.0 + grow)], [p[0] + sx * (19.0 + grow), p[1] + sy * (19.0 + grow)], 1.8, kill_core);
            }
        }

        // Subtle heat bar underneath reticle only when warming up.
        if heat > 0.45 {
            let hw = 24.0;
            let bar_y = p[1] + r + 16.0;
            o.line([p[0] - hw, bar_y], [p[0] + hw, bar_y], 2.0, [0.4, 0.5, 0.5, 0.45]);
            o.line([p[0] - hw, bar_y], [p[0] - hw + 2.0 * hw * heat, bar_y], 4.0, if raid.arms.is_hot() { RED } else { AMBER });
        }
    }

    // Moving-target lead ring: shows where to shoot so gun or rockets meet a moving foe; opens when the gun heats up.
    if weapons_up
        && (!is_two_player || is_gunner_pane)
        && let Some(lead) = raid.lead_spot
        && let Some(lp) = project(lead)
        && in_pane(lp)
    {
        let heat = (raid.arms.heat as f32).clamp(0.0, 1.0);
        let lr = 8.0 + heat * 11.0;
        let l_ink = if raid.arms.is_hot() { RED } else if heat > 0.55 { AMBER } else { [0.96, 0.98, 1.0, 0.88] };
        o.ring(lp, lr, 2.0, l_ink);
        o.ring(lp, 1.8, 1.8, l_ink);
    }

    // Easy target lock bracket (only when weapons are live, Easy is on, and locked onto a machine or crane knee).
    if weapons_up
        && raid.easy
        && (!is_two_player || is_gunner_pane)
        && let Some(tid) = raid.arms.locked
        && let Some(t) = raid.foes.targets().into_iter().find(|t| t.id == tid)
        && let Some(p) = project(t.pos)
        && in_pane(p)
    {
        let s = 18.0;
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                o.line([p[0] + sx * s, p[1] + sy * s], [p[0] + sx * (s - 7.0), p[1] + sy * s], 2.4, AMBER);
                o.line([p[0] + sx * s, p[1] + sy * s], [p[0] + sx * s, p[1] + sy * (s - 7.0)], 2.4, AMBER);
            }
        }
    }

    // Rocket boresight mark for the pilot (1P or P1 in 2P).
    if weapons_up
        && (!is_two_player || !is_gunner_pane)
        && raid.arms.rockets_left > 0
        && let Some(p) = project(jet.pos + jet.att.forward() * 500.0)
        && in_pane(p)
    {
        for s in [-1.0, 1.0] {
            o.line([p[0] + s * 22.0, p[1] - 5.0], [p[0] + s * 22.0, p[1] + 5.0], 2.0, sight_ink);
        }
    }

    // 4. Front-seat AI spotter edge mark (1P only: small red directional mark at screen edge).
    if !is_two_player
        && let Some(spot) = raid.spotted
    {
        let local = camera.att.unrotate(spot - camera.eye);
        let on_screen = project(spot).is_some_and(in_pane);
        if !on_screen && local.length_sq() > 1.0 {
            let angle = guns_core::math::atan2(local.x, -local.y);
            let (sx, sy) = guns_core::math::sin_cos(angle);
            let (dx, dy) = (sx as f32, sy as f32);
            let margin = 52.0;
            let rx = (w * 0.5 - margin).max(20.0);
            let ry = (h * 0.5 - margin).max(20.0);
            let scale = (rx / dx.abs().max(1e-3)).min(ry / dy.abs().max(1e-3));
            let tip = [cx + dx * scale, cy + dy * scale];
            let px = -dy;
            let py = dx;
            let base = [tip[0] - dx * 16.0, tip[1] - dy * 16.0];
            o.line(tip, [base[0] + px * 9.0, base[1] + py * 9.0], 3.5, RED);
            o.line(tip, [base[0] - px * 9.0, base[1] - py * 9.0], 3.5, RED);
        }
    }

    // 5. Small red marks for how many machines are left (and nothing else permanently written!).
    let alive = raid.foes.alive_count();
    let total = raid.stage_total.max(alive);
    if total > 0 && !raid.downed {
        let step = 18.0;
        let span = (total.saturating_sub(1)) as f32 * step;
        let start_x = cx - span * 0.5;
        let y = top + 54.0;
        for i in 0..total {
            let p = [start_x + i as f32 * step, y];
            if i < alive {
                o.panel([p[0] - 5.0, p[1] - 5.0], [10.0, 10.0], 2.0, RED);
            } else {
                o.ring(p, 4.5, 1.6, RED_DIM);
            }
        }
        // If the walking crane is alive, show its 4 knees as four tiny amber marks beneath.
        if let Some(crane) = raid.foes.list.iter().find(|f| f.alive && f.kind == Kind::Crane) {
            let ky = y + 18.0;
            for (k, &hp) in crane.knees.iter().enumerate() {
                let kp = [cx + (k as f32 - 1.5) * 16.0, ky];
                if hp > 0 {
                    o.panel([kp[0] - 4.0, kp[1] - 4.0], [8.0, 8.0], 2.0, AMBER);
                } else {
                    o.ring(kp, 3.5, 1.5, RED_DIM);
                }
            }
        }
    }

    // 6. Temporary cards (drawn outside any combiner projection!): radio, one-time lesson, retry.
    if is_gunner_pane {
        return;
    }

    // One-time control lesson when needed, never overlapping anything.
    if let Some((lesson, age)) = raid.hands.shown
        && !raid.downed
    {
        let (cap, word) = lesson.line(device);
        let k = (w / 1_400.0).clamp(0.75, 1.0);
        let cap_w = sheet::cap_width(cap, k);
        let text_w = Overlay::text_width(word, 24.0 * k);
        let bw = cap_w + text_w + 46.0 * k;
        let bh = 52.0 * k;
        let bx = cx - bw * 0.5;
        let by = top + h - 148.0 * k;
        let area = [bx - 4.0, by - 4.0, bx + bw + 4.0, by + bh + 4.0];
        if o.is_clear(area) {
            let mark = o.mark();
            o.keep(area);
            sheet::card(o, [bx, by], [bw, bh]);
            sheet::cap(o, [bx + 14.0 * k, by + 6.0 * k], k, cap, false);
            o.text(word, [bx + 26.0 * k + cap_w, sheet::middle([bx, by, bx + bw, by + bh], 24.0 * k)], Align::Left, 24.0 * k, sheet::WHITE);
            o.fade_since(mark, (age / 0.25).min(1.0) as f32);
        }
    }

    // Short plain radio sentence (fades cleanly after 5 s).
    if let Some(line) = raid.radio {
        let k = (w / 1_400.0).clamp(0.75, 1.0);
        let size = (24.0 * k).min((w - 140.0) / Overlay::text_width(line.text, 1.0).max(1.0));
        let tw = Overlay::text_width(line.text, size);
        let bw = tw + 36.0 * k;
        let bh = size + 24.0 * k;
        let bx = cx - bw * 0.5;
        let by = top + h - 82.0 * k;
        let area = [bx - 4.0, by - 4.0, bx + bw + 4.0, by + bh + 4.0];
        if o.is_clear(area) {
            let fade = if line.age > 4.2 { ((5.0 - line.age) / 0.8).clamp(0.0, 1.0) } else { (line.age / 0.18).clamp(0.25, 1.0) };
            let mark = o.mark();
            o.keep(area);
            sheet::card(o, [bx, by], [bw, bh]);
            o.text(line.text, [cx, sheet::middle([bx, by, bx + bw, by + bh], size)], Align::Middle, size, sheet::WHITE);
            o.fade_since(mark, fade as f32);
        }
    }

    // Subtle 5-second shore supply truck mend/refill bar while parked beside a truck.
    if raid.repair_progress > 0.05 && !raid.downed {
        let share = (raid.repair_progress / super::RESUPPLY_SECS).clamp(0.0, 1.0) as f32;
        let bw = 180.0;
        let by = top + h - 190.0;
        o.panel([cx - bw * 0.5, by], [bw, 10.0], 4.0, [0.08, 0.12, 0.10, 0.72]);
        o.panel([cx - bw * 0.5 + 2.0, by + 2.0], [(bw - 4.0) * share, 6.0], 3.0, GREEN);
    }

    // Downed & rolled out, or solo map-part finished: one press restarts immediately.
    if let Some(secs) = raid.solo_done {
        let cap = match device {
            Device::Remote => "CLICK",
            Device::Keyboard => "ENTER",
            Device::Touch => "TAP",
            _ => "A",
        };
        let label = match raid.solo_best {
            Some(best) => format!("{secs:.1} S   BEST {best:.1} S"),
            None => format!("{secs:.1} S"),
        };
        let tw = Overlay::text_width(&label, 34.0);
        let bw = (tw + 48.0).min(w - 80.0);
        let bh = 62.0;
        let bx = cx - bw * 0.5;
        let by = top + h * 0.44;
        sheet::card(o, [bx, by], [bw, bh]);
        o.text(&label, [cx, sheet::middle([bx, by, bx + bw, by + bh], 34.0)], Align::Middle, 34.0, sheet::GOLD);
        sheet::keys(o, cx, top + h * 0.56, (w - 80.0).max(200.0), 1.0, &[(cap, "AGAIN")]);
    } else if raid.downed {
        let cap = match device {
            Device::Remote => "CLICK",
            Device::Keyboard => "ENTER",
            Device::Touch => "TAP",
            _ => "A",
        };
        sheet::keys(o, cx, top + h * 0.56, (w - 80.0).max(200.0), 1.0, &[(cap, "AGAIN")]);
    }
}

/// Project a world segment `a -> b`, clipping against the camera near plane and the 2D pane box.
fn clip_segment(
    camera: &Camera,
    aspect: f64,
    a: V3,
    b: V3,
    [left, top, w, h]: [f32; 4],
    [cl, ct, cw, ch]: [f32; 4],
    near: f64,
) -> Option<([f32; 2], [f32; 2])> {
    let la = camera.att.unrotate(a - camera.eye);
    let lb = camera.att.unrotate(b - camera.eye);
    if la.z < near && lb.z < near {
        return None;
    }
    let pa = if la.z < near {
        let t = (near - la.z) / (lb.z - la.z).max(1e-6);
        a + (b - a) * t
    } else {
        a
    };
    let pb = if lb.z < near {
        let t = (near - lb.z) / (la.z - lb.z).max(1e-6);
        b + (a - b) * t
    } else {
        b
    };
    let (ua, va) = camera.project(aspect, pa)?;
    let (ub, vb) = camera.project(aspect, pb)?;
    let map = |u: f64, v: f64| [left + w * 0.5 * (1.0 + u as f32), top + h * 0.5 * (1.0 - v as f32)];
    clip_2d(map(ua, va), map(ub, vb), cl, ct, cl + cw, ct + ch)
}

/// Liang-Barsky 2D segment clip against `[x0, y0]..[x1, y1]`.
fn clip_2d(a: [f32; 2], b: [f32; 2], x0: f32, y0: f32, x1: f32, y1: f32) -> Option<([f32; 2], [f32; 2])> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, a[0] - x0), (dx, x1 - a[0]), (-dy, a[1] - y0), (dy, y1 - a[1])] {
        if p.abs() < 1e-6 {
            if q < 0.0 { return None; }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 { return None; }
                t0 = t0.max(t);
            } else {
                if t < t0 { return None; }
                t1 = t1.min(t);
            }
        }
    }
    Some(([a[0] + dx * t0, a[1] + dy * t0], [a[0] + dx * t1, a[1] + dy * t1]))
}

/// Single-pane wrapper for 1P mode.
pub fn draw(o: &mut Overlay, raid: &Raid, jet: &JetFrame, camera: &Camera, device: Device, inside: bool) {
    draw_in(o, raid, jet, camera, [0.0, 0.0, o.width, HEIGHT], device, inside, false, false);
}
