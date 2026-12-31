//! Per-cylinder slider-crank kinematics, valve profiles, ideal-gas thermodynamics, and Wiebe combustion.
//!
//! Crank-angle geometry and valve curtain areas are precomputed into a 720-entry (1-degree) table at construction
//! time so the 96 kHz audio inner loop contains zero trigonometric or exponential calls.

use crate::pipe::valve_boundary;
use crate::spec::{CYCLE_DEG, EngineSpec};
use core::f32::consts::PI;

/// Atmospheric pressure, Pa.
pub const P_ATM: f32 = 101_325.0;
/// Ambient intake air temperature, K.
pub const T_ATM: f32 = 300.0;
/// Specific gas constant for air/exhaust gas, J / (kg * K).
pub const R_GAS: f32 = 287.0;
/// Average hot-gas ratio of specific heats.
pub const GAMMA: f32 = 1.33;
/// Constant-volume specific heat `R / (gamma - 1)`, J / (kg * K).
pub const CV_GAS: f32 = R_GAS / (GAMMA - 1.0);
/// Reference exhaust gas density at hot manifold conditions, kg / m^3.
pub const RHO_EXH: f32 = 0.55;
/// Reference exhaust speed of sound at hot manifold conditions, m / s.
pub const C_EXH: f32 = 500.0;
/// Reference intake air density, kg / m^3.
pub const RHO_IN: f32 = 1.18;
/// Reference intake speed of sound, m / s.
pub const C_IN: f32 = 346.0;

const TABLE_LEN: usize = 720;
const WIEBE_LEN: usize = 128;

/// Precomputed crank-angle kinematics and valve-conductance curves for one engine spec.
#[derive(Clone, Debug)]
pub struct CycleTable {
    /// Cylinder volume at integer degree `d in 0..720`, m^3.
    pub vol: [f32; TABLE_LEN],
    /// Reciprocal cylinder volume `1 / V(d)` at integer degree `d in 0..720`, 1 / m^3.
    pub inv_vol: [f32; TABLE_LEN],
    /// Effective intake valve acoustic conductance `A_iv / (rho_in * c_in)`, m^3 / (s * Pa).
    pub iv_cond: [f32; TABLE_LEN],
    /// Choked intake volume flow ceiling `A_iv * c_in * 0.65`, m^3 / s.
    pub iv_max_u: [f32; TABLE_LEN],
    /// Effective exhaust valve blowdown conductance `1.65 * A_ev / (rho_exh * c_exh)`, m^3 / (s * Pa).
    pub ev_cond: [f32; TABLE_LEN],
    /// Choked exhaust volume flow ceiling `A_ev * c_exh * 0.85`, m^3 / s.
    pub ev_max_u: [f32; TABLE_LEN],
    /// Normalized Wiebe burn fraction `x_b(u)` for `u in [0, 1]`.
    pub wiebe_cdf: [f32; WIEBE_LEN + 1],
    /// Clearance volume at TDC, m^3.
    pub clearance_vol: f32,
}

/// Interpolated crank-angle kinematics for one cylinder step.
#[derive(Clone, Copy, Debug)]
pub struct CycleSample {
    pub vol: f32,
    pub inv_vol: f32,
    pub iv_cond: f32,
    pub iv_max_u: f32,
    pub ev_cond: f32,
    pub ev_max_u: f32,
}

