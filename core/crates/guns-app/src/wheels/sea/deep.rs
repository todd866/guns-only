//! The sounding chart and the arcade duel share the same underwater relief.
use super::*;

fn axis() -> V3 {
    V3::from_heading(deg(108.), 0.)
}
fn origin() -> V3 {
    v3(-32400., 0., -34700.)
}
fn offset(along: f64, across: f64) -> V3 {
    axis() * along + V3::UP.cross(axis()) * across
}

pub(in crate::wheels) fn peaks() -> impl Iterator<Item = (V3, f64)> {
    [
        (115., -77., 0.96),
        (173., 95., 1.),
        (318., -13., 0.84),
        (450., -113., 0.91),
        (543., 53., 0.98),
        (-127., 108., 0.75),
        (-230., -86., 0.99),
        (-380., 35., 0.9),
        (10., -216., 0.83),
        (42., 273., 1.),
        (346., 220., 0.94),
        (255., -254., 1.),
    ]
    .into_iter()
    .map(|(a, b, s)| (origin() + offset(a, b), s))
}
fn reef_turn(c: V3) -> f64 {
    sin(c.x * 0.37) * 3.
}
fn bottom(p: V3) -> f64 {
    peaks().fold(-110_f64, |y, (c, s)| {
        let d = (p - c).flat();
        let r = d.length() / s;
        if r > 120. {
            return y;
        }
        let angle = atan2(d.z, d.x) + reef_turn(c);
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..9 {
            let mid = (lo + hi) * 0.5;
            if guns_render::guns_life::picture::reef_radius(angle, mid) < r { lo = mid } else { hi = mid }
        }
        y.max(-110. + 100. * s * (1. - lo))
    })
}
fn blocked(a: V3, b: V3) -> bool {
    (0..=64).any(|i| {
        let p = a + (b - a) * (i as f64 / 64.);
        p.y <= bottom(p) + 1.
    })
}

#[derive(Clone, Copy)]
struct Pulse {
    start: V3,
    end: V3,
    age: f64,
}
impl Pulse {
    fn at(self) -> V3 {
        self.start + (self.end - self.start) * self.age
    }
}

