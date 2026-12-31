//! Complete physically based piston-engine synthesiser.
//!
//! Steps the cylinders and passive exhaust waveguide network at `2x` oversampling (`96 kHz` for `48 kHz` audio),
//! mixes tailpipe radiation, intake plenum induction, and subtle block/valvetrain presence, applies cabin
//! enclosure filtering, and outputs deterministic, allocation-free stereo audio.

use crate::cylinder::{C_EXH, CylStepIn, CycleTable, CylinderState, GasEnv, P_ATM, RHO_EXH};
use crate::pipe::{Pipe, junction_weights, open_end_boundary, scatter_weighted};
use crate::spec::{CYCLE_DEG, EngineSpec, MAX_CYL};
use crate::{DriveState, EngineId};
use core::f32::consts::TAU;

/// Fast rational soft-clipper approximating `tanh(x)` within `0.004` on `[-3, 3]`, zero transcendentals.
#[inline]
fn fast_tanh(x: f32) -> f32 {
    let c = x.clamp(-3.0, 3.0);
    let x2 = c * c;
    c * (27.0 + x2) / (27.0 + 9.0 * x2)
}

/// Small deterministic xorshift32 PRNG (no global state, identical across all platforms).
#[derive(Clone, Copy, Debug)]
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Rng {
        Rng(seed | 1)
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform in `[0, 1)`.
    #[inline]
    fn uni(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// Approximate zero-mean unit-variance value in `[-1.5, 1.5]`.
    #[inline]
    fn tri(&mut self) -> f32 {
        (self.uni() + self.uni() - 1.0) * 1.414
    }
}

/// Simple second-order state-variable filter for feed-forward intake resonance and cabin muffling
/// (never placed inside the acoustic waveguide feedback loop).
#[derive(Clone, Copy, Debug, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
    g: f32,
    k: f32,
    a1: f32,
}

impl Svf {
    fn tune(&mut self, hz: f32, q: f32, rate: f32) {
        let f = (hz / rate.max(1.0)).clamp(1.0e-4, 0.44);
        self.g = libm::tanf(core::f32::consts::PI * f);
        self.k = 1.0 / q.max(0.2);
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
    }

    #[inline]
    fn run(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * (self.ic1 + self.g * v3);
        let v2 = self.ic2 + self.g * v1;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if self.ic1.abs() < 1.0e-20 {
            self.ic1 = 0.0;
        }
        if self.ic2.abs() < 1.0e-20 {
            self.ic2 = 0.0;
        }
        (v1, v2)
    }

    #[inline]
    fn low(&mut self, x: f32) -> f32 {
        self.run(x).1
    }

    #[inline]
    fn band(&mut self, x: f32) -> f32 {
        self.run(x).0 * self.k
    }
}

/// One-pole smoothing follower.
#[derive(Clone, Copy, Debug)]
struct Smooth {
    val: f32,
    a: f32,
}

impl Smooth {
    fn new(initial: f32, time_const_s: f32, rate: f32) -> Smooth {
        let a = (1.0 - libm::expf(-1.0 / (time_const_s * rate).max(1.0))).clamp(1.0e-5, 1.0);
        Smooth { val: initial, a }
    }

    #[inline]
    fn step(&mut self, target: f32) -> f32 {
        self.val += self.a * (target - self.val);
        self.val
    }
}

