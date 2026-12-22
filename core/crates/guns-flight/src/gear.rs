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
    /// `powered` is false when the engines cannot drive the pumps.
    pub fn step(&mut self, powered: bool) {
        if !powered {
            return;
        }
        let end = if self.down { 1.0 } else { 0.0 };
        let moving = (self.leg - end).abs() > LOCKED;
        self.door = approach(self.door, if moving { 1.0 } else { 0.0 }, DT / DOOR_SECONDS);
        if self.door >= 0.90 {
            self.leg = approach(self.leg, end, DT / LEG_SECONDS);
        }
    }
}
