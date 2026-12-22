//! The borders of the old fields. The same sums as parcels.wgsl, so that hedges and poplars stand
//! exactly where the ground shows a border.

use super::bake::{chance, hash};

/// Metres between fields, roughly.
const PARCEL: f64 = 430.0;

pub struct Border {
    /// Metres to it, and the way there: east, north.
    pub away: f64,
    pub toward: [f64; 2],
    /// Belongs to this border and no other near by.
    pub number: u32,
}

impl Border {
    pub fn has_lane(&self) -> bool {
        self.number & 0xff < 95
    }

    pub fn has_hedge(&self) -> bool {
        (self.number >> 8) & 0xff < 105
    }

    /// A row of poplars, which is rare and shows from far off.
    pub fn has_poplars(&self) -> bool {
        (self.number >> 16) & 0xff < 22
    }
}

pub fn nearest_border(east: f64, north: f64) -> Border {
    let wander = |a: f64, b: f64, long: f64, short: f64| a + 26.0 * (b / long).sin() + 9.0 * (b / short + 1.3).sin();
    let q = [wander(east, north, 231.0, 71.0) / PARCEL, wander(north, east, 197.0, 83.0) / PARCEL];
    let first = q.map(|v| (v - 0.5).floor() as i32);
    let mut found = [0, 1, 2, 3].map(|k| {
        let cell = [first[0] + (k & 1), first[1] + (k >> 1)];
        let jitter = |seed| 0.25 + 0.5 * chance(hash(cell[0], cell[1], seed)) as f64;
        let middle = [cell[0] as f64 + jitter(401), cell[1] as f64 + jitter(402)];
        let d = [q[0] - middle[0], q[1] - middle[1]];
        (d[0] * d[0] + d[1] * d[1], middle, cell)
    });
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [(_, a, ia), (_, b, ib), ..] = found;
    let way = [b[0] - a[0], b[1] - a[1]];
    let long = (way[0] * way[0] + way[1] * way[1]).sqrt();
    let toward = way.map(|v| v / long);
    let away = (((a[0] + b[0]) * 0.5 - q[0]) * toward[0] + ((a[1] + b[1]) * 0.5 - q[1]) * toward[1]) * PARCEL;
    Border { away, toward, number: hash(ia[0] + ib[0], ia[1] + ib[1], 403) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_border_is_the_same_from_both_sides() {
        let mut crossed = 0;
        for i in 0..3000 {
            let (e, n) = (i as f64 * 37.7 - 40_000.0, i as f64 * 11.3 + 9_000.0);
            let b = nearest_border(e, n);
            if b.away > 20.0 {
                continue;
            }
            let over = nearest_border(e + b.toward[0] * b.away * 2.0, n + b.toward[1] * b.away * 2.0);
            // Where three fields meet, the nearest border may be another one.
            crossed += (over.number == b.number && (over.away - b.away).abs() < 6.0) as u32;
        }
        assert!(crossed > 200, "{crossed}");
    }
}
