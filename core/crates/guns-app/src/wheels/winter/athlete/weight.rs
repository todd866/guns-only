//! The wrist lets go before the legs straighten. Use the existing
//! 120 Hz reach and board wind-up, never the banked grab score.
use super::*;
use super::super::{Seat,PARK};

impl Seat {
    pub(in super::super) fn indy_fold(&self)->Option<f64> {
        if self.gear!=1 || !matches!(self.line.grip,Grip::Standard) {return None}
        // The legs need 18 ticks to lift off the lip. Later in flight
        // they are already up, including on a second catch. Use the
        // wrist clock then and let the board unwind over 24 ticks.
        let wind=self.line.shifty;
        let pull=self.line.reach.min(f64::from(self.air.saturating_sub(1))/18.);
        let follow=wind.min(f64::from(self.line.remaining)/24.);
        Some(smooth01(pull.max(follow),0.,1.))
    }

    pub(in super::super) fn riding_balance(&self)->[f64;4] {
        let mut pose=self.balance.pose;
        if self.run==PARK && self.gear<2 && !self.boxes.active {
            // The legs take the first load. The pelvis continues down
            // as the knees give, then comes back up over the bindings.
            pose[3]=(pose[3]+self.balance.settle).min(1.);
        }
        pose
    }
}
