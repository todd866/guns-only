//! Deterministic random numbers. Every stream is named, so adding a draw to one system never
//! changes what another system sees.

/// SplitMix64: tiny, fast, passes BigCrush, and has no bad seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub const fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    /// An independent stream for one purpose, for example `Rng::stream(seed, "bandit-aim", 2)`.
    pub fn stream(seed: u64, name: &str, index: u64) -> Rng {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in name.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        let mut r = Rng(seed ^ h.rotate_left(17) ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        r.next_u64();
        r
    }
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 up to but not including 1.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    #[inline]
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    /// -1..1.
    #[inline]
    pub fn signed(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }
    /// A whole number from 0 up to but not including `n`.
    #[inline]
    pub fn below(&mut self, n: u32) -> u32 {
        (((self.next_u64() >> 32) * n as u64) >> 32) as u32
    }
    #[inline]
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    /// Standard normal, by Box and Muller.
    pub fn normal(&mut self) -> f64 {
        let u = 1.0 - self.unit();
        let v = self.unit();
        (-2.0 * crate::math::ln(u)).sqrt() * crate::math::cos(crate::math::TAU * v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_are_repeatable_and_separate() {
        let mut a = Rng::stream(7, "gun", 0);
        let mut b = Rng::stream(7, "gun", 0);
        let mut c = Rng::stream(7, "gun", 1);
        let mut d = Rng::stream(7, "aim", 0);
        let first = a.next_u64();
        assert_eq!(first, b.next_u64());
        assert_ne!(first, c.next_u64());
        assert_ne!(first, d.next_u64());
    }

    #[test]
    fn draws_have_the_right_shape() {
        let mut r = Rng::new(1);
        let n = 100_000;
        let (mut mean, mut var) = (0.0, 0.0);
        for _ in 0..n {
            let x = r.normal();
            mean += x;
            var += x * x;
        }
        assert!((mean / n as f64).abs() < 0.02 && (var / n as f64 - 1.0).abs() < 0.03);
        assert!((0..n).all(|_| r.below(6) < 6));
    }
}
