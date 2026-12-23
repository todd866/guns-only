//! What there is to hear, for the synthesiser in `guns-audio`. It only looks at the flight.
//!
//! Whatever the game wants heard once goes through [`Sound::play`]: see [`Cue`] for what there is.

use crate::bush::Bush;
use crate::helo::HeloFlight;
use crate::settings::Settings;
use guns_audio::{Cue, Heard, Wearing};
use guns_core::math::{G0, exp, ramp};
use guns_core::units::to_deg;
use guns_core::{EventKind, Frame, JetKind, V3};
use guns_flight::Jet;
use guns_flight::helo::Helo;
use guns_render::guns_life::{Happening, Shape, What};

#[derive(Clone, Copy, Debug, Default)]
pub struct Sound {
    heard: Heard,
    leg: f32,
    /// When the helicopter last had a wheel on something. All three touch, and bounce, in one landing.
    down_at: f64,
    /// What a page of the story says instead of the flight.
    scene: Option<Heard>,
}

/// From one tick to the next no leg travels this far. If it has, this is a new flight.
const NEW_FLIGHT: f32 = 0.1;

impl Sound {
    pub fn play(&mut self, cue: Cue) {
        self.heard.cue(cue);
    }

    pub fn heard(&self) -> Heard {
        let flight = self.heard;
        let Some(s) = self.scene else { return flight };
        let Heard { clock, playing, volume, counts, firmness, .. } = flight;
        Heard { clock, playing, volume, counts, firmness, alive: 1.0, ..s }
    }

    /// Be somewhere else than in the flight: a place, what is worn, and the rest of what a [`Heard`] says of
    /// it. `None` goes back to the flight. Cues are played as ever.
    pub fn set_scene(&mut self, scene: Option<Heard>) {
        self.scene = scene;
    }

    /// After every tick of the flight.
    pub fn tick(&mut self, frame: &Frame) {
        for event in &frame.events {
            match event.kind {
                EventKind::Touchdown => {
                    self.heard.firmness = event.strength;
                    self.play(Cue::Touchdown);
                }
                EventKind::CrashedGround | EventKind::CrashedWater | EventKind::Collided => self.play(Cue::Crash),
                EventKind::GcasOn | EventKind::AvoidOn => self.play(Cue::FlyUp),
                EventKind::NewBest => self.play(Cue::NewBest),
                _ => {}
            }
        }
        let before = std::mem::replace(&mut self.leg, frame.player.surfaces.gear);
        let moved = (self.leg - before).abs();
        let locked = |leg: f32| leg <= 0.0 || leg >= 1.0;
        if moved > 0.0 && moved < NEW_FLIGHT {
            if locked(before) {
                self.play(Cue::GearUnlocked);
            }
            if locked(self.leg) {
                self.play(Cue::GearLocked);
            }
        }
        self.heard.gear_moving = if locked(self.leg) { 0.0 } else { 1.0 };
    }

    /// Shaken by everybody going at once, 0..1. After [`Sound::listen`].
    pub fn shake(&mut self, much: f32) {
        self.heard.many = self.heard.many.max(much);
    }

    /// The anthem at a flypast: how far through its recording, 0..1, how near the listener stands to her, and how near the
    /// jets are on top of him. After [`Sound::listen`]. The recording is fetched when this is first given.
    pub fn anthem(&mut self, sung: Option<(f64, f32, f32)>) {
        let (song, stand, over) = sung.unwrap_or_default();
        self.heard.song = (song * guns_audio::anthem::LENGTH) as f32;
        (self.heard.stand, self.heard.over) = (stand, over);
        self.heard.crowd = if sung.is_some() { 1.0 } else { 0.0 };
    }

