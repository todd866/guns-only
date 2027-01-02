//! Driving instruments, shared route planner, and on-foot exploration map.

use super::Wheels;
use super::Which;
use super::atlas::{COURSES, TRIPS, Trip, clock, SECTIONS, entries, section};
use super::stuck::Stuck;
use super::{cars, lessons};
use super::explore::{FINDS, FUEL_STOPS, LOOKOUTS, MAP_GRID, MapView, TOWNS};
use super::highway;
use crate::sheet;
use crate::glass::Glass;
use crate::hud::{CARD, EDGE, QUIET, SAFE, WHITE};
use crate::teach::sofa::{self, Sofa, Who};
use guns_core::{Device, V3};
use guns_render::guns_world::NEAR_HALF;
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub struct View<'a> {
    pub land: &'a dyn crate::land::Land,
    pub glass: Option<Glass>,
    pub sofa: &'a Sofa,
    pub time: f64,
}

/// Miles an hour in a metre a second.
const MPH: f64 = 2.236_936;
const GOLD: [f32; 4] = [0.96, 0.78, 0.28, 0.95];
const FUEL_GREEN: [f32; 4] = [0.32, 0.84, 0.46, 0.95];
const FUEL_AMBER: [f32; 4] = [0.96, 0.62, 0.18, 0.95];
const FIND_CYAN: [f32; 4] = [0.40, 0.86, 0.94, 0.95];
const EXPLORED_CELL: [f32; 4] = [0.36, 0.46, 0.44, 0.78];
const UNEXPLORED_BG: [f32; 4] = [0.04, 0.06, 0.08, 0.82];
const ROAD_LINE: [f32; 4] = [0.90, 0.88, 0.80, 0.90];

fn scale(glass: Option<Glass>) -> f32 {
    glass.map_or(1.0, |g| (HEIGHT / g.tall.max(1.0) * 0.52).clamp(1.0, 1.75))
}

/// Where a finger taps to get in or out of a car: left, top, right, bottom.
pub fn action_box(wide: f32, glass: Option<Glass>) -> [f32; 4] {
    let k = scale(glass);
    let foot = HEIGHT - glass.map_or(96.0, |g| (g.edges[3] + 6.0) * HEIGHT / g.tall.max(1.0));
    let half = (210.0 * k).min(0.5 * wide - 20.0);
    [0.5 * wide - half, foot - 62.0 * k, 0.5 * wide + half, foot]
}

/// The word in the corner that opens the menu, and the corner round it that a thumb has.
fn menu_word(g: &Glass) -> ([f32; 2], f32) {
    let u = g.unit();
    ([(g.edges[0] + 20.0) * u, (g.edges[1] + 34.0) * u], 14.0 * u)
}

pub fn menu_box(wide: f32, g: &Glass) -> [f32; 4] {
    let ([x, y], size) = menu_word(g);
    [0.0, 0.0, (x + Overlay::text_width("MENU", size) + size).max(0.14 * wide), (y + size).max(0.15 * HEIGHT)]
}

pub(super) fn prompt_strip(o: &mut Overlay, words: &str, [mid, baseline]: [f32; 2], width: f32, h: f32, ink: [f32; 4]) {
    let parts = actions(words);
    let size = h * ((width * 0.87 - 36.0) / actions_width(&parts, h)).min(1.0);
    let wide = actions_width(&parts, size);
    sheet::card(o, [mid - wide * 0.5 - 18.0, baseline - size - 12.0], [wide + 36.0, size + 26.0]);
    draw_actions(o, &parts, [mid - wide * 0.5, baseline], size, ink);
}

// "LB MY CAR   X GAMES": three spaces part the actions, and a key stands first in its own. What is no key is words.
fn actions(words: &str) -> Vec<(&str, &str)> {
    words.split("   ").map(str::trim).filter(|part| !part.is_empty()).map(|part| match part.split_once(' ') {
        Some((on, what)) if matches!(on, "A" | "B" | "X" | "Y" | "L" | "R" | "LB" | "RB" | "LT" | "RT" | "D-PAD" | "MENU"
            | "UP" | "DOWN" | "LEFT" | "RIGHT" | "CLICK" | "PLAY" | "RING"
            | "ENTER" | "SPACE" | "ARROWS" | "G" | "H" | "S" | "W") => (on, what.trim()),
        _ => ("", part),
    }).collect()
}

const BETWEEN: f32 = 1.1;

fn actions_width(parts: &[(&str, &str)], size: f32) -> f32 {
    let caps: f32 = parts.iter().filter(|(on,_)| !on.is_empty()).map(|(on,_)| sheet::cap_width(on,size/26.)+0.4*size).sum();
    caps + parts.iter().map(|(_,what)| Overlay::text_width(what,size)).sum::<f32>() + BETWEEN*size*(parts.len().max(1)-1) as f32
}

// Each key as it is drawn on every other page, and its action beside it in white. Other words have the ink.
fn draw_actions(o: &mut Overlay, parts: &[(&str, &str)], [mut x, baseline]: [f32; 2], size: f32, ink: [f32; 4]) {
    let k = size/26.;
    for &(on, what) in parts {
        if !on.is_empty() { x += sheet::cap(o,[x,baseline-size*0.36-20.*k],k,on,true)+0.4*size; }
        o.text(what,[x,baseline],Align::Left,size,if on.is_empty() { ink } else { WHITE });
        x += Overlay::text_width(what,size)+BETWEEN*size;
    }
}

// Use the same line weight and local coordinates for each small instrument.
fn glyph(o: &mut Overlay, [x,y]: [f32;2], k: f32, ink: [f32;4], points: &[[f32;2]]) {
    let at = |[u,v]: [f32;2]| [x+u*k,y+v*k];
    for pair in points.windows(2) { o.line(at(pair[0]),at(pair[1]),3.5*k,ink); }
}

fn tank_key(o:&mut Overlay,device:Device,[x,y]:[f32;2]) {
    let chord: &[&str] = match device {
        Device::Keyboard => &["T"],
        Device::Remote => &["LEFT", "PLAY"],
        Device::Pad => &["LT", "Y"],
        _ => return,
    };
    let caps = chord.iter().map(|on| sheet::cap_width(on,0.9)).sum::<f32>()+24.*(chord.len()-1) as f32;
    let mut left = x-caps-64.;
    sheet::card(o, [left-10.,y-24.], [x-left+20.,48.]);
    for (n,on) in chord.iter().enumerate() {
        if n>0 { o.text("+",[left+12.,y+8.],Align::Middle,21.,WHITE); left += 24.; }
        left += sheet::cap(o,[left,y-18.],0.9,on,true);
    }
    glyph(o,[x-27.,y],1.,GOLD,&[[-17.,3.],[14.,3.],[9.,11.],[-12.,11.],[-17.,3.]]);
    glyph(o,[x-27.,y],1.,GOLD,&[[-10.,3.],[-7.,-6.],[5.,-6.],[10.,3.]]);
    glyph(o,[x-27.,y],1.,GOLD,&[[6.,-4.],[22.,-10.]]);
}

// Parked controls sit above the side window in the rally cockpit.
// Keep the upper right clear for the rear-view mirror.
fn parked_edge(w: &Wheels, right: f32) -> f32 {
    if w.panes()==1 && w.inside && w.which==super::Which::Rally && w.craft().is_none() {
        SAFE+124.
    } else { right }
}

// Keep the join instruction on the opening view until a second seat exists.
// The same button on the current controller is already the car door.
fn base_join(o: &mut Overlay) {
    // The opening controller diagram owns the upper right. Stack the join
    // controls with the other actions on displays too narrow for two columns.
    let side = o.width>=1560.;
    let span = if side { o.width*0.47-SAFE } else { o.width*0.87 };
    let keys = actions("A PAD   CLICK REMOTE");
    let size = 26_f32.min((span-36.)/actions_width(&keys,1.));
    let width = actions_width(&keys,size)+36.;
    let x = if side { SAFE } else { (o.width-width)*0.5 };
    let top = if side { 86. } else { HEIGHT-250.-2.*size-52. };
    sheet::card(o, [x,top], [width,2.*size+52.]);
    o.text("P2 JOIN",[x+18.,top+12.+size],Align::Left,size,GOLD);
    draw_actions(o,&keys,[x+18.,top+33.+2.*size],size,WHITE);
}

fn map_icon(o: &mut Overlay, at: [f32;2], k: f32) {
    glyph(o,at,k,WHITE,&[[-18.,-10.],[-6.,-15.],[6.,-10.],[18.,-15.],[18.,10.],
        [6.,15.],[-6.,10.],[-18.,15.],[-18.,-10.]]);
    glyph(o,at,k,WHITE,&[[-6.,-15.],[-6.,10.]]);
    glyph(o,at,k,WHITE,&[[6.,-10.],[6.,15.]]);
}

fn car_icon(o: &mut Overlay, at: [f32;2]) { car_mark(o,at,1.); }

fn car_mark(o: &mut Overlay, at: [f32;2], k: f32) {
    glyph(o,at,k,WHITE,&[[-17.,8.],[-17.,-2.],[-11.,-12.],[11.,-12.],[17.,-2.],[17.,8.],[-17.,8.]]);
    glyph(o,at,k,WHITE,&[[-16.,-2.],[16.,-2.]]);
    for x in [-12.,12.] {
        glyph(o,at,k,WHITE,&[[x,8.],[x,13.]]);
        glyph(o,at,k,WHITE,&[[x-2.,3.],[x+2.,3.]]);
    }
}

fn jet_mark(o: &mut Overlay, at: [f32;2], k: f32) {
    glyph(o,at,k,WHITE,&[[0.,-16.],[0.,14.]]);
    glyph(o,at,k,WHITE,&[[-17.,4.],[0.,-6.],[17.,4.]]);
    glyph(o,at,k,WHITE,&[[-7.,14.],[0.,10.],[7.,14.]]);
}

fn invite_driver(o: &mut Overlay, edge: f32) {
    let x = edge-64.;
    let at = [x,122.];
    sheet::pill(o, [x-36.,96.], [100.,52.]);
    glyph(o,at,1.,WHITE,&[[-13.,-13.],[13.,-13.],[20.,-8.],[24.,12.],[18.,15.],[10.,7.],
        [-10.,7.],[-18.,15.],[-24.,12.],[-20.,-8.],[-13.,-13.]]);
    glyph(o,at,1.,WHITE,&[[-15.,-3.],[-5.,-3.]]);
    glyph(o,at,1.,WHITE,&[[-10.,-8.],[-10.,2.]]);
    o.ring([x+11.,119.],3.,3.,WHITE);
    glyph(o,at,1.,GOLD,&[[34.,0.],[54.,0.]]);
    glyph(o,at,1.,GOLD,&[[44.,-10.],[44.,10.]]);
}

/// One driver, at `seat`: what is in hand, and what there is to show them.
fn driver(w: &Wheels, seat: usize) -> Option<(Device, Which, &cars::Strip, &lessons::Lessons, &Stuck)> {
    let (device, which, strip, learned, stuck, jet) = if seat == 0 {
        (w.device, w.which, &w.cars, &w.lessons, &w.stuck, w.jet_for(0))
    } else {
        let c = w.companion()?;
        (c.device, c.which, &c.cars, &c.lessons, &c.stuck, w.jet_for(1))
    };
    let free = !w.is_walking() && w.craft().is_none() && jet.is_none() && w.explore.kart.is_none() && w.winter.is_none()
        && (seat == 0 || w.companion().is_some_and(|c| c.person().is_none()));
    // Somebody who has put the controller down is asked back at the foot, and shown nothing else there.
    let here = w.companion().is_none() || w.world.as_ref().is_none_or(|world| world.games.connected[seat]);
    (free && here && w.pad_hint(seat).is_none()).then_some((device, which, strip, learned, stuck))
}

/// The band one driver's picture fills: left, top, right and bottom.
fn band(o: &Overlay, panes: usize, seat: usize) -> [f32; 4] {
    let [x, y, width, height] = guns_render::panes::cut((o.width as u32, HEIGHT as u32), panes)[seat];
    [x as f32, y as f32, (x + width) as f32, (y + height) as f32]
}

/// One line with the cap: BACK ON THE ROAD, for whoever has been stuck off the road for three seconds. It stands at the
/// foot of the picture, where the strip of cars stands, and never over the car or the road ahead: while the strip or a
/// strip of cars is there, it waits. Gives where it was drawn, if it was.
fn back_on_the_road(o: &mut Overlay, w: &Wheels, seat: usize, [left, _, right, bottom]: [f32; 4], device: Device, glass: Option<&Glass>) -> Option<[f32; 4]> {
    // On glass it has the row of the button to get out, which stands to its left then.
    let row = glass.filter(|_| seat == 0 && w.panes() == 1).map(|g| road_row(o.width, *g, way_out_beside(w)));
    let k = row.map_or(if bottom < HEIGHT - 1.0 { 0.74 } else { 1.0 }, |(_, _, k)| k);
    let (on, cross) = Stuck::cap(device);
    let (word, size) = ("BACK ON THE ROAD", 26.0 * k);
    let key = if on.is_empty() { 0.0 } else { crate::sheet::cap_width(on, k) + 12.0 * k };
    let wide = key + Overlay::text_width(word, size) + 36.0 * k;
    let box_ = row.map_or_else(|| {
        let at = [left + ((right - left) - wide).max(0.0) * 0.5, bottom - 56.0 * k];
        [at[0], at[1], at[0] + wide, at[1] + 48.0 * k]
    }, |(_, line, _)| line);
    if !o.is_clear(box_) {
        if glass.is_some() && seat == 0 {
            w.road_cap.set([0.0; 4]);
        }
        return None;
    }
    let (at, tall) = ([box_[0], box_[1]], box_[3] - box_[1]);
    sheet::card(o, at, [box_[2] - box_[0], tall]);
    if !on.is_empty() {
        crate::sheet::cap(o, [at[0] + 12.0 * k, at[1] + 4.0 * k], k, on, cross);
    }
    o.text(word, [at[0] + key + 18.0 * k, at[1] + 0.5 * tall + 10.0 * k], Align::Left, size, WHITE);
    // A thumb has the line itself.
    if glass.is_some() && seat == 0 {
        w.road_cap.set(box_);
    }
    Some(box_)
}

/// On glass: where the button to get out is, if it stands there too, where BACK ON THE ROAD is, and how large both are.
fn road_row(wide: f32, glass: Glass, door: bool) -> ([f32; 4], [f32; 4], f32) {
    let [_, top, _, foot] = action_box(wide, Some(glass));
    let line = |k: f32| Overlay::text_width("BACK ON THE ROAD", 26.0 * k) + 36.0 * k;
    let (side, gap) = if door { (foot - top, 10.0) } else { (0.0, 0.0) };
    let k = scale(Some(glass)).min((wide - 40.0 - side - gap) / line(1.0));
    let left = 0.5 * (wide - side - gap - line(k));
    ([left, top, left + side, foot], [left + side + gap, top, left + side + gap + line(k), foot], k)
}

/// On glass the button to get out is as wide as a thumb likes, unless the way back to the road needs the same row.
fn way_out_beside(w: &Wheels) -> bool {
    w.device == Device::Touch && w.stuck.line() && !w.cars.shown() && w.prompt().is_some() && w.car.vel.length() < 0.6 && driver(w, 0).is_some()
}

