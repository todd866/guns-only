//! What is between an ear and the world, and what the listener hears of his own body because of it.
//!
//! The same few things stand between: foam in the ear, a cup over it, a helmet, a canopy. Each takes more
//! from the top than from the bottom. Stopping an ear also traps what comes through the bones, so the more
//! the world goes away, the louder the listener's own breath, jaw, heart and boots become.
//!
//! The figures for foam are its maker's (EN 352-2: 24, 26, 30, 30, 34 and 43 dB at 125 Hz to 4 kHz).
//! Those for the cups and the helmet are estimates of ordinary ones. A player cannot turn his room down by
//! 30 dB, so the part that is the same at every pitch is given at less than half.

use crate::bank::{Bank, Clip, Once};
use crate::dsp::{CHUNK, Chunk, Drift, Filter, Follow, Gain, Noise, Rate, Stereo, Turn, soft};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wearing {
    #[default]
    Nothing,
    /// Foam earplugs.
    Plugs,
    /// A headset with cups.
    Headset,
    Helmet,
    HelmetOverPlugs,
}

/// Decibels taken from everything, from above about 450 Hz as well, and from above about 2,500 Hz as well;
/// how stopped the ear is, 0..1; and whether there is a mask to breathe through.
struct Kit {
    all: f32,
    middle: f32,
    top: f32,
    stopped: f32,
    mask: f32,
}

impl Wearing {
    pub const ALL: [Wearing; 5] = [Wearing::Nothing, Wearing::Plugs, Wearing::Headset, Wearing::Helmet, Wearing::HelmetOverPlugs];

    fn kit(self) -> Kit {
        let kit = |all, middle, top, stopped, mask| Kit { all, middle, top, stopped, mask };
        match self {
            Wearing::Nothing => kit(0.0, 0.0, 0.0, 0.0, 0.0),
            Wearing::Plugs => kit(24.0, 6.0, 12.0, 0.8, 0.0),
            Wearing::Headset => kit(11.0, 10.0, 8.0, 0.4, 0.0),
            Wearing::Helmet => kit(10.0, 8.0, 11.0, 0.5, 1.0),
            Wearing::HelmetOverPlugs => kit(28.0, 14.0, 8.0, 1.0, 1.0),
        }
    }
}

fn db(x: f32) -> f32 {
    libm::powf(10.0, x / 20.0)
}

/// Takes a number of decibels from everything above a pitch, gently.
#[derive(Clone, Copy, Debug, Default)]
struct Lid {
    low: [[Filter; 2]; 2],
    keep: Gain,
}

impl Lid {
    fn pass(&mut self, sound: &mut Stereo, above: f32, take: f32, rate: Rate) {
        let keep = self.keep.to(db(-take));
        for (side, low) in sound.iter_mut().zip(&mut self.low) {
            low[0].tune(above, 0.6, rate);
            for (i, x) in side.iter_mut().enumerate() {
                let under = low[0].low(*x);
                *x = under + (*x - under) * keep.at(i);
            }
        }
    }
}

/// The world as it comes through.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    lids: [Lid; 4],
    all: Gain,
    took: [Follow; 3],
    /// How closed the canopy is, and the hush just after it seals.
    shut: Follow,
    hush: f32,
}

impl Ear {
    pub fn new() -> Ear {
        Ear { lids: Default::default(), all: Gain::default(), took: Default::default(), shut: Follow(1.0), hush: 0.0 }
    }

    /// The canopy has just sealed.
    pub fn sealed(&mut self) {
        self.hush = 1.0;
    }

    /// Outside sound on its way into a cockpit. `open` is 1 with the canopy up and 0 with it down.
    pub fn canopy(&mut self, sound: &mut Stereo, open: f32, rate: Rate) {
        // Most of what it does it does in the last hand's breadth.
        let shut = self.shut.to(1.0 - open.clamp(0.0, 1.0), 0.05, rate);
        let nearly = soft((shut - 0.55) / 0.45);
        self.hush = (self.hush - rate.chunk / 1.6).max(0.0);
        self.lids[2].pass(sound, 260.0, 17.0 * nearly + 5.0 * soft(self.hush), rate);
        self.lids[3].pass(sound, 1_300.0, 4.0 * shut + 14.0 * nearly, rate);
        let gain = db(-8.0 * nearly - 5.0 * soft(self.hush));
        sound.iter_mut().flatten().for_each(|x| *x *= gain);
    }

