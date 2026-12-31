//! Passive one-dimensional acoustic waveguide pipes, wall filters, and Kirchhoff junctions.
//!
//! Every primitive here mirrors the exact energy-non-increase proofs in `core/lean/EngineSound.lean`:
//! - Delay lines permute samples without changing stored wave energy `Y * sum(p^2)`.
//! - One-pole wall filters (`z' = (1 - a) z + a x`, `0 < a <= 1`) dissipate `(1 - a)(x - z)^2 >= 0`
//!   with stored filter energy `((1 - a) / a) z^2`.
//! - Broadband loss `g` satisfies `0 <= g <= 1`.
//! - N-port Kirchhoff junctions (`P_J = 2 * sum(Y_i p_i) / sum(Y_i)`, `p_i' = P_J - p_i`) conserve
//!   acoustic power identically for any positive admittances `Y_i > 0`.
//! - Passive valve (`G >= 0`) and open-end (`|r| <= 1`) boundaries never inject energy when unforced.

use core::f32::consts::TAU;

/// Power-of-two ring buffer length per pipe direction (`256` covers up to `1.32 m` at `96 kHz`, `c = 500 m/s`,
/// keeping a complete 13-pipe V8 engine within ~32 KiB so it stays L1-cache-resident on Apple TV).
pub const MAX_DELAY: usize = 256;
const MASK: usize = MAX_DELAY - 1;

/// Passive first-order low-pass filter (`z' = (1 - a) z + a x` with `0 < a <= 1`).
#[derive(Clone, Copy, Debug)]
pub struct PassiveOnePole {
    a: f32,
    z: f32,
}

impl PassiveOnePole {
    pub fn new(cutoff_hz: f32, sample_rate: f32) -> PassiveOnePole {
        let a = if cutoff_hz <= 0.0 || !cutoff_hz.is_finite() {
            1.0
        } else {
            (1.0 - libm::expf(-TAU * cutoff_hz / sample_rate.max(1.0))).clamp(1.0e-4, 1.0)
        };
        PassiveOnePole { a, z: 0.0 }
    }

    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        // Flush subnormals to zero so quiet passages never slow the CPU.
        if self.z.abs() < 1.0e-20 {
            self.z = 0.0;
        }
        self.z
    }

    /// Filter coefficient `a` in `(0, 1]`.
    pub fn coeff(&self) -> f32 {
        self.a
    }

    /// Stored filter energy `((1 - a) / a) * z^2`, matching the exact algebraic identity in Lean.
    pub fn stored_energy(&self) -> f64 {
        let a = f64::from(self.a);
        let z = f64::from(self.z);
        ((1.0 - a) / a) * z * z
    }
}

/// One acoustic pipe segment carrying forward (`+`, engine -> tail) and backward (`-`, tail -> engine)
/// travelling pressure waves with fixed-size, zero-allocation delay lines.
#[derive(Clone, Debug)]
pub struct Pipe {
    fwd: [f32; MAX_DELAY],
    bwd: [f32; MAX_DELAY],
    write_pos: usize,
    delay: usize,
    /// Characteristic acoustic admittance `Y = A / (rho * c) > 0`, m^3 / (s * Pa).
    pub admittance: f32,
    /// Broadband attenuation per transit in `[0, 1]`.
    gain: f32,
    wall_fwd: PassiveOnePole,
    wall_bwd: PassiveOnePole,
    /// Wave arriving at the far (tail) end after wall filtering.
    pub out_fwd: f32,
    /// Wave arriving at the near (engine) end after wall filtering.
    pub out_bwd: f32,
}

impl Pipe {
    /// Construct a passive pipe from physical length, inner diameter, gas properties, and wall damping.
    pub fn new(len_m: f32, dia_m: f32, speed_of_sound: f32, density: f32, wall_cutoff_hz: f32, gain: f32, sim_rate: f32) -> Pipe {
        let area = core::f32::consts::FRAC_PI_4 * dia_m * dia_m;
        let admittance = (area / (density * speed_of_sound)).max(1.0e-9);
        let samples = (len_m / speed_of_sound * sim_rate) as usize;
        let delay = samples.clamp(1, MAX_DELAY - 1);
        Pipe {
            fwd: [0.0; MAX_DELAY],
            bwd: [0.0; MAX_DELAY],
            write_pos: 0,
            delay,
            admittance,
            gain: gain.clamp(0.0, 1.0),
            wall_fwd: PassiveOnePole::new(wall_cutoff_hz, sim_rate),
            wall_bwd: PassiveOnePole::new(wall_cutoff_hz, sim_rate),
            out_fwd: 0.0,
            out_bwd: 0.0,
        }
    }

