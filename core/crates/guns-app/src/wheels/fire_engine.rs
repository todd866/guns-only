//! The lime-yellow three-axle fire engine: variable water weight (12 t empty, 21 t full),
//! half-hertz tank slosh physics, turning red/blue lamps, articulated roof cannon, and
//! tandem rear wheel layout.

use guns_core::math::{G0, PI, TAU, sin_cos};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3, v3};
use guns_flight::car::Car;
use guns_render::guns_life::{Body, Shape};

/// Water tank capacity, litres.
pub const TANK_LITRES: f64 = 4_000.0;
/// Empty fire engine mass, kg (matches `makes::FIRE_ENGINE.weight`).
pub const EMPTY_MASS: f64 = 12_000.0;
/// Full fire engine mass, kg.
pub const FULL_MASS: f64 = 21_000.0;
/// Extra carried mass when full, kg.
pub const EXTRA_FULL: f64 = FULL_MASS - EMPTY_MASS;
/// High-visibility Alaskan lime-yellow apparatus paint (linear RGB).
pub const LIME_YELLOW: [f32; 3] = [0.58, 0.78, 0.04];

/// Natural slosh frequency of the baffled tank, Hz (~0.5 Hz).
pub const SLOSH_HZ: f64 = 0.50;
const SLOSH_OMEGA: f64 = TAU * SLOSH_HZ;
const SLOSH_ZETA: f64 = 0.16;
/// Tank internal half-extents (lateral X, longitudinal Z), metres.
const TANK_HALF_X: f64 = 0.85;
const TANK_HALF_Z: f64 = 1.55;
/// Tank centre in the engine's floor frame: right, up, ahead (metres).
const TANK_AT: [f64; 3] = [0.0, 1.92, -1.05];

/// Roof deck cannon base and trunnion pivot in the engine's floor frame.
pub const CANNON_BASE: [f64; 3] = [0.0, 2.92, 0.56];
pub const CANNON_PIVOT: [f64; 3] = [0.0, 3.36, 0.56];
pub const CANNON_NOZZLE_LEN: f64 = 1.18;

/// Tandem rear axle Z offsets (metres from CG; average is -2.025 = -FIRE_ENGINE.back).
pub const REAR_AXLES: [f64; 2] = [-1.35, -2.70];

/// Live mechanical & water-tank state for a fire engine.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    /// Water currently in the tank, litres (0..4,000).
    pub litres: f64,
    /// Water centre-of-mass displacement in body frame `[x_right, z_forward]`, metres.
    pub slosh_pos: [f64; 2],
    /// Water centre-of-mass velocity in body frame, m/s.
    pub slosh_vel: [f64; 2],
    last_vel: V3,
    has_vel: bool,
    /// Roof cannon yaw relative to truck forward, radians (+ right).
    pub cannon_yaw: f64,
    /// Roof cannon elevation above truck roof plane, radians (+ up).
    pub cannon_pitch: f64,
    /// World-frame recoil force applied by the roof cannon on this tick, N.
    pub recoil: V3,
    /// Whether the roof warning lamps are switched on (off when parked at the station).
    pub lamps: bool,
    /// Whether the siren is toggled on.
    pub siren: bool,
    horn_held: f64,
    horn_down: bool,
    siren_before_hold: bool,
    horn_restored: bool,
}

impl Default for Rig {
    fn default() -> Rig {
        Rig {
            litres: TANK_LITRES,
            slosh_pos: [0.0; 2],
            slosh_vel: [0.0; 2],
            last_vel: V3::ZERO,
            has_vel: false,
            cannon_yaw: 0.0,
            cannon_pitch: 0.12,
            recoil: V3::ZERO,
            lamps: false,
            siren: false,
            horn_held: 0.0,
            horn_down: false,
            siren_before_hold: false,
            horn_restored: false,
        }
    }
}

impl Rig {
    /// Tank fill fraction, 0 (empty) to 1 (full).
    pub fn fill(&self) -> f64 {
        (self.litres / TANK_LITRES).clamp(0.0, 1.0)
    }