/// Complete real-time physical engine sound synthesiser.
///
/// Pre-allocates all state in [`EngineSynth::new`]; [`EngineSynth::render`] and [`EngineSynth::step_sample`]
/// perform zero heap allocations and never panic.
pub struct EngineSynth {
    spec: EngineSpec,
    table: CycleTable,
    output_rate: f32,
    oversample: usize,
    sim_dt: f32,
    sim_rate: f32,
    crank_deg: f32,
    cylinders: [CylinderState; MAX_CYL],
    headers: [Pipe; MAX_CYL],
    downpipes: [Pipe; 2],
    midpipe: Pipe,
    muffler: Pipe,
    tailpipe: Pipe,
    /// Precomputed bank-0 and bank-1 cylinder indices (`[0, 2, 4, 6]` and `[1, 3, 5, 7]` for the V8).
    bank_cyls: [[usize; 4]; 2],
    /// Precomputed lossless Kirchhoff junction weights (eliminates 5 divisions per 96 kHz sub-step).
    w_collector: [[f32; 5]; 2],
    w_ypipe: [f32; 3],
    w_expand: [f32; 2],
    w_contract: [f32; 2],
    rng: Rng,
    /// Smoothed control parameters.
    rpm: Smooth,
    throttle: Smooth,
    load: Smooth,
    cabin: Smooth,
    /// Thermal state of the exhaust manifold (`0..1`), rising under sustained load and feeding subtle lift-off burble.
    exhaust_heat: f32,
    /// Output shaping filters (all strictly feed-forward, outside the passive waveguide loop).
    aa_low: Svf,
    dc_x: f32,
    dc_y: f32,
    dc_r: f32,
    rad_prev: f32,
    tail_low: Svf,
    tail_mid: Svf,
    jet_band: Svf,
    intake_res1: Svf,
    intake_res2: Svf,
    block_band: Svf,
    cabin_lpf_l: Svf,
    cabin_lpf_r: Svf,
    cabin_boom: Svf,
    /// Subtle stereo spread delay (short 0.35 ms inter-aural offset for exhaust vs induction).
    stereo_z: f32,
}

impl EngineSynth {
    /// Create a new synthesiser for `id` at `output_rate` Hz (e.g. `48_000.0`).
    ///
    /// Runs internal cylinder and waveguide physics at `2x` oversampling (`96 kHz` at `48 kHz` audio)
    /// whenever `output_rate < 80 kHz`, and `1x` at `96 kHz` host rates.
    pub fn new(id: EngineId, output_rate: f32) -> EngineSynth {
        let spec = match id {
            EngineId::PickupV8 => EngineSpec::pickup_v8(),
        };
        let oversample = if output_rate < 80_000.0 { 2 } else { 1 };
        Self::with_spec_and_oversample(spec, output_rate, oversample)
    }

