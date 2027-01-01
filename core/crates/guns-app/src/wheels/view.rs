//! From the seat, and from behind.

use guns_core::math::{atan2, cos, exp, lag, ramp, smoothstep, tanh, wrap_pi};
use guns_core::units::deg;
use guns_core::{Quat, V3};
use guns_render::Camera;

#[derive(Clone, Copy, Debug, Default)]
pub struct Follow {
    /// Which way it looks, how high it looks from, and smoothed road pitch.
    heading: Option<f64>,
    height: Option<f64>,
    last_floor: f64,
    climb: f64,
    acceleration: f64,
    pitch: f64,
    /// The head, pushed about by the car: right, up and ahead, metres.
    head: V3,
    head_speed: V3,
    felt: V3,
    round: [f64; 2],
    backing: f64,
    /// Low frequency body attitude follows hills. The eyes reject the sharp
    /// motion from the tyres, with limited travel inside the roll cage.
    gaze: Option<[f64;2]>,
    road_slip: f64,
    /// Stage-only yaw in radians, separate from the driver's orbit.
    pub(super) bend: Option<f64>,
}

pub struct Ride {
    pub floor: V3,
    pub att: Quat,
    pub vel: V3,
    /// Middle of the seat behind the wheel.
    pub eye: V3,
    /// How much further than usual the driver looks down, radians.
    pub down: f64,
    /// How far behind it stands, and how high.
    pub back: f64,
    pub up: f64,
}

impl Follow {
    /// Once for each picture.
    pub fn follow(&mut self, ride: &Ride, look: [f64; 2], dt: f64) {
        self.follow_scenic(ride, look, None, dt);
    }

    /// Wait for deliberate reversing before swinging around. Stay facing the
    /// road behind while the driver inches back or pauses in reverse gear.
    pub(super) fn drive(&mut self, ride: &Ride, look: [f64; 2], scenic: Option<f64>, reverse: bool, dt: f64) {
        if !reverse {
            self.backing = 0.0;
        } else if ride.vel.dot(ride.att.forward()) < -1.2 {
            self.backing += dt.max(0.0);
        }
        self.follow_scenic(ride, look, scenic, dt);
    }

