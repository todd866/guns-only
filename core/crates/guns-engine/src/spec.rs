//! Engine geometry, firing order, and exhaust plumbing specifications.
//!
//! No real makes or brands are named in code. Physical dimensions for the 5.3-litre cross-plane truck V8 class
//! are documented with public sources and certainty labels in `docs/game/facts.md`.

/// Maximum cylinders supported in a fixed-size, zero-allocation engine instance.
pub const MAX_CYL: usize = 8;

/// Degrees in one four-stroke engine cycle (two crankshaft revolutions).
pub const CYCLE_DEG: f32 = 720.0;

/// Integer degrees in one four-stroke cycle, matching `core/lean/EngineSound.lean`.
pub const CYCLE_DEG_U32: u32 = 720;

/// Geometry and timing of one cylinder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylSpec {
    /// 1-based cylinder number (`1..=cyl_count`).
    pub number: u8,
    /// Exhaust bank (`0` left, `1` right).
    pub bank: u8,
    /// Combustion top-dead-centre crank angle in degrees `[0, 720)`.
    pub fire_deg: u32,
    /// Primary exhaust header length from exhaust port to collector, metres.
    pub header_len_m: f32,
    /// Subtle per-cylinder combustion/volumetric trim around `1.0`.
    pub burn_trim: f32,
}

/// Geometry and passive damping of one acoustic pipe segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeSpec {
    /// Pipe length, metres.
    pub len_m: f32,
    /// Inner pipe diameter, metres.
    pub dia_m: f32,
    /// Passive wall low-pass cutoff, Hz (thermal/viscous boundary loss).
    pub wall_cutoff_hz: f32,
    /// Broadband round-trip / transit attenuation in `(0, 1]` (must never exceed `1.0`).
    pub broadband_gain: f32,
}

/// Complete physical specification of a four-stroke piston engine and its exhaust/intake tract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineSpec {
    pub name: &'static str,
    pub cyl_count: usize,
    pub cylinders: [CylSpec; MAX_CYL],
    /// Cylinder bore, metres.
    pub bore_m: f32,
    /// Piston stroke, metres.
    pub stroke_m: f32,
    /// Connecting rod centre-to-centre length, metres.
    pub conrod_m: f32,
    /// Geometric compression ratio (e.g. `9.5`).
    pub compression_ratio: f32,
    /// Nominal warm idle speed, rpm.
    pub idle_rpm: f32,
    /// Redline speed, rpm.
    pub redline_rpm: f32,
    /// Effective peak intake valve curtain area (`A * C_d`), m^2.
    pub intake_valve_area_m2: f32,
    /// Effective peak exhaust valve curtain area (`A * C_d`), m^2.
    pub exhaust_valve_area_m2: f32,
    /// Valve events in local cylinder crank degrees (`0` = firing TDC, `180` = BDC, `360` = overlap TDC, `540` = intake BDC).
    pub evo_deg: f32,
    pub evc_deg: f32,
    pub ivo_deg: f32,
    pub ivc_deg: f32,
    /// Primary header inner diameter and passive damping.
    pub header_dia_m: f32,
    pub header_cutoff_hz: f32,
    pub header_gain: f32,
    /// Left and right bank downpipes feeding the Y-pipe collector.
    pub downpipes: [PipeSpec; 2],
    /// Single midpipe from the Y-pipe to the muffler expansion chamber.
    pub midpipe: PipeSpec,
    /// Chambered truck muffler expansion section.
    pub muffler: PipeSpec,
    /// Tailpipe from muffler to open air.
    pub tailpipe: PipeSpec,
    /// Tailpipe open-end pressure reflection coefficient in `[-1, 1]` (negative for open end).
    pub tail_reflect: f32,
}