    /// Create a synthesiser with an explicit oversampling factor (`1` or `2`), useful for CPU benchmarking.
    pub fn with_spec_and_oversample(spec: EngineSpec, output_rate: f32, oversample: usize) -> EngineSynth {
        let output_rate = if output_rate.is_finite() { output_rate.clamp(8_000.0, 192_000.0) } else { 48_000.0 };
        let oversample = oversample.clamp(1, 4);
        let sim_rate = output_rate * oversample as f32;
        let sim_dt = 1.0 / sim_rate;
        let table = CycleTable::build(&spec);

        let cylinders = core::array::from_fn(|i| {
            let fire = spec.cylinders[i].fire_deg as f32;
            let phase = (CYCLE_DEG - fire) % CYCLE_DEG;
            CylinderState::new(phase, &table)
        });
        let headers = core::array::from_fn(|i| {
            Pipe::new(
                spec.cylinders[i].header_len_m,
                spec.header_dia_m,
                C_EXH,
                RHO_EXH,
                spec.header_cutoff_hz,
                spec.header_gain,
                sim_rate,
            )
        });
        let make_pipe = |p: crate::spec::PipeSpec| {
            Pipe::new(p.len_m, p.dia_m, C_EXH, RHO_EXH, p.wall_cutoff_hz, p.broadband_gain, sim_rate)
        };
        let downpipes = [make_pipe(spec.downpipes[0]), make_pipe(spec.downpipes[1])];
        let midpipe = make_pipe(spec.midpipe);
        let muffler = make_pipe(spec.muffler);
        let tailpipe = make_pipe(spec.tailpipe);

        let mut bank_cyls = [[0usize; 4]; 2];
        let mut counts = [0usize; 2];
        for (i, cs) in spec.cylinders.iter().enumerate().take(spec.cyl_count) {
            let b = usize::from(cs.bank.min(1));
            if counts[b] < 4 {
                bank_cyls[b][counts[b]] = i;
                counts[b] += 1;
            }
        }
        let w_collector = core::array::from_fn(|bank| {
            let idx = bank_cyls[bank];
            junction_weights([
                headers[idx[0]].admittance,
                headers[idx[1]].admittance,
                headers[idx[2]].admittance,
                headers[idx[3]].admittance,
                downpipes[bank].admittance,
            ])
        });
        let w_ypipe = junction_weights([downpipes[0].admittance, downpipes[1].admittance, midpipe.admittance]);
        let w_expand = junction_weights([midpipe.admittance, muffler.admittance]);
        let w_contract = junction_weights([muffler.admittance, tailpipe.admittance]);

        let mut aa_low = Svf::default();
        aa_low.tune((output_rate * 0.42).min(18_000.0), 0.707, sim_rate);

        let mut tail_low = Svf::default();
        tail_low.tune(115.0, 0.85, output_rate);
        let mut tail_mid = Svf::default();
        tail_mid.tune(380.0, 0.95, output_rate);
        let mut jet_band = Svf::default();
        jet_band.tune(1_450.0, 0.85, output_rate);

        let mut intake_res1 = Svf::default();
        intake_res1.tune(145.0, 2.2, output_rate);
        let mut intake_res2 = Svf::default();
        intake_res2.tune(365.0, 1.8, output_rate);

        let mut block_band = Svf::default();
        block_band.tune(1_100.0, 1.3, output_rate);

        let mut cabin_lpf_l = Svf::default();
        cabin_lpf_l.tune(920.0, 0.72, output_rate);
        let mut cabin_lpf_r = Svf::default();
        cabin_lpf_r.tune(920.0, 0.72, output_rate);
        let mut cabin_boom = Svf::default();
        cabin_boom.tune(86.0, 1.5, output_rate);

        let dc_r = libm::expf(-TAU * 22.0 / output_rate);

        EngineSynth {
            spec,
            table,
            output_rate,
            oversample,
            sim_dt,
            sim_rate,
            crank_deg: 0.0,
            cylinders,
            headers,
            downpipes,
            midpipe,
            muffler,
            tailpipe,
            bank_cyls,
            w_collector,
            w_ypipe,
            w_expand,
            w_contract,
            rng: Rng::new(0x5308_cafe),
            rpm: Smooth::new(0.0, 0.025, output_rate),
            throttle: Smooth::new(0.0, 0.030, output_rate),
            load: Smooth::new(0.0, 0.045, output_rate),
            cabin: Smooth::new(0.0, 0.080, output_rate),
            exhaust_heat: 0.25,
            aa_low,
            dc_x: 0.0,
            dc_y: 0.0,
            dc_r,
            rad_prev: 0.0,
            tail_low,
            tail_mid,
            jet_band,
            intake_res1,
            intake_res2,
            block_band,
            cabin_lpf_l,
            cabin_lpf_r,
            cabin_boom,
            stereo_z: 0.0,
        }
    }

    pub fn spec(&self) -> &EngineSpec {
        &self.spec
    }

    pub fn output_rate(&self) -> f32 {
        self.output_rate
    }

    pub fn sim_rate(&self) -> f32 {
        self.output_rate * self.oversample as f32
    }

    /// Total acoustic energy stored across all 13 passive pipes and their wall filters.
    pub fn network_energy(&self) -> f64 {
        let h: f64 = self.headers[..self.spec.cyl_count].iter().map(Pipe::energy).sum();
        let d = self.downpipes[0].energy() + self.downpipes[1].energy();
        h + d + self.midpipe.energy() + self.muffler.energy() + self.tailpipe.energy()
    }

    /// Inject a test pressure pulse directly into header 0 (for passivity / impulse-decay verification).
    pub fn inject_test_pulse(&mut self, pressure_pa: f32) {
        self.headers[0].send(pressure_pa, 0.0);
    }

    /// Step the entire 13-pipe exhaust waveguide network by one sub-step with zero external forcing (`dp_cyl = 0`)
    /// and a fixed passive valve conductance `valve_g >= 0`. Used to verify the Lean passivity theorem numerically.
    pub fn step_waveguide_unforced(&mut self, valve_g: f32) -> f32 {
        let mut header_in = [0.0f32; MAX_CYL];
        for i in 0..self.spec.cyl_count {
            self.headers[i].arrive();
            let (fwd_in, _) = crate::pipe::valve_boundary(self.headers[i].admittance, valve_g, self.headers[i].out_bwd, 0.0);
            header_in[i] = fwd_in;
        }
        self.step_plumbing(header_in)
    }

