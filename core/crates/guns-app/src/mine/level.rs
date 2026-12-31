//! A zero-gravity mine cut from rooms joined by doorways. Each room is an axis-aligned box; where two faces meet with an
//! opening at least [`table::level::OPEN`] wide, pods pass cleanly between them. Collisions check only the pod's own room
//! and its neighbours, and doorway visibility stops at [`table::level::MOST_SEEN`] rooms.

use crate::mine::ship::Ship;
use crate::mine::table::{level as n, ship as sn};
use crate::quad::room::Block;
use guns_core::math::cos;
use guns_core::{V3, v3};
use std::collections::VecDeque;

/// One axis of a room: x (left-right), y (down-up), z (back-ahead).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    NegX,
    PosX,
    NegY,
    PosY,
    NegZ,
    PosZ,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::NegX, Face::PosX, Face::NegY, Face::PosY, Face::NegZ, Face::PosZ];

    pub fn axis(self) -> usize {
        match self {
            Face::NegX | Face::PosX => 0,
            Face::NegY | Face::PosY => 1,
            Face::NegZ | Face::PosZ => 2,
        }
    }

    pub fn sign(self) -> f64 {
        match self {
            Face::NegX | Face::NegY | Face::NegZ => -1.0,
            Face::PosX | Face::PosY | Face::PosZ => 1.0,
        }
    }

    pub fn opposite(self) -> Face {
        match self {
            Face::NegX => Face::PosX,
            Face::PosX => Face::NegX,
            Face::NegY => Face::PosY,
            Face::PosY => Face::NegY,
            Face::NegZ => Face::PosZ,
            Face::PosZ => Face::NegZ,
        }
    }

    pub fn outward(self) -> V3 {
        let mut a = [0.0; 3];
        a[self.axis()] = self.sign();
        v3(a[0], a[1], a[2])
    }
}

/// An opening linking one room's face to another room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub face: Face,
    pub to: usize,
    /// Opening bounds on the two axes perpendicular to `face`: `[u0, u1, v0, v1]`.
    pub rect: [f64; 4],
}

impl Door {
    /// World-space centre of the doorway on the owning room's face.
    pub fn centre(&self, cell: &Cell) -> V3 {
        let (u, v) = perp_axes(self.face.axis());
        let mut c = [0.0; 3];
        c[self.face.axis()] = if self.face.sign() < 0.0 { cell.min[self.face.axis()] } else { cell.max[self.face.axis()] };
        c[u] = 0.5 * (self.rect[0] + self.rect[1]);
        c[v] = 0.5 * (self.rect[2] + self.rect[3]);
        v3(c[0], c[1], c[2])
    }
}

/// One mined room in the graph.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub name: String,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub doors: Vec<Door>,
    /// Solid wall blocks (around each doorway and along closed faces) built from [`Block`].
    pub walls: Vec<Block>,
}

impl Cell {
    pub fn centre(&self) -> V3 {
        v3(0.5 * (self.min[0] + self.max[0]), 0.5 * (self.min[1] + self.max[1]), 0.5 * (self.min[2] + self.max[2]))
    }

    pub fn contains(&self, p: V3) -> bool {
        let c = [p.x, p.y, p.z];
        (0..3).all(|a| c[a] >= self.min[a] && c[a] <= self.max[a])
    }

