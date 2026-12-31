//! Pure deterministic rules for a 1–4 player zero-gravity match: player numbers with sides, health and armour, two tools
//! (rapid rivet gun and heavy blasting charge with recoil), swept bolts, pickups, ore loads with mass, decoys, respawns,
//! and an event log for pictures and sound.

use crate::mine::level::Level;
use crate::mine::ship::{Input, Place, Ship};
use crate::mine::table::{rules as rn, ship as sn};
use guns_core::{DT, Quat, Rng, V3};

/// Which tool a pod currently carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Rivet,
    Beam,
    Charge,
}

impl Tool {
    pub fn flip(self) -> Tool {
        match self {
            Tool::Rivet => Tool::Beam,
            Tool::Beam => Tool::Charge,
            Tool::Charge => Tool::Rivet,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Rivet => "RIVET",
            Tool::Beam => "BEAM",
            Tool::Charge => "CHARGE",
        }
    }
}

/// Match style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Deathmatch,
    Coop,
    OreHaul,
}

/// A player seat inside a match.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub id: usize,
    pub side: u8,
    pub ship: Ship,
    pub cell: usize,
    pub tool: Tool,
    pub health: f64,
    pub armour: f64,
    pub charges: u32,
    pub decoys: u32,
    pub score: u32,
    pub carrying_ore: bool,
    pub cool: f64,
    pub safe: f64,
    pub away: f64,
    pub alive: bool,
}

/// One flying projectile.
#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    pub owner: usize,
    pub side: u8,
    pub tool: Tool,
    pub pos: V3,
    pub vel: V3,
    pub life: f64,
    pub homing: Option<usize>,
}

/// One decoy flare pulling homing bolts away.
#[derive(Clone, Copy, Debug)]
pub struct Decoy {
    pub owner: usize,
    pub side: u8,
    pub pos: V3,
    pub vel: V3,
    pub life: f64,
}

/// What kind of pickup sits in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackKind {
    Armour,
    Charges,
    Decoy,
}

#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub kind: PackKind,
    pub pos: V3,
    pub back_in: f64,
}

/// Things that happened during a tick, for audio and rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Fired { by: usize, tool: Tool },
    Hit { by: usize, victim: usize },
    Destroyed { by: usize, victim: usize },
    PickedUp { by: usize, kind: PackKind },
    DecoyOut { by: usize },
    Over { winner_side: u8 },
}

/// Pure deterministic match state.
#[derive(Clone, Debug)]
pub struct Match {
    pub mode: Mode,
    pub fighters: Vec<Fighter>,
    pub bolts: Vec<Bolt>,
    pub decoys: Vec<Decoy>,
    pub pickups: Vec<Pickup>,
    pub time: f64,
    pub over: bool,
    pub winner_side: Option<u8>,
    rng: Rng,
}

impl Match {
    pub fn new(mode: Mode, count: usize, level: &Level, seed: u64) -> Match {
        let count = count.clamp(1, 4);
        let mut fighters = Vec::with_capacity(count);
        for i in 0..count {
            let cell = (i * 2) % level.cells.len();
            let pos = level.cells[cell].centre();
            let side = match mode {
                Mode::Deathmatch => i as u8,
                Mode::Coop => 0,
                Mode::OreHaul => (i % 2) as u8,
            };
            fighters.push(Fighter {
                id: i,
                side,
                ship: Ship::new(pos, Quat::IDENTITY),
                cell,
                tool: Tool::Rivet,
                health: rn::HEALTH,
                armour: rn::ARMOUR * 0.5,
                charges: rn::CHARGES as u32,
                decoys: 2,
                score: 0,
                carrying_ore: false,
                cool: 0.0,
                safe: rn::SAFE,
                away: 0.0,
                alive: true,
            });
        }
        let pickups = vec![
            Pickup { kind: PackKind::Armour, pos: level.cells[0].centre(), back_in: 0.0 },
            Pickup { kind: PackKind::Charges, pos: level.cells[1 % level.cells.len()].centre(), back_in: 0.0 },
            Pickup { kind: PackKind::Decoy, pos: level.cells[2 % level.cells.len()].centre(), back_in: 0.0 },
        ];
        Match {
            mode,
            fighters,
            bolts: Vec::new(),
            decoys: Vec::new(),
            pickups,
            time: 0.0,
            over: false,
            winner_side: None,
            rng: Rng::stream(seed, "mine_match", mode as u64),
        }
    }

    /// Give or take an ore load on a pod, updating its mass so thrust, braking and turning slow accordingly.
    pub fn set_ore(&mut self, id: usize, carrying: bool) {
        if let Some(f) = self.fighters.get_mut(id) {
            f.carrying_ore = carrying;
            f.ship.mass = sn::MASS + if carrying { sn::LOAD } else { 0.0 };
        }
    }