    /// Before every picture, paused or not. `ear` is where the picture is taken from when that is outside.
    pub fn listen(&mut self, seconds: f64, frame: &Frame, jet: &Jet, ear: Option<V3>, playing: bool, settings: &Settings) {
        let player = &frame.player;
        let alpha = to_deg(player.alpha);
        // The jet says whether it shakes; how hard follows from how far the flow has come off.
        let buffet = if jet.buffet { 0.45 } else { 0.0 } + 0.55 * ramp(alpha.abs(), 13.0, 27.0);
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: if ear.is_some() { 1.0 } else { 0.0 },
            ahead: ear.map_or(0.0, |ear| (ear - player.pos).unit_or(V3::UP).dot(player.att.forward()) as f32),
            power: player.power.clamp(0.0, 1.0) as f32,
            burner: player.burner,
            q: (0.5 * jet.air().density * player.tas * player.tas) as f32,
            mach: player.mach as f32,
            alpha: alpha as f32,
            buffet: if player.on_ground { 0.0 } else { buffet as f32 },
            strain: frame.pilot.strain,
            faint: (0.6 * frame.pilot.tunnel).max(1.0 - frame.pilot.awake),
            gear: player.surfaces.gear,
            brake: player.surfaces.brake,
            rolling: if player.on_ground { player.vel.length() as f32 } else { 0.0 },
            alive: if player.alive { player.running } else { 0.0 },
            // A camera close by flies along; one far off hears it late.
            far: ear.map(|ear| (ear - player.pos).length()).filter(|far| *far > 60.0).unwrap_or(0.0) as f32,
            many: crowd(frame),
            // Whatever the helicopter last said is over.
            craft: 0.0,
            winch: 0.0,
            afloat: 0.0,
            ..self.heard
        };
        self.heard.wear(if ear.is_some() { Wearing::Nothing } else { Wearing::Helmet });
    }

    /// On the open ramp of something with four engines, going at a walk.
    pub fn listen_back(&mut self, seconds: f64, frame: &Frame, playing: bool, settings: &Settings) {
        let player = &frame.player;
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 1.0,
            ahead: -0.4,
            power: player.power as f32,
            rolling: player.vel.length() as f32,
            alive: 1.0,
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        self.heard.wear(Wearing::Headset);
    }

    /// In or behind something with four wheels.
    pub fn listen_drive(&mut self, seconds: f64, wheels: &crate::wheels::Wheels, playing: bool, settings: &Settings) {
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 1.0,
            rolling: wheels.car.vel.length() as f32,
            alive: 1.0,
            stopped: 1.0,
            revs: wheels.motor.revs as f32,
            work: wheels.motor.work as f32,
            diesel: if wheels.which == crate::wheels::Which::Tug { 1.0 } else { 0.0 },
            shut: if wheels.inside && wheels.which == crate::wheels::Which::Truck { 1.0 } else { 0.0 },
            skid: (wheels.car.wheels.iter().map(|w| w.slips).fold(0.0, f64::max) - 1.6).clamp(0.0, 5.0) as f32 / 5.0,
            loose: wheels.loose.iter().sum::<f64>() as f32 * 0.25,
            horn: if wheels.hoots { 1.0 } else { wheels.hooted.map_or(0.0, |far| (8.0 / far.max(8.0)) as f32 * 0.7) },
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        self.heard.wear(Wearing::Nothing);
    }

    /// The radio in there: see `Radio::sound`. After [`Sound::listen_drive`].
    pub fn dial(&mut self, dial: f32) {
        self.heard.dial = dial;
    }

    /// A small drone, from just behind it or from its own eye.
    pub fn listen_quad(&mut self, seconds: f64, p: &crate::quad::Practice, playing: bool, settings: &Settings) {
        let quad = &p.own.quad;
        let speeds = quad.speeds();
        let mean = 0.25 * speeds.iter().sum::<f64>();
        let apart = speeds.iter().map(|s| (s - mean).abs()).sum::<f64>();
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 1.0,
            alive: 1.0,
            stopped: 1.0,
            whirr: mean as f32,
            uneven: (1.5 * apart).min(1.0) as f32,
            rush: (quad.vel.length() / 14.0).min(1.0) as f32,
            roof: if p.room.indoors(quad.pos) { 1.0 } else { 0.0 },
            counts: self.heard.counts,
            ..Default::default()
        };
        self.heard.wear(Wearing::Nothing);
    }

    /// Out of doors on one's own feet.
    pub fn listen_walk(&mut self, seconds: f64, playing: bool, settings: &Settings) {
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 1.0,
            alive: 1.0,
            stopped: 1.0,
            counts: self.heard.counts,
            ..Default::default()
        };
        self.heard.set_place(guns_audio::Place::CarPark);
        self.heard.wear(Wearing::Nothing);
    }

    /// After every tick of the small aeroplane's flight.
    pub fn tick_bush(&mut self, frame: &Frame, bush: &Bush) {
        for event in &frame.events {
            match event.kind {
                EventKind::Touchdown if (frame.time - self.down_at).abs() > 0.6 => {
                    self.heard.firmness = bush.cub.touched.map_or(0.2, |t| (t.sink / 2.0) as f32);
                    self.play(Cue::Touchdown);
                }
                EventKind::CrashedGround | EventKind::CrashedWater => self.play(Cue::Crash),
                _ => {}
            }
        }
        if bush.cub.on_ground() {
            self.down_at = frame.time;
        }
    }

    /// The same for its engine, its propeller and the gravel.
    pub fn listen_bush(&mut self, seconds: f64, frame: &Frame, bush: &Bush, ear: Option<V3>, playing: bool, settings: &Settings) {
        let (player, cub) = (&frame.player, &bush.cub);
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: if ear.is_some() { 1.0 } else { 0.0 },
            ahead: ear.map_or(0.0, |ear| (ear - player.pos).unit_or(V3::UP).dot(player.att.forward()) as f32),
            q: (0.5 * cub.air().density * cub.velocity_in_air.length_sq()) as f32,
            rolling: if player.on_ground { player.vel.length() as f32 } else { 0.0 },
            alive: if cub.broken.is_none() { 1.0 } else { 0.0 },
            craft: 2.0,
            rotor: (cub.spin / guns_flight::cub::data::prop::FULL) as f32,
            torque: cub.throttle as f32,
            stall: (0.5 * (cub.stalled[0] + cub.stalled[1])) as f32,
            winch: cub.surfaces.door as f32,
            near: self.heard.near,
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        self.heard.wear(if ear.is_some() { Wearing::Nothing } else { Wearing::Headset });
    }

    /// Two jets in the air side by side, heard from one of them, and at the end one of them on the ground.
    pub fn listen_beside(&mut self, seconds: f64, frame: &Frame, playing: bool, settings: &Settings) {
        let player = &frame.player;
        // Looking closely is done from a seat.
        let inside = player.ejected;
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: if inside { 0.0 } else { 1.0 },
            power: player.power as f32,
            q: (0.55 * player.tas * player.tas) as f32,
            gear: player.surfaces.gear,
            brake: player.surfaces.brake,
            rolling: if player.on_ground { player.tas as f32 } else { 0.0 },
            alive: 1.0,
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        self.heard.wear(if inside { Wearing::Helmet } else { Wearing::Nothing });
    }

    /// What a helicopter put up. From a jet they are gone before anyone could hear them.
    pub fn stirred(&mut self, happenings: &[Happening], from: V3) {
        for h in happenings {
            let far = (h.at - from).length();
            let cue = match h.what {
                What::BirdsScattered(Shape::Crane) => Cue::Cranes,
                What::BirdsScattered(Shape::Goose | Shape::SnowGoose) => Cue::Geese,
                _ => continue,
            };
            if far < 220.0 {
                self.heard.near = (1.0 - far / 220.0) as f32;
                self.play(cue);
            }
        }
    }

    /// After every tick of the helicopter's flight.
    pub fn tick_helo(&mut self, frame: &Frame, helo: &Helo) {
        for event in &frame.events {
            match event.kind {
                // Time runs from nought again in a new flight.
                EventKind::Touchdown if (frame.time - self.down_at).abs() > 1.0 => {
                    self.heard.firmness = helo.touched.map_or(0.2, |t| (t.sink / 2.5) as f32);
                    self.play(Cue::Touchdown);
                }
                EventKind::CrashedGround | EventKind::CrashedWater => self.play(Cue::Crash),
                _ => {}
            }
        }
        if helo.on_ground() {
            self.down_at = frame.time;
        }
    }

    /// The same for the helicopter.
    pub fn listen_helo(&mut self, seconds: f64, frame: &Frame, flight: &HeloFlight, ear: Option<V3>, playing: bool, settings: &Settings) {
        let helo = &flight.helo;
        let player = &frame.player;
        let wind = helo.velocity_in_air;
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: if ear.is_some() { 1.0 } else { 0.0 },
            ahead: ear.map_or(0.0, |ear| (ear - player.pos).unit_or(V3::UP).dot(player.att.forward()) as f32),
            q: (0.5 * helo.air().density * wind.length_sq()) as f32,
            rolling: if player.on_ground { player.vel.length() as f32 } else { 0.0 },
            alive: if player.alive { 1.0 } else { 0.0 },
            far: ear.map(|ear| (ear - player.pos).length()).filter(|far| *far > 60.0).unwrap_or(0.0) as f32,
            craft: 1.0,
            rotor: helo.rotor_speed() as f32,
            lift: (helo.rotor.thrust / (helo.mass() * G0)).clamp(0.0, 3.0) as f32,
            slap: slap(helo) as f32,
            stall: (1.6 * helo.rotor.stall).max(helo.rotor.ring).clamp(0.0, 1.0) as f32,
            torque: helo.torque() as f32,
            free: if helo.on_ground() { 0.0 } else { 1.0 - ramp(helo.torque(), 0.02, 0.10) } as f32,
            winch: flight.winch.running() as f32,
            afloat: ramp(helo.afloat, 0.0, 1.5) as f32,
            near: self.heard.near,
            ship: frame.others.iter().find(|o| o.kind == JetKind::Ship).map_or(0.0, |s| 1.0 - ramp((s.pos - player.pos).length(), 30.0, 260.0)) as f32,
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        self.heard.wear(if ear.is_some() { Wearing::Nothing } else { Wearing::Headset });
    }
}

