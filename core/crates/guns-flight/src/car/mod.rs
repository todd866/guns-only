//! Something on four wheels: springs, tyres that grip and then slide, and a body that leans on them.
//!
//! Each wheel stands on a spring at its corner. Under it is a patch of rubber with so much grip to spend, on turning and
//! on going or stopping together. Spend more than there is and it slides, with a little less than it had. All that a car
//! does comes from that. The numbers of each vehicle are in makes.rs.

mod collision;
mod gearbox;
pub use gearbox::REDLINE as RALLY_REDLINE;
pub mod makes;
pub mod sled;
pub mod tow;

pub use makes::Make;

use guns_core::math::{G0, approach, atan, atan2, cos, sin, smoothstep, sq, tan};
use guns_core::{DT, Quat, V3, v3};

// Project the vertical gap along the suspension. On a plane, the result
// is independent of the initial probe length (lean/Tread.lean).
fn plane_length(probe: f64, gap: f64, vertical: f64, alignment: f64) -> f64 {
    probe + gap * vertical / alignment
}

// Ignore brief unloading over washboard gravel (Tread.lean).
fn clear_of_road(gap: f64) -> bool { gap > 0.025 }

// Keep the greatest gap on each flight. A gap above 18 cm holds
// the bypass shut for the first part of the landing. Bleed it off on
// contact even when a bank keeps one corner compressed (Tread.lean).
fn landing_gap(previous: f64, gap: f64) -> f64 {
    if gap >= 0. { previous.max(gap).min(0.28) } else { (previous - 0.96*STEP).max(0.) }
}

// Effective shaft speed after the valves bleed high-speed motion.
// Small bumps use the free middle of the stroke. Leave the body motion
// at low speed alone and close both ports ahead of the bump stop.
fn damper_speed(speed: f64, stroke: f64, relief: [f64;2], gap: f64) -> f64 {
    let open = (1. - smoothstep(gap, 0.025, 0.18)) * (1. - smoothstep(stroke, 0.50, 0.70));
    let compression = relief[0] * (0.24 + 0.76*smoothstep(stroke, 0.04, 0.23));
    speed - open * compression * (speed - 0.45).max(0.) + open * relief[1] * (-speed - 0.85).max(0.)
}

#[test]
fn damper_valves_never_drive_the_suspension() {
    for make in [&makes::RALLY, &makes::BUGGY] {
        for gap in [0., 0.025, 0.05, 0.12, 0.18, 0.28] {
            for stroke in [0., 0.04, 0.15, 0.23, 0.40, 0.50, 0.62, 0.70, 1., 1.2] {
                let mut last = f64::NEG_INFINITY;
                for i in -240..=240 {
                    let speed = f64::from(i) / 20.;
                    let shaft = damper_speed(speed, stroke, make.relief, gap);
                    assert!(shaft > last && shaft*speed >= 0. && shaft.abs() <= speed.abs());
                    if (-0.85..=0.45).contains(&speed) || gap >= 0.18 || stroke >= 0.70 {
                        assert_eq!(shaft, speed);
                    }
                    last = shaft;
                }
            }
        }
    }
}

// Give the tyre some compliance above 22 rad/s. Each mode contributes
// at most 11 times its amplitude in m/s in either direction (Tread.lean).
fn ripple(phase: f64, rate: f64) -> (f64, f64) {
    let gain = 484. / (484. + sq(rate));
    (gain * sin(phase), gain * rate * cos(phase))
}

// Use the same tyre response for spring travel and damper velocity.
// The underlying fine texture remains a static height displacement.
fn washboard(p: V3, motion: V3, rough: f64, coarse: f64) -> (f64, f64) {
    let [[ax,az],[bx,bz]] = guns_core::WASHBOARD;
    let phase = |q: V3| (q.x * ax + q.z * az, q.z * bz + q.x * bx);
    let (a, b) = phase(p);
    if coarse == 0. {
        return (rough * (sin(a) + sin(b)), 0.);
    }
    let (da, db) = phase(motion);
    let (ha, va) = ripple(a, da);
    let (hb, vb) = ripple(b, db);
    let fine = if coarse < 1. { (1. - coarse) * (sin(a) + sin(b)) } else { 0. };
    (rough * (fine + coarse * (ha + hb)), rough * coarse * (va + vb))
}

// Requested overspeed above the rolling tread, in the drive direction.
// Both impulse budgets are non-negative. See Tread.lean.
fn driven_spin(wanted: f64, excess: f64, gain: f64, loss: f64) -> f64 {
    wanted.min(excess + gain).max(excess - loss)
}

// Signed slip along the driven direction. Positive is wheelspin,
// negative is braking. Never spend the same impulse on both.
fn braked_tread(old: f64, loss: f64, requested: f64) -> f64 {
    (old-loss).max(-requested)
}

// Maximum free tread deceleration under the lever, on the ground or in flight.
const LEVER: f64 = 320.;

// Subtract the contact impulse delivered to the chassis before spending
// brake torque. The lever alone may stop a rim but never reverse it.
fn held_rim(old: f64, road: f64, brake: f64) -> f64 {
    approach(old-road,0.,brake)
}

include!("tread_vectors.rs");

// Blend drive and cornering together. The segment between two force
// pairs inside the grip circle stays inside it (lean/Traction.lean).
fn blend_force((x,y): (f64,f64), (u,v): (f64,f64), share: f64) -> (f64,f64) {
    (x + share*(u-x), y + share*(v-y))
}

// Use only the remaining share when brake pressure overlaps drive.
// See coordinatedGrip in lean/Traction.lean.
fn coordination(plough: f64, modulation: f64) -> f64 {
    plough + modulation * (1. - plough)
}

// Exchange tread momentum only through unused longitudinal grip.
// The signed impulse cannot reverse the speed error (Traction.lean).
fn regrip(drive: f64, request: f64, free: f64) -> (f64,f64) {
    let base = drive.clamp(-free,free);
    let bite = request.clamp(-free-base,free-base);
    (base+bite,bite)
}

include!("traction_vectors.rs");

/// What a wheel finds at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    /// Metres above sea level.
    pub height: f64,
    /// Straight out of the ground.
    pub normal: V3,
    /// Share of a wheel's weight that it can push sideways with. Dry concrete is 1.
    pub grip: f64,
    /// Share of a wheel's weight that holds it back as it rolls.
    pub soft: f64,
    /// Height of the bumps, metres.
    pub rough: f64,
}

impl Footing {
    pub fn paved(height: f64, normal: V3) -> Footing {
        Footing { height, normal, grip: 1.0, soft: 0.012, rough: 0.002 }
    }
}

/// What hands and feet ask for, for one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pedals {
    /// -1 left to 1 right.
    pub steer: f64,
    /// 1 is all of the engine, and below nothing all of the brake.
    pub go: f64,
    /// Independent service brake, 0..1. Zero preserves the shared lever.
    pub brake: f64,
    /// From a standstill, backwards.
    pub reverse: bool,
    /// Holds the back wheels still.
    pub handbrake: bool,
}

// Give the brake control of the split progressively. A trace of
// pressure on a verge must not restore all the trimmed drive at once.
fn split_share(pressure: f64) -> f64 {
    (1.-2.*pressure).clamp(0.,1.)
}

fn spin_reserve(drive: f64, delivered: f64, service: f64) -> f64 {
    (drive-delivered-service).max(0.)
}

