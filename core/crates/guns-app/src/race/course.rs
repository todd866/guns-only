//! An air race course as plain data: start, twin level gates, single turn pylons and finish, laid out over flat
//! Alaskan water with hills close beside it. Every number is in SI metres and degrees; [`Course::check`] verifies
//! that the terrain under every gate is flat water and that every gate-to-gate leg can be flown by the racing
//! aircraft at speed without exceeding its turn limit.

use crate::land::Land;
use guns_core::math::{G0, cos, sin, wrap_pi};
use guns_core::units::deg;
use guns_core::{V3, v3};

/// Height of every inflatable pylon above the water, metres (published pylon-racing standard: 25 m).
pub const PYLON_HEIGHT: f64 = 25.0;
/// Lower bound of the valid gate passing height window, metres (published pylon-racing standard: 15-25 m).
pub const GATE_MIN_HEIGHT: f64 = 15.0;
/// Upper bound of the valid gate passing height window, metres (top of the 25 m pylon).
pub const GATE_MAX_HEIGHT: f64 = PYLON_HEIGHT;
/// Width between the centres of the two pylons in a twin gate, metres (~16 m clear at gate height for a 7.42 m span).
pub const GATE_WIDTH: f64 = 18.0;
/// Tapered radius of one pylon from base (at the pontoon) to tip, metres.
pub const PYLON_BASE_R: f64 = 1.85;
pub const PYLON_TOP_R: f64 = 0.65;
/// Target lateral clearance outside a single turn pylon for aim points and guides, metres.
pub const TURN_OFFSET: f64 = 34.0;
/// Maximum lateral distance from a single turn pylon that still counts as rounding it cleanly, metres.
pub const TURN_REACH: f64 = 260.0;
/// Target racing height above the water, metres (middle of the 15-25 m gate height window).
pub const RACE_HEIGHT: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateKind {
    /// Two pylons: crossing between them starts the lap clock.
    Start,
    /// Two pylons: must be flown between them, below the top, with wings level within the bank limit.
    Level,
    /// Single pylon: fly around its outside shoulder turning left (pylon stays on the aircraft's left).
    TurnLeft,
    /// Single pylon: fly around its outside shoulder turning right (pylon stays on the aircraft's right).
    TurnRight,
    /// Two pylons: crossing between them stops the lap clock.
    Finish,
}

impl GateKind {
    pub fn is_twin(self) -> bool {
        matches!(self, GateKind::Start | GateKind::Level | GateKind::Finish)
    }
    pub fn is_turn(self) -> bool {
        matches!(self, GateKind::TurnLeft | GateKind::TurnRight)
    }
}

/// One gate along a course.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub name: &'static str,
    pub kind: GateKind,
    /// Middle of a twin gate, or the pylon itself for a single turn pylon: east and north, metres.
    pub at: [f64; 2],
    /// Intended direction of flight through the gate (or past the apex of a turn pylon), degrees clockwise from north.
    pub heading_deg: f64,
    /// Centre-to-centre distance between twin pylons, metres (0 for a single turn pylon).
    pub width: f64,
}

/// One physical pylon standing on the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PylonSpec {
    pub index: usize,
    pub gate: usize,
    /// -1 left, 0 single turn pylon, +1 right (looking along the gate's heading).
    pub side: i8,
    pub kind: GateKind,
    pub at: [f64; 2],
    pub heading: f64,
}

impl Gate {
    pub fn heading(&self) -> f64 {
        deg(self.heading_deg)
    }

    /// Unit horizontal vector pointing along the intended direction through the gate.
    pub fn forward(&self) -> V3 {
        let h = self.heading();
        v3(sin(h), 0.0, cos(h))
    }

    /// Unit horizontal vector pointing to the right of the gate's heading.
    pub fn right(&self) -> V3 {
        let h = self.heading();
        v3(cos(h), 0.0, -sin(h))
    }

    /// Position in gate-local horizontal metres: `[along, right]`.
    pub fn local(&self, pos: V3) -> [f64; 2] {
        let dx = pos.x - self.at[0];
        let dz = pos.z - self.at[1];
        let (s, c) = (sin(self.heading()), cos(self.heading()));
        [dx * s + dz * c, dx * c - dz * s]
    }

