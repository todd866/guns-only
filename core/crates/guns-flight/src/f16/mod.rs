//! Clean F-16 research configuration. Coupled flight and a vertical-plane reference,
//! with a fixed 35 percent reference CG. Aircraft::fly applies the game control law.
//! Aircraft::step replays positions. SI, radians, trailing edge down positive.
mod data;
mod motion;
pub use motion::{Aircraft, Controls, gear_drag, on_wheels};

use crate::Atmosphere;
use guns_core::DT;
use guns_core::math::{G0, lerp, sin_cos, wrap_pi};
use guns_core::units::{FT, LBF, deg, to_deg, to_ft};

const AREA: f64 = 300.0 * FT * FT;
const CHORD: f64 = 11.32 * FT;
const SLUG: f64 = LBF / FT;
pub const MASS: f64 = SLUG / 0.00157;
const PITCH_INERTIA: f64 = 55_814.0 * SLUG * FT * FT;

/// Cell and fraction on a uniformly spaced axis, including the upper endpoint.
fn cell(index: f64, last: usize) -> (usize,f64) {
    let x = index.clamp(0.0,last as f64);
    let lower = (x as usize).min(last-1);
    (lower,x-lower as f64)
}

/// Installed net thrust. Inlet drag can exceed gross thrust at idle.
fn deck(height: f64, mach: f64) -> [f64;3] {
    let (i,h) = cell(to_ft(height)/10000.0,5);
    let (j,m) = cell(mach*5.0,5);
    std::array::from_fn(|setting| {
        let row = |n: usize| {
            let at = |column: usize| f64::from(data::ENGINE[n][column][setting]);
            lerp(at(j),at(j+1),m)
        };
        lerp(row(i),row(i+1),h)*LBF
    })
}

/// Normalised lever travel, with the dry detent at 77 percent. The
/// engine state is percent power, not percent RPM or percent thrust.
fn command(lever: f64) -> f64 {
    let dry = 50.0*(lever/0.77).max(0.0);
    if lever <= 0.77 { dry } else { 50.0+50.0*((lever-0.77)/0.23).min(1.0) }
}

fn spool_rate(power: f64, lever: f64) -> f64 {
    let demand = command(lever);
    // Crossing the detent first moves the core toward a transfer point.
    let target = match (power>=50.0,demand>=50.0) {
        (true,false) => 40.0,
        (false,true) => 60.0,
        _ => demand,
    };
    let rate = if power>=50.0 { 5.0 } else { (1.9-0.036*(target-power)).clamp(0.1,1.0) };
    rate*(target-power)
}

fn thrust(values: [f64;3], power: f64) -> f64 {
    let (i,t) = cell(power/50.0,2);
    lerp(values[i],values[i+1],t)
}

/// Body-axis axial force, downward force, and nose-up pitching moment
/// coefficients. Reduced pitch rate is q times mean chord over twice TAS.
fn coefficients(alpha: f64, tail: f64, rate: f64) -> [f64;3] {
    symmetric(alpha,tail,rate,0.0)
}