    /// Build solid wall slabs covering every face except the carved door openings.
    fn build_walls(&mut self) {
        self.walls.clear();
        let half_w = 0.5 * n::WALL;
        for face in Face::ALL {
            let ax = face.axis();
            let (u, v) = perp_axes(ax);
            let plane = if face.sign() < 0.0 { self.min[ax] - half_w } else { self.max[ax] + half_w };
            let (u0, u1) = (self.min[u], self.max[u]);
            let (v0, v1) = (self.min[v], self.max[v]);
            let doors: Vec<Door> = self.doors.iter().copied().filter(|d| d.face == face).collect();
            if doors.is_empty() {
                self.walls.push(slab(ax, plane, half_w, u0, u1, v0, v1));
                continue;
            }
            let mut rects = vec![[u0, u1, v0, v1]];
            for d in doors {
                let mut next = Vec::new();
                for r in rects {
                    let (ru0, ru1, rv0, rv1) = (r[0], r[1], r[2], r[3]);
                    let (du0, du1, dv0, dv1) = (d.rect[0].max(ru0), d.rect[1].min(ru1), d.rect[2].max(rv0), d.rect[3].min(rv1));
                    if du0 >= du1 || dv0 >= dv1 {
                        next.push(r);
                        continue;
                    }
                    if du0 > ru0 {
                        next.push([ru0, du0, rv0, rv1]);
                    }
                    if du1 < ru1 {
                        next.push([du1, ru1, rv0, rv1]);
                    }
                    if dv0 > rv0 {
                        next.push([du0, du1, rv0, dv0]);
                    }
                    if dv1 < rv1 {
                        next.push([du0, du1, dv1, rv1]);
                    }
                }
                rects = next;
            }
            for [ru0, ru1, rv0, rv1] in rects {
                if ru1 - ru0 > 1e-4 && rv1 - rv0 > 1e-4 {
                    self.walls.push(slab(ax, plane, half_w, ru0, ru1, rv0, rv1));
                }
            }
        }
    }
}

