//! Five forward ratios for the rally car. Road speed at the red line
//! sets both the available wheel torque and the tachometer scale.
pub const REDLINE: [f64;5] = [12.,18.5,26.,35.,54.];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Gearbox {
    gear: usize,
    previous: usize,
    remaining: u8,
    started: bool,
}

fn next(gear: usize, speed: f64) -> usize {
    if gear+1 < REDLINE.len() && speed > 92.*REDLINE[gear]/100. {
        gear+1
    } else if gear > 0 && speed < 73.*REDLINE[gear-1]/100. {
        gear-1
    } else {
        gear
    }
}

// A short torque reduction through the dog change. The first and last
// ticks have the full drive available. See lean/Gearbox.lean.
fn drive(remaining: u8) -> f64 {
    let depth = remaining.min(12-remaining);
    1. - 0.03*f64::from(depth)
}

impl Gearbox {
    pub(super) fn step(&mut self, speed: f64, reverse: bool, hold: bool) {
        if reverse || (!hold && speed <= 1.) {
            *self = Self::default();
            return;
        }
        if !self.started {
            // A rolling start can already be well into fifth.
            self.gear = REDLINE.partition_point(|&limit| speed > 92.*limit/100.).min(REDLINE.len()-1);
            self.previous = self.gear;
            self.started = true;
            return;
        }
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 { self.previous = self.gear; }
        } else if !hold {
            let gear = next(self.gear,speed);
            if gear != self.gear {
                self.previous = self.gear;
                self.gear = gear;
                self.remaining = 12;
            }
        }
    }

    pub(super) fn index(self) -> usize { self.gear }

    // Compression drag rises with shaft speed. Short ratios multiply
    // the reaction at the wheels. Values are fractions of nominal coast
    // torque, with a continuous blend over the existing 12-tick shift.
    pub(super) fn overrun(self, speed: f64) -> f64 {
        let factor = |i: usize| {
            let revs = (speed / REDLINE[i]).clamp(0.,1.);
            [0.98,0.90,0.80,0.69,0.57][i] + 0.30*revs
        };
        let new = factor(self.gear);
        new + (factor(self.previous)-new)*f64::from(self.remaining)/12.
    }

    pub(super) fn pull(self, most: f64, power: f64) -> f64 {
        // Peak torque at about three quarters of red line. The power
        // and traction limits still apply at either end of each ratio.
        let cap = |i: usize| most.min(1.32*power/REDLINE[i]);
        let pull = cap(self.gear);
        if self.remaining == 0 { return pull; }
        let old = f64::from(self.remaining)/12.;
        (old*cap(self.previous) + (1.-old)*pull)*drive(self.remaining)
    }
}

#[cfg(test)]
include!("gear_vectors.rs");

#[test]
fn no_shift_from_a_jump_or_a_locked_rear_axle() {
    let mut g = Gearbox::default();
    g.step(23.,false,false);
    for speed in [39.,19.,3.,0.,-2.,13.] {
        g.step(speed,false,true);
        assert_eq!(g.index(),2);
    }
    g.step(12.,false,false);
    assert_eq!(g.index(),1);
    g.step(8.,true,false);
    assert_eq!(g,Gearbox::default());
}

#[test]
fn pull_is_continuous_through_each_shift() {
    for (i,limit) in REDLINE[..4].iter().enumerate() {
        for up in [true,false] {
            let speed = limit * if up { 0.93 } else { 0.72 };
            let most = (205000./speed).min(10800.);
            let mut g = Gearbox { gear: i+usize::from(!up), started:true, ..Gearbox::default() };
            let mut last = g.pull(most,205000.);
            for tick in 0..=12 {
                g.step(speed,false,false);
                let pull = g.pull(most,205000.);
                if tick == 0 { assert_eq!(last,pull); }
                assert!(pull > 0. && pull <= most && (pull-last).abs() < most*0.065);
                last = pull;
            }
            assert_eq!(g.index(),i+usize::from(up));
        }
    }
}

#[test]
fn lifting_through_a_shift_never_steps_or_reverses_the_drag() {
    for (i,limit) in REDLINE[..4].iter().enumerate() {
        for up in [true,false] {
            let speed=limit*if up {0.93} else {0.72};
            let mut g=Gearbox { gear:i+usize::from(!up),started:true,..Gearbox::default() };
            let mut last=g.overrun(speed);
            for tick in 0..=12 {
                g.step(speed,false,false);
                let drag=g.overrun(speed);
                if tick==0 { assert!((drag-last).abs()<1e-12); }
                let delta=if up { last-drag } else { drag-last };
                assert!((-1e-12..0.022).contains(&delta));
                last=drag;
            }
            assert_eq!(g.index(),i+usize::from(up));
        }
    }
}