fn draw_fire_hud(o: &mut Overlay, w: &Wheels, land: &dyn crate::land::Land, glass: Option<Glass>) {
    let panes = w.panes();
    let cuts = guns_render::panes::cut((o.width as u32, HEIGHT as u32), panes);
    let supplier = crate::blaze::engine::fight::supply_seat(w);
    let fill = supplier.map_or(1.0, |s| w.fire_rig[s].fill()) as f32;

    for pane in 0..panes {
        let [px, py, pw, ph] = cuts[pane];
        let (left, top, width, height) = (px as f32, py as f32, pw as f32, ph as f32);
        let right = left + width;
        let bottom = top + height;

        // 1. Soft landing ring on the ground or wall showing where the water lands.
        if let Some(aim_at) = w.fire_duty.aim_ring(pane) {
            let cam = w.camera_for(pane, land);
            let aspect = f64::from(width / height.max(1.0));
            if let Some((nx, ny)) = cam.project(aspect, aim_at)
                && nx.abs() <= 1.0 && ny.abs() <= 1.0
            {
                let sx = left + (nx as f32 + 1.0) * 0.5 * width;
                let sy = top + (1.0 - ny as f32) * 0.5 * height;
                let dist = (aim_at - cam.eye).length().clamp(4.0, 65.0) as f32;
                let rad = (340.0 / dist).clamp(11.0, 34.0);
                let spraying = w.fire_duty.seats[pane].spraying;
                let ring_col = if spraying {
                    [0.62, 0.94, 1.0, 0.78]
                } else {
                    [0.72, 0.92, 1.0, 0.52]
                };
                o.ring([sx, sy], rad, 3.2, ring_col);
                o.ring([sx, sy], rad * 0.35, 2.0, [0.90, 0.97, 1.0, 0.45]);
            }
        }

        // 2. Little water tank gauge: the ONLY extra thing on screen, and ONLY while at the fire or refilling.
        if w.fire_duty.show_gauge(pane) {
            let k = if height < HEIGHT - 1.0 { 0.76 } else { 1.0 };
            let bar_w = 128.0 * k;
            let bar_h = 12.0 * k;
            let pad = 12.0 * k;
            let card_w = bar_w + 34.0 * k;
            let card_h = bar_h + 2.0 * pad;
            let margin = glass.map_or(SAFE, |g| (g.edges[2] + 12.0) * HEIGHT / g.tall.max(1.0));
            let cx = right - margin - card_w;
            // Sits cleanly above the speedometer circle (bottom - 260) so it never overlaps any dial.
            let cy = bottom - if height < HEIGHT - 1.0 { 224.0 } else { 290.0 } * k;
            let box_ = [cx, cy, cx + card_w, cy + card_h];
            if o.is_clear(box_) {
                sheet::card(o, [cx, cy], [card_w, card_h]);
                // Small water droplet glyph on the left of the bar
                let gx = cx + 14.0 * k;
                let gy = cy + card_h * 0.5;
                let drop_col = if fill < 0.15 { FUEL_AMBER } else { FIND_CYAN };
                o.ring([gx, gy + 2.0 * k], 4.5 * k, 3.0 * k, drop_col);
                o.line([gx, gy - 6.0 * k], [gx - 3.5 * k, gy + 1.0 * k], 2.5 * k, drop_col);
                o.line([gx, gy - 6.0 * k], [gx + 3.5 * k, gy + 1.0 * k], 2.5 * k, drop_col);
                // Track + fill
                let bx = cx + 26.0 * k;
                let by = cy + pad;
                o.panel([bx, by], [bar_w, bar_h], bar_h * 0.5, [0.06, 0.10, 0.14, 0.90]);
                if fill > 0.005 {
                    o.panel([bx, by], [(bar_w * fill).max(bar_h * 0.5), bar_h], bar_h * 0.5, drop_col);
                }
            }
        }

        // 3. One-shot water control hint, shown once in a player's life when first arriving at a fire.
        if pane == 0 && w.fire_duty.hint_left > 0.0 && !w.fire_duty.taught_water {
            let k = if height < HEIGHT - 1.0 { 0.74 } else { 1.0 };
            let (cap_lbl, word) = crate::blaze::engine::fight::hint_line(w.device);
            let size = 24.0 * k;
            let key_w = sheet::cap_width(cap_lbl, k) + 12.0 * k;
            let total_w = key_w + Overlay::text_width(word, size) + 32.0 * k;
            let h = 46.0 * k;
            let hx = left + (width - total_w) * 0.5;
            let hy = bottom - 68.0 * k;
            let hbox = [hx, hy, hx + total_w, hy + h];
            if o.is_clear(hbox) {
                sheet::card(o, [hx, hy], [total_w, h]);
                sheet::cap(o, [hx + 12.0 * k, hy + 4.0 * k], k, cap_lbl, false);
                o.text(word, [hx + key_w + 14.0 * k, hy + h * 0.5 + 9.0 * k], Align::Left, size, WHITE);
            }
        }

        // 4. Three-second end of a fire when saved: the thank-you and the one line of result, as every way of
        // fighting a fire ends (see `blaze::journey`).
        let k = if height < HEIGHT - 1.0 { 0.76 } else { 1.0 };
        if pane == 0
            && let Some(line) = w.fire_duty.end_line()
        {
            let wide = Overlay::text_width(&line, 26.0 * k) + 48.0 * k;
            let hy = top + 72.0 * k;
            let hbox = [left + (width - wide) * 0.5, hy, left + (width + wide) * 0.5, hy + 96.0 * k];
            if o.is_clear(hbox) {
                crate::blaze::journey::draw_end(o, left + width * 0.5, hy, k, &line);
            }
        } else if w.fire_duty.was_at_fire || w.fire_duty.show_gauge(pane) {
            // 5. The small bar of what still burns, the same at every fire.
            let wide = 150.0 * k;
            let at = [left + (width - wide) * 0.5 + 15.0 * k, top + 40.0 * k];
            if w.fire_duty.end_left <= 0.0 && w.fire_duty.active_at.is_some() && o.is_clear([at[0] - 30.0 * k, at[1] - 8.0 * k, at[0] + wide + 10.0 * k, at[1] + 20.0 * k]) {
                crate::blaze::journey::draw_bar(o, at, wide, k, w.fire_duty.burning);
            }
        }
        // 6. A call on the radio while driving: one line, for as long as it waits for an answer.
        if pane == 0 && w.fire_duty.call_left > 0.0 && !w.fire_duty.was_at_fire && w.fire_duty.active_at.is_some() {
            let line = crate::blaze::journey::call(crate::blaze::Site::Shed);
            let size = 24.0 * k;
            let wide = Overlay::text_width(line, size) + Overlay::text_width("RADIO", size) + 64.0 * k;
            let h = 46.0 * k;
            let hx = left + (width - wide) * 0.5;
            let hy = top + 96.0 * k;
            if o.is_clear([hx, hy, hx + wide, hy + h]) {
                sheet::card(o, [hx, hy], [wide, h]);
                let rx = hx + 18.0 * k;
                o.text("RADIO", [rx, hy + h * 0.5 + 8.0 * k], Align::Left, size, [1.0, 0.62, 0.16, 1.0]);
                o.text(line, [rx + Overlay::text_width("RADIO", size) + 22.0 * k, hy + h * 0.5 + 8.0 * k], Align::Left, size, WHITE);
            }
        }
    }
}

/// What each driver is told while driving: the two caps in the corner, as [`lessons`] has them; the strip of cars while it
/// shows; else the one thing worth saying now, if any; and BACK ON THE ROAD when they are stuck. Each pane has its own.
fn drivers(o: &mut Overlay, w: &Wheels, glass: Option<Glass>) {
    for seat in 0..w.panes() {
        let Some((device, which, strip, learned, stuck)) = driver(w, seat) else { continue };
        if asked(w, seat) { continue }
        let band = band(o, w.panes(), seat);
        let k = if band[3] < HEIGHT - 1.0 { 0.74 } else { 1.0 };
        // On glass the pedals have their own columns, and the strips keep to the middle.
        // Two in one picture have no map or speed at the foot.
        let dials = if glass.is_some() { 0.0 } else if w.panes() > 1 { 40.0 } else { 330.0 * k };
        if w.strip.steering(seat).is_some() && !strip.shown() { continue }
        if strip.shown() {
            let layout = cars::draw_strip(o, band, dials, glass.is_some(), device, which, strip);
            if seat == 0 {
                w.strip_at.set(Some(layout));
            }
        } else if stuck.line() {
            // The way back to the road comes before a lesson.
            back_on_the_road(o, w, seat, band, device, glass.as_ref());
        } else if which != Which::Snowmobile {
            lessons::draw(o, band, dials, glass.is_some(), learned, device);
        }
        if let Some(g) = &glass {
            if seat == 0 {
                let right = o.width - (g.edges[2] + 10.0) * g.unit();
                let top = (g.edges[1] + 6.0) * g.unit();
                let boxes = cars::corner(o, [right, top], cars::glass_k(g.unit()), device, false);
                w.car_cap.set(boxes[0]);
            }
        } else {
            // From the rally car's seat the top right is the mirror's, and the corner is a narrow place at the top left.
            let narrow = seat == 0 && w.inside && w.which == Which::Rally;
            let edge = if narrow { parked_edge(w, band[2]) } else { band[2] - SAFE * k };
            let (there, from) = (learned.caps(device), o.mark());
            if there > 0.0 {
                cars::corner(o, [edge, band[1] + 22.0 * k], k, device, narrow);
                o.fade_since(from, there);
            }
        }
    }
}

fn camera_mark(o: &mut Overlay, at: [f32;2], k: f32) {
    glyph(o,at,k,WHITE,&[[-15.,10.],[-15.,-8.],[-7.,-8.],[-5.,-12.],[5.,-12.],
        [7.,-8.],[15.,-8.],[15.,10.],[-15.,10.]]);
    o.ring([at[0],at[1]+k],5.*k,2.5*k,WHITE);
}

// Keep seat identity at the edge. Only a missing controller needs
// the full row, and its owner can still see the other player moving.
fn mixed_seat(o: &mut Overlay, [left,top,width]: [f32;3], seat: usize, flying: bool, remote: bool, afloat: bool, lost: Option<&str>) {
    let ink = crate::crew::page::COLOURS[seat];
    if let Some(hint) = lost {
        prompt_strip(o,&format!("P{}   {hint}",seat+1),[left+width*0.5,top+82.],width,25.,ink);
        return;
    }
    let inset = SAFE.min(((width-380.)*0.5).max(8.));
    let x = left+inset;
    let y = top+56.;
    sheet::card(o, [x,y-24.], [92.,48.]);
    o.text(if seat==0 { "P1" } else { "P2" },[x+25.,y+9.],Align::Middle,22.,ink);
    if !flying {
        if afloat {
            let at = [x+65.,y];
            glyph(o,at,1.,WHITE,&[[-17.,-3.],[17.,-3.],[9.,7.],[-10.,7.],[-17.,-3.]]);
            glyph(o,at,1.,WHITE,&[[-8.,-3.],[-8.,-12.],[4.,-12.],[9.,-3.]]);
            glyph(o,at,1.,WHITE,&[[-15.,13.],[15.,13.]]);
        } else { car_icon(o,[x+65.,y]); }
        return;
    }
    jet_mark(o,[x+65.,y],1.);
    let right = left+width-inset;
    let span = if remote || width<398. { 88. } else { 270. };
    sheet::card(o, [right-span,y-24.], [span,48.]);
    let at = [right-62.,y];
    glyph(o,at,1.,ink,&[[0.,12.],[0.,-12.]]);
    glyph(o,at,1.,ink,&[[-10.,-2.],[0.,-12.],[10.,-2.]]);
    car_icon(o,[right-26.,y]);
    if !remote && width>=398. {
        o.text("R3",[right-242.,y+8.],Align::Middle,20.,ink);
        camera_mark(o,[right-202.,y],1.);
        o.text("LB",[right-152.,y+8.],Align::Middle,20.,ink);
        for sign in [-1.,1.] {
            glyph(o,[right-112.,y],1.,WHITE,&[[sign*14.,-10.],[sign*4.,0.],[sign*14.,10.]]);
        }
    }
}

fn exit_prompt(o: &mut Overlay, device: Device, glass: Option<Glass>, right: f32, place: Option<&str>, beside: bool) {
    let (at,k) = if glass.is_some() || device == Device::Touch {
        let [x,y,r,b] = glass.filter(|_| beside).map_or_else(|| action_box(o.width,glass), |g| road_row(o.width,g,true).0);
        sheet::card(o, [x,y], [r-x,b-y]);
        ([(x+r)*0.5,(y+b)*0.5],scale(glass))
    } else {
        let x = right-50.;
        // A place says its name on the same button, to the left, so that the marks stay in their column.
        let wide = place.map_or(0.,|name| Overlay::text_width(name,NAMED)+34.);
        sheet::pill(o, [x-50.-wide,166.], [100.+wide,52.]);
        if let Some(name) = place { o.text(name,[x-46.,200.],Align::Right,NAMED,WHITE); }
        match device {
            Device::Pad => {
                o.ring([x-22.,192.],15.,2.5,GOLD);
                o.text("A",[x-22.,199.],Align::Middle,19.,GOLD);
            }
            Device::Remote => {
                glyph(o,[x,192.],1.,GOLD,&[[-22.,12.],[-22.,-12.]]);
                glyph(o,[x,192.],1.,GOLD,&[[-32.,-2.],[-22.,-12.],[-12.,-2.]]);
            }
            _ => {
                glyph(o,[x,192.],1.,GOLD,&[[-10.,-10.],[-10.,3.],[-35.,3.]]);
                glyph(o,[x,192.],1.,GOLD,&[[-27.,-5.],[-35.,3.],[-27.,11.]]);
            }
        }
        ([x+18.,192.],1.)
    };
    match place {
        Some(crate::words::TANDEM) => { sheet::icon(o,sheet::Icon::Helicopter,[at[0]-20.*k,at[1]-20.*k],40.*k,WHITE); }
        Some(_) => hill(o,at,k),
        None => door(o,at,k),
    }
}

/// How large the name of a place is on its button.
const NAMED: f32 = 23.;

/// A snowy hill, for a place to ski.
fn hill(o: &mut Overlay, at: [f32;2], k: f32) {
    glyph(o,at,k,WHITE,&[[-19.,13.],[-5.,-13.],[3.,1.],[8.,-6.],[19.,13.],[-19.,13.]]);
    glyph(o,at,k,WHITE,&[[-10.,-4.],[-5.,0.],[-1.,-5.]]);
}

fn hill_mark(o: &mut Overlay, at: [f32;2], k: f32) {
    o.panel([at[0]-15.*k,at[1]-15.*k],[30.*k;2],15.*k,[0.02,0.17,0.40,0.96]);
    hill(o,[at[0],at[1]-k],0.62*k);
}

fn door(o: &mut Overlay, at: [f32;2], k: f32) {
    glyph(o,at,k,WHITE,&[[4.,-7.],[4.,-15.],[-16.,-15.],[-16.,15.],[4.,15.],[4.,7.]]);
    glyph(o,at,k,WHITE,&[[-7.,0.],[19.,0.]]);
    glyph(o,at,k,WHITE,&[[10.,-9.],[19.,0.],[10.,9.]]);
}

fn walking_controls(device: Device) -> &'static str {
    match device {
        Device::Remote => "RING MOVE",
        Device::Keyboard => "ARROWS MOVE",
        _ => "L MOVE   R LOOK",
    }
}


pub fn draw(o: &mut Overlay, w: &Wheels, v: &View) {
    driving_overlay(o,w,v);
    for seat in 0..w.panes() {
        if w.whiteout(seat) {
            let [x,y,r,b]=band(o,w.panes(),seat);
            o.panel([x,y],[r-x,b-y],0.,[0.91,0.96,1.,1.]);
        }
    }
}

