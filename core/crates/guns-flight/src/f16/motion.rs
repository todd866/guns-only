//! Clean, still-air rigid body. Use world velocities so crossing vertical
//! needs neither Euler angle rates nor a switch of reference frames.
mod pilot;
use super::*;
use guns_core::{Quat, V3, v3};
use guns_core::math::{atan2, lag};

const SPAN: f64 = 30.0*FT;
const INERTIA: f64 = SLUG*FT*FT;

/// Actual surface positions in radians, not stick commands. The source
/// convention gives a left roll for positive aileron and left yaw for
/// positive rudder. Throttle is normalised lever travel.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Controls {
    pub tail: f64,
    pub aileron: f64,
    pub rudder: f64,
    pub lever: f64,
}

// Exact solution for a held demand. A large move starts at the rate
// limit and can enter the exponential part midway through a tick.
fn travel(start: f64, demand: f64, rate: f64, dt: f64) -> f64 {
    const TAU: f64 = 0.0495;
    let error = demand-start;
    let linear = (error.abs()/rate-TAU).clamp(0.0,dt);
    let at = start+rate.copysign(error)*linear;
    lerp(at,demand,lag(dt-linear,TAU))
}

impl Controls {
    fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.lever) && (0.0..=deg(24.)).contains(&self.tail.abs())
            && (0.0..=deg(20.)).contains(&self.aileron.abs()) && (0.0..=deg(30.)).contains(&self.rudder.abs())
    }

    fn moving(self, demand: Self, dt: f64) -> Self {
        Self {
            tail: travel(self.tail,demand.tail,deg(60.),dt),
            aileron: travel(self.aileron,demand.aileron,deg(80.),dt),
            rudder: travel(self.rudder,demand.rudder,deg(120.),dt),
            // The single-engine spool model already filters lever demand.
            lever: demand.lever,
        }
    }
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Aircraft {
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Right roll, nose up and right yaw in radians per second.
    pub rates: V3,
    pub power: f64,
    pub game: bool,
}

impl Trim {
    pub fn aircraft(self, heading: f64) -> (Aircraft,Controls) {
        let f = self.flight;
        let plane = Aircraft {
            pos: V3::UP*f.height, vel: V3::from_heading(heading,0.0)*f.speed,
            att: Quat::from_heading_pitch_bank(heading,f.pitch,0.0), rates: V3::ZERO, power: f.power, game: false,
        };
        (plane, Controls { tail:self.tail, aileron:0.0, rudder:0.0, lever:self.lever })
    }
}

// Static moments are odd in sideslip. The control increments have
// their own signed grid and are not mirrored about the centre row.
fn lateral(alpha: f64, beta: f64, roll: f64, yaw: f64, controls: Controls) -> V3 {
    let (i,u) = cell((to_deg(alpha)+10.0)/5.0,11);
    let b = to_deg(beta);
    let sample = |grid: &[[i16;12];7], axis| {
        let (j,t) = cell(axis,6);
        let row = |k: usize| lerp(f64::from(grid[k][i]),f64::from(grid[k][i+1]),u);
        lerp(row(j),row(j+1),t)*0.001
    };
    let a = controls.aileron/deg(20.0);
    let r = controls.rudder/deg(30.0);
    let axis = 3.0+b/10.0;
    let moment = |base,da,dr| b.signum()*sample(base,b.abs()/5.0)+a*sample(da,axis)+r*sample(dr,axis);
    let [yp,yr,lp,lr,np,nr] = std::array::from_fn(|k| lerp(data::LATERAL[i][k],data::LATERAL[i+1][k],u));
    v3(-0.02*b+0.021*a+0.086*r+yp*roll+yr*yaw,
       moment(&data::CL,&data::DLDA,&data::DLDR)+lp*roll+lr*yaw,
       moment(&data::CN,&data::DNDA,&data::DNDR)+np*roll+nr*yaw)
}

// Solve I w' = torque - w cross (I w + rotor momentum) in the
// reference's forward/right/down axes. Keep product of inertia Ixz.
fn rotation(rates: V3, torque: V3) -> V3 {
    let (xx,yy,zz,xz) = (9496.0*INERTIA,PITCH_INERTIA,63100.0*INERTIA,982.0*INERTIA);
    let V3 { x:p,y:q,z:r } = rates;
    let momentum = v3(xx*p-xz*r+160.0*INERTIA,yy*q,zz*r-xz*p);
    let net = torque-rates.cross(momentum);
    let det = xx*zz-xz*xz;
    v3((zz*net.x+xz*net.z)/det,net.y/yy,(xz*net.x+xx*net.z)/det)
}

struct Change {
    acceleration: V3,
    angular: V3,
    power: f64,
}

