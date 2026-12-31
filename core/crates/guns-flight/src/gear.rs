use guns_core::DT;
use guns_core::math::approach;

/// Landing gear: a door that opens, legs that travel, and a door that closes behind them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gear {
    pub door: f64,
    /// 0 up .. 1 down.
    pub leg: f64,
    pub down: bool,
}

/// Within this of either end the legs are locked.
pub const LOCKED: f64 = 1e-4;
const DOOR_SECONDS: f64 = 1.0;
const LEG_SECONDS: f64 = 5.0;

impl Gear {
    pub fn indication(&self) -> guns_core::frame::GearIndication {
        use guns_core::frame::GearIndication::*;
        match self.down {
            true if self.leg >= 1.0 - LOCKED => Down,
            false if self.leg <= LOCKED => Up,
            true => Lowering,
            false => Raising,
        }
    }

    /// `powered` is false when the engines cannot drive the pumps.
    pub fn step(&mut self, powered: bool) {
        if !powered {
            return;
        }
        let end = if self.down { 1.0 } else { 0.0 };
        let moving = self.indication().in_transit();
        self.door = approach(self.door, if moving { 1.0 } else { 0.0 }, DT / DOOR_SECONDS);
        if self.door >= 0.90 {
            self.leg = approach(self.leg, end, DT / LEG_SECONDS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::frame::GearIndication::*;

    #[test]
    fn gear_switches_follow_selection_power_and_locks() {
        let mut gear = Gear::default();
        assert_eq!(gear.indication(),Up);
        gear.down = true;
        gear.step(true);
        assert_eq!(gear.leg,0.0);
        assert_eq!(gear.indication(),Lowering);
        for _ in 0..(3.0/DT) as usize { gear.step(true); }
        let part = gear.leg;
        assert!(part>0.0 && part<1.0);
        gear.down = false;
        gear.step(false);
        assert_eq!(gear.indication(),Raising);
        assert_eq!(gear.leg,part);
        gear.down = true;
        for _ in 0..(8.0/DT) as usize { gear.step(true); }
        assert_eq!(gear.indication(),Down);
        gear.down = false;
        assert_eq!(gear.indication(),Raising);
        for _ in 0..(8.0/DT) as usize { gear.step(true); }
        assert_eq!(gear.indication(),Up);
    }
}