impl Pedals {
    fn service(&self) -> f64 {
        (-self.go).max(self.brake).clamp(0.,1.)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// How far its spring is pressed, metres.
    pub press: f64,
    /// Newtons on the ground.
    pub load: f64,
    /// Whether the loaded contact patch was on pavement last step.
    pub paved: bool,
    /// Fraction of the loaded tread on loose material, independent of rain.
    pub loose: f64,
    /// Surface grip including the tyre's bite in loose material, before load transfer.
    pub surface_grip: f64,
    /// Radians to the right.
    pub turned: f64,
    /// How far round it has rolled, radians.
    pub rolled: f64,
    /// Signed tread speed in m/s. Persists while the tyre is off the ground.
    pub rim_speed: f64,
    /// Unused distance down the suspension ray beyond full extension,
    /// in metres. A drawing sample only, never a spring force.
    pub clearance: f64,
    /// Peak tyre gap retained by the landing damper, metres.
    pub landing_gap: f64,
    /// Last supporting plane, or zero at full extension.
    pub support: V3,
    /// Recover tread speed after a jump or a moving handbrake lock.
    pub landing: bool,
    /// Share of all its grip that is asked for. Over 1 it slides.
    pub asked: f64,
    /// How fast the rubber goes over the ground, m/s.
    pub slips: f64,
    /// Longitudinal tread speed lost to the service brake, m/s.
    pub brake_slip: f64,
    /// Rolling vibration, 0..1. Read out for haptics only.
    pub vibration: f64,
    /// Lateral deformation of the contact patch, expressed as slip angle in radians.
    pub slip_angle: f64,
    /// Elastic displacement of a braked contact patch in world metres.
    pub shear: V3,
    /// Where it touches.
    pub at: V3,
    /// Tyre force in the last step, N. Used to sense brake pull at the rack.
    pub push: V3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub make: &'static Make,
    /// Its centre of weight.
    pub pos: V3,
    pub att: Quat,
    pub vel: V3,
    /// Radians a second, in the world's axes.
    pub spin: V3,
    /// Front left, front right, back left, back right.
    pub wheels: [Wheel; 4],
    /// Of the front wheels, before the outer one is let off a little.
    pub steer: f64,
    /// How much of the engine is at work, 0..1, in its own time.
    pub push: f64,
    /// Service brake line pressure. Separate from the mechanical handbrake.
    pub pressure: f64,
    /// Usable battery fraction and combustion clutch engagement (plug-in only).
    pub charge: f64,
    pub combustion: f64,
    /// Deceleration from electrical recovery, m/s². Also drives sound and stop lamps.
    pub regen: f64,
    gearbox: Option<gearbox::Gearbox>,
    /// Time left for the driver to carry a handbrake slide on loose ground.
    release: f64,
    /// How hard it was hit in this tick, m/s.
    pub hit: f64,
    /// Newtons that something on a bar pulls with, and where. Set for each tick by whoever tows.
    pub pulled: Option<(V3, V3)>,
    /// Additional carried mass (e.g. water in a fire engine tank), kg. Zero for all ordinary vehicles.
    pub extra_mass: f64,
    /// How it is helped out of a slide, radians a second each second.
    kind: f64,
    pub lean: f64,
}

/// Less grip than this and it is not paved.
pub const LOOSE: f64 = 0.9;
// Effective rotating mass at the contact patch with the clutch slipping.
const TREAD_MASS_SHARE: f64 = 0.011;
const PARTS: usize = 2;
const STEP: f64 = DT / PARTS as f64;

impl Make {
    pub fn mount(&self, i: usize) -> V3 {
        let side = if i.is_multiple_of(2) { -0.5 } else { 0.5 };
        v3(side * self.track, self.hangs() - self.high, if i < 2 { self.front } else { -self.back })
    }
}

// Each axle senses the surface independently of weight transfer. Patches
// on the same asphalt can have very different grip in standing water.
fn split_grip(left: f64, right: f64, loose_left: f64, loose_right: f64) -> f64 {
    // Leave trail braking across two loose ruts to the driver. Fade
    // continuously as the last bit of firm tread leaves the road.
    let firm = 1. - loose_left.min(loose_right);
    firm * ((left-right).abs() * 5.).min(1.)
}

// Per wheel, in newtons. The centre coupling can give the other axle
// only the drive that would spin this one, and only into unused grip.
fn send_drive(donor: f64, receiver: f64, here: f64, there: f64, limit: f64) -> f64 {
    (donor-here).min(there-receiver).clamp(0.,limit)
}

// Same mechanical split in both directions of torque flow. The
// centre coupling can send additional drive but never invent drag
// at a free axle. Quantities here are per wheel (Traction.lean).
fn driveline(force: f64, front: f64) -> [f64;2] {
    [force*(0.5*front),force*(0.5*(1.-front))]
}

// Per wheel. The front axle retains at least 70% of its normal share.
fn rear_bias([front,rear]: [f64;2], fraction: f64) -> [f64;2] {
    let send = front*fraction.clamp(0.,0.30);
    [front-send,rear+send]
}

// Blend two continuous steering responses. With full support, centre
// retains half the normal carry. Both end at the same opposite lock.
fn gravel_unwind(steer: f64, support: f64) -> f64 {
    let turn = smoothstep(steer,0.,0.12);
    turn + support.clamp(0.,1.)*(smoothstep(steer,-0.12,0.12)-turn)
}

// Blend the initial flick with the driver's steady turn. Inputs are
// normalized pedal/contact demand and the fraction of yaw correction
// that can safely be released (Traction.lean).
fn gravel_carry(demand: f64, settling: f64) -> f64 {
    0.64+0.36*demand*settling
}

// When lifting at road speed, allow the driveline to take up the
// change in torque direction. Only the portion of the tick below
// 20% power pays the extra travel. Leave pedal application, crawl
// and firm braking on their ordinary response.
fn release(old: f64, target: f64, speed: f64, brake: f64, step: f64) -> f64 {
    let fast = (old-0.20).clamp(0.,step);
    let ease = smoothstep(speed.abs(),3.,6.)*(1.-smoothstep(brake,0.,0.15));
    let slow = (step-fast)*(1.-0.60*ease);
    approach(old,target,fast+slow)
}

impl Car {
    fn drive_room(&self, w: &Wheel, bias: f64) -> f64 {
        let m = self.make;
        let grip = w.load*w.surface_grip*m.grip*bias;
        let along = self.att.rotate(v3(sin(w.turned),0.,cos(w.turned))).reject(w.support).unit_or(self.att.forward());
        let side = w.push.dot(w.support.cross(along));
        (sq(grip)-sq(side)).max(0.).sqrt().min(m.spins*grip)
    }

    // Snapshot both hubs before advancing either patch. A clutch can
    // only slow the faster shaft. Ordinary cornering runs the outside
    // faster, so never bias solely because the inside tyre is light.
    fn wheel_drive(&self, drive: [f64;2], pedals: &Pedals) -> [f64;4] {
        let [front,rear] = drive;
        let mut out = [front,front,rear,rear];
        let m = self.make;
        if m.locking == [0.;2] || pedals.handbrake || self.pressure >= 0.5 { return out; }
        // On a steep, cambered restart a crawling car needs both
        // tyres to hold the bank. Ramp in as the launch clutch takes up.
        let moving = smoothstep(self.speed().abs(),4.,8.);
        if moving == 0. { return out; }
        for (i,pair) in self.wheels.as_chunks::<2>().0.iter().enumerate() {
            let force = drive[i];
            let loose = pair[0].loose.min(pair[1].loose);
            if force == 0. || loose == 0. || pair.iter().any(|w| w.landing || w.load <= 0.) { continue; }
            let way = force.signum();
            let delta = (pair[0].rim_speed - pair[1].rim_speed)*way;
            let fast = usize::from(delta < 0.);
            let slow = 1-fast;
            let engage = smoothstep(delta.abs(),0.15,1.65) * loose * moving * split_share(self.pressure);
            if engage == 0. { continue; }
            let bias = if i == 0 { 1. } else { m.tail_grip };
            let a = force.abs();
            // Fade before the donor leaves the road. Even at full
            // engagement the clutch alone may only equalise shaft speeds.
            let contact = smoothstep(pair[fast].load/(m.weight*G0),0.,0.055);
            let equalise = 0.5 * TREAD_MASS_SHARE * m.weight * delta.abs() / STEP;
            let limit = (a * m.locking[i] * engage * contact).min(equalise);
            let d = send_drive(a,a,self.drive_room(&pair[fast],bias),self.drive_room(&pair[slow],bias),limit);
            out[2*i+fast] -= way*d;
            out[2*i+slow] += way*d;
        }
        out
    }

    // During a powered gravel slide the centre coupling can send more
    // drive rearwards. Keep total shaft effort unchanged. Return to the
    // normal split as soon as the driver catches it or the tail goes wide.
    fn gravel_drive(&self, drive: [f64;2], pedals: &Pedals) -> [f64;2] {
        if self.gearbox.is_none() || pedals.handbrake || pedals.reverse || pedals.service()>0.
            || drive[0]<=0. || drive[1]<=0. || self.pressure>0. || self.wheels.iter().any(|w| w.landing || w.load<=0.) {
            return drive;
        }
        let loose = self.wheels.iter().map(|w| w.loose).fold(1.,f64::min);
        if loose <= 0. || self.push <= 0.42 { return drive; }
        let grip = self.wheels.iter().map(|w| w.surface_grip);
        let spread = grip.clone().fold(f64::NEG_INFINITY,f64::max) - grip.fold(f64::INFINITY,f64::min);
        let even = 1.-smoothstep(spread,0.02,0.06);
        let speed = self.speed();
        let slip = -self.vel.dot(self.att.right()) / speed.max(4.);
        let turn = smoothstep(pedals.steer*slip.signum(),0.16,0.34);
        let lightest = self.wheels.iter().map(|w| w.load).fold(f64::INFINITY,f64::min);
        let contact = smoothstep(lightest/(self.make.weight*G0),0.02,0.10);
        let flick = smoothstep(self.release,0.,0.18);
        let onset = smoothstep(slip.abs(),0.012,0.095)*(1.-smoothstep(slip.abs(),0.205,0.36));
        let pulled = smoothstep(slip.abs(),0.06,0.17)*(1.-smoothstep(slip.abs(),0.26,0.44));
        let arc = onset*smoothstep(speed,8.,13.)*(1.-flick) + pulled*smoothstep(speed,13.,17.)*flick;
        let power = smoothstep(self.push,0.42,0.90);
        rear_bias(drive,0.30*loose*even*turn*arc*contact*power)
    }

