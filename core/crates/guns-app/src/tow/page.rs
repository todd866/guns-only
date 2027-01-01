//! What is written over the picture: how much room there is at each tip, what can be done, and how it went.

use super::body::Part;
use super::rules::{NEAR, ROOM, WALK, WATCHED};
use super::{Stage, Tow, Went};
use crate::back::page::{card, feet, fit, scale};
use crate::crew::page::badge;
use crate::glass::Glass;
use crate::hud::{EDGE, GREEN, SAFE, WHITE};
use crate::sheet;
use crate::land::Land;
use crate::scene::page::{operator, others};
use crate::teach::play::Seat;
use crate::teach::sofa::{self, Sofa, Who};
use guns_core::Device;
use guns_core::units::to_ft;
use guns_render::Camera;
use guns_render::overlay::{Align, HEIGHT, Overlay};

pub struct View<'a> {
    pub camera: &'a Camera,
    pub glass: Option<Glass>,
    pub sofa: &'a Sofa,
    pub time: f64,
    pub land: &'a dyn Land,
}

fn role(o: &mut Overlay, [x, y]: [f32; 2], place: usize, driver: bool, gone: bool) {
    let name = if gone { "RECONNECT" } else if driver { "TUG DRIVER" } else { "WING WALKER" };
    let width = Overlay::text_width(name, 30.) + 84.;
    let left = x - width * 0.5;
    sheet::card(o, [left, y - 28.], [width, 56.]);
    badge(o, [left + 30., y], Some(place), gone, 44.);
    o.text(name, [left + 64., y + 10.], Align::Left, 30., WHITE);
}

pub fn draw(o: &mut Overlay, t: &Tow, v: &View) {
    let k = scale(v.glass);
    if let Some(g) = v.glass {
        let point = HEIGHT / g.tall.max(1.0);
        let from = o.mark();
        o.text("MENU", [(g.edges[0] + 20.0) * point, (g.edges[1] + 34.0) * point], Align::Left, 14.0 * point, WHITE);
        o.shade_since(from, EDGE);
    }
    let foot = HEIGHT - if v.glass.is_some() { 150.0 } else { 60.0 };
    if t.stage == Stage::Over {
        let rows = told(&t.went);
        let press = press(t.devices[0]);
        let next = if t.many() > 1 { "AGAIN, THE OTHER WAY ROUND" } else { "AGAIN" };
        return card(o, "INTO LINE", &rows, &[(press,next)], k);
    }

    let device = t.driver.or(t.by_the_wing).map_or(Device::None, |i| t.devices[i]);
    let mut actions = Vec::new();
    if t.stage == Stage::There {
        if !t.chocks || !t.jet.hooked { actions.push((press(device),"CHOCKS IN")); }
        if t.jet.hooked { actions.push((other(device),"BAR OFF")); }
    } else if t.stop.is_some() && t.touch.is_none() && t.is_still() && t.drives() && device != Device::Touch {
        let back = match device { Device::Pad => "Y", Device::Remote => "PLAY / PAUSE", _ => "R" };
        actions.push((back,"TEN FEET BACK"));
    }
    let (words,warns) = if actions.is_empty() { hint(t) } else { (String::new(),false) };
    let voices = usize::from(!t.voice.hers.is_empty()) + usize::from(t.voice.other.is_some());
    let show_hint = !words.is_empty() && voices < 2 && !(words == "STOP" && voices > 0);
    let foot = if !show_hint && actions.is_empty() { foot } else { HEIGHT * 0.80 };
    let top = operator(o, &t.voice, k, foot);
    others(o, &t.voice, k, top - 18.0 * k);
    let mid = o.width*0.5;
    if !actions.is_empty() {
        sheet::keys(o, mid, HEIGHT*0.90, o.width-40., k, &actions);
    } else if show_hint {
        sheet::reading(o, [mid,HEIGHT*0.90], fit(&words,26.*k,o.width-66.)/26., &words, warns);
    }
    // Who is who, and what they have to try.
    let mut room = 2usize.saturating_sub(voices + usize::from(show_hint || !actions.is_empty()));
    let has = |who: Option<usize>, seat: Seat| who.and_then(|i| v.sofa.play(i)).is_some_and(|p| p.seat == seat && p.fresh());
    let mut top = 60.0;
    for (i, (who, seat)) in [(t.driver, Seat::Wheels), (t.by_the_wing, Seat::Wing)].into_iter().enumerate() {
        let Some(place) = who else { continue };
        let inset = (SAFE + 270.).min(o.width * 0.25);
        let at = if v.glass.is_some() { [o.width * 0.5, 100.0 + top] } else if t.many() > 1 { [if i == 0 { inset } else { o.width - inset }, 130.0] } else { [o.width * 0.5, 40.0] };
        if t.many() > 1 {
            let gone = if i == 0 { !t.drives() } else { !t.walks() };
            if gone || voices == 0 && !show_hint && actions.is_empty() {
                role(o, [at[0], at[1]-25.], place, i == 0, gone);
            } else {
                badge(o, [at[0], at[1]-25.], Some(place), false, 44.);
            }
        }
        if room > 0 && has(who, seat) {
            room -= 1;
            sofa::draw(o, v.sofa, &Who { place, device: t.devices[place], plain: false, comfort: &Default::default(), scale: k }, v.time, at);
        }
        top += 170.0 * k;
    }
    rooms(o, t, v, k);
}