impl CycleTable {
    pub fn build(spec: &EngineSpec) -> CycleTable {
        let area = core::f32::consts::FRAC_PI_4 * spec.bore_m * spec.bore_m;
        let r = 0.5 * spec.stroke_m;
        let rl = r / spec.conrod_m;
        let swept = area * spec.stroke_m;
        let clearance = swept / (spec.compression_ratio - 1.0);

        let mut vol = [0.0f32; TABLE_LEN];
        let mut inv_vol = [0.0f32; TABLE_LEN];
        let mut iv_cond = [0.0f32; TABLE_LEN];
        let mut iv_max_u = [0.0f32; TABLE_LEN];
        let mut ev_cond = [0.0f32; TABLE_LEN];
        let mut ev_max_u = [0.0f32; TABLE_LEN];

        let inv_in_z = 1.0 / (RHO_IN * C_IN);
        let inv_exh_z = 1.65 / (RHO_EXH * C_EXH);

        for d in 0..TABLE_LEN {
            let deg = d as f32;
            let rad = deg * (PI / 180.0);
            let s = libm::sinf(rad);
            let c = libm::cosf(rad);
            let x = r * ((1.0 - c) + 0.5 * rl * s * s);
            let v = clearance + area * x;
            vol[d] = v;
            inv_vol[d] = 1.0 / v;
            let iv_a = spec.intake_valve_area_m2 * cam_lift(deg, spec.ivo_deg, spec.ivc_deg);
            let ev_a = spec.exhaust_valve_area_m2 * cam_lift(deg, spec.evo_deg, spec.evc_deg);
            iv_cond[d] = iv_a * inv_in_z;
            iv_max_u[d] = iv_a * C_IN * 0.65;
            ev_cond[d] = ev_a * inv_exh_z;
            ev_max_u[d] = ev_a * C_EXH * 0.85;
        }

        // Wiebe combustion law: x_b(u) = 1 - exp(-a * u^(m + 1)), with a = 5.0, m = 2.0 (classic Heywood SI values).
        let mut wiebe_cdf = [0.0f32; WIEBE_LEN + 1];
        let norm = 1.0 - libm::expf(-5.0);
        for (i, slot) in wiebe_cdf.iter_mut().enumerate() {
            let u = i as f32 / WIEBE_LEN as f32;
            *slot = (1.0 - libm::expf(-5.0 * u * u * u)) / norm;
        }
        wiebe_cdf[WIEBE_LEN] = 1.0;

        CycleTable { vol, inv_vol, iv_cond, iv_max_u, ev_cond, ev_max_u, wiebe_cdf, clearance_vol: clearance }
    }

    /// Linearly interpolated kinematics and valve conductances at any crank phase `deg` in `[0, 720)`.
    #[inline]
    pub fn sample(&self, phase_deg: f32) -> CycleSample {
        let p = if phase_deg >= CYCLE_DEG { phase_deg - CYCLE_DEG } else if phase_deg < 0.0 { phase_deg + CYCLE_DEG } else { phase_deg };
        let i0 = (p as usize).min(TABLE_LEN - 1);
        let i1 = if i0 + 1 == TABLE_LEN { 0 } else { i0 + 1 };
        let frac = p - i0 as f32;
        CycleSample {
            vol: self.vol[i0] + frac * (self.vol[i1] - self.vol[i0]),
            inv_vol: self.inv_vol[i0] + frac * (self.inv_vol[i1] - self.inv_vol[i0]),
            iv_cond: self.iv_cond[i0] + frac * (self.iv_cond[i1] - self.iv_cond[i0]),
            iv_max_u: self.iv_max_u[i0] + frac * (self.iv_max_u[i1] - self.iv_max_u[i0]),
            ev_cond: self.ev_cond[i0] + frac * (self.ev_cond[i1] - self.ev_cond[i0]),
            ev_max_u: self.ev_max_u[i0] + frac * (self.ev_max_u[i1] - self.ev_max_u[i0]),
        }
    }

    /// Interpolated Wiebe cumulative burn fraction for `u in [0, 1]`.
    #[inline]
    pub fn wiebe(&self, u: f32) -> f32 {
        if u <= 0.0 {
            return 0.0;
        }
        if u >= 1.0 {
            return 1.0;
        }
        let s = u * WIEBE_LEN as f32;
        let i = (s as usize).min(WIEBE_LEN - 1);
        let frac = s - i as f32;
        self.wiebe_cdf[i] + frac * (self.wiebe_cdf[i + 1] - self.wiebe_cdf[i])
    }
}

/// Smooth cam-lobe lift profile in `[0, 1]` over `[open_deg, close_deg]`, zero outside.
fn cam_lift(deg: f32, open_deg: f32, close_deg: f32) -> f32 {
    let span = close_deg - open_deg;
    if span <= 0.0 || deg <= open_deg || deg >= close_deg {
        return 0.0;
    }
    let u = (deg - open_deg) / span;
    // Fast opening/closing cam ramp (`sin^0.55`) models quick valve unseating for a crisp blowdown front.
    libm::powf(libm::sinf(PI * u), 0.55)
}

/// Instantaneous thermodynamic state of a single cylinder.
#[derive(Clone, Copy, Debug)]
pub struct CylinderState {
    /// Total trapped gas mass, kg.
    pub mass: f32,
    /// Bulk gas temperature, K.
    pub temp: f32,
    /// Unburnt fresh air-fuel mixture mass inside the cylinder, kg.
    pub fresh_mass: f32,
    /// Previous cylinder volume, m^3 (for `P dV` piston work).
    prev_vol: f32,
    /// Previous cylinder pressure, Pa (for structural `dP/dt` block impulse during rapid burn).
    prev_pressure: f32,
    /// Scheduled heat release for the current combustion stroke, J.
    burn_q: f32,
    /// Actual spark timing for this cycle (degrees before TDC, negative e.g. `-18.0`), wrapped into `[-45, 720)`.
    burn_start_deg: f32,
    /// Burn duration in crank degrees.
    burn_dur_deg: f32,
    /// Wiebe cumulative fraction already released this cycle.
    burn_frac: f32,
    /// Previous local crank phase `[0, 720)`, for cycle-crossing detection.
    prev_phase: f32,
    /// Residual unburnt mixture pulse that can ignite in the hot header on lift-off overrun.
    pub afterburn_pulse: f32,
}

