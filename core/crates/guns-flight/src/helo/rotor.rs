//! The main rotor: sixty pieces of blade round the disc, the way the disc leans, and the air it moves.

use super::data::main::*;
use guns_core::math::{G0, PI, TAU, atan2, exp, lag, lerp, sin, sin_cos, smoothstep, sq};
use guns_core::{V3, v3};

/// Pieces round the disc and along a blade.
const ROUND: usize = 12;
const ALONG: usize = 6;
/// Blades begin here, as a share of the radius.
const ROOT: f64 = 0.2;

/// How blade pitch goes round the disc, radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swash {
    pub collective: f64,
    /// Less pitch on the right-hand side, which tips the disc forward a quarter turn later.
    pub forward: f64,
    /// Less pitch at the tail, which tips it right.
    pub right: f64,
}

/// What the rest of the aircraft does to the rotor, in the mast's axes: X right, Y along the mast, Z forward.
#[derive(Clone, Copy, Debug)]
pub struct Meets {
    /// Hub velocity through the air.
    pub velocity: V3,
    /// Roll right, pitch up and yaw right, rad/s.
    pub rates: V3,
    pub density: f64,
    pub sound: f64,
    /// Height of the hub above whatever is under it.
    pub above: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rotor {
    pub make: &'static super::data::Make,
    pub omega: f64,
    /// Angle the blades have turned, 0 with one over the tail.
    pub turn: f64,
    /// Upward angle common to all blades, then how far the disc leans forward and left, radians.
    pub cone: f64,
    pub forward: f64,
    pub left: f64,
    /// Air drawn down through the disc, m/s.
    pub inflow: f64,

    pub thrust: f64,
    /// What it takes to turn it, N m. Below zero the air is driving it.
    pub torque: f64,
    /// Share of the retreating side past its stall, 0..1.
    pub stall: f64,
    /// How far into its own wake it is sinking, 0..1.
    pub ring: f64,
}

/// Force on the hub and moment about it, mast axes; moments are roll right, pitch up and yaw right.
#[derive(Clone, Copy, Debug, Default)]
pub struct Load {
    pub force: V3,
    pub moment: V3,
}

impl Rotor {
    /// Spinning at full speed and carrying `weight` in still air.
    pub fn hovering(weight: f64, density: f64) -> Rotor {
        Self::for_make(&super::data::UTILITY, weight, density)
    }

    pub(super) fn for_make(make: &'static super::data::Make, weight: f64, density: f64) -> Rotor {
        let inflow = (weight / (2.0 * density * (PI * make.radius * make.radius))).sqrt() * SPREAD;
        Rotor { make, omega: make.omega, inflow, thrust: weight, cone: 0.05, ..Default::default() }
    }

    /// Speed of the air pushed down through a hovering disc, m/s, for the thrust it has.
    pub fn hover_inflow(&self, density: f64) -> f64 {
        (self.thrust.max(0.05 * 60_000.0) / (2.0 * density * (PI * self.make.radius * self.make.radius))).sqrt()
    }

