//! Pilot's view through the framed combiner. The projected scales are fixed to
//! the instrument. The horizon, attitude bars and velocity vector are directions
//! on the sky. Head movement changes the part of the projection the pilot sees.
use super::*;

mod fight;
mod optics;
pub(crate) use fight::{contact, fits_sight, sight_size};
pub(super) use fight::contact_at;

// Keep the same stencil from initial through rollout. A shoulder check
// still leaves the glass behind.
fn eagle_pattern(s: &Shown) -> bool {
    s.circuit.is_some() && !s.frame.player.surfaces.viper_panel
        && !s.frame.taxi.on
        && (s.frame.approach.leg == Leg::RollOut || (!s.frame.player.on_ground
            && matches!(s.frame.approach.leg, Leg::Initial | Leg::Break | Leg::Downwind | Leg::Base | Leg::Final)))
}

pub(crate) fn active(s: &Shown) -> bool {
    if s.fight.0.phase.combat_view() { return fight_glass(s); }
    if projected(s) && eagle_pattern(s) { return true; }
    if projected(s) && s.frame.approach.leg == Leg::Final && !s.frame.player.on_ground
        && !s.fight.0.phase.has_him() && s.mission.is_none() && s.learn.play.is_none()
        && !s.learn.no_runway && s.sees(Item::Runway) && s.sees(Item::Ladder)
    { return true; }
    projected(s) && !s.fight.0.phase.has_him() && s.learn.play.is_none() && s.learn.landing.is_none()
        && s.mission.is_none() && !s.frame.taxi.on && !s.frame.player.on_ground
        && s.frame.approach.leg == Leg::None && s.frame.approach.speed <= 0.0
        && !s.learn.teacher.busy() && !s.learn.way_out
}

const SPEED_STEP: f64 = 10.0;
const TAPE_PITCH: f32 = 12.5;
const TAPE_REACH: f32 = 110.0;

struct Instrument {
    lens: optics::Lens,
    x: f32,
    y: f32,
    k: f32,
    clip: [f32;4],
    scales: bool,
    lettering: f32,
    // Two moving objects can cross the same column independently.
    keep: [(Option<[f32;2]>,f32);2],
}

impl Instrument {
    #[cfg(test)]
    fn new([l,t,r,b]: [f32;4], width: f32) -> Option<Self> {
        let k = ((r-l)/420.0).min((b-t)/386.0);
        // A head turn should carry the scale off the side. Never slide it
        // into the velocity vector to keep a clipped number on screen.
        let clip = [l.max(3.0),t.max(3.0),r.min(width-3.0),b.min(HEIGHT-3.0)];
        (k >= 0.25 && clip[2]>clip[0] && clip[3]>clip[1])
            .then_some(Self { lens:optics::Lens::flat(), x:(l+r)*0.5, y:(t+b)*0.5, k, clip, scales:true, lettering:1.0, keep:[(None,0.0);2] })
    }

    // A finer stencil buys back sky on a large combiner. Preserve the
    // original lettering on small screens and never change a sight angle.
    fn fit_letters(&mut self, height: f32) {
        let primary = 21.0*self.k*height/HEIGHT;
        self.lettering = (15.0/primary).clamp(0.77,1.0);
    }

    fn at(&self, x: f32, y: f32) -> [f32;2] {
        [self.x+x*self.k, self.y+y*self.k]
    }

    fn text(&self, o: &mut Overlay, value: &str, at: [f32;2], size: f32, ink: Ink) {
        let h = size*self.k*self.lettering;
        let half = Overlay::figures_width(value,h)*0.5 + self.k;
        if self.visible(at,half,h*0.6) && self.clear(at,half/self.k,0.6*size*self.lettering) {
            o.text_on_plane(value,at,h,ink,|p| self.image(p));
        }
    }

