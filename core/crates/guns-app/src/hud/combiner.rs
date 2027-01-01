//! The clear aperture in cockpit.glb, in metres from loc_eye. The top leans toward the pilot.
//! Project the actual frame, including head translation, before placing any lettering.
use super::*;
use guns_core::math::v3;

mod horizon;
mod poles;
pub(crate) mod navigation;

pub(crate) fn fight_glass(s: &Shown) -> bool {
    s.settings.fight_cockpit && s.fight.0.phase.combat_view() && projected(s)
}

pub(crate) fn fitted(s: &Shown) -> bool {
    s.view == View::Cockpit && s.frame.player.kind == JetKind::F22
}

/// The shoulder reference and chase camera are ordinary overlays.
pub(crate) fn projected(s: &Shown) -> bool {
    fitted(s) && s.padlock.is_none()
}

pub(crate) fn aperture(s: &Shown, wide: f32) -> Option<[f32; 4]> {
    let jet = &s.frame.player;
    let corner = |p| shows_at(s, wide, jet.pos + jet.att.rotate(crate::camera::RAPTOR_EYE + p));
    let [tl,tr,bl,br] = guns_render::models::combiner::APERTURE;
    let [a,b,c,d] = [corner(tl)?,corner(tr)?,corner(bl)?,corner(br)?];
    let rect = [
        a[0].max(c[0]),
        a[1].max(b[1]),
        b[0].min(d[0]),
        c[1].min(d[1]),
    ];
    (rect[0] < rect[2]
        && rect[1] < rect[3]
        && rect[2] > 0.0
        && rect[0] < wide
        && rect[3] > 0.0
        && rect[1] < HEIGHT)
        .then_some(rect)
}

pub(crate) fn mask(o: &mut Overlay, s: &Shown, from: usize) {
    if fitted(s) && (!s.fight.0.phase.is_on() || fight_glass(s)) {
        let [l, t, r, b] = aperture(s, o.width).unwrap_or([0.0; 4]);
        o.clip_lines_since(
            from,
            [
                l.max(4.0),
                t.max(4.0),
                r.min(o.width - 4.0),
                b.min(HEIGHT - 4.0),
            ],
        );
    }
}

// Half the channel between airspeed and altitude. The velocity marker can
// descend through this space even when the pitch bars no longer fit.
fn channel(width: f32, k: f32) -> f32 {
    // Head movement can leave only part of the glass visible. Preserve
    // room for both full readouts before reserving the centre.
    (width*0.5 - 154.0*k).clamp(0.0, 56.0*k)
}

