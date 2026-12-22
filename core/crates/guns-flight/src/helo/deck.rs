//! A plain small warship's stern, with somewhere to land: how it moves on the sea, and what of it is under
//! a place. The ship is invented. The renderer's model is built from the same numbers.

use super::wheels::{Below, Under};
use guns_core::math::{TAU, sin_cos};
use guns_core::units::deg;
use guns_core::{Quat, V3, v3};

/// Blocks that make up the ship, for standing on and for flying into: from and to along its length from
/// the middle, forward positive; half its width; and the height of its top above the waterline. Metres.
pub const BLOCKS: [(f64, f64, f64, f64); 6] = [
    DECK,
    // The hangar, whose door faces the deck.
    (-31.0, -17.0, 6.0, 11.4),
    // Funnel and mast, bridge, foredeck, and the bow where it narrows.
    (-17.0, 2.0, 5.0, 14.5),
    (2.0, 19.0, 6.8, 16.5),
    (19.0, 45.0, 6.4, 6.6),
    (45.0, 59.0, 3.2, 7.6),
];
pub const DECK: (f64, f64, f64, f64) = (-59.0, -31.0, 7.2, 5.4);
/// Where the helicopter should stand, ship axes: the circle on the deck, and half its width.
pub const CIRCLE: V3 = v3(0.0, DECK.3, -46.5);
pub const CIRCLE_RADIUS: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// Middle of the ship at the waterline when the clock was at zero.
    pub from: V3,
    pub heading: f64,
    /// Through the water, m/s.
    pub speed: f64,
    /// How much it moves: 1 is the 3 degrees of roll and 2 of pitch that the first deck trials of this
    /// class of helicopter were worked out for (Naval Air Test Center, 1984).
    pub sea: f64,
}

/// Where a ship is and how it moves at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Afloat {
    pub pos: V3,
    pub att: Quat,
    pub vel: V3,
    /// Turning, in the sense of the cross product, world axes, rad/s.
    pub spin: V3,
    level: f64,
}

/// Three waves of different length for each motion: size and seconds. Nothing repeats for minutes, and
/// there are quiet spells to land in.
const ROLL: [(f64, f64); 3] = [(1.7, 10.7), (0.9, 8.3), (0.4, 14.9)];
const PITCH: [(f64, f64); 3] = [(1.1, 6.9), (0.6, 8.7), (0.3, 5.3)];
const HEAVE: [(f64, f64); 3] = [(0.55, 7.7), (0.35, 6.1), (0.15, 10.3)];

/// The sum of some waves and how fast it changes.
fn swell(waves: &[(f64, f64); 3], time: f64, start: f64) -> (f64, f64) {
    waves.iter().enumerate().fold((0.0, 0.0), |(at, rate), (i, (size, seconds))| {
        let w = TAU / seconds;
        let (s, c) = sin_cos(w * time + start + 1.9 * i as f64);
        (at + size * s, rate + size * w * c)
    })
}

impl Ship {
    pub fn at(&self, time: f64) -> Afloat {
        let (roll, roll_rate) = swell(&ROLL, time, 0.4);
        let (pitch, pitch_rate) = swell(&PITCH, time, 2.2);
        let (heave, heave_rate) = swell(&HEAVE, time, 4.0);
        let ahead = V3::from_heading(self.heading, 0.0);
        let att = Quat::from_heading_pitch_bank(self.heading, deg(pitch) * self.sea, deg(roll) * self.sea);
        Afloat {
            pos: self.from + ahead * (self.speed * time) + V3::UP * (heave * self.sea),
            att,
            vel: ahead * self.speed + V3::UP * (heave_rate * self.sea),
            spin: att.right() * (-deg(pitch_rate) * self.sea) - att.forward() * (deg(roll_rate) * self.sea),
            level: self.from.y,
        }
    }
}

impl Afloat {
    /// A place on the ship, given in its own axes, in the world.
    pub fn place(&self, at: V3) -> V3 {
        self.pos + self.att.rotate(at)
    }
    pub fn moves(&self, world: V3) -> V3 {
        self.vel + self.spin.cross(world - self.pos)
    }
}

impl Below for Afloat {
    fn under(&self, at: V3) -> Under {
        let up = self.att.up();
        // Go straight down to each top, and see whether that is on the ship.
        let top = BLOCKS.iter().filter_map(|&(aft, fore, half, high)| {
            let plane = self.pos + up * high;
            let height = plane.y - ((at.x - plane.x) * up.x + (at.z - plane.z) * up.z) / up.y;
            let on = self.att.unrotate(v3(at.x, height, at.z) - self.pos);
            (on.x.abs() <= half && on.z >= aft && on.z <= fore).then_some(height)
        });
        match top.fold(f64::MIN, f64::max) {
            height if height > self.level => Under { height, normal: up, velocity: self.moves(v3(at.x, height, at.z)), wet: false },
            _ => Under { height: self.level, normal: V3::UP, velocity: V3::ZERO, wet: true },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::DT;

    const SHIP: Ship = Ship { from: v3(500.0, 3.0, -200.0), heading: 0.7, speed: 6.0, sea: 1.0 };

    #[test]
    fn velocities_are_the_change_of_place() {
        for t in [0.0, 3.3, 17.1, 61.0] {
            let (a, b) = (SHIP.at(t), SHIP.at(t + DT));
            for spot in [CIRCLE, v3(7.0, 5.0, -59.0), v3(-3.0, 16.0, 10.0)] {
                let moved = (b.place(spot) - a.place(spot)) * (1.0 / DT);
                assert!((moved - a.moves(a.place(spot))).length() < 0.02, "{t} {moved:?} {:?}", a.moves(a.place(spot)));
            }
        }
    }

    #[test]
    fn the_deck_is_under_the_circle_and_the_sea_beside_it() {
        for i in 0..200 {
            let ship = SHIP.at(i as f64 * 0.7);
            let circle = ship.place(CIRCLE);
            let deck = ship.under(circle + V3::UP * 20.0);
            assert!(!deck.wet && (deck.height - circle.y).abs() < 0.3);
            assert!(ship.under(ship.place(v3(20.0, 5.0, -46.0))).wet);
            assert!(ship.under(ship.place(v3(0.0, 5.0, -24.0))).height > deck.height + 4.0);
        }
    }

    #[test]
    fn it_moves_as_much_as_the_trials_and_no_more() {
        let (mut roll, mut pitch) = (0.0f64, 0.0f64);
        for i in 0..6000 {
            let (_, p, b) = SHIP.at(i as f64 * 0.1).att.heading_pitch_bank();
            (roll, pitch) = (roll.max(b.abs()), pitch.max(p.abs()));
        }
        assert!(roll > deg(2.5) && roll < deg(3.1) && pitch > deg(1.6) && pitch < deg(2.1), "{roll} {pitch}");
    }
}
