//! Deterministic 120 Hz snow sports physics (ski, snowboard, speed wing).
//!
//! Local coordinates: `x` right, `y` up, `z` downhill (metres).
//! Heading `yaw` is radians right of `+z` (`0` = downhill, `+pi/2` = right/+x).
//! All transcendentals route through `guns_core::math`; no global state.

use guns_core::math::{G0, atan2, cos, exp, sin, smoothstep, wrap_pi};

/// Fixed simulation step (120 Hz).
use guns_core::DT;

// ---------------------------------------------------------------------------
// Provisional physical constants (tune against field measurements / facts.md)
// ---------------------------------------------------------------------------

/// Provisional alpine air density (~1000 m elevation, kg/m^3).
const RHO_AIR: f64 = 1.10;
const PI: f64 = core::f64::consts::PI;

/// Provisional rider + gear masses (kg).
const MASS_SKI: f64 = 78.0;
const MASS_BOARD: f64 = 78.0;
const MASS_WING: f64 = 82.0;

/// Provisional base snow kinetic friction on groomed snow (dimensionless).
const MU_SNOW_SKI: f64 = 0.038;
const MU_SNOW_BOARD: f64 = 0.042;
const MU_SNOW_WING: f64 = 0.040;

/// Provisional additional linear & quadratic snow resistance at full powder (powder = 1).
const MU_POWDER_LINEAR_SKI: f64 = 0.055;
const MU_POWDER_LINEAR_BOARD: f64 = 0.036;
const POWDER_QUAD_DRAG_SKI: f64 = 0.0042;
const POWDER_QUAD_DRAG_BOARD: f64 = 0.0024;

/// Provisional braking friction coefficient at full brake (`lean = -1`, holds up to ~40 deg).
const MU_BRAKE_SKI: f64 = 0.86;
const MU_BRAKE_BOARD: f64 = 0.84;

/// Provisional edge lateral traction coefficients (base keel + edge bite + brake).
const MU_LAT_BASE: f64 = 0.42;
const MU_LAT_EDGE_SKI: f64 = 1.90;
const MU_LAT_EDGE_BOARD: f64 = 1.80;
const MU_LAT_BRAKE: f64 = 0.45;
const SKID_LONGITUDINAL_DRAG: f64 = 0.48;
const CARVE_GROOVE_DRAG: f64 = 0.025;

/// Provisional carving geometry & body inclination dynamics.
const MAX_EDGE_SKI: f64 = 0.95; // ~54 deg
const MAX_EDGE_BOARD: f64 = 0.90; // ~52 deg
const EDGE_TAU_SKI: f64 = 0.14; // s
const EDGE_TAU_BOARD: f64 = 0.18; // s
const CARVE_RADIUS_SKI: f64 = 14.5; // m, sidecut reference radius
const CARVE_RADIUS_BOARD: f64 = 15.5; // m
const PIVOT_YAW_RATE_SKI: f64 = 1.35; // rad/s low-speed pivot
const PIVOT_YAW_RATE_BOARD: f64 = 1.20; // rad/s
const MAX_GROUND_YAW_RATE: f64 = 2.6; // rad/s

/// Provisional rider aerodynamic drag area CdA (m^2) by posture.
const CDA_NEUTRAL_SKI: f64 = 0.65;
const CDA_NEUTRAL_BOARD: f64 = 0.67;
const CDA_NEUTRAL_WING: f64 = 0.66;
const CDA_TUCK_SKI: f64 = 0.30;
const CDA_TUCK_BOARD: f64 = 0.36;
const CDA_TUCK_WING: f64 = 0.34;
const CDA_BRAKE_EXTRA: f64 = 0.16;
const CDA_WING_PILOT_HARNESS: f64 = 0.44;

/// Provisional jump, launch, landing, and fall thresholds.
const JUMP_IMPULSE_SKI: f64 = 3.2; // m/s
const JUMP_IMPULSE_BOARD: f64 = 3.5; // m/s
const MAX_CONCAVE_LOAD_G: f64 = 3.0; // extra G cap on sharp concave kinks
const CLIFF_DROP_THRESHOLD: f64 = 0.12; // m step-drop threshold for terrain launch
const BASE_SAFE_IMPACT_N: f64 = 9.0; // m/s normal impact speed on firm snow
const POWDER_IMPACT_BONUS: f64 = 0.42; // +42% impact tolerance in deep powder
const FALLEN_SLIDE_MU: f64 = 0.95;
const AIR_YAW_RATE: f64 = 1.1; // rad/s mid-air alignment for Ski/Board

