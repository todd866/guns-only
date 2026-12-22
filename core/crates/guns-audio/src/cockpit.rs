//! What the pilot hears, under a helmet and a canopy.

use crate::dsp::{CHUNK, Chunk, Drift, Filter, Follow, Gain, Rate, Stereo, Turn, soft};
use crate::synth::{Hiss, Now};

/// Turns of the fan's shaft a second at idle, and how many more at full power. An estimate.
pub const SHAFT: [f32; 2] = [104.0, 62.0];

#[derive(Clone, Copy, Debug)]
pub struct Cockpit {
    rush: [[Filter; 2]; 2],
    rush_gain: [Gain; 2],
    torn: Filter,
    torn_gain: Gain,
    fans: [Filter; 2],
    fans_gain: Gain,
    rumble: Filter,
    rumble_gain: Gain,
    growl: Filter,
    growl_gain: Gain,
    shafts: [Turn; 2],
    shaft_gain: Gain,
    whine: [Turn; 2],
    whine_gain: Gain,
    roar: [Filter; 2],
    roar_gain: Gain,
    shake: [Filter; 2],
    shake_gain: Gain,
    creak: Filter,
    creak_gain: Gain,
    breath: [Filter; 2],
    breath_gain: Gain,
    breath_at: f32,
    straining: Follow,
    legs: [Filter; 2],
    legs_gain: Gain,
    pump: Turn,
    pump_gain: Gain,
    wheels: [Filter; 2],
    wheels_gain: Gain,
    helmet: [[Filter; 2]; 2],
    wander: Drift,
    flutter: Drift,
    throb: Drift,
}

impl Cockpit {
    pub fn new(rate: Rate) -> Cockpit {
        Cockpit {
            rush: Default::default(),
            rush_gain: Default::default(),
            torn: Default::default(),
            torn_gain: Default::default(),
            fans: Default::default(),
            fans_gain: Default::default(),
            rumble: Default::default(),
            rumble_gain: Default::default(),
            growl: Default::default(),
            growl_gain: Default::default(),
            shafts: Default::default(),
            shaft_gain: Default::default(),
            whine: Default::default(),
            whine_gain: Default::default(),
            roar: Default::default(),
            roar_gain: Default::default(),
            shake: Default::default(),
            shake_gain: Default::default(),
            creak: Default::default(),
            creak_gain: Default::default(),
            breath: Default::default(),
            breath_gain: Default::default(),
            breath_at: 0.0,
            straining: Default::default(),
            legs: Default::default(),
            legs_gain: Default::default(),
            pump: Default::default(),
            pump_gain: Default::default(),
            wheels: Default::default(),
            wheels_gain: Default::default(),
            helmet: Default::default(),
            wander: Drift::new(0x1234_5671, 0.7, rate),
            flutter: Drift::new(0x2345_6713, 9.0, rate),
            throb: Drift::new(0x3456_7123, 11.0, rate),
        }
    }

