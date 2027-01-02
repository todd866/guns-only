//! The light a fire throws on everything around it, got ready once a picture.
//!
//! Every dot of the country asks for it and nearly always nothing burns, so a dot may only be charged for a handful of sums:
//! each loop, root and power in there cost the television a fifth of a millisecond with no fire anywhere.

use guns_core::math;

/// Two lights, each as where it is (from the eye) with one over the square of its reach, and then its colour times its power.
pub type Hearths = [[f32; 4]; 4];

/// `fires` are the glows nearest the eye in kilowatts, `time` is for the flicker and `sun` is how high it stands: at night
/// the camera opens ten times as wide, and snow is to glow amber and not white.
pub fn hearths(fires: &[[f32; 4]; 4], time: f32, sun: f32) -> Hearths {
    let mut out = [[0.0; 4]; 4];
    if fires[0][3] <= 0.0 {
        return out;
    }
    let apart = |a: &[f32; 4], b: &[f32; 4]| (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum::<f32>();
    let alight = || fires.iter().take_while(|f| f[3] > 0.0);
    // The strongest and whatever lies furthest from it. The others add to the nearer of the two.
    let first = fires[0];
    let second = alight().skip(1).max_by(|a, b| apart(a, &first).total_cmp(&apart(b, &first))).copied();
    let mut sums = [[0.0f32; 4]; 2];
    for f in alight() {
        let s = &mut sums[usize::from(second.is_some_and(|s| apart(f, &s) < apart(f, &first)))];
        (0..3).for_each(|i| s[i] += f[i] * f[3]);
        s[3] += f[3];
    }
    let day = ((sun + 0.04) / 0.26).clamp(0.0, 1.0);
    let open = 0.11 + (0.65 - 0.11) * day * day * (3.0 - 2.0 * day);
    for (k, s) in sums.iter().enumerate().filter(|(_, s)| s[3] > 0.0) {
        let (t, n) = (f64::from(time), k as f64);
        let flicker = 0.90 + 0.10 * (math::sin(t * 4.3 + n * 2.1) * math::cos(t * 2.7 + n * 1.3)) as f32;
        let reach = (s[3].sqrt() * 0.55 + 10.0).clamp(12.0, 56.0);
        let power = (s[3] * 0.001).powf(0.52) * 1.65 * flicker * open;
        out[2 * k] = [s[0] / s[3], s[1] / s[3], s[2] / s[3], 1.0 / (reach * reach)];
        out[2 * k + 1] = [1.55 * power, 0.39 * power, 0.045 * power, 0.0];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_burns_and_nothing_is_lit() {
        assert_eq!(hearths(&[[0.0; 4]; 4], 3.0, 0.4), [[0.0; 4]; 4]);
    }

    /// Two houses stay two lights, and the two ends of one burning house go together.
    #[test]
    fn near_fires_are_one_light_and_far_ones_two() {
        let h = hearths(&[[0.0, 0.0, 10.0, 4000.0], [40.0, 0.0, 10.0, 1000.0], [4.0, 0.0, 10.0, 4000.0], [0.0; 4]], 0.0, 0.5);
        assert!((h[0][0] - 2.0).abs() < 1e-4 && (h[2][0] - 40.0).abs() < 1e-4, "{h:?}");
        assert!(h[1][0] > h[3][0] && h[3][0] > 0.0);
    }

    #[test]
    fn one_fire_is_one_light_and_darker_at_night() {
        let fire = [[1.0, 2.0, 3.0, 500.0], [0.0; 4], [0.0; 4], [0.0; 4]];
        let (day, night) = (hearths(&fire, 0.0, 0.5), hearths(&fire, 0.0, -0.3));
        assert_eq!(day[2], [0.0; 4]);
        assert!(day[1][0] > 5.0 * night[1][0] && night[1][0] > 0.0);
    }
}
