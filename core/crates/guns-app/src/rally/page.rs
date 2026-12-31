//! One look at the road ahead. The current bend leads the smaller following signs.

use super::Rally;
use crate::course::bends::{Note, Sharp, What};
use crate::course::page::{self, Room};
use crate::glass::Glass;
use crate::hud::{AMBER, CARD, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::scene::page::faded;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// Miles an hour in a metre a second.
const MPH: f64 = 2.236_936;

pub fn draw(o: &mut Overlay, r: &Rally, glass: Option<Glass>) {
    if let Some(other) = r.rival.as_deref() { return duel(o,[r,other]); }
    let room = Room::new(o.width, glass);
    let k = room.k;
    if let Some(finish) = &r.finish {
        return page::finish(o, &r.stage.course.title, finish);
    }
    let from = o.mark();
    if let Some(g) = glass {
        let u = HEIGHT / g.tall.max(1.0);
        for offset in [22.,30.] {
            let x = (g.edges[0]+offset)*u;
            o.line([x,(g.edges[1]+20.)*u],[x,(g.edges[1]+34.)*u],3.5*u,WHITE);
        }
    }
    let edge = glass.map_or(SAFE, |g| (g.edges[2] + 20.0) * HEIGHT / g.tall.max(1.0));
    let foot = HEIGHT - room.foot - if glass.is_some() { 80.0 * k } else { 0.0 };
    let (right, car) = (o.width - edge, &r.own.wheels.car);
    if !r.inside {
        o.text(&format!("{:.0}", (car.vel.length() * MPH).round()), [right - 62.0 * k, foot], Align::Right, 46.0 * k, WHITE);
        o.text(if r.hands.wheel.back { "MPH  R" } else { "MPH" }, [right - 52.0 * k, foot], Align::Left, 17.0 * k, QUIET);
    }
    if r.hands.is_paced() {
        // The scheme for the remote: what the middle does is by the number for the speed, always.
        let (long, y) = (150.0 * k, foot + 22.0 * k);
        o.line([right - long, y], [right, y], 5.0 * k, faded(WHITE, 0.25));
        let share = (r.hands.full / super::hands::FULL) as f32;
        if share > 0.0 {
            o.line([right - long * share, y], [right, y], 5.0 * k, GREEN);
        }
        let ink = if share > 0. { GREEN } else { QUIET };
        for x in [right-long-32.*k,right-long-19.*k] {
            for side in [-1.,1.] {
                o.line([x,y+side*9.*k],[x+8.*k,y],4.*k,ink);
            }
        }
    }
    o.shade_since(from, EDGE);

    let time = r.own.run.clock();
    if r.waits > 0. || time < 0.7 {
        start_lights(o,r.waits,k,o.width*0.5,room.top+56.*k);
    } else {
        strip(o,r.notes(),[room.top,k,0.,o.width],time,r.against_best(),None,1.0);
    }
    let fresh = 1.0 - (r.own.run.since / 1.6).clamp(0.0, 1.0) as f32;
    if fresh > 0.0 {
        let x = o.width*0.5;
        let y = HEIGHT*0.62;
        let ink = faded(AMBER, fresh);
        for side in [-1.,1.] {
            for up in [-1.,1.] {
                o.line([x+side*61.*k,y+up*20.*k],[x+side*36.*k,y],8.*k,ink);
            }
        }
    }
}

/// Keep the road clear. Each pane has a clock, the next turn and speed, then just the result.
fn duel(o: &mut Overlay, drivers: [&Rally;2]) {
    let panes = guns_render::panes::cut((o.width as u32,HEIGHT as u32),2);
    for (i, r) in drivers.iter().enumerate() {
        let [x,y,w,h] = panes[i].map(|n| n as f32);
        let k = (w/650.).min(h/720.).min(1.);
        let cx = x+w*0.5;
        let color = if i==0 { [0.16,0.72,1.,1.] } else { AMBER };
        let time = r.own.run.clock();
        if r.waits > 0. || time < 0.7 {
            // The timer replaces the lights here, above the cockpit mirror.
            start_lights(o,r.waits,k,cx,y+(26.+56.*0.85)*k);
            continue;
        }
        let mark = o.mark();
        if let Some(done) = &r.finish {
            let cy = y+h*0.30;
            o.lens([cx-170.*k,cy-66.*k],[340.*k,132.*k],24.*k,CARD);
            let win = drivers[1-i].finish.as_ref().is_some_and(|f| done.seconds <= f.seconds);
            let hundredths = (done.seconds * 100.).round() as u32;
            let result = format!("{}:{:02}.{:02}",hundredths/6000,hundredths/100%60,hundredths%100);
            o.text(&result,[cx,cy+18.*k],Align::Middle,44.*k,if win { GREEN } else { WHITE });
            for a in 0..8 {
                for b in 0..2 {
                    if (a+b)%2==0 {
                        o.panel([cx+(a as f32-4.)*14.*k,cy+(b as f32-6.)*14.*k],[14.*k,14.*k],0.,WHITE);
                    }
                }
            }
        } else {
            strip(o,r.notes(),[y+26.*k,k*0.85,x,w],time,None,Some(color),1.0);
            if !r.inside {
                let speed = r.own.wheels.car.vel.length()*MPH;
                o.text(&format!("{speed:.0}"),[x+w-92.*k,y+h-48.*k],Align::Right,48.*k,WHITE);
                o.text("MPH",[x+w-82.*k,y+h-48.*k],Align::Left,18.*k,QUIET);
            }
        }
        o.shade_since(mark,EDGE);
    }
}

fn start_lights(o: &mut Overlay, waits: f64, k: f32, x: f32, y: f32) {
    o.lens([x-121.*k,y-40.*k],[242.*k,80.*k],40.*k,CARD);
    for i in 0..3 {
        let lit = waits <= f64::from(3-i);
        let ink = if waits <= 0. { GREEN } else if lit { [1.,0.09,0.035,1.] } else { faded(WHITE,0.18) };
        let cx = x + (i as f32-1.)*75.*k;
        o.panel([cx-25.*k,y-25.*k],[50.*k,50.*k],25.*k,ink);
        if lit { o.ring([cx,y],29.*k,2.*k,faded(ink,0.55)); }
    }
}

// One continuous lens. Reserve space for a split delta even before
// the first gate so the first arrow stays put when the delta arrives.
// `show` is how much of it is there: the stages in Free Drive fade it out.
pub(crate) fn strip(o: &mut Overlay, notes: &[Note], [top,scale,left,wide]: [f32;4],
         time: f64, against: Option<f64>, team: Option<Ink>, show: f32) {
    let show = show.clamp(0., 1.);
    let c = |ink: Ink| faded(ink, show);
    let clock = page::clock(time);
    let delta = against.map(|d| format!("{d:+.1}"));
    let clock_width = Overlay::text_width(&clock,32.).max(162.)
        .max(delta.as_ref().map_or(0.,|s| Overlay::text_width(s,21.)))+54.;
    let width = |n: &Note| if n.what == What::Crest { 112. } else { 170. };
    let factor = |i| if i == 0 { 1. } else { 0.72 };
    let total = clock_width + notes.iter().enumerate().map(|(i,n)| width(n)*factor(i)).sum::<f32>();
    let k = scale.min((wide-40.).max(1.) / total);
    let start = left+(wide-total*k)*0.5;
    let y = top+56.*k;
    let cx = start+clock_width*k*0.5;
    o.lens([start,top],[total*k,112.*k],48.*k,c(CARD));
    if let Some(color) = team {
        o.line([cx-54.*k,y+39.*k],[cx+54.*k,y+39.*k],5.*k,c(color));
    }
    let baseline = if delta.is_some() { 2. } else { 16. };
    o.text(&clock,[cx,y+baseline*k],Align::Middle,32.*k,c(WHITE));
    if let Some(words) = delta {
        o.text(&words,[cx,y+35.*k],Align::Middle,21.*k,c(if against.unwrap_or_default()<0. { GREEN } else { QUIET }));
    }
    let mut x = start+clock_width*k;
    for (i,n) in notes.iter().enumerate() {
        let u = factor(i)*k;
        let w = width(n)*u;
        o.line([x,y-30.*u],[x,y+30.*u],2.*k,c(faded(WHITE,0.28)));
        let (number,ink) = match n.what {
            What::Bend { sharp: Sharp::Hairpin, .. } => ("1", c([1.,0.26,0.11,1.])),
            What::Bend { sharp: Sharp::Tight, .. } => ("2", c(AMBER)),
            What::Bend { sharp: Sharp::Plain, .. } => ("3", c(WHITE)),
            What::Bend { sharp: Sharp::Easy, .. } => ("4", c(GREEN)),
            What::Crest => ("", c(WHITE)),
        };
        arrow(o,n,[x+53.*u,y],35.*u,ink);
        if let What::Bend { tightens, long, .. } = n.what {
            let cx = x+126.*u;
            o.text(number,[cx,y+18.*u],Align::Middle,51.*u,ink);
            if tightens {
                // Two converging marks under the grade. A long bend has a single bar.
                for side in [-1.,1.] {
                    for v in [26.,40.] {
                        o.line([cx+side*21.*u,y+v*u],[cx+side*8.*u,y+33.*u],4.*u,c(AMBER));
                    }
                }
            } else if long {
                o.line([cx-21.*u,y+33.*u],[cx+21.*u,y+33.*u],4.*u,ink);
            }
        }
        x += w;
    }
}

fn arrow(o: &mut Overlay, note: &Note, [x, y]: [f32; 2], r: f32, ink: Ink) {
    let What::Bend { right, sharp, .. } = note.what else {
        // Up, over and down.
        for (a, b) in [([-1.0, 0.7], [-0.3, -0.4]), ([-0.3, -0.4], [0.3, -0.4]), ([0.3, -0.4], [1.0, 0.7])] {
            o.line([x + a[0] * r, y + a[1] * r], [x + b[0] * r, y + b[1] * r], 0.24 * r, ink);
        }
        return;
    };
    let hand = if right { 1.0 } else { -1.0 };
    let turn: f32 = match sharp { Sharp::Easy => 0.6, Sharp::Plain => 1.05, Sharp::Tight => 1.6, Sharp::Hairpin => 2.9 };
    // Up from the foot, and round.
    let round = r * 0.62;
    let foot = [x - hand * 0.45 * r, y + r];
    let bend = [foot[0], y + if sharp == Sharp::Hairpin { -0.2 * r } else { 0.25 * r }];
    o.line(foot, bend, 0.24 * r, ink);
    let at = |a: f32| [bend[0] + hand * round * (1.0 - a.cos()), bend[1] - round * a.sin()];
    const PARTS: usize = 8;
    (0..PARTS).for_each(|i| o.line(at(turn * i as f32 / PARTS as f32), at(turn * (i + 1) as f32 / PARTS as f32), 0.24 * r, ink));
    let (sin, cos) = turn.sin_cos();
    let way = [hand * sin, -cos];
    let end = at(turn);
    let tip = [end[0] + way[0] * 0.55 * r, end[1] + way[1] * 0.55 * r];
    o.line(end, tip, 0.24 * r, ink);
    for side in [-1.0, 1.0] {
        let back = [tip[0] - way[0] * 0.42 * r - way[1] * side * 0.42 * r, tip[1] - way[1] * 0.42 * r + way[0] * side * 0.42 * r];
        o.line(tip, back, 0.24 * r, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_signs_fit_a_phone_and_a_television() {
        let bend = |sharp, right, tightens| What::Bend { sharp, right, tightens, long: !tightens };
        let notes = [bend(Sharp::Hairpin,true,true), What::Crest, bend(Sharp::Plain,false,false),
            bend(Sharp::Easy,true,false), bend(Sharp::Tight,false,true)]
            .map(|what| Note { what, from: 0., to: 32., radius: 21. });
        for size in [(390,844),(844,390),(1280,720),(1920,1080)] {
            for count in 0..=notes.len() {
                let mut o = Overlay::new(size);
                let wide = o.width;
                strip(&mut o,&notes[..count],[70.,1.75,0.,wide],615.2,Some(-12.4),None,1.0);
                let [l,t,r,b] = o.bounds();
                assert!(l >= 0. && t > 0. && r <= size.0 as f32 && b < size.1 as f32 * 0.38);
                let [left,_,right,_] = o.text_bounds();
                assert!(right-left < 0.9 * size.0 as f32);
            }
        }
    }
}
