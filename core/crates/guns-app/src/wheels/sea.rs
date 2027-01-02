//! Small craft, a coastal freighter and a harbour tug with an independently moving tow.
mod deep;
use super::*;
use guns_core::math::{TAU, atan2, sin, smoothstep};
use guns_render::guns_life::Wake;

// (invented) An accelerated cycle. Water runs up the middle of the arm first, with
// weaker delayed flow on the banks. The headlands turn and squeeze the stream.
fn current(at: V3, time: f64) -> V3 {
    let axis = V3::from_heading(deg(108.0), 0.0);
    let across = V3::UP.cross(axis);
    let q = at - v3(-32400.0, 0.0, -34700.0);
    let along = q.dot(axis);
    let offset = q.dot(across) - 320.0 * sin(along / 1850.0);
    let bank = smoothstep(offset.abs(), 530.0, 3400.0);
    let phase = time * TAU / 600.0 + 0.79 - bank * 0.62 - along * 0.000038;
    let tide = sin(phase);
    let narrows = 1.0 / (1.0 + sq((along - 1780.0) / 720.0));
    let main = tide * (2.22 + 1.05 * narrows + 0.22 * tide) * (1.0 - 0.76 * bank);
    // Cross-stream set changes sign on the two sides of a rip.
    let set = 0.24 * sin(along / 106.0 + offset / 95.0) + 0.09 * sin(phase * 2.0 + along / 72.0);
    let side = tide * 0.56 * bank * sin(along / 310.0 + phase);
    (axis + across * set) * main + across * side
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Craft {
    Seiner,
    Launch,
    Freighter,
    Tug,
    Scout,
    Nuclear,
}

impl Craft {
    pub(super) fn sub(self) -> bool {
        matches!(self, Self::Scout | Self::Nuclear)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Scout => "GLASSFIN",
            Self::Nuclear => "POLAR NIGHT",
            Self::Seiner => "SILVER FIN",
            Self::Launch => "TIDE RUNNER",
            Self::Freighter => "NORTH SOUND",
            Self::Tug => "OXBOW AND BARGE",
        }
    }
    pub(super) fn berth(self) -> [f64; 2] {
        match self {
            Self::Scout | Self::Nuclear => [-32400., -34700.],
            Self::Seiner => [-29_700.0, -34_850.0],
            Self::Launch => [-28_900.0, -35_150.0],
            Self::Freighter => [-34_800.0, -35_400.0],
            Self::Tug => [-32_400.0, -34_700.0],
        }
    }
    pub(super) fn specs(self) -> &'static str {
        match self {
            Self::Scout => "8 M   /   SURVEY",
            Self::Nuclear => "93 M   /   NUCLEAR",
            Self::Seiner => "8 M   /   FISHING BOAT",
            Self::Launch => "6 M   /   TWIN OUTBOARDS",
            Self::Freighter => "71 M   /   COASTAL CARGO",
            Self::Tug => "16 M   /   42 M TOW",
        }
    }
    // (invented) Cruise speed, thrust per tonne, hard-over yaw rate, helm response, half length and beam.
    fn handling(self) -> [f64; 6] {
        match self {
            Self::Scout => [14., 3.5, 0.7, 0.34, 4.6, 2.],
            Self::Nuclear => [21., 1.65, 0.16, 1.6, 47., 5.5],
            Self::Seiner => [12.5, 2.6, 0.54, 0.55, 4.3, 1.4],
            Self::Launch => [28.0, 5.8, 0.92, 0.27, 3.1, 1.1],
            Self::Freighter => [13.0, 0.92, 0.116, 2.6, 37.0, 7.0],
            Self::Tug => [9.8, 2.0, 0.42, 0.72, 8.5, 3.3],
        }
    }
    pub(super) fn top(self) -> f64 {
        self.handling()[0]
    }
}

#[derive(Clone, Copy)]
struct Tow {
    pos: V3,
    vel: V3,
    heading: f64,
    spin: f64,
}