fn driving_overlay(o: &mut Overlay, w: &Wheels, v: &View) {
    if w.explore.fade_in > 0. { o.panel([0.;2],[o.width,HEIGHT],0.,[0.,0.,0.,(w.explore.fade_in/0.35) as f32]); }
    if w.pickup.is_some() {
        if w.pickup_ready() {
            crate::dogfight::page::ask(o, "GET IN", w.device);
        }
        return;
    }
    if let Some(m) = &w.marines { return m.hud(o,w,v.land); }
    if w.is_open_world() && w.explore.map_view == MapView::Full && !w.is_walking() {
        if let Some(page) = &w.explore.places { return super::places::draw(o,w,page); }
        road_book(o, w);
        return;
    }
    let mut racing = false;
    for seat in 0..w.panes().min(2) {
        let [left,top,right,bottom] = band(o,w.panes(),seat);
        let k = ((right-left)/640.).min((bottom-top)/720.).min(1.);
        if w.sled_star(seat) && (if seat==0 {w.which}else{w.companion().map_or(Which::Truck,|c|c.which)})==Which::Snowmobile {
            sheet::icon(o,sheet::Icon::GoldStar,[left+48.*k,top+96.*k],44.*k,GOLD);
        }
        racing |= w.kart_card(seat,o,[left+42.*k,top+44.*k],k);
        racing |= w.derby_overlay(seat,o,[left,top,right,bottom],k);
    }
    if racing { return }
    // A staged driver watches the lamps. Keep the other pane usable even if only one driver has stopped.
    for seat in 0..w.panes() {
        if let Some((time,best)) = w.strip_time(seat) {
            let [left,top,right,bottom] = band(o,w.panes(),seat);
            let k = ((right-left)/510.).min((bottom-top)/720.).min(1.);
            crate::sheet::strip_time(o,[(left+right)*0.5,top+86.*k],k,time,best);
        }
    }
    if w.panes() == 1 && w.strip.steering(0).is_some() && !w.cars.shown() && w.pad_hint(0).is_none() {
        return;
    }
    // During a flyover each pane follows the traveller, not the parked car.
    if w.jet_for(0).is_some() && w.jet_for(1).is_some() {
        for pane in 0..2 { instruments(o, w, pane, v.glass); }
        return;
    }
    if let Some(pilot) = w.pilot_seat() {
        let seat = 1 - pilot;
        let [x,y,width,height] = guns_render::panes::cut((o.width as u32, HEIGHT as u32), 2)[seat];
        let mid = x as f32 + width as f32*0.5;
        let ink = crate::crew::page::COLOURS[seat];
        let ground = w.companion();
        let walking = ground.map_or_else(||w.is_walking(), |c| c.person().is_some());
        let device = ground.map_or(w.device, |c| c.device);
        if walking {
            let from = o.mark();
            let title = format!("P{}   {}", seat+1, walking_controls(device));
            prompt_strip(o, &title, [mid,y as f32+82.], width as f32, 25., ink);
            let car = if seat == 0 { w.prompt() } else { w.second_prompt() };
            let hint = w.hint(seat, device, true, car);
            if !hint.is_empty() {
                prompt_strip(o, &hint, [mid,(y+height) as f32-72.], width as f32, 30., ink);
            }
            let delta = w.frame_for(pilot).player.pos - w.traveller(seat).player.pos;
            let connected = w.world.as_ref().unwrap().games.connected;
            if super::together::show_partner(connected, true, false, false) && delta.flat().length() >= 15. {
                let forward = w.camera_for(seat, v.land).att.forward();
                partner(o, [mid,y as f32+148.], pilot, delta.length(), bearing(delta,forward), width as f32, None);
            }
            o.shade_since(from, EDGE);
            instruments(o, w, pilot, v.glass);
            return;
        }
        if let Some(c) = ground {
            for pane in 0..2 { instruments(o, w, pane, v.glass); }
            if w.pad_hint(seat).is_none() && c.car.vel.length() < 0.6 && v.glass.is_none() {
                let mut hint = w.hint(seat, device, false, Some("GET OUT"));
                if device == Device::Pad { hint.push_str("   B JET"); }
                prompt_strip(o, &hint, [mid,y as f32+148.], width as f32, 25., ink);
            }
            return;
        }
    }
    if w.panes() == 2 && w.wingman().is_none() {
        let gauges = w.craft().is_some() || w.explore.navigation.is_some() || w.explore.second_route.is_some()
            || w.pass_arrivals().is_some()
            || w.explore.sprint.is_some() || w.explore.rival.is_some() || w.explore.finish.iter().any(Option::is_some);
        draw_split(o, w, gauges, v.land);
        if !gauges {
            for seat in 0..2 {
                if w.stages.star[seat]>0 { super::stages::plate(o,w,seat,v.glass); }
            }
        }
        if !w.explore.sprint.is_none() { return; }
        drivers(o, w, v.glass);
        if gauges {
            // Only the parked driver's own Games footer replaces their dials.
            let games = &w.world.as_ref().unwrap().games;
            if games.list(0).is_none() && !w.is_walking() { instruments(o, w, 0, v.glass); }
            if games.list(1).is_none() && w.companion().is_some_and(|c| c.person().is_none()) {
                instruments(o, w, 1, v.glass);
            }
        }
        return;
    }
    if w.is_open_world() && (!w.is_walking() || w.panes() == 2) {
        for pane in 0..w.panes() { instruments(o, w, pane, v.glass); }
        if let Some(g) = &v.glass {
            let (at, size) = if w.panes() == 1 { menu_word(g) } else { ([160.0, 80.0], 28.0) };
            o.text("MENU", at, Align::Left, size, WHITE);
        }
        if let Some(n) = &w.explore.notice && (!w.inside || !n.detail.is_empty() && w.car.speed().abs()<1.) && w.explore.sprint.is_none() && w.panes() == 1 && chase_notice(n) {
            let m = o.mark();
            // On glass the strips lie along the top, and the name of the place goes under them.
            let strips = v.glass.is_some() && driver(w, 0).is_some_and(|(_, _, strip, learned, _)| strip.shown() || learned.said().is_some());
            let y = if !strips { 76. } else if o.width < HEIGHT { 342. } else { 236. };
            o.text(&n.title,[o.width*0.5,y],Align::Middle,20.0,WHITE);
            o.shade_since(m,EDGE);
        }
        // Only the reconnect prompt is actionable while the driver's pad is missing.
        if w.wingman().is_some() && w.pad_hint(0).is_some() { return; }
        // In the air/ground pair, the vehicle action belongs to the first viewport.
        let first_action = |wide: f32| {
            let [x,y,width,height] = guns_render::panes::cut((wide as u32, HEIGHT as u32), 2)[0];
            (x as f32 + width as f32 * 0.5, (y + height) as f32 - 100.0)
        };
        if w.craft().is_some() && (w.device==Device::Touch || w.frame().player.vel.length() < 0.8) {
            let label = match w.device { Device::Touch => "RETURN TO CAR", Device::Pad => "Y RETURN TO CAR",
                Device::Remote => "UP RETURN TO CAR", _ => "X RETURN TO CAR" };
            let [x,y,r,b] = action_box(o.width,v.glass);
            let (mid, y) = if w.panes() == 2 { first_action(o.width) } else { ((x+r)*0.5, y) };
            let h = if w.panes() == 2 { 52.0 } else { b-y };
            sheet::card(o, [mid-196.0,y], [392.0,h]);
            let label = actions(label);
            draw_actions(o,&label,[mid-actions_width(&label,23.)*0.5,y+h*0.5+9.],23.,WHITE);
        }
        if let Some((_,label))=w.sled_swap(0) {
            let [x,y,r,b]=action_box(o.width,v.glass);
            let cap=match w.device {Device::Remote=>"UP",Device::Touch=>"TAP",Device::Pad=>"A",_=>"ENTER"};
            sheet::keys(o,(x+r)*0.5,(y+b)*0.5,r-x,1.3,&[(cap,label)]);
            return
        }
        if w.prompt().is_some() && w.car.vel.length() < 0.6 {
            let right = if w.panes()==2 {
                let [x,_,width,_] = guns_render::panes::cut((o.width as u32, HEIGHT as u32),2)[0];
                (x+width) as f32-SAFE
            } else { o.width-SAFE };
            let place = Some(w.way_out(0)).filter(|name| *name != "GET OUT");
            exit_prompt(o,w.device,v.glass,parked_edge(w,right),place,w.panes()==1 && way_out_beside(w));
        }
        // Last, so that a strip lies over the button to get out while it shows: a thumb on it asks for a car, not the door.
        if w.explore.sprint.is_none() { drivers(o, w, v.glass); }
        draw_fire_hud(o, w, v.land, v.glass);
        return;
    }
    let k = scale(v.glass);
    if w.is_open_world() && v.glass.is_none() {
        if w.at_base() { base_join(o); } else { invite_driver(o,o.width-SAFE); }
        if w.at_base() {
            tank_key(o,w.device,[o.width-SAFE,260.]);
            let prompt = match w.device {
                Device::Remote => "PLAY FLY",
                Device::Keyboard => "G FLY",
                Device::Pad => "X FLY   Y HATCHER PASS 4X4",
                _ => "X FLY",
            };
            prompt_strip(o,prompt,[o.width*0.5,HEIGHT-177.],o.width,26.,GOLD);
        }
    }
    let edges = v.glass.map_or([SAFE, 60.0], |g| {
        let p = HEIGHT / g.tall.max(1.0);
        [(g.edges[2] + 20.0) * p, (g.edges[3] + 24.0) * p]
    });
    let from = o.mark();
    if let Some(g) = &v.glass {
        let (at, size) = menu_word(g);
        o.text("MENU", at, Align::Left, size, WHITE);
    }

    // Speedometer and fuel gauge.
    if !w.inside && !w.is_walking() {
        let right = o.width - edges[0];
        let foot = HEIGHT - edges[1] - if v.glass.is_some() { 110.0 * k } else { 0.0 };
        let speed = (w.car.vel.length() * MPH).round();
        o.text(&format!("{speed:.0}"), [right - 62.0 * k, foot], Align::Right, 46.0 * k, WHITE);
        o.text(if w.hands.back { "MPH  R" } else { "MPH" }, [right - 52.0 * k, foot], Align::Left, 17.0 * k, QUIET);
    }
    o.shade_since(from, EDGE);

    // Discovery / lookout / town / refuel banner, placed cleanly below any sofa coaching card.
    let full_map = w.is_open_world() && w.explore.map_view == MapView::Full;
    if w.is_open_world() && !full_map && let Some(n) = &w.explore.notice {
        let mid = o.width * 0.5;
        let top = if v.glass.is_some() { 370.0 } else { 228.0 };
        let w_title = Overlay::text_width(&n.title, 21.0 * k);
        let w_detail = Overlay::text_width(&n.detail, 13.5 * k);
        let box_w = w_title.max(w_detail) + 44.0 * k;
        sheet::card(o, [mid - 0.5 * box_w, top], [box_w, 58.0 * k]);
        o.text(&n.title, [mid, top + 24.0 * k], Align::Middle, 21.0 * k, GOLD);
        o.text(&n.detail, [mid, top + 46.0 * k], Align::Middle, 13.5 * k, WHITE);
    }

    // Exploration fog-of-war map: Mini sits bottom-left above the radio strip (always clear of top overlays).
    if w.is_open_world() {
        let foot = HEIGHT - edges[1] - if v.glass.is_some() { 110.0 * k } else { 0.0 };
        match w.explore.map_view {
            // On foot it is the same round map as at the wheel.
            MapView::Mini if w.is_walking() => instruments(o, w, 0, v.glass),
            MapView::Mini => draw_map(o, w, [edges[0], foot - 224.0 * k], 188.0 * k, false, k),
            MapView::Full => {
                let side = (HEIGHT * 0.68).min(o.width * 0.60);
                draw_map(o, w, [0.5 * (o.width - side), 0.5 * (HEIGHT - side) - 24.0], side, true, k);
            }
            MapView::Off => {}
        }
    }

    if !full_map && let Some(prompt) = w.prompt() {
        let button = match (w.device, w.is_walking()) {
            (Device::Pad, _) => "A",
            (Device::Remote, true) => "CLICK",
            (Device::Remote, false) => "UP",
            (Device::Touch, _) => "",
            _ => "ENTER",
        };
        let parts = [(button,prompt)];
        let box_ = action_box(o.width, v.glass);
        let size = (28.0 * k).min(28.0 * k * (o.width - 60.0) / actions_width(&parts, 28.0 * k).max(1.0));
        let wide = actions_width(&parts, size) + 44.0 * k;
        let middle = 0.5 * o.width;
        sheet::card(o, [middle - 0.5 * wide, box_[1]], [wide, box_[3] - box_[1]]);
        draw_actions(o, &parts, [middle - 0.5 * wide + 22.0 * k, 0.5 * (box_[1] + box_[3]) + 0.36 * size], size, WHITE);
    }
    if !w.is_walking() && !full_map {
        let who = Who { place: 0, device: w.device, plain: false, comfort: &Default::default(), scale: k };
        let top = if v.glass.is_some() { 150.0 } else { 62.0 };
        sofa::draw(o, v.sofa, &who, v.time, [o.width * 0.5, top]);
    }
}

// Only the player who opened Games sees this board. Leave their character and
// the other player's view clear, even when the panes stack in portrait.
fn game_board(o: &mut Overlay, area: [f32; 4], seat: usize, w: &Wheels, device: Device) {
    let games = &w.world.as_ref().unwrap().games;
    let Some((choices, selected, simultaneous)) = games.list(seat) else { return };
    let [x,y,width,height] = area;
    let accent = crate::crew::page::COLOURS[seat];
    let scale = ((width*0.90)/610.).min((height-220.)/(40.*(choices.len() as f32+1.)+8.).max(396.)).min(1.);
    let span = 610.*scale;
    let left = x + (width-span)*0.5;
    let top = y + 122.;
    let row = if choices.len()>6 { 40. } else { 46. } * scale;
    let inset = 22.*scale;
    let heading = if simultaneous { "BOTH ASKED   TRY AGAIN" }
        else if device == Device::Pad && w.can_catch_up(seat) {
            if w.walker_at(seat) {
                if games.crowded[seat] { "NO ROOM  RB RETRY" }
                else if seat==0 { "RB CATCH UP TO P2" } else { "RB CATCH UP TO P1" }
            } else if games.crowded[seat] { "NO ROOM  X RETRY" }
            else if seat==0 { "X CATCH UP TO P2" } else { "X CATCH UP TO P1" }
        } else { "PLAY TOGETHER" };
    let size = |text: &str, h: f32| scale*h.min(550./Overlay::text_width(text,1.));
    sheet::glass(o,[left,top],[span,row*(choices.len() as f32+1.)+8.*scale],1.12);
    o.text(heading,[left+inset,top+34.*scale],Align::Left,size(heading,23.),accent);
    if games.offers_drive() && !simultaneous && device == Device::Pad {
        let drive = [("Y","4X4")];
        draw_actions(o,&drive,[left+span-inset-actions_width(&drive,22.*scale),top+33.*scale],22.*scale,WHITE);
    }
    for (n,game) in choices.iter().enumerate() {
        let label = games.label(*game);
        let y = top+(n+1) as f32*row;
        let ink = sheet::row(o,[left+6.*scale,y,left+span-6.*scale,y+row],n==selected);
        o.text(label,[left+inset,y+row*0.5+9.*scale],Align::Left,size(label,25.),ink);
    }
}

// Project onto the horizontal camera axes. Looking around or reversing
// changes where to turn, even when neither character has moved.
fn bearing(delta: V3, forward: V3) -> [f32; 2] {
    let d = delta.flat().unit();
    let f = forward.flat().unit();
    [(d.x*f.z - d.z*f.x) as f32, -d.dot(f) as f32]
}

fn partner(o: &mut Overlay, [mid, y]: [f32; 2], other: usize, metres: f64, [dx,dy]: [f32;2],
           pane: f32, tip: Option<&str>) {
    let ink = crate::crew::page::COLOURS[other];
    let distance = if metres < 1000. { format!("{metres:.0} M") } else { format!("{:.1} MI", metres/highway::MILE_M) };
    let mut label = format!("P{}  {distance}", other+1);
    if let Some(keys) = tip { label.push_str("   "); label.push_str(keys); }
    let font = 24_f32.min((pane*0.87-78.)/Overlay::text_width(&label,1.));
    let width = Overlay::text_width(&label,font) + 78.;
    let left = mid - width*0.5;
    sheet::card(o, [left,y-24.], [width,48.]);
    o.text(&label,[left+58.,y+font*0.38],Align::Left,font,ink);
    let point = |along: f32, across: f32| [left+30.+dx*along-dy*across, y+dy*along+dx*across];
    o.line(point(-13.,0.),point(13.,0.),4.,ink);
    for side in [-1.,1.] { o.line(point(13.,0.),point(2.,side*10.),4.,ink); }
}

// Ordinary drives keep the horizon clear. Reserve the opposite corner
// for the companion bearing, even when the two cars are close together.
// Whoever has the list of games open, or an invitation to answer, needs the same keys for that.
fn asked(w: &Wheels, seat: usize) -> bool {
    w.panes() == 2 && (w.invitation().is_some() || w.world.as_ref().is_some_and(|world| world.games.list(seat).is_some()))
}

fn seat_badge(o: &mut Overlay, name: &str, [mid,y,width]: [f32;3], ink: [f32;4], active: bool) {
    let span = Overlay::text_width(name,24.) + 48.;
    let k = (width * 0.55 / span).min(1.);
    let x = mid - width*0.43;
    sheet::pill(o, [x,y-25.*k], [span*k,50.*k]);
    o.text(name,[x+24.*k,y+11.*k],Align::Left,24.*k,ink);
    if active {
        o.panel([x+24.*k,y+19.*k],[(span-48.)*k,4.*k],2.*k,ink);
    }
}

fn companion_badge(o: &mut Overlay, [mid,y,width]: [f32;3], other: usize, metres:f64, [dx,dy]:[f32;2]) {
    let ink = crate::crew::page::COLOURS[other];
    let distance = if metres < 1000. { format!("{metres:.0} M") } else { format!("{:.1} MI", metres/highway::MILE_M) };
    let span = Overlay::text_width(&distance,22.)+74.;
    let k = (width*0.28/span).min(1.);
    let x = mid + width*0.43 - span*k;
    sheet::pill(o, [x,y-25.*k], [span*k,50.*k]);
    o.text(&distance,[x+52.*k,y+10.*k],Align::Left,22.*k,ink);
    let at = |a:f32,b:f32| [x+(27.+dx*a-dy*b)*k,y+(dy*a+dx*b)*k];
    for side in [-1.,1.] {
        o.line(at(13.,0.),at(-10.,side*10.),4.*k,ink);
        o.line(at(-10.,side*10.),at(-5.,0.),4.*k,ink);
    }
}

// Keep the same controls in the same order on both sides. Show the
// guest's Up shortcut only where B cannot launch a jet.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ParkedAction { Walk, Ski, Fly, Games, Map, View }