    /// Launch a decoy from `id` if any remain.
    pub fn drop_decoy(&mut self, id: usize) -> bool {
        let Some(f) = self.fighters.get_mut(id) else { return false };
        if !f.alive || f.decoys == 0 {
            return false;
        }
        f.decoys -= 1;
        let fwd = f.ship.att.forward();
        self.decoys.push(Decoy { owner: f.id, side: f.side, pos: f.ship.pos - fwd * 1.2, vel: f.ship.vel - fwd * 4.0, life: 6.0 });
        true
    }

    /// Advance one fixed tick of `1/120 s`.
    pub fn tick(&mut self, level: &Level, inputs: &[Input]) -> Vec<Event> {
        let mut events = Vec::new();
        if self.over {
            return events;
        }
        self.time += DT;
        let mut spawn_bolts = Vec::new();
        for (i, f) in self.fighters.iter_mut().enumerate() {
            f.cool = (f.cool - DT).max(0.0);
            f.safe = (f.safe - DT).max(0.0);
            if !f.alive {
                f.away -= DT;
                if f.away <= 0.0 {
                    let room = (i * 2 + (self.rng.next_u64() as usize)) % level.cells.len();
                    f.cell = room;
                    f.ship = Ship::new(level.cells[room].centre(), Quat::IDENTITY);
                    f.ship.mass = sn::MASS + if f.carrying_ore { sn::LOAD } else { 0.0 };
                    f.health = rn::HEALTH;
                    f.armour = rn::ARMOUR * 0.5;
                    f.safe = rn::SAFE;
                    f.alive = true;
                }
                continue;
            }
            let inp = inputs.get(i).copied().unwrap_or_default();
            if inp.change {
                f.tool = f.tool.flip();
            }
            let was = f.ship.pos;
            f.ship.step(&inp, &Place { top: sn::AHEAD, clear: None, pull: V3::ZERO });
            f.cell = level.collide(&mut f.ship, was, f.cell).0;
            if inp.fire && f.cool <= 0.0 {
                let fwd = f.ship.att.forward();
                match f.tool {
                    Tool::Rivet => {
                        f.cool = 1.0 / rn::RIVETS;
                        spawn_bolts.push(Bolt {
                            owner: f.id,
                            side: f.side,
                            tool: Tool::Rivet,
                            pos: f.ship.pos + fwd * rn::MUZZLE,
                            vel: fwd * rn::RIVET_SPEED,
                            life: rn::RIVET_LIFE,
                            homing: None,
                        });
                        events.push(Event::Fired { by: f.id, tool: Tool::Rivet });
                    }
                    Tool::Charge if f.charges > 0 => {
                        f.charges -= 1;
                        f.cool = rn::CHARGE_EVERY;
                        let kick = rn::CHARGE_KICK * (sn::MASS / f.ship.mass.max(sn::MASS));
                        f.ship.vel -= fwd * kick;
                        spawn_bolts.push(Bolt {
                            owner: f.id,
                            side: f.side,
                            tool: Tool::Charge,
                            pos: f.ship.pos + fwd * rn::MUZZLE,
                            vel: fwd * rn::CHARGE_SPEED,
                            life: rn::CHARGE_LIFE,
                            homing: None,
                        });
                        events.push(Event::Fired { by: f.id, tool: Tool::Charge });
                    }
                    Tool::Beam | Tool::Charge => {}
                }
            }
        }
        self.bolts.extend(spawn_bolts);

        for p in &mut self.pickups {
            if p.back_in > 0.0 {
                p.back_in = (p.back_in - DT).max(0.0);
                continue;
            }
            for f in &mut self.fighters {
                if !f.alive || (f.ship.pos - p.pos).length() > sn::ROUND + 1.2 {
                    continue;
                }
                match p.kind {
                    PackKind::Armour if f.armour < rn::ARMOUR => {
                        f.armour = (f.armour + rn::ARMOUR_PACK).min(rn::ARMOUR);
                        p.back_in = rn::AGAIN;
                        events.push(Event::PickedUp { by: f.id, kind: p.kind });
                        break;
                    }
                    PackKind::Charges if f.charges < rn::CHARGES_MOST as u32 => {
                        f.charges = (f.charges + rn::CHARGE_PACK as u32).min(rn::CHARGES_MOST as u32);
                        p.back_in = rn::AGAIN;
                        events.push(Event::PickedUp { by: f.id, kind: p.kind });
                        break;
                    }
                    PackKind::Decoy if f.decoys < 4 => {
                        f.decoys += 1;
                        p.back_in = rn::AGAIN;
                        events.push(Event::PickedUp { by: f.id, kind: p.kind });
                        break;
                    }
                    _ => {}
                }
            }
        }

        for d in &mut self.decoys {
            d.life -= DT;
            d.pos += d.vel * DT;
            d.vel *= 1.0 - 0.8 * DT;
        }
        self.decoys.retain(|d| d.life > 0.0);

        let bolts = std::mem::take(&mut self.bolts);
        let mut kept = Vec::with_capacity(bolts.len());
        for mut b in bolts {
            b.life -= DT;
            if b.life <= 0.0 {
                continue;
            }
            if let Some(target_id) = b.homing {
                let speed = b.vel.length().max(1.0);
                let aim_pos = self
                    .decoys
                    .iter()
                    .find(|d| d.side != b.side && (d.pos - b.pos).length() < 28.0)
                    .map(|d| d.pos)
                    .or_else(|| self.fighters.get(target_id).filter(|f| f.alive).map(|f| f.ship.pos));
                if let Some(tp) = aim_pos {
                    let want = (tp - b.pos).unit_or(b.vel * (1.0 / speed));
                    let cur = b.vel * (1.0 / speed);
                    b.vel = cur.lerp(want, (2.2 * DT).min(1.0)).unit_or(want) * speed;
                }
            }
            let from = b.pos;
            let to = from + b.vel * DT;
            if let Some(victim_idx) = swept_pod_hit(from, to, b.owner, b.side, &self.fighters) {
                let dmg = match b.tool {
                    Tool::Rivet | Tool::Beam => rn::RIVET_HURT,
                    Tool::Charge => rn::CHARGE_HURT,
                };
                self.hurt(victim_idx, b.owner, dmg, &mut events);
                if b.tool == Tool::Charge {
                    self.splash(to, b.owner, b.side, victim_idx, &mut events);
                }
                continue;
            }
            if level.cell_of(to).is_none() {
                if b.tool == Tool::Charge {
                    self.splash(from, b.owner, b.side, usize::MAX, &mut events);
                }
                continue;
            }
            b.pos = to;
            kept.push(b);
        }
        self.bolts = kept;

        if let Some(winner) = self.fighters.iter().find(|f| f.score >= rn::TARGET).map(|f| f.side) {
            self.over = true;
            self.winner_side = Some(winner);
            events.push(Event::Over { winner_side: winner });
        } else if self.time >= rn::LIMIT {
            let winner = self.fighters.iter().max_by_key(|f| f.score).map_or(0, |f| f.side);
            self.over = true;
            self.winner_side = Some(winner);
            events.push(Event::Over { winner_side: winner });
        }
        events
    }