pub(super) struct Vessel {
    pub kind: Craft,
    age: f64,
    time: f64,
    dive: Option<deep::Dive>,
    pos: V3,
    vel: V3,
    heading: f64,
    spin: f64,
    roll: f64,
    trim: f64,
    heave: f64,
    tow: Option<Tow>,
    look: f64,
    pub grounded: bool,
    pub gate: usize,
    lead_clear: bool,
    finished: f64,
    pub coast: Vec<[[f64; 2]; 2]>,
    chart_at: V3,
}

fn clear(p: V3, h: f64, length: f64, beam: f64, land: &dyn Land) -> bool {
    let f = V3::from_heading(h, 0.0);
    let r = V3::UP.cross(f);
    [-length, 0.0, length].into_iter().all(|z| {
        [-beam, beam].into_iter().all(|x| {
            let q = p + f * z + r * x;
            q.x.abs() < 61000.0 && q.z.abs() < 61000.0 && land.height(q.x, q.z) < 0.24 && !land.struck(q, 0.5)
        })
    })
}

impl Vessel {
    fn launch(kind: Craft, land: &dyn Land) -> Option<Self> {
        let [x, z] = kind.berth();
        let heading = deg(108.0);
        let [_, _, _, _, l, b] = kind.handling();
        let pos = v3(x, 0.0, z);
        if !clear(pos, heading, l, b, land) {
            return None;
        }
        let tow =
            (kind == Craft::Tug).then(|| Tow { pos: pos - V3::from_heading(heading, 0.0) * 56.0, vel: V3::ZERO, heading, spin: 0.0 });
        if tow.is_some_and(|t| !clear(t.pos, t.heading, 21.0, 5.6, land)) {
            return None;
        }
        Some(Self {
            kind,
            age: 0.,
            time: 0.,
            dive: kind.sub().then(|| deep::Dive::new(kind)),
            pos,
            vel: V3::ZERO,
            heading,
            spin: 0.0,
            roll: 0.0,
            trim: 0.0,
            heave: 0.0,
            tow,
            look: 0.0,
            grounded: false,
            gate: 0,
            lead_clear: false,
            finished: 0.0,
            coast: Vec::new(),
            chart_at: V3::ZERO,
        })
    }

    // A local chart shows the same shoals that stop the hull. Only survey
    // when the boat has moved far enough to need another patch.
    fn survey(&mut self, land: &dyn Land) {
        if (self.chart_at - self.pos).length() < 1000.0 {
            return;
        }
        self.chart_at = self.pos;
        self.coast.clear();
        let size = 140.0;
        let mut north = [false; 81];
        for j in -40..=40 {
            let mut west = false;
            for i in -40..=40 {
                let x = self.pos.x + f64::from(i) * size;
                let z = self.pos.z + f64::from(j) * size;
                let dry = land.height(x, z) >= 0.24;
                let a = [x - 70.0, z - 70.0];
                if i > -40 && dry != west {
                    self.coast.push([a, [a[0], z + 70.0]]);
                }
                if j > -40 && dry != north[(i + 40) as usize] {
                    self.coast.push([a, [x + 70.0, a[1]]]);
                }
                north[(i + 40) as usize] = dry;
                west = dry;
            }
        }
    }

    pub(super) fn depth(&self) -> f64 {
        self.dive.as_ref().map_or(0., |d| d.depth)
    }
    pub(super) fn peaks(&self) -> impl Iterator<Item = (V3, f64)> {
        deep::peaks()
    }
    pub(super) fn control(&mut self, action: usize) {
        let f = self.forward();
        if let Some(d) = &mut self.dive {
            match action {
                0 => d.target = (d.target + 15.).min(99.),
                1 => d.target = (d.target - 15.).max(0.),
                _ => d.ping(self.pos - V3::UP * d.depth, f),
            }
        }
    }
    fn channel(&self, i: usize) -> V3 {
        let [x, z] = self.kind.berth();
        let f = V3::from_heading(deg(108.0), 0.0);
        let side = if i == 1 { 22.0 } else { 0.0 };
        v3(x, 0.0, z) + f * [145.0, 340.0, 580.0][i] + V3::UP.cross(f) * side
    }

    pub(super) fn mark(&self) -> Option<[f64; 2]> {
        if let Some(d) = &self.dive {
            return Some([d.rival.x, d.rival.z]);
        }
        (self.gate < 3).then(|| {
            let p = self.channel(self.gate);
            [p.x, p.z]
        })
    }