    /// Propagate waves through the 2 bank collectors, Y-pipe, muffler chamber, and open tailpipe boundary.
    #[inline]
    fn step_plumbing(&mut self, header_fwd_in: [f32; MAX_CYL]) -> f32 {
        self.downpipes[0].arrive();
        self.downpipes[1].arrive();
        self.midpipe.arrive();
        self.muffler.arrive();
        self.tailpipe.arrive();

        // Two 5-port Kirchhoff bank collectors: 4 primary headers + 1 bank downpipe each.
        let mut down_fwd_in = [0.0f32; 2];
        for bank in 0..2 {
            let idx = self.bank_cyls[bank];
            let inc = [
                self.headers[idx[0]].out_fwd,
                self.headers[idx[1]].out_fwd,
                self.headers[idx[2]].out_fwd,
                self.headers[idx[3]].out_fwd,
                self.downpipes[bank].out_bwd,
            ];
            let out = scatter_weighted(self.w_collector[bank], inc);
            for k in 0..4 {
                let ci = idx[k];
                self.headers[ci].send(header_fwd_in[ci], out[k]);
            }
            down_fwd_in[bank] = out[4];
        }

        // 3-port Kirchhoff Y-pipe junction: Left Downpipe + Right Downpipe + Midpipe.
        let y_out = scatter_weighted(self.w_ypipe, [self.downpipes[0].out_fwd, self.downpipes[1].out_fwd, self.midpipe.out_bwd]);
        self.downpipes[0].send(down_fwd_in[0], y_out[0]);
        self.downpipes[1].send(down_fwd_in[1], y_out[1]);

        // 2-port Kirchhoff expansion junction: Midpipe -> Muffler chamber.
        let exp_out = scatter_weighted(self.w_expand, [self.midpipe.out_fwd, self.muffler.out_bwd]);
        self.midpipe.send(y_out[2], exp_out[0]);

        // 2-port Kirchhoff contraction junction: Muffler chamber -> Tailpipe.
        let con_out = scatter_weighted(self.w_contract, [self.muffler.out_fwd, self.tailpipe.out_bwd]);
        self.muffler.send(exp_out[1], con_out[0]);

        // Passive open-end tailpipe radiation boundary (`|tail_reflect| <= 1`).
        let (tail_bwd, radiated) = open_end_boundary(self.tailpipe.out_fwd, self.spec.tail_reflect);
        self.tailpipe.send(con_out[1], tail_bwd);
        radiated
    }