/// Provisional speed-wing aerodynamic constants (~11.5 m^2 speedriding canopy).
const WING_AREA: f64 = 11.5; // m^2
const WING_ASPECT_RATIO: f64 = 4.2;
const WING_OSWALD_E: f64 = 0.78;
const WING_CL_SLOPE: f64 = 4.25; // dCL/d(alpha) for finite AR ~4.2
const WING_ALPHA_ZERO_LIFT: f64 = -0.025; // rad (cambered reflex-ish speed airfoil)
const WING_ALPHA_TRIM: f64 = 0.16; // rad (~9.2 deg)
const WING_ALPHA_TUCK_DELTA: f64 = -0.085; // rad at lean = +1
const WING_ALPHA_BRAKE_DELTA: f64 = 0.24; // rad at lean = -1 (past stall)
const WING_ALPHA_STALL_START: f64 = 0.27; // rad (~15.5 deg)
const WING_ALPHA_STALL_FULL: f64 = 0.39; // rad (~22.3 deg)
const WING_CL_STALLED: f64 = 0.38;
const WING_CD0: f64 = 0.065; // canopy profile + lines
const WING_CD_BRAKE_MAX: f64 = 0.070;
const WING_CD_STALL_EXTRA: f64 = 0.56;
const WING_MAX_BANK: f64 = 0.80; // rad (~46 deg)
const WING_BANK_TAU: f64 = 0.24; // s pendular roll lag
const WING_WEATHERVANE_RATE: f64 = 4.5; // 1/s yaw alignment to relative airflow
const WING_INFLATE_BASE_RATE: f64 = 0.22; // 1/s ground-handling pull
const WING_INFLATE_AIR_RATE: f64 = 1.05; // 1/s added with airflow
const WING_DEFLATE_AIR_RATE: f64 = 0.90; // 1/s
const WING_DEFLATE_GROUND_RATE: f64 = 1.40; // 1/s

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sport {
    Ski,
    Board,
    Wing,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Input {
    /// Steering input in `[-1, 1]`, positive turns right.
    pub turn: f64,
    /// Fore/aft input in `[-1, 1]`: positive tuck/speed, negative brake/flare.
    pub lean: f64,
    /// Edge hop for Ski/Board; rising-edge canopy toggle request for Wing.
    pub jump: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Surface {
    /// Terrain height `y` in metres at `(x, z)`.
    pub height: f64,
    /// Height gradient `dh/dx`.
    pub dx: f64,
    /// Height gradient `dh/dz`.
    pub dz: f64,
    /// Snow softness / powder depth in `[0, 1]` (`0` groomed/firm, `1` deep powder).
    pub powder: f64,
    /// World wind velocity `[wx, wy, wz]` in m/s.
    pub wind: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    pub sport: Sport,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    /// Heading in radians right of `+z`.
    pub yaw: f64,
    /// Signed edge / bank inclination in radians (positive = right).
    pub edge: f64,
    pub grounded: bool,
    /// Speed-wing canopy inflation in `[0, 1]`.
    pub wing: f64,
    /// Fraction of stalled flow in the most recent lift and drag calculation.
    /// Shared with the fabric and harness, independent of canopy deployment.
    pub wing_stall: f64,
    pub fallen: bool,
    /// Cross-edge speed attributed to sliding by the grip model (m/s).
    pub skid: f64,
    /// Extra snow support above resting slope load, in g. Negative on a crest.
    pub support_delta: f64,
    /// Signed, grip-limited snow reaction in g along the equipment's right axis.
    pub lateral_g: f64,
    /// Snow reaction in g along the surface normal, including the resting load.
    pub normal_g: f64,
    /// Incoming speed into the landing plane (m/s), only on the touchdown tick.
    pub touchdown: f64,
    prev_jump: bool,
    wing_requested: bool,
    last_wing: f64,
}

impl Rider {
    /// Creates a stationary, upright, grounded rider at `(x, height, z)` facing downhill (`+z`).
    pub fn new(sport: Sport, x: f64, height: f64, z: f64) -> Self {
        Self {
            sport,
            x,
            y: height,
            z,
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
            yaw: 0.0,
            edge: 0.0,
            grounded: true,
            wing: 0.0,
            wing_stall: 0.0,
            fallen: false,
            skid: 0.0,
            support_delta: 0.0,
            lateral_g: 0.0,
            normal_g: 1.0,
            touchdown: 0.0,
            prev_jump: false,
            wing_requested: false,
            last_wing: 0.0,
        }
    }

    /// Total 3D speed in m/s.
    pub fn speed(&self) -> f64 {
        (self.vx * self.vx + self.vy * self.vy + self.vz * self.vz).sqrt()
    }

    /// Advances the rider by one deterministic 120 Hz fixed step (`DT`).
    pub fn step(&mut self, input: Input, ground: impl Fn(f64, f64) -> Surface) {
        let turn = sanitize_clamp(input.turn, -1.0, 1.0);
        let lean = sanitize_clamp(input.lean, -1.0, 1.0);
        let jump_edge = input.jump && !self.prev_jump;
        self.prev_jump = input.jump;
        self.skid = 0.;
        self.support_delta = 0.;
        // Only an uninterrupted, upright ground step carries edge pressure.
        // Air-to-snow contact reports its own impulse through touchdown.
        self.lateral_g = 0.;
        self.normal_g = 0.;
        self.touchdown = 0.;
        self.wing_stall = 0.;

        let s = sanitize_surface(ground(self.x, self.z));

        if self.fallen {
            self.step_fallen(s, &ground);
            return;
        }

        self.update_wing_inflation(jump_edge, &s);

        if self.grounded {
            let n = surface_normal(s.dx, s.dz);

            // Ski/Board edge hop on rising jump edge.
            if jump_edge && self.sport != Sport::Wing {
                let pop = match self.sport {
                    Sport::Ski => JUMP_IMPULSE_SKI,
                    Sport::Board => JUMP_IMPULSE_BOARD,
                    Sport::Wing => 0.0,
                } * (1.0 - 0.25 * s.powder);
                let hop_dir = normalize3([0.7 * n[0], 0.7 * n[1] + 0.3, 0.7 * n[2]]);
                self.vx += hop_dir[0] * pop;
                self.vy += hop_dir[1] * pop;
                self.vz += hop_dir[2] * pop;
                self.grounded = false;
                self.step_airborne(turn, lean, &s, &ground);
                return;
            }

            // Compute terrain curvature normal load and aerodynamic unloading (wing lift).
            let a_n_curv = self.curvature_normal_accel(&s, n, &ground);
            let a_aero = self.compute_aero_accel(lean, &s);
            let a_n_load = a_n_curv + G0 * n[1] - dot3(a_aero, n);

            if a_n_load <= 0.0 {
                // Natural crest/lip launch or aerodynamic wing liftoff.
                self.grounded = false;
                self.step_airborne(turn, lean, &s, &ground);
                return;
            }

            self.step_grounded(turn, lean, &s, n, a_n_load, a_aero, &ground);
            if self.grounded && !self.fallen {
                self.support_delta = (a_n_load - G0 * n[1]) / G0;
                self.normal_g = a_n_load / G0;
            }
        } else {
            self.step_airborne(turn, lean, &s, &ground);
        }
    }

    fn mass(&self) -> f64 {
        match self.sport {
            Sport::Ski => MASS_SKI,
            Sport::Board => MASS_BOARD,
            Sport::Wing => MASS_WING,
        }
    }

    /// Whether the pilot is pulling the canopy up, independent of inflation.
    pub fn canopy_requested(&self) -> bool { self.wing_requested }

    /// A supported rider packs the canopy while sliding down the tow.
    /// Keep the latch in sync so an early pop cannot reopen it by accident.
    pub fn stow_on_wire(&mut self) {
        self.lateral_g = 0.;
        self.normal_g = 0.;
        self.wing_requested=false;
        self.wing_stall=0.;
        self.prev_jump=false;
        self.wing=(self.wing-1.6*DT).max(0.);
        self.last_wing=self.wing;
    }

    fn update_wing_inflation(&mut self, jump_edge: bool, s: &Surface) {
        if self.sport != Sport::Wing {
            self.wing = 0.0;
            self.wing_requested = false;
            self.last_wing = 0.0;
            return;
        }

        // Respect direct external writes to `self.wing` (e.g. spawn-in-flight setups or tests).
        self.wing = sanitize_clamp(self.wing, 0.0, 1.0);
        if (self.wing - self.last_wing).abs() > 1e-6 {
            self.wing_requested = self.wing > 0.25;
        }
        if jump_edge {
            self.wing_requested = !self.wing_requested;
        }

        let v_air = sub3([self.vx, self.vy, self.vz], s.wind);
        let airspeed = len3(v_air);
        let airflow = smoothstep(airspeed, 0.5, 6.0);

        if self.wing_requested {
            // Ram-air canopy stages slightly on pull, then fills fully with airflow.
            let target = 0.25 + 0.75 * airflow;
            let rate = WING_INFLATE_BASE_RATE + WING_INFLATE_AIR_RATE * airflow;
            if self.wing < target {
                self.wing = (self.wing + rate * DT).min(target);
            } else {
                // Gently settle if airflow drops slightly, without collapsing an active canopy.
                let settle_floor = (0.35 + 0.65 * airflow).min(self.wing);
                self.wing = (self.wing - 0.15 * DT).max(settle_floor);
            }
        } else {
            let deflate = if self.grounded { WING_DEFLATE_GROUND_RATE } else { WING_DEFLATE_AIR_RATE };
            self.wing = (self.wing - deflate * DT).max(0.0);
        }

        self.wing = self.wing.clamp(0.0, 1.0);
        self.last_wing = self.wing;
    }

    fn curvature_normal_accel(&self, s: &Surface, n: [f64; 3], ground: &impl Fn(f64, f64) -> Surface) -> f64 {
        let horiz_sq = self.vx * self.vx + self.vz * self.vz;
        if horiz_sq < 1e-8 {
            return 0.0;
        }
        let s_ahead = sanitize_surface(ground(self.x + self.vx * DT, self.z + self.vz * DT));
        // Exact surface-path normal acceleration: n_y * d/dt(h_x * vx + h_z * vz).
        let d_slope_rate = ((s_ahead.dx - s.dx) * self.vx + (s_ahead.dz - s.dz) * self.vz) / DT;
        let a_n_path = n[1] * d_slope_rate;
        a_n_path.clamp(-100.0, MAX_CONCAVE_LOAD_G * G0)
    }

    fn pilot_cda(&self, lean: f64) -> f64 {
        let (neutral, tuck) = match self.sport {
            Sport::Ski => (CDA_NEUTRAL_SKI, CDA_TUCK_SKI),
            Sport::Board => (CDA_NEUTRAL_BOARD, CDA_TUCK_BOARD),
            Sport::Wing => (CDA_NEUTRAL_WING, CDA_TUCK_WING),
        };
        if lean >= 0.0 {
            neutral + (tuck - neutral) * lean
        } else {
            neutral + CDA_BRAKE_EXTRA * (-lean)
        }
    }

    /// Computes total aerodynamic acceleration (pilot drag + speed-wing lift/drag/stall/bank).
    fn compute_aero_accel(&mut self, lean: f64, s: &Surface) -> [f64; 3] {
        let v_air = sub3([self.vx, self.vy, self.vz], s.wind);
        let airspeed = len3(v_air);
        if airspeed < 1e-5 {
            return [0.0, 0.0, 0.0];
        }

        let mass = self.mass();
        let u_air = scale3(v_air, 1.0 / airspeed);
        let q = 0.5 * RHO_AIR * airspeed * airspeed;

        // Rider body drag (blends toward harness drag as speed wing inflates).
        let body_cda = if self.sport == Sport::Wing {
            let ski_cda = self.pilot_cda(lean);
            let harness_cda = if lean >= 0.0 {
                CDA_WING_PILOT_HARNESS * (1.0 - 0.30 * lean)
            } else {
                CDA_WING_PILOT_HARNESS * (1.0 + 0.25 * (-lean))
            };
            ski_cda + (harness_cda - ski_cda) * self.wing
        } else {
            self.pilot_cda(lean)
        };

        let drag_body_acc = (q * body_cda) / mass;
        let mut a = scale3(u_air, -drag_body_acc);

        if self.sport == Sport::Wing && self.wing > 1e-4 {
            // Effective angle of attack from trim + lean (brake/flare or tuck/dive).
            let alpha_ctrl = if lean >= 0.0 {
                WING_ALPHA_TUCK_DELTA * lean
            } else {
                WING_ALPHA_BRAKE_DELTA * (-lean)
            };
            let alpha = WING_ALPHA_TRIM + alpha_ctrl;

            // Stall from excessive AoA (deep brake) or low ram-pressure airspeed in flight.
            let stall_aoa = smoothstep(alpha, WING_ALPHA_STALL_START, WING_ALPHA_STALL_FULL);
            let stall_speed = if self.grounded {
                0.0
            } else {
                1.0 - smoothstep(airspeed, 4.5, 8.2)
            };
            let stall = (stall_aoa + 0.85 * stall_speed).clamp(0.0, 1.0);
            self.wing_stall = stall;

            let cl_attached = (WING_CL_SLOPE * (alpha - WING_ALPHA_ZERO_LIFT)).clamp(0.0, 1.35);
            let cl = cl_attached + (WING_CL_STALLED - cl_attached) * stall;

            let k_ind = 1.0 / (PI * WING_ASPECT_RATIO * WING_OSWALD_E);
            let brake = (-lean).clamp(0.0, 1.0);
            let cd = WING_CD0 + k_ind * cl * cl + WING_CD_BRAKE_MAX * brake * brake + WING_CD_STALL_EXTRA * stall;

            // Partially inflated canopy creates drag before full clean lift develops.
            let lift_area = WING_AREA * self.wing * self.wing.sqrt();
            let drag_area = WING_AREA * self.wing;

            // Unbanked lift axis perpendicular to u_air in the vertical plane.
            let up = [0.0, 1.0, 0.0];
            let up_perp = sub3(up, scale3(u_air, dot3(up, u_air)));
            let dir_lift_0 = if len3(up_perp) > 1e-4 {
                normalize3(up_perp)
            } else {
                let fwd_h = [sin(self.yaw), 0.0, cos(self.yaw)];
                let alt = sub3(fwd_h, scale3(u_air, dot3(fwd_h, u_air)));
                if len3(alt) > 1e-4 { normalize3(alt) } else { up }
            };

            // Wing-right unit axis: dir_lift_0 x u_air points right of travel.
            let dir_right_air = normalize3(cross3(dir_lift_0, u_air));
            let bank = if self.grounded {
                0.0
            } else {
                self.edge.clamp(-WING_MAX_BANK, WING_MAX_BANK)
            };
            let dir_lift = add3(scale3(dir_lift_0, cos(bank)), scale3(dir_right_air, sin(bank)));

            let lift_acc = (q * lift_area * cl) / mass;
            let drag_wing_acc = (q * drag_area * cd) / mass;

            a = add3(a, scale3(dir_lift, lift_acc));
            a = add3(a, scale3(u_air, -drag_wing_acc));
        }

        a
    }

    #[allow(clippy::too_many_arguments)]
    fn step_grounded(
        &mut self,
        turn: f64,
        lean: f64,
        s: &Surface,
        n: [f64; 3],
        a_n_load: f64,
        a_aero: [f64; 3],
        ground: &impl Fn(f64, f64) -> Surface,
    ) {
        let brake = (-lean).clamp(0.0, 1.0);
        let tuck = lean.clamp(0.0, 1.0);
        let is_board = self.sport == Sport::Board;

        let max_edge = if is_board { MAX_EDGE_BOARD } else { MAX_EDGE_SKI };
        let edge_tau = if is_board { EDGE_TAU_BOARD } else { EDGE_TAU_SKI };
        let target_edge = turn * max_edge * (1.0 - 0.18 * tuck);
        let edge_blend = 1.0 - exp(-DT / edge_tau);
        self.edge += (target_edge - self.edge) * edge_blend;

        // Current velocity projected cleanly into the slope tangent plane.
        let v_cur = [self.vx, self.vy, self.vz];
        let v_t0 = sub3(v_cur, scale3(n, dot3(v_cur, n)));

        let (fwd0, _) = slope_basis(self.yaw, s.dx, s.dz, n);
        let v_fwd0 = dot3(v_t0, fwd0);

        // Update heading via sidecut carving (at speed) + low-speed pivot.
        let r_carve = if is_board { CARVE_RADIUS_BOARD } else { CARVE_RADIUS_SKI };
        let powder_carve_scale = 1.0 - 0.25 * s.powder;
        let omega_carve = if v_fwd0 > 0.0 {
            (v_fwd0 * sin(self.edge) / r_carve) * powder_carve_scale
        } else {
            0.0
        };
        let pivot_base = if is_board { PIVOT_YAW_RATE_BOARD } else { PIVOT_YAW_RATE_SKI };
        let low_speed_factor = 1.0 - 0.65 * smoothstep(v_fwd0.abs(), 1.5, 10.0);
        let omega_pivot = turn * pivot_base * low_speed_factor * (1.0 - 0.35 * tuck);
        let yaw_rate = (omega_carve + omega_pivot).clamp(-MAX_GROUND_YAW_RATE, MAX_GROUND_YAW_RATE);
        self.yaw = wrap_pi(self.yaw + yaw_rate * DT);

        // New slope tangent basis aligned to updated yaw.
        let (fwd_t, right_t) = slope_basis(self.yaw, s.dx, s.dz, n);

        // Tangential external driving acceleration (gravity + aero).
        let g = [0.0, -G0, 0.0];
        let a_ext = add3(g, a_aero);
        let a_ext_t = sub3(a_ext, scale3(n, dot3(a_ext, n)));

        // Advance tangential velocity with driving forces before snow reactions.
        let v_drive = add3(v_t0, scale3(a_ext_t, DT));
        let mut v_fwd = dot3(v_drive, fwd_t);
        let v_lat = dot3(v_drive, right_t);
        let speed_before = (v_fwd * v_fwd + v_lat * v_lat).sqrt();

        // Static hold check: braking (or flat ground base friction) can hold rider at exact rest.
        let mu_base = match self.sport {
            Sport::Ski => MU_SNOW_SKI,
            Sport::Board => MU_SNOW_BOARD,
            Sport::Wing => MU_SNOW_WING,
        };
        let mu_powder_lin = if is_board { MU_POWDER_LINEAR_BOARD } else { MU_POWDER_LINEAR_SKI };
        let mu_brake_sport = if is_board { MU_BRAKE_BOARD } else { MU_BRAKE_SKI };
        let mu_brake_eff = mu_brake_sport * (1.0 - 0.10 * s.powder);

        let a_hold_max = (mu_base + mu_powder_lin * s.powder + mu_brake_eff * brake) * a_n_load;
        if speed_before <= a_hold_max * DT {
            self.vx = 0.0;
            self.vy = 0.0;
            self.vz = 0.0;
            self.y = s.height;
            return;
        }

        // Lateral edge reaction: clean carving redirects momentum; excess slip skids and dissipates.
        let mu_lat_edge = if is_board { MU_LAT_EDGE_BOARD } else { MU_LAT_EDGE_SKI };
        let mu_lat_eff = (MU_LAT_BASE + mu_lat_edge * sin(self.edge).abs() + MU_LAT_BRAKE * brake)
            * (1.0 - 0.38 * s.powder);
        let dv_lat_max = mu_lat_eff * a_n_load * DT;
        let dv_lat = (-v_lat).clamp(-dv_lat_max, dv_lat_max);
        let v_lat_new = v_lat + dv_lat;

        let slip_sin = v_lat.abs() / (speed_before + 0.25);
        let grip_margin = if dv_lat_max > 1e-6 {
            1.0 - smoothstep(v_lat.abs() / dv_lat_max, 0.90, 1.45)
        } else {
            0.0
        };
        let carve_ratio = (1.0 - smoothstep(slip_sin, 0.08, 0.36))
            * grip_margin
            * (1.0 - 0.35 * s.powder)
            * (1.0 - brake);

        self.skid = v_lat.abs() * (1.0 - carve_ratio);
        let speed_after_lat = (v_fwd * v_fwd + v_lat_new * v_lat_new).sqrt();
        if v_fwd > 0.0 && speed_before > speed_after_lat {
            // Redirect carved lateral impulse back into forward speed (never exceeds speed_before).
            let redirect = (speed_before - speed_after_lat) * carve_ratio;
            v_fwd = (v_fwd + redirect).min(speed_before);
        }

        let mut v_t = add3(scale3(fwd_t, v_fwd), scale3(right_t, v_lat_new));
        let speed_t = len3(v_t);

        if speed_t > 1e-9 {
            // Snow friction + powder plowing + carving groove + skidding scrape + braking drag.
            let powder_quad = if is_board { POWDER_QUAD_DRAG_BOARD } else { POWDER_QUAD_DRAG_SKI };
            let edge_sin = sin(self.edge);
            let a_snow_lin = (mu_base + mu_powder_lin * s.powder + CARVE_GROOVE_DRAG * edge_sin * edge_sin) * a_n_load;
            let a_powder_q = powder_quad * s.powder * speed_t * speed_t;
            let a_brake = mu_brake_eff * brake * a_n_load;
            let skid_frac = 1.0 - carve_ratio;
            let a_skid = SKID_LONGITUDINAL_DRAG * skid_frac * (dv_lat.abs() / DT + v_lat_new.abs() * 2.5);

            let dv_resist = (a_snow_lin + a_powder_q + a_brake + a_skid) * DT;
            let speed_new = (speed_t - dv_resist).max(0.0);
            v_t = scale3(v_t, speed_new / speed_t);
        }

        // Advance position and reconcile with updated terrain.
        let x_next = self.x + v_t[0] * DT;
        let y_next = self.y + v_t[1] * DT;
        let z_next = self.z + v_t[2] * DT;
        let s_next = sanitize_surface(ground(x_next, z_next));

        self.x = x_next;
        self.z = z_next;

        // Detect step-function cliffs where gradients stayed flat across a drop-off.
        if y_next - s_next.height > CLIFF_DROP_THRESHOLD {
            self.y = y_next;
            self.vx = v_t[0];
            self.vy = v_t[1];
            self.vz = v_t[2];
            self.grounded = false;
            return;
        }

        let n_next = surface_normal(s_next.dx, s_next.dz);
        let v_n_next = dot3(v_t, n_next);
        let impact_n = (-v_n_next).max(0.0);
        let max_safe = BASE_SAFE_IMPACT_N * (1.0 + POWDER_IMPACT_BONUS * s_next.powder);

        // Project cleanly onto the new slope tangent plane.
        let v_proj = sub3(v_t, scale3(n_next, v_n_next));
        self.y = s_next.height;
        self.vx = v_proj[0];
        self.vy = v_proj[1];
        self.vz = v_proj[2];

        if impact_n > max_safe {
            self.fallen = true;
        } else {
            // Report what the edge actually transmitted, even if the
            // remaining slip is carrying us against the steering input.
            self.lateral_g = dv_lat / (G0 * DT);
        }
    }

    fn step_airborne(
        &mut self,
        turn: f64,
        lean: f64,
        s: &Surface,
        ground: &impl Fn(f64, f64) -> Surface,
    ) {
        // Update edge/bank and airborne heading control.
        if self.sport == Sport::Wing && self.wing > 0.15 {
            let target_bank = turn * WING_MAX_BANK;
            let bank_blend = 1.0 - exp(-DT / WING_BANK_TAU);
            self.edge += (target_bank - self.edge) * bank_blend;
        } else {
            let target_edge = turn * 0.35;
            let blend = 1.0 - exp(-DT / 0.25);
            self.edge += (target_edge - self.edge) * blend;
            self.yaw = wrap_pi(self.yaw + turn * AIR_YAW_RATE * DT);
        }

        let a_aero = self.compute_aero_accel(lean, s);
        let a_total = [a_aero[0], a_aero[1] - G0, a_aero[2]];

        self.vx += a_total[0] * DT;
        self.vy += a_total[1] * DT;
        self.vz += a_total[2] * DT;

        // Speed wing weathervanes yaw into the horizontal air-relative velocity.
        if self.sport == Sport::Wing && self.wing > 0.15 {
            let v_air_x = self.vx - s.wind[0];
            let v_air_z = self.vz - s.wind[2];
            let v_air_h = (v_air_x * v_air_x + v_air_z * v_air_z).sqrt();
            if v_air_h > 1.0 {
                let target_yaw = atan2(v_air_x, v_air_z);
                let err = wrap_pi(target_yaw - self.yaw);
                let align = 1.0 - exp(-WING_WEATHERVANE_RATE * self.wing * DT);
                self.yaw = wrap_pi(self.yaw + err * align);
            }
        }

        self.x += self.vx * DT;
        self.y += self.vy * DT;
        self.z += self.vz * DT;

        let s_next = sanitize_surface(ground(self.x, self.z));
        if self.y <= s_next.height {
            let n_next = surface_normal(s_next.dx, s_next.dz);
            let v = [self.vx, self.vy, self.vz];
            let v_n = dot3(v, n_next);

            self.y = s_next.height;
            if v_n > 0.5 {
                // Skimming upward away from surface right after liftoff; stay airborne.
                return;
            }

            let impact_n = (-v_n).max(0.0);
            self.touchdown = impact_n;
            let max_safe = BASE_SAFE_IMPACT_N * (1.0 + POWDER_IMPACT_BONUS * s_next.powder);

            // Project velocity onto landing slope with modest compression energy absorption.
            let v_tan = sub3(v, scale3(n_next, v_n));
            let absorb = (0.025 * impact_n).clamp(0.0, 0.30);
            let v_land = scale3(v_tan, 1.0 - absorb);

            self.vx = v_land[0];
            self.vy = v_land[1];
            self.vz = v_land[2];
            self.grounded = true;

            if impact_n > max_safe {
                self.fallen = true;
            }
        }
    }

    /// Passive physics for a fallen rider until the application triggers respawn.
    fn step_fallen(&mut self, s: Surface, ground: &impl Fn(f64, f64) -> Surface) {
        let relax = 1.0 - exp(-DT / 0.25);
        self.edge *= 1.0 - relax;
        self.wing = (self.wing - WING_DEFLATE_GROUND_RATE * DT).max(0.0);
        self.wing_requested = false;
        self.last_wing = self.wing;

        if self.grounded {
            let n = surface_normal(s.dx, s.dz);
            let v = [self.vx, self.vy, self.vz];
            let v_t = sub3(v, scale3(n, dot3(v, n)));
            let g = [0.0, -G0, 0.0];
            let g_t = sub3(g, scale3(n, dot3(g, n)));
            let v_drive = add3(v_t, scale3(g_t, DT));
            let spd = len3(v_drive);
            let a_fric = FALLEN_SLIDE_MU * G0 * n[1];

            let v_new = if spd <= a_fric * DT {
                [0.0, 0.0, 0.0]
            } else {
                scale3(v_drive, (spd - a_fric * DT) / spd)
            };

            self.x += v_new[0] * DT;
            self.z += v_new[2] * DT;
            let s_next = sanitize_surface(ground(self.x, self.z));
            let n_next = surface_normal(s_next.dx, s_next.dz);
            let v_proj = sub3(v_new, scale3(n_next, dot3(v_new, n_next)));
            self.y = s_next.height;
            self.vx = v_proj[0];
            self.vy = v_proj[1];
            self.vz = v_proj[2];
        } else {
            self.vy -= G0 * DT;
            self.x += self.vx * DT;
            self.y += self.vy * DT;
            self.z += self.vz * DT;
            let s_next = sanitize_surface(ground(self.x, self.z));
            if self.y <= s_next.height {
                let n_next = surface_normal(s_next.dx, s_next.dz);
                let v = [self.vx, self.vy, self.vz];
                let v_t = sub3(v, scale3(n_next, dot3(v, n_next)));
                self.y = s_next.height;
                self.vx = v_t[0] * 0.5;
                self.vy = v_t[1] * 0.5;
                self.vz = v_t[2] * 0.5;
                self.grounded = true;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic pure vector & terrain helpers
// ---------------------------------------------------------------------------

fn sanitize_clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { 0.0 }
}

fn sanitize_finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn sanitize_surface(s: Surface) -> Surface {
    Surface {
        height: sanitize_finite(s.height),
        dx: sanitize_finite(s.dx),
        dz: sanitize_finite(s.dz),
        powder: sanitize_clamp(s.powder, 0.0, 1.0),
        wind: [
            sanitize_finite(s.wind[0]),
            sanitize_finite(s.wind[1]),
            sanitize_finite(s.wind[2]),
        ],
    }
}

fn surface_normal(dx: f64, dz: f64) -> [f64; 3] {
    let inv = 1.0 / (1.0 + dx * dx + dz * dz).sqrt();
    [-dx * inv, inv, -dz * inv]
}

/// Returns orthonormal `(fwd_t, right_t)` lying on the surface tangent plane at heading `yaw`.
fn slope_basis(yaw: f64, dx: f64, dz: f64, n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let fx = sin(yaw);
    let fz = cos(yaw);
    let fy = dx * fx + dz * fz;
    let fwd_t = normalize3([fx, fy, fz]);
    // With x right, y up, z downhill, `n x fwd_t` points right on the slope.
    let right_t = normalize3(cross3(n, fwd_t));
    (fwd_t, right_t)
}

fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn len3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

fn normalize3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    if l > 1e-12 { scale3(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}

// ---------------------------------------------------------------------------
// Comprehensive unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn slope_deg(deg: f64, powder: f64, wind: [f64; 3]) -> impl Fn(f64, f64) -> Surface {
        let rad = deg * (PI / 180.0);
        let dz = -(sin(rad) / cos(rad));
        move |_x: f64, z: f64| Surface {
            height: 200.0 + dz * z,
            dx: 0.0,
            dz,
            powder,
            wind,
        }
    }

    fn flat_ground(height: f64, powder: f64, wind: [f64; 3]) -> impl Fn(f64, f64) -> Surface {
        move |_x: f64, _z: f64| Surface {
            height,
            dx: 0.0,
            dz: 0.0,
            powder,
            wind,
        }
    }

    fn step_many(r: &mut Rider, steps: usize, input: Input, ground: &impl Fn(f64, f64) -> Surface) {
        for _ in 0..steps {
            r.step(input, ground);
        }
    }

    #[test]
    fn determinism_bit_exact_all_sports() {
        let terrain = |x: f64, z: f64| {
            let dz = -0.32 - 0.04 * cos(z * 0.05);
            let dx = 0.03 * cos(x * 0.04);
            let height = 250.0 - 0.32 * z - 0.8 * sin(z * 0.05) + 0.75 * sin(x * 0.04);
            Surface {
                height,
                dx,
                dz,
                powder: 0.35,
                wind: [1.5, 0.2, -1.0],
            }
        };

        for sport in [Sport::Ski, Sport::Board, Sport::Wing] {
            let h0 = terrain(0.0, 0.0).height;
            let mut a = Rider::new(sport, 0.0, h0, 0.0);
            let mut b = Rider::new(sport, 0.0, h0, 0.0);

            for tick in 0..600 {
                let input = Input {
                    turn: if tick > 120 && tick < 280 { 0.45 } else if tick >= 320 { -0.35 } else { 0.0 },
                    lean: if tick < 100 { 0.4 } else if tick > 450 { -0.4 } else { 0.0 },
                    jump: tick == 5 || tick == 240,
                };
                a.step(input, terrain);
                b.step(input, terrain);
            }
            assert_eq!(a, b, "sport {:?} must be bit-exact deterministic", sport);
        }
    }

    #[test]
    fn neutral_straight_runs_are_playable() {
        let ground = slope_deg(16.0, 0.0, [0.0; 3]);
        for sport in [Sport::Ski, Sport::Board, Sport::Wing] {
            let mut r = Rider::new(sport, 0.0, ground(0.0, 0.0).height, 0.0);
            step_many(&mut r, 120 * 15, Input::default(), &ground);

            assert!(r.grounded, "{:?} should stay grounded on smooth slope", sport);
            assert!(!r.fallen, "{:?} should not fall on neutral run", sport);
            assert!(r.x.abs() < 1e-9, "{:?} should track straight (x={})", sport, r.x);
            assert!(r.yaw.abs() < 1e-9, "{:?} yaw should stay zero (yaw={})", sport, r.yaw);
            assert!(r.z > 150.0, "{:?} should make strong downhill progress", sport);
            let spd = r.speed();
            assert!(
                (15.0..=30.0).contains(&spd),
                "{:?} neutral terminal speed should be realistic (got {})",
                sport,
                spd
            );
        }
    }

    #[test]
    fn tuck_increases_terminal_speed() {
        let ground = slope_deg(16.0, 0.0, [0.0; 3]);
        let mut neutral = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        let mut tucked = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);

        step_many(&mut neutral, 120 * 20, Input::default(), &ground);
        step_many(
            &mut tucked,
            120 * 20,
            Input { turn: 0.0, lean: 1.0, jump: false },
            &ground,
        );

        assert!(
            tucked.speed() > neutral.speed() + 5.0,
            "tuck ({}) should be clearly faster than neutral ({})",
            tucked.speed(),
            neutral.speed()
        );
    }

    #[test]
    fn braking_stops_and_holds_on_moderate_slope() {
        let ground = slope_deg(20.0, 0.0, [0.0; 3]);
        let rad = 20.0 * (PI / 180.0);

        for sport in [Sport::Ski, Sport::Board] {
            let mut r = Rider::new(sport, 0.0, ground(0.0, 0.0).height, 0.0);
            r.vz = 12.0 * cos(rad);
            r.vy = -12.0 * sin(rad);

            let brake_in = Input { turn: 0.0, lean: -1.0, jump: false };
            step_many(&mut r, 120 * 5, brake_in, &ground);
            assert_eq!(r.speed(), 0.0, "{:?} should brake to complete stop", sport);
            assert!(r.grounded && !r.fallen);

            let held_z = r.z;
            step_many(&mut r, 120 * 2, brake_in, &ground);
            assert_eq!(r.speed(), 0.0, "{:?} should hold stationary", sport);
            assert!((r.z - held_z).abs() < 1e-12, "{:?} should not creep while holding brake", sport);
        }
    }

    #[test]
    fn extreme_slope_exceeds_static_hold() {
        let ground = slope_deg(55.0, 0.0, [0.0; 3]);
        let mut braked = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        let mut neutral = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);

        step_many(&mut braked, 120 * 2, Input { turn: 0.0, lean: -1.0, jump: false }, &ground);
        step_many(&mut neutral, 120 * 2, Input::default(), &ground);

        assert!(braked.speed() > 1.0, "55 deg cliff should overcome static hold");
        assert!(braked.speed() < neutral.speed() * 0.65, "braking should strongly slow descent");
    }

    #[test]
    fn carving_direction_symmetry_momentum_and_skid() {
        let ground = slope_deg(12.0, 0.0, [0.0; 3]);
        let rad = 12.0 * (PI / 180.0);
        let init_v = |r: &mut Rider, spd: f64| {
            r.vz = spd * cos(rad);
            r.vy = -spd * sin(rad);
        };

        // Symmetry: positive turn goes right (+x, +yaw), negative goes left (-x, -yaw).
        let mut right = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        let mut left = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        init_v(&mut right, 14.0);
        init_v(&mut left, 14.0);

        step_many(&mut right, 120, Input { turn: 0.5, lean: 0.0, jump: false }, &ground);
        step_many(&mut left, 120, Input { turn: -0.5, lean: 0.0, jump: false }, &ground);

        assert!(right.x > 1.0 && right.yaw > 0.25, "turn > 0 should carve right");
        assert!((right.x + left.x).abs() < 1e-9, "left/right turn should be symmetric");
        assert!((right.yaw + left.yaw).abs() < 1e-9);

        // Carving preserves momentum better than a high-slip skid.
        let mut carver = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        let mut skidder = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        init_v(&mut carver, 18.0);
        init_v(&mut skidder, 18.0);
        skidder.yaw = 0.70; // 40 deg transverse skid across travel direction

        step_many(&mut carver, 60, Input { turn: 0.35, lean: 0.0, jump: false }, &ground);
        step_many(&mut skidder, 60, Input { turn: 0.35, lean: 0.0, jump: false }, &ground);
        assert!(
            carver.speed() > skidder.speed() + 1.5,
            "clean carve ({}) should preserve more momentum than skid ({})",
            carver.speed(),
            skidder.speed()
        );

        // High-speed full-edge turn exceeds traction and induces lateral drift.
        let mut fast = Rider::new(Sport::Ski, 0.0, ground(0.0, 0.0).height, 0.0);
        init_v(&mut fast, 26.0);
        step_many(&mut fast, 60, Input { turn: 1.0, lean: 0.0, jump: false }, &ground);
        let vel_yaw = atan2(fast.vx, fast.vz);
        let slip_angle = wrap_pi(fast.yaw - vel_yaw).abs();
        assert!(slip_angle > 0.03, "high-speed hard turn should drift (slip={})", slip_angle);
    }

    #[test]
    fn snow_reaction_mirrors_turns_and_opposes_skids_at_the_grip_limit() {
        let flat = flat_ground(0.0, 0.0, [0.0; 3]);
        for sport in [Sport::Ski, Sport::Board] {
            let ride = |side: f64, slip: f64| {
                let mut r = Rider::new(sport, 0.0, 0.0, 0.0);
                r.vz = 8.0;
                r.vx = side * slip;
                r.step(Input { turn: side * 0.4, ..Input::default() }, &flat);
                r
            };
            let [left, right] = [-1.0, 1.0].map(|side| ride(side, 0.0));
            assert!(left.lateral_g < 0.0 && right.lateral_g > 0.0);
            assert!((left.lateral_g + right.lateral_g).abs() < 1e-9);
            assert!((right.normal_g - 1.0).abs() < 1e-10);

            // Sliding sideways faster than the equipment turns reverses the
            // reaction even though both the input and edge keep their sign.
            let mu = if sport == Sport::Board { MU_LAT_EDGE_BOARD } else { MU_LAT_EDGE_SKI };
            for side in [-1.0, 1.0] {
                let r = ride(side, 8.0);
                let limit = (MU_LAT_BASE + mu * sin(r.edge).abs()) * r.normal_g;
                assert!(r.skid > 5.0 && r.edge * side > 0.0);
                assert!((r.lateral_g * side + limit).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn normal_reaction_includes_resting_slope_load_and_curvature() {
        for sport in [Sport::Ski, Sport::Board, Sport::Wing] {
            let mut stopped = Rider::new(sport, 0.0, 200.0, 0.0);
            assert_eq!((stopped.lateral_g, stopped.normal_g), (0.0, 1.0));
            stopped.step(Input { lean: -1.0, ..Input::default() }, slope_deg(12.0, 0.0, [0.0; 3]));
            assert_eq!(stopped.speed(), 0.0);
            assert!((stopped.normal_g - cos(12.0 * PI / 180.0)).abs() < 1e-9);

            for curvature in [-0.06, 0.06] {
                let mut r = Rider::new(sport, 0.0, 0.0, 0.0);
                r.vz = 10.0;
                r.step(Input::default(), |_, z| Surface {
                    height: 0.5 * curvature * z * z,
                    dz: curvature * z,
                    ..Surface::default()
                });
                assert!((r.normal_g - (1.0 + 100.0 * curvature / G0)).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn snow_reaction_requires_uninterrupted_upright_ground_contact() {
        let flat = flat_ground(0.0, 0.0, [0.0; 3]);
        let turn = Input { turn: 0.5, ..Input::default() };
        let unloaded = |r: Rider| assert_eq!((r.lateral_g, r.normal_g), (0.0, 0.0));
        for sport in [Sport::Ski, Sport::Board] {
            let mut loaded = Rider::new(sport, 0.0, 0.0, 0.0);
            loaded.vz = 14.0;
            loaded.step(turn, &flat);
            assert!(loaded.lateral_g > 0.0 && loaded.normal_g > 0.0);

            let mut hop = loaded;
            hop.step(Input { jump: true, ..turn }, &flat);
            assert!(!hop.grounded);
            unloaded(hop);

            let mut cliff = loaded;
            let lip = loaded.z + 0.02;
            cliff.step(turn, |_, z| Surface {
                height: if z > lip { -2.0 } else { 0.0 },
                ..Surface::default()
            });
            assert!(!cliff.grounded);
            unloaded(cliff);

            let mut fall = loaded;
            fall.step(turn, |_, z| Surface {
                height: (z - lip).max(0.0) * 4.0,
                dz: if z > lip { 4.0 } else { 0.0 },
                ..Surface::default()
            });
            assert!(fall.fallen);
            unloaded(fall);

            let mut touchdown = loaded;
            touchdown.grounded = false;
            touchdown.y = 0.001;
            touchdown.vy = -1.0;
            touchdown.step(turn, &flat);
            assert!(touchdown.grounded && touchdown.touchdown > 0.0);
            unloaded(touchdown);
            touchdown.step(turn, &flat);
            assert!(touchdown.normal_g > 0.0);

            let mut fallen = loaded;
            fallen.fallen = true;
            fallen.step(turn, &flat);
            unloaded(fallen);

            let mut tow = loaded;
            tow.stow_on_wire();
            unloaded(tow);
        }
    }

    #[test]
    fn powder_increases_resistance_and_board_floats_better() {
        let groomer = slope_deg(15.0, 0.0, [0.0; 3]);
        let powder = slope_deg(15.0, 1.0, [0.0; 3]);

        let mut ski_groom = Rider::new(Sport::Ski, 0.0, groomer(0.0, 0.0).height, 0.0);
        let mut ski_pow = Rider::new(Sport::Ski, 0.0, powder(0.0, 0.0).height, 0.0);
        let mut board_pow = Rider::new(Sport::Board, 0.0, powder(0.0, 0.0).height, 0.0);

        step_many(&mut ski_groom, 120 * 10, Input::default(), &groomer);
        step_many(&mut ski_pow, 120 * 10, Input::default(), &powder);
        step_many(&mut board_pow, 120 * 10, Input::default(), &powder);

        assert!(ski_pow.speed() < ski_groom.speed() - 4.0, "deep powder should slow rider");
        assert!(
            board_pow.speed() > ski_pow.speed() + 1.0,
            "snowboard ({}) should float better in powder than skis ({})",
            board_pow.speed(),
            ski_pow.speed()
        );
    }

    #[test]
    fn wind_headwind_and_tailwind_affect_ski_speed() {
        let calm = slope_deg(14.0, 0.0, [0.0, 0.0, 0.0]);
        let head = slope_deg(14.0, 0.0, [0.0, 0.0, -10.0]);
        let tail = slope_deg(14.0, 0.0, [0.0, 0.0, 10.0]);

        let mut r_calm = Rider::new(Sport::Ski, 0.0, calm(0.0, 0.0).height, 0.0);
        let mut r_head = Rider::new(Sport::Ski, 0.0, head(0.0, 0.0).height, 0.0);
        let mut r_tail = Rider::new(Sport::Ski, 0.0, tail(0.0, 0.0).height, 0.0);

        step_many(&mut r_calm, 120 * 12, Input::default(), &calm);
        step_many(&mut r_head, 120 * 12, Input::default(), &head);
        step_many(&mut r_tail, 120 * 12, Input::default(), &tail);

        assert!(r_head.speed() < r_calm.speed() - 3.0, "headwind should reduce speed");
        assert!(r_tail.speed() > r_calm.speed() + 3.0, "tailwind should increase speed");
    }

    #[test]
    fn edge_hop_launches_and_lands_cleanly() {
        let ground = slope_deg(15.0, 0.0, [0.0; 3]);
        let mut r = Rider::new(Sport::Board, 0.0, ground(0.0, 0.0).height, 0.0);
        step_many(&mut r, 120 * 2, Input::default(), &ground);

        r.step(Input { turn: 0.0, lean: 0.0, jump: true }, &ground);
        assert!(!r.grounded, "edge hop must launch rider airborne");

        let mut max_agl = 0.0_f64;
        for _ in 0..(120 * 3) {
            r.step(Input::default(), &ground);
            let agl = r.y - ground(r.x, r.z).height;
            if agl > max_agl {
                max_agl = agl;
            }
            if r.grounded {
                break;
            }
        }

        assert!(max_agl > 0.35, "hop should gain visible height above slope (agl={})", max_agl);
        assert!(r.grounded && !r.fallen, "hop should land cleanly");
    }

    #[test]
    fn rollers_change_support_before_takeoff_and_contact_is_one_tick() {
        for sport in [Sport::Ski, Sport::Board, Sport::Wing] {
            let roller = |curvature: f64| {
                let mut r = Rider::new(sport, 0., 0., 0.);
                r.vz = 10.;
                r.step(Input::default(), |_, z| Surface {
                    height: 0.5 * curvature * z * z, dx: 0., dz: curvature * z,
                    powder: 0., wind: [0.; 3],
                });
                r
            };
            assert!(roller(0.06).support_delta > 0.55);
            assert!(roller(-0.06).support_delta < -0.55);
            let launch = roller(-0.2);
            assert!(!launch.grounded && launch.support_delta == 0. && launch.touchdown == 0.);
            for angle in [0., 25.] {
                let plane = slope_deg(angle, 0., [0.; 3]);
                let mut r = Rider::new(sport, 0., 200.001, 0.);
                r.vy = -6.;
                r.vz = 12.;
                r.grounded = false;
                r.step(Input::default(), &plane);
                assert!(r.grounded && !r.fallen);
                if angle == 0. { assert!(r.touchdown > 5.9); }
                else { assert!(r.touchdown > 0. && r.touchdown < 0.6); }
                r.step(Input::default(), &plane);
                assert_eq!(r.touchdown, 0.);
            }
        }
    }

    #[test]
    fn terrain_launch_and_slope_relative_landing_vs_flat_and_powder() {
        // Convex roller lip: flat until z = 10, then smoothly drops into 30 deg landing.
        let kicker = |_x: f64, z: f64| {
            if z < 10.0 {
                Surface { height: 100.0, dx: 0.0, dz: 0.0, powder: 0.0, wind: [0.0; 3] }
            } else {
                let d = z - 10.0;
                let dz = -0.577;
                Surface { height: 100.0 + dz * d, dx: 0.0, dz, powder: 0.0, wind: [0.0; 3] }
            }
        };

        let mut r = Rider::new(Sport::Ski, 0.0, 100.0, 5.0);
        r.vz = 15.0;
        let mut went_airborne = false;
        for _ in 0..240 {
            r.step(Input::default(), kicker);
            if !r.grounded {
                went_airborne = true;
                break;
            }
        }
        assert!(went_airborne, "riding over a sharp convex drop should launch naturally");

        // Compare identical high-speed diagonal impact onto matching 30 deg slope vs flat hardpack vs powder.
        let sloped = slope_deg(30.0, 0.0, [0.0; 3]);
        let flat_hard = flat_ground(200.0, 0.0, [0.0; 3]);
        let flat_pow = flat_ground(200.0, 1.0, [0.0; 3]);

        let make_drop = |h: f64| {
            let mut rider = Rider::new(Sport::Ski, 0.0, h + 0.5, 0.0);
            rider.grounded = false;
            rider.vz = 18.0;
            rider.vy = -10.4; // ~30 deg descent: parallel to 30 deg slope, 10.4 m/s normal into flat
            rider
        };

        let mut on_slope = make_drop(sloped(0.0, 0.0).height);
        let mut on_flat = make_drop(200.0);
        let mut on_pow = make_drop(200.0);

        step_many(&mut on_slope, 60, Input::default(), &sloped);
        step_many(&mut on_flat, 60, Input::default(), &flat_hard);
        step_many(&mut on_pow, 60, Input::default(), &flat_pow);

        assert!(on_slope.grounded && !on_slope.fallen, "slope-matched landing should be soft");
        assert!(on_flat.grounded && on_flat.fallen, "hard flat impact should trigger fall");
        assert!(on_pow.grounded && !on_pow.fallen, "deep powder should cushion marginal impact");
    }

    #[test]
    fn wing_toggle_inflation_takeoff_glide_and_deflation() {
        let ground = slope_deg(18.0, 0.0, [0.0; 3]);
        let mut r = Rider::new(Sport::Wing, 0.0, ground(0.0, 0.0).height, 0.0);
        assert_eq!(r.wing, 0.0);

        // Rising edge toggles canopy request ON.
        r.step(Input { turn: 0.0, lean: 0.0, jump: true }, &ground);
        step_many(&mut r, 120 * 10, Input::default(), &ground);

        assert!(r.wing > 0.95, "canopy should inflate in airflow (wing={})", r.wing);
        assert!(!r.grounded, "inflated speed wing should lift off an 18 deg slope");
        assert!(!r.fallen, "takeoff and glide should be clean");
        let agl = r.y - ground(r.x, r.z).height;
        assert!(agl > 1.0, "rider should be flying clear of terrain (agl={})", agl);
        assert!(r.x.abs() < 1e-6 && r.yaw.abs() < 1e-6, "neutral glide should track straight");

        // Second rising edge toggles canopy request OFF and deflates canopy.
        let mut g_wing = Rider::new(Sport::Wing, 0.0, 0.0, 0.0);
        g_wing.wing = 1.0;
        let flat = flat_ground(0.0, 0.0, [0.0; 3]);
        g_wing.step(Input { turn: 0.0, lean: 0.0, jump: false }, &flat);
        g_wing.step(Input { turn: 0.0, lean: 0.0, jump: true }, &flat);
        step_many(&mut g_wing, 120 * 2, Input::default(), &flat);
        assert!(g_wing.wing < 0.05, "toggling canopy off should deflate wing (wing={})", g_wing.wing);
    }

    #[test]
    fn wing_banking_curves_flight_and_increases_sink() {
        let flat = flat_ground(0.0, 0.0, [0.0; 3]);
        let mut straight = Rider::new(Sport::Wing, 0.0, 200.0, 0.0);
        straight.grounded = false;
        straight.wing = 1.0;
        straight.vz = 13.0;
        straight.vy = -2.6;
        let mut banked = straight;

        step_many(&mut straight, 120 * 3, Input::default(), &flat);
        step_many(&mut banked, 120 * 3, Input { turn: 0.8, lean: 0.0, jump: false }, &flat);

        assert!(banked.edge > 0.45, "turn > 0 should bank right (edge={})", banked.edge);
        assert!(banked.x > 5.0 && banked.yaw > 0.3, "banking right should turn flight path right");
        assert!(
            banked.y < straight.y - 1.0,
            "banked turn ({}) should sink faster than wings-level glide ({})",
            banked.y,
            straight.y
        );
    }

    #[test]
    fn wing_flare_arrests_sink_and_deep_brake_stalls_then_recovers() {
        let flat = flat_ground(0.0, 0.0, [0.0; 3]);
        let mut base = Rider::new(Sport::Wing, 0.0, 250.0, 0.0);
        base.grounded = false;
        base.wing = 1.0;
        base.vz = 13.0;
        base.vy = -2.8;

        // Moderate flare transiently arrests sink rate and slows airspeed vs trim.
        let mut trim = base;
        let mut flare = base;
        step_many(&mut trim, 72, Input::default(), &flat);
        step_many(&mut flare, 72, Input { turn: 0.0, lean: -0.45, jump: false }, &flat);
        assert!(flare.vy > trim.vy + 0.5, "flare should reduce sink rate (flare={}, trim={})", flare.vy, trim.vy);
        assert!(flare.speed() < trim.speed() - 0.5, "flare should slow airspeed");

        // Deep brake stalls (sharp drop in glide / steep sink) vs moderate brake, then recovers.
        let mut mod_brake = base;
        let mut stalled = base;
        step_many(&mut mod_brake, 120 * 3, Input { turn: 0.0, lean: -0.45, jump: false }, &flat);
        step_many(&mut stalled, 120 * 3, Input { turn: 0.0, lean: -1.0, jump: false }, &flat);
        assert!(
            stalled.vy < mod_brake.vy - 3.0,
            "deep brake stall ({}) should sink much faster than moderate brake ({})",
            stalled.vy,
            mod_brake.vy
        );

        assert_eq!(stalled.wing_stall, 1.0);
        assert_eq!(mod_brake.wing_stall, 0.0);
        let stall_vy = stalled.vy;
        step_many(&mut stalled, 120 * 4, Input::default(), &flat);
        assert_eq!(stalled.wing_stall, 0.0);
        assert!(
            stalled.vy > stall_vy + 3.0 && stalled.vz > 9.0,
            "releasing brakes should recover wing glide (vy={}, vz={})",
            stalled.vy,
            stalled.vz
        );
    }

    #[test]
    fn wing_wind_crosswind_updraft_and_headwind() {
        let calm = flat_ground(0.0, 0.0, [0.0, 0.0, 0.0]);
        let cross = flat_ground(0.0, 0.0, [6.0, 0.0, 0.0]);
        let updraft = flat_ground(0.0, 0.0, [0.0, 4.0, 0.0]);
        let head = flat_ground(0.0, 0.0, [0.0, 0.0, -7.0]);

        let make_flyer = || {
            let mut r = Rider::new(Sport::Wing, 0.0, 200.0, 0.0);
            r.grounded = false;
            r.wing = 1.0;
            r.vz = 13.0;
            r.vy = -2.6;
            r
        };

        let mut r_calm = make_flyer();
        let mut r_cross = make_flyer();
        let mut r_up = make_flyer();
        let mut r_head = make_flyer();

        // Hold the initial airspeed constant across air masses. With identical
        // ground velocity the crosswind case would start in a crab.
        r_cross.vx += 6.;
        r_head.vz -= 7.;
        r_up.vy += 4.;
        step_many(&mut r_calm, 120 * 3, Input::default(), &calm);
        step_many(&mut r_cross, 120 * 3, Input::default(), &cross);
        step_many(&mut r_up, 120 * 3, Input::default(), &updraft);
        step_many(&mut r_head, 120 * 3, Input::default(), &head);

        assert!(r_cross.x > 10.0, "rightward crosswind should drift wing right (x={})", r_cross.x);
        assert!(r_up.y > r_calm.y + 8.0, "updraft should gain/retain altitude");
        assert!(r_head.z < r_calm.z - 10.0, "headwind should reduce ground speed");
    }

    #[test]
    fn wing_flared_landing_transitions_smoothly_to_skiing() {
        // A shallow runout intersects the glide path. On the 12 degree
        // approach the ground can fall away faster than the wing sinks.
        let slope = slope_deg(3.0, 0.0, [0.0; 3]);
        let mut r = Rider::new(Sport::Wing, 0.0, slope(0.0, 0.0).height + 3.5, 0.0);
        r.grounded = false;
        r.wing = 1.0;
        r.vz = 12.0;
        r.vy = -2.8;

        let mut touched_down = false;
        for _ in 0..(120 * 5) {
            let agl = r.y - slope(r.x, r.z).height;
            let lean = if !r.grounded && agl < 2.5 { -0.4 } else { 0.0 };
            r.step(Input { turn: 0.0, lean, jump: false }, &slope);
            if r.grounded {
                touched_down = true;
                break;
            }
        }

        assert!(touched_down, "flared wing approach should touch down on slope");
        assert!(!r.fallen, "flared landing onto matching slope should not fall");
        assert!(r.speed() > 4.0, "rider should continue rolling smoothly on skis");
    }

    #[test]
    fn fallen_rider_ignores_controls_and_stops_cleanly() {
        let ground = slope_deg(15.0, 0.0, [0.0; 3]);
        let mut r = Rider::new(Sport::Wing, 0.0, ground(0.0, 0.0).height, 0.0);
        r.wing = 1.0;
        r.vz = 10.0;
        r.fallen = true;

        step_many(
            &mut r,
            120 * 4,
            Input { turn: 1.0, lean: 1.0, jump: true },
            &ground,
        );

        assert!(r.fallen);
        assert!(r.grounded);
        assert_eq!(r.wing, 0.0, "wing should deflate after fall");
        assert_eq!(r.speed(), 0.0, "fallen rider should slide to a stop");
        assert!(r.x.is_finite() && r.y.is_finite() && r.z.is_finite());
    }
}