    pub(super) fn cue(&self, time: f64) -> Option<String> {
        if let Some(d) = &self.dive {
            return Some(d.cue(self.pos - V3::UP * d.depth, self.forward()));
        }
        if self.grounded {
            return Some("SHALLOWS".into());
        }
        if self.lead_clear {
            return Some("CLEAR THE TOW".into());
        }
        if let Some([x, z]) = self.mark() {
            let metres = (v3(x, 0.0, z) - self.pos).length();
            return Some(format!("{} / 3   {metres:.0} M", self.gate + 1));
        }
        (time - self.finished < 5.0).then(|| "CHANNEL CLEAR".into())
    }

    fn check_gate(&mut self, previous: (V3, f64, Option<Tow>), time: f64) {
        if self.gate >= 3 {
            return;
        }
        let mid = self.channel(self.gate);
        let f = V3::from_heading(deg(108.0), 0.0);
        let across = V3::UP.cross(f);
        let crosses =
            |a: V3, b: V3, beam: f64| (a - mid).dot(f) < 0.0 && (b - mid).dot(f) >= 0.0 && (b - mid).dot(across).abs() + beam < 34.0;
        self.lead_clear |= crosses(previous.0, self.pos, self.kind.handling()[5]);
        if !self.lead_clear {
            return;
        }
        if let (Some(old), Some(now)) = (previous.2, self.tow) {
            let stern = |t: Tow| t.pos - V3::from_heading(t.heading, 0.0) * 21.0;
            if !crosses(stern(old), stern(now), 5.6) {
                return;
            }
        }
        self.gate += 1;
        self.lead_clear = false;
        self.finished = time;
    }

    fn att(&self) -> Quat {
        Quat::from_heading_pitch_bank(self.heading, self.trim, self.roll)
    }
    fn forward(&self) -> V3 {
        V3::from_heading(self.heading, 0.0)
    }

