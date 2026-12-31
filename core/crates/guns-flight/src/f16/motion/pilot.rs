//! Game control law for the clean subsonic model. The pilot asks for
//! normal load and stability-axis roll rate. Only the actuators can
//! change the forces. No attitude or velocity is set by the controller.
use super::*;
use crate::{Stick, Power};

impl Aircraft {
    /// Specific force in pilot axes, in g. Gravity is not felt in free fall.
    pub fn load(&self, positions: Controls) -> Option<V3> {
        if !positions.valid() { return None; }
        let change = self.change(positions)?;
        Some(self.att.unrotate(change.acceleration/G0+V3::UP))
    }

    /// Manual stick and pedal inputs. The shared dry detent is at 1.0,
    /// with a separate afterburner range. Speed hold is not a manual input.
    pub fn fly(&mut self, positions: &mut Controls, stick: Stick) -> Option<()> {
        let Power::Lever(throttle) = stick.power else { return None };
        if ![stick.pitch,stick.roll,stick.yaw,throttle].iter().all(|x| x.is_finite())
            || stick.g.is_some_and(|g| !g.is_finite()) { return None; }
        let lever = if throttle<=1.0 { 0.77*throttle.max(0.0) }
            else { 0.77+0.23*((throttle-1.0)/(crate::f22::LEVER_MAX-1.0)).min(1.0) };
        let load = self.load(*positions)?;
        let flow = self.att.unrotate(self.vel);
        let speed = self.vel.length();
        let alpha = atan2(-flow.y,flow.z);
        let beta = atan2(flow.x,(flow.z*flow.z+flow.y*flow.y).sqrt());
        let (s,c) = sin_cos(alpha);
        let V3 { x:p,y:q,z:r } = self.rates;
        let gravity = self.att.unrotate(V3::UP);
        let pitch = stick.pitch.clamp(-1.0,1.0);
        let request = stick.g.unwrap_or(1.0+pitch*if pitch>=0.0 { 8.0 } else { 2.0 }).clamp(-1.0,9.0);
        let qs = 0.5*Atmosphere::Standard.at(self.pos.y).density*speed*speed*AREA;
        // Estimate the incidence change from the local normal-force slope.
        // Centred stick asks for one g perpendicular to flight, preserving trim.
        let slope = 3.6*qs/(MASS*G0);
        let normal = load.y*c+load.z*s;
        let incidence = (alpha+(request-normal)/slope).clamp(deg(-6.0),deg(23.0));
        let path_rate = G0*(normal-gravity.y*c-gravity.z*s)/speed;
        // Stay within the stabilator's slew authority. A large rate error
        // otherwise drives it stop to stop after a full pull and release.
        // Roll through sideslip changes incidence even at a constant pitch rate.
        let gain = 2.2 + 0.8*((request-5.0)/4.0).clamp(0.0,1.0)
            + 0.3*(1.0-(request-1.0).abs()).max(0.0) + 0.45*(1.0-request).clamp(0.0,1.0);
        let pitch_rate = path_rate+gain*(incidence-alpha)+(p*c+r*s)*beta;
        let roll = deg(160.0)*stick.roll.clamp(-1.0,1.0);
        let yaw = 2.5*beta+deg(12.0)*stick.yaw.clamp(-1.0,1.0);
        let desired = v3(9.0*(roll*c-yaw*s-p),6.0*(pitch_rate-q),6.0*(roll*s+yaw*c-r));

        // Evaluate local authority using the same moment tables as flight.
        // Solve the coupled roll/yaw pair together so a roll does not
        // command the nose to swing away from the flight path.
        let neutral = Controls { lever, tail:0.0, aileron:0.0, rudder:0.0 };
        let base = self.change(neutral)?.angular;
        let need = desired-base;
        let da = self.change(Controls { aileron:deg(20.), ..neutral })?.angular-base;
        let dr = self.change(Controls { rudder:deg(30.), ..neutral })?.angular-base;
        let det = da.x*dr.z-dr.x*da.z;
        if det.abs()<1e-9 { return None; }
        let aileron = deg(20.)*((need.x*dr.z-need.z*dr.x)/det).clamp(-1.,1.);
        let rudder = deg(30.)*((need.z*da.x-need.x*da.z)/det).clamp(-1.,1.);
        // Pitch moment is piecewise linear. Search from neutral outwards
        // in the commanded direction, stopping at the aerodynamic limit.
        let half = -deg(12.)*need.y.signum();
        let authority = |tail| Some(self.change(Controls { tail, ..neutral })?.angular.y-base.y);
        let first = authority(half)?;
        let tail = if need.y.abs()<=first.abs() {
            half*(need.y/first).clamp(0.,1.)
        } else {
            let second = authority(2.0*half)?;
            half*(1.0+((need.y-first)/(second-first)).clamp(0.,1.))
        };
        self.step_command(positions,Controls { tail,aileron,rudder,lever })
    }
}