pub(crate) fn instruments(o: &mut Overlay, s: &Shown, ink: Ink) {
    let Some([l, t, r, b]) = aperture(s, o.width) else {
        return;
    };
    let k = ((r - l) / 420.0).min((b - t) / 360.0).min(1.35);
    if k < 0.25 {
        return;
    }
    let cx = (l + r) * 0.5;
    let jet = &s.frame.player;
    let metric = s.settings.comfort.metric;
    let speed = if s.frame.taxi.on {
        jet.vel.length()
    } else {
        jet.cas
    };
    let speed = if metric { speed * 3.6 } else { to_kt(speed) };
    let height = |m: f64| {
        if metric {
            (m / 5.0).round() * 5.0
        } else {
            (to_ft(m) / 10.0).round() * 10.0
        }
    };
    let fighting = s.fight.0.phase.has_him();
    let y = b - if fighting { 78.0*k } else { 101.0*k };
    // Keep an entire readout on the visible part of the combiner as the eye turns.
    // The heading scale and sight still use the actual aircraft centreline.
    let left = l.max(4.0) + 12.0 * k;
    let right = r.min(o.width - 4.0) - 12.0 * k;
    let air_data = right - left >= 267.0 * k && y > 36.0 * k && y + 24.0 * k < HEIGHT;
    let readout = |o: &mut Overlay, x, value: String, unit: &str, align| {
        let suffix = Overlay::figures_width(unit, 16.0*k);
        let room = ((right-left)*0.5 - channel(right-left+24.0*k,k) - 8.0*k - suffix).min(126.0*k);
        let size = (room / Overlay::figures_width(&value, 1.0)).min(30.0*k);
        let width = Overlay::figures_width(&value, size);
        let start = if matches!(align, Align::Left) { x } else { x - width - 8.0*k - suffix };
        o.figures(&value, [start,y], Align::Left, size, ink);
        o.figures(unit, [start+width+8.0*k,y], Align::Left, 16.0*k, ink);
    };
    if air_data && s.sees(Item::Speed) {
        readout(
            o,
            left,
            format!("{speed:.0}"),
            if metric { "KM/H" } else { "KT" },
            Align::Left,
        );
    }
    if air_data && (fighting || s.sees(Item::Height)) {
        readout(
            o,
            right,
            format!("{:.0}", height(jet.pos.y)),
            if metric { "M" } else { "FT" },
            Align::Right,
        );
    }
    // Keep the first-flight explanations on the teaching layer. Point at the new instrument positions.
    let teacher = s.learn.teacher;
    for (item, rect) in [
        (
            Item::Speed,
            [left, y - 32.0 * k, left + 116.0 * k, y + 22.0 * k],
        ),
        (
            Item::Height,
            [right - 126.0 * k, y - 32.0 * k, right, y + 22.0 * k],
        ),
        (
            Item::Compass,
            [cx - 155.0 * k, t + 5.0 * k, cx + 155.0 * k, t + 39.0 * k],
        ),
        (
            Item::Ground,
            [right - 145.0 * k, y + 28.0 * k, right, y + 54.0 * k],
        ),
    ] {
        let Some(age) = teacher.lit(item) else {
            continue;
        };
        let corners = o.mark();
        caption::point_out(o, rect, age);
        mask(o, s, corners);
        if teacher.explains(item) {
            let words = match item {
                Item::Speed => format!(
                    "SPEED. {:.0} KNOTS = {:.0} KM/H",
                    to_kt(jet.cas),
                    jet.cas * 3.6
                ),
                Item::Height => format!(
                    "HEIGHT. {:.0} FEET = {:.0} METRES",
                    to_ft(jet.pos.y),
                    jet.pos.y
                ),
                Item::Compass => "COMPASS. NORTH IS 000, EAST 090".to_owned(),
                _ => "HOW FAR DOWN THE GROUND IS".to_owned(),
            };
            let size = (o.width * 0.9 / Overlay::figures_width(&words, 1.0)).min(23.0);
            o.figures(&words, [o.width * 0.5, 180.0], Align::Middle, size, WHITE);
        }
    }
    if (fighting || s.sees(Item::Compass)) && t >= 0.0 && cx > 42.0*k && cx < o.width-42.0*k {
        let heading =
            (to_deg(jet.att.forward().heading()) - s.land.map().variation).rem_euclid(360.0);
        let top = t + 39.0 * k;
        if cx - 164.0*k > 0.0 && cx + 164.0*k < o.width && top + 24.0*k < HEIGHT {
            heading_tape(o, cx, heading, top, CARD_SCALE*k, ink, true);
        } else if top < HEIGHT {
            o.figures(&format!("{:03}", heading.round() as i32 % 360), [cx,top], Align::Middle, 24.0*k, ink);
        }
        if let Toward::Heading(to) = s.learn.teacher.toward()
            && s.learn.teacher.busy()
        {
            let delta = to_deg(remainder(to - jet.att.forward().heading(), TAU)).clamp(-19.0, 19.0);
            diamond(o, [cx + delta as f32 * CARD_DEGREE * k, top + 30.0 * k], 7.0 * k);
        }
    }
    if fighting {
        // The target can cross either edge in a fraction of a second. Keep range in
        // one place until the padlock reference takes over, clear of the gun count.
        if air_data && b < HEIGHT && s.padlock.is_none() && let Some(target) = s.fight.0.seen() {
            let distance = super::awareness::range((target - jet.pos).length(), metric);
            o.figures(&distance, [left, b - 18.0 * k], Align::Left, 19.0 * k, AMBER);
        }
        if s.fight.0.show_ammo() && b < HEIGHT && cx > left+165.0*k && cx < right-60.0*k {
            o.figures(&format!("GUN {}",jet.ammo), [cx,b-16.0*k], Align::Middle, 20.0*k, if jet.ammo<60 {AMBER} else {ink});
        }
        if air_data && jet.agl < 500.0*FT && !jet.on_ground {
            o.figures(&format!("AGL {:.0}",height(jet.agl.max(0.0))), [right,y+46.0*k], Align::Right, 19.0*k, AMBER);
        }
        return;
    }
    if !air_data { return; }
    if s.sees(Item::Power) {
        let foot = y + 23.0 * k;
        let x = |power: f64| left + 58.0 * k * power.clamp(0.0, 2.0) as f32;
        let hot = jet.power > 1.02 || jet.burner > 0.05;
        o.line([left, foot], [x(2.0), foot], 2.0 * k, ink);
        o.line(
            [left, foot],
            [x(jet.power), foot],
            6.0 * k,
            if hot { AMBER } else { ink },
        );
        for (p, c) in [(1.0, ink), (jet.throttle, WHITE)] {
            o.line([x(p), foot - 7.0 * k], [x(p), foot + 7.0 * k], 2.0 * k, c);
        }
        let word = if braking(jet) {
            "BRAKE"
        } else if hot {
            "BURNER"
        } else {
            match s.boost {
                remote::OWN_NOW => "",
                remote::SLOW_NOW => "SLOWING",
                other => other,
            }
        };
        if !word.is_empty() {
            o.figures(
                word,
                [left, foot + 24.0 * k],
                Align::Left,
                (143.0 / Overlay::figures_width(word, 1.0)).min(16.0) * k,
                AMBER,
            );
        }
        let fuel = s.frame.sortie.fuel;
        // The bottom of the cockpit glass is also the speaker's place in landscape.
        let speaking = s.glass.is_some() && o.width > HEIGHT && s.learn.caption.line.is_some();
        if fuel > 0.0 && !s.learn.no_runway && b < HEIGHT && !speaking {
            o.figures(
                &format!("FUEL {:.1}", fuel / 1000.0),
                [left, b - 13.0 * k],
                Align::Left,
                16.0 * k,
                if fuel < 3000.0 { AMBER } else { ink },
            );
        }
    }
    if s.sees(Item::Load) && (jet.g > 2.0 || jet.g < 0.0) {
        o.figures(
            &format!("{:.1} G", jet.g),
            [left, y - 40.0 * k],
            Align::Left,
            18.0 * k,
            ink,
        );
    }
    let gear = jet.surfaces.gear_status();
    if gear != guns_core::frame::GearIndication::Up && !s.frame.taxi.on {
        o.figures(
            if gear.in_transit() {
                "GEAR MOVING"
            } else {
                "GEAR DOWN"
            },
            [right, y + 50.0 * k],
            Align::Right,
            16.0 * k,
            if gear.in_transit() { AMBER } else { ink },
        );
    } else if s.sees(Item::Ground) && !jet.on_ground && jet.agl < 1500.0 * FT {
        o.figures(
            &format!("AGL {:.0}", height(jet.agl.max(0.0))),
            [right, y + 50.0 * k],
            Align::Right,
            17.0 * k,
            ink,
        );
    }
    if let Toward::Height(to) = s.learn.teacher.toward()
        && s.learn.teacher.busy()
    {
        o.figures(
            &format!("TO {:.0}", height(to)),
            [right, y + 76.0 * k],
            Align::Right,
            17.0 * k,
            AMBER,
        );
    }
    let a = &s.frame.approach;
    if s.mission.is_none()
        && s.settings.help
        && s.learn.landing.is_none_or(|(_, speed)| speed)
        && a.speed > 0.0
        && !jet.on_ground
        && s.sees(Item::Runway)
        && !s.learn.no_runway
    {
        let wanted = if metric {
            a.speed * 3.6
        } else {
            to_kt(a.speed)
        };
        let tint = if (jet.cas - a.speed).abs() > 15.0 * KT {
            AMBER
        } else {
            ink
        };
        o.figures(
            &format!("FLY {wanted:.0}"),
            [right, b - 12.0 * k],
            Align::Right,
            17.0 * k,
            tint,
        );
    }
}

/// A direction on the pitch ladder at a given angular distance from the track.
/// The tangent remains horizontal all the way to vertical flight.
fn rung(track: f64, elevation: f64, offset: f64) -> V3 {
    V3::from_heading(track, elevation) * cos(offset)
        + V3::from_heading(track + deg(90.0), 0.0) * guns_core::math::sin(offset)
}

// Keep two five-degree intervals either side of the flight path, plus
// the true horizon whenever it is visible, even at high angle of attack.
fn show_rung(degrees: i32, flight_path: f64) -> bool {
    degrees == 0 || (degrees as f64 - flight_path).abs() <= 10.5
}

fn pitch_bars() -> impl Iterator<Item = i32> {
    (-17..=17).map(|i| i*5).filter(|p: &i32| p.abs() <= 60 || p%10 == 0)
}

// In a firing pass prefer the horizon. When it leaves the ladder, keep just
// the nearest visible numbered pitch bar, at its real angle on the sky.
fn firing_reference(flight_path: f64, visible: impl Fn(i32) -> bool) -> Option<i32> {
    if visible(0) { return Some(0); }
    let distance = |p: i32| (f64::from(p) - flight_path).abs();
    (-8..=8).map(|i| i*10).filter(|&p| p != 0 && visible(p))
        .min_by(|&a,&b| distance(a).total_cmp(&distance(b)))
}

// When no intercept is available the velocity vector is the useful reference.
// The fixed gun cross must yield to it, never the other way round.
pub(crate) fn velocity(o: &Overlay, s: &Shown) -> Option<[f32; 2]> {
    let jet = &s.frame.player;
    shows_at(s, o.width, s.camera.eye + jet.vel.unit_or(jet.att.forward()) * 1000.0)
}

pub(crate) fn separated(a: [f32; 2], b: [f32; 2], k: f32) -> bool {
    (a[0]-b[0]).hypot(a[1]-b[1]) > 46.0*k
}

/// The wing tips, fin and centre of path_marker have different reaches.
/// The space over either shoulder still belongs to the sight.
fn path_clear(p: [f32; 2], k: f32, other: [f32; 2], radius: f32) -> bool {
    let (x, y) = ((other[0]-p[0]).abs(),other[1]-p[1]);
    let gap = radius + 3.0*k;
    x.hypot(y) > gap + 9.0*k
        && (x-24.0*k).max(0.0).hypot(y) > gap
        && x.hypot(y-y.clamp(-19.0*k,0.0)) > gap
}

