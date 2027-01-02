//! Zero-gravity asteroid mine raid: 1–4 pods in open space and through a bending shaft with three deep caverns,
//! industrial mining haulers, three hostile drone classes, twin/quad plasma tools, recoil blasting charges, sticky
//! glow flares, blue/gold access keys, stranded miner pods, energy recharge bays, a guarded fusion reactor core, and
//! a 45-second self-destruct escape!
//!
//! Every step is 1/120 s using deterministic math from `guns_core::math` so the same hands produce the same flight.

mod drill;
mod cell;
mod guard;
pub(crate) mod record;
use crate::couch::{LocalPad, PLACES};
use crate::mine::contract::{Contract, HOLD};
use super::site::{District, LotId, Port, Shift, Site};
use crate::mine::hands as pod_hands;
use crate::mine::pilot::MiningDrone;
use crate::mine::rock::{Knock, Rock, Rooms};
use crate::mine::rules::Tool;
use crate::mine::ship::{Input, Ship};
use crate::mine::space_path::Pilot;
#[cfg(test)]
use crate::mine::table::hands as hand;
use crate::mine::table::rules as rn;
#[cfg(test)]
use crate::mine::table::ship as ship_n;
use crate::mine::table::space as n;
use guns_core::math::{cos, sin};
#[cfg(test)]
use guns_core::{button, key};
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, v3};
use std::sync::Arc;

pub const POD_COLORS: [[f32; 3]; 4] = [
    [0.22, 0.85, 1.0], // P1 Cyan
    [1.0, 0.68, 0.18], // P2 Amber
    [0.24, 0.90, 0.48], // P3 Emerald
    [1.0, 0.34, 0.48], // P4 Coral
];

