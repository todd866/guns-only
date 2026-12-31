//! A scored flip can still be travelling through the last part of its arc.
//! The judge owns the touchdown. Only the pose continues on the runout.
use super::{FULL,FLIP_WINDOW,TAU,rotation};
use guns_core::math::smoothstep;

#[derive(Default)]
pub(in super::super) struct RideOut {
    start:f64,
    direction:f64,
    elapsed:u32,
}

impl RideOut {
    pub fn land(flip:i32,phase:f64)->Self {
        if flip==0 || phase>=FULL || TAU-rotation(phase)>FLIP_WINDOW {return Self::default()}
        // The phase is already local to the last revolution of a double.
        Self{start:phase,direction:f64::from(flip.signum()),elapsed:0}
    }

    pub fn advance(&mut self) {
        if self.direction==0. {return}
        self.elapsed+=1;
        if self.elapsed>=52 {*self=Self::default();}
    }

    pub fn pitch(&self)->Option<f64> {
        // The hands have opened before contact. Keep the same unit rate
        // and easing as the last airborne ticks, ending at rest.
        let phase=self.start+f64::from(self.elapsed);
        if self.direction==0. || phase>=FULL {return None}
        Some(self.direction*(rotation(phase)-TAU))
    }

    // Signed in the direction of travel. The hips move back over the
    // boots first, the hands rise later and stay out through the rebound.
    pub fn balance(&self)->[f64;2] {
        if self.direction==0. {return [0.;2]}
        let t=f64::from(self.elapsed);
        let drive=self.direction*((FULL-self.start)/22.).min(1.);
        let hip=drive*smoothstep(t,0.,12.)*(1.-smoothstep(t,12.,39.));
        let arms=drive*smoothstep(t,2.,18.)*(1.-smoothstep(t,18.,52.));
        [hip,arms]
    }
}

#[test]
fn only_the_last_part_of_a_scored_turn_can_carry() {
    use super::{Miss,judge};
    for flip in [-2,-1,1,2] {
        for start in [0.,109.,110.,111.,116.77,131.99,FULL] {
            let mut out=RideOut::land(flip,start);
            let scored=judge(0.,flip,start,false)==Miss::None;
            assert_eq!(scored,start>=110.);
            let active=scored && start<FULL;
            assert_eq!(out.pitch().is_some(),active);
            let mut left=FLIP_WINDOW;
            for tick in 0..=52 {
                let gap=out.pitch().unwrap_or_default()* -f64::from(flip.signum());
                assert!(gap>=0. && gap<=left);
                if active {
                    assert!((gap-(TAU-rotation(start+f64::from(tick)))).abs()<1e-9);
                }
                if !active || tick==52 {assert_eq!(out.balance(),[0.;2]);}
                left=gap;
                out.advance();
            }
        }
    }
    assert!(RideOut::land(0,111.).pitch().is_none());
}