    /// Once for each picture, optionally panning gently toward a lookout's scenic bearing when stopped.
    pub fn follow_scenic(&mut self, ride: &Ride, look: [f64; 2], scenic: Option<f64>, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let nose = ride.att.forward().heading();
        let speed = ride.vel.flat().length();
        // Where it goes counts as well as where it points, so that a slide is seen as one.
        // Fade into the velocity heading as we pull away. Keep the
        // same view either side of broadside, then let the nose lead
        // again if a slide develops into a spin. Ignore vertical bounce.
        let slip = wrap_pi(ride.vel.heading() - nose);
        let share = smoothstep(speed, 1.5, 5.0) * smoothstep(slip.abs(), deg(118.), deg(72.));
        let drift = slip.clamp(-0.9, 0.9) * 0.55 * share;
        let look_idle = look[0].abs() + look[1].abs() < 0.05;
        let reversing = self.backing > 0.24;
        let (_,pitch,roll) = ride.att.heading_pitch_bank();
        let eyes = self.gaze.get_or_insert([pitch,roll]);
        for (g,angle) in eyes.iter_mut().zip([pitch,roll]) {
            *g += wrap_pi(angle-*g)*lag(dt,0.105);
        }
        let target = if look_idle && !reversing { drift.clamp(-0.175,0.175) } else { 0. };
        self.road_slip += (target-self.road_slip)*lag(dt,0.125);
        let to = match scenic {
            _ if reversing => nose + core::f64::consts::PI,
            Some(scenic) if speed < 1.2 && look_idle => scenic,
            // Look down the exit when the rear steps out. Leave the
            // cockpit, walking pace and deliberate look-around unchanged.
            _ => {
                let arc = smoothstep(speed,7.,14.)*smoothstep(slip.abs(),deg(4.),deg(14.))
                    * (1.-smoothstep(slip.abs(),deg(32.),deg(60.)));
                nose + drift*(1.+0.52*arc)
            }
        };
        let from = self.heading.unwrap_or(to);
        let rate = if !reversing && scenic.is_some() && speed < 1.2 && look_idle { 0.85 } else { 0.22 };
        self.heading = Some(from + wrap_pi(to - from) * lag(dt, rate));
        // The chase boom should keep up on a constant grade, but isolate
        // rapid suspension movement. Integrate three coincident damped poles
        // relative to the line between the last two floor samples. Using
        // the closed form keeps the response stable across display rates.
        let floor = ride.floor.y;
        if let Some(high) = self.height {
            let rate = 12.0;
            let decay = exp(-rate * dt);
            let slope = (floor - self.last_floor) / dt;
            let error = high - self.last_floor;
            let change = self.climb - slope + rate * error;
            // Keep acceleration continuous at each change of slope so
            // the boom does not judder at the frequency of the bumps.
            let curve = self.acceleration + rate * (2. * change - rate * error);
            let offset = (error + dt * (change + 0.5 * curve * dt)) * decay;
            let relative = (change + curve * dt) * decay - rate * offset;
            self.height = Some(floor + offset);
            self.climb = slope + relative;
            self.acceleration = curve * decay - rate * (2. * relative + rate * offset);
        } else {
            self.height = Some(floor);
            self.climb = ride.vel.y;
            // A camera cut into a moving vehicle carries its velocity.
            self.felt = ride.vel;
        }
        self.last_floor = floor;
        // Gently follow hills and crests so the road ahead stays framed on Turnagain Pass grades.
        let road_pitch = (ride.att.heading_pitch_bank().1 * 0.45).clamp(deg(-7.0), deg(7.0));
        self.pitch += (road_pitch - self.pitch) * lag(dt, 0.35);
        // A harnessed driver is a critically damped mass relative to the
        // car. Solve x'' + 2*w*x' + w*w*x = -a exactly for this frame's
        // average acceleration. At high frequencies x then opposes the
        // bumps instead of adding a delayed kick to the floor motion.
        let impulse = ride.att.unrotate(ride.vel - self.felt).clamp_length(4.);
        self.felt = ride.vel;
        let w = 13.;
        let equilibrium = impulse * (-1. / (w*w*dt));
        let error = self.head - equilibrium;
        let slope = self.head_speed + error*w;
        let decay = exp(-w*dt);
        self.head = equilibrium + (error + slope*dt)*decay;
        self.head_speed = (self.head_speed - slope*(w*dt))*decay;
        for (at, to) in self.round.iter_mut().zip(look) {
            *at += (to - *at) * lag(dt, 0.12);
        }
    }

    pub fn behind(&self, ride: &Ride, ground: &dyn Fn(f64, f64) -> f64) -> Camera {
        let speed = ride.vel.flat().length();
        let way = self.heading.unwrap_or_else(|| ride.att.forward().heading()) + 2.6 * self.round[0];
        let fast = ramp(speed, 4.0, 32.0);
        // Limit framing error on a hard landing without clipping the
        // filter state. Scale the allowance to the size of the vehicle.
        let limit = 0.14 * ride.up.max(1.);
        let error = self.height.unwrap_or(ride.floor.y) - ride.floor.y;
        let middle = ride.floor + V3::UP * (0.5 * ride.up + limit * tanh(error / limit));
        let pitch = deg(-10.5) + self.pitch * cos(way - ride.att.forward().heading()) + 0.5 * self.round[1];
        let mut att = Quat::from_heading_pitch_bank(way, pitch, 0.0);
        let aim = middle + V3::UP * (0.18 * ride.up);
        let mut eye = aim - att.forward() * (ride.back * (1.0 + 0.10 * fast));
        // A crest between two clear endpoints can still hide the car.
        // Lift the outer end just far enough to clear the line of sight.
        // Work from the car centre so a glance cannot send the camera
        // through the ground on the other side of a hairpin.
        let mut lift = (ground(eye.x, eye.z) + 0.8 - eye.y).max(0.);
        for t in [0.4, 0.6, 0.8] {
            let p = middle.lerp(eye, t);
            lift = lift.max((ground(p.x, p.z) + 0.22 - p.y) / t);
        }
        if lift > 0. {
            eye.y += lift;
            // Keep the original framing as the boom rises.
            let line = aim - eye;
            att = Quat::from_heading_pitch_bank(way, atan2(line.y, line.flat().length()), 0.);
        }
        Camera { eye, att, fov_y: deg(54.0 + 12.0 * fast), near: 0.3 }
    }