fn parked_actions(seat: usize, w: &Wheels) -> [Option<(&'static str,ParkedAction)>;5] {
    use ParkedAction::*;
    let games = &w.world.as_ref().unwrap().games;
    let trips = !games.open();
    [
        Some(("A",w.ski_action(seat).map_or(Walk, |_| Ski))),
        (trips && w.parked_flights()).then_some(("B",Fly)),
        games.connected[1-seat].then_some(("DOWN",Games)),
        (trips && (seat==0 || !w.parked_flights())).then_some(("UP",if seat==0 { Map } else { Fly })),
        Some(("R3",View)),
    ]
}

fn parked_pad(o: &mut Overlay, [mid,y,width]: [f32;3], ink: [f32;4], seat: usize, w: &Wheels) {
    use ParkedAction::*;
    let items = parked_actions(seat,w);
    let count = items.iter().flatten().count();
    let span = 104.*count as f32+14.;
    let k = (width*0.86/span).min(1.);
    let left = mid-span*k*0.5;
    sheet::pill(o, [left,y-30.*k], [span*k,60.*k]);
    for (i,(key,label)) in items.into_iter().flatten().enumerate() {
        let base = left+(7.+104.*i as f32)*k;
        if i>0 { o.line([base,y-14.*k],[base,y+14.*k],1.5*k,QUIET); }
        let x = base+29.*k;
        if matches!(key,"UP"|"DOWN") {
            let d = if key=="DOWN" { 1. } else { -1. };
            glyph(o,[x,y],k,ink,&[[0.,-12.*d],[0.,12.*d]]);
            glyph(o,[x,y],k,ink,&[[-10.,2.*d],[0.,12.*d],[10.,2.*d]]);
        } else if key=="R3" {
            // The stick itself clicks. Show the downward motion beside the camera.
            let press = (1.-(w.time*5.).cos() as f32)*2.;
            glyph(o,[x,y],k,ink,&[[-7.,-19.+press],[0.,-13.+press],[7.,-19.+press]]);
            o.panel([x-16.*k,y+(-9.+press)*k],[32.*k,19.*k],6.*k,ink);
            o.text("R",[x,y+(8.+press)*k],Align::Middle,16.*k,[0.01,0.025,0.04,1.]);
            glyph(o,[x,y],k,ink,&[[0.,10.+press],[0.,19.]]);
            glyph(o,[x,y],k,ink,&[[-11.,19.],[11.,19.]]);
        } else {
            o.ring([x,y],17.*k,2.5*k,ink);
            o.text(key,[x,y+10.*k],Align::Middle,20.*k,ink);
        }
        let at = [base+73.*k,y];
        match label {
            // The same door as on the map: A here asks the other player to ski.
            Ski => door(o,at,k),
            Walk => {
                o.ring([at[0]+3.*k,y-13.*k],4.*k,3.*k,WHITE);
                glyph(o,at,k,WHITE,&[[-9.,2.],[-6.,-5.],[1.,-6.],[5.,0.],[11.,2.]]);
                glyph(o,at,k,WHITE,&[[1.,-6.],[-2.,4.],[6.,9.],[7.,16.]]);
                glyph(o,at,k,WHITE,&[[-2.,4.],[-6.,12.],[-12.,16.]]);
            }
            Fly => jet_mark(o,at,k),
            Map => map_icon(o,at,k),
            View => camera_mark(o,at,k),
            Games => {
                glyph(o,at,k,WHITE,&[[-12.,15.],[-12.,-14.],[14.,-14.],[14.,4.],[-12.,4.]]);
                for (u,v) in [(-11.,-13.),(1.,-13.),(-5.,-5.),(7.,-5.)] {
                    o.panel([at[0]+u*k,y+v*k],[6.*k,8.*k],0.,WHITE);
                }
            }
        }
    }
}

// Keep the three arches in race order beside each player's name. A shrinking
// line shows how much of the one-second window the second kart has left.
fn kart_row(o: &mut Overlay, [mid,y,width]: [f32;3], seat: usize, gates: [super::atlas::TeamGate;3], now: u32) {
    use super::atlas::TeamGate::*;
    const OUTLINE: [[f32;2];11] = [
        [0.,-17.],[5.,-6.],[17.,-5.],[8.,3.],[10.,15.],
        [0.,9.],[-10.,15.],[-8.,3.],[-17.,-5.],[-5.,-6.],[0.,-17.],
    ];
    let k = (width*0.86/380.).min(1.);
    let ink = crate::crew::page::COLOURS[seat];
    let x = |u:f32| mid+u*k;
    sheet::card(o, [x(-190.),y-28.*k], [380.*k,56.*k]);
    o.text(if seat == 0 { "P1" } else { "P2" }, [x(-147.),y+12.*k],Align::Middle,26.*k,ink);
    o.line([x(-103.),y-16.*k],[x(-103.),y+16.*k],2.*k,QUIET);
    o.text("TEAM",[x(-30.),y+11.*k],Align::Middle,24.*k,WHITE);
    for (i, gate) in gates.into_iter().enumerate() {
        let cx = x(54.+i as f32*52.);
        let wait = match gate {
            Waiting(t) => Some(now.saturating_sub(t)),
            _ => None,
        };
        if gate == Missed || wait.is_some_and(|gap| gap > guns_core::TICK_HZ) {
            o.line([cx-10.*k,y],[cx+10.*k,y],4.*k,QUIET);
        } else if gate == Star {
            glyph(o,[cx,y],k,GOLD,&OUTLINE);
            for [u,v] in OUTLINE[..10].iter().step_by(2) {
                o.line([cx,y],[cx+u*0.66*k,y+v*0.66*k],8.*k,GOLD);
            }
            o.line([cx-k,y],[cx+k,y],15.*k,GOLD);
        } else {
            glyph(o,[cx,y],k,if wait.is_some() { WHITE } else { QUIET },&OUTLINE);
            if let Some(gap) = wait {
                let half = 17.*k*(1.-gap as f32/guns_core::TICK_HZ as f32);
                o.line([cx-half,y+22.*k],[cx+half,y+22.*k],3.*k,GOLD);
            }
        }
    }
}

fn pass_finish(w: &Wheels) -> Option<[bool;2]> {
    let games = &w.world.as_ref()?.games;
    w.pass_arrivals().filter(|done| *done != [false;2] && games.connected == [true;2]
        && games.list(0).is_none() && games.list(1).is_none() && w.invitation().is_none())
}

/// The split title gives way to instruments when a partner takes off.
pub(super) fn pass_cue(w: &Wheels, seat: usize, device: Device) -> Option<String> {
    let games = &w.world.as_ref()?.games;
    if w.jet_for(seat).is_some() || w.pad_hint(seat).is_some() { return None }
    if games.connected[seat] && games.list(seat).is_none() && w.off_pass(seat)
        && matches!(device,Device::Pad|Device::Remote|Device::Keyboard) {
        let key = match device { Device::Remote => "DOWN", Device::Keyboard => "R", _ => "LB" };
        return Some(format!("{key} BACK TO ROAD"))
    }
    let done = pass_finish(w)?;
    if done == [true;2] {
        return (w.time < w.explore.result_until).then(|| "BOTH MADE IT".into())
    }
    if done[seat] { return Some("FINISHED".into()) }
    let route = [&w.explore.navigation,&w.explore.second_route][seat].as_ref()?;
    Some(format!("{:.0} M TO GO",route.metres_to_arrival()))
}

/// Use the renderer's rectangles, including its portrait fallback.
fn draw_split(o: &mut Overlay, w: &Wheels, gauges: bool, land: &dyn crate::land::Land) {
    let Some(p2) = w.companion() else { return };
    let lead = w.road_lead();
    let games = &w.world.as_ref().unwrap().games;
    let finish = pass_finish(w);
    let from = o.mark();
    let areas = guns_render::panes::cut((o.width as u32, HEIGHT as u32), 2);
    for (i, [x, y, width, height]) in areas.into_iter().enumerate() {
        let (x, y, width, height) = (x as f32, y as f32, width as f32, height as f32);
        let mid = x + width * 0.5;
        if w.strip.steering(i).is_some() && w.pad_hint(i).is_none() { continue }
        let ink = crate::crew::page::COLOURS[i];
        let (device, walking, car, speed) = if i == 0 {
            (w.device, w.is_walking(), w.prompt(), w.car.vel.length())
        } else {
            (p2.device, p2.person().is_some(), w.second_prompt(), p2.car.vel.length())
        };
        if let Some((_,label))=w.sled_swap(i) {
            let [left,_,right,bottom]=band(o,w.panes(),i);
            let cap=if device==Device::Remote {"UP"}else{"A"};
            sheet::keys(o,(left+right)*0.5,bottom-80.,right-left-48.,1.2,&[(cap,label)]);
            continue
        }
        let vessel = w.craft().filter(|_| i == 0);
        let player = i + 1;
        let tip = w.catch_up_tip(i,device);
        let mut ordinary = false;
        let title = if let Some((from,_)) = w.invitation() {
            let other = 2-i;
            if from == i {
                format!("P{player}   WAITING FOR P{other}")
            } else if !walking && speed >= 0.6 && vessel.is_none() && !gauges {
                format!("P{player}   INVITE FROM P{other}   {:.0} MPH",speed * MPH)
            } else {
                format!("P{player}   INVITE FROM P{other}")
            }
        } else if let Some(kind) = vessel {
            format!("P{player}   {}",kind.name())
        } else if finish == Some([true;2]) {
            format!("P{player}   BOTH MADE IT")
        } else if walking {
            format!("P{player}   {}",walking_controls(device))
        } else if let Some(cue) = pass_cue(w,i,device) {
            format!("P{player}   {cue}")
        } else if let Some(metres) = lead {
            let side = if (metres > 0) == (i == 0) { "AHEAD" } else { "BEHIND" };
            let gap = metres.abs();
            let mut label = if gap < 1000 {
                format!("P{player}   {gap} M {side}")
            } else {
                format!("P{player}   {:.1} MI {side}",gap as f64/highway::MILE_M)
            };
            if let Some(keys) = tip { label.push_str("   "); label.push_str(keys); }
            label
        } else if speed < 0.6 && w.explore.kart.is_none() {
            ordinary = true;
            let which = if i == 0 { w.which } else { p2.which };
            format!("P{player} {}", which.label())
        } else if gauges {
            format!("P{player}")
        } else {
            ordinary = true;
            format!("P{player}   {:.0} MPH",speed * MPH)
        };
        let browsing = games.list(i).is_some();
        if browsing { game_board(o, [x,y,width,height], i, w, device); }
        if games.base && walking && !games.open() && games.connected[i] {
            tank_key(o,device,[x+width-52.,y+160.]);
        }
        let mut hint = w.hint(i, device, walking, car);
        let mut parked = false;
        if let Some(heat) = &w.explore.kart && games.connected[i] {
            // The race owns the controls. Only interrupt for recovery or results.
            hint.clear();
            let (race,pos) = if i==0 { (&w.explore.sprint,w.car.pos) } else { (&w.explore.rival,p2.car.pos) };
            if heat.start==0 && race.as_ref().is_some_and(|r| r.off_line(pos)) {
                let reset = match device { Device::Remote => "DOWN", Device::Keyboard => "R", _ => "LB" };
                hint = format!("{reset}  BACK TO LAST GATE");
            }
            let ticks = heat.start;
            if ticks > 0 {
                let go = match device { Device::Remote => "AUTO START", Device::Keyboard => "W GO", _ => "RT GO" };
                hint = format!("{go}   CROSS GATES TOGETHER");
            }
            let cue = if let Some(time) = w.explore.finish[i] {
                let result = if let Some(other) = w.explore.finish[1-i] {
                    let key = match device { Device::Remote => "DOWN", Device::Keyboard => "ENTER", _ => "A" };
                    let vote = if heat.ready[i] { "CANCEL" } else if heat.ready[1-i] { "JOIN REMATCH" } else { "REMATCH" };
                    hint = format!("{key} {vote}    MENU PAUSE");
                    if time == other { "TIE" } else if time < other { "WIN" } else { "2ND" }
                } else {
                    hint = format!("WAITING FOR P{}",2-i);
                    "FINISH"
                };
                Some(format!("{result}   {}",clock(time)))
            } else if ticks > 0 || w.time < 0.8 {
                Some(if ticks == 0 { "GO!".into() } else { format!("200 M   {}",ticks.div_ceil(guns_core::TICK_HZ)) })
            } else { None };
            if heat.release[i] { hint = "RELEASE CONTROLS".into(); }
            if let Some(wait) = w.pad_hint(i) { hint = wait.into(); }
            // Stacked panes share one footer between prompts and telemetry.
            if height < HEIGHT && hint.is_empty() && let Some(race) = race {
                hint = format!("{:.0} MPH  {}",speed*MPH,race.cue([pos.x,pos.z]));
            }
            if let Some(cue) = cue {
                let font = 46.0_f32.min(width*0.8/Overlay::text_width(&cue,1.));
                let span = Overlay::text_width(&cue,font)+40.;
                sheet::card(o, [mid-span*0.5,y+height*0.43-font-13.], [span,font+26.]);
                o.text(&cue,[mid,y+height*0.43],Align::Middle,font,ink);
            }
        }
        let connected = w.world.as_ref().is_some_and(|world| world.games.connected[i]);
        if connected && let Some(kind) = vessel {
            let exit = match device { Device::Remote => "UP", Device::Keyboard => "X", _ => "Y" };
            hint = if let Some((_, game)) = w.invitation() {
                let decline = if device == Device::Pad { "   B PASS" } else { "" };
                format!("{}?   {exit} RETURN TO CAR{decline}", games.label(game))
            } else if kind.sub() {
                match device {
                    Device::Remote => "DOWN DIVE   LEFT RISE   PLAY PING   UP CAR",
                    Device::Keyboard => "G DIVE   H RISE   SPACE PING   X CAR",
                    _ => "DOWN DIVE   X RISE   A PING   Y CAR",
                }.to_owned()
            } else {
                format!("{exit} RETURN TO CAR")
            };
        } else if connected && !browsing && device == Device::Pad && !walking && speed < 0.6 && w.explore.kart.is_none() && w.invitation().is_none() {
            parked = w.pad_hint(i).is_none();
            if parked { hint.clear(); }
        }
        // The lower third belongs to the physical instruments in this driver's cabin.
        // The other player can be outside or walking, even if they last drove inside.
        let cabin = !walking && vessel.is_none() && if i == 0 { w.inside } else { p2.inside };
        let above = !browsing && (gauges || cabin);
        // Timed games own the course markers. Route instruments already show
        // the other vehicle, but a walker has no radar.
        let free = w.explore.kart.is_none() && (!gauges || walking);
        let badge = ordinary && connected && !browsing && tip.is_none() && (hint.is_empty() || device != Device::Pad);
        // CAR and MAP stand at the top right, and what is to be learned at the foot. Nothing else goes there meanwhile.
        let corner = driver(w,i).filter(|_| !asked(w,i));
        if connected && !above && corner.is_some_and(|(_,_,strip,learned,stuck)| strip.shown() || stuck.line() || learned.said().is_some()) {
            parked = false;
            hint.clear();
        }
        if !badge && games.active[i] {
            o.panel([mid - 80.0, y + 100.0], [160.0, 6.0], 3.0, ink);
        }
        let mut compact = false;
        if super::together::show_partner(games.connected, free, browsing, w.invitation().is_some()) {
            let between = p2.position() - w.frame().player.pos;
            let delta = if i == 0 { between } else { -between };
            let metres = delta.flat().length();
            if metres >= 15. {
                let forward = w.camera_for(i, land).att.forward();
                // Four rows must fit in the top quarter, including the input pulse.
                compact = above && parked;
                let row = if !above { 148. } else if compact { 244. } else { 216. };
                if badge {
                    // Under CAR and MAP.
                    companion_badge(o,[mid,y+134.,width],1-i,metres,bearing(delta,forward));
                } else {
                    partner(o, [mid, y+row], 1-i, metres, bearing(delta,forward), width, tip);
                }
            }
        }
        // On stacked screens the countdown sits just below the horizon.
        // Keep the start, recovery and rematch controls below the kart.
        let stacked_karts = w.explore.kart.is_some() && height < HEIGHT;
        let (prompt_y, size) = if stacked_karts { (y+height-40., 24.) }
            else if compact { (y+149., 27.) }
            else if above { (y+162., 30.) }
            else { (y+height-72., 30.) };
        if parked { parked_pad(o,[mid,prompt_y-10.,width],ink,i,w); }
        if let Some(heat) = &w.explore.kart {
            let row = if stacked_karts { 48. } else { 70. };
            kart_row(o,[mid,y+row,width],i,heat.gates,w.kart_clock());
        } else if badge {
            seat_badge(o,&title,[mid,y+70.,width],ink,games.active[i]);
        } else {
            let (wide, room) = (actions_width(&actions(&title),25.)+36., width*0.53);
            let mid = if corner.is_some() { x+width*0.07+wide.min(room)*0.5 } else { mid };
            prompt_strip(o, &title, [mid, y+82.], if corner.is_some() { room/0.87 } else { width }, 25., ink);
        }
        if !hint.is_empty() { prompt_strip(o, &hint, [mid,prompt_y], width, size, ink); }
    }
    o.shade_since(from, EDGE);
}

// The map is the wider dial. Reserve the middle half of a stacked view for
// the road, keeping the safe inset and shrinking the dial before its text.
fn stacked_dials(width: f32, glass: Option<Glass>) -> (f32, f32) {
    let inset = glass.map_or(0., |g| g.edges[0].max(g.edges[2]) * g.unit());
    let margin = inset + width * 0.03;
    let scale = ((width * 0.25 - margin) / 224.).clamp(0.35, 0.74);
    (scale, margin)
}

/// Keep the road between the instruments clear. The local map turns with the
/// car, while the large route planner always has north at the top.
fn event_icon(o:&mut Overlay,at:[f32;2],k:f32,kind:super::events::Kind,won:bool) {
    let ink=if won { GOLD } else { FIND_CYAN };
    o.ring(at,10.*k,14.*k,[0.02,0.05,0.06,0.94]);
    match kind {
        super::events::Kind::Speed => {
            glyph(o,at,k,ink,&[[-8.,4.],[-8.,-1.],[-4.,-6.],[3.,-6.],[8.,-1.],[8.,4.]]);
            glyph(o,at,k,ink,&[[-2.,5.],[4.,-3.]]);
        }
        super::events::Kind::Slide => {
            for d in [-4.,4.] { glyph(o,at,k,ink,&[[d-2.,8.],[d+2.,2.],[d-2.,-4.],[d+2.,-8.]]); }
        }
        super::events::Kind::Jump => {
            // A small car soaring over a ramp.
            glyph(o,at,k,ink,&[[-9.,7.],[1.,7.],[1.,1.],[-9.,7.]]);
            glyph(o,at,k,ink,&[[-3.,-1.],[8.,-5.],[9.,-2.],[-2.,2.]]);
        }
    }
}

fn event_pill(o: &mut Overlay, [u, v]: [f32; 2], k: f32, kind: super::events::Kind, score: u32, earned: usize, preview: bool) {
    let unit = if kind == super::events::Kind::Speed { "MPH" } else { "M" };
    let label = format!("{score} {unit}");
    // Reserve the widest speed even before the car crosses 100 mph.
    let width = Overlay::figures_width(&label, 20.).max(Overlay::figures_width("188 MPH", 20.));
    let left = u - (width + 126.) * 0.5 * k;
    o.lens([left, v - 24. * k], [(width + 126.) * k, 48. * k], 24. * k, CARD);
    event_icon(o, [left + 24. * k, v], k, kind, false);
    o.figures(&label, [left + 48. * k, v + 8. * k], Align::Left, 20. * k, WHITE);
    for n in 0..3 {
        let next = preview && n == earned;
        o.ring(
            [left + (width + 68. + n as f32 * 18.) * k, v],
            if next { 7. * k } else { 5. * k },
            3. * k,
            if n < earned { GOLD } else if next { FIND_CYAN } else { QUIET },
        );
    }
}

fn instruments(o: &mut Overlay, w: &Wheels, pane: usize, glass: Option<Glass>) {
    if w.strip.steering(pane).is_some() { return }
    let split = w.panes() == 2;
    let [x, y, width, height] = guns_render::panes::cut((o.width as u32, HEIGHT as u32), w.panes())[pane];
    let (left, top, width, bottom) = (x as f32, y as f32, width as f32, (y + height) as f32);
    let stacked = (height as f32) < HEIGHT;
    let (k,margin) = if stacked {
        stacked_dials(width,glass)
    } else {
        // On glass held upright the two dials stand in the corners, below the car and not over it.
        let scale = if split { 0.74 } else if glass.is_some() { if width < HEIGHT { 0.66 } else { 1.18 } } else { 1.0 };
        (scale,glass.map_or(SAFE, |g| (g.edges[0].max(g.edges[2]) + 12.0) * HEIGHT / g.tall.max(1.0)))
    };
    let text_scale = if stacked { 0.74 } else if glass.is_some() && !split { 1.18 } else { k };
    let foot = bottom - if stacked && pane == 1 {
        glass.map_or(26., |g| ((g.edges[3]+6.)*g.unit()).max(26.))
    } else if split { 26.0 } else if glass.is_some() { 152.0 } else { 62.0 };
    let frame = w.frame_for(pane).player;
    let flying = w.jet_for(pane).is_some();
    let at = [frame.pos.x, frame.pos.z];
    let heading = frame.att.forward().heading();
    let navigation = if pane == 0 || flying { &w.explore.navigation } else { &w.explore.second_route };
    let race = if pane == 0 { &w.explore.sprint } else { &w.explore.rival };
    // In stacked kart views the footer replaces the street map and speedometer.
    if w.explore.kart.is_some() && (height as f32) < HEIGHT { return }
    super::stages::plate(o, w, pane, glass);
    let cockpit = !flying && if pane==0 {w.inside && !w.is_walking() && w.craft().is_none()} else {
        w.companion().is_some_and(|c|c.inside && c.person().is_none())
    };
    let r = if cockpit {92.0} else {112.0} * k;
    // Leave the pedal column and the entire speedometer clear, even in portrait.
    let r = if let Some(g) = glass.filter(|_| !split && !cockpit) {
        r.min(((width - 2.*margin - 61.*g.unit() - 208.*k)*0.5).max(1.))
    } else { r };
    let (cx, cy) = (left + margin + r, foot - r);
    let vessel = w.world.as_ref().and_then(|w| w.vessel.as_ref()).filter(|_| pane == 0);
    let radius = if flying { 5200.0 } else if vessel.is_some_and(|v|v.kind.sub()) { 395.0 } else if vessel.is_some() { 3900.0 } else { 450.0 + frame.vel.length() * 12.0 };
    let (s, c) = heading.sin_cos();
    let project = |[x,z]: [f64;2]| {
        let (dx,dz) = ((x-at[0])/radius, (z-at[1])/radius);
        [(c*dx-s*dz) as f32, (-s*dx-c*dz) as f32]
    };
    let point = |[x,y]: [f32;2]| [cx+r*x, cy+r*y];
    let dot = |p: [f64;2]| {
        let [x,y] = project(p);
        let length = (x*x + y*y).sqrt().max(0.94);
        point([0.94*x/length, 0.94*y/length])
    };
    let events=&w.explore.events;
    let d=events.drivers[pane];
    let result=d.live().or_else(||d.result.map(|(id,score,_)|(id,score)));
    let preview=|| events.sites.iter().enumerate().find_map(|(i,site)|
        site.as_ref()?.approach(at,frame.vel,events.records[i]).map(|goal|(i,goal)));
    let on_foot=if pane==0 { w.is_walking() } else {w.companion().is_some_and(|p|p.person().is_some())};
    let driving=!flying && vessel.is_none() && race.is_none() && !on_foot;
    let jump_result = w.jumps.drivers[pane].result.map(|(id, score, _)| (id, score))
        .or_else(|| w.derby_jump_result(pane).map(|score| (0, score)));
    let stamp=if driving && navigation.is_none() && !w.explore.manifest.loaded() && result.is_none() && jump_result.is_none() {
        events.stamps.cue(pane,frame.pos,heading,w.time)
    } else {None};
    if let Some((_,bits,recent))=stamp {
        let y=cy-r-96.*k;
        o.lens([cx-73.*k,y-24.*k],[146.*k,48.*k],24.*k,CARD);
        for i in 0..3 {
            let x=cx+(i as f32-1.)*40.*k;
            let earned=bits&(1<<i)!=0;
            let ink=if earned {GOLD} else {FIND_CYAN};
            if earned {
                glyph(o,[x,y],k,ink,&[[-11.,0.],[-3.,8.],[12.,-9.]]);
            } else {
                glyph(o,[x,y],k,ink,&[[-9.,13.],[-9.,-12.],[11.,-6.],[-9.,1.]]);
            }
            if recent && bits==7 { o.ring([x,y],16.*k,2.*k,GOLD); }
        }
    } else if driving && let Some((_, score)) = jump_result {
        event_pill(o, [cx, cy - r - 96. * k], k, super::events::Kind::Jump, score, super::jumps::stars(score), false);
    } else if driving
        && let Some((id,score))=result.or_else(preview)
        && let Some(site)=events.sites[id] {
        let earned = site.stars(if result.is_some() { score } else { events.records[id] });
        event_pill(o, [cx, cy - r - 96. * k], k, site.kind, score, earned, result.is_none());
    }
    let over = o.mark();
    if w.explore.map_view != MapView::Off {
        o.lens([cx-r,cy-r],[2.*r;2],r,[0.008,0.026,0.038,0.74]);
        let stroke = |o: &mut Overlay, a, b, width, color| {
            let [x,y] = project(a);
            let [x1,y1] = project(b);
            let (u,v) = (x1-x,y1-y);
            let length = u*u + v*v;
            if length < 1e-9 { return }
            let t = -(x*u+y*v)/length;
            let h = (0.96 - (x+t*u).powi(2) - (y+t*v).powi(2))/length;
            if h <= 0.0 { return }
            let (lo,hi) = ((t-h.sqrt()).max(0.0), (t+h.sqrt()).min(1.0));
            if lo < hi {
                o.line(point([x+lo*u,y+lo*v]),point([x+hi*u,y+hi*v]),width,color);
            }
        };
        if let Some(boat) = vessel {
            if let Some(flow) = w.current_at_boat() {
                // A blue arrow shows set relative to the bow. Its length shows drift.
                let turn = flow.heading()-heading;
                let (sn,cs) = turn.sin_cos();
                let (dx,dy) = (sn as f32,-cs as f32);
                let len = (flow.length() as f32*12.0).min(42.0)*k;
                let (x,y) = (cx+r*0.66,cy-r*0.67);
                o.panel([x-29.0*k,y-29.0*k],[58.0*k;2],29.0*k,[0.01,0.07,0.11,0.96]);
                if len > 3.0*k {
                    let tip = [x+dx*len*0.5,y+dy*len*0.5];
                    o.line([x-dx*len*0.5,y-dy*len*0.5],tip,4.0*k,FIND_CYAN);
                    for side in [-1.0,1.0] {
                        o.line(tip,[tip[0]-(dx+side*dy)*7.0*k,tip[1]-(dy-side*dx)*7.0*k],3.0*k,FIND_CYAN);
                    }
                } else { o.ring([x,y],4.0*k,3.0*k,FIND_CYAN); }
            }
            for &[a,b] in &boat.coast { stroke(o,a,b,3.8*k,[0.59,0.91,0.75,0.95]); }
            if boat.kind.sub() {
                for (p,s) in boat.peaks(){
                    let [x,y]=dot([p.x,p.z]);
                    if (x-cx).hypot(y-cy)<r*0.82 {
                        o.ring([x,y],r*0.15*s as f32,2.5*k,FIND_CYAN);
                        o.ring([x,y],r*0.07*s as f32,2.5*k,FIND_CYAN);
                    }
                }
            }
            if let Some(goal) = boat.mark() {
                let [x,y] = dot(goal);
                let dx = x-cx;
                let dy = y-cy;
                let scale = ((0.8*r)/(dx*dx+dy*dy).sqrt().max(1.0)).min(if boat.kind.sub(){1.}else{1000.});
                o.ring([cx+dx*scale,cy+dy*scale],9.0*k,4.0*k,GOLD);
                o.line([cx+dx*scale*0.30,cy+dy*scale*0.30],[cx+dx*scale*0.83,cy+dy*scale*0.83],4.0*k,GOLD);
            }
        } else if let Some(roads) = w.world.as_ref().and_then(|world| world.roads.as_ref()) {
            use guns_render::guns_world::roads::Kind;
            for index in roads.near(at, radius + 20.0) {
                let way = &roads.ways[index];
                if way.tunnel || matches!(way.kind, Kind::Rail | Kind::Taxiway) || flying && way.width < 7.0 { continue }
                let width = (way.width as f32 * if flying {0.18} else {0.52}).clamp(1.3,6.0)*k;
                let line = roads.line(index);
                let stride = if flying { 6 } else { 1 };
                for i in (1..line.len()).step_by(stride) {
                    let last = (i + stride - 1).min(line.len()-1);
                    stroke(o,line[i-1].map(f64::from),line[last].map(f64::from),width,[0.76,0.82,0.80,0.80]);
                }
            }
        }
        if w.sky.snowy() && !flying {
            w.snow_job.progress(at,|a,b,done| {
                stroke(o,a,b,2.4*k,if done {[0.035,0.045,0.055,1.]} else {[1.,1.,1.,1.]});
            });
        }
        if let Some(path) = navigation {
            for pair in path.path.windows(2).skip(path.next.saturating_sub(1)).take(240) {
                stroke(o,pair[0],pair[1],10.0*k,[0.0,0.11,0.18,0.96]);
                stroke(o,pair[0],pair[1],6.0*k,[0.0,0.94,1.0,1.0]);
            }
        }
        if !flying && vessel.is_none() && race.is_none() {
            let events=&w.explore.events;
            for (i,site) in events.sites.iter().enumerate() {
                if let Some(site)=site {
                    let [u,v]=project(site.at);
                    if u*u+v*v<0.78 { event_icon(o,point([u,v]),k,site.kind,events.records[i]>0); }
                }
            }
            for (i, ramp) in w.jumps.ramps.iter().enumerate() {
                let [u,v] = project(ramp.at);
                if u*u+v*v < 0.78 { event_icon(o, point([u,v]), k, super::events::Kind::Jump, w.jumps.records.get(i).is_some_and(|&r| r > 0)); }
            }
        }
        // A place to go keeps to the rim until it comes in view.
        if driving {
            let (door,far)=super::doors::nearest(frame.pos);
            if far<9_000. { hill_mark(o,dot(door.at),k); }
        }
        if let Some((gate,_,false))=stamp {
            let [x,y]=dot(gate);
            o.ring([x,y],10.*k,5.*k,FIND_CYAN);
        }
        let buddy = if split { Some(w.frame_for(1-pane).player.pos) } else { None };
        if let Some(p) = buddy {
            let [x,y] = dot([p.x,p.z]);
            o.panel([x-6.0,y-6.0],[12.0;2],6.0,crate::crew::page::COLOURS[1-pane]);
        }
        let target = race.as_ref().map(|race| race.gate().0)
            .or_else(|| navigation.as_ref().map(|route| route.ahead()))
            .or_else(|| w.explore.manifest.target(at).filter(|stop| stop.distance < radius || w.explore.manifest.loaded()).map(|stop| stop.at));
        if vessel.is_none() && let Some(stop) = target {
            let [x,y] = dot(stop);
            o.ring([x,y],8.0*k,4.0*k,GOLD);
        }
        if vessel.is_none() && let Some(fire_at) = w.fire_duty.active_at {
            let [x, y] = dot(fire_at);
            o.ring([x, y], 10.0 * k, 4.5 * k, [1.0, 0.34, 0.06, 1.0]);
        }
        for side in [-1.0,1.0] {
            o.line([cx,cy-12.0*k],[cx+side*10.0*k,cy+9.0*k],5.0*k,WHITE);
            o.line([cx,cy+4.0*k],[cx+side*10.0*k,cy+9.0*k],4.0*k,WHITE);
        }
    }
    if pane == 0 && w.is_walking() {
        o.shade_since(over,EDGE);
        return
    }
    // The car can be just a few pixels wide from the air. Mark its true
    // projected position while in view, leaving bearings to the radar.
    if flying && let Some(air) = w.world.as_ref().and_then(|world| world.air[pane].as_ref())
        && let Some((x,y)) = air.camera().project(f64::from(width / (bottom-top)), w.traveller(1-pane).player.pos)
        && x.abs() < 0.94 && (-0.96..0.86).contains(&y) {
        let x = left + (1.0 + x as f32) * width * 0.5;
        let y = top + (1.0 - y as f32) * (bottom-top) * 0.5;
        for side in [-1.0,1.0] {
            o.line([x+side*12.0,y-24.0], [x,y-12.0], 5.0, FIND_CYAN);
        }
    }
    let craft = if pane == 0 { w.craft() } else { None };
    let speed = if flying || craft.is_some() { frame.vel.length()*1.94384 } else { frame.vel.length()*MPH };
    let right = left + width-margin;
    // Leave the native throttle and brake a clear column on the right.
    let pedals = glass.filter(|_| !stacked || (pane == 0 && w.device == Device::Touch));
    let mid = right-98.0*k-pedals.map_or(0.0, |g| 61.0*g.unit());
    let y = foot-93.0*k;
    if stacked {
        o.panel([mid-94.*k,y-94.*k],[188.*k;2],94.*k,CARD);
    }
    let car = if pane == 0 { &w.car } else { w.companion().map_or(&w.car, |c| &c.car) };
    let energy = if car.electrified() { car.charge } else { w.explore.fuel };
    let reserve = if car.electrified() { energy < 0.12 } else { w.explore.on_reserve() };
    let make = if pane==0 {w.which} else {w.companion().map_or(w.which,|c|c.which)};
    if cockpit && !matches!(make,super::Which::Kart | super::Which::Tug) {
        // The working dials are already in front of this driver. Keep the
        // fuel reserve visible even with the small map switched off.
        if (pane==0 || car.electrified()) && (w.explore.map_view!=MapView::Off || reserve) {
            let fuel=energy.clamp(0.,1.) as f32;
            let y=foot+10.*k;
            o.line([cx-45.*k,y],[cx+45.*k,y],5.*k,QUIET);
            o.line([cx-45.*k,y],[cx+(90.*fuel-45.)*k,y],5.*k,if fuel<0.15 {FUEL_AMBER}else{FUEL_GREEN});
        }
    } else {
    let share = frame.vel.length()/if flying { 350.0 } else { craft.map_or(car.make.top_speed,super::Craft::top) };
    let above = if flying {
        Some(format!("{:.0} M",frame.agl))
    } else if craft.is_some() {
        let degrees = guns_core::units::to_deg(heading).rem_euclid(360.0).round() as u32 % 360;
        Some(format!("{degrees:03}"))
    } else { None };
    let unit = if flying || craft.is_some() { "KT" } else if car.speed() < -0.4 { "R   MPH" } else { "MPH" };
    let number = format!("{speed:.0}");
    crate::sheet::dial(o,[mid,y],k,&crate::sheet::Dial { number: &number, unit, small: 17.0*text_scale.min(k*1.3), above: above.as_deref(), share });
    if above.is_none() && (pane == 0 || car.electrified()) {
        let fuel = energy as f32;
        o.line([mid-45.0*k,y+77.0*k],[mid+45.0*k,y+77.0*k],5.0*k,QUIET);
        o.line([mid-45.0*k,y+77.0*k],[mid+(90.0*fuel-45.0)*k,y+77.0*k],5.0*k,if fuel<0.15 {FUEL_AMBER} else {FUEL_GREEN});
    }
    }
    let climb = if !flying && w.wingman().is_some() && w.pass_arrivals().is_some() {
        let device = w.companion().map_or(w.device, |c| c.device);
        pass_cue(w,pane,device)
    } else { None };
    let status = if flying {
        let metres = (frame.pos - w.traveller(1-pane).player.pos).length();
        Some(if metres < 1000.0 { format!("{metres:.0} M") } else { format!("{:.1} MI", metres / highway::MILE_M) })
    } else if craft.is_some() {
        vessel.and_then(|v| v.cue(w.time))
    } else if w.explore.kart.as_ref().is_some_and(|k| k.start > 0 || w.explore.finish[pane].is_some()) {
        None
    } else if let Some(race) = race {
        Some(race.cue(at))
    } else if let Some(ticks) = w.explore.finish[pane] && !flying && w.time < w.explore.result_until {
        let won = w.explore.finish[1-pane].is_some_and(|t| ticks < t);
        Some(format!("{}  {}", if won { "WIN" } else { "FINISH" }, clock(ticks)))
    } else if climb.is_some() {
        climb
    } else if let Some(nav) = navigation {
        if pass_finish(w).is_some() {
            None // The driver's title already counts down to the finish.
        } else if w.pass_arrivals().is_some() && nav.metres_to_arrival() < 160. {
            Some(format!("{:.0} M",nav.metres_to_arrival()))
        } else {
            Some(format!("{:.1} MI", nav.remaining / highway::MILE_M))
        }
    } else if pane == 0 && w.explore.refuelling {
        Some(if w.car.electrified() { "CHARGING" } else { "REFUELLING" }.into())
    } else if (pane == 0 || car.electrified()) && reserve {
        let (stop, dist) = w.explore.nearest_fuel(at);
        Some(format!("{}  {:.1} MI", stop.name, dist / highway::MILE_M))
    } else if pane == 0 && w.explore.manifest.loaded() {
        w.explore.manifest.target(at).map(|s| w.explore.manifest.cue(s,false,w.explore.loading))
    } else if pane == 0 && frame.vel.length() < 3.0 {
        if let Some(stop) = w.explore.manifest.target(at).filter(|s| s.distance < 70.) {
            // A parcel marks a supply pickup. Filling the bar takes two seconds.
            let at = [cx-40.*k,cy-r-32.*k];
            glyph(o,at,k,GOLD,&[[-13.,-11.],[13.,-11.],[13.,11.],[-13.,11.],[-13.,-11.]]);
            glyph(o,at,k,GOLD,&[[0.,-11.],[0.,0.]]);
            if w.explore.loading > 0. {
                let x = cx-14.*k;
                o.line([x,at[1]],[x+76.*k,at[1]],6.*k,QUIET);
                o.line([x,at[1]],[x+38.*k*w.explore.loading as f32,at[1]],6.*k,GOLD);
            } else {
                o.figures(&format!("{:.0} M",stop.distance),[cx-14.*k,at[1]+8.*k],Align::Left,20.*k,GOLD);
            }
        }
        None
    } else { None };
    if let Some(label) = status {
        let pass = w.wingman().is_some() && w.pass_arrivals().is_some();
        let size = if pass && !stacked { 21. } else { 20.0*text_scale };
        let baseline = cy-r-20.0*k;
        if stacked || pass {
            o.panel([left+margin-5.,baseline-size-5.],[Overlay::figures_width(&label,size)+10.,size+10.],5.,CARD);
        }
        o.figures(&label,[left+margin,baseline],Align::Left,size,GOLD);
    }
    if vessel.is_some_and(|v|v.kind.sub()) && w.device==Device::Touch {
        for (i,label) in ["DIVE","RISE","PING"].iter().enumerate(){
            let [x,y,a,b]=dive_box(o.width,i);
            o.panel([x,y],[a-x,b-y],6.,CARD);
            o.figures(label,[(x+a)*0.5,y+44.],Align::Middle,24.,WHITE);
        }
    }
    let paired = w.wingman().is_some() && glass.is_none();
    if paired {
        let remote = if pane == 0 { w.device == Device::Remote } else {
            w.world.as_ref().and_then(|world| world.pilot_car.as_ref()).is_some_and(|c| c.device == Device::Remote)
        };
        mixed_seat(o,[left,top,width],pane,flying,remote,craft.is_some(),w.pad_hint(pane));
    }
    if !flying && pane == 0 && (!split || paired && w.pad_hint(0).is_none()) && frame.vel.length() < 0.8 {
        if glass.is_none() && vessel.is_some_and(|v|v.kind.sub()) {
            let hint = match w.device {
                Device::Pad=>"DOWN DIVE   X RISE   A PING",
                Device::Remote=>"DOWN DIVE   LEFT RISE   PLAY PING",
                _=>"G DIVE   H RISE   SPACE PING",
            };
            if paired {
                prompt_strip(o,hint,[left+width*0.5,top+148.],width,25.,WHITE);
            } else {
                let hint = actions(hint);
                draw_actions(o,&hint,[right-actions_width(&hint,20.*k),top+56.],20.*k,WHITE);
            }
        } else if glass.is_none() && paired && w.parked_flights() && w.device == Device::Pad && frame.vel.length() < 0.6 {
            prompt_strip(o,"B JET",[left+width*0.5,top+148.],width,25.,WHITE);
        }
    }
    o.shade_since(over,EDGE);
}

/// Draw the fog-of-war exploration map, focusing on the Anchorage -> Turnagain Arm -> Portage corridor.
fn draw_map(o: &mut Overlay, w: &Wheels, origin: [f32; 2], side: f32, full: bool, k: f32) {
    let north = if full && !w.is_walking() { TRIPS[w.explore.selection].1.pin(&w.explore)[1] > 9_000.0 } else { w.car.pos.z > 9_000.0 };
    let (min_n, max_n) = if north { (-12_000.0, 60_000.0) } else { (-62_000.0, 10_000.0) };
    const MIN_E: f64 = -48_000.0;
    const MAX_E: f64 = 24_000.0;

    let pad = if full { (32.0 * k).min(side * 0.09) } else { 8.0 * k };
    let inner = side - 2.0 * pad;
    let to_px = |at: [f64; 2]| -> [f32; 2] {
        let u = ((at[0] - MIN_E) / (MAX_E - MIN_E)).clamp(0.0, 1.0) as f32;
        let v = (1.0 - (at[1] - min_n) / (max_n - min_n)).clamp(0.0, 1.0) as f32;
        [origin[0] + pad + u * inner, origin[1] + pad + v * inner]
    };

    o.panel(origin, [side, side], 10.0, UNEXPLORED_BG);

    if let Some(world) = &w.world {
        const BANDS: [[f32; 4]; 6] = [
            [0.045, 0.145, 0.225, 1.0], [0.11, 0.22, 0.19, 1.0], [0.14, 0.25, 0.21, 1.0],
            [0.21, 0.29, 0.26, 1.0], [0.29, 0.34, 0.32, 1.0], [0.42, 0.46, 0.45, 1.0],
        ];
        let unit = inner / 72.0;
        let first: u8 = if north { 0 } else { 50 };
        for &(row, a, b, band) in &world.relief.rows {
            if row < first || row >= first + 72 { continue }
            let x = origin[0] + pad + f32::from(a) * unit;
            let y = origin[1] + pad + f32::from(row - first) * unit;
            o.panel([x, y], [f32::from(b - a) * unit + 0.5, unit + 0.5], 0.0, BANDS[band as usize]);
        }
        let inside = |p: [f64; 2]| (MIN_E..=MAX_E).contains(&p[0]) && (min_n..=max_n).contains(&p[1]);
        for &[a, b] in &world.relief.roads {
            if inside(a) && inside(b) {
                o.line(to_px(a), to_px(b), if full { 1.8 } else { 1.0 }, [0.78, 0.81, 0.76, 0.62]);
            }
        }
    }
    let cell_m = 2.0 * NEAR_HALF / MAP_GRID as f64;
    let cell_px = (cell_m / (MAX_E - MIN_E)) as f32 * inner;
    for row in 0..MAP_GRID {
        let n = -NEAR_HALF + (row as f64 + 0.5) * cell_m;
        if !(min_n..=max_n).contains(&n) {
            continue;
        }
        for col in 0..MAP_GRID {
            if !w.explore.map.is_explored(col, row) {
                continue;
            }
            let e = -NEAR_HALF + (col as f64 + 0.5) * cell_m;
            if !(MIN_E..=MAX_E).contains(&e) {
                continue;
            }
            let p = to_px([e, n]);
            o.panel([p[0] - 0.5 * cell_px, p[1] - 0.5 * cell_px], [cell_px + 0.6, cell_px + 0.6], 1.0, EXPLORED_CELL);
        }
    }

    if full {
        for &(_, trip) in TRIPS {
            let at = trip.pin(&w.explore);
            if !(min_n..=max_n).contains(&at[1]) { continue }
            if matches!(trip, Trip::Door(_)) {
                hill_mark(o, to_px(at), 0.72);
                continue;
            }
            let [x, y] = to_px(at);
            o.panel([x - 4.0, y - 4.0], [8.0; 2], 4.0, FIND_CYAN);
        }
        let trip = TRIPS[w.explore.selection].1;
        if let Some(nav) = &w.explore.preview {
            let mut a = nav.path[0];
            for &b in nav.path.iter().step_by(8).skip(1).chain(nav.path.last()) {
                if (min_n..=max_n).contains(&a[1]) && (min_n..=max_n).contains(&b[1]) {
                    o.line(to_px(a), to_px(b), 6.0, [0.0, 0.93, 1.0, 1.0]);
                }
                a = b;
            }
        }
        if let Some(from) = w.explore.from {
            let [x,y] = to_px(from);
            o.ring([x,y],10.0,5.0,FIND_CYAN);
        } else if w.explore.pin.is_none() && let Trip::Tour(from,to) = trip {
            o.ring(to_px(from),9.0,4.0,GOLD);
            o.ring(to_px(to),10.0,5.0,FIND_CYAN);
        } else if w.explore.pin.is_none() && w.explore.preview.is_none() && let Trip::Sprint(i) = trip {
            for pair in COURSES[i].windows(2) {
                o.line(to_px(highway::SPINE[pair[0]].0), to_px(highway::SPINE[pair[1]].0), 5.0, GOLD);
            }
        }
    }
    for pair in highway::SPINE.windows(2) {
        if north { break }
        if full { o.line(to_px(pair[0].0), to_px(pair[1].0), 2.0, [0.5, 0.52, 0.55, 0.6]); }
        let (c0, r0) = super::explore::DiscoveryMap::cell_of(pair[0].0);
        let (c1, r1) = super::explore::DiscoveryMap::cell_of(pair[1].0);
        if w.explore.map.is_explored(c0, r0) || w.explore.map.is_explored(c1, r1) {
            o.line(to_px(pair[0].0), to_px(pair[1].0), if full { 2.5 } else { 1.8 }, ROAD_LINE);
        }
    }

    if full && !north && section(w.explore.selection)==3 {
        for (i,site) in w.explore.events.sites.iter().enumerate() {
            if let Some(s)=site { event_icon(o,to_px(s.at),0.68,s.kind,w.explore.events.records[i]>0); }
        }
        for (i, ramp) in w.jumps.ramps.iter().enumerate() {
            event_icon(o, to_px(ramp.at), 0.68, super::events::Kind::Jump, w.jumps.records.get(i).is_some_and(|&r| r > 0));
        }
    }
    let r = if full { 4.5 * k } else { 2.8 * k };
    // Keep names in two ordered columns. Each leader joins the matching map symbol.
    let label = |o: &mut Overlay, p: [f32; 2], name: &str, row: usize, right: bool, color: [f32; 4]| {
        if !full { return; }
        let size = (13.5 * k).min(side * 0.018);
        let x = origin[0] + side * if right { 0.97 } else { 0.03 };
        let y = origin[1] + side * if right { 0.18 + row as f32 * 0.065 } else { 0.60 + row as f32 * 0.044 };
        let end = x + (Overlay::text_width(name, size) + 5.0) * if right { -1.0 } else { 1.0 };
        o.line(p, [end, y - size * 0.5], 1.3, [color[0], color[1], color[2], 0.56]);
        o.text(name, [x, y], if right { Align::Right } else { Align::Left }, size, color);
    };
    let short_lookout = ["POTTER MARSH", "BELUGA PT", "WINDY CORNER", "BIRD PT", "TWENTY MILE", "PORTAGE LAKE"];
    for (i, lo) in LOOKOUTS.iter().enumerate() {
        if !north && w.explore.has_lookout(i) {
            let p = to_px(lo.at);
            o.panel([p[0] - r, p[1] - r], [2.0 * r, 2.0 * r], r, GOLD);
            label(o, p, short_lookout[i], i, true, GOLD);
        }
    }
    let short_fuel = ["SOUTH BAY FUEL", "INDIAN PUMP", "ALDER FUEL", "GLACIER FUEL"];
    for (i, stop) in FUEL_STOPS.iter().enumerate() {
        if !north && w.explore.has_fuel_stop(i) {
            let p = to_px(stop.island());
            o.panel([p[0] - r, p[1] - r], [2.0 * r, 2.0 * r], r, FUEL_GREEN);
            label(o, p, short_fuel[i], [0, 2, 4, 7][i], false, FUEL_GREEN);
        }
    }
    for (i, town) in TOWNS.iter().enumerate() {
        if !north && w.explore.has_town(i) {
            let p = to_px(town.at);
            o.panel([p[0] - r * 0.9, p[1] - r * 0.9], [1.8 * r, 1.8 * r], r, WHITE);
            label(o, p, town.name, [1, 3, 5, 6][i], false, WHITE);
        }
    }
    for (i, find) in FINDS.iter().enumerate() {
        if !north && w.explore.has_find(i) {
            let p = to_px(find.at);
            o.panel([p[0] - r * 0.8, p[1] - r * 0.8], [1.6 * r, 1.6 * r], r, FIND_CYAN);
        }
    }

    // Rally signs, each with the best time there on the big map.
    super::stages::marks(o, w, &super::stages::Map { to_px: &to_px, range: &|n| (min_n..=max_n).contains(&n), origin, side, r, full });

    // A hollow diamond stays visible around the player dot on arrival.
    let pos = w.frame().player.pos;
    let manifest = w.explore.manifest;
    let at = [pos.x, pos.z];
    let target = if full && !w.is_walking() {
        Some(w.explore.pin.unwrap_or(TRIPS[w.explore.selection].1.pin(&w.explore)))
    } else if let Some(race) = &w.explore.sprint {
        Some(race.gate().0)
    } else { manifest.target(at).map(|stop| stop.at) };
    if let Some(point) = target {
        let [x, y] = to_px(point);
        let d = r * 2.5;
        for a in [-d, d] {
            for b in [-d, d] {
                o.line([x + a, y], [x, y + b], 2.2 * k, GOLD);
            }
        }
    }

    // Player 1 marker (white) and optional Player 2 marker (gold).
    let p = to_px(at);
    let pr = if full { 5.5 * k } else { 3.5 * k };
    if (min_n..=max_n).contains(&at[1]) {
        o.panel([p[0] - pr, p[1] - pr], [2.0 * pr, 2.0 * pr], pr, WHITE);
    }
    if let Some(p2) = w.companion() {
        let q = to_px([p2.position().x, p2.position().z]);
        o.panel([q[0] - pr, q[1] - pr], [2.0 * pr, 2.0 * pr], pr, GOLD);
    }

    if full {
        let summary = if !w.is_walking() && let Some(route) = &w.explore.preview {
            format!("{:.1} MI", route.remaining / highway::MILE_M)
        } else {
            format!("LOOKOUTS {}/{}    TOWNS {}/{}    FINDS {}/{}",
                w.explore.found_lookouts(), LOOKOUTS.len(), w.explore.found_towns(), TOWNS.len(),
                w.explore.found_finds(), FINDS.len())
        };
        let size = (15.0 * k).min((side - 14.0) / Overlay::text_width(&summary, 1.0));
        o.text(&summary, [origin[0] + 0.5 * side, origin[1] + side - 10.0 * k], Align::Middle, size, WHITE);
        let title = if north { "MATANUSKA" } else if matches!(TRIPS[w.explore.selection].1, Trip::Sea(_)) { "TURNAGAIN ARM" } else { "SEWARD HWY" };
        let size = (16.0 * k).min((side - 16.0) / Overlay::text_width(title, 1.0));
        o.text(title, [origin[0] + 0.5 * side, origin[1] + 22.0 * k], Align::Middle, size, GOLD);
    }
    if full && !w.is_walking() { return }
    if let Some(point) = target {
        let cue = if let Some(race) = &w.explore.sprint {
            race.cue(at)
        } else if let Some(stop) = manifest.target(at) {
            manifest.cue(stop, w.is_walking(), w.explore.loading)
        } else { return };
        let cue = if w.panes() == 2 { format!("P1  {cue}") } else { cue };
        let left = if full { 0.5 * (o.width - side) } else { origin[0] };
        let available = if full { side } else { (o.width - 2.0 * left).min(600.0 * k) };
        let size = (17.0 * k).min((available - 52.0) / Overlay::text_width(&cue, 1.0));
        let width = Overlay::text_width(&cue, size) + 52.0;
        let x = if full { left + (side - width) * 0.5 } else { left };
        let y = if full { origin[1] + side + 6.0 } else { origin[1] - 2.0 * size - 5.0 };
        o.panel([x, y], [width, 2.0 * size], 6.0, UNEXPLORED_BG);
        // Relative bearing works at walking distance, where both dots occupy the same map pixel.
        let facing = w.person().map_or_else(|| w.car.att.forward().heading(), |person| person.heading);
        let bearing = guns_core::math::atan2(point[0] - at[0], point[1] - at[1]) - facing;
        let (s, c) = guns_core::math::sin_cos(bearing);
        let (dx, dy) = (s as f32 * 10.0, -c as f32 * 10.0);
        let (cx, cy) = (x + 20.0, y + size);
        for hand in [-0.72, 0.72] {
            o.line([cx + dx, cy + dy], [cx - dx * 0.65 + hand * dy, cy - dy * 0.65 - hand * dx], 3.0, GOLD);
        }
        o.text(&cue, [x + 40.0, y + 1.35 * size], Align::Left, size, GOLD);
    }
}

pub(super) fn routes_box(wide: f32, glass: Option<Glass>) -> [f32; 4] {
    let Some(g) = glass else { return [wide - 464.0, 326.0, wide - 160.0, 414.0] };
    // On glass the map is one of the two caps in the corner.
    cars::corner_boxes([wide - (g.edges[2] + 10.0) * g.unit(), (g.edges[1] + 6.0) * g.unit()], cars::glass_k(g.unit()), Device::Touch, false)[1]
}

/// Where the map's own lens is on the map's page, for a thumb.
pub(super) fn rally_box(wide: f32) -> [f32; 4] {
    [wide * 0.5 - 235.0, 42.0, wide * 0.5 - 63.0, 132.0]
}

pub(super) fn trip_box(wide: f32, i: usize) -> [f32; 4] {
    let span = (wide * 0.9).min(1_370.0);
    let left = (wide - span) * 0.5;
    let stops = [0.0, 0.19, 0.63, 0.82, 1.0];
    [left + stops[i] * span, 910.0, left + stops[i + 1] * span - 6.0, 988.0]
}

pub(super) fn dive_box(wide:f32,i:usize)->[f32;4] {
    let x=wide*0.5-208.+i as f32*142.;
    [x,120.,x+132.,190.]
}

pub(super) fn section_box(wide:f32,i:usize)->[f32;4] {
    let [x,_,r,_]=row_box(wide,0);
    // Keep the old Roam and Sea touch targets while making room for Events.
    let edges=[0.,0.18,0.375,0.525,0.715,0.845,1.];
    [x+(r-x)*edges[i],145.,x+(r-x)*edges[i+1]-4.,213.]
}

pub(super) fn row_box(wide: f32, i: usize) -> [f32; 4] {
    let width = (wide * 0.9).min(1_370.0);
    let left = (wide - width) * 0.5;
    let y = 222.0 + 73.0 * i as f32;
    [left, y, left + width - (width * 0.53).min(734.0) - 16.0, y + 69.0]
}

pub(super) fn garage_box(wide: f32) -> [f32; 4] {
    let right = (wide + (wide * 0.9).min(1_370.0)) * 0.5;
    [wide * 0.5 - 40.0, 42.0, right, 132.0]
}

pub(super) fn map_box(wide: f32) -> [f32;4] {
    let width = (wide*0.9).min(1370.0);
    let side = (width*0.53).min(734.0);
    let pad = (32.0_f32*1.2).min(side*0.09);
    let right = (wide+width)*0.5;
    [right-side+pad,145.0+pad,right-pad,145.0+side-pad]
}

pub(super) fn start_box(wide: f32) -> [f32;4] {
    let left = (wide-(wide*0.9).min(1370.0))*0.5;
    [left,42.0,wide*0.5-55.0,132.0]
}

fn road_book(o: &mut Overlay, w: &Wheels) {
    let width = (o.width * 0.9).min(1_370.0);
    let left = (o.width - width) * 0.5;
    let side = (width * 0.53).min(734.0);
    let col = width - side - 16.0;
    let size = (col / 26.0).min(22.5);
    o.panel([0.0; 2], [o.width, HEIGHT], 0.0, [0.012, 0.022, 0.034, 0.58]);
    let [x,y,r,b] = start_box(o.width);
    let (key,pan) = match w.device {
        Device::Touch => ("TAP","TAP MAP"),
        Device::Pad => ("X","R STICK"),
        Device::Remote => ("UP","LEFT RIGHT"),
        _ => ("SPACE","WASD"),
    };
    let title = if w.explore.from.is_some() { "CANCEL START" } else { "SET START" };
    let tip = if w.explore.route_error && matches!(TRIPS[w.explore.selection].1,Trip::Flags(_) | Trip::Door(_)) && !w.can_guide_car() {
        "RETURN TO FREE DRIVE".to_string()
    } else if w.explore.route_error { "NO ROAD   /   MOVE PIN".to_string() }
        else if w.explore.from.is_some() { "PICK FINISH".into() }
        else { "DROP PIN".into() };
    o.lens([x,y],[r-x,b-y],23.,CARD);
    if w.snow_offer.is_some() {
        o.text("P1   INVITES P2",[x+16.0,81.0],Align::Left,size,FIND_CYAN);
        o.text("RIDE TOGETHER?",[x+16.0,114.0],Align::Left,size*0.85,GOLD);
    } else {
        for (cap, words, top) in [(key,title,y+2.), (pan,tip.as_str(),y+46.)] {
            let dx = sheet::cap(o, [x+12.,top], 1., cap, true);
            o.text(words,[x+24.+dx,top+29.],Align::Left,size,WHITE);
        }
    }
    let rally = w.panes() == 1 && w.explore.pin.is_none() && w.explore.from.is_none() && matches!(TRIPS[w.explore.selection].1, Trip::Rally);
    let vehicle = if rally { super::Which::Rally } else { w.which };
    let car = vehicle.make();
    let drive = if car.drives_front == 0.0 { "RWD" } else if car.drives_front == 1.0 { "FWD" } else { "AWD" };
    let choose = if rally { "STAGE CAR" } else {
        match w.device {
            Device::Remote => "DOWN  CAR",
            Device::Pad => "Y  CAR",
            Device::Touch => "TAP  CAR",
            _ => "X  CAR",
        }
    };
    let [x, y, r, b] = garage_box(o.width);
    o.lens([x, y], [r - x, b - y], 23., CARD);
    if w.device != Device::Remote {
        // One more lens: the guide line to the nearest rally start, then on driving.
        let [x, y, r, b] = rally_box(o.width);
        o.lens([x, y], [r - x, b - y], 23., CARD);
        let how = match w.device { Device::Touch => "TAP", Device::Pad => "R3", _ => "R" };
        o.text("RALLY", [r - 18.0, 81.0], Align::Right, size, GOLD);
        o.text(how, [r - 18.0, 115.0], Align::Right, size * 0.85, WHITE);
    }
    let title = format!("{}   /   {choose}", vehicle.label());
    let specs = format!("{drive}   {:.0} KW   {:.0} KG   {:.0} CM TRAVEL", car.power / 1000.0, car.weight, car.reach * 100.0);
    let (title,specs) = match TRIPS[w.explore.selection].1 {
        Trip::Odyssey if w.explore.pin.is_none() && w.explore.from.is_none() =>
            ("RC ODYSSEY".into(), "SAUCER SPRINGS".into()),
        Trip::Snow(_) if w.explore.pin.is_none() && w.explore.from.is_none() =>
            ("ALYESKA RESORT".into(), "GIRDWOOD   /   REFINERY PARK".into()),
        Trip::Sea(kind) if w.explore.pin.is_none() && w.explore.from.is_none() => (kind.name().into(),kind.specs().into()),
        _ => (title,specs),
    };
    for (label, baseline, color) in [(&title, 81.0, GOLD), (&specs, 115.0, WHITE)] {
        let font = size.min((r - x - 36.0) / Overlay::text_width(label, 1.0));
        o.text(label, [r - 18.0, baseline], Align::Right, font, color);
    }
    draw_map(o, w, [left + width - side, 145.0], side, true, 1.2);
    let group=section(w.explore.selection);
    let dark=[0.045,0.06,0.06,1.];
    let [tx,ty,_,tb]=section_box(o.width,0);
    let [_,_,tr,_]=section_box(o.width,SECTIONS.len()-1);
    o.lens([tx,ty],[tr-tx,tb-ty],30.,CARD);
    let [lx,ly,lr,_]=row_box(o.width,0);
    let [_,_,_,lb]=row_box(o.width,entries(group).count()-1);
    o.lens([lx,ly],[lr-lx,lb-ly],26.,CARD);
    for (i,label) in SECTIONS.iter().enumerate() {
        let [x,y,r,b]=section_box(o.width,i);
        if group==i {o.lens([x+2.,y+3.],[r-x-4.,b-y-6.],26.,FIND_CYAN);}
        let font=size.min((r-x-12.)/Overlay::text_width(label,1.));
        o.text(label,[(x+r)*0.5,y+43.],Align::Middle,font,if group==i {dark}else{WHITE});
    }
    for (row,i) in entries(group).enumerate() {
        let (name,trip)=TRIPS[i];
        let [x,y,r,b]=row_box(o.width,row);
        let active=i==w.explore.selection;
        let ink=if active {dark}else{WHITE};
        if active {o.lens([x+3.,y+2.],[r-x-6.,b-y-4.],23.,GOLD);}
        let icon = matches!(trip,Trip::Sprint(_) | Trip::Rally | Trip::Zone(_));
        let room=col-44.-if matches!(trip,Trip::Flags(_)) {104.} else if icon {52.} else {0.};
        let font=(size*1.12).min(room/Overlay::text_width(name,1.));
        let tint=if active {dark}else{FIND_CYAN};
        let at=[x+39.,y+34.];
        match trip {
            Trip::Flags(n) => {
                let bits=w.explore.events.stamps.progress(n);
                for j in 0..3 {
                    let pos=[r-84.+j as f32*29.,y+34.];
                    if bits & (1<<j)!=0 {
                        glyph(o,pos,0.8,if active {dark}else{GOLD},&[[-11.,0.],[-3.,8.],[12.,-9.]]);
                    } else {
                        glyph(o,pos,0.8,tint,&[[-9.,13.],[-9.,-12.],[11.,-6.],[-9.,1.]]);
                    }
                }
            }
            Trip::Zone(n) => event_icon(o,at,1.08,super::events::SITES[n].1,w.explore.events.records[n]>0),
            Trip::Sprint(_) | Trip::Rally => {
                let [a,b]=at;
                o.line([a-12.,b-13.],[a-12.,b+14.],3.,tint);
                for j in 0..4 {
                    for k in 0..3 {
                        if (k+j)%2==0 {o.panel([a-11.+j as f32*6.,b-13.+k as f32*6.],[6.2;2],0.,tint);}
                    }
                }
            }
            _ => {}
        }
        o.text(name,[x+22.+if icon {48.}else{0.},y+44.],Align::Left,font,ink);
    }
    let keys=match w.device {Device::Pad=>"LB   /   RB",Device::Keyboard=>"K   /   J",_=>""};
    if w.snow_offer.is_none() && !keys.is_empty() && entries(group).count()<9 {
        let mut x = left + 12.;
        for key in keys.split_whitespace().filter(|k| *k != "/") {
            x += sheet::cap(o,[x,828.],1.2,key,false) + 12.;
        }
    }
    if let Some((_, device)) = w.snow_offer {
        let answer = match device {
            Device::Remote => "P2   CLICK JOIN   PLAY PASS",
            Device::Keyboard => "P2   ENTER JOIN   G PASS",
            _ => "P2   A JOIN   B PASS",
        };
        let cancel = match w.device {
            Device::Remote => "P1   PLAY CANCEL",
            Device::Keyboard => "P1   ESC CANCEL",
            _ => "P1   B CANCEL",
        };
        let [x, y, _, b] = trip_box(o.width, 0);
        let [_, _, r, _] = trip_box(o.width, 3);
        let mid = x + (r - x) * 0.4;
        for (l, right, text, ink) in [(x, mid - 3., cancel, FIND_CYAN), (mid + 3., r, answer, GOLD)] {
            o.panel([l, y], [right-l, b-y], 4., CARD);
            let font = size.min((right-l-16.) / Overlay::text_width(text, 1.));
            o.text(text, [(l+right)*0.5, y+46.], Align::Middle, font, ink);
        }
        return;
    }
    let action = match TRIPS[w.explore.selection].1 {
        _ if w.explore.from.is_some() => "DRIVE ROUTE".into(),
        _ if w.explore.pin.is_some() => "TRAVEL TO PIN".into(),
        Trip::Snow(_) if w.panes() == 2 => "INVITE P2".into(),
        Trip::Snow(_) => "GO TO ALYESKA".into(),
        Trip::Sea(c) if c.sub() => "DIVE".into(),
        Trip::Sea(_) => "SET SAIL".into(),
        Trip::Flags(_) | Trip::Door(_) if !w.can_guide_car() => "FREE DRIVE ONLY".into(),
        Trip::Door(_) => "DRIVE THERE".into(),
        Trip::Flags(i) if w.explore.events.stamps.progress(i)==7 => "VISIT".into(),
        Trip::Flags(_) => "DRIVE TO FLAG".into(),
        Trip::Tour(..) => "START TOUR".into(),
        Trip::Rally if w.panes() > 1 => "START GRAVEL SPRINT".into(),
        Trip::Zone(i) => {
            let best=w.explore.events.records[i];
            let unit=if super::events::SITES[i].1==super::events::Kind::Speed { "MPH" } else { "M" };
            if best>0 { format!("DRIVE   /   BEST {best} {unit}") } else if unit=="MPH" { "SPEED TRAP".into() } else { "DRIFT ZONE".into() }
        }
        Trip::Sprint(i) if i>=3 && w.explore.events.times[i-3]>0 =>
            format!("RACE   /   BEST {}",clock(w.explore.events.times[i-3])),
        Trip::Sprint(i) if i<3 && w.explore.best[i] > 0 => format!("RACE   /   BEST {}", clock(w.explore.best[i])),
        Trip::Sprint(_) => "ROAD SPRINT".into(),
        Trip::Odyssey => "RC ODYSSEY".into(),
        Trip::Roam(..) => "TRAVEL HERE".into(),
        Trip::Rally => "GRAVEL RALLY".into(),
    };
    let (go,back) = match w.device {
        Device::Touch => ("",""),
        Device::Pad => ("A","B"),
        Device::Remote => ("CLICK","PLAY"),
        _ => ("ENTER","ESC"),
    };
    for i in 0..4 {
        let [x, y, r, b] = trip_box(o.width, i);
        let (cx,cy)=((x+r)*0.5,(y+b)*0.5);
        o.lens([x,y],[r-x,b-y],37.,if i==1 {GOLD}else{CARD});
        match i {
            0 | 2 => {
                let sign=if i==0 {-1.}else{1.};
                glyph(o,[cx,cy],1.2,WHITE,&[[-5.*sign,-11.],[6.*sign,0.],[-5.*sign,11.]]);
            }
            1 => {
                let dx = if go.is_empty() { 0. } else { sheet::cap(o,[x+20.,cy-24.],1.2,go,false)+18. };
                let font=size.min((r-x-42.-dx)/Overlay::text_width(&action,1.));
                o.text(&action,[cx+dx*0.5,cy+font*0.4],Align::Middle,font,dark);
            }
            _ => {
                let span=Overlay::text_width(back,size);
                let dx=if back.is_empty() {0.} else {span*0.5+9.};
                glyph(o,[cx-dx,cy],1.,WHITE,&[[-9.,-9.],[9.,9.]]);
                glyph(o,[cx-dx,cy],1.,WHITE,&[[9.,-9.],[-9.,9.]]);
                if !back.is_empty() {o.text(back,[cx+16.,cy+size*0.4],Align::Middle,size,WHITE);}
            }
        }
    }
}

#[test]
fn mixed_labels_fit_their_own_pane_even_on_reconnect() {
    for size in [(1920,1080),(1024,768),(1080,1080),(720,1080)] {
        let k = size.1 as f32 / HEIGHT;
        let panes = guns_render::panes::cut(((size.0 as f32/k) as u32, HEIGHT as u32),2);
        for (seat,[x,y,w,_]) in panes.into_iter().enumerate() {
            for (flying,remote) in [(false,false),(false,true),(true,false),(true,true)] {
                for lost in [None,Some("RECONNECT OR PRESS A ON A SPARE")] {
                    let mut o = Overlay::new(size);
                    mixed_seat(&mut o,[x as f32,y as f32,w as f32],seat,flying,remote,false,lost);
                    let [l,t,r,b] = o.bounds();
                    assert!(l >= x as f32*k && r <= (x+w) as f32*k && t >= y as f32*k && b < (y+110) as f32*k);
                    if !flying && lost.is_none() { assert!(r < (x+w/2) as f32*k); }
                }
            }
        }
    }
}

#[test]
fn parked_rally_shortcuts_clear_the_centre_mirror() {
    let mut w = Wheels::open_world(&crate::Plain);
    w.which = super::Which::Rally;
    w.inside = true;
    for size in [(1920,1080),(1280,720),(1024,768),(844,390)] {
        let mut o = Overlay::new(size);
        let edge = parked_edge(&w,o.width-SAFE);
        invite_driver(&mut o,edge);
        cars::corner(&mut o,[edge,22.],1.,Device::Pad,true);
        exit_prompt(&mut o,Device::Pad,None,edge,None,false);
        let [x,_,r,_] = o.bounds();
        assert!(x>0. && r < 0.25*size.0 as f32);
    }
    w.inside = false;
    assert_eq!(parked_edge(&w,1500.),1500.);
}

#[test]
fn base_join_clears_the_corner_diagram_and_the_flight_controls() {
    for size in [(1920,1080),(1440,900),(1280,720),(390,844),(320,568)] {
        let mut o = Overlay::new(size);
        base_join(&mut o);
        let [l,t,r,b] = o.bounds();
        let k = size.1 as f32/HEIGHT;
        assert!(l>0. && r<size.0 as f32 && t>0. && b<(HEIGHT-225.)*k);
        assert!(r<0.48*size.0 as f32 || t>600.*k);
        assert!(o.smallest_text()>=10.);
    }
}

#[test]
fn the_name_of_a_place_stays_clear_of_the_buttons_above_and_below() {
    for size in [(1920,1080),(1280,720),(1440,900),(1024,768),(960,1080)] {
        let k = size.1 as f32 / HEIGHT;
        for door in &super::doors::DOORS {
            for device in [Device::Pad,Device::Remote,Device::Keyboard] {
                let part = |draw: &dyn Fn(&mut Overlay,f32)| { let mut o = Overlay::new(size); let edge = o.width-SAFE; draw(&mut o,edge); o.bounds() };
                let [x,y,r,_] = part(&|o,edge| exit_prompt(o,device,None,edge,Some(door.name),false));
                // Above it are the two caps in the corner, and nothing is drawn below it.
                let above = part(&|o,edge| { cars::corner(o,[edge,22.],1.,device,true); });
                assert!(above[3] <= y,"{size:?} {}: {y} under {}",door.name,above[3]);
                // Over the verge and not the road, even in half a screen.
                assert!(x > 0.42*size.0 as f32 && r <= size.0 as f32-0.9*SAFE*k,"{size:?} {}: {x} to {r}",door.name);
            }
        }
    }
}

#[test]
fn guest_invitation_fits_below_the_location_and_above_the_road() {
    for size in [(1920,1080), (1280,720), (1440,900), (1024,768), (720,1080)] {
        let mut o = Overlay::new(size);
        let edge = o.width-SAFE;
        invite_driver(&mut o,edge);
        let [left,top,right,bottom] = o.bounds();
        let k = size.1 as f32 / HEIGHT;
        assert!(left > size.0 as f32 * 0.70 && right < size.0 as f32 && top > 84.*k && bottom < 165.*k, "{size:?} {:?}", o.bounds());
        for device in [Device::Pad, Device::Remote, Device::Keyboard] {
            let mut exit = Overlay::new(size);
            let edge = exit.width-SAFE;
            exit_prompt(&mut exit, device, None,edge,None,false);
            let [x, y, r, b] = exit.bounds();
            assert!(x > size.0 as f32 * 0.70 && r < size.0 as f32 && y > bottom && b < 225.*k, "{size:?} {:?}", exit.bounds());
        }
    }
}

#[test]
fn parked_labels_follow_the_other_players_games_list() {
    use ParkedAction::*;
    use guns_core::{DeviceInput, button};
    for seat in 0..2 {
        for base in [true,false] {
            let mut w = Wheels::open_world(&crate::Plain);
            w.add_second_player(&crate::Plain);
            w.world.as_mut().unwrap().games.base = base;
            let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
            for key in [0,button::DOWN,button::B] {
                let mut party = [pad(0),pad(0),None,None];
                party[1-seat] = pad(key);
                assert!(w.games(&mut party).is_none());
                let games = &w.world.as_ref().unwrap().games;
                let shortcuts = key != button::DOWN;
                assert_eq!(games.list(1-seat).is_none(),shortcuts);
                let actions = parked_actions(seat,&w);
                // Changing the car is said by the cap in the corner of each driver's own picture, once.
                assert_eq!(actions[0],Some(("A",Walk)));
                assert_eq!(actions[1],(base && shortcuts).then_some(("B",Fly)));
                assert_eq!(actions[2],Some(("DOWN",Games)));
                assert_eq!(actions[3],match (shortcuts,seat,base) {
                    (true,0,_) => Some(("UP",Map)),
                    (true,1,false) => Some(("UP",Fly)),
                    _ => None,
                });
                assert_eq!(actions[4],Some(("R3",View)));
            }
            let mut party = [pad(0),pad(0),None,None];
            party[1-seat] = None;
            assert!(w.games(&mut party).is_none());
            assert_eq!(parked_actions(seat,&w)[2],None);
        }
    }
}

#[test]
fn either_parked_driver_can_ask_to_ski_unless_a_menu_owns_the_trip() {
    use guns_core::{DeviceInput, button};
    let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
    for host in 0..2 {
        let mut w = Wheels::free_drive(&crate::Plain,None);
        w.stand(super::doors::DOORS[0].at,0.,&crate::Plain);
        w.add_second_player(&crate::Plain);
        for key in [0,button::DOWN,button::B] {
            let mut party = [pad(0),pad(0),None,None];
            party[1-host] = pad(key);
            assert!(w.games(&mut party).is_none());
            let label = if key==button::DOWN { ParkedAction::Walk } else { ParkedAction::Ski };
            assert_eq!(parked_actions(host,&w)[0],Some(("A",label)));
            if key==button::DOWN {
                party[host] = pad(button::A);
                party[1-host] = pad(0);
                assert!(w.games(&mut party).is_none());
                assert!(w.invitation().is_none());
                assert_eq!(party[host].unwrap().pressed,button::A);
            }
        }
        let mut party = [pad(0),pad(0),None,None];
        party[1-host] = None;
        w.games(&mut party);
        assert_eq!(parked_actions(host,&w)[0],Some(("A",ParkedAction::Walk)));
        // The reconnecting pad is counted in this frame, before the HUD updates.
        party[1-host] = pad(0);
        party[host] = pad(button::A);
        assert!(w.games(&mut party).is_none());
        assert_eq!(w.invitation(),Some((host,crate::menu::Go::Alyeska)));
        assert_eq!(party[host].unwrap().pressed,0);
    }
}

#[test]
fn parked_controls_fit_both_halves_and_clear_the_input_underline() {
    for size in [(1920,1080),(1280,720),(1440,900),(1024,768),(390,844),(320,568),(844,390)] {
        let scale = size.1 as f32 / HEIGHT;
        let width = Overlay::new(size).width;
        for [x,y,w,h] in guns_render::panes::cut((width as u32, HEIGHT as u32),2) {
            let (mid,w) = (x as f32 + w as f32*0.5, w as f32);
            for seat in 0..2 {
                for (base,ski) in [(false,false),(true,false),(false,true)] {
                    let mut trip = Wheels::open_world(&crate::Plain);
                    if ski {
                        trip.stand(super::doors::DOORS[0].at,0.,&crate::Plain);
                        trip.add_second_player(&crate::Plain);
                    }
                    let games = &mut trip.world.as_mut().unwrap().games;
                    games.base = base;
                    games.connected = [true;2];
                    let mut o = Overlay::new(size);
                    let row = [mid,y as f32+70.,w];
                    seat_badge(&mut o,"P1   TURNAGAIN TOURER",row,WHITE,true);
                    let mut other = Overlay::new(size);
                    companion_badge(&mut other,row,1-seat,184_000.,[0.,-1.]);
                    assert!(other.bounds()[0] > o.bounds()[2]);
                    assert!(other.bounds()[2] < (mid+w*0.45)*scale);
                    assert!(o.bounds()[3] < (y as f32+100.)*scale);
                    if ski { assert_eq!(trip.ski_action(seat),Some(super::doors::DOORS[0].name)); }
                    parked_pad(&mut o,[mid,(y+h) as f32-82.,w],WHITE,seat,&trip);
                    let [l,t,r,b] = o.bounds();
                    assert!(l > (mid-w*0.45)*scale && r < (mid+w*0.45)*scale, "{size:?} {:?}",o.bounds());
                    assert!(t > y as f32*scale && b < (y+h) as f32*scale);
                }
            }
        }
    }
}

#[test]
fn moving_drivers_and_racers_have_no_control_strip() {
    let mut w = Wheels::open_world(&crate::Plain);
    w.add_second_player(&crate::Plain);
    w.world.as_mut().unwrap().games.connected = [true; 2];
    w.time = 5.;
    w.car.vel = V3::RIGHT * 9.;
    w.world.as_mut().unwrap().companion.as_mut().unwrap().car.vel = w.car.vel;
    for device in [Device::Pad, Device::Remote, Device::Keyboard] {
        w.device = device;
        w.world.as_mut().unwrap().companion.as_mut().unwrap().device = device;
        for seat in 0..2 {
            assert!(w.hint(seat,device,false,None).is_empty());
            assert!(w.hint(seat,device,false,Some("GET OUT")).contains("GET OUT"));
        }
        for kart in [false,true] {
            w.explore.kart = kart.then(super::atlas::KartHeat::default);
            let mut o = Overlay::new((1920,1080));
            draw_split(&mut o,&w,false,&crate::Plain);
            assert!(o.text_bounds()[3] < 240., "{device:?} kart={kart}: {:?}",o.text_bounds());
        }
    }
    w.explore.kart.as_mut().unwrap().release[1] = true;
    let mut o = Overlay::new((1920,1080));
    draw_split(&mut o,&w,false,&crate::Plain);
    assert!(o.text_bounds()[3] > 900.);
}

#[test]
fn split_cabin_prompts_clear_both_dashboards_and_move_back_outside() {
    let mut w = Wheels::open_world(&crate::Plain);
    w.add_second_player(&crate::Plain);
    w.world.as_mut().unwrap().games.connected = [true; 2];
    for learned in [0, u8::MAX] { for device in [Device::Pad, Device::Remote, Device::Keyboard] {
        w.lessons = super::lessons::Lessons::saved(learned);
        w.world.as_mut().unwrap().companion.as_mut().unwrap().lessons = super::lessons::Lessons::saved(learned);
        w.device = device;
        w.world.as_mut().unwrap().companion.as_mut().unwrap().device = device;
        for size in [(1920,1080), (1280,720), (1440,900), (1024,768)] {
            for inside in [[true,true], [true,false], [false,true], [false,false]] {
                w.inside = inside[0];
                w.world.as_mut().unwrap().companion.as_mut().unwrap().inside = inside[1];
                for navigation in [false,true] {
                    let mut overlay = Overlay::new(size);
                    draw_split(&mut overlay, &w, navigation, &crate::Plain);
                    let [left,top,right,bottom] = overlay.bounds();
                    assert!(left >= 0. && top >= 0. && right <= size.0 as f32 && bottom <= size.1 as f32);
                    let low = bottom / size.1 as f32;
                    if navigation || inside == [true,true] {
                        assert!(low < 0.25, "{size:?} {inside:?} bottom {low}");
                    } else {
                        assert!(low > 0.88, "exterior prompts were moved into the sky");
                    }
                }
            }
        }
    } }
}

#[test]
fn who_chooses_a_game_or_answers_has_the_corner_and_the_foot_for_it() {
    use guns_core::{button, DeviceInput};
    let mut w = Wheels::open_world(&crate::Plain);
    w.add_second_player(&crate::Plain);
    w.world.as_mut().unwrap().games.connected = [true; 2];
    let drawn = |w: &Wheels| { let mut o = Overlay::new((1920,1080)); drivers(&mut o,w,None); o.panels().map(|(b,_)| b[0]).collect::<Vec<_>>() };
    let press = |w: &mut Wheels, pressed| {
        let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
        assert!(w.games(&mut [pad(pressed),pad(0),None,None]).is_none());
    };
    let both = drawn(&w);
    assert!(both.iter().any(|x| *x < 960.) && both.iter().any(|x| *x > 960.), "each has CAR and MAP, and the lesson");
    press(&mut w,button::DOWN);
    assert!(asked(&w,0) && !asked(&w,1));
    let one = drawn(&w);
    assert!(!one.is_empty() && one.iter().all(|x| *x > 960.), "the first has the list, the second still drives");
    press(&mut w,button::A);
    assert!(w.invitation().is_some() && drawn(&w).is_empty(), "both look at the invitation");
}

#[test]
fn stacked_drivers_keep_the_middle_half_of_the_road_clear() {
    for (w,h) in [(320,568),(390,844),(430,932),(768,1024)] {
        let width = Overlay::new((w,h)).width.floor();
        for glass in [None,Some(Glass { tall:h as f32, edges:[0.,47.,0.,34.] })] {
            let (k,margin) = stacked_dials(width,glass);
            assert!(margin >= 10. && margin + 224.*k <= width*0.25 + 0.01);
            assert!(54.*k*h as f32/HEIGHT >= 16.);
        }
    }
}

#[test]
fn each_game_list_stays_inside_its_own_pane() {
    use guns_core::{DeviceInput, button};
    let mut w = Wheels::explore(&crate::Plain);
    w.add_second_player(&crate::Plain);
    // Different selections keep the collision prompt visible in both panes.
    for presses in [[button::X;2],[button::UP,button::DOWN],[button::A;2]] {
        let [first,second] = presses.map(|pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() }));
        assert!(w.games(&mut [first,second,None,None]).is_none());
        for size in [(1920,1080),(1280,720),(1024,768),(390,844),(844,390)] {
            for i in 0..2 {
                let mut o = Overlay::new(size);
                let [x,y,b,h] = guns_render::panes::cut((o.width as u32, HEIGHT as u32),2)[i].map(|v|v as f32);
                game_board(&mut o,[x,y,b,h],i,&w,Device::Pad);
                let [l,t,r,base] = o.text_bounds();
                let k = size.1 as f32 / HEIGHT;
                assert!(r>l && l>=x*k && r<=(x+b)*k && t>(y+104.)*k && base<(y+h-100.)*k, "{size:?} {i}");
            }
        }
    }
}