/// How hard the blades run into the air that the ones before them left, 0..1.
///
/// Each blade leaves a twist of air behind its tip. In level flight the rotor pushes them down out of its own way; on
/// the way down to land it sinks at the pace they do, and the next blade hits them. So it depends on how
/// little air goes through the disc while it still moves along. A hard turn does it too, and so does going
/// fast, when the tips on one side near the speed of sound. The three limits are estimates.
fn slap(helo: &Helo) -> f64 {
    let up = helo.att.up();
    let climb = helo.velocity_in_air.dot(up);
    let across = helo.velocity_in_air.reject(up).length();
    let through = (climb + helo.rotor.inflow) / 4.6;
    let down = 0.20 + 0.80 * ramp(-helo.vel.y, 0.2, 1.6);
    let sinking = exp(-through * through) * ramp(across, 5.0, 14.0) * down;
    let turning = 0.6 * ramp(helo.g, 1.25, 1.8) * ramp(across, 10.0, 25.0);
    let fast = 0.45 * ramp(helo.velocity_in_air.length(), 68.0, 88.0);
    // Straight down into its own wake it is a dull, uneven beating more than a slap.
    let choking = 0.35 * helo.rotor.ring;
    let carrying = ramp(helo.rotor.thrust / (helo.mass() * G0), 0.2, 0.7);
    sinking.max(turning).max(fast).max(choking) * carrying
}