    fn axle_drive(&self, engine: f64, pedals: &Pedals) -> [f64;2] {
        let m = self.make;
        let base = driveline(engine,m.drives_front);
        let share = split_share(self.pressure);
        if engine == 0. || pedals.handbrake || share == 0. || m.tracked || m.drives_front == 0. {
            return base;
        }
        let base = self.gravel_drive(base,pedals);
        let axles = self.wheels.as_chunks::<2>().0;
        let (front,rear) = (&axles[0],&axles[1]);
        let split = |a: &[Wheel;2]| split_grip(a[0].surface_grip,a[1].surface_grip,a[0].loose,a[1].loose);
        let contrast = [split(front),split(rear)];
        let end = |a: &[Wheel;2]| a[0].surface_grip.min(a[1].surface_grip);
        let change = smoothstep((end(front)-end(rear)).abs(),0.06,0.32);
        if change == 0. && contrast == [0.;2] { return base; }
        // Sample both ends before solving any wheel. Fade out as the
        // lightest tyre unloads, or the driver commits to a slide.
        let load = self.wheels.iter().map(|w| w.load).fold(f64::INFINITY,f64::min);
        // Use the actual rack. One press of a digital direction must
        // not switch the whole torque cut off in a single tick.
        let steer = self.steer.abs()*(1.+sq(self.speed()/m.calm))/m.most_turn;
        let trust = share * smoothstep(load/(m.weight*G0),0.02,0.10)
            * (1.-smoothstep(steer,0.18,0.72));
        if trust == 0. || self.wheels.iter().any(|w| w.landing) { return base; }
        let capacity = |a: &[Wheel;2], bias| self.drive_room(&a[0],bias).min(self.drive_room(&a[1],bias));
        let (f,r) = (capacity(front,1.),capacity(rear,m.tail_grip));
        let [a,b] = base.map(f64::abs);
        let transfer = trust*change*(send_drive(a,b,f,r,0.35*a)-send_drive(b,a,r,f,0.35*b));
        // A split across a single axle pulls the nose towards the loose
        // side. Trim both halves equally. Leave some spin and enough pull
        // to get off the verge when one tyre has almost no grip.
        let trim = |drive:f64, cap:f64, split:f64| {
            engine.signum()*(drive-0.42*trust*split*(drive-cap).max(0.))
        };
        [trim(a-transfer,f,contrast[0]),trim(b+transfer,r,contrast[1])]
    }
}

// Limit the rolling component by brake torque before sharing the
// available friction with lateral force. The holding and moving forces
// are blended inside the same grip circle (lean/Traction.lean).
fn patch_limit(x: f64, y: f64, brake: f64, grip: f64) -> (f64,f64) {
    let x = x.clamp(-brake,brake);
    let scale = (grip/(sq(x)+sq(y)).sqrt().max(1e-9)).min(1.);
    (x*scale,y*scale)
}

// A purely velocity-dependent brake needs downhill motion to make force.
// Keep the small elastic displacement of rubber relative to the ground.
// Limit the stored force as well as the delivered force so sliding cannot
// wind up the spring. Steering at rest does not rotate the stored vector.
fn static_patch(shear: &mut V3, tangent: [V3;2], speeds: [f64;2], mass: f64,
                grip: f64, brake: f64, moving: (f64,f64)) -> (f64,f64) {
    let [along,across] = tangent;
    let [roll,slide] = speeds;
    let speed = (sq(roll)+sq(slide)).sqrt();
    let mix = 1. - smoothstep(speed,0.06,0.22);
    if mix == 0. {
        *shear = V3::ZERO;
        return moving
    }
    let stiffness = mass * 2400.;
    let damping = mass * 80.;
    let cap = |x,y| patch_limit(x,y,brake,grip);
    let (x,y) = cap(stiffness*(shear.dot(along)+roll*STEP),
                    stiffness*(shear.dot(across)+slide*STEP));
    *shear = (along*x + across*y) * (mix/stiffness);
    blend_force(moving,cap(-x-damping*roll,-y-damping*slide),mix)
}

impl Wheel {
    fn roll(&mut self, speed: f64, radius: f64) {
        self.rim_speed = speed;
        self.rolled = (self.rolled + speed / radius * STEP) % core::f64::consts::TAU;
    }
}

impl Car {
    /// Standing on its wheels. `height` is the ground's.
    pub fn new(make: &'static Make, at: [f64; 2], heading: f64, height: f64) -> Car {
        let pos = v3(at[0], height + make.high, at[1]);
        let att = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        // A newly loaded car can be drawn before the first suspension sample.
        let wheels = std::array::from_fn(|i| Wheel {
            at: pos + att.rotate(make.mount(i)) - V3::UP * make.hangs(),
            ..Wheel::default()
        });
        Car { make, pos, att, vel: V3::ZERO, spin: V3::ZERO, wheels, steer: 0.0, push: 0.0, pressure: 0.0, charge: 1., combustion: 0., regen: 0.,
            release: 0.,
            gearbox: std::ptr::eq(make,&makes::RALLY).then(gearbox::Gearbox::default),
            hit: 0.0, pulled: None, extra_mass: 0.0, lean: 0., kind: 0.0 }
    }

    /// Under a strong lift the following car needs the same warning
    /// as under hydraulic braking. Fade in across the transition.
    pub fn stop_lamps(&self) -> f64 {
        self.pressure.max(0.25*smoothstep(self.regen,0.8,1.5))
    }

    pub fn electrified(&self) -> bool {
        [ &makes::ODYSSEY, &makes::ARC, &makes::FLUX, &makes::JADE ].iter().any(|m| std::ptr::eq(self.make,*m))
    }

    /// Zero-based forward ratio for the dials and engine sound.
    pub fn gear_index(&self) -> Option<usize> {
        self.gearbox.map(gearbox::Gearbox::index)
    }

    /// Along its own nose, m/s.
    pub fn speed(&self) -> f64 {
        self.vel.dot(self.att.forward())
    }
    /// The middle of it on the ground, for a drawing whose own middle is there.
    pub fn floor(&self) -> V3 {
        self.pos - self.att.up() * self.make.high
    }
    /// Metres right, up from the ground and ahead of the middle, to a place in the world.
    pub fn place(&self, right: f64, up: f64, ahead: f64) -> V3 {
        self.floor() + self.att.rotate(v3(right, up, ahead))
    }

    /// One tick.
    pub fn step(&mut self, pedals: &Pedals, under: &dyn Fn(f64, f64) -> Footing) {
        self.step_on(pedals, &|x, z| {
            let foot = under(x, z);
            (foot, if foot.grip < LOOSE { 1. } else { 0. })
        });
    }

