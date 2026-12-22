//! Puts the voices together.

use crate::cockpit::Cockpit;
use crate::dsp::{CHUNK, Chunk, Filter, Follow, Gain, Noise, Pink, Rate, Slide, Stereo, between, soft};
use crate::heard::{Cue, Heard};
use crate::limit::Limiter;
use crate::outside::Outside;
use crate::strike::Strikes;
use crate::tone::Tones;

/// A story older than this was not being listened to.
const STALE: f32 = 0.25;
/// Bring a flight at full volume to about -24 LUFS, in the cockpit and outside.
const INSIDE: f32 = 0.42;
const OUTSIDE: f32 = 0.23;
/// Knocks, against the rest.
const KNOCKS: f32 = 0.6;
/// Length of a slab of runway.
const SLAB: f32 = 7.6;

/// Noise shared by the voices: left, right and middle.
pub struct Hiss {
    pub white: [Chunk; 3],
    pub pink: [Chunk; 3],
}

/// The moment as the voices want it, smoothed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now {
    pub power: f32,
    /// Shaft speed, slower to follow.
    pub spool: f32,
    pub burner: f32,
    /// The burner lighting: how far it is ahead of a moment ago.
    pub kick: f32,
    /// How hard the air rushes, 1 at 400 knots near sea level, and the same as 0..1 of the way to very fast.
    pub wind: f32,
    pub fast: f32,
    pub transonic: f32,
    /// The flow coming off the wing.
    pub torn: f32,
    pub shake: f32,
    pub load: f32,
    pub strain: f32,
    pub faint: f32,
    pub gear: f32,
    pub gear_moving: f32,
    pub brake: f32,
    pub rolling: f32,
    pub ahead: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Smooth {
    power: Follow,
    spool: Follow,
    burner: [Follow; 2],
    q: Follow,
    mach: Follow,
    alpha: Follow,
    shake: Follow,
    strain: Follow,
    faint: Follow,
    gear: Follow,
    gear_moving: Follow,
    brake: Follow,
    rolling: Follow,
    ahead: Follow,
}

impl Smooth {
    fn now(&mut self, h: &Heard, rate: Rate) -> Now {
        let burner = self.burner[0].to(h.burner, 0.04, rate);
        let kick = (burner - self.burner[1].to(burner, 0.35, rate)).max(0.0);
        let q = self.q.to(h.q, 0.12, rate);
        let mach = (self.mach.to(h.mach, 0.12, rate) - 0.99) / 0.045;
        let shake = self.shake.to(h.buffet, 0.06, rate);
        let wind = libm::powf(q / 26_000.0, 0.72);
        let strain = self.strain.to(h.strain, 0.10, rate);
        Now {
            power: self.power.to(h.power, 0.10, rate),
            spool: self.spool.to(h.power, 0.30, rate),
            burner,
            kick,
            wind,
            fast: soft(libm::sqrtf(q / 90_000.0)),
            transonic: libm::expf(-mach * mach),
            torn: soft((self.alpha.to(h.alpha, 0.08, rate).abs() - 7.0) / 17.0),
            // The same shake is a harder one in thicker air.
            shake: shake * (0.35 + 0.65 * wind.min(1.3)),
            load: strain,
            strain,
            faint: self.faint.to(h.faint, 0.20, rate),
            gear: self.gear.to(h.gear, 0.05, rate),
            gear_moving: self.gear_moving.to(h.gear_moving, 0.08, rate),
            brake: self.brake.to(h.brake, 0.05, rate),
            rolling: libm::sqrtf(self.rolling.to((h.rolling / 75.0).min(1.3), 0.05, rate)),
            ahead: self.ahead.to(h.ahead, 0.05, rate),
        }
    }
}

pub struct Synth {
    rate: Rate,
    smooth: Smooth,
    noise: [Noise; 3],
    knock: Noise,
    pink: [Pink; 3],
    cockpit: Cockpit,
    outside: Outside,
    strikes: Strikes,
    tones: Tones,
    /// How far along the slab the wheels are, and the knock at its end.
    slab: f32,
    joint: f32,
    joints: Filter,
    /// Flying and not paused, a jet in one piece, where the listener is, and how loud.
    live: Follow,
    whole: Follow,
    place: Follow,
    volume: Follow,
    gains: [Gain; 4],
    floor: [Filter; 2],
    limiter: Limiter,
    counts: Option<[f32; Cue::ALL.len()]>,
    clock: f32,
    /// Sound made and not yet asked for.
    ready: Stereo,
    given: usize,
}

impl Synth {
    /// `hz` is samples a second.
    pub fn new(hz: f32) -> Synth {
        let rate = Rate::new(if hz.is_finite() { hz.clamp(8_000.0, 384_000.0) } else { 48_000.0 });
        let mut joints = Filter::default();
        joints.tune(170.0, 1.0, rate);
        let mut floor = Filter::default();
        // Nothing useful lives below this, and it moves loudspeakers for no sound.
        floor.tune(26.0, 0.7, rate);
        Synth {
            rate,
            smooth: Smooth::default(),
            noise: [0x9e37_79b9, 0x7f4a_7c15, 0xbf58_476d].map(|seed| Noise::new(seed, rate)),
            knock: Noise::new(0x94d0_49bb, rate),
            pink: [Pink::new(rate); 3],
            cockpit: Cockpit::new(rate),
            outside: Outside::new(rate),
            strikes: Strikes::new(),
            tones: Tones::new(),
            slab: 0.0,
            joint: 0.0,
            joints,
            live: Follow(0.0),
            whole: Follow(1.0),
            place: Follow(0.0),
            volume: Follow(0.0),
            gains: Default::default(),
            floor: [floor; 2],
            limiter: Limiter::new(rate),
            counts: None,
            clock: 0.0,
            ready: [[0.0; CHUNK]; 2],
            given: CHUNK,
        }
    }

