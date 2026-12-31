//! Somebody by script who drives with the controls of any device: through these places, no faster than that.

use super::Wheels;
use guns_core::math::{PI, atan2, sin_cos, sq, wrap_pi};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::roads::{Kind, Roads};

/// Identical input timing for offscreen footage and the silent TV check.
pub struct DriveTrial {
    start: f64,
    step: u32,
    route: Route,
}

enum Route { Woods, Pass, City }

impl DriveTrial {
    pub fn new(pass: bool) -> Self { Self { start:0., step:0, route: if pass { Route::Pass } else { Route::Woods } }
    }

    pub fn city() -> Self {
        Self { start:0., step:0, route: Route::City } }

    pub fn pads(&mut self, app: &mut crate::App, now: f64) -> [guns_core::Held;2] {
        use guns_core::Held;
        let pad = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
        if self.step == 3 {
            match self.route {
                Route::Pass => if let Err(e) = app.start_pass(&pad) { log::error!("pass trial unavailable: {e}"); },
                Route::City => app.start_city(&pad),
                Route::Woods => app.start_woods(&pad),
            }
            self.start = now;
        }
        // Give the first camera its own timed interval before inviting a
        // second pad. Use display time so a slow machine still reaches both.
        let elapsed = now - self.start;
        let invite = self.step >= 4 && elapsed >= 16.;
        let power = if self.step >= 4 && ((1.0..5.0).contains(&elapsed) || (17.0..21.0).contains(&elapsed)) { 0.42 } else { 0. };
        let pads = [0,1].map(|seat| {
            let press = match (self.step, seat) { (4,0) if invite => button::L3, (7,1) => button::A, _ => 0 };
            Held { id: seat+1, model: seat+3, input: DeviceInput {
                buttons: press, pressed: press, triggers: [0.,power], ..pad
            }}
        });
        if self.step < 4 || invite { self.step = self.step.saturating_add(1); }
        pads
    }
}

pub struct Guest {
    pub device: Device,
    pub places: Vec<[f64; 2]>,
    pub fast: f64,
    next: usize,
    /// Seconds that it has been getting nowhere, and seconds of backing out that are left.
    stuck: f64,
    backs: f64,
    /// Seconds since he last pressed a remote's middle.
    since: f64,
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

/// The places along the shortest way by road from near one place to near another, on the right of each road.
pub fn by_road(roads: &Roads, from: [f64; 2], to: [f64; 2]) -> Vec<[f64; 2]> {
    let open = |w: usize| { let w = &roads.ways[w]; !w.tunnel && !matches!(w.kind, Kind::Rail | Kind::Taxiway) };
    let nearest = |p: [f64; 2]| (0..roads.nodes.len()).filter(|n| roads.at(*n).iter().any(|w| open(*w as usize))).min_by(|a, b| apart(roads.nodes[*a].at, p).total_cmp(&apart(roads.nodes[*b].at, p)));
    let (Some(start), Some(goal)) = (nearest(from), nearest(to)) else { return Vec::new() };
    let mut best = vec![(f64::MAX, usize::MAX); roads.nodes.len()];
    best[start].0 = 0.0;
    let mut next = std::collections::BTreeSet::from([(0u64, start)]);
    while let Some((_, n)) = next.pop_first() {
        if n == goal {
            break;
        }
        for w in roads.at(n).iter().map(|w| *w as usize).filter(|w| open(*w)) {
            let way = &roads.ways[w];
            if way.one_way && way.from != n {
                continue;
            }
            let other = if way.from == n { way.to } else { way.from };
            let long = best[n].0 + way.length;
            if long < best[other].0 {
                best[other] = (long, w);
                next.insert(((long * 100.0) as u64, other));
            }
        }
    }
    let (mut ways, mut n) = (Vec::new(), goal);
    while n != start && best[n].1 != usize::MAX {
        let way = &roads.ways[best[n].1];
        ways.push((best[n].1, way.to == n));
        n = if way.to == n { way.from } else { way.to };
    }
    let mut places = Vec::new();
    for (w, forward) in ways.into_iter().rev() {
        let way = &roads.ways[w];
        let right = way.right_lane();
        let mut d = 4.0;
        while d < way.length - 3.0 {
            let (at, heading) = roads.along(w, if forward { d } else { way.length - d });
            let (s, c) = sin_cos(if forward { heading } else { heading + PI });
            places.push([at[0] + c * right, at[1] - s * right]);
            d += 8.0;
        }
    }
    places
}

/// Metres between the points of a line that is driven along.
const APART: f64 = 2.0;

impl Guest {
    /// The first place is where the line begins, which is best near the car.
    pub fn new(device: Device, places: Vec<[f64; 2]>, fast: f64) -> Guest {
        let mut line: Vec<[f64; 2]> = places.first().copied().into_iter().collect();
        for pair in places.windows(2) {
            let parts = (apart(pair[0], pair[1]) / APART).ceil().max(1.0);
            line.extend((1..=parts as usize).map(|k| [0, 1].map(|i| pair[0][i] + (pair[1][i] - pair[0][i]) * k as f64 / parts)));
        }
        Guest { device, places: line, fast, next: 0, stuck: 0.0, backs: 0.0, since: 1.0 }
    }
    pub fn is_there(&self) -> bool {
        self.next + 2 >= self.places.len()
    }

