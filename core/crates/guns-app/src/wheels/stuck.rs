//! Stuck: the wheels turning and no way made, on its roof, in water or deep in trees. After three seconds one line with the cap,
//! BACK ON THE ROAD. On its roof or in water for eight seconds it happens by itself, gently, onto the nearest road, facing along it.

use guns_core::Device;
use guns_core::math::sq;

/// Seconds before the line comes.
pub const LINE: f64 = 3.0;
/// Seconds on its roof or in water before it goes back on the road by itself.
pub const ITSELF: f64 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Free,
    Wheels,
    Roof,
    Water,
    Trees,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuck {
    pub way: Way,
    /// Seconds it has been this way.
    pub for_: f64,
    /// Where it was at each quarter of a second for the last three, the oldest first, and which comes next.
    places: [[f64; 2]; REMEMBERED],
    at: usize,
    clock: f64,
    /// Seconds since the wheels were last asked to turn.
    since: f64,
}

impl Default for Stuck {
    fn default() -> Stuck {
        Stuck { way: Way::Free, for_: 0.0, places: [[0.0; 2]; REMEMBERED], at: 0, clock: 0.0, since: f64::MAX }
    }
}

/// What the car is doing now: power on, where it is and how many metres a second it makes along the ground, on its roof,
/// in water, among trees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub power: bool,
    pub made: f64,
    pub at: [f64; 2],
    /// On paving: a road, a runway or concrete. The map has woods down to the metre beside a road and over it, so a car
    /// that rests there is not lost among trees.
    pub on_road: bool,
    pub roof: bool,
    pub water: bool,
    pub trees: bool,
}

/// How often where the car is is remembered, and how long it is remembered for.
const EVERY: f64 = 0.25;
const REMEMBERED: usize = (LINE / EVERY) as usize;

impl Stuck {
    /// How far the car is from where it was three seconds ago. A car pushed back and forth against a wall makes no way.
    fn travelled(&mut self, at: [f64; 2], dt: f64) -> f64 {
        self.clock += dt;
        while self.clock >= EVERY {
            self.clock -= EVERY;
            self.places[self.at] = at;
            self.at = (self.at + 1) % REMEMBERED;
        }
        let was = self.places[self.at];
        (sq(was[0] - at[0]) + sq(was[1] - at[1])).sqrt()
    }

    /// Once for each tick. Says whether it goes back on the road by itself now.
    pub fn watch(&mut self, now: Now, dt: f64) -> bool {
        let far = self.travelled(now.at, dt);
        // Power that comes and goes, click by click, is still power: it is let go of only after a moment without it.
        self.since = if now.power { 0.0 } else { (self.since + dt).min(f64::MAX / 4.0) };
        let way = if now.roof {
            Way::Roof
        } else if now.water && now.made < 1.0 {
            Way::Water
        } else if now.trees && now.made < 1.0 && !now.on_road {
            Way::Trees
        } else if self.since < 0.75 && far < 1.0 {
            Way::Wheels
        } else {
            Way::Free
        };
        if way != self.way {
            (self.way, self.for_) = (way, 0.0);
        }
        self.for_ += dt;
        self.by_itself()
    }

    /// Put right by a hand or by itself: begin again.
    pub fn clear(&mut self) {
        *self = Stuck::default();
    }

    /// Whether the line with the cap is showing.
    pub fn line(&self) -> bool {
        self.way != Way::Free && self.for_ >= LINE
    }

    /// On its roof or in water long enough.
    pub fn by_itself(&self) -> bool {
        matches!(self.way, Way::Roof | Way::Water) && self.for_ >= ITSELF
    }