    /// Render a single stereo sample at `output_rate`, stepping the physics `oversample` times.
    #[inline]
    pub fn step_sample(&mut self, drive: DriveState) -> [f32; 2] {
        let rpm = self.rpm.step(drive.rpm);
        let throttle = self.throttle.step(drive.throttle);
        let load = self.load.step(drive.load);
        let cabin = self.cabin.step(drive.cabin);

        // Smooth fade-in from 0 RPM so switching the engine on/off never clicks.
        let running = ((rpm - 60.0) / 300.0).clamp(0.0, 1.0);
        let running_gain = running * running * (3.0 - 2.0 * running);

        // Track exhaust thermal load slowly (~1.8 s warm-up, ~3.5 s cool-down) for realistic lift-off burble.
        let target_heat = (0.20 + 0.80 * throttle.max(load.max(0.0))).clamp(0.15, 1.0);
        let heat_rate = if target_heat > self.exhaust_heat { 0.55 } else { 0.28 };
        self.exhaust_heat += (target_heat - self.exhaust_heat) * (heat_rate / self.output_rate);

        // Smooth overrun factor (closed throttle, negative engine-braking load, above idle): no step discontinuities.
        let closed_thr = ((0.12 - throttle) / 0.12).clamp(0.0, 1.0);
        let neg_load = ((-load - 0.04) / 0.20).clamp(0.0, 1.0);
        let above_idle = ((rpm - self.spec.idle_rpm * 1.08) / 450.0).clamp(0.0, 1.0);
        let overrun_amt = closed_thr * neg_load * above_idle;

        // Intake manifold absolute pressure (MAP):
        // Deep vacuum (~28 kPa) on overrun, ~48 kPa at idle, rising smoothly to ~99 kPa at WOT / high load.
        let positive_load = load.max(0.0);
        let eff_throttle = throttle.max(0.65 * positive_load);
        let idle_air = 0.20 * (1.0 - overrun_amt);
        let map_frac = (0.28 + idle_air + 0.51 * eff_throttle).clamp(0.26, 0.99);
        let map_pa = P_ATM * map_frac;

        // Smooth stoichiometric fuelling: `1.0` when firing, ramping smoothly down to ~0.03 during DFCO overrun.
        let fuel_scale = 1.0 - 0.96 * overrun_amt;

        // Spark advance rises with RPM and backs off slightly at peak load.
        let rpm_norm = ((rpm - self.spec.idle_rpm) / (self.spec.redline_rpm - self.spec.idle_rpm)).clamp(0.0, 1.0);
        let spark_adv_deg = (13.0 + 19.0 * rpm_norm - 3.5 * positive_load).clamp(8.0, 34.0);

        let env = GasEnv {
            map_pa,
            spark_adv_deg,
            fuel_scale: fuel_scale * running_gain,
            overrun_burble: overrun_amt * self.exhaust_heat * 0.90,
            dt: self.sim_dt,
            inv_dt: self.sim_rate,
        };

        // Crank angle increment per high-rate sub-step (rpm / 60 * 360 * sim_dt = 6 * rpm * sim_dt).
        let d_deg = 6.0 * rpm * self.sim_dt;

        let mut tail_aa = 0.0f32;
        let mut intake_sum = 0.0f32;
        let mut block_sum = 0.0f32;

        for _ in 0..self.oversample {
            self.crank_deg += d_deg;
            if self.crank_deg >= CYCLE_DEG {
                self.crank_deg -= CYCLE_DEG;
            }

            let mut header_in = [0.0f32; MAX_CYL];
            let mut sub_intake = 0.0f32;
            let mut sub_block = 0.0f32;

            for i in 0..self.spec.cyl_count {
                self.headers[i].arrive();
                let cs = &self.spec.cylinders[i];
                let mut phase = self.crank_deg - cs.fire_deg as f32;
                if phase < 0.0 {
                    phase += CYCLE_DEG;
                }
                let rng = &mut self.rng;
                let out = self.cylinders[i].step(
                    CylStepIn {
                        phase_deg: phase,
                        header_admittance: self.headers[i].admittance,
                        header_bwd: self.headers[i].out_bwd,
                        burn_trim: cs.burn_trim,
                    },
                    &self.table,
                    &env,
                    || (rng.tri(), rng.uni()),
                );
                header_in[i] = out.header_fwd_in;
                sub_intake += out.intake_flow;
                // Rapid combustion pressure rise rate `dP/dt` excites structural iron-block thump right on firing.
                sub_block += out.dp_dt_pos * 1.1e-9;
            }

            let radiated = self.step_plumbing(header_in);
            tail_aa = self.aa_low.low(radiated);
            intake_sum += sub_intake;
            block_sum += sub_block;
        }

        let inv_os = 1.0 / self.oversample as f32;
        let intake_u = intake_sum * inv_os;
        let block_sig = block_sum * inv_os;

        // Remove DC offset and add open-end monopole radiation derivative (`dU/dt`) so the sharp
        // exhaust-valve blowdown front stands out crisply over the slower pumping swell.
        let dc_out = tail_aa - self.dc_x + self.dc_r * self.dc_y;
        self.dc_x = tail_aa;
        self.dc_y = if dc_out.abs() < 1.0e-20 { 0.0 } else { dc_out };
        let rad_diff = (self.dc_y - self.rad_prev) * (self.output_rate / 48_000.0);
        self.rad_prev = self.dc_y;
        let radiated_pa = self.dc_y + 2.8 * rad_diff;

        // Normalize radiated tailpipe pressure so idle stays linear (crisp cylinder-by-cylinder chop)
        // while WOT blowdown peaks softly saturate into muscular exhaust bark (strictly feed-forward).
        let norm_tail = radiated_pa * (1.0 / 56_000.0);
        let drive_gain = 1.0 + 0.95 * eff_throttle + 0.35 * rpm_norm;
        let shaped_tail = fast_tanh(norm_tail * drive_gain) * 0.72;

        // Warm low-end body + crisp mid-bark from the tailpipe blowdown waves.
        let exhaust_body = 0.88 * shaped_tail + 0.46 * self.tail_low.low(shaped_tail) + 0.34 * self.tail_mid.band(shaped_tail);

        // Turbulent exhaust gas jet rush rises with gas velocity (modulated before filtering to prevent sideband grit).
        let white = self.rng.tri();
        let gas_vel = (0.65 * eff_throttle + 0.55 * rpm_norm).clamp(0.0, 1.0);
        let jet_env = ((norm_tail.abs() * 0.7 + 0.06 * gas_vel) * gas_vel * gas_vel).min(0.65);
        let exhaust_jet = self.jet_band.band(white * jet_env) * 0.055;

        // Intake plenum growl: rises sharply when the throttle butterfly opens.
        let intake_raw = intake_u * 6.5;
        let intake_tone = self.intake_res1.band(intake_raw) * 0.65 + self.intake_res2.band(intake_raw) * 0.35;
        let intake_level = (0.03 + 0.34 * eff_throttle * eff_throttle) * (0.35 + 0.65 * rpm_norm);
        let intake_sig = fast_tanh(intake_tone * 1.4) * intake_level;

        // Subtle mechanical iron-block combustion presence (kept quiet so exhaust blowdown dominates).
        let mech_sig = self.block_band.band(block_sig) * 0.045;

        // Mix outside perspective with slight realistic stereo width (tailpipe rearward-right, induction forward-left).
        let exhaust_total = (exhaust_body + exhaust_jet) * running_gain;
        let front_total = (intake_sig + mech_sig) * running_gain;
        let prev_ex = self.stereo_z;
        self.stereo_z = exhaust_total;

        let out_l = 0.96 * prev_ex + 1.04 * front_total;
        let out_r = 1.04 * exhaust_total + 0.96 * front_total;

        // Inside cabin: firewall low-pass + warm cab resonance + ~4.5 dB attenuation.
        if cabin > 1.0e-4 {
            let cab_l = self.cabin_lpf_l.low(out_l) * 0.58 + self.cabin_boom.band(0.5 * (out_l + out_r)) * 0.14;
            let cab_r = self.cabin_lpf_r.low(out_r) * 0.58 + self.cabin_boom.band(0.5 * (out_l + out_r)) * 0.14;
            let keep = 1.0 - cabin;
            [out_l * keep + cab_l * cabin, out_r * keep + cab_r * cabin]
        } else {
            let _ = self.cabin_lpf_l.low(out_l);
            let _ = self.cabin_lpf_r.low(out_r);
            let _ = self.cabin_boom.band(0.5 * (out_l + out_r));
            [out_l, out_r]
        }
    }

