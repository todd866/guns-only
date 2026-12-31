//! Something on four wheels: an engine with cylinders, tyres, and what they are on.
//!
//! An engine is heard as bangs, one for each cylinder in turn, and no two cylinders are quite alike. That is what makes it
//! an engine and not a note. Each bang is a push of air and a rattle, sent through a pipe and a block of iron. Under load
//! the push is harder; with no foot on it there is mostly the rattle. It is all made on the spot, so it costs no download.

use crate::dsp::{CHUNK, Chunk, Filter, Follow, Gain, Noise, Rate, Stereo, sine, soft};
use crate::heard::Heard;
use crate::synth::Hiss;
use guns_engine::{DriveState, EngineId, EngineSynth};

/// How loud each of eight is against the others (legacy tug diesel path).
const EACH: [f32; 8] = [1.0, 0.86, 1.09, 0.93, 1.04, 0.80, 0.97, 1.12];
/// Pitch of the fan and the gears against that of the engine.
const FAN: f32 = 11.0;

pub struct Motor {
    /// Physical 5.3-litre cross-plane V8 synthesiser (allocated once at startup; zero allocs during render).
    v8: Box<EngineSynth>,
    electric: Electric,
    coupling: Gain,
    clutch: Follow,
    turn: f32,
    which: usize,
    /// The push and the rattle of the bang that is going on (diesel tug fallback).
    push: f32,
    rattle: f32,
    /// Revs, work, diesel, shut in, skidding, loose ground and speed.
    now: [Follow; 7],
    luck: Noise,
    pipe: [Filter; 3],
    iron: [Filter; 2],
    fan: f32,
    engine: Gain,
    roar: [Filter; 2],
    roar_gain: Gain,
    squeal: [Filter; 2],
    squeal_gain: Gain,
    stones: Filter,
    stones_gain: Gain,
    horn: [f32; 2],
    horn_gain: Gain,
    dull: [Filter; 2],
}

impl Motor {
    pub fn new(rate: Rate) -> Motor {
        Motor {
            v8: Box::new(EngineSynth::new(EngineId::PickupV8, rate.hz)),
            electric: Electric::default(),
            coupling: Gain::default(),
            clutch: Follow::default(),
            turn: 0.0,
            which: 0,
            push: 0.0,
            rattle: 0.0,
            now: Default::default(),
            luck: Noise::new(0x2b1d_77e1, rate),
            pipe: Default::default(),
            iron: Default::default(),
            fan: 0.0,
            engine: Gain::default(),
            roar: Default::default(),
            roar_gain: Gain::default(),
            squeal: Default::default(),
            squeal_gain: Gain::default(),
            stones: Filter::default(),
            stones_gain: Gain::default(),
            horn: [0.0; 2],
            horn_gain: Gain::default(),
            dull: Default::default(),
        }
    }

    pub fn is_silent(&self, h: &Heard) -> bool {
        h.revs == 0.0 && self.now[0].0 < 0.5 && self.electric.enabled.0 == 0. && h.motor_kind < Heard::ARC
    }

