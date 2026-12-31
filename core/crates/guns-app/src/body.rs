//! What load does to the person in the seat: sight closes in from the edges, then it is dark, and then there is
//! nobody there for a while. The renderer draws it and the sound hears it, from [`PilotFrame`].
//!
//! The order and the times are from FAA Advisory Circular 91-61 and its later booklet: the edges first, about
//! fifteen seconds out, and as long again before anybody is much use. How much it takes is different for everyone,
//! and the thresholds are ours.

use guns_core::DT;
use guns_core::frame::PilotFrame;
use guns_core::math::smoothstep;

/// G that a body stands for ever, and what straining and a suit add to it.
const STANDS: f64 = 5.4;
const STRAINS: f64 = 2.3;
/// Seconds for the strain to take hold, and how long it can be kept up before it fades.
const TAKES: f64 = 1.6;
const LASTS: f64 = 24.0;
/// How fast what is in the head is spent for each G too many, and how fast it comes back.
const SPENT: f64 = 0.095;
const BACK: f64 = 0.35;
/// Seconds with nobody there, and then of being not much use.
const OUT: f64 = 15.0;
const MUDDLED: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Off, it stands anything.
    on: bool,
    /// 1 fresh .. 0 nothing left.
    left: f64,
    strain: f64,
    tired: f64,
    /// Seconds until he is himself again.
    out: f64,
}

impl Default for Body {
    fn default() -> Self {
        Body { on: false, left: 1.0, strain: 0.0, tired: 0.0, out: 0.0 }
    }
}

/// The simulated pilot can still respond when colour starts to drain.
/// Releasing the stick ends the instruction, even while vision is recovering.
pub(crate) fn needs_relief(pilot: &PilotFrame, g: f64) -> bool {
    pilot.blackout_left == 0.0 && pilot.grey > 0.25 && g > STANDS
}

impl Body {
    /// Turning the effect off during a blackout must release the controls.
    /// Otherwise the early return in step freezes the old blackout forever.
    pub fn enable(&mut self, on: bool) {
        if self.on != on {
            *self = Self { on, ..Self::default() };
        }
    }

    pub fn step(&mut self, g: f64, flying: bool) {
        if !self.on {
            return;
        }
        self.out = (self.out - DT).max(0.0);
        let g = if flying { g } else { 1.0 };
        let straining = g > 3.5 && self.out == 0.0;
        self.strain = (self.strain + if straining { DT / TAKES } else { -DT / 0.8 }).clamp(0.0, 1.0);
        self.tired = (self.tired + if g > 5.0 { DT / LASTS } else { -DT / 20.0 }).clamp(0.0, 1.0);
        let stands = STANDS + STRAINS * self.strain * (1.0 - 0.6 * self.tired);
        self.left += DT * if g > stands { -SPENT * (g - stands) - 0.02 } else { BACK * ((stands - g) / 3.0).clamp(0.1, 1.0) };
        self.left = self.left.clamp(0.0, 1.0);
        if self.left == 0.0 && self.out == 0.0 {
            self.out = OUT + MUDDLED;
        }
    }

    /// Nobody is flying.
    pub fn is_out(&self) -> bool {
        self.out > MUDDLED
    }

    pub fn frame(&self, g: f64) -> PilotFrame {
        let gone = 1.0 - self.left;
        let muddled = self.out / MUDDLED;
        PilotFrame {
            grey: smoothstep(gone, 0.12, 0.60).max(0.6 * muddled.min(1.0)) as f32,
            tunnel: smoothstep(gone, 0.22, 0.95).max(0.5 * muddled.min(1.0)) as f32,
            blackout_left: (self.out - MUDDLED).max(0.0) as f32,
            awake: if self.is_out() { 0.0 } else { (1.0 - muddled) as f32 },
            strain: smoothstep(g, 4.0, 8.5) as f32,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds at this load until the edges go, until it is dark, and until nobody is there.
    fn at(g: f64) -> [Option<f64>; 3] {
        let mut b = Body { on: true, ..Default::default() };
        let mut out = [None; 3];
        for i in 0..(60.0 / DT) as u32 {
            // It comes on over a second and a half.
            let t = f64::from(i) * DT;
            b.step(1.0 + (g - 1.0) * (t / 1.5).min(1.0), true);
            let f = b.frame(g);
            for (when, is) in out.iter_mut().zip([f.tunnel > 0.15, f.tunnel > 0.9, b.is_out()]) {
                if is && when.is_none() {
                    *when = Some(t);
                }
            }
            if b.is_out() {
                break;
            }
        }
        out
    }

    #[test]
    fn sight_goes_from_the_edges_before_the_pilot_does() {
        for g in [5.0, 6.0, 7.0, 8.0, 9.0] {
            let [edges, dark, gone] = at(g);
            println!("{g} G: edges {edges:.1?} s, dark {dark:.1?}, out {gone:.1?}");
            if g < 5.5 {
                assert_eq!(gone, None);
            }
            if let (Some(e), Some(o)) = (edges, gone) {
                // There is time to see it coming, and to let go.
                assert!(o - e > 2.0, "{g} {e} {o}");
            }
        }
        let [edges, _, gone] = at(9.0);
        assert!((2.5..9.0).contains(&edges.unwrap()) && (6.0..16.0).contains(&gone.unwrap()));
    }

    #[test]
    fn letting_go_brings_it_back_and_fainting_lasts_a_quarter_of_a_minute() {
        let mut b = Body { on: true, ..Default::default() };
        while b.frame(9.0).tunnel < 0.5 {
            b.step(9.0, true);
        }
        (0..(4.0 / DT) as u32).for_each(|_| b.step(1.0, true));
        assert!(b.frame(1.0).tunnel < 0.05);
        while !b.is_out() {
            b.step(9.0, true);
        }
        let mut t = 0.0;
        assert_eq!(b.frame(1.0).blackout_left, OUT as f32);
        while b.is_out() {
            let view = b.frame(1.0);
            assert!(view.blackout_left > 0.0 && view.awake == 0.0);
            assert!((f64::from(view.blackout_left) - (OUT - t)).abs() < 1e-5);
            b.step(1.0, true);
            t += DT;
        }
        assert!((14.0..16.0).contains(&t), "{t}");
        assert_eq!(b.frame(1.0).blackout_left, 0.0);
        assert!(b.frame(1.0).awake < 0.2);
        (0..(9.0 / DT) as u32).for_each(|_| b.step(1.0, true));
        assert_eq!(b.frame(1.0).awake, 1.0);
    }

    #[test]
    fn it_can_be_left_out() {
        let mut b = Body::default();
        (0..(60.0 / DT) as u32).for_each(|_| b.step(9.0, true));
        assert_eq!(b.frame(1.0).tunnel, 0.0);
    }
}
