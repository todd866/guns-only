//! Overlays for space and couch co-op mine raid modes: EVA canopy frame, per-pane round glass instrument with objective
//! and teammate rim pointers, Shield/Energy bars, shared Keys/Miners/Reactor mission strip, escape alarm, and end cards.

use crate::comfort::Comfort;
use crate::hud::{CARD, QUIET, WHITE};
use crate::remote_art;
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
const FRAME_DARK: Ink = [0.008, 0.010, 0.013, 0.96];
#[cfg(not(target_arch = "wasm32"))]
const FRAME_RIM: Ink = [0.10, 0.13, 0.17, 0.55];
#[cfg(not(target_arch = "wasm32"))]
const GLASS_BG: Ink = [0.006, 0.011, 0.017, 0.88];
#[cfg(not(target_arch = "wasm32"))]
const BEZEL: Ink = [0.14, 0.17, 0.21, 0.95];
#[cfg(not(target_arch = "wasm32"))]
const SHIELD_INK: Ink = [0.24, 0.86, 1.0, 0.95];
#[cfg(not(target_arch = "wasm32"))]
const ENERGY_INK: Ink = [1.0, 0.80, 0.20, 0.95];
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
    let pod = &space.pods[seat];
    let mid = o.width * 0.5;
    let k = crate::glass::marks(Some(g));
    let [_, top, _, foot] = g.clear(o.width);
    let obj = space.objective_for_pod(seat);
    let words = match space.stage {
        RaidStage::Escaped { .. } => "MINE CLEARED".into(),
        RaidStage::MatchWon { winner, .. } => format!("PLAYER {} WON", winner + 1),
        RaidStage::Lost => "MINE COLLAPSED".into(),
        _ if space.kind == SpaceKind::Deathmatch => space.pods.iter().enumerate()
            .map(|(i,p)| format!("P{}  {}", i+1, p.kills)).collect::<Vec<_>>().join("    "),
        _ => format!("{}   {}", obj.1, dist_text((obj.0 - pod.ship.pos).length())),
    };
    crate::sheet::reading(o, [mid, top+30.*k], k, &words, false);
    for (i, rect) in rects.iter().enumerate() {
        let [x,y,w,h] = rect.map(|n| n as f32 * HEIGHT / height.max(1) as f32);
        let pod = &space.pods[seat+i];
        let centre = x+w*0.5;
        if pod.alive {
            aim_pip(o, centre, y+h*0.5, pod.hit_flash as f32, pod.kill_flash as f32, rects.len()>1);
        }
        let dial = [centre, foot.min(y+h)-98.*k];
        round_glass(o, space, seat+i, dial, 80.*k, space.objective_for_pod(seat+i));
    }
    if rects.len()>1 { return; }
    let hint = if space.time < 5. { "SLIDE TO MOVE" } else if space.time < 10. { "HOLD STILL TO FIRE" }
        else { "SLIDE A SECOND THUMB TO LOOK" };
    if space.time < 15. { crate::sheet::cue(o, hint, false, k); }
}