    fn step(&mut self, hands: &mut hands::Hands, time: f64, land: &dyn Land, squall: f64) {
        let [top, thrust, rate, helm, length, beam] = self.kind.handling();
        let f = self.forward();
        let r = V3::UP.cross(f);
        let flow = current(self.pos, time);
        let water = self.vel - flow;
        let speed = f.dot(water);
        let shear = current(self.pos + f * length, time) - current(self.pos - f * length, time);
        let p = hands.pedals(f.dot(self.vel));
        let lever = if p.reverse { -p.go } else { p.go };
        let braking = lever * speed < 0.0 || p.handbrake;
        let power = if p.handbrake {
            0.0
        } else if braking {
            lever * 1.5
        } else if lever < 0.0 {
            lever * 0.34
        } else {
            lever
        };
        let drag = speed.abs() * speed * thrust / sq(top) + speed * (0.012 + 0.17 / (1.0 + sq(speed)));
        self.vel = self.vel + f * ((power * thrust - drag) * DT) - r * (water.dot(r) * DT * (1.5 + 1.0 / helm));
        if p.handbrake {
            self.vel *= 1.0 - DT * 0.85
        }
        // A bow thruster keeps the heavy hulls manoeuvrable at a walking pace.
        let assist = if length > 7.0 { 0.46 } else { 0.08 };
        let steerage = lerp(assist, 1.0, smoothstep(speed.abs(), 0.0, top * 0.45));
        let direction = if speed < -0.35 { -1.0 } else { 1.0 };
        self.spin += (direction * p.steer * rate * steerage + shear.dot(r) / (2.0 * length) - self.spin) * lag(DT, helm);
        let before = (self.pos, self.heading, self.tow);
        if let Some(t) = &mut self.tow {
            let ahead = V3::from_heading(t.heading, 0.0);
            let side = V3::UP.cross(ahead);
            let delta = self.pos - f * 6.2 - (t.pos + ahead * 20.0);
            let n = delta.unit_or(f);
            let stretch = (delta.length() - 30.0).max(0.0);
            // A slack hawser cannot push. Damp the speed at which the two fairleads separate.
            let away = n.dot(self.vel - r * (6.2 * self.spin) - t.vel - side * (20.0 * t.spin));
            let tension = if stretch > 0.0 { (stretch * 3.0 + away * 1.35).clamp(0.0, 22.0) } else { 0.0 };
            self.vel -= n * (tension * DT);
            self.spin += n.dot(r) * tension * 0.018 * DT;
            let drift = t.vel - current(t.pos, time);
            let twist = current(t.pos + ahead * 21.0, time) - current(t.pos - ahead * 21.0, time);
            t.vel += (n * (tension * 0.40) - side * (side.dot(drift) * 0.78) - drift * (0.021 * drift.length())) * DT;
            t.spin += (n.dot(side) * tension * 0.055 + twist.dot(side) / 42.0 - t.spin * 1.1) * DT;
            t.heading = wrap_pi(t.heading + t.spin * DT);
            t.pos += t.vel * DT;
            // Keep the tug outside the barge even when backing down on a slack line.
            let d = self.pos - t.pos;
            if d.dot(ahead).abs() < 28.5 && d.dot(side).abs() < 8.7 {
                self.vel = self.vel + d.unit_or(f) * (0.6 - (self.vel - t.vel).dot(d.unit_or(f))).max(0.0);
            }
        }
        self.heading = wrap_pi(self.heading + self.spin * DT);
        self.pos += self.vel * DT;
        self.grounded =
            !clear(self.pos, self.heading, length, beam, land) || self.tow.is_some_and(|t| !clear(t.pos, t.heading, 21.0, 5.6, land));
        if self.grounded {
            (self.pos, self.heading, self.tow) = before;
            self.vel *= -0.12;
            self.spin *= -0.1;
            if let Some(t) = &mut self.tow {
                t.vel = V3::ZERO;
                t.spin = 0.0;
            }
        }
        self.age += DT;
        self.time = time;
        let forward = self.forward();
        if let Some(d) = &mut self.dive {
            d.tick(self.pos, forward, self.kind, self.age)
        } else {
            self.check_gate(before, time);
        }
        self.survey(land);
        let chop = sin(1.72 * time + self.pos.x * 0.06 + self.pos.z * 0.04)
            + squall * 0.82 * sin(2.4 * time - self.pos.x * 0.03 + self.pos.z * 0.08);
        let light = (4.0 / length).min(1.0);
        self.heave = (0.05 + light * 0.075) * chop;
        self.roll += ((self.spin * speed * 0.023).clamp(-0.32, 0.32) + 0.026 * light * sin(time * 1.4) - self.roll) * lag(DT, 0.45);
        self.trim += (light * (0.024 * chop + 0.09 * speed / top + 0.04 * power) - self.trim) * lag(DT, 0.47);
        self.look += (hands.look[0] * 2.75 - self.look) * lag(DT, 0.18);
    }

    pub(super) fn camera(&self, bridge: bool) -> Camera {
        if self.kind.sub() {
            let big = self.kind == Craft::Nuclear;
            let h = self.heading + self.look + if big && !bridge { 0.38 } else { 0. };
            let back = if bridge {
                0.
            } else if big {
                119.
            } else {
                19.
            };
            let up = if bridge {
                if big { 12. } else { 2.5 }
            } else if big {
                32.
            } else {
                7.
            };
            let (eye, pitch) = if bridge { (self.pos + V3::UP * (up - self.depth()), -0.08) } else { self.chase_eye(h, back, up) };
            return Camera { eye, att: Quat::from_heading_pitch_bank(h, pitch, 0.), fov_y: deg(60.), near: 0.17 };
        }
        let (back, up, angle, deck) = match self.kind {
            Craft::Scout | Craft::Nuclear => unreachable!(),
            Craft::Seiner => (14.0, 6.0, 16.0, 3.3),
            Craft::Launch => (10.5, 4.1, 14.0, 1.9),
            Craft::Freighter => (98.0, 41.0, 16.0, 16.0),
            Craft::Tug => (86.0, 41.0, 21.0, 6.6),
        };
        let pivot = self.tow.map_or(self.pos, |t| self.pos + (t.pos - self.pos) * 0.46);
        let h = self.look
            + if bridge {
                self.heading
            } else if let Some(t) = self.tow {
                (self.pos - t.pos).heading() + 0.78
            } else {
                self.heading + if self.kind == Craft::Freighter { 0.42 } else { 0.0 }
            };
        let eye = if bridge {
            self.pos + V3::UP * (deck + self.heave) + self.forward() * if self.kind == Craft::Freighter { -13.0 } else { 0.0 }
        } else {
            pivot - V3::from_heading(h, 0.0) * back + V3::UP * up
        };
        let att = Quat::from_heading_pitch_bank(h, if bridge { deg(-7.0) } else { deg(-angle) }, self.roll * 0.08);
        Camera { eye, att, fov_y: deg(58.0), near: 0.15 }
    }

