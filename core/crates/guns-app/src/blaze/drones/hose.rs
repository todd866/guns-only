//! The hose drone: pulls a 40 m light line behind it from the truck roof, sagging and swinging
//! smoothly, pulling back when stretched to its end, and spraying 4 litres a second from above
//! and behind straight into holes in the roof. The water's push moves the drone and its computer
//! leans against it.

use crate::blaze::Blaze;
use crate::land::Land;
use guns_core::math::{G0, atan2};
use guns_core::{DT, Quat, V3, v3};
use guns_flight::quad::{Ask, Spec};
use guns_render::guns_life::fire::{Fuel, Jet, Stream};
use guns_render::guns_life::{Body, Shape};

use super::{Bird, BirdState};

/// Total length of the light fire hose, metres.
pub const HOSE_LENGTH: f64 = 40.0;
/// Number of straight segments making up the simulated rope (21 nodes).
const NODES: usize = 21;
const SEG_LEN: f64 = HOSE_LENGTH / (NODES - 1) as f64;
/// Nozzle flow rate, litres per second.
pub const HOSE_LITRES: f64 = 4.0;
/// Nozzle hand slot in `Spray` (distinct from engine's hand 0 and 1).
const HOSE_HAND: u8 = 5;
/// Hi-vis fire-hose yellow-orange tint.
const HOSE_TINT: [f32; 3] = [0.92, 0.54, 0.04];

/// Verlet / constraint simulation of the 40 m light hose from truck roof to hose drone.
#[derive(Clone, Debug)]
pub struct Hose {
    pub nodes: [V3; NODES],
    prev: [V3; NODES],
    /// Current tension pulling back on the drone, newtons.
    pub tension: f64,
}

impl Hose {
    pub fn coiled(anchor: V3) -> Hose {
        let nodes = [anchor; NODES];
        Hose { nodes, prev: nodes, tension: 0.0 }
    }

    /// Initialize a smooth sagging catenary between `anchor` and `tip` when uncoiling or jumping.
    pub fn drape(&mut self, anchor: V3, tip: V3, land: &dyn Land) {
        let dist = (tip - anchor).length();
        let slack = (HOSE_LENGTH - dist).max(0.0);
        let sag = (slack * 0.28).min(5.5);
        for i in 0..NODES {
            let u = i as f64 / (NODES - 1) as f64;
            let mut p = anchor.lerp(tip, u) - V3::UP * (4.0 * sag * u * (1.0 - u));
            let floor = land.height(p.x, p.z) + 0.10;
            if p.y < floor {
                p.y = floor;
            }
            self.nodes[i] = p;
            self.prev[i] = p;
        }
    }