/// Draw overlays across the panes with a shared mission bar and end cards.
#[cfg(not(target_arch = "wasm32"))]
pub fn draw_panes(o: &mut Overlay, space: &Space, rects: &[Rect], facts: Facts, display: (u32, u32)) {
    let k = HEIGHT / display.1.max(1) as f32;
    let split = rects.len() > 1;
    let gold = space.is_gold_run();


    if !split && !facts.link.is_some_and(|l|space.watching(l.0)) {
        canopy_frame(o);
    }

    let mut target = "";
    let mut behind = false;
    for (i, r) in rects.iter().enumerate().take(space.pods.len()) {
        let i = facts.link.map_or(i, |l| l.0);
        if space.watching(i) {continue;}
        let obj = space.objective_for(i);
        target = obj.1;
        let ship = space.remote_ship(i).unwrap_or(&space.pods[i].ship);
        behind = (obj.0 - ship.pos).dot(ship.att.forward()) < 0.0;
        let [px, py, pw, ph] = r.map(|v| v as f32 * k);
        let pod = &space.pods[i];
        let pc = [pod.color[0], pod.color[1], pod.color[2], 0.92];
        if split {
            // Crisp player-coloured border framing each split-screen pane, breaking cleanly around shared top/bottom bars.
            let seam_y0 = (py + 2.0).max(46.0);
            let seam_y1 = (py + ph - 2.0).min(HEIGHT - 30.0);
            let mid_x = o.width * 0.5;
            let right_inner = (px + pw - mid_x).abs() < 8.0;
            let left_inner = (px - mid_x).abs() < 8.0;
            o.line([px + 2.0, py + 2.0], [px + pw - 2.0, py + 2.0], 3.0, pc);
            o.line([px + pw - 2.0, py + ph - 2.0], [px + 2.0, py + ph - 2.0], 3.0, pc);
            if right_inner {
                if seam_y1 > seam_y0 { o.line([px + pw - 2.0, seam_y0], [px + pw - 2.0, seam_y1], 3.0, pc); }
            } else {
                o.line([px + pw - 2.0, py + 2.0], [px + pw - 2.0, py + ph - 2.0], 3.0, pc);
            }
            if left_inner {
                if seam_y1 > seam_y0 { o.line([px + 2.0, seam_y0], [px + 2.0, seam_y1], 3.0, pc); }
            } else {
                o.line([px + 2.0, py + ph - 2.0], [px + 2.0, py + 2.0], 3.0, pc);
            }
            let right_col = px >= o.width * 0.4;
            let zone = space.zone_name(pod.ship.pos);
            let tag = if gold { format!("P{}   HOLD {}/{}", i+1, pod.cargo_ore, super::contract::HOLD) }
                else if pod.human { format!("P{} · {zone}", i + 1) } else { format!("P{} AI · {zone}", i + 1) };
            let from_tag = o.mark();
            if gold {
                gold_line(o, &tag, [px+pw*0.5,py+72.], pw, pc);
            } else if right_col {
                o.text(&tag, [px + pw - 18.0, py + 28.0], Align::Right, 18.0, pc);
            } else {
                o.text(&tag, [px + 18.0, py + 28.0], Align::Left, 18.0, pc);
            }
            o.shade_since(from_tag, EDGE);
            if let Some(hint) = space.pad_hint(i) {
                let line = format!("P{}   {hint}", i + 1);
                let size = 21.0_f32.min((pw - 44.0) / Overlay::text_width(&line, 1.0));
                let w = Overlay::text_width(&line, size) + 24.0;
                let x = px + pw * 0.5;
                let y = if gold { py+132. } else { py + (ph * 0.2).clamp(58.0, 88.0) };
                o.panel([x - w * 0.5, y - size], [w, size * 1.65], 5.0, CARD);
                o.text(&line, [x, y + size * 0.16], Align::Middle, size, pc);
            }
        }

        if pod.alive {
            aim_pip(o, px + pw * 0.5, py + ph * 0.5, pod.hit_flash as f32, pod.kill_flash as f32, split);
            if pod.spawn_safe > 0.0 && facts.link.is_none() {
                let rad = if split { (ph.min(pw) * 0.088).clamp(44.0, 64.0) } else { 80.0 };
                let bottom_row = py + ph >= HEIGHT - 8.0;
                let bottom_pad = if split && bottom_row { 38.0 } else if split { 14.0 } else { 24.0 };
                let gcy = py + ph - rad - bottom_pad;
                let sy = gcy - rad - if split { 30.0 } else { 42.0 };
                let lw = if split { 98.0 } else { 116.0 };
                o.panel([px + pw * 0.5 - lw * 0.5, sy - 14.0], [lw, 19.0], 4.0, [0.008, 0.024, 0.034, 0.92]);
                o.text("SPAWN SAFE", [px + pw * 0.5, sy], Align::Middle, if split { 11.0 } else { 13.0 }, SHIELD_INK);
            }
        } else {
            let y=py+ph*0.28;
            o.panel([px+pw*0.5-142.,y-27.],[284.,38.],5.,[0.012,0.017,0.022,0.9]);
            o.text(&format!("RESPAWNING {:.1}S", pod.respawn.max(0.0)), [px + pw * 0.5, y], Align::Middle, 24.0, AMBER);
        }

        if pod.damage_flash > 0.0 && facts.link.is_none() {
            let fade = (pod.damage_flash as f32 / 0.35).min(1.0);
            let ink = [1.0, 0.22, 0.14, fade];
            let [ux, uy] = pod.damage_dir;
            let (tx, ty) = (-uy, ux);
            let r_in = if split { 38.0 } else { 48.0 };
            let r_tip = r_in + if split { 12.0 } else { 16.0 };
            let cx = px + pw * 0.5;
            let cy = py + ph * 0.5;
            let tip = [cx + ux * r_tip, cy + uy * r_tip];
            let l = [cx + ux * r_in + tx * 9.0, cy + uy * r_in + ty * 9.0];
            let r_pt = [cx + ux * r_in - tx * 9.0, cy + uy * r_in - ty * 9.0];
            o.line(l, tip, 3.2, ink);
            o.line(r_pt, tip, 3.2, ink);
        }

        if pod.damage_flash>0. && facts.link.is_some() {
            let fade=(pod.damage_flash as f32/0.24).min(1.);
            let ink=[1.,0.35,0.09,fade];
            for side in [-1.,1.] {
                let x=px+pw*(0.5+side*0.43);
                for n in -3..=3 {
                    let y=py+ph*0.5+n as f32*15.;
                    o.line([x,y],[x-side*7.,y+9.],3.,ink);
                }
            }
        }
        let bottom_row = py + ph >= HEIGHT - 8.0;
        let rad = if split { (ph.min(pw) * 0.088).clamp(44.0, 64.0) } else { 80.0 };
        let bottom_pad = if facts.link.is_some() || gold { 84.0 } else if split && bottom_row { 38.0 } else if split { 14.0 } else { 24.0 };
        let gcx = px + pw * 0.5;
        let gcy = py + ph - rad - bottom_pad;
        let obj = space.objective_for_pod(i);
        round_glass(o, space, i, [gcx, gcy], rad, obj);

        // Compact Shield & Energy bars hugging the round glass.
        let bar_w = if split { (pw * 0.145).clamp(74.0, 106.0) } else { 130.0 };
        let bar_y = py + ph - bottom_pad - 10.0;
        bar(o, gcx - rad - bar_w - 18.0, bar_y, bar_w, 10.0, (pod.shields / 100.0) as f32, SHIELD_INK, "SHIELD");
        bar(o, gcx + rad + 18.0, bar_y, bar_w, 10.0, (pod.energy / 100.0) as f32, ENERGY_INK, "ENERGY");

        if facts.link.is_some() || gold {
            let camera = guns_render::Camera {
                eye: ship.pos, att: ship.att, fov_y: super::table::space::VIEW, near: 0.15,
            };
            let distance = (obj.0 - ship.pos).length();
            let blocked=if space.guard.escort[i] && space.guard.confirmed() {
                space.obstruction(i,obj.0)
            } else {None};
            let range = if let Some(unit)=blocked {format!("{unit} IN LINE")}
                else {format!("{}  {}", obj.1, dist_text(distance))};
            let mark = o.mark();
            let clear_top = py + 158.;
            let clear_bottom = gcy - rad - 86.;
            let middle = py + ph*0.5;
            if pod.alive && (!space.drill.active() || space.pods[1-i].alive)
                && let Some((x, y)) = camera.project(f64::from(pw / ph), obj.0)
                && x.abs() < 0.92 && y.abs() < 0.85
                // Use the edge arrow if the target would be behind the orders or speed gauge.
                && (!gold || (clear_top..clear_bottom).contains(&(middle-y as f32*ph*0.5)))
            {
                let x = px + (1.0 + x as f32) * pw * 0.5;
                let y = py + (1.0 - y as f32) * ph * 0.5;
                let ink = if blocked.is_some() {AMBER} else if matches!(obj.1,"RAIDER"|"CUTTER"|"BREAK LOCK") { [1.,0.35,0.1,1.] }
                    else if obj.1=="TRACK" { AMBER } else if distance < 94.0 { GREEN } else { SHIELD_INK };
                for side in [-1.0, 1.0] {
                    if blocked.is_some() {
                        o.line([x-10.,y+side*10.],[x+10.,y-side*10.],2.5,ink);
                        continue;
                    }
                    for end in [-1.0, 1.0] {
                        o.line([x + side * 16.0, y], [x + side * 7.0, y + end * 9.0], 2.5, ink);
                    }
                }
             } else if space.guard.escort[i] || (gold && pod.alive) {
                // Aft contacts still give a turn direction, including straight behind.
                let local=ship.att.unrotate(obj.0-ship.pos);
                let (mut dx,dy)=(local.x as f32,-local.y as f32);
                if dx.abs()+dy.abs()<0.001 {dx=1.;}
                let norm=dx.hypot(dy);
                let (u,v)=(dx/norm,dy/norm);
                let vertical = if gold {
                    if v < 0. { middle-clear_top } else { clear_bottom-middle }
                } else { ph*0.24 };
                let radius=(pw*0.39/u.abs().max(0.001)).min(vertical.max(14.)/v.abs().max(0.001));
                let (x,y)=(gcx+radius*u,py+ph*0.5+radius*v);
                let ink=if space.guard.confirmed() {[1.,0.35,0.1,1.]} else {AMBER};
                for sign in [-1.,1.] {
                    o.line([x,y],[x-18.*u+sign*11.*v,y-18.*v-sign*11.*u],3.,ink);
                }
            }
            if gold {
                if pod.alive && space.pad_hint(i).is_none() {
                    let (fire, steer, change) = match space.devices[i] {
                        Device::Keyboard => ("SPACE", "WASD MOVE   ARROWS LOOK", "TAB"),
                        Device::Remote => ("CLICK", "RING STEER   PLAY BRAKE", "OPTIONS"),
                        _ => ("RT", "L MOVE   R LOOK", "Y"),
                    };
                    let behind = (obj.0-ship.pos).dot(ship.att.forward()) < -0.9*distance;
                    let action = if obj.1 == "HOME" && behind && space.devices[i] == Device::Pad {
                            "L BACK TO DOCK".into()
                        } else if obj.1 == "SCOOP" { "FLY TO ORE".into() }
                        else if matches!(obj.1,"HOME"|"RIG"|"SHIP BAY"|"FREIGHT") { "DELIVER ORE".into() }
                        else if pod.tool != super::rules::Tool::Beam { format!("{change} SWITCH TOOL") }
                        else if distance < 94. { format!("{fire} MINE") } else { "MOVE CLOSER".into() };
                    gold_line(o, &format!("{range}   {action}"), [gcx,py+128.], pw, WHITE);
                    gold_line(o, steer, [gcx,gcy-rad-34.], pw, pc);
                }
                o.shade_since(mark, EDGE);
                continue;
            }
            let tool = if space.guard.escort[i] {
                if space.guard.confirmed() && blocked.is_none() {"INTERCEPT"} else {"HOLD FIRE"}
            } else if space.remote_ship(i).is_some() { "HAULER" } else if space.drill.active() { if space.drill.cover[i]>0 { "PROTECTED" } else { "PULSE" } } else if space.wide_beam && pod.tool == crate::mine::rules::Tool::Beam {
                "WIDE BEAM"
            } else { pod.tool.name() };
            o.text(&format!("{tool}    {range}"), [gcx, gcy - rad - 25.0], Align::Middle, 18.0, WHITE);
            o.shade_since(mark, EDGE);
            continue;
        }
        let tool_line = match pod.tool {
            crate::mine::rules::Tool::Rivet if pod.quad => format!("QUAD  FLARES {}  ORE {}", pod.flares, pod.cargo_ore),
            crate::mine::rules::Tool::Rivet => format!("RIVET  FLARES {}  ORE {}", pod.flares, pod.cargo_ore),
            crate::mine::rules::Tool::Beam if space.wide_beam => format!("WIDE BEAM  ORE {}", pod.cargo_ore),
            crate::mine::rules::Tool::Beam => format!("MINE BEAM  ORE {}", pod.cargo_ore),
            crate::mine::rules::Tool::Charge => format!("CHARGE {}  FLARES {}", pod.charges, pod.flares),
        };
        o.text(&tool_line, [gcx, gcy - rad - if split { 14.0 } else { 22.0 }], Align::Middle, if split { 12.0 } else { 15.0 }, QUIET);
    }

    if let Some((seat, ready, paused, device)) = facts.link {
        let cx = o.width * 0.5;
        crew_ledger(o, space, seat);
        if !ready {
            let line = "MINE LINK   /   OPEN ON BOTH SCREENS";
            let w = Overlay::text_width(line, 18.0) + 44.0;
            o.panel([cx - 0.5*w, 118.0], [w, 38.0], 4.0, CARD);
            o.text(line, [cx, 144.0], Align::Middle, 18.0, AMBER);
        } else if paused {
            link_card(o, "CREW PAUSED", "WAITING FOR THE OTHER PILOT");
        } else if space.feed_timer > 0.0 && !space.guard.active() && space.guard.repair==0 {
            o.text(&space.feed_text, [cx, 135.0], Align::Middle, 19.0, GREEN);
        }
        let hint = match (device, target) {
            (_, "WEST BELT") => "WEST CLAIM   /   LIFT CLEAR OF THE YARD",
            (_, "EAST BELT") => "EAST CLAIM   /   LIFT CLEAR OF THE YARD",
            (_, "ALIGN") => "LINE UP WITH THE FREIGHT RING",
            (_, "FREIGHT") => "FLY THROUGH THE RING TO UNLOAD",
            (_, "HOIST") => "WEST HOIST   /   EMERALD   /   WIDE TURN",
            (_, "VENT") => "EAST VENT   /   PLATINUM   /   TIGHT TURN",
            (_, "GALLERY") => "GALLERY   /   FOLLOW WHITE LIGHTS TO SHAFT",
            (_, "CROSSCUT") => "CROSSCUT   /   MAIN SHAFT",
            (_, "RIG") => "APPROACH RIG   UNLOAD WITHIN 34 M",
            (_, "SHIP BAY") => "APPROACH SHIP   UNLOAD WITHIN 42 M",
            (Device::Keyboard, "SHAFT" | "CAVERN") => "WASD MOVE   T/R LIFT   X/C ROLL   G FLARE",
            (Device::Pad, "SHAFT" | "CAVERN") => "L MOVE   A/B LIFT   LB/RB ROLL   X FLARE",
            (_, "HOME") if !behind => "APPROACH HOME   UNLOAD WITHIN 30 M",
            (Device::Remote, "HOME") => "HOLD PLAY TO REVERSE   UNLOAD WITHIN 30 M",
            (Device::Keyboard, "HOME") => "S REVERSE   UNLOAD WITHIN 30 M",
            (_, "HOME") => "L BACK TO REVERSE   UNLOAD WITHIN 30 M",
            (Device::Remote, "SCOOP") => "STEER TOWARD ORE   AUTO SCOOP",
            (Device::Keyboard, "SCOOP") => "W APPROACH ORE   AUTO SCOOP",
            (_, "SCOOP") => "L APPROACH ORE   AUTO SCOOP",
            (Device::Keyboard, _) => "WASD MOVE   ARROWS LOOK   SPACE MINE   TAB TOOL",
            (Device::Remote, _) => "RING STEER   CLICK MINE   PLAY BRAKE",
            _ => "L MOVE   R LOOK   RT MINE   Y TOOL",
        };
        let command = match device {
            Device::Keyboard => "RETURN",
            Device::Remote => "PLAY + CLICK",
            _ => "LB + Y",
        };
        let action = if space.drill.active() { "END DRILL" } else if space.drill.votes[seat] { "CANCEL" }
            else if space.drill.votes.contains(&true) { "JOIN DRILL" } else { "INVITE TO DRILL" };
        let hint = if space.drill.active() { match device {
            Device::Keyboard => "SPACE FIRE", Device::Remote => "CLICK FIRE", _ => "RT FIRE",
        }} else { hint };
        let hint = if space.remote_ship(seat).is_some() {
            match device {
                Device::Keyboard => "WASD MOVE   ARROWS LOOK   H RETURN TO POD",
                Device::Remote => "CLICK THRUST   PLAY REVERSE   PLAY + DOWN RETURN",
                _ => "L MOVE   R LOOK   RB + Y RETURN TO POD",
            }
        } else {hint};
        use super::space::record::Departure;
        let hint = if ready && !paused && space.departure[seat]!=Departure::Flying {
            if space.departure[seat]==Departure::Release {"HOLDING POSITION   /   RELEASE CONTROLS".to_owned()}
            else {match device {
                Device::Remote=>"PARKED   /   STEER RING TO LEAVE   /   PLAY + UP  DISPATCH",
                Device::Keyboard=>"PARKED   /   WASD TO LEAVE   /   I  DISPATCH",
                _=>"PARKED   /   MOVE STICK TO LEAVE   /   D-PAD UP  DISPATCH",
            }.to_owned()}
        } else if space.watching(seat) && space.offer() {
            let (key,pod)=match device {
                Device::Keyboard=>("SPACE","I"),Device::Remote=>("CLICK","PLAY + UP"),_=>("A","UP"),
            };
            let action=if space.renew[seat] {"CANCEL VOTE"} else if space.renew[1-seat] {"CONFIRM MOVE"}
                else {"VOTE TO SHIP AND MOVE"};
            let b=space.shift.as_ref().unwrap().balance();
            let status=if b.holds_kg.iter().sum::<u64>()>0 {"UNLOAD PODS".into()}
                else if b.free_kg>0 {"COLLECT LOOSE ORE".into()}
                else if b.hauler_kg>0 {"SHUTTLE INBOUND".into()}
                else if b.waiting_kg>0 {format!("{} KG TO SORT",b.waiting_kg)}
                else {"BOTH PILOTS REQUIRED".into()};
            format!("{key}  {action}    /    {status}    /    {pod}  POD")
        } else if space.watching(seat) {
            match device {
                Device::Keyboard=>"J  WEST    L  EAST    /    REPEAT TO CANCEL    /    H  TAKE CONTROL    I  POD",
                Device::Remote=>"HOLD PLAY    /    LEFT  WEST    RIGHT  EAST    DOWN  CONTROL    UP  POD",
                _=>"LEFT  WEST    RIGHT  EAST    /    REPEAT TO CANCEL    /    RB + Y  CONTROL    UP  POD",
            }.to_owned()
        } else if space.guard.active() {
            if space.remote_ship(seat).is_some() {hint.to_owned()}
            else if space.guard.escort[seat] {
                let trigger=match device {Device::Keyboard=>"SPACE",Device::Remote=>"CLICK",_=>"RT"};
                format!("{trigger}  FIRE ON LOCK     /     {command}  RESUME MINING")
            } else {format!("{hint}     /     {command}  ESCORT")}
        } else {format!("{hint}     /     {command}  {action}")};
        if (space.guard.active() || space.guard.repair>0) && ready && !paused {
            let status=if !space.guard.active() {
                format!("RACK REPAIR   {} S   /   CARGO SECURE",space.guard.repair.div_ceil(guns_core::TICK_HZ))
            } else if !space.guard.confirmed() {
                format!("UNKNOWN CONTACTS   /   IDENTIFYING   {} S",space.guard.countdown())
            } else if let Some((count,seconds))=space.guard.warning() {
                let threat=if count==1 {"CUTTER"} else {"TWO CUTTERS"};
                format!("{threat}   /   IMPACT {seconds} S   /   RACK {}/4",4-space.guard.damage)
            } else if space.guard.interrupted>0 {
                format!("LOCK BROKEN   /   P1 {}   P2 {}",space.guard.breaks[0],space.guard.breaks[1])
            } else {
                let rack=if space.guard.repair>0 {"RACK HIT"} else {"RACK SEALED"};
                format!("{} RAIDERS   /   {rack}   /   P1 {}   P2 {}",space.guard.count(),space.guard.scores[0],space.guard.scores[1])
            };
            let width=Overlay::text_width(&status,18.)+36.;
            o.panel([cx-0.5*width,113.],[width,32.],4.,[0.11,0.044,0.018,0.94]);
            o.text(&status,[cx,135.],Align::Middle,18.,AMBER);
        }
        if !space.drill.active() && let (Some(cell),Some(shift))=(&space.cell,&space.shift) {
            let loaded=shift.loaded();
            let key=match device {
                Device::Keyboard=>"H", Device::Remote=>"PLAY + DOWN", _=>"RB + Y",
            };
            let status=if space.renew.contains(&true) && !loaded {"STANDBY".to_owned()} else {match cell.state(loaded) {
                "CUTTING"=>format!("CUTTING {} S",cell.seconds_left()),
                other=>other.to_owned(),
            }};
            let watch=match device {Device::Keyboard=>"I", Device::Remote=>"PLAY + UP", _=>"D-PAD UP"};
            let queue=cell.pending.map_or("",|r|r.name());
            let route=if queue.is_empty() {cell.active.name().to_owned()} else {format!("{} THEN {queue}",cell.active.name())};
            let line=if space.watching(seat) {
                watch_panel(o,space,device);
                let (at,label)=cell.goal(loaded);
                format!("SHUTTLE 01   /   {route}   /   {status}   /   {label} {}   /   {:.1} M/S",
                    dist_text((at-cell.shuttle.pos).length()),cell.shuttle.vel.length())
            } else if space.remote_ship(seat).is_some() {
                format!("REMOTE   /   {status}    {} KG    /    DOCK BELOW 1.5 M/S",cell.payload(loaded))
            } else {
                let control=if let Some(i)=shift.watch.operator(super::site::Machine::Hauler(0)) {
                    format!("P{} PILOTING",i+1)
                } else {format!("{key} CONTROL")};
                let plant=match shift.plant.mode {
                    super::site::Mode::Idle=>"IDLE",super::site::Mode::Reserve=>"RESERVE",
                    super::site::Mode::Cooling=>"COOLING",super::site::Mode::Sorting=>"SORTING",
                };
                let camera=if space.guard.escort[seat] {String::new()}
                    else if space.renew[1-seat] {format!("   /   {watch} JOIN VOTE")}
                    else if space.offer() {format!("   /   {watch} SHIPMENT")}
                    else {format!("   /   {watch} DISPATCH")};
                format!("{route}  {status}   /   {} KG HAULED   /   {plant}  {:.1} KG OUT   /   {control}{camera}",
                    cell.delivered,shift.plant.concentrate_g as f64/1000.)
            };
            let w=Overlay::text_width(&line,16.)+32.;
            o.panel([cx-w*0.5,151.],[w,30.],4.,[0.013,0.028,0.04,0.86]);
            o.text(&line,[cx,171.],Align::Middle,16.,if cell.blocked {AMBER} else {SHIELD_INK});
        }
        if space.watching(seat) {
            let w=Overlay::text_width(&hint,16.)+40.;
            o.panel([cx-w*0.5,HEIGHT-66.],[w,37.],4.,[0.009,0.019,0.024,0.95]);
        }
        o.text(&hint, [cx, HEIGHT - 40.0], Align::Middle, 16.0, WHITE);
    } else if gold {
        let job = space.contract.expect("local mining contract");
        let line = if space.last_delivery_flash > 0. {
            format!("DELIVERED   {} ORE IN BAY", space.banked_ore)
        } else {
            format!("GOLD RUN   JOB {}   {}/{} DELIVERED", job.number, job.delivered, job.quota)
        };
        gold_line(o, &line, [o.width*0.5, HEIGHT-29.], o.width, AMBER);
    } else {
        mission_bar(o, space);
        control_strip(o, space, split);
    }

    if space.coop && space.pods.len() >= 2 && !space.pods[1].human && matches!(space.stage, RaidStage::Raid) {
        let [px, py, pw, _] = rects[1].map(|v| v as f32 * k);
        let right_col = rects[1][0] >= display.0 / 3;
        let y_off = if right_col { 54.0 } else { 28.0 };
        let from = o.mark();
        o.text("PAD 2: PRESS A TO JOIN", [px + pw - 18.0, py + y_off], Align::Right, 14.5, AMBER);
        o.shade_since(from, EDGE);
    }

    match space.stage {
        RaidStage::Escaped { elapsed, kills, rescued } => {
            end_card(o, "MINE CLEARED — ESCAPED", &format!("TIME {:.1}S   DRONES {}   MINERS {}/{}", elapsed, kills, rescued, space.total_miners), GREEN);
        }
        RaidStage::MatchWon { winner, kills: _ } => {
            arena_results_card(o, space, winner);
        }
        RaidStage::Lost => {
            end_card(o, "MINE COLLAPSED", "PRESS A OR ENTER FOR NEXT ASTEROID", ALERT_RED);
        }
        _ => {}
    }

    let Some(second) = facts.timing else { return };
    let from = o.mark();
    let fps = second.pictures_per_second;
    let line = match facts.cost {
        Some(c) => format!(
            "{:.1} FPS  GAP {:.1}MS  THINK {:.2}  DRAW {:.2}  WAIT {:.2}  {}X{}  {}K TRI  {} CALLS  {} PASS",
            fps,
            second.worst_gap,
            second.cost.think,
            second.cost.draw,
            second.cost.wait,
            facts.scene.0,
            facts.scene.1,
            (c.triangles + 500) / 1000,
            c.calls,
            c.passes,
        ),
        None => format!(
            "{:.1} FPS  GAP {:.1}MS  THINK {:.2}  DRAW {:.2}  WAIT {:.2}  {}X{}",
            fps,
            second.worst_gap,
            second.cost.think,
            second.cost.draw,
            second.cost.wait,
            display.0,
            display.1
        ),
    };
    o.text(&line, [o.width * 0.5, 62.0], Align::Middle, 14.0, QUIET);
    o.shade_since(from, EDGE);
}