    /// One tick on a mixed surface. The second value is the loose share of the tread.
    pub fn step_on(&mut self, pedals: &Pedals, under: &dyn Fn(f64, f64) -> (Footing, f64)) {
        self.hit = 0.0;
        let m = self.make;
        let speed = self.speed();
        // Quick hands at a walk, small ones at speed. The wheels point where it is going when it slides, as a hand would let
        // them, so that a slide can be held by anybody.
        let side = self.vel.dot(self.att.right());
        // Fade the self-aligning correction through low-speed corners.
        // A hard cut at 5 m/s could demand most of the steering travel as
        // the driver feathered the throttle on a hairpin.
        let sliding = smoothstep(speed, 4., 6.) * atan2(side, speed.max(4.)).clamp(-0.6, 0.6);
        let most = m.most_turn / (1.0 + sq(speed / m.calm));
        // A small correction at the rack when braking pulls the car towards
        // one side. Yield to a deliberate turn or a handbrake slide.
        let mut correction = 0.0;
        let mut relief = 0.0;
        if pedals.service() > 0.0 && self.pressure > 0.0 && speed > 3.0 && !pedals.handbrake {
            let forward = self.att.forward();
            let mut imbalance = 0.0;
            let mut split = 0.0_f64;
            // Compare braking per unit of load so normal weight transfer
            // does not look like a slippery shoulder. Ignore light wheels.
            for axle in self.wheels.as_chunks::<2>().0 {
                let load = axle[0].load.min(axle[1].load);
                let fraction = load / (m.weight * G0);
                if fraction <= 0. { continue }
                let contrast = split_grip(axle[0].surface_grip, axle[1].surface_grip, axle[0].loose, axle[1].loose);
                // As one wheel lifts, its measured drag becomes unreliable
                // before the surface difference disappears altogether.
                split = split.max(contrast * smoothstep(fraction, 0., 0.025));
                let drag = |w: &Wheel| (-w.push.dot(forward)).max(0.0) / w.load;
                let difference = drag(&axle[1]) - drag(&axle[0]);
                let confidence = contrast * smoothstep(fraction, 0.02, 0.08);
                imbalance += confidence * difference.signum() * (difference.abs() - 0.12).max(0.0);
            }
            let authority = self.pressure * ((speed - 3.0) / 7.0).min(1.0)
                * (1.0 - 3.0 * pedals.steer.abs()).max(0.0);
            let leverage = m.track / (m.front + m.back);
            // Rough ground briefly unloads one corner of a short chassis.
            // Dampen the resulting yaw even when that wheel cannot report drag.
            let short = ((leverage - 0.72) / 0.25).clamp(0., 1.);
            // Keep the feedback small. Lag in the rack and tyres can
            // otherwise make the correction overshoot on a light kart.
            let yaw = self.spin.dot(self.att.up()) * short * split;
            correction = authority * (0.36 * leverage * imbalance / m.keen + 0.07 * yaw).clamp(-0.075, 0.075);
            // On short, wide chassis the track gives the stronger brake
            // more leverage than the front tyres can readily steer against.
            // Positive imbalance means ease the right side only.
            relief = authority * ((leverage - 0.72) * 1.1).clamp(0.0, 0.45) * imbalance.clamp(-1.0, 1.0);
        }
        // As the driver releases the wheel after a fast turn, damp out
        // residual yaw at the rack. Leave braking, power slides and the
        // handbrake alone. A deliberate input immediately takes over.
        if speed > 10. && !pedals.handbrake && self.wheels.iter().all(|w| w.load > 0.) {
            let neutral = (1. - 6.*pedals.steer.abs() - 4.*pedals.go.abs().max(pedals.service())).max(0.);
            let gain = neutral * ((speed - 10.)/10.).min(1.);
            correction += gain * (0.042 * self.spin.dot(self.att.up())).clamp(-0.022, 0.022);
        }
        // The normal rack immediately steers into the skid when the lever
        // drops. Give a deliberate turn on gravel time to take a set. Keep
        // the tyres in charge of yaw and restore the catch on countersteer.
        let mut align = if pedals.handbrake { m.held } else { m.catches };
        if self.gearbox.is_some() {
            let loose = self.wheels[2].loose.min(self.wheels[3].loose);
            if pedals.handbrake && speed > 6. && pedals.steer.abs() > 0.18 && loose > 0.5 {
                self.release = 0.8;
            } else {
                self.release = (self.release-DT).max(0.);
            }
            // Let the rear axle rotate the car on throttle without first
            // requiring a lever pull. Yield the rack as the tyres take a set,
            // then restore the catch on opposite lock, a lift or excess yaw.
            if !pedals.handbrake && !pedals.reverse && self.release < 0.18 && loose > 0. {
                let into = -pedals.steer*sliding.signum();
                let support = self.wheels.iter().map(|w| {
                    if w.landing { 0. } else { w.loose*smoothstep(w.load/(m.weight*G0),0.,0.06) }
                }).fold(1.,f64::min);
                let drive = smoothstep(self.push.min(pedals.go),0.34,0.72)
                    * (1.-smoothstep(self.pressure.max(pedals.service()),0.,0.15));
                let arc = smoothstep(sliding.abs(),0.015,0.07)*(1.-smoothstep(sliding.abs(),0.18,0.34));
                let yaw = -sliding.signum()*self.spin.dot(self.att.up());
                // When the stick comes back through centre, let a loaded
                // gravel slide unwind under power. Require both yaw and
                // sideslip so a straight launch or cross-slope stays quiet.
                let hold = smoothstep(self.push.min(pedals.go),0.55,0.82)
                    * smoothstep(sliding.abs(),0.08,0.15)*smoothstep(yaw,0.08,0.29);
                let turn = smoothstep(into,0.055,0.19);
                let carry = turn + (1.-turn)*hold*smoothstep(into,-0.12,0.08);
                let intent = carry*smoothstep(speed,6.,12.)
                    * (1.-0.50*smoothstep(yaw,0.49,1.05));
                let blend = 1.-smoothstep(self.release,0.,0.18);
                align -= (m.catches-m.held)*support*drive*arc*intent*blend;
            }
            if !pedals.handbrake && self.release > 0. {
                // Follow the driver's unwind through centre on power. Use
                // delivered throttle so a tap cannot unlatch the rack.
                // A lift or deliberate opposite lock restores the catch.
                let steer = -pedals.steer*sliding.signum();
                let power = smoothstep(self.push.min(pedals.go),0.24,0.72);
                let angle = smoothstep(sliding.abs(),0.07,0.16);
                let support = self.wheels.iter().map(|w| {
                    if w.landing { 0. } else { w.loose*smoothstep(w.load/(m.weight*G0),0.,0.06) }
                }).fold(1.,f64::min);
                let into = gravel_unwind(steer,power*angle*support);
                // Sustain the reduced self-alignment only while the driver
                // is feeding the turn. The initial flick still decays as
                // usual. As the tyres regain grip, take up the rack again.
                let demand = smoothstep(steer,0.01,0.145)*power*angle*support
                    * smoothstep(speed,7.,11.)
                    * (1.-smoothstep(pedals.service(),0.,0.15));
                // Returning to coast shifts load to the front. Let the
                // flick rotate the car first, then take up the slack as
                // delivered torque runs out. Do not disturb the initial pull.
                let coast = 1.-smoothstep(self.push,0.06,0.32);
                let late = 1.-smoothstep(self.release,0.42,0.55);
                let lift = coast*late*support*smoothstep(sliding.abs(),0.22,0.37)
                    * smoothstep(self.release,0.,0.19)*smoothstep(steer,0.,0.12)
                    * (1.-smoothstep(pedals.service(),0.,0.12));
                align += 0.22*lift;
                let reserve = 0.55*demand;
                if self.release < reserve {
                    self.release += DT*smoothstep(reserve-self.release,0.,0.05)
                        * smoothstep(self.release,0.,0.08);
                }
                let room = 1.-smoothstep(sliding.abs(),0.27,0.47);
                let carry = into * room * loose * smoothstep(self.release,0.,0.55)
                    * smoothstep(speed,5.,10.) * (1.-pedals.service());
                // Once rotation starts to unwind, ease the automatic
                // countersteer. A growing slide keeps the normal catch.
                let yaw = -sliding.signum()*self.spin.dot(self.att.up());
                let settling = 1.-smoothstep(yaw,0.24,0.56);
                align = (align-(m.catches-m.held)*gravel_carry(demand,settling)*carry).max(m.held);
            }
        }
        let mut wanted = (pedals.steer.clamp(-1.,1.) * most - correction + align * sliding).clamp(-m.most_turn,m.most_turn);
        // As the inside tyre reloads on a slow hairpin, ease the rack
        // near the no-slip full-lock yaw rate. Leave opposite lock,
        // the handbrake and the first movement from rest alone.
        if self.gearbox.is_some() && !pedals.handbrake && (3.0..12.0).contains(&speed) {
            let yaw = self.spin.dot(self.att.up())*wanted.signum();
            let rolling = speed*tan(m.most_turn)/(m.front+m.back);
            let gravel = self.wheels.iter().map(|w| w.loose).fold(1.,f64::min);
            let slow = smoothstep(speed,3.,4.5)*(1.-smoothstep(speed,6.,9.));
            let tight = smoothstep(wanted.abs()/m.most_turn,0.68,0.98);
            wanted *= 1.-0.21*gravel*slow*tight*smoothstep(yaw/rolling,0.77,1.15);
            // Past the front tyres' peak, winding on more lock ploughs
            // gravel. Ease only the excess while both loaded fronts scrub
            // into the bend. Never wind on lock or fight a driver's catch.
            if yaw > 0. && gravel > 0. && !pedals.reverse && self.steer*wanted > 0. {
                let direction = wanted.signum();
                let scrub = |w: &Wheel| {
                    if w.landing { return 0.; }
                    let load = smoothstep(w.load/(m.weight*G0),0.,0.08);
                    (-direction*w.slip_angle - 1.9/m.keen).max(0.)*load
                };
                let excess = scrub(&self.wheels[0]).min(scrub(&self.wheels[1]));
                let pace = smoothstep(speed,3.,4.5)*(1.-smoothstep(speed,8.,12.));
                let into = smoothstep(direction*self.steer,0.,0.15)*smoothstep(direction*pedals.steer,0.,0.25);
                let ease = excess.min(0.18)*gravel*pace*tight*smoothstep(yaw,0.,0.35)*into;
                wanted -= direction*ease;
            }
        }
        // Help the rack follow deliberate opposite lock on loose ground.
        // Leave the requested angle, tyre forces and self-alignment alone.
        let mut rate = m.turns;
        if self.gearbox.is_some() && !pedals.handbrake && !pedals.reverse
            && pedals.steer*sliding > 0. && (wanted-self.steer)*sliding > 0. {
            let contact = self.wheels.iter().map(|w| w.loose*smoothstep(w.load,0.,700.)).fold(1.,f64::min);
            let yaw = -sliding.signum()*self.spin.dot(self.att.up());
            // Taper out at high speed, where a quick catch can start a pendulum.
            let pace = smoothstep(speed,14.,18.)*(1.-smoothstep(speed,21.,24.));
            let catch = contact*pace*smoothstep(sliding.abs(),0.12,0.26)
                * smoothstep(yaw,0.08,0.35)*smoothstep(pedals.steer.abs(),0.05,0.25)
                * (1.-smoothstep(pedals.service(),0.,0.15));
            rate *= 1. + 0.45*catch;
        }
        if std::ptr::eq(m,&makes::SNOWMOBILE) {
            self.lean += (pedals.steer*smoothstep(speed.abs(),0.,6.)-self.lean)*DT*7.;
            wanted += (self.lean-pedals.steer)*most*0.5;
        }
        self.steer = approach(self.steer, wanted, rate * DT);
        // Braking cancels any residual drive, including a short tap followed
        // by coasting. Lifting alone lets the engine wind down normally.
        let demand = pedals.service();
        let step = DT / if self.electrified() { 0.065 } else { 0.12 };
        self.push = if pedals.go < 0. { 0. }
            else if pedals.go < self.push && !m.tracked && !pedals.handbrake {
                release(self.push,pedals.go,speed,demand,step)
            } else { approach(self.push,pedals.go.min(1.),step) };
        self.pressure = approach(self.pressure, demand, DT / if demand > self.pressure { 0.065 } else { 0.045 });
        // Past the angle at which a slide is still a slide, something holds it that no real truck has: a kind hand.
        let on_ground = self.wheels.iter().any(|w| w.load > 0.0);
        if let Some(box_) = &mut self.gearbox {
            box_.step(speed,pedals.reverse,!on_ground || pedals.handbrake);
        }
        self.kind = if !m.tracked && on_ground && !pedals.handbrake && self.vel.length() > 3.0 {
            let off = atan2(-side, speed);
            let over = (off.abs() - m.slides_to).max(0.0);
            let turning = self.spin.dot(self.att.up());
            if over > 0.0 && off.abs() < 2.2 { -off.signum() * 9.0 * over.min(0.5) - 3.5 * turning * (over * 6.0).min(1.0) * f64::from(u8::from(turning * off > 0.0)) } else { 0.0 }
        } else {
            0.0
        };
        for _ in 0..PARTS {
            self.part(pedals, speed, relief, under);
        }
        self.align_wheels();
    }