fn perp_axes(axis: usize) -> (usize, usize) {
    match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

fn slab(axis: usize, plane: f64, half_w: f64, u0: f64, u1: f64, v0: f64, v1: f64) -> Block {
    let (u, v) = perp_axes(axis);
    let (mut mid, mut half) = ([0.0; 3], [0.0; 3]);
    mid[axis] = plane;
    half[axis] = half_w;
    mid[u] = 0.5 * (u0 + u1);
    half[u] = 0.5 * (u1 - u0);
    mid[v] = 0.5 * (v0 + v1);
    half[v] = 0.5 * (v1 - v0);
    Block { mid: v3(mid[0], mid[1], mid[2]), att: guns_core::Quat::IDENTITY, half: v3(half[0], half[1], half[2]) }
}

/// Complete validated mine level.
#[derive(Clone, Debug)]
pub struct Level {
    pub cells: Vec<Cell>,
    dist: Vec<Vec<f64>>,
    next: Vec<Vec<usize>>,
}

impl Level {
    /// Parse a simple text layout: one room per line as `name x0 x1 y0 y1 z0 z1`.
    pub fn parse(text: &str) -> Result<Level, String> {
        let mut cells = Vec::new();
        for (line_no, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() != 7 {
                return Err(format!("line {}: expected 7 fields, got {}", line_no + 1, parts.len()));
            }
            let mut nums = [0.0; 6];
            for (k, p) in parts[1..].iter().enumerate() {
                nums[k] = p.parse::<f64>().map_err(|_| format!("line {}: bad number {p:?}", line_no + 1))?;
            }
            let min = [nums[0], nums[2], nums[4]];
            let max = [nums[1], nums[3], nums[5]];
            for a in 0..3 {
                if max[a] - min[a] < n::OPEN + 2.0 * n::LIP {
                    return Err(format!("line {}: room {} is too narrow on axis {a}", line_no + 1, parts[0]));
                }
            }
            cells.push(Cell { name: parts[0].to_string(), min, max, doors: Vec::new(), walls: Vec::new() });
        }
        if cells.is_empty() {
            return Err("level has no rooms".into());
        }
        Level::from_cells(cells)
    }

    /// Built-in 8-room zero-gravity mine loop (Hub, Drill, Stores, Tank, Pumps, Galley, Dock, Service): every room has at
    /// least two ways out and all rooms connect cleanly.
    pub fn standard() -> Level {
        let text = "\
# name     x0    x1    y0    y1    z0    z1
Hub       -12    12    -8     8   -12    12
Drill      12    32    -8     8    -8     8
Stores     12    32    -8     8     8    26
Tank      -12    12    -8     8    12    26
Pumps     -32   -12    -8     8     8    26
Galley    -32   -12    -8     8    -8     8
Dock      -10    10    -8     8   -30   -12
Service   -20    20   -18    -8   -24    -4
";
        Level::parse(text).expect("standard mine layout is valid")
    }

    pub fn from_cells(cells: Vec<Cell>) -> Result<Level, String> {
        let mut level = Level { cells, dist: Vec::new(), next: Vec::new() };
        level.rebuild();
        level.validate()?;
        Ok(level)
    }

    fn rebuild(&mut self) {
        let count = self.cells.len();
        for c in &mut self.cells {
            c.doors.clear();
        }
        for i in 0..count {
            for j in (i + 1)..count {
                if let Some((face, rect)) = shared_face(&self.cells[i], &self.cells[j]) {
                    self.cells[i].doors.push(Door { face, to: j, rect });
                    self.cells[j].doors.push(Door { face: face.opposite(), to: i, rect });
                }
            }
        }
        for c in &mut self.cells {
            c.build_walls();
        }
        let inf = f64::INFINITY;
        self.dist = vec![vec![inf; count]; count];
        self.next = vec![vec![0; count]; count];
        for i in 0..count {
            self.dist[i][i] = 0.0;
            self.next[i][i] = i;
            for d in &self.cells[i].doors {
                let w = (self.cells[i].centre() - self.cells[d.to].centre()).length();
                if w < self.dist[i][d.to] {
                    self.dist[i][d.to] = w;
                    self.next[i][d.to] = d.to;
                }
            }
        }
        for k in 0..count {
            for i in 0..count {
                for j in 0..count {
                    let via = self.dist[i][k] + self.dist[k][j];
                    if via < self.dist[i][j] {
                        self.dist[i][j] = via;
                        self.next[i][j] = self.next[i][k];
                    }
                }
            }
        }
    }

    /// Ensure no rooms overlap, every room has at least two doorways, and every room is reachable from room 0.
    pub fn validate(&self) -> Result<(), String> {
        let count = self.cells.len();
        for i in 0..count {
            for j in (i + 1)..count {
                if boxes_overlap(&self.cells[i], &self.cells[j]) {
                    return Err(format!("rooms {} and {} overlap", self.cells[i].name, self.cells[j].name));
                }
            }
            if self.cells[i].doors.len() < 2 {
                return Err(format!("room {} has only {} exit(s)", self.cells[i].name, self.cells[i].doors.len()));
            }
        }
        for i in 0..count {
            if !self.dist[0][i].is_finite() {
                return Err(format!("room {} is unreachable from {}", self.cells[i].name, self.cells[0].name));
            }
        }
        Ok(())
    }

    /// Which room contains `p`, if any.
    pub fn cell_of(&self, p: V3) -> Option<usize> {
        self.cells.iter().position(|c| c.contains(p))
    }

    pub fn nearest_cell(&self, p: V3) -> usize {
        self.cell_of(p).unwrap_or_else(|| {
            self.cells
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (a.centre() - p).length_sq().total_cmp(&(b.centre() - p).length_sq()))
                .map_or(0, |(i, _)| i)
        })
    }

    /// Shortest tunnel distance between two room indices.
    pub fn distance(&self, from: usize, to: usize) -> f64 {
        self.dist[from][to]
    }

    /// Next room to fly into when heading from `from` to `to`.
    pub fn step_toward(&self, from: usize, to: usize) -> usize {
        self.next[from][to]
    }

    /// Which rooms can be seen from `eye` looking `forward` through doorways, capped at [`n::MOST_SEEN`].
    pub fn visible_from(&self, start: usize, eye: V3, forward: V3) -> Vec<usize> {
        let mut seen = vec![start];
        let mut queue = VecDeque::new();
        let cos_half = cos(n::HALF_VIEW);
        queue.push_back(start);
        while let Some(ci) = queue.pop_front() {
            if seen.len() >= n::MOST_SEEN {
                break;
            }
            let cell = &self.cells[ci];
            for d in &cell.doors {
                if seen.contains(&d.to) {
                    continue;
                }
                let door_c = d.centre(cell);
                let to_door = door_c - eye;
                let dist = to_door.length();
                if ci == start || (dist > 1e-4 && to_door.dot(forward) / dist >= cos_half * 0.6) {
                    seen.push(d.to);
                    if seen.len() >= n::MOST_SEEN {
                        break;
                    }
                    queue.push_back(d.to);
                }
            }
        }
        seen
    }

    /// Sub-stepped collision against walls of `cell` and its neighbours, bouncing by [`sn::BOUNCE`].
    pub fn collide(&self, ship: &mut Ship, was: V3, cell: usize) -> (usize, f64) {
        let mut impact = 0.0_f64;
        let run = ship.pos - was;
        let steps = (run.length() / (0.25 * sn::ROUND)).ceil().clamp(1.0, 16.0) as usize;
        let mut cur_cell = cell;
        let mut p = was;
        for s in 1..=steps {
            let frac = s as f64 / steps as f64;
            p = was + run * frac;
            if let Some(c) = self.cell_of(p) {
                cur_cell = c;
            }
            for _ in 0..3 {
                let mut touched = false;
                let mut push = |ci: usize| {
                    for w in &self.cells[ci].walls {
                        if let Some((out, deep)) = w.touch(p, sn::ROUND) {
                            p += out * deep;
                            let into = ship.vel.dot(out);
                            if into < 0.0 {
                                impact = impact.max(-into);
                                if into < -6.0 {
                                    ship.vel -= out * ((1.0 + sn::BOUNCE) * into);
                                } else {
                                    ship.vel -= out * into;
                                }
                                ship.struck();
                            }
                            touched = true;
                        }
                    }
                };
                push(cur_cell);
                let neighbours: Vec<usize> = self.cells[cur_cell].doors.iter().map(|d| d.to).collect();
                for nb in neighbours {
                    push(nb);
                }
                if !touched {
                    break;
                }
            }
        }
        let c = &self.cells[cur_cell];
        let mut pos = [p.x, p.y, p.z];
        for ax in 0..3 {
            let has_neg = c.doors.iter().any(|d| d.face.axis() == ax && d.face.sign() < 0.0 && in_rect(d.rect, ax, pos));
            let has_pos = c.doors.iter().any(|d| d.face.axis() == ax && d.face.sign() > 0.0 && in_rect(d.rect, ax, pos));
            if !has_neg && pos[ax] < c.min[ax] + sn::ROUND {
                pos[ax] = c.min[ax] + sn::ROUND;
                let out = v3(if ax == 0 { 1.0 } else { 0.0 }, if ax == 1 { 1.0 } else { 0.0 }, if ax == 2 { 1.0 } else { 0.0 });
                let into = ship.vel.dot(out);
                if into < 0.0 {
                    impact = impact.max(-into);
                    ship.vel -= out * if into < -6.0 { (1.0 + sn::BOUNCE) * into } else { into };
                }
            }
            if !has_pos && pos[ax] > c.max[ax] - sn::ROUND {
                pos[ax] = c.max[ax] - sn::ROUND;
                let out = v3(if ax == 0 { -1.0 } else { 0.0 }, if ax == 1 { -1.0 } else { 0.0 }, if ax == 2 { -1.0 } else { 0.0 });
                let into = ship.vel.dot(out);
                if into < 0.0 {
                    impact = impact.max(-into);
                    ship.vel -= out * if into < -6.0 { (1.0 + sn::BOUNCE) * into } else { into };
                }
            }
        }
        ship.pos = v3(pos[0], pos[1], pos[2]);
        (self.nearest_cell(ship.pos), impact)
    }

    /// Whether a straight segment from `a` to `b` stays inside mined rooms.
    pub fn line_clear(&self, a: V3, b: V3) -> bool {
        let len = (b - a).length();
        let steps = (len / 0.75).ceil().clamp(1.0, 256.0) as usize;
        for s in 1..steps {
            if self.cell_of(a.lerp(b, s as f64 / steps as f64)).is_none() {
                return false;
            }
        }
        true
    }
}

