//! The places of the story, as sound: what goes on in each by itself, and the room it goes on in.

use crate::bank::{Bank, Clip, MURMUR, ROAR, Texture, Weave};
use crate::dsp::{CHUNK, Chunk, Drift, Filter, Follow, Gain, Noise, Rate, Stereo, Turn, soft};
use crate::room::{NONE, Walls};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Wherever the flight is: in the cockpit or beside the jet, as `Heard::outside` says.
    #[default]
    Flight,
    /// Out of doors at dawn, away from the jets.
    CarPark,
    Corridor,
    /// A hall full of people, and another on a screen over a slow link.
    MassBrief,
    BriefingRoom,
    LifeSupport,
    /// Outside among running carts and jets.
    FlightLine,
    /// Sitting in the jet on the ground. `open`, `apu` and `stopped` say how far along it is.
    InTheJet,
    Bar,
    /// The verge outside, late in the evening.
    Evening,
    /// Inside the old radar aircraft. `mains` is 0 cold and dark .. 1 powered; `q` above 0 is flying.
    OldJet,
    /// A hangar of sheet steel with a jet in it: the game on foot. Nothing goes on in it but the game.
    Hangar,
    /// Open space inside a sealed pod: only what travels through the hull and the pilot's own breath.
    Space,
}

impl Place {
    pub const ALL: [Place; 13] = [
        Place::Flight,
        Place::CarPark,
        Place::Corridor,
        Place::MassBrief,
        Place::BriefingRoom,
        Place::LifeSupport,
        Place::FlightLine,
        Place::InTheJet,
        Place::Bar,
        Place::Evening,
        Place::OldJet,
        Place::Hangar,
        Place::Space,
    ];

    pub fn walls(self) -> Walls {
        let walls = |rings, wet, dull, size| Walls { rings, wet, dull, size };
        match self {
            Place::Flight | Place::CarPark | Place::Evening | Place::FlightLine | Place::Space => NONE,
            Place::Corridor => walls(1.0, 0.42, 3_800.0, 0.45),
            Place::MassBrief => walls(1.3, 0.38, 3_000.0, 1.0),
            Place::BriefingRoom => walls(0.35, 0.22, 3_000.0, 0.22),
            Place::LifeSupport => walls(0.5, 0.25, 4_200.0, 0.35),
            Place::InTheJet => walls(0.08, 0.10, 2_500.0, 0.10),
            Place::Bar => walls(0.6, 0.28, 3_500.0, 0.40),
            Place::OldJet => walls(0.25, 0.22, 2_600.0, 0.30),
            // A hall of thirty metres: a shot comes back three times off its walls before it is gone. (invented)
            Place::Hangar => walls(1.5, 0.36, 2_400.0, 1.0),
        }
    }

    /// The floor that a step falls on.
    pub fn floor(self) -> Floor {
        match self {
            Place::CarPark | Place::Evening => Floor::Grass,
            Place::FlightLine | Place::Flight => Floor::Concrete,
            Place::InTheJet | Place::Space => Floor::Metal,
            Place::OldJet | Place::Hangar => Floor::Concrete,
            _ => Floor::Lino,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    Concrete,
    Lino,
    Grass,
    /// A ladder, or the stairs up to a door.
    Metal,
    /// Thin carpet on an aircraft's floor.
    Deck,
}

/// One real recording going on in a place.
#[derive(Clone, Copy, Debug)]
pub struct Bed {
    sides: [Texture; 2],
    level: Gain,
    top: [Filter; 2],
    bottom: [Filter; 2],
}

const PEOPLE: Weave = MURMUR;
/// Hands at work: long enough to tell what they do.
const HANDS: Weave = Weave { scrap: [0.9, 2.2], overlap: 0.12 };
/// A bird has to be let finish.
const BIRDS: Weave = Weave { scrap: [5.0, 9.0], overlap: 0.8 };

impl Bed {
    pub fn new(clip: Clip, weave: Weave, seed: u32, rate: Rate) -> Bed {
        Bed {
            sides: [Texture::new(clip, weave, seed, rate), Texture::new(clip, weave, seed ^ 0x55aa_33cc, rate)],
            level: Gain::default(),
            top: Default::default(),
            bottom: Default::default(),
        }
    }

    /// Adds itself at a level and speed, between two pitches. `wide` is 0 for one point and 1 for all round.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, out: &mut Stereo, bank: &Bank, level: f32, speed: f32, [low, high]: [f32; 2], wide: f32, rate: Rate) {
        let level = self.level.to(level);
        if level.is_silent() {
            return;
        }
        let [a, b] = [0, 1].map(|i| self.sides[i].play(bank, speed, rate));
        // The same power however wide.
        let own = libm::sqrtf(0.5 + 0.5 * wide);
        let other = libm::sqrtf(0.5 - 0.5 * wide);
        for (side, x) in out.iter_mut().enumerate() {
            self.top[side].tune(high, 0.6, rate);
            self.bottom[side].tune(low, 0.6, rate);
            let (mine, theirs) = if side == 0 { (&a, &b) } else { (&b, &a) };
            for (i, x) in x.iter_mut().enumerate() {
                let y = own * mine[i] + other * theirs[i];
                *x += self.bottom[side].high(self.top[side].low(y)) * level.at(i);
            }
        }
    }
}

const ALL: [f32; 2] = [25.0, 15_000.0];

/// What the story says of the moment, for the places.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// 0 .. 1, for each place, so that one fades into the next.
    pub share: [f32; Place::ALL.len()],
    pub mains: f32,
    pub flying: f32,
    /// How stirred up the people are.
    pub stir: [f32; 2],
    pub apu: f32,
    pub turning: f32,
}

