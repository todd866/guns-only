//! The simulation is SI throughout. Pilots read feet and knots, so conversions live here only.

pub const FT: f64 = 0.3048;
pub const NM: f64 = 1852.0;
pub const KT: f64 = NM / 3600.0;
pub const LB: f64 = 0.45359237;
pub const LBF: f64 = 4.4482216152605;

#[inline]
pub fn deg(d: f64) -> f64 {
    d * (core::f64::consts::PI / 180.0)
}
#[inline]
pub fn to_deg(r: f64) -> f64 {
    r * (180.0 / core::f64::consts::PI)
}
#[inline]
pub fn to_kt(mps: f64) -> f64 {
    mps / KT
}
#[inline]
pub fn to_ft(m: f64) -> f64 {
    m / FT
}