    /// The world-space target point for the pilot (and for HUD arrows): middle of a twin gate, or outside shoulder of a turn pylon.
    pub fn aim(&self, water_y: f64) -> V3 {
        let offset = match self.kind {
            GateKind::TurnLeft => TURN_OFFSET,
            GateKind::TurnRight => -TURN_OFFSET,
            _ => 0.0,
        };
        let r = self.right();
        v3(self.at[0] + r.x * offset, water_y + RACE_HEIGHT, self.at[1] + r.z * offset)
    }

    /// World-space `[east, north]` positions of the 1 or 2 pylons belonging to this gate.
    pub fn pylon_positions(&self) -> Vec<(i8, [f64; 2])> {
        if self.kind.is_twin() {
            let r = self.right();
            let half = 0.5 * self.width;
            vec![
                (-1, [self.at[0] - r.x * half, self.at[1] - r.z * half]),
                (1, [self.at[0] + r.x * half, self.at[1] + r.z * half]),
            ]
        } else {
            vec![(0, self.at)]
        }
    }

    /// Tapered radius of a pylon at height `above` metres above the water.
    pub fn pylon_radius(above: f64) -> f64 {
        let t = (above / PYLON_HEIGHT).clamp(0.0, 1.0);
        PYLON_BASE_R + (PYLON_TOP_R - PYLON_BASE_R) * t
    }
}

/// A complete air race course.
#[derive(Clone, Copy, Debug)]
pub struct Course {
    pub name: &'static str,
    /// Distance behind the start gate where the aircraft spawns, already at racing speed, metres.
    pub lead_in: f64,
    /// Spawn height above the water, metres.
    pub start_height: f64,
    /// Nominal racing speed for course flyability checks, m/s.
    pub speed: f64,
    /// Conservative sustained normal G used to check every turn, G.
    pub check_g: f64,
    pub gates: &'static [Gate],
}

/// Twelve gates laid out over the open water of Knik Arm north of Elmendorf, hugging the eastern shoreline bluffs
/// with the Chugach foothills close beside the course.
pub static KNIK_ARM: Course = Course {
    name: "KNIK ARM",
    lead_in: 420.0,
    start_height: 20.0,
    speed: 92.0,
    check_g: 6.0,
    gates: &[
        Gate { name: "START", kind: GateKind::Start, at: [-31_850.0, 4_100.0], heading_deg: 10.0, width: GATE_WIDTH },
        Gate { name: "GATE 1", kind: GateKind::Level, at: [-31_730.0, 4_530.0], heading_deg: 16.0, width: GATE_WIDTH },
        Gate { name: "GATE 2", kind: GateKind::Level, at: [-31_590.0, 4_960.0], heading_deg: -4.0, width: GATE_WIDTH },
        Gate { name: "GATE 3", kind: GateKind::Level, at: [-31_720.0, 5_400.0], heading_deg: 12.0, width: GATE_WIDTH },
        Gate { name: "GATE 4", kind: GateKind::Level, at: [-31_620.0, 5_830.0], heading_deg: -12.0, width: GATE_WIDTH },
        Gate { name: "NORTH TURN", kind: GateKind::TurnLeft, at: [-32_020.0, 6_220.0], heading_deg: 270.0, width: 0.0 },
        Gate { name: "GATE 6", kind: GateKind::Level, at: [-32_460.0, 5_860.0], heading_deg: 198.0, width: GATE_WIDTH },
        Gate { name: "GATE 7", kind: GateKind::Level, at: [-32_660.0, 5_420.0], heading_deg: 168.0, width: GATE_WIDTH },
        Gate { name: "GATE 8", kind: GateKind::Level, at: [-32_520.0, 4_960.0], heading_deg: 202.0, width: GATE_WIDTH },
        Gate { name: "SOUTH TURN", kind: GateKind::TurnRight, at: [-32_940.0, 4_500.0], heading_deg: 280.0, width: 0.0 },
        Gate { name: "GATE 10", kind: GateKind::Level, at: [-33_340.0, 4_960.0], heading_deg: 16.0, width: GATE_WIDTH },
        Gate { name: "FINISH", kind: GateKind::Finish, at: [-33_180.0, 5_440.0], heading_deg: 20.0, width: GATE_WIDTH },
    ],
};