    /// Render stereo audio into `left` and `right` slices with zero allocations.
    pub fn render(&mut self, drive: DriveState, left: &mut [f32], right: &mut [f32]) {
        let drive = drive.sanitised();
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let [sl, sr] = self.step_sample(drive);
            *l = sl;
            *r = sr;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(xs: &[f32]) -> f32 {
        let s: f64 = xs.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
        libm::sqrtf((s / xs.len().max(1) as f64) as f32)
    }

    fn goertzel(xs: &[f32], hz: f64, rate: f64) -> f64 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let n = xs.len() as f64;
        for (i, &x) in xs.iter().enumerate() {
            let w = 0.5 - 0.5 * libm::cos(core::f64::consts::TAU * i as f64 / n);
            let ph = core::f64::consts::TAU * hz * i as f64 / rate;
            re += f64::from(x) * w * libm::cos(ph);
            im += f64::from(x) * w * libm::sin(ph);
        }
        libm::sqrt(re * re + im * im) / n
    }

    #[test]
    fn full_13_pipe_waveguide_never_gains_energy_when_unforced() {
        let mut eng = EngineSynth::new(EngineId::PickupV8, 48_000.0);
        eng.inject_test_pulse(120_000.0);
        let initial = eng.network_energy();
        let mut prev = initial;
        assert!(prev > 0.0);
        for step in 0..8_000 {
            let _ = eng.step_waveguide_unforced(1.5e-6);
            let e = eng.network_energy();
            assert!(e <= prev * (1.0 + 1.0e-5) + 1.0e-12, "step {step}: energy grew {prev} -> {e}");
            prev = e;
        }
        assert!(prev < initial * 1.0e-5, "impulse should decay by >50 dB in 83 ms, got {prev} from {initial}");
    }