#[cfg(not(target_arch = "wasm32"))]
fn gold_line(o: &mut Overlay, text: &str, [x,y]: [f32;2], width: f32, color: Ink) {
    let size = 24.0_f32.min((width*0.90-32.)/Overlay::text_width(text,1.));
    let span = Overlay::text_width(text,size)+32.;
    o.panel([x-span*0.5,y-size-10.], [span,size+22.],6.,CARD);
    o.text(text,[x,y],Align::Middle,size,color);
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

#[cfg(not(target_arch = "wasm32"))]
fn crew_ledger(o: &mut Overlay, space: &Space, seat: usize) {
    use crate::mine::contract::HOLD;
    let Some(job) = space.contract else { return };
    let cx = o.width * 0.5;
    let job_line = format!("JOB {}   {}/{} DELIVERED", job.number, job.delivered, job.quota);
    let bank = space.banked_ore;
    let progress = match bank {
        0..5 => format!("BAY {bank}   WIDE BEAM AT 5"),
        5..12 => format!("BAY {bank}   LONG SCOOP AT 12"),
        12..30 => format!("BAY {bank}   RAPID CUTTER AT 30"),
        _ if job.number == 3 => format!("BAY {bank}   BELT FREIGHT"),
        _ => format!("BAY {bank}   RAPID CUTTER"),
    };
    let (job_line,progress) = if space.drill.active() {
        ("TRAINING".to_string(), "PILOT 5   GUN 3   DRONE 1".to_string())
    } else if space.drill.votes.contains(&true) {
        ("TRAINING REQUEST".to_string(), if space.drill.votes[seat] { "WAITING FOR PARTNER" } else { "JOIN TO START" }.to_string())
    } else { (job_line,progress) };
    let mid = Overlay::text_width("JOB 888   88/88 DELIVERED", 20.0)
        .max(Overlay::text_width(&job_line, 20.0)).max(Overlay::text_width(&progress, 16.0));
    let column = Overlay::text_width("P2  HOLD  12/12", 18.0);
    let offset = (mid + column) * 0.5 + 38.0;
    let width = 2.0 * offset + column + 54.0;
    o.panel([cx - width * 0.5, 42.0], [width, 66.0], 7.0, [0.013, 0.028, 0.040, 0.90]);
    o.text(&job_line, [cx, 70.0], Align::Middle, 20.0, WHITE);
    o.text(&progress, [cx, 94.0], Align::Middle, 16.0, [0.72, 0.82, 0.88, 1.0]);
    for (i, pod) in space.pods.iter().take(2).enumerate() {
        let ink = [pod.color[0], pod.color[1], pod.color[2], 1.0];
        let x = cx + if i == 0 { -offset } else { offset };
        if space.drill.active() {
            let line = format!("P{}   {} PTS",i+1,space.drill.points[i]);
            o.text(&line,[x,72.],Align::Middle,18.,ink);
            for n in 0..4 {
                let fill = if pod.shields>f64::from(n)*25. {ink} else {[0.19,0.25,0.29,1.]};
                o.panel([x-77.+39.*n as f32,83.],[36.,9.],1.,fill);
            }
            continue;
        }
        let name = if i == seat { "YOU" } else { "HOLD" };
        let line = format!("P{}  {name}  {}/{HOLD}", i + 1, pod.cargo_ore);
        o.text(&line, [x, 72.0], Align::Middle, 18.0, ink);
        for unit in 0..HOLD {
            let fill = if unit < pod.cargo_ore { ink } else { [0.19, 0.25, 0.29, 1.0] };
            o.panel([x - 77.0 + 13.0 * unit as f32, 83.0], [10.0, 9.0], 1.0, fill);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn mission_bar(o: &mut Overlay, space: &Space) {
    let cx = o.width * 0.5;
    let from = o.mark();
    match space.kind {
        SpaceKind::Explore => {
            let left_v = space.veins.iter().filter(|v| v.alive).count();
            let next_up = if !space.wide_beam {
                format!("NEXT: WIDE BEAM ({}/5)", space.banked_ore)
            } else if !space.team_quad {
                format!("NEXT: QUAD ({}/12)", space.banked_ore)
            } else if !space.fast_thrusters {
                format!("NEXT: THRUST ({}/20)", space.banked_ore)
            } else if !space.deep_hold {
                format!("NEXT: DEEP DRILL ({}/35)", space.banked_ore)
            } else if !space.long_scoop {
                format!("NEXT: LONG SCOOP ({}/50)", space.banked_ore)
            } else {
                "ALL 5 UPGRADES".to_string()
            };
            let line = format!("BAY ORE {}   GEODES {}   {next_up}", space.banked_ore, space.veins.len() - left_v);
            o.panel([cx - 280.0, 12.0], [560.0, 32.0], 8.0, [0.01, 0.02, 0.03, 0.99]);
            o.text(&line, [cx, 34.0], Align::Middle, 14.5, WHITE);
            if let Some((_, ladder)) = space.solo_ladder() {
                let lw = (Overlay::text_width(ladder, 13.5) + 34.0).clamp(240.0, 520.0);
                let ly = if space.feed_timer > 0.0 && !space.feed_text.is_empty() { 78.0 } else { 48.0 };
                o.panel([cx - lw * 0.5, ly], [lw, 25.0], 6.0, [0.012, 0.036, 0.048, 0.86]);
                o.text(ladder, [cx, ly + 17.5], Align::Middle, 13.0, SHIELD_INK);
            }
            if space.last_delivery_flash > 0.0 {
                o.text("ORE DELIVERED — HULL & ENERGY FULL", [cx, 66.0], Align::Middle, 15.0, GREEN);
            }
        }
        SpaceKind::Deathmatch => {
            let scores: Vec<String> = space.pods.iter().enumerate().map(|(i, p)| format!("P{} {}", i + 1, p.kills)).collect();
            let line = format!("{}   ·   {}   ·   FIRST TO {}", space.arena.name(), scores.join("   "), space.target_kills);
            let w = (Overlay::text_width(&line, 15.0) + 40.0).clamp(480.0, 760.0);
            o.panel([cx - w * 0.5, 12.0], [w, 32.0], 8.0, [0.01, 0.02, 0.03, 0.99]);
            o.text(&line, [cx, 34.0], Align::Middle, 15.0, WHITE);
        }
        SpaceKind::CoopRaid => match space.stage {
            RaidStage::Escape { timer } => {
                let txt = format!("REACTOR GONE — ESCAPE {:.1}S", timer);
                o.panel([cx - 210.0, 12.0], [420.0, 34.0], 8.0, [0.22, 0.02, 0.02, 0.88]);
                o.text(&txt, [cx, 35.0], Align::Middle, 18.0, ALERT_RED);
            }
            _ => {
                let alive_drones = space.patrols.iter().filter(|d| d.alive).count();
                let b = if space.has_blue_key { "BLUE OK" } else { "BLUE --" };
                let g = if space.has_gold_key { "GOLD OK" } else { "GOLD --" };
                let line = format!("{b}   {g}   MINERS {}/{}   DRONES {alive_drones}", space.rescued, space.total_miners);
                o.panel([cx - 240.0, 12.0], [480.0, 32.0], 8.0, [0.01, 0.02, 0.03, 0.99]);
                o.text(&line, [cx, 34.0], Align::Middle, 15.0, WHITE);
                if space.reactor.alive && space.pods.iter().any(|p| (p.ship.pos - space.reactor.pos).length() < 340.0) {
                    let frac = (space.reactor.health / space.reactor.max_health).clamp(0.0, 1.0) as f32;
                    let locked = !(space.has_blue_key && space.has_gold_key);
                    bar(o, cx - 120.0, 68.0, 240.0, 8.0, frac, if locked { SHIELD_INK } else { ALERT_RED }, if locked { "REACTOR SHIELDED" } else { "REACTOR CORE" });
                }
            }
        },
    }
    if space.feed_timer > 0.0 && !space.feed_text.is_empty() {
        let fw = (Overlay::text_width(&space.feed_text, 14.0) + 34.0).clamp(180.0, 420.0);
        o.panel([cx - fw * 0.5, 48.0], [fw, 26.0], 6.0, [0.01, 0.03, 0.04, 0.78]);
        o.text(&space.feed_text, [cx, 66.0], Align::Middle, 13.5, GREEN);
    }
    o.shade_since(from, EDGE);
}

#[cfg(not(target_arch = "wasm32"))]
fn control_strip(o: &mut Overlay, space: &Space, split: bool) {
    let near_vein = space.veins.iter().any(|v| v.alive && (v.pos - space.pods[0].ship.pos).length() < 85.0);
    let hint = if near_vein && space.pods[0].tool != crate::mine::rules::Tool::Beam {
        "Y: MINE BEAM   RT: FIRE   X: FLARE   L: MOVE   R: LOOK   A/B: UP/DN"
    } else {
        "L: MOVE   R: LOOK   RT: FIRE   Y: TOOL   X: FLARE   A/B: UP/DN"
    };
    let ink = if near_vein && space.pods[0].tool != crate::mine::rules::Tool::Beam { AMBER } else { [0.80, 0.86, 0.92, 0.78] };
    let from = o.mark();
    if split {
        let tw = Overlay::text_width(hint, 11.5) + 28.0;
        let cx = o.width * 0.5;
        o.panel([cx - tw * 0.5, HEIGHT - 28.0], [tw, 22.0], 6.0, [0.01, 0.02, 0.03, 0.88]);
        o.text(hint, [cx, HEIGHT - 13.0], Align::Middle, 11.5, ink);
    } else {
        o.text(hint, [26.0, HEIGHT - 18.0], Align::Left, 12.0, ink);
    }
    o.shade_since(from, EDGE);
}

#[cfg(not(target_arch = "wasm32"))]
fn link_card(o: &mut Overlay, title: &str, sub: &str) {
    let cx = o.width * 0.5;
    let cy = HEIGHT * 0.44;
    o.panel([cx - 284.0, cy - 56.0], [568.0, 112.0], 12.0, CARD);
    o.text(title, [cx, cy - 6.0], Align::Middle, 28.0, AMBER);
    o.text(sub, [cx, cy + 28.0], Align::Middle, 17.0, WHITE);
}

#[cfg(not(target_arch = "wasm32"))]
fn arena_results_card(o: &mut Overlay, space: &Space, winner: usize) {
    let cx = o.width * 0.5;
    let cy = HEIGHT * 0.46;
    let mut ranked: Vec<usize> = (0..space.pods.len()).collect();
    ranked.sort_by(|&a, &b| space.pods[b].kills.cmp(&space.pods[a].kills).then(space.pods[a].deaths.cmp(&space.pods[b].deaths)).then(a.cmp(&b)));
    let row_h = 38.0;
    let h = 152.0 + ranked.len() as f32 * row_h;
    let w = 620.0;
    o.panel([cx - w * 0.5, cy - h * 0.5], [w, h], 14.0, CARD);
    let top = cy - h * 0.5;
    o.text(&format!("PLAYER {} WINS", winner + 1), [cx, top + 42.0], Align::Middle, 30.0, GREEN);
    o.text(&format!("{}   ·   {:.0}S", space.arena.name(), space.time), [cx, top + 70.0], Align::Middle, 15.0, QUIET);
    o.line([cx - w * 0.5 + 32.0, top + 84.0], [cx + w * 0.5 - 32.0, top + 84.0], 1.5, BEZEL);
    for (rank, &idx) in ranked.iter().enumerate() {
        let p = &space.pods[idx];
        let y = top + 114.0 + rank as f32 * row_h;
        let pc = [p.color[0], p.color[1], p.color[2], 1.0];
        let label = format!("#{}   P{}", rank + 1, idx + 1);
        let stats = format!("{} KILLS   {} DEATHS", p.kills, p.deaths);
        o.text(&label, [cx - w * 0.5 + 48.0, y], Align::Left, 20.0, pc);
        o.text(&stats, [cx + w * 0.5 - 48.0, y], Align::Right, 19.0, WHITE);
    }
    o.text("A / ENTER: REMATCH    Y / TAB: ARENA    B / ESC: EXIT", [cx, top + h - 22.0], Align::Middle, 14.0, AMBER);
}

#[cfg(not(target_arch = "wasm32"))]
fn end_card(o: &mut Overlay, title: &str, sub: &str, tint: Ink) {
    let cx = o.width * 0.5;
    let cy = HEIGHT * 0.44;
    o.panel([cx - 270.0, cy - 68.0], [540.0, 136.0], 14.0, CARD);
    o.text(title, [cx, cy - 16.0], Align::Middle, 30.0, tint);
    o.text(sub, [cx, cy + 20.0], Align::Middle, 18.0, WHITE);
    o.text("A / ENTER: NEXT ASTEROID", [cx, cy + 48.0], Align::Middle, 15.0, QUIET);
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn bar(o: &mut Overlay, x: f32, y: f32, w: f32, h: f32, frac: f32, ink: Ink, label: &str) {
    let f = frac.clamp(0.0, 1.0);
    o.panel([x, y], [w, h], 3.0, [0.02, 0.03, 0.04, 0.80]);
    if f > 0.01 {
        o.panel([x + 1.0, y + 1.0], [(w - 2.0) * f, h - 2.0], 2.0, ink);
    }
    o.text(label, [x + w * 0.5, y - 6.0], Align::Middle, 11.0, WHITE);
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
fn canopy_frame(o: &mut Overlay) {
    let (w, h) = (o.width, HEIGHT);
    let top_l = [[0.0, 210.0], [26.0, 118.0], [88.0, 42.0], [210.0, 8.0], [w * 0.34, 0.0]];
    let top_r = [[w, 210.0], [w - 26.0, 118.0], [w - 88.0, 42.0], [w - 210.0, 8.0], [w * 0.66, 0.0]];
    let bot_l = [[0.0, h - 220.0], [32.0, h - 108.0], [125.0, h - 34.0], [w * 0.36, h - 8.0], [w * 0.5 - 86.0, h - 16.0]];
    let bot_r = [[w, h - 220.0], [w - 32.0, h - 108.0], [w - 125.0, h - 34.0], [w * 0.64, h - 8.0], [w * 0.5 + 86.0, h - 16.0]];

    o.line([0.0, 0.0], [w, 0.0], 18.0, FRAME_DARK);
    o.line([0.0, h], [w, h], 24.0, FRAME_DARK);
    o.line([0.0, 0.0], [0.0, h], 20.0, FRAME_DARK);
    o.line([w, 0.0], [w, h], 20.0, FRAME_DARK);

    for chain in [&top_l, &top_r, &bot_l, &bot_r] {
        for seg in chain.windows(2) {
            o.line(seg[0], seg[1], 32.0, FRAME_DARK);
        }
    }
    o.line([0.0, 0.0], [64.0, 26.0], 34.0, FRAME_DARK);
    o.line([0.0, 0.0], [22.0, 74.0], 34.0, FRAME_DARK);
    o.line([w, 0.0], [w - 64.0, 26.0], 34.0, FRAME_DARK);
    o.line([w, 0.0], [w - 22.0, 74.0], 34.0, FRAME_DARK);
    o.line([0.0, h], [76.0, h - 26.0], 38.0, FRAME_DARK);
    o.line([0.0, h], [22.0, h - 82.0], 38.0, FRAME_DARK);
    o.line([w, h], [w - 76.0, h - 26.0], 38.0, FRAME_DARK);
    o.line([w, h], [w - 22.0, h - 82.0], 38.0, FRAME_DARK);

    for (chain, dy) in [(&top_l, 15.0_f32), (&top_r, 15.0), (&bot_l, -15.0), (&bot_r, -15.0)] {
        for seg in chain.windows(2) {
            let sx0 = if seg[0][0] < w * 0.5 { 11.0 } else { -11.0 };
            let sx1 = if seg[1][0] < w * 0.5 { 11.0 } else { -11.0 };
            o.line([seg[0][0] + sx0, seg[0][1] + dy], [seg[1][0] + sx1, seg[1][1] + dy], 2.0, FRAME_RIM);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn round_glass(o: &mut Overlay, space: &Space, idx: usize, [cx, cy]: [f32; 2], r: f32, (obj_pos, obj_label): (guns_core::V3, &str)) {
    let ship = space.remote_ship(idx).unwrap_or(&space.pods[idx].ship);
    let scale = r / 80.0;
    o.panel([cx - (r + 10.0 * scale), cy - (r + 10.0 * scale)], [2.0 * (r + 10.0 * scale), 2.0 * (r + 10.0 * scale)], r + 10.0 * scale, FRAME_DARK);
    o.panel([cx - r, cy - r], [2.0 * r, 2.0 * r], r, GLASS_BG);
    o.ring([cx, cy], r + 2.0, 4.5 * scale, BEZEL);
    o.ring([cx, cy], r - 3.0, 1.4, [0.30, 0.36, 0.44, 0.45]);

    for i in 0..12 {
        let a = i as f32 * core::f32::consts::TAU / 12.0;
        let (s, c) = a.sin_cos();
        let inner = if i % 3 == 0 { r - 10.0 * scale } else { r - 6.5 * scale };
        o.line([cx + s * inner, cy - c * inner], [cx + s * (r - 3.0), cy - c * (r - 3.0)], 1.2, [0.45, 0.52, 0.62, 0.5]);
    }

    let speed = ship.vel.length().round() as u32;
    o.figures(&format!("{speed}"), [cx, cy - 14.0 * scale], Align::Middle, 28.0 * scale, WHITE);
    o.figures("M/S", [cx, cy + 2.0 * scale], Align::Middle, 11.0 * scale, QUIET);

    let rock_m = space.rock.field(ship.pos, 0.0).max(0.0);
    let rock_ink = if rock_m < 18.0 { AMBER } else { WHITE };
    o.figures(&format!("ROCK {}", dist_text(rock_m)), [cx, cy + 19.5 * scale], Align::Middle, 12.2 * scale, rock_ink);

    let to_obj = ship.att.unrotate(obj_pos - ship.pos);
    let obj_m = to_obj.length();
    let ahead = to_obj.z >= 0.0;
    let obj_ink = match obj_label {
        "BLUE KEY" => [0.22, 0.72, 1.0, 0.98],
        "GOLD KEY" => [1.0, 0.80, 0.16, 0.98],
        "SHIP BAY" | "MINE RIG" => GREEN,
        "REACTOR" | "EXIT" => if ahead { [1.0, 0.36, 0.18, 0.98] } else { AMBER },
        _ => if ahead { SHIELD_INK } else { AMBER },
    };
    o.figures(&format!("{obj_label} {}", dist_text(obj_m)), [cx, cy + 32.0 * scale], Align::Middle, 9.2 * scale, obj_ink);

    // Objective rim chevron.
    let lat = (to_obj.x * to_obj.x + to_obj.y * to_obj.y).sqrt();
    if lat > 1e-4 {
        let ux = (to_obj.x / lat) as f32;
        let uy = -(to_obj.y / lat) as f32;
        let (px, py) = (-uy, ux);
        let tip = [cx + ux * (r - 4.0), cy + uy * (r - 4.0)];
        let left = [cx + ux * (r - 14.0 * scale) + px * 6.0 * scale, cy + uy * (r - 14.0 * scale) + py * 6.0 * scale];
        let right = [cx + ux * (r - 14.0 * scale) - px * 6.0 * scale, cy + uy * (r - 14.0 * scale) - py * 6.0 * scale];
        o.line(left, tip, 2.5, obj_ink);
        o.line(right, tip, 2.5, obj_ink);
        if ahead {
            o.line(left, right, 2.0, obj_ink);
        }
    }

    // Teammate pod rim diamonds in co-op.
    for (k, mate) in space.pods.iter().enumerate() {
        if k == idx || !mate.alive {
            continue;
        }
        let to_m = ship.att.unrotate(mate.ship.pos - ship.pos);
        let ml = (to_m.x * to_m.x + to_m.y * to_m.y).sqrt();
        if ml > 1e-4 {
            let ux = (to_m.x / ml) as f32;
            let uy = -(to_m.y / ml) as f32;
            let mc = [mate.color[0], mate.color[1], mate.color[2], 0.96];
            let p = [cx + ux * (r - 9.0 * scale), cy + uy * (r - 9.0 * scale)];
            let d = 4.5 * scale;
            o.line([p[0] - d, p[1]], [p[0], p[1] - d], 2.2, mc);
            o.line([p[0], p[1] - d], [p[0] + d, p[1]], 2.2, mc);
            o.line([p[0] + d, p[1]], [p[0], p[1] + d], 2.2, mc);
            o.line([p[0], p[1] + d], [p[0] - d, p[1]], 2.2, mc);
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