    pub(super) fn bodies(&self, out: &mut Vec<Body>) {
        let (shape, tint) = match self.kind {
            Craft::Scout => (Shape::ScoutSub, [1., 0.49, 0.018]),
            Craft::Nuclear => (Shape::DeepSub, [0.065, 0.13, 0.19]),
            Craft::Seiner => (Shape::Seiner, [0.012, 0.31, 0.29]),
            Craft::Launch => (Shape::Launch, [0.96, 0.15, 0.012]),
            Craft::Freighter => (Shape::Freighter, [0.035, 0.09, 0.18]),
            Craft::Tug => (Shape::HarbourTug, [0.57, 0.064, 0.018]),
        };
        let body = Body {
            shape,
            at: self.pos + V3::UP * (self.heave - self.depth()),
            turn: self.att(),
            scale: 1.0,
            tint,
            pose: [0.0; 4],
            vel: self.vel,
        };
        out.push(body);
        self.serpent(out, body);
        if let Some(d) = &self.dive {
            d.bodies(out, body, self.time);
            return;
        }
        for i in self.gate..3 {
            for hand in [-1.0, 1.0] {
                let at = self.channel(i) + V3::UP.cross(V3::from_heading(deg(108.0), 0.0)) * (hand * 34.0);
                out.push(Body {
                    shape: Shape::Buoy,
                    at,
                    turn: Quat::from_heading_pitch_bank(0.0, 0.0, 0.0),
                    tint: if hand < 0.0 { [0.95, 0.04, 0.012] } else { [0.03, 0.75, 0.26] },
                    vel: V3::ZERO,
                    ..body
                });
            }
        }
        if let Some(t) = self.tow {
            out.push(Body {
                shape: Shape::Barge,
                at: t.pos,
                turn: Quat::from_heading_pitch_bank(t.heading, 0.0, 0.0),
                tint: [0.10, 0.14, 0.17],
                vel: t.vel,
                ..body
            });
            let a = body.at + self.att().rotate(v3(0.0, 2.4, -6.2));
            let b = t.pos + V3::from_heading(t.heading, 0.0) * 20.0 + V3::UP * 1.85;
            let sag = (0.35 + (30.0 - (b - a).length()).max(0.0) * 0.32).min(1.7);
            let mut prev = a;
            for i in 1..=8 {
                let u = i as f64 / 8.0;
                let next = a + (b - a) * u - V3::UP * (4.0 * sag * u * (1.0 - u));
                let d = next - prev;
                out.push(Body {
                    shape: Shape::Hawser,
                    at: prev,
                    turn: Quat::from_heading_pitch_bank(d.heading(), atan2(d.y, d.flat().length()), 0.0),
                    scale: d.length() as f32,
                    tint: [0.98, 0.61, 0.11],
                    ..body
                });
                prev = next;
            }
        }
    }
}

impl Wheels {
    pub fn channel_progress(&self) -> Option<usize> {
        Some(self.world.as_ref()?.vessel.as_ref()?.gate)
    }
    pub fn craft(&self) -> Option<Craft> {
        self.world.as_ref()?.vessel.as_ref().map(|v| v.kind)
    }
    pub fn tow_position(&self) -> Option<V3> {
        Some(self.world.as_ref()?.vessel.as_ref()?.tow?.pos)
    }