    /// Total current mass of the fire engine, kg (12,000 empty .. 21,000 full).
    pub fn mass(&self) -> f64 {
        EMPTY_MASS + EXTRA_FULL * self.fill()
    }

    /// Share of the tank water that surges freely: 0 when empty, peaks at half full, reduced when topped up.
    pub fn slosh_share(fill: f64) -> f64 {
        let f = fill.clamp(0.0, 1.0);
        (4.0 * f * (1.0 - f) * 0.78 + f * 0.22).clamp(0.0, 1.0)
    }

    /// World position of the roof cannon nozzle tip and its aim unit vector.
    pub fn cannon_nozzle(&self, floor: V3, att: Quat) -> (V3, V3) {
        let pivot = floor + att.rotate(v3(CANNON_PIVOT[0], CANNON_PIVOT[1], CANNON_PIVOT[2]));
        let (sy, cy) = sin_cos(self.cannon_yaw);
        let (sp, cp) = sin_cos(self.cannon_pitch);
        let local_aim = v3(sy * cp, sp, cy * cp);
        let aim = att.rotate(local_aim).unit_or(att.forward());
        (pivot + aim * CANNON_NOZZLE_LEN, aim)
    }

    /// Horn button on the fire engine: a quick press toggles the siren on/off;
    /// holding the button (> 0.30 s) restores the previous siren state and sounds the air horn while held.
    pub fn read_horn(&mut self, input: &guns_core::DeviceInput, dt: f64) -> bool {
        use guns_core::{button, key};
        let pressed = input.pressed & button::X != 0 || input.keys_pressed & key::H != 0;
        let held = input.buttons & button::X != 0 || input.keys & key::H != 0;
        if pressed {
            self.siren_before_hold = self.siren;
            self.siren = !self.siren;
            if self.siren {
                self.lamps = true;
            }
            self.horn_down = held;
            self.horn_held = 0.0;
            self.horn_restored = false;
            return false;
        }
        if held {
            if !self.horn_down {
                self.siren_before_hold = self.siren;
                self.horn_down = true;
                self.horn_held = 0.0;
                self.horn_restored = false;
            }
            self.horn_held += dt;
            if self.horn_held >= 0.30 {
                if !self.horn_restored {
                    self.siren = self.siren_before_hold;
                    self.horn_restored = true;
                }
                return true;
            }
            return false;
        }
        self.horn_down = false;
        self.horn_held = 0.0;
        self.horn_restored = false;
        false
    }

    /// Reset velocity tracking after teleporting or spawning the engine.
    pub fn reset_motion(&mut self, vel: V3) {
        self.slosh_pos = [0.0; 2];
        self.slosh_vel = [0.0; 2];
        self.last_vel = vel;
        self.has_vel = true;
        self.recoil = V3::ZERO;
    }