/// Feet at whatever is near enough to be worth a look, beside the part that it is about.
fn rooms(o: &mut Overlay, t: &Tow, v: &View, k: f32) {
    let speed = t.jet.speed.abs();
    if speed > 0.0 {
        sheet::reading(o, [o.width*0.5,HEIGHT*0.82], k, &format!("{:.0} MPH", speed*2.237), speed > WALK);
    }
    let mut parts = Part::ALL.into_iter().enumerate().collect::<Vec<_>>();
    parts.sort_by(|(a,_),(b,_)| t.rooms[*a].0.total_cmp(&t.rooms[*b].0));
    for (i, part) in parts {
        let (far, _) = t.rooms[i];
        let watched = t.walker.is_at(part);
        let least = if watched { WATCHED } else { ROOM };
        if far > ROOM * if matches!(part, Part::Tail | Part::Nose) { 1.1 } else { 1.6 } {
            continue;
        }
        let Some((x, y)) = v.camera.project(f64::from(o.width / HEIGHT), t.tip(part, v.land)) else { continue };
        let at = [(x as f32 + 1.0) * 0.5 * o.width, (1.0 - y as f32) * 0.5 * HEIGHT];
        if !(40.0..o.width - 40.0).contains(&at[0]) || !(60.0..HEIGHT - 60.0).contains(&at[1]) {
            continue;
        }
        sheet::reading(o, [at[0],at[1]-38.*k], k, &format!("{:.0} FT", to_ft(far).floor()), far < least);
        if watched {
            o.ring(at, 9.0 * k, 3.0, GREEN);
        }
    }
}

fn press(device: Device) -> &'static str {
    match device {
        Device::Pad => "Ⓐ",
        Device::Remote => "MIDDLE",
        Device::Touch => "TAP LEFT",
        _ => "SPACE",
    }
}
fn other(device: Device) -> &'static str {
    match device {
        Device::Pad => "Ⓧ",
        Device::Remote => "PLAY / PAUSE",
        Device::Touch => "TAP RIGHT",
        _ => "X",
    }
}

fn hint(t: &Tow) -> (String, bool) {
    if t.touch.is_some() {
        return ("BACK A LITTLE, AND NOBODY SAW IT".into(), true);
    }
    if t.stop.is_some() {
        return if t.is_still() && t.drives() {
            ("GO ON WHEN YOU HAVE LOOKED".into(), false)
        } else { ("STOP".into(), true) };
    }
    let (far, turned) = t.off();
    if far < 9.0 {
        return (if far < NEAR { "STOP HERE".into() } else { format!("{} TO THE MARK", feet(far).to_uppercase()) }, turned.abs() > super::rules::STRAIGHT);
    }
    (String::new(), false)
}

/// How it went, line by line, and whether that was right.
pub fn told(w: &Went) -> Vec<(String, bool)> {
    let mut all = Vec::new();
    if w.touches > 0 {
        all.push((format!("It touched something {}.", times(w.touches)), false));
    }
    let (far, what, part) = w.nearest;
    if far < 60.0 {
        all.push((format!("Alone: {} ({} to {what}). Rule: 25.", feet(far), part.name()), far >= ROOM));
    }
    let (far, what, part) = w.watched;
    if far < 25.0 {
        all.push((format!("Watched: {} ({} to {what}). Rule: 10.", feet(far), part.name()), far >= WATCHED));
    }
    if w.stops > 0 {
        all.push((format!("Stop said {}. Went on {} at most.", times(w.stops), feet(w.ran_on)), true));
    }
    if w.fast > 2.0 {
        all.push((format!("Faster than a walk for {:.0} seconds.", w.fast), false));
    }
    if w.bangs > 0 {
        all.push((format!("The bar banged {}.", times(w.bangs)), w.bangs < 4));
    }
    if w.turned {
        all.push(("The nose wheel was turned past its red mark.".into(), false));
    }
    all.push(if w.rolled > 0.0 { (format!("Bar off before chocks. Rolled {}.", feet(w.rolled)), false) } else { ("Chocks in, then the bar off.".into(), true) });
    all.push((format!("The nose wheel is {} from the mark.", feet(w.off.0)), w.off.0 < NEAR));
    all
}

fn times(n: u32) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

#[test]
fn tow_roles_stay_in_their_half_above_the_lessons() {
    for width in [1280, 1440, 1920, 2560] {
        for (place, driver) in [(0, true), (1, false), (1, true), (0, false)] {
            for gone in [false, true] {
                let mut o = Overlay::new((width, 1080));
                let inset = (SAFE + 270.).min(o.width * 0.25);
                let x = if driver { inset } else { o.width - inset };
                role(&mut o, [x, 105.], place, driver, gone);
                let [left, top, right, bottom] = o.bounds();
                assert!(left >= SAFE && right <= o.width - SAFE && top >= 54. && bottom < 150.);
                assert!(if driver { right < o.width * 0.5 } else { left > o.width * 0.5 });
            }
        }
    }
}