    /// Leave room below the tyres on a crest or a banked hairpin. Project
    /// the footprint in the actual camera frame after terrain clearance.
    /// Pitch about the eye so neither the cleared boom nor the yaw moves.
    pub(super) fn chase(&self, ride: &Ride, make: &guns_flight::car::Make,
                        ground: &dyn Fn(f64, f64) -> f64) -> Camera {
        let mut camera = self.behind(ride,ground);
        let free = 1.-smoothstep(self.round[1].abs(),0.,0.15);
        if free <= 0. { return camera; }
        let forward = camera.att.forward();
        let up = camera.att.up();
        let side = ride.att.right()*(0.5*make.wide);
        let mut low = 0_f64;
        for end in [-make.tail,make.nose] {
            let centre = (ride.floor-camera.eye) + ride.att.forward()*end;
            for corner in [centre-side,centre+side] {
                low = low.max(-corner.dot(up)/corner.dot(forward).max(camera.near));
            }
        }
        // Feather the last degree of clearance so small bumps do not
        // repeatedly engage and release a hard pitch stop.
        let excess = atan2(low,1.)-0.40*camera.fov_y;
        let band = deg(1.);
        if excess > -band {
            let down = if excess >= band { excess } else { (excess+band).powi(2)/(4.*band) };
            camera.att = camera.att*Quat::from_axis_angle(V3::RIGHT,down.min(deg(9.))*free);
        }
        camera
    }