    pub fn play(&mut self, h: &Heard, hiss: &Hiss, rate: Rate) -> Stereo {
        // Infer signed load when a caller populates only `revs`/`work` without `motor_load`.
        let inferred_load = if h.motor_load.abs() > 1.0e-4 {
            h.motor_load
        } else if h.work > 0.01 {
            h.work
        } else if h.rolling > 1.5 && h.revs > 15.0 {
            -((h.revs - 11.5) / 66.5).clamp(0.0, 1.0)
        } else {
            0.08
        };
        if self.now[0].0 == 0. && h.motor_kind >= Heard::ARC { self.electric.enabled.0 = 1.; }
        let (electric,blend) = self.electric.render(h,rate);
        let hybrid = (Heard::JADE..=Heard::JADE+1.).contains(&h.motor_kind);
        // The physics clutch arrives once per picture. Filter that staircase,
        // then interpolate the gain within each block so the first firing
        // pulses join the electric motor without discontinuities.
        let clutch = self.clutch.to(if hybrid { h.motor_kind-Heard::JADE } else { 0. },0.022,rate);
        let shaft = if hybrid { 14.+h.revs*0.56+h.work*24. } else { h.revs };
        let drive = DriveState::from_heard(shaft, h.work, inferred_load, h.motor_gear, h.rolling, h.shut);
        let speed = if drive.rpm > 0.0 || blend > 0. { drive.speed_mps } else { 0.0 };
        let want = [(drive.rpm / 60.0, 0.03), (drive.throttle, 0.06), (h.diesel, 0.2), (drive.cabin, 0.12), (h.skid, 0.05), (h.loose, 0.15), (speed, 0.08)];
        let mut now = [0.0; 7];
        for ((now, follow), (to, seconds)) in now.iter_mut().zip(&mut self.now).zip(want) {
            *now = follow.to(to, seconds, rate);
        }
        let [revs, work, diesel, shut, skid, loose, going] = now;
        let fast = (revs / 60.0).min(1.5);
        // Physical V8 engine for non-diesel road vehicles; keep legacy clatter for the diesel tug until modelled.
        let mut v8_l = [0.0f32; CHUNK];
        let mut v8_r = [0.0f32; CHUNK];
        let v8_mix = (1.0 - diesel).clamp(0.0, 1.0) * (1.-blend+blend*clutch);
        let coupling = self.coupling.to(v8_mix);
        if !coupling.is_silent() {
            self.v8.render(drive, &mut v8_l, &mut v8_r);
        }
        let diesel_engine: Chunk = if diesel > 1.0e-4 {
            for (f, (hz, q)) in self.pipe.iter_mut().zip([(62.0 + 26.0 * fast, 1.3), (150.0 + 60.0 * fast, 1.6), (420.0 + 120.0 * work, 1.1)]) {
                f.tune(hz, q, rate);
            }
            self.iron[0].tune(1_150.0, 1.4, rate);
            self.iron[1].tune(2_700.0, 1.0, rate);
            let step = 4.0 * revs * rate.sample;
            let (push_dies, rattle_dies) = (libm::expf(-rate.sample / 0.0075), libm::expf(-rate.sample / 0.0022));
            let whole = self.engine.to(0.42 * soft(revs / 6.0) * (0.70 + 0.30 * work + 0.55 * fast));
            let clatter = 0.05 + 0.32 * diesel;
            std::array::from_fn(|i| {
                self.turn += step;
                if self.turn >= 1.0 {
                    self.turn = self.turn.fract();
                    self.which = (self.which + 1) % 8;
                    let bang = EACH[self.which] * (0.90 + 0.20 * self.luck.chance());
                    self.push += bang * (0.48 + 0.60 * work);
                    self.rattle = bang * clatter * (1.0 - 0.35 * fast.min(1.0));
                }
                self.push *= push_dies;
                self.rattle *= rattle_dies;
                self.fan = (self.fan + FAN * revs * rate.sample).fract();
                let noise = self.luck.next();
                let air = self.pipe[0].low(self.push - 0.35 * (0.5 + work)) * 0.95 + self.pipe[1].band(self.push) * 0.55 + self.pipe[2].band(self.push * (1.0 + 0.30 * noise)) * (0.22 + 0.35 * work);
                let iron = self.iron[0].band(noise * self.rattle) * 1.5 + self.iron[1].band(noise * self.rattle) * 1.1;
                (air + iron + 0.012 * fast * sine(self.fan)) * whole.at(i) * (1.0 - 0.35 * shut) * diesel
            })
        } else {
            let _ = self.engine.to(0.0);
            [0.0; CHUNK]
        };
        // Tyres on the road: more of it and higher up the faster it goes. Stones are thrown up underneath.
        let quick = (going / 25.0).clamp(0.0, 1.6);
        self.roar.iter_mut().for_each(|f| f.tune(260.0 + 420.0 * quick, 0.8, rate));
        self.stones.tune(1_900.0, 0.9, rate);
        let roar = self.roar_gain.to(0.16 * libm::powf(quick, 1.2) * (1.0 + 0.8 * loose));
        let stones = self.stones_gain.to(0.20 * loose * soft(going / 9.0));
        // Rubber sings on concrete, and only scrapes on what is loose.
        self.squeal[0].tune(760.0 + 120.0 * quick, 14.0, rate);
        self.squeal[1].tune(1_130.0 + 160.0 * quick, 11.0, rate);
        let squeal = self.squeal_gain.to(1.15 * skid * skid * (1.0 - loose));
        let horn = self.horn_gain.to(0.10 * h.horn);
        let near: Chunk = std::array::from_fn(|i| {
            let noise = hiss.white[2][i];
            let song = self.squeal[0].band(noise) + 0.7 * self.squeal[1].band(noise);
            let grit = self.stones.band(noise) * (0.4 + 0.6 * self.luck.chance());
            // Two notes that do not quite agree.
            for (turn, hz) in self.horn.iter_mut().zip([415.0, 523.0]) {
                *turn = (*turn + hz * rate.sample).fract();
            }
            let hoot: f32 = self.horn.iter().map(|t| sine(*t) + 0.5 * sine(2.0 * *t) + 0.33 * sine(3.0 * *t)).sum();
            electric[i] + diesel_engine[i] + song * squeal.at(i) + grit * stones.at(i) + hoot * horn.at(i)
        });
        self.dull.iter_mut().for_each(|f| f.tune(6_500.0 - 5_000.0 * shut, 0.7, rate));
        let v8 = [v8_l, v8_r];
        std::array::from_fn(|side| {
            std::array::from_fn(|i| {
                // V8 cabin muffling is applied inside `EngineSynth`; `dull` muffles road/tyre/horn/diesel.
                v8[side][i] * coupling.at(i) * 0.34 + self.dull[side].low(near[i] + self.roar[side].band(hiss.pink[side][i]) * roar.at(i))
            })
        })
    }
}

