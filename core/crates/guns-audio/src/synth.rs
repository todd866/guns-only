//! Puts the voices together.

use crate::anthem::Anthem;
use crate::away::{ALONGSIDE, Away};
use crate::bank::{Bank, Clip, Once, Shared};
use crate::cockpit::Cockpit;
use crate::dsp::{CHUNK, Chunk, Filter, Follow, Gain, Noise, Pink, Rate, Slide, Stereo, between, soft};
use crate::ear::{Body, Ear};
use crate::heard::{Cue, Heard};
use crate::helo::{Helo, Many};
use crate::limit::Limiter;
use crate::dial::Dial;
use crate::motor::Motor;
use crate::outside::Outside;
use crate::prop::Prop;
use crate::quad::Quad;
use crate::place::{Floor, Place, Places, Scene};
use crate::pod::Pod;
use crate::radio::Radio;
use crate::reflection::Reflect;
use crate::room::Room;
use crate::siren::FireSound;
use crate::strike::Strikes;
use crate::tone::Tones;

/// A story older than this was not being listened to.
const STALE: f32 = 0.25;
/// Knocks, against the rest.
const KNOCKS: f32 = 0.6;
/// Length of a slab of runway.
const SLAB: f32 = 7.6;
/// How late the far room is.
const LATE: f32 = 4.0;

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
    /// How fast the engines turn, against idling.
    pub turning: f32,
    /// The helicopter: see `Heard`.
    pub q: f32,
    pub rotor: f32,
    pub lift: f32,
    pub slap: f32,
    pub stall: f32,
    pub torque: f32,
    pub free: f32,
    pub winch: f32,
    pub afloat: f32,
    pub ship: f32,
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
    turning: Follow,
    apu: Follow,
    flying: Follow,
    share: [Follow; Place::ALL.len()],
    up: Follow,
    craft: Follow,
    many: Follow,
    helo: [Follow; 9],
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
            turning: self.turning.to(1.0 - h.stopped, 0.35, rate),
            q,
            rotor: self.helo[0].to(h.rotor, 0.10, rate),
            lift: self.helo[1].to(h.lift, 0.08, rate),
            slap: self.helo[2].to(h.slap, 0.12, rate),
            stall: self.helo[3].to(h.stall, 0.10, rate),
            torque: self.helo[4].to(h.torque, 0.15, rate),
            winch: self.helo[5].to(h.winch, 0.08, rate),
            afloat: self.helo[6].to(h.afloat, 0.30, rate),
            ship: self.helo[7].to(h.ship, 0.40, rate),
            free: self.helo[8].to(h.free, 0.25, rate),
        }
    }
}

pub struct Synth {
    rate: Rate,
    bank: Shared,
    places: Places,
    ear: Ear,
    body: Body,
    room: Room,
    away: Away,
    reflection: Reflect,
    radio: Radio,
    helo: Helo,
    prop: Prop,
    many: Many,
    anthem: Anthem,
    motor: Motor,
    fire: FireSound,
    dial: Dial,
    quad: Quad,
    pod: Pod,
    stand: Follow,
    voice: Option<Once>,
    /// Seconds for which somebody has the radio open to breathe.
    sending: f32,
    /// Recordings being played through once, out of doors and in.
    once: [Option<Once>; 16],
    /// How stirred up the near room was, a chunk at a time, for the far one.
    stirs: Vec<f32>,
    stirred: usize,
    /// Seconds until the jet may moan again.
    moan: f32,
    pushed: f32,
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
    snow: crate::snow::Snow,
    gains: [Gain; 8],
    floor: [Filter; 2],
    limiter: Limiter,
    counts: Option<[f32; Cue::ALL.len()]>,
    clock: f32,
    /// Sound made and not yet asked for.
    ready: Stereo,
    given: usize,
}