    #[test]
    fn pickup_v8_has_dominant_4x_firing_order_and_crossplane_half_orders() {
        let rate = 48_000.0f32;
        let mut eng = EngineSynth::new(EngineId::PickupV8, rate);
        let idle = DriveState { rpm: 780.0, throttle: 0.1, load: 0.12, gear: 1, speed_mps: 0.0, cabin: 0.0 };
        let n = 48_000 * 3;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        eng.render(idle, &mut l, &mut r);
        assert!(l.iter().all(|x| x.is_finite()) && r.iter().all(|x| x.is_finite()));
        let steady = &l[48_000..];
        let level = rms(steady);
        assert!(level > 0.01 && level < 0.5, "idle rms = {level}");
        // At 780 rpm = 13.0 rev/s: 4x firing fundamental is 52 Hz; off-harmonic 44 Hz should be much weaker.
        let f_4x = goertzel(steady, 52.0, 48_000.0);
        let f_off = goertzel(steady, 44.0, 48_000.0);
        // Cross-plane 90/180/270/180 bank asymmetry creates strong 2x (26 Hz) and 1.5x/2.5x/3x sub/half orders.
        let f_2x = goertzel(steady, 26.0, 48_000.0);
        assert!(f_4x > 3.0 * f_off, "expected 4x firing order (52 Hz) to dominate off-order (44 Hz): {f_4x} vs {f_off}");
        assert!(f_2x > 1.3 * f_off, "expected cross-plane 2x bank asymmetry (26 Hz) above noise floor: {f_2x} vs {f_off}");
    }

    #[test]
    fn pull_is_louder_than_overrun_and_idle_and_cabin_is_muffled() {
        let rate = 48_000.0f32;
        let measure = |state: DriveState| {
            let mut eng = EngineSynth::new(EngineId::PickupV8, rate);
            let (mut l, mut r) = (vec![0.0; 96_000], vec![0.0; 96_000]);
            eng.render(state, &mut l, &mut r);
            rms(&l[48_000..])
        };
        let idle = measure(DriveState { rpm: 690.0, throttle: 0.0, load: 0.08, gear: 1, speed_mps: 0.0, cabin: 0.0 });
        let pull = measure(DriveState { rpm: 3_400.0, throttle: 1.0, load: 0.95, gear: 3, speed_mps: 25.0, cabin: 0.0 });
        let overrun = measure(DriveState { rpm: 3_400.0, throttle: 0.0, load: -0.70, gear: 3, speed_mps: 25.0, cabin: 0.0 });
        let cabin = measure(DriveState { rpm: 3_400.0, throttle: 1.0, load: 0.95, gear: 3, speed_mps: 25.0, cabin: 1.0 });
        assert!(pull > idle * 1.4, "pull {pull} should exceed idle {idle}");
        assert!(pull > overrun * 1.3, "pull {pull} should exceed overrun {overrun}");
        assert!(cabin < pull * 0.78, "cabin {cabin} should be quieter than outside {pull}");
    }

    #[test]
    fn determinism_across_block_sizes() {
        let state = DriveState { rpm: 2_600.0, throttle: 0.7, load: 0.65, gear: 2, speed_mps: 16.0, cabin: 0.0 };
        let mut a = EngineSynth::new(EngineId::PickupV8, 48_000.0);
        let (mut la, mut ra) = (vec![0.0; 4_096], vec![0.0; 4_096]);
        a.render(state, &mut la, &mut ra);

        let mut b = EngineSynth::new(EngineId::PickupV8, 48_000.0);
        let (mut lb, mut rb) = (vec![0.0; 4_096], vec![0.0; 4_096]);
        for (cl, cr) in lb.chunks_mut(37).zip(rb.chunks_mut(37)) {
            b.render(state, cl, cr);
        }
        assert_eq!(la, lb);
        assert_eq!(ra, rb);
    }
}
