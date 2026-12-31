//! Freight shared by two linked mining pods. Only deposited ore counts toward a contract.

use crate::mine::table::ship;

pub const HOLD: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contract {
    pub number: u32,
    pub delivered: u32,
    pub quota: u32,
}

impl Default for Contract {
    fn default() -> Self {
        Self { number: 1, delivered: 0, quota: HOLD }
    }
}

impl Contract {
    /// The first four jobs cost 12, 18, 24 and 30. All later jobs take 36.
    /// Restore in bounded time even if the save came from another machine.
    pub fn from_bank(total: u32) -> Self {
        let mut job = Self::default();
        for _ in 0..4 {
            if total < job.delivered + job.quota { break; }
            job.delivered += job.quota;
            job.number += 1;
            job.quota += HOLD / 2;
        }
        let left = total - job.delivered;
        job.number += left / job.quota;
        job.delivered = left % job.quota;
        job
    }

    pub fn saved(bytes: &[u8]) -> u32 {
        std::str::from_utf8(bytes).unwrap_or_default().lines()
            .find_map(|s| s.strip_prefix("mine-bank ")?.parse::<u32>().ok()).unwrap_or(0)
    }

    /// Both pods can arrive on the same tick. Carry every excess unit into the next job.
    pub fn deposit(&mut self, ore: u32) -> bool {
        let old = self.number;
        self.delivered += ore;
        while self.delivered >= self.quota {
            self.delivered -= self.quota;
            self.number += 1;
            self.quota = (self.quota + HOLD / 2).min(3 * HOLD);
        }
        self.number != old
    }

    pub fn mass(load: u32) -> f64 {
        ship::MASS + ship::LOAD * f64::from(load) / f64::from(HOLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_matches_every_deposit() {
        let mut live = Contract::default();
        for total in 0..1_000 {
            assert_eq!(Contract::from_bank(total), live);
            live.deposit(1);
        }
        assert_eq!(Contract::saved(b"begun yes\nmine-bank 38\n"), 38);
        assert_eq!(Contract::saved(b"mine-bank -7\n"), 0);
        assert_eq!(Contract::from_bank(u32::MAX).quota, 36);
    }

    #[test]
    fn simultaneous_delivery_preserves_surplus() {
        let mut job = Contract::default();
        assert!(!job.deposit(11));
        assert!(job.deposit(2 * HOLD));
        assert_eq!(job, Contract { number: 3, delivered: 5, quota: 24 });
        assert_eq!(Contract::mass(0), ship::MASS);
        assert_eq!(Contract::mass(HOLD), ship::MASS + ship::LOAD);
    }
}