// The low motor order survives small TV speakers. Higher pole and reduction
// gear orders move with the axle. On lift the inverter takes on a brighter
// whistling edge as torque changes direction. No samples or heap work here.
#[derive(Default)]
struct Electric {
    rotor: f32,
    mesh: f32,
    load: Follow,
    speed: Follow,
    rough: Follow,
    thrust: Gain,
    coast: Gain,
    return_current: Gain,
    enabled: Follow,
}

impl Electric {
    fn render(&mut self, h: &Heard, rate: Rate) -> (Chunk, f32) {
        let on = (Heard::ARC..=Heard::JADE+1.).contains(&h.motor_kind);
        let blend = self.enabled.to(if on { 1. } else { 0. }, 0.012, rate);
        if !on && blend == 0. { return ([0.; CHUNK], 0.); }
        let trail = self.rough.to(if h.motor_kind == Heard::FLUX { 1. } else { 0. }, 0.035, rate);
        let speed = self.speed.to(h.revs,0.022,rate);
        let load = self.load.to(h.motor_load,0.024,rate);
        let drive = load.max(0.);
        let regen = (-load).max(0.);
        let moving = (speed / 7.).min(1.);
        let body = self.thrust.to(blend*drive*(0.144+0.028*trail));
        let flow = self.coast.to(blend*moving*0.038);
        let lift = self.return_current.to(blend*regen*moving*0.092);
        let hz = 39.+(1.78-0.57*trail)*speed;
        let mesh = 122.+(7.8-2.7*trail)*speed;
        let sound = std::array::from_fn(|i| {
            self.rotor = (self.rotor + hz*rate.sample).fract();
            self.mesh = (self.mesh + mesh*rate.sample).fract();
            let phase = self.rotor;
            let low = sine(phase);
            let ripple = sine(3.*phase);
            let field = sine(2.*phase + (0.017+0.085*trail)*ripple);
            let teeth = sine(self.mesh + (0.028+0.042*trail)*low);
            let armature = 0.63*low + 0.47*field + (0.13+0.22*trail)*ripple;
            let whine = 0.24*teeth + 0.09*sine(2.*self.mesh+0.025*field);
            body.at(i)*(armature + whine + 0.12*sine(5.*phase))
                + flow.at(i)*(0.58*field+whine)
                + lift.at(i)*(0.46*field+0.34*teeth+0.22*sine(4.*phase-0.04*teeth))
        });
        (sound,blend)
    }
}

#[test]
fn electric_drive_and_recovery_have_distinct_bounded_voices() {
    for hz in [44_100.,48_000.] {
        let rate = Rate::new(hz);
        let render = |kind, revs, load| {
            let mut motor = Motor::new(rate);
            let hiss = Hiss { white:[[0.;CHUNK];3], pink:[[0.;CHUNK];3] };
            let h = Heard { motor_kind:kind, revs, motor_load:load, work:load.max(0.), ..Default::default() };
            let mut last = 0_f32;
            let mut energy = 0_f32;
            let mut crossings = 0;
            for n in 0..1200 {
                for x in motor.play(&h,&hiss,rate)[0] {
                    assert!(x.is_finite() && x.abs()<0.5);
                    assert!((x-last).abs()<0.10);
                    if n>=600 {
                        energy += x*x;
                        crossings += usize::from(x>0. && last<=0.);
                    }
                    last = x;
                }
            }
            ((energy/(600*CHUNK) as f32).sqrt(),crossings)
        };
        let mut order = Vec::new();
        for kind in [Heard::ARC,Heard::FLUX] {
            let (parked,_) = render(kind,0.,0.);
            let (power,fast) = render(kind,64.,0.9);
            let (coast,slow) = render(kind,28.,0.);
            let (lift,_) = render(kind,64.,-0.7);
            println!("EV {kind} at {hz} Hz: drive {power:.4}, regen {lift:.4}, roll {coast:.4}, crossings {slow} -> {fast}");
            assert!(parked==0. && power>lift && lift>coast && coast>0.005);
            assert!(fast>slow);
            order.push(fast);
        }
        assert!(order[0]>order[1]);
    }
}