impl Course {
    /// All individual pylons on the course, in deterministic gate order.
    pub fn pylons(&self) -> Vec<PylonSpec> {
        let mut out = Vec::new();
        for (g, gate) in self.gates.iter().enumerate() {
            for (side, at) in gate.pylon_positions() {
                out.push(PylonSpec { index: out.len(), gate: g, side, kind: gate.kind, at, heading: gate.heading() });
            }
        }
        out
    }

    /// Spawn position and heading for a racer starting `lead_in` behind the start gate.
    pub fn start_pose(&self, land: &dyn Land) -> (V3, f64) {
        let first = &self.gates[0];
        let fwd = first.forward();
        let x = first.at[0] - fwd.x * self.lead_in;
        let z = first.at[1] - fwd.z * self.lead_in;
        let y = land.height(x, z) + self.start_height;
        (v3(x, y, z), first.heading())
    }

    /// Straight-line aim-to-aim track length from start to finish, metres.
    pub fn length(&self) -> f64 {
        self.gates.windows(2).map(|w| (w[1].aim(0.0) - w[0].aim(0.0)).flat().length()).sum()
    }

    /// Minimum level-turn radius at `speed` and sustained load factor `max_g`, metres.
    pub fn turn_radius(speed: f64, max_g: f64) -> f64 {
        let lateral = G0 * (max_g * max_g - 1.0).max(0.25).sqrt();
        speed * speed / lateral
    }

    /// Estimated clean lap time at `speed`, accounting for curved turn path length, seconds.
    pub fn estimated_lap(&self, speed: f64, max_g: f64) -> f64 {
        let radius = Course::turn_radius(speed, max_g);
        let mut total = 0.0;
        for w in self.gates.windows(2) {
            let a = w[0].aim(0.0);
            let b = w[1].aim(0.0);
            let chord = (b - a).flat().length();
            let turn = wrap_pi(w[1].heading() - w[0].heading()).abs();
            // Extra arc length when curving through heading change `turn`.
            let extra = if turn > 0.35 { radius * (turn - 2.0 * sin(0.5 * turn)).max(0.0) } else { 0.0 };
            total += chord + extra;
        }
        total / speed.max(1.0)
    }