/// How much of a great many jets going together there is, from 0 to 1. A flight of four is nothing out of the
/// ordinary, and is not heard over one's own: it takes a dozen within a kilometre or so, and more with the power up.
fn crowd(frame: &Frame) -> f32 {
    let from = frame.player.pos;
    let near = frame.others.iter().filter(|j| j.alive && !j.on_ground).map(|j| {
        let far = (j.pos - from).length().max(900.0);
        (900.0 / far) * (900.0 / far) * (0.25 * j.power.clamp(0.0, 1.0) + 0.75 * f64::from(j.burner))
    });
    ramp(near.sum(), 3.0, 20.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helo::{Ask, Job, Sortie};
    use crate::helo_guest::Guest;
    use crate::land::Plain;
    use guns_core::JetFrame;
    use guns_flight::helo;

    /// Fly, and keep what was heard at each of sixty pictures a second.
    fn hear(sortie: Sortie, seconds: usize, mut hand: impl FnMut(&HeloFlight, f64) -> Ask) -> Vec<Heard> {
        let (mut flight, mut sound) = (HeloFlight::new(sortie, &Plain), Sound::default());
        let mut out = Vec::new();
        for i in 0..seconds * 120 {
            let ask = hand(&flight, i as f64 / 120.0);
            flight.step(&ask, &Plain);
            let frame = flight.frame(&Plain);
            sound.tick_helo(&frame, &flight.helo);
            if i % 2 == 0 {
                sound.listen_helo(i as f64 / 120.0, &frame, &flight, None, true, &Settings::default());
                out.push(sound.heard());
            }
        }
        out
    }

    fn free(speed: f64) -> Sortie {
        Sortie { speed, height: 90.0, ship: None, job: Job::None, ..Sortie::deck(0.0) }
    }

    /// Along, down, and to a stop, as somebody comes in to land.
    #[test]
    fn it_slaps_on_the_way_down_and_not_in_the_hover() {
        let heard = hear(free(34.0), 40, |_, t| {
            let (cruise, climb) = if t < 7.0 { (Some(34.0), 0.0) } else if t < 19.0 { (Some(32.0), -0.5) } else { (None, 0.0) };
            Ask::Sticks(helo::Ask { climb, cruise, ..Default::default() }, 0.0)
        });
        // For whoever wants to hear it: see the example `hear` in guns-audio.
        if let Some(file) = std::env::var_os("GUNS_HEARD") {
            std::fs::write(file, heard.iter().flat_map(|h| h.to_array()).flat_map(f32::to_le_bytes).collect::<Vec<u8>>()).unwrap();
        }
        let mean = |from: usize, to: usize| heard[from * 60..to * 60].iter().map(|h| h.slap).sum::<f32>() / ((to - from) * 60) as f32;
        let (level, down, hover) = (mean(4, 7), mean(10, 18), mean(34, 40));
        assert!(level < 0.2 && down > 0.7 && hover < 0.05, "level {level:.2}, down {down:.2}, hover {hover:.2}");
    }

    #[test]
    fn a_landing_is_heard_once_and_the_blades_go_flat() {
        let mut guest = Guest::default();
        let heard = hear(Sortie::deck(0.0), 120, |flight, _| guest.ask(flight, &Plain));
        let last = heard.last().unwrap();
        // It may bounce off a deck that moves, but three wheels are not three landings.
        let landings = last.counts[Cue::Touchdown as usize];
        assert!((1.0..=2.0).contains(&landings), "{landings}");
        assert!(last.lift < 0.2 && last.rotor > 0.95 && last.craft == 1.0 && last.firmness > 0.0);
        assert!(heard.iter().all(|h| h.playing == 1.0 && h.burner == 0.0));
    }

    #[test]
    fn the_winch_is_heard_while_it_runs() {
        let mut guest = Guest::default();
        let heard = hear(Sortie::winch(), 100, |flight, _| guest.ask(flight, &Plain));
        let running = heard.iter().filter(|h| h.winch > 0.5).count();
        assert!(running > 300 && heard[0].winch == 0.0, "{running}");
    }

    #[test]
    fn a_flight_of_four_is_not_a_crowd_and_ninety_are() {
        let with = |many: usize, power: f64| {
            let place = |i: usize| V3::RIGHT * (40.0 + 60.0 * i as f64) + V3::UP * (100.0 * (i % 7) as f64);
            let jet = |i| JetFrame { pos: place(i), power, burner: power as f32, alive: true, ..Default::default() };
            crowd(&Frame { others: (0..many).map(jet).collect(), ..Default::default() })
        };
        assert_eq!(with(3, 1.0), 0.0);
        assert!(with(89, 0.2) < with(89, 1.0) && with(89, 1.0) > 0.9);
    }
}