/// The heading and air data occupy separate bands. Never crop a pitch number
/// or a flight path marker against either band as the pilot moves.
pub(crate) fn through_glass(o: &mut Overlay, s: &Shown, ink: Ink) {
    let Some([l,t,r,b]) = aperture(s, o.width) else { return };
    let k = ((r-l)/420.0).min((b-t)/360.0).min(1.35);
    if k < 0.25 { return; }
    let runway = s.sees(Item::Runway) && !s.learn.no_runway && s.runway.is_some() && !s.frame.player.on_ground;
    let top = t + if runway { 104.0 } else { 69.0 }*k;
    let foot = b - if s.fight.0.phase.has_him() { 110.0 } else { 140.0 }*k;
    let bounds = [l.max(4.0), top.max(4.0), r.min(o.width-4.0), foot.min(HEIGHT-4.0)];
    let practice = crate::dogfight::page::practice(s);
    // The velocity marker can travel between the readouts below the last rung.
    let slot = (!s.fight.0.phase.has_him()).then_some([(l+r)*0.5, channel(r-l,k), (b-36.0*k).min(HEIGHT-4.0)]);
    ladder(o, s, k, bounds, ink, practice, slot);
}

#[derive(Clone, Copy)]
struct FlightPath {
    at: [f32; 2],
    limited: bool,
}

impl FlightPath {
    /// The centre of an uncrossed marker must be exactly on the inertial velocity.
    /// Leave room for the fin, both wings and the stroke, including in a bank.
    fn fit(p: [f32; 2], k: f32, bounds: [f32; 4], slot: Option<[f32; 3]>) -> Option<Self> {
        let [l,t,r,b] = bounds;
        let (left, right, top) = (l+26.0*k, r-26.0*k, t+21.0*k);
        let mut bottom = b-12.0*k;
        if let Some([cx,half,foot]) = slot && (p[0]-cx).abs()+26.0*k <= half {
            bottom = foot-12.0*k;
        }
        if left > right || top > bottom { return None; }
        let at = [p[0].clamp(left, right), p[1].clamp(top, bottom)];
        Some(Self { at, limited: at != p })
    }

    fn draw(self, o: &mut Overlay, k: f32, ink: Ink) {
        path_marker(o, self.at, k, ink);
        if self.limited {
            // An X means the clipped marker cannot be used to aim the flight path.
            let [x,y] = self.at;
            for d in [-1.0, 1.0] {
                o.line([x-7.0*k,y-d*7.0*k], [x+7.0*k,y+d*7.0*k], 2.3*k, ink);
            }
        }
    }
}

/// From the bent end of each bar, step one degree back toward the real
/// horizon in world space. Project both ends so roll and inversion work too.
fn elbow(track: f64, degrees: i32, offset: f64) -> V3 {
    rung(track, deg(f64::from(degrees - degrees.signum())), offset)
}

/// A dive bar breaks down and out by half the dive angle. Construct the
/// segment in the tangent plane at the marked pitch, before camera roll.
/// The inner end stays at the reading on both sides of the flight path.
fn outer_end(track: f64, degrees: i32, inner: f64, outer: f64) -> V3 {
    let pitch = deg(f64::from(degrees));
    if degrees >= 0 { return rung(track,pitch,outer); }
    let (sin,cos) = guns_core::math::sin_cos(-0.5*pitch);
    let along = V3::from_heading(track,pitch);
    let across = V3::from_heading(track+deg(90.0),0.0);
    let up = V3::from_heading(track,pitch+deg(90.0));
    let start = tan(inner);
    let span = tan(outer)-start;
    along + across*(start+span*cos) - up*(span.abs()*sin)
}

/// Keep the number on the extension of its own bar. An upright number
/// can pass over the aircraft reference in a bank even when the bar misses.
fn pitch_label(a: [f32;2], b: [f32;2], k: f32, station: f32, half: f32, nose: Option<[f32;2]>) -> Option<[f32;2]> {
    let (dx,dy) = (b[0]-a[0],b[1]-a[1]);
    let len = dx.hypot(dy);
    if len < 0.01 { return None; }
    let step = [k*dx/len,k*dy/len];
    let point = |d: f32| [b[0]+step[0]*d,b[1]+step[1]*d];
    let at = point(station);
    let Some(p) = nose else { return Some(at) };
    let room = [(22.0+half)*k,16.0*k];
    if (0..2).any(|i| (at[i]-p[i]).abs() >= room[i]) { return Some(at); }
    // First exit of the expanded rectangle along the bar. Never send
    // the label far enough away to belong to the next rung.
    let exit = |i: usize| {
        if step[i].abs() < 1e-5 { return f32::INFINITY; }
        (p[i]+room[i].copysign(step[i])-b[i])/step[i]
    };
    let distance = exit(0).min(exit(1));
    (distance <= 48.0).then(|| point(distance))
}

type Segment = ([f32;2],[f32;2]);
// Split one ruler stroke around the aircraft, lead circle, velocity and
// waterline. Work in screen distance so the threshold is independent of bank.
type Clearance = [(Option<[f32;2]>,f32);6];

fn draw_bar(o: &mut Overlay, ends: Segment, protected: &Clearance, width: f32, ink: Ink, dashed: bool, min: f32) {
    let (a,b) = ends;
    let (dx,dy) = (b[0]-a[0],b[1]-a[1]);
    let len = dx.hypot(dy);
    if len < 0.01 { return; }
    let mix = |t: f32| [a[0]+dx*t,a[1]+dy*t];
    let mut gaps = protected.map(|(centre,radius)| {
        let Some([x,y]) = centre else { return (1.0,1.0) };
        let t = ((x-a[0])*dx+(y-a[1])*dy)/(len*len);
        let p = mix(t);
        let chord = radius.powi(2) - (p[0]-x).powi(2) - (p[1]-y).powi(2);
        if chord <= 0.0 { return (1.0,1.0); }
        let half = chord.sqrt()/len;
        (t-half,t+half)
    });
    gaps.sort_unstable_by(|a,b| a.0.total_cmp(&b.0));
    let mut line = |mut u: f32, v: f32| {
        for (from,to) in gaps {
            let end = v.min(from);
            if (end-u)*len > min { o.line(mix(u),mix(end),width,ink); }
            u = u.max(to);
        }
        if (v-u)*len > min { o.line(mix(u),mix(v),width,ink); }
    };
    if dashed {
        for part in [0.0,0.4,0.8] { line(part,part+0.2); }
    } else {
        line(0.0,1.0);
    }
}