    /// Check that the course is valid, over flat water, and every gate-to-gate leg can be flown by an aircraft
    /// at `speed` with load limit `max_g` (and roll-out room before every level gate). Returns estimated lap seconds.
    pub fn check(&self, speed: f64, max_g: f64, land: &dyn Land) -> Result<f64, String> {
        let n = self.gates.len();
        if !(10..=14).contains(&n) {
            return Err(format!("{} has {n} gates; expected 10 to 14", self.name));
        }
        if self.gates[0].kind != GateKind::Start {
            return Err(format!("{} does not begin with a Start gate", self.name));
        }
        if self.gates[n - 1].kind != GateKind::Finish {
            return Err(format!("{} does not end with a Finish gate", self.name));
        }
        if !self.gates.iter().any(|g| g.kind == GateKind::Level) {
            return Err(format!("{} has no twin level gates", self.name));
        }
        if !self.gates.iter().any(|g| g.kind.is_turn()) {
            return Err(format!("{} has no single turn pylons", self.name));
        }

        // Check flat water under every gate, pylon, lead-in and 120 m turning margin.
        let (spawn, _) = self.start_pose(land);
        let base_h = land.height(self.gates[0].at[0], self.gates[0].at[1]);
        if (land.height(spawn.x, spawn.z) - base_h).abs() > 1.0 {
            return Err(format!("start lead-in is not flat ({:.1} m vs {:.1} m)", land.height(spawn.x, spawn.z), base_h));
        }
        for gate in self.gates {
            for de in [-120.0, 0.0, 120.0] {
                for dn in [-120.0, 0.0, 120.0] {
                    let h = land.height(gate.at[0] + de, gate.at[1] + dn);
                    if (h - base_h).abs() > 1.0 {
                        return Err(format!("{} is not over flat water at offset ({de},{dn}): {h:.1} m", gate.name));
                    }
                }
            }
            if gate.kind.is_twin() && gate.width < 14.0 {
                return Err(format!("{} is too narrow ({:.1} m)", gate.name, gate.width));
            }
        }

        // Check kinematic flyability of every leg at `speed` and `max_g`.
        // Minimum required distance for an S-turn or sweep between gate `i` (heading h0) and gate `i+1` (heading h1):
        // an aircraft turning at `radius` needs at least the arc needed to align headings plus straight roll-out room
        // (~1.0 s = `speed` metres) before a twin level gate.
        let radius = Course::turn_radius(speed, max_g);
        for (i, w) in self.gates.windows(2).enumerate() {
            let (a, b) = (&w[0], &w[1]);
            let delta = (b.aim(0.0) - a.aim(0.0)).flat();
            let dist = delta.length();
            let leg_hdg = delta.heading();
            let off_out = wrap_pi(leg_hdg - a.heading()).abs();
            let off_in = wrap_pi(b.heading() - leg_hdg).abs();
            let total_turn = off_out + off_in;
            // Chord distance needed to execute two tangent arcs of `off_out` and `off_in` at `radius`,
            // plus 60 m of wings-level settle before a twin gate.
            let settle = if b.kind.is_twin() { 60.0 } else { 0.0 };
            let min_chord = radius * (sin(off_out.min(1.5)) + sin(off_in.min(1.5))) + settle;
            if dist < min_chord {
                return Err(format!(
                    "leg {i} ({} -> {}) too tight at {speed:.0} m/s ({max_g:.1} G, R={radius:.0} m): dist {dist:.0} m < {min_chord:.0} m",
                    a.name, b.name
                ));
            }
            if total_turn > deg(210.0) {
                return Err(format!("leg {i} ({} -> {}) asks for {:.0} deg turn", a.name, b.name, total_turn.to_degrees()));
            }
            // Ensure the next gate is generally ahead of the previous gate's exit plane (not behind it unless rounding a turn pylon).
            let [along, _] = a.local(b.aim(0.0));
            if a.kind.is_twin() && along < 120.0 {
                return Err(format!("leg {i} ({} -> {}) is behind {} ({along:.0} m)", a.name, b.name, a.name));
            }
        }

        let lap = self.estimated_lap(speed, max_g);
        if !(60.0..=90.0).contains(&lap) {
            return Err(format!("{} estimated lap {lap:.1} s is outside 60..90 s", self.name));
        }
        Ok(lap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use guns_render::guns_world::{Ground, Pack};
    use std::sync::Arc;

    #[test]
    fn knik_arm_course_is_valid_and_flyable_on_plain() {
        let lap = KNIK_ARM.check(KNIK_ARM.speed, KNIK_ARM.check_g, &Plain).expect("course check passes");
        assert!((60.0..=90.0).contains(&lap), "lap {lap:.1} s");
        assert_eq!(KNIK_ARM.gates.len(), 12);
        // 10 twin gates (20 pylons) + 2 single turn pylons = 22 pylons.
        assert_eq!(KNIK_ARM.pylons().len(), 22);
    }

    #[test]
    fn knik_arm_course_is_over_flat_alaskan_water_with_hills_near() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        let ground = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
        let lap = KNIK_ARM.check(KNIK_ARM.speed, KNIK_ARM.check_g, &ground).expect("course check passes on real Alaska");
        assert!((60.0..=90.0).contains(&lap), "lap {lap:.1} s");
        // Verify water under every gate is at sea level (0 m).
        for g in KNIK_ARM.gates {
            assert!(ground.height(g.at[0], g.at[1]).abs() < 0.2, "{} height", g.name);
        }
        // Verify real hills rise close beside the course to the east.
        let mut hill = 0.0f64;
        for e in (-30_500..-27_000).step_by(200) {
            for n in (4_000..6_500).step_by(200) {
                hill = hill.max(ground.height(f64::from(e), f64::from(n)));
            }
        }
        assert!(hill > 60.0, "expected Alaskan hills near the course, found {hill:.1} m");
    }
}
