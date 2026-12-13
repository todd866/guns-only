//! Stateless pilot control laws. Signed stick travel is ±10 million units.
//! No allocator, clock, input device or scene state crosses the wasm boundary.
pub const FULL: i32 = 10_000_000;

/// Approach a target without overshoot. See Slew.lean for the integer model.
/// Normalise *before* arithmetic so all intermediate values fit in i32.
#[no_mangle]
pub extern "C" fn slew(position: i32, target: i32, budget: i32) -> i32 {
    let x = position.clamp(-FULL, FULL);
    let y = target.clamp(-FULL, FULL);
    let step = budget.clamp(0, 2 * FULL);
    x + (y - x).clamp(-step, step)
}

/// A held lever has no spring. Releasing it or opposing equal inputs holds position.
#[no_mangle]
pub extern "C" fn lever(position: i32, travel: i32) -> i32 {
    position
        .clamp(0, FULL)
        .saturating_add(travel)
        .clamp(0, FULL)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stops_reversals_and_malformed_inputs() {
        for x in [i32::MIN, -FULL, -1, 0, 1, FULL, i32::MAX] {
            for y in [i32::MIN, -FULL, -1, 0, 1, FULL, i32::MAX] {
                for d in [-1, 0, 1, FULL, 2 * FULL, i32::MAX] {
                    let p = x.clamp(-FULL, FULL);
                    let q = y.clamp(-FULL, FULL);
                    let z = slew(x, y, d);
                    assert!((p.min(q)..=p.max(q)).contains(&z));
                    assert_eq!((z - p).abs(), d.max(0).min((q - p).abs()));
                    assert_eq!(
                        lever(x, y) as i64,
                        (x.clamp(0, FULL) as i64 + y as i64).clamp(0, FULL as i64)
                    );
                }
            }
        }
    }
}

/// Distances in centimetres. Negative means no stable landing was measured.
#[no_mangle]
pub extern "C" fn pad_score(cm: i32) -> i32 {
    if cm < 0 { return -1; }
    100 - (cm - 100).clamp(0, 1000) / 10
}

#[no_mangle]
pub extern "C" fn hover_tier(ms: i32) -> i32 {
    (ms >= 5000) as i32 + (ms >= 15000) as i32 + (ms >= 30000) as i32
}

/// Combine the best uninterrupted hover and closest stable landing of this sortie.
/// A negative distance means there was no counted landing.
#[no_mangle]
pub extern "C" fn circuit_rank(ms: i32, cm: i32) -> i32 {
    let precision = match cm {
        0..=100 => 3,
        101..=300 => 2,
        301..=500 => 1,
        _ => 0,
    };
    hover_tier(ms).min(precision)
}

/// Round half-points in the pilot's favour. Widen before subtracting or taking abs.
#[no_mangle]
pub extern "C" fn final_score(recovered: i32, flare_cm: i32, sink_cms: i32, cross_cm: i32) -> i32 {
    if recovered != 1 { return -1; }
    let cost = (flare_cm as i64 - 23500).abs()
        + 20 * (sink_cms as i64 - 100).max(0)
        + 4 * (cross_cm as i64).abs();
    100 - ((cost + 99) / 200).min(100) as i32
}

#[test]
fn recovery_boundaries() {
    assert_eq!(final_score(0, 23500, 100, 0), -1);
    assert_eq!(final_score(1, 23500, 100, 0), 100);
    assert_eq!(final_score(1, i32::MIN, i32::MAX, i32::MIN), 0);
    assert_eq!(pad_score(i32::MIN), -1);
    assert_eq!(pad_score(i32::MAX), 0);
    assert_eq!(hover_tier(29999), 2);
}
