//! What there is to hear, for the synthesiser in `guns-audio`. It only looks at the flight.
//!
//! Whatever the game wants heard once goes through [`Sound::play`]: see [`Cue`] for what there is.

use crate::bush::Bush;
use crate::helo::HeloFlight;
use crate::settings::Settings;
#[cfg(not(target_arch = "wasm32"))]
use guns_audio::Place;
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

    /// Where the round crossed the aircraft, independent of the firing jet.
    pub fn passing_round(&mut self, near: V3, right: V3) {
        use crate::dogfight::gun::{PAST, SPREAD};
        self.heard.pass_side = near.unit_or(V3::ZERO).dot(right).clamp(-1.0, 1.0) as f32;
        self.heard.pass_gain = (1.0 - ramp(near.length(), SPREAD[1], PAST)) as f32;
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

    /// Sample across the track for valley walls and along it for a crest. A steady slope
    /// cancels out, as does any change in the pitch of the aeroplane.
    pub fn terrain(&mut self, jet: &guns_core::JetFrame, country: Option<&dyn guns_render::guns_life::Country>) {
        let h = &mut self.heard;
        (h.clearance, h.ridge, h.bank_left, h.bank_right) = (0.0, 0.0, 0.0, 0.0);
        if jet.on_ground || h.alive == 0.0 || h.far > 0.0 || !(0.0..400.0).contains(&jet.agl) {
            return;
        }
        h.clearance = jet.agl as f32;
        let Some(land) = country else { return };
        let along = jet.vel.flat().unit_or(V3::FORWARD) * 85.0;
        let across = V3::UP.cross(along);
        let height = |p: V3| land.height(p.x, p.z);
        let centre = height(jet.pos);
        let rise = |p: V3| {
            let trees = land.cover(p.x, p.z).forest;
            (0.7 * ramp(height(p) - centre, 0.0, 45.0) + 0.3 * trees) as f32
        };
        h.bank_left = rise(jet.pos - across);
        h.bank_right = rise(jet.pos + across);
        let shoulders = (height(jet.pos - along) + height(jet.pos + along)) * 0.5;
        h.ridge = (ramp(centre - shoulders, 2.0, 18.0) * ramp(jet.vel.flat().length(), 35.0, 100.0)) as f32;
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

    #[cfg(not(target_arch = "wasm32"))]
    /// On foot in the hangar, where the game goes on or is paused. Nothing else is heard there but the game.
    pub fn listen_hall(&mut self, seconds: f64, playing: bool, settings: &Settings) {
        let mut heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 1.0,
            alive: 1.0,
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        heard.set_place(Place::Hangar);
        heard.wear(Wearing::Nothing);
        self.heard = heard;
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// After every tick of the space pod: a hull knock whenever it touches rock or ship.
    pub fn tick_space(&mut self, space: &crate::mine::space::Space, seat: Option<usize>) {
        let pod = seat.map(|i| &space.pods[i]);
        if let Some(knock) = pod.map_or(space.knock, |p| p.knock)
            && knock.hard > 0.25
            && (space.time - self.down_at).abs() > 0.10
        {
            self.down_at = space.time;
            self.heard.firmness = (knock.hard / 16.0).clamp(0.15, 2.5) as f32;
            self.play(Cue::HullKnock);
        }
        if pod.map_or_else(|| space.pods.iter().any(|p| p.fired_rivet), |p| p.fired_rivet) {
            self.play(Cue::RivetShot);
        }
        if pod.map_or_else(|| space.pods.iter().any(|p| p.fired_charge), |p| p.fired_charge) || (seat.is_none() && space.boom_chime) {
            self.play(Cue::ChargeKick);
        }
        if let Some(local) = pod {
            if space.guard.alert { self.play(Cue::Choose); }
            if seat.is_some_and(|i|space.guard.struck[i]) {
                self.heard.firmness=0.8;
                self.play(Cue::HullKnock);
            }
            if local.seam_broke { self.play(Cue::SeamBreak); }
            if local.latched { self.play(Cue::OreLatch); }
            if local.unloaded { self.play(Cue::BayRelease); }
            if space.pods.iter().any(|p| p.unloaded) { self.play(Cue::FreightReceipt); }
        } else if space.geode_crack_chime {
            self.heard.firmness = 0.65;
            self.play(Cue::HullKnock);
            self.play(Cue::Choose);
        } else if space.pickup_chime {
            self.play(Cue::Choose);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Inside the one-person pod in vacuum: only its own thrusters through the hull, breathing, and hull knocks.
    pub fn listen_space(&mut self, seconds: f64, space: &crate::mine::space::Space, seat: Option<usize>, playing: bool, settings: &Settings) {
        let pod = &space.pods[seat.unwrap_or(0)];
        let jets = pod.ship.jets;
        let main = jets[4].max(jets[5]).clamp(0.0, 1.0) as f32;
        let side = jets[0].max(jets[1]).max(jets[2]).max(jets[3]).clamp(0.0, 1.0) as f32;
        let spin = (pod.ship.spin.length() / 2.2).clamp(0.0, 1.0) as f32;
        let power = (main + 0.55 * side).clamp(0.0, 1.0);
        let hum = if seat.is_none() { space.beam_hum } else { 0.0 };
        let work = (side + 0.65 * spin + 0.45 * hum).clamp(0.0, 1.0);
        // Subtle breathing response under thrust, kept below the fighter-jet anti-G threshold.
        let strain = (0.14 * power + 0.08 * work).clamp(0.0, 0.20);
        let mut heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 0.0,
            alive: 1.0,
            stopped: 1.0,
            power,
            work,
            strain,
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        if seat.is_some() {
            heard.cutter = pod.cutter_load;
            heard.tractor = pod.scoop_load;
        }
        heard.set_place(Place::Space);
        heard.wear(Wearing::Helmet);
        self.heard = heard;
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

    /// A low thump using the existing touchdown impact cue (for derby knocks and umbrella pops).
    pub fn thump(&mut self, firmness: f32) {
        self.heard.firmness = firmness.clamp(0.2, 2.0);
        self.play(Cue::Touchdown);
    }

    /// In or behind something with four wheels.
    pub fn listen_drive(&mut self, seconds: f64, wheels: &crate::wheels::Wheels, playing: bool, settings: &Settings) {
        if let Some(snow)=&wheels.winter {
            self.listen_walk(seconds,playing,settings);
            snow.sound(wheels.panes(), &mut self.heard);
            return
        }
        let sled=|which,car:&guns_flight::car::Car| {
            if which!=crate::wheels::Which::Snowmobile {return 0.}
            (0.2+0.56*(car.speed().abs()/29.).min(1.)+0.24*car.push) as f32
        };
        let [nearby_hit_l,nearby_hit_r]=wheels.slab_sound();
        let own=if wheels.whiteout(0) {0.}else{sled(wheels.which,&wheels.car)};
        let other=wheels.companion().map_or(0.,|c|if wheels.whiteout(1) {0.}else{sled(c.which,&c.car)});
        let (cut,thanks)=wheels.plough_sound();
        let (fire_siren, fire_bell, fire_water, fire_roar) = wheels.fire_sound();
        let loaded=|value:f64| {
            let base=value as f32;
            if cut>0. && wheels.which==crate::wheels::Which::Plough {
                base.max(cut*(wheels.car.speed() as f32/14.).clamp(0.,1.))
            } else { base }
        };
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: 1.0,
            rolling: wheels.car.vel.length() as f32,
            alive: 1.0,
            stopped: 1.0,
            snow_crowd: if (0..wheels.panes()).any(|i| wheels.strip_time(i).is_some()) { 0.75 } else { wheels.derby_crowd_cheer() },
            nearby_hit_l,nearby_hit_r,
            snow_sled: own.max(other),
            whirr: wheels.derby_whirr(),
            uneven: if wheels.derby_whirr() > 0.05 { 0.25 } else { 0.0 },
            revs: if own>0. || wheels.whiteout(0) {0.} else {wheels.motor.revs as f32 * wheels.derby_loudness()},
            work: loaded(wheels.motor.work) * wheels.derby_loudness(),
            diesel: if matches!(wheels.which, crate::wheels::Which::Tug | crate::wheels::Which::Plough | crate::wheels::Which::FireEngine) { 1.0 } else { 0.0 },
            shut: if wheels.inside && !matches!(wheels.which, crate::wheels::Which::Tug | crate::wheels::Which::Buggy | crate::wheels::Which::Flux | crate::wheels::Which::Odyssey | crate::wheels::Which::Kart) { 1.0 } else { 0.0 },
            skid: (wheels.car.wheels.iter().map(|w| w.slips).fold(0.0, f64::max) - 1.6).clamp(0.0, 5.0) as f32 / 5.0,
            loose: wheels.loose.iter().sum::<f64>() as f32 * 0.25,
            horn: if wheels.hoots { 1.0 } else if thanks { 0.46 } else { wheels.hooted.map_or(0.0, |far| (8.0 / far.max(8.0)) as f32 * 0.7) },
            fire_siren,
            fire_bell,
            fire_water,
            fire_roar,
            motor_load: loaded(wheels.motor.load),
            motor_gear: wheels.motor.gear() as f32,
            motor_kind: match wheels.which {
                crate::wheels::Which::Truck => 1.,
                crate::wheels::Which::Arc => Heard::ARC,
                crate::wheels::Which::Odyssey | crate::wheels::Which::Flux => Heard::FLUX,
                crate::wheels::Which::Jade => Heard::JADE+wheels.car.combustion as f32,
                _ => 0.,
            },
            counts: self.heard.counts,
            firmness: self.heard.firmness,
            ..Default::default()
        };
        if wheels.panes()==1 && wheels.whiteout(0) {self.heard.volume=0.;}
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

    /// Sound for aerial firefighting: either the helicopter's rotor and turbine or the scooping aeroplane's
    /// twin turboprops and hull-on-water growl.
    pub fn listen_air_fire(&mut self, seconds: f64, air: &crate::blaze::air::AirFire, ear: Option<V3>, playing: bool, settings: &Settings) {
        let craft = air.panes().first().copied().unwrap_or(crate::blaze::air::CRAFT_HELO);
        if craft == crate::blaze::air::CRAFT_HELO {
            let h = &air.helo.helo;
            let outside = air.helo.view != crate::blaze::air::HeloView::Cockpit;
            self.heard = Heard {
                clock: (seconds % 4_096.0) as f32,
                playing: if playing { 1.0 } else { 0.0 },
                volume: settings.gain(),
                outside: if outside { 1.0 } else { 0.0 },
                ahead: ear.map_or(0.0, |e| (e - h.pos).unit_or(V3::UP).dot(h.att.forward()) as f32),
                q: (0.5 * h.air().density * h.velocity_in_air.length_sq()) as f32,
                alive: if h.broken.is_none() { 1.0 } else { 0.0 },
                craft: 1.0,
                rotor: h.rotor_speed() as f32,
                torque: h.torque() as f32,
                winch: if air.helo.bucket.dumping { 0.6 } else { 0.0 },
                near: self.heard.near,
                counts: self.heard.counts,
                firmness: self.heard.firmness,
                ..Default::default()
            };
            self.heard.wear(if outside { Wearing::Nothing } else { Wearing::Headset });
        } else {
            let s = &air.scooper.scooper;
            // There is no seat in it: it is always heard from outside.
            let outside = true;
            self.heard = Heard {
                clock: (seconds % 4_096.0) as f32,
                playing: if playing { 1.0 } else { 0.0 },
                volume: settings.gain(),
                outside: if outside { 1.0 } else { 0.0 },
                ahead: ear.map_or(0.0, |e| (e - s.pos).unit_or(V3::UP).dot(s.att.forward()) as f32),
                q: (0.5 * s.air().density * s.velocity_in_air.length_sq()) as f32,
                // Hull planing on water + intake scoops create a deep growl on the step.
                rolling: if s.on_step { (s.tas() * (0.6 + 0.6 * s.spray)) as f32 } else { 0.0 },
                alive: if s.broken.is_none() { 1.0 } else { 0.0 },
                craft: 2.0,
                rotor: (s.spin / 127.0).clamp(0.0, 1.3) as f32,
                torque: s.throttle as f32,
                stall: (0.5 * (s.stalled[0] + s.stalled[1])) as f32,
                near: self.heard.near,
                counts: self.heard.counts,
                firmness: self.heard.firmness,
                ..Default::default()
            };
            self.heard.wear(if outside { Wearing::Nothing } else { Wearing::Headset });
        }
    }

    /// The racing Cub's engine, propeller and air rush, using the existing propeller synth.
    pub fn listen_race(&mut self, seconds: f64, frame: &Frame, race: &crate::race::AirRace, ear: Option<V3>, playing: bool, settings: &Settings) {
        let (player, cub) = (&frame.player, &race.first().cub);
        self.heard = Heard {
            clock: (seconds % 4_096.0) as f32,
            playing: if playing { 1.0 } else { 0.0 },
            volume: settings.gain(),
            outside: if ear.is_some() { 1.0 } else { 0.0 },
            ahead: ear.map_or(0.0, |ear| (ear - player.pos).unit_or(V3::UP).dot(player.att.forward()) as f32),
            q: (0.5 * cub.air().density * cub.velocity_in_air.length_sq()) as f32,
            rolling: 0.0,
            alive: if cub.broken.is_none() { 1.0 } else { 0.0 },
            craft: 2.0,
            rotor: (cub.spin / cub.specs().prop_full).clamp(0.0, 1.3) as f32,
            torque: cub.throttle as f32,
            stall: (0.5 * (cub.stalled[0] + cub.stalled[1])) as f32,
            winch: 0.0,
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

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_linked_pilot_hears_their_own_thrusters_and_tool() {
        let mut mine = crate::mine::space::Space::new_link(1);
        mine.pods[1].ship.jets[4] = 1.0;
        mine.pods[1].fired_charge = true;
        let mut ears = [Sound::default(); 2];
        for (seat, sound) in ears.iter_mut().enumerate() {
            sound.tick_space(&mine, Some(seat));
            sound.listen_space(1.0, &mine, Some(seat), true, &Settings::read(b""));
        }
        assert_eq!(ears[0].heard().power, 0.0);
        assert_eq!(ears[1].heard().power, 1.0);
        assert_ne!(ears[0].heard().counts, ears[1].heard().counts);
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn only_the_receipt_crosses_between_hulls() {
        let mut mine = crate::mine::space::Space::new_link(1);
        mine.pods[0].seam_broke = true;
        mine.pods[0].cutter_load = 0.74;
        mine.pods[1].latched = true;
        mine.pods[1].scoop_load = 0.83;
        mine.pods[1].unloaded = true;
        mine.geode_crack_chime = true;
        mine.pickup_chime = true;
        mine.boom_chime = true;
        for seat in 0..2 {
            let mut sound = Sound::default();
            sound.tick_space(&mine,Some(seat));
            sound.listen_space(1.,&mine,Some(seat),true,&Settings::default());
            let h = sound.heard();
            let count = |cue:Cue| h.counts[cue as usize];
            assert_eq!((h.cutter,h.tractor),if seat==0 { (0.74,0.) } else { (0.,0.83) });
            assert_eq!(count(Cue::SeamBreak),f32::from(seat==0));
            assert_eq!(count(Cue::OreLatch),f32::from(seat==1));
            assert_eq!(count(Cue::BayRelease),f32::from(seat==1));
            assert_eq!(count(Cue::FreightReceipt),1.);
            assert_eq!(count(Cue::HullKnock)+count(Cue::Choose)+count(Cue::ChargeKick),0.);
        }
    }
    use crate::helo::{Ask, Job, Sortie};
    use crate::helo_guest::Guest;
    use crate::land::Plain;
    use guns_core::JetFrame;
    use guns_flight::helo;

    #[test]
    fn electric_audio_follows_the_driven_axles_and_regeneration() {
        use crate::wheels::{Which,Wheels};
        use guns_flight::car::{Footing,Pedals};
        let settings = Settings::read(b"");
        let mut sound = Sound::default();
        for (which,kind) in [(Which::Arc,Heard::ARC),(Which::Flux,Heard::FLUX),(Which::Jade,Heard::JADE)] {
            let mut w = Wheels::new(which,&Plain);
            for (power,expected) in [(0.3,kind),(1.,if which==Which::Jade {kind+1.} else {kind}),(0.,kind)] {
                for _ in 0..180 {
                    w.car.step(&Pedals { go:power,..Default::default() },&|_,_|Footing::paved(0.,V3::UP));
                    w.follow(1.,guns_core::DT);
                }
                sound.listen_drive(0.,&w,true,&settings);
                let voice=sound.heard();
                assert_eq!(voice.motor_kind,expected);
                assert!(voice.revs>0. && voice.motor_gear==1.);
                if power==0. {
                    assert!(voice.motor_load< -0.2 && w.car.stop_lamps()>0.17 && w.car.pressure==0.);
                } else {
                    assert!(voice.motor_load>0.1 && w.car.stop_lamps()==0.);
                }
            }
        }
    }

    #[test]
    fn only_a_low_pass_hears_the_wood_and_the_crest() {
        use guns_render::guns_life::{Country, Cover};
        struct Valley;
        impl Country for Valley {
            fn height(&self, x: f64, z: f64) -> f64 {
                0.6 * x.max(0.0) - 0.25 * z.abs()
            }
            fn cover(&self, x: f64, _: f64) -> Cover {
                Cover { forest: if x < 0.0 { 1.0 } else { 0.0 }, ..Default::default() }
            }
        }
        let mut sound = Sound::default();
        sound.heard.alive = 1.0;
        let mut jet = JetFrame { pos: V3::UP * 60.0, agl: 60.0, vel: V3::FORWARD * 180.0, on_ground: false, ..Default::default() };
        sound.terrain(&jet, Some(&Valley));
        let h = sound.heard();
        assert_eq!((h.ridge, h.bank_left, h.bank_right), (1.0, 0.3, 0.7));
        jet.vel = -jet.vel;
        jet.pos.z = 120.0;
        sound.terrain(&jet, Some(&Valley));
        let h = sound.heard();
        assert_eq!((h.ridge, h.bank_left, h.bank_right), (0.0, 0.7, 0.3));
        jet.agl = 609.6;
        sound.terrain(&jet, Some(&Valley));
        let h = sound.heard();
        assert_eq!((h.clearance, h.ridge, h.bank_left, h.bank_right), (0.0, 0.0, 0.0, 0.0));
    }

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
