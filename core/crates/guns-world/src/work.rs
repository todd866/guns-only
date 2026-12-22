//! Sharing long loops between processor cores where there are any to share with.

/// Fill `out` one row of `width` at a time. The answer must depend only on the row number, so that it
/// is the same however the rows are shared out.
pub fn rows<T: Send>(out: &mut [T], width: usize, fill: impl Fn(usize, &mut [T]) + Sync) {
    let count = out.len() / width;
    let hands = hands().min(count.max(1));
    if hands == 1 {
        out.chunks_mut(width).enumerate().for_each(|(i, row)| fill(i, row));
        return;
    }
    let each = count.div_ceil(hands);
    std::thread::scope(|s| {
        for (part, block) in out.chunks_mut(each * width).enumerate() {
            let fill = &fill;
            s.spawn(move || block.chunks_mut(width).enumerate().for_each(|(i, row)| fill(part * each + i, row)));
        }
    });
}

/// A browser page has one thread to compute on.
fn hands() -> usize {
    if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) }
}