fn ladder(o: &mut Overlay, s: &Shown, k: f32, bounds: [f32; 4], ink: Ink, aiming: bool, slot: Option<[f32; 3]>) {
    let jet = &s.frame.player;
    let along = jet.vel.unit_or(jet.att.forward());
    let track = along.heading();
    let wide = o.width;
    let project = |dir| shows_at(s, wide, s.camera.eye + dir * 1000.0);
    let [left,top,right,foot] = bounds;
    let fits = |[x,y]: [f32; 2], w: f32, h: f32|
        x-w*k > left && x+w*k < right && y-h*k > top && y+h*k < foot;
    let inside = |p| fits(p, 2.0, 2.0);
    let target = if fight_glass(s) {
        navigation::contact_at(o,s)
    } else {
        s.fight.0.seen().filter(|_| s.fight.0.phase.is_on()).and_then(|p| shows_at(s, wide, p))
    };
    let faint = [ink[0], ink[1], ink[2], 0.82];
    let solution = if s.fight.0.phase.is_on() {
        crate::dogfight::page::solution(o, s).map(|(_, p)| p)
    } else { None };
    // On touch the sight and contact can be larger than the ladder.
    let sight_size = navigation::sight_size(o,s);
    let path = velocity(o, s).filter(|_| !aiming || s.fight.0.phase.is_on())
        .filter(|_| jet.vel.length_sq() > 1.0)
        .and_then(|p| FlightPath::fit(p, k, bounds, slot))
        .filter(|p| solution.is_none_or(|q| path_clear(p.at,k,q,20.0*sight_size)))
        .filter(|p| target.is_none_or(|q| path_clear(p.at,k,q,36.0*sight_size)));
    let sight = solution.or_else(|| {
        if s.fight.0.phase.is_on() || aiming { crate::dogfight::page::fallback_cross(o, s) } else { None }
    });
    let flight_path = to_deg(along.elevation());
    let start = o.mark();
    let framed = navigation::active(s);
    // Decide on the actual, possibly limited marker before laying out
    // the ladder. The nose is fixed to the jet, never to the tape or eye.
    let primary = [(target,37.0*sight_size), (sight,24.0*sight_size), (path.map(|p| p.at),27.5*k)];
    // Keep the vertical reference through the instant of crossing. When
    // it covers the nose datum the two tape tips still show waterline.
    let pole = if framed && !aiming { poles::draw(o,s,k,bounds,faint,&primary) } else { None };
    let nose = if framed && !aiming && !fight_glass(s) {
        project(jet.att.forward()).filter(|&p| fits(p,19.0,6.0))
            .filter(|&[x,y]| pole.is_none_or(|([a,b],r)| (x-a).hypot(y-b)>r+18.0*k))
            .filter(|&p| path.is_none_or(|v| path_clear(v.at,k,p,18.0*k)))
    } else { None };
    let horizon = horizon::Horizon::new(s.camera,wide,bounds);
    let ghost = if framed && !aiming { horizon.and_then(|h| h.ghost(bounds,k)) } else { None };
    let protected = [primary[0],primary[1],primary[2], (pole.map(|p| p.0),pole.map_or(0.0,|p| p.1)),
        (nose.map(|[x,y]| [x-10.0*k,y]),14.0*k), (nose.map(|[x,y]| [x+10.0*k,y]),14.0*k)];
    if let Some(h) = horizon.filter(|_| framed || !s.fight.0.phase.combat_view()) {
        let gap = if framed { 2.7 } else if path.is_some() && flight_path.abs() < 3.0 { 4.3 } else { 3.2 };
        let bearing = remainder(track-s.camera.att.forward().heading(),TAU);
        let minimum = if aiming { 16.0 } else { 2.0 } * k;
        for arm in h.arms(wide,bounds,1.6*k,bearing,gap,framed).into_iter().flatten() {
            draw_bar(o,arm,&protected,3.2*k,faint,false,minimum);
        }
    }
    let reference = if aiming && s.fight.0.phase.is_on() {
        firing_reference(flight_path, |p| {
            if p == 0 { return o.mark() > start; }
            project(rung(track,deg(f64::from(p)),0.0)).is_some_and(inside)
        })
    } else { None };
    for degrees in pitch_bars() {
        if degrees == 0 { continue; }
        if aiming {
            if Some(degrees) != reference { continue; }
        } else if !framed && !show_rung(degrees, flight_path) { continue; }
        // In the cockpit the aperture itself limits the ladder. Restricting
        // it again around an off-glass velocity vector can lose every bar.
        let at = |x| project(rung(track, deg(degrees as f64), deg(x)));
        if !at(0.0).is_some_and(inside) { continue; }
        for side in [-1.0, 1.0] {
            let outer = if aiming { 9.0 } else if framed { 5.5 } else { 7.0 };
            let gap = if framed { 2.7 } else if path.is_some() && (degrees as f64-flight_path).abs() < 3.0 { 4.3 } else { 3.2 };
            let end = outer_end(track,degrees,deg(side*gap),deg(side*outer));
            let (Some(a), Some(b)) = (at(side*gap), project(end)) else { continue };
            if !inside(a) { continue; }
            if let Some(g) = ghost && g.room(a).min(g.room(b)) < 6.0*k { continue; }
            draw_bar(o,(a,b),&protected,2.1*k,faint,degrees<0,0.0);
            let (base,offset) = if degrees < 0 { (a,gap) } else { (b,outer) };
            if inside(base) && let Some(tip) = project(elbow(track,degrees,deg(side*offset))) {
                // The whole elbow must fit, including the point where it joins the bar.
                let (dx,dy) = (tip[0]-base[0],tip[1]-base[1]);
                let clear = |q: [f32;2], r: f32| {
                    let (x,y) = (q[0]-base[0],q[1]-base[1]);
                    let t = ((x*dx+y*dy)/(dx*dx+dy*dy).max(0.01)).clamp(0.0,1.0);
                    (x-t*dx).hypot(y-t*dy) > r
                };
                if inside(tip) && ghost.is_none_or(|g| g.room(tip)>6.0*k)
                    && protected.iter().all(|&(p,r)| p.is_none_or(|q| clear(q,r))) {
                    o.line(base, tip, 2.1*k, faint);
                }
            }
            if framed || (side < 0.0 && degrees % 10 == 0) {
                let number = degrees.to_string();
                let font = if framed { 13.0 } else { 18.0 };
                let width = 0.5*Overlay::figures_width(&number,font)+2.0;
                let station = if framed { 19.0 } else { 33.0 };
                let Some(label) = pitch_label(a,b,k,station,width,nose) else { continue };
                let clear = |p: [f32; 2]| (p[0]-label[0]).hypot(p[1]-label[1]) > 30.0*k + 35.0*sight_size;
                if fits(label, width, 11.0) && target.is_none_or(clear) && sight.is_none_or(clear)
                    && pole.is_none_or(|([x,y],r)| (x-label[0]).hypot(y-label[1])>r+width.hypot(11.0)*k)
                    && ghost.is_none_or(|g| g.room(label)>(width.hypot(font*0.5)+4.0)*k)
                    && path.is_none_or(|p| (p.at[0]-label[0]).hypot(p.at[1]-label[1]) > 56.0*k) {
                    o.figures(&number, [label[0],label[1]+0.5*font*k], Align::Middle, font*k, faint);
                }
            }
        }
    }
    if let Some(g) = ghost {
        let first = o.mark();
        g.draw(o,k,faint);
        for (centre,radius) in protected {
            if let Some(p) = centre { o.clear_disc_since(first,p,radius,0.0,1); }
        }
    }
    if let Some([x,y]) = nose {
        for side in [-1.0,1.0] {
            let at = |u: f32,v: f32| [x+u*side*k,y+v*k];
            o.line(at(0.0,4.0),at(6.0,-3.0),1.8*k,ink);
            o.line(at(6.0,-3.0),at(17.0,-3.0),1.8*k,ink);
        }
    }
    o.clip_lines_since(start, bounds);
    if let Some(p) = path {
        p.draw(o, k, ink);
    }
}

/// Keep target arrows clear of the heading and urgent warnings.
pub(crate) fn tape_bottom(top: f32, k: f32) -> f32 {
    top.max(76.0) + 73.0*k
}

