//! Storm Wings. All encounters live in this flight only. Bolts can touch only enchanted drakes.
use crate::{
    helo::HeloFlight,
    hud::{EDGE, Shown, WHITE, shows_at},
    land::Land,
};
use guns_core::{
    DT, Device, DeviceInput, V3, button, key,
    math::{cos, sin},
    v3,
};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

const GOLD: Ink = [1.0, 0.65, 0.045, 1.0];
const ICE: Ink = [0.08, 0.94, 1.0, 1.0];
const ROSE: Ink = [1.0, 0.10, 0.21, 1.0];

struct Drake {
    at: V3,
    seed: f64,
    charms: u8,
    cast: f64,
}
struct Spell {
    at: V3,
    velocity: V3,
    left: f64,
    friendly: bool,
}
struct Burst {
    at: V3,
    age: f64,
    ink: Ink,
}

pub(crate) struct Storm {
    origin: V3,
    drakes: Vec<Drake>,
    spells: Vec<Spell>,
    bursts: Vec<Burst>,
    wave: u32,
    saved: u32,
    shield: u8,
    rest: f64,
    fire: bool,
    tap: bool,
    cooldown: f64,
    auto: bool,
}

fn nose(f: &HeloFlight) -> V3 {
    f.helo.att.forward().flat().unit_or(V3::FORWARD)
}