    /// Step the sagging, swinging hose one tick and return the world-frame pull force on the drone (newtons).
    pub fn step(&mut self, anchor: V3, tip: V3, air: V3, land: &dyn Land) -> V3 {
        let span = tip - anchor;
        let dist = span.length();
        // When parked right at the anchor, keep the hose coiled neatly at the manifold.
        if dist < 0.6 {
            self.nodes = [anchor; NODES];
            self.prev = self.nodes;
            self.tension = 0.0;
            return V3::ZERO;
        }
        // If the tip just uncoiled or jumped discontinuously, lay out a smooth catenary first.
        if (tip - self.nodes[NODES - 1]).length() > 3.5 {
            self.drape(anchor, tip, land);
        }

        // Integrate free interior nodes with gravity and wind drag.
        self.nodes[0] = anchor;
        self.nodes[NODES - 1] = tip;
        for i in 1..NODES - 1 {
            let cur = self.nodes[i];
            let vel = (cur - self.prev[i]) * (1.0 / DT);
            let drag = (air - vel) * 0.55;
            let acc = V3::UP * (-G0 * 0.85) + drag;
            let next = cur + (cur - self.prev[i]) * 0.990 + acc * (DT * DT);
            self.prev[i] = cur;
            self.nodes[i] = next;
        }
        self.prev[0] = anchor;
        self.prev[NODES - 1] = tip;

        // Enforce inextensible segment lengths and keep off the ground (12 relaxation passes for silky smoothness).
        for _ in 0..12 {
            self.nodes[0] = anchor;
            self.nodes[NODES - 1] = tip;
            for i in 0..NODES - 1 {
                let d = self.nodes[i + 1] - self.nodes[i];
                let len = d.length();
                if len > SEG_LEN {
                    let corr = d * ((len - SEG_LEN) / len);
                    if i == 0 {
                        self.nodes[i + 1] -= corr;
                    } else if i + 1 == NODES - 1 {
                        self.nodes[i] += corr;
                    } else {
                        self.nodes[i] += corr * 0.5;
                        self.nodes[i + 1] -= corr * 0.5;
                    }
                }
            }
            for node in &mut self.nodes[1..NODES - 1] {
                let floor = land.height(node.x, node.z) + 0.08;
                if node.y < floor {
                    node.y = floor;
                }
            }
        }

        // Lifted vertical hose weight (~0.14 kg/m of light charged line) + elastic pull-back near 40 m end.
        let lifted = (tip.y - anchor.y).clamp(0.0, HOSE_LENGTH);
        let weight_pull = V3::UP * -(lifted * 0.14 * G0);
        let over = (dist - (HOSE_LENGTH - 1.2)).max(0.0);
        let taut_pull = if over > 0.0 {
            let dir = (anchor - tip) * (1.0 / dist.max(1e-6));
            // Smoothly ramps up as it hits the 40 m end so it genuinely pulls back without exploding.
            let pull_n = (over * 65.0 + over * over * 95.0).min(240.0);
            self.tension = pull_n;
            dir * pull_n
        } else {
            self.tension = 0.0;
            V3::ZERO
        };
        weight_pull + taut_pull
    }

    /// Emit smooth connected cylindrical segments along the sagging, swinging hose.
    pub fn push_bodies(&self, out: &mut Vec<Body>) {
        if (self.nodes[NODES - 1] - self.nodes[0]).length() < 0.6 {
            return;
        }
        // Two gentle Laplacian passes remove any sharp bend where a node touches uneven snow.
        let mut smooth = self.nodes;
        for _ in 0..2 {
            let prev = smooth;
            for i in 1..NODES - 1 {
                smooth[i] = prev[i] * 0.5 + (prev[i - 1] + prev[i + 1]) * 0.25;
            }
        }
        // Catmull-Rom midpoint subdivision (40 smooth sub-segments) so the curve looks continuous with no corners.
        let mut pts = Vec::with_capacity(NODES * 2);
        for i in 0..NODES - 1 {
            let p0 = smooth[i.saturating_sub(1)];
            let p1 = smooth[i];
            let p2 = smooth[i + 1];
            let p3 = smooth[(i + 2).min(NODES - 1)];
            pts.push(p1);
            let mid = (p1 + p2) * 0.5625 - (p0 + p3) * 0.0625;
            pts.push(mid);
        }
        pts.push(smooth[NODES - 1]);

        for pair in pts.windows(2) {
            let d = pair[1] - pair[0];
            let len = d.length();
            if len < 0.03 {
                continue;
            }
            let pitch = atan2(d.y, d.flat().length());
            let turn = Quat::from_heading_pitch_bank(d.heading(), pitch, 0.0);
            out.push(Body {
                shape: Shape::FireDroneHose,
                at: pair[0],
                turn,
                scale: len as f32,
                tint: HOSE_TINT,
                pose: [0.0; 4],
                vel: V3::ZERO,
            });
        }
    }
}

/// The hose drone together with its 40 m tether and 4 L/s downward-angled roof nozzle.
#[derive(Clone, Debug)]
pub struct HoseBird {
    pub bird: Bird,
    pub hose: Hose,
    pub spraying: bool,
    /// Last water jet recoil force applied to the drone, newtons (for tests & telemetry).
    pub last_jet_push: V3,
    /// Current target cell being hosed from above.
    pub aim_point: Option<V3>,
}

impl HoseBird {
    pub fn on_roof(roof: V3, heading: f64, slot: V3) -> HoseBird {
        let bird = Bird::on_roof(roof, heading, slot);
        let hose = Hose::coiled(bird.quad.pos);
        HoseBird { bird, hose, spraying: false, last_jet_push: V3::ZERO, aim_point: None }
    }