    pub fn inside(&self, ride: &Ride) -> Camera {
        let (_,pitch,roll) = ride.att.heading_pitch_bank();
        let [p,r] = self.gaze.unwrap_or([pitch,roll]);
        // Apply roll about the final sightline. Rolling the pitched
        // gaze first would steer the view whenever the suspension moves.
        let nod = -wrap_pi(p-pitch).clamp(-0.058,0.058)*0.68;
        let bank = -wrap_pi(r-roll).clamp(-0.08,0.08)*0.60;
        // Even a straight stage has a prescribed glance. Only free driving
        // follows tyre slip, so changing seats cannot restore stale yaw.
        let track = self.bend.unwrap_or(self.road_slip);
        let look = Quat::from_axis_angle(V3::UP, 2.2 * self.round[0] + track)
            * Quat::from_axis_angle(V3::RIGHT, deg(5.8) + ride.down + nod - 0.7 * self.round[1])
            * Quat::from_axis_angle(V3::FORWARD, bank);
        let fov = 57. + 4.*smoothstep(ride.vel.flat().length(),12.,48.);
        // The harness takes up the last three centimetres progressively.
        // Limit only the view so a hard landing cannot wind up the spring.
        let travel = self.head.length();
        let offset = if travel > 0.06 {
            self.head * ((0.06 + 0.03*tanh((travel-0.06)/0.03))/travel)
        } else { self.head };
        Camera { eye: ride.floor + ride.att.rotate(ride.eye + offset), att: ride.att * look, fov_y: deg(fov), near: 0.05 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    fn rally() -> Ride {
        Ride { floor: V3::ZERO, att: Quat::IDENTITY, vel: V3::FORWARD * 30.,
            eye: v3(-0.36, 1.10, -0.18), down: 0., back: 6.6, up: 2.5 }
    }

    #[test]
    fn cockpit_follows_long_grades_but_absorbs_a_sharp_bump() {
        let mut ride=rally();
        let mut f=Follow::default();
        f.follow(&ride,[0.;2],0.02);
        let before=f.inside(&ride).att.forward().elevation();
        ride.att=Quat::from_heading_pitch_bank(0.,deg(3.),deg(3.));
        f.follow(&ride,[0.;2],0.02);
        let first=f.inside(&ride).att.forward().elevation()-before;
        let bank=f.inside(&ride).att.heading_pitch_bank().2;
        assert!(bank>0. && bank<deg(2.),"bank {bank}");
        assert!(first>0. && first<deg(2.),"first movement {first}");
        for _ in 0..60 {f.follow(&ride,[0.;2],0.02);}
        assert!((f.inside(&ride).att.forward().elevation()-before-deg(3.)).abs()<0.001);
        ride.vel=v3(9.,0.,28.);
        for _ in 0..50 {f.follow(&ride,[0.;2],0.02);}
        assert!(f.inside(&ride).att.forward().heading()>0.08);
        for _ in 0..50 {f.follow(&ride,[-0.5,0.],0.02);}
        assert!(f.road_slip.abs()<0.001);
    }

    #[test]
    fn a_moving_camera_cut_is_not_a_thump_in_the_seat() {
        let ride = rally();
        let mut follow = Follow::default();
        follow.follow(&ride, [0.; 2], 1./30.);
        assert_eq!(follow.inside(&ride).eye, ride.eye);
    }

    #[test]
    fn cockpit_filters_corrugations_at_tv_and_laptop_refresh_rates() {
        for hz in [30, 50, 60, 120] {
            let dt = 1. / f64::from(hz);
            let mut ride = rally();
            let mut follow = Follow::default();
            let mut energy = 0.;
            let wave = guns_core::math::TAU * 6.;
            for i in 0..=2*hz {
                let t = f64::from(i)*dt;
                ride.floor.y = 0.016*guns_core::math::sin(wave*t);
                ride.vel.y = 0.016*wave*cos(wave*t);
                follow.follow(&ride,[0.;2],dt);
                if i > hz {
                    let y = follow.inside(&ride).eye.y - ride.eye.y;
                    energy += y*y*dt;
                }
            }
            println!("{hz} Hz cockpit vertical RMS {:.3} mm",energy.sqrt()*1000.);
            assert!(energy < 0.0075*0.0075);
        }
    }

    #[test]
    fn cockpit_loads_up_under_brakes_and_recovers_after_a_hit() {
        for hz in [30, 50, 60, 120] {
            let dt = 1. / f64::from(hz);
            let mut ride = rally();
            let mut f = Follow::default();
            f.follow(&ride,[0.;2],dt);
            for i in 1..=hz/2 {
                ride.vel = V3::FORWARD*30. + v3(6.,0.,-8.)*(f64::from(i)*dt);
                f.follow(&ride,[0.;2],dt);
            }
            let load = f.inside(&ride).eye - ride.eye;
            assert!((load-v3(-6.,0.,8.)*(1./169.)).length() < 0.001,"{hz}: {load:?}");
            ride.vel = v3(0.,8.,0.);
            for _ in 0..hz {
                f.follow(&ride,[0.;2],dt);
                assert!((f.inside(&ride).eye-ride.eye).length() <= 0.09);
            }
            assert!((f.inside(&ride).eye-ride.eye).length() < 0.0001);
        }
    }

    #[test]
    fn chase_tracks_a_grade_but_filters_washboard_and_catches_a_landing() {
        for hz in [30, 60, 120] {
            let dt = 1. / f64::from(hz);
            let mut ride = rally();
            let mut follow = Follow::default();
            let eye = |f: &Follow, r: &Ride| f.behind(r, &|_, _| -100.).eye.y;
            let base = eye(&follow, &ride);
            let mut ripple = 0_f64;
            let mut landing = 0_f64;
            let mut grade = 0_f64;
            for i in 0..=4*hz {
                let t = f64::from(i)*dt;
                let wave = guns_core::math::TAU * 6.;
                let (height, speed) = if i < hz {
                    (0.04 * guns_core::math::sin(wave*t), 0.04 * wave * guns_core::math::cos(wave*t))
                } else if i < 3*hz {
                    (-6. * (t-1.), -6.)
                } else { (-12., 0.) };
                ride.floor = v3(0., height, t*30.);
                ride.vel.y = speed;
                follow.follow(&ride, [0.; 2], dt);
                let y = eye(&follow, &ride) - base;
                if (0.5..1.).contains(&t) { ripple = ripple.max(y.abs()); }
                if i == 3*hz-1 { grade = (y-height).abs(); }
                if i >= 3*hz { landing = landing.max((y-height).abs()); }
            }
            println!("{hz} Hz, grade lag {grade:.4} m, ripple {ripple:.4} m, landing {landing:.4} m");
            assert!(grade < 0.01 && ripple < 0.019 && landing < 0.34);
            assert!((eye(&follow, &ride) - base + 12.).abs() < 0.01);
        }
    }

    #[test]
    fn drift_is_continuous_through_walking_speed_and_broadside() {
        let yaw = |speed, degrees| {
            let mut ride = rally();
            ride.vel = Quat::from_axis_angle(V3::UP, deg(degrees)).forward() * speed;
            let mut follow = Follow::default();
            follow.follow(&ride, [0.;2], 1./60.);
            follow.behind(&ride, &|_,_| 0.).att.forward().heading()
        };
        for side in [-1., 1.] {
            let heading = 35. * side;
            assert!((15.0..18.0).contains(&(yaw(18.,20.*side)*side).to_degrees()));
            assert!((yaw(3.01,heading) - yaw(2.99,heading)).abs() < deg(0.3));
            assert!((yaw(18.,89.99*side) - yaw(18.,90.01*side)).abs() < deg(0.1));
            assert!(yaw(18.,90.*side) * side > deg(10.));
            assert!(yaw(18.,150.*side).abs() < 1e-8);
        }
    }

    #[test]
    fn banked_hairpin_keeps_the_low_corner_in_frame() {
        let make = &guns_flight::car::makes::RALLY;
        for hand in [-1.,1.] {
            let mut ride = rally();
            ride.vel = V3::FORWARD*4.5;
            ride.att = Quat::from_heading_pitch_bank(hand*deg(17.),deg(12.),hand*deg(8.));
            let mut f = Follow { heading:Some(0.), ..Default::default() };
            let hill = |_:f64,z:f64| if z < -4. { 2.8 } else { 0. };
            let plain = f.behind(&ride,&hill);
            let view = f.chase(&ride,make,&hill);
            assert_eq!(plain.eye,view.eye);
            assert!(view.att.forward().y < plain.att.forward().y);
            for x in [-0.5,0.5] {
                let corner = ride.floor+ride.att.rotate(v3(x*make.wide,0.,-make.tail))-view.eye;
                let down = atan2(-corner.dot(view.att.up()),corner.dot(view.att.forward()));
                assert!(down <= 0.401*view.fov_y, "{down}");
            }
            f.round[1] = 0.5;
            assert_eq!(f.chase(&ride,make,&hill).att,f.behind(&ride,&hill).att);
        }
    }

    #[test]
    fn a_crest_between_the_car_and_the_eye_clears_in_either_view() {
        let ride = rally();
        for look in [0., 0.6, -0.6] {
            let mut f = Follow::default();
            f.follow(&ride, [look,0.], 1.);
            let plain = f.behind(&ride, &|_,_| 0.);
            let centre = ride.floor + V3::UP * (0.5 * ride.up);
            let crest = centre.lerp(plain.eye, 0.6);
            let bank = f.behind(&ride, &|x,z| if (v3(x,0.,z)-crest.flat()).length() < 0.6 { 3.4 } else { 0. });
            assert!(centre.lerp(bank.eye, 0.6).y > 3.6);
            let aim = centre + V3::UP * (0.18 * ride.up);
            assert!(bank.att.forward().dot((aim-bank.eye).unit()) > 0.99999);
            assert!((bank.eye-plain.eye).flat().length() < 1e-8);
        }
    }
}