    /// The next samples, left and right, as many as the shorter of the two holds. The same whether they are
    /// asked for a few at a time or many.
    pub fn render(&mut self, heard: &Heard, left: &mut [f32], right: &mut [f32]) {
        let heard = heard.sane();
        self.take_cues(&heard);
        for (l, r) in left.iter_mut().zip(right) {
            if self.given == CHUNK {
                self.ready = self.chunk(&heard);
                self.given = 0;
            }
            (*l, *r) = (self.ready[0][self.given], self.ready[1][self.given]);
            self.given += 1;
        }
    }

    fn take_cues(&mut self, heard: &Heard) {
        let stale = (heard.clock - self.clock).abs() > STALE;
        self.clock = heard.clock;
        let before = self.counts.replace(heard.counts);
        let Some(before) = before.filter(|_| !stale) else { return };
        for (cue, (was, is)) in Cue::ALL.into_iter().zip(before.into_iter().zip(heard.counts)) {
            if was != is {
                self.tones.cue(cue);
                self.strikes.cue(cue, heard.firmness);
            }
        }
    }

    fn chunk(&mut self, h: &Heard) -> Stereo {
        let rate = self.rate;
        let live = self.live.to(h.playing, 0.035, rate);
        let volume = self.volume.to(h.volume, 0.03, rate);
        // Close enough to nothing to stop altogether, once the slide down to it is over.
        let still = live < 1e-4 && h.playing == 0.0;
        if still {
            self.live.0 = 0.0;
            self.strikes.clear();
        }
        let live = self.live.0;
        let [live_gain, volume_gain] = [self.gains[0].to(live), self.gains[1].to(volume)];
        let mut out = [[0.0; CHUNK]; 2];
        if !live_gain.is_silent() {
            out = self.world(h);
            for (i, x) in out.iter_mut().flat_map(|side| side.iter_mut().enumerate()) {
                *x *= live_gain.at(i);
            }
        } else if self.tones.quiet() {
            return self.limiter.pass(out);
        }
        let tones = self.tones.play(live, rate);
        for (side, floor) in out.iter_mut().zip(&mut self.floor) {
            for (i, x) in side.iter_mut().enumerate() {
                *x = floor.high(*x + tones[i]) * volume_gain.at(i);
            }
        }
        self.limiter.pass(out)
    }

    fn world(&mut self, h: &Heard) -> Stereo {
        let rate = self.rate;
        let now = self.smooth.now(h, rate);
        let white: [Chunk; 3] = std::array::from_fn(|i| self.noise[i].chunk());
        let hiss = Hiss { pink: std::array::from_fn(|i| self.pink[i].chunk(&white[i])), white };
        let joints = self.joints(h.rolling, now.rolling);
        // A wreck falls silent at once, and a new jet comes up gently.
        let whole = self.whole.to(h.alive, if h.alive > 0.5 { 0.30 } else { 0.07 }, rate);
        let place = self.place.to(h.outside, 0.03, rate);
        let [inside, outside] = between(place).map(|x| if x < 1e-3 { 0.0 } else { x });
        let [here, there] = [self.gains[2].to(inside * whole * INSIDE), self.gains[3].to(outside * whole * OUTSIDE)];
        let mut out = [[0.0; CHUNK]; 2];
        // Only the place that is heard is worked out.
        if !here.is_silent() {
            mix(&mut out, &self.cockpit.play(&now, &hiss, &joints, rate), here);
        }
        if !there.is_silent() {
            mix(&mut out, &self.outside.play(&now, &hiss, &joints, rate), there);
        }
        let strikes = self.strikes.play(&mut self.knock, [inside, outside], rate);
        for (i, x) in out.iter_mut().flat_map(|side| side.iter_mut().enumerate()) {
            *x += strikes[i] * KNOCKS;
        }
        out
    }

    /// The knock of each gap between the slabs of the runway.
    fn joints(&mut self, speed: f32, level: f32) -> Chunk {
        let step = speed * self.rate.sample / SLAB;
        let dies = libm::expf(-self.rate.sample / 0.004);
        std::array::from_fn(|_| {
            self.slab += step;
            if self.slab >= 1.0 {
                self.slab = self.slab.fract();
                self.joint = 1.0;
            }
            self.joint *= dies;
            self.joints.band(self.joint) * level * 0.35
        })
    }
}

fn mix(out: &mut Stereo, from: &Stereo, gain: Slide) {
    for (out, from) in out.iter_mut().zip(from) {
        for (i, (x, y)) in out.iter_mut().zip(from).enumerate() {
            *x += y * gain.at(i);
        }
    }
}