/// Signed rate at which the line of sight shortens. A crossing fighter
/// with no radial motion reads zero whatever its speed over the ground.
fn closure(to: V3, own: V3, other: V3) -> f64 {
    (own - other).dot(to.unit_or(V3::ZERO))
}

/// Angular position of a mark on a continuous scale, including the
/// negative half of a scale that straddles north or sea level.
fn graduations(value: f64, interval: f64, count: i32) -> impl Iterator<Item = (i32, f32)> {
    let at = value / interval;
    let base = at.floor() as i32;
    (base-count..=base+count).map(move |i| (i, (i as f64 - at) as f32))
}

const CARD_SCALE: f32 = 0.81;
const TICK: f32 = 46.0;
pub(super) const CARD_DEGREE: f32 = CARD_SCALE*TICK/5.0;

fn heading_tape(o: &mut Overlay, cx: f32, heading: f64, y: f32, k: f32, ink: Ink, labels: bool) {
    let at = |x: f32, h: f32| [cx+x*k, y+h*k];
    let number = format!("{:03}", heading.round() as i32 % 360);
    o.figures(&number, at(0.0, -9.0), Align::Middle, 27.0*k, ink);
    for side in [-1.0, 1.0] {
        o.line(at(side*8.0, -2.0), at(0.0, 9.0), 2.6*k, ink);
    }
    for (i, d) in graduations(heading, 5.0, 5) {
        let x = d * TICK;
        if x.abs() > 196.0 { continue; }
        let major = i % 2 == 0;
        o.line(at(x,12.0), at(x,if major { 28.0 } else { 20.0 }), 2.2*k, ink);
        if labels && major && x.abs() >= 66.0 {
            o.figures(&format!("{:02}",(i/2).rem_euclid(36)), at(x,3.0), Align::Middle, 19.0*k, ink);
        }
    }
}

const INDEX_RAISE: f32 = 150.0;
const TICK_HEIGHT: f32 = 21.0;

// Ignore small fluctuations below one knot per second (judgement).
pub(super) fn visible_trend(change: f64) -> bool {
    to_kt(change).abs() >= 6.0
}

/// A positive change points up. Leave steady speed alone. On the scale
/// the tip follows the six-second projection to the last visible tick.
/// Beside a number the same arrow just shows direction and strength.
fn trend_offset(change: f64, metric: bool, scales: bool) -> f32 {
    if !visible_trend(change) { return 0.0; }
    let ticks = if scales && metric { change * 3.6 / 20.0 } else { to_kt(change) / 10.0 };
    let dy = -ticks as f32 * TICK_HEIGHT;
    if scales { dy.clamp(-149.0,149.0) } else { dy.signum() * (12.0+0.36*dy.abs()).min(70.0) }
}

pub(super) fn trend_arrow(o: &mut Overlay, [x,y]: [f32;2], dy: f32, k: f32, ink: Ink) {
    let tip = [x,y+dy*k];
    o.line([x,y],tip,3.0*k,ink);
    for side in [-1.0,1.0] {
        o.line(tip,[x+side*7.0*k,tip[1]-dy.signum()*8.0*k],3.0*k,ink);
    }
}

/// Speed at left, altitude at right. The frame and pointer are fixed.
/// The graduations travel through them even between whole readout steps.
struct Tape {
    value: f64,
    unit: &'static str,
    step: f64,
    altitude: bool,
    glance: bool,
    scales: bool,
    labels: bool,
}

impl Tape {
    // The aircraft and the sight can cross different parts of one tape.
    // Try fixed places first to avoid chasing the contact with a number.
    // Move the unit with the digits and remove the displaced scale pointer.
    fn index(&self, clear: impl Fn(f32,f32) -> bool) -> f32 {
        if clear(0.0,30.0) { return 0.0; }
        let step = if self.glance { 110.0 } else { INDEX_RAISE };
        let room = |dy| clear(dy,30.0) && (!self.scales || clear(dy-39.0,14.0));
        for shift in [-step,step,-220.0,220.0,310.0] {
            if room(shift) { return shift; }
        }
        // On a narrow display the contact brackets can be much larger
        // than the digits. Keep air data even when the unit cannot fit.
        for shift in [-step,step,-220.0,220.0,310.0] {
            if clear(shift,30.0) { return shift; }
        }
        -step
    }

    fn draw(&self, o: &mut Overlay, x: f32, y: f32, k: f32, ink: Ink, clear: impl Fn(f32, f32) -> bool) -> f32 {
        let sign = if self.altitude { -1.0 } else { 1.0 };
        let at = |dx: f32, dy: f32| [x+sign*dx*k, y+dy*k];
        let dim = [ink[0],ink[1],ink[2],0.84];
        let readout = self.index(&clear);
        let blocked = readout != 0.0;
        let value = if self.altitude { (self.value/10.0).round()*10.0 } else { self.value };
        let digits = format!("{value:.0}");
        if !self.scales || self.glance {
            // The digits keep their station when the scales are switched off.
            // Unit and number travel together if the contact crosses this station.
            let centre = y + readout*k;
            let suffix = 12.0 + Overlay::figures_width(self.unit, 19.0);
            let w = if self.altitude || self.unit == "KM/H" { 110.0 } else { 89.0 };
            let size = ((2.0*w-24.0-suffix) / Overlay::figures_width(&digits, 1.0)).min(33.0);
            let width = Overlay::figures_width(&digits, size) + suffix;
            // Fixed frames separate air data from target range and closure.
            let edge = [[-w,-28.0],[w,-28.0],[w,28.0],[-w,28.0],[-w,-28.0]];
            for pair in edge.windows(2) {
                let point = |[u,v]: [f32;2]| [x+u*k, centre+v*k];
                o.line(point(pair[0]), point(pair[1]), 2.3*k, ink);
            }
            let start = x - width*0.5*k;
            let base = centre + size*0.5*k;
            o.figures(&digits, [start,base], Align::Left, size*k, ink);
            o.figures(self.unit, [start+width*k,base], Align::Right, 19.0*k, ink);
            return readout;
        }
        for (i, offset) in graduations(self.value, self.step, 8) {
            if blocked { break; }
            let dy = -offset*TICK_HEIGHT;
            if (!self.altitude && i < 0) || dy.abs() > 149.0 || dy.abs() < 31.0 || !clear(dy, 15.0) { continue; }
            let major = i % 5 == 0;
            o.line(at(if major { 60.0 } else { 73.0 },dy),at(85.0,dy),2.2*k,dim);
            if self.labels && major && (52.0..=136.0).contains(&dy.abs()) {
                let n = format!("{:.0}", i as f64*self.step);
                let align = if self.altitude { Align::Left } else { Align::Right };
                o.figures(&n, at(50.0,dy+9.0), align, 18.0*k, dim);
            }
        }
        if !blocked {
            let outline = [(-84.0,-26.0),(67.0,-26.0),(85.0,0.0),(67.0,26.0),(-84.0,26.0),(-84.0,-26.0)];
            for w in outline.windows(2) {
                o.line(at(w[0].0,w[0].1), at(w[1].0,w[1].1), 2.3*k, ink);
            }
        }
        let size = (142.0/Overlay::figures_width(&digits,1.0)).min(32.0);
        o.figures(&digits, at(if blocked { 0.0 } else { -8.0 },readout+0.5*size), Align::Middle, size*k, ink);
        let unit = if blocked { readout-39.0 } else { -170.0 };
        if clear(unit, 14.0) {
            o.figures(self.unit, at(0.0,unit+9.0), Align::Middle, 18.0*k, dim);
        }
        readout
    }
}