    pub(super) fn embark(&mut self, kind: Craft, land: &dyn Land) -> Option<()> {
        let mut boat = Vessel::launch(kind, land)?;
        boat.survey(land);
        let lead = JetFrame { pos: boat.pos, att: boat.att(), ..Default::default() };
        let w = self.world.as_mut()?;
        w.vessel = Some(boat);
        self.car.vel = V3::ZERO;
        self.car.spin = V3::ZERO;
        w.cut = true;
        self.hands = Default::default();
        self.inside = false;
        self.explore.map_view = explore::MapView::Mini;
        self.explore.sprint = None;
        self.explore.rival = None;
        self.explore.finish = [None; 2];
        self.explore.navigation = None;
        self.explore.second_route = None;
        self.explore.pass_arrivals = None;
        self.explore.notice = None;
        if let Some(pilot) = &mut w.air[1] {
            **pilot = wingman::Wingman::launch(&lead, land);
        }
        Some(())
    }

    pub(super) fn sailing(&mut self, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) -> bool {
        let Some(world) = &mut self.world else { return false };
        let Some(boat) = &mut world.vessel else { return false };
        self.time += DT;
        boat.step(&mut self.hands, self.time, land, self.sky.squall_factor());
        self.sky.step(DT);
        self.radio.step(DT);
        if let Some(c) = &mut world.companion {
            let solids: Vec<_> = self
                .parked
                .iter()
                .chain(others)
                .copied()
                .chain(world.fleet.iter().map(Parked::solid))
                .chain([car_solid(&self.car)])
                .collect();
            c.drive(land, country, &solids, &world.taken, (self.time,&self.trail,&self.snow_job,&self.jumps,&self.fire_duty,self.derby.as_deref()), self.sky);
        }
        true
    }

    pub(super) fn afloat(&self) -> Option<JetFrame> {
        let v = self.world.as_ref()?.vessel.as_ref()?;
        Some(JetFrame {
            kind: JetKind::Car,
            side: Side::Player,
            pos: v.pos + V3::UP * (v.heave - v.depth()),
            vel: v.vel,
            att: v.att(),
            tas: v.vel.length(),
            on_ground: true,
            ..Default::default()
        })
    }

    pub fn cutaway(&self) -> bool {
        self.craft().is_some_and(Craft::sub)
    }
    pub fn current_at_boat(&self) -> Option<V3> {
        Some(current(self.world.as_ref()?.vessel.as_ref()?.pos, self.time))
    }

    pub fn serpent_wake(&self) -> Option<Wake> {
        self.world.as_ref()?.vessel.as_ref()?.crest()
    }
    pub fn barge_wake(&self) -> Option<Wake> {
        let t = self.world.as_ref()?.vessel.as_ref()?.tow?;
        let relative = t.vel - current(t.pos, self.time);
        let speed = relative.length();
        if speed < 0.3 {
            return None;
        }
        Some(Wake {
            at: t.pos - V3::from_heading(t.heading, 0.0) * 20.5 + V3::UP * 0.12,
            heading: relative.heading() as f32,
            long: (speed * 5.0 + 16.0) as f32,
            strength: (speed * 0.19).min(0.78) as f32,
        })
    }

    pub fn wake(&self) -> Option<Wake> {
        let v = self.world.as_ref()?.vessel.as_ref()?;
        if v.depth() > 1. {
            return None;
        }
        let relative = v.vel - current(v.pos, self.time);
        let speed = relative.length();
        if speed < 0.3 {
            return None;
        }
        Some(Wake {
            at: v.pos - v.forward() * v.kind.handling()[4] * 0.92 + V3::UP * 0.12,
            heading: relative.heading() as f32,
            long: (speed * 5.0 + 12.0) as f32,
            strength: (speed * 0.25).min(1.0) as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flood_ebb_and_slack_are_distinct_and_the_banks_lag() {
        let mid = v3(-32400.0, 0.0, -34700.0);
        let bank = mid + V3::from_heading(deg(198.0), 0.0) * 3400.0;
        let flood = current(mid, 75.0);
        let ebb = current(mid, 375.0);
        let slack = current(mid, 225.0);
        assert!(flood.x > 2.0 && ebb.x < -1.5);
        assert!(slack.length() < 0.05);
        assert!(current(bank, 225.0).length() > 0.2);
        assert!(current(bank, 75.0).length() < flood.length() * 0.6);
        assert!((current(mid, 675.0) - flood).length() < 1e-6);
        assert!((current(mid, 75.0) - current(mid + V3::from_heading(deg(108.), 0.) * 60.0, 75.0)).length() > 0.06);
    }
}