impl Storm {
    pub fn new(f: &HeloFlight, _land: &dyn Land) -> Self {
        Self {
            origin: f.helo.pos,
            drakes: vec![],
            spells: vec![],
            bursts: vec![],
            wave: 0,
            saved: 0,
            shield: 3,
            rest: 0.0,
            fire: false,
            tap: false,
            cooldown: 0.0,
            auto: false,
        }
    }
    fn arrive(&mut self, f: &HeloFlight, land: &dyn Land) {
        let heading = nose(f).heading();
        for i in 0..(self.wave + 2).min(6) {
            let side = [0.0, -0.39, 0.44, -0.75, 0.79, 0.22][i as usize];
            let mut at =
                f.helo.pos + V3::from_heading(heading + side, 0.0) * (115.0 + f64::from(i) * 28.0);
            at.y = (at.y + [12.0, 27.0, 5.0][i as usize % 3]).max(land.height(at.x, at.z) + 30.0);
            self.drakes.push(Drake {
                at,
                seed: f64::from(i) * 2.4,
                charms: 2,
                cast: 4.0 + f64::from(i) * 1.7,
            });
        }
    }
    pub fn read(&mut self, input: &DeviceInput) {
        self.auto = matches!(
            Device::from_u32(input.device),
            Device::Touch | Device::Remote
        );
        self.fire = input.keys & key::SPACE != 0 || input.buttons & button::A != 0;
        self.tap |= input.keys_pressed & key::SPACE != 0 || input.pressed & button::A != 0;
    }
    // The wand follows the nose in azimuth. It takes care of elevation while the pilot flies.
    fn focus(&self, f: &HeloFlight) -> Option<usize> {
        let forward = nose(f);
        self.drakes
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let delta = b.at - f.helo.pos;
                let facing = delta.flat().unit_or(forward).dot(forward);
                (facing > 0.96 && delta.length() < 360.0 && delta.y.abs() < 125.0)
                    .then_some((i, facing))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    pub fn step(&mut self, f: &HeloFlight, land: &dyn Land) {
        let here = f.helo.pos;
        if (here - self.origin).flat().length() < 225.0 {
            self.wave = 0;
            self.rest = 0.0;
            self.shield = 3;
            self.drakes.clear();
            self.bursts.clear();
            self.spells.clear();
            self.tap = false;
            return;
        }
        if self.drakes.is_empty() && self.rest <= 0.0 && self.wave == 0 {
            self.wave = 1;
            self.arrive(f, land);
        }
        let time = f.time();
        self.bursts.retain_mut(|b| {
            b.age += DT;
            b.age < 0.75
        });
        if self.rest > 0.0 {
            self.rest -= DT;
            if self.rest <= 0.0 {
                if self.shield == 0 {
                    self.shield = 3;
                } else {
                    self.wave += 1;
                    self.shield = (self.shield + 1).min(3);
                }
                self.arrive(f, land);
            }
            return;
        }
        self.cooldown -= DT;
        let focus = self.focus(f);
        if (self.fire || self.tap || self.auto && focus.is_some()) && self.cooldown <= 0.0 {
            let at = here + nose(f) * 4.0 - V3::UP;
            let dir = focus.map_or(nose(f), |i| (self.drakes[i].at - at).unit_or(nose(f)));
            self.spells.push(Spell {
                at,
                velocity: dir * 205.0,
                left: 1.8,
                friendly: true,
            });
            self.cooldown = 0.24;
            self.tap = false;
        }
        for bat in &mut self.drakes {
            let delta = here - bat.at;
            let to = delta.flat().unit_or(nose(f));
            let along = ((delta.flat().length() - 83.0) * 0.4).clamp(-14.0, 24.0);
            let sway = sin(time * 0.87 + bat.seed) * 9.0;
            bat.at += (to * along + v3(to.z, 0.0, -to.x) * sway) * DT;
            let height = (here.y + 14.0 + 10.0 * sin(time * 1.4 + bat.seed))
                .max(land.height(bat.at.x, bat.at.z) + 20.0);
            bat.at.y += (height - bat.at.y).clamp(-9.0, 9.0) * DT;
            bat.cast -= DT;
            if bat.cast <= 0.0 && delta.length() < 240.0 {
                self.spells.push(Spell {
                    at: bat.at,
                    velocity: delta.unit_or(V3::FORWARD) * 26.0,
                    left: 10.0,
                    friendly: false,
                });
                bat.cast = 8.0 + bat.seed * 0.35;
            }
        }
        self.spells.retain_mut(|p| {
            p.at += p.velocity * DT;
            p.left -= DT;
            if p.left <= 0.0 || p.at.y < land.height(p.at.x, p.at.z) {
                return false;
            }
            if p.friendly {
                if let Some(b) = self
                    .drakes
                    .iter_mut()
                    .find(|b| b.charms > 0 && (b.at - p.at).length() < 11.0)
                {
                    b.charms -= 1;
                    if b.charms == 0 {
                        self.saved += 1;
                    }
                    self.bursts.push(Burst {
                        at: b.at,
                        age: 0.0,
                        ink: if b.charms == 0 { GOLD } else { ICE },
                    });
                    return false;
                }
            } else if (p.at - here).length() < 7.0 {
                self.shield = self.shield.saturating_sub(1);
                self.bursts.push(Burst {
                    at: p.at,
                    age: 0.0,
                    ink: ROSE,
                });
                return false;
            }
            true
        });
        self.drakes.retain(|b| b.charms > 0);
        if self.drakes.is_empty() || self.shield == 0 {
            self.rest = 2.5;
            self.spells.clear();
            self.drakes.clear();
        }
    }
    pub fn bodies(&self, f: &HeloFlight) -> Vec<guns_render::guns_life::Body> {
        self.drakes.iter().map(|b| guns_render::guns_life::Body {
            shape: guns_render::guns_life::Shape::Drake, at: b.at,
            turn: guns_core::Quat::from_heading_pitch_bank((f.helo.pos - b.at).heading(), 0.0, 0.14 * sin(f.time() + b.seed)),
            scale: 9.0,
            tint: if b.charms == 1 { [0.22, 0.11, 0.052] } else { [0.052, 0.075, 0.083] },
            pose: [(f.time() * 3.1 + b.seed) as f32, 0.59, 0.08, 0.0], vel: V3::ZERO,
        }).collect()
    }

    pub fn draw(&self, o: &mut Overlay, s: &Shown) {
        let Some(helo) = s.helo else { return };
        let f = &helo.flight;
        let wide = o.width;
        let project = |at| shows_at(s, wide, at);
        let visible = |p: &[f32; 2]| (0.0..wide).contains(&p[0]) && (0.0..HEIGHT).contains(&p[1]);
        let focus = self.focus(f);
        let mut seen = false;
        let room = s
            .glass
            .map_or([36.0, 40.0, wide - 36.0, HEIGHT - 40.0], |g| g.clear(wide));
        let scale = ((room[2] - room[0]) / 820.0).clamp(0.46, 1.0);
        let mid = (room[0] + room[2]) * 0.5;
        for (i, b) in self.drakes.iter().enumerate().rev() {
            let Some(at) = project(b.at).filter(visible) else {
                continue;
            };
            let Some(edge) = project(b.at + s.camera.att.right() * 10.0) else {
                continue;
            };
            let size = (edge[0] - at[0]).clamp(12.0, 145.0);
            seen = true;
            if Some(i) == focus {
                for side in [-1.0, 1.0] {
                    let x = at[0] + side * (size + 14.0);
                    for sign in [-1.0, 1.0] {
                        o.line([x, at[1]], [x + side * 10.0, at[1] + sign * 13.0], 4.0, ICE);
                    }
                }
            }
        }
        for p in &self.spells {
            let Some(at) = project(p.at).filter(visible) else {
                continue;
            };
            let tone = if p.friendly { ICE } else { ROSE };
            let radius = if p.friendly {
                6.0
            } else {
                (850.0 / (p.at - s.camera.eye).length() as f32).clamp(9.0, 55.0)
            };
            if let Some(back) = project(p.at - p.velocity * 0.055).filter(visible) {
                o.line(back, at, radius, tone);
            }
            glow(o, at, radius, tone);
        }
        for burst in &self.bursts {
            let Some(at) = project(burst.at).filter(visible) else {
                continue;
            };
            let age = (burst.age / 0.75) as f32;
            for n in 0..16 {
                let angle = n as f64 * 2.4;
                let reach = age * (60.0 + (n % 4) as f32 * 20.0);
                let point = [
                    at[0] + cos(angle) as f32 * reach,
                    at[1] + sin(angle) as f32 * reach + age * age * 32.0,
                ];
                glow(o, point, 5.0 * (1.0 - age), burst.ink);
            }
        }
        let from = o.mark();
        let top = room[1] + 35.0 * scale;
        if self.wave == 0 {
            let left = (225.0 - (f.helo.pos - self.origin).flat().length()).max(0.0);
            o.text(&format!("OUTBOUND   {left:.0} M"), [mid, top], Align::Middle, 24.0 * scale, WHITE);
            o.shade_since(from, EDGE);
            return;
        }
        let status = format!("WAVE {}    FREED {}", self.wave, self.saved);
        o.text(&status, [mid, top], Align::Middle, 25.0 * scale, WHITE);
        for i in 0..3 {
            let p = [mid + (i as f32 - 1.0) * 31.0 * scale, top + 26.0 * scale];
            o.ring(p, 9.0 * scale, 3.0 * scale, ICE);
            if i < self.shield {
                o.line(p, p, 12.0 * scale, ICE);
            }
        }
        let words = if self.rest > 0.0 {
            if self.shield == 0 {
                "SHIELD RECHARGING"
            } else {
                "THE SPELL IS BROKEN"
            }
        } else if !seen {
            let side = s.camera.att.unrotate(self.drakes[0].at - s.camera.eye);
            if side.x < 0.0 {
                "TURN LEFT"
            } else {
                "TURN RIGHT"
            }
        } else if focus.is_none() {
            "FACE A DRAKE"
        } else if self.auto {
            "LIGHT BOLTS"
        } else if s.device == Device::Pad {
            "HOLD A FOR LIGHT BOLTS"
        } else {
            "HOLD SPACE FOR LIGHT BOLTS"
        };
        let size = (25.0 * scale).min((room[2] - room[0]) / Overlay::text_width(words, 1.0));
        o.text(
            words,
            [mid, top + 78.0 * scale],
            Align::Middle,
            size,
            if self.rest > 0.0 { GOLD } else { WHITE },
        );
        o.shade_since(from, EDGE);
    }
}

fn glow(o: &mut Overlay, p: [f32; 2], r: f32, tone: Ink) {
    let mut halo = tone;
    halo[3] = 0.19;
    o.line(p, p, 4.0 * r, halo);
    o.line(p, p, 2.0 * r, tone);
    o.line(p, p, r, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Go, Plain, helo::Ask};

    #[test]
    fn spells_break_and_a_new_wave_arrives() {
        let mut flight = HeloFlight::settled(Go::Storm.sortie().unwrap(), &Plain);
        let mut game = Storm::new(&flight, &Plain);
        assert!(game.bodies(&flight).is_empty());
        flight.helo.pos.x += 250.0;
        game.step(&flight, &Plain);
        assert_eq!(game.bodies(&flight).len(), 3);
        assert_eq!(game.focus(&flight), Some(0));
        game.read(&DeviceInput { device: Device::Keyboard as u32, keys: key::SPACE, ..Default::default() });
        for _ in 0..180 {
            flight.step(&Ask::default(), &Plain);
            game.step(&flight, &Plain);
        }
        assert_eq!(game.saved, 1);
        assert_eq!(game.drakes.len(), 2);
        game.drakes.clear();
        for _ in 0..305 { game.step(&flight, &Plain); }
        assert_eq!((game.wave,game.drakes.len()),(2,4));
        assert_eq!(game.shield,3);
    }

    #[test]
    fn a_spell_hits_only_the_magic_shield() {
        let mut flight = HeloFlight::settled(Go::Storm.sortie().unwrap(), &Plain);
        let mut game = Storm::new(&flight, &Plain);
        assert!(game.bodies(&flight).is_empty());
        flight.helo.pos.x += 250.0;
        game.step(&flight, &Plain);
        assert_eq!(game.bodies(&flight).len(), 3);
        for _ in 0..3 {
            game.spells.push(Spell { at: flight.helo.pos, velocity: V3::ZERO, left:1.0, friendly:false });
            game.step(&flight, &Plain);
        }
        assert_eq!(game.shield,0);
        assert!(flight.crashed.is_none());
        for _ in 0..305 { game.step(&flight, &Plain); }
        assert_eq!((game.wave,game.shield),(1,3));
    }
}