// Keep the whole group under its number when a crossing moves the index.
// Only reserve the rows actually drawn, including a low ammunition warning.
fn data_row(foot: f32, bottom: f32, above: Option<f32>, k: f32, last: f32, shift: f32,
            clear: impl Fn(f32,f32) -> bool) -> Option<f32> {
    let half = (last+30.0)*0.5;
    let follow = (shift != 0.0).then_some(foot+shift*k);
    [follow, Some(foot), Some(bottom-(last+16.0)*k), above].into_iter().flatten()
        .find(|&base| clear(base+(half-26.0)*k, half))
}

/// The combat view has no physical combiner. Keep the entire aiming area
/// between the instruments and leave the target clear when it crosses a tape.
pub(crate) fn combat(o: &mut Overlay, s: &Shown, ink: Ink) {
    if s.padlock.is_some() { return; }
    let jet = &s.frame.player;
    let [l,t,r,b] = s.glass.map_or([SAFE,60.0,o.width-SAFE,HEIGHT-60.0], |g| g.clear(o.width));
    let cx = o.width*0.5;
    // On a narrow upright phone the readouts fit above the controls.
    // In landscape reserve a lane for the pointer inside each thumb.
    let upright = s.glass.is_some() && o.width < HEIGHT;
    let room = if let Some(g) = s.glass.filter(|_| !upright) {
        let (left,right) = g.combat_sides(o.width);
        (cx-left).min(right-cx) - 2.0*crate::dogfight::page::arrow_room(&g)
    } else { (cx-l).min(r-cx) };
    let k = glass::marks(s.glass.as_ref()).min(1.42).min(room/327.0);
    if k < 0.35 { return; }
    let side = (o.width*0.292).min(556.0*k).min(room-115.0*k);
    let (left,right) = (cx-side,cx+side);
    let glance = s.view == View::Cockpit && s.camera.att.forward().dot(jet.att.forward()) < cos(deg(40.0));
    let scales = s.settings.scales && !glance;
    let y = if glance { 265.0 } else if upright { 0.28*HEIGHT } else { 0.46*HEIGHT };
    let foot = (y+if scales { 196.0 } else { 84.0 }*k).min(b-91.0*k);
    let metric = s.settings.comfort.metric;
    let active = s.fight.0.phase.is_on();
    let target = s.fight.0.seen().filter(|_| active);
    let cue = crate::dogfight::page::solution(o, s);
    let aircraft = target.map(|p| {
        use crate::dogfight::page::{Contact, contact};
        match contact(o, s, p, cue.is_some()) {
            Contact::Visible(at) | Contact::Outside { at, .. } => at,
        }
    });
    let aiming = cue.is_some_and(|(a, _)| a.in_range());
    let labels = scales && !aiming && s.glass.is_none() && k >= 0.85;
    let sight = cue.map(|(_, p)| p).or_else(|| crate::dogfight::page::fallback_cross(o,s).filter(|_| active));
    let mark = glass::marks(s.glass.as_ref());
    let keep = [(aircraft,(42.0*k).max(37.0*mark)), (sight,(24.0*k).max(24.0*mark))];
    let clear = |x: f32, y: f32, w: f32, h: f32| {
        keep.iter().all(|&(at,gap)| at.is_none_or(|p|
            (p[0]-x).abs() > w*k+gap || (p[1]-y).abs() > h*k+gap))
    };
    if s.view == View::Cockpit && !glance && s.card.is_none() {
        let margin = if metric && !scales { 140.0 } else { 119.0 };
        ladder(o, s, k, [left+margin*k,195.0,right-119.0*k,875.0], ink, aiming, None);
    }
    let top = tape_bottom(t,k)-34.0*k;
    if active && crate::dogfight::page::warning(s).is_none() && clear(cx,top,213.0,36.0) {
        let mag = (to_deg(jet.att.heading_pitch_bank().0) - s.land.map().variation).rem_euclid(360.0);
        if scales {
            heading_tape(o, cx, mag, top, k, ink, labels);
        } else if !glance {
            o.figures(&format!("{:03}", mag.round() as i32 % 360), [cx,top], Align::Middle, 26.0*k, ink);
            for sign in [-1.0,1.0] {
                o.line([cx+sign*8.0*k,top+7.0*k], [cx,top+17.0*k], 2.5*k, ink);
            }
        }
    }
    let (speed,alt,su,au) = if metric { (jet.cas*3.6,jet.pos.y,"KM/H","M") } else { (to_kt(jet.cas),to_ft(jet.pos.y),"KT","FT") };
    let [speed_shift,alt_shift] = [
        (left, Tape { value: speed, unit: su, step: if metric { 20.0 } else { 10.0 }, altitude: false, glance, scales, labels }),
        (right,Tape { value: alt, unit: au, step: if metric { 50.0 } else { 100.0 }, altitude: true, glance, scales, labels }),
    ].map(|(x,tape)| {
        tape.draw(o,x,y,k,ink,|dy,h| {
            let centre = y+dy*k;
            centre-h*k > t && centre+h*k < b && clear(x,centre,116.0,h)
        })
    });
    if glance { return; }
    if s.fight.0.phase.combat_controls() && speed_shift == 0.0 {
        let dy = trend_offset(s.fight.0.speed_trend(),metric,scales);
        let x = left + if scales { 100.0 } else if metric { 125.0 } else { 104.0 } * k;
        if dy != 0.0 && clear(x,y+0.5*dy*k,12.0,0.5*dy.abs()+4.0) {
            trend_arrow(o,[x,y],dy,k,ink);
        }
    }
    let row = |x, width, last| {
        // Leave the heading, the unit above a moving scale and a displaced index clear.
        let top = t+32.0*k;
        let above = (side > (width+204.0)*k && top+(last+12.0)*k < y-202.0*k).then_some(top);
        let shift = if x == left { speed_shift } else { alt_shift };
        let index = y+shift*k;
        let bottom = if upright && !scales && shift == 0.0 { y-40.0*k } else { b };
        data_row(foot,bottom,above,k,last,shift,|centre,h| {
            let (lo,hi) = (centre-h*k,centre+h*k);
            let unit = if scales { 56.0 } else { 34.0 };
            lo > t && hi < b && (hi < index-unit*k || lo > index+32.0*k) && clear(x,centre,width,h)
        })
    };
    let rounds = s.fight.0.show_ammo();
    let (width, last) = if rounds { (84.0,64.0) } else if s.glass.is_none() { (74.0,34.0) } else { (57.0,0.0) };
    // The brake can be out at any power. Report actual deployment on the G row,
    // leaving the lever, delivered thrust and remaining rounds independent.
    let brake = braking(jet);
    let load_text = format!("{:.1} G",jet.g);
    let load_width = Overlay::figures_width(&load_text, 23.0);
    let brake_width = if brake { 24.0 + Overlay::figures_width("BRAKE",20.0) } else { 0.0 };
    let half = (load_width+brake_width)*0.5;
    if let Some(foot) = row(left,half.max(width),last) {
        let load = if jet.g > 7.5 || jet.g < -0.5 { AMBER } else { ink };
        o.figures(&load_text,[left-half*k,foot],Align::Left,23.0*k,load);
        if brake { o.figures("BRAKE",[left+half*k,foot],Align::Right,20.0*k,AMBER); }
        // The solid line is delivered thrust. The caret follows the lever immediately.
        if s.glass.is_none() {
            let bar = |p: f64| [left+(p.clamp(0.0,2.0) as f32-1.0)*64.0*k,foot+27.0*k];
            o.line(bar(0.0),bar(2.0),2.0*k,QUIET);
            o.line(bar(0.0),bar(jet.power.min(1.0)),5.0*k,ink);
            if jet.power > 1.0 { o.line(bar(1.0),bar(jet.power),5.0*k,AMBER); }
            let [x,h] = bar(1.0);
            o.line([x,h-6.0*k],[x,h+6.0*k],2.0*k,ink);
            let [tx,ty] = bar(jet.throttle);
            for sign in [-1.0,1.0] {
                o.line([tx+sign*7.0*k,ty-13.0*k],[tx,ty-5.0*k],3.0*k,WHITE);
            }
        }
        if rounds {
            o.figures(&format!("GUN {:03}",jet.ammo),[left,foot+64.0*k],Align::Middle,22.0*k,if jet.ammo < 60 { AMBER } else { ink });
        }
    }
    // During a recovery, height over terrain takes the place of range
    // and closure even when a high speed dive starts well above 500 ft.
    if crate::dogfight::page::terrain(s) {
        let agl = if metric { jet.agl } else { to_ft(jet.agl) };
        if let Some(y) = row(right,116.0,0.0) {
            o.figures(&format!("AGL {:.0}", agl.max(0.0)), [right,y], Align::Middle, 23.0*k, AMBER);
        }
        return;
    }
    let low = jet.agl < 500.0*FT && !jet.on_ground;
    let ranges = row(right,106.0,if low { 68.0 } else { 33.0 });
    if let Some(foot) = ranges && let Some(to) = target.map(|pos| pos-jet.pos) {
        let range = super::awareness::range(to.length(),metric);
        o.figures(&format!("RNG {range}"),[right,foot],Align::Middle,20.0*k,ink);
        if let Some(other) = s.frame.jet(crate::mission::rejoin::LEADER) {
            let rate = closure(to, jet.vel, other.vel);
            let closing = (if metric { rate*3.6 } else { to_kt(rate) }).round() as i32;
            let rate = format!("VC {closing:+} {su}");
            let h = (210.0 / Overlay::figures_width(&rate,1.0)).min(19.0);
            o.figures(&rate,[right,foot+33.0*k],Align::Middle,h*k,ink);
        }
    }
    // If range and closure have to yield, place height alone in a clear
    // row. The original baseline may now hold the sight or the index.
    if low && let Some(y) = ranges.map(|base| base+68.0*k).or_else(|| row(right,116.0,0.0)) {
        let agl = if metric { jet.agl } else { to_ft(jet.agl) };
        o.figures(&format!("AGL {:.0}",agl.max(0.0)),[right,y],Align::Middle,23.0*k,AMBER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crossing_only_moves_the_g_readout_when_it_would_cover_the_contact() {
        for k in [1.0,1.42] {
            let foot = 497.0 + 84.0*k;
            let at = |target: f32, last| data_row(foot,990.0,Some(100.0),k,last,0.0,|cy,h| (target-cy).abs() > (h+42.0)*k);
            assert_eq!(at(foot+66.0*k,0.0), Some(foot), "no ammunition row");
            assert_eq!(at(foot+66.0*k,64.0), Some(990.0-80.0*k), "keep the gun count");
            assert_eq!(at(foot,0.0), Some(990.0-16.0*k), "clear the G readout");
            assert_eq!(data_row(foot,990.0,Some(100.0),k,34.0,0.0,|cy,_| cy<200.0), Some(100.0));
        }
    }

    #[test]
    fn a_raised_digital_index_takes_its_rows_with_it_if_the_contact_is_clear() {
        for k in [1.0,1.42] {
            let y = 497.0;
            let foot = y+84.0*k;
            let at = |target: f32, last| data_row(foot,990.0,Some(100.0),k,last,-INDEX_RAISE,
                |cy,h| (target-cy).abs() > (h+42.0)*k);
            for last in [0.0,33.0,34.0,64.0,68.0] {
                assert_eq!(at(y+50.0*k,last), Some(foot-INDEX_RAISE*k));
                assert_eq!(at(y-48.0*k,last), Some(foot));
            }
        }
    }

    #[test]
    fn crossing_an_index_keeps_the_number_above_the_aircraft() {
        for (display, k) in [((852,393),1.42), ((1366,768),1.0)] {
            for altitude in [false,true] {
                let mut o = Overlay::new(display);
                let tape = Tape { value: if altitude { 11810.0 } else { 450.0 }, unit: if altitude { "FT" } else { "KT" },
                    step: 10.0, altitude, glance: false, scales: true, labels: false };
                tape.draw(&mut o, 500.0, 500.0, k, GREEN, |dy,_| dy.abs() > 75.0);
                let scale = display.1 as f32/HEIGHT;
                let [l,t,r,b] = o.text_bounds();
                assert!(r-l > 60.0*k*scale && b-t > 48.0*k*scale, "both digits and units remain");
                assert!(b < (500.0-75.0*k)*scale, "above the crossing");
            }
        }
    }

    #[test]
    fn speed_trend_matches_the_moving_ticks_and_stops_at_the_end_of_the_scale() {
        for metric in [false,true] {
            let step = if metric { 20.0/3.6 } else { 10.0*KT };
            for sign in [-1.0,1.0] {
                assert_eq!(trend_offset(sign*step*3.0,metric,true), -sign as f32*3.0*TICK_HEIGHT);
                assert_eq!(trend_offset(sign*step*9.0,metric,true), -sign as f32*149.0);
                assert_eq!(trend_offset(sign*step*12.0,metric,false), -sign as f32*70.0);
                for scales in [true,false] {
                    assert_eq!(trend_offset(sign*KT*5.9,metric,scales), 0.0);
                    let dy = trend_offset(sign*KT*6.1,metric,scales);
                    assert!(dy.abs() > 8.0 && dy.signum() != sign as f32);
                }
            }
        }
    }

    #[test]
    fn closure_is_signed_and_ignores_transverse_motion() {
        let to = V3::FORWARD * 700.0;
        let own = V3::FORWARD * 220.0;
        assert_eq!(closure(to, own, v3(100.0, 0.0, 220.0)), 0.0);
        assert_eq!(closure(to, own, V3::FORWARD * 260.0), -40.0);
        assert_eq!(closure(to, own, V3::FORWARD * -190.0), 410.0);
        assert_eq!(closure(V3::ZERO, own, V3::ZERO), 0.0);
    }

    #[test]
    fn tape_moves_continuously_through_north_and_below_sea_level() {
        let tick = |heading: f64| graduations(heading, 5.0, 5).find(|(i, _)| i.rem_euclid(72) == 0).unwrap().1;
        assert!((tick(359.5) - 0.1).abs() < 1e-5);
        assert!((tick(0.5) + 0.1).abs() < 1e-5);
        let mut altitude = graduations(-25.0, 100.0, 1);
        assert_eq!(altitude.find(|(i, _)| *i == 0), Some((0, 0.25)));
    }

    #[test]
    fn a_diagonal_shot_clears_the_shoulder_but_the_wing_and_fin_stay_clear() {
        let p = [0.0,0.0];
        // At the first hit in the keyboard replay the contact was above the left wing.
        assert!(path_clear(p,1.0,[-30.0,-50.0],36.0));
        assert!(!path_clear(p,1.0,[0.0,-50.0],36.0));
        assert!(!path_clear(p,1.0,[50.0,0.0],36.0));
        assert!(!path_clear(p,1.42,[70.0,0.0],20.0*1.92));
        assert!(path_clear(p,1.42,[0.0,70.0],20.0*1.92));
    }

    #[test]
    fn symbols_share_the_same_clearance_on_phone_and_desktop() {
        for k in [1.0, 1.65] {
            let p = [500.0, 540.0];
            assert!(!separated(p, [500.0, 540.0+32.0*k], k));
            assert!(separated(p, [500.0+48.0*k, 540.0], k));
        }
    }

    #[test]
    fn firing_pass_keeps_one_real_pitch_reference_in_a_climb_or_dive() {
        for sign in [-1, 1] {
            let path = f64::from(37 * sign);
            assert_eq!(firing_reference(path, |_| true), Some(0));
            assert_eq!(firing_reference(path, |p| p.abs() > 20), Some(40 * sign));
            assert_eq!(firing_reference(path, |p| p * sign >= 50), Some(50 * sign));
            assert_eq!(firing_reference(path, |_| false), None);
        }
    }

    #[test]
    fn ladder_keeps_the_horizon_and_follows_the_flight_path() {
        for path in [-65.0, -25.0, 0.0, 15.0, 70.0] {
            assert!(super::show_rung(0,path));
            for offset in [-10, -5, 5, 10] {
                assert!(super::show_rung(path as i32 + offset,path));
            }
            assert!(!super::show_rung(path as i32 + 20,path));
        }
    }

    #[test]
    fn elbows_point_to_the_horizon_even_when_inverted() {
        use guns_core::Quat;
        use guns_render::camera::Camera;
        let bars = pitch_bars().collect::<Vec<_>>();
        assert_eq!(&bars[..5], &[-80,-70,-60,-55,-50]);
        assert_eq!(&bars[bars.len()-5..], &[50,55,60,70,80]);
        for p in bars {
            let pitch = deg(f64::from(p));
            for bank in [-150.0, -90.0, 0.0, 40.0, 180.0] {
                let camera = Camera { eye: V3::ZERO, att: Quat::from_heading_pitch_bank(1.0, pitch, deg(bank)),
                    fov_y: deg(55.0), near: 0.1 };
                for off in [deg(-7.0), deg(7.0)] {
                    let project = |v| camera.project(1.0,v).unwrap();
                    let (x,y) = project(rung(1.0,pitch,off));
                    let (u,v) = project(elbow(1.0,p,off));
                    let (hx,hy) = project(rung(1.0,0.0,off));
                    if p == 0 { assert_eq!((x,y),(u,v)); }
                    else { assert!((u-x)*(hx-x)+(v-y)*(hy-y) > 0.0, "{bank} bank, {p} pitch"); }
                }
            }
        }
    }

    #[test]
    fn dive_bars_slope_by_half_the_marked_angle_in_the_rolling_frame() {
        use guns_core::Quat;
        for degrees in pitch_bars().filter(|&d| d!=0) {
            let pitch = deg(degrees as f64);
            for bank in [-120.0,-60.0,0.0,90.0,180.0] {
                let camera = Camera { eye: V3::ZERO, att: Quat::from_heading_pitch_bank(0.4,pitch,deg(bank)),
                    fov_y: deg(70.0), near: 0.1 };
                let at = |v| camera.project(1.0,v).unwrap();
                let (cx,cy) = at(rung(0.4,pitch,0.0));
                for side in [-1.0,1.0] {
                    let (inner,outer) = (deg(2.7*side),deg(5.5*side));
                    let (x,y) = at(rung(0.4,pitch,inner));
                    let (u,v) = at(outer_end(0.4,degrees,inner,outer));
                    let (dx,dy) = (u-x,v-y);
                    let outward = (x-cx)*dx+(y-cy)*dy;
                    let down = side*((y-cy)*dx-(x-cx)*dy);
                    let angle = to_deg(guns_core::math::atan2(down,outward));
                    assert!((angle-(-0.5*degrees as f64).max(0.0)).abs()<1e-6,"{degrees} {side} {bank}: {angle}");
                }
            }
        }
    }

    #[test]
    fn the_ten_degree_label_clears_the_nose_in_the_demo_turn() {
        // Measured from the 1920 by 1080 projector export in the turn.
        let a = [892.631,755.462];
        let b = [913.729,727.985];
        let nose = [915.12,707.49];
        let k = 1.066;
        let half = 0.5*Overlay::figures_width("10",13.0)+2.0;
        let old = pitch_label(a,b,k,19.0,half,None).unwrap();
        assert!((old[1]-nose[1]).abs()<5.0);
        let new = pitch_label(a,b,k,19.0,half,Some(nose)).unwrap();
        assert!(new[1]+8.0*k < nose[1]-7.0*k);
        assert!(((new[0]-b[0])*(b[1]-a[1])-(new[1]-b[1])*(b[0]-a[0])).abs()<0.01);
        for step in 0..360 {
            let (sin,cos) = (step as f32*std::f32::consts::PI/180.0).sin_cos();
            let at = |d| [b[0]+cos*d,b[1]+sin*d];
            let p = at(12.0);
            if let Some(q) = pitch_label(at(-24.0),b,k,19.0,half,Some(p)) {
                assert!((q[0]-p[0]).abs()>=(21.9+half)*k || (q[1]-p[1]).abs()>=15.9*k);
            }
        }
    }

    #[test]
    fn an_edge_limited_velocity_marker_is_always_crossed() {
        let bounds = [100.0,200.0,520.0,415.0];
        let fit = |p| FlightPath::fit(p, 1.0, bounds, Some([310.0,56.0,500.0])).unwrap();
        for at in [[310.0,265.0], [310.0,480.0], [146.0,388.0]] {
            let path = fit(at);
            assert_eq!(path.at, at);
            assert!(!path.limited);
        }
        let mut o = Overlay::new((1920,1080));
        fit([310.0,265.0]).draw(&mut o,1.0,GREEN);
        let normal = o.mark();
        for (outside,edge) in [
            ([310.0,610.0],[310.0,488.0]), ([420.0,430.0],[420.0,403.0]),
            ([310.0,100.0],[310.0,221.0]), ([800.0,300.0],[494.0,300.0]),
        ] {
            let path = fit(outside);
            assert_eq!(path.at, edge);
            assert!(path.limited);
            let start = o.mark();
            path.draw(&mut o,1.0,GREEN);
            assert_eq!(o.mark()-start, normal+2);
        }
        assert!(FlightPath::fit([0.0;2],1.0,[0.0;4],None).is_none());
    }

    #[test]
    fn pitch_marks_keep_their_angle_and_the_horizon_is_level_in_world_space() {
        for track in [0.0, 1.7, -2.3] {
            for offset in [-15.0, 0.0, 15.0] {
                assert!(rung(track, 0.0, deg(offset)).y.abs() < 1e-9);
            }
            for pitch in [-85.0, -10.0, 5.0, 80.0] {
                let centre = rung(track, deg(pitch), 0.0);
                assert!((centre.y - guns_core::math::sin(deg(pitch))).abs() < 1e-9);
                let tip = rung(track, deg(pitch), deg(7.0));
                assert!((centre.dot(tip) - cos(deg(7.0))).abs() < 1e-9);
            }
        }
    }
}
