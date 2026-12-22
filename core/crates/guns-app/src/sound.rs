//! What there is to hear, for the synthesiser in `guns-audio`. It only looks at the flight.
//!
//! Whatever the game wants heard once goes through [`Sound::play`]: see [`Cue`] for what there is.

use crate::settings::Settings;
use guns_audio::{Cue, Heard, Wearing};
use guns_core::math::ramp;
use guns_core::units::to_deg;
use guns_core::{EventKind, Frame, V3};
use guns_flight::Jet;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sound {
    heard: Heard,
    leg: f32,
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
                EventKind::CrashedGround | EventKind::CrashedWater => self.play(Cue::Crash),
                EventKind::GcasOn => self.play(Cue::FlyUp),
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

    /// Shaken by something other than the way it flies, 0..1. After [`Sound::listen`].
    pub fn shake(&mut self, much: f32) {
        self.heard.buffet = self.heard.buffet.max(much);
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
            ..self.heard
        };
        self.heard.wear(if ear.is_some() { Wearing::Nothing } else { Wearing::Helmet });
    }
}