#[test]
fn partner_bearing_follows_each_camera_and_ignores_height() {
    let east = V3::RIGHT;
    let north = V3::FORWARD;
    assert_eq!(bearing(east, north), [1.,0.]);
    assert_eq!(bearing(east, -north), [-1.,0.]);
    assert_eq!(bearing(east + V3::UP*50., east - V3::UP), [0.,-1.]);
    assert_eq!(bearing(-east, east), [0.,1.]);
    for size in [(1920,1080),(1280,720),(1024,768),(390,844)] {
        let k = size.1 as f32 / HEIGHT;
        for i in 0..2 {
            for tip in [None,Some("DOWN THEN X TO CATCH UP"),Some("X THEN RB TO CATCH UP")] {
                let mut o = Overlay::new(size);
                let [x,y,w,h] = guns_render::panes::cut((o.width as u32, HEIGHT as u32),2)[i].map(|v|v as f32);
                partner(&mut o, [x+w*0.5,y+148.], 1-i, 184000., [-1.,0.], w, tip);
                let [l,t,r,b] = o.bounds();
                assert!(l>=x*k && r<=(x+w)*k && t>(y+110.)*k && b<(y+h-140.)*k);
            }
        }
    }
}

// Finds have a five-second notice on the exploration map. Give the driver
// just the first two seconds, leaving the map and discovery state alone.
fn chase_notice(n: &super::explore::Notice) -> bool {
    let cutoff = if FINDS.iter().any(|find| find.name == n.title) { 3.0 } else { 1.2 };
    n.left > cutoff
}

#[test]
fn a_find_clears_the_chase_view_after_two_seconds() {
    let mut n = super::explore::Notice { title: FINDS[0].name.into(), detail: String::new(), left: 5. };
    assert!(chase_notice(&n));
    n.left = 3.;
    assert!(!chase_notice(&n));
    n.title = "ARRIVED".into();
    assert!(chase_notice(&n));
}
