//! The same sight and aircraft as the open pilot view, viewed through
//! the optical window. The range solution always stays on its own ray.
use super::*;
use crate::dogfight::page::{self, Contact};

fn instrument(o: &Overlay, s: &Shown) -> Option<Instrument> {
    Instrument::for_eye(s,o.width)
}

/// Size projected marks in the same angular units as the other instruments.
/// The open display and the padlock strip retain their touch sizes.
pub(crate) fn sight_size(o: &Overlay, s: &Shown) -> f32 {
    if fight_glass(s) || s.padlock.is_some() && fitted(s) {
        return instrument(o,s).map_or(1.0,|g| g.k);
    }
    glass::marks(s.glass.as_ref())
}

pub(crate) fn fits_sight(o: &Overlay, s: &Shown, [x,y]: [f32;2], margin: f32) -> bool {
    !(fight_glass(s) || s.padlock.is_some()) || instrument(o,s).is_some_and(|g| {
        let [l,t,r,b] = g.clip;
        x > l+margin && x < r-margin && y > t+margin && y < b-margin
    })
}

/// The steering cue belongs to the jet. Turning the camera must not
/// recalculate its bearing from the centre of the monitor.
pub(crate) fn contact(o: &Overlay, s: &Shown, him: V3) -> Option<Contact> {
    let g = instrument(o,s)?;
    let [l,t,r,b] = aperture(s,o.width)?;
    if let Some([x,y]) = shows_at(s,o.width,him)
        && x > l+12.0*g.k && x < r-12.0*g.k && y > t+12.0*g.k && y < b-12.0*g.k {
        return Some(Contact::Visible([x,y]));
    }
    let v = s.frame.player.att.unrotate(him-s.camera.eye);
    let (x,y) = (v.x as f32,-v.y as f32);
    let length = x.hypot(y);
    let way = if length > 1e-4 { [x/length,y/length] } else { [0.0,1.0] };
    // Stay between the readouts and below the heading box.
    let distance = 74.0 / way[0].abs().max(way[1].abs());
    let p = g.at(way[0]*distance,way[1]*distance);
    let at = g.image(p);
    let tip = g.image([p[0]+way[0]*g.k,p[1]+way[1]*g.k]);
    let (dx,dy) = (tip[0]-at[0],tip[1]-at[1]);
    let d = dx.hypot(dy).max(1e-6);
    let way = [dx/d,dy/d];
    Some(Contact::Outside { at, way })
}

pub(in crate::hud::combiner) fn contact_at(o: &Overlay, s: &Shown) -> Option<[f32;2]> {
    if !s.fight.0.phase.is_on() { return None; }
    match contact(o,s,s.fight.0.seen()?)? {
        Contact::Visible(at) | Contact::Outside { at, .. } => Some(at),
    }
}

impl Instrument {
    /// A close pass keeps a single attitude reference. The glass has less
    /// space than the open sight, especially when the eye is off centre.
    pub(super) fn reserve(&mut self, o: &Overlay, s: &Shown) -> bool {
        self.scales = s.settings.scales;
        if !s.fight.0.phase.is_on() { return false; }
        let cue = page::solution(o,s);
        let mark = cue.map(|(_,p)| p).or_else(|| page::fallback_cross(o,s));
        let contact = s.fight.0.seen().and_then(|him| contact(o,s,him));
        let reserved = match contact {
            Some(Contact::Visible(at)) => (Some(at),37.0),
            Some(Contact::Outside {at,..}) => (Some(at),21.0),
            None => (None,0.0),
        };
        self.keep = [reserved,(mark,23.0)];
        cue.is_some_and(|(a,_)| a.in_range())
    }

    pub(super) fn warning(&self, o: &mut Overlay, s: &Shown) -> bool {
        if !s.fight.0.phase.is_on() { return false; }
        let Some(alert) = page::warning(s) else { return false };
        let counted;
        let text = if !s.frame.gcas.flying && s.frame.pilot.blackout_left > 0.0 {
            counted = format!("{alert} {:.0} S",s.frame.pilot.blackout_left.ceil());
            &counted
        } else { alert };
        let pull = page::terrain(s) && !s.frame.gcas.flying;
        let width = Overlay::figures_width(text,19.0);
        let half = width*0.5 + if pull { 16.0 } else { 2.0 };
        let at = self.at(0.0,-142.0);
        if !self.visible(at,half*self.k,14.0*self.k) || !self.clear(at,half,14.0) { return false; }
        if pull {
            for sign in [-1.0,1.0] {
                let x = -half+12.0;
                self.line(o,self.at(x-10.0,-142.0+sign*10.0),self.at(x+10.0,-142.0-sign*10.0),3.0*self.k,AMBER);
            }
        }
        self.text(o,text,self.at(if pull {14.0} else {0.0},-142.0),19.0,AMBER);
        true
    }

    pub(super) fn fight_data(&self, o: &mut Overlay, s: &Shown, ink: Ink) {
        let jet = &s.frame.player;
        let fight = s.fight.0;
        let metric = s.settings.comfort.metric;
        let right = |dy| self.at(139.0,dy);
        let low = jet.agl < 500.0*FT || page::terrain(s);
        if low {
            let height = if metric { jet.agl } else { to_ft(jet.agl) };
            self.text(o,&format!("AGL {:.0}",height.max(0.0)),right(132.0),16.0,AMBER);
        }
        if fight.show_ammo() && jet.surfaces.gear <= 0.0 {
            let ink = if jet.ammo < 60 { AMBER } else { WHITE };
            self.text(o,&format!("GUN {:03}",jet.ammo),self.at(0.0,160.0),17.0,ink);
        }
        if !fight.phase.is_on() || page::terrain(s) { return; }
        let Some(to) = fight.seen().map(|p| p-jet.pos) else { return };
        let range = crate::hud::awareness::range(to.length(),metric);
        self.text(o,&range,right(156.0),17.0,WHITE);
        if !low && let Some(other) = s.frame.jet(crate::mission::rejoin::LEADER) {
            let rate = closure(to,jet.vel,other.vel);
            let closing = (if metric { rate*3.6 } else { to_kt(rate) }).round() as i32;
            self.text(o,&format!("VC {closing:+}"),right(132.0),15.0,ink);
        }
    }
}