    // The force sample precedes the last integration by 1/240 s. Move each
    // patch along its sampled plane to the new axle, without another force
    // evaluation. A new surface is sampled on the next physics substep.
    fn align_wheels(&mut self) {
        let m = self.make;
        let up = self.att.up();
        let reach = m.reach + m.radius;
        for (i, w) in self.wheels.iter_mut().enumerate() {
            let mount = self.pos + self.att.rotate(m.mount(i));
            let alignment = up.dot(w.support);
            let long = if alignment >= 0.3 && up.y >= 0.3 {
                ((mount - w.at).dot(w.support) / alignment).min(reach)
            } else {
                reach
            };
            w.at = mount - up * long;
            w.press = (reach - long).min(m.reach);
        }
    }

    fn part(&mut self, pedals: &Pedals, speed: f64, relief: f64, under: &dyn Fn(f64, f64) -> (Footing, f64)) {
        let m = self.make;
        let mass = m.weight + self.extra_mass.max(0.0);
        let (up, forward) = (self.att.up(), self.att.forward());
        let mut force = V3::UP * (-mass * G0);
        let mut twist = V3::ZERO;
        let mut reaction = 0.;
        let mut airborne = true;
        // Wheel inertia I = equivalent mass * radius², tuned for jumps.
        let equivalent = 0.013 * mass;
        // The air, and what the engine can do at this speed.
        let fast = self.vel.length();
        force -= self.vel * (0.5 * 1.2 * m.blunt * fast);
        let way = if pedals.reverse { -1.0 } else { 1.0 };
        let limit = if pedals.reverse { m.back_speed } else { m.top_speed };
        let going = (speed * way).max(0.0);
        let most = m.pull.min(m.power / going.max(0.5)) * ((limit - going) / (0.12 * limit)).clamp(0.0, 1.0);
        let pull = self.gearbox.map_or(most,|g| g.pull(most,m.power));
        let electric = self.electrified();
        let hybrid = std::ptr::eq(m,&makes::JADE);
        // Blend the two shafts before the tyre limits. Launch electrically,
        // then close the clutch over a quarter second at kickdown or speed.
        let mut available = pull;
        if hybrid {
            let reserve = 1.-smoothstep(self.charge,0.02,0.12);
            let demand = smoothstep(self.push,0.44,0.82).max(smoothstep(going,23.,34.));
            let target = if pedals.reverse { 0. } else { reserve.max(demand)*smoothstep(self.push,0.,0.12) };
            self.combustion = approach(self.combustion,target,STEP/if target>self.combustion {0.26} else {0.55});
            let battery = 0.32 + 0.68*(1.-reserve);
            available *= (280.*battery+265.*self.combustion)/545.;
        } else if electric {
            available *= 0.35+0.65*smoothstep(self.charge,0.01,0.07);
        }
        let engine = way * self.push * available;
        let drive = self.wheel_drive(self.axle_drive(engine,pedals),pedals);
        let power = smoothstep(self.push, 0.55, 0.95);
        // Opening the throttle progressively unloads engine braking. At
        // walking pace the clutch lets go earlier so a light touch can
        // still inch the car through a gate in either direction.
        let take_up = 0.02 + 0.18 * smoothstep(speed.abs(), 0., 4.);
        let overrun = m.engine_brakes * (1. - smoothstep(self.push, 0., take_up));
        // Keep the original crawl clutch, reverse and brake balance. Fade
        // the ratio effect as hydraulic pressure takes over from the engine.
        let overrun = if let Some(box_) = self.gearbox && !pedals.reverse {
            let engaged = smoothstep(speed,3.,7.)*(1.-smoothstep(self.pressure,0.,0.35));
            overrun*(1.+engaged*(box_.overrun(speed)-1.))
        } else { overrun };
        let drag = driveline(mass * overrun, m.drives_front);
        let braking = self.pressure;
        let (fronts, backs) = if m.tracked { (0.,0.) } else { (tan(self.steer), -tan(m.crabs * self.steer)) };
        let round = (fronts - backs) / (m.front + m.back);
        for (i,thrust) in drive.into_iter().enumerate() {
            let (hand, front) = (if i.is_multiple_of(2) { -1.0 } else { 1.0 }, i < 2);
            let mount = self.pos + self.att.rotate(m.mount(i));
            // Follow the inclined suspension to the tread. Last substep's
            // travel predicts the sampling point, never the force. Recompute
            // from the current mount so steering and translation have no lag.
            let reach = m.reach + m.radius;
            let extension = reach - self.wheels[i].press.clamp(0., m.reach);
            let patch = mount - up * extension;
            let (ground, loose) = under(patch.x, patch.z);
            let loose = loose.clamp(0., 1.);
            let n = ground.normal;
            let alignment = up.dot(n);
            let texture = ((ground.rough - 0.002) / 0.008).clamp(0., 1.);
            // Trace the patch along the grade, including yaw and the
            // sideways travel of an inclined strut. Changes of surface
            // type are not vertical impacts. Track belts span the ripples.
            let coarse = if m.tracked { 0. } else { loose * texture };
            let motion = if coarse > 0. {
                let velocity = self.vel + self.spin.cross(patch - self.pos);
                velocity - up * (velocity.dot(n) / alignment.max(0.3))
            } else { V3::ZERO };
            let (bump, rise) = washboard(patch, motion, ground.rough, coarse);
            // Intersect the suspension axis with the local road plane.
            // Bound leverage when the chassis is nearly side-on to it.
            let long = if alignment < 0.3 || up.y < 0.3 {
                m.reach + m.radius
            } else {
                plane_length(extension, patch.y - ground.height - bump, n.y, alignment)
            };
            let press = m.reach + m.radius - long;
            let lifted = clear_of_road(-press);
            airborne &= lifted;
            let wheel = &mut self.wheels[i];
            // Each end's springs are as strong as what they carry.
            let part = if front { m.back } else { m.front } * 2.0 / (m.front + m.back);
            let (share, spring) = (mass / 4.0, m.spring * part);
            // Every wheel points along its own circle, and the inner one's is smaller.
            let turned = atan((if front { fronts } else { backs }) / (1.0 - hand * 0.5 * m.track * round).max(0.2));
            (wheel.turned, wheel.press) = (turned, press.clamp(0.0, m.reach));
            wheel.at = mount - up * long.min(m.reach + m.radius);
            wheel.clearance = (-press).max(0.);
            wheel.support = if press > 0. { n } else { V3::ZERO };
            wheel.vibration = 0.;
            wheel.brake_slip = 0.;
            let bias = if front { m.brakes_front } else { 1.0 - m.brakes_front } * 0.5;
            let held = pedals.handbrake && !front;
            if press <= 0.0 {
                (wheel.load, wheel.asked, wheel.slips, wheel.push) = (0.0, 0.0, 0.0, V3::ZERO);
                wheel.slip_angle = 0.0;
                wheel.shear = V3::ZERO;
                wheel.paved = false;
                wheel.loose = 0.;
                wheel.surface_grip = 0.;
                // Keep each wheel's mismatch until contact even when the
                // other three tyres carry the body across a rut.
                wheel.landing |= lifted && !m.tracked;
                if m.relief != [0.;2] { wheel.landing_gap = landing_gap(wheel.landing_gap, -press); }
                // Limit free revs by the tyre speed, independent of flight path.
                let old = wheel.rim_speed;
                let drive = if held { 0. } else { thrust / equivalent };
                let gain = (drive.abs() * STEP).min((limit - way * old).max(0.));
                let brake = braking * m.brakes * bias * m.weight * G0 / equivalent;
                let drag = if held { LEVER } else { 0.28 + brake };
                let next = approach(old + way * gain, 0., drag * STEP);
                // Equal and opposite angular impulse, without linear thrust.
                reaction += equivalent * m.radius * (next - old) / STEP;
                wheel.roll(next, m.radius);
                continue;
            }
            let arm = wheel.at - self.pos;
            let v = self.vel + self.spin.cross(arm);
            let stop = 6.0 * spring * (press - m.reach).max(0.0);
            // Long-travel dampers give on sharp hits and check the rebound.
            // Near full compression, progressively load the bump rubber.
            let travel = ((m.reach - 0.36) / 0.06).clamp(0.0, 1.0);
            // Only motion into the plane closes the gap. Use velocity at
            // the patch so body pitch and roll still work the dampers.
            let compression = (rise * n.y - v.dot(n)) / alignment;
            let damping = if compression > 0.0 {
                1.0 - 0.27 * travel * (compression / 3.0).min(1.0)
            } else { 1.0 + 0.22 * travel };
            let shaft = if m.relief == [0.;2] {
                compression
            } else {
                let speed = damper_speed(compression, press / m.reach, m.relief, wheel.landing_gap);
                wheel.landing_gap = landing_gap(wheel.landing_gap, -press);
                speed
            };
            let rubber = 3.0 * spring * travel * sq((press - 0.72 * m.reach).max(0.0)) / m.reach;
            let load = (spring * press + stop + rubber + m.damper * part * shaft * damping).clamp(0.0, 6.0 * share * G0);
            let along = (self.att.rotate(v3(sin(turned), 0.0, cos(turned)))).reject(n).unit_or(forward);
            let across = n.cross(along);
            let (roll, slide) = (v.dot(along), v.dot(across));
            let digs = 1. + (m.digs - 1.) * loose;
            // Loaded rubber gains force a little less quickly than it gains
            // load. Use the static corner weight, including front/rear bias.
            let normal_load = share * G0 * part;
            wheel.vibration = texture * (roll.abs()/12.).min(1.) * (load/normal_load).min(1.);
            let sensitivity = (1.0 - 0.085 * (load / normal_load - 1.0)).clamp(0.82, 1.06);
            let grip = m.grip * digs * ground.grip * load * sensitivity * if front { 1.0 } else { m.tail_grip };
            // What would stop it dead in one step, and never more than that, or it shakes at rest.
            let dead = 0.45 * share / STEP;
            let (mut go, mut turn);
            if m.tracked {
                // Left and right track speeds differ by yaw rate times gauge.
                // Counter-rotate at rest. At speed, ease the inside belt.
                let yaw = if pedals.handbrake { 0. } else { self.steer * way };
                let target = speed - 0.5 * hand * m.track * yaw;
                let split = (target - roll) * share * 6.;
                let brake = if pedals.handbrake { 1. } else { braking };
                let drag = ground.soft * load + brake*m.brakes*load
                    + if self.push == 0. { share*m.engine_brakes } else { 0. };
                let drive = thrust + split - roll.signum()*drag.min(dead*roll.abs());
                // Lateral scrub acts along the whole belt. End groups
                // slide across the ground during a low-speed pivot.
                let scrub = -slide * share * 2.1 - self.vel.dot(across) * share * 3.6;
                let lateral = scrub.clamp(-0.78*grip, 0.78*grip);
                let force = (sq(drive)+sq(lateral)).sqrt();
                let scale = (grip/force.max(1e-9)).min(1.);
                (go,turn) = (drive*scale,lateral*scale);
                wheel.asked = force/grip.max(1.);
                wheel.slip_angle = 0.;
                wheel.landing = false;
                let belt = if pedals.handbrake { 0. } else { target };
                wheel.slips = slide.abs() + (belt-roll).abs();
                wheel.roll(belt,m.radius);
            } else if held {
                wheel.slip_angle = 0.0;
                // Estimate the slip at the end of this substep with no road
                // torque. As the rim winds down the scrub vector turns from
                // sideways to backwards. A fully locked rim slides at road speed.
                let brake = LEVER * STEP;
                let old = wheel.rim_speed;
                let scrub = approach(old,0.,brake) - roll;
                let fast = (sq(scrub) + sq(slide)).sqrt();
                let all = (0.82 * grip).min(dead * fast);
                // A heavily loaded tyre may unwind the brake but cannot
                // overshoot rolling speed in a single contact impulse.
                let free = scrub.abs()*equivalent/STEP;
                (go, turn) = ((all * scrub / fast.max(1e-6)).clamp(-free,free), -all * slide / fast.max(1e-6));
                let next = held_rim(old,go*STEP/equivalent,brake);
                wheel.slips = (sq(next-roll) + sq(slide)).sqrt();
                wheel.asked = if wheel.slips > 0.4 { 1.4 } else { 0. };
                // Releasing a partial pull has less mismatch to recover.
                // Below the parking clamp keep static shear available.
                wheel.landing = (next-roll).abs().max(slide.abs()) >= 0.22;
                wheel.roll(next, m.radius);
            } else {
                // Pressure follows load transfer while retaining the vehicle's
                // mechanical bias at low pedal travel. Do not let an unloaded
                // inside wheel remove the other tyre's braking capacity.
                let transfer = 0.8 * braking * (roll.abs() / 3.0).min(1.0);
                let stopping = braking * m.brakes * (bias * m.weight * G0 * (1.0 - transfer) + load * transfer);
                // Broadside, a centimetre per second of forward motion
                // must not reverse the full rolling and driveline drag.
                // Leave the service brake and low-speed parking alone.
                let rolling = if slide.abs() > 0.5 {
                    smoothstep(roll.abs(),0.,(slide.abs()-0.5)*0.20)
                } else { 1. };
                // Let the clutch slip if the driven tyre is already
                // travelling sideways. The tyre can then catch the car
                // instead of dragging the rear deeper into a slide.
                let coupled = 1. - smoothstep(wheel.slip_angle.abs(),0.08,0.32);
                let resistance = drag[i/2]*coupled;
                // Under hard service braking, bias the hydraulic effort
                // away from the axle already slowed by the engine.
                let balance = smoothstep(braking,0.15,0.75)*(overrun*share-drag[i/2])*coupled*rolling;
                let still = (stopping+balance).max(0.) + rolling * (ground.soft * load + resistance);
                go = thrust - still.min(dead * roll.abs()) * roll.signum();
                let target = atan(slide / (roll.abs() + 0.8));
                // A tyre builds side force over a fraction of a wheel turn.
                // Shorten that distance near rest and release on a reversal
                // rather than feeding energy back into a parked car.
                let travel = roll.abs() * STEP;
                let relaxation = m.radius * sq((roll.abs() / 6.0).clamp(0.0, 1.0));
                if target * wheel.slip_angle <= 0.0 { wheel.slip_angle = 0.0; }
                wheel.slip_angle += (target - wheel.slip_angle) * (travel / (travel + relaxation).max(1e-9)).max(0.12);
                let curve = sin(1.45 * atan(wheel.slip_angle.abs() * m.keen));
                // Anti-lock modulation reserves lateral grip as cornering
                // demand grows. A locked handbrake uses the branch above.
                let braking_now = braking > 0.0 && go * roll < 0.0;
                let asked_go = go.abs() / grip.max(1.0);
                // Ease from coasting into anti-lock braking as pressure
                // builds. A trace of pressure must not redistribute all
                // the cornering force on a lightly loaded inside wheel.
                let modulation = if braking_now {
                    smoothstep(braking, 0., 0.20) * smoothstep(asked_go, 0., 0.08)
                } else { 0. };
                let limit = 0.972 * (1. - (hand * relief).max(0.));
                let cap = (m.spins + modulation * (limit - m.spins)) * grip;
                go = go.clamp(-cap,cap);
                let left = (sq(grip) - sq(go)).max(0.).sqrt();
                let ordinary = -slide.signum() * (curve * left).min(dead * slide.abs());
                // Under power a spinning tyre ploughs aggregate sideways.
                // Under braking the same grip circle limits both forces.
                let plough = loose * power * smoothstep(wheel.slip_angle.abs(), 0.10, 0.32);
                let together = coordination(plough,modulation);
                turn = if together > 0. {
                    let lateral = -slide.signum() * (curve * grip).min(dead * slide.abs());
                    let scale = (grip / (sq(go) + sq(lateral)).sqrt().max(1e-9)).min(1.);
                    let pair = blend_force((go,ordinary), (go*scale,lateral*scale), together);
                    go = pair.0;
                    pair.1
                } else { ordinary };
                let demand = if braking_now { go.abs() / grip.max(1.) } else { asked_go };
                wheel.asked = demand.max(target.abs() * m.keen / 1.9 * if roll.abs() + slide.abs() > 1.5 { 1.0 } else { 0.0 });
                // The same tread slip turns the visible rims and feeds the
                // surface effects. A nearly weightless wheel cannot throw an
                // unbounded plume, and the axle without drive rolls freely.
                let mut spin = if thrust != 0.0 { (3.0 * (demand - 1.0).max(0.0)).min(14.0) } else { 0.0 };
                // Rolling resistance was present before the pedal moved.
                // Only service pressure can start a new skid.
                let mut skid = if braking_now { 0.105 * demand.min(stopping/grip.max(1.)) * roll } else { 0. };
                if loose > 0. && thrust != 0. && !wheel.landing && (!braking_now || roll*way > 0.) {
                    // A light wheel can only gain tread speed from the drive
                    // torque left after pushing the car. Keep the speed it
                    // already has when the damper unloads over a shallow rut.
                    let excess = ((wheel.rim_speed-roll)*way).max(0.);
                    // Once the contact patch is rolling the slipping clutch
                    // isolates some of the driveline inertia used in flight.
                    let tread_mass = TREAD_MASS_SHARE * m.weight;
                    // Torque spent against the left foot cannot spin up
                    // the tread, even on an almost unloaded inside tyre.
                    // The calliper still loads the rim as pressure bleeds off.
                    let loss = ((go*way).max(0.) + stopping) * STEP / tread_mass;
                    if braking_now {
                        // Crossing zero drive on the gravel is not a landing.
                        // Wind the rim down before letting it lag the road.
                        let slip = braked_tread((wheel.rim_speed-roll)*way,loss,skid.abs());
                        spin = slip.max(0.);
                        skid = (-slip).max(0.)*way;
                    } else {
                        let gain = spin_reserve(thrust*way, go*way, stopping) * STEP / tread_mass;
                        spin = driven_spin(spin,excess,gain,loss);
                    }
                } else if !wheel.landing && ((wheel.loose > 0. && wheel.slips > 0.35) || (loose > 0. && wheel.load == 0.)) {
                    // Cutting power or reaching pavement cannot erase the
                    // stored spin. Hand it back through the grip circle.
                    let budget = (grip + stopping) * STEP / equivalent;
                    wheel.landing = wheel.rim_speed.abs() > roll.abs() + spin + budget + 0.35;
                }
                wheel.brake_slip = skid.abs();
                let target_speed = roll + spin * engine.signum() - skid;
                if wheel.landing {
                    // A locked tyre scrubs along its actual slip vector. Feed
                    // cornering force back in as the rim catches the road.
                    let change = wheel.rim_speed - target_speed;
                    let scrub = wheel.rim_speed - roll;
                    let fast = (sq(scrub) + sq(slide)).sqrt();
                    let skid_side = -(0.82*grip).min(dead*fast)*slide/fast.max(1e-6);
                    let locked = smoothstep(change.abs()/roll.abs().max(1.),0.,1.);
                    turn += locked*(skid_side-turn);
                    let available = grip*(1.-0.18*locked);
                    let free = (sq(available) - sq(turn)).max(0.).sqrt();
                    // Brake release must leave torque to turn the wheel.
                    go = go.clamp(-free,free);
                    if go * change > 0. { go *= 1.-0.75*locked; }
                    let (total,bite) = regrip(go,change * equivalent / STEP,free);
                    go = total;
                    let remaining = change - bite * STEP / equivalent;
                    wheel.landing = remaining.abs() > 0.05;
                    wheel.slips = fast;
                    wheel.roll(target_speed + remaining, m.radius);
                } else {
                    // The same contact speed drives the rims, controller
                    // and displaced gravel. Braking in a straight line
                    // has no lateral slide, but can still scour the road.
                    wheel.slips = if braking_now { (sq(slide) + sq(skid) + sq(spin)).sqrt() } else { slide.abs() + spin };
                    wheel.roll(target_speed, m.radius);
                }
            }
            wheel.load = load;
            wheel.paved = load > 0.0 && loose < 0.5;
            wheel.surface_grip = if load > 0. { digs * ground.grip } else { 0. };
            wheel.loose = if load > 0. { loose } else { 0. };
            let (go,turn) = if (held || ((pedals.handbrake || braking > 0.) && engine == 0.)) && load > 0.
                && !wheel.landing && roll.abs() < 0.22 && slide.abs() < 0.22 {
                let limit = if held { 0.82*grip } else { grip };
                let brake = if held { limit } else { braking*m.brakes*bias*m.weight*G0 };
                if brake == 0. {
                    // An unbraked front tyre can still hold sideways. Keep
                    // its rolling drag and use only the grip left over.
                    let free = (sq(grip)-sq(go)).max(0.).sqrt();
                    let (_,side) = static_patch(&mut wheel.shear,[along,across],[roll,slide],share,free,0.,(0.,turn));
                    (go,side)
                } else {
                    static_patch(&mut wheel.shear,[along,across],[roll,slide],share,limit,brake,(go,turn))
                }
            } else {
                wheel.shear = V3::ZERO;
                (go,turn)
            };
            let push = along * go + across * turn;
            wheel.push = push;
            // The ground pushes straight out of itself, whichever way the car leans.
            force = force + n * load + push;
            // A little of the tyres' push goes in higher up than the road, which is what a bar between the springs does.
            twist = twist + arm.cross(n * load) + (arm + up * (m.stiff * m.high)).cross(push);
        }
        if !airborne && std::ptr::eq(m,&makes::SNOWMOBILE) {
            // A rider hanging off the inside loads the edge and carves with the belt.
            let bite=self.wheels.iter().map(|w| w.loose*w.load).sum::<f64>();
            twist += (up*0.046-forward*0.18)*(bite*self.lean);
        }
        self.regen = 0.;
        if electric && !airborne {
            // Integrate road work after tyre saturation. Rolling resistance,
            // a locked rear axle and lateral scrub cannot recharge the pack.
            let watts = self.wheels.iter().map(|w| w.push.dot(forward)).sum::<f64>() * speed;
            let drive = watts.max(0.).min(engine.abs()*speed.abs());
            let recover = if pedals.handbrake || self.push>0.01 { 0. } else {
                (-watts).clamp(0.,(overrun+2.*braking)*m.weight*speed.abs()).min(130_000.)
            };
            self.regen = recover / (m.weight*speed.abs().max(1.));
            let kwh = if std::ptr::eq(m,&makes::ODYSSEY) { 0.12 } else if hybrid { 32. } else if std::ptr::eq(m,&makes::FLUX) { 52. } else { 92. };
            let motor = if hybrid { (drive-265_000.*self.combustion*self.push).max(0.) } else { drive };
            self.charge = (self.charge+(0.71*recover-motor/0.91)*STEP/(kwh*3_600_000.)).clamp(0.,1.);
        }
        // Only a full jump gives the driver pitch control in the air.
        let sled = std::ptr::eq(m,&makes::SNOWMOBILE);
        if airborne && !sled {
            twist -= self.att.right() * reaction;
        }
        if let Some((pull, at)) = self.pulled {
            force += pull;
            twist += (at - self.pos).cross(pull);
        }
        self.vel += force * (STEP / mass);
        // Turning is worked out in its own axes, where how hard it is to turn does not change.
        let mine = self.att.unrotate(twist);
        let mut w = self.att.unrotate(self.spin);
        let [a, b, c] = m.lazy;
        w.y += self.kind * STEP;
        // It may go up on two wheels, and then it comes down on four: nobody here has to be pulled out of a car.
        if sled && up.y<0.55 {
            // Recover even when resting exactly upside down.
            let axis=self.att.unrotate(up.cross(V3::UP)).unit_or(V3::FORWARD);
            w += (axis*35.-w*6.)*STEP;
        } else if sled && airborne {
            w *= 1.-10.*STEP;
        } else if up.y < 0.85 {
            let back = self.att.unrotate(up.cross(V3::UP));
            w = w + back * (9.0 * STEP / 0.5) - v3(w.x, 0.0, w.z) * (2.5 * STEP);
        }
        w += v3(mine.x / (mass * a), mine.y / (mass * b), mine.z / (mass * c)) * STEP;
        w *= 1.0 - 0.25 * STEP;
        self.spin = self.att.rotate(w);
        self.pos += self.vel * STEP;
        // The floor of it lies on the ground when the springs have no more to give.
        let (ground, _) = under(self.pos.x, self.pos.z);
        let low = ground.height + 0.45 * m.high - self.pos.y;
        if low > 0.0 {
            self.pos.y += low;
            let into = self.vel.dot(ground.normal).min(0.0);
            self.vel = (self.vel - ground.normal * into) * (1.0 - 2.0 * STEP);
        }
        let turn = self.spin.length();
        if turn > 1e-9 {
            self.att = (Quat::from_axis_angle(self.spin * (1.0 / turn), turn * STEP) * self.att).normalized();
        }
    }