    pub fn play(&mut self, now: &Now, hiss: &Hiss, joints: &Chunk, rate: Rate) -> Stereo {
        let Now { power: p, burner: b, kick, wind, fast, torn, shake, .. } = *now;
        let (wander, flutter, throb) = (self.wander.next(), self.flutter.next(), self.throb.next());

        // Air over the canopy. Its pressure on the skin grows with the pressure of the flow, and its pitch
        // with speed. This is most of what there is to hear.
        for side in &mut self.rush {
            side[0].tune(260.0 + 420.0 * fast, 0.45, rate);
            side[1].tune(1_100.0 + 1_500.0 * fast, 0.5, rate);
        }
        // Gusts, and the shock walking over the canopy on the way through the speed of sound.
        let uneven = 1.0 + 0.08 * wander + (0.10 * torn + 0.35 * now.transonic) * flutter;
        let rush = [
            self.rush_gain[0].to(0.24 * wind * uneven * (1.0 + 0.5 * now.brake)),
            self.rush_gain[1].to(0.24 * wind * (0.35 + 0.65 * fast) * uneven),
        ];
        // At a high angle the flow comes off in lumps: lower and rougher.
        self.torn.tune(190.0 + 120.0 * fast, 0.7, rate);
        let torn = self.torn_gain.to(0.26 * torn * wind * (1.0 + 0.35 * flutter));

        // Pressurisation and cooling air, always there, loudest thing on a slow approach.
        self.fans[0].tune(1_700.0, 0.6, rate);
        self.fans[1].tune(520.0, 1.2, rate);
        let fans = self.fans_gain.to(0.085 * (1.0 + 0.05 * wander));

        // The engines come through the frame: only the bottom of them.
        self.rumble.tune(120.0 + 60.0 * p, 0.8, rate);
        self.growl.tune(300.0 + 170.0 * p, 0.8, rate);
        let rumble = self.rumble_gain.to(0.080 + 0.16 * p * p);
        let growl = self.growl_gain.to(0.024 + 0.12 * p * p);
        // Two engines never turn quite alike, which is the slow beat.
        let turn = SHAFT[0] + SHAFT[1] * now.spool;
        let shafts = self.shaft_gain.to(0.006 + 0.012 * p);
        let whine = self.whine_gain.to(0.0022 + 0.0018 * p);
        // The burner is a shove and a deeper, uneven roar.
        self.roar[0].tune(105.0 + 25.0 * b, 0.7, rate);
        self.roar[1].tune(310.0 + 60.0 * b, 0.6, rate);
        let roar = self.roar_gain.to((0.42 * b + 0.75 * kick) * (1.0 + 0.22 * throb));

        // Buffet: lumps of air on the tail, eleven or so a second, and everything loose answering.
        self.shake[0].tune(95.0, 0.9, rate);
        self.shake[1].tune(430.0, 1.3, rate);
        let lumps = (0.30 + 0.70 * throb.abs()).min(1.7);
        let shake = self.shake_gain.to(0.95 * shake * lumps);

        self.creak.tune(210.0 + 60.0 * now.load, 3.0, rate);
        let creak = self.creak_gain.to(0.10 * now.load * (0.5 + 0.5 * flutter.abs()).min(1.5));
        let breath = self.breathe(now.strain, rate);

        // Legs and doors in the wind, and the pump that moves them.
        self.legs[0].tune(150.0, 0.7, rate);
        self.legs[1].tune(640.0, 0.8, rate);
        let legs = self.legs_gain.to(0.30 * now.gear * wind.min(0.8) * (1.0 + 0.3 * throb));
        let pump = self.pump_gain.to(0.020 * now.gear_moving);

        // The runway.
        self.wheels[0].tune(110.0, 0.8, rate);
        self.wheels[1].tune(380.0, 0.9, rate);
        let wheels = self.wheels_gain.to(0.30 * now.rolling * (1.0 + 0.25 * throb));

        // Muffs and foam take the top off. As the pilot goes, so does the rest.
        for filter in self.helmet.iter_mut().flatten() {
            filter.tune(2_600.0 - 2_000.0 * now.faint, 0.6, rate);
        }

        let mut out = [[0.0; CHUNK]; 2];
        for i in 0..CHUNK {
            let (white, pink) = (hiss.white[2][i], hiss.pink[2][i]);
            let shaft: f32 = self
                .shafts
                .iter_mut()
                .zip([1.0, 1.0045])
                .map(|(t, of)| {
                    let s = t.sine(turn * of, rate);
                    // The first three orders, from one sine.
                    let double = 1.0 - 2.0 * s * s;
                    0.6 * s + 0.7 * double + 0.5 * s * (3.0 - 4.0 * s * s)
                })
                .sum();
            let whine_now: f32 = self.whine.iter_mut().zip([13.0, 13.06]).map(|(t, of)| t.sine(turn * of, rate)).sum();
            let middle = self.torn.band(pink) * torn.at(i)
                + (self.fans[0].band(white) + 0.8 * self.fans[1].band(white)) * fans.at(i)
                + self.rumble.low(pink) * rumble.at(i)
                + self.growl.band(pink) * growl.at(i)
                + shaft * shafts.at(i)
                + whine_now * whine.at(i)
                + (self.roar[0].low(pink) + 0.9 * self.roar[1].band(pink)) * roar.at(i)
                + (self.shake[0].low(pink) + 0.75 * self.shake[1].band(pink)) * shake.at(i)
                + self.creak.band(pink) * creak.at(i)
                + (self.legs[0].low(pink) + 0.6 * self.legs[1].band(pink)) * legs.at(i)
                + self.pump.sine(212.0, rate) * (1.0 + 0.5 * white) * pump.at(i)
                + (self.wheels[0].low(pink) + 0.7 * self.wheels[1].band(pink)) * wheels.at(i)
                + 0.8 * joints[i];
            // His own breath is inside the mask, not behind the helmet.
            let own = (self.breath[0].band(white) + 0.5 * self.breath[1].band(white)) * breath.at(i);
            for (side, out) in out.iter_mut().enumerate() {
                let rush = self.rush[side][0].band(hiss.pink[side][i]) * rush[0].at(i)
                    + self.rush[side][1].band(hiss.pink[side][i]) * rush[1].at(i);
                let [first, second] = &mut self.helmet[side];
                out[i] = second.low(first.low(middle + rush)) + own;
            }
        }
        out
    }

    /// Straining against load: hold hard, and every three seconds let it go and snatch another. Quiet
    /// otherwise.
    fn breathe(&mut self, strain: f32, rate: Rate) -> crate::dsp::Slide {
        let strain = self.straining.to(strain, 0.15, rate);
        // The hold starts as the load comes on.
        self.breath_at = if strain < 0.03 { 0.35 } else { (self.breath_at + rate.chunk / 3.0).fract() };
        let t = self.breath_at * 3.0;
        let (level, hz) = match t {
            t if t < 0.22 => (soft(t / 0.05) * (1.0 - soft((t - 0.05) / 0.17)), 700.0),
            t if t < 0.75 => (0.75 * soft((t - 0.22) / 0.15) * (1.0 - soft((t - 0.55) / 0.20)), 1_350.0),
            _ => (0.0, 1_350.0),
        };
        self.breath[0].tune(hz, 1.5, rate);
        self.breath[1].tune(hz * 2.3, 2.0, rate);
        self.breath_gain.to(0.16 * level * soft(strain * 1.5))
    }
}