    pub fn pass(&mut self, sound: &mut Stereo, wearing: Wearing, faint: f32, rate: Rate) {
        let kit = wearing.kit();
        // Putting something on takes a moment, and so does fainting.
        let all = self.took[0].to(0.42 * kit.all, 0.12, rate);
        let middle = self.took[1].to(kit.middle + 14.0 * faint, 0.12, rate);
        let top = self.took[2].to(kit.top + 14.0 * faint, 0.12, rate);
        self.lids[0].pass(sound, 450.0, middle, rate);
        self.lids[1].pass(sound, 2_500.0, top, rate);
        let gain = self.all.to(db(-all));
        for side in sound {
            for (i, x) in side.iter_mut().enumerate() {
                *x *= gain.at(i);
            }
        }
    }
}

/// The listener's own body.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    stopped: Follow,
    mask: Follow,
    strain: Follow,
    /// How far through a breath, and how long this one is.
    breath: f32,
    long: f32,
    /// A real one, through a real mask, once the recordings have come.
    drawn: Option<Once>,
    drawing: bool,
    bare: [Filter; 2],
    drawn_gain: Gain,
    valve: [Filter; 3],
    air: Gain,
    rush: Gain,
    heart: f32,
    beat: Turn,
    pump: Filter,
    swallow: f32,
    jaw: Filter,
    luck: Noise,
    /// A boot coming down, as the skull hears it.
    boot: f32,
    boots: Filter,
    catch: Drift,
}

impl Body {
    pub fn new(rate: Rate) -> Body {
        Body {
            stopped: Follow(0.0),
            mask: Follow(0.0),
            strain: Follow(0.0),
            breath: 0.4,
            long: 3.8,
            drawn: None,
            drawing: false,
            bare: Default::default(),
            drawn_gain: Default::default(),
            valve: Default::default(),
            air: Default::default(),
            rush: Default::default(),
            heart: 0.0,
            beat: Turn(0.0),
            pump: Default::default(),
            swallow: 0.0,
            jaw: Default::default(),
            luck: Noise::new(0x7123_4567, rate),
            boot: 0.0,
            boots: Default::default(),
            catch: Drift::new(0x1618_0339, 9.0, rate),
        }
    }

    pub fn step(&mut self) {
        self.boot = 1.0;
    }