    fn heading(&self, o: &mut Overlay, heading: f64, steer: Option<f64>, ink: Ink) {
        let mark = |x: f32,y: f32| self.at(x,y-151.0);
        // If the contact crosses the heading box, use the space normally
        // occupied by the scale. Neither the target nor its sight moves.
        let index = if self.scales { 28.0 } else { 0.0 };
        let raised = !self.clear(mark(0.0,index),34.0,15.0);
        let tape = self.scales && !raised;
        for (n,d) in graduations(heading,5.0,5) {
            let x = d*36.0;
            if !tape { break; }
            if x.abs()>144.0 || !self.clear(mark(x,-5.0),2.0,6.0) { continue; }
            let major = n%2==0;
            self.line(o,mark(x,0.0),mark(x,if major {-10.0} else {-5.0}),1.55*self.k,ink);
            if major {
                self.text(o,&format!("{:02}",n.rem_euclid(72)/2),mark(x,-22.0),14.0,ink);
            }
        }
        if tape && self.clear(mark(0.0,6.0),2.0,6.0) {
            self.line(o,mark(0.0,2.0),mark(0.0,11.0),2.2*self.k,WHITE);
        }
        if tape && let Some(delta) = steer {
            let x = (delta.clamp(-20.0,20.0)*7.2) as f32;
            let corners = [mark(x-5.5,8.0),mark(x,2.5),mark(x+5.5,8.0),mark(x,13.5)];
            for i in 0..4 { self.line(o,corners[i],corners[(i+1)%4],2.2,GREEN); }
        }
        let at = |x: f32,y: f32| mark(x*self.lettering,y*self.lettering+if raised { -18.0 } else { index });
        if !self.clear(at(0.0,0.0),34.0,15.0) { return; }
        for (x,y,u,v) in [(-32.0,-13.0,32.0,-13.0),(-32.0,13.0,32.0,13.0),
                          (-32.0,-13.0,-32.0,13.0),(32.0,-13.0,32.0,13.0)] {
            self.line(o,at(x,y),at(u,v),1.6*self.k*self.lettering,ink);
        }
        self.text(o,&format!("{:03}",heading.round() as i32%360),at(0.0,0.0),18.0,WHITE);
    }

    fn inset(&self) -> f32 {
        if self.scales { 0.0 } else { (1.0-self.lettering)*22.0 }
    }

    // Start at the calibrated airspeed pointer even without scale ticks.
    fn trend(&self, o: &mut Overlay, change: f64, metric: bool, ink: Ink) {
        if !visible_trend(change) { return; }
        let delta = if metric { change*3.6 } else { to_kt(change) };
        let dy = if self.scales {
            (-delta as f32 * TAPE_PITCH / SPEED_STEP as f32).clamp(-TAPE_REACH,TAPE_REACH)
        } else {
            trend_offset(change,metric,false)
        };
        let at = |y| self.at(-108.0-self.inset(),y);
        let (a,b) = (at(0.0),at(dy));
        // Never mistake a clipped vector for a smaller rate. The contact
        // and its sight can cross the stem even with the number unobscured.
        let middle = at(dy*0.5);
        let h = dy.abs()*0.5+2.0;
        if !self.visible(middle,5.0*self.k,h*self.k) || !self.clear(middle,5.0,h) { return; }
        self.line(o,a,b,2.5*self.k,ink);
        if !self.scales || dy.abs() == TAPE_REACH {
            for side in [-1.0,1.0] {
                self.line(o,b,self.at(-108.0-self.inset()+side*3.0,dy-dy.signum()*5.0),1.8*self.k,ink);
            }
        }
    }