    fn splash(&mut self, at: V3, owner: usize, side: u8, skip: usize, events: &mut Vec<Event>) {
        let radius = 6.0;
        for i in 0..self.fighters.len() {
            if i == skip || !self.fighters[i].alive || self.fighters[i].side == side {
                continue;
            }
            let d = (self.fighters[i].ship.pos - at).length();
            if d < radius {
                let dmg = rn::CHARGE_HURT * 0.55 * (1.0 - d / radius);
                self.hurt(i, owner, dmg, events);
            }
        }
    }

    fn hurt(&mut self, victim: usize, by: usize, dmg: f64, events: &mut Vec<Event>) {
        let f = &mut self.fighters[victim];
        if !f.alive || f.safe > 0.0 {
            return;
        }
        let absorbed = (dmg * 0.6).min(f.armour);
        f.armour -= absorbed;
        f.health -= dmg - absorbed;
        events.push(Event::Hit { by, victim });
        if f.health <= 0.0 {
            f.health = 0.0;
            f.alive = false;
            f.away = rn::AWAY;
            f.carrying_ore = false;
            f.ship.mass = sn::MASS;
            if by != victim
                && let Some(shooter) = self.fighters.get_mut(by)
            {
                shooter.score += 1;
            }
            events.push(Event::Destroyed { by, victim });
        }
    }
}