impl Aircraft {
    fn change(&self, c: Controls) -> Option<Change> {
        if !self.pos.is_finite() || !self.rates.is_finite() || !self.att.is_finite()
            || (self.att.length_sq()-1.0).abs()>1e-8 || !(0.0..=100.0).contains(&self.power)
            || !self.game && !(0.0..=50_000.0*FT).contains(&self.pos.y) { return None; }
        let air = Atmosphere::Standard.at(self.pos.y);
        let speed = self.vel.length();
        if !(speed>0.0 && (self.game || speed<=air.sound)) { return None; }
        let body = self.att.unrotate(self.vel);
        let alpha = atan2(-body.y,body.z);
        let beta = atan2(body.x,(body.z*body.z+body.y*body.y).sqrt());
        if !self.game && (!(deg(-10.)..=deg(45.)).contains(&alpha) || beta.abs()>deg(30.)) { return None; }
        let alpha = alpha.clamp(deg(-10.), deg(45.));
        let beta = beta.clamp(deg(-30.), deg(30.));
        let scale = 0.5/speed;
        let [x,z,m] = symmetric(alpha,c.tail,CHORD*self.rates.y*scale,beta);
        let side = lateral(alpha,beta,SPAN*self.rates.x*scale,SPAN*self.rates.z*scale,c);
        let qs = 0.5*air.density*speed*speed*AREA;
        let engine = thrust(deck(self.pos.y,speed/air.sound),self.power);
        // Provisional transonic drag rise, along the airflow. Hold the
        // last engine table row above the reference ceiling.
        let wave = if self.game { ((speed/air.sound-0.85)/0.15).clamp(0.,1.) } else { 0. };
        let force = v3(side.x*qs,-z*qs,x*qs+engine) - body.unit()*qs*0.09*wave*wave;
        let torque = v3(SPAN*side.y,CHORD*m,SPAN*side.z)*qs;
        Some(Change {
            acceleration: self.att.rotate(force)/MASS-V3::UP*G0,
            angular: rotation(self.rates,torque),
            power: spool_rate(self.power,c.lever),
        })
    }

    fn advance(&self, at: Self, d: Change, dt: f64) -> Self {
        // Body axes in the game are right/up/forward, left handed.
        let V3 { x:p,y:q,z:r } = at.rates;
        let spin = at.att*Quat::new(0.0,-q,r,-p);
        Self {
            pos: self.pos+at.vel*dt, vel: self.vel+d.acceleration*dt,
            att: self.att.plus(spin.scale(0.5*dt)).normalized(),
            rates: self.rates+d.angular*dt, power: self.power+d.power*dt, game: self.game,
        }
    }

    /// Replay measured positions held constant for one tick.
    pub fn step(&mut self, c: Controls) -> Option<()> {
        if !c.valid() { return None; }
        self.integrate(c,c,c)
    }

    /// Advance commanded surfaces and the airframe together. Initialise
    /// positions from Trim::aircraft and retain them between ticks.
    pub fn step_command(&mut self, positions: &mut Controls, demand: Controls) -> Option<()> {
        if !positions.valid() || !demand.valid() { return None; }
        let start = Controls { lever:demand.lever, ..*positions };
        let mid = start.moving(demand,0.5*DT);
        let end = start.moving(demand,DT);
        self.integrate(start,mid,end)?;
        *positions = end;
        Some(())
    }

    fn integrate(&mut self, start: Controls, middle: Controls, end: Controls) -> Option<()> {
        let mid = self.advance(*self,self.change(start)?,DT*0.5);
        let next = self.advance(mid,mid.change(middle)?,DT);
        next.change(end)?;
        *self = next;
        Some(())
    }
}

impl Aircraft {
    /// Copy the measured state to the game's shared instrument and camera carrier.
    pub fn instruments(&self, actual: Controls, jet: &mut crate::Jet) -> Option<()> {
        let felt = self.load(actual)?;
        jet.day = Atmosphere::Standard;
        jet.mass = MASS;
        jet.fuel = None;
        jet.take_after(self.pos,self.vel,self.att,self.rates,self.vel);
        jet.g = felt.y;
        jet.lift_g = felt.y;
        jet.spool = lever_units(self.power);
        jet.thrust = thrust(deck(self.pos.y,jet.mach()),self.power);
        Some(())
    }
}

/// The same engine deck on the runway. The shared tyre model supplies the
/// contact forces. No low-speed division by airspeed or F-22 engine step.
pub fn on_wheels(jet: &mut crate::Jet, pitch: f64, power: &mut f64, actual: Controls) -> (f64,f64) {
    *power = (*power + DT*spool_rate(*power,actual.lever)).clamp(0.,100.);
    jet.thrust = thrust(deck(jet.pos.y,jet.mach()),*power);
    jet.spool = lever_units(*power);
    let [x,z,_] = coefficients(pitch,actual.tail,0.);
    let (s,c) = sin_cos(pitch);
    let qs = jet.dynamic_pressure()*AREA;
    (qs*(x*s-z*c),qs*(-x*c-z*s+GEAR_DRAG))
}

/// Provisional game drag increment at full extension, outside the clean tables.
const GEAR_DRAG: f64 = 0.025;

pub fn gear_drag(jet: &crate::Jet) -> f64 {
    jet.dynamic_pressure()*AREA*GEAR_DRAG*jet.gear.leg/MASS
}

fn lever_units(power: f64) -> f64 {
    if power <= 50. { power/50. } else { 1.+(power/50.-1.)*(crate::f22::LEVER_MAX-1.) }
}