/// Result of stepping one cylinder by one sub-sample.
#[derive(Clone, Copy, Debug)]
pub struct CylStepOut {
    /// Outgoing pressure wave entering the primary exhaust header, Pa.
    pub header_fwd_in: f32,
    /// Intake volume flow pulse drawn from the intake plenum (positive into cylinder), m^3 / s.
    pub intake_flow: f32,
    /// Positive cylinder pressure rise rate `max(dP/dt, 0)`, Pa / s (drives structural block acoustics).
    pub dp_dt_pos: f32,
}

/// Conditions shared across all cylinders during one sub-step.
#[derive(Clone, Copy, Debug)]
pub struct GasEnv {
    /// Intake manifold absolute pressure, Pa.
    pub map_pa: f32,
    /// Effective spark advance (degrees before TDC, positive e.g. `14.0..30.0`).
    pub spark_adv_deg: f32,
    /// Fuel scaling factor (`0.0` during DFCO overrun, `1.0` normal combustion).
    pub fuel_scale: f32,
    /// Probability-weighted overrun exhaust burble energy factor (`0.0` normal, `>0` hot lift-off).
    pub overrun_burble: f32,
    /// Sub-step duration, seconds (`1 / 96_000`).
    pub dt: f32,
    /// Reciprocal sub-step duration `1 / dt`, Hz (`96_000`).
    pub inv_dt: f32,
}

/// Per-cylinder inputs for one high-rate sub-step.
#[derive(Clone, Copy, Debug)]
pub struct CylStepIn {
    pub phase_deg: f32,
    pub header_admittance: f32,
    pub header_bwd: f32,
    pub burn_trim: f32,
}

impl CylinderState {
    pub fn new(initial_phase: f32, table: &CycleTable) -> CylinderState {
        let s = table.sample(initial_phase);
        let mass = P_ATM * s.vol / (R_GAS * T_ATM);
        CylinderState {
            mass,
            temp: T_ATM,
            fresh_mass: mass * 0.5,
            prev_vol: s.vol,
            prev_pressure: P_ATM,
            burn_q: 0.0,
            burn_start_deg: -14.0,
            burn_dur_deg: 56.0,
            burn_frac: 1.0,
            prev_phase: initial_phase,
            afterburn_pulse: 0.0,
        }
    }