fn swept_pod_hit(from: V3, to: V3, owner: usize, side: u8, fighters: &[Fighter]) -> Option<usize> {
    let seg = to - from;
    let len_sq = seg.length_sq().max(1e-12);
    let r = sn::ROUND + rn::NEAR;
    let r_sq = r * r;
    let mut best: Option<(f64, usize)> = None;
    for (i, f) in fighters.iter().enumerate() {
        if !f.alive || f.id == owner || f.side == side {
            continue;
        }
        let t = ((f.ship.pos - from).dot(seg) / len_sq).clamp(0.0, 1.0);
        let closest = from + seg * t;
        if (f.ship.pos - closest).length_sq() <= r_sq && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, i));
        }
    }
    best.map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_is_bit_identical_twice_with_same_seed() {
        let lvl = Level::standard();
        let run = |mode| {
            let mut m = Match::new(mode, if mode == Mode::OreHaul { 4 } else { 2 }, &lvl, 42);
            let mut events = Vec::new();
            for tick in 0..360 {
                let inputs: Vec<Input> = (0..m.fighters.len())
                    .map(|i| Input { thrust: if i % 2 == 0 { 0.8 } else { 0.5 }, yaw: 0.4, fire: tick % 18 == 0, ..Default::default() })
                    .collect();
                events.extend(m.tick(&lvl, &inputs));
            }
            (m.fighters.iter().map(|f| (f.ship.pos, f.ship.vel, f.health, f.score)).collect::<Vec<_>>(), events)
        };
        assert_eq!(run(Mode::Deathmatch), run(Mode::Deathmatch));
        assert_eq!(run(Mode::OreHaul), run(Mode::OreHaul));
    }

    #[test]
    fn blasting_charge_kicks_pod_backwards_and_ore_load_adds_mass() {
        let lvl = Level::standard();
        let mut m = Match::new(Mode::Deathmatch, 2, &lvl, 7);
        m.fighters[0].tool = Tool::Charge;
        let v0 = m.fighters[0].ship.vel;
        let ev = m.tick(&lvl, &[Input { fire: true, ..Default::default() }, Input::default()]);
        assert!(ev.contains(&Event::Fired { by: 0, tool: Tool::Charge }));
        let delta_v = (m.fighters[0].ship.vel - v0).dot(-m.fighters[0].ship.att.forward());
        assert!((delta_v - rn::CHARGE_KICK).abs() < 0.05, "recoil {delta_v}");

        let mut light = Ship::new(V3::ZERO, Quat::IDENTITY);
        let mut heavy = Ship::new(V3::ZERO, Quat::IDENTITY);
        heavy.mass = sn::MASS + sn::LOAD;
        let inp = Input { thrust: 1.0, ..Default::default() };
        for _ in 0..12 {
            light.step(&inp, &Place::OPEN);
            heavy.step(&inp, &Place::OPEN);
        }
        assert!(heavy.vel.z < light.vel.z * 0.65, "heavy {} vs light {}", heavy.vel.z, light.vel.z);
    }

    #[test]
    fn swept_rivets_hit_and_score() {
        let lvl = Level::standard();
        let mut m = Match::new(Mode::Deathmatch, 2, &lvl, 1);
        m.fighters[0].ship = Ship::new(lvl.cells[0].centre() - V3::FORWARD * 3.0, Quat::IDENTITY);
        m.fighters[1].ship = Ship::new(lvl.cells[0].centre() + V3::FORWARD * 3.0, Quat::IDENTITY);
        m.fighters[0].safe = 0.0;
        m.fighters[1].safe = 0.0;
        let mut hits = 0;
        for _ in 0..240 {
            let ev = m.tick(&lvl, &[Input { fire: true, ..Default::default() }, Input::default()]);
            hits += ev.iter().filter(|e| matches!(e, Event::Hit { by: 0, victim: 1 })).count();
        }
        assert!(hits > 3, "expected swept hits, got {hits}");
    }

    #[test]
    fn match_uses_shooter_hands_with_up_is_up_and_stop_on_release() {
        let lvl = Level::standard();
        let mut m = Match::new(Mode::Deathmatch, 2, &lvl, 11);
        let pad_go = guns_core::DeviceInput {
            device: guns_core::Device::Pad as u32,
            pads: 1,
            left: [0.0, 1.0],
            right: [0.0, 1.0],
            triggers: [0.0, 1.0],
            ..Default::default()
        };
        let mut fired = false;
        for _ in 0..24 {
            let (wish, _) = crate::mine::hands::read(&pad_go, m.fighters[0].ship.att, V3::UP, 10.0);
            let ev = m.tick(&lvl, &[wish, Input::default()]);
            fired |= ev.iter().any(|e| matches!(e, Event::Fired { by: 0, .. }));
        }
        assert!(m.fighters[0].ship.att.forward().y > 0.25, "right stick up looks up in zero-g match");
        assert!(m.fighters[0].ship.vel.length() > 5.0, "left stick forward moves pod in zero-g match");
        assert!(fired, "right trigger fires in zero-g match");
        let idle = guns_core::DeviceInput { device: guns_core::Device::Pad as u32, pads: 1, ..Default::default() };
        for _ in 0..120 {
            let (wish, _) = crate::mine::hands::read(&idle, m.fighters[0].ship.att, V3::UP, 10.0);
            m.tick(&lvl, &[wish, Input::default()]);
        }
        assert!(m.fighters[0].ship.vel.length() < 0.2, "pod stops on stick release in zero-g match");
    }
}