    pub fn step(&mut self, swash: &Swash, m: &Meets, dt: f64) -> Load {
        let omega = self.omega.max(0.5);
        let tip = omega * self.make.radius;
        let across = (sq(m.velocity.x) + sq(m.velocity.z)).sqrt();
        let mu = across / tip;
        let flow = self.across_disc(m.velocity, mu);

        let [mut up, mut right, mut ahead, mut torque] = [0.0; 4];
        let [mut m0, mut mc, mut ms] = [0.0; 3];
        let (mut stalled, mut retreating) = (0.0, 0.0);
        let width = self.make.radius * (1.0 - ROOT) / ALONG as f64;
        for k in 0..ROUND {
            let (s, c) = sin_cos(TAU * k as f64 / ROUND as f64);
            // Outward along the blade is (s, -c) in right and forward, and it moves toward (c, s).
            let out = m.velocity.x * s - m.velocity.z * c;
            let along = m.velocity.x * c + m.velocity.z * s;
            let flap = self.cone + self.forward * c + self.left * s;
            let pitch = swash.collective - swash.right * c - swash.forward * s;
            let rise = omega * (self.left * c - self.forward * s) - m.rates.y * c - m.rates.x * s;
            for i in 0..ALONG {
                let r = self.make.radius * ROOT + width * (i as f64 + 0.5);
                let x = r / self.make.radius;
                let ut = (omega - m.rates.z) * r + along;
                let up_through = m.velocity.y - out * flap + rise * r;
                let un = up_through + self.inflow * (1.0 + flow.0 * x * c + flow.1 * x * s);
                let speed = (ut * ut + un * un).sqrt().max(1.0);
                let phi = atan2(un, ut.abs().max(1.0));
                let blade = pitch + twist(x);
                let alpha = if ut >= 0.0 { blade - phi } else { -blade - phi };
                let (cl, cd, past) = section(alpha, speed / m.sound);
                let q = 0.5 * m.density * speed * speed * self.make.chord * width;
                let kept = if i == ALONG - 1 { 1.0 - (1.0 - TIP_LOSS) * self.make.radius / width } else { 1.0 };
                let (sp, cp) = (un / speed, ut.abs() / speed);
                let (lift, drag) = (q * cl * kept, q * cd);
                let normal = lift * cp - drag * sp;
                let back = (lift * sp + drag * cp) * if ut >= 0.0 { 1.0 } else { -1.0 };
                up += normal;
                right += -normal * flap * s - back * c;
                ahead += normal * flap * c - back * s;
                torque += back * r;
                let lever = normal * (r - HINGE);
                m0 += lever;
                mc += 2.0 * lever * c;
                ms += 2.0 * lever * s;
                if s < -0.3 && i >= 2 {
                    retreating += 1.0;
                    stalled += past;
                }
            }
        }
        let share = 1.0 / ROUND as f64;
        let all = self.make.blades * share;
        self.thrust = up * all;
        self.torque = torque * all;
        self.stall = stalled / retreating;

        self.lean(m, [m0, mc, ms].map(|v| v * share / (self.make.flap_inertia * omega * omega)), omega, dt);
        self.breathe(m, across, dt);
        self.turn = (self.turn + omega * dt) % TAU;

        // The hinges stand out from the mast, so a leaning disc also bends it over.
        let stiff = 0.5 * self.make.blades * self.make.flap_moment * HINGE * omega * omega;
        Load {
            force: v3(right * all, self.thrust, ahead * all),
            // It turns anticlockwise, so the body is pushed round to the right.
            moment: v3(-stiff * self.left, -stiff * self.forward, self.torque),
        }
    }

    /// The disc answers a change in about a tenth of a second, a quarter of a turn round from where the
    /// change is made. The faster wobble that blades also have is left out.
    fn lean(&mut self, m: &Meets, [m0, mc, ms]: [f64; 3], omega: f64, dt: f64) {
        let spring = 1.5 * HINGE / (self.make.radius - HINGE);
        let sag = self.make.flap_moment * G0 / (self.make.flap_inertia * omega * omega);
        self.cone += ((m0 - sag) / (1.0 + spring) - self.cone) * lag(dt, 0.06);
        let damp = m.density * SLOPE * self.make.chord * sq(sq(self.make.radius)) / self.make.flap_inertia / 8.0;
        let c = mc + 2.0 * m.rates.x / omega - spring * self.forward;
        let s = ms - 2.0 * m.rates.y / omega - spring * self.left;
        let part = omega * dt / (damp * damp + 4.0);
        // Stops keep the blades off the body when the rotor is slow.
        let stop = lerp(0.05, 0.35, smoothstep(omega / self.make.omega, 0.35, 0.75));
        self.forward = (self.forward + (damp * c - 2.0 * s) * part).clamp(-stop, stop);
        self.left = (self.left + (2.0 * c + damp * s) * part).clamp(-stop, stop);
        self.cone = self.cone.clamp(-0.05, 0.25);
    }

    /// Air takes a moment to get moving through the disc.
    fn breathe(&mut self, m: &Meets, across: f64, dt: f64) {
        let hover = (self.thrust.abs() / (2.0 * m.density * (PI * self.make.radius * self.make.radius))).sqrt();
        // The ground holds the air back, less so once the wake trails behind.
        let near = self.make.radius / (4.0 * m.above.max(0.35 * self.make.radius));
        let cushion = near * near / (1.0 + sq(across / hover.max(3.0)));
        let sinking = -m.velocity.y / hover.max(3.0);
        let target = steady(self.thrust, hover, m.velocity.y, across) * (1.0 - cushion);
        self.ring = smoothstep(sinking, 0.45, 0.9) * (1.0 - smoothstep(sinking, 1.5, 1.95)) * (1.0 - smoothstep(across / hover.max(3.0), 0.5, 1.0));
        let through = (sq(across) + sq(m.velocity.y + self.inflow)).sqrt().max(0.4 * hover).max(3.0);
        self.inflow += (target - self.inflow) * lag(dt, 0.42 * self.make.radius / (2.0 * through));
    }

