//! What one sees of it. Nothing here changes anything, so a picture more or less makes no difference to the fire.
use super::Fire;
use crate::chance::pick;
use crate::picture::Puff;
use guns_core::{DT, V3, math};

/// A tongue of flame that stands on a burning patch.
#[derive(Clone, Copy, Debug)]
pub struct Flame {
    pub at: V3,
    /// From its foot to its tip, metres: it leans with the wind.
    pub up: V3,
    pub wide: f32,
    /// 0 a first lick, 1 full.
    pub strength: f32,
    /// Its own, 0..1, always the same for the same patch.
    pub seed: f32,
    /// Out of what it burns on: a wall, a roof, or the ground.
    pub face: V3,
    /// It burns on open ground, not on something built.
    pub wild: bool,
}

/// Light from the fire.
#[derive(Clone, Copy, Debug)]
pub struct Glow {
    pub at: V3,
    /// Kilowatts. It flickers.
    pub power: f32,
}

/// What has become of a patch of wall, roof or land.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub at: V3,
    pub face: V3,
    pub half: f32,
    /// 0 as new, 1 black.
    pub char: f32,
    /// 0 dry, 1 streaming.
    pub wet: f32,
    /// 0 none, 1 thick with icicles.
    pub ice: f32,
    /// What a camera for heat sees, 0..1.
    pub hot: f32,
    /// Burnt through: there is a hole.
    pub gone: bool,
}

impl Fire {
    /// The flames, at most `most` of them: where there are more, fewer and bigger ones stand for the rest.
    pub fn flames(&self, most: usize) -> impl Iterator<Item = Flame> + '_ {
        let every = self.burning().div_ceil(most.max(1)).max(1);
        let grown = (every as f64).sqrt();
        let lean = self.air.wind.flat();
        self.cells.iter().enumerate().filter(|(_, c)| c.flame > 0.0).step_by(every).map(move |(i, c)| {
            let seed = pick(self.seed ^ 0xF1A, i as i32, 0);
            let tall = c.fuel.reaches() * (0.25 + 0.75 * c.flame) * (0.75 + 0.5 * seed) * grown.sqrt();
            let bend = lean * (0.045 * tall).min(1.5);
            Flame {
                at: c.at + c.face * if c.fuel.is_wild() { 0.0 } else { 0.25 },
                up: V3::UP * tall + bend.clamp_length(tall * 0.9),
                wide: (c.half * 1.5 * grown * (0.55 + 0.45 * c.flame)) as f32,
                strength: c.flame as f32,
                seed: seed as f32,
                face: c.face,
                wild: c.fuel.is_wild(),
            }
        })
    }

    /// Smoke and steam, at most `most` puffs, for the same call that draws every other puff. `ground` is a height.
    pub fn puffs(&self, most: usize, ground: impl Fn(f64, f64) -> f64, out: &mut Vec<Puff>) {
        let every = self.smoke.len().div_ceil(most.max(1)).max(1);
        let grown = (every as f64).sqrt();
        out.extend(self.smoke.iter().step_by(every).map(|s| {
            let fades = (s.age * 2.5).min(1.0) * (1.0 - s.age / s.lasts);
            Puff {
                at: s.at, radius: (s.radius * grown) as f32, thick: (s.thick * fades) as f32,
                color: [s.shade as f32, s.shade as f32 * 0.98, s.shade as f32 * 0.95],
                above: (s.at.y - ground(s.at.x, s.at.z)) as f32, seed: s.seed as f32, age: s.age as f32, lies: 0.0,
            }
        }));
    }

    /// The strongest lights, strongest first.
    pub fn glows(&self, most: usize) -> Vec<Glow> {
        let t = self.tick as f64 * DT;
        let mut all: Vec<Glow> = self.hearths.iter().filter(|h| h.power > 5.0).enumerate().map(|(i, h)| {
            let of = i as f64 * 1.7;
            let flicker = 0.88 + 0.08 * math::sin(t * 11.0 + of) + 0.06 * math::sin(t * 23.7 + of * 2.0);
            Glow { at: h.at + V3::UP * (0.3 * h.wide), power: (h.power * flicker) as f32 }
        }).collect();
        all.sort_by(|a, b| b.power.total_cmp(&a.power));
        all.truncate(most);
        all
    }

    /// Every patch that no longer looks as it did.
    pub fn patches(&self) -> impl Iterator<Item = Patch> + '_ {
        self.cells.iter().filter(|c| c.left < 0.995 || c.wet > 0.02 || c.ice > 0.02 || c.heat > 0.05).map(|c| Patch {
            at: c.at, face: c.face, half: c.half as f32,
            char: ((1.0 - c.left) * 2.5).min(1.0) as f32,
            wet: (c.wet / c.fuel.holds()).min(1.0) as f32,
            ice: (c.ice / 8.0).min(1.0) as f32,
            hot: (0.45 * c.heat.min(1.0) + 0.25 * c.coals + 0.4 * c.flame).min(1.0) as f32,
            gone: c.left <= 0.12 && !c.fuel.is_wild(),
        })
    }
}
