//! Road drainage in survey coordinates. Each wheel samples the same
//! depressions the driver can see, regardless of view or simulation time.
use crate::noise::{chance, hash};
use guns_core::math::smoothstep;

include!("water_limits.rs");

const CELL: f32 = 5.;
const SEED: u32 = 713;
const START: f32 = 0.53;
const FULL: f32 = 0.81;

fn retain(wet: u32, lift: u32) -> u32 {
    1000 - wet.min(WET_LIMIT) - lift.min(LIFT_LIMIT)
}

/// Use the renderer's precision, including floor on negative map coordinates.
pub fn pool([x,z]: [f64;2]) -> f64 {
    let axis = |m: f64| {
        let point = m as f32 / CELL;
        let cell = point.floor();
        let t = point - cell;
        (cell as i32, t*t*(3.-2.*t))
    };
    let (i, u) = axis(x);
    let (j, v) = axis(z);
    let row = |y| {
        let left = chance(hash(i,y,SEED));
        left + u * (chance(hash(i+1,y,SEED)) - left)
    };
    let a = row(j);
    smoothstep(f64::from(a + v*(row(j+1)-a)), f64::from(START), f64::from(FULL))
}

/// Multiplicative grip and additional rolling resistance. The speed
/// envelope is game tuning, not an estimate of tyre pressure or tread.
pub fn response(wet: f64, loose: f64, depth: f64, speed: f64) -> (f64, f64) {
    let rain = wet.clamp(0.,1.);
    let water = rain * rain * (1. - loose) * depth * smoothstep(speed.abs(), 12., 32.);
    let base = ((95. + 35.*loose) * rain).round() as u32;
    let lift = (f64::from(LIFT_LIMIT) * water).round() as u32;
    (f64::from(retain(base,lift)) / 1000., 0.012 * water)
}

pub fn wgsl() -> String {
    format!("const POOL_CELL = {CELL:.3}; const POOL_SEED = {SEED}u; const POOL_LOW = {START:.3}; const POOL_HIGH = {FULL:.3};")
}

#[test]
fn water_only_lifts_fast_paved_contacts() {
    assert_eq!(response(0.,0.,1.,50.), (1.,0.));
    assert_eq!(response(1.,0.,1.,12.), (0.905,0.));
    assert_eq!(response(1.,0.,1.,-32.), (0.715,0.012));
    assert_eq!(response(1.,1.,1.,50.), (0.870,0.));
    assert_eq!(response(1.,0.,0.,50.), (0.905,0.));
    let mut last = 1.;
    for speed in 0..=100 {
        let (grip, _) = response(1.,0.,1., f64::from(speed));
        assert!(grip <= last && grip >= 0.715);
        last = grip;
    }
}

#[test]
fn tread_width_and_wheelbase_can_straddle_water() {
    let mut split = 0;
    for i in -500..500 {
        let z = f64::from(i) * 0.25;
        let l = pool([1.7,z]);
        let r = pool([3.3,z]);
        if (l-r).abs() > 0.5 { split += 1; }
        assert!((l-pool([1.7,z+0.001])).abs() < 0.003);
    }
    assert!(split > 20 && split < 600);
}