impl EngineSpec {
    /// 5.3-litre 90-degree cross-plane pushrod V8 (firing order `1-8-7-2-6-5-4-3`) for the pickup truck.
    ///
    /// Bank 0 (left, odd cylinders `1, 3, 5, 7`) fires at `0, 180, 450, 630` degrees (gaps `180, 270, 180, 90`).
    /// Bank 1 (right, even cylinders `2, 4, 6, 8`) fires at `90, 270, 360, 540` degrees (gaps `180, 90, 180, 270`).
    /// Asymmetric bank downpipes (`1.05 m` left vs `1.38 m` right, crossing under the sump to the Y-pipe) turn that
    /// uneven bank cadence into the classic cross-plane V8 burble purely by wave propagation.
    pub const fn pickup_v8() -> EngineSpec {
        EngineSpec {
            name: "5.3L Cross-Plane V8",
            cyl_count: 8,
            cylinders: [
                // Firing order: 1 (0), 8 (90), 7 (180), 2 (270), 6 (360), 5 (450), 4 (540), 3 (630).
                // Stored in cylinder-number order 1..=8 (odd = left bank 0, even = right bank 1).
                CylSpec { number: 1, bank: 0, fire_deg: 0, header_len_m: 0.44, burn_trim: 1.00 },
                CylSpec { number: 2, bank: 1, fire_deg: 270, header_len_m: 0.46, burn_trim: 0.96 },
                CylSpec { number: 3, bank: 0, fire_deg: 630, header_len_m: 0.49, burn_trim: 1.04 },
                CylSpec { number: 4, bank: 1, fire_deg: 540, header_len_m: 0.51, burn_trim: 0.94 },
                CylSpec { number: 5, bank: 0, fire_deg: 450, header_len_m: 0.53, burn_trim: 1.03 },
                CylSpec { number: 6, bank: 1, fire_deg: 360, header_len_m: 0.55, burn_trim: 0.98 },
                CylSpec { number: 7, bank: 0, fire_deg: 180, header_len_m: 0.47, burn_trim: 1.06 },
                CylSpec { number: 8, bank: 1, fire_deg: 90, header_len_m: 0.43, burn_trim: 0.95 },
            ],
            // Standard 5.3 L small-block V8 dimensions: 96.01 mm bore x 92.00 mm stroke = 5,328 cc (see docs/game/facts.md).
            bore_m: 0.096_01,
            stroke_m: 0.092_00,
            conrod_m: 0.154_9,
            compression_ratio: 9.5,
            idle_rpm: 690.0,
            redline_rpm: 5_600.0,
            // Effective peak valve curtain areas (48 mm intake / 40 mm exhaust, ~12 mm lift).
            intake_valve_area_m2: 1.25e-3,
            exhaust_valve_area_m2: 1.35e-3,
            // Mild truck camshaft timing (subtle overlap around 360 deg TDC for warm V8 lope).
            evo_deg: 132.0,
            evc_deg: 374.0,
            ivo_deg: 348.0,
            ivc_deg: 582.0,
            // Exhaust tract: 44 mm primaries -> 57 mm asymmetric downpipes -> 64 mm midpipe ->
            // 114 mm packed/chambered truck muffler -> 64 mm tailpipe (damps excess pipe ringing for crisp V8 chop).
            header_dia_m: 0.044,
            header_cutoff_hz: 5_500.0,
            header_gain: 0.965,
            downpipes: [
                PipeSpec { len_m: 1.05, dia_m: 0.057, wall_cutoff_hz: 4_000.0, broadband_gain: 0.955 },
                PipeSpec { len_m: 1.24, dia_m: 0.057, wall_cutoff_hz: 3_800.0, broadband_gain: 0.955 },
            ],
            midpipe: PipeSpec { len_m: 0.85, dia_m: 0.064, wall_cutoff_hz: 3_400.0, broadband_gain: 0.955 },
            muffler: PipeSpec { len_m: 0.52, dia_m: 0.114, wall_cutoff_hz: 2_200.0, broadband_gain: 0.860 },
            tailpipe: PipeSpec { len_m: 1.05, dia_m: 0.064, wall_cutoff_hz: 3_200.0, broadband_gain: 0.960 },
            tail_reflect: -0.66,
        }
    }

    /// Total swept displacement in cubic metres.
    pub fn displacement_m3(&self) -> f32 {
        let area = core::f32::consts::FRAC_PI_4 * self.bore_m * self.bore_m;
        area * self.stroke_m * self.cyl_count as f32
    }

    /// Swept displacement in cubic centimetres.
    pub fn displacement_cc(&self) -> f32 {
        self.displacement_m3() * 1.0e6
    }

    /// Active cylinder specifications.
    pub fn active_cylinders(&self) -> &[CylSpec] {
        &self.cylinders[..self.cyl_count]
    }

    /// Ordered cylinder numbers in ascending firing-angle order.
    pub fn firing_order(&self) -> [u8; MAX_CYL] {
        let mut pairs: [(u32, u8); MAX_CYL] = [(u32::MAX, 0); MAX_CYL];
        for (i, c) in self.active_cylinders().iter().enumerate() {
            pairs[i] = (c.fire_deg, c.number);
        }
        pairs[..self.cyl_count].sort_by_key(|p| p.0);
        pairs.map(|p| p.1)
    }

    /// Checks the exact firing-order invariant proven in `core/lean/EngineSound.lean`:
    /// every cylinder `1..=N` appears once, every firing angle is in `[0, 720)`, and the sorted
    /// firing angles equal `k * (720 / N)` for `k = 0..N`.
    pub fn firing_order_valid(&self) -> bool {
        let n = self.cyl_count;
        if n == 0 || n > MAX_CYL || !CYCLE_DEG_U32.is_multiple_of(n as u32) {
            return false;
        }
        let step = CYCLE_DEG_U32 / n as u32;
        let mut seen_cyl = [false; MAX_CYL];
        let mut seen_slot = [false; MAX_CYL];
        for c in self.active_cylinders() {
            if c.number == 0 || usize::from(c.number) > n {
                return false;
            }
            if c.fire_deg >= CYCLE_DEG_U32 || !c.fire_deg.is_multiple_of(step) {
                return false;
            }
            let ci = usize::from(c.number - 1);
            let si = (c.fire_deg / step) as usize;
            if seen_cyl[ci] || seen_slot[si] {
                return false;
            }
            seen_cyl[ci] = true;
            seen_slot[si] = true;
        }
        seen_cyl[..n].iter().all(|&v| v) && seen_slot[..n].iter().all(|&v| v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_v8_geometry_and_firing_order_match_spec() {
        let s = EngineSpec::pickup_v8();
        assert!(s.firing_order_valid());
        assert_eq!(s.firing_order(), [1, 8, 7, 2, 6, 5, 4, 3]);
        assert!((s.displacement_cc() - 5_328.0).abs() < 3.0, "cc = {}", s.displacement_cc());
        // Bank 0 (left) and Bank 1 (right) each fire 4 times with uneven 90/180/270/180 spacing.
        for bank in 0..=1u8 {
            let mut angles: Vec<u32> = s.active_cylinders().iter().filter(|c| c.bank == bank).map(|c| c.fire_deg).collect();
            angles.sort();
            assert_eq!(angles.len(), 4);
            let mut gaps = [0u32; 4];
            for i in 0..4 {
                gaps[i] = (angles[(i + 1) % 4] + CYCLE_DEG_U32 - angles[i]) % CYCLE_DEG_U32;
            }
            assert_eq!(gaps.iter().sum::<u32>(), CYCLE_DEG_U32);
            let mut sorted_gaps = gaps;
            sorted_gaps.sort();
            assert_eq!(sorted_gaps, [90, 180, 180, 270]);
        }
    }
}
