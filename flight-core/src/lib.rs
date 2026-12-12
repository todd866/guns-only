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