const FLARE_LIFE: f64 = 30.0;
const ESCAPE_SECONDS: f64 = 45.0;
const RESPAWN_SECONDS: f64 = 3.0;
const REACTOR_MAX_HP: f64 = 260.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyClass {
    Scout = 1,
    Heavy = 2,
    Sentry = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Shield = 0,
    Energy = 1,
    Charge = 2,
    BlueKey = 3,
    GoldKey = 4,
    MinerPod = 5,
    QuadUpgrade = 6,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpaceKind {
    #[default]
    Explore,
    CoopRaid,
    Deathmatch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arena {
    #[default]
    CavernRig = 0,
    ReactorCavern = 1,
    TunnelJunction = 2,
}

impl Arena {
    pub fn from_u8(v: u8) -> Arena {
        match v {
            1 => Arena::ReactorCavern,
            2 => Arena::TunnelJunction,
            _ => Arena::CavernRig,
        }
    }
    pub fn next(self) -> Arena {
        match self {
            Arena::CavernRig => Arena::ReactorCavern,
            Arena::ReactorCavern => Arena::TunnelJunction,
            Arena::TunnelJunction => Arena::CavernRig,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Arena::CavernRig => "CAVERN RIG",
            Arena::ReactorCavern => "REACTOR CORE",
            Arena::TunnelJunction => "TUNNEL JUNCTION",
        }
    }
    fn center(self, rock: &Rock) -> V3 {
        match self {
            Arena::CavernRig => rock.caverns[0].0,
            Arena::ReactorCavern => rock.caverns[2].0,
            Arena::TunnelJunction => rock.caverns[1].0,
        }
    }
    fn open_near(rock: &Rock, candidate: V3, center: V3) -> V3 {
        if rock.field(candidate, 0.0) > 2.5 {
            return candidate;
        }
        for frac in [0.75, 0.5, 0.25, 0.0] {
            let p = center.lerp(candidate, frac);
            if rock.field(p, 0.0) > 2.5 {
                return p;
            }
        }
        center
    }
    /// Six deterministic open-space spawn points facing the arena center.
    pub fn spawn_points(self, rock: &Rock) -> Vec<(V3, Quat)> {
        let c = self.center(rock);
        let offsets = match self {
            Arena::CavernRig => [
                v3(-58.0, 0.0, -38.0),
                v3(58.0, 0.0, 38.0),
                v3(-52.0, 18.0, 44.0),
                v3(52.0, -14.0, -44.0),
                v3(0.0, 34.0, -56.0),
                v3(0.0, -28.0, 56.0),
            ],
            Arena::ReactorCavern => [
                v3(-62.0, 8.0, -40.0),
                v3(62.0, 8.0, 40.0),
                v3(-52.0, 20.0, 48.0),
                v3(52.0, -14.0, -48.0),
                v3(0.0, 38.0, -58.0),
                v3(0.0, -26.0, 62.0),
            ],
            Arena::TunnelJunction => [
                v3(-56.0, 4.0, -34.0),
                v3(56.0, 4.0, 34.0),
                v3(-48.0, 22.0, 44.0),
                v3(48.0, -16.0, -44.0),
                v3(0.0, 28.0, -64.0),
                v3(0.0, -24.0, 64.0),
            ],
        };
        offsets
            .into_iter()
            .map(|off| {
                let p = Self::open_near(rock, c + off, c);
                let dir = (c - p).unit_or(V3::FORWARD);
                let up = if dir.y.abs() > 0.9 { V3::RIGHT } else { V3::UP };
                (p, Quat::look(dir, up))
            })
            .collect()
    }
    /// Timed arena power-up locations (2x Shield, 2x Energy, 1x contested center Quad).
    pub fn powerup_points(self, rock: &Rock) -> Vec<(V3, PickupKind)> {
        let c = self.center(rock);
        let quad_off = match self {
            Arena::CavernRig => v3(0.0, 28.0, 0.0),
            Arena::ReactorCavern => v3(0.0, 32.0, 0.0),
            Arena::TunnelJunction => v3(0.0, 8.0, 0.0),
        };
        vec![
            (Self::open_near(rock, c + v3(-44.0, 6.0, 24.0), c), PickupKind::Shield),
            (Self::open_near(rock, c + v3(44.0, -6.0, -24.0), c), PickupKind::Shield),
            (Self::open_near(rock, c + v3(-26.0, 14.0, -42.0), c), PickupKind::Energy),
            (Self::open_near(rock, c + v3(26.0, -12.0, 42.0), c), PickupKind::Energy),
            (Self::open_near(rock, c + quad_off, c), PickupKind::QuadUpgrade),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OreKind {
    Cobalt = 0,
    Gold = 1,
    Emerald = 2,
    Platinum = 3,
    Iridium = 4,
}

impl OreKind {
    pub fn value(self) -> u32 {
        match self {
            OreKind::Cobalt => 1,
            OreKind::Gold => 2,
            OreKind::Emerald => 3,
            OreKind::Platinum => 4,
            OreKind::Iridium => 6,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            OreKind::Cobalt => "COBALT",
            OreKind::Gold => "GOLD",
            OreKind::Emerald => "EMERALD",
            OreKind::Platinum => "PLATINUM",
            OreKind::Iridium => "IRIDIUM",
        }
    }
}

/// An embedded crystal geode / mineral vein mounted on the rock wall.
#[derive(Clone, Copy, Debug)]
pub struct OreVein {
    pub district: District,
    pub pos: V3,
    pub normal: V3,
    pub kind: OreKind,
    pub hp: f64,
    pub max_hp: f64,
    pub richness: u32,
    pub alive: bool,
}

/// A tumbling physical ore gem loosened by mining or blasting charges.
#[derive(Clone, Copy, Debug)]
pub struct OreChunk {
    pub lot: Option<LotId>,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    pub kind: OreKind,
    pub value: u32,
    pub life: f64,
}

/// A live rendered beam segment (mining laser or magnetic tractor-scoop ribbon).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamFx {
    pub contact: bool,
    pub start: V3,
    pub end: V3,
    pub color: [f32; 3],
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaidStage {
    Raid,
    Escape { timer: f64 },
    Escaped { elapsed: f64, kills: u32, rescued: u32 },
    MatchWon { winner: usize, kills: u32 },
    Lost,
}

/// A live bolt or blasting charge flying through the asteroid.
#[derive(Clone, Copy, Debug)]
pub struct SpaceShot {
    pub pos: V3,
    pub vel: V3,
    pub heavy: bool,
    pub hostile: bool,
    pub life: f64,
    pub owner: usize,
    pub damage: f64,
}

/// A brief muzzle or detonation light flash.
#[derive(Clone, Copy, Debug)]
pub struct SpaceBurst {
    pub pos: V3,
    pub color: [f32; 3],
    pub range: f32,
    pub life: f64,
}

/// An expanding multi-shell fireball explosion.
#[derive(Clone, Copy, Debug)]
pub struct Explosion {
    pub pos: V3,
    pub radius: f32,
    pub age: f32,
    pub dur: f32,
    pub color: [f32; 3],
}

/// A player-launched sticky glow flare illuminating dark junctions.
#[derive(Clone, Copy, Debug)]
pub struct StickyFlare {
    pub pos: V3,
    pub vel: V3,
    pub stuck: bool,
    pub life: f64,
    pub color: [f32; 3],
}

/// A floating collectible pickup, access key, stranded miner escape pod, or weapon upgrade.
#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub pos: V3,
    pub kind: PickupKind,
    pub active: bool,
    pub respawn: f64,
}

/// The central fusion reactor core inside the deepest cavern.
#[derive(Clone, Copy, Debug)]
pub struct Reactor {
    pub pos: V3,
    pub health: f64,
    pub max_health: f64,
    pub alive: bool,
    pub cool: f64,
}

/// A hostile weaving patrol drone, heavy enforcer gunship, or rotating drill sentry.
#[derive(Clone, Debug)]
pub struct PatrolDrone {
    pub class: EnemyClass,
    pub home: V3,
    pub pos: V3,
    pub att: Quat,
    pub health: f64,
    pub max_health: f64,
    pub alive: bool,
    pub respawn: f64,
    pub hit_flash: f64,
    pub cool: f64,
    pub phase: f64,
}

/// What the game outside is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Pause,
    Exit,
}

/// What each kind of controller asks of a pod, as it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub wish: Input,
}

/// One player's (or AI wingman's) pod inside the mine.
#[derive(Clone, Debug)]
pub struct Pod {
    pub ship: Ship,
    pub was: (V3, Quat),
    pub rooms: Rooms,
    pub knock: Option<Knock>,
    pub hands: Hands,
    pub shields: f64,
    pub energy: f64,
    pub tool: Tool,
    pub quad: bool,
    pub charges: u32,
    pub flares: u32,
    pub kills: u32,
    pub deaths: u32,
    pub alive: bool,
    pub respawn: f64,
    pub spawn_safe: f64,
    pub quad_timer: f64,
    pub cool: f64,
    pub hit_flash: f64,
    pub kill_flash: f64,
    pub damage_flash: f64,
    pub damage_dir: [f32; 2],
    pub last_device: Device,
    pub fire_held: bool,
    pub fired_rivet: bool,
    pub fired_charge: bool,
    pub exposure: f32,
    pub human: bool,
    pub color: [f32; 3],
    pub cargo_ore: u32,
    pub beam_on: bool,
    pub cutter_load: f32,
    pub scoop_load: f32,
    pub seam_broke: bool,
    pub latched: bool,
    pub unloaded: bool,
    pub quiet_time: f64,
    beam_cool: f64,
    ai_cool: f64,
}

impl Pod {
    fn new(at: V3, att: Quat, color: [f32; 3], human: bool) -> Pod {
        Pod {
            ship: Ship::new(at, att),
            was: (at, att),
            rooms: Rooms::START,
            knock: None,
            hands: Hands::default(),
            shields: 100.0,
            energy: 100.0,
            tool: Tool::Rivet,
            quad: false,
            charges: rn::CHARGES as u32,
            flares: 6,
            kills: 0,
            deaths: 0,
            alive: true,
            respawn: 0.0,
            spawn_safe: 0.0,
            quad_timer: 0.0,
            cool: 0.0,
            hit_flash: 0.0,
            kill_flash: 0.0,
            damage_flash: 0.0,
            damage_dir: [0.0, 1.0],
            last_device: Device::Pad,
            fire_held: false,
            fired_rivet: false,
            fired_charge: false,
            exposure: 1.0,
            human,
            color,
            cargo_ore: 0,
            beam_on: false,
            cutter_load: 0.,
            scoop_load: 0.,
            seam_broke: false,
            latched: false,
            unloaded: false,
            quiet_time: 0.0,
            beam_cool: 0.0,
            ai_cool: 0.0,
        }
    }
}

pub struct Space {
    pub rock: Arc<Rock>,
    /// Canonical list of 1–4 pods in the mine.
    pub pods: Vec<Pod>,
    /// Whether this session was opened as couch co-op (2–4 split-screen pods).
    pub coop: bool,
    local_pad: [LocalPad; PLACES],
    /// Whoever plays knows how a pod is flown from another day: no line says it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) taught: bool,
    pub(super) devices: [guns_core::Device; PLACES],
    pub kind: SpaceKind,
    pub contract: Option<Contract>,
    pub shift: Option<Shift>,
    pub(super) drill: drill::Drill,
    pub(super) cell: Option<cell::Cell>,
    pub(crate) guard: guard::Guard,
    pub banked_ore: u32,
    pub lease: u32,
    pub shipped_g: u64,
    pub renew: [bool;2],
    pub(super) departure:[record::Departure;2],
    pub wide_beam: bool,
    pub fast_thrusters: bool,
    pub deep_hold: bool,
    pub long_scoop: bool,
    pub arena: Arena,
    pub look_sensitivity: f64,
    pub entered_tunnel: bool,
    pub mined_vein: bool,
    pub delivered_ore: bool,
    pub veins: Vec<OreVein>,
    pub ore_chunks: Vec<OreChunk>,
    pub beams: Vec<BeamFx>,
    #[cfg(not(target_arch = "wasm32"))]
    spall: Vec<guns_render::space::Spall>,
    pub last_delivery_flash: f64,
    pub beam_hum: f32,
    pub geode_crack_chime: bool,
    pub feed_text: String,
    pub feed_timer: f64,
    pub target_kills: u32,
    /// Legacy single-player mirrors kept in sync with `pods[0]` for existing tests/audio/tools.
    pub ship: Ship,
    pub rooms: Rooms,
    pub sun: V3,
    pub moored: (V3, Quat),
    pub time: f64,
    pub was: (V3, Quat),
    pub knock: Option<Knock>,
    pub hands: Hands,
    pub pilot: Option<Pilot>,
    pub furnished: bool,
    pub exposure: f32,
    pub tool: Tool,
    pub charges: u32,
    pub decoys: u32,
    pub cool: f64,
    pub kills: u32,
    pub hit_flash: f64,
    pub fired_rivet: bool,
    pub fired_charge: bool,
    pub fire_held: bool,
    /// Shared team raid state.
    pub stage: RaidStage,
    pub alarm: f32,
    pub has_blue_key: bool,
    pub has_gold_key: bool,
    pub team_quad: bool,
    pub rescued: u32,
    pub total_miners: u32,
    pub pickup_chime: bool,
    pub boom_chime: bool,
    pub miners: Vec<MiningDrone>,
    pub patrols: Vec<PatrolDrone>,
    pub pickups: Vec<Pickup>,
    pub flares: Vec<StickyFlare>,
    pub reactor: Reactor,
    pub shots: Vec<SpaceShot>,
    pub bursts: Vec<SpaceBurst>,
    pub explosions: Vec<Explosion>,
    recharge_zones: Vec<V3>,
    spawn_at: V3,
    spawn_att: Quat,
    rumble_cool: f64,
}

impl Space {
    pub fn new(seed: u64) -> Space {
        Self::build(seed, 1, false, SpaceKind::Explore, Arena::CavernRig, false)
    }

    /// A shared shift with two fixed human seats. Local controller discovery cannot replace either pilot.
    pub fn new_link(seed: u64) -> Space {
        let mut s = Self::gold_pockets(seed, false);
        s.cell = Some(cell::Cell::new(&s));
        s.shift = Some(Shift::new(Site::survey(&s.rock,s.spawn_at,s.moored.0,s.freight_lane().0)));
        s
    }

    /// A fresh two-seat dig. The network lease, industrial plant and saved
    /// freight belong to Mine Link. Both modes use the same rock and holds.
    pub fn gold_run(seed: u64) -> Space {
        Self::gold_pockets(seed, true)
    }

    pub fn is_gold_run(&self) -> bool {
        self.coop && self.contract.is_some()
    }

    fn gold_pockets(seed: u64, local: bool) -> Space {
        // Both contracts use the same ore map and six-piece starting pockets.
        let mut s = Self::build(seed, 2, local, SpaceKind::Explore, Arena::CavernRig, true);
        s.contract = Some(Contract::default());
        // Exploration traffic sets its cargo flag from waypoint numbers.
        // On a shared lease only the shift's shuttle can carry a cassette.
        s.miners.clear();
        s.patrols.clear();
        s.reactor.alive = false;
        s.pickups.clear();
        s.total_miners = 0;
        // The first pair of gold pockets sits on the apron beside the shaft, one per pilot.
        // Both ships begin looking down their own cut, within beam range, outside the unload zone.
        let normal = s.rock.mouth_out;
        let back = s.rock.bores[0].across.reject(normal).unit();
        let side = s.spawn_att.right();
        s.spawn_at = s.rock.mouth + back * 115.0 + normal * 44.0;
        for (seat, p) in s.pods.iter_mut().enumerate() {
            let hand = if seat == 0 { -1.0 } else { 1.0 };
            let start = s.spawn_at + side * (hand * 12.0);
            let origin = s.rock.mouth + side * (hand * 31.0) + back * 42.0 + normal * 100.0;
            let at = origin - normal * (s.rock.reach(origin, -normal, 160.0) + 0.35);
            let att = Quat::look((at - start).unit(), normal);
            s.veins.push(OreVein { district:District::Apron, pos: at, normal, kind: OreKind::Gold, hp: 56.0, max_hp: 56.0, richness: 1, alive: true });
            p.ship = Ship::new(start, att);
            p.was = (start, att);
            p.human = true;
            p.tool = Tool::Beam;
        }
        s.spawn_att = s.pods[0].ship.att;
        s.sync_from_pod0();
        s
    }

    /// The freight lane runs between the two large claims, clear of the
    /// departure lines from the apron. Its centre is shared with the renderer.
    pub fn freight_lane(&self) -> (V3,V3,V3) {
        let up = self.rock.mouth_out;
        let forward = -self.rock.bores[0].across.reject(up).unit();
        (self.rock.mouth+forward*n::FREIGHT_SITE.0+up*n::FREIGHT_SITE.1,up.cross(forward),up)
    }

    fn freight_online(&self) -> bool {
        self.contract.is_some() && self.banked_ore >= n::FREIGHT_AT
    }

    // The magnetic throat is open along its axis. Approximate the banks of
    // freight cassettes by an annular hull, including a pod radius of clearance.
    fn freight_contact(ship: &mut Ship, centre: V3, axis: V3) -> Option<Knock> {
        let q = ship.pos-centre;
        let z = q.dot(axis);
        let radial = q-axis*z;
        let r = radial.length();
        let (inner,outer,half) = n::FREIGHT_HULL;
        if z.abs()>=half || !(inner..outer).contains(&r) { return None; }
        let (out,depth) = if half-z.abs() < (r-inner).min(outer-r) {
            (axis*z.signum(),half-z.abs())
        } else if r<(inner+outer)*0.5 { (-radial/r,r-inner) } else { (radial/r,outer-r) };
        let hard = (-ship.vel.dot(out)).max(0.);
        ship.pos += out*(depth+0.01);
        ship.vel += out*hard;
        ship.struck();
        Some(Knock { hard, at:ship.pos,out })
    }

    pub fn restore_bank(&mut self, total: u32) {
        self.banked_ore = total;
        self.contract = Some(Contract::from_bank(total));
        self.wide_beam = total >= 5;
        if total >= 12 {
            // Returning crews have worked out the starter pockets. Take the next job underground.
            for v in &mut self.veins {
                if (v.pos - self.rock.mouth).length() < 75. { v.alive = false; }
            }
            // On the opening sync only, point returning pilots at their routes.
            if self.time==0. {
                for i in 0..self.pods.len() {
                    let goal = self.objective_for(i).0;
                    let p = &mut self.pods[i];
                    let axis = (goal-p.ship.pos).unit_or(p.ship.att.forward());
                    p.ship.att = Quat::look(axis,self.rock.mouth_out);
                    p.was = (p.ship.pos,p.ship.att);
                }
                self.spawn_att = self.pods[0].ship.att;
                self.sync_from_pod0();
            }
        }
    }

    /// Launch a 2–4 player couch co-op raid. If only 1 controller is seated initially, Pod 2 runs as an AI wingman
    /// until player 2 joins via [`Space::meet`].
    pub fn new_coop(seed: u64, players: usize) -> Space {
        Self::build(seed, players.clamp(2, PLACES), true, SpaceKind::CoopRaid, Arena::CavernRig, false)
    }

    /// Launch a 2–4 player zero-G deathmatch arena in the asteroid caverns (first to 10 kills).
    pub fn new_deathmatch(seed: u64, players: usize) -> Space {
        Self::build(seed, players.clamp(2, PLACES), true, SpaceKind::Deathmatch, Arena::CavernRig, false)
    }

    /// Launch a 2–4 player zero-G deathmatch in a chosen arena.
    pub fn new_deathmatch_in(seed: u64, players: usize, arena: Arena) -> Space {
        Self::build(seed, players.clamp(2, PLACES), true, SpaceKind::Deathmatch, arena, false)
    }

    pub fn set_look_sensitivity(&mut self, scale: f64) {
        // Mine Link replays the same raw inputs on both machines. Local
        // preferences are not part of that stream and must not change its path.
        if self.shift.is_none() {
            self.look_sensitivity = scale.clamp(0.5, 1.6);
        }
    }

    pub fn cycle_arena(&mut self) -> Arena {
        self.arena = self.arena.next();
        self.arena
    }

    /// 3-step first-run solo objective ladder (Explore mode only, never Mine Link).
    pub fn solo_ladder(&self) -> Option<(u8, &'static str)> {
        if self.kind != SpaceKind::Explore || self.contract.is_some() || self.delivered_ore {
            return None;
        }
        if !self.entered_tunnel && !self.mined_vein {
            Some((1, "FLY INTO THE TUNNEL"))
        } else if !self.mined_vein {
            Some((2, "CRACK AN ORE VEIN WITH THE BEAM"))
        } else {
            Some((3, "TAKE THE ORE TO THE RIG"))
        }
    }

    fn build(seed: u64, players: usize, coop: bool, kind: SpaceKind, arena: Arena, link: bool) -> Space {
        let rock = Arc::new(Rock::new(seed));
        let out = rock.mouth_out;
        let back = (rock.bores[0].across - out * rock.bores[0].across.dot(out)).unit();
        let on = -back;
        let at = rock.mouth + out * (n::BEGIN_HIGH + 2.0) + back * n::BEGIN_BACK;
        let look = (on * cos(n::BEGIN_DOWN) - out * sin(n::BEGIN_DOWN)).unit();
        let att = Quat::look(look, out);
        let right = att.right();
        let up = att.up();
        let ahead = att.forward();
        let along = |of: [f64; 3]| (right * of[0] + up * of[1] + ahead * of[2]).unit();
        let moored = at + (on * cos(n::SHIP_DOWN) - out * sin(n::SHIP_DOWN)) * n::SHIP_OFF;
        let moored = (moored, Quat::look(along(n::SHIP_NOSE), along(n::SHIP_OVER)));
        let (flat, high) = (cos(n::SUN_HIGH), sin(n::SUN_HIGH));
        let sun = (on * (flat * cos(n::SUN_ROUND)) + right * (flat * sin(n::SUN_ROUND)) + out * high).unit();

        let count = if kind == SpaceKind::Deathmatch { players.clamp(2, PLACES) } else { players.clamp(1, PLACES) };
        let arena_spawns = if kind == SpaceKind::Deathmatch { arena.spawn_points(&rock) } else { Vec::new() };
        let mut pods = Vec::with_capacity(count);
        for (i, &color) in POD_COLORS.iter().enumerate().take(count) {
            let (p_at, p_att) = if kind == SpaceKind::Deathmatch {
                arena_spawns[i % arena_spawns.len()]
            } else {
                let offset = if count == 1 {
                    V3::ZERO
                } else {
                    let col = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
                    let row = (i / 2) as f64;
                    right * (col * 8.0) - ahead * (row * 10.0) + up * (row * 4.0)
                };
                (at + offset, att)
            };
            let mut pod = Pod::new(p_at, p_att, color, i == 0);
            if kind == SpaceKind::Deathmatch {
                pod.spawn_safe = rn::SAFE;
            }
            pods.push(pod);
        }

        let (miners, mut patrols) = spawn_drones(&rock, out);
        if kind == SpaceKind::Explore {
            // Chill exploration mode: fewer, gentler drones so you can mine and look around relaxed.
            patrols.truncate(6);
        } else if kind == SpaceKind::Deathmatch {
            patrols.clear();
        }
        let veins = spawn_veins(&rock, link);
        let pickups = if kind == SpaceKind::Deathmatch {
            arena.powerup_points(&rock).into_iter().map(|(pos, kind)| Pickup { pos, kind, active: true, respawn: 0.0 }).collect()
        } else {
            spawn_pickups(&rock)
        };
        let total_miners = pickups.iter().filter(|p| p.kind == PickupKind::MinerPod).count() as u32;
        let reactor_pos = rock.caverns[2].0;
        let recharge_zones = vec![rock.caverns[0].0 + v3(-55.0, 0.0, 40.0), rock.caverns[1].0 + v3(40.0, 0.0, -35.0)];
        let ship0 = pods[0].ship;

        Space {
            rock,
            pods,
            coop,
            local_pad: [LocalPad::Ready; PLACES],
            #[cfg(not(target_arch = "wasm32"))]
            taught: false,
            devices: [guns_core::Device::Pad; PLACES],
            kind,
            contract: None,
            shift: None,
            drill: Default::default(),
            cell: None,
            guard: Default::default(),
            banked_ore: 0,
            lease: 1, shipped_g: 0, renew: [false;2], departure:Default::default(),
            wide_beam: false,
            fast_thrusters: false,
            deep_hold: false,
            long_scoop: false,
            arena,
            look_sensitivity: 1.0,
            entered_tunnel: false,
            mined_vein: false,
            delivered_ore: false,
            veins,
            ore_chunks: Vec::new(),
            beams: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            spall: Vec::new(),
            last_delivery_flash: 0.0,
            beam_hum: 0.0,
            geode_crack_chime: false,
            feed_text: String::new(),
            feed_timer: 0.0,
            target_kills: 10,
            ship: ship0,
            rooms: Rooms::START,
            sun,
            moored,
            time: 0.0,
            was: (at, att),
            knock: None,
            hands: Hands::default(),
            pilot: None,
            furnished: false,
            exposure: 1.0,
            tool: Tool::Rivet,
            charges: rn::CHARGES as u32,
            decoys: 6,
            cool: 0.0,
            kills: 0,
            hit_flash: 0.0,
            fired_rivet: false,
            fired_charge: false,
            fire_held: false,
            stage: RaidStage::Raid,
            alarm: 0.0,
            has_blue_key: false,
            has_gold_key: false,
            team_quad: false,
            rescued: 0,
            total_miners,
            pickup_chime: false,
            boom_chime: false,
            miners,
            patrols,
            pickups,
            flares: Vec::new(),
            reactor: Reactor {
                pos: reactor_pos,
                health: REACTOR_MAX_HP,
                max_health: REACTOR_MAX_HP,
                alive: true,
                cool: 2.0,
            },
            shots: Vec::new(),
            bursts: Vec::new(),
            explosions: Vec::new(),
            recharge_zones,
            spawn_at: at,
            spawn_att: att,
            rumble_cool: 0.0,
        }
    }

    pub fn is_coop(&self) -> bool {
        self.coop
    }

    pub fn zone(&self) -> &'static str {
        if let Some(p) = &self.pilot {
            return p.zone();
        }
        let pos = self.pods[0].ship.pos;
        if self.rock.caverns.iter().any(|&(c, r)| (pos - c).length() < r * 1.15) {
            return "cavern";
        }
        if self.rock.field(pos, 0.0) < 35.0 && (pos - self.rock.mouth).dot(self.rock.mouth_out) < 20.0 {
            return "tunnel";
        }
        "open"
    }

    pub fn path_finished(&self) -> bool {
        self.pilot.as_ref().is_some_and(|p| p.finished(self.pods[0].ship.pos, self.pods[0].ship.vel.length()))
    }

    /// Update active controllers seated at the couch (`people[i]` true = human controls pod `i`).
    pub fn meet(&mut self, people: [bool; PLACES]) {
        if self.is_gold_run() { return; }
        if !self.coop {
            if let Some(p) = self.pods.first_mut() {
                p.human = true;
            }
            return;
        }
        let need = people.iter().rposition(|&on| on).map_or(2, |last| (last + 1).max(2)).min(PLACES);
        while self.pods.len() < need {
            let idx = self.pods.len();
            let anchor = self.pods[0].ship.pos;
            let att = self.pods[0].ship.att;
            let off = att.right() * (if idx.is_multiple_of(2) { -9.0 } else { 9.0 }) - att.forward() * 10.0;
            let mut p = Pod::new(self.safe_near(anchor + off, anchor), att, POD_COLORS[idx], people[idx]);
            p.quad = self.team_quad;
            self.pods.push(p);
        }
        for (i, pod) in self.pods.iter_mut().enumerate() {
            pod.human = i == 0 || people[i];
        }
    }

    /// The computer flies pod 0 along its showcase path (for `--space` timing).
    pub fn fly_by_itself(&mut self) {
        self.pilot = Some(Pilot::path(&self.rock, self.moored.0, self.pods[0].ship.pos, self.pods[0].ship.att.forward()));
    }

    /// Restart from the beginning with the same rock seed (or next seed after win/loss).
    pub fn begin(&mut self) {
        let next_seed = match self.stage {
            RaidStage::Escaped { .. } | RaidStage::Lost => self.rock.seed().wrapping_add(1),
            _ => self.rock.seed(),
        };
        let by_itself = self.pilot.is_some();
        let kind = self.kind;
        let arena = self.arena;
        let look_sens = self.look_sensitivity;
        let players = self.pods.len();
        *self = match kind {
            SpaceKind::Explore if self.is_gold_run() => Space::gold_run(next_seed),
            SpaceKind::Explore if self.contract.is_some() => Space::new_link(next_seed),
            SpaceKind::Explore => Space::new(next_seed),
            SpaceKind::CoopRaid => Space::new_coop(next_seed, players),
            SpaceKind::Deathmatch => Space::new_deathmatch_in(next_seed, players, arena),
        };
        self.look_sensitivity = look_sens;
        if by_itself {
            self.fly_by_itself();
        }
    }

    /// Move camera directly for offline rendering tools (`guns space`).
    pub fn place_camera(&mut self, pos: V3, att: Quat, jets: [f64; 6], exposure: f32) {
        self.ship.pos = pos;
        self.ship.att = att;
        self.ship.jets = jets;
        self.was = (pos, att);
        self.exposure = exposure;
        if let Some(p) = self.pods.first_mut() {
            p.ship.pos = pos;
            p.ship.att = att;
            p.ship.jets = jets;
            p.was = (pos, att);
            p.exposure = exposure;
        }
    }

    /// Read single-player input (Pod 0).
    pub fn read(&mut self, input: &DeviceInput) -> Vec<Order> {
        self.read_all(&[Some(*input)])
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn set_pads(&mut self, pads: [LocalPad; PLACES]) {
        if self.coop { self.local_pad = pads; }
    }

    pub fn pad_hint(&self, seat: usize) -> Option<&'static str> {
        if !self.pods.get(seat)?.human { return None; }
        self.local_pad.get(seat)?.hint()
    }

    /// Read up to 4 controllers simultaneously for couch co-op pods.
    pub fn read_all(&mut self, inputs: &[Option<DeviceInput>]) -> Vec<Order> {
        if matches!(self.stage, RaidStage::Escaped { .. } | RaidStage::Lost | RaidStage::MatchWon { .. }) {
            for inp in inputs.iter().flatten() {
                let confirm = inp.pressed & (guns_core::button::A | guns_core::button::CLICK) != 0
                    || inp.keys_pressed & guns_core::key::ENTER != 0;
                let cycle = matches!(self.stage, RaidStage::MatchWon { .. })
                    && (inp.pressed & guns_core::button::Y != 0 || inp.keys_pressed & guns_core::key::TAB != 0);
                let exit = matches!(self.stage, RaidStage::MatchWon { .. })
                    && inp.pressed & guns_core::button::B != 0;
                let pause = inp.pressed & guns_core::button::MENU != 0 || inp.keys_pressed & guns_core::key::ESCAPE != 0;
                if cycle {
                    self.arena = self.arena.next();
                    return Vec::new();
                }
                if exit {
                    return vec![Order::Exit];
                }
                if pause {
                    return vec![Order::Pause];
                }
                if confirm {
                    self.begin();
                    return Vec::new();
                }
            }
        }
        // The cruise controller normally drives a remote pod with the ring
        // at rest. Both seats must release old inputs and make a new command
        // before flight, voting or tools can resume on a restored lease.
        let mut fresh=[None;2];
        let inputs=if self.departure!=[record::Departure::Flying;2] {
            for (seat,slot) in fresh.iter_mut().enumerate() {
                if let Some(i)=inputs.get(seat).copied().flatten() {
                    *slot=Some(self.departure[seat].accept(i));
                }
            }
            &fresh[..]
        } else {inputs};
        if self.shift.is_some() {
            if !self.guard.active() { self.vote(inputs); }
            self.dispatch(inputs);
        }
        let operator=self.shift.as_ref().and_then(|s| s.watch.operator(super::site::Machine::Hauler(0)));
        let mut orders = Vec::new();
        for (i, pod) in self.pods.iter_mut().enumerate() {
            let Some(Some(input)) = inputs.get(i) else { continue };
            if !pod.human {
                continue;
            }
            if input.device != 0 { self.devices[i] = guns_core::Device::from_u32(input.device); }
            let remote=operator==Some(i);
            let controls=if remote { &self.cell.as_ref().unwrap().shuttle } else { &pod.ship };
            let dev = guns_core::Device::from_u32(input.device);
            pod.last_device = dev;
            let (wall_out, wall_gap) = if dev == guns_core::Device::Remote {
                (self.rock.out(controls.pos), self.rock.field(controls.pos, 0.0).max(0.0))
            } else {
                (V3::UP, 100.0)
            };
            let (mut wish, mut act) = pod_hands::read_with_sensitivity(input, controls.att, wall_out, wall_gap, self.look_sensitivity);
            if let Some(cell)=self.cell.as_mut() { cell.route(i,input,remote,&mut wish,&mut act); }
            if self.shift.is_some() {
                self.drill.interlock(i,input,&mut act);
                self.guard.command(i,input,remote,&mut act);
            }
            if act.pause && orders.is_empty() {
                orders.push(Order::Pause);
            }
            if act.switch_tool {
                pod.tool = pod.tool.flip();
            }
            if act.decoy && pod.alive && pod.flares > 0 {
                pod.flares -= 1;
                let fwd = pod.ship.att.forward();
                self.flares.push(StickyFlare {
                    pos: pod.ship.pos + fwd * 3.0,
                    vel: pod.ship.vel * 0.4 + fwd * 38.0,
                    stuck: false,
                    life: FLARE_LIFE,
                    color: [pod.color[0] * 4.0 + 7.0, pod.color[1] * 4.0 + 5.0, pod.color[2] * 3.0 + 2.5],
                });
            }
            pod.fire_held = act.fire;
            pod.hands.wish = wish;
        }
        self.sync_from_pod0();
        orders
    }

    #[cfg(test)]
    fn roll_to_the_wall(&self) -> f64 {
        pod_hands::roll_to_wall(self.pods[0].ship.att, self.rock.out(self.pods[0].ship.pos))
    }

    pub fn rest(&mut self) {
        for pod in &mut self.pods {
            pod.hands.rest();
            pod.fire_held = false;
        }
        self.sync_from_pod0();
    }

    /// Fire Pod 0's active tool once (used by showcase renderer and tests).
    pub fn fire_now(&mut self) {
        self.fire_pod(0);
        self.sync_from_pod0();
    }

    /// Fire pod `idx`'s active tool.
    pub fn fire_pod(&mut self, idx: usize) {
        if idx >= self.pods.len() || !self.pods[idx].alive {
            return;
        }
        // Spawn protection ends immediately when the player fires.
        self.pods[idx].spawn_safe = 0.0;
        let fwd = self.pods[idx].ship.att.forward();
        let right = self.pods[idx].ship.att.right();
        let pos = self.pods[idx].ship.pos;
        let vel = self.pods[idx].ship.vel;
        let tool = self.pods[idx].tool;
        let quad = self.pods[idx].quad || self.team_quad;

        match tool {
            Tool::Rivet => {
                if self.pods[idx].energy < 1.0 && !self.coop {
                    // Allow slow trickle shots even when empty so a player is never stuck.
                } else {
                    self.pods[idx].energy = (self.pods[idx].energy - if quad { 2.2 } else { 1.3 }).max(0.0);
                }
                self.pods[idx].cool = 1.0 / rn::RIVETS;
                self.pods[idx].fired_rivet = true;
                let offsets: &[f64] = if quad { &[-2.4, -0.95, 0.95, 2.4] } else { &[-1.1, 1.1] };
                for &sx in offsets {
                    let muzzle = pos + fwd * 3.8 + right * sx;
                    let aim = (fwd - right * (sx * 0.015)).unit();
                    self.shots.push(SpaceShot {
                        pos: muzzle,
                        vel: vel + aim * (rn::RIVET_SPEED * 1.45),
                        heavy: false,
                        hostile: false,
                        life: rn::RIVET_LIFE,
                        owner: idx,
                        damage: rn::RIVET_HURT,
                    });
                }
                self.bursts.push(SpaceBurst { pos: pos + fwd * 4.5, color: [2.4, 5.8, 7.2], range: 32.0, life: 0.08 });
            }
            Tool::Beam => {
                // Handled continuously in tick() via step_beams().
                self.pods[idx].beam_on = true;
            }
            Tool::Charge if self.pods[idx].charges > 0 => {
                self.pods[idx].charges -= 1;
                self.pods[idx].cool = rn::CHARGE_EVERY;
                self.pods[idx].fired_charge = true;
                self.pods[idx].ship.vel -= fwd * rn::CHARGE_KICK;
                self.shots.push(SpaceShot {
                    pos: pos + fwd * 4.4,
                    vel: vel + fwd * (rn::CHARGE_SPEED * 1.75),
                    heavy: true,
                    hostile: false,
                    life: rn::CHARGE_LIFE,
                    owner: idx,
                    damage: rn::CHARGE_HURT,
                });
                self.bursts.push(SpaceBurst { pos: pos + fwd * 5.2, color: [7.5, 4.4, 1.4], range: 64.0, life: 0.18 });
            }
            Tool::Charge => {}
        }
    }

    /// One deterministic step of 1/120 s.
    fn post_feed(&mut self, msg: impl Into<String>) {
        self.feed_text = msg.into();
        self.feed_timer = 3.2;
    }

    pub fn tick(&mut self) {
        self.pickup_chime = false;
        self.boom_chime = false;
        self.geode_crack_chime = false;
        self.last_delivery_flash = (self.last_delivery_flash - DT).max(0.0);
        self.feed_timer = (self.feed_timer - DT).max(0.0);
        self.beam_hum = (self.beam_hum - (DT * 6.0) as f32).max(0.0);
        self.beams.clear();
        self.time += DT;
        let auto_fly = self.pilot.is_some();

        let freight = self.freight_online().then(|| self.freight_lane());
        // Step each pod (player, AI wingman, or showcase pilot).
        let n_pods = self.pods.len();
        let target_pos = self.nearest_hostile_pos(self.pods[0].ship.pos);
        let (lead, lead_att) = (self.pods[0].ship.pos, self.pods[0].ship.att);
        for i in 0..n_pods {
            let p = &mut self.pods[i];
            p.was = (p.ship.pos, p.ship.att);
            p.fired_rivet = false;
            p.fired_charge = false;
            p.cool = (p.cool - DT).max(0.0);
            p.beam_cool = (p.beam_cool - DT).max(0.0);
            p.beam_on = false;
            p.cutter_load = 0.;
            p.scoop_load = 0.;
            p.seam_broke = false;
            p.latched = false;
            p.unloaded = false;
            p.hit_flash = (p.hit_flash - DT).max(0.0);
            p.kill_flash = (p.kill_flash - DT).max(0.0);
            p.damage_flash = (p.damage_flash - DT).max(0.0);
            p.spawn_safe = (p.spawn_safe - DT).max(0.0);
            if p.quad_timer > 0.0 {
                p.quad_timer = (p.quad_timer - DT).max(0.0);
                if p.quad_timer <= 0.0 && self.kind == SpaceKind::Deathmatch {
                    p.quad = false;
                }
            }
            p.quiet_time += DT;
            p.ai_cool = (p.ai_cool - DT).max(0.0);
            if self.kind == SpaceKind::Explore && p.alive && p.quiet_time > 4.0 && p.shields < 100.0 {
                let regen = if self.deep_hold { 14.0 } else { 8.0 };
                p.shields = (p.shields + regen * DT).min(100.0);
            }

            if !p.alive {
                p.respawn -= DT;
                if p.respawn <= 0.0 {
                    let (ra, ratt) = if self.drill.active() { self.drill.cover[i]=180; self.rail(i) } else { self.respawn_point(i) };
                    let kind = self.kind;
                    let p = &mut self.pods[i];
                    p.ship = Ship::new(ra, ratt);
                    p.was = (ra, ratt);
                    p.shields = 100.0;
                    p.energy = 100.0;
                    p.alive = true;
                    p.damage_flash = 0.0;
                    p.spawn_safe = if kind == SpaceKind::Deathmatch { rn::SAFE } else { 0.0 };
                }
                continue;
            }

            let mut input = if i == 0
                && let Some(pilot) = self.pilot.as_mut()
            {
                pilot.tick();
                pilot.steer(&self.rock, &p.ship)
            } else if !p.human {
                wingman_input(&self.rock, p, lead, lead_att, target_pos, i)
            } else {
                p.hands.wish
            };
            if i == 0 && !self.entered_tunnel && self.kind == SpaceKind::Explore && self.contract.is_none() {
                let depth = (p.ship.pos - self.rock.mouth).dot(self.rock.mouth_out);
                if depth < -10.0 || self.rock.caverns.iter().any(|&(c, r)| (p.ship.pos - c).length() < r) {
                    self.entered_tunnel = true;
                }
            }
            let room = p.rooms.ask(&self.rock, p.ship.pos);
            let mut place = self.rock.place(&p.ship, room);
            if self.fast_thrusters && self.contract.is_none() {
                place.top *= 1.25;
            }
            if self.pods[i].human && self.contract.is_none() && self.pilot.is_none() {
                self.aim_assist(i, &mut input);
            }
            let p = &mut self.pods[i];
            // Match collection speed on approach. A full-speed flyby outruns the tractor
            // and can drive the pod deep into the bore before fragments clear the rim.
            if !self.drill.active() && self.contract.is_some() && input.brake == 0.0 && input.ahead >= 0.0 {
                for chunk in &self.ore_chunks {
                    let delta = chunk.pos - p.ship.pos;
                    let distance = delta.length();
                    if p.cargo_ore + chunk.value <= HOLD && distance < 65.0
                        && delta.dot(p.ship.att.forward()) > 0.5 * distance {
                        let limit = (distance - 15.0).max(8.0);
                        if input.direct {
                            input.ahead = input.ahead.min(limit / place.top);
                        } else {
                            place.top = place.top.min(limit);
                        }
                    }
                }
            }
            if self.departure.get(i).is_none_or(|state|*state==record::Departure::Flying) {
                p.ship.step(&input, &place);
                p.knock = self.rock.bump(&mut p.ship, p.was.0);
            } else {p.knock=None;}
            if let Some((centre,axis,_)) = freight
                && let Some(hit) = Self::freight_contact(&mut p.ship,centre,axis) {
                p.knock = Some(hit);
            }
            if !p.human && p.ai_cool <= 0.0 && !auto_fly && target_pos.is_some_and(|t| (t - p.ship.pos).length() < 160.0) {
                p.fire_held = true;
                p.ai_cool = 0.45;
            } else if !p.human {
                p.fire_held = false;
            }
            if !self.drill.active() && !self.guard.escort.get(i).copied().unwrap_or(false) && !auto_fly && p.fire_held && (p.tool == Tool::Beam || p.cool <= 0.0) {
                self.fire_pod(i);
            }

            // Passive energy trickle + fast refill inside energy recharge bays.
            let near_bay = self.recharge_zones.iter().any(|&z| (self.pods[i].ship.pos - z).length() < 42.0);
            let refill = if near_bay { 28.0 } else { 2.8 };
            self.pods[i].energy = (self.pods[i].energy + refill * DT).min(100.0);
            // Eye adaptation runs in the renderer (shared eye.wgsl meter); `exposure` stays 1.0 trim.
            self.pods[i].exposure = 1.0;
        }

        if self.drill.active() {
            self.exercise();
            self.step_fx();
            self.sync_from_pod0();
            return;
        }
        self.step_beams(auto_fly);
        if self.shift.is_some() { self.guard_tick(); }
        self.step_cell();
        self.step_ore();
        if let Some(shift)=&mut self.shift { shift.advance(&self.rock,self.sun); }
        self.step_drones(auto_fly);
        if self.kind == SpaceKind::CoopRaid {
            self.step_reactor(auto_fly);
        }
        self.step_pickups();
        self.step_flares();
        self.step_shots(auto_fly);
        self.step_fx();
        self.step_stage(auto_fly);
        self.sync_from_pod0();
    }

    fn step_beams(&mut self, peaceful: bool) {
        let beam_r = if self.wide_beam { 6.8 } else { 4.5 };
        for i in 0..self.pods.len() {
            if !self.pods[i].alive || !self.pods[i].beam_on || peaceful {
                continue;
            }
            let pos = self.pods[i].ship.pos;
            let att = self.pods[i].ship.att;
            let fwd = att.forward();
            let start = pos + fwd * 1.4 - att.right() * 2.85 - att.up() * 2.15;
            let mut reach = self.rock.reach(pos, fwd, 95.0);
            // A hard crystal survives the first pulses even as the host rock
            // recedes. Intersect the exposed crystal before the wall behind it.
            if self.contract.is_some() {
                for vein in self.veins.iter().filter(|v| v.alive) {
                    let delta = vein.pos - pos;
                    let along = delta.dot(fwd);
                    if along > 0.0 && along < reach && (delta - fwd * along).length_sq() <= 3.2 * 3.2 {
                        reach = along;
                    }
                }
            }
            let end = pos + fwd * reach;
            let beam_col = if self.wide_beam { [0.22, 0.94, 1.0] } else { [1.0, 0.66, 0.18] };
            self.beams.push(BeamFx { contact: reach < 94., start, end, color: beam_col, width: if self.wide_beam { 0.36 } else { 0.24 } });
            self.pods[i].cutter_load = if reach>=94. { 0.24 } else if self.wide_beam { 1. } else { 0.74 };
            if self.pods[i].human && reach < 94.0 {
                self.beam_hum = 1.0;
            }

            if reach < 94.0 && self.pods[i].beam_cool <= 0.0 {
                self.pods[i].beam_cool = if self.contract.is_some() && self.banked_ore >= 30 { 0.09 } else { 0.14 };
                // Read the intact surface. After carving its normal points into the pit.
                let normal = self.rock.out(end);
                if self.rock.carve(end, beam_r) {
                    self.eject(end, (normal - fwd*0.65).unit_or(-fwd), beam_r);
                }
                self.fracture_veins_near(end, beam_r + 7.5, i);
                self.bursts.push(SpaceBurst { pos: end - fwd * 0.8, color: [10.0, 5.2, 1.4], range: 52.0, life: 0.16 });
            }
            // Gently chip hostile drones caught in the mining beam.
            for d in &mut self.patrols {
                if !d.alive { continue; }
                let to_d = d.pos - pos;
                let proj = to_d.dot(fwd);
                if proj > 2.0 && proj < reach + 2.0 && (to_d - fwd * proj).length() < 4.5 {
                    d.health -= 22.0 * DT;
                    d.hit_flash = 0.08;
                    self.pods[i].hit_flash = 0.10;
                    if d.health <= 0.0 {
                        d.alive = false;
                        d.respawn = 24.0;
                        self.pods[i].kills += 1;
                        self.pods[i].kill_flash = 0.35;
                        self.boom_chime = true;
                        self.explosions.push(Explosion { pos: d.pos, radius: 10.0, age: 0.0, dur: 0.6, color: [1.0, 0.48, 0.10] });
                    }
                }
            }
        }
    }

    fn fracture_veins_near(&mut self, hit: V3, radius: f64, owner: usize) {
        let mut spawned = Vec::new();
        let deep_bonus = self.contract.is_none() && self.deep_hold;
        let dmg = if deep_bonus { 38.0 } else { 28.0 };
        let is_link = self.contract.is_some();
        for v in &mut self.veins {
            if !v.alive || (v.pos - hit).length() > radius {
                continue;
            }
            v.hp -= dmg;
            if let Some(pod) = self.pods.get_mut(owner) {
                pod.hit_flash = pod.hit_flash.max(0.10);
            }
            if v.hp <= 0.0 {
                v.alive = false;
                if !is_link {
                    self.mined_vein = true;
                }
                if let Some(pod) = self.pods.get_mut(owner) { pod.seam_broke = true; }
                let base_chunks = match v.kind {
                    OreKind::Cobalt => 3,
                    OreKind::Gold => 3,
                    OreKind::Emerald => 4,
                    OreKind::Platinum => 4,
                    OreKind::Iridium => 4,
                };
                let n_chunks = if is_link {
                    base_chunks
                } else {
                    base_chunks + v.richness.saturating_sub(1)
                };
                for k in 0..n_chunks {
                    let ang = f64::from(k as f32) * 1.57 + v.pos.x * 0.1;
                    let side = v.normal.cross(if v.normal.y.abs() > 0.9 { V3::RIGHT } else { V3::UP }).unit();
                    let up = side.cross(v.normal).unit();
                    let out = (v.normal * 0.72 + (side * cos(ang) + up * sin(ang)) * 0.62).unit();
                    spawned.push(OreChunk {
                        lot:self.shift.as_mut().map(|s| s.release(v.district,v.pos,v.kind,owner)),
                        pos: v.pos + v.normal * 2.5 + out * 2.0,
                        vel: out * (6.0 + f64::from(k as f32) * 1.6),
                        att: Quat::look(out,v.normal),
                        kind: v.kind,
                        value: v.kind.value(),
                        life: 90.0,
                    });
                }
                self.pickup_chime = true;
                self.geode_crack_chime = true;
                let label = v.kind.name();
                self.bursts.push(SpaceBurst { pos: v.pos + v.normal * 2.0, color: [4.5, 11.0, 14.0], range: 64.0, life: 0.35 });
                self.feed_text = format!("{label} VEIN CRACKED +{n_chunks}");
                self.feed_timer = 3.2;
            } else {
                let chip_col = match v.kind {
                    OreKind::Cobalt => [2.2, 6.2, 11.0],
                    OreKind::Gold => [11.0, 8.2, 1.8],
                    OreKind::Emerald => [1.8, 10.2, 5.2],
                    OreKind::Platinum => [8.2, 8.8, 10.5],
                    OreKind::Iridium => [12.0, 2.8, 7.6],
                };
                self.bursts.push(SpaceBurst { pos: v.pos + v.normal * 1.8, color: chip_col, range: 36.0, life: 0.18 });
            }
        }
        self.ore_chunks.extend(spawned);
    }

    fn step_ore(&mut self) {
        let scoop_range = if self.contract.is_some() {
            if self.banked_ore >= 12 { 44.0 } else { 28.0 }
        } else if self.long_scoop {
            52.0
        } else {
            28.0
        };
        let scoop_pull = if self.contract.is_none() && self.long_scoop { 54.0 } else { 36.0 };
        let mut keep = Vec::with_capacity(self.ore_chunks.len());
        let mut delivered = 0u32;
        for mut c in std::mem::take(&mut self.ore_chunks) {
            c.life -= DT;
            if c.life <= 0.0 {
                if let (Some(s),Some(id))=(&mut self.shift,c.lot) { s.lose(id); }
                continue;
            }
            // Slow magnetic drag & spin.
            c.vel *= 1.0 - 0.55 * DT;
            c.att = (Quat::from_axis_angle(V3::UP, 1.4 * DT) * c.att).normalized();
            // Opposing tractor forces used to hold a fragment motionless halfway
            // between two ships. Let the nearest available hold win a single tether.
            let owner = if self.contract.is_some() {
                self.pods.iter().enumerate()
                    .filter(|(_, p)| p.alive && p.cargo_ore + c.value <= HOLD)
                    .min_by(|(_, a), (_, b)| {
                        (a.ship.pos - c.pos).length_sq().total_cmp(&(b.ship.pos - c.pos).length_sq())
                            .then(a.cargo_ore.cmp(&b.cargo_ore))
                    }).map(|(i, _)| i)
            } else { None };
            let mut collected = false;
            for (seat, p) in self.pods.iter_mut().enumerate() {
                if !p.alive || (self.contract.is_some() && owner != Some(seat)) { continue; }
                let to = p.ship.pos - c.pos;
                let dist = to.length();
                // Clear the pod's hull plus the standoff at a freshly scooped wall.
                let capture = if self.contract.is_some() { 7.5 } else { 5.5 };
                if dist < capture && self.rock.reach(c.pos, to.unit_or(V3::UP), dist) >= dist {
                    if let (Some(s),Some(id))=(&mut self.shift,c.lot)
                        && !s.capture(id,seat) { continue; }
                    p.cargo_ore += c.value;
                    p.latched = true;
                    self.pickup_chime = true;
                    collected = true;
                    break;
                } else if dist < scoop_range {
                    p.scoop_load = p.scoop_load.max((1.-0.65*dist/scoop_range) as f32);
                    // Magnetic tractor scoop pulls ore smoothly toward the pod with a visible cyan ribbon.
                    c.vel += (to / dist) * (scoop_pull * DT);
                    let patt = p.ship.att;
                    let tether_start = p.ship.pos + patt.forward() * 1.4 + patt.right() * 2.85 - patt.up() * 2.15;
                    self.beams.push(BeamFx { contact: false, start: tether_start, end: c.pos, color: [0.20, 0.88, 1.0], width: 0.11 });
                }
            }
            if collected { continue; }
            let next = c.pos + c.vel * DT;
            if self.rock.field(next, 0.0) > 1.2 {
                c.pos = next;
            } else if self.contract.is_some() {
                // Preserve tangential motion so a scoop can slide fragments over a crater lip.
                // Reversing the entire velocity pins a tethered fragment against the wall.
                let normal = self.rock.out(c.pos);
                let inward = c.vel.dot(normal).min(0.0);
                c.vel -= normal * (1.35 * inward);
                let slide = c.pos + c.vel * DT + normal * 0.02;
                if self.rock.field(slide, 0.0) > self.rock.field(c.pos, 0.0) {
                    c.pos = slide;
                }
            } else {
                c.vel *= -0.35;
            }
            keep.push(c);
        }
        self.ore_chunks = keep;

        // Auto-deliver carried ore when flying near the moored ship payload bay or the Cavern 0 mining rig.
        let bay = self.moored.0;
        let rig = self.rock.caverns[0].0;
        let freight = self.freight_online().then(|| self.freight_lane());
        for (seat,p) in self.pods.iter_mut().enumerate() {
            if !p.alive { continue; }
            let home = self.contract.is_some() && (p.ship.pos - self.spawn_at).length() < 30.0;
            let dock = (p.ship.pos - bay).length() < 42.0 || (p.ship.pos - rig).length() < 34.0;
            let transfer = freight.is_some_and(|(centre,axis,_)| {
                let q = p.ship.pos-centre;
                q.dot(axis).abs() < n::FREIGHT_CAPTURE && q.reject(axis).length_sq() < n::FREIGHT_HULL.0*n::FREIGHT_HULL.0
            });
            if p.cargo_ore > 0 && (home || dock || transfer) {
                if let Some(shift)=&mut self.shift {
                    let port = if home { Port::Home } else if transfer { Port::Freight }
                        else if (p.ship.pos-bay).length()<42. { Port::Ship } else { Port::Rig };
                    shift.receive(seat,port);
                }
                delivered += p.cargo_ore;
                p.unloaded = true;
                p.cargo_ore = 0;
                p.shields = 100.0;
                p.energy = 100.0;
            }
            if self.contract.is_some() {
                p.ship.mass = Contract::mass(p.cargo_ore);
            }
        }
        if delivered > 0 {
            if self.contract.is_none() {
                self.delivered_ore = true;
            }
            self.banked_ore = self.banked_ore.saturating_add(delivered);
            self.pickup_chime = true;
            self.last_delivery_flash = 2.0;
            let mut unlocked = None;
            if self.banked_ore >= 5 && !self.wide_beam {
                self.wide_beam = true;
                unlocked = Some("WIDE BEAM UNLOCKED");
            }
            if let Some(job) = &mut self.contract {
                let completed = job.deposit(delivered);
                let number = job.number;
                self.geode_crack_chime = true;
                if completed && number == 2 {
                    self.post_feed("JOB 1 COMPLETE   LONG RANGE SCOOP");
                } else if completed && number == 3 {
                    self.post_feed("RAPID CUTTER   /   ORBITAL FREIGHT ONLINE");
                } else if completed {
                    self.post_feed(format!("JOB {} COMPLETE   +{delivered} ORE", number - 1));
                } else if let Some(msg) = unlocked {
                    self.post_feed(msg);
                } else {
                    self.post_feed(format!("BAY +{delivered} ORE"));
                }
                return;
            }
            if self.banked_ore >= 12 && !self.team_quad {
                self.team_quad = true;
                unlocked = Some("QUAD CANNON UNLOCKED");
            }
            if self.banked_ore >= 20 && !self.fast_thrusters {
                self.fast_thrusters = true;
                for p in &mut self.pods {
                    p.charges = 8;
                    p.flares = 12;
                }
                unlocked = Some("HIGH-OUTPUT THRUSTERS UNLOCKED");
            }
            if self.banked_ore >= 35 && !self.deep_hold {
                self.deep_hold = true;
                unlocked = Some("DEEP DRILL UNLOCKED");
            }
            if self.banked_ore >= 50 && !self.long_scoop {
                self.long_scoop = true;
                unlocked = Some("LONG SCOOP UNLOCKED");
            }
            self.geode_crack_chime = true;
            if let Some(msg) = unlocked {
                self.post_feed(msg);
            } else {
                self.post_feed(format!("BAY +{delivered} ORE"));
            }
        }
    }

    fn step_drones(&mut self, peaceful: bool) {
        for m in &mut self.miners {
            m.step();
        }
        let mut pod_positions = [V3::ZERO; PLACES];
        let mut pod_count = 0usize;
        for p in &self.pods {
            if p.alive && pod_count < PLACES {
                pod_positions[pod_count] = p.ship.pos;
                pod_count += 1;
            }
        }
        let pod_positions = &pod_positions[..pod_count];
        for d in &mut self.patrols {
            d.hit_flash = (d.hit_flash - DT).max(0.0);
            d.cool = (d.cool - DT).max(0.0);
            if !d.alive {
                d.respawn -= DT;
                if d.respawn <= 0.0 && matches!(self.stage, RaidStage::Raid) {
                    d.alive = true;
                    d.health = d.max_health;
                    d.pos = d.home;
                }
                continue;
            }
            let (speed, amp) = match d.class {
                EnemyClass::Scout => (1.05, v3(22.0, 12.0, 18.0)),
                EnemyClass::Heavy => (0.55, v3(14.0, 7.0, 14.0)),
                EnemyClass::Sentry => (0.25, v3(2.0, 2.0, 2.0)),
            };
            let t = self.time * speed + d.phase;
            let weave = v3(sin(t) * amp.x, cos(t * 1.3) * amp.y, cos(t * 0.7) * amp.z);
            let want = d.home + weave;
            let vel = (want - d.pos) * 1.8;
            d.pos += vel * DT;

            let nearest = pod_positions
                .iter()
                .copied()
                .min_by(|a, b| (*a - d.pos).length_sq().partial_cmp(&(*b - d.pos).length_sq()).unwrap_or(std::cmp::Ordering::Equal));
            let look = match nearest {
                Some(tp) if !peaceful && (tp - d.pos).length() < 300.0 => (tp - d.pos).unit_or(V3::FORWARD),
                _ => vel.unit_or(V3::FORWARD),
            };
            let up = if look.y.abs() > 0.9 { V3::RIGHT } else { V3::UP };
            d.att = d.att.nlerp(Quat::look(look, up), (3.5 * DT).min(1.0));

            if let Some(tp) = nearest
                && !peaceful
                && d.cool <= 0.0
            {
                let to = tp - d.pos;
                let dist = to.length();
                let reach = match d.class {
                    EnemyClass::Heavy => 280.0,
                    EnemyClass::Sentry => 310.0,
                    EnemyClass::Scout => 240.0,
                };
                if dist > 18.0 && dist < reach && self.rock.reach(d.pos, to / dist, dist) >= dist - 2.0 {
                    let dir = to / dist;
                    match d.class {
                        EnemyClass::Scout => {
                            d.cool = 2.1;
                            self.shots.push(SpaceShot { pos: d.pos + dir * 3.5, vel: dir * 56.0, heavy: false, hostile: true, life: 4.5, owner: usize::MAX, damage: 10.0 });
                        }
                        EnemyClass::Heavy => {
                            d.cool = 2.6;
                            let side = d.att.right();
                            for s in [-1.0, 1.0] {
                                let aim = (dir + side * (s * 0.07)).unit();
                                self.shots.push(SpaceShot { pos: d.pos + dir * 4.8 + side * (s * 3.2), vel: aim * 50.0, heavy: false, hostile: true, life: 5.0, owner: usize::MAX, damage: 14.0 });
                            }
                        }
                        EnemyClass::Sentry => {
                            d.cool = 1.9;
                            let side = d.att.right();
                            for s in [-1.0, 0.0, 1.0] {
                                let aim = (dir + side * (s * 0.05)).unit();
                                self.shots.push(SpaceShot { pos: d.pos + dir * 3.8, vel: aim * 60.0, heavy: false, hostile: true, life: 4.8, owner: usize::MAX, damage: 8.0 });
                            }
                        }
                    }
                }
            }
        }
    }

    fn step_reactor(&mut self, peaceful: bool) {
        if !self.reactor.alive || peaceful {
            return;
        }
        self.reactor.cool = (self.reactor.cool - DT).max(0.0);
        if self.reactor.cool > 0.0 {
            return;
        }
        let rpos = self.reactor.pos;
        let target = self
            .pods
            .iter()
            .filter(|p| p.alive && (p.ship.pos - rpos).length() < 260.0)
            .map(|p| p.ship.pos)
            .min_by(|a, b| (*a - rpos).length_sq().partial_cmp(&(*b - rpos).length_sq()).unwrap_or(std::cmp::Ordering::Equal));
        if let Some(tp) = target {
            self.reactor.cool = 1.85;
            let dir = (tp - rpos).unit_or(V3::FORWARD);
            self.shots.push(SpaceShot { pos: rpos + dir * 20.0, vel: dir * 58.0, heavy: false, hostile: true, life: 4.5, owner: usize::MAX, damage: 12.0 });
        }
    }

    fn step_pickups(&mut self) {
        for pk in &mut self.pickups {
            if !pk.active {
                if pk.respawn > 0.0 {
                    pk.respawn -= DT;
                    if pk.respawn <= 0.0 {
                        pk.active = true;
                    }
                }
                continue;
            }
            let grab_r = if matches!(pk.kind, PickupKind::MinerPod | PickupKind::BlueKey | PickupKind::GoldKey) { 14.0 } else { 11.0 };
            for (pi, pod) in self.pods.iter_mut().enumerate() {
                if !pod.alive || (pod.ship.pos - pk.pos).length() > grab_r {
                    continue;
                }
                match pk.kind {
                    PickupKind::Shield => {
                        if pod.shields >= 99.5 { continue; }
                        pod.shields = (pod.shields + 35.0).min(100.0);
                        pk.active = false;
                        pk.respawn = if self.kind == SpaceKind::Deathmatch { 18.0 } else { 20.0 };
                    }
                    PickupKind::Energy => {
                        if pod.energy >= 99.5 { continue; }
                        pod.energy = (pod.energy + 50.0).min(100.0);
                        pk.active = false;
                        pk.respawn = if self.kind == SpaceKind::Deathmatch { 15.0 } else { 18.0 };
                    }
                    PickupKind::Charge => {
                        if pod.charges >= rn::CHARGES_MOST as u32 { continue; }
                        pod.charges = (pod.charges + 3).min(rn::CHARGES_MOST as u32);
                        pk.active = false;
                        pk.respawn = 22.0;
                    }
                    PickupKind::BlueKey => {
                        self.has_blue_key = true;
                        pk.active = false;
                    }
                    PickupKind::GoldKey => {
                        self.has_gold_key = true;
                        pk.active = false;
                    }
                    PickupKind::MinerPod => {
                        self.rescued += 1;
                        pk.active = false;
                    }
                    PickupKind::QuadUpgrade => {
                        if self.kind == SpaceKind::Deathmatch {
                            pod.quad = true;
                            pod.quad_timer = 15.0;
                            pk.active = false;
                            pk.respawn = 30.0;
                            self.feed_text = format!("P{} QUAD 15S", pi + 1);
                            self.feed_timer = 2.6;
                        } else {
                            self.team_quad = true;
                            pk.active = false;
                        }
                    }
                }
                self.pickup_chime = true;
                self.bursts.push(SpaceBurst { pos: pk.pos, color: [5.0, 12.0, 14.0], range: 55.0, life: 0.25 });
                break;
            }
        }
        if self.team_quad && self.kind != SpaceKind::Deathmatch {
            for pod in &mut self.pods {
                pod.quad = true;
            }
        }
    }

    fn step_flares(&mut self) {
        for fl in &mut self.flares {
            fl.life -= DT;
            if fl.stuck {
                continue;
            }
            let next = fl.pos + fl.vel * DT;
            if self.rock.field(next, 0.0) <= 0.65 {
                fl.stuck = true;
                fl.vel = V3::ZERO;
            } else {
                fl.pos = next;
            }
        }
        self.flares.retain(|f| f.life > 0.0);
    }

    fn step_shots(&mut self, peaceful: bool) {
        if self.shots.is_empty() {
            return;
        }
        let mut kept = Vec::with_capacity(self.shots.len());
        let mut new_bursts = Vec::new();
        let mut new_booms = Vec::new();
        let mut drops = Vec::new();
        let mut triggered_reactor = false;

        let active_shots = std::mem::take(&mut self.shots);
        for mut s in active_shots {
            s.life -= DT;
            if s.life <= 0.0 {
                continue;
            }
            let from = s.pos;
            let to = from + s.vel * DT;

            if !s.hostile {
                // Player bolt/charge vs hostile drones.
                let mut hit = false;
                for d in &mut self.patrols {
                    if !d.alive { continue; }
                    let hit_r = match (d.class, s.heavy) {
                        (EnemyClass::Heavy, true) => 8.5,
                        (EnemyClass::Heavy, false) => 6.2,
                        (_, true) => 6.0,
                        (_, false) => 4.6,
                    };
                    if (to - d.pos).length() < hit_r {
                        d.health -= s.damage;
                        d.hit_flash = 0.14;
                        if let Some(p) = self.pods.get_mut(s.owner) { p.hit_flash = 0.22; }
                        hit = true;
                        new_bursts.push(SpaceBurst {
                            pos: to,
                            color: if s.heavy { [20.0, 11.0, 2.5] } else { [8.0, 14.0, 18.0] },
                            range: if s.heavy { 110.0 } else { 44.0 },
                            life: if s.heavy { 0.34 } else { 0.12 },
                        });
                        if s.heavy {
                            new_booms.push(Explosion { pos: to, radius: 14.0, age: 0.0, dur: 0.55, color: [1.0, 0.58, 0.12] });
                            self.boom_chime = true;
                        }
                        if d.health <= 0.0 {
                            d.alive = false;
                            d.respawn = 24.0;
                            if let Some(p) = self.pods.get_mut(s.owner) {
                                p.kills += 1;
                                p.kill_flash = 0.35;
                                p.charges = (p.charges + 1).min(rn::CHARGES_MOST as u32);
                            }
                            self.boom_chime = true;
                            new_booms.push(Explosion { pos: d.pos, radius: if d.class == EnemyClass::Heavy { 16.0 } else { 10.0 }, age: 0.0, dur: 0.65, color: [1.0, 0.48, 0.10] });
                            if d.class == EnemyClass::Heavy {
                                drops.push(Pickup { pos: d.pos, kind: PickupKind::Shield, active: true, respawn: 0.0 });
                            }
                        }
                        break;
                    }
                }
                if hit {
                    if s.heavy {
                        self.apply_splash(to, 24.0, s.damage * 0.6, s.owner, &mut new_booms, &mut triggered_reactor);
                    }
                    continue;
                }

                // Player bolt/charge vs Fusion Reactor Core.
                if self.reactor.alive && (to - self.reactor.pos).length() < 21.0 {
                    let mult = if self.has_blue_key && self.has_gold_key { 1.0 } else { 0.25 };
                    self.reactor.health -= s.damage * mult;
                    if let Some(p) = self.pods.get_mut(s.owner) { p.hit_flash = 0.22; }
                    new_bursts.push(SpaceBurst { pos: to, color: [8.0, 18.0, 22.0], range: 110.0, life: 0.22 });
                    if self.reactor.health <= 0.0 {
                        triggered_reactor = true;
                    }
                    if s.heavy {
                        new_booms.push(Explosion { pos: to, radius: 14.0, age: 0.0, dur: 0.55, color: [1.0, 0.62, 0.16] });
                        self.boom_chime = true;
                    }
                    continue;
                }
            } else if !peaceful {
                // Hostile bolt vs player pods (friendly fire is strictly off!).
                let mut hit_pod = false;
                for p in &mut self.pods {
                    if !p.alive || (to - p.ship.pos).length() > 3.2 {
                        continue;
                    }
                    if p.spawn_safe > 0.0 {
                        hit_pod = true;
                        break;
                    }
                    p.shields -= s.damage;
                    p.damage_flash = 0.35;
                    p.damage_dir = damage_dir_from(&p.ship, from - s.vel * 0.25);
                    p.quiet_time = 0.0;
                    hit_pod = true;
                    new_bursts.push(SpaceBurst { pos: to, color: [18.0, 4.0, 2.0], range: 36.0, life: 0.18 });
                    if p.shields <= 0.0 {
                        p.shields = 0.0;
                        p.alive = false;
                        p.respawn = RESPAWN_SECONDS;
                        self.boom_chime = true;
                        new_booms.push(Explosion { pos: p.ship.pos, radius: 12.0, age: 0.0, dur: 0.7, color: [1.0, 0.42, 0.12] });
                    }
                    break;
                }
                if hit_pod {
                    continue;
                }
            }

            if !s.hostile && self.kind == SpaceKind::Deathmatch {
                let mut hit_rival = false;
                let mut rival_killed = false;
                let attacker_pos = self.pods.get(s.owner).map_or(from - s.vel * 0.25, |att| att.ship.pos);
                for (pi, p) in self.pods.iter_mut().enumerate() {
                    if pi == s.owner || !p.alive || (to - p.ship.pos).length() > 3.6 {
                        continue;
                    }
                    if p.spawn_safe > 0.0 {
                        hit_rival = true;
                        break;
                    }
                    p.shields -= s.damage;
                    p.damage_flash = 0.35;
                    p.damage_dir = damage_dir_from(&p.ship, attacker_pos);
                    p.quiet_time = 0.0;
                    hit_rival = true;
                    new_bursts.push(SpaceBurst { pos: to, color: [18.0, 6.0, 2.0], range: 38.0, life: 0.18 });
                    if p.shields <= 0.0 {
                        p.shields = 0.0;
                        p.alive = false;
                        p.deaths += 1;
                        p.respawn = 2.5;
                        rival_killed = true;
                        self.boom_chime = true;
                        new_booms.push(Explosion { pos: p.ship.pos, radius: 12.0, age: 0.0, dur: 0.65, color: [1.0, 0.44, 0.12] });
                        if let Some(att) = self.pods.get_mut(s.owner) {
                            att.kills += 1;
                            let won = att.kills >= self.target_kills && matches!(self.stage, RaidStage::Raid);
                            let kills_now = att.kills;
                            if won {
                                self.stage = RaidStage::MatchWon { winner: s.owner, kills: kills_now };
                            }
                            self.feed_text = format!("P{} TAGGED P{}", s.owner + 1, pi + 1);
                            self.feed_timer = 3.2;
                        }
                    }
                    break;
                }
                if hit_rival {
                    if let Some(att) = self.pods.get_mut(s.owner) {
                        att.hit_flash = 0.24;
                        if rival_killed {
                            att.kill_flash = 0.38;
                        }
                    }
                    continue;
                }
            }
            if self.rock.field(to, 0.0) <= 0.2 {
                new_bursts.push(SpaceBurst {
                    pos: from,
                    color: if s.heavy { [18.0, 10.0, 2.2] } else { [6.0, 10.0, 14.0] },
                    range: if s.heavy { 95.0 } else { 28.0 },
                    life: if s.heavy { 0.28 } else { 0.09 },
                });
                if s.heavy {
                    // Blasting charges carve real smooth 19 m-wide craters & shortcuts straight through asteroid walls!
                    self.rock.carve(from, 9.5);
                    self.fracture_veins_near(from, 16.0, s.owner);
                    new_booms.push(Explosion { pos: from, radius: 14.0, age: 0.0, dur: 0.55, color: [1.0, 0.55, 0.12] });
                    self.boom_chime = true;
                    self.apply_splash(from, 24.0, s.damage * 0.6, s.owner, &mut new_booms, &mut triggered_reactor);
                }
                continue;
            }
            s.pos = to;
            kept.push(s);
        }

        if triggered_reactor && self.reactor.alive {
            self.reactor.alive = false;
            self.reactor.health = 0.0;
            self.stage = RaidStage::Escape { timer: ESCAPE_SECONDS };
            self.boom_chime = true;
            new_booms.push(Explosion { pos: self.reactor.pos, radius: 48.0, age: 0.0, dur: 1.4, color: [1.0, 0.52, 0.12] });
            new_bursts.push(SpaceBurst { pos: self.reactor.pos, color: [24.0, 14.0, 6.0], range: 320.0, life: 1.2 });
        }

        self.shots = kept;
        self.bursts.extend(new_bursts);
        self.explosions.extend(new_booms);
        self.pickups.extend(drops);
    }

    fn apply_splash(&mut self, center: V3, radius: f64, damage: f64, owner: usize, booms: &mut Vec<Explosion>, triggered_reactor: &mut bool) {
        for d in &mut self.patrols {
            if !d.alive { continue; }
            let dist = (d.pos - center).length();
            if dist < radius {
                let fall = 1.0 - dist / radius;
                d.health -= damage * fall;
                d.hit_flash = 0.14;
                if d.health <= 0.0 {
                    d.alive = false;
                    d.respawn = 24.0;
                    if let Some(p) = self.pods.get_mut(owner) {
                        p.kills += 1;
                    }
                    booms.push(Explosion { pos: d.pos, radius: 11.0, age: 0.0, dur: 0.6, color: [1.0, 0.50, 0.10] });
                }
            }
        }
        if self.reactor.alive && (self.reactor.pos - center).length() < radius + 16.0 {
            let mult = if self.has_blue_key && self.has_gold_key { 1.0 } else { 0.25 };
            self.reactor.health -= damage * mult;
            if self.reactor.health <= 0.0 {
                *triggered_reactor = true;
            }
        }
    }

    // Waste rock never enters the cargo or the gameplay RNG. Use the same fixed
    // clock and world coordinates on both machines, including after trigger-up.
    #[cfg(not(target_arch = "wasm32"))]
    fn eject(&mut self, at: V3, axis: V3, radius: f64) {
        const BATCH: usize = 32;
        const LIMIT: usize = 384;
        let retire = (self.spall.len()+BATCH).saturating_sub(LIMIT);
        self.spall.drain(..retire);
        let x = axis.cross(if axis.y.abs()>0.9 { V3::RIGHT } else { V3::UP }).unit();
        let y = axis.cross(x);
        let seed = self.rock.carve_count() as f64 * 1.719;
        for i in 0..BATCH {
            let phi = seed + i as f64 * 2.399963;
            let radial = x*cos(phi) + y*sin(phi);
            let scatter = 0.5 + 0.5*cos(phi*3.17);
            let large = i%3 == 0;
            let size = if large { 0.16+0.37*scatter } else { 0.038+0.073*scatter };
            let speed = if large { 5.5+4.*sin(phi*5.) } else { 19.+11.*cos(phi*7.) };
            let v = (radial*(0.7+0.45*sin(phi*1.43))+axis*(0.84+0.48*cos(phi*2.9))).unit();
            self.spall.push(guns_render::space::Spall {
                pos: at+radial*(radius*(0.08+0.56*scatter))+axis*0.16,
                vel: v*speed, size, phase: phi, age: 0,
                lifetime: if large { 228+(i*7%87) as u16 } else { 43+(i*17%68) as u16 },
            });
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn eject(&mut self, _at: V3, _axis: V3, _radius: f64) {}

    fn step_fx(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.spall.retain_mut(|chip| {
            chip.age += 1;
            chip.pos += chip.vel * DT;
            // Stagger terrain samples. An occluded chip is retired on contact.
            chip.age < chip.lifetime && (!(chip.age + chip.lifetime).is_multiple_of(8)
                || self.rock.field(chip.pos,0.) > 0.)
        });
        for b in &mut self.bursts {
            b.life -= DT;
        }
        self.bursts.retain(|b| b.life > 0.0);
        for e in &mut self.explosions {
            e.age += (DT / f64::from(e.dur.max(0.1))) as f32;
        }
        self.explosions.retain(|e| e.age < 1.0);
    }

    fn step_stage(&mut self, peaceful: bool) {
        if let RaidStage::Escape { ref mut timer } = self.stage {
            *timer = (*timer - DT).max(0.0);
            self.alarm = (self.alarm + DT as f32 * 2.0).min(1.0);
            self.rumble_cool -= DT;
            if self.rumble_cool <= 0.0 && !peaceful {
                self.rumble_cool = 2.6;
                self.bursts.push(SpaceBurst { pos: self.pods[0].ship.pos, color: [12.0, 2.2, 0.8], range: 95.0, life: 0.35 });
            }
            if *timer <= 0.0 {
                self.stage = RaidStage::Lost;
                return;
            }
            let escaped = self.pods.iter().any(|p| p.alive && self.is_outside_escape(p.ship.pos));
            if escaped {
                let kills: u32 = self.pods.iter().map(|p| p.kills).sum();
                self.stage = RaidStage::Escaped { elapsed: self.time, kills, rescued: self.rescued };
                self.alarm = 0.0;
            }
        } else if matches!(self.stage, RaidStage::Escaped { .. }) {
            self.alarm = (self.alarm - DT as f32 * 1.5).max(0.0);
        }
    }

    fn is_outside_escape(&self, pos: V3) -> bool {
        if self.rock.field(pos, 0.0) <= 35.0 {
            return false;
        }
        (pos - self.rock.mouth).dot(self.rock.mouth_out) > 40.0
            || (pos - self.rock.far_mouth.0).dot(self.rock.far_mouth.1) > 40.0
    }

    /// Short readable zone label for a world position (orbit, shaft, or one of the three caverns).
    pub fn zone_name(&self, pos: V3) -> &'static str {
        if (pos - self.rock.caverns[0].0).length() < self.rock.caverns[0].1 + 35.0 {
            "CAVERN 1"
        } else if (pos - self.rock.caverns[1].0).length() < self.rock.caverns[1].1 + 35.0 {
            "CAVERN 2"
        } else if (pos - self.rock.caverns[2].0).length() < self.rock.caverns[2].1 + 35.0 {
            "CORE"
        } else if self.rock.field(pos, 0.0) <= 10.0 || (pos - self.rock.mouth).length() < 90.0 {
            "SHAFT"
        } else {
            "ORBIT"
        }
    }

    /// World position of the team's current primary objective (for round-glass rim arrow).
    pub fn objective(&self) -> (V3, &'static str) {
        self.objective_for(0)
    }

    /// Alias preserving `objective_for_pod` callers on top of `guide`-aware `objective_for`.
    pub fn objective_for_pod(&self, idx: usize) -> (V3, &'static str) {
        self.objective_for(idx)
    }

    /// Check the line the pilot will actually fly. Keep waypoints in open air
    /// even when the closest vein or unload zone is around a bend in the bore.
    fn guide(&self, here: V3, target: (V3, &'static str)) -> (V3, &'static str) {
        let passage = |here: V3, to: V3, stop: f64| {
            let delta = to - here;
            let distance = delta.length();
            let dir = delta.unit_or(V3::ZERO);
            let mut t = 2.0;
            while t < distance - stop {
                let gap = self.rock.field(here + dir * t, 0.0);
                if gap < 2.2 { return false; }
                t += (gap * 0.5).clamp(1.0, 16.0);
            }
            true
        };
        let out = self.rock.mouth_out;
        let above = |at: V3| (at - self.rock.mouth).dot(out);
        let clear = |to, stop| passage(here, to, stop);
        // At shallow beam angles the pod needs to stop short of the wall, but the beam sees the seam.
        let ray = target.0 - here;
        if above(here) > 0. && above(target.0).abs() < 3. && ray.length() < 95. && self.rock.reach(here, ray.unit_or(out), 95.) >= ray.length()-1.5 {
            return target;
        }
        if above(here) > 0. && above(target.0) > 0. && clear(target.0, 7.) { return target; }
        // Keep blocked surface-to-orbit routes above the headwall. Once
        // the real target clears the crest the direct sightline wins again.
        if above(here)>0. && above(target.0)>60. {
            let forward = -self.rock.bores[0].across.reject(out).unit();
            let x = out.cross(forward);
            let side = (target.0-self.rock.mouth).dot(x).signum();
            let rise = self.rock.mouth + x*(side*58.) - forward*12. + out*145.;
            if (rise-here).length()>6. && clear(rise,0.) && passage(rise,target.0,7.) {
                return (rise,match target.1 { "WEST BELT"|"EAST BELT" => target.1, _ => "RIDGE" });
            }
        }
        let a = self.rock.works();
        let branch = |p: V3| (0..7).filter(|&i| {
            let radius = if i == 3 { 78.0 } else { 66.0 };
            (a[i] - p).length_sq() < radius * radius
        }).min_by(|&i,&j| (a[i]-p).length_sq().total_cmp(&(a[j]-p).length_sq()));
        let from = branch(here);
        let to = branch(target.0);
        if from.is_some() || to.is_some() {
            if clear(target.0, 4.) { return target; }
            let sky = |p| above(p) > -12.;
            let via = |p, other: usize| if sky(p) { if other < 3 { 0 } else { 6 } } else { 7 };
            let start = from.unwrap_or_else(|| via(here, to.unwrap_or(3)));
            let end = to.unwrap_or_else(|| via(target.0, start));
            let mut route = vec![start];
            let mut at = start;
            while at != end {
                at = match (at,end) {
                    (7,_) => 3,
                    (3,7) => 7,
                    (i,7) if i > 3 => i-1,
                    (i,j) if i < j => i+1,
                    (i,_) => i-1,
                };
                route.push(at);
            }
            for i in route.into_iter().rev() {
                if (a[i]-here).length() > 4. && clear(a[i], 0.) {
                    return (a[i], match i { 0..=2 => "HOIST", 3 => "GALLERY", 4..=6 => "VENT", _ => "CROSSCUT" });
                }
            }
        }
        let descending = above(here) > 0.0 && above(target.0) < -50.0;
        if descending && (here - self.rock.mouth).reject(out).length() > 18.0 {
            return (self.rock.mouth + out * 24.0, "SHAFT");
        }
        if clear(target.0, 4.0) { return target; }
        let bores = &self.rock.bores;
        let nearest = |p: V3| {
            bores.iter().enumerate().min_by(|(_, a), (_, b)| {
                (p - a.at).length_sq().total_cmp(&(p - b.at).length_sq())
            }).map_or(0, |(i, _)| i)
        };
        let start = nearest(here);
        // A wall on the flank of a cavern may be closest to a sealed stretch
        // of the incoming tunnel. Approach it through the chamber it faces.
        let chamber = self.rock.caverns.iter()
            .filter(|(centre, radius)| (target.0 - *centre).length() < radius * 1.25 && passage(*centre, target.0, 4.0))
            .min_by(|(a,_),(b,_)| (*a - target.0).length_sq().total_cmp(&(*b - target.0).length_sq()));
        let entrance = chamber.map_or(target.0, |&(centre, _)| centre);
        if chamber.is_some() && (here - entrance).length() > 8.0 && clear(entrance, 0.0) {
            return (entrance, "CAVERN");
        }
        let end = nearest(entrance);
        let count = start.abs_diff(end).min(6);
        for offset in (1..=count).rev() {
            let index = if end > start { start + offset } else { start - offset };
            let at = bores[index].at;
            if clear(at, 0.0) { return (at, "SHAFT"); }
        }
        // At the side of a large chamber the nearest point on the spline
        // can be on the far side of its wall. Cross the open centre first.
        for (centre, radius) in self.rock.caverns {
            let distance = (here - centre).length();
            if distance > 8.0 && distance < radius * 1.2 && clear(centre, 0.0) {
                return (centre, "CAVERN");
            }
        }
        (bores[start].at, "SHAFT")
    }

    pub fn objective_for(&self, idx: usize) -> (V3, &'static str) {
        if self.drill.active() { return (self.pods[1-idx].ship.pos,"RIVAL"); }
        if self.remote_ship(idx).is_some() && let (Some(cell),Some(s))=(&self.cell,&self.shift) { return cell.goal(s.loaded()); }
        if self.guard.escort.get(idx)==Some(&true) && let Some(target)=self.guard.objective(idx,self.pods[idx].ship.pos) {
            return target;
        }
        if let Some(job) = self.contract {
            let pod = &self.pods[idx];
            let dist = |at: V3| (at - pod.ship.pos).length_sq();
            let underway: u32 = self.pods.iter().map(|p| p.cargo_ore).sum();
            let remaining = job.quota - job.delivered;
            // A pilot who collected their share can turn home while their partner finishes.
            let enough = pod.cargo_ore > 0 && (underway >= remaining || pod.cargo_ore >= job.quota.div_ceil(2));
            let dock = [(self.spawn_at, "HOME"), (self.moored.0, "SHIP BAY"), (self.rock.caverns[0].0, "RIG")]
                .into_iter().min_by(|a, b| dist(a.0).total_cmp(&dist(b.0))).unwrap();
            if enough || pod.cargo_ore > HOLD - OreKind::Platinum.value() {
                let (centre,axis,_) = self.freight_lane();
                let approach = pod.ship.pos-centre;
                if self.freight_online() && dist(centre)<dist(dock.0)
                    && (pod.ship.pos-self.rock.mouth).dot(self.rock.mouth_out)>45. {
                    let axial = approach.dot(axis);
                    if approach.reject(axis).length() > axial.abs().max(20.) {
                        let side = if axial<0. { -1. } else { 1. };
                        return self.guide(pod.ship.pos,(centre+axis*(side*n::FREIGHT_ALIGN),"ALIGN"));
                    }
                    return self.guide(pod.ship.pos,(centre,"FREIGHT"));
                }
                return self.guide(pod.ship.pos, dock);
            }
            // A distant pilot's spoil must not interrupt the other pilot's run.
            if let Some(c) = self.ore_chunks.iter().filter(|c| c.value + pod.cargo_ore <= HOLD && dist(c.pos)<n::SCOOP_MARKER_RANGE*n::SCOOP_MARKER_RANGE)
                .min_by(|a, b| dist(a.pos).total_cmp(&dist(b.pos))) {
                return self.guide(pod.ship.pos, (c.pos, "SCOOP"));
            }
            // Job three sends the crew out along opposing flight lines. Retain
            // local freedom to descend or take another claim if one is exhausted.
            if job.number == 3 && (pod.ship.pos-self.rock.mouth).dot(self.rock.mouth_out)>18. {
                let (centre,axis,_) = self.freight_lane();
                let lateral = (pod.ship.pos-centre).dot(axis);
                let west = if lateral.abs()>72. { lateral<0. } else { idx==0 };
                let claims = if west { [0,1,2,3] } else { [2,3,0,1] };
                for id in claims {
                    let (body,r) = self.rock.belt()[id];
                    if let Some(v) = self.veins.iter().find(|v| v.alive && (v.pos-body).length()<1.45*r) {
                        let label = if dist(v.pos)<95.*95. { v.kind.name() }
                            else if id<2 { "WEST BELT" } else { "EAST BELT" };
                        return self.guide(pod.ship.pos,(v.pos,label));
                    }
                }
            }
            // Split the crew at the apron. Flying to a different portal overrides the suggestion.
            if self.banked_ore >= 12 {
                let a = self.rock.works();
                let altitude = (pod.ship.pos - self.rock.mouth).dot(self.rock.mouth_out);
                let over_portal = |i: usize| altitude < 86. && dist(a[i]) < 152.*152.;
                let west = over_portal(0) || dist(a[2]) < 95.*95.;
                let east = over_portal(6) || dist(a[4]) < 95.*95.;
                let stop = if west { a[2] } else if east { a[4] } else if idx == 0 { a[2] } else { a[4] };
                if (west || east || dist(self.spawn_at) < 105.*105.)
                    && let Some(v) = self.veins.iter().find(|v| v.alive && (v.pos-stop).length() < 42.) {
                    return self.guide(pod.ship.pos, (v.pos, v.kind.name()));
                }
            }
            // Surface crews shouldn't be redirected to a passing orbital claim when a shaft is closer.
            let in_orbit = (pod.ship.pos-self.rock.mouth).dot(self.rock.mouth_out) > 85.;
            let available = |v: &&OreVein| v.alive && (in_orbit || (v.pos-self.rock.mouth).dot(self.rock.mouth_out) < 60.);
            if let Some(v) = self.veins.iter().filter(available).min_by(|a, b| dist(a.pos).total_cmp(&dist(b.pos))) {
                return self.guide(pod.ship.pos, (v.pos, v.kind.name()));
            }
            if let Some(v) = self.veins.iter().filter(|v| v.alive).min_by(|a, b| dist(a.pos).total_cmp(&dist(b.pos))) {
                return self.guide(pod.ship.pos, (v.pos, v.kind.name()));
            }
            return self.guide(pod.ship.pos, dock);
        }
        let idx = idx.min(self.pods.len().saturating_sub(1));
        let me = &self.pods[idx];
        let p = me.ship.pos;
        if self.kind == SpaceKind::Explore {
            if let Some((step, _)) = self.solo_ladder() {
                match step {
                    1 => return (self.rock.mouth - self.rock.mouth_out * 18.0, "TUNNEL"),
                    3 if me.cargo_ore == 0 => {
                        if let Some(c) = self.ore_chunks.iter().min_by(|a, b| (a.pos - p).length_sq().total_cmp(&(b.pos - p).length_sq())) {
                            return (c.pos, "SCOOP");
                        }
                        let d_bay = (self.moored.0 - p).length_sq();
                        let d_rig = (self.rock.caverns[0].0 - p).length_sq();
                        return if d_rig < d_bay { (self.rock.caverns[0].0, "MINE RIG") } else { (self.moored.0, "SHIP BAY") };
                    }
                    3 => {
                        let d_bay = (self.moored.0 - p).length_sq();
                        let d_rig = (self.rock.caverns[0].0 - p).length_sq();
                        return if d_rig < d_bay { (self.rock.caverns[0].0, "MINE RIG") } else { (self.moored.0, "SHIP BAY") };
                    }
                    _ => {}
                }
            }
            if me.cargo_ore >= 3 {
                let d_bay = (self.moored.0 - p).length_sq();
                let d_rig = (self.rock.caverns[0].0 - p).length_sq();
                return if d_rig < d_bay { (self.rock.caverns[0].0, "MINE RIG") } else { (self.moored.0, "SHIP BAY") };
            }
            if let Some(v) = self
                .veins
                .iter()
                .filter(|v| v.alive)
                .min_by(|a, b| (a.pos - p).length_sq().partial_cmp(&(b.pos - p).length_sq()).unwrap_or(std::cmp::Ordering::Equal))
            {
                return (v.pos, v.kind.name());
            }
            return (self.moored.0, "SHIP BAY");
        }
        if self.kind == SpaceKind::Deathmatch {
            if let Some(rival) = self
                .pods
                .iter()
                .enumerate()
                .filter(|&(k, pd)| k != idx && pd.alive)
                .min_by(|(_, a), (_, b)| (a.ship.pos - p).length_sq().partial_cmp(&(b.ship.pos - p).length_sq()).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(_, pd)| pd)
            {
                return (rival.ship.pos, "TARGET");
            }
            return (self.rock.caverns[0].0, "ARENA");
        }
        if matches!(self.stage, RaidStage::Escape { .. }) {
            let dm = (self.rock.mouth - p).length_sq();
            let df = (self.rock.far_mouth.0 - p).length_sq();
            return if df < dm { (self.rock.far_mouth.0 + self.rock.far_mouth.1 * 50.0, "EXIT") } else { (self.rock.mouth + self.rock.mouth_out * 50.0, "EXIT") };
        }
        if !self.has_blue_key
            && let Some(pk) = self.pickups.iter().find(|p| p.active && p.kind == PickupKind::BlueKey)
        {
            return (pk.pos, "BLUE KEY");
        }
        if !self.has_gold_key
            && let Some(pk) = self.pickups.iter().find(|p| p.active && p.kind == PickupKind::GoldKey)
        {
            return (pk.pos, "GOLD KEY");
        }
        if self.reactor.alive {
            return (self.reactor.pos, "REACTOR");
        }
        (self.moored.0, "SHIP")
    }

    fn respawn_point(&self, idx: usize) -> (V3, Quat) {
        if self.kind == SpaceKind::Deathmatch {
            let spots = self.arena.spawn_points(&self.rock);
            let mut best = spots[0];
            let mut best_min_d2 = -1.0_f64;
            for &cand in &spots {
                let mut min_d2 = f64::MAX;
                for (k, p) in self.pods.iter().enumerate() {
                    if k == idx || !p.alive {
                        continue;
                    }
                    let d2 = (cand.0 - p.ship.pos).length_sq();
                    if d2 < min_d2 {
                        min_d2 = d2;
                    }
                }
                if min_d2 > best_min_d2 {
                    best_min_d2 = min_d2;
                    best = cand;
                }
            }
            return best;
        }
        if let Some(mate) = self.pods.iter().enumerate().find(|(k, p)| *k != idx && p.alive) {
            let back = mate.1.ship.pos - mate.1.ship.att.forward() * 14.0 + mate.1.ship.att.right() * 6.0;
            return (self.safe_near(back, mate.1.ship.pos), mate.1.ship.att);
        }
        (self.spawn_at, self.spawn_att)
    }

    fn safe_near(&self, candidate: V3, fallback: V3) -> V3 {
        if self.rock.field(candidate, 0.0) > 4.0 { candidate } else { fallback }
    }

    fn aim_assist(&self, idx: usize, input: &mut Input) {
        let pod = &self.pods[idx];
        if !matches!(pod.last_device, Device::Pad | Device::Remote | Device::Touch) {
            return;
        }
        let pos = pod.ship.pos;
        let att = pod.ship.att;
        let fwd = att.forward();
        let cos_cone = cos(pod_hands_cone());
        let range = crate::mine::table::hands::AIM_RANGE;
        let range2 = range * range;
        let mut best: Option<(f64, V3)> = None;
        let mut check = |tp: V3| {
            let delta = tp - pos;
            let d2 = delta.length_sq();
            if d2 < 4.0 || d2 > range2 {
                return;
            }
            let d = d2.sqrt();
            let dir = delta / d;
            let dot = fwd.dot(dir);
            if dot < cos_cone {
                return;
            }
            if self.rock.reach(pos, dir, d) < d - 2.0 {
                return;
            }
            let ang = guns_core::math::acos(dot.clamp(-1.0, 1.0));
            if best.is_none_or(|(ba, _)| ang < ba) {
                best = Some((ang, dir));
            }
        };
        for d in &self.patrols {
            if d.alive {
                check(d.pos);
            }
        }
        if self.kind == SpaceKind::Deathmatch {
            for (k, other) in self.pods.iter().enumerate() {
                if k != idx && other.alive {
                    check(other.ship.pos);
                }
            }
        }
        if self.kind == SpaceKind::CoopRaid && self.reactor.alive {
            check(self.reactor.pos);
        }
        let Some((ang, dir)) = best else { return };
        let cone = pod_hands_cone();
        let slow = crate::mine::table::hands::AIM_SLOW + (1.0 - crate::mine::table::hands::AIM_SLOW) * (ang / cone).clamp(0.0, 1.0);
        input.pitch *= slow;
        input.yaw *= slow;
        if input.pitch.abs() + input.yaw.abs() > 0.05 || pod.fire_held {
            let local = att.unrotate(dir);
            let lz = local.z.max(0.2);
            let pull = crate::mine::table::hands::AIM_PULL;
            input.yaw += (local.x / lz * 2.0).clamp(-pull, pull);
            input.pitch += (local.y / lz * 2.0).clamp(-pull, pull);
        }
    }

    fn nearest_hostile_pos(&self, from: V3) -> Option<V3> {
        self.patrols
            .iter()
            .filter(|d| d.alive)
            .map(|d| d.pos)
            .min_by(|a, b| (*a - from).length_sq().partial_cmp(&(*b - from).length_sq()).unwrap_or(std::cmp::Ordering::Equal))
    }

    fn sync_from_pod0(&mut self) {
        let p = &self.pods[0];
        self.ship = p.ship;
        self.rooms = p.rooms;
        self.was = p.was;
        self.knock = p.knock;
        self.hands = p.hands;
        self.exposure = p.exposure;
        self.tool = p.tool;
        self.charges = p.charges;
        self.decoys = p.flares;
        self.cool = p.cool;
        self.kills = p.kills;
        self.hit_flash = p.hit_flash;
        self.fired_rivet = p.fired_rivet;
        self.fired_charge = p.fired_charge;
        self.fire_held = p.fire_held;
    }

    pub fn frame(&self) -> Frame {
        let p = &self.pods[0].ship;
        let player = JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::Car,
            pos: p.pos,
            vel: p.vel,
            att: p.att,
            agl: self.rock.field(p.pos, 0.0).max(0.0),
            tas: p.vel.length(),
            power: 0.0,
            on_ground: false,
            ..Default::default()
        };
        Frame { time: self.time, player, ..Default::default() }
    }

    pub fn shown(&self, blend: f64) -> (V3, Quat) {
        self.shown_pod(0, blend)
    }

    pub fn shown_pod(&self, idx: usize, blend: f64) -> (V3, Quat) {
        let p = &self.pods[idx];
        (p.was.0.lerp(p.ship.pos, blend), p.was.1.nlerp(p.ship.att, blend))
    }

    pub fn eye(&self) -> guns_render::Camera {
        let (at, att) = self.shown(0.0);
        guns_render::Camera { eye: at, att, fov_y: n::VIEW, near: 0.05 }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn show(&self, blend: f64) -> guns_render::space::SpaceView {
        self.show_for_pod(0, blend)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn show_panes(&self, blend: f64) -> Vec<guns_render::space::SpaceView> {
        (0..self.pods.len()).map(|i| self.show_for_pod(i, blend)).collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show_for_pod(&self, idx: usize, blend: f64) -> guns_render::space::SpaceView {
        let remote=self.remote_ship(idx);
        let observing=self.watching(idx);
        let (mut at, att) = if observing {
            self.cell.as_ref().unwrap().chase(&self.rock,blend)
        } else if let Some(s)=remote {
            let (p,a)=self.cell.as_ref().unwrap().previous;
            (p.lerp(s.pos,blend),a.nlerp(s.att,blend))
        } else { self.shown_pod(idx, blend) };
        if self.drill.active() && !self.pods[idx].alive {
            let back = -att.forward();
            at += back*(self.rock.reach(at,back,32.)-1.).max(0.);
        }
        let me = &self.pods[idx];
        let mut pods = Vec::new();
        for (k, other) in self.pods.iter().enumerate() {
            if (k == idx && remote.is_none() && !observing) || !other.alive {
                continue;
            }
            let (opos, oatt) = self.shown_pod(k, blend);
            pods.push(guns_render::space::SpacePod {
                pos: opos,
                att: oatt,
                color: other.color,
                jets: other.ship.jets.map(|j| j as f32),
                shield_flash: other.damage_flash as f32,
            });
        }
        let mut drones = Vec::with_capacity(self.miners.len() + self.patrols.len());
        for m in &self.miners {
            drones.push(guns_render::space::SpaceDrone {jets:[0.;6], pos: m.pos, att: m.att, hostile: false, hit_flash: 0.0, carrying_ore: m.carrying_ore, class: 0 });
        }
        for d in self.patrols.iter().filter(|d| d.alive) {
            drones.push(guns_render::space::SpaceDrone {jets:[0.;6], pos: d.pos, att: d.att, hostile: true, hit_flash: d.hit_flash as f32, carrying_ore: false, class: d.class as u8 });
        }
        self.drill.render(&mut drones,idx);
        self.guard.draw(&mut drones);
        if !self.drill.active() && let (Some(cell),Some(shift))=(&self.cell,&self.shift) {
            if remote.is_none() {
                drones.push(guns_render::space::SpaceDrone {jets:cell.shuttle.jets.map(|x|x as f32),pos:cell.previous.0.lerp(cell.shuttle.pos,blend),
                    att:cell.previous.1.nlerp(cell.shuttle.att,blend),hostile:false,hit_flash:0.,
                    carrying_ore:shift.loaded(),class:0});
            }
            cell.cutters(&mut drones);
            if !self.guard.active() {
                let att=cell.rack_att();
                for hand in [-1.,1.] {
                    drones.push(guns_render::space::SpaceDrone {jets:[0.;6],
                        pos:cell.rack+att.right()*(hand*6.)+att.up()*5.6,att,hostile:false,
                        hit_flash:0.,carrying_ore:false,class:4,
                    });
                }
            }
        }
        let bolts = self.shots.iter().filter(|_| !self.drill.active()).map(|s| guns_render::space::SpaceBolt { pos: s.pos, vel: s.vel, heavy: s.heavy, hostile: s.hostile }).collect();
        let pickups = self.pickups.iter().filter(|p| p.active).map(|p| guns_render::space::SpacePickup { pos: p.pos, kind: p.kind as u8 }).collect();
        let flares = self.flares.iter().map(|f| guns_render::space::SpaceFlare { pos: f.pos, color: f.color }).collect();
        let veins = self.veins.iter().filter(|v| v.alive).map(|v| guns_render::space::SpaceVein {
            pos: v.pos,
            normal: v.normal,
            kind: v.kind as u8,
            richness: (v.hp / v.max_hp).clamp(0.25, 1.0) as f32,
        }).collect();
        let ore = self.ore_chunks.iter().map(|c| guns_render::space::SpaceOre { pos: c.pos, att: c.att, kind: c.kind as u8 }).collect();
        let beams = self.beams.iter().map(|b| guns_render::space::SpaceBeam { contact: b.contact, start: b.start, end: b.end, color: b.color, width: b.width }).collect();
        let reactor = if self.kind == SpaceKind::CoopRaid && self.reactor.alive {
            Some(guns_render::space::SpaceReactor {
                pos: self.reactor.pos,
                integrity: (self.reactor.health / self.reactor.max_health).clamp(0.0, 1.0) as f32,
                locked: !(self.has_blue_key && self.has_gold_key),
            })
        } else if self.kind == SpaceKind::Deathmatch && self.arena == Arena::ReactorCavern {
            Some(guns_render::space::SpaceReactor {
                pos: self.reactor.pos,
                integrity: 1.0,
                locked: false,
            })
        } else {
            None
        };
        let explosions = self.explosions.iter().map(|e| guns_render::space::SpaceExplosion { pos: e.pos, radius: e.radius, age: e.age, color: e.color }).collect();
        let flashes = self.bursts.iter().map(|b| guns_render::space::SpaceFlash { pos: b.pos, color: b.color, range: b.range }).collect();
        // Sunlight can only reach surfaces visible outside the rock or near either shaft mouth; deep tunnels/caverns skip shadows.
        let near_mouth = (at - self.rock.mouth).length() < 260.0 || (at - self.rock.far_mouth.0).length() < 260.0;
        let in_cavern = self.rock.caverns.iter().any(|&(c, r)| (at - c).length() < r * 1.25);
        let sun_needed = near_mouth || (!in_cavern && self.rock.field(at, 64.0) > 35.0);
        guns_render::space::SpaceView {
            camera: guns_render::Camera { eye: at, att, fov_y: n::VIEW, near: 0.15 },
            sun: self.sun,
            sun_needed,
            moored: self.moored,
            transfer:self.cell.as_ref().filter(|_| !self.drill.active() && remote.is_none()).and_then(|c|c.transfer(blend)),
            observing,
            jets: if observing {[0.;6]} else {remote.unwrap_or(&me.ship).jets.map(|j| j as f32)},
            time: self.time,
            exposure: me.exposure,
            // A shared shift works under it, over the far rim of the crater. Every other visit begins high up looking down at the
            // rock: there it stands lower, over the limb beside the great ship.
            planet: if self.contract.is_some() { V3::ZERO } else {
                let out = self.rock.mouth_out;
                let on = -self.rock.bores[0].across.reject(out).unit();
                on * 0.848 - out.cross(on) * 0.377 - out * 0.375
            },
            alarm: self.alarm,
            pods,
            drones,
            bolts,
            pickups,
            flares,
            veins,
            ore,
            beams,
            spall: self.spall.clone(),
            reactor,
            rig: (self.kind == SpaceKind::Explore || (self.kind == SpaceKind::Deathmatch && self.arena == Arena::CavernRig)).then_some(guns_render::space::SpaceRig {
                pos: self.rock.cavern,
                level: if self.contract.is_some() {
                    u8::from(self.wide_beam) + u8::from(self.banked_ore >= 12) + u8::from(self.banked_ore >= 30)
                } else {
                    u8::from(self.wide_beam)
                        + u8::from(self.team_quad)
                        + u8::from(self.fast_thrusters)
                        + u8::from(self.deep_hold)
                        + u8::from(self.long_scoop)
                },
                pulse: self.last_delivery_flash as f32,
            }),
            freight: self.freight_online().then(|| self.freight_lane()),
            rack: self.cell.as_ref().zip(self.shift.as_ref()).filter(|_| !self.drill.active())
                .map(|(c,s)| (c.rack,c.rack_att(),s.loaded())),
            pallet: remote.map(|_| self.shift.as_ref().is_some_and(Shift::loaded)),
            bay_beacon: me.cargo_ore > 0 && remote.is_none(),
            home: self.contract.map(|_| (self.spawn_at, self.rock.mouth_out, me.cargo_ore > 0)),
            explosions,
            flashes,
        }
    }
}

/// What the renderer remembers between frames of space.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Drawn {
    pub blend: f64,
    pub cost: Option<guns_render::space::Cost>,
    pub timing: guns_render::space::FrameTiming,
    pub scene: (u32, u32),
}

impl Hands {
    pub fn rest(&mut self) {
        self.wish = Input::default();
    }
}

fn wingman_input(rock: &Rock, pod: &Pod, lead: V3, lead_att: Quat, hostile: Option<V3>, idx: usize) -> Input {
    let side = if idx % 2 == 1 { 1.0 } else { -1.0 };
    let slot = lead + lead_att.right() * (side * 12.0) - lead_att.forward() * 8.0;
    let to_slot = slot - pod.ship.pos;
    let dist = to_slot.length();
    let look_at = hostile
        .filter(|h| (*h - pod.ship.pos).length() < 190.0)
        .unwrap_or(slot + lead_att.forward() * 40.0);
    let want_dir = (look_at - pod.ship.pos).unit_or(lead_att.forward());
    let local = pod.ship.att.unrotate(want_dir);
    let avoid = if rock.field(pod.ship.pos, 0.0) < 12.0 { pod.ship.att.unrotate(rock.out(pod.ship.pos)) } else { V3::ZERO };
    Input {
        thrust: if dist > 18.0 { 0.85 } else if dist > 6.0 { 0.35 } else { 0.0 },
        brake: if dist < 4.0 && pod.ship.vel.length() > 4.0 { 0.5 } else { 0.0 },
        right: (avoid.x * 0.7).clamp(-1.0, 1.0),
        up: (avoid.y * 0.7).clamp(-1.0, 1.0),
        pitch: (local.y * 1.4).clamp(-1.0, 1.0),
        yaw: (local.x * 1.4).clamp(-1.0, 1.0),
        ..Default::default()
    }
}

fn spawn_drones(rock: &Rock, out: V3) -> (Vec<MiningDrone>, Vec<PatrolDrone>) {
    let bore_pt = |idx: usize| rock.bores.get(idx).map_or(rock.cavern, |b| b.at + b.along * (b.length * 0.5));
    let n_bores = rock.bores.len().max(1);
    let route = vec![
        bore_pt(n_bores / 8),
        bore_pt(n_bores / 3),
        rock.caverns[0].0,
        rock.caverns[1].0,
        rock.caverns[2].0,
        rock.caverns[0].0 + out * 30.0,
    ];
    let miners = vec![
        MiningDrone::new(route.clone(), 0, 14.0),
        MiningDrone::new(route.clone(), 2, 16.0),
        MiningDrone::new(route, 4, 15.0),
    ];
    let make = |class: EnemyClass, home: V3, phase: f64| {
        let hp = match class {
            EnemyClass::Scout => 24.0,
            EnemyClass::Heavy => 60.0,
            EnemyClass::Sentry => 42.0,
        };
        PatrolDrone { class, home, pos: home, att: Quat::IDENTITY, health: hp, max_health: hp, alive: true, respawn: 0.0, hit_flash: 0.0, cool: 1.5 + phase * 0.3, phase }
    };
    let (c0, c1, c2) = (rock.caverns[0].0, rock.caverns[1].0, rock.caverns[2].0);
    let patrols = vec![
        make(EnemyClass::Scout, rock.mouth + out * 38.0, 0.0),
        make(EnemyClass::Scout, rock.mouth - out * 20.0 + v3(20.0, 10.0, -15.0), 1.1),
        make(EnemyClass::Scout, c0 + v3(40.0, 20.0, -30.0), 1.7),
        make(EnemyClass::Heavy, c0 + v3(-45.0, -10.0, 35.0), 2.4),
        make(EnemyClass::Sentry, c0 + v3(0.0, 48.0, 10.0), 2.9),
        make(EnemyClass::Scout, c1 + v3(-30.0, 15.0, 25.0), 3.1),
        make(EnemyClass::Heavy, c1 + v3(38.0, -12.0, -28.0), 3.8),
        make(EnemyClass::Sentry, c1 + v3(-10.0, 36.0, -38.0), 4.2),
        make(EnemyClass::Scout, c2 + v3(42.0, -18.0, 30.0), 4.5),
        make(EnemyClass::Heavy, c2 + v3(-48.0, 22.0, -36.0), 5.0),
        make(EnemyClass::Sentry, c2 + v3(0.0, 52.0, 0.0), 5.5),
        make(EnemyClass::Sentry, c2 + v3(44.0, 12.0, -40.0), 6.0),
        make(EnemyClass::Scout, c2 + v3(-32.0, -26.0, 44.0), 6.4),
    ];
    (miners, patrols)
}

fn pod_hands_cone() -> f64 {
    crate::mine::table::hands::AIM_CONE
}

fn damage_dir_from(ship: &Ship, origin: V3) -> [f32; 2] {
    let local = ship.att.unrotate(origin - ship.pos);
    let dx = local.x as f32;
    let dy = -(local.y as f32);
    let h = dx.hypot(dy);
    if h < 0.05 { [0.0, 1.0] } else { [dx / h, dy / h] }
}

fn spawn_veins(rock: &Rock, link: bool) -> Vec<OreVein> {
    let mut veins = Vec::with_capacity(34);
    let mut rng = guns_core::Rng::stream(rock.seed(), "space-veins", 0);
    let kinds = [OreKind::Cobalt, OreKind::Gold, OreKind::Emerald, OreKind::Platinum];
    // Place 6 geodes along the haulage shaft wall so mining starts immediately after entering the mouth.
    let n_bores = rock.bores.len().max(1);
    for k in 0..6 {
        let idx = ((k + 1) * n_bores / 9).min(n_bores - 1);
        let b = rock.bores[idx];
        let mid = b.at + b.along * (b.length * 0.5);
        let ang = rng.range(0.0, guns_core::math::TAU);
        let up = b.along.cross(b.across).unit();
        let ray = (b.across * cos(ang) + up * sin(ang)).unit();
        // A bore can open into a cavern. Stop at its actual wall, never at
        // an arbitrary point in empty air when the usual tunnel radius ends.
        let d = rock.reach(mid, ray, 800.0);
        if d >= 800.0 { continue; }
        let pos = mid + ray * (d - 0.6).max(1.0);
        let kind = kinds[k % 2];
        veins.push(OreVein { district:District::Shaft, pos, normal: -ray, kind, hp: 56.0, max_hp: 56.0, richness: 1, alive: true });
    }
    // Place 6 crystal geodes around each of the 3 deep caverns (deeper zones are richer in solo/co-op MINE).
    for (ci, &(cav, rad)) in rock.caverns.iter().enumerate() {
        for j in 0..6 {
            let dir = v3(rng.signed(), rng.signed() * 0.65, rng.signed()).unit_or(V3::RIGHT);
            let d = rock.reach(cav, dir, rad * 3.0);
            if d >= rad * 3.0 { continue; }
            let pos = cav + dir * (d - 1.0).max(20.0);
            let kind = if link {
                kinds[(ci + j) % kinds.len()]
            } else {
                match ci {
                    0 => [OreKind::Cobalt, OreKind::Gold, OreKind::Emerald][j % 3],
                    1 => [OreKind::Gold, OreKind::Emerald, OreKind::Platinum][j % 3],
                    _ => {
                        if j < 2 {
                            OreKind::Iridium
                        } else {
                            [OreKind::Emerald, OreKind::Platinum][j % 2]
                        }
                    }
                }
            };
            let hp = match kind {
                OreKind::Iridium => 108.0,
                OreKind::Platinum => 84.0,
                OreKind::Emerald => 72.0,
                _ => 56.0,
            };
            let richness = if link || ci == 0 { 1 } else { 2 };
            veins.push(OreVein { district:District::Chamber(ci), pos, normal: -dir, kind, hp, max_hp: hp, richness, alive: true });
        }
    }
    if !link {
        let (cav, rad) = rock.caverns[2];
        for j in 0..1 {
            let dir = v3(0.42 + j as f64 * 0.1, 0.35, -0.84).unit_or(V3::FORWARD);
            let d = rock.reach(cav, dir, rad * 3.0);
            if d < rad * 3.0 {
                let pos = cav + dir * (d - 1.0).max(20.0);
                veins.push(OreVein { district: District::Chamber(2), pos, normal: -dir, kind: OreKind::Iridium, hp: 108.0, max_hp: 108.0, richness: 2, alive: true });
            }
        }
    }
    let a = rock.works();
    let side = (a[6]-a[0]).unit();
    for (i, ray, kind, hp) in [(2,-side,OreKind::Emerald,72.), (4,side,OreKind::Platinum,84.)] {
        let d = rock.reach(a[i], ray, 95.);
        if d < 95. {
            veins.push(OreVein { district:if i==2 {District::Hoist} else {District::Vent}, pos:a[i]+ray*(d-0.5), normal:-ray, kind, hp, max_hp:hp, richness: 1, alive:true });
        }
    }
    // The orbit run has no bulkheads. Mine on the inward faces so the return path stays visible.
    for (i,&(centre,radius)) in rock.belt().iter().enumerate() {
        let normal = (rock.mouth + rock.mouth_out*55. - centre).unit();
        let start = centre + normal*(radius*1.6);
        let d = rock.reach(start,-normal,radius*1.6);
        let kind = if i%2 == 0 { OreKind::Platinum } else { OreKind::Gold };
        veins.push(OreVein { district:District::Claim(i), pos:start-normal*(d-0.35),normal,kind,hp:84.,max_hp:84., richness: 1, alive:true });
    }
    veins
}

fn spawn_pickups(rock: &Rock) -> Vec<Pickup> {
    let (c0, c1, c2) = (rock.caverns[0].0, rock.caverns[1].0, rock.caverns[2].0);
    let p = |pos: V3, kind: PickupKind| Pickup { pos, kind, active: true, respawn: 0.0 };
    vec![
        // Keys & mission objects.
        p(c0 + v3(60.0, -18.0, 48.0), PickupKind::BlueKey),
        p(c1 + v3(-52.0, 16.0, -38.0), PickupKind::GoldKey),
        p(c0 + v3(-65.0, 22.0, -32.0), PickupKind::MinerPod),
        p(c1 + v3(56.0, -20.0, 28.0), PickupKind::MinerPod),
        p(c2 + v3(-64.0, -18.0, 46.0), PickupKind::MinerPod),
        p(c0 + v3(18.0, -34.0, -44.0), PickupKind::QuadUpgrade),
        // Consumable shield, energy & charge pickups.
        p(rock.mouth + rock.mouth_out * 22.0 + v3(28.0, 0.0, 14.0), PickupKind::Charge),
        p(c0 + v3(-22.0, 14.0, 52.0), PickupKind::Shield),
        p(c0 + v3(26.0, 24.0, -18.0), PickupKind::Energy),
        p(c1 + v3(16.0, -24.0, -52.0), PickupKind::Shield),
        p(c1 + v3(-20.0, 28.0, 32.0), PickupKind::Charge),
        p(c2 + v3(58.0, -12.0, -22.0), PickupKind::Shield),
        p(c2 + v3(-56.0, 28.0, -12.0), PickupKind::Energy),
        p(c2 + v3(18.0, 38.0, 56.0), PickupKind::Charge),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::math::tan;

    fn pad(f: impl FnOnce(&mut DeviceInput)) -> DeviceInput {
        let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        f(&mut input);
        input
    }

    #[test]
    fn each_controller_asks_what_it_should() {
        let mut space = Space::new(1);
        // Pad: right stick pushed up looks up (no inverted Y), left stick moves and stops when let go.
        space.read(&pad(|i| i.right = [0.6, 0.8]));
        assert!(space.hands.wish.pitch > 0.7 && space.hands.wish.yaw > 0.5, "right stick up looks up: {:?}", space.hands.wish);
        let mut probe = Ship::new(V3::ZERO, Quat::IDENTITY);
        for _ in 0..24 {
            probe.step(&Input { pitch: space.hands.wish.pitch, ..Default::default() }, &crate::mine::ship::Place::OPEN);
        }
        assert!(probe.att.forward().y > 0.2, "right stick up should raise the nose: {:?}", probe.att.forward());
        assert!(space.hands.wish.ahead == 0.0 && space.hands.wish.roll == 0.0 && space.hands.wish.direct);
        space.read(&pad(|i| {
            i.left = [0.5, 0.8];
            i.triggers = [0.0, 0.9];
            i.buttons = button::A | button::RB;
        }));
        assert!(space.hands.wish.ahead > 0.6 && space.hands.wish.right > 0.3 && space.hands.wish.up == 1.0 && space.hands.wish.roll == 1.0 && space.hands.wish.fire, "{:?}", space.hands.wish);
        space.read(&pad(|i| i.buttons = button::B | button::LB));
        assert!(space.hands.wish.up == -1.0 && space.hands.wish.roll == -1.0 && space.hands.wish.ahead == 0.0, "{:?}", space.hands.wish);
        // Keyboard: W/S/A/D move (direct stop on release), UP arrow looks up, X rolls left.
        space.read(&DeviceInput { device: Device::Keyboard as u32, keys: key::W | key::D | key::UP | key::X, ..Default::default() });
        assert_eq!(space.hands.wish, Input { direct: true, ahead: 1.0, right: 1.0, pitch: 1.0, roll: -1.0, ..Default::default() });
        // Remote: up on the sideways ring looks up; constant forward speed.
        space.read(&DeviceInput { device: Device::Remote as u32, left: [1.0, 0.0], ..Default::default() });
        assert!((space.hands.wish.thrust - hand::REMOTE_SPEED / ship_n::AHEAD).abs() < 1e-12 && space.hands.wish.yaw > 0.79 && space.hands.wish.yaw < 0.80, "{:?}", space.hands.wish);
        space.read(&DeviceInput { device: Device::Remote as u32, left: [0.0, 1.0], ..Default::default() });
        assert!(space.hands.wish.pitch > 0.79 && space.hands.wish.pitch < 0.80, "remote up looks up: {:?}", space.hands.wish);
        let bore = space.rock.bores[20];
        let down = bore.along.cross(bore.across).unit();
        let p = bore.at + bore.along * 0.5 * bore.length - down * 20.0;
        space.place_camera(p, Quat::look(bore.along, down), [0.0; 6], 1.0);
        assert!(space.roll_to_the_wall().abs() < 0.02, "already rolled to it: {}", space.roll_to_the_wall());
        space.place_camera(p, Quat::look(bore.along, bore.across), [0.0; 6], 1.0);
        assert!(space.roll_to_the_wall().abs() > 0.05, "no roll toward the wall underneath: {}", space.roll_to_the_wall());
        space.rest();
        assert!(space.hands.wish == Input::default());
        let orders = space.read(&pad(|i| i.pressed = button::MENU));
        assert_eq!(orders, vec![Order::Pause]);
    }

    #[test]
    fn he_begins_beside_the_great_ship_with_the_rock_filling_half_the_view() {
        for seed in [1u64, 2, 3] {
            let space = Space::new(seed);
            let (ship, turned) = space.moored;
            let att = space.ship.att;
            let to = ship - space.ship.pos;
            assert!((to.length() - n::SHIP_OFF).abs() < 1e-9, "{}", to.length());
            let seen = att.unrotate(to);
            assert!(seen.z > 100.0 && seen.y > 0.1 * seen.z, "{seen:?}");
            assert!(space.rock.field(ship, 0.0) > 150.0, "{}", space.rock.field(ship, 0.0));
            assert_eq!(space.rock.reach(ship, space.sun, 5_000.0), 5_000.0);
            let sun = att.unrotate(space.sun);
            assert!(sun.x.abs() > 0.6 && sun.z < 0.0, "{sun:?}");
            let (nose, over) = (turned.forward(), turned.up());
            assert!(nose.length_sq() > 0.99 && nose.dot(space.sun).abs() < 0.7 && nose.dot(to) / to.length() < 0.6);
            assert!(over.dot(space.sun) > 0.5 && over.dot(to) < 0.0);
            let (tan_high, tan_wide) = (tan(n::VIEW * 0.5), tan(n::VIEW * 0.5) * 16.0 / 9.0);
            let (right, up, ahead) = (att.right(), att.up(), att.forward());
            let (mut rock, mut all) = (0, 0);
            for row in -8..=8 {
                for col in -8..=8 {
                    let way = (ahead + right * (col as f64 / 8.0 * tan_wide) + up * (row as f64 / 8.0 * tan_high)).unit();
                    all += 1;
                    rock += usize::from(space.rock.reach(space.ship.pos, way, 40_000.0) < 40_000.0);
                }
            }
            let mouth = att.unrotate(space.rock.mouth - space.ship.pos);
            assert!((0.42..0.62).contains(&(rock as f64 / all as f64)), "{rock} of {all}");
            assert!(mouth.z > 0.0 && mouth.y < 0.0 && mouth.x.abs() < mouth.z * tan_wide * 0.9 && -mouth.y < mouth.z * tan_high * 0.95);
        }
    }

    #[test]
    fn the_same_hands_give_the_same_flight() {
        let fly = |seed: u64| {
            let mut space = Space::new(seed);
            let mut rng = guns_core::Rng::stream(seed, "space-same", 0);
            let mut bits = 0u64;
            for tick in 0..36_000 {
                let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
                if tick % 31 == 0 {
                    (input.left, input.right) = ([rng.signed() as f32, rng.signed() as f32], [rng.signed() as f32, rng.signed() as f32]);
                    input.triggers = [if rng.chance(0.9) { 0.0 } else { rng.unit() as f32 }, if rng.chance(0.9) { 1.0 } else { 0.0 }];
                    input.buttons = if rng.chance(0.5) { button::RB } else if rng.chance(0.5) { button::LB } else { 0 };
                }
                space.read(&input);
                space.tick();
                for v in [space.ship.pos, space.ship.vel, space.ship.att.forward()] {
                    for x in [v.x, v.y, v.z] {
                        bits = bits.rotate_left(7) ^ x.to_bits();
                    }
                }
            }
            (bits, space.ship.pos)
        };
        let one = fly(4);
        assert_eq!(one, fly(4));
        assert_ne!(one.0, fly(9).0);
    }

    #[test]
    fn by_itself_it_flies_the_whole_path_and_stops_at_each_place_in_turn() {
        'seeds: for seed in [1u64, 2, 3] {
            let mut space = Space::new(seed);
            space.fly_by_itself();
            let pilot = space.pilot.as_ref().expect("it flies by itself");
            for way in &pilot.way {
                assert!(space.rock.field(way.at, 0.0) > 12.0, "{} {:?}: {}", way.name, way.at, space.rock.field(way.at, 0.0));
            }
            let mut space = Space::new(seed);
            space.fly_by_itself();
            let (mut knocks, mut fastest, mut least) = (0, 0.0_f64, f64::MAX);
            let mut been = Vec::<(&str, f64)>::new();
            let mut open = 0.0_f64;
            for tick in 0..60 * 400 {
                space.tick();
                knocks += usize::from(space.knock.is_some());
                fastest = fastest.max(space.ship.vel.length());
                let clear = space.rock.field(space.ship.pos, 0.0);
                least = least.min(clear);
                assert!(clear > crate::mine::table::ship::ROUND - n::SKIN - 1e-6);
                let speed = space.ship.vel.length();
                if let Some((name, far, standing)) = space.pilot.as_ref().and_then(|p| p.coming(space.ship.pos)) {
                    if name == "home" {
                        if far < 20.0 && speed < 1.0 {
                            assert_eq!(been.iter().map(|b| b.0).collect::<Vec<_>>(), ["far", "low", "mouth", "tunnel", "cavern"]);
                            assert_eq!(knocks, 0);
                            assert!(fastest > 250.0 && open > 5_000.0);
                            continue 'seeds;
                        }
                    } else if standing && far < 25.0 && !been.iter().any(|b| b.0 == name) {
                        been.push((name, tick as f64 / 120.0));
                        open = open.max(clear);
                    }
                }
            }
            panic!("seed {seed}: path failed after {been:?}, knocks {knocks}, step {:?}", space.pilot.as_ref().map(|p| p.at));
        }
    }

    #[test]
    fn coop_two_and_four_pods_fly_fire_and_render_distinct_panes() {
        let mut s = Space::new_coop(1, 2);
        s.meet([true, true, true, true]);
        assert_eq!(s.pods.len(), 4);
        assert!(s.pods.iter().all(|p| p.human));
        let views = s.show_panes(0.0);
        assert_eq!(views.len(), 4);
        for v in &views {
            assert_eq!(v.pods.len(), 3, "each pane excludes itself and shows 3 teammates");
        }
        // Friendly fire is strictly off: pod 0 firing directly at pod 1 causes zero damage.
        s.pods[1].ship.pos = s.pods[0].ship.pos + s.pods[0].ship.att.forward() * 14.0;
        let hp_before = s.pods[1].shields;
        s.fire_pod(0);
        for _ in 0..40 {
            s.tick();
        }
        assert_eq!(s.pods[1].shields, hp_before);
        // Zero-frustration respawn brings a downed pod back behind a living teammate.
        s.pods[1].alive = false;
        s.pods[1].respawn = 0.05;
        for _ in 0..20 {
            s.tick();
        }
        assert!(s.pods[1].alive && s.pods[1].shields >= 99.0);
    }

    #[test]
    fn full_raid_keys_reactor_and_escape_sequence() {
        let mut s = Space::new(1);
        let blue = s.pickups.iter().find(|p| p.kind == PickupKind::BlueKey).unwrap().pos;
        let gold = s.pickups.iter().find(|p| p.kind == PickupKind::GoldKey).unwrap().pos;
        s.pods[0].ship.pos = blue;
        s.tick();
        assert!(s.has_blue_key);
        s.pods[0].ship.pos = gold;
        s.tick();
        assert!(s.has_gold_key);

        // Destroy the unlocked reactor core with direct shots.
        let rpos = s.reactor.pos;
        s.pods[0].ship.pos = rpos - V3::FORWARD * 35.0;
        s.pods[0].ship.att = Quat::look(V3::FORWARD, V3::UP);
        s.pods[0].tool = Tool::Charge;
        s.pods[0].charges = 8;
        s.reactor.health = 20.0;
        s.fire_pod(0);
        for _ in 0..160 {
            s.tick();
            if matches!(s.stage, RaidStage::Escape { .. }) {
                break;
            }
        }
        assert!(matches!(s.stage, RaidStage::Escape { .. }), "stage={:?}", s.stage);
        assert!(s.alarm > 0.0);

        // Bursting past the far mouth completes the escape!
        s.pods[0].ship.pos = s.rock.far_mouth.0 + s.rock.far_mouth.1 * 80.0;
        s.tick();
        assert!(matches!(s.stage, RaidStage::Escaped { .. }), "stage={:?}", s.stage);
    }

    #[test]
    fn sticky_flare_sticks_to_rock_and_quad_upgrade_works() {
        let mut s = Space::new(1);
        let bore = s.rock.bores[10];
        let p = bore.at + bore.along * (bore.length * 0.5);
        s.pods[0].ship.pos = p;
        s.pods[0].ship.att = Quat::look(bore.across, V3::UP);
        let inp = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::X, ..Default::default() };
        s.read(&inp);
        assert_eq!(s.flares.len(), 1);
        for _ in 0..240 {
            s.tick();
        }
        assert!(s.flares[0].stuck, "flare should stick to tunnel wall");
        // Quad upgrade gives 4 bolts per rivet pull.
        let qpos = s.pickups.iter().find(|pk| pk.kind == PickupKind::QuadUpgrade).unwrap().pos;
        s.pods[0].ship.pos = qpos;
        s.tick();
        assert!(s.team_quad);
        s.shots.clear();
        s.pods[0].tool = Tool::Rivet;
        s.fire_pod(0);
        assert_eq!(s.shots.len(), 4);
    }

    #[test]
    fn freight_requires_a_clear_throat_and_a_commissioned_dock() {
        let mut s = Space::new_link(1);
        let (centre,axis,up) = s.freight_lane();
        s.restore_bank(29);
        s.pods[0].ship.pos = centre;
        s.pods[0].cargo_ore = 12;
        s.step_ore();
        assert_eq!(s.banked_ore,29);
        assert!(s.show(1.).freight.is_none());
        s.restore_bank(30);
        let ship = &mut s.pods[0].ship;
        ship.pos = centre+up*27.+axis*8.;
        ship.vel = -axis*20.+up*3.;
        assert!(Space::freight_contact(ship,centre,axis).is_some());
        assert!(ship.vel.dot(axis).abs()<0.001 && ship.vel.dot(up)>2.99);
        s.step_ore();
        assert_eq!(s.banked_ore,30);
        for p in &mut s.pods {
            p.ship.pos = centre;
            p.cargo_ore = 12;
        }
        s.step_ore();
        s.step_ore();
        assert_eq!(s.banked_ore,54);
        assert_eq!(s.contract.unwrap().number,4);
    }

    #[test]
    fn returning_crew_get_distinct_jobs_and_no_surface_farm() {
        let mut s = Space::new_link(1);
        s.restore_bank(12);
        assert_eq!(s.objective_for(0).1, "HOIST");
        assert_eq!(s.objective_for(1).1, "VENT");
        for (i,p) in s.pods.iter().enumerate() {
            let axis = (s.objective_for(i).0-p.ship.pos).unit();
            assert!(p.ship.att.forward().dot(axis)>0.9999);
        }
        assert!(s.veins.iter().all(|v| !v.alive || (v.pos-s.rock.mouth).length() > 75.));
    }

    #[test]
    fn every_shift_seam_has_a_cuttable_face() {
        let s = Space::new_link(1);
        let mut misses = Vec::new();
        for (id, v) in s.veins.iter().enumerate() {
            let start = v.pos + v.normal * 12.0;
            let hit = s.rock.reach(start, -v.normal, 95.0);
            if s.rock.field(start, 0.0) < 1.0 || (hit - 12.0).abs() > 3.0 {
                misses.push((id, hit.round() as i32));
            }
        }
        assert!(misses.is_empty(), "seam, distance from nominal 12 m stance: {misses:?}");
    }

    #[test]
    fn dock_lights_follow_the_host_ledger_and_each_pilots_load() {
        let mut s = Space::new_link(1);
        s.pods[1].cargo_ore = 3;
        for (ore, level) in [(0, 0), (5, 1), (12, 2), (30, 3)] {
            s.restore_bank(ore);
            for (i, view) in s.show_panes(1.0).iter().enumerate() {
                let rig = view.rig.unwrap();
                assert_eq!(rig.level, level);
                assert_eq!(rig.pos, s.rock.cavern);
                assert_eq!(view.home, Some((s.spawn_at, s.rock.mouth_out, i == 1)));
                assert_eq!(view.bay_beacon, i == 1);
            }
        }
    }

    #[test]
    fn spall_outlives_the_cut_and_never_becomes_cargo() {
        let mut s = Space::new_link(1);
        s.pods[0].beam_on = true;
        s.step_beams(false);
        assert!(s.beams[0].contact);
        assert_eq!(s.spall.len(),32);
        let first = s.spall[0];
        s.beams.clear();
        s.pods[0].beam_on = false;
        s.step_fx();
        let a = s.show_for_pod(0,1.);
        let b = s.show_for_pod(1,1.);
        assert!(a.beams.is_empty() && b.beams.is_empty());
        assert_eq!(a.spall[0].pos,first.pos+first.vel*DT);
        assert_eq!(a.spall[0].pos,b.spall[0].pos);
        for _ in 0..320 { s.step_fx(); }
        assert!(s.spall.is_empty());
        assert_eq!(s.banked_ore,0);
        assert!(s.ore_chunks.is_empty());
    }

    #[test]
    fn no_impact_in_vacuum_and_ejecta_stay_bounded() {
        let mut s = Space::new_link(1);
        let out = s.rock.mouth_out;
        let origin = s.rock.mouth+out*500.;
        s.pods[0].ship.pos = origin;
        s.pods[0].ship.att = Quat::look(out,s.rock.bores[0].across);
        s.pods[0].beam_on = true;
        s.step_beams(false);
        assert!(!s.beams[0].contact);
        assert!(s.spall.is_empty() && s.bursts.is_empty());
        for _ in 0..64 { s.eject(origin,out,6.8); }
        assert_eq!(s.spall.len(),384);
        assert!(s.spall.iter().all(|c| c.vel.dot(out)>0.));
    }

    #[test]
    fn overlapping_scoops_cannot_pin_or_duplicate_a_fragment() {
        let mut s = Space::new_link(1);
        let centre = s.rock.mouth + s.rock.mouth_out * 100.0;
        let axis = V3::RIGHT;
        for offset in [0.0, 1.0] {
            s.pods[0].ship.pos = centre - axis * 15.0;
            s.pods[1].ship.pos = centre + axis * 15.0;
            s.pods[0].cargo_ore = if offset == 0.0 { 6 } else { 0 };
            s.pods[1].cargo_ore = 0;
            s.ore_chunks.push(OreChunk {
                lot:None, pos: centre + axis * offset, vel: V3::ZERO, att: Quat::IDENTITY,
                kind: OreKind::Gold, value: 2, life: 90.0,
            });
            for _ in 0..180 {
                s.beams.clear();
                s.step_ore();
                assert!(s.beams.len() <= 1, "two tractor fields fight over one fragment");
            }
            assert!(s.ore_chunks.is_empty());
            assert_eq!(s.pods[1].cargo_ore, 2);
            assert_eq!(s.pods[0].cargo_ore, if offset == 0.0 { 6 } else { 0 });
        }
    }

    #[test]
    fn upgraded_beam_releases_every_grade_of_ore() {
        let mut s = Space::new_link(1);
        s.restore_bank(30);
        for v in &mut s.veins { v.alive = true; } // Exercise starter seams with the upgraded cutter too.
        let mut failures = Vec::new();
        for id in 0..s.veins.len() {
            let v = &s.veins[id];
            let at = v.pos + v.normal * 18.0;
            s.pods[0].ship = Ship::new(at, Quat::look(-v.normal, V3::UP));
            s.pods[0].beam_on = true;
            let pulses = (v.hp / 28.0).ceil() as usize;
            let before = s.ore_chunks.len();
            for pulse in 1..=pulses {
                s.pods[0].beam_cool = 0.0;
                s.step_beams(false);
                if pulse < pulses { assert!(s.veins[id].alive); }
            }
            if !s.veins[id].alive { assert!(s.ore_chunks.len() > before); }
            if s.veins[id].alive { failures.push((id, s.veins[id].kind, s.veins[id].hp)); }
        }
        assert!(failures.is_empty(), "unbroken seams {failures:?}");
    }

    #[test]
    fn every_face_has_a_route_from_home_and_back_to_the_rig() {
        let s = Space::new_link(1);
        let mut failures = Vec::new();
        assert_eq!(s.veins.len(), 32);
        for (id, v) in s.veins.iter().take(30).enumerate() {
            let mut here = s.spawn_at;
            for (goal, label) in [(v.pos, "ORE"), (s.rock.cavern, "RIG")] {
                let mut reached = false;
                for _ in 0..550 {
                    let (at, tag) = s.guide(here, (goal, label));
                    let d = (at - here).length();
                    if tag == label && d <= 22.0 {
                        reached = true;
                        break;
                    }
                    if d < 0.1 { break; }
                    let way = (at - here).unit();
                    let length = d.min(10.0);
                    if (1..=5).any(|k| s.rock.field(here + way * (length * f64::from(k) / 5.0), 0.0) < 1.0) { break; }
                    here += way * length;
                }
                if !reached {
                    let nearest = s.rock.bores.iter().enumerate().min_by(|(_,a),(_,b)| (a.at - here).length_sq().total_cmp(&(b.at - here).length_sq())).unwrap().0;
                    failures.push((id, label, nearest, (goal - here).length() as i32));
                    break;
                }
            }
        }
        assert!(failures.is_empty(), "(vein, leg, bore, metres left) {failures:?}");
    }

    #[test]
    fn follow_markers_to_the_first_underground_cut_and_back() {
        let mut s = Space::new_link(1);
        s.veins.drain(24..26); // The side galleries have already been worked.
        s.veins.retain(|v| v.kind != OreKind::Gold || (v.pos - s.rock.mouth).length() > 100.0);
        s.restore_bank(12);
        for returning in [false, true] {
            if returning { s.pods[0].cargo_ore = 10; }
            for step in 0..120 {
                let here = s.pods[0].ship.pos;
                let (at, label) = s.objective_for(0);
                let distance = (at - here).length();
                if returning && label == "HOME" && distance < 30.0 { break; }
                if !returning && label == "COBALT" && distance < 75.0 {
                    assert!((distance - s.rock.reach(here, (at - here).unit(), 95.0)).abs() < 8.0);
                    break;
                }
                assert!(step < 119 && distance > 0.1, "no progress toward {label}, returning {returning}");
                for _ in 0..8 {
                    let from = s.pods[0].ship.pos;
                    let next = from + (at - from).unit_or(V3::ZERO) * (at - from).length().min(1.0);
                    assert!(s.rock.field(next, 0.0) > 1.0, "wall on step {step} going toward {label} {distance:.1}m away, returning {returning}");
                    s.pods[0].ship.pos = next;
                }
            }
        }
        s.step_ore();
        assert_eq!(s.banked_ore, 22);
    }

    #[test]
    fn linked_pods_share_freight_but_have_separate_holds_and_guidance() {
        let mut s = Space::new_link(1);
        s.meet([true, false, true, false]);
        assert_eq!(s.pods.len(), 2);
        assert!(s.pods.iter().all(|p| p.human && p.tool == Tool::Beam));
        assert!(s.patrols.is_empty());
        let pos = s.rock.mouth;
        s.pods[0].ship.pos = pos;
        s.pods[0].cargo_ore = HOLD - 1;
        s.ore_chunks.push(OreChunk {
            lot:None, pos, vel: V3::ZERO, att: Quat::IDENTITY, kind: OreKind::Gold, value: 2, life: 90.0,
        });
        s.step_ore();
        assert_eq!(s.pods[0].cargo_ore, HOLD - 1);
        assert_eq!(s.ore_chunks.len(), 1);
        assert!(s.pods[0].ship.mass > s.pods[1].ship.mass);
        assert_ne!(s.objective_for(0), s.objective_for(1));
        s.pods[1].ship.pos = pos;
        s.step_ore();
        assert_eq!(s.pods[1].cargo_ore, 2);
        assert!(s.ore_chunks.is_empty());
        for p in &mut s.pods { p.ship.pos = s.spawn_at; }
        s.step_ore();
        assert_eq!(s.banked_ore, 13);
        assert_eq!(s.contract.unwrap(), Contract { number: 2, delivered: 1, quota: 18 });
        assert!(s.pods.iter().all(|p| p.cargo_ore == 0 && p.ship.mass == Contract::mass(0)));
        assert!(s.wide_beam);
        s.begin();
        assert_eq!(s.contract, Some(Contract::default()));
        assert_eq!(s.pods.len(), 2);
    }

    #[test]
    fn mining_beam_carves_smooth_rock_cracks_geode_and_delivers_ore_for_upgrade() {
        let mut s = Space::new(1);
        assert_eq!(s.kind, SpaceKind::Explore);
        let v = s.veins[0];
        let start = v.pos + v.normal * 16.0;
        s.pods[0].ship.pos = start;
        s.pods[0].ship.att = Quat::look(-v.normal, V3::UP);
        s.pods[0].tool = Tool::Beam;
        s.pods[0].fire_held = true;
        let carves_before = s.rock.carve_count();
        for _ in 0..180 {
            s.tick();
        }
        assert!(s.rock.carve_count() > carves_before, "mining beam should carve smooth cavities");
        assert!(!s.veins[0].alive, "mining beam should fracture crystal vein");
        assert!(!s.ore_chunks.is_empty() || s.pods[0].cargo_ore > 0, "fracturing vein spawns ore");
        // Scoop & deliver >= 5 ore at moored ship bay unlocks Wide Beam.
        s.pods[0].cargo_ore = 6;
        s.pods[0].ship.pos = s.moored.0 + V3::RIGHT * 10.0;
        s.tick();
        assert_eq!(s.pods[0].cargo_ore, 0);
        assert!(s.banked_ore >= 6 && s.wide_beam, "delivering 5+ ore unlocks wide mining beam");
        // Verify rock carve creates open air & dirty box drain works.
        let hit = v.pos - v.normal * 2.0;
        assert!(s.rock.field(hit, 0.0) > -6.0);
        assert!(!guns_render::space::Field::drain_dirty_boxes(s.rock.as_ref()).is_empty());
    }

    #[test]
    fn deathmatch_arena_scores_kills_and_blasting_charge_carves_tunnel() {
        let mut s = Space::new_deathmatch(1, 2);
        assert_eq!(s.kind, SpaceKind::Deathmatch);
        assert_eq!(s.pods.len(), 2);
        s.pods[1].spawn_safe = 0.0;
        s.pods[1].ship.pos = s.pods[0].ship.pos + s.pods[0].ship.att.forward() * 14.0;
        s.pods[1].shields = 5.0;
        s.pods[0].kills = 9;
        s.pods[0].tool = Tool::Rivet;
        s.fire_pod(0);
        let mut saw_hit = false;
        let mut saw_kill = false;
        for _ in 0..40 {
            s.tick();
            saw_hit |= s.pods[0].hit_flash > 0.0;
            saw_kill |= s.pods[0].kill_flash > 0.0;
        }
        assert_eq!(s.pods[0].kills, 10);
        assert_eq!(s.pods[1].deaths, 1);
        assert!(saw_hit && saw_kill, "saw_hit={saw_hit} saw_kill={saw_kill}");
        assert!(matches!(s.stage, RaidStage::MatchWon { winner: 0, kills: 10 }));
        assert_eq!(s.feed_text, "P1 TAGGED P2");
    }

    #[test]
    fn aim_assist_active_for_pad_and_remote_off_for_keyboard() {
        let mut s = Space::new(1);
        let d_pos = s.pods[0].ship.pos + s.pods[0].ship.att.forward() * 60.0 + s.pods[0].ship.att.right() * 3.0;
        s.patrols.push(PatrolDrone {
            class: EnemyClass::Scout,
            home: d_pos,
            pos: d_pos,
            att: Quat::IDENTITY,
            health: 40.0,
            max_health: 40.0,
            alive: true,
            respawn: 0.0,
            hit_flash: 0.0,
            cool: 5.0,
            phase: 0.0,
        });
        let base = Input { yaw: 0.4, pitch: 0.2, direct: true, ..Default::default() };
        let mut pad_in = base;
        s.pods[0].last_device = Device::Pad;
        s.aim_assist(0, &mut pad_in);
        assert!(pad_in.yaw != base.yaw && pad_in.pitch != base.pitch, "pad should get aim assist inside 6 deg / 250 m");

        let mut rem_in = base;
        s.pods[0].last_device = Device::Remote;
        s.aim_assist(0, &mut rem_in);
        assert!(rem_in.yaw != base.yaw);

        let mut kbd_in = base;
        s.pods[0].last_device = Device::Keyboard;
        s.aim_assist(0, &mut kbd_in);
        assert_eq!(kbd_in, base, "keyboard must never get aim assist");

        // Outside cone (>6 deg): no assist.
        s.patrols.last_mut().unwrap().pos = s.pods[0].ship.pos + s.pods[0].ship.att.forward() * 60.0 + s.pods[0].ship.att.right() * 20.0;
        let mut far_in = base;
        s.pods[0].last_device = Device::Pad;
        s.aim_assist(0, &mut far_in);
        assert_eq!(far_in, base);
    }

    #[test]
    fn solo_objective_ladder_progresses_three_steps() {
        let mut s = Space::new(1);
        assert_eq!(s.solo_ladder().map(|x| x.0), Some(1));
        assert_eq!(s.objective_for_pod(0).1, "TUNNEL");
        s.pods[0].ship.pos = s.rock.mouth - s.rock.mouth_out * 24.0;
        s.tick();
        assert_eq!(s.solo_ladder().map(|x| x.0), Some(2));
        s.mined_vein = true;
        assert_eq!(s.solo_ladder().map(|x| x.0), Some(3));
        s.pods[0].cargo_ore = 5;
        s.pods[0].ship.pos = s.moored.0 + V3::RIGHT * 8.0;
        s.tick();
        assert_eq!(s.solo_ladder(), None);
        // Mine Link never uses the solo ladder.
        assert_eq!(Space::new_link(1).solo_ladder(), None);
    }

    #[test]
    fn restarting_gold_run_preserves_local_controls_without_changing_link_replay() {
        let mut local = Space::gold_run(1);
        let mut linked = Space::new_link(1);
        for mine in [&mut local, &mut linked] {
            mine.set_look_sensitivity(1.4);
            mine.begin();
            assert_eq!(mine.pods.len(), 2);
            assert!(mine.pods.iter().all(|p| p.human));
            assert_eq!(mine.solo_ladder(), None);
            assert!(mine.veins.iter().all(|v| v.kind != OreKind::Iridium && v.richness == 1));
        }
        assert!(local.is_gold_run() && local.shift.is_none() && local.cell.is_none());
        assert_eq!(local.look_sensitivity, 1.4);
        assert!(!linked.is_gold_run() && linked.shift.is_some() && linked.cell.is_some());
        assert_eq!(linked.look_sensitivity, 1.0);
    }

    #[test]
    fn depth_ore_iridium_and_five_rig_upgrades_leave_link_unchanged() {
        let mut s = Space::new(1);
        let iridium = s.veins.iter().filter(|v| v.kind == OreKind::Iridium).count();
        assert!(iridium >= 2, "solo mine should spawn rare core-zone iridium");
        assert!(s.veins.iter().any(|v| v.district == District::Chamber(2) && v.richness > 1));
        assert!(s.veins.iter().filter(|v| v.district == District::Shaft).all(|v| v.richness == 1));
        let link = Space::new_link(1);
        assert!(link.veins.iter().all(|v| v.kind != OreKind::Iridium && v.richness == 1));

        s.pods[0].cargo_ore = 55;
        s.pods[0].ship.pos = s.moored.0 + V3::RIGHT * 8.0;
        s.tick();
        assert!(s.wide_beam && s.team_quad && s.fast_thrusters && s.deep_hold && s.long_scoop);
        #[cfg(not(target_arch = "wasm32"))]
        assert_eq!(s.show(1.0).rig.unwrap().level, 5);
    }

    #[test]
    fn arena_choices_spawn_fairness_protection_powerups_and_results() {
        for arena in [Arena::CavernRig, Arena::ReactorCavern, Arena::TunnelJunction] {
            let s = Space::new_deathmatch_in(1, 2, arena);
            assert_eq!(s.arena, arena);
            for (p, _) in arena.spawn_points(&s.rock) {
                assert!(s.rock.field(p, 0.0) > 2.5, "spawn in {} must be in open space", arena.name());
            }
            let pups = arena.powerup_points(&s.rock);
            assert_eq!(pups.len(), 5);
            assert!(pups.iter().any(|(_, k)| *k == PickupKind::QuadUpgrade));
            for (p, _) in pups {
                assert!(s.rock.field(p, 0.0) > 2.5, "powerup in {} must be in open space", arena.name());
            }
        }

        // Farthest-from-opponent spawn selection.
        let mut s = Space::new_deathmatch_in(1, 2, Arena::CavernRig);
        let spots = s.arena.spawn_points(&s.rock);
        s.pods[0].ship.pos = spots[0].0;
        let chosen = s.respawn_point(1).0;
        let chosen_d = (chosen - spots[0].0).length();
        let max_d = spots.iter().map(|&(p, _)| (p - spots[0].0).length()).fold(0.0_f64, f64::max);
        assert!((chosen_d - max_d).abs() < 1e-6, "respawn must choose farthest point from opponent");

        // 1.5 s spawn protection blocks damage, ends on fire, and expires.
        assert!(s.pods[1].spawn_safe > 1.4);
        s.pods[0].spawn_safe = 0.0;
        s.pods[1].ship.pos = s.pods[0].ship.pos + s.pods[0].ship.att.forward() * 14.0;
        s.pods[1].shields = 100.0;
        s.fire_pod(0);
        for _ in 0..25 { s.tick(); }
        assert_eq!(s.pods[1].shields, 100.0, "spawn protection blocks incoming damage");
        s.fire_pod(1);
        assert_eq!(s.pods[1].spawn_safe, 0.0, "firing ends spawn protection immediately");

        // Timed Quad power-up expires and respawns in Deathmatch without setting team_quad.
        let quad_pos = s.pickups.iter().find(|pk| pk.kind == PickupKind::QuadUpgrade).unwrap().pos;
        s.pods[0].ship.pos = quad_pos;
        s.step_pickups();
        assert!(s.pods[0].quad && !s.team_quad && s.pods[0].quad_timer > 14.0);
        s.pods[0].quad_timer = 0.004;
        s.tick();
        assert!(!s.pods[0].quad);

        // Results screen arena cycle and exit order.
        s.stage = RaidStage::MatchWon { winner: 0, kills: 10 };
        let cycle = DeviceInput { device: Device::Pad as u32, pressed: guns_core::button::Y, ..Default::default() };
        assert!(s.read(&cycle).is_empty());
        assert_eq!(s.arena, Arena::ReactorCavern);
        let exit = DeviceInput { device: Device::Pad as u32, pressed: guns_core::button::B, ..Default::default() };
        assert_eq!(s.read(&exit), vec![Order::Exit]);
    }

    #[test]
    fn rock_cache_isolates_carves_between_sessions() {
        let a = Rock::new(1);
        let b = Rock::new(1);
        let p = a.bores[2].at;
        assert!(a.carve(p, 8.0));
        assert_eq!(a.carve_count(), 1);
        assert_eq!(b.carve_count(), 0, "cached rock template must start uncarved per session");
    }

    #[test]
    fn per_pod_objectives_and_zone_names() {
        let s = Space::new_deathmatch(1, 2);
        let (o0, l0) = s.objective_for_pod(0);
        let (o1, l1) = s.objective_for_pod(1);
        assert_eq!((l0, l1), ("TARGET", "TARGET"));
        assert!((o0 - s.pods[0].ship.pos).length() > 10.0, "P1 must target rival P2, not self");
        assert!((o1 - s.pods[1].ship.pos).length() > 10.0, "P2 must target rival P1, not self");
        assert_eq!(s.zone_name(s.moored.0), "ORBIT");
        assert_eq!(s.zone_name(s.rock.caverns[0].0), "CAVERN 1");
        assert_eq!(s.zone_name(s.rock.caverns[1].0), "CAVERN 2");
        assert_eq!(s.zone_name(s.rock.caverns[2].0), "CORE");
    }
}