    /// How the inflow grows toward the tail, and to the side, once the disc moves edgeways. The change
    /// from none to a lot between 10 and 30 knots is what shakes and rolls a helicopter there.
    fn across_disc(&self, v: V3, mu: f64) -> (f64, f64) {
        let across = (sq(v.x) + sq(v.z)).sqrt();
        let skew = atan2(across, (v.y + self.inflow).max(0.1));
        let (s, c) = sin_cos(skew.min(1.5));
        if s < 1e-3 {
            return (0.0, 0.0);
        }
        // Drees.
        let k = 4.0 / 3.0 * ((1.0 - c - 1.8 * mu * mu) / s).clamp(0.0, 1.0);
        // Toward the tail when going forward; the same rule for any direction.
        (k * v.z / across, -k * v.x / across)
    }
}

/// Lift for each radian, and how much more air a real disc has to move than an ideal one, which grows
/// as blades meet each other's wakes unevenly. Surrogates, set by the power measured in level flight.
const SLOPE: f64 = 5.9;
const SPREAD: f64 = 1.16;

/// Inflow once it has settled. `climb` is the hub's speed along the mast.
fn steady(thrust: f64, hover: f64, climb: f64, across: f64) -> f64 {
    if hover < 0.3 {
        return 0.0;
    }
    let (x, y) = (climb / hover, across / hover);
    // Momentum theory: v (sqrt(y2 + (x + v)2)) = 1, by Newton from above.
    let moving = |x: f64| {
        let mut v: f64 = 1.0;
        for _ in 0..6 {
            let through = (y * y + sq(x + v)).sqrt().max(1e-3);
            let f = v * through - 1.0;
            let slope = through + v * (x + v) / through;
            v = (v - f / slope.max(0.4)).clamp(0.02, 4.0);
        }
        v
    };
    let v = if x >= 0.0 {
        moving(x)
    } else {
        // Sinking into its own wake no such theory holds. Straight down, use Leishman's curve through
        // measurements, and the windmill's answer below it; moving on, go over to momentum theory.
        let down = if x > -2.0 { 1.0 + x * (-1.125 + x * (-1.372 + x * (-1.718 - 0.655 * x))) } else { -0.5 * x - (0.25 * x * x - 1.0).max(0.0).sqrt() };
        let away = smoothstep(y, 0.6, 1.6);
        lerp(down, if away > 0.0 { moving(x) } else { 0.0 }, away)
    };
    let uneven = SPREAD + 0.9 * smoothstep(y, 2.0, 7.0);
    v * hover * uneven * if thrust < 0.0 { -1.0 } else { 1.0 }
}

pub fn twist(x: f64) -> f64 {
    let at = (x * 20.0).clamp(0.0, 19.999);
    let i = at as usize;
    lerp(TWIST[i], TWIST[i + 1], at - i as f64) * (PI / 180.0)
}

/// Lift and drag of the blade's section, and how far past its stall it is. It follows the general form of
/// thin cambered sections; the numbers are surrogates.
fn section(alpha: f64, mach: f64) -> (f64, f64, f64) {
    let a = alpha.clamp(-PI, PI);
    let m = mach.min(0.9);
    let press = 1.0 / (1.0 - m * m).max(0.36).sqrt();
    let most = lerp(1.50, 0.85, smoothstep(m, 0.40, 0.85));
    let least = -0.8 * most;
    let line = SLOPE * press * (a + 0.012);
    let over = if line > 0.0 { line / most } else { line / least };
    let past = smoothstep(over, 1.05, 1.9);
    let (s, c) = sin_cos(a);
    let flat = 1.9 * s * c;
    // Rounds off toward its greatest lift.
    let bend = |x: f64| if x < 0.8 { x } else { 1.0 - 0.2 * exp(-(x - 0.8) / 0.2) };
    let held = bend(over) * if line > 0.0 { most } else { least };
    let cl = lerp(held, flat, past);
    let drag_rise = (m - (0.80 - 0.10 * cl.abs())).max(0.0);
    let cd = 0.0092 + 0.0085 * cl * cl + 12.0 * drag_rise * drag_rise;
    (cl, lerp(cd, 0.02 + 1.9 * s * s, past), past)
}

/// Shaking from a stalled retreating side or from its own wake, -1..1, never twice the same but always
/// the same for the same flight.
pub fn shake(turn_total: f64, k: f64) -> f64 {
    0.5 * sin(turn_total * 0.31 + k) + 0.3 * sin(turn_total * 0.83 + 2.1 * k) + 0.2 * sin(turn_total * 1.7 + 0.7 * k)
}