    /// Pick the best spot under/ahead of the hose drone to aim into: burnt-through roof holes first,
    /// then burning roof patches, then the hottest burning cell within reach.
    fn pick_target(&self, blaze: &Blaze) -> Option<V3> {
        let from = self.bird.quad.pos;
        let fwd = V3::from_heading(self.bird.quad.heading(), 0.0);
        blaze
            .fire
            .cells()
            .iter()
            .filter(|c| (c.flame > 0.02 || c.coals > 0.25) && (c.at - from).length() < 28.0)
            .max_by(|a, b| {
                let score = |c: &guns_render::guns_life::fire::Cell| {
                    let hole_bonus = if c.fuel == Fuel::Roof && c.left <= 0.15 { 1.4 } else if c.fuel == Fuel::Roof { 0.7 } else { 0.0 };
                    let ahead = ((c.at - from).flat().unit_or(fwd).dot(fwd) + 1.0) * 0.35;
                    let dist_pen = (c.at - from).length() * 0.03;
                    c.flame * 2.0 + c.coals * 0.9 + hole_bonus + ahead - dist_pen
                };
                score(a).total_cmp(&score(b))
            })
            .map(|c| c.at)
    }

    pub fn step(&mut self, ask: Ask, roof: V3, roof_heading: f64, blaze: &mut Blaze, land: &dyn Land, time: f64) {
        let anchor = self.bird.home(roof, roof_heading);
        let nozzle = self.bird.quad.pos + self.bird.quad.att.rotate(v3(0.0, -0.14, 0.12));

        // Spray 4 L/s from above and behind straight into roof holes; recoil pushes the drone.
        let mut jet_push = V3::ZERO;
        if self.spraying && self.bird.state == BirdState::Airborne {
            let target = self.pick_target(blaze);
            self.aim_point = target;
            let aim = target
                .and_then(|to| Jet::aim(nozzle, to, self.bird.quad.vel, blaze.fire.air.wind, Stream::Hose))
                .unwrap_or_else(|| {
                    let fwd = V3::from_heading(self.bird.quad.heading(), 0.0);
                    (fwd * 0.65 - V3::UP * 0.76).unit()
                });
            // 4 litres a second: realistic light drone nozzle stream.
            let mut jet = Jet::from_nozzle(nozzle, aim, self.bird.quad.vel, Stream::Hose);
            jet.litres = HOSE_LITRES;
            blaze.spray.pour(&jet, HOSE_HAND);
            // Physical reaction force from the 4 L/s jet: moves the drone and makes its computer lean into it.
            jet_push = jet.push(self.bird.quad.vel);
        } else {
            self.aim_point = None;
        }
        self.last_jet_push = jet_push;

        // Hose tether physics: sags, swings, and pulls back at 40 m.
        let hose_air = blaze.fire.air.wind + blaze.fire.updraught(self.bird.quad.pos) * 0.35;
        let hose_pull = if self.bird.state == BirdState::Parked {
            self.hose.step(anchor, anchor, V3::ZERO, land)
        } else {
            self.hose.step(anchor, nozzle, hose_air, land)
        };

        self.bird.step_physics(
            &Spec::FIRE,
            ask,
            roof,
            roof_heading,
            blaze,
            land,
            hose_pull + jet_push,
            time,
            3.7,
        );

        // Hard leash guard just beyond 40 m so extreme updraughts never snap the line.
        if self.bird.state != BirdState::Parked {
            let span = self.bird.quad.pos - anchor;
            let dist = span.length();
            if dist > HOSE_LENGTH + 0.6 {
                let dir = span * (1.0 / dist);
                self.bird.quad.pos = anchor + dir * (HOSE_LENGTH + 0.6);
                let out = self.bird.quad.vel.dot(dir);
                if out > 0.0 {
                    self.bird.quad.vel -= dir * out;
                }
            }
        }
    }

    pub fn push_hose_bodies(&self, out: &mut Vec<Body>, _blend: f64) {
        if self.bird.state != BirdState::Parked {
            self.hose.push_bodies(out);
        }
    }
}