    /// Advance the tank mass, half-hertz slosh oscillator, and apply slosh + cannon recoil to `car`.
    pub fn step(&mut self, car: &mut Car) {
        let fill = self.fill();
        car.extra_mass = EXTRA_FULL * fill;

        let accel_world = if self.has_vel {
            ((car.vel - self.last_vel) * (1.0 / DT)).clamp_length(28.0)
        } else {
            V3::ZERO
        };
        self.last_vel = car.vel;
        self.has_vel = true;

        let a_body = car.att.unrotate(accel_world);
        let g_body = car.att.unrotate(V3::UP * -G0);

        let omega_sq = SLOSH_OMEGA * SLOSH_OMEGA;
        let damp = 2.0 * SLOSH_ZETA * SLOSH_OMEGA;
        let drives = [-a_body.x + g_body.x, -a_body.z + g_body.z];
        let limits = [TANK_HALF_X, TANK_HALF_Z];

        for axis in 0..2 {
            let acc = drives[axis] - omega_sq * self.slosh_pos[axis] - damp * self.slosh_vel[axis];
            self.slosh_vel[axis] += acc * DT;
            self.slosh_pos[axis] += self.slosh_vel[axis] * DT;
            if self.slosh_pos[axis].abs() > limits[axis] {
                self.slosh_pos[axis] = self.slosh_pos[axis].clamp(-limits[axis], limits[axis]);
                self.slosh_vel[axis] *= -0.25;
            }
        }

        let m_slosh = TANK_LITRES * Self::slosh_share(fill);
        let slosh_body = v3(
            m_slosh * (omega_sq * self.slosh_pos[0] + damp * self.slosh_vel[0]),
            0.0,
            m_slosh * (omega_sq * self.slosh_pos[1] + damp * self.slosh_vel[1]),
        )
        .clamp_length(26_000.0);
        let slosh_world = car.att.rotate(slosh_body);
        let tank_world = car.place(TANK_AT[0], TANK_AT[1], TANK_AT[2]);
        let cannon_world = car.place(CANNON_PIVOT[0], CANNON_PIVOT[1], CANNON_PIVOT[2]);

        let recoil = std::mem::take(&mut self.recoil);
        let total = slosh_world + recoil;
        if total.length_sq() > 1.0 {
            let sm = slosh_world.length();
            let rm = recoil.length();
            let at = if sm + rm > 1e-6 {
                (tank_world * sm + cannon_world * rm) * (1.0 / (sm + rm))
            } else {
                tank_world
            };
            car.pulled = Some((total, at));
        } else {
            car.pulled = None;
        }
    }
}

/// Append the fire engine's roof warning lamps (turning red/blue), articulated roof cannon,
/// and the extra tandem rear axle wheels onto `all`.
pub(super) fn draw_parts(all: &mut Vec<Body>, p: &super::Pose, radius: f64, rig: &Rig, time: f64) {
    let (floor, att, vel) = (p.floor, p.att, p.vel);
    let (wheels, loads, clearance) = (&p.wheels, &p.loads, &p.clearance);
    let place = |x: f64, y: f64, z: f64| floor + att.rotate(v3(x, y, z));
    let body = |shape, at: V3, turn: Quat, pose: [f32; 4]| Body {
        shape,
        at,
        turn,
        scale: 1.0,
        tint: [1.0; 3],
        pose,
        vel,
    };

    // Turning red & blue roof beacons (front cab lightbar ends + rear roof corners)
    let spin = if rig.lamps { time * 9.5 } else { 0.0 };
    let lit = if rig.lamps { 0.95f32 } else { 0.0 };
    for (shape, x, y, z, phase) in [
        (Shape::FireBeaconRed, -0.82, 3.07, 3.05, 0.0),
        (Shape::FireBeaconBlue, 0.82, 3.07, 3.05, PI * 0.5),
        (Shape::FireBeaconBlue, -0.96, 2.90, -4.32, PI * 0.25),
        (Shape::FireBeaconRed, 0.96, 2.90, -4.32, PI * 0.75),
    ] {
        let turn = att * Quat::from_axis_angle(V3::UP, spin + phase);
        all.push(body(shape, place(x, y, z), turn, [0.0, 0.0, 0.0, lit]));
    }

    // Articulated roof deck cannon: yaw base + elevating barrel
    let yaw_q = att * Quat::from_axis_angle(V3::UP, rig.cannon_yaw);
    let barrel_q = yaw_q * Quat::from_axis_angle(V3::RIGHT, -rig.cannon_pitch);
    all.push(body(
        Shape::FireCannonBase,
        place(CANNON_BASE[0], CANNON_BASE[1], CANNON_BASE[2]),
        yaw_q,
        [0.0; 4],
    ));
    all.push(body(
        Shape::FireCannonBarrel,
        place(CANNON_PIVOT[0], CANNON_PIVOT[1], CANNON_PIVOT[2]),
        barrel_q,
        [0.0; 4],
    ));

    // Three axles: front pair (indices 0, 1) plus tandem rear axles (middle -1.35, rear -2.70)
    // drawn from the rear suspension contact pair (indices 2, 3).
    let rear_mid_z = 0.5 * (REAR_AXLES[0] + REAR_AXLES[1]);
    for i in 0..4 {
        let left = i % 2 == 0;
        let (at, turned, rolled) = wheels[i];
        let hub = att * Quat::from_axis_angle(V3::UP, turned);
        let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
        let unroll = if left { rolled } else { -rolled };
        let turn = outer * Quat::from_axis_angle(V3::RIGHT, -unroll);
        let weight = (loads[i] / 450.0).clamp(0.0, 1.0);
        let pose = [unroll as f32, weight as f32, 0.0, clearance[i] as f32];
        if i < 2 {
            all.push(Body {
                shape: Shape::TrailWheel,
                at,
                turn,
                scale: radius as f32,
                tint: [1.0; 3],
                pose,
                vel,
            });
        } else {
            // Split the rear bogie contact into the two real tandem axles at -1.35 and -2.70
            for &axle_z in &REAR_AXLES {
                let dz = axle_z - rear_mid_z;
                let wheel_at = at + att.forward() * dz;
                all.push(Body {
                    shape: Shape::TrailWheel,
                    at: wheel_at,
                    turn,
                    scale: radius as f32,
                    tint: [1.0; 3],
                    pose,
                    vel,
                });
            }
        }
    }
}