    /// Read the waves emerging from both ends and pass them through the passive wall filters and attenuation.
    #[inline]
    pub fn arrive(&mut self) {
        let read_pos = self.write_pos.wrapping_sub(self.delay) & MASK;
        let raw_fwd = self.fwd[read_pos];
        let raw_bwd = self.bwd[read_pos];
        self.out_fwd = self.wall_fwd.step(raw_fwd) * self.gain;
        self.out_bwd = self.wall_bwd.step(raw_bwd) * self.gain;
    }

    /// Inject new travelling waves into both ends and advance the delay ring buffer by one sub-step.
    #[inline]
    pub fn send(&mut self, in_fwd: f32, in_bwd: f32) {
        let idx = self.write_pos & MASK;
        self.fwd[idx] = if in_fwd.abs() < 1.0e-20 { 0.0 } else { in_fwd };
        self.bwd[idx] = if in_bwd.abs() < 1.0e-20 { 0.0 } else { in_bwd };
        self.write_pos = self.write_pos.wrapping_add(1);
    }

    /// Active delay length in sub-samples.
    pub fn delay(&self) -> usize {
        self.delay
    }

    /// Total acoustic energy stored in the active delay slots and passive wall filters.
    pub fn energy(&self) -> f64 {
        let mut wave_sq = 0.0f64;
        for k in 1..=self.delay {
            let idx = self.write_pos.wrapping_sub(k) & MASK;
            let f = f64::from(self.fwd[idx]);
            let b = f64::from(self.bwd[idx]);
            wave_sq += f * f + b * b;
        }
        f64::from(self.admittance) * (wave_sq + self.wall_fwd.stored_energy() + self.wall_bwd.stored_energy())
    }
}

/// Exact lossless N-port Kirchhoff pressure junction using precomputed port weights `w_i = 2 * Y_i / sum(Y)`.
///
/// Algebraically identical to [`scatter_junction`] with zero runtime division.
#[inline]
pub fn scatter_weighted<const N: usize>(weights: [f32; N], incoming: [f32; N]) -> [f32; N] {
    let mut p_j = 0.0f32;
    let mut i = 0;
    while i < N {
        p_j += weights[i] * incoming[i];
        i += 1;
    }
    let mut out = [0.0f32; N];
    let mut j = 0;
    while j < N {
        out[j] = p_j - incoming[j];
        j += 1;
    }
    out
}

/// Precompute Kirchhoff junction weights `w_i = 2 * Y_i / sum(Y)` for constant pipe admittances.
pub fn junction_weights<const N: usize>(admittances: [f32; N]) -> [f32; N] {
    let mut y_tot = 0.0f32;
    let mut i = 0;
    while i < N {
        y_tot += admittances[i];
        i += 1;
    }
    let scale = if y_tot > 0.0 { 2.0 / y_tot } else { 0.0 };
    let mut w = [0.0f32; N];
    let mut j = 0;
    while j < N {
        w[j] = admittances[j] * scale;
        j += 1;
    }
    w
}

/// Exact lossless N-port Kirchhoff pressure junction.
///
/// Given port admittances `Y_i > 0` and incoming waves `p_i`, computes the common junction pressure
/// `P_J = (2 / sum Y_i) * sum(Y_i * p_i)` and outgoing scattered waves `out[i] = P_J - incoming[i]`.
#[inline]
pub fn scatter_junction<const N: usize>(admittances: [f32; N], incoming: [f32; N]) -> [f32; N] {
    scatter_weighted(junction_weights(admittances), incoming)
}

