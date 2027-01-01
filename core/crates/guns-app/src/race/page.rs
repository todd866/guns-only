//! Air race overlay: lap timer, penalties, gate progress, markers on the next two gates, an off-screen directional
//! arrow whenever the next gate is out of sight, speed and height, and the end card with AGAIN lit. Supports both
//! single-screen solo racing and 2 to 4 split-screen panes.

use super::course::GateKind;
use super::rules::{MAX_HITS, NoticeKind, Phase, Reason};
use super::{AirRace, Racer, off_screen_dir};
use crate::glass::Glass;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::land::Land;
use crate::scene::page::faded;
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, V3};
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Overlay};
use guns_render::panes::Rect;

pub struct View<'a> {
    pub camera: &'a Camera,
    pub land: &'a dyn Land,
    pub glass: Option<Glass>,
}

/// Format elapsed seconds as `M:SS.cc` (or `SS.cc` under a minute).
pub fn fmt_time(seconds: f64) -> String {
    let s = seconds.max(0.0);
    let mins = (s / 60.0).floor() as u32;
    let rem = s - f64::from(mins) * 60.0;
    if mins > 0 {
        format!("{mins}:{rem:05.2}")
    } else {
        format!("{rem:05.2}")
    }
}

/// Single-pane solo draw entry point.
pub fn draw(o: &mut Overlay, race: &AirRace, v: &View) {
    let wide = o.width;
    draw_pane(o, race, 0, [0.0, 0.0, wide, HEIGHT], v.camera, v.land, v.glass, 1.0, false);
}

