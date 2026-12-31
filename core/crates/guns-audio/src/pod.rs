//! A one-person pod in vacuum: nothing from outside ever reaches the ear. Only what travels through the pod's own hull
//! — main thrust rumble, attitude puffs, and knocks — is heard beside the pilot's own breath.

use crate::dsp::{CHUNK, Filter, Follow, Gain, Rate, Stereo, Turn, soft};
use crate::heard::Heard;
use crate::synth::Hiss;

pub struct Pod {
    cutter: Follow,
    scoop: Follow,
    cutter_gain: Gain,
    scoop_gain: Gain,
    drive: Turn,
    pump: Turn,
    chatter: Turn,
    bearing: Filter,
    winding: Filter,
    main: Follow,
    rcs: Follow,
    main_gain: Gain,
    rcs_gain: Gain,
    /// Two hull bulkhead resonances for main thrust and a muffled gas-flow shelf.
    hull: [[Filter; 3]; 2],
    /// Attitude jet frame thump and valve puff.
    jet: [[Filter; 2]; 2],
}

impl Pod {
    pub fn new() -> Pod {
        Pod {
            cutter: Follow::default(),
            scoop: Follow::default(),
            cutter_gain: Gain::default(),
            scoop_gain: Gain::default(),
            drive: Turn::default(),
            pump: Turn::default(),
            chatter: Turn::default(),
            bearing: Filter::default(),
            winding: Filter::default(),
            main: Follow(0.0),
            rcs: Follow(0.0),
            main_gain: Gain::default(),
            rcs_gain: Gain::default(),
            hull: Default::default(),
            jet: Default::default(),
        }
    }

    pub fn is_silent(&self, h: &Heard) -> bool {
        h.power == 0.0 && h.work == 0.0 && self.main.0 < 1e-3 && self.rcs.0 < 1e-3
            && self.cutter.0 < 1e-3 && self.scoop.0 < 1e-3 && h.cutter==0. && h.tractor==0.
    }

    /// `share` is how far we are in [`crate::Place::Space`], 0..1.
    pub fn play(&mut self, h: &Heard, share: f32, hiss: &Hiss, rate: Rate) -> Stereo {
        let main = self.main.to(h.power * share, 0.045, rate);
        let rcs = self.rcs.to(h.work * share, 0.024, rate);
        let main_gain = self.main_gain.to(0.72 * soft(main * 1.15) * (0.30 + 0.70 * main));
        let rcs_gain = self.rcs_gain.to(0.48 * soft(rcs * 1.35));
        let mut out: Stereo = [[0.0; CHUNK]; 2];
        // The left boom's drive spins up under electrical load. The right
        // boom's magnetic winch rises as the captured fragment comes closer.
        let cut = self.cutter.to(h.cutter*share,if h.cutter>self.cutter.0 { 0.026 } else { 0.083 },rate);
        let scoop = self.scoop.to(h.tractor*share,0.048,rate);
        let saw = self.cutter_gain.to(0.26*cut);
        let winch = self.scoop_gain.to(0.23*scoop);
        if !saw.is_silent() || !winch.is_silent() {
            self.bearing.tune(540.+560.*cut,1.8,rate);
            self.winding.tune(285.+215.*scoop,2.3,rate);
            for i in 0..CHUNK {
                let ripple = self.chatter.sine(6.8+3.6*cut,rate);
                let buzz = self.drive.sine(123.+93.*cut+2.*ripple,rate);
                let vibration = self.bearing.band(hiss.white[2][i]);
                let left = saw.at(i)*(0.32*buzz+0.83*vibration)*(0.84+0.16*ripple);
                let coil = self.pump.sine(82.+69.*scoop,rate);
                let right = winch.at(i)*(0.35*coil+0.91*self.winding.band(hiss.pink[2][i]));
                out[0][i] = left+0.53*right;
                out[1][i] = 0.53*left+right;
            }
        }
        if main_gain.is_silent() && rcs_gain.is_silent() {
            return out;
        }
        // Structure-borne vibrations through a small metallic hull: deep low-end rumble, warm mid bulkhead
        // resonance, and a strictly muffled low-passed flow hiss (nothing bright or outdoor).
        for side in 0..2 {
            let off = if side == 0 { 0.97 } else { 1.03 };
            self.hull[side][0].tune((66.0 + 28.0 * main) * off, 1.3, rate);
            self.hull[side][1].tune((168.0 + 48.0 * main) * off, 1.6, rate);
            self.hull[side][2].tune(380.0 + 220.0 * main, 0.7, rate);
            self.jet[side][0].tune(135.0 * off, 1.4, rate);
            self.jet[side][1].tune(440.0 + 180.0 * rcs, 1.1, rate);
        }
        for i in 0..CHUNK {
            let m = main_gain.at(i);
            let r = rcs_gain.at(i);
            for side in 0..2 {
                // Mostly common-mode through the pod frame with subtle left/right asymmetry from the manifolds.
                let p = 0.72 * hiss.pink[2][i] + 0.28 * hiss.pink[side][i];
                let w = 0.65 * hiss.white[2][i] + 0.35 * hiss.white[side][i];
                let rumble = 0.95 * self.hull[side][0].band(p)
                    + 0.48 * self.hull[side][1].band(p)
                    + 0.14 * self.hull[side][2].low(w);
                let puff = 0.72 * self.jet[side][0].band(p) + 0.34 * self.jet[side][1].band(w);
                out[side][i] += rumble * m + puff * r;
            }
        }
        out
    }
}