pub(super) struct Dive {
    pub depth: f64,
    pub target: f64,
    pub rival: V3,
    score: [u8; 2],
    shots: [Option<Pulse>; 2],
    next: [f64; 2],
    active: bool,
    bearing: f64,
}
impl Dive {
    pub fn new(kind: Craft) -> Self {
        let depth = if kind == Craft::Scout { 24. } else { 40. };
        Self {
            depth,
            target: depth,
            rival: origin() + offset(205., 0.) - V3::UP * depth,
            score: [0; 2],
            shots: [None; 2],
            next: [0.; 2],
            active: false,
            bearing: deg(198.),
        }
    }
    fn done(&self) -> bool {
        self.score.contains(&3)
    }
    fn lined_up(&self, at: V3, f: V3) -> bool {
        let delta = self.rival - at;
        delta.flat().unit_or(f).dot(f) > 0.70 && delta.y.abs() < 34. && delta.length() < 360.
    }
    pub fn cue(&self, at: V3, f: V3) -> String {
        if self.done() {
            return if self.score[0] == 3 { "WIN   /   PING TO REPLAY" } else { "LOST   /   PING TO REPLAY" }.into();
        }
        if !self.active {
            return format!("{:.0} M   /   PING TO DUEL", self.depth);
        }
        let state = if self.shots[1].is_some() {
            "DODGE"
        } else if self.next[0] > 0. {
            "CHARGING"
        } else if (self.rival - at).length() >= 360. {
            "OUT OF RANGE"
        } else if (self.rival.y - at.y).abs() >= 34. {
            if self.rival.y > at.y { "RISE" } else { "DIVE" }
        } else if !self.lined_up(at, f) {
            "TURN"
        } else if blocked(at, self.rival) {
            "COVER"
        } else {
            "READY"
        };
        format!("{:.0} M   {} - {}   {state}", self.depth, self.score[0], self.score[1])
    }
    pub fn ping(&mut self, at: V3, f: V3) {
        if self.done() {
            self.score = [0; 2];
            self.active = false;
            self.shots = [None; 2];
            self.next = [0.; 2];
        }
        if self.next[0] > 0. {
            return;
        }
        if !self.active {
            self.active = true;
            self.next[1] = 1.35;
        }
        let locked = self.lined_up(at, f);
        self.shots[0] = Some(Pulse { start: at, end: if locked { self.rival } else { at + f * 275. }, age: 0. });
        self.next[0] = 2.35;
    }
    pub fn tick(&mut self, pos: V3, f: V3, kind: Craft, age: f64) {
        let big = kind == Craft::Nuclear;
        let rate = if big { 6. } else { 11. };
        let half = kind.handling()[4];
        let limit = (-4..=4).map(|i| -bottom(pos + f * (i as f64 * half / 4.)) - kind.handling()[5] - 2.).fold(99., f64::min);
        self.depth = (self.depth + (self.target - self.depth).clamp(-DT * rate, DT * rate)).min(limit.max(0.));
        if self.done() {
            return;
        }
        let old = self.rival;
        self.rival = origin() + offset(205. + 38. * sin(age * 0.17), 41. * sin(age * 0.24)) - V3::UP * (32. + 12. * sin(age * 0.19));
        self.rival.y = self.rival.y.max(bottom(self.rival) + 5.);
        self.bearing = (self.rival - old).heading();
        if !self.active {
            return;
        }
        let at = pos - V3::UP * self.depth;
        for t in &mut self.next {
            *t = (*t - DT).max(0.);
        }
        if self.next[1] <= 0. && (at - self.rival).length() < 360. && !blocked(self.rival, at) {
            self.shots[1] = Some(Pulse { start: self.rival, end: at, age: 0. });
            self.next[1] = 3.6;
        }
        for i in 0..2 {
            let Some(mut shot) = self.shots[i] else { continue };
            shot.age += DT / if i == 0 { 1.05 } else { 2.1 };
            if shot.at().y <= bottom(shot.at()) + 1. {
                self.shots[i] = None;
                continue;
            }
            if shot.age >= 1. {
                self.shots[i] = None;
                let target = if i == 0 { self.rival } else { at };
                if (target - shot.end).length() < 15. && !blocked(shot.start, shot.end) {
                    self.score[i] += 1;
                    if self.done() {
                        self.shots = [None; 2];
                        return;
                    }
                }
            } else {
                self.shots[i] = Some(shot)
            }
        }
    }

    pub fn bodies(&self, out: &mut Vec<Body>, base: Body, time: f64) {
        out.push(Body {
            shape: Shape::ScoutSub,
            at: self.rival,
            turn: Quat::from_heading_pitch_bank(self.bearing, 0., 0.),
            tint: [1., 0.065, 0.016],
            scale: 2.25,
            vel: V3::ZERO,
            ..base
        });
        for (i, shot) in self.shots.iter().enumerate() {
            let Some(p) = shot else { continue };
            let d = p.end - p.start;
            out.push(Body {
                shape: Shape::EchoRing,
                at: p.at(),
                turn: Quat::from_heading_pitch_bank(d.heading(), atan2(d.y, d.flat().length()), 0.),
                tint: if i == 0 { [0.02, 1., 0.9] } else { [1., 0.12, 0.01] },
                scale: (4. + p.age * 12.) as f32,
                vel: V3::ZERO,
                ..base
            });
        }
        for (at, scale) in peaks() {
            out.push(Body {
                shape: Shape::Reef,
                at: at - V3::UP * 110.,
                scale: scale as f32,
                turn: Quat::from_heading_pitch_bank(reef_turn(at), 0., 0.),
                pose: [0., 0., 0., -1.],
                tint: [1.; 3],
                vel: V3::ZERO,
            });
        }
        // World-anchored rows of drifting arrows. Both length and travel
        // speed follow the same local water velocity that drives the hull.
        for i in -3..=3 {
            for j in -3..=3 {
                let mut at =
                    v3((base.at.x / 58.).round() * 58. + 58. * i as f64, 0., (base.at.z / 58.).round() * 58. + 58. * j as f64);
                let v = current(at, time);
                if v.length() < 0.12 {
                    continue;
                }
                let phase = (time + at.x * 0.07 + at.z * 0.035).rem_euclid(14.);
                at += v * (phase - 7.);
                at.y = -53. + 14. * sin(at.z / 63.);
                if at.y < bottom(at) + 2. {
                    continue;
                }
                out.push(Body {
                    shape: Shape::Stream,
                    at,
                    scale: ((0.55 + v.length() * 0.64) * phase.min(14. - phase).min(1.)) as f32,
                    turn: Quat::from_heading_pitch_bank(v.heading(), 0., 0.),
                    tint: [0.04, 0.94, 0.89],
                    vel: v,
                    ..base
                });
            }
        }
    }
}