/// Exact implicit Thevenin coupling between a cylinder excess pressure `dp_cyl` through a valve of
/// non-negative acoustic conductance `G >= 0` into a header of admittance `Y > 0`.
///
/// Returns `(p_fwd_in, volume_flow_out)`. When `dp_cyl == 0`, reduces to passive reflection
/// `p_fwd_in = ((Y - G) / (Y + G)) * p_bwd` with `|r| <= 1` for all `Y > 0, G >= 0`.
#[inline]
pub fn valve_boundary(admittance: f32, conductance: f32, p_bwd: f32, dp_cyl: f32) -> (f32, f32) {
    if conductance <= 0.0 {
        // Closed valve (`G = 0`): exact rigid-end reflection `p_fwd = p_bwd`, zero flow, zero division.
        return (p_bwd, 0.0);
    }
    let denom = admittance + conductance;
    let p_fwd = ((admittance - conductance) * p_bwd + conductance * dp_cyl) / denom;
    let volume_flow = admittance * (p_fwd - p_bwd);
    (p_fwd, volume_flow)
}

/// Passive open-end tailpipe radiation boundary (`|reflect| <= 1`).
///
/// Returns `(p_bwd_reflected, radiated_signal)`.
#[inline]
pub fn open_end_boundary(p_fwd: f32, reflect: f32) -> (f32, f32) {
    let r = reflect.clamp(-1.0, 1.0);
    let p_bwd = r * p_fwd;
    // Open-end monopole volume-velocity radiation is proportional to `p_fwd - p_bwd = (1 - r) * p_fwd`.
    let radiated = p_fwd - p_bwd;
    (p_bwd, radiated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kirchhoff_junction_conserves_acoustic_power_for_any_port_count() {
        let adm = [5.53e-6, 5.53e-6, 5.53e-6, 5.53e-6, 9.28e-6];
        let inc = [18_500.0, -4_200.0, 9_100.0, -1_300.0, -6_400.0];
        let out = scatter_junction(adm, inc);
        let e_in: f64 = adm.iter().zip(inc).map(|(&y, p)| f64::from(y) * f64::from(p) * f64::from(p)).sum();
        let e_out: f64 = adm.iter().zip(out).map(|(&y, p)| f64::from(y) * f64::from(p) * f64::from(p)).sum();
        assert!((e_in - e_out).abs() <= e_in * 1.0e-5, "e_in={e_in} e_out={e_out}");
    }

    #[test]
    fn passive_one_pole_obeys_exact_dissipation_identity() {
        let mut f = PassiveOnePole::new(1_800.0, 96_000.0);
        let a = f64::from(f.coeff());
        for &x in &[1.0f32, -0.5, 0.8, 0.2, -1.3, 0.0, 0.0, 0.0] {
            let e_before = f64::from(x) * f64::from(x) + f.stored_energy();
            let z_prev = f64::from(f.z);
            let y = f.step(x);
            let e_after = f64::from(y) * f64::from(y) + f.stored_energy();
            let dissipated = (1.0 - a) * (f64::from(x) - z_prev) * (f64::from(x) - z_prev);
            assert!((e_before - (e_after + dissipated)).abs() < 1.0e-5, "{e_before} vs {}", e_after + dissipated);
            assert!(e_after <= e_before + 1.0e-7);
        }
    }

    #[test]
    fn unforced_pipe_monotonically_loses_energy_and_never_grows() {
        let mut p = Pipe::new(0.65, 0.057, 500.0, 0.55, 2_200.0, 0.985, 96_000.0);
        // Inject a sharp impulse and verify strict energy non-increase thereafter.
        for i in 0..p.delay() {
            let v = if i == 0 { 50_000.0 } else { 0.0 };
            p.send(v, -0.5 * v);
        }
        let mut prev_e = p.energy();
        assert!(prev_e > 0.0);
        for step in 0..4_000 {
            p.arrive();
            let (in_fwd, _) = valve_boundary(p.admittance, 2.0e-6, p.out_bwd, 0.0);
            let (in_bwd, _) = open_end_boundary(p.out_fwd, -0.82);
            p.send(in_fwd, in_bwd);
            let e = p.energy();
            assert!(e <= prev_e * (1.0 + 1.0e-5) + 1.0e-12, "step {step}: energy grew {prev_e} -> {e}");
            prev_e = e;
        }
        assert!(prev_e < 1.0e-6, "expected impulse to decay away, left {prev_e}");
    }
}