fn symmetric(alpha: f64, tail: f64, rate: f64, beta: f64) -> [f64;3] {
    let (i,t) = cell((to_deg(alpha)+10.0)/5.0,11);
    let (j,u) = cell((to_deg(tail)+24.0)/12.0,4);
    let slip = to_deg(beta)/57.3;
    let station = |n: usize| {
        let [cz,xq,zq,mq] = data::RATE[n];
        let [x,m] = data::STATIC[n].map(|v| lerp(f64::from(v[j]),f64::from(v[j+1]),u)*0.001);
        [x+xq*rate,cz*(1.0-slip*slip)-0.19*to_deg(tail)/25.0+zq*rate,m+mq*rate]
    };
    let (a,b) = (station(i),station(i+1));
    std::array::from_fn(|n| lerp(a[n],b[n],t))
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Flight {
    pub distance: f64,
    pub height: f64,
    pub speed: f64,
    pub path: f64,
    pub pitch: f64,
    pub pitch_rate: f64,
    pub power: f64,
}

#[derive(Clone,Copy,Debug)]
pub struct Trim {
    pub flight: Flight,
    pub tail: f64,
    pub lever: f64,
}

#[derive(Clone,Copy,Debug)]
pub struct Loads {
    pub thrust: f64,
    pub forward: f64,
    pub normal: f64,
    pub pitch_moment: f64,
}

impl Flight {
    /// Find zero pitching moment and vertical acceleration, then solve
    /// the two engine segments for the remaining axial force. Never
    /// report a saturated control or an extrapolated point as level trim.
    pub fn level(height: f64, speed: f64) -> Option<Trim> {
        if !(0.0..=50_000.0*FT).contains(&height) { return None; }
        let air = Atmosphere::Standard.at(height);
        if !(speed>0.0 && speed<=air.sound) { return None; }
        let pressure_area = 0.5*air.density*speed*speed*AREA;
        let balance = |a| {
            let mut lo = deg(-24.0);
            let mut hi = deg(24.0);
            for _ in 0..42 {
                let tail = 0.5*(lo+hi);
                if coefficients(a,tail,0.0)[2]>0.0 { lo=tail; } else { hi=tail; }
            }
            let tail = 0.5*(lo+hi);
            let [x,z,m] = coefficients(a,tail,0.0);
            let (s,c) = sin_cos(a);
            (-z*pressure_area-MASS*G0*c,MASS*G0*s-x*pressure_area,tail,m)
        };
        let (mut lo,mut hi) = (deg(-10.0),deg(25.0));
        if balance(lo).0>0.0 || balance(hi).0<0.0 { return None; }
        for _ in 0..44 {
            let a = 0.5*(lo+hi);
            if balance(a).0<0.0 { lo=a; } else { hi=a; }
        }
        let pitch = 0.5*(lo+hi);
        let (vertical,required,tail,moment) = balance(pitch);
        if vertical.abs()>1e-5 || moment.abs()>1e-9 { return None; }
        let engine = deck(height,speed/air.sound);
        for (i,pair) in engine.windows(2).enumerate() {
            let part = (required-pair[0])/(pair[1]-pair[0]);
            if !(0.0..=1.0).contains(&part) { continue; }
            let lever = if i==0 { 0.77*part } else { 0.77+0.23*part };
            let flight = Flight { distance:0.0,height,speed,path:0.0,pitch,pitch_rate:0.0,power:command(lever) };
            return Some(Trim { flight, tail, lever });
        }
        None
    }

    /// Invalid samples stop a research run instead of silently extending
    /// the engine or aerodynamic tables beyond their measured axes.
    pub fn loads(&self, tail: f64) -> Option<Loads> {
        let a = wrap_pi(self.pitch-self.path);
        if !(deg(-10.0)..=deg(45.0)).contains(&a) || tail.abs()>deg(24.0) || !tail.is_finite()
            || !(0.0..=50_000.0*FT).contains(&self.height) || !(0.0..=100.0).contains(&self.power)
            || !self.pitch_rate.is_finite() { return None; }
        let air = Atmosphere::Standard.at(self.height);
        if !(self.speed>0.0 && self.speed<=air.sound) { return None; }
        let pressure_area = 0.5*air.density*self.speed*self.speed*AREA;
        let [x,z,m] = coefficients(a,tail,0.5*CHORD*self.pitch_rate/self.speed);
        let thrust = thrust(deck(self.height,self.speed/air.sound),self.power);
        Some(Loads { thrust, forward: x*pressure_area+thrust, normal: -z*pressure_area,
            pitch_moment: m*pressure_area*CHORD })
    }

    // Sample rates at another state, always advancing from the original
    // tick boundary. The midpoint captures the initial pitch acceleration
    // and thrust change without a frame of delay.
    fn advance(&self, at: &Self, loads: Loads, lever: f64, dt: f64) -> Self {
        let (s,c) = sin_cos(at.pitch-at.path);
        let (rise,run) = sin_cos(at.path);
        let along = (loads.forward*c-loads.normal*s)/MASS-G0*rise;
        let across = (loads.forward*s+loads.normal*c)/MASS-G0*run;
        Self {
            distance: self.distance+dt*at.speed*run,
            height: self.height+dt*at.speed*rise,
            path: self.path+dt*across/at.speed,
            speed: self.speed+dt*along,
            pitch: self.pitch+dt*at.pitch_rate,
            pitch_rate: self.pitch_rate+dt*loads.pitch_moment/PITCH_INERTIA,
            power: self.power+dt*spool_rate(at.power,lever),
        }
    }

    /// One game tick with actual tail position and commanded throttle.
    /// Returns the midpoint loads. A failed tick leaves the last valid
    /// state intact, including when a table boundary is crossed mid-step.
    pub fn step(&mut self, tail: f64, lever: f64) -> Option<Loads> {
        if !(0.0..=1.0).contains(&lever) { return None; }
        let mid = self.advance(self,self.loads(tail)?,lever,0.5*DT);
        let loads = mid.loads(tail)?;
        let next = self.advance(&mid,loads,lever,DT);
        next.loads(tail)?;
        *self = next;
        Some(loads)
    }
}

#[cfg(test)]
mod tests;