    // Fixed inward pointers on moving tapes. Suppress only the graduations
    // behind the index. A turn through a tick never changes the indicated value.
    // A trend needs the entire index in view at its true graduation.
    fn tape(&self, o: &mut Overlay, altitude: bool, metric: bool, value: f64, ink: Ink) -> bool {
        let side = if altitude {1.0} else {-1.0};
        let at = |x: f32,y: f32| self.at((x+self.inset())*side,y);
        let step = match (altitude,metric) {
            (true,true) => 50.0, (true,false) => 100.0, (false,_) => SPEED_STEP,
        };
        // Yield the scale as a unit. A displaced value has no pointer
        // because it no longer sits at the matching graduation.
        let Some(index) = [0.0,-60.0,60.0,-95.0,95.0].into_iter().find(|&dy| self.clear(at(156.0,dy),50.0,19.0))
            else { return false };
        for (n,d) in graduations(value,step,10) {
            if !self.scales || index != 0.0 { break; }
            if !altitude && n<0 { continue; }
            let y = -d*TAPE_PITCH;
            if y.abs()>TAPE_REACH || y.abs()<17.0 || !self.clear(at(122.0,y),11.0,2.0) { continue; }
            let major = n%5==0;
            self.line(o,at(113.0,y),at(if major {130.0} else {121.0},y),1.65*self.k,ink);
            if major && y.abs()>25.0 {
                let digits = match (altitude,metric) {
                    (true,true) => (n*5).to_string(),
                    (false,true) => (n*10).to_string(),
                    _ => n.to_string(),
                };
                self.text(o,&digits,at(155.0,y),14.0,ink);
            }
        }
        let number = if altitude {
            let unit = if metric { 5.0 } else { 10.0 };
            (value/unit).round()*unit
        } else { value };
        let digits = format!("{number:.0}");
        // Leave room for the return stroke of the bezel at the edge of the eye box.
        let room = if altitude || metric { 52.0-self.inset() } else { 46.0 };
        let size = (room/Overlay::figures_width(&digits,self.lettering)).min(21.0);
        let width = Overlay::figures_width(&digits,size*self.lettering);
        let outer = 126.0+width;
        let h = 16.0*self.lettering;
        if index == 0.0 {
            let outline = [(108.0,0.0),(118.0,-h),(outer,-h),(outer,h),(118.0,h),(108.0,0.0)];
            for w in outline.windows(2) {
                self.line(o,at(w[0].0,w[0].1),at(w[1].0,w[1].1),1.9*self.k*self.lettering,ink);
            }
        }
        self.text(o,&digits,at(122.0+width*0.5,index),size,WHITE);
        if metric {
            self.text(o,if altitude {"M"} else {"KM/H"},at(157.0,-127.0),13.0,ink);
        } else if !altitude {
            self.text(o,"C",at(193.0-self.inset(),index),14.0,ink);
        }
        let half = (outer-108.0)*0.5;
        index == 0.0 && self.visible(at(108.0+half,0.0),(half+2.0)*self.k,(h+2.0)*self.k)
    }
}

/// Rotate the deviations into the projected horizon axes. Positive course
/// means fly right, positive glide means fly down. The runway stays fixed
/// as the pilot rolls or turns their head.
fn approach_axes(camera: Camera) -> Option<[f32;2]> {
    let x = camera.att.up().y as f32;
    let y = camera.att.right().y as f32;
    let length = x.hypot(y);
    (length>0.001).then(|| [x/length,y/length])
}

fn final_cues(o: &mut Overlay, s: &Shown, g: &Instrument, bounds: [f32;4], ink: Ink) {
    let a = &s.frame.approach;
    let k = g.k;
    let Some(path) = velocity(o,s).and_then(|p| FlightPath::fit(p,k,bounds,None)) else { return };
    if path.limited || a.flare { return; }
    let [x,y] = path.at;
    let start = o.mark();
    if s.learn.landing.is_none_or(|(_,speed)| speed) {
        let slow = to_deg(s.frame.player.alpha-s.settings.handling.on_speed()) as f32;
        // Leave the full deflection of the glide bar clear of the bracket.
        angle_bracket(o,[x-23.0*k,y],k,slow,ink);
    }
    // Lesson marks control the steering diamond on base. The needles
    // on final are flight instruments, as on the attitude indicator.
    if let Some([course,glide]) = a.pointers()
        && let Some([u,v]) = approach_axes(s.camera)
    {
        let point = |across: f32,down: f32| [x+k*(u*across-v*down),y+k*(v*across+u*down)];
        // Keep both bars visible on centre. The marker has 24-unit
        // wings and a 19-unit fin. Its protected area rotates relative
        // to the bars, so reserve the same gap in every attitude.
        let loc = 27.0*course;
        let gs = 27.0*glide;
        for sign in [-1.0,1.0] {
            o.line(point(loc,sign*27.0),point(loc,sign*44.0),1.55*k,ink);
            o.line(point(sign*27.0,gs),point(sign*44.0,gs),1.55*k,ink);
            for dot in [13.5,27.0] {
                for [dx,dy] in [[dot*sign,0.0],[0.0,dot*sign]] {
                    let p = point(dx,dy);
                    let (px,py) = ((p[0]-x)/k,(p[1]-y)/k);
                    if (py.abs()<3.0 && px.abs()<27.0) || (px.abs()<3.0 && py<0.0 && py> -22.0) { continue; }
                    o.ring(p,1.45*k,1.15*k,ink);
                }
            }
        }
    }
    o.clip_lines_since(start,bounds);
}