pub struct Places {
    dawn: Bed,
    building: Bed,
    crowd: Bed,
    screen: Bed,
    kit: Bed,
    line: Bed,
    cart: Bed,
    jets: Bed,
    apu: Bed,
    racks: Bed,
    crew: Bed,
    luck: Noise,
    /// Lamps, a projector's fan, a refrigerator.
    lamps: [Turn; 2],
    lamp_gain: Gain,
    fan: [Filter; 2],
    fan_gain: Gain,
    /// A popcorn machine: how hard each pop still rings, and in what voice.
    pop: f32,
    pops: [Filter; 2],
    pop_gain: Gain,
    /// Cold metal ticking, wind at a door.
    tick: f32,
    ticks: Filter,
    wind: Filter,
    wind_gain: Gain,
    gusts: Drift,
    /// Racks of old electronics coming up one after another.
    motors: [Turn; 4],
    motor_gain: [Gain; 4],
    mains: Follow,
}

impl Places {
    pub fn new(rate: Rate) -> Places {
        let bed = |clip, weave, seed| Bed::new(clip, weave, seed, rate);
        Places {
            dawn: bed(Clip::Dawn, BIRDS, 11),
            building: bed(Clip::Building, ROAR, 12),
            crowd: bed(Clip::Crowd, PEOPLE, 13),
            screen: bed(Clip::Crowd, PEOPLE, 14),
            kit: bed(Clip::Kit, HANDS, 15),
            line: bed(Clip::Line, ROAR, 16),
            cart: bed(Clip::Cart, ROAR, 17),
            jets: bed(Clip::Idle, ROAR, 18),
            apu: bed(Clip::Apu, ROAR, 19),
            racks: bed(Clip::Racks, ROAR, 20),
            crew: bed(Clip::Crew, ROAR, 21),
            luck: Noise::new(0x1357_2467, rate),
            lamps: Default::default(),
            lamp_gain: Default::default(),
            fan: Default::default(),
            fan_gain: Default::default(),
            pop: 0.0,
            pops: Default::default(),
            pop_gain: Default::default(),
            tick: 0.0,
            ticks: Default::default(),
            wind: Default::default(),
            wind_gain: Default::default(),
            gusts: Drift::new(0x2468_1357, 0.35, rate),
            motors: Default::default(),
            motor_gain: Default::default(),
            mains: Follow(0.0),
        }
    }

    /// What is out of doors, or outside the aircraft one is sitting in: a canopy or an open door changes it.
    pub fn outdoors(&mut self, bank: &Bank, s: &Scene, white: &Chunk, rate: Rate) -> Stereo {
        let mut out = [[0.0; CHUNK]; 2];
        let at = |p: Place| s.share[p as usize];
        let (park, line, jet, evening, old) =
            (at(Place::CarPark), at(Place::FlightLine), at(Place::InTheJet), at(Place::Evening), at(Place::OldJet));
        self.dawn.add(&mut out, bank, 0.30 * park + 0.12 * evening, 1.0, [1_300.0, 12_000.0], 0.7, rate);
        // From over there the line is a hum behind the buildings.
        let far = 0.10 * park + 0.07 * evening;
        self.line.add(
            &mut out,
            bank,
            0.62 * line + 0.40 * jet + far + 0.05 * old,
            1.0,
            if far > 0.02 { [40.0, 420.0] } else { ALL },
            0.8,
            rate,
        );
        self.cart.add(&mut out, bank, 0.34 * line + 0.26 * jet * (1.0 - 0.8 * s.turning), 1.0, ALL, 0.4, rate);
        // One's own engines are behind one's head: speed and pitch both follow how fast they turn, so a start
        // that fails sinks as a real one does.
        let own = libm::powf(s.turning, 1.4);
        self.jets.add(
            &mut out,
            bank,
            1.5 * jet * own + 0.22 * line,
            if jet > 0.5 { 0.16 + 0.84 * s.turning } else { 0.97 },
            ALL,
            0.6,
            rate,
        );
        // The small turbine first: from a quarter of its speed to all of it, two octaves in six seconds.
        self.apu.add(&mut out, bank, 1.0 * jet * libm::sqrtf(s.apu), 0.24 + 0.76 * s.apu, ALL, 0.3, rate);

        let gust = 1.0 + 0.5 * self.gusts.next();
        self.wind.tune(330.0 + 140.0 * gust, 0.6, rate);
        let wind = self.wind_gain.to((0.018 * park + 0.022 * evening + 0.09 * line + 0.03 * old) * gust.max(0.1));
        for (i, w) in white.iter().enumerate() {
            let y = self.wind.band(*w) * wind.at(i);
            out[0][i] += y;
            out[1][i] += y;
        }
        out
    }