fn in_rect(rect: [f64; 4], axis: usize, pos: [f64; 3]) -> bool {
    let (u, v) = perp_axes(axis);
    pos[u] >= rect[0] + sn::ROUND * 0.5
        && pos[u] <= rect[1] - sn::ROUND * 0.5
        && pos[v] >= rect[2] + sn::ROUND * 0.5
        && pos[v] <= rect[3] - sn::ROUND * 0.5
}

fn boxes_overlap(a: &Cell, b: &Cell) -> bool {
    (0..3).all(|k| a.min[k] < b.max[k] - 1e-6 && b.min[k] < a.max[k] - 1e-6)
}

fn shared_face(a: &Cell, b: &Cell) -> Option<(Face, [f64; 4])> {
    for face in Face::ALL {
        let ax = face.axis();
        let touches = if face.sign() < 0.0 {
            (a.min[ax] - b.max[ax]).abs() < 1e-6
        } else {
            (a.max[ax] - b.min[ax]).abs() < 1e-6
        };
        if !touches {
            continue;
        }
        let (u, v) = perp_axes(ax);
        let u0 = a.min[u].max(b.min[u]) + n::LIP;
        let u1 = a.max[u].min(b.max[u]) - n::LIP;
        let v0 = a.min[v].max(b.min[v]) + n::LIP;
        let v1 = a.max[v].min(b.max[v]) - n::LIP;
        if u1 - u0 >= n::OPEN && v1 - v0 >= n::OPEN {
            return Some((face, [u0, u1, v0, v1]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mine::ship::{Input, Place};
    use guns_core::{Quat, Rng};

    #[test]
    fn standard_mine_is_valid_connected_and_bounded() {
        let lvl = Level::standard();
        assert!(lvl.validate().is_ok());
        assert_eq!(lvl.cells.len(), 8);
        for (i, c) in lvl.cells.iter().enumerate() {
            assert!(c.doors.len() >= 2, "{} has {} doors", c.name, c.doors.len());
            let seen = lvl.visible_from(i, c.centre(), V3::FORWARD);
            assert!(seen.len() <= n::MOST_SEEN, "{} sees {} rooms", c.name, seen.len());
            assert!(lvl.distance(0, i).is_finite());
        }
    }

    #[test]
    fn random_flight_stays_inside_the_mine() {
        let lvl = Level::standard();
        for seed in 0..4 {
            let mut rng = Rng::stream(seed, "mine_contain", 1);
            let mut ship = Ship::new(lvl.cells[0].centre(), Quat::IDENTITY);
            let mut cell = 0;
            let ticks = if seed < 2 { 72_000 } else { 18_000 };
            let mut input = Input::default();
            for t in 0..ticks {
                if t % 45 == 0 {
                    input = Input {
                        thrust: 1.0,
                        right: rng.signed(),
                        up: rng.signed(),
                        pitch: rng.signed(),
                        yaw: rng.signed(),
                        roll: rng.signed(),
                        ..Default::default()
                    };
                }
                let was = ship.pos;
                ship.step(&input, &Place { top: sn::AHEAD, clear: None, pull: V3::ZERO });
                cell = lvl.collide(&mut ship, was, cell).0;
                assert!(lvl.cell_of(ship.pos).is_some(), "seed {seed} tick {t}: left mine at {:?}", ship.pos);
            }
        }
    }
}