    /// `effort` is 0 sitting still .. 1 working hard, which quickens everything.
    pub fn play(&mut self, bank: &Bank, soft_noise: &Chunk, wearing: Wearing, strain: f32, effort: f32, rate: Rate) -> Chunk {
        let kit = wearing.kit();
        let stopped = self.stopped.to(kit.stopped, 0.15, rate);
        let mask = self.mask.to(kit.mask, 0.15, rate);
        let strain = self.strain.to(strain, 0.15, rate);

        // Resting: in for a third, out for a half, and a wait. Straining: hold hard, let go, snatch, hold.
        let (inward, outward);
        if strain > 0.25 {
            self.breath = (self.breath + rate.chunk / 3.0).fract();
            let t = self.breath * 3.0;
            outward = 1.3 * soft(t / 0.05) * (1.0 - soft((t - 0.08) / 0.18));
            inward = 1.2 * soft((t - 0.26) / 0.10) * (1.0 - soft((t - 0.60) / 0.16));
        } else {
            self.breath += rate.chunk / self.long;
            if self.breath >= 1.0 {
                self.breath -= 1.0;
                self.long = (4.2 - 1.9 * effort) * (0.85 + 0.3 * self.luck.chance());
            }
            let t = self.breath;
            // Nobody draws breath like a switch: it swells, holds, and trails away.
            let swell = soft(t / 0.16) * (1.0 - soft((t - 0.17) / 0.20));
            inward = swell * (0.8 + 0.25 * self.catch.next());
            outward = 0.85 * soft((t - 0.42) / 0.09) * (1.0 - soft((t - 0.50) / 0.38)) * (0.85 + 0.2 * self.catch.next());
        }
        // In through the valve is a tight hiss; out is softer and lower. Without a mask, only a stopped ear
        // hears it at all.
        // The mask is a small stiff box, so both have its pitch in them.
        self.valve[0].tune(820.0 + 520.0 * inward, 1.5, rate);
        self.valve[1].tune(2_350.0, 2.2, rate);
        self.valve[2].tune(360.0 + 160.0 * outward, 1.2, rate);
        let near = 0.25 + 0.75 * mask;
        // Each breath in is one that a pilot really drew, quicker when he works.
        let real = bank.get(Clip::Breath1).is_some();
        let drawing = inward > 0.04;
        if drawing && !self.drawing && real {
            let clip = [Clip::Breath1, Clip::Breath2, Clip::Breath3, Clip::Breath4][(self.luck.chance() * 3.99) as usize];
            let mut once =
                Once::new(clip, 0.94 + 0.12 * self.luck.chance() + 0.45 * soft(strain * 1.4), 0.75 + 0.35 * self.luck.chance());
            once.edges = [0.03, 0.10];
            self.drawn = Some(once);
        }
        self.drawing = drawing;
        let mut drawn = [0.0; CHUNK];
        if self.drawn.as_mut().is_some_and(|d| !d.play(bank, &mut drawn, rate)) {
            self.drawn = None;
        }
        // With no mask on it is only heard inside a stopped head, and dull.
        self.bare.iter_mut().for_each(|f| f.tune(900.0 + 5_000.0 * mask, 0.6, rate));
        let drawn_gain = self.drawn_gain.to((0.17 * mask + 0.10 * stopped * (1.0 - mask)) * (1.0 + 0.8 * strain));
        let made = if real { 0.0 } else { 1.0 };
        let air = self.air.to(made * inward * near * (0.030 * mask + 0.016 * stopped) * (1.0 + strain));
        let rush = self.rush.to((0.45 * outward * near * (0.065 * mask + 0.050 * stopped)) * (1.0 + strain));

        // A heart is only heard in a stopped ear: two soft knocks, felt as much as heard.
        self.heart = (self.heart + rate.chunk * (1.15 + 0.75 * effort.max(strain))).fract();
        let knock = |at: f32, wide: f32| {
            let d = (self.heart - at) / wide;
            if d > 0.0 { d * libm::expf(1.0 - d) } else { 0.0 }
        };
        let heart = (knock(0.02, 0.035) + 0.6 * knock(0.30, 0.028)) * stopped * stopped;
        self.pump.tune(70.0, 0.9, rate);

        // Now and then he swallows, and the ears click.
        if self.luck.chance() < rate.chunk / 14.0 {
            self.swallow = 1.0;
        }
        let swallow = self.swallow * stopped;
        self.swallow *= libm::expf(-rate.chunk / 0.018);
        self.jaw.tune(900.0, 2.0, rate);
        self.boots.tune(105.0, 1.1, rate);
        let dies = libm::expf(-rate.sample / 0.030);

        std::array::from_fn(|i| {
            let w = 1.5 * soft_noise[i];
            self.boot *= dies;
            let breath = self.bare[0].low(drawn[i]);
            self.bare[1].low(breath) * drawn_gain.at(i)
                + (self.valve[0].band(w) + 0.30 * self.valve[1].band(w)) * air.at(i)
                + self.valve[2].band(w) * rush.at(i)
                + self.pump.low(self.beat.sine(58.0, rate) + 0.8 * w) * heart * 0.055
                + self.jaw.band(w) * swallow * 0.09
                + self.boots.band(w * 0.8 + 0.6) * self.boot * stopped * 0.22
        })
    }
}