impl super::Wheels {
    /// Fleet index of a parked fire engine right beside `seat`'s stopped vehicle, if any.
    pub(super) fn beside_fire_engine(&self, seat: usize) -> Option<usize> {
        if self.jet_for(seat).is_some() {
            return None;
        }
        let world = self.world.as_ref()?;
        let (which, car) = if seat == 0 {
            (self.which, &self.car)
        } else {
            let c = self.companion()?;
            if c.person().is_some() {
                return None;
            }
            (c.which, &c.car)
        };
        if which == super::Which::FireEngine || car.vel.length() >= 0.6 {
            return None;
        }
        world
            .fleet
            .iter()
            .enumerate()
            .filter(|(_, p)| p.which == super::Which::FireEngine)
            .map(|(i, p)| (i, (p.car.pos - car.pos).length_sq()))
            .filter(|&(_, d)| d < 81.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Drive up alongside the parked fire engine at the station and swap straight into it.
    pub(crate) fn take_fire_engine(
        &mut self,
        seat: usize,
        land: &dyn crate::land::Land,
        input: &guns_core::DeviceInput,
    ) -> bool {
        let Some(i) = self.beside_fire_engine(seat) else {
            return false;
        };
        self.board(seat, super::Target::Fleet(i), land, input);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_flight::car::makes::FIRE_ENGINE;
    use guns_flight::car::{Footing, Pedals};

    #[test]
    fn full_engine_is_21_tonnes_empty_is_12_and_full_stops_longer() {
        let flat = |_, _| Footing::paved(0.0, V3::UP);
        let stop_distance = |litres: f64| {
            let mut car = Car::new(&FIRE_ENGINE, [0.0, 0.0], 0.0, 0.0);
            let mut rig = Rig { litres, ..Default::default() };
            car.vel = V3::FORWARD * 20.0;
            rig.reset_motion(car.vel);
            let start_z = car.pos.z;
            for _ in 0..120 * 12 {
                rig.step(&mut car);
                car.step(&Pedals { brake: 1.0, ..Default::default() }, &flat);
                if car.speed() <= 0.1 {
                    break;
                }
            }
            (rig.mass(), car.pos.z - start_z)
        };
        let (empty_m, empty_d) = stop_distance(0.0);
        let (full_m, full_d) = stop_distance(TANK_LITRES);
        assert!((empty_m - 12_000.0).abs() < 1.0, "empty {empty_m}");
        assert!((full_m - 21_000.0).abs() < 1.0, "full {full_m}");
        assert!(full_d > empty_d + 3.5, "full {full_d:.1} m vs empty {empty_d:.1} m");
        assert!(full_d > 34.0, "21 t fire engine should be heavy to stop, stopped in {full_d:.1} m");
    }

    #[test]
    fn fire_engine_draws_three_axles_red_blue_lamps_and_roof_cannon() {
        let w = crate::wheels::Wheels::at(crate::wheels::Which::FireEngine, [0.0, 0.0], 0.0, &crate::Plain);
        let parts = w.exterior();
        let wheels = parts.iter().filter(|b| b.shape == Shape::TrailWheel).count();
        assert_eq!(wheels, 6, "fire engine must have 3 axles (6 wheels), got {wheels}");
        assert!(parts.iter().any(|b| b.shape == Shape::FireBeaconRed));
        assert!(parts.iter().any(|b| b.shape == Shape::FireBeaconBlue));
        assert!(parts.iter().any(|b| b.shape == Shape::FireCannonBase));
        assert!(parts.iter().any(|b| b.shape == Shape::FireCannonBarrel));
        assert!(parts.iter().any(|b| b.shape == Shape::FireEngineGlass));
    }

    #[test]
    fn water_slosh_peaks_at_half_full_oscillates_at_half_hertz_and_leans_in_bends() {
        // Peak at half full
        let s_empty = Rig::slosh_share(0.0);
        let s_half = Rig::slosh_share(0.5);
        let s_full = Rig::slosh_share(1.0);
        assert_eq!(s_empty, 0.0);
        assert!(s_half > s_full * 2.5, "half {s_half} vs full {s_full}");

        // Oscillates at ~0.5 Hz (period ~2.0 s) after a braking pulse
        let flat = |_, _| Footing::paved(0.0, V3::UP);
        let mut car = Car::new(&FIRE_ENGINE, [0.0, 0.0], 0.0, 0.0);
        let mut rig = Rig { litres: TANK_LITRES * 0.5, ..Default::default() };
        car.vel = V3::FORWARD * 14.0;
        rig.reset_motion(car.vel);
        let mut max_forward_push = 0.0f64;
        for _ in 0..120 {
            rig.step(&mut car);
            if let Some((f, _)) = car.pulled {
                max_forward_push = max_forward_push.max(f.dot(car.att.forward()));
            }
            car.step(&Pedals { brake: 1.0, ..Default::default() }, &flat);
        }
        assert!(max_forward_push > 4_000.0, "braking slosh should push forward, got {max_forward_push:.0} N");

        // Free ring-down zero crossings at rest give ~0.5 Hz
        let mut crossings = Vec::new();
        let mut prev = rig.slosh_pos[1];
        for tick in 1..=120 * 6 {
            rig.step(&mut car);
            car.step(&Pedals { handbrake: true, brake: 1.0, ..Default::default() }, &flat);
            let now = rig.slosh_pos[1];
            if prev * now < 0.0 {
                crossings.push(f64::from(tick) * DT);
            }
            prev = now;
        }
        assert!(crossings.len() >= 3, "expected >=3 half-cycles, got {crossings:?}");
        let period = crossings[2] - crossings[0];
        assert!((1.6..2.5).contains(&period), "expected ~2.0 s period (0.5 Hz), got {period:.2} s");

        // Turning leans the half-full truck noticeably more than an empty truck
        let corner_roll = |litres: f64| {
            let mut c = Car::new(&FIRE_ENGINE, [0.0, 0.0], 0.0, 0.0);
            let mut r = Rig { litres, ..Default::default() };
            c.vel = V3::FORWARD * 16.0;
            r.reset_motion(c.vel);
            let mut peak_lean = 0.0f64;
            for _ in 0..180 {
                r.step(&mut c);
                c.step(&Pedals { go: 0.4, steer: -0.8, ..Default::default() }, &flat);
                peak_lean = peak_lean.max(c.att.up().dot(V3::RIGHT).abs());
            }
            peak_lean
        };
        let lean_empty = corner_roll(0.0);
        let lean_half = corner_roll(TANK_LITRES * 0.5);
        assert!(lean_half > lean_empty * 1.25, "half-full lean {lean_half:.4} should exceed empty {lean_empty:.4}");
    }
}