/// Multi-pane (2-4 player) draw entry point: each pane draws its own HUD, gate markers and off-screen arrow.
pub fn draw_panes(o: &mut Overlay, race: &AirRace, rects: &[Rect], cameras: &[Camera], land: &dyn Land, display: (u32, u32)) {
    let scale_x = o.width / display.0.max(1) as f32;
    let scale_y = HEIGHT / display.1.max(1) as f32;
    let many = rects.len();
    let k = if many >= 3 { 0.62 } else if many == 2 { 0.74 } else { 1.0 };
    for ((pane, &[px, py, pw, ph]), cam) in race.panes().into_iter().zip(rects).zip(cameras) {
        let box_rect = [px as f32 * scale_x, py as f32 * scale_y, (px + pw) as f32 * scale_x, (py + ph) as f32 * scale_y];
        draw_pane(o, race, pane, box_rect, cam, land, None, k, many > 1);
    }
    if many > 1 {
        let seam = [0.05, 0.06, 0.08, 0.92];
        for &[px, py, pw, ph] in rects {
            let [l, t, r, b] = [px as f32 * scale_x, py as f32 * scale_y, (px + pw) as f32 * scale_x, (py + ph) as f32 * scale_y];
            if l > 1.0 {
                o.line([l, t], [l, b], 3.0, seam);
            }
            if t > 1.0 {
                o.line([l, t], [r, t], 3.0, seam);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pane(
    o: &mut Overlay,
    race: &AirRace,
    pane: usize,
    rect: [f32; 4],
    camera: &Camera,
    land: &dyn Land,
    glass: Option<Glass>,
    k: f32,
    split: bool,
) {
    let Some(racer) = race.racers.get(pane) else { return };
    let [left, top, right, bottom] = rect;
    let w = right - left;
    let h = bottom - top;
    let mid_x = 0.5 * (left + right);
    let aspect = f64::from(w / h.max(1.0));
    let safe_x = if split { 20.0 } else { SAFE.min(0.06 * w) };
    let safe_y = if split { 16.0 } else { 36.0 };
    let from = o.mark();

    if let Some(g) = glass.filter(|_| !split) {
        let u = HEIGHT / g.tall.max(1.0);
        o.text("MENU", [(g.edges[0] + 20.0) * u, (g.edges[1] + 34.0) * u], Align::Left, 14.0 * u, WHITE);
    }

    // 1. World-space gate markers (next two gates) & off-screen directional arrow.
    if !racer.state.phase.is_over() {
        draw_gate_guides(o, race, racer, rect, camera, aspect, land, k);
    }

    // 2. Top bar: clock, penalties, gate counter, best time (or player badge in split-screen).
    let bar_w = (440.0 * k).min(w - 2.0 * safe_x);
    let bar_h = 84.0 * k;
    let compact = !split && bar_w+2.*(safe_x+190.*k) > w;
    let bar_y = top + if compact { glass.map_or(92.*k, |g| g.clear(w)[1]+42.*g.unit()) } else { safe_y };
    crate::sheet::card(o, [mid_x-0.5*bar_w,bar_y], [bar_w,bar_h]);

    let time_text = if racer.state.phase == Phase::LeadIn {
        "READY".to_string()
    } else {
        fmt_time(racer.state.total())
    };
    let time_text = if compact {
        format!("{time_text}    HITS {} / {MAX_HITS}",racer.state.hits)
    } else { time_text };
    let size = crate::back::page::fit(&time_text,38.*k,bar_w-24.);
    o.text(&time_text,[mid_x,bar_y+42.*k],Align::Middle,size,if racer.state.penalty > 0. { AMBER } else { WHITE });

    // Gate counter and next-gate instruction below clock.
    let total_gates = race.course.gates.len();
    let gate_idx = racer.state.next_gate.min(total_gates.saturating_sub(1));
    let gate = &race.course.gates[gate_idx];
    let cue_word = match gate.kind {
        GateKind::Start => "START",
        GateKind::Level => "LEVEL",
        GateKind::TurnLeft => "ROUND LEFT",
        GateKind::TurnRight => "ROUND RIGHT",
        GateKind::Finish => "FINISH",
    };
    let sub = if racer.state.penalty > 0.0 {
        format!("GATE {}/{}  {}  +{:.0}S", (racer.state.next_gate + 1).min(total_gates), total_gates, cue_word, racer.state.penalty)
    } else {
        format!("GATE {}/{}  {}", (racer.state.next_gate + 1).min(total_gates), total_gates, cue_word)
    };
    o.text(&sub, [mid_x, bar_y + 72.0 * k], Align::Middle, 19.0 * k, if racer.state.penalty > 0.0 { AMBER } else { GREEN });

    // Top-left: Player badge in split-screen.
    if split {
        let c = crate::crew::page::COLOURS[racer.seat % 4];
        let badge = format!("P{}", racer.seat + 1);
        o.panel([left + safe_x, bar_y], [64.0 * k, 42.0 * k], 8.0 * k, faded(CARD, 0.78));
        o.text(&badge, [left + safe_x + 32.0 * k, bar_y + 30.0 * k], Align::Middle, 24.0 * k, c);
    }

    // Top-right: Pylon hit counter (and Best lap neatly below it in solo mode so top-left stays clear for controls).
    let hits_w = 184.0 * k;
    let hits_h = 66.0 * k;
    let hits_x = right - safe_x - hits_w;
    if !compact {
        crate::sheet::card(o,[hits_x,bar_y],[hits_w,hits_h]);
        o.text("HITS", [hits_x + 16.0 * k, bar_y + 22.0 * k], Align::Left, 15.0 * k, QUIET);
        let hit_text = format!("{} / {}", racer.state.hits, MAX_HITS);
        o.text(&hit_text, [hits_x + 16.0 * k, bar_y + 52.0 * k], Align::Left, 24.0 * k, if racer.state.hits > 0 { AMBER } else { WHITE });

        if !split && let Some(best) = race.best {
            let best_y = bar_y + hits_h + 10.0 * k;
            crate::sheet::card(o,[hits_x,best_y],[hits_w,hits_h]);
            o.text("BEST", [hits_x + 16.0 * k, best_y + 22.0 * k], Align::Left, 15.0 * k, QUIET);
            o.text(&fmt_time(best), [hits_x + 16.0 * k, best_y + 52.0 * k], Align::Left, 23.0 * k, WHITE);
        }
    }

    // 3. Center notice flash (clean, penalty, pull-up).
    if racer.pull_up.active {
        o.text("PULL UP", [mid_x, bar_y + bar_h + 52.0 * k], Align::Middle, 34.0 * k, AMBER);
    } else if let Some(n) = racer.state.notice && !racer.state.phase.is_over() {
        let fade = (1.0 - (n.age as f32 / 2.4).powi(3)).clamp(0.0, 1.0);
        let (label, ink) = match n.kind {
            NoticeKind::Clean => ("CLEAN", GREEN),
            NoticeKind::Banked => ("BANKED  +2S", AMBER),
            NoticeKind::TooHigh => ("TOO HIGH  +2S", AMBER),
            NoticeKind::TooLow => ("TOO LOW  +2S", AMBER),
            NoticeKind::OverG => ("OVER 10G  +2S", AMBER),
            NoticeKind::Missed => ("MISSED GATE  +5S", AMBER),
            NoticeKind::PylonHit => ("PYLON HIT  +3S", AMBER),
            _ => ("", WHITE),
        };
        if !label.is_empty() {
            o.text(label, [mid_x, bar_y + bar_h + 44.0 * k], Align::Middle, 30.0 * k, faded(ink, fade));
        }
        if let Some(d) = n.delta {
            let sign = if d <= 0.0 { "-" } else { "+" };
            let delta_text = format!("{sign}{:.2}S", d.abs());
            o.text(&delta_text, [mid_x, bar_y + bar_h + 76.0 * k], Align::Middle, 24.0 * k, faded(if d <= 0.0 { GREEN } else { AMBER }, fade));
        }
    }

    // 4. Bottom flight strip: knots, height over water, G load and bank angle inside a clean translucent pill.
    if !racer.state.phase.is_over() {
        let pill_w = (460.0 * k).min(w - 2.0 * safe_x);
        let pill_h = 58.0 * k;
        let pill_y = bottom - safe_y - pill_h;
        o.panel([mid_x - 0.5 * pill_w, pill_y], [pill_w, pill_h], 10.0 * k, faded(CARD, 0.62));
        let foot_y = pill_y + 30.0 * k;
        let kt = format!("{:.0}", to_kt(racer.cub.tas()));
        let agl = format!("{:.0}", racer.agl(land));
        let g_val = format!("{:.1}", racer.cub.g);
        let g_ink = if racer.cub.g.abs() > 9.5 { AMBER } else { WHITE };
        let (_, _, bank) = racer.cub.att.heading_pitch_bank();
        let bank_deg = format!("{:.0}", to_deg(bank).abs());
        for (dx, val, unit, ink) in [(-165.0, kt, "KT", WHITE), (-55.0, agl, "M", WHITE), (55.0, g_val, "G", g_ink), (165.0, bank_deg, "BANK", WHITE)] {
            o.text(&val, [mid_x + dx * k, foot_y], Align::Middle, 25.0 * k, ink);
            o.text(unit, [mid_x + dx * k, foot_y + 20.0 * k], Align::Middle, 13.0 * k, QUIET);
        }
    }

    // 5. End / Disqualified card with AGAIN lit!
    if racer.state.phase.is_over() {
        draw_end_card(o, race, racer, rect, land, k, split);
    }

    o.shade_since(from, EDGE);
}

#[allow(clippy::too_many_arguments)]
fn draw_gate_guides(
    o: &mut Overlay,
    race: &AirRace,
    racer: &Racer,
    rect: [f32; 4],
    camera: &Camera,
    aspect: f64,
    land: &dyn Land,
    k: f32,
) {
    let [left, top, right, bottom] = rect;
    let w = right - left;
    let h = bottom - top;
    let project = |p: V3| -> Option<[f32; 2]> {
        let (nx, ny) = camera.project(aspect, p)?;
        let sx = left + (nx as f32 + 1.0) * 0.5 * w;
        let sy = top + (1.0 - ny as f32) * 0.5 * h;
        (sx >= left + 16.0 && sx <= right - 16.0 && sy >= top + 16.0 && sy <= bottom - 16.0).then_some([sx, sy])
    };

    // Next-after-next gate (gate + 1): subtle warm gold marker if on screen.
    if let Some(after) = race.course.gates.get(racer.state.next_gate + 1) {
        let water_y = land.height(after.at[0], after.at[1]);
        if let Some([sx, sy]) = project(after.aim(water_y)) {
            let r = 10.0 * k;
            let ink = faded([1.0, 0.82, 0.14, 1.0], 0.80);
            o.line([sx, sy - r], [sx + r, sy], 2.5 * k, ink);
            o.line([sx + r, sy], [sx, sy + r], 2.5 * k, ink);
            o.line([sx, sy + r], [sx - r, sy], 2.5 * k, ink);
            o.line([sx - r, sy], [sx, sy - r], 2.5 * k, ink);
        }
    }

    // Immediate next gate: bright green marker on screen, OR bold edge arrow when out of sight!
    let Some(next) = race.course.gates.get(racer.state.next_gate) else { return };
    let water_y = land.height(next.at[0], next.at[1]);
    let aim = next.aim(water_y);
    let dist = (aim - racer.shown.player.pos).length();
    let dist_label = format!("{dist:.0} M");

    if let Some([sx, sy]) = project(aim) {
        // When beginner help is on, project a visual lead-in line from 110 m ahead of a twin gate into the aim
        // diamond so the pilot sees the level-wings approach slot early. Purely visual; never touches physics.
        if race.help && next.kind.is_twin() {
            let lead_in = aim - next.forward() * 110.0;
            if let Some([lx, ly]) = project(lead_in) {
                o.line([lx, ly], [sx, sy], 2.2 * k, faded(GREEN, 0.55));
            }
            let lo = guns_core::v3(aim.x, water_y + super::course::GATE_MIN_HEIGHT, aim.z);
            let hi = guns_core::v3(aim.x, water_y + super::course::GATE_MAX_HEIGHT, aim.z);
            if let (Some([_, ly]), Some([_, hy])) = (project(lo), project(hi)) {
                o.line([sx - 22.0 * k, ly], [sx - 22.0 * k, hy], 2.0 * k, faded(GREEN, 0.55));
                o.line([sx + 22.0 * k, ly], [sx + 22.0 * k, hy], 2.0 * k, faded(GREEN, 0.55));
            }
        }
        let r = 16.0 * k;
        o.line([sx, sy - r], [sx + r, sy], 3.2 * k, GREEN);
        o.line([sx + r, sy], [sx, sy + r], 3.2 * k, GREEN);
        o.line([sx, sy + r], [sx - r, sy], 3.2 * k, GREEN);
        o.line([sx - r, sy], [sx, sy - r], 3.2 * k, GREEN);
        let half = Overlay::text_width(&dist_label, 18.*k)*0.5;
        if sx-half >= left && sx+half <= right && sy > top+r+32.*k {
            o.text(&dist_label, [sx, sy - r - 10.0 * k], Align::Middle, 18.0 * k, GREEN);
        }
    } else {
        // Out of sight: draw an unmistakable directional arrow clamped to the inset border of this pane.
        let [dx, dy] = off_screen_dir(camera, aim);
        let pad_x = (w * 0.40).min(0.5 * w - 68.0 * k).max(40.0);
        let pad_y = (h * 0.38).min(0.5 * h - 68.0 * k).max(40.0);
        // Scale direction to touch the ellipse/box edge cleanly.
        let scale = (pad_x / dx.abs().max(1e-4)).min(pad_y / dy.abs().max(1e-4));
        let cx = 0.5 * (left + right) + dx * scale;
        let cy = 0.5 * (top + bottom) - dy * scale;
        // Screen-space unit vector pointing toward the off-screen gate (y down).
        let (ux, uy) = (dx, -dy);
        let (px, py) = (-uy, ux);
        let tip = [cx + ux * 24.0 * k, cy + uy * 24.0 * k];
        let wing_a = [cx - ux * 12.0 * k + px * 16.0 * k, cy - uy * 12.0 * k + py * 16.0 * k];
        let wing_b = [cx - ux * 12.0 * k - px * 16.0 * k, cy - uy * 12.0 * k - py * 16.0 * k];
        o.line(wing_a, tip, 4.5 * k, GREEN);
        o.line(wing_b, tip, 4.5 * k, GREEN);
        o.line(wing_a, wing_b, 2.5 * k, faded(GREEN, 0.7));
        let lbl = [cx - ux * 30.0 * k, cy - uy * 30.0 * k + 6.0 * k];
        o.text(&dist_label, lbl, Align::Middle, 20.0 * k, GREEN);
    }
}

fn draw_end_card(o: &mut Overlay, race: &AirRace, racer: &Racer, rect: [f32; 4], land: &dyn Land, k: f32, split: bool) {
    let [left, top, right, bottom] = rect;
    let mid_x = 0.5 * (left + right);
    let mid_y = 0.5 * (top + bottom);
    let card_w = (680.0 * k).min((right - left) - 36.0);
    let card_h = 280.0 * k;
    let x = mid_x - 0.5 * card_w;
    let y = mid_y - 0.5 * card_h;
    o.panel([x, y], [card_w, card_h], 14.0 * k, faded(CARD, 0.90));

    let (title, title_ink) = match racer.state.phase {
        Phase::Finished if race.is_best && !split => ("NEW BEST", GREEN),
        Phase::Finished => ("FINISH", WHITE),
        Phase::Disqualified(Reason::TooManyHits) => ("THREE PYLONS", AMBER),
        Phase::Disqualified(Reason::OverG) => ("OVER 12G", AMBER),
        Phase::Disqualified(Reason::Crashed) => ("IN THE WATER", AMBER),
        _ => ("", WHITE),
    };
    o.text(title, [mid_x, y + 50.0 * k], Align::Middle, 36.0 * k, title_ink);

    let line1 = match racer.state.phase {
        Phase::Finished => {
            if racer.state.penalty > 0.0 {
                format!("{}   (LAP {}  +{:.0}S)", fmt_time(racer.state.total()), fmt_time(racer.state.clock), racer.state.penalty)
            } else {
                format!("TIME {}", fmt_time(racer.state.total()))
            }
        }
        Phase::Disqualified(_) => format!("HITS {}   BANKED {}   MISSED {}", racer.state.hits, racer.state.banked_faults, racer.state.missed_gates),
        _ => String::new(),
    };
    o.text(&line1, [mid_x, y + 104.0 * k], Align::Middle, 20.0 * k, WHITE);

    let line2 = if split {
        let pos = race.standings(land).iter().position(|&idx| race.racers[idx].seat == racer.seat).unwrap_or(0) + 1;
        format!("PLACE {pos} OF {}", race.racers.len())
    } else if let Some(best) = race.best {
        format!("BEST LAP {}", fmt_time(best))
    } else {
        "NO LAP YET".to_string()
    };
    o.text(&line2, [mid_x, y + 146.0 * k], Align::Middle, 21.0 * k, QUIET);

    // AGAIN button, already lit in green once everyone on the screen is done.
    let all_over = race.racers.iter().all(|r| r.state.ready_for_again());
    let btn_w = (260.0 * k).min(card_w - 40.0);
    let btn_h = 56.0 * k;
    let bx = mid_x - 0.5 * btn_w;
    let by = y + card_h - btn_h - 24.0 * k;
    let lit = all_over && racer.state.ready_for_again();
    o.panel([bx, by], [btn_w, btn_h], 10.0 * k, if lit { [0.10, 0.30, 0.16, 0.95] } else { CARD });
    let prompt = if split && !all_over {
        "WAITING FOR OTHERS"
    } else {
        match racer.hands.device {
            Device::Remote => "AGAIN  (MIDDLE)",
            Device::Keyboard => "AGAIN  (ENTER)",
            _ => "AGAIN",
        }
    };
    o.text(prompt, [mid_x, by + 0.65 * btn_h], Align::Middle, 22.0 * k, if lit { GREEN } else { QUIET });
}