    /// Its outline from above: right and ahead of the middle.
    pub fn corners(&self) -> [V3; 4] {
        let m = self.make;
        [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]].map(|[a, b]| self.place(a * m.wide * 0.5, 0.5, if b > 0.0 { m.nose } else { -m.tail }))
    }

    /// Something solid is `deep` metres inside it at a place. It is pushed out, and gives a little: nothing here breaks.
    pub fn bump(&mut self, at: V3, out: V3, deep: f64, vel: V3) {
        let m = self.make;
        self.pos += out * (deep.min(0.25) * 0.6);
        self.align_wheels();
        let arm = (at - self.pos).flat();
        let v = self.vel + self.spin.cross(arm) - vel;
        let into = -v.dot(out);
        if into <= 0.0 {
            return;
        }
        let mass = m.weight + self.extra_mass.max(0.0);
        let lever = arm.cross(out).y;
        let heavy = 1.0 / mass + sq(lever) / (mass * m.lazy[1]);
        let give = 1.15 * into / heavy;
        let scrape = v.reject(out).flat();
        let rub = scrape.unit_or(V3::ZERO) * -(0.25 * give).min(scrape.length() / heavy * 0.5);
        let push = out * give + rub;
        self.vel += push * (1.0 / mass);
        self.spin += V3::UP * (arm.cross(push).y / (mass * m.lazy[1]));
        self.hit = self.hit.max(into);
    }
}