    /// Advance one cylinder by one high-rate sub-step and couple passively to its primary exhaust header.
    /// `rng_pair` is only invoked once per 720-degree cycle when arming the next combustion stroke.
    #[inline]
    pub fn step(&mut self, inp: CylStepIn, table: &CycleTable, env: &GasEnv, mut rng_pair: impl FnMut() -> (f32, f32)) -> CylStepOut {
        let CylStepIn { phase_deg, header_admittance, header_bwd, burn_trim } = inp;
        let s = table.sample(phase_deg);
        let dv = s.vol - self.prev_vol;
        self.prev_vol = s.vol;

        // Trigger a new combustion schedule once per cycle as local phase crosses 670 deg (50 deg BTDC).
        if self.prev_phase < 670.0 && phase_deg >= 670.0 {
            const MIXTURE_ENERGY_J_PER_KG: f32 = 2.55e6;
            let (cycle_jitter, pop_trigger) = rng_pair();
            let trapped_fresh = self.fresh_mass.clamp(0.0, self.mass);
            let jitter = (1.0 + 0.035 * cycle_jitter).clamp(0.86, 1.14);
            self.burn_q = trapped_fresh * MIXTURE_ENERGY_J_PER_KG * env.fuel_scale * burn_trim * jitter;
            self.burn_start_deg = -(env.spark_adv_deg + 1.2 * cycle_jitter).clamp(6.0, 36.0);
            self.burn_dur_deg = 50.0 + 8.0 * (1.0 - env.fuel_scale);
            self.burn_frac = 0.0;
            if env.overrun_burble > 0.01 && pop_trigger > 0.93 {
                self.afterburn_pulse = env.overrun_burble * (0.4 + 0.6 * (pop_trigger - 0.93) / 0.07);
            }
        }
        self.prev_phase = phase_deg;

        // Signed crank angle relative to firing TDC (`-180..+540`).
        let rel_deg = if phase_deg > 540.0 { phase_deg - CYCLE_DEG } else { phase_deg };

        // Wiebe combustion heat release during the burn window (~7% of cycle).
        let mut dq_burn = 0.0f32;
        if self.burn_frac < 1.0 && rel_deg >= self.burn_start_deg {
            let u = (rel_deg - self.burn_start_deg) / self.burn_dur_deg;
            let next_frac = table.wiebe(u);
            if next_frac > self.burn_frac {
                let df = next_frac - self.burn_frac;
                dq_burn = self.burn_q * df;
                self.fresh_mass = (self.fresh_mass - self.fresh_mass * df).max(0.0);
                self.burn_frac = next_frac;
            }
        }

        // Ideal-gas pressure and adiabatic compression/expansion work (-P dV) using precomputed `inv_vol`.
        let rt_inv_v = R_GAS * s.inv_vol;
        let mut pressure = (self.mass * self.temp * rt_inv_v).clamp(12_000.0, 9.0e6);
        let inv_m_cv = 1.0 / (self.mass * CV_GAS).max(1.0e-5);
        let q_wall = 1.4e-2 * (self.temp - 420.0) * env.dt;
        self.temp = (self.temp + (dq_burn - pressure * dv) * inv_m_cv - q_wall).clamp(260.0, 2_850.0);
        pressure = (self.mass * self.temp * rt_inv_v).clamp(12_000.0, 9.0e6);
        let dp_dt_pos = ((pressure - self.prev_pressure) * env.inv_dt).max(0.0);
        self.prev_pressure = pressure;

        // Intake valve gas exchange (active ~32.5% of cycle).
        let mut intake_flow = 0.0f32;
        if s.iv_cond > 0.0 {
            let raw_u = s.iv_cond * (env.map_pa - pressure);
            intake_flow = raw_u.clamp(-s.iv_max_u, s.iv_max_u);
            let dm_in = RHO_IN * intake_flow * env.dt;
            let new_mass = (self.mass + dm_in).clamp(1.0e-5, 2.0e-2);
            if dm_in > 0.0 {
                let mix_t = (self.mass * self.temp + dm_in * T_ATM) / new_mass;
                self.temp = mix_t.clamp(260.0, 2_850.0);
                self.fresh_mass = (self.fresh_mass + dm_in).min(new_mass);
            } else {
                let out_frac = (-dm_in / self.mass.max(1.0e-5)).min(0.5);
                self.fresh_mass = (self.fresh_mass * (1.0 - out_frac)).max(0.0);
            }
            self.mass = new_mass;
            pressure = (self.mass * self.temp * rt_inv_v).clamp(12_000.0, 9.0e6);
        }

        // Exhaust valve passive Thevenin coupling into the primary header (valve open ~33.6% of cycle).
        let header_fwd_in = if s.ev_cond > 0.0 {
            let mut dp_cyl = pressure - P_ATM;
            if self.afterburn_pulse > 1.0e-4 {
                dp_cyl += self.afterburn_pulse * 95_000.0;
                self.afterburn_pulse *= 0.992;
            }
            let (fwd_in, exhaust_u) = valve_boundary(header_admittance, s.ev_cond, header_bwd, dp_cyl);
            let u_clamped = exhaust_u.clamp(-s.ev_max_u, s.ev_max_u);
            let dm_out = RHO_EXH * u_clamped * env.dt;
            let new_mass = (self.mass - dm_out).clamp(1.0e-5, 2.0e-2);
            if dm_out > 0.0 {
                let frac = (dm_out / self.mass.max(1.0e-5)).min(0.45);
                self.temp = (self.temp * (1.0 - 0.30 * frac)).clamp(260.0, 2_850.0);
                self.fresh_mass = (self.fresh_mass * (1.0 - frac)).max(0.0);
            } else {
                let rev_t = (self.mass * self.temp + (-dm_out) * 780.0) / new_mass;
                self.temp = rev_t.clamp(260.0, 2_850.0);
            }
            self.mass = new_mass;
            fwd_in
        } else {
            if self.afterburn_pulse > 1.0e-4 {
                self.afterburn_pulse *= 0.996;
            }
            // Valve closed (`G = 0`): exact rigid-end reflection `p_fwd_in = header_bwd`.
            header_bwd
        };

        CylStepOut { header_fwd_in, intake_flow, dp_dt_pos }
    }
}