    /// The cap that puts it back on the road. A thumb has the line itself.
    pub fn cap(device: Device) -> (&'static str, bool) {
        match device {
            Device::Pad => ("LB", false),
            Device::Remote => ("DOWN", true),
            Device::Keyboard => ("R", false),
            _ => ("", false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(state: &mut Stuck, now: Now, for_: f64) -> bool {
        let mut itself = false;
        for _ in 0..(for_ * 120.0) as usize {
            itself |= state.watch(now, 1.0 / 120.0);
        }
        itself
    }

    const STILL: Now = Now { power: false, made: 0.0, at: [0.0; 2], on_road: false, roof: false, water: false, trees: false };

    #[test]
    fn each_way_shows_its_line_after_three_seconds() {
        for (now, way) in [
            (Now { power: true, ..STILL }, Way::Wheels),
            (Now { roof: true, ..STILL }, Way::Roof),
            (Now { water: true, ..STILL }, Way::Water),
            (Now { trees: true, power: true, ..STILL }, Way::Trees),
        ] {
            let mut stuck = Stuck::default();
            seconds(&mut stuck, now, 2.9);
            assert!(!stuck.line(), "{now:?} comes too soon");
            seconds(&mut stuck, now, 0.2);
            assert!(stuck.line() && stuck.way == way, "{now:?}");
        }
    }

    /// A car at rest on a road that runs through trees is not stuck. One whose wheels turn and make no way is, there too.
    #[test]
    fn a_car_at_rest_on_a_road_through_trees_is_not_stuck() {
        let mut stuck = Stuck::default();
        let among = Now { trees: true, on_road: true, ..STILL };
        seconds(&mut stuck, among, 60.0);
        assert_eq!((stuck.way, stuck.line()), (Way::Free, false));
        seconds(&mut stuck, Now { on_road: false, ..among }, 3.1);
        assert_eq!((stuck.way, stuck.line()), (Way::Trees, true));
        // And back on the road it is not, and the line goes.
        seconds(&mut stuck, among, 0.1);
        assert!(!stuck.line());
        // Held by something while the wheels turn: the driver cannot see what, and is shown the way out.
        seconds(&mut stuck, Now { power: true, ..among }, 3.1);
        assert_eq!((stuck.way, stuck.line()), (Way::Wheels, true));
    }

    #[test]
    fn only_the_roof_and_water_go_back_by_themselves_after_eight_seconds() {
        for now in [Now { roof: true, ..STILL }, Now { water: true, ..STILL }] {
            let mut stuck = Stuck::default();
            assert!(!seconds(&mut stuck, now, 7.9), "{now:?} too soon");
            assert!(seconds(&mut stuck, now, 0.2), "{now:?} never");
        }
        for now in [Now { power: true, ..STILL }, Now { power: true, trees: true, ..STILL }] {
            let mut stuck = Stuck::default();
            assert!(!seconds(&mut stuck, now, 60.0), "{now:?} is the driver's to get out of");
            assert!(stuck.line());
        }
    }

    #[test]
    fn power_that_comes_and_goes_is_still_power_and_letting_go_ends_it() {
        let mut stuck = Stuck::default();
        for n in 0..(3.2 * 120.0) as usize {
            stuck.watch(Now { power: n % 20 < 10, made: 0.0, at: [0.0; 2], ..STILL }, 1.0 / 120.0);
        }
        assert_eq!((stuck.way, stuck.line()), (Way::Wheels, true));
        seconds(&mut stuck, STILL, 2.0);
        assert_eq!(stuck.way, Way::Free);
    }

    #[test]
    fn pushed_back_and_forth_against_a_wall_makes_no_way() {
        let mut stuck = Stuck::default();
        // Shaken to and fro, half a metre each way, with the power on: no way made, and the line comes.
        for n in 0..(3.2 * 120.0) as usize {
            let x = 0.25 * guns_core::math::cos(n as f64 / 8.0);
            stuck.watch(Now { power: true, made: 2.0, at: [x, 0.0], ..STILL }, 1.0 / 120.0);
        }
        assert_eq!((stuck.way, stuck.line()), (Way::Wheels, true));
        // Going somewhere, slowly, is not stuck.
        let mut stuck = Stuck::default();
        for n in 0..(3.2 * 120.0) as usize {
            stuck.watch(Now { power: true, made: 2.0, at: [2.0 * n as f64 / 120.0, 0.0], ..STILL }, 1.0 / 120.0);
        }
        assert_eq!((stuck.way, stuck.line()), (Way::Free, false));
    }

    #[test]
    fn making_way_or_letting_go_clears_it() {
        let mut stuck = Stuck::default();
        seconds(&mut stuck, Now { power: true, ..STILL }, 4.0);
        assert!(stuck.line());
        // Forty metres on in a tenth of a second is more than any car does: it is only the place that matters here.
        seconds(&mut stuck, Now { power: true, made: 5.0, at: [40.0, 0.0], ..STILL }, 0.1);
        assert_eq!(stuck.way, Way::Free);
        // Water that a car is moving through is not being stuck in it.
        seconds(&mut stuck, Now { water: true, made: 4.0, ..STILL }, 20.0);
        assert_eq!(stuck.way, Way::Free);
        seconds(&mut stuck, Now { power: true, ..STILL }, 2.0);
        assert!(!stuck.line());
        // Let go, and it is let go of after three quarters of a second: not at once, for power that comes click by click.
        seconds(&mut stuck, STILL, 0.5);
        assert_eq!(stuck.way, Way::Wheels);
        seconds(&mut stuck, STILL, 0.4);
        assert_eq!(stuck.way, Way::Free);
        seconds(&mut stuck, Now { roof: true, ..STILL }, 5.0);
        stuck.clear();
        assert_eq!(stuck, Stuck::default());
    }
}