impl Synth {
    /// `hz` is samples a second. The recordings come from a bank that others fill, before or meanwhile;
    /// until then there is only what can be made on the spot.
    pub fn new(hz: f32, bank: Shared) -> Synth {
        let rate = Rate::new(if hz.is_finite() { hz.clamp(8_000.0, 384_000.0) } else { 48_000.0 });
        let mut joints = Filter::default();
        joints.tune(170.0, 1.0, rate);
        let mut floor = Filter::default();
        // Nothing useful lives below this, and it moves loudspeakers for no sound.
        floor.tune(26.0, 0.7, rate);
        Synth {
            rate,
            bank,
            places: Places::new(rate),
            ear: Ear::new(),
            body: Body::new(rate),
            room: Room::new(rate),
            away: Away::new(rate),
            reflection: Reflect::new(rate),
            radio: Radio::new(rate),
            helo: Helo::new(rate),
            prop: Prop::new(rate),
            many: Many::new(rate),
            anthem: Anthem::new(rate),
            motor: Motor::new(rate),
            fire: FireSound::new(rate),
            dial: Dial::new(rate),
            quad: Quad::new(rate),
            pod: Pod::new(),
            stand: Follow(0.0),
            voice: None,
            sending: 0.0,
            once: [None; 16],
            stirs: vec![0.0; (LATE / rate.chunk) as usize],
            stirred: 0,
            moan: 0.0,
            pushed: 0.0,
            smooth: Smooth::default(),
            noise: [0x9e37_79b9, 0x7f4a_7c15, 0xbf58_476d].map(|seed| Noise::new(seed, rate)),
            knock: Noise::new(0x94d0_49bb, rate),
            pink: [Pink::new(rate); 3],
            cockpit: Cockpit::new(rate),
            outside: Outside::new(rate),
            strikes: Strikes::new(rate),
            tones: Tones::new(),
            slab: 0.0,
            joint: 0.0,
            joints,
            live: Follow(0.0),
            whole: Follow(1.0),
            place: Follow(0.0),
            volume: Follow(0.0),
            snow: crate::snow::Snow::new(rate),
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
        if stale || heard.playing == 0.0 { self.strikes.stop_passes(); }
        if stale {
            self.reflection.clear();
            let dt=heard.clock-self.clock;
            self.snow.gap(self.rate,dt>0. && dt<1. && heard.snow_cable>0. && heard.snow_sheaves>0.);
        }
        self.clock = heard.clock;
        let before = self.counts.replace(heard.counts);
        let Some(before) = before.filter(|_| !stale) else { return };
        for (cue, (was, is)) in Cue::ALL.into_iter().zip(before.into_iter().zip(heard.counts)) {
            if was != is {
                if cue == Cue::JetPass {
                    if heard.playing != 0.0 {
                        let rounds = (is as u16).wrapping_sub(was as u16);
                        self.strikes.passing(u32::from(rounds), heard.pass_side, heard.pass_gain);
                    }
                    continue;
                }
                self.tones.cue(cue);
                self.strikes.cue(cue, heard.firmness, heard.place().floor(), &mut self.knock);
                match cue {
                    Cue::Step => self.step(heard.place().floor()),
                    Cue::StairStep => self.step(Floor::Metal),
                    Cue::Moan => self.moan(1.0),
                    Cue::DoorOpens => self.blow(Clip::DoorBar, 1.0, 0.9),
                    Cue::DoorShuts => self.blow(Clip::DoorShut, 0.92, 1.1),
                    Cue::Cup => self.blow(Clip::Clink, 0.80, 0.16),
                    Cue::BagDown => self.blow(Clip::SetDown, 0.70, 0.8),
                    Cue::Visor => self.blow(Clip::Latch, 1.5, 0.30),
                    Cue::Buckle => {
                        let clip = [Clip::Buckle1, Clip::Buckle2, Clip::Buckle3][(self.knock.chance() * 2.99) as usize];
                        self.blow(clip, 1.0, 0.45);
                    }
                    // The hooks go home one side and then the other; big ones.
                    Cue::CanopySealed => {
                        self.ear.sealed();
                        self.blow(Clip::DoorShut, 0.62, 1.0);
                        self.blow(Clip::Latch, 0.55, 0.9);
                    }
                    Cue::PowerOn => self.blow(Clip::Latch, 0.70, 1.3),
                    // Under a rotor hardly anything else is heard at all. These are as loud as life lets them be.
                    Cue::Geese | Cue::Cranes => {
                        let clip = if cue == Cue::Geese { Clip::Geese } else { Clip::Cranes };
                        let speed = 0.95 + 0.1 * self.knock.chance();
                        self.begin(Once::new(clip, speed, 0.16 * heard.near * heard.outside));
                    }
                    Cue::Voice => self.voice = Some(Once::new(Clip::Voice, 1.0, 1.0)),
                    // Nobody else is sending, so it opens the radio for itself.
                    Cue::Breath => {
                        self.sending = 0.9;
                        self.voice = Some(Once::new(Clip::Breath1, 1.15, 0.35));
                    }
                    _ => {}
                }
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
            self.reflection.clear();
            self.snow.clear(self.rate);
            self.strikes.clear();
            self.once = [None; 16];
            self.voice = None;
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
        let outside = self.place.to(h.outside, 0.03, rate);
        let share: [f32; Place::ALL.len()] = std::array::from_fn(|i| {
            let here = if h.place as usize == i { 1.0 } else { 0.0 };
            soft(self.smooth.share[i].to(here, 0.10, rate))
        });
        let flight = share[Place::Flight as usize];
        let [inside, outside] = between(outside).map(|x| if x * flight < 1e-3 { 0.0 } else { x * flight });
        let [here, there] = [self.gains[2].to(inside), self.gains[3].to(outside)];
        let bank = self.bank.clone();
        let mut world = [[0.0; CHUNK]; 2];
        let mut cabin = [[0.0; CHUNK]; 2];

        // The flight. Only the side of the glass that is heard is worked out.
        let craft = self.smooth.craft.to(h.craft, 0.05, rate);
        // From one to another there is a moment of neither.
        let [jet_gain, helo_gain] = [self.gains[5].to((1.0 - craft).max(0.0)), self.gains[6].to(1.0 - (craft - 1.0).abs())];
        let prop_gain = self.gains[7].to((craft - 1.0).max(0.0));
        let up = self.smooth.up.to(h.up, 0.05, rate);
        let far = h.far.max(ALONGSIDE);
        let bend = self.away.hear(far, rate);
        let mut beside = [[0.0; CHUNK]; 2];
        if !jet_gain.is_silent() {
            if !here.is_silent() {
                let mut one = self.cockpit.play(&bank, &now, &hiss, &joints, rate);
                scale(&mut one, jet_gain);
                mix(&mut cabin, &one, here);
            }
            if !there.is_silent() {
                let mut one = self.outside.play(&bank, &now, bend, &hiss, &joints, rate);
                scale(&mut one, jet_gain);
                mix_all(&mut beside, &one);
            }
        }
        self.reflection.play(&mut cabin, &mut beside, h, rate);
        if !helo_gain.is_silent() {
            let [mut within, mut without] =
                self.helo.play(&bank, &now, [!here.is_silent(), !there.is_silent()], bend, &hiss, rate);
            scale(&mut within, helo_gain);
            scale(&mut without, helo_gain);
            mix(&mut cabin, &within, here);
            mix_all(&mut beside, &without);
        }
        if !prop_gain.is_silent() {
            let mut one = self.prop.play(&now, outside, bend, h.rolling, &hiss, rate);
            scale(&mut one, prop_gain);
            mix(&mut cabin, &one, here);
            mix_all(&mut beside, &one);
        }
        if !there.is_silent() {
            if far > ALONGSIDE + 0.5 || h.up > 0.0 {
                // From a distance it comes from one place.
                let one: Chunk = std::array::from_fn(|i| 0.7 * (beside[0][i] + beside[1][i]));
                mix(&mut world, &[self.away.play(&one, up, rate); 2], there);
            } else {
                mix(&mut world, &beside, there);
            }
        }

        // The places.
        let stir = std::mem::replace(&mut self.stirs[self.stirred], h.stir);
        self.stirred = (self.stirred + 1) % self.stirs.len();
        let scene = Scene {
            share,
            mains: h.mains,
            flying: self.smooth.flying.to(if h.q > 500.0 { 1.0 } else { 0.0 }, 1.5, rate),
            stir: [h.stir, stir],
            apu: self.smooth.apu.to(h.apu, 0.25, rate),
            turning: now.turning,
        };
        let elsewhere = flight < 1.0;
        if elsewhere {
            mix_all(&mut world, &self.places.outdoors(&bank, &scene, &hiss.white[2], rate));
        }
        self.snow.mix(&mut world, h, &hiss, rate);
        self.play_once(&bank, &now, h, &mut world);
        let (jet, old) = (share[Place::InTheJet as usize], share[Place::OldJet as usize]);
        if jet + old > 0.0 {
            // The old jet's skin and door keep out about as much as a canopy.
            let open = if jet > old { h.open } else { 0.15 };
            self.ear.canopy(&mut world, open * (jet + old).min(1.0) + 1.0 - (jet + old).min(1.0), rate);
        }
        if elsewhere {
            mix_all(&mut world, &self.places.indoors(&bank, &scene, &hiss.white[0], rate));
            if jet > 0.0 {
                // With the engines turning the jet's own air comes on, and is most of what is left.
                let air = self.gains[4].to(0.62 * jet * (1.0 - 0.75 * h.open));
                mix(&mut cabin, &self.cockpit.play(&bank, &now, &hiss, &[0.0; CHUNK], rate), air);
            }
        }
        let space = share[Place::Space as usize];
        if space > 1e-4 || !self.pod.is_silent(h) {
            mix_all(&mut cabin, &self.pod.play(h, space, &hiss, rate));
        }
        mix_all(&mut world, &self.strikes.passes(outside, rate));
        let strikes = self.strikes.play(&mut self.knock, [1.0 - outside, outside], rate);
        for side in &mut world {
            for (x, y) in side.iter_mut().zip(&strikes) {
                *x += y * KNOCKS;
            }
        }
        self.room.play(&mut world, h.place().walls(), rate);
        mix_all(&mut world, &cabin);

        // A great many jets: the air of it through whatever is worn, and the floor of it past everything.
        let many = self.smooth.many.to(h.many, 0.25, rate);
        let mut floor = [0.0; CHUNK];
        if many > 1e-4 {
            let (through, air) = self.many.play(&bank, many, &hiss, rate);
            floor = through;
            mix_all(&mut world, &air);
        }
        if !self.quad.is_silent(h) {
            mix_all(&mut world, &self.quad.play(h, &hiss, rate));
        }
        if !self.motor.is_silent(h) {
            mix_all(&mut world, &self.motor.play(h, &hiss, rate));
        }
        if !self.fire.is_silent(h) {
            mix_all(&mut world, &self.fire.play(h, &hiss, rate));
        }
        if let Some(set) = self.dial.play(h.dial, h.shut, rate) {
            mix_all(&mut world, &[set; 2]);
        }
        // The anthem: all round whoever stands there, and on the radio of whoever does not.
        let ([there, sent], open) = self.sung(h, &hiss);
        mix_all(&mut world, &there);
        self.ear.pass(&mut world, h.wearing(), now.faint, rate);
        for side in &mut world {
            side.iter_mut().zip(&floor).for_each(|(x, y)| *x += y);
        }
        let effort = soft(now.strain).max(if space > 0.5 { 0.18 } else if elsewhere { 0.35 } else { 0.12 });
        // In the air the breath is there to be noticed now and then, not to fly with for an hour.
        // In a quiet space pod it is clear and intimate without drowning hull-conducted thrusters.
        let near = if space > 0.5 {
            0.42 + 0.18 * soft(now.strain * 2.0)
        } else {
            0.30 + 0.70 * (1.0 - flight).max(soft(now.strain * 1.5))
        };
        let body = self.body.play(&bank, &hiss.pink[1], h.wearing(), now.strain, effort, rate);
        // The radio is inside the helmet, so nothing comes between.
        let mut voice = [0.0; CHUNK];
        if self.voice.as_mut().is_some_and(|v| !v.play(&bank, &mut voice, rate)) {
            self.voice = None;
        }
        self.sending = (self.sending - rate.chunk).max(0.0);
        let coming_in = if self.sending > 0.0 { h.radio.max(0.9) } else { h.radio }.max(open);
        voice.iter_mut().zip(&sent[0]).for_each(|(x, y)| *x += y);
        let radio = self.radio.play(&voice, coming_in, h.key, &body, &mut self.knock, rate);
        for side in &mut world {
            for (i, x) in side.iter_mut().enumerate() {
                *x = (*x + body[i] * near) * whole + radio[i];
            }
        }
        world
    }

    /// The anthem where it is sung, what an open microphone there sends, and how well that comes in.
    fn sung(&mut self, h: &Heard, hiss: &Hiss) -> ([Stereo; 2], f32) {
        let stand = self.stand.to(h.stand, 0.05, self.rate);
        let (there, sent) =
            self.anthem.play(&self.bank, [h.song, h.crowd, stand, h.over], h.playing > 0.0, &hiss.pink, self.rate);
        // Nobody who stands there listens to it on a radio.
        let off = 1.0 - soft(4.0 * stand);
        ([there, [sent.map(|x| 0.34 * off * x); 2]], if h.crowd > 0.0 { 0.62 * off } else { 0.0 })
    }

    fn begin(&mut self, once: Once) {
        if let Some(free) = self.once.iter_mut().find(|o| o.is_none()) {
            *free = Some(once);
        }
    }

    /// A boot coming down: grit crushed under the heel, and a little more as the weight rolls over it.
    fn step(&mut self, floor: Floor) {
        self.body.step();
        let (level, speed) = match floor {
            Floor::Concrete => (0.55, 1.0),
            Floor::Lino => (0.16, 0.70),
            Floor::Metal => (0.30, 0.85),
            Floor::Deck => (0.06, 0.55),
            Floor::Grass => return,
        };
        let steps = [Clip::Step1, Clip::Step2, Clip::Step3, Clip::Step4, Clip::Step5, Clip::Step6];
        let heel = steps[(self.knock.chance() * 5.99) as usize];
        let mut once = Once::blow(heel, speed * (0.88 + 0.24 * self.knock.chance()), level * (0.75 + 0.5 * self.knock.chance()));
        once.edges = [0.004, 0.05];
        self.begin(once);
        // Then the weight rolls on to the toe, and sometimes finds a stone.
        let toe = steps[(self.knock.chance() * 5.99) as usize];
        let mut once = Once::new(toe, speed * (1.0 + 0.3 * self.knock.chance()), level * (0.25 + 0.30 * self.knock.chance()));
        (once.edges, once.wait) = ([0.020, 0.06], 0.09 + 0.07 * self.knock.chance());
        self.begin(once);
        if self.knock.chance() < 0.4 {
            let stone = if self.knock.chance() < 0.5 { Clip::Grit1 } else { Clip::Grit2 };
            let mut once = Once::blow(stone, speed * (0.9 + 0.4 * self.knock.chance()), 0.30 * level);
            once.wait = 0.05 + 0.12 * self.knock.chance();
            self.begin(once);
        }
    }

    /// A single real sound. Never quite the same twice.
    fn blow(&mut self, clip: Clip, speed: f32, level: f32) {
        let speed = speed * (0.94 + 0.12 * self.knock.chance());
        let level = level * (0.36 + 0.18 * self.knock.chance());
        self.begin(Once::blow(clip, speed, level));
    }

    /// Something in the F-22's nozzles sings when the power is touched on the ground. Everyone who has worked
    /// near one knows it.
    fn moan(&mut self, level: f32) {
        let clip = [Clip::Moan1, Clip::Moan2, Clip::Moan3][(self.knock.chance() * 2.99) as usize];
        let speed = 0.97 + 0.06 * self.knock.chance();
        let mut once = Once::new(clip, speed, level);
        once.edges = [0.45, 0.45];
        self.begin(once);
        self.moan = 2.5 + 4.0 * self.knock.chance();
    }

    fn play_once(&mut self, bank: &Bank, now: &Now, h: &Heard, world: &mut Stereo) {
        // It moans by itself while it taxis: slow on its wheels, near idle, and the power just opened.
        self.moan = (self.moan - self.rate.chunk).max(0.0);
        let push = now.power - std::mem::replace(&mut self.pushed, now.power);
        let taxiing = h.rolling > 0.3 && h.rolling < 20.0 && now.power < 0.35 && h.outside > 0.5;
        if taxiing && self.moan == 0.0 && push > 0.05 * self.rate.chunk {
            self.moan(0.8);
        }
        for slot in &mut self.once {
            let mut out = [0.0; CHUNK];
            if let Some(once) = slot {
                let on = once.play(bank, &mut out, self.rate);
                for side in world.iter_mut() {
                    for (x, y) in side.iter_mut().zip(&out) {
                        *x += y;
                    }
                }
                if !on {
                    *slot = None;
                }
            }
        }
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

fn mix_all(out: &mut Stereo, from: &Stereo) {
    for (x, y) in out.iter_mut().flatten().zip(from.iter().flatten()) {
        *x += y;
    }
}

fn scale(out: &mut Stereo, gain: Slide) {
    for side in out {
        side.iter_mut().enumerate().for_each(|(i, x)| *x *= gain.at(i));
    }
}