    pub fn input(&mut self, w: &Wheels) -> DeviceInput {
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let speed = w.car.speed();
        let here = [w.car.pos.x, w.car.pos.z];
        let at = |k: usize| self.places[k.min(self.places.len() - 1)];
        // Whatever of the line is nearest, a little way on, and never back.
        self.next = (self.next..self.places.len().min(self.next + 14)).min_by(|a, b| apart(at(*a), here).total_cmp(&apart(at(*b), here))).unwrap_or(self.next);
        let way = |a: [f64; 2], b: [f64; 2]| atan2(b[0] - a[0], b[1] - a[1]);
        let (steer, go) = if self.is_there() {
            (0.0, if speed > 0.1 { if w.hands.gentle { -0.3 } else { -0.6 } } else { 0.0 })
        } else {
            let look = ((3.5 + 0.55 * speed.abs()) / APART) as usize;
            let off = wrap_pi(way(here, at(self.next + look.max(1))) - w.car.att.forward().heading());
            // As slow as the sharpest bend that is coming needs.
            let mut fast = self.fast;
            for k in 0..(1.6 * speed.abs() / APART) as usize + 5 {
                let n = self.next + k;
                let bend = wrap_pi(way(at(n + 3), at(n + 6)) - way(at(n), at(n + 3))).abs();
                let round = 3.0 * APART / bend.max(1e-3);
                fast = fast.min((4.0 * round).sqrt() + 0.25 * k as f64 * APART).max(self.fast.min(3.0));
            }
            ((2.2 * off).clamp(-1.0, 1.0), ((fast - speed) * 0.5).clamp(-0.8, 1.0))
        };
        self.stuck = if go > 0.3 && speed.abs() < 0.4 && !w.hands.gentle { self.stuck + 1.0 / 60.0 } else { 0.0 };
        if self.stuck > 1.2 {
            (self.stuck, self.backs) = (0.0, 2.2);
        }
        self.backs -= 1.0 / 60.0;
        let (steer, go) = if self.backs > 0.0 { (-steer.signum(), -0.7) } else { (steer, go) };
        if self.device == Device::Keyboard {
            input.keys |= if steer > 0.15 { key::RIGHT } else if steer < -0.15 { key::LEFT } else { 0 };
            input.keys |= if go > 0.1 { key::UP } else if go < -0.2 { key::DOWN } else { 0 };
        } else if self.device == Device::Remote {
            // It goes by itself: he only tells it to begin, to go faster, and to slow down.
            input.left[0] = steer as f32;
            self.since += 1.0 / 60.0;
            if go < -0.2 {
                input.buttons = button::PLAY_PAUSE;
            } else if go > 0.3 && self.since > if speed < 0.4 { 1.5 } else { 4.0 } && (speed < 0.4 || self.fast - speed > 6.0) {
                (input.buttons, input.pressed, self.since) = (button::CLICK, button::CLICK, 0.0);
            }
        } else {
            input.left[0] = steer as f32;
            input.triggers = [(-go).max(0.0) as f32, go.max(0.0) as f32];
        }
        input
    }
}