#[test]
fn washboard_load_follows_the_face_of_the_ripple() {
    use makes::RALLY;
    // Put the left front patch at both waves' rising zero crossing.
    // Sample a single force step so pitch and translation cannot
    // change the comparison between directions.
    let at = RALLY.mount(0);
    let load = |speed: f64, rough: f64, loose: f64| {
        let mut car = Car::new(&RALLY, [-at.x, -at.z], 0., 0.);
        car.vel = V3::FORWARD * speed;
        car.part(&Pedals::default(), speed, 0., &|_, _| {
            (Footing { rough, ..Footing::paved(0., V3::UP) }, loose)
        });
        car.wheels[0].load
    };
    let rest = load(0., 0.010, 1.);
    let rising = load(12., 0.010, 1.);
    let falling = load(-12., 0.010, 1.);
    eprintln!("rising {rising:.2} N, stationary {rest:.2} N, falling {falling:.2} N");
    assert!(rising > rest + 200. && falling < rest - 200.);
    assert!((rising + falling - 2. * rest).abs() < 1e-8);
    assert_eq!(load(12., 0., 1.), rest);
    assert_eq!(load(12., 0.010, 0.), rest);
    assert!((load(12., 0.010, 0.5) - (rest + rising) * 0.5).abs() < 1e-8);
    for speed in [-55., -30., -5., 5., 30., 55.] {
        assert!((load(speed, 0.018, 1.) - rest).abs() < rest * 0.45);
    }
}

#[test]
fn ripple_shaft_speed_matches_filtered_spring_travel() {
    for speed in [-50., -12., -0.5, 0., 0.5, 12., 50.] {
        let motion = v3(0.3, 0., 1.) * speed;
        for i in 0..60 {
            let at = v3(-0.8, 0., f64::from(i) * 0.17);
            let sample = |dt| washboard(at + motion * dt, motion, 0.018, 1.);
            let dt = 1e-6;
            let slope = (sample(dt).0 - sample(-dt).0) / (2. * dt);
            assert!((sample(0.).1 - slope).abs() < 1e-8);
            assert!(slope.abs() <= 0.018 * 22.);
        }
    }
}