/// Return whether an alert was visible on the glass. When looking away
/// the pilot must still get a terrain warning on the ordinary overlay.
pub(crate) fn draw(o: &mut Overlay, s: &Shown, ink: Ink, height: u32) -> bool {
    let Some(mut g) = Instrument::for_eye(s,o.width) else { return false };
    // Choose the stencil once for this screen. Using the current zoom
    // would change the chamfer and the lettering as the view widens in a pull.
    let normal = deg(if s.glass.is_some() { 39.0 } else { 42.0 });
    let relative = tan(s.camera.fov_y*0.5)/tan(normal*0.5);
    g.fit_letters(s.glass.map_or(height as f32,|glass| glass.tall)*relative as f32);
    let combat = fight_glass(s);
    let landing = !combat && s.frame.approach.leg == Leg::Final;
    let gear = s.frame.player.surfaces.gear_status();
    let pattern = !combat && eagle_pattern(s);
    if landing || pattern { g.scales = s.settings.scales; }
    let close = combat && g.reserve(o,s);
    let jet = &s.frame.player;
    let metric = s.settings.comfort.metric;
    let nose = jet.att.forward();
    let heading = (to_deg(nose.heading())-s.land.map().variation).rem_euclid(360.0);
    let to = s.runway.filter(|_| !combat && s.sees(Item::Runway) && !s.learn.no_runway && s.frame.wing.lead.is_none())
        .map(|r| r.threshold-jet.pos);
    let practice = crate::dogfight::page::practice(s);
    let bounds = g.window(104.0,-104.0,if landing {193.0} else {136.0});
    if bounds[0]<bounds[2] && bounds[1]<bounds[3] {
        // The side scales continue below the ladder. Only the central
        // ammunition, fuel or gear readout occupies the path between them.
        let occupied = if combat { s.fight.0.show_ammo() } else { s.frame.sortie.fuel > 0.0 && !s.learn.no_runway };
        let slot = (!occupied && gear == guns_core::frame::GearIndication::Up).then(|| {
            let [l,_,r,b] = g.window(66.0,136.0,193.0);
            [(l+r)*0.5,(r-l)*0.5,b]
        });
        ladder(o,s,g.k,bounds,ink,practice || close,slot);
        if landing { final_cues(o,s,&g,bounds,ink); }
    }
    let mark = o.mark();
    let warned = combat && g.warning(o,s);
    if !warned {
        let bearing = if pattern && s.frame.approach.leg == Leg::RollOut { None } else if landing { Some(s.frame.approach.heading) } else { to.map(|p| p.heading()) };
        g.heading(o,heading,bearing.map(|h| to_deg(remainder(h-nose.heading(),TAU))),ink);
    }
    let knots = if metric { jet.cas*3.6 } else { to_kt(jet.cas) };
    let height = |y: f64| if metric { (y/5.0).round()*5.0 } else { (to_ft(y)/10.0).round()*10.0 };
    if g.tape(o,false,metric,knots,ink) && combat && s.fight.0.phase.combat_controls() {
        g.trend(o,s.fight.0.speed_trend(),metric,ink);
    }
    g.tape(o,true,metric,if metric { jet.pos.y } else { to_ft(jet.pos.y) },ink);
    if landing || pattern {
        let rollout = pattern && s.frame.approach.leg == Leg::RollOut;
        let row = if g.scales { 132.0 } else { 90.0 };
        if rollout {
            let ground = jet.vel.flat().length();
            let speed = if metric { ground*3.6 } else { to_kt(ground) };
            g.text(o,&format!("GS {speed:.0}"),g.at(148.0,row),16.0,ink);
        } else if let Some(p) = to {
            let range = if metric { format!("{:.1} KM",p.flat().length()/1000.0) }
                else { format!("{:.1} NM",p.flat().length()/NM) };
            g.text(o,&range,g.at(148.0,row),16.0,ink);
        }
        if !rollout {
            g.text(o,&format!("AGL {:.0}",height(jet.agl.max(0.0))),g.at(148.0,if g.scales { 155.0 } else { 120.0 }),15.0,ink);
        }
        let status = |o: &mut Overlay, text: &str, size, colour| g.text(o,text,g.at(-150.0,if g.scales { 132.0 } else { 94.0 }),size,colour);
        if !landing {
            // Show load in the break, and positive gear confirmation as
            // the pilot configures for base. Never call for gear on initial.
            if s.frame.approach.leg == Leg::Break {
                status(o,&format!("{:.1} G",jet.g),16.0,ink);
            } else if gear != guns_core::frame::GearIndication::Up {
                let (label,colour) = if gear.in_transit() { ("GEAR",AMBER) } else { ("GEAR DN",ink) };
                status(o,label,16.0,colour);
            }
        } else if gear != guns_core::frame::GearIndication::Down {
            status(o,"GEAR",17.0,AMBER);
        } else if s.settings.help && s.frame.approach.speed>0.0 && s.learn.landing.is_none_or(|(_,speed)| speed) {
            let v = s.frame.approach.speed;
            let wanted = if metric { v*3.6 } else { to_kt(v) };
            status(o,&format!("FLY {wanted:.0}"),16.0,ink);
        }
        o.clip_lines_since(mark,g.clip);
        return false;
    }
    g.text(o,&format!("{:.1}",jet.g),g.at(-178.0,-148.0),16.0,ink);
    g.text(o,&format!("M{:.2}",jet.mach),g.at(-145.0,132.0),15.0,ink);
    if s.sees(Item::Power) && g.clear(g.at(-145.0,154.0),42.0,7.0) {
        let hot = jet.burner>0.05;
        let state = if braking(jet) { "BRAKE" } else if hot { "AB" } else { "" };
        let filled = (jet.power as f32).clamp(0.0,2.0)*39.0;
        g.line(o,g.at(-184.0,154.0),g.at(-106.0,154.0),1.4*g.k,QUIET);
        g.line(o,g.at(-184.0,154.0),g.at(-184.0+filled,154.0),3.1*g.k,ink);
        for x in [-145.0,-184.0+39.0*(jet.throttle as f32).clamp(0.0,2.0)] {
            g.line(o,g.at(x,149.0),g.at(x,159.0),1.7*g.k,ink);
        }
        if !state.is_empty() { g.text(o,state,g.at(-121.0,173.0),15.0,WHITE); }
    }
    if let Some(p) = to && !practice {
        let range = if metric { format!("{:.1} KM",p.flat().length()/1000.0) }
            else { format!("{:.1} NM",p.flat().length()/NM) };
        g.text(o,&range,g.at(135.0,155.0),16.0,ink);
    }
    if practice {
        g.text(o,&format!("GUN {}",jet.ammo),g.at(141.0,155.0),16.0,WHITE);
    }
    if combat {
        g.fight_data(o,s,ink);
    } else if s.frame.sortie.fuel > 0.0 && !s.learn.no_runway {
        let fuel = s.frame.sortie.fuel;
        g.text(o,&format!("FUEL {:.1}",fuel/1000.0),g.at(0.0,154.0),14.0,if fuel<3000.0 { AMBER } else { ink });
    }
    if gear != guns_core::frame::GearIndication::Up {
        let (label,colour) = if gear.in_transit() { ("GEAR MOVING",AMBER) } else { ("GEAR DOWN",WHITE) };
        g.text(o,label,g.at(0.0,170.0),15.0,colour);
    }
    if !combat && jet.agl<1500.0*FT {
        g.text(o,&format!("AGL {:.0}",height(jet.agl.max(0.0))),g.at(147.0,131.0),15.0,ink);
    }
    o.clip_lines_since(mark,g.clip);
    warned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approach_bars_follow_the_horizon_through_bank_and_pitch() {
        for roll in [-90.,-45.,0.,25.,90.] {
            for pitch in [-12.,0.,10.] {
                let att = guns_core::Quat::from_heading_pitch_bank(deg(328.),deg(pitch),deg(roll));
                let camera = Camera { eye:V3::ZERO, att, fov_y:deg(42.), near:0.05 };
                let [x,y] = approach_axes(camera).unwrap();
                let right = camera.att.right()*f64::from(x)-camera.att.up()*f64::from(y);
                assert!(right.y.abs()<1e-6);
                assert!(right.dot(V3::from_heading(deg(328.+90.),0.0))>0.99999);
            }
        }
    }

    #[test]
    fn high_resolution_shrinks_the_stencil_without_moving_the_air_data_pointer() {
        let mut dial = Instrument::new([0.0,0.0,420.0,386.0],420.0).unwrap();
        for (height,expected) in [(393,1.0),(768,1.0),(900,15.0/17.5),(1080,0.77),(2160,0.77)] {
            dial.fit_letters(height as f32);
            assert!((dial.lettering-expected).abs()<0.001);
            assert_eq!(dial.at(108.0,0.0),[318.0,193.0]);
        }
    }

    #[test]
    fn five_digit_altitude_and_its_frame_fit_the_forward_glass() {
        let mut dial = Instrument::new([0.0,0.0,420.0,386.0],420.0).unwrap();
        dial.clip = [17.0,8.0,392.0,380.0];
        for scales in [true,false] {
            dial.scales = scales;
            for lettering in [0.77,0.9,1.0] {
                dial.lettering = lettering;
                let mut o = Overlay::new((420,1080));
                assert!(dial.tape(&mut o,true,false,11810.0,GREEN));
                let [l,_,r,_] = o.text_bounds();
                assert!(l>318.0 && r>l && r<392.0);
            }
        }
    }

    #[test]
    fn turning_the_head_carries_the_dials_out_of_view_without_moving_the_index() {
        let front = Instrument::new([150.0,100.0,570.0,486.0],720.0).unwrap();
        let across = Instrument::new([-240.0,100.0,180.0,486.0],720.0).unwrap();
        assert_eq!(front.at(108.0,0.0),[468.0,293.0]);
        assert_eq!(across.at(108.0,0.0),[78.0,293.0]);
        assert!(Instrument::new([-440.0,100.0,-20.0,486.0],720.0).is_none());
        let mut o = Overlay::new((720,1080));
        across.tape(&mut o,false,false,425.0,GREEN);
        assert_eq!(o.text_bounds(),[0.0;4]);
        across.tape(&mut o,true,false,15830.0,GREEN);
        let [l,_,r,_] = o.text_bounds();
        assert!(l>78.0 && r<180.0);
    }

    #[test]
    fn speed_change_uses_the_framed_tape_spacing_and_keeps_clear_of_the_sight() {
        let mut dial = Instrument::new([70.0,20.0,490.0,406.0],560.0).unwrap();
        let draw = |g: &Instrument, change: f64, metric: bool| {
            let mut o = Overlay::new((560,1080));
            if g.tape(&mut o,false,metric,420.0,GREEN) {
                let from = o.mark();
                g.trend(&mut o,change,metric,GREEN);
                o.project_since(from,1.0,|_| 1.0);
            }
            o.projected_lines().map(|(ends,_,_)| ends).collect::<Vec<_>>()
        };
        for sign in [-1.0,1.0] {
            for metric in [true,false] {
                let unit = if metric { 1.0/3.6 } else { KT };
                let [x,y] = dial.at(-108.0,0.0);
                // Two ten-unit graduations, or a change beyond the last one.
                let delta = sign*20.0*unit;
                assert!(draw(&dial,sign*5.9*KT,metric).is_empty());
                assert_eq!(draw(&dial,delta,metric),[[x,y,x,y-sign as f32*25.0]]);
                let away = sign*120.0*unit;
                let long = draw(&dial,away,metric);
                assert_eq!(long[0],[x,y,x,y-sign as f32*110.0]);
                assert_eq!(long.len(),3);
                dial.scales = false;
                let digital = draw(&dial,delta,metric);
                assert_eq!(digital.len(),3);
                assert!(sign as f32*(y-digital[0][3])>0.0);
                dial.scales = true;
                let window = dial.clip;
                dial.clip[if sign>0.0 {1} else {3}] = y-sign as f32*90.0;
                assert!(draw(&dial,away,metric).is_empty());
                dial.clip = window;
                dial.clip[0] = x-24.0;
                assert!(draw(&dial,delta,metric).is_empty());
                dial.clip = window;
                for (i,r) in [(0,37.0),(1,23.0)] {
                    for at in [dial.at(-108.0,-sign as f32*79.0),dial.at(-156.0,0.0)] {
                        dial.keep[i] = (Some(at),r);
                        assert!(draw(&dial,away,metric).is_empty());
                        dial.keep[i] = (None,0.0);
                    }
                }
            }
        }
    }

    #[test]
    fn a_scale_cannot_write_over_the_flight_path_or_beyond_the_frame() {
        let dial = Instrument::new([0.0,0.0,420.0,386.0],420.0).unwrap();
        for (altitude,value) in [(true,-1250.0),(true,95230.0),(false,0.0),(false,1870.0)] {
            for metric in [true,false] {
                let mut o = Overlay::new((420,1080));
                dial.tape(&mut o,altitude,metric,value,GREEN);
                let [l,t,r,b] = o.bounds();
                assert!(l>3.0 && r<417.0 && t>50.0 && b<335.0);
                assert!(if altitude { l>312.0 } else { r<108.0 });
            }
        }
    }
}