impl Vessel {
    pub(super) fn chase_eye(&self, h: f64, back: f64, up: f64) -> (V3, f64) {
        let at = self.pos - V3::UP * self.depth();
        let away = -V3::from_heading(h, 0.) * back;
        let mut lift = up;
        for i in 1..=16 {
            let u = i as f64 / 16.;
            lift = lift.max((bottom(at + away * u) + 2. - at.y) / u);
        }
        (at + away + V3::UP * lift, -0.21 - atan2(lift, back) + atan2(up, back))
    }
    pub(super) fn crest(&self) -> Option<Wake> {
        let neck = self.wyrm(4.);
        if neck.y.abs() > 3. || self.age.rem_euclid(52.) > 21. {
            return None;
        }
        Some(Wake { at: v3(neck.x, 0.12, neck.z), heading: deg(198.) as f32, long: 24., strength: 0.76 })
    }
    fn wyrm(&self, i: f64) -> V3 {
        let t = self.age.rem_euclid(52.);
        let [x, z] = self.kind.berth();
        let ahead = match self.kind {
            Craft::Launch => 302.,
            Craft::Seiner => 159.,
            Craft::Freighter => 178.,
            _ => 117.,
        };
        let neck = 8.5 * (1. - i / 5.).max(0.);
        let y = neck + 2.25 * sin(t * 1.65 - i * 0.77) - 0.3 - ((t - 12.).abs() - 5.).max(0.) * 3.;
        v3(x, y, z) + offset(ahead + 4. * sin(i * 0.56 - t), 5. * (t - 8.) - i * 2.8)
    }
    pub fn serpent(&self, out: &mut Vec<Body>, base: Body) {
        if self.age.rem_euclid(52.) > 28. {
            return;
        }
        for i in 0..22 {
            let p = self.wyrm(i as f64);
            let q = self.wyrm(i as f64 + 1.);
            let d = p - q;
            let head = i == 0;
            out.push(Body {
                shape: if head { Shape::WyrmHead } else { Shape::WyrmBody },
                at: if head { p } else { (p + q) * 0.5 },
                turn: Quat::from_heading_pitch_bank(d.heading(), if head { 0.08 } else { atan2(d.y, d.flat().length()) }, 0.),
                tint: [0.015, 0.32, 0.26],
                scale: if head { 1.2 } else { d.length() as f32 * (1. - 0.012 * i as f32) },
                vel: offset(0., 5.),
                ..base
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patrol_is_peaceful_until_challenged_then_first_to_three_wins() {
        let mut d = Dive::new(Craft::Scout);
        let pos = origin();
        for _ in 0..1500 {
            d.tick(pos, axis(), Craft::Scout, 0.);
        }
        assert_eq!(d.score, [0, 0]);
        for tick in 0..850 {
            if tick % 300 == 0 {
                d.ping(pos - V3::UP * d.depth, axis());
            }
            d.tick(pos, axis(), Craft::Scout, tick as f64 * DT);
        }
        assert_eq!(d.score, [3, 1]);
        d.ping(pos - V3::UP * d.depth, -axis());
        assert_eq!(d.score, [0, 0]);
        for tick in 0..1500 {
            d.tick(pos, axis(), Craft::Scout, tick as f64 * DT);
        }
        assert_eq!(d.score, [0, 3]);
    }

    #[test]
    fn summit_blocks_a_ping_and_lifts_the_keel() {
        let c = peaks().next().unwrap().0;
        let a = c - V3::UP * 45.;
        assert!(blocked(a - axis() * 90., a + axis() * 90.));
        assert!(!blocked(a - axis() * 90. + V3::UP * 40., a + axis() * 90. + V3::UP * 40.));
        let mut d = Dive::new(Craft::Nuclear);
        d.tick(c, axis(), Craft::Nuclear, 0.);
        assert!(d.depth <= 7.);
    }
}