#[test]
fn clutch_does_not_add_power_or_lock_an_airborne_axle() {
    for make in [&makes::RALLY,&makes::BUGGY] {
        for way in [-1.,1.] {
            for fast in 0..2 {
                let mut car = Car::new(make,[0.;2],0.,0.);
                let input = Pedals { go:1., reverse:way < 0., ..Default::default() };
                let demand = 2000.*way;
                let open = [demand;4];
                for (i,w) in car.wheels.iter_mut().enumerate() {
                    w.surface_grip = 0.8;
                    w.loose = 1.;
                    w.load = if i%2 == fast { 1100. } else { 4600. };
                    w.support = V3::UP;
                    w.rim_speed = way * if i%2 == fast { 19. } else { 16. };
                }
                let solve = |c:&Car| c.wheel_drive([demand;2],&input);
                assert_eq!(solve(&car),open);
                car.vel = car.att.forward()*(16.*way);
                let coupled = solve(&car);
                for axle in 0..2 {
                    let a = 2*axle+fast;
                    let b = 2*axle+1-fast;
                    assert!(coupled[a]*way > 0. && coupled[a]*way < 2000.);
                    assert_eq!(coupled[a]+coupled[b],2.*demand);
                    let power = |drive:[f64;4]| drive[a]*car.wheels[a].rim_speed + drive[b]*car.wheels[b].rim_speed;
                    assert!(power(coupled) < power(open));
                    let mut branch = car.clone();
                    branch.wheels[a].load = 0.;
                    assert_eq!(solve(&branch)[a],demand);
                    branch.wheels[a].load = 1100.;
                    branch.wheels[b].landing = true;
                    assert_eq!(solve(&branch)[a],demand);
                    branch.wheels[b].landing = false;
                    branch.wheels[b].loose = 0.;
                    assert_eq!(solve(&branch)[a],demand);
                    branch.wheels[b].loose = 1.;
                    branch.wheels[b].rim_speed = 20.*way;
                    assert_eq!(solve(&branch)[a],demand);
                }
                assert_eq!(car.wheel_drive([demand;2],&Pedals { handbrake:true,..input }),open);
                car.pressure = 0.25;
                let partial = solve(&car);
                assert!(partial[fast].abs() > coupled[fast].abs() && partial[fast].abs() < demand.abs());
                car.pressure = 0.5;
                assert_eq!(solve(&car),open);
            }
        }
    }
}

#[test]
fn centre_drive_respects_a_corner_a_crest_and_the_handbrake() {
    use makes::RALLY;
    let mut car = Car::new(&RALLY,[0.;2],0.,0.);
    let pedal = Pedals { go:1., ..Default::default() };
    let drive = |c:&Car| c.axle_drive(8000.,&pedal);
    let base = drive(&car);
    // Both fronts on wet gravel, both rears on firm ground.
    for (i,w) in car.wheels.iter_mut().enumerate() {
        w.surface_grip = if i<2 { 0.35 } else { 1. };
        w.loose = if i<2 { 1. } else { 0. };
        w.load = 3400.;
        w.support = V3::UP;
    }
    let [front,rear] = drive(&car);
    assert!(front < base[0] && rear > base[1]);
    assert!((front+rear-4000.).abs()<1e-8);
    assert_eq!(car.axle_drive(-8000.,&pedal),[-front,-rear]);
    assert_eq!(car.axle_drive(8000.,&Pedals { handbrake:true,..pedal }),base);
    // Digital steer takes effect through the rack, not in the first frame.
    assert_eq!(car.axle_drive(8000.,&Pedals { steer:1.,..pedal }),[front,rear]);
    car.steer = RALLY.most_turn;
    assert_eq!(drive(&car),base);
    car.steer = 0.;
    car.pressure = 0.5;
    assert_eq!(drive(&car),base);
    car.pressure = 0.;
    for i in 0..4 {
        let mut lifted = car.clone();
        lifted.wheels[i].load = 0.;
        assert_eq!(drive(&lifted),base);
        lifted.wheels[i].load = 3400.;
        lifted.wheels[i].landing = true;
        assert_eq!(drive(&lifted),base);
    }
    // One rear tyre is already steering the car near its lateral limit.
    car.wheels[2].push = V3::RIGHT*3200.;
    assert_eq!(drive(&car),base);
}

#[test]
fn drive_on_diagonally_opposed_patches_never_adds_engine_force() {
    use makes::{RALLY,BUGGY,TOURER,COUPE,MORAINE};
    for m in [&RALLY,&BUGGY,&TOURER,&COUPE,&MORAINE] {
        let mut car = Car::new(m,[0.;2],0.,0.);
        let pedal = Pedals { go:1., ..Default::default() };
        let base = car.axle_drive(m.pull,&pedal);
        for i in 0..=100 {
            let grip = f64::from(i)/100.;
            for (w,g) in car.wheels.iter_mut().zip([grip,1.,1.,grip]) {
                w.surface_grip = g;
                w.load = m.weight*G0/4.;
                w.support = V3::UP;
            }
            let [front,rear] = car.axle_drive(m.pull,&pedal);
            assert_eq!(car.axle_drive(-m.pull,&pedal),[-front,-rear]);
            assert!(front>=0. && rear>=0.);
            assert!((0.58*m.pull-1e-8..=m.pull+1e-8).contains(&(2.*(front+rear))));
            if m.tracked || m.drives_front==0. || i==100 { assert_eq!([front,rear],base); }
        }
    }
}

#[test]
fn gravel_bias_needs_a_powered_slide_and_four_matching_contacts() {
    let mut car = Car::new(&makes::RALLY,[0.;2],0.,0.);
    car.vel = car.att.forward()*20. - car.att.right()*4.;
    car.push = 1.;
    for w in &mut car.wheels {
        w.surface_grip = 0.68;
        w.loose = 1.;
        w.load = 3400.;
    }
    let p = Pedals { go:1.,steer:0.45,..Default::default() };
    let base = driveline(8000.,car.make.drives_front);
    assert_eq!(car.axle_drive(8000.,&p),rear_bias(base,0.30));
    for input in [Pedals { steer:-0.2,..p },Pedals { brake:0.1,..p },
                  Pedals { handbrake:true,..p },Pedals { reverse:true,..p }] {
        assert_eq!(car.axle_drive(8000.,&input),base);
    }
    for wheel in 0..4 {
        let mut c = car.clone();
        c.wheels[wheel].landing = true;
        assert_eq!(c.axle_drive(8000.,&p),base);
        c.wheels[wheel].landing = false;
        c.wheels[wheel].surface_grip = 0.85;
        assert_eq!(c.gravel_drive(base,&p),base);
        c.wheels[wheel].surface_grip = 0.68;
        c.wheels[wheel].loose = 0.;
        assert_eq!(c.gravel_drive(base,&p),base);
    }
}

#[test]
fn gravel_opposite_lock_only_speeds_up_a_loaded_growing_slide() {
    for sign in [-1.,1.] {
        let mut car = Car::new(&makes::RALLY,[0.;2],0.,0.);
        car.vel = car.att.forward()*20. + car.att.right()*(6.*sign);
        car.spin = car.att.up()*(-0.5*sign);
        car.steer = -0.25*sign;
        for w in &mut car.wheels { w.loose = 1.; w.load = 3000.; }
        let p = Pedals { steer:0.5*sign, ..Default::default() };
        let travel = |mut c:Car, input:Pedals| {
            let start = c.steer;
            c.step_on(&input,&|_,_| (Footing::paved(0.,V3::UP),1.));
            (c.steer-start)*sign/(makes::RALLY.turns*DT)
        };
        assert!((travel(car.clone(),p)-1.45).abs()<1e-6);
        let normal = |c,input| assert!((travel(c,input)-1.).abs()<1e-6);
        for input in [Pedals { steer:0.,..p }, Pedals { steer:-0.1*sign,..p },
                      Pedals { brake:0.4,..p }, Pedals { handbrake:true,..p }, Pedals { reverse:true,..p }] {
            normal(car.clone(),input);
        }
        for i in 0..4 {
            let mut edge = car.clone();
            edge.wheels[i].loose = 0.;
            normal(edge,p);
            let mut crest = car.clone();
            crest.wheels[i].load = 0.;
            normal(crest,p);
        }
        for speed in [12.,25.] {
            let mut other = car.clone();
            other.vel = other.att.forward()*speed + other.att.right()*(8.*sign);
            normal(other,p);
        }
        car.spin = -car.spin;
        normal(car,p);
    }
}

#[test]
fn hairpin_return_yields_to_countersteer_handbrake_and_pavement() {
    for sign in [-1.,1.] {
        let rack = |yaw:f64, lever:bool, loose:f64| {
            let mut car = Car::new(&makes::RALLY,[0.;2],0.,0.);
            car.vel = car.att.forward()*5.;
            car.spin = car.att.up()*(yaw*sign);
            car.steer = 0.55*sign;
            for wheel in &mut car.wheels {
                wheel.loose = loose;
                wheel.load = 3300.;
            }
            let p = Pedals { steer:sign,handbrake:lever,..Default::default() };
            car.step_on(&p,&|_,_| (Footing::paved(0.,V3::UP),loose));
            car.steer*sign
        };
        let free = rack(0.,false,1.);
        assert!(free>0.55 && rack(1.6,false,1.)<0.55);
        assert_eq!(rack(-1.6,false,1.),free);
        assert_eq!(rack(1.6,true,1.),free);
        assert_eq!(rack(1.6,false,0.),free);
    }
}