    /// What is in the room with the listener.
    pub fn indoors(&mut self, bank: &Bank, s: &Scene, white: &Chunk, rate: Rate) -> Stereo {
        let mut out = [[0.0; CHUNK]; 2];
        let at = |p: Place| s.share[p as usize];
        let (hall, mass, small, kit, bar, old, hangar) = (
            at(Place::Corridor),
            at(Place::MassBrief),
            at(Place::BriefingRoom),
            at(Place::LifeSupport),
            at(Place::Bar),
            at(Place::OldJet),
            at(Place::Hangar),
        );
        let inside = hall + mass + small + kit + bar;
        self.building.add(&mut out, bank, 0.050 * hall + 0.035 * (mass + small + kit) + 0.03 * bar + 0.040 * hangar, 1.0, ALL, 0.6, rate);
        // Through a wall it is only the bottom of voices.
        let near = mass + bar;
        let people = 0.75 * mass * (0.55 + 0.75 * s.stir[0]) + 1.05 * bar * (0.8 + 0.4 * s.stir[0]) + 0.05 * hall + 0.018 * small;
        self.crowd.add(&mut out, bank, people, 1.0, if near > 0.05 { ALL } else { [90.0, 430.0] }, 0.9, rate);
        // The far room, out of one loudspeaker.
        self.screen.add(&mut out, bank, 0.32 * mass * (0.15 + 0.85 * s.stir[1]), 0.97, [420.0, 2_600.0], 0.0, rate);
        self.kit.add(&mut out, bank, 0.30 * kit, 1.0, ALL, 0.6, rate);

        // Tubes in the ceiling at twice the mains.
        let lamps = self.lamp_gain.to(0.0022 * (hall + 0.6 * (small + kit) + 1.2 * hangar) + 0.003 * bar);
        self.fan[0].tune(310.0, 1.4, rate);
        self.fan[1].tune(1_250.0, 0.7, rate);
        let fan = self.fan_gain.to(0.009 * (small + 0.7 * mass) + 0.003 * (inside - small - mass) + 0.004 * hangar);

        // Slow, then a rush, then slow again, over and over.
        let kettle = self.pop_gain.to(1.5 * bar);
        let busy = 4.5 * (1.0 + 0.9 * self.gusts.next()).clamp(0.15, 2.0);
        // A pop is a tiny crack in a steel pan with a lid on.
        self.pops[0].tune(2_400.0, 0.7, rate);
        self.pops[1].tune(980.0, 2.2, rate);
        let gone = libm::expf(-rate.sample / 0.0022);

        // The old jet. Cold, it ticks. Then a contactor, the hum of the cart's 400 hertz, and the racks.
        let mains = self.mains.to(s.mains, 0.9, rate);
        let fly = s.flying;
        self.racks.add(
            &mut out,
            bank,
            0.95 * old * soft(mains) * (1.0 - 0.7 * fly),
            0.55 + 0.45 * soft(1.3 * mains),
            ALL,
            0.7,
            rate,
        );
        self.crew.add(&mut out, bank, 1.05 * old * fly, 1.0, ALL, 0.7, rate);
        let motors: [_; 4] = std::array::from_fn(|k| {
            // Each starts a little after the last.
            let up = soft((mains * 1.9 - 0.22 * k as f32).clamp(0.0, 1.0));
            (self.motor_gain[k].to(old * up * [0.016, 0.009, 0.007, 0.0045][k] * (1.0 - 0.6 * fly)), up)
        });
        self.ticks.tune(3_400.0, 7.0, rate);
        let cold = old * (1.0 - mains);
        for i in 0..CHUNK {
            let w = white[i];
            if self.luck.chance() < rate.sample * busy {
                self.pop = 0.35 + 0.65 * self.luck.chance();
            }
            if self.luck.chance() < rate.sample * 0.55 {
                self.tick = 0.1 + 0.5 * self.luck.chance();
            }
            let hum = self.lamps[0].sine(120.0, rate);
            // A tube's buzz is sharp-edged: mostly high harmonics of the hum.
            let hum = (0.5 * hum + 0.8 * hum * hum * hum * hum * hum * hum * hum + 0.25 * self.lamps[1].sine(1_080.0, rate))
                * lamps.at(i);
            let fan = (self.fan[0].band(w) + 0.7 * self.fan[1].band(w)) * fan.at(i);
            let burst = self.pop * (0.7 + w);
            let pop = (self.pops[0].band(burst) + 0.8 * self.pops[1].band(burst)) * kettle.at(i);
            let tick = self.ticks.band(self.tick * (0.6 + w)) * 0.05 * cold;
            self.pop *= gone;
            self.tick *= gone;
            let mut middle = hum + fan + pop + tick;
            for (k, (gain, up)) in motors.iter().enumerate() {
                middle += self.motors[k].sine([400.0, 1_185.0, 797.0, 2_390.0][k] * (0.35 + 0.65 * up), rate) * gain.at(i);
            }
            out[0][i] += middle;
            out[1][i] += middle;
        }
        out
    }
}
